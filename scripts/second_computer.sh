#!/usr/bin/env bash
# Build the VM of second_computer.nix and use it as another computer.
# Needs KVM, ./result, ./result-tools and about 2 GB of free memory. The VM's
# disk and keys are in a temporary folder that is removed at the end.
#
# With one or two GGUF files of models, Ollama in the VM serves them and they
# answer runs there. The VM then has 4 GB of memory, or 2.5 GB more than the
# larger model. The record goes to the folder in FORMATION_TRIAL_OUT, if it is set.
set -euo pipefail
models=()
for file; do models+=("$(realpath -e "$file")"); done
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
ssh-keygen -q -t ed25519 -N "" -C synthetic -f "$work/admin"
own=false try=try_second_computer.py memory=2048 disk=6144
if (( ${#models[@]} )); then
  own=true try=try_own_model.py memory=4096 disk=12288
  for file in "${models[@]}"; do
    size=$(( $(stat -c %s "$file") / 1048576 ))
    (( size + 2560 <= memory )) || memory=$(( size + 2560 ))
    # A model is there twice while Ollama takes it in.
    disk=$(( disk + 2 * size ))
  done
fi
flock /tmp/formation-build.lock nix build --max-jobs 1 --cores 6 --impure --out-link "$work/vm" --expr \
  "import ./scripts/second_computer.nix { flake = \"git+file://$PWD\"; key = $work/admin.pub; models = $own; memory = $memory; disk = $disk; }"
flock /tmp/formation-checks.lock result-tools/bin/python3 -B \
  "scripts/$try" result "${models[@]}" "$work/admin" "$work"/vm/bin/run-*-vm
