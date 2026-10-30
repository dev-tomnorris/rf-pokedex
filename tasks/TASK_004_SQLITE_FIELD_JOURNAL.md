# RF Pokédex — Task 004: Durable Field Journal & Evidence-Backed Collection

**Phase:** P1C — local persistence  
**Status:** Ready for implementation after Task 003 is committed and pushed  
**Stack:** Tauri 2 / Rust / React / TypeScript / SQLite  
**Scope:** One local desktop application; no new SDR or decoder engines

## 0. Starting point / verified facts

Task 003 already provides:

- Read-only `librtlsdr` enumeration and session-only selection with identity validation.
- Supervised `rtl_433` process, explicit receiver, `-F json`, 433.92 MHz, bounded 60-second acquisition.
- `LiveEvent` typed Tauri channel with `rename_all_fields = "camelCase"`; run ID, observation and terminal events.
- Known-good actual test on Nooelec SMArt XTR v5, serial `00000001`: process launched, UI entered `process_running`, completed near 61.6 s, child exited, zero decoded objects.
- Independent `rtl_test` acquired 250,000 samples/s with zero reported sample loss. A `rtlsdr_demod_write_reg failed with -9` diagnostic also occurred during shutdown; keep as evidence, do not classify it as a decode or a failed acquisition without more proof.
- Synthetic fixture flow remains clearly separate and entirely in-memory.

**Task 004 exists to make real sessions and evidence durable, including sessions with zero observations, not to invent a discovery.**

Read `AGENTS.md`, `docs/PRODUCT_ROADMAP.md`, `docs/INTEGRATION_DECISIONS.md`, `tasks/TASK_003_LIVE_RTL433.md`, and the current source before implementation. Inspect the Git branch and working tree first.

## 1. User-facing acceptance experience

1. Start and complete a live 60-second expedition, or stop it manually. The **Journal** shows a saved session with time, configured frequency, receiver descriptor snapshot, decoder/version, run outcome, number of decoded observations, and bounded diagnostics.
2. Close and reopen RF Pokédex. The saved Journal entry is still present. It must not be reconstructed from a frontend variable, a log file, or a synthetic fixture.
3. A zero-decode session is a legitimate journal entry with **0 observations**, but creates **0 discoveries**.
4. If `rtl_433` does produce a JSON observation, the backend durably records its raw JSON bytes/text, additional unknown fields and source/provenance, then the UI can inspect it again after restart.
5. The **Collection** is curated. A user can deliberately create a discovery entry from a saved real observation, give it a label and optional note, and inspect its linked evidence. **Never automatically equate a `model`, `id`, or protocol name with a uniquely identified physical device.**
6. Sample expeditions remain synthetic and **do not enter the real Journal or Collection by default**. Explicit fixture-based tests use temporary databases and clearly marked test data.
7. Database missing, locked, corrupt, or read-only failures are reported clearly. No UI claim that something was saved unless a committed database write confirms it.

## 2. Architecture decision — Rust owns SQLite

Implement **a small Rust persistence module**, e.g. `src-tauri/src/storage.rs` with a schema migration file(s) and focused tests. Recommend `rusqlite` (evaluate current release and bundled vs system SQLite linking) behind a minimal repository API; choose an alternative only with a clear reason.

- Do **not** expose arbitrary SQL or the SQLite file path to React. Expose narrow, typed Tauri commands for listing and inspecting journal sessions, listing their observations, creating/updating curated discovery metadata, and inspecting a discovery with links. Commands must validate inputs and run any blocking DB work off the Tauri UI thread.
- Obtain the data folder using **Tauri's app-local-data path resolver**, which follows OS conventions; create it if needed. Do not write to the repository root, executable directory, `/tmp`, or `node_modules` for production data. Respect the existing `identifier` and document the real resolved path. Do not rename the bundle identifier during this task because it would change the database location.
- Use a **versioned, atomic, idempotent schema migration** with foreign keys enabled. Fail safely on newer/unsupported schema versions; never silently drop/recreate an existing database. Use parameterized queries, primary/foreign keys and appropriate indexes; test opening/migrating an existing DB twice. Set a bounded busy timeout and document any journal-mode choice.
- Keep the database in Rust and local by default. No cloud account, API, background services, JS-side SQL plugin, global state framework, or device control from the database.
- Tests must use isolated temporary DBs (unique test path per run), with clean teardown; no mutation of the user's actual application DB.

## 3. Minimal data model and semantics

Implement at least the following entities, with stable durable IDs and explicit schema version:

### A. `sessions`

A row for every **accepted, user-initiated live** expedition, including unsuccessful starts once a session has been reserved for execution.

