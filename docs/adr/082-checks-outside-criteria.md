# ADR 082 · Watch the checks that the criteria leave out

**2026-12-27 · Implemented in the Linux worker and the desktop · Checked with synthetic replies, and live as recorded in [chapter 49](../49-development-workbench.md#checks-outside-the-criteria-live)**

This adds to [ADR 077](077-development-workbench.md) and [ADR 081](081-split-goals.md).

## Context

The criteria of a run name the checks that must pass. A model may leave out a granted check, and is asked to when that check already fails for an unrelated reason. Two live runs on published Rust libraries left out lint and format this way. Nothing then ran those checks after the change. A change could add faults to them, or break a passing check that the criteria did not name, and nobody was told.

## Decision

* **Run them once the others pass.** Formation runs every granted check that is outside the criteria and that passed or failed on the untouched code. It does this for each change that passes its criteria, before the review.
* **Compare output, not only results.** A check that failed before and after shows the lines it printed only after the change. Numbers are ignored and repeated lines are counted, so a fault that moved is not new and a second fault of the same kind is.
* **Inform, never decide.** The result reaches the owner in the window, by voice and in the evidence. The reviewer sees each check that may be worse and can reject the change for it. The next attempt then gets the new lines as well.
* **Compare a part with the code it started from,** and the whole of a split goal with the original.

## Alternatives

* **Let a worse check fail the run.** Comparing text is a guess. A line can change without a new fault, and the owner has not said that this check is required.
* **Read each tool's own fault format.** It would be more exact, and would need code for every tool and version.
* **Add every passing check to the criteria.** This would also catch a broken check. It would let a slow or unrelated check block a run that the criteria did not tie to it. An owner's list of required checks is the better answer and is still to be built.

## Consequences

* A run takes longer by the time these checks need, for each change that passes.
* A verified run can still carry a worse check. The status says so in words.
* A tool that stops at its first failing file can hide a new fault behind an old one.
* The comparison covers the last 64 KiB of output and says when more was cut. It is skipped when the owner turned off trying the checks first.

## Reversal

If the shown lines are mostly noise in real use, compare results only, or read the formats of the few tools that matter. If owners keep rejecting verified changes for this reason, make the checks required.
