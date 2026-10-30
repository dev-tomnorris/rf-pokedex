# RF Pokédex — Task 003: Supervised Live `rtl_433` Expedition

**Milestone:** P1B — First real RF decoding workflow  
**State:** Proposed implementation task; human review required before commit  
**Starting point:** P0 foundation + Task 002 receiver discovery/selection, Tauri 2, React, TypeScript, Rust, Linux/Omarchy  
**Target hardware:** Nooelec NESDR SMArt XTR v5 (observed product string `SMArt XTR v5`, serial `00000001` in one-device scan). Never assume this is the only or globally uniquely identified receiver.

## 1. Goal and user experience

A user can select a receiver that was discovered by Task 002, click **Start listening**, and let RF Pokédex supervise an actual `rtl_433` process for a bounded 60-second expedition on 433.92 MHz. Valid decoded JSON messages appear as **live decoder observations**, with raw evidence and decoder provenance. The user can stop early. When the session ends, the UI shows observations (including zero), errors/warnings, and duration. No observations are persisted across app restarts.

This is a **decoder-backed experiment**, not a full spectrum analyzer or an assurance that any radio device will be captured. A running process is not proof of a radio signal or a successful acquisition until supported by diagnostics. A decoder JSON message is not proof of a unique physical-device identity.

## 2. Mandatory preflight

1. Read `AGENTS.md`, `docs/PRODUCT_ROADMAP.md`, `docs/INTEGRATION_DECISIONS.md`, `tasks/TASK_002_RECEIVER_DISCOVERY.md`, and this task completely.
2. Inspect `git status`, `git branch`, `git log -1` and source before changing anything. Confirm Task 002 was committed and pushed or that the human explicitly authorized building on an uncommitted baseline. If Task 002 is still uncommitted, **stop with a clear blocker**; never silently mix milestones.
3. Check installed `rtl_433 -V`, `rtl_433 -h`, `rtl_433 -d help`, `rtl_433 -F help`, and supported CLI arguments using read-only commands that do not start receiver acquisition. Previous report: rtl_433 25.12 and librtlsdr 2.0.3; verify actual installed versions. Confirm RTL-SDR backend availability in `-V` output. Verify any necessary executable path and environment; no global OS upgrades.
4. Inspect existing Tauri async-command and receiver-discovery implementation. Reuse existing typed structures and UI conventions. Verify current Tauri 2 API details against official documentation before coding.
5. Verify how `rtl_433` searches for default configuration files. Avoid allowing an incidental user or working-directory configuration to silently change receiver, frequency, output mode, or network behavior. Use an explicit controlled configuration approach supported by the installed version; document why it is safe. No MQTT/HTTP/network output, auto-saving I/Q, or hidden scan rules.

## 3. Scope

### A. Session lifecycle and ownership (Rust backend)

- Implement a **single managed decoder session** at a time per app instance, with explicit states such as `idle`, `starting`, `process_running`, `stopping`, `stopped`, `failed`. Keep the wording honest: `process_running` means the decoder process is alive; do not assert successful tuner acquisition solely from a process spawn.
- Start requires an explicitly selected receiver from Task 002. Never default to index 0 or another unspecified receiver.
- **Before starting**, perform fresh, read-only librtlsdr enumeration and revalidate selection against the observed descriptor. Prefer unique serial within the **current** scan, and pass it to `rtl_433` using its documented `-d :<serial>` selector. Ensure serial uniqueness and descriptor compatibility at that moment. Treat changed, missing, duplicate, or unreadable identities as **blocked**, with a clear message and rescan request. Do not quietly fall back to an index. A stale index or the mere existence of serial `00000001` is not sufficient. Explain that revalidation narrows but does not eliminate a physical hot-plug race.
- Launch only the installed `rtl_433` executable using Rust's process API and discrete, validated arguments: no shell concatenation, no arbitrary binary/path or CLI flags from frontend input. Use one initial **433.92 MHz** preset and a **60-second maximum expedition** (documented `-T 60`). Default settings must be visible; do not offer unverified gain/rate/decoder toggles in this task.
- Use the installed, verified JSON output mode (`-F json`) and device/frequency flags. Do not auto-enable protocol decoders that are disabled by default, intentionally force transmission, configure network outputs, or overwrite files.
- Keep stdout and stderr separate, process both concurrently to avoid pipe deadlocks, and capture the exit code/status. Preserve a bounded, sanitized diagnostic tail; avoid unbounded logs, event queues, or UI rendering. Enforce sensible per-line and total memory limits, with explicitly reported dropped/invalid output if limits are hit.
- Start/Stop must be idempotent and safe: reject/serialize double-starts, correctly handle stop during startup, use bounded graceful termination then forced termination when required, await child reaping, avoid leaked subprocesses, and transition state after unexpected exit or error. Ensure a decoder process is stopped on application exit. Explain limitations if external SDR applications race for the dongle; do **not** claim a system-wide USB lock. Verify no active decoder remains after Stop in tests and, if feasible, in the hardware smoke test.
- Avoid emitting stale events into a new session: associate each event with a unique per-run session identifier and ignore stale frontend events. Document what happens when UI navigates away or channel subscriptions are released.
- Prefer an appropriate Tauri 2 **typed Channel** for streamed messages, with commands for start/stop/status. Other verified mechanisms are acceptable if ordering, lifecycle, and typed event delivery are covered by tests. Do not block the main UI thread. Do not create a general-purpose agent service or external network listener.

