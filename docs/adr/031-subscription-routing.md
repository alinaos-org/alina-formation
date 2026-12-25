# ADR 031 · Attended subscription routing

**2026-12-22 · Accepted as a Phase 2 experiment · B09–B11**

## Decision

Offer **Auto route** alongside manual comparison. The [desktop](../../desktop/gpui/src/ask.rs) categorizes the draft on this device using the first recognized whole word. General is the default. The user can choose a different category. The version 1 `recommend_route` request contains the project, selected local model, allowed native clients and task category. There is no question or conversation field.

The [worker](../../local/src/routing.rs) verifies the active project, checks the local model name and digest against the loopback inventory and checks eligible native clients without a question. Apply the same daily caps, pauses and percentage reserve as the scheduler. Exclude disabled, unavailable, exhausted, credit-eligible or ambiguous accounts. Claude can be selected manually after checking its native usage screen. Its sign-in response alone cannot establish remaining percentage or credit settings. See [ADR 029](029-subscription-qualification.md).

Use the smallest reported remaining percentage as the score. Require a value strictly above the reserve. Add 15 points for Code with Codex or Research with Gemini. Writing has a Claude preference reserved for a future verified signal. General has no bonus. Break ties in stable client order. These weights are a reversible product assumption. We have no evidence that one provider is universally better at a task. Keep the local model as the comparison baseline.

Show the recommendation and the reason for each exclusion. A missing local baseline or no eligible subscription yields no send action. Route checks consume no Formation starts. Rechecking, editing the draft (including undo), opening subscription controls or returning to manual mode invalidates the previous confirmation. Expire a recommendation after 60 seconds. The user must still confirm coverage and separately send. Only the selected pair enters the existing tracked comparison operation. It checks provider eligibility at dispatch. A changed account can cause an interruption. Never silently reroute or repeat a request.

## Alternatives and consequences

Manual-only selection gives no assistance when allowance is scarce. A model-based classifier requires an extra inference and shares the draft earlier. Picking a different provider after a failed send would change disclosure scope. Keep selection local and the first version attended. No direct API or paid fallback is introduced. No persistent router profile, autonomous dispatch, benchmark-based quality ranking or learned preferences are implied.

## Evidence and reversal

[Worker fixtures](../../scripts/check_routing.py) cover task changes, missing or excluded clients, credits appearing between check and send, reserve and cap denial, and absence of extra calls. [Desktop fixtures](../../scripts/check_route_ui.py) cover first choice, review, edit, undo, override and delivery. Revisit after measuring routing choices on representative tasks, when verified allowance signals change or before any unattended use.
