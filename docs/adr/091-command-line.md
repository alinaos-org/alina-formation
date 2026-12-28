# 091 · A command line for every step

**Date:** 2026-12-27 · **Status:** implemented in Linux preview

## Context

The run window can take an improvement from a goal to a branch. Without a display, the same steps meant writing JSON to `formation-local --workbench` and copying run numbers and step numbers by hand. Nobody does that over SSH, and [monitorless use](075-monitorless-computing.md) is foundational. A delivered branch also had no way back except Git.

## Decision

* **One command, `formation`, covers setup to delivery.** It has a word for each thing an owner does: `setup`, `connect`, `improve`, `shift`, `queue`, `status`, `show`, `parts`, `resume`, `stop`, `leave-out`, `deliver`, `undo` and a few more. `formation` alone says what comes next.
* **It decides nothing the worker decides.** Each command sends the headless worker's own requests and shows its answers. The contract is the same file, [`local/workbench.rs`](../../local/workbench.rs), compiled into both. The command opens no library, repository or network connection. It fills in who answers and reviews, from the subscriptions that are connected.
* **It never chooses a route that costs money.** An API account is used only when `--answers` or `--reviews` names it. The question before a run then repeats its ceiling.
* **It asks before it sends, allows, changes or removes anything.** With nobody to ask, `--yes` is the only yes. Otherwise it exits with 2 and nothing is done.
* **Work outlives the terminal.** A run is driven by a copy of the command in a process group of its own. Ctrl+C and a lost connection end the view of it, not the work. `formation stop` ends the work and waits until that is confirmed.
* **An uncertain request is not repeated.** After an interrupted request, going on needs `--ask-again` as well as a yes.
* **`--json` passes on the worker's events.** Every line is one object with an `event`, and the last line is the result. There is no second format to keep in step. Exit codes say verified (0), refused (1), wrong use or no confirmation (2), waiting for the owner (3), not verified (4) and stopped (5).
* **Help, the manual page and completions come from one table,** which also drives the parser, so they cannot disagree with it.
* **`undo` takes a delivered branch back.** The worker's new `undeliver` action removes the branch only while it points at the exact commit Formation put there and no worktree is on it. Git compares that commit in the same step. The change is kept and can be delivered again. It is not offered to voice or glasses sessions.

## Alternatives

* **Subcommands of `formation-local`.** One program fewer, but the worker would then hold wording, prompts and terminal handling. Its input is a protocol and should stay one.
* **An argument parsing library.** The table is about as long as its declarations would be. Without one, the command adds no dependency that the worker does not already have, so the third-party notices stay the same.
* **A full-screen terminal interface.** It would repeat the window, and it is harder to script, read aloud and use on a poor connection.
* **A background service that owns runs.** The process group is enough for one run, and the [queue](084-going-on-alone.md) already covers work after a restart.
* **`git branch -D` for undo.** It works, but it removes a branch that has new commits on it, and the run would still say that it was delivered.

## Consequences

* The package gains `formation`, `formation-codex`, a manual page and completions for bash, zsh and fish.
* The `engine` package's Phase 1 simulator is also called `formation`. The two are separate packages. Installing both in one profile gives a conflict, and Nix reports it.
* The command is a copy beside the worker, not a link into another store path, because it looks for the worker in its own folder.
* A service manager that ends every process of a closed login also ends a run. On such a computer, use the queue with `formation queue background on`.
* A branch that Git has packed is refused by `undo`, because Formation's sandbox does not let Git rewrite the file that holds it. The message gives the Git command.
* `improve` with its default team uses Claude Code for both answers when only that is connected, with a different model for the review.

## Evidence

[`check_cli.py`](../../scripts/check_cli.py) types [the guide](../50-getting-started.md) into a shell over a real SSH connection with synthetic clients, interrupts one run and cuts the connection on another. The [status report](../../PROJECT_STATUS.md) has the results.

## Reversal

Replace the command if a second client needs behaviour that belongs in the worker, such as choosing who answers. Move that rule to the worker first. Drop the driving process if the worker learns to carry a run from one request to the next by itself.
