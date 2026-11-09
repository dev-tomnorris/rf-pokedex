use crate::receiver_discovery::{
    IdentityQuality, LibRtlSdrEnumerator, ReceiverDescriptor, ReceiverScan, discover_receivers,
};
use crate::receiver_ownership::{ReceiverLease, ReceiverOwnership};
use crate::storage::JournalStore;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::process::{Child, Command, Output, Stdio};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::ipc::Channel;

pub const WEATHER_FREQUENCY_HZ: u64 = 162_450_000;
pub const WEATHER_CHANNELS_HZ: [u64; 7] = [
    162_400_000,
    162_425_000,
    162_450_000,
    162_475_000,
    162_500_000,
    162_525_000,
    162_550_000,
];
pub const WEATHER_AUDIO_RATE_HZ: u64 = 24_000;
const MAX_DURATION_SECONDS: u64 = 60;
const STOP_TIMEOUT: Duration = Duration::from_secs(3);
const DIAGNOSTIC_BYTES: usize = 8 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WeatherRadioRequest {
    pub receiver: ReceiverDescriptor,
    pub duration_seconds: Option<u64>,
    pub frequency_hz: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WeatherRadioPlan {
    pub engine: String,
    pub profile_id: String,
    pub profile_version: u32,
    pub frequencies_hz: Vec<u64>,
    pub hopping: bool,
    pub dwell_seconds: Option<u64>,
    pub sample_rate_hz: Option<u64>,
    pub coverage_kind: String,
    pub coverage_note: String,
    pub mode: String,
    pub demodulator: String,
    pub audio_backend: String,
    pub audio_format: String,
    pub audio_rate_hz: u64,
    pub duration_seconds: u64,
    pub provenance_note: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "event", content = "data")]
pub enum WeatherEvent {
    Stage {
        run_id: String,
        stage: String,
        elapsed_ms: u64,
        message: String,
    },
    Started {
        run_id: String,
        receiver: ReceiverDescriptor,
        plan: WeatherRadioPlan,
        backend_version: String,
    },
    AudioStatus {
        run_id: String,
        status: String,
        message: String,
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
        audio_status: String,
        diagnostic_tail: Vec<String>,
        journal_persisted: bool,
        journal_error: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum WeatherError {
    AlreadyRunning,
    ReceiverBlocked { message: String },
    AudioBackendUnavailable { message: String },
    InvalidConfiguration { message: String },
    Cancelled,
    Internal { message: String },
}

impl std::fmt::Display for WeatherError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AlreadyRunning => write!(f, "an expedition is already using the receiver"),
            Self::ReceiverBlocked { message }
            | Self::AudioBackendUnavailable { message }
            | Self::InvalidConfiguration { message }
            | Self::Internal { message } => f.write_str(message),
            Self::Cancelled => f.write_str("Weather Radio startup was cancelled"),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherStatus {
    pub run_id: String,
    pub state: String,
    pub outcome: Option<String>,
    pub audio_status: Option<String>,
    pub diagnostics: Vec<String>,
}
impl std::error::Error for WeatherError {}

trait EventSink: Send + Clone + 'static {
    fn send(&self, event: WeatherEvent);
}
impl EventSink for Channel<WeatherEvent> {
    fn send(&self, event: WeatherEvent) {
        let _ = Channel::send(self, event);
    }
}

struct Session {
    run_id: String,
    stop: mpsc::Sender<()>,
    cancel: Arc<AtomicBool>,
}

#[derive(Clone)]
pub struct WeatherRadioManager {
    session: Arc<Mutex<Option<Session>>>,
    storage: Arc<JournalStore>,
    ownership: ReceiverOwnership,
    terminal: Arc<Mutex<Option<WeatherStatus>>>,
}

impl WeatherRadioManager {
    pub fn with_storage_and_ownership(storage: JournalStore, ownership: ReceiverOwnership) -> Self {
        Self {
            session: Arc::new(Mutex::new(None)),
            storage: Arc::new(storage),
            ownership,
            terminal: Arc::new(Mutex::new(None)),
        }
    }

