# Agent instructions — RF Pokédex

Read `docs/PRODUCT_ROADMAP.md`, `docs/INTEGRATION_DECISIONS.md`, and the active `tasks/TASK_*.md` before touching code. These are the project's accepted baseline; a task's scope governs implementation.

## Non-negotiable behavior

1. **Never invent RF facts.** Do not assume CLI flags, sample types, receiver capabilities, signal metrics, modulation, decoder fidelity, or SatDump formats. Verify official docs and actual local tool output. Report unresolved details; do not silently substitute a guess.
2. **Never label synthetic input as a real RF capture** or represent missing live evidence as success. Preserve source provenance in UI and data contracts.
3. **Stay within the active task.** No SatDump, SDR++, RF acquisition, Python, ML, database, accounts, networking or unrelated features in Task 001.
4. **One receiver owner per device.** Future live adapters must not race for a single RTL-SDR.
5. **Prefer fixtures and meaningful tests to mocked success paths.** Test malformed JSON, unknown keys, empty data and process failures in the milestones where relevant.
6. **Implement accessible, polished interfaces**, not a generic admin dashboard. State distinctions must be perceptible without relying on color alone.
7. **Use official Tauri 2 conventions and established Rust/TypeScript tooling.** Before adding packages, explain purpose and maintenance footprint. Do not use wildcard shell execution or arbitrary user-provided command strings.
8. **Local-first/no telemetry by default.** No AI inference provider, analytics, externally hosted resources or private capture uploads without explicit authorization.
9. **Do not commit, push, create PRs, merge or modify unrelated repositories** unless the user later explicitly authorizes the action.
10. **If blocked, stop with a precise blocker.** Do not turn a partial build or an untested feature into a completion claim.

## Required task report

Report: (a) files changed; (b) exact commands/tests executed and results; (c) what is implemented; (d) what is not implemented; (e) any RF/CLI claim and how verified; (f) risks and blockers; (g) requested next review. Explicitly separate fixture validation, real-hardware testing and speculative plans.

## Review gate

A task is ready for human review only after its bounded acceptance criteria have been checked. Human decides whether to commit or authorize the next milestone.
