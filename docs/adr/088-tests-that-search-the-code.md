# 088 · Tests that search the code

**Date:** 2026-12-27 · **Status:** implemented in Linux preview

## Context

Formation asks for tests before it asks for a change. A test has to fail on the untouched code and pass on the changed code. On [its own window](../49-development-workbench.md#formation-on-its-own-window-live) Formation made eight sound changes, and seven of the tests behind them did not run the window. They read its source file and looked for certain words. Such a test fails before, passes after, and goes on passing whatever the code does. The checks could not object, and the independent reviewer did not.

## Decision

* **Formation looks for such tests itself.** It reads the tests a model proposes and finds the ones that open one of the project's own code files as text. This is a fixed rule and no model takes part.
* **It asks once for a better test.** The request says what is wrong, shows the line and suggests moving the decision into a function that a test can call. This costs one more request to a model.
* **If the same kind of test comes back, it is kept and marked.** Sometimes nothing can run the code. The status sentence and a session's card say how many files, the evidence names them, and the reviewer is told that their passing shows nothing.
* **The first request says so too.** A model is asked for tests that run the code before it writes any.
* **Reading and then running is fine.** Some projects load a file and evaluate it. Reading data is fine too, and so are lines that were in the test before.

## Alternatives

* **Refuse such tests always.** Work on code that nothing can run would then never finish, or a model would find a wording that the rule misses.
* **Break the change on purpose and see whether a test notices.** This would say more. It needs a run of the checks for every broken version, which takes minutes in a compiled project. It is the next step if this rule misses too much.
* **Leave it to the reviewer.** The reviewer accepted all seven.

## Evidence

The rule was tried on all 59 sets of tests that models wrote in the [recorded live runs](../49-development-workbench.md#live-trials). It named the seven bad ones in Formation's window and nothing else. The sets from other projects were compared with Formation's file names only, so they say little about false alarms there. Its unit tests cover other languages. In `check_cycle.py` a test of this kind passes on a function that returns the wrong number, and the result says what kind of test it was.

## Consequences

* The rule knows the usual ways to read a file in common languages. A test that builds a file name from pieces, or starts `grep`, is not found.
* A legitimate check of the project's own text, such as a test that every module has a licence line, costs one extra request and is marked. The owner can ignore the mark.
* Only the tests in the frozen criteria are looked at. Tests that come with a change are not evidence for it.

## Reversal trigger

Replace the rule with deliberate breakage if tests that prove nothing keep getting through, or drop the extra request if it seldom leads to a better test.
