# ADR 080 · Deliver a verified change and prepare real projects

**2026-12-27 · Implemented in the Linux worker and the desktop · Checked with synthetic replies, and on live trials recorded in [chapter 49](../49-development-workbench.md#live-trials)**

This revises [ADR 077](077-development-workbench.md), which said that Formation never writes to the linked repository.

## Context

Formation could take a goal to a verified patch, and then left the owner to export and apply it. It could test only projects with no outside packages, because a check has no network and sees Nix store paths alone. The window opened on a scripted demonstration. Each was a reason not to use it for real work.

## Decision

* **One new branch, after confirmation.** The owner can put a verified change on a new local branch. Formation adds one commit whose parent is the commit the run started from, and one branch that did not exist. It never touches the working files, the index, the current branch or any other branch. It runs no hook and pushes nothing. A model cannot ask for it.
* **Outside packages come from this computer.** When the owner asks, Formation copies packages that the project's own tools already downloaded into the Nix store: Rust crates, Go modules, a Python environment or `node_modules`. It downloads nothing. The grant then names exact store paths, as it does for every other tool.
* **A Rust library may leave out its lock file** (added 2026-12-27). Many published libraries do not commit one, and Formation used to refuse to test them. It now chooses versions in its own copy of the commit, from the crates on this computer, and copies those. The checks run without `--locked`, but see one version of each crate, so they always choose the same ones. The linked repository does not change, and the offer says which versions are used.
* **Try the checks before asking a model.** A run measures the untouched project first. If the setup itself fails, the run stops before it spends a request.
* **Accept edits to part of a file.** A reply may replace one exact passage. The passage must occur once, or the change is refused.
* **Open on real work.** The first page shows what is ready and what a run still needs. The scripted example opens only when asked for.
* **Copy before an upgrade.** The library is copied before its format changes. If the copy cannot be made, there is no upgrade.

## Alternatives

* **Merge for the owner.** Checks can be incomplete, so a person should decide what enters the working branch.
* **Write into the owner's files.** It could mix with unfinished work.
* **Give checks a network.** A build script could then send project text anywhere.
* **Mount the host's package folders.** They change while a check runs, and they can sit beside credentials.
* **Fetch missing packages.** That runs a download on the owner's behalf from a list a project controls. The owner runs the project's own tool instead.

## Consequences

* The Nix store is readable by every account on the computer. Private packages should not be copied there. The guide says so.
* Copies use disk space until the project's link is removed and the store is cleaned.
* Compiled Python packages can need system libraries. [ADR 086](086-system-libraries-for-python-packages.md) finds the common ones. One folder of Python packages and one of Node.js packages is supported for each project.
* A branch can be behind the current one. The window says when the repository has moved on.

**Reconsider** if owners merge delivered branches without reading them, if copied packages take too much space, or if projects commonly need several package folders.
