"""Exercise performance evidence in isolated profiles against synthetic clients."""

import json
import sqlite3
import subprocess
import tempfile
from pathlib import Path

import check_live
import check_local as local
from check_scheduler import counts, save


def scores(env, **filters):
    event = local.call(env, **({"op": "scores", "project": 1} | filters))[-1]
    assert event["event"] == "scores"
    assert "PRIVATE" not in json.dumps(event)
    return event["report"]


def by_origin(report):
    return {row["origin"]: row for row in report["rows"]}


def exercise(home, server):
    env = check_live.setup(home, home / "data")
    root = home / "data/formation"
    path = root / "chats.sqlite3"
    assert not scores(env)["rows"]
    question = "Rewrite the PRIVATE memo."
    h = local.call(
        env, **check_live.REQUEST | {"prompt": question, "task": "research"}
    )[-1]
    assert len(h["ratings"]) == 4 and all(r["revision"] == 0 for r in h["ratings"])
    key = h["id"]
    _a, b, c, d = h["turns"]

    def rate(t, rev, choice, ok=True, id=key):
        return local.call(
            env,
            op="rate",
            project=1,
            id=id,
            turn=t["id"],
            revision=rev,
            preference=choice,
            ok=ok,
        )[-1]

    call_count = counts(root)
    assert rate(c, 0, "useful")["rating"]["revision"] == 1
    rate(c, 0, "missed", False)
    rate(c, 1, "clear")
    rate(c, 1, "useful", False)
    rate(c, 2, "missed")
    rate(d, 0, "useful")
    rate(d, 1, "approved", False)
    rate(b, 0, "useful", False, id=key + 1)
    h = local.call(env, op="history", id=key)[-1]
    assert h["ratings"][2] == {"turn": c["id"], "revision": 3, "preference": "missed"}
    assert not scores(env, task="writing")["rows"]
    report = scores(env, task="research", period="month")
    assert report == scores(env, task="research", period="month")
    assert (
        counts(root) == call_count
        and len([u for u, _ in server.seen if u == "/api/chat"]) == 1
    )
    metrics = by_origin(report)
    assert set(metrics) == {"ollama", "gemini", "codex", "claude_code"}
    for row in metrics.values():
        assert row["completion"] == {"hits": 1, "total": 1, "interval": [20, 100]}
        assert (
            row["arithmetic"]["total"] == 0
            and row["timings"] == 1
            and row["median_ms"] is not None
        )
    assert (
        metrics["gemini"]["useful"]["hits"] == 1
        and metrics["claude_code"]["useful"]["hits"] == 0
    )
    assert metrics["claude_code"]["useful"]["total"] == 1
    assert metrics["codex"]["useful"]["interval"] is None
    print(
        "Four original answers, explicit task override, stale rating rejection, clearing and local-only score reads passed."
    )
    retry = local.call(
        env,
        op="retry_live",
        project=1,
        id=key,
        turn=d["id"],
        included_only_confirmed=True,
    )[-1]
    assert len(retry["ratings"]) == 1
    clone = retry["turns"][1]
    rate(clone, 0, "useful", False, retry["id"])
    decision = {
        "title": "Keep PRIVATE evidence",
        "conclusion": "Inspect before deciding.",
        "dissent": "Unresolved",
        "revision": 0,
        "citations": [{"turn": clone["id"], "quote": clone["answer"]}],
    }
    saved = local.call(env, op="save_decision", id=retry["id"], decision=decision)[-1][
        "decision"
    ]
    metrics = by_origin(scores(env, task="research"))
    assert metrics["codex"]["cited"] == 1 and metrics["codex"]["useful"]["total"] == 0
    assert (
        metrics["gemini"]["retries"] == 1
        and metrics["gemini"]["completion"]["hits"] == 2
    )
    assert sum(r["completion"]["hits"] for r in metrics.values()) == 5
    local.call(env, op="delete_decision", id=retry["id"], revision=saved["revision"])
    assert by_origin(scores(env))["codex"]["cited"] == 0
    save(env, daily=[0, 0, 0])
    denied = local.call(env, **check_live.REQUEST)[-1]
    assert scores(env)["not_sent"] == 3
    rate(denied["turns"][1], 0, "useful", False, denied["id"])
    local.call(env, op="create_project", name="Isolated")
    assert not scores(env, project=2)["rows"]
    local.call(env, op="scores", project=1, ok=False)
    rate(b, 0, "useful", False)
    local.call(env, op="select_project", id=1)
    before = scores(env)
    backup = home / "backup.sqlite3"
    fresh = env | {"XDG_DATA_HOME": str(home / "other")}
    for mode, e in [("--backup", env), ("--restore", fresh)]:
        subprocess.run(
            [local.WORKER, mode, backup], check=True, env=e, capture_output=True
        )
    assert scores(fresh) == before
    local.call(env, op="delete", id=key)
    after = by_origin(scores(env))
    assert "codex" not in after and after["gemini"]["useful"]["total"] == 0
    assert (
        after["gemini"]["retries"] == 1 and after["gemini"]["completion"]["total"] == 1
    )
    local.call(env, op="delete", id=retry["id"])
    local.call(env, op="delete", id=denied["id"])
    assert not scores(env)["rows"]
    print(
        "Copied answer deduplication, citation attribution, retry, denial, project isolation, backup, restore and deletion passed."
    )
    for i in range(3):
        h = local.call(
            env,
            op="send",
            id=None,
            project=1,
            model=local.MODEL,
            prompt="What is 8 * 9?",
        )[-1]
        t = h["turns"][0]
        assert len(h["ratings"]) == 1
        rate(t, 0, "useful", id=h["id"])
        with sqlite3.connect(path) as db:
            db.execute(
                "UPDATE turns SET answer=?,created=unixepoch()-? WHERE id=?",
                (["72", "17", "no single number"][i], (2 + 30 * i) * 86400, t["id"]),
            )
            db.execute(
                "UPDATE turn_metrics SET elapsed_ms=? WHERE turn=?",
                ([250, 750, 500][i], t["id"]),
            )
    row = scores(env)["rows"][0]
    assert (row["median_ms"], row["p90_ms"]) == (500, 750)
    assert row["arithmetic"]["hits"] == 1 and row["arithmetic"]["total"] == 2
    assert row["useful"]["hits"] == 3 and [b["median_ms"] for b in row["trend"]] == [
        500,
        750,
        250,
    ]
    assert scores(env, period="month")["rows"][0]["completion"]["total"] == 1
    branch = local.call(env, op="fork", id=h["id"], turn=t["id"], edit=None)[-1]
    assert "ratings" not in branch and scores(env)["rows"][0]["completion"]["hits"] == 3
    local.call(env, op="fork", id=h["id"], turn=t["id"], edit=t["prompt"])
    assert scores(env)["rows"][0]["retries"] == 1
    with sqlite3.connect(path) as db:
        assert not db.execute("PRAGMA foreign_key_check").fetchall()
        assert db.execute("PRAGMA integrity_check").fetchone() == ("ok",)
    print(
        "Exact integer checks, unscored prose, same-lane branches, local retry, duration percentiles and 30-day trends passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        server = local.fixture()
        try:
            exercise(Path(tmp), server)
        finally:
            server.release.set()
            server.shutdown()
            server.server_close()
