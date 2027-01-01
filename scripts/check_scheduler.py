"""Offline subscription admission, queue fairness, replay and crash qualification."""

import json
import sqlite3
import subprocess
import tempfile
from pathlib import Path

import check_blind
import check_live
import check_local as local

PROFILES = ["codex", "claude", "antigravity"]
CLEAR = [False] * 3


def policy(env):
    return local.call(env, op="subscriptions")[-1]["policy"]


def save(env, *, clear=CLEAR, revision=None, ok=True, **changes):
    before = policy(env)
    value = local.call(
        env,
        op="set_subscriptions",
        revision=before["revision"] if revision is None else revision,
        settings=before["settings"] | changes,
        clear_blocks=clear,
        ok=ok,
    )[-1]
    if ok:
        assert value["saved"] and value["policy"]["revision"] == before["revision"] + 1
    else:
        assert policy(env) == before


def run(env, command, key, ok=True):
    request = {"v": 2, "request_id": key, "command": command}
    p = subprocess.run(
        [local.WORKER],
        env=env,
        input=json.dumps(request).encode(),
        capture_output=True,
        check=False,
        timeout=15,
    )
    assert (p.returncode == 0) == ok and b"PRIVATE_SENTINEL" not in p.stdout, p.stdout
    return [json.loads(line) for line in p.stdout.splitlines()]


def counts(root):
    files = [root / p / "requests" for p in PROFILES]
    return [len(f.read_text().splitlines()) if f.exists() else 0 for f in files]


def migrate(home):
    env = check_live.setup(home, home / "data")
    root = home / "data/formation"
    path = root / "chats.sqlite3"
    path.touch(mode=0o600)
    with sqlite3.connect(path) as db:
        for n in range(1, 14):
            db.executescript((local.ROOT / f"local/src/v{n}.sql").read_text())
        db.execute(
            "INSERT INTO threads(project,title,model,digest) VALUES(1,'Prior comparison','example:latest',?)",
            [local.MODEL["digest"]],
        )
        for i, (origin, model, digest) in enumerate(
            [
                ("ollama", local.MODEL["name"], local.MODEL["digest"]),
                ("codex", "codex-example", ""),
            ]
        ):
            db.execute(
                "INSERT INTO turns(thread,prompt,answer,state) VALUES(1,'old question',?,'complete')",
                [f"old answer {i}"],
            )
            db.execute(
                "INSERT INTO live_routes(thread,position,turn,origin,model,digest,series) VALUES(1,?,?,?,?,?,1)",
                [i, i + 1, origin, model, digest],
            )
    assert policy(env)["starts"] == [0] * 3
    history = local.call(env, op="history", id=1)[-1]
    assert [t["answer"] for t in history["turns"]] == ["old answer 0", "old answer 1"]
    with sqlite3.connect(path) as db:
        assert db.execute("PRAGMA user_version").fetchone() == (33,)
        assert db.execute("SELECT count(dispatch) FROM live_routes").fetchone() == (0,)
        assert not db.execute("PRAGMA foreign_key_check").fetchall()
    assert counts(root) == [0] * 3
    print("Schema 13 comparison retained without back-counting or replay.")


def google_sessions(folder):
    """Status, usage and init must belong to one eligible account."""
    check = {"op": "check_usage", "codex": False, "claude": False, "gemini": True}
    pair = {
        "op": "ask_subscriptions",
        "project": 1,
        "prompt": "Same two excerpts",
        "codex": False,
        "claude": True,
        "gemini": check_live.GEMINI,
        "included_only_confirmed": True,
    }
    for flag in (
        "empty-user",
        "ambiguous-login",
        "invalid-login",
        "two-usage-reports",
        "change-during-usage",
        "change-during-start",
        "revoke-during-start",
    ):
        home = folder / flag
        env = check_live.setup(home, home / "data")
        root = home / "data/formation"
        google = root / "antigravity"
        (google / flag).touch()
        status = local.call(env, **check)[0]["status"]
        if flag.endswith("-start"):
            assert status["kind"] == "gemini" and status["available"]
        else:
            assert status["kind"] == "unavailable", (flag, status)
        # Restore the simulated login so dispatch starts with the same change pending.
        (google / "changed-user").unlink(missing_ok=True)
        assert counts(root) == [0, 0, 0]
        key = "test-account-guard-" + flag
        run_data = run(env, pair, key)[-1]
        assert [t["state"] for t in run_data["turns"]] == ["complete", "interrupted"], (
            flag
        )
        assert run(env, pair, key)[0]["phases"] == ["complete", "unsent"]
        assert policy(env)["starts"] == counts(root) == [0, 1, 0]
        assert not list(google.glob("question-*"))
        assert not list(google.glob(".gemini/config/agents/formation-text-*"))
        with sqlite3.connect(root / "chats.sqlite3") as db:
            assert "PRIVATE_SENTINEL" not in "\n".join(db.iterdump())
    print(
        "Missing, conflicting and changed Google login, revocation and conflicting quota reports blocked before disclosure. Peer completed once."
    )


