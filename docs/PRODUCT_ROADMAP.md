# RF Pokédex — Product and Capability Roadmap

**Status:** Product design baseline, approved direction: discovery-first  
**Date:** 2026-10-29  
**Target:** Linux desktop (Omarchy/Arch/Hyprland) first  
**Technology baseline:** Tauri 2, Rust, React, TypeScript; SQLite and decoder integrations in later milestones  
**Delivery:** Small, tested, human-reviewed increments implemented in OpenCode with local models

> **Mission:** Help people explore, identify, understand, preserve, and learn from radio signals. RF Pokédex is a discovery journal and scientific RF workspace, not a replacement for mature demodulators.

## 1. North-star experience

A person starts an **expedition** using a real SDR receiver or a clearly labeled sample source. They see honest device/session status, receive evidence-backed observations, investigate what was and was not decoded, save discoveries into a curated collection, and finish with a useful session summary. A successful expedition can legitimately have **zero decoded events**.

The repeating loop is **Explore → Observe → Identify → Collect → Learn → Explore**. The UX should be polished and delightful without inventing results or obscuring uncertainty.

### Core vocabulary (do not collapse these into one concept)

- **Expedition/session:** Bounded activity with start/end, input source, equipment, settings, outcomes and notes.
- **Capture:** Actual recording or artifact (I/Q, image, audio, spectrum data, structured decoder file) with format and provenance; not every observation has a capture.
- **Observation:** Evidence that something was seen, decoded, or manually noted at a time and frequency, including raw source data.
- **Decode:** Output emitted by a known decoder. Decoded data does **not** always establish exact physical-device identity.
- **Classification/hypothesis:** Inference from rules, metadata, DSP or ML, distinct from a confirmed decode or user assertion.
- **Discovery:** A curated entity in the user's collection, potentially associated with multiple observations. The association may be uncertain.
- **Signal detected:** Evidence of activity or energy; not necessarily decodable, identifiable or known to originate from one source.

Evidence statuses should include `decoded`, `observed_unidentified`, `user_identified`, and `hypothesis` (exact names can evolve). Do not fabricate confidence percentages. Where probabilistic confidence is later introduced, it requires calibration and meaningful evaluation.

## 2. Hard product constraints

1. **Local-first:** All captures, metadata, models and notes remain local unless the user explicitly enables an integration. No cloud/backend account in MVP.
2. **Honest provenance:** Every item records whether it came from live hardware, an imported file, a synthetic/test fixture, or manual entry. Never silently mix them.
3. **Receiver ownership:** An RTL-SDR dongle may not be controlled concurrently by multiple independent acquisition processes without a deliberate and tested sharing architecture. Present a clear busy/conflict state.
4. **Keep mature decoders:** Integrate `rtl_433` and SatDump using existing documented interfaces; do not reimplement their protocols by default.
5. **Replay first-class:** The UI, parsing, persistence, and classification pipeline work offline from deterministic fixtures. Hardware is a separate validation gate.
6. **Bounded processes:** No unmanaged orphan processes; explicit start/stop, timeouts, exit codes, stderr handling, cancellation and resource limits as appropriate.
7. **No pretend signals:** A visually engaging empty state is better than a fake waterfall, sample data passed off as live, or false-positive device recognition.
8. **Progressive complexity:** No Python sidecar, microservices, cloud dependencies, agent framework, or deep GPU requirement until a specific capability justifies them.
9. **Safe-by-default:** Passive reception only; no RF transmission functionality in baseline scope. Do not build features to intercept private communications or evade access controls.
10. **Human gates:** OpenCode may implement and test a bounded task, but it must not commit, push, create a PR, or expand scope without separate authorization.

## 3. Capability milestones and gates

Milestones are **ordered by dependency, not calendar dates**. Later capabilities are planned intentionally but not promised as automatic outcomes. Every milestone must document tested behavior, known gaps, and a demonstration possible without live RF when feasible.

### P0 — Product shell and verified development foundation [FIRST TASK]

**User value:** The application launches as a real compiled Tauri desktop experience, with a coherent visual identity and a clearly marked sample expedition.

**Implement:**
- Tauri 2 + React + TypeScript scaffold for Linux, strict TypeScript and standard formatter/linter.
- Three primary destinations: **Explore**, **Collection**, **Journal**, plus a discovery detail surface.
- Strong empty, loading, no-hardware, no-decode, and failure-state design; responsive layouts within desktop sizes.
- Read-only, *explicitly synthetic* JSONL sample observations parsed through a small validated adapter, with malformed/unknown-field tests.
- Source/provenance labels and a demo session journey. No live process, database, or real SDR claim yet.
- Developer commands, build checks, fixture contracts, and version/assumption records.

