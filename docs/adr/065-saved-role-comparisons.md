# ADR 065 · Compare independent developer replies offline

**2026-12-23 · Accepted for the Linux preview · B14**

## Decision

A [saved comparison](../42-develop.md#bring-independent-work-together) combines two to four original completed role replies from the active project. Select in reading order. The worker determines every label and loads each original input. Different input bytes require a separate acknowledgment, including differences in recipients, roles, instructions or excerpts. Repeated model identities get a visible warning. This view makes no claim of independent sampling or comparable model quality.

[Schema 26](../../local/src/v26.sql) keeps review width, original positions, identities, prompt and reply digests and a receipt. A five-minute local preview binds project, order, contents and source revision. Saving once stores all copies and the receipt in a transaction. Replaying the ticket cannot duplicate a review, including after deletion. A common read view preserves earlier three-way comparisons. [Schema 27](066-project-tasks.md) restores the original read name for existing consumers. There is no inference, rating, timer, retry or budget debit on a copy. Citation counts resolve to surviving original samples. A manual reply stays unverified when cited or handed off.

## Alternatives and consequences

Referencing only original turns would lose the basis for a decision when an original chat is removed. Copying live lanes would create ambiguous retry and scoring behavior. Retaining snapshots uses extra local space and means deleting just the original leaves review copies intact. Project cleanup by source includes dependent copies and handoffs. Archive checks detect broken linkages and accidental changes. A local digest does not prove who wrote a reply.

## Evidence

[Worker scenarios](../../scripts/check_role_review.py) cover heterogeneous inputs, repeated tools, altered selection, nine archive faults, attribution after deletion, cleanup and restoration. [Desktop scenarios](../../scripts/check_role_review_ui.py) cover ordering, narrow layout, original inputs, three citations and another reviewed relay. All clients in these checks use synthetic data.

## Revisit when

Reconsider separate tables if a single versioned provenance format can migrate all historical comparisons without changing evidence, deletion semantics, retry eligibility or scoring. Revisit retention when users need a single command to erase all derivatives of one specific reply.
