# RF Pokédex — What the tools do and how they fit together

**Status:** Product/architecture decision document, 2026-10-31. The proposed interfaces here are not proof that every feature is already implemented.

## The simple distinction

Think of the SDR dongle as a **camera for a small slice of radio spectrum**. Software decides what to do with those raw measurements.

| System | Main job | What you use it for | How RF Pokédex relates |
|---|---|---|---|
| **RTL-SDR hardware** | Tune to a radio-frequency window and produce digital **I/Q samples** | Supply physical measurements | Controlled by one active receiver owner at a time |
| **SDR++** | **General-purpose live SDR receiver/workbench**: tune, see spectrum/waterfall, choose demodulators, listen to audio, record | Manual listening, signal exploration, troubleshooting | **Optional companion**, not a mandatory backend. Evaluate recording import and limited documented control only if valuable |
| **`rtl_433`** | Recognize and decode supported wireless-sensor protocols from samples | Get JSON messages from temperature sensors, remotes, some devices | **Core existing engine** supervised by Rust; schema and raw evidence stored |
| **SatDump** | Specialized satellite demodulation, decoding and image/product processing | Meteor/other supported satellite downlinks and processing | **Core future Orbital engine**: artifact import → headless offline CLI → supervised live CLI |
| **RF Pokédex** | Coordinate an expedition, preserve evidence, curate discoveries, guide learning, compare across sources and analyze unknowns | A coherent multi-engine discovery experience and scientific history | **Product layer**: not simply a skin on any one tool |
| **Spectrum Laboratory** | Inspect actual I/Q and derived measured data using reproducible DSP | FFT, waterfall, burst timing, bandwidth, feature extraction, ML experiment | RF Pokédex's **investigation layer**, starting offline to avoid rewriting a full SDR++ |
| **Local ML/LLM** | Suggest patterns or explain grounded results | Clustering, anomaly detection, classification, reception modeling, field guide | Later *evidence-linked* analysis, not the source of raw truth |

### Task 005 Wireless Sensor profiles

The implemented `rtl_433` lane exposes three backend-validated plans: fixed 433.92 MHz, fixed 315 MHz, and sequential hopping between 315 MHz and 433.92 MHz. Supported advanced settings are bounded duration, hop dwell, and sample rate. The Rust plan owns the effective CLI configuration and persists the configured frequency schedule, receiver snapshot, engine/version, duration, dwell, sample rate, and coverage limitation in Journal.

Sequential hopping is not simultaneous observation: while the receiver dwells on one frequency, the other is not watched. `rtl_433` JSON does not provide exact tune timestamps in this integration, so configured schedules are not presented as measured time-on-frequency or continuous coverage. A process that starts or produces no JSON is not evidence of RF reception.

## NOAA-first near-term integration decision (Task 006)

Task 006 now has verified audible NOAA NFM reception inside RF Pokédex at 162.450 MHz, with Stop and Journal persistence validated. The integration does not claim an RF input sample rate; it records the configured 24 kHz `rtl_fm` demodulated PCM output rate separately.

- SDR++ proves the hardware and external workflow can receive the station; **it is not automatically our NFM/audio backend**. Do not assume its RigCTL control yields an audio stream or that GUI automation is an appropriate dependency.
- Task 006 uses the installed `rtl_fm` -> raw signed 16-bit PCM -> `pw-play`/PipeWire path after local help/version probes. The verified `-s 24000` value is the demodulated audio output rate; the internal RF input sampling rate remains unknown in this integration.
- Task 006 must **verify the installed local SDR/NFM demodulator and audio output path** before choosing how to supervise it from Tauri/Rust. A small feasibility slice is acceptable if necessary; do not silently add an untested audio library or process chain.
- Receiver ownership must remain exclusive across `rtl_433`, SDR++, and whichever audio backend is selected. Capturing speech is not a sensor JSON decode. Store actual operating settings and session outcomes without fabricating measurements, decoded alerts or an I/Q recording.
- First acceptance is met: **real audio was heard at the known channel through an RF Pokédex-controlled session, with functioning Stop and persisted Journal history.** Scanning all seven channels, saving audio, SAME alert decoding and richer telemetry remain optional follow-up capabilities.
- **Task 007**, after NOAA, introduces offline I/Q and numerical FFT/waterfall tests. The long-term receiver/data boundary remains unchanged.

## SDR++ is not the same as SatDump

