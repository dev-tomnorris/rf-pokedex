# RF Pokédex — Task 004A: Durable SQLite Sessions and Observations

**Implement this subtask only. Stop for independent review before Task 004B.**

Read `AGENTS.md`, the roadmap/integration decisions, Task 003, and the complete companion `TASK_004_SQLITE_FIELD_JOURNAL.md` for the eventual data contract. This file is the **active scope boundary** if that companion document describes future work.

## Outcome

Completed, stopped, failed, or zero-decode **real** `rtl_433` expeditions become durable Journal entries. Valid decoder observations and relevant bounded diagnostics are saved by the Rust backend, not by React. Quit/reopen RF Pokédex and find the same entries. **Collection remains unimplemented for real evidence until Task 004B.** Synthetic demo data remains in memory, never silently persisted.

## Architecture

- Rust-owned SQLite module; prefer `rusqlite` with a reasoned bundled/system choice. Use app-local-data path from Tauri; don't change the existing Tauri bundle identifier. No SQL plugin accessible to the frontend.
- Versioned, atomic, idempotent schema migration(s), foreign keys enabled, parameterized queries, indexes for recent sessions and session observations, bounded busy timeout. Reopen and schema-version tests. Never destructive reset or silently downgrade.
- Narrow typed Tauri read commands for recent sessions, session detail/observations. Any DB work in Tauri commands must not block the main thread. Avoid general query API.
- Data model: durable `sessions`, `observations`, bounded `session_diagnostics` (or explicit bounded diagnostic JSON). Use stable IDs; preserve typed timestamps and unknowns; decoder version, receiver snapshot, configured frequency, exact outcome and optional exit code, zero-observation count. Raw JSON preserved exactly and additional fields never discarded; original decoder timestamp separate from receipt timestamp.
- Preserve live `rtl_433` 433.92 MHz argv and process ownership. Save the session **before claiming it's tracked**; append observations in Rust when decoded; finalize durable outcome before emitting final saved-success UI. If storage fails before starting, fail without acquiring; if storage fails mid-run, safely stop/reap and report evidence loss, never claim saved success.
- Idempotent `(session_id,line_number)` or justified equivalent for observation events. Do not equate a decoded model with a distinct physical device. No frontend mechanism to inject `rtl_433_live` evidence.
- Persist honest `interrupted` / `recovery_required` state for sessions left nonterminal after a crash. Never imply a live decoder child was reaped or USB released without evidence. Preserve `cleanup_uncertain` distinctly.
- No arbitrary user-defined capture files or import UI yet. Deterministic fake-decoder process must exercise the real storage boundary to prove persistence without hardware.

## UI

- Journal lists persisted real sessions newest first; show observed receiver, decoder/version, configured frequency, times, outcome, count and bounded diagnostics; click into saved observations/raw JSON. Zero decodes means a saved session and zero discovery cards.
- If database unavailable (or Vite browser preview without Tauri), show truthful actionable error/empty state. Do not make sample fixture look like real saved evidence.
- Correct two existing UI issues: “Startup elapsed” must freeze when `Started` arrives, not count through completion. Stop elapsed timer refresh after terminal state; include live state in timer effect dependencies.
- Update stale P0/P1A README claims and status messaging to accurately describe Task 003 + Task 004A.

## Tests / acceptance

1. Fresh temp DB migration, idempotent re-migration, insert/reopen/read. Fail safely for unsupported schema, lock/read-only or failed migration.
2. Live start -> zero JSON -> terminal completion -> restart -> same Journal row, exactly 0 observations.
3. Live fake decoder emits object JSON, nullable timestamps and unknown fields -> raw bytes/text and source provenance retained after restart. No duplicate writes on retries/replayed events.
4. Explicit Stop, timeout, preflight failure and cleanup-uncertain outcomes persist accurately; interrupted startup recovery does not claim success.
5. Storage failure before Start does not spawn decoder; storage failure during Run safely terminates or reports bounded uncertainty, no false persistence claim.
6. Frontend Journal loads persisted sessions after simulated restart and shows zero-decode, failure, details and honest errors. Sample fixture never auto-committed.
7. Regression tests for frozen startup duration and stopped interval.
8. Actual manual validation when receiver is free: one 60-second zero-decode expedition, quit/reopen, preserved Journal and diagnostics. Hardware decode **not** required. Report physical test separately from fixtures.
9. Run `npm run typecheck`, `npm test -- --run`, `npm run build`, `cargo check --manifest-path src-tauri/Cargo.toml`, `cargo test --manifest-path src-tauri/Cargo.toml`, `npm run tauri build` and `git diff --check`; record outcomes.

## Explicitly out of scope

**Do not implement Task 004B or Collection curation yet.** Do not add discovery table UI, auto-group devices, change frequency/gain, integrate SatDump/SDR++, audio, FFT, Python, ML, LLM, cloud, remote services, telemetry, file picker/replay UI, multi-receiver concurrency, or achievements. Do not rename the bundle identifier or delete existing app data. No commit/push/PR without human review.

## Deliverable

Stop after 004A with a report covering schema and migration, database location, exact durability/write-order boundaries, data-loss handling, tests, UI demonstration, changed files, risks, and Git status. The next authorized step will be independent review, then 004B.
