use crate::receiver_discovery::{
    IdentityQuality, LibRtlSdrEnumerator, ReceiverDescriptor, ReceiverScan, discover_receivers,
};
use crate::receiver_ownership::{ReceiverLease, ReceiverOwnership};
use crate::storage::JournalStore;
use rustfft::{FftPlanner, num_complex::Complex};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::ipc::Channel;

pub const SURVEY_SAMPLE_RATE_HZ: u64 = 1_024_000;
pub const SURVEY_FFT_SIZE: usize = 1024;
pub const SURVEY_PROFILE_VERSION: u32 = 1;
pub const MAX_WINDOWS: usize = 16;
pub const MAX_TOTAL_DWELL_SECONDS: u64 = 16;
pub const MAX_TOTAL_SAMPLES: u64 = 16_384_000;
pub const MAX_RANGE_HZ: u64 = 16_000_000;
pub const MAX_PASSES: usize = 4;
const MAX_WINDOW_BYTES: u64 = SURVEY_SAMPLE_RATE_HZ * MAX_TOTAL_DWELL_SECONDS * 2;
const DETECTOR_VERSION: &str = "rf-pokedex-survey-detector-1";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SurveyRequest {
    pub receiver: ReceiverDescriptor,
    pub start_frequency_hz: u64,
    pub end_frequency_hz: u64,
    pub dwell_seconds: u64,
    pub sample_rate_hz: Option<u64>,
    #[serde(default = "default_passes")]
    pub passes: usize,
}

