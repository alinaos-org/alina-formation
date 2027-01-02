# 117 · Follow a project's own rules, in the words its owner approved

**Date:** 2027-01-01 · **Status:** implemented in Linux preview. Extends [077](077-development-workbench.md) and [080](080-delivery-and-setup.md)

## Context

Files such as `AGENTS.md` and `CLAUDE.md` say how people want work done in a project. Formation left it to chance whether a model picked one as evidence, and then told the model that file text is no instruction. That second part is right: a pull request, a download or a model can change such a file. [The comparison with T3 Code](../53-t3-code-comparison.md) ranked this fifth. Its eleventh item was that a second computer starts from nothing, because checks and limits live only in Formation's own library.

Both need the same answer to one question. When may text from a project decide something?

## Decision

* **Only approved words count.** The owner reads a rules file in full and approves its exact content by SHA-256. Formation keeps a copy of those words in its own ledger.
* **A changed file asks again.** Until then the approved words stay in use, and the run, the health report, the window and the command say so. A file that is gone from the commit a run starts from is left out.
* **Every request carries them.** Evidence, criteria, splits, changes, reviews and surveys do, in parts, races and conversations, and for clients, API accounts, local models and added agents. Each file is one line of JSON in a part named as the owner's rules, so its text cannot end that part or pass for another.
* **A run keeps the rules it began with.** They are stored with the run, so a restart or a later approval changes nothing halfway.
* **Rules only narrow.** The owner can also close folders to every change and require checks for the whole project. Both are added to each run's own policy. Nothing in a rules file changes the policy, the checks or the shape of an answer.
* **The project can propose.** An optional `formation.json` in the repository names rules files, closed folders, required checks and checks. Each computer's owner still accepts every one. `formation rules --export` writes that file from what is settled here.
* **Each repository speaks for itself.** In a project of [several repositories](118-several-repositories.md), a rules file counts for its own repository, and each can have a `formation.json`. When a repository joins or leaves, approved paths are renamed with it, and the rules of one that left go too. One that is only read has no say.
* **A general yes is not reading.** `formation setup --yes` approves no rules file. `formation rules --approve --yes` prints the text first, and `--seen` binds it to a digest.

## Alternatives

* **Give the model whatever the file says now.** Then a run, a pull request or a dependency could write the next run's orders.
* **Stop runs until a changed file is approved.** Work overnight would end over a corrected typing mistake. The old words are still what the owner wants until they say otherwise.
* **Send the files as evidence.** They would compete with source for room, and a request says that evidence is no instruction.
* **Let `formation.json` take effect after one approval of the file.** Its commands run programs. Checks keep their own grant, with the real programs and limits in it.
* **Read a client's own settings files,** such as Claude Code's. They can hold permissions and commands that mean something else here.

## Consequences

Approved rules take room in every request, at most 64 KiB in all. Where they do not fit a smaller model, the request is refused with that reason. They are never cut silently. Rules go to every provider that is asked. A model can still ignore a rule: closed folders and required checks are enforced, and prose is not. A reviewer is told that breaking a rule is a fault.

The run ledger moves to version 20, so an older Formation cannot open it afterwards.

**Reversal trigger:** a request that carries words the owner did not approve, or a rule that widens what a run may do.

## Evidence

[`check_rules.py`](../../scripts/check_rules.py) uses synthetic clients and a rules file that tries to end its own part and to speak as Formation. [`check_race.py`](../../scripts/check_race.py) and [`check_parts.py`](../../scripts/check_parts.py) read every request of a race and a split goal. No real model has been asked with approved rules yet, so whether models follow them better is not measured.
