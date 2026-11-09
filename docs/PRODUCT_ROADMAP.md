# RF Pokédex — Product and Capability Roadmap

**Vision edition:** 2026-11-05 · **Status:** Approved north-star product direction / implementation plan, not a claim that all features exist.
**Initial target:** Local-first compiled Linux desktop (Omarchy/Arch/Hyprland).
**Stack:** Tauri 2 + Rust + React + TypeScript; SQLite Journal/Collection already implemented.
**Delivery:** Bounded tasks through OpenCode, independently reviewed and human-gated commits.

**Sequencing decision (2026-11-02):** Task 006 delivered a real NOAA Weather Radio listening experience, Task 007 established the offline Spectrum Laboratory, Task 007B added native I/Q capture with hardware acceptance on the silver Nooelec SMArt XTR v5, and Task 007C added hardware-accepted bounded discovery. Task 011A now adds the first deterministic numerical feature/comparison pilot; later ML work remains explicitly separate.

> **North star:** RF Pokédex is an **evidence-first RF discovery and experimentation platform** that combines approachable guided exploration, genuine manual controls, reproducible signal investigation, a curated scientific journal/collection and progressively validated ML/AI capabilities. It is **not** just a prettier SDR++ or SatDump viewer.

## 1. The user experience we're aiming for

**Choose a discovery goal → scan, tune, listen or receive → detect/decode → preserve evidence → investigate with DSP/ML → catalog and learn → plan the next expedition.**

The experience has **three complementary entry points**, not separate data silos:

- **Guided Discovery:** choose *Wireless Sensors*, *NOAA Weather Radio*, *FM Broadcast*, *Satellites*, *Unknown Signals*, or other future goals. The UI proposes frequencies, hardware, antenna suitability, demodulator/pipeline, scan strategy and duration. Explain the configuration; allow supported overrides.
- **Manual Exploration:** advanced users tune explicitly and see supported receiver controls—mode, frequency, sample rate, gain, bandwidth, dwell, logs, actual coverage, raw evidence. Manual control is a first-class user path, not a hidden developer debug mode.
- **Spectrum Laboratory:** start with an existing recorded I/Q capture (later also bounded live acquisition). Inspect measured FFT/waterfall/time-domain data, derive signal characteristics, replay experiments, compare baselines and eventually run ML. It is for *investigation*, not a full SDR++ clone.

Additional destinations: **Journal** saves actual sessions, including unsuccessful ones; **Collection** holds evidence-backed curated specimens with a separate synthetic demonstration gallery; **Orbital** organizes SatDump-powered satellite expeditions; **Field Guide** offers learnable and optionally LLM-assisted explanations grounded in evidence.

**Design:** premium scientific dark UI with playful collectible identity. A Pokédex-like collection should be meaningful: each specimen has evidence and honest uncertainty, not a colorful fake identification.

For detailed journeys and currently available functionality, read [USER_GUIDE.md](USER_GUIDE.md).

## 2. Where external SDR tools fit

| Component | Commitment | Core responsibility | Integration strategy |
|---|---|---|---|
| **RTL-SDR hardware** | Core input | Supply measured I/Q windows | Exclusive ownership; receiver identity validation |
| **`rtl_433`** | **Implemented** | Supported wireless-device decoding into JSON | Rust-supervised CLI with typed evidence/lifecycle and Task 005 Wireless Sensor profiles |
| **SDR++** | **Optional companion** | Sophisticated manual live tuning, demodulation, spectrum/waterfall and recording | Independent receiver first; investigate known compatible recording import or documented RigCTL *only if useful*, not a required service or embedded GUI |
| **SatDump** | **Planned core Orbital engine** | Satellite demodulation and imagery/products | Import existing artifacts → CLI offline processing → supervised live CLI → pass planning |
| **Native DSP / Laboratory** | **Planned core** | Offline I/Q analysis, FFT, waterfall, features and experiments; later select live measurement capabilities | Small tested offline implementation before choosing acquisition/streaming backend |
| **Python/SciPy/sklearn/PyTorch** | Conditional | Scientific analyses/model training that justify dependencies | Local jobs/restricted worker only when a concrete experiment needs them |
| **Ollama / DGX Spark** | **Task 007D-C3 implemented and human-accepted** | Grounded explanations plus one human-approved native I/Q follow-up | Rust-owned provider calls, model-directed bounded reads, single-use approval token, no uncontrolled model/hardware actions |

