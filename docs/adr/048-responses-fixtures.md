# ADR 048 · An offline contract for a single streamed answer

**2026-12-22 · Accepted for tests only · B09**

## Decision

Exercise the text and accounting boundary in a Rust integration test. Leave API dispatch disabled. The [request](../../local/tests/responses/request.json), [stream](../../local/tests/responses/temperature.sse) and [reader](../../local/tests/responses/stream.rs) exist only under the worker's test tree. Run from the repository root.

```sh
cargo test --locked --offline --manifest-path local/Cargo.toml --test responses
```

The [request reference](https://developers.openai.com/api/reference/resources/responses/methods/create), [streaming guide](https://developers.openai.com/api/docs/guides/streaming-responses) and [event schemas](https://developers.openai.com/api/reference/resources/responses/streaming-events) informed the selected fields and event names. Accessed December 22, 2026 on Nova. These are invented examples with a fictitious model. They retain just the fields needed for these tests. They omit most response metadata.

## Scope and evidence

* The fixed request has one text input, streaming on, storage off, no tools, a limit of 64 output tokens and no continuation, secret, account, endpoint or approval field. There is no network transport. The reader accepts exactly one data line per frame with LF or CRLF framing, 64 KiB overall and a maximum of 256 frames. The strict limits and contiguous sequence numbers starting at zero are fixture rules.
* Accept one assistant item and one text or refusal part at index zero. Check the identity of the response and item, the order of events, the assembled deltas and every final copy. A refusal stays a refusal even with usage. Reject other outputs and inconsistent or trailing events. A cut at **every byte** of the fixture leaves no answer or receipt. Failure, incomplete output, a provider error and a simulated local stop also leave settlement unresolved.
* A complete answer can lack usable accounting. Pass a bounded receipt to the worker's existing [synthetic tariff trial](042-synthetic-price-trial.md) only when counts agree, cached input and reasoning fit their parent counts and there are zero cache writes. The fixture tariff covers no other categories. With 48 input tokens including 16 cached and 20 output tokens including 8 reasoning, the example settles at $0.000160 in synthetic USD. Without usage, the simulation holds the entire $0.000512 for that lane. No actual charge, price inference or reservation occurs.

The [six tests](../../local/tests/responses.rs) also cover altered IDs, duplicate fields, wrong indices, reordered or unrelated events, invalid quantities, tool calls, hidden continuations, unknown cost categories and malformed input. They use the same binary as the price test with a cleared environment. The reader and test vectors grant no routing authority.

## Alternatives, consequences and reversal

A live client would introduce key handling and possible billing before qualification. A JSON snapshot alone would miss interrupted streams and settlement mistakes. The small projection makes common failures reproducible without another runtime dependency. Strict projections will reject many valid live events. Full SSE, actual SDK parity, account revocation, provider-enforced limits, retention, cancel behavior and real settlement remain open. Revisit this boundary when a pinned transport, enforceable cap, scoped key, confirmation and separately authorized funded qualification exist. Preserve the no-network suite through any replacement.