**Do not implement:** hardware detection, live `rtl_433`, SatDump control, SDR++ embedding, SQLite, Python, spectrum FFT, ML, LLM, accounts, achievements.

**Gate:** The app launches with `tauri dev`, build succeeds, tests pass, sample is visibly labeled synthetic, and all content in the demo is traceable to fixtures. If the environment cannot compile, report the exact unmet dependency; do not mark complete.

### P1 — First Discovery [MVP 0.1]

**User value:** A real RF listening session becomes a persistent, inspectable discovery journal; zero-decoding sessions remain useful.

**Implement:**
- Device selection using observed RTL-SDR enumeration rather than assuming `-d 0` is always correct (two Nooelec dongles are present).
- Supervised `rtl_433` subprocess with constrained arguments; line-delimited JSON ingestion; stdout/stderr separation; lifecycle states (idle/starting/running/stopping/ended/failed); cancellation and cleanup.
- Session recording in SQLite; append-only raw observations and source metadata (timestamp, frequency *when actually known*, selected receiver, decoder/version, input, raw event, processing status).
- Collection: save observations, add notes/tags, cautiously link repeat observations, inspect evidence and review history. Do not automatically merge physical devices solely by a `model` string.
- Fixture replay using the same normalized observation contract as live input. Import exported decoder JSONL where possible.
- Helpful no-signal diagnosis based on actual process status; do not imply a silent decoder is broken or a signal was received.
- First-run instructions and explicit error messages for missing external binary, USB device busy, unsupported profile or malformed decoder output.

**Gate:** An offline fixture can create and reopen a discovery; an empty live session saves correctly; parsing handles unknown fields and malformed lines without crashing; `rtl_433` starts/stops cleanly on the target machine; actual decode is demonstrated **only if real hardware emits one**. A successful physical decode is a separate reception milestone, not a prerequisite to shipping usable offline behavior.

### P2 — Spectrum Laboratory and I/Q foundations

**User value:** Users see and analyze **measured** RF energy and learn about FFTs, sample rates, modulation, and noise.

**Subphase A (offline first):**
- Import recorded I/Q with explicit sample format, rate, center frequency, gain when known, and provenance; support a small documented format set initially (e.g. raw CU8 plus metadata) rather than guessing formats.
- Deterministic FFT/power-spectrum and waterfall generation from files, documented units, window/overlap and normalization, basic bookmarks and export.
- DSP tests against synthetic tones, noise, multitone and modulation fixtures with numerical tolerances.

**Subphase B (live):**
- Evaluate Rust SDR acquisition options (librtlsdr binding/FFI, SoapySDR, or another documented library) through a small, isolated spike.
- Implement bounded streaming, backpressure, receiver locking, safe teardown, and visually responsive plots.
- Integrate raw I/Q recording and playback, sample-rate and frequency configuration; avoid simultaneous hardware owners.

**Gate:** A known synthetic tone appears at the correct FFT bin, measured frequencies/samples are reproducible offline, live plots come only from actual acquired I/Q, and receiver conflicts fail gracefully. SDR++ is not required for this phase.

### P3 — Orbital: SatDump-powered satellite explorer

**User value:** A satellite pass yields an expedition record and a gallery of authentic artifacts, with decoding provenance.

**Integration approach, in order:**
1. **Import-only:** Index user-selected SatDump output directories, images and known metadata/artifacts. Preserve raw files; never fake missing products.
2. **Offline command integration:** Launch an installed SatDump CLI with explicitly supported pipeline/input/output arguments; associate output and logs with a session. Validate the exact version/build, including the Meteor LRPT pipeline, before hardcoding a command.
3. **Live orchestration:** Optional SatDump-controlled reception using a specific receiver, with its own progress/exit semantics and exclusive ownership. Capture a known pass and show success/failure honestly.
4. **Pass planning:** Display predicted passes and suitable target choices, with verified TLE/position source, freshness/uncertainty and any hardware constraints. Evaluate whether to rely on SatDump tracking or a separate prediction library only after a design spike.

**Presentation:** Satellite collection pages, reception quality notes, image viewer, pass/attempt history and user-friendly explanations.

