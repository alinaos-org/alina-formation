# 50 · Getting started

This page takes you from an installed Formation to a tested change on a branch of your own project. It needs Linux with Nix, a Wayland session, unprivileged user namespaces and a systemd user session. macOS and Windows cannot run the checks yet.

## Install

[Install](51-install.md) covers the Linux download, NixOS and Home Manager. The download can run the offline example and compare models without Nix, but [not yet a project's checks](51-install.md#what-the-download-cannot-do-yet). With Nix, add the package from a checkout to your user profile.

```sh
nix profile add .
```

This gives you the **Formation by Alina** menu entry and three commands. `formation-desktop` opens the window. `formation-local` is the headless worker. `formation-claude` connects Claude Code. On NixOS you can instead add this flake's `packages.x86_64-linux.default` to your own packages.

To try it without installing, run `nix build .` and use the programs in `result/bin`.

To upgrade, close Formation, update the checkout and run `nix profile upgrade --all` or rebuild your system. The first start after an upgrade that changes the library [keeps a private copy of the old one](#upgrades-and-going-back).

## Connect someone to answer

Formation does not include a model. It asks one you already have, and only after you confirm what will be sent.

| Route | How to connect it | Cost |
|---|---|---|
| Claude Code | Run `formation-claude connect` and sign in. Formation keeps this sign-in apart from your usual one | Your subscription's included use, inside [daily limits you set](reference.md#set-subscription-limits) |
| Codex | Sign in on the [subscription page](reference.md#ask-multiple-models-live) | The same |
| Anthropic or OpenAI API | Open **API accounts** in the run window. Give the full path of a private key file and a monthly ceiling | Money for each request, held against your ceiling first |

One route is enough. Two different models are better, because the reviewer must not be the model that wrote the change.

## The first page

**Formation by Alina** opens on **Start**. It lists what is ready, what a run still needs and the runs you already have. **F5** reads it again. **Offline example** opens the scripted demonstration, which never touches your work.

The same report is available without a screen.

```sh
echo '{"v":1,"action":{"action":"ready"}}' | formation-local --workbench
```

## Improve a project

1. Choose **+ Improve a project** and give the folder of a Git repository. **New project** names it after the folder. Commit your work first, because a run starts from the current commit.
2. Read the suggested checks. Formation looks for Rust, Go, Python and Node.js tests in the folder and two levels below it, and uses tools already on this computer. If a project needs outside packages, **Copy what it needs** (**Ctrl+Shift+K**) puts the ones you already downloaded into the Nix store. Nothing is downloaded. The same button chooses versions for a Rust library that commits no `Cargo.lock`. Fetch missing ones yourself first, for example with `cargo fetch`, `go mod download`, `npm ci` or a `.venv`.
3. Allow the checks. They will run in a sandbox with no network, under limits of time and memory.
4. Describe one improvement in plain words. Say what should be true afterwards, including what must be refused or stay the same.
5. Choose **Start**, read what will be sent and to whom, and confirm. A run usually asks four to eight times. **Ctrl+.** stops it and **Ctrl+R** resumes it.
6. When the run is verified, read the change under **Review details**. **Ctrl+P** offers to put it on a new branch, and **Ctrl+Shift+P** confirms. Your files, current branch and other branches stay as they are, and nothing is pushed.
7. Merge the branch yourself when you are satisfied. The window shows the command and can copy it.

**Verified** means the checks you allowed passed and the reviewer did not object. It does not mean that the change is right. The [live trials](49-development-workbench.md#live-trials) show how often it was.

For a larger goal, press **Ctrl+S** before you start. A model proposes a few parts, you change or accept them with **Ctrl+Shift+S**, and each is done and checked on top of the last. See [split a larger goal](49-development-workbench.md#split-a-larger-goal).

Not sure what to improve? Press **Ctrl+F** and let Formation [find the work itself](49-development-workbench.md#let-formation-find-the-work). It names what it would change and why, and does what you approve, one improvement at a time. It can also do this every night, and [go on by itself](49-development-workbench.md#go-on-after-a-restart-and-repeat) after a restart, if you turn that on.

To leave several runs going, use **Add to queue** and open the queue with **Ctrl+J**. For the headless form of every step, see [the development workbench](49-development-workbench.md). A [voice or glasses session](48-project-controls.md#development-runs) can read a run, stop or resume it, start its proposed parts, put a verified change on a branch, and read or stop the queue.

## If something does not work

| What you see | What to do |
|---|---|
| No checks are suggested | The project has no tests that Formation recognizes, or their tool is not installed. Give the checks yourself with [`save_runner`](49-development-workbench.md) |
| "Some packages are missing" or a check cannot find a package | Fetch the packages with the project's own tool, then use **Copy what it needs** again |
| Checks fail before any change | Formation tries them first and asks no model until the setup works. Run the same command in the project to see the cause |
| The runner changed | The project's dependencies or tools moved since you allowed the checks. Suggest and allow them again |
| A request is reported as uncertain | Formation cannot tell whether the provider received it, and it does not send it again. Check the provider's usage page before you continue |
| Checks need a systemd user session | Sign in to a normal desktop or `loginctl enable-linger` for a headless account |

## Upgrades and going back

Formation keeps your library in `~/.local/share/formation`. Before it changes the library's format, it saves `before-upgrade-NAME-vN.sqlite3` in that folder and refuses to upgrade if it cannot. The copy is replaced at the next upgrade and removed after 14 days. To keep one longer, or to move to another computer, [make your own backup](reference.md#back-up-and-restore-a-personal-database). An older build cannot open a library that a newer one has upgraded.

Copies hold your conversations in plain text. Packages copied into the Nix store can be read by every account on the computer, so do not use that step for a project with private packages.
