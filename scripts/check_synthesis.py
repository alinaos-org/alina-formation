"""Test synthesis in a disposable home with fake native subscriptions and no internet."""

import json
import sqlite3
import subprocess
import tempfile
from pathlib import Path

import check_consensus
import check_live
from check_local import WORKER, call, fixture, request

PROVIDERS = ["codex", "claude", "antigravity"]
PROPOSAL = {
    "consensus": "A, B and C favor preparing a rollback plan. D highlights a support gap. There is no unanimous release date.",
    "disagreement": "A favors a Friday pilot. B wants to wait until Monday. C prioritizes testing, while D questions weekend coverage.",
    "recommendation": "Test rollback on Friday and start a small pilot on Monday when support is available.",
    "verify": "Confirm who will cover the pilot and rehearse recovery on a clean profile.",
    "quotes": [
        "Ship Friday with a small pilot.",
        "Wait until Monday for the release.",
        "Run a small pilot before release.",
        "Support is limited on Friday.",
    ],
}


def setup(home):
    env, path, h = check_consensus.setup(home)
    for name in PROVIDERS:
        (path.parent / name / "synthesis").write_text(json.dumps(PROPOSAL))
    return env, path, h


def exercise(home, server):
    env, path, h = setup(home)
    root = path.parent
    key = h["id"]
    turns = [t["id"] for t in h["turns"]]

    def cmd(lane):
        return {
            "op": "synthesize",
            "project": 1,
            "id": key,
            "turns": turns,
            "reviewer": turns[lane],
            "model": h["threads"][0]["sources"][lane]["model"]["name"],
            "included_only_confirmed": True,
        }

    def run(op, ok=True, **kw):
        return call(env, ok=ok, op=op, id=key, **kw)[-1]

    def history():
        return run("history")

    def counts():
        return [
            len((root / name / "requests").read_text().splitlines())
            for name in PROVIDERS
        ]

    def discard(s):
        assert "synthesis" not in run("discard_synthesis", project=1, synthesis=s["id"])

    mark = len(server.seen)
    initial = counts()
    for problem in [
        cmd(0),
        {"included_only_confirmed": False},
        {"project": 2},
        {"model": "other"},
        {"turns": turns[::-1]},
        {"reviewer": -1},
        {"prompt": "Injected"},
    ]:
        call(env, ok=False, **(cmd(1) | problem))
    call(env, op="create_project", name="Other")
    call(env, ok=False, **(cmd(1) | {"project": 2}))
    call(env, op="select_project", id=1)
    for i, name in enumerate(PROVIDERS, 1):
        flag = root / name / "deny"
        flag.touch()
        s = call(env, **cmd(i))[-1]["synthesis"]
        assert s["problem"] and not s["proposal"]
        discard(s)
        flag.unlink()
    check_live.google_has_room(env)
    flag = root / "claude/unknown"
    flag.touch()
    s = call(env, **cmd(2))[-1]["synthesis"]
    assert s["problem"] and not s["proposal"]
    discard(s)
    flag.unlink()
    assert initial == counts()
    manual = run(
        "save_decision",
        decision={
            "title": "Private plan",
            "conclusion": "PRIVATE_SENTINEL",
            "dissent": "",
            "revision": 0,
            "citations": [{"turn": turns[0], "quote": "Ship Friday"}],
        },
    )["decision"]
    notes = run("save_deliberation", project=1, notes=check_consensus.sample(h))[
        "deliberation"
    ]
    for i, name in enumerate(PROVIDERS, 1):
        before = counts()
        events = call(env, **cmd(i))
        assert all(e["event"] == "plan" for e in events[:-1])
        s = events[-1]["synthesis"]
        assert s["reviewer"] == turns[i] and s["proposal"] == PROPOSAL
        restored = history()
        assert (
            restored["synthesis"] == s
            and restored["turns"] == h["turns"]
            and restored["deliberation"] == notes
            and restored["decision"] == manual
        )
        prompt = json.loads((root / name / "requests").read_text().splitlines()[-1])
        assert json.loads(prompt.splitlines()[-1]) == {
            "question": h["turns"][0]["prompt"],
            "answers": [t["answer"] for t in h["turns"]],
        }
        assert "PRIVATE_SENTINEL" not in prompt and notes["priorities"] not in prompt
        call(env, ok=False, **cmd(i))
        assert counts() == [n + (j == i) for j, n in enumerate(before, 1)]
        run("discard_synthesis", False, project=1, synthesis=s["id"] + 1)
        if i != 3:
            discard(s)
    decision = dict(
        manual,
        reviewer=s["reviewer"],
        conclusion="Edited and approved",
        citations=[{"turn": t, "quote": q} for t, q in zip(turns, PROPOSAL["quotes"])],
    )
    approve = {"project": 1, "synthesis": s["id"], "decision": decision}
    run("save_decision", False, decision=decision)
    for bad in [
        {"project": 2},
        {"synthesis": s["id"] - 1},
        {"decision": dict(decision, revision=0)},
        {"decision": dict(decision, citations=decision["citations"][1:])},
        {"decision": dict(decision, reviewer=turns[2])},
    ]:
        run("approve_synthesis", False, **(approve | bad))
    assert history()["decision"] == manual and history()["synthesis"] == s
    approved = run("approve_synthesis", **approve)
    assert "synthesis" not in approved and approved["deliberation"] == notes
    run("approve_synthesis", False, **approve)
    for fmt in ("json", "markdown"):
        doc = Path(
            run(
                "export_decision", revision=approved["decision"]["revision"], format=fmt
            )["path"]
        ).read_text()
        assert (
            cmd(3)["model"] in doc
            and "Edited and approved" in doc
            and "PRIVATE_SENTINEL" not in doc
        )
        if fmt == "json":
            assert json.loads(doc)["reviewer"]["turn"] == turns[3]
    for body in [
        "invalid",
        json.dumps(dict(PROPOSAL, quotes=["made up"] * 4)),
        json.dumps(dict(PROPOSAL, action="execute")),
    ]:
        (root / "codex/synthesis").write_text(body)
        s = call(env, **cmd(1))[-1]["synthesis"]
        assert not s["proposal"] and s["problem"]
        discard(s)
    (root / "antigravity/hold").touch()
    for crash in (False, True):
        p = subprocess.Popen(
            [WORKER], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env
        )
        p.stdin.write(request(**cmd(3)))
        p.stdin.flush()
        assert json.loads(p.stdout.readline())["event"] == "plan"
        if crash:
            p.kill()
        p.communicate(b'{"stop":0}\n' if not crash else None, timeout=8)
        before = counts()
        s = history()["synthesis"]
        assert not s["proposal"] and history()["decision"] == approved["decision"]
        call(env, ok=False, **cmd(3))
        assert counts() == before
        discard(s)
    (root / "antigravity/hold").unlink()
    with sqlite3.connect(path) as db:
        db.execute("UPDATE turns SET state='interrupted' WHERE id=?", [turns[3]])
    call(env, ok=False, **cmd(1))
    with sqlite3.connect(path) as db:
        db.execute("UPDATE turns SET state='complete' WHERE id=?", [turns[3]])
    call(env, **cmd(3))
    run("delete")
    with sqlite3.connect(path) as db:
        assert db.execute("select count(*) from syntheses").fetchone() == (0,)
        assert not db.execute("pragma foreign_key_check").fetchall()
    assert len(server.seen) == mark
    print(
        "Three reviewers, consent, isolation, no fallback, quote validation, stop, crash, approval, export and deletion passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp:
        server = fixture()
        try:
            exercise(Path(temp), server)
        finally:
            server.shutdown()
            server.server_close()
