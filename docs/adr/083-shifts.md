# ADR 083 · Let Formation find the work

**2026-12-27 · Implemented in the Linux worker and the desktop · Checked with synthetic replies, and on live runs recorded in [chapter 49](../49-development-workbench.md#shifts-live)**

This builds on [split goals](081-split-goals.md), the [run queue](079-run-queue.md) and [checks outside the criteria](082-checks-outside-criteria.md).

## Context

Every run so far began with a goal its owner wrote. Someone had to find each fault, describe it and be there when a run stopped. The project's aim is a workstation that keeps improving a project within limits its owner set, without its owner.

## Decision

* **A shift is a run whose policy lets Formation find the work.** The goal only says what to look for. A model reads files it chose, the state of every granted check and the open tasks the files mark, and names improvements in order of value, each with a reason. An empty list is an answer.
* **Each improvement is an ordinary run**, on top of those that stood before it, with its own frozen criteria, tests, attempts and independent review.
* **What does not stand is left out.** It never stops the rest, and a later look is told not to propose it again.
* **What works goes on working.** Every check that passed before an improvement must pass after it, whatever its criteria name. An owner can also require checks in an ordinary run, by name.
* **The owner approves what was found, or says in advance that Formation may start by itself.** No model and no recorded reply can approve.
* **The owner's limits end it.** They are improvements tried (24 at most), time (24 hours at most) and model requests (256 at most). Nothing starts that the remaining requests could not finish, and one improvement may use at most 12. The time a shift was stopped or waited for its owner does not count. An improvement in progress when the time ends is finished first.
* **It looks again when a round is done**, at other files, until a look finds nothing, a round keeps nothing or a limit is reached.
* **It goes on without help, and repeats nothing uncertain.** A whole reply that was no use is asked for once more, then that improvement is left out. A request that failed on the way may have been counted. It is not sent again. That improvement is left out, and a second loss in a row stops the shift for its owner. A request that never left also stops it.
* **At the end every check runs on all of it at once.** There is no review of the whole, because each improvement was reviewed and there is no larger goal to judge them against. A correction at that point is reviewed.
* **One branch, one commit for each improvement with its reason**, after the owner confirms.

The ledger is now version 6, because an older Formation cannot read these policies.

## Leaving one out (added 2026-12-27)

[Two live trials](../49-development-workbench.md#shifts-live) gave results of which an owner might want most but not all. Until then the whole was kept or dropped, or the owner undid a commit by hand and tested the rest alone.

* **The owner can take improvements out of a verified shift that is on no branch yet.** At least one stays.
* **Git puts the others together again**, each as its own step, by the usual three-way merge. Git also calls it a conflict when two changes touch neighbouring lines, as when each adds a function at the end of a file. A [live batch](../49-development-workbench.md#formation-on-its-own-code-live) showed that this is common, so Formation joins those itself, line by line, where the order is certain. If two improvements change the same lines, nothing moves and Formation names both. No model resolves a conflict, because nobody would have reviewed the outcome.
* **Every check runs again on what is left.** If one fails, the finished work comes back as it was. The kept improvements were each reviewed, and their own changes are the same.
* **No model is asked,** and the shift does not look for more work afterwards.
* **It cannot be taken back once the rest passed.** The confirmation says so.

## Alternatives

* **A separate engine for unattended work.** It would repeat the recovery, limits and evidence that parts already have.
* **A branch for each improvement.** Later ones could not build on earlier ones, and the owner would have to combine them. Separate commits already let an owner drop one.
* **Asking for all the work at once.** The first list would be out of date after a few changes, and one look cannot read a whole project.
* **Letting a shift add the branch itself.** Rejected for now. The owner's confirmation is one key, and it is the point where the work reaches the repository.

## Consequences

An improvement that relied on another without a test for it can lose something when the other is left out. The checks are what decides.

A shift can find only what the models see in the files they choose and what a test can show. It will miss faults, and it can spend requests on improvements that are small. The review of each improvement is one model's opinion. A project whose checks are weak gets weak protection, whatever the review says.

Private copies of each improvement are kept with its evidence until the run is removed, so a long shift uses a share of the 100 copies a project may keep.

## Reversal trigger

Remove the choice to start without asking if owners often drop what shifts deliver, or if a shift breaks something its checks did pass on. Review the whole again if improvements that stand alone turn out to conflict.
