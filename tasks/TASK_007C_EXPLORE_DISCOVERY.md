# Task 007C — Explore Discovery

**Status:** Implemented and hardware-accepted; bounded scope and limitations remain in force.

## Product contract

Explore Discovery answers: “What activity is present in this small range that I can investigate next?” It is not a decoder, a station identifier, a calibrated spectrum analyzer, or a continuous monitor.

The first release offers:

- Guided Broadcast FM survey: 96–99 MHz, with backend-owned defaults.
- Guided Weather Radio survey: supported 162 MHz NOAA channel neighborhood, with the exact bounded range shown before start.
- Manual survey: user-defined start/end frequency within the receiver safety range and the backend’s small-range limits.

The user selects an identity-validated receiver, reviews the actual tuning windows and dwell, starts a sequential survey, observes measured activity and gaps, selects a candidate, and uses **Capture I/Q** to prefill the existing Task 007B capture flow. A completed capture can be opened in Laboratory. Survey evidence never creates a Collection entry automatically.

## Bounded engineering contract

The Rust survey manager reuses `ReceiverOwnership`, `librtlsdr` identity revalidation, the supervised `rtl_sdr` process boundary, native `cu8` samples, Journal storage and Laboratory DSP conventions. It does not invoke a shell or add an unmanaged SDR process.

Initial backend limits are deliberately small and explicit: at most 16 tuning windows, 16 seconds of aggregate dwell, 16,384,000 complex samples, 32 MiB aggregate sample memory, and 32 MiB staged survey evidence. A survey is sequential. Each window records configured center, actual start/end timestamps, sample count, byte count, sample rate, coverage interval and any gap before the next window. Untuned frequencies are not observed.

The survey detector uses one bounded Hann-windowed 1024-point FFT frame per acquired window with a documented versioned algorithm. It estimates a local background using the median of FFT-bin relative power, suppresses the center/DC region, suppresses receiver filter edges, and reports bins above a relative prominence threshold as candidate regions. Overlapping receiver windows are merged only when their measured frequency intervals overlap. Levels are relative and uncalibrated; no dBm, SNR, station, device, modulation or protocol claim is permitted.

Known limitations are part of the result: center/DC artifacts, edge attenuation, gain/AGC changes, bin resolution, short dwell/missed intermittent activity, noise/local interference false positives, and gaps/cancellation/process failure.

Raw samples are not retained for every window by default. The durable survey stores typed measurements and optional bounded raw-evidence references only when explicitly requested. A selected candidate’s next step is a deliberate native I/Q capture.

## Persistence and provenance

Add versioned survey expedition and window/candidate records to SQLite. Records include receiver snapshot, requested/effective range, profile, actual windows, dwell, sample rate, detector parameters/version, algorithm limitations, outcome, diagnostics, candidate measurements and capture handoff references. Reopening the Journal reconstructs the same survey evidence; incomplete surveys recover as interrupted/partial, never successful.

Survey source is `rf_survey_live`; it remains distinct from `rtl_433_live`, `iq_capture_live`, imported recordings and synthetic fixtures. Synthetic DSP fixtures may test the detector but cannot satisfy hardware acceptance or enter Collection.

## UX acceptance

The UI must make these states perceptible without color alone: ready, measuring, measured activity, empty/no activity, partial coverage, failed, canceled and ownership conflict. It shows receiver, requested range, actual windows, dwell, progress, sample counts, candidate frequency/interval/relative level, gaps, detector explanation and limitations. It offers guided and manual controls with the same evidence contract.

Candidate detail states what was measured and what cannot be inferred, proposes a next investigation, and provides **Capture I/Q** and **Open in Laboratory** where applicable. Collection continues to accept only curated real `rtl_433` observations in this milestone. Task 007D will add user-curated unidentified specimens backed by authentic I/Q and survey evidence.

## Tests and acceptance

Deterministic tests cover known tones, broadband regions, noise-only, DC artifacts, overlap merging, frequency mapping, resource limits, receiver/ownership conflicts, cancellation/process failure, gaps, persistence/reopen and frontend guided/manual/progress/candidate/capture-handoff behavior. Tests must never fake a successful live candidate.

Hardware acceptance used the silver Nooelec SMArt XTR v5: survey a small band without entering a known station frequency, identify a genuinely measured candidate, select it, complete native I/Q capture, open it in Laboratory, and restart to confirm settings/evidence survive. The acceptance confirmed the native survey and handoff path; it does not establish calibrated power, transmitter identity, modulation, protocol, continuous coverage, or reliable detection of intermittent transmissions. If local RF is quiet in a future run, record the truthful empty result; do not manufacture a candidate.

Out of scope: SatDump, ML, automatic signal identity, continuous surveillance, simultaneous owners, full SDR++ UX, Research Notebook, and automatic Collection expansion.
