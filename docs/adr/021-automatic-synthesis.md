# ADR 021 · One subscription reviewer and explicit approval

**Experimental · 2026-12-18 · B09–B12**

## Decision

Offer one supervised review of a completed four-way [live comparison](017-live-comparison.md). Select the exact Codex, Claude Code or Gemini model from its saved answer. The worker checks the active project, ordered turn IDs, common question, completion, reviewer and model before starting. The [review prompt](../../local/src/synthesis.rs) contains instructions, the question and all four full texts in order. Each answer is untrusted data. Formation adds no model labels, previous attempts, decisions, workspace notes, client metadata or files. Text in the answers can still identify an author.

Use the [existing native adapters](../10-model-provider-integrations.md#live-desktop-clients) under [ADR 006](006-provider-policy.md). The desktop requests a fresh status check for the selected client and separate confirmation of included usage and disabled extras. Recheck the native route before the prompt. Require affirmative Codex ordinary usage, a Claude.ai Pro or Max login or positive Gemini quota with credit fallback disabled. Claude sign-in cannot verify remaining limits. The operator must check the plan and extra usage settings in the client. There is no API credential path, automatic second review, repair request or fallback. Client settings and billing are outside the worker's control.

[Schema 11](../../local/src/v11.sql) records the attempt before starting the native client. Store only one pending review per comparison. Buffer the output until a complete, bounded proposal contains common ground, disagreement, a recommended decision, a next check and one verbatim passage per answer. An invalid or interrupted review has no usable proposal. Restart never resubmits. Discard explicitly before starting again. Stop ends local collection and cannot establish remote shutdown or final usage.

Keep the [working notes](020-consensus-workspace.md) independent. Reviewers can be wrong and can favor their own answer. The user checks attribution and meaning, edits the draft and approves or discards it. Approval validates the pending ID, current decision revision and citations. One transaction saves the decision, records its reviewer and consumes the proposal. Replacing a decision requires the labeled approval control. Approval has no execution authority.

## Evidence, alternatives and consequences

[Packaged fixtures](../../scripts/check_synthesis.py) cover all three clients, isolation, denial, quotation validation, crash recovery and atomic approval. [Desktop checks](../../scripts/check_local_ui.py) exercise user consent, restart, editing and approval. These checks establish application behavior with synthetic clients. They cannot establish native plan eligibility, final charges or the accuracy of a live synthesis.

Automatic generation after every comparison would consume quota and share the other answers without a separate choice. Majority voting would obscure reasoning and minority views. Local-only review remains available through the manual workspace. One of the original respondents can introduce self-preference. Evaluate that effect and answer-order bias during the review pilot.

Revisit the choice of reviewers if the pilot shows material bias. Requalify on changes to provider billing, permissions, authentication or output formats. Keep unattended reviews out of this workflow.
