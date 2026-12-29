# Release notes

Versions follow [semantic versioning](https://semver.org). Before 1.0, a minor version may change a file format or an option, and its notes say so.

## Not yet released

* **Takes a model on your own computer.** Name `ollama` to have a model you installed in Ollama write or review a change. It needs no account, costs nothing and sends no project text away. It also works on [another computer](docs/49-development-workbench.md#run-on-another-computer) without a sign-in there.
* **Brings all finished results up to date at once,** with Ctrl P in the list of runs or `Bring everything up to date` in a private session. The list marks those that your project has moved on since. `formation refresh --all` no longer tries a result again that already failed on the same commit.

## 0.1.1 · not yet published

**Easier to start**

* **Ubuntu 24.04 and later.** The installer and `formation setup` name the one command that allows the sandbox, and it replaces the copy in your home folder. In 0.1.0 that copy stayed in the way.
* **Projects without tests.** Python and Node.js projects can start without any. A run writes the first tests for its goal.
* **Your own test command.** Any project can use one, such as `make test`, in the same sandbox. Give it in the window or with `formation checks --command "make test"`.
* **Rust without rustfmt or Clippy.** The tests alone are enough to start.

**Finished results**

* **Bring all of them up to date at once** after your project has moved on: Ctrl P in the runs list, `formation refresh --all`, or in a private voice or glasses session.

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
