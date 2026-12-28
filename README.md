# Formation by Alina

**Tell it what should be better in your project. Get back a tested change on a branch.**

Formation is a desktop app for Linux that improves software with AI models you already have. One model writes the change, another reviews it, and your own tests run in a sandbox with no network. You read the result and decide. It is free software, it keeps your data on your computer, and there is no Formation account.

![Home, with a field for the next improvement and the open runs](docs/previews/native-home.png)

> **Developer preview.** Formats and options still change between versions. No release has been published yet. Until one is, [build the download yourself](docs/51-install.md#build-the-download) or use Nix.

## Install

You need 64-bit x86 Linux and a Wayland session, which GNOME, KDE Plasma, Sway and Hyprland offer.

**Ordinary Linux**, such as Ubuntu 22.04, Debian 12, Fedora 36 or newer:

```sh
tar xf formation-0.1.0-x86_64-linux.tar.xz
./formation-0.1.0-x86_64-linux/install.sh
```

This installs for you alone in `~/.local` and names any library that is missing. Ubuntu 24.04 and later need [the system-wide install](docs/51-install.md#the-sandbox) to work on your own projects and to connect Claude Code or Codex.

**Nix**, from a checkout:

```sh
nix profile add .
```

There are also [modules for NixOS and Home Manager](docs/51-install.md#nixos-and-home-manager).

## Try it in a minute

```sh
formation-desktop --demo
```

The offline example uses made-up answers. It needs no account, contacts nobody and leaves your work alone.

## Use it on your project

1. Connect a model. `formation-claude connect` signs in Claude Code with your Claude subscription. Codex, and API accounts under a ceiling you set, work too.
2. Open **Formation by Alina** from your menu, or run `formation-desktop`.
3. Choose **+ Improve a project**, pick a Git repository and allow the checks it suggests. It uses [the compilers and test tools you already have](docs/51-install.md#checks-for-your-own-projects).
4. Say in plain words what should be better, then **Start**.
5. Read the verified change. Ask for something different, or put it on a branch. Nothing is pushed and your files stay as they are.

The same steps work in a terminal, also over SSH: `formation setup`, `formation improve "GOAL"` and `formation deliver`. See [the terminal guide](docs/50-getting-started.md#in-a-terminal).

[Getting started](docs/50-getting-started.md) explains each step. You can also let it [find the work itself](docs/49-development-workbench.md#let-formation-find-the-work) or work through a queue overnight.

## What else it does

* **Compare models.** Ask Claude Code, Codex, Gemini and local Ollama models the same question and [keep the decision with its evidence](docs/reference.md#ask-multiple-models-live).
* **Work without a screen.** Every step runs headless, and a private voice or glasses session can [read, stop and resume runs](docs/48-project-controls.md). Working [without a monitor](docs/47-monitorless-computing.md) is where Formation is heading. Physical glasses have not been tested yet.
* **Use a stronger computer.** Checks and whole runs can use [another Linux computer of yours over SSH](docs/49-development-workbench.md#run-on-another-computer). It has not been tried between two real computers yet.
* **Make it yours.** Choose from 22 light and dark themes or set your own colours, with [text from 90 to 175%, fonts and spacing](docs/50-getting-started.md#choose-how-it-looks).
* **Stay in control of cost.** Subscriptions, paid API requests and local models are kept apart, each with [limits you set](docs/reference.md#set-subscription-limits).

## Learn more

[Install, upgrade and remove](docs/51-install.md) · [Getting started](docs/50-getting-started.md) · [Reference](docs/reference.md) · [Release notes](CHANGELOG.md) · [Project status](PROJECT_STATUS.md) · [Working on Formation](AGENTS.md)

<a id="answer-a-review-question"></a><a id="arrange-a-live-comparison"></a><a id="ask-multiple-models-live"></a><a id="back-up-and-restore-a-personal-database"></a><a id="benchmark-the-desktop-hosts"></a><a id="compare-a-claude-code-session"></a><a id="compare-a-subscription-answer"></a><a id="compare-three-saved-answers"></a><a id="explore-model-performance-offline"></a><a id="follow-up-with-one-model"></a><a id="generate-a-proposal-from-four-answers"></a><a id="native-gpui-development"></a><a id="review-consensus-and-disagreement"></a><a id="route-a-comparison-automatically"></a><a id="run-a-blind-review"></a><a id="run-the-offline-preview"></a><a id="set-subscription-limits"></a><a id="start-a-local-conversation"></a><a id="start-in-the-desktop"></a><a id="try-project-goals-offline"></a><a id="verify-a-saved-comparison-from-the-terminal"></a><a id="verify-the-preview"></a>Looking for a section that used to be on this page? It is in the [reference](docs/reference.md).

## License

[AGPL-3.0-only](LICENSE). The download includes Git, Bubblewrap and many Rust packages under [their own licenses](docs/40-native-notices.md).
