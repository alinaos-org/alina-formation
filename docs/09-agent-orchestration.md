# 09 · Agent orchestration

**First supervised slice · 2026-12-23.** [ADR 061](adr/061-supervised-roles.md) implements one deliberate handoff at a time. Start in [Develop](42-develop.md). One role can use a single connection or a set of independently admitted subscriptions. Each next role gets a separately reviewed input. [Group review](adr/070-reply-passages.md) brings exact passages from two to four completed replies into a new role. No result automatically triggers the next step. [External returns](adr/064-manual-developer-tools.md) are unverified, have no execution grant and cannot affect performance estimates. The workflow graph below remains a design.

**Minimal execution path · 2026-12-23.** A deterministic detector and paired comparisons can advise a single selection. The [history experiment](adr/034-shadow-routing.md) issues no reviewer call and cannot extend grants. [Fair subscription starts](adr/035-subscription-queue.md) handle changing subsets. [Local scheduling](adr/041-serial-local-comparisons.md) can wait for a client return and recheck the second selected model. These decisions need neither a planning model nor a workflow graph. For [blocked client input](adr/049-supervised-clients.md), preserve the difference between a stop request, process exit and unknown remote settlement. Never infer an alternative authorization from an interrupted recommendation.

**Evidence, accessed 2026-12-16.** [Scaling agent systems](https://arxiv.org/abs/2512.08296v3) studied 260 configurations over six benchmarks. Relative performance ranged from +80.8% on decomposable financial reasoning to −70% on sequential planning. [ProgramBench team allocation](https://arxiv.org/abs/2610.17471) reports high team costs and strong results for delegating planning alone. [Debate controls](https://arxiv.org/abs/2609.35875) compare smaller models at equal generation counts. Debate can consume more tokens and time without beating voting. These results are task- and model-dependent. See [research notes](research/orchestration.md) for limits and alternative frameworks.

## Modes as policies over one run model

| Mode | Shape and default | Failure behavior |
|---|---|---|
| Single | One route, one conversation branch. Default for sequential work. | Retain partial text and indicate uncertain billing. Retry makes a child attempt. |
| Parallel | Freeze shared inputs, schedule independent branches with separate queues. Blind labels optional. Select excerpts or compose manually. Optional merge and evaluator are separately priced steps. | Cancel one lane or all. Mark missing and non-comparable responses. Never silently substitute another provider. |
| Relay | Author a [packet](11-context-and-memory.md), review disclosure, then start the next step with only approved inputs. | If a required source is stale, block or issue a revised packet. Automation needs an explicit transition rule. |
| Formation | Resolve versioned roles to routes, workspaces and dependency graph. Apply per-role limits within run limits. | A blocked prerequisite cannot satisfy a required edge. Independent steps may continue under declared failure policy. |
| Council | Independent proposals, optional anonymized review, evidence check and synthesis. | Quorum failure or unresolved critical evidence yields an inconclusive result with reasons. |
| Autonomous | Full autonomy can plan, delegate, execute, spend and deliver without prompts under the [configured policy](adr/007-autonomy.md). | Any expanded authority, additional budget, repeated failure or stale base parks the run for review. |

### Reusable Formation

A revision includes stable ID and parent, role IDs, display names, responsibilities, instructions and revision, provider/model selector, settings, tools and permissions, memory scopes, context policy, working directory handle, limits, completion predicate, dependencies and review quorum. Import and export deterministic JSON with secret-free binding names. Save edits as new revisions. Duplicate with new identity and unbound grants. Diff routes, costs and authority separately from prompts. Revalidate every import including nested workflows. A role never grants itself access.

A practical first template is a planner, an implementer and a reviewer. The planner produces acceptance tests. The implementer receives the plan and approved files. The reviewer sees the requirements, patch and test evidence without the author's rationale until its initial verdict is locked. Require a distinct attempt and disclose shared model families. Limit repair to one iteration by default. A seven-step Relay can be expressed by chaining plan, architecture, design, implement, review, repair and evaluation packets.

## Execution semantics

```mermaid
stateDiagram-v2
  [*] --> Pending
  Pending --> Blocked: unmet conditions
  Blocked --> Pending: approved or ready
  Pending --> Reserved: budget and policy pass
  Reserved --> Running: committed dispatch
  Running --> Verifying: result saved
  Verifying --> Succeeded: checks pass
  Verifying --> Failed: checks fail
  Running --> Failed: definite failure
  Running --> Stopping: stop or deadline
  Stopping --> Cancelled: local shutdown confirmed
  Stopping --> Uncertain: remote status unknown
  Running --> Uncertain: lost acknowledgement
  Uncertain --> Verifying: result recovered
  Uncertain --> Failed: reconciled failure
```

A queued attempt may be cancelled before sending and its reservation released. A terminal attempt is immutable except for billing adjustments and referenced-content deletion. Retry creates a linked attempt. A run aggregates required steps, optional failures and any unresolved effects. Separate outcome from billing status.

* Schedule topologically with fair queues per project, per-route concurrency and token limits. Start with two concurrent requests and a single local inference request unless capacity is known. Show queued time separately. Acquire workspace and budget atomically before dispatch.
* Reserve worst-case charge for priced categories, including reasoning and tool allowances. Use integer arithmetic and round up. A run with 100 cents left and two 60-cent upper bounds cannot start both. Return a visible choice to reduce output or drop a lane. Non-metered plans use request and wall limits. Unknown prices fail strict monetary policy.
* Retry only proven-safe operations, respecting provider backoff with jitter, a deadline and bounded attempts. A disconnected paid generation is ambiguous. Reconcile using a provider ID where supported. Never auto-resubmit because a stream stopped. Side effects require downstream deduplication or a human decision.
* Cancel is high priority. Revoke new tool grants, signal adapters, terminate supervised descendants after grace, and account for late usage. Preserve late outputs as quarantined evidence. No completion can revive cancelled dependencies.
* Autonomy levels are observe, propose, execute approved scope and full autonomy within an expiring mandate. The user sets time, cost, tool, node, parallelism, iteration and plan-revision limits. Stop on exhausted limits, two identical failed transitions or a review deadlock. No self-renewal. Resume with a new authority check.

## Council protocol

1. Pin the question, scoring rubric, required evidence and budget before generation. Lock individual answers before showing any peer text. Preserve original content and routing provenance separately.
2. Remove explicit names where possible. Randomize presentation independently per reviewer with recorded seeds. Omit self-evaluation. Style may reveal identities. Test reversed order and a hidden repeat to estimate instability.
3. Verify deterministic tests and cited evidence first. For comparable discrete answers use a predefined majority with abstention and no tie-breaking by chair. For design tradeoffs keep a per-criterion pairwise table, ties, cycles, nonresponses and reviewer rationale. Weighting by reputation is experimental and requires held-out calibration.
4. A synthesizer links each recommendation to evidence and records dissent verbatim by reference. If tests disagree with votes, prioritize reproducible failures. If critical disagreement remains, present options to the user. A model judge cannot grant authority or approve its own work.

**Decision rule.** Default to the least costly policy meeting [evaluation gates](17-testing-and-evaluation.md). Consider a second independent plan when ambiguity is high. Avoid debate for a serial migration where the next action depends on a single observed state.
