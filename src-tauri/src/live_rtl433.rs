use crate::receiver_discovery::{
    LibRtlSdrEnumerator, ReceiverDescriptor, ReceiverScan, discover_receivers,
};
use crate::receiver_ownership::{ReceiverLease, ReceiverOwnership};
use crate::storage::JournalStore;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::VecDeque;
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::{
    Arc, Mutex, OnceLock,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::thread;
use std::time::Instant;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::ipc::Channel;

pub const CONFIGURED_FREQUENCY_HZ: u64 = 433_920_000;
pub const MAX_DURATION_SECONDS: u64 = 60;
pub const PROFILE_VERSION: u32 = 1;
const MAX_LINE_BYTES: usize = 64 * 1024;
pub(crate) const MAX_DIAGNOSTICS: usize = 32;
pub(crate) const MAX_DIAGNOSTIC_BYTES: usize = 8 * 1024;
const MAX_OBSERVATIONS: u64 = 512;
const MAX_ISSUES: u64 = 128;
const SUPERVISOR_GRACE_SECONDS: u64 = 5;
const PREFLIGHT_TIMEOUT: Duration = Duration::from_secs(5);
const COMMAND_OUTPUT_LIMIT: usize = 64 * 1024;
const STREAM_DRAIN_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExplorationProfileRequest {
    #[serde(default = "default_profile_id")]
    pub profile_id: String,
    pub duration_seconds: Option<u64>,
    pub dwell_seconds: Option<u64>,
    pub sample_rate_hz: Option<u64>,
}

impl Default for ExplorationProfileRequest {
    fn default() -> Self {
        Self {
            profile_id: default_profile_id(),
            duration_seconds: None,
            dwell_seconds: None,
            sample_rate_hz: None,
        }
    }
}

fn default_profile_id() -> String {
    "wireless_433_fixed".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExplorationPlan {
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
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub demodulator: Option<String>,
    #[serde(default)]
    pub audio_backend: Option<String>,
    #[serde(default)]
    pub audio_format: Option<String>,
    #[serde(default)]
    pub audio_rate_hz: Option<u64>,
    #[serde(default)]
    pub provenance_note: Option<String>,
    #[serde(default)]
    pub gain: Option<serde_json::Value>,
    #[serde(default)]
    pub command_args: Option<Vec<String>>,
}

fn validate_profile(request: ExplorationProfileRequest) -> Result<ExplorationPlan, LiveError> {
    let (frequencies_hz, hopping, default_dwell) = match request.profile_id.as_str() {
        "wireless_433_fixed" => (vec![433_920_000], false, None),
        "wireless_315_fixed" => (vec![315_000_000], false, None),
        "wireless_315_433_hop" => (vec![315_000_000, 433_920_000], true, Some(10)),
        other => {
            return Err(LiveError::InvalidConfiguration {
                message: format!("unsupported exploration profile: {other}"),
            });
        }
    };
    let duration_seconds = request.duration_seconds.unwrap_or(MAX_DURATION_SECONDS);
    if !(1..=MAX_DURATION_SECONDS).contains(&duration_seconds) {
        return Err(LiveError::InvalidConfiguration {
            message: format!("duration must be between 1 and {MAX_DURATION_SECONDS} seconds"),
        });
    }
    if !hopping && request.dwell_seconds.is_some() {
        return Err(LiveError::InvalidConfiguration {
            message: "dwell is only supported by the sequential hop profile".into(),
        });
    }
    let dwell_seconds = if hopping {
        let value = request.dwell_seconds.or(default_dwell).unwrap();
        if !(1..=600).contains(&value) {
            return Err(LiveError::InvalidConfiguration {
                message: "hop dwell must be between 1 and 600 seconds".into(),
            });
        }
        Some(value)
    } else {
        None
    };
    if let Some(sample_rate_hz) = request.sample_rate_hz {
        if !(250_000..=1_024_000).contains(&sample_rate_hz) {
            return Err(LiveError::InvalidConfiguration {
                message: "sample rate must be between 250000 and 1024000 Hz".into(),
            });
        }
    }
    Ok(ExplorationPlan {
        engine: "rtl_433".into(),
        profile_id: request.profile_id,
        profile_version: PROFILE_VERSION,
        frequencies_hz,
        hopping,
        dwell_seconds,
        duration_seconds,
        sample_rate_hz: Some(request.sample_rate_hz.unwrap_or(250_000)),
        coverage_kind: if hopping { "sequential_hop" } else { "fixed" }.into(),
        coverage_note: if hopping && duration_seconds <= dwell_seconds.unwrap() {
            format!(
                "The receiver visits one configured frequency at a time; with a {duration_seconds}-second run and {}-second dwell, the second configured frequency may not be reached. Exact tune intervals are not measured by rtl_433 JSON output.",
                dwell_seconds.unwrap()
            )
        } else if hopping {
            "The receiver visits one configured frequency at a time; the other frequency is not watched during each dwell. Exact tune intervals are not measured by rtl_433 JSON output.".into()
        } else {
            "One configured frequency is selected for the bounded run; decoder liveness does not establish RF reception.".into()
        },
        mode: None,
        demodulator: None,
        audio_backend: None,
        audio_format: None,
        audio_rate_hz: None,
        provenance_note: None,
        gain: None,
        command_args: None,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "event",
    content = "data"
)]
pub enum LiveEvent {
    Stage {
        run_id: String,
        stage: String,
        elapsed_ms: u64,
        message: String,
    },
    Started {
        run_id: String,
        decoder_version: String,
        receiver: ReceiverDescriptor,
        configured_frequency_hz: u64,
        max_duration_seconds: u64,
        plan: ExplorationPlan,
    },
    Observation(LiveObservation),
    Diagnostic {
        run_id: String,
        stream: String,
        message: String,
    },
    Issue {
        run_id: String,
        line_number: u64,
        message: String,
        raw_line: String,
    },
    Ended {
        run_id: String,
        outcome: String,
        exit_code: Option<i32>,
        observation_count: u64,
        diagnostic_tail: Vec<String>,
        journal_persisted: bool,
        journal_error: Option<String>,
    },
}

trait EventSink: Send + 'static {
    fn send(&self, event: LiveEvent);
}

impl EventSink for Channel<LiveEvent> {
    fn send(&self, event: LiveEvent) {
        send_channel_event(self, event);
    }
}

fn send_channel_event(channel: &Channel<LiveEvent>, event: LiveEvent) {
    let trace = serde_json::to_value(&event).unwrap_or_default();
    let event_name = trace
        .get("event")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    let run_id = trace
        .get("data")
        .and_then(|data| data.get("runId"))
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    let elapsed_ms = lifecycle_elapsed_ms();
    match Channel::send(channel, event) {
        Ok(()) => eprintln!(
            "[rtl433 lifecycle t={elapsed_ms}ms run={run_id}] channel event delivered: {event_name}"
        ),
        Err(error) => eprintln!(
            "[rtl433 lifecycle t={elapsed_ms}ms run={run_id}] channel event delivery failed: {event_name}: {error}"
        ),
    }
}

fn lifecycle_elapsed_ms() -> u128 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveObservation {
    pub run_id: String,
    pub source_kind: String,
    pub line_number: u64,
    pub raw_json: String,
    pub fields: Value,
    pub receipt_timestamp_ms: u128,
    pub decoder_timestamp: Option<Value>,
    pub model: Option<String>,
    pub protocol: Option<Value>,
    pub configured_frequency_hz: Option<u64>,
    pub reported_frequency: Option<Value>,
    pub reported_rssi: Option<Value>,
    pub reported_snr: Option<Value>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum LiveError {
    AlreadyRunning,
    ReceiverBlocked { message: String },
    InvalidConfiguration { message: String },
    DecoderUnavailable { message: String },
    CleanupUncertain { message: String },
    Internal { message: String },
}

impl std::fmt::Display for LiveError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AlreadyRunning => write!(formatter, "an expedition is already running"),
            Self::ReceiverBlocked { message }
            | Self::InvalidConfiguration { message }
            | Self::DecoderUnavailable { message }
            | Self::CleanupUncertain { message }
            | Self::Internal { message } => formatter.write_str(message),
        }
    }
}

