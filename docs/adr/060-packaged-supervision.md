# ADR 060 · Package the native client supervision utilities

**2026-12-23 · Accepted for the Linux preview · B09, B13**

## Decision

Pin the paths to GNU `timeout` and util-linux `setpriv` and `unshare` in the [Nix worker build](../../flake.nix). [The worker](../../local/src/native.rs) uses them directly. Keep the installed providers and their authentication under the user's control. Standalone Cargo builds continue to resolve the utilities by command name. Missing helpers or kernel support must fail the affected operation.

## Evidence

In a [diskless virtual machine](../../scripts/check_fresh_vm.py), the first clean desktop rehearsal could open the subscription form but could not finish both checks. The earlier test root supplied `setpriv` while `timeout` and `unshare` were absent. The resulting package passed in a new guest with all three absent from the executable search path. Simulated clients received identical questions and the decision saved with two citations. See [the test procedure](../17-testing-and-evaluation.md#fresh-linux-guest).

## Alternatives and consequences

Requiring utilities in a login shell leaves desktop launches dependent on inherited configuration. Prepending whole tool directories would change unrelated command resolution in provider sessions. Absolute paths add package dependencies and leave client lookup and environment filtering unchanged. This does not establish the service's billing behavior or grant access to a host without working user namespaces.

## Reversal trigger

Revisit these dependencies if a supported platform supplies another tested mechanism for timed execution, network isolation and parent death handling. Require the same denial, interruption, cleanup and fresh-install evidence.
