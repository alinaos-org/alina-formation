# 49 · The development workbench

Link a project to a repository, describe an improvement and let Formation carry it from a goal to a verified patch inside its own environment. Formation inspects the code, freezes what success means, applies each proposed change to a private copy, builds and tests it under enforced limits, rolls back what fails and preserves the patch with its evidence. Your repository is only read. [ADR 077](adr/077-development-workbench.md) records the design.

**Available in this preview.** The Linux worker, a native run window, run controls for voice and glasses sessions, six packaged checks and a demonstration in which Formation runs the whole workflow on a disposable clone of its own repository. A run can ask one of your subscription clients for its replies. That path was checked with synthetic clients only. No live model has answered a run, so Formation is not yet shown to be self-hosting. macOS and Windows have no check runner.

## How a run works

| Stage | What Formation does | Who supplies the content |
|---|---|---|
| 1 Understand | Records the goal and the owner's policy | Owner |
| 2 Inspect | Opens a private copy of the current commit and lists its files | Formation |
| 3 Evidence | Reads the chosen files through sandboxed Git | Reply chooses the files |
| 4 Criteria | Freezes the criteria, adds the acceptance tests and measures the original | Reply proposes, Formation measures |
| 5 Propose | Asks for a change within policy | Reply |
| 6 Apply | Refuses a change outside policy or the frozen criteria, or applies it as a checkpoint | Formation |
| 7 Test | Runs every frozen check with no network under the owner's ceilings | Formation |
| 8 Evaluate | Asks someone other than the proposer for an opinion, only when every check passes | Reply |
| 9 Defects | Lists failed checks and regressions, and a required reviewer's rejection | Formation |
| 10 Correct | Returns the copy to the frozen checkpoint and asks again, up to the attempt limit | Formation |
| 11 Compare | States the checks before and after | Formation |
| 12 Preserve | Stores the patch, its digest, every result and who answered what | Formation |
| 13 Prepare | Reports whether the repository has moved on and leaves integration to you | Formation |

A reply is a proposal. Formation decides nothing on its word.

* **Checks decide.** Only the owner's granted checks can make a run verified. An opinion can block a result. It can never rescue a failed check. The evidence stores results and opinions apart.
* **Criteria are frozen first.** They name granted checks, add tests and protect paths before any change exists. Later changes cannot touch those tests or paths. A check that is meant to measure the goal must fail on the original.
* **The owner's bounds hold.** Policy limits attempts, files, bytes and folders. The runner that defines the checks is pinned when the criteria freeze.
* **Simulation is named.** A run driven by a recorded script says so in every view and spoken line.

## Try it with synthetic data

Build the worker and the test tools from a complete checkout. The checks need Linux, the user's systemd service manager and unprivileged user namespaces. They use temporary profiles and synthetic repositories. They call no model and no network.

```sh
nix build .#local-worker -o result-self-worker
nix build .#bench-tools -o result-tools
python3 -B scripts/check_workbench.py result-self-worker
python3 -B scripts/check_runner.py result-self-worker
python3 -B scripts/check_cycle.py result-self-worker
result-tools/bin/python3 -B scripts/check_consult.py result-self-worker
```

The window check needs the full package and the accessibility tools.

```sh
nix build .#default -o result-runs
result-a11y/bin/python3 -Bu scripts/check_runs_ui.py result-runs
```

To watch Formation develop Formation, also build the grant for its own repository and run the demonstration. It takes about ten minutes, most of it compiling inside the sandbox.

```sh
nix build .#self-runner -o result-self-runner
python3 -B scripts/demo_self_development.py result-self-worker
```

## Use the run window

Open it with `formation-desktop --runs`, with **Development runs** in Develop or with Ctrl Shift U there. It needs a project that is already linked and has a runner. Linking a repository and granting a runner are headless actions in this preview.

![A verified run with its checks, frozen criteria, attempts, opinion and patch](previews/native-runs-details.png)

1. Choose a linked project.
2. Describe one improvement and press Ctrl Enter. Formation opens a private copy and shows each step as it happens.
3. Watch the stage, the checks before and after, and what Formation is doing now.
4. Press Ctrl . to stop. Formation ends the check in progress and reports stopped only once that is confirmed.
5. Press Ctrl R to resume a stopped run, or one whose worker was lost.
6. Press Ctrl D to review the frozen criteria, every attempt, the opinions, the patch and the journal.

| Key | Action |
|---|---|
| Ctrl K | Go to the improvement field |
| Ctrl Enter | Start a run |
| Ctrl 1 to 9 | Open a listed run |
| Ctrl . | Stop a run, or the wait for a client |
| Ctrl R | Resume |
| Ctrl D | Show or hide details |
| Ctrl G, then Ctrl Shift G | Ask a subscription client for the reply a run needs |
| Ctrl E | Show or hide the recorded reply file field |
| Ctrl Delete, then Ctrl Shift Delete | Remove a run and its private copy |
| Esc | Back to all runs |
| F5, F6 | Refresh, read the status |

