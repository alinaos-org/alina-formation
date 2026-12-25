"""Exercise an actual change of route with fake native clients and no network."""

import json
import os
import sqlite3
import tempfile
from pathlib import Path
from time import sleep
from unittest.mock import patch

import check_native
from check_local import fixture
from check_local_ui import OUT, desktop
from check_preferences_ui import preview
from check_scheduler import counts
from check_scores import scores
from score_demo import seed


def tabs(p, n):
    for _ in range(abs(n)):
        if n > 0:
            p.press("Tab")
        else:
            p.shortcut("Tab", "shift")


def exercise(home, log, server):
    env, path = seed(home)
    root = path.parent
    preference = root / "route-mode-v1.json"
    prompt = "Implement a Rust iterator that groups consecutive duplicates."

    def saved():
        with sqlite3.connect(path) as db:
            return db.execute(
                """SELECT state,task,coalesce(origin,'ollama') FROM turns t
                JOIN turn_metrics m ON m.turn=t.id LEFT JOIN live_routes l ON l.turn=t.id
                WHERE t.prompt=? ORDER BY t.id""",
                (prompt,),
            ).fetchall()

    def select(p, mode):
        distance = {"quality": 6, "speed": 5}[mode]
        tabs(p, -distance)
        p.press("Return")
        sleep(0.4)
        assert json.loads(preference.read_text()) == mode
        p.capture("learn-" + mode + "-recheck")
        tabs(p, distance + 2)  # summary, manual, check again
        p.press("Return")
        sleep(1.1)
        p.capture("learn-" + mode)

    def send(p):
        tabs(p, 6)
        p.press("Return")
        sleep(0.35)
        p.capture("learn-confirm")
        p.press("Tab")
        p.press("Return")

    with patch.dict(os.environ, PATH=env["PATH"]):
        with desktop(home, log) as p:
            preview(p, prompt)
            p.capture("learn-shadow")
            select(p, "quality")
            assert counts(root) == [0] * 3 and not saved()
            select(p, "speed")
            send(p)
            p.until(
                lambda: saved() == [("complete", "code", "ollama")],
                "speed local-only send",
                10,
            )
            assert counts(root) == [0] * 3
            print("Shadow remained passive. Speed confirmed one local response.")
        with desktop(home, log) as p:
            preview(p, prompt)
            p.capture("learn-restart")
            select(p, "quality")
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "580x940")
            sleep(0.4)
            p.capture("learn-narrow")
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
            sleep(0.5)
            assert counts(root) == [0] * 3
            send(p)
            p.until(
                lambda: (
                    len(saved()) == 3 and all(row[0] == "complete" for row in saved())
                ),
                "quality paired send",
                12,
            )
            assert [r[-1] for r in saved()] == ["ollama", "ollama", "gemini"]
            assert counts(root) == [0, 0, 1]
            assert len([url for url, _ in server.seen if url == "/api/chat"]) == 2
            sleep(0.4)
            p.capture("learn-result")
            print(
                "Persisted priority, narrow window, explicit Quality confirmation and one selected synthetic Gemini call passed."
            )
        logbook = scores(env)["routes"]
        assert [e["origin"] for e in logbook["recent"]] == ["gemini", "ollama"]
        assert [e["note"]["mode"] for e in logbook["recent"]] == ["quality", "speed"]
        assert all(
            r["choices"] == r["used_history"] == r["changed"] == 1
            for r in logbook["modes"]
        )
        with desktop(home, log) as p:
            p.shortcut("p")
            sleep(1)
            p.capture("route-log-start")
            p.press("Tab")
            p.press("Return")
            sleep(0.55)
            p.capture("route-log")
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "580x940")
            sleep(0.45)
            p.capture("route-log-narrow")
            p.press("End")
            sleep(0.35)
            p.capture("route-log-end")
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
            sleep(0.4)
            # Nine task and three period controls precede Open chat.
            tabs(p, 13)
            p.press("Return")
            sleep(1.1)
            p.capture("route-log-chat")
            assert counts(root) == [0, 0, 1]
            assert len([url for url, _ in server.seen if url == "/api/chat"]) == 2
            print(
                "Two confirmed choices persisted. Open chat launched no new provider."
            )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with (
        tempfile.TemporaryDirectory() as tmp,
        (OUT / "history-route.log").open("w") as log,
    ):
        server = fixture()
        try:
            exercise(Path(tmp), log, server)
        finally:
            server.shutdown()
            server.server_close()
