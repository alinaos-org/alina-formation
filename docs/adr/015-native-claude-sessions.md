# ADR 015 · Personal Claude Code sessions

**Experimental · 2026-12-17 · B09 and B11.** Extends [ADR 013](013-decisions-and-subscription-imports.md) under [provider policy](006-provider-policy.md).

## Decision

Let the operator submit one question in the installed interactive Claude Code client. The [helper](../../scripts/claude_profile.sh) pins the operator-selected executable and dedicates a private home, configuration directory and working directory to personal comparisons. The helper has no prompt argument. The native client manages sign-in and retains its own history. Provider charges are outside Formation’s ledger.

GPUI can check the local login type and import one session by UUID. The [reader](../../local/src/claude.rs) checks Claude Code status offline, accepts the dedicated first-party Claude.ai login, then reads only the requested bounded JSONL file under that profile. It requires the expected working directory, matching session ID, an Anthropic login route, one identical text question and a completed text reply. It drops reasoning, attachments and account details. Tool messages, ambiguous responses, wrong routes and unsupported formats fail closed. Session metadata is evidence of origin and can be edited locally. It cannot establish identity, subscription tier, historical billing or current entitlement.

[Schema 5](../../local/src/v5.sql) distinguishes native session imports from existing Claude pastes. The selected local and imported answers can be cited and exported. Formation deletion leaves the external client’s original history in place.

## Alternatives and evidence

* [Provider findings](../10-model-provider-integrations.md#native-claude-code-trial) cover Anthropic’s third-party restrictions. Direct OAuth dispatch from Formation would cross that boundary. Console API access remains a separate, disabled route. Manual paste stays available.
* During a signed-out check on Nova, the default shell launcher supplied an OAuth token mode even with a fresh home and cleared environment. The installed package reported signed out. Use the explicit package path and reject token, key and third-party modes. No credential was copied.
* [Packaged tests](../../scripts/check_subscriptions.py) cover wrong input, incompatible login, API routes, session isolation, deletion and both export formats with synthetic clients. The [desktop walkthrough](../../scripts/check_local_ui.py) saves a native comparison using fixtures. The installed interactive Claude Code 2.1.351 wrote a local test transcript against an isolated loopback responder. The installed Codex 0.177.3 returned a synthetic saved turn through App Server. Neither trial authenticates a live account.

## Consequences and reversal triggers

The Linux helper needs user and network namespaces, Python 3 and a compatible installed native client. A Nix store path can become stale after upgrades. Repeat setup if that happens. The Claude transcript layout is version-specific. Requalify on changes to route tags, session storage, login policy or tool controls. Prefer a supported read-only export with typed provenance if available. Qualify any automatic provider dispatch separately under [ADR 014](014-comparison-limits.md).
