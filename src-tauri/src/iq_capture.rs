use crate::receiver_discovery::{
    IdentityQuality, LibRtlSdrEnumerator, ReceiverDescriptor, ReceiverScan, discover_receivers,
};
use crate::receiver_ownership::{ReceiverLease, ReceiverOwnership};
use crate::spectrum_lab::{CaptureQuality, ImportRequest, LabCapture, import_live_capture, quality_report};
use crate::storage::JournalStore;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::ipc::Channel;

pub const IQ_SAMPLE_RATE_HZ: u64 = 1_024_000;
pub const NOAA_TUNING_FREQUENCY_HZ: u64 = 162_350_000;
pub const NOAA_CHANNEL_FREQUENCY_HZ: u64 = 162_450_000;
const MAX_CAPTURE_OVERFLOW_BYTES: u64 = 64 * 1024;
const MAX_DIAGNOSTIC_BYTES: usize = 64 * 1024;
const CAPTURE_DEADLINE_GRACE_SECONDS: u64 = 5;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum CaptureGain {
    Automatic,
    Manual { #[serde(rename= "gainDb", alias = "gain_db")] gain_db: f64 },
}

impl Default for CaptureGain {
    fn default() -> Self { Self::Automatic }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CaptureRequest {
    pub receiver: ReceiverDescriptor,
    pub center_frequency_hz: u64,
    pub duration_seconds: u64,
    pub sample_rate_hz: Option<u64>,
    #[serde(default)]
    pub gain: CaptureGain,
    #[serde(default)]
    pub approval_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentCaptureProposal {
    pub investigation_id: String,
    pub experiment_id: Option<String>,
    pub purpose: String,
    pub center_frequency_hz: u64,
    pub duration_seconds: u64,
    pub sample_rate_hz: Option<u64>,
    pub receiver_serial: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovedCapture {
    pub approval_token: String,
    pub proposal: AgentCaptureProposal,
    pub request: CaptureRequest,
    pub expected_bytes: u64,
}

pub(crate) fn validate_agent_capture_proposal(
    manager: &IqCaptureManager,
    proposal: &AgentCaptureProposal,
) -> Result<CaptureRequest, CaptureError> {
    if proposal.investigation_id.trim().is_empty() || proposal.purpose.trim().is_empty() {
        return Err(CaptureError::InvalidConfiguration {
            message: "investigation and research purpose are required before approval".into(),
        });
    }
    if manager
        .storage
        .get_investigation(&proposal.investigation_id)
        .map_err(|message| CaptureError::Internal { message })?
        .is_none()
    {
        return Err(CaptureError::InvalidConfiguration {
            message: format!(
                "investigation '{}' does not exist; retrieve a real investigationId from research tools",
                proposal.investigation_id
            ),
        });
    }
    if let Some(experiment_id) = proposal.experiment_id.as_deref() {
        let belongs = manager
            .storage
            .with_connection(|connection| {
                connection
                    .query_row(
                        "SELECT COUNT(*) FROM research_experiments WHERE experiment_id=?1 AND investigation_id=?2",
                        rusqlite::params![experiment_id, proposal.investigation_id],
                        |row| row.get::<_, i64>(0),
                    )
                    .map_err(|error| error.to_string())
            })
            .map_err(|message| CaptureError::Internal { message })?;
        if belongs != 1 {
            return Err(CaptureError::InvalidConfiguration {
                message: format!(
                    "experiment '{}' does not belong to investigation '{}'",
                    experiment_id, proposal.investigation_id
                ),
            });
        }
    }
    let serial = proposal
        .receiver_serial
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| CaptureError::InvalidConfiguration {
            message: "receiverSerial is required and must be a uniquely identified connected receiver".into(),
        })?;
    let request_without_receiver = CaptureRequest {
        receiver: ReceiverDescriptor {
            index: 0,
            name: None,
            usb: crate::receiver_discovery::UsbDescriptor {
                manufacturer: None,
                product: None,
                serial: Some(serial.into()),
                read_error: None,
            },
            identity: crate::receiver_discovery::ReceiverIdentity {
                quality: IdentityQuality::UniqueSerial,
                selection_field: crate::receiver_discovery::SelectionField::UsbSerial,
                selection_value: Some(serial.into()),
                warning: None,
            },
            gain_capabilities: None,
        },
        center_frequency_hz: proposal.center_frequency_hz,
        duration_seconds: proposal.duration_seconds,
        sample_rate_hz: proposal.sample_rate_hz,
        gain: CaptureGain::Automatic,
        approval_token: None,
    };
    let mut scan = discover_receivers(&LibRtlSdrEnumerator::default()).map_err(|error| CaptureError::ReceiverBlocked { message: error.to_string() })?;
    crate::receiver_discovery::attach_gain_capabilities_for_capture(&mut scan);
    let matches = scan
        .receivers
        .into_iter()
        .filter(|receiver| receiver.usb.serial.as_deref() == Some(serial))
        .collect::<Vec<_>>();
    if matches.len() != 1 {
        return Err(CaptureError::ReceiverBlocked {
            message: format!(
                "receiver '{}' is unavailable or ambiguous; retrieve a current serial with list_receivers and review the plan",
                serial
            ),
        });
    }
    let receiver = matches.into_iter().next().expect("one receiver match was checked");
    let request = CaptureRequest { receiver, ..request_without_receiver };
    validate(&request)?;
    Ok(request)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapturePlan {
    pub engine: String,
    pub profile_id: String,
    pub profile_version: u32,
    pub frequencies_hz: Vec<u64>,
    pub hopping: bool,
    pub dwell_seconds: Option<u64>,
    pub duration_seconds: u64,
    pub sample_rate_hz: Option<u64>,
    pub coverage_kind: String,
    pub coverage_note: String,
    pub provenance_note: Option<String>,
    pub gain: CaptureGain,
    pub command_args: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "event",
    content = "data"
)]
pub enum CaptureEvent {
    Stage {
        run_id: String,
        stage: String,
        elapsed_ms: u64,
        message: String,
    },
    Started {
        run_id: String,
        receiver: ReceiverDescriptor,
        plan: CapturePlan,
        expected_bytes: u64,
    },
    Progress {
        run_id: String,
        bytes: u64,
        expected_bytes: u64,
    },
    Diagnostic {
        run_id: String,
        stream: String,
        message: String,
    },
    Ended {
        run_id: String,
        outcome: String,
        exit_code: Option<i32>,
        actual_bytes: u64,
        expected_bytes: u64,
        capture: Option<LabCapture>,
        journal_persisted: bool,
        journal_error: Option<String>,
        diagnostic_tail: Vec<String>,
        quality: Option<CaptureQuality>,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum CaptureError {
    AlreadyRunning,
    ReceiverBlocked { message: String },
    InvalidConfiguration { message: String },
    Internal { message: String },
}
impl std::fmt::Display for CaptureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AlreadyRunning => write!(f, "an I/Q capture is already running"),
            Self::ReceiverBlocked { message }
            | Self::InvalidConfiguration { message }
            | Self::Internal { message } => f.write_str(message),
        }
    }
}
impl std::error::Error for CaptureError {}

struct Session {
    run_id: String,
    stop: mpsc::Sender<()>,
    cancel: Arc<AtomicBool>,
    _lease: ReceiverLease,
}
#[derive(Clone)]
pub struct IqCaptureManager {
    session: Arc<Mutex<Option<Session>>>,
    storage: Arc<JournalStore>,
    ownership: ReceiverOwnership,
    approvals: Arc<Mutex<HashMap<String, CaptureRequest>>>,
}
impl IqCaptureManager {
    pub fn with_storage_and_ownership(storage: JournalStore, ownership: ReceiverOwnership) -> Self {
        Self {
            session: Arc::new(Mutex::new(None)),
            storage: Arc::new(storage),
            ownership,
            approvals: Arc::new(Mutex::new(HashMap::new())),
        }
    }
    fn stop(&self) {
        if let Ok(active) = self.session.lock() {
            if let Some(session) = active.as_ref() {
                session.cancel.store(true, Ordering::Release);
                let _ = session.stop.send(());
            }
        }
        let deadline = Instant::now() + Duration::from_secs(6);
        while Instant::now() < deadline && self.session.lock().map(|v| v.is_some()).unwrap_or(true)
        {
            thread::sleep(Duration::from_millis(20));
        }
    }
    fn clear(&self, run_id: &str) {
        if let Ok(mut active) = self.session.lock() {
            if active.as_ref().is_some_and(|s| s.run_id == run_id) {
                *active = None;
            }
        }
    }
    pub fn shutdown(&self) {
        self.stop();
    }
}

pub fn shutdown(manager: &IqCaptureManager) {
    manager.shutdown();
}

fn consume_approval(
    approvals: &Mutex<HashMap<String, CaptureRequest>>,
    request: &CaptureRequest,
) -> Result<(), CaptureError> {
    let Some(token) = request.approval_token.as_deref() else {
        return Ok(());
    };
    let approved = approvals
        .lock()
        .map_err(|_| CaptureError::Internal { message: "capture approval state is unavailable".into() })?
        .remove(token);
    let Some(approved) = approved else {
        return Err(CaptureError::InvalidConfiguration { message: "capture approval is missing, expired, or already used".into() });
    };
    if approved != request.clone() {
        return Err(CaptureError::InvalidConfiguration { message: "capture request no longer matches the approved plan".into() });
    }
    Ok(())
}

// The lease is retained in the manager session. This helper keeps the ownership and
// lifecycle reservation atomic while allowing the worker to own the process.
fn reserve_session(
    manager: &IqCaptureManager,
    run_id: String,
) -> Result<(mpsc::Receiver<()>, Arc<AtomicBool>), CaptureError> {
    let mut active = manager.session.lock().map_err(|_| CaptureError::Internal {
        message: "capture session lock is unavailable".into(),
    })?;
    if active.is_some() {
        return Err(CaptureError::AlreadyRunning);
    }
    let lease = manager
        .ownership
        .reserve()
        .map_err(|message| CaptureError::ReceiverBlocked { message })?;
    let (tx, rx) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    *active = Some(Session {
        run_id,
        stop: tx,
        cancel: cancel.clone(),
        _lease: lease,
    });
    Ok((rx, cancel))
}

#[tauri::command]
pub async fn start_iq_capture(
    state: tauri::State<'_, IqCaptureManager>,
    request: CaptureRequest,
    channel: Channel<CaptureEvent>,
) -> Result<String, CaptureError> {
    consume_approval(&state.approvals, &request)?;
    let plan = validate(&request)?;
    let run_id = format!("iq-{}-{}", now_ms(), std::process::id());
    let (stop_rx, cancel) = reserve_session(state.inner(), run_id.clone())?;
    let requested = serde_json::json!({ "centerFrequencyHz": request.center_frequency_hz, "durationSeconds": request.duration_seconds, "sampleRateHz": IQ_SAMPLE_RATE_HZ, "gain": request.gain });
    if let Err(message) = state.storage.create_session_with_metadata(
        &run_id,
        "iq_capture_live",
        "rtl_sdr",
        &request.receiver,
        now_ms() as i64,
        request.center_frequency_hz,
        request.duration_seconds,
        &requested,
        &serde_json::to_value(&plan).unwrap(),
    ) {
        state.clear(&run_id);
        return Err(CaptureError::Internal { message });
    }
    let manager = state.inner().clone();
    let storage = manager.storage.clone();
    let receiver = request.receiver;
    let return_id = run_id.clone();
    thread::spawn(move || {
        run_capture(
            &manager, storage, receiver, plan, run_id, stop_rx, cancel, channel,
        );
    });
    Ok(return_id)
}

#[tauri::command]
pub async fn approve_agent_capture(
    state: tauri::State<'_, IqCaptureManager>,
    proposal: AgentCaptureProposal,
) -> Result<ApprovedCapture, CaptureError> {
    let manager = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let request_without_token = validate_agent_capture_proposal(&manager, &proposal)?;
        let token = format!("agent-approval-{}-{}", now_ms(), std::process::id());
        let request = CaptureRequest { approval_token: Some(token.clone()), ..request_without_token };
        let expected_bytes = expected_bytes(proposal.duration_seconds);
        manager.approvals.lock().map_err(|_| CaptureError::Internal { message: "capture approval state is unavailable".into() })?.insert(token.clone(), request.clone());
        Ok(ApprovedCapture { approval_token: token, proposal, request, expected_bytes })
    }).await.map_err(|error| CaptureError::Internal { message: error.to_string() })?
}

