"""Check read-only, forward-only history review in isolated synthetic profiles."""

import itertools
import json
import os
import sqlite3
import tempfile
from pathlib import Path

import check_local as local
import check_local_history as pairs
import score_demo
from check_scheduler import counts


def replay(env, project=1):
    return local.call(env, op="replay_history", project=project)[-1]["report"]


def four_way(home, server):
    env, path = score_demo.seed(home)
    before = len(server.seen)
    report = replay(env)
    assert report["chats"] == 48 and not report["truncated"]
    assert not report["cold_groups"] and len(report["rows"]) == 24
    assert report == replay(env)
    data = json.dumps(report)
    assert all(
        word not in data for word in ("editor", "Synthetic", "fixture", "prompt")
    )
    origins = [o for o, _, _ in score_demo.MODELS]
    for topic in ("research", "writing", "code", "math"):
        found = [r for r in report["rows"] if r["task"] == topic]
        assert {tuple(m[0] for m in row["models"]) for row in found} == set(
            itertools.combinations(origins, 2)
        )
        for row in found:
            assert 11 <= row["matched"] <= 12
            assert row["opportunities"] == row["matched"] - 8
            for mode in ("quality", "speed"):
                tally = row[mode]
                total = sum(tally["suggested"])
                assert total <= row["opportunities"]
                assert tally["completed"] + tally["missed_completion"] <= total
                for field in ("checks", "ratings", "timing"):
                    metric = tally[field]
                    assert (
                        sum(metric[k] for k in ("wins", "ties", "losses"))
                        <= tally["completed"]
                    )
                    assert bool(metric["losses"]) == bool(metric["last_loss"])
    # Known changes in the model version must split the available history.
    with sqlite3.connect(path) as db:
        db.execute(
            "UPDATE live_routes SET model='other' WHERE origin='codex' AND thread<=24"
        )
    changed = replay(env)
    assert len(changed["rows"]) == 12 and changed["cold_groups"] == 24
    assert all(m[0] != "codex" for row in changed["rows"] for m in row["models"])
    assert len(server.seen) == before and counts(path.parent) == [0, 0, 0]
    print(
        "All six column pairs, four tasks, missing outcomes, model changes, reproducible totals and no prompts or probes passed."
    )


