# ADR 024 · Clarifying a pending blind review

**Experimental · 2026-12-19 · B11, B12 and B17**

## Decision

Extend [review guidance](023-review-guidance.md) with a reply to the latest combined question. The [desktop](../../desktop/gpui/src/synthesis.rs) shows the original combiner, current question and disclosure. The user checks that subscription, confirms included usage with paid extras off and sends one request. The [worker](../../local/src/blind.rs) checks the selected project, four immutable turn IDs, current proposal ID, reviewer, model, exact question and reply. It uses the existing native subscription adapter. No metered route, automatic retry or approval is available.

The follow-up uses the original question and answers in displayed A–D order so user references stay meaningful. It includes the latest verified assessment and the successful question and reply pairs in order, followed by the new pair. It excludes other reviews, unrelated conversations, private notes and failed replies. Treat all text as untrusted. The model should distinguish user reports from independently verified facts, explain what changed and keep material objections visible. Check each of the four quotations against its original answer and the proposed action against the evidence rules.

Refine the missing evidence definition after the [live benchmark](../../PROJECT_STATUS.md#live-decision-guidance-benchmark--2026-12-19). Expired evidence is marked outdated. Incompatible observations are a factual conflict. Mark insufficient evidence only for a separate required fact with no evidence. An unresolved user preference calls for clarification once the factual requirements are met.

## Persistence and recovery

Keep the original panel and append each resolution in its schema 12 JSON. Older records default to an empty history. Before calling a client, atomically replace the pending row with a fresh ID and an incomplete attempt, retaining the previous proposal. An older send, approval or discard can no longer target the updated row. Failure, stop or interruption leaves the last verified proposal available. Inspect activity and usage before sending anything else. Only explicit approval attaches the history to a decision. Exports contain approved text and citations, without automatic inclusion of private replies. Approved prose can itself quote or summarize a reply. Review it before sharing.

## Alternatives and consequences

Re-running the panel spends more allowance and exposes the reply to more providers. Appending to a provider session would rely on unverified remote history. A fresh request to the same combiner preserves the original review and keeps disclosure bounded, though the combiner can favor its own earlier reasoning. Each reply is limited to 2,000 characters and the full request to 64 KiB. Oversized requests stop before dispatch. An unsent draft exists only while the editor is open.

## Evidence and reversal

The [worker fixtures](../../scripts/check_blind.py) cover repeat questions, stale submissions, denial, unverified quotes, cancellation, interrupted processes, restart, deletion and approval. The [desktop walkthrough](../../scripts/check_local_ui.py) covers changed replies, confirmation and saved dissent. Revisit this protocol if follow-ups lose objections, users need durable unsent drafts, or the history regularly exceeds the request limit. Suspend a provider if subscription isolation becomes uncertain.
