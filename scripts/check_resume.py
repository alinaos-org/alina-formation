"""Check that a run goes on by itself once a subscription has room again.

Every client is a synthetic script. No model, account or network is used. The
check covers a limit that says when it resets, one that does not, and a sign of
paid use, which still waits for the owner. It covers a worker that stays for
the wait, one that is lost in it, the timer, a stop, an owner who ends the wait
early, another subscription that takes over and a race between two. A request the plan refused is
given back to the run, and none is ever repeated while its outcome is unknown.
"""

import json
import os
import signal
import sqlite3
import sys
import tempfile
import time
from pathlib import Path

import check_cycle as cyc
from check_cycle import GOAL, GOOD, ROOT, TRIPLE, ask, call, change, git, start, wait_for
from check_live import CLIENT

ACCEPT = {"answer": "review", "verdict": "accept", "findings": ["It meets the criteria."]}
ANSWERS = {"evidence": cyc.EVIDENCE, "criteria": TRIPLE, "change": change(GOOD), "review": ACCEPT}


def test(home):
    data = home / "data"
    profile = data / "formation"
    fake = CLIENT.replace("#!/usr/bin/env python3", f"#!{sys.executable}")
    for old, new in [
        ("def record(prompt):\n", "asked=[]\ndef record(prompt):\n    asked.append(prompt)\n"),
        (
            '    file=root/"synthesis"\n',
            '    file=root/("answer-"+json.loads(asked[-1].split("REQUEST\\n")[1])["ask"])\n',
        ),
    ]:
        assert fake.count(old) == 1, old
        fake = fake.replace(old, new)
    for name in ("codex", "claude"):
        (home / name).write_text(fake)
        (home / name).chmod(0o700)
    for sub in ("", "codex", "claude", "claude/config"):
        (profile / sub).mkdir(parents=True, exist_ok=True, mode=0o700)
    (profile / "claude/claude").symlink_to(home / "claude")
    for name in ("codex", "claude"):
        for kind, answer in ANSWERS.items():
            (profile / name / f"answer-{kind}").write_text(json.dumps(answer))
    room = home / "room"
    for folder in (room / "proc/pressure", room / "sys/class/power_supply"):
        folder.mkdir(parents=True)
    (room / "proc/meminfo").write_text("MemTotal: 64000000 kB\nMemAvailable: 32000000 kB\n")
    (room / "proc/loadavg").write_text("0.10 0.10 0.10 1/100 1\n")
    (room / "proc/pressure/memory").write_text("some avg10=0.00 avg60=0.00 avg300=0.00 total=0\n")
    env = {
        "HOME": str(home),
        "XDG_DATA_HOME": str(data),
        "LANG": "C.UTF-8",
        "PATH": str(home),
        "FORMATION_SYNTHETIC_ROOM": str(room),
        "FORMATION_SYNTHETIC_SERVICES": str(home / "services"),
    }

    def main(**command):
        run = cyc.subprocess.run(
            [cyc.WORKER],
            input=json.dumps({"v": 1, "command": command}).encode() + b"\n",
            env=env,
            capture_output=True,
            check=True,
        )
        return [json.loads(line) for line in run.stdout.splitlines()][-1]

    source = home / "projects/calculator"
    (source / "src").mkdir(parents=True)
    (source / "tests").mkdir()
    (source / "src/calc.py").write_text(cyc.CALC)
    (source / "tests/test_calc.py").write_text(cyc.UNIT)
    git(source, "init", "-q", "-b", "main")
    git(source, "add", "-A")
    git(source, "commit", "-q", "-m", "First")
    main(op="create_project", name="Calculator")
    with sqlite3.connect(profile / "chats.sqlite3") as db:
        [(project,)] = db.execute("SELECT id FROM projects WHERE name='Calculator'")
    ask(env, action="link", project=project, root=str(source))
    found = ask(
        {**env, "PATH": os.pathsep.join([str(ROOT / "result-tools/bin"), os.environ.get("PATH", "")])},
        action="toolchain",
        programs=["python3", "sh", "env"],
    )
    small = cyc.limits(memory_mib=256, cpus=1)
    unit = ["python3", "-B", "-m", "unittest", "discover", "-s", "tests", "-q"]
    runner = {
        "schema": "formation.runner/1",
        "roots": found["roots"],
        "path": found["path"],
        "checks": [
            {"name": "unit", "argv": unit, "limits": small},
            {
                "name": "syntax",
                "argv": ["python3", "-B", "-c", "import ast; ast.parse(open('src/calc.py').read())"],
                "limits": small,
            },
        ],
    }
    ask(env, action="save_runner", project=project, previous=0, runner=runner)

    def mark(client, *flags, **values):
        """What the client's plan says from now on."""
        for name in ("reject", "warning", "overage", "paid-eligible", "resets", "full", "exhausted"):
            (profile / client / name).unlink(missing_ok=True)
        for name in flags:
            (profile / client / name).touch()
        for name, value in values.items():
            (profile / client / name).write_text(str(value))

    def sent(client="claude"):
        path = profile / client / "requests"
        return len(path.read_text().splitlines()) if path.exists() else 0

    def policy():
        return main(op="subscriptions")["policy"]

    def begin(**more):
        return call(env, action="begin", project=project, goal=GOAL, policy={"consults": 8, **more})[0]

    def consult(view, rounds=None, client="claude"):
        return call(
            env,
            action="consult",
            run=view["id"],
            step=view["step"],
            advisor={"client": client},
            reviewer={"client": "auto" if client == "auto" else "codex"},
            rounds=rounds or view["policy"]["consults"] - view["consults"],
        )[0]

    def read(view):
        return ask(env, action="run", run=view["id"])

    def entries(view):
        return [i for i in ask(env, action="queue")["items"] if i.get("run") == view["id"]]

    def attend():
        cyc.finish(start(env, action="attend"), seconds=90)

    def reset(client="claude_code"):
        """Let the window of a paused client end now."""
        with sqlite3.connect(profile / "chats.sqlite3") as db:
            changed = db.execute(
                "UPDATE native_limits SET resumes=1 WHERE origin=? AND resumes IS NOT NULL", (client,)
            ).rowcount
        assert changed == 1, f"{client} does not wait for a reset"

    def unpause():
        now = policy()
        return main(
            op="set_subscriptions",
            revision=now["revision"],
            settings=now["settings"],
            clear_blocks=[True] * 3,
        )["policy"]

    def discard(view):
        for entry in entries(view):
            ask(env, action="dequeue", item=entry["id"])
        ask(env, action="discard", run=view["id"], confirmed=True)

    def verified(view, asked):
        done = read(view)
        assert done["state"] == "verified" and "resumes" not in done, done
        assert done["consults"] == 4, done["consults"]
        kept = ask(env, action="evidence", run=view["id"])["bundle"]["exchanges"]
        assert [e["request"] for e in kept if e["used"]] == ["evidence", "criteria", "change", "review"], kept
        assert sent() == asked, (sent(), asked)
        assert not any("cost" in e for e in kept), kept

    # ---- A limit with a reset time. The run waits, and the timer goes on.
    later = int(time.time()) + 3600
    mark("claude", "reject", resets=later)
    view = consult(begin())
    assert view["state"] == "waiting" and view["resumes"] == later + 60, view
    assert view["consults"] == 0, "the refused request was not given back"
    assert sent() == 1
    now = policy()
    assert now["blocked"] == [False, True, False] and now["resumes"][1] == later + 60, now
    [entry] = entries(view)
    assert entry["state"] == "queued" and "goes on by itself after" in entry["note"], entry
    attend()
    assert sent() == 1 and read(view)["resumes"] == later + 60, "it was asked before the reset"
    mark("claude")
    reset()
    attend()
    verified(view, 4)
    assert policy()["blocked"] == [False] * 3
    assert [e["state"] for e in entries(view)] == ["done"]
    discard(view)

    # ---- Its owner ends the wait early, and only those who agreed to the
    # whole run have it continued.
    mark("claude", "reject", resets=later)
    before = sent()
    few = consult(begin(), rounds=2)
    assert "resumes" not in few and entries(few) == [] and few["state"] == "waiting", few
    discard(few)
    view = consult(begin())
    assert sent() == before + 1, "a paused client was asked"
    assert view["resumes"] and view["consults"] == 0, view
    mark("claude")
    unpause()
    attend()
    verified(view, before + 4)
    discard(view)

    # ---- No reset time. It is asked again after about an hour.
    mark("claude", "reject")
    before = sent()
    view = consult(begin())
    assert 3500 < view["resumes"] - time.time() < 3700, view["resumes"] - time.time()
    # A stop ends the wait for good.
    ask(env, action="halt", run=view["id"])
    stopped = read(view)
    assert stopped["state"] == "stopped" and "resumes" not in stopped, stopped
    assert [e["state"] for e in entries(view)] == ["done"]
    mark("claude")
    reset()
    attend()
    assert sent() == before + 1 and read(view)["state"] == "stopped", "a stopped run went on"
    discard(view)

    # ---- A sign of paid use always waits for the owner, whatever it says
    # about a reset.
    for signs in (["overage"], ["paid-eligible"], ["reject", "overage"], ["reject", "paid-eligible"]):
        mark("claude", *signs, resets=later)
        before = sent()
        view = consult(begin())
        assert view["state"] == "waiting" and "resumes" not in view and entries(view) == [], (signs, view)
        now = policy()
        assert now["blocked"][1] and now["resumes"][1] is None, (signs, now)
        mark("claude")
        attend()
        assert sent() == before + 1 and policy()["blocked"][1], signs
        unpause()
        discard(view)

    # ---- A nearly used plan keeps the answer that came, then waits.
    mark("claude", "warning", resets=later)
    before = sent()
    view = consult(begin())
    assert view["ask"]["ask"] == "criteria" and view["consults"] == 1 and view["resumes"] == later + 60, view
    assert sent() == before + 1

    # ---- Without the timer one worker stays for the wait. Another takes its
    # place after it was lost, and a second one does not join it.
    worker = start(env, action="carry_on")
    wait_for(lambda: ask(env, action="queue")["working"], "the worker to stay")
    time.sleep(3)
    assert worker.poll() is None, "the worker left the run behind"
    began = time.monotonic()
    call(env, action="carry_on")
    assert time.monotonic() - began < 5, "a second worker stayed as well"
    worker.send_signal(signal.SIGKILL)
    worker.wait()
    worker = start(env, action="carry_on")
    wait_for(lambda: ask(env, action="queue")["working"], "the next worker")
    assert sent() == before + 1
    mark("claude")
    reset()
    cyc.finish(worker, seconds=90)
    verified(view, before + 3)
    discard(view)

    # ---- Codex says what is left before anything is sent.
    mark("codex", "full", resets=later)
    before = sent(), sent("codex")
    view = consult(begin())
    assert view["ask"]["ask"] == "review" and view["resumes"] == later + 60, view
    assert (sent(), sent("codex")) == (before[0] + 3, before[1]), "Codex was asked with a full plan"
    mark("codex")
    reset("codex")
    attend()
    verified(view, before[0] + 3)
    discard(view)
    # It can also run out in the middle. No answer came, so none is lost.
    mark("codex", "exhausted", resets=later)
    view = consult(begin())
    assert view["ask"]["ask"] == "review" and view["resumes"] == later + 60, view
    assert view["consults"] == 3 and sent("codex") == before[1] + 2, view
    mark("codex")
    reset("codex")
    attend()
    assert read(view)["state"] == "verified" and sent("codex") == before[1] + 3
    discard(view)

    # ---- A race. The model with room goes on. The race waits only once nobody
    # can, and for everyone it asks nothing twice.
    race = {"race": [{"client": "claude"}, {"client": "codex"}], "consults": 20}
    mark("claude")
    view = consult(begin(**race), rounds=2)
    assert view["ask"]["ask"] == "race", view
    mark("claude", "reject", resets=later)
    before = sent(), sent("codex")
    view = consult(view)
    assert view["state"] == "waiting" and view["resumes"] == later + 60 and view["consults"] == 3, view
    assert (sent(), sent("codex")) == (before[0] + 1, before[1] + 1), (sent(), sent("codex"), before)
    assert all("waits for its subscription" in r["doing"] for r in view["racers"]), view["racers"]
    assert len(entries(view)) == 1, entries(view)
    attend()
    assert sent() == before[0] + 1, "a race asked before the reset"
    mark("claude")
    reset()
    attend()
    done = read(view)
    assert done["state"] == "verified" and "resumes" not in done and done["consults"] == 6, done
    assert [r["state"] for r in done["racers"]] == ["verified"] * 2, done["racers"]
    assert (sent(), sent("codex")) == (before[0] + 3, before[1] + 2), (sent(), sent("codex"), before)
    discard(view)
    # A change that stands does not wait for a model without room.
    view = consult(begin(**race, review="off"), rounds=2)
    mark("claude", "reject", resets=later)
    done = consult(view)
    assert done["state"] == "verified" and "resumes" not in done and entries(done) == [], done
    assert "Its subscription had no room" in done["racers"][0]["doing"], done["racers"]
    mark("claude")
    reset()
    discard(done)

    print(
        "Known and unknown resets, paid use, a nearly used plan, a lost worker, a stop, an early end, a full Codex plan and a race passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as home:
        test(Path(home))
