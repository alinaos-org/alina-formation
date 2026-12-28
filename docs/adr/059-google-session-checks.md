# ADR 059 · Check the Google sign-in throughout a comparison

**2026-12-23 · Accepted for the attended Linux preview · B09, B10, B13**

## Decision

The [native worker](../../local/src/live.rs) checks that a Google OAuth account label is present before a Gemini allowance lookup. It reads the label again after the lookup. For a generation, it checks a third time after the text client has identified its model, agent and permission mode, just before local admission. At each boundary require a readable profile with credit fallback disabled under [ADR 029](029-subscription-qualification.md). The session still pins the credit override off. The same adapter serves initial answers, retries, follow-ups and reviews.

Require a single nonempty status line and successful exit for each sign-in and quota check. Reject contradictory output, malformed text and an absent or changed account. Keep the label in memory for this operation and never put it in a receipt, decision, diagnostic or error message. A failed preflight must leave the affected lane unsent. An eligible peer can finish. Repeating the same command ID returns its receipt.

## Evidence

The packaged command for [selected native clients](../reference.md#ask-multiple-models-live) returned an ordinary Claude sign-in status and a Gemini allowance on the local installation without a question. This tested the signed-in status and quota reads. The final check during prompt delivery was exercised with [isolated clients](../../scripts/check_scheduler.py). Empty, conflicting and malformed login output, two quota responses, a changed account during lookup or launch and revocation during launch all blocked Gemini. The other selected client finished once. The synthetic identity was absent from the stored database dump.

## Alternatives and consequences

The earlier client checked the sign-in format once and repeated the credit check. A different account could be active by the time the text client started. Persisting identity in the project would increase disclosure and complicate removal. Repeated native checks add process startup time. They cannot bind the user interface's earlier observation across sessions, rule out changes after the last check or certify an invoice. A change away and back between checks is unobservable. The operator must still verify included-only access. No live revocation, billing changes or automatic retry are part of this decision.

## Reversal trigger

If the native status format changes, withhold the affected route until it has been qualified. Replace display-label comparison with a provider-supported session binding if it becomes available and satisfies the same privacy, revocation and coverage checks.
