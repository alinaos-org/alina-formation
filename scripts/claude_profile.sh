#!/usr/bin/env bash
# Personal, interactive Claude Code only. Never accept a prompt or an OAuth token.
set -euo pipefail
umask 077
base=${XDG_DATA_HOME:-}
[[ $base == /* ]] || base="$HOME/.local/share"
profile="$base/formation/claude"
for dir in "$base/formation" "$profile" "$profile/config" "$profile/work"; do
  if [[ -L $dir ]]; then echo "Refusing a linked profile." >&2; exit 1; fi
  mkdir -p -- "$dir"
  if [[ ! -O $dir || $(stat -c %a "$dir") != 700 ]]; then
    echo "Formation needs an owner-only directory (0700)." >&2
    exit 1
  fi
done
cli="$profile/claude"
me=scripts/claude_profile.sh
[[ ${0##*/} != formation-claude ]] || me=formation-claude
if [[ ${1:-} == connect && $# -le 2 ]]; then
  # Point the profile at the installed client, then sign in there. Repeating
  # this after an update keeps the sign-in.
  found=${2:-$(command -v claude || true)}
  [[ $found == /* && -f $found && -x $found ]] || { echo "Claude Code was not found. Install it from https://claude.com/claude-code, or give its full path: $me connect /path/to/claude" >&2; exit 1; }
  before=$(readlink -- "$cli" || true)
  "$0" setup "$found"
  # A command of the same name can be a wrapper that brings its own sign-in.
  # Formation uses only the sign-in kept in this profile, and would refuse it.
  method=$(env -i HOME="$profile" CLAUDE_CONFIG_DIR="$profile/config" PATH="$PATH" "$cli" auth status --json 2>/dev/null |
    python3 -I -c 'import json,sys; s=json.load(sys.stdin); print(s.get("authMethod") if s.get("loggedIn") else "none")' 2>/dev/null || true)
  if [[ $method != claude.ai && $method != none && -n $method ]]; then
    if [[ -n $before ]]; then ln -sfnT -- "$before" "$cli"; else rm -f -- "$cli"; fi
    echo "$found signs in by itself, so Formation cannot use it. Give the full path of Claude Code's own program: $me connect /path/to/claude" >&2
    exit 1
  fi
  if [[ -f "$profile/config/.credentials.json" ]] && "$0" status; then
    echo 'Claude Code is connected to Formation.'
    exit 0
  fi
  echo 'Sign in with your Claude subscription in the page that opens. Formation never sees the sign-in.'
  exec "$0" login
fi
if [[ ${1:-} == setup && $# == 2 ]]; then
  [[ $2 == /* && -f $2 && -x $2 ]] || { echo 'Supply an absolute Claude Code executable path.' >&2; exit 2; }
  [[ ! -e $cli || -L $cli ]] || { echo "Refusing to replace a regular file." >&2; exit 1; }
  # Keep the name it was found under. An update moves what that name leads to,
  # and may remove the old version.
  at=$(realpath --no-symlinks -- "$2")
  ln -sfnT -- "$at" "$cli"
  # A path inside the Nix store belongs to one version. Hold on to it, or a
  # clean-up of the store would take the client away.
  rm -f -- "$profile/held"
  if [[ $at == /nix/store/*/* ]] && command -v nix-store >/dev/null; then
    held=${at#/nix/store/}
    nix-store --realise "/nix/store/${held%%/*}" --add-root "$profile/held" >/dev/null 2>&1 || true
  fi
  exit 0
fi
[[ $# == 1 ]] || { echo "Usage: $me connect [/path/to/claude] | setup /path/to/claude | login | status | open" >&2; exit 2; }
[[ -L $cli && -x $cli ]] || { echo "Run $me connect with an unmodified Claude Code installation." >&2; exit 1; }
cd "$profile/work"
run_client() {
  env -i HOME="$profile" CLAUDE_CONFIG_DIR="$profile/config" PATH="$PATH" \
    TERM="${TERM:-xterm}" LANG="${LANG:-C.UTF-8}" "$cli" "$@"
}
case "$1" in
  login) run_client auth login --claudeai ;;
  status) run_client auth status --text ;;
  open)
    run_client auth status --json | python3 -I -c '
import json,sys
s=json.load(sys.stdin)
if not (s.get("loggedIn") is True and s.get("authMethod")=="claude.ai" and s.get("apiProvider")=="firstParty" and s.get("configDirectory")==sys.argv[1]):
    sys.exit("Use the dedicated Claude Code subscription login first.")' "$profile/config"
    session=$(cat /proc/sys/kernel/random/uuid)
    echo 'Check your account and usage in Claude Code before asking one question. Extra usage may cost money.'
    result=0
    run_client --safe-mode --tools "" --strict-mcp-config --no-chrome --permission-mode dontAsk --session-id "$session" || result=$?
    echo "Claude Code session ID for Formation: $session"
    exit "$result"
    ;;
  *) echo 'Unknown command.' >&2; exit 2 ;;
esac
