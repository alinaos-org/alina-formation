# ADR 001 · Own the decision and execution record

**Proposed · 2026-12-16 · Phase 1 ownership retained 2026-12-21 in [ADR 025](025-t3-extension.md). Revisit scheduling at P4.**

## Context

A provider session can hide added context, billing and tool actions. Formation needs direct model comparison and a durable account of what was authorized. [T3 Code](../02-competitive-research.md) already implements meaningful parts of the workspace.

## Proposal

Keep a single headless engine behind private IPC, with one versioned contract for CLI and desktop. Model, agent, tool and remote-task adapters are distinct. Persist snapshots, policy, usage and evidence locally. Keep plugins and workers outside the process. A T3 companion or extension remains viable if it can enforce the same invariants.

## Consequences and reversal

Ownership adds protocol, migration and supervisor work. It avoids requiring a particular agent server or cloud account. The [extension trial](025-t3-extension.md) tested stock T3 Code v0.1.17 against the cases below. Prefer reuse if the extension passes without a long-lived invasive fork. Revisit the scheduler using identical recovery tests against existing frameworks. The permanent interface remains open.

## Source walkthrough, 2026-12-16

Observed T3 revision 0ee5a0a, links accessed 2026-12-16. A synthetic case has two candidate requests, each reserving $0.06 against $0.10, and one later source revocation. These are expected behaviors for the trial, not executed results.

| Boundary | Existing evidence | What remains to prove |
|---|---|---|
| Declare a route | [Provider contract](https://github.com/pingdotgg/t3code/blob/0ee5a0a3c9e8f2a67fe5e92865aadad8735eb5b8/docs/internals/03_providers.md) isolates accounts by instance and distinguishes generic ACP from dedicated packages. | Can a supported extension mediate direct model requests and prevent unauthorized secondary calls without maintaining custom server patches? |
| Reserve and commit | [EventSink](https://github.com/pingdotgg/t3code/blob/0ee5a0a3c9e8f2a67fe5e92865aadad8735eb5b8/apps/server/src/orchestration-v2/EventSink.ts) performs transactional work and command receipt deduplication. [Usage](https://github.com/pingdotgg/t3code/blob/0ee5a0a3c9e8f2a67fe5e92865aadad8735eb5b8/docs/user/usage.md) describes history-based estimates. | Existing transaction is promising. A documented public hook for simultaneous pre-dispatch holds was not established. Both requests must be blocked as a pair unless the user changes the selection. |
| Cancel or recover | [EffectWorker](https://github.com/pingdotgg/t3code/blob/0ee5a0a3c9e8f2a67fe5e92865aadad8735eb5b8/apps/server/src/orchestration-v2/EffectWorker.ts) handles interrupted delegated work. [Architecture](https://github.com/pingdotgg/t3code/blob/0ee5a0a3c9e8f2a67fe5e92865aadad8735eb5b8/docs/internals/01_architecture.md) documents lost-process effects. | Terminate after a paid send. Demonstrate an uncertain hold surviving restart with no duplicate. |
| Withdraw and export | [Portable history](https://github.com/pingdotgg/t3code/blob/0ee5a0a3c9e8f2a67fe5e92865aadad8735eb5b8/docs/user/portable-handoffs.md) supports later retrieval of omitted messages. | Revoke one source. Verify later retrieval and derived summaries cannot reintroduce it. Export the approved remainder with missing-evidence markers. |

**Preliminary judgment.** The strongest reusable elements are the account scope, durable transaction and interruption semantics. A read-only companion can help with export. The reviewed interfaces do not establish end-to-end advance spending and disclosure control. Prioritize a small independent engine unless the executable trial demonstrates those capabilities through a stable interface.