- **SDR++ works broadly with live radio**. You can tune to FM broadcast or weather-radio frequencies, select a compatible demodulation mode, see a spectrum/waterfall and listen. It has mature live-tuning UX, several hardware modules, an optional I/Q exporter, recorder and RigCTL components. Do not assume an exposed, stable general-purpose streaming API for integration. The installed build and enabled modules must be checked.
- **SatDump knows satellite processing pipelines**. A weather satellite produces a specific downlink that must be demodulated and decoded into frames, telemetry, images and products. SatDump already does that specialized work, including GUI and command-line paths. We should reuse it rather than independently develop Meteor LRPT decoding.
- **`rtl_433` does something else**: it produces structured events *only when* a supported wireless transmission is decoded. A quiet JSON stream does **not** mean no RF energy exists. It does not decode FM/NOAA voice or Meteor imagery.

## How our integration should work

```text
User chooses a goal and receiver
                |
        RF Pokédex / Tauri
                |
    Rust session + ownership manager
                |
      appropriate engine/adapter
       /            |          \
    rtl_433      SatDump      Native DSP
     JSON        pipeline     I/Q / FFT
       \            |          /
        normalized evidence + artifact refs
                |
        SQLite Journal / Collection
                |
       Laboratory + ML/AI Field Guide
```

This diagram shows **long-term boundaries**, not an assertion that the SatDump and DSP arrows exist today.

### SDR++ policy

SDR++ remains an independently useful manual receiver, even when RF Pokédex has its own future spectrum display. We should not embed its GUI, drive it through screen automation, or require it just to start guided expeditions. Supported import/export and documented RigCTL capabilities can be evaluated by a bounded proof of concept, without assuming RigCTL supplies FFT or I/Q streaming. Avoid duplicating the entire SDR++ feature set merely for feature parity.

### SatDump policy

1. **Import authentic results:** inspect SatDump output directories/images/metadata; store references and processing provenance. Import an incomplete pass as an incomplete record.
2. **Offline headless processing:** select a supported input recording and pipeline; Rust runs an installed `satdump pipeline ...`, tracks logs, exit status and product files. Validate the installed build's pipeline IDs, input format and options.
3. **Live headless processing:** with an exclusive receiver and a suitable pass, supervise supported `satdump legacy live ...` (or current installed CLI equivalent); verify startup, timeout, stop, failure and cleanup.
4. **Pass planning:** add verified orbital elements, freshness/uncertainty, appropriate frequencies and operator approval; do not assume every SatDump GUI capability exposes a CLI control.

SatDump is an **external executable dependency of Orbital processing**, not a daemon or microservice, and not a prerequisite for the existing wireless-sensor mode. Distribution/packaging, version detection and licensing must be evaluated before shipping it with the app.

### Receiver ownership

RTL-SDR dongles cannot simply be opened concurrently by SDR++, `rtl_433`, and SatDump. An expedition must acquire exclusive ownership of a specific, freshly validated receiver identity, release it on completion/cancellation, and report uncertain cleanup honestly. Multi-dongle scheduling is later work; a repeated default serial is not unique hardware identity.

## What does “scan” mean here?

1. **Known-channel check:** tune channels one by one (e.g., NOAA's seven weather-radio channels). May measure energy and/or listen when the correct engine exists.
2. **Protocol decoder hopping:** instruct `rtl_433` to dwell at several supported sensor frequencies. It can miss short bursts on a frequency it is not currently watching. Expose dwell, coverage and the engine's actual behavior.
3. **Wide-range spectrum survey:** acquire short I/Q windows at successive center frequencies, measure spectral energy and store actual coverage/timing. Task 007C implements a small bounded version with native `rtl_sdr`, 1.024 MS/s `cu8`, 1024-point Hann FFTs, local-median prominence and explicit gaps. It is sequential and **not** `rtl_433` JSON or continuous blanket observation.
4. **Satellite pass reception:** schedule/tune for a selected satellite/downlink and process it through SatDump; *not* continuously sweep arbitrary frequencies while the pass occurs.
5. **Manual tuning:** stay on a user-selected frequency and use a compatible demodulator; exposure of receiver controls is limited to those actually supported by the chosen engine.

A receiver sees a finite instantaneous passband determined by sample rate/hardware; scanning a larger band is **sequential**, not continuous coverage of every frequency. Record actual intervals, not implied blanket coverage.

## Evidence boundaries

`detected RF energy` != `decoded message` != `classification` != `user-confirmed identity` != `physical-device identity`. Keep raw measurements, decoder output, user notes, and ML hypotheses distinct. Never generate plausible-looking live spectra from a graphic or present illustrative demo data as measured input.

## Verified upstream references

- [SDR++ official README and modules](https://github.com/AlexandreRouma/SDRPlusPlus/blob/master/readme.md)
- [SatDump CLI documentation](https://docs.satdump.org/index.html)
- [`rtl_433` operation and hopping flags](https://github.com/merbanan/rtl_433/blob/master/docs/STARTING.md)
- [SigMF standard for sample and metadata files](https://sigmf.org/)
