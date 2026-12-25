# 027 · Subscription controls and scheduling

**Accepted for the personal desktop experiment · 2026-12-21 · B09–B11**

## Decision

Keep the [attended comparison](017-live-comparison.md) with explicit confirmation of included usage and disabled paid extras. The [worker](../../local/src/native.rs) owns limits and scheduling. GPUI displays the controls and queue. No API route, automatic downgrade, purchased credit fallback or unattended dispatch is offered. Keep the [money ledger](014-comparison-limits.md) separate. A count of prompts cannot estimate a bill.

One installation shares three counters across its personal projects. Order in [the protocol](../../local/protocol.rs) is Codex, Claude Code and Gemini. Use `subscriptions` to read the policy and `set_subscriptions` with its revision, complete settings and per-provider `clear_blocks` flags to save. A conflicting update or new alert forces a refresh. Settings persist across sign-out. They contain no email or account ID.

The default is two native clients at a time, configurable from one to three. Ollama has its own lane. The worker rotates the first selected native client on each multi-client run and keeps display order fixed. A slot returns after client cleanup. Stop can remove a queued lane without starting its client. There is one active operation per profile. Blind review stays sequential and checks local capacity for every call, including two for the combiner, before disclosing answers. Each dispatch rechecks the selected provider. A separate usage check sends no question and consumes no local allowance.

## Admission and accounting

* Caps default to unset. Zero pauses a route. A positive cap allows that many attempts per UTC day. Under a SQLite write lock, recheck policy, change the live attempt from queued to started when applicable, and increment the provider counter before writing a prompt. Count retries, reviews, combination and clarification. Never refund a possibly dispatched request. A crash before the write may therefore overcount.
* A remaining quota threshold of 0–99% applies to every reported window before starting. A window at or below the threshold blocks the route. The threshold is advisory about future consumption. It cannot predict the size of one answer or concurrent use elsewhere.
* Extend [v2 receipts](026-local-foundation.md) to live ask and single retry. A retry copies prior answers but stages only the selected lane. A repeated ID returns the recorded phases without resubmitting. After interruption a queued lane is unsent and a started lane is uncertain. Deleting the conversation preserves counts and a receipt without a thread. Legacy v1 requests and review actions have no cross-invocation deduplication. No crash initiates another prompt.
* [Migration 14](../../local/src/v14.sql) starts with empty counts. An older restored backup or changing the local clock can make counts stale. Check the provider before resuming. Other devices, other applications and historical requests are outside this ledger.

## Provider evidence and limits

Official sources accessed 2026-12-21. The following checks are conservative Formation policy. Tested with simulated responses, without signed-in calls in this slice.

| Client | Signals and decisions |
|---|---|
| Codex | [App Server](https://learn.chatgpt.com/docs/app-server) provides account and rate limit reads and notifications. [Credits](https://help.openai.com/en/articles/12642688-chatgpt-rate-card-for-plus-pro-and-business) can extend usage. Require ChatGPT sign-in, affirmative ordinary usage, readable windows, no reported credit balance eligibility or unlimited credits, and a standard tier. A reported account change during quota lookup or account or quota change during thread setup stops dispatch. Missing credit flags also block dispatch, even on a potentially usable plan. |
| Claude Code | [CLI sign-in status](https://code.claude.com/docs/en/cli-reference) is separate from [extra usage](https://support.claude.com/en/articles/12429409-extra-usage-for-paid-claude-plans). Require a first-party Pro or Max session. Reject expired or unreadable reported expiry. The adapter lacks a reliable pre-send percentage. A positive threshold excludes Claude. At zero require operator verification in the native client. A rejected or adverse usage event, including reported overage, pauses further starts until explicit clearance. A post-send warning cannot prevent the first charge. |
| Gemini | Require Google OAuth and a successful usage report with a single nonempty Gemini group and valid remaining fractions. Compare the smallest fraction. Pass `useG1Credits=false` according to the [Antigravity credit settings](https://antigravity.google/docs/cli/credits/). |

## Alternatives, evidence and reversal

Unbounded parallel starts concentrate demand. Fixed order always delays the same provider. A durable external queue would add ownership and restart policy before multiple jobs are supported. The in-process queue keeps only dispatch evidence durable. Slot rotation distributes starts for repeated identical selections without promising fairness across changing selections.

[Worker fixtures](../../scripts/check_scheduler.py) cover simultaneous clients, rotation, refusal, counter rollover, cancellation, duplicate IDs, partial loss and panel capacity. [Desktop automation](../../scripts/check_scheduler_ui.py) exercises saved limits and selected dispatch with fake clients. See [current results](../../PROJECT_STATUS.md). Provider enforcement, account changes outside the observed interval, real billing and general availability remain unverified.

Revisit these checks when a provider exposes enforceable included-only admission or changes its telemetry. Disable the affected route on incompatible signals. For multiple workers, replace per-profile coordination with shared reservations before lifting the lease. To roll back the schema, restore a trusted pre-upgrade backup to an empty profile with the older build and reconcile subsequent activity manually.
