# ADR 002 · Qualify the desktop shell on NixOS

**Host preference superseded on 2026-12-17 by [ADR 010](010-native-desktop.md).** B02 still requires qualification. Original proposal from 2026-12-16 follows.

Try Rust, Tauri 2 and strict TypeScript with React first. Compare Electron using the same renderer and engine. GTK4, Iced and Qt/QML remain alternatives if system webviews and Chromium both fail. Svelte is a credible UI fallback. The [decision matrix](../07-technology-evaluation.md) is sensitive to Linux quality.

Require mixed 4K scaling, IME, portal, keyboard, packaged startup, memory, latency, suspend and safe renderer isolation. Report failures on actual hardware and the [test method](../17-testing-and-evaluation.md). Do not select a shell on binary size alone. If Tauri misses a gate after the bounded remediation trial and Electron passes, change shells while retaining the core. The [first host checks](../25-desktop-preview.md) establish launch and IPC only. Compare a native GPUI pane before committing if it can meet the same text, accessibility and packaging gates.

**Evidence added 2026-12-17.** [Three release previews on Nova](../26-desktop-benchmarks.md) cover synthetic replay, startup, idle resource use and Tauri scaling. The workloads differ in UI completeness and engine isolation. Keep this decision open until the physical display and usability trials.
