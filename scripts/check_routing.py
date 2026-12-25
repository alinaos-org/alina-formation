"""Prompt-free subscription routing checks against synthetic CLI profiles."""

import tempfile
from pathlib import Path

import check_live
import check_local as local
from check_scheduler import counts, policy, save


def test(home, server):
    env = check_live.setup(home, home / "data")
    root = home / "data/formation"
    request = {
        "op": "recommend_route",
        "project": 1,
        "enabled": [True] * 3,
        "model": local.MODEL,
        "task": "general",
    }

    def check(choice, **changes):
        events = local.call(env, **(request | changes))
        assert events[-1]["event"] == "route_recommended", events
        result = events[-1]["preview"]
        assert result["selected"] == choice, result
        assert counts(root) == [0] * 3 and policy(env)["starts"] == [0] * 3
        assert all(path != "/api/chat" for path, _ in server.seen)
        return result

    check("codex")
    check("codex", task="research", mode="allowance")
    check("gemini", task="research", mode="task_first")
    check("ollama", mode="local_only", enabled=[False] * 3)
    events = local.call(env, **request, mode="local_only")
    assert [e["event"] for e in events] == ["route_recommended"]
    check(None, mode="local_only", model=local.SECOND | {"digest": "b" * 64})
    check("gemini", task="research")
    check("codex", task="code")
    check("gemini", enabled=[False, False, True])
    assert "Manual only" in check(None, enabled=[False, True, False])["reasons"][1]
    check(None, model=local.SECOND | {"digest": "b" * 64})
    for update in [
        {"prompt": "Never send"},
        {"project": 59},
        {"enabled": [False] * 3},
        {"task": "invalid"},
        {"mode": "paid"},
    ]:
        local.call(env, ok=False, **(request | update))
    (root / "codex/low").touch()
    check("gemini", task="code")
    check("codex", task="code", mode="task_first")
    save(env, reserve_pct=7)
    check("gemini", task="code", mode="task_first")
    save(env, reserve_pct=76)
    check(None)
    save(env, reserve_pct=0, daily=[1, None, 0])
    check("codex")
    (root / "codex/credits").touch()
    check(None, task="code")
    check(None, task="code", mode="task_first")
    save(env, daily=[1, None, None])
    check("gemini", task="code")
    (root / "antigravity/usage-failed").touch()
    check(None)
    (root / "antigravity/usage-failed").unlink()
    (root / "codex/credits").unlink()
    (root / "codex/low").unlink()
    check("codex", task="code")
    (root / "codex/credits").touch()
    result = local.call(
        env, **(check_live.REQUEST | {"claude": False, "gemini": None})
    )[-1]
    assert result["turns"][1]["state"] == "interrupted"
    assert counts(root) == [0] * 3 and policy(env)["starts"] == [0] * 3
    print(
        "Task preference, quota, caps, reserve, offline and excluded routes, credit changes and no alternate dispatch passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        server = local.fixture()
        try:
            test(Path(tmp), server)
        finally:
            server.release.set()
            server.shutdown()
            server.server_close()
