"""Ask questions about a finished result and read the answers, with no screen.

Every client is a synthetic script, in a synthetic repository. No model,
account or network is used. The check covers what a question may and may not
do: it sends only the recorded evidence, changes nothing in the run, is never
sent twice, can be stopped, and is asked from a private session only where its
owner allowed it, after they heard who answers.
"""

import json
import os
import signal
import sqlite3
import subprocess
import sys
import tempfile
from pathlib import Path
from unittest.mock import patch

import check_choose as choose
import check_consult as consult
import check_controls as controls
import check_cycle as cyc
from check_controls import reason
from check_cycle import GOAL, GOOD, ROOT, TRIPLE, WORKER, ask, call, change, git, refuse, start, wait_for
from check_live import CLIENT

CLI = WORKER.parent / "formation"
WHY = "Why did the calculator change?"
TOLD = {
    "answer": "told",
    "short": "It adds `triple`, which returns three times a number.",
    "more": ["No check covers a fraction.", "The syntax check passed before and after."],
    "files": ["src/calc.py", "src/imagined.py"],
    "known": True,
}


def test(home):
    data = home / "data"
    profile = data / "formation"

    def install(script):
        for name in ("codex", "claude"):
            (home / name).write_text(script)
            (home / name).chmod(0o700)

    plain = CLIENT.replace("#!/usr/bin/env python3", f"#!{sys.executable}")
    install(plain)
    for sub in ("", "codex", "claude", "claude/config"):
        (profile / sub).mkdir(parents=True, exist_ok=True, mode=0o700)
    (profile / "claude/claude").symlink_to(home / "claude")
    # What a sign-in leaves behind. Formation looks only at whether it is there.
    for sign in ("claude/config/.credentials.json", "codex/auth.json"):
        (profile / sign).write_text("{}")
    env = {
        "HOME": str(home),
        "XDG_DATA_HOME": str(data),
        "LANG": "C.UTF-8",
        "PATH": str(home),
        "ANTHROPIC_API_KEY": "KEY_SENTINEL",
    }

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
    ask(env, action="adopt", root=str(source))
    [project] = [p["project"] for p in ask(env, action="projects")["projects"]]
    found = ask(
        {**env, "PATH": os.pathsep.join([str(ROOT / "result-tools/bin"), os.environ.get("PATH", "")])},
        action="toolchain",
        programs=["python3", "sh", "env"],
    )
    unit = ["python3", "-B", "-m", "unittest", "discover", "-s", "tests", "-q"]
    spare = ["python3", "-B", "-c", "pass"]
    syntax = ["python3", "-B", "-c", "import ast; ast.parse(open('src/calc.py').read())"]
    checks = [{"name": n, "argv": argv, "limits": cyc.limits()} for n, argv in (("unit", unit), ("syntax", syntax))]
    runner = {"schema": "formation.runner/1", "roots": found["roots"], "path": found["path"], "checks": checks}
    ask(env, action="save_runner", project=project, previous=0, runner=runner)

    # One result that Claude Code wrote and Codex reviewed.
    view = ask(env, action="begin", project=project, goal=GOAL, policy={"consults": 6})
    run = view["id"]
    for answer in (consult.EVIDENCE, TRIPLE, change(GOOD)):
        answers("claude", answer)
        answers("codex", consult.ACCEPT)
        view = ask(
            env, action="consult", run=run, step=view["step"], advisor={"client": "claude"},
            reviewer={"client": "codex"}, rounds=2 if answer not in (consult.EVIDENCE, TRIPLE) else 1,
        )
    assert view["state"] == "verified" and view["consults"] == 4, view
    # A check that was granted later has not run for it.
    checks.append({"name": "spare", "argv": spare, "limits": cyc.limits()})
    ask(env, action="save_runner", project=project, previous=1, runner=runner)
    stands = ask(env, action="run", run=run)
    assert ask(env, action="questions", run=run)["questions"] == []

    def question(client="codex", text=WHY, **more):
        shown, _, say = call(env, action="question", run=run, question=text, advisor={"client": client}, **more)
        assert shown["run"] == run, shown
        return shown["questions"][-1], say

    # ---- The model gets the recorded evidence, and its answer is an opinion.
    answers("codex", TOLD)
    before = len(sent("codex"))
    used = lambda: sum(u["requests"] for u in ask(env, action="used", days=30)["rows"])  # noqa: E731
    asked = used()
    told, say = question()
    assert len(sent("codex")) == before + 1
    assert used() == asked + 1, "the use over time leaves this question out"
    brief = sent("codex")[-1]
    rules, payload = brief.split("REQUEST\n")
    payload = json.loads(payload)
    assert payload["ask"] == "question" and payload["question"] == WHY and payload["goal"] == GOAL, payload
    assert payload["facts"]["never_ran"] == ["spare"], payload["facts"]
    assert payload["facts"]["opinions"] and payload["facts"]["journal"], payload["facts"]
    assert any("return 3 * n" in e["text"] for e in payload["evidence"]), payload["evidence"]
    assert str(home) not in brief and "KEY_SENTINEL" not in brief, brief
    assert told["state"] == "answered" and told["by"] == "Codex" and not told.get("wrote"), told
    assert told["short"] == "It adds triple, which returns three times a number.", told
    assert told["files"] == ["src/calc.py"] and told["astray"] == 1, told
    assert say.startswith("Codex says: It adds triple") and "named a file the evidence does not have" in say, say
    # The run is what it was, to the last field, and none of its requests went.
    assert ask(env, action="run", run=run) == stands

    # The next question carries the earlier one. The author of the change may
    # answer, and that is said.
    answers("claude", {**TOLD, "short": "No.", "more": [], "files": [], "known": False})
    told, say = question("claude", "Was a fraction tested?")
    assert json.loads(sent("claude")[-1].split("REQUEST\n")[1])["earlier"][0]["question"] == WHY
    assert told["state"] == "unknown" and told["wrote"], told
    assert say.startswith("Claude Code says the evidence does not show this: No."), say
    # An automatic choice takes the client that did not write the change.
    install(choose.client())
    for name, models in (("claude", [choose.OPUS, choose.SONNET]), ("codex", [choose.LUNA, choose.TERRA])):
        (profile / name / "models").write_text(json.dumps(models))
        (profile / name / "answer-question").write_text(json.dumps(TOLD))
    told, _ = question("auto")
    install(plain)
    assert told["by"].startswith("Codex") and told["chosen"] and not told.get("wrote"), told

    # Anything else is no answer, and nothing asks again by itself.
    for wrong, state in (
        ("Sure, it is fine.", "failed"),
        (consult.ACCEPT, "failed"),
        ({**TOLD, "short": " "}, "failed"),
        ({**TOLD, "verified": True}, "failed"),
        ({"answer": "decline", "reason": "I would rather not."}, "declined"),
    ):
        answers("codex", wrong)
        before = len(sent("codex"))
        told, say = question()
        assert told["state"] == state and len(sent("codex")) == before + 1, (wrong, told)
    answers("codex", TOLD)
    before = len(sent("codex"))
    for text in ("", "  ", "x" * 1001, "Bell\u0007?"):
        refuse(env, "Ask one question", action="question", run=run, question=text, advisor={"client": "codex"})
    refuse(env, "Name a model", action="question", run=run, question=WHY, advisor={"client": "codex", "model": "a model"})
    assert len(sent("codex")) == before

    # ---- One at a time. A stop ends it, and the run cannot be removed below it.
    (profile / "codex/hold").touch()
    latest = lambda: ask(env, action="questions", run=run)["questions"][-1]
    waiting = start(env, action="question", run=run, question=WHY, advisor={"client": "codex"})
    wait_for(lambda: latest()["state"] == "asking" and len(sent("codex")) == before + 1, "the question to leave")
    busy = "question about this run is still being answered"
    refuse(env, busy, action="question", run=run, question=WHY, advisor={"client": "claude"})
    refuse(env, busy, action="discard", run=run, confirmed=True)
    ask(env, action="question_stop", run=run)
    cyc.finish(waiting, seconds=30)
    assert latest()["state"] == "stopped" and "not known" in latest()["why"], latest()
    refuse(env, "No question", action="question_stop", run=run)

    # A lost worker leaves an honest record and sends nothing again.
    lost = start(env, action="question", run=run, question=WHY, advisor={"client": "codex"})
    wait_for(lambda: latest()["state"] == "asking" and len(sent("codex")) == before + 2, "the second question to leave")
    os.kill(lost.pid, signal.SIGKILL)
    lost.wait()
    wait_for(lambda: latest()["state"] == "lost", "the lost question to be found")
    assert len(sent("codex")) == before + 2 and "Ask again if you want to" in latest()["why"], latest()
    (profile / "codex/hold").unlink()

    # ---- The command asks, lists, and says with its exit code that there is
    # no answer. Nothing is sent without a yes.
    def formation(*args, code=0):
        got = subprocess.run([CLI, *args], env=env, cwd=source, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=60)
        assert got.returncode == code, (args, got.returncode, got.stdout, got.stderr)
        return got.stdout + got.stderr

    before = len(sent("codex"))
    formation("ask", "--answers", "codex", WHY, code=2)
    assert len(sent("codex")) == before
    said = formation("ask", "--yes", "--answers", "codex", WHY)
    assert "It adds triple" in said and "The opinion of Codex." in said and "src/calc.py" in said, said
    assert len(sent("codex")) == before + 1
    answers("codex", {**TOLD, "known": False})
    formation("ask", "--yes", "--answers", "codex", "--run", run[:8], "And on Tuesdays?", code=3)
    said = formation("ask")
    assert WHY in said and "And on Tuesdays?" in said and len(sent("codex")) == before + 2, said
    # The ordinary package has no voice, and the answer is shown all the same.
    said = formation("ask", "--aloud", code=1)
    assert "no local voice" in said and "And on Tuesdays?" in said, said
    formation("ask", "--daily", "3", "--yes", code=1)
    answers("codex", TOLD)

    # ---- A private session asks only where its owner allowed it.
    controls.local.WORKER = WORKER
    words = f"ask about the result: {WHY}"

    def session(grant="projects"):
        return Session(lambda: controls.host(env), grant, str(home))

    with session("goals") as h:
        reason(h.review(words), "denied")
        assert h.review("read the answer about the result").title == "Your question about a change"
    with session() as h:
        item = h.review(words)
        assert item.title == "Questions are off here" and not item.review, item
    ask(
        env, action="allow_spoken", project=project, policy={"consults": 6},
        advisor={"client": "claude"}, reviewer={"client": "codex"}, daily=1,
    )
    with session() as h:
        # The right to start goals is not the right to ask.
        assert h.review(words).title == "Questions are off here"
    refuse(env, "up to 48", action="allow_questions", project=project, daily=49)
    said = formation("ask", "--daily", "2", "--yes")
    assert "2 questions a day" in said, said

    before = len(sent("codex"))
    with session() as h:
        item = h.review(words)
        fields = dict(item.fields)
        assert item.review and item.title == "Ask this about the change?", item
        assert fields == {"Question": WHY, "Change": GOAL, "Answers": "Codex", "Today": "0 of 2 asked"}, fields
        ask(env, action="allow_questions", project=project, daily=1)
        reason(h.confirm(item), "stale", end=True)
    assert len(sent("codex")) == before
    with session() as h:
        h.review(words)
        h.cancel()
        assert h.confirm(h.review(words)) == {"kind": "question_requested"}
        wait_for(lambda: latest()["state"] not in ("asking", "stopped") and len(sent("codex")) > before, "the answer")
        assert latest()["state"] == "answered" and len(sent("codex")) == before + 1, latest()
        fields = dict(h.review("read the answer about the result").fields)
        assert fields["Answer"] == "It adds triple, which returns three times a number.", fields
        assert fields["From"] == "The opinion of Codex." and "does not have" in fields["Take care"], fields
        assert fields["More 1"] == TOLD["more"][0], fields
        item = h.review(words)
        assert item.title == "Today's questions are used" and not item.review, item
    # What the day has used cannot be asked around the card either.
    seen = [a for a in ask(env, action="queue")["allowed"] if a["project"] == project][0]["seen"]
    spoken = dict(action="spoken_question", run=run, question=WHY)
    refuse(env, "Confirm this question", **spoken, seen=seen, confirmed=False)
    refuse(env, "are used", **spoken, seen=seen, confirmed=True)
    refuse(env, "changed since", **spoken, seen="x", confirmed=True)
    assert len(sent("codex")) == before + 1

    # A session stops the question it asked.
    ask(env, action="allow_questions", project=project, daily=2)
    (profile / "codex/hold").touch()
    with session() as h:
        assert h.confirm(h.review(words)) == {"kind": "question_requested"}
        wait_for(lambda: latest()["state"] == "asking" and len(sent("codex")) == before + 2, "the question to leave")
        assert "is answering" in dict(h.review("read the answer about the result").fields)["From"]
        item = h.review("stop the question")
        assert item.review and dict(item.fields) == {"Question": WHY}, item
        assert h.confirm(item) == {"kind": "stop_requested"}
    wait_for(lambda: latest()["state"] == "stopped", "the question to stop")
    (profile / "codex/hold").unlink()
    ask(env, action="end_spoken", project=project)
    with session() as h:
        assert h.review(words).title == "Questions are off here"

    # ---- Only the newest are kept, and they leave with the run.
    with sqlite3.connect(profile / "workbench.sqlite3") as db:
        [(top,)] = db.execute("SELECT max(number) FROM questions")
        for n in range(top + 1, top + 45):
            db.execute(
                "INSERT INTO questions SELECT run,?,state,said,stood,at FROM questions WHERE number=?", (n, top)
            )
    question()
    kept = ask(env, action="questions", run=run)["questions"]
    assert len(kept) == 40 and kept[-1]["number"] == top + 45, (len(kept), kept[-1]["number"])
    assert ask(env, action="run", run=run) == stands
    # What was asked stays in the use over time, also when the questions go.
    asked = used()
    ask(env, action="discard", run=run, confirmed=True)
    assert used() == asked > 4, (used(), asked)
    with sqlite3.connect(profile / "workbench.sqlite3") as db:
        assert db.execute("SELECT count(*) FROM questions").fetchone() == (0,)
    assert git(source, "rev-parse", "HEAD").strip() == first and not git(source, "status", "--porcelain")


class Session:
    """A private session that is open for one block."""

    def __init__(self, make, grant, path):
        self.make, self.grant = make, grant
        # A session hands its own PATH on, so only the synthetic clients may
        # be found there.
        self.path = patch.dict(os.environ, PATH=path)

    def __enter__(self):
        self.path.start()
        self.host = self.make()
        opened = self.host.__enter__()
        controls.start(opened, "voice", self.grant)
        return opened

    def __exit__(self, *why):
        try:
            return self.host.__exit__(*why)
        finally:
            self.path.stop()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp:
        try:
            test(Path(temp))
        finally:
            for worker in cyc.STARTED:
                if worker.poll() is None:
                    worker.kill()
    print(
        "Questions about a result were answered from its recorded evidence by synthetic clients, from the worker, the "
        "command and a private session. The run stayed exactly as it was. Malformed, declined, stopped and lost "
        "questions were recorded and never repeated, and a session asked only what its owner allowed that day."
    )
