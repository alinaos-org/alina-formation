"""Private output and switch controls for a locally authenticated glasses host.

The device integration owns route authentication, physical control provenance,
capture, private output and immediate output erasure. See docs/48-project-controls.md.
No network service, device pairing, microphone or voice synthesizer in this module.
"""

from dataclasses import dataclass
from pathlib import Path

from .control_host import Host, View
from .dictation import Dictation


@dataclass(frozen=True, eq=False)
class Cue:
    """One readback segment or caption. Values are literal text, never markup."""

    surface: str
    position: int
    total: int
    label: str
    text: str
    selectable: bool
    review: bool


def chunks(text, limit):
    """Prefer breaks between words and preserve all content, including whitespace."""
    while len(text) > limit:
        space = text.rfind(" ", limit // 2, limit)
        end = limit if space < 0 else space + 1
        yield text[:end]
        text = text[end:]
    yield text


class Wearable:
    """Run on the trusted local host's owner event loop.

    route() returns the same opaque object only for this authenticated owner,
    profile, device and private output. Lock, removal, route change or loss
    must immediately call close() and invalidate the object permanently.
    clear() interrupts and empties hardware queues. render() presents one
    cue. Call delivered(cue) from the real completion callback. Process controls
    serially and call poll() regularly even if no button is pressed.
    """

    def __init__(self, worker, profile, surface, route, render, clear):
        if surface not in ("ar_glasses", "ai_glasses"):
            raise ValueError("Choose a glasses surface")
        original = route()
        if original is None or type(original) in (str, bytes, int, bool):
            raise PermissionError("A current private route is required")
        self._render, self._clear, self._surface = render, clear, surface
        self._current = self._view = None
        self._pages = []
        self._confirmed_output = False
        self._index = 0
        # Resolve the package bin directory now. The packaged worker itself
        # can be a symlink into a different immutable output.
        binary = Path(worker).absolute()
        self._program = binary.parent.resolve(strict=True) / "formation-desktop"
        self._dictation = None
        self._host = Host(binary, profile, lambda: route() is original)

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()

    def open(self, access="inspect"):
        result = self._host.open(self._surface, access)
        if result["kind"] != "opened":
            self.close()
            raise PermissionError("Session unavailable")
        return result["state"]

    def input_binding(self):
        """Give only the send endpoint and this snapshot to the isolated recognizer."""
        self.poll()
        if self._view is not None or self._dictation is not None:
            self.dismiss()
        return self._host.input, self._host.binding()

    def _forget(self):
        self._current = self._view = None
        self._confirmed_output = False
        self._index = 0
        self._pages.clear()
        job, self._dictation = self._dictation, None
        try:
            if job is not None:
                job.close()
        finally:
            self._clear()

    def close(self):
        try:
            self._forget()
        finally:
            self._host.close()

    def poll(self):
        try:
            event = self._host.poll()
            if event or self._view is not self._host.view:
                self._forget()
            elif self._dictation is not None:
                state = self._dictation.poll()
                if state is not None:
                    if state != "dictation_ready":
                        self._forget()
                    return {"kind": state}
            return event
        except BaseException:
            self.close()
            raise

    def begin_voice(self, stop_capture, prefix=""):
        """Owner requests one bounded clip. Never start the mic before this returns.

        The trusted driver must mute on its own at eight seconds or earlier.
        It must also stop immediately when stop_capture() is called. Pass the
        returned opaque token to finish_voice once, on this owner event loop.
        """
        self.poll()
        if not self._host.state or self.dismiss() != {"kind": "cleared"}:
            raise PermissionError("Open a private session first")
        self._dictation = Dictation(self._program, stop_capture, prefix)
        return self._dictation.token

    def finish_voice(self, token, pcm):
        """Supply one private 16 kHz mono s16le sample. Erase the source buffer."""
        self.poll()
        if (
            token is None
            or self._dictation is None
            or token is not self._dictation.token
        ):
            raise PermissionError("Obsolete capture")
        try:
            self._dictation.finish(token, pcm)
        except BaseException:
            self._forget()
            raise

    def review_voice(self):
        """Owner asks to review the recognized words after dictation_ready.

        Recognition itself never asks for private data or confirms a change.
        """
        self.poll()
        if self._dictation is None or self._dictation.text is None:
            raise PermissionError("No completed dictation")
        return self.review(self._dictation.text)

    def _show(self):
        if self.poll() or not self._pages:
            raise PermissionError("Get a fresh result")
        label, text, choice = self._pages[self._index]
        cue = Cue(
            self._surface,
            self._index + 1,
            len(self._pages),
            label,
            text,
            choice is not None,
            self._view.review,
        )
        self._confirmed_output = False
        self._current = cue
        try:
            self._render(cue)
            self.poll()
        except BaseException:
            self.close()
            raise
        return self._current

    def _present(self, result):
        if not isinstance(result, View):
            return result
        self._view = result
        limit = 64 if self._surface == "ar_glasses" else 96
        self._pages.append(
            ("Review" if result.review else "Result", result.title, None)
        )
        for i, (label, text) in enumerate(result.fields):
            parts = list(chunks(text or "(empty)", limit))
            for n, part in enumerate(parts):
                choice = i if i in result.choices and n == len(parts) - 1 else None
                self._pages.append((label, part, choice))
        self._pages.extend(
            ("Detail", part, None) for part in chunks(result.note, limit)
        )
        return self._show()

    def review(self, intent=None):
        """Owner requests one item. Omit intent for a submitted recognizer frame."""
        self._forget()
        return self._present(self._host.review(intent))

    def delivered(self, cue):
        """An obsolete completion cannot acknowledge new or repeated content."""
        self.poll()
        if cue is None or self._current is not cue or self._confirmed_output:
            raise PermissionError("Stale completion")
        self._confirmed_output = True

    def move(self, direction=1):
        """Next, repeat (0) or previous (-1). Never skip unpresented content."""
        self.poll()
        if self._current is None or direction not in (-1, 0, 1):
            raise PermissionError("No such control")
        next_index = self._index + direction
        if not 0 <= next_index < len(self._pages) or (
            direction > 0 and not self._confirmed_output
        ):
            raise PermissionError("Finish the current item first")
        self._current = None
        self._clear()
        self._index = next_index
        return self._show()

    def select(self):
        """A deliberate switch input can pick one listing for separate review."""
        self.poll()
        if not self._confirmed_output or not self._current.selectable:
            raise PermissionError("No completed selection")
        _, _, index = self._pages[self._index]
        view = self._view
        self._forget()
        return self._present(self._host.pick(view, index))

    def confirm(self):
        """Bind only to a distinct, authenticated owner action, never a transcript."""
        self.poll()
        if not (
            self._confirmed_output
            and self._view.review
            and self._index + 1 == len(self._pages)
        ):
            raise PermissionError("Complete the exact review first")
        view = self._view
        self._forget()
        return self._host.confirm(view)

    def dismiss(self):
        self._forget()
        return self._host.cancel()

    def stop(self):
        """Dedicated trusted switch. Independent of readback and recognition."""
        self._forget()
        return self._host.stop()
