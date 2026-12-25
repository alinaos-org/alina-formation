"""Offline approval, attribution and provider-boundary checks on a disposable profile."""

import json
import os
import sqlite3
import tempfile
from pathlib import Path

import check_local as local


def review(env, comparison):
    tid = comparison["id"]
    turns = comparison["turns"]
    items = [{"turn": t["id"], "quote": t["answer"].strip()} for t in turns]
    if items[0]["quote"] == "Hello world":
        items[0]["quote"] = "Hello"
        items[1]["quote"] = "Other"

    def op(command, **kw):
        return local.call(env, op=command, id=tid, **kw)[-1]

    record = {
        "title": "Decision 🌙",
        "conclusion": "Choose the first proposal.",
        "dissent": "The second is faster.",
        "citations": items,
        "revision": 0,
    }
    saved = op("save_decision", decision=record)["decision"]
    assert op("history")["decision"] == saved
    assert saved["revision"] > 0
    op("save_decision", decision=record, ok=False)
    bad = dict(saved, citations=[items[0], dict(items[1], quote="Invented text")])
    op("save_decision", decision=bad, ok=False)
    assert op("history")["decision"] == saved
    updated = op("save_decision", decision=dict(saved, conclusion="Keep both."))[
        "decision"
    ]
    revision = updated["revision"]
    assert revision > saved["revision"]
    op("delete_decision", revision=saved["revision"], ok=False)
    op("export_decision", revision=saved["revision"], format="json", ok=False)
    paths = [
        Path(op("export_decision", revision=revision, format=f)["path"])
        for f in ("markdown", "json", "json")
    ]
    assert len(set(paths)) == 3
    for p in paths:
        assert (
            p.parent == Path(env["HOME"]) / "Downloads"
            and p.stat().st_mode & 0o077 == 0
        )
        text = p.read_text()
        assert "Keep both." in text and turns[0]["prompt"] not in text
        if items[0]["quote"] == "Hello":
            assert "world" not in text
        if p.suffix == ".md":
            assert all(i["quote"] in text for i in items)
    exported = json.loads(paths[1].read_text())
    assert exported["dissent"] == saved["dissent"]
    for t, c in zip(turns, exported["evidence"], strict=True):
        assert (
            t["answer"].encode()[c["start_byte"] : c["end_byte"]].decode() == c["quote"]
        )
        assert c["turn"] == t["id"]
    assert op("delete_decision", revision=revision)["decision"] is None
    assert op("save_decision", decision=record)["decision"]["revision"] > revision
    print(
        "Decision restart, exact excerpts, rollback, stale edits, Markdown and JSON verified."
    )


# Emulate only allowed calls. Reject any prompt transmission or inherited API keys.
FIXTURE = """#!/usr/bin/env python3
import os,sys,json
assert not os.getenv("OPENAI_API_KEY")
assert os.environ["CODEX_HOME"].endswith("/formation/codex") and os.getcwd()=="/"
home=os.environ["CODEX_HOME"]
if sys.argv[-2:]==["login","status"]:
    denied=os.path.exists(os.path.join(home,"deny"))
    print("Logged in using an API key" if denied else "Logged in using ChatGPT",file=sys.stderr)
    sys.exit(1 if os.path.exists(os.path.join(home,"failed")) else 0)
assert sys.argv[-3:]==["app-server","--listen","stdio://"]
for method in ("initialize","initialized","read"):
    line=sys.stdin.readline()
    assert "Question" not in line
    req=json.loads(line)
    if method=="read":
        if req["method"]=="account/read":
            assert os.path.isfile(os.path.join(home,"allow-quota-check"))
            assert req["params"]=={"refreshToken":False}
            print(json.dumps({"id":req["id"],"result":{"account":{"type":"chatgpt"}}}),flush=True)
            req=json.loads(sys.stdin.readline())
            assert req["method"]=="account/rateLimits/read"
            print(json.dumps({"id":req["id"],"result":{"rateLimits":{"limitId":"codex"},"ordinaryUsageAllowed":False}}),flush=True)
            break
        method="thread/read"
    assert req["method"]==method
    if method=="initialized": continue
    result={}
    if method=="thread/read":
        assert not os.path.exists(os.path.join(os.environ["CODEX_HOME"],"deny"))
        result={"thread":{"id":req["params"]["threadId"],"modelProvider":"openai","model":"example","turns":[
            {"status":"completed","items":[{"type":"userMessage","content":[{"type":"text","text":"Question"}]},
               {"type":"reasoning","text":"PRIVATE_REASONING_FIXTURE"},{"type":"agentMessage","phase":"final_answer","text":"Only final"}]}]}}
    print(json.dumps({"id":req["id"],"result":result}),flush=True)
"""