    fn reserve(
        &self,
        run_id: String,
        _started_at: Instant,
    ) -> Result<(mpsc::Receiver<()>, Arc<AtomicBool>, ReceiverLease), WeatherError> {
        let mut session = self.session.lock().map_err(|_| WeatherError::Internal {
            message: "weather session lock is unavailable".into(),
        })?;
        if session.is_some() {
            return Err(WeatherError::AlreadyRunning);
        }
        let lease = self
            .ownership
            .reserve()
            .map_err(|message| WeatherError::ReceiverBlocked { message })?;
        let (stop_tx, stop_rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        *session = Some(Session {
            run_id,
            stop: stop_tx,
            cancel: cancel.clone(),
        });
        Ok((stop_rx, cancel, lease))
    }

    fn clear(&self, run_id: &str) {
        if let Ok(mut session) = self.session.lock() {
            if session.as_ref().is_some_and(|s| s.run_id == run_id) {
                *session = None;
            }
        }
    }

    fn stop(&self) {
        let (stop, cancel) = self
            .session
            .lock()
            .ok()
            .and_then(|s| s.as_ref().map(|s| (s.stop.clone(), s.cancel.clone())))
            .unzip();
        if let Some(stop) = stop {
            if let Some(cancel) = cancel {
                cancel.store(true, Ordering::Release);
            }
            let _ = stop.send(());
        }
        let deadline = Instant::now() + Duration::from_secs(6);
        while Instant::now() < deadline && self.session.lock().map(|s| s.is_some()).unwrap_or(true)
        {
            thread::sleep(Duration::from_millis(20));
        }
    }

    pub fn shutdown(&self) {
        self.stop();
    }

    fn set_terminal(&self, status: WeatherStatus) {
        if let Ok(mut terminal) = self.terminal.lock() {
            *terminal = Some(status);
        }
    }

    fn status(&self, run_id: &str) -> WeatherStatus {
        if let Ok(terminal) = self.terminal.lock() {
            if let Some(status) = terminal.as_ref().filter(|status| status.run_id == run_id) {
                return status.clone();
            }
        }
        let active = self
            .session
            .lock()
            .map(|session| {
                session
                    .as_ref()
                    .is_some_and(|session| session.run_id == run_id)
            })
            .unwrap_or(false);
        WeatherStatus {
            run_id: run_id.into(),
            state: if active { "active" } else { "unknown" }.into(),
            outcome: None,
            audio_status: None,
            diagnostics: Vec::new(),
        }
    }
}

#[tauri::command]
pub async fn start_weather_radio(
    state: tauri::State<'_, WeatherRadioManager>,
    request: WeatherRadioRequest,
    channel: Channel<WeatherEvent>,
) -> Result<String, WeatherError> {
    let duration = request.duration_seconds.unwrap_or(MAX_DURATION_SECONDS);
    if !(1..=MAX_DURATION_SECONDS).contains(&duration) {
        return Err(WeatherError::InvalidConfiguration {
            message: format!(
                "Weather Radio duration must be between 1 and {MAX_DURATION_SECONDS} seconds"
            ),
        });
    }
    let frequency_hz = request.frequency_hz.unwrap_or(WEATHER_FREQUENCY_HZ);
    if !WEATHER_CHANNELS_HZ.contains(&frequency_hz) {
        return Err(WeatherError::InvalidConfiguration {
            message: "Weather Radio frequency must be one of the seven standard NOAA channels."
                .into(),
        });
    }
    let plan = WeatherRadioPlan { engine: "rtl-sdr-tools".into(), profile_id: format!("weather_radio_{frequency_hz}"), profile_version: 1, frequencies_hz: vec![frequency_hz], hopping: false, dwell_seconds: None, sample_rate_hz: None, coverage_kind: "fixed".into(), coverage_note: "One configured NOAA frequency is selected for the bounded run; rtl_fm output is configured for 24 kHz demodulated PCM, while the internal RF input sampling rate is not reported by this integration.".into(), mode: "NFM".into(), demodulator: "rtl_fm".into(), audio_backend: "pw-play / PipeWire".into(), audio_format: "signed 16-bit little-endian PCM, mono".into(), audio_rate_hz: WEATHER_AUDIO_RATE_HZ, duration_seconds: duration, provenance_note: "Live receiver audio only; process liveness does not confirm audible reception.".into() };
    let run_id = format!("weather-{}-{}", now_ms(), std::process::id());
    let started_at = Instant::now();
    let (stop_rx, cancel, lease) = state.reserve(run_id.clone(), started_at)?;
    if let Ok(mut terminal) = state.terminal.lock() {
        *terminal = None;
    }
    let requested =
        serde_json::json!({ "profileId": plan.profile_id, "durationSeconds": duration });
    if let Err(error) = state.storage.create_session_with_metadata(
        &run_id,
        "weather_radio_live",
        "rtl_fm + pw-play",
        &request.receiver,
        now_ms() as i64,
        frequency_hz,
        duration,
        &requested,
        &serde_json::to_value(&plan).unwrap(),
    ) {
        state.clear(&run_id);
        lease.release();
        return Err(WeatherError::Internal {
            message: format!("journal session could not be reserved: {error}"),
        });
    }
    let manager = state.inner().clone();
    let receiver = request.receiver;
    let storage = manager.storage.clone();
    let clear_id = run_id.clone();
    let return_id = run_id.clone();
    thread::spawn(move || {
        send_stage(
            &channel,
            &run_id,
            started_at,
            "preparing",
            "Validating receiver identity and audio backend.",
        );
        let result = run_session(
            &run_id, &receiver, &plan, &channel, &stop_rx, &cancel, started_at, &storage,
        );
        match result {
            Err(error) => {
                let message = error.to_string();
                let outcome =
                    if cancel.load(Ordering::Acquire) || matches!(error, WeatherError::Cancelled) {
                        "stopped"
                    } else {
                        "failed"
                    };
                send_event(
                    &channel,
                    WeatherEvent::Diagnostic {
                        run_id: run_id.clone(),
                        stream: "startup".into(),
                        message: message.clone(),
                    },
                );
                let (persisted, journal_error) = finish(
                    &storage,
                    &run_id,
                    outcome,
                    None,
                    "not_confirmed",
                    &[message.clone()],
                );
                send_event(
                    &channel,
                    WeatherEvent::Ended {
                        run_id: run_id.clone(),
                        outcome: outcome.into(),
                        exit_code: None,
                        audio_status: "not_confirmed".into(),
                        diagnostic_tail: vec![message.clone()],
                        journal_persisted: persisted,
                        journal_error,
                    },
                );
                manager.set_terminal(WeatherStatus {
                    run_id: run_id.clone(),
                    state: "terminal".into(),
                    outcome: Some(outcome.into()),
                    audio_status: Some("not_confirmed".into()),
                    diagnostics: vec![message],
                });
            }
            Ok((outcome, diagnostics)) => {
                manager.set_terminal(WeatherStatus {
                    run_id: run_id.clone(),
                    state: "terminal".into(),
                    outcome: Some(outcome),
                    audio_status: Some("not_confirmed".into()),
                    diagnostics,
                });
            }
        }
        manager.clear(&clear_id);
        lease.release();
    });
    Ok(return_id)
}

#[tauri::command]
pub async fn stop_weather_radio(
    state: tauri::State<'_, WeatherRadioManager>,
) -> Result<(), WeatherError> {
    let manager = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || manager.stop())
        .await
        .map_err(|e| WeatherError::Internal {
            message: format!("stop worker failed: {e}"),
        })?;
    Ok(())
}

#[tauri::command]
pub async fn get_weather_radio_status(
    state: tauri::State<'_, WeatherRadioManager>,
    run_id: String,
) -> Result<WeatherStatus, WeatherError> {
    Ok(state.status(&run_id))
}

fn run_session<S: EventSink>(
    run_id: &str,
    selected: &ReceiverDescriptor,
    plan: &WeatherRadioPlan,
    channel: &S,
    stop_rx: &mpsc::Receiver<()>,
    cancel: &Arc<AtomicBool>,
    started_at: Instant,
    storage: &Arc<JournalStore>,
) -> Result<(String, Vec<String>), WeatherError> {
    if cancel.load(Ordering::Acquire) || stop_rx.try_recv().is_ok() {
        return Err(WeatherError::Cancelled);
    }
    let scan = discover_receivers(&LibRtlSdrEnumerator::default()).map_err(|e| {
        WeatherError::ReceiverBlocked {
            message: format!("receiver preflight failed: {e}"),
        }
    })?;
    if cancel.load(Ordering::Acquire) || stop_rx.try_recv().is_ok() {
        return Err(WeatherError::Cancelled);
    }
    let receiver = revalidate_receiver(selected, &scan)?;
    let backend_version = backend_version()?;
    if cancel.load(Ordering::Acquire) || stop_rx.try_recv().is_ok() {
        return Err(WeatherError::Cancelled);
    }
    storage
        .mark_started(
            run_id,
            &format!("rtl_fm {backend_version}; pw-play PipeWire"),
            &receiver,
            now_ms() as i64,
        )
        .map_err(|e| WeatherError::Internal {
            message: format!("journal start write failed: {e}"),
        })?;
    send_stage(
        channel,
        run_id,
        started_at,
        "backend_ready",
        "rtl_fm and pw-play were found; acquisition has not started.",
    );
    send_event(
        channel,
        WeatherEvent::Started {
            run_id: run_id.into(),
            receiver: receiver.clone(),
            plan: plan.clone(),
            backend_version: backend_version.clone(),
        },
    );
    let mut demod = spawn_demod(&receiver, plan)?;
    let mut player = match spawn_player() {
        Ok(player) => player,
        Err(error) => {
            terminate(&mut demod);
            return Err(error);
        }
    };
    send_event(channel, WeatherEvent::AudioStatus { run_id: run_id.into(), status: "pipeline_running".into(), message: "Audio pipeline started; delivery to the selected PipeWire sink is being attempted. This does not confirm PCM delivery or a heard broadcast.".into() });
    let (copy_done_tx, copy_done_rx) = mpsc::channel();
    let diagnostics = Arc::new(Mutex::new(VecDeque::<String>::new()));
    let mut demod_stdout = demod.stdout.take().ok_or_else(|| WeatherError::Internal {
        message: "rtl_fm stdout was not piped".into(),
    })?;
    let mut player_stdin = player.stdin.take().ok_or_else(|| WeatherError::Internal {
        message: "pw-play stdin was not piped".into(),
    })?;
    let copy_run = run_id.to_owned();
    thread::spawn(move || {
        let result = copy_pcm(&mut demod_stdout, &mut player_stdin).map(|_| ());
        let _ = copy_done_tx.send((copy_run, result));
    });
    let demod_stderr = drain_stderr(
        run_id,
        demod.stderr.take(),
        channel,
        storage,
        diagnostics.clone(),
    );
    let player_stderr = drain_stderr(
        run_id,
        player.stderr.take(),
        channel,
        storage,
        diagnostics.clone(),
    );
    let deadline = Instant::now() + Duration::from_secs(plan.duration_seconds);
    let mut outcome = "ended";
    let mut exit_code = None;
    let mut copy_result = None;
    loop {
        if cancel.load(Ordering::Acquire) || stop_rx.try_recv().is_ok() {
            outcome = "stopped";
            terminate(&mut demod);
            terminate(&mut player);
        }
        if let Ok(Some(status)) = player.try_wait() {
            exit_code = status.code();
            if outcome == "ended" {
                outcome = if status.success() { "ended" } else { "failed" };
            }
            terminate(&mut demod);
        }
        if let Ok(Some(status)) = demod.try_wait() {
            exit_code = status.code();
            if outcome == "ended" {
                outcome = if status.success() { "ended" } else { "failed" };
            }
            terminate(&mut player);
        }
        if Instant::now() >= deadline && outcome == "ended" {
            outcome = "timeout";
            terminate(&mut demod);
            terminate(&mut player);
        }
        if demod.try_wait().ok().flatten().is_some() && player.try_wait().ok().flatten().is_some() {
            break;
        }
        if let Ok((_, result)) = copy_done_rx.try_recv() {
            copy_result = Some(result);
            if outcome != "ended" {
                break;
            }
        }
        thread::sleep(Duration::from_millis(20));
    }
    terminate(&mut demod);
    terminate(&mut player);
    if copy_result.is_none() {
        copy_result = copy_done_rx
            .recv_timeout(Duration::from_secs(1))
            .ok()
            .map(|(_, result)| result);
    }
    if let Some(Err(error)) = copy_result {
        let message = format!("PCM pipeline copy failed: {error}");
        if outcome == "ended" {
            outcome = "failed";
        }
        storage
            .record_diagnostic(run_id, "pcm_pipeline", &message, now_ms() as i64)
            .ok();
        diagnostics
            .lock()
            .ok()
            .map(|mut diagnostics| diagnostics.push_back(message.clone()));
        channel.send(WeatherEvent::Diagnostic {
            run_id: run_id.into(),
            stream: "pcm_pipeline".into(),
            message,
        });
    }
    let _ = demod_stderr.join();
    let _ = player_stderr.join();
    let diagnostic_tail = diagnostics
        .lock()
        .map(|diagnostics| diagnostics.iter().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    let (persisted, journal_error) = finish(
        storage,
        run_id,
        outcome,
        exit_code,
        "not_confirmed",
        &diagnostic_tail,
    );
    send_event(channel, WeatherEvent::AudioStatus { run_id: run_id.into(), status: "not_confirmed".into(), message: "The app can confirm process and cleanup state only; the user must confirm audible NOAA speech.".into() });
    send_event(
        channel,
        WeatherEvent::Ended {
            run_id: run_id.into(),
            outcome: outcome.into(),
            exit_code,
            audio_status: "not_confirmed".into(),
            diagnostic_tail: diagnostic_tail.clone(),
            journal_persisted: persisted,
            journal_error,
        },
    );
    Ok((outcome.into(), diagnostic_tail))
}

fn spawn_demod(
    receiver: &ReceiverDescriptor,
    plan: &WeatherRadioPlan,
) -> Result<Child, WeatherError> {
    Command::new("rtl_fm")
        .args(demod_args(receiver, plan))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| WeatherError::AudioBackendUnavailable {
            message: format!("could not start rtl_fm: {e}"),
        })
}

fn copy_pcm<R: Read, W: Write>(reader: &mut R, writer: &mut W) -> std::io::Result<u64> {
    std::io::copy(reader, writer)
}
fn spawn_player() -> Result<Child, WeatherError> {
    Command::new("pw-play")
        .args(player_args())
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .map_err(|e| WeatherError::AudioBackendUnavailable {
            message: format!("could not start pw-play: {e}"),
        })
}
fn demod_args(receiver: &ReceiverDescriptor, plan: &WeatherRadioPlan) -> Vec<String> {
    vec![
        "-f".into(),
        plan.frequencies_hz[0].to_string(),
        "-M".into(),
        "fm".into(),
        "-s".into(),
        plan.audio_rate_hz.to_string(),
        "-d".into(),
        receiver.index.to_string(),
        "-E".into(),
        "deemp".into(),
        "-E".into(),
        "dc".into(),
    ]
}
fn player_args() -> Vec<String> {
    vec![
        "--raw".into(),
        "--rate".into(),
        WEATHER_AUDIO_RATE_HZ.to_string(),
        "--channels".into(),
        "1".into(),
        "--format".into(),
        "s16".into(),
        "-".into(),
    ]
}
fn backend_version() -> Result<String, WeatherError> {
    let rtl = command_output_bounded("rtl_fm", &["-h"], "rtl_fm help")?;
    if !rtl.status.success() && rtl.stdout.is_empty() && rtl.stderr.is_empty() {
        return Err(WeatherError::AudioBackendUnavailable {
            message: "rtl_fm returned no help output".into(),
        });
    }
    let pw = command_output_bounded("pw-play", &["--version"], "pw-play version")?;
    if !pw.status.success() {
        return Err(WeatherError::AudioBackendUnavailable {
            message: "pw-play --version failed; no validated audio backend is available".into(),
        });
    }
    let version = String::from_utf8_lossy(&pw.stdout).trim().to_owned();
    Ok(if version.is_empty() {
        "rtl_fm installed; pw-play version unknown".into()
    } else {
        format!("rtl_fm installed; {version}")
    })
}

fn command_output_bounded(
    program: &str,
    args: &[&str],
    label: &str,
) -> Result<Output, WeatherError> {
    let mut child = Command::new(program)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| WeatherError::AudioBackendUnavailable {
            message: format!("{program} is unavailable: {error}"),
        })?;
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Ok(Some(_)) = child.try_wait() {
            return child.wait_with_output().map_err(|error| {
                WeatherError::AudioBackendUnavailable {
                    message: format!("could not collect {label} output: {error}"),
                }
            });
        }
        if Instant::now() >= deadline {
            terminate(&mut child);
            return Err(WeatherError::AudioBackendUnavailable {
                message: format!("{label} timed out; process termination was requested"),
            });
        }
        thread::sleep(Duration::from_millis(20));
    }
}
fn revalidate_receiver(
    selected: &ReceiverDescriptor,
    scan: &ReceiverScan,
) -> Result<ReceiverDescriptor, WeatherError> {
    if selected.identity.quality != IdentityQuality::UniqueSerial {
        return Err(WeatherError::ReceiverBlocked {
            message: "the selected receiver does not have a unique serial; rescan before listening"
                .into(),
        });
    }
    let serial = selected
        .usb
        .serial
        .as_deref()
        .ok_or_else(|| WeatherError::ReceiverBlocked {
            message: "the selected receiver has no unique serial; rescan before listening".into(),
        })?;
    let matches = scan
        .receivers
        .iter()
        .filter(|r| r.usb.serial.as_deref() == Some(serial))
        .collect::<Vec<_>>();
    if matches.len() != 1
        || matches[0].identity.quality != IdentityQuality::UniqueSerial
        || matches[0].name != selected.name
        || matches[0].usb.product != selected.usb.product
    {
        return Err(WeatherError::ReceiverBlocked {
            message: "receiver identity is missing, ambiguous, or changed; rescan and select again"
                .into(),
        });
    }
    Ok(matches[0].clone())
}
fn terminate(child: &mut Child) {
    #[cfg(unix)]
    unsafe {
        let _ = libc::kill(child.id() as libc::pid_t, libc::SIGINT);
    }
    let deadline = Instant::now() + STOP_TIMEOUT;
    while Instant::now() < deadline {
        if child.try_wait().ok().flatten().is_some() {
            return;
        }
        thread::sleep(Duration::from_millis(20));
    }
    let _ = child.kill();
    let _ = child.wait();
}
fn drain_stderr<S: EventSink>(
    run_id: &str,
    stderr: Option<impl Read + Send + 'static>,
    channel: &S,
    storage: &Arc<JournalStore>,
    diagnostics: Arc<Mutex<VecDeque<String>>>,
) -> thread::JoinHandle<()> {
    let run_id = run_id.to_owned();
    let channel = channel_as_clone(channel);
    let storage = storage.clone();
    if let Some(stderr) = stderr {
        return thread::spawn(move || {
            let mut text = String::new();
            let mut reader = stderr;
            let _ = reader.read_to_string(&mut text);
            if !text.trim().is_empty() {
                let message = truncate(&text);
                storage
                    .record_diagnostic(&run_id, "stderr", &message, now_ms() as i64)
                    .ok();
                diagnostics
                    .lock()
                    .ok()
                    .map(|mut diagnostics| diagnostics.push_back(message.clone()));
                channel.send(WeatherEvent::Diagnostic {
                    run_id,
                    stream: "stderr".into(),
                    message,
                });
            }
        });
    }
    thread::spawn(|| {})
}
fn channel_as_clone<S: EventSink>(channel: &S) -> S
where
    S: Clone,
{
    channel.clone()
}
fn send_stage<S: EventSink>(
    channel: &S,
    run_id: &str,
    started: Instant,
    stage: &str,
    message: &str,
) {
    channel.send(WeatherEvent::Stage {
        run_id: run_id.into(),
        stage: stage.into(),
        elapsed_ms: started.elapsed().as_millis() as u64,
        message: message.into(),
    });
}
fn send_event<S: EventSink>(channel: &S, event: WeatherEvent) {
    channel.send(event);
}
fn finish(
    storage: &JournalStore,
    run_id: &str,
    outcome: &str,
    exit_code: Option<i32>,
    audio_status: &str,
    diagnostics: &[String],
) -> (bool, Option<String>) {
    let mut diagnostics = diagnostics.to_vec();
    diagnostics.push(format!("audio_status={audio_status}"));
    match storage.finish_session(run_id, outcome, exit_code, now_ms() as i64, &diagnostics) {
        Ok(()) => (true, None),
        Err(e) => (false, Some(e)),
    }
}