fn default_passes() -> usize {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SurveyPlan {
    pub engine: String,
    pub profile_id: String,
    pub profile_version: u32,
    pub start_frequency_hz: u64,
    pub end_frequency_hz: u64,
    pub center_frequencies_hz: Vec<u64>,
    pub sample_rate_hz: u64,
    pub dwell_seconds: u64,
    pub fft_size: usize,
    pub detector_version: String,
    pub coverage_note: String,
    pub passes: usize,
    pub estimated_total_seconds: u64,
    pub grouping_version: String,
    pub grouping_parameters: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SurveyWindow {
    pub pass_index: usize,
    pub window_index: usize,
    pub center_frequency_hz: u64,
    pub coverage_start_hz: u64,
    pub coverage_end_hz: u64,
    pub started_at_ms: i64,
    pub ended_at_ms: i64,
    pub dwell_seconds: u64,
    pub sample_count: u64,
    pub actual_bytes: u64,
    pub status: String,
    pub diagnostic: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SurveyMeasurement {
    pub measurement_id: String,
    pub source_candidate_id: String,
    pub pass_index: usize,
    pub window_index: usize,
    pub center_frequency_hz: u64,
    pub region_start_hz: u64,
    pub region_end_hz: u64,
    pub relative_level_db: f32,
    pub prominence_db: f32,
    pub bin_resolution_hz: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SurveyCandidate {
    pub candidate_id: String,
    pub center_frequency_hz: u64,
    pub region_start_hz: u64,
    pub region_end_hz: u64,
    pub relative_level_db: f32,
    pub prominence_db: f32,
    pub bin_resolution_hz: f64,
    pub window_indices: Vec<usize>,
    pub explanation: String,
    pub limitations: Vec<String>,
    pub measurements: Vec<SurveyMeasurement>,
    pub observed_passes: Vec<usize>,
    #[serde(default = "default_within_requested_range")]
    pub within_requested_range: bool,
}

fn default_within_requested_range() -> bool {
    true
}

#[derive(Debug, Clone, Serialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "event",
    content = "data"
)]
pub enum SurveyEvent {
    Stage {
        run_id: String,
        stage: String,
        message: String,
    },
    Started {
        run_id: String,
        receiver: ReceiverDescriptor,
        plan: SurveyPlan,
        total_windows: usize,
        estimated_total_seconds: u64,
    },
    Window {
        run_id: String,
        window: SurveyWindow,
        completed_windows: usize,
        total_windows: usize,
    },
    Candidate {
        run_id: String,
        candidate: SurveyCandidate,
    },
    Ended {
        run_id: String,
        outcome: String,
        windows: Vec<SurveyWindow>,
        candidates: Vec<SurveyCandidate>,
        journal_persisted: bool,
        diagnostic_tail: Vec<String>,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum SurveyError {
    AlreadyRunning,
    ReceiverBlocked { message: String },
    InvalidConfiguration { message: String },
    Internal { message: String },
}
impl std::fmt::Display for SurveyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AlreadyRunning => write!(f, "a discovery survey is already running"),
            Self::ReceiverBlocked { message }
            | Self::InvalidConfiguration { message }
            | Self::Internal { message } => f.write_str(message),
        }
    }
}
impl std::error::Error for SurveyError {}

struct ActiveSurvey {
    run_id: String,
    stop: mpsc::Sender<()>,
    cancel: Arc<AtomicBool>,
    _lease: ReceiverLease,
}
#[derive(Clone)]
pub struct SurveyManager {
    active: Arc<Mutex<Option<ActiveSurvey>>>,
    storage: Arc<JournalStore>,
    ownership: ReceiverOwnership,
}
impl SurveyManager {
    pub fn with_storage_and_ownership(storage: JournalStore, ownership: ReceiverOwnership) -> Self {
        Self {
            active: Arc::new(Mutex::new(None)),
            storage: Arc::new(storage),
            ownership,
        }
    }
    fn clear(&self, id: &str) {
        if let Ok(mut active) = self.active.lock() {
            if active.as_ref().is_some_and(|s| s.run_id == id) {
                *active = None;
            }
        }
    }
    fn stop(&self) {
        if let Ok(active) = self.active.lock() {
            if let Some(survey) = active.as_ref() {
                survey.cancel.store(true, Ordering::Release);
                let _ = survey.stop.send(());
            }
        }
    }
    pub fn shutdown(&self) {
        self.stop();
    }
}

pub fn shutdown(manager: &SurveyManager) {
    manager.shutdown();
}

#[tauri::command]
pub async fn start_discovery_survey(
    state: tauri::State<'_, SurveyManager>,
    request: SurveyRequest,
    channel: Channel<SurveyEvent>,
) -> Result<String, SurveyError> {
    let plan = validate(&request)?;
    let run_id = format!("survey-{}-{}", now_ms(), std::process::id());
    let mut active = state.active.lock().map_err(|_| SurveyError::Internal {
        message: "survey state is unavailable".into(),
    })?;
    if active.is_some() {
        return Err(SurveyError::AlreadyRunning);
    }
    if request.receiver.identity.quality != IdentityQuality::UniqueSerial
        || request.receiver.usb.serial.is_none()
    {
        return Err(SurveyError::ReceiverBlocked {
            message: "select a receiver with a unique USB serial before surveying".into(),
        });
    }
    let lease = state
        .ownership
        .reserve()
        .map_err(|message| SurveyError::ReceiverBlocked { message })?;
    let (stop_tx, stop_rx) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    *active = Some(ActiveSurvey {
        run_id: run_id.clone(),
        stop: stop_tx,
        cancel: cancel.clone(),
        _lease: lease,
    });
    drop(active);
    let requested = serde_json::json!({ "startFrequencyHz": request.start_frequency_hz, "endFrequencyHz": request.end_frequency_hz, "dwellSeconds": request.dwell_seconds, "sampleRateHz": plan.sample_rate_hz });
    if let Err(error) =
        state
            .storage
            .create_survey_session(&run_id, &request.receiver, &plan, &requested, now_ms())
    {
        state.clear(&run_id);
        return Err(SurveyError::Internal { message: error });
    }
    let manager = state.inner().clone();
    let storage = manager.storage.clone();
    let selected = request.receiver;
    let return_id = run_id.clone();
    thread::spawn(move || {
        run_survey(
            &manager, storage, selected, plan, run_id, stop_rx, cancel, channel,
        )
    });
    Ok(return_id)
}

#[tauri::command]
pub async fn stop_discovery_survey(
    state: tauri::State<'_, SurveyManager>,
) -> Result<(), SurveyError> {
    let manager = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || manager.stop())
        .await
        .map_err(|e| SurveyError::Internal {
            message: e.to_string(),
        })?;
    Ok(())
}