def controls(home, server):
    env = check_live.setup(home, home / "data")
    root = home / "data/formation"
    cmd = check_live.REQUEST
    assert policy(env)["settings"] == {
        "daily": [None] * 3,
        "parallel": 2,
        "reserve_pct": 0,
    }
    for bad in [
        {"parallel": 0},
        {"parallel": 4},
        {"daily": [0, 1, 1000001]},
        {"reserve_pct": 100},
        {"api": True},
    ]:
        save(env, ok=False, **bad)
    save(env, parallel=1, daily=[1, 1, 1])
    save(env, revision=0, ok=False)
    key = "phase-two-first-ask"
    events = run(env, cmd, key)
    first = events[-1]
    assert events[0]["subscriptions"]["starts"] == [0, 0, 0]
    assert first["subscriptions"] == policy(env)
    assert [v["waiting"] for v in events if v["event"] == "queue"] == [[2, 3], [3], []]
    assert counts(root) == policy(env)["starts"] == [1, 1, 1]
    assert [t["state"] for t in first["turns"]] == ["complete"] * 4
    before = len(server.seen)
    assert run(env, cmd, key)[0]["phases"] == ["complete"] * 4
    assert run(env, cmd | {"prompt": "different"}, key, False)[0]["event"] == "error"
    assert len(server.seen) == before
    retry = {
        "op": "retry_live",
        "project": 1,
        "id": first["id"],
        "turn": first["turns"][1]["id"],
        "included_only_confirmed": True,
    }
    blocked = run(env, retry, "phase-two-retry-01")[-1]
    assert "daily" in blocked["turns"][1]["problem"]
    assert run(env, retry, "phase-two-retry-01")[0]["phases"] == ["unsent"]
    local.call(env, op="create_project", name="Second")
    h = local.call(env, **(cmd | {"project": 2}))[-1]
    assert [t["state"] for t in h["turns"]] == ["complete"] + ["interrupted"] * 3
    assert counts(root) == [1, 1, 1]
    local.call(env, op="select_project", id=1)
    local.call(env, op="delete", id=first["id"])
    assert run(env, cmd, key)[0]["thread"] is None and policy(env)["starts"] == [
        1,
        1,
        1,
    ]
    with sqlite3.connect(root / "chats.sqlite3") as db:
        db.execute("UPDATE native_usage SET day='2000-01-01'")
    assert policy(env)["starts"] == [0] * 3
    save(env, daily=[0, None, None], reserve_pct=76)
    denied = local.call(env, **cmd)[-1]["turns"]
    assert all(t["state"] == "interrupted" for t in denied[1:])
    assert (
        "paused" in denied[1]["problem"]
        and "reserve" in denied[2]["problem"]
        and "reserve" in denied[3]["problem"]
    )
    save(env, daily=[None] * 3, reserve_pct=7)
    (root / "codex/low").touch()
    assert (
        "reserve"
        in local.call(env, **(cmd | {"claude": False, "gemini": None}))[-1]["turns"][1][
            "problem"
        ]
    )
    (root / "codex/low").unlink()
    save(env, reserve_pct=0)
    for index, flag in [
        (0, "credits"),
        (0, "business"),
        (0, "conflict"),
        (1, "switch"),
        (0, "revoked"),
        (0, "changed"),
        (1, "expired"),
        (0, "missing-credits"),
        (0, "malformed"),
        (0, "fast"),
        (1, "unknown"),
        (2, "usage-failed"),
        (2, "switch"),
    ]:
        path = root / PROFILES[index] / flag
        path.touch()
        event = local.call(
            env,
            **(
                cmd
                | {
                    "codex": index == 0,
                    "claude": index == 1,
                    "gemini": cmd["gemini"] if index == 2 else None,
                }
            ),
        )[-1]
        assert event["turns"][1]["state"] == "interrupted", flag
        path.unlink()
    settings = root / "antigravity/.gemini/antigravity-cli/settings.json"
    assert json.loads(settings.read_text())["useG1Credits"] is True
    google_only = cmd | {"codex": False, "claude": False}
    check = {"op": "check_usage", "codex": False, "claude": False, "gemini": True}
    for content in [
        '{"useG1Credits":true}',
        '{"useG1Credits":null}',
        '{"useG1Credits":"false"}',
        '{"useG1Credits":true,"useG1Credits":false}',
        "{",
        "[]",
    ]:
        settings.write_text(content)
        status = local.call(env, **check)[0]["status"]
        assert status["kind"] == "gemini_credits_blocked"
        denied = local.call(env, **google_only)[-1]["turns"][1]
        assert denied["state"] == "interrupted" and "credits" in denied["problem"]
        assert settings.read_text() == content
    settings.unlink()
    settings.symlink_to(root / "not-a-setting")
    assert local.call(env, **check)[0]["status"]["kind"] == "gemini_credits_blocked"
    settings.unlink()
    for content in ["{}", '{"useG1Credits":false,"other":true}']:
        settings.write_text(content)
        assert local.call(env, **check)[0]["status"]["available"]
    assert policy(env)["starts"] == [0] * 3 and counts(root) == [1] * 3
    print(
        "Credit conflicts, plan denial, changed sign-in and Gemini saved preference checks passed."
    )
    only = cmd | {"codex": False, "gemini": None}
    optional = root / "claude/optional"
    optional.touch()
    assert local.call(env, **only)[-1]["turns"][1]["state"] == "complete"
    optional.unlink()
    alerts = [
        "overage",
        "reject",
        "bad-percent",
        "paid-eligible",
        "paid-window",
        "warning",
    ]
    for flag in alerts:
        path = root / "claude" / flag
        path.touch()
        only = cmd | {"codex": False, "gemini": None}
        # The plan's own window ends by itself, and a warning keeps its answer.
        # A sign of paid use waits for the owner.
        ends = flag in ("reject", "warning")
        state = "complete" if flag == "warning" else "interrupted"
        assert local.call(env, **only)[-1]["turns"][1]["state"] == state, flag
        path.unlink()
        latest = policy(env)
        assert latest["blocked"] == [False, True, False]
        assert (latest["resumes"][1] is not None) == ends, flag
        said = local.call(env, **only)[-1]["turns"][1]["problem"]
        assert ("asked again after" if ends else "paused") in said, flag
        assert latest == policy(env)
        save(env, clear=[False, True, False])
    assert policy(env)["starts"] == [0, 1 + len(alerts), 0] and counts(root) == [
        1,
        2 + len(alerts),
        1,
    ]
    print(
        "Profile controls, atomic caps, UTC rollover, replay, guards, overage pause and explicit resume passed."
    )


