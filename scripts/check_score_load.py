"""Reproducible packaged score read at 10,000 synthetic original attempts."""

import os
import sqlite3
import tempfile
from pathlib import Path
from time import monotonic

import check_local as local
from check_recovery import report
from score_demo import MODELS


def seed(root):
    env = dict(os.environ, HOME=str(root), XDG_DATA_HOME=str(root))
    local.call(env, op="history", id=None)
    with sqlite3.connect(root / "formation/chats.sqlite3") as db:
        db.execute("PRAGMA foreign_keys=ON")
        for i in range(2500):
            digest = ("a" if i % 2 == 0 else "b") * 64
            chat = db.execute(
                "INSERT INTO threads(title,model,digest) VALUES('Synthetic',?,?)",
                (MODELS[0][1], digest),
            ).lastrowid
            for pos, (origin, model, remote_digest) in enumerate(MODELS):
                prompt = f"Implement a CSV field reader for fixture {i}"
                t = db.execute(
                    "INSERT INTO turns(thread,prompt,answer,state) VALUES(?,?,?,'complete')",
                    (chat, prompt, "Synthetic " * 50),
                ).lastrowid
                db.execute(
                    """INSERT INTO live_routes(thread,position,turn,origin,model,digest,series,dispatch)
                           VALUES(?,?,?,?,?,?,?,'started')""",
                    (
                        chat,
                        pos,
                        t,
                        origin,
                        model,
                        remote_digest if pos else digest,
                        chat,
                    ),
                )
                db.execute(
                    "INSERT INTO turn_metrics(turn,task,preference,elapsed_ms) VALUES(?,'code',?,?)",
                    (t, "useful" if pos % 2 else None, 500 + pos * 100),
                )
    db.close()
    return env


def exercise(root):
    env = seed(root)
    times = []
    for _ in range(30):
        t = monotonic()
        answer = local.call(env, op="scores", project=1)[-1]["report"]
        times.append(1000 * (monotonic() - t))
        models = answer["rows"]
        assert len(models) == 5 and all(len(m["recent"]) == 6 for m in models)
        assert sum(m["completion"]["total"] for m in models) == 10_000
        assert sum(m["useful"]["total"] for m in models) == 5000
        assert [m["completion"]["hits"] for m in models if m["origin"] == "ollama"] == [
            1250
        ] * 2
    report("Packaged scorecard to parsed worker output, 10k attempts", times, 5000)
    times = []
    for _ in range(30):
        t = monotonic()
        replay = local.call(env, op="replay_history", project=1)[-1]["report"]
        times.append(1000 * (monotonic() - t))
        assert replay["truncated"] and replay["chats"] == 512
        assert sorted(r["matched"] for r in replay["rows"]) == [256] * 6 + [512] * 3
        assert all(sum(r["quality"]["suggested"]) == 0 for r in replay["rows"])
    report("Packaged history replay, latest 512 of 2,500 four-way chats", times, 5000)
    assert (
        local.call(env, op="scores", task="writing", project=1)[-1]["report"]["rows"]
        == []
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp:
        exercise(Path(temp))
