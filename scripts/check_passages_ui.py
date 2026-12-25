"""Keyboard reading, dragging and copy on a private Wayland seat only."""

import json
import socket
import sqlite3
import subprocess
import tempfile
from http.server import ThreadingHTTPServer
from pathlib import Path
from threading import Event, Thread
from time import sleep

import check_native
from check_local import SECOND, Fixture
from check_local_ui import OUT, desktop, states

START = (
    "Inspecting the test record    Café  α   e\u0301👩‍🚀",
    "Other response    ·    中文  n\u0303👩‍🚀",
)


def copied(p):
    # Never query the caller's clipboard. The compositor, output socket and
    # IPC socket all come from the current temporary Wayland session.
    root = Path(p.env["XDG_RUNTIME_DIR"])
    path = Path(p.env["WAYLAND_DISPLAY"])
    assert root == path.parent == Path(p.env["SWAYSOCK"]).parent
    assert root.name.startswith("formation-") and path.is_socket()
    p.shortcut("c")
    return subprocess.check_output(
        ["wl-paste", "--no-newline"], env=p.env, timeout=4
    ).decode()


class Chunks(Fixture):
    def do_POST(self):
        if self.path != "/api/chat":
            super().do_POST()
            return
        data = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        lane = int(data["model"] == SECOND["name"])
        self.send_response(200)
        self.end_headers()

        def write(text, done=False):
            frame = {
                "model": data["model"],
                "message": {"role": "assistant", "content": text},
                "done": done,
            }
            if done:
                frame.update(
                    done_reason="stop",
                    prompt_eval_count=6,
                    eval_count=43,
                    total_duration=7000000,
                )
            self.wfile.write(json.dumps(frame).encode() + b"\n")
            self.wfile.flush()

        write(START[lane])
        self.server.first[lane].set()
        if self.server.middle.wait(45):
            for i in range(36):
                write(f"\nRow {i + 1}. Demonstration of a long answer.")
                sleep(0.019)
            self.server.reached[lane].set()
        if self.server.finish.wait(45):
            write("\n## Summary\n\n```rust\nlet ready = true;\n```\n", True)


def exercise(home, log, s):
    path = home / "profile/DATA/formation/chats.sqlite3"
    with desktop(home, log) as p:

        def grip():
            line = p.pixels("740,237 196x1")
            return 740 + line.index(bytes.fromhex("596775")) // 3 + 1

        p.click(590, 235)
        p.click(485, 322)
        p.click(485, 378)
        p.type_text("Inspect the synthetic records in sequence.")
        p.press("Return")
        assert all(e.wait(6) for e in s.first)
        sleep(0.7)
        p.capture("passages-start")
        original = grip()
        assert abs(original - 836) <= 1, original
        p.press("F6")
        p.press("Right")
        assert abs(grip() - original - 32) <= 1
        p.press("Home")
        assert grip() == original
        p.call("formation-test-pointer", "local-resize")
        p.capture("passages-resize")
        assert abs(grip() - original - 51) <= 1
        p.press("Home")
        assert grip() == original
        print("Local F6, arrow, Home, pointer resize and reset passed.")
        p.press("F7")
        p.shortcut("a")
        p.capture("passages-select-a")
        assert copied(p) == START[0]
        p.shortcut("Left", "shift")
        assert copied(p) == START[0].removesuffix("👩‍🚀")
        p.shortcut("Left", "shift")
        assert copied(p) == START[0].removesuffix("e\u0301👩‍🚀")
        p.press("F7")
        p.shortcut("a")
        assert copied(p) == START[1]
        p.shortcut("F7", "shift")
        p.shortcut("a")
        assert copied(p) == START[0]
        print(
            "F7, reverse traversal, exact copy and grapheme selection passed on two active streams."
        )
        p.call("formation-test-pointer", "local-select")
        p.capture("passages-drag")
        sample = copied(p)
        assert START[0].startswith(sample) and 5 <= len(sample) <= 16, repr(sample)
        s.middle.set()
        assert all(e.wait(5) for e in s.reached)
        sleep(0.6)
        p.capture("passages-extended")
        assert copied(p) == sample
        assert bytes.fromhex("315a63") in p.pixels("289,310 138x30")
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "580x940")
        sleep(0.6)
        p.capture("passages-narrow")
        assert copied(p) == sample
        p.press("F7")
        p.press("F7")
        sleep(0.8)
        p.capture("passages-reader-b")
        p.shortcut("a")
        text = copied(p)
        assert text.startswith(START[1]) and "Row 36." in text and START[0] not in text
        assert bytes.fromhex("315a63") in p.pixels("24,172 524x624")
        s.finish.set()
        p.until(lambda: states(path) == ["complete"] * 2, "two complete answers")
        sleep(0.6)
        assert copied(p) == text
        p.capture("passages-saved")
        with sqlite3.connect(path) as db:
            rows = db.execute("select answer from turns order by lane").fetchall()
            assert rows[1][0].startswith(text + "\n## Summary")
            assert len(rows) == 2
        p.press("F7")
        p.shortcut("a")
        assert copied(p) == rows[0][0]
        print(
            "Selected prefix stayed in place during 72 appends, narrow reflow and completion. Full copy preserved Markdown."
        )


