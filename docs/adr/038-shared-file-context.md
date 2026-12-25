# ADR 038 · Shared file context and removal

**2026-12-22 · Accepted for local Linux comparisons · B10, B13**

## Decision

Extend the [single local preview](026-local-foundation.md) to accept up to four UTF-8 files or line ranges. A new local pair or a send to **Both** shares the question and the selected bytes. Build each request with its own completed history. Show both full Ollama requests, model digests, selected lines, whole-file hashes and omitted bytes before consent. Neither request is sent on preview. Keep this feature local. Choosing a private lane, a saved comparison or an import disables the shared picker.

Reopen each input on confirmation. Check its identity, contents, ranges, order, question, histories, project, selected models and the database removal counter. Reject a changed selection. Preflight both local models and stage both requests under one receipt before either starts. An interruption during streaming can still produce different outcomes. Explicit retries reuse saved text without silently reopening a file. Classify new observations from the question before adding file contents.

[Migration 18](../../local/src/v18.sql) records the whole-file SHA-256 and one-based inclusive line range for each direct selection. Do not retain the path. Existing selections with stored hashes are backfilled. Preserve a conservative file link on new branches, imported copies and saved three-way comparisons, including through multiple generations. Use the same rule for ancestors still connected during migration.

Extend [manual history cleanup](036-cleanup-and-diagnostics.md) with an explicit preview for the selected file version. Include every linked chat in the active project, even if a different range was selected or a copy had another name. Count whole chats, including their other turns, ratings and decisions. Confirm with the matching count. Removing a link increments a profile-wide revision that invalidates older file previews, even for a new conversation. Keep the original file and unrelated projects. Age-based removal skips linked history. A new selection requires a fresh preview.

## Alternatives and consequences

Renames break path-based records and can leak local directories. Text matching misses paraphrases and can flag unrelated work. Tracing every generated sentence back to inputs would imply more certainty than the application has. File-level inheritance can include an earlier branch or a different lane that did not use the file. Show this risk before removal. Invalidate outstanding previews conservatively even when their file was unrelated.

This is removal of retained application history. It cannot recall provider copies, manual pastes, exports, old backups, different file versions or copies disconnected before migration. Another project can hold the same bytes. A whole-file hash can reveal whether someone already has the file. Keep file links out of ordinary exports. A database restore can bring back older history.

## Evidence and reversal

[Headless checks](../../scripts/check_shared_sources.py) exercise two exact payloads, an unavailable second model, rollback during the second insertion, private follow-ups, backup and restore, a schema 17 migration, inherited links after parent deletion and stale approval. [Wayland checks](../../scripts/check_shared_sources_ui.py) exercise the paired picker and removal. Revisit coarse inheritance if legitimate work is frequently swept into the preview. Suspend the feature if a stale preview can submit requests, a linked local copy survives confirmation or a different project changes.
