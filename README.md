# RF Pokédex

**An evidence-first radio discovery workstation.** Explore real signals, investigate what the receiver measured, preserve field notes and decoder evidence, and gradually learn DSP and machine learning—all through a local-first Linux desktop app.

> **Product principle:** Guided discovery without sacrificing technical control. Choose a goal, scan/tune/receive with an appropriate engine, inspect the evidence, investigate unknowns, curate genuine discoveries, and decide what to explore next.

**Current status (2026-11-05):** P0 desktop foundation, P1 receiver discovery, supervised `rtl_433` sessions, durable SQLite Journal, evidence-backed curated Collection, Task 006 NOAA Weather Radio, Task 007 Laboratory, Task 007B native I/Q capture, bounded Task 007C Explore Discovery, accepted Task 007D-A Research Investigations and Collection, accepted Task 007D-B1 evidence-driven research summaries, accepted Task 007D-B2.1 durable guided experiment planning, **accepted Task 007D-B2.2 guided acquisition/evidence handoffs**, **Task 007D-B2.3 deterministic evidence comparison and human learning persistence**, **accepted Task 007D-C1/C2/C3 agentic research workflow**, and **accepted Task 008 SatDump evidence import** are present. B2.3 compares authentic stored metadata and survey-relative measurements only; it does not infer identity, calibrated power or SNR. Task 008 was accepted with an authentic October 30, 2026 Meteor M2-x output inventory; no successful satellite imagery or decode was claimed. Live provider acceptance remains separate from automated fixture coverage. Task 007B, Task 007C and C3 were hardware-accepted on a Nooelec SMArt XTR v5; B1, B2.1, B2.2 and Task 008 were human-accepted on Omarchy with genuine persisted evidence. C3's accepted native follow-up captured 97,755,000 Hz at 1,024,000 samples/s for 10 seconds on serial `00000001`, producing 20,480,000 bytes; extensive sample saturation remains a data-quality observation, not a software failure. A real sensor decode and successful satellite imagery capture have **not** yet been demonstrated.

## What are we building?

RF Pokédex is **not** intended to replace the sophisticated live-radio controls of SDR++ or the satellite demodulation pipelines of SatDump. Its differentiator is a coherent scientific discovery loop across sources and processing engines:

**Choose discovery goal → scan/tune/listen/receive → detect and decode → preserve evidence → investigate with DSP/ML → curate and learn → plan next expedition.**

- **Guided Explore:** choose Wireless Sensors, Weather Radio, Satellites, Unknown Signals, or other modes. The application proposes sensible settings and shows why. Planned modes are labeled as such.
- **Manual Explore:** inspect/override supported frequency, receiver, gain, sample rate, duration, mode and coverage. Advanced control should never be hidden behind a simplified-only interface.
- **Journal:** permanent records of actual sessions, including useful zero-decode attempts, equipment, settings, outcomes and diagnostics.
- **Collection:** user-curated legacy rtl_433 discoveries and research specimens backed by saved authentic evidence. Existing specimens link back to their investigation; no model-name-based or evidence-link-based claims of unique physical identity.
- **Spectrum Laboratory:** reproducible offline I/Q analysis, FFT/waterfall, signal measurements, replay, and durable capture references; feature extraction, ML experiments and selective live spectrum remain future work.
- **Orbital (Task 008 import):** browse bounded existing SatDump output directories with durable provenance; SatDump processing and live reception remain future work.
- **Global AI assistant (C1/C2/C3):** optional Ollama or OpenAI conversations, persistent across the workspace, with bounded history, model-directed source-linked read-only retrieval, current-screen awareness, and one human-approved native I/Q follow-up. It is not a measurement authority and cannot start hardware without a validated single-use approval.

Read the [User Guide](docs/USER_GUIDE.md) for the intended end-to-end experience and what is available today. Read [Technology & Integrations](docs/TECHNOLOGY_AND_INTEGRATIONS.md) for what SDR++, SatDump, `rtl_433`, DSP and RF Pokédex each do. The [Product Roadmap](docs/PRODUCT_ROADMAP.md) and [ML/AI Research Plan](docs/ML_AI_RESEARCH_PLAN.md) capture our complete agreed direction, including all seven research goals. The [RF Glossary](docs/RF_GLOSSARY.md) explains terminology.

## Quick start — existing implementation

```bash
npm install
source "$HOME/.cargo/env"
npm run tauri dev
```

On the current Omarchy/NVIDIA setup, the following workaround has been useful where the standard Wayland webview has problems:

```bash
WEBKIT_DISABLE_DMABUF_RENDERER=1 GDK_BACKEND=x11 npm run tauri dev
```

Run checks:

```bash
npm run typecheck
npm test -- --run
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo check --manifest-path src-tauri/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri build
```

The reference development environment has used Node.js 26.12.1, npm 11.20.0, Rust/Cargo 1.99.1, Tauri CLI 2.12.4 and WebKitGTK 4.1 development dependencies. Verify your *installed* versions; these are recorded environment facts, not universal minimums. Do not perform full OS upgrades just to satisfy a speculative requirement.

### Implemented behavior and boundaries

