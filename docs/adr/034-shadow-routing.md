# ADR 034 · Historical routing in shadow mode

**2026-12-22 · Accepted as an opt-in Phase 2 experiment after shadow evaluation · B09–B11**

## Decision and initial evaluation contract

Extend [routing preferences](032-routing-preferences.md) with recommendations derived from [project history](033-performance-scorecard.md). Evaluate with no effect on selected routes first. Keep Balanced as the default. Require a separate user selection to use any later historical priority. Manual selection, approval, launch-time checks, subscription caps and credit blocks retain authority. A task label, enabled set and selected model identities cross the routing boundary. The draft stays on the desktop.

Use a 90-day window from one project, counting distinct first-attempt questions with matched candidates. Ignore unstarted, unknown, stopped, imported and copied answers. Require the selected local digest, the selected Gemini variant and stable Codex identity evidence. Treat the client default as a historical proxy whose next resolved model can change. Keep Claude manual while its included-only eligibility cannot be verified automatically. Abstain on broad, ambiguous or unfamiliar categories.

Use at least eight matched questions. Require at least six decisive comparisons against **each** rival and a lower 95% Wilson bound above 50% for a preference or reference-check advantage. Never use citations, popularity, retries or absence of feedback as correctness labels. Conflicting quality signals require abstention. A speed advantage requires active timings from at least eight matched questions and a consistent margin of at least 20%. Do not promote an unreliable candidate or one with worse checked results. Guard the quota reserve. A history failure leaves the existing safe recommendation available.

## Evaluation before opt-in

Freeze development and separate challenge prompts before changing the classifier. Preserve the previous 48 and 16 examples. Report classification, policy selection, scenario coverage and regressions separately. Require zero unauthorized choices, zero changes to existing selections during shadow operation and abstention on sparse or contradictory quality evidence. Exercise quota exhaustion, unavailable models, stale checks, interruptions, mixed identities and project isolation. Show how often history changes a choice and how often it is wrong in simulated future outcomes. No claim of actual provider superiority follows from these tests.

## Evidence and release scope

The [frozen trial](../30-history-evaluation.md) preceded enabling either historical priority. Across the new held-out cases no ineligible provider was selected. Historical Quality improved the synthetic usefulness rate by 6.55 percentage points overall and lost five useful answers when the old leader changed. Historical Speed lowered mean simulated waiting time and also lowered usefulness. Offer both as explicit preferences. Keep Balanced as the default. Existing modes only show alternatives in shadow. A local winner can be confirmed and sent through the tracked local path alone. A remote winner retains the selected local model alongside it.

The [worker](../../local/src/learning.rs) uses up to 512 recent groups. Require at least 80% completions and at most one fewer completion than the best eligible candidate. Keep an additional five percentage points of allowance above the user's reserve for any promoted subscription. Exact decisions, fallback behavior, stale checks, exclusions and the default-model proxy limitation are documented in the [desktop guide](../29-model-performance.md).

## Alternatives, consequences and reversal

A single weighted average hides disagreements between correctness, preference and latency. An online exploration strategy could consume quota without permission. Conservative paired comparisons are transparent but sparse and favor heavily compared tasks. Intervals are descriptive thresholds on selected observations. They cannot guarantee future wins. Disable historical promotion if an unsafe selection, unexpected billing path, cross-project observation or material reliability regression appears. Revisit thresholds with consented prospective outcomes.
