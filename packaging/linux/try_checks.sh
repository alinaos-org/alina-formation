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
  # The trial is a service that systemd starts. A process that Docker adds to a
  # running container would keep systemd from handing out limits.
  docker build -q -t "$name" - <<TEXT || return 1
FROM $image
RUN $packages >/dev/null && useradd -m -s /bin/bash someone
RUN printf '[Unit]\nAfter=systemd-logind.service dbus.service\n[Service]\nType=oneshot\nExecStart=/bin/bash /try.sh\nExecStopPost=/bin/sh -c "echo \$\$EXIT_STATUS > /out/result"\nStandardOutput=file:/out/log\nStandardError=inherit\n[Install]\nWantedBy=multi-user.target\n' > /etc/systemd/system/trial.service && systemctl enable trial.service
CMD ["/sbin/init"]
TEXT
  docker rm -f "$name" >/dev/null 2>&1 || true
  local said; said=$(mktemp -d)
  docker run -d --name "$name" --privileged --cgroupns=private --tmpfs /run --tmpfs /tmp:exec \
    -v "$archive:/download.tar.xz:ro" -v "$repo/scripts/check_system_tools.py:/check.py:ro" \
    -v "$repo/packaging/linux/try_checks_inside.sh:/try.sh:ro" -v "$said:/out" "$name" >/dev/null || return 1
  for _ in $(seq 600); do [[ -s $said/result ]] && break; sleep 1; done
  docker logs "$name" 2>&1 | tail -5
  docker rm -f "$name" >/dev/null
  docker rmi "$name" >/dev/null || true
  cat "$said/log"
  [[ $(cat "$said/result") == 0 ]]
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