- **Explore:** explicit read-only `librtlsdr` device enumeration and session-only receiver selection; safe serial revalidation before decoder start. No arbitrary USB-index fallback for acquisition.
- **Live sensor session:** supervised `rtl_433` 25.12 with validated 433.92 MHz, 315 MHz, and sequential 315/433.92 MHz Wireless Sensor profiles, bounded duration/dwell/sample-rate controls, JSON observation ingestion, lifecycle and cleanup diagnostics, and explicit provenance. Decoder-process liveness alone does not establish sample reception or a decoded device.
- **Local storage:** Rust-managed SQLite database in Tauri app-local data. Completed, manually stopped, failed and interrupted real sessions can be distinguished. Real observations are retained with raw evidence and can be curated by the user.
- **Synthetic demo:** offline fixture parsing with validation issues, sample expedition and read-only Sample Gallery. Synthetic data never enters the real Collection.
- **Bounded discovery:** Explore Discovery surveys small sequential ranges with genuine native I/Q, relative FFT energy candidates, explicit windows/gaps and durable `rf_survey_live` evidence. It does not continuously watch untuned frequencies, identify stations/devices/protocols, or add peaks to Collection. Guided presets and capture handoff remain under human review for Task 007C.
- **Guided experiments B2.1/B2.2/B2.3:** Investigations support reviewed or manual plans, bounded proposed settings, explicit handoffs into existing Explore/I/Q/Laboratory workflows, return-to-experiment context, durable lifecycle history and user-authored outcomes. B2.3 adds property-specific compatibility findings, source-linked differences, grounded next-investigation recommendations and separate human learning records. Authentic persisted output can be attached through a reviewed picker using the v14 `output` role; it is never synthetic, duplicated, or an automatic experiment completion.
- **Not yet implemented:** FM broadcast audio; SatDump processing/orchestration, frame decoding and imagery rendering; radiosondes; ML; autonomous experiment loops, record writes and raw-sample LLM analysis; advanced recommendation prioritization; 007D-B3 Collection learning progression; cloud accounts and ChatGPT sign-in. Task 008 imports bounded SatDump metadata and file provenance only. The offline Laboratory accepts its documented SigMF/raw-IQ subset and computes measured FFT/waterfall results; NOAA Weather Radio remains a single-channel bounded listener. C3 only permits bounded reads, a reviewable proposal and one approved capture through the existing supervised path. The accepted 007D-A notebook, B1 Investigation at a glance, deterministic field-guide-2/research-summary-1 projections, B2.1/B2.2/B2.3 experiment records and C1/C2/C3 assistant responses do not make automatic signal identification or classification claims.

### Safety and honest evidence

This is a passive-reception project, local-first by default. Never label synthetic UI graphics as measured RF or a guessed classification as a confirmed physical identity. A quiet session is valid; a decoded event is not necessarily a unique device. One process owns one dongle at a time. No automatic background transmission or unauthorized access to protected communications.

## Architecture and development discipline

- **Tauri/Rust:** hardware access, native processes, ownership, local storage and normalized evidence.
- **React/TypeScript:** guided/manual interface, provenance, Journal, Collection, and future visualization.
- **External engines:** `rtl_433` now; SatDump later for satellite processing; SDR++ optional independent companion/interoperability candidate.
- **Scientific data:** SQLite for relationships/metadata; bounded files for I/Q, audio/images and other artifacts. Evaluate **SigMF** for recorded-signal metadata rather than creating an incompatible format without need.
- **ML/AI:** baseline DSP/statistics first; reproducible datasets and held-out tests; models only when demonstrably useful. DGX Spark is optional compute, not a requirement for daily exploration.

OpenCode work remains **task-scoped and human-reviewed**: inspect installed software/docs, implement one milestone, run tests and hardware tests separately, report results and limitations, and stop without autonomous commit/push.

## Near-term sequence — first audible field win

1. **Task 005 — Exploration Profiles (implemented, pending independent review):** safe 433.92/315 MHz Wireless Sensor presets, honest hopping/dwell, bounded advanced settings, and effective settings in the Journal. **Its existing scope and specification remain unchanged.** [Task 005 specification](tasks/TASK_005_EXPLORATION_PROFILES.md).
2. **Task 006 — NOAA Weather Radio:** the validated 162.450 MHz `rtl_fm`/PipeWire backend and Journal path are implemented, and the first *audible* RF Pokédex expedition has passed hardware acceptance. Select the XTR receiver, listen to real audio, stop safely, and save truthful settings/outcome. Begin with one known channel; optional seven-channel checking and alert decoding are later enhancements. [Task 006 experience specification](tasks/TASK_006_NOAA_WEATHER_RADIO.md).
3. **Task 007 — Offline Spectrum Laboratory:** import known-format I/Q captures, produce validated FFT/waterfall measurements and establish reproducible evidence for ML experiments. Implemented and hardware-accepted with an authentic NOAA I/Q recording; this follows NOAA so we get a real field experience sooner.
4. **Tasks 008–010 — Orbital / SatDump:** authentic artifact import, supervised offline processing, then live satellite expeditions as equipment and passes allow.
5. **Tasks 011–012 — ML foundations and first validated ML-assisted discovery:** a first measured win; the [research plan](docs/ML_AI_RESEARCH_PLAN.md) retains **all seven** long-term ML/AI directions.

**Development sequencing:** Complete Task 005 review before implementing Task 006. Documentation reconciliation preserves the NOAA-first order and does not broaden Task 005 into NOAA or Task 007.

## References

- [`rtl_433` documentation](https://github.com/merbanan/rtl_433/blob/master/docs/STARTING.md)
- [SDR++ official project](https://github.com/AlexandreRouma/SDRPlusPlus)
- [SatDump official documentation](https://docs.satdump.org/index.html)
- [SigMF recording metadata specification](https://sigmf.org/)
- [Tauri v2 documentation](https://v2.tauri.app/)

**Naming note:** RF Pokédex is a working product name and playful inspiration, not an affiliation with Pokémon or Nintendo. Avoid copying protected artwork, branding or device designs.
