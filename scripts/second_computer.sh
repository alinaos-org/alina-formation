#!/usr/bin/env bash
# Build the VM of second_computer.nix and use it as another computer.
# Needs KVM, ./result, ./result-tools and about 2 GB of free memory. The VM's
# disk and keys are in a temporary folder that is removed at the end.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
ssh-keygen -q -t ed25519 -N "" -C synthetic -f "$work/admin"
nix build --impure --out-link "$work/vm" --expr \
  "import ./scripts/second_computer.nix { flake = \"git+file://$PWD\"; key = $work/admin.pub; }"
flock /tmp/formation-checks.lock result-tools/bin/python3 -B \
  scripts/try_second_computer.py result "$work/admin" "$work"/vm/bin/run-*-vm
