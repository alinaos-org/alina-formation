# ADR 022 · Independent blind review with one combined proposal

**Experimental · 2026-12-18 · B09–B12 and B17**

## Decision

Add an optional panel to the existing [single-review workflow](021-automatic-synthesis.md). A completed live comparison must have one shared question and four original answers. The user chooses two or three distinct original subscription routes and selects one of them for a second, fresh session. The screen shows the number of requests and the intended recipients before sending. No gateway or external memory service is required.

[The worker](../../local/src/blind.rs) checks the exact project, comparison, ordered turn IDs, models, subscriptions and confirmation. Each selected client receives its own independent session in sequence. Each sees the same question and four original texts. Distinct shuffled orders exclude the saved order. Provider metadata, working notes, prior reviews and the existing decision stay out of the first round. The text itself may contain names or stylistic clues. Preserving the text lets the worker match verbatim quotes, including punctuation and Markdown.

Each report must include an assessment of sufficiency, possible staleness and conflict, a proposal and one continuous excerpt per answer. The worker restores bracketed source references and excerpts to saved order, validates the fields and checks each excerpt against the designated original. The combining session receives the original question, another shuffle of the four answers and the verified reviews in randomized order. References are translated into that session's order. The same quotation checks apply to its response. No votes, retries, model substitutions, tool calls or direct billing routes are part of this operation.

[Schema 12](../../local/src/v12.sql) preserves the private permutations, verified reports and combined result. An incomplete pending row prevents automatic replay. On failure, check native activity and usage before discarding. Completed reports remain readable. Only explicit approval commits the editable decision, four citations, participant history and combining reviewer together and consumes the pending row. Working notes remain separate. Exports identify the reviewers and include the user's decision and cited passages. Intermediate reports stay in the local profile. Approval grants no execution authority.

## Alternatives and consequences

The existing single pass consumes less allowance. Local vote counting cannot explain why a minority has stronger evidence. An additional independent provider would expand disclosure and require another account. Reusing a selected reviewer for synthesis keeps disclosure bounded but may introduce self-preference. A panel uses three or four subscription requests. Each has a 64 KiB prompt limit. Prior reviews can consume allowance even if the final request exceeds the limit. Stop and native status checks cannot guarantee remote shutdown or final billing. The [provider policy](006-provider-policy.md) still applies.

## Evidence and reversal

The [private trials](../../PROJECT_STATUS.md#live-blind-evidence-benchmark--2026-12-18) used separate test prompts. [Network-isolated tests](../../scripts/check_blind.py) validate packet isolation, cancellation, invalid citations, storage and approval using simulated native clients. They cannot prove real plan eligibility, anonymity, factual correctness or external source authenticity. Test the integrated flow separately with explicit subscription coverage. Revisit this design if order effects, attribution errors or cost outweigh the benefit over one review. Suspend an affected route when its native plan, tool isolation or billing controls become uncertain.
