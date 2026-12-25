"""Exercise a role suggestion without using a real account or local model."""

import json
import sqlite3
import tempfile
from pathlib import Path

import check_live
import check_local as local
from check_archive import support
from check_develop import DRAFT, PLAN, command, op, preview
from check_scheduler import counts, policy, run, save
from check_scores import scores
from score_demo import seed


def trial(home, server):
    env, path = seed(home)
    root = path.parent
    req = {"project": 1, "task": "code", "mode": "balanced", "enabled": [True] * 3}

    def check(expected, **changes):
        before = len(server.seen)
        params = req | changes
        answer = op(env, "suggest", **params)["preview"]
        assert answer.get("selected") == expected, answer
        if "local" not in params:
            assert not answer["local_available"] and len(server.seen) == before
        assert counts(root) == [0] * 3 and policy(env)["starts"] == [0] * 3
        assert all(
            x not in json.dumps(answer)
            for x in ["Synthetic", "dashboard", "PRIVATE", "smoke test"]
        )
        assert all(endpoint != "/api/chat" for endpoint, _ in server.seen)
        return answer.get("history")

    for edit in [
        {"prompt": "never probe with a question"},
        {"project": 24},
        {"mode": "paid"},
        {"local": None, "mode": "local_only"},
        {"enabled": [False] * 3},
        {"local": local.MODEL, "mode": "offline_api"},
    ]:
        op(env, "suggest", False, **(req | edit))
    assert not server.seen
    history = check("codex")
    assert history["paired"] == 12
    assert history["quality"]["winner"] == "gemini"
    assert history["speed"]["winner"] == "codex"
    assert check("gemini", mode="quality") == history
    assert check("codex", mode="speed") == history
    assert check("codex", mode="task_first") == history
    assert check("codex", mode="allowance") == history
    assert check("gemini", enabled=[False, True, True])["paired"] == 0
    assert check(None, enabled=[False, True, False])["paired"] == 0
    assert check("codex", task="mixed")["paired"] == 0
    assert check("codex", task="general")["paired"] == 0
    assert check("codex", mode="speed", enabled=[True, False, False])["paired"] == 0
    print(
        "No Ollama inventory, no delivery, 12 matched pairs. Static choice Codex, Quality evidence Gemini, Speed evidence Codex."
    )

    def change(sql):
        with sqlite3.connect(path) as db:
            db.executescript(sql)

    change("UPDATE live_routes SET model='different' WHERE turn=190;")
    assert "changed" in check("codex", mode="quality")["quality"]["reason"]
    change("UPDATE live_routes SET model='codex-example' WHERE turn=190;")
    assert check("codex") == history
    save(env, reserve_pct=73)
    assert "reserve" in check("codex", mode="quality")["quality"]["reason"]
    save(env, reserve_pct=76)
    assert check("codex", mode="quality")["paired"] == 0
    save(env, reserve_pct=5, daily=[0, None, None])
    assert check("gemini", mode="speed")["paired"] == 0
    save(env, daily=[None] * 3)
    (root / "codex/credits").touch()
    assert check("gemini", mode="speed")["paired"] == 0
    (root / "antigravity/usage-failed").touch()
    assert check(None, mode="quality")["paired"] == 0
    (root / "codex/credits").unlink()
    (root / "antigravity/usage-failed").unlink()
    assert not server.seen
    assert check("ollama", mode="local_only", local=local.MODEL) is None
    assert check("gemini", mode="quality", local=local.MODEL)["paired"] == 11
    assert check("ollama", mode="speed", local=local.MODEL)["paired"] == 11
    assert (
        check(None, mode="speed", local=local.MODEL | {"digest": "b" * 64})["paired"]
        == 0
    )
    with sqlite3.connect(path) as db:
        assert db.execute("select count(*) from route_notes").fetchone() == (0,)
    print(
        "Model changes, reserve, daily cap, credit fallback, unavailable subscriptions, exact optional local reference and a failed lookup passed. No automatic routing annotations."
    )


def chosen(home, server):
    env = check_live.setup(home, home / "data")
    root = home / "data/formation"
    route = {
        "task": "code",
        "note": {
            "mode": "quality",
            "manual_task": True,
            "baseline": "codex",
            "paired": 12,
            "used_history": True,
        },
    }
    msg = DRAFT | {"member": PLAN | {"provider": "gemini"}, "suggestion": route}
    for update in [
        {"member": PLAN | {"provider": "other"}},
        {"member": PLAN},
        {"also": ["codex"]},
        {"suggestion": route | {"note": route["note"] | {"paired": 1}}},
        {"suggestion": route | {"task": "mixed"}},
        {
            "suggestion": route
            | {"task": "math", "note": route["note"] | {"manual_task": False}}
        },
    ]:
        op(env, "preview", ok=False, draft=msg | update)
    assert "routes" not in scores(env)
    checked, req, nonce = command(env, msg)
    assert (
        checked["text"]
        == preview(env, {k: v for k, v in msg.items() if k != "suggestion"})["text"]
    )
    edited = dict(req["delivery"], draft=msg | {"suggestion": None})
    run(env, req | {"delivery": edited}, nonce, False)
    assert counts(root) == [0, 0, 0] and "routes" not in scores(env)
    last = run(env, req, nonce)[-1]
    assert run(env, req, nonce)[0]["phases"] == ["complete"]
    assert counts(root) == [0, 0, 1]
    support(env, True)
    note = route["note"] | {
        "mode": "local_only",
        "manual_task": False,
        "baseline": "ollama",
        "used_history": False,
        "paired": 0,
    }
    offline = DRAFT | {
        "brief": DRAFT["brief"] | {"objective": "Write Rust code to count samples."},
        "member": PLAN | {"provider": "ollama"},
        "local": local.MODEL,
        "suggestion": {"note": note, "task": "code"},
    }
    _, req, nonce = command(env, offline)
    before = len([x for x in server.seen if x[0] == "/api/chat"])
    reply = run(env, req, nonce)[-1]
    assert len([x for x in server.seen if x[0] == "/api/chat"]) == before + 1
    assert len(scores(env)["routes"]["recent"]) == 2
    with sqlite3.connect(root / "chats.sqlite3") as db:
        rows = db.execute(
            "select note,task from route_notes join turn_metrics using(turn) order by turn"
        ).fetchall()
        assert [(json.loads(n), kind) for n, kind in rows] == [
            (route["note"], "code"),
            (note, "code"),
        ]
    support(env, True)
    local.call(env, op="delete", id=last["id"])
    local.call(env, op="delete", id=reply["id"])
    assert "routes" not in scores(env)
    support(env, True)
    print(
        "Selected role annotations match actual lanes. Manual transfers and multi-recipient notes rejected. Rebinding, replay, deletion and archive passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        fixture = local.fixture()
        try:
            trial(Path(tmp), fixture)
            chosen(Path(tmp) / "choices", fixture)
        finally:
            fixture.release.set()
            fixture.shutdown()
            fixture.server_close()