def read_while_streaming(home, log, s, pair=True):
    """Reading a reply should survive growth above it and worker teardown."""
    path = home / "profile/DATA/formation/chats.sqlite3"
    with desktop(home, log) as p:
        if pair:
            p.click(590, 235)
            p.click(485, 322)
            p.click(485, 378)
        else:
            p.shortcut("r")
            sleep(0.5)
            p.click(510, 322)
        p.type_text("Read a long reply using the keyboard.")
        p.press("Return")
        lane = int(pair)
        assert s.first[lane].wait(6)
        sleep(0.5)
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "580x940")
        sleep(0.4)
        p.shortcut("F7", "shift")
        sleep(0.6)
        focused = bytes.fromhex("365566")
        area = "14,128 544x684"
        assert focused in p.pixels(area), "F7 must reveal the reader"
        s.middle.set()
        assert all(e.wait(6) for e in s.reached[: lane + 1])
        sleep(0.6)
        p.capture("passages-anchor-" + str(lane))
        assert focused in p.pixels(area), "new deltas pushed the reader away"
        s.finish.set()
        p.until(lambda: states(path) == ["complete"] * (lane + 1), "stream settlement")
        sleep(0.7)
        p.capture("passages-stop-" + str(lane))
        assert focused in p.pixels(area), "ending the worker moved focus"
        p.shortcut("a")
        answer = copied(p)
        assert answer.startswith(START[lane]) and "Row 36." in answer
        assert "let ready = true;" in answer
        print("Reader stayed on lane", lane, "through growth and completion.")


def reset(s):
    s.first = [Event(), Event()]
    s.middle = Event()
    s.reached = [Event(), Event()]
    s.finish = Event()


if __name__ == "__main__":
    if not __debug__ or [n for _, n in socket.if_nameindex()] != ["lo"]:
        raise SystemExit("Use a private loopback-only network with assertions enabled.")
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with (
        tempfile.TemporaryDirectory() as tmp,
        (OUT / "passages.log").open("w") as log,
        ThreadingHTTPServer(("127.0.0.1", 11434), Chunks) as s,
    ):
        s.kind = "normal"
        s.multi = True
        s.seen = []
        reset(s)
        Thread(target=s.serve_forever, daemon=True).start()
        try:
            for pair in (True, False):
                with tempfile.TemporaryDirectory() as reader_dir:
                    read_while_streaming(Path(reader_dir), log, s, pair)
                    reset(s)
            exercise(Path(tmp), log, s)
        finally:
            s.middle.set()
            s.finish.set()
            s.shutdown()
