"""Replay the changing-leader demo with no unplanned clients and private Wayland."""

import os
import sqlite3
import tempfile
from pathlib import Path
from time import sleep
from unittest.mock import patch

import check_native
from check_history_ui import tabs
from check_local import fixture
from check_local_ui import OUT, desktop
from check_windows import seed, verify


def exercise(home, log, server):
    env, path = seed(home, server)
    with sqlite3.connect(path) as db:
        db.execute("UPDATE projects SET name='Changing leader'")
    baseline = verify(env, path)
    n = len(server.seen)
    with patch.dict(os.environ, PATH=env["PATH"]), desktop(home, log) as p:

        def open_choice(steps, name):
            tabs(p, steps)
            p.press("Return")
            sleep(0.55)
            p.capture("window-" + name)
            cards = [
                e.name
                for e in p.elements()
                if e.role == "panel" and " distinct questions" in e.name
            ]
            # What the cards say, and what the first one looks like.
            return tuple(cards), p.pixels(p.region(cards[0]))

        p.shortcut("p")
        sleep(0.75)
        full = open_choice(-4, "all")
        medium = open_choice(11, "32")
        recent = open_choice(12, "16")
        assert len({full, medium, recent}) == 3
        speed = open_choice(2, "speed")
        assert speed != recent
        assert open_choice(1, "quality") == recent
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "560x950")
        sleep(0.5)
        p.capture("window-narrow")
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
        sleep(0.6)
        assert open_choice(-1, "refresh") == recent
        assert open_choice(10, "return") == full
        assert verify(env, path) == baseline
        assert len(server.seen) == n and not (home / "unexpected").exists()
        print(
            "All earlier, 32 and 16 windows, mode changes, narrow view, refresh, reversible comparisons and no client access passed."
        )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with tempfile.TemporaryDirectory() as tmp, (OUT / "windows.log").open("w") as log:
        server = fixture()
        try:
            exercise(Path(tmp), log, server)
        finally:
            server.release.set()
            server.shutdown()
            server.server_close()
