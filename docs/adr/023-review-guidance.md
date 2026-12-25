# ADR 023 · Decision guidance for blind review

**Experimental · 2026-12-19 · B11, B12 and B17**

## Decision

Extend [blind review](022-blind-review.md) for both independent and combined assessments. Classify conflicting factual claims and differences in priorities separately. A reviewer marks each as absent, resolved by the supplied material or unresolved and material to the choice. It also flags missing decisive evidence and potentially stale evidence needed for the decision.

The [shared rule](../../local/protocol.rs) applies the first matching row. The [worker](../../local/src/blind.rs) rejects a fresh report if its proposed action is missing or contradicts the rule. It preserves earlier verified reports without retrying. The combiner assesses the original answers and anonymous reviews afresh. Individual objections stay visible and carry no automatic veto.

| Condition | Advice | What the reviewer should supply |
| --- | --- | --- |
| Unresolved factual conflict, missing decisive evidence or potential staleness of decisive evidence | Withhold judgment | A blocking fact and concrete verification step, plus any outstanding preference |
| Unresolved priority or value choice | Clarify priorities | A question that would change the recommendation |
| Neither blocker | Proceed | A recommendation with reasons and a condition for revisiting it |

This is advice. Approval still saves an editable local decision and grants no execution rights. The original combined report and individual assessments remain distinct from the approved text. The existing single-review path is unchanged.

## Evidence and alternatives

The [first live desktop run](../../PROJECT_STATUS.md#first-live-desktop-blind-review--2026-12-18) showed a product preference as conflicting evidence. A single flag cannot distinguish those cases. A majority rule can conceal a material objection. Inferring the type from old prose would invent reviewer judgments. Earlier schema 12 boolean flags therefore remain readable and unclassified. New reports store a structured conflict object and action in the existing panel JSON. Use a matching desktop and worker. Earlier builds cannot read the new shape.

## Consequences and reversal

[Offline fixtures](../../scripts/check_blind.py) exercise both review stages. The worker verifies structure, consistency and excerpt attribution. The model still judges the relevance of a conflict and whether the prose and next check support its advice. No extra provider request is needed. Revisit the categories or prompt if live tests show recurring inconsistent responses, missed blockers or excessive abstention. Preserve pending and approved records through any change.
