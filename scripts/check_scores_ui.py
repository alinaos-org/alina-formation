"""Performance dashboard on a private Sway display. All observations are synthetic."""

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
from check_scheduler import counts
from score_demo import seed


def exercise(home, log, server):
    env, path = seed(home)

    def preference():
        with sqlite3.connect(path) as db:
            return db.execute(
                "SELECT preference,revision FROM turn_metrics WHERE turn=190"
            ).fetchone()

    with patch.dict(os.environ, PATH=env["PATH"]), desktop(home, log) as p:
        p.shortcut("p")
        sleep(0.6)
        p.capture("scores")
        assert bytes.fromhex("94bcff") in p.pixels("546,290 285x210")
        for _ in range(14):
            p.press("Tab")
        p.press("Return")
        sleep(0.5)
        p.capture("scores-detail")
        assert bytes.fromhex("94bcff") in p.pixels("260,385 360x32")
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "570x940")
        sleep(0.5)
        p.capture("scores-detail-narrow")
        p.press("Escape")
        sleep(0.3)
        p.capture("scores-narrow")
        region = "18,170 510x650"
        top = p.pixels(region)
        for key, at_top in (
            ("Page_Down", False),
            ("Page_Up", True),
            ("End", False),
            ("Home", True),
        ):
            p.press(key)
            sleep(0.4)
            assert (p.pixels(region) == top) == at_top, key
        # The fourth model's details button starts well below the fold.
        tabs(p, 16)
        sleep(0.6)
        p.capture("scores-focus-last")
        focus = bytes.fromhex("365566")
        assert p.pixels("12,151 540x775").count(focus) > 320
        p.press("Page_Up")
        sleep(0.45)
        assert p.pixels("12,151 540x775").count(focus) < 60
        tabs(p, -1)
        sleep(0.55)
        assert p.pixels("12,151 540x775").count(focus) > 320
        p.press("Home")
        sleep(0.4)
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
        sleep(0.4)
        p.click(478, 244)
        sleep(0.45)
        p.click(1226, 244)
        sleep(0.4)
        p.capture("scores-filtered")
        p.click(700, 658)
        sleep(0.3)
        p.capture("scores-filtered-detail")
        p.click(1377, 699)
        sleep(0.5)
        p.capture("scores-open")
        assert preference() == ("missed", 1)
        p.click(660, 753)
        p.until(lambda: preference() == (None, 2), "clear rating")
        sleep(0.3)
        # Retry, citation, handoff, copy and follow-up precede the rating.
        for key in ["F7", "F7"] + ["Tab"] * 6:
            p.press(key)
        sleep(0.25)
        assert bytes.fromhex("365566") in p.pixels("567,739 48x26")
        p.capture("scores-rating-focus")
        p.press("Return")
        p.until(lambda: preference() == ("useful", 3), "keyboard rating", 2)
        sleep(0.45)
        p.capture("scores-rating")
    with patch.dict(os.environ, PATH=env["PATH"]), desktop(home, log) as p:
        p.shortcut("p")
        sleep(0.5)
        assert preference() == ("useful", 3)
        assert counts(path.parent) == [0, 0, 0]
        assert not server.seen
        print(
            "Keyboard score details, narrow layout, task and time filters, opening a chat, clear, rate and restart passed without provider calls."
        )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with tempfile.TemporaryDirectory() as tmp, (OUT / "scores.log").open("w") as log:
        server = fixture()
        try:
            exercise(Path(tmp), log, server)
        finally:
            server.shutdown()
            server.server_close()
