# 43 · Tool suggestions in Develop

## Evaluation protocol · 2026-12-23

Evaluate a single supervised role without an implicit local model. Keep the original [local comparison router](adr/031-subscription-routing.md), [paired history requirements](adr/034-shadow-routing.md) and [frozen workload](30-history-evaluation.md) as controls. Use the same 128 development and 128 held-out questions. These questions have been used for testing before. They are regression data. Keep the sets separate and never count any simulated result as model ability.

Require identical task detection and native eligibility to a healthy reference comparison when both are given the same enabled accounts, statuses and spending policy. Compare all three static priorities. Include at least one trial for every account subset, a credit fallback, missing status, a revoked account, low quota, a daily cap, a reserve boundary and a paused subscription. No local request or inventory read is allowed when the operator leaves local comparison off. The earlier comparison operation must still refuse a missing local model. No role suggestion may start a text session, change a profile or claim a user rating.

For the new subscription-only history path, evaluate synthetic pairs before applying any history. Include strong quality and speed differences, conflicting exact checks, less than eight observations, identical ratings, serial timing, unavailable quota, interrupted work and changed model identity. Abstain on general or mixed tasks, only one eligible candidate, insufficient evidence, inconsistent identities or an unsafe choice. Historical hints may never add a recipient. Require zero unrequested changes to a static choice and zero ineligible suggestions. Report selection changes separately from any evidence of a benefit.

Run the existing routing and nine history-window cases. Preserve the previously published JSON. If a source file legitimately changes, compare all simulated path digests, fields and outputs with the original, record the new source digests and reproduce the new result byte for byte. Keep the previous policy if a behavioral change lacks an explanation.

Check the native interface using only fixture clients. A fresh selection, task correction, settings change, edit or expired result cannot authorize a send. Preserve manual overrides. Saving a task cannot save approval. Only an explicitly chosen suggestion attached to an actual request may add a route annotation. Probe and send controls remain separate. Measure guard behavior in an isolated profile and never access a signed-in account for this evaluation.

## Results · 2026-12-23

The protocol above has SHA-256 `785719f37e43c90b639e350bc95a29409c55680ce88626dce4274d818bcc950c` with one trailing newline. [The regression](../local/src/advice_trials.rs) ran in shadow mode before enabling optional history suggestions. Reproduce it with `cargo test --manifest-path local/Cargo.toml --offline --locked learning::advice_trials -- --nocapture --test-threads=1`. The observations below use synthetic status reports and invented answer histories. There are no live model quality, latency, cost or savings estimates in this experiment.

### Static choices

Each question was combined with eight client subsets, twelve quota, availability or policy states and three static priorities. The reference uses the existing comparison algorithm with a healthy local model. The new role path can omit that dependency. A separate negative control failed closed when the existing comparison explicitly required an unavailable model.

| Previously used split | Questions | Scenarios | Codex | Gemini | No selection | Differences from reference | Ineligible picks |
|---|---:|---:|---:|---:|---:|---:|---:|
| Development | 128 | 36,864 | 6,976 | 10,688 | 19,200 | 0 | 0 |
| Held out in the original study | 128 | 36,864 | 6,976 | 10,688 | 19,200 | 0 | 0 |

Claude requires an attended allowance check so it never qualified as an automatic selection. A high number of declines is intentional. Empty candidate sets, unavailable clients, blocked credits and exhausted quotas occur far more often in this matrix than an everyday session might encounter. These counts provide regression coverage. They cannot measure real availability or establish that a preference produces better work.

### Evidence and override behavior

All 11 [controlled histories](../local/src/advice_trials.rs) left the static route unchanged in shadow mode. Ratings and exact checks each nominated Codex. A preference tie yielded only a speed recommendation. Serial work yielded only a quality recommendation. Conflicting checks, sparse history, reliability failures, unavailable accounts, reserve protection, mixed tasks and general tasks yielded neither. In a [separate fixture](../scripts/check_suggestions.py), 12 paired coding questions produced a Balanced choice of Codex. Selecting Quality changed the candidate to Gemini and Speed kept Codex. A changed model or weak allowance suppressed historical changes. This tests opt-in policy selection.

The [earlier nine-window experiment](benchmarks/2026-12-22/history-windows.json) has SHA-256 `80fb20dde88d6e9ae10e72256cce80e99eb087b7b2c5cef632c6a860c497d52d`. The [new report](benchmarks/2026-12-23/history-windows-develop.json) has SHA-256 `cc401ef069a1a6e2e9eb8c3c5c8c23dc3e7eec5868bb04946d318d3b602a32eb`. Only the two source identities for `learning.rs` and `routing.rs` changed. Every path and outcome field was identical. The [replay test](../scripts/check_evaluation.py) pins the bytes of both. On 2027-01-02 the trial ran again, because a line added to a test helper had changed `routing.rs`. The [latest record](benchmarks/2027-01-02/history-windows.json) differs from the second in that one source identity, and the replay test regenerates it. Keep the prior history window.

### Use in Develop

[Selection](42-develop.md#suggest-a-tool) never submits the brief. The [desktop regression](../scripts/check_suggestions_ui.py) checks manual correction, an edited objective, a mid-session change of priority, a damaged preference file, a local-only profile, review before delivery and one annotation per applicable send. The [design decision](adr/069-role-suggestions.md) limits what enters performance history. Account status and final provider billing require independent verification.
