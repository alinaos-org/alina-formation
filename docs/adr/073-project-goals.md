# ADR 073 · Keep one active objective above development tasks

**2026-12-23 · Accepted for the Linux preview · B14**

## Decision

Let a project keep several outcomes. Select one to guide new [Develop](../42-develop.md) handoffs. Each includes a test of success, the latest project feedback and a workload hint. The target family and choice of Rattle apply to the project. Existing projects have no active goal. New goals use Auto and ask the model to establish an unknown target.

[The shared Rust types](../../local/goals.rs) have no scheduler, client, billing or deployment authority. A goal is context even if its text looks like a command. It enters the same evidence confirmation and byte limit as other selected context. The desktop and worker both check the selected method. All 13 destinations get the same goal fields. Only the current role and explicit selections determine the remaining content. Other goals, the project name, local identities and counters stay out of that field. General chat and external tools have no background access.

[Schema 30](../../local/src/v30.sql) keeps a bounded current document per project with a monotonically increasing revision and a digest bound to the project. [The worker](../../local/src/develop/goals.rs) validates the document before reading, editing and checking an archive. A digest detects accidental changes. It provides no authentication against a writer with database access. A second writer with an old revision cannot replace the plan. A round trip through pause and resume still invalidates an earlier ticket.

The packet carries an optional `formation.goal/1` object. Its schema includes the deterministic instructions. Keep that reader when changing the method. Existing packets without goals retain their original bytes. Historical handoffs keep what was shared, including after a goal is removed. The current document is **not a revision archive**. Removing the last goal allows an otherwise empty project to be deleted. Pausing alone does not.

## Alternatives

* Put the goal in each chat. This loses changes on tool switches and duplicates work when feedback changes.
* Send every goal. This mixes unrelated priorities and consumes the handoff budget.
* Trigger model work on save. This would conflate an edit with permission to transmit data or use an account.
* Start a separate app for Rattle. Keep the method in the same protocol instead. Its [optimization team](../../desktop/gpui/src/develop/teams/optimize.json) is editable like every other team.

## Evidence and consequences

The [worker checks](../../scripts/check_goals.py) exercise recipient parity, stale feedback, cross-project selection, source changes, archive corruption, deletion and restore. The [desktop check](../../scripts/check_goals_ui.py) exercises the keyboard, a second process, the template and a temporary profile. [The language trial](../46-rattle.md) is separate from model handoffs. A preview does not verify whether the recipient will follow it. Auto is a recommendation based on the selected platform, explicit workload and conservative English cues. It cannot infer the CPU, prove a program or predict a speedup.

The optional synthetic comparison records a report digest and a scope digest covering target, outcome, verification, feedback and workload along with the observations. The [test fixture](../../scripts/check_rattle_evidence.py) reproduces the comparison from recorded batches. The worker checks consistency and the Auto decision. A missing sample, an insufficient number of pairs or a missed threshold cannot justify switching from Rust. A qualifying result can recommend more research. The comparison cannot authorize work or establish who produced a measurement. A changed goal or target invalidates the affected observations.

The existing installation may use a previous database format. Test on an isolated profile first. Back up before opening an existing library. A previous worker needs its original database or backup.

## Revisit when

Introduce stable goal IDs and an authenticated append-only revision history before asynchronous work can outlive the edit that triggered it. Revisit the single active goal if measured projects need concurrent priorities, and the routing rules if a qualified target or workload comparison disagrees with them. Use [ADR 074](074-autonomous-projects.md) for the separate execution decision.
