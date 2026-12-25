"""Prove semantic archive validation without any live client or personal database."""

import json
import shutil
import socket
import sqlite3
import subprocess
import tempfile
from contextlib import closing
from pathlib import Path

import check_live
import check_local as local
from check_scheduler import counts, run
from check_scores import scores

SENTINEL = "NOT_FOR_DIAGNOSTICS"


def cli(env, *args, ok=True):
    proc = subprocess.run(
        [local.WORKER, *args], capture_output=True, env=env, timeout=12, check=False
    )
    assert SENTINEL.encode() not in proc.stdout + proc.stderr
    assert not proc.stderr and (proc.returncode == 0) == ok, (args[0], proc.returncode)
    return proc.stdout


def support(env, ready):
    response = json.loads(cli(env, "--support"))
    assert response["database"] == ("ready" if ready else "failed_checks")
    assert (response.get("totals") is not None) == ready


def test(home, server):
    original = home / "initial"
    env = check_live.setup(original, original / "data")
    db = original / "data/formation/chats.sqlite3"
    local_only = {
        "mode": "local_only",
        "manual_task": False,
        "baseline": "ollama",
        "paired": 0,
        "used_history": False,
    }
    base = {
        "op": "send",
        "task": "code",
        "model": local.MODEL,
        "id": None,
        "lane": 0,
        "project": 1,
        "prompt": f"Implement a Rust iterator for {SENTINEL}.",
        "route": local_only,
    }
    a = run(env, base, "archive-observation-1")[-1]
    remote = check_live.REQUEST | {
        "codex": False,
        "claude": False,
        "task": "code",
        "prompt": base["prompt"],
        "route": local_only
        | {"mode": "quality", "used_history": True, "paired": 12, "baseline": "codex"},
    }
    b = run(env, remote, "archive-observation-2")[-1]
    answer = a["turns"][0]
    assert len(b["turns"]) == 2 and counts(db.parent) == [0, 0, 1]
    # Exercise restoration of a valid multi-byte citation before splitting its range.
    with closing(sqlite3.connect(db)) as c, c:
        c.execute("UPDATE turns SET answer=? WHERE id=?", ["éCHO world", answer["id"]])
    for chat in (a, b):
        local.call(
            env,
            op="rate",
            project=1,
            id=chat["id"],
            turn=chat["turns"][-1]["id"],
            preference="useful",
            revision=0,
        )
    decision = {
        "title": "Observe",
        "conclusion": "Keep the connection private.",
        "dissent": "",
        "revision": 0,
        "citations": [{"turn": answer["id"], "quote": "éCHO"}],
        "details": {
            "rationale": SENTINEL,
            "alternatives": "",
            "acceptance_evidence": "One test",
            "open_questions": "",
        },
    }
    saved = local.call(env, op="save_decision", id=a["id"], decision=decision)[-1][
        "decision"
    ]
    report = scores(env)
    assert (
        len(report["routes"]["recent"]) == 2
        and sum(r["cited"] for r in report["rows"]) == 1
    )
    support(env, True)
    before = len(server.seen)

    def fresh(folder):
        folder.mkdir(mode=0o700)
        return {"HOME": str(folder), "PATH": str(folder), "XDG_DATA_HOME": str(folder)}

    def path(e):
        return Path(e["HOME"]) / "formation/chats.sqlite3"

    snapshot = home / "archive.sqlite3"
    cli(env, "--backup", snapshot)
    restored = fresh(home / "restore")
    cli(restored, "--restore", snapshot)
    support(restored, True)
    assert scores(restored) == report
    assert local.call(restored, op="history", id=a["id"])[-1]["decision"] == saved
    for cmd, key in [
        (base, "archive-observation-1"),
        (remote, "archive-observation-2"),
    ]:
        assert run(restored, cmd, key)[-1]["event"] == "receipt"
    for chat in (a, b):
        local.call(restored, op="delete", id=chat["id"])
    assert not scores(restored)["rows"] and "routes" not in scores(restored)
    support(restored, True)
    with closing(sqlite3.connect(path(restored))) as c:
        for t in ("route_notes", "turn_metrics", "evidence", "decisions"):
            assert c.execute(f"SELECT count(*) FROM {t}").fetchone() == (0,)
    assert scores(env) == report and len(server.seen) == before
    print(
        "Confirmed local and subscription fixtures, two ratings, decision fields and UTF-8 evidence survived restore. No replay or residual contributions after deletion."
    )
    invalid = [
        "DROP TABLE route_notes",
        "DROP INDEX role_decision_origins",
        "CREATE TABLE extra_fixture(ignored TEXT)",
        "DROP TRIGGER changed_rating; CREATE TRIGGER changed_rating AFTER UPDATE ON turn_metrics BEGIN SELECT 1; END;",
        "DROP VIEW rating_position; CREATE VIEW rating_position AS SELECT 1 AS turn, 1 AS latest",
        "DROP INDEX role_decision_origins; CREATE INDEX role_decision_origins ON role_decisions(thread)",
        "DROP TRIGGER changed_rating",
        "DROP VIEW rating_position",
        "UPDATE turn_metrics SET rated_after_chat=NULL WHERE preference IS NOT NULL",
        "UPDATE turn_metrics SET rated_after_chat=1 WHERE preference IS NOT NULL",
        "UPDATE turn_metrics SET task='unknown'",
        f"UPDATE route_notes SET note='{SENTINEL}'",
        "UPDATE route_notes SET note=replace(note,'local_only','balanced')",
        "UPDATE turn_metrics SET retry=1 WHERE turn IN (SELECT turn FROM route_notes)",
        f"UPDATE decisions SET decision_details='{SENTINEL}'",
        "UPDATE decisions SET decision_details=replace(decision_details,'One test','"
        + "x" * 2001
        + "')",
        "UPDATE evidence SET start_byte=1",
        "UPDATE evidence SET end_byte=1",
        "UPDATE evidence SET end_byte=512",
        "UPDATE evidence SET position=4",
        "UPDATE evidence SET turn=(SELECT max(id) FROM turns)",
        "DELETE FROM evidence",
    ]
    for i, sql in enumerate(invalid):
        bad = fresh(home / f"fixture-{i}")
        badfile = path(bad)
        badfile.parent.mkdir(mode=0o700)
        shutil.copy(snapshot, badfile)
        with closing(sqlite3.connect(badfile)) as c, c:
            c.executescript(sql)
            assert c.execute("PRAGMA integrity_check").fetchone() == ("ok",)
            assert not c.execute("PRAGMA foreign_key_check").fetchall()
        support(bad, False)
        dest = home / f"denied-{i}.sqlite3"
        cli(bad, "--backup", dest, ok=False)
        target = fresh(home / f"target-{i}")
        cli(target, "--restore", badfile, ok=False)
        assert not dest.exists() and not path(target).exists()
        assert not list(path(target).parent.glob(".formation-*"))
        assert not list(home.glob(".formation-*"))
    assert scores(env) == report and len(server.seen) == before
    print(
        len(invalid),
        "semantically invalid databases caught in diagnostics, backup and restore, no publication, content leaks or extra prompts.",
    )


if __name__ == "__main__":
    if not __debug__ or [n for _, n in socket.if_nameindex()] != ["lo"]:
        raise SystemExit("Use loopback only.")
    with tempfile.TemporaryDirectory() as d:
        fixture = local.fixture()
        try:
            test(Path(d), fixture)
        finally:
            fixture.release.set()
            fixture.shutdown()
            fixture.server_close()
