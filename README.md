# RF Pokédex

RF Pokédex is a local-first Tauri 2 desktop workspace for exploring and preserving RF observations. The current P1C implementation provides a clearly synthetic sample expedition, read-only RTL-SDR receiver discovery, supervised live rtl_433 listening, and a durable local SQLite journal.

## Run locally

```bash
npm install
npm run dev
```

Run the desktop shell with the Tauri CLI. On shells where Cargo is installed through rustup, load its environment first:

```bash
source "$HOME/.cargo/env"
npm run tauri dev
```

## Checks

```bash
npm run typecheck
npm test
npm run build
source "$HOME/.cargo/env" && cargo check --manifest-path src-tauri/Cargo.toml
source "$HOME/.cargo/env" && cargo test --manifest-path src-tauri/Cargo.toml
source "$HOME/.cargo/env" && npm run tauri build
```

The frontend uses a small typed JSONL adapter. The checked-in fixture includes valid records, an intentionally malformed line, optional fields, and an unknown field. The parser retains raw fields and assigns `source_kind: synthetic_fixture`; validation issues are shown as issues rather than observations. The empty fixture is available from Journal as a deterministic empty-state preview.

## Current boundaries

- Synthetic Explore and the separate Sample Gallery remain in memory; real rtl_433 sessions, observations, and user-curated discoveries are persisted by Rust in the Tauri application-local-data directory.
- “Synthetic demo” is shown only on sample records and the read-only Sample Gallery. Curated Collection cards use a distinct real-decoder provenance badge.
- Read-only RTL-SDR descriptor discovery is available from Explore; it does not open, tune, stream, reset, or modify a receiver.
- Supervised `rtl_433` listening is bounded to the verified 433.92 MHz / 60-second preset and does not establish reception solely from process liveness.
- No SatDump, SDR++, FFT, audio, I/Q, Python, ML, LLM, network, telemetry, or account integration is included.
- The Tauri backend owns SQLite writes and exposes narrow typed Journal and Collection commands. Real discoveries require explicit user selection of saved observations; synthetic samples cannot be promoted.

## Prerequisites

Verified for the development environment used for Task 001: Node.js 26.12.1, npm 11.20.0, Rust 1.99.1, Cargo 1.99.1, Tauri CLI 2.12.4, and WebKitGTK 4.1 development files. Linux package requirements follow the official Tauri 2 prerequisites for the distribution. No global package upgrade is required by this project.

Task 002A receiver discovery, Task 003 supervised live decoding, Task 004A durable sessions/observations, and Task 004B curated real-evidence discoveries are implemented. This README does not represent process liveness as proof of reception or decoder model fields as unique device identity.

## Task 002 receiver discovery

The Explore receiver panel performs an explicit, user-triggered read-only scan through the locally installed `librtlsdr` shared library. The Rust adapter dynamically loads `librtlsdr.so.0` (then `librtlsdr.so`) and calls only `rtlsdr_get_device_count`, `rtlsdr_get_device_name`, and `rtlsdr_get_device_usb_strings` from the official header. It never calls `rtlsdr_open`, tuning, streaming, reset, EEPROM, `rtl_test`, or `rtl_eeprom`.

USB serial is treated as a current-scan identity candidate only when non-empty and unique. Duplicate or missing serials fall back to the temporary enumeration index with an explicit warning; indices are never persisted. The panel does not claim that a receiver is free, ready, connected for acquisition, or locked. A later acquisition task must re-enumerate and validate any selection.

The verified local runtime is `librtlsdr 2.0.3`. The dynamic-loading approach keeps a missing shared library as a structured scan error instead of making the application fail at link time. The device descriptor API is intentionally small and does not attempt tuner detection or generalized SDR abstraction.
