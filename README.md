<h1 align="center">Formation by Alina</h1>

<p align="center"><b>Tell it what should be better in your project. Get back a tested change on a branch.</b></p>

<p align="center">
  <a href="docs/50-getting-started.md">Getting started</a> ·
  <a href="docs/51-install.md">Install</a> ·
  <a href="docs/reference.md">Reference</a> ·
  <a href="CHANGELOG.md">Release notes</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/previews/readme-run-dark.png">
  <img alt="A finished run in Formation: its goal, the tests before and after the change, and the change itself file by file" src="docs/previews/readme-run-light.png">
</picture>

Formation is a desktop app and a command line for Linux. It improves software with AI models you already have. One model writes the change, another reviews it, and your own tests run in a sandbox with no network. You read the result and decide.

It is free software. Your library stays on your computer, and there is no Formation account and no telemetry. The models you choose receive the parts of your project that a request needs, and Formation shows you who will get them before you start.

> **Developer preview.** Formats and options still change between versions. The [release notes](CHANGELOG.md) list the changes and the known limits.

## How it works

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/previews/readme-steps-dark.svg">
  <img alt="You describe one improvement. A model writes tests, then changes a private copy. Your checks run with no network and another model reviews. If either objects, it tries again. You put the result on a branch." src="docs/previews/readme-steps-light.svg">
</picture>

