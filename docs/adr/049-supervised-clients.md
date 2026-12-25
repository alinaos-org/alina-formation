# ADR 049 · Stop during a blocked request and isolate local teardown

**2026-12-22 · Accepted for Linux preview · B09–B10, B13**

## Decision

Keep cancellation live during writes to the supervised model clients. Set only the parent's input pipe to nonblocking mode. Check the existing deadline and stop flag before each write, resume at the next byte after a short write, and yield for 10 ms when the pipe is full. On cancellation, stop sending. Keep stdin open until the child has been signalled for termination. Some clients treat EOF as a prompt delimiter. A completed Claude text write still closes stdin normally. A failed setup goes through the same ownership and cleanup path as an interrupted run.

Retain the original reservation, start record and state of uncertainty. A local process exit cannot prove remote cancellation. Data could have crossed the boundary before Stop. No retries or authorization changes follow. The [native adapter](../../local/src/live.rs) remains text only and keeps the same prompts and provider protocols.

Separately, the [local development helper](../../scripts/local_session.sh) starts its private Ollama process in a new Linux session with job control disabled. Limit cleanup to that job, allow a five-second grace period, report a forced shutdown as an error, and preserve earlier nonzero exits. Ignore repeated shutdown signals during cleanup. Leave input weights untouched. The helper can clean up on a trappable signal. A hard kill of the helper, machine failure or uninterruptible kernel wait can still require inspection. This helper does not manage an existing Ollama service.

## Alternatives and evidence

A blocking pipe write had no cancellation point. In the [synthetic test](../../scripts/check_input.py), a 4 KiB input pipe and a 5,976-byte Unicode prompt reproduced a six-second Stop delay and a complete late request on the scripted Codex path. A detached writer thread could keep a request alive after cancellation. The existing process owner can instead supervise both directions. The test also releases the reader after a short delay and verifies one byte-exact prompt. It records no prompts or credentials in the timing artifact.

Two real offline trials saved their measurements before the outer commands returned signal-related statuses. A [stand-in daemon](../../scripts/check_session.py) reproduced status 130 with a process-group signal during cleanup. This demonstrates a failure mechanism. The original signal sender remains unknown. Repeat with the corrected launcher covered ordinary cleanup, prior error preservation, HUP, INT, TERM and an unresponsive mock. A separate cloud-disabled local run using both cached Qwen weights exited successfully, left its private directory empty and retained the input files.

## Consequences and reversal

This adds two narrowly scoped Unix descriptor operations and no dependency or request permission. A different platform can replace them with a native cancellable write. Revisit if a provider needs different framing or executable supervision, a tested platform abstraction becomes available, or a partial write can bypass reaping. Maintain delayed-reader, no-reader and real local cleanup tests through any change. Test accelerated local process cleanup independently of remote settlement.
