# Task 007B — Native I/Q Recording and Journal-to-Laboratory Handoff

**Status:** Implementation in progress; independent source review and real hardware acceptance are required.

## Contract

Explore adds a separate **I/Q Capture** mode. The first adapter is the installed `rtl_sdr` executable and the only declared sample format is interleaved unsigned 8-bit complex samples (`cu8`). The adapter supports a validated 1.024 MS/s rate, 1/5/10 second durations, a custom center frequency, and a NOAA investigation preset tuned at 162.350 MHz. The expected 162.450 MHz weather-radio channel is displayed as a nearby signal target, not as the configured center frequency.

The backend owns validation, receiver revalidation, process arguments, ownership, staging, byte-count validation, SHA-256 finalization, Journal persistence, and recovery. It never invokes a shell and never treats process launch or file creation as capture success. A complete recording requires a clean enough terminal lifecycle, the expected byte count (`2 * sample_rate * duration`), and a verified immutable Laboratory file. Shutdown diagnostics remain Journal diagnostics and do not override a complete byte/integrity result unless the process exits unsuccessfully or cleanup is uncertain.

Each attempt creates a durable Journal session with `source_kind = iq_capture_live`, exact requested/effective acquisition parameters, receiver snapshot, timestamps, outcome, diagnostics, and an optional `capture_id` only after Laboratory finalization succeeds. Failed, stopped, short, timed-out, interrupted, and cleanup-uncertain attempts cannot appear as successful Laboratory captures. Capture storage reuses the app-managed immutable Laboratory directory and SHA-256 integrity model. Recovery marks unfinished sessions interrupted and reconciles any verified live-capture catalog entry back to its Journal session; it never deletes verified evidence solely because final linkage was interrupted.

The UI explains I/Q, center frequency versus channel frequency, sample-rate bandwidth/size, and exclusive receiver ownership. It exposes start, stop, progress, failure, completion, View in Journal, and Analyze in Laboratory. No Collection discovery is created and no signal identity is inferred.

## Verification boundary

Deterministic fake-`rtl_sdr` tests cover argv, receiver reordering/missing/duplicate identity, ownership, natural completion, cancellation, short output, process errors, concurrent controls, shutdown/recovery, Journal/capture references, Laboratory hash reopening, and historical schema preservation. Hardware acceptance remains a separate human step with the silver Nooelec SMArt XTR v5.

Out of scope: simultaneous audio/decoder capture, SatDump, ML, Research Notebook, automatic Collection discoveries, and later task functionality.
