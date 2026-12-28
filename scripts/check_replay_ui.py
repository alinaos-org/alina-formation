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

    def comparisons():
        return [e for e in p.elements() if e.role == "panel" and " distinct questions" in e.name]

    def compared(client):
        return any(client in e.name for e in comparisons())

    with patch.dict(os.environ, PATH=env["PATH"]), desktop(home, log) as p:
        p.shortcut("p")
        sleep(0.75)
        choose(-4, "")
        assert compared("Codex") and compared("Gemini") and compared("Claude Code")
        first = comparisons()[0]
        region = p.region(first.name)
        before = p.pixels(region)
        choose(2, "-speed")
        assert comparisons()[0].name != first.name and before != p.pixels(region)
        choose(4, "-code")
        choose(10, "-next")
        assert compared("Ollama")
        choose(10, "-prev")
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "570x940")
        sleep(0.65)
        p.capture("replay-narrow")
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
        sleep(0.5)
        choose(-1, "-refreshed")
        choose(7, "-cold")
        assert not compared("Claude Code")
        p.press("Escape")
        sleep(0.4)
        p.capture("replay-back")
        choose(-4, "-again")
        choose(12, "-opened")
        for name in ("Blind review", "Write decision"):
            assert p.filled(p.find(name, role="button")), name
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
