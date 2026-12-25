# ADR 051 · Check performance and evidence records before publishing an archive

**2026-12-23 · Accepted for the Linux preview · B10–B13**

## Problem

A disposable SQLite database with the current version number and a missing `route_notes` table passed the structural checks. The installed worker reported “ready”, created a backup and restored that copy. SQLite can answer its own integrity queries even when it lacks an application table. Restoring such a copy can leave the owner unable to view history.

## Decision

Run a [shared, read-only validation](../../local/src/archive_check.rs) during diagnostics and on the staged database before publishing either a backup or a restore. Check the performance views and rating trigger names, rating order, known task labels and the shape and original destination of confirmed routes. Use the [route consistency rule](046-confirmed-routes.md) without running the current task detector or asking a provider. A valid historical choice can differ from today's advice.

Check that every saved decision has one to eight ordered citations into completed answers in the same chat, that the saved ranges respect UTF-8 byte boundaries and that decision details are valid and bounded. On failure suppress totals and return a bounded message without the failing content. Keep the input intact. Never try to infer missing preferences or recreate a missing decision.

## Alternatives, evidence and consequences

A complete read on every send would slow down dispatch and let an unrelated problem block new work. Reconstructing the derived views alone cannot repair broken references. Keep the new checks on the maintenance paths. They add work proportional to stored records. The existing SQLite, version, foreign key, reference and private-file safeguards still apply.

[The packaged recovery exercise](../../scripts/check_archive.py) restored local and scripted subscription choices, two ratings, decision fields and a multi-byte selection. Reopening receipts triggered no extra requests. Removing both restored chats removed their contributions and left the source intact. Seventeen separately damaged copies failed diagnostics, backup and restore without disclosing fixture text or publishing output. The dropped-table reproduction now reports failed checks.

These checks catch the documented inconsistencies. They cannot authenticate a copy or detect every plausible edit. They check trigger presence by name, without attesting SQL definitions. The backup includes the database. It excludes desktop priority files, client logins and external source files. Keep original files and earlier backups until the restored data has been inspected.

## Reversal trigger

Revisit the checks if a valid earlier archive fails after a supported migration, if a malformed reference is accepted or if maintenance becomes prohibitively slow. Keep publication conditional on a verified copy.
