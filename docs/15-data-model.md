# 15 · Local data model

**Develop · 2026-12-23.** [23](../local/src/v23.sql) stores immutable project team versions and links a reviewed role to an ordinary thread, prompt digest, optional prior turn and optional team revision. [24](../local/src/v24.sql) requires the original count of recipients. [25](../local/src/v25.sql) separates explicitly pasted replies by digest. A pasted exchange has no live route, local outbox or score. [26](../local/src/v26.sql) preserves file lineage, prompt and reply digests and column order in offline role comparisons. [27](../local/src/v27.sql) adds editable task briefs, version checks, save receipts and links to role runs. The `comparison_sources` view includes original triples and the new snapshots. [28](../local/src/v28.sql) binds a selected decision revision to a role handoff and keeps its local identity out of the message. [29](../local/src/v29.sql) keeps the order, original answer references and consistency hashes of [reply passages](adr/070-reply-passages.md). Reuse existing file-version links to withdraw derived chats. [Catalog checks](adr/068-archive-schema.md) compare the original and migrated archive with the expected definitions. [Migration checks](../scripts/check_develop_migration.py) open a version 22 subscription pair and test a collision during upgrade. With an explicitly selected prior writer, they also verify an old three-way comparison and independent rollback. [Archive checks](../local/src/develop/packet.rs) bind the packet, role and retained sources. Use the current worker for upgraded databases and keep an earlier verified backup separate for rollback.

**Phase 2 migrations · 2026-12-23.** [16](../local/src/v16.sql) attaches one set of metrics to an original turn. [17](../local/src/v17.sql) stores the order of subscription clients. [18](../local/src/v18.sql) links reviewed file selections to all local recipients. [19](../local/src/v19.sql) identifies serial requests, queue delays and eligible score observations. [20](../local/src/v20.sql) records the project chat position of current feedback without retaining former values. [21](../local/src/v21.sql) stores optional [decision details](adr/044-decision-details.md) with the saved revision. [22](../local/src/v22.sql) attaches one optional [confirmed route](adr/046-confirmed-routes.md) to the chosen original turn. The note is deleted with its metrics. It conveys no authority. The separate desktop [task priorities](adr/050-task-priorities.md) remain outside the database. [Archive validation](adr/051-archive-validation.md) checks structure and meaning before publishing a copy. These are forward migrations in the existing transaction. Test upgrades and restoration on copies. Older workers refuse newer schemas. Never point an old worker at a new profile to roll back.

**Follow-up migration · 2026-12-21.** [Schema 15](../local/src/v15.sql) references the exact live root turn and one request receipt per reply. The original comparison and each conversation have distinct history queries. A retry starts with empty follow-up histories. Search includes private exchanges. Deletion removes all replies with the comparison. [ADR 028](adr/028-independent-follow-ups.md) covers isolation and replay.

