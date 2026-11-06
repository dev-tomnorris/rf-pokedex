# Task 007D-C3 — Agentic Research Operations

**Status:** Implemented and human-accepted on Omarchy.

This milestone adds one bounded workflow to the C1/C2 assistant: model-directed
read-only research tools, a reviewable native I/Q proposal, and a single-use
Rust approval token for the existing supervised capture path. The model never
controls hardware, writes conclusions, retries acquisition, or infers identity.

Rust validates the investigation, receiver serial, verified 1.024 MS/s `cu8`
rate, 1/5/10 second duration, frequency safety limit and current receiver
identity before approval. Genuine completed output remains a verified
Laboratory record; stopped and failed attempts remain truthful Journal
outcomes. Human acceptance must use the genuine 97.7 MHz investigation with a
configured Ollama model and separately review any hardware run.

Invalid model proposals are returned to the bounded tool loop as structured
validation errors; they do not emit an approval card or create an approval
token. The model must retrieve persisted investigation IDs and current receiver
serials through the read-only research tools. Proposal cards are in-memory UI
state: they are cleared on a new, failed, canceled, or switched assistant turn
and disappear on application restart; persisted conversations do not recover a
pending proposal.

## Acceptance Record

Qwen3 Coder Next retrieved genuine investigation and receiver records, produced
an actionable proposal, and passed Rust validation before the approval card was
shown. Explicit human approval started the supervised native RTL-SDR path. The
capture completed naturally at 97,755,000 Hz, 1,024,000 samples/second, for 10
seconds on receiver serial `00000001`. The resulting 20,480,000-byte recording
was persisted and displayed in Laboratory with authentic spectrum and waterfall
evidence; Journal recorded natural completion. Extensive sample saturation was
observed and remains a data-quality warning, not a software failure. Pending
proposal-card restart persistence was not separately verified in this acceptance
session and is intentionally not claimed.
