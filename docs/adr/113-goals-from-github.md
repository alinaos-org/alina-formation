# ADR 113 · Start goals from issues and failed checks on GitHub

**2027-01-01 · Implemented in the worker, the command, the window and, to read only, the phone page · Checked against a stand-in for GitHub**

This builds on [ADR 110](110-pull-requests.md) and uses the same sign-in. It closes items 3 and 10 of the [comparison with T3 Code](../53-t3-code-comparison.md#3-turn-issues-into-goals-and-start-on-new-ones-large), apart from Linear, Jira and signed events.

## Context

A list of issues is a queue that already exists, and a failed check on the main branch is a good reason to start work. Until now the owner had to copy either one into Formation by hand. From a phone, glasses or another computer that was often not possible. A label on an issue can be set from anywhere.

The words of an issue come from other people. On a public repository they can come from anyone. An instruction hidden there could reach a model that writes code.

## Decision

* **Two ways in.** The owner opens an issue as a goal, reads it, changes it and starts it. Or the owner arranges once that a project starts such goals by itself. That arrangement fixes the project, who answers, who reviews, the limits and how many goals a day. Nothing on GitHub can choose any of those.
* **Only the owner's own label counts.** Formation reads who put the label on. It has to be the account `gh` was signed in to when this was set up. GitHub lets an issue form put a label on in the name of whoever opens the issue, so the label alone proves nothing.
* **It counts for the words as they were.** If the title or text changed in the same second as the label or later, the issue waits until the owner takes the label off and puts it back.
* **Each labelling starts at most one run.** That is written down in the same step that puts the goal in the queue, and it stays when the arrangement ends. A lost worker, a second worker or a new arrangement cannot do it again. A new label by the owner asks again.
* **Only what a reader of the issue can see is used.** Formation takes GitHub's rendered text, so hidden comments are not in it. It leaves out the discussion below the issue. The goal says which issue it is and who wrote it, and the owner can read all of it on the run.
* **Failed checks of one branch.** Formation looks at the newest commit, waits until its checks have ended, and starts one goal for each commit that fails. The run starts from that commit. The goal names the checks and holds the end of up to two records of GitHub's own runners, as output that decides nothing. It tells the model not to weaken a test.
* **No pile of repairs.** While an earlier repair waits for the owner, no other one starts.
* **A second opinion is required,** as for all work that starts away from the screen.
* **Formation asks GitHub. GitHub never calls Formation.** The timer that already goes on with the queue looks every 10 to 15 minutes. No port, public address or webhook secret is needed.
* **Formation writes nothing to GitHub here.** It posts no comment and changes no label. If the owner later confirms a pull request for the result, its text ends with `Closes #7`, which the owner reads first.

## Alternatives

* **Trust every label.** Issue forms, and anybody with triage rights, could then start work on the owner's subscription.
* **Trust issues of collaborators.** It is less work for a team, but a taken-over account could start work. The owner can still open any issue as a goal.
* **Webhooks.** They are faster, and they need a public address and a secret on a personal computer.
* **Put the discussion into the goal.** Anyone can add to it after the label.
* **Treat an edit after the label as harmless.** It would let an author swap the words the owner approved.

## Consequences

* It needs `gh`, a sign-in, a network and a project whose `origin` is on github.com.
* Work begins up to 15 minutes after the label, and only while [Formation goes on by itself](../49-development-workbench.md#go-on-after-a-restart-and-repeat). `formation watch now` looks at once.
* Something that acts as the owner on GitHub, such as a workflow with the owner's personal token, can label as the owner.
* The words of a labelled issue can still try to mislead a model. The frozen tests, the sandbox without a network, the reviewer and the owner's own decision to deliver are what stand against that.
* A failed check that Formation's own sandbox cannot reproduce, for example one that needs a network, ends as not verified.
* The run ledger moves to version 16. An older Formation cannot open it afterwards.

**Reconsider** if owners label without reading, if a label proves too slow a start, or if several people need to share one Formation.
