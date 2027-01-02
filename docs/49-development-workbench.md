# 49 · The development workbench

Link a project to a repository, describe an improvement and let Formation carry it from a goal to a verified patch inside its own environment. Formation inspects the code, freezes what success means, applies each proposed change to a private copy, builds and tests it under enforced limits, rolls back what fails and preserves the patch with its evidence. A verified change goes on a new local branch once you confirm. Your files and other branches are never touched. New here? Begin with [Getting started](50-getting-started.md). [ADR 077](adr/077-development-workbench.md), [ADR 080](adr/080-delivery-and-setup.md) and [ADR 081](adr/081-split-goals.md) record the design.

**Available in this preview.** The Linux worker, a native runs page, larger goals [split into several runs](#split-a-larger-goal), a queue across projects, run controls for voice and glasses sessions, packaged checks and a demonstration in which Formation runs the whole workflow on a disposable clone of its own repository. A run can ask one of your subscription clients for its replies, or an API account you turn on. Seventeen of nineteen [live runs](#live-trials) reached a verified change, among them two [larger goals](#split-goals-live). Most were small tasks, so this is not a rate to rely on. Both API routes have answered live. macOS and Windows have no check runner.

## How a run works

| Stage | What Formation does | Who supplies the content |
|---|---|---|
| 1 Understand | Records the goal and the owner's policy | Owner |
| 2 Inspect | Opens a private copy of the current commit and lists its files | Formation |
| 3 Evidence | Reads the chosen files through sandboxed Git. Leaves out and names any that are missing, over 512 KiB or not text | Reply chooses the files |
| 4 Criteria | Freezes the criteria, adds the acceptance tests and measures the original | Reply proposes, Formation measures |
| 5 Propose | Asks for a change within policy | Reply |
| 6 Apply | Refuses a change outside policy or the frozen criteria, or applies it as a checkpoint | Formation |
| 7 Test | Runs every frozen check with no network under the owner's ceilings | Formation |
| 8 Evaluate | When every check passes, runs the granted checks that the criteria left out, then asks someone other than the proposer for an opinion | Formation runs, reply judges |
| 9 Defects | Lists failed checks and regressions, and a required reviewer's rejection | Formation |
| 10 Correct | Returns the copy to the frozen checkpoint and asks again, up to the attempt limit | Formation |
| 11 Compare | States the checks before and after | Formation |
| 12 Preserve | Stores the patch, its digest, every result and who answered what | Formation |
| 13 Prepare | Reports whether the repository has moved on, offers a new branch and leaves merging to you | Formation |

A reply is a proposal. Formation decides nothing on its word.

* **Checks decide.** Only the owner's granted checks can make a run verified. An opinion can block a result. It can never rescue a failed check. The evidence stores results and opinions apart.
* **Criteria are frozen first.** They name granted checks, add tests and protect paths before any change exists. Later changes cannot touch those tests or paths. A check that is meant to measure the goal must fail on the original.
* **Broken new tests can be sent back once.** If a test that a model wrote cannot pass whatever the code does, the model that writes the change can decline and say why. That costs it an attempt. Formation then asks for new criteria, and the reviewer is told why the first were withdrawn. Criteria that a person or a session wrote are never replaced this way.
* **Checks outside the criteria are still watched.** The criteria can leave out a granted check, for example one that already fails. Once the others pass, Formation runs it again and compares it with the code the run started from. If it now fails, or prints lines it did not print before, the window, the spoken status, the evidence and the reviewer all say so. It never decides the result. Numbers in the output are ignored, so a fault that only moved is not new.
* **Formatting costs nothing.** If you granted a check such as `cargo fmt --check` and it passes on your code, Formation has the same tool format the files a reply wrote. Your check still decides.
* **The owner's bounds hold.** Policy limits attempts, files, bytes and folders. The runner that defines the checks is pinned when the criteria freeze.
* **Simulation is named.** A run driven by a recorded script says so in every view and spoken line.

### Leave out tests that already fail

One test that already fails makes its whole check fail, and then the check says nothing about a change. In the grant card, **Ctrl+Shift+O** tries the granted `pytest`, `cargo test`, `go test`, `ctest`, `vitest` and `node --test` checks on a private copy of the untouched code. It reads which tests fail, leaves them out and tries again until the check passes. The result is a new grant to read, with the first few of those tests named above it and all of them in its command. **Nothing is granted until the owner confirms it.** **Ctrl+.** stops the trial. Without a display, use `set_aside` and `stop_checks`.

Formation then no longer sees what a change does to those tests. If more than 40 fail, it says the setup may be wrong and proposes nothing, with one exception for pytest below. It cannot do this for other test tools yet.

* **Node.js tests are reached through the project's `test` script,** so the script has to be one plain `vitest` or `node --test` command. Formation leaves out whole test files with vitest, and single tests by name with Node's own runner.
* **When Python test files cannot be loaded, the note names what Python did not find.** Installing those packages is usually better than leaving the files out.
* **In a large pytest suite, whole test files are left out when more than 40 tests fail.** Where a command would get too long, whole folders are. Formation offers this only when at least twice as many tests pass as were seen failing. The note gives both numbers, so read them before you confirm.

### When a change rewrites tests you already had

Checks can pass because the change altered what a test expects. When a kept change removes or rewrites lines in a test file from before the run, the result says so in the window, in the spoken status and before a session puts it on a branch. The window and the evidence name the files. Adding tests to such a file is ordinary and is not reported. Formation knows a test file by the usual names and folders, and by the edits its own criteria made. It counts lost lines and does not judge them.

### When a test only searches the code

A test can fail before a change and pass after it without running anything, by opening a source file and looking for words. Formation finds such tests in what a model proposes and asks once for a test that runs the code. If one stays, the result says so, the evidence names the file under `searching`, and the reviewer is told that it shows nothing. Read that part of the patch yourself. [ADR 088](adr/088-tests-that-search-the-code.md) records the rule and what it misses.

## Give a goal pictures and files

Show a wrong screen in place of describing it. In the window press **Ctrl+Shift+A** and choose files, drop them on the page, or copy a picture and paste it with **Ctrl+V**. In a terminal name them:

```bash
formation improve --attach wrong.png --attach notes.txt "The totals on this page overlap. Make them fit."
```

![A goal with a copied picture, listed by size before anything is sent](previews/native-runs-attached.png)

On [your phone](52-phone.md), choose **Pictures and text files** below the goal. Up to eight files can go along, four of them pictures.

* **You see what leaves before it does.** Each file is listed by name and size, with the models it goes to. All of them go with every request of the run, the review too. They stay out of your repository and out of the change.
* **Pictures lose their place.** Formation writes each one anew from its pixels, so the location, time, camera and comments are gone. It also makes a large one smaller. What is visible in the picture stays, so look at it first.
* **A model that cannot see is refused.** Claude Code, Codex, paid API accounts at Anthropic, OpenAI, xAI and Google, a local Ollama model with vision and an added agent that takes pictures can have them. Otherwise nothing is sent, and the run says why. `auto` chooses only among those that can. Text files go to every model.
* **PNG, JPEG, WebP and plain text.** A text may have 64 KB. PDF and HEIC are refused, with what to do instead. So are files that look like a key or private settings.
* **Changes to the result keep them.** Add more with `formation revise --attach`, or leave them all out with `--no-files`.
* **They are deleted** with the last run or queue entry that names them.

Other programs hand over a file with `attach`, by its path or its content, and put the records it returns in the goal's policy. A [host for glasses](48-project-controls.md#attach-a-picture) does the same. [ADR 121](adr/121-pictures-and-files-with-a-goal.md) has the reasons.

```json
{"v": 1, "action": {"action": "attach", "files": [{"path": "/home/me/wrong.png"}]}}
```

## Split a larger goal

A goal that needs several steps can be done as several runs, each on top of the last. [ADR 081](adr/081-split-goals.md) records the rules.

![The proposed parts of a larger goal, waiting for the owner](previews/native-runs-parts.png)

1. Press Ctrl S before you start, so the window says **Split into parts: on**. A model reads the files that matter and proposes up to six parts.
2. Read them. Change, add or remove lines, one part on each line in the order they should be done. Nothing is written until you press Ctrl Shift S. Starting them asks no model.
3. Ask a client as usual with Ctrl G. Each part is a run of its own, with its own tests, checks and review, and starts from the parts before it.
4. When every part is verified, Formation runs your checks on the whole change and asks for one more review against the whole goal.
5. Put the result on one new branch. It has one commit for each part.

| Situation | What Formation does |
|---|---|
| A part does not reach a verified change | The whole stops there and keeps the parts that are done. Ctrl R tries that part again. Ctrl S changes the parts that are left, or ends with those that are done |
| The last review rejects the whole | It asks for a correction to the joined change, up to the attempt limit |
| Requests run out | One ceiling covers every part, and one request is kept for the last review. The window offers to raise it, up to 64. Raising it asks nobody |
| A stop or a lost worker | The same as for one run. A request whose outcome is unknown is never sent again |
| A queued goal | It leaves the queue to wait for your approval, and goes back in once you approve |

Without a display, set `parts` in the policy to the most parts you allow. Approve them with the step the run shows. Leave out `parts` to accept the proposal, or give the goals of every part that is not done. `preapproved` in the policy starts them without waiting, for work you leave alone.

```json
{"v": 1, "action": {"action": "begin", "project": 7, "goal": "Give the calculator triple and quadruple functions.", "policy": {"parts": 4, "consults": 30}}}
```

```json
{"v": 1, "action": {"action": "approve", "run": "5f1c0a9e2b7d4c63a1e8f09b2d3c4a5e", "step": 4, "confirmed": true}}
```

## Work on several repositories

One goal can change several Git repositories, such as a server and its page. The checks see all of them, and the branch goes into each repository the change touches or into none. Submodules are read and tested. See [One goal, several repositories](56-several-repositories.md).

## Race several models

Give one goal to two, three or four models at once. Each makes the whole change in a private copy of its own, and Formation keeps the best tested one. [ADR 106](adr/106-race-several-models.md) records the rules.

1. Press **Ctrl+Y** before you start, so the window says **Race several models: on**. It begins with the two models that answer and review. Choose others if you like.
2. Press **Ctrl+Enter** to start, or **Ctrl+Shift+Enter** to queue it. Confirm who is asked, as for any run.
3. Formation reads the files, freezes one set of tests and measures your untouched code once. Then every model starts from that same point, and none is told about the others.
4. Requests go out at the same time. Checks take turns, so they need no more memory than those of one run. Another model reviews each change.
5. Formation keeps one change and says what decided it. Put it on a branch as usual.

![A finished race with what each model did, which change was kept and why](previews/native-runs-race.png)

In a terminal it is `formation improve --race claude,codex "GOAL"`. Name a model after a colon, such as `claude:claude-opus-5-6`.

**What decides.** A change must first pass every check and its review. Of those that do, Formation prefers, in this order:

1. Fewer checks outside the criteria that got worse
2. Fewer of your earlier tests rewritten
3. A reviewer's approval
4. Fewer changed lines
5. Your own order of the models

No model judges the race.

**You have the last word.** The list shows each change with its size, its description and who accepted it. Press **Ctrl** with a model's number to keep that change instead, or use `formation keep 2`. In a private voice or glasses session say `Keep the change by model two`, and confirm. You can change your mind until the result is on a branch. It asks no model. `formation show --model 2 --patch` prints one model's change.

| Situation | What Formation does |
|---|---|
| A model fails its attempts | It is out. The others go on |
| You take one out, with its button or `formation stop --model 2` | Its running step ends, and the others go on |
| A stop, or a lost worker | Everyone stops. Resume continues each from its last recorded step |
| The outcome of a request is unknown | It is never sent again by itself. The others go on. If nobody else can, you decide |
| Requests run out | One ceiling covers everyone, divided equally. The window offers to raise it, up to 64 |
| One change stands and another model cannot go on | The race ends with what stands |
| No change stands | The run ends with nothing verified, and each attempt can be read |
| Every model says the frozen tests are wrong | New tests are asked for once, and all start again |

A race of two asks for about twice as many requests as one run. It does not work with a split goal, with work that Formation finds itself or with recorded replies, and Formation cannot pick the racers.

```json
{"v": 1, "action": {"action": "begin", "project": 7, "goal": "Add a triple function.", "policy": {"race": [{"client": "claude"}, {"client": "codex"}], "consults": 14}}}
```

```json
{"v": 1, "action": {"action": "keep", "run": "5f1c0a9e2b7d4c63a1e8f09b2d3c4a5e", "number": 2, "confirmed": true}}
```

## Let Formation find the work

A shift needs no goal. Formation looks at the project, names what is most worth improving and does one improvement after another. [ADR 083](adr/083-shifts.md) records the design.

1. On the runs page, press **Ctrl+F**. Choose how many improvements it may try, how long it may start new ones and whether it may start without asking you. Say what to look for, or leave the field empty.
2. Press **Ctrl+Enter** to start, or **Ctrl+Shift+Enter** to queue it. Confirm who is asked, as for any run.
3. Unless you let it start by itself, it waits with its list and the reason for each. Change or remove lines, then press **Ctrl+Shift+S**. A private voice or glasses session can start the list as it stands.
4. Each improvement gets its own frozen test, change and independent review. One that does not stand is left out with the reason. Every check that worked before must go on working.
5. When a round is done it looks again. It ends when it finds nothing more or reaches a limit.
6. If you do not want one of them, [leave it out](#leave-one-improvement-out) and keep the rest.
7. Press **Ctrl+P** to put everything that stood on one branch, with one commit for each improvement.

Without a display, send `begin` or `enqueue` with a policy such as this one. `preapproved` lets it start what it finds. `minutes` 0 sets no time.

```json
{"shift": {"most": 6, "minutes": 120}, "consults": 56, "preapproved": true, "must": ["tests"]}
```

![A finished shift with what it did, what it left out and why](previews/native-runs-shift.png)

### Leave one improvement out

You may like three improvements and not the fourth. Before the work is on a branch, open it on the runs page and press **Ctrl** with the improvement's number. Mark more if you like, then press **Ctrl+Shift+X**. Formation puts the others together again in the private copy and runs every check on them. It asks no model.

![A finished shift with one improvement marked to be left out](previews/native-runs-leave-out.png)

* **If the others pass**, the result holds only them. This cannot be taken back.
* **If they do not pass without it**, nothing changes and Formation says how many checks failed.
* **If a later improvement changes the same lines**, nothing changes and Formation names the two. Leave out both or neither. Changes that only stand beside each other are separated.

At least one has to stay. From a private voice or glasses session, say `Leave out improvement two`, or `Leave improvement two out of result one`, or choose **Leave out** beside it on the result's card. You confirm what goes and what stays. [The rules](adr/083-shifts.md#leaving-one-out-added-2026-12-27).

```json
{"v": 1, "action": {"action": "leave_out", "run": "5f1c0a9e2b7d4c63a1e8f09b2d3c4a5e", "numbers": [2], "confirmed": true}}
```

### Ask for changes to a finished result

When a result is good but not quite what you want, press **Ctrl+K** on its page, say what should be different and press **Ctrl+Enter**. Formation makes a new run that starts from the finished files. In a terminal it is `formation revise "What to change"`, with `--run` for a result that is not the latest.

* **The new result holds both.** It is one patch against your project. On a branch it is the earlier commits and one more.
* **What you asked for before still counts.** Every request repeats it, and the reviewer judges the whole change.
* **The earlier run and its branch stay as they are.** If the change does not pass, you still have what you had. If you already have the earlier branch, `git merge --ff-only` moves it to the new one.
* **Your limits hold.** The closed folders, required checks and request ceiling are those of the earlier run. The command can set others.
* **A test the earlier run wrote may be rewritten,** when your request calls for it. The result names each such file.

![Asking for changes on the page of a verified run](previews/native-runs-revise.png)

You can do this again to the new result. It works on goals in parts and on shifts, as one piece.

**About particular lines.** Press a line in the change, or hold Shift and press another, and write what you think of it. In a terminal it is `formation revise --on src/pay.py:40-42="Use the helper above"`. The new run gets every comment with the lines it is about. You need not write anything else. To change it together with an agent instead, [edit live](55-edit-live.md).

**Later.** Press **Ctrl+Shift+Enter** in place of **Ctrl+Enter**, or use `--queue`, and it waits in the [queue](#queue-runs-across-projects) with the models chosen now. If the finished result is removed before its turn, the entry says so and asks nobody.

**By voice or glasses.** In a private session say `Ask for changes`, then what should be different. That is for the latest run. For another one, say `Results` first and then `Ask for changes to result two`, and the change. You hear the change, the result it starts from, the models and the limits, and it starts only after you confirm. It needs the same permission as [a new goal](#start-a-new-goal-from-a-private-session) and counts as one of the day's goals.

[ADR 097](adr/097-changes-to-a-finished-result.md) has the reasons.

```json
{"v": 1, "action": {"action": "revise", "run": "5f1c0a9e2b7d4c63a1e8f09b2d3c4a5e", "note": "Name the wrong value in the error"}}
```

In `enqueue`, name the finished run in `revises` and put the change in `goal`.

### Ask a question about a result

Ask why something changed or what was not tested. A model answers from what Formation recorded about the run: the goal, the criteria, the change, the checks, the reviews and the journal. Nothing in the run changes.

* **In the window,** press **Ctrl+J** on the run's page, write the question and press **Ctrl+Enter**. The answer appears there with whose opinion it is. The reviewer of the run answers, because it did not write the change.
* **In a terminal,** use `formation ask "What was not tested?"`. Add `--run` for a run that is not the latest, and `--answers` to choose the model. Without a question it shows the earlier ones. The exit code is 3 when there is no answer.
* **By voice or glasses,** say `Ask about the result` and then the question. You hear it back with the model and confirm. Then say `Read the answer about the result`. First set how many questions a day your sessions may ask, in the queue or with `formation ask --daily 8`. It uses the models you chose for [new goals from a session](#start-a-new-goal-from-a-private-session), so turn that on first.
* **Aloud:** the [voice package](48-project-controls.md#have-it-read-aloud) reads an answer with **Ctrl+Shift+J** or `formation ask --aloud`.

![An answer about a finished result, with whose opinion it is](previews/native-runs-question.png)

| What you may see | What it means |
|---|---|
| "The evidence does not show this" | The model found no answer in the records. That is a good reason to look yourself or ask for a test |
| "It wrote part of this change" | The same model is speaking about its own work |
| "It named a file the evidence does not have" | Formation left that file out. Trust the rest less |
| "The run has changed since" | The answer is about an earlier state |
| Stopped or lost | Formation does not know if the request was used. It never asks again by itself |

A question counts as a request with your subscription, API account or agent, and not toward the run's own limit. [Pictures and files](#give-a-goal-pictures-and-files) of the goal do not go along with it. A run that is working, or is on another computer, takes no questions. The 40 newest are kept, and they go with the run. [ADR 114](adr/114-questions-about-a-result.md) has the reasons.

```json
{"v": 1, "action": {"action": "question", "run": "5f1c0a9e2b7d4c63a1e8f09b2d3c4a5e", "question": "What was not tested?", "advisor": {"client": "codex"}}}
```

### Bring a finished result up to date

Merge one result and the others belong to an older commit. The page of such a run then says that your project has moved on. Press **Ctrl+U** there, or use `formation refresh` in a terminal. Formation makes the same change on the commit your checkout is at now, in a new private copy, and runs your granted checks without it and then with it. The earlier run stays as it is.

![The page of a finished run after its project moved on](previews/native-runs-behind.png)

| What happens | What you get |
|---|---|
| The change is line for line the same | A verified result on your newest commit. No model is asked, and the earlier review stands |
| It fits, but the lines around it differ | The checks run, and then it waits for a review if its limits want one |
| The checks do not pass there | An unverified run. Nothing else changes |
| Your project already holds it | Formation says so and makes nothing |
| Both changed the same place | Formation names the file and makes nothing. **Ctrl+Shift+U** or `--redo` has the goal done again on the newest commit by a model that sees the earlier change |

Each commit of the result stays a commit. A commit that is already in your project is left out.

**All of them at once.** Press Ctrl P in the list of runs, or type `formation refresh --all`. Formation goes through the project's finished results that are not on a branch, oldest first, and says what became of each. One that cannot come along does not hold up the others. One that was tried on this commit and did not come out verified is not tried again. Stop ends the rest too. In a private session, say `Bring everything up to date`. It reads out the results first.

**Tried once with real models.** On 2026-12-28 a made-up project learned to read `1H30M` while a finished result had taught `1h30m` about days. Both changed the same line, so Formation refused to join them. Claude Sonnet 5.6 then did the goal again on the newer code, and the new result kept the capital letters. The two runs took 8 requests, 37,105 input and 6,425 output tokens and 45 seconds on the subscription. [Record](benchmarks/2026-12-28/live-redo.json).

**By voice or glasses.** Say `Bring the run up to date`, or `Bring result two up to date` after `Results`, and confirm. Doing it again with a model needs the window or a terminal.

Passing checks do not prove that the change still means the same in newer code. [ADR 098](adr/098-results-follow-the-project.md) has the reasons.

```json
{"v": 1, "action": {"action": "refresh", "run": "5f1c0a9e2b7d4c63a1e8f09b2d3c4a5e"}}
```

### Open a pull request

A verified change can go to GitHub as a pull request. Install GitHub's own command line, [`gh`](https://cli.github.com), and sign in once with `gh auth login`. Formation uses that sign-in and never reads it.

Press **Ctrl+H** on the page of a verified run, or type `formation pull-request`. Formation shows the repository, whether anyone can read it, the base, the branch, the title and the text. **Nothing has been sent at that point.** **Ctrl+Shift+H** sends exactly what you read. In a terminal, `--base` names another base and `--draft` opens it as a draft.

| Afterwards | In the window | In a terminal |
|---|---|---|
| See its checks and what people said | Ctrl+H | `formation pull-request` with the run, or `--status` for the latest one |
| Answer them with a new change | Ctrl+Shift+H | `formation pull-request RUN --revise` |
| Put that change on the same pull request | Ctrl+H on the new result | `formation pull-request` with the new run |

* **You read every request before it starts.** It holds what people who belong to the repository said since the last change, and the names of failed checks. Words from anyone else are shown, and left out of it.
* **Your unpushed work stays yours.** If a run started from a commit that is not in the base on GitHub, Formation refuses. Push that commit first, or name the branch that holds it.
* **Nothing is overwritten or merged.** Commits that other people added to the branch stay, and Formation then leaves it alone.
* **A lost connection is safe.** Ask again. Formation looks at what GitHub has before it sends anything.
* **The project's hooks do not run** and its Git settings are not used.

**Limits.** It works on github.com, for repositories your account may push to. Forks, other hosts, the logs of failed checks and a voice or glasses action are still missing. So far it was tested against a stand-in for GitHub only. [ADR 110](adr/110-pull-requests.md) has the reasons.

```json
{"v": 1, "action": {"action": "pull_request", "run": "5f1c0a9e2b7d4c63a1e8f09b2d3c4a5e"}}
{"v": 1, "action": {"action": "pull_request", "run": "5f1c0a9e2b7d4c63a1e8f09b2d3c4a5e", "seal": "the seal of the offer", "confirmed": true}}
{"v": 1, "action": {"action": "pull_status", "run": "5f1c0a9e2b7d4c63a1e8f09b2d3c4a5e"}}
```

### Checks that must always pass

`must` names granted checks that have to pass after every change, whatever the criteria name. It works in any run. The window lists the checks under the goal. To require one in every run of a project, [settle it once](#follow-the-projects-own-rules).

## Follow the project's own rules

Files such as `AGENTS.md` and `CLAUDE.md` say how work is done in a project. Formation follows the ones you approve. Every request to a model then carries them, in the exact words you read.

```sh
formation rules                                  # how they stand
formation rules --approve                        # read each new or changed file, then say yes
formation rules docs/STYLE.md --approve          # follow any other text file
formation rules --close migrations --must unit   # bind every run in this project
```

In the window press **Ctrl+O** on the runs page. **Ctrl+Shift+O** shows the next file that waits, and pressing it again approves exactly the words on screen. `formation setup` asks about them as its last step.

**What is found.** `AGENTS.md`, `CLAUDE.md` and `GEMINI.md` in any folder, the top `CONTRIBUTING.md`, `.github/copilot-instructions.md`, `.cursorrules`, and files that a `CLAUDE.md` names with `@`. A file in a folder speaks for that folder. Where two disagree, the closer one counts. Formation reads the last commit, not files you have not committed.

**When a file changes.** It waits for you again, and you see only the lines that changed. Until you approve them, runs follow the words you approved before. A run that has begun keeps its rules to the end. A file that is gone from the project is left out. `formation health` names each project where something changed.

**What rules cannot do.** They cannot allow a command, grant a check, open a folder, raise a limit or change how an answer is read. Closed folders and required checks are enforced. Prose is a request to the model, and a reviewer is told that breaking it is a fault.

**Limits.** Up to 16 files with 64 KiB together. Plain text only, without characters a reader cannot see, and no links to other files. The text goes to every model you ask, so keep secrets out of it.

### Keep the settings in the repository

A file named `formation.json` at the top of the project can propose what you settled, for another computer or another person:

```json
{
  "schema": "formation.project/1",
  "rules": ["AGENTS.md"],
  "closed": ["migrations"],
  "must": ["unit"],
  "checks": [{"name": "unit", "command": "python3 -m unittest", "seconds": 300}]
}
```

`formation rules --export > formation.json` writes it from what is settled here. Commit it yourself. It holds no paths of this computer, and leaves out checks that [open pages](57-check-pages.md).

The file only proposes. On each computer the owner still reads and grants the checks with `formation checks --suggest`, and takes the rest with `formation rules --accept`. Changing the file later grants nothing. In a project of [several repositories](56-several-repositories.md) each can have its own file, and `--export` writes the one for the first. [ADR 117](adr/117-project-rules.md) has the reasons.

## Try it with synthetic data

Build the worker and the test tools from a complete checkout. The checks need Linux, the user's systemd service manager and unprivileged user namespaces. They use temporary profiles and synthetic repositories. They call no model and no network.

```sh
nix build .#local-worker -o result-self-worker
nix build .#bench-tools -o result-tools
python3 -B scripts/check_workbench.py result-self-worker
python3 -B scripts/check_runner.py result-self-worker
python3 -B scripts/check_cycle.py result-self-worker
result-tools/bin/python3 -B scripts/check_consult.py result-self-worker
result-tools/bin/python3 -B scripts/check_parts.py result-self-worker
```

The window check needs the full package and the accessibility tools.

```sh
nix build .#default -o result-runs
result-a11y/bin/python3 -Bu scripts/check_runs_ui.py result-runs
result-a11y/bin/python3 -Bu scripts/check_parts_ui.py result-runs
```

To watch Formation develop Formation, also build the grant for its own repository and run the demonstration. It takes about ten minutes, most of it compiling inside the sandbox.

```sh
nix build .#self-runner -o result-self-runner
python3 -B scripts/demo_self_development.py result-self-worker
```

That grant covers the headless worker. `nix build .#desktop-runner -o result-desktop-runner` builds the one for the desktop window: its tests, Clippy and rustfmt, offline, with no display or GPU. The first pass takes about four minutes.

## Use the runs page

Open it with **Runs** in the left column, with `formation-desktop --runs` or with Ctrl Shift U in Team. A project needs a linked repository and a runner. Both can be set up in the window or [without a display](#use-it-without-a-display).

![A verified run with its checks, frozen criteria, attempts, opinion and patch](previews/native-runs-details.png)

1. Choose a project. Press Ctrl L, enter the repository folder and press Ctrl Shift L to link it. Press Ctrl U to see the checks Formation suggests for it and Ctrl Shift U to grant them.
2. Describe one improvement and press Ctrl Enter. Formation opens a private copy and shows each step as it happens.
3. Watch the stage, the checks before and after, and what Formation is doing now.
4. Press Ctrl . to stop. Formation ends the check in progress and reports stopped only once that is confirmed.
5. Press Ctrl R to resume a stopped run, or one whose worker was lost.
6. Press Ctrl D to review the frozen criteria, every attempt, the opinions, the patch and the journal.

| Key | Action |
|---|---|
| Ctrl K | Go to the improvement field. On a verified run, ask for changes to it |
| Ctrl Enter | Start a run, or the changes you described |
| Ctrl Shift A, Ctrl V | Choose [files to go with the goal](#give-a-goal-pictures-and-files), or add the copied picture |
| Ctrl J, then Ctrl Enter | Ask a question about the open run. Ctrl Shift J reads the newest answer aloud, in the voice package |
| Ctrl S | Split the next goal into parts, or change the parts of a stopped run |
| Ctrl Shift S | Start the parts shown |
| Ctrl Y | Race several models on the next goal |
| Ctrl 1 to 4 on a finished race | Keep that model's change instead |
| Ctrl L, then Ctrl Shift L | Link a repository |
| Ctrl U, then Ctrl Shift U | Show the suggested checks, then grant them |
| Ctrl P in the list of runs | Bring every finished result along that your project has moved on since |
| Ctrl U, Ctrl Shift U on a verified run | Bring it to your project's newest commit, or have it done again there |
| Ctrl M, Ctrl Shift M | Change who answers and who reviews |
| Ctrl T | Your other computers. On an open run, move it to one or follow it there. Ctrl Shift R, or Ctrl Shift T on a run, confirms |
| Ctrl I | Let Formation choose both, or name them yourself again |
| Ctrl Shift I | Read each allowed route's list of models |
| Ctrl Shift Enter | Add the described improvement to the queue |
| Ctrl Shift E | Write a [time at which it starts](#start-at-a-set-time) by itself. Ctrl Shift Enter then confirms it |
| Ctrl Shift S in the list of runs | [Past work](#find-an-earlier-run): find a run, see use over time, remove old results |
| Ctrl Shift Y in the list of runs | Use over time. Press it again to look further back |
| Ctrl Shift X in the grant card | Add a check that [looks at the pages](57-check-pages.md) |
| Ctrl 1 to 9, then Ctrl Shift X | In a finished shift: mark improvements, then leave them out and check the rest |
| Ctrl P, then Ctrl Shift P | Show the branch a verified change would go on, then add it. On a delivered run, take that branch back |
| Ctrl H, then Ctrl Shift H | Show what a [pull request](#open-a-pull-request) would send, then send it. On one that is there, read its checks and remarks, then write an answer |
| Ctrl Shift K | Copy the outside packages the suggested checks need, or download the missing ones when that is offered |
| Ctrl O, then Ctrl Shift O | Show the [rules every run follows](#follow-the-projects-own-rules), then read and approve the next file |
| Ctrl Shift O | In the grant card, try the granted tests and leave out those that already fail |
| Ctrl J, then Ctrl Shift J | Show the queue, then start it |
| Ctrl G, on the list of runs | Show the project's open [issues on GitHub](#start-goals-from-github), to start from one |
| Ctrl B, then Ctrl Shift B | Show API accounts, then turn one on or save it |
| Ctrl 1 to 9 | Open a listed run |
| Ctrl . | Stop a run, the wait for a client or the queue |
| Ctrl R | Resume |
| Ctrl D | Show or hide details |
| Ctrl G, then Ctrl Shift G | Ask a subscription client for the reply a run needs |
| Ctrl E | Show or hide the recorded reply file field |
| Ctrl Delete, then Ctrl Shift Delete | Remove a run and its private copy |
| Esc | Back to all runs |
| F5, F6 | Refresh, read the status |

A run belongs to the worker, not the window. Close the window and the run continues. Open it again and the run is there. The status line repeats the sentence the headless worker speaks, so a screen reader, a voice host and the window say the same thing.

No model answers by itself. A run started with only a goal waits. Press Ctrl G to ask Claude Code. Formation says what that sends and how many requests the run still allows, and waits for Ctrl Shift G before anything leaves. Claude Code then answers this request and the ones that follow, and the reviewer you chose is asked about the change. With no reviewer chosen the run waits at the review. To see a whole run without any client, enter the path of a recorded script under **Recorded replies**. Formation labels that run simulated.

![The confirmation before a request is sent to a subscription client](previews/native-runs-ask.png)

![A run that Formation is working on, with a stop control](previews/native-runs-working.png)

## Use it without a display

The `formation` command does every step in a terminal, also over SSH. [Getting started](50-getting-started.md#in-a-terminal) shows how, and [ADR 091](adr/091-command-line.md) records its design. It sends the requests below, which other programs can use directly.

Every request is one JSON line to `formation-local --workbench` and every answer carries a `say` sentence with no paths or source text. Nothing needs a window or a keystroke. A run sends one `stage` line at each transition while it works.

```json
{"v": 1, "action": {"action": "begin", "project": 7, "goal": "Add a triple function.", "policy": {"attempts": 3, "allow": ["src", "tests"]}}}
```

```json
{"event": "stage", "v": 1, "run": "5f1c0a9e2b7d4c63a1e8f09b2d3c4a5e", "stage": "inspect", "say": "Opened a private copy of commit 171528d97403 with 3 files. The owner's runner grants 3 checks."}
```

| Action | Purpose |
|---|---|
| `projects` | List linked projects and how many runs are open |
| `desk`, `link`, `unlink` | See or change a project's repository link |
| `open`, `space`, `files`, `read`, `patch`, `apply`, `rollback`, `close` | Work in a private copy by hand |
| `runner`, `save_runner`, `toolchain` | Read or grant the owner's checks |
| `check`, `results`, `stop` | Run one granted check, read results, ask a check to end |
| `attach` | Clean and keep [pictures and text files](#give-a-goal-pictures-and-files) for a goal, by `path` or by `name` and `data`. Returns records for `policy.attached` |
| `rules`, `save_rules` | Read a project's rules files, closed folders and required checks, or settle them. Each file is approved by the `sha256` you read |
| `begin`, `run`, `runs` | Start a run, read one, list a project's runs |
| `revise` | Ask for changes to a verified run with a `note`. Makes a new run that starts from its files. Takes a `policy` like `begin` |
| `talk_start`, `talk_say`, `talk`, `talks` | Begin or go on with [a conversation that edits a private copy](55-edit-live.md), read one, or list a project's. A message can carry `remarks` on lines. So can `revise` and `enqueue` |
| `talk_stop`, `talk_rewind`, `talk_forward` | Stop its agent, go back to before a message, or take that back |
| `talk_patch`, `talk_check`, `talk_deliver`, `talk_undeliver`, `talk_discard` | Read its change, check it, put it on a branch, take that back, or remove the conversation. The last three need `confirmed` |
| `refresh` | Make a verified change again on the project's newest commit, as a new run. With `redo`, have it done again there. Only that takes a `policy` |
| `refresh_all` | Do that for every verified run of a `project` that is not on a branch and that the project has moved on since. Answers with what became of each |
| `reply` | Answer the request a waiting run shows, with its step number |
| `consult` | Ask one of the owner's subscription clients or API accounts for that answer |
| `suggest` | Propose a runner from the files a repository already has. Nothing is granted. With `prepare`, first copy the outside packages this computer has into the Nix store. With `command`, propose that command of yours as the only check |
| `fetch` | Download exactly the packages that `suggest` offered under `fetch`, then propose again. `stop_checks` also stops this |
| `set_aside`, `stop_checks` | Try the granted tests on the untouched code and propose the grant without those that already fail. Stop such a trial |
| `accounts`, `save_account` | Read or set an API account, its key file and its monthly ceiling |
| `scorecard` | Compare how clients and models did in earlier runs |
| `choices` | List the models each route offers, and whom an automatic choice would ask now and why. Asks no model. With `refresh`, first ask the allowed routes for their lists |
| `enqueue`, `queue`, `dequeue`, `set_queue` | Add, read and remove queued runs, pause them or change how many run at once |
| `start_at` | Give a waiting entry a time to start by itself, or take it back. `enqueue` takes the same `start` |
| `find` | Runs that hold every word of `text`, in one `project` or in all |
| `used` | Requests and tokens of the last `days` by day, project and model |
| `clean`, `set_clean` | List or remove finished runs older than `days`, or do that once a day. Need `confirmed` |
| `set_awake`, `set_news` | Keep the computer awake while a run works. Ask once a day for the newest version |
| `work_queue`, `stop_queue` | Work through the queue, or stop it and what it started |
| `halt`, `resume` | Stop a run at the next safe point, or continue one that stopped or lost its worker |
| `approve` | Start the proposed parts of a larger goal, or change those that are left. Needs `confirmed` |
| `allow` | Raise the most requests an open run may make. Needs `confirmed` |
| `leave_out` | Take improvements out of a finished shift by number, and check the others again. Needs `confirmed` |
| `keep` | After a race, keep the change of another model by its `number`. Needs `confirmed` |
| `deliver` | Put a verified change on a new local branch. Needs `confirmed` |
| `undeliver` | Remove that branch while it is still as Formation made it and no worktree is on it. The change is kept. Needs `confirmed` |
| `pull_request`, `pull_status` | Show or send a pull request on GitHub, read its checks and remarks |
| `issues`, `watch`, `watch_now`, `end_watch` | Read open issues, and let [issues or failed checks on GitHub](#start-goals-from-github) start goals |
| `ready` | Say what is set up and what a run still needs |
| `adopt` | Create a project named after a folder and link it |
| `evidence`, `discard` | Read the full record, or remove a run with its copy |

A waiting run shows one request: which files matter, how to split the goal, the acceptance criteria, a change or a review. A split run that is on a part shows it under `current`. `consult` answers for the part. A typed `reply` names the part's own run and step. An answer to an older step is refused. A stopped or interrupted run keeps its journal, and `resume` continues from the last recorded transition. A stop request reports what Formation confirmed and nothing more.

A model must never send these actions itself. The host that connects people and models sends them and labels who answered. Saving a runner is an owner action.

## Ask a subscription client

A waiting run shows one request. `consult` sends that request to Codex, Claude Code, Gemini or [Grok Build](#use-grok-build) through the native client you are signed in to, and treats the answer as a reply. Formation holds no credentials for these clients. An [API account](#use-an-api-account) is a separate choice.

```json
{"v": 1, "action": {"action": "consult", "run": "5f1c0a9e2b7d4c63a1e8f09b2d3c4a5e", "step": 4, "advisor": {"client": "claude"}, "reviewer": {"client": "codex"}, "rounds": 6}}
```

| Rule | What Formation does |
|---|---|
| What leaves the computer | The request and the project text it carries: file names, the excerpts you or a model chose, check output, or the patch. Nothing else |
| Your limits come first | Each request passes the same subscription settings, daily limits and included-usage check as a blind review. A paused or limited client is not asked |
| A cap for each run | The run's `consults` policy sets how many requests it may send in total. The default is 12 and 0 keeps models out |
| Counted before sending | Each request is counted and journaled first. A provider's refusal, a stop or a failure still uses one. Given back are only a request that [the plan had no room for](#when-a-subscription-runs-out), and one that never left when the queue tries again by itself |
| One answer or nothing | The reply must be one JSON answer. Text around it, a second answer or an unknown field refuses the whole reply |
| Never repeated | A request that did not move the run is not sent again. `rounds` only continues after progress |
| Says why the last reply was lost | When a reply was cut off at the output limit, or was not one JSON answer, the next request for the same thing says so |
| A proposal like any other | Formation checks the answer against your policy and measures it with your checks. A model cannot verify anything |
| Review by someone else | The client and model that proposed a change cannot review it. Name a `reviewer`, or the run waits at the review |
| Who answered | The record marks replies Formation obtained itself. A typed reply carries only the name its sender gave |
| Stop | `halt` ends the wait for a client. Formation then says the request was stopped and that its usage is not known |
| Lost worker | The run says a request was interrupted and that its outcome is not known. Nothing sends it again by itself |

A recorded run never reaches a client. Neither does `resume`, including a resume confirmed from a voice or glasses session.

To try it, sign the client in with its own profile first, for Claude Code with `formation-claude connect`. Check the client's usage page and your limits under Subscriptions. Then begin a run with a small `consults` cap on a project whose text you are willing to send.

### When a subscription runs out

A plan has windows of some hours and of a week. When one is used up, the run waits and goes on by itself after the reset. You do nothing.

* The window and `formation status` say when it goes on. `formation limits` shows each client's pause.
* The request that the plan refused is given back to the run.
* With `auto`, another subscription that the run may use takes over at once. The run waits only when none is left.
* In a [race](#race-several-models), the models with room go on. A change that stands does not wait for a model without room. The race waits only when none stands and nobody can go on.
* If a client does not say when its window resets, Formation asks again after an hour.
* Grok Build's plan is read again every hour, which is free. With pay-as-you-go on, it waits from 90 percent of the plan. Once extra usage was billed, it waits for you.
* Your own daily limit works the same way. It ends at midnight UTC.

The run stands in the [queue](#queue-runs-across-projects) meanwhile. If [going on by itself](#go-on-after-a-restart-and-repeat) is on, the timer continues it, also after a restart. If not, one worker stays for it, and after a restart the window starts another when you open the run. A run that you allowed only some of its requests waits for you instead.

To ask sooner, resume the run, or clear the pause under **Subscriptions** or with `formation limits --unpause claude`. For Codex and Gemini, a usage check that finds room does the same. To end the wait, stop the run.

**Waiting never costs money.** Formation does not use an API account in place of a full plan, unless you named that account for the run. If a client reports overage, credits or something Formation cannot read, it stays paused until you have looked at billing. [ADR 107](adr/107-waiting-for-a-subscription.md) has the rules.

### The first live run

On 2026-12-25 Formation asked Claude Code for every reply of one run on its own repository. The goal was to include the workbench ledger in the support summary. The cap was eight requests and it used five, in 387 seconds. The included subscription paid.

| Request | Model | Input tokens | Output tokens | Outcome |
|---|---|---:|---:|---|
| Evidence | claude-sonnet-5-6 | 14,565 | 451 | Used |
| Criteria | claude-sonnet-5-6 | 143,619 | 21,082 | Used |
| Change | claude-sonnet-5-6 | 147,034 | 16,583 | Refused. Its summary was longer than allowed |
| Change | claude-sonnet-5-6 | 147,072 | 11,487 | Passed every check |
| Review | claude-haiku-5-5 | 14,312 | 3,333 | Accepted, with two findings |

Formation inspected the code, froze the criteria, applied the change, built and tested it and kept the patch. ALINA supplied the goal, the granted checks, the limits and the choice of models. A fresh clone then passed formatting, lint and tests outside Formation, and the patch is commit `1afc6c6`. The [record](benchmarks/2026-12-25/live-run-1.json) has the journal. Both models come from one provider, so the review was by another model and not by another company.

### Later live runs

On 2026-12-26 a second run stopped without a patch. Its granted checks were out of date and could not compile the code, and two replies were unusable. Check a grant on the untouched code before you start. A third run had a current grant. Claude proposed a warning for API accounts near their ceiling, and an OpenAI model accepted it through the API for $0.0085. It was verified on the first attempt. The [stopped run](benchmarks/2026-12-26/live-run-2-stopped.json) and the [verified run](benchmarks/2026-12-26/live-run-3.json) are both recorded.

### Live trials

On 2026-12-26 Formation did 14 more live runs through the Claude Code subscription. Claude Sonnet 5.6 proposed and Claude Haiku 5.5 reviewed. **13 were verified and one stopped for a good reason.** Nobody helped a run along. The [record](benchmarks/2026-12-26/live-trials.json) has every goal, request, journal and patch.

| Runs | Projects | Verified | Judged independently | Time |
|---:|---|---:|---|---|
| 10 | Small Python, Node.js, Go and Rust projects, two of them with outside packages | 10, all on the first attempt | Each delivered branch passed a test that no model had seen | 16 to 48 seconds |
| 2 | Formation's own worker | 2, one after a formatting failure was sent back | Read by ALINA and merged. The full checks passed afterwards | About 5 and 6 minutes |
| 2 | One of the small projects again, with only some folders open | 1 | Its branch passed the hidden test. In the other, only `src` was open and the check finds tests only under `tests`, so the model declined and said so | 12 and 17 seconds |

The [projects and hidden tests](../scripts/live_trials.py) can be run again. The runs used Formation's own suggestion for the checks.

Read this with care. The small projects are much easier than most real work, the goals were precise, one person wrote both the goals and the hidden tests, and both models come from one company. Fourteen runs cannot give a dependable rate. They do show that the whole path works on several kinds of project without repair.

The trials also found a fault. One run on Formation's own code changed a test script outside the folders it had been given, because the owner's limits covered a change and not the tests written before it. The limits now cover both, and each request says where it may write.

### Split goals, live

On 2026-12-26 Claude Sonnet 5.6 also split two larger goals and proposed every change, and Claude Haiku 5.5 reviewed. **Both were verified, and both delivered branches passed a test that no model had seen.** The [record](benchmarks/2026-12-26/live-split-goals.json) has every part, request, journal and patch.

| Goal | Parts | Requests | Time |
|---|---:|---:|---:|
| Four additions to a small Python ledger, two of them new modules | 4 | 19 | 137 seconds |
| Five additions to a small Node.js stock list, one of them a new file | 2 | 11 | 86 seconds |

Every part passed on its first attempt, so these runs show nothing about recovery with a real model. The synthetic checks cover that. The script that stood in for the owner approved the parts unread. ALINA wrote the goals and the hidden tests, and the projects are small. Two runs cannot give a rate.

The reviewer took two of Formation's internal record numbers for counts of tests. They are no longer sent.

### A race, live

On 2027-01-01 Claude Sonnet 5.6 and Claude Haiku 5.5 raced once, on a small made-up Python project whose goal asked for more units, strict errors and negative lengths. **Both changes passed the same frozen tests at the first attempt, and each was accepted by the other model.** Formation kept the one by Sonnet, with 109 changed lines against 130. The race took 65 seconds and 6 requests. Both changes then passed 20,000 random round trips and ten malformed texts that no model had seen. The [record](benchmarks/2027-01-01/live-race.json) holds both patches.

| Model | Requests | Input tokens | Output tokens |
|---|---:|---:|---:|
| Claude Sonnet 5.6, evidence, tests, its change and a review | 4 | 20,449 | 4,375 |
| Claude Haiku 5.5, its change and a review | 2 | 12,748 | 10,065 |

One race says nothing about which model is better, or whether a race gives better results than one model. A race in which a live model failed has not been seen.

### Projects Formation had not seen

On 2026-12-27 the same two models worked on three published open-source libraries, copied from this computer's own package caches. **All three goals were verified in the end, and every delivered branch passed a test that no model had seen.** Two of them needed a change to Formation first. The [record](benchmarks/2026-12-27/live-unfamiliar-projects.json) includes the run that stopped.

| Project | Goal | Result |
|---|---|---|
| go-humanize, Go | Correct sizes just below the next unit, in two places | Verified on the first attempt. 4 requests, 96 seconds |
| pico-args, Rust | Count and remove every occurrence of a flag | Verified on the first attempt. 4 requests, 78 seconds. Before that, Formation could not suggest its checks |
| roxmltree, Rust, about 6,500 lines | Find a node by its path and write a document back out as XML | The first run stopped after 6 requests and nearly 14 minutes. After a correction, a new run was verified in 3 parts. 15 requests, 402 seconds |

What the runs changed:

* **A Rust library without a lock file can be tested.** Many libraries do not commit one.
* **A split no longer asks for old faults to be repaired.** The request had said every granted check must pass after each part. This library already failed its lint and format checks, so the model planned to repair all of it.
* **A reply that reaches the output limit ends at once and says so.** The Claude Code client used to go on by itself, and Formation waited about six minutes for an answer it could not use.

While these were checked, one recovery check failed under load. A Git command killed together with its worker could leave a lock file in the private copy, and that run could then never resume. Formation now clears such a file, and [`check_cycle.py`](../scripts/check_cycle.py) covers it.

Read this with care too. Three libraries are few, ALINA chose them and wrote the goals and hidden tests, and all are well known, so the models may have seen their code in training. A check that already fails, such as lint here, protects nothing: new lint faults in a change were not noticed in these runs. Formation has [shown them since](#how-a-run-works).

### More real projects

On 2026-12-28 Formation was tried on 15 more published projects that this computer already had. First without a model: [`try_projects.py`](../scripts/try_projects.py) lets Formation suggest the checks, bring in the outside packages and run everything on the untouched code. **The tests of 10 of the 15 can be used, 2 of those after Formation left out tests that already fail. 5 can not.** The [record](benchmarks/2026-12-28/projects-tried.json) has every check and its output.

| Project | Files | Result |
|---|---:|---|
| direnv, Go with a vendor folder | 533 | Tests pass in 32 seconds, vet too |
| vte, Rust | 25 | Tests pass. Lint and format already fail |
| crossbeam-channel, Rust | 40 | Tests pass in 118 seconds, format too. Lint already fails |
| harfrust, Rust | 78 | Tests pass in 73 seconds, format too. Lint already fails |
| lyon_geom, Rust | 11 | Tests pass. Lint and format already fail |
| bitstream-io, Rust | 23 | Tests pass, format too. Lint already fails |
| brlaser, C++ with CMake | 29 | Tests pass in 22 seconds |
| zlib, C with CMake | 253 | Tests pass in 6 seconds |
| pdfplumber, Python with pandas, Pillow and pypdfium2 | 151 | 166 tests pass and 7 fail, 6 of them for want of Ghostscript. Formation leaves the 7 out |
| geopandas, Python with pandas, Shapely, pyproj and pyogrio | 398 | 2,096 tests pass and 3 need the network. Formation leaves the 3 out |
| brotli, Rust, 243,000 lines | 80 | **No.** The published package lacks the test data its tests are built with |
| avoid-ai-writing, Node.js | 746 | **No.** 30 of 37 test files pass. 6 ask Git about the project's history, which a check does not have. Formation cannot leave out Node.js tests |
| pyiceberg, Python with pyarrow | 283 | **No.** 34 test files need packages that were not here, and others need running services |
| fastmcp, Python | 1,281 | **No.** 15 test files need packages that were not here |
| kitty, Go, C and Python | 3,171 | **No.** Its Go code is partly written by its own build, which Formation does not run |

What the trials changed is in [ADR 093](adr/093-real-projects.md): Nix shells read without a network, Go vendor folders, Python environments and source found in more places, version files that a build writes, C and C++ with CMake, and small programs such as `git` and `sed`.

Then Claude Sonnet 5.6 looked for work in four of them, as [shifts](#shifts-live), and Claude Haiku 5.5 reviewed. The goal only said to fix real faults that a test can show. **All four ended verified, with five faults found and fixed.** Outside Formation, the new tests failed without each change and passed with it. The [record](benchmarks/2026-12-28/live-real-projects.json) has every request, journal and patch.

| Project | Fault it found and fixed | Effort |
|---|---|---|
| pdfplumber | Bytes that are not UTF-8 became empty in exported data. Annotations on a cropped page had the wrong coordinates | 10 requests, 293 seconds |
| geopandas | `set_geometry` with a `crs` changed the coordinate system of the table it was called on | 7 requests, 328 seconds |
| direnv | Asking for version 1.4 could pick 1.40 | 6 requests, 128 seconds |
| brlaser | A line of exactly the widest accepted size stopped the program | 6 requests, 119 seconds |

These are improvements nobody at those projects has seen or asked for, and nothing was sent to them. The first try on brlaser asked no model, because a Nix cleanup had removed its development shell and its check no longer passed.

Read this with care. ALINA chose the projects from what was already here, and prepared some of them: it made commits of published packages, put together the Python environments, and gave brlaser a development shell. Someone with a fresh checkout has to fetch the packages first. None of the three largest projects, brotli, fastmcp and kitty, could be used. Lint failures come from a newer Clippy than the projects use. No Java project was tried.

#### Twelve larger or harder ones

On 2026-12-29 twelve more were tried, pyiceberg and fastmcp for a second time. **The tests of 8 can now be used.** Formation [leaves out whole files of a large suite](adr/102-faulty-tests-and-large-suites.md), so a project that lacks a few packages is no longer lost. The [record](benchmarks/2026-12-29/projects-tried.json) has every check.

| Project | Result |
|---|---|
| tap.py, Python | Tests pass in 1.2 seconds |
| feedgen, Python | Tests pass |
| check, C with CMake | Tests pass in 389 seconds |
| lcms2, C with CMake | Tests pass in 36 seconds |
| docutils, Python | 464 tests pass after Formation leaves out 3 |
| SpeechRecognition, Python | Tests pass after Formation leaves out 4 |
| pyiceberg, Python with pyarrow | 1,921 tests pass after Formation leaves out 51 whole files, where 820 tests fail |
| fastmcp, Python | 4,871 tests pass after Formation leaves out 39 files and folders, where 300 tests fail |
| gi-docgen, Python | **No.** It needs typogrify, which was not here |
| flac, C with CMake | **No.** It needs Ogg, which was not here. Formation now names it |
| curl, C | **No.** CTest is not turned on in its top CMake file, and its Python tests do not run here |
| crabbox, Go, 1,219 test files | **No.** Its main tests need more than the 4 GiB of memory and disk a check may use. Those of one small part pass after Formation leaves out 13 |

Then Claude Sonnet 5.6 looked for real faults in 7 of them and Claude Haiku 5.5 reviewed. **They ended with 12 different fixes.** Outside Formation, the new tests failed without each change and passed with it. For fastmcp and pyiceberg only the folder of tests around the change was run there. The [record](benchmarks/2026-12-29/live-real-projects.json) has every request, journal and patch.

| Project | Faults found and fixed |
|---|---|
| tap.py | A plan after trailing comments was refused. A line that starts with "okay" was read as a test |
| feedgen | Attributes of Atom links were lost. An enclosure without a length wrote "None" |
| docutils | An undefined substitution inside another crashed it. So did a decoding error in a CSV table |
| SpeechRecognition | An error on opening the microphone was hidden by a second one. `record` lost a piece of sound between two calls |
| fastmcp | A low rate limit let no request through. Shortening a result lost its error mark |
| pyiceberg | Comparing an empty partition value raised an error |
| lcms2 | Asking for the parts of a property gave the first name every time |

Several of these took more than one shift, and Formation was corrected in between. Two improvements were lost because the model asked for a sound or data file as evidence, which refused its whole reply. The first shift on pyiceberg delivered nothing, because both new test files were broken themselves. Such tests can now be sent back once. In the next shift that happened for a correct reason, and the second tests could not run here either, so that goal still failed. Nothing was sent to any of these projects.

#### The two that needed packages

On 2026-12-31 the owner allowed 171 named npm packages, and two more projects were tried. Both use Vitest, and Formation first had to be corrected for it. The [record](benchmarks/2026-12-31/node-projects.json) has every check, request and patch.

| Project | Result |
|---|---|
| cloakbrowser, its Node.js part | 559 of 637 tests pass. 5 fail and 73 are skipped. The check passes after Formation leaves out 4 files, which need a build or a browser |
| crabbox, its Node.js worker | 5,268 of 5,318 tests pass. 40 fail and 10 are skipped. The check passes after Formation leaves out 9 files. Under load it once failed on a test with a limit of 5 seconds |

Claude Sonnet 5.6 then looked for faults in both, and Claude Haiku 5.5 reviewed.

* **cloakbrowser: one fix, verified.** A proxy password or name with a letter such as "ä", already percent-encoded, was decoded byte by byte and reached the browser wrong. Outside Formation all 16 new tests failed without the change, and all 58 proxy tests passed with it. Python's own `unquote`, which the code says it follows, gives the same results.
* **crabbox: nothing found** that was worth changing.

The first shift on cloakbrowser kept nothing. The model chose a fault in the project's Python part, where the granted check does not run. Models are now told in which folder each check runs and to leave out faults that no check could show. Nothing was sent to either project.

### Download missing packages

When a check needs packages that are not on this computer, Formation can download them. It says how many, for which folders and from where, and asks first. Choose **Download what it needs** in the window, answer the question of `formation checks --suggest`, or use `formation checks --download`. A general `--yes` does not include it. **Ctrl+.** stops a download in the window, and nothing is kept from it.

| Kind | What it follows | Registry |
|---|---|---|
| Node.js | `package-lock.json`, version 2 or 3 | registry.npmjs.org |
| Rust | `Cargo.lock` | crates.io |
| Go | `go.sum` | proxy.golang.org |
| Python | `uv.lock` with pytest in it, ready-made wheels only | pypi.org |

* **Only what the lock file names.** Each package needs a checksum there and must come from the registry above. If one comes from Git, a web address or another registry, Formation names it and downloads nothing.
* **Nothing in a package runs.** Install scripts are skipped and nothing is built. Some packages may then not work, and the offer says how many have such a script.
* **The package tool is shut in.** It sees a copy of the commit, a folder of its own and the network, and not your home folder, your sign-ins or the project's own registry settings. It ends after 20 minutes or 6 GiB.
* **The checks still have no network.** Your repository is not changed. The packages stay in Formation's own folder until the lock file changes or you unlink the project.

A company's own mirror can take the place of a registry. Set `FORMATION_NPM_MIRROR`, `FORMATION_CRATES_MIRROR`, `FORMATION_GO_MIRROR` or `FORMATION_PYTHON_MIRROR` to an `https` address without a name or password in it. [ADR 112](adr/112-download-missing-packages.md) has the reasons.

### Checks outside the criteria, live

Later on 2026-12-27 the two Rust goals above were run again, after Formation learned to [watch the checks that the criteria leave out](adr/082-checks-outside-criteria.md). Both libraries already fail lint and format. **Both goals were verified, and both branches passed the hidden test.** The [record](benchmarks/2026-12-27/live-checks-outside-criteria.json) has every request, journal and patch.

| Goal | What the left-out checks showed | Result |
|---|---|---|
| pico-args | The first change passed its tests, and the format check printed 22 new lines. The reviewer rejected it. The second change added none | Verified on the second attempt. 6 requests, 99 seconds |
| roxmltree | No new line in any of the 3 parts or the whole | Verified in 3 parts. 15 requests, 369 seconds |

The reviewer rejected the first change mostly for faults it believed it saw in the code, and some of those findings were wrong. It mentioned the format as well. So this shows that the comparison works on real output without false alarms here. It does not show that a reviewer weighs it well. A lint tool that stops at its first failing file can also hide a new fault behind an old one.

No reply was cut off in these runs. What a model is told after that has only been checked with a synthetic client.

### Shifts, live

On 2026-12-27 Claude Sonnet 5.6 looked for work and did it, and Claude Haiku 5.5 reviewed. Nobody told them about any fault. The [record](benchmarks/2026-12-27/live-shifts.json) has every improvement, request, journal and patch.

| Project | Found and done | Requests | Time |
|---|---|---:|---:|
| A small Python project made for this, with three faults its README contradicts | All three, then two more on a second look. Each of three hidden tests passed | 24 | 100 seconds |
| pico-args, Rust | Five: values out of order, two cases of text that is not UTF-8, a false match on `--`, and its lint failures | 24 | 387 seconds |
| go-humanize, Go | Four: a number destroyed by formatting it, inexact byte counts, and wrong output for very large numbers in two places. A fifth was left out | 20 | 248 seconds |
| Formation's own worker, Rust | Three: removed work that the queue could start again, a time limit that counted a pause, and a step that failed when the copy was being read | 14 | 766 seconds |
The original tests of both libraries still passed on the delivered branches, in pico-args with five sets of features. ALINA read the changes and judged each fault to be real. The authors of the libraries have not seen them.

The improvement left out in go-humanize is the most useful result. The model had named a fault from reading. When it had to write a test for it, it found that the fault was not there and declined.

The first shift on Formation's own worker stopped after one request it could not send. The evidence and the new tests together were larger than one request may be. Formation now leaves out whole files until a request fits, starting with those the goal does not name, tells the model which ones and keeps their names in the evidence. If a request still cannot be sent, the shift leaves out that improvement and goes on. The second shift is the one in the table. ALINA read its three changes, judged each fault to be real and took them into this source unchanged, with the tests Formation wrote for them.

Later that day the same models worked on cyclopts, a Python command-line library of about 27,000 lines and 4,400 tests. **Formation suggested its check, found three faults and fixed them in 8 minutes with 14 requests.** ALINA reproduced each fault before the change and saw it gone after. The [record](benchmarks/2026-12-27/live-python-library.json) has every request and the patch.

| Fault | Before | After |
|---|---|---|
| `-vo=out.txt`, short options written together | The value is `=out.txt` | `out.txt`, as with `-o=out.txt` |
| `--d.key=false` for a dictionary of yes or no values | An error that the value is missing | `False` |
| Three numbers for a list of pairs, from an environment variable | The third number is dropped silently | An error |

The trial also showed two things that were missing:

* **One fix rewrote a test that was already there.** That test recorded that a nested list gives an empty result, and the fix makes it an error. The new version may well be better, but it is a choice for the library's authors. The reviewer mentioned it among its findings, and Formation's own result did not. It [does now](#when-a-change-rewrites-tests-you-already-had).
* **The first start ended before any request.** It ran with a different `bash`, and 7 of the 4,443 tests fail there. The only granted check failed, so there was nothing to measure a change with. The owner can now [leave out tests that already fail](#leave-out-tests-that-already-fail).

On the same day they worked on ipaddr.js, a JavaScript library that reads IP addresses. The published package has no tests, so ALINA added three small ones and the vitest test tool, whose compiled parts ran in the sandbox with no change to Formation. **Formation made four improvements in under 4 minutes with 18 requests.** The [record](benchmarks/2026-12-27/live-node-library.json) has every request and the patch.

| Fault | Before | After |
|---|---|---|
| `0XC0.168.1.1`, a capital X | Read as `0.168.1.1`, silently | `192.168.1.1` |
| `64:ff9b::192.0.2.1`, a valid IPv6 address | Rejected | Read correctly |
| Text that is no address | An unrelated error from inside the library | The library's own error |
| Three methods that its type file promises | Missing | Present |

ALINA compared 60,000 made-up IPv6 texts with Python's own reading. The library rejected 3,840 valid addresses before and none after, and no result changed to a wrong one.

Leaving out the second one shows why the checks run again. Git separates it from the others without a conflict, and then four tests fail, because the third builds on it. The other three can each go.

Both trials left one question open. A shift was all or nothing, so an owner who disliked one fix could not keep the others. Now they can [leave one out](#leave-one-improvement-out).

### Nights and the mornings after, live

In the night from 2026-12-28 to 2026-12-29 the same models worked through five queues with nobody watching. Then a script did what an owner would do in the morning with the `formation` command: put one result on a branch, merge it and bring the others up to date, until none was left. The [record](benchmarks/2026-12-28/live-nights.json) has every run, journal, opinion, patch and token count.

| Night | Projects | Merged | Requests | Night and morning |
|---|---|---:|---:|---:|
| 1 | go-humanize, roxmltree, pico-args | 7 of 8 | 56 | 22 and 5 minutes |
| 2 | go-humanize, roxmltree | 7 of 7 | 42 | 14 and 4 minutes |
| 3 | Formation's own worker | 2 of 4 | 24 | 36 and 3 minutes |
| 4 | Formation's own worker, the two pieces that night 3 lost | 2 of 2 | 8 | 11 and 3 minutes |
| 5 | Formation's own worker, in parts no run had read | 7 of 8 | 39 | 62 and 21 minutes |

After nights 1 and 2 the projects' own tests passed on the merged code, and the new tests failed on the old code. One result met a conflict and was done again by a model. The others that waited followed without asking one.

**The nights were most useful for what went wrong.** Two shifts found the same fault. A third attempt repeated the fault of the first. Good tests were lost over their formatting, and some were put in the very file that had to change. [ADR 101](adr/101-less-good-work-lost.md) has what changed. The projects and goals differ from night to night, so the numbers do not measure how much each fix helped. In night 4 the new formatting step was needed once. Asking again for tests was not needed, so only [a check with recorded replies](../scripts/check_tidy.py) has shown it.

**Night 5 lost a piece to a refusal that helped nobody.** The model chose good files that together were larger than 512 KiB. It had been shown no sizes, so asked again it chose the same ones, and the run ended. The same had happened twice in [earlier trials on other projects](benchmarks/2026-12-28/live-real-projects.json). Formation now keeps the files that fit, in the order they were named, and the journal says how many it left out.

Formation's own source now holds what nights 3 to 5 made:

| Fault | What an owner would have seen |
|---|---|
| A full stop after "Ask for changes to result two" | The request was not understood |
| Failed Rust tests in quiet output | They could not be left out of a check |
| A crate in a Rust workspace whose lock file is at the top | Wrong checks were suggested |
| The timer turned on when the computer had been awake for hours | The health report said at once that it had not run for hours |
| Two improvements that change neighbouring, repeated lines | A deletion could move past another change of its own side, and the wrong line went |
| A `.git` that a build left in a folder below the top of a private copy | It outlived the clean-up, and a later tool could find it |
| Undoing a delivery while a `git bisect` had started from its branch | The branch was removed from under the bisect |
| One Ollama model that refuses | None of the other installed ones was tried |
| A goal that names `schema.rs` | `a.rs` counted as named too, and could take its place in a full request |
| A run that another computer had already shown, then a refused connection | The run was taken to have never left |
| A run sent again to a computer that still had to remove its last copy | That removal was forgotten, or removed the new one |

ALINA changed three of the eleven. The third fix used the lock file of any crate above, and Cargo does that only inside a workspace. The model had followed its goal exactly, the goal was incomplete, and neither the checks nor the reviewer noticed. The fix for names in a goal missed names after a tab and in languages without spaces. The last fix would have left a mark on a computer that was never reached, and removing that computer would then have asked about copies it never had. One test passed with or without its change, which the reviewer did say. The piece that night 5 lost named a real fault as well: a check that was no longer allowed was silently left out of the final result. ALINA fixed that one. **A verified change meets its goal. Whether the goal is right is still for you to read.**

### Formation on its own code, live

Later on 2026-12-27 the same models worked on Formation's own headless worker. They were told where to look and what counts as a fault, and no fault was named. **Formation found and fixed eight in 35 minutes with 38 requests.** ALINA read each one, judged all eight to be real and took them in. The [record](benchmarks/2026-12-27/live-self-improvement.json) has every request and the patch.

| Fault | What an owner would have seen |
|---|---|
| A lock file that a killed worker left in one folder | Every later change to that copy refused |
| An edit that makes a file larger than 1 MiB | The run stops, and stops again at every resume |
| An edit to a file that already holds a form feed or a text direction mark | Refused for characters the edit did not add |
| A change to a text file that is not UTF-8 | The run can never finish |
| A model that names one file twice as evidence | It counts twice toward the limit |
| Two batteries, of which only one drains | Low power does not hold back queued work |
| A failing Rust test that should panic | It cannot be left out of a check, because its name is read wrong |
| A failing pytest test with ` - ` in its parameter | The same |

The last two were in code written the same day. ALINA changed one thing: the test for the second fault wrote to the data folder of whoever ran it. The sandbox hid that, and nobody running the tests by hand would have been told. Read the tests a model writes as well as its changes.

The batch also tried [leaving one out](#leave-one-improvement-out) on real work. The first build refused to separate two unrelated fixes, because each had added a name on neighbouring lines of one list. Formation now joins neighbouring lines itself. After that, six of the eight could each go alone. The other two were refused for a reason: one shares lines with a later fix, and another is needed by a later test.

### Formation on its own window, live

The same evening Formation was given a grant for its own desktop code and the same kind of goal. **It found and fixed eight more faults in 49 minutes with 35 requests.** ALINA judged all eight to be real and took them in. The [record](benchmarks/2026-12-27/live-self-desktop.json) has every request and the patch.

| Fault in the window | What an owner would have seen |
|---|---|
| A refused start emptied the goal field | The words they typed were gone |
| Any run was shown as the one this window was working on | Another run's progress, and a Stop button for the wrong run |
| Each step of a run opened it again | Going back to the list did not last |
| The offer to send was tied to no run | The next run they opened asked to send to a model |
| An earlier look at the queue counted as the answer | "Added", before it was |
| A refresh replaced the reason for a refusal | No reason why nothing happened |
| Ctrl J on a partial reply | The reply was gone, and nothing was attached |
| Marks outlived the run they were made in | Escape on the list did nothing |

**Its tests were weaker than its changes.** The project had no way to test the window without a display, so seven of its tests searched the source for certain words. Such a test passes whatever the window does. Neither the checks nor the reviewer objected. ALINA replaced them with tests that [open the window](../desktop/gpui/src/runs/window_tests.rs), press its keys and answer in place of the worker. Each of the seven faults in the run window was then put back, one at a time, and a test failed for each. A model can only test what a project lets it test. Formation now [notices such tests](#when-a-test-only-searches-the-code).

Read this with care. A few small projects cannot give a rate, the models may know the libraries from training, and nobody outside this project has judged the work. A shift says what it did. It cannot say what it missed.

## Use an API account

An API account is billed for each request and is separate from any subscription. All are off until you turn one on. [ADR 078](adr/078-metered-api.md) and [ADR 103](adr/103-models-from-any-provider.md) record the rules.

| Account | `formation account` | In `--answers` and `--among` | To know |
|---|---|---|---|
| Anthropic, OpenAI | `anthropic`, `openai` | `anthropic-api`, `openai-api` | |
| xAI | `xai` | `xai-api` | During the beta of Grok 5 only selected teams have it in the API |
| Google | `google` | `google-api` | With a key that has no billing, Google may use your text to improve its products |
| OrcaRouter | `orcarouter` | `orcarouter` | Passes your text on to the maker of the model. Names look like `grok/grok-4.7` |
| Abliteration.ai | `abliteration` | `abliteration` | Its models are changed so that they refuse less |
| Experiential Labs | `explabs` | `explabs` | Passes your text on. Turn off training on your data in its own settings |

The last five have not been tried with a real account yet.

1. Put the key in a file that only you can read, by itself on one line. Formation asks for the path and never for the key. If the key is already one entry of a private settings file, give `/full/path#NAME` instead of making a copy.
2. Press Ctrl B on the runs page. Choose the provider, enter the path and set a monthly ceiling.
3. Press Ctrl Shift B to turn it on. The account's models then appear among the choices for who answers and who reviews.

![An API account with its key file and monthly ceiling, before it is turned on](previews/native-runs-accounts.png)

```json
{"v": 1, "action": {"action": "accounts"}}
```

Formation reserves the most a request could cost before it leaves, and refuses one that does not fit under the ceiling. It settles at the reported use. After a stop or a timeout the reservation stays held, because the provider may still bill it. A credit, quota or key refusal pauses the account. Nothing is retried and nothing moves to another account. Set a limit on the provider's own page as well, because Formation counts only what it sends.

## Use a model on this computer

[Ollama](https://ollama.com) can answer a run's requests with a model you installed in it. That needs no account and costs nothing, and no project text leaves the computer. [ADR 100](adr/100-models-on-this-computer.md) records the rules.

1. Start Ollama with its cloud features off: `OLLAMA_NO_CLOUD=1 ollama serve`. Formation refuses it otherwise.
2. Install one model or, better, two. One writes and the other reviews. A model of at least 7 billion parameters made for code is a sensible start.
3. Name them. In the window, choose **Ollama** among those who answer if you have one model. With more, [let Formation choose](#let-formation-choose-the-model), allow **Ollama** and fix a model for each request.

```sh
formation improve --answers ollama:MODEL --reviews ollama:OTHER "GOAL"
```

* Each name is the one `ollama list` shows, with its tag. `ollama` alone means the only model there is.
* A model holds a limited amount of text. Formation leaves out whole files that do not fit and names them in the evidence.
* It can write and change files, not delete them.
* Small models are wrong more often. Your checks and the reviewer decide, as they do for any other model.
* On [another computer](#run-on-another-computer), the Ollama there answers.

**Tried with very small real models.** On 2026-12-29 a virtual machine without a graphics card or any sign-in was the other computer. The whole path worked, but models of about 0.6 billion parameters are too small for real use. In the last trial the writer solved one of three one-function tasks against the owner's tests, on its third attempt. That change then waited for a review. Where the model also wrote the tests, a pass says little, because the tests can be too weak. Paired with a second tiny model as reviewer, nothing was verified: it rejected every change that passed, the correct one too. [Record](benchmarks/2026-12-29/own-model.json)

**Tried with a 7 billion parameter model.** On 2026-12-31 Qwen2.5-Coder 7B (4.7 GB) did the same three tasks on such a machine, at one to four minutes for each change. Every reply could be read. Two of three changes passed the owner's tests, each on the second attempt, and waited for a review. A repeat passed none of three. The model often writes a file with only the new function and loses the old one. In another try it replaced the old function and asked to rewrite its test. So protect the tests you have, name a second model or yourself as reviewer, and read the change. [Record](benchmarks/2026-12-31/own-model.json)

```json
{"v": 1, "action": {"action": "consult", "run": "RUN", "step": 1, "rounds": 8,
  "advisor": {"client": "ollama", "model": "MODEL"}, "reviewer": {"client": "ollama", "model": "OTHER"}}}
```

[Other coding agents](54-other-agents-and-apps.md) can answer too, in a sandbox of their own.

## Let results suggest a model

`scorecard` compares the clients and models that proposed changes in your finished runs over the last 90 days. It counts the first change of each run, says how often it passed the checks and shows the uncertainty. It suggests one only when two have at least eight runs each and one is clearly ahead. The window shows the suggestion beside the choice. It never applies it to a route you named, and it says when the suggested route is paid. It needs finished runs in your own library before it can suggest anything.

## Let Formation choose the model

On the runs page, press Ctrl I. Formation then picks a model for each request, and a card shows whom it would ask now and why. Press Ctrl Shift I to read each route's list of models. Nothing is asked until you start and confirm.

![The routes a choice may take, with one model fixed for the change](previews/native-runs-choosing.png)

* **Routes.** "Signed-in subscriptions" allows any of them and no API account. Choose routes by name to allow only those. An API account appears only while it is on, and it says that it costs money.
* **One model for one kind of request.** "Always this one" keeps the model shown, and "Next model" moves to another. Nothing stands in for it.
* **A model you prefer.** Type its name, such as `grok-5`, and choose Prefer on a line. It is used there once an allowed route offers it. Until then Formation chooses.
* **Afterwards.** The run's details give the reason for every choice.

The choice applies to new runs, queued and repeated work, and goals from a private session. A run keeps the bounds it began with.

### From the command line

`formation improve --answers auto "GOAL"` lets Formation pick a model for each request. `--among claude --among grok` allows only those routes, and `--prefer survey=grok-5` names a model you think is best at something. Headless, give `auto` as the advisor, the reviewer or both. It works for single runs, split goals, shifts, queued and repeated work. [ADR 092](adr/092-automatic-model-choice.md) records the rules.

```json
{"v": 1, "action": {"action": "consult", "run": "RUN", "step": 1, "rounds": 8,
  "advisor": {"client": "auto"}, "reviewer": {"client": "auto"}}}
```

It takes the lightest model that fits the request. Finding files and reviewing need less than writing criteria or a change. A large request, or an earlier reply that was no use, asks for a stronger model. Your project's own results can raise or lower a model after eight runs. Among models that fit, it spares a plan that is at least 80 percent used, prefers what a subscription includes, and prefers a reviewer from another company. The journal and the evidence give the reason for every choice.

**It never spends money unless you name the paid route.** Set the bounds when a run begins, in its `policy`:

| Policy | Meaning |
|---|---|
| no `choosing` | Any subscription client that is signed in. No API account and not Ollama |
| `"choosing": {"among": ["ollama"]}` | Only [models on this computer](#use-a-model-on-this-computer) |
| `"choosing": {"among": ["claude", "anthropic_api"]}` | Only these routes. The Anthropic API may be billed, under your ceilings, and only when no included model will do |
| `"choosing": {"prefer": [{"request": "survey", "model": "grok-5"}]}` | A model whose name begins like this, for that request, whenever an allowed route offers it. An included model still comes before a paid one |
| `"choosing": {"fixed": [{"request": "change", "advisor": {"client": "claude", "model": "claude-opus-5-6"}}]}` | This exact model for that request, and nothing in its place |

If a client refuses before anything was sent, for example because it is signed out, another allowed route is asked, and that counts as one more request. A request that did leave is never moved. If nobody is left, the run waits and its journal says why.

`choices` shows what each route offers. Claude Code, Codex and Grok Build are asked for their own lists, and an API account for its provider's list, at most once a day. No prompt is sent. Gemini uses the names built into Formation. A model whose family Formation does not know is listed, and picked only if you prefer it.

## Use Grok Build

A Grok plan reaches models of several makers through one client. Install Grok Build, then run `formation-grok connect` and sign in. Formation keeps this sign-in apart from your usual one. [ADR 103](adr/103-models-from-any-provider.md) records the rules.

* Name a model with `--answers grok:grok-4.7`, or leave it to `auto`.
* **Formation stops before pay-as-you-go could begin.** It reads your plan before every question. From 90 percent on it sends nothing while pay-as-you-go is on. With it off, the whole plan can be used. `formation-grok usage` shows both.
* Claude Opus through Grok and through Claude Code is the same model, so one never reviews the other's change.
* A model that your plan does not offer yet, such as Grok 5 during its beta, can be [preferred](#let-formation-choose-the-model) now and is used once it is listed.
* Every tool of the client is denied. It only answers.

## Queue runs across projects

Add several improvements, in one project or many, then start the queue once. [ADR 079](adr/079-run-queue.md) records the rules.

![The queue, with the clients it may ask named before it starts](previews/native-runs-queue.png)

* Adding an entry sends nothing. Before you start, the window names every client the queue may ask.
* Projects take turns. One project has one run at a time. Up to four projects can run together, and one is the default.
* A run starts only when the computer has enough memory, processor and power for its checks. A waiting entry says what it waits for.
* The queue continues when the window closes. After a restart of the computer, start it again, or let Formation [go on by itself](#go-on-after-a-restart-and-repeat).
* A run that needs you is marked and the queue goes on. A request whose outcome is unknown is never sent again.

```json
{"v": 1, "action": {"action": "work_queue"}}
```

### Go on after a restart, and repeat

![A shift that repeats every night, with going on by itself turned on](previews/native-runs-repeats.png)

* Press **Ctrl+Shift+H** in the queue to let this computer go on by itself. Formation adds one timer to your account's service manager. Every quarter of an hour it goes on with a queue you started and with work you repeat, and otherwise ends at once. Press the keys again to remove it. It is off until you turn it on.
* Press **Ctrl+Shift+T** to be told when queued work is done. You get one notice on this desktop, such as "2 results are ready. 1 run needs you." It names no goal or project. Turning it on shows one now.
* To repeat a [shift](#let-formation-find-the-work), choose **Repeat** with **Ctrl+Shift+F** and a time of day, then press **Ctrl+Shift+Enter**. Saving it sends nothing.
* A repeat waits until the project has a new commit since the last time. So work that you have not taken up yet is not done again. The queue says so.
* Once a project holds more than 50 private copies, a repeat removes its own oldest results. The last three stay, and so does a verified change that is on no branch yet.
* An entry you only added still waits for you. A pause or a stop holds repeats too, until you start the queue again.
* **Do it once now** starts saved work at once, whether or not the project changed. So does `Start the repeated work` in a [private voice or glasses session](48-project-controls.md#development-runs), after it reads out the goal, the models and the limits.
* It runs while you are logged in. To run it before anyone logs in, turn on `loginctl enable-linger` for your account yourself.

```json
{"v": 1, "action": {"action": "repeat", "project": 1, "goal": "Find and fix what matters most.",
  "policy": {"shift": {"most": 6, "minutes": 120}, "consults": 56, "preapproved": true},
  "advisor": {"client": "claude", "model": "claude-sonnet-5-6"},
  "reviewer": {"client": "claude", "model": "claude-haiku-5-5"},
  "every": {"days": 1, "at": 120}}}
{"v": 1, "action": {"action": "set_background", "on": true}}
{"v": 1, "action": {"action": "set_notice", "on": true}}
```

`at` counts minutes after midnight. End a repeat with `end_repeat` and its number. [ADR 084](adr/084-going-on-alone.md) records the rules.

### Start at a set time

Something for tonight needs no repeat. Describe it, press **Ctrl+Shift+E**, write `22:30`, `tomorrow 06:00` or `3d 06:00`, read whom it will ask and press **Ctrl+Shift+Enter**. An entry already in the queue can get a time too, and give it back.

```bash
formation improve --start 22:30 "Cover the parser with tests"
formation queue start-at 3 tomorrow 06:00
formation queue start-at 3 off
```

* You confirm once, when you set the time. Nobody asks again when it comes.
* With [going on by itself](#go-on-after-a-restart-and-repeat) on, the timer starts it, also after a restart. Without it, one worker waits until the computer is turned off.
* Formation does not wake a sleeping computer. Work that was due starts once, after it wakes.
* Stopping the queue takes every set time back. A pause holds the work until you end the pause.
* The time is this computer's own clock. `formation health` names the next start, and says so when nothing is there to do it.

In a [private voice or glasses session](48-project-controls.md#development-runs), say `Start work at 22:30 on`, then the goal. On the [phone](52-phone.md), set the time under the goal.

### Keep the computer awake

`formation queue awake on`, or the same button in the queue, holds off sleep while a run works on this computer. It is off until you turn it on.

* It holds only on mains power. On battery, Formation lets go within seconds.
* It ends with the run, with a stop and with a lost worker.
* Closing a laptop's lid, a nearly empty battery and your own request still put it to sleep.

It uses the computer's own `systemd-inhibit`, so `systemd-inhibit --list` shows it.

### Find an earlier run

```bash
formation find negative amount
formation find --project calculator src/pay.py
```

It finds runs that hold every word in a goal, a summary, a changed file, a branch or a pull request, and says where. Large and small letters are the same. The start of a run's number works too. In the window, press **Ctrl+Shift+S**. In a private session, say `Find results about`, then a few words. The list it reads is numbered like `Results`, so `Read result two` goes on from there.

### Clean up old results

Each finished run keeps a private copy of its project.

```bash
formation clean              # list those older than 30 days, then ask
formation clean 14 --always  # the same after 14 days, and then once a day
formation clean off
```

A run goes only when all of this holds:

* It is finished, and nothing happened to it for the days you name. Putting it on a branch counts.
* It has no verified change, or its commit is on a local branch of your repository now. With [several repositories](56-several-repositories.md), each that got the change must have it. Formation looks at the repository each time, so a deleted branch keeps the run.
* It is not among the newest three of its project.
* No unfinished work starts from it.

Stopped runs and [conversations](55-edit-live.md) always stay. Removal is for good. Your branches are not touched, and what the run used still counts below.

### See use over time

`formation usage`, `formation usage --days 7`, **Ctrl+Shift+Y** or `How much have I used?` show requests and tokens by project, model and day. The numbers are Formation's own records of runs, [questions about results](#ask-a-question-about-a-result) and conversations. They leave out what you ask in a client's own window and the answers in [Local chats](42-develop.md). No provider is contacted. A client that reports no tokens is counted by requests, and the sum says how many those are. `formation limits` shows what a plan has left.

### Hear about new versions

`formation queue news on`, or the button in the queue, asks GitHub once a day for the number of the newest release. It is off until you turn it on. The request holds Formation's name and nothing about you, but GitHub sees your address, as with any page. `formation health` and **Home** then name the new version. With notices on, you get one for each version. Nothing is downloaded or installed. [Upgrade](51-install.md#upgrade-or-remove) when it suits you.

[ADR 120](adr/120-everyday-improvements.md) records the rules for all six.

### Leave it alone for a week

In the window, **Home** shows what needs you and **Show setup** adds every line. **F1** also finds it as **Health**. Elsewhere, use `formation health` or the request below. Every line says how one thing is, and one that is not done says what to do. The command ends with exit code 3 when something needs you.

```json
{"v": 1, "action": {"action": "health"}}
```

| Line | What it looks at |
|---|---|
| Saved work | Whether the ledger is sound, and how old its copy is |
| Going on by itself | Whether the timer is on, when it last looked and why it failed |
| Queue | What waits, what holds it up and how many entries need you |
| Repeated work | Whether each repeat could start on time |
| Last seven days | How many runs ended with a verified change, and how many without |
| Disk space | How much is free |
| An API account | Only when it is paused or near its ceiling |
| Cleaning up | Only with a rule: what it says and what the last look removed |
| Version | Only when you asked for it: the newest one known |

What happens when something fails while nobody looks:

| What happens | What Formation does |
|---|---|
| Its worker is lost, for example in a restart | It goes on within 15 minutes. Only a request that was on its way is left to you, because it may have been counted. A shift leaves that improvement out and goes on |
| The disk has too little room, or the network is gone | The run waits where it is and says so. No request is sent |
| A request cannot leave, for example because a client is being updated | Formation gives it back to the run's limit and tries again after 15 minutes, then less and less often, up to every 6 hours |
| The computer sleeps | Work that was due starts after it wakes. The sleep does not use up the time of a shift |
| The clock is wrong for a while | Repeats go on at their time once it is right |
| Formation is upgraded during a run | The run ends as it began, and the new version takes the rest |
| The system is upgraded and its service manager starts again | A check that got no sandbox in that moment has not run. It waits up to 15 seconds in all and is tried again |
| Formation's saved work is damaged | Nothing starts. After an hour you get one notice, if notices are on. The health report offers the last daily copy |

To go back to that copy, press **Go back to the last copy…** on **Home** and confirm, use `formation health --repair` or send the request below. It keeps the damaged file for two weeks, pauses the queue and stops every open run. Work since the copy is not in it. Turning off going on by itself deletes the copy.

```json
{"v": 1, "action": {"action": "mend", "confirmed": true}}
```

[ADR 095](adr/095-left-alone-for-a-week.md) records the rules.

**What was tried.** [`check_week.py`](../scripts/check_week.py) moves the worker's clock through eight days in minutes, with synthetic clients. It ends the worker after each durable write of a run and of a shift, and after each it checks that the work was finished or left to its owner and that no request was sent twice. It also fills the disk, puts the computer to sleep, sets the clock wrong, cuts the network, replaces the program and damages the files.

**What it found.** The weak places were found by reading the code while writing it, so it did not show them failing in the earlier version. Running it found one fault in the new code: with a full disk, a worker did not stop after its last run ended. One more case came from a real system upgrade on the owner's computer, which most likely took the service manager away for a moment and stopped a queued run in another check. No real week has passed yet.

### Start a new goal from a private session

![The queue with new goals from voice and glasses turned on](previews/native-runs-spoken.png)

* In the queue, press **Ctrl+Shift+N** to let your private voice and glasses sessions start new goals in the chosen project. It takes the models and the required checks chosen on the page at that moment. Choose how many goals a day next to it.
* In a [private session](48-project-controls.md#development-runs) with the grant to manage projects, say or type `Start work on`, then the goal. You hear the goal, the models and the limits. It starts only after you confirm.
* Ask for `Run status` to hear how far it is, and say `Put the run on a branch` once it is verified.
* When there are several, say `Results` to hear what is finished, `Read result two` to hear what one does and `Put result two on a branch` to keep it.
* If you had said `Stop the queue`, starting a goal ends that stop, and the card says so.

```json
{"v": 1, "action": {"action": "allow_spoken", "project": 1, "daily": 3, "policy": {"consults": 12},
  "advisor": {"client": "claude", "model": "claude-sonnet-5-6"},
  "reviewer": {"client": "claude", "model": "claude-haiku-5-5"}}}
```

On 2026-12-27 a goal started this way with live models was on a branch after 17 seconds, using a session and no window. The project was small and the commands were sent as text. [Record](benchmarks/2026-12-27/live-session.json).

Take it back with `end_spoken`. [ADR 085](adr/085-new-goals-from-a-session.md) records the rules.

### Start goals from GitHub

An issue can become a goal, and so can a failed check. Formation uses the sign-in of GitHub's own command line, `gh`, as for a [pull request](#open-a-pull-request). It only reads here. It posts no comment and changes no label.

**Start one yourself.** Press **Ctrl+G** on the Runs page and choose an issue. Its words go into the goal field, where you can change them before you start. In a terminal:

```sh
formation issues                 # the open issues
formation issues 12              # the goal that issue 12 would make
formation improve --issue 12     # start it, after you read it
```

**Let your label start it.** Open the queue with **Ctrl+J** and turn on **Work on issues I label**, or use the command. You choose who answers, who reviews and how many goals a day. From then on, put the label `formation` on an issue from any device, and find a tested result later.

```sh
formation watch issues --answers claude --reviews codex --daily 4
formation watch checks --branch main
formation queue background on    # look every 10 to 15 minutes
formation watch                  # what may start work, and what holds it up
formation watch now 1            # look at once
formation watch end 1            # take it back
```

| What you see on GitHub | What Formation does |
|---|---|
| You put the label on an issue | Starts one goal from its title and text |
| Somebody else, or an issue form, put it on | Starts nothing, and says so |
| The title or text changed after your label | Waits. Read the issue, take the label off and put it back |
| You put the label on again later | Starts one more goal |
| The checks of the newest commit still run | Waits for them |
| One of them failed | Starts one goal from that commit, with the names of the checks and the end of their records |
| A repair you have not taken up yet | Starts no other repair |

* **Issue text is somebody else's.** It describes the work and decides nothing else. It cannot choose the project, the models or the limits. Comments below the issue are left out.
* **You still decide what is delivered.** Every goal needs a reviewer, and the result waits for you. If you open a pull request for it, its text closes the issue when you merge.
* **A stop holds here too.** While the queue is stopped, Formation does not look.

**Limits.** It reads github.com only, not Linear or Jira. It needs the failed commit on this computer, so run `git fetch` when it asks. It does not repair its own pull requests by itself. There is no voice action for it. It shows at most 50 issues. It was tested against a stand-in for GitHub only. [ADR 113](adr/113-goals-from-github.md) has the reasons.

```json
{"v": 1, "action": {"action": "issues", "project": 1}}
{"v": 1, "action": {"action": "watch", "project": 1, "source": {"on": "issues", "label": "formation"}, "policy": {"consults": 12}, "advisor": {"client": "claude"}, "reviewer": {"client": "codex"}, "daily": 4}}
{"v": 1, "action": {"action": "watch", "project": 1, "source": {"on": "checks"}, "policy": {"consults": 12}, "advisor": {"client": "claude"}, "reviewer": {"client": "codex"}, "daily": 2}}
{"v": 1, "action": {"action": "watch_now", "watch": 1, "confirmed": true}}
{"v": 1, "action": {"action": "end_watch", "watch": 1}}
```

## Run on another computer

A stronger or always-on computer of yours can run a project's checks, or take over a whole run while this one is closed. You name the computer and compare its key, and Formation there does the work under the same limits. [ADR 094](adr/094-another-computer.md) records the rules. Use the runs page, the [`formation` command](50-getting-started.md#in-a-terminal) or JSON requests.

**On the other computer.** It needs Linux with a systemd user manager, Nix, an SSH server and the same version of Formation. The project's checks must use tools from Nix, because this computer's own software is not the same there. Allow your key to start that one program and nothing else, in `~/.ssh/authorized_keys`:

```text
restrict,command="/path/to/formation-local --remote-host" ssh-ed25519 AAAA... formation
```

Run `loginctl enable-linger` there once if work should go on after you sign out.

**On this computer, in the window.** Press Ctrl T on the runs page.

1. Fill in the form and press "Read its key". Nothing is sent there yet.
2. Compare the key as the page says, then press "I compared them, and they match".
3. Press "Copy the tools of … there…" once, and "Check … there…" to run the open project's checks on it. Each asks first, and Ctrl Shift R confirms.

An open run that is waiting or stopped has "Go on with it on …" on Ctrl T. While it is there, the page says so, Ctrl T follows it and Ctrl . stops it and brings it back. A queued entry has "Do it on …" beside it. A run's details name the computer that ran each check.

![A stopped run, about to move to another computer](previews/native-runs-machines.png)

**On this computer, in a terminal.** In the project's folder:

```sh
formation computer add Tower --at me@tower.lan --key ~/.ssh/formation --program /path/to/formation-local
formation computer prepare Tower
formation computer use Tower
```

1. `add` shows the fingerprint that the computer presents. There, `ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub` prints its own. Say yes only if they match. A script gives what you read there with `--fingerprint`, because `--yes` alone never confirms a key. Without `--key`, your running SSH agent is used. Work that goes on after a restart needs a key file.
2. `prepare` brings the tools your checks use into its Nix store. `formation computer look Tower` says what is still missing.
3. `use` runs that project's checks there from now on. `formation computer use here` runs them on this computer again.

To move a whole run, or a queued entry:

```sh
formation send Tower                 # the latest unfinished run
formation status --follow            # look after it again, and bring it back
formation queue place 3 Tower        # entry 3 of the queue
```

* The client signed in for Formation on the other computer answers. Formation there picks one for each request, or you name it with `--answers` and `--reviews`. [Ollama there](#use-a-model-on-this-computer) answers when you name it, and needs no sign-in. No sign-in or key is sent. API accounts answer only on the computer that holds them, so an automatic choice that may use one is refused.
* You can close this computer. The run comes back when you follow it and it has ended, stopped or needs you. `formation stop` stops it there and brings it back.
* If the connection is lost, the work goes on and Formation connects again. If a stop cannot be confirmed, the result says so and the exit code is not 0.
* `formation take-back` goes on here with the run as it was when it left, for a computer that will not answer again.
* Every result and every spoken status names the computer it came from.
* `formation computer remove Tower` forgets a computer that nothing uses any more, and has it remove what it kept.

The same steps as JSON are `add_machine`, `trust_machine`, `probe_machine`, `prepare_machine`, `use_machine`, `remove_machine`, `send_run`, `follow_run`, `halt`, `reclaim_run` and `place_entry`:

```json
{"v": 1, "action": {"action": "add_machine", "machine": {"name": "Tower", "host": "tower.lan", "user": "me",
  "key_file": "/home/me/.ssh/formation", "program": "/path/to/formation-local"}}}
{"v": 1, "action": {"action": "trust_machine", "machine": 1, "fingerprint": "SHA256:...", "confirmed": true}}
{"v": 1, "action": {"action": "send_run", "run": "...", "machine": 1, "confirmed": true, "advisor": {"client": "auto"}}}
```

## Limits

| Area | Limit in this preview |
|---|---|
| Platform | Linux with a systemd user manager, and unprivileged user namespaces. No runner on macOS or Windows |
| Programs | Whole Nix store paths, `/usr`, or [one version of a language tool](adr/096-checks-with-the-systems-tools.md). No network, credentials, host home or user namespaces inside a check |
| Ceilings | Time, memory, processes, processors and output are enforced as the check runs. Disk is polled about twice a second at apparent size |
| Kept cache | Belongs to one private copy. Discarded after a check that was stopped, timed out, hit a ceiling or lost its worker, so the next check rebuilds |
| Outside packages | Rust, Go, Python and Node.js packages already on this computer, or [downloaded by Formation](#download-missing-packages) when you agree. C and C++ projects with CMake get libraries only from their own Nix development shell, which you have to enter once first. A Rust library that commits no `Cargo.lock` is tested with versions chosen from those, which can be older than the newest ones. One folder each for Python and Node.js. Compiled Python packages such as NumPy [get the system libraries](adr/086-system-libraries-for-python-packages.md) that Python from Nix or the project's Nix development shell has, and Formation names any that are missing. Compiled Node.js packages do not get them. The one tried, rolldown under vitest 5, needed none. Copies are readable by every account here |
| Folders | The folders you allow or close bind both the change and its tests. Open the folder where your tests live |
| Changes | UTF-8 text, as whole files or one exact passage, up to 64 files and 1 MiB of text. No links or `.git` paths. [Submodules](56-several-repositories.md#submodules) are read and tested, not changed |
| Checks outside the criteria | Compared line by line on the last 64 KiB of output, only when the run tried the checks first. A line that changed for another reason also counts as new, and a fault that differs only in a number does not |
| Evidence | Up to 24 files and 512 KiB of text per run |
| Parts | Up to eight for one goal, one at a time and in order. A model proposes them once |
| Runs | 1 to 8 attempts. One worker drives a run. A stop reaches a running check within about two seconds |
| Gaming | A change can still alter build configuration outside the protected paths. Close those folders in policy and keep the independent review |
| Identity | Reply labels are recorded and not authenticated |
| Another computer | Linux with Nix and the same version of Formation, over SSH. Up to 16. Checked against a separate Linux VM, not a second physical computer |
| Integration | One new local branch after confirmation, with one commit, or one for each part. Formation never merges. It pushes only a [pull request](#open-a-pull-request) that the owner read and confirmed |
| Models | [More than twenty-five live runs](#live-trials) and two small API calls so far, mostly small tasks. Formation chooses a model only where you give `auto`, and its first ranking of models is an assumption, not a measurement. It knows the prices of seven models and refuses others |
| Pictures and files | Eight for one goal, four of them pictures. Pictures do not go to Gemini, Grok Build or router accounts. A live conversation takes no files. No real client has been given one yet |
| Model replies | Independence is by client and model name. One request has ten minutes. A request over 384 KiB stays with a person. |
| Weeks alone | Simulated only |
| Desktop | The window links a repository, grants suggested checks, chooses who answers and reviews, sets API accounts and runs the queue. Policy, hand-written runners, Gemini and typed replies are headless. Checked on one private Wayland display, not on Hyprland hardware |
| Voice and glasses | Every workbench answer has a spoken sentence. The private sessions of [chapter 48](48-project-controls.md#development-runs) read a run's status, and after the host confirms stop it, resume it, start its proposed parts or put it on a branch. They also read and stop the queue. They start a new goal, or changes to a finished result, only in a project where you allowed that ahead of time. They ask a question about a result only up to the daily number you set. They cannot answer a run or choose a model or a limit. No device has been qualified |

## Verification

All results below are from one NixOS x86_64 host on 2026-12-24 and 2026-12-25 with synthetic data, offline. They are software checks on one machine. They are not a security assessment. The [live run](#the-first-live-run) is reported separately.

| Check | What it covers |
|---|---|
| [`check_workbench.py`](../scripts/check_workbench.py) | Link, copy, structured change, stale and concurrent writers, rollback, patch export reproduced by independent Git, restart, removal, hooks and configured commands never run |
| [`check_runner.py`](../scripts/check_runner.py) | Pass and fail, isolation facts from inside a check, time, memory, process, output and disk ceilings, hidden folders, fresh and kept caches, stop including a detached child, a killed worker, refusal with no service manager |
| [`check_cycle.py`](../scripts/check_cycle.py) | A scripted run through all thirteen stages with recovery from a wrong change and a change to a frozen test, a run answered step by step with a killed worker and a stopped check, refusals outside policy, review rules, a changed runner, checks outside the criteria, removal |
| [`check_runs_ui.py`](../scripts/check_runs_ui.py) | The packaged window on a private display, by keyboard and through an isolated accessibility bus: a run that waits honestly, removal with two keys, a verified run, details, a run that outlives its window, stop from a second window and resume |
| [`check_consult.py`](../scripts/check_consult.py) | Synthetic Codex and Claude Code clients answer runs through to verified patches. A paused subscription, malformed and unusable replies, a proposer reviewing itself, a rejection, a stop, a lost worker, the cap, a recorded run and a run that allows no models |
| [`check_choose.py`](../scripts/check_choose.py) | An automatic choice with synthetic clients and a synthetic provider: lists of models, one choice and reason for each request, fixed models, a refusing client, no bill unless a paid route is named, a poor reply, a lost worker, a shift and the queue |
| [`check_api.py`](../scripts/check_api.py) | Both API adapters against a synthetic provider on this computer: success, refusal, a reached ceiling, a timeout, a stop, a restart and key files that are not private |
| [`check_tidy.py`](../scripts/check_tidy.py) | A real Rust library and recorded replies: tests and a change that only their formatting would have failed, code that does not parse, and tests in the file that has to change |
| [`check_attach.py`](../scripts/check_attach.py) | Pictures and text files with a goal: what is refused, a place removed from a picture, the same bytes in every request and the review, a model that cannot see, a changed file, changes to a result, the queue and deletion |
| [`check_resume.py`](../scripts/check_resume.py) | Going on after a usage limit: known and unknown resets, signs of paid use, a lost worker, a stop, and a full Codex plan |
| [`check_queue.py`](../scripts/check_queue.py) | A queue across two projects: turns, two at once, pause, waiting for power, memory and processor, stop, and a lost worker with and without a request in flight |
| [`check_everyday.py`](../scripts/check_everyday.py) | Staying awake on mains power only, a set time that is met, missed, changed, taken back or stopped, a search, a clean-up that keeps every change on no branch, use that outlives its run, and the newest version with useless answers |
| [`check_week.py`](../scripts/check_week.py) | A simulated week with a clock it moves: eight nights, a worker ended after its durable writes, a full disk, sleep, a wrong clock, a lost network, an upgrade during a run, damaged files and the health report |
| [`check_parts.py`](../scripts/check_parts.py) | A larger goal in parts with synthetic clients: approval and its refusals, closed tests, a failed part, an early end, a stop, workers killed again and again, one ceiling, a rejected whole, the queue and one commit for each part |
| [`check_shift.py`](../scripts/check_shift.py) | A shift with synthetic clients: approval, a second look, improvements left out, checks that must pass, one taken out of finished work or put back when the rest needs it, useless and uncertain replies, each limit, a stop, workers killed again and again, the queue and one branch |
| [`check_cli.py`](../scripts/check_cli.py) | The `formation` command with synthetic clients: the guide from setup to a merged branch over SSH, Ctrl+C, a lost connection, stop, resume, undo, parts, a shift, the queue, JSON, completions and the manual page |
| [`check_shift_ui.py`](../scripts/check_shift_ui.py) | The same in the packaged window by keyboard, with the reasons it shows |
| [`check_rules.py`](../scripts/check_rules.py) | [A project's rules](#follow-the-projects-own-rules) with synthetic clients: exact approval, a changed, hidden, linked or missing file, text that tries to leave its part, closed folders, proposals that grant nothing, conversations and removal |
| [`check_rules_ui.py`](../scripts/check_rules_ui.py) | The same in the packaged window by keyboard: read, approve, see what changed, take it back |
| [`check_revise.py`](../scripts/check_revise.py) | Changes to a finished result with recorded replies: what a request repeats, one patch and one branch for both, rewritten tests, criteria that do not hold, a chain, a failed change, a lost worker, a result in parts and removal of the earlier run |
| [`check_repositories.py`](../scripts/check_repositories.py) | [Several repositories](56-several-repositories.md) with recorded replies: a submodule, two that change and one that is only read, closed folders, a branch in each or in none, a delivery cut off halfway, taking it back, and one that moved on |
| [`check_refresh.py`](../scripts/check_refresh.py) | A finished result on a newer commit: the same change, one that comes out different and goes to a reviewer, the same place changed on both sides, a check that fails there, a change the project already holds, a chain, a result in parts and a lost worker |
| [`check_parts_ui.py`](../scripts/check_parts_ui.py) | The same in the packaged window by keyboard, with a change to a proposed part |
| [`check_packages.py`](../scripts/check_packages.py) | Real Go, Python and Node.js projects with outside packages, a compiled Python package that needs a system library, a Rust library without a lock file, a Go project with a vendor folder and a C project with CMake, prepared offline and tested in the sandbox. Tests that already fail are left out only in a proposal, and a trial can be stopped |
| [`check_fetch.py`](../scripts/check_fetch.py) | Node.js, Rust, Go and Python projects whose packages are missing. A server on this computer stands in for the registries. Nothing is asked of it before the owner agrees, the checks then pass without a network, and a wrong checksum, another source, a changed lock file, a stop and a second download are refused |
| [`try_projects.py`](../scripts/try_projects.py) | Not a check: it tries real projects you name in a throwaway library and writes down what each suggested check did. No model is asked |
| [`check_choose_ui.py`](../scripts/check_choose_ui.py) | The automatic choice by keyboard and pointer: reasons, routes, the paid warning, one fixed model and the evidence, against the headless worker |
| [`check_remote.py`](../scripts/check_remote.py) | Another computer, played by a throwaway SSH server with its own home: key confirmation, a check there, a lost connection, a lost worker, a confirmed and an unconfirmed stop, a changed host key, a whole run that finishes alone and comes back, a stopped run, one taken back, and removal of everything it kept |
| [`check_looks.py`](../scripts/check_looks.py), [`check_looks_ui.py`](../scripts/check_looks_ui.py) | [Pages before and after a change](57-check-pages.md) in a real Chromium with no network: pictures, descriptions, broken promises, failed tests, stops, a lost worker, the terminal and the window |
| [`check_talk.py`](../scripts/check_talk.py), [`check_talk_ui.py`](../scripts/check_talk_ui.py) | [A live conversation](55-edit-live.md) with synthetic Claude Code and Codex: steering, comments, going back with the files, stops, a lost worker, refusals, a branch, the spoken controls, and the same by keyboard in the window |
| [`check_ask.py`](../scripts/check_ask.py) | Questions about a result with synthetic clients, from the worker, the command and a private session: only recorded evidence is sent, the run stays the same to the last field, and malformed, declined, stopped and lost questions are recorded and never repeated. Daily limits and a changed permission are refused |
| [`check_phone.py`](../scripts/check_phone.py) | [The page for a phone](52-phone.md) in a private Chromium, with synthetic clients and stand-ins for Tailscale and the push service: pairing, a goal, parts, the change, a branch, a stop, a restart of the page, alerts, and what strangers, other origins, old pages and a device that only looks are refused |
| [`check_cli_remote.py`](../scripts/check_cli_remote.py) | The same with the `formation` command and a key that only an SSH agent holds: a key confirmed only after it was compared, a run answered by a synthetic client there, a stop that is not claimed, a run taken back and a queued entry |
| [`second_computer.sh`](../scripts/second_computer.sh) | The same with a VM that has its own kernel, disk and Nix store: missing tools fetched, checks and a run there, a minute without a network, a power cut, and nothing kept after it is forgotten. Needs KVM and is run by hand |
| [`check_machines_ui.py`](../scripts/check_machines_ui.py) | The same from the packaged window: the key compared first, checks there and back, a queued entry, a run stopped there and one that ended there |
| [`check_start_ui.py`](../scripts/check_start_ui.py) | The first page of a new and a used library, by keyboard, against the headless report |
| [`check_controls.py --runs`](../scripts/check_controls.py) | Run status, stop, resume, approval of parts, one improvement left out, branch and queue from a private session: grants, host confirmation, a stale resume and no effect from transcript text alone |
| [`demo_self_development.py`](../scripts/demo_self_development.py) | One run by the packaged worker on a disposable clone of this repository. See the [record](benchmarks/2026-12-24/self-development-verification.json) |

### What the self-development demonstration shows

Formation performed, inside its own process and sandbox: repository inspection, evidence reading, freezing the criteria, measuring the original, applying three proposed changes, every build, test, lint and format run, rollback of the change that failed, refusal of the change that rewrote the frozen test, the before and after comparison, patch preservation and recovery after its worker was killed.

The demonstration script performed, outside Formation: creating the disposable profile and clone, granting the runner as the owner, writing the recorded replies, killing the worker, applying the preserved patch to a fresh clone with Git and testing that clone with the host toolchain.

The replies are simulated. Everything Formation measured is live. The record states both lists.

## Implementation references

* Contract: [`local/workbench.rs`](../local/workbench.rs)
* Command line: [`cli/src`](../cli/src/main.rs)
* Ledger and dispatch: [`local/src/workbench.rs`](../local/src/workbench.rs)
* Private copies: [`space.rs`](../local/src/workbench/space.rs) with sandboxed Git in [`gitbox.rs`](../local/src/workbench/gitbox.rs)
* Checks: [`runner.rs`](../local/src/workbench/runner.rs)
* Runs: [`cycle.rs`](../local/src/workbench/cycle.rs)
* Parts of a larger goal: [`parts.rs`](../local/src/workbench/parts.rs)
* Queue, repeats and timer: [`queue.rs`](../local/src/workbench/queue.rs), [`repeat.rs`](../local/src/workbench/repeat.rs) and [`background.rs`](../local/src/workbench/background.rs)
* Health report, daily copy and repair: [`health.rs`](../local/src/workbench/health.rs)
* Model replies: [`consult.rs`](../local/src/workbench/consult.rs)
* Session controls: [`runs.rs`](../local/src/interaction/runs.rs)
* Run window: [`runs/mod.rs`](../desktop/gpui/src/runs/mod.rs) and [`runs/view.rs`](../desktop/gpui/src/runs/view.rs)
* Formation's own grant: the `self-runner` output in [`flake.nix`](../flake.nix)
