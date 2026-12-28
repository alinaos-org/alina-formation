# 096 · Checks with the system's own tools, without Nix

**Date:** 2026-12-27 · **Status:** implemented. Extends [077](077-development-workbench.md), [080](080-delivery-and-setup.md) and [090](090-distribution.md)

## Context

A check runs in a sandbox that holds only what its grant names. Every name had to be a whole Nix store path. A person who installed the [download](../51-install.md) on Ubuntu, Debian or Fedora could therefore open Formation, compare models and link a repository, and then not improve it. That is the main thing Formation is for.

## Decision

A grant may name four kinds of read-only folder, and nothing else.

| Root | Why it is safe to show |
|---|---|
| A whole Nix store path | As before |
| `/usr`, whole | The system's software. On a system whose `/bin` and `/lib` lead into `/usr`, as on the three tried. It holds no personal files |
| One version of a language tool: a Rustup toolchain, or a version from nvm, uv or pyenv | One folder of that tool. Never the home folder, or the installer's own folder with its settings |
| Packages Formation gathered for this project | Copied by Formation, as with Nix |

* **The sandbox is otherwise the same.** No network, no home folder, no devices, no new privileges, the same enforced limits, and a refusal when any of it cannot be confirmed. `/etc` is still Formation's own, with two files of the system added read-only: the choice between alternative programs and the list of library locations.
* **The folder must be what its name says.** At saving and again before each check, Formation refuses a root that is a link, that another account could have replaced, or that is Formation's own folder for something else.
* **A program must be inside a named root,** after every link is followed. A program in `/usr/bin` that leads elsewhere is not offered.
* **Rustup's stand-in programs are not used.** They look for the real ones in the home folder. Formation reads Rustup's default version and names that toolchain.
* **Nix comes first.** Where a program on the search path leads into the store, nothing changes.
* **Without Nix, outside packages stay in Formation's own folder.** Only the owner's account can read them there. In the Nix store every account can. Formation keeps those the saved grant names and removes older ones the next time it copies.

## Alternatives

* **Only the files each program needs.** Formation would have to follow libraries, headers, plug-ins and scripts for every compiler. A missing one would look like a failing test.
* **Ask people to install Nix.** That was the state before. It is a large step for someone trying a program.
* **Carry compilers in the download,** or run checks in a container image. Large, soon out of date, and not the versions the project is built with.
* **Name any folder the owner likes.** One wrong line in a runner file would show a home folder to project code.

## Consequences

* **The tools are not pinned.** A store path never changes. `/usr` changes with a system update, so a check can give another result after one, with the same grant. Formation runs the checks on the untouched code at the start of each run, which shows such a change before a model is asked.
* A check can see which software is installed, and a tool folder's path contains the account's name. Both can appear in a check's output, and output can be sent to a model.
* `/usr/local` is part of `/usr`. Do not keep secrets there.
* Tools in `/opt` or in snaps are not found. The suggestion says which program is missing.
* The user's systemd session must be allowed to limit memory, tasks and processor time. Debian 13, Fedora 43 and Ubuntu 24.04 allow it as installed. Where a system does not, the check is refused, not run without the limit. Older versions were not tried.

**Revisit when** a common installer is missing from the list, or a distribution keeps programs outside `/usr`.

## Evidence

[A trial](../../scripts/check_system_tools.py) on clean systems with systemd and no Nix, from the download to passing checks. A project test inside the sandbox looks for a private file, host settings, the network, a writable system folder and a new user namespace, and must find none. GitHub runs it for each pull request. The [existing sandbox check](../../scripts/check_runner.py) covers the Nix case, limits and stops.
