# Task 005 — Guided Wireless-Sensor Exploration Profiles

**Status:** Proposed next bounded OpenCode task. **Prerequisite:** Task 004B committed and clean reviewed baseline. **Do not commit/push without human authorization.**

## Why this task exists

RF Pokédex is a **guided + manual + laboratory** discovery platform, not just a single fixed `rtl_433` experiment. This task makes the first guided-mode selection real while preserving transparent advanced settings and evidence. It does **not** create generic multi-engine orchestration or claim it surveys every RF frequency.

Read first: `AGENTS.md`, `docs/PRODUCT_ROADMAP.md`, `docs/USER_GUIDE.md`, `docs/TECHNOLOGY_AND_INTEGRATIONS.md`, `docs/ML_AI_RESEARCH_PLAN.md`, `docs/RF_GLOSSARY.md`, `docs/INTEGRATION_DECISIONS.md`, current `README.md`, all active Rust/React decoder/storage/profile code, and installed `rtl_433` 25.12 help/docs. Verify all assumptions against installed software and current source before coding.

## Product goal / first-session story

1. User opens **Explore** and sees a discovery goal **Wireless Sensors**. NOAA Weather Radio, FM, Satellites and Unknown Signals can appear as **planned/disabled or informational**, never functional placeholders suggesting they scan anything.
2. User selects a receiver and one **listening plan**:
   - **433.92 MHz — Fixed** (preserve previous default behavior).
   - **315 MHz — Fixed** (alternate recognized sensor frequency; successful decode not guaranteed).
   - **315 + 433.92 MHz — Sequential hop** (optional bounded subfeature, only if verified with installed `rtl_433 -f ... -H ...` behavior). Clearly state that frequency B is **not** being watched while tuned to A.
3. User sees **advanced/technical details**: actual selected receiver and identity quality, engine/version, fixed/hopping mode, frequency or list, dwell if hopping, duration and supported effective settings. Advanced users can adjust **bounded validated** controls only (for example duration and hopping dwell). Do not add a misleading unrestricted frequency input unless ranges and engine capability are verified and included in focused tests.
4. Rust builds and validates the effective decoder plan; UI may preview it but cannot invent/override a separate execution plan. Start/Stop and abort/cleanup use Task 003's proven supervisor.
5. Journal saves **requested profile and effective engine configuration** for each session, including manually stopped/empty sessions and the full list of frequencies scheduled. If exact actual tune timestamps are unavailable, distinguish **configured schedule** from **measured time-on-frequency**; do not claim continuous coverage or fabricated tuning events.
6. Existing sample demo, Journal, Collection and receiver identity safeguards remain unchanged. Real discoveries still require genuine decoded saved observations.

## Scope — implementation

### Typed profile/config contract

- Define small stable identifiers, e.g. `wireless_433_fixed`, `wireless_315_fixed`, `wireless_315_433_hop`. All map to engine `rtl_433`; no generic engine registry is necessary now.
- Backend-owned validated execution configuration: engine, profile ID/version, receiver selection snapshot, frequency array in integer Hz, hopping flag/dwell seconds when applicable, duration seconds, decoder version and supported optional settings.
- Strictly validate ranges and reject unsupported/ambiguous profiles; avoid raw free-form CLI argument injection.
- Ensure a fixed-frequency plan does not accidentally reuse a `-H` or additional `-f`; verify `rtl_433`'s left-to-right option semantics.
- Make configuration visible in UI **before** start and available from saved Journal afterward.
- Specify whether a future developer can add NOAA NFM, FM WFM and SatDump profiles using an engine-specific adapter without rewriting Journal evidence storage. Document one narrow interface seam; do **not** implement those engines.

### UI behavior

- Replace today's hardcoded 433.92 block with a coherent **Discover → Wireless Sensors → Receiver/Listening Plan → Advanced Details → Start** interaction, preserving current dark visual identity.
- Clearly label fixed listening vs sequential hopping and the time-on-frequency limitation; no “automatic identify all nearby devices” claim.
- Show effective settings from backend/typed plan rather than different front-end constants. Show “not implemented” for other goals without dead interactive buttons.
- During a session, disable changing receiver/profile settings until cleanup is proven complete; prevent race conditions by retaining current ownership logic.
- Maintain readable text, keyboard navigation, error/empty states and truthful `No decodes` outcome.

