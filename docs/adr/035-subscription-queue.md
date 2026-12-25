# ADR 035 · Fair starts with changing provider selections

**2026-12-22 · Accepted for the Linux preview · B10**

## Decision

Keep an ordered list of the three native subscription clients in SQLite. At each multi-client comparison, filter the list to selected clients, preserve their order for this comparison and move the chosen first client to the end of the stored list. A single-client request leaves the order alone. The order survives process restarts. The local lane runs independently. Preserve every limit, approval, queue cancellation and admission rule in [ADR 027](027-subscription-scheduling.md).

[Migration 17](../../local/src/v17.sql) seeds the order from the old full comparison cursor. Refuse ambiguous or missing positions before dispatch. Changing the order spends no allowance. A start still has to pass the checks immediately before submitting a prompt. Cancellation after choosing a leader can advance the order without submitting a prompt.

## Alternatives and evidence

The old cursor rotated an index modulo the size of each selected set. A mixed sequence of pairs and triples could repeatedly favor one client. A weighted scheduler would require a definition and measurement of comparable work across providers. At this scale an explicit queue is simpler.

The [worker tests](../../local/src/native.rs) exercise migration and invalid state. The [packaged test](../../scripts/check_scheduler.py) used nine successive comparisons with changing subsets and a single slot. Each simulated client took the first position three times. It also covers cancellation, interrupted processes, rate limits and restart. This is a deterministic workload with synthetic clients.

## Consequences and reversal

For a stable set of eligible clients, first position rotates. This does not equalize latency, tokens, provider quota consumption or time in service. Never add clients to equalize counts. Revisit the algorithm if persistent queues spanning multiple workers become necessary or if selected clients can starve under a measured concurrent workload.