impl std::error::Error for LiveError {}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StartRequest {
    pub receiver: ReceiverDescriptor,
    #[serde(default)]
    pub profile: ExplorationProfileRequest,
}

struct SessionControl {
    run_id: String,
    stop: mpsc::Sender<()>,
    cancel: Arc<AtomicBool>,
    channel: Option<Channel<LiveEvent>>,
    started_at: Instant,
    _lease: ReceiverLease,
}

struct StreamLine {
    stream: &'static str,
    bytes: Vec<u8>,
    oversized: bool,
}

#[derive(Clone)]
pub struct DecoderManager {
    session: Arc<Mutex<Option<SessionControl>>>,
    storage: Option<Arc<JournalStore>>,
    ownership: ReceiverOwnership,
}

impl Default for DecoderManager {
    fn default() -> Self {
        #[cfg(test)]
        let storage = {
            let path = std::env::temp_dir().join(format!(
                "rf-pokedex-test-journal-{}-{:?}-{}.sqlite",
                std::process::id(),
                std::thread::current().id(),
                now_ms()
            ));
            JournalStore::open(path).ok().map(Arc::new)
        };
        #[cfg(not(test))]
        let storage = None;
        Self {
            session: Arc::new(Mutex::new(None)),
            storage,
            ownership: ReceiverOwnership::default(),
        }
    }
}

impl DecoderManager {
    pub fn with_storage(storage: JournalStore) -> Self {
        Self::with_storage_and_ownership(storage, ReceiverOwnership::default())
    }

    pub fn with_storage_and_ownership(storage: JournalStore, ownership: ReceiverOwnership) -> Self {
        Self {
            session: Arc::new(Mutex::new(None)),
            storage: Some(Arc::new(storage)),
            ownership,
        }
    }

    #[cfg(test)]
    pub(crate) fn is_reserved(&self) -> bool {
        self.session
            .lock()
            .map(|value| value.is_some())
            .unwrap_or(true)
    }

    fn reserve(
        &self,
        run_id: String,
        channel: Option<Channel<LiveEvent>>,
        started_at: Instant,
    ) -> Result<(mpsc::Receiver<()>, Arc<AtomicBool>), LiveError> {
        let mut session = self.session.lock().map_err(|_| LiveError::Internal {
            message: "decoder session lock poisoned".into(),
        })?;
        if session.is_some() {
            return Err(LiveError::AlreadyRunning);
        }
        let lease = self
            .ownership
            .reserve()
            .map_err(|message| LiveError::ReceiverBlocked { message })?;
        let (stop_tx, stop_rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        *session = Some(SessionControl {
            run_id,
            stop: stop_tx,
            cancel: cancel.clone(),
            channel,
            started_at,
            _lease: lease,
        });
        Ok((stop_rx, cancel))
    }

    fn stop(&self) {
        let stop = self
            .session
            .lock()
            .ok()
            .and_then(|value| value.as_ref().map(|session| session.stop.clone()));
        if let Some(stop) = stop {
            let stop_started = lifecycle_elapsed_ms();
            if let Ok(value) = self.session.lock() {
                if let Some(session) = value.as_ref() {
                    session.cancel.store(true, Ordering::Release);
                    if let Some(channel) = &session.channel {
                        send_channel_event(&channel, LiveEvent::Stage { run_id: session.run_id.clone(), stage: "stopping".into(), elapsed_ms: session.started_at.elapsed().as_millis() as u64, message: "Stop requested; waiting for decoder termination and stream cleanup.".into() });
                    }
                }
            }
            let _ = stop.send(());
            let deadline = Instant::now() + Duration::from_secs(6);
            while Instant::now() < deadline {
                if self
                    .session
                    .lock()
                    .map(|value| value.is_none())
                    .unwrap_or(true)
                {
                    break;
                }
                thread::sleep(Duration::from_millis(20));
            }
            let released = self
                .session
                .lock()
                .map(|value| value.is_none())
                .unwrap_or(false);
            eprintln!(
                "[rtl433 lifecycle t={}ms] stop command completed: released={} elapsed_ms={}",
                lifecycle_elapsed_ms(),
                released,
                lifecycle_elapsed_ms().saturating_sub(stop_started)
            );
        }
    }
}

#[tauri::command]
pub async fn start_live_expedition(
    state: tauri::State<'_, DecoderManager>,
    request: StartRequest,
    channel: Channel<LiveEvent>,
) -> Result<String, LiveError> {
    start_live_expedition_inner(
        state.inner().clone(),
        request.receiver,
        request.profile,
        channel,
    )
}

#[tauri::command]
pub async fn preview_exploration_plan(request: StartRequest) -> Result<ExplorationPlan, LiveError> {
    validate_profile(request.profile)
}

fn start_live_expedition_inner(
    state: DecoderManager,
    receiver: ReceiverDescriptor,
    profile: ExplorationProfileRequest,
    channel: Channel<LiveEvent>,
) -> Result<String, LiveError> {
    let plan = validate_profile(profile)?;
    let run_id = format!("rtl433-{}-{}", now_ms(), std::process::id());
    let started_at = Instant::now();
    let (stop_rx, cancel) = state.reserve(run_id.clone(), Some(channel.clone()), started_at)?;
    let storage = match state.storage.clone() {
        Some(storage) => storage,
        None => {
            state.clear_if(&run_id);
            return Err(LiveError::Internal {
                message: "journal storage is unavailable; live expedition was not started".into(),
            });
        }
    };
    if let Err(error) = storage.create_session_with_plan(&run_id, &receiver, now_ms() as i64, &plan)
    {
        state.clear_if(&run_id);
        return Err(LiveError::Internal {
            message: format!("journal session could not be reserved: {error}"),
        });
    }
    let manager = state.clone();
    let return_id = run_id.clone();
    let clear_id = run_id.clone();
    send_channel_event(
        &channel,
        LiveEvent::Stage {
            run_id: run_id.clone(),
            stage: "preparing".into(),
            elapsed_ms: 0,
            message: "Session reserved; bounded receiver preflight is starting.".into(),
        },
    );
    thread::spawn(move || {
        let preparation =
            prepare_expedition(&receiver, &run_id, &channel, started_at, &stop_rx, &cancel);
        if cancel.load(Ordering::Acquire)
            && !matches!(&preparation, Err(LiveError::CleanupUncertain { .. }))
        {
            let (journal_persisted, journal_error) = finalize_session(
                &storage,
                &run_id,
                "stopped",
                None,
                &["expedition cancelled before decoder start".into()],
            );
            if let Some(error) = &journal_error {
                send_channel_event(
                    &channel,
                    LiveEvent::Diagnostic {
                        run_id: run_id.clone(),
                        stream: "journal".into(),
                        message: format!("could not finalize stopped session: {error}"),
                    },
                );
            }
            send_channel_event(
                &channel,
                LiveEvent::Ended {
                    run_id: run_id.clone(),
                    outcome: "stopped".into(),
                    exit_code: None,
                    observation_count: 0,
                    diagnostic_tail: vec!["expedition cancelled before decoder start".into()],
                    journal_persisted,
                    journal_error,
                },
            );
        } else {
            match preparation {
                Ok((version, validated_receiver)) => {
                    if cancel.load(Ordering::Acquire) {
                        let (journal_persisted, journal_error) = finalize_session(
                            &storage,
                            &run_id,
                            "stopped",
                            None,
                            &["expedition cancelled before decoder start".into()],
                        );
                        if let Some(error) = &journal_error {
                            send_channel_event(
                                &channel,
                                LiveEvent::Diagnostic {
                                    run_id: run_id.clone(),
                                    stream: "journal".into(),
                                    message: format!("could not finalize stopped session: {error}"),
                                },
                            );
                        }
                        send_channel_event(
                            &channel,
                            LiveEvent::Ended {
                                run_id: run_id.clone(),
                                outcome: "stopped".into(),
                                exit_code: None,
                                observation_count: 0,
                                diagnostic_tail: vec![
                                    "expedition cancelled before decoder start".into(),
                                ],
                                journal_persisted,
                                journal_error,
                            },
                        );
                    } else {
                        let released = supervise(
                            run_id.clone(),
                            version,
                            validated_receiver,
                            plan,
                            channel,
                            stop_rx,
                            cancel,
                            started_at,
                            decoder_executable(),
                            storage.clone(),
                        );
                        if !released {
                            return;
                        }
                    }
                }
                Err(error) => {
                    let cleanup_uncertain = matches!(error, LiveError::CleanupUncertain { .. });
                    send_channel_event(
                        &channel,
                        LiveEvent::Diagnostic {
                            run_id: run_id.clone(),
                            stream: "startup".into(),
                            message: error.to_string(),
                        },
                    );
                    let outcome = if cleanup_uncertain {
                        "cleanup_uncertain"
                    } else {
                        "failed"
                    };
                    let diagnostic_tail = vec![error.to_string()];
                    let (journal_persisted, journal_error) =
                        finalize_session(&storage, &run_id, outcome, None, &diagnostic_tail);
                    if let Some(finalize_error) = &journal_error {
                        send_channel_event(
                            &channel,
                            LiveEvent::Diagnostic {
                                run_id: run_id.clone(),
                                stream: "journal".into(),
                                message: format!(
                                    "could not finalize {outcome} session: {finalize_error}"
                                ),
                            },
                        );
                    }
                    send_channel_event(
                        &channel,
                        LiveEvent::Ended {
                            run_id: run_id.clone(),
                            outcome: outcome.into(),
                            exit_code: None,
                            observation_count: 0,
                            diagnostic_tail,
                            journal_persisted,
                            journal_error,
                        },
                    );
                    if cleanup_uncertain {
                        return;
                    }
                }
            }
        }
        manager.clear_if(&clear_id);
    });
    Ok(return_id)
}

#[tauri::command]
pub async fn stop_live_expedition(
    state: tauri::State<'_, DecoderManager>,
) -> Result<(), LiveError> {
    let manager = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || manager.stop())
        .await
        .map_err(|error| LiveError::Internal {
            message: format!("stop worker failed: {error}"),
        })?;
    Ok(())
}

