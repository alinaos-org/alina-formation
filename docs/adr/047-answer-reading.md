# ADR 047 · Keep the answer under the reader's control

**2026-12-22 · Native preview · B10–B11**

## Decision

Give local pairs the same divider and keyboard resize controls as subscription comparisons. Use F7 to focus the latest local reply. Keep a keyboard reader's position through streaming updates and completion, including on a narrow screen with one answer growing above another. Account for changes in the position of the reply relative to the content. Let the user keep scrolling manually. Clear the selection on navigation. Preserve the existing stop action during generation.

The [selection](../../desktop/gpui/src/passage.rs) stores a turn identifier and offsets in its original text. Pointer drags stay inside one visible block. Shift and the arrow keys extend by Unicode grapheme. Selecting the entire reply includes Markdown, through the byte that existed at that instant. Later output does not silently extend an earlier selection. Only an explicit copy command writes selected text to the clipboard. Reader state is ephemeral. It grants no new access to inputs, credentials or model actions.

## Alternatives and evidence

Flattening Markdown would change what the user sees. Reassembling content from rendered labels might change the original quote. Keeping a second document for each live answer would duplicate private content and make updates more expensive. Use a shared byte range and the existing GPUI text layout.

The [private Wayland test](../../scripts/check_passages_ui.py) covers drag, divider focus, resize, exact clipboard content, combining marks, emoji, stacked replies and keyboard focus through completion. The initial build lost the second reply offscreen when 36 lines arrived in each column at a 580-pixel window width. Inspect the [reader](../previews/native-passages-reader-b.png) and [selected passage](../previews/native-passages-drag.png). Follow the [workflow](../32-local-reviews.md#read-answers-as-they-arrive).

We also tested a 40 ms polling interval during concurrent streams. The [paired measurements](../35-desktop-evaluation.md) failed the repeat criterion. Keep 24 ms. No changes to timeout, data durability or stop policy followed from this experiment.

## Consequences and reversal

A pointer drag cannot yet cross multiple blocks. GPUI exposes the accessible name of a focused reply. Assistive technologies may handle individual character navigation differently. Revisit the range representation if editable selections, cross-block dragging or richer accessibility require an indexed document. Revert the scroll adjustment if it overrides manual scrolling, jumps between replies or changes the selected text. Repeat physical keyboard, screen reader and mixed-monitor checks before desktop qualification.
