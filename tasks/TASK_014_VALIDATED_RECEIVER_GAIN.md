# RF Pokédex — Task 014: Validated Receiver Gain Control

**Status:** Hardware accepted; final UI/regression pass implemented pending user UI acceptance. Changes remain uncommitted.

## Scope

The guided native I/Q capture workflow now exposes automatic gain and manual gain when the selected receiver reports supported tuner values. Gain remains specific to native `rtl_sdr` cu8 capture; wireless decoder, Weather Radio, survey, and other receiver workflows are unchanged.

## Capability evidence

On the development machine, `rtl_test -t` reported one `Nooelec, SMArt XTR v5` with serial `00000001`, tuner `Elonics E4000`, and these supported values:

`-1.0, 1.5, 4.0, 6.5, 9.0, 11.5, 14.0, 16.5, 19.0, 21.5, 24.0, 29.0, 34.0, 42.0 dB`

The installed `rtl_sdr` help reports `-g gain (default 0 for auto)`. The installed `rtl-sdr` header documents `rtlsdr_get_tuner_gains`; the application uses that API after explicit receiver discovery to avoid assuming this list for other tuners.

Hardware acceptance completed on the real Nooelec SMArt XTR v5 at 97,700,000 Hz, 1,024,000 samples/second, 5 seconds, manual 14.0 dB. The capture completed and integrity-checked at 10,240,000 bytes / 5,120,000 complex samples, with 0.00% endpoint saturation and RMS magnitude 63.51. `rtl_sdr` diagnostics confirmed `Tuner gain set to 14.00 dB`; authentic spectrum and waterfall output were reviewed, and Journal gain provenance was accepted. An independent standalone 14 dB capture measured RMS magnitude 64.34. These facts do not establish calibrated power, SNR, transmitter identity, or a universal best gain. The observed `rtlsdr_demod_write_reg failed with -9` diagnostic remains visible and is not assigned a cause.

## Implementation

- Receiver discovery reports optional tuner identity, supported gains, and capability-read errors.
- Capture requests distinguish `automatic` from `manual { gainDb }`; omitted gain remains automatic for historical callers.
- Manual gain requires a receiver-reported supported value. Zero is only automatic `-g 0`, not a manual gain value.
- The supervised command receives `-g 0` for automatic or the exact validated one-decimal manual value.
- The request, effective plan, actual command arguments, receiver snapshot, and linked Laboratory note preserve acquisition provenance. Applied tuner state is not claimed as independently verified.
- C3 agent proposals remain backward-compatible and continue to use automatic gain; no agent path bypasses request validation or approval.
- Historical Journal plans without gain remain readable and display gain as not recorded.

## Final UI and regression pass

- Capture controls now wrap by available workspace width, including when the persistent assistant is open; labels retain readable spacing and the manual gain value is visually subordinate to the gain mode.
- Explore capture status, progress, diagnostics, quality output, and Journal/Laboratory navigation remain available across active, completed, stopped, and failed states.
- Laboratory chart cards collapse by available workspace width, use explicit units, and distinguish the displayed waterfall STFT window from the complete capture duration.
- Regression coverage now asserts camelCase tuner capability serialization, current and historical manual gain field names, automatic gain compatibility, reported manual gain selection, and the existing exact command/error contracts.

## Verification boundary

Fixture tests cover automatic/manual distinction, E4000 value acceptance, unsupported and unknown capabilities, exact command arguments, lifecycle/ownership/cancellation paths, approval-token safety, frontend serialization, current/historical gain field names, and existing cu8 quality behavior. Frontend tests cover lifecycle, manual gain selection, error strings, and historical Journal rendering. Hardware acceptance is recorded above; no new hardware recording is required for this UI-only pass.

## Human acceptance

1. Open Explore with the assistant expanded, then collapse it and confirm the central workspace remains readable.
2. At normal and narrower window widths, select `I/Q Capture`, choose the 97.7 MHz example, `5 seconds`, `Manual · reported values`, and `14.0 dB`.
3. Confirm labels, fields, status, progress, and completed quality output do not clip, overlap, or create unexpected horizontal page scrolling.
4. Confirm the completed capture still exposes Journal and Laboratory navigation and preserves manual 14.0 dB provenance.
5. In Laboratory, confirm spectrum and waterfall cards remain readable with the assistant open, and that the displayed STFT window is distinguished from the total capture duration.
