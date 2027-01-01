#!/usr/bin/env bash
# Install, upgrade or remove Formation from its unpacked download.
#   ./install.sh                      for you, in ~/.local
#   sudo ./install.sh --system        for everyone, in /usr/local
#   ./install.sh --uninstall          remove it and keep your library
#   ./install.sh --check              only say what this computer still needs
set -euo pipefail
umask 022
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)
prefix=$HOME/.local
action=install
system=
for arg in "$@"; do
  case $arg in
    --system) prefix=/usr/local system=1 ;;
    --uninstall) action=uninstall ;;
    --check) action=check ;;
    *) sed -n '2,6s/^# \{0,1\}//p' "${BASH_SOURCE[0]}"; exit 2 ;;
  esac
done
if [[ -n $system && $action != check && $EUID != 0 ]]; then echo 'Use sudo with --system.' >&2; exit 1; fi
if [[ -z $system && $action != check && $EUID == 0 && -n ${SUDO_USER:-} ]]; then
  echo 'Run this without sudo to install for yourself, or add --system.' >&2; exit 1
fi
id=dev.alina.formation.gpui
lib=$prefix/lib/formation
entry=$prefix/share/applications/$id.desktop
icon=$prefix/share/icons/hicolor/128x128/apps/$id.png
programs=(formation formation-desktop formation-local formation-phone formation-claude formation-codex formation-grok)
help=(man/man1/formation.1 bash-completion/completions/formation zsh/site-functions/_formation fish/vendor_completions.d/formation.fish)

check() {
  local root=$1 out missing known ok=0
  if ! out=$("$root/bin/formation-local" --version 2>&1); then
    echo "This computer cannot run Formation. It needs 64-bit x86 Linux with glibc 2.35 or newer."
    echo "$out"
    return 1
  fi
  echo "$out"
  missing=$(LC_ALL=C ldd "$root/bin/formation-desktop" | awk '/not found/ {print $1}')
  # wgpu and the Wayland client open these by name when the window starts.
  known=$(PATH=$PATH:/usr/sbin:/sbin ldconfig -p)
  for name in libvulkan.so.1 libwayland-client.so.0 libxkbcommon.so.0; do
    if [[ $known != *"$name"* ]]; then missing+=" $name"; fi
  done
  if [[ -n $missing ]]; then
    ok=1
    # shellcheck disable=SC2086
    echo "The window needs libraries that are not here:" $(printf '%s\n' $missing | sort -u)
    echo 'The formation command works without them. Install them with one of these commands:'
    echo '  sudo apt install libwayland-client0 libxkbcommon0 libfontconfig1 libfreetype6 libvulkan1 mesa-vulkan-drivers fonts-dejavu-core'
    echo '  sudo dnf install libwayland-client libxkbcommon fontconfig freetype vulkan-loader mesa-vulkan-drivers dejavu-sans-fonts'
    echo '  sudo pacman -S --needed wayland libxkbcommon fontconfig freetype2 vulkan-icd-loader vulkan-swrast ttf-dejavu'
  fi
  if ! "$root/libexec/formation/bwrap" --unshare-all --unshare-user --disable-userns --dev /dev \
    --ro-bind "$root/libexec/formation/git" /formation/git /formation/git/git version >/dev/null 2>&1; then
    if [[ $root != /usr/local/* && -e /etc/apparmor.d/abi/4.0 ]]; then
      echo
      echo 'One more step. This system lets Formation set up its sandbox only once it is installed for everyone.'
      echo 'Until then only the offline example works. Run this, which replaces this copy and keeps your library:'
      printf '  sudo %q --system\n\n' "$root/install.sh"
    else
      echo 'This computer does not let Formation set up its sandbox. Only the offline example works.'
      echo 'Formation needs unprivileged user namespaces. Ask whoever manages this computer to allow them.'
    fi
  fi
  return "$ok"
}

# Only ever replace or remove what an earlier install made.
ours() { [[ -L $1 && $(readlink "$1") == "$lib"/* ]]; }
remove() {
  for name in "${programs[@]}"; do
    if ours "$prefix/bin/$name"; then rm -- "$prefix/bin/$name"; fi
  done
  for name in "${help[@]}"; do
    if ours "$prefix/share/$name"; then rm -- "$prefix/share/$name"; fi
  done
  rm -rf -- "$lib"
}

case $action in
  check) check "$here"; exit ;;
  uninstall)
    remove
    rm -f -- "$entry" "$icon"
    if [[ -n $system ]]; then rm -f /etc/apparmor.d/formation-sandbox; fi
    echo 'Formation is removed. Your library stays in ~/.local/share/formation.'
    exit ;;
esac

[[ $here != "$lib"/* ]] || { echo 'Run install.sh from the unpacked download.' >&2; exit 1; }
"$here/bin/formation-local" --version >/dev/null || { check "$here" || true; exit 1; }
for name in "${programs[@]}"; do
  if [[ -e $prefix/bin/$name || -L $prefix/bin/$name ]] && ! ours "$prefix/bin/$name"; then
    echo "$prefix/bin/$name is not from this installer. Move it away first." >&2
    exit 1
  fi
done
version=$("$here/bin/formation-local" --version | awk '{print $2}')
target=$lib/$version
mkdir -p "$lib" "$prefix/bin" "${entry%/*}" "${icon%/*}"
rm -rf -- "$lib/.new"
cp -R -- "$here" "$lib/.new"
rm -rf -- "$target"
mv -- "$lib/.new" "$target"
for name in "${programs[@]}"; do ln -sfn -- "$target/bin/$name" "$prefix/bin/$name"; done
for name in "${help[@]}"; do
  at=$prefix/share/$name
  if [[ ! -e $at && ! -L $at ]] || ours "$at"; then
    mkdir -p "${at%/*}"
    ln -sfn -- "$target/share/$name" "$at"
  fi
done
install -m644 "$target/share/icons/hicolor/128x128/apps/$id.png" "$icon"
sed "s|@BIN@|$prefix/bin|" "$target/share/formation/formation.desktop.in" > "$entry"
for old in "$lib"/*; do [[ $old == "$target" ]] || rm -rf -- "$old"; done
if [[ -n $system && -d /etc/apparmor.d/abi && -e /etc/apparmor.d/abi/4.0 ]]; then
  install -m644 "$target/share/formation/apparmor" /etc/apparmor.d/formation-sandbox
  if command -v apparmor_parser >/dev/null; then
    apparmor_parser -r /etc/apparmor.d/formation-sandbox || echo 'The AppArmor profile did not load.' >&2
  fi
fi
# A copy in the home folder of whoever ran sudo would hide this one.
if [[ -n $system && -n ${SUDO_USER:-} && $SUDO_USER != root ]]; then
  theirs=$(getent passwd "$SUDO_USER" | cut -d: -f6)
  for old in "$theirs"/.local/lib/formation/*/install.sh; do
    if [[ -f $old ]] && runuser -u "$SUDO_USER" -- env HOME="$theirs" "$old" --uninstall >/dev/null; then
      echo "Replaced the copy in $theirs/.local. The library there stays."
    fi
  done
fi
check "$target" || true
case ":$PATH:" in *":$prefix/bin:"*) ;; *) echo "Add $prefix/bin to your PATH, or use the full path below." ;; esac
echo "Installed. In a project's folder, run: formation setup"
echo "Or try the offline example: $prefix/bin/formation-desktop --demo"