**SDR++ vs SatDump:** SDR++ is the general-purpose *live radio workbench*; SatDump is a specialist *satellite decoding/processing engine*. RF Pokédex coordinates provenance, research workflows, evidence, curation and learning across those tools. Details and concrete boundaries are in [TECHNOLOGY_AND_INTEGRATIONS.md](TECHNOLOGY_AND_INTEGRATIONS.md).

## 3. Discovery modes and scanning behavior

Modes determine **which engine and interpretation** is suitable; frequency alone does not determine a decoder. The UI must communicate what was actually monitored.

| Guided mode | Tuning/coverage behavior | Engine | Availability |
|---|---|---|---|
| **Wireless Sensors** | Explicit 433.92 MHz, 315 MHz; optional sequential frequency hopping with dwell and gaps | `rtl_433` | Task 005 profiles implemented; no blanket spectrum survey |
| **NOAA Weather Radio** | Select/listen to one known channel with NFM demodulation; bounded measured survey of a supported neighborhood | `rtl_fm` plus PipeWire; native `rtl_sdr` survey | **Task 006 implemented and hardware-accepted** at 162.450 MHz; Task 007C adds bounded discovery, not seven-channel continuous monitoring |
| **FM Broadcast** | Survey candidate stations across a bounded range, then tune and eventually demodulate WFM audio | Native `rtl_sdr` survey; future broadcast-FM receiver/audio | Task 007C guided survey implemented; broadcast audio remains planned |
| **Weather Satellites** | Choose satellite, frequency, predicted pass and pipeline; focused reception rather than blind sweep | SatDump | Tasks 008–010; live milestone depends on antenna/suitable pass |
| **Unknown Signals** | Sweep specified windows and save actual measured spectral activity, perhaps selected I/Q | Native acquisition + DSP | Task 007C implements a small bounded survey; broader live acquisition remains future work; **not** possible from `rtl_433` JSON alone |
| **Manual Explore** | User-controlled center frequency plus compatible processing mode/settings | Mode-specific supported engine | Introduce concept/advanced controls in Task 005; broaden with later engines |
| **Radiosondes / HF / others** | Decoder- and hardware-specific | Verified future adapters/upconverter | Later, based on useful evidence and prerequisites |

**Scanning is not continuous blanket observation.** A single receiver samples a limited instantaneous bandwidth and may retune between windows/channels. Hopping misses transmissions outside its dwell. Store exact tuned frequencies, intervals and gaps. A ‘scan’ that only starts a fixed decoder is not a generalized spectrum survey.

## 4. Verified implementation baseline (do not blur status)

**P0 — Completed and committed:** Tauri 2 desktop shell, Explore/Collection/Journal, synthetic fixture parser and explicitly synthetic samples, polished dark UI and tests.

**P1A — Completed and committed:** read-only `librtlsdr` enumeration, typed Tauri selection, unique-current-scan serial safeguards and device ambiguity warnings. Actual Nooelec SMArt XTR v5 (serial `00000001`) enumerated; do not assume global serial uniqueness.

**P1B — Completed and committed:** Rust-supervised 433.92 MHz `rtl_433` 25.12, 60-second bounded live sessions, JSON stream, lifecycle controls and cleanup. Receiver ran and decoder process exited cleanly in hardware tests. `rtl_test` obtained samples with zero reported loss; occasional `-9` USB shutdown diagnostic was observed. **No physical sensor JSON decode has yet been verified.**

