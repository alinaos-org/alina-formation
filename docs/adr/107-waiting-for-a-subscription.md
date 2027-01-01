# 107 · Waiting for a subscription to have room

**Date:** 2026-12-31 · **Status:** implemented in Linux preview. Extends [079](079-run-queue.md), [084](084-going-on-alone.md) and [006](006-provider-policy.md)

## Context

A subscription client has windows of some hours and of a week. When Claude Code reported a full window, Formation paused that client until its owner looked at billing and cleared it by hand. One limit at midnight could end a night of work. The pause was right for a sign of paid use and wrong for a window that empties by itself. Both were stored as the same yes or no.

## Decision

* **Two kinds of pause.** One has a time at which it ends. The other waits for the owner, as before. A pause for the owner is never turned into one that ends.
* **Only the plan's own window makes a pause that ends.**
  * Claude Code: it refused the request over a 5-hour or weekly window, with nothing about overage.
  * Codex: a window is used up, or its reserve is reached. Credits are known to be absent and no spending limit was reached.
  * Gemini: a window has no more than the reserve left.
  * Grok Build: its report, read before every question, says the plan is used up, or nearly used while pay-as-you-go is on ([ADR 103](103-models-from-any-provider.md)). Nothing was sent. Formation reads the report again after an hour, which is free. Extra usage that was billed still waits for the owner.
  * Overage in use or allowed, credits, a workspace limit and a report that Formation cannot read still wait for the owner.
* **The time is the provider's own,** plus one minute for the difference between two clocks. Without one, the client is asked again after an hour. A time more than eight days away is not believed.
* **A nearly used Claude plan keeps the answer that is arriving.** Formation then leaves it alone until the reset, unless Claude Code also says that overage is refused. In that case it goes on until the plan itself refuses.
* **Free news ends a wait early.** Codex and Gemini report their quota without a model request. A usage check that finds room ends their timed pause. Claude Code reports only during a request, so its pause lasts until the reset.
* **A refused request is given back to the run.** No model answered it. It still counts in Formation's own daily count, because it was sent. A request that ended in any other way is never repeated.
* **The run goes back into the queue and goes on by itself.** This holds for work from the queue, and for a run started directly if its owner agreed to all its remaining requests. The timer picks it up when it is on. Otherwise one worker stays for it until the computer is turned off.
* **In a [race](106-race-several-models.md) the models with room go on.** A change that stands does not wait for a model without room. Otherwise the race waits for the first of its models that has room again.
* **The owner's own daily limit ends the same way,** at midnight UTC, when the count starts again.
* **Waiting never turns into paid use.** An API account is no substitute for a full plan. It answers only where the owner named it, as [ADR 006](006-provider-policy.md) and [automatic choice](../49-development-workbench.md#let-formation-choose-the-model) already say.

With `auto`, another subscription that the run may use takes over at once. The run waits only when none is left, for the first that has room again.

## Alternatives

* **Try every quarter of an hour.** Each try of Claude Code sends the project text and counts as a request. The client says when its window resets.
* **Clear every pause at the reset, also one for overage.** A reset does not undo a billing setting.
* **Keep the worker asleep inside the request.** A lost worker would leave a request whose outcome is unknown, and the run would hold its lock for hours.
* **Send the request elsewhere.** The owner chose who may read the project and what may cost money.

## Consequences

The library moves to schema 34 with two more columns. An older Formation refuses it, as with every schema change. A run started directly can now appear in the queue. Stopping the run, or removing its entry, ends the wait.

The reading of Claude Code and Codex comes from what the installed clients document in their own types. No real limit was reached for this work, so the first real one is still a test. The reset time in Gemini's report was not seen in real output. If it is missing or written in another way, Formation asks again after an hour.

**Reversal trigger:** any paid use that began while a run waited, or a provider that counts a refused request against the next window.

## Evidence

[`check_resume.py`](../../scripts/check_resume.py) uses synthetic clients only. It covers a known and an unknown reset, four signs of paid use, a nearly used plan, a lost worker, a stop, an owner who ends the wait early, another subscription that takes over, a Codex plan that is full before and during a request, and a race in which one model or nobody has room.
