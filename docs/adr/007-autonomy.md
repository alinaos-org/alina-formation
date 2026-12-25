# ADR 007 · Optional full autonomy with spending limits

**Product requirement accepted 2026-12-16.** Matt wants Formation to offer fully autonomous operation, including spending, with limits he can set. This defines a product capability. No account, live job, API budget or standing permission for this development session has been activated.

## Execution policy

An operator can choose manual review, scoped automation or **Full autonomy** for a run or schedule. Full autonomy lets Formation plan, delegate, use tools, change files, test, repair, spend and deliver without waiting for per-step confirmations when the enabled actions and accounts cover the work. It can include pushes, merges or publication to configured destinations. Execution can continue while the UI is closed. An operator may still require review on selected actions or choose an existing workflow with mandatory human gates. Show such gates before launch.

Keep payment controls independent of autonomy. Allow subscription-only operation, an explicitly selected API, or automatic transition from a subscription to approved metered accounts within the configured budget. Record every change of payer. Exhausted quota alone never grants API spending. The user can authorize a whole class of actions in advance. A model cannot widen that authority or raise its own cap.

**Proposed defaults.** Start new installations in supervised mode with metered spending off. Let the operator set limits per run, project, provider and account, plus an overall daily or monthly limit. Allow a zero cap for subscription-only use without billable overages. Show configurable alerts, actual usage, reserved exposure, remaining allowance and reset time. These scopes and defaults are engineering proposals. No dollar amount was chosen by Matt.

## Enforcing the limits

1. Before a billable request, calculate its conservative upper bound, including any paid tools, retries, reasoning, overages and downstream calls. If an enforceable bound is unavailable, exclude the route from capped spending. Distinguish prepaid or included quota from incremental charges and show gross usage separately.
2. In one transaction, reserve the amount against every applicable budget. Within each budget, available funds equal the limit less settled usage and outstanding holds. Include uncertain charges once as holds. Admit only if every applicable limit permits the request. Subagents share the parent's ceilings. Worker allocations consume the controller's budget and cannot be duplicated during a partition.
3. Recheck the policy revision immediately before dispatch. Lowering a limit freezes new spending that no longer fits, cancels unsent reservations and attempts to stop affected running work. Already incurred charges cannot be undone. Settle once, release unused funds and retain disputed holds across crashes until reconciled.
4. Use explicit currency, reset time zone and accounting periods. Preserve original reservations through rollover and never discard uncertain debt. Bind a charge to its admission period even when settlement arrives later. A reset cannot revive a stopped job. Reconcile late charges and flag any mismatch.
5. At a limit, pause paid work, notify the operator and preserve progress. Continue eligible included or local work only if authorized. Global stop revokes further dispatch immediately. An in-flight external service may still incur charges. Formation can control admitted work only, not unrelated account usage or a provider's final invoice.

**Example, illustrative only.** A $10 daily limit with $6 settled and $3 on hold leaves $1. If two agents each request $0.75, only one can reserve it. A disconnect keeps that hold. The other agent waits until enough money is released or the operator changes the limit.

## Alternatives and release evidence

Per-action prompts would prevent unattended completion. Alerts alone would allow concurrent jobs to exceed the user's limit. Implement the ledger in P1, account choices in P2 and full unattended execution in P8. Require a synthetic end-to-end run that completes without prompts, including a paid simulation, and a second that safely pauses at the cap. Revisit the enforcement model when adding a provider with opaque charges or a distributed controller. See [evaluation](../17-testing-and-evaluation.md).
