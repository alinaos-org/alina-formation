# ADR 039 · Reviewed evidence export

**2026-12-22 · Accepted for the Linux Phase 2 preview · B12–B13**

## Decision

Preserve the [brief decision export](013-decisions-and-subscription-imports.md) as version 1. Offer a separate **Preview detailed export** action for a saved decision. Version 2 adds the preparation time in UTC, response hashes and exact byte ranges, available attempt timing and usage, direct file hashes and line numbers, and a hash of the staged local payload when present. Count the model’s reported usage independently of the elapsed time. Unknowns stay empty. These are evidence identifiers and observations. They do not prove correctness, cost, identity of the person running Formation or authenticity of an untrusted report.

Keep questions out by default. An explicit option adds the question from a directly staged local request where the stored message matches the request and has an unambiguous boundary. Exclude ambiguous cases, inherited context without direct attribution, private follow-ups, imports and subscription questions. Do not append full documents, filesystem paths, client transcripts, personal ratings or unselected answers. The selected excerpts, questions, conclusion and other user-authored fields might themselves contain sensitive material. Show the entire proposed document before writing it.

Bind the exact bytes to project, chat, decision revision, format, question setting and preparation time for five minutes. Rebuild at save. Reject drift. Allow a new owner-chosen basename inside Downloads. Add the extension. Create a private file, sync it and publish without replacing any existing file. Keep old exports independent of live history and removal. Never follow a path embedded in an exported report to inspect an original.

## Alternatives and evidence

Default inclusion would expose more data through existing workflows. Link-only exports cease to be useful after removal. A full archive would include unnecessary source text. Prefer a separate optional index with [local verification](../../scripts/verify_review.py). The [worker checks](../../scripts/check_reports.py) compare reviewed and saved bytes, exercise expiry, changed metadata and citations, reject path traversal and symlinks, and verify correctly omitted questions. [The desktop walkthrough](../../scripts/check_reports_ui.py) covers explicit file creation and keyboard control.

## Consequences and reversal

Direct selections have a whole-file hash and one-based inclusive line numbers. A renamed file with identical bytes still matches. An edit anywhere in the file changes the hash. Historical context, dependent copies and earlier untracked material may have no direct file attribution. Byte offsets for quotes are zero-based with an exclusive end. Use the JSON format for exact checks, including original newline conventions. Markdown is intended for reading.

The preview is limited to 128 KiB and the destination is limited to a regular Downloads directory. Filesystems without hard links cannot publish this optional format. Revisit when the portable package has a versioned schema shared with other applications. Disable detailed export if it can reveal an unapproved source or if the saved bytes can differ from the reviewed content.
