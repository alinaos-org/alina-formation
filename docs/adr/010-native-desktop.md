# ADR 010 · Rust and GPUI as the primary Formation desktop

**Accepted 2026-12-17 by owner direction for Phase 1.** Supersedes the provisional host order in [ADR 002](002-desktop.md). The production release criteria still apply.

## Decision and evidence

Develop desktop workflows in Rust with GPUI first. On x86_64 NixOS Wayland, the default flake package and `nix run .` open the native desktop. Preserve the portable Rust engine and keep platform text services, clipboard, display, file export and playback timers in the host. No provider integration or OS dependency enters the engine.

The [first Nova trial](../26-desktop-benchmarks.md) favored the smaller GPUI prototype for launch and idle memory. The native interface has since changed. The original results only describe the earlier builds. The [native walkthrough](../../scripts/check_native.py) tests the expanded offline use cases separately.

## Alternatives and consequences

* Electron remains available as `nix run .#electron` for a packaged Chromium reference with a separate engine process.
* Tauri remains a WebKit comparison host with the same React UI as Electron. Its invalid-DPI workaround stays covered.
* GPUI gives Formation one primary language and direct control over drawing and input. The cost is ownership of editor behavior, keyboard focus, platform integration and accessibility. GPUI 0.3 still needs three pinned compatibility patches. The prototype uses an in-process engine, timed handoffs and session-only decisions.

## Reversal trigger

Reopen this decision if the native app cannot meet the [desktop gates](../17-testing-and-evaluation.md#desktop-selection-experiment) after a bounded remediation trial, if a compatible GPUI release cannot be maintained, or if required platform accessibility or text services prove impractical. Repeat the comparison with equivalent features and process isolation. A switch should preserve the engine, fixture protocol and user workflows.