**Gate:** Previously generated SatDump artifacts import correctly; a real processing run's output is traceable to its command, version, inputs and products; broken/no-image receptions remain reviewable. No app claim that a Meteor image has been captured until one actually exists.

### P4 — Expand exploration modes and sources

**Candidate capabilities (prioritize based on actual hardware/data):**
- Radiosondes/weather-balloon tracking via an existing suitable decoder/tool and verified live-data outputs; track location only when received data warrants it.
- HF explorations using the Ham It Up Plus v2, with explicit upconverter offset, supported frequency-range and calibration requirements.
- Broader OOK/FSK device classes, decoding profile presets, source diversity and optional external file imports.
- Cross-session comparison and annotated collections: signal family, protocol, transmission pattern, pass context and quality.
- Optional SDR++ interoperability: launch installed SDR++ or evaluate a tested RigCTL server module for limited tuning/status control. Do **not** depend on fragile GUI embedding or assume the server exposes FFT bins or raw I/Q via a stable API.

**Gate:** Every new adapter has independent fixtures, versioned provenance, meaningful error states and a demonstrated real or explicitly offline path.

### P5 — RF machine-learning laboratory [STRATEGIC CORE]

**User value:** New analysis techniques solve problems the existing decoders cannot reliably solve, with measured effectiveness rather than AI theater.

**Prerequisites:** Explicit labels, consistent capture metadata, permissions to use recordings, controlled preprocessing, sufficient real/verified synthetic data, holdout datasets, training/test split that avoids leakage across the same receiver/session/device, and baselines.

**Ordered experiments:**

| Candidate problem | Conventional baseline | Proposed ML techniques | Output and evaluation |
| --- | --- | --- | --- |
| Locate candidate bursts in an I/Q recording | Threshold/energy detector, noise-floor estimate, optional CFAR | Anomaly detection / segmentation on spectral or temporal features | Precision/recall, false alarms per hour, latency; preserve raw intervals |
| Group *unknown* recurring signals | Engineered pulse/FFT features plus rule-based similarity | PCA/UMAP for visualization; DBSCAN/HDBSCAN or other clustering | Cluster stability, human review utility, adjusted Rand index if labeled |
| Recommend a decoder or broad modulation family | Rule-based modulation statistics, spectral heuristics | Supervised models on engineered features; later spectrogram CNN if justified | Accuracy/F1, calibrated uncertainty, out-of-distribution rejection; never claim exact device identity automatically |
| Detect unusual behavior among a known source's repeated transmissions | Simple rate, interval and distribution thresholds | Isolation Forest or other time-series anomaly models | Controlled false positives, robustness to seasonal/device shifts |
| Explain or predict reception quality for passes | Elevation, antenna, gain and SNR heuristics | Regression against captured pass metadata when sufficient real observations exist | MAE/calibration vs baseline; clearly express uncertainty |

**ML sequencing:** First create a labeled dataset and evaluation harness, then a non-ML baseline, then one narrowly scoped ML experiment, then ship only if it improves a meaningful metric. The DGX Spark can train and infer locally; exported lightweight models may run inside a worker or future Rust inference library. A Python worker is justified only when actual scientific/ML dependencies demand it. No autonomous RF decisions without user review.

**Gate:** A reproducible report states data provenance, baseline, metrics, confusion/errors, holdout method, limitations and the product decision (ship, experiment more, or reject). ML-generated hypotheses are clearly distinct from decodes.

### P6 — AI field guide and educational assistant

**User value:** Explain what the signal data actually says; teach RF concepts with traceable evidence and respectful uncertainty.

**Implement when grounded data exists:**
- Optional local Ollama-based explanation of structured decoder output, session context, instrument settings and glossary/reference documents.
- Guided investigations such as "why did my decoder find nothing?" that use observed logs/metadata, not guesses about invisible signals.
- DSP tutorials integrated with replayable labs and visual evidence; help distinguish modulation, protocol, hardware limits and propagation.
- Optional retrieval over curated local reference material; the LLM has no unbounded device control or file access.

**Out of scope:** LLM demodulation of raw I/Q as the primary decoding mechanism, invented confirmations, unsupervised transmission, agents that manipulate hardware without permission.

**Gate:** An explanation links to the observation and evidence it used; clear uncertainty when information is absent; offline use where the installed model permits; understandable failure when Ollama is unavailable; measures of factual reliability on curated test cases.

### P7 — Exploration missions and long-term polish