def local_only(home, server):
    env, path = pairs.setup(home, server)

    def edit(sql):
        with sqlite3.connect(path) as db:
            db.executescript(sql)

    def row():
        result = replay(env)
        assert len(result["rows"]) == 1, result
        return result["rows"][0]

    assert not replay(env)["rows"]
    # Includes a duplicate prompt, a private turn and a follow-up to both lanes.
    pairs.seed(env, path, [False, True] * 4)
    cold = replay(env)
    assert cold["chats"] == 9 and cold["cold_groups"] == 1 and not cold["rows"]
    pairs.seed(env, path, [False], demo_project=1)
    before = len(server.seen)
    original = row()
    assert original["matched"] == 9 and original["opportunities"] == 1
    assert original["task"] == "code" and "PRIVATE" not in json.dumps(original)
    assert original["quality"]["suggested"] == [0, 1]
    assert original["speed"]["suggested"] == [1, 0]
    assert original["quality"]["ratings"]["wins"] == 1
    assert original["speed"]["timing"]["wins"] == 1
    # Neither a change of rating nor a change of elapsed time can affect
    # which side was predicted for this held-out example.
    edit("""UPDATE turn_metrics SET elapsed_ms=3000-elapsed_ms,
        preference=CASE preference WHEN 'useful' THEN 'missed' ELSE 'useful' END
        WHERE turn IN (SELECT id FROM turns WHERE thread=10);""")
    reversed_result = row()
    for mode, metric in (("quality", "ratings"), ("speed", "timing")):
        assert reversed_result[mode]["suggested"] == original[mode]["suggested"]
        assert reversed_result[mode][metric]["losses"] == 1
        assert reversed_result[mode][metric]["last_loss"] == 10
    edit("""UPDATE turn_metrics SET preference=NULL,elapsed_ms=1000
        WHERE turn IN (SELECT id FROM turns WHERE thread=10);""")
    assert row()["speed"]["timing"]["ties"] == 1
    assert row()["quality"]["ratings"]["ties"] == 0
    edit("UPDATE turns SET state='interrupted' WHERE thread=10 AND lane=0;")
    interrupted = row()["speed"]
    assert interrupted["completed"] == 0 and interrupted["latest_missed"] == 10
    assert interrupted["missed_completion"] == 1 and interrupted["timing"]["ties"] == 0
    edit(
        "UPDATE turn_metrics SET stopped=1 WHERE turn IN (SELECT id FROM turns WHERE thread=10 AND lane=0);"
    )
    assert not replay(env)["rows"]
    edit("UPDATE turn_metrics SET stopped=0; UPDATE turns SET state='complete';")
    edit(
        "UPDATE turn_metrics SET task='mixed' WHERE turn IN (SELECT id FROM turns WHERE thread=10);"
    )
    assert not replay(env)["rows"]
    edit("UPDATE turn_metrics SET task='code';")
    local.call(env, op="create_project", name="Unrelated")
    assert not replay(env, 2)["rows"]
    local.call(env, op="replay_history", project=1, ok=False)
    local.call(env, op="select_project", id=1)
    assert row()["quality"]["suggested"] == [0, 1]
    plan = local.call(env, op="preview_cleanup", project=1, scope="ratings")[-1]["plan"]
    local.call(
        env,
        op="apply_cleanup",
        ticket=plan["ticket"],
        confirmation=f"CLEAR {plan['ratings']}",
    )
    assert row()["quality"]["suggested"] == [0, 0]
    assert row()["speed"]["suggested"] == [1, 0]
    # Keep the duplicate at thread 9 and confirm exact checks are independent.
    edit("""UPDATE turn_metrics SET task='math';
        UPDATE turns SET prompt='What is '||CASE thread WHEN 9 THEN 1 ELSE thread END||' + 1?',
          answer=CAST(CASE thread WHEN 9 THEN 1 ELSE thread END+
            CASE WHEN lane=CASE WHEN thread IN (2,4,6,8,10) THEN 0 ELSE 1 END
                 THEN 1 ELSE 0 END AS TEXT);""")
    checked = row()
    assert (
        checked["quality"]["suggested"] == [0, 1]
        and checked["quality"]["checks"]["last_loss"] == 10
    ), checked
    assert checked["speed"]["suggested"] == [0, 0]
    edit("UPDATE threads SET created=unixepoch()-91*86400 WHERE id=2;")
    assert not replay(env)["rows"]
    edit("UPDATE threads SET created=unixepoch() WHERE id=2;")
    local.call(env, op="delete", id=10)
    assert not replay(env)["rows"]
    assert len(server.seen) == before and not (home / "unexpected").exists()
    print(
        "Cold start, duplicate and private turns, unseen reversals, missing labels, ties, interruption, explicit stop, task and project isolation, cleanup, exact checks, expiry and deletion passed."
    )


def order(home, server):
    env, path = pairs.setup(home, server)
    pairs.seed(env, path, [False] * 9, demo_project=1)
    r = replay(env)["rows"][0]
    assert r["speed"]["suggested"] == [0, 0] and r["quality"]["suggested"] == [0, 1]
    with sqlite3.connect(path) as db:
        db.execute("UPDATE threads SET second_digest=digest WHERE id=9")
    assert not replay(env)["rows"]
    print("Order guard and local digest isolation passed.")


