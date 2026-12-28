#!/usr/bin/env bash
# Explicitly open the installed native client. Never accept or forward a prompt.
set -euo pipefail
umask 077
base=${XDG_DATA_HOME:-}
[[ $base == /* ]] || base="$HOME/.local/share"
profile="$base/formation/codex"
for dir in "$base/formation" "$profile"; do
  if [[ -L $dir ]]; then echo "Refusing a linked profile." >&2; exit 1; fi
  mkdir -p -- "$dir"
  if [[ ! -O $dir || $(stat -c %a "$dir") != 700 ]]; then
    echo "Formation needs an owner-only directory (0700)." >&2
    exit 1
  fi
done
me=scripts/codex_profile.sh
[[ ${0##*/} != formation-codex ]] || me=formation-codex
case "${1:-}" in
  login) args=(login --device-auth) ;;
  status) args=(login status) ;;
  open)
    echo 'Codex runs separately. Check /status before entering a question. Credits may apply.' >&2
    # shell_tool controls command availability. Codex ignores user overrides
    # of unified_exec, which only selects the command execution backend.
    args=(--sandbox read-only --disable apps --disable plugins --disable shell_tool
      --disable view_image --disable goals --disable multi_agent -c 'web_search="disabled"')
    ;;
  *) echo "Usage: $me login | status | open" >&2; exit 2 ;;
esac
[[ $# == 1 ]] || exit 2
cli=$(command -v codex) || { echo 'Install Codex CLI first.' >&2; exit 1; }
[[ $cli == /* ]] || exit 1
work=$(mktemp -d)
trap 'rmdir "$work" 2>/dev/null || true' EXIT
cd "$work"
env -i PATH="$PATH" HOME="$profile" CODEX_HOME="$profile" TERM="${TERM:-xterm}" \
  LANG="${LANG:-C.UTF-8}" "$cli" -c 'forced_login_method="chatgpt"' \
  -c 'cli_auth_credentials_store="file"' "${args[@]}"
