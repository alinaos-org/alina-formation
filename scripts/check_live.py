"""Packaged multi-provider regression. Use synthetic native processes and loopback only."""

import json
import os
import sqlite3
import subprocess as sp
import tempfile
from pathlib import Path

import check_local as local

GEMINI = "gemini-4-hydrogen-medium"
PROMPT = "How do we preserve a decision?"
REQUEST = {
    "op": "ask",
    "project": 1,
    "prompt": PROMPT,
    "model": local.MODEL,
    "included_only_confirmed": True,
    "codex": True,
    "claude": True,
    "gemini": GEMINI,
}

CLIENT = """#!/usr/bin/env python3
import os,sys,json,time
from pathlib import Path
a=sys.argv[1:]
root=Path.home()
who=root.name
assert not any(k.startswith(("ANTHROPIC", "OPENAI", "GEMINI","GOOGLE","CLAUDE_CODE_OAUTH")) for k in os.environ)
def flag(name):
    return a[a.index(name)+1]
def emit(**kw):
    print(json.dumps(kw),flush=True)
def read():
    return json.loads(sys.stdin.readline())
def record(prompt):
    with (root/"requests").open("a") as f:print(json.dumps(prompt),file=f)
def see(pictures):
    # Which pictures came with one prompt, by digest.
    import hashlib
    with (root/"pictures").open("a") as f:print(json.dumps([hashlib.sha256(p).hexdigest() for p in pictures]),file=f)
def reply(default):
    if (root/"blind").exists():
        request=json.loads((root/"requests").read_text().splitlines()[-1])
        packet=json.loads(request.splitlines()[-1])
        combined="reviews" in packet
        answers=packet["answers"]
        assert len(answers)==4
        quotes=[t.splitlines()[0] for t in answers]
        if (root/("bad-final" if combined else "bad-review")).exists():
            quotes.reverse()
        friday="ABCD"[next(i for i,t in enumerate(answers) if t.startswith("Ship Friday"))]
        if combined:
            for report in packet["reviews"]:
                assert report["proposal"]["quotes"]==quotes or (root/"bad-final").exists()
                assert report["proposal"]["consensus"].startswith("["+friday+"]")
        scenario="combined" if combined else who
        if combined and (root/"scenario").exists():
            scenario=(root/"scenario").read_text()
        if any("all support shifts" in answer for answer in answers):
            scenario="facts"
        if "clarifications" in packet:
            assert set(packet)=={"question","answers","previous","clarifications"}
            latest=packet["clarifications"][-1]
            assert latest["question"]==packet["previous"]["proposal"]["verify"]
            scenario="updated" if "Monday" in latest["answer"] else "claude"
        action, factual, priorities, advice, check={
            "codex":("withhold","none","none","Confirm support and test rollback before release.",
                "Who can cover the pilot and confirm a tested rollback?"),
            "claude":("clarify","none","unresolved","Decide how much weekend risk is acceptable before setting a date.",
                "Would you trade a Friday launch for better support on Monday?"),
            "antigravity":("proceed","none","resolved","Rehearse recovery on Friday to reduce risk before launch.",
                "Would a failed rehearsal rule out a Monday pilot?"),
            "combined":("withhold","none","unresolved","Wait for current coverage and a rollback test before choosing a release date.",
                "Check the weekend support roster and the latest rollback test."),
            "facts":("withhold","unresolved","none","Hold the release until the conflicting staffing claims are resolved.",
                "Check Friday’s signed duty roster for an unfilled support shift."),
            "updated":("proceed","none","resolved","Schedule the pilot for Monday. You put support coverage ahead of a faster launch.",
                "Confirm the Monday support lead before announcing the pilot."),
        }[scenario]
        differences={
            "facts":"One answer says every Friday shift is covered. Another reports an unfilled shift on the same day.",
            "claude":"An early pilot favors speed. Waiting favors support coverage. The preferred tradeoff is unclear.",
            "antigravity":"A rehearsal keeps work moving without committing to a launch during limited support.",
            "updated":"[A] still favors Friday. Your preference for coverage outweighs the benefit of starting early.",
        }
        proposal=dict(
            recommendation=advice,
            consensus="["+friday+"] proposes a Friday pilot. No shared release date.",
            disagreement=differences.get(scenario,"An early pilot favors speed. Waiting favors support coverage. The answers do not confirm rollback readiness."),
            verify=check,
            quotes=quotes)
        if (root/("wrong-final" if combined else "wrong-review")).exists():
            action="proceed"
        return json.dumps(dict(insufficient=scenario in ("combined","codex"),
            conflict=dict(factual=factual,priorities=priorities),action=action,
            outdated=scenario=="combined",proposal=proposal))
    file=root/"synthesis"
    return file.read_text() if file.exists() else default
def wait_for_pipe_flag(name):
    deadline=time.monotonic()+3
    while not (root/name).exists():
        assert time.monotonic()<deadline, name
        time.sleep(.005)
def small_pipe():
    if (root/"limit-pipe").exists():
        import fcntl
        # Unlike the other two protocols, the scripted Claude prompt has
        # no initial response. Force the second status check to start first,
        # then release it only after the test pipe has the required capacity.
        if who=="claude":
            wait_for_pipe_flag("second-check")
        assert fcntl.fcntl(0,fcntl.F_SETPIPE_SZ,4096)==4096
        (root/"pipe-ready").touch()
def before_prompt():
    if (root/"limit-pipe").exists():
        import select
        assert select.select([sys.stdin],[],[],5)[0]
        (root/"partial").write_text(str(os.getpid()))
        time.sleep(6 if (root/"stall").exists() else 0.08)
def pause():
    deadline = time.monotonic() + 12
    while (root/"reader-hold").exists() and time.monotonic() < deadline:
        time.sleep(0.05)
    if (root/"hold").exists():time.sleep(20)
    if (root/"slow").exists():time.sleep(2.5)
    time.sleep(.15)
if who=="codex":
    assert os.environ["CODEX_HOME"]==str(root) and "shell_tool" in a and "plugins" in a
    assert read()["method"]=="initialize"
    emit(id=1,result={})
    assert read()["method"]=="initialized"
    assert read()["method"]=="account/read"
    emit(id=2,result={"account":{"type":"chatgpt","planType":"business" if (root/"business").exists() else "pro","email":"PRIVATE_SENTINEL"}})
    assert read()["method"]=="account/rateLimits/read"
    limits={"limitId":"codex","primary":{"usedPercent":12},"credits":{"hasCredits":(root/"credits").exists(),"unlimited":False}}
    if (root/"missing-credits").exists(): del limits["credits"]
    if (root/"low").exists():limits["secondary"]={"usedPercent":93}
    if (root/"full").exists():limits["primary"]["usedPercent"]=100
    if (root/"resets").exists():limits["primary"]["resetsAt"]=int((root/"resets").read_text())
    if (root/"malformed").exists():limits["secondary"]={"usedPercent":"unknown"}
    report={"rateLimits":limits,"ordinaryUsageAllowed":not (root/"deny").exists()}
    if (root/"conflict").exists():
        report["rateLimitsByLimitId"]={"codex":limits}
        report["rateLimits"]=dict(limits,credits={"hasCredits":True,"unlimited":False})
    emit(id=3,result=report)
    line=sys.stdin.readline()
    if not line:sys.exit()
    req=json.loads(line)["params"]
    if "model" in req:assert req["model"]=="codex-example"
    assert req["approvalPolicy"]=="never" and req["sandbox"]=="read-only" and req["ephemeral"]
    if (root/"revoked").exists():emit(method="account/updated",params={})
    if (root/"changed").exists():emit(method="account/rateLimits/updated",params={})
    small_pipe()
    emit(id=4,result={"serviceTier":"fast" if (root/"fast").exists() else None,"thread":{"id":"th","modelProvider":"openai","ephemeral":True},"model":"codex-example","sandbox":{"type":"readOnly","networkAccess":False},"approvalPolicy":"never"})
    before_prompt()
    msg=read()
    if msg["method"]=="model/list":
        emit(id=6,result={"data":[{"model":"codex-example","inputModalities":["text"] if (root/"sightless").exists() else ["text","image"]}]})
        msg=read()
    msg=msg["params"]["input"]
    assert msg[-1]["type"]=="text" and all(p["type"]=="localImage" for p in msg[:-1])
    see([Path(p["path"]).read_bytes() for p in msg[:-1]])
    record(msg[-1]["text"])
    emit(id=5,result={"turn":{"id":"t"}})
    def event(method,**kw):
        emit(method=method,params=dict(threadId="th",turnId="t",**kw))
    if (root/"exhausted").exists():
        event("error",willRetry=False,error={"message":"PRIVATE_SENTINEL","codexErrorInfo":"usageLimitExceeded"})
        sys.exit()
    event("item/started",item={"type":"reasoning","text":"PRIVATE_SENTINEL"})
    item=dict(type="agentMessage",phase="final_answer",id="a")
    event("item/started",item=item)
    event("item/agentMessage/delta",itemId="a",delta=reply("Save the evidence"))
    pause()
    event("item/completed",item=dict(item,text=reply("Save the evidence with the decision.")))
    event("turn/completed",turn=dict(id="t",status="completed"))
elif who=="claude":
    if a==["auth","status","--json"]:
        if (root/"limit-pipe").exists():
            if (root/"first-check").exists():
                (root/"second-check").touch()
                wait_for_pipe_flag("pipe-ready")
            else:
                (root/"first-check").touch()
        identity="PRIVATE_SENTINEL"
        if (root/"switch").exists():
            if (root/"seen").exists():identity="SECOND_PRIVATE_SENTINEL"
            (root/"seen").touch()
        emit(email=identity,orgId="PRIVATE_SENTINEL",loginExpiresAt="2000-01-01T00:00:00Z" if (root/"expired").exists() else None,subscriptionType="unknown" if (root/"unknown").exists() else "max",authMethod="api_key" if (root/"deny").exists() else "claude.ai",loggedIn=True,apiProvider="firstParty",configDirectory=str(root/"config"))
        sys.exit()
    assert "-p" in a and flag("--tools")=="" and "--safe-mode" in a and "--include-partial-messages" in a
    if "--model" in a:assert flag("--model")=="claude-example"
    small_pipe()
    before_prompt()
    said=sys.stdin.read()
    if "--input-format" in a:
        import base64
        parts=json.loads(said)["message"]["content"]
        assert all(p["type"]=="image" for p in parts[:-1]) and parts[-1]["type"]=="text"
        see([base64.b64decode(p["source"]["data"]) for p in parts[:-1]])
        said=parts[-1]["text"]
    record(said)
    emit(type="system",subtype="init",tools=[],mcp_servers=[],apiKeySource="none")
    def event(kind,**kw):emit(type="stream_event",event=dict(type=kind,**kw))
    limits=dict(status="rejected" if (root/"reject").exists() else "allowed",isUsingOverage=(root/"overage").exists(),rateLimitType="seven_day",utilization=0.23)
    if (root/"optional").exists(): del limits["utilization"]
    if (root/"bad-percent").exists():limits["utilization"]="unknown"
    if (root/"paid-eligible").exists():limits["overageStatus"]="allowed"
    if (root/"paid-window").exists():limits["rateLimitType"]="overage"
    if (root/"warning").exists():limits["status"]="allowed_warning"
    if (root/"resets").exists():limits["resetsAt"]=int((root/"resets").read_text())
    emit(type="rate_limit_event",rate_limit_info=limits)
    event("message_start",message={"model":"claude-example"})
    event("content_block_delta",delta={"type":"thinking_delta","thinking":"PRIVATE_SENTINEL"})
    event("content_block_start",content_block={"type":"text"})
    event("content_block_delta",delta={"type":"text_delta","text":reply("Record the rationale")})
    if (root/"long").exists():
        event("message_delta",delta={"stop_reason":"max_tokens"},usage=dict(input_tokens=14,output_tokens=32000))
        # The real client goes on by itself. Formation must not wait for it.
        time.sleep(60)
    pause()
    emit(type="result",subtype="success",is_error=False,num_turns=1,stop_reason="end_turn",usage=dict(input_tokens=14,output_tokens=9),result=reply("Record the rationale and any dissent."))
elif who=="antigravity":
    if a==["login","--status"]:
        label = "PRIVATE_SENTINEL"
        if (root/"signed-out").exists():
            print("Signed out.")
            sys.exit()
        if (root/"changed-user").exists():label="SECOND_PRIVATE_SENTINEL"
        if (root/"empty-user").exists():label=""
        if (root/"ambiguous-login").exists():print("Signed out.")
        print(f"Signed in as {label} (Google OAuth).",flush=True)
        if (root/"invalid-login").exists():sys.stdout.buffer.write(b"\\xff\\n")
        sys.exit()
    assert "--no-server" in a
    opts=json.loads(flag("--settings"))
    assert not opts["useG1Credits"] and "command(*)" in opts["permissions"]["deny"]
    if "usage" in a:
        if (root/"change-during-usage").exists():(root/"changed-user").touch()
        emit(status="SUCCESS",command={"data":{"groups":[{"name":"Gemini Models","buckets":[{"remaining_fraction":0 if (root/"deny").exists() else 1},{"remaining_fraction":0.76}]}]}})
        if (root/"two-usage-reports").exists():emit(status="FAILED")
        sys.exit(1 if (root/"usage-failed").exists() else 0)
    assert "--sandbox" in a and flag("--input-format")=="stream-json"
    if (root/"switch").exists():
        folder=root/".gemini/antigravity-cli"
        folder.mkdir(parents=True,exist_ok=True)
        (folder/"settings.json").write_text(json.dumps({"useG1Credits":True}))
    agent=flag("--agent")
    cfg=root/".gemini/config/agents"/(agent+".md")
    assert agent.startswith("formation-text-") and "tools: []" in cfg.read_text()
    assert "excludeDefaultComponents: true" in cfg.read_text() and "--disable-slash-commands" in a
    if (root/"change-during-start").exists():(root/"changed-user").touch()
    if (root/"revoke-during-start").exists():(root/"signed-out").touch()
    small_pipe()
    emit(event="init",init=dict(agent="wrong" if (root/"wrong").exists() else agent,model=flag("--model"),permission_mode="request-review"))
    before_prompt()
    record(read()["message"]["content"])
    if (root/"tool").exists():
        emit(event="step_update",step_update=dict(step_type="tool",text_delta="PRIVATE_SENTINEL"))
        emit(event="result",result=dict(status="SUCCESS",num_turns=1,response="PRIVATE_SENTINEL"))
        sys.exit()
    emit(event="step_update",step_update=dict(step_type="agent_response",text_delta=reply("Keep exact quotes")))
    pause()
    if (root/"drop").exists():sys.exit(2)
    answer="Keep exact quotes with their sources."
    if (root/"revise").exists():
        answer="Keep exact quotes with permanent source links. Record the decision, its author and any dissent."
    emit(event="result",result=dict(status="SUCCESS",num_turns=1,response=reply(answer)))
else:raise AssertionError(who)
"""


