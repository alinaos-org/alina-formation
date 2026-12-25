"""Keyboard task comparison, responsive layout, filters and active project isolation."""

import os
import tempfile
from pathlib import Path
from time import sleep
from unittest.mock import patch

import check_native
from check_history_ui import tabs
from check_local import fixture
from check_local_ui import OUT, desktop
from check_scheduler import counts
from score_demo import seed


def exercise(home, log, server):
    env, path = seed(home)
    with patch.dict(os.environ, PATH=env["PATH"]), desktop(home, log) as p:
        p.shortcut("p")
        sleep(0.8)
        tabs(p, -3)
        p.press("Return")
        sleep(0.6)
        p.capture("task-ratings")
        assert all(
            bytes.fromhex(color) in p.pixels("252,310 1140x440")
            for color in ["94bcff", "ffbd92", "c6acff"]
        )
        for index, name in enumerate(
            ["complete", "timing", "checks", "citations", "retries"], 2
        ):
            tabs(p, index)
            p.press("Return")
            sleep(0.45)
            p.capture("task-" + name)
        tabs(p, 3)
        p.press("Return")
        sleep(0.4)
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "570x940")
        sleep(0.45)
        p.capture("task-narrow")
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
        sleep(0.5)
        tabs(p, 7)
        p.press("Return")
        sleep(0.7)
        p.capture("task-month")
        tabs(p, 10)
        p.press("Return")
        sleep(0.7)
        p.capture("task-opened")
        assert bytes.fromhex("94bcff") in p.pixels("546,290 285x210")
        assert not server.seen and counts(path.parent) == [0, 0, 0]
        print(
            "Six keyboard measures, narrow table, 30-day filter and task drill-down passed without probing a provider."
        )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with tempfile.TemporaryDirectory() as tmp, (OUT / "task.log").open("w") as log:
        server = fixture()
        try:
            exercise(Path(tmp), log, server)
        finally:
            server.shutdown()
            server.server_close()
