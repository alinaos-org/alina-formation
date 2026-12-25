# 028 · Independent follow-up conversations

**Accepted for the personal desktop experiment · 2026-12-21 · B09–B11**

## Decision

A completed answer in a live comparison owns one conversation within that comparison. The user picks **Follow up** under Ollama, Codex, Claude Code or Gemini. The conversation starts with the original question and that answer. Returning to the comparison preserves the four original responses, review and decision. A retry creates a separate comparison with fresh follow-up histories, even for a copied answer.

[Protocol v2](../../local/protocol.rs) requires a new request ID plus the project, comparison, root turn, latest observed turn, provider, exact model and question. The [worker](../../local/src/followup.rs) validates those against the selected project and saved live route. It rejects stale heads, incomplete roots, model changes, unsupported providers, legacy untracked requests and caller-supplied history. A remote send requires explicit confirmation. A modified draft needs another review. Only one send runs at a time in the profile.

The worker reconstructs the root and completed subsequent exchanges for the selected lane. No sibling text, decision, synthesis, tool output or incomplete exchange enters the new request. Ollama receives alternating roles within the existing 6,144-byte budget. Each subscription client receives one text request with a JSON history and a separate question, capped at 64 KiB including framing. Oversized context fails before dispatch. This preserves the conversation through Formation while keeping the native client session disposable. Native applications can still add their own context or retain records.

## Storage and recovery

[Schema 15](../../local/src/v15.sql) connects each new turn to its exact live root and request receipt. The normal comparison query excludes these rows. Search includes them. Opening a result shows the owning comparison and conversation counts. Deleting it cascades through follow-ups, retaining receipt tombstones and daily counters. Existing backups or separately copied answers can remain. Restore a trusted pre-upgrade backup to an empty profile to roll back. Reconcile subsequent provider activity before resuming.

The [existing admission policy](027-subscription-scheduling.md) applies on every send. A rejected lane never switches providers. A stop or crash leaves an interrupted record. A started request remains uncertain. Reopening or replaying its ID never resends it. A new question skips incomplete exchanges. The head check still includes interrupted attempts, so stale windows cannot submit based on older history.

## Evidence and consequences

Status-only checks on 2026-12-21 reached all three native providers using the Formation profiles. No model questions were sent. Account-specific amounts, balances and identifiers stay outside the repository. A transient unavailable Codex result was followed by a successful status-only recheck. The [Codex credits policy](https://help.openai.com/en/articles/12642688-chatgpt-rate-card-for-plus-pro-and-business) describes automatic use of existing credits after included usage. A positive credit signal is therefore displayed as blocked even with remaining allowance. Claude's interactive usage screen can show the extra usage setting. The adapter still needs manual confirmation. The [Antigravity CLI credit control](https://antigravity.google/docs/cli/credits/) is disabled for Formation invocations. The usage output does not independently attest the saved setting. Both external sources accessed 2026-12-21.

[Worker tests](../../scripts/check_followups.py) capture the exact packets for two rounds across four synthetic clients, check credit refusal, interrupted turns, cancellation, restart, stale submission, branch boundaries and deletion. [Desktop tests](../../scripts/check_followup_ui.py) cover confirmation, isolated local and simulated Claude replies and restart on private Wayland. No live generation or billing outcome was tested.

Provider-native session resume could reduce repeated text but would add provider state, retention and account-switch risks. A shared transcript would disclose sibling answers. Reconsider native resume only when the client can prove isolation, deletion and payer scope and when replay cost or size materially limits the workflow. Sharing selected follow-up evidence with another model would require a separate explicit disclosure step.
