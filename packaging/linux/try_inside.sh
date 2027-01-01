#!/usr/bin/env bash
# Runs inside a clean container for try.sh. Never run it on a real computer.
set -euo pipefail
[[ -f /download.tar.xz && -f /.dockerenv ]] || exit 1
. /etc/os-release
echo "== $PRETTY_NAME"
# First the libraries a person is told to install, then the stand-in session.
case $ID in
  debian|ubuntu)
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq
    apt-get install -qqy --no-install-recommends xz-utils libwayland-client0 libxkbcommon0 libfontconfig1 \
      libfreetype6 libvulkan1 mesa-vulkan-drivers fonts-dejavu-core >/dev/null
    apt-get install -qqy --no-install-recommends sway grim >/dev/null ;;
  fedora)
    dnf install -qqy xz tar libwayland-client libxkbcommon fontconfig freetype vulkan-loader mesa-vulkan-drivers \
      dejavu-sans-fonts >/dev/null
    dnf install -qqy --setopt=install_weak_deps=False sway grim util-linux procps-ng >/dev/null ;;
esac
useradd -m someone
install -d -m700 -o someone /run/someone
cat > /tmp/person.sh <<'PERSON'
set -euo pipefail
export XDG_RUNTIME_DIR=/run/someone PATH=$HOME/.local/bin:/usr/bin:/bin
cd
tar xf /download.tar.xz
./formation-*-x86_64-linux/install.sh | tee install.log
grep -q '^Installed' install.log
if grep -E 'needs|does not let|One more step' install.log; then exit 1; fi
formation-desktop --version
formation --version
formation-phone --version
formation --help | head -5
[[ -s ~/.local/share/man/man1/formation.1 && -s ~/.local/share/bash-completion/completions/formation ]]
echo '== headless'
ask() { echo "{\"v\":1,\"action\":$1}" | formation-local --workbench; echo; }
ask '{"action":"ready"}' | tee ready.json
echo '== window'
# A copy loses the file capability that Fedora gives Sway and a container refuses.
cp /usr/bin/sway sway
WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 ./sway --unsupported-gpu -c /dev/null > sway.log 2>&1 &
for _ in $(seq 60); do
  compgen -G "$XDG_RUNTIME_DIR/wayland-?" >/dev/null && compgen -G "$XDG_RUNTIME_DIR/sway-ipc.*" >/dev/null && break
  sleep .5
done
export WAYLAND_DISPLAY=wayland-1 SWAYSOCK=$(echo "$XDG_RUNTIME_DIR"/sway-ipc.*)
swaymsg output HEADLESS-1 resolution 1440x940 >/dev/null
formation-desktop --demo > window.log 2>&1 & app=$!
for _ in $(seq 60); do swaymsg -t get_tree | grep -q dev.alina.formation.gpui && break; sleep .5; done
swaymsg -t get_tree | grep -q dev.alina.formation.gpui
sleep 4
kill -0 $app
grim demo.png
cat window.log
kill $app
echo '== upgrade over itself, then remove'
./formation-*-x86_64-linux/install.sh >/dev/null
~/.local/bin/formation-local --version
~/.local/lib/formation/*/install.sh --uninstall
[[ ! -e ~/.local/lib/formation && ! -L ~/.local/bin/formation && ! -L ~/.local/bin/formation-desktop && ! -L ~/.local/share/man/man1/formation.1 && ! -e ~/.local/share/applications/dev.alina.formation.gpui.desktop ]]
PERSON
result=0
su someone -c 'bash /tmp/person.sh' || result=$?
for f in demo.png sway.log window.log; do
  if [[ -f /home/someone/$f ]]; then install -o "${OWNER%:*}" -g "${OWNER#*:}" -m644 "/home/someone/$f" "/out/$TRIAL-$f"; fi
done
exit "$result"
