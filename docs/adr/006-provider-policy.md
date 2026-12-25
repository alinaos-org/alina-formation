# ADR 006 · Prefer subscriptions and allow remote processing

**Owner policy accepted 2026-12-16.** This replaces the API-first remote rollout in [ADR 004](004-access.md). Its separate adapter, billing and qualification rules still apply. Implementation details remain proposed.

## Account choice

Use Matt's own subscriptions first wherever the provider officially supports the intended use. Offer a separate metered API choice for each provider that supports one. Keep the choice visible per connection and lane, including account, quota, possible overages and price provenance. Users can deliberately select an API even when a subscription works. Keep local inference available.

If sign-in expires, quota runs out, entitlement is unclear or paid overage might be automatic, follow the preauthorized fallback policy in [ADR 007](007-autonomy.md) or pause and show the available choices. Never switch to metered usage silently. API spending requires an enabled payer and budget. There is no standing dollar allowance. Never import another client's tokens. Every open-source installation uses its operator's own accounts.

* First candidate for the MVP is an installed [Codex App Server](https://learn.chatgpt.com/docs/app-server) with managed ChatGPT sign-in, separately from OpenAI Responses API keys. Qualify an interactive text session in an isolated environment with action tools disabled. If the required boundary cannot be enforced, block the route and record the gap. Full workspace access remains P5.
* For Claude, evaluate the user's own sign-in in [unmodified Claude Code](https://code.claude.com/docs/en/legal-and-compliance) subject to applicable terms. The [Claude Agent SDK](https://platform.claude.com/docs/en/agent-sdk/overview) has separate third-party login restrictions. Keep Console API access distinct. No general Claude.ai login or quota relay in Formation.
* For each additional provider record subscription eligibility, official mechanism, API option, known limitations and last check. Display unsupported options accurately. An installed agent can add context, so distinguish its observed inputs from a controlled direct-model comparison.

## Data scope

Matt permits all categories of his Formation project data, including private files, code, prompts, history and artifacts, to go to the remote providers selected for the task. No extra approval is required merely because the selected content is private. Send only in-scope context. This permission does not trigger a bulk upload, enable telemetry, authorize publication, or grant access to unrelated files. Keep authentication material out of model input. Maintain personal and work separation, and respect explicit local-only overrides. Do not impose Matt's personal setting on other users.

## Alternatives and limits

An API-only approach misses eligible subscription access. Silent fallback could change the payer. A blanket local-only rule would conflict with Matt's data choice. Preserve the visible destination and audit trail in every case. Remote processing and unattended execution have separate settings. No standing permission for a background agent to run commands, spend, modify files or publish changes follows from this decision.

Recheck when account terms, overage behavior, provider capabilities or Matt's preferences change. All external sources accessed 2026-12-16. No live authorization or account tests performed.