#[tauri::command]
pub async fn stop_iq_capture(
    state: tauri::State<'_, IqCaptureManager>,
) -> Result<(), CaptureError> {
    let manager = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || manager.stop())
        .await
        .map_err(|e| CaptureError::Internal {
            message: e.to_string(),
        })?;
    Ok(())
}

fn validate(request: &CaptureRequest) -> Result<CapturePlan, CaptureError> {
    if request.center_frequency_hz == 0 || request.center_frequency_hz > 6_000_000_000 {
        return Err(CaptureError::InvalidConfiguration { message: "center frequency must be between 1 Hz and the safety limit of 6 GHz; rtl_sdr still validates tuner acceptance".into() });
    }
    if request.sample_rate_hz.unwrap_or(IQ_SAMPLE_RATE_HZ) != IQ_SAMPLE_RATE_HZ {
        return Err(CaptureError::InvalidConfiguration {
            message: "only the verified 1.024 MS/s cu8 capture rate is supported".into(),
        });
    }
    if !matches!(request.duration_seconds, 1 | 5 | 10) {
        return Err(CaptureError::InvalidConfiguration {
            message: "capture duration must be 1, 5, or 10 seconds".into(),
        });
    }
    if request.receiver.identity.quality != IdentityQuality::UniqueSerial
        || request.receiver.usb.serial.as_deref().is_none()
    {
        return Err(CaptureError::ReceiverBlocked {
            message: "select a receiver with a unique USB serial before capturing".into(),
        });
    }
    if let CaptureGain::Manual { gain_db } = &request.gain {
        if !gain_db.is_finite() {
            return Err(CaptureError::InvalidConfiguration { message: "manual gain must be a finite supported tuner value".into() });
        }
        let supported = request.receiver.gain_capabilities.as_ref().and_then(|caps| caps.supported_gains_db.as_ref()).ok_or_else(|| CaptureError::InvalidConfiguration { message: "manual gain is unavailable because this receiver has no known tuner gain capabilities".into() })?;
        if !supported.iter().any(|supported_gain| (*supported_gain - *gain_db).abs() < 0.001) {
            return Err(CaptureError::InvalidConfiguration { message: format!("manual gain {gain_db:.1} dB is not supported by the selected receiver") });
        }
    }
    let gain = request.gain.clone();
    Ok(CapturePlan { engine: "rtl_sdr".into(), profile_id: "iq_capture_cu8".into(), profile_version: 2, frequencies_hz: vec![request.center_frequency_hz], hopping: false, dwell_seconds: None, duration_seconds: request.duration_seconds, sample_rate_hz: Some(IQ_SAMPLE_RATE_HZ), coverage_kind: "fixed_center_frequency".into(), coverage_note: "The center frequency is the receiver tuning center; a signal channel can be offset within the sampled bandwidth.".into(), provenance_note: Some("Live rtl_sdr bytes; no signal identity or decoder result is inferred. Gain is requested configuration; applied tuner state is not independently verified.".into()), gain, command_args: build_argv(request.receiver.index, request.center_frequency_hz, request.duration_seconds, &request.gain) })
}

