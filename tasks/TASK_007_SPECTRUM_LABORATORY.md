# Task 007 — Spectrum Laboratory: Offline I/Q Investigation Foundation

**Status:** Implemented and hardware-accepted; Task 007B native live capture remains separately scoped.
**Source of truth:** `docs/PRODUCT_ROADMAP.md`, `docs/USER_GUIDE.md`, `docs/ML_AI_RESEARCH_PLAN.md`, `docs/RF_GLOSSARY.md`, `docs/TECHNOLOGY_AND_INTEGRATIONS.md`, and `AGENTS.md`.  
**Mission:** Give RF Pokédex its first genuine *scientific investigation* workflow: open a known-format I/Q recording, view a mathematically validated spectrum and waterfall computed from its actual samples, inspect selected measurements, and save a durable, traceable capture reference. Do not acquire live radio in this task.

## 1. The first session: user acceptance story

1. Open **Laboratory** in the desktop navigation and see a clear empty state: *Import an I/Q recording* and *Open a labeled demonstration recording*. Real and generated data are always distinguishable.
2. Choose an existing local SigMF recording (`.sigmf-meta` and its associated `.sigmf-data`) in an **explicitly supported** format. Show metadata and whether capture frequency, sample rate, timestamp, and equipment are known or unknown. If importing standalone raw binary, require the user to supply an explicit format and sample rate; do not guess from file extension. A center frequency may be unknown, in which case plots use **baseband offsets**, not invented RF frequencies.
3. Compute and display an **actual FFT spectrum** and **waterfall** from the file, with frequency axes, time scale, window/FFT settings, units, and transparent numeric limits. Provide a time-range/window scrubber or other convenient way to inspect different regions. A small time-domain I/Q or magnitude preview is useful if straightforward, but not a replacement for the required FFT and waterfall.
4. Interactively select a spectrum peak/region and inspect **measured** frequency (or relative offset), bin width, relative level and selected time region. Provide simple reproducible measurements without pretending to have calibrated RF power, SNR, device identity, occupied bandwidth or modulation classification when they have not actually been established.
5. Save an optional capture bookmark/title and short field note (not a decoded Collection specimen). Reopen RF Pokédex and reopen the exact same evidence. A changed/missing external file is flagged rather than being silently replaced.
6. Repeat analysis with a different FFT size or window choice. Measurements remain derived from the same data; changed settings and processing version are visible.
7. Inspect a clearly marked **synthetic deterministic two-tone/burst fixture** for learning. It must never be shown as a field recording or imported into real RF discoveries by default.

**Completion criterion:** An authentic, known-format recording can be imported and displayed with correct measured spectrum/waterfall and persistent provenance. Deterministic synthetic test fixtures verify mathematical correctness; generated plots are not passed off as actual RF observations.

## 2. Supported formats: small, explicit first release