**P1C — Completed and committed:** Rust-owned SQLite Journal; completed/stopped/failed sessions, diagnostics and real observation evidence survive restarts; explicit user-curated Collection entries linked to persisted *real* observations; separate read-only Synthetic Sample Gallery. Database schema v2, evidence link validation and source separation tested. A real curated specimen requires actual decoder output; the real Collection may be empty.

This baseline derives from the completed Task 001–004B reports and UI validation. A passing build or test is not proof of all future reception modes.

**Task 005 implementation status:** The three validated Wireless Sensor profiles, bounded duration/dwell/sample-rate settings, backend-owned effective plans, and Journal metadata are implemented and remain a separate review boundary.

**Task 007B status:** **Complete and hardware-accepted.** Native `rtl_sdr` `cu8` capture, receiver identity revalidation, exclusive ownership, bounded process supervision, durable Journal linkage, and Laboratory handoff were accepted with the silver Nooelec SMArt XTR v5. This does not imply continuous monitoring or signal identity.

## 5. Next bounded task roadmap (005–012) — NOAA listening first

Milestones are ordered by **first useful field experience and then scientific capability**, not deadlines. Separate real-hardware validation from deterministic offline tests. NOAA Weather Radio was completed ahead of offline I/Q analysis; the first controlled 162.450 MHz audio session was heard and persisted under RF Pokédex supervision. The sequence may also adapt to an available satellite pass or antenna without compromising evidence requirements.

**Task 005 remains in progress and unchanged.** Do not insert new NOAA work or task-number edits into the running Task 005 scope. Approve/commit 005 separately before implementing 006.