### Journal and storage

- Add a tested, non-destructive SQLite migration if needed to persist profile ID/version and **effective settings** (including frequency list, dwell and duration). Preserve existing schema v2 data and default provenance for historical fixed-433.92 sessions without rewriting their original records.
- Store sufficient fields to reconstruct the plan used. A fixed plan's single configured frequency and a hopping plan's configured list must not be collapsed to an arbitrary first frequency.
- Per-event decoder-reported frequency, if present, must be preserved as *reported data*; do not assign a per-event frequency merely because the run was hopping.
- Keep raw observations and existing source attribution intact. Never insert demo observations into real tables.
- Preserve persistence failures and outcome/cleanup distinctions established in Tasks 003–004.

### Hardware and driver safety

- Keep unique-current-scan receiver serial revalidation and no device-index fallback for acquisition.
- One managed child process per receiver; no simultaneous SatDump/SDR++ use. Stop/timeout/SIGINT/escalation/reaping and cleanup-uncertain behavior remain correct.
- No EEPROM modification, auto-killing external SDR apps, system-wide upgrade or new cloud dependency.
- Both 315 MHz and 433.92 MHz may receive *zero* supported messages; a successful deterministic lifecycle is not proof of real decoding.

## Out of scope

- No generic spectrum sweep; no native FFT/waterfall/I/Q capture; no scanning the entire RF spectrum.
- No NOAA/FM demodulation/audio; `rtl_433` must not be used as a substitute NFM/WFM receiver.
- No SatDump control, satellite tracking or imagery.
- No Python sidecar, ML, LLM, auto device identity inference or external network requests.
- No large cross-module architecture rewrite, new message bus, or background scanning daemon.
- No early Task 006 implementation.

## Acceptance tests and verification

### Rust/process tests (deterministic)

1. Fixed 433.92 profile produces exactly the expected validated `rtl_433` CLI options and preserves Task 003 behavior.
2. Fixed 315 profile produces 315 MHz only; no accidental extra frequency or config-file defaults.
3. Hop profile includes both frequencies and verified `-H` interval; tests explicitly confirm the stored plan does **not** imply continuous observation of both.
4. Invalid IDs, negative/zero/huge duration/dwell, duplicate frequencies, unsupported options, and missing/ambiguous receiver identity fail before subprocess spawn.
5. Start, stop during preparation, stop during run, natural end, timeout, child failure and cleanup uncertainty preserve process semantics under each plan.
6. Tauri IPC/Channel payloads serialize correctly to TypeScript-camelCase and retain matching run IDs and plan IDs; events cannot cross runs.
7. Database migration from a populated schema v2 is non-destructive; save/reopen fixed/hop configured plan, zero events, diagnostics and outcomes; historical records remain readable.
8. Finalization/read errors never falsely report saved success.

### Frontend tests

1. Guided goal and fixed/hopping option selection, clear coverage limitation text and technical detail display.
2. Backend-selected/effective plan preview is visible and matches plan used; no drift from UI constants.
3. Buttons/settings locked during a managed session, keyboard accessible and restored after terminal cleanup.
4. Unsupported goals are clearly planned; no deceptive interactive scanning buttons.
5. Saved Journal shows the correct profile, mode, frequency list and dwell; existing sessions still work.
6. Synthetic Sample Gallery stays separate from real collection and counts.

### Build/run checks

- `npm run typecheck`, `npm test -- --run`, `npm run build`.
- `cargo fmt --manifest-path src-tauri/Cargo.toml --check`, `cargo check --manifest-path src-tauri/Cargo.toml`, `cargo test --manifest-path src-tauri/Cargo.toml`.
- `npm run tauri build`, `git diff --check` (plus staged diff check at commit time).
- Confirm installed `rtl_433 -V`, `-f`, `-H`, `-d`, `-F` option behavior using no-acquisition help/version invocations; document actual strings/versions.
- If hardware is safe and available, smoke-test one 315 MHz fixed expedition and optionally a hopping expedition; report zero decodes accurately. No need to produce a real device decode for acceptance.

## Finish and report

Report changed files, schema migration strategy, exact plan/CLI behavior, screenshots or UI evidence, actual test results, hardware observations separately from fixtures, limits/assumptions, and Git status.

**Stop without commit, push or Task 006.** Human review determines fixes and approval.