Required metadata:
- Stable run/session ID, source kind (`rtl_433_live`), created/started/ended timestamps (distinguish app session creation, decoder process start, and termination; nullable when unknown).
- Decoder name/version (when known), configured frequency Hz (numeric, not a display string), configured max duration, actual listening duration if known.
- Receiver manufacturer, product, library name, serial and enumeration snapshot; no permanent device-identity claim from index or default serial.
- Exact final lifecycle outcome: `ended`, `stopped`, `timeout`, `failed`, `cleanup_uncertain`, `interrupted` (or documented equivalents). Store actual child exit status if available and actual count of decoder records. Keep zero counts distinct from unknown.
- Relevant bounded diagnostics and parser issues with source (`stderr`, lifecycle, etc.). Do not classify the `-9` warning as a confirmed failed signal decode.
- Recorded source/tool metadata sufficient to interpret what this session means later; no invented SNR, RSSI, bandwidth or signal sightings.

### B. `observations`

- Stable observation ID and FK to session, one row per valid decoder JSON object.
- Actual raw JSON string as emitted, JSON object (or derived fields) for display, source kind, source line number, receipt timestamp, original decoder timestamp if reported, decoder-reported `model`, `protocol`, `id` and other keys when present, configured frequency, optional decoder-reported frequency/metrics kept separate.
- **Do not discard unknown keys** or assume optional values exist. Retain the original event evidence; do not reserialize it as if it were the original text.
- Enforce bounded record size and record-count policies without silently treating omitted records as saved. If a live UI delivery is capped, that must not silently cap persisted valid observations. If a storage limit is deliberately chosen, report data loss explicitly in the saved session.
- Duplicate event delivery must not create duplicate observations. Use stable `(session_id, line_number)` or another justified idempotency key, not a decoder model name.

### C. `discoveries` and evidence links

- A manually created, user-curated entry with stable ID, display title, optional note, creation/update times, classification state such as `unidentified`, `candidate`, or `user_labeled` (do **not** represent as algorithmic confidence).
- Explicit linking table between discoveries and **saved observations**; at least one valid saved observation is required to create a new discovery in Task 004.
- A discovery can be linked to multiple observations, and observations may be linked to multiple discoveries if the user explicitly chooses. No automatic model-based grouping. Do not imply a verified unique device identity.
- Provide a minimal user experience to create one from a saved observation and inspect its evidence. Editing notes/title is desirable if it remains small; avoid a generalized tagging/graph system.

### D. Diagnostics

Either a separate bounded `session_diagnostics` table or an explicit, bounded structured JSON column may be used. Include event order/timestamp/source, relevant messages, and an explicit truncation/retention indicator if some diagnostics are dropped. No unlimited raw stderr accumulation.

**Not required:** artifact file storage, satellite imagery schema, generic signal-species taxonomy, ML embeddings, signal fingerprinting, detailed RF measurements, or capture-file import UI.

## 4. Integrate persistence in the Rust lifecycle (critical)

- Do **not** persist only events seen by React. The authoritative source is the Rust supervisor / parser, because frontend navigation, reload, delivery caps, and channel failures must not silently lose real evidence.
- Persist session reservation/start metadata **before claiming that a live session will be recorded**. Establish sensible write ordering: session exists before its observations; observation write succeeds or the system explicitly reports that evidence was lost; terminal outcome is durably written before the Journal claims final success.
- **Never write decoder events to the database from untrusted frontend-provided JSON.** A frontend `create_discovery` command may refer only to existing persisted observation IDs; it cannot impersonate a live decoder record.
- Track completion states in a transactionally sound way. When the app restarts with a prior nonterminal session, mark it `interrupted` / `recovery_required` as appropriate rather than `completed`; do not pretend the OS child was reaped if that isn't proven. `cleanup_uncertain` is not a normal `completed` session.
- Database failure must not strand a live decoder, deadlock a UI command, or misrepresent evidence as saved. Prefer fail-closed behavior if the DB cannot open before Start; if it fails mid-run, ensure bounded safe stop/reaping and clear unsaved-evidence diagnostics. Do not claim successful persistence.
- Ensure a completed event and a Journal refresh cannot race ahead of the corresponding durable writes. Keep existing one-decoder-per-application ownership behavior.
- Preserve current explicit `rtl_433` argv and 433.92 MHz preset exactly. No engine or device-identity redesign.

## 5. Frontend: truthful Journal & Collection

- Journal loads from Rust/SQLite on app startup and when a session terminates; displays newest sessions first, useful empty/failure/zero-observation states, and allows opening a session to inspect stored observations and bounded diagnostics.
- Collection shows **curated discoveries**, not the mere presence of a decoder message. Provide a straightforward “Add to Collection” action from a persisted observation, with explicit user-provided title/annotation; inspect linked evidence after restart.
- Display source badges on stored records, e.g. `REAL DECODER / rtl_433`, while preserving the separate `SYNTHETIC DEMO` UI and no accidental blending. “Real decoder” means a decoder produced the JSON, not that a device identity was verified.
- Explain in UI if there is no database/backend connection (e.g. browser-only Vite preview); do not crash.
- **Minor cleanup from Task 003 source review:** the Explore “Startup elapsed” currently keeps increasing through listening and the elapsed-time refresh effect omits the current live state from its dependencies. Correct these with focused tests so startup duration freezes when `Started` arrives and timers stop updating after terminal state. Preserve the accurate listening elapsed counter.
- Update misleading P0/P1A-only README text and version/status UI to reflect P1C, without renaming or moving the application data directory.