| Task | User-visible deliverable | Engine/data requirement | Acceptance gate / intentional exclusions |
|---|---|---|---|
| **005 — Exploration Profiles** | Guided Wireless Sensors choice; verified 433.92/315 MHz presets; supported advanced controls; honest sequential hopping/dwell and effective settings in Journal | Existing `rtl_433` Rust manager and SQLite | Reproducible tests for validation/profile-to-CLI mapping, hop coverage, safe changes; hardware test optional depending on antenna. **No generic sweep, NOAA audio, SatDump or ML** |
| **006 — NOAA Weather Radio (first audible field expedition)** | Select Weather Radio, tune **162.450 MHz** on the validated XTR receiver, hear genuine NOAA NFM audio within a controlled RF Pokédex expedition, stop cleanly and inspect saved Journal metadata | Verified local NFM demodulation + audio path; receiver ownership/supervision and SQLite contracts from 005 | **Hardware gate passed:** audible live radio under RF Pokédex control, explicit settings, clean Stop and persisted outcome. No simulated success, generic channel sweep, EAS/SAME decoder or `rtl_433` misuse |
| **007 — Spectrum Laboratory (offline foundation)** | Import compatible I/Q recordings, display **measured** FFT and waterfall, compare features, bookmark captures | Files with known I/Q format and metadata; deterministic DSP | Known-tone FFT-bin tests, correct units/normalization, replay and resource bounds; first reusable capture evidence for future ML. **Not a live SDR++ replacement** |
| **007B — Native I/Q Capture** | Capture a bounded native I/Q recording from the selected receiver and open it in Laboratory | Verified `rtl_sdr` `cu8`, exclusive ownership, Journal and immutable Laboratory artifact | **Hardware gate passed** on the silver Nooelec SMArt XTR v5; no automatic identity or Collection entry |
| **007C — Explore Discovery** | Explore a small guided or manual band, see measured activity and coverage gaps, select a candidate, capture its I/Q and continue in Laboratory | Sequential bounded `rtl_sdr` windows, documented FFT/energy detector, typed survey expedition persistence | **Implemented and hardware-accepted** on the silver Nooelec SMArt XTR v5. Human learning remains primary: a user finds genuinely measured activity, understands what was and was not observed, completes capture, and reopens the evidence. Manual range control remains first-class; no decoder, calibration or identity claims |
| **007D-A — Investigation foundation and initial Field Guide** | **Complete:** turn survey/capture/decoder evidence into user-curated investigations, timestamped research entries and unidentified/tentative specimens with deterministic grounded explanations | SQLite v13 evidence-linked notebook, authentic I/Q references, survey provenance, source navigation and versioned `field-guide-2` offline explanation rules | **Accepted on Omarchy:** human-curated specimens require authentic supporting evidence; measured facts, software suggestions, uncertainty and human conclusions remain separate; no automatic peak-to-Collection promotion |
| **007D-B1 — Evidence-driven research summaries** | **Complete:** present a concise Investigation at a glance summary above detailed measured findings, interpretations, unknowns, citations and suggestions | Read-only `research-summary-1` projection over SQLite v13 evidence; typed values/units/fields and stable source navigation | **Accepted on Omarchy:** genuine 97.7 MHz investigation evidence remains scientifically qualified; human notes remain attributed; no schema migration or identity inference |
| **007D-B2.1 — Durable guided experiment planning** | **Complete:** review or manually define an investigation-scoped plan, persist lifecycle history and record user-authored outcomes | SQLite v14 experiment records and allowlisted evidence references over existing investigation contracts | **Human-accepted on Omarchy:** no automatic acquisition, no fabricated measurements, no identity inference; completion without evidence remains a user report |
| **007D-B2.2 — Guided execution and evidence handoffs** | **Complete:** review saved experiments, open existing Explore/Journal/Laboratory workflows with return context, and explicitly attach authentic persisted outputs | Reviewed settings over existing Explore, native I/Q capture, Journal, Laboratory and SQLite v14 roles | **Human-accepted on Omarchy:** exact 97.7 MHz Laboratory navigation and authentic native I/Q output; receiver start remains explicit, failures/cancellation stay non-successful, and attachment does not complete the experiment |
| **007D-B2.3 — Evidence comparisons** | **Implemented pending human acceptance:** bounded before/after comparisons, explicit compatibility findings, grounded next-investigation recommendations and persisted human learning | SQLite v17 comparisons/learning over authentic stored evidence references; property-specific deterministic comparison | Review gate remains separate; no shared-transmitter identity inference, calibrated power/SNR, or automatic conclusion |
| **007D-B3 — Collection learning progression** | Richer specimen detail, research history and separate source-identity/family presentation | Additive Collection projections and human-authored provenance | Future milestone; no automatic classification or confidence |
| **007D-C1 — Global AI Research Assistant** | **Implemented:** persistent application-wide conversations through configurable Ollama or OpenAI providers | SQLite v15 assistant records, Rust-side streaming/cancellation, bounded history, OS credential store | C1 sends only chat/history; no research context, citations, tools or authority over measurements |
| **007D-C2 — Evidence context and research tools** | **Implemented pending human acceptance:** bounded grounded answers over investigations, evidence citations and read-only tools | Rust-owned structured context service, validated source IDs and audited read-only registry | Omarchy/Ollama review gate; no autonomous workflows, receiver control, record writes or identity inference |
| **007D-C3 — Agentic Research Operations** | **Implemented and human-accepted:** model-directed bounded reads, evidence-backed capture proposal, exact-plan human approval and supervised native I/Q outcome | Ollama tool-call loop over C2 registry; Rust proposal validation and single-use approval over existing Task 007B capture | Accepted at 97,755,000 Hz, 1,024,000 samples/s, 10 seconds, serial `00000001`; no hardware action before approval, no retries, autonomous loops, scientific conclusions or identity inference |
| **008 — SatDump Artifact Import** | **Implemented and human-accepted:** browse imported SatDump metadata, products and incomplete pass histories | Bounded directory importer; JSON/CBOR metadata; durable provenance | Accepted with authentic Meteor M2-x output inventory; no process execution; empty/metadata-only attempts remain non-successful; no live image claim |
| **009 — Headless SatDump Offline Processing** | Choose a supported recording/pipeline from RF Pokédex and run SatDump CLI under supervision | Installed SatDump CLI, documented pipelines and inputs | Outputs/logs trace to exact version/command/input; failure/stop/recovery tests |
| **010 — Live Orbital Expeditions** | Choose pass/downlink/receiver and supervise live SatDump processing; compare passes | Suitable SDR, verified pass predictions and antenna | Receiver ownership and live product provenance; failed attempts reviewable. QFH helps actual 137 MHz capture; not a prerequisite for 008–009 |
| **011A — Numerical RF Features and Comparison** | Extract a small deterministic feature set from authentic I/Q and compare compatible analyses in Laboratory | Versioned derived feature records over immutable I/Q, bounded Rust DSP, quality/alignment gates | Implemented pending human acceptance; no trained model, calibrated power, modulation label or transmitter identity |
| **011 — ML Dataset & Experiments** | Label recordings, build source-disjoint datasets, and compare threshold/statistical baselines to ML experiments | Artifact catalog, I/Q and metadata, held-out validation harness | Later increment after 011A; explain splits, errors and actual utility; no model shipped based only on synthetic accuracy |
| **012 — First ML-Assisted Discovery** | Release one useful measured ML capability (choice backed by evidence) | Validated experiment and evaluation | Better than baseline on meaningful metric, uncertainty and provenance displayed; no automatic identity claims |
| **013 — Guided Capture Quality** | Choose a familiar target, review a bounded native plan, capture deliberately, understand byte-level quality, and continue into Laboratory features | Existing supervised `rtl_sdr` cu8 capture plus deterministic byte-quality report | **Human-accepted on Omarchy:** guided 97.7 MHz FM capture completed with verified 10,240,000 bytes, quality report, Laboratory handoff, spectrum/waterfall, and Task 011A features. Approximately 91.57% saturation and `-9` capture diagnostics remain unresolved; no gain inference, calibrated power/SNR, signal identity, second acquisition engine, ML, or Collection redesign |
| **014 — Validated Receiver Gain Control** | Choose automatic or a receiver-reported manual tuner gain in guided native I/Q capture, preserve the setting, and compare byte-level quality in Laboratory | `librtlsdr` tuner-gain capability discovery plus validated supervised `rtl_sdr -g` configuration | **Hardware accepted; UI acceptance pending:** real E4000 capture at 97.7 MHz completed with manual 14.0 dB, 10,240,000 verified bytes, 0.00% endpoint saturation, RMS 63.51, confirmed tuner diagnostic, and accepted Journal provenance. Final UI/regression pass is implemented but awaits user review. No automatic optimizer, calibrated power/SNR, or universal best-gain claim |