pub fn build_argv(
    receiver_index: u32,
    center_frequency_hz: u64,
    duration_seconds: u64,
    gain: &CaptureGain,
) -> Vec<String> {
    vec![
        "-f".into(),
        center_frequency_hz.to_string(),
        "-s".into(),
        IQ_SAMPLE_RATE_HZ.to_string(),
        "-d".into(),
        receiver_index.to_string(),
        "-g".into(),
        match gain {
            CaptureGain::Automatic => "0".into(),
            CaptureGain::Manual { gain_db } => format!("{gain_db:.1}"),
        },
        "-n".into(),
        (IQ_SAMPLE_RATE_HZ * duration_seconds).to_string(),
        "-".into(),
    ]
}
pub fn expected_bytes(duration_seconds: u64) -> u64 {
    IQ_SAMPLE_RATE_HZ * duration_seconds * 2
}

fn run_capture(
    manager: &IqCaptureManager,
    storage: Arc<JournalStore>,
    selected: ReceiverDescriptor,
    mut plan: CapturePlan,
    run_id: String,
    stop_rx: mpsc::Receiver<()>,
    cancel: Arc<AtomicBool>,
    channel: Channel<CaptureEvent>,
) {
    let expected = expected_bytes(plan.duration_seconds);
    send(
        &channel,
        CaptureEvent::Stage {
            run_id: run_id.clone(),
            stage: "preflight".into(),
            elapsed_ms: 0,
            message: "Revalidating the selected receiver immediately before acquisition.".into(),
        },
    );
    let mut scan = match discover_receivers(&LibRtlSdrEnumerator::default()) {
        Ok(scan) => scan,
        Err(error) => {
            finish_failure(
                &storage,
                &channel,
                &run_id,
                error.to_string(),
                expected,
                0,
                None,
            );
            manager.clear(&run_id);
            return;
        }
    };

    crate::receiver_discovery::attach_gain_capabilities_for_capture(&mut scan);

    let receiver = match revalidate(&selected, &scan) {
        Ok(receiver) => receiver,
        Err(error) => {
            finish_failure(
                &storage,
                &channel,
                &run_id,
                error.to_string(),
                expected,
                0,
                None,
            );
            manager.clear(&run_id);
            return;
        }
    };
    if let Err(error) = validate(&CaptureRequest {
        receiver: receiver.clone(),
        center_frequency_hz: plan.frequencies_hz[0],
        duration_seconds: plan.duration_seconds,
        sample_rate_hz: plan.sample_rate_hz,
        gain: plan.gain.clone(),
        approval_token: None,
    }) {
        finish_failure(&storage, &channel, &run_id, error.to_string(), expected, 0, None);
        manager.clear(&run_id);
        return;
    }
    plan.command_args = build_argv(
        receiver.index,
        plan.frequencies_hz[0],
        plan.duration_seconds,
        &plan.gain,
    );
    if let Err(error) = storage.update_effective_plan(&run_id, &serde_json::to_value(&plan).unwrap()) {
        finish_failure(&storage, &channel, &run_id, format!("Journal command configuration could not be persisted: {error}"), expected, 0, None);
        manager.clear(&run_id);
        return;
    }
    if cancel.load(Ordering::Acquire) || stop_rx.try_recv().is_ok() {
        finish_stopped(
            &storage,
            &channel,
            &run_id,
            "capture cancelled before rtl_sdr start".into(),
            expected,
        );
        manager.clear(&run_id);
        return;
    }
    let stage = storage
        .lab_capture_path(&run_id)
        .map(|path| path.with_extension("iq.part"));
    let staging = match stage {
        Ok(path) => path,
        Err(error) => {
            finish_failure(&storage, &channel, &run_id, error, expected, 0, None);
            manager.clear(&run_id);
            return;
        }
    };
    let _ = fs::remove_file(&staging);
    let executable = std::env::var("RF_POKEDEX_TEST_RTL_SDR").unwrap_or_else(|_| "rtl_sdr".into());
    let mut child = match Command::new(executable)
        .args(&plan.command_args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(error) => {
            finish_failure(
                &storage,
                &channel,
                &run_id,
                format!("rtl_sdr could not start: {error}"),
                expected,
                0,
                None,
            );
            manager.clear(&run_id);
            return;
        }
    };
    if let Err(error) = storage.mark_started(&run_id, "rtl_sdr", &receiver, now_ms()) {
        let _ = terminate(&mut child);
        finish_failure(
            &storage,
            &channel,
            &run_id,
            format!("Journal start could not be persisted: {error}"),
            expected,
            0,
            None,
        );
        manager.clear(&run_id);
        return;
    }
    send(
        &channel,
        CaptureEvent::Started {
            run_id: run_id.clone(),
            receiver: receiver.clone(),
            plan: plan.clone(),
            expected_bytes: expected,
        },
    );
    let process = supervise_child(
        &mut child,
        &staging,
        expected,
        plan.duration_seconds,
        stop_rx,
        cancel.clone(),
    );
    let status = process.status;
    let actual = process.actual_bytes;
    let diagnostics = process.diagnostics;
    if !diagnostics.trim().is_empty() {
        send(
            &channel,
            CaptureEvent::Diagnostic {
                run_id: run_id.clone(),
                stream: "stderr".into(),
                message: diagnostics.trim().into(),
            },
        );
        let _ = storage.record_diagnostic(&run_id, "stderr", diagnostics.trim(), now_ms() as i64);
    }
    send(
        &channel,
        CaptureEvent::Progress {
            run_id: run_id.clone(),
            bytes: actual,
            expected_bytes: expected,
        },
    );
    let exit_code = status.as_ref().and_then(|value| value.code());
    let natural_complete = !process.stop_requested
        && !process.timed_out
        && status
            .as_ref()
            .is_some_and(std::process::ExitStatus::success)
        && actual == expected;
    let outcome = classify_capture_outcome(
        natural_complete,
        cancel.load(Ordering::Acquire),
        process.stop_requested,
        process.timed_out,
        actual,
        expected,
    );
    let mut capture = None;
    let mut quality = None;
    let mut error = None;
    if natural_complete {
        match fs::read(&staging).map_err(|e| e.to_string()).and_then(|bytes| {
                quality = Some(quality_report(&bytes, "cu8")?);
                import_live_capture(
                    &storage,
                    ImportRequest {
                        metadata_json: None,
                        metadata_name: "".into(),
                        data_bytes: bytes,
                        data_name: format!("rtl_sdr live capture {run_id}.cu8"),
                        raw_format: Some("cu8".into()),
                        sample_rate_hz: Some(IQ_SAMPLE_RATE_HZ as f64),
                        center_frequency_hz: Some(plan.frequencies_hz[0] as f64),
                        title: Some("Native rtl_sdr I/Q capture".into()),
                        source_kind: Some("imported_real_user_declared".into()),
                    },
                    &run_id,
                ).and_then(|mut imported| {
                    let gain = match &plan.gain {
                        CaptureGain::Automatic => "automatic (-g 0)".to_owned(),
                        CaptureGain::Manual { gain_db } => format!("manual {gain_db:.1} dB"),
                    };
                    imported.notes = format!("Acquisition gain requested: {gain}. Applied tuner state was not independently verified. Command: rtl_sdr {}", plan.command_args.join(" "));
                    storage.update_lab_capture(&imported)?;
                    Ok(imported)
                })
            }) {
            Ok(value) => {
                capture = Some(value);
            }
            Err(e) => error = Some(format!("Laboratory finalization failed: {e}")),
        }
    }
    let _ = fs::remove_file(&staging);
    let diagnostic_tail = error.clone().into_iter().collect::<Vec<_>>();
    let final_outcome = if error.is_some() { "failed" } else { outcome };
    let ended_at = now_ms();
    let (persisted, journal_error) = if let Some(capture) = &capture {
        match storage.finalize_iq_capture(
            &run_id,
            &capture.capture_id,
            ended_at,
            exit_code,
            &diagnostic_tail,
        ) {
            Ok(()) => (true, None),
            Err(error) => (false, Some(error)),
        }
    } else {
        match storage.finish_session(
            &run_id,
            final_outcome,
            exit_code,
            ended_at,
            &diagnostic_tail,
        ) {
            Ok(()) => (true, None),
            Err(error) => (false, Some(error)),
        }
    };
    send(
        &channel,
        CaptureEvent::Ended {
            run_id: run_id.clone(),
            outcome: if persisted { final_outcome } else { "failed" }.into(),
            exit_code,
            actual_bytes: actual,
            expected_bytes: expected,
            capture,
            journal_persisted: persisted,
            journal_error,
            diagnostic_tail,
            quality,
        },
    );
    manager.clear(&run_id);
}

