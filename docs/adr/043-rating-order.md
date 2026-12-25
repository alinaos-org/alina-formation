# ADR 043 · Keep future feedback out of earlier predictions

**2026-12-22 · Accepted · Amends [ADR 040](040-comparison-replay.md) · B10–B11**

## Decision

[Schema 20](../../local/src/v20.sql) records the highest chat ID in the same project when the current rating was first recorded or last changed. Chat IDs increase across deletion. Store this one integer with the rating in the same transaction. Keep no previous value, copy, time log, account, prompt or answer. A clear operation also clears its position. For earlier databases, take the current position at upgrade. It is the earliest point at which this version can prove a rating was available.

During replay, a decisive pair of ratings can inform a later prediction only if both current ratings were known **before** that question. Show how many later questions had feedback withheld by this rule. An edited label replaces the former label and can no longer help an earlier prediction. Deterministic checks and timing evidence remain separate. Today's retained feedback still scores the observed result. The dashboard and recommendations for new questions use the current project history.

## Alternatives and evidence

Applying all ratings collected today to previous predictions lets an edit made after seeing an error influence that earlier prediction. A wall clock can change and second-resolution times can tie. An append-only log could reconstruct former judgments but would retain erased preferences. A project position gives conservative ordering without any additional provider or service.

The [replay test](../../scripts/check_replay.py) builds a schema 19 database, migrates ten synthetic comparisons, tests same-time questions, adds a new chat, clears and restores six ratings, checks stale revision refusal and adds another chat. Both historical opportunities at migration excluded the earlier feedback. The new question could use it. Re-entry removed this influence until the following question. Timing advice survived rating edits. No subscription was contacted.

## Consequences and reversal

Predictions are conservative after upgrade and after corrections. A previously valid suggestion can disappear on replay. This remains an evaluation of retained evidence with today's rules. It cannot reproduce deleted conversations, obsolete model versions or previous user choices. Revisit if the application permits out-of-order chat insertion, multiple concurrent database writers with different ordering guarantees, or portable history merging. Never infer a missing rating time from the answer creation time.
