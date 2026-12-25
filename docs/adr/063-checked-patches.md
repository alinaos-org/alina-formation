# ADR 063 · Check and export one proposed change

**2026-12-23 · Accepted for the Linux development preview · parts of B14 and B20**

## Decision

[Develop](../42-develop.md) supports a single scratch edit. The user chooses one visible range in a current local file. An answer may supply replacement text via one complete fenced code block. The editor also accepts direct typing and paste. Never take the target path, a diff header, a command or a grant from the answer. Copying a suggestion into the editor causes no checkout write.

The [worker](../../local/src/develop/patch.rs) reads the original independently, derives a unified patch with up to three unchanged lines on either side and computes the proposed result digest. Enforce 32 KiB on each side and 64 KiB on the hunk. Preserve consistent LF or CRLF. Use the [isolated Git adapter](062-local-source-browser.md) with a synthetic work tree, frozen original and generated patch for `git apply --check`. Recheck the file identity and digest after verification.

A five-minute review binds the project, file identity, source digest, path, replacement, patch bytes, result digest and policy revision. Repeat the validation before copying to the system clipboard or saving to a new private file in Downloads. The exported patch includes a relative file name. Never overwrite a previous export or write into the selected checkout. An attached proposal keeps a separate hunk digest. Its [reviewed handoff](061-supervised-roles.md) excludes the generated file headers. A user can narrow the diff range again. Attaching a change clears any prior answer and secondary recipients. Editing the change again detaches the earlier proposal.

## Evidence

[Worker fixtures](../../scripts/check_patch.py) apply exported bytes to disposable copies with an independent Git command. They check bounds, repeated text, deletion, final newlines, CRLF, Unicode, unsafe paths, stale identities, tampered ranges and denied repeat export. The [desktop test](../../scripts/check_patch_ui.py) compares exact saved and copied bytes, retries the same export, rechecks a stale path and verifies the second simulated recipient's exact evidence. These tests establish patch applicability for the examples. They cannot establish that proposed code compiles or solves its task.

## Alternatives and consequences

Applying a raw model diff would allow the answer to select other paths. Direct checkout changes would require a tested writer lease, checkpoints, rollback and an independently qualified execution boundary. A single scratch change gives the user a useful artifact today. An unsaved edit is window-local. Exports can contain sensitive source text and sit outside Formation's deletion controls.

## Reversal trigger

Disable export on any path confusion, input drift, unauthorized write or discrepancy between the checked and exported bytes. Revisit the single-file restriction only after testing mixed edits, conflicts and recovery against frozen base revisions.