fn classify_capture_outcome(
    natural_complete: bool,
    cancelled: bool,
    stop_requested: bool,
    timed_out: bool,
    actual_bytes: u64,
    expected_bytes: u64,
) -> &'static str {
    if natural_complete {
        "ended"
    } else if cancelled || stop_requested {
        "stopped"
    } else if timed_out {
        "timeout"
    } else if actual_bytes != expected_bytes {
        "failed"
    } else {
        "failed"
    }
}

fn finish_failure(
    storage: &JournalStore,
    channel: &Channel<CaptureEvent>,
    run_id: &str,
    message: String,
    expected: u64,
    actual: u64,
    capture: Option<LabCapture>,
) {
    let persisted = storage
        .finish_session(
            run_id,
            "failed",
            None,
            now_ms() as i64,
            std::slice::from_ref(&message),
        )
        .is_ok();
    send(
        channel,
        CaptureEvent::Ended {
            run_id: run_id.into(),
            outcome: "failed".into(),
            exit_code: None,
            actual_bytes: actual,
            expected_bytes: expected,
            capture,
            journal_persisted: persisted,
            journal_error: if persisted {
                None
            } else {
                Some("Journal finalization failed".into())
            },
            diagnostic_tail: vec![message],
            quality: None,
        },
    );
}
fn finish_stopped(
    storage: &JournalStore,
    channel: &Channel<CaptureEvent>,
    run_id: &str,
    message: String,
    expected: u64,
) {
    let persisted = storage
        .finish_session(
            run_id,
            "stopped",
            None,
            now_ms() as i64,
            std::slice::from_ref(&message),
        )
        .is_ok();
    send(
        channel,
        CaptureEvent::Ended {
            run_id: run_id.into(),
            outcome: "stopped".into(),
            exit_code: None,
            actual_bytes: 0,
            expected_bytes: expected,
            capture: None,
            journal_persisted: persisted,
            journal_error: if persisted {
                None
            } else {
                Some("Journal finalization failed".into())
            },
            diagnostic_tail: vec![message],
            quality: None,
        },
    );
}
fn revalidate(
    selected: &ReceiverDescriptor,
    scan: &ReceiverScan,
) -> Result<ReceiverDescriptor, CaptureError> {
    let serial = selected
        .usb
        .serial
        .as_deref()
        .ok_or_else(|| CaptureError::ReceiverBlocked {
            message: "selected receiver serial is unavailable".into(),
        })?;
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
        return Err(CaptureError::ReceiverBlocked {
            message: "receiver identity is missing, ambiguous, or changed; rescan and select again"
                .into(),
        });
    }
    Ok(matches[0].clone())
}
fn terminate(child: &mut Child) -> Option<ExitStatus> {
    #[cfg(unix)]
    unsafe {
        let _ = libc::kill(child.id() as libc::pid_t, libc::SIGINT);
    }
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        if let Ok(Some(status)) = child.try_wait() {
            return Some(status);
        }
        thread::sleep(Duration::from_millis(20));
    }
    let _ = child.kill();
    child.wait().ok()
}

