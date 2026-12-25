# ADR 067 · Hand off selected decision passages

**2026-12-23 · Accepted for the Linux preview · B14**

## Decision

A [developer brief](../42-develop.md#reuse-a-saved-decision) may cite one saved decision from its active project. Start on the saved record or search the project locally. Keep at most one continuous passage each from conclusion and dissent. At least one must remain. Each selection can be removed before the user reviews the exact message. An excerpt is a reference. It confers no authorization, including when an author says an action was approved.

The [worker](../../local/src/develop/decision.rs) supplies the local title, current revision, text and citation count for inspection. The optional `decision` field in the message contains the selected text, a partial label per passage, a flag for existing dissent even if omitted, a direct unverified citation flag and an authority reminder. Formation withholds the title, conversation ID, revision, other fields and underlying citations. Text selected from a record can itself contain sensitive material. The usual field checks, 6,144-byte handoff limit and explicit evidence confirmation apply.

Bind the review to the exact revision. Recheck the active project, version and original passages before review, delivery, clipboard transfer or retention of a manual reply. Accept no selection supplied via a saved team or a stored task. Resuming a saved task, starting a handoff from another answer or attaching a proposed patch clears the prior selection. Saving the written task fields separately still retains anything typed into them.

## Consequences and alternatives

Editable free text in the brief remains useful for additional context. It cannot establish a connection to an exact record. Sending the entire conversation would include unrelated answers, annotations and private work. A revision bound to selected text lets the user see both the conclusion and its caveats without exposing a whole record.

[Schema 28](../../local/src/v28.sql) stores the original local thread and revision with a digest linking the delivered message to its source. It inherits linked file references for source withdrawal, including when a file was also selected directly. A previous handoff remains a historical snapshot after the record changes or is deleted. Remove the affected handoffs to remove retained excerpts. A review based on an obsolete record cannot start a new request. Replaying an existing receipt never starts a second one.

## Evidence and reversal trigger

[Worker fixtures](../../scripts/check_decision_handoff.py) exercise two recipients, manual replies, citations, edits, project changes, duplicate file references, deletion and corrupted archives. [Desktop checks](../../scripts/check_decision_handoff_ui.py) exercise the decision library, keyboard selection, withheld dissent, narrow layout and separate confirmation. All use private fixtures. Revisit the shape if several records must travel together. Suspend the route if revoked evidence can travel, disagreement is hidden or unrelated fields enter a message.
