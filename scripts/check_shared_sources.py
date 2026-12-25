"""Check paired requests and conservative file removal in disposable profiles."""

import hashlib
import json
import os
import sqlite3
import subprocess
import tempfile
from pathlib import Path

import check_local as local
from check_scheduler import run


def profile(home):
    home.mkdir(mode=0o700, parents=True, exist_ok=True)
    return dict(os.environ, HOME=str(home), XDG_DATA_HOME=str(home))


def archive(env, flag, destination, ok=True):
    process = subprocess.run(
        [local.WORKER, flag, destination],
        env=env,
        capture_output=True,
        timeout=10,
        check=False,
    )
    assert (process.returncode == 0) == ok, process.stdout


def exercise(home, server):
    env = profile(home)
    path = home / "formation/chats.sqlite3"
    a = home / "alpha.txt"
    b = home / "bravo.txt"
    a.write_bytes("omitted one\r\nα\r\nβ\r\nomitted four\n".encode())
    b.write_text("top\n中選\nbottom")

    def call(op, ok=True, **options):
        return local.call(env, op=op, ok=ok, **options)[-1]

    sel = {
        "project": 1,
        "id": None,
        "model": local.MODEL,
        "second": local.SECOND,
        "prompt": "Rewrite the following release notes.",
        "path": str(a),
        "lines": [2, 3],
        "additional": [{"path": str(b), "lines": [2, 2]}],
    }

    def preview(ok=True, **changes):
        event = call("source", selection=sel | changes, ok=ok)
        if ok:
            assert (
                event["event"] == "snapshot"
                and {"additional": []} | event["selection"] == sel | changes
            ), event
            return event["snapshot"]

    def command(s, **changes):
        return {"op": "source", "selection": sel | changes, "proof": s["proof"]}

    def chats():
        return [body for name, body in server.seen if name == "/api/chat"]

    def hash_file(file):
        return hashlib.sha256(file.read_bytes()).hexdigest()

    def scope(reference):
        return {"source": {"reference": reference}}

    def plan(reference):
        return call("preview_cleanup", scope=scope(reference), project=1)["plan"]

    def apply(plan, ok=False, phrase=None):
        return call(
            "apply_cleanup",
            ok=ok,
            ticket=plan["ticket"],
            confirmation=phrase or f"DELETE {plan['chats']}",
        )

    def files(chat):
        return call("history", id=chat)["files"]

    call("history", id=None)
    bad = home / "too long.txt"
    bad.write_text("α" * 3250)
    for overrides in [
        {"second": local.MODEL},
        {"second": dict(local.SECOND, digest=local.MODEL["digest"])},
        {"additional": sel["additional"] * 4},
        {"additional": [{"path": str(b), "lines": [0, 1]}]},
        {"additional": [{"path": str(bad)}]},
        {"path": None, "lines": None},
        {"additional": [{"path": str(home / "missing")}]},
    ]:
        preview(False, **overrides)
    four = preview(additional=sel["additional"] * 3)
    assert len(four["additional"]) == 3
    stale = preview()
    before = b.read_bytes()
    b.write_bytes(before.replace(b"bottom", b"Bottom"))
    key = "two-lane-confirmed-001"
    run(env, command(stale), key, False)
    b.write_bytes(before)
    run(env, command(stale), key, False)
    snap = preview()
    cmd = command(snap)
    run(
        env,
        command(
            snap,
            path=str(b),
            lines=[2, 2],
            additional=[{"path": str(a), "lines": [2, 3]}],
        ),
        key,
        False,
    )
    run(env, command(snap, second=None), key, False)
    run(env, command(snap, additional=[]), key, False)
    local.call(env, **cmd, ok=False)
    assert server.seen == []
    assert snap["span"]["sha256"] == hash_file(a) and snap["additional"][0][
        "sha256"
    ] == hash_file(b)
    expected = (
        sel["prompt"] + "\n\nSelected text 1\nα\r\nβ\r\n\n\nSelected text 2\n中選\n"
    )
    for payload in [snap["payload"], snap["second_payload"]]:
        assert payload["messages"] == [{"role": "user", "content": expected}]
    server.multi = False
    run(env, cmd, key, False)
    server.multi = True
    with sqlite3.connect(path) as db:
        db.execute(
            "CREATE TRIGGER injected BEFORE INSERT ON source_spans WHEN NEW.turn>1 AND NEW.slot=1 BEGIN SELECT RAISE(ABORT,'stop'); END"
        )
    run(env, cmd, key, False)
    with sqlite3.connect(path) as db:
        db.execute("DROP TRIGGER injected")
        for table in [
            "turns",
            "threads",
            "turn_metrics",
            "source_spans",
            "local_outbox",
            "receipts",
        ]:
            assert db.execute(f"SELECT count(*) FROM {table}").fetchone()[0] == 0
    assert not chats()
    result = run(env, cmd, key)[-1]
    tid = result["id"]
    assert sorted(chats(), key=lambda c: c["model"]) == [
        snap["payload"],
        snap["second_payload"],
    ]
    assert len(result["files"]) == 2
    with sqlite3.connect(path) as db:
        assert (
            db.execute(
                "SELECT slot,first_line,last_line FROM source_spans ORDER BY id"
            ).fetchall()
            == [(0, 2, 3), (1, 2, 2)] * 2
        )
        for (body,) in db.execute("SELECT payload FROM local_outbox"):
            assert json.loads(body) in chats()
            assert b"omitted" not in body
        assert str(home) not in "\n".join(db.iterdump())
    a.unlink()
    assert (
        run(env, cmd, key)[0]["phases"] == ["complete", "complete"]
        and len(chats()) == 2
    )
    print(
        "Exact shared UTF-8 spans, two previews, drift, reordered inputs, context, four-range limit, unavailable second model, atomic failure and replay passed."
    )
    call("send", project=1, id=tid, lane=0, model=local.MODEL, prompt="Only left")
    preview(False, id=tid, second=None, path=None, lines=None, additional=[])
    nxt = {"id": tid, "path": str(b), "lines": [2, 2], "additional": []}
    preview(False, **(nxt | {"second": dict(local.SECOND, digest="e" * 64)}))
    follow = preview(**nxt)
    assert "Only left" in str(follow["payload"]) and "Only left" not in str(
        follow["second_payload"]
    )
    assert "Other world" in str(follow["second_payload"]) and "Other world" not in str(
        follow["payload"]
    )
    run(env, command(follow, **nxt), "two-lane-confirmed-002")
    assert all(c in chats()[-2:] for c in [follow["payload"], follow["second_payload"]])
    turn, second = [t["id"] for t in result["turns"]]
    branch = call("fork", id=tid, turn=turn)
    child = call("fork", id=branch["id"], turn=branch["turns"][0]["id"])
    external = call(
        "import_answer",
        id=tid,
        turn=turn,
        source={"provider": "claude", "answer": "Manual answer", "model": "Sample"},
    )
    review = call(
        "save_comparison",
        project=1,
        turns=[turn, second, external["turns"][1]["id"]],
        allow_different_prompts=False,
    )
    reference = next(f["id"] for f in files(child["id"]) if f["sha256"] == hash_file(b))
    assert plan(reference)["chats"] == 5
    for copy in [child, branch, external, review]:
        assert len(copy["files"]) == 2 and all(
            f["first_line"] is None for f in copy["files"]
        )
    call(
        "save_decision",
        id=review["id"],
        decision={
            "title": "Revisit",
            "conclusion": "Wait",
            "dissent": "Proceed",
            "revision": 0,
            "citations": [{"turn": review["turns"][0]["id"], "quote": "Hello"}],
        },
    )
    old = plan(reference)
    call("rate", project=1, id=tid, turn=turn, revision=0, preference="useful")
    apply(old)
    rated = plan(reference)
    assert rated["ratings"] == 1 and rated["decisions"] == 1
    call("delete", id=tid)
    apply(rated)
    assert plan(reference)["chats"] == 4
    assert all(f["chats"] == 4 for f in files(review["id"]))
    alt = {"path": str(b), "lines": [1, 1], "additional": []}
    single = preview(**alt)
    added = run(env, command(single, **alt), "two-lane-confirmed-003")[-1]
    assert len(added["files"]) == 1 and added["files"][0]["chats"] == 5
    other = call(
        "send",
        id=None,
        model=local.MODEL,
        project=1,
        prompt="Keep this unrelated chat.",
    )
    pending = command(preview(**alt), **alt)
    remove = plan(reference)
    assert remove["chats"] == 5 and remove["source_hash"] == hash_file(b)
    apply(remove, phrase="DELETE 4")
    call("create_project", name="Independent")
    cross = alt | {"project": 2}
    elsewhere = run(env, command(preview(**cross), **cross), "two-lane-confirmed-004")[
        -1
    ]
    assert elsewhere["files"][0]["chats"] == 1
    call("preview_cleanup", ok=False, project=2, scope=scope(reference))
    apply(remove)
    call("select_project", id=1)
    print(
        "Independent prior turns, nested branches, import, saved comparison, stale ratings and project-scoped file identity passed."
    )
    dest = home / "backup.sqlite3"
    archive(env, "--backup", dest)
    restore = profile(home / "restored")
    archive(restore, "--restore", dest)
    assert local.call(restore, op="history", id=review["id"])[-1]["files"] == files(
        review["id"]
    )
    count = len(server.seen)
    left = apply(remove, True)
    assert [h["id"] for h in left["threads"]] == [
        other["id"]
    ] and b.read_bytes() == before
    apply(remove)
    run(env, pending, "two-lane-confirmed-005", False)
    assert run(env, cmd, key)[0]["thread"] is None
    call("fork", False, id=branch["id"], turn=branch["turns"][0]["id"])
    assert len(server.seen) == count
    assert not any(r["cited"] for r in call("scores", project=1)["report"]["rows"])
    call("select_project", id=2)
    assert files(elsewhere["id"])[0]["sha256"] == hash_file(b)
    call("select_project", id=1)
    run(env, command(preview(**alt), **alt), "two-lane-confirmed-005")
    with sqlite3.connect(path) as db:
        assert not db.execute("PRAGMA foreign_key_check").fetchall()
        assert db.execute("PRAGMA integrity_check").fetchone()[0] == "ok"
    print(
        "Backup, linked deletion after parent removal, preserved original file and unrelated chats, stale sends, replay tombstone and explicit reattachment passed."
    )


