# ADR 077 · A development workbench inside Formation

**2026-12-24 · Implemented in the Linux worker and a native run window with packaged checks · One live run on 2026-12-25 with the Claude Code subscription client · [ADR 078](078-metered-api.md) adds an API route and [ADR 079](079-run-queue.md) a queue · [ADR 080](080-delivery-and-setup.md) revises the rule on writing to the linked repository · Physical qualification, macOS and Windows open**

## Decision

Give the local worker a development workbench with its own [versioned contract](../../local/workbench.rs), its own ledger and one entry point, `formation-local --workbench`. Build it in four layers. Each layer works without the next.

1. **Linked repositories and private copies.** A project links one ordinary Git checkout. Formation reads that checkout and never writes it. Work happens in private copies under Formation's data folder, with the Git directory outside the tree. The ledger names each copy's current checkpoint and every operation restores the tree to it first. A change is a structured document that names the exact checkpoint it was written against. A stale change is refused. Rollback, history and patch export use sandboxed Git only.
2. **Owner-granted checks.** The owner saves a runner for each project: whole Nix store paths, a search path, plain environment values, small home files and named commands with ceilings for time, memory, processes, processors, output and disk. Formation runs a named check in a systemd user scope that enforces the ceilings and inside a Linux namespace with no network, no host home and no user namespaces. A supervisor inside the scope verifies the exact ceilings before anything runs. Formation ends the whole scope and confirms it is empty before it records an end. With no service manager or sandbox, nothing runs.
3. **Development runs.** A run takes a goal through thirteen journaled stages: understand, inspect, evidence, criteria, propose, apply, test, evaluate, defects, correct, compare, preserve and prepare. Replies are proposals from a person, a model or a recorded script. Formation validates each one, applies it and measures it. The acceptance criteria are frozen before any change is proposed.
4. **A grant for Formation itself.** The flake builds a [self-runner](../../flake.nix): the pinned Rust toolchain's closure, the vendored crates and three checks for the worker crate. Formation can then build, test and lint a private copy of this repository.

The desktop adds a [run window](../../desktop/gpui/src/runs/mod.rs) and no rule of its own. It sends the same requests as any headless host and shows the sentence the worker speaks. A run belongs to its worker process, which the window starts in its own process group and never ends. Closing the window does not end a run.

### What keeps a run honest

* Only the owner's granted checks can make a run verified. A reviewer can block a result. A reviewer can never rescue a failed check. Results and opinions are stored apart.
* The criteria name granted checks, add acceptance tests and protect paths. Their digest is recorded. The tests and protected paths are closed to every later change. A criterion that claims to measure the goal must fail on the original first, or nothing is frozen.
* The runner is pinned by digest when the criteria freeze. If it changes, the run stops until it is restored.
* The owner's policy bounds attempts, files, bytes and folders. A change outside it is refused and nothing runs. Every attempt starts from the frozen checkpoint.
* A reviewer must be someone other than the proposer. The default rule requires that acceptance.
* A run driven by a recorded script is labelled simulated everywhere, including speech.
* Every transition is written before the next begins. After a lost worker, a finished check result is reused and an interrupted one runs again. A stop request ends the check in progress and never claims more than it confirmed.

This record revises three earlier positions for the workbench alone. [Schema 23](../../local/src/v23.sql) says never to persist a local path. The workbench ledger stores the linked checkout's path, because a persistent project needs it. Develop applied only fixed, pre-reviewed patches. The workbench accepts a change that a model can write, because the change is validated, checkpointed and reversible. [ADR 072](072-fixed-patch-test.md) and [ADR 076](076-project-controls.md) kept execution outside the product. Execution now exists inside the two boundaries above, granted by the owner per project. The interaction contract of ADR 076 still grants no execution.

### Model replies

A waiting run can ask one of the owner's subscription clients for its reply. The [consult step](../../local/src/workbench/consult.rs) is the only place a run meets a model.

* **Same route as a blind review.** The request goes through the native client with no tools, one turn and no saved session. It passes the owner's subscription settings, daily limits and included-usage check first. [ADR 078](078-metered-api.md) later added a separate metered route that the owner turns on.
* **Asked for, capped and counted.** Only a trusted host sends `consult`. Each run has a cap on model requests. A request is counted and journaled before it leaves.
* **Strict and never repeated.** The reply must be one JSON answer. Anything else is refused whole. A request that did not move the run is not sent again.
* **Still only a proposal.** The answer goes through the same policy, frozen criteria and owner's checks as a typed reply. The engine receives it through a closure and knows no provider.
* **Attested names.** The record marks replies Formation obtained itself. The client and model that proposed a change cannot review it.
* **Uncertain outcomes are said.** After a stop or a lost worker Formation states that the request's usage is not known. Resume never asks a model.

