# 098 · Bring a finished result up to date

**Date:** 2026-12-28 · **Status:** implemented. Extends [097](097-changes-to-a-finished-result.md) and [080](080-delivery-and-setup.md)

## Context

A run works on the commit its project was at when it began. After a night there can be several finished results. Merge the first, and every other one belongs to an older commit. Formation said "bring the patch forward first" and left that to the owner. Nothing had tested the change on the code it would join.

## Decision

`refresh` takes a verified run and makes a new one on the commit the checkout is at now. The old run stays as it is.

* **Git makes the same change again.** Each commit of the result is merged onto the new commit in a private copy, in order. Changes to neighbouring lines are put together line by line, as when an improvement is left out. Commits the project already holds are dropped, and if it holds them all, Formation says so.
* **The checks decide again.** Every granted check runs on the new commit alone and then with the change. The checks that the result had to pass before must pass there.
* **Nobody is asked while the change is the same.** The two patches are compared without their line numbers. If they are equal, context included, the earlier review stands and the record shows it. If they differ, the policy's review rule applies and the run waits for a reviewer, who cannot be anyone who wrote the change.
* **When both sides changed the same place, nothing is made.** Formation names the file. The owner can then ask with `redo` for the goal to be done again on the new commit, by a model that is shown the earlier patch. That is an ordinary run, with new criteria, and it asks no one before the owner sends the first request.
* **A failure costs nothing.** If the checks do not pass, the new run ends unverified and no correction is asked for.

## Alternatives

* **Move the finished run itself.** Its evidence would no longer describe what was accepted.
* **Always ask a reviewer.** With several results after each merge, most requests would repeat a review of the same lines.
* **Never ask one.** A merge can put a change into code its reviewer never saw. Lines around the change are the cheapest sign of that.
* **Let a model solve each conflict in place.** The result would carry criteria and a review for a change that no longer exists.
* **Do it for every result as soon as the project moves.** It would run checks for results the owner may not want, at a time they did not choose.

## Consequences

* A change elsewhere in the project can alter what the change means without touching the lines around it. Only the checks can notice that.
* A moved result counts as one run with a private copy of its own.
* It must be asked for. `formation refresh --all`, or Ctrl P in the list of runs, asks for every finished result, one after another. The worker does this in one request, `refresh_all`, so that the command and the window behave alike.
* A result whose delivered branch the project already contains is no longer called behind.
* The record of who writes well is not changed by a moved result, because nobody wrote anything.

**Reversal trigger.** Ask for a review every time if a moved result that passed its checks turns out to be wrong because of code its reviewer had not seen.

**Evidence.** [`check_refresh.py`](../../scripts/check_refresh.py), with recorded replies, and one [live run](../benchmarks/2026-12-28/live-redo.json) that was done again after a conflict. [Project status](../../PROJECT_STATUS.md) lists the results.
