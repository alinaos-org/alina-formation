"""One bounded English utterance from a trusted local device driver.

The device owns explicit capture, mic indication, mute and the eight second
hard cutoff. The owner event loop must also keep polling during recognition.
"""

import json
import os
import subprocess

from .control_host import ticks

PREFIXES = (
    "",
    "New project ",
    "Open project ",
    "Rename project ",
    "New goal ",
    "Set goal ",
    "Set feedback ",
    "Set verification ",
)


class Dictation:
    """A capture token is only valid for this request on this host."""

    def __init__(self, program, stop_capture, prefix):
        if prefix not in PREFIXES or not callable(stop_capture):
            raise ValueError("Choose a supported field and supply a stop control")
        self.program = program
        self.prefix = prefix
        self.token = object()
        self._stop = stop_capture
        self._until = ticks() + 8
        self._child = self._output = self.text = None

    def _mute(self):
        callback, self._stop, self.token = self._stop, None, None
        if callback is not None:
            callback()

    def close(self):
        self.text = None
        try:
            self._mute()
        finally:
            if self._child is not None:
                self._child.kill()
                self._child.wait()
                self._child = None
            if self._output is not None:
                self._output.close()
                self._output = None

    def finish(self, token, pcm):
        if self.token is None or token is not self.token:
            raise PermissionError("Obsolete capture")
        self._mute()
        if ticks() >= self._until:
            raise PermissionError("Capture expired")
        if (
            type(pcm) not in (bytes, bytearray)
            or len(pcm) % 2
            or not 8000 <= len(pcm) <= 256000
        ):
            raise ValueError("Expected one 0.25 to 8 second mono PCM sample")
        # The helper reads a bounded prefilled file descriptor. Never block
        # the event loop on a pipe to the recognizer or expose the owner fds.
        with os.fdopen(os.memfd_create("formation-pcm"), "w+b") as audio:
            audio.write(pcm)
            audio.seek(0)
            self._output = os.fdopen(os.memfd_create("formation-transcript"), "w+b")
            self._child = subprocess.Popen(
                [self.program, "--transcribe-pcm"],
                env={"LANG": "C.UTF-8"},
                cwd="/",
                stdin=audio,
                stdout=self._output,
                stderr=subprocess.DEVNULL,
                close_fds=True,
                start_new_session=True,
            )
        self._until = ticks() + 17

    def poll(self):
        if ticks() >= self._until:
            return "dictation_expired"
        if self._child is None:
            return None
        status = self._child.poll()
        if status is None:
            return None
        self._child = None
        self._output.seek(0)
        data = self._output.read(8193)
        self._output.close()
        self._output = None
        if status != 0 or len(data) > 8192:
            return "dictation_failed"
        try:
            msg = json.loads(data)
        except ValueError:
            return "dictation_failed"
        if (
            not isinstance(msg, dict)
            or set(msg) != {"v", "text"}
            or type(msg["v"]) is not int
            or msg["v"] != 1
            or not isinstance(msg["text"], str)
            or not msg["text"].strip()
        ):
            return "dictation_failed"
        self.text = self.prefix + msg["text"]
        self._until = ticks() + 30
        return "dictation_ready"