Task 007's offline foundation is implemented and hardware-accepted: the current release supports the bounded SigMF `cu8`/`cf32_le` subset and explicitly configured raw IQ, with Rust FFT/waterfall analysis and a persistent Laboratory catalog. An authentic 1-second Nooelec SMArt XTR v5 `cu8` capture at 1,024,000 samples/second was imported and analyzed; the measured +100,000 Hz peak was consistent with its declared 162.350 MHz tuned center. Task 007C extends this loop with bounded sequential survey windows without implying that untuned frequencies were continuously observed. A recent human-reviewed 97.7 MHz capture displayed extensive sample saturation; this remains a data-quality investigation item and does not establish transmitter identity or invalidate the handoff itself.

**Task 006 experience contract:** Its first win is **press Listen and hear a real broadcast**, not merely selecting 162.450 MHz or launching an idle demodulator. Start with a **single known channel**; automatic evaluation of all seven channels and supported alert decoding are follow-ups. Show receiver identity, tuned frequency, NFM mode, effective backend, elapsed time, stop state, audio status and diagnostic limits. Persist settings/outcome in Journal but do not invent a sensor-style JSON observation or claim the voice is decoded as structured data. If receiver is held by SDR++ or another process, report busy and let the user release it. Verify exact installed tools/CLI and packaging before selecting a technical approach; Task 006 should not assume SDR++ itself has a stable headless audio API. See [TASK_006_NOAA_WEATHER_RADIO.md](../tasks/TASK_006_NOAA_WEATHER_RADIO.md).

