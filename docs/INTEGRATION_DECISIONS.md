# RF Pokédex — External Tool Integration Decisions

**Decision date:** 2026-10-29  
**Status:** Architectural intention, not a claim that any adapter has been written.

## Decision A — rtl_433 is the first live discovery engine (accepted)

Use a Rust-owned process invoking the already-installed `rtl_433` binary with a **bounded validated argument set**. Consume its line-oriented `-F json` output. Preserve unknown JSON keys without treating them as failure. Record exact tool version, receiver selection and operation mode; keep stdout event lines distinct from diagnostics/stderr. An empty output stream is a valid state.

`rtl_433` officially supports RTL-SDR input and sample-file input (`-r`), machine-readable JSON (`-F json`), and signal auto-save. Do not blindly call `-d 0` when multiple receivers are attached. Prefer a tested stable USB serial/identity scheme and detect missing/busy devices.

Initial binaries are **system prerequisites**, not bundled sidecars; packaging/licensing can be evaluated separately.

## Decision B — SatDump is the satellite decoder/processor (accepted, phased)

**We plan a genuine CLI-based integration**, not just a documentation link and not a reimplementation of LRPT or other satellite signal processing.

- **B1: Import:** Read user-selected SatDump output directories, files, images and supported metadata into the RF Pokédex collection. Preserve originals and source associations. Official SatDump product artifacts may include images and CBOR-based metadata; format handling must be validated against actual outputs.
- **B2: Offline CLI:** Use documented `satdump pipeline` to process compatible recorded inputs and import outputs.
- **B3: Live CLI:** Evaluate documented `satdump legacy live` or current equivalent in installed build and confirm actual pipeline, SDR identity, frequency, sample rate and output path before implementation.
- **B4: Pass planning/automation:** Assess SatDump's autotrack scheduler and possible independent pass visualization. No competing schedulers or TLE logic until needed.

Important: The official examples show CLI capabilities, but installed build flags, pipeline IDs (e.g. Meteor LRPT), command flags, and generated product layout must be independently inspected. Our prior SatDump source build with RTL-SDR support is known to exist; no successful satellite image has yet been confirmed.

## Decision C — SDR++ interoperability is optional (deferred)

SDR++ remains valuable for manual RF exploration and a proven waterfall. Some builds have a RigCTL server module for radio control; this does **not** guarantee a stable general-purpose API for waterfall image data, FFT spectra, window embedding or arbitrary recording control. We will not embed its GUI within the Tauri webview on Hyprland/Wayland.

Future options:
1. Offer launch/open instructions or compatible file import.
2. Verify local SDR++ has RigCTL server module and test narrowly scoped tune/status operations.
3. Reassess richer interoperation only if it clearly beats our planned native spectrum pipeline.

**Native spectrum and waterfall** are independently planned in P2; not contingent on SDR++.

## Decision D — Native DSP is built incrementally (accepted)

Use offline I/Q test files and verified transforms first. Choose Rust-native / FFI acquisition only after a proof of concept. Test amplitude/power normalization, FFT windowing, bin/frequency mapping and sample format. Receiver ownership, buffering and UI throttling remain in backend contracts.

## Decision E — ML and AI are deliberate later capabilities (accepted)

ML is not an alternative to respecting DSP fundamentals. Start with annotated data, baseline algorithms, leakage-resistant evaluation, then one hypothesis-driven model. Use a constrained local Python scientific worker when the needed libraries justify it. A local LLM may interpret **structured observations** and explain *uncertainty* but cannot assert an unseen source or serve as the primary demodulator.

## Local verification checklist (do not guess from Internet documentation)

Run from terminal and record versions and stdout in a repo evidence note. These are inspection commands, not a substitute for actual receiver and decoder tests:

```bash
command -v rtl_433 || true
rtl_433 -h
command -v satdump || true
satdump --help
command -v sdrpp || true
sdrpp --help
```

Some binaries may use different help flags or exit nonzero after printing usage; record what actually happens. `satdump sdr_probe` may help enumerate compatible SDRs when we specifically begin hardware integration. Do not start live SDR processes while another application owns the receiver.

## Primary evidence

- https://github.com/merbanan/rtl_433/blob/master/docs/OPERATION.md
- https://github.com/merbanan/rtl_433/blob/master/docs/STARTING.md
- https://docs.satdump.org/index.html
- https://github.com/SatDump/SatDump.Docs/blob/master/autotrack.rst
- https://github.com/SatDump/SatDump.Docs/blob/master/product_spec.rst
- https://github.com/AlexandreRouma/SDRPlusPlus/blob/master/readme.md
- https://v2.tauri.app/develop/sidecar/
