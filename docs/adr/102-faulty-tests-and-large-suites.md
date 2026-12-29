# 102 · Faulty tests, large suites and files that are not text

**Date:** 2026-12-29 · **Status:** implemented in Linux preview. Extends [087](087-tests-that-were-already-there.md) and [101](101-less-good-work-lost.md)

## Context

More published projects were tried after [the first fifteen](093-real-projects.md). Three rules that suit small projects stopped useful work on larger ones.

* Leaving out failing tests gave up at 40 failures. In pyiceberg and fastmcp more than 40 tests fail for want of packages, while thousands of others pass.
* A model that asked for one audio file among its evidence had its whole reply refused. That cost two improvements in one night.
* The tests for a goal are frozen before the change is written, and nobody can edit them. In pyiceberg both new test files were broken themselves. One used a stand-in without a method that the code calls. The tests of the other failed while they set up their table. No change could pass, and every attempt was spent.

## Decision

* **In a large pytest suite, whole files are left out.** This starts when more than 40 tests fail. Where the command would exceed its 64 words, whole folders are left out. It is offered only if at least twice as many tests pass without them as were seen failing. The note gives both numbers, and nothing is granted until the owner confirms.
* **A file that cannot be shown is left out of the evidence.** It may be missing, too large or not text. The journal names it. The reply is refused only if no file is left.
* **A declined change can send the tests back once.** The proposer is told to decline when a test cannot pass whatever the code does, and never to change the code to suit a test's setup. Formation then asks for the criteria again with that reason and the last output.
  * The new criteria are measured on the untouched code like the first.
  * The declined attempt still counts.
  * A run gets one second set of tests, for this reason or for those in [101](101-less-good-work-lost.md), and never one for each.
  * The reviewer is told that the first tests were withdrawn, and why, and is asked whether the new ones still show that the goal is met.
  * Criteria that a person or a session wrote are never replaced this way.
* **CMake's missing libraries are named,** and so are up to twelve missing Python modules.

## Alternatives

* **Let the proposer edit the tests.** Whoever writes the change could then weaken what judges it, unseen.
* **Ask for new tests after every failed attempt.** Most failed attempts are the change's own fault.
* **Raise the limit of 40 tests.** A command holds 64 words, and a list that long is no easier to judge.
* **Leave failing tests out through a pytest plugin.** It would put Formation's code into the project's test run.
* **Refuse the evidence and explain.** The model is asked again only if requests are left, and it chose the same kind of file twice.

## Consequences

ADR 101 kept a file of tests closed, so that no proposer could open the criteria by touching it. That still holds. A proposer can now cause one new set of tests by declining, which costs it an attempt. The same model often writes both, so the reviewer is the guard, and the run's journal shows it to the owner. Files left out of a large suite can hide a regression that a single left-out test would not.

**Reversal trigger:** a verified change whose second tests turn out to be weaker than the first, or an owner misled by a check with whole files left out.

## Evidence

[The trials without a model](../benchmarks/2026-12-29/projects-tried.json), [the live shifts](../benchmarks/2026-12-29/live-real-projects.json) and [the table](../49-development-workbench.md#more-real-projects).
