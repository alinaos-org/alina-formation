#!/usr/bin/env bash
# Sign in to the owner's own Grok Build, for Formation only. Never accept or
# forward a prompt, a key or a token.
set -euo pipefail
umask 077
base=${XDG_DATA_HOME:-}
[[ $base == /* ]] || base="$HOME/.local/share"
profile="$base/formation/grok"
for dir in "$base/formation" "$profile" "$profile/config"; do
  if [[ -L $dir ]]; then echo "Refusing a linked profile." >&2; exit 1; fi
  mkdir -p -- "$dir"
  if [[ ! -O $dir || $(stat -c %a "$dir") != 700 ]]; then
    echo "Formation needs an owner-only directory (0700)." >&2
    exit 1
  fi
done
me=scripts/grok_profile.sh
[[ ${0##*/} != formation-grok ]] || me=formation-grok
[[ $# == 1 ]] || { echo "Usage: $me connect | status | usage" >&2; exit 2; }
cli=$(command -v grok) || { echo 'Install Grok Build first: https://docs.grok.com/build' >&2; exit 1; }
[[ $cli == /* ]] || exit 1
run_client() {
  env -i HOME="$profile" GROK_HOME="$profile/config" PATH="$PATH" \
    TERM="${TERM:-xterm}" LANG="${LANG:-C.UTF-8}" "$cli" --no-auto-update "$@"
}
cd "$profile"
case "$1" in
  connect)
    echo 'Sign in with your Grok plan in the page that opens. Formation never sees the sign-in.'
    run_client login --device-auth
    echo 'Your plan now, and whether it goes on into pay-as-you-go:'
    run_client usage --json
    echo 'Formation stops before pay-as-you-go could begin.'
    ;;
  status) run_client whoami ;;
  usage) run_client usage --json ;;
  *) echo "Usage: $me connect | status | usage" >&2; exit 2 ;;
esac
