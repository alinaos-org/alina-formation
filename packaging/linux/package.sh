#!/usr/bin/env bash
# Lay out the archives. Runs inside the package stage of the Dockerfile, from
# the repository root, with the built programs in /built and /tools.
set -euo pipefail
version=$1 revision=$2 dist=$3
app=/pack/formation-$version-x86_64-linux
src=/pack/formation-$version-source
id=dev.alina.formation.gpui
umask 022
mkdir -p "$dist" "$src/vendor" /patched

install -Dm755 -t "$app/bin" /built/formation-desktop /built/formation-local /built/formation /built/formation-phone
install -Dm755 scripts/claude_profile.sh "$app/bin/formation-claude"
install -Dm755 scripts/codex_profile.sh "$app/bin/formation-codex"
install -Dm755 scripts/grok_profile.sh "$app/bin/formation-grok"
install -Dm755 -t "$app/libexec/formation" /tools/libexec/bwrap /tools/libexec/unshare
install -Dm755 -t "$app/libexec/formation/git" /tools/libexec/git/git
install -Dm644 desktop/tauri/icons/icon.png "$app/share/icons/hicolor/128x128/apps/$id.png"
install -Dm644 packaging/formation.desktop.in "$app/share/formation/formation.desktop.in"
sed 's|@BIN@|/usr/bin|' packaging/formation.desktop.in > /tmp/$id.desktop
desktop-file-validate "/tmp/$id.desktop"
cp -R local/iphone "$app/share/formation/PocketCheck"
hosts=$app/share/formation/hosts/formation_controls
install -Dm644 -t "$hosts" scripts/formation_controls/{__init__,control_host,wearable_host,dictation}.py
install -Dm644 packaging/linux/apparmor "$app/share/formation/apparmor"
install -m755 packaging/linux/install.sh "$app/install.sh"

cp -R /built/help/. "$app/share/"

doc=$app/share/doc/formation
install -Dm644 LICENSE "$app/LICENSE"
install -Dm644 -t "$doc" LICENSE CHANGELOG.md
for crate in gpui gpui-macros gpui_platform_linux; do cp -R "/crates/compat/$crate" "/patched/$crate-0.3.0"; done
python3 scripts/native_notices.py "$doc/third-party" desktop/gpui/notices /crates/src/* /patched
cp -R /tools/notices/. "$doc/third-party/"
install -Dm644 -t "$doc/fonts" desktop/gpui/fonts/{Inter,JetBrainsMono}-LICENSE.txt
install -m644 packaging/linux/NOTICES.txt "$doc/third-party/STATIC-LIBRARIES.txt"
cat > "$doc/BUILD.txt" <<TEXT
Formation $version, built from revision $revision.
The complete source is in formation-$version-source.tar.xz, offered beside this download.
TEXT

# The source: this repository, every locked crate, and the three C programs.
cp -R . "$src/formation"
cp /crates/cache/*/*.crate "$src/vendor/"
cp /tools/source/* "$src/vendor/"
echo "$revision" > "$src/REVISION"

stamp=${SOURCE_DATE_EPOCH:-0}
for dir in "$app" "$src"; do
  tar --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$stamp" \
    -C /pack -c "${dir##*/}" | xz -T4 -6 > "$dist/${dir##*/}.tar.xz"
done
cd "$dist" && sha256sum -- *.tar.xz > SHA256SUMS
