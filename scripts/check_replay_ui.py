"""Exercise historical pair review with keyboard-only interaction and no clients."""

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

    def choose(n, name):
        tabs(p, n)
        p.press("Return")
        sleep(0.65)
        p.capture("replay" + name)

    def contains(color):
        # Text antialiasing can shift channels by one or two levels.
        expected = bytes.fromhex(color)
        pixels = p.pixels("252,280 1140x520")
        palette = set(zip(pixels[::3], pixels[1::3], pixels[2::3], strict=True))
        return any(
            all(abs(a - b) <= 2 for a, b in zip(value, expected, strict=True))
            for value in palette
        )

    with patch.dict(os.environ, PATH=env["PATH"]), desktop(home, log) as p:
        p.shortcut("p")
        sleep(0.75)
        choose(-4, "")
        assert contains("94bcff") and contains("c6acff") and contains("ffbd92")
        before = p.pixels("253,320 1130x350")
        choose(2, "-speed")
        assert before != p.pixels("253,320 1130x350")
        choose(4, "-code")
        choose(10, "-next")
        assert contains("80e0c7")
        choose(10, "-prev")
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "570x940")
        sleep(0.65)
        p.capture("replay-narrow")
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
        sleep(0.5)
        choose(-1, "-refreshed")
        choose(7, "-cold")
        assert not contains("ffbd92")
        p.press("Escape")
        sleep(0.4)
        p.capture("replay-back")
        choose(-4, "-again")
        choose(12, "-opened")
        assert p.pixels("785,140 105x43").count(bytes.fromhex("80e0c7")) > 2000
        assert p.pixels("1290,820 118x44").count(bytes.fromhex("80e0c7")) > 2000
        assert not server.seen and counts(path.parent) == [0, 0, 0]
        print(
            "Quality, Speed, task filter, next and previous pages, narrow layout, refresh, cold start, Escape and last loss by keyboard passed. No client requests."
        )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with tempfile.TemporaryDirectory() as tmp, (OUT / "replay.log").open("w") as log:
        server = fixture()
        try:
            exercise(Path(tmp), log, server)
        finally:
            server.shutdown()
            server.server_close()