fn validate(request: &SurveyRequest) -> Result<SurveyPlan, SurveyError> {
    if request.start_frequency_hz == 0 || request.end_frequency_hz <= request.start_frequency_hz {
        return Err(SurveyError::InvalidConfiguration {
            message: "survey end frequency must be greater than start frequency".into(),
        });
    }
    let range = request.end_frequency_hz - request.start_frequency_hz;
    if range > MAX_RANGE_HZ {
        return Err(SurveyError::InvalidConfiguration {
            message: format!(
                "survey range is limited to {} MHz",
                MAX_RANGE_HZ / 1_000_000
            ),
        });
    }
    if request.dwell_seconds == 0 || request.dwell_seconds > MAX_TOTAL_DWELL_SECONDS {
        return Err(SurveyError::InvalidConfiguration {
            message: format!("dwell must be between 1 and {MAX_TOTAL_DWELL_SECONDS} seconds"),
        });
    }
    if request.passes == 0 || request.passes > MAX_PASSES {
        return Err(SurveyError::InvalidConfiguration {
            message: format!("survey passes must be between 1 and {MAX_PASSES}"),
        });
    }
    let rate = request.sample_rate_hz.unwrap_or(SURVEY_SAMPLE_RATE_HZ);
    if rate != SURVEY_SAMPLE_RATE_HZ {
        return Err(SurveyError::InvalidConfiguration {
            message: "only the verified 1.024 MS/s survey rate is supported".into(),
        });
    }
    let step = rate * 4 / 5;
    let first = request.start_frequency_hz.saturating_add(rate / 2);
    let last = request.end_frequency_hz.saturating_sub(rate / 2);
    let centers = if last < first {
        vec![(request.start_frequency_hz / 2).saturating_add(request.end_frequency_hz / 2)]
    } else {
        let count = ((last - first + step - 1) / step + 1) as usize;
        (0..count)
            .map(|index| first.saturating_add(index as u64 * step))
            .collect()
    };
    let count = centers.len();
    if count > MAX_WINDOWS
        || count as u64 * request.dwell_seconds * rate * request.passes as u64 > MAX_TOTAL_SAMPLES
    {
        return Err(SurveyError::InvalidConfiguration {
            message: "survey exceeds the bounded window or sample budget".into(),
        });
    }
    Ok(SurveyPlan { engine: "rtl_sdr".into(), profile_id: "discovery_survey_cu8".into(), profile_version: SURVEY_PROFILE_VERSION, start_frequency_hz: request.start_frequency_hz, end_frequency_hz: request.end_frequency_hz, center_frequencies_hz: centers, sample_rate_hz: rate, dwell_seconds: request.dwell_seconds, fft_size: SURVEY_FFT_SIZE, detector_version: DETECTOR_VERSION.into(), coverage_note: "Sequential windows only; actual sampled bandwidth is center +/- half the sample rate and can extend beyond the requested range. Frequencies between windows and during retune were not observed continuously. Each pass revisits the same planned windows.".into(), passes: request.passes, estimated_total_seconds: request.dwell_seconds * count as u64 * request.passes as u64, grouping_version: "rf-pokedex-candidate-grouping-1".into(), grouping_parameters: "merge only overlapping measured frequency intervals; no distance-only merge; preserve every FFT measurement".into() })
}