impl DecoderManager {
    fn clear_if(&self, run_id: &str) {
        if let Ok(mut session) = self.session.lock() {
            if session
                .as_ref()
                .is_some_and(|active| active.run_id == run_id)
            {
                *session = None;
            }
        }
    }
}

fn revalidate_receiver(
    selected: &ReceiverDescriptor,
    current: &[ReceiverDescriptor],
) -> Result<ReceiverDescriptor, LiveError> {
    if selected.identity.quality != crate::receiver_discovery::IdentityQuality::UniqueSerial {
        return Err(LiveError::ReceiverBlocked { message: "This receiver has no unique USB serial in the selected scan. Rescan and select an unambiguous receiver.".into() });
    }
    let serial = selected
        .usb
        .serial
        .as_deref()
        .ok_or_else(|| LiveError::ReceiverBlocked {
            message: "The selected receiver has no usable USB serial. Rescan before starting."
                .into(),
        })?;
    let matches = current
        .iter()
        .filter(|item| item.usb.serial.as_deref() == Some(serial))
        .collect::<Vec<_>>();
    if matches.len() != 1 {
        return Err(LiveError::ReceiverBlocked { message: "The receiver serial is missing or ambiguous in the fresh scan. Rescan and select again.".into() });
    }
    let current = matches[0];
    if current.name != selected.name
        || current.usb.manufacturer != selected.usb.manufacturer
        || current.usb.product != selected.usb.product
    {
        return Err(LiveError::ReceiverBlocked {
            message:
                "The selected receiver descriptor changed since the scan. Rescan and select again."
                    .into(),
        });
    }
    Ok(current.clone())
}

fn prepare_expedition(
    receiver: &ReceiverDescriptor,
    run_id: &str,
    channel: &Channel<LiveEvent>,
    started_at: Instant,
    stop_rx: &mpsc::Receiver<()>,
    cancel: &Arc<AtomicBool>,
) -> Result<(String, ReceiverDescriptor), LiveError> {
    #[cfg(test)]
    if std::env::var_os("RF_POKEDEX_TEST_PREFLIGHT").is_some() {
        emit_stage(
            channel,
            run_id,
            started_at,
            "preflight",
            "Injected fake-decoder preflight is active for the integration test.",
        );
        emit_stage(
            channel,
            run_id,
            started_at,
            "receiver_revalidated",
            "Injected test receiver identity accepted.",
        );
        emit_stage(
            channel,
            run_id,
            started_at,
            "decoder_version",
            "Injected fake decoder version accepted.",
        );
        emit_stage(
            channel,
            run_id,
            started_at,
            "decoder_ready",
            "Injected decoder is ready; acquisition has not started.",
        );
        return Ok(("fake-rtl_433-test".into(), receiver.clone()));
    }
    emit_stage(
        channel,
        run_id,
        started_at,
        "preflight",
        "Read-only receiver preflight is running in a bounded helper process.",
    );
    let scan = run_preflight_helper_process(cancel, stop_rx)?;
    let validated = revalidate_receiver(receiver, &scan.receivers)?;
    emit_stage(
        channel,
        run_id,
        started_at,
        "receiver_revalidated",
        "Receiver identity matched the fresh enumeration.",
    );
    emit_stage(
        channel,
        run_id,
        started_at,
        "decoder_version",
        "Checking the installed rtl_433 version without opening the receiver.",
    );
    let version = decoder_version_bounded(cancel)
        .map_err(|message| LiveError::DecoderUnavailable { message })?;
    emit_stage(
        channel,
        run_id,
        started_at,
        "decoder_ready",
        "Decoder version verified; acquisition has not started.",
    );
    Ok((version, validated))
}

pub fn run_preflight_helper() -> i32 {
    match discover_receivers(&LibRtlSdrEnumerator::default()) {
        Ok(scan) => match serde_json::to_string(&scan) {
            Ok(output) => {
                println!("{output}");
                0
            }
            Err(error) => {
                eprintln!("could not serialize receiver scan: {error}");
                1
            }
        },
        Err(error) => {
            eprintln!("{error}");
            1
        }
    }
}

fn run_preflight_helper_process(
    cancel: &Arc<AtomicBool>,
    stop_rx: &mpsc::Receiver<()>,
) -> Result<ReceiverScan, LiveError> {
    let executable = std::env::current_exe().map_err(|error| LiveError::Internal {
        message: format!("could not locate RF Pokédex helper: {error}"),
    })?;
    let mut child = Command::new(executable)
        .arg("--rf-pokedex-preflight")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| LiveError::ReceiverBlocked {
            message: format!("could not start bounded receiver preflight: {error}"),
        })?;
    let status = wait_child_bounded(
        &mut child,
        cancel,
        stop_rx,
        PREFLIGHT_TIMEOUT,
        "receiver preflight",
    )?;
    let output = child
        .wait_with_output()
        .map_err(|error| LiveError::Internal {
            message: format!("could not collect receiver preflight output: {error}"),
        })?;
    if !status.success() {
        return Err(LiveError::ReceiverBlocked {
            message: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        });
    }
    if output.stdout.len() > COMMAND_OUTPUT_LIMIT {
        return Err(LiveError::ReceiverBlocked {
            message: "receiver preflight output exceeded the safety limit".into(),
        });
    }
    serde_json::from_slice(&output.stdout).map_err(|error| LiveError::ReceiverBlocked {
        message: format!("receiver preflight returned invalid data: {error}"),
    })
}

