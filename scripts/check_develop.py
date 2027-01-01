"""Exercise one explicit role at a time. All clients and projects are disposable."""

import copy
import hashlib
import json
import sqlite3
import subprocess
import tempfile
from pathlib import Path

import check_live
import check_local as local
from check_archive import cli, support
from check_scheduler import counts, policy, run, save

PLAN = {
    "role": "Planner",
    "provider": "claude_code",
    "instructions": "Make a small reversible plan.",
    "deliverable": "Steps and test cases.",
}
CODE = PLAN | {"role": "Developer", "provider": "gemini"}
TEAM = {"schema": "formation.team/1", "name": "Delivery", "members": [PLAN, CODE]}
BRIEF = {
    "objective": "Fix a queue that forgets its next slot.",
    "constraints": "Never dispatch while recovering.",
    "acceptance": "Test after a restart.",
    "questions": "What happens if two clients cancel?",
    "decisions": "Keep the journal local.",
}
DRAFT = {"project": 1, "member": PLAN, "brief": BRIEF}


def op(env, action, ok=True, **params):
    result = local.call(env, op="develop", ok=ok, request={"action": action, **params})[
        -1
    ]
    return result["view"] if ok else result["message"]


def preview(env, draft):
    packet = op(env, "preview", draft=draft)["preview"]
    assert hashlib.sha256(packet["text"].encode()).hexdigest() == packet["digest"]
    assert json.loads(packet["text"])["schema"] == "formation.handoff/1"
    return packet


def command(env, draft, **consent):
    message = preview(env, draft)
    params = {
        "draft": draft,
        "ticket": message["ticket"],
        "included_only_confirmed": draft["member"]["provider"] != "ollama",
        "share_evidence_confirmed": message["needs_evidence"],
        **consent,
    }
    return (
        message,
        {"op": "run_role", "delivery": params},
        message["ticket"]["request_id"],
    )


def teams(env):
    def change(team, **kw):
        return op(env, "save_team", project=1, team=team, **kw)

    def load(revision, ok=True):
        return op(env, "version", project=1, revision=revision, ok=ok)

    assert op(env, "home")["home"]["teams"] == []
    for bad in [
        {"schema": "formation.team/2"},
        {"name": "Bad\nname"},
        {"members": [CODE, CODE]},
        {"members": [PLAN | {"tools": ["shell"]}]},
        {"members": [PLAN | {"instructions": "Authorization: Bearer fixture"}]},
        {"members": [PLAN | {"provider": "manual_api"}]},
        {"members": [PLAN | {"role": "a\u202eb"}]},
        {"members": [PLAN | {"deliverable": "/home/example/.env"}]},
        {"members": []},
        {"permissions": "admin"},
        {"paid_usd": 1},
        {"session_id": "fixture"},
    ]:
        change(TEAM | bad, ok=False)
    first = change(TEAM)["edition"]
    rev = first["id"]
    assert load(rev)["team"] == TEAM
    change(TEAM, parent=rev, ok=False)
    change(TEAM, ok=False)
    data = TEAM | {"name": "Delivery 2"}
    second = change(data, parent=rev)["edition"]
    assert second["version"] == 2 and second["previous"] == rev
    assert load(rev)["edition"]["latest"] == second["id"]
    change(TEAM | {"name": "Changed"}, parent=rev, ok=False)
    third = change(load(rev)["team"] | {"name": "Copy"})
    assert third["edition"]["version"] == 1
    local.call(env, op="create_project", name="Other team")
    load(rev, False)
    op(env, "version", project=2, revision=rev, ok=False)
    assert op(env, "home")["home"]["teams"] == []
    local.call(env, op="select_project", id=1)
    op(env, "delete_team", project=1, latest=rev, confirm_name=first["name"], ok=False)
    op(
        env,
        "delete_team",
        project=1,
        latest=third["edition"]["id"],
        confirm_name="Wrong",
        ok=False,
    )
    op(
        env,
        "delete_team",
        project=1,
        latest=third["edition"]["id"],
        confirm_name="Copy",
    )
    load(third["edition"]["id"], False)
    assert len(op(env, "home")["home"]["teams"]) == 1
    return rev, second["id"]