struct ProcessResult {
    status: Option<ExitStatus>,
    actual_bytes: u64,
    diagnostics: String,
    stop_requested: bool,
    timed_out: bool,
}

fn supervise_child(
    child: &mut Child,
    staging: &Path,
    expected: u64,
    duration_seconds: u64,
    stop_rx: mpsc::Receiver<()>,
    cancel: Arc<AtomicBool>,
) -> ProcessResult {
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let (bytes_tx, bytes_rx) = mpsc::channel();
    if let Some(mut stdout) = stdout {
        let path = staging.to_path_buf();
        let output_limit = expected.saturating_add(MAX_CAPTURE_OVERFLOW_BYTES);
        thread::spawn(move || {
            let result = (|| {
                let mut file = File::create(path)?;
                let count = copy_capture_output(&mut stdout, &mut file, output_limit)?;
                file.sync_all()?;
                Ok::<u64, io::Error>(count)
            })();
            let _ = bytes_tx.send(result);
        });
    } else {
        let _ = bytes_tx.send(Err(io::Error::new(
            io::ErrorKind::BrokenPipe,
            "rtl_sdr stdout was unavailable",
        )));
    }
    let (diag_tx, diag_rx) = mpsc::channel();
    if let Some(mut stderr) = stderr {
        thread::spawn(move || {
            let text =
                read_bounded_diagnostics(&mut stderr, MAX_DIAGNOSTIC_BYTES).unwrap_or_default();
            let _ = diag_tx.send(text);
        });
    } else {
        let _ = diag_tx.send(String::new());
    }
    let deadline =
        Instant::now() + Duration::from_secs(duration_seconds + CAPTURE_DEADLINE_GRACE_SECONDS);
    let mut stopping = false;
    let mut stop_requested = false;
    let mut timed_out = false;
    let mut status = None;
    loop {
        if !stopping && (cancel.load(Ordering::Acquire) || stop_rx.try_recv().is_ok()) {
            stopping = true;
            stop_requested = true;
            status = terminate(child);
        }
        if status.is_none() {
            status = child.try_wait().ok().flatten();
        }
        if status.is_some() {
            break;
        }
        if Instant::now() >= deadline {
            stopping = true;
            timed_out = true;
            status = terminate(child);
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    if status.is_none() {
        status = child.wait().ok();
    }
    let actual_bytes = bytes_rx
        .recv_timeout(Duration::from_secs(2))
        .ok()
        .and_then(Result::ok)
        .unwrap_or_else(|| {
            fs::metadata(staging)
                .map(|metadata| metadata.len())
                .unwrap_or(0)
        });
    let diagnostics = diag_rx
        .recv_timeout(Duration::from_secs(2))
        .unwrap_or_default();
    ProcessResult {
        status,
        actual_bytes,
        diagnostics,
        stop_requested,
        timed_out,
    }
}
fn send(channel: &Channel<CaptureEvent>, event: CaptureEvent) {
    let _ = channel.send(event);
}
fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

fn copy_capture_output(
    reader: &mut impl Read,
    writer: &mut impl Write,
    limit: u64,
) -> io::Result<u64> {
    let mut buffer = [0_u8; 64 * 1024];
    let mut count = 0_u64;
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            return Ok(count);
        }
        let next = count.saturating_add(read as u64);
        if next > limit {
            let allowed = limit.saturating_sub(count) as usize;
            if allowed > 0 {
                writer.write_all(&buffer[..allowed])?;
            }
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "rtl_sdr output exceeded the bounded capture limit",
            ));
        }
        writer.write_all(&buffer[..read])?;
        count = next;
    }
}

