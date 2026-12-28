# 097 · Ask for changes to a finished result

**Date:** 2026-12-28 · **Status:** implemented. Extends [077](077-development-workbench.md) and [080](080-delivery-and-setup.md)

## Context

A finished run could be accepted or removed. Someone who read the change and thought "good, but name the wrong value in the error" had to put the result on a branch, switch their project to it and describe a new goal. The new run then knew nothing of the first one.

## Decision

`revise` takes a verified run and a note. It makes a new run and leaves the old one alone.

* **It starts from the finished files.** The new private copy begins at the same commit of the project and follows the earlier run through its checkpoints. The result is one patch against the project, with both changes.
* **It is measured from there.** "Before the change" means the finished result, not the project. A second set of criteria and every new attempt go back to the finished result too.
* **The note is the goal.** After it, each request states what was asked before, what was done and which files changed, and says to keep all that unless the two disagree. The reviewer sees the whole patch and all of the requests. It must not be who wrote the new change. It may be who wrote the earlier one, which was reviewed when it was made.
* **The owner's limits stay.** Without a new policy, the earlier one holds: allowed and closed folders, checks that must pass, attempts and requests. A result in parts or from a shift is changed as one piece, with at most the request ceiling of an ordinary run.
* **Rewritten tests are named.** Tests the earlier run wrote may be changed, because the note can call for it. The result lists every test file that lost lines, as it does for tests that were there before.
* **One commit for each request.** The branch holds the earlier commits exactly as the earlier run would have delivered them, then the new one. A branch that already holds the earlier result can be moved forward to it with `git merge --ff-only`. Formation moves no branch itself.
* **The earlier run is not needed afterwards.** It can be removed. Until then it is no longer counted among the results that wait for a branch, once the later one is verified.

## Alternatives

* **Reopen the finished run.** Its evidence would no longer describe what was accepted, and a failed second attempt would leave neither.
* **Begin a run at the delivered branch.** It needs a branch first, and the patch would hold only the second change.
* **Close the earlier tests**, as for the parts of a larger goal. A note such as "return a list instead" could then never succeed.

## Consequences

* The two runs each keep a private copy, so both count toward the limit of open copies for a project.
* The first checks run again on the finished result, which takes as long as they did.
* If the project has moved on, the new run still starts at the older commit, and says so when it ends.
* A queued change names the finished run, and the new run is made when its turn comes. That is one nullable column, so the workbench ledger is version 12 and an older Formation refuses to open it. Making the run at once needed no column, but it would hold a private copy for as long as it waits.
* A private voice or glasses session asks for a change through the queue, with the models, limits and daily count its owner set for new goals. The card names the finished result, and the confirmation is void if that result is no longer there.

**Reversal trigger.** Reconsider the fresh run if owners often chain more than a few changes and the repeated requests become too large to send.

**Evidence.** [`check_revise.py`](../../scripts/check_revise.py), with recorded replies, and one [live run](../benchmarks/2026-12-28/live-revise.json) with Claude Code on a small made-up project. [Project status](../../PROJECT_STATUS.md) lists the results.