### B. Live observation normalization and provenance

- Accept **one JSON object per line** from `rtl_433 -F json`; keep each original valid JSON object and its source line. Preserve additional/unknown fields without loss. Do not assume every event has `model`, `id`, `channel`, temperature, battery, frequency, or a timestamp.
- Malformed lines and non-object JSON must **not** become observations. Report them as bounded parser/diagnostic issues; do not crash or misidentify them as devices.
- Extend the existing observation model with explicit `source_kind` such as `rtl_433_live` (retaining `synthetic_fixture`), session/run ID, raw JSON, decoder identity/version, *configured* center frequency, receipt timestamp from the app, and decoder timestamp when actually supplied (kept separate and unaltered). Keep decoded metadata separate from claims about measured RF characteristics.
- Display device *model* or protocol when reported as a decoder claim; never promote a decoder message to a confirmed distinct physical device. If the output contains a `frequency` or `rssi`/`snr` field, distinguish it from the configured tuning frequency and do not invent absent metrics or confidence scores. Present optional fields safely.
- Keep synthetic observations visually and structurally distinct. A live view must not contain the fictional sample records or label replayed fixtures as live RF.
- Timestamp formatting must remain safe for malformed strings/numbers, and untrusted raw output must be escaped as text (never injected as HTML).

### C. Explore UI

- Add a clearly labeled **Live RTL-433 expedition** area using existing UI design language. It is available only after an explicit selection, with Start, Stop, state indicator, configured frequency (433.92 MHz), 60-second time limit, elapsed time, decoded-observation count, and a concise status/diagnostics panel.
- Show decoder observations as they arrive, with a detail view exposing raw JSON, source, version (if discovered), selected receiver descriptor, configured frequency, and observation receipt time.
- Handle: no receiver selected, stale/ambiguous receiver, binary missing/unsupported, device busy/permission failure, successful run with zero events, malformed output, normal expiry, early stop, unexpected process exit, and app shutdown.
- Do not use a fake spectrum/waterfall, signal strength animation, success badge, or placeholder events to imply active RF activity. A spinner may indicate process startup or waiting, not a measured signal.
- Retain existing Sample Expedition, Collection, Journal, fixture parsing, and provenance; clearly state that live observations are temporary until persistence is implemented in a later milestone. For Task 003, **do not merge live messages into the fictional specimen collection** as real identified devices.
- Support narrow-window layout and keyboard focus for new controls. If the backend is unavailable when running the frontend in an ordinary browser, show an appropriate message without crashing.

### D. Replayable, independently testable architecture

- Separate command construction, process supervision, JSONL decoding, and UI state from the actual RTL-SDR. Do not make testing require an attached dongle.
- Provide a deterministic fake process/stream runner or testable injected process abstraction that exercises state transitions and process lifecycle. A pure parser test alone is **insufficient** to validate supervised Start/Stop.
- Add fixture samples for valid mixed-schema JSON events, empty sessions, non-object lines, malformed JSON, large line handling, and unexpected/missing fields. Synthetic/fake-process tests must be labeled as tests and never counted as live hardware evidence.
- Do not implement arbitrary user-selected I/Q files or `rtl_433 -r` UI in this task. Record/playback integrations are planned, but live process control and JSONL test fixtures are enough for this milestone.

