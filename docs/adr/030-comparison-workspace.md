# ADR 030 · Comparison workspace

**2026-12-21 · Accepted for Phase 2 Linux GPUI · B11**

## Decision

Keep the comparison as the place to read original answers and select citations. Make their widths adjustable by pointer and keyboard, including while models are answering. Preserve proportions in desktop memory. On a smaller screen, reflow four answers into pairs and fall back to a single stack when necessary.

Use a separate in-memory editor for each original answer. Switching to another completed answer keeps the drafts and cancels pending approval. Leave the comparison or create a retry comparison and the editors clear. **Show follow-ups** reveals private exchanges under their original answers on this device. It changes no prompt, citation or export. Keep [single-model context](028-independent-follow-ups.md) and the original decision workflow. Only one follow-up can run at once.

Display the local start count and provider signals separately. The worker adds an optional subscription policy snapshot to live start and history events. It contains the same local counters and limits as the existing subscriptions panel. It contains no credentials. **Check usage** refreshes provider estimates only. The worker checks admission again at dispatch under [ADR 029](029-subscription-qualification.md). No fallback or new budget is authorized.

Start an elapsed clock for each pending answer. Label queued time separately and restart the clock when the slot opens. Stop on settlement. On history load, show only the duration recorded by the worker when available. The local model reports its own duration. Native remote durations cover the client run including preflight. They are unsuitable for ranking model inference speed.

## Alternatives and consequences

Persisting layout and drafts would enable restart recovery at the cost of a new storage and deletion policy. Sharing an editor across models risks sending text to the wrong destination. Including follow-ups automatically in a review could disclose a private exchange. Keep them opt-in for display only. The UTC count is a snapshot and another client can consume allowance independently.

## Evidence and reversal

[Packaged interaction tests](../../scripts/check_followup_ui.py) exercise the dividers, draft isolation, send confirmation and restart with synthetic providers. [Worker tests](../../scripts/check_followups.py) inspect actual model inputs. [Scheduling tests](../../scripts/check_scheduler.py) compare event snapshots and committed limits. Revisit layout persistence if users need saved preferences. Revisit draft persistence or sharing only with explicit scope, deletion and disclosure controls.
