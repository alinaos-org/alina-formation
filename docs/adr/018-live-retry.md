# 018 · Retry one live answer and show provider usage

**Experimental · 2026-12-17 · B09–B12 and B15**

## Decision

Extend [live comparison](017-live-comparison.md) with a user-confirmed retry after all streams settle. Derive the route, model and question from the selected turn in the active project. Verify the local digest or recheck the selected native client. Preserve the original chat and decision. Save a linked review with one new stream and copies of the remaining turns, including failure details. [Schema 8](../../local/src/v8.sql) retains copied source IDs across further retries and deletion. A new decision requires fresh citations in the new review.

Usage checks contact only selected clients and send no prompt. Keep quota snapshots in desktop memory. Treat missing information as unknown. Never infer approval to spend. The [Gemini integration](../10-model-provider-integrations.md#live-desktop-clients) selects a temporary plain-text profile and continues to deny tool actions and credit fallback.

## Evidence and alternatives

The [first live trial](../../PROJECT_STATUS.md#live-subscription-trial--2026-12-17) lost one answer to a tool request. Resending the entire question would consume unrelated quotas. Overwriting the failed turn would discard evidence and could invalidate citations. Automatic retries could repeat an uncertain action. [Worker tests](../../scripts/check_live.py) count requests and check denial, source attribution, deletion and partial replies. [Desktop tests](../../scripts/check_local_ui.py) exercise confirmation and cancellation.

## Consequences and reversal

Each retry duplicates up to three replies. Deleting the original leaves the linked copies readable. Native clients still own billing and shutdown. A renamed or unavailable model can block a retry. If the original attempt failed before identification, Codex or Claude may still use its client default. Revisit copying if storage becomes material, and revisit dispatch if clients add trustworthy request receipts, enforceable text-only mode or better usage reporting.
