# Task 016 Findings: Controlled RF Gain Experiment Analysis

## Executive Result

The journal contains **9 post-cutoff capture sessions**, but only **2 unique I/Q source files**. The requested 3 x 3 independent recording design is not represented in the persisted Laboratory catalog.

Both source digests are referenced by sessions requesting -1 dB, 14 dB, and automatic gain. One source capture was imported before the Task 016 cutoff and is reused by later sessions. The session metadata proves requested gain plans, but the source bytes do not provide nine independent recordings per condition.

Consequently, this task cannot validly estimate gain-condition means, within-condition variability, gain-group similarity, PCA separation, or clusters. Those analyses would count duplicate source files as independent evidence.

## Discovery and Integrity

- Baseline cutoff: `1794232041785` ms.
- Post-cutoff sessions: **9**.
- Unique capture IDs referenced: **2**.
- Unique source digests: **2**.
- New capture files imported after cutoff: **1**.
- All discovered sessions report 97,700,000 Hz, 1,024,000 samples/s, 5 seconds, `cu8`, and ended successfully.
- All receiver snapshots identify the Nooelec SMArt XTR v5, E4000, serial `00000001` where present.
- Source SHA-256 values matched the persisted journal metadata.
- Laboratory capture-row notes are last-written values; both source rows have sessions requesting all three conditions, so notes are not treated as per-session gain provenance.

### Requested-condition accounting

| Requested condition | Sessions | Unique source digests | Independent 3-capture summary |
|---|---:|---:|---|
| manual_-1.0_db | 3 | 2 | no |
| automatic | 3 | 2 | no |
| manual_14.0_db | 3 | 2 | no |

The condition assignments come from each session's persisted `effective_plan_json`, not capture ordering. The repeated source mapping is a provenance contradiction for the intended experiment, not evidence that gain produced identical RF bytes.

## Unique-Source Quality

| Source digest | Referenced sessions | Requested conditions | Saturation | RMS | DC offset | Task 011A eligible |
|---|---:|---|---:|---:|---:|---|
| `bdaab0c6bbcc` | 4 | automatic, manual_-1.0_db, manual_14.0_db | 0.0000% | 63.507 | 0.615 | yes |
| `f705c4e1b504` | 5 | automatic, manual_-1.0_db, manual_14.0_db | 0.0000% | 63.507 | 0.615 | yes |

Both unique sources are quality-eligible (2/2); this does not make the gain comparison valid because source identity is duplicated across conditions.

## Feature Analysis

The script reproduced the Task 011A `rf-pokedex-dsp-1` conventions: 1024-point Hann FFT, hop 512, at most eight evenly spaced windows, coherent-gain-normalized power, median floor, and 6 dB occupied-bandwidth threshold.

The two unique source vectors are available in `features.json` and the feature plot shows that the same source vector is repeated under multiple requested conditions. No feature difference can therefore be attributed to gain from this persisted dataset.

The normalized two-source distance matrix is descriptive only. PCA and hierarchical clustering were deliberately skipped because two unique vectors cannot support a meaningful three-condition analysis or stability claim.

## Answers

1. **Did gain affect saturation and amplitude?** Not determinable from this persisted experiment. The session plans contain different requested gains, but the same two source digests recur across all conditions. The bytes cannot be assigned uniquely to those settings.
2. **Which features were most sensitive?** Not determinable as a gain effect. The two-source feature difference is observable, but it is confounded with source identity and cannot be assigned to gain.
3. **More similar within gain conditions?** Not testable. Within-condition and between-condition comparisons reuse the same source digests.
4. **How much clustering is clipping or quality?** No valid clustering exists for this dataset. Quality features are reported, but the source-integrity problem prevents a condition comparison.
5. **Do differences persist among eligible captures?** Both unique sources pass the quality gate, but that only establishes valid feature computation, not gain comparability.
6. **ML lesson:** source identity and acquisition-condition provenance must be separate keys. Digest deduplication is useful, but a session-to-source relation must preserve whether a source file is genuinely new or merely reused; otherwise a model can learn storage/session artifacts or receive false replication.
7. **Smallest next experiment:** acquire nine new captures into distinct immutable artifact records, verify each file digest is unique before changing gain, and persist a one-to-one session-to-artifact mapping. Abort the collection if a new session resolves to an existing digest or capture ID.

## Figures

- `quality_by_requested_condition`: `quality_by_requested_condition.png`
- `features_by_requested_condition`: `features_by_requested_condition.png`
- `unique_source_distance_matrix`: `unique_source_distance_matrix.png`

## Rerun and Limitations

Run `python3 experiments/task016/run_experiment.py` from the repository root. It reads SQLite through read-only URI mode and reads I/Q files without writing to them.

This report intentionally does not claim a gain effect, calibrated power, SNR, modulation, transmitter identity, or signal-family identity. The missing independent source evidence is the primary blocker.
