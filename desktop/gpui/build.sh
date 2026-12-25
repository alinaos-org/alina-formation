#!/usr/bin/env bash
# GPUI 0.3 uses str::trim_prefix and DropGuard, both unstable on Nova's pinned Rust 1.99.
# Use isolated copies of three crates with equivalent stable calls, keeping the
# registry and the user's toolchain untouched. Remove when the pin supports it.
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p target/compat
for name in gpui gpui-macros gpui_platform_linux; do
  path="target/compat/$name"
  if [[ ! -d "$path" ]]; then
    archive="${CARGO_HOME:-$HOME/.cargo}/registry/cache/index.crates.io-1949cf8c6b5b557f/$name-0.3.0.crate"
    if [[ ! -f "$archive" ]]; then
      archive="target/compat/$name.crate"
      curl --fail --location --retry 2 "https://static.crates.io/crates/$name/$name-0.3.0.crate" -o "$archive"
    fi
    case "$name" in
      gpui) digest=92c8921628e3982138048a3f759d156040a440ca299c99977a8472e4c311035c ;;
      gpui-macros) digest=162fc413a9240af4af03d54e03eb4d0f27854334243891dbcb53bf4a50662dfe ;;
      gpui_platform_linux) digest=661f1ddbc3dd778f083f4bdffc931dfc13ad02c6d4c1b6b434c4b85dbcf12f51 ;;
    esac
    echo "$digest  $archive" | sha256sum --check
    tar xf "$archive" -C target/compat
    if [[ $name == gpui ]]; then
      printf '\n[dependencies.scopeguard]\nversion = "1.2"\n' >> "$path-0.3.0/Cargo.toml"
      sed -i 's/mem::{self, DropGuard}/mem/;s/DropGuard</scopeguard::ScopeGuard</g;s/DropGuard::new(/scopeguard::guard(/' "$path-0.3.0/src/app.rs"
    elif [[ $name == gpui-macros ]]; then
      sed -i "s/line.trim_prefix(' ')/line.strip_prefix(' ').unwrap_or(\&line)/" "$path-0.3.0/src/derive_inspector_reflection.rs"
    else
      sed -i 's/content.trim().trim_prefix("0x")/content.trim().strip_prefix("0x").unwrap_or(content.trim())/' "$path-0.3.0/src/linux/platform.rs"
    fi
    mv "$path-0.3.0" "$path"
  fi
done
# GPUI 0.3.0 on Wayland can see modifiers or a key before a usable keymap
# when a virtual input device goes away. Ignore only those undecodable events.
# Apply to existing verified compatibility copies as well as clean builds.
keyboard=target/compat/gpui_platform_linux/src/linux/wayland/client.rs
if grep -qF 'let keymap_state = state.keymap_state.as_' "$keyboard"; then
  sed -i -E 's/let keymap_state = state\.keymap_state\.(as_mut|as_ref)\(\)\.unwrap\(\);/let Some(keymap_state) = state.keymap_state.\1() else { return; };/' "$keyboard"
fi
if [[ $(grep -cF 'let Some(keymap_state) = state.keymap_state.as_' "$keyboard") != 3 ]]; then
  echo 'Recheck the GPUI 0.3.0 Wayland keyboard compatibility patch.' >&2
  exit 1
fi
if [[ ${1:-} == prepare ]]; then exit 0; fi
cargo "${1:-build}" --config 'patch.crates-io.gpui.path="target/compat/gpui"' --config 'patch.crates-io.gpui-macros.path="target/compat/gpui-macros"' \
  --config 'patch.crates-io.gpui_platform_linux.path="target/compat/gpui_platform_linux"' "${@:2}"