def setup(home, data):
    home.mkdir(parents=True, exist_ok=True)
    for name in ["codex", "claude", "agy"]:
        exe = home / name
        exe.write_text(CLIENT)
        exe.chmod(0o700)
    root = data / "formation"
    for sub in ["", "codex", "claude", "claude/config", "antigravity"]:
        (root / sub).mkdir(parents=True, exist_ok=True, mode=0o700)
    (root / "claude/claude").symlink_to(home / "claude")
    return dict(
        os.environ,
        HOME=str(home),
        XDG_DATA_HOME=str(data),
        PATH=f"{home}:{os.environ['PATH']}",
        ANTHROPIC_API_KEY="test",
        OPENAI_API_KEY="test",
        GEMINI_API_KEY="test",
    )


def google_has_room(env):
    """Gemini had no room and named no time. Its owner need not wait out the
    pause: a look at the plan, which sends nothing, finds room and ends it."""

    def paused():
        return local.call(env, op="subscriptions")[0]["policy"]["blocked"]

    assert paused() == [False, False, True], paused()
    look = {"op": "check_usage", "codex": False, "claude": False, "gemini": True}
    assert local.call(env, **look)[0]["status"]["available"]
    assert paused() == [False] * 3


def test_retry(env, root, server, h, denied, decision):
    def counts():
        return [sum(path == "/api/chat" for path, _ in server.seen)] + [
            len((root / name / "requests").read_text().splitlines())
            for name in ("codex", "claude", "antigravity")
        ]

    def retry(source, lane, expected=True, ok=True, **override):
        before = counts()
        request = {
            "op": "retry_live",
            "project": 1,
            "id": source["id"],
            "turn": source["turns"][lane]["id"],
            "included_only_confirmed": True,
        }
        events = local.call(env, ok=ok, **(request | override))
        assert "PRIVATE_SENTINEL" not in str(events)
        assert counts() == [
            n + int(expected and i == lane) for i, n in enumerate(before)
        ]
        if not ok:
            return
        assert events[0]["event"] == "started"
        assert all(e["lane"] == lane for e in events if "lane" in e)
        assert len([e for e in events if e["event"] == "settled"]) == 1
        child = events[-1]
        assert (
            child["threads"][0]["parent"] == source["id"] and child["decision"] is None
        )
        for i, t in enumerate(child["turns"]):
            assert t["prompt"] == PROMPT
            if i != lane:
                assert dict(t, id=0) == dict(source["turns"][i], id=0)
        return child

    for bad in [
        {"project": 2},
        {"included_only_confirmed": False},
        {"turn": denied["turns"][0]["id"]},
        {"prompt": "replacement"},
    ]:
        retry(h, 3, False, False, **bad)
    local.call(env, op="create_project", name="Another")
    retry(h, 3, False, False, project=2)
    local.call(env, op="select_project", id=1)
    server.kind = "digest"
    retry(h, 0, False, False)
    server.kind = "normal"
    for i in range(4):
        child = retry(h, i)
        assert child["turns"][i]["state"] == "complete"
        for j, s in enumerate(child["threads"][0]["sources"]):
            assert s["chat"] == (child["id"] if i == j else h["id"])
    assert len(child["attempts"]) == 8
    google = [v for v in child["attempts"] if v["origin"] == "gemini"]
    assert [v["number"] for v in google] == [1, 2]
    assert all(len(v["started"]) == 19 for v in google)
    turns = [v["turn"] for v in google]
    compare = {"op": "compare_attempts", "project": 1, "id": h["id"], "turns": turns}
    before = counts()
    assert local.call(env, **compare)[0]["answers"] == [h["turns"][3]["answer"]] * 2
    for wrong in [
        {"id": denied["id"]},
        {"project": 2},
        {"turns": turns[::-1]},
        {"turns": [turns[0], turns[0]]},
        {"turns": [h["turns"][0]["id"], turns[1]]},
    ]:
        local.call(env, ok=False, **(compare | wrong))
    local.call(env, op="select_project", id=2)
    local.call(env, ok=False, **(compare | {"project": 2}))
    local.call(env, op="select_project", id=1)
    assert counts() == before
    # Export uses the source identifiers even though the review owns fresh turn IDs.
    saved = local.call(
        env,
        op="save_decision",
        id=child["id"],
        decision={
            **decision,
            "revision": 0,
            "citations": [
                {"turn": t["id"], "quote": t["answer"]} for t in child["turns"]
            ],
        },
    )[-1]["decision"]
    exported = local.call(
        env,
        op="export_decision",
        id=child["id"],
        revision=saved["revision"],
        format="json",
    )[-1]
    evidence = json.loads(Path(exported["path"]).read_text())["evidence"]
    assert [e.get("source_turn") for e in evidence] == [
        t["id"] for t in h["turns"][:3]
    ] + [None]
    original = local.call(env, op="history", id=h["id"])[-1]
    assert original["turns"] == h["turns"] and original["decision"] == decision
    for i, name in enumerate(["codex", "claude", "antigravity"], 1):
        flag = root / name / "deny"
        flag.touch()
        blocked = retry(h, i, False)
        assert blocked["turns"][i]["state"] == "interrupted"
        flag.unlink()
    google_has_room(env)
    wrong = root / "antigravity/wrong"
    wrong.touch()
    assert retry(h, 3, False)["turns"][3]["state"] == "interrupted"
    wrong.unlink()
    tool = root / "antigravity/tool"
    tool.touch()
    failed = retry(denied, 3)
    assert (
        failed["turns"][3]["state"] == "interrupted"
        and not failed["turns"][3]["answer"]
    )
    tool.unlink()
    recovered = retry(failed, 3)
    assert recovered["turns"][3]["state"] == "complete"
    google = [v for v in recovered["attempts"] if v["origin"] == "gemini"]
    assert [v["number"] for v in google] == [1, 2, 3]
    query = {
        "op": "compare_attempts",
        "project": 1,
        "id": recovered["id"],
        "turns": [google[1]["turn"], google[2]["turn"]],
    }
    assert local.call(env, **query)[0]["answers"] == [
        "",
        recovered["turns"][3]["answer"],
    ]
    assert not list((root / "antigravity/.gemini/config/agents").glob("*.md"))
    local.call(env, op="delete", id=failed["id"])
    retry(failed, 3, False, False)
    reopened = local.call(env, op="history", id=recovered["id"])[-1]
    assert reopened["turns"] == recovered["turns"]
    local.call(env, ok=False, **query)
    assert [v["number"] for v in reopened["attempts"] if v["origin"] == "gemini"] == [
        1,
        3,
    ]
    assert reopened["threads"][0]["sources"][0]["chat"] == denied["id"]
    print(
        "Single-provider retries, copied sources, rechecks, tool denial and deletion passed."
    )


