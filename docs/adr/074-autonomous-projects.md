# ADR 074 · Coordinate persistent projects with bounded, verified improvements

**2026-12-23 · Owner direction accepted · Architecture proposed for B16–B20 and B23**

## Decision

Preserve the [local-first workstation](../01-product-vision.md) and make the project the durable unit of work. The owner can define success, provide feedback and set standing limits once. In autonomous mode models plan, implement, review and repair within those limits. Routine human code review is unnecessary. Prefer correctness and measured speed and resource efficiency over how readable the implementation is to a human. Preserve observable behavior, repeatable checks, source and rollback.

Three choices from the design interview set the defaults for this mode.

1. After success, try measurable improvements in finite rounds, then sleep until relevant evidence or direction changes.
2. A qualified project configured for releases should deploy a qualifying artifact automatically. Without that configuration, retain a private verified result.
3. Select Rattle automatically where target and workload benefit, with a per-project override. Its present research status limits it to [controlled experiments](../46-rattle.md). A release setting cannot make an unqualified toolchain eligible.

This records product intent. [ADR 007](007-autonomy.md) still separates autonomy from spending and [ADR 006](006-provider-policy.md) governs eligible accounts. An existing personal subscription, a project document, a model answer or a template cannot grant unattended access. Today the only implemented project control is [ADR 073](073-project-goals.md) and today's metered allowance remains zero.

## Proposed implementation

* Keep one authoritative event history per project and exactly one current coordinator lease. Offer an always-on coordinator with short-lived remote builders for heavy work. Keep the desktop usable offline. It can sync queued feedback with conflict detection. A local replica cannot dispatch while a remote owner may hold the lease.
* Give each candidate the goal revision, baseline, target, evaluator and policy identities. Freeze the acceptance suite before optimization. Models may author tests and challenge the specification in separate contexts. A candidate must not edit its own evaluator. Require independent machine evidence even if every reviewer agrees.
* Version goal amendments separately from evidence. An authenticated owner edit changes requirements. A model may file a proposed amendment. New data may invalidate a result and restart work without changing the contract.
* Bound attempts, compute, allowance, disclosure of evaluation results and elapsed time. A budget stop overrides a request to keep optimizing. Persist wake conditions. Deduplicate new events and reconcile in-flight effects before considering retries.
* Recheck the current lease, permissions, destination, artifact identity and rollback readiness immediately before an external effect. Release through a preconfigured target with a health check and automatic recovery. An unknown effect remains unresolved until checked. An owner stop prevents new work and does not assert that a remote job stopped.

## Alternatives

A separate perpetual prompt in each tool duplicates authority, cost and work. A laptop-only coordinator cannot progress through power-off. A hosted-only product breaks standalone use and makes credentials and connectivity prerequisites. A model vote without an independent check cannot detect a convincing answer to the wrong question. Mandatory manual review in every round contradicts the use case.

## Evidence, consequences and reversal

The [workflow and provider study](../45-persistent-projects.md) records the independent critique, provider limitations, numeric trial defaults and failure tests. The [language experiment](../46-rattle.md) uses two small contracts to distinguish correct behavior from faster execution. Neither qualifies arbitrary code, unattended subscriptions, deployment or remote custody. The [round experiment](../46-rattle.md#experiment-4--when-to-stop) checks two pure decisions and a temporary journal. Validate the full controller in replay before it has live side effects. Keep the existing [fixed disposable test](072-fixed-patch-test.md) and [checked patches](063-checked-patches.md) as lower-risk evidence.

Reconsider the coordinator if durable replay cannot exclude duplicate work, if resource savings disappear after transfer or if no acceptable hosted route exists. Disable a release path on unknown outcomes, rollback failure, goal drift or an unqualified checker. Revisit automatic language selection when verified targets, real application measurements or the upstream deployment warning change.
