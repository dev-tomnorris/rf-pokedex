# Task 007D-C1 — Global AI Research Assistant

**Status:** Implemented pending human acceptance on Omarchy.

## Scope

C1 adds a usable application-wide conversational assistant without research evidence context or agent tools. The panel persists across navigation and restart, and Rust owns all provider network calls.

## Implemented

- Global collapsible/resizable assistant panel and Settings destination.
- SQLite v15 tables for conversations, messages, provider metadata, generation status and nonsecret settings.
- Ollama endpoint validation, exact model discovery through `/api/tags`, connection testing and NDJSON streaming through `/api/chat`.
- OpenAI API-key storage through the OS credential store, model discovery, connection testing and Responses API SSE streaming.
- Explicit cancellation, pending/complete/canceled/failed message states, bounded context assembly and no automatic research-data transmission.
- Conservative model switching: no unload requests and no process termination.

## Security and privacy

OpenAI keys are never stored in SQLite, localStorage or logs. Rust retrieves them only when a provider request needs them. Provider errors are normalized to avoid echoing credentials. The UI renders model output as text, not HTML. Remote Ollama HTTP endpoints should be protected with HTTPS or a trusted private network.

## Acceptance boundary

Automated tests use deterministic frontend/native fixtures and do not require paid API calls. Human acceptance must configure a real Ollama installation, discover the exact installed Qwen3 Coder Next identifier, stream a response, cancel a generation, restart the app, then separately test OpenAI with valid credentials if available. C2 evidence context, citations, research tools and autonomous workflows are explicitly deferred.