def exercise(home, server):
    env = setup(home, home / "data")
    root = home / "data/formation"

    def run(ok=True, **kw):
        events = local.call(env, ok=ok, **(REQUEST | kw))
        assert "PRIVATE_SENTINEL" not in str(events)
        return events

    assert (
        local.call(env, op="check_usage", codex=False, claude=False, gemini=True)[0][
            "origin"
        ]
        == "gemini"
    )
    assert not (root / "chats.sqlite3").exists()
    for change in [
        {"included_only_confirmed": False},
        {"project": 2},
        {"gemini": "unknown"},
        {"prompt": "/command"},
        {"codex": False, "claude": False, "gemini": None},
    ]:
        run(False, **change)
    assert not server.seen
    checks = {"op": "check_usage", "codex": True, "claude": True, "gemini": True}
    checked = local.call(env, **checks)
    assert checked[-1]["event"] == "usage_checked"
    plans = {e["origin"]: e["status"] for e in checked[:-1]}
    assert (
        plans["codex"]["primary"] == 12 and plans["gemini"]["minimum_remaining"] == 76
    )
    assert plans["claude_code"]["used"] is None
    assert not list(root.glob("*/requests")) and not server.seen
    assert "PRIVATE_SENTINEL" not in str(checked)
    events = run()
    assert any(
        e["event"] == "plan"
        and e["origin"] == "claude_code"
        and e["status"]["used"] == 23
        for e in events
    )
    h = events[-1]
    assert h["event"] == "history", events[-2:]
    assert [t["state"] for t in h["turns"]] == ["complete"] * 4, h["turns"]
    assert h["turns"][2]["input_tokens"] == 14 and h["turns"][2]["output_tokens"] == 9
    assert [t["prompt"] for t in h["turns"]] == [PROMPT] * 4
    assert [s["origin"] for s in h["threads"][0]["sources"]] == [
        "ollama",
        "codex",
        "claude_code",
        "gemini",
    ]
    assert {e["lane"] for e in events if e["event"] == "delta"} == set(range(4))
    assert [b["messages"] for path, b in server.seen if path == "/api/chat"] == [
        [{"role": "user", "content": PROMPT}]
    ]

    def call(**kw):
        return local.call(env, **kw)[-1]

    for provider in ["codex", "claude", "antigravity"]:
        assert (root / provider / "requests").read_text().splitlines() == [
            json.dumps(PROMPT)
        ]
        (root / provider / "deny").touch()
    plans = {e["origin"]: e["status"] for e in local.call(env, **checks)[:-1]}
    assert plans["codex"]["included"] is False and plans["gemini"]["available"] is False
    assert plans["claude_code"]["kind"] == "unavailable"
    denied = run()[-1]
    assert [t["state"] for t in denied["turns"]] == ["complete"] + ["interrupted"] * 3
    for provider in ["codex", "claude", "antigravity"]:
        assert len((root / provider / "requests").read_text().splitlines()) == 1
        (root / provider / "deny").unlink()
    google_has_room(env)
    key = h["id"]
    assert call(op="history", id=key)["turns"] == h["turns"]
    d = call(
        op="save_decision",
        id=key,
        decision={
            "title": "Review",
            "conclusion": "Capture the sources",
            "dissent": "",
            "revision": 0,
            "citations": [{"turn": t["id"], "quote": t["answer"]} for t in h["turns"]],
        },
    )["decision"]
    for fmt in ["json", "markdown"]:
        content = Path(
            call(op="export_decision", id=key, revision=d["revision"], format=fmt)[
                "path"
            ]
        ).read_text()
        assert (
            "Google Gemini" in content
            and "session import" not in content
            and "PRIVATE_SENTINEL" not in content
        )
        if fmt == "json":
            assert [e["lane"] for e in json.loads(content)["evidence"]] == list("ABCD")
    test_retry(env, root, server, h, denied, d)
    call(op="delete", id=key)
    (root / "antigravity/drop").touch()
    pair = run(codex=False, claude=False)[-1]
    broken = pair["turns"]
    assert (
        broken[0]["state"] == "complete"
        and broken[1]["answer"] == "Keep exact quotes"
        and broken[1]["state"] == "interrupted"
    )
    (root / "antigravity/drop").unlink()
    before = len(server.seen)
    repaired = call(
        op="retry_live",
        project=1,
        id=pair["id"],
        turn=broken[1]["id"],
        included_only_confirmed=True,
    )
    assert repaired["turns"][1]["state"] == "complete" and len(server.seen) == before
    assert call(op="history", id=pair["id"])["turns"] == broken
    prior = len((root / "antigravity/requests").read_text().splitlines())
    assert call(
        op="compare_attempts",
        project=1,
        id=repaired["id"],
        turns=[broken[1]["id"], repaired["turns"][1]["id"]],
    )["answers"] == [broken[1]["answer"], repaired["turns"][1]["answer"]]
    (root / "antigravity/hold").touch()
    unrelated = root / "antigravity/.gemini/config/agents/formation-text-4000000.md"
    unrelated.write_text("Do not delete")
    unrelated.chmod(0o600)
    safe = root / "antigravity/question-4000000"
    safe.mkdir(mode=0o700)
    for lane, crash in [(3, False), (3, True), (1, False), (1, True)]:
        with sp.Popen([local.WORKER], env=env, stdin=sp.PIPE, stdout=sp.PIPE) as p:
            # The final active lane must finish local cleanup even if no peers remain.
            p.stdin.write(
                local.request(**REQUEST)
                if lane == 3
                else local.request(
                    op="retry_live",
                    project=1,
                    id=pair["id"],
                    turn=broken[1]["id"],
                    included_only_confirmed=True,
                )
            )
            p.stdin.flush()
            start = json.loads(p.stdout.readline())
            for line in p.stdout:
                e = json.loads(line)
                if e["event"] == "delta" and e["lane"] == lane:
                    break
            else:
                raise AssertionError("no Gemini delta")
            if crash:
                p.kill()
            else:
                p.stdin.write((json.dumps({"stop": lane}) + "\n").encode())
                p.stdin.flush()
            p.communicate(timeout=6)
        agent = root / f"antigravity/.gemini/config/agents/formation-text-{p.pid}.md"
        workspace = root / f"antigravity/question-{p.pid}"
        if not crash:
            assert not agent.exists() and not workspace.exists(), (
                "Stop leaked temporary Gemini files"
            )
        restored = call(op="history", id=start["id"])
        assert not agent.exists() and not workspace.exists(), (
            "Crash recovery left Gemini files"
        )
        assert restored["turns"][-1]["state"] == "interrupted"
        if not crash or lane == 1:
            assert all(t["state"] == "complete" for t in restored["turns"][:lane])
    assert unrelated.read_text() == "Do not delete" and safe.is_dir()
    assert len((root / "antigravity/requests").read_text().splitlines()) == prior + 4
    with sqlite3.connect(root / "chats.sqlite3") as db:
        assert not db.execute("pragma foreign_key_check").fetchall()
        assert db.execute("select count(*) from reservations").fetchone() == (0,)
    print(
        "Four streams, routing, refusal, evidence, per-client stop and crash recovery passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp:
        server = local.fixture()
        try:
            exercise(Path(temp), server)
        finally:
            server.shutdown()
            server.server_close()