**Task 007 experience contract:** Import a *real or explicitly synthetic-labeled* known-format I/Q file, show mathematically validated spectrum/waterfall and reproducible measurements, and lay foundations for the seven ML/AI objectives. The lab does not need a live receiver on day one. **Task 007B** adds a bounded native `rtl_sdr` `cu8` recorder and Journal-to-Laboratory handoff without replacing later Research Notebook or SatDump milestones.

**Additional backlog beyond these tasks:** NOAA channel-selection/scan refinements, voluntary audio recording and potential SAME-alert decoding (each distinct), FM broadcast mode, radiosonde/weather-balloon tracking, Ham It Up HF offset profiles, richer manual tuning, live native spectrum, pass planning, backed-up collection, exploratory missions, Research Notebook, SatDump integration and an optional local AI Field Guide. The **seven ML/AI targets are all committed research directions**, not a promise to cram all of them into Task 012.

### Task 007C design gate before coding

- Guided small-range FM and weather-radio surveys and manual bounded ranges use one shared backend contract; manual controls are never a hidden debug path.
- Every survey stores actual tuning windows, dwell, sample count, measured interval, gaps, receiver identity, acquisition settings, detector/window/FFT version and limitations.
- Candidate levels are relative, uncalibrated spectral evidence. The UI must say that a candidate is measured activity, not a station, device, modulation or protocol.
- Survey limits are backend-enforced for windows, samples, duration, memory and disk. Cancellation, process failure and ownership conflicts are durable truthful outcomes.
- A selected candidate can prefill the existing native I/Q capture flow. Surveying does not automatically create a Collection discovery.
- Empty/no-activity and partial-coverage results are useful outcomes and must be visibly distinct from failure.
- Acceptance is a learning test: the operator can explain what was measured, what was missed, why the next capture is useful, and reopen the evidence after restart.

The full bounded implementation specification is [TASK_007C_EXPLORE_DISCOVERY.md](../tasks/TASK_007C_EXPLORE_DISCOVERY.md).

### Task 005 design gate before coding

- One **profile contract** owns the engine, supported settings and display text; frontend selection never silently overrides backend validated values.
- Guided defaults and Advanced settings resolve to the same validated execution plan, with a preview of what the engine will actually do.
- Explicitly differentiate **fixed listening**, **frequency hopping**, and **spectrum surveying**; only the first two are in Task 005.
- Persist requested and **effective** frequency list, per-frequency dwell, chosen receiver, engine/version, duration, and actual coverage *when measured*. No fabricated listening gaps or continuous-coverage claims.
- Existing 433.92 MHz behavior and data remain valid; no destructive migrations, automatic EEPROM changes or hidden process ownership.
- Review a small `rtl_433`-specific implementation; do not prematurely create a generic receiver framework for all engines.

The full bounded implementation specification is [TASK_005_EXPLORATION_PROFILES.md](../tasks/TASK_005_EXPLORATION_PROFILES.md).

## 6. Seven ML/AI research commitments

**All seven are included in the intended product:**

| # | Research problem | Plain-English goal | First conventional/DSP baseline | ML/AI option | Success criterion |
|---|---|---|---|---|---|
| 1 | Group unknown signals | Recognize similar mystery bursts | Burst length/bandwidth/timing similarity | Clustering: DBSCAN/HDBSCAN | Human-reviewed stable groups; no unsupported physical identity |
| 2 | Detect unusual RF activity | Find meaningful departures from normal spectrum use | Energy/noise floor and CFAR thresholds | Anomaly / novelty detection | Recall with controlled false alerts per hour |
| 3 | Suggest modulation/decoder family | Pick sensible next decoding tests | Spectral/envelope modulation heuristics | Supervised classification | Macro-F1 + calibration + reject unknowns |
| 4 | Learn recurring transmission patterns | Discover periodic transmitters and behavior changes | Inter-arrival distributions/autocorrelation | Time-series/change-point analysis | Correct period/change detection with coverage gaps |
| 5 | Predict satellite reception quality | Choose better passes and settings | Elevation/SNR/antenna heuristics | Regression | MAE/RMSE or ranking improvement vs heuristic |
| 6 | Diagnose interference/quality | Explain why samples/decodes are degraded | Clipping, noise, lost samples, drift metrics | Quality/anomaly models | Measurable symptom diagnosis and falsifiable next tests |
| 7 | AI RF Field Guide | Explain evidence and teach RF concepts | Rules, glossary and known troubleshooting docs | Grounded local LLM + RAG | Supported claims, citations, useful experiments and safe uncertainty |

