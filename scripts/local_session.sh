#!/usr/bin/env bash
# Use an existing Qwen3 Safetensors snapshot. Never touch the user's Ollama store.
set -euo pipefail
cd "$(dirname "$0")/.."
# Build outside the network namespace. Only the two local processes run inside it.
mode=desktop
live=no
other=
while (( $# )); do
  case "$1" in
    --test) mode="test" ;;
    --score) mode="score" ;;
    --benchmark) mode="benchmark" ;;
    --schedule) mode="schedule" ;;
    --choices) mode="choices" ;;
    --positions) mode="positions" ;;
    --live) live=yes ;;
    --compare)
      other=${FORMATION_COMPARE_GGUF:-target/projects/qwen2.5-0.5b-instruct-q4_k_m.gguf}
      [[ -f "$other" ]] || { echo "Set FORMATION_COMPARE_GGUF to a trusted local GGUF file." >&2; exit 2; }
      if [[ -z ${FORMATION_COMPARE_GGUF:-} ]]; then
        echo "74a4da8c9fdbcd15bd1f6d01d621410d31c6fc00986f5eb687824e7b93d7a9db  $other" | sha256sum -c -
      fi
      other=$(realpath "$other")
      ;;
    *) break ;;
  esac
  shift
done
if [[ ${1:-} != "--isolated" ]]; then
  if [[ $live == yes && $mode != desktop ]]; then echo "Use --live separately from offline tests." >&2; exit 2; fi
  if [[ ( $mode == score || $mode == benchmark || $mode == schedule || $mode == choices || $mode == positions ) && ( -z $other || -n ${FORMATION_COMPARE_GGUF:-} ) ]]; then
    echo "Use --$mode --compare with the default two local models." >&2
    exit 2
  fi
  if [[ $# == 0 ]]; then
    shopt -s nullglob
    set -- "${HF_HOME:-$HOME/.cache/huggingface}"/hub/models--Qwen--Qwen3-0.6B/snapshots/*
  fi
  if [[ $# != 1 || ! -d "$1" ]]; then
    echo 'Usage: scripts/local_session.sh [--test|--live|--score|--benchmark|--schedule|--choices|--positions] [--compare] /path/to/local/Qwen3-0.6B-snapshot' >&2
    exit 2
  fi
  snapshot=$(realpath "$1")
  nix build .
  nix build .#ollama -o result-ollama
  nix build .#qwen-converter -o result-converter
  if [[ $live == yes ]]; then
    echo 'Live mode has network access. Remote questions require an explicit send in Formation.'
    mode=live
    set -- --connected "$mode" "$snapshot" "$other"
  else
  # Positional arguments are expanded by the new shell.
  # shellcheck disable=SC2016
  exec unshare -Un --map-current-user --keep-caps bash -ec \
    'ip link set lo up; exec scripts/local_session.sh --isolated "$1" "$2" "$3"' _ "$mode" "$snapshot" "$other"
  fi
fi
mode=$2
snapshot=$3
other=$4
if [[ $live == no ]]; then
  [[ $(ip -o link show | wc -l) -eq 1 && -z $(ip route) ]]
else
  [[ $mode == live ]]
fi
ip link show lo >/dev/null
for file in config.json tokenizer.json tokenizer_config.json model.safetensors; do
  test -s "$snapshot/$file" || { echo "Missing $file" >&2; exit 1; }
done
ollama="$PWD/result-ollama/bin/ollama"
if [[ ! -x "$ollama" || ! -x result/bin/formation-local ]]; then
  echo 'First run nix build . and nix build .#ollama -o result-ollama' >&2
  exit 1
fi

# Keep daemon config, generated keys and imported model in a disposable home.
# Start the owned daemon in a separate session so its children cannot
# signal the launcher during teardown. Never address the login process group.
command -v setsid >/dev/null
set +m
session=$(mktemp -d)
pid=
cleanup() {
  local status=$?
  trap - EXIT
  trap '' HUP INT TERM
  if [[ -n $pid ]] && jobs -pr | grep -Fxq "$pid"; then
    # Non-interactive, job control off. The setsid child is the group leader.
    # A signal before setsid can only be delivered to the direct child.
    kill -TERM -- "-$pid" 2>/dev/null || kill -TERM "$pid" 2>/dev/null || true
    for _ in {1..50}; do
      if ! kill -0 -- "-$pid" 2>/dev/null && ! kill -0 "$pid" 2>/dev/null; then break; fi
      sleep .1
    done
    if kill -0 -- "-$pid" 2>/dev/null; then
      echo 'Private Ollama exceeded its shutdown grace period.' >&2
      kill -KILL -- "-$pid" 2>/dev/null || true
      if (( status == 0 )); then status=1; fi
    fi
    wait "$pid" 2>/dev/null || true
  fi
  rm -rf -- "$session"
  exit "$status"
}
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM
user_home=$HOME
export HOME="$session" OLLAMA_MODELS="$session/models" OLLAMA_HOST=127.0.0.1:11434
export OLLAMA_NO_CLOUD=1 NO_PROXY=127.0.0.1,localhost
unset HTTP_PROXY HTTPS_PROXY ALL_PROXY http_proxy https_proxy all_proxy OLLAMA_API_KEY
setsid "$ollama" serve </dev/null >"$session/service.log" 2>&1 &
pid=$!
for _ in {1..100}; do
  sleep .1
  kill -0 "$pid" 2>/dev/null || { echo 'Cannot start private Ollama. Check that port 11434 is free.' >&2; exit 1; }
  if curl -fsS --max-time 1 "http://$OLLAMA_HOST/api/status" 2>/dev/null | python3 -c 'import json,sys;sys.exit(json.load(sys.stdin)["cloud"]["disabled"] is not True)' 2>/dev/null; then
    ready=yes
    break
  fi
done
[[ ${ready:-no} == yes ]] || { echo "Ollama cloud disablement unconfirmed" >&2; exit 1; }
# The pinned Ollama build cannot import Safetensors directly on this CPU.
# Convert only the known model files, with the original snapshot left untouched.
mkdir "$session/weights"
for file in config.json generation_config.json tokenizer.json tokenizer_config.json merges.txt vocab.json model.safetensors; do
  if [[ -f "$snapshot/$file" ]]; then
    ln -s "$snapshot/$file" "$session/weights/$file"
  fi
done
if ! result-converter/bin/formation-convert "$session/weights" "$session/model.gguf" >"$session/convert.log" 2>&1; then
  tail -15 "$session/convert.log" >&2
  exit 1
fi
echo 'FROM ./model.gguf' > "$session/Modelfile"
kill -0 "$pid"
if ! "$ollama" create formation-qwen3 -f "$session/Modelfile" >"$session/import.log" 2>&1; then
  tail -c 600 "$session/import.log" >&2
  exit 1
fi
echo 'Local Qwen3 ready on 127.0.0.1:11434. Cloud features disabled.'
if [[ -n $other ]]; then
  ln -s "$other" "$session/second.gguf"
  echo 'FROM ./second.gguf' > "$session/Otherfile"
  alias_name=formation-second
  if [[ -z ${FORMATION_COMPARE_GGUF:-} ]]; then alias_name=formation-qwen25; fi
  if ! "$ollama" create "$alias_name" -f "$session/Otherfile" >"$session/second.log" 2>&1; then
    tail -c 600 "$session/second.log" >&2
    exit 1
  fi
  echo 'Second local model ready.'
fi
if [[ $mode == positions ]]; then
  python3 -B scripts/benchmark_positions.py
  kill -0 "$pid"
elif [[ $mode == choices ]]; then
  python3 -B scripts/benchmark_choices.py
  kill -0 "$pid"
elif [[ $mode == schedule ]]; then
  python3 -B scripts/benchmark_schedule.py
  kill -0 "$pid"
elif [[ $mode == benchmark ]]; then
  python3 -B scripts/benchmark_local.py
  kill -0 "$pid"
elif [[ $mode == score ]]; then
  python3 -B scripts/check_offline_scores.py
  kill -0 "$pid"
elif [[ $mode == test ]]; then
  if [[ -n $other ]]; then python3 -B scripts/check_projects.py --live; fi
  python3 -B scripts/check_local.py --live
  kill -0 "$pid"
elif [[ $mode == live && $live == yes ]]; then
  HOME="$user_home" result/bin/formation-desktop --live
else
  HOME="$user_home" result/bin/formation-desktop --local
fi
