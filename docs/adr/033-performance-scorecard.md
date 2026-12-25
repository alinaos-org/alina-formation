# ADR 033 · Project performance scorecard

**2026-12-22 · Accepted for the Phase 2 preview · B09–B13**

## Decision

Derive a scorecard in the headless worker from retained original attempts in the active project. Schema 16 attaches task, active elapsed milliseconds, stop intent, local retry status and a versioned personal rating to a turn. No prompt, answer, client session or account data is copied into the metrics table. Deleting the chat cascades to its observations. Resolve decision evidence through the original source turn, including a retained citation through a comparison or retry copy. Count cited answers once, even if used in several decisions.

Count a completion only after the final state is known. Keep starts that failed or were interrupted in the denominator. Separate explicit stops from completion rates. Report queued denials, unknown dispatches, retries, length limits and legacy provider durations separately. Distinguish the exact local model digest and the reported remote model label. Exclude imports, duplicate answers, proposals, follow-up conversations and private reviews. Older task labels are derived on read when missing.

Keep three kinds of evidence visible. Useful and Missed are reversible personal preferences. An answer cited by a saved decision may express dissent. The only accuracy measure here is a bounded local arithmetic reference check on an unambiguous integer response. Skip unsupported formats. Never execute model content. Show counts and approximate 95% Wilson intervals, with separate 30-day periods for recent movement. Sampling, repeated questions, selective ratings, model updates and deleted history limit generalization.

## Alternatives and evidence

A global leaderboard would merge projects and overstate comparability. A second event database would require coordinated erasure and recovery. A model judge would add provider access and its own biases. Reusing original rows allows the existing backup and restore mechanism to include preferences and makes stale writes detectable by revision.

The worker tests in `scripts/check_scores.py` exercise four synthetic providers, copied citations, retry ancestry, clearing, backup, restore and deletion. The desktop walkthrough in `scripts/check_scores_ui.py` uses a disposable synthetic project. See the [test plan](../17-testing-and-evaluation.md) for scope.

## Consequences and reversal

The dashboard is descriptive and local. Reads scale with retained project history. Earlier provider timings cannot be substituted for elapsed wall time. If measured read latency becomes excessive, introduce a rebuildable cache after testing deletion and recovery equivalence. Revisit reference checks only with a versioned deterministic verifier and explicit coverage measurements.

## Median uncertainty · 2026-12-22

Use the sign-test interval for the median of independent timings from the same distribution. For n sorted times, take the largest zero-based rank i for which the lower binomial tail through i with n trials and probability 0.5 is at most 0.025. Use the observations at i and n−1−i. With fewer than six timings even the whole range cannot reach that coverage for continuous measurements, so omit the interval. Ties make coverage conservative under the sampling assumptions. This avoids assuming normal latencies or sampling randomly on each refresh. Rust tests compare with integer binomial sums, tied measurements and a large sample. The [breakdown check](../../scripts/check_breakdown.py) recomputes cells independently. These bounds do not guarantee coverage for correlated observations or predict the next response.
