# 017 · One question across local and native clients

**Experimental · 2026-12-17 · B09–B12 and early B15**

## Decision

Include Gemini in the first native live comparison. Keep one verified Ollama model and let the operator select any combination of Codex, Claude Code and Google Antigravity. The operator reviews destinations, confirms included usage and disabled paid extras, then submits one text question. Each client runs a new session. No automatic background runs, application credentials, direct API requests or failover.

This extends [provider policy](006-provider-policy.md) and the [offline comparison](016-three-answer-comparisons.md). It qualifies a user-operated desktop experiment only. The [ledger](014-comparison-limits.md) cannot bound external client charges. If the operator cannot establish included use with paid extras disabled, they should leave that client off. A status check can become stale. Keep commercial distribution and unattended remote operation out of this experiment pending provider review.

## Implementation and evidence

[Native interfaces](../10-model-provider-integrations.md#live-desktop-clients) own authentication and any provider-specific context. The worker checks the local digest and project, saves the question and selected routes atomically, then starts independent streams. A missing sign-in, unknown Codex or Gemini allowance, disconnected client or incompatible response interrupts its column. Only confirmed complete answers can support one shared decision. Live runs remain separate from the immutable three-answer picker.

[Packaged tests](../../scripts/check_live.py) verify dispatch count, prompt equality, denial, stream interruption, crash recovery and four-way export with synthetic clients. [Desktop automation](../../scripts/check_local_ui.py) checks the shared editor. The [status record](../../PROJECT_STATUS.md) distinguishes real checks and fixtures.

## Alternatives and consequences

Requiring separate submissions preserves full client interaction but loses the simultaneous view. Direct metered APIs require separate billing authority. Reusing client credentials would break account isolation. Native clients can add instructions, change models or retry internally. CLI flags and event validation reduce action exposure but cannot establish isolation from a compromised CLI. Use trusted native clients on a personal machine. Never treat this as a sandbox for hostile projects.

A stop ends local collection. Server execution and usage can remain uncertain. Restart marks incomplete turns interrupted and never resubmits them. Revisit these adapters on changes to client terms, billing, authentication, tool controls or event formats. Prefer provider-enforced text-only routes with bound charges and confirmed cancellation when available.
