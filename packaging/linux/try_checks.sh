#!/usr/bin/env bash
# Project checks with a distribution's own tools and no Nix, on clean systems.
# Each is a container that runs systemd, which a check needs for its limits.
# The containers are privileged, so use a throwaway computer.
#   packaging/linux/try_checks.sh ARCHIVE [IMAGE...]     logs go beside the archive
set -euo pipefail
archive=$(realpath "$1"); shift
out=${archive%/*}/tried
[[ $# -gt 0 ]] || set -- debian:13 fedora:43 ubuntu:24.04
mkdir -p "$out"
repo=$(cd "$(dirname "$0")/../.." && pwd -P)

try() {
  local image=$1 name=formation-checks-${1//[:\/]/-} packages
  case $image in
    fedora*) packages='dnf install -qy systemd python3 python3-pip git cargo rustfmt clippy golang nodejs npm gcc xz tar util-linux procps-ng' ;;
    *) packages='export DEBIAN_FRONTEND=noninteractive; apt-get update -qq; apt-get install -qqy --no-install-recommends systemd systemd-sysv dbus dbus-user-session libpam-systemd ca-certificates python3 python3-venv git cargo rustfmt rust-clippy golang-go nodejs npm gcc libc6-dev xz-utils procps' ;;
  esac
  printf 'FROM %s\nRUN %s >/dev/null && useradd -m -s /bin/bash someone\nCMD ["/sbin/init"]\n' "$image" "${packages//$'\n'/ }" \
    | docker build -q -t "$name" - || return 1
  docker rm -f "$name" >/dev/null 2>&1 || true
  docker run -d --name "$name" --privileged --cgroupns=private --tmpfs /run --tmpfs /tmp:exec \
    -v "$archive:/download.tar.xz:ro" -v "$repo/scripts/check_system_tools.py:/check.py:ro" "$name" >/dev/null || return 1
  local result=0
  docker exec "$name" bash -c '
    set -e
    for _ in $(seq 60); do systemctl is-system-running 2>/dev/null | grep -qE "running|degraded" && break; sleep 1; done
    loginctl enable-linger someone
    id=$(id -u someone)
    for _ in $(seq 60); do [[ -S /run/user/$id/systemd/private ]] && break; sleep 1; done
    exec su - someone -c "
      set -e
      export XDG_RUNTIME_DIR=/run/user/$id PATH=\$HOME/.local/bin:/usr/bin:/bin
      systemctl --version | head -1; systemctl show user@$id -p Delegate -p DelegateControllers
      systemd-run --user --scope --quiet -p MemoryMax=1G -p MemorySwapMax=0 -p TasksMax=99 -p CPUQuota=200% sh -c 'cat /proc/self/cgroup; cd /sys/fs/cgroup\$(cut -d: -f3 /proc/self/cgroup); grep . cpu.max memory.max memory.swap.max pids.max' || true
      tar xf /download.tar.xz && ./formation-*-x86_64-linux/install.sh | sed -n 1p
      python3 /check.py --need \"Python,Python failure,Rust,Rust crates,Node.js,Go,pytest\""' || result=$?
  docker rm -f "$name" >/dev/null
  return "$result"
}

failed=0
pids=()
for image in "$@"; do
  name=${image//[:\/]/-}
  try "$image" > "$out/$name-checks.log" 2>&1 &
  pids+=("$!:$name")
done
for item in "${pids[@]}"; do
  if wait "${item%%:*}"; then echo "${item#*:}: passed"; else echo "${item#*:}: FAILED"; failed=1; fi
  tail -25 "$out/${item#*:}-checks.log"
done
exit "$failed"
