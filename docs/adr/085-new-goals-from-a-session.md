# ADR 085 · Start new goals from a private session

**2026-12-27 · Implemented in the Linux worker, the private session host and the desktop · Checked with synthetic clients and one live run. Not tried with a microphone or on physical glasses**

Until now a private voice or glasses session could read, stop, resume, approve and deliver a run, and start work its owner had saved to repeat. It could not describe anything new. An owner away from a screen could follow the work, and not begin it. That left the largest gap in [monitorless computing](075-monitorless-computing.md).

## Decision

* **The owner decides on a trusted screen, for each project.** They choose who answers, who reviews, the limits of one goal and how many goals a day. It is off until then. A second opinion is required.
* **A session adds only the goal.** `Start work on`, followed by the goal in the owner's words. It cannot name a model, a limit, a check or a file.
* **Everything is read back before anything is sent.** The card holds the goal as it was understood, who answers and reviews, the most requests and how many goals started today. Only the host's own confirmation starts it. Words never do.
* **What was heard is what runs.** The confirmation names the exact arrangement. If the owner changed it in between, the session closes and nothing starts.
* **The daily count is kept apart from the queue.** Removing a run, or turning this off and on, does not give the day a new start.
* **It is an ordinary queued run after that.** It works in a private copy with the checks already granted, waits for power and memory, and stops with `Stop the queue`. Nothing reaches a branch until the owner asks.
* **Starting one piece of work ends a stop.** Without this, an owner who said `Stop the queue` could not start anything until they were back at a screen. The card says so first. Work that a stop left in the queue waits for its owner.

## Hearing the results (added 2026-12-27)

A night can end with several finished changes, and a session could reach only the newest one.

* **A list with numbers that stay.** `Results` numbers the verified changes that are not on a branch. The numbers belong to that session's list, so a change that finishes meanwhile never makes "result two" mean something else.
* **The model's description may be heard.** Without it an owner cannot tell what they would keep. It is one short text, labeled as the model's own words, held to the same rule as a goal and never treated as an instruction. Source, patches, file contents and check output still never reach a card.
* **One change for each confirmation.** `Put result two on a branch` opens the same review as before, with the goal and the branch name. There is no command that keeps them all.

## Alternatives

* **Let the session choose the model and the limits.** More words to hear and confirm, and a misheard number could cost money.
* **Use the choices of the last run.** Simpler, but the owner would never have decided that for work started away from the screen.
* **No daily limit.** Each start is confirmed, so a limit adds little against a careful owner. It bounds what a lost or borrowed pair of glasses can use up.
* **Accept a goal without reading it back.** Dictation is often wrong in exactly the words that matter.

## Consequences

* A goal is at most 420 plain characters. A longer one needs a screen.
* A goal with a credential, a home directory path or hidden characters is refused, as in every session command.
* `Stop the queue` now also holds what was approved ahead of time and had not started.
* The workbench ledger is version 8.

## Evidence

On 2026-12-27 two session commands took a goal to a verified change on a branch, with Claude Sonnet 5.6 answering and Claude Haiku 5.5 reviewing. It used 4 requests and 17 seconds, and a hidden test passed. The commands were sent as text. [Record](../benchmarks/2026-12-27/live-session.json).

## Reversal trigger

Turn this off by default for a glasses format if a wearer test shows that people confirm goals they did not mean.
