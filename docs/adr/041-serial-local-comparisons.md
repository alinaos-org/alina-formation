# ADR 041 · One local model at a time

**2026-12-22 · Accepted as an opt-in Linux preview · B10, B11, F07**

## Decision

Offer **One at a time** on the two-model local composer. Keep parallel submission as the default. The choice applies to subsequent paired sends in this window until switched off or the application closes. Use one frozen question and independent histories for both models, including [reviewed file selections](038-shared-file-context.md). Bind the choice to each request and its preview. Omit the default from serialized input so existing request receipts remain valid.

Preflight both models before storing either turn. Request A first. Keep B queued until the first local client has returned, even if the user stopped its display earlier. Recheck B's digest, local-only status and capabilities asynchronously before dispatch. A stopped or denied request waiting for a slot stays unsent. A started request with no confirmed result remains uncertain. On restart, never resubmit either one implicitly. The worker can observe a client return but cannot prove server shutdown or control memory residency inside Ollama.

[Schema 19](../../local/src/v19.sql) records the mode and the queued model's wait, including its final eligibility check. Active time starts at dispatch. Keep serialized measurements visible in the scorecard and omit these timings from speed advice and replay. Personal ratings, exact checks and reliability still apply. A local single-lane send inside a pair is private. The project score view requires both turns on the same receipt for this kind of conversation. No earlier answers are removed. Ordinary single-model conversations continue to contribute.

## Alternatives and evidence

Automatic changes based on free memory would require reliable memory estimates and could introduce silent changes to latency comparisons. An application-level slot works with different local providers. It can reduce simultaneous pressure, but a daemon may keep both models loaded and other applications still share the machine.

[Worker trials](../../scripts/check_serial.py) cover one-at-a-time completion, waiting time, per-lane and combined cancellation, client return, cancellation during a blocked status check, changed digest, cloud-enabled daemon, interrupted worker, backup and recovery without resubmission. They also cover request conflicts, preview binding, private-lane isolation and exclusion of serial timing from historical speed advice. The [desktop trial](../../scripts/check_serial_ui.py) exercises the shortcut, pending state, cancellation and switching back to parallel.

## Consequences and reversal

Serial runs can take longer. A blocked local client can delay the next lane until timeout. Waiting does not spend a subscription allowance. This mechanism cannot limit other clients, and no daemon settings change. Revisit automatic scheduling only with measured memory and device information. Disable serial dispatch if a queued cancellation can start generation or an altered second model receives a previously reviewed prompt.
