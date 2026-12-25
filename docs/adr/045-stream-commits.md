# ADR 045 · Commit queued text together

**2026-12-22 · Accepted for the native worker · B10**

## Decision

A submitted answer must survive loss of the worker up to at least the prefix already displayed. When several consecutive text events are **already** waiting, allow the sole SQLite writer to commit them in a single transaction. Preserve their original order on the protocol, including the individual events and lane IDs. Never wait for another event. Stop at a non-text event, a cancellation flag, 16 chunks or 32 KiB. A larger first chunk still travels alone. Append once per participating lane. Require every target to be streaming. On a failed write return the error without emitting any part of the batch.

The [implementation](../../local/src/stream.rs) changes neither the provider contract nor the request scheduler. A crash can leave a committed suffix the UI never saw. Reopening the stored conversation is authoritative.

## Alternatives and evidence

One transaction per chunk is simple but repeated writes can dominate token bursts. A periodic flush would add latency and could expose text before it is durable. A separate writer would need its own stop, shutdown and consistency rules. Reuse the existing single writer.

The [burst test](../../scripts/check_bursts.py) used two private scripted streams of 400 Unicode chunks each. A trigger counted updates to the answer column in disposable profiles. Ten full runs per build averaged 800 updates before and 82.7 after. All 16,000 delivered text events matched a committed prefix. Lane cancellation and abrupt worker loss were exercised separately. [Numeric observations](../benchmarks/2026-12-22/paired-bursts.json) include the worker digests. The trigger affects timing. This is a count of appends, with no estimate of physical storage wear.

The [paced display test](../../scripts/check_stream_load.py) exercised simultaneous 50 Hz synthetic streams. Under variable load, committed text p95 moved from 42.0 to 17.3 ms during text sampling. A [repeat](../benchmarks/2026-12-22/paired-streams-repeat.json) measured 9.5 to 8.7 ms. Pointer-to-visible p95 regressed in both aggregated runs. The [first series](../benchmarks/2026-12-22/paired-streams.json) had large run-to-run variation. The display tests provide no dependable evidence of an input responsiveness improvement.

## Consequences and reversal

Keep cancellation ahead of further batching. Do not combine stop, completion, model, error or scheduler events. Revert to individual appends if any displayed prefix is lost, lane order changes, queued text crosses a stop boundary, or controlled measurements establish a reproducible input penalty attributable to the writer. Keep physical N02 qualification open.