def private_cases(env, home, root):
    source = home / "queue.rs"
    source.write_text("hidden-prefix\nlet cursor = 1; // λ\nhidden-suffix\n")
    selected = {"path": str(source), "lines": [2, 2]}
    draft = DRAFT | {"file": selected}
    protected = home / ".env.staging"
    protected.write_text("never\nexpose\nthis")
    link = home / "alias.rs"
    link.symlink_to(protected)
    for wrong in [protected, link, root / "chats.sqlite3"]:
        op(
            env,
            "preview",
            ok=False,
            draft=draft | {"file": selected | {"path": str(wrong)}},
        )
    for bad in [
        {"project": 2},
        {"brief": BRIEF | {"objective": ""}},
        {"brief": BRIEF | {"objective": "a" * 1401}},
        {"member": PLAN | {"provider": "ollama"}},
        {"local": local.MODEL},
        {"file": selected | {"lines": [2, 6]}},
        {"member": PLAN | {"instructions": "sk-ant-fake"}},
    ]:
        op(env, "preview", ok=False, draft=draft | bad)

    msg, cmd, key = command(env, draft)
    assert counts(root) == [0, 0, 0]
    assert "hidden-" not in msg["text"] and str(home) not in msg["text"]
    assert json.loads(msg["text"])["file"]["text"] == "let cursor = 1; // λ\n"
    assert (
        op(
            env,
            "copy_packet",
            draft=draft,
            ticket=msg["ticket"],
            share_evidence_confirmed=True,
        )["text"]
        == msg["text"]
    )
    op(
        env,
        "copy_packet",
        draft=draft,
        ticket=msg["ticket"],
        share_evidence_confirmed=False,
        ok=False,
    )
    for key_name in ["included_only_confirmed", "share_evidence_confirmed"]:
        denial = copy.deepcopy(cmd)
        denial["delivery"][key_name] = False
        run(env, denial, key, False)
    local.call(env, **cmd, ok=False)
    run(env, cmd, "other-request-id-000", False)
    for mismatch in [
        {"draft": draft | {"member": CODE}},
        {"draft": draft | {"brief": BRIEF | {"objective": "Another goal"}}},
        {"ticket": msg["ticket"] | {"issued_at": 0}},
        {"ticket": msg["ticket"] | {"binding": "a" * 64}},
    ]:
        run(env, cmd | {"delivery": cmd["delivery"] | mismatch}, key, False)
    contents = source.read_text()
    source.write_text(contents + "changed after review\n")
    run(env, cmd, key, False)
    source.unlink()
    source.write_text(contents)
    run(env, cmd, key, False)
    _, trial, token = command(env, draft)
    save(env, daily=[None, 0, None])
    run(env, trial, token, False)
    _, trial, token = command(env, draft)
    run(env, trial, token, False)
    save(env, daily=[None] * 3)
    for provider in ["grok_build", "other"]:
        brief = draft | {"member": PLAN | {"provider": provider}}
        msg, trial, token = command(env, brief)
        run(env, trial, token, False)
        assert (
            op(
                env,
                "copy_packet",
                draft=brief,
                ticket=msg["ticket"],
                share_evidence_confirmed=True,
            )["text"]
            == msg["text"]
        )
    assert counts(root) == [0, 0, 0] and policy(env)["starts"] == [0] * 3
    return draft


def recorded(root, name):
    return json.loads((root / name / "requests").read_text().splitlines()[-1])


