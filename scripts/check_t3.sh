#!/usr/bin/env bash
# Linux x86_64 only. Supply the official CLI archive, never a signed-in installation.
set -euo pipefail
archive=$(realpath "${1:?pass t3-0.1.17-linux-x64.tar.gz}")
cd "$(dirname "$0")/.."
expected=bf4f5fb427ccc44d980f67884252febc8f34f5902ac07734c1cac2b2b33f332e
tmp=$(mktemp -d)
trap 'rm -r -- "$tmp"' EXIT
cp -- "$archive" "$tmp/cli.tgz"
[[ $(sha256sum < "$tmp/cli.tgz") == "$expected  -" ]] || { echo "Unexpected T3 archive" >&2; exit 1; }
tools=$(nix eval --offline --impure --raw --expr '
  let p = (builtins.getFlake ("git+file:" + toString ./.)).inputs.nixpkgs.legacyPackages.x86_64-linux;
  in with p; builtins.concatStringsSep " " (map toString [
    bubblewrap stdenv.cc.cc.lib glibc python3 gitMinimal bash coreutils
  ])')
read -r bubblewrap gcc libc python git bash coreutils <<< "$tools"
worker=$(realpath result/bin/formation-local)
[[ -x "$worker" && "$worker" == /nix/store/*/bin/formation-local ]]
closure=$(nix-store -qR "$gcc" "$libc" "$python" "$git" "$bash" "$coreutils" "${worker%/bin/*}")
mounts=()
while read -r dep; do mounts+=(--ro-bind "$dep" "$dep"); done <<< "$closure"
tar -xzf "$tmp/cli.tgz" -C "$tmp"
# No ambient environment, host home, external network, session bus or real agents.
"$bubblewrap/bin/bwrap" --unshare-all --die-with-parent --new-session --clearenv \
  --setenv PATH "/bin:/t3:$coreutils/bin:$git/bin" --setenv HOME /work \
  --setenv SHELL /bin/bash --setenv T3CODE_TELEMETRY_ENABLED false \
  --setenv LD_LIBRARY_PATH "$gcc/lib:/t3/lib" --dev /dev --proc /proc \
  --tmpfs /tmp --tmpfs /work --tmpfs /etc --chdir /work "${mounts[@]}" \
  --symlink "$libc/lib/ld-linux-x86-64.so.2" /lib64/ld-linux-x86-64.so.2 \
  --symlink "$python/bin/python3" /bin/python3 --symlink "$worker" /bin/worker \
  --symlink "$bash/bin/bash" /bin/bash --symlink /bin/bash /bin/sh \
  --symlink "$coreutils/bin/env" /bin/env --symlink /bin /usr/bin \
  --ro-bind "$tmp/t3-0.1.17-linux-x64" /t3 \
  --ro-bind "$PWD/scripts/check_t3.py" /case.py /bin/python3 -u /case.py
