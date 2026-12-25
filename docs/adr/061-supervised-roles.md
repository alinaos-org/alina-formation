# ADR 061 · One reviewed task per delivery

**2026-12-23 · Accepted for the Linux development preview · B13, B14**

## Decision

Keep [Formation](../42-develop.md) in control of who receives a task. A versioned role defines a name, default recipient, responsibilities and expected output. A user supplies the objective, constraints and acceptance criteria. Optional fields carry decisions, open questions, one contiguous passage from a completed original reply and one selected text or diff range. The worker constructs the complete message. The desktop displays those bytes before dispatch. Role text and incoming evidence carry no permissions.

Each send uses a fresh text session and a new review. One task can go to a single recipient or the same task can go to two or three distinct native subscription clients. The second case reuses the existing comparison reader and cited decision tools. Keep Ollama explicit and separate on this page. Keep Grok Build and arbitrary external tools on manual copy. The separate Mac lab still has its own gates. This decision grants no API or unattended access.

The active project owns immutable team revisions. Choosing a previous revision loads its saved fields. Changing a team produces a new revision based on the current head or an independent copy. Export only the portable team JSON. Never export the local family identity, approvals, authentication, private follow-ups or a working directory in that definition. Valid imports are editable drafts. Loading or saving a team cannot start a client.

## Failure handling and evidence

The [first engineering decision](../41-engineering-review.md) requires distinct unsent and uncertain states. Bind project, exact role, recipients, evidence, policy revision and time to a review. At submission, the [worker](../../local/src/develop.rs) rebuilds the packet and checks the bindings. Stage every selected turn, its model route, input links and the v2 receipt in one SQLite transaction before dispatch. A repeated identical command retrieves state. Changed content under the same request ID fails. A crash cannot authorize a later role. The worker checks each client's policy and account at the existing admission boundary. Another client's allowance cannot cover a denied route.

[Schema 23](../../local/src/v23.sql) introduces teams and role runs. [Schema 24](../../local/src/v24.sql) records the expected number of destinations. Archive checks validate the number, order, origins, packet hash, linked excerpts and remaining revision associations. Team removal preserves run history. Source withdrawal follows inherited file references within the project. Removing just a previous chat can leave a selected quote in a later task. A copied message is outside local withdrawal.

[Role tests](../../scripts/check_develop.py) use fixtures for delivery, quota refusal, expiry, replay, interruption, deletion and restore. [Group tests](../../scripts/check_develop_compare.py) verify identical independent inputs, citations and project-scoped cleanup. [Keyboard tests](../../scripts/check_develop_compare_ui.py) exercise comparison, a decision and a deliberate handoff from the second answer. No live provider behavior is inferred from fixtures.

## Alternatives and consequences

Forwarding whole transcripts would transfer unrelated conversation history. A persistent agent graph would need separate approval, scheduling and recovery policies. The chosen boundary permits direct work in a familiar native client and a small reusable role definition. It incurs a review at each stage and a byte budget on each packet. Provider sessions can still add their own framing.

## Reversal trigger

Disable any affected route if a client changes tool or payment behavior, if evidence is sent outside the reviewed scope, or if recovery can repeat an effect. Consider preapproved handoffs only with independently tested recipient, disclosure, revocation and spending controls.
