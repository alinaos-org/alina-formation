"""Create and review a code edit, isolated export and a second synthetic review."""

import hashlib
import json
import sqlite3
import subprocess
import tempfile
from pathlib import Path
from time import sleep

import check_live
import check_local
import check_native
from bench import HOSTS, ROOT, display, host_env, process
from check_develop_ui import ready, submit
from check_local_ui import states
from check_native import Walkthrough
from check_scheduler import counts
from check_source_browser import CHANGED, REL, project

OUT = ROOT / "target/patch-check"
EDIT = '        self.next = self.next.checked_add(1).expect("queue exhausted");'
REPLY = (
    """Saturating addition repeats the last slot. Here is a fail-fast alternative.

```rust
"""
    + EDIT
    + """
```

This panics on overflow. Consider a typed error if callers can recover."""
)
REVIEW = """Use a Result if the caller can recover from exhaustion. Add a boundary test before considering this change."""


def test(home, seat, log):
    checkout = project(home)
    profile = home / "profile"
    root = profile / "DATA/formation"
    db = root / "chats.sqlite3"
    check_live.setup(home, root.parent)
    env = host_env(seat, "gpui", profile)
    env.update(HOME=str(home), PATH=f"{home}:{env['PATH']}")
    check_local.call(env, op="create_project", name="Queue service · Simulation")
    (root / "claude/synthesis").write_text(REPLY)
    (root / "antigravity/synthesis").write_text(REVIEW)

    def exports():
        return list((home / "Downloads").glob("formation-*.patch"))

    with process([*HOSTS["gpui"], "--develop"], env, log) as proc:
        p = Walkthrough(env, "gpui", proc)

        def capture(name, delay=0.7):
            sleep(delay)
            p.capture("patch-" + name)
            print("Captured", name, flush=True)
            if name in ("preview", "narrow"):
                area = "800x720" if name == "narrow" else "1440x960"
                pixels = p.pixels(f"0,0 {area}")
                for color in ("16342e", "3d2429"):
                    assert pixels.count(bytes.fromhex(color)) > 1000, (name, color)

        def approve(expected):
            p.shortcut("u")
            sleep(1.5)
            p.shortcut("y")
            submit(p)
            assert counts(root) == ([0, 1, 0] if expected == 2 else [0, 0, 0])
            p.shortcut("e")
            submit(p)
            p.until(
                lambda: states(db) == ["complete"] * expected, "synthetic reply", 15
            )
            sleep(0.6)

        try:
            ready(p)
            p.shortcut("l")
            p.type_text(
                "Prevent duplicate queue IDs. Suggest one replacement line and explain the overflow behavior."
            )
            p.shortcut("o")
            p.type_text(str(checkout))
            p.shortcut("Return")
            sleep(0.9)
            p.shortcut("1")
            sleep(0.7)
            p.shortcut("1")
            sleep(0.7)
            p.shortcut("l")
            p.shortcut("a")
            p.type_text("8")
            capture("source")
            p.shortcut("Return")
            sleep(0.55)
            p.shortcut("Return")
            capture("input")
            approve(1)
            capture("reply")
            p.shortcut("p")
            p.shortcut("u")
            capture("edit")
            assert not exports()
            p.shortcut("Return")
            capture("preview", 1)
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "800x720")
            capture("narrow")
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
            sleep(0.55)
            p.shortcut("b")
            sleep(0.75)
            text = subprocess.check_output(
                ["wl-paste", "--no-newline"], env=env, timeout=6
            )
            assert text.startswith(b"--- a/src/queue.rs\t\n+++ b/src/queue.rs\t\n")
            assert (
                ("+" + EDIT + "\n").encode() in text
                and b"-        self.next = self.next.saturating_add(1);\n" in text
            )
            assert not exports()
            p.shortcut("s")
            p.until(lambda: len(exports()) == 1, "exported patch")
            (saved,) = exports()
            original = saved.stat()
            assert saved.read_bytes() == text and original.st_mode & 0o777 == 0o600
            p.shortcut("s")
            sleep(0.7)
            assert (
                exports() == [saved]
                and saved.stat().st_ino == original.st_ino
                and saved.stat().st_mtime_ns == original.st_mtime_ns
            )
            p.shortcut("j")
            p.shortcut("2")
            capture("task")
            p.shortcut("Return")
            capture("review")
            approve(2)
            capture("reviewed")
            assert counts(root) == [0, 1, 1]
            assert (checkout / REL).read_text() == CHANGED
            # The editor may outlive the file. A re-export must check it again.
            p.shortcut("p")
            sleep(0.5)
            (checkout / REL).write_text(CHANGED + "// newer edit\n")
            subprocess.run(
                ["wl-copy", "keep this clipboard"], env=env, check=True, timeout=5
            )
            p.shortcut("b")
            capture("stale")
            assert (
                subprocess.check_output(
                    ["wl-paste", "--no-newline"], env=env, timeout=6
                )
                == b"keep this clipboard"
            )
            assert saved.read_bytes() == text and counts(root) == [0, 1, 1]
        except Exception:
            if proc.poll() is None:
                p.capture("patch-failure")
            raise
    with sqlite3.connect(db) as conn:
        first, second = conn.execute(
            "SELECT prompt,answer FROM turns ORDER BY id"
        ).fetchall()
        assert first[1] == REPLY and second[1] == REVIEW
        assert json.loads(first[0])["file"]["lines"] == [8, 8]
        packet = json.loads(second[0])
        item = packet["file"]
        hunk = text.split(b"\n", 2)[2]
        assert item["text"].encode() == hunk
        assert item["proposed_diff_sha256"] == hashlib.sha256(hunk).hexdigest()
        assert (
            "evidence" not in packet
            and "also" not in packet
            and "fail-fast" not in second[0]
        )
        assert (
            str(home) not in second[0]
            and REL not in second[0]
            and "queue.rs" not in second[0]
        )
        assert json.loads((root / "antigravity/requests").read_text()) == second[0]
    print(
        "One reply block, checked diff, narrow view, exact clipboard, private exclusive export, explicit change review, unchanged working tree and stale refusal passed."
    )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with (
        tempfile.TemporaryDirectory() as tmp,
        (OUT / "desktop.log").open("w") as log,
        display(log) as seat,
    ):
        test(Path(tmp), seat, log)
