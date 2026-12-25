#!/usr/bin/env bash
# Use an isolated display profile and loopback only. Refuse a networked fallback.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ ! -x result/bin/formation-desktop || ! -x result/bin/formation-local || ! -x result-tools/bin/python3 ]]; then
  echo "Build the desktop and preview tools first." >&2
  echo "nix build . && nix build .#bench-tools -o result-tools" >&2
  exit 1
fi
exec unshare -Un --map-current-user --keep-caps bash -ec '
  ip link set lo up
  exec result-tools/bin/python3 -Bu scripts/score_demo.py
'
