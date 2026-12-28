# 35 · Reading, streaming and recovery

**Nova · December 22–23, 2026 · Linux Wayland · Synthetic test data only**

## What was measured

The desktop, loopback worker, synthetic responders and private software compositor ran on Nova. Two simultaneous scripted answers, 50 events per second per answer, 10,000 earlier turns and two virtual 4K outputs put pressure on the UI. The [private paint helper](../scripts/test-paint.c) recognizes markers on the isolated test seat. Raw results contain timings, counts and build digests. A committed marker is visible in a separate database reader. A painted marker is visible at the compositor. Neither time measures human reaction or the physical display. Keep the physical N02 test open.

For the first change, the worker combines text already waiting in its channel. See [ADR 045](adr/045-stream-commits.md). A separate [burst fixture](benchmarks/2026-12-22/paired-bursts.json) counted a mean of 82.7 SQLite answer appends per 800 deltas, down from 800. Under paced load, [one series](benchmarks/2026-12-22/paired-streams.json) measured text p95 of 199.9 → 142.2 ms and pointer p95 of 144.2 → 307.2 ms. A [repeat](benchmarks/2026-12-22/paired-streams-repeat.json) measured 99.8 → 99.3 and 95.9 → 122.0 ms. A preliminary run that failed to observe the last paint marker on both lanes was not a complete series. The reduction in writes was clear. Pointer timing regressed in these observations. We make no claim of an overall latency improvement.

## A second experiment with polling

Keep the same worker and compare the 24 ms timer to an [experimental 40 ms timer](benchmarks/2026-12-22/experimental-polling.patch) when multiple replies are active and none are queued or stopping. The [benchmark](../scripts/benchmark_streams.py) alternated builds in ABBA BAAB order, with three trials per visit and four visits per build. Each series has 24 trials. Use the median of the four within-trial p95 times as the primary statistic, and inspect the p95 across pooled observations separately. A key event is measured only when the column can move. There were 115 and 116 measured resize steps per series, respectively. All interactive runs also required a retained text highlight and complete final answers.

Before running, require at least a 5% reduction in the primary resize or pointer statistic, at most 5% degradation in the other, both pooled text p95 times under 150 ms, no median text p95 increase over 25 ms, and no lost content. Repeat any favorable outcome before changing the default. Use CPUs 12–21 for both builds. The [first series](benchmarks/2026-12-22/paired-input.json) passed. The [repeat](benchmarks/2026-12-22/paired-input-repeat.json) failed. All times below are milliseconds, current → candidate.

| Measure | First median of p95 | First pooled p95 | Repeat median of p95 | Repeat pooled p95 |
| --- | ---: | ---: | ---: | ---: |
| Text | 99.6 → 91.2 | 138.4 → 93.7 | 120.7 → 130.4 | 106.7 → 111.7 |
| Text during resize | 98.2 → 110.7 | 98.3 → 106.5 | 99.5 → 126.2 | 108.8 → 111.1 |
| Pointer hover | 85.2 → 82.0 | 85.6 → 84.1 | 82.0 → 82.3 | 82.8 → 84.2 |
| Keyboard resize | 85.2 → 76.8 | 82.5 → 77.5 | 78.2 → 76.4 | 78.4 → 109.5 |

**Keep the 24 ms polling interval.** In the repeat, median resize p95 improved by only 2.3%, pointer p95 rose and text during resize cost another 26.7 ms. The first series included a 1,491.7 ms maximum paint delay in the current build and a 1,435.7 ms commit delay during the same trial. Neither run was discarded. Scheduling, input sampling and storage activity varied. A small trial with a virtual display cannot establish a small timing advantage. These builds preceded the final keyboard focus changes.

