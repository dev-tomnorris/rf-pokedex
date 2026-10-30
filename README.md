# RF Pokédex

RF Pokédex is a local-first Tauri 2 desktop workspace for exploring and preserving RF observations. Task 001 is an offline product foundation only: it demonstrates a clearly synthetic sample expedition and does not access a receiver or claim live radio activity.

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

## P0 boundaries

- Explore, Collection, and Journal are in-memory views; no persistence is claimed.
- “Synthetic demo” is shown on sample records, collection cards, and the journal summary.
- The Live SDR source is visibly unavailable and states: “Live SDR integration is planned for the next milestone”.
- No USB/SDR access, `rtl_433`, SatDump, SDR++, SQLite, FFT, audio, I/Q, Python, ML, LLM, network, telemetry, or account integration is included.
- The Tauri backend is intentionally minimal and exposes no application commands.

## Prerequisites

Verified for the development environment used for Task 001: Node.js 26.12.1, npm 11.20.0, Rust 1.99.1, Cargo 1.99.1, Tauri CLI 2.12.4, and WebKitGTK 4.1 development files. Linux package requirements follow the official Tauri 2 prerequisites for the distribution. No global package upgrade is required by this project.

Task 002 will decide and verify live decoder/device boundaries independently. This README does not represent P1 as implemented.