**Subscription migration · 2026-12-21.** [Schema 14](../local/src/v14.sql) adds a singleton policy with a revision and rotation cursor, per-provider daily limits and warning blocks, and UTC attempt counts keyed by provider and day. The [worker](../local/src/native.rs) commits a start and count together for each new native live attempt. A null dispatch field identifies historical or copied lanes. Only newly staged attempts enter [v2 replay](adr/027-subscription-scheduling.md#admission-and-accounting). Counts and warning blocks outlive conversations. They begin at migration, with no estimate for prior calls.

**Local migration · 2026-12-21.** [Schema 13](../local/src/v13.sql) stores local receipt hashes separately from per-turn payloads and source spans. [ADR 026](adr/026-local-foundation.md) defines the queue, start, settlement and deletion boundaries and how older backups migrate.

**Local implementation · 2026-12-17.** [Schema version 2](../local/src/v2.sql) migrates version 1 in a transaction, preserving identifiers and adding project ownership, persisted selection, branch ancestry and an optional second model. Each turn belongs to one lane. Deleting a thread cascades to its turns and clears the parent link on surviving branches. [Branch copies and search](adr/012-local-projects-compare.md) operate inside the current project. One worker holds the profile lock across validation and dispatch. A committed streaming row precedes the model request. Visible chunks commit before delivery. A subsequent owner marks abandoned streams interrupted and performs no automatic retry. The selected model and digest stay fixed per lane. See [ADR 011](adr/011-local-single.md). General receipts, a transactional outbox, profile keys, backups and separate house profiles remain future work.

**Decision migration · 2026-12-17.** [Schema 3](../local/src/v3.sql) adds one decision per thread, a monotonic revision, ordered references to exact completed-answer spans and an import marker. Project membership follows the source conversation. Deleting the chat cascades to the decision and its evidence. Removing a decision preserves the conversation. A mixed comparison copies one chosen local exchange and an imported answer. It retains no imported reasoning, account metadata or session ID. Existing copies and explicit exports are independent. See [ADR 013](adr/013-decisions-and-subscription-imports.md).

**Spending migration · 2026-12-17.** [Schema 4](../local/src/v4.sql) adds a profile policy with a shared revision, project limits and admission-day reservations in integer millionths of USD. Deletion removes project settings and preserves charges and unresolved holds under the original numeric ID. Policy and usage share the private conversation database. [Preview transactions](adr/014-comparison-limits.md) always roll back. Quota checks create no account record.

**Native source migration · 2026-12-17.** [Schema 5](../local/src/v5.sql) preserves existing manual Claude rows and adds a flag restricted to Claude imports. The worker reports native imports as `claude_code` and preserves this provenance on export. No session UUID, account identifier or external transcript file is copied into the database.

**Live runs · 2026-12-17.** [Schema 7](../local/src/v7.sql) adds ordered live routes for up to four providers with per-turn model labels and interruption details. The worker commits the routes and identical initial questions together. Live positions project onto A through D independently of the two local chat lanes. Restart never repeats a dispatch. Existing snapshot sources retain their original IDs. Live decisions cite their own turns. Deletion cascades to routes and evidence.

**Comparison migration · 2026-12-17.** [Schema 6](../local/src/v6.sql) adds three ordered source rows per [saved three-way comparison](adr/016-three-answer-comparisons.md). The worker maps positions 0 through 2 to A, B and C on read. Live chat lanes remain limited to 0 and 1. Each decision references immutable copied turns. Original chat and turn IDs identify lineage and survive deletion of the originals. The worker excludes these snapshots from future choices and blocks sending, importing and branching from them.

**Proposed logical schema.** Each profile has its own database, key namespace and blob directory outside all repositories. Use opaque IDs, UTC timestamps for history, monotonic deadlines while running, integer token counts and integer micro-units with currency and rounding rules. Sequence numbers determine order. Provider clocks do not.

```mermaid
erDiagram
  Project ||--o{ Thread : contains
  Thread ||--o{ Run : records
  Snapshot ||--o{ Run : grounds
  Run ||--|{ Attempt : schedules
  Attempt ||--o{ Event : emits
  Attempt ||--o{ Reservation : holds
  Attempt ||--o{ Approval : requests
  Attempt ||--o{ Artifact : produces
  Artifact ||--o{ Evidence : supports
  Decision ||--o{ Evidence : cites
  Snapshot ||--o{ SnapshotItem : orders
  Artifact ||--o{ SnapshotItem : contributes
  Project ||--o{ MemoryRevision : scopes
  WorkflowRevision ||--o{ Run : defines
```

| Aggregate | Essential fields and constraints |
|---|---|
| Project, thread, message | Project ID, name, sensitivity, root handle, policy revision. Thread points to parent message for forks. Message stores role, immutable content ref, lane, ordinal and source attempt. No automatic sharing between siblings. |
| Route revision | Provider, endpoint identity, credential handle, capability and price snapshot, fetched time and settings. Model aliases may drift. Record returned revision separately if available. |
| Definition | Formation and workflow IDs, immutable version, schema, canonical digest, author, parent and local binding set. Published revisions remain pinned to historical runs until deletion. |
| Snapshot and items | Project, policy, compiler version, ordered item IDs, digest, source revision, range, sensitivity, transformation, disclosure decision and per-route rendering digest. Unique ordinal per snapshot. |
| Run, step, attempt | Objective, mode, definition, snapshot, status, revision, deadline, parent attempt, generation, route, provider request ref, dispatch and stop times. Unique per step, iteration, lane and attempt number. |
| Receipt, event, outbox | Command ID plus input hash, receipt and result revision. Unique per-run sequence and event ID. Effect key unique per logical operation, state, lease owner, generation, deadline and retry time. |
| Budget policy | Owner, scope, period, reset zone, currency, limit, policy revision and authorized payers. Atomically check all applicable caps and link each hold to its original periods. |
| Usage and reservations | One ledger posting per unique source record or reconciliation key. Original units, method, rate revision, lower and upper estimate, currency, reserved, settled and disputed amounts. Adjust by compensating entry. |
| Approval | Action hash, actor, scope, policy revision, expiry, one-use nonce, decision, reason and consumption. Atomic consume with the matching dispatch intent. |
| Artifact and evidence | Immutable media type, length, local digest, trust, producer, blob ref. Evidence joins decision revision to source span, claim, stance and verification. Missing evidence stays marked missing. |
| Memory and index | Scope owner, revision, validity interval, supersedes, confidence, source, review state, expiry, embedding model and index version. Search results must pass live ACL and deletion checks. |
| Workspace | Lease, base commit, branch, path handle, sandbox profile, checkpoint, patch digest, target revision and integration state. Unique active writer per workspace. |

## Durability protocol

Use a single writer with foreign keys on, WAL on local storage and synchronous FULL for committed transitions. Batch streamed text on a bounded timer. Keep audit payloads structural and deletable content in separate records. Current-state rows are authoritative. Use an append-only operational journal within retention, with ordered snapshots for reconnect. Debug replay applies already-recorded observations without reissuing effects.

* Stage an artifact in the same filesystem, cap bytes, hash, flush, atomically rename and sync directory where supported. Then commit the reference. A crash before commit leaves an orphan for delayed collection. A missing or corrupt blob blocks downstream verification, even if the attempt says complete.
* At startup take the profile lock, verify migration/version compatibility, reconcile active leases and compare committed refs to pending writes. Sent with no final acknowledgement becomes uncertain. Never infer “unsent” from an empty text response. Check remote status when supported.
* Implement incremental schema migrations with checksums, a consistent pre-upgrade backup and restore test. Older binaries reject newer schemas. Backup via [SQLite backup API](https://www.sqlite.org/backup.html) and a retained manifest of referenced blobs, then verify hashes before release. Never copy only the main file from a live WAL database. [SQLite WAL](https://www.sqlite.org/wal.html) documents the shared files and checkpoint constraints. Sources accessed 2026-12-16.
* Purge first denies reads and new dispatch, invalidates queued snapshots and derived summaries, then removes unreferenced blobs, FTS rows, vectors and cached exports under app control. Track backup expiry and deletion tombstones across restore. Retain only permitted content-free facts. Warn about exported copies, provider retention and limitations of physical erasure on SSDs.

## Useful indexes and assertions

Index thread by project and last activity, event by run and sequence, outbox by status and due time, approval by scope and expiry, and evidence by artifact. Avoid indexing raw prompt text by default. Scope deduplication to a project so digest probes reveal nothing across houses.

A crash test should demonstrate that every accepted command has one receipt, every outbound request references an authorized attempt, every posted charge has a unique reconciliation key and every decision can resolve each citation or report its deletion. Fail writes safely on disk exhaustion. Stop new dispatch immediately if the journal cannot commit.

## Comparison notes in the native prototype

[Schema 10](../local/src/v10.sql) keeps one revision of working notes per saved comparison. Points reference completed turns by ID and half-open UTF-8 byte ranges. A shared monotonic clock assigns revisions to notes and decisions. An optional decision snapshot stores the approved notes and ranges. The decision's citations supply the underlying text. Deleting the comparison cascades to both. See [ADR 020](adr/020-consensus-workspace.md).

## Pending synthesis

[Schema 11](../local/src/v11.sql) adds one pending attempt per comparison. The reviewer references its turn in that comparison. A missing proposal after reopening means no answer was accepted. Never redispatch on read. Approval saves the reviewer reference on the decision and consumes the pending record atomically. The source answers stay unchanged. Deleting the comparison removes the pending review. See [ADR 021](adr/021-automatic-synthesis.md).
