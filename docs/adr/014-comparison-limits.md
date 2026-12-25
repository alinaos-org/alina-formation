# ADR 014 · Spending limits and Codex account checks

**Experimental · 2026-12-17 · B05 and B09.** This slice implements the local controls in [ADR 007](007-autonomy.md) and keeps [the import path](013-decisions-and-subscription-imports.md) separate from online account checks.

## Decision

Use a combined comparison ceiling and a daily ceiling for the active project, plus a daily ceiling shared across the profile. Start each at zero. Show USD to six fractional places where needed. Daily usage follows the UTC day of admission. Require the current project and policy revision on edits and simulations. Raising a limit grants no provider access.

A verified loopback model reports zero incremental provider cost. The worker checks the whole set of routes before creating pending turns. It allows only local inference. Neither model text nor a desktop cost estimate can declare a live route safe. The desktop can run the same checks on two hypothetical prices. In a single rollback-only transaction, the worker exercises reservation, dispatch eligibility and settlement. It contacts no provider. The protocol exposes no operation to create a real charge or settle one.

The [ledger](../../local/src/budget.rs) uses integer millionths of USD and immediate SQLite transactions. A policy change releases unsent reservations. Just before starting, check revision, day, project and reservation state. After losing the worker lease, the next owner releases unsent holds and retains started holds as uncertain. Settle once against the original day. A conflicting or out-of-range settlement is rejected. Preserve financial records after project deletion. No paid adapter currently writes live holds.

## Evidence and alternatives

* [Provider research](../10-model-provider-integrations.md#subscription-import-trial) describes the difference between an account snapshot and a bound on the next request. A quota check alone cannot enforce a zero-credit ceiling. Only an explicit online check asks the dedicated client for account and rate-limit metadata. The worker returns availability and usage percentages, discarding identity and balance. Reading a saved answer still requires an offline process.
* A warning after dispatch would permit two competing requests to exceed one shared limit. [Worker tests](../../scripts/check_budget.py) cover migration, stale updates, project deletion, mixed usage, account denial and redaction. Rust tests in the ledger cover two competing writers, integer boundaries, recovery, lower limits and late settlement.
* A live paid trial needs an approved payer and spending authority. A rolled-back preview tests the admission rules without creating a payment path.

## Consequences and reversal triggers

A separate provider client can consume credits independently. These limits cannot cap it or guarantee its final invoice. Keep managed generation disabled until there is an enforceable provider bound, an explicitly enabled account, isolated actions, cancellation, durable request identities and tested reconciliation. Add account and provider ceilings before paid dispatch. Revisit daily accounting when adding shared controllers, multiple currencies, schedules or provider billing periods. Any future multi-process owner must replace the current single-worker crash assumption.
