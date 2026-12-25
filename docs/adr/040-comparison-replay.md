# ADR 040 · Check historical advice on later questions

**2026-12-22 · Accepted for the Phase 2 preview · B10–B11**

## Decision

Offer an explicit local diagnostic in Performance. For each pair of known model versions on one specific task, use earlier distinct questions to suggest a winner before evaluating each later, previously unseen question. The first eight distinct matches supply history. Do not let the test pair train its own prediction. Use only retained original attempts from the same question in a single comparison. When a prompt repeats, update its observation for later predictions without testing it again. Use the most recent 512 comparison chats in the project’s 90-day window. Exclude retries, private continuations, unresolved model identities, inherited copies, uncertain starts, stops and ambiguous task types.

Use [the paired evidence rules](034-shadow-routing.md) and require [both column orders](037-local-advice.md) for local timing. Evaluate each pair independently, including manually selected Claude. A four-way comparison can contribute six correlated pairs. Do not pool the counts into a model ranking. Break out how often each side was suggested, completion of the suggested model, missed completions when only the other side finished, personal preferences, deterministic integer checks, speed margins, ties and unmeasured cases. Preserve a link to the last unfavorable comparison.

## Alternatives and limitations

Testing each question against a summary that includes itself leaks its outcome. A permanent prediction ledger adds privacy and deletion costs and cannot recover old recommendations. Use a read-only, on-demand calculation over existing rows. Keep no new training history. It must remain possible to clear ratings, delete a chat or change projects and get a fresh result.

Only current ratings survive, so later rating edits affect this replay. Model labels can hide provider changes. Excluding unidentified failures biases samples. Earlier accepted questions are a selected population. Timing includes contention. This diagnostic cannot reconstruct former subscription allowance or original policy choices, prove causality or decide which providers to run. It never probes clients, weakens eligibility, changes a preference or authorizes a request.

## Evidence and reversal

[Worker checks](../../scripts/check_replay.py) cover all six unordered pairs from four columns, eight unique questions plus a reversal, duplicates, missing feedback, later label changes, task and project isolation, order, interruptions and deletion. A first attempt used the absolute column index as a binary position. Checking all six pairs exposed this error. The corrected rule compares the relative order of the two columns. [Packaged desktop checks](../../scripts/check_replay_ui.py) cover keyboard filters, paging, refresh, narrow windows, a cold start, Escape and opening the original comparison. The [load test](../../scripts/check_score_load.py) checks the 512-chat bound. The frozen routing benchmark produced identical output after the shared code change.

Reconsider prospective measurement only if retrospective limitations block a specific decision and retained evidence can be erased consistently. Disable the view if a test answer affects its own prediction.

[ADR 043](043-rating-order.md) narrows the use of edited ratings during replay. Each suggestion now excludes feedback recorded after the test question.