## 4. Minimum acceptance tests

### Rust / process layer

1. Explicit receiver selection required; no implicit first device.
2. Unique serial match and compatible descriptor allowed after fresh scan; mismatched, vanished, ambiguous/duplicate, missing serial, and unavailable descriptor cases blocked safely.
3. Deterministic, documented argv construction; no shell and no hidden config/network outputs.
4. Start succeeds only once; repeated Start rejected; stopping before ready and repeated Stop are safe.
5. Fake process streams multiple JSON events and stderr diagnostics without deadlock; ordered event delivery and session ID checked.
6. Valid object JSON preserved; missing optional fields, malformed/non-object lines, invalid timestamps, long lines and bounded queues handled safely.
7. Natural timeout or process completion, explicit cancellation, unexpected exit, and startup failure produce correct terminal state and cleanup; child is reaped.
8. Shutdown cleanup prevents a leftover managed child; a previous run cannot append late events to a new run.

### Frontend

9. No selected receiver → disabled Start and actionable guidance.
10. Selected receiver → Start, state transitions, Stop, zero-observation summary, errors and diagnostics displayed accurately.
11. Live observations are distinguishable from synthetic fixtures, and raw JSON remains accessible with no invented device IDs/measurement values.
12. Existing synthetic flow and navigation continue working; keyboard and responsive behavior remain usable.

### Real-world smoke test (run only if safe and receiver is available)

13. With other SDR applications closed and one explicitly selected receiver, perform a short **60-second** listening expedition at **433.92 MHz**. Record whether `rtl_433` actually starts/acquires successfully and whether it emits zero or more decoded observations. **Zero is an acceptable outcome**, not proof of a broken system.
14. Stop early in a separate run and verify that the process ends, resources are released to the extent directly observable, and Scan receivers remains functional. Do not force a device to transmit just to satisfy a test.

If physical verification is unavailable, state **hardware test not performed**. Do not fabricate a decode.

## 5. Hard exclusions

- No EEPROM writes, receiver resets, automatic serial changes, or radio transmission.
- No SatDump, SDR++, FFT, waterfall, I/Q recording, audio, radiosonde, or spectrum sampling implementation.
- No SQLite, permanent journal/discovery storage, cloud APIs, network telemetry, Python, ML, LLM, or achievements.
- No multi-receiver concurrent sessions, automatic receiver handoffs/reconnect, frequency hopping, auto gain calibration, or custom decoder configurations.
- No automatic commit, push, PR, or implementation of the next task.
- No broad system upgrades, dangerous root/udev changes, or changes outside this repository without explicit approval.

## 6. Verification and review report

Run, record, and distinguish actual results for:

- `npm run typecheck`
- `npm test -- --run`
- `npm run build`
- `source "$HOME/.cargo/env" && cargo check --manifest-path src-tauri/Cargo.toml`
- `source "$HOME/.cargo/env" && cargo test --manifest-path src-tauri/Cargo.toml`
- `source "$HOME/.cargo/env" && npm run tauri build`
- `git diff --check` (and check staged files only if anything was staged)
- Manual desktop interaction and hardware smoke tests when available; note Wayland/GBM workaround if needed.

Deliver a concise but complete report with: changed files; architecture choices; exact verified `rtl_433` version and argv/config handling; receiver-selection/revalidation behavior; lifecycle and child cleanup evidence; decoder fields and provenance; observed test counts; build results; real RF observation count (including zero); any errors/limitations; Git status. Clearly separate fixture tests from hardware validation.

**Stop without committing. Human review is the delivery gate.**

## 7. Reference sources (verify installed versions)

- Official rtl_433 Getting Started: https://github.com/merbanan/rtl_433/blob/master/docs/STARTING.md
- Official rtl_433 Operation: https://github.com/merbanan/rtl_433/blob/master/docs/OPERATION.md
- Official Tauri v2 calling Rust: https://v2.tauri.app/develop/calling-rust/
- Official Tauri v2 calling frontend: https://v2.tauri.app/develop/calling-frontend/

**Follow-up milestones:** Task 004 can address local persistence and durable observations; separate later work will integrate SatDump and native DSP according to the product roadmap.
