# ADR 026 · Local request recovery and text selection

**Accepted for Linux local Single and local pairs · 2026-12-21.** This implements the local part of [ADR 003](003-persistence.md) in the headless worker. The [T3 decision](025-t3-extension.md) stands. Native subscription calls, metered providers, remote workers and long-running workflows need separate qualification.

## Decision

A child process owns one operation and an exclusive profile lease. GPUI starts it with only HOME, PATH and XDG_DATA_HOME inherited. The three native client profiles have [fixed handles](../../local/src/store.rs). The worker has no general API key input. The only destination for file selection is the existing cloud-disabled loopback Ollama adapter. The worker never interprets file contents as operations.

[Protocol v2](../../local/protocol.rs) wraps local send, compare, edited fork and confirmed source sends with a caller-generated request ID. An ID is 16–64 ASCII letters, digits, underscores or hyphens. GPUI supplies 128 bits from the OS for each explicit action. The worker rejects other v2 commands, unsupported versions and ID reuse with a different typed command. The same request returns its original thread and recorded lane states without contacting Ollama. Clients must keep the ID and exact command to query an uncertain attempt. Legacy v1 sends get internal IDs and cannot deduplicate resubmissions across calls. Read, administration, native comparison and review commands remain v1.

[Schema 13](../../local/src/v13.sql) commits the command digest, receipt, turns, per-lane dispatch intent, exact JSON payload bytes and optional file digest and line range in one SQLite transaction. Each lane checks its staged bytes and commits a start marker before calling Ollama. A trigger settles the intent atomically with the turn. Text deltas commit before display.

| Last durable state | On next open | Permitted next step |
|---|---|---|
| Transaction rolled back | No turn or dispatch | Start a new request |
| Queued | Interrupted, unsent | Inspect or explicitly retry |
| Started, with or without text | Interrupted, uncertain | Inspect partial text and daemon state |
| Complete or length limit | Preserve answer and usage | Include only complete pairs in later context |
| Deleted | Remove payload and turn, keep request ID, hash and time | Return a receipt with no thread |

No automatic resend occurs. A retry starts a new branch from history before the selected turn and uses the saved prompt. It never reads the file again. A copied branch, a comparison and a backup can retain independent copies. A body hash can be correlated with a known command. The receipt is private metadata.

## Preview and stop

[Selection](../../local/src/snapshot.rs) accepts one absolute path up to 1 MiB, with an optional inclusive one-based line range. The whole file must be UTF-8 without NUL. Final-component symlinks, multiple hard links, special files, the Formation profile and certain credential directories are refused. These checks cannot identify secrets inside arbitrary documents. Preview is offline. The proof covers the selection, file identity, full-file SHA-256, excluded turn IDs and payload. Confirmation recomputes it before route admission. Only the frozen text can reach the model. The 6,144-byte context budget rejects overflow. It never silently truncates a selection. The path stays outside the database and model request unless typed into the message itself.

Stop flags bypass the bounded delta queue. The UI yields after 64 events and supervises Stop all with a three-second deadline. A second Stop all requests immediate termination. A killed worker can leave interrupted data until the next open. Neither a signal nor worker exit confirms daemon shutdown or final provider usage.

## Alternatives and limits

A durable always-running service would add lifecycle and upgrade work. A loose blob directory would add a second crash boundary for a few KiB. The worker therefore keeps these small payloads in SQLite. The choice duplicates some historical text. Revisit when file sizes or concurrent operations require content-addressed storage, when repeated copies dominate disk usage, or before adding paid retries, delegated approvals or a second machine.

The [backup command](../../local/src/backup.rs) copies through SQLite, upgrades the staged copy, checks integrity and foreign keys, then publishes it without replacing an existing file. Only restore trusted copies into a fresh profile. Snapshots are plaintext. An older copy can reintroduce deleted material and older policy values. Account directories, model files and exported documents are outside its scope.

## Evidence

[Failure injection](../../scripts/check_foundation.py) covers rollback, loss of stdout before dispatch, termination before first text and after a delta, writer exclusion, replay, deletion and migration from schema 1. [Recovery and stop tests](../../scripts/check_recovery.py) exercise large histories and backpressure. [Native walkthrough](../../scripts/check_snapshot_ui.py) checks the confirmed span and retries from saved bytes after source removal. See [qualification results](../27-foundation.md).