To recheck the summaries in the source tree after building the private [test tools](reference.md#verify-the-preview), run the following.

```sh
PYTHONPATH=scripts result-tools/bin/python3 -B - <<'PY'
import json
from pathlib import Path
from benchmark_streams import analyze
for name in ("paired-streams", "paired-streams-repeat", "paired-input", "paired-input-repeat"):
    record = json.loads((Path("docs/benchmarks/2026-12-22") / (name + ".json")).read_text())
    assert analyze(record["runs"]) == record["summary"], name
    print(name, "verified")
PY
```

## Recovery under a stalled writer

The [contention test](../scripts/check_stalls.py) holds a second SQLite write transaction after the first streamed text becomes visible. No later text is emitted during the hold. Release allows both serial lanes to complete. With a stop request, forced worker exit or lock timeout the next process observes one uncertain start and one unsent request. Two receipt reads and two history reads cause no additional inference. Integrity and foreign keys hold. This fixture tests lock contention. Device faults and power loss remain open.

## Stopping during request delivery

A supervised client can also stall **before** the first answer. The [pipe test](../scripts/check_input.py) limits a synthetic reader's input pipe to 4 KiB and sends a 5,976-byte Unicode request. In the original reproduction, Stop took 6,023.6 ms and the client subsequently received the full request. One more baseline run per client took about six seconds. Whether the reader saw the end depended on scheduling.

[After the change](adr/049-supervised-clients.md), the [90 measurements](benchmarks/2026-12-22/stalled-input.json) were taken with the packaged worker, 30 per client. The 95th percentiles were 25.7 ms for Codex, 22.6 ms for Claude and 19.5 ms for Gemini. None of these scripts saw a complete late request. A separate slow reader received exactly one intact prompt on each protocol. All clients were stand-ins. Keep the recorded starts and uncertainty. Exiting a local client cannot establish that a remote request was cancelled or a particular allowance was charged.

### Repeat cancellation check

A concurrent regression run failed in fixture setup. The simulated Claude process lacked an initial readiness message. The operating system could let the second status check finish before the mock reader shrank the 5,976-byte payload's pipe to 4 KiB. Delaying that reader by 350 ms reproduced a busy-pipe error. The [fixture](../scripts/check_live.py) now makes the second scripted check wait for the smaller pipe. It does not change the worker's identity checks. The same artificial delay then succeeded. An intact non-stalled request was also verified with each of the three protocols.

In the [repeat series](benchmarks/2026-12-23/stalled-input.json), 30 trials per client yielded stop-to-exit p95 times of 21.0 ms for Codex and 19.7 ms for each of Claude and Gemini. No complete late prompt reached a stand-in. These process tests contribute evidence to N04. The absence of a remote settlement guarantee remains explicit.

## Closing a completed request

A 100-cycle trial on December 23 stopped after more than 90 returns. The [failure frame](previews/native-early-reply.png) shows the scorecard with a model-shutdown warning even though there was no inference. The one-shot worker could flush a report before exiting. Escape during that interval treated the visible report as a pending request.

[ADR 053](adr/053-worker-replies.md) now stages the terminal response while continuing to display progress. A synthetic process holds the real worker response for at least 450 ms, with and without an open output pipe. The original binary displayed the report too soon. In the installed replacement, the first Escape returned to the project. An unsuccessful exit and a three-second hang each withheld the report. Another request succeeded. History followed by an explanatory error remains a valid partial result. See the [reproduction](../scripts/check_worker_exit_ui.py).

## Large projects

The next trial alternated Performance and the library 400 times. With [all 2,500 rows](benchmarks/2026-12-23/all-rows.json) drawn on every return, anonymous proportional memory rose from 165,080 KiB at cycle 30 to 177,132 KiB at cycle 400. The file descriptor and thread counts remained 56 and 124. Overall proportional memory also depends on other processes sharing libraries on Nova.

A [control](benchmarks/2026-12-23/list-control.json) sent 240 inert keystrokes on the stationary screen, opened 100 dashboards using the mouse and repeated both steps. The two sets of keystrokes added 40 and 368 KiB of anonymous memory. The two sets of pointer interactions added 14,024 and 2,856 KiB, with the initial layout cost included in the first. A diagnostic jemalloc profile identified repeated allocation growth in the GPUI layout path for child lists. Two exploratory wrappers failed at the final screenshot due to a missing output directory variable. The first profiler library used prefixed symbols and produced no samples. The second provided interval profiles before the capture error. Both are excluded from timing comparisons. The uninstrumented [resource test](../scripts/check_dashboard_load.py) is the source of the reported deltas.

[ADR 054](adr/054-library-pages.md) limits each visible list to 32 records. The first paging build increased by 68 KiB over the same 370-cycle interval. This change limits rendering and leaves complete project search available. It does not limit metadata reads. The observed memory pattern alone cannot establish that the original cache would grow indefinitely.

### Comparison protocol

Before collecting the matched series, assign A to the build with the worker-exit fix and all rows, B to the final paged library. The [benchmark](../scripts/benchmark_library.py) uses the identical packaged worker and the order ABBA BAAB. Pin the test processes to CPUs 12–21. Each visit restores 2,500 synthetic conversations with 10,000 attempts and 5,000 ratings on a new seat. Use 100 transitions in each direction and the difference in anonymous proportional set size from cycle 30 to 100. Use medians across four visits for each p95 and memory difference. Inspect the pooled p95 and maxima separately.

Retain the optimization if median return p95 falls by at least 20%, median time to open at p95 increases by at most 10%, median anonymous growth falls by at least half and navigation remains correct. Require stable database size, a single application process at the sampling points and both keyboard and pointer tests. A rotating order reduces simple time trends. These are small same-host trials with synthetic input and a software compositor.

### Matched outcomes

The [eight measurements](benchmarks/2026-12-23/library-pairs.json) met all three retention criteria. The following times include the test input and screen capture. Maximum time to open got worse even as the median and pooled p95 improved.

| Action | Median of trial p95, ms | Pooled p95, ms | Largest observation, ms |
| --- | ---: | ---: | ---: |
| Open Performance | 166.4 → 156.2 | 170.7 → 167.9 | 205.0 → 217.6 |
| Return to chats | 169.2 → 37.4 | 177.0 → 39.2 | 219.6 → 60.8 |

Median return p95 fell 77.9%. Median anonymous memory growth fell 97.9%, from 2,274 to 48 KiB. At cycle 100 the median anonymous footprint across visits was 166,318 → 97,362 KiB. Every sample recorded one process, 56 descriptors and 8,212,480 database bytes. Each process kept its starting thread count, which varied from 63 to 65 across trials. The [navigation test](../scripts/check_library_ui.py) exercised keyboard, pointer and assistive technology across 99 conversations, 36 matches in conversation bodies and 65 decisions.

In the separate, unpinned [400-cycle rerun](benchmarks/2026-12-23/paged.json), the last 370 cycles added 36 KiB, from 98,884 to 98,920. The same interval [before paging](benchmarks/2026-12-23/all-rows.json) added 12,052 KiB. Time to open at p95 fell from 257.6 to 131.4 ms, and p95 return time from 236.9 to 34.9 ms. Both used 124 threads and 56 descriptors. Background load varied. Prefer the interleaved trials for attribution.

For a repeat on Nova, the first argument must be a trusted build with the previous list renderer and the identical worker. The earlier binary may eventually leave the Nix store. Use a CPU set available on the test host and record any differences. This writes a new result in `target/local-check/`.

```sh
before=/nix/store/264886yass634yr9nqji083bfhh76a31-formation-desktop-0.1.0
taskset -c 12-21 unshare -Un --map-current-user --keep-caps bash -ec '
  ip link set lo up
  result-tools/bin/python3 -Bu scripts/benchmark_library.py "$1" result
' _ "$before"
```

## Final package

The December 23 native output is `/nix/store/xmis70xzr558g4kjlwra51gdkhxny2p1-formation-desktop-0.1.0`. It includes the same worker used by both long-list builds. A clean source copy and the working tree resolved to identical Nix paths for each binary. A forced offline rebuild of each derivation matched the existing output. The [receipt](benchmarks/2026-12-23/verification.json) includes the SHA-256 digests and the module lists. The [installation trial](27-foundation.md) ran with no checkout, regular profile, provider applications or internet. This was on the same host.

### Worker latency

The [worker trials](benchmarks/2026-12-23/verification.json) used the same installed worker and measured through receipt of parsed JSON in a separate process. Each entry is the 95th percentile of 30 trials, in milliseconds. Other workloads overlapped on Nova. The second group later encountered the separate pipe fixture failure. Its latency measurements are retained.

| Operation | Initial | Recheck | Complete repeat |
| --- | ---: | ---: | ---: |
| Recover 10,000 turns with 100 interrupted starts | 25.7 | 37.9 | 27.9 |
| Stop under output backpressure | 11.9 | 11.1 | 11.1 |
| Scorecard for 10,000 attempts | 79.3 | 153.9 | 107.0 |
| Replay up to 512 of 2,500 four-way comparisons | 97.1 | 180.9 | 127.0 |

These trials support the N04 local stop and N06 recovery time targets under the tested conditions. Neither disk failures nor actual power loss were simulated. See the [requirements](06-nonfunctional-requirements.md) for the remaining conditions.

### Opening a saved project

The [startup records](benchmarks/2026-12-23/startup.json) follow the earlier [populated launch protocol](27-foundation.md#desktop-trials). Each condition uses one discarded warm-up followed by 30 launches, 500 synthetic conversations and 10,000 turns. After recognizing a saved title, the test clicks New project, types one character and observes the committed project. This includes 80 ms of deliberate input delays. Fresh desktop caches still benefit from the OS page cache. The earlier and later builds used different database schemas and ran at different times. Treat this as a recheck of N01. Physical cold start remains open.

| Condition | Previous title p95 | Current title p95 | Previous key commit p95 | Current key commit p95 |
| --- | ---: | ---: | ---: | ---: |
| Reused | 748 ms | 392.0 ms | 875 ms | 511.5 ms |
| Fresh | 1,834 ms | 794.2 ms | 1,980 ms | 917.4 ms |

In a separate run, opening and closing a conversation 100 times took the proportional footprint from 177.75 MiB at startup to 191.66 at cycle 10 and 193.93 at cycle 100. The database stayed at 937,984 bytes. The earlier observations were 199.58, 218.81 and 220.26 MiB.

### Upgrade to Develop

On December 23 the [paired launch test](../scripts/check_develop_startup.py) compared the previous package on a version 22 library, the new package opening that same library for the first time, and the new package with the migration to version 29 already complete. Each launch received a separate database copy. One pass per condition warmed up the system. The measured passes cycled through all six orders five times. The [fresh profiles](benchmarks/2026-12-23/develop-startup-fresh.json) and [reused desktop caches](benchmarks/2026-12-23/develop-startup-reused.json) each include 90 measured launches.

| Desktop caches | Package and library | Title median (ms) | Title p95 (ms) | First edit saved median (ms) | First edit saved p95 (ms) |
|---|---|---:|---:|---:|---:|
| Fresh | Previous, v22 | 801.35 | 989.0 | 922.30 | 1,118.4 |
| Fresh | Upgrade, v22 to v29 | 785.75 | 1,054.9 | 907.85 | 1,180.1 |
| Fresh | Current, v29 | 785.20 | 1,021.2 | 910.90 | 1,150.1 |
| Reused | Previous, v22 | 390.65 | 489.8 | 510.75 | 611.5 |
| Reused | Upgrade, v22 to v29 | 399.75 | 520.4 | 520.45 | 646.0 |
| Reused | Current, v29 | 390.85 | 488.7 | 511.90 | 614.0 |

All 180 measured launches preserved the contents of 500 synthetic conversations and 10,000 turns, passed SQLite integrity and foreign key checks and committed a new project named `x`. The clock starts before launching **Local chats** on a private Wayland seat. Title pixels provide the first marker. Observing the new project in SQLite provides an upper bound on time to first accepted input, including pointer actions, 80 ms of explicit typing delays and observation overhead. No model starts.

With fresh profiles, p95 time to save rose by 61.7 ms during migration and 31.7 ms afterward. With reused caches, it rose by 34.5 ms and 2.5 ms respectively. Both conditions fit the [N01](06-nonfunctional-requirements.md) time budgets in this setup. Each p95 is the 29th of 30 ordered observations. Other checks ran concurrently and the operating system page cache stayed warm. These measurements do not establish physical cold-start performance or a consistent speedup. See the [rerun instructions](reference.md#compare-the-upgrade-to-develop).

### Repeated team selection

Two [200-cycle runs](benchmarks/2026-12-23/develop-templates.json) started with separate empty profiles and the new package. Each cycle opened the gallery, selected one of five templates in rotation, checked its heading, canceled and verified the task screen returned. The [probe](../scripts/check_template_cycles.py) sampled after a short pause at startup and every tenth return. No client calls, new tasks, saved teams or turns were observed.

| Run | Initial PSS | Cycle 10 | Cycle 200 | Highest sampled PSS |
|---|---:|---:|---:|---:|
| First | 140.84 MiB | 144.51 MiB | 147.01 MiB | 168.67 MiB |
| Repeat | 140.91 MiB | 144.41 MiB | 145.51 MiB | 152.42 MiB |

All 42 samples showed one process, 54 open file descriptors and 368,640 bytes across the database and its side files. Proportional set size (PSS) includes a share of mapped pages. The high readings subsided before the final samples. The trial cannot rule out slower growth or account for activity between samples.

### Two simultaneous answers

The [three trials](benchmarks/2026-12-23/streams.json) each used a private Sway seat with two 3,840 × 2,160 outputs at scale 2. Each lane carried 400 events over eight seconds. Both answers reached their final line. Timings start just before transmission, cover one text marker every 25 events per lane and end at a separate reader or composited frame. The pointer test checks hover pixels, so it measures database visibility separately and cannot give end-to-end text paint time. The [interactive frame](previews/native-dual-load-last-interactive.png) shows the two columns with a retained text selection.

| Activity | Committed p95 / max, ms | Text paint p95 / max, ms | Input paint p95 / max, ms |
| --- | ---: | ---: | ---: |
| Text alone | 9.1 / 10.7 | 50.4 / 52.4 | No input |
| 40 pointer moves | 380.9 / 381.0 | Unmeasured | 61.2 / 72.5 |
| Drag selection and divider, 28 key resizes | 13.3 / 17.5 | 54.9 / 66.1 | 55.6 / 57.6 |

Each text sample has 32 observations. Interval jitter at the sender had p95 of 2.3–2.5 ms. Frame sampling took 20.6–21.5 ms at p95. The measured paint p95 times fit the virtual N02 targets of 150 ms for text and 100 ms for input. **The third marker in each lane took about 381 ms to appear to the database reader during pointer movement.** Both events are included. These measurements alone cannot distinguish a delayed writer from a delayed observer. The earlier experiments also showed stalls. The virtual results do not clear physical display or sustained latency acceptance.

### Dashboard retention and idle usage

For N03, the [final run](benchmarks/2026-12-23/dashboard.json) opened and closed the scorecard 100 times and sampled the process tree 31 times over 300 seconds. The [earlier run](benchmarks/2026-12-22/dashboard-load.json) used the same workload of 2,500 conversations and 10,000 attempts. These two runs were unpinned and used different versions. The [matched series](#matched-outcomes) isolates the renderer change more closely.

| Measure | Earlier | Final |
| --- | ---: | ---: |
| Open p95 | 202.2 ms | 101.2 ms |
| Return p95 | 185.6 ms | 33.3 ms |
| Start → cycle 100 proportional memory | 236.97 → 250.58 MiB | 188.33 → 189.10 MiB |
| Database and sidecars throughout | 8,208,384 bytes | 8,212,480 bytes |
| Five-minute idle maximum | 250.58 MiB | 189.10 MiB |
| Idle, mean percentage of one core | 0.0067% | 0.0067% |

Both observations fit the tested limits of 450 MiB and 1% of one core. One application process remained at each sampling point and no inference was active. These figures exclude the private compositor, system graphics allocations outside the desktop process tree and any separately running model service.

## Concurrent visibility protocol

The 381 ms observation above prompted a [separate diagnostic](../scripts/benchmark_visibility.py). Test the final package over twelve further eight-second trials on private dual 4K displays. In each, observe two lanes of text and the hover region at the same time, with two instances of the private paint helper. Time database polling intervals. Trace only the disposable application's sync calls. Save numeric times for gaps and sync calls of at least 20 ms, and summary statistics for the rest. Count how many of 384 ordinary text markers exceed 150 ms, including both lanes. Account for any missing data. Keep this instrumented series separate from the earlier runs.

Interleave two positive controls of each kind. For marker three on both lanes, delay only the independent reader, or hold a second writer, from approximately 860 to 1,350 ms after streaming begins. Require the third marker to fall inside each hold. Expect the reader pause to make the read at least 250 ms late while text can still appear. Expect the writer hold to delay both read and paint at least 250 ms. Do not include either artificial condition in the ordinary latency distribution. These controls distinguish two possible mechanisms. No later trial can determine exactly what blocked the earlier uninstrumented trial.

### Concurrent observations

All [16 consecutive trials](benchmarks/2026-12-23/visibility.json) completed. The two original answers in every trial matched the expected text exactly. The 12 trials with no intentional pause yielded 384 committed and 384 painted observations, along with 480 hover measurements. None of the text paints exceeded 150 ms and no pointer movement exceeded 100 ms. The largest observed gap between database reads was 19.1 ms. The longest recorded SQLite sync call took 12.6 ms. Results include the input command, sampling overhead and tracing.

| No deliberate pause | Count | Median | p95 | Max |
| --- | ---: | ---: | ---: | ---: |
| Text available to the separate reader | 384 | 5.5 ms | 10.4 ms | 17.7 ms |
| Visible text | 384 | 48.5 ms | 87.4 ms | 110.9 ms |
| Pointer hover | 480 | 41.6 ms | 72.5 ms | 98.8 ms |

The positive controls separated the two delays on both repetitions and in both lanes. With a paused observer, the four affected markers took 349.9–350.1 ms to reach the reader but only 43.2–50.3 ms to paint. With a held write lock they took 399.6–407.9 ms to reach the reader and 443.1–443.8 ms to paint. All 160 pointer responses across those controls remained under 100 ms. A responsive pointer can therefore coexist with a delayed answer.

The first uninstrumented 381 ms observation did not recur in these twelve runs. Neither process was instrumented at the time of that earlier delay. Retain it as unresolved. Keep commit-before-display and the existing durability settings. To reproduce the experiment, use [the optional simultaneous workload](reference.md#verify-the-preview) with the same installed application. Two smoke controls and five earlier exploratory sync traces are excluded from the 16-run series.
