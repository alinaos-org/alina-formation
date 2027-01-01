"""Offline subscription client checks with synthetic profiles and local answers."""

import json
import os
import re
import sqlite3
import subprocess
import tempfile
from pathlib import Path

import check_local as local
from check_decisions import FIXTURE

SESSION = "00000000-0000-4000-8000-000000000001"

CLAUDE = """#!/usr/bin/env python3
import os,sys,json
from pathlib import Path
home=Path.home()
config=home/"config"
assert os.environ["CLAUDE_CONFIG_DIR"]==str(config)
assert not any(k.startswith(("ANTHROPIC","CLAUDE_CODE","OPENAI")) for k in os.environ)
if sys.argv[1:]==["auth","status","--json"]:
    method=(home/"method").read_text()
    print(json.dumps({"authMethod":method,"loggedIn":method!="none","apiProvider":"firstParty",
       "configDirectory":str(config),"email":"PRIVATE_EMAIL"}))
else:
    assert Path.cwd()==home/"work"
    assert sys.argv[1:-1]==["--safe-mode","--tools","","--strict-mcp-config","--no-chrome","--permission-mode","dontAsk","--session-id"]
    (home/"interaction").touch()
"""


def install(env, prompt):
    root = Path(env["XDG_DATA_HOME"])
    cli = root / "native-fixture"
    cli.write_text(CLAUDE)
    cli.chmod(0o700)
    helper = local.ROOT / "scripts/claude_profile.sh"
    found = root / "claude-on-path"
    found.symlink_to(cli)
    subprocess.run([helper, "setup", found], env=env, check=True)
    home = root / "formation/claude"
    (home / "method").write_text("claude.ai")
    work = str(home / "work")
    folder = home / "config/projects" / re.sub("[^a-zA-Z0-9]", "-", work)
    folder.mkdir(parents=True)
    transcript = folder / (SESSION + ".jsonl")
    entries = [
        {
            "type": "api-request-route",
            "sessionId": SESSION,
            "provider": "anthropic",
            "credential": "login",
        },
        {
            "type": "user",
            "sessionId": SESSION,
            "cwd": work,
            "message": {"role": "user", "content": prompt},
        },
        {
            "type": "attachment",
            "sessionId": SESSION,
            "attachment": {"type": "environment", "text": "PRIVATE_CONTEXT"},
        },
        {
            "type": "assistant",
            "sessionId": SESSION,
            "cwd": work,
            "message": {
                "role": "assistant",
                "id": "msg_test",
                "model": "claude-example",
                "stop_reason": "end_turn",
                "content": [
                    {"type": "thinking", "thinking": "PRIVATE_REASONING_FIXTURE"},
                    {"type": "text", "text": "Claude final ✓"},
                ],
            },
        },
    ]
    signed_in = [
        {"type": "session-owner", "sessionId": SESSION, "owner": "PRIVATE_OWNER"},
        *entries[:3],
        {
            "type": "attachment",
            "sessionId": SESSION,
            "attachment": {"type": "credential_org", "name": "PRIVATE_ORG"},
        },
        {
            "type": "data-flow-records",
            "sessionId": SESSION,
            "records": ["PRIVATE_CONTEXT"],
        },
        entries[-1],
    ]
    transcript.write_text("".join(json.dumps(e) + "\n" for e in signed_in))
    return home, transcript, entries


