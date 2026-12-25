"""Synthetic provider captures for single-model private follow-ups."""

import json
import sqlite3
import subprocess
import tempfile
from pathlib import Path

import check_blind
import check_consensus
import check_live
import check_local as local
from check_scheduler import PROFILES, counts, policy, run, save


def command(h, lane, text):
    source = next(t for t in h["threads"] if t["id"] == h["id"])["sources"][lane]
    root = h["turns"][lane]["id"]
    replies = [t["id"] for t in h.get("followups", []) if t["lane"] == lane]
    return {
        "op": "follow_up",
        "project": h["project"],
        "id": h["id"],
        "root": root,
        "after": replies[-1] if replies else root,
        "origin": source["origin"],
        "model": source["model"],
        "prompt": text,
        "included_only_confirmed": lane != 0,
    }


def check(home, server):
    env = check_live.setup(home, home / "data")
    root = home / "data/formation"
    initial = "followups-initial-request"
    ask = check_live.REQUEST
    h = run(env, ask, initial)[-1]
    original = h["turns"]

    def history():
        return local.call(env, op="history", id=h["id"])[-1]

    def requests(lane):
        if lane == 0:
            return [b["messages"] for url, b in server.seen if url == "/api/chat"]
        return [
            json.loads(line)
            for line in (root / PROFILES[lane - 1] / "requests")
            .read_text()
            .splitlines()
        ]

    def totals():
        return [len(requests(i)) for i in range(4)]

    def packet(lane):
        return json.loads(requests(lane)[-1].splitlines()[-1])

    bad = command(h, 1, "do not send")
    local.call(env, ok=False, **bad)
    for i, change in enumerate(
        [
            {"origin": "gemini"},
            {"root": original[2]["id"]},
            {"model": local.MODEL},
            {"project": 2},
            {"included_only_confirmed": False},
            {"prompt": "/usage"},
            {"after": 9999},
            {"history": []},
            {"prompt": "x" * 6145},
        ]
    ):
        run(env, bad | change, f"followup-denial-{i}", False)
    assert totals() == [1] * 4 and not history().get("followups")
    for round_no in [1, 2]:
        for i in range(4):
            before = totals()
            q = f"Private lane {i} round {round_no} · café"
            cmd = command(h, i, q)
            k = f"private-followup-{i}-{round_no}"
            pairs = [
                {"user": t["prompt"], "assistant": t["answer"]}
                for t in original + h.get("followups", [])
                if t["lane"] == i and t["state"] == "complete"
            ]
            events = run(env, cmd, k)
            h = events[-1]
            assert events[0]["event"] == "follow_started"
            assert (
                h["turns"] == original and h["followups"][-1]["state"] == "complete"
            ), h.get("followups")
            assert h["followups"][-1]["lane"] == i and h == history()
            if i:
                assert packet(i) == {"history": pairs, "question": q}
            else:
                messages = [
                    {"role": role, "content": text}
                    for pair in pairs
                    for role, text in pair.items()
                ]
                assert requests(i)[-1] == messages + [{"role": "user", "content": q}]
            assert run(env, cmd, k)[0]["phases"] == ["complete"]
            run(env, cmd, k + "-stale", False)
            before[i] += 1
            assert totals() == before
    assert run(env, ask, initial)[0]["phases"] == ["complete"] * 4
    assert policy(env)["starts"] == [3, 3, 3]
    assert (
        local.call(env, op="search", query="Private lane 2")[-1]["threads"][0]["id"]
        == h["id"]
    )
    print(
        "Eight isolated exchanges across four routes, model binding, restart, search, stale history and replay passed."
    )
    before = totals()
    save(env, daily=[None, 3, None])
    cmd = command(h, 2, "CAP_DENIED")
    denied = "followup-denied-by-cap"
    h = run(env, cmd, denied)[-1]
    assert "daily" in h["followups"][-1]["problem"] and run(env, cmd, denied)[0][
        "phases"
    ] == ["unsent"]
    save(env, daily=[None] * 3)
    flag = root / "codex/credits"
    flag.touch()
    status = local.call(env, op="check_usage", codex=True, claude=False, gemini=False)[
        0
    ]["status"]
    assert status["credits_available"] and status["included"] is None
    h = run(env, command(h, 1, "CREDIT_DENIED"), "followup-denied-by-credits")[-1]
    flag.unlink()
    assert "credit" in h["followups"][-1]["problem"]
    assert totals() == before
    for lane, kill in [(3, False), (2, True)]:
        hold = root / PROFILES[lane - 1] / "hold"
        hold.touch()
        key = f"followup-interrupt-{lane}"
        cmd = command(h, lane, "INCOMPLETE")
        with subprocess.Popen(
            [local.WORKER], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE
        ) as p:
            p.stdin.write(
                (
                    json.dumps({"v": 2, "request_id": key, "command": cmd}) + "\n"
                ).encode()
            )
            p.stdin.flush()
            for line in p.stdout:
                if json.loads(line)["event"] == "delta":
                    break
            else:
                raise AssertionError("no partial answer")
            if kill:
                p.kill()
            else:
                p.stdin.write(b'{"stop_all": true}\n')
                p.stdin.flush()
            p.communicate(timeout=10)
        hold.unlink()
        assert run(env, cmd, key)[0]["phases"] == ["uncertain"]
        h = history()
        assert h["followups"][-1]["state"] == "interrupted"
        h = run(env, command(h, lane, "try a new topic"), key + "-new")[-1]
        assert len(packet(lane)["history"]) == 3
        assert (
            "INCOMPLETE" not in requests(lane)[-1]
            and "CAP_DENIED" not in requests(lane)[-1]
        )
    assert counts(root) == policy(env)["starts"]
    print(
        "Caps, available credits, stop, process loss, usage accounting and incomplete context exclusion passed."
    )
    retry = local.call(
        env,
        op="retry_live",
        project=1,
        id=h["id"],
        turn=original[1]["id"],
        included_only_confirmed=True,
    )[-1]
    assert not retry.get("followups") and requests(1)[-1] == ask["prompt"]
    newer = run(env, command(retry, 3, "fresh branch"), "followup-new-branch")[-1]
    assert len(packet(3)["history"]) == 1
    before = totals()
    local.call(env, op="delete", id=h["id"])
    assert run(env, cmd, key)[0]["thread"] is None and totals() == before
    local.call(env, op="delete", id=newer["id"])
    with sqlite3.connect(root / "chats.sqlite3") as db:
        assert db.execute("SELECT count(*) FROM followups").fetchone() == (0,)
        assert db.execute("SELECT count(*) FROM turns").fetchone() == (0,)
        assert not db.execute("PRAGMA foreign_key_check").fetchall()
    print(
        "Retry branch separation, cascade deletion, receipt tombstones and integrity passed."
    )


def review_boundary(home):
    env, path, h = check_consensus.setup(home)
    updated = run(
        env, command(h, 2, "ONLY_IN_THIS_CONVERSATION"), "followup-before-blind"
    )[-1]
    assert updated["followups"][0]["state"] == "complete"
    before = counts(path.parent)
    for name in PROFILES:
        (path.parent / name / "blind").touch()
    reviewed = local.call(env, **check_blind.command(h))[-1]
    assert (
        reviewed["synthesis"]["proposal"]
        and reviewed["followups"] == updated["followups"]
    )
    for name, offset in zip(PROFILES, before, strict=True):
        sent = (path.parent / name / "requests").read_text().splitlines()[offset:]
        assert sent and all(
            "ONLY_IN_THIS_CONVERSATION" not in packet
            and updated["followups"][0]["answer"] not in packet
            for packet in sent
        )
    print("Private prompt and answer excluded from all reviewers and the combiner.")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp:
        server = local.fixture()
        try:
            check(Path(temp), server)
            review_boundary(Path(temp) / "separate")
        finally:
            server.release.set()
            server.shutdown()
            server.server_close()
