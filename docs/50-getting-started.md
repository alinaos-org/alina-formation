# 50 · Getting started

This page takes you from an installed Formation to a tested change on a branch of your own project. It needs Linux with Nix, unprivileged user namespaces and a systemd user session. The window also needs a Wayland session. Every step works [in a terminal](#in-a-terminal) too, also over SSH. macOS and Windows cannot run the checks yet.

## Install

[Install](51-install.md) covers the Linux download, NixOS and Home Manager. The download needs no Nix. It checks a project with [the tools you already have](51-install.md#checks-for-your-own-projects). With Nix, add the package from a checkout to your user profile.

```sh
nix profile add .
```

This gives you the **Formation by Alina** menu entry and these commands. `formation` does every step in a terminal. `formation-desktop` opens the window. `formation-claude`, `formation-codex` and `formation-grok` sign a subscription client in. `formation-phone` serves [the page for your phone](52-phone.md), once you turn it on. `formation-local` is the headless worker behind all of them. On NixOS you can instead add this flake's `packages.x86_64-linux.default` to your own packages.

To try it without installing, run `nix build .` and use the programs in `result/bin`.

To upgrade, close Formation, update the checkout and run `nix profile upgrade --all` or rebuild your system. The first start after an upgrade that changes the library [keeps a private copy of the old one](#upgrades-and-going-back).

## Connect someone to answer

Formation does not include a model. It asks one you already have, and only after you confirm what will be sent.

| Route | How to connect it | Cost |
|---|---|---|
| Claude Code | Run `formation-claude connect` and sign in. Formation keeps this sign-in apart from your usual one | Your subscription's included use, inside [daily limits you set](reference.md#set-subscription-limits) |
| Codex | Run `formation-codex login` and sign in | The same |
| Grok Build | Run `formation-grok connect` and sign in. One plan offers models of several makers | Your plan's included use. Formation stops before [pay-as-you-go could begin](49-development-workbench.md#use-grok-build) |
| An API of Anthropic, OpenAI, xAI or Google, or a router | Open **API accounts** on the **Runs** page, or use `formation account`. Give the full path of a private key file and a monthly ceiling | Money for each request, held against your ceiling first |
| Ollama, on this computer | Start it with `OLLAMA_NO_CLOUD=1` and a model in it. [Use a model on this computer](49-development-workbench.md#use-a-model-on-this-computer) | Nothing, and no project text leaves the computer. Small models fail more often |

One route is enough. Two different models are better, because the reviewer must not be the model that wrote the change.

## The first page

**Formation by Alina** opens on **Home**. Type what it should work on and choose **Continue** to see the settings of that run. Nothing starts yet. Below it are open runs and what a run still needs. The next step has its own button, and each way to connect a model shows its command. **F5** reads the page again.

The column on the left leads to every page and folds down to icons. **F1** opens a list of places and actions that you can search by name. **Offline example** opens the scripted demonstration, which never touches your work.

![The list of places and actions that F1 opens](previews/native-places.png)

The same report is available without a screen. Type `formation`.

## Choose how it looks

Open **Appearance** at the bottom of the left column, or start with `formation-desktop --appearance`. Follow the system or stay light or dark, then choose a theme, an accent, contrast, density, corners, text size and fonts. Each choice shows at once.

![The Appearance page, with a sample of work and the dark and light themes](previews/native-appearance.png)

Everything is kept in `~/.config/formation/appearance.json`. Without a display, edit that file. Formation reads it when it starts and when its window becomes active.

```json
{"mode": "dark", "dark": "Catppuccin Mocha", "text": 125}
```

Your own theme is a file in `~/.config/formation/themes/`. It gives ten colours. Formation derives the others and corrects any pair that would be hard to read. A file that cannot be read is left out.

```json
{
  "name": "Harbour night", "dark": true,
  "bg": "#101418", "rail": "#0b0e11", "ink": "#e6ebf0", "accent": "#6cb6ff",
  "good": "#7bd88f", "warn": "#e5c07b", "bad": "#f07178", "info": "#82aaff",
  "violet": "#c792ea", "warm": "#f78c6c"
}
```

## Improve a project

1. Choose **+ Improve a project** and give the folder of a Git repository. **New project** names it after the folder. Commit your work first, because a run starts from the current commit.
2. Read the suggested checks. Formation looks for Rust, Go, Python and Node.js tests in the folder and two levels below it, and for C and C++ tests that CMake runs from the top, and uses tools already on this computer. If a project needs outside packages, **Copy what it needs** (**Ctrl+Shift+K**) puts the ones you already downloaded into the Nix store, or into Formation's own folder if you have no Nix. Nothing is downloaded. The same button chooses versions for a Rust library that commits no `Cargo.lock`. If some are not on this computer, **Download what it needs** (the same keys) offers to [download them](49-development-workbench.md#download-missing-packages) and says how many and from where. Nothing is downloaded before you choose it. You can also fetch them yourself, for example with `cargo fetch`, `go mod download`, `npm ci` or a `.venv`.
3. No tests yet? For Python and Node.js that is fine. A run begins by writing the first tests for its goal, and the suggested check runs them from then on.
4. Allow the checks. They will run in a sandbox with no network, under limits of time and memory.
5. Describe one improvement in plain words. Say what should be true afterwards, including what must be refused or stay the same.
6. Choose **Start**, read what will be sent and to whom, and confirm. A run usually asks four to eight times. **Ctrl+.** stops it and **Ctrl+R** resumes it.
7. When the run is verified, its page shows the change, file by file. **Review details** adds the criteria, every attempt and the journal. **Ctrl+P** offers to put it on a new branch, and **Ctrl+Shift+P** confirms. Your files, current branch and other branches stay as they are, and nothing is pushed. The same keys take the branch back while it is as Formation made it.
8. Not quite right? Press **Ctrl+K**, say what should be different and press **Ctrl+Enter**. A new run starts [from this result](49-development-workbench.md#ask-for-changes-to-a-finished-result), and this one stays as it is.
9. Merge the branch yourself when you are satisfied. The window shows the command and can copy it. If the project is on GitHub, **Ctrl+H** offers [a pull request](49-development-workbench.md#open-a-pull-request) in its place. It shows everything it would send and asks first.

**Verified** means the checks you allowed passed and the reviewer did not object. It does not mean that the change is right. The [live trials](49-development-workbench.md#live-trials) show how often it was.

For a larger goal, press **Ctrl+S** before you start. A model proposes a few parts, you change or accept them with **Ctrl+Shift+S**, and each is done and checked on top of the last. See [split a larger goal](49-development-workbench.md#split-a-larger-goal).

Not sure what to improve? Press **Ctrl+F** and let Formation [find the work itself](49-development-workbench.md#let-formation-find-the-work). It names what it would change and why, and does what you approve, one improvement at a time. It can also do this every night, and [go on by itself](49-development-workbench.md#go-on-after-a-restart-and-repeat) after a restart, if you turn that on.

To leave several runs going, use **Add to queue** and open the queue with **Ctrl+J**. The same steps are described [in a terminal](#in-a-terminal) below, and as JSON in [the development workbench](49-development-workbench.md#use-it-without-a-display). A [voice or glasses session](48-project-controls.md#development-runs) can read a run, stop or resume it, start its proposed parts, put a verified change on a branch, and read or stop the queue.

## In a terminal

`formation` does the same without a window. Everything here works over SSH. It shows what it is about to do and asks before it sends project text, allows a check, changes your repository or removes something.

```sh
cd ~/projects/calculator
formation setup
```

`setup` checks this computer, connects a model, links the repository and shows the checks it suggests. It skips what is done, so you can run it again. A sign-in prints an address that you can open on another device.

```sh
formation improve "Refuse a negative amount with a clear error"
```

Read who answers, who reviews and how many requests the run may make, and type `y`. Each step is shown as it happens. **Ctrl+C** or a lost connection does not stop the run. `formation status --follow` shows it again and `formation stop` ends it.

```sh
formation show            # the checks, the review and the requests
formation show --patch    # only the change
formation deliver         # put it on a new branch
git merge BRANCH          # the command it prints, when you are satisfied
```

`formation undo` takes the branch back and keeps the change, as long as nothing was added to the branch and no worktree is on it. What you merged stays merged.

| To do this | Type |
|---|---|
| Show a wrong screen or a log with the goal | `formation improve --attach wrong.png "GOAL"` |
| Split a larger goal, read the parts and start them | `formation improve --split 4 "GOAL"`, `formation parts`, `formation parts --start` |
| Let Formation find the work | `formation shift`, then `formation parts --start` |
| [Let one goal change another repository too](56-several-repositories.md) | `formation repositories ../web` |
| [Talk with an agent while it edits](55-edit-live.md) | `formation chat "WHAT YOU WANT"` |
| Ask why something changed, or what was not tested | `formation ask "WHAT WAS NOT TESTED?"` |
| Ask for changes to a finished result | `formation revise "WHAT TO CHANGE"`, or `--on FILE:LINE="COMMENT"` |
| Bring a finished result to your newest commit | `formation refresh`, or `--all` for every one |
| Give one goal to two models and keep the best tested change | `formation improve --race claude,codex "GOAL"` |
| Keep the other model's change instead | `formation keep 2` |
| Leave improvement 2 out of finished work | `formation leave-out 2` |
| Go on with a run that stopped or waits | `formation resume` |
| Leave several runs going | `formation improve --queue "GOAL"`, then `formation queue start` |
| Repeat a shift every night | `formation shift --alone --every day`, then `formation queue background on` |
| See whether it can be left alone | `formation health` |
| Choose who answers and reviews | `--answers claude:MODEL --reviews codex` |
| Use a model on this computer | `--answers ollama:MODEL --reviews ollama:OTHER` |
| Let Formation choose for each request | `--answers auto`. It uses [your signed-in subscriptions](49-development-workbench.md#let-formation-choose-the-model) |
| Prefer a model for one kind of work | `--prefer survey=grok-5`, with `auto` |
| Use [another computer](49-development-workbench.md#run-on-another-computer) of yours | `formation computer add`, then `formation send COMPUTER` |
| See [what a page looks like](57-check-pages.md) before and after a change | `formation checks --pages` |
| Use [your phone or a browser](52-phone.md) | `formation phone on`, then `formation phone pair` |
| Follow the project's own rules | `formation rules` shows files such as `AGENTS.md`, and `--approve` follows them after you read them. [More](49-development-workbench.md#follow-the-projects-own-rules) |
| Read or change checks | `formation checks`, `formation checks --suggest`, with missing packages `formation checks --download`, or your own with `formation checks --command "make test"` |

A command takes the project of the folder you are in and its latest run that fits. Name others with `--project` and the first characters of a run's number. `formation help COMMAND` and `man formation` have every option. For scripts, `--json` writes one object on each line and `--yes` confirms. The exit code is 0 for a verified change, 3 when a run waits for you, 4 when it was not verified, 5 when it stopped and 6 while it is still on another computer.

If your computer ends every process when you log out, a run ends with it. Use the queue with `formation queue background on` there.

## If something does not work

| What you see | What to do |
|---|---|
| No checks are suggested | Formation knows Rust, Go, Python, Node.js, and C and C++ with CMake. For anything else, give the command that tests your project, such as `make test`, under the suggested checks (**Ctrl+Shift+D**) or with `formation checks --command "make test"`. It passes when it ends with 0. A [runner file](49-development-workbench.md) sets everything yourself |
| "Some packages are missing" or a check cannot find a package | Fetch the packages with the project's own tool, then use **Copy what it needs** again |
| Checks fail before any change | Formation tries them first and asks no model until the setup works. Run the same command in the project to see the cause |
| The runner changed | The project's dependencies or tools moved since you allowed the checks. Suggest and allow them again |
| A request is reported as uncertain | Formation cannot tell whether the provider received it, and it does not send it again. Check the provider's usage page before you continue |
| "Formation's saved development work is damaged" | **Home** offers **Go back to the last copy…**, or use `formation health --repair`. It goes back to the last daily copy and pauses the queue. The damaged file is kept for two weeks, and your projects are not touched |
| Checks need a systemd user session | Sign in to a normal desktop or `loginctl enable-linger` for a headless account |

## Upgrades and going back

Formation keeps your library in `~/.local/share/formation`. Before it changes the library's format, it saves `before-upgrade-NAME-vN.sqlite3` in that folder and refuses to upgrade if it cannot. The copy is replaced at the next upgrade and removed after 14 days. To keep one longer, or to move to another computer, [make your own backup](reference.md#back-up-and-restore-a-personal-database). An older build cannot open a library that a newer one has upgraded.

Copies hold your conversations in plain text. Packages copied into the Nix store can be read by every account on the computer, so do not use that step for a project with private packages.
