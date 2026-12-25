# ADR 011 · A local conversation worker for GPUI

**2026-12-17 · Experimental Phase 1 implementation.** The broader [engine](001-engine.md), [persistence](003-persistence.md) and [access](004-access.md) proposals remain open.

## Decision

Keep **Local chats** separate from the synthetic examples. The packaged GPUI host starts a headless Rust worker for one [versioned command](../../local/protocol.rs) at a time. The worker owns the SQLite writer lease and the Ollama connection. A list or reopen command needs only the database. Discovery is explicit. Only Send can submit text. There is no credential store, remote fallback or model download in this path.

One personal profile stores conversations, ordered prompt/answer pairs, turn state, timing and token counts when available, and the chosen name and digest. It commits a streaming turn before dispatch and saves visible chunks before showing them. The next writer marks abandoned streams interrupted. No operation resends an unfinished turn. Follow-ups include complete pairs in order and the new prompt. Interrupted and length-limited pairs remain visible locally. A changed digest requires a new chat.

## Alternatives and consequences

* In-process HTTP and SQLite would reduce startup overhead. A separate process gives the GUI a way to close a stalled client, keeps the toolkit independent of the transport and lets the CLI exercise identical requests. The cost is one launch per operation. The profile is unavailable to another writer during generation.
* A resident supervisor would support queued work and more than one request. Defer it until B03 establishes ownership and recovery. A killed client cannot certify the daemon stopped computing.
* A text log would make history easy to inspect. SQLite transactions keep prompt, thread and state consistent across process loss. The database is plain text at rest. File permissions and logical deletion do not provide encryption or forensic erasure.

## Evidence and reversal

Use the [worker tests](../../scripts/check_local.py), [desktop restart test](../../scripts/check_local_ui.py) and [local route checks](../10-model-provider-integrations.md#ollama-on-a-trusted-local-machine). See [current results and limits](../../PROJECT_STATUS.md). This slice uses a trusted loopback daemon with explicit cloud disablement. A network namespace can independently enforce isolation during qualification. The normal desktop does not sandbox a user-managed daemon.

Replace this process model if bounded shutdown, concurrency, large histories or recovery fail their [quality requirements](../06-nonfunctional-requirements.md). Preserve the data migration path and typed boundary. Do not extend this worker to paid dispatch without receipts, deduplication, authorization and reconciliation.
