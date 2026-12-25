# ADR 070 · Review several original replies in one brief

**2026-12-23 · Accepted for the Linux preview · B12, B14**

## Decision

A reviewer can receive selected passages from two to four completed original replies in a single [supervised handoff](061-supervised-roles.md). The desktop can open [saved role inputs](065-saved-role-comparisons.md) or the current comparison. In the latter case the worker reloads the originals in stored order. The desktop checks the project, visible question and answers again. A saved comparison needs its matching originals. Ordinary subscription comparisons require two or three successful first attempts with identical prompts and no file links. Private follow-ups, branches, imported answers and retries cannot supply those originals.

Check the original inputs locally. Show different inputs, repeated tools and unverified returns before attachment. Require explicit acceptance of different inputs. Use one exact contiguous excerpt per reply and preserve the order. Serialize letters, excerpts, partial and unverified flags and the two group warnings. Exclude source names, original prompts and local IDs from these fields. A quotation can identify its author or reveal private data. The full outgoing message is still subject to review, the 6,144-byte limit, evidence confirmation and the chosen route's delivery controls. Selection and task saving provide no authority.

The [worker](../../local/src/develop/passages.rs) rechecks source membership, project, order, original contents and every excerpt before staging or recording a manual return. [Schema 29](../../local/src/v29.sql) links each delivered passage to its original chat and turn. Stage the hashes and inherited file references in the same transaction. Validate the links, warning flags and retained originals during backup and restore. These consistency checks do not establish truth or authorship.

## Alternatives and consequences

Transferring complete histories exposes unrelated text. An automatic summary would add another model request and could invent a claim. A recipient gets only the chosen evidence and new instructions, so qualifications left outside a passage may be lost. Read the full replies locally before choosing. A separate comparison or decision is optional. The draft and task library hold no durable permission. Saved role runs include the exact message they used.

Removing a source before sending invalidates the review. Removing a source chat after delivery leaves its quotations in dependent chats. Project source withdrawal follows the inherited file references, including across several passages from the same file. It cannot recall exports or remote copies.

## Evidence

The [offline worker cases](../../scripts/check_reply_passages.py) cover original subscription pairs, role comparisons, wrong order, changed text, private follow-ups, deletion, invalid archives and file withdrawal. The [native exercise](../../scripts/check_reply_passages_ui.py) combines an independent pair with two manual replies, shortens a long answer and checks the received bytes and request count. The [subscription exercise](../../scripts/check_subscription_pair_ui.py) prepares a review of two answers without another send. All use disposable profiles and simulated clients.

## Reversal trigger

Disable group attachment if a stale source can pass review, a private follow-up crosses the boundary, a copied answer gains a second score or recovery can repeat a request. Keep individual local readings available while correcting the issue.
