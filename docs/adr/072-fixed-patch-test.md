# ADR 072 · Check a fixed policy on a disposable copy

**2026-12-23 · Accepted for offline testing only · B18 and B20 feasibility**

## Decision

Keep project execution out of the installed desktop. The [developer case](../../scripts/check_developer_case.py) supplies a three-state recovery policy and an actual patch exported by the packaged worker. Run one [fixed test](../../scripts/check_patch_boundary.py) against that fixture. There is no caller-specified command, source tree, plugin, dependency install or live client. The test treats both inputs as data.

Each case gets a new Linux namespace with no inherited environment, a 4 MiB temporary working filesystem and read-only copies of the inputs. Only the Python and Git store dependencies are mounted from the host. The fixed probe checks the status of a queued, started and completed request. The test permits writing to the disposable copy. The original source, repository metadata, application database, caller home and desktop session are absent.

Check the negative case on the original policy before accepting a pass on a patched copy. A differently edited starting file must reject the same patch. Keep [export approval](063-checked-patches.md) separate from any future grant to run a test or apply changes.

## Alternatives

An in-process assertion covers the data transformation but shares the host process and its filesystem. An ordinary worktree still shares Git state. A full developer VM can test a broader environment at greater startup cost. The fixed test complements the [diskless guest](../17-testing-and-evaluation.md#fresh-linux-guest), which exercises installation and user workflows separately.

## Evidence and consequences

In ten repeated trials the starting case failed for the expected duplicate-delivery risk. The proposed policy passed all three checks. An edited base was refused. The test reached a private loopback listener from outside the nested namespace and failed to reach it from within. Terminating the sandbox during a separate cancellation case ended all four observed processes, including a child that started a new session. Linux process descriptors verified exit. The original and the export were unchanged.

The fixture limits input bytes, CPU, address space, file size, open files and elapsed time. It does not establish containment of hostile commands, whole-tree memory and process limits, output quotas, cancellation across a machine crash, writer leases, or safe execution of arbitrary repository tests. The experiment introduces no desktop preference or execution permission. No support for macOS or Windows follows.

## Reversal trigger

Withdraw this result if the check can reach the outer listener, write either input, survive cancellation or accept stale data. Require new tests and a separate approval design before changing the fixed test into a product capability.
