# ADR 020 · Consensus and disagreement workspace

**Experimental · 2026-12-18 · B11 and B12**

## Decision

Keep working notes on a saved [three-answer](016-three-answer-comparisons.md) or [live comparison](017-live-comparison.md). Users can record priorities, compare one claim at a time and track checks for factual claims, assumptions, priorities and approaches. Shared words offer local starting passages. Marking support, a challenge or context is an editorial judgment. Only support from every answer earns the consensus label. A mix of support and challenges indicates disagreement. Missing and interrupted answers cannot supply evidence.

Each point references at most one exact passage per answer. The [worker](../../local/src/decisions.rs) validates completed turns, UTF-8 byte ranges, project scope and revision under the existing writer lease. [Schema 10](../../local/src/v10.sql) stores the current workspace separately from the [decision](013-decisions-and-subscription-imports.md). Users explicitly attach a snapshot to include it in exports. Every attached passage must fall within a decision citation. Later edits stay local until another snapshot is attached and saved.

## Evidence and alternatives

The four answers from the [live retry trial](../../PROJECT_STATUS.md#live-cleanup-and-retry-qualification--2026-12-18) suggested comparing viewpoints, evidence, assumptions, priorities and next steps. They differed in emphasis. A vote would lose the distinction between silence and opposition. A judge model would add a new disclosure and a possible usage charge. A single dissent field cannot link positions to individual claims.

[Worker fixtures](../../scripts/check_consensus.py) exercise approval scope, stale changes and deletion. [Desktop checks](../../scripts/check_local_ui.py) cover a direct conflict, selecting a shared word, saving a check and reopening the decision independently.

## Consequences and reversal

Notes are local plaintext. Deleting a decision removes its attached copy. Delete the comparison to remove both records. A retry gets an independent workspace so changed answers cannot inherit stale positions. Match suggestions can miss paraphrases and include unrelated words. Neither the labels nor the number of matching answers establishes correctness.

Revisit the manual workflow after measuring review time, missed disagreements and false agreement in the pilot. Evaluate assisted grouping against the same passages before adding any automatic interpretation.
