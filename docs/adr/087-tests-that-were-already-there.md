# 087 · Tests that were already there

**Date:** 2026-12-27 · **Status:** implemented in Linux preview

## Context

A run is verified by the project's own checks. A [live trial](../49-development-workbench.md#shifts-live) on a Python library showed two ways in which earlier tests decide what that is worth. One improvement changed what an existing test expected. All checks passed, and Formation's result did not mention it. In another environment 7 of 4,443 tests failed on the untouched code, so the one granted check failed and no run could start.

## Decision

* **A result says when the kept change removes or rewrites lines in an earlier test file.** Formation works this out from the kept patch, so it needs no model and also holds for runs made before this. The status sentence and a session's card give the number of files. The window and the evidence name them.
* **It informs and does not block.** Changing an expectation is sometimes the point of a goal. The owner decides, having been told.
* **Only lost lines count.** Added tests are ordinary. A file counts as a test by the usual names and folders, or because the run's criteria edited it.
* **Tests that already fail can be left out, by the owner.** On request Formation runs the granted `pytest`, `cargo test` and `go test` checks on a private copy, reads the names of the failing tests and proposes the same commands without them. It proposes only what then passed. The proposal is reviewed and granted like any other.

## Alternatives

* **Refuse any change to an earlier test.** Honest work often has to correct one. Models would work around it or give up.
* **Trust the reviewer to mention it.** It did here, as one finding among six, where a person hearing the result would not meet it.
* **Compare failing tests before and after, and accept the same failures.** It would keep those tests in view, but every test tool reports differently, and a check would then pass with failures in it. A check that passes or fails is easier to trust.
* **Leave failing tests out without asking.** It would narrow the evidence without the owner knowing.

## Consequences

* Moving or reformatting lines in a test file is reported too. Formation does not judge whether an expectation changed.
* Tests inside a source file are recognised only when the criteria edited that file.
* Test output comes from the project and is not trusted. It can only cause a test to be proposed for leaving out, and the exact command is shown before it is granted.
* Cargo and pytest leave out by part of a name, so a test whose name contains a left-out name is left out too. The proposal says so.
* If more than 40 tests fail, nothing is proposed. The setup is then more likely to be wrong than the tests.

## Reversal trigger

Compare results test by test if owners often need the tests that were left out, or if the notice about rewritten tests is shown so often that they stop reading it.
