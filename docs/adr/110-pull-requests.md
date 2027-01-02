# ADR 110 · Open a pull request from a verified change

**2026-12-31 · Implemented in the worker, the command and the window · Checked against a stand-in for GitHub, not yet with GitHub itself**

[ADR 113](113-goals-from-github.md) starts goals from issues and failed checks with the same sign-in.

This revises [ADR 080](080-delivery-and-setup.md), which said that delivery pushes nothing. Putting a change on a local branch still pushes nothing. A pull request is a second, separate step.

## Context

Formation ended at a local branch. The owner then pushed it, wrote a description, waited for the project's checks and carried remarks back by hand. [T3 Code does all of this](../53-t3-code-comparison.md), and it was the gap that cost the most work after a run.

## Decision

* **Only when the owner asks, and only what the owner read.** The first request sends nothing. It shows the repository, whether anyone can read it, the base, the branch, the number of commits, the title and the text. Confirming names exactly that offer by its hash. If anything is different by then, nothing is sent.
* **The owner's own `gh` does the talking.** Formation does not read, store or ask for a token, and does not pass on one from the environment. Git gets the sign-in from `gh` by itself.
* **The project's Git configuration and hooks take no part.** Formation reads one value as text, the address of `origin`. The push starts from an empty temporary repository that borrows the project's objects, over HTTPS only.
* **Work that was never pushed stays private.** If the commit a run started from is not in the base branch on GitHub, Formation refuses. A pull request would otherwise publish the owner's other commits with it.
* **Nothing is ever overwritten.** A new branch must not exist on GitHub. An existing one only moves forward, and only while it holds exactly what Formation put there.
* **Look first, then act.** Before each step Formation asks GitHub what it has. A step whose answer was lost can be asked for again without a second branch or pull request.
* **Remarks are somebody else's words.** They are shown as such. An answer to them is a new run with its own frozen criteria. Its request is made from what people who belong to the repository said since the last change, and the names of failed checks. The owner reads it before it starts. Words from anyone else are shown and left out.
* **A model's words call nobody.** In the title and text, names after `@`, issue numbers and addresses are broken up, so they notify nobody and close nothing.
* **Nothing is merged.** That stays with the owner.

## Alternatives

* **Keep a GitHub token in Formation.** That is one more secret to guard, for something `gh` already does.
* **Run `git push` in the project.** It would run the project's hooks and follow its configuration, and both can be changed by a downloaded project.
* **Open pull requests by themselves after a run.** Publishing is hard to take back. An owner who wants that could later allow it for one project.
* **Act on every remark.** In a public repository anyone could then give a model work.

## Consequences

* It needs `gh`, a sign-in there and a network. Everything else in Formation works without them.
* Only repositories on github.com that the account may push to. Forks, other hosts and GitHub Enterprise are not supported.
* The commits name Formation as their author, as on a local branch.
* Formation sees the name and the result of a check, not its log.
* There is no voice or glasses action for it yet. The JSON requests and the command work without a display.
* The title and text are not changed when a later result moves the same pull request on.

**Reconsider** if owners confirm without reading, if `gh` changes what Formation reads from it, or if forks turn out to be the common case.