def migration(home):
    env = profile(home)
    file = home / "legacy.txt"
    file.write_text("Legacy selection")
    sel = {
        "project": 1,
        "id": None,
        "path": str(file),
        "model": local.MODEL,
        "prompt": "Check",
    }
    snap = local.call(env, op="source", selection=sel)[-1]["snapshot"]
    cmd = {"op": "source", "selection": sel, "proof": snap["proof"]}
    first = run(env, cmd, "legacy-source-0001")[-1]
    second = local.call(env, op="fork", id=first["id"], turn=first["turns"][0]["id"])[
        -1
    ]
    third = local.call(env, op="fork", id=second["id"], turn=second["turns"][0]["id"])[
        -1
    ]
    # Recreate the actual old schema. Merely lowering user_version or dropping
    # a few newer columns leaves later migrations in place as the app evolves.
    fixture = home / "formation/chats.sqlite3"
    old = home / "version17"
    env = profile(old)
    path = old / "formation/chats.sqlite3"
    path.parent.mkdir(mode=0o700)
    path.touch(mode=0o600)
    with sqlite3.connect(path) as db:
        db.execute("PRAGMA foreign_keys=ON")
        for version in range(1, 18):
            db.executescript((local.ROOT / f"local/src/v{version}.sql").read_text())
        db.execute("ATTACH DATABASE ? AS fixture", (str(fixture),))
        for table in ("threads", "turns", "receipts", "local_outbox", "turn_metrics"):
            fields = ",".join(
                f'"{r[1]}"' for r in db.execute(f"PRAGMA main.table_info({table})")
            )
            db.execute(f"INSERT INTO main.{table} SELECT {fields} FROM fixture.{table}")
        assert db.execute("PRAGMA user_version").fetchone() == (17,)
        assert not db.execute("PRAGMA main.foreign_key_check").fetchall()
    f = local.call(env, op="history", id=third["id"])[-1]["files"]
    assert len(f) == 1 and f[0]["chats"] == 3 and f[0]["first_line"] is None
    assert run(env, cmd, "legacy-source-0001")[0]["phases"] == ["complete"]
    with sqlite3.connect(path) as db:
        db.execute("DELETE FROM source_spans WHERE turn IS NOT NULL")
    archive(env, "--backup", home / "broken.sqlite3", False)
    print(
        "Schema 17 recovery of linked file selections, v2 receipt stability and refusal to archive a broken primary reference passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        server = local.fixture()
        try:
            exercise(Path(tmp) / "fresh", server)
            migration(Path(tmp) / "migration")
        finally:
            server.shutdown()
            server.server_close()
