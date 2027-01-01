# 106 · Race several models on one goal

**Date:** 2026-12-31 · **Status:** implemented in Linux preview. Extends [077](077-development-workbench.md) and [081](081-split-goals.md)

## Context

Formation could [compare answers](../reference.md) from several assistants, and [choose one model](092-automatic-model-choice.md) for each request of a run. It could not give one goal to several models and keep the best finished change. An owner who wanted that had to start several runs, where each wrote its own tests. Their results then could not be compared, because each had been measured against something else.

## Decision

* **One goal, one set of tests.** A race reads the files, freezes the criteria and measures the untouched code once. Then each model gets a run and a private copy of its own, at the same frozen checkpoint. No racer is told that others are at work.
* **2 to 4 exact models, which the owner names.** An automatic choice cannot race, since nobody could say beforehand who is asked. A race is for one change, so it excludes split goals and shifts.
* **Requests go out at the same time. Checks take turns.** A race then needs no more memory for its checks than one run, and no change is measured while another loads the computer.
* **One ceiling covers everyone.** It must allow at least one change and its review for each model. What is left after the criteria is divided equally, so a racer that is slow or often wrong cannot use up what the others need.
* **Measured facts decide, in a fixed order.** A change has to pass every check and the review rule first. Of those that do, the kept one has, in this order: fewer checks outside the criteria that got worse, fewer earlier tests rewritten, a reviewer's approval, fewer changed lines. Among equals the owner's order decides. The journal and every view say what decided it. No model judges the race.
* **A racer's change is reviewed by another model:** the reviewer the owner named, else whoever answers for the run, else another racer.
* **The owner has the last word.** Any other change that stands can be kept instead until the result is on a branch, and that can be changed again. Nothing is measured again, because the files are the ones its checks ran on.
* **A model that fails, is taken out or is lost never ends the race for the others.** Once one change stands, racers that cannot go on without the owner no longer hold it up. While none stands, they wait.
* **An uncertain request is never repeated by itself.** The others go on. If nobody else can, the owner is asked.
* **Tests that are in every racer's way are asked for once more,** under the rule in [102](102-faulty-tests-and-large-suites.md). All racers then start again on the new ones.

## Alternatives

* **Let a model pick the winner.** It would cost a request, could favour its own style and could not be repeated.
* **Independent runs, compared at the end.** Each would freeze its own criteria, so passing would mean something different for each.
* **Run the checks at the same time.** Time limits and memory would then depend on who else is running, and a slow moment could fail a sound change.
* **Stop at the first change that passes.** It is cheaper and rewards speed alone. The owner can still end a race early by keeping a change that stands.
* **Merge the best of each.** The result would be a change that nobody wrote, tested or reviewed as such.

## Consequences

* A race of two asks for about twice as many requests as one run, and needs a private copy for the run and each racer.
* Fewer changed lines is a plain measure. It can prefer a terse change over a clearer one. The size, the description and the reviewer of each change are shown beside it, and the owner can keep another.
* A ledger that holds a race cannot be opened by an older Formation. The ledger's version is raised for that.
* `scripts/check_race.py` covers the choice, the owner's own choice, failure, a racer taken out, a stop, lost workers, uncertain requests, the ceiling, the queue and delivery with synthetic clients.
* One [live race](../49-development-workbench.md#a-race-live) kept the smaller of two sound changes. It is too little to say whether the order picks well.

## Reversal trigger

Change the order if owners often keep another change than the one Formation kept. Let checks run at the same time once their limits no longer depend on what else runs.