A run belongs to the worker, not the window. Close the window and the run continues. Open it again and the run is there. The status line repeats the sentence the headless worker speaks, so a screen reader, a voice host and the window say the same thing.

No model answers by itself. A run started with only a goal waits. Press Ctrl G to ask Claude Code. Formation says what that sends and how many requests the run still allows, and waits for Ctrl Shift G before anything leaves. Claude Code then answers this request and the ones that follow, and the run waits at the review of its own change, where the window offers Codex. To see a whole run without any client, enter the path of a recorded script under **Recorded replies**. Formation labels that run simulated.

![The confirmation before a request is sent to a subscription client](previews/native-runs-ask.png)

![A run that Formation is working on, with a stop control](previews/native-runs-working.png)

## Use it without a display

Every request is one JSON line to `formation-local --workbench` and every answer carries a `say` sentence with no paths or source text. Nothing needs a window or a keystroke. A run sends one `stage` line at each transition while it works.

```json
{"v": 1, "action": {"action": "begin", "project": 7, "goal": "Add a triple function.", "policy": {"attempts": 3, "allow": ["src"]}}}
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
| `begin`, `run`, `runs` | Start a run, read one, list a project's runs |
| `reply` | Answer the request a waiting run shows, with its step number |
| `consult` | Ask one of the owner's subscription clients for that answer |
| `halt`, `resume` | Stop a run at the next safe point, or continue one that stopped or lost its worker |
| `evidence`, `discard` | Read the full record, or remove a run with its copy |

A waiting run shows one request: which files matter, the acceptance criteria, a change or a review. An answer to an older step is refused. A stopped or interrupted run keeps its journal, and `resume` continues from the last recorded transition. A stop request reports what Formation confirmed and nothing more.

A model must never send these actions itself. The host that connects people and models sends them and labels who answered. Saving a runner is an owner action.

## Ask a subscription client

A waiting run shows one request. `consult` sends that request to Codex, Claude Code or Gemini through the native client you are signed in to, and treats the answer as a reply. Formation holds no credentials and has no metered API route here.

```json
{"v": 1, "action": {"action": "consult", "run": "5f1c0a9e2b7d4c63a1e8f09b2d3c4a5e", "step": 4, "advisor": {"client": "claude"}, "reviewer": {"client": "codex"}, "rounds": 6}}
```

| Rule | What Formation does |
|---|---|
| What leaves the computer | The request and the project text it carries: file names, the excerpts you or a model chose, check output, or the patch. Nothing else |
| Your limits come first | Each request passes the same subscription settings, daily limits and included-usage check as a blind review. A paused or limited client is not asked |
| A cap for each run | The run's `consults` policy sets how many requests it may send in total. The default is 12 and 0 keeps models out |
| Counted before sending | Each request is counted and journaled first. A provider's refusal, a stop or a failure still uses one |
| One answer or nothing | The reply must be one JSON answer. Text around it, a second answer or an unknown field refuses the whole reply |
| Never repeated | A request that did not move the run is not sent again. `rounds` only continues after progress |
| A proposal like any other | Formation checks the answer against your policy and measures it with your checks. A model cannot verify anything |
| Review by someone else | The client and model that proposed a change cannot review it. Name a `reviewer`, or the run waits at the review |
| Who answered | The record marks replies Formation obtained itself. A typed reply carries only the name its sender gave |
| Stop | `halt` ends the wait for a client. Formation then says the request was stopped and that its usage is not known |
| Lost worker | The run says a request was interrupted and that its outcome is not known. Nothing sends it again by itself |

A recorded run never reaches a client. Neither does `resume`, including a resume confirmed from a voice or glasses session.

**The first live run is yours to start.** Nothing in this repository has sent a run's request to a real client. To try it, sign the client in with its own profile first, for Claude Code with `scripts/claude_profile.sh login`. Check the client's usage page and your limits under Subscriptions. Then begin a run with a small `consults` cap on a project whose text you are willing to send, and press Ctrl G in the run window or send `consult`. Stop with Ctrl . or `halt`. Read the journal afterwards. It records each request, who answered and what Formation did with the answer.

## Limits

| Area | Limit in this preview |
|---|---|
| Platform | Linux with a systemd user manager, unprivileged user namespaces and a Nix store. No runner on macOS or Windows |
| Programs | Whole Nix store paths only. No network, credentials, host home or user namespaces inside a check |
| Ceilings | Time, memory, processes, processors and output are enforced as the check runs. Disk is polled about twice a second at apparent size |
| Kept cache | Belongs to one private copy. Discarded after a check that was stopped, timed out, hit a ceiling or lost its worker, so the next check rebuilds |
| Changes | Whole UTF-8 text files, up to 64 files and 1 MiB of text. No links, submodules or `.git` paths |
| Evidence | Up to 24 files and 512 KiB of text per run |
| Runs | 1 to 8 attempts. One worker drives a run. A stop reaches a running check within about two seconds |
| Gaming | A change can still alter build configuration outside the protected paths. Close those folders in policy and keep the independent review |
| Identity | Reply labels are recorded and not authenticated |
| Integration | Formation never writes, commits or publishes to the linked repository |
| Models | Replies can come from a subscription client on request, checked with synthetic clients only. No live client has answered a run. Formation does not choose the client or model, and there is no metered API route |
| Model replies | Independence is by client and model name. One request has ten minutes. A request over 384 KiB stays with a person. Edits are whole files |
| Desktop | The window starts, shows, stops, resumes and removes runs and asks Claude Code or Codex. Linking, runners, policy, Gemini and typed replies are headless. Checked on one private Wayland display, not on Hyprland hardware |
| Voice and glasses | Every workbench answer has a spoken sentence. The private sessions of [chapter 48](48-project-controls.md#development-runs) read a run's status, request a stop and resume it after the host confirms. They cannot start a run, answer one or ask a model. No device has been qualified |

## Verification

All results below are from one NixOS x86_64 host on 2026-12-24 with synthetic data, offline. They are software checks on one machine. They are not a security assessment.

| Check | What it covers |
|---|---|
| [`check_workbench.py`](../scripts/check_workbench.py) | Link, copy, structured change, stale and concurrent writers, rollback, patch export reproduced by independent Git, restart, removal, hooks and configured commands never run |
| [`check_runner.py`](../scripts/check_runner.py) | Pass and fail, isolation facts from inside a check, time, memory, process, output and disk ceilings, hidden folders, fresh and kept caches, stop including a detached child, a killed worker, refusal with no service manager |
| [`check_cycle.py`](../scripts/check_cycle.py) | A scripted run through all thirteen stages with recovery from a wrong change and a change to a frozen test, a run answered step by step with a killed worker and a stopped check, refusals outside policy, review rules, a changed runner, removal |
| [`check_runs_ui.py`](../scripts/check_runs_ui.py) | The packaged window on a private display, by keyboard and through an isolated accessibility bus: a run that waits honestly, removal with two keys, a verified run, details, a run that outlives its window, stop from a second window and resume |
| [`check_consult.py`](../scripts/check_consult.py) | Synthetic Codex and Claude Code clients answer runs through to verified patches. A paused subscription, malformed and unusable replies, a proposer reviewing itself, a rejection, a stop, a lost worker, the cap, a recorded run and a run that allows no models |
| [`check_controls.py --runs`](../scripts/check_controls.py) | Run status, stop and resume from a private session: grants, host confirmation, a stale resume and no effect from transcript text alone |
| [`demo_self_development.py`](../scripts/demo_self_development.py) | One run by the packaged worker on a disposable clone of this repository. See the [record](benchmarks/2026-12-24/self-development-verification.json) |

### What the self-development demonstration shows

Formation performed, inside its own process and sandbox: repository inspection, evidence reading, freezing the criteria, measuring the original, applying three proposed changes, every build, test, lint and format run, rollback of the change that failed, refusal of the change that rewrote the frozen test, the before and after comparison, patch preservation and recovery after its worker was killed.

The demonstration script performed, outside Formation: creating the disposable profile and clone, granting the runner as the owner, writing the recorded replies, killing the worker, applying the preserved patch to a fresh clone with Git and testing that clone with the host toolchain.

The replies are simulated. Everything Formation measured is live. The record states both lists.

## Implementation references

* Contract: [`local/workbench.rs`](../local/workbench.rs)
* Ledger and dispatch: [`local/src/workbench.rs`](../local/src/workbench.rs)
* Private copies: [`space.rs`](../local/src/workbench/space.rs) with sandboxed Git in [`gitbox.rs`](../local/src/workbench/gitbox.rs)
* Checks: [`runner.rs`](../local/src/workbench/runner.rs)
* Runs: [`cycle.rs`](../local/src/workbench/cycle.rs)
* Model replies: [`consult.rs`](../local/src/workbench/consult.rs)
* Session controls: [`runs.rs`](../local/src/interaction/runs.rs)
* Run window: [`runs/mod.rs`](../desktop/gpui/src/runs/mod.rs) and [`runs/view.rs`](../desktop/gpui/src/runs/view.rs)
* Formation's own grant: the `self-runner` output in [`flake.nix`](../flake.nix)
