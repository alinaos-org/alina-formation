#!/usr/bin/env bash
# From the download to the offline example on clean distributions. Each one is
# a new container with only what docs/51-install.md says to install, plus a
# compositor without a screen to stand in for the desktop session.
#   packaging/linux/try.sh ARCHIVE [IMAGE...]     pictures go beside the archive
set -euo pipefail
archive=$(realpath "$1"); shift
out=${archive%/*}/tried
[[ $# -gt 0 ]] || set -- debian:13 fedora:43 ubuntu:24.04
mkdir -p "$out"
me=$(cd "$(dirname "$0")" && pwd -P)
failed=0
pids=()
for image in "$@"; do
  name=${image//[:\/]/-}
  # Docker's own filter stops every new user namespace. Allow them, as an
  # ordinary computer does, with no other privilege.
  docker run --rm --init --security-opt seccomp=unconfined --security-opt apparmor=unconfined \
    --security-opt systempaths=unconfined \
    -v "$archive:/download.tar.xz:ro" -v "$me/try_inside.sh:/try.sh:ro" \
    -e "OWNER=$(id -u):$(id -g)" -e "TRIAL=$name" -v "$out:/out" \
    "$image" bash /try.sh > "$out/$name.log" 2>&1 &
  pids+=("$!:$name")
done
for item in "${pids[@]}"; do
  if wait "${item%%:*}"; then echo "${item#*:}: passed"; else echo "${item#*:}: FAILED"; tail -30 "$out/${item#*:}.log"; failed=1; fi
done
exit "$failed"
