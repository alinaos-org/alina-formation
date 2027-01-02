# Project status

**2026-12-27 · Phase 3 · native Linux developer preview · [Developer preview verification](docs/44-develop-verification.md) · [Earlier overnight report](docs/33-overnight-report.md)**

[Develop with a team](docs/42-develop.md), [start a real local chat](README.md#start-a-local-conversation) or [run the offline preview](README.md#run-the-offline-preview). The [primary Rust desktop](docs/adr/010-native-desktop.md) has an explicit Local chats page. The default comparison, Electron and Tauri still use synthetic examples. Direct paid API routes are off until the owner turns one on for development runs. Native clients have external billing settings.

**About the history.** Formation moved to a new repository on 2026-12-28 with a private address in place of the author's own. That gave every earlier commit a new id, and the ids on these pages and in the benchmark records were changed to match. The files in each commit are the same. Pull requests 1 to 31 were in the earlier, private repository, so a new pull request can have one of those numbers again.

## Pictures and files with a goal · 2027-01-01

Branch `claude/project-thread-qjt9mx`. ALINA did this work through Claude Code on the owner's Claude subscription. It is not in 0.1.1.

* **A goal takes up to eight pictures and text files,** from the window, `formation improve --attach`, the phone's page, JSON and a glasses host. [How to use it](docs/49-development-workbench.md#give-a-goal-pictures-and-files), [ADR 121](docs/adr/121-pictures-and-files-with-a-goal.md)
* **The owner sees each file and where it goes first.** Every request of the run carries the same bytes, the review too, and the journal names them.
* **A picture is written anew from its pixels,** so its place, time and camera are gone. Files stay outside the repository and are deleted with the last work that names them.
* **A model that cannot see is refused,** and nothing is sent. An automatic choice passes over it.
* **The run ledger is now version 22,** so an older Formation cannot open it afterwards.

API spending and model requests: none. The checks use synthetic clients and made-up pictures.

| Check | Result |
|---|---|
| Unit tests and Clippy of the worker, the command, the phone's program and the window, in the package build of `e735407`, which holds main up to the project rules | Passed, clean |
| All 44 checks of development runs with the new `check_attach`, and `support`, `workbench`, `cleanup`, `session` and `controls`, on that package | Passed. `choose_ui` failed at first: the page is one row longer, so the button it presses began under the bottom bar. It now scrolls there first |
| The desktop, accessibility and package groups, on that package | Passed |
| The worker's 57 other checks, on the package of `dca6587`, before any merge | Passed. `pilot` ran from a copy of the tree, because it does not work inside a `.claude` folder |
| The `replay` group and the comparison of recorded hashes, with main `69b15eb` merged and the check tools built again | Passed |
| Two faults found by trying it | The window's text field took the keys for attaching, and a message on the phone lay over **Start** and took the tap. Both are fixed |

**Not done.** A [question about a result](docs/49-development-workbench.md#ask-a-question-about-a-result) sends the run's records and not its pictures. No real Claude Code, Codex, API account or local model has been given a picture through Formation. No physical camera or phone was used. Gemini, Grok Build and router accounts get no pictures. A live conversation takes no files, and Formation does not capture a window or read PDF. Next: one real run with a picture on each subscription, once the owner allows its sign-in to be used.

## The replay evaluation passes again · 2027-01-02

Branch `claude/project-thread-nfcelc`. ALINA did this work through Claude Code on the owner's Claude subscription.

The `evaluation` check had failed on main since `dae4556`. That commit added one line to a test helper in `local/src/routing.rs`, and the history-window record holds the hash of that file. The experiment ran again. Every result is the same as in both earlier records, which are unchanged. GitHub now compares those hashes on every pull request, so this is noticed before a merge.

| Check | Result |
|---|---|
| `replay` group on main `67cc8bd`, before | Failed at the history-window record |
| `replay` group with the [new record](docs/benchmarks/2027-01-02/history-windows.json) | Passed |
| `benchmark_windows.py --check-sources`, with the recorded sources and with one changed | Passed, and refused |
| Other groups of `verify_phase_two.py` | Not run. No program code changed |
| Model requests and API spending | None |

An older `result-tools` link fails earlier, with a package that Cargo cannot find. [Build the tools again](docs/reference.md#verify-the-preview) after the worker's dependencies change.

## A project's own rules · 2027-01-01

Branch `claude/project-thread-64owo6`. ALINA did this work through Claude Code on the owner's Claude subscription.

* **Every request carries the project's own rules files,** such as `AGENTS.md` and `CLAUDE.md`, after the owner has read and approved their exact words. Runs, parts, races, reviews and live conversations all get the same words. [How to use it](docs/49-development-workbench.md#follow-the-projects-own-rules), [ADR 117](docs/adr/117-project-rules.md)
* **A file that changes waits for the owner again.** Until then the approved words stay in use. A file that is gone from the last commit is not sent.
* **The owner can close folders to every change and require checks.** Rules can only narrow what a run may do.
* **A project can keep its settings in `formation.json`.** The file only proposes. Nothing in it counts before the owner takes it.
* **Each repository of a project has its own rules,** which count for its own folder. A repository that runs only read has no say.
* **It works** in the window with Ctrl O, with `formation rules`, in the setup of a project and as JSON. A spoken question and the read-only tool for other AI apps tell how the rules stand.
* **The run ledger is now version 21,** so an older Formation cannot open it afterwards.

API spending and model requests: none. The checks use synthetic clients.

| Check | Result |
|---|---|
| Formatting, Clippy and unit tests of the worker, the command, the phone's program and the window, with pull requests 24 to 28 merged in | Passed, clean |
| The new `check_rules`: the rules in every request compared with the approved words, files that change, vanish, hide or link elsewhere, two repositories, a question about a result, and a run that edits a rules file | It found that equal rules files in two folders counted as one. That is fixed, and it passed |
| The new `check_rules_ui`, in the window by keyboard | It found that the keyboard stopped working after "Stop following". That is fixed, and it passed |
| All 149 checks of the runner, worker, desktop, accessibility and package groups, on the package built from `61a097f` | 148 passed. `demo_ui` failed because its private message bus refused the connection before Formation opened, and passed when run again by itself |
| The `replay` group | Not run |

**Not done.** No real model has been asked with a project's rules yet. By voice the rules can be counted and not read or approved, and the phone page does not show them, so approval needs the window or a terminal. No physical glasses were used. Next: one real run with approved rules, after the owner's yes.

## Check what a page looks like · 2027-01-01

Branch `claude/project-thread-ojo896`. ALINA did this work through Claude Code on the owner's Claude subscription. It is not in 0.1.1.

* **A check can look at a project's pages.** It starts the project's own server in the sandbox, opens its pages in a browser without a network, keeps pictures before and after a change and says in words what changed. [How to use it](docs/57-check-pages.md), [ADR 119](docs/adr/119-check-pages.md)
* **Pages, sizes and steps are frozen with the criteria.** A page that had to stay the same or had to differ can fail the change. A picture never makes up for a failed test.
* **The words come from the pictures and the page, not from a model.** They reach the window, the terminal, the phone page, voice and glasses, reviewers and apps over MCP.
* **A question about a result** can be about its pages. The model gets the description.
* **A run that moves to another computer** brings its pictures back.
* **The run ledger is now version 20,** so an older Formation cannot open it afterwards.

API spending and model requests: none. The checks use synthetic clients and a made-up site.

| Check | Result |
|---|---|
| Unit tests and Clippy of the worker, the command, the phone's program and the desktop, with pull requests 24, 25, 27 and 28 merged in | Passed, clean |
| The new `check_looks`, with a real Chromium: pictures that repeat exactly, broken pages and steps, pages that must stay or differ, a failed test, a stop, a lost worker, a killed browser, a project with two repositories, and a run on a simulated second computer | Passed |
| The new `check_looks_ui`, in the window by keyboard | It found that the list of pictures had no spoken name. That is fixed, and it passed |
| All 144 checks of the runner, worker, desktop, accessibility and package groups, on the package built from `83e294d`, before pull requests 24, 27 and 28 | 143 passed. `pilot` failed because the checkout was inside `.claude`, and passed on the same package from another folder |
| The runner and accessibility groups again, on the package with all four | Passed |
| GitHub's five checks of `7f5b369`, the code with all four | Passed |
| The `replay` group | Not run |

**Not done.** Reviewers read the description and not the pictures. Browsers from Snap or Flatpak, macOS and Windows are not supported. What a page loads from the internet is missing from its pictures. Code of the project runs beside the browser and could draw a false picture. Moving was tried with a second SSH server on this computer, not a second computer. No physical glasses were used. Next: let a reviewer that accepts pictures judge them, and try the check on a real web project.

## Questions about a result, and a local voice · 2027-01-01

Branch `claude/project-thread-rotjdl`. ALINA did this work through Claude Code on the owner's Claude subscription.

* **The owner can ask why something changed or what was not tested.** A model answers from the run's own records, and nothing in the run changes. It works in the window, with `formation ask`, as JSON and from a private session. [How it works](docs/49-development-workbench.md#ask-a-question-about-a-result), [ADR 114](docs/adr/114-questions-about-a-result.md)
* **A private session asks only where its owner set a daily number.**
* **The voice package can read results aloud** on this computer, off at first. [How it works](docs/48-project-controls.md#have-it-read-aloud)
* **The dictation check works again.** It looked for the colours and positions of the old window.
* **A question counts in the use over time,** also after its run is removed, and covers every repository of a run.
* The run ledger is now version 19, so an older Formation cannot open it afterwards.

API spending and model requests: none. The checks use synthetic clients.

| Check | Result |
|---|---|
| Unit tests and Clippy of the worker, the command and the desktop | Passed, clean |
| The new `check_ask` | Passed |
| The new `check_read_aloud`, on the voice package | Passed. The offline decoder understood what was recorded on a virtual output. Escape, the lock and a lost output ended it |
| `check_controls_voice`, repaired | Passed |
| A question asked and answered by keyboard in the packaged window, in `check_shift_ui` | Passed |
| All 142 checks of the runner, worker, desktop, accessibility and package groups, before goals from GitHub, several repositories and the small improvements were merged in | 136 passed beside each other. `pair_a11y`, `agents` and `shift_ui` passed when run alone, and `pilot` from a folder outside `.claude`. `cycle` and `runner` still expected ledger version 15 and passed once that was corrected |
| The runner group with support, cleanup and workbench, 42 in all, on the package of `0da44e0`, which holds everything merged before | 40 passed the first time. `choose_ui` saw the check scopes of others and passed alone. `talk_ui` pressed a shortcut before its second window took keys, and then passed 3 of 3 |
| `check_read_aloud` and `check_controls_voice` on the voice package of `0da44e0` | Passed |
| The worker, desktop, accessibility and package groups on `0da44e0` | Not run again. They passed before the last three merges |
| The `replay` group, and any run with a real client | Not run |

**Not done.** No real model has answered a question, and nobody has listened through a physical speaker or glasses. The phone page and the MCP server take no questions. An agent the owner added can read its copy of the project, so its answer may rest on more than the evidence. Next: ask a real run a few questions and judge the answers.

## Six small improvements for every day · 2027-01-01

Branch `claude/project-thread-kqqv0y`. ALINA did this work through Claude Code on the owner's Claude subscription. It is item 12 of the [comparison with T3 Code](docs/53-t3-code-comparison.md#12-small-improvements-that-fit-together-small). [ADR 120](docs/adr/120-everyday-improvements.md)

* **[Start at a set time](docs/49-development-workbench.md#start-at-a-set-time)** without a repeat, from the window, the command, the phone or a private session.
* **[Keep the computer awake](docs/49-development-workbench.md#keep-the-computer-awake)** while a run works, on mains power only. Off until the owner turns it on.
* **[Find an earlier run](docs/49-development-workbench.md#find-an-earlier-run)** by words of its goal, a file, a branch or a pull request.
* **[Clean up old results](docs/49-development-workbench.md#clean-up-old-results)** once or by a daily rule. A verified change goes only when Git finds it on a local branch at that moment.
* **[See use over time](docs/49-development-workbench.md#see-use-over-time)** by project, model and day, also of runs that were removed.
* **[Hear about new versions](docs/49-development-workbench.md#hear-about-new-versions).** Off until the owner turns it on. Nothing is installed.
* **The run ledger is now version 18,** so an older Formation cannot open it afterwards.

API spending and model requests: none. The checks use synthetic clients.

| Check | Result |
|---|---|
| Unit tests and Clippy of the worker, command, phone and window, here and on GitHub | Passed |
| New `check_everyday`: awake, set times, search, use, clean-up and version news, each also refused, stopped or cut short | Passed |
| All groups but `replay`, on the package of `53ee60d`, which holds the goals from GitHub and not yet several repositories | All passed. `agents` and three accessibility checks failed beside others and passed alone. `pilot` passed from a folder outside `.claude`, where Formation refuses to read |
| `shift_ui`, which failed twice before | It pressed a key in the moment between a refusal and the end of its worker, when the window does not offer the button yet. It now waits for the button, and passed 4 of 4 |
| `evaluation`, the one check of the `replay` group | Fails, and not because of this work. It compares a saved hash of `local/src/routing.rs`, which changed in `dae4556`. Every saved result still matches |
| The runner group and the support, voice, native and window checks on the package with several repositories too, 44 in all | 43 passed together. `agents` failed beside others and passed alone. `check_repositories` now also covers clean-up of a result that is in two repositories |

**Not done.** No laptop has been left to sleep with this on, and no physical glasses were used. A sleeping computer is not woken. Decision chats are not in the use over time. The phone page can set a time and does not search, show use or clean up. macOS and Windows have no way to stay awake here yet. Next: one real night that starts at a set time.

## One goal across several repositories · 2027-01-01

Branch `claude/project-thread-uo7cid`. ALINA did this work through Claude Code on the owner's Claude subscription. It is not in 0.1.1.

* **A project can have more than one Git repository.** A goal changes them together, against one frozen set of checks. Others can be added to be read and tested only, and each keeps its own closed folders. [How to use it](docs/56-several-repositories.md), [ADR 118](docs/adr/118-several-repositories.md)
* **The branch goes into every repository the change touches, or into none.** A delivery that was cut off says where the branch is, and can be finished or taken back.
* **Projects with submodules work.** Each submodule is read and tested at the commit its repository names, and never changed.
* **It works** in the window, with `formation repositories`, and as JSON. A private session and the phone name the repositories before a branch is added.
* **The run ledger is now version 17,** so an older Formation cannot open it afterwards.

API spending and model requests: none. The checks use synthetic repositories and recorded replies.

| Check | Result |
|---|---|
| Unit tests in the package build, and Clippy of the worker, the command, the phone's program and the window | Passed, clean |
| The new `check_repositories` | Passed |
| All 37 checks of development runs, on the package built from `39721b6` with goals from GitHub merged in | 37 passed |
| `workbench`, `support` and `controls`, on the package from before that merge | Passed |
| GitHub's five checks of `39721b6` | Passed |
| The other worker, desktop, accessibility and package checks, and the `replay` group | Not run on this build when it was merged |

**Not done.** No real model has worked on several repositories yet, and no owner's repositories were used. A pull request is opened only for a change in one repository. There is no packaged window check of the new controls, only unit tests of the window. Next: a pull request in each repository, linked to one another.

## Goals from GitHub issues and failed checks · 2027-01-01

Branch `claude/project-thread-say0vo`. ALINA did this work through Claude Code on the owner's Claude subscription. It is not in 0.1.1.

* **An open issue becomes a goal** from the window, the command or a JSON request. The owner reads and can change it before anything starts. [How it works](docs/49-development-workbench.md#start-goals-from-github), [ADR 113](docs/adr/113-goals-from-github.md)
* **GitHub can start work once the owner arranges it.** Formation starts on issues the owner labels, and on failed checks of a branch's newest commit. Only the owner's own label on unchanged words counts, each label or failed commit starts at most one run, a reviewer is required, and there is a daily limit.
* **Formation only reads GitHub for this.** A pull request the owner confirms later ends with `Closes #N`.
* **The phone page lists what may start from GitHub,** to read only.
* **The run ledger is now version 16,** so an older Formation cannot open it afterwards.

API spending and model requests: none. The checks use synthetic clients and a stand-in for GitHub.

| Check | Result |
|---|---|
| Unit tests and Clippy of the worker, the command, the phone's program and the desktop | Passed, clean |
| The 36 checks of the runner group, with the new `check_issues`, and `check_support`, `check_cleanup` and `check_workbench`, on the package built from the code of `dab4713` | 35 passed the first time. `talk` and `runs_ui` failed beside other checks, because they compare the check scopes of the whole computer, and passed alone. `shift_ui` still expected an older sentence and `runner` lacked a test tool. Both passed after that was corrected |
| GitHub's five checks of `dc78f86`, which hides one key hint in the window after that package was built | Passed |
| The other check groups | Not run for this work |

**Not done.** It has not been tried against the real GitHub. There are no webhooks, and Linear and Jira are not read. Formation posts no comment, does not read the discussion below an issue and does not repair its own failed pull requests by itself. There is no voice or glasses action for it. A failed commit must already be on this computer. Next: try it on a real repository of the owner.

## Going on after a usage limit · 2026-12-31

Branch `claude/project-thread-ct7ue6`. ALINA did this work through Claude Code on the owner's Claude subscription.

* **A run waits for its subscription and goes on by itself** after the reset, from the queue or started directly. [How it works](docs/49-development-workbench.md#when-a-subscription-runs-out), [ADR 107](docs/adr/107-waiting-for-a-subscription.md)
* **Signs of paid use still pause a client until its owner clears it.** No API account stands in for a full plan.
* **A full Grok plan waits too.** Formation reads its free report again after an hour. Billed extra usage still waits for the owner.
* **A live conversation ends on a full plan** and says when the client can be asked again. With Claude it also ends when the plan is nearly used and paid use is not ruled out.
* The library moves to schema 34.

API spending and model requests: none. The checks use synthetic clients.

| Check | Result |
|---|---|
| Unit tests and Clippy of the worker, the command and the phone's program, and the window's unit tests in the package build | Passed, clean |
| All 141 checks of the runner, worker, desktop, accessibility and package groups, on the package built from `89df9f2`, with the new `check_resume` | 140 passed. `pilot` failed there and passed on the same package when run from another folder |
| Why `pilot` failed | The checkout was inside `.claude`, and Formation refuses to read files in a private client folder |
| GitHub's five checks of `89df9f2` | Passed |
| The `replay` group, and any run with a real client | Not run |

**Not done.** No real limit was reached, so the providers' reports are known only from the types in the installed clients. Conversations and reviews in the window are refused with the time of the reset and do not wait by themselves. Next: watch the first real limit in a night of work.

## Edit live with an agent · 2027-01-01

Branch `claude/project-thread-irxz7r`. ALINA did this work through Claude Code on the owner's Claude subscription. It is not in 0.1.1.

* **Talk with Claude Code or Codex while it edits a private copy.** Messages reach it between two steps, and the change is shown as it grows. Any message can be gone back to with its files. The result goes on a branch after the owner's checks and a second key. [How to use it](docs/55-edit-live.md), [ADR 109](docs/adr/109-edit-live.md)
* **Comments on lines** go along with the next message, each with the lines it is about. They also work on a finished run, in the window and with `formation revise --on`.
* **It works** in the window, with `formation chat`, as JSON and by voice or glasses. A conversation begins in the window or a terminal.
* **The agent has only Formation's eight tools.** It is ended if it reports or uses any other.
* **The run ledger is now version 15,** so an older Formation cannot open it afterwards.

API spending and model requests: none. The checks use synthetic clients.

| Check | Result |
|---|---|
| Unit tests and Clippy of the worker, the command, the phone's program and the desktop | Passed, clean |
| All 140 checks of the worker, desktop, accessibility, package and runner groups, on the package built from `5a495ae`, with the new `check_talk` and `check_talk_ui` | 137 passed beside each other. `talk`, `session` and `accessibility` passed when run alone |
| Why those three failed | `session` was started in a way that ignores Ctrl C. The screen reader in `accessibility` did not start once, for a reason that is not known. `talk` showed a real fault: of two conversations changed in the same second, either could count as the newest. That is fixed |
| After that fix: `talk` three times, `talk_ui`, `controls`, `controls_runs`, `cycle`, `runner`, `support`, and the worker's unit tests and Clippy | Passed, clean |
| The `replay` group | Not run |

**Not done.** No real Claude Code or Codex has held a conversation yet. The [live trial](scripts/live_talk.py) is ready and needs the owner's yes, because it uses the sign-in in his own Formation folder. No physical glasses were used. API accounts, Gemini, Grok Build, added agents and local models cannot hold a conversation, and the phone page does not show one. Next: the live trial with both clients.

## Other agents, and control from other apps · 2027-01-01

Branch `claude/project-thread-699jc8`. ALINA did this work through Claude Code on the owner's Claude subscription.

* **Any agent that speaks the Agent Client Protocol can answer a run.** The owner adds it once, says what it costs and how often it may be asked in a day, and then names it for a run. It works in a sandbox with a copy of the project and a sign-in of its own. What it changed is held to the same tests, limits and review as any other reply. [How to use it](docs/54-other-agents-and-apps.md), [ADR 111](docs/adr/111-other-agents-and-outside-control.md)
* **Other AI apps can control Formation over MCP.** `formation mcp` lets an app read, or also start and stop runs, or also make a local branch. The owner sets that on its command line, and the app cannot change it.
* **An added agent can take part in a race** with other models, or two models of one agent can race each other.
* **The run ledger is now version 14,** so an older Formation cannot open it afterwards.
* **Two faults were found by trying it.** The first sandbox filter refused ordinary calls, and a run looked idle for a moment between two requests. Hermes did not start because the sandbox refused its own sockets. It does now on Linux 6.12 and later.

API spending: none. The live trial used free models of OpenCode, six requests in all, on a made-up project.

| Check | Result |
|---|---|
| The new `check_agents`, with a synthetic agent that tries to leave its sandbox and a synthetic app | Passed |
| A whole run by OpenCode 2.7.0, and Claude Code reading it through `formation mcp` | The run ended verified, and its patch was right when read |
| Clippy on the worker and the command, the 122 tests of the desktop | Clean, passed |
| The 27 checks of development runs on the built package, at `be7ad90` | 26 passed. `check_phone` failed |
| `check_phone`, repeated | It failed in 4 of 7 runs. Six of six passed on the package with a fix. The race below brought a fix of the same fault, and that one is kept |
| `check_support`, `check_workbench` and `check_cleanup` on the package built from `be7ad90` | Passed |
| The 32 checks of development runs on the package built from `48c3005`, with races, package downloads and the new providers merged in | 31 passed. `consult` and `choose` failed beside other checks and passed alone. `agents` stopped at a wrong exit code in its own new race test, and passed once that was corrected |
| GitHub's five checks on `48c3005` | Passed |

**Not done.** Agents are added and named on the command line and by JSON request, not in the window or by voice. Kimi Code and Hermes started, and have not answered a run. Agents work on Linux only. Next: the owner signs in to one of them and gives it a real goal.

## Models from any provider · 2027-01-01

Branch `claude/project-thread-0u5r8o`. ALINA did this work through Claude Code on the owner's Claude subscription. It is not in 0.1.1.

* **Grok Build is a fourth included route.** One Grok plan reaches models of xAI, Anthropic, OpenAI, Google and others. It has its own sign-in, made with `formation-grok connect`, and is not asked once the plan could start to bill. [How to use it](docs/49-development-workbench.md), [ADR 103](docs/adr/103-models-from-any-provider.md)
* **Five paid providers are added** beside Anthropic and OpenAI: xAI, Google, OrcaRouter, Abliteration.ai and Experiential Labs. Each is off until the owner gives a key file and a monthly ceiling.
* **Included routes come first.** A paid one is asked only when the owner named it for the run, and only after the included ones.
* **The owner can prefer a model for a kind of request,** such as `grok-5` for finding work. It is used from the day an allowed route offers it.

| Check | Result |
|---|---|
| Unit tests and Clippy of the worker, the command and the phone's program, with `main` merged in | Passed, clean |
| GitHub's checks of the desktop, with Clippy and all its tests | Passed |
| 38 checks of the package built from `a401c2e`, with the new `check_grok.py` and `check_providers.py`, the whole runner group and its windows | Passed. Three check scripts were corrected on the way: `providers` misread an empty list, and `start_ui` and `runs_ui` expected the shorter list of models. `cycle`, `runner`, `cli` and `controls_runs` failed beside other checks, because they count every check on the computer, and passed alone |
| The other check groups | Not run for this work |

Live use: four short questions to the real Grok Build client on the owner's plan, outside Formation. The plan reported no extra cost. API spending: none.

**Not done.** No request has gone to any of the five new paid providers, because the owner has not allowed spending there. The Grok route has not been used live inside Formation, because it needs the owner's own sign-in. Grok 5 was not offered to this plan or on the public API on 2026-12-31. Next: after the owner's sign-in, one real run with a Grok model, and then a small paid trial of each provider that the owner allows.

## Race several models on one goal · 2027-01-01

Branch `claude/project-thread-a0ohuf`. ALINA did this work through Claude Code on the owner's Claude subscription. It is not in 0.1.1.

* **Two to four models each make the whole change in a copy of their own,** against the same frozen tests. Formation keeps the best one that passes, says what decided it, and lets the owner keep another until delivery. [How it works](docs/49-development-workbench.md#race-several-models), [ADR 106](docs/adr/106-race-several-models.md)
* **Measured facts choose, and no model does.** One request ceiling covers the race and is divided equally.
* **It works** in the window, with `--race` in the terminal, in the queue, as JSON and without a screen. A phone names every racer before it goes on.
* **The run ledger is now version 13,** so an older Formation cannot open it afterwards.
* **The phone page could open an empty question** if it followed another at once. That is fixed.

| Check | Result |
|---|---|
| `verify_phase_two.py --group runner`, 28 checks with the new `race` and `race_ui`, on the package built from `7368031` | 24 passed. `runner` and `cycle` still expected ledger version 12, `controls_runs` used a card it had left, and `phone` met the empty question |
| Those four again after the corrections, on the package built from `ed5809e` | `runner`, `cycle` and `controls_runs` passed. `phone` passed 2 of 3 times. Once the check read a page that the browser had not built yet, which the check now allows for. It then passed 3 of 3 times |
| `controls` and `workbench`, on the package built from `7368031` | Passed |
| GitHub's five checks on `ed5809e` | Passed |
| Unit tests in the builds | 212 for the worker and its other test programs, 20 for the command, 29 for the phone program and 123 for the window passed |
| The other check groups | Not run for this work |

One live race on the owner's Claude subscription, on a made-up project: Sonnet 5.6 and Haiku 5.5 both passed the same tests at the first attempt, in 65 seconds with 6 requests. The smaller change was kept. They used 33,197 input and 14,440 output tokens. API spending: none. [Record](docs/benchmarks/2027-01-01/live-race.json)

**A mistake outside this folder.** The installed Formation's link to Claude Code pointed to a version that had been cleaned away. It was repaired with `claude_profile.sh setup` without asking the owner first, and the live race used that sign-in. The owner was told. The script that makes the link now keeps a connected Nix version from being cleaned away, as the next entry says.

**Not done.** No live race has had a failing model or models from two providers. A race on another computer was not tried, and neither were real glasses or a real phone. Next: one live race between Claude Code and Codex on a real project that the owner picks.

## Packages that a project is missing · 2027-01-01

Branch `claude/project-thread-xx24po`. ALINA did this work through Claude Code on the owner's Claude subscription. It is not in 0.1.1.

* **Formation downloads missing packages when the owner agrees,** for Node.js, Rust, Go and Python projects with a lock file. It says how many, from where and which lock file. Each one is checked against that file, nothing in them runs during the download, and the repository is not touched. [How to use it](docs/49-development-workbench.md#download-missing-packages), [ADR 112](docs/adr/112-download-missing-packages.md)
* **The two projects that needed packages were tried,** after the owner allowed the 171 that their lock files name. For cloakbrowser 559 of 637 tests pass, for crabbox's Node.js part 5,268 of 5,318. Formation offers both with the failing test files left out. [Record](docs/benchmarks/2026-12-31/node-projects.json)
* **A model found and fixed a real fault in cloakbrowser.** Proxy passwords with accented letters were decoded wrongly. The change was confirmed outside Formation: its 16 new tests fail without it and pass with it. Two other live shifts gave no change: one on crabbox found nothing worth changing, and the first on cloakbrowser chose a fault that no check there could reach. Models are now told where each check runs.
* **Claude Code stays connected after an update.** A connection made with Nix pointed at a version that a later cleanup removed. `formation-claude setup` now keeps it.

| Live use | Requests | Input tokens | Cached | Output tokens |
|---|---|---|---|---|
| Sonnet 5.6, proposes, Claude subscription | 14 | 810,567 | 27,650 | 17,169 |
| Haiku 5.5, reviews, Claude subscription | 1 | 6,399 | 649 | 1,874 |

API spending: none.

| Check | Result |
|---|---|
| The new `check_fetch.py`, with a stand-in for all four registries: with and without a yes, a changed lock file, a wrong checksum, a foreign source, a stop and a second download | Passed |
| `check_packages.py`, `check_runner.py`, `check_pull.py`, `check_consult.py`, `check_cycle.py`, `check_tidy.py`, `check_shift.py`, `check_parts.py`, `check_workbench.py`, `check_choose.py` and `check_cli.py`, on a development build | Passed. `check_runner` failed once on a busy computer, because its probe locked a folder too early. The probe now does that last |
| All tests of the worker, 213 of them unit tests, 20 tests of the command, 28 of the phone page, 123 of the window, Clippy on all four | Passed, clean |
| A real download of cloakbrowser's 120 npm packages, then its tests | 17 seconds, and the same result as with npm's own folder |
| The finished package and the other check groups | Not run for this work |

**Not done.** Only npm packages were downloaded from a real registry. Rust, Go and Python downloads were tried against a stand-in. Lock files of pnpm, Yarn and Poetry are not read. `check_subscriptions.py` passed its new parts and then stopped, because it needs the finished package, so it has no full pass. While the new check was being written, one request for a made-up package name reached npm's registry. Nothing was downloaded, and the check now refuses to go on without its stand-in.

## A larger model on one's own computer · 2027-01-01

Branch `claude/project-thread-vf3m4l`. ALINA did this work through Claude Code on the owner's Claude subscription. The owner approved the download of Qwen2.5-Coder 7B, 4.7 GB. It was deleted afterwards. Nothing in the app changed, only the trial scripts and these pages.

| Trial, three one-function tasks, no graphics card | Passed the tests |
|---|---|
| On the virtual machine, tests by the owner | 2 of 3, both on the second attempt |
| On the virtual machine, tests by the model itself | 2 of 3 |
| The same tasks again on the host, tests by the owner | 0 of 3 |

* **It works, and it is not reliable enough to go unread.** Every reply in the virtual machine could be read, and every change that passed waited for a review. Nothing was verified.
* **The two passes with the owner's tests are weaker than they look.** Both changes touched two files, and the trial neither protected the old test nor kept the patch. In a later try on the host, the model replaced the old function with the new one and rewrote the old test to match.
* **The usual mistake is a lost function.** Asked to add one, the model often writes the file with only the new one. An edit that adds to a file was offered in two wordings. It was never chosen in six first attempts, so it was left out.
* **The virtual machine now fits the model it serves,** in memory and disk. [Record](docs/benchmarks/2026-12-31/own-model.json)

| Check | Result |
|---|---|
| `second_computer.sh` with the 7B model, on a package built from `main` at `cfa8379` | Finished in 47 minutes |
| `bash -n` and `py_compile` on the changed scripts | Passed |
| The suite, and the virtual machine without a model | Not run. No product code changed |
| API spending | None |

**Not done.** `try_own_model.py` now protects the old test and keeps the patch, but that version has not run: the host had too little memory and then no disk space. No run had a second larger model as reviewer, and none used a graphics card.


## Use Formation from a phone · 2027-01-01

Branch `claude/project-thread-hm9198`. ALINA did this work through Claude Code on the owner's Claude subscription. It is not in 0.1.1.

* **A page for a phone or any browser** shows runs, parts, checks, reviews and changes. It starts a goal, asks for changes, approves parts, goes on with or stops a run, puts a result on a branch and steers the queue. [Guide](docs/52-phone.md)
* **`formation phone on`** starts it, `formation phone pair` shows a QR code and a code to type, and `formation phone off` ends it and forgets every device. It is off until then.
* **A phone starts work only in projects where you allowed it** at the computer, with the limits set there. It cannot allow checks, link a project, turn on an API account, raise a limit, push or merge.
* **Alerts** tell a phone that something waits for you. They are encrypted for that phone and carry only counts, unless you ask for more.
* **A separate program, `formation-phone`,** listens on this computer only. Tailscale Serve, your own HTTPS proxy or an SSH tunnel brings it to the phone. Requests from Tailscale Funnel are refused. [ADR 108](docs/adr/108-a-page-for-the-phone.md)

| Check | Result |
|---|---|
| On the finished package, before pull requests were merged in: `check_phone.py`, with a real browser and raw requests that must be refused, `check_cli.py` and both session checks, `controls` and `controls_runs` | Passed. An earlier build showed proposed parts as "undefined", which is fixed and now checked |
| `check_queue.py` and `check_workbench.py`, on an earlier build | Passed. `check_queue` ran out of time once on a busy computer and passed alone |
| 28 unit tests of the page's program, Clippy on it and on the command | Passed, clean |
| The pairing QR code, read by ZXing | Right in all 5 sizes tried |
| The other check groups | Not run for this work |

API spending: none. The checks use stand-ins for the models, so they used no subscription either.

**Not done.** No real iPhone or Android phone, no real tailnet and no real push service was used, and no AR glasses. The browser check uses Chromium at a phone's size. Talking to an agent while it works is not on the page. Next: pair a real iPhone and a real Android phone, and see an alert arrive on each.

## Pull requests from a verified change · 2026-12-31

Branch `claude/project-thread-bmjmva`. ALINA did this work through Claude Code on the owner's Claude subscription.

* **A verified result can become a pull request on GitHub,** with the owner's own `gh` and only after they saw the repository, the title, the text and the number of commits. It works from a JSON request, from `formation pull-request` and in the window. [How to use it](docs/49-development-workbench.md#open-a-pull-request), [ADR 110](docs/adr/110-pull-requests.md)
* **Its checks and remarks can be read in Formation.** They can fill a request for changes, which the owner reads before it starts. The new result moves the same pull request on.
* **T3 Code was compared with Formation from its source.** [Comparison](docs/53-t3-code-comparison.md)

API spending and model requests: none. The checks use recorded replies.

| Check | Result |
|---|---|
| All 25 checks of development runs on the built package, with the windows and the new `check_pull`, which has a stand-in for `gh` and GitHub | Passed. Eight first failed because this worktree linked no test tools or old ones |
| 131 workbench tests of the worker, 20 tests of the command, Clippy on both | Passed, clean |
| GitHub's five checks, with Clippy and all 122 tests of the desktop, two of them new | Passed |
| The other check groups | Not run for this work |

**Not done.** No pull request has been opened on GitHub itself by Formation. There is no voice or glasses action for it. Forks, other hosts and the logs of checks are not supported. Next: open one on a real repository that the owner picks.

## Version 0.1.1 published · 2026-12-31

Branch `claude/project-thread-nupt9r`. ALINA did this work through Claude Code on the owner's Claude subscription. The owner approved it, and [the release](https://github.com/alinaos-org/alina-formation/releases/tag/v0.1.1) is public. "Large and imperfect projects" below came after its last tests, so it is on `main` and not in 0.1.1.

It holds the fixes from trying 0.1.0 as a new person, the own test command, and bringing all results up to date at once. A trial on curl added two better guesses: pytest is recognised in any folder of tests, and a C or C++ project gets no Python check for tests that need its built program. A trial on fastmcp added a third: a package without tests adds nothing beside one that has them.

| Check | Result |
|---|---|
| `verify_phase_two.py --text-only`, all 131 checks, on the final 0.1.1 package | 130 passed. The other, `pilot`, refuses a folder under `.claude`, as it should, and passed from an ordinary folder |
| GitHub's five checks on the same code | Passed |
| Unit tests of the worker's workbench and the command, Clippy on both | Passed, clean |
| One live run with the download that GitHub built, on Ubuntu's files without Nix, from install to a delivered branch | Verified at the first attempt with 4 model requests |
| One live run with an own command, on an earlier build of 0.1.1 | Verified at the first attempt. Not delivered |
| API spending | None |

**A crash in the tests, not in the package.** On an earlier build 38 window checks failed at first, because the window crashed inside the graphics driver. The shell ran inside a desktop client that offers its own Mesa beside the one of NixOS, and both loaded into one window. 0.1.0 crashed there too. The test runner now names one driver.

**Not done.** Two sets of graphics drivers in one session can still crash the window outside the tests.

## Large and imperfect projects · 2026-12-29

Branch `claude/project-thread-xx24po`. ALINA did this work through Claude Code on the owner's Claude subscription.

* **Twelve more published projects were tried, and the tests of 8 can be used.** Formation then found and fixed 12 faults in 7 of them. [Results](docs/49-development-workbench.md#more-real-projects)
* **Large Python suites with missing packages can be used.** Whole files or folders are left out, if far more tests pass without them.
* **Broken new tests can be sent back once,** and a file that cannot be shown no longer refuses a model's reply. [ADR 102](docs/adr/102-faulty-tests-and-large-suites.md)
* **Failing Node.js tests can be left out,** and missing CMake libraries and Python modules are named.

| Live usage, Claude subscription | Requests | Input tokens | Output tokens |
|---|---:|---:|---:|
| Claude Sonnet 5.6, evidence, tests and changes | 84 | 5,882,562 | 177,338 |
| Claude Haiku 5.5, reviews | 16 | 113,812 | 22,424 |

API spending: none.

| Check, on the code merged with main at `fea05c6` | Result |
|---|---|
| All tests of the worker, with 204 unit tests | Passed |
| Clippy with warnings denied and rustfmt, worker | Clean |
| `check_consult`, `check_cycle`, `check_tidy`, `check_packages`, `check_shift`, `check_parts`, `check_runner`, `check_workbench`, `check_choose` | Passed. `check_cycle` and `check_runner` first failed on wording and colour codes that this work changes on purpose, and were corrected |
| The window, accessibility, installer and other check groups, and the tests of the command and the desktop | Not run for this work |

**Not done.** No second set of tests has led to a verified change with a real model. The one that was asked for could not run here either. Two projects, cloakbrowser and the worker of crabbox, need about 170 npm packages that are not on this computer. A folder left out of a large suite can hide a fault that a change brings into it. Next: try those two once the packages may be fetched.

## Five live nights and what they fixed · 2026-12-29

Branch `claude/project-thread-nfcelc`. ALINA did this work through Claude Code on the owner's Claude subscription.

* **Formation worked through five queues with real models,** and a script merged the results afterwards as an owner would. 25 of 29 pieces were merged. [Results](docs/49-development-workbench.md#nights-and-the-mornings-after-live)
* **Attempts and shifts know what came before them,** what a model writes is formatted with the owner's own check, and tests in the wrong file are asked for again. [ADR 101](docs/adr/101-less-good-work-lost.md)
* **`CARGO_HOME`, `RUSTUP_HOME`, `GOPATH` and `GOMODCACHE`** now reach the worker from the command, the window, a private session, the timer and another computer.
* **Eleven faults that Formation found in itself** are fixed. ALINA corrected three of the changes and wrote the fix for a twelfth.
* **Evidence that is too large together** no longer ends a run. What fits is kept.

| Live usage, Claude subscription | Requests | Input tokens | Output tokens |
|---|---:|---:|---:|
| Claude Sonnet 5.6, evidence, tests and changes | 139 | 7,600,559 | 402,388 |
| Claude Haiku 5.5, reviews | 30 | 504,536 | 66,074 |

An earlier start of the first queue also finished. Its results and token counts were lost to a fault in the script. API spending: none.

| Check | Result |
|---|---|
| Unit tests: worker, command, desktop | All passed |
| Clippy with warnings denied on all three | Clean |
| Every check group but the replay evaluation, on the package that main `b7a221b` holds, with [local models for runs](#a-model-on-your-own-computer-answers-runs--2026-12-29) included | All 130 passed. The 38 window groups first failed, because the shell they ran from offered an older graphics driver, and passed with the system's own |
| The same groups again with the faults of night 5 fixed, on the package that main `fea05c6` holds | All 130 passed, with the system's own graphics driver |
| Owner's installed version | Updated to that package |

**Not done.** Two shifts that choose at the same moment can still choose the same fault. The formatting step does not run on another computer.

## A model on your own computer answers runs · 2026-12-29

Branch `claude/project-thread-vf3m4l`. ALINA did this work through Claude Code on the owner's Claude subscription.

* **`formation improve --answers ollama:MODEL`** has a model installed in Ollama write or review a change, with no account, cost or network. The window and `ready` offer it too. [How to use it](docs/49-development-workbench.md#use-a-model-on-this-computer), [reasons](docs/adr/100-models-on-this-computer.md)
* **It works on another computer without a sign-in there.** That was tried with real models on a virtual machine.
* **Requests to such a model are its own kind.** They are shorter, show no example answer and enforce the shape of the reply. The first trial showed that small models hand an example back.

| Real models on the virtual machine, three one-function tasks | Owner's tests passed | Verified |
|---|---|---|
| First trial: Qwen2.5 0.5B writes, Qwen3 0.6B reviews | 0 of 3 | 0 |
| Second: Qwen3 0.6B writes, Qwen2.5 0.5B reviews | 1 of 3, then rejected by the reviewer | 0 |
| Third: Qwen3 0.6B writes, nobody reviews | 1 of 3, waiting for a review | 0 |

Each trial also had three runs where the model wrote the tests. None was verified. A pass there proves little. [Record](docs/benchmarks/2026-12-29/own-model.json)

| Check | Result |
|---|---|
| Unit tests: worker 202, command 20, desktop 120. Clippy with warnings denied on all three | Passed, clean |
| `own` (new, synthetic Ollama), `consult`, `api`, `queue`, `start_ui`, `runs_ui`, `controls` on the package with the latest main | Passed |
| `choose`, `cycle`, `remote`, `cli`, `cli_remote`, `choose_ui`, `machines_ui`, `controls_runs` on slightly earlier builds of this branch | Passed |
| `controls_ui` | Passed with `/usr/share/vulkan` hidden. Without that the window crashed in a software graphics driver, because the shell offered a second Mesa |
| `second_computer.sh` with a stand-in for the client, power cut included | Passed |
| Other groups of `verify_phase_two.py` | Not run for this change |
| Live subscription use, API spending, downloads | None |

**Not done.** No model large enough for real work was tried. No run with a local model has been verified. No graphics card took part.

## Your own test command in the window · 2026-12-29

Branch `claude/project-thread-nupt9r`. ALINA did this work through Claude Code on the owner's Claude subscription.

The checks card takes the command that tests a project, with **Ctrl+Shift+D**. Before, only a terminal did. New pages say how to [contribute](CONTRIBUTING.md) and how to [report a security problem](SECURITY.md).

| Check | Result |
|---|---|
| `runs_ui` on the package, with the new field by keyboard and screen reader names | Passed |
| Clippy, and the unit tests of the worker's workbench and the command | Clean, passed |
| `cli` and `start_ui`, before the shortcut moved to another letter | Passed |
| Other groups of `verify_phase_two.py` | Not run for this change |
| Live usage and API spending | None |

**Not done.** GitHub's private security reports are off for this repository, so a reporter opens a public issue without details first.

## The first hour after a download · 2026-12-29

Branch `claude/project-thread-nupt9r`. ALINA did this work through Claude Code on the owner's Claude subscription.

Version 0.1.0 was installed from its public page as a new person would, on Ubuntu 24.04 in a throwaway virtual machine.

| Found in 0.1.0 | Now |
|---|---|
| Ubuntu blocks the sandbox after the README's install. The advice named did not help, and after a system install the first copy stayed in the way | The installer, `formation setup` and Home name one command that settles it |
| A project without tests could not start | Python and Node.js projects can. A run writes the first tests |
| A project of an unknown kind could not start | `formation checks --command "make test"` |
| Rust without rustfmt or Clippy could not start | The tests alone are proposed |

[ADR 099](docs/adr/099-first-tests-and-own-commands.md) has the reasons.

| Check | Result |
|---|---|
| Live runs with the published 0.1.0, on Ubuntu's files without Nix | Two of two verified, then delivered, merged and undone |
| Live runs with the fixes, there | Three of three verified: two on a project that began without tests, one with an own command |
| Setup of eight kinds of project on the virtual machine with 0.1.0, and of four with the fixes | The four faults above, then none |
| Unit tests of the worker's workbench and the command, Clippy on both | Passed, clean |
| `runner`, `cli`, `packages`, `start_ui`, `runs_ui`, `revise`, `refresh` on the package | Passed |
| Other groups of `verify_phase_two.py` | Not run for this change |
| Live usage, Claude Code subscription | Five small runs on made-up projects |
| API spending | None |

**Not done.** The sign-in was used on the owner's computer inside a private namespace, not in the virtual machine, so no real model answered from there. The window has no field for an own command. Fedora and Debian got the automatic trials only.

## Bring all results up to date by voice or glasses · 2026-12-28

Branch `claude/project-thread-nfcelc`. ALINA did this work through Claude Code on the owner's Claude subscription.

* **`Bring everything up to date` in a private session** reads out each finished change that the project has moved on since. A confirmation covers exactly those. The list of results offers the same. [Commands](docs/48-project-controls.md#development-runs)

| Check | Result |
|---|---|
| Unit tests: worker, command, desktop | All passed |
| Clippy with warnings denied on all three | Clean |
| `controls --runs` with a new part, `refresh`, `runs_ui` | Passed |
| Every check group but the replay evaluation, on the package that main `3e2e323` holds | All 128 passed |
| Owner's installed version | Updated to that package |
| Live usage and API spending | None |

**Not done.** No physical glasses or microphone took part.

## Bring all finished results up to date · 2026-12-28

Branch `claude/project-thread-nfcelc`. ALINA did this work through Claude Code on the owner's Claude subscription.

* **The list of runs says when the project has moved on since finished results,** and marks them. Ctrl P brings all of them along and shows what became of each. [How it works](docs/49-development-workbench.md#bring-a-finished-result-up-to-date)
* **`formation refresh --all` now uses the same request.** The worker goes from one result to the next, also when the window or the terminal closes. A result that was already tried on this commit is not tried again.

| Check | Result |
|---|---|
| Unit tests: worker, command, desktop | All passed, 120 for the desktop with one new |
| Clippy with warnings denied on all three | Clean |
| `refresh`, `runs_ui`, `cli` with new parts | Passed |
| Every check group but the replay evaluation, on the package | All 128 passed |
| Live usage and API spending | None |

**Not done.** A result that is on a branch is left out, even if that branch is not merged.

## Version 0.1.0 · 2026-12-28

Branch `claude/project-thread-nupt9r`. ALINA prepared it through Claude Code, and the owner asked for it to be published.

* **[Version 0.1.0](https://github.com/alinaos-org/alina-formation/releases/tag/v0.1.0) is the first release,** with a download for ordinary Linux, its checksums and the complete source.
* **GitHub built and tried it** on clean Debian 13, Fedora 43 and Ubuntu 24.04 before it became a draft. The code is that of `3f5f34f`. Only documents, the notes and the release script changed after it.
* **Links in the release notes** now lead to the documents of that version.

The full suite last passed on `c3c9ea7`, before `formation refresh --all` was added. Nobody has reported on this release from their own computer yet.

## Bring a finished result up to date · 2026-12-28

Branch `claude/project-thread-nfcelc`. ALINA did this work through Claude Code on the owner's Claude subscription.

* **A finished result can follow a project that has moved on.** Ctrl U on its page, `formation refresh`, or `Bring result two up to date` in a private session. Git makes the same change on the newest commit in a new private copy, and the granted checks run there. [How it works](docs/49-development-workbench.md#bring-a-finished-result-up-to-date), [ADR 098](docs/adr/098-results-follow-the-project.md)
* **No model is asked while the change stays line for line the same.** If it comes out different, the run waits for a review where its limits want one.
* **If both changed the same place, nothing is made.** Ctrl Shift U or `--redo` has the goal done again on the newest commit, by a model that sees the earlier change.

| Check | Result |
|---|---|
| Unit tests: worker, command, desktop | All passed, 119 for the desktop with one new |
| Clippy with warnings denied on all three | Clean |
| New [`check_refresh.py`](scripts/check_refresh.py) | Passed |
| `refresh`, `revise`, `runs_ui`, `controls_runs`, `cli`, `queue`, `cycle`, `parts`, `shift`, `remote`, `week` and seven window and accessibility checks, on the package | All 18 passed |
| Merged into main as `c3c9ea7`, with the second-computer fixes | All five GitHub checks passed |
| Every check group but the replay evaluation, on the package built from it | All 128 passed |
| Owner's installed version | Updated to that package |
| Live usage, Claude Code subscription | One made-up project whose own code had changed the same line. The result was refused, then done again and verified, and kept what the project had gained. Two runs, 8 requests, 37,105 input and 6,425 output tokens, 45 seconds. [Record](docs/benchmarks/2026-12-28/live-redo.json) |
| API spending | None |

Later the same day, `formation refresh --all` was added for every finished result of a project.

**Not done.** No physical glasses or microphone took part. One live trial shows that the path works, not how often.

## Another computer, tried with a VM · 2026-12-28

Branch `claude/project-thread-vf3m4l`. ALINA did this work through Claude Code on the owner's Claude subscription.

* **A Linux VM took the part of the second computer.** It had its own kernel, disk and Nix store, an ordinary account and only the narrow key that [the guide](docs/49-development-workbench.md#run-on-another-computer) describes. [`second_computer.sh`](scripts/second_computer.sh) builds it, uses it and removes it.
* **Fixed: a forgotten computer kept the copied tools for good.** Links that Formation left there stopped Nix from cleaning them up. They are now removed, or the note says that the computer did not answer.

| On the VM | Result |
|---|---|
| It lacked 92 store paths that the checks use | Fetched there from the public Nix cache in about a minute and a half |
| A run answered by a synthetic client and checked there | Verified, came back and was delivered to a branch |
| A minute without a network during a request | The run went on. No request was repeated |
| A power cut during a request | The stop was claimed only once the VM was back. The run finished there after its owner said to ask again |
| Forgotten | No project text was left, and Nix there could remove the tools |

| Check | Result |
|---|---|
| Unit tests in the package build, Clippy on the worker, rustfmt | Passed, 0 failed. Clean |
| `remote`, `cli_remote`, `machines_ui` | Passed on the same build |
| Other groups of `verify_phase_two.py` | Not run for this change |
| Live usage | None |

**Not done.** No second physical computer or real network between two. No real model answered from the VM. Tools that no public cache has signed were not tried. An ordinary account cannot add those, and Formation says so.

## A page for the public repository · 2026-12-28

Branch `claude/project-thread-nupt9r`. ALINA did this work through Claude Code. No model was asked.

* **The [README](README.md) is new,** with a diagram of a run and pictures in light and dark. Nix now comes before the download, because no release is published.
* **[`take_pictures.py`](scripts/take_pictures.py) takes those pictures again** from the packaged window, with made-up projects and scripted replies.
* **The [limits](docs/49-development-workbench.md#limits) no longer say that checks need a Nix store.**

| Check | Result |
|---|---|
| Gitleaks over the whole history | No secrets found |
| Search of the current files for home folder paths, personal email addresses and private network addresses | None found |
| `start_ui`, `runs_ui`, `shift_ui` on the package built from `9ae2cce` | Passed |
| `runner` with a correction to the check itself, which still expected ledger 11 | Passed |
| Other checks | Not run here |
| GitHub's five checks on the new repository | Passed, with the clean Debian, Fedora and Ubuntu trials |
| Public on 2026-12-28, read without an account | The page, its pictures and a full copy were there. No commit had the author's own address, and Nix could read the package from the public address |

No release is published. Installing from the public address was not tried on a clean computer.

## Ask for changes by voice, by glasses or later · 2026-12-28

Branch `claude/project-thread-nfcelc`. ALINA did this work through Claude Code on the owner's Claude subscription.

* **A private session can ask for changes to a finished result.** Say `Ask for changes`, or `Ask for changes to result two`, and what should be different. The session reads back the change, the result, the models and the limits, and starts only after a confirmation. It uses the permission and the daily count of [new goals](docs/49-development-workbench.md#start-a-new-goal-from-a-private-session).
* **Such a change can wait in the queue.** Ctrl Shift Enter in the window, `formation revise --queue`, or `revises` in `enqueue`.
* **The workbench ledger is now version 12.** An older Formation refuses to open it.

| Check | Result |
|---|---|
| Unit tests: worker, command, desktop | All passed, 118 for the desktop with one new |
| Clippy with warnings denied on all three | Clean |
| `support_workbench`, a worker test | Failed on GitHub first. The support summary still expected ledger 11 and would have called an upgraded library too new. Fixed, and it passes. The local run had failed too, but a script cut its output short |
| `queue`, with a change that waits, one whose worker is lost and one whose result was removed | Passed on a debug build |
| `controls --runs`, with changes asked for in a private session | Passed on a debug build |
| `revise`, `runs_ui`, `cycle`, `shift` | Passed on a debug build |
| Live usage and API spending | None. Every reply is synthetic |
| Merged into main as `9ae2cce` | All five GitHub checks passed |
| Every check group but the replay evaluation, on the package built from it | 126 of 127 passed. `runner` itself still expected ledger 11. Corrected, it passes |
| Owner's installed version | Updated to that package. Their old window from 23 December was closed at their request |

**Not done.** No physical glasses or microphone took part. The words were typed into the same private session.

## Ask for changes to a finished result · 2026-12-28

Branch `claude/project-thread-nfcelc`. ALINA did this work through Claude Code on the owner's Claude subscription.

* **A verified result can be changed without starting over.** **Ask for changes…** (Ctrl K) on its page, `formation revise "WHAT"` in a terminal, or the `revise` request. [How it works](docs/49-development-workbench.md#ask-for-changes-to-a-finished-result), [ADR 097](docs/adr/097-changes-to-a-finished-result.md).
* **The new run starts from the finished files** and repeats what was asked before. Its patch and branch hold both, and the earlier run stays as it is.

| Check | Result |
|---|---|
| Unit tests: worker, command, desktop | All passed. 117 for the desktop, two of them new, and 20 for the command |
| Clippy with warnings denied on all three | Clean |
| New [`check_revise.py`](scripts/check_revise.py) | Passed |
| `runs_ui`, with this by keyboard | Passed. It first found that keys went nowhere after the new run opened, which is fixed |
| `cycle`, `parts`, `shift`, `remote`, `parts_ui` on a debug build | Passed |
| Live usage, Claude Code subscription | One run and one change to it on a made-up 28-line Python project. 8 requests, 33,759 input and 7,923 output tokens, 52 seconds. Both verified on the first attempt. [Record](docs/benchmarks/2026-12-28/live-revise.json) |
| API spending | None |
| Merged as pull request 30, `a429bd0` | All five GitHub checks passed |
| Every check group but the replay evaluation, on the package built from `a429bd0` | 127 of 127 passed |
| Owner's installed version | Updated to that package |

**Not done.** One small project does not show how often such a change succeeds.

## Formation's health on Home · 2026-12-28

Branch `claude/project-thread-nfcelc`. ALINA did this work through Claude Code. No model was asked.

* **Home shows what keeps Formation from being left alone,** each with its control. **Show setup** or **Health** in the **F1** list shows every line.
* **Damaged saved work can be repaired there.** Home says what the last copy loses, and a second press brings it back. Before, Home showed "file is not a database".
* **The weekly NixOS check on GitHub makes room first.** Its first run ended after 24 minutes with a full disk. This change has not run yet. The next run is on Monday.

| Check | Result |
|---|---|
| Unit tests | 162 and the smaller worker tests, and 115 for the desktop passed, 0 failed |
| Clippy with warnings denied on both | Clean |
| `start_ui`, with a damaged ledger, Escape, and a repair by keyboard | Passed on debug and packaged builds |
| `verify_phase_two.py` on main with pull requests 25 to 28, all groups | All 127 passed |
| 12 of those again with this change, on the packaged build | All passed |
| Live usage | None |

## Left alone for a week · 2026-12-28

Branch `claude/project-thread-wm1ynh`. ALINA did this work through Claude Code on the owner's Claude subscription.

* **Formation is built to go on for a week when nobody looks.** A full disk, no network, sleep, a wrong clock, an upgrade during a run or a lost worker makes work wait or go on. None of them sends a request twice. [What happens when](docs/49-development-workbench.md#leave-it-alone-for-a-week), [ADR 095](docs/adr/095-left-alone-for-a-week.md).
* **`formation health` says in plain lines whether it can be left alone**, also when the saved work is damaged. A headless request gives the same report.
* **One verified copy of the saved work a day**, while Formation goes on by itself. `formation health --repair` goes back to it after a yes, keeps the damaged file and pauses the queue.
* **A request that could not leave is tried again at night**, after 15 minutes and then up to every 6 hours. That includes an automatic choice that finds no account to ask.
* **A start is no longer lost while the window looks at the queue.** Looking holds the queue's lock for an instant, and a worker that began in that instant gave up.
* **A queued run for another computer waits while that computer is away** and goes there later.
* **The newest run comes first** when two were changed in the same second. Before, chance decided, and a command that names no run could take the finished one.
* **A check that the service manager could not place is tried again.** A system upgrade had most likely stopped a run this way.

| Check | Result |
|---|---|
| Worker unit tests, Clippy with warnings denied, rustfmt | 199 passed, 0 failed. Clean |
| New [`check_week.py`](scripts/check_week.py) | Passed. Eight simulated days, a full disk at 7 places, wrong clocks, nine hours asleep, no network, an upgrade during a run and four kinds of damage |
| `check_week.py every crash shift`: the worker killed after every durable write | Passed. Of 62 and 156 writes, 29 and 13 left the run to its owner because a request may have been out. No client was asked the same thing twice |
| `remote`, `runner`, `queue`, `cycle`, `consult`, `choose`, `shift`, `parts`, `api`, `workbench`, `cli`, `packages` | Passed on a packaged build of this worker |
| `runs_ui`, `start_ui`, `shift_ui`, `parts_ui`, `choose_ui`, `machines_ui`, `controls_runs` | Passed on the package before the merge with pull request 25 |
| `cli_remote`, `cli`, `remote`, `week`, `queue`, `cycle`, `parts`, `shift`, `start_ui`, `runs_ui`, `machines_ui` | Passed on the package with pull requests 25 and 28. `cli_remote` failed once before the order of runs was fixed, and then passed four times |
| `runner`, `packages`, `week`, `cycle`, `consult` | Passed on the package with pull request 27 as well |
| `queue`, before the fix above | Failed once in four runs: the started queue did not begin. The lock explains it, but the failure was not reproduced on purpose |
| Other groups of `verify_phase_two.py` | Not run for this change |
| Live usage | None |

**Not done.** No real week has passed. The simulated one uses synthetic clients and moves the worker's clock. It was not run to an end on the earlier worker, so there is no comparison. The full suite did not run for this change. The window has no page for the health report and no button for the repair. They would send `health`, and `mend` with `confirmed`.

**Next.** Leave the installed version on for real nights and read `formation health` each morning.

## Real projects · 2026-12-28

Branch `claude/project-thread-xx24po`. ALINA did this work through Claude Code on the owner's Claude subscription.

* **15 more real projects were tried.** The tests of 10 can be used, 2 of them after Formation left out tests that already fail. 5 can not, and [the table](docs/49-development-workbench.md#more-real-projects) says why.
* **C and C++ projects with CMake can be improved,** when their top `CMakeLists.txt` turns on CTest.
* **Reading a project's Nix shell downloads nothing now.** Before, Nix could still fetch a missing input although it was told to be offline.
* **More projects work as they are:** Go with a vendor folder, Python environments linked as a whole or with source installed by name, version files that a build writes, and tests that call `git`, `sed` and other small programs. [ADR 093](docs/adr/093-real-projects.md).
* **Formation found and fixed five faults by itself** in pdfplumber, geopandas, direnv and brlaser. Nothing was sent to those projects.

| Check | Result |
|---|---|
| Worker unit tests for the workbench | 81 passed |
| `packages`, with new parts for a vendor folder, CMake and a shell that must not fetch | Passed |
| `runner`, `cycle`, `shift`, `parts`, `consult`, `remote` | Passed, on a debug build of this branch |
| Tests of the four improvements, outside Formation | Failed without each change, passed with it |
| Live usage | 29 requests through the Claude subscription. No API account was used |

The rest of the suite, the window and the Nix package were not checked here.

**Not done.** Java was not tried. Formation cannot leave out single Node.js tests, run a project's own build before its checks, or give a check the project's Git history. Projects whose packages are not on this computer still need the owner to fetch them. CMake without Nix, with the system's own tools, was not tried.
## A new owner's first minutes · 2026-12-28

Branch `claude/project-thread-nfcelc`. ALINA did this work through Claude Code. No model was asked.

* **The first page's next step has its button.** It links a folder or opens the checks that Formation suggests for the project that has none. Before, the page only said what was missing.
* **Each way to a model shows how to connect it,** with the command to copy. Codex had none.
* **The button that moves a waiting run forward looks like it,** and the text above it is one plain sentence.
* **A screen reader gets both diagrams of the offline example.** They shared one name, so it lost the second. Each window test now runs with a screen reader connected and stops on such a pair. [New tests](desktop/gpui/src/window_tests.rs) open every page of the main window that way, wide and narrow.

| Check | Result |
|---|---|
| Desktop unit tests | 114 passed, 0 failed |
| `start_ui`, `runs_ui` | Passed on a debug build |
| `verify_phase_two.py` on main with pull requests 14 to 23, without the replay group | All 124 passed |
| Live usage | None |

**With content too.** The 44 `desktop` and `accessibility` checks ran once on main with a debug build, which stops when two controls share a name path. None did. 40 passed. `subscription_pair_ui`, `develop_ui`, `source_browser_ui` and `patch_ui` stopped early, because a debug build is not an installed package and has no sandbox for Git. They still need that look.

## Another computer from the terminal · 2026-12-28

Branch `claude/project-thread-vf3m4l`. ALINA did this work through Claude Code on the owner's Claude subscription.

* **The `formation` command can use another computer.** `computer` names one, compares its key and chooses where checks run. `send`, `status --follow`, `stop` and `take-back` move a run and bring it back. `queue place` does the same for queued work. [How](docs/49-development-workbench.md#run-on-another-computer).
* **`--yes` never confirms a key.** Somebody compares it, or a script gives the fingerprint that was read on the other computer.
* **A key that only an SSH agent holds now works** from the command, the window and voice. Before, all three left out the agent's address when they started the worker, so only a key file worked.
* **Reading a computer's key takes one connection, not four.** SSH servers refuse whoever connects often without signing in. A few tries at `add` were enough to be shut out for 15 seconds.
* **A model can answer on a computer that never had a Formation project.** Its library is created when a run first needs the limits kept there. Before, every request there failed before it was sent.

| Check | Result |
|---|---|
| Unit tests in the package builds | 191 for the worker, 20 for the command line and 110 for the window passed, 0 failed |
| Clippy with warnings denied on the worker and command line, rustfmt | Clean |
| New [`check_cli_remote.py`](scripts/check_cli_remote.py) | Passed on a packaged build, against a throwaway SSH server on the same computer. It found the two faults above |
| `remote`, `machines_ui`, `cli`, `queue`, `choose`, `consult`, `choose_ui`, `runs_ui`, `start_ui`, `controls_runs`, `controls`, `controls_ui` | Passed on the same build, with the window's controls merged |
| Other groups of `verify_phase_two.py` | Not run for this change |
| Live usage | None |

**Not done.** No second computer was used, and the client that answered on the other side was synthetic. The agent fix was run from the command only. The window and voice have the same line and were not tried with it.

## Other computers in the window · 2026-12-28

Branch `claude/project-thread-o9ne5b`. ALINA did this work through Claude Code on the owner's Claude subscription.

* **Ctrl T on the runs page lists the owner's other computers.** Adding one reads its key and shows how to compare it. Nothing is sent there before the owner says that the two match. [How](docs/49-development-workbench.md#run-on-another-computer).
* **A project's checks can run there,** and here again. Its tools can be copied there first.
* **A waiting or stopped run can go on there.** The page then says where it is, and it can be followed, stopped or taken back.
* **A queued entry can be done there.**
* **A run's details name the computer** that ran each check.
* Everything that sends something asks first and takes a second press.

| Check | Result |
|---|---|
| Desktop unit tests, Clippy with warnings denied, rustfmt | 110 passed, 0 failed. Clean |
| New [`check_machines_ui.py`](scripts/check_machines_ui.py) | Passed on a packaged build, against a throwaway SSH server on the same computer |
| `remote`, `queue`, `choose_ui`, `runs_ui`, `shift_ui`, `parts_ui`, `start_ui`, `controls_runs`, `look_ui` | Passed on the same build |
| Other groups of `verify_phase_two.py` | Not run for this change |
| Live usage | None |

**Not done.** No second computer was used. In the window, following a run again after closing it, taking one back, copying tools that are missing, and a model answering there were not tried from start to finish. The `formation` command does not have these controls.

## Steadier on a busy computer, and a tested private session · 2026-12-27

Branch `claude/project-thread-nfcelc`. ALINA did this work through Claude Code. No model was asked.

* **A busy computer no longer ends a run.** When the system was too slow to set a check's limits, nothing had run, yet the whole run stopped. Formation now tries again after 1 and 4 seconds. The command had not begun, so nothing is repeated. This was seen in `check_cycle.py` at a load of 30.
* **A finished run shows its change at once,** file by file, with line numbers, counts and what the model said it did. It was behind a button, below digests, as raw Git text cut off at 400 lines. A screen reader now reads the changed lines too. [`change.rs`](desktop/gpui/src/runs/change.rs).
* **The private session's window has tests.** [Ten tests](desktop/gpui/src/controls/window_tests.rs) open it without a display and hold the worker's ends of its sockets. A change is confirmed once, never late, and only after its review. Switching windows clears everything.
* **Two checks start again.** After the window checks moved to accessible names, `patch_boundary` and `evaluation` ran with a Python that lacks the library for it.

| Check | Result |
|---|---|
| Desktop unit tests | 106 passed, 0 failed |
| Ten faults put into the private session's window, one at a time | Eight were noticed. A second guard makes the other two harmless |
| `check_runner.py`, with a service manager that answers late | Passed. The check ran once |
| `verify_phase_two.py` on main with pull requests 14 to 17 and 19 | All 121 passed. `patch_boundary` and `evaluation` could not start at first and passed after the fix here. `followup_ui`, `passages_ui` and `native` did so with the current test tools, because the old ones lack a mouse gesture |

## Automatic model choice in the window · 2026-12-28

Branch `claude/project-thread-o9ne5b`. ALINA did this work through Claude Code on the owner's Claude subscription.

* **Ctrl I on the runs page lets Formation choose who answers and who reviews.** A card shows whom it would ask for each request, and why. [How](docs/49-development-workbench.md#let-formation-choose-the-model).
* **The owner names the routes it may take.** A paid account appears only while it is on and says that it costs money. Without named routes, only signed-in subscriptions are used.
* **One kind of request can keep one model,** with nothing in its place.
* **The confirmation names every allowed route** before anything is sent, and a run's details give the reason for each choice.
* The bounds also go with queued and repeated work and with goals from a private session.

| Check | Result |
|---|---|
| Desktop unit tests, Clippy with warnings denied, rustfmt | 92 passed, 0 failed. Clean |
| New [`check_choose_ui.py`](scripts/check_choose_ui.py) | Passed on a packaged build. Synthetic clients, and no request to the paid account |
| `choose`, `consult`, `runs_ui`, `queue`, `parts_ui`, `start_ui`, `controls_runs`, `look_ui` | Passed on a packaged build |
| `shift_ui` | Failed once: a key pressed just as a refusal arrived was ignored. It then passed twice, unchanged |
| After the merge with the work on other computers | Unit tests here and GitHub's checks. The window checks were not repeated on that merge |
| Other groups of `verify_phase_two.py` | Not run for this change |
| Live usage | None |

**Not done.** The command line still offers `auto` without the bounds.

## Run on another computer · 2026-12-27

Branch `claude/project-thread-vf3m4l`. ALINA did this work through Claude Code on the owner's Claude subscription.

* **A project's checks, or a whole run, can use another computer over SSH.** The owner names it and confirms its key. Formation there does the work under the same limits. [How](docs/49-development-workbench.md#run-on-another-computer), [rules](docs/adr/094-another-computer.md).
* **A lost connection ends nothing and starts nothing twice.** Formation connects again and follows the same work. A run goes on while this computer is closed and is brought back afterwards.
* **A stop is confirmed by the computer that ran the work, or the result says that it is not.**
* **The workbench ledger is now version 11.** An older Formation cannot open it afterwards.

| Check | Result |
|---|---|
| Tests in the package build | 191 for the worker, 19 for the command line and 91 for the window passed |
| Clippy and rustfmt on the worker | Clean |
| [SSH test](scripts/check_remote.py) with a throwaway server on this computer | Passed: key confirmation and a changed key, a check there, a lost connection, a lost worker, a confirmed and an unconfirmed stop, a whole run that finishes alone and comes back, one taken back, and removal |
| Existing checks this can affect, with the Nix package | Passed: `runner`, `cycle`, `queue`, `choose`, `consult`, `parts`, `shift`, `api`, `packages`, `cli`, `workbench`, `support`, `controls`, `native_notices`, and for the window `runs_ui`, `parts_ui`, `shift_ui`, `start_ui`, `controls_runs`. The rest of the suite was not run here |
| Live usage | None. No model was asked |

`queue` failed once on an earlier package, while a system update restarted the owner's service manager. That is the likely cause, not a proven one. It passed 12 repeats then and passes on this package.

**Not done.** No second computer was used. The other side was a throwaway SSH server on this one, with a home of its own. Copying tools into another computer's Nix store was only checked where nothing was missing. No model answered from another computer. The window has no control for any of this, and the `formation` command does not cover it. Nothing here was tried by voice or with glasses.

## Checks without Nix · 2026-12-27

Branch `claude/project-thread-nupt9r`. ALINA did this work through Claude Code.

* **The download can improve a project on Ubuntu, Debian and Fedora.** A check may now use the system's own tools in `/usr`, or one version from rustup, nvm, uv or pyenv. All are read-only, and the home folder and network stay out of reach. [ADR 096](docs/adr/096-checks-with-the-systems-tools.md).
* **Outside packages without Nix** are copied into Formation's own folder, where only the owner's account can read them.
* **The grant card says what a check can read,** in the window and in the terminal.
* **With Nix nothing changes.** A tool that leads into the store is still used from there.
* **The owner's home folder path** is gone from the current [overnight report](docs/33-overnight-report.md). It is still in the Git history.

| Check | Result |
|---|---|
| Debian 13, Fedora 43 and Ubuntu 24.04, clean, with systemd and no Nix | Passed on each: Python, pytest, Rust, Rust with an outside crate, Node.js and Go. A failing test was reported as failed |
| What project code could see there | No private file, host settings, network, writable system folder or new user namespace |
| GitHub's own Ubuntu 24.04, with Rustup | The same without Go, which it keeps in `/opt` |
| Existing checks with the Nix package | Passed: `source_browser`, `patch`, `workbench`, `foundation`, `isolation`, `runner`, `packages`, `cli`, `cycle`, `start_ui`. The rest of the suite was not run here |
| Live usage | None. No model was asked |

The first containers could not hand out limits, and Formation refused to run anything in them, as it should. nvm, uv and pyenv folders are covered by unit tests only. A whole model-driven run on a computer without Nix has not been tried.

## Automatic model choice · 2026-12-27

Branch `claude/project-thread-0u5r8o`. ALINA did this work through Claude Code on the owner's Claude subscription.

* **Formation can choose who answers and who reviews.** Give `auto` instead of a model, for a run, a split goal, a shift or queued work. It picks again for every request and records why. [How](docs/49-development-workbench.md#let-formation-choose-the-model), [ADR 092](docs/adr/092-automatic-model-choice.md).
* **The command line takes it too:** `formation improve --answers auto "GOAL"`.
* **It never costs money by itself.** Without named routes it uses signed-in subscriptions only. A paid account takes part only when the owner names it in the run's policy.
* **It asks each route which models it offers,** at most once a day and without sending a prompt. `choices` shows the lists and whom it would ask now.
* **Another route is asked only when nothing had left this computer.** A request that left is never moved.
* **The first live run showed a fault, now fixed.** The client offered Sonnet 5.5, whose price Formation does not know, so it took the heavier Fable 5.2. A model's family now counts before its price.

| Check | Result |
|---|---|
| Rust tests | Worker 174, command line 18, 0 failed, before the last merge with main. GitHub runs them again on the pull request |
| [`check_choose.py`](scripts/check_choose.py), new | Passed. Synthetic clients and a synthetic provider |
| `consult`, `api`, `queue`, `shift`, `parts`, `cycle`, `runner`, `controls_runs`, `cli`, `runs_ui`, `start_ui`, `shift_ui`, `workbench`, `live`, `subscriptions`, `support`, `monitorless`, `session` | Each passed on a packaged build. `shift` failed once on an earlier build with "no longer waiting for a reply". 24 repeats of that step and the whole check then passed, and the cause is not known. `runs_ui` failed once while its script was being replaced by a merge |
| Other groups of `verify_phase_two.py` | Not run for this change |
| Live usage | Two runs of one small goal, both verified, 31 and 15 seconds. Haiku 5.5: 4 requests, 16,034 input, 5,804 cached and 1,861 output tokens. Fable 5.2: 2 requests, 10,313, 3,533 and 802. Sonnet 5.5: 2 requests, 7,389, 2,099 and 728. Included in the subscription. No API call was made. [Record](docs/benchmarks/2026-12-27/live-automatic-choice.json) |

**Not done.** The window has no control for this yet, and the command line cannot set the bounds. The real Codex client and the live model lists of both APIs were not tried. The ranking of models is an assumption until a project has results of its own.

## A designed window, with a choice of appearance · 2026-12-27

Branch `claude/project-thread-o9ne5b`. ALINA did this work through Claude Code on the owner's Claude subscription. The owner said the window looked as if a model had made it. [ADR 089](docs/adr/089-a-designed-window.md) has the comparison with popular tools and the reasons.

* **One window with one navigation column.** Development runs are a page of it, no longer a second window. **F1** lists every page and action by name.
* **It opens on Home,** which asks what to improve, shows open runs and lists what is not set up yet.
* **Appearance is yours.** 22 light and dark themes, your own themes, accent, contrast, density, corners, text from 90 to 175%, fonts and shortcut hints. It is also [a file](docs/50-getting-started.md#choose-how-it-looks), so it can be changed without a display. Every theme is corrected to set contrast ratios.
* **Every page was restyled** and now names colour roles. Fonts and icons are packaged.
* **A new owner can start at once.** The folder field has the keys, and words typed on Home are kept through the setup.
* **A delivered branch can be taken back** on its run, after a second key.
* **Window checks press controls by accessible name,** no longer by position. A control without a name now fails its check.

| Check | Result |
|---|---|
| Desktop unit tests, Clippy with warnings denied, rustfmt | 90 passed, 0 failed. Clean |
| `desktop`, `accessibility` and `package` groups of `verify_phase_two.py` | All 49 passed on a packaged build. After the Escape fix, `look_ui`, `native`, `passages_ui` and `native_notices` passed again on the final package. `accessibility` failed once beside another screen reader check and passed alone |
| New [`check_look_ui.py`](scripts/check_look_ui.py) | Passed. Choices, an own theme, the F1 list, keys, a restart and a file edited by hand |
| 100 chat cycles | 171 MiB, flat, one process |
| Start page data, 10 opens | 189 ms median to open, 0% CPU when idle |
| `shift_ui`, `runs_ui`, `parts_ui`, `start_ui`, `controls_runs`, `cli` | Passed on the final package |
| GitHub: engine, worker, desktop, web, Nix definitions, Linux download | Passed |
| Live usage | None. No model was asked |

**Faults these checks found, now fixed.** The mark on text that has the keys was too pale. Escape left a run when it should only have cleared a mark. The Linux download would not have built with the packaged fonts.

**Not done.** `check_stream_load.py`, `benchmark_visibility.py` and `check_grok_launch.py` still look for the old layout and will fail. `check_focus.py`, `check_startup.py` and the voice and idle benchmarks were not run. The isolation check no longer proves that the window opens without a session bus. 25 pictures, mostly from dated tests, still show the old window. Whether the result is beautiful is for the owner to say.

## Install it anywhere, and a first release ready to publish · 2026-12-27

Branch `claude/project-thread-nupt9r`, pull request 14. ALINA did this work through Claude Code. **Nothing is published and the repository is still private.** Both are the owner's step.

* **There is a download for ordinary Linux.** It runs on glibc 2.35 or newer, installs without root, and upgrades and removes itself. It brings its own Git, Bubblewrap and `unshare`. [Install](docs/51-install.md), [ADR 090](docs/adr/090-distribution.md).
* **NixOS and Home Manager have a module,** `programs.formation.enable`.
* **GitHub builds and tests every pull request,** and takes the download from archive to the offline example on clean Debian, Fedora and Ubuntu. A version tag prepares a draft release and stops there.
* **One version for the whole product,** checked by `scripts/release.py`, with [release notes](CHANGELOG.md).
* **The README is short.** The earlier one is now the [reference](docs/reference.md).
* **The whole Git history was scanned.** No secret was found. Details below.

| Check | Result |
|---|---|
| Clean Debian 13, Fedora 43 and Ubuntu 24.04 containers | Install, headless engine, offline example window, reinstall and removal passed |
| Ubuntu 24.04.5 virtual machine with its own kernel | Home install explains the sandbox limit. System install loads the profile, starts the sandbox, lets the carried `unshare` run, opens the example and links a Git repository. Removal leaves nothing |
| NixOS virtual machine with the new module | Offline example opened. The Home Manager module evaluated. Tried before the command line was merged in |
| GitHub: engine, worker, command line, desktop, web, Nix definitions, Linux download | Passed on the merged version |
| Existing checks this work can affect, with the merged Nix package | Passed: `source_browser`, `patch`, `workbench`, `subscriptions`, `patch_boundary`, `foundation`, `native_notices`, `isolation`, `demo_ui`, `runner`, `cli`, `start_ui`. The rest of the suite was not run here |

**What the history holds** · 73 commits, 1,920 objects, every stored version of every file, with gitleaks 8.30.1 and a search for personal details.

| Found | Where |
|---|---|
| Secrets, keys or tokens | None |
| The owner's Gmail address | Author of 58 of the 73 commits scanned. No file contains it |
| A path with the owner's user name | Two lines of the [overnight report](docs/33-overnight-report.md) |
| The owner's first name | 22 files, as the person who decides |
| Names of the owner's other systems | [AGENTS](AGENTS.md), [extensions](docs/16-plugin-architecture.md) and some research. Names only |
| Network addresses | Private example addresses in one live record |
| Pictures | 157, with no embedded metadata. Their content was not reviewed one by one |

**Not done.** The download cannot run a project's own checks without Nix, because the sandbox accepts only Nix store paths. That is the next item for people on other distributions. Arch, a physical graphics card and a long upgrade path were not tried. Links to old README sections in this file still work and lead to the reference.

## A command line for every step · 2026-12-27

Branch `claude/project-thread-bisuwy`. ALINA did this work through Claude Code on the owner's Claude subscription.

* **`formation` takes a project from setup to a branch in a terminal**, also over SSH. It covers setup, sign-in, improvements, shifts, the queue, following a run, reading a result, leaving one out, delivery and undo. [How](docs/50-getting-started.md#in-a-terminal), [ADR 091](docs/adr/091-command-line.md).
* **It sends the worker's own requests and adds no rule.** `--json` passes on the worker's events. Help, the manual page and completions for bash, zsh and fish come from the table that drives the parser.
* **A run outlives its terminal.** Ctrl+C or a lost connection does not end it.
* **A delivered branch can be taken back.** The worker's new `undeliver` removes it only while it is exactly as Formation made it. The change is kept.

| Check | Result |
|---|---|
| Rust tests | Worker 166, command 17, 0 failed |
| Clippy with warnings denied, rustfmt | Clean for the worker and the command |
| [`check_cli.py`](scripts/check_cli.py) | Passed on the merged package. Stand-in clients, from setup to a merged branch over SSH, then an interrupt, a cut connection, stop, resume, every refusal of undo, parts, a shift, the queue and JSON |
| Existing checks this can affect | `native_notices`, `isolation` and `start_ui` passed on the merged package. `workbench`, `cycle`, `shift`, `queue` and `parts` passed on the build before main was merged in, which has the same worker |
| Completion in zsh and fish | Tried by hand in both on three words. bash is part of the check |
| Live usage | None. No model was asked |

**Not done.** The full suite did not run for this change. No real model has answered a run started with this command, and nobody has signed in through it with a real account. The SSH connection was real, but it went to the same computer and the check supplied the terminal. The run window has no button for undo yet. It would send `undeliver` with `confirmed`.

## Formation improves its own window · 2026-12-27

Branch `claude/project-thread-nfcelc`, after pull request 13 was merged. ALINA did this work through Claude Code on the owner's Claude subscription.

* **Formation can now build and test its desktop in its own sandbox**, offline. The grant is the `desktop-runner` output of [`flake.nix`](flake.nix).
* **It found and fixed eight faults there** in 49 minutes with 35 requests. ALINA read all eight, judged them real and took them in. [What it found](docs/49-development-workbench.md#formation-on-its-own-window-live), [record](docs/benchmarks/2026-12-27/live-self-desktop.json).
* **Seven of its tests were replaced.** They searched the source for words. The [new ones](desktop/gpui/src/runs/window_tests.rs) open the run window without a display, press its keys and answer in place of the worker.
* **Formation now notices such tests.** It asks once for one that runs the code. If the test stays, the owner and the reviewer are told. [ADR 088](docs/adr/088-tests-that-search-the-code.md).
* **The tests need 45 more open-source crates**, all under MIT or Apache 2.0. They are not part of the program. They are in the source bundle, so their notices were reviewed and added.

| Check | Result |
|---|---|
| Rust tests | Desktop 78, worker 169, 0 failed |
| Clippy with warnings denied, rustfmt | Clean for both |
| The rule for tests that search the code, on the 59 sets of tests in the recorded live runs | The seven bad ones named, and nothing else |
| Putting back each of the seven faults in the run window | At least one window test failed each time |
| `verify_phase_two.py`, every group, on the window fixes. The rule for tests came after, with `check_cycle.py`, `check_parts.py`, `check_consult.py`, `check_shift.py` and `check_controls.py --runs` run again | 119 passed. Six of them failed at first. One counts licences and needed its count corrected. Five ran while other work had this computer at up to six times its load, and passed unchanged once it was quiet |
| `verify_phase_two.py`, every group but `replay`, on the rule for tests together with the command line | 119 passed, 0 failed. `evaluation`, the one check of the `replay` group, was not run. The installer from pull request 14 was not in that package |
| Live usage | Sonnet 5.6: 27 requests, 2,412,077 input, 39,150 cached and 105,826 output tokens. Haiku 5.5: 8 requests, 111,296, 18,024 and 19,415. Included in the subscription, with usage credits off. No API call was made |

**Not done.** Only the run window has tests of this kind. Develop, Controls and the other pages do not. The rule for tests that search the code knows the usual ways to do that and will miss others.

## Formation improves its own code · 2026-12-27

Branch `claude/project-thread-nfcelc`, after pull request 12 was merged. ALINA did this work through Claude Code on the owner's Claude subscription.

* **Formation found and fixed eight faults in its own worker** in 35 minutes with 38 requests. ALINA read all eight, judged them real and took them in. Four could leave a run stuck or refuse valid work for good. [What it found](docs/49-development-workbench.md#formation-on-its-own-code-live), [record](docs/benchmarks/2026-12-27/live-self-improvement.json).
* **Improvements on neighbouring lines can now be separated** when one is left out. Git alone calls that a conflict. [ADR 083](docs/adr/083-shifts.md#leaving-one-out-added-2026-12-27).
* **One test it wrote was changed.** Run outside the sandbox, it wrote to the data folder of whoever ran it.
* **`live_run.py --choose` waits for the owner's choice** of what to leave out, so a trial can include that step.

| Check | Result |
|---|---|
| Rust tests | Worker 166, desktop 65, 0 failed |
| Clippy with warnings denied, rustfmt | Clean for both |
| `verify_phase_two.py`, every group, on the final package | 119 passed, 0 failed |
| Leaving out each of the eight in turn, on copies of the finished live run, with all its checks | Six went alone, and so did two together. Two were refused, one for shared lines and one because a later test needs it |
| Joining neighbouring lines, 3,000 random pairs of changes with a known answer | 1,978 separated, all correctly. The rest were refused |
| Live usage | Sonnet 5.6: 30 requests, 2,849,844 input, 43,500 cached and 132,891 output tokens. Haiku 5.5: 8 requests, 257,127, 18,024 and 9,805. Included in the subscription, with usage credits off. No API call was made |

**Not done.** The desktop's own code had not been through this yet.

## Keep most of a batch, and a Node.js library · 2026-12-27

Branch `claude/project-thread-nfcelc`, after pull request 11 was merged. ALINA did this work through Claude Code on the owner's Claude subscription.

* **One improvement can be left out of finished work and the rest kept.** Formation puts the others together again and runs every check. It asks no model, and if the rest does not pass, everything stays as it was. It works in the run window, headless, and from a private voice or glasses session. [How](docs/49-development-workbench.md#leave-one-improvement-out), [rules](docs/adr/083-shifts.md#leaving-one-out-added-2026-12-27).
* **Formation made four improvements to ipaddr.js,** a JavaScript library, in under 4 minutes with 18 requests. ALINA judged all four right. [What it found](docs/49-development-workbench.md#shifts-live), [record](docs/benchmarks/2026-12-27/live-node-library.json).
* **A result's card numbers its improvements as the window does.** It used to skip those left out, so the numbers could differ.

| Check | Result |
|---|---|
| Rust tests | Worker 147, desktop 65, 0 failed |
| Clippy with warnings denied, rustfmt | Clean for both |
| `verify_phase_two.py`, every group, on the final package | 119 passed, 0 failed |
| The seven improvements of both live trials, each taken out in turn | By hand, with the same Git steps. All seven separated without a conflict. The tests of ipaddr.js then passed without improvement 1, 3 or 4. Without 2, four tests failed, because 3 builds on it. Formation would have kept all four there |
| ipaddr.js against Python on 60,000 made-up IPv6 texts | 3,840 valid addresses rejected before, 0 after. No result changed to a wrong one |
| Live usage | Sonnet 5.6: 14 requests, 178,185 input, 20,300 cached and 22,807 output tokens. Haiku 5.5: 4 requests, 27,683, 9,012 and 9,304. Included in the subscription, with usage credits off. No API call was made |

**Not done.** The cyclopts tests were not run again without each fix. The published ipaddr.js has no tests, so ALINA added three small ones. Its authors have not seen the changes.

## A real Python library, and what it showed · 2026-12-27

Branch `claude/project-thread-nfcelc`, after pull request 10 was merged. ALINA did this work through Claude Code on the owner's Claude subscription.

* **Formation found and fixed three real faults in cyclopts,** a library of about 27,000 lines, with no hint. It took 8 minutes and 14 requests. [What it found](docs/49-development-workbench.md#shifts-live), [record](docs/benchmarks/2026-12-27/live-python-library.json).
* **A result now says when a change rewrites tests that were already there.** One of the three fixes did, and only the reviewer had mentioned it. Opened with the new version, the same trial now says so. [ADR 087](docs/adr/087-tests-that-were-already-there.md).
* **Tests that already fail can be left out of a grant.** Formation tries them, names them and proposes the grant without them. The owner confirms. [How](docs/49-development-workbench.md#leave-out-tests-that-already-fail).
* **The run window keeps the last message of a long request.** A refresh used to replace it at once.

| Check | Result |
|---|---|
| Rust tests | Worker 147, desktop 65, 0 failed |
| Clippy with warnings denied, rustfmt | Clean for both |
| `verify_phase_two.py`, every group, on the final package | 119 passed, 0 failed |
| Original cyclopts tests on the delivered change, outside the sandbox | 16 fail before and after for reasons of this computer. One more fails after, the test that the change rewrote |
| Leaving out the 7 tests that fail with another `bash` | Found in 57 seconds by hand. The check then passes |
| Live usage | Sonnet 5.6: 11 requests, 1,022,058 input and 33,837 output tokens. Haiku 5.5: 3 requests, 31,960 and 3,498. Included in the subscription, with usage credits off. No API call was made |

**Not done.** The authors of cyclopts have not seen the changes. Only pytest, cargo and go can leave out single tests.

## A notice when queued work is done · 2026-12-27

Branch `claude/project-thread-nfcelc`, after pull request 9 was merged. ALINA did this work through Claude Code on the owner's Claude subscription.

* **One desktop notice when the queue has nothing left to do.** It says how many results are ready, how many runs need the owner and how many ended without a result. It never names a goal or a project. It is off until the owner presses Ctrl+Shift+T in the queue, which shows one at once. [ADR 084](docs/adr/084-going-on-alone.md).
* **The workbench ledger is now version 9.** An older Formation will not open it.

| Check | Result |
|---|---|
| Rust tests | Worker 145, desktop 65, 0 failed |
| Clippy with warnings denied, rustfmt | Clean for both |
| `verify_phase_two.py`, every group, on the final package | 119 passed, 0 failed |
| The real call, by hand on a private message bus | A small listener received the notice. The first try failed because `busctl` took its last value for an option, which is fixed. With no listener, it stays off and says so |
| Live calls | None |

**Not done.** The suite records the call and does not make it. No notice has been seen on a real desktop.

## Go through a night's results by voice or glasses · 2026-12-27

Branch `claude/project-thread-nfcelc`, after pull request 8 was merged. ALINA did this work through Claude Code on the owner's Claude subscription.

* **`Results` lists the finished changes** that are not on a branch, numbered. The numbers stay the same while more work finishes. Until now a session reached only the newest one.
* **`Read result two` says what one does:** its goal, the model's own description, how many files it touches, the checks before and after, and who accepted it. For work Formation found itself, it reads each improvement.
* **`Put result two on a branch` keeps exactly that one,** after the same confirmation as before. [Commands](docs/48-project-controls.md#development-runs), [ADR 085](docs/adr/085-new-goals-from-a-session.md#hearing-the-results-added-2026-12-27).
* **`Queue status` says how many are waiting** to be looked at.

| Check | Result |
|---|---|
| Rust tests | Worker 144, desktop 65, 0 failed |
| Clippy with warnings denied, rustfmt | Clean for both |
| Session controls with development runs | Passed. Three synthetic changes were finished, listed and read. The one chosen by number went on a branch while another finished |
| `verify_phase_two.py`, every group, on the final package | 119 passed, 0 failed |
| Live calls | None |

**Not done.** No microphone, physical glasses or wearer took part. The code of a change still needs a screen.

## Python projects with compiled packages · 2026-12-27

Branch `claude/project-thread-nfcelc`, after pull request 7 was merged. ALINA did this work through Claude Code on the owner's Claude subscription.

* **NumPy and packages like it now load in a check.** They expect a few libraries from the system, and Nix has no common place for those. Formation reads which ones they ask for and links them from what the check is already granted. [ADR 086](docs/adr/086-system-libraries-for-python-packages.md).
* **A library that is missing is named** in the offer, with how to add it.

| Check | Result |
|---|---|
| Rust tests | Worker 143, 0 failed. The desktop did not change |
| Clippy with warnings denied, rustfmt | Clean |
| `verify_phase_two.py`, every group, on the final package | 119 passed, 0 failed |
| Published NumPy 2.5.4 wheel, by hand | A check that solves a small system of equations passes. The same check failed on the version before with `libstdc++.so.6: cannot open shared object file` |
| Live calls | None. A model would not have shown more |

**Not done.** Only NumPy was tried among real packages.

## New goals from voice and glasses · 2026-12-27

Branch `claude/project-thread-nfcelc`, after pull request 6 was merged. ALINA did this work through Claude Code on the owner's Claude subscription.

* **A private session can start a new goal.** The owner allows it for a project on a trusted screen, with the models, the limits and how many goals a day. After that, `Start work on` and a goal is enough. The session reads everything back, and only a confirmation starts it. [How to use it](docs/49-development-workbench.md#start-a-new-goal-from-a-private-session), [ADR 085](docs/adr/085-new-goals-from-a-session.md).
* **Starting one piece of work ends a stop.** After `Stop the queue`, an empty queue could not be started again from a session or the window. The card says when a start ends a stop.
* **A stop also holds what was approved ahead of time** and had not started.
* **The workbench ledger is now version 8.** An older Formation will not open it.

| Check | Result |
|---|---|
| Rust tests | Worker 141, desktop 65, 0 failed |
| Clippy with warnings denied, rustfmt | Clean for both |
| `verify_phase_two.py`, every group, on the final package | 119 passed, 0 failed |
| Live session, Claude Code subscription | One goal, from two session commands to a verified branch in 17 seconds. The hidden test for it passed. The commands were text. [Record](docs/benchmarks/2026-12-27/live-session.json) |
| Live usage | Sonnet 5.6: 3 requests, 10,114 input and 1,470 output tokens. Haiku 5.5: 1 request, 5,333 and 314. An earlier try that ended early may have sent one more. Included in the subscription. No API call was made |

**Not done.** No microphone, physical glasses or wearer took part. A goal longer than 420 characters needs a screen.

## Formation finds the work itself · 2026-12-27

Branch `claude/project-thread-nfcelc`, after pull request 5 was merged. ALINA did this work through Claude Code on the owner's Claude subscription.

* **A shift needs no goal.** Formation reads a project, names what is most worth improving and does one improvement after another, each with its own test, change and independent review. What does not stand is left out with the reason. It ends when it finds nothing more or reaches a limit the owner set, and leaves one branch with one commit for each improvement. [How to use it](docs/49-development-workbench.md#let-formation-find-the-work) and [ADR 083](docs/adr/083-shifts.md).
* **Checks that must pass.** The owner can require granted checks by name in any run. In a shift, every check that worked must go on working.
* **It goes on after a restart, and repeats.** The owner can turn on a timer in this computer's own service manager. It goes on with a queue the owner started and with work the owner repeats. A repeat waits until the project has a new commit, and clears its own old results. [ADR 084](docs/adr/084-going-on-alone.md).
* **Without a display.** A private voice or glasses session can start work the owner saved, after it reads out the goal, the models and the limits. [Commands](docs/48-project-controls.md#development-runs).
* **A request that is too large leaves out whole files** and says which, instead of failing. A live shift on Formation's own code showed the need.
* **The workbench ledger is now version 7.** An older Formation will not open it.

| Check | Result |
|---|---|
| Rust tests | Worker 141, desktop 65, 0 failed |
| Clippy with warnings denied, rustfmt | Clean for both |
| `verify_phase_two.py`, every group, on the final package | 119 passed. Two of them first failed because the checks were out of date. They were corrected and run again alone. The worker checks ran on the package before the last change to the window, with the same worker program |
| The timer's service | Run once by this computer's real service manager, under another name and on a disposable library. Nothing was installed. A real restart was not tried |
| Live shifts, Claude Code subscription | Five. Four verified, with 17 improvements done and one rightly left out. Three of the 17 are faults in Formation's own worker, now fixed here. The first shift on that worker stopped on a request that was too large. [Record](docs/benchmarks/2026-12-27/live-shifts.json) |
| Live usage | Sonnet 5.6: 69 requests, 2,128,628 input and 156,009 output tokens. Haiku 5.5: 18 requests, 124,381 and 30,606. Included in the subscription, with usage credits off. No API call was made |

**Not done.** Nobody outside this project has judged what the shifts did. A repeat has not run for several nights in a row. A voice or glasses session could not yet describe new work, which the section above adds.

## Checks outside the criteria · 2026-12-27

Branch `claude/project-thread-nfcelc`, after pull request 4 was merged. ALINA did this work through Claude Code on the owner's Claude subscription. Nothing was released, deployed or installed.

* **A run shows when a change may have made another check worse.** The criteria can leave out a granted check, for example one that already fails. Formation now runs it again after the change and shows only what is new. The owner sees it in the window, hears it in the status and finds it in the evidence. The reviewer sees it too. It never decides the result. [ADR 082](docs/adr/082-checks-outside-criteria.md).
* **This also covers a passing check that the criteria did not name.** Before, a change could break one in an ordinary run and nobody was told.
* **A model is told why its last reply was lost** when it was cut off or was not one JSON answer. The evidence keeps the reason.

| Check | Result |
|---|---|
| Rust tests | Worker 132, desktop 64, 0 failed |
| Clippy with warnings denied, rustfmt | Clean for both |
| `verify_phase_two.py`, every group, on the final package | 117 passed, 0 failed, with up to three groups side by side |
| Live runs, Claude Code subscription | 2 of 2 verified, and both passed a hidden test. In one, the format check showed 22 new lines, the reviewer rejected the change, and the next one added none. [Record](docs/benchmarks/2026-12-27/live-checks-outside-criteria.json) |
| Live usage | Claude Sonnet 5.6, 15 requests, 740,998 input and 52,795 output tokens. Claude Haiku 5.5, 6 requests, 93,239 and 14,295. Included in the subscription, with usage credits off. No API call was made |

**Not done.** The comparison is of text, so a changed line can look new, and a tool that stops at its first failing file can hide a new fault. Telling a model that its reply was cut off has only been checked with a synthetic client. No live run used a Python or Node.js project from outside. Nobody has looked at the new part of the window on real hardware.

**Next.** Let the owner name checks that must pass whatever the criteria say.

## Projects Formation had not seen · 2026-12-27

Branch `claude/project-thread-nfcelc`, after pull request 3 was merged. ALINA did this work through Claude Code on the owner's Claude subscription. Nothing was released, deployed or installed.

Formation worked on three published open-source libraries, copied from this computer's own package caches. All three goals were verified in the end and passed a hidden test. [What happened](docs/49-development-workbench.md#projects-formation-had-not-seen). The runs led to these changes:

* **A Rust library that commits no `Cargo.lock` can be tested.** Formation used to refuse it. [ADR 080](docs/adr/080-delivery-and-setup.md).
* **A split goal leaves old faults alone** unless the goal asks for them to be fixed. [ADR 081](docs/adr/081-split-goals.md).
* **A reply that reaches the output limit ends at once** and says so, and uses no more of the plan.
* **A lost worker cannot leave a run stuck.** A Git command killed with its worker could leave a lock file in the private copy, which then refused every later change. One check failed this way under load. The fault was reproduced and corrected.

| Check | Result |
|---|---|
| Rust tests | Worker 128, 0 failed. The desktop code did not change |
| Clippy with warnings denied, rustfmt | Clean for the worker |
| `verify_phase_two.py`, every group, on the final package | 117 passed, 0 failed, with three groups side by side |
| Live runs, Claude Code subscription | 3 of 4 verified, and all 3 passed a hidden test. The fourth is the split goal's first try, which stopped. [Record](docs/benchmarks/2026-12-27/live-unfamiliar-projects.json) |
| Live usage | Claude Sonnet 5.6, 23 requests, 1,362,442 input and 195,866 output tokens. More than two thirds of the output came from the run that stopped. Claude Haiku 5.5, 6 requests, 105,349 and 14,811. Included in the subscription, with usage credits off. No API call was made |

The live runs used three builds of the worker, as each fault was corrected. The last one, for the split goal, was an unoptimized build of this source.

**Not done.** Three libraries are few, and the models may know them from training. A check that already fails does not show new faults of the same kind. When a reply is cut off, the next request does not tell the model why. No live run used a Python or Node.js project from outside.

**Next.** Show when a change adds faults to a check that was already failing, and tell a model when its last reply was too long.

## Larger goals · 2026-12-26

Branch `claude/project-thread-nfcelc`, after pull request 2 was merged. ALINA did this work through Claude Code on the owner's Claude subscription. Nothing was released, deployed or installed.

* **A larger goal is done as several runs.** A model proposes up to eight parts. The owner reads, changes and starts them. Each part is tested and reviewed on top of the last, and the whole is checked and reviewed once more. The result is one branch with one commit for each part. [How to use it](docs/49-development-workbench.md#split-a-larger-goal) and [ADR 081](docs/adr/081-split-goals.md).
* **Every way in.** The window, the headless worker, the queue and a private voice or glasses session can each start the approved parts. No model and no recorded reply can.
* **The request ceiling can be raised** on an open run, by the owner.
* **The workbench ledger is now version 5.** An older Formation will not open it.

| Check | Result |
|---|---|
| Rust tests | Worker 128, desktop 64. 0 failed |
| Clippy with warnings denied, rustfmt | Clean for the worker and the desktop |
| `verify_phase_two.py`, every group, on the final package | 115 of 117 passed at first, with three groups side by side. `check_runner.py` still expected ledger version 4 and was corrected. `check_session.py` tests an interrupt, which the shell had disabled for background jobs. Both then passed on the same package |
| New checks | [`check_parts.py`](scripts/check_parts.py), [`check_parts_ui.py`](scripts/check_parts_ui.py) and an approval in `check_controls.py --runs`, all with synthetic replies |
| Live runs, Claude Code subscription | 2 of 2 larger goals verified. Both passed a hidden test. [Record](docs/benchmarks/2026-12-26/live-split-goals.json) |
| Live usage | Claude Sonnet 5.6, 22 requests, 99,018 input and 18,521 output tokens. Claude Haiku 5.5, 8 requests, 58,846 and 17,772. Included in the subscription, with usage credits off. No API call was made |

The live runs used a worker built just before the last two small corrections: the request count in the last journal line, and leaving record numbers out of what a reviewer sees.

**Not done.** Both live goals were small, and every part passed on its first attempt. Recovery of a split goal has been checked with synthetic replies only. The other gaps listed below still stand.

**Next.** Live runs on projects that Formation has not seen, including a split goal on a larger one.

## Usable end to end · 2026-12-26

Branch `claude/project-thread-nfcelc`, which starts from the merged pull request 1. ALINA did this work through Claude Code on the owner's Claude subscription. Nothing was released, deployed or installed.

* **The result reaches your project.** A verified change goes on one new local branch after you confirm, from the window, the headless worker or a private voice or glasses session. [ADR 080](docs/adr/080-delivery-and-setup.md).
* **Real projects work.** Formation suggests checks for Rust, Go, Python and Node.js, and prepares the outside packages this computer already has. Nothing is downloaded.
* **It opens on real work.** Start shows what is ready and what a run still needs. The scripted example opens only when asked for. [Getting started](docs/50-getting-started.md) covers the whole path.
* **Less waste.** Checks are tried before a model is asked, and a change may replace one passage of a file.
* **Safer upgrades.** The library is copied before its format changes.
* **Formation wrote two of these changes.** The worker's `--help` and the count of upgrade copies in the support summary came from live runs on its own code.
* **Fixed because of a live run.** A model's tests could be written outside the folders its owner allowed. The owner's limits now bind tests too.

| Check | Result |
|---|---|
| Rust tests | Worker 126, desktop 62. 0 failed |
| Clippy with warnings denied, rustfmt | Clean for the worker and the desktop |
| `verify_phase_two.py`, every group, on the final package | 114 passed, 1 failed. `check_recovery.py` failed once on how much output arrived before a stop, while a live run used the same computer. It then passed 10 repeats, four of them under load. The cause was not found, and the streaming code did not change |
| Live runs, Claude Code subscription | 13 of 14 verified, one declined correctly. All 11 runs with a hidden test passed it. [Record](docs/benchmarks/2026-12-26/live-trials.json) |
| Live usage | Claude Sonnet 5.6, 43 requests, 584,757 input and 51,893 output tokens. Claude Haiku 5.5, 13 requests, 82,313 and 20,384. Included in the subscription. Four more requests belong to a run whose record was lost to a fault in the trial script. No API call was made |

**An error to know about.** While testing `--help`, ALINA started an older build without a disposable profile. It opened twice on the owner's display with the owner's personal library. The library was not changed or upgraded. Four files were added beside it: an empty workbench ledger, its queue lock and two SQLite working files. The owner was told.

**Not done.** No physical glasses or microphone route has been qualified. macOS and Windows have no check runner. The window was checked on a private display, not on Hyprland. The live runs were mostly small, and both models came from one company. `desktop/gpui` and `desktop/tauri` get no suggested checks in this repository.

**Next.** Split a larger goal into several runs, and repeat live runs on projects that Formation has not seen.

## Development workbench · Live runs, API route and queue · 2026-12-25 and 2026-12-26

Branch `development/claude-self-hosting`. Merged into `main` as pull request 1 on 2026-12-26. ALINA did this work through Claude Code on the owner's Claude subscription. The owner authorized live model calls on 2026-12-25.

* **The first live run succeeded.** Formation asked the Claude Code subscription client for every reply of one run on its own repository and reached a verified patch in 387 seconds, on the second of three attempts. The patch is commit `1afc6c6`. ALINA supplied the goal, the granted checks, the limits and the models. This shows that the whole cycle can work once on a modest change. It does not show reliability. See the [record](docs/benchmarks/2026-12-25/live-run-1.json) and [what happened](docs/49-development-workbench.md#the-first-live-run).
* **The run window sets a project up.** It links a repository, grants suggested checks and chooses who answers and who reviews. The headless actions are the same.
* **API route, off by default.** Separate adapters for Anthropic and OpenAI, a monthly ceiling set by the owner, the most a request can cost reserved before it leaves, and no retry or fallback. [ADR 078](docs/adr/078-metered-api.md).
* **Suggestions from results.** Formation compares how clients and models did in finished runs and suggests one only on a clear lead with enough runs. It never applies the suggestion.
* **A queue across projects.** Projects take turns, runs wait for memory, processor and power, and nothing uncertain is sent again. [ADR 079](docs/adr/079-run-queue.md).
* **Found by using it.** Two requests from one worker collided over a private folder. A long queue entry ran past its card. Both are fixed and covered by checks.

### Live calls

| Label | Route | Provider | Model | Purpose | Input tokens | Output tokens | Cost |
|---|---|---|---|---|---:|---:|---|
| Live | Claude Code subscription | Anthropic | claude-sonnet-5-6 | Run 1, evidence | 14,565 | 451 | Included |
| Live | Claude Code subscription | Anthropic | claude-sonnet-5-6 | Run 1, criteria | 143,619 | 21,082 | Included |
| Live | Claude Code subscription | Anthropic | claude-sonnet-5-6 | Run 1, change, refused | 147,034 | 16,583 | Included |
| Live | Claude Code subscription | Anthropic | claude-sonnet-5-6 | Run 1, change, accepted | 147,072 | 11,487 | Included |
| Live | Claude Code subscription | Anthropic | claude-haiku-5-5 | Run 1, review | 14,312 | 3,333 | Included |

| Live | Anthropic API | Anthropic | claude-haiku-5-5 | First call, evidence | 12,822 | 589 | $0.001577 |
| Live | OpenAI API | OpenAI | gpt-6-luna | First call, evidence | 7,391 | 564 | $0.001206 |
| Live | Claude Code subscription | Anthropic | claude-sonnet-5-6 | Run 2, evidence | 14,854 | 454 | Included |
| Live | Claude Code subscription | Anthropic | claude-sonnet-5-6 | Run 2, criteria, did not hold | 107,957 | 17,734 | Included |
| Live | Claude Code subscription | Anthropic | claude-sonnet-5-6 | Run 2, criteria, unusable | 108,233 | 969 | Included |
| Live | Claude Code subscription | Anthropic | claude-sonnet-5-6 | Run 2, criteria, unusable | 108,233 | 803 | Included |
| Live | Claude Code subscription | Anthropic | claude-sonnet-5-6 | Run 3, evidence | 14,854 | 571 | Included |
| Live | Claude Code subscription | Anthropic | claude-sonnet-5-6 | Run 3, criteria | 115,876 | 15,687 | Included |
| Live | Claude Code subscription | Anthropic | claude-sonnet-5-6 | Run 3, change, accepted | 119,374 | 21,219 | Included |
| Live | OpenAI API | OpenAI | gpt-6.1-terra | Run 3, review | 6,211 | 138 | $0.008453 |

API spending so far is $0.011236, computed from the providers' token counts and list prices. It has not been compared with either billing page. On 2026-12-26 the owner said each provider gives $200 of credit a month and approved the calls the work needs. Formation was given a $2 ceiling for each provider. It read the two keys from the entries the owner pointed to, in the process that made each call, and copied neither.

* **Both API routes work.** One small call to each provider was answered and settled on 2026-12-26: [Anthropic](docs/benchmarks/2026-12-26/live-call-anthropic.json), [OpenAI](docs/benchmarks/2026-12-26/live-call-openai.json).
* **Run 2 stopped and verified nothing.** ALINA had granted it checks built before the TLS dependency was added, so the code could not compile. Two later replies were unusable and Formation asked no more. The [record](docs/benchmarks/2026-12-26/live-run-2-stopped.json) is kept. It cost included usage that checking the grant first would have saved.
* **Run 3 was reviewed across companies.** With a current grant, Claude proposed and an OpenAI model accepted a warning for accounts near their ceiling. It was verified on the first attempt in 317 seconds. The [record](docs/benchmarks/2026-12-26/live-run-3.json) has the journal and the next commit after `1e1b29e` has the patch. The review was one sentence, so it is weak evidence. The checks decided.

Every other result below is synthetic.

| Check | Result |
|---|---|
| Rust unit tests | Worker 111, desktop 60. 0 failed, 0 ignored. Engine not changed or rerun |
| Clippy with warnings denied, rustfmt | Clean for the worker and the desktop |
| `verify_phase_two.py --text-only`, every group, on the final package of 2026-12-26 | 113 passed, 0 failed |
| `check_api.py`, `check_queue.py` | New, in the runner group. Passed, synthetic |
| `check_runs_ui.py` | Passed with linking, grants, an API account, a paid reviewer choice and the queue, by keyboard |
| Upgrade from the previous package's workbench ledger with an open run | The run was unchanged |
| Earlier suite attempts in this session | Six checks failed for expecting old versions, sections or library formats, and one for reading a file before it existed. One failed because the test tools held the old dependencies, then because a saved record pins the source of `scores.rs`. The checks were corrected, and the edit to `scores.rs` was undone. The record was not changed |

### Loose ends from 2026-12-24

| Item | State |
|---|---|
| 102 checks failed at once | Reproduced and fixed. With a socket as input and a cleared environment, Bash read the system start file and `-e` ended it silently. The suite now uses `--norc` and no input |
| Fresh VM check not rerun | Passed on the final package of 2026-12-26 |
| No packaged check that a session stops a request in flight | Added to `check_controls.py --runs` |
| Reading a run can briefly say it is already working | Open |

**Next.** Run the granted checks on the untouched code before the first model request, so a broken grant costs nothing. Say when a model declines the criteria and why. Then more live runs, changes that edit part of a file, an owner's list of required checks, and queue controls for voice and glasses sessions. A test that only fails to compile still counts as failing before the change, which is weaker evidence than a failing assertion.

## Development workbench · Formation develops a copy of itself · 2026-12-24

Branch `development/claude-self-hosting`. At the owner's request it was pushed to `origin` on 2026-12-25. `main` is unchanged at `c78d0d3`. Nothing was merged, published or deployed. ALINA did this work through Claude Code on the owner's included Claude subscription. Usage credits were off at each check. One Claude subagent on the same plan wrote the session controls, which ALINA reviewed before landing. No other provider, API key, Codex session, paid infrastructure or network model call was used. Every reply inside Formation came from a recorded fixture or a synthetic client.

* **[Development workbench](docs/49-development-workbench.md).** A project links one Git checkout, which Formation only reads. Work happens in private copies with structured, reversible changes. The owner grants named checks, and Formation runs them with no network under enforced time, memory, process, processor, output and disk ceilings. A development run takes a goal through thirteen journaled stages to a preserved patch with evidence. [ADR 077](docs/adr/077-development-workbench.md) records the design and what it revises.
* **Honest by construction.** Acceptance criteria are frozen before any change. Only the owner's checks can verify a run. An opinion can block a result and never rescue one. A run driven by recorded replies is labelled simulated everywhere, including speech.
* **Recoverable.** Every transition is written first. A killed worker, a stopped check and a closed window all leave a run that resumes from its last recorded step. A stop reports only what was confirmed.
* **[Self-development demonstration](docs/benchmarks/2026-12-24/self-development-verification.json).** The packaged worker took one small improvement to its own worker through the whole workflow on a disposable clone in 226 seconds. It measured the original (2 of 3 checks failed, as the criteria required), rolled back a change that failed lint, refused a change that rewrote the frozen test, verified the third attempt and preserved the patch. Its worker was killed during the first build and resumed. That patch is now commit `abd9dc7`, applied with Git outside Formation.
* **Native run window.** `formation-desktop --runs`, or **Development runs** in Develop, starts, shows, stops, resumes and removes runs by keyboard. It shows the same sentence the headless worker speaks. A run outlives its window.
* **Model replies, on request.** A waiting run can ask Codex, Claude Code or Gemini for its reply through the subscription client you are signed in to. Each request passes your subscription limits and the included-usage check, counts against a cap for that run and is journaled before it leaves. The reply must be one exact JSON answer and is measured like any typed reply. The proposer cannot review its own change. The window asks with Ctrl G and sends only after Ctrl Shift G. This was checked with synthetic clients only.
* **Voice and glasses.** The [private sessions](docs/48-project-controls.md#development-runs) read a run's status, request a stop and resume a run after the host confirms the exact run shown. They cannot start a run, answer one or ask a model.
* **Found by using it.** Developing its own worker exposed a real defect: a build killed midway left read-only files in the kept cache and the next build failed for an unrelated reason. A kept cache is now discarded after any check Formation had to end.

**Not claimed.** Formation executes the workflow and can ask a subscription client for the proposals. No live model had answered a run by 2026-12-24. The demonstration and every check used recorded replies or synthetic clients. They show the machinery and not a model's ability.

| Check | Result |
|---|---|
| Rust unit tests | Engine 5, worker 94, desktop 56. 0 failed, 0 ignored |
| Clippy with warnings denied, rustfmt | Clean for the worker and the desktop |
| `check_workbench.py`, `check_runner.py`, `check_cycle.py` on the package | Passed |
| `check_runs_ui.py` on the package | Passed, including the two-key request to a synthetic client. Screenshots in `docs/previews/native-runs-*.png` |
| `check_consult.py` and `check_controls.py --runs` on the package | Passed |
| `check_fresh_vm.py` | Passed on the package built just before the window's Stop fix. Not rerun after that one desktop change |
| `verify_phase_two.py --text-only`, every group, on the package | 111 passed, 0 failed. One earlier attempt, chained after other checks, failed 102 checks at once with no output. The cause was not identified |
| `demo_self_development.py` | Passed on the packaged worker at `acc2569`, where the host toolchain then passed 84 tests on a fresh clone with the patch. Passed again with the final worker in 158 seconds |

**Limits.** Linux with a systemd user manager, unprivileged user namespaces and a Nix store. No runner on macOS or Windows. The sandbox and limits were tested on one NixOS host with no independent security assessment. Reply labels are recorded and not authenticated. A change can still alter build configuration outside the protected paths. Linking a repository and granting a runner are headless. The window was checked on a private Wayland display and not on Hyprland hardware. Model replies were checked with synthetic clients, send project text to the chosen provider and judge independence by client and model name. Sessions act on the most recently updated open run. See the [limits table](docs/49-development-workbench.md#limits).

**Reproduce.** See [try it with synthetic data](docs/49-development-workbench.md#try-it-with-synthetic-data). Build outputs from this work use their own links (`result-self-worker`, `result-self-runner`, `result-runs`). The earlier reference links were not touched.

## Foundation · Run controls in private sessions · 2026-12-24

* **[Run controls](docs/48-project-controls.md#development-runs).** A voice, glasses or desktop session can ask `Run status`, `Stop the run` and `Resume the run` for the selected project's development run. Status needs read-only access. A stop needs goal access and the owner's confirmation of the presented run, and it reports a request, never an ended run. A resume needs project access and a confirmation bound to the run, state, stage, attempt, step and last update on the card. A run that changed since the card closes the session as stale. A confirmed resume starts one detached `formation-local --workbench` worker with `HOME`, `XDG_DATA_HOME` and `PATH` only and returns without waiting. The [decision revision](docs/adr/076-project-controls.md) lists what the contract grants and what it still does not: starting runs, replies, models, spending and publication.
* **Changes.** Three intents and one reply in the [session contract](local/interaction.rs), the [run controls](local/src/interaction/runs.rs), a card that carries the goal, state, stage, attempts and check counts, and a read and a stop request in the [workbench](local/src/workbench.rs). The desktop gained status text for the new reply and no screen. No schema, permission level or receipt type changed. The work sits on the development runs branch at `7030d9a`.
* **Commands and results.** In `local/` with the three `FORMATION_REPO_*` build variables: `cargo build --locked --offline`, `cargo fmt --check` and `cargo clippy --locked --offline --all-targets -- -D warnings` passed, and `cargo test --locked --offline` passed 90 worker tests. `nix develop --offline -c desktop/gpui/build.sh clippy --locked --offline --all-targets -- -D warnings` passed and the same with `test` passed 55 desktop tests. With the debug worker linked as `result/bin/formation-local`, `python3 -B scripts/check_controls.py`, the same with `--measured` inside the offline namespace, `python3 -B scripts/check_controls.py --runs`, `scripts/check_cycle.py result`, `scripts/check_runner.py result` and `scripts/check_workbench.py` passed. The `--runs` part passed in all ten of its runs, eight of them with the final worker. It covers status with the narrowest grant, refusals below each grant, a transcript that changed nothing before the owner confirmed, a stop of a held check from a screenless review, a stale resume and a resume that reached a verified patch after its session closed. Ruff on the two changed scripts and `git diff --check` passed.
* **Verified after landing.** The package was built and the full suite passed with `controls_runs` in the `runner` group. The fresh guest check passed. A session can also stop a request to a subscription client that is still out. That case has a unit test and no packaged session check.
* **Limits.** The controls choose the most recently updated open run. A project with several open runs needs the runs window to reach the others. A run waiting for a reply answers `unchanged` to a resume. A stale resume closes the session. Run controls leave no session receipt, so the run's journal is the only record. The resumed worker's descriptor sweep needs `close_range` from Linux 5.11 and refuses to start without it.
* **Next.** Decide whether a session should choose among several open runs.

## Local Git baseline · 2026-12-24

All 758 checkout files matched the verified controls source bundle before this status entry. Gitleaks reported no secrets in the staged snapshot. The initial commit on `main` preserves the existing benchmark patch, including its blank context line. `gh repo create` created the private `alinaos-org/alina-formation` repository. `git remote add origin` connected it and `git ls-remote --refs origin` returned no refs. No source was pushed. The next development session can use the local commit as its starting point.

## Foundation · Private project controls · 2026-12-24

* **[Project controls](docs/48-project-controls.md)** open locked with read-only access. Try `python3 -IB scripts/preview_goals.py ./result-controls --controls`. Choose **AR glasses**, **Edit goals**, **Start private session** and **Feedback**. To try a voice command in a disposable Logbook, add `--allow-microphone`, check your default input and choose **Voice** and **Listen once**. The standard example runs without a microphone. [Desktop review](docs/previews/native-controls-review.png), [compact display](docs/previews/native-controls-narrow.png), [voice](docs/previews/native-controls-voice.png), [silent readback](docs/previews/native-controls-audio.png) and [permissions](docs/previews/native-controls-permissions.png) show the Linux build.
* **[New local boundary](docs/adr/076-project-controls.md).** A versioned headless worker handles create, rename, project selection, goals, verification criteria, feedback, guidance, last change and a stream interruption request. Proposed input has its own send-only path. Only the trusted host can request presentation or confirm an exact change. Corrections replace reviews. The worker checks the selected project, database, revision, owner channel and expiry at save. The trusted host is responsible for the private route. An uncertain stream interruption never proves remote shutdown or billing. Both packages ship reference hosts for segmented screenless readback and compact AR text. The optional voice package adds one-shot local English recognition.
* **Personal library.** Close older windows and [back up using the previous build](README.md#back-up-and-restore-a-personal-database) before opening a session. [Schema 31](local/src/v31.sql) tracks the selection generation and up to 32 receipt records per project. `./result-controls/bin/formation-desktop --controls` and **Ctrl+Shift+G** in Develop open controls. The installed launcher, existing result links and personal library were left alone.
* **Build.** `cargo test --locked --offline` at the root and with `--manifest-path local/Cargo.toml` plus `desktop/gpui/build.sh test --locked --offline` passed 5 engine, 55 worker and 45 desktop tests. Rust formatting, Clippy with warnings denied, Ruff and Git whitespace checks passed. Used the [reviewed snapshot procedure](docs/27-foundation.md#source-and-license-review) to include untracked sources. `nix build --offline "path:$snapshot#voice" -o result-controls` and corresponding `#default`, `#voice-test-tools` and `#source-bundle` builds produced `result-controls-base`, `result-voice-tools` and `result-controls-source`. `nix flake check --offline` reused cached checks. Only the test tools contain the public speech clip. The ordinary application omits the decoder and model.
* **[Verification record](docs/benchmarks/2026-12-24/controls-verification.json).** Outside the development shell, `python3 -B scripts/verify_phase_two.py --text-only` in separate desktop and remaining group runs passed 56 worker, 37 desktop, 5 package, 1 replay and 6 accessibility checks. The optional legacy speech waveform was skipped. AT-SPI and Orca text checks ran. `python3 -B scripts/check_fresh_vm.py` passed 18 checks in a diskless KVM guest without a network device. `scripts/check_goals.py --previous PATH` and `scripts/check_controls.py --previous PATH --measured` checked real v29 and v30 workers on temporary libraries, including backup, upgrade, downgrade refusal and rollback.
* **[Additional checks](docs/48-project-controls.md#verification).** The contention test saved exactly one change in each of 48 paired confirmations across all surface orders. The expiry test observed withdrawal at 30.001 s, idle close at 120.000 s and absolute close at 600.001 s. Late and queued confirmations saved nothing. `python3 -IB scripts/check_controls_voice.py ./result-controls ./result-voice-tools` tested local recognition, synthetic wearable delivery, a keyboard-free desktop save, demo microphone isolation, correction, mute and source removal with a virtual PipeWire input. In the [local measurements](docs/48-project-controls.md#local-measurements) 100 edits persisted, 100 lock cycles showed stable descriptor and database size samples, and five minutes unattended averaged 0.09% of one core. In 32 scripted stops the 95th percentile was 1.621 ms to acknowledge and 88.383 ms to local stream exit. No actual cloud stop was measured.
* **Failures and limits.** Fixed focus after locking, stale handoffs, an ordering issue with external input and an early accessibility timing issue. Earlier expiry and regression processes exited with status 143 for an undetermined reason. Only completed reruns count. The decoder failed inside an outer test namespace retaining setup capabilities. The regular user path and a test namespace with those capabilities dropped passed. Isolated accessibility sessions logged portal and FUSE warnings. A guest also logged a Wayland disconnect during teardown. No physical microphone, wearable, optical display, spoken output, independent security review, macOS or Windows qualification. No live provider requests, subscription changes, API spending, paid extras or deployment.
* **Next.** Qualify a named glasses model and trusted host with a private output route, wearer removal and revocation. Require a complete private review and a dedicated stop under disconnect and reconnect before enabling device writes. Keep [the hardware acceptance matrix](docs/47-monitorless-computing.md) open.

## Foundation · Monitorless computing · 2026-12-24

* **[Owner requirement](docs/adr/075-monitorless-computing.md).** The end goal is to run Formation from AI or AR glasses without a separate monitor or a required keyboard. [F23](docs/05-functional-requirements.md) and [N13](docs/06-nonfunctional-requirements.md) apply from the foundation through projects, tools, cloud work and any Formation OS. Keep keyboard and screen reader access on desktop. [The device matrix](docs/47-monitorless-computing.md#qualification-matrix) includes setup, correction, evidence, stop and recovery.
* **[First working operation](docs/47-monitorless-computing.md#what-works-today).** The private Linux worker reports empty, paused or selected guidance with project ID and revision. A separate query can read one named field at a matching revision. Unrelated text stays out. GPUI distinguishes empty and paused goals after a save. Guidance is independent of worker shutdown. No database change from v30, new listener, service, sensor, provider or authority.
* **[Isolated exercise](scripts/check_monitorless.py).** Run `python3 -IB scripts/check_monitorless.py ./result-monitorless` against the separate package in this checkout. After a fresh build use `./result` in its place. The check runs with no display session, terminal input or network route on a disposable profile. Both documented requests matched the packaged replies. Additional isolated cases covered Unicode, all 12 goal positions and two libraries with identical numeric references and distinct text.
* **[Linux verification](docs/benchmarks/2026-12-24/monitorless-verification.json).** `cargo test --locked --offline` at the root and with `--manifest-path local/Cargo.toml` plus `desktop/gpui/build.sh test --locked --offline` passed 5 engine, 52 worker and 44 desktop tests. Formatting, Clippy and Ruff passed. With a [reviewed snapshot](docs/27-foundation.md#source-and-license-review) including untracked files, `nix build --offline "path:$snapshot" -o result-monitorless` produced the separate package. `nix flake check --offline` reused cached checks. The corresponding `#source-bundle` output is `result-monitorless-source`.
* **Packaged runs.** Outside the development shell, two disposable roots used the same package as `result`. `python3 -B scripts/verify_phase_two.py --group desktop` and a second run with `--group worker --group package --group replay --group accessibility` passed 102 checks across the five groups. `python3 -B scripts/check_fresh_vm.py` passed 16 checks in a diskless Linux guest with no network device. The worker briefing ran first, before starting a display. The three save messages were also visible in GPUI and through AT-SPI. Isolated accessibility sessions logged portal and FUSE warnings. In a [contention exercise](docs/47-monitorless-computing.md#what-works-today), 72 of 96 simultaneous requests met the library lock. All 24 post-edit stale reads failed safely.
* **Retries.** An earlier package run timed out in the blind review test before consent. The test now waits for the confirmation control and the enabled Send button instead of assuming a fixed delay. It passed with 1.7 and 2.3 second simulated usage delays and in the full desktop group. A rebuild exited with status 143 for an undetermined reason. Rebuilding offline with one build job succeeded.
* **Limits and next step.** No physical glasses, microphone, wearable speech path, device authentication, AR renderer, live inference, paid extras, metered API or deployment exercised. The desktop and personal library remain in place. Next test session revocation and loss of private output on a read-only client. No macOS or Windows qualification.

## Phase 3 · Persistent goals and measured decisions · 2026-12-23

* **[Use a project goal](docs/45-persistent-projects.md).** The [native preview](docs/adr/073-project-goals.md) supports multiple goals, one active objective, success criteria, feedback and a project language override. **F7** in a Develop brief or `--goals` opens the editor. All 13 development destinations receive the same goal in a preview. Nine still require manual transfer. Switching tools or restarting preserves the plan. Edits invalidate earlier unsent reviews. A six-role template separates specification, challenge, optimization, proof, timing and review.
* **[Product direction](docs/adr/074-autonomous-projects.md).** Models do routine work and reviews, subject to frozen independent checks. Look for measurable gains in finite rounds, sleep until relevant changes and prefer eligible cloud resources. Automatic releases apply to configured and qualified destinations. The current Linux app remains attended. No hosted worker, schedule, release grant or autonomous dispatch was added.
* **[Rattle results](docs/46-rattle.md).** The native selector offers Auto, Required or Off. Auto can recommend a proof experiment on a compatible kernel. For four stored synthetic comparisons, optimized Rust remained faster. The worker retained it. Within Rattle, changing the long-scan goal to protect short and early inputs disqualified the previous wide strategy. A hybrid passed all three new long cases and missed two controls. The amended Rattle experiment retained scalar. The two pure stopping decisions and restart journal are offline examples. The seven intentionally faulty changes failed the intended obligations. No untrusted project or deployment was attempted.
* **[Verification record](docs/benchmarks/2026-12-23/goals-verification.json).** On Linux, `cargo test --locked --offline` at the root and with `--manifest-path local/Cargo.toml` plus `desktop/gpui/build.sh test --locked --offline` passed 5 engine, 52 worker and 44 desktop tests. Formatting, Clippy and Ruff passed. Used the [offline Nix procedure](docs/27-foundation.md#source-and-license-review) with an inspected source snapshot including new files. Build the separate package using `nix build --offline "path:$snapshot" -o result-goals`. Outside the development shell, `python3 -B scripts/verify_phase_two.py` passed 54 worker, 36 desktop, five accessibility, five package checks and one replay. `python3 -B scripts/check_fresh_vm.py` passed 15 checks in a diskless, networkless KVM guest. The host and guest both replayed the recorded studies and all three disposable examples. A desktop run, two guest launches and a proof command exited with status 143 for an undetermined reason. Completed reruns supply the evidence. Private accessibility sessions logged portal and FUSE warnings. No physical assistive technology, macOS or Windows qualification.
* **[Try it offline](README.md#try-project-goals-offline).** The [measured example](docs/previews/native-goals-measured.png) and [revised goal](docs/previews/native-goals-feedback.png) use temporary profiles. In the test checkout use `python3 -IB scripts/preview_goals.py ./result-goals --feedback`. The separate preview link leaves the existing `result` alone. The goal checks ran again with `--measured`, including the revised experiment and four competing writers over eight revisions. The worker suite restored all 30 SQL catalogs. The actual v29 worker exercised `scripts/check_goals.py --previous PATH` with a disposable task, migration, downgrade denial and original backup. Opening a personal profile upgrades it to [version 30](local/src/v30.sql). Back up with the previous worker first. The earlier installed package and library were left in place.
* **Review and next work.** One [Fable 5.2 design review](docs/45-persistent-projects.md#independent-review-and-resulting-changes) used the included subscription with credits off. The benchmarks and regression suite used no live model, paid API, credits or hosted compute. Next bind an independent evaluator to a durable project revision, exercise a real process loss at each step and keep releases simulated until a route can prove included capacity and recovery.

## Phase 3 · Developer workspace · 2026-12-23

* **[Develop with a team](docs/42-develop.md).** The Linux menu action, `--develop` and **Ctrl+6** open a blank local brief. Save and resume tasks, assign roles, change tools, inspect the exact text and compare up to three selected subscription replies. A local role takes one exact Ollama model. Nine external destinations support reviewed copy and unverified manual replies. A selected Unharnessed result contributes only its answer. No agent, terminal or background watcher starts on opening a project.
* **[Team templates](docs/42-develop.md#start-with-a-team-template).** Ctrl+I originally previewed five editable teams. The goals build adds a sixth for optimization. The debugging template uses Claude Code and Gemini. The feature template combines native clients with Unharnessed and GitHub Copilot by manual copy. The SwiftUI template keeps Grok Build manual. An Ollama team and the original Engineering team are available. The gallery protects unsaved team edits. Ctrl+Page Up and Ctrl+Page Down reach all eight role positions.
* **[Suggest a tool](docs/42-develop.md#suggest-a-tool).** Ctrl+U uses profile-wide task preferences, current-project history and selected candidates. The check sends no brief. Applying a result changes a draft and still requires review. The [regression](docs/43-role-advice.md) matched every reference choice in 73,728 simulated scenarios and all nine original history-window outcomes. A manual change keeps its own attribution. Local only skips subscription checks, including after a mid-review settings change.
* **Decide and continue.** [Saved replies](docs/adr/065-saved-role-comparisons.md) support local comparison across two to four independent runs, including manual tools. Inspect differences before saving, preserve dissent and quote the original text without repeating a call. **F8** takes an excerpt from an answer. [F9](docs/adr/067-decision-handoff.md) opens a saved conclusion and dissent for deliberate selection. **Ctrl+D** searches saved decisions within the current project. Earlier delivered inputs stay unchanged after a revision. A changed or withdrawn record invalidates an unsent selection.
* **[Review several replies](docs/42-develop.md#review-several-replies-in-one-brief).** F10 on a completed first-attempt subscription comparison or Develop group opens its original replies. Ctrl+J opens the selection after reviewing the inputs. Pass two to four exact passages into one brief. Check the original text, order and project again at submission. Private follow-ups stay separate. The synthetic four-tool exercise delivered the selected passages once and omitted a private note. Saving the task did not store the passages.
* **Files and proposals.** Browse a selected folder or [Git changes](docs/adr/062-local-source-browser.md), select lines, edit a scratch copy or bring back a completed code block. [Check and export one patch](docs/adr/063-checked-patches.md) against a frozen file without applying it to the checkout. The packaged worker read 48 lines of Formation's nested task module and proposed a one-line edit. Independent Git reproduced the expected result on a disposable copy. The working file and Git index were unchanged. The first check exposed a missing parent directory in the independent test and now includes a nested source fixture.
* **Recovery.** Migration 28 records local decision provenance. [29](local/src/v29.sql) links selected reply passages. Restore exercised all 29 original SQL catalogs. A failed migration preserved a populated version 22 profile. Each of three prior v22 workers restored its own backup, preserved both citations and a three-way comparison under the new reader and refused the upgraded copy. These tests used synthetic profiles. A missing index originally went undetected. [Catalog validation](docs/adr/068-archive-schema.md) rejects the affected archives. Before first launch, use the [previous worker for rollback copies](README.md#back-up-and-restore-a-personal-database).
* **[Installed Linux preview](docs/44-develop-verification.md).** After a verified private backup with the previous worker, the five desktop actions opened the installed package on a private Wayland seat without sending. The earlier package remains available for restoring old backups. Close older windows before using the new personal library. The [verification commands](README.md#verify-the-preview) passed 100 Rust tests, Clippy with warnings denied, Rust formatting, Ruff on 136 Python files and all 99 packaged scripts in groups. Nix built the package offline. No public release.
* **[One complete development case](docs/42-develop.md#example-recovery-for-an-interrupted-request).** Saved a feature team and task, reviewed three lines with two scripted clients and carried exact excerpts into manual Unharnessed and Copilot fixtures. The saved decision preserved four citations and dissent. A separate reviewer received the checked change and decision. Git applied the proposal to a disposable copy. The three policy checks passed. Restoring recovered five replies with no new calls.
* **[Launch comparison](docs/35-desktop-evaluation.md#upgrade-to-develop).** All 180 measured launches kept the 500 synthetic conversations, 10,000 turns and first edit. First edit p95 rose by 61.7 ms with fresh caches and 34.5 ms with reused caches during migration. Afterward the differences were 31.7 ms and 2.5 ms. Both [200-cycle runs](docs/35-desktop-evaluation.md#repeated-team-selection) opened and canceled previews without triggering a client or saving a task.
* **Corrections.** The first group review test exposed an Orca regression on F10. The answer group had focus while only the new application name was announced. A stable application identity and panel announcements passed the final five accessibility scripts, including the template gallery and F10. An earlier one-page library ignored Ctrl+Home. The prior three-way replay now retains its original view name. An interrupted guest exercise left a temporary RAM image. After cleanup the controller was changed to stop its own guest and remove the image on termination. A separate cancellation trial verified both effects.
* **[Fixed test on a disposable copy](docs/adr/072-fixed-patch-test.md).** Ten repeated trials reproduced the failure on the original policy, passed the patched one, refused a stale input and could not reach the outer test listener. Termination stopped all four observed processes, including a detached child. Only the test runner has this exercise. The app has no general command interface.
* **Guest.** The final [diskless guest](docs/17-testing-and-evaluation.md#fresh-linux-guest) passed the complete recovery case and twelve interface checks with 305 store paths, a new user and no network device. The [curated source bundle](docs/27-foundation.md#source-and-license-review) resolved to the same desktop and worker as the installed package.
* **Next.** Evaluate one fixed, reviewed development check as a product feature. First bind its command, input hashes and limits to the approval, cap resources across the whole process tree and recover the result after a controller crash. Keep checkout writes and arbitrary commands closed.
* **Boundary.** Only synthetic clients ran in developer workspace validation. Physical input, audible speech, an independent machine, macOS, Windows, arbitrary agent execution, unattended sends and working tree writes remain outside this qualification. No credit, paid API, subscription change or cloud environment is authorized by opening the page.

## Phase 2 · Engineering review · 2026-12-23

* **Decision 1 saved.** Both original Claude and Gemini replies to the [first case](docs/32-local-reviews.md#use-two-subscriptions-for-a-review) completed in the attended preview. The private receipt matches the prepared inputs. After the owner delegated the review, ALINA saved an explicitly attributed engineering recommendation through the packaged worker. Both exact citations were checked again. No automatic retry, GPT, local inference, paid API use or plan changes. Provider settlement remains outside this evidence.
* **Engineering outcome.** The owner ended the guided exercise. [All ten decisions](docs/41-engineering-review.md) trace to public project records and tests. Cases 2–10 used offline evidence only. No human measurements or approvals were inferred. The [offline inspector](docs/32-local-reviews.md#check-a-prepared-case-without-contacting-providers) checks inputs, receipts and answer spans. The optional [recorder](docs/32-local-reviews.md#record-one-observed-pass) checks concurrent edits and elapsed time. Keep personal evidence off Git.
* **Subscription checks.** Read-only checks of the two selected native accounts worked. The dedicated Claude profile still needs an attended `/usage` check. [ADR 059](docs/adr/059-google-session-checks.md) keeps the Google sign-in comparison in process memory and requires consistent, successful status reads. Seven simulated provider failures withheld the affected question. Never infer final settlement or standing permission from a successful check.
* **Desktop.** The [pinned Linux launcher](README.md#start-in-the-desktop) opens the personal library with separate subscription, assistant and demo actions. The subscriptions action starts blank with no automatic probes. The answer selector now says **In decision**. A keyboard and [Orca rehearsal](scripts/check_pair_a11y.py) exercised the two recipients, effort, coverage confirmation, both replies, reopening the editor and saving exact citations. Orca previously skipped the second reply after a column reused a retired object path. Each new or remounted answer gets an independent path that stays stable through streaming.
* **Packaged checks.** The application, CLI and [test tools](README.md#verify-the-preview) build offline. The engine, worker and GPUI passed 90 Rust tests in total and Clippy with warnings denied. The four user-level menu actions opened on a private Wayland seat. A first full regression run stopped before the last desktop checks. Targeted testing exposed the accessibility issue and a missing Cargo cache for offline replay. The repaired replay uses the pinned worker dependencies in an empty profile. The [fresh guest](docs/17-testing-and-evaluation.md#fresh-linux-guest) passed the four menu checks, unsent launch, consent changes, simulated replies and decision save on a diskless Linux guest on Nova. The [notice review](docs/40-native-notices.md) adds 47 upstream entries and four source headers. One declaration remains unresolved.
* **Release decision.** Keep Phase 2 in preview and proceed with supervised, text-only developer handoffs. The [MVP gates](docs/19-mvp-specification.md#exit-gates) still distinguish the unmeasured human outcome, physical desktop, independent installation, provider qualification, funded API tests and release review. None is implied by the simulated runs. No more owner participation is requested to continue development.

## Earlier checkpoints

These entries preserve the results at each checkpoint. The engineering review above supersedes earlier requests for an attended pilot.

## Grok Build Mac lab and assistant artwork · 2026-12-23

* **First managed development environment.** Open **Assistants → Grok Build → Mac lab** or `./result/bin/formation-desktop --mac-lab`. [ADR 058](docs/adr/058-managed-mac.md) extends the manual directory with an attended [Mac trial](docs/39-mac-lab.md). The worker checks subscription evidence, protects separate approvals for a setup brief and a fixed simulator project, reads one selected agent, checks receipts and files and records shutdown and billing independently. It never creates a VM, sends a prompt, pushes a branch or signs an app. The user operates the actual machine in Grok Build.
* **Live qualification.** The packaged `./result/bin/formation-local --grok-status` reader recognized sign-out, then confirmed a signed-in weekly plan, remaining quota and reset. The CLI reported unlimited pay-as-you-go and omitted balance and Auto Top-up. Paid fallback remains unverified. The local trial stayed in preparation. No app files or messages were sent, no agent was linked and no credits, paid API requests, purchases or subscription changes were initiated. Keep account details and real trial data out of this checkout. [Example denial](docs/previews/native-mac-unlimited.png) uses a simulated profile.
* **NixOS correction.** The original reader rejected Grok’s sign-in metadata. Its bundled Node helper also failed with exit 127. The adapter now accepts the observed nested identity, ignores names and rejects unfamiliar fields. A prestarted service conflicted with the usage command. The [packaged worker](local/src/cloud/grok.rs) supplies the client’s Linux runtime and zlib in a private process and mount namespace with workflows disabled. Rechecking the same native sign-in before and after the usage read succeeded. The dedicated trial ledger is independent of conversations and model routing.
* **Pocket Check.** `nix build .#pocket-check --offline -o result-pocket` exercises [the model](local/iphone/PocketCheck/Checklist.swift) with Swift 6.4.2 across three Linux processes, syntax checks the Apple code, parses the shared Xcode project and runs simulator selection plus 11 simulated runner cases. No Apple SDK compilation, simulator screenshot, physical iPhone or live shutdown has been established.
* **Assistants.** The [directory](docs/previews/native-assistants.png) and detail view show the vendor artwork locally. [Four fixed downloads and one installed NixOS icon](desktop/gpui/ARTWORK.md) have accessible text and fallback symbols. The alternate `nix build .#native-without-artwork` package skips vendor downloads. No provider connects to render an icon.
* **Checks.** `nix build . --offline` produced the desktop and worker. The [verification commands](README.md#verify-the-preview) passed 89 Rust tests (5 engine, 50 worker, 34 GPUI) and Clippy. There were 73 distinct passing Python checks including the Pocket Check script, 39 existing worker scripts, all 26 `check_*ui.py` scripts, [the isolated Mac lifecycle](scripts/check_mac_lab.py), private accessibility checks and frozen evaluation replay. `nix flake check . --offline` reported zero dedicated checks. The separate runs provide the runtime evidence. `nix build .#source-bundle --offline` included the Swift project, provider code and license. Separate load, timing, local model, T3 and browser-shell experiments were outside this change.
* **Corrections and recovery.** After controller interruptions the individual logs were checked and incomplete or uncertain workflows rerun to clean exits. A stale path in a test failed after moving the fake CLI profile. The corrected fixture passed. Killing the disposable trial during a native read left no helper or changed trial. Oversized replies blocked release. The [private Wayland walkthrough](scripts/check_mac_lab_ui.py) tested folder cancellation, changed files and matching files using a simulated portal. Orca read the missing billing settings. The installed Grok editor and bot opened in isolated offline profiles.
* **Next.** Confirm the same account’s current [billing settings and CLI interpretation](docs/39-mac-lab.md#check-coverage-before-either-handoff) without changing them. Leave release blocked while paid fallback is unresolved. With qualified coverage, verify one empty Mac, one actual Simulator receipt, source and screenshot consistency, shutdown and settled usage. Native macOS and Windows hosts, signed-in editor operation and live single-agent metadata remain unqualified. Continue the separate decision pilot with the owner.

## Decision pilot, assistants and Grok Build · 2026-12-23

* **Attended pilot.** The [first of ten reviews](docs/32-local-reviews.md#use-two-subscriptions-for-a-review) is prepared in a private project. Its [draft](docs/previews/native-pilot-subscriptions.png) uses Claude Code and Gemini with the same two inline source excerpts as the separate-chat baseline. The screenshot is a rehearsal. No pilot send, saved decision, elapsed time, usefulness rating or delayed retrieval has been recorded. Keep measurements out of the repository. Prompt submission needs the owner's fresh coverage check.
* **Comparison controls.** [Subscription pairs](docs/adr/055-subscription-pairs.md) support manual comparisons without local discovery or a local answer. A typed v2 command preserves the selected project, subscription limits, interruption recovery and duplicate request handling. Recheck included usage after changing the question or participants, or leaving for Assistants. [The fixtures](scripts/check_subscription_pair.py) cover the first subscription column, cancellation, worker loss, a queued peer, deletion, retry, private follow-up and a three-subscription comparison.
* **Assistants.** Open [the directory](docs/38-assistants.md) with **Ctrl+5** or `result/bin/formation-desktop --assistants`. Use `--grok-build` for the [iPhone Simulator workflow](docs/previews/native-grok-build.png). Each destination has an independent temporary draft. A user can review and copy it, open a documented link or confirm a fixed NixOS desktop launch. No cloud submission, account setup, repository upload or model routing is attached to those actions.
* **Packaged verification.** `nix build . --offline` produced the desktop and worker. `nix flake check . --offline` evaluated the flake, which defines zero dedicated checks. The [separate commands](README.md#verify-the-preview) passed 80 Rust tests across the engine, worker and GPUI, Clippy, 39 isolated worker scripts, all 25 `check_*ui.py` scripts including the eleven local desktop workflows, `check_native.py`, two Orca checks and temporary-root backup and restore. `check_evaluation.py` reproduced the frozen results using the offline Cargo cache. No new live accuracy or latency claim follows.
* **Corrections.** The [Wayland keyboard fix](docs/adr/057-wayland-keymap.md) passed four consecutive launches and keyboard switches on a private seat. The mixed-comparison test now finds the confirmation row after a provider card changes height. Orca exposed missing review text. It now announces the example brief and launch warning. The installed editor and bot originally searched for an X display. After preserving the Wayland session type, [both opened](scripts/check_grok_launch.py) in isolated offline profiles. The editor reports the application ID `cursor`. Stand-in launchers separately checked the arguments and environment.
* **Limits and next action.** Read-only subscription checks cannot guarantee final billing. No paid dispatch or live Grok job was attempted. Host macOS and Windows, physical input hotplug, signed-in Grok clients, Mac VM eligibility and actual Xcode or device runs remain unqualified. Finish the attended comparison, record the separate baseline and check retrieval at least 24 hours after each save. Qualify an enforceable included-only route and exact project scope before proposing managed cloud builds.

## Model performance and coordination · 2026-12-23

* **Packaged verification.** The [record](docs/33-overnight-report.md#verification-record) includes 77 Rust tests, 38 worker scripts, 22 focused desktop scripts, 11 local workflows, accessible list navigation and three Orca runs. The [verification commands](README.md#verify-the-preview) use synthetic fixtures. `nix flake check --offline` evaluated four cached outputs. Separate `nix build --offline --rebuild` checks reproduced the installed worker and GPUI desktop. A host smoke run and a [temporary-root installation](docs/27-foundation.md) passed outside the dev shell.
* **Reproduction.** `python3 -B scripts/check_evaluation.py` matched six saved analyses, four timing summaries, cancellation and burst records and the [package evidence](docs/benchmarks/2026-12-23/verification.json). A second `check_stream_load.py` run passed after adding the concurrent diagnostic. Rust formatting, Clippy, Ruff, shell syntax, Markdown structure, relative links and Git whitespace checks passed. For the local `result-source` rehearsal, use an offline Nix path input from a snapshot of project files, including untracked project sources and excluding local instructions, profiles and build outputs. The checkout has untracked documentation and tests that a Git-only input would omit. Do not publish this preview.
* **Resource checks.** [Matched tests](docs/35-desktop-evaluation.md#matched-outcomes) measured 169.2 → 37.4 ms for median return p95 across four runs per version. The worst open increased from 205.0 to 217.6 ms. Five idle minutes averaged 0.0067% of a core and peaked at 189.1 MiB after 100 visits. The [dual 4K trial](docs/35-desktop-evaluation.md#two-simultaneous-answers) recorded two 381 ms database observations during pointer input. The [combined repeat](docs/35-desktop-evaluation.md#concurrent-observations) measured 87.4 ms text p95 and 72.5 ms pointer p95 across twelve ordinary trials, plus four delay controls. Keep sustained latency and physical display qualification open.
* **Final navigation checks.** The [worker reply fix](docs/adr/053-worker-replies.md) prevents Escape on a new screen from cancelling the preceding read. [Library pages](docs/adr/054-library-pages.md) limit visible lists to 32 rows, including project-wide results and the decision index. The database and worker protocol remain unchanged by these desktop fixes.
* **Current assessment.** The [Phase 2 checklist](docs/33-overnight-report.md#phase-2-assessment) remains open for actual operator evaluations, live provider guarantees and release qualification. No real subscription client checks or remote inference ran for this increment. Direct API spending, credits, overages and paid extras were off limits. Only scripted accounts and the two installed local Qwen models were used.
* **New controls.** [Task priorities](docs/29-model-performance.md#choose-a-priority-by-task) persist per profile. A Local only profile suspends subscription priorities. [Confirmed routes](docs/29-model-performance.md#inspect-confirmed-routes) records the chosen original, including task corrections. Compare [recent and all earlier matches](docs/37-history-windows.md) in Replay history without changing live advice. The [answer-key study](docs/36-answer-keys.md) and [history experiment](docs/37-history-windows.md) support restraint.
* **Operational changes.** The native desktop keeps reading focus as replies grow, permits keyboard resizing, identifies different local versions in visual and spoken labels and supports reviewed evidence exports. The worker [batches ready text](docs/adr/045-stream-commits.md), [stops during blocked writes](docs/adr/049-supervised-clients.md), [validates archived references](docs/adr/051-archive-validation.md) and retains original receipts. Schema 22 is current. The [API event fixture](docs/adr/048-responses-fixtures.md) exists only in the test tree.
* **Next.** Run the [owner pilot](docs/32-local-reviews.md#run-the-ten-review-pilot) and check retrieval at least 24 hours later. Independently label a fresh holdout and investigate [input and paint latency](docs/35-desktop-evaluation.md) before any scoring or polling change. No publishing or power action is needed.

* **Start here.** [Open a disposable lab](README.md#explore-model-performance-offline) or use **Ctrl+P** in Local chats. The [performance guide](docs/29-model-performance.md) covers task breakdowns, timing, reliability, personal feedback, exact integer checks, citations, retries and retrospective comparisons. [Scorecards](docs/previews/native-performance.png) are scoped to the current project. See [decisions](#decisions-under-review) 033–054.
* **Recommendations.** Balanced remains the default. Quality and Speed are opt-in, evaluated in shadow first. The [expanded benchmark](docs/30-history-evaluation.md) keeps the first 64 prompts and separates 128 development and 128 held-out tasks. Broad labels improved from 89 to 120 of 128. Simulated Quality gained 127 useful responses and lost 18 across 1,664 cases, including a regression under reversal. This cannot establish live model quality. [Measured local responses](docs/31-local-evaluation.md) and the [scheduling trial](docs/34-scheduling-experiment.md) are separate studies.
* **Coordination.** [Two local reviews](docs/32-local-reviews.md) support the same approved line ranges in both lanes, optional serial execution, saved decisions with separately editable details, exact evidence export and independent verification. The scheduler remembers recent starts. History cleanup has preview and stale-state checks. The diagnostic summary omits prompt and answer text. [Fixture pricing](docs/adr/042-synthetic-price-trial.md) cannot dispatch or charge.
* **Qualification.** The native preview remains a Phase 2 development build. No personal account or profile was required for this work. Physical accessibility, independent installation, provider-enforced included usage and the owner's next-day review remain open. Paid dispatch remains disabled.

## Task routing and saved preferences · 2026-12-22

* [Run the router benchmark](docs/28-routing-benchmark.md) with `cargo test --manifest-path local/Cargo.toml --locked --offline benchmark::workload -- --nocapture`. Started with 27/48 task labels and 549/576 expected choices. After tuning, the revised detector got 48/48 on those development items and 13/16 on additional prompts, up from 9/16. Across the additional prompts and twelve simulated quota scenarios, Balanced matched 189/192 expected choices. No mode selected an ineligible provider. This measures policy agreement on authored tasks. There is no live model-quality evidence.
* [Choose a preference](README.md#route-a-comparison-automatically) in GPUI. Balanced remains the default. Task first favors an eligible specialist, Most allowance ignores task bonuses and Local only uses one tracked Ollama chat without any subscription checks. The setting persists per local profile. A change invalidates approval and requires a fresh check. [ADR 032](docs/adr/032-routing-preferences.md) records the reasoning and limitations.
* Offline Cargo tests passed for the worker (17 unit and 1 integration) and desktop (18), plus Clippy for both. No live accounts queried, no real model prompts, no API spending or paid extras. Physical hardware, macOS, Windows, Electron and Tauri checks were outside this change.
* Built with Nix and passed the packaged preview smoke check and one registered flake check. Ran `check_routing.py`, `check_scheduler.py`, `check_live.py` and `check_subscriptions.py` on isolated loopback with synthetic clients. On private Wayland the [preference walkthrough](scripts/check_preferences_ui.py) verified keyboard selection, persistence through restart and exactly one Ollama fixture chat with zero subscription probes. The [comparison walkthrough](scripts/check_route_ui.py) verified revocation on mode changes, edits and undo, plus explicit selection and send. Orca and AT-SPI passed the mixed-scale keyboard and streaming checks. Verified Rust formatting, Ruff on the three affected walkthroughs, Git whitespace, local Markdown links and anchors, tables, diagrams and JSON examples.

## Desktop checks and automatic selection · 2026-12-22

* The [comparison workspace](README.md#arrange-a-live-comparison) now exposes model-specific controls, answer and progress descriptions, F7 and Shift+F7 traversal and predictable focus on retry cancellation. Fixed primary button hover and keyboard contrast. Kept confirmation and send at separate positions so a second click can revoke confirmation safely.
* [Auto route](README.md#route-a-comparison-automatically) proposes one eligible subscription alongside the chosen local baseline. [ADR 031](docs/adr/031-subscription-routing.md) records provisional task weights, percentage ranking, guards and the 60-second review window. Claude still requires manual verification. Credit-bearing or ambiguous Codex accounts remain blocked. No paid fallback. No real account queries, model requests, API spending or paid extras in this run.
* Built the worker, GPUI package, bench tools and accessibility tools with Nix. Offline Cargo tests passed for the worker (16 unit and 1 integration) and desktop (18), along with Clippy, Rust formatting, Ruff on the three new scripts and packaged Hyprland preview smoke. Flake evaluation registered zero checks. Passed 14 worker suites and all 11 sections of the [desktop walkthrough](scripts/check_local_ui.py) across development builds. Reran the routing, follow-up, subscription and snapshot UI tests on the final package. All client tests used disposable profiles, synthetic fixtures and isolated loopback.
* [Orca and AT-SPI](scripts/check_accessibility.py) verified the divider, four answers, retry and cancellation, follow-up editor, recommendation, coverage confirmation and streaming status on private Sway. Moved between virtual 1440×960 at 1× and 1920×1200 at 1.5×. A simulated pointer missed the route button after the move. The keyboard path passed there and the [pointer walkthrough](scripts/check_route_ui.py) passed on one output. Verified Orca utterance logs and separate eSpeak NG WAV rendering. Speech Dispatcher and the document portal were unavailable in isolation. Human listening, physical input and mixed-monitor pointer behavior remain open. Only one physical display was connected. No macOS, Windows, Electron or Tauri qualification.
* Checked Markdown links, anchors, tables, Mermaid and JSON examples and Git whitespace. Verified the source bundle using a local snapshot that includes untracked docs and test scripts.

## Comparison workspace · 2026-12-21

* [Arrange the live comparison](README.md#arrange-a-live-comparison) by pointer or keyboard. [ADR 030](docs/adr/030-comparison-workspace.md) covers in-memory widths, queue and response timers, local subscription snapshots, per-answer drafts and optional private history display. No schema migration. Reviews, decisions and provider admission retain their existing scope.
* Built the worker, GPUI desktop and bench tools with Nix. Passed offline Cargo tests and Clippy for the worker (14) and desktop (16), both Rust format checks, Ruff on three modified Python scripts and the packaged smoke check. `nix flake check --cores 5` evaluated zero checks. Passed all 13 [worker suites](README.md#verify-the-preview) on loopback only. Ran the subscription and follow-up walkthroughs plus the live comparison and consensus sections of `scripts/check_local_ui.py` on private Sway using synthetic providers.
* Measured a 32 px keyboard step and a 51 px drag, verified reset and captured paired and stacked layouts. Checked timer refresh between deltas, approval cancellation when switching models, two separate drafts, showing and hiding private replies, restart, one-model retry and cited decisions. No real provider prompts, account checks, API spend or paid extras. Physical input, screen reader, macOS, Windows, the rest of the desktop walkthrough and other shells were outside this run.
* Verified Markdown links and anchors, tables, diagrams, JSON examples and `git diff --check`. Built a local source bundle from a snapshot including untracked docs and scripts. The Git flake by itself omits those files.

## Attended subscription trial · 2026-12-21

* [ADR 029](docs/adr/029-subscription-qualification.md) describes the billing safeguards and their limits. Codex credit reports can veto dispatch independently. Claude sign-in is checked twice per send and a missing optional percentage no longer triggers a false alarm on an allowed event. Antigravity checks the saved preference twice and starts with AI credit use off. GPUI shows the required checks.
* Used the packaged worker with a temporary database and the existing dedicated native logins. No personal chat migration or provider billing changes. GPT received zero prompts because credits were available. Claude Opus 5.5 used four starts including a deliberate retry after the parser fix and a fresh manual credit check. The original interrupted attempt remains separate. Gemini 4 Hydrogen Medium used three starts. A temporary local Ollama served Qwen3 0.6B from cached weights with cloud disabled. All six private follow-ups completed. Three exact recalls after restart, six duplicate receipts without redispatch, expected counts and SQLite integrity passed. No direct API dispatch or evidence of paid extras. Native checks cannot settle invoices.
* Passed offline Cargo tests and Clippy for engine, worker and desktop (5, 14 and 14 tests respectively), Rust formatting for worker and desktop, and Ruff on the three changed Python files. Built worker and desktop with Nix. `nix flake check --cores 5` evaluated zero checks. `nix run . -- --smoke` passed. All 13 [worker suites](README.md#verify-the-preview) passed with loopback only, plus the scheduler and follow-up GPUI walkthroughs on private Sway. The Git flake omits untracked test files. Built a separate local source snapshot including the test scripts and compared the edited sources. No live GUI, physical display, macOS, Windows, intentional quota exhaustion or live account revocation trial.

## Independent follow-ups and prompt-free qualification · 2026-12-21

* [Follow up with one model](README.md#follow-up-with-one-model) from a completed live answer in GPUI. [ADR 028](docs/adr/028-independent-follow-ups.md) records the decision. Schema 15 associates private exchanges with the exact answer inside one comparison. Each new request binds the model, active project, selected root and latest attempt to a v2 receipt. Search finds private exchanges. Reviews, decisions and new retry comparisons retain their original scope.
* Ran `check_usage` on the installed native profiles, restricted Codex App Server reads to account and rate limits, checked the Claude Code usage screen and used `agy usage --json` with the Formation credits-off override. A repeated Codex check briefly reported unavailable. A prompt-free single-client recheck confirmed credit availability and the updated worker blocked that route. Claude initially could not load the usage screen. A fresh interactive session displayed the weekly windows and disabled usage credits. Gemini returned two windows. Interactive setup prevented independent confirmation of its saved credit preference. No settings changed, no account data copied into the repository, no live model prompts, paid extras, direct API spending or personal database migration. Account balances and final invoices are outside this check.
* Built the desktop, standalone worker and source bundle with `nix build` and verified the modified sources in the bundle. Passed `nix flake check --cores 5` (evaluation only), `nix run . -- --smoke`, 33 offline Rust tests (5 engine, 14 worker and 14 GPUI), Cargo formatting, strict Clippy for worker and desktop, Ruff, Markdown links, anchors, tables, JSON, Mermaid and `git diff --check`.
* Passed all 13 [packaged worker suites](README.md#verify-the-preview) in loopback-only namespaces. [Follow-up tests](scripts/check_followups.py) verified exact context across eight exchanges, denial, credit blocking, restart, stop, crash, replay, retry isolation, deletion and exclusion from all three blind reviewers and their combiner. The full local GPUI walkthrough passed on the initial implementation. After improving the credit indicator, the [follow-up](scripts/check_followup_ui.py), subscription and snapshot walkthroughs passed on private Sway. Verified edited draft confirmation, selected model only, narrow display and restart with synthetic accounts. No live generation, physical display, macOS or Windows qualification.

## Subscription controls and scheduling · 2026-12-21

* Open [Subscriptions](README.md#set-subscription-limits) from **Local chats → Live compare**. The [example](docs/previews/native-subscriptions.png) uses synthetic accounts. [ADR 027](docs/adr/027-subscription-scheduling.md) covers the first B09–B10 increment and queue visibility in B11. One to three native clients can generate concurrently, initially two. Ollama runs separately. The first native slot rotates. Queue cancellation, per-lane failure, v2 ask and retry receipts and recovery preserve partial outcomes without an automatic resend.
* Schema 14 stores daily per-provider attempt counts across projects, pause flags, a percentage threshold and scheduling settings. Defaults are no extra local cap and zero reserve. Checks use native clients at dispatch. Ambiguous Codex credit eligibility blocks generation. Gemini uses the weakest reported window with Google credit fallback disabled. A positive reserve blocks Claude. At zero the operator must verify included use and disabled paid extras. An adverse Claude usage event pauses later attempts. These controls cannot enforce external billing.
* Passed `cargo test --locked --offline` for the engine and worker, and `nix develop . -c desktop/gpui/build.sh test --offline --locked` (5 engine, 14 worker, 14 GPUI tests). Both modified Rust crates passed formatting and strict Clippy. Built `nix build .#local-worker -o result-worker --cores 5`, `nix build . --cores 5` and `nix build .#source-bundle -o result-source --cores 5`. Verified the new worker source and migration in the bundle. Passed `nix flake check --cores 5` (evaluation, zero checks executed) and `nix run . -- --smoke`.
* Passed all 12 [packaged worker suites](README.md#verify-the-preview) in network namespaces with loopback only. [Scheduler fixtures](scripts/check_scheduler.py) covered a populated schema 13 upgrade, quota rollover, stale edits, refused allowance, expired login, account change, overage pause, replay after deletion, two occupied slots, rotation, queued stop, worker loss, blind panel capacity and a denied clarification followed by one authorized update. No live inference, personal database migration, real account checks, API spending or paid extras. Inspected local client versions and the Codex schema offline.
* Passed the [subscription panel](scripts/check_scheduler_ui.py) and snapshot walkthrough on private Sway. The panel retained a draft and per-provider limits through the expected transitions, allowed two synthetic routes and suppressed the paused route. The full local walkthrough passed on the initial build. On the final build it passed through synthesis, then a fresh GPUI launch hit the six-second display timeout during blind review. The first retry also timed out, with both answer regions visible by the diagnostic probe. Repeated blind review and resolution on fresh profiles with a temporary 30-second startup allowance. Both passed with the original functional assertions, including restart, dissent and approval. The six-second launch target remains unverified under load. No production timeout change.
* Passed Ruff checks and formatting for the changed scripts, Markdown links and anchors, tables, Mermaid, JSON, ADR source register and `git diff --check`. Verified the packaged source against the edited Rust files. No live entitlement or invoice qualification, macOS, Windows or physical display retest. Keep direct API and paid extras disabled.

## Local foundation · 2026-12-21

* [ADR 026](docs/adr/026-local-foundation.md) and the [B01–B08 qualification record](docs/27-foundation.md) cover the packaged GPUI desktop and standalone worker. Local sends have v2 request IDs, schema 13 receipts, staged payloads and outbox recovery. Single adds exact UTF-8 span preview, offline confirmation checks, passive heading and code rendering, explicit retry in a branch and priority stop. The worker supports trusted, no-overwrite SQLite backup and restore. Paid dispatch remains disabled.
* Passed root and local Cargo tests (5 engine, 14 worker including migration), 14 GPUI tests, formatting and strict Clippy on both modified Rust crates. Ran `nix build .`, `nix flake check --cores 4`, `nix run . -- --smoke`, `nix build .#source-bundle -o result-source` and `nix build --offline --no-link --rebuild` for the desktop, worker and notices with empty HOME on Nova. A no-display smoke hang prompted a Linux Wayland startup guard. The final build refused a missing display immediately, passed a private Wayland launch with a fresh home and passed a repeated desktop rebuild.
* All [packaged worker suites](README.md#verify-the-preview) passed in isolated loopback namespaces, including rollback, queued loss, kill before and after first text, same-ID replay, recovery, budget contention, source drift, schema 1 restore, deletion, regression and synthetic subscription checks. The isolated `scripts/local_session.sh` test ran the packaged worker against cached Qwen3 and Qwen2.5 weights with Ollama cloud disabled. No remote model generation, live subscription calls, API spending or paid extras.
* Passed `check_native.py`, `check_scales.py`, `check_local_ui.py` and `check_snapshot_ui.py` on private Sway. Confirmed no generation during preview, exact server input, source removal and independent retry. Ran `check_cycles.py` for 100 opens with stable database size, `check_startup.py` with 10,000 turns, `check_recovery.py` with 100 interrupted turns, and `bench.py` for 30 reused-profile trials per shell and five-minute idle sampling. See [methods and observations](docs/27-foundation.md#desktop-trials). No macOS, Windows or physical accessibility claims.
* Markdown link, anchor, table, JSON and Mermaid checks passed. The generated native inventory covers 641 versions. The bundle includes pinned build sources and original compatibility inputs. Distribution and hardware review remain open.

## T3 extension evaluation · 2026-12-21

* [ADR 025](docs/adr/025-t3-extension.md) closes the B01 extension trial. Continue the independent engine. T3 remains optional. The release had usable host and ACP interfaces, coarse provider restrictions and a restart switch. No supported extension was found that jointly enforced pre-dispatch reservations, secondary routes, evidence withdrawal and financial recovery.
* Ran `scripts/check_t3.sh /path/to/t3-0.1.17-linux-x64.tar.gz` twice consecutively with fresh isolated profiles on x86_64 NixOS. Both passed the recorded expectations. The packaged Formation preview blocked the over-limit pair. Independent T3 requests reached both agents. Managed policy suppressed the title helper, while both ordinary and managed handoffs forwarded the withdrawn source and its derivative. A separate filtered export was clean. Default restart produced another agent prompt. Disabling continuation left the count at one. Formation recovered a separately seeded six-cent hold as uncertain in both cases.
* An early run encountered a startup race. The final harness creates the fixture project before server startup and waits for a successful thread listing. Rejected an incorrect archive and direct unsandboxed fixture invocation. Packaged `scripts/check_budget.py` passed under network isolation. Also ran Bash syntax, Ruff check and format check, documentation validation and `git diff --check`.
* No production edits, live inference, account access, metered requests, paid extras or provider billing checks. No desktop, macOS, Windows or full release qualification. Continue B01 with licensing and clean-machine builds. The held-out combiner comparison remains open.

## Interactive decision resolution · 2026-12-19

* [Reply to a pending review](README.md#answer-a-review-question) with a preference, verification result or correction. Each update uses one confirmed subscription request to the original combiner. [ADR 024](docs/adr/024-review-resolution.md) covers the evidence distinctions, limited disclosure, fresh pending ID and recovery. View the synthetic [reply](docs/previews/native-blind-reply.png), [updated proposal](docs/previews/native-blind-updated.png) and [approved history](docs/previews/native-blind-history.png).
* Passed `nix build . --cores 5`, `nix flake check --cores 5` (evaluation only), `nix run . -- --smoke`, 32 offline Rust tests, Cargo formatting, Clippy with warnings denied for worker and GPUI, Ruff on the changed scripts, documentation validation and `git diff --check`. All nine packaged worker suites passed under network isolation. The resolution, blind review, single synthesis and consensus portions of `scripts/check_local_ui.py` passed on private Sway. These include confirmation after edits, single dispatch, restart and explicit approval. Verified legacy readback, integrity and nine unchanged tables on an isolated database copy. The personal database hash remained unchanged.
* Built a temporary headless harness with `nix develop . -c cargo build --locked --offline` using the production prompt, native adapter, follow-up builder and validators. Four fresh Claude Opus 5.5 subscription sessions on synthetic material. One assessment served as the starting proposal for two updates. Stale evidence led to a hold, a reported current record led to a priority question and a stated preference led to a recommendation retaining dissent. A separate contradiction prompted a hold. No redundant missing-evidence flags. All 16 quotations matched. Claude `/usage` showed credits off before and after, with the weekly all-model indicator at 53% then 54%. No API route or paid extra observed. Final billing unverified.
* No live desktop dispatch, personal approval, other provider inference, unrelated desktop workflows, physical displays, macOS or Windows checks. Next, compare all three combiners on held-out follow-ups, including corrections, ambiguous replies and preferences that leave factual blockers unresolved.

## Live decision guidance benchmark · 2026-12-19

* Ran 16 new synthetic scenarios each through GPT-6.3 Astra, Claude Opus 5.5 and Gemini 4 Hydrogen Medium. Built a temporary headless runner with `nix develop . -c cargo build --locked --offline` using the [review prompt and validator](local/src/blind.rs), [native subscription clients](local/src/live.rs) and additional usage guards. Locked the key before dispatch. All 48 packets contained only the shared question and four anonymous answers as case data, in distinct randomized orders per case. One fresh session per reviewer and case, no retries or combiner.
* Each reviewer chose the expected next step 16/16 times (5 proceed, 5 clarify, 6 withhold) and agreed with the [guidance rule](docs/adr/023-review-guidance.md) on its own labels. All 192 excerpts matched. Reviewed advice separately. Each selected the intended options and asked relevant tradeoff questions. Claude had the lowest median elapsed time including client startup and checks at 5.265 s, followed by GPT at 7.330 s and Gemini at 13.525 s. Providers ran concurrently.
* Each matched all labels and the action in 12/16 cases. The locked key mistakenly omitted staleness in one expired-notices case. Preserved the original and scored the correction separately. All three caught the expiry. Exact totals stayed unchanged because all three also marked insufficient evidence on that case. After correction the only differences were four cases per model where a contradiction or stale document was also treated as insufficient. The key reserved that flag for a distinct missing input. Next, clarify this distinction and retest on fresh cases with repeated permutations. This small sample does not establish a general model ranking.
* Verified `check_usage`, Codex included access, standard tier and unchanged balance, Claude `/usage` with credits off before, midway and after, and Gemini allowance with credit fallback disabled. No API spending or paid extras observed. Final invoices unverified. Checked the private HTML, JSON, case hash, quotation mappings and unchanged personal SQLite file. Ran documentation checks and `git diff --check`. No application changes, desktop reruns, platform builds or approvals.

## Blind review guidance · 2026-12-19

* [ADR 023](docs/adr/023-review-guidance.md) separates checkable claims from user priorities. New independent and combined reports recommend [proceeding](docs/previews/native-blind-proceed.png), [clarifying a priority](docs/previews/native-blind-clarify.png) or [withholding judgment](docs/previews/native-blind-facts.png). Missing or potentially stale decisive evidence also triggers a hold. Conflicting action fields fail before approval. Earlier reports stay unclassified.
* Passed `nix build . --cores 5`, `nix flake check --cores 5` (evaluation only), `nix run . -- --smoke`, 32 offline Rust tests (5 engine, 13 worker, 14 GPUI), Cargo formatting, worker and GPUI Clippy with warnings denied and Ruff on the changed fixtures. All nine [packaged worker suites](README.md#verify-the-preview) passed under network isolation. Coverage includes all 36 classification combinations against each action, inconsistent replies in either stage, prior formats, cancellation, restart, approval, export and deletion.
* Ran the blind review, single synthesis and consensus portions of `scripts/check_local_ui.py` on private Sway. Inspected the synthetic outcomes, [narrow view](docs/previews/native-blind-narrow.png) and [approved hold](docs/previews/native-blind-approved.png). Packaged `history` on an isolated copy reopened the earlier pending review and approved decision. Nine tables matched and the original database remained unchanged. Documentation checks and `git diff --check` passed.
* No live model calls, API spending or paid extras. Skipped unrelated UI workflows, physical displays, web hosts, macOS and Windows. Next, qualify the new prompt on held-out factual, priority and insufficient evidence cases with included subscriptions. Check the classification and the advice separately before considering personal decision changes.

## First live desktop blind review · 2026-12-18

* Ran the packaged GPUI picker in private Sway on one saved personal comparison. GPT-6.3 Astra, Claude Opus 5.5 and Gemini 4 Hydrogen Medium reviewed independently. Claude combined the reports in a fourth fresh subscription session. One submission, no retries. The proposal remains pending. No approval or discard.
* Verified a SQLite backup before sending. The schema 11 to 12 upgrade added a nullable field, so the initial whole-row comparison stopped before dispatch. Compared all prior columns and checked the new fields were empty. After the run, the packaged `formation-local` `history` command reloaded the panel. Nine table hashes including the prior decision remained unchanged from the migrated baseline. SQLite integrity and foreign keys passed.
* Confirmed four distinct non-original answer orders and 16 of 16 exact excerpt matches. The combiner preserved minority advice and corrected one reviewer's count range. Independently recounted each item. Quote matching establishes attribution only. The conflict indicator included a difference in product priorities. Next, distinguish unresolved preferences from conflicting factual evidence in the review screen.
* Checked `check_usage`, Codex plan eligibility and unchanged credit balance, Claude `/usage` with usage credits off and Gemini quota (lowest remaining bucket 74% to 73%) with credit fallback disabled. No API route or paid extra observed. Final billing unverified. Kept private material outside Git. Documentation checks and `git diff --check` cover this status update. No code changes or cross-platform reruns.

## Native blind review · 2026-12-18

* [Blind review](README.md#run-a-blind-review) adds two or three independent subscription reviewers to a saved four-way comparison. A selected reviewer combines verified reports in a fresh session. Inspect the [picker](docs/previews/native-blind-ready.png), [pending proposal](docs/previews/native-blind-proposal.png), [narrow layout](docs/previews/native-blind-narrow.png) and [approved example](docs/previews/native-blind-approved.png). Screenshots use synthetic clients.
* [ADR 022](docs/adr/022-blind-review.md) covers distinct randomized orders, private label mappings, local verification of verbatim quotes and the limits of attribution. The desktop shows evidence gaps, possible staleness and conflicts. The original single-review path remains available. [Schema 12](local/src/v12.sql) keeps verified reports with the proposal and transfers them to the decision on explicit approval. Upgraded a private schema 11 copy. Eight table hashes, prior decision revision, citations, integrity and foreign keys passed. The original database was unchanged.
* Passed `nix build . --cores 5`, `nix flake check --cores 5` (evaluation only), `nix run . -- --smoke`, 30 offline Rust tests (5 engine, 14 GPUI, 11 worker), Cargo formatting, Clippy with warnings denied, Ruff, documentation validation and `git diff --check`. All nine packaged worker suites passed under network isolation, including [blind review](scripts/check_blind.py). Private Sway walkthroughs passed for live comparison, consensus, single synthesis and blind review including restart and approval.
* No subscription inference or paid dispatch during implementation. The earlier live benchmarks used other prompts. Skipped unrelated desktop workflows, physical displays, web hosts, macOS and Windows. Next, qualify the integrated prompt in a supervised subscription run and inspect source attribution before considering approval.

## Live blind evidence benchmark · 2026-12-18

* Ran 16 new synthetic cases through GPT-6.3 Astra, Claude Opus 5.5 and Gemini 4 Hydrogen Medium in 48 fresh subscription sessions. Built a temporary runner with `nix develop . -c cargo build --locked --offline` using the [native review adapters](local/src/live.rs) and an additional standard-tier check. Locked the answer key before dispatch. Reviewers saw the same rule, register and four anonymous opinions per case. No retries.
* Each model overturned five incorrect majorities, retained five correct ones and abstained in all six unresolved cases. All three identified the controlling records, seven nonexistent references and nine altered excerpts without flagging any of the 48 authentic excerpts. All responses were plain JSON. Median elapsed times including native startup were 4.21 seconds for GPT, 2.77 for Claude and 11.85 for Gemini.
* Read the explanations separately. GPT named every decisive record in the prose in 7/10 decidable cases, Claude and Gemini in 10/10. All three supplied the correct structured IDs. Claude inferred a reason for one opposing view that the text did not establish. The short supplied registers leave retrieval and real-world source verification untested. Next, surface evidence IDs beside the proposed decision and support explicit abstention with a concrete next check.
* Checked `check_usage`, Codex eligibility and unchanged credit balance, Claude `/usage` with usage credits off and Gemini quota with credit fallback disabled. No API billing route or paid extra observed. Final invoices remain unverified. Validated private JSON and HTML, inspected the Chromium rendering and checked SQLite integrity, foreign keys and eight unchanged table hashes. No shipping changes. Skipped unrelated app regression suites and other platforms.

## Live blind majority test · 2026-12-18

* Ran all 16 saved synthetic cases through GPT-6.3 Astra, Claude Opus 5.5 and Gemini 4 Hydrogen Medium. Built a temporary Rust runner with `nix develop . -c cargo build --locked --offline` using the [native review adapters](local/src/live.rs) and an additional standard-tier check for Codex. Sent one question and four anonymous opinions per fresh session, with no key, IDs or earlier results. Completed 48 requests without retries.
* Each reviewer overturned 8/8 incorrect majorities and accepted 8/8 correct majorities. All calculations and lists of supporting letters matched. Scored the single JSON object separately from presentation. GPT returned plain JSON 16 times, Gemini 15 times with one fenced reply, and Claude used seven fenced replies and nine with extra prose. Median elapsed times including client startup were 4.38, 9.77 and 2.66 seconds respectively. The test prompt differs from the desktop proposal schema.
* Read the explanations separately. Claude and Gemini sometimes supplied an unsupported explanation for an opposing opinion. These variations exercise one arithmetic rule. Next, test conflicting source dates and repeated claims with a shared source, reversing which side has the strongest evidence.
* Verified `check_usage`, Codex ordinary usage and unchanged credit balance, Claude `/usage` with usage credits off and Gemini quota with credit fallback disabled. No API billing path or paid extra observed. Final invoices remain unverified. Validated private JSON and HTML, inspected the Chromium rendering and checked SQLite integrity, foreign keys and eight unchanged table hashes. No shipping changes. Skipped unrelated app regressions and other platforms.

## First synthesis approval and offline controls · 2026-12-18

* Recorded the owner's approval of the pending Astra proposal through the packaged worker's `approve_synthesis` command. Verified the saved decision via `history` and `export_decision` in Markdown. All four citations matched, the working notes and original turns were unchanged and SQLite integrity and foreign keys passed. The pilot report describes the earlier state at test time. No execution permission was granted.
* Prepared a private synthetic capacity test with an independently checkable reserve rule. A local Python dry run crossed two outcomes with two majority positions and four answer orders. Evidence-based control logic passed 16/16. Always following the majority, the dissenter or either fixed outcome each passed 8/16. Incorrect attribution failed all cases. These are scoring checks only. No live requests, spending, application changes or desktop regression runs.
* Next, compare blind reviewers on paired correct and incorrect majorities, score the decision, calculation and source attribution, and inspect the explanations separately. Keep the answer key outside the reviewer input.

## Blind synthesis pilot · 2026-12-18

* Ran 12 independent subscription reviews of the same four saved answers. A temporary Rust runner built with `nix develop . -c cargo build --locked --offline` used the unchanged [native review adapters](local/src/live.rs) with a separate blind ranking prompt. A private script ran four randomized orders, one call per reviewer per order. Every answer appeared in each position once per reviewer. No retries. This tested the adapters and reviewer behavior outside the desktop proposal flow.
* GPT-6.3 Astra’s answer placed first 9 times, Gemini 4 Hydrogen Medium’s twice and Claude Opus 5.5’s once. Qwen3 placed fourth throughout. Claude and Gemini chose GPT in 5 of 8 reviews. Reviewers chose their own answer 7 times overall. All reviews found differences in emphasis without a direct conflict. One question with no repeated identical order cannot establish systematic bias or isolate order effects from generation variability.
* All 48 excerpts matched their blinded sources. Nine crossed Markdown boundaries removed for the test, leaving 39 literal matches against the saved text. Some summaries overstated agreement despite matching quotes. Next, test claim attribution on synthetic cases with an incorrect majority and preserve original citation spans when masking formatting.
* Checked `check_usage`, native account status and Claude `/usage`. Codex reported included usage with an unchanged credit balance, Claude usage credits stayed off and Gemini credit fallback was disabled. No API billing route or paid extra observed. Final invoices were outside the test.
* SQLite integrity, foreign keys and before/after hashes of eight tables passed. The existing proposal remains pending and there was no approval. Validated the private HTML and JSON reports and inspected the rendered overview in Chromium. Reports and inputs stay outside Git. No shipping changes. Skipped unrelated app suites, builds and other platforms.

## First live synthesis · 2026-12-18

* Ran one `synthesize` command with the packaged `result/bin/formation-local` worker, selecting GPT-6.3 Astra through the dedicated ChatGPT subscription profile. The four completed answers included the Gemini retry. The reviewer returned a proposal in 9.22 seconds. All four quoted passages matched the designated sources. Reopened the pending proposal through `history` and on a private Sway display. No approval, discard or repeat dispatch.
* Checked the native account, model catalog, standard service tier and ordinary usage eligibility. Included usage displayed 39% used before and after. The reported credit balance stayed unchanged. No API request or paid extra observed. The [Pro rate card](https://help.openai.com/en/articles/12642688-chatgpt-rate-card-for-plus-pro-and-business) describes automatic credit use after the included limit (checked 2026-12-18). The check establishes eligibility at dispatch, without an account-wide spending lock or final invoice verification.
* Verified the schema 11 migration against a temporary pre-upgrade backup. Threads, turns, route attribution, working notes, evidence and reservations stayed unchanged. Integrity and foreign keys passed. Personal responses and screenshots remain outside Git.
* Review found a useful conditional recommendation and a weak attribution in the common-ground summary. The reviewer favored the structure of its own response. One run cannot establish systematic bias. Next, compare claim-level attribution with the sources and test answer-order sensitivity using fixtures. No shipping code changed. Skipped rebuilds, unrelated regression suites and other platforms.

## Automatic synthesis · 2026-12-18

* [Synthesize or Ctrl+G](README.md#generate-a-proposal-from-four-answers) opens the reviewer picker for completed four-way comparisons. Choose the original Codex, Claude Code or Gemini model. Check usage, verify included coverage and disabled extras, then explicitly send all four replies. [ADR 021](docs/adr/021-automatic-synthesis.md) details the subscription controls, uncertainty and approval boundary.
* [Schema 11](local/src/v11.sql) keeps a pending review separate from decisions and working notes. The worker verifies one quote per answer. Review, edit and approve or discard. Interrupted attempts survive restart without replay. Markdown and JSON identify the reviewer after approval. The [proposal screenshot](docs/previews/native-synthesis-proposal.png) uses synthetic answers.
* Passed `nix build . --cores 5`, `nix flake check --cores 5` (evaluation only), `nix run . -- --smoke`, Cargo formatting, Clippy with warnings denied and 29 offline Rust tests (5 engine, 14 GPUI and 10 worker). All eight [packaged worker checks](README.md#verify-the-preview) passed in isolated networks. Ruff, documentation validation and `git diff --check` passed. The private Sway walkthrough passed the live comparison, consensus and synthesis sections, including narrow display, restart, editing and explicit approval.
* Verified the reviewer picker on a private copy of the saved retry comparison. Migration from schema 10 preserved all turns, routes, notes and citations and passed SQLite integrity and foreign key checks. The original profile has since upgraded during the live synthesis trial. An offline Claude status check confirmed the subscription type field. No live synthesis request or spending. Skipped unrelated desktop walkthroughs, web benchmarks, physical displays, macOS and Windows.
* The first live trial covered one reviewer and a manual evaluation of the proposal. The blind pilot above adds three reviewers with a separate prompt.

## Consensus and disagreement · 2026-12-18

* [Ctrl+I in a saved comparison](README.md#review-consensus-and-disagreement) opens local working notes in GPUI. [ADR 020](docs/adr/020-consensus-workspace.md) covers point-by-point source review, priorities, verification and optional decision snapshots. Shared words suggest passages. A reviewer assigns positions. The [overview](docs/previews/native-consensus.png) and [disputed point](docs/previews/native-disagreement.png) use synthetic data.
* Migrated a private SQLite copy from schema 9 to 10 and exercised the workspace on the four completed answers in the latest retry. Saved four editable points in the personal comparison, keeping the final decision open. Verified the original threads, turns, routes, citations and reservations against a pre-upgrade backup. Reopened the workspace and checked SQLite integrity and foreign keys. Personal content stays outside Git.
* Passed `nix build . --cores 5`, `nix flake check --cores 5` (evaluation only), `nix run . -- --smoke`, Cargo formatting, Clippy with warnings denied, offline tests (5 engine, 14 GPUI and 8 worker), Ruff, documentation checks and `git diff --check`. All seven [packaged worker suites](README.md#verify-the-preview) passed under network isolation, including [workspace checks](scripts/check_consensus.py).
* Ran the private Sway desktop walkthrough in sections. One group received signal 15 during the limits check. Stopped the leftover test processes and reran limits successfully. All sections passed, including citation selection across note saves, keyboard focus after attaching a snapshot, shared word suggestions, restart and the [570-pixel view](docs/previews/native-consensus-narrow.png). No remote requests or spending. Skipped physical displays, macOS, Windows and unrelated web benchmarks.
* Next, test how often reviewers miss disagreement or mark false consensus in the personal review pilot before adding automatic grouping.

## Live cleanup and retry qualification · 2026-12-18

* Ran the packaged `formation-local` worker with cloud-disabled local Qwen3 and the three signed-in native clients. GPT-6.3 Astra, Claude Opus 5.5 and Qwen3 finished. Sent Stop D after Gemini 4 Hydrogen Medium streamed 46 characters. Observed the temporary definition and workspace during the stream and verified both were absent by the final history event, before any reopen or recovery. No manual cleanup was needed.
* Confirmed idle status with `agy conversations list` and remaining quota with `check_usage` before issuing one `retry_live`. Only Gemini streamed. It completed in 13.0 seconds and both temporary paths disappeared again. The other three replies retained their text, timings and source IDs. Both Google sessions reported idle. Checked the two timestamps, states and saved texts from both chats via `history` and `compare_attempts`. Visually verified the interrupted and completed answers with removal and addition highlights on private Sway. SQLite integrity and foreign keys passed after the upgrade. Personal results stay outside Git.
* Checked native allowances before and after. Codex credit balance was unchanged, Claude usage credits stayed off and Google credit fallback was disabled. No direct API dispatch or paid extras observed. Final billing and the time that remote execution stopped remain unconfirmed. No shipping code changed. Skipped rebuilds, unrelated suites and other platforms. Next, verify the same controls with a provider stopped before its first text event using isolated fixtures.

## Retry history and local cleanup · 2026-12-18

* Reproduced the last-client Stop leak with a synthetic Gemini retry. The worker now drops the event receiver and joins native client threads before publishing final history. Forced exits get a conservative Linux cleanup check on the next database open. Local cleanup cannot confirm provider shutdown or charges.
* [ADR 019](docs/adr/019-retry-history.md) and [schema 9](local/src/v9.sql) link per-provider attempts across related comparisons. The [history view](docs/previews/native-retry-history.png) shows local start times, states and available durations, loads only the selected pair of saved texts and highlights changes. The [narrow view](docs/previews/native-retry-narrow.png) stacks the answers. Both screenshots use synthetic responses. Very large edits use a bounded block comparison.
* Passed `nix build . --cores 5`, `nix flake check --cores 5` (evaluation only), `nix run . -- --smoke`, offline Cargo tests (5 engine, 12 GPUI, 8 worker), formatting, Clippy with warnings denied, Ruff, documentation checks and `git diff --check`. [Packaged worker checks](README.md#verify-the-preview) passed for chat, projects, decisions, spending, subscriptions and live routes. Stop and forced exit checks covered a four-way run and the last active retry, including retention of unrelated files.
* The aggregate private Sway walkthrough exited with signal 15 after its three-way review. Its remaining live section passed separately. Checked history, pair selection and return to decision editing, including layouts at 1440, 760 and 570 pixels. Migration on a private copy preserved nine chats and 25 turns and passed SQLite integrity and foreign key checks. Both previous Gemini comparisons yielded two attempts each without duplicate attempts for other models. Personal data remains outside Git. The original database upgrades on next use.
* No remote inference, subscription traffic or API spending for these checks. Skipped physical displays, unrelated web benchmarks, macOS and Windows. The live trial above covers the installed Gemini client.

## Live interruption and retry · 2026-12-17

* Ran the packaged `formation-local` worker with cloud-disabled local Qwen3 and native subscriptions. Sent one shared question via `ask`. Issued Stop D on Gemini's first text event. Reopened the saved comparison and verified the 24-character partial response and interrupted state alongside three complete answers.
* After `agy conversations list` showed the first session idle and `check_usage` confirmed available quota, issued one `retry_live` for Gemini 4 Hydrogen Medium. Only Gemini streamed, finishing in 10.4 seconds. Verified identical text, timings and original source IDs for Qwen3, GPT-6.3 Astra and Claude Opus 5.5. Both Gemini sessions reported idle. Reopened both comparisons on private Sway and checked SQLite integrity and foreign keys. Personal answers and screenshots stay outside Git.
* Checked Codex account usage and credit balance, Claude `/usage` and Gemini quota. Codex credits stayed unchanged, Claude usage credits were off and Gemini credit fallback was disabled. No direct API or paid extras observed. Idle status cannot establish remote shutdown time or final billing.
* The interrupted worker left a temporary text definition and an empty workspace. Verified ownership and removed both. The cleanup work above follows up on this issue. No shipping code changed. Skipped rebuilds, synthetic regression suites and other platforms for this live test.

## Individual retry and provider usage · 2026-12-17

* [Retry and usage guide](README.md#ask-multiple-models-live) and [ADR 018](docs/adr/018-live-retry.md) cover the new native controls. After a live comparison settles, confirm one **Retry** to open a linked comparison. [Schema 8](local/src/v8.sql) keeps copied source IDs for review and export. The original answers and decision stay saved. [Desktop capture](docs/previews/native-live-retry.png) uses synthetic data.
* **Check usage** reads selected clients without opening the chat database or sending a question. The packaged worker returned Codex and Gemini percentages and confirmed Claude sign-in. The Claude limit display and token counts were exercised with fixtures. Use `/usage` for missing Claude percentages. The installed Antigravity CLI accepted the temporary text profile in an empty session but advertised tools. Keep the existing denials and reject unexpected steps.
* Passed `nix build . --cores 5`, `nix flake check --cores 5` (evaluation only), `nix run . -- --smoke`, Cargo formatting, Clippy with warnings denied, offline Rust tests (5 engine, 9 desktop, 8 worker), Ruff and `git diff --check`. [Packaged checks](README.md#verify-the-preview) passed for local chats, projects, decisions, limits, subscriptions and live comparisons. The private Sway walkthrough covered checking usage, canceling, confirming a Gemini-only retry and saving a decision. Reran its live section on the final package. Migration on a private database copy preserved all seven chats and 17 turns with clean integrity and foreign key checks. The original database remains at schema 7 until the next launch.
* Skipped live inference, physical displays, unrelated demo and benchmark suites, macOS and Windows. No new API or subscription prompt. Final billing and provider-side tool isolation remain unverified. The subsequent live interruption trial above covers the retry and source checks.

## Live subscription trial · 2026-12-17

* Sent one short question through the packaged `formation-local` worker with local Qwen3 and the three signed-in native clients. Qwen3, Codex and Claude Code finished independently. Antigravity requested a command, which was denied. Its column stopped without an answer.
* A one-off worker built with `cargo build --offline --locked` retried only Gemini with a temporary plain-text session configuration, the original question and the existing tool denials. The client still advertised tools. Preserved the original interruption and copied the three completed results into a linked comparison. All four answers met the word limit. Successful turn durations were 5.44 s for Qwen3, 4.77 s for GPT-6.3 Astra, 1.25 s for Claude Opus 5.5 and 11.58 s for Gemini 4 Hydrogen Medium on retry. This single trial does not establish relative performance.
* Checked Codex account limits, Claude `/usage` and `agy usage --json` before and after. Codex credit balance was unchanged, Claude usage credits were off and Google had quota with `useG1Credits` disabled. No direct API route or paid fallback observed. Final provider billing remains unverified.
* Reopened via worker history and the packaged GPUI app on private Sway using a database copy. Checked matching questions, unchanged completed answers, parent link, SQLite integrity and foreign keys. Personal results remain outside Git. No shipping code changed, so the full build and regression suite were skipped.
* The individual retry work above follows up on the interruption.

## Live comparison implementation · 2026-12-17

* [Live compare](README.md#ask-multiple-models-live) opens with **Ctrl+L** in Local chats. [ADR 017](docs/adr/017-live-comparison.md) includes Google in the first native workflow. The desktop starts with Ollama, Codex, Claude Code and Gemini via agy selected. Choose one local model, one to three native clients and a Gemini effort. Confirm included usage and disabled paid extras before sending.
* [Schema 7](local/src/v7.sql) preserves the question, provider order, reported models, streamed answers and interruption details. Each client has its own stop control. Completed answers can support one editable decision with Markdown and JSON export. No automatic resend, direct API access or fallback to another client.
* Passed `nix build . --cores 5`, `nix flake check --cores 5`, `nix run . -- --smoke`, offline Cargo tests (5 engine, 9 desktop, 8 worker), formatting and Clippy for both native packages with warnings denied. The [packaged checks](README.md#verify-the-preview) include synthetic four-provider streaming, refusal, per-client stop, crash recovery, citation export, project isolation and private Sway desktop automation. A separate run of `./scripts/local_session.sh --live` with network blocked by the test harness verified startup, keyboard focus, the real Qwen3 model and three simulated remote answers in a disposable profile.
* [Provider observations](docs/10-model-provider-integrations.md#live-desktop-clients) distinguish signed-in and loopback checks. Opened empty Codex and Antigravity sessions, checked Claude Code sign-in and verified available Codex and Gemini usage at check time. No live remote question or direct API charge. External plan coverage, final billing, hostile-client containment, physical displays, macOS and Windows remain unverified. Electron and Tauri are unchanged.
* The aggregate regression command ended during the demo walkthrough. Reran `scripts/check_native.py` separately and passed all four Wayland scales and the remaining scenarios. Ruff, ShellCheck, `git diff --check` and documentation validation passed (52 Markdown files, 486 internal links, 60 tables, 5 diagrams, 4 JSON examples and 516 source URLs). Personal schema 7 passed integrity and foreign key checks with all five threads intact.
* The subscription trial above covers the first live dispatch. Keep unattended dispatch disabled.

## Three-way comparison · 2026-12-17

* [Compare three](README.md#compare-three-saved-answers) opens with **Ctrl+J** in Local chats. Select or swap completed replies from the active project. The GPUI desktop shows three columns or stacks them on small windows. It prefers matching questions, displays different wording and requires explicit confirmation for that case. **Ctrl+D** edits one decision and **Ctrl+S** returns to the comparison.
* [ADR 016](docs/adr/016-three-answer-comparisons.md) and [schema 6](local/src/v6.sql) separate read-only copies from live chat lanes. Source deletion leaves the comparison intact. Markdown and JSON identify original turns, A/B/C positions, selected quotes and any difference in question wording.
* Reopened the real local Qwen3, Codex and Claude Code replies in one Personal comparison, keeping the two original prompt variants. Verified migration from version 5, all four original chats, no saved decision, database integrity and foreign keys. Decision edits and provider swaps used disposable profiles on private Wayland. No new inference or charges.
* Passed `nix build . --cores 5`, `nix flake check --cores 5`, `nix run . -- --smoke`, Cargo formatting, offline Rust tests (5 engine, 9 desktop, 8 worker), GPUI and worker Clippy with warnings denied and Ruff. [Packaged checks](README.md#verify-the-preview) covered project isolation, stale selections, mismatched questions, restart, source deletion, exports and the new GUI workflow. Verified stacked cards at 820 pixels. The scripted preview passed its four-scale Wayland check. Documentation checks passed for 51 Markdown files, 457 internal links, 60 tables, five diagrams, four JSON examples and 511 distinct source URLs. `git diff --check` passed.
* This is an offline review of saved replies. Large project performance, cross-provider context equivalence, live multi-provider dispatch, billing, macOS and Windows remain unverified. Electron and Tauri retain their preview interfaces. Next, let the operator compare original and imported wording at import time and choose a local rerun explicitly.

## Dedicated provider sign-in · 2026-12-17

* Both personal logins passed. Ran `scripts/codex_profile.sh status`, `scripts/claude_profile.sh status` and the packaged worker’s `check_codex` and `check_claude` commands. The Codex online quota check reported included usage available at check time. The offline Claude Code check confirmed a first-party Claude.ai login in the dedicated configuration directory. Authentication checks do not establish future availability, token renewal or billing.
* Reopened the completed synthetic geography question and real local Qwen3 answer through the worker. Reran `scripts/check_decisions.py`, `scripts/check_budget.py` and `scripts/check_subscriptions.py` with the packaged worker in a private loopback namespace. All passed. The fixture tests cover login denial, rollback, restart and exported provenance. No change to API access or spending limits.
* Tested Codex CLI 0.177.3 against a disposable loopback responder with external networking disabled. The [launcher](scripts/codex_profile.sh) now disables image viewing and goal management alongside shell tools. Removed the ignored `unified_exec` override. With the revised flags, only user messaging was exposed in the synthetic exec request. Interactive tools remain model-dependent. See [the tool check](docs/10-model-provider-integrations.md#subscription-import-trial). ShellCheck, `git diff --check`, local documentation links and source register validation passed.
* Completed the [signed-in trial](docs/10-model-provider-integrations.md#signed-in-comparison-trial) with one operator-submitted Codex turn and one Claude Code turn. Each was matched to an independent local Qwen3 answer with identical question text. The two native questions differed by a formatting instruction. Ran the shorter one locally with cloud disabled. Recovered the existing native sessions without resubmitting either remote question. Both comparisons persisted and reopened through the packaged worker and GPUI. No API fallback, overage test or verification of final provider charges.
* Codex App Server attempted workspace discovery during offline account reads. The importer now checks the dedicated CLI’s local ChatGPT login status in a network namespace and then reads the selected thread offline. Claude Code emitted additional session, data flow and organization metadata. The reader discards these records. Tests retain denial of API sign-ins, tool actions, incomplete turns and wrong questions.
* Passed `nix build . --cores 5`, `nix flake check --cores 5`, `nix run . -- --smoke`, Cargo formatting, 20 offline Rust tests, GPUI and worker Clippy with warnings denied, Ruff, `git diff --check` and [the packaged decision, budget and subscription checks](README.md#verify-the-preview). SQLite integrity and foreign keys passed. Used a temporary copy of the test profile to verify both views on private Sway, save and reopen citations, export Markdown and JSON with provider labels and exercise deletion. No test decision was left in the operator’s profile. macOS, Windows and automatic remote generation remain untested.

## Native session comparisons · 2026-12-17

* [ADR 015](docs/adr/015-native-claude-sessions.md) adds [Claude Code session import](README.md#compare-a-claude-code-session) to Local chats. The operator selects an installed client, signs in and submits the question in that client. The worker checks login type offline, verifies the exact question and imports the final text. Schema 5, citations and exports distinguish native and pasted Claude answers. The [desktop capture](docs/previews/native-claude-comparison.png) uses synthetic responses.
* The [terminal verification helper](README.md#verify-a-saved-comparison-from-the-terminal) checks the selected provider, imports an existing answer and reopens the saved pair. A real local Qwen3 response was prepared in Personal using the isolated Ollama helper with a synthetic geography question. Both dedicated clients were initially signed out. The Claude launcher was pinned to the direct installed Claude Code package after the default system command reported an external token mode. No token was copied.
* Installed Codex 0.177.3 produced a test thread on an isolated loopback server. App Server returned a matching question and final answer. Claude Code 2.1.351 produced an interactive transcript with a simulated reply on loopback. A separate network-isolated synthetic route test recorded login metadata before timing out. No real provider inference, billing or automatic fallback. Signed-in checks are recorded separately above.
* Passed `nix build . --cores 5`, `nix flake check --cores 5`, `nix run . -- --smoke`, formatting, Clippy with warnings denied, offline Rust tests (5 engine, 7 GPUI and 8 worker), Ruff, ShellCheck, `git diff --check` and the [packaged checks](README.md#verify-the-preview). These include both session import and export paths, malformed inputs, wrong authentication, restart, deletion, a private Sway Claude Code walkthrough and four Wayland scales. No macOS, Windows or web-host qualification.

## Comparison limits and sign-in · 2026-12-17

* [ADR 014](docs/adr/014-comparison-limits.md) covers the [Limits screen](docs/previews/native-limits.png) in GPUI Local chats. Schema 4 adds zero-default limits for a comparison, project day and profile day. Admission uses exact USD amounts and UTC dates. Local requests pass a zero-cost check. Hypothetical pairs exercise the ledger with rollback. No paid adapter, automatic subscription turn or API fallback is enabled.
* [Check Codex online](README.md#compare-a-subscription-answer) reads ChatGPT account type and quota through the dedicated client. The installed CLI 0.177.3 and packaged worker initially reported signed out. The later successful check is recorded above. A synthetic client covered success, denial, revocation, missing or exhausted quota and redaction. Offline import is unchanged.
* Passed `nix build . --cores 5`, `nix flake check --cores 5`, `nix run . -- --smoke`, Cargo formatting and offline tests (5 engine, 7 desktop, 8 worker), worker and GPUI Clippy with warnings denied, Ruff and [packaged regression checks](README.md#verify-the-preview). Includes competing writers, loss of ownership, late settlement, deletion, preservation of schema 3 evidence and private Sway checks at four scales. A disposable GPUI profile persisted limits after restart, denied $1.05 and accepted $1.00 against a $1 cap. No test limits were saved to the operator's profile.
* `./scripts/local_session.sh --test --compare` passed with two real local Qwen models and $0 limits. No remote generation. Still open for B05 and B09 are a signed-in trial, explicit payer authorization, provider-enforced maximum charges, durable dispatch receipts, stop handling and reconciliation. No macOS, Windows, browser-host or live billing qualification in this slice.

## Decisions and subscription integration · 2026-12-17

* [ADR 013](docs/adr/013-decisions-and-subscription-imports.md) extends the native personal profile. [Select completed answers](docs/previews/native-citations.png), keep or trim exact quotes, write a conclusion and disagreement, then save with **Ctrl+S**. **Ctrl+H** in Local chats reopens this project's [decisions](docs/previews/native-saved-decision.png). One editable decision per chat. Export Markdown and JSON with source IDs, byte ranges, model attribution and selected text. Source deletion removes the attached decision. Existing branches, comparison copies and exports remain.
* [Compare externally](README.md#compare-a-subscription-answer) pairs a copy of one local exchange with a manual ChatGPT or Claude answer or a read-only Codex session import. The official CLI helper uses a dedicated personal home. The offline reader checks sign-in type, thread ID, exact prompt, completion and absence of actions. This is a first step toward B09. No automatic subscription generation, API requests, credentials transferred between clients or paid usage.
* Ran `nix build .`, `nix flake check`, `nix run . -- --smoke`, Cargo formatting, offline tests (5 engine, 7 GPUI and 4 worker), GPUI and worker Clippy with warnings denied and the [packaged checks](README.md#verify-the-preview). The private Sway tests cover decision persistence, trimming, disagreement, restart, JSON export, imported answers and the previous desktop workflows. The added Decision button shifted the parent navigation control. Updated the walkthrough and expanded field focus to include padding.
* `./scripts/local_session.sh --test --compare` exercised real Qwen3 and Qwen2.5 answers, persisted citations, stale edit denial, both export formats, deletion and SQLite integrity in a temporary profile. The live GPUI trial used private Wayland and an isolated local daemon. No external model inference. The installed Codex CLI 0.177.3 and App Server rejected an unsigned temporary profile. A fixture exercised successful retrieval and API-account denial. Authentication, provider billing, revocation and quota behavior remain unverified on a live account.
* Ruff, ShellCheck and `git diff --check` passed. Documentation checks covered 48 Markdown files, 381 internal links, 60 tables, 5 Mermaid diagrams and 4 JSON examples. The source register covers all 510 distinct external URLs.
* Plain-text storage, independent exports, single-version decisions and read-only imported comparisons are current limits. No physical multi-display, accessibility, macOS or Windows qualification. No new host performance benchmarks.

## Projects, search, branches and live comparison · 2026-12-17

* Open **Local chats** with **Ctrl+4**. The [launch guide](README.md#start-a-local-conversation) covers a trusted Ollama service and the isolated helper. [ADR 012](docs/adr/012-local-projects-compare.md) records the schema migration and local comparison design. These are parts of B08 and B10. The demo Workspace remains separate.
* Schema 2 moves prior conversations into Personal and preserves their IDs. Create, select and rename projects, remove empty additional projects, rename chats and search this project's titles, questions and answers. Fork after a completed turn without inference or edit a prompt and send a new branch. Deleting the original leaves independent branch copies.
* A comparison validates both routes before dispatch, stores both pending turns together and streams through one SQLite writer. Users can stop a side and direct follow-ups to either or both. Each model sees only its completed turns. Ollama may queue the requests. A local stop records interruption without confirming model shutdown.
* [Live desktop capture](docs/previews/native-comparison-local.png) on Nova with private Sway and loopback-only Ollama. Qwen2.5 0.5B Instruct and Qwen3 0.6B returned different answers to the same synthetic Paris prompt. Both completed and persisted. Qwen3 was cached. Downloaded and verified the [second GGUF](docs/10-model-provider-integrations.md#ollama-on-a-trusted-local-machine) separately in ignored `target/projects/` for development. No account, paid inference, remote prompts, model pull by Formation or system service change.
* Ran `nix build .`, `nix flake check`, `nix run . -- --smoke`, Rust format checks, GPUI and worker Clippy with warnings denied and offline Cargo tests. Five engine, seven GPUI and three worker tests passed, including migration from schema 1, preservation of the old ID sequence, stale stream recovery, deletion and unsupported schema rejection.
* The [packaged checks](README.md#verify-the-preview) passed on the demo and local surface. A separate private Sway trial verified project creation, rename, sidebar switching and confirmed deletion of an empty project. `scripts/check_local.py` covers route denial, interruption and writer ownership. `scripts/check_projects.py` checks project isolation, two-model request contents, partial failure and single-lane stop. `scripts/check_local_ui.py` exercises restart, answer search, private follow-up, editing, offline branching, parent navigation, independent stop and deletion. `./scripts/local_session.sh --compare --test` uses temporary data for live two-model and single-model checks. Ruff, ShellCheck and `git diff --check` passed. The document validator checked 47 Markdown files, 353 internal links, 60 tables, five Mermaid diagrams and four JSON examples. The source register matches 507 external URLs.
* Storage is plain text in one personal profile. Search scans conversation text. Model selection currently supports one or two installed models with frozen digests. No remote comparison, real decision export, load qualification, backup/restore or durable operation receipts yet. No physical multi-display, accessibility, macOS or Windows qualification.

## Parity benchmarks and local conversations · 2026-12-17

* Rebuilt Tauri release after the Chromium walkthrough. GPUI and Electron ran from Nix packages outside the development shell. Verified the web HTML matched byte for byte. The two scaling checks and the packaged native walkthrough passed. [Report and raw data](docs/26-desktop-benchmarks.md#after-offline-feature-parity--2026-12-17) cover 180 timed launches with `scripts/bench.py --rounds 30 --idle 0` once per profile type, a five-minute `--rounds 0 --idle 300` sample and `scripts/check_focus.py --out target/parity/focus` on all hosts. Checked hashes before and after. The replay builds stayed fixed while separate local features were drafted. Compiling and running inference followed the measurements.
* GPUI led reused startup (246.8 ms median) and idle PSS (115.5 MiB). Tauri led fresh startup (472.8 ms median) and exceeded 1% of one CPU core at idle. Editor focus mattered in both web hosts. Reproduced the report with `python3 scripts/summarize.py docs/benchmarks/2026-12-17-parity`. Desktop replay excludes model work, cold boot and populated history. Repeated Electron GPU diagnostics and physical qualification remain open.
* Added the [versioned local worker](docs/adr/011-local-single.md), an independent SQLite store and GPUI controls for discovery, send, streamed output, stop, history, follow-up and confirmed deletion. Default playback does not open a database or contact Ollama. Real chats use one personal profile and a trusted loopback service. No subscriptions, API keys, cloud inference, model download or paid requests were used.
* `nix build .`, `nix flake check`, `nix run . -- --smoke`, Rust formatting, GPUI and local worker Clippy with warnings denied, `cargo test --locked --offline` (5 engine tests), `desktop/gpui/build.sh test --locked --offline -j3` (7 native tests), `cargo test --locked --offline --manifest-path local/Cargo.toml` (3 worker tests) and the [packaged regression commands](README.md#verify-the-preview) passed. Early build errors exposed a missing SQLite link and button helper visibility. Added SQLite to the worker package and shared helpers within the host.
* `scripts/check_local.py` and `scripts/check_local_ui.py` ran inside loopback-only Linux network namespaces with temporary data. Verified cloud and remote metadata denial, digest mismatch, no redirects, missing status, truncated streams, second-writer denial, crash recovery with no replay, exclusion of incomplete turns, restart, cancellation and deletion. Corrected a test click that assumed the model picker stayed populated across app launches.
* [Live desktop capture](docs/previews/native-local.png). The pinned Ollama 0.40.18 importer needed unavailable MLX for direct Safetensors import on Nova. The optional launcher converts existing Qwen3 0.6B weights to GGUF with the pinned llama.cpp converter in a temporary directory. `./scripts/local_session.sh --test` completed two synthetic turns on CPU, reopened the first turn, deleted the temporary conversation and checked SQLite integrity. The desktop launcher also rendered and persisted a real answer on private Wayland. A repeated conversion yielded the same digest prefix. No permanent service or system configuration change.
* Limits include plaintext history, a bounded text-only local context, temporary conversion on each helper launch, no daemon settlement guarantee after Stop, no migrations from released data, backup trial, general receipts, production supervisor, model concurrency or real Compare. Scripted decisions remain session-only. Physical accessibility, IME, mixed 4K, suspend, macOS and Windows remain open. Ruff, ShellCheck, whitespace and document checks cover the new scripts and references.

## Native desktop · 2026-12-17

* `nix run .` launches the packaged Rust and GPUI app. The default and `.#native` share the same build. `nix run .#electron` opens the web reference. See [build and verification commands](README.md#verify-the-preview).
* Ported the offline Single, Compare and Formation workflows, including search, model swapping, selected sources, request JSON, independent stop and retry, native diagrams, the optional checklist, draft excerpts and session history. Added a native multiline editor and collision-safe Markdown exports under `~/Downloads`. The [walkthrough](docs/25-desktop-preview.md#walkthrough) uses captures from the packaged application.
* `nix build .`, `nix flake check`, `nix run . -- --smoke` and `nix run .#electron -- --smoke` passed. In the Nix shell, `cargo test --locked --offline` passed five engine tests and `desktop/gpui/build.sh test --locked --offline -j3` passed seven native tests. Rust formatting, native Clippy with warnings denied and the web `npm test` walkthrough passed.
* Built `nix build .#bench-tools -o result-tools`. Outside the development shell, `result-tools/bin/python3 -B scripts/check_native.py` exercised the packaged UI on private Sway, verified response selection and clipboard transfer through an exported note, checked four distinct exports in a temporary home, verified visible comparison content at 100%, 125%, 150% and 200%, and exercised narrow navigation at 390 pixels. The Tauri release smoke and `scripts/check_scales.py` passed. A `scripts/bench.py --rounds 1 --idle 0` sanity run exercised all three hosts. The [full measurements](docs/26-desktop-benchmarks.md) below predate the new native features.
* This is offline workflow parity. The native app uses in-process replay and timed handoffs. Decisions require export to survive exit. Physical mixed 4K, IME, screen readers, keyboard hotplug, portals, suspend, long transcripts, matched process isolation, macOS and Windows remain unqualified. No real model, account or spending trial.
* Ruff, `git diff --check` and Markdown validation passed. Checked internal links, table structure, Mermaid, JSON and all 506 distinct source URLs against the register.

## Desktop comparison · 2026-12-17

* Reproduced the collapsed Tauri layout on Nova’s physical 100% Hyprland panel. The Linux host now sets 96 logical DPI before WebKit startup when GTK returns an invalid value. Verified the [corrected layout](docs/previews/tauri-fixed.png), added visible geometry checks and made UI changes trigger a Tauri rebuild.
* The shared renderer synchronizes the initial sidebar width and focuses the prompt. Enter starts the replay and Escape stops both streams from the prompt. Added keyboard regression checks. In the Nix shell, `cd ui && npm test` passed strict TypeScript and the offline Chromium walkthrough. `cargo test --locked --offline` passed five engine tests.
* Built with `nix build .`, `nix build .#bench-tools -o result-tools`, `desktop/gpui/build.sh build --release --locked --offline -j5` and `cargo build --release --locked --offline --manifest-path desktop/tauri/Cargo.toml -j4`. All three release `--smoke` probes passed outside the shell. GPUI used the library path from the tools build. Electron smoke is hidden. `python3 scripts/check_scales.py` passed visible Tauri startup and live changes across four private Wayland scales from 100% to 200%.
* [Run the comparison](README.md#benchmark-the-desktop-hosts) or inspect [results, limitations and raw samples](docs/26-desktop-benchmarks.md). Two `scripts/bench.py --rounds 30 --idle 0` runs, one with `--fresh`, completed 180 measured launches. `--rounds 0 --idle 300` recorded 61 samples per host. GPUI led startup and memory. Tauri exceeded the 1% idle CPU target. A zsh wrapper tried to assign its read-only `status` variable after the suite completed. The final timestamp, row counts and summary checks confirm all measurements finished.
* `nix flake check`, Rust formatting for all three manifests, `desktop/gpui/build.sh test --locked --offline -j4` (three tests), Ruff checks and `git diff --check` passed. The previews have different engine isolation and feature coverage. Mixed physical 4K, long transcripts, accessibility, IME, portals, suspend, macOS and Windows remain open. No live providers or spending.
* The separate `result-tools/bin/python3 -B scripts/check_focus.py` check passed after correcting the virtual Shift modifier. Tauri idle CPU dropped below measurement resolution with the sources button focused and rose again when the prompt regained focus. Profile this on physical Wayland before changing the input behavior. The published timing and resource tables match the saved samples.

## Native checkpoint

**2026-12-16 · Paused for Nova shutdown.** [Build instructions](README.md#native-gpui-development). GPUI 0.3 now has Home, Workspace and Apps, model cycling, direct prompts, two replay lanes, a draft and the restricted checklist. No live calls. The local helper applies two stable string substitutions and a scopeguard substitution to verified dependency copies for pinned Rust 1.99. No upstream source edits in the registry.

* Passed in the Nix shell with `desktop/gpui/build.sh build --locked --offline -j5`, `desktop/gpui/build.sh test --locked --offline -j4` (three tests) and `desktop/gpui/target/debug/formation-gpui --smoke` on isolated headless Sway. Formatting passed. Captured the [native comparison](docs/previews/gpui.png) and [Apps via Ctrl+3](docs/previews/gpui-apps.png).
* At 1440 × 960 in isolated Sway with the pixman compositor, Electron and GPUI rendered comparison content. [Tauri collapsed](docs/previews/tauri-headless.png) despite the earlier DOM smoke pass. Temporary diagnostics showed GTK resolution −1 and a negative WebKit viewport. Cause unconfirmed. Diagnostic edits removed. Rebuild Tauri before retesting. The private compositor and test processes were stopped.
* **Follow-up on 2026-12-17.** The desktop comparison above supersedes this initial scaling failure and adds measurements.

## Phase 1 checks · 2026-12-16

* B01 started. Pinned Nixpkgs and dependency locks, documented hardware and synthetic examples, reviewed initial engine and UI license metadata. `nix build .`, `nix flake check` and `nix build --rebuild --no-link .#engine .#renderer` passed on the same machine. Release obligations and a second clean system remain open.
* B02 experiment. `./result/bin/formation-desktop --smoke` outside the shell and `nix run . -- --smoke` passed. In the Nix shell, `cargo build --manifest-path desktop/tauri/Cargo.toml --locked --offline -j4` and `desktop/tauri/target/debug/formation-tauri --smoke` passed. No matched performance, mixed 4K, assistive tech, macOS or Windows runs. Slint was researched only. See the later native checkpoint for GPUI.
* B03 experiment. `cargo fmt --all --check`, `cargo clippy --locked --offline --all-targets -- -D warnings` and `cargo test --locked --offline` passed with five integration tests. Versioned v1 sessions are in memory. No production supervisor, exclusive profile lock, persistence or restart reconciliation.
* In `ui`, `npm ci --offline --no-audit` and `PREVIEWS=../docs/previews npm test` passed. Strict TypeScript, browser replay, cancellation, model selection, request inspection, decision export and the restricted A2UI checklist were exercised. Formation handoffs use a timer. No live local model, tool, billing or sandbox trial.
* Documentation checks passed for 43 Markdown files, 230 internal links, 53 tables, five Mermaid diagrams and four JSON examples. The source register covers 506 distinct URLs.

## Phase 0 deliverables

* [Decision brief](docs/00-executive-summary.md), 25 numbered chapters in total, four detailed research reports, a source register and eight decision records.
* [Comparative evidence](docs/03-feature-comparison-matrix.md) on desktop workstations, orchestration, model access, inference and standards, including lifecycle changes and unsupported projects.
* [First release contract](docs/19-mvp-specification.md), [test plan](docs/17-testing-and-evaluation.md), [phase gates](docs/18-development-roadmap.md) and [ordered work](docs/20-implementation-backlog.md).
* Documentation checks cover internal references, table shapes, Mermaid syntax, JSON parsing and citation coverage. They establish document consistency only.

## Decisions under review

| Record | Status | Evidence still required |
|---|---|---|
| [001 Engine ownership](docs/adr/001-engine.md) | Retained for Phase 1 by 025 | Permanent interface and P4 scheduler trial |
| [002 Desktop shell](docs/adr/002-desktop.md) | Host order superseded by 010 | Equal engine isolation, native editing and accessibility, mixed physical 4K and packaging trials |
| [003 Local persistence](docs/adr/003-persistence.md) | Proposed | Crash, migration, deletion and reconciliation tests |
| [004 Access](docs/adr/004-access.md) | Rollout amended by 006 | Offline daemon and live funded route qualification |
| [005 License](docs/adr/005-license.md) | AGPL-3.0-only adopted for Formation | Distribution and third-party license review before release |
| [006 Provider policy](docs/adr/006-provider-policy.md) | Owner direction accepted | Verify eligibility per integration and account |
| [007 Autonomy](docs/adr/007-autonomy.md) | Product requirement accepted | Simulated caps, revocation, recovery and unattended completion |
| [008 Formation OS](docs/adr/008-formation-os.md) | Exploration only | VM and Linux baseline trials before hardware or kernel claims |
| [009 Minimal harness](docs/adr/009-minimal-harness.md) | Adopted for the demo | Real model compatibility, action controls and a second renderer |
| [010 Native desktop](docs/adr/010-native-desktop.md) | Rust and GPUI accepted for Phase 1 | Physical desktop qualification and a matched three-host performance repeat |
| [011 Local Single](docs/adr/011-local-single.md) | Experimental worker | Durable receipts, bounded shutdown, full profile and recovery qualification |
| [012 Local projects and comparison](docs/adr/012-local-projects-compare.md) | Experimental B08 and B10 | History scale, contention, cancellation, backup and retention trials |
| [013 Decisions and subscription imports](docs/adr/013-decisions-and-subscription-imports.md) | Experimental B09, B11 and B12 | Revocation, overage controls and decision retention |
| [014 Comparison limits](docs/adr/014-comparison-limits.md) | Experimental B05 and B09 | Enforceable provider bounds and settlement |
| [015 Native Claude Code sessions](docs/adr/015-native-claude-sessions.md) | Experimental B09 and B11 | Session format compatibility and revocation |
| [016 Three-answer comparisons](docs/adr/016-three-answer-comparisons.md) | Experimental B11 and B12 | Source retention and provider authority |
| [017 Live comparison](docs/adr/017-live-comparison.md) | Experimental B09–B12 and B15 | Native billing, permissions and real streaming qualification |
| [018 Single-provider retry](docs/adr/018-live-retry.md) | Experimental B09–B12 and B15 | Source attribution, tool denial and client usage snapshots |
| [019 Retry history and cleanup](docs/adr/019-retry-history.md) | Experimental B09–B12 and B15 | Attempt identity, visual comparison and native client teardown |
| [020 Consensus and disagreement](docs/adr/020-consensus-workspace.md) | Experimental B11 and B12 | Manual positions, local notes and explicit decision snapshots |
| [022 Blind review](docs/adr/022-blind-review.md) | Experimental B09–B12 and B17 | Shuffled independent reviews, verified excerpts and explicit approval |
| [023 Review guidance](docs/adr/023-review-guidance.md) | Experimental B11, B12 and B17 | Distinguish factual blockers from priorities and check the proposed action |
| [024 Interactive resolution](docs/adr/024-review-resolution.md) | Experimental B11, B12 and B17 | Confirm one reply to the original combiner and retain proposal history |
| [021 Automatic synthesis](docs/adr/021-automatic-synthesis.md) | Experimental B09–B12 and early B17 | One subscription reviewer, proposal validation and explicit approval |
| [025 T3 extension evaluation](docs/adr/025-t3-extension.md) | Phase 1 engineering decision | Reconsider if a supported boundary covers paired admission, revocation and recovery |
| [026 Local foundation](docs/adr/026-local-foundation.md) | Accepted for Phase 1 local dispatch | Extend only after separate metered or distributed qualification |
| [027 Subscription controls](docs/adr/027-subscription-scheduling.md) | Accepted for personal desktop experiment | Repeat account-change and included-only checks on real clients before expanding scope |
| [028 Independent conversations](docs/adr/028-independent-follow-ups.md) | Accepted for attended personal use | Reconsider native resume when isolation, payer scope and deletion can be established |
| [029 Subscription qualification](docs/adr/029-subscription-qualification.md) | Accepted for attended personal use | Recheck on provider changes or verified per-request credit controls |
| [030 Comparison workspace](docs/adr/030-comparison-workspace.md) | Accepted for Linux GPUI | Revisit if saved widths or explicit private history sharing become requirements |
| [031 Attended subscription routing](docs/adr/031-subscription-routing.md) | Phase 2 experiment | Revisit with labeled prompts, verified allowance signals or a change to dispatch authority |
| [032 Routing preferences](docs/adr/032-routing-preferences.md) | Phase 2 experiment | Revisit with independent task labels, verified Claude signals or per-project requirements |
| [033 Performance scorecard](docs/adr/033-performance-scorecard.md) | Phase 2 preview | Keep user ratings separate from reference checks. Reassess scope with owner examples. |
| [034 Historical routing](docs/adr/034-shadow-routing.md) | Opt-in experiment | Keep Balanced until prospective trials support promotion. |
| [035 Subscription queue](docs/adr/035-subscription-queue.md) | Linux preview | Recheck fairness under changing eligibility and provider limits. |
| [036 History cleanup and diagnostics](docs/adr/036-cleanup-and-diagnostics.md) | Linux preview | Revisit retained copies with encrypted backups and external integrations. |
| [037 Local advice](docs/adr/037-local-advice.md) | Phase 2 preview | Require evidence for the selected digest pair before suggesting a change. |
| [038 Shared file context](docs/adr/038-shared-file-context.md) | Local preview | Extend beyond two local models only with an exact data review. |
| [039 Reviewed evidence export](docs/adr/039-reviewed-evidence-export.md) | Linux preview | Verify against originals and reassess with owner reviews. |
| [040 Comparison replay](docs/adr/040-comparison-replay.md) | Phase 2 preview | Check matched sample coverage against a prospective evaluation. |
| [041 Serial local comparisons](docs/adr/041-serial-local-comparisons.md) | Opt-in experiment | Compare scheduling modes with the same device and models. |
| [042 Synthetic price trial](docs/adr/042-synthetic-price-trial.md) | Offline only | Require a separate authorization and contract for any live API route. |
| [043 Rating order](docs/adr/043-rating-order.md) | Amends 040 | Retain conservative timing unless stronger ordering becomes available. |
| [044 Decision details](docs/adr/044-decision-details.md) | Native preview | Check handoff clarity and export scope with reviewers. |
| [045 Stream commits](docs/adr/045-stream-commits.md) | Native worker | Repeat with physical displays and different storage. |
| [046 Confirmed routes](docs/adr/046-confirmed-routes.md) | Native preview | Compare prospective outcomes under owner-selected priorities. |
| [047 Answer reading](docs/adr/047-answer-reading.md) | Native preview | Verify physical keyboard, speech and alternative input. |
| [048 Responses fixtures](docs/adr/048-responses-fixtures.md) | Test-only contract | No live credential, budget or metered execution. |
| [049 Supervised clients](docs/adr/049-supervised-clients.md) | Linux preview | Only local termination is measured. |
| [050 Task priorities](docs/adr/050-task-priorities.md) | Native preview | Validate classification and preference clarity with the owner. |
| [051 Archive validation](docs/adr/051-archive-validation.md) | Linux preview | Check diagnostics and staged copies for invalid evidence and performance records. |
| [052 Replay windows](docs/adr/052-replay-windows.md) | Diagnosis only | Compare 16 and 32 earlier matched questions. Keep the current policy. |
| [053 Worker replies](docs/adr/053-worker-replies.md) | Linux preview | Reveal final controls only after the worker has exited. Preserve streaming progress and partial results. |
| [054 Library pages](docs/adr/054-library-pages.md) | Linux preview | Page long lists in the native shell while retaining project-wide search. |
| [055 Subscription pairs](docs/adr/055-subscription-pairs.md) | Attended Linux preview | Compare selected subscriptions without a local answer. Preserve admission, billing checks and replay. |
| [056 Assistants and Grok Build](docs/adr/056-assistant-handoffs.md) | Manual handoffs | Review isolated drafts and open fixed destinations without supplying the task. Keep cloud work outside routing. |
| [057 Wayland keyboard changes](docs/adr/057-wayland-keymap.md) | Linux preview | Skip undecodable input while the keyboard layout is unavailable. Verify reopening and subsequent input. |
| [058 Managed Mac trial](docs/adr/058-managed-mac.md) | Attended Linux preview | Qualify an included-only Mac, a fixed SwiftUI project, evidence checks, shutdown and billing before extending cloud execution. |
| [059 Google sign-in continuity](docs/adr/059-google-session-checks.md) | Attended Linux preview | Verify future supported client formats and account changes without saving identifiers. |
| [060 Packaged supervision](docs/adr/060-packaged-supervision.md) | Linux preview | Qualify other installations and platforms independently of the fresh virtual machine. |
| [061 Supervised roles](docs/adr/061-supervised-roles.md) | Linux preview | Each role handoff has fresh evidence checks and a separate receipt. |
| [062 Local source browser](docs/adr/062-local-source-browser.md) | Linux preview | Recheck file and diff selections before sharing. |
| [063 Checked patches](docs/adr/063-checked-patches.md) | Linux preview | Export an independently checked patch without applying it to the checkout. |
| [064 External development tools](docs/adr/064-manual-developer-tools.md) | Linux preview | Keep manual replies unverified through export and handoff. |
| [065 Saved role comparisons](docs/adr/065-saved-role-comparisons.md) | Linux preview | Show unequal inputs, preserve source identity and avoid duplicate metrics. |
| [066 Project tasks](docs/adr/066-project-tasks.md) | Linux preview | Keep saved briefs separate from delivery, attachments and approvals. |
| [067 Decision handoff](docs/adr/067-decision-handoff.md) | Linux preview | Select conclusion and dissent without sharing unrelated chat history. |
| [068 Archive schema](docs/adr/068-archive-schema.md) | Linux preview | Recreate the expected tables, indexes, views and triggers before accepting a copy. |
| [069 Role suggestions](docs/adr/069-role-suggestions.md) | Linux preview | Apply a one-minute suggestion to a single draft with separate approval and usage checks. |
| [070 Reply passages](docs/adr/070-reply-passages.md) | Linux preview | Review up to four original replies in one brief with exact quotes, source checks and fresh consent. |
| [071 Team templates](docs/adr/071-team-templates.md) | Linux preview | Preview five teams locally and require confirmation before replacing unsaved roles. |
| [072 Fixed patch test](docs/adr/072-fixed-patch-test.md) | Offline experiment | Test one recovery policy in a disposable namespace with no execution grant in the desktop. |
| [073 Project goals](docs/adr/073-project-goals.md) | Linux preview | Keep a revision-bound active goal and per-project language policy across handoffs. |
| [074 Autonomous projects](docs/adr/074-autonomous-projects.md) | Owner direction accepted, architecture proposed | Bounded improvements, cloud preference and automatic delivery within release policy. |
| [075 Monitorless computing](docs/adr/075-monitorless-computing.md) | Owner requirement accepted, Linux worker slice | Verify private control and recovery separately on screenless AI glasses and AR glasses with no required monitor or keyboard. |
| [076 Private project controls](docs/adr/076-project-controls.md) | Implemented in Linux preview | Keep untrusted input separate from private presentation, edits and stop. Confirm the current version on an authenticated route. Physical devices remain open. |
| [077 Development workbench](docs/adr/077-development-workbench.md) | Implemented in Linux preview | Read the linked repository only. Change private copies. Run owner-granted checks under enforced limits. Freeze criteria before any change. Two of three live runs reached a verified patch. |
| [078 Direct API route](docs/adr/078-metered-api.md) | Implemented in Linux preview, three live calls | Off until the owner sets a key file and a ceiling. Reserve the most a request can cost. Never fall back or retry. |
| [079 Run queue](docs/adr/079-run-queue.md) | Implemented in Linux preview | Projects take turns and wait for room. Starting the queue is the approval. Never repeat an uncertain request. |
| [080 Delivery and setup](docs/adr/080-delivery-and-setup.md) | Implemented in Linux preview | One new branch after confirmation. Outside packages copied from this computer. Opens on real work |
| [081 Split goals](docs/adr/081-split-goals.md) | Implemented in Linux preview | The owner approves the parts. Each is a run on top of the last. The whole is checked and reviewed once more |
| [082 Checks outside the criteria](docs/adr/082-checks-outside-criteria.md) | Implemented in Linux preview | Left-out checks run again after a change and show what is new. They inform and never decide |
| [083 Shifts](docs/adr/083-shifts.md) | Implemented in Linux preview | Formation finds and does improvements within limits the owner sets. The owner confirms the branch |
| [084 Going on alone](docs/adr/084-going-on-alone.md) | Implemented in Linux preview, off by default | A user timer goes on with started and repeated work after a restart |
| [085 New goals from a session](docs/adr/085-new-goals-from-a-session.md) | Implemented in Linux preview, off by default | A private session can start a new goal with the models, limits and daily count its owner chose on a trusted screen |
| [086 System libraries for Python packages](docs/adr/086-system-libraries-for-python-packages.md) | Implemented in Linux preview | Compiled Python packages get the libraries they ask for from what a check is already granted |
| [087 Tests that were already there](docs/adr/087-tests-that-were-already-there.md) | Implemented in Linux preview | A result says when a change rewrites earlier tests, and the owner can leave out tests that already fail |
| [088 Tests that search the code](docs/adr/088-tests-that-search-the-code.md) | Implemented in Linux preview | A test that reads the code as text instead of running it is sent back once, and marked for the owner and the reviewer if it stays |
| [120 Everyday improvements](docs/adr/120-everyday-improvements.md) | Implemented in Linux preview | Six small settings and commands. Anything that acts by itself is off until the owner turns it on |
| [107 Waiting for a subscription](docs/adr/107-waiting-for-a-subscription.md) | Implemented in Linux preview | A run goes on by itself after a usage limit resets. Signs of paid use wait for the owner. Watch the first real limit. |

## Resume here

Continue the [development workbench](docs/49-development-workbench.md) on `claude/project-thread-nfcelc`. Nothing is waiting on the owner except any pull request, merge or release. Take the item under **Next** in [the latest section](#formation-finds-the-work-itself--2026-12-27).

Apply [F23 and N13](docs/47-monitorless-computing.md#qualification-matrix) as the [project evaluator](docs/45-persistent-projects.md#next-proof-of-usefulness) gains immutable revisions and restart recovery. Carry the same goal, status, evidence and authority to every surface. Next for [B25](docs/20-implementation-backlog.md), test a narrowly scoped, revocable client with synthetic data before allowing any sensor, playback or network integration.

The [engineering review](docs/41-engineering-review.md) is complete. The owner ended the optional human study. Continue developer work in [Develop](docs/42-develop.md). Keep launches, shared inputs and changes to working trees explicit. Gather separately labeled mixed-intent tasks and evaluate historical suggestions prospectively before changing defaults. Preserve the frozen benchmark as a regression set. Verify the keyboard, pointer and audible screen reader journey on physical mixed-scale displays. Keep B09 open for provider-enforced included-only operation and live revocation. Keep metered dispatch off.

Run the [physical Linux qualification](docs/17-testing-and-evaluation.md) on Hyprland with mixed-scale displays, keyboard hotplug, IME, screen reader, clipboard, portal and human Single walkthrough. Compare equal focus and process isolation, check the two-stream N02 load and repeat the 100-cycle check under the physical workload. Reproduce on an independent clean machine and reconcile outstanding third-party notices against the distributed closure. Continue provider revocation, quota and overage work separately. Keep paid dispatch off.

No unresolved question blocks the local foundation. [Operator choices](docs/21-risks-and-open-questions.md#decisions-only-matt-can-make) include actual budget values, enabled accounts and unattended scope. No live spending allowance has been set.

## Phase 0 decision update · 2026-12-16

Matt chose open source with strong copyleft, existing subscriptions where supported, optional API billing per provider, remote eligibility for all his selected personal project data and optional full autonomy with spending limits. ALINA selected AGPL-3.0-only and added the unmodified GNU license. The proposed MVP now includes a managed Codex subscription trial, revising the planning estimate to 8–13 engineer-weeks.

New studies compare [installable Formation OS](docs/23-formation-os.md) and [writing a custom kernel](docs/24-custom-kernel.md). Both estimates are separate from the desktop roadmap. No image or kernel was built, no system configuration or target disk was modified and no repository was published.

Documentation validation used `git status -sb`, `curl` and `cmp` for the GNU text, a temporary Node validator with Markdown-it, GitHub Slugger and Mermaid, and Python checks for source-register coverage. These checks cover file structure and syntax. At the close of Phase 0 no account, provider, live spending, build, boot or hardware tests had been performed.

Validation passed for 41 Markdown files, 195 internal links, 50 tables, five Mermaid diagrams and three JSON examples. The source register accounts for 498 distinct external URLs. The 30 newly added URLs returned HTTP 200 on retrieval. The local LICENSE matched GNU's published text byte for byte.