def two_slots(home):
    env = check_live.setup(home, home / "data")
    root = home / "data/formation"
    for profile in PROFILES[:2]:
        (root / profile / "hold").touch()
    with subprocess.Popen(
        [local.WORKER], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env
    ) as p:
        p.stdin.write(local.request(**check_live.REQUEST))
        p.stdin.flush()
        assert json.loads(p.stdout.readline())["event"] == "started"
        assert json.loads(p.stdout.readline())["waiting"] == [3]
        active = set()
        for line in p.stdout:
            event = json.loads(line)
            if event["event"] == "delta":
                active.add(event["lane"])
            if {1, 2} <= active:
                break
        assert counts(root) == [1, 1, 0] and {1, 2} <= active
        p.stdin.write(b'{"stop": 1}\n')
        p.stdin.flush()
        for line in p.stdout:
            event = json.loads(line)
            if event["event"] == "delta" and event["lane"] == 3:
                break
        assert counts(root) == [1, 1, 1]
        p.stdin.write(b'{"stop": 2}\n')
        p.stdin.flush()
        remaining, _ = p.communicate(timeout=8)
        turns = json.loads(remaining.splitlines()[-1])["turns"]
        assert [t["state"] for t in turns] == [
            "complete",
            "interrupted",
            "interrupted",
            "complete",
        ]
    assert policy(env)["starts"] == [1] * 3
    print(
        "Two simultaneous clients, independent local completion and queued third client passed."
    )


