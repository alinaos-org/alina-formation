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


def score_bar(p, name):
    """Whether a model's card shows a long progress bar above its details button."""
    card, period = p.find(name, role="button"), p.find("Period 30 days")
    if not card or not period:
        return False
    x, y, w, _ = p.place(card)
    below = p.place(period)[1] + p.place(period)[3]
    return p.bar(f"{round(x)},{round(below)} {round(w)}x{round(y - below)}") > w / 2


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
        assert score_bar(p, "Codex codex-example")
        for _ in range(14):
            p.press("Tab")
        p.press("Return")
        sleep(0.5)
        p.capture("scores-detail")
        completed = p.find("Completed. 46 / 48")
        assert p.bar(p.region("Completed. 46 / 48")) > completed.w // 2
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "570x940")
        sleep(0.5)
        p.capture("scores-detail-narrow")
        p.press("Escape")
        sleep(0.3)
        p.capture("scores-narrow")

        def page():
            return p.find("Model performance", role="panel").y

        top = page()
        for key, at_top in (
            ("Page_Down", False),
            ("Page_Up", True),
            ("End", False),
            ("Home", True),
        ):
            p.press(key)
            sleep(0.4)
            assert (page() == top) == at_top, key
        # The fourth model's details button starts well below the fold.
        tabs(p, 16)
        sleep(0.6)
        p.capture("scores-focus-last")
        fourth = "Gemini gemini-4-hydrogen-medium"
        assert p.marked(fourth, "Claude Code claude-example")
        p.press("Page_Up")
        sleep(0.45)
        assert p.focused(fourth) and not p.seen(p.find(fourth))
        tabs(p, -1)
        sleep(0.55)
        assert p.marked("Claude Code claude-example", "Codex codex-example")
        p.press("Home")
        sleep(0.4)
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
        sleep(0.4)
        p.tap("Filter by Code")
        sleep(0.45)
        p.tap("Period 30 days")
        sleep(0.4)
        p.capture("scores-filtered")
        p.tap("Codex codex-example")
        sleep(0.3)
        p.capture("scores-filtered-detail")
        # The newest attempt is the first in the list.
        recent = next(e.name for e in p.elements() if e.name.endswith("Open chat 48, answer 190"))
        p.tap(recent)
        sleep(0.5)
        p.capture("scores-open")
        assert preference() == ("missed", 1)
        p.tap("Clear Missed rating for Codex answer 190")
        p.until(lambda: preference() == (None, 2), "clear rating")
        sleep(0.3)
        # Retry, citation, handoff, copy and follow-up precede the rating.
        for key in ["F7", "F7"] + ["Tab"] * 6:
            p.press(key)
        sleep(0.25)
        assert p.marked("Mark Useful rating for Codex", "Mark Useful rating for Ollama")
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
