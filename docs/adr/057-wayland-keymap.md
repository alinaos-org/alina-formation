# ADR 057 · Opening the desktop while the Wayland keyboard changes

**2026-12-23 · Native Linux compatibility fix · B11**

## Decision

In the isolated GPUI 0.3.0 compatibility copy, return from the Wayland modifier or key handler when there is no keymap to interpret the event. Keep subsequent keymap and keyboard events on the normal path. The [build helper](../../desktop/gpui/build.sh) checks the pinned source and requires three guarded lookups. It also updates a previously extracted compatibility copy. The installed toolchain, registry and system keyboard settings stay unchanged.

## Evidence and alternatives

Twice on a private Wayland seat, reopening a second Formation window after the virtual keyboard disappeared aborted in the GPUI modifier handler at `client.rs:2122`. The [packaged walkthrough](../../scripts/check_assistants_ui.py) now reopens the window and uses a new virtual keyboard to leave and return. Keeping a fake keyboard connected throughout a test would hide the fault. Guessing a default layout could interpret a key as the wrong action.

## Consequences and reversal

An event without a usable keymap is lost. An event received after a layout is available works normally. Verify physical hotplug and input methods separately. Retire the patch when the pinned upstream release handles this ordering and passes the same reopening test without it. Recheck the call sites on any GPUI update.
