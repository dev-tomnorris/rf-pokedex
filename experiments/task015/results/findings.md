# Task 015 Findings: First Offline RF Feature Experiment

## Scope

This is a descriptive, capture-level experiment over authentic persisted I/Q recordings. It is not a trained model, a prediction evaluation, or evidence of modulation, signal-family, transmitter, or physical-source identity.

The analysis contains **14 unique authentic recordings** after source-digest deduplication. Synthetic fixtures were excluded. The statistical unit is one source digest; the eight representative FFT windows used by Task 011A were aggregated within each recording.

## Dataset and Quality

- Quality-eligible under Task 011A's strict gate (saturation < 10%, invalid samples = 0): **9**.
- Saturated or otherwise comparison-ineligible recordings: **5**.
- Center-frequency groups represented: **6**.
- Persisted Task 011A analyses cross-checked: **3**, matching within the experiment tolerance: **3**.
- The one persisted manual-gain observation is 14.0 dB at 97.7 MHz. Historical recordings without a gain object remain **unknown**, not automatically labeled.
- RMS and saturation differ strongly between several frequency/time groups. Raw spectral magnitudes are therefore not interpreted as calibrated power or directly comparable signal strength.

## Reproduction Check

The script reproduces the Task 011A `rf-pokedex-dsp-1` conventions for 1024-point Hann FFTs, hop 512, at most eight evenly spaced windows, coherent-gain-normalized power, median spectral floor, 6 dB occupancy threshold, and full-recording quality scanning.

Cross-check result: 3/3 persisted analyses matched. The tolerance was 2 Hz for frequency-valued features and 1e-5 for ratio-valued features. See `features.json` for each absolute difference.

## Feature Results

The largest across-capture standard deviations among the primary features were:

- Occupied bandwidth (Hz): `2.457e+05`
- Spectral spread (Hz): `8.719e+04`
- Centroid offset (Hz): `3.412e+04`
- Energy variation: `0.3563`
- Spectral flatness: `0.3106`

The primary distance matrix, PCA, and dendrogram standardize only the five signal features. Center frequency, receiver identity, gain, timestamp, source ID, saturation, RMS, and DC offset are excluded from those primary clusters.

Adding saturation, RMS, and DC offset as secondary covariates changes the mean pairwise distance by a factor of `1.263` relative to signal-only distance. This is a sensitivity diagnostic, not a causal estimate; it shows that acquisition quality can materially reshape similarity if included.

The quality-eligible subset has enough rows for a descriptive filtered dendrogram, but not enough independent, controlled examples to establish stable signal groups. Any apparent group should be treated as a feature-space grouping requiring new controlled captures.

## Answers to the Experiment Questions

1. **Comparable recordings:** 9 pass the strict numerical quality gate, but only a smaller subset shares a closely controlled center-frequency and acquisition context. The dataset is not sufficient for a defensible general clustering claim.
2. **Most variable features:** Occupied bandwidth (Hz) varies most by across-capture standard deviation, followed by Spectral spread (Hz). These are descriptive results, not feature importance from a model.
3. **Clipping and settings:** saturation and RMS visibly separate several recordings. The clean 14 dB 97.7 MHz capture is not directly comparable to saturated historical 97.7 MHz captures as a signal-strength measurement. Gain and quality are plausible explanations for feature movement, but this dataset does not isolate causality.
4. **Stable groups:** no group is promoted as stable or physically meaningful. The full and quality-filtered views are useful for generating hypotheses, not validating clusters.
5. **Informative versus inconclusive:** the clean-versus-saturated split and repeated 97.7 MHz quality contrast are informative for data-quality planning. Cross-frequency feature similarity, cluster identity, and any interpretation as modulation or transmitter behavior are inconclusive.
6. **Smallest next acquisition:** record repeated short captures at one fixed frequency with the same antenna and receiver, using automatic gain plus each selected manual gain, and repeat a quiet/control condition. Persist exact gain, antenna, timestamp, diagnostics, and quality metrics. At least three independent captures per condition are needed before revisiting clustering.

## Figures

- `feature_distributions`: `feature_distributions.png`
- `feature_correlation`: `feature_correlation.png`
- `capture_distance_matrix`: `capture_distance_matrix.png`
- `pca_projection`: `pca_projection.png`
- `hierarchical_dendrogram`: `hierarchical_dendrogram.png`
- `quality_sensitivity`: `quality_sensitivity.png`
- `eligible_dendrogram`: `eligible_dendrogram.png`

## Re-run

Run `python3 experiments/task015/run_experiment.py` from the repository root. Outputs are regenerated under `experiments/task015/results`; original SQLite and I/Q inputs are opened/read only.

## Limitations

- No labels establish a known signal family, modulation, transmitter, or physical emitter.
- Capture timestamps, center frequencies, gain records, and quality conditions are not balanced.
- Windows within a recording are dependent and were not treated as observations.
- The PCA and hierarchical clustering are exploratory visual summaries with no held-out evaluation or cluster ground truth.
- Missing gain metadata is retained as unknown.
