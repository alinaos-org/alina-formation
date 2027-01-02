# ADR 118 · One goal across several repositories

**2027-01-01 · Implemented in the worker, the command, the window, the phone page and private sessions · Checked with synthetic repositories and recorded replies**

## Context

Formation linked one repository to a project and refused submodules. A change to a server and its page needed two goals, and nothing tested them together. It is the [most asked for idea](https://github.com/pingdotgg/t3code/discussions/7041) in T3 Code among those read for [the comparison](../53-t3-code-comparison.md).

## Decision

* **One private copy holds one tree.** Each repository is put into a folder of its own and submodules at theirs. Patches, frozen tests, checks, reviews, parts, races and shifts then work as they did, because they still see one tree. Only the start and the delivery know that there are several repositories.
* **The copy keeps what it was made of:** the place, commit, tree and limits of every repository. A project that has other repositories later refuses to test or renew an older copy, in plain words.
* **The limits are applied in three places.** A run's policy carries them, so a model is told before it answers. A change is refused when it is applied, also in a conversation. Every changed path is looked at once more at delivery, because the work may have come from another computer.
* **Submodules are pinned.** They are read at the commit their repository names and are never changed. Their names and paths come from a file in the project, so each must be plain, must be a submodule in the commit itself, and must lead to a real folder below the repository's own Git folder. A link is not followed.
* **A branch goes into every repository or into none.** Formation makes all commits in the private copy, looks for the name everywhere and adds the objects everywhere. Then it writes down what it is about to do, and adds the branches. If one is refused, it removes those it added, each only while it still points where Formation left it.
* **Git has no change that covers two repositories.** A lost worker can leave the branch in some of them. The record says which. Asking again finishes it, and taking it back undoes it. A run cannot be removed in between.
* **Repositories sit side by side by their own names,** as they do in most work folders. One that lies inside another stays there.

## Alternatives

* **A private copy for each repository.** Every step would have to handle a list of copies, and a check could not see two of them without mounting them together anyway.
* **Turn the repositories into submodules of a new one.** That adds commits nobody asked for to the owner's history.
* **Put the change in the repositories one after another and report the failures.** A half delivered change is worse than none, because the page then calls a server that lacks the function.
* **Change submodules too.** The outer repository would need a commit that names an inner one that exists nowhere else yet. Whoever fetches it gets an error.
* **Fetch missing submodules.** Their addresses come from the project, and fetching needs the network and perhaps a sign-in. The owner runs the command instead.

## Consequences

Linking a second repository moves the first into a folder, so saved checks and folder rules get new paths. Formation rewrites them in the same step as the link. The run ledger has a new version, and an older Formation cannot open it. Copies of several repositories use more disk, since their objects are copied. Pull requests work only when one repository changed.

**Reversal trigger:** a delivered branch that is left in only some repositories without the run saying so, a change that reaches a closed folder, a read-only repository or a submodule, or a project file that makes Formation read a folder outside the linked repositories.

## Evidence

[`check_repositories.py`](../../scripts/check_repositories.py) links three repositories and a submodule. It tries a taken name, a name Git refuses in the second repository, a moved branch, a worktree, a delivery cut off between two repositories, and a project that moved on in one of them. It compares every file outside Git's object store before and after a run.
