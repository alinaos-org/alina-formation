# ADR 068 · Verify the catalog of a stored profile

**2026-12-23 · Accepted for the Linux preview · B13**

## Observation

The application initially accepted a current-version fixture with the index on decision origins removed. SQLite's integrity check and the existing semantic checks still succeeded. The missing index alone did not alter the text. The exercise exposed a gap in the ability to detect changes to the application schema. In particular, checking a trigger by name could accept an unrelated definition.

## Decision

Use a [single ordered series of migrations](../../local/src/store.rs) for opening a profile and reproducing its expected schema in a temporary in-memory database. On [maintenance paths](../../local/src/archive_check.rs), compare each application's table, index, view and trigger name, owner and SQL definition in deterministic order, excluding SQLite's own objects. Read definitions as values. Never run stored SQL from the catalog as migration instructions.

Check a [private staged copy](../../local/src/backup.rs) at its original version before upgrade and at the current version afterwards. Apply the existing [record validation](051-archive-validation.md) as well. A rejected archive must leave the source and an existing destination intact, publish no partial file and reveal no private content in diagnostics. Normal text sends incur no extra catalog build. Use an earlier verified backup and matching worker if a profile was built by a different implementation.

## Alternatives and consequences

A special case for one index would miss other drift. Version numbers and application row checks do not describe a trigger body. Comparing the exact catalog may reject a semantically equivalent file produced by another implementation. It incurs a small cost during maintenance. This check does not authenticate the owner or detect every change to data. The original profile, backup files and exports need independent protection.

## Evidence and reversal trigger

[The recovery test](../../scripts/check_archive.py) exercises 22 damaged copies. These include a missing index, an extra table and same-name replacements for an index, view and trigger. [The migration test](../../scripts/check_develop_migration.py) verifies the 28 published SQL versions with empty profiles. It also exercises a populated version 22 fixture, a failed migration and optional rollback with an actual earlier binary. These checks are local and synthetic.

Record a specific compatibility rule if a legitimate supported writer produces another definition. Keep a real archived fixture before changing the comparison. Reconsider the cost if maintenance becomes perceptibly slow.
