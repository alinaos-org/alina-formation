"""Exercise matched local advice with two loopback models and no native clients."""

import json
import os
import sqlite3
import tempfile
from pathlib import Path

import check_local as local

MODELS = [local.MODEL, local.SECOND]


def setup(home, server):
    server.multi = True
    for client in ("codex", "claude", "agy"):
        f = home / client
        f.write_text(
            "#!/usr/bin/env python3\nfrom pathlib import Path\nPath(__file__).with_name('unexpected').touch()\nraise SystemExit(1)\n"
        )
        f.chmod(0o700)
    data = home / "profile/DATA"
    env = dict(
        os.environ,
        HOME=str(home),
        XDG_DATA_HOME=str(data),
        PATH=str(home) + ":" + os.environ["PATH"],
    )
    path = data / "formation/chats.sqlite3"
    local.call(env, op="history", id=None)
    with sqlite3.connect(path) as db:
        db.execute("UPDATE projects SET name='Synthetic lab'")
    return env, path


def seed(env, path, order, *, demo_project=None, reverse_after=None):
    def pair(i, reverse, chat=None):
        models = MODELS[::-1] if reverse else MODELS
        turn = local.call(
            env,
            op="compare",
            project=demo_project or 1,
            id=chat,
            models=models,
            prompt=(
                f"Write a Python parser for example {i + 1}."
                if demo_project
                else f"Implement a Python importer for sample {i} in a PRIVATE lab."
            ),
        )[-1]
        with sqlite3.connect(path) as db:
            for row in turn["turns"][-2:]:
                assert row["state"] == "complete"
                fast = (models[row["lane"]] == MODELS[0]) != (
                    reverse_after is not None and i >= reverse_after
                )
                db.execute(
                    "UPDATE turn_metrics SET elapsed_ms=?,preference=?,revision=1 WHERE turn=?",
                    (
                        425 if fast else 1920,
                        "missed" if fast else "useful",
                        row["id"],
                    ),
                )
        return turn["id"]

    for i, reverse in enumerate(order):
        pair(i, reverse)
    if demo_project:
        return
    # Repeated question in a separate chat, plus a follow-up with prior context.
    chat = pair(0, order[0])
    pair(500, order[0], chat)
    local.call(
        env,
        op="send",
        project=1,
        id=chat,
        model=MODELS[0],
        lane=0,
        prompt="Implement a private continuation in Python.",
    )


def exercise(home, server):
    env, path = setup(home, server)

    def set_sql(sql):
        with sqlite3.connect(path) as db:
            db.executescript(sql)

    def check(model=MODELS[0], task="code", project=1, available=True):
        before = len(server.seen)
        p = local.call(
            env,
            op="recommend_route",
            project=project,
            enabled=[True] * 3,
            task=task,
            mode="local_only",
            model=model,
        )[-1]["preview"]
        assert not (home / "unexpected").exists()
        assert all(
            url in ("/api/status", "/api/tags") for url, _ in server.seen[before:]
        )
        assert p["selected"] == ("ollama" if available else None) and "history" not in p
        assert p["remaining"] == [None] * 3 and "PRIVATE" not in json.dumps(p)
        return p.get("local_history", {}).get("comparisons", [])

    assert not check()
    seed(env, path, [False] * 7)
    r = check()[0]
    assert (
        r["paired"] == 7 and not r["quality"]["leader"] and not r["speed"]["leader"]
    ), r
    set_sql("UPDATE turns SET created=unixepoch()-91*86400;")
    seed(env, path, [False] * 12)
    r = check()[0]
    assert (
        r["paired"] == 12
        and r["quality"]["leader"] == "alternative"
        and not r["speed"]["leader"]
    )
    assert "column order" in r["speed"]["reason"]
    assert "12 and 0" in r["speed"]["reason"], r
    set_sql("UPDATE turns SET created=unixepoch()-91*86400;")
    seed(env, path, [False, True] * 6)
    r = check()[0]
    assert (
        r["paired"] == 12
        and r["quality"]["leader"] == "alternative"
        and r["speed"]["leader"] == "selected"
    ), r
    assert r["alternative"] == MODELS[1]
    set_sql("UPDATE turn_metrics SET elapsed_ms=1000")
    tie = check()[0]
    assert (
        not tie["speed"]["leader"]
        and "0/12, alternative 0/12" in tie["speed"]["reason"]
    ), tie
    set_sql("UPDATE turn_metrics SET elapsed_ms=NULL")
    assert "0 of 8" in check()[0]["speed"]["reason"]
    set_sql(
        "UPDATE turn_metrics SET elapsed_ms=CASE preference WHEN 'missed' THEN 425 ELSE 1920 END"
    )
    assert check() == [r]
    other = check(MODELS[1])[0]
    assert (
        other["quality"]["leader"] == "selected"
        and other["speed"]["leader"] == "alternative"
    )
    assert (
        not check(task="general")
        and not check(task="mixed")
        and not check(task="engineering")
    )
    print(
        "Two orders, paired ratings, timing margin, repeated questions, continuations, sparse history, task selection and cold start passed."
    )
    local.call(env, op="create_project", name="Blank")
    assert not check(project=2)
    local.call(env, op="select_project", id=1)
    assert check() == [r]
    server.kind = "digest"
    assert not check(available=False)
    assert not check(MODELS[1])
    server.kind = "normal"
    server.multi = False
    assert not check()
    server.multi = True
    assert check() == [r]
    set_sql(
        "UPDATE turn_metrics SET stopped=1 WHERE turn=(SELECT max(id)-4 FROM turns);"
    )
    # An older exact copy still exists, so the duplicate does not reduce n.
    assert check()[0]["paired"] == 12
    set_sql(
        "UPDATE turn_metrics SET stopped=1 WHERE turn=(SELECT max(id)-8 FROM turns);"
    )
    assert check()[0]["paired"] == 11
    set_sql(
        "UPDATE turn_metrics SET stopped=0; UPDATE turns SET state='interrupted' WHERE id IN (SELECT turn FROM turn_metrics WHERE preference='useful' ORDER BY turn DESC LIMIT 6)"
    )
    assert not check()[0]["quality"]["leader"]
    set_sql("""UPDATE turns SET state='complete',prompt='What is '||thread||' + 1?',
        answer=CAST(thread+CASE (SELECT preference FROM turn_metrics WHERE turn=turns.id) WHEN 'useful' THEN 0 ELSE 1 END AS TEXT)""")
    r = check()[0]
    assert not r["quality"]["leader"] and "disagree" in r["quality"]["reason"], r
    set_sql("UPDATE turn_metrics SET preference=NULL")
    assert check()[0]["quality"]["leader"] == "selected"
    set_sql(
        "UPDATE turn_metrics SET elapsed_ms=CASE WHEN elapsed_ms>1000 THEN 300 ELSE 1600 END"
    )
    assert not check()[0]["speed"]["leader"]
    set_sql("UPDATE turns SET created=unixepoch()-91*86400")
    assert not check()
    print(
        "Project isolation, digest change, disappearance, stops, interruptions, conflicting integer checks and 90-day expiry passed. No advice triggered a generation or subscription probe."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder:
        server = local.fixture()
        try:
            exercise(Path(folder), server)
        finally:
            server.shutdown()
            server.server_close()