fn wait_child_bounded(
    child: &mut Child,
    cancel: &Arc<AtomicBool>,
    stop_rx: &mpsc::Receiver<()>,
    timeout: Duration,
    label: &str,
) -> Result<std::process::ExitStatus, LiveError> {
    let deadline = Instant::now() + timeout;
    loop {
        if cancel.load(Ordering::Acquire) || stop_rx.try_recv().is_ok() {
            let released = request_child_stop(child);
            return if released {
                Err(LiveError::Internal {
                    message: format!("{label} cancelled before decoder start"),
                })
            } else {
                Err(LiveError::CleanupUncertain {
                    message: format!("{label} cancellation did not confirm helper termination"),
                })
            };
        }
        if let Ok(Some(status)) = child.try_wait() {
            return Ok(status);
        }
        if Instant::now() >= deadline {
            let released = request_child_stop(child);
            return if released {
                Err(LiveError::ReceiverBlocked {
                    message: format!("{label} timed out; no decoder was started"),
                })
            } else {
                Err(LiveError::CleanupUncertain {
                    message: format!("{label} timed out and helper termination is unconfirmed"),
                })
            };
        }
        thread::sleep(Duration::from_millis(20));
    }
}

fn emit_stage(
    channel: &Channel<LiveEvent>,
    run_id: &str,
    started_at: Instant,
    stage: &str,
    message: &str,
) {
    send_channel_event(
        channel,
        LiveEvent::Stage {
            run_id: run_id.to_owned(),
            stage: stage.into(),
            elapsed_ms: started_at.elapsed().as_millis() as u64,
            message: message.into(),
        },
    );
}

pub fn build_argv(serial: &str) -> Vec<String> {
    build_argv_for_plan(
        serial,
        &validate_profile(ExplorationProfileRequest::default()).unwrap(),
    )
}

pub fn build_argv_for_plan(serial: &str, plan: &ExplorationPlan) -> Vec<String> {
    let mut args = vec![
        "-c".into(),
        "/dev/null".into(),
        "-d".into(),
        format!(":{serial}"),
    ];
    for frequency in &plan.frequencies_hz {
        args.extend(["-f".into(), format_frequency(*frequency)]);
    }
    if let Some(dwell) = plan.dwell_seconds {
        args.extend(["-H".into(), dwell.to_string()]);
    }
    if let Some(sample_rate) = plan.sample_rate_hz {
        args.extend(["-s".into(), sample_rate.to_string()]);
    }
    args.extend([
        "-F".into(),
        "json".into(),
        "-T".into(),
        plan.duration_seconds.to_string(),
    ]);
    args
}

fn format_frequency(frequency: u64) -> String {
    match frequency {
        433_920_000 => "433.92M".into(),
        315_000_000 => "315M".into(),
        other => other.to_string(),
    }
}

fn decoder_version_bounded(cancel: &Arc<AtomicBool>) -> Result<String, String> {
    let mut child = Command::new("rtl_433")
        .arg("-V")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("rtl_433 is not available: {error}"))?;
    let deadline = Instant::now() + PREFLIGHT_TIMEOUT;
    loop {
        if cancel.load(Ordering::Acquire) {
            let _ = request_child_stop(&mut child);
            return Err("rtl_433 version check cancelled".into());
        }
        if let Ok(Some(status)) = child.try_wait() {
            let output = child
                .wait_with_output()
                .map_err(|error| format!("could not collect rtl_433 version output: {error}"))?;
            return decoder_version_from_output(status.success(), &output.stdout, &output.stderr);
        }
        if Instant::now() >= deadline {
            let released = request_child_stop(&mut child);
            return if released {
                Err("rtl_433 version check timed out".into())
            } else {
                Err("rtl_433 version check timed out and process termination is unconfirmed".into())
            };
        }
        thread::sleep(Duration::from_millis(20));
    }
}

fn decoder_executable() -> String {
    #[cfg(test)]
    if let Ok(path) = std::env::var("RF_POKEDEX_TEST_DECODER") {
        return path;
    }
    "rtl_433".into()
}

fn decoder_version_from_output(
    success: bool,
    stdout: &[u8],
    stderr: &[u8],
) -> Result<String, String> {
    let stderr_text = String::from_utf8_lossy(stderr).trim().to_owned();
    let stdout_text = String::from_utf8_lossy(stdout).trim().to_owned();
    if !success {
        let detail = if !stderr_text.is_empty() {
            stderr_text
        } else {
            stdout_text
        };
        return Err(if detail.is_empty() {
            "rtl_433 -V failed without diagnostic output".into()
        } else {
            format!("rtl_433 -V failed: {detail}")
        });
    }
    if !stderr_text.is_empty() {
        return Ok(stderr_text);
    }
    if !stdout_text.is_empty() {
        return Ok(stdout_text);
    }
    Err("rtl_433 returned no version information on stdout or stderr".into())
}

fn supervise(
    run_id: String,
    version: String,
    receiver: ReceiverDescriptor,
    plan: ExplorationPlan,
    channel: Channel<LiveEvent>,
    stop_rx: mpsc::Receiver<()>,
    cancel: Arc<AtomicBool>,
    started_at: Instant,
    executable: String,
    storage: Arc<JournalStore>,
) -> bool {
    emit_stage(
        &channel,
        &run_id,
        started_at,
        "starting_decoder",
        "Starting rtl_433 with the validated serial selector.",
    );
    let mut child = match spawn_decoder(
        &executable,
        receiver.usb.serial.as_deref().unwrap_or_default(),
        &plan,
    ) {
        Ok(child) => child,
        Err(error) => {
            let diagnostic_tail = vec![error.to_string()];
            let (journal_persisted, journal_error) =
                finalize_session(&storage, &run_id, "failed", None, &diagnostic_tail);
            send_channel_event(
                &channel,
                LiveEvent::Diagnostic {
                    run_id: run_id.clone(),
                    stream: "process".into(),
                    message: format!("decoder start failed: {error}"),
                },
            );
            send_channel_event(
                &channel,
                LiveEvent::Ended {
                    run_id,
                    outcome: "failed".into(),
                    exit_code: None,
                    observation_count: 0,
                    diagnostic_tail,
                    journal_persisted,
                    journal_error,
                },
            );
            return true;
        }
    };
    if let Err(error) = storage.mark_started(&run_id, &version, &receiver, now_ms() as i64) {
        let message = format!("journal write failed before decoder start: {error}");
        let reaped = request_child_stop(&mut child);
        let outcome = if reaped {
            "failed"
        } else {
            "cleanup_uncertain"
        };
        let diagnostic_tail = vec![message.clone()];
        let (journal_persisted, journal_error) =
            finalize_session(&storage, &run_id, outcome, None, &diagnostic_tail);
        send_channel_event(
            &channel,
            LiveEvent::Diagnostic {
                run_id: run_id.clone(),
                stream: "journal".into(),
                message,
            },
        );
        if let Some(error) = &journal_error {
            send_channel_event(
                &channel,
                LiveEvent::Diagnostic {
                    run_id: run_id.clone(),
                    stream: "journal".into(),
                    message: format!("could not finalize {outcome} session: {error}"),
                },
            );
        }
        send_channel_event(
            &channel,
            LiveEvent::Ended {
                run_id,
                outcome: outcome.into(),
                exit_code: None,
                observation_count: 0,
                diagnostic_tail,
                journal_persisted,
                journal_error,
            },
        );
        return reaped;
    }
    emit_stage(
        &channel,
        &run_id,
        started_at,
        "decoder_spawned",
        &format!("rtl_433 child spawned with pid {}.", child.id()),
    );
    send_channel_event(
        &channel,
        LiveEvent::Started {
            run_id: run_id.clone(),
            decoder_version: version,
            receiver: receiver.clone(),
            configured_frequency_hz: plan.frequencies_hz[0],
            max_duration_seconds: plan.duration_seconds,
            plan: plan.clone(),
        },
    );
    supervise_child(
        &run_id,
        &mut child,
        channel,
        stop_rx,
        Duration::from_secs(plan.duration_seconds + SUPERVISOR_GRACE_SECONDS),
        cancel,
        Some(storage),
        if plan.hopping {
            None
        } else {
            Some(plan.frequencies_hz[0])
        },
    )
}

