# 099 · Lose less good work

**Date:** 2026-12-29 · **Status:** implemented. Extends [077](077-development-workbench.md), [083](083-shifts.md) and [098](098-results-follow-the-project.md)

## Context

[Four live nights](../49-development-workbench.md#nights-and-the-mornings-after-live) put 21 pieces of work through the queue. In the first three nights, four were lost or wasted for reasons in Formation and not in the model:

* Two shifts on one project found the same fault, because neither knew of the other.
* A third attempt brought back the fault that a reviewer had named in the first. A new attempt was told only what the last one did wrong.
* Two good sets of tests were thrown away because a line was not wrapped as `cargo fmt` would.
* One set of tests lived in the source file that had to change. Freezing the tests froze that file, so no attempt could succeed.

## Decision

* **An attempt sees the last change and every earlier rejection.** The change is given as a patch of at most 32 KiB.
* **A shift is told of the project's other runs,** with what each improvement is, also when the result is not in the project yet.
* **Formation formats what a model wrote.** Where the owner granted `cargo fmt --check`, `rustfmt --check`, `ruff format --check`, `black --check` or `prettier --check`, and that check passed on the untouched code, the same program runs without the flag in the same sandbox. Formation takes back only files that the reply wrote. The formatted text is what gets frozen, checked, reviewed and delivered. The owner's check still runs and still decides.
* **Tests in a file that has to change are asked for once more,** in a file of their own. This happens when a change is refused for that file, or declined with its name. A file of tests stays closed, so no proposer can open the criteria by touching it. The new tests must fail on the original like any others.

## Alternatives

* **Tell the model about the formatting failure and ask again.** That spends a request and an attempt on work a program does exactly.
* **Format the whole project.** The change would carry lines nobody asked for.
* **Ask the owner for a second grant that may write.** The program, its arguments and the sandbox are the ones already granted. What it writes goes into the private copy only.
* **Let a change edit the frozen file outside its tests.** Formation would have to tell test code from other code in every language.

## Consequences

* A formatter is run once more for each set of tests and each change. On another computer it is not run, and a formatting failure goes back to the model as before.
* A run whose first tests were in the wrong place uses one more request and one attempt.
* Two shifts that choose at the same moment can still choose the same fault.

## Look again when

A formatter changes what code does, or a proposer is seen to use the second set of tests to weaken the first.
