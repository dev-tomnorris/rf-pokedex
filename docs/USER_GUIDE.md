# RF Pokédex — User Guide and Intended Experience

**Version:** Product UX baseline, 2026-10-31. This guide describes **both the currently working P1 application** and the **approved future workflow**, clearly labeled.

## What RF Pokédex is for

Use RF Pokédex to make a radio expedition **purposeful, reproducible and educational**. We want approachable starting points without sacrificing expert information and controls.

### The core loop

1. **Choose a discovery goal.** Examples: find wireless sensors, listen to NOAA broadcasts, capture a weather satellite, investigate an unknown burst, or tune manually. Profiles suggest—but do not silently dictate—receiver and decoder settings.
2. **Scan, tune, listen or receive.** Select an SDR and appropriate processing engine. Preview actual band, center frequency, bandwidth/sample rate if supported, duration, hopping/dwell, antenna notes and any receiver conflict. Start with informed operator consent.
3. **Detect and decode.** See which information is measured RF activity, which is an actual decoder message, and which is a failure/no-output condition. A session may end with no decodes and still be valuable.
4. **Preserve the evidence.** Journal saves equipment, versions, frequency *actually monitored*, start/end, outcome, diagnostics, saved JSON and later artifacts or I/Q recordings. Unknown fields stay preserved; measurements and metadata remain separate from guesses.
5. **Investigate with DSP or ML.** Where raw I/Q exists, inspect the FFT, waterfall, timing, and repeat behavior. Compare unknown signals. A model proposes hypotheses with uncertainty, never silently overwrites observations.
6. **Catalog and learn.** You explicitly curate evidence-backed Collection specimens, optionally name and annotate them. Link multiple observations cautiously. A local Field Guide can eventually explain the evidence.
7. **Plan the next expedition.** Save comparison notes, revisit a band or receiver configuration, or attempt a satellite pass with better conditions.

> **Guided and Advanced use the same underlying evidence.** Guided mode makes sane recommendations; Advanced mode reveals/editable supported settings, logs and raw data. No separate simplified-only backend.

## What you can do today (P1 complete)

**Explore:** scan and select the Nooelec receiver; start/stop the supervised **433.92 MHz** `rtl_433` experiment; see lifecycle, diagnostic evidence and live decodes if a supported transmitter is heard. The current default run is 60 seconds. The receiver has been hardware-tested; a successful physical sensor decode has not yet been observed.

**Journal:** review real saved expeditions—even manually stopped or zero-decoding attempts—with receiver and decoder metadata and diagnostics. Entries survive a restart. Zero decodes do not create a discovery.

**Collection:** curate a specimen only from an actually saved, real decoder observation. The real Collection can be empty. Explicitly synthetic sample expedition data appear in a **separate read-only Sample Gallery**; they cannot be promoted into a real discovery.

**Not yet available:** profile selection, automatic band survey, manual voice reception, NOAA/FM audio, SatDump orchestration, real FFT/waterfall, I/Q analysis, ML or AI guide.

## Example future expeditions

### A. Wireless sensors (first guided profile)

1. Select **Wireless Sensors** and a detected receiver.
2. Pick **433.92 MHz**, **315 MHz**, or a supported sequential hopping preset; see actual dwell/coverage rather than a vague “scan everything.”
3. Inspect the generated `rtl_433` settings. Advanced users may set a validated duration and supported gain/sample-rate controls.
4. Start and observe supported decoded messages. Review raw JSON and any diagnostic failures.
5. Journal saves the exact profile/settings and outcome. A real saved observation can be curated into Collection. Silence remains a valid record.

### B. NOAA Weather Radio (planned, separate NFM engine)

1. Select **Weather Radio**. Suggested seven NOAA channels: 162.400, .425, .450, .475, .500, .525 and .550 MHz.
2. Check channels using a receiver capable of appropriate narrowband-FM demodulation, then stay on a station and listen.
3. Capture audio or supported alert data later, with clear source evidence. **Do not feed weather voice to `rtl_433` and expect it to decode.**
4. Local prior experiments have received 162.450 MHz; that is a useful future hardware validation target, not a claim that RF Pokédex supports NFM yet.

### C. Satellite pass (planned Orbital/SatDump)

1. Choose **Orbital**, a supported satellite, a predicted pass and processing profile. Check the prediction's TLE freshness and equipment assumptions.
2. Select a receiver and appropriate antenna (e.g. the planned 137 MHz QFH for Meteor downlinks), then authorize a SatDump-managed live pass.
3. Save SatDump logs and valid artifacts. A failed pass with no image belongs in Journal, not a fabricated image gallery.
4. Open products in the satellite gallery, compare previous attempts, and inspect failures or quality measurements.
5. **You do not need the QFH to test offline import or processing of existing valid files.** No successful Meteor imagery has yet been captured in this project.

### D. Unknown signal → Laboratory → ML (planned)

1. Select **Unknown Signals** or manually choose a frequency window.
2. Acquire bounded, explicitly formatted I/Q samples; retain rate, center frequency, receiver, gain, timing and file checksums.
3. See **FFT/power spectrum** (frequency-domain content), **waterfall** (spectrum over time), and **time-domain amplitude**. Find candidate bursts using a measurable threshold.
4. Annotate duration, occupied bandwidth, burst repetition and noise context. Replay the exact recording and change DSP parameters reproducibly.
5. Later cluster similar recordings or score anomalies against a measured baseline; confirm uncertain findings with new captures.
6. Curate evidence, not model certainty. The model result is a *suggestion* until verified.

## Glossary in practice

- **Radio frequency / center frequency:** what part of the spectrum is being tuned (e.g. 433.92 MHz).
- **Mode / decoder:** how the tuned radio measurements are interpreted (NFM voice, sensor protocol, satellite LRPT, etc.). **Frequency alone is insufficient.**
- **DSP:** mathematical operations on sampled signal data; e.g. FFT, filtering, energy estimates, demodulation.
- **I/Q capture:** raw complex sample pairs; enough information for reproducible offline analysis if format/rate/frequency are recorded.
- **Spectrum:** power or amplitude as a function of frequency for a measured sample window.
- **Waterfall:** a history of repeated spectra over time, not evidence of a device identity.
- **ML:** learns statistical patterns from real measured/derived data; a classifier suggestion is not automatically a protocol decode.
- **LLM/AI Field Guide:** uses structured logs/data to explain and teach; should cite evidence and admit uncertainty.

See the full [RF Glossary](RF_GLOSSARY.md) and [ML/AI Research Plan](ML_AI_RESEARCH_PLAN.md).

## Technical transparency and controls

A guided experience must expose **Advanced Details** for selected receiver identity, source/engine version, effective commands/settings (with secrets excluded), sample format, bandwidth, actual tune/dwell timeline, elapsed run, diagnostics, raw evidence, data lineage and relevant limitations. Unsupported controls are visibly unavailable, not made to look functional.

No acquisition when another process holds a receiver; no claims of continuously watching frequencies while hopping; no automatic device identity from a protocol `model`; no fabricated quality scores. Work offline without the DGX whenever possible.

## Safety and storage

Local-first, passive reception only. Avoid collecting or sharing private communications. Protect recordings and exact location metadata as user-controlled data. Large I/Q/audio/image artifacts belong on disk with SQLite references; ask before creating large captures or deleting evidence.
