"""Exercise the packaged limits, recovery and account check on synthetic profiles."""

import json
import os
import sqlite3
import tempfile
from pathlib import Path

import check_local as local

PROBE = """#!/usr/bin/env python3
import json,os,sys
from pathlib import Path
home=Path(os.environ["CODEX_HOME"])
assert Path.home()==home and home.name=="codex"
assert "OPENAI_API_KEY" not in os.environ and os.getcwd()=="/"
mode=(home/"fixture").read_text()
for method in ("initialize","initialized","account/read","account/rateLimits/read"):
    req=json.loads(sys.stdin.readline())
    assert req["method"]==method
    if method=="initialized": continue
    result={}
    if method=="account/read":
        assert req["params"]=={"refreshToken":False}
        result={"account":{"type":"apiKey" if mode=="api" else "chatgpt","email":"SENSITIVE"}}
        if mode=="signed_out": result["account"]=None
    if method=="account/rateLimits/read":
        (home/"checked").touch()
        assert req["params"] is None
        if mode=="revoked":
            print(json.dumps({"id":req["id"],"error":{"message":"SENSITIVE"}}),flush=True)
            break
        result={"ordinaryUsageAllowed":None if mode=="unknown" else True,"accountId":"SENSITIVE",
            "rateLimits":{"limitId":"codex","primary":{"usedPercent":32},
            "secondary":{"usedPercent":100 if mode=="exhausted" else 81},
            "credits":{"balance":"0.000","hasCredits":False,"unlimited":False}}}
    print(json.dumps({"id":req["id"],"result":result}),flush=True)
if sys.stdin.read(): (home/"unexpected").touch()
"""


def check(home):
    env = dict(
        os.environ,
        HOME=str(home),
        XDG_DATA_HOME=str(home),
        CODEX_HOME="/invalid",
        OPENAI_API_KEY="denied",
        PATH=f"{home}:{os.environ['PATH']}",
    )

    def call(op, **kwargs):
        event = local.call(env, op=op, **kwargs)[-1]
        assert "SENSITIVE" not in json.dumps(event)
        return event

    def caps(n):
        return {"profile": n, "project": n, "comparison": n}

    # Upgrade an existing v3 profile with review evidence in place.
    path = home / "formation/chats.sqlite3"
    path.parent.mkdir(mode=0o700)
    with sqlite3.connect(path) as db:
        db.execute("PRAGMA foreign_keys=ON")
        for version in range(1, 4):
            db.executescript((local.ROOT / f"local/src/v{version}.sql").read_text())
        db.executescript("""
            INSERT INTO threads(title,model,digest) VALUES('Example','model','digest');
            INSERT INTO turns(thread,prompt,answer,state) VALUES(1,'Question','Final','complete');
            INSERT INTO decisions VALUES(1,1,'Keep this','Conclusion','');
            INSERT INTO evidence VALUES(1,0,1,0,5);
            UPDATE decision_clock SET revision=1;
        """)
    path.chmod(0o600)
    assert call("history", id=1)["decision"]["citations"] == [
        {"turn": 1, "quote": "Final"}
    ]
    assert call("limits", project=1)["caps"] == caps("0.00")

    def save(rev, amounts, ok=True):
        return call("set_limits", project=1, revision=rev, caps=amounts, ok=ok)

    def preview(rev, a, b, ok=True):
        return call("preview_cost", project=1, revision=rev, lanes=[a, b], ok=ok)

    preview(0, "0", "0.000001", False)
    assert save(0, caps("1"))["revision"] == 1
    save(0, caps("2"), False)
    save(1, dict(caps("2"), comparison="0.0000001"), False)
    assert preview(1, "0.999999", "0.000001")["total"] == "1.00"
    preview(1, "1", "0.000001", False)
    preview(1, "1", "", False)
    with sqlite3.connect(path) as db:
        assert db.execute("PRAGMA user_version").fetchone() == (32,)
        assert not db.execute("SELECT * FROM reservations").fetchall()
        for state in ("started", "reserved"):
            db.execute(
                "INSERT INTO reservations(project,revision,day,maximum,state) VALUES(1,1,date('now'),400000,?)",
                (state,),
            )
    assert call("limits", project=1)["project"] == {
        "held": "0.40",
        "spent": "0.00",
        "remaining": "0.60",
    }
    assert "project" in preview(1, "0.61", "0", False)["message"]
    assert save(1, caps("0.2"))["profile"]["remaining"] == "0.00"
    preview(1, "0", "0", False)
    call("create_project", name="Other")
    call("limits", project=1, ok=False)
    assert call("limits", project=2)["caps"] == dict(caps("0.00"), profile="0.20")
    call("set_limits", project=2, revision=2, caps=caps("1"))
    assert (
        "profile"
        in call("preview_cost", project=2, revision=3, lanes=["0.1", "0.6"], ok=False)[
            "message"
        ]
    )
    with sqlite3.connect(path) as db:
        db.execute(
            "INSERT INTO reservations(project,revision,day,maximum,state,actual) VALUES(2,3,date('now'),50000,'settled',50000)"
        )
    call("delete_project", id=2)
    assert call("limits", project=1)["profile"]["remaining"] == "0.55"
    with sqlite3.connect(path) as db:
        assert db.execute("SELECT state FROM reservations ORDER BY id").fetchall() == [
            ("uncertain",),
            ("released",),
            ("settled",),
        ]
        assert db.execute("PRAGMA integrity_check").fetchone() == ("ok",)
    print(
        "Limits, rollback, holds, project isolation, revision checks and restart passed."
    )
    cli = home / "codex"
    cli.write_text(PROBE)
    cli.chmod(0o700)
    profile = home / "formation/codex"
    profile.mkdir(mode=0o700)
    for mode in ("api", "signed_out", "revoked", "unknown", "exhausted", "ready"):
        (profile / "fixture").write_text(mode)
        marker = profile / "checked"
        marker.unlink(missing_ok=True)
        ok = mode in ("unknown", "exhausted", "ready")
        event = call("check_codex", ok=ok)
        assert marker.exists() == (mode not in ("api", "signed_out"))
        assert not (profile / "unexpected").exists()
        if ok:
            assert (
                event["primary"] == 32
                and event["included"]
                == {"unknown": None, "exhausted": False, "ready": True}[mode]
            )
    assert b"SENSITIVE" not in path.read_bytes()
    print(
        "Codex account checks, revocation, unknown and exhausted quota, and redaction passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder:
        check(Path(folder))