## 6. Tests and acceptance gates (non-negotiable)

### Rust / storage unit + integration

1. Create fresh temporary DB, migrate, insert/query/reopen; migrations are idempotent and preserve data on reopen.
2. Full lifecycle: start -> zero JSON observations -> complete -> close/reopen -> Journal shows one correctly classified zero-observation session.
3. Valid mixed-schema JSON lines persist with byte-for-byte/raw-text evidence, unknown fields, nullable timestamps, and source provenance intact.
4. Duplicate event delivery/retries cannot duplicate an observation or linked evidence.
5. Normal/early stop, startup failure, timeout and cleanup-uncertain map to distinct persisted session outcomes.
6. Simulated crash/restart transforms incomplete historic sessions to honest interrupted state; never silently marks them completed.
7. Transaction/fault cases: locked DB, read-only filesystem, failed migration, duplicate IDs, missing FK; errors actionable and no fake success state.
8. A **fake `rtl_433` subprocess** exercises the actual backend storage write boundary, not just direct CRUD method calls, and yields durable observations without attaching SDR hardware.
9. Source/authorization: frontend cannot insert fake live evidence through a generic SQL command, and creating a discovery with an unknown observation ID fails.

### Frontend

10. Journal lists sessions across a simulated application reload; zero-decode session shows zero observations and accurate result.
11. Saved observation opens original JSON and its correct receiver/decoder/version/frequency evidence.
12. Collection can create/inspect an explicitly curated entry and render empty state when there are no discoveries; no automatic device identification from model.
13. Synthetic sample expedition remains separated; it cannot silently populate the persisted real Journal or Collection.
14. Startup/listening timers freeze correctly; failed backend/database reads show an actionable error.

### Manual validation

15. Start/stop a **real** `rtl_433` expedition when SDR hardware is free; confirm Journal contains an entry even at zero decodes. Quit and reopen the app to confirm persistence and readable diagnostics. **Do not require a device transmission or your new antenna.**
16. Exercise one deterministic fake-decoder observation in the temporary test database and verify it can be read after reopen. Do not present test data in the user's real collection as genuine RF evidence.

### Build/review

Run and report actual results for `npm run typecheck`, `npm test -- --run`, `npm run build`, `cargo check`, `cargo test`, `npm run tauri build`, and `git diff --check`. Verify staged diffs only if files are staged. Inspect new dependencies and license/build implications; do not do a whole-OS upgrade.

Report schema, migration strategy, exact database location/path resolution, write-order policy, sample count/discard rules, any actual receiver test, test outputs, risks, and Git status. Record unverified items. **Do not commit, push, create PRs, or start Task 005.**

## 7. Hard exclusions and later roadmap

- No changes to `rtl_433` receiver acquisition, frequency, gain, scanning presets, or process lifecycle except minimal persistence integration and bounded failure handling.
- No `rtl_433` file replay UI in this task; automated fake-decoder tests suffice.
- No SDR++ embedding or dependency. Remains an **optional external companion** and possible future limited interoperability path.
- No SatDump integration yet. It remains a **committed satellite processing backend**: artifact import first, then headless offline CLI, then validated live CLI processing. **Do not require an antenna for implementing offline stages.**
- No NOAA/FM demodulation, generic frequency dropdown, satellite pass tracking, native FFT/waterfall, Python, ML, LLM, network, telemetry, cloud services, or automated achievements.
- **Task 005 (after Task 004):** mode-first exploration profiles; start with 315 MHz and 433.92 MHz `rtl_433` presets. NOAA weather-radio voice, FM broadcast and satellite modes must use the correct decoding engines and arrive in their own milestones. Satellite live validation waits for suitable antenna/receiving conditions.
- No destructive DB reset/drop, no arbitrary file deletion, no writes outside the app data directory and temporary test data, and no automatic commit/push.

## 8. Sources to verify during implementation

- Tauri 2 path resolver: https://docs.rs/tauri/latest/tauri/path/struct.PathResolver.html
- Tauri 2 commands and state: https://v2.tauri.app/develop/calling-rust/
- `rusqlite` crate docs: https://docs.rs/rusqlite/latest/rusqlite/
- SQLite transactions, foreign keys and schema versioning: https://www.sqlite.org/lang_transaction.html , https://www.sqlite.org/pragma.html
- Existing `docs/PRODUCT_ROADMAP.md` and `docs/INTEGRATION_DECISIONS.md` are the product contract; update only implementation status, not the long-term architectural decisions.
