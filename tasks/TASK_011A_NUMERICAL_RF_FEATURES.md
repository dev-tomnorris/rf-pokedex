# RF Pokédex — Task 011A: Numerical RF Signal Features and Comparison

**Status:** Implemented and human-accepted on Omarchy; restart persistence was not independently verified.

## Mission

Add the first deterministic, non-ML feature workflow over authentic persisted I/Q recordings. The workflow measures a small set of frequency- and time-domain properties, stores the derived result separately from immutable samples, and compares only analyses that satisfy explicit alignment and data-quality rules.

## Delivered contract

- Feature extraction is Rust-owned and bounded to at most eight evenly spaced FFT windows of 1024, 2048, or 4096 samples. It does not replace the source recording or create a Collection identity.
- The persisted feature record includes capture ID, source SHA-256, sample format, sample rate, center frequency, FFT/window/hop settings, schema and algorithm versions, sample/window coverage, numerical values, and warnings.
- Spectral peaks are local maxima among averaged window power spectra. Peak prominence is peak level minus the median spectral floor. Levels are relative to the selected window's coherent-gain-normalized FFT and are not dBm or calibrated SNR.
- Spectral centroid and spread are power-weighted frequency offset and weighted standard deviation. Flatness is geometric mean power divided by arithmetic mean power. Occupied bandwidth is the span of bins at least 6 dB above the median spectral floor; this threshold is stored with the result.
- Energy variation is the coefficient of variation and dB range across representative windows. cu8 endpoint samples (0 or 255) and non-finite cf32 samples are counted across the complete source without silently discarding evidence.
- A quantitative comparison requires authentic verified sources, matching sample rate/FFT/window settings, known absolute centers, overlapping spectral coverage, matching source digests, and less than 10% saturation with no invalid samples. Otherwise the result remains inspectable but has no score.
- The score, when eligible, is a deterministic 0–1 feature-space similarity: one minus the mean of bounded normalized centroid, spread, occupied-bandwidth, flatness, and energy-variation differences. It is not evidence of a common transmitter.

## Quality and provenance

The known 97,755,000 Hz, 1,024,000 samples/s, 10-second live cu8 recording remains authentic Laboratory evidence. Its extensive saturation is surfaced as a warning and blocks a quantitative score at or above the 10% threshold. The cause of saturation is not inferred. Synthetic fixtures remain labeled and are excluded from quantitative comparison.

## Acceptance gate

1. Run `npm run tauri dev` on Omarchy.
2. Open Laboratory and select an authentic persisted I/Q recording, preferably the accepted live cu8 recording and a second authentic capture if available.
3. Select FFT/window settings and choose **Extract numerical features**. Confirm the analysis reports source provenance, representative windows, relative units, coverage, and any saturation warning.
4. Extract features for a second authentic recording. Select the two analyses and compare them.
5. Confirm aligned compatible recordings show metrics and a score only when eligibility is satisfied. Confirm incompatible centers/settings or saturated evidence show limitations and no score.
6. Restart the application and confirm the source capture and feature analysis remain available; moving or modifying source evidence must block analysis rather than silently substitute bytes.

## Human acceptance record

On Omarchy, native Cargo compilation and the full serial Rust test suite passed after two targeted corrections: the comparison limitations collection was explicitly typed as `Vec<String>`, and SHA-256 verification encoded the existing digest directly as hexadecimal without hashing the digest a second time. Authentic RTL-SDR I/Q recordings were analyzed successfully, deterministic features were extracted and displayed, multiple analyses were selectable, and two genuine recordings were compared. The UI displayed feature differences while withholding a quantitative similarity score because of data-quality limitations. No unsupported signal or transmitter identification was claimed. Restart persistence of feature analyses was not independently verified and remains an automated-test/documentation limitation rather than a human acceptance claim.

## Deliberate exclusions

No trained classifier, clustering, anomaly detector, modulation-family recognition, vector database, calibrated RF power, dBm/SNR claim, transmitter identity claim, or satellite capture requirement. Similarity search, clustering, anomaly detection, and modulation recognition remain later ML increments. Tasks 009 and 010 remain SatDump offline processing and live orbital expeditions respectively.
