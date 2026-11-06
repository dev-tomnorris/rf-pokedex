# RF Pokédex — Task 013: Guided Capture and Capture Quality

**Status:** Implemented and human-accepted on Omarchy. The saturation finding remains unresolved measurement-quality evidence.

## Intended experience

Explore should let a learner select a currently enumerated receiver, choose a familiar starting frequency, review the exact bounded plan, and deliberately start one authentic recording. The first examples are FM broadcast at 97.7 MHz and NOAA Weather Radio at 162.450 MHz. They are example tuning points only; the application does not claim local activity or reception.

The existing supervised `rtl_sdr` I/Q path remains the only acquisition engine. The supported plan is unchanged: `cu8`, 1,024,000 samples/second, and 1, 5, or 10 seconds. Receiver identity revalidation, exclusive ownership, cancellation, recovery, byte-count validation, SHA-256 persistence, Journal linkage, and Laboratory handoff remain backend-owned.

## Quality report

For a completed `cu8` recording, RF Pokédex reports facts computed from every received byte:

- I and Q endpoint-byte counts, where an endpoint is exactly 0 or 255.
- Saturated complex-sample count, where either byte in the pair is an endpoint.
- I/Q extrema, centered mean/DC offset magnitude, mean magnitude, RMS magnitude, and maximum magnitude.

The existing definition is preserved. A complex sample is saturated when either unsigned I or Q byte equals 0 or 255. This is a byte-level clipping symptom, not calibrated RF power. It does not establish that gain, the tuner, USB transport, antenna, transmitter activity, modulation, or protocol caused the observation.

The current native command omits `-g`; the installed `rtl_sdr` help reports `-g gain (default 0 for auto)`. Manual gain is intentionally deferred because validated E4000 gain behavior and persisted effective-setting semantics are not yet established.

## Feature and handoff

The successful result stays in the existing immutable Laboratory catalog and can be opened directly for spectrum, waterfall, and Task 011A numerical features. Feature extraction remains deterministic and separately persisted; failure of that later analysis must not remove or relabel a successfully captured recording.

## Verification boundary

Offline tests cover exact endpoint definitions, truncated quality input, event validation, existing capture lifecycle/ownership/persistence behavior, and the existing Task 011A quality gate. Hardware acceptance must use the documented Omarchy procedure and a real Nooelec SMArt XTR v5. Synthetic fixtures are not hardware evidence.

## Human acceptance record

On Omarchy, native Cargo compilation and the serial Rust test suite passed after correcting the cu8 quality fixture. Receiver discovery selected the Nooelec SMArt XTR v5 with serial `00000001`. A guided FM capture at `97,700,000 Hz` completed naturally using `1,024,000 samples/s`, `cu8`, and 5 seconds; all expected `10,240,000` bytes were captured and integrity-verified. The quality report displayed saturation, DC offset, amplitude statistics, and provenance. Direct Laboratory navigation, authentic spectrum/waterfall display, and Task 011A feature extraction succeeded. No transmitter identity or calibrated RF measurement was claimed.

The accepted recording contained approximately `4,688,545` saturated complex samples out of `5,120,000` (`91.57%`). This remains an unresolved measurement-quality problem, not a rejection of the guided workflow. Capture diagnostics also contained a cancellation/exit message and register-write error `-9`; these observations are preserved without asserting a cause. The result does not establish whether gain, tuner behavior, USB transport, antenna conditions, or another factor produced the saturation.

## Exclusions

No manual gain control, automatic RF activity claim, modulation/protocol/transmitter identification, calibrated power/SNR, second acquisition engine, clustering, ML, SatDump, or Collection redesign.
