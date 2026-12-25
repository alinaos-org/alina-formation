# 06 · Quality requirements

**Proposed targets.** These are testable initial budgets, not measurements or service promises. Establish and publish a hardware baseline before using them to choose a stack. Use release builds, record hardware, compositor, engine and power profile, and repeat after upgrades.

| ID | Requirement and target | Verification |
|---|---|---|
| N01 | Desktop usable within 2.5 s p95 cold and 1 s warm with a populated local project | At least 30 launches per condition, record disk/cache preparation and time to first accepted keystroke. Exclude model startup. |
| N02 | p95 input-to-paint under 100 ms and engine-event-to-visible-text under 150 ms | Two 50-token/s streams, 10,000 prior messages, two 4K monitors, resizing and text selection. Record long tasks, jitter and dropped updates. |
| N03 | Idle desktop and engine together below 450 MiB proportional set size on Linux and 1% of one core averaged over five minutes | Include renderer, GPU and helper processes. Record inference separately. After 100 open/close cycles check retained memory and disk growth. |
| N04 | Acknowledge stop within 250 ms p95, no new dispatch after revocation commits, supervised local shutdown within 5 s or expose a critical fault | Saturate output queues and hang a worker. Show remote settlement separately. |
| N05 | No loss of committed transitions, duplicate accepted effects or silent restart charges | Inject failure around every durable boundary. Target ≤1 second of provisional text loss under normal disk load. Mark partial output. |
| N06 | Local recovery to inspectable state within 5 s p95 for 10,000 messages and 100 interrupted attempts | Kill engine and restart. Reconciliation may continue visibly. Refuse unsafe migration or low-disk writes. |
| N07 | No authorized-profile escapes, secret canaries in diagnostics or remote traffic on a verified offline run | Negative fixtures across storage, IPC, previews, extensions and network. Deny egress for both client and inference daemon. |
| N08 | No admission beyond bounded local budget and no hidden payer switch | Property-test integer ledger, multiple lanes, shared caps, mid-run reductions, reset boundaries, stale rates, partial final usage, cancellation and retries. Invoice mismatch becomes visible debt. |
| N09 | Keyboard-complete desktop journeys and WCAG 2.2 AA target | Automated scans plus keyboard, screen reader, reduced motion, IME and 200% zoom review. Check [WCAG](https://www.w3.org/TR/WCAG22/), accessed 2026-12-16. |
| N10 | Reproducible Linux development and packaged launch, with portable protocol | Build twice from pinned flake and lockfiles on clean systems, compare dependency closures and explain hash differences. Run core CI on Linux, macOS and Windows. |
| N11 | Bounded resources and diagnosable failures | Cap frame, input, queue, blob, retry and log sizes. Oversized data fails explicitly. Emit redacted local traces with run, attempt and fault IDs. |
| N12 | Restorable and deletable local history | Backup, migrate, restore, delete, rebuild search, then verify tombstone behavior. Document any residual backup, external copy or remote retention. |
| N13 | [Monitorless operation](47-monitorless-computing.md#qualification-matrix) without requiring typing or a separate screen. Allow zero unauthorized effects, privacy leaks or false stop confirmations. | Verify semantic actions without a display or input session. Repeat each claimed journey independently on screenless and AR hardware. Record corrections, fallback count, latency, channel loss and recovery. Measure time to recognize the stop separately from N04. |

**Release policy.** Treat authorization, ledger, durability, accessibility of primary actions and data corruption failures as blockers. A performance miss triggers a measured design change or a recorded target revision with rationale. Do not hide degradation by omitting failed runs. Additional platforms remain experimental until their packaged builds pass the same functional and safety tests.
