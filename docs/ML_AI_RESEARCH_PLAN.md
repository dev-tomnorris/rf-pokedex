# RF Pokédex — ML and AI Research Plan

**Strategic commitment:** All **seven** research capabilities below are part of the intended product direction. They are **not** all requirements for the next MVP and none is assumed beneficial without baseline comparison. This document preserves the research portfolio and the evidence contracts needed to reach it.

## First principles

- **DSP (digital signal processing)** measures or transforms actual samples—FFT, filters, burst timing and signal statistics. It does **not** inherently learn from labeled examples.
- **Machine learning (ML)** estimates patterns using training data; its output may be a classification, anomaly score, cluster assignment or numerical prediction. It is usually *inference*, not an authoritative protocol decode.
- **LLM / generative AI** generates explanations, suggested investigative steps, and educational guidance from evidence. It is **not** our primary demodulator; its claims must reference known logs, captures and rules, and state unknowns.
- **Normal decoding (`rtl_433`, SatDump)** follows specific protocol/pipeline knowledge and can produce actual decoded messages/products. Decoder output is distinct from speculative ML classification.
- **Rule for shipping:** define problem → collect reproducible/permissioned evidence → simple DSP/statistical baseline → candidate model → held-out evaluation → explain failures and uncertainty → decide whether the model helps the user.

## Seven committed research targets

| # | Problem we want to solve | Plain-English question | Baseline (without ML) | Potential ML/AI methods | Required evidence | Evaluation / useful outcome |
|---|---|---|---|---|---|---|
| **1** | **Group unknown signals** | “Do these mystery bursts seem to belong to the same family?” | Similarity rules using burst length, bandwidth, intervals and spectral features | PCA/UMAP for visualization, DBSCAN/HDBSCAN clustering | Many real/verified synthetic I/Q captures, computed features, manual comparisons | Cluster stability, reviewed groups, separation from known families; avoid claiming one physical device |
| **2** | **Detect unusual RF activity** | “Did something appear that differs from this band's usual behavior?” | Measured noise floor, energy threshold, CFAR and historical rate/occupancy summaries | Isolation Forest, novelty detection, time-series anomaly models | Repeatable band survey records with actual coverage/dwell and time context | False alarms per hour, event recall, detection delay and utility across sessions |
| **3** | **Suggest modulation/protocol families** | “What kind of signal might this be, and which decoder should I try?” | Cyclostationary/spectral or envelope heuristics, engineered modulation statistics and existing decoder attempts | Supervised models on RF features; later spectrogram CNN if justified | Labeled, balanced real/verified simulated examples with held-out devices/sessions | Macro-F1, confusion matrix, confidence calibration, rejection of unseen signals; suggestions only |
| **4** | **Learn recurring transmission patterns** | “Does this signal repeat every few minutes, and has that pattern changed?” | Inter-arrival histograms, autocorrelation, simple rate/period tests | Time-series clustering, change-point and anomaly detection | Timestamped detections with coverage gaps, comparable receiver/antenna conditions | Correct periodicity estimates, detection of changes, false alarms under missed observations |
| **5** | **Predict satellite reception quality** | “Which pass/equipment conditions are likely to yield a better result?” | Elevation/pass geometry, antenna and known SNR heuristics | Regression, calibrated uncertainty, time-series features | Many real passes, TLE version/age, antenna, gain, location if consented, measured quality and products | MAE/RMSE or ranking lift vs baseline, calibration; quantify conditions we cannot observe |
| **6** | **Diagnose interference and poor signal quality** | “Why might this recording or decode be degraded?” | Noise statistics, SNR proxies, clipping detection, frequency drift, lost samples, spectral occupancy | Anomaly/quality classifiers, comparative models, causal experiments only where controls exist | Measured I/Q, actual tuner settings, capture logs, labeled controlled failures | Correctly identify measurable symptoms; useful next-test recommendations; avoid unsupported causal claims |
| **7** | **Build an evidence-grounded AI Field Guide** | “Explain this observation/failure and teach me what to try next.” | Rule-based troubleshooting + static glossary/manual links | Local LLM with retrieval (RAG), structured tool-result summaries | Decoder diagnostics, settings, logs, product files, curated reference material | Factual accuracy, grounded citations, uncertainty, safe refusal of unknown causes, user comprehension |

**Important prerequisite:** finding the *bursts themselves* is a foundational DSP task for #1–#4. Start with energy/pulse threshold detectors, then evaluate segmentation or ML detectors only if needed. Record actual event intervals with source and quality metadata.

## What each experiment should feel like

### 1. Clustering unknown signals

Pick a set of I/Q captures or candidate bursts in Laboratory. Extract consistent duration, bandwidth, envelope and spectral features. Show a two-dimensional exploration of similar candidates. The user can listen/view and relabel clusters; their judgment becomes **annotation**, not instant ground truth. Repeatedly similar transmissions are *not proof* of the same emitter.

### 2. Unusual activity

Survey a *specified, actually monitored* band on a repeatable schedule. Store coverage gaps and baseline distribution. Show notable changes (“three bursts above the historical percentile in a sampled window”) with evidence links, rather than a scary unexplained anomaly badge. Compare a threshold baseline to an ML anomaly score and measure false positives.