def exercise(root, server):
    env = dict(
        os.environ,
        HOME=str(root),
        XDG_DATA_HOME=str(root),
        CLAUDE_CONFIG_DIR="/invalid",
        CLAUDE_CODE_OAUTH_TOKEN="synthetic",
        ANTHROPIC_API_KEY="synthetic",
        OPENAI_API_KEY="synthetic",
        PATH=f"{root}:{os.environ['PATH']}",
    )
    home, file, entries = install(env, "Question")
    helper = local.ROOT / "scripts/claude_profile.sh"

    def call(op, **kw):
        result = local.call(env, op=op, **kw)[-1]
        assert "PRIVATE_" not in json.dumps(result)
        return result

    original = call("send", project=1, model=local.MODEL, prompt="Question")
    extended = call(
        "send", project=1, model=local.MODEL, prompt="Question. Reply in one sentence."
    )
    before = len(server.seen)

    def compare(sid=SESSION, ok=False):
        return call(
            "import_answer",
            id=original["id"],
            turn=original["turns"][0]["id"],
            source={"provider": "claude_code", "session_id": sid},
            ok=ok,
        )

    for method in ["none", "api_key", "api_key_helper", "third_party", "oauth_token"]:
        (home / "method").write_text(method)
        call("check_claude", ok=False)
        compare()
        assert (
            subprocess.run(
                [helper, "open"], env=env, capture_output=True, check=False
            ).returncode
            != 0
        )
    assert not (home / "interaction").exists()
    (home / "method").write_text("claude.ai")
    assert call("check_claude") == {"event": "claude_status"}
    # An update puts a new version under the same name and removes the old one.
    found, old, new = (Path(env["XDG_DATA_HOME"]) / n for n in ("claude-on-path", "native-fixture", "native-next"))
    old.rename(new)
    assert "moved" in call("check_claude", ok=False)["message"]
    found.unlink()
    found.symlink_to(new)
    assert call("check_claude") == {"event": "claude_status"}
    # A wrapper that brings its own sign-in is refused, and the old link stays.
    (home / "method").write_text("oauth_token")
    other = found.with_name("claude-wrapper")
    other.symlink_to(new)
    said = subprocess.run([helper, "connect", other], env=env, capture_output=True, text=True, check=False)
    assert said.returncode == 1 and "signs in by itself" in said.stderr, said
    assert (home / "claude").readlink() == found
    (home / "method").write_text("claude.ai")
    subprocess.run([helper, "open"], env=env, capture_output=True, check=True)
    assert (home / "interaction").exists()
    compare("../not-a-session")
    data = file.read_bytes()
    file.unlink()
    compare()
    file.symlink_to(home / "method")
    compare()
    file.unlink()
    route, user, meta, answer = entries
    msg = answer["message"]
    for invalid in [
        [dict(route, credential="key"), user, answer],
        [dict(route, provider="customEndpoint"), user, answer],
        [route, user, dict(answer, sessionId="different")],
        [route, user, dict(answer, isSidechain=True)],
        [route, user, dict(answer, cwd="/other")],
        [route, user, dict(answer, message=dict(msg, stop_reason="max_tokens"))],
        [route, user, dict(answer, message=dict(msg, content=[{"type": "tool_use"}]))],
        [route, user, dict(meta, attachment={"type": "file"}), answer],
        [route, dict(user, message={"role": "user", "content": "Wrong"}), answer],
        [route, user, answer, user],
        [route, user, answer, answer],
        [route, user],
        [user, answer],
    ]:
        file.write_text("".join(json.dumps(e) + "\n" for e in invalid))
        compare()
    assert len(call("history", id=None)["threads"]) == 2
    file.write_bytes(data)
    mixed = compare(ok=True)
    assert mixed["turns"][1]["answer"] == "Claude final ✓"
    assert mixed["turns"][0]["answer"] == "Hello world"
    assert not any("PRIVATE_" in str(t) for t in mixed["turns"])
    cli = root / "codex"
    cli.write_text(FIXTURE)
    cli.chmod(0o700)
    # A formatting instruction is still part of the prompt. Keep the two
    # local answers distinct and reject the mismatched import without inference.
    denied = call(
        "import_answer",
        id=extended["id"],
        turn=extended["turns"][0]["id"],
        source={"provider": "codex", "thread_id": SESSION},
        ok=False,
    )
    assert "differs" in denied["message"]

    codex = call(
        "import_answer",
        id=original["id"],
        turn=original["turns"][0]["id"],
        source={"provider": "codex", "thread_id": SESSION},
    )
    assert codex["turns"][1]["answer"] == "Only final"
    # Both native imports must remain distinguishable from manual pastes.
    ids = [original["turns"][0]["id"], codex["turns"][1]["id"], mixed["turns"][1]["id"]]
    variant = extended["turns"][0]["id"]
    options = call("comparison_choices", project=1)["choices"]
    assert {x["source"]["turn"] for x in options} == {*ids, variant}
    assert [x["source"]["origin"] for x in options[:2]] == ["codex", "claude_code"]

    def save(turns, allow=False, ok=True):
        return call(
            "save_comparison",
            project=1,
            turns=turns,
            allow_different_prompts=allow,
            ok=ok,
        )

    save([ids[0], variant, ids[2]], True, False)
    save([variant, *ids[1:]], ok=False)
    different = save([variant, *ids[1:]], True)
    assert different["turns"][0]["prompt"] != different["turns"][1]["prompt"]
    disagreement = call(
        "save_decision",
        id=different["id"],
        decision={
            "title": "Wording",
            "conclusion": "Review the wording",
            "dissent": "",
            "revision": 0,
            "citations": [{"turn": different["turns"][2]["id"], "quote": "✓"}],
        },
    )["decision"]
    for fmt in ("json", "markdown"):
        text = Path(
            call(
                "export_decision",
                id=different["id"],
                revision=disagreement["revision"],
                format=fmt,
            )["path"]
        ).read_text()
        assert "Reply in one sentence" not in text
        if fmt == "json":
            assert json.loads(text)["questions_differ"] is True
        else:
            assert "differently worded" in text
    call("delete", id=different["id"])
    call("delete", id=extended["id"])
    save([variant, *ids[1:]], True, False)
    call("create_project", name="Separate")
    call("comparison_choices", project=1, ok=False)
    save(ids, ok=False)
    call("select_project", id=1)
    triple = save(ids)
    key = triple["id"]
    turns = triple["turns"]
    assert [t["lane"] for t in turns] == [0, 1, 2]
    assert [t["answer"] for t in turns] == [
        "Hello world",
        "Only final",
        "Claude final ✓",
    ]
    assert len(call("comparison_choices", project=1)["choices"]) == 3
    call("send", id=key, model=local.MODEL, prompt="Blocked", ok=False)
    call("fork", id=key, turn=turns[0]["id"], ok=False)
    call(
        "import_answer",
        id=key,
        turn=turns[0]["id"],
        source={"provider": "claude", "model": "mock", "answer": "fake"},
        ok=False,
    )
    draft = {
        "title": "All three",
        "conclusion": "Use the three replies",
        "dissent": "",
        "revision": 0,
        "citations": [{"turn": t["id"], "quote": t["answer"]} for t in turns],
    }
    call(
        "save_decision",
        id=key,
        decision=dict(
            draft, citations=[{"turn": ids[2], "quote": turns[-1]["answer"]}]
        ),
        ok=False,
    )
    record = call("save_decision", id=key, decision=draft)["decision"]
    for session, source in [(mixed, "Claude Code"), (codex, "Codex")]:
        tid = session["id"]
        assert call("history", id=tid)["turns"] == session["turns"]
        call("fork", id=tid, turn=session["turns"][1]["id"], ok=False)
        call("send", id=tid, lane=0, model=local.MODEL, prompt="Blocked", ok=False)
        citations = [{"turn": t["id"], "quote": t["answer"]} for t in session["turns"]]
        saved = call(
            "save_decision",
            id=tid,
            decision={
                "title": "Review",
                "conclusion": "Keep both",
                "dissent": "",
                "revision": 0,
                "citations": citations,
            },
        )
        for fmt in ("markdown", "json"):
            exported = Path(
                call(
                    "export_decision",
                    id=tid,
                    revision=saved["decision"]["revision"],
                    format=fmt,
                )["path"]
            ).read_text()
            assert (
                f"{source} session import" in exported
                and "PRIVATE_" not in exported
                and SESSION not in exported
            )
        call("delete", id=tid)
    reopened = call("history", id=key)
    assert reopened["turns"] == turns and reopened["decision"] == record
    for fmt in ("json", "markdown"):
        text = Path(
            call("export_decision", id=key, revision=record["revision"], format=fmt)[
                "path"
            ]
        ).read_text()
        assert "Claude Code session import" in text and "Codex session import" in text
        if fmt == "json":
            assert json.loads(text)["questions_differ"] is False
            evidence = json.loads(text)["evidence"]
            assert [e["lane"] for e in evidence] == list("ABC")
            assert [e["source_turn"] for e in evidence] == ids
    call("delete", id=key)
    (root / "formation/codex/allow-quota-check").touch()
    for provider in ["codex", "claude"]:
        finished = subprocess.run(
            [
                local.ROOT / "scripts/compare_session.py",
                provider,
                str(original["id"]),
                str(original["turns"][0]["id"]),
            ],
            env=env,
            capture_output=True,
            input=SESSION + "\n",
            text=True,
            check=True,
            timeout=30,
        )
        assert "Reopened both answers" in finished.stdout
        assert "PRIVATE_" not in finished.stdout and SESSION not in finished.stdout
        (saved,) = [r for r in call("history", id=None)["threads"] if r["imported"]]
        call("delete", id=saved["id"])
    assert len(server.seen) == before and file.read_bytes() == data
    with sqlite3.connect(home.parent / "chats.sqlite3") as db:
        assert not db.execute("PRAGMA foreign_key_check").fetchall()
        assert db.execute("SELECT count(*) FROM threads").fetchone() == (1,)
    print(
        "Three-way decisions, both session imports, login denial, input validation, restart, decision export and deletion passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder:
        server = local.fixture()
        try:
            exercise(Path(folder), server)
        finally:
            server.shutdown()
            server.server_close()