pub fn shutdown(manager: &WeatherRadioManager) {
    manager.shutdown();
}

fn truncate(value: &str) -> String {
    if value.len() <= DIAGNOSTIC_BYTES {
        value.into()
    } else {
        value
            .char_indices()
            .take_while(|(i, _)| *i < DIAGNOSTIC_BYTES)
            .map(|(_, c)| c)
            .collect()
    }
}
fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::receiver_discovery::{
        IdentityQuality, ReceiverIdentity, SelectionField, UsbDescriptor,
    };

    fn receiver() -> ReceiverDescriptor {
        ReceiverDescriptor {
            index: 0,
            name: Some("SMArt XTR v5".into()),
            usb: UsbDescriptor {
                manufacturer: Some("Nooelec".into()),
                product: Some("SMArt XTR v5".into()),
                serial: Some("TEST-0001".into()),
                read_error: None,
            },
            identity: ReceiverIdentity {
                quality: IdentityQuality::UniqueSerial,
                selection_field: SelectionField::UsbSerial,
                selection_value: Some("TEST-0001".into()),
                warning: None,
            },
            gain_capabilities: None,
        }
    }

    fn plan() -> WeatherRadioPlan {
        WeatherRadioPlan {
            engine: "rtl-sdr-tools".into(),
            profile_id: "weather_radio_162450000".into(),
            profile_version: 1,
            frequencies_hz: vec![WEATHER_FREQUENCY_HZ],
            hopping: false,
            dwell_seconds: None,
            sample_rate_hz: None,
            coverage_kind: "fixed".into(),
            coverage_note: "test".into(),
            mode: "NFM".into(),
            demodulator: "rtl_fm".into(),
            audio_backend: "pw-play / PipeWire".into(),
            audio_format: "signed 16-bit little-endian PCM, mono".into(),
            audio_rate_hz: WEATHER_AUDIO_RATE_HZ,
            duration_seconds: 60,
            provenance_note: "process liveness does not confirm audible reception".into(),
        }
    }

    #[test]
    fn backend_arguments_preserve_verified_frequency_mode_and_pcm_contract() {
        let args = demod_args(&receiver(), &plan());
        assert_eq!(
            args,
            [
                "-f",
                "162450000",
                "-M",
                "fm",
                "-s",
                "24000",
                "-d",
                "0",
                "-E",
                "deemp",
                "-E",
                "dc"
            ]
        );
        assert_eq!(
            player_args(),
            [
                "--raw",
                "--rate",
                "24000",
                "--channels",
                "1",
                "--format",
                "s16",
                "-"
            ]
        );
    }

    #[test]
    fn receiver_revalidation_rejects_missing_or_changed_identity() {
        let scan = ReceiverScan {
            receivers: vec![receiver()],
        };
        assert!(revalidate_receiver(&receiver(), &scan).is_ok());
        let mut changed = receiver();
        changed.usb.product = Some("other".into());
        assert!(matches!(
            revalidate_receiver(&changed, &scan),
            Err(WeatherError::ReceiverBlocked { .. })
        ));
    }

    #[test]
    fn receiver_revalidation_uses_the_current_index_after_reordering() {
        let selected = receiver();
        let mut current = receiver();
        current.index = 1;
        let scan = ReceiverScan {
            receivers: vec![current.clone()],
        };
        let validated = revalidate_receiver(&selected, &scan).unwrap();
        assert_eq!(validated.index, 1);
        assert_eq!(demod_args(&validated, &plan())[7], "1");
    }

    #[test]
    fn receiver_revalidation_rejects_missing_serial_and_duplicate_serials() {
        let mut missing = receiver();
        missing.usb.serial = None;
        assert!(matches!(
            revalidate_receiver(
                &missing,
                &ReceiverScan {
                    receivers: vec![missing.clone()]
                }
            ),
            Err(WeatherError::ReceiverBlocked { .. })
        ));

        let first = receiver();
        let mut duplicate = receiver();
        duplicate.index = 1;
        let scan = ReceiverScan {
            receivers: vec![first, duplicate],
        };
        assert!(matches!(
            revalidate_receiver(&receiver(), &scan),
            Err(WeatherError::ReceiverBlocked { .. })
        ));
    }

    #[test]
    fn receiver_revalidation_rejects_an_invalid_selected_identity() {
        let mut invalid = receiver();
        invalid.identity.quality = IdentityQuality::MissingSerial;
        invalid.usb.serial = None;
        let scan = ReceiverScan {
            receivers: vec![receiver()],
        };
        assert!(matches!(
            revalidate_receiver(&invalid, &scan),
            Err(WeatherError::ReceiverBlocked { .. })
        ));
    }

    #[test]
    fn weather_plan_is_explicitly_not_an_audibility_claim() {
        let value = serde_json::to_value(plan()).unwrap();
        assert_eq!(value["frequencyHz"], serde_json::Value::Null);
        assert_eq!(value["frequenciesHz"][0], WEATHER_FREQUENCY_HZ);
        assert_eq!(value["sampleRateHz"], serde_json::Value::Null);
        assert_eq!(value["audioRateHz"], WEATHER_AUDIO_RATE_HZ);
        assert!(
            value["provenanceNote"]
                .as_str()
                .unwrap()
                .contains("process liveness")
        );
    }

    #[test]
    fn broken_pcm_pipe_is_retained_as_an_error() {
        struct BrokenWriter;
        impl Write for BrokenWriter {
            fn write(&mut self, _buffer: &[u8]) -> std::io::Result<usize> {
                Err(std::io::Error::new(
                    std::io::ErrorKind::BrokenPipe,
                    "fixture player exited",
                ))
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut reader = &b"pcm"[..];
        let error = copy_pcm(&mut reader, &mut BrokenWriter).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::BrokenPipe);
    }

    #[test]
    #[cfg(unix)]
    fn early_child_exit_is_observable_and_reapable() {
        let mut rtl = Command::new("sh")
            .args(["-c", "printf 'rtl startup failed\\n' >&2; exit 7"])
            .spawn()
            .unwrap();
        let status = rtl.wait().unwrap();
        assert_eq!(status.code(), Some(7));

        let mut player = Command::new("sh").args(["-c", "exit 9"]).spawn().unwrap();
        let status = player.wait().unwrap();
        assert_eq!(status.code(), Some(9));
    }

    #[test]
    fn startup_cancellation_sets_the_shared_cancel_signal() {
        let storage = JournalStore::open_for_test(
            std::env::temp_dir().join(format!("weather-cancel-{}.sqlite", now_ms())),
        )
        .unwrap();
        let manager =
            WeatherRadioManager::with_storage_and_ownership(storage, ReceiverOwnership::default());
        let (stop_rx, cancel, _lease) = manager
            .reserve("cancel-run".into(), Instant::now())
            .unwrap();
        let stopping = manager.clone();
        let handle = thread::spawn(move || stopping.stop());
        thread::sleep(Duration::from_millis(20));
        manager.clear("cancel-run");
        handle.join().unwrap();
        assert!(cancel.load(Ordering::Acquire));
        assert!(stop_rx.try_recv().is_ok());
    }

    #[test]
    #[cfg(unix)]
    fn shutdown_cancels_fake_processing_reaps_children_and_releases_receiver() {
        let storage = JournalStore::open_for_test(
            std::env::temp_dir().join(format!("weather-shutdown-{}.sqlite", now_ms())),
        )
        .unwrap();
        let ownership = ReceiverOwnership::default();
        let manager = WeatherRadioManager::with_storage_and_ownership(storage, ownership.clone());
        let (_stop_rx, cancel, lease) = manager
            .reserve("shutdown-run".into(), Instant::now())
            .unwrap();
        let mut rtl_fm = Command::new("sh").args(["-c", "sleep 30"]).spawn().unwrap();
        let mut pw_play = Command::new("sh").args(["-c", "sleep 30"]).spawn().unwrap();
        let worker_manager = manager.clone();
        let worker = thread::spawn(move || {
            while !cancel.load(Ordering::Acquire) {
                thread::sleep(Duration::from_millis(5));
            }
            terminate(&mut rtl_fm);
            terminate(&mut pw_play);
            worker_manager.clear("shutdown-run");
            lease.release();
            (rtl_fm, pw_play)
        });

        shutdown(&manager);
        let (mut rtl_fm, mut pw_play) = worker.join().unwrap();
        assert!(rtl_fm.try_wait().unwrap().is_some());
        assert!(pw_play.try_wait().unwrap().is_some());
        assert!(ownership.reserve().is_ok());
    }
}
