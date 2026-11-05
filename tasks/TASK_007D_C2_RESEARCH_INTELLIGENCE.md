# Task 007D-C2 — Research Intelligence & Read-Only Tools

**Status:** Implemented pending human acceptance on Omarchy.

## Difference from C1

C1 is a persistent conversational assistant. It sends only the current message and bounded conversation history. C2 adds deliberate, per-request sharing of bounded SQLite research projections. The assistant is still not a measurement authority, RF decoder, experiment runner, or record editor.

## Implemented

- A Rust-owned `research_context` service projects existing investigation, evidence, experiment, Journal, Laboratory, survey, and Collection records without duplicating storage ownership.
- Context is bounded to eight result records and 32,000 encoded characters. Raw I/Q arrays and large artifacts are never included.
- Records carry stable `source_type:source_id` citation IDs and authority labels for instrument-derived evidence, user-authored notes/plans, deterministic summaries, and unavailable records.
- A small allowlisted read-only registry exposes `find_investigations`, `read_investigation`, `find_evidence`, `read_evidence`, and `list_collection`. Inputs reject unknown fields, counts are capped, arbitrary SQL/filesystem/process/receiver access is absent, and citations resolve against existing available records.
- The assistant panel shows the current screen/record context, allows exclusion of that context, offers bounded-source inspection, and shows navigable source records where the existing application has a supported destination.
- Local Ollama research sharing is opt-in at the UI request boundary and cloud research sharing is disabled by default. The provider prompt contains scientific safeguards and the available read-only tool contract; deterministic Rust retrieval remains the fallback for models without tool calling.

## Acceptance boundary

Automated tests cover frontend lifecycle regressions and Rust-side registry validation when Cargo is available. Human acceptance must configure the exact installed Ollama model, enable bounded sharing, inspect sources, and ask about the existing `Activity near 97.7 MHz` investigation. Acceptance must verify that saturation/quality warnings, relative prominence limitations, user listening notes, valid source IDs, and uncertainty remain visible. No transmitter identity may be inferred.

Deferred: autonomous tool-call loops, experiment execution, receiver control, record writes, raw-sample analysis by an LLM, cloud context authorization UX beyond the per-request control, and any new DSP or identity inference.
