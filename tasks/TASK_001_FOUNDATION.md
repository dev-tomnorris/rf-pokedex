# Task 001 — RF Pokédex Tauri foundation + honest sample expedition

**Implementation model:** Qwen3-Coder-Next via local Ollama/OpenCode  
**Execution mode:** Single bounded local task; stop for human review  
**Stage:** P0 only

## Objective

Create the first **runnable Tauri 2 + React + TypeScript desktop application** for RF Pokédex, aimed at Linux (Omarchy/Arch/Hyprland). It must look like a polished scientific collection/exploration app and demonstrate an offline, explicitly synthetic sample expedition. Do not try to receive radio signals yet.

## Before editing

1. Read `AGENTS.md`, `docs/PRODUCT_ROADMAP.md` and `docs/INTEGRATION_DECISIONS.md` in full.
2. Inspect local versions of Rust, Node/package manager, Tauri prerequisites and repo state; use the existing environment if possible. Do not upgrade the entire OS or install unrelated global packages. If a required build dependency is missing, report the minimal dependency.
3. Check official Tauri 2 / Vite setup instructions for any version-specific scaffold choices. Do not blindly depend on knowledge from model pretraining.
4. Plan the smallest end-to-end implementation, then execute it. Avoid adding frameworks not needed for this task.

## In scope

- Use the official Tauri 2 project scaffold (React + TypeScript, Vite), or integrate an already-present compatible scaffold if one exists. Keep Rust backend minimal.
- Dark, coherent design language: scientific, premium, approachable; no cartoon imitation or copyrighted Pokémon art. Keyboard-usable navigation and accessible contrasting status text.
- Main application views: **Explore**, **Collection**, **Journal**. An observation detail view/sheet may be opened from Explore or Collection.
- Clear no-device/no-live-decoder message: "Live SDR integration is planned for the next milestone"; never display a fake connected receiver.
- A button to **Open Sample Expedition**, loading small local, **explicitly synthetic** JSONL fixture records that resemble possible decoder output but are never presented as observed real events. Include at least one valid observation, one extra unknown key, a malformed line, and a test for empty file. Fixture `model` values should be unmistakably fictional, e.g. `SYNTHETIC_TEST_SENSOR`, not asserted to be real supported `rtl_433` decoders.
- A small explicit source boundary and normalized observation type that retains raw fields and carries `source_kind=synthetic_fixture`. Avoid assuming every decoder event has `id`, `channel`, `model`, time or temperature.
- A replay display of synthetic observations with evidence and source labels; a simple synthetic collection preview and a journal session summary. P0 may use in-memory state—**do not pretend it persists to disk**.
- Unit tests for fixture parsing (valid record, unknown fields, malformed JSON line, empty fixture, missing optional fields), and a straightforward UI smoke test when feasible.
- README describing how to run/test/build, known limitations and next phase; do not represent P1 as implemented.

## Forbidden scope

No USB/SDR device access, `rtl_433` subprocess, SatDump integration, SDR++ integration, live FFT/waterfall, audio, I/Q recording, SQLite, Python, LLM, network calls, ML models, telemetry, user accounts, automatic Git commit/push, and sweeping package upgrades. Do not use animation or random fabricated data as live telemetry.

## Design cues

- Desktop app layout with a restrained navigation rail, spacious working area, clear hierarchy and purposeful accents.
- Explore should present a source choice: **Sample expedition (available)** and **Live SDR (coming in P1)**.
- Collection should show attractive **sample-only** cards after fixture load, plus an honest empty state before load.
- Journal should show sample expedition status/counts, including malformed lines counted as validation issues rather than radio events.
- Avoid overbuilding component libraries, iconography systems or a generic enterprise dashboard.

## Acceptance tests

1. App launches with `npm run tauri dev` (or chosen package manager equivalent) on the local Linux machine **if available dependencies permit**, and the compiled desktop build succeeds (or document precise unavailable build prerequisite).
2. Navigation Explore/Collection/Journal works. No fake live receiver state appears.
3. Selecting sample expedition loads deterministic fixture events; the source label **Synthetic demo** is prominently visible across views and detail.
4. Malformed lines create visible data-quality warnings without crashing. Unknown fields remain inspectable. Empty fixture produces useful empty state.
5. TypeScript typecheck, frontend tests, and Rust checks/tests pass, using actual project script names. Record exact command output summaries.
6. No network request or external subprocess is required to demonstrate the sample flow.
7. No commit/push/PR is created. Provide `git status`, changed-file summary and any uncertainties.

## End-of-task report format

- Implemented and user-visible demo walkthrough
- Files created/changed
- Verification commands and pass/fail status
- UI/keyboard and synthetic-provenance checks
- Explicitly **not implemented**
- Blockers / assumptions / next decisions
- Stop for human review; do **not** begin Task 002
