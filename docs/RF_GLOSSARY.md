# RF Pokédex — Learning Glossary

Short definitions for the product UI, roadmap and OpenCode handoffs. Distinguish *measured*, *decoded*, *inferred* and *user-supplied* information.

| Term | Meaning in plain English | Example in RF Pokédex |
|---|---|---|
| **RF** (radio frequency) | Electromagnetic signals used for communication/sensing | Listen around 433.92 MHz |
| **SDR** (software-defined radio) | Radio functions implemented in software using digitally sampled RF input | Nooelec dongle supplies samples to a decoder |
| **Tuner / center frequency** | Which portion of RF spectrum the receiver is centered on | 162.450 MHz |
| **Bandwidth** | Range of frequencies occupied or observed; differs from center frequency | ~2 MHz sample-rate window is not the entire RF spectrum |
| **Sample rate** | Samples per second from the receiver | 250,000 complex samples/s in a decoder run |
| **I/Q** | Two sample components (in-phase and quadrature) that preserve amplitude and phase information for later DSP | Recorded raw RF measurements |
| **DSP** (digital signal processing) | Numerical methods to filter, measure, transform and demodulate sampled signals | FFT and energy thresholding |
| **FFT** (fast Fourier transform) | Efficient algorithm to represent sample energy by frequency | Plot peaks around tuned center |
| **Spectrum** | Measured frequency-domain strength for a time window | Power at different frequency offsets |
| **Waterfall / spectrogram** | Many spectra stacked over time | See a brief burst come and go |
| **SNR** (signal-to-noise ratio) | How prominent a wanted signal is relative to noise, under a stated estimator | Compare reception quality across passes |
| **Noise floor** | Background level in an instrument/measurement context | Threshold above expected noise |
| **CFAR** (constant false alarm rate) | Detection method that adjusts a threshold to local noise/clutter statistics | Baseline for finding candidate bursts without ML |
| **Demodulation** | Recovering information-bearing variations from a radio carrier | Extract NFM audio or digital symbol stream |
| **Modulation** | How information changes carrier amplitude, frequency or phase | ASK/OOK, FSK, FM |
| **Protocol / decode** | Rules for turning a signal into structured bits/messages | `rtl_433` reports a sensor JSON event |
| **Detection** | Evidence that energy or activity exists | Candidate burst above threshold, not a known device |
| **Classification** | Suggested category based on features/rules/model | A probable FSK-like signal family |
| **Identification** | Claim about what signal/source is; requires relevant evidence | User confirms a particular known sensor |
| **Observation** | Single evidence record tied to time/source | Decoded message with original JSON |
| **Discovery** | User-curated entity linked to one or more observations | “Garage sensor” with evidence records |
| **Capture** | Saved data/artifact (I/Q, audio, image, JSON, etc.) | File plus metadata and checksum |
| **Expedition** | Bounded attempt, successful or not | 60-second 433 MHz listening session |
| **Frequency hopping** | Receiver visits discrete frequencies in sequence | Alternate 315 and 433.92 MHz; possible missed short bursts |
| **Spectrum sweep** | Measurement of successive windows across a wider range | Find candidate energy peaks, no decode implied |
| **Feature extraction** | Compute comparable numbers from evidence | Burst duration, spectral centroid, bandwidth |
| **Baseline** | Simple established method to beat before adding ML | Threshold detector before anomaly model |
| **ML** (machine learning) | Statistical model learns relationships from data | Cluster unknown bursts or predict pass quality |
| **Unsupervised clustering** | Group similar data without predefined categories | DBSCAN/HDBSCAN group similar recordings |
| **Anomaly detection** | Find departures from a learned or simple baseline | Rare activity in a monitored band |
| **Supervised classification** | Learn category labels from training examples | Recommend modulation family |
| **Regression** | Predict numerical quantities | Expected pass quality or SNR |
| **Time series** | Measurements ordered through time | Transmission intervals or pass conditions |
| **Training/test leakage** | Test set accidentally shares information with training set | Same physical source in train and test inflates performance |
| **Calibration** | Verify a reported probability matches reality over many examples | 80% predictions should be correct approximately 80% of the time |
| **Out-of-distribution** | Input unlike training examples | Unknown modulation not forced into known classes |
| **LLM** (large language model) | Generates/explains text from supplied context; not a substitute for decoder | Explain `rtl_433` diagnostics |
| **RAG** (retrieval-augmented generation) | Retrieve source material before asking the LLM to explain | Ground field guide in logs/manuals |
| **TLE** (two-line element set) | Orbital elements used to predict satellite position/pass | Plan Meteor pass with freshness noted |
| **LRPT** | Low Rate Picture Transmission; weather-satellite image downlink format | Meteor processing in SatDump |
| **SigMF** | Open metadata standard associated with digital sample recordings | Store rate, format and center-frequency metadata alongside I/Q |

**Evidence hierarchy:** raw sample/recording → measurements/decoder output → interpretation/model hypothesis → user-curated discovery. Each layer has its own provenance; none is silently promoted to a stronger claim.