**User value:** Purposeful exploration, personal progress, and optional family-friendly challenges.

**Possible features:** Frequency-band missions, "make your first reliable decode" challenges, satellite-pass journal badges, save-and-compare exercises, protocol education quests, import/export, user-defined field-note templates, richer device illustrations and cross-device backup options.

**Rules:** Achievements distinguish synthetic demos, manual notes, decoder events and real measured signals; never encourage illegal/interfering transmission or imply unsafe access to protected communications.

**Gate:** Gamification rewards verified exploration, does not cause misleading scientific claims, and can be disabled.

## 4. Screen plan

| Surface | Early user benefit | Later evolution |
| --- | --- | --- |
| **Explore** | Source choice, run/stop, truthful status, decoded-event stream, guided sample expedition | Presets, measured spectrum, waterfall, live I/Q |
| **Collection** | Evidence-backed discovery cards, detail, grouping controls, notes | Signal families, clusters, ML suggestions, satellite species-like entries |
| **Journal** | Session history, empty attempts, source and settings | Comparisons, signal timelines, reception statistics |
| **Laboratory** | Not a main P0/P1 screen | Offline DSP, feature extraction, ML experimentation |
| **Orbital** | Not a main P0/P1 screen | SatDump output gallery, passes, downlinks, satellite history |
| **Field Guide** | Brief descriptions in detail views | Tutorials, local grounded LLM explanations and missions |

**Aesthetic:** Premium scientific desktop application with playful collectible identity; dark charcoal surfaces, measured accent colors, precise numerical displays and high-quality empty states—not a generic admin dashboard. Do not let aesthetics obstruct clear provenance.

## 5. Integration commitment matrix

| Engine/system | Commitment | Interface/boundary | Phase | Open decisions |
| --- | --- | --- | --- | --- |
| **rtl_433** | **Yes, core** | Rust-managed subprocess, JSON lines, verified CLI options; fixture/input-file replay | P1 | Version/format variations, serial enumeration, lifecycle on Omarchy |
| **SatDump** | **Yes, core for satellites** | Output artifact import first, then documented CLI `pipeline` and supported live operations; SatDump remains decoder engine | P3 | Installed binary/version, exact Meteor LRPT pipeline arguments and output files |
| **SDR++** | **Optional, not a prerequisite** | Independently run first; possible tested RigCTL integration and compatible recording import | P4 candidate | Actual installed RigCTL module capabilities, interop value vs maintenance |
| **Native receiver/DSP** | **Yes, separate subsystem** | Offline I/Q processor first, then evaluated Rust acquisition layer and FFT streaming | P2 | Library choice, bandwidth, performance and device sharing policy |
| **Python / SciPy / sklearn / PyTorch** | **Later only if needed** | Offline jobs or restricted local worker; versioned artifacts | P5 | Scientific stack and deployment footprint |
| **Ollama / local LLM** | **Optional AI capability, intentionally planned** | Structured evidence to model, user-opt-in explanations, no raw uncontrolled device actions | P6 | Model evaluation, hallucination controls, UX and inference location |
| **Waggle/Hive** | **Deferred** | Optional API/MCP later, not coupled to initial code | Beyond P7 | Proven product use case |

### Receiver scheduling

The ownership model is **one active controller per physical SDR device**. Stop/release, verify released or fail gracefully, then switch engines. Multiple dongles may operate independently if their hardware identities and pipelines are separately verified. Shared live I/Q transport, if ever added, is a separate future architecture project.

## 6. Data architecture and storage evolution

**P0:** Typed fixture parsing and UI state; no database requirement.  
**P1:** Local SQLite and file artifacts. Start with conceptual entities: `sessions`, `observations`, `discoveries`, `discovery_observation_links`, `artifacts`, and `sources/tool_versions`; exact SQL migration is an implementation decision requiring tests. 

**Observation envelope** (conceptual, not a fixed code schema):
- Durable observation ID and session ID
- Source kind (`live_sdr`, `decoder_jsonl_import`, `recorded_iq`, `satdump_artifact`, `synthetic_fixture`, `manual_note`)
- Capture/decoder timestamps, with time zone and unknowns explicit
- Source tool name/version, tool command/config and hardware identity when available
- Frequency Hz, sample rate and gain **only if known and applicable**
- Raw unmodified evidence or retained file reference plus integrity digest where appropriate
- Normalized fields with schema/version identifier, decoder-reported identifiers, explicit nullable/unknown fields
- Evidence status, hypothesis attribution, validation issues and user annotations

