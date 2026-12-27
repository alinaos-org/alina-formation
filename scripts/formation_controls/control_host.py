"""Reference Linux host for Formation's inherited interaction protocol.

Run in a trusted, authenticated owner process. Give a recognizer only the
input socket and current input binding, in its own OS security boundary.
The host owns presentation, private output, timeouts and physical controls.
Never map dictated text or an adapter callback to Host.confirm or Host.stop.
"""

import json
import os
import select
import socket
import subprocess
import time
from dataclasses import dataclass
from pathlib import Path

LIMIT = 16384


def ticks():
    return time.clock_gettime(time.CLOCK_BOOTTIME)


def encode(frame):
    data = json.dumps(frame, ensure_ascii=False, allow_nan=False).encode()
    if len(data) > LIMIT:
        raise ValueError("Too large for an interaction frame")
    return data


def write(port, frame):
    data = encode(frame)
    if port.send(data, socket.MSG_DONTWAIT | socket.MSG_NOSIGNAL) != len(data):
        raise ConnectionError("Control channel lost")


@dataclass(frozen=True)
class InputBinding:
    """Safe to pass with ONLY the input endpoint. No review or output rights."""

    session: str
    scope: str
    seq: int

    def send(self, port, intent):
        op = {"scope": self.scope, "intent": intent}
        write(port, {"v": 1, "session": self.session, "seq": self.seq, "op": op})


@dataclass(frozen=True, eq=False)
class View:
    """Render labeled values literally, without markup, commands or auto-actions."""

    title: str
    fields: tuple
    note: str
    review: bool
    # Zero-based positions in fields that offer navigation.
    choices: tuple


