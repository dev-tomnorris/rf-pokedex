# Task 015: First Offline RF Feature Experiment

This directory contains an isolated, read-only exploratory analysis. It does not
belong to the Tauri application and does not modify the journal or I/Q files.

## Requirements

- Python 3.10+
- `numpy`
- `scipy`
- `matplotlib`

No scikit-learn or pandas dependency is required. PCA is computed with NumPy
SVD and hierarchical clustering with SciPy.

## Run

From the repository root:

```bash
python3 experiments/task015/run_experiment.py \
  --database "$HOME/.local/share/local.rfpokedex.foundation/journal.sqlite3" \
  --captures "$HOME/.local/share/local.rfpokedex.foundation/lab-captures" \
  --output experiments/task015/results
```

The defaults point at the same paths, so the shorter form is also valid:

```bash
python3 experiments/task015/run_experiment.py
```

The output directory contains:

- `manifest.json`: source-aware, digest-deduplicated authentic-capture manifest.
- `features.json`: reproduced capture-level features and persisted-analysis checks.
- `findings.md`: generated interpretation and limitations report.
- `figures/`: PNG distributions, correlations, distances, PCA, dendrogram, and
  quality-sensitivity plots.

The script opens SQLite using SQLite read-only URI mode and only reads files.
The statistical unit is one unique source digest. Representative FFT windows
within a recording are summarized into that recording's vector and are never
emitted as independent observations.

## Interpretation boundary

The primary feature representation is the five Task 011A signal features:
spectral centroid offset, spectral spread, occupied bandwidth, spectral
flatness, and energy coefficient of variation. Values are standardized across
captures for distance/PCA/clustering; this is a visualization normalization,
not calibrated RF power normalization.

Frequency, gain, receiver identity, timestamps, source IDs, saturation, RMS,
and DC offset are not primary signal-cluster inputs. They are used to interpret
results and in a separate sensitivity comparison. Clusters are feature-space
groups only and do not identify modulation, signal family, transmitter, or
physical source.
