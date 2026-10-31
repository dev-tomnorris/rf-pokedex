# Task 006 — NOAA Weather Radio: First Audible Expedition

**Status:** Proposed *next* user-visible task **after Task 005 is independently reviewed and committed**. This document defines product acceptance and an implementation investigation, **not permission to interrupt Task 005** or a claim that NOAA audio is already working.

**Mission:** RF Pokédex should let the user choose Weather Radio, tune the known local **162.450 MHz** station with the previously verified Nooelec SMArt XTR v5, **hear a genuine broadcast under app control**, stop reliably, and review an honest saved Journal record. External reception using SDR++ is evidence the station is worth attempting, not proof that an app audio pipeline already exists.

## 1. First-session acceptance story

1. Open Explore → **Weather Radio**; see *available* vs *planned* capabilities honestly. Select a verified receiver. The selected channel defaults to 162.450 MHz for the first field test but is displayed and documented, not a secret hardcode.
2. Before listening, inspect the real tune target (Hz), NFM demodulation, known hardware/settings, audio backend and speaker/output choice where feasible; unsupported controls are not interactive.
3. Press **Listen**. The app starts a validated, supervised receive + NFM demodulate + audio-playback path. Distinguish starting, listening, errors, no audio, stopping, ended, and uncertain cleanup. A launched process **is not evidence of audible reception**.
4. Hear understandable real NOAA voice during a suitable test; show elapsed time and useful diagnostic feedback. Never synthesize a live waveform or invent a voice transcript.
5. Press **Stop**, release hardware, handle cancellation/errors and save receiver/frequency/mode/backend/elapsed/outcome/diagnostics in Journal. A stopped listening session remains inspectable after restart, even with no audio captured or recognized.
6. Explain antenna/signal prerequisites. No NFM audio belongs in `rtl_433` JSON or gets promoted into a synthetic sensor discovery.

## 2. Technical feasibility gate (before full implementation)

- Inspect current repository after Task 005, implemented receiver/decoder ownership semantics, Tauri IPC, SQLite schema, and task constraints.
- Inspect **installed local** demodulation, piping/playback options and relevant `--help`/versions. Candidate approaches may include a supervised NFM RTL-SDR CLI plus an audio playback tool or a documented native audio engine, but **do not select without a bounded hardware/software spike**. No assumption that SDR++'s GUI/control interface provides an embeddable audio stream.
- Determine whether receiver ownership is managed by shared Rust control or external-process exclusivity. Respect busy/uncertain cleanup states and never run competing hardware clients.
- Verify actual output sample format/rate, audio buffering, gain/demod settings, startup latency, device stop/reaping and stdout/stderr draining; report any limitations or distro-level prerequisites.
- If the technical spike reveals more than one safe bounded increment, implement **006A Backend/Audio Feasibility** then **006B Guided Listening UX/Journal**; **do not declare Task 006 complete until the end-to-end audible session succeeds on real hardware**.

## 3. Data and UX requirements

- Persist **request and effective settings** including RF center frequency, demodulation mode, decoder/audio backend versions (if known), receiver identity and session result; do not present pretend signal-strength figures, quality estimates, transcripts or decoded messages.
- Clear user control over listening/stop. Session lifecycle and Journal records must survive app restart with meaningful recovery status.
- Keep synthetic fixtures/test audio explicitly marked synthetic or offline; never write them into the user's real live-radio evidence without provenance.
- Maintain accessible keyboard operation and honest empty/no-USB/busy/no-output/error states.
- Do not make use of the DGX Spark, Python ML, SatDump or cloud accounts necessary for audio playback.

## 4. Explicitly out of scope for first acceptance

- Automatic surveys of all seven NOAA frequencies, or claims of simultaneous monitoring.
- SAME/EAS message decoding, voice transcription, automatic alerts, geolocation inference or weather forecasting.
- Audio recording by default; raw I/Q storage; FFT/waterfall; SDR++ reimplementation; FM broadcast WFM mode; SatDump; ML/LLM.
- Automatic Collection specimen creation from a voice station without an appropriate evidence/identity model.

These may be separate enhancements after the first listening win; don't let them block it.

## 5. Validation and delivery

- Deterministic tests for settings validation, busy receiver, nonexistent backend, subprocess lifecycle and cancellation, audio pipeline failures, Journal persistence/recovery, provenance and frontend states.
- Document exact installed backend commands/versions, required audio device assumptions and bounded field-test steps; avoid unverified flag lists in the specification.
- **Hardware gate:** app-controlled live NFM receiver audio heard on 162.450 MHz (or another verified NOAA channel if reception conditions require); clear Stop and journaled outcome. If no reception is achieved, report it, **do not call the hardware gate passed**.
- Show full Rust/TypeScript tests and builds, no regression in 005 sensor profiles, no autonomous commit/push, and stop for independent source/UI review.

Read `README.md`, `AGENTS.md`, `docs/PRODUCT_ROADMAP.md`, `docs/USER_GUIDE.md`, `docs/TECHNOLOGY_AND_INTEGRATIONS.md`, `docs/INTEGRATION_DECISIONS.md`, the current Task 005 implementation and this spec before starting. The seven long-term ML/AI targets remain in `docs/ML_AI_RESEARCH_PLAN.md`.