fn read_bounded_diagnostics(reader: &mut impl Read, limit: usize) -> io::Result<String> {
    let mut bytes = Vec::new();
    let mut buffer = [0_u8; 4096];
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        let remaining = limit.saturating_sub(bytes.len());
        bytes.extend_from_slice(&buffer[..read.min(remaining)]);
        if bytes.len() == limit {
            break;
        }
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::receiver_discovery::{GainCapabilities, ReceiverIdentity, SelectionField, UsbDescriptor};
    use crate::spectrum_lab::{ImportRequest, import};
    use crate::storage::{CreateInvestigationRequest, JournalStore};
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "rf-pokedex-iq-{label}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    #[cfg(unix)]
    struct FakeFixture {
        root: PathBuf,
        executable: PathBuf,
    }

    #[cfg(unix)]
    fn fake_rtl_sdr(mode: &str) -> FakeFixture {
        use std::os::unix::fs::PermissionsExt;
        let root = temp_path(mode);
        fs::create_dir(&root).unwrap();
        let path = root.join("rtl_sdr");
        let _legacy_script = format!(
            "#!/bin/sh\ncase {mode:?} in\nexact) dd if=/dev/zero bs=1 count=1024 2>/dev/null ;;\nearly) printf 'fixture failure' >&2; exit 7 ;;\nshort) dd if=/dev/zero bs=1 count=10 2>/dev/null ;;\nsleep) sleep 30 ;;\nesac\n"
        );
        let script = "#!/bin/sh\ncase \"$1\" in\nexact) dd if=/dev/zero bs=1 count=1024 2>/dev/null; exit 0 ;;\nnearly) dd if=/dev/zero bs=1 count=10 2>/dev/null; printf 'fixture failure' >&2; exit 7 ;;\nshort) dd if=/dev/zero bs=1 count=10 2>/dev/null; exit 0 ;;\nfull-failure) dd if=/dev/zero bs=1 count=1024 2>/dev/null; exit 7 ;;\nsleep) sleep 30 ;;\nesac\n";
        let mut file = File::create(&path).unwrap();
        file.write_all(script.as_bytes()).unwrap();
        file.sync_all().unwrap();
        drop(file);
        let mut permissions = fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o700);
        fs::set_permissions(&path, permissions).unwrap();
        FakeFixture {
            root,
            executable: path,
        }
    }

    #[cfg(unix)]
    fn run_fake(
        mode: &str,
        cancel: Option<Arc<AtomicBool>>,
        cancel_delay: Option<Duration>,
    ) -> ProcessResult {
        let fixture = fake_rtl_sdr(mode);
        let staging = fixture.root.join("capture.iq.part");
        let child = Command::new(&fixture.executable)
            .args([mode, "-n", "1024"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let cancellation = cancel.unwrap_or_else(|| Arc::new(AtomicBool::new(false)));
        if let Some(delay) = cancel_delay {
            let cancellation = cancellation.clone();
            thread::spawn(move || {
                thread::sleep(delay);
                cancellation.store(true, Ordering::Release);
            });
        }
        let mut child = child;
        let (_stop_tx, stop_rx) = mpsc::channel::<()>();
        let result = supervise_child(&mut child, &staging, 1024, 1, stop_rx, cancellation);
        drop(child);
        fs::remove_dir_all(fixture.root).unwrap();
        result
    }
    fn receiver(index: u32, serial: &str) -> ReceiverDescriptor {
        ReceiverDescriptor {
            index,
            name: Some("fake".into()),
            usb: UsbDescriptor {
                manufacturer: Some("test".into()),
                product: Some("dongle".into()),
                serial: Some(serial.into()),
                read_error: None,
            },
            identity: ReceiverIdentity {
                quality: IdentityQuality::UniqueSerial,
                selection_field: SelectionField::UsbSerial,
                selection_value: Some(serial.into()),
                warning: None,
            },
            gain_capabilities: None,
        }
    }

    fn receiver_with_gains(gains: Vec<f64>) -> ReceiverDescriptor {
        let mut value = receiver(0, "E4000-TEST");
        value.gain_capabilities = Some(GainCapabilities { tuner: Some("E4000".into()), supported_gains_db: Some(gains), read_error: None });
        value
    }

    #[test]
    fn capture_events_serialize_with_the_frontend_contract() {
        let receiver = receiver(2, "SERIAL");
        let plan = CapturePlan {
            engine: "rtl_sdr".into(),
            profile_id: "iq_capture_cu8".into(),
            profile_version: 1,
            frequencies_hz: vec![NOAA_TUNING_FREQUENCY_HZ],
            hopping: false,
            dwell_seconds: None,
            duration_seconds: 5,
            sample_rate_hz: Some(IQ_SAMPLE_RATE_HZ),
            coverage_kind: "fixed_center_frequency".into(),
            coverage_note: "test coverage".into(),
            provenance_note: Some("live rtl_sdr".into()),
            gain: CaptureGain::Automatic,
            command_args: Vec::new(),
        };
        let events = vec![
            CaptureEvent::Stage {
                run_id: "run-1".into(),
                stage: "preflight".into(),
                elapsed_ms: 12,
                message: "ready".into(),
            },
            CaptureEvent::Started {
                run_id: "run-1".into(),
                receiver: receiver.clone(),
                plan,
                expected_bytes: 10_240_000,
            },
            CaptureEvent::Progress {
                run_id: "run-1".into(),
                bytes: 10_240_000,
                expected_bytes: 10_240_000,
            },
            CaptureEvent::Diagnostic {
                run_id: "run-1".into(),
                stream: "stderr".into(),
                message: "device closed".into(),
            },
            CaptureEvent::Ended {
                run_id: "run-1".into(),
                outcome: "failed".into(),
                exit_code: Some(7),
                actual_bytes: 10,
                expected_bytes: 10_240_000,
                capture: None,
                journal_persisted: true,
                journal_error: None,
                diagnostic_tail: vec!["short output".into()],
                quality: None,
            },
        ];
        let expected_fields = [
            ["runId", "stage", "elapsedMs", "message"].as_slice(),
            ["runId", "receiver", "plan", "expectedBytes"].as_slice(),
            ["runId", "bytes", "expectedBytes"].as_slice(),
            ["runId", "stream", "message"].as_slice(),
            [
                "runId",
                "outcome",
                "exitCode",
                "actualBytes",
                "expectedBytes",
                "capture",
                "journalPersisted",
                "journalError",
                "diagnosticTail",
                "quality",
            ]
            .as_slice(),
        ];
        for (event, fields) in events.into_iter().zip(expected_fields) {
            let value = serde_json::to_value(event).unwrap();
            assert!(value["event"].is_string());
            let data = value["data"].as_object().unwrap();
            assert_eq!(data.len(), fields.len());
            for field in fields {
                assert!(
                    data.contains_key(*field),
                    "missing serialized field {field}: {data:?}"
                );
            }
            assert!(
                !data.keys().any(|field| field.contains('_')),
                "snake_case field leaked into IPC payload: {data:?}"
            );
            assert!(data["runId"].is_string());
            match value["event"].as_str().unwrap() {
                "stage" => {
                    assert!(data["stage"].is_string());
                    assert!(data["elapsedMs"].is_u64());
                    assert!(data["message"].is_string());
                }
                "started" => {
                    assert!(data["receiver"].is_object());
                    assert!(data["plan"].is_object());
                    assert!(data["expectedBytes"].is_u64());
                }
                "progress" => {
                    assert!(data["bytes"].is_u64());
                    assert!(data["expectedBytes"].is_u64());
                }
                "diagnostic" => {
                    assert!(data["stream"].is_string());
                    assert!(data["message"].is_string());
                }
                "ended" => {
                    assert!(data["outcome"].is_string());
                    assert!(data["exitCode"].is_i64());
                    assert!(data["capture"].is_null());
                    assert!(data["journalPersisted"].is_boolean());
                    assert!(data["journalError"].is_null());
                    assert!(data["diagnosticTail"].is_array());
                }
                event => panic!("unexpected event {event}"),
            }
        }
        let started = serde_json::to_value(CaptureEvent::Started {
            run_id: "run-1".into(),
            receiver,
            plan: CapturePlan {
                engine: "rtl_sdr".into(),
                profile_id: "iq_capture_cu8".into(),
                profile_version: 1,
                frequencies_hz: vec![NOAA_TUNING_FREQUENCY_HZ],
                hopping: false,
                dwell_seconds: None,
                duration_seconds: 5,
                sample_rate_hz: Some(IQ_SAMPLE_RATE_HZ),
                coverage_kind: "fixed_center_frequency".into(),
                coverage_note: "test coverage".into(),
                provenance_note: Some("live rtl_sdr".into()),
                gain: CaptureGain::Automatic,
                command_args: Vec::new(),
            },
            expected_bytes: 10_240_000,
        })
        .unwrap();
        assert!(started["data"]["receiver"]["identity"]["selection_field"].is_string());
        assert!(started["data"]["plan"]["profileId"].is_string());
    }
    #[test]
    fn argv_is_bounded_and_exact() {
        assert_eq!(
            build_argv(3, NOAA_TUNING_FREQUENCY_HZ, 5, &CaptureGain::Automatic),
            [
                "-f",
                "162350000",
                "-s",
                "1024000",
                "-d",
                "3",
                "-g",
                "0",
                "-n",
                "5120000",
                "-"
            ]
        );
        assert_eq!(expected_bytes(5), 10_240_000);
    }
    #[test]
    fn revalidation_follows_current_index_and_rejects_duplicate() {
        let selected = receiver(0, "A");
        let current = receiver(4, "A");
        assert_eq!(
            revalidate(
                &selected,
                &ReceiverScan {
                    receivers: vec![current]
                }
            )
            .unwrap()
            .index,
            4
        );
        let duplicate = vec![receiver(1, "A"), receiver(2, "A")];
        assert!(
            revalidate(
                &selected,
                &ReceiverScan {
                    receivers: duplicate
                }
            )
            .is_err()
        );
    }
    #[test]
    fn validates_only_supported_rate_and_duration() {
        let mut request = CaptureRequest {
            receiver: receiver(0, "A"),
            center_frequency_hz: NOAA_TUNING_FREQUENCY_HZ,
            duration_seconds: 5,
            sample_rate_hz: Some(IQ_SAMPLE_RATE_HZ),
            gain: CaptureGain::Automatic,
            approval_token: None,
        };
        assert!(validate(&request).is_ok());
        request.duration_seconds = 2;
        assert!(validate(&request).is_err());
        request.sample_rate_hz = Some(2_048_000);
        assert!(validate(&request).is_err());
    }

    #[test]
    fn gain_validation_keeps_automatic_distinct_and_accepts_reported_e4000_value() {
        let mut request = CaptureRequest { receiver: receiver_with_gains(vec![-1.0, 1.5, 14.0]), center_frequency_hz: 97_700_000, duration_seconds: 5, sample_rate_hz: Some(IQ_SAMPLE_RATE_HZ), gain: CaptureGain::Automatic, approval_token: None };
        assert!(validate(&request).is_ok());
        request.gain = CaptureGain::Manual { gain_db: 14.0 };
        assert_eq!(build_argv(0, request.center_frequency_hz, request.duration_seconds, &request.gain)[7], "14.0");
        assert!(validate(&request).is_ok());
    }

    #[test]
    fn gain_wire_format_accepts_current_and_historical_manual_field_names() {
        assert_eq!(
            serde_json::from_value::<CaptureGain>(serde_json::json!({"mode": "manual", "gainDb": 14.0})).unwrap(),
            CaptureGain::Manual { gain_db: 14.0 }
        );
        assert_eq!(
            serde_json::from_value::<CaptureGain>(serde_json::json!({"mode": "manual", "gain_db": 14.0})).unwrap(),
            CaptureGain::Manual { gain_db: 14.0 }
        );
        assert_eq!(serde_json::from_value::<CaptureGain>(serde_json::json!({"mode": "automatic"})).unwrap(), CaptureGain::Automatic);
    }

    #[test]
    fn gain_validation_rejects_zero_manual_unsupported_and_unknown_capabilities() {
        let mut request = CaptureRequest { receiver: receiver_with_gains(vec![-1.0, 14.0]), center_frequency_hz: 97_700_000, duration_seconds: 5, sample_rate_hz: Some(IQ_SAMPLE_RATE_HZ), gain: CaptureGain::Manual { gain_db: 0.0 }, approval_token: None };
        assert!(validate(&request).is_err());
        request.gain = CaptureGain::Manual { gain_db: 9.0 };
        assert!(validate(&request).is_err());
        request.receiver.gain_capabilities = None;
        assert!(validate(&request).unwrap_err().to_string().contains("no known tuner gain capabilities"));
        assert_eq!(build_argv(0, request.center_frequency_hz, request.duration_seconds, &CaptureGain::Automatic)[7], "0");
    }

    #[test]
    fn agent_proposal_rejects_unknown_investigation_before_receiver_discovery() {
        let path = temp_path("agent-unknown-investigation");
        let storage = JournalStore::open_for_test(path.clone()).unwrap();
        let manager = IqCaptureManager::with_storage_and_ownership(storage, ReceiverOwnership::default());
        let error = validate_agent_capture_proposal(&manager, &AgentCaptureProposal {
            investigation_id: "inv-fabricated".into(),
            experiment_id: None,
            purpose: "follow up".into(),
            center_frequency_hz: 97_755_000,
            duration_seconds: 10,
            sample_rate_hz: Some(2_048_000),
            receiver_serial: Some("00000001".into()),
        }).unwrap_err();
        assert!(error.to_string().contains("does not exist"));
        assert!(error.to_string().contains("research tools"));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn agent_proposal_rejects_unsupported_rate_before_receiver_discovery() {
        let path = temp_path("agent-unsupported-rate");
        let storage = JournalStore::open_for_test(path.clone()).unwrap();
        let investigation_id = storage.create_investigation(&CreateInvestigationRequest {
            title: "Test investigation".into(),
            description: None,
            frequency_hz: Some(97_755_000),
            range_start_hz: None,
            range_end_hz: None,
            identity_status: "unknown".into(),
            evidence: Vec::new(),
        }).unwrap();
        let manager = IqCaptureManager::with_storage_and_ownership(storage, ReceiverOwnership::default());
        let error = validate_agent_capture_proposal(&manager, &AgentCaptureProposal {
            investigation_id,
            experiment_id: None,
            purpose: "follow up".into(),
            center_frequency_hz: 97_755_000,
            duration_seconds: 10,
            sample_rate_hz: Some(2_048_000),
            receiver_serial: Some("00000001".into()),
        }).unwrap_err();
        assert!(error.to_string().contains("1.024 MS/s"));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn approval_tokens_reject_changes_and_replay() {
        let request = CaptureRequest {
            receiver: receiver(0, "00000001"),
            center_frequency_hz: 97_755_000,
            duration_seconds: 10,
            sample_rate_hz: Some(IQ_SAMPLE_RATE_HZ),
            approval_token: Some("approval-test".into()),
            gain: CaptureGain::Automatic,
        };
        let approvals = Mutex::new(HashMap::from([("approval-test".into(), request.clone())]));
        let mut altered = request.clone();
        altered.center_frequency_hz += 1;
        assert!(consume_approval(&approvals, &altered).is_err());
        assert!(consume_approval(&approvals, &request).unwrap_err().to_string().contains("already used"));

        let approvals = Mutex::new(HashMap::from([("approval-test".into(), request.clone())]));
        assert!(consume_approval(&approvals, &request).is_ok());
        assert!(consume_approval(&approvals, &request).is_err());
    }
    #[test]
    fn bounded_output_accepts_exact_size_and_rejects_overflow() {
        let input = vec![7_u8; 16];
        let mut output = Vec::new();
        assert_eq!(
            copy_capture_output(&mut input.as_slice(), &mut output, 16).unwrap(),
            16
        );
        assert_eq!(output.len(), 16);
        let mut output = Vec::new();
        assert!(copy_capture_output(&mut input.as_slice(), &mut output, 15).is_err());
        assert_eq!(output.len(), 15);
    }
    #[test]
    fn diagnostics_are_bounded_without_invalid_utf8_failure() {
        let input = vec![b'a'; 32];
        let text = read_bounded_diagnostics(&mut input.as_slice(), 8).unwrap();
        assert_eq!(text.len(), 8);
    }

    #[cfg(unix)]
    #[test]
    fn fake_rtl_sdr_success_requires_exact_length_and_clean_exit() {
        let result = run_fake("exact", None, None);
        assert_eq!(result.status.unwrap().code(), Some(0));
        assert_eq!(result.actual_bytes, 1024);
        assert!(!result.stop_requested);
        assert!(!result.timed_out);
    }

    #[cfg(unix)]
    #[test]
    fn fake_rtl_sdr_early_failure_and_short_output_are_not_success() {
        let failed = run_fake("nearly", None, None);
        assert_eq!(failed.status.unwrap().code(), Some(7));
        assert_eq!(failed.actual_bytes, 10);
        assert!(failed.diagnostics.contains("fixture failure"));
        let short = run_fake("short", None, None);
        assert_eq!(short.status.unwrap().code(), Some(0));
        assert_eq!(short.actual_bytes, 10);
        assert!(!short.stop_requested);
    }

    #[cfg(unix)]
    #[test]
    fn fake_rtl_sdr_nonzero_full_output_is_not_success() {
        let result = run_fake("full-failure", None, None);
        assert_eq!(result.status.unwrap().code(), Some(7));
        assert_eq!(result.actual_bytes, 1024);
        assert!(!result.stop_requested);
        assert!(!result.timed_out);
    }

    #[test]
    fn outcome_classification_distinguishes_completion_stop_and_failure() {
        assert_eq!(
            classify_capture_outcome(true, false, false, false, 20, 20),
            "ended"
        );
        assert_eq!(
            classify_capture_outcome(false, false, true, false, 8, 20),
            "stopped"
        );
        assert_eq!(
            classify_capture_outcome(false, false, false, false, 8, 20),
            "failed"
        );
    }

    #[cfg(unix)]
    #[test]
    fn fake_rtl_sdr_manual_and_startup_cancellation_reaps_child() {
        let manual_cancel = Arc::new(AtomicBool::new(false));
        let result = run_fake(
            "sleep",
            Some(manual_cancel),
            Some(Duration::from_millis(50)),
        );
        assert!(result.stop_requested);
        assert!(
            result.status.is_some(),
            "supervision must wait for child termination"
        );
        let startup_cancel = Arc::new(AtomicBool::new(true));
        let result = run_fake("sleep", Some(startup_cancel), None);
        assert!(result.stop_requested);
        assert!(
            result.status.is_some(),
            "startup cancellation must reap child"
        );
    }

    #[test]
    fn receiver_ownership_releases_after_session_clear() {
        let path = temp_path("ownership");
        let storage = JournalStore::open_for_test(path.clone()).unwrap();
        let ownership = ReceiverOwnership::default();
        let manager = IqCaptureManager::with_storage_and_ownership(storage, ownership);
        let (_stop, _cancel) = reserve_session(&manager, "run-one".into()).unwrap();
        assert!(matches!(
            reserve_session(&manager, "run-two".into()),
            Err(CaptureError::AlreadyRunning)
        ));
        manager.clear("run-one");
        assert!(reserve_session(&manager, "run-two".into()).is_ok());
        manager.clear("run-two");
        let _ = fs::remove_file(path);
    }

    #[test]
    fn staging_and_import_failures_remain_failed_and_do_not_create_capture() {
        struct FailingWriter;
        impl Write for FailingWriter {
            fn write(&mut self, _bytes: &[u8]) -> io::Result<usize> {
                Err(io::Error::new(
                    io::ErrorKind::Other,
                    "fixture staging failure",
                ))
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let input = vec![0_u8; 16];
        assert!(copy_capture_output(&mut input.as_slice(), &mut FailingWriter, 16).is_err());
        let path = temp_path("import-failure");
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        let error = import(
            &store,
            ImportRequest {
                metadata_json: None,
                metadata_name: String::new(),
                data_bytes: vec![1, 2, 3],
                data_name: "truncated.cu8".into(),
                raw_format: Some("cu8".into()),
                sample_rate_hz: Some(IQ_SAMPLE_RATE_HZ as f64),
                center_frequency_hz: Some(NOAA_TUNING_FREQUENCY_HZ as f64),
                title: Some("must fail".into()),
                source_kind: Some("imported_real_user_declared".into()),
            },
        )
        .unwrap_err();
        assert!(error.contains("part-way through"));
        assert!(store.list_lab_captures().unwrap().is_empty());
        let _ = fs::remove_file(path);
    }
}
