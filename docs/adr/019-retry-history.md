# 019 · Saved retry history and client cleanup

**Experimental · 2026-12-18 · B09–B12 and B15**

## Decision

Extend [single-provider retry](018-live-retry.md) with a persistent comparison family and an attempt number per provider. The copied turn ID identifies one answer across reviews. New attempts use the next number after the highest surviving attempt for that provider. Show the existing creation time in local time, state and recorded duration when available. A linked comparison remains an independent decision workspace.

[Schema 9](../../local/src/v9.sql) follows saved parent links during upgrade. For the early retry experiment, a reply predating its child chat with identical parent prompt, text, provider, model and timings can recover missing source IDs. Never join unrelated chats by question text. A surviving copy can supply an answer after the source chat is deleted. Deleting the last copy removes that answer from history. An already deleted parent can leave older comparisons disconnected.

The [worker](../../local/src/attempts.rs) returns metadata with the selected live chat. It loads just the two selected bodies for a comparison after checking the active project, family, provider, order and question. No inference or writes to answers and decisions are needed. The [desktop](../../desktop/gpui/src/attempts.rs) highlights Unicode word and punctuation changes. Bound the alignment table to one million cells. For larger changes, highlight a single block between the common start and end.

## Evidence and alternatives

The [interruption trial](../../PROJECT_STATUS.md#live-interruption-and-retry--2026-12-17) left temporary Gemini files when the last active client stopped. Reproduced with a [synthetic client](../../scripts/check_live.py). The worker now disconnects the update queue and joins native threads before final history, allowing client teardown and temporary file cleanup. After a forced exit, the next Linux database open checks for a dead process, a matching private workspace and the exact generated text definition. Never recursively delete a workspace. Local cleanup does not confirm remote cancellation or billing.

Following only the parent link would lose other branches and skip history after deletion. Duplicating every response in a separate archive would make deleting a chat misleading. Removing every similarly named file could damage an unrelated profile.

## Consequences and reversal

Older unlinked or ambiguous attempts may remain separate. A reused process ID, changed definition, uncertain ownership or missing matching directory can prevent recovery. Revisit the storage layout if very large histories make chat loading slow. Replace the temporary profile if the native client offers a verified per-session text-only interface.
