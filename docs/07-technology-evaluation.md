# 07 · Technology evaluation

The [Phase 1 addendum](25-desktop-preview.md#agent-interfaces-and-native-desktops) separates agent-authored controls from desktop toolkit selection and adds GPUI, Slint and A2UI to the evaluation. The [Nova benchmarks](26-desktop-benchmarks.md) follow this planning assessment. [ADR 010](adr/010-native-desktop.md) selects GPUI as the primary desktop. The matrix below predates the native prototype.

**Proposed, 2026-12-16.** Linked sources accessed on that date. The comparisons are engineering judgments. No local performance, battery, GPU or portability results exist yet.

## Decision method

The first release needs cancellable streams, a reliable local journal, native file and secret handling, a keyboard-accessible comparison view and reproducible Nix packaging. Score each bundle from 1 (significant integration work) to 5 (direct fit). Scores are priors for selecting prototypes, with deliberately high weight on user-visible desktop behavior. A failed safety or accessibility gate disqualifies a bundle regardless of score.

| Bundle | Linux & 4K 30% | UI building blocks 20% | Process control 20% | Delivery effort 15% | Other OS 10% | Distribution 5% | /5 |
|---|---:|---:|---:|---:|---:|---:|---:|
| Rust + Tauri 2 + React | 3 | 5 | 5 | 4 | 4 | 4 | 4.10 |
| Rust + Electron + React | 3 | 5 | 5 | 3 | 5 | 2 | 3.95 |
| TypeScript + Electron | 3 | 5 | 3 | 5 | 5 | 2 | 3.85 |
| Rust + GTK4 | 5 | 2 | 5 | 2 | 2 | 4 | 3.60 |
| Qt Quick with native bridge | 4 | 3 | 4 | 2 | 5 | 3 | 3.55 |

**Sensitivity.** A one-point loss on the Linux criterion puts Tauri below both Electron choices. GTK4 earns credit for native integration but rich diff, terminal and canvas work drives its cost. The lead is too small to justify committing before a shell trial.

## Core language and process model

| Choice and evidence | Cost or failure mode | Recommendation |
|---|---|---|
| Rust with Tokio, serde and a bounded SQLite writer. [Tokio process semantics](https://docs.rs/tokio/latest/tokio/process/) explicitly distinguish dropping a handle from stopping a child. | Compile time, async ownership and cross-platform process groups. Rust cannot secure a privileged child. | Start here for typed state transitions, reusable CLI, stream parsing and control of process lifetime. Reap explicitly. Isolate blocking DB and CPU work. |
| [TypeScript](https://www.typescriptlang.org/docs/handbook/2/narrowing.html) discriminated unions, Node SDKs, Electron. | Fastest all-web iteration. Types disappear at I/O, CPU work competes with events, native PTY/DB modules complicate packaging. | Strict TS for presentation and generated protocol types plus runtime validation. Strong fallback core if adapter SDK coverage dominates and a Node spike passes cancellation and distribution gates. |
| [Python task groups](https://docs.python.org/3/library/asyncio-task.html) and mature agent/evaluation libraries. | Packaging interpreters and native dependencies across three OSes, CPU isolation, extra IPC. | Optional offline experiments or isolated SDK adapters. Avoid a mandatory second runtime in the MVP. |
| [Go concurrency](https://go.dev/doc/effective_go#concurrency) and simple standalone workers. | Good network supervision. A separate language duplicates DTOs and build pipelines, cgo choices affect SQLite and desktop bindings. | Credible worker or entire engine alternative if the team has stronger Go expertise. No second core. |

## Desktop and frontend

* [Tauri process model](https://v2.tauri.app/concept/process-model/) and [capabilities](https://v2.tauri.app/security/capabilities/) support a small native bridge. [Wry](https://github.com/tauri-apps/wry/blob/dev/src/webkitgtk/mod.rs) uses WebKitGTK on Linux. System engines vary across Linux, WKWebView and WebView2. Test selection, clipboard, IME, composition and CSS on each. The [channel implementation](https://github.com/tauri-apps/tauri/blob/dev/crates/tauri/src/ipc/channel.rs) has dedicated IPC machinery. Batch deltas and measure round trips on the pinned 2.x build. [3.x alpha releases](https://github.com/tauri-apps/tauri/releases) including December CEF work merit observation only.
* Electron bundles a more uniform Chromium and Node environment with extra distribution and security update burden. Follow its [renderer isolation checklist](https://www.electronjs.org/docs/latest/tutorial/security/). Pin sandboxing, validate IPC senders, expose narrow methods. A [Tauri blank-window report](https://github.com/tauri-apps/tauri/issues/15936) concerns Xvfb. A [VS Code scaling report](https://github.com/microsoft/vscode/issues/270006) concerns mixed displays. Both are test cases, neither estimates prevalence. [ChatGPT Linux](https://learn.chatgpt.com/docs/linux/linux-app) documents XWayland fallback and native Wayland limitations.
* [GTK4 via gtk-rs](https://gtk-rs.org/) offers deep Linux integration. [Iced](https://docs.rs/iced/latest/iced/) offers a portable typed Rust UI, at the cost of more custom widgets. [Qt/QML](https://doc.qt.io/qt-6/licensing.html) is compelling for native multi-window and graphics-heavy tools. Budget for a C++ or Rust bridge, QML expertise and module-by-module licensing, including GPL-only or commercial components. Revisit native if both web shells fail.
* [React external stores](https://react.dev/reference/react/useSyncExternalStore) fit versioned view snapshots and [xyflow](https://github.com/xyflow/xyflow) provides React and Svelte graph controls. Prefer React with a per-lane subscription and virtualized transcript. [Svelte state proxies](https://svelte.dev/docs/svelte/$state) reduce component ceremony with comparable canvas availability. Choose it if React profiling shows excessive subtree churn and a representative Svelte port fixes it. [SolidJS](https://github.com/solidjs/solid) offers fine-grained updates, with more custom work to reuse the selected graph stack. Never parse a whole Markdown document on every token.

## Storage and coordination

| Candidate | Evidence | Decision |
|---|---|---|
| SQLite WAL + [FTS5](https://www.sqlite.org/fts5.html) | [One writer, same host, checkpoints and WAL-reset fix](https://www.sqlite.org/wal.html) | Local app data only, even for SSH projects. One writer, short reads, patched build 3.51.3 or later, foreign keys, integrity and backup tests. FTS5 BM25 behind scope filters. |
| [PostgreSQL MVCC](https://www.postgresql.org/docs/current/mvcc-intro.html) + [pgvector](https://github.com/pgvector/pgvector) | Concurrent access, exact search and approximate indexes with tuning and filtering tradeoffs | When multi-user writes or hosted coordination justify service deployment, migrations and tenancy. Avoid syncing an open SQLite file. |
| [sqlite-vec](https://github.com/asg017/sqlite-vec/releases) | Embedded search, alpha release activity | Trial as a statically linked extension against brute-force recall. No dynamic extension loading from projects. Include auxiliary files in deletion tests. |
| [LanceDB](https://github.com/lancedb/lancedb) | Apache-2.0 embedded multimodal and vector tables | Trial when document scale or multimodal retrieval merits a second index, compaction and deletion protocol. Keep original text and permissions authoritative. |
| Local transactional state machine | [T3 Code implementation](https://github.com/pingdotgg/t3code/blob/main/docs/internals/01_architecture.md) groups receipts, events, projections and outbound work | Use current-state tables plus ordered audit records and a transactional outbox. Simpler local recovery than full historical replay. Domain code owns invariants. |
| [Temporal history](https://docs.temporal.io/encyclopedia/event-history) and [Rust SDK releases](https://github.com/temporalio/sdk-rust/releases) | Rust 1.x releases including v1.4 in December, durable orchestration with replay constraints | Strong remote candidate when long-lived durable timers, cross-host retries and fleet operation outweigh running a service. Compare history growth, upgrade compatibility and idempotency burden. |
| [Restate Rust](https://github.com/restatedev/sdk-rust) and [journal protocol](https://github.com/restatedev/sdk-shared-core/blob/main/docs/service-invocation-protocol.md) | Server journal and replay for durable handlers | Compare keyed work and reattachment with Temporal in P8. Service operations and license review required. |

LangGraph checkpoints and Microsoft Agent Framework workflows are valuable reference designs. An agent SDK can own a reasoning loop inside a bounded step. Giving it global scheduling, credentials and durable state would make cross-runtime cancellation and accounting inconsistent. See [framework assessment](research/orchestration.md).

## Desktop qualification

1. Pin nixpkgs, Rust, Node, the JS package manager, lockfiles and the evaluation workload. Use a flake dev shell plus a packaged launch outside that shell. Check [NixOS Tauri guidance](https://wiki.nixos.org/wiki/Tauri) and [Nixpkgs packaging](https://nixos.org/manual/nixpkgs/stable/) for WebKitGTK 4.1, GTK schemas, wrapping, fonts and portal environment. Make Home Manager integration optional. Never assume GUI launches inherit Zsh PATH.
2. Feed identical offline streams into GPUI, Tauri 2 and Electron with two 4K displays, mixed scale, suspend, window migration and cold restart. Record compositor, GPU, engine and build versions. Run [the same gates](06-nonfunctional-requirements.md) on all three. Test real hardware as well as virtual CI.
3. If native input, accessibility or packaging fails a gate, bound the remediation trial and apply the [reversal criteria](adr/010-native-desktop.md#reversal-trigger). Keep the engine and CLI independent. Preserve isolation.
