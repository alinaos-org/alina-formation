# ADR 064 · Discover commands without launching them and bring back a reply

**2026-12-23 · Accepted for the Linux preview · B14 and capability reporting in B15**

## Decision

The [tool picker](../42-develop.md) uses a fixed catalog of managed text clients, local inference and external tools. Only explicit opening or refreshing of this picker checks executable metadata. The worker checks at most 128 absolute directories from the process search path. It returns tool identifiers. Never launch a command during discovery, inspect a profile, inherit authorization or infer a plan from a name. Missing commands do not preclude using an app installed elsewhere. A matching executable need not be the intended application.

Manual tools support one reviewed copy and one user-pasted reply. Copying requires the same short-lived disclosure and evidence checks as other handoffs. Pasting changes only the window. Explicit local save rechecks the original packet, project, source identity, settings and team revision. It can occur after the five-minute disclosure window. The [local record operation](../../local/src/develop/manual.rs) has no dispatch, recopy or authorization path. A copied packet remains outside Formation's control. A user can import a reply directly via the worker, so the recorded name always denotes a user claim.

For Unharnessed, the local prototype's `src/alina_task.py` prints the final result written by `finish` in `src/alina_loopd.py`. Source inspection on 2026-12-23 identified `alina-task` and six result fields. The [clipboard parser](../../desktop/gpui/src/develop/tools.rs) accepts plain text or a recognized completed result. Retain only the answer. Exclude task identifiers, backend names, token claims and transcripts. The prototype can select an API backend and run tools. Formation never starts it, attaches to its agent, changes a setting or reads its inbox. No runtime or spending claim follows from the source inspection.

[Migration 25](../../local/src/v25.sql) distinguishes a pasted role reply with a digest. Save the reviewed prompt, completed text, role, source links and one receipt in a transaction. Store no dispatch, performance, timing, token or cost record. Replay cannot add a duplicate or resurrect a deletion. Reports identify the selected passage as unverified and further handoffs carry its manual origin. A selected passage can still be wrong.

## Evidence and tradeoffs

[Worker checks](../../scripts/check_manual.py) cover non-executable names, denied dispatch, replays, changed evidence, four archive failures, deletion, unverified citations and exclusion from performance statistics. The [desktop exercise](../../scripts/check_manual_ui.py) uses a private clipboard, simulated names and a synthetic Unharnessed result. It exercises rejected input and deliberate saving separately.

A clipboard bridge is less convenient than an authenticated agent protocol. It works without a provider token, a daemon or automation of a third-party user interface. Reading transcripts or controlling arbitrary existing sessions could inherit access or spending outside the reviewed scope. The unsaved exchange is transient and only one is kept at a time.

## Reversal trigger

Disable a bridge if it can import credentials, confer permissions, silently start a process or affect routing performance. Promote an external client to managed status only after testing supported identity, billing, permissions, isolation, revocation, cancellation and recovery separately.
