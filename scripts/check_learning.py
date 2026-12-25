"""Shadow routing consumes synthetic history. Never submit a prompt to a client."""

import json
import sqlite3
import tempfile
from pathlib import Path

import check_local as local
from check_scheduler import counts, policy, save
from score_demo import seed


def exercise(home, server):
    env, path = seed(home)
    root = path.parent
    request = {
        "op": "recommend_route",
        "task": "code",
        "model": local.MODEL,
        "project": 1,
        "enabled": [True] * 3,
    }

    def check(expected="codex", *, baseline=None, **options):
        e = local.call(env, **(request | options))[-1]
        assert e["event"] == "route_recommended"
        p = e["preview"]
        assert p["selected"] == expected, p
        assert all(
            data not in json.dumps(p)
            for data in ["smoke test", "dashboard", "Synthetic", "PRIVATE"]
        )
        assert counts(root) == [0, 0, 0] and policy(env)["starts"] == [0, 0, 0]
        assert not any(url == "/api/chat" for url, _ in server.seen)
        if options.get("mode") == "local_only":
            assert "history" not in p
            return None
        h = p["history"]
        assert h["baseline"] == (baseline or expected), h
        return h

    h = check()
    print("Shadow candidates", h)
    assert h["paired"] == 11
    assert h["quality"]["winner"] == "gemini"
    assert h["speed"]["winner"] == "ollama"
    assert check(mode="allowance") == h
    assert check(mode="task_first") == h
    assert check("gemini", mode="quality", baseline="codex") == h
    assert check("ollama", mode="speed", baseline="codex") == h
    assert check(mode="quality", task="mixed")["quality"]["winner"] is None
    assert check(mode="speed", task="general")["speed"]["winner"] is None
    assert check(None, mode="speed", enabled=[False, True, False])["paired"] == 0
    print(
        "Quality and Speed opt-in, ambiguous task fallback and refusal when no eligible subscription passed."
    )
    check("ollama", mode="local_only", enabled=[False] * 3)
    assert check(task="general")["paired"] == 0
    assert check(gemini="gemini-4-hydrogen-high")["paired"] == 0
    local.call(env, ok=False, **request, gemini="unexpected")
    assert check(enabled=[True, False, False])["quality"]["winner"] != "gemini"
    assert check(None, enabled=[False, True, False])["paired"] == 0
    save(env, reserve_pct=73)
    assert "reserve" in check(mode="quality")["quality"]["reason"]
    save(env, reserve_pct=76)
    assert check()["quality"]["winner"] != "gemini"
    save(env, reserve_pct=0, daily=[None, None, 0])
    assert check()["quality"]["winner"] != "gemini"
    save(env, daily=[None] * 3)
    (root / "codex/credits").touch()
    assert check("gemini")["quality"]["winner"] != "codex"
    (root / "codex/credits").unlink()
    print(
        "No selection changes in shadow mode. Manual exclusions, provider identity, allowance, credit and local-only boundaries passed."
    )
    local.call(env, op="create_project", name="Separate")
    assert check(project=2, mode="quality")["paired"] == 0
    local.call(env, op="select_project", id=1)
    assert check() == h

    def change(sql):
        with sqlite3.connect(path) as db:
            db.executescript(sql)

    change("UPDATE live_routes SET model='different' WHERE turn=190;")
    assert "changed" in check()["quality"]["reason"]
    change("UPDATE live_routes SET model='codex-example' WHERE turn=190;")
    assert check() == h
    change("UPDATE turn_metrics SET elapsed_ms=NULL WHERE task='code';")
    speed = check()["speed"]
    assert speed["winner"] is None and "matchup · 0" in speed["reason"], speed
    change("""
        UPDATE turns SET prompt='What is '||thread||' + 5?',
        answer=CAST(thread+5+(id%4=0) AS TEXT)
        WHERE id IN (SELECT turn FROM turn_metrics WHERE task='code') AND state='complete';
        UPDATE turns SET prompt='What is '||thread||' + 5?' WHERE state='interrupted';
    """)
    h = check()
    assert h["quality"]["winner"] is None and "disagree" in h["quality"]["reason"], h
    change("UPDATE turn_metrics SET preference=NULL WHERE task='code';")
    h = check(enabled=[True, False, True])
    assert h["quality"]["winner"] is None, h  # Codex and local checks tie
    assert "0 ratings, 0 integer checks" in h["quality"]["reason"], h
    change("UPDATE turns SET answer='-1' WHERE id%4=1;")
    assert check()["quality"]["winner"] == "codex"
    change("UPDATE turns SET state='interrupted' WHERE id IN (190,174,158);")
    assert check()["quality"]["winner"] is None
    change("UPDATE turns SET prompt='Repeated question';")
    assert check()["paired"] == 1
    change("UPDATE turns SET created=unixepoch()-91*86400;")
    assert check()["paired"] == 0
    print(
        "Project separation, missing timing, conflicting ratings, integer checks, interrupted favorite, deduplication and history expiry passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        server = local.fixture()
        try:
            exercise(Path(tmp), server)
        finally:
            server.shutdown()
            server.server_close()