fn spawn_decoder(executable: &str, serial: &str, plan: &ExplorationPlan) -> Result<Child, String> {
    Command::new(executable)
        .args(build_argv_for_plan(serial, plan))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("decoder start failed: {error}"))
}

fn supervise_child(
    run_id: &str,
    child: &mut Child,
    channel: impl EventSink,
    stop_rx: mpsc::Receiver<()>,
    max_runtime: Duration,
    cancel: Arc<AtomicBool>,
    storage: Option<Arc<JournalStore>>,
    configured_frequency_hz: Option<u64>,
) -> bool {
    let stdout = child.stdout.take().expect("stdout was piped");
    let stderr = child.stderr.take().expect("stderr was piped");
    let (line_tx, line_rx) = mpsc::sync_channel::<StreamLine>(64);
    let tx_stdout = line_tx.clone();
    let stdout_handle = thread::spawn(move || read_stream(stdout, "stdout", tx_stdout));
    let stderr_handle = thread::spawn(move || read_stream(stderr, "stderr", line_tx));
    let mut line_number = 0;
    let mut observations = 0;
    let mut issues = 0;
    let mut diagnostics = VecDeque::new();
    let mut outcome = "ended";
    let mut stopping = false;
    let mut child_status = None;
    let mut storage_failed = false;
    let deadline = Instant::now() + max_runtime;
    loop {
        while let Ok(record) = line_rx.try_recv() {
            process_stream_line(
                record,
                run_id,
                &channel,
                &mut line_number,
                &mut observations,
                &mut issues,
                &mut diagnostics,
                storage.as_ref(),
                &mut storage_failed,
                configured_frequency_hz,
            );
        }
        if child_status.is_none()
            && !stopping
            && (cancel.load(Ordering::Acquire) || stop_rx.try_recv().is_ok())
        {
            stopping = true;
            outcome = "stopped";
            request_child_stop(child);
        }
        if child_status.is_none() && !stopping && storage_failed {
            stopping = true;
            outcome = "cleanup_uncertain";
            request_child_stop(child);
        }
        if child_status.is_none() && !stopping && Instant::now() >= deadline {
            stopping = true;
            outcome = "timeout";
            request_child_stop(child);
        }
        if child_status.is_none() {
            if let Ok(Some(status)) = child.try_wait() {
                child_status = Some(status);
            }
        }
        if child_status.is_some() && stdout_handle.is_finished() && stderr_handle.is_finished() {
            while let Ok(record) = line_rx.try_recv() {
                process_stream_line(
                    record,
                    run_id,
                    &channel,
                    &mut line_number,
                    &mut observations,
                    &mut issues,
                    &mut diagnostics,
                    storage.as_ref(),
                    &mut storage_failed,
                    configured_frequency_hz,
                );
            }
            let status = child_status.take().expect("child status was checked");
            let final_outcome = if stopping {
                outcome.to_owned()
            } else if status.success() {
                outcome.to_owned()
            } else {
                "failed".into()
            };
            let final_outcome = if storage_failed {
                "cleanup_uncertain".to_owned()
            } else {
                final_outcome
            };
            let diagnostic_tail: Vec<String> = diagnostics.into_iter().collect();
            let (journal_persisted, journal_error) = if let Some(storage) = &storage {
                finalize_session(
                    storage,
                    run_id,
                    &final_outcome,
                    status.code(),
                    &diagnostic_tail,
                )
            } else {
                (false, Some("journal storage is unavailable".into()))
            };
            if let Some(error) = &journal_error {
                channel.send(LiveEvent::Diagnostic {
                    run_id: run_id.to_owned(),
                    stream: "journal".into(),
                    message: format!("could not finalize {final_outcome} session: {error}"),
                });
            }
            channel.send(LiveEvent::Ended {
                run_id: run_id.to_owned(),
                outcome: final_outcome,
                exit_code: status.code(),
                observation_count: observations,
                diagnostic_tail,
                journal_persisted,
                journal_error,
            });
            let _ = stdout_handle.join();
            let _ = stderr_handle.join();
            break;
        }
        if child_status.is_some() && Instant::now() >= deadline + STREAM_DRAIN_TIMEOUT {
            let diagnostic_tail: Vec<String> = diagnostics.into_iter().collect();
            let exit_code = child_status.as_ref().and_then(|status| status.code());
            let (journal_persisted, journal_error) = if let Some(storage) = &storage {
                finalize_session(
                    storage,
                    run_id,
                    "cleanup_uncertain",
                    exit_code,
                    &diagnostic_tail,
                )
            } else {
                (false, Some("journal storage is unavailable".into()))
            };
            if let Some(error) = &journal_error {
                channel.send(LiveEvent::Diagnostic {
                    run_id: run_id.to_owned(),
                    stream: "journal".into(),
                    message: format!("could not finalize cleanup_uncertain session: {error}"),
                });
            }
            channel.send(LiveEvent::Ended {
                run_id: run_id.to_owned(),
                outcome: "cleanup_uncertain".into(),
                exit_code,
                observation_count: observations,
                diagnostic_tail,
                journal_persisted,
                journal_error,
            });
            return false;
        }
        thread::sleep(Duration::from_millis(20));
    }
    true
}

fn process_stream_line<S: EventSink>(
    record: StreamLine,
    run_id: &str,
    channel: &S,
    line_number: &mut u64,
    observations: &mut u64,
    issues: &mut u64,
    diagnostics: &mut VecDeque<String>,
    storage: Option<&Arc<JournalStore>>,
    storage_failed: &mut bool,
    configured_frequency_hz: Option<u64>,
) {
    let line = String::from_utf8_lossy(&record.bytes).into_owned();
    if record.stream == "stderr" {
        push_diagnostic(diagnostics, line.clone());
        if let Some(storage) = storage {
            if storage
                .record_diagnostic(run_id, "stderr", &line, now_ms() as i64)
                .is_err()
            {
                *storage_failed = true;
            }
        }
        channel.send(LiveEvent::Diagnostic {
            run_id: run_id.to_owned(),
            stream: "stderr".into(),
            message: line,
        });
        return;
    }

    *line_number += 1;
    if record.oversized {
        *issues += 1;
        if *issues <= MAX_ISSUES {
            channel.send(LiveEvent::Issue {
                run_id: run_id.to_owned(),
                line_number: *line_number,
                message: "JSONL line exceeded the 64 KiB safety limit".into(),
                raw_line: line,
            });
        } else if *issues == MAX_ISSUES + 1 {
            channel.send(LiveEvent::Diagnostic {
                run_id: run_id.to_owned(),
                stream: "stdout".into(),
                message:
                    "malformed-line issue limit reached; additional invalid lines were dropped"
                        .into(),
            });
        }
        return;
    }
    match parse_json_line(run_id, *line_number, &line) {
        Ok(mut observation) => {
            observation.configured_frequency_hz = configured_frequency_hz;
            *observations += 1;
            if let Some(storage) = storage {
                if storage.record_observation(&observation).is_err() {
                    *storage_failed = true;
                }
            }
            if *observations <= MAX_OBSERVATIONS {
                channel.send(LiveEvent::Observation(observation));
            } else if *observations == MAX_OBSERVATIONS + 1 {
                channel.send(LiveEvent::Diagnostic {
                    run_id: run_id.to_owned(),
                    stream: "stdout".into(),
                    message: "observation delivery limit reached; additional valid JSON objects were counted but not retained".into(),
                });
            }
        }
        Err(message) => {
            *issues += 1;
            if let Some(storage) = storage {
                if storage
                    .record_diagnostic(run_id, "parser", &message, now_ms() as i64)
                    .is_err()
                {
                    *storage_failed = true;
                }
            }
            if *issues <= MAX_ISSUES {
                channel.send(LiveEvent::Issue {
                    run_id: run_id.to_owned(),
                    line_number: *line_number,
                    message,
                    raw_line: line,
                });
            } else if *issues == MAX_ISSUES + 1 {
                channel.send(LiveEvent::Diagnostic {
                    run_id: run_id.to_owned(),
                    stream: "stdout".into(),
                    message:
                        "malformed-line issue limit reached; additional invalid lines were dropped"
                            .into(),
                });
            }
        }
    }
}

