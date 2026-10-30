# RF Pokédex — Task 004B: Curated Discovery Collection

**Not authorized until Task 004A is reviewed and committed.** Read the full companion `TASK_004_SQLITE_FIELD_JOURNAL.md` for the eventual data contract.

## Outcome

Collection becomes a durable gallery of **user-curated entries backed by persisted real `rtl_433` observations**; there are no automatically inferred physical-device identities. Entries survive app restarts, with linkable raw evidence and optional notes.

## Scope

- Add versioned migration(s) for `discoveries` and `discovery_observation_links`, with FK to existing saved observations and stable discovery IDs.
- Curate by explicit user action from a saved real observation; require a valid existing observation ID. Allow concise title, note, and one of `unidentified`/`candidate`/`user_labeled` as an **evidence label**, not probabilistic confidence.
- Link more than one observation when the user explicitly requests it; allow an observation to support multiple discoveries without auto-grouping.
- No frontend SQL, arbitrary raw live-observation inserts, implicit grouping by `model`, `protocol` or `id` or fabricated real RF specimens.
- Collection list/detail and associated evidence; good empty and error states; clear source badges; protect synthetic sample Collection flow from getting mixed into genuine entries.
- Test migrate older Task 004A DB without data loss, valid/invalid evidence IDs, duplicate links, read-after-restart, note editing if included, unknown JSON fields and provenance display.
- Tests and builds as in Task 004A; no dependence on active SDR hardware. Do not introduce new signal classification algorithms.

## Stop gate

Report schema/data migration, all actual test and build outcomes, changed files and Git status. Stop without commit/push/PR or Task 005.