def checks(home, server):
    env = dict(
        os.environ,
        HOME=str(home),
        XDG_DATA_HOME=str(home),
        OPENAI_API_KEY="synthetic-denial",
        PATH=f"{home}:{os.environ['PATH']}",
    )

    def run(op, **kw):
        return local.call(env, op=op, **kw)[-1]

    server.multi = True
    pair = run(
        "compare", project=1, models=[local.MODEL, local.SECOND], prompt="Question"
    )
    before = len(server.seen)
    review(env, pair)
    tid = pair["id"]
    turn = pair["turns"][0]["id"]
    assert run("search", query="🌙")["threads"][0]["id"] == tid
    draft = run("history", id=tid)["decision"]
    other = run("fork", id=tid, turn=turn)
    run("save_decision", id=other["id"], decision=dict(draft, revision=0), ok=False)
    run("create_project", name="Elsewhere")
    for op in ["delete_decision", "export_decision"]:
        run(
            op,
            id=tid,
            revision=draft["revision"],
            ok=False,
            **({"format": "json"} if op == "export_decision" else {}),
        )
    assert not run("search", query="🌙")["threads"]
    run("select_project", id=1)
    for provider in ("chatgpt", "claude"):
        source = {"provider": provider, "answer": "Résumé ✓", "model": "Example"}
        mixed = run("import_answer", id=tid, turn=turn, source=source)
        assert mixed["turns"][1]["answer"] == "Résumé ✓"
        assert mixed["turns"][0]["answer"] == "Hello world"
        assert mixed["turns"][0]["prompt"] == mixed["turns"][1]["prompt"]
        mid = mixed["id"]
        run("send", id=mid, model=local.MODEL, prompt="Denied", ok=False)
        run("fork", id=mid, turn=mixed["turns"][1]["id"], ok=False)
        citation = {"turn": mixed["turns"][1]["id"], "quote": "✓"}
        stored = run(
            "save_decision",
            id=mid,
            decision=dict(draft, revision=0, citations=[citation]),
        )
        path = run(
            "export_decision",
            id=mid,
            revision=stored["decision"]["revision"],
            format="json",
        )["path"]
        origin = json.loads(Path(path).read_text())["evidence"][0]
        assert "manually supplied" in origin["source"] and origin["digest"] is None
        assert origin["start_byte"] == len("Résumé ".encode())
        run("delete", id=mid)
    cli = home / "codex"
    cli.write_text(FIXTURE)
    cli.chmod(0o700)
    src = {"provider": "codex", "thread_id": "00000000-0000-7000-8000-000000000000"}
    imported = run("import_answer", id=tid, turn=turn, source=src)
    assert imported["turns"][1]["answer"] == "Only final"
    failed = home / "formation/codex/failed"
    failed.touch()
    assert (
        "ChatGPT"
        in run("import_answer", id=tid, turn=turn, source=src, ok=False)["message"]
    )
    failed.unlink()
    (home / "formation/codex/deny").touch()
    denied = run("import_answer", id=tid, turn=turn, source=src, ok=False)
    assert "ChatGPT" in denied["message"]
    assert before == len(server.seen)
    run("delete", id=tid)
    with sqlite3.connect(home / "formation/chats.sqlite3") as db:
        assert not db.execute("SELECT * FROM evidence").fetchall()
        assert not db.execute("SELECT * FROM decisions").fetchall()
        assert not db.execute("PRAGMA foreign_key_check").fetchall()
    print(
        "Project and source isolation, Unicode, import provenance, account denial and cascade deletion passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder:
        server = local.fixture()
        try:
            checks(Path(folder), server)
        finally:
            server.shutdown()
            server.server_close()