**DSP** = digital signal processing: mathematical methods on samples (FFT, filtering, energy/time analysis). **I/Q** = paired raw samples preserving amplitude/phase. **ML** = learned statistical patterns; **LLM** = language explanation grounded in actual evidence. **Decode** and **physical device identity** are separate. Definitions and the full experiment/dataset plans are in [RF_GLOSSARY.md](RF_GLOSSARY.md) and [ML_AI_RESEARCH_PLAN.md](ML_AI_RESEARCH_PLAN.md).

### Research and data prerequisites

Before most ML experiments: record suitable I/Q (JSON output alone is not sufficient for modulation models), exact format/rate/timing/frequency/antenna if known, derived features and algorithm version, raw capture references, label provenance, train/test split free of source/session leakage, non-ML baseline and uncertainty. Record a model's limitations, not just one accuracy number. Store large captures as files linked from SQLite; consider SigMF for standard metadata.

The DGX Spark can help train or run larger models but must **not** be required to use Explore, Journal or Collection. Local Ollama explanations are planned after evidence-grounded guide functionality exists and should not substitute for demodulation.

## 7. Evidence and storage architecture

Three layers share durable IDs, provenance and versioned schemas:

1. **Session/observation facts:** SQLite with receiver identity/ambiguity, selected equipment and supported settings, exact tune/dwell intervals, engine/version, session outcome, diagnostics, raw JSON and observation links. Missing RF fields remain unknown—not zero.
2. **Measured signal/artifact files:** I/Q recordings, sampled spectra, audio, satellite images and products, with explicit sample format, center frequency, rate, checksums, capture time and file references. No invented spectrum/waterfall.
3. **Derived interpretations:** DSP feature matrices, user annotations, discovery links, ML hypotheses, model/version/evaluation and AI explanations with evidence references. Inference does not rewrite original measurements.

Provenance categories include synthetic fixture, live receiver/decoder, imported decoder JSON, recorded I/Q, SatDump product and manual note. Store location only when relevant, known and user-controlled. Respect disk quotas, bounded in-memory buffers and explicit artifact cleanup policies.

## 8. Hard architectural and product constraints

1. **Local-first, passive RX:** no accounts, cloud dependence or RF transmission in the baseline. Do not facilitate improper interception of protected traffic.
2. **One receiver owner:** no simultaneous uncoordinated `rtl_433`, SDR++ and SatDump hardware use. An uncertain cleanup state must block unsafe reuse.
3. **Source honesty:** no fake live activity; distinct detection, decode, classification, hypothesis and curated identity. No automatic unique emitter determination from `model` or protocol fields.
4. **Offline replay:** every decoder adapter/ML pipeline needs deterministic fixtures or imported input independent of live hardware.
5. **Proven tools first:** use `rtl_433` for its protocols and SatDump for its satellites; don't duplicate mature demodulation stacks without a clear product/learning reason.
6. **Progressive architecture:** Rust/Tauri process adapters, React UI, SQLite plus artifact files; use Python, streaming middleware or another framework only after a small spike demonstrates need.
7. **Scientific rigor:** capture real settings and units; evaluate DSP against numerical reference signals; evaluate ML against defensible baselines.
8. **Human-reviewed OpenCode work:** bounded scope, explicit forbidden changes, verified installed flags/interfaces, tests and report; no autonomous commit, push or PR.
9. **Advanced access:** guided presets should expose effective settings, raw logs and a path to manual control; no marketing-friendly simplification that hides essential engineering information.
10. **Legal/branding:** RF Pokédex remains a working name; do not copy Pokémon/Nintendo art or imply affiliation.

