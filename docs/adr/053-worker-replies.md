# ADR 053 · Finish the worker before revealing new controls

**2026-12-23 · Linux preview · B10–B11**

## Decision

Keep streaming progress visible immediately. Stage the one-request worker's final reply in the [GPUI adapter](../../desktop/gpui/src/local.rs) until the event pipe has drained and the process has exited successfully. Release the worker and apply the result in the same UI update. A user can act on the first frame of a new screen.

A failed lane may produce both persisted history and an explanation. Keep both in order. Reject additional results, invalid input or an unexplained failure. Once a terminal message or end of file arrives, allow three seconds for process exit. The cancellation deadline still starts at the actual stop request. Neither deadline extends the other. A forced exit still requires checking saved state. No restart or remote retry follows automatically.

## Evidence

With 10,000 synthetic attempts, a dashboard cycle failed after more than 90 successful returns. The screen still showed Performance and reported an unconfirmed model shutdown. No model was running. Escape had reached Stop during the gap between the first painted result and the next worker poll.

The [exit test](../../scripts/check_worker_exit_ui.py) reproduces the gap on demand. It copies the installed GPUI executable to a disposable directory and holds its sibling after forwarding the real worker's response. This requires no production override. The previous binary painted the scorecard while that process remained open. The test checks both open and closed output pipes, a nonzero exit, a hang and a subsequent successful request. Rust tests cover partial failure, missing results, conflicting messages and prompt delivery of streaming progress.

## Alternatives and consequences

An arbitrary delay before Escape would hide the race in tests. Treating every Escape as Back could bypass a pending stop. Letting a new request start as soon as the previous terminal event arrives risks overlapping database access and hides failed exits. Keeping the reply costs up to one final event and can add a poll interval, or longer under contention. No second scoring pass or provider request is necessary.

Revisit this approach if a persistent engine replaces the single-command worker. Require a versioned completion acknowledgement that proves resource release and preserves the partial result and interruption semantics.
