"""Reconstruct each pair prefix independently of the worker's online replay."""

import math
import socket
import sqlite3
import tempfile
from contextlib import closing
from pathlib import Path

import check_local as local
import check_local_history as pairs
from check_replay import replay


def seed(home, server):
    env, path = pairs.setup(home, server)
    pairs.seed(env, path, [False, True] * 24, demo_project=1, reverse_after=24)
    return env, path


def winner(observed):
    # Wilson score lower bound, inverted for a strict whole-percent floor > 50.
    n = len(observed)
    for i in (0, 1):
        k = observed.count(i)
        if n >= 6 and k >= n * 0.51 + 1.96 * math.sqrt(n * 0.51 * 0.49):
            return i
    return None


def entries(path):
    with closing(sqlite3.connect(path)) as db:
        rows = db.execute("""select h.id,t.prompt,t.lane,m.preference,m.elapsed_ms,m.rated_after_chat
            from threads h join turns t on t.thread=h.id join turn_metrics m on t.id=m.turn
            order by h.id,case when t.lane=0 then h.model else h.second_model end""").fetchall()
    for a, b in zip(rows[::2], rows[1::2], strict=True):
        assert a[:2] == b[:2] and {a[3], b[3]} == {"useful", "missed"}
        assert {a[4], b[4]} == {425, 1920}
        yield a[0], a[1], a[2], int(b[3] == "useful"), int(b[4] < a[4]), max(a[5], b[5])


def verify(env, path):
    cases = list(entries(path))
    (row,) = replay(env)["rows"]
    assert row["models"] == [["ollama", m] for m in pairs.MODELS]
    baseline = {}
    for limit in (0, 16, 32):
        scores = (
            row if not limit else next(w for w in row["windows"] if w["limit"] == limit)
        )
        # Rebuild from the raw prefix for each individual prediction.
        predictions = {"quality": [], "speed": []}
        withheld = 0
        for i, (chat, key, _, quality, speed, _) in enumerate(cases):
            earlier = {r[1]: r for r in cases[:i]}
            if key in earlier or len(earlier) < 8:
                continue
            history = sorted(earlier.values())[-limit:]
            prior = [r[3] for r in history if r[5] < chat]
            withheld += len(prior) != len(history)
            timed = [r[4] for r in history]
            order = [r[2] for r in history]
            predictions["quality"].append((winner(prior), quality, chat))
            predictions["speed"].append(
                (
                    winner(timed) if min(order.count(k) for k in (0, 1)) >= 2 else None,
                    speed,
                    chat,
                )
            )
        assert scores["withheld"] == withheld
        for key, decisions in predictions.items():
            assert len(decisions) == row["opportunities"]
            got = scores[key]
            picks = [d[0] for d in decisions]
            assert got["suggested"] == [picks.count(i) for i in (0, 1)]
            observed = got["ratings" if key == "quality" else "timing"]
            losses = [
                chat
                for predicted, actual, chat in decisions
                if predicted is not None and predicted != actual
            ]
            assert observed["wins"] == sum(p == a for p, a, _ in decisions)
            assert observed["losses"] == len(losses)
            assert observed["last_loss"] == max(losses, default=None)
            if limit:
                assert scores[key + "_changed"] == sum(
                    a != b for a, b in zip(picks, baseline[key], strict=True)
                )
            else:
                baseline[key] = picks
    return row


def exercise(home, server):
    env, path = seed(home, server)
    before = len(server.seen)
    initial = verify(env, path)
    assert initial["matched"] == 48 and initial["opportunities"] == 40
    assert initial["withheld"] == 0
    for w in [initial, *initial["windows"]]:
        print(
            w.get("limit", "all"),
            "earlier",
            w["quality"]["suggested"],
            w["quality"]["ratings"],
            w.get("quality_changed", 0),
            "changed",
        )
    with closing(sqlite3.connect(path)) as db, db:
        db.execute(
            "UPDATE turns SET prompt=(SELECT prompt FROM turns WHERE thread=1 LIMIT 1) WHERE thread=34"
        )
        db.execute("UPDATE turns SET created=unixepoch()-100")
    duplicate = verify(env, path)
    assert duplicate["matched"] == 47 and duplicate["opportunities"] == 39
    with closing(sqlite3.connect(path)) as db, db:
        for value in ("NULL", "'useful'"):
            db.execute(f"""UPDATE turn_metrics SET preference={value} WHERE turn IN
                (SELECT id FROM turns WHERE thread=10 AND lane=0)""")
    later = verify(env, path)
    assert later["withheld"] == 37
    assert [r["withheld"] for r in later["windows"]] == [16, 31]
    # Deletion must invalidate both full and capped calculations.
    local.call(env, op="delete", id=48)
    verify(env, path)
    assert len(server.seen) == before and not (home / "unexpected").exists()
    print(
        "Independent prefix rebuild matched every horizon, both priorities, duplicate replacement, late feedback, timestamp ties and deletion. No inference during replay."
    )


if __name__ == "__main__":
    if not __debug__ or [n for _, n in socket.if_nameindex()] != ["lo"]:
        raise SystemExit("Run offline in a private namespace.")
    with tempfile.TemporaryDirectory() as tmp:
        server = local.fixture()
        try:
            exercise(Path(tmp), server)
        finally:
            server.shutdown()
            server.server_close()
