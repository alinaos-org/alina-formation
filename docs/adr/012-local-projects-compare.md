# ADR 012 · Local projects, branches and two-model comparison

**2026-12-17 · Experimental · Extends [ADR 011](011-local-single.md).** Matt requested durable projects, conversation search, editing, branching and real comparison in the native desktop. This is an early local implementation of parts of B08 and B10. Account routes remain disabled.

## Decision

Use [schema 2](../../local/src/v2.sql) in the existing personal database. Migrate old chats to Personal in one transaction and retain thread and turn identifiers. Remember the selected project. Resolve reads and writes against it and reject stale conversation references. Projects organize a personal profile. They are unsuitable for mixing houses or isolating clients. Only empty additional projects can be deleted.

Search the selected project's titles, prompts and answers using lowercase substring matching. Return matching conversations and a short excerpt when a message matched instead of the title. This scan avoids maintaining a second copy of searchable text. Large histories will need profiling.

A branch owns its own copy of the chosen model's completed turns through a selected reply. Editing copies only the completed prefix before the chosen prompt, then submits the revision to that model. Preserve the source. Link to it until deletion. Removing the original does not erase any branch copies. The user can rename each conversation independently.

A comparison stores two distinct model names and digests. Prepare both inputs and verify both models before committing either pending turn. The initial question is identical. Later common prompts append to separate histories, which can differ through answers and private follow-ups. Each request streams independently into a bounded channel. A single writer persists each visible chunk before delivery. Ollama controls scheduling and can queue requests. Token counts and durations come from the daemon. Time on the device can differ.

Stop for one model marks that local turn interrupted and ignores further output from it. Its client observes cancellation on the next output or exits with the worker. Stopping all closes the worker. Neither method confirms daemon shutdown. A failed stream leaves a successful sibling usable. No request is automatically retried. An operator can edit or resend on a new branch.

## Alternatives, evidence and reversal

* Shared immutable ancestry saves space but complicates independent deletion. Snapshot copies fit short text sessions. Revisit if copying dominates storage or retention requires a purge across branches.
* A separate search index offers ranked results. Defer it until measured search latency warrants the migration and purge work.
* Serial dispatch saves peak memory on constrained machines. Start both requests and let the daemon schedule them. Revisit with measured contention, long histories, missed cancellation targets or a scheduling requirement. Retain independent histories and outcomes.
* [Contract checks](../../scripts/check_projects.py) inspect exact requests and exercise denial, partial failure, cancellation and restart. [Desktop checks](../../scripts/check_local_ui.py) verify saved state through GPUI. See [recorded results](../../PROJECT_STATUS.md) for live CPU evidence. This trial does not qualify remote routes, spending, general supervisor recovery, encrypted profiles or release performance.