fn run_survey(
    manager: &SurveyManager,
    storage: Arc<JournalStore>,
    selected: ReceiverDescriptor,
    plan: SurveyPlan,
    run_id: String,
    stop_rx: mpsc::Receiver<()>,
    cancel: Arc<AtomicBool>,
    channel: Channel<SurveyEvent>,
) {
    send(
        &channel,
        SurveyEvent::Stage {
            run_id: run_id.clone(),
            stage: "preflight".into(),
            message: "Revalidating the selected receiver before sequential windows.".into(),
        },
    );
    let scan = match discover_receivers(&LibRtlSdrEnumerator::default()) {
        Ok(scan) => scan,
        Err(error) => {
            finish(
                manager,
                &storage,
                &channel,
                &run_id,
                "failed",
                Vec::new(),
                Vec::new(),
                vec![error.to_string()],
            );
            return;
        }
    };
    let receiver = match revalidate(&selected, &scan) {
        Ok(value) => value,
        Err(error) => {
            finish(
                manager,
                &storage,
                &channel,
                &run_id,
                "failed",
                Vec::new(),
                Vec::new(),
                vec![error],
            );
            return;
        }
    };
    if let Err(error) = storage.mark_started(&run_id, DETECTOR_VERSION, &receiver, now_ms()) {
        finish(
            manager,
            &storage,
            &channel,
            &run_id,
            "failed",
            Vec::new(),
            Vec::new(),
            vec![format!("Journal start could not be persisted: {error}")],
        );
        return;
    }
    send(
        &channel,
        SurveyEvent::Started {
            run_id: run_id.clone(),
            receiver: receiver.clone(),
            plan: plan.clone(),
            total_windows: plan.center_frequencies_hz.len() * plan.passes,
            estimated_total_seconds: plan.estimated_total_seconds,
        },
    );
    let mut windows = Vec::new();
    let mut candidates = Vec::new();
    let mut diagnostics = Vec::new();
    let mut raw_measurements = Vec::new();
    for pass_index in 0..plan.passes {
        for (window_index, center) in plan.center_frequencies_hz.iter().copied().enumerate() {
            let index = pass_index * plan.center_frequencies_hz.len() + window_index;
            if cancel.load(Ordering::Acquire) || stop_rx.try_recv().is_ok() {
                diagnostics.push("Survey canceled; remaining windows were not observed.".into());
                finish(
                    manager,
                    &storage,
                    &channel,
                    &run_id,
                    "stopped",
                    windows,
                    group_for_run(
                        &run_id,
                        raw_measurements,
                        plan.start_frequency_hz,
                        plan.end_frequency_hz,
                    ),
                    diagnostics,
                );
                return;
            }
            let started = now_ms();
            let expected = plan.sample_rate_hz * plan.dwell_seconds * 2;
            let result = acquire_window(
                receiver.index,
                center,
                plan.sample_rate_hz,
                plan.dwell_seconds,
                cancel.clone(),
            );
            let ended = now_ms();
            let window =
                match result {
                    Ok(bytes) => {
                        let samples = decode_cu8(&bytes);
                        let mut found = detect_measurements(
                            &samples,
                            center,
                            plan.sample_rate_hz,
                            pass_index,
                            index,
                        );
                        raw_measurements.append(&mut found);
                        SurveyWindow {
                            pass_index,
                            window_index: index,
                            center_frequency_hz: center,
                            coverage_start_hz: center.saturating_sub(plan.sample_rate_hz / 2),
                            coverage_end_hz: center.saturating_add(plan.sample_rate_hz / 2),
                            started_at_ms: started,
                            ended_at_ms: ended,
                            dwell_seconds: plan.dwell_seconds,
                            sample_count: (bytes.len() / 2) as u64,
                            actual_bytes: bytes.len() as u64,
                            status: if raw_measurements.iter().any(
                                |measurement: &SurveyMeasurement| measurement.window_index == index,
                            ) {
                                "activity_detected"
                            } else {
                                "observed_no_activity"
                            }
                            .into(),
                            diagnostic: None,
                        }
                    }
                    Err(error) => SurveyWindow {
                        pass_index,
                        window_index: index,
                        center_frequency_hz: center,
                        coverage_start_hz: center.saturating_sub(plan.sample_rate_hz / 2),
                        coverage_end_hz: center.saturating_add(plan.sample_rate_hz / 2),
                        started_at_ms: started,
                        ended_at_ms: ended,
                        dwell_seconds: plan.dwell_seconds,
                        sample_count: 0,
                        actual_bytes: 0,
                        status: if cancel.load(Ordering::Acquire) {
                            "canceled".into()
                        } else {
                            "failed".into()
                        },
                        diagnostic: Some(format!("expected up to {expected} bytes: {error}")),
                    },
                };
            if window.status == "failed" || window.status == "canceled" {
                diagnostics.extend(window.diagnostic.clone());
                let _ = storage.insert_survey_window(&run_id, &window);
                windows.push(window.clone());
                send(
                    &channel,
                    SurveyEvent::Window {
                        run_id: run_id.clone(),
                        window,
                        completed_windows: index + 1,
                        total_windows: plan.center_frequencies_hz.len() * plan.passes,
                    },
                );
                let outcome = if cancel.load(Ordering::Acquire) {
                    "stopped"
                } else {
                    "failed"
                };
                finish(
                    manager,
                    &storage,
                    &channel,
                    &run_id,
                    outcome,
                    windows,
                    group_for_run(
                        &run_id,
                        raw_measurements,
                        plan.start_frequency_hz,
                        plan.end_frequency_hz,
                    ),
                    diagnostics,
                );
                return;
            }
            let _ = storage.insert_survey_window(&run_id, &window);
            windows.push(window.clone());
            send(
                &channel,
                SurveyEvent::Window {
                    run_id: run_id.clone(),
                    window,
                    completed_windows: index + 1,
                    total_windows: plan.center_frequencies_hz.len() * plan.passes,
                },
            );
        }
    }
    candidates = group_for_run(
        &run_id,
        raw_measurements,
        plan.start_frequency_hz,
        plan.end_frequency_hz,
    );
    for candidate in &candidates {
        send(
            &channel,
            SurveyEvent::Candidate {
                run_id: run_id.clone(),
                candidate: candidate.clone(),
            },
        );
    }
    finish(
        manager,
        &storage,
        &channel,
        &run_id,
        if candidates.is_empty() {
            "empty"
        } else {
            "ended"
        },
        windows,
        candidates,
        diagnostics,
    );
}