## 9. Release and verification gates

- **Unit:** adapters and schemas, migrations/foreign keys, data provenance, malformed JSON, DSP math with numerical tolerances, profile validation.
- **Process/integration:** real Tauri IPC events, start/stop/cancellation, child reaping, bounded stdout/stderr, simulated decoder/failure, ownership under concurrent attempts.
- **Device validation:** report observed receiver descriptors and real I/Q / actual sample acquisition separately from synthetic tests. A decoder process starting does not prove successful RF reception.
- **UX:** functional guided/manual navigation; accessible dialogs, keyboard handling; clearly labeled synthetic, real, hypothesis and empty states; high-quality presentation without faking evidence.
- **Persistence:** atomic migrations, finalization errors surfaced, restart recovery, zero-decode session history, no fixture pollution; asset reference integrity.
- **ML:** data lineage, source-disjoint split, baseline metrics, unknown-signal rejection, calibration when probabilities shown, false-positive analysis and reproducibility.
- **SatDump:** installed CLI help/version checked; valid pipeline and product formats for the actual build; artifact import from real files; no fabricated Meteor product.

Every milestone report separates **implemented**, **unit-tested**, **offline-integrated**, **hardware-validated**, **not implemented** and **uncertain**. Review and commit are separate human gates.

## 10. Hardware/testing realities and prioritization

- Current observed Nooelec **SMArt XTR v5 / E4000** receiver has been used for SDR++ FM and NOAA reception externally; RF Pokédex now also has a verified single-channel `rtl_fm` Weather Radio integration.
- Second **SMArt v5 / R820T** exists but has been unreliable; do not claim both are always present or distinguishable by serial without tests.
- Antennas at hand are not optimized for every band. The planned 137 MHz QFH is for future Meteor/NOAA-type satellite experiments; it is not necessary for SQLite, offline DSP, SatDump import/offline processing or UI development.
- Meteor M2-4 imagery reception has not yet succeeded. Earlier passes produced empty `.cadu` / minimal products; failed passes are useful evidence.
- The project should be useful **before** satellite imagery or a supported 433 MHz device decode is achieved. NOAA voice **is the first near-term usability milestone after Task 005**; offline I/Q analysis follows in Task 007.

## 11. Development workflow and change control

- OpenCode implements one bounded task (prefer local Qwen3-Coder-Next/Ollama when available, other approved models when local inference unavailable).
- The implementer verifies actual binary flags, installed versions and current official documentation before calling an RF or API fact established.
- Include negative and offline fixture tests, lifecycle evidence and error handling; never block all development on hardware availability.
- Deliver diff, changed files, test/build commands/results, assumptions and unresolved risks. Human independently reviews source and launches UI before commit/push.
- Update docs at each accepted milestone. Avoid changing a planned feature to “complete” on the basis of a mock/fixture alone.

## 12. References and open decisions

**Primary docs:** [rtl_433 STARTING](https://github.com/merbanan/rtl_433/blob/master/docs/STARTING.md), [rtl_433 OPERATION](https://github.com/merbanan/rtl_433/blob/master/docs/OPERATION.md), [SatDump CLI](https://docs.satdump.org/index.html), [SDR++](https://github.com/AlexandreRouma/SDRPlusPlus/blob/master/readme.md), [SigMF](https://sigmf.org/), [Tauri 2](https://v2.tauri.app/).

**Open decisions:** exact installed SatDump CLI pipeline IDs for Meteor; I/Q file support and SigMF conversion; native acquisition architecture and receiver-ownership interface; optional SDR++ RigCTL usefulness; practical antenna/capture quality; which first ML model beats a conventional baseline; packaging/licensing for external binaries; large-capture storage policies and UI detail for manual tuning.

**Document policy:** revise when new hardware results or implementation evidence arrive; do not silently discard the approved complete ML/AI research vision or the guided + manual + laboratory experience.