fn request_child_stop(child: &mut Child) -> bool {
    #[cfg(unix)]
    unsafe {
        // rtl_433 handles SIGINT as a normal user stop; retain a hard-kill fallback
        // so a wedged decoder cannot survive the expedition or application exit.
        let _ = libc::kill(child.id() as libc::pid_t, libc::SIGINT);
    }
    #[cfg(not(unix))]
    let _ = child.kill();

    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline {
        if matches!(child.try_wait(), Ok(Some(_))) {
            return true;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let _ = child.kill();
    child.wait().is_ok()
}

fn read_stream<R: Read>(reader: R, stream: &'static str, sender: mpsc::SyncSender<StreamLine>) {
    let mut reader = reader;
    let mut chunk = [0_u8; 4096];
    let mut line = Vec::with_capacity(MAX_LINE_BYTES);
    let mut oversized = false;
    loop {
        let count = match reader.read(&mut chunk) {
            Ok(0) => break,
            Ok(count) => count,
            Err(_) => break,
        };
        for byte in &chunk[..count] {
            if *byte == b'\n' {
                if sender
                    .send(StreamLine {
                        stream,
                        bytes: std::mem::take(&mut line),
                        oversized,
                    })
                    .is_err()
                {
                    return;
                }
                oversized = false;
                continue;
            }
            if line.len() < MAX_LINE_BYTES {
                line.push(*byte);
            } else {
                oversized = true;
            }
        }
    }
    if !line.is_empty() || oversized {
        let _ = sender.send(StreamLine {
            stream,
            bytes: line,
            oversized,
        });
    }
}

pub fn parse_json_line(
    run_id: &str,
    line_number: u64,
    raw_line: &str,
) -> Result<LiveObservation, String> {
    parse_json_line_for_frequency(run_id, line_number, raw_line, Some(CONFIGURED_FREQUENCY_HZ))
}

fn parse_json_line_for_frequency(
    run_id: &str,
    line_number: u64,
    raw_line: &str,
    configured_frequency_hz: Option<u64>,
) -> Result<LiveObservation, String> {
    if raw_line.len() > MAX_LINE_BYTES {
        return Err("JSONL line exceeded the 64 KiB safety limit".into());
    }
    let fields: Value =
        serde_json::from_str(raw_line).map_err(|_| "malformed JSON object".to_owned())?;
    let object = fields
        .as_object()
        .ok_or_else(|| "JSON line was valid but not an object".to_owned())?;
    let decoder_timestamp = object.get("time").cloned();
    let model = object
        .get("model")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let protocol = object.get("protocol").cloned();
    let reported_frequency = object.get("frequency").cloned();
    let reported_rssi = object.get("rssi").cloned();
    let reported_snr = object.get("snr").cloned();
    Ok(LiveObservation {
        run_id: run_id.into(),
        source_kind: "rtl_433_live".into(),
        line_number,
        raw_json: raw_line.into(),
        fields,
        receipt_timestamp_ms: now_ms(),
        decoder_timestamp,
        model,
        protocol,
        configured_frequency_hz,
        reported_frequency,
        reported_rssi,
        reported_snr,
    })
}

fn push_diagnostic(tail: &mut VecDeque<String>, message: String) {
    tail.push_back(truncate_utf8(&message, MAX_DIAGNOSTIC_BYTES));
    while tail.len() > MAX_DIAGNOSTICS {
        tail.pop_front();
    }
}

fn truncate_utf8(value: &str, max_bytes: usize) -> String {
    if value.len() <= max_bytes {
        return value.to_owned();
    }
    value
        .char_indices()
        .take_while(|(index, _)| *index < max_bytes)
        .map(|(_, character)| character)
        .collect()
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

fn finalize_session(
    storage: &JournalStore,
    run_id: &str,
    outcome: &str,
    exit_code: Option<i32>,
    diagnostic_tail: &[String],
) -> (bool, Option<String>) {
    match storage.finish_session(run_id, outcome, exit_code, now_ms() as i64, diagnostic_tail) {
        Ok(()) => (true, None),
        Err(error) => (false, Some(error)),
    }
}

pub fn shutdown(manager: &DecoderManager) {
    manager.stop();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[derive(Clone, Default)]
    struct VecSink(Arc<Mutex<Vec<LiveEvent>>>);

    impl EventSink for VecSink {
        fn send(&self, event: LiveEvent) {
            self.0.lock().unwrap().push(event);
        }
    }

    fn fixture_child(script: &str) -> Child {
        Command::new("sh")
            .args(["-c", script])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    }

    #[test]
    fn preflight_timeout_is_bounded_and_reaps_helper() {
        let mut child = fixture_child("sleep 10");
        let (_stop_tx, stop_rx) = mpsc::channel();
        let started = Instant::now();
        let result = wait_child_bounded(
            &mut child,
            &Arc::new(AtomicBool::new(false)),
            &stop_rx,
            Duration::from_millis(50),
            "fixture preflight",
        );
        assert!(started.elapsed() < Duration::from_secs(2));
        assert!(matches!(result, Err(LiveError::ReceiverBlocked { .. })));
        assert!(child.try_wait().unwrap().is_some());
    }

    #[test]
    fn stop_cancels_preflight_before_decoder_start() {
        let mut child = fixture_child("sleep 10");
        let (stop_tx, stop_rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        stop_tx.send(()).unwrap();
        let result = wait_child_bounded(
            &mut child,
            &cancel,
            &stop_rx,
            Duration::from_secs(2),
            "fixture preflight",
        );
        assert!(matches!(result, Err(LiveError::Internal { .. })));
        assert!(child.try_wait().unwrap().is_some());
    }

    #[test]
    fn stop_escalates_when_child_ignores_sigint() {
        let mut child = fixture_child("trap '' INT; sleep 10");
        let started = Instant::now();
        assert!(request_child_stop(&mut child));
        assert!(started.elapsed() < Duration::from_secs(3));
        assert!(child.try_wait().unwrap().is_some());
    }

    #[cfg(unix)]
    #[test]
    fn command_channel_fake_decoder_reaches_started_and_terminal_and_releases_owner() {
        let _env_lock = crate::TEST_ENV_LOCK
            .get_or_init(|| std::sync::Mutex::new(()))
            .lock()
            .unwrap();
        use std::fs;
        use std::os::unix::fs::PermissionsExt;

        let path = std::env::temp_dir().join(format!(
            "rf-pokedex-fake-decoder-{}-{}",
            std::process::id(),
            now_ms()
        ));
        fs::write(
            &path,
            "#!/bin/sh\nprintf '%s\\n' '{\"model\":\"fake\"}'\nprintf '%s\\n' 'fake diagnostic' >&2\nexec sleep 1\n",
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        unsafe {
            std::env::set_var("RF_POKEDEX_TEST_PREFLIGHT", "1");
            std::env::set_var("RF_POKEDEX_TEST_DECODER", &path);
        }

        let (event_tx, event_rx) = mpsc::channel();
        let command_returned = Arc::new(AtomicBool::new(false));
        let command_returned_for_channel = command_returned.clone();
        let channel = Channel::new(move |body| {
            let event = body.deserialize::<LiveEvent>().unwrap();
            let before_command_return = !command_returned_for_channel.load(Ordering::Acquire);
            event_tx.send((event, before_command_return)).unwrap();
            Ok(())
        });
        let manager = DecoderManager::default();
        let receiver = test_receiver();
        let run_id = start_live_expedition_inner(
            manager.clone(),
            receiver,
            ExplorationProfileRequest::default(),
            channel,
        )
        .unwrap();
        command_returned.store(true, Ordering::Release);
        let (first_event, first_before_return) =
            event_rx.recv_timeout(Duration::from_secs(1)).unwrap();
        assert!(matches!(first_event, LiveEvent::Stage { run_id: ref id, .. } if id == &run_id));
        assert!(first_before_return);

        let mut saw_started = false;
        let mut saw_ended = false;
        for _ in 0..16 {
            let (event, before_command_return) =
                event_rx.recv_timeout(Duration::from_secs(2)).unwrap();
            let _ = before_command_return;
            match event {
                LiveEvent::Started { run_id: id, .. } => {
                    assert_eq!(id, run_id);
                    saw_started = true;
                    manager.stop();
                }
                LiveEvent::Ended {
                    run_id: id,
                    outcome,
                    ..
                } => {
                    assert_eq!(id, run_id);
                    assert_eq!(outcome, "stopped");
                    saw_ended = true;
                    break;
                }
                _ => {}
            }
        }
        assert!(saw_started);
        assert!(saw_ended);
        assert!(manager.session.lock().unwrap().is_none());
        unsafe {
            std::env::remove_var("RF_POKEDEX_TEST_PREFLIGHT");
            std::env::remove_var("RF_POKEDEX_TEST_DECODER");
        }
        let _ = fs::remove_file(path);
    }

    fn test_receiver() -> ReceiverDescriptor {
        ReceiverDescriptor {
            index: 0,
            name: Some("fake receiver".into()),
            usb: crate::receiver_discovery::UsbDescriptor {
                manufacturer: Some("test".into()),
                product: Some("fake".into()),
                serial: Some("TEST-0001".into()),
                read_error: None,
            },
            identity: crate::receiver_discovery::ReceiverIdentity {
                quality: crate::receiver_discovery::IdentityQuality::UniqueSerial,
                selection_field: crate::receiver_discovery::SelectionField::UsbSerial,
                selection_value: Some("TEST-0001".into()),
                warning: None,
            },
            gain_capabilities: None,
        }
    }

    struct FakeProcess {
        stdout: Vec<&'static str>,
        stderr: Vec<&'static str>,
        exit_code: i32,
    }

    fn run_fake_process(run_id: &str, process: FakeProcess) -> Vec<LiveEvent> {
        let mut events = vec![LiveEvent::Diagnostic {
            run_id: run_id.into(),
            stream: "fake-process".into(),
            message: "process_running".into(),
        }];
        for (line_number, line) in process.stdout.into_iter().enumerate() {
            match parse_json_line(run_id, line_number as u64 + 1, line) {
                Ok(observation) => events.push(LiveEvent::Observation(observation)),
                Err(message) => events.push(LiveEvent::Issue {
                    run_id: run_id.into(),
                    line_number: line_number as u64 + 1,
                    message,
                    raw_line: line.into(),
                }),
            }
        }
        events.extend(
            process
                .stderr
                .into_iter()
                .map(|message| LiveEvent::Diagnostic {
                    run_id: run_id.into(),
                    stream: "stderr".into(),
                    message: message.into(),
                }),
        );
        events.push(LiveEvent::Ended {
            run_id: run_id.into(),
            outcome: "ended".into(),
            exit_code: Some(process.exit_code),
            observation_count: 1,
            diagnostic_tail: vec!["fixture diagnostic".into()],
            journal_persisted: true,
            journal_error: None,
        });
        events
    }

    #[test]
    fn command_is_explicit_and_never_uses_index() {
        assert_eq!(
            build_argv("ABC"),
            vec![
                "-c",
                "/dev/null",
                "-d",
                ":ABC",
                "-f",
                "433.92M",
                "-s",
                "250000",
                "-F",
                "json",
                "-T",
                "60"
            ]
        );
    }

    #[test]
    fn profile_validation_maps_fixed_315_without_hop_settings() {
        let plan = validate_profile(ExplorationProfileRequest {
            profile_id: "wireless_315_fixed".into(),
            duration_seconds: Some(20),
            dwell_seconds: None,
            sample_rate_hz: Some(1_024_000),
        })
        .unwrap();
        assert_eq!(plan.frequencies_hz, vec![315_000_000]);
        assert!(!plan.hopping);
        assert_eq!(plan.dwell_seconds, None);
        assert_eq!(
            build_argv_for_plan("ABC", &plan),
            vec![
                "-c",
                "/dev/null",
                "-d",
                ":ABC",
                "-f",
                "315M",
                "-s",
                "1024000",
                "-F",
                "json",
                "-T",
                "20"
            ]
        );
    }

    #[test]
    fn hop_profile_is_sequential_and_rejects_duplicate_or_unsupported_settings() {
        let plan = validate_profile(ExplorationProfileRequest {
            profile_id: "wireless_315_433_hop".into(),
            duration_seconds: Some(30),
            dwell_seconds: Some(7),
            sample_rate_hz: None,
        })
        .unwrap();
        assert_eq!(plan.frequencies_hz, vec![315_000_000, 433_920_000]);
        assert_eq!(plan.dwell_seconds, Some(7));
        assert!(plan.coverage_note.contains("not watched"));
        assert!(
            build_argv_for_plan("ABC", &plan)
                .windows(2)
                .any(|pair| pair[0] == "-H" && pair[1] == "7")
        );
        assert!(
            validate_profile(ExplorationProfileRequest {
                profile_id: "wireless_433_fixed".into(),
                duration_seconds: Some(0),
                dwell_seconds: None,
                sample_rate_hz: None,
            })
            .is_err()
        );
        assert!(
            validate_profile(ExplorationProfileRequest {
                profile_id: "wireless_433_fixed".into(),
                duration_seconds: None,
                dwell_seconds: Some(4),
                sample_rate_hz: None,
            })
            .is_err()
        );
        let bounded_hop = validate_profile(ExplorationProfileRequest {
            profile_id: "wireless_315_433_hop".into(),
            duration_seconds: Some(60),
            dwell_seconds: Some(60),
            sample_rate_hz: None,
        })
        .unwrap();
        assert!(bounded_hop.coverage_note.contains("may not be reached"));
    }

    #[test]
    fn lifecycle_payload_uses_frontend_camel_case_contract() {
        let payload = serde_json::to_value(LiveEvent::Started {
            run_id: "run-1".into(),
            decoder_version: "rtl_433 version test".into(),
            receiver: ReceiverDescriptor {
                index: 0,
                name: Some("test".into()),
                usb: crate::receiver_discovery::UsbDescriptor {
                    manufacturer: None,
                    product: None,
                    serial: Some("serial".into()),
                    read_error: None,
                },
                identity: crate::receiver_discovery::ReceiverIdentity {
                    quality: crate::receiver_discovery::IdentityQuality::UniqueSerial,
                    selection_field: crate::receiver_discovery::SelectionField::UsbSerial,
                    selection_value: Some("serial".into()),
                    warning: None,
                },
                gain_capabilities: None,
            },
            configured_frequency_hz: CONFIGURED_FREQUENCY_HZ,
            max_duration_seconds: MAX_DURATION_SECONDS,
            plan: validate_profile(ExplorationProfileRequest::default()).unwrap(),
        })
        .unwrap();
        assert_eq!(payload["event"], "started");
        assert_eq!(payload["data"]["runId"], "run-1");
        assert!(payload["data"].get("run_id").is_none());
        assert!(payload["data"].get("decoderVersion").is_some());
    }
    #[test]
    fn parses_and_preserves_unknown_json() {
        let parsed = parse_json_line(
            "run",
            4,
            r#"{"model":"X","unmodeled":{"v":true},"frequency":433920000}"#,
        )
        .unwrap();
        assert_eq!(
            parsed.raw_json,
            r#"{"model":"X","unmodeled":{"v":true},"frequency":433920000}"#
        );
        assert_eq!(parsed.source_kind, "rtl_433_live");
    }
    #[test]
    fn rejects_malformed_and_non_object_lines() {
        assert!(parse_json_line("run", 1, "not json").is_err());
        assert!(parse_json_line("run", 2, "[]").is_err());
    }

    #[test]
    fn version_detection_accepts_stderr_and_stdout_and_rejects_empty_or_failure() {
        assert_eq!(
            decoder_version_from_output(false, b"", b"version error"),
            Err("rtl_433 -V failed: version error".into())
        );
        assert_eq!(
            decoder_version_from_output(true, b"", b"rtl_433 version 25.12\n").unwrap(),
            "rtl_433 version 25.12"
        );
        assert_eq!(
            decoder_version_from_output(true, b"rtl_433 version 25.12\n", b"").unwrap(),
            "rtl_433 version 25.12"
        );
        assert_eq!(
            decoder_version_from_output(true, b"", b""),
            Err("rtl_433 returned no version information on stdout or stderr".into())
        );
        assert!(decoder_version_from_output(false, b"", b"").is_err());
    }

    #[test]
    fn process_supervision_drains_final_stdout_and_stderr_before_end() {
        let mut child = fixture_child(
            "printf '%s\\n' '{\"model\":\"last\"}'; printf '%s\\n' 'last diagnostic' >&2",
        );
        let sink = VecSink::default();
        supervise_child(
            "fixture-normal",
            &mut child,
            sink.clone(),
            mpsc::channel().1,
            Duration::from_secs(2),
            Arc::new(AtomicBool::new(false)),
            None,
            Some(CONFIGURED_FREQUENCY_HZ),
        );
        let events = sink.0.lock().unwrap();
        assert!(matches!(
            events
                .iter()
                .find(|event| matches!(event, LiveEvent::Observation(_))),
            Some(LiveEvent::Observation(_))
        ));
        assert!(matches!(events.iter().find(|event| matches!(event, LiveEvent::Diagnostic { message, .. } if message == "last diagnostic")), Some(LiveEvent::Diagnostic { .. })));
        assert!(
            matches!(events.last(), Some(LiveEvent::Ended { outcome, .. }) if outcome == "ended")
        );
    }

    #[test]
    fn process_supervision_stops_child_and_reaps_it() {
        let mut child = fixture_child("trap 'exit 0' INT; sleep 1");
        let (stop_tx, stop_rx) = mpsc::channel();
        let stopper = thread::spawn(move || {
            thread::sleep(Duration::from_millis(50));
            stop_tx.send(()).unwrap();
        });
        let sink = VecSink::default();
        supervise_child(
            "fixture-stop",
            &mut child,
            sink.clone(),
            stop_rx,
            Duration::from_secs(2),
            Arc::new(AtomicBool::new(false)),
            None,
            Some(CONFIGURED_FREQUENCY_HZ),
        );
        stopper.join().unwrap();
        assert!(
            matches!(sink.0.lock().unwrap().last(), Some(LiveEvent::Ended { outcome, .. }) if outcome == "stopped")
        );
        assert!(child.try_wait().unwrap().is_some());
    }

    #[test]
    fn process_supervision_applies_short_test_timeout() {
        let mut child = fixture_child("sleep 10");
        let sink = VecSink::default();
        supervise_child(
            "fixture-timeout",
            &mut child,
            sink.clone(),
            mpsc::channel().1,
            Duration::from_millis(50),
            Arc::new(AtomicBool::new(false)),
            None,
            Some(CONFIGURED_FREQUENCY_HZ),
        );
        assert!(
            matches!(sink.0.lock().unwrap().last(), Some(LiveEvent::Ended { outcome, .. }) if outcome == "timeout")
        );
    }

    #[test]
    fn process_supervision_reports_nonzero_exit() {
        let mut child = fixture_child("printf '%s\\n' '{\"model\":\"before-failure\"}'; exit 7");
        let sink = VecSink::default();
        supervise_child(
            "fixture-failure",
            &mut child,
            sink.clone(),
            mpsc::channel().1,
            Duration::from_secs(2),
            Arc::new(AtomicBool::new(false)),
            None,
            Some(CONFIGURED_FREQUENCY_HZ),
        );
        assert!(
            matches!(sink.0.lock().unwrap().last(), Some(LiveEvent::Ended { outcome, exit_code: Some(7), .. }) if outcome == "failed")
        );
    }

    #[test]
    fn bounded_reader_handles_unicode_and_oversized_lines_without_panicking() {
        let oversized = format!("{}\n", "x".repeat(MAX_LINE_BYTES + 32));
        let input = format!("{{\"text\":\"café\"}}\n{oversized}");
        let (sender, receiver) = mpsc::sync_channel(4);
        read_stream(std::io::Cursor::new(input.into_bytes()), "stdout", sender);
        let unicode = receiver.recv().unwrap();
        let large = receiver.recv().unwrap();
        assert!(!unicode.oversized);
        assert_eq!(
            String::from_utf8(unicode.bytes).unwrap(),
            r#"{"text":"café"}"#
        );
        assert!(large.oversized);
        assert_eq!(large.bytes.len(), MAX_LINE_BYTES);
    }

    #[test]
    fn startup_failure_is_reported_without_a_child() {
        let error = match spawn_decoder(
            "/definitely/missing/rtl_433",
            "SERIAL",
            &validate_profile(ExplorationProfileRequest::default()).unwrap(),
        ) {
            Ok(_) => panic!("missing decoder unexpectedly spawned"),
            Err(error) => error,
        };
        assert!(error.contains("decoder start failed"));
    }

    #[test]
    fn reservation_rejects_repeated_start_and_stop_cancels_startup() {
        let manager = DecoderManager::default();
        let (stop_rx, _cancel) = manager
            .reserve("first".into(), None, Instant::now())
            .unwrap();
        assert!(matches!(
            manager.reserve("second".into(), None, Instant::now()),
            Err(LiveError::AlreadyRunning)
        ));
        let manager_for_worker = manager.clone();
        let worker = thread::spawn(move || {
            assert!(stop_rx.recv_timeout(Duration::from_secs(1)).is_ok());
            manager_for_worker.clear_if("first");
        });
        manager.stop();
        worker.join().unwrap();
        assert!(
            manager
                .reserve("third".into(), None, Instant::now())
                .is_ok()
        );
    }

    #[test]
    fn fake_process_exercises_stream_lifecycle_without_hardware() {
        let events = run_fake_process(
            "fixture-run",
            FakeProcess {
                stdout: vec![r#"{"model":"Fixture","unknown":true}"#, "bad"],
                stderr: vec!["device diagnostic"],
                exit_code: 0,
            },
        );
        assert!(
            matches!(events.first(), Some(LiveEvent::Diagnostic { message, .. }) if message == "process_running")
        );
        assert!(
            matches!(events.get(1), Some(LiveEvent::Observation(item)) if item.run_id == "fixture-run")
        );
        assert!(matches!(events.get(2), Some(LiveEvent::Issue { .. })));
        assert!(matches!(
            events.last(),
            Some(LiveEvent::Ended {
                exit_code: Some(0),
                ..
            })
        ));
    }

    #[test]
    fn fake_decoder_supervisor_persists_observation_before_channel_delivery() {
        let path = std::env::temp_dir().join(format!(
            "rf-pokedex-supervisor-journal-{}-{}.sqlite",
            std::process::id(),
            now_ms()
        ));
        let store = JournalStore::open_for_test(path.clone()).unwrap();
        let receiver = test_receiver();
        store
            .create_session("fixture-persisted", &receiver, now_ms() as i64)
            .unwrap();
        store
            .mark_started(
                "fixture-persisted",
                "fake decoder 1",
                &receiver,
                now_ms() as i64,
            )
            .unwrap();
        let mut child = fixture_child("printf '%s\\n' '{\"model\":\"fixture\",\"unknown\":true}'");
        let sink = VecSink::default();
        supervise_child(
            "fixture-persisted",
            &mut child,
            sink,
            mpsc::channel().1,
            Duration::from_secs(2),
            Arc::new(AtomicBool::new(false)),
            Some(Arc::new(store)),
            Some(CONFIGURED_FREQUENCY_HZ),
        )
        .then_some(());
        let reopened = JournalStore::open_for_test(path.clone()).unwrap();
        let detail = reopened.get_session("fixture-persisted").unwrap().unwrap();
        assert_eq!(detail.session.outcome.as_deref(), Some("ended"));
        assert_eq!(detail.observations.len(), 1);
        assert_eq!(detail.observations[0].fields["unknown"], true);
        let _ = std::fs::remove_file(path);
    }
}