def chronology(home, server):
    """Rebuild v19 without new columns. All conversations share a timestamp."""
    env = dict(os.environ, HOME=str(home), XDG_DATA_HOME=str(home))
    path = home / "formation/chats.sqlite3"
    path.parent.mkdir(mode=0o700)
    before = len(server.seen)

    def insert(db, n):
        left, right = score_demo.MODELS[:2]
        db.execute(
            "INSERT INTO threads(id,title,model,digest,created) VALUES(?,'Synthetic',?,?,unixepoch()-3600)",
            (n, *left[1:]),
        )
        for lane, (origin, model, digest) in enumerate([left, right]):
            t = (n - 1) * 2 + lane + 1
            db.execute(
                "INSERT INTO turns(id,thread,prompt,answer,state) VALUES(?,?,?,'Example','complete')",
                (t, n, f"Implement a Rust queue for {n} readers."),
            )
            db.execute(
                "INSERT INTO live_routes(thread,position,turn,origin,model,digest,series,dispatch) VALUES(?,?,?,?,?,?,?,'started')",
                (n, lane, t, origin, model, digest, n),
            )
            db.execute(
                "INSERT INTO turn_metrics(turn,task,preference,elapsed_ms,revision) VALUES(?,'code',?,?,1)",
                (t, "missed" if lane else "useful", 1000 if lane else 200),
            )
        db.execute(
            "UPDATE threads SET created=(SELECT created FROM threads WHERE id=1)"
        )

    with sqlite3.connect(path) as db:
        db.execute("PRAGMA foreign_keys=ON")
        for version in range(1, 20):
            db.executescript((local.ROOT / f"local/src/v{version}.sql").read_text())
        for chat in range(1, 11):
            insert(db, chat)
    path.chmod(0o600)

    def row():
        return replay(env)["rows"][0]

    r = row()
    assert r["opportunities"] == 2 and r["withheld"] == 2, r
    assert r["quality"]["suggested"] == [0, 0] and r["speed"]["suggested"] == [2, 0], r
    with sqlite3.connect(path) as db:
        assert db.execute(
            "SELECT DISTINCT rated_after_chat FROM turn_metrics"
        ).fetchall() == [(10,)]
        insert(db, 11)
    r = row()
    assert r["withheld"] == 2 and r["quality"]["suggested"] == [1, 0], r
    assert r["quality"]["ratings"]["wins"] == 1
    for i in range(1, 7):
        update = {"op": "rate", "project": 1, "id": i, "turn": 2 * i - 1}
        local.call(env, **update, revision=1, preference="clear")
        local.call(env, **update, revision=2, preference="useful")
        local.call(env, **update, revision=2, preference="missed", ok=False)
    r = row()
    assert r["withheld"] == 3 and r["quality"]["suggested"] == [0, 0], r
    assert r["speed"]["suggested"] == [3, 0], r
    with sqlite3.connect(path) as db:
        assert db.execute(
            "SELECT count(*) FROM turn_metrics WHERE rated_after_chat=11"
        ).fetchone() == (8,)
        insert(db, 12)
    r = row()
    assert r["withheld"] == 3 and r["quality"]["suggested"] == [1, 0], r
    assert r["quality"]["ratings"]["wins"] == 1
    local.call(
        env, op="rate", project=1, id=12, turn=23, revision=1, preference="clear"
    )
    r = row()
    assert r["quality"]["suggested"] == [1, 0] and not r["quality"]["ratings"]["wins"]
    with sqlite3.connect(path) as db:
        assert db.execute(
            "SELECT preference,rated_after_chat FROM turn_metrics WHERE turn=23"
        ).fetchone() == (None, None)
    assert len(server.seen) == before
    print(
        "Schema 19 rating upgrade, equal timestamps, later edits, future use, stale updates and erasure passed."
    )


if __name__ == "__main__":
    server = local.fixture()
    try:
        for check in (chronology, four_way, local_only, order):
            with tempfile.TemporaryDirectory() as folder:
                check(Path(folder), server)
    finally:
        server.shutdown()
        server.server_close()
