# ADR 052 · Compare shorter histories in replay

**2026-12-23 · Accepted for diagnosis only · B10–B11**

## Decision

Add optional 16 and 32 question comparisons to [historical replay](040-comparison-replay.md). Each window uses the same test questions as All. The first eight distinct matched questions establish the initial history. Each later new question is predicted from earlier evidence, then scored. A duplicate replaces its older observation only for future predictions. Bound the short history to the newest 32 distinct earlier observations. All retains the existing project, task, model version, 90 day and 512 chat limits.

Use insertion order and [the order of feedback](043-rating-order.md). Exclude a pair of ratings from the prediction if either current rating was recorded after the target question opened. Keep the current ratings for evaluating outcomes. Retain the same identity, completion, timing, column order and conflicting evidence checks. These estimates describe retained questions and available labels. They cannot reconstruct a deleted answer, earlier allowance, edits that were overwritten or unobserved alternatives.

The [worker](../../local/src/evidence_replay.rs) returns optional aggregates only where limiting history can actually change a prediction. The [desktop](../../desktop/gpui/src/replay.rs) compares suggestions, abstentions, outcomes, changed predictions and late feedback. Each unfavorable measure can open its own latest example. No new storage, provider check, authority or routing preference is created.

## Alternatives and evidence

A single fixed short window can respond faster after a leader changes. In [the frozen simulation](../37-history-windows.md) each proposed replacement failed a prespecified criterion. A veto when a recent winner contradicts the overall winner also failed. Keep the original routing policy. Avoid choosing the best window retrospectively for each model.

An [independent calculation](../../scripts/check_windows.py) rebuilds every prior question set on a 48-comparison fixture, with a duplicate, tied timestamps, late feedback and deletion. A [private Wayland walkthrough](../../scripts/check_windows_ui.py) switches windows and priorities, tests a narrow view and refreshes without changing the results or launching clients.

## Consequences and reversal trigger

Replay adds bounded computation and an additional choice when enough examples exist. It tests one pair at a time. The generated replacement study compares multiple eligible destinations. Neither establishes that a shorter history is better for the owner. Remove the options if users mistake them for live routing changes. Consider a separate proposal after a prospective, consented evaluation with adequate coverage, explicit regression limits and no eligibility violations.