Avoid converting unknown values into zero, assuming every `id` is globally unique, assigning a model string to a unique physical device, or conflating session time with signal reception time.

## 7. Testing and release quality gates

- **Unit:** JSONL validation, unknown/malformed fields, provenance mapping, UTC/time handling, data migration, grouping rules, DSP numerical reference fixtures.
- **Component:** Mock/fixture adapter with the same contract as live; structured process lifecycle, startup failure, cancellation and stderr behavior.
- **Integration:** Installed tool version check, `rtl_433` live start/stop, `satdump` selected offline pipeline and real output import; no fake hardware pass.
- **UI:** Main navigation, empty/no-device/error/replay modes, keyboard usability and accessibility basics.
- **Build:** Rust checks/tests, TS checks/tests, Tauri Linux dev and compiled build, dependency/license audit appropriate to actual shipped artifacts.
- **ML:** Dataset lineage, train/validation/test separation, honest label source, basic metric baseline, reproducible seed, error analysis and rollback.

Every task report must separate **implemented**, **tested**, **hardware-validated**, and **remaining**. A passing fixture is not a successful satellite capture or physical sensor decode.

## 8. Development workflow with local OpenCode

- **Primary implementer:** locally served `qwen3-coder-next` in OpenCode, using its **actual exposed provider/model ID**. Coding focus and strong executable tests make it a reasonable default, but we evaluate it empirically.
- **Independent reviewer:** locally served `gpt-oss:120b` if its latency and tool use work acceptably; it reviews code and assumptions, not as an RF authority. If unavailable, use a separate pass with another model/human review.
- **Task size:** one bounded delivery per OpenCode iteration with an explicit forbidden-scope section.
- **Grounding:** check installed CLI `--help` / version, official docs and measured fixture output before relying on any RF fact. Unverified assumptions enter an evidence/decision log, not production logic.
- **Commit gate:** no autonomous commit, push, PR or broad refactor. Provide changed-file list, command outputs, unresolved questions and diff for human review.
- **Parallel work:** avoid until modular tests and ownership boundaries exist. Start sequentially.

## 9. Definition of a meaningful MVP

P0 demonstrates the product look and verified offline UI architecture. **P1 is the first usable RF Pokédex**: users can run a real `rtl_433` listening session, understand a silent session, inspect decoded results if any, save discoveries, and replay known data without requiring an SDR each time. P2 and P3 add the visually exciting DSP and satellite workflows; P5 and P6 make ML/AI a genuine scientific feature, not a promotional label.

## 10. Open items tracked rather than guessed

- Exact SatDump build/version/CLI pipeline syntax and Meteor M2-4 output format on Omarchy
- Whether SDR++ RigCTL module was built and enabled; specific functions available
- Exact local rtl_433 version, representative JSON output and current receiver identification
- UI design reference, iconography, naming and public trademark review (RF Pokédex is a working name)
- Linux packaging strategy and external tool prerequisites/license obligations
- Native SDR acquisition interface and raw I/Q storage format
- Which ML experiment has sufficient authentic labeled data to produce useful evidence

## 11. Primary references (verify against installed binaries)

- [rtl_433 README and CLI options](https://github.com/merbanan/rtl_433/blob/master/README.md)
- [rtl_433 Operation and machine-readable JSON](https://github.com/merbanan/rtl_433/blob/master/docs/OPERATION.md)
- [rtl_433 Starting, inputs and file replay](https://github.com/merbanan/rtl_433/blob/master/docs/STARTING.md)
- [SatDump documentation and CLI](https://docs.satdump.org/index.html)
- [SatDump Autotrack](https://github.com/SatDump/SatDump.Docs/blob/master/autotrack.rst)
- [SatDump product format](https://github.com/SatDump/SatDump.Docs/blob/master/product_spec.rst)
- [SDR++ official README](https://github.com/AlexandreRouma/SDRPlusPlus/blob/master/readme.md)
- [Tauri 2 external binaries](https://v2.tauri.app/develop/sidecar/)
- [Tauri shell plugin capabilities](https://v2.tauri.app/plugin/shell/)
- [OpenCode local model discovery](https://opencode.ai/v2/docs/models/)

**Document change policy:** Update as validated implementation facts emerge. Do not silently convert planned features into completed features or pretend upstream docs guarantee installed behavior.