* **The tests come first.** They are fixed before any change is written, and must fail on the old code where that makes sense.
* **Your files stay as they are.** Work happens in a private copy. Nothing reaches your repository until you say so. Nothing is pushed either, unless you read and confirm a [pull request](docs/49-development-workbench.md#open-a-pull-request).
* **Verified means** that the checks you allowed passed and the reviewer did not object. It does not mean that the change is right. Read it before you merge it.

In [14 live trials](docs/49-development-workbench.md#live-trials), mostly on small projects with precise goals, 13 were verified and one stopped for a good reason. That page also has harder projects, and what went wrong.

## Install

You need 64-bit x86 Linux and a Wayland session, which GNOME, KDE Plasma, Sway and Hyprland offer. X11, macOS and Windows are not supported yet.

**Ubuntu, Debian, Fedora and others** with glibc 2.35 or newer:

```sh
curl -LO https://github.com/alinaos-org/alina-formation/releases/download/v0.1.1/formation-0.1.1-x86_64-linux.tar.xz
curl -LO https://github.com/alinaos-org/alina-formation/releases/download/v0.1.1/SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS
tar xf formation-0.1.1-x86_64-linux.tar.xz
./formation-0.1.1-x86_64-linux/install.sh
```

This installs for you alone in `~/.local` and names any library that is missing. **On Ubuntu 24.04 and later,** run `sudo ./formation-0.1.1-x86_64-linux/install.sh --system` instead. Ubuntu [allows the sandbox](docs/51-install.md#the-sandbox) only then, and Formation needs it to work on your own projects.

**With Nix:**

```sh
nix profile add github:alinaos-org/alina-formation
```

There are also [modules for NixOS and Home Manager](docs/51-install.md#nixos-and-home-manager).

**Look around first.** The offline example uses made-up answers. It needs no account, contacts nobody and leaves your work alone.

```sh
formation-desktop --demo
```

## Use it on your project

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/previews/readme-home-dark.png">
  <img alt="Home, with a field for the next improvement, the open runs and what is ready" src="docs/previews/readme-home-light.png">
</picture>

1. **Connect a model.** `formation-claude connect` signs in Claude Code with your Claude subscription. Codex and [Grok Build](docs/49-development-workbench.md#use-grok-build) work too, and so do [API accounts](docs/49-development-workbench.md#use-an-api-account) of Anthropic, OpenAI, xAI, Google and three routers, each under a monthly ceiling you set. With [Ollama](docs/49-development-workbench.md#use-a-model-on-this-computer), a model on your own computer can do it.
2. **Open Formation** from your menu, or run `formation-desktop`.
3. **Choose Improve a project,** pick a Git repository and allow the checks it suggests. It uses [the compilers and test tools you already have](docs/51-install.md#checks-for-your-own-projects), for Rust, Go, Python, Node.js, and C and C++ with CMake. Another command of yours works too, and a Python or Node.js project needs no tests yet.
4. **Say in plain words what should be better,** then **Start**.
5. **Read the change.** [Ask for something different](docs/49-development-workbench.md#ask-for-changes-to-a-finished-result), or put it on a branch and merge it yourself.

### Or in a terminal

Every step also works without a window, for example over SSH.

```sh
cd ~/projects/invoices
formation setup
formation improve "Refuse a negative quantity or price, and name the line that has it."
formation show --patch
formation deliver
```

[Getting started](docs/50-getting-started.md) explains each step.

## What else it does

| | |
|---|---|
| **Works across repositories** | [One goal can change several](docs/56-several-repositories.md), tested together. The branch goes into every one it touches, or into none. Submodules are read and tested |
| **Edits with you** | [Talk with Claude Code or Codex](docs/55-edit-live.md) while it changes a private copy. Steer it while it works, comment on lines, and go back to any message |
| **Looks at what you show it** | Attach [pictures and text files](docs/49-development-workbench.md#give-a-goal-pictures-and-files) to a goal. Their location is removed, and you see what goes where before it does |
| **Follows your rules** | Approve files such as `AGENTS.md`, and [every request carries them](docs/49-development-workbench.md#follow-the-projects-own-rules) in the words you read. Close folders and require checks for every run |
| **Finds the work** | Let it [look for improvements itself](docs/49-development-workbench.md#let-formation-find-the-work). It does the ones you approve, one at a time |
| **Works through a queue** | Leave [several runs](docs/49-development-workbench.md#queue-runs-across-projects) for the night. `formation health` says whether you can leave it alone |
| **Starts when you say** | Give work [a time of day](docs/49-development-workbench.md#start-at-a-set-time), and let the computer [stay awake](docs/49-development-workbench.md#keep-the-computer-awake) for it on mains power |
| **Looks back** | [Find an earlier run](docs/49-development-workbench.md#find-an-earlier-run), [see use over time](docs/49-development-workbench.md#see-use-over-time) and [clean up old results](docs/49-development-workbench.md#clean-up-old-results) |
| **Keeps results current** | [Ask for changes](docs/49-development-workbench.md#ask-for-changes-to-a-finished-result) to a finished result, or [bring it to your newest commit](docs/49-development-workbench.md#bring-a-finished-result-up-to-date) after your project has moved on |
| **Answers your questions** | Ask [why something changed or what was not tested](docs/49-development-workbench.md#ask-a-question-about-a-result), and have the answer [read aloud on your computer](docs/48-project-controls.md#have-it-read-aloud) |
| **Compares models** | Ask Claude Code, Codex, Gemini and local Ollama models the same question, and [keep the decision with its evidence](docs/reference.md#ask-multiple-models-live) |
| **Keeps cost in view** | Subscriptions, paid API requests and local models are kept apart, each with [limits you set](docs/reference.md#set-subscription-limits) |
| **Looks at your pages** | [Open a web project's pages before and after a change](docs/57-check-pages.md) in a browser without a network. See the pictures side by side, or hear in words what changed |
| **Takes other agents** | Have [any agent that speaks the Agent Client Protocol](docs/54-other-agents-and-apps.md), such as OpenCode or Kimi Code, write or review a change in a sandbox |
| **Answers to other apps** | Let an AI app [start, follow and stop runs](docs/54-other-agents-and-apps.md#control-formation-from-another-app) over MCP, within limits you set |
| **Uses a stronger computer** | Send checks or whole runs to [another Linux computer of yours](docs/49-development-workbench.md#run-on-another-computer) over SSH. Tried with a separate Linux VM, not yet with a second physical computer |
| **Comes along on your phone** | See runs, start and approve them, read the change and get alerts on [a page your own computer serves](docs/52-phone.md). Tried in a browser the size of a phone, not yet on a real one |
| **Works without a screen** | A private voice or glasses session can [start, change, read and stop runs](docs/48-project-controls.md#development-runs). No physical glasses or microphone has been tested |
| **Looks the way you like** | 22 light and dark themes or your own colours, with [text from 90 to 175%, fonts and spacing](docs/50-getting-started.md#choose-how-it-looks) |

![The Appearance page, with a sample of work and the dark and light themes](docs/previews/readme-look.png)

The pictures on this page show the real window with a made-up project and scripted replies. [`take_pictures.py`](scripts/take_pictures.py) takes them again.

## Contribute

[Contributing](CONTRIBUTING.md) says how to report a problem and send a change. [Security](SECURITY.md) says how to report one that should stay private. [The project status](PROJECT_STATUS.md) records what was tested and what was not. The [verification commands](docs/reference.md#verify-the-preview) run without an account or a model.

Most of Formation was written by AI agents, working for its owner and under the rules in [Working on Formation](AGENTS.md).

<a id="answer-a-review-question"></a><a id="arrange-a-live-comparison"></a><a id="ask-multiple-models-live"></a><a id="back-up-and-restore-a-personal-database"></a><a id="benchmark-the-desktop-hosts"></a><a id="compare-a-claude-code-session"></a><a id="compare-a-subscription-answer"></a><a id="compare-three-saved-answers"></a><a id="explore-model-performance-offline"></a><a id="follow-up-with-one-model"></a><a id="generate-a-proposal-from-four-answers"></a><a id="native-gpui-development"></a><a id="review-consensus-and-disagreement"></a><a id="route-a-comparison-automatically"></a><a id="run-a-blind-review"></a><a id="run-the-offline-preview"></a><a id="set-subscription-limits"></a><a id="start-a-local-conversation"></a><a id="start-in-the-desktop"></a><a id="try-project-goals-offline"></a><a id="verify-a-saved-comparison-from-the-terminal"></a><a id="verify-the-preview"></a>Looking for a section that used to be on this page? It is in the [reference](docs/reference.md).

## License

[AGPL-3.0-only](LICENSE). The download includes Git, Bubblewrap and many Rust packages under [their own licenses](docs/40-native-notices.md).
