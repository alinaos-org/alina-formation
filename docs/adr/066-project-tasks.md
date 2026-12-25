# ADR 066 · Save local tasks independently of sends

**2026-12-23 · Accepted for the Linux preview · B14**

## Decision

A [saved task](../42-develop.md#save-and-resume-a-task) is an editable project brief. Persist the five written fields, one role and its selected tools on explicit save. An unfinished task may omit constraints or acceptance criteria. The compiler still requires all mandatory fields before disclosure. A task contains no automatic file attachment, quote, patch, model installation, confirmation, private follow-up, transfer buffer or execution permission. Plain text entered into the brief is saved as entered after trimming. The text checks reject known credential patterns and private paths. They cannot detect every secret.

[Schema 27](../../local/src/v27.sql) keeps a task ID, optimistic revision, canonical document and digest. A save has a unique request ID. A lost response cannot lead to a duplicate with that same ID, even after removal. Saving a copy starts an independent task. Only the latest document is editable. Old versions retain a receipt and linked runs preserve their exact transmitted inputs. This is separate from immutable team versions.

Opening a task for inspection leaves the current brief alone. Resuming restores the written fields and selected tools into a new review. Prior approvals expire. The chosen task reference stays out of the message and binds to the local review. Stale task references cannot authorize a new handoff. A role may change between runs on the same task. The reply list shows original runs across those revisions. Removing the task drops its associations while preserving conversations, decisions, billing records and replay protection. Ordinary conversation cleanup leaves the separately saved briefs intact. Removing a project requires removing its tasks and teams first.

## Alternatives and evidence

Automatic resumption of an approved request risks a duplicate action. Persisting full workspaces would retain private paths, stale evidence and unsaved clipboard replies. This design trades faster restoration for a smaller local record. A long task still needs fresh selection of supporting files and evidence after restart.

[Worker checks](../../scripts/check_tasks.py) exercise Unicode search, pagination, stale revisions, account separation from task contents, linked runs, removal and five invalid archives. [Desktop checks](../../scripts/check_tasks_ui.py) close a window after confirmation, restart, reject an unconfirmed request, group two fixture replies and test an independent copy and deletion. These checks use synthetic clients only.

The same migration exposes earlier triples and newer role snapshots through the original comparison read view. This keeps the scoring source and [history experiment](../37-history-windows.md) reproducible. The intermediate direct query change altered one recorded source hash. All nine simulated cases and their path hash matched. The final replay checks the original JSON without a hash exception.

## Revisit when

Revisit when work requires explicitly retained source references, shared editing, long-running delegated execution or restoration of earlier written drafts. Keep each permission separate from saved content.