### 3. Modulation/decoder suggestions

A captured unknown looks possibly FSK-like or OOK-like. The model ranks broad candidate categories and compatible decoders. Unfamiliar signals should be allowed to remain **unknown**; don't force a winner, and don't treat predicted categories as verified payloads.

### 4. Recurrence/time-series pattern

For a source or user-curated signal family, plot message/burst timestamps, intervals and missed-observation periods. Identify periodicity if supported. Because a hopping receiver wasn't on every frequency continuously, gaps must not be misread as a signal going silent.

### 5. Satellite quality prediction

After many passes, compare reception quality (e.g. product completeness or measured SNR) against geometry, antenna, settings and conditions. Suggest a more promising pass **with uncertainty**. A small dataset and a new antenna can change performance; avoid model certainty or leakage from the same repeated passes.

### 6. RF health and interference

Measure whether samples clipped, dropped, changed noise floor or showed nearby interference; compare the same setup before/after a single controlled adjustment. Distinguish measurable *symptoms* from a causal claim (“USB interference caused it”), unless a controlled intervention supports that conclusion.

### 7. Local AI Field Guide

Ask “Why didn't my Meteor pass produce an image?” The system retrieves a specific pass record, SatDump logs, pipeline version, input capture metadata, and known troubleshooting references. It returns observations, ranked hypotheses, concrete next tests and links to the evidence. If no usable signal/capture evidence exists, it says so. Ollama/DGX availability is optional; a non-LLM guide remains useful.

## Dataset architecture: build toward ML without storing everything

Three linked layers:

1. **Operational metadata (SQLite):** sessions, receiver identifiers, antenna type/position if known/consented, tuned frequencies and actual time-on-frequency, sample rate, gain, decoder and versions, start/end, success/failure, logs and typed observation references.
2. **Signal evidence (files + SQLite references):** I/Q captures in a clearly specified format; spectrogram/FFT and waveform snapshots from measured data; generated images/audio; hashes, size, source timestamps, metadata. Evaluate [SigMF](https://sigmf.org/) (`.sigmf-data` + `.sigmf-meta`) as a standard representation; support verified format conversion, not extension guessing.
3. **Derived research artifacts:** extraction code version, feature schema, annotations/label provenance, experiments/dataset splits, model version, metrics, predictions/hypotheses and human review outcomes. A prediction is never silently substituted for raw evidence.

Never assume a `rtl_433` decoded JSON object contains the raw I/Q needed for modulation classification. When recording is introduced, capture deliberately selected intervals with user-controlled storage limits and privacy policies. **We are not promising continuous, full-band recording.**

### Minimum metadata contract for new source adapters

- Provenance: real live SDR, imported recording, imported SatDump product, synthetic fixture or manually entered context.
- Local IDs for session/observation/artifact; hash for stored file when practical.
- UTC time with uncertainty and time-zone display separate; coverage windows and timestamp source.
- Source engine + version/build, command/profile and normalization version.
- Receiver descriptor, serial ambiguity, antenna if known, center frequency, frequency corrections, sample rate, gain, format, bandwidth when supported, with unknown values truly null.
- Decoder outputs and diagnostics as raw data, plus parsed fields and validation errors.
- Any human label, inferred class or probabilistic confidence separately attributed and evaluated.

### Evaluation protocol

- Split train/validation/test by **device/source/session/day** as necessary to prevent near-duplicate leakage.
- Verify synthetic-vs-real domain shift; synthetic tests do not prove generalization to actual receptions.
- Include an “unknown” category where appropriate. Record false alarm and false confidence rates, not just accuracy.
- Save baseline implementation, metric and a reproducible evaluation script; consider resource consumption and inference latency.
- Use existing CPU inference for small models when possible; use the DGX Spark for GPU experimentation only if beneficial.
- A model may be **rejected** if a simpler algorithm performs as well or better.

## Learning path woven into product

Phase 1: distinguish detection, decode and identity; read a JSON event and raw logs.

Phase 2: inspect I/Q samples, sample rates, FFT/window, filter, noise, SNR and time-frequency plots.

Phase 3: extract and compare known features, annotate uncertain signals.

Phase 4: learn clustering, anomaly detection, supervised classification and time series with baselines.

Phase 5: experiment with reception prediction, uncertainty and explanatory LLMs. Each learning mode includes a replayable offline example, clear synthetic labels, and then an optional real-data challenge.

## Explicit non-goals

Do not use an LLM as a direct RF demodulator by default; do not infer location/unique physical identity from model strings; do not run unexplained automatic RF transmitting; do not collect private traffic or move recordings to cloud without explicit permission; do not turn a low-quality classifier into automatic, irreversible curation.

## Terminology

See [RF Glossary](RF_GLOSSARY.md). Key techniques: **DSP** (signal math), **FFT** (frequency transform), **I/Q** (raw complex samples), **clustering** (unsupervised grouping), **classification** (learned categories), **anomaly detection** (departure from baseline), **regression** (numerical prediction), **RAG** (LLM grounded by retrieved evidence).
