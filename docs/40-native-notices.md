# 40 · Native dependency notices

**Linux preview · 2026-12-23 · Packaging evidence only**

Keep the preview private. The [original inventory](../scripts/native_notices.py) covers both Cargo dependency trees, including test tools and other targets. It records 693 crate versions. A top-level filename matched for 638. For the remaining 55, the package now includes the following additional evidence.

| Evidence | Versions | What the check establishes |
|---|---:|---|
| Upstream file | 50 | A file from the commit identified by the package, including upstream license guidance that may itself refer to other documents |
| Source header | 4 | The corresponding release archive includes a license or copyright header |
| Manifest declaration alone | 1 | The package declares a license. A standalone notice remains unresolved. |

Build `nix build .#notices --offline -o result-notices` or inspect `result/share/doc/formation/third-party` after building the desktop. Keep `licenses.csv` unchanged so actual release-archive coverage is visible. `supplemental.csv` indexes each extra file under `notices/<crate>-<version>` and identifies the outstanding declaration. It is also included with the [source bundle](27-foundation.md#source-and-license-review).

The [index](../desktop/gpui/notices/index.csv) maps exact versions to sources and SHA-256 digests. The [20 distinct texts](../desktop/gpui/notices/upstream.txt) preserve the upstream bytes. The build checks the review index, matches each upstream revision to the vendored package's version-control metadata, checks file digests, and rejects missing or extra coverage. The build uses the current location of the transferred gl-rs repository. The [packaged check](../scripts/check_native_notices.py) compares installed bytes and exercises alteration and truncation. No fetching occurs during this check.

**2026-12-27.** Tests that open the window without a display added 45 crate versions. All declare MIT, Apache 2.0 or both. They are not linked into the program. They are in the source bundle, so they are counted here. Three had no notice in their release. Their files come from the commits their releases name, and both texts were already among the 20.

**Fonts, 2026-12-27.** The desktop includes five font files. Formation Sans is a subset of [Inter](https://github.com/rsms/inter) made by [`build.py`](../desktop/gpui/fonts/build.py) and renamed. Code uses [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono). Both are under the SIL Open Font License 1.1. Their licences are in the [fonts folder](../desktop/gpui/fonts) and in `share/doc/formation/fonts` of the package. The interface icons were drawn for Formation and share its licence.

## Evidence still needed

* `dwrote 0.11.5`, `pathfinder_geometry 0.5.1` and the two Windows GNU import libraries from winapi 0.4.0 retain the start of their respective `src/lib.rs` files. The file and range are in the index. Related release trees were insufficient to establish an exact match for missing upstream files.
* `seahash 4.1.0` declares MIT. Its [repository listing at the crate revision](https://gitlab.redox-os.org/api/v4/projects/redox-os%2Fseahash/repository/tree?ref=94b632aeac099031c373599313d5b5f0acbbaec0&per_page=100) and vendored archive supplied no standalone notice in this check. Obtain the applicable notice before distribution. Do not guess a copyright holder.
* Review actual shipped code and data separately. The objc2 guidance flags SDK-derived material. Check transitive and nested components, compound license expressions, modified GPUI sources, system libraries and vendor artwork. The [artwork-free package](../desktop/gpui/ARTWORK.md) avoids bundling the optional vendor images.

## Upstream files

Accessed 2026-12-23. Each link identifies the exact file and commit. The package retains the author's wording, including any references to further review.

| Cargo releases | Upstream source |
|---|---|
| accesskit 0.24.1 | [LICENSE-APACHE](https://github.com/AccessKit/accesskit/blob/a55d3e1a18bb9ef0e4bccc9083fb13c3e0ad8969/LICENSE-APACHE) · [LICENSE-MIT](https://github.com/AccessKit/accesskit/blob/a55d3e1a18bb9ef0e4bccc9083fb13c3e0ad8969/LICENSE-MIT) |
| accesskit\_atspi\_common 0.19.1, accesskit\_consumer 0.38.0, accesskit\_macos 0.26.3, accesskit\_unix 0.22.1, accesskit\_windows 0.34.0 | [LICENSE-APACHE](https://github.com/AccessKit/accesskit/blob/c88605b96d04431f9c3c792464a0f2f253480e94/LICENSE-APACHE) · [LICENSE-MIT](https://github.com/AccessKit/accesskit/blob/c88605b96d04431f9c3c792464a0f2f253480e94/LICENSE-MIT) |
| anes 0.1.6 | [LICENSE-APACHE](https://github.com/zrzka/anes-rs/blob/378ac7461ecac29fde9e10df7b08359d1315a9ad/LICENSE-APACHE) · [LICENSE-MIT](https://github.com/zrzka/anes-rs/blob/378ac7461ecac29fde9e10df7b08359d1315a9ad/LICENSE-MIT), accessed 2026-12-27 |
| perf-event-open-sys2 5.0.6 | [LICENSE-APACHE](https://github.com/Phantomical/perf-event/blob/6e5e01cfec051b6ed683376bbd27be2198c4fca0/LICENSE-APACHE) · [LICENSE-MIT](https://github.com/Phantomical/perf-event/blob/6e5e01cfec051b6ed683376bbd27be2198c4fca0/LICENSE-MIT), accessed 2026-12-27 |
| perf-event2 0.7.4 | [LICENSE-APACHE](https://github.com/Phantomical/perf-event/blob/aa2a46d2929f6b063dfb6be71881977dd79dc83f/LICENSE-APACHE) · [LICENSE-MIT](https://github.com/Phantomical/perf-event/blob/aa2a46d2929f6b063dfb6be71881977dd79dc83f/LICENSE-MIT), accessed 2026-12-27 |
| block2 0.5.1, objc-sys 0.3.5 | [LICENSE.txt](https://github.com/madsmtm/objc2/blob/4fc083f1c6d6784577e38b0ee8dbd344481e2fd2/LICENSE.txt) |
| block2 0.6.2 | [LICENSE.md](https://github.com/madsmtm/objc2/blob/b4167b582b2f75f9a1be75495c41b765344fd03c/LICENSE.md) |
| dispatch2 0.3.1 | [LICENSE.md](https://github.com/madsmtm/objc2/blob/8852b424193ca41602281b3d7540d7c8ed51e49a/LICENSE.md) |
| gl\_generator 0.14.0 | [LICENSE](https://github.com/rust-windowing/gl-rs/blob/ea503e8d5fb6d73c6030e6191ce738cd3bf3433e/LICENSE) |
| harfrust 0.5.2 | [LICENSE](https://github.com/harfbuzz/harfrust/blob/efdae3142ab76a2f1524d72cff9e3dfdc5afd7ca/LICENSE) |
| jni-sys-macros 0.4.1 | [LICENSE-APACHE](https://github.com/jni-rs/jni-sys/blob/64d77b7a5f119d7b55b4e2c169a4668067ff59e6/LICENSE-APACHE) · [LICENSE-MIT](https://github.com/jni-rs/jni-sys/blob/64d77b7a5f119d7b55b4e2c169a4668067ff59e6/LICENSE-MIT) |
| khronos\_api 3.1.0 | [LICENSE](https://github.com/rust-windowing/gl-rs/blob/f150967b1c44ae888e6676f93f639ebc82771bdc/LICENSE) |
| lyon\_geom 1.0.20 | [LICENSE-APACHE](https://github.com/nical/lyon/blob/db98d26a1a90076a7a894262dcb51117eef643c8/LICENSE-APACHE) · [LICENSE-MIT](https://github.com/nical/lyon/blob/db98d26a1a90076a7a894262dcb51117eef643c8/LICENSE-MIT) |
| lyon\_path 1.0.19 | [LICENSE-APACHE](https://github.com/nical/lyon/blob/56219c95c658d4f39de7b190d98e57d5773ba241/LICENSE-APACHE) · [LICENSE-MIT](https://github.com/nical/lyon/blob/56219c95c658d4f39de7b190d98e57d5773ba241/LICENSE-MIT) |
| mac-notification-sys 0.6.16 | [LICENSE-MIT](https://github.com/h4llow3En/mac-notification-sys/blob/84e2028314b03e481a7f6890973a992b0c733301/LICENSE-MIT) |
| ndk-sys 0.6.0+11769913 | [LICENSE-APACHE](https://github.com/rust-mobile/ndk/blob/49bbbba16c58ff63cb8a0ad0eca5a9fb7ecaec25/LICENSE-APACHE) · [LICENSE-MIT](https://github.com/rust-mobile/ndk/blob/49bbbba16c58ff63cb8a0ad0eca5a9fb7ecaec25/LICENSE-MIT) |
| objc2 0.5.3 | [LICENSE.txt](https://github.com/madsmtm/objc2/blob/5237cbf081d04ef75a1f6a207b4018e7c1ae7438/LICENSE.txt) |
| objc2 0.6.5 | [LICENSE.md](https://github.com/madsmtm/objc2/blob/d7d2fa23ceaa5e6096c923b081040e5d81b3b9df/LICENSE.md) |
| objc2-app-kit 0.2.2, objc2-core-data 0.2.2, objc2-core-image 0.2.2, objc2-foundation 0.2.2, objc2-metal 0.2.2, objc2-quartz-core 0.2.2 | [LICENSE.txt](https://github.com/madsmtm/objc2/blob/e282618be4c3a3b9542957e0c8540e9588472ce8/LICENSE.txt) |
| objc2-app-kit 0.3.2, objc2-core-foundation 0.3.2, objc2-core-graphics 0.3.2, objc2-core-text 0.3.2, objc2-core-video 0.3.2, objc2-foundation 0.3.2, objc2-io-surface 0.3.2, objc2-metal 0.3.2, objc2-quartz-core 0.3.2, objc2-security 0.3.2, objc2-ui-kit 0.3.2, objc2-uniform-type-identifiers 0.3.2, objc2-user-notifications 0.3.2 | [LICENSE.md](https://github.com/madsmtm/objc2/blob/7b1abfd750a2cacaea71d6a56ecfb83cb7de560b/LICENSE.md) |
| objc2-encode 4.1.0 | [LICENSE.md](https://github.com/madsmtm/objc2/blob/8d214f5477365ffcbcbb7de058c86ed9a518efb7/LICENSE.md) |
| pathfinder\_simd 0.5.7 | [LICENSE-APACHE](https://github.com/servo/pathfinder/blob/c1baff34ca00e0fa77d9f5ca015dbbdc0b5268c0/LICENSE-APACHE) · [LICENSE-MIT](https://github.com/servo/pathfinder/blob/c1baff34ca00e0fa77d9f5ca015dbbdc0b5268c0/LICENSE-MIT) |
| profiling 1.0.18, profiling-procmacros 1.0.18 | [LICENSE-APACHE](https://github.com/aclysma/profiling/blob/8271551172eb6fa4cba47369aedd93790c623df9/LICENSE-APACHE) · [LICENSE-MIT](https://github.com/aclysma/profiling/blob/8271551172eb6fa4cba47369aedd93790c623df9/LICENSE-MIT) |
| rsqlite-vfs 0.2.0 | [LICENSE](https://github.com/Spxg/sqlite-wasm-rs/blob/3d8318430bacd7d6a1aafdf5b5e54fb0fee8d451/LICENSE) |
| spirv 0.4.0+sdk-1.4.341.0 | [LICENSE](https://github.com/gfx-rs/rspirv/blob/8afc3d0ac8e158128cd1410bb2e4b4c26ab11bb4/LICENSE) |
| svg\_fmt 0.4.5 | [LICENSE](https://github.com/nical/rust_debug/blob/93f414cd572b5c2781df93dbdc068ed13443d05a/LICENSE) |
| taffy 0.16.1 | [LICENSE](https://github.com/DioxusLabs/taffy/blob/d0ab9cf7344d702d2d24774d31e5237bde989c14/LICENSE) |