def queue(home):
    env = check_live.setup(home, home / "data")
    root = home / "data/formation"
    save(env, parallel=1)
    for i, first in enumerate([1, 2, 3]):
        marker = root / PROFILES[first - 1] / "hold"
        marker.touch()
        before = counts(root)
        key = f"phase-two-schedule-{i}"
        request = {"v": 2, "request_id": key, "command": check_live.REQUEST}
        with subprocess.Popen(
            [local.WORKER], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env
        ) as p:
            p.stdin.write((json.dumps(request) + "\n").encode())
            p.stdin.flush()
            start = json.loads(p.stdout.readline())
            wait = json.loads(p.stdout.readline())
            assert start["event"] == "started" and wait["event"] == "queue"
            assert wait["waiting"] == [first % 3 + 1, (first + 1) % 3 + 1]
            for line in p.stdout:
                e = json.loads(line)
                if e["event"] == "delta" and e["lane"] == first:
                    break
            else:
                raise AssertionError("no first provider delta")
            assert counts(root) == [
                n + int(first == k + 1) for k, n in enumerate(before)
            ]
            if i == 2:
                p.kill()
            elif i == 1:
                p.stdin.write(b'{"stop_all": true}\n')
                p.stdin.flush()
            else:
                # Remove the waiting Claude lane and release the running Codex slot.
                p.stdin.write(b'{"stop":2}\n{"stop":1}\n')
                p.stdin.flush()
            p.communicate(timeout=8)
        marker.unlink()
        before[first - 1] += 1
        if i == 0:
            before[2] += 1
        status = run(env, check_live.REQUEST, key)[0]["phases"]
        assert (
            status[first] == "uncertain" and status[wait["waiting"][0]] == "unsent"
        ), status
        assert counts(root) == before == policy(env)["starts"]
        history = local.call(env, op="history", id=start["id"])[-1]
        assert "before dispatch" in history["turns"][wait["waiting"][0]]["problem"]
    print(
        "Rotating first slot, queued cancellation, slot reuse, stop all, crash and no automated resubmission passed."
    )


def alternating(home):
    env = check_live.setup(home, home / "data")
    save(env, parallel=1)
    # Each call launches a new worker. A shared modulo cursor would always
    # start Codex in one subset and always leave it last in the other.
    previous = counts(home / "data/formation")
    starts = [0, 0, 0]
    order = ["codex", "claude_code", "gemini"]
    for i in range(9):
        active = ["codex", "claude_code" if i % 2 else "gemini"]
        cmd = check_live.REQUEST | {
            "claude": "claude_code" in active,
            "gemini": check_live.GEMINI if "gemini" in active else None,
        }
        events = local.call(env, **cmd)
        leader = next(x for x in order if x in active)
        first = active.index(leader)
        waiting = [e["waiting"] for e in events if e["event"] == "queue"]
        assert waiting == [[2 - first], []], (order, active, waiting)
        starts[["codex", "claude_code", "gemini"].index(leader)] += 1
        order.remove(leader)
        order.append(leader)
    assert min(starts) > 0
    after = counts(home / "data/formation")
    assert [b - a for a, b in zip(previous, after, strict=True)] == [9, 4, 5]
    assert after == policy(env)["starts"]
    print(
        "Changing provider subsets across nine processes preserved lead order and exact start counts.",
        starts,
    )


def review(home):
    env, path, h = check_blind.setup(home)
    cmd = check_blind.command(h)
    before = counts(path.parent)
    save(env, daily=[2, 2, 2])
    s = local.call(env, **cmd)[-1]["synthesis"]
    assert "daily" in s["problem"] and not s["proposal"]
    assert counts(path.parent) == before
    local.call(env, op="discard_synthesis", id=h["id"], project=1, synthesis=s["id"])
    save(env, daily=[2, 3, 2])
    result = local.call(env, **cmd)[-1]["synthesis"]
    assert result["proposal"] and policy(env)["starts"] == [2, 3, 2]
    follow = {
        "op": "resolve_review",
        "project": 1,
        "id": h["id"],
        "turns": cmd["turns"],
        "reviewer": cmd["reviewers"][1],
        "synthesis": result["id"],
        "included_only_confirmed": True,
        "reply": {
            "question": result["proposal"]["verify"],
            "answer": "Current roster confirmed. Rollback passed.",
        },
    }
    before = counts(path.parent)
    denied = local.call(env, **follow)[-1]["synthesis"]
    assert "daily" in denied["blind"]["resolutions"][-1]["problem"]
    assert counts(path.parent) == before
    assert denied["proposal"] == result["proposal"]
    assert local.call(env, op="history", id=h["id"])[-1]["synthesis"] == denied
    follow["synthesis"] = denied["id"]
    save(env, daily=[2, 4, 2])
    updated = local.call(env, **follow)[-1]["synthesis"]
    assert updated["blind"]["resolutions"][-1]["report"]
    assert counts(path.parent) == policy(env)["starts"] == [2, 4, 2]
    print(
        "Denied follow-up preserved the proposal. Raising the cap enabled one update."
    )
    print(
        "Blind panel checked capacity for both the reviewer and combiner before sharing answers."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        server = local.fixture()
        try:
            migrate(Path(tmp) / "upgrade")
            google_sessions(Path(tmp) / "google")
            controls(Path(tmp) / "controls", server)
            two_slots(Path(tmp) / "parallel")
            queue(Path(tmp) / "queue")
            alternating(Path(tmp) / "alternating")
            review(Path(tmp) / "review")
        finally:
            server.release.set()
            server.shutdown()
            server.server_close()