## Alternatives

* **Git worktrees of the user's checkout.** They share the object store, hooks and configuration with the user's repository. A worktree coordinates writers. It is not a security boundary.
* **Running checks directly as the user.** Project code would see credentials, personal files and the network.
* **Containers or virtual machines.** They need images, a daemon or more startup time. Namespaces plus a cgroup scope meet the stated limits with what a NixOS desktop already has. A stronger boundary can replace the runner later without changing the contract.
* **Letting the implementing model report success.** A model can then change the measure. Formation runs the checks itself.
* **One table in the conversation database.** A long check would hold the conversation writer and a schema change would touch every profile.
* **Free-form shell commands in a run.** The owner could not review what may execute. Checks are named and saved ahead of time.
* **Any command as the model.** A configured program could answer requests. It would bypass the subscription limits, the included-usage check and the separation of billing routes.
* **A metered API for replies.** Left out at first because the owner chose subscriptions and there was no API budget. [ADR 078](078-metered-api.md) replaces this on 2026-12-25.
* **Repairing a model's reply.** Searching text for something that looks like an answer lets a model smuggle one past its own caveats. Formation takes one exact answer or none.

## Evidence

Six packaged checks cover the layers on one NixOS host with synthetic repositories: [copies](../../scripts/check_workbench.py), [checks](../../scripts/check_runner.py), [runs](../../scripts/check_cycle.py) and the [run window](../../scripts/check_runs_ui.py), [model replies](../../scripts/check_consult.py) with synthetic clients and [session controls](../../scripts/check_controls.py). They cover success, failure, refusal, stale state, concurrent writers, stop, a killed worker, time, memory, process, output and disk ceilings, hidden folders, deletion and removal. The [self-development record](../benchmarks/2026-12-24/self-development-verification.json) shows the packaged worker completing one run on a disposable clone of this repository. Its replies were recorded ahead of time. No model was called. See [chapter 49](../49-development-workbench.md#verification).

These results are local software evidence on one host. No independent security assessment has been performed.

## Consequences

* **Platform.** The runner needs Linux, a systemd user manager, unprivileged user namespaces and a Nix store. The systemd client comes from the computer, not the package. macOS and Windows have no runner. Links, copies and runs without checks have not been tried there.
* **The sandbox is the tested boundary.** A private copy alone is not one. Roots are whole Nix store paths. Runner environment values and home files are visible to project code, so they must never hold a secret.
* **Disk is polled.** The disk ceiling is checked about twice a second against apparent size. Overshoot is bounded by write speed over that interval. A kept cache carries state between checks in one copy. Formation discards it after any check it had to end, because a build killed midway left files the next build could not replace. That costs a full rebuild after each stop.
* **Change format.** A change writes or deletes whole UTF-8 text files of up to the documented sizes. It cannot create links, submodules or files under `.git`. A patch with non-UTF-8 text cannot be shown.
* **A measure can still be gamed around its edges.** A change may alter build configuration or a test harness outside the protected set. The owner's closed folders, protected paths and the independent review are the defences. Formation does not yet prove that a named acceptance test ran.
* **Labels are recorded, not authenticated.** Formation records who answered each request. The host that routes requests to people and models must assign those labels. A model must never be allowed to send workbench actions itself. Saving a runner is an owner action.
* **One driver per run.** A run holds its copy while a check executes. Other copies and conversations stay usable. A stop reaches a running check within about two seconds.
* **Integration stays with the owner.** A verified run ends with a preserved patch and its evidence. Formation does not write the linked repository, commit to it or publish anything.
* **A model reply sends project text away.** A consult sends the request, with the excerpts, check output or patch it carries, to the chosen provider. The owner allowed selected personal project data on chosen providers. Formation says what will be sent before the window sends anything.
* **A model can write its own measure.** The same client may propose the criteria and the change. The criteria are frozen first and must fail before the change, and a different client or model must review. That limits the risk. It does not remove it.
* **No live model has answered a run.** The consult step was checked with synthetic clients. Formation executes the development workflow, and whether a real model can carry it is not shown. Formation is not shown to be self-hosting until a live run succeeds.

## Revisit when

Revisit after the first live model run, before a run asks a model with no person starting it, before any run may write the linked repository, before checks get network access or credentials, and before runners exist for another operating system. Replace the sandbox if a check can observe or change anything outside its copy, cache and scratch folders, or if a ceiling can be exceeded without the check ending. Withdraw the verified state if a run can reach it with a failed check, a changed criterion or a changed runner.