def transfer(env, draft, root, rev):
    first = draft | {"team_revision": rev}
    msg, cmd, key = command(env, first)
    events = run(env, cmd, key)
    h = events[-1]
    assert h["event"] == "history" and len(h["turns"]) == 1
    t = h["turns"][0]
    assert t["state"] == "complete" and counts(root) == [0, 1, 0]
    assert recorded(root, "claude") == msg["text"] == t["prompt"]
    assert run(env, cmd, key)[0]["phases"] == ["complete"]
    run(
        env,
        cmd | {"delivery": cmd["delivery"] | {"included_only_confirmed": False}},
        key,
        False,
    )
    local.call(
        env,
        op="retry_live",
        id=h["id"],
        project=1,
        turn=t["id"],
        included_only_confirmed=True,
        ok=False,
    )
    assert counts(root) == [0, 1, 0]
    a = op(env, "read_answer", project=1, turn=t["id"])["answer"]
    assert a["text"] == t["answer"] and a["member"] == PLAN and a["brief"] == BRIEF
    assert a["team_revision"] == rev
    run_links = op(env, "home")["home"]["recent"]
    assert run_links[0]["thread"] == h["id"] and run_links[0]["turn"] == t["id"]

    prior = {"turn": t["id"], "quote": "the rationale"}
    second = DRAFT | {"member": CODE, "prior": prior, "team_revision": rev}
    op(
        env,
        "preview",
        ok=False,
        draft=second | {"prior": prior | {"quote": "invented"}},
    )
    local.call(env, op="select_project", id=2)
    op(env, "read_answer", project=2, turn=t["id"], ok=False)
    op(env, "preview", draft=second | {"project": 2, "team_revision": None}, ok=False)
    local.call(env, op="select_project", id=1)
    msg2, cmd2, key2 = command(env, second)
    packet = json.loads(msg2["text"])
    assert packet["evidence"]["quote"] == "the rationale"
    for hidden in [
        "dissent",
        "let cursor",
        "Planner",
        "claude_code",
        "requests",
        "team_revision",
        "input_turn",
    ]:
        assert hidden not in msg2["text"]
    assert counts(root) == [0, 1, 0]
    h2 = run(env, cmd2, key2)[-1]
    assert h2["turns"][0]["state"] == "complete"
    assert recorded(root, "antigravity") == msg2["text"]
    assert counts(root) == [0, 1, 1] and policy(env)["starts"] == [0, 1, 1]
    assert h2["files"][0]["sha256"] == h["files"][0]["sha256"]
    assert h2["files"][0]["chats"] == 2
    assert run(env, cmd2, key2)[0]["phases"] == ["complete"]
    return h, h2


def recovery(home, crash):
    env = check_live.setup(home, home / "data")
    root = home / "data/formation"
    (root / "claude/hold").touch()
    _, cmd, key = command(env, DRAFT)
    with subprocess.Popen(
        [local.WORKER], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env
    ) as child:
        child.stdin.write(
            (json.dumps({"v": 2, "command": cmd, "request_id": key}) + "\n").encode()
        )
        child.stdin.flush()
        for line in child.stdout:
            event = json.loads(line)
            if event["event"] == "delta":
                break
        else:
            raise AssertionError("Expected a partial reply")
        assert counts(root) == [0, 1, 0]
        if crash:
            child.kill()
        else:
            child.stdin.write(b'{"stop_all":true}\n')
            child.stdin.flush()
        child.communicate(timeout=8)
    receipt = run(env, cmd, key)
    assert len(receipt) == 1 and receipt[0]["phases"] == ["uncertain"]
    link = op(env, "home")["home"]["recent"][0]
    a = op(env, "read_answer", project=1, turn=link["turn"])["answer"]
    assert a["link"]["state"] == "interrupted" and a["text"] == "Record the rationale"
    op(
        env,
        "preview",
        ok=False,
        draft=DRAFT | {"prior": {"turn": link["turn"], "quote": a["text"]}},
    )
    local.call(env, op="delete", id=link["thread"])
    assert run(env, cmd, key)[0]["thread"] is None and counts(root) == [0, 1, 0]
    assert not op(env, "home")["home"]["recent"]
    print(
        "Lost worker" if crash else "Stopped role",
        "retained partial text, blocked transfer and gave a stable receipt through deletion.",
    )


