"""Exercise blind review with synthetic native subscriptions, no external network."""

import json
import sqlite3
import subprocess
import tempfile
from pathlib import Path

import check_consensus
from check_local import WORKER, call, fixture, request
from check_synthesis import PROVIDERS


def setup(home):
    env, path, h = check_consensus.setup(home)
    for name in PROVIDERS:
        (path.parent / name / "blind").touch()
    return env, path, h


def command(h):
    turns = [t["id"] for t in h["turns"]]
    sources = h["threads"][0]["sources"]
    reviewers = [
        {"turn": t, "model": s["model"]["name"]} for t, s in zip(turns[1:], sources[1:])
    ]
    return {
        "op": "blind_review",
        "project": 1,
        "id": h["id"],
        "turns": turns,
        "reviewers": reviewers,
        "combiner": turns[2],
        "included_only_confirmed": True,
    }


def exercise(home, server):
    env, path, h = setup(home)
    root = path.parent
    start = len(server.seen)
    cmd = command(h)
    turns, reviewers = cmd["turns"], cmd["reviewers"]
    sources = h["threads"][0]["sources"]
    answers = [t["answer"] for t in h["turns"]]

    def run(op, ok=True, **kw):
        return call(env, op=op, id=h["id"], ok=ok, **kw)[-1]

    def discard():
        s = run("history")["synthesis"]
        run("discard_synthesis", project=1, synthesis=s["id"])

    def requests(name):
        return [
            json.loads(line)
            for line in (root / name / "requests").read_text().splitlines()
        ]

    def counts():
        return [len(requests(n)) for n in PROVIDERS]

    def review(**opts):
        return call(env, **(cmd | opts))[-1]["synthesis"]

    for bad in [
        {"included_only_confirmed": False},
        {"project": 2},
        {"turns": turns[::-1]},
        {"reviewers": reviewers[:1]},
        {"reviewers": reviewers * 2},
        {"reviewers": [reviewers[1]] * 2},
        {"reviewers": reviewers[:2], "combiner": turns[3]},
        {"reviewers": [dict(reviewers[0], model="other"), reviewers[1]]},
        {
            "reviewers": [
                {"turn": turns[0], "model": sources[0]["model"]["name"]},
                reviewers[1],
            ]
        },
        {"prompt": "untrusted prompt"},
    ]:
        call(env, ok=False, **(cmd | bad))
    assert not run("history").get("synthesis")
    for name, flag in [(n, "deny") for n in PROVIDERS] + [
        ("claude", "unknown"),
        ("codex", "fast"),
    ]:
        denied = root / name / flag
        denied.touch()
        rejected = review()
        assert not rejected["proposal"] and rejected["problem"]
        assert counts() == [1, 1, 1]
        denied.unlink()
        discard()
    notes = run("save_deliberation", project=1, notes=check_consensus.sample(h))[
        "deliberation"
    ]
    prior = run(
        "save_decision",
        decision={
            "title": "Prior",
            "revision": 0,
            "conclusion": "HIDDEN_NOTE",
            "dissent": "",
            "citations": [{"turn": turns[0], "quote": "Ship Friday"}],
        },
    )["decision"]

    for name, flag, complete in [
        ("claude", "bad-review", 1),
        ("claude", "bad-final", 3),
        ("claude", "wrong-review", 1),
        ("claude", "wrong-final", 3),
    ]:
        bad = root / name / flag
        bad.touch()
        s = review()
        assert s["problem"] and not s["proposal"] and not s["blind"]["combined"]
        if flag.startswith("wrong"):
            assert "inconsistent review action" in s["problem"]
        assert sum(bool(m["report"]) for m in s["blind"]["members"]) == complete
        assert run("history")["decision"] == prior
        bad.unlink()
        discard()

    for crash in [False, True]:
        hold = root / "codex/hold"
        hold.touch()
        p = subprocess.Popen(
            [WORKER], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env
        )
        p.stdin.write(request(**cmd))
        p.stdin.flush()
        while True:
            e = json.loads(p.stdout.readline())
            if e["event"] == "review_progress" and e["step"] == 1:
                break
        if crash:
            p.kill()
        p.communicate(None if crash else b'{"stop":0}\n', timeout=9)
        hold.unlink()
        before = counts()
        restored = run("history")
        assert not restored["synthesis"]["proposal"] and restored["decision"] == prior
        call(env, ok=False, **cmd)
        assert counts() == before
        discard()

    before = counts()
    s = review()
    assert counts() == [v + n for v, n in zip(before, [1, 2, 1])]
    assert s["proposal"] == s["blind"]["combined"]["proposal"]
    assert s["blind"]["combined"]["insufficient"]
    assert s["blind"]["combined"]["action"] == "withhold"
    assert [m["report"]["action"] for m in s["blind"]["members"]] == [
        "withhold",
        "clarify",
        "proceed",
    ]
    assert s["proposal"]["consensus"].startswith("[A]")
    assert s["proposal"]["quotes"] == [a.splitlines()[0] for a in answers]
    orders = [m["order"] for m in s["blind"]["members"]] + [
        s["blind"]["combined_order"]
    ]
    assert len(set(map(tuple, orders + [[0, 1, 2, 3]]))) == 5
    for n, order in zip(PROVIDERS + ["claude"], orders):
        text = requests(n)[-2 if n == "claude" and order != orders[-1] else -1]
        assert all(
            v not in text
            for v in [
                notes["priorities"],
                "HIDDEN_NOTE",
                "PRIVATE_SENTINEL",
                *[r["model"] for r in reviewers],
            ]
        )
        data = json.loads(text.splitlines()[-1])
        assert data["question"] == h["turns"][0]["prompt"]
        assert data["answers"] == [answers[i] for i in order]
        if order == orders[-1]:
            assert len(data["reviews"]) == 3
            assert sorted(s["blind"]["report_order"]) == [0, 1, 2]
            assert [r["proposal"]["recommendation"] for r in data["reviews"]] == [
                s["blind"]["members"][i]["report"]["proposal"]["recommendation"]
                for i in s["blind"]["report_order"]
            ]
            assert all(
                set(r) == {"proposal", "insufficient", "outdated", "conflict", "action"}
                for r in data["reviews"]
            )
            assert [r["action"] for r in data["reviews"]] == [
                s["blind"]["members"][i]["report"]["action"]
                for i in s["blind"]["report_order"]
            ]
        else:
            assert set(data) == {"question", "answers"}
    assert all(
        m["report"]["proposal"]["quotes"] == s["proposal"]["quotes"]
        and m["report"]["proposal"]["consensus"].startswith("[A]")
        for m in s["blind"]["members"]
    )
    restored = run("history")
    assert (
        restored["synthesis"] == s
        and restored["decision"] == prior
        and restored["deliberation"] == notes
    )
    decision = dict(
        prior,
        reviewer=turns[2],
        conclusion="Hold for verification",
        citations=[
            {"turn": t, "quote": q} for t, q in zip(turns, s["proposal"]["quotes"])
        ],
    )
    approve = {"synthesis": s["id"], "project": 1, "decision": decision}
    for bad in [
        {"revision": 0},
        {"reviewer": turns[1]},
        {"blind": s["blind"]},
        {"citations": [dict(c, quote="bogus") for c in decision["citations"]]},
    ]:
        run("approve_synthesis", False, **dict(approve, decision=decision | bad))
    assert run("history")["decision"] == prior
    # Answer the current question with the original combiner only.
    original = s

    def update_request(answer):
        return {
            "op": "resolve_review",
            "project": 1,
            "id": h["id"],
            "turns": turns,
            "reviewer": reviewers[1],
            "synthesis": s["id"],
            "included_only_confirmed": True,
            "reply": {"question": s["proposal"]["verify"], "answer": answer},
        }

    before = counts()
    follow = update_request("Current roster confirmed. Rollback passed. PRIVATE_CHECK")
    for bad in [
        {"project": 2},
        {"turns": turns[::-1]},
        {"synthesis": -1},
        {"included_only_confirmed": False},
        {"reviewer": reviewers[0]},
        {"reviewer": dict(reviewers[1], model="other")},
        {"reply": dict(follow["reply"], question="different")},
        {"reply": dict(follow["reply"], answer="  ")},
        {"reply": dict(follow["reply"], answer="a" * 2001)},
        {"reply": dict(follow["reply"], answer="a\0b")},
        {"prompt": "extra instructions"},
    ]:
        call(env, ok=False, **(follow | bad))
    assert counts() == before and run("history")["synthesis"] == s
    s = call(env, **follow)[-1]["synthesis"]
    assert s["id"] != original["id"]
    assert s["blind"]["combined"] == original["blind"]["combined"]
    assert s["blind"]["members"] == original["blind"]["members"]
    first = s["blind"]["resolutions"][0]
    assert first["reply"] == follow["reply"] and first["report"]["action"] == "clarify"
    assert s["proposal"] == first["report"]["proposal"]
    assert counts() == [v + n for v, n in zip(before, [0, 1, 0])]
    before = counts()
    call(env, ok=False, **follow)
    run("discard_synthesis", False, project=1, synthesis=original["id"])
    run("approve_synthesis", False, **approve)
    assert counts() == before
    for flag in ["deny", "unknown", "bad-review", "wrong-review"]:
        f = root / "claude" / flag
        f.touch()
        request2 = update_request("FAILED_REPLY")
        s = call(env, **request2)[-1]["synthesis"]
        f.unlink()
        assert s["proposal"] == first["report"]["proposal"]
        failed = s["blind"]["resolutions"][-1]
        assert failed["problem"] and not failed["report"]
        if flag in ["deny", "unknown"]:
            assert counts() == before
    for crash in [False, True]:
        hold = root / "claude/hold"
        hold.touch()
        request2 = update_request("INTERRUPTED_REPLY")
        proc = subprocess.Popen(
            [WORKER], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env
        )
        proc.stdin.write(request(**request2))
        proc.stdin.flush()
        assert json.loads(proc.stdout.readline())["event"] == "review_progress"
        if crash:
            proc.kill()
        proc.communicate(None if crash else b'{"stop":0}\n', timeout=10)
        hold.unlink()
        before = counts()
        s = run("history")["synthesis"]
        assert s["proposal"] == first["report"]["proposal"]
        assert s["blind"]["resolutions"][-1]["problem"]
        call(env, ok=False, **request2)
        assert counts() == before
    second = update_request("Choose Monday for coverage. [B] · café")
    s = call(env, **second)[-1]["synthesis"]
    assert counts() == [v + n for v, n in zip(before, [0, 1, 0])]
    assert s["blind"]["resolutions"][-1]["report"]["action"] == "proceed"
    assert s["proposal"]["recommendation"].startswith("Schedule the pilot for Monday")
    text = requests("claude")[-1]
    assert all(
        v not in text
        for v in [
            "FAILED_REPLY",
            "INTERRUPTED_REPLY",
            notes["priorities"],
            "HIDDEN_NOTE",
            "PRIVATE_SENTINEL",
            *[r["model"] for r in reviewers],
        ]
    )
    packet = json.loads(text.splitlines()[-1])
    assert packet == {
        "question": h["turns"][0]["prompt"],
        "answers": answers,
        "previous": first["report"],
        "clarifications": [follow["reply"], second["reply"]],
    }
    assert run("history")["decision"] == prior and run("history")["synthesis"] == s
    approve["synthesis"] = s["id"]
    decision["conclusion"] = s["proposal"]["recommendation"]
    approved = run("approve_synthesis", **approve)
    saved = approved["decision"]
    assert saved["blind"] == s["blind"] and approved["deliberation"] == notes
    assert run("history")["decision"] == saved and "synthesis" not in approved
    run("approve_synthesis", False, **approve)
    for fmt in ["json", "markdown"]:
        text = Path(
            run("export_decision", format=fmt, revision=saved["revision"])["path"]
        ).read_text()
        assert (
            all(r["model"] in text for r in reviewers)
            and "Confirm support and test rollback" not in text
            and "PRIVATE_CHECK" not in text
            and "FAILED_REPLY" not in text
        )
    before = counts()
    assert review(reviewers=reviewers[1:], combiner=turns[3])["proposal"]
    assert counts() == [v + n for v, n in zip(before, [0, 1, 2])]
    # Simulate schema 12 data from before the new fields, in both locations.
    before = counts()
    with sqlite3.connect(path) as db:
        for table in ["decisions", "syntheses"]:
            panel = json.loads(db.execute(f"SELECT blind FROM {table}").fetchone()[0])
            for report in [panel["combined"], *(m["report"] for m in panel["members"])]:
                del report["action"]
                report["conflict"] = True
            db.execute(f"UPDATE {table} SET blind=?", (json.dumps(panel),))
    restored = run("history")
    for key in ["decision", "synthesis"]:
        report = restored[key]["blind"]["combined"]
        assert report["conflict"] is True and "action" not in report
    assert counts() == before
    # The untyped legacy proposal can also receive a new classified answer.
    legacy = restored["synthesis"]
    old = update_request("Monday is better")
    old.update(
        synthesis=legacy["id"],
        reviewer=reviewers[2],
        reply={"question": legacy["proposal"]["verify"], "answer": "Monday is better"},
    )
    updated = call(env, **old)[-1]["synthesis"]
    assert updated["blind"]["combined"]["conflict"] is True
    assert updated["blind"]["resolutions"][-1]["report"]["action"] == "proceed"
    run("delete")
    with sqlite3.connect(path) as db:
        for table in ["decisions", "syntheses", "evidence"]:
            assert not db.execute("SELECT * FROM " + table).fetchall()
        assert not db.execute("PRAGMA foreign_key_check").fetchall()
    assert len(server.seen) == start
    print(
        "Blind review isolation, remapping, controls, recovery, approval and export passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        server = fixture()
        try:
            exercise(Path(tmp), server)
        finally:
            server.shutdown()
            server.server_close()
