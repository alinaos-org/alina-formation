"""Exercise the packaged worker using a disposable profile and loopback fixture."""

import json
import os
import sqlite3
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory
from time import monotonic

import check_local as local


def run(home, server):
    env = dict(os.environ, XDG_DATA_HOME=str(home), HOME=str(home))
    db_path = home / "formation/chats.sqlite3"

    def message(key, cmd):
        return (json.dumps({"v": 2, "request_id": key, "command": cmd}) + "\n").encode()

    def call(key, cmd, ok=True, profile=env):
        proc = subprocess.run(
            [local.WORKER],
            check=False,
            input=message(key, cmd),
            env=profile,
            capture_output=True,
            timeout=8,
        )
        result = json.loads(proc.stdout.splitlines()[-1])
        assert (proc.returncode == 0) == ok and (result["event"] == "error") != ok, (
            result
        )
        return result

    def archive(flag, path, profile=env, ok=True):
        proc = subprocess.run(
            [local.WORKER, flag, path],
            check=False,
            env=profile,
            capture_output=True,
            timeout=8,
        )
        assert (proc.returncode == 0) == ok, proc.stdout

    def history():
        return local.call(env, op="history", id=None)[-1]

    src = home / "sample.txt"
    original = "never send\r\nchosen λ\r\nomit this"
    src.write_bytes(original.encode())
    selection = {
        "project": 1,
        "id": None,
        "model": local.MODEL,
        "prompt": "Summarize",
        "path": str(src),
        "lines": [2, 2],
    }

    def preview(ok=True, **overrides):
        return local.call(
            env, op="source", selection={**selection, **overrides}, ok=ok
        )[-1]

    private = home / "formation" / "codex"
    history()
    private.mkdir(mode=0o700)
    (private / "test.txt").write_text("synthetic private profile")
    preview(False, path=str(private / "test.txt"), lines=None)
    alias = home / "directory"
    alias.symlink_to(private, target_is_directory=True)
    preview(False, path=str(alias / "test.txt"), lines=None)
    preview(False, lines=[0, 1])
    preview(False, lines=[2, 9])
    preview(False, path=None)
    preview(False, project=2)
    preview(False, model=dict(local.MODEL, origin="remote"))
    link = home / "alias"
    link.symlink_to(src)
    preview(False, path=str(link))
    for data in [b"\xff\nvalid\n", b"x\n\0", b"x" * (1024 * 1024 + 1)]:
        src.write_bytes(data)
        preview(False)
    src.write_bytes(original.encode())
    snap = preview()["snapshot"]
    assert snap["span"]["omitted"] == len("never send\r\nomit this")
    assert snap["payload"]["messages"] == [
        {"role": "user", "content": "Summarize\n\nSelected text\nchosen λ\r\n"}
    ]

    def approved(snap):
        return {"op": "source", "selection": selection, "proof": snap["proof"]}

    key = "test-000000000001"
    replacement = home / "replacement"
    replacement.write_bytes(original.encode())
    replacement.replace(src)
    call(key, approved(snap), False)
    snap = preview()["snapshot"]
    src.write_bytes(original.replace("omit", "OMIT").encode())
    call(key, approved(snap), False)
    snap = preview()["snapshot"]
    cmd = approved(snap)
    call(key, {**cmd, "selection": dict(selection, prompt="changed")}, False)
    local.call(env, ok=False, **cmd)
    assert not server.seen
    result = call(key, cmd)
    tid = result["id"]
    assert [body for path, body in server.seen if path == "/api/chat"] == [
        snap["payload"]
    ]
    before = len(server.seen)
    src.unlink()
    assert call(key, cmd)["phases"] == ["complete"]
    call(key, dict(cmd, proof="0" * 64), False)
    assert len(server.seen) == before
    with sqlite3.connect(db_path) as db:
        blob, sha = db.execute(
            "SELECT payload,source_hash FROM local_outbox"
        ).fetchone()
        assert json.loads(blob) == snap["payload"] and sha == snap["span"]["sha256"]
        assert b"OMIT" not in blob and str(src).encode() not in blob
    selection.update(path=None, lines=None, id=tid)
    stale = preview()["snapshot"]
    send = {
        "op": "send",
        "project": 1,
        "id": tid,
        "model": local.MODEL,
        "prompt": "Follow up",
    }
    call("test-000000000002", send)
    before = len(server.seen)
    call("test-000000000003", approved(stale), False)
    assert len(server.seen) == before
    print(
        "Verified exact UTF-8 span, stale selection, replacement, route, replay and staged bytes."
    )

    with sqlite3.connect(db_path) as db:
        db.execute(
            """CREATE TRIGGER inject BEFORE INSERT ON local_outbox BEGIN SELECT RAISE(ABORT,'rollback'); END"""
        )
    key = "test-000000000004"
    count = len(history()["threads"])
    call(key, dict(send, id=None), False)
    assert len(history()["threads"]) == count
    with sqlite3.connect(db_path) as db:
        assert not db.execute(
            "SELECT 1 FROM receipts WHERE request_id=?", (key,)
        ).fetchall()
        db.execute("DROP TRIGGER inject")
    # The first stdout write follows the atomic commit but precedes dispatch.
    read_fd, write_fd = os.pipe()
    os.close(read_fd)
    with os.fdopen(write_fd, "wb") as broken:
        proc = subprocess.run(
            [local.WORKER],
            check=False,
            env=env,
            input=message(key, send),
            stdout=broken,
            timeout=5,
        )
    assert proc.returncode != 0
    receipt = call(key, send)
    assert receipt["phases"] == ["unsent"]
    turn = local.call(env, op="history", id=receipt["thread"])[-1]["turns"][-1]
    assert "No prompt sent" in turn["problem"]
    # Kill after the destination has accepted the POST but before a first delta.
    server.kind = "before_first"
    key = "test-uncertain-0001"
    with subprocess.Popen(
        [local.WORKER], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE
    ) as child:
        child.stdin.write(message(key, send))
        child.stdin.flush()
        assert server.received.wait(5)
        child.kill()
        child.wait(timeout=5)
    before = len(server.seen)
    receipt = call(key, send)
    assert receipt["phases"] == ["uncertain"]
    turn = local.call(env, op="history", id=receipt["thread"])[-1]["turns"][-1]
    assert not turn["answer"] and "Delivery uncertain" in turn["problem"]
    assert len(server.seen) == before
    server.kind = "hold"
    for stop in (False, True):
        key = "test-00000000000" + str(5 + stop)
        with subprocess.Popen(
            [local.WORKER], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE
        ) as worker:
            worker.stdin.write(message(key, send))
            worker.stdin.flush()
            assert json.loads(worker.stdout.readline())["event"] == "started"
            assert json.loads(worker.stdout.readline())["event"] == "delta"
            local.call(env, op="history", id=None, ok=False)
            archive("--backup", home / "busy", ok=False)
            if stop:
                start = monotonic()
                worker.stdin.write(b'{"stop":0}\n')
                worker.stdin.flush()
                out, _ = worker.communicate(timeout=5)
                assert b"interrupted" in out and worker.returncode == 0
                print(
                    f"Single lane stop to process exit {(monotonic() - start) * 1000:.1f} ms"
                )
            else:
                worker.kill()
                worker.wait(timeout=5)
        before = len(server.seen)
        receipt = call(key, send)
        assert receipt["phases"] == ["uncertain"]
        turns = local.call(env, op="history", id=receipt["thread"])[-1]["turns"]
        assert turns[-1]["answer"] and "Delivery uncertain" in turns[-1]["problem"]
        assert len(server.seen) == before
    server.release.set()
    server.kind = "normal"
    snap = preview()["snapshot"]
    assert len(snap["excluded"]) == 4 and len(snap["payload"]["messages"]) == 5
    print(
        "Rollback, queued, started, partial, stop, restart and writer exclusion passed."
    )

    saved = home / "saved.db"
    archive("--backup", saved)
    assert saved.stat().st_mode & 0o777 == 0o600
    archive("--backup", saved, ok=False)
    archive("--restore", saved, ok=False)
    new = dict(env, XDG_DATA_HOME=str(home / "restored"))
    archive("--restore", saved, new)
    assert local.call(new, op="history", id=tid) == local.call(
        env, op="history", id=tid
    )
    assert call(key, send, profile=new)["phases"] == ["uncertain"]
    old = home / "legacy.db"
    with sqlite3.connect(old) as db:
        db.executescript((local.ROOT / "local/src/v1.sql").read_text())
        db.execute(
            "INSERT INTO threads(title,model,digest) VALUES('legacy','model','digest')"
        )
        db.execute(
            "INSERT INTO turns(thread,prompt,answer,state) VALUES(1,'q','part','streaming')"
        )
    legacy = dict(env, XDG_DATA_HOME=str(home / "migrate"))
    archive("--restore", old, legacy)
    assert (
        local.call(legacy, op="history", id=1)[-1]["turns"][0]["state"] == "interrupted"
    )
    with sqlite3.connect(old) as db:
        assert db.execute("PRAGMA user_version").fetchone() == (1,)
        db.execute("PRAGMA user_version=99")
    bad = dict(env, XDG_DATA_HOME=str(home / "bad"))
    archive("--restore", old, bad, False)
    archive("--restore", Path(__file__), bad, False)
    assert not (home / "bad/formation/chats.sqlite3").exists()
    local.call(env, op="delete", id=tid)
    assert call(key, send)["thread"] is None
    with sqlite3.connect(db_path) as db:
        assert db.execute("SELECT count(*) FROM local_outbox").fetchone() == (0,)
    print(
        "Private backup, restore, old migration, corrupt/future refusal and deletion passed."
    )


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        server = local.fixture()
        try:
            run(Path(tmp), server)
        finally:
            server.release.set()
            server.shutdown()
