"""Exercise saved deliberation and export in a disposable local profile."""

import json
import sqlite3
import tempfile
from pathlib import Path

import check_live
from check_local import call, fixture


def setup(home):
    data = home / "profile/DATA"
    env = check_live.setup(home, data)
    h = call(
        env,
        **(
            check_live.REQUEST
            | {"prompt": "Should we release the offline editor on Friday?"}
        ),
    )[-1]
    path = data / "formation/chats.sqlite3"
    answers = [
        "Ship Friday with a small pilot.\nKeep a rollback plan ready.",
        "Wait until Monday for the release.\nTest the rollback plan first.",
        "Run a small pilot before release.\nTest rollback on a clean profile.",
        "Support is limited on Friday.\nCheck the café network before the pilot.",
    ]
    with sqlite3.connect(path) as db:
        db.executemany(
            "UPDATE turns SET answer=? WHERE id=?",
            [(a, t["id"]) for a, t in zip(answers, h["turns"])],
        )
    return env, path, call(env, op="history", id=h["id"])[-1]


def sample(h):
    def point(claim, kind, check, sides):
        positions = []
        for t, (line, stance) in zip(h["turns"], sides):
            if not stance:
                continue
            answer = t["answer"].encode()
            passage = answer.splitlines()[line]
            start = answer.index(passage)
            positions.append(
                {
                    "turn": t["id"],
                    "stance": stance,
                    "start_byte": start,
                    "end_byte": start + len(passage),
                }
            )
        return {
            "claim": claim,
            "kind": kind,
            "check": check,
            "resolved": False,
            "positions": positions,
        }

    return {
        "revision": 0,
        "priorities": "Limit disruption to writers and keep a path back to the previous version.",
        "points": [
            point(
                "Prepare a rollback plan.",
                "approach",
                "Rehearse recovery on a clean profile.",
                [(1, "supports")] * 3,
            ),
            point(
                "Release the editor on Friday.",
                "priority",
                "Confirm who can provide weekend support.",
                [(0, "supports"), (0, "challenges"), (0, "context"), (0, "context")],
            ),
            point(
                "Can the pilot work without a reliable connection?",
                "assumption",
                "Try the editor with networking disabled.",
                [(0, None)] * 3 + [(1, "context")],
            ),
        ],
    }


def exercise(home, server):
    env, path, h = setup(home)

    def requests():
        return [len(server.seen)] + [
            p.read_bytes() for p in sorted(path.parent.glob("*/requests"))
        ]

    before = requests()
    key = h["id"]

    def run(op, ok=True, **kw):
        return call(env, op=op, id=key, ok=ok, **kw)[-1]

    def save(notes, ok=True, project=1):
        return run("save_deliberation", ok, project=project, notes=notes)

    draft = sample(h)
    saved = save(draft)["deliberation"]
    assert saved["revision"] > 0 and dict(saved, revision=0) == draft
    assert run("history")["deliberation"] == saved
    save(draft, False)
    save(saved, False, 2)
    call(env, op="create_project", name="Elsewhere")
    save(saved, False, 2)
    call(env, op="select_project", id=1)
    p = saved["points"][-1]
    pos = p["positions"][0]
    for positions in [
        [],
        [pos, pos],
        [dict(pos, turn=999)],
        [dict(pos, end_byte=5000)],
        [dict(pos, end_byte=pos["start_byte"] + 14)],
    ]:
        save(dict(saved, points=[dict(p, positions=positions)]), False)
    assert run("history")["deliberation"] == saved
    d = {
        "revision": 0,
        "title": "Pilot",
        "conclusion": "Wait for the test",
        "dissent": "Friday was proposed",
        "citations": [{"turn": t["id"], "quote": t["answer"]} for t in h["turns"]],
    }

    def export(decision, fmt):
        return Path(
            run("export_decision", revision=decision["revision"], format=fmt)["path"]
        ).read_text()

    private = run("save_decision", decision=d)["decision"]
    assert "deliberation" not in json.loads(export(private, "json"))
    assert saved["priorities"] not in export(private, "markdown")
    proposed = dict(private, deliberation=saved)
    run("save_decision", False, decision=dict(proposed, citations=d["citations"][:-1]))
    run(
        "save_decision",
        False,
        decision=dict(proposed, deliberation=dict(saved, priorities="unsaved")),
    )
    approved = run("save_decision", decision=proposed)["decision"]
    updated = save(dict(saved, priorities="PRIVATE_CHANGE", points=[]))["deliberation"]
    assert updated != saved and run("history")["decision"] == approved
    assert json.loads(export(approved, "json"))["deliberation"] == saved
    md = export(approved, "markdown")
    assert (
        "PRIVATE_CHANGE" not in md
        and "Disagreement" in md
        and "Challenges" in md
        and "café" in md
    )
    run("delete_decision", revision=approved["revision"])
    assert run("history")["deliberation"] == updated
    with sqlite3.connect(path) as db:
        db.execute("UPDATE turns SET state='interrupted' WHERE id=?", [pos["turn"]])
    save(dict(saved, revision=updated["revision"]), False)
    run("delete")
    with sqlite3.connect(path) as db:
        assert db.execute("SELECT count(*) FROM deliberations").fetchone() == (0,)
        assert not db.execute("pragma foreign_key_check").fetchall()
    assert requests() == before
    print(
        "Review, UTF-8 ranges, project isolation, snapshot export, stale edits and deletion passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp:
        server = fixture()
        try:
            exercise(Path(temp), server)
        finally:
            server.shutdown()
            server.server_close()
