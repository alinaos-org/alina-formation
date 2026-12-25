"""A single reviewed packet sent to distinct synthetic subscription recipients."""

import sqlite3
import tempfile
from pathlib import Path

import check_live
import check_local as local
from check_archive import support
from check_develop import DRAFT, PLAN, TEAM, command, op, recorded
from check_followups import command as follow
from check_scheduler import counts, policy, run, save


def suite(home):
    env = check_live.setup(home, home / "data")
    root = home / "data/formation"
    team = op(env, "save_team", project=1, team=TEAM)["edition"]
    path = home / "status.rs"
    path.write_text("let state = Status::Ready;\n// Exclude this line.\n")
    draft = DRAFT | {
        "also": ["gemini"],
        "team_revision": team["id"],
        "file": {"path": str(path), "lines": [1, 1]},
    }
    for bad in (
        ["gemini", "gemini"],
        ["claude_code"],
        ["ollama"],
        ["grok_build"],
        ["other"],
        ["manual_api"],
        ["codex", "gemini", "codex"],
    ):
        op(env, "preview", draft=draft | {"also": bad}, ok=False)
    for provider in ("ollama", "other", "grok_build"):
        op(
            env,
            "preview",
            draft=DRAFT | {"also": ["gemini"], "member": PLAN | {"provider": provider}},
            ok=False,
        )
    save(env, daily=[None, None, 0])
    _, cmd, key = command(env, draft)
    run(env, cmd, key, False)
    assert counts(root) == [0, 0, 0] and not op(env, "home")["home"]["recent"]
    save(env, daily=[None, None, None], parallel=1)
    run(env, cmd, key, False)
    packet, cmd, key = command(env, draft)
    for edit in (
        {"share_evidence_confirmed": False},
        {"included_only_confirmed": False},
        {"draft": draft | {"also": []}},
        {"draft": draft | {"also": ["codex", "gemini"]}},
    ):
        run(env, cmd | {"delivery": cmd["delivery"] | edit}, key, False)
    assert counts(root) == [0, 0, 0]
    result = run(env, cmd, key)[-1]
    assert len(result["turns"]) == 2 and result["threads"][0]["role_run"]
    assert [t["state"] for t in result["turns"]] == ["complete"] * 2
    assert recorded(root, "claude") == recorded(root, "antigravity") == packet["text"]
    assert "Exclude this" not in packet["text"] and str(path) not in packet["text"]
    assert counts(root) == [0, 1, 1] == policy(env)["starts"]
    assert run(env, cmd, key)[-1]["phases"] == ["complete", "complete"]
    for i, t in enumerate(result["turns"]):
        local.call(
            env,
            op="retry_live",
            project=1,
            id=result["id"],
            turn=t["id"],
            included_only_confirmed=True,
            ok=False,
        )
        run(
            env,
            follow(result, i, "A private follow-up")
            | {"included_only_confirmed": True},
            f"forbidden-role-follow-{i}",
            False,
        )
        assert (
            op(env, "read_answer", project=1, turn=t["id"])["answer"]["text"]
            == t["answer"]
        )
    assert counts(root) == [0, 1, 1]
    citations = [{"turn": t["id"], "quote": t["answer"]} for t in result["turns"]]
    decision = {
        "title": "Queue",
        "conclusion": "Keep one stable ID.",
        "dissent": "Check the last valid ID.",
        "citations": citations,
        "revision": 0,
    }
    saved = local.call(env, op="save_decision", id=result["id"], decision=decision)[-1][
        "decision"
    ]
    assert saved == local.call(env, op="history", id=result["id"])[-1]["decision"]
    assert len(saved["citations"]) == 2
    peer = result["turns"][1]
    triple = DRAFT | {
        "also": ["codex", "gemini"],
        "prior": {"turn": peer["id"], "quote": peer["answer"]},
    }
    packet, cmd, key = command(env, triple)
    three = run(env, cmd, key)[-1]
    assert (
        all(
            t["prompt"] == packet["text"] and t["state"] == "complete"
            for t in three["turns"]
        )
        and len(three["turns"]) == 3
    )
    assert [s["origin"] for s in three["threads"][0]["sources"]] == [
        "claude_code",
        "codex",
        "gemini",
    ]
    assert counts(root) == [1, 2, 2]
    assert run(env, cmd, key)[-1]["phases"] == ["complete"] * 3
    support(env, True)
    assert len(op(env, "home")["home"]["recent"]) == 5
    print(
        "Independent two and three-client role sets, limits, identical packets, answer citations, reviewed relay and replay passed."
    )
    with sqlite3.connect(root / "chats.sqlite3") as db:
        db.execute("UPDATE role_runs SET destinations=1 WHERE thread=?", [three["id"]])
    support(env, False)
    with sqlite3.connect(root / "chats.sqlite3") as db:
        db.execute("UPDATE role_runs SET destinations=3 WHERE thread=?", [three["id"]])
    support(env, True)
    plan = local.call(
        env,
        op="preview_cleanup",
        project=1,
        scope={"source": {"reference": three["files"][0]["id"]}},
    )[-1]["plan"]
    assert plan["chats"] == 2
    local.call(env, op="apply_cleanup", ticket=plan["ticket"], confirmation="DELETE 2")
    assert run(env, cmd, key)[0]["thread"] is None and counts(root) == [1, 2, 2]
    support(env, True)
    print(
        "Corrupt destination count denied. Withdrawal invalidated both comparisons and kept tombstones."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as home:
        suite(Path(home))
