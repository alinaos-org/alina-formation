"""Unverified manual returns stay separate from live execution and scoring."""

import json
import sqlite3
import tempfile
from pathlib import Path

import check_live
import check_local as local
from check_archive import cli, support
from check_develop import DRAFT, PLAN, command, op, preview
from check_scheduler import counts, policy, run
from check_scores import scores

REPLY = "Check the last available slot before incrementing.\n\n\tTest a boundary near u64::MAX.\n"


def manual(draft, packet, text=REPLY):
    return {
        "draft": draft,
        "ticket": packet["ticket"],
        "reply": text,
        "confirmed_manual": True,
        "share_evidence_confirmed": packet["needs_evidence"],
    }


def test(home):
    env = check_live.setup(home, home / "data")
    root = home / "data/formation"
    untouched = policy(env)
    marker = home / "called"
    for exe in ("grok", "cursor", "alina-task", "copilot", "opencode", "gemini"):
        program = home / exe
        program.write_text(f"#!/bin/sh\ntouch {marker}\nexit 1\n")
        program.chmod(0o700 if exe != "alina-task" else 0o600)
    probe = env | {"PATH": f".:{home}:relative"}
    result = op(probe, "tools")
    assert set(result["found"]) == {
        "codex",
        "claude_code",
        "gemini",
        "grok_build",
        "cursor",
        "git_hub_copilot",
        "open_code",
        "gemini_cli",
    }, result
    assert str(home) not in json.dumps(result) and not marker.exists()
    assert op(env | {"PATH": "."}, "tools")["found"] == []
    print(
        "Command metadata only. Ignored relative paths and non-executable entries. No process or profile probe."
    )

    for app in (
        "grok_build",
        "cursor",
        "git_hub_copilot",
        "open_code",
        "chat_gpt",
        "gemini_cli",
        "claude_desktop",
        "other",
        "unharnessed",
    ):
        draft = DRAFT | {"member": PLAN | {"provider": app}}
        msg, req, key = command(env, draft)
        run(env, req, key, False)
        op(env, "preview", False, draft=draft | {"also": ["gemini"]})
        assert (
            op(
                env,
                "copy_packet",
                draft=draft,
                ticket=msg["ticket"],
                share_evidence_confirmed=False,
            )["text"]
            == msg["text"]
        )
        assert json.loads(msg["text"])["member"]["provider"] == app
    assert not marker.exists() and counts(root) == [0] * 3
    for live in ("codex", "gemini", "claude_code", "ollama"):
        managed = DRAFT | {"member": PLAN | {"provider": live}}
        if live == "ollama":
            managed["local"] = local.MODEL
        op(env, "record_manual", False, **manual(managed, preview(env, managed)))
    print(
        "Nine manual tool choices, exact export, mixed-route and dispatch denial, no manual impersonation of managed clients."
    )

    source = home / "main.rs"
    source.write_text("not selected\nslot += 1;\nother\n")
    draft |= {"file": {"path": str(source), "lines": [2, 2]}}
    packet = preview(env, draft)
    req = manual(draft, packet)
    for change in [
        {"confirmed_manual": False},
        {"share_evidence_confirmed": False},
        {"draft": draft | {"member": PLAN | {"provider": "other"}}},
        {"draft": draft | {"project": 2}},
        {"ticket": packet["ticket"] | {"binding": "1" * 64}},
        {"ticket": packet["ticket"] | {"issued_at": 0}},
        {"reply": " "},
        {"reply": packet["text"]},
        {"reply": "Authorization: Bearer TEST"},
        {"reply": "bad\x1b[1m"},
        {"reply": "x\u202ebytes"},
        {"reply": "x" * 65537},
        {"reply": "界" * 22000},
    ]:
        op(env, "record_manual", False, **(req | change))
    source.write_text("changed")
    op(env, "record_manual", False, **req)
    assert not op(env, "home")["home"]["recent"]
    source.write_text("not selected\nslot += 1;\nother\n")
    op(env, "record_manual", False, **req)

    packet = preview(env, draft)
    req = manual(draft, packet)
    saved = op(env, "record_manual", **req)
    assert saved["kind"] == "answer" and saved["answer"]["text"] == REPLY
    item = saved["answer"]["link"]
    assert "pasted" in item["model"] and "Unharnessed" in item["model"]
    assert saved["home"]["recent"] == [item]
    for change in ({}, {"reply": "Changed after save"}):
        op(env, "record_manual", False, **(req | change))
    history = local.call(env, op="history", id=item["thread"])[-1]
    t = history["threads"][0]
    assert t["role_run"] and not t["live"] and t["sources"][0]["origin"] == "manual"
    assert (
        len(history["turns"]) == 1 and history["turns"][0]["prompt"] == packet["text"]
    )
    assert not history.get("ratings") and scores(env)["rows"] == []
    assert not local.call(env, op="comparison_choices", project=1)[-1]["choices"]
    local.call(
        env,
        op="rate",
        id=item["thread"],
        turn=item["turn"],
        project=1,
        preference="useful",
        revision=0,
        ok=False,
    )
    assert policy(env) == untouched and counts(root) == [0] * 3
    assert not marker.exists()
    print(
        "Fresh source, single save, exact prompt and reply, replay refusal, no route, score, cost or rating passed."
    )
    decision = {
        "title": "Boundary",
        "conclusion": "Use a limit.",
        "dissent": "Consider typed failure.",
        "revision": 0,
        "citations": [{"turn": item["turn"], "quote": "Check the last available slot"}],
    }
    saved_decision = local.call(
        env, op="save_decision", id=item["thread"], decision=decision
    )[-1]["decision"]
    path = local.call(
        env,
        op="export_decision",
        id=item["thread"],
        revision=saved_decision["revision"],
        format="json",
    )[-1]["path"]
    evidence = json.loads(Path(path).read_text())["evidence"][0]
    assert "unverified" in evidence["source"] and "pasted" in evidence["model"]
    task = DRAFT | {"prior": {"turn": item["turn"], "quote": "Test a boundary"}}
    message = preview(env, task)
    assert json.loads(message["text"])["evidence"]["quote"] == "Test a boundary"
    assert json.loads(message["text"])["evidence"]["unverified_manual"]
    assert "slot +=" not in message["text"] and "u64::MAX" not in message["text"]
    support(env, True)
    backup = home / "saved.sqlite3"
    cli(env, "--backup", backup)
    other = home / "copy"
    clone = check_live.setup(other, other / "data")
    cli(clone, "--restore", backup)
    assert (
        op(clone, "read_answer", project=1, turn=item["turn"])["answer"]["text"]
        == REPLY
    )
    for i, sql in enumerate(
        [
            "UPDATE threads SET model='Claude Code'",
            "UPDATE turns SET answer='tampered'",
            "UPDATE role_runs SET manual_reply_hash=NULL",
            "UPDATE turns SET duration_ns=10",
        ]
    ):
        fresh = home / ("tamper-" + str(i))
        fork = check_live.setup(fresh, fresh / "data")
        cli(fork, "--restore", backup)
        with sqlite3.connect(fresh / "data/formation/chats.sqlite3") as db:
            db.execute(sql)
        support(fork, False)
    print(
        "Manual attribution in exports, reviewed excerpt, backup, restore and four changed archives refused."
    )
    ref = history["files"][0]["id"]
    plan = local.call(
        env, op="preview_cleanup", project=1, scope={"source": {"reference": ref}}
    )[-1]["plan"]
    local.call(env, op="apply_cleanup", ticket=plan["ticket"], confirmation="DELETE 1")
    op(env, "record_manual", False, **req)
    op(env, "preview", False, draft=task)
    assert not op(env, "home")["home"]["recent"]
    assert not marker.exists() and counts(root) == [0] * 3
    print(
        "Source withdrawal removed the linked manual reply and invalidated subsequent selection and receipt reuse."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        test(Path(tmp))
