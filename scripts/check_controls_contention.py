"""Race two independently reviewed edits on disposable data. Local worker only."""

import argparse
import json
import sqlite3
import tempfile
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
from pathlib import Path
from threading import Barrier

import check_controls as app

SURFACES = ("desktop", "voice", "ai_glasses", "ar_glasses")


def race(env, pool, step):
    barrier = Barrier(2, timeout=5)
    modes = [SURFACES[(step + n) % 4] for n in (0, 1 + (step // 4) % 3)]
    values = [f"Trial {step + 1} via {mode}" for mode in modes]

    def submit(owner, card):
        barrier.wait()
        return owner.confirm(card)

    with app.host(env) as first, app.host(env) as second:
        pair = (first, second)
        for owner, mode in zip(pair, modes, strict=True):
            app.start(owner, mode, "goals")
            assert owner.state["revision"] == step + 1
        reviews = [
            owner.review("set feedback " + value)
            for owner, value in zip(pair, values, strict=True)
        ]
        assert all(c.review for c in reviews)
        assert dict(reviews[0].fields)["Before"] == dict(reviews[1].fields)["Before"]
        assert [dict(c.fields)["After"] for c in reviews] == values
        pending = [
            pool.submit(submit, owner, card)
            for owner, card in zip(pair, reviews, strict=True)
        ]
        replies = [p.result(timeout=12) for p in pending]

    accepted = [idx for idx, reply in enumerate(replies) if reply["kind"] == "saved"]
    assert len(accepted) == 1, [(r["kind"], r.get("reason")) for r in replies]
    winner = accepted[0]
    saved, other = replies[winner], replies[1 - winner]
    assert (other["kind"], other["reason"]) in (
        ("closed", "stale"),
        ("rejected", "busy"),
    ), other
    assert not saved["replay"] and saved["state"]["revision"] == step + 2
    assert saved["operation"] == "feedback"
    # Read back through a new worker and compare the exact stored evidence.
    book = app.get(env)
    assert book["revision"] == step + 2
    assert book["plan"]["goals"][0]["feedback"] == values[winner]
    with closing(sqlite3.connect(app.library(env))) as db:
        assert db.execute(
            "SELECT receipt, operation, surface FROM control_changes WHERE revision=?",
            [step + 2],
        ).fetchall() == [(saved["receipt"], "feedback", modes[winner])]
    return other["reason"]


def run(home, rounds):
    env = app.environment(home)
    with app.host(env) as owner:
        app.start(owner, "desktop", "goals")
        app.change(owner, "new goal Reduce latency verify with Check every row", "add")
    with ThreadPoolExecutor(max_workers=2) as pool:
        refused = Counter(race(env, pool, step) for step in range(rounds))
    with closing(sqlite3.connect(app.library(env))) as db:
        assert db.execute("PRAGMA integrity_check").fetchone() == ("ok",)
        assert not db.execute("PRAGMA foreign_key_check").fetchall()
        assert db.execute("SELECT count(*) FROM turns").fetchone() == (0,)
        retained = db.execute("SELECT count(*) FROM control_changes").fetchone()[0]
        assert retained == min(32, 1 + rounds)
    print(
        json.dumps(
            {
                "rounds": rounds,
                "approved": 2 * rounds,
                "saved": rounds,
                "refused": dict(refused),
                "retained": retained,
                "turns": 0,
            },
            sort_keys=True,
        )
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--worker", type=Path, default=app.local.WORKER)
    parser.add_argument("--rounds", type=int, default=48)
    options = parser.parse_args()
    if not 1 <= options.rounds <= 500:
        parser.error("Choose 1 to 500 rounds")
    app.local.WORKER = options.worker.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="formation-controls-race-") as base:
        run(Path(base), options.rounds)
