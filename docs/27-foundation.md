# 27 · Phase 1 foundation qualification

**December 24 · Project controls.** [ADR 076](adr/076-project-controls.md) adds a separate Linux interaction process and a scoped stream interruption path. The standard desktop and optional [local dictation build](48-project-controls.md#voice-input) ship the same trusted-host examples. The [test procedure](48-project-controls.md#verification) separates headless input, private Wayland, virtual audio and hardware. Use the earlier worker to back up a v29 or v30 library before opening v31.

**December 23 · Installed package.** A [temporary-root check](../scripts/check_isolation.py) ran the packaged worker and desktop with only their Nix dependencies, a software Vulkan driver, fonts, a private Wayland socket and a disposable profile. It verified an uninitialized profile, visible version labels for two identically named local models, aligned rows across five cards, a typed project, 10,000 restored records and diagnostics. The checkout, development shell, provider clients, network and regular home were absent from the application environment. This is a packaging test on Nova. Independent hardware and untrusted code containment remain separate issues. See [final measurements](35-desktop-evaluation.md#final-package).

**Later coverage · 2026-12-23.** The original Phase 1 observations below describe their recorded build. Phase 2 extends the worker through [schema 22](15-data-model.md) and exercises [source removal](adr/038-shared-file-context.md), [local queue recovery](adr/041-serial-local-comparisons.md), [support diagnostics](adr/036-cleanup-and-diagnostics.md) and [feedback chronology](adr/043-rating-order.md). See the [current status](../PROJECT_STATUS.md) for reruns. The earlier physical and independent installation gaps still apply.

**2026-12-21 · Linux x86-64.** The primary deliverable is the Rust and GPUI desktop with its standalone local worker. The [backlog](20-implementation-backlog.md) defines the remaining release gates. See [ADR 026](adr/026-local-foundation.md) for behavior, alternatives and limits.

## Repeatable local checks

Use the [packaged commands](../README.md#verify-the-preview). Use only a disposable personal profile and synthetic data for fault injection. No external account, inference API, paid allowance or network destination is needed. A private network namespace has only loopback. The optional real model run uses already cached weights.

| Ticket | Evidence | Boundary |
|---|---|---|
| B01 | Pinned Nixpkgs, Cargo and UI locks, native notices and source bundle. Hardware and workload recorded below. | Release notice reconciliation and an independent machine remain open. |
| B02 | [Matched synthetic comparisons](26-desktop-benchmarks.md), private Wayland keyboard, clipboard, scale and layout probes. | Physical Hyprland, assistive technology, IME, hotplug and portal trials remain open. |
| B03 | Strict local v2 receipt protocol, fake loopback, one writer per profile, priority cancellation and process supervision. | The subscription and administration protocols retain their separate v1 behavior. |
| B04 | Atomic payload staging, migration, stale ID refusal, stop, crash, backup, restore and deletion. | No automatic replay. Backup expiry and cross-machine deletion remain open. |
| B05 | [Budget tests](../local/src/budget.rs) cover a 48-case integer admission grid, concurrent writers, unknown bounds, revocation and settlement. Client handles are private. | No metered routes. Local profile separation does not establish provider-side spending limits. |
| B06 | Whole file or exact UTF-8 lines, excluded bytes, stale file and history, changed model, invalid input and explicit confirmation. | Single local route, one text file. No automatic retrieval or upload. |
| B07 | Two installed Qwen models completed streams, isolated follow-up, restart and deletion with cloud disabled. The fixture rejects redirects, changed digests and cloud metadata. | Trust the installed daemon. A local process can report false metadata. |
| B08 | Native Single, project search, passive Markdown headings and fenced code, copy, explicit retry in a new branch, stop and reopen. | First automated walkthrough only. Human usability and full accessibility acceptance remain open. |

## Workload and measurements

Nova ran kernel 6.18.68 on an Intel Core Ultra 7 155H with 32,303,712 KiB reported RAM, AC power and the performance governor. The [private display](../scripts/bench.py) uses 1440 × 960 headless Sway with a virtual keyboard. The [workspace](../examples/workspace.json) is the matched desktop workload. The [local fixture](../scripts/check_local.py) supplies deterministic responses. [Recovery](../scripts/check_recovery.py) generates 500 conversations of 20 turns each and resets every hundredth turn to streaming before each run. Its cancellation case floods the worker with 480 frames of 128 bytes behind a 4 KiB stdout pipe.

| Worker check | Runs | p95 | Maximum |
|---|---:|---:|---:|
| Process launch through parsed history with 100 interrupted turns | 30 | 33.2 ms | 78.6 ms |
| Stop write through process exit under backpressure | 30 | 9.9 ms | 10.4 ms |

These are nearest-rank observations from a packaged worker under concurrent build load. They do not measure GUI paint, recovery after power loss, or termination inside a model daemon. The local model trial used Ollama 0.40.18 with temporary Qwen3 0.6B and Qwen2.5 0.5B imports. It checked transport and persistence only.

## Desktop trials

[Populated startup](../scripts/check_startup.py) launched the packaged desktop with `--local` on a new private Sway seat per run. After detecting a saved title, it opened New project, typed one character and verified the resulting SQLite commit. The second measure includes the click, 80 ms of deliberate input delays and persistence, so it bounds time to accepted input from above. Each condition used one discarded warm-up and 30 timed trials with 500 conversations and 10,000 completed turns. Both restored the same database before launch. Fresh directories reset the desktop caches. The OS page cache remained populated.

| Desktop caches | Median title visible | p95 title visible | Median key committed | p95 key committed |
|---|---:|---:|---:|---:|
| Reused | 489 ms | 748 ms | 609 ms | 875 ms |
| Fresh | 1,095 ms | 1,834 ms | 1,217 ms | 1,980 ms |

Both conditions fit the N01 targets on this setup. A physical cold boot remains unmeasured. The following separate [replay trial](../scripts/bench.py) used the same synthetic comparison on all three hosts. Times are p95 milliseconds after one warm-up and 30 reused-profile launches per host. Twenty runs stopped and ten completed. CPU and memory use a separate five-minute sample with each window mapped on its own display.

| Host | Visible | Clear | First text | Stop | Complete | Median PSS | One core |
|---|---:|---:|---:|---:|---:|---:|---:|
| GPUI | 703 | 52 | 139 | 40 | 2,014 | 132.7 MiB | 0.007% |
| Electron | 962 | 59 | 221 | 46 | 2,125 | 240.9 MiB | 0.603% |
| Tauri | 1,284 | 79 | 238 | 60 | 2,225 | 277.6 MiB | 2.713% |

GPUI kept the lowest visible startup and stop times. The replay test measures keystroke to visible change with synthetic timers. It cannot establish the two-display N02 event-to-paint target. These observations overlap builds and other private display tests on the same machine. The existing renderer, process isolation and focus differences still apply. Tauri exceeded the 1% CPU target. Recheck on physical displays at matched focus before attributing the difference to the framework.

The [100-cycle check](../scripts/check_cycles.py) opened the most recent local conversation and returned to the populated library in the same desktop process. Desktop PSS grew from 199.58 MiB at startup to 218.81 MiB at cycle 10 and 220.26 MiB at cycle 100. SQLite and sidecars totaled 864,256 bytes at every ten-cycle sample. One desktop process remained at each sample. The initial rise largely leveled off. This does not rule out smaller leaks or measure GPU allocations.

## Source and license review

Run `nix build .#source-bundle -o result-source` from a complete tracked checkout. In a Git working tree Nix can omit untracked files. For a local rehearsal with untracked project sources, review a separate source-only snapshot first. Use `nix build "path:$snapshot#source-bundle" --offline -o result-source` with an absolute path. Keep profiles, agent instructions, temporary files and credentials out of that directory. Compare the snapshot and installed sources byte for byte, then confirm the same default and local-worker outputs resolve from the snapshot. The output includes the flake inputs by reference through the lock, Formation build sources, Cargo vendor trees, three original GPUI archives and the [compatibility edits](../desktop/gpui/build.sh). The desktop links to the [generated inventory](../scripts/native_notices.py) at `share/doc/formation/third-party/licenses.csv`. A changed version, declaration or notice filename requires a new inventory review. This inventory covers the native dependency locks across targets, including build and test dependencies. It is broader than the Linux executable. It excludes separately installed clients, models, the web prototypes and Nix system libraries.

641 distinct crate versions declared licenses. 589 supplied recognized top-level notice files. The [Phase 2 notice review](40-native-notices.md) adds upstream files for 47 versions and release source headers for four more. One declaration lacks a separate notice. Review actual artifacts before public distribution. Retain the complete source and build materials for the exact version under [AGPL section 6](https://opensource.org/license/agpl-3.0). For a modified network deployment, provide the section 13 source offer. Preserve [MIT notices](https://opensource.org/license/mit) and [Apache 2.0 license, modification and applicable NOTICE information](https://www.apache.org/licenses/LICENSE-2.0). Include the GPUI changes in the release record.

The three [MPL 2.0](https://www.mozilla.org/en-US/MPL/2.0/) declarations are cbindgen, dwrote and option-ext. Check actual distribution and provide applicable covered source with retrieval instructions. Preserve both parts of the compound expressions for unicode-ident and libfuzzer-sys. Review Unicode data and NCSA notices separately. The GPL and LGPL alternatives on self_cell and r-efi also offer Apache 2.0. Check linked system components and nested third-party assets before publishing. No distribution clearance is implied. Primary license texts accessed 2026-12-21.
