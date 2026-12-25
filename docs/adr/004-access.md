# ADR 004 · Keep model access, agent sessions and funding distinct

**Proposed · 2026-12-16 · verify at B07, B09 and B19.**

**Update 2026-12-16.** [ADR 006](006-provider-policy.md) supersedes the initial rollout order below. [ADR 007](007-autonomy.md) permits preauthorized spending. The separation of account types remains in effect.

Start with local Ollama under cloud-disable and network policy, then optional directly metered OpenAI Responses. A subscription may fund eligible usage or supply separate API credits. Native agent login stays within the supported runtime. Do not import another client's credentials or silently use a different payer.

A gateway-only design adds a processor and may hide route-specific constraints. A harness-only design cannot guarantee a shared controlled input across models. A native adapter costs more to maintain. Require the [route qualification suite](../10-model-provider-integrations.md) for every alternative. Disable any integration whose access terms or execution boundary become unclear.
