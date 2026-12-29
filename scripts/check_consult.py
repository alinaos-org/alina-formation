"""Check that a subscription client can answer a development run's requests.

Every client here is a synthetic script. No model, account or network is
used. The check covers what a model reply may and may not do: it is counted
and journaled before it is sent, it passes the owner's subscription limits,
it is parsed strictly, it never repeats by itself, it can be stopped, and
the run measures it exactly like a reply a person typed.
"""

import json
import os
import signal
import sqlite3
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import check_cycle as cyc
from check_cycle import GOAL, GOOD, ROOT, TRIPLE, WORKER, ask, call, change, git, refuse, start, wait_for
from check_live import CLIENT

EVIDENCE = cyc.EVIDENCE
ACCEPT = {"answer": "review", "verdict": "accept", "findings": ["It meets the criteria."]}
REJECT = {"answer": "review", "verdict": "reject", "findings": ["It should handle negative numbers."]}
SECRET = "PRIVATE_SENTINEL"


def test(home):
    data = home / "data"
    profile = data / "formation"
    # The clients are found the way real ones are: Codex on the search path,
    # Claude Code inside its own profile folder.
    for name in ("codex", "claude"):
        exe = home / name
        exe.write_text(CLIENT.replace("#!/usr/bin/env python3", f"#!{sys.executable}"))
        exe.chmod(0o700)
    for sub in ("", "codex", "claude", "claude/config"):
        (profile / sub).mkdir(parents=True, exist_ok=True, mode=0o700)
    (profile / "claude/claude").symlink_to(home / "claude")
    env = {
        "HOME": str(home),
        "XDG_DATA_HOME": str(data),
        "LANG": "C.UTF-8",
        "PATH": str(home),
        "ANTHROPIC_API_KEY": "KEY_SENTINEL",
        "OPENAI_API_KEY": "KEY_SENTINEL",
    }

    def main(**command):
        run = subprocess.run(
            [WORKER],
            input=(json.dumps({"v": 1, "command": command}) + "\n").encode(),
            env=env,
            capture_output=True,
            check=True,
        )
        return [json.loads(line) for line in run.stdout.splitlines()][-1]

    def answers(name, answer):
        (profile / name / "synthesis").write_text(answer if isinstance(answer, str) else json.dumps(answer))

    def sent(name):
        path = profile / name / "requests"
        return [json.loads(line) for line in path.read_text().splitlines()] if path.exists() else []

    source = home / "projects/calculator"
    (source / "src").mkdir(parents=True)
    (source / "tests").mkdir()
    (source / "src/calc.py").write_text(cyc.CALC)
    (source / "tests/test_calc.py").write_text(cyc.UNIT)
    git(source, "init", "-q", "-b", "main")
    git(source, "add", "-A")
    git(source, "commit", "-q", "-m", "First")
    first = git(source, "rev-parse", "HEAD").strip()
    main(op="create_project", name="Calculator")
    with sqlite3.connect(profile / "chats.sqlite3") as db:
        [(project,)] = db.execute("SELECT id FROM projects WHERE name='Calculator'")
    ask(env, action="link", project=project, root=str(source))
    found = ask(
        {**env, "PATH": os.pathsep.join([str(ROOT / "result-tools/bin"), os.environ.get("PATH", "")])},
        action="toolchain",
        programs=["python3", "sh", "env"],
    )
    assert not found["missing"], found
    unit = ["python3", "-B", "-m", "unittest", "discover", "-s", "tests", "-q"]
    syntax = ["python3", "-B", "-c", "import ast; ast.parse(open('src/calc.py').read())"]
    runner = {
        "schema": "formation.runner/1",
        "roots": found["roots"],
        "path": found["path"],
        "checks": [
            {"name": "unit", "argv": unit, "limits": cyc.limits()},
            {"name": "syntax", "argv": syntax, "limits": cyc.limits()},
        ],
    }
    ask(env, action="save_runner", project=project, previous=0, runner=runner)
    baseline_scopes = cyc.scopes()

    def begin(**policy):
        return call(env, action="begin", project=project, goal=GOAL, policy=policy)[0]

    def consult(run, step, client="claude", ok=True, **more):
        action = dict(action="consult", run=run, step=step, advisor={"client": client}, **more)
        return call(env, **action) if ok else refuse(env, more.pop("needle"), **action)

    def journal(run):
        return [line["summary"] for line in ask(env, action="run", run=run)["journal"]]

    def authors(run):
        return ask(env, action="evidence", run=run)["bundle"]["authors"]

    def exchanges(run):
        return ask(env, action="evidence", run=run)["bundle"]["exchanges"]

    def starts():
        with sqlite3.connect(profile / "chats.sqlite3") as db:
            return dict(db.execute("SELECT origin,sum(starts) FROM native_usage GROUP BY origin"))

    refuse(env, "at most 64 model requests", action="begin", project=project, goal=GOAL, policy={"consults": 65})

    # ---- One run answered end to end by two clients, inside its own cap.
    view = begin(consults=5)
    run, step = view["id"], view["step"]
    assert view["state"] == "waiting" and view["ask"]["ask"] == "evidence" and view["consults"] == 0, view
    assert not view["simulated"] and view["policy"]["consults"] == 5, view

    # Requests that are wrong in themselves spend nothing and send nothing.
    request = dict(action="consult", run=run, step=step)
    refuse(env, "no longer waiting", **{**request, "step": step + 1}, advisor={"client": "claude"})
    refuse(env, "supported Gemini model", **request, advisor={"client": "gemini"})
    refuse(env, "Name a model", **request, advisor={"client": "claude", "model": "--flag x"})
    refuse(env, "1 to 64 model requests", **request, advisor={"client": "claude"}, rounds=0)
    refuse(env, "Invalid workbench request", **request, advisor={"client": "api"})
    refuse(env, "Invalid workbench request", **request, advisor={"client": "claude", "key": "x"})
    assert ask(env, action="run", run=run)["consults"] == 0 and not sent("claude") and not starts()

    # The owner's subscription limits come first. A paused client is not asked.
    policy = main(op="subscriptions")["policy"]
    paused = main(
        op="set_subscriptions",
        revision=policy["revision"],
        settings=policy["settings"] | {"daily": [None, 0, None]},
        clear_blocks=[False] * 3,
    )["policy"]
    answers("claude", EVIDENCE)
    view, stages, say = consult(run, step)
    assert view["state"] == "waiting" and view["step"] == step and view["consults"] == 1, view
    assert journal(run)[-2:] == [
        "Asked Claude Code for the files that matter. Model request 1 of 5.",
        "Claude Code gave no usable reply. Provider paused in Subscriptions.",
    ], journal(run)
    assert not sent("claude") and not starts()
    main(
        op="set_subscriptions",
        revision=paused["revision"],
        settings=paused["settings"] | {"daily": [None, None, None]},
        clear_blocks=[False] * 3,
    )

    # Text that is not one JSON answer is refused whole and never retried,
    # however many requests were allowed.
    for wrong in (
        "Sure. Read src/calc.py first.",
        json.dumps(EVIDENCE) + "\nThat should do it.",
        json.dumps({**EVIDENCE, "verified": True}),
    ):
        answers("claude", wrong)
        before = len(sent("claude"))
        view, stages, say = consult(run, step, rounds=3)
        assert view["state"] == "waiting" and view["step"] == step, view
        assert len(sent("claude")) == before + 1, journal(run)[-3:]
        assert journal(run)[-1] == "Claude Code gave no usable reply. It was not one JSON answer."
    assert view["consults"] == 4 and starts() == {"claude_code": 3}, (view["consults"], starts())

    # A well-formed answer the run cannot use is not kept either.
    answers("claude", {"answer": "evidence", "paths": ["src/missing.py"]})
    view, stages, say = consult(run, step)
    assert view["state"] == "waiting" and view["step"] == step and view["consults"] == 5, view
    assert journal(run)[-1].startswith("Claude Code answered, and the reply could not be used."), journal(run)
    # The paused request never left. The rest did, and none was usable.
    assert [(e["sent"], e["used"]) for e in exchanges(run)] == [(False, False)] + [(True, False)] * 4, exchanges(run)
    answers("claude", EVIDENCE)
    refuse(env, "used its 5 model requests", **request, advisor={"client": "claude"})
    assert len(sent("claude")) == 4
    # The brief is rules, then the request as data. No credential travels.
    brief = sent("claude")[0]
    rules, payload = brief.split("REQUEST\n")
    assert rules.startswith("You are answering one request from Formation") and '"answer":"evidence"' in rules
    assert json.loads(payload)["ask"] == "evidence" and json.loads(payload)["goal"] == GOAL
    assert "KEY_SENTINEL" not in brief and str(home) not in brief
    ask(env, action="discard", run=run, confirmed=True)

    view = begin(consults=6)
    run, step = view["id"], view["step"]
    answers("claude", EVIDENCE)
    view, stages, say = consult(run, step)
    assert view["ask"]["ask"] == "criteria" and view["consults"] == 1 and view["step"] != step, view
    assert [s["say"] for s in stages][:2] == [
        "Asked Claude Code for the files that matter. Model request 1 of 6.",
        "Read 2 files as evidence.",
    ], stages
    # Formation says who it asked itself. A typed reply carries only a claim.
    assert authors(run) == [{"step": step, "request": "evidence", "by": "Claude Code", "asked": True}]
    answers("claude", f"```json\n{json.dumps(TRIPLE)}\n```")
    view, stages, say = consult(run, view["step"])
    assert view["ask"]["ask"] == "change" and view["criteria_digest"] and view["consults"] == 2, view
    table = {row["check"]: row["before"] for row in view["table"]}
    assert table == {"unit": "failed", "syntax": "passed"}, table

    # One start, two requests: Claude Code proposes, Codex gives the opinion.
    answers("claude", change(GOOD))
    answers("codex", ACCEPT)
    view, stages, say = consult(run, view["step"], reviewer={"client": "codex"}, rounds=4)
    assert view["state"] == "verified" and view["consults"] == 4 and not view["simulated"], view
    assert {row["check"]: row["after"] for row in view["table"]} == {"unit": "passed", "syntax": "passed"}
    said = [s["say"] for s in stages]
    assert "Asked Claude Code for a change. Model request 3 of 6." in said, said
    assert "Asked Codex for an independent opinion. Model request 4 of 6." in said, said
    # The opinion is asked for only after the owner's checks have passed.
    assert said.index("Asked Codex for an independent opinion. Model request 4 of 6.") > said.index(
        "After the change, 2 of 2 checks passed."
    ), said
    assert [(a["request"], a["by"], a.get("asked")) for a in authors(run)] == [
        ("evidence", "Claude Code", True),
        ("criteria", "Claude Code", True),
        ("change", "Claude Code", True),
        ("review", "Codex", True),
    ], authors(run)
    # What each client reported is kept apart from what the run made of it.
    assert [
        (e["request"], e["by"], e.get("served"), e["sent"], e["used"], e.get("input_tokens"), e.get("output_tokens"))
        for e in exchanges(run)
    ] == [
        ("evidence", "Claude Code", "claude-example", True, True, 14, 9),
        ("criteria", "Claude Code", "claude-example", True, True, 14, 9),
        ("change", "Claude Code", "claude-example", True, True, 14, 9),
        ("review", "Codex", "codex-example", True, True, None, None),
    ], exchanges(run)
    review = json.loads(sent("codex")[-1].split("REQUEST\n")[1])
    assert review["ask"] == "review" and review["author"] == "Claude Code" and "def triple" in review["patch"]
    assert starts() == {"claude_code": 7, "codex": 1}, starts()
    refuse(env, "no longer waiting", action="consult", run=run, step=view["step"], advisor={"client": "claude"})

    # ---- A proposer cannot review its own change, and a rejection blocks.
    view = begin(consults=6)
    run = view["id"]
    view = cyc.reply(env, run, view["step"], "Matt", **EVIDENCE)[0]
    view = cyc.reply(env, run, view["step"], "Matt", **TRIPLE)[0]
    answers("claude", change(GOOD))
    before = len(sent("claude"))
    view, stages, say = consult(run, view["step"], rounds=4)
    assert view["state"] == "waiting" and view["ask"]["ask"] == "review" and view["consults"] == 1, view
    assert len(sent("claude")) == before + 1
    refuse(
        env,
        "cannot review its own change",
        action="consult",
        run=run,
        step=view["step"],
        advisor={"client": "claude"},
    )
    # The client's default could be that same model, so naming one is refused too.
    refuse(
        env,
        "cannot review its own change",
        action="consult",
        run=run,
        step=view["step"],
        advisor={"client": "claude", "model": "claude-example"},
    )
    assert len(sent("claude")) == before + 1 and ask(env, action="run", run=run)["consults"] == 1
    assert [(a["by"], a.get("asked", False)) for a in authors(run)] == [
        ("Matt", False),
        ("Matt", False),
        ("Claude Code", True),
    ], authors(run)
    answers("codex", REJECT)
    view, stages, say = consult(run, view["step"], client="codex")
    assert view["state"] == "waiting" and view["ask"]["ask"] == "change" and view["ask"]["attempt"] == 2, view
    told = view["ask"]["feedback"]
    assert [f["kind"] for f in told] == ["tried", "review"] and told[0]["output"].startswith("diff --git a/src/calc.py"), told

    # ---- A stop ends the wait for a client. Nothing is assumed about usage.
    (profile / "claude/hold").touch()
    step = view["step"]
    waiting = start(env, action="consult", run=run, step=step, advisor={"client": "claude"})
    wait_for(lambda: ask(env, action="run", run=run).get("asking") == "Claude Code", "the request to leave")
    view, stages, say = call(env, action="run", run=run)
    assert view["state"] == "waiting" and say.endswith("Claude Code is answering."), say
    refuse(env, "already working", action="reply", run=run, reply={"step": step, "by": "Matt", "answer": EVIDENCE})
    ask(env, action="halt", run=run)
    view, stages, say = cyc.finish(waiting, seconds=30)
    assert view["state"] == "stopped" and "asking" not in view and view["consults"] == 3, view
    assert journal(run)[-2:] == [
        "Claude Code gave no usable reply. The request was stopped. Whether it was counted is not known.",
        "Stopped on request. Resume continues from here.",
    ], journal(run)
    view = ask(env, action="resume", run=run)
    assert view["state"] == "waiting" and view["step"] == step and view["ask"]["ask"] == "change", view

    # ---- A worker lost with a request in flight leaves an honest record and
    # sends nothing again by itself.
    lost = start(env, action="consult", run=run, step=step, advisor={"client": "claude"})
    wait_for(lambda: ask(env, action="run", run=run).get("asking") == "Claude Code", "the second request to leave")
    os.kill(lost.pid, signal.SIGKILL)
    lost.wait()
    asked = len(sent("claude"))
    view, stages, say = call(env, action="run", run=run)
    assert view["state"] == "waiting" and "asking" not in view and view.get("unconfirmed") == "Claude Code", view
    assert "A request to Claude Code was interrupted. Whether it was sent or counted is not known." in say, say
    assert view["consults"] == 4, view
    view = ask(env, action="resume", run=run)
    assert view.get("unconfirmed") == "Claude Code" and len(sent("claude")) == asked, view
    (profile / "claude/hold").unlink()
    answers("claude", change(GOOD, summary="Add triple again"))
    answers("codex", ACCEPT)
    view, stages, say = consult(run, step, reviewer={"client": "codex"}, rounds=2)
    assert stages[0]["say"].startswith("An earlier request to Claude Code was interrupted."), stages
    assert view["state"] == "verified" and "unconfirmed" not in view and view["consults"] == 6, view

    # ---- Results are counted per run, a stop is not held against anyone and
    # two runs are too few to suggest a model.
    card = ask(env, action="scorecard", project=project)
    rows = {row["by"]: row for row in card["scores"]}
    claude = rows["Claude Code"]
    assert (claude["changes"], claude["verified"], claude["runs"], claude["first"]) == (3, 2, 2, 1), card
    assert rows["Codex"]["changes"] == 0 and "suggested" not in card, card
    assert card["why"].startswith("Not enough results to suggest a model."), card

    # ---- A run that takes recorded replies, and one whose owner kept models
    # out, never reach a client.
    before = (len(sent("claude")), len(sent("codex")), starts())
    script = cyc.scripted(("recorded", EVIDENCE))
    view = call(env, action="begin", project=project, goal=GOAL, script=script)[0]
    assert view["state"] == "waiting" and view["simulated"], view
    refuse(
        env,
        "takes recorded replies",
        action="consult",
        run=view["id"],
        step=view["step"],
        advisor={"client": "claude"},
    )
    view = begin(consults=0)
    refuse(
        env,
        "allows no model requests",
        action="consult",
        run=view["id"],
        step=view["step"],
        advisor={"client": "claude"},
    )
    assert before == (len(sent("claude")), len(sent("codex")), starts())

    # A grant whose checks cannot pass costs no request, and a model that
    # declines leaves its reason and the request open for someone else.
    broken = {**runner, "checks": [{**runner["checks"][0], "argv": ["python3", "-B", "-c", "raise SystemExit(1)"]}]}
    ask(env, action="save_runner", project=project, previous=1, runner=broken)
    view = begin(rehearse=True)
    assert view["state"] == "stopped" and view["consults"] == 0 and len(sent("claude")) == before[0], view
    ask(env, action="discard", run=view["id"], confirmed=True)
    ask(env, action="save_runner", project=project, previous=2, runner=runner)
    view = begin()
    answers("claude", {"answer": "decline", "reason": "The listing\u202e shows no source."})
    after, _, _ = consult(view["id"], view["step"], rounds=4)
    assert after["state"] == "waiting" and after["step"] == view["step"] and after["consults"] == 1, after
    assert journal(view["id"])[-1] == "Claude Code declined to answer. Its reason is in the evidence."
    [declined] = exchanges(view["id"])
    assert declined["declined"] == "The listing shows no source." and not declined["used"], declined
    ask(env, action="discard", run=view["id"], confirmed=True)

    # An answer cut off at the output limit ends at once and says so. The real
    # client would go on and ask again by itself.
    (profile / "claude/long").touch()
    view = begin()
    answers("claude", EVIDENCE)
    began = time.monotonic()
    after, _, _ = consult(view["id"], view["step"], rounds=4)
    (profile / "claude/long").unlink()
    assert "LAST TIME" not in sent("claude")[-1]
    assert after["state"] == "waiting" and after["consults"] == 1 and time.monotonic() - began < 40, after
    assert "reached the output limit" in journal(view["id"])[-1], journal(view["id"])
    [cut] = exchanges(view["id"])
    assert (cut["sent"], cut["used"], cut["output_tokens"]) == (True, False, 32000), cut
    assert cut["unusable"] == "The answer reached the output limit before it was complete.", cut
    # Asking again tells the model why, and only for that same request.
    after, _, _ = consult(view["id"], view["step"])
    assert after["ask"]["ask"] == "criteria", after
    rules, payload = sent("claude")[-1].split("REQUEST\n")
    assert "LAST TIME\n" in rules and "was cut off" in rules and json.loads(payload) == view["ask"], rules
    answers("claude", "Sure.")
    consult(view["id"], after["step"])
    assert "LAST TIME" not in sent("claude")[-1]
    answers("claude", TRIPLE)
    consult(view["id"], after["step"])
    assert "was not one JSON answer" in sent("claude")[-1].split("REQUEST\n")[0]
    ask(env, action="discard", run=view["id"], confirmed=True)

    # Tests that cannot pass whatever the code does go back once. The second
    # set is measured again, and the reviewer is told what became of the first.
    mistaken = json.loads(json.dumps(TRIPLE))
    mistaken["criteria"]["tests"][0]["text"] = "import calc_helpers\n" + cyc.TRIPLE_TEST
    view = begin(consults=12)
    run = view["id"]
    for answer in (EVIDENCE, mistaken):
        answers("claude", answer)
        view, _, _ = consult(run, view["step"])
    assert view["ask"]["ask"] == "change", view
    first_set = view["criteria_digest"]
    answers("claude", {"answer": "decline", "reason": "test_triple imports calc_helpers, which does not exist."})
    view, _, _ = consult(run, view["step"])
    assert view["ask"]["ask"] == "criteria" and view["attempt"] == 1, view
    assert "imports calc_helpers" in view["ask"]["feedback"][0]["detail"], view["ask"]["feedback"]
    assert "Asked once for the criteria again" in journal(run)[-1] and "criteria" not in view, journal(run)[-1]
    answers("claude", TRIPLE)
    view, _, _ = consult(run, view["step"])
    assert view["ask"]["ask"] == "change" and view["criteria_digest"] != first_set, view
    assert {row["check"]: row["before"] for row in view["table"]} == {"unit": "failed", "syntax": "passed"}, view
    assert journal(run)[-1] == "Asked for a change, attempt 2 of 3.", journal(run)[-1]
    # A second decline only uses up its attempt.
    answers("claude", {"answer": "decline", "reason": "Not sure."})
    view, _, _ = consult(run, view["step"])
    assert view["ask"]["ask"] == "change" and view["attempt"] == 2, view
    answers("claude", change(GOOD))
    answers("codex", ACCEPT)
    view, _, _ = consult(run, view["step"], reviewer={"client": "codex"}, rounds=4)
    assert view["state"] == "verified", view
    assert "The first was withdrawn" in sent("codex")[-1] and "imports calc_helpers" in sent("codex")[-1]
    ask(env, action="discard", run=run, confirmed=True)

    # Criteria that Formation did not ask a model for stay as they are.
    view = begin(consults=6)
    run = view["id"]
    for answer in (EVIDENCE, TRIPLE):
        view = cyc.reply(env, run, view["step"], "Someone", **answer)[0]
    answers("claude", {"answer": "decline", "reason": "The tests are wrong."})
    view, _, _ = consult(run, view["step"])
    assert view["ask"]["ask"] == "change" and view["attempt"] == 1, view
    ask(env, action="discard", run=run, confirmed=True)

    # Nothing private of the clients' reached a run, and the linked
    # repository was only read.
    for name in ("workbench.sqlite3", "chats.sqlite3"):
        assert SECRET.encode() not in (profile / name).read_bytes(), name
    assert git(source, "rev-parse", "HEAD").strip() == first and not git(source, "status", "--porcelain")
    assert cyc.scopes() == baseline_scopes


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp:
        try:
            test(Path(temp))
        finally:
            for worker in cyc.STARTED:
                if worker.poll() is None:
                    worker.kill()
    print(
        "Synthetic clients answered runs through to verified patches. Paused, malformed, unusable, "
        "self-reviewing, stopped and lost requests were recorded and never repeated. "
        "Each request passed the subscription limits and its cap."
    )
