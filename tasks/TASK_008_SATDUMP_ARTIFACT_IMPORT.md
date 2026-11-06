# RF Pokédex — Task 008: SatDump Evidence Import

**Status:** Implemented and human-accepted. This task imports existing SatDump output directories only; it does not start SatDump, acquire RF, or decode frames.

## Delivered contract

- Laboratory offers a user-initiated directory picker with explicit provenance labels for user-captured output, external reference output, and synthetic test fixtures.
- The Rust importer recursively inventories at most 256 regular files and 64 MiB, skips symlinks, preserves canonical directory/relative/source paths and SHA-256 digests, and never modifies source files.
- `dataset.json` and `telemetry.json` are bounded JSON metadata. `product.cbor` is parsed as CBOR and recognized only when SatDump `type` and `instrument` fields are present.
- `.cadu` is recorded as frame-byte evidence: zero bytes are explicitly empty and nonzero bytes remain unparsed. Neither is a successful frame recovery claim.
- Candidate image files are inventoried, but are not rendered. Unsupported and malformed files remain visible with a reason. Missing originals are detected when the catalog reloads.
- The deterministic import identity uses relative paths and file content hashes. Repeating an import does not duplicate rows.
- SQLite schema v18 adds `satdump_imports` and `satdump_files`; existing records are preserved.

## Verified format scope

Official SatDump source inspection verified that products are saved as `product.cbor`, with `instrument` and `type` written into the CBOR map. Official CLI documentation describes pipeline output as a caller-selected output directory. This task does not claim a universal plugin-specific directory schema.

No authentic SatDump directory was available in the implementation workspace; the later Omarchy acceptance used the authentic directory described below. Automated tests use clearly synthetic fixtures and do not establish Meteor reception or imagery.

## Human acceptance record

On Omarchy, the user imported an authentic SatDump Meteor M2-x output directory from October 30, 2026. Four files were recognized and inventoried. `dataset.json`, `telemetry.json`, and `product.cbor` metadata were recognized correctly. The empty `.cadu` file was correctly identified as providing no evidence of recovered frames. No successful satellite decode or imagery was claimed. Repeating the import did not duplicate evidence, and the imported record remained available after restarting RF Pokédex. No SatDump process or SDR acquisition was started.

The accepted session did not test moving or deleting a source file. Missing/moved-file detection remains covered by automated Rust tests and is not a human acceptance claim. Minor UI usability improvements are deferred by decision.

## Acceptance steps on Omarchy

1. Run `npm run tauri dev`.
2. Open **Laboratory → Import an output directory**.
3. Select a real user-owned SatDump output directory and choose **User-captured SatDump output**.
4. Confirm the directory is unchanged and the catalog shows paths, statuses, sizes and hashes.
5. Import the same directory again and confirm the count remains one.
6. Review `.cadu`: zero-byte output must read empty, not decoded; nonzero output must say frame parsing is unavailable.
7. Reopen the app and confirm persistence. Moving a source file for missing-file handling is optional and was not part of the accepted session.
8. If a real `product.cbor` has `type=image`, verify only metadata recognition, not successful reception or usable imagery.

## Deferred

Frame/packet decoding, SatDump pipeline execution, pass planning, richer telemetry interpretation, image rendering, product quality assessment, satellite identity inference, and live hardware remain future work.