def cleanup(home, env, root, first, second, draft):
    support(env, True)
    snapshot = home / "before-cleanup.sqlite3"
    cli(env, "--backup", snapshot)
    other = home / "restored"
    fresh = check_live.setup(other, other / "data")
    cli(fresh, "--restore", snapshot)
    support(fresh, True)
    assert op(fresh, "home") == op(env, "home")
    assert counts(other / "data/formation") == [0] * 3
    path = other / "data/formation/chats.sqlite3"
    with sqlite3.connect(path) as db:
        db.execute("UPDATE role_runs SET packet_hash=?", ["a" * 64])
    support(fresh, False)
    denied = other / "invalid.sqlite3"
    cli(fresh, "--backup", denied, ok=False)
    assert not denied.exists()
    _, cmd, key = command(env, draft)
    plan = local.call(
        env,
        op="preview_cleanup",
        project=1,
        scope={"source": {"reference": first["files"][0]["id"]}},
    )[-1]["plan"]
    assert plan["chats"] == 2
    local.call(env, op="apply_cleanup", ticket=plan["ticket"], confirmation="DELETE 2")
    for h in [first, second]:
        op(env, "read_answer", project=1, turn=h["turns"][0]["id"], ok=False)
    run(env, cmd, key, False)
    assert counts(root) == [1, 1, 1] and len(op(env, "home")["home"]["recent"]) == 2
    support(env, True)
    print(
        "Restore, tamper denial, source revocation across two linked roles and stale preview refusal passed."
    )


def trial(home, server):
    env = check_live.setup(home, home / "data")
    root = home / "data/formation"
    rev, latest = teams(env)
    print(
        "Role validation, team revision, stale edit, duplication and project separation passed."
    )
    draft = private_cases(env, home, root)
    print(
        "No sends on preview, changed evidence, expiry, stale limits, daily cap, copy-only routes and missing confirmation passed."
    )
    h, h2 = transfer(env, draft, root, rev)
    assert not server.seen
    assert len(h2["turns"]) == 1 and h2["id"] != h["id"]
    print(
        "One exact handoff per simulated client, fresh context, evidence inheritance and idempotent replay passed."
    )
    for provider in ["codex", "ollama"]:
        target = DRAFT | {"member": PLAN | {"provider": provider}}
        if provider == "ollama":
            target["local"] = local.MODEL
        msg, cmd, key = command(env, target)
        result = run(env, cmd, key)[-1]
        assert result["turns"][0]["state"] == "complete"
        if provider == "codex":
            assert recorded(root, "codex") == msg["text"]
            assert not server.seen
    assert counts(root) == [1, 1, 1]
    assert [
        body["messages"][-1]["content"]
        for path, body in server.seen
        if path == "/api/chat"
    ] == [msg["text"]]
    print("Single Codex and local text-only roles passed with fake clients.")
    op(env, "delete_team", project=1, latest=latest, confirm_name="Delivery 2")
    assert not op(env, "home")["home"]["teams"]
    assert (
        op(env, "read_answer", project=1, turn=h["turns"][0]["id"])["answer"][
            "team_revision"
        ]
        is None
    )
    with sqlite3.connect(root / "chats.sqlite3") as db:
        assert db.execute("pragma user_version").fetchone() == (33,)
        assert db.execute("pragma integrity_check").fetchone() == ("ok",)
        assert not db.execute("pragma foreign_key_check").fetchall()
    snapshot = home / "saved.sqlite3"
    subprocess.run(
        [local.WORKER, "--backup", snapshot], check=True, env=env, timeout=10
    )
    assert str(home).encode() not in snapshot.read_bytes()
    cleanup(home, env, root, h, h2, draft)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        trial(Path(tmp), local.fixture())
        recovery(Path(tmp) / "crash", True)
        recovery(Path(tmp) / "stop", False)
