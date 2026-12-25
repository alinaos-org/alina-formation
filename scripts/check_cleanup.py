"""Only disposable profiles. No provider processes outside the synthetic fixtures."""

import sqlite3
import subprocess
import tempfile
from pathlib import Path

import check_live
import check_local as local
from check_scheduler import counts, policy, run
from score_demo import seed


def exercise(home, server):
    env, path = seed(home)
    root = path.parent

    def call(op, ok=True, **options):
        return local.call(env, op=op, ok=ok, **options)[-1]

    def plan(scope, project=1):
        return call("preview_cleanup", project=project, scope=scope)["plan"]

    def apply(p, phrase, ok, **replace):
        return local.call(
            env,
            op="apply_cleanup",
            ticket=p["ticket"] | replace,
            confirmation=phrase,
            ok=ok,
        )

    initial = plan("ratings")
    assert initial["ratings"] == 150
    key = f"CLEAR {initial['ratings']}"
    assert plan("older365")["chats"] == 0
    apply(initial, "clear", False)
    apply(initial, key, False, scope="all_history")
    apply(initial, key, False, issued=0)
    apply(initial, key, False, issued=initial["ticket"]["issued"] + 600)
    apply(initial, key, False, proof="x")
    assert call("scores", project=1)["report"]["rows"][0]["useful"]["total"] > 0
    call("create_project", name="Other")
    apply(initial, key, False)
    call("preview_cleanup", project=1, scope="ratings", ok=False)
    assert plan("all_history", 2)["chats"] == 0
    call("select_project", id=1)
    call("rate", project=1, id=48, turn=190, revision=1, preference="useful")
    apply(initial, key, False)
    cleared = apply(plan("ratings"), key, True)
    assert cleared[0]["count"] == 150 and cleared[-1]["event"] == "history"
    call("rate", project=1, id=48, turn=190, revision=2, preference="useful", ok=False)
    assert all(
        row["useful"]["total"] == 0
        for row in call("scores", project=1)["report"]["rows"]
    )
    assert len(call("history", id=None)["threads"]) == 48
    print(
        "Wrong text, changed scope, expiry, stale revision, different project and clearing ratings without deleting answers passed."
    )

    aged = plan("older30")
    assert 0 < aged["chats"] < 32 and aged["decisions"] == 0
    with sqlite3.connect(path) as db:
        ids = [r[0] for r in db.execute("SELECT thread FROM decisions")]
        db.execute("UPDATE threads SET title='PRIVATE changed title' WHERE id=2")
    apply(aged, f"DELETE {aged['chats']}", False)
    old = plan("older30")
    left = apply(old, f"DELETE {old['chats']}", True)[-1]["threads"]
    assert len(left) == 48 - old["chats"] and set(ids) <= {r["id"] for r in left}
    assert plan("older30")["chats"] == 0
    assert counts(root) == [0, 0, 0] and not server.seen
    print(
        "Preview invalidated by rename. Age-based removal preserved newer chats and every saved decision."
    )

    # Add real worker outbox and receipt rows before clearing the project.
    command = check_live.REQUEST | {"prompt": "PRIVATE_CLEANUP_SENTINEL"}
    replay_id = "phase-two-cleanup-replay"
    h = run(env, command, replay_id)[-1]
    prior = policy(env)
    starts = counts(root)
    assert starts == [1, 1, 1]
    turn = h["turns"][3]["id"]
    retry = {
        "op": "retry_live",
        "project": 1,
        "id": h["id"],
        "turn": turn,
        "included_only_confirmed": True,
    }
    snap = home / "preserved.sqlite3"
    subprocess.run(
        [local.WORKER, "--backup", snap], env=env, capture_output=True, check=True
    )
    with sqlite3.connect(path) as db:
        db.execute(
            "UPDATE turns SET answer='PRIVATE_CLEANUP_SENTINEL' WHERE id=?", [turn]
        )
    final = plan("all_history")
    assert final["decisions"] == len(ids) and final["chats"] == len(left) + 1
    with sqlite3.connect(path) as db:
        db.execute(
            "UPDATE turns SET answer='CHANGED_CLEANUP_SENTINEL' WHERE id=?", [turn]
        )
    text = f"DELETE {final['chats']}"
    apply(final, text, False)
    final = plan("all_history")
    before = len(server.seen)
    events = apply(final, text, True)
    assert events[0]["checkpointed"] and events[-1]["threads"] == []
    apply(final, text, False)
    assert not call("scores", project=1)["report"]["rows"]
    assert run(env, command, replay_id)[0]["event"] == "receipt"
    local.call(env, **retry, ok=False)
    assert (
        len(server.seen) == before and counts(root) == starts and policy(env) == prior
    )
    with sqlite3.connect(path) as db:
        for table in [
            "threads",
            "turns",
            "turn_metrics",
            "live_routes",
            "followups",
            "decisions",
            "evidence",
            "deliberations",
            "syntheses",
            "local_outbox",
        ]:
            assert db.execute(f"SELECT count(*) FROM {table}").fetchone() == (0,), table
        assert db.execute("PRAGMA foreign_key_check").fetchall() == []
        assert db.execute("PRAGMA integrity_check").fetchone() == ("ok",)
        assert db.execute(
            "SELECT thread FROM receipts WHERE request_id=?", [replay_id]
        ).fetchone() == (None,)
    assert b"CLEANUP_SENTINEL" not in path.read_bytes()
    assert b"PRIVATE_CLEANUP_SENTINEL" in snap.read_bytes()
    print(
        "All-history cleanup detected changed answer content, cleared derived records, kept backup and usage, and refused duplicate dispatch and stale retry."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        server = local.fixture()
        try:
            exercise(Path(tmp), server)
        finally:
            server.shutdown()
            server.server_close()