- **Required:** Single-channel, contiguous SigMF recordings with `core:datatype = "cu8"` (interleaved unsigned-byte complex I,Q) and explicit positive `core:sample_rate` (Hz). Support a single capture segment with `core:sample_start = 0` for this first increment; require suitable capture metadata for RF-axis labeling.
- **Useful extension if bounded and independently tested:** `core:datatype = "cf32_le"` (interleaved 32-bit little-endian complex float I,Q). Do **not** declare all SigMF sample formats supported; reject unsupported datatypes, multiple channels, discontinuities, or nonconforming layouts with specific errors.
- The SigMF metadata and binary **must agree** about datatype, sample count, channel count, format, start offset and file size. Reject odd byte counts for `cu8`, truncated frames, missing partner files, inconsistent capture segments, invalid sample rates, unsupported layouts, and unsafe paths.
- A **raw `rtl_sdr` unsigned 8-bit I/Q file** may be imported via an explicit import form with a user-provided true sample rate and, if known, center frequency; create/retain a sidecar or equivalent metadata record. Do not claim that `rtl_fm` PCM audio, `rtl_433` JSON, SatDump images, MP3/WAV voice or generic SDR++ exports are automatically valid complex I/Q. Verify formats before claiming compatibility.
- Source references: [SigMF specification](https://sigmf.org/) and [`rtl_sdr` manual](https://man.archlinux.org/man/rtl_sdr.1.en). SigMF specifies interleaved complex I/Q and explicit datatypes. Treat compatibility as an implemented/tested subset, not a blanket endorsement.

## 3. DSP computation requirements

Implement bounded offline analysis in the **Rust backend**, using a small proven FFT library if justified (e.g. `rustfft`, after inspecting its current API and maintenance). Keep heavy DSP out of React's render thread. Use typed Tauri requests/responses and validate arguments in Rust.

- Correct conversion of `cu8` complex I/Q into centered, normalized components with documented numerical convention. Correct little-endian float decode only if `cf32_le` supported. Track invalid values and clipping/saturation separately; do not infer analog RF quality from a single metric.
- Choose an explicit window (Hann preferred) with documented normalization; offer a simple rectangular/window comparison only if it remains bounded. Implement FFT sizes such as 1024/2048/4096, with validated range, and correct FFT-bin ordering/shift.
- Plot X axis as **center frequency + bin offset** only when `core:frequency` is known; otherwise label **baseband frequency offset (Hz)**. Bin spacing is `sample_rate / FFT_size`. The computed time axis must be based on the *actual* input sample rate and selected hop length. Frequency and time labels must match processing, not assumed dwell or hardware timestamps.
- Y axis: use **relative spectral magnitude/power in dB** with a defined reference and normalization. Only label as dBFS if legitimately referenced to full-scale, and **never dBm** without a calibrated power chain. A waterfall is derived from successive actual STFT frames; don't insert visually plausible fake data.
- Basic readouts: selected peak frequency/offset, bin resolution, relative level, duration and total samples; avoid claiming decoder identification, calibrated SNR, absolute power, full bandwidth occupancy or device location. Allow notes/bookmarks as user interpretation separate from measured properties.
- FFT and waterfall parameters (window, FFT size, hop/overlap, normalization, algorithm/version) must accompany derived results. Deterministic reruns should produce equivalent measurements within a documented tolerance.
- **Performance and safety:** Bound import size (suggest an explicit initial limit <= 128 MiB, adjustable only with justified tests), bytes read per operation, FFT size, waterfall row/column count, memory, and UI payload size. Stream/window the file rather than loading entire large recordings into React. Handle cancellation, app close, missing/corrupt files, partial imports, and temporary copy cleanup safely. Avoid arbitrary path traversal and unsafe symlink handling.

## 4. Local evidence and persistence

- Use files for sample bytes and SQLite for searchable references, notes, hashes, and analysis metadata. Prefer an app-managed local copy (with an explicit storage limit) so a previously imported capture can reopen after the original is moved. At minimum preserve a stable reference and detect missing/modified data; be honest about which mode was chosen.
- Compute a strong file hash (e.g. SHA-256) over original bytes at import and associate it with exact sample-format metadata. Store source type: **imported real / user-declared**, **generated synthetic fixture**, or **unknown** as appropriate. 'Imported real' is not a claim that RF content or identity was independently authenticated.
- Use a **non-destructive SQLite migration** only if needed. Preserve schema v5 Weather Radio expeditions, all Task 005 sensor expeditions, raw decoder observations, diagnostics, discovery evidence links and Collection. Ensure migration and app restart tests from existing databases.
- A recording is **not** automatically a curated Collection discovery or a new live-radio Journal expedition. Add an explicit Laboratory capture catalog/bookmark flow (or carefully justified file-backed artifact reference); avoid overloading `rtl_433` discoveries.
- Persist the origin file name/path if user-allowed, digest, known/unknown metadata, import time, user annotations, processing parameters and any generated display cache validity. Keep original bytes immutable. No cloud uploads, telemetry, geolocation inference, automatic raw recordings or DGX dependency.

## 5. User experience and teaching

- Add **Laboratory** as a separate primary workspace, using the existing responsive layout rather than redesigning Explore, Journal or Collection.
- Organize the Lab around: **capture information**, **spectrum**, **waterfall**, **measurement panel**, and **notes/bookmark**. At a normal desktop viewport, the plots should be legible and use the available width without overlapping controls; narrow windows should stack.
- Include short contextual explanations for **I/Q**, **FFT**, **window**, **bin resolution**, **waterfall**, **relative dB**, and **sample rate**, with an accessible reference to `docs/RF_GLOSSARY.md`. This should teach what the user is looking at, not hide scientific detail behind a beginner UI.
- Display source provenance and limitations prominently. Invalid imports explain *what* failed (e.g. unsupported datatype vs missing rate). Support keyboard accessible import, zoom/time selection and notes. No blank chart masquerading as successful analysis.
- Use a deterministic synthetic example with an unmistakable **SYNTHETIC DEMO** label so the Laboratory is useful immediately without SDR hardware. Do not add decorative fake waterfalls to the real-analysis view.

## 6. Acceptance tests and review gate

**Rust / DSP:**
- Generate exact known tones at positive and negative frequency offsets and verify peak-bin mapping, FFT shift, windowing, normalization and units at multiple sample rates/FFT sizes.
- Validate zero signal, constant/DC offset, two resolved tones, tone with noise, and a short time-localized burst (waterfall timing). Avoid false calibrated dBm/SNR assertions.
- SigMF `cu8` parser and optional `cf32_le` parser must reject malformed/truncated/inconsistent/unsupported metadata, byte ordering mistakes, bad rates, path escapes, unsupported segment/channel layouts and oversized files.
- Verify deterministic analysis settings and bounded output; check import cancel, app-managed copy/hash, file integrity, restart, and non-destructive migrations from v5 with old evidence links intact.

**Frontend:**
- Laboratory navigation, empty state, import/format validation, synthetic provenance, plots/axes labels, time-window/FFT controls, metadata unknown-state, cancellation, notes/bookmarks, loading/error handling, responsiveness.

**Actual data:**
- At least one *known-format real I/Q file* is opened and inspected in the desktop Lab, distinct from the synthetic fixtures; verify what generated it and which metadata are directly known. **Passed:** an authentic 1-second Nooelec SMArt XTR v5 `cu8` capture at 1,024,000 samples/second and declared 162.350 MHz center was imported and analyzed; the measured +100,000 Hz peak was consistent with the declared tuned center.
- No live acquisition is required for Task 007. If desired after implementation, the user can separately make a short bounded `rtl_sdr` capture with the XTR while other apps are closed; record the exact verified CLI parameters and matching metadata, without adding acquisition to RF Pokédex.

**Standard checks:**
- `npm run typecheck`
- `npm test -- --run`
- `npm run build`
- `cargo fmt --manifest-path src-tauri/Cargo.toml --check`
- `cargo check --manifest-path src-tauri/Cargo.toml`
- `cargo test --manifest-path src-tauri/Cargo.toml`
- `npm run tauri build`
- `git diff --check`

Report tests/builds **actually run**, exact supported formats, any dependencies, measured DSP convention, storage/migration changes, desktop screenshots/viewport tested, source evidence and known limitations. Stop for independent review and human hardware/file validation. **Do not commit or push.**

## 7. Deliberate exclusions

No live I/Q acquisition; no general sweeping scanner; no SDR++ GUI embedding, remote control or format claims not tested; no NOAA PCM-to-I/Q reinterpretation; no SatDump processing; no ML model, classifier, transmitter identification, anomaly detector or local LLM; no decoder-plugin framework; no general RF DSP workstation replacement; no automatic Collection entries; no expanding the 433/315 decoder task. This task is the **offline measurement foundation** for Tasks 008–012 and the seven documented ML/AI research directions.
