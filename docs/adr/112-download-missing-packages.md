# 112 · Download missing packages when the owner agrees

**Date:** 2026-12-31 · **Status:** implemented in Linux preview. Extends [080](080-delivery-and-setup.md) and [093](093-real-projects.md)

## Context

Formation only used packages that were already on the computer, and said so as a promise. A fresh checkout usually has none, so the owner had to fetch them by hand before the first run. Two published projects waited days for that. A lock file already says exactly which packages are needed and what each must contain.

## Decision

* **Offer, then ask.** The offer gives the number of packages, the folders, the registry and how many have an install script. It names one exact lock file. If the lock file changes before the owner agrees, the download is refused and offered again. `--yes` does not include it.
* **Only public registries and checksums.** Every package must have a checksum in the lock file and come from npm's registry, crates.io, Go's proxy or PyPI. Otherwise nothing is downloaded, and the first package that does not fit is named.
* **Nothing in a package runs.** npm gets `--ignore-scripts`, uv gets `--no-build`, and `cargo fetch` and `go mod download` build nothing.
* **The package tool runs in the sandbox, with the network.** It sees a copy of the commit and an empty folder. It does not see the home folder, sign-ins or the project's own registry settings. It has limits of 20 minutes and 6 GiB, and can be stopped.
* **The result stays apart.** It goes to Formation's own folder, never into the repository or the owner's caches, and is removed when the project is unlinked. Checks still run without a network.
* **A mirror comes only from Formation's own environment,** never from the project.

## Alternatives

* **Run the project's own install command.** That runs code from every package, with a network, before anyone has looked at it.
* **Give the checks a network.** Code that a model wrote could then send the project away.
* **Download without asking.** It uses the owner's connection and disk, and tells a registry which packages a project uses.
* **Read private registries.** They need sign-ins, which Formation does not take from other tools.

## Consequences

Packages that build something when they are installed may not work, and the tests that need them fail. Formation can then leave those tests out. While a download runs, the package tool can reach any address, so the limit to one registry rests on the lock file's checks and the tool's options, not on the sandbox. pnpm, Yarn and Poetry lock files are not read.

**Reversal trigger:** a download that runs code from a package, reaches the owner's files, or takes a package the lock file does not name.

## Evidence

[`check_fetch.py`](../../scripts/check_fetch.py) uses a server on the same computer in place of the four registries. [The trial with real packages](../benchmarks/2026-12-31/node-projects.json) has one project from npm's registry.