fn finish(
    manager: &SurveyManager,
    storage: &JournalStore,
    channel: &Channel<SurveyEvent>,
    id: &str,
    outcome: &str,
    windows: Vec<SurveyWindow>,
    candidates: Vec<SurveyCandidate>,
    diagnostics: Vec<String>,
) {
    for candidate in &candidates {
        let _ = storage.insert_survey_candidate(id, candidate);
    }
    let persisted = storage
        .finish_survey_session(id, outcome, now_ms(), &diagnostics)
        .is_ok();
    send(
        channel,
        SurveyEvent::Ended {
            run_id: id.into(),
            outcome: if persisted {
                outcome.into()
            } else {
                "failed".into()
            },
            windows,
            candidates,
            journal_persisted: persisted,
            diagnostic_tail: diagnostics,
        },
    );
    manager.clear(id);
}

fn acquire_window(
    index: u32,
    center: u64,
    rate: u64,
    dwell: u64,
    cancel: Arc<AtomicBool>,
) -> Result<Vec<u8>, String> {
    let executable = std::env::var("RF_POKEDEX_TEST_RTL_SDR").unwrap_or_else(|_| "rtl_sdr".into());
    let mut child = Command::new(executable)
        .args([
            "-f",
            &center.to_string(),
            "-s",
            &rate.to_string(),
            "-d",
            &index.to_string(),
            "-n",
            &(rate * dwell).to_string(),
            "-",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("rtl_sdr could not start: {e}"))?;
    let mut stdout = child
        .stdout
        .take()
        .ok_or("rtl_sdr stdout was unavailable")?;
    let (bytes_tx, bytes_rx) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let result = stdout
            .take(MAX_WINDOW_BYTES + 1)
            .read_to_end(&mut bytes)
            .map(|_| bytes);
        let _ = bytes_tx.send(result);
    });
    let deadline = Instant::now() + Duration::from_secs(dwell + 5);
    let bytes = loop {
        if cancel.load(Ordering::Acquire) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("survey canceled".into());
        }
        if let Ok(bytes) = bytes_rx.recv_timeout(Duration::from_millis(25)) {
            break bytes.map_err(|e| e.to_string())?;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err("survey window timed out".into());
        }
    };
    let status = child.wait().map_err(|e| e.to_string())?;
    let expected = rate * dwell * 2;
    if !status.success() || bytes.len() as u64 != expected {
        return Err(format!(
            "rtl_sdr returned {} bytes and exit code {:?}",
            bytes.len(),
            status.code()
        ));
    }
    Ok(bytes)
}

fn decode_cu8(bytes: &[u8]) -> Vec<Complex<f32>> {
    bytes
        .chunks_exact(2)
        .map(|c| Complex::new((c[0] as f32 - 127.5) / 127.5, (c[1] as f32 - 127.5) / 127.5))
        .collect()
}

pub fn detect_candidates(
    samples: &[Complex<f32>],
    center: u64,
    rate: u64,
    window_index: usize,
) -> Vec<SurveyCandidate> {
    group_candidates(detect_measurements(samples, center, rate, 0, window_index))
}

