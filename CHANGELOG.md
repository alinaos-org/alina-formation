# Release notes

Versions follow [semantic versioning](https://semver.org). Before 1.0, a minor version may change a file format or an option, and its notes say so.

## Not yet released

* **Give a goal pictures and files.** Attach a screenshot or a log in the window, with `--attach`, or from your phone. You see what goes to which model first, the location is removed from pictures, and a model that cannot see them is refused. [How it works](docs/49-development-workbench.md#give-a-goal-pictures-and-files)
* **Follows your project's own rules.** Approve files such as `AGENTS.md`, and every request to a model carries them in the exact words you read. A file that changes asks again. You can also close folders to every change and require checks in every run. [`formation rules`](docs/49-development-workbench.md#follow-the-projects-own-rules), or Ctrl+O in the window.
* **Project settings can live in the repository.** An optional `formation.json` proposes rules, closed folders and checks to whoever opens the project. It only proposes: you still accept each one on your computer.
* **Check what a page looks like.** Formation opens your project's pages in a sandboxed browser, compares pictures before and after a change, and says in words what changed. A page that must stay the same can fail the change. Set it up with Ctrl Shift X on the Runs page or `formation checks --pages`. [How it works](docs/57-check-pages.md)
* **Ask a question about a result.** `formation ask "What was not tested?"`, or Ctrl+J on a run's page, or by voice. A model answers from what Formation recorded, and nothing in the run changes. Formation says whose opinion it is and when the records do not show an answer. [How it works](docs/49-development-workbench.md#ask-a-question-about-a-result)
* **Have results read aloud on this computer.** The voice package can now speak as well as listen. It is off at first, sends no text anywhere, and stops when you lock the session or lose the output. [How it works](docs/48-project-controls.md#have-it-read-aloud)
* **Start work at a set time.** `formation improve --start 22:30 "GOAL"`, **Ctrl+Shift+E** in the window, a time on the phone, or `Start work at 22:30 on` by voice. [How it works](docs/49-development-workbench.md#start-at-a-set-time)
* **Keep the computer awake while a run works,** on mains power only. Turn it on with `formation queue awake on`.
* **Find an earlier run** by words of its goal, a file or a branch, with `formation find`, **Ctrl+Shift+S** or your voice.
* **Clean up old results** with `formation clean`, once or every day. A verified change that is on no branch always stays.
* **See use over time** by project, model and day with `formation usage`, from Formation's own records.
* **Hear about new versions.** If you turn it on, Formation asks GitHub once a day for the newest version number. It installs nothing.
* **One goal can change several repositories.** Add them with `formation repositories ../web` or in the window. One set of checks sees all of them together, and the finished change goes on a branch in every repository it touches, or in none. Others can be added to be read and tested only. [How it works](docs/56-several-repositories.md)
* **Projects with Git submodules work.** Formation reads and tests each at the commit your repository names, and never changes it.
* **Goes on by itself when a usage limit resets.** A run waits for its subscription and continues, also overnight. Another subscription takes over first, if you let Formation choose. Waiting never turns into paid use, and a sign of overage still waits for you.
* **Edit live with an agent.** [Talk with Claude Code or Codex](docs/55-edit-live.md) while it changes a private copy of your project. Steer it while it works, comment on lines, go back to any message with its files, run your checks and put the result on a branch. In the window, with `formation chat`, and from a private voice or glasses session.
* **Comment on lines of a finished change.** Press the lines, or use `formation revise --on`. Each comment reaches the model with the lines it is about.
* **Takes other coding agents.** Any agent that speaks the Agent Client Protocol, such as OpenCode, Kimi Code or Gemini CLI, can write or review a change. It runs in a sandbox with a copy of the project and its own sign-in. Add one with [`formation agent`](docs/54-other-agents-and-apps.md).
* **Other AI apps can control it.** `formation mcp` lets an app read, start, follow and stop runs, within limits that you write on its command line.
* **Race several models on one goal.** Two to four models each make the whole change in a copy of their own, against the same tests. Formation keeps the best one that passes and says why, and you can keep another. It works in the window, in the terminal with `--race`, in the queue and headless. [How it works](docs/49-development-workbench.md#race-several-models)
* **Use Formation from your phone or any browser.** See runs, start a goal, approve parts, read the change, put it on a branch, stop, and get alerts. Your own computer serves the page, with no account and no server in between. `formation phone on` sets it up, with Tailscale or your own HTTPS address. [Use Formation from your phone](docs/52-phone.md)
* **Pull requests on GitHub.** `formation pull-request`, or Ctrl+H on a verified run, shows what would be sent and asks first. It then shows the checks and remarks there, and can answer them with a new change on the same pull request. It uses your own `gh` sign-in. [How it works](docs/49-development-workbench.md#open-a-pull-request)
* **Goals from GitHub.** Start from an open issue with Ctrl+G or `formation improve --issue 12`. Or let `formation watch` start a goal when you label an issue, or when the checks of a branch fail. Only a label you put on yourself counts, on words nobody changed since, up to a daily limit you set. Nothing is posted on GitHub. An older Formation cannot open the run ledger afterwards. [How it works](docs/49-development-workbench.md#start-goals-from-github)
* **Use your Grok plan.** `formation-grok connect` signs in Grok Build for Formation, and `--answers grok:grok-4.7` or `auto` asks it. Formation stops before pay-as-you-go could begin. [How it works](docs/49-development-workbench.md#use-grok-build)
* **Prefer a model for a kind of work,** such as `--prefer survey=grok-5`. It is used from the day one of your routes offers it.
* **Five more paid providers:** xAI, Google, OrcaRouter, Abliteration.ai and Experiential Labs. Each is off until you set a key file and a monthly ceiling, and is used only if you name it. They have not been tried with a real account yet. [Accounts](docs/49-development-workbench.md#use-an-api-account)
* **Large Python projects can be used when some packages are missing.** Formation leaves out whole test files or folders, if far more tests pass without them. You see both numbers before you agree.
* **Leaves out failing Node.js tests** with Node's own test runner and vitest.
* **Broken new tests no longer use up every attempt.** The model that writes the change can send them back once and say why, and the reviewer is told.
* **One unreadable file no longer refuses a model's whole reply.** Formation leaves that file out and says so in the journal.
* **Names what CMake and Python did not find.**
* **Downloads missing packages when you agree.** For Node.js, Rust, Go and Python projects with a lock file, Formation offers to fetch what the checks need, with `formation checks --download` or a button. It says how many and from where. Nothing in a package runs during the download, and your repository stays as it is.
* **Vitest projects run.** Its settings files load in the sandbox, `/bin/bash` is there, and the folder whose packages are installed is suggested first.
* **Claude Code stays connected after an update.** A connection made with Nix could stop working when the old version was cleaned up. `formation-claude setup` now keeps it, and refuses a `claude` command that signs in by itself.
* **Models know where each check runs,** so they no longer choose faults that no check can reach.

## 0.1.1 · 2026-12-31

**Runs without an account**

* **Takes a model on your own computer.** Name `ollama` to have a model you installed in Ollama write or review a change. It needs no account, costs nothing and sends no project text away. It also works on [another computer](docs/49-development-workbench.md#run-on-another-computer) without a sign-in there.

**Easier to start**

* **Ubuntu 24.04 and later.** The installer and `formation setup` name the one command that allows the sandbox, and it replaces the copy in your home folder. In 0.1.0 that copy stayed in the way.
* **Projects without tests.** Python and Node.js projects can start without any. A run writes the first tests for its goal.
* **Your own test command.** Any project can use one, such as `make test`, in the same sandbox. Give it in the window or with `formation checks --command "make test"`.
* **Rust without rustfmt or Clippy.** The tests alone are enough to start.
* **Better guesses.** pytest is recognised in any folder of tests. A C or C++ project is no longer given a Python check for tests that need its built program.
* **Suggests the right checks for a crate inside a Rust workspace.** It uses the workspace's lock file.
* **Finds packages where you keep them.** With `CARGO_HOME`, `RUSTUP_HOME` or `GOPATH` set to a folder of your own, Formation said packages were not on this computer. The command, the window, private sessions, the background timer and work on another computer now pass those settings on.

**Fewer lost runs**

* **A new attempt sees what the last one did.** It gets that change as a patch and every earlier rejection, so it no longer brings back a fault that a reviewer already named.
* **Good work is no longer thrown away over its formatting.** Where you allowed a formatting check, such as `cargo fmt --check`, the same tool now formats the files a model wrote, in the same sandbox, and no others. It also knows `ruff format`, `black` and `prettier`.
* **Tests in the file that has to change no longer end a run.** Formation asks once more, for tests in a file of their own.
* **Leaves out failing Rust tests in more cases.** It also reads their names from the list that Cargo prints last, which is all there is with quiet output.
* **Work that Formation finds itself no longer repeats other work.** It is told what the project's other runs do or did, also while their results are not in the project yet.
* **A model that asks to read too much no longer ends a run.** Formation shows it the files that fit and says how many it left out.
* **Joins neighbouring improvements more carefully.** Where lines repeat, a deletion no longer moves past another change of the same improvement.
* **A check you took away is no longer skipped at the end.** Where an improvement had to pass it, the run waits and says so.
* **Another computer:** a dropped connection no longer makes a run that arrived look as if it never left, and a copy still to be removed there is not forgotten.
* **Cleans private copies completely.** A `.git` that a build leaves in any folder goes too.

**Finished results**

* **Bring all of them up to date at once** after your project has moved on: Ctrl P in the runs list, `formation refresh --all`, or in a private voice or glasses session. The list marks those that your project has moved on since, and a result that already failed on the same commit is not tried again.
* **"Ask for changes to result two. Keep it short."** A full stop between the two is now understood, as a comma was.
* **The health report no longer says the timer is late** right after you turned it on.
* **Undo keeps a branch you are bisecting from,** as it already did for one you are on or rebasing.

## 0.1.0 · 2026-12-28

The first release. A developer preview for 64-bit x86 Linux with a Wayland session.

**What it does**

* **Improves your projects.** Give it a Git repository and one improvement in plain words. A model writes the change, another reviews it, and the checks you allowed run in a sandbox with no network. A verified change goes on a new branch. Nothing is pushed. It suggests checks for Rust, Go, Python, Node.js, and C and C++ with CMake.
* **Changes a result you have read.** Say what should be different, and a new run starts from the finished one and keeps both requests. This works in the window, a terminal, the queue and a private voice or glasses session.
* **Brings a finished result up to date** after your project has moved on. No model is asked while the change stays the same.
* **Finds work itself** when you ask, one approved improvement at a time, and can go through a queue overnight.
* **Compares models.** Ask Ollama, Claude Code, Codex and Gemini the same question side by side, and keep the decision with its evidence.
* **Chooses the model for you** when you ask, within the routes you allow. It never uses a paid account unless you name it.
* **Looks the way you like.** 22 light and dark themes, your own colours, text from 90 to 175%, fonts and spacing.
* **Works in a terminal.** `formation` sets up a repository, improves it, delivers the change to a branch and undoes it.
* **Works without a screen.** Every step has a headless form, and a private voice or glasses session can start, change, read and stop runs.
* **Can use another Linux computer of yours** over SSH, for a project's checks or a whole run. You set this up on the runs page or [in a terminal](docs/49-development-workbench.md#run-on-another-computer).
* **Says whether you can leave it alone.** `formation health` names what needs you, and can bring damaged work back from a daily copy.
* **Keeps your library on your computer.** There is no Formation account and no telemetry.

**How to get it**

* A download for ordinary Linux with glibc 2.35 or newer: `formation-0.1.0-x86_64-linux.tar.xz` below. [Install](docs/51-install.md#the-download) has the steps, and `SHA256SUMS` checks it.
* A Nix package, `github:alinaos-org/alina-formation/v0.1.0`, with NixOS and Home Manager modules.
* The other archives hold the complete source, also of the programs that the download includes. You do not need them to use Formation.

**Known limits**

* The window needs Wayland and a Vulkan driver. X11, macOS and Windows are not supported.
* Checks need unprivileged user namespaces and a systemd user session. Ubuntu 24.04 and later need the system-wide install for this.
* Checks use the tools in `/usr`, or from rustup, nvm, uv, pyenv or Nix. A system update can change them. Programs in `/opt` or from a snap are not found.
* Offline dictation is only in the Nix `voice` package.
* Running on another computer was tested with a separate Linux VM, not with a second physical computer.
* No physical glasses or microphone has been tested.
