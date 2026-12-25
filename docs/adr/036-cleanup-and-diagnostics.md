# ADR 036 · Deliberate cleanup and local diagnostics

**2026-12-22 · Accepted for Phase 2 on Linux · B13, F09**

## Decision

Keep cleanup separate from diagnostic inspection. Run no periodic deletion jobs. Extend the [local foundation](026-local-foundation.md) with a transactional preview and an explicit second action. The owner chooses a scope in the active project, sees the counts and up to six titles, types the exact phrase and confirms. The preview expires after five minutes. Recompute a digest of the project name, scope, cutoff, affected rows and their related decision data under the write transaction. Reject a mismatch. This protects against stale confirmation. The ticket does not authenticate a caller with access to the profile.

* **Ratings only** removes preferences, increments their revisions and retains original answers.
* **Older than 30, 90 or 365 days** removes settled, unlinked conversations with no recent turns. Preserve imports, interruptions, reviews, working notes, citations, decisions, branches and rated chats.
* **All history** removes all chats and their dependent records in this project. Keep the project, subscription controls, usage ledger, limits and replay protections.

Attempt a WAL checkpoint after commit and report a deferred checkpoint separately. Existing exports, backups and provider copies remain. Restoring an earlier backup can restore deleted history. Disk erasure is outside this guarantee.

Provide a separate explicit local `--support` command. It opens the database read-only and emits a versioned JSON summary with package and platform identifiers, database condition, expected schema and aggregate counts. Do not include messages, paths, provider identities, model names, logs, environment values, project names, client homes or credentials. A file destination must be a new `.json` file. Write privately and refuse replacement. No upload or automatic recovery takes place.

## Evidence

The [cleanup test](../../scripts/check_cleanup.py) checks altered scope, stale revisions, changed content, project changes, expiry, replay protection, backup preservation and retained usage. The [keyboard test](../../scripts/check_cleanup_ui.py) exercises cancellation, stale confirmation and clearing ratings in a disposable project. The [support test](../../scripts/check_support.py) checks the field allowlist, sentinel secrets, unstarted or incompatible profiles, corruption, permissions, links, exclusive output and a pending run left untouched.

## Alternatives, consequences and reversal

A blanket age policy could remove valuable evidence. Deleting the entire database would also reset caps and replay protection. Scrubbing arbitrary logs could miss sensitive text. The narrow summary is less useful for deep debugging and still reveals activity counts. Inspect it before sharing. Revisit deletion rules if new dependencies are added, if a stale operation is accepted, or if larger profiles make a single transaction impractical. Test backup and deletion semantics before any future unattended retention feature.