fn detect_measurements(
    samples: &[Complex<f32>],
    center: u64,
    rate: u64,
    pass_index: usize,
    window_index: usize,
) -> Vec<SurveyMeasurement> {
    if samples.len() < SURVEY_FFT_SIZE {
        return Vec::new();
    }
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(SURVEY_FFT_SIZE);
    let mut buffer = samples[..SURVEY_FFT_SIZE].to_vec();
    for (i, value) in buffer.iter_mut().enumerate() {
        *value *= 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / SURVEY_FFT_SIZE as f32).cos();
    }
    fft.process(&mut buffer);
    let powers: Vec<f32> = buffer
        .iter()
        .map(|value| 10.0 * value.norm_sqr().max(1e-12).log10())
        .collect();
    let mut sorted = powers.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let background = sorted[sorted.len() / 2];
    let bin = rate as f64 / SURVEY_FFT_SIZE as f64;
    powers
        .iter()
        .enumerate()
        .filter_map(|(i, level)| {
            let offset_bins = if i < SURVEY_FFT_SIZE / 2 {
                i as isize
            } else {
                i as isize - SURVEY_FFT_SIZE as isize
            };
            let offset = offset_bins as f64 * bin;
            if offset.abs() < bin * 3.0 || offset.abs() > rate as f64 * 0.44 {
                return None;
            }
            let prominence = *level - background;
            (prominence >= 12.0).then(|| {
                let frequency = (center as f64 + offset).round() as u64;
                SurveyMeasurement {
                    measurement_id: format!("measurement-{pass_index}-{window_index}-{i}"),
                    source_candidate_id: format!("survey-{pass_index}-{window_index}-{i}"),
                    pass_index,
                    window_index,
                    center_frequency_hz: frequency,
                    region_start_hz: frequency.saturating_sub(bin as u64),
                    region_end_hz: frequency.saturating_add(bin as u64),
                    relative_level_db: *level,
                    prominence_db: prominence,
                    bin_resolution_hz: bin,
                }
            })
        })
        .collect()
}

pub fn group_candidates(mut measurements: Vec<SurveyMeasurement>) -> Vec<SurveyCandidate> {
    measurements.sort_by_key(|m| (m.region_start_hz, m.region_end_hz, m.measurement_id.clone()));
    let mut groups: Vec<Vec<SurveyMeasurement>> = Vec::new();
    for measurement in measurements {
        if let Some(group) = groups.last_mut() {
            let group_end = group.iter().map(|m| m.region_end_hz).max().unwrap_or(0);
            if measurement.region_start_hz <= group_end {
                group.push(measurement);
                continue;
            }
        }
        groups.push(vec![measurement]);
    }
    groups.into_iter().enumerate().map(|(index, measurements)| {
        let strongest = measurements.iter().max_by(|a, b| a.prominence_db.total_cmp(&b.prominence_db)).expect("group is non-empty");
        let window_indices = measurements.iter().map(|m| m.window_index).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        let observed_passes = measurements.iter().map(|m| m.pass_index).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        SurveyCandidate { candidate_id: format!("candidate-group-{index}"), center_frequency_hz: strongest.center_frequency_hz, region_start_hz: measurements.iter().map(|m| m.region_start_hz).min().unwrap_or(strongest.region_start_hz), region_end_hz: measurements.iter().map(|m| m.region_end_hz).max().unwrap_or(strongest.region_end_hz), relative_level_db: measurements.iter().map(|m| m.relative_level_db).fold(f32::MIN, f32::max), prominence_db: measurements.iter().map(|m| m.prominence_db).fold(f32::MIN, f32::max), bin_resolution_hz: strongest.bin_resolution_hz, window_indices, explanation: "Grouped measured FFT activity whose frequency intervals overlap. This is not a confirmed transmitter or protocol.".into(), limitations: vec!["relative and uncalibrated level".into(), "grouping is limited by FFT resolution and measured window overlap".into(), "short dwell and coverage gaps can miss intermittent activity".into(), "not a station, device, modulation, or protocol identification".into()], measurements, observed_passes, within_requested_range: true }
    }).collect()
}

fn group_for_run(
    run_id: &str,
    measurements: Vec<SurveyMeasurement>,
    start_frequency_hz: u64,
    end_frequency_hz: u64,
) -> Vec<SurveyCandidate> {
    let mut candidates = group_candidates(measurements);
    for candidate in &mut candidates {
        candidate.candidate_id = format!("{run_id}-{}", candidate.candidate_id);
        candidate.within_requested_range = candidate.region_end_hz >= start_frequency_hz
            && candidate.region_start_hz <= end_frequency_hz;
    }
    candidates
}