class Host:
    """One private route and profile. Use as a context manager on the owner loop.

    The caller supplies a live check for the *same* authenticated owner and
    private output. On route loss, operator change or removal, immediately
    clear all output and close this host. Call poll() on idle loop iterations.
    Keep ownership of this object, even if the device supplies its own input.
    """

    def __init__(self, worker, profile, private_route):
        self.private_route = private_route
        self.child = self.owner = self.input = None
        self.state = self.view = self._seal = None
        self._choices = {}
        self._offer = None
        self._issued = False
        self.session = None
        self._host_seq = self._input_seq = 0
        self._until = 0
        self._maximum = ticks() + 600
        worker = Path(worker).resolve(strict=True)
        if not Path(profile).is_absolute() or not self.private_route():
            raise PermissionError("Private route and absolute profile required")
        self.owner, host_side = socket.socketpair(type=socket.SOCK_SEQPACKET)
        self.input, input_side = socket.socketpair(type=socket.SOCK_SEQPACKET)
        try:
            with host_side, input_side:
                self.child = subprocess.Popen(
                    [worker, "--interaction"],
                    stdin=host_side,
                    stdout=input_side,
                    stderr=subprocess.DEVNULL,
                    cwd="/",
                    # A session starts saved work through a client found on PATH.
                    env={
                        "XDG_DATA_HOME": os.fspath(profile),
                        "LANG": "C.UTF-8",
                        "PATH": os.environ.get("PATH", ""),
                    },
                    start_new_session=True,
                    close_fds=True,
                )
            if (
                self._receive("host", 0) != {"kind": "hello"}
                or self.input.recv(1, socket.MSG_DONTWAIT) != b""
            ):
                raise ConnectionError("Expected interaction hello")
        except BaseException:
            self.close()
            raise

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()

    def _clear(self):
        self._offer = None
        self._issued = False
        self.view = self._seal = None
        self._choices.clear()
        self._until = 0

    def close(self):
        self._clear()
        self.state = self.session = None
        for channel in (self.owner, self.input):
            if channel is not None:
                channel.close()
        if self.child is not None:
            try:
                self.child.wait(timeout=1)
            except subprocess.TimeoutExpired:
                self.child.kill()
                self.child.wait()

    def _check(self):
        try:
            if not self.private_route() or ticks() >= self._maximum:
                raise PermissionError("Private route lost")
        except BaseException:
            self.close()
            raise
        if self._until and ticks() >= self._until:
            self._clear()

    def _receive(self, lane, seq, superseded=False):
        try:
            deadline = ticks() + 6
            while True:
                self._check()
                if not select.select([self.owner], [], [], 0.05)[0]:
                    if ticks() >= deadline:
                        raise TimeoutError("Check state before repeating a change")
                    continue
                raw = self.owner.recv(LIMIT + 1)
                self._check()
                if not raw or len(raw) > LIMIT:
                    raise ConnectionError("Control channel lost")
                frame = json.loads(raw)
                if self.session is None:
                    self.session = frame["session"]
                if frame["v"] != 1 or frame["session"] != self.session:
                    raise ConnectionError("Wrong session")
                reply = frame["reply"]
                if reply["kind"] == "closed":
                    self.close()
                    return reply
                if (
                    frame["channel"] == "host"
                    and frame["seq"] == 0
                    and reply["kind"] == "cleared"
                ):
                    self._clear()
                    if seq:
                        continue
                if (
                    lane == "host"
                    and (superseded or (not seq and self._issued))
                    and frame["channel"] == "input"
                    and frame["seq"] == self._input_seq + 1
                    and reply["kind"] in ("ready", "cleared", "rejected")
                ):
                    # A recognizer can finish between owner-loop iterations.
                    # Retain a single opaque ticket. Only the owner may later
                    # request presentation. Do not return the ticket to a driver.
                    self._clear()
                    self._input_seq += 1
                    if superseded:
                        # A dedicated stop or cancel can race a queued input.
                        # Forget only that one reply, then wait for the owner ack.
                        superseded = False
                        continue
                    if reply["kind"] == "ready":
                        self._offer = reply["ticket"]
                        return {"kind": "input_ready"}
                    return reply
                if (frame["channel"], frame["seq"]) != (lane, seq):
                    raise ConnectionError("Unexpected event")
                if reply["kind"] in ("opened", "saved"):
                    self.state = reply["state"]
                return reply
        except BaseException:
            self.close()
            raise

    def _command(self, action, **params):
        self._check()
        interrupt = action in ("cancel", "stop_work")
        superseded = interrupt and self._issued
        if interrupt:
            self._clear()
        self._host_seq += 1
        try:
            write(
                self.owner,
                {
                    "v": 1,
                    "session": self.session,
                    "seq": self._host_seq,
                    "op": {"action": action, **params},
                },
            )
        except BaseException:
            self.close()
            raise
        return self._receive("host", self._host_seq, superseded)

    def open(self, surface, access="inspect", idle_seconds=60):
        return self._command(
            "open",
            surface=surface,
            access=access,
            private_output=True,
            house="personal",
            idle_seconds=idle_seconds,
        )

    def poll(self):
        """Owner timer. Clear hardware output whenever host.view disappears."""
        self._check()
        if select.select([self.owner], [], [], 0)[0]:
            return self._receive("host", 0)
        return None

    def binding(self):
        self._check()
        if not self.state:
            raise PermissionError("Open a session first")
        if self._issued or self._offer is not None:
            raise PermissionError("Finish the current input first")
        self._issued = True
        return InputBinding(self.session, self.state["scope"], self._input_seq + 1)

    def review(self, intent=None):
        """Deliberate request. Omit intent to read one external input frame.

        An authorized host calls this only after its own private output check.
        It returns an inert View or a non-sensitive broker status dictionary.
        """
        self._check()
        ticket = self._offer if intent is None else None
        if intent is None and ticket is None and not self._issued:
            raise PermissionError("Request input first")
        self._clear()
        start = ticks()
        if ticket is None:
            if intent is not None:
                if isinstance(intent, str):
                    intent = {"action": "transcript", "text": intent}
                try:
                    self.binding().send(self.input, intent)
                finally:
                    self._issued = False
            self._input_seq += 1
            reply = self._receive("input", self._input_seq)
            if reply["kind"] != "ready":
                return reply
            ticket = reply["ticket"]
        reply = self._command("present", ticket=ticket)
        if reply["kind"] != "view":
            return reply
        card = reply["card"]
        self._until = min(start + 30, reply["expires_at_ms"] / 1000)
        self._seal = reply["seal"]
        self._choices = {
            i: field["pick"]
            for i, field in enumerate(card["fields"])
            if "pick" in field
        }
        self.view = View(
            card["title"],
            tuple((p["label"], p["text"]) for p in card["fields"]),
            card["note"],
            self._seal is not None,
            tuple(self._choices),
        )
        self._check()
        return self.view

    def pick(self, presented, index):
        """Navigate one listing. A switch or goal choice still needs review."""
        self._check()
        if presented is not self.view or index not in self._choices or self._seal:
            raise PermissionError("Unavailable choice")
        return self.review(self._choices[index])

    def confirm(self, reviewed):
        """Only an independent owner control can invoke this with the same View."""
        self._check()
        if self.view is not reviewed or not self._seal:
            raise PermissionError("No matching review")
        token = self._seal
        self._clear()
        return self._command("confirm", seal=token)

    def cancel(self):
        return self._command("cancel")

    def stop(self):
        """Direct authorized control for the current stream only."""
        return self._command("stop_work")
