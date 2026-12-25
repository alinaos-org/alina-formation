# 26 · Formation Desktop benchmarks on Nova

[2026-12-21 follow-up](27-foundation.md) adds a populated local launch test, worker backpressure, repeated synthetic replay and five-minute idle samples. Earlier measurements below retain their original conditions.

**2026-12-17 · Phase 1 offline preview.** Three release builds ran the same two-answer [workspace isolation example](../examples/workspace.json). No model, account, network inference or spending was involved.

## After offline feature parity · 2026-12-17

**Keep GPUI as the primary desktop.** It opened fastest with an existing profile and used about half the memory of Electron. Tauri opened fastest with a new profile. Its idle CPU exceeded the proposed 1% of one core. Startup order depends on the condition.

The new native build includes the multiline editor, selection, checklist, per-answer retry and decision history. The [measured builds](benchmarks/2026-12-17-parity/builds.sha256) remained fixed through the launch and idle series. Local chat persistence and Ollama were outside this workload. These are desktop replay measurements. They cannot estimate model latency.

Run `python3 scripts/summarize.py docs/benchmarks/2026-12-17-parity` to validate and reproduce the tables from [reused](benchmarks/2026-12-17-parity/warm/trials.csv), [fresh](benchmarks/2026-12-17-parity/fresh/trials.csv) and [idle](benchmarks/2026-12-17-parity/idle/idle.csv) samples. See the [commands](../README.md#benchmark-the-desktop-hosts), [timing definitions](#timing-results) and [test method](#how-to-repeat-and-interpret-the-test) below. Timings are **median / p95 in milliseconds**. Lower is faster.

### Reused profiles after parity

| Host | Visible | Clear | First text | Stop | Complete |
|---|---:|---:|---:|---:|---:|
| GPUI | 246.8 / 346.6 | 34.2 / 42.7 | 115.1 / 128.8 | 28.8 / 42.1 | 1995.4 / 2002.8 |
| Electron | 399.4 / 592.2 | 37.0 / 47.1 | 133.6 / 179.7 | 32.6 / 41.5 | 2023.5 / 2043.5 |
| Tauri | 483.3 / 651.2 | 48.9 / 56.1 | 137.8 / 158.0 | 38.2 / 56.4 | 2039.9 / 2055.2 |

### Fresh profiles after parity

| Host | Visible | Clear | First text | Stop | Complete |
|---|---:|---:|---:|---:|---:|
| GPUI | 551.5 / 680.9 | 17.6 / 41.0 | 113.8 / 121.8 | 26.9 / 38.1 | 1994.0 / 1999.5 |
| Electron | 1258.7 / 1531.8 | 33.0 / 47.6 | 128.9 / 155.2 | 30.6 / 39.6 | 2021.4 / 2027.9 |
| Tauri | 472.8 / 586.1 | 49.6 / 54.9 | 136.1 / 154.7 | 38.9 / 52.6 | 2036.7 / 2041.7 |

### Five minutes idle after parity

| Host | Processes | Median MiB PSS | Peak sampled MiB PSS | One core |
|---|---:|---:|---:|---:|
| GPUI | 1 | 115.5 | 116.3 | 0.010% |
| Electron | 8 | 232.4 | 239.0 | 0.513% |
| Tauri | 3 | 199.3 | 203.9 | 1.823% |

Each timing condition includes 30 measured launches per host after a warm-up, split into 20 cancellations and 10 completions. The idle run has 61 samples per host with stable process sets. All three stayed below 450 MiB. GPUI used about 42% less memory than Tauri and 50% less than Electron. The editor uses a static caret. Tauri and Electron use browser text controls.

**Change since the first trial.** GPUI median startup rose from 230.5 to 246.8 ms with a reused profile and from 464.0 to 551.5 ms with a fresh one. Tauri's fresh median moved from 520.6 to 472.8 ms. GPUI's median idle PSS moved from 115.2 to 115.5 MiB. Other applications and scheduler timing also varied, so the new features alone cannot explain these changes.

**Conditions.** Nova was on AC power with the performance governor and kernel 6.18.66. The [private Wayland harness](../scripts/bench.py) used the same synthetic workload, timers, order rotation, scale and pixel probes as the earlier trial. Both GPUI and Electron used packaged Nix builds outside the development shell. Tauri used a rebuilt release binary with the same HTML as Electron. Only Electron separates its replay engine into a child. Fresh means empty application directories with potentially warm system caches. Electron logged 26 transient GPU command-buffer failures in the reused suite and 28 in the fresh suite including warm-ups. All windows passed the visible response checks.

### Editor focus after parity

The [focus test](../scripts/check_focus.py) recorded three separate 30-second intervals with Tab and Shift+Tab between them. The [samples](benchmarks/2026-12-17-parity/focus/focus.csv) report CPU as a percentage of one core. Zero ticks means usage below the roughly 0.033% resolution of this interval.

| Host | Prompt | Next control | Prompt again |
|---|---:|---:|---:|
| GPUI | 0 ticks | 0 ticks | 0 ticks |
| Electron | 0.467% | 0.033% | 0.400% |
| Tauri | 1.965% | 0 ticks | 1.299% |

Tauri exceeded the idle budget in both focused intervals. Profile the focused WebKit editor on physical Wayland before changing its behavior. The test does not isolate which renderer task accounts for the difference.

## Original prototype · 2026-12-17

The remainder of this chapter records the earlier trial before the native workflow expansion.

**Recommendation at the time.** Continue the GPUI prototype for the next editing and accessibility trial. It opened fastest in both conditions. The gap narrowed once replay started. With reused profiles, Electron opened about 90 ms ahead of Tauri. With fresh profiles Tauri opened about 866 ms ahead of Electron. Keep Tauri as the working alternative for the existing React UI and Electron as the packaged reference.

## Tauri scaling

The [collapsed window](previews/tauri-headless.png) also reproduced on Nova’s physical Hyprland display at 100% scale. The Wayland window was 931 × 1116. GTK reported −1 for logical DPI and WebKit exposed a negative viewport. Counting DOM nodes had allowed the old hidden smoke check to pass.

The [Linux startup fix](../desktop/tauri/src/main.rs) initializes GTK before creating the webview and supplies 96 logical DPI only for an invalid reading. Valid positive DPI and compositor scale stay intact. The [shared renderer](../ui/src/main.tsx) also checks the current width as soon as it subscribes to layout changes. The Tauri build tracks changes to the bundled UI.

The corrected window showed both answers and the prompt on the physical panel. The visible smoke check waits for fonts and animation frames, checks both card widths, their horizontal bounds and the prompt geometry, and exercises the Rust bridge. The [scale test](../scripts/check_scales.py) passed window creation at 100%, 125%, 150% and 200% on private Wayland outputs. It then found both answer headings and the Replay button as the same window changed from 200% back through all four scales. The logical area stayed at 1440 × 960. Mixed physical displays and hot unplug remain untested.

![Corrected Tauri comparison with two responses and a visible composer](previews/tauri-fixed.png)

## Timing results

Each cell shows **median / p95 in milliseconds**. Lower is faster. The p95 uses the nearest rank. Each profile type has 30 measured starts per host, including 20 stops and 10 complete replays. With just 10 completions, their p95 is the largest observation.

### Reused profiles

| Host | Visible | Clear | First text | Stop | Complete |
|---|---:|---:|---:|---:|---:|
| GPUI | 230.5 / 280.5 | 16.8 / 33.0 | 113.8 / 115.4 | 27.1 / 30.5 | 1993.3 / 1995.0 |
| Electron | 384.2 / 506.1 | 32.8 / 40.8 | 129.3 / 177.2 | 29.8 / 41.7 | 2022.7 / 2030.5 |
| Tauri | 474.4 / 576.2 | 48.1 / 53.9 | 134.3 / 153.1 | 32.1 / 47.9 | 2037.9 / 2044.9 |

### Fresh profiles

| Host | Visible | Clear | First text | Stop | Complete |
|---|---:|---:|---:|---:|---:|
| GPUI | 464.0 / 601.3 | 16.9 / 42.1 | 114.3 / 122.8 | 27.8 / 37.1 | 1992.6 / 1997.7 |
| Electron | 1387.0 / 1807.9 | 36.2 / 48.5 | 138.3 / 149.4 | 37.3 / 41.2 | 2024.0 / 2040.8 |
| Tauri | 520.6 / 701.1 | 49.2 / 68.4 | 138.0 / 156.5 | 37.9 / 54.6 | 2034.8 / 2047.3 |

* **Visible** starts immediately before process launch and ends when Replay is enabled and text appears in both answers. This includes process startup, rendering and pixel sampling. The private compositor and keyboard start before the clock.
* **Clear** measures Enter to both old answers disappearing. This is a visible response to the first keystroke sent after the window passes the visibility check. It does not identify the earliest instant a key could have been accepted.
* **First text** measures from that same Enter to new text in both answers. Each replay uses an intentional 85 ms timer between chunks. The measurement includes that delay, engine calls and rendering.
* **Stop** measures Escape to Replay becoming available again. Escape follows the first text and busy state by about 250 ms. This records local UI acknowledgement only. Provider settlement and supervised shutdown need separate tests.
* **Complete** measures Enter to Replay becoming available without cancellation. Scripted pacing dominates the roughly two-second run.

## Five-minute idle results

| Host | Processes | Median MiB PSS | Peak sampled MiB PSS | One core |
|---|---:|---:|---:|---:|
| GPUI | 1 | 115.2 | 115.2 | 0.003% |
| Electron | 8 | 230.3 | 234.0 | 0.377% |
| Tauri | 3 | 203.8 | 208.4 | 1.280% |

All three previews stayed visible simultaneously on separate virtual outputs. After five seconds to settle, the [runner](../scripts/bench.py) sampled each process tree every five seconds from 0 through 300 seconds. PSS divides shared pages among their users. Values sum Linux `smaps_rollup` PSS across the application and its descendants, including renderer, GPU or engine children where present. They exclude compositor and test utilities. CPU uses the change in user and system ticks over the full interval as a percentage of one core. The summary withholds CPU when the observed process set changes.

All three stayed below the proposed 450 MiB limit. Tauri exceeded the 1% CPU target while the prompt had focus. GPUI registered just one 10 ms CPU tick in five minutes. Its basic input lacks the full editor and blinking text cursor of the web interfaces.

### Does prompt focus matter?

A separate [focus check](../scripts/check_focus.py) moved keyboard focus from the prompt to the sources button and back. Screenshots confirmed each change. Across [three 30-second intervals](benchmarks/2026-12-17/focus/focus.csv), Tauri used **1.33% → below measurement resolution → 1.23%** of one core. Electron used **0.27% → 0.03% → 0.37%**. One tick is about 0.033% of one core over 30 seconds. This points to work associated with the focused editor. Profiling on a physical display is needed to isolate the cause. Keep the prompt ready for typing while investigating.

## How to repeat and interpret the test

Follow the [build and run commands](../README.md#benchmark-the-desktop-hosts). Recompute the tables with [summarize.py](../scripts/summarize.py) from the raw samples for [reused profiles](benchmarks/2026-12-17/warm/trials.csv), [fresh profiles](benchmarks/2026-12-17/fresh/trials.csv) and [idle](benchmarks/2026-12-17/idle/idle.csv).

* **Machine.** Nova, Core Ultra 7 155H, 22 logical CPUs, integrated Intel graphics, about 30 GiB RAM, AC power, performance governor, NixOS 27.05.20261201.c555305 and kernel 6.18.66. The physical Hyprland 0.57.2 session had one 1920 × 1200 panel at 60 Hz. Other desktop activity was possible.
* **Builds.** The Nix package uses Electron 45.4.1 and a Rust child over stdio. Tauri 2.13.1 uses WebKitGTK 2.54.3 and GTK 3.24.52. Its UI files matched the packaged Electron renderer byte for byte. GPUI 0.3.0 uses the [local compatibility patches](../desktop/gpui/build.sh) and a simpler native view with fewer features. Tauri and GPUI run the Rust engine in process. GPUI prepares the initial answers through the engine while the web views start with fixture content. All use the engine for replay. The Rust binaries ran outside the development shell, with the native library path supplied for GPUI. Only Electron had a Nix application package.
* **Isolation.** Each timed launch gets a new headless Sway 1.12 display using pixman at 1440 × 960, 100%, Wayland only. Virtual keystrokes and screenshots target only that display. The runner uses the actual pixels of the button and the first letters in each lane. Polling, key injection, sequential screen reads and frame scheduling add overhead. Small differences within a frame have limited meaning. The detector depends on this layout, font and color palette.
* **Order and caches.** The reused-profile suite ran first. Each host retained its own temporary XDG cache, data, state and configuration directories. The fresh suite replaced those directories for every start. Each suite rotates launch order each round and excludes round zero, which includes a screenshot. System and filesystem caches stayed warm. A fresh profile is distinct from a cold boot.

**Diagnostics.** Across the two launch suites, including warm-ups, Electron logged 31 transient GPU command-buffer errors in the reused suite and 27 in the fresh suite. All measured windows still rendered and responded. Check acceleration on the physical setup before extrapolating. An earlier unpackaged Electron keyboard probe segfaulted. A separate GPUI setup probe panicked in the Wayland keyboard modifiers handler when a virtual display was reused without a usable keymap. A persistent keyboard and fresh display per launch avoided that condition in this series. Keyboard hotplug remains a risk.

The [quality targets](06-nonfunctional-requirements.md) and [desktop experiment](17-testing-and-evaluation.md#desktop-selection-experiment) remain open. This short preview has no populated persistent project, 10,000-message history, live inference, saturated output queues or repeated-cycle leak test. The next comparison needs equal engine isolation, real text editing, IME, accessibility, portals, suspend and mixed 4K displays. macOS and Windows remain untested. [ADR 010](adr/010-native-desktop.md) later superseded the provisional host order.