fn revalidate(
    selected: &ReceiverDescriptor,
    scan: &ReceiverScan,
) -> Result<ReceiverDescriptor, String> {
    let serial = selected
        .usb
        .serial
        .as_deref()
        .ok_or("receiver serial is unavailable")?;
    let matches: Vec<_> = scan
        .receivers
        .iter()
        .filter(|r| r.usb.serial.as_deref() == Some(serial))
        .collect();
    if matches.len() != 1
        || matches[0].identity.quality != IdentityQuality::UniqueSerial
        || matches[0].name != selected.name
        || matches[0].usb.product != selected.usb.product
    {
        return Err(
            "receiver identity is missing, ambiguous, or changed; rescan and select again".into(),
        );
    }
    Ok(matches[0].clone())
}
fn send(channel: &Channel<SurveyEvent>, event: SurveyEvent) {
    let _ = channel.send(event);
}
fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validation_maps_small_range_to_overlapping_windows() {
        let request = SurveyRequest {
            receiver: panic_receiver(),
            start_frequency_hz: 96_000_000,
            end_frequency_hz: 99_000_000,
            dwell_seconds: 1,
            sample_rate_hz: None,
            passes: 1,
        };
        let plan = validate(&request).unwrap();
        assert!(plan.center_frequencies_hz.len() >= 3);
        assert_eq!(plan.sample_rate_hz, SURVEY_SAMPLE_RATE_HZ);
    }
    #[test]
    fn noise_only_does_not_create_candidates() {
        let samples = vec![Complex::new(0.001, 0.001); SURVEY_FFT_SIZE];
        assert!(detect_candidates(&samples, 100_000_000, SURVEY_SAMPLE_RATE_HZ, 0).is_empty());
    }
    #[test]
    fn known_tone_maps_to_absolute_frequency_and_skips_dc() {
        let samples: Vec<_> = (0..SURVEY_FFT_SIZE)
            .map(|n| {
                let phase = std::f32::consts::TAU * 37.0 * n as f32 / SURVEY_FFT_SIZE as f32;
                Complex::new(phase.cos(), phase.sin())
            })
            .collect();
        let candidates = detect_candidates(&samples, 100_000_000, SURVEY_SAMPLE_RATE_HZ, 2);
        assert!(candidates.iter().any(|c| c.center_frequency_hz
            == 100_000_000 + 37 * (SURVEY_SAMPLE_RATE_HZ / SURVEY_FFT_SIZE as u64)));
    }

    #[test]
    fn overlapping_peaks_form_one_group_and_keep_raw_measurements() {
        let measurements = vec![
            measurement("a", 0, 100_000_000, 100_000_000, 100_002_000),
            measurement("b", 0, 100_001_000, 100_001_000, 100_003_000),
            measurement("c", 0, 100_010_000, 100_010_000, 100_012_000),
        ];
        let groups = group_candidates(measurements);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].measurements.len(), 2);
        assert_eq!(groups[0].region_start_hz, 100_000_000);
        assert_eq!(groups[0].region_end_hz, 100_003_000);
    }

    #[test]
    fn repeated_measurements_report_intermitttent_passes_without_merging_distant_activity() {
        let groups = group_candidates(vec![
            measurement_with_pass("a", 0, 101_000_000, 101_000_000, 101_002_000),
            measurement_with_pass("b", 2, 101_000_500, 101_000_500, 101_002_500),
            measurement_with_pass("c", 1, 101_010_000, 101_010_000, 101_012_000),
        ]);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].observed_passes, vec![0, 2]);
        assert_eq!(groups[0].measurements.len(), 2);
    }
    #[test]
    fn resource_limit_rejects_large_range() {
        let mut request = SurveyRequest {
            receiver: panic_receiver(),
            start_frequency_hz: 1,
            end_frequency_hz: MAX_RANGE_HZ + 2,
            dwell_seconds: 1,
            sample_rate_hz: None,
            passes: 1,
        };
        assert!(validate(&request).is_err());
        request.end_frequency_hz = 10_000_000;
        request.dwell_seconds = MAX_TOTAL_DWELL_SECONDS;
        assert!(validate(&request).is_err());
    }

    #[test]
    fn repeated_passes_share_the_existing_sample_budget() {
        let request = SurveyRequest {
            receiver: panic_receiver(),
            start_frequency_hz: 96_000_000,
            end_frequency_hz: 99_000_000,
            dwell_seconds: 1,
            sample_rate_hz: None,
            passes: MAX_PASSES,
        };
        let plan = validate(&request).unwrap();
        assert_eq!(plan.passes, MAX_PASSES);
        assert_eq!(
            plan.estimated_total_seconds,
            plan.center_frequencies_hz.len() as u64 * MAX_PASSES as u64
        );
        let mut too_many = request;
        too_many.passes = MAX_PASSES + 1;
        assert!(validate(&too_many).is_err());
    }

    #[test]
    fn narrow_range_centers_one_wide_window_and_marks_out_of_range_activity() {
        let request = SurveyRequest {
            receiver: panic_receiver(),
            start_frequency_hz: 433_700_000,
            end_frequency_hz: 434_100_000,
            dwell_seconds: 2,
            sample_rate_hz: None,
            passes: 1,
        };
        let plan = validate(&request).unwrap();
        assert_eq!(plan.center_frequencies_hz, vec![433_900_000]);
        assert!(
            plan.center_frequencies_hz[0] - SURVEY_SAMPLE_RATE_HZ / 2 < request.start_frequency_hz
        );
        assert!(
            plan.center_frequencies_hz[0] + SURVEY_SAMPLE_RATE_HZ / 2 > request.end_frequency_hz
        );
        let groups = group_for_run(
            "narrow",
            vec![measurement(
                "outside",
                0,
                434_200_000,
                434_199_000,
                434_201_000,
            )],
            request.start_frequency_hz,
            request.end_frequency_hz,
        );
        assert_eq!(groups.len(), 1);
        assert!(!groups[0].within_requested_range);
    }

    #[test]
    fn lifecycle_events_serialize_to_the_frontend_contract() {
        let receiver = panic_receiver();
        let plan = validate(&SurveyRequest {
            receiver: receiver.clone(),
            start_frequency_hz: 96_000_000,
            end_frequency_hz: 99_000_000,
            dwell_seconds: 1,
            sample_rate_hz: None,
            passes: 1,
        })
        .unwrap();
        let window = SurveyWindow {
            pass_index: 0,
            window_index: 0,
            center_frequency_hz: 97_000_000,
            coverage_start_hz: 96_500_000,
            coverage_end_hz: 97_500_000,
            started_at_ms: 1,
            ended_at_ms: 2,
            dwell_seconds: 1,
            sample_count: 1024,
            actual_bytes: 2048,
            status: "measured".into(),
            diagnostic: None,
        };
        let candidate = SurveyCandidate {
            candidate_id: "candidate-0".into(),
            center_frequency_hz: 97_000_000,
            region_start_hz: 96_999_000,
            region_end_hz: 97_001_000,
            relative_level_db: 8.5,
            prominence_db: 5.0,
            bin_resolution_hz: 1000.0,
            window_indices: vec![0],
            explanation: "measured fixture activity".into(),
            limitations: vec!["relative level".into()],
            measurements: Vec::new(),
            observed_passes: vec![0],
            within_requested_range: true,
        };
        let events = vec![
            SurveyEvent::Stage {
                run_id: "survey-1".into(),
                stage: "preflight".into(),
                message: "ready".into(),
            },
            SurveyEvent::Started {
                run_id: "survey-1".into(),
                receiver,
                plan,
                total_windows: 1,
                estimated_total_seconds: 1,
            },
            SurveyEvent::Window {
                run_id: "survey-1".into(),
                window: window.clone(),
                completed_windows: 1,
                total_windows: 1,
            },
            SurveyEvent::Candidate {
                run_id: "survey-1".into(),
                candidate: candidate.clone(),
            },
            SurveyEvent::Ended {
                run_id: "survey-1".into(),
                outcome: "ended".into(),
                windows: vec![window],
                candidates: vec![candidate],
                journal_persisted: true,
                diagnostic_tail: vec!["complete".into()],
            },
        ];
        for event in events {
            let value = serde_json::to_value(event).unwrap();
            let data = value.get("data").unwrap();
            assert!(data.get("runId").is_some());
            assert!(data.get("run_id").is_none());
        }
    }

    fn panic_receiver() -> ReceiverDescriptor {
        serde_json::from_value(serde_json::json!({"index":0,"name":"test","usb":{"manufacturer":"test","product":"test","serial":"S","read_error":null},"identity":{"quality":"unique_serial","selection_field":"usb_serial","selection_value":"S","warning":null}})).unwrap()
    }

    fn measurement(id: &str, pass: usize, center: u64, start: u64, end: u64) -> SurveyMeasurement {
        measurement_with_pass(id, pass, center, start, end)
    }

    fn measurement_with_pass(
        id: &str,
        pass: usize,
        center: u64,
        start: u64,
        end: u64,
    ) -> SurveyMeasurement {
        SurveyMeasurement {
            measurement_id: id.into(),
            source_candidate_id: format!("source-{id}"),
            pass_index: pass,
            window_index: pass,
            center_frequency_hz: center,
            region_start_hz: start,
            region_end_hz: end,
            relative_level_db: 10.0,
            prominence_db: 12.0,
            bin_resolution_hz: 1000.0,
        }
    }
}
