"""Check that queued development runs work through several projects unattended.

Every client is a synthetic script. No model, account or network is used. The
check covers order and fairness across projects, one run for each project at a
time, a pause, a stop that reaches running work, and a lost worker: a run that
had nothing in flight continues, and a request whose outcome is unknown is
never sent again. It also covers going on after a restart, work that repeats,
and the units for the service manager. The service itself runs once under
another name, on the disposable library. Nothing is installed.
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
import check_revise as revise
from check_cycle import GOAL, GOOD, ROOT, TRIPLE, ask, change, exchange, git, refuse, start, wait_for
from check_live import CLIENT

ACCEPT = {"answer": "review", "verdict": "accept", "findings": ["It meets the criteria."]}
ANSWERS = {"evidence": cyc.EVIDENCE, "criteria": TRIPLE, "change": change(GOOD), "review": ACCEPT}


def test(home):
    data = home / "data"
    profile = data / "formation"
    # One synthetic client that answers whatever kind of request it gets.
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
    env = {"HOME": str(home), "XDG_DATA_HOME": str(data), "LANG": "C.UTF-8", "PATH": str(home)}
    hold = profile / "claude/hold"

    # What the computer reports, so other work on it cannot change the result.
    room = home / "room"
    battery = room / "sys/class/power_supply/BAT0"
    for folder in (room / "proc/pressure", battery):
        folder.mkdir(parents=True)

    def report(free=32_000, load="0.10", percent=90):
        (room / "proc/meminfo").write_text(f"MemTotal: 64000000 kB\nMemAvailable: {free * 1024} kB\n")
        (room / "proc/loadavg").write_text(f"{load} 0.10 0.10 1/100 1\n")
        (room / "proc/pressure/memory").write_text("some avg10=0.00 avg60=0.00 avg300=0.00 total=0\n")
        for name, value in [("type", "Battery"), ("status", "Discharging"), ("capacity", percent)]:
            (battery / name).write_text(f"{value}\n")

    report()
    env["FORMATION_SYNTHETIC_ROOM"] = str(room)

    def sent():
        path = profile / "claude/requests"
        return len(path.read_text().splitlines()) if path.exists() else 0

    found = ask(
        {**env, "PATH": os.pathsep.join([str(ROOT / "result-tools/bin"), os.environ.get("PATH", "")])},
        action="toolchain",
        programs=["python3", "sh", "env"],
    )
    unit = ["python3", "-B", "-m", "unittest", "discover", "-s", "tests", "-q"]
    syntax = ["python3", "-B", "-c", "import ast; ast.parse(open('src/calc.py').read())"]
    small = cyc.limits(memory_mib=256, cpus=1)
    runner = {
        "schema": "formation.runner/1",
        "roots": found["roots"],
        "path": found["path"],
        "checks": [
            {"name": "unit", "argv": unit, "limits": small},
            {"name": "syntax", "argv": syntax, "limits": small},
        ],
    }
    projects, sources = [], []
    for name in ("One", "Two", "Bare"):
        source = home / "projects" / name
        (source / "src").mkdir(parents=True)
        (source / "tests").mkdir()
        (source / "src/calc.py").write_text(cyc.CALC)
        (source / "tests/test_calc.py").write_text(cyc.UNIT)
        git(source, "init", "-q", "-b", "main")
        git(source, "add", "-A")
        git(source, "commit", "-q", "-m", "First")
        cyc.subprocess.run(
            [cyc.WORKER],
            input=json.dumps({"v": 1, "command": {"op": "create_project", "name": name}}).encode() + b"\n",
            env=env,
            capture_output=True,
            check=True,
        )
        with sqlite3.connect(profile / "chats.sqlite3") as db:
            [(project,)] = db.execute("SELECT id FROM projects WHERE name=?", (name,))
        ask(env, action="link", project=project, root=str(source))
        if name != "Bare":
            ask(env, action="save_runner", project=project, previous=0, runner=runner)
        projects.append(project)
        sources.append(source)
    one, two, bare = projects
    scopes = cyc.scopes()

    def add(project, ok=None, **more):
        action = dict(
            action="enqueue",
            project=project,
            goal=GOAL,
            policy={"consults": 6},
            advisor={"client": "claude"},
            reviewer={"client": "codex"},
        )
        action.update(more)
        return refuse(env, ok, **action) if ok else ask(env, **action)

    def queue():
        return ask(env, action="queue")

    def states():
        return {i["id"]: i["state"] for i in queue()["items"]}

    def item(number):
        return next(i for i in queue()["items"] if i["id"] == number)

    def work():
        return start(env, action="work_queue")

    def drained(worker, seconds=90):
        view, _, say = cyc.finish(worker, seconds=seconds)
        assert view["kind"] == "queue", view
        return view, say

    # ---- What cannot run is refused when it is queued, not hours later.
    assert queue()["items"] == [] and not queue()["working"]
    add(bare, "Save a runner for this project")
    add(one, "at least one request", policy={"consults": 0})
    add(one, "cannot review its own change", reviewer={"client": "claude", "model": "claude-example"})
    add(one, "Name the model", advisor={"client": "openai_api"})
    add(one, "Describe the goal", goal=" ")
    refuse(env, "Allow 1 to 4 runs", action="set_queue", previous=0, paused=False, slots=9)

    # ---- Three runs, two projects, one at a time. Projects take turns.
    for project in (one, one, two):
        add(project)
    assert sent() == 0 and set(states().values()) == {"queued"}
    refuse(env, "queued runs", action="unlink", project=one, confirmed=True)
    view, say = drained(work())
    assert say == "The queue is empty.", say
    assert [(i["state"], i["outcome"]) for i in view["items"]] == [("done", "verified")] * 3, view
    with sqlite3.connect(profile / "workbench.sqlite3") as db:
        order = [p for (p,) in db.execute("SELECT q.project FROM queue q JOIN runs r ON r.id=q.run ORDER BY r.rowid")]
        overlap = db.execute(
            "SELECT count(*) FROM queue a JOIN queue b ON a.id<b.id AND a.started<b.changed AND b.started<a.changed"
        ).fetchone()
    assert order == [one, two, one] and overlap == (0,), (order, overlap)
    assert sent() == 9
    for entry in view["items"]:
        run = ask(env, action="run", run=entry["run"])
        assert run["consults"] == 4 and not run["simulated"], run
        ask(env, action="dequeue", item=entry["id"])
    assert queue()["items"] == []

    # ---- Two at once, never two in one project. A second worker is refused.
    ask(env, action="set_queue", previous=queue()["policy"]["revision"], paused=False, slots=2)
    refuse(env, "settings changed", action="set_queue", previous=0, paused=False, slots=1)
    hold.touch()
    first, second, third = [max(i["id"] for i in add(p)["items"]) for p in (one, one, two)]
    before = sent()
    worker = work()
    wait_for(lambda: sent() == before + 2, "two runs to ask at once")
    assert states() == {first: "running", second: "queued", third: "running"}, queue()["items"]
    assert queue()["working"]
    refuse(env, "already being worked through", action="work_queue")
    refuse(env, "Stop it first", action="dequeue", item=first)

    # ---- (The held client answers after 20 seconds, so this part is quick.)
    # A stop reaches both, and nothing else starts.
    ask(env, action="stop_queue")
    view, say = drained(worker, 40)
    assert view["policy"]["paused"] and say == "1 queued and 0 running. It is paused.", say
    assert item(first)["outcome"] == item(third)["outcome"] == "stopped", view
    assert item(first)["note"] == "Stopped. Resume the run to continue it."
    assert item(second)["state"] == "queued" and "run" not in item(second) and sent() == before + 2
    view, _ = drained(work())
    assert item(second)["state"] == "queued" and sent() == before + 2
    for number in (first, third, second):
        ask(env, action="dequeue", item=number)

    # ---- A computer that is short of something keeps the run waiting, says
    # why, and starts it when there is room again.
    ask(env, action="set_queue", previous=queue()["policy"]["revision"], paused=False, slots=1)
    waits = max(i["id"] for i in add(two)["items"])
    before = sent()
    report(percent=12)
    worker = work()
    for problem, why in [
        ({"percent": 12}, "Waiting for power. The battery is at 12 percent."),
        ({"free": 1000}, "Waiting for memory. Its checks may use 256 MiB and 1000 MiB is free."),
        ({"load": "4000"}, "Waiting for the processor. Other work is using it now."),
    ]:
        report(**problem)
        wait_for(lambda: item(waits).get("note") == why, why)
        assert cyc.call(env, action="queue")[2] == f"1 queued and 0 running. It is being worked through. {why}"
    assert sent() == before
    hold.unlink()
    report()
    drained(worker)
    assert item(waits)["outcome"] == "verified", item(waits)
    hold.touch()
    ask(env, action="dequeue", item=waits)

    # ---- A worker lost with a request in flight. It is never sent again.
    ask(env, action="set_queue", previous=queue()["policy"]["revision"], paused=False, slots=1)
    lost = max(i["id"] for i in add(one)["items"])
    before = sent()
    worker = work()
    wait_for(lambda: sent() == before + 1 and "run" in item(lost), "the request to leave")
    worker.send_signal(signal.SIGKILL)
    worker.wait()
    assert item(lost)["state"] == "running" and not queue()["working"]
    hold.unlink()
    view, _ = drained(work())
    assert item(lost)["state"] == "done" and item(lost)["outcome"] == "waiting", item(lost)
    assert "Whether that was counted is not known" in item(lost)["note"] and sent() == before + 1
    ask(env, action="dequeue", item=lost)

    # ---- A worker lost between requests continues from where it was.
    slow = max(i["id"] for i in add(two)["items"])
    before = sent()
    with sqlite3.connect(profile / "workbench.sqlite3") as db:
        db.execute("UPDATE queue SET state='running' WHERE id=?", (slow,))
    drained(work())
    # One that names no run asked nobody, so it simply starts again.
    assert item(slow)["state"] == "done" and item(slow)["outcome"] == "verified" and sent() == before + 3, item(slow)
    ask(env, action="dequeue", item=slow)
    slow = max(i["id"] for i in add(two)["items"])
    opened = ask(env, action="begin", project=two, goal=GOAL, policy={"consults": 6})
    with sqlite3.connect(profile / "workbench.sqlite3") as db:
        db.execute("UPDATE queue SET state='running',run=? WHERE id=?", (opened["id"], slow))
    drained(work())
    assert item(slow)["state"] == "done" and item(slow)["outcome"] == "verified", item(slow)
    assert item(slow)["run"] == opened["id"] and sent() == before + 6

    # ---- A start outlives its worker. Woken by the service manager, Formation
    # goes on with what the owner started and leaves what only waits.
    services = home / "services"
    env["FORMATION_SYNTHETIC_SERVICES"] = str(services)
    for entry in queue()["items"]:
        ask(env, action="dequeue", item=entry["id"])
    assert queue()["background"] == {"on": False} and queue()["repeats"] == []

    def attend():
        return drained(start(env, action="attend"))[1]

    before = sent()
    waits = max(i["id"] for i in add(one)["items"])
    attend()
    assert item(waits)["state"] == "queued" and sent() == before, "an entry nobody started was run"
    later = max(i["id"] for i in add(one)["items"])
    report(percent=12)
    worker = work()
    try:
        wait_for(lambda: "12 percent" in item(waits).get("note", ""), "the started queue to wait for power")
    except AssertionError as e:
        raise AssertionError(f"{e}: {queue()}, worker {worker.poll()}") from None
    worker.send_signal(signal.SIGKILL)
    worker.wait()
    report()
    attend()
    assert [item(n)["outcome"] for n in (waits, later)] == ["verified"] * 2 and sent() == before + 6, queue()["items"]
    # That start is finished, so the next entry waits for its owner again.
    waits = max(i["id"] for i in add(one)["items"])
    attend()
    assert item(waits)["state"] == "queued" and sent() == before + 6
    # A stop is not undone by the next look.
    ask(env, action="stop_queue")
    attend()
    assert item(waits)["state"] == "queued" and sent() == before + 6
    for entry in queue()["items"]:
        ask(env, action="dequeue", item=entry["id"])
    ask(env, action="set_queue", previous=queue()["policy"]["revision"], paused=False, slots=1)

    # ---- Changes to a finished result wait their turn like a new goal does.
    done = next(r["id"] for r in ask(env, action="runs", project=one)["runs"] if r["state"] == "verified")
    ask_for = dict(goal=revise.NOTE, revises=done)
    add(one, "one piece", **ask_for, policy={"consults": 6, "parts": 2})
    add(two, "another project", **ask_for)
    add(one, "no longer exists", goal=revise.NOTE, revises="0" * 32)
    before = sent()
    answers = {
        "criteria": revise.needs(cyc.write("tests/test_strict.py", revise.STRICT_TEST)),
        "change": change(revise.STRICT, "Refuse fractions"),
    }

    def answering(kinds):
        for name in ("codex", "claude"):
            for kind, answer in kinds.items():
                (profile / name / f"answer-{kind}").write_text(json.dumps(answer))

    answering(answers)
    later = max(i["id"] for i in add(one, **ask_for)["items"])
    assert item(later)["revises"] == done and "run" not in item(later) and sent() == before, item(later)
    drained(work())
    entry = item(later)
    assert entry["outcome"] == "verified" and sent() == before + 3, entry
    view = ask(env, action="run", run=entry["run"])
    assert view["revises"]["run"] == done and view["goal"] == revise.NOTE, view
    assert ask(env, action="run", run=done)["state"] == "verified"
    # One whose worker is lost goes on in the run it opened.
    hold.touch()
    lost = max(i["id"] for i in add(one, **ask_for)["items"])
    before = sent()
    worker = work()
    wait_for(lambda: sent() == before + 1 and "run" in item(lost), "the change to be asked for")
    opened = item(lost)["run"]
    worker.send_signal(signal.SIGKILL)
    worker.wait()
    ask(env, action="queue")
    attend()
    assert item(lost)["run"] == opened and sent() == before + 1, (item(lost), sent() - before)
    hold.unlink()
    # One whose finished result was removed says so and asks nobody.
    gone = max(i["id"] for i in add(one, goal=revise.NOTE, revises=entry["run"])["items"])
    ask(env, action="discard", run=entry["run"], confirmed=True)
    drained(work())
    assert item(gone)["state"] == "failed" and "was removed" in item(gone)["note"], item(gone)
    assert "run" not in item(gone) and sent() == before + 1
    answering(ANSWERS)
    for entry in queue()["items"]:
        ask(env, action="dequeue", item=entry["id"])

    # ---- Work that repeats joins the queue when it is due, and only then.
    def repeat(ok=None, **more):
        action = dict(
            action="repeat",
            project=two,
            goal=GOAL,
            policy={"consults": 6},
            advisor={"client": "claude"},
            reviewer={"client": "codex"},
            every={"days": 1, "at": 120},
        )
        action.update(more)
        return refuse(env, ok, **action) if ok else ask(env, **action)

    def due(now=True):
        """The one repeat, made due as if its time had come."""
        with sqlite3.connect(profile / "workbench.sqlite3") as db:
            if now:
                db.execute("UPDATE repeats SET due=1")
        return queue()["repeats"][0]

    repeat("every 1 to 30 days", every={"days": 0, "at": 0})
    repeat("at a time of day", every={"days": 1, "at": 1440})
    repeat("cannot review its own change", reviewer={"client": "claude"})
    repeat("Save a runner", project=bare)
    [made] = repeat()["repeats"]
    assert time.time() < made["due"] <= time.time() + 25 * 3600 and time.localtime(made["due"])[3:5] == (2, 0), made
    assert "does not start until you let Formation go on by itself" in cyc.call(env, action="queue")[2]
    before = sent()
    attend()
    assert queue()["items"] == [] and sent() == before
    due()
    say = attend()
    [entry] = queue()["items"]
    assert entry["outcome"] == "verified" and sent() == before + 3, (entry, say)
    assert due(False)["due"] > time.time() and "note" not in due(False)
    # Nobody took that up, so the same work is not done again.
    due()
    attend()
    assert due(False)["note"].startswith("It waits for a new commit.") and sent() == before + 3, due(False)
    assert len(queue()["items"]) == 1 and due(False)["due"] == 1
    # A new commit is enough. Its owner merged something, or wrote it.
    (sources[1] / "note.txt").write_text("More.\n")
    git(sources[1], "add", "-A")
    git(sources[1], "commit", "-q", "-m", "Second")
    attend()
    assert [i["outcome"] for i in queue()["items"]] == ["verified"] * 2 and sent() == before + 6, queue()["items"]
    # Its owner can ask for it once now, changed or not. Its rhythm stays.
    refuse(env, "Confirm what this work asks", action="repeat_now", repeat=made["id"])
    was = due(False)["due"]
    ask(env, action="repeat_now", repeat=made["id"], confirmed=True)
    assert len(queue()["items"]) == 3 and sent() == before + 9 and due(False)["due"] == was
    [old] = [i for i in queue()["items"] if i["id"] == max(states())]
    assert old["outcome"] == "verified", old
    ask(env, action="discard", run=old["run"], confirmed=True)
    ask(env, action="dequeue", item=old["id"])
    # A goal from a private session starts only where its owner allowed that,
    # exactly as it was read out, and only so many times a day.
    SONNET = {"client": "claude", "model": "claude-sonnet-5-6"}
    HAIKU = {"client": "claude", "model": "claude-haiku-5-5"}
    voice = dict(action="spoken", project=two, goal="Say more.", seen="x")
    refuse(env, "Sessions cannot start new goals", **voice, confirmed=True)
    permit = dict(action="allow_spoken", project=two, policy={"consults": 6}, advisor=SONNET, reviewer=HAIKU)
    refuse(env, "Allow 1 to 12 goals a day.", **permit, daily=13)
    refuse(env, "cannot look for work itself", **{**permit, "policy": {"shift": {"most": 2, "minutes": 0}, "consults": 20}}, daily=1)
    refuse(env, "cannot review its own change", **{**permit, "reviewer": SONNET}, daily=1)
    [allowed] = ask(env, **permit, daily=1)["allowed"]
    assert (allowed["daily"], allowed["used"]) == (1, 0), allowed
    refuse(env, "Confirm this goal", **voice)
    refuse(env, "Hear it again", **voice, confirmed=True)
    assert ask(env, action="end_spoken", project=two).get("allowed", []) == []

    # In a crowded project a repeat clears its own oldest results. The last
    # three stay, and so does a verified change that is on no branch yet.
    ledger = profile / "workbench.sqlite3"

    def again(n):
        (sources[1] / "note.txt").write_text(f"{n}\n")
        git(sources[1], "commit", "-q", "-am", f"More {n}")
        due()
        attend()
        return max(queue()["items"], key=lambda i: i["id"])["run"]

    rounds = [i["run"] for i in sorted(queue()["items"], key=lambda i: i["id"])] + [again(n) for n in range(3)]
    ask(env, action="deliver", run=rounds[1], branch="", confirmed=True)
    with sqlite3.connect(ledger) as db:
        # Copies of one finished run and its private copy stand in for many.
        for n in range(60):
            for table, key in (("spaces", "id"), ("runs", "id")):
                rest = [f[1] for f in db.execute(f"PRAGMA table_info({table})") if f[1] not in ("id", "space")]
                own = "id,space" if table == "runs" else key
                put = (f"{n:032x}",) * (2 if table == "runs" else 1)
                where = "id=?" if table == "runs" else "id=(SELECT space FROM runs WHERE id=?)"
                db.execute(
                    f"INSERT INTO {table}({own},{','.join(rest)}) SELECT {','.join('?' * len(put))},{','.join(rest)} FROM {table} WHERE {where}",
                    (*put, rounds[0]),
                )
    newest = again(3)
    left = [i.get("run") for i in sorted(queue()["items"], key=lambda i: i["id"])]
    assert left == [rounds[0], *rounds[2:], newest], (rounds, left)
    refuse(env, "", action="run", run=rounds[1])
    with sqlite3.connect(ledger) as db:
        for table in ("runs", "spaces"):
            db.execute(f"DELETE FROM {table} WHERE id GLOB '00000000000000000000*'")
    before = sent() - 6
    # A pause holds repeats as well, and ending one ends it.
    due()
    ask(env, action="stop_queue")
    attend()
    assert sent() == before + 6 and due(False)["due"] == 1
    assert ask(env, action="end_repeat", repeat=made["id"])["repeats"] == []
    refuse(env, "no longer listed", action="end_repeat", repeat=made["id"])

    # ---- The service manager is asked to wake it, only by its owner, and the
    # two files say exactly what runs. Here nothing is installed or started.
    asked = services / "asked"
    names = {"formation-queue.service", "formation-queue.timer"}
    assert not services.exists()
    services.mkdir()
    (services / "formation-queue.timer").write_text("[Timer]\n")
    refuse(env, "Formation left it alone", action="set_background", on=True)
    assert (services / "formation-queue.timer").read_text() == "[Timer]\n" and not asked.exists()
    assert "Formation left it alone" in queue()["background"]["note"]
    (services / "formation-queue.timer").unlink()
    ask(env, action="set_background", on=True)
    assert queue()["background"] == {"on": True} and "goes on after a restart" in cyc.call(env, action="queue")[2]
    assert {p.name for p in services.iterdir()} == names | {"asked"}
    assert asked.read_text() == "daemon-reload\nenable --now formation-queue.timer\n"
    # A notice is off until its owner asks for it, and turning it on shows one.
    told = lambda: [line for line in asked.read_text().splitlines() if " Notify " in line]
    assert "tell" not in queue()["policy"] and told() == []
    assert ask(env, action="set_notice", on=True)["policy"]["tell"] is True
    assert len(told()) == 1 and "Formation will tell you here" in told()[0], told()
    service = (services / "formation-queue.service").read_text()
    assert f"XDG_DATA_HOME={data}" in service and "--workbench" in service, service
    manager = "/run/current-system/sw/bin/systemd-analyze"
    if os.path.exists(manager):
        done = cyc.subprocess.run([manager, "--user", "verify", *(services / n for n in names)], capture_output=True, text=True, check=False)
        assert "formation-queue" not in done.stderr, done.stderr
    # This computer's own service manager then runs that service under another
    # name, on the disposable library, with a repeat that is due.
    control = "/run/current-system/sw/bin/systemctl"
    if os.path.exists(control):
        assert f"XDG_DATA_HOME={data}" in service
        ask(env, action="set_queue", previous=queue()["policy"]["revision"], paused=False, slots=1)
        repeat()
        due()
        extra = "".join(f'Environment="{k}={env[k]}"\n' for k in ("HOME", "FORMATION_SYNTHETIC_ROOM", "FORMATION_SYNTHETIC_SERVICES"))
        unit = home / f"formation-check-{os.getpid()}.service"
        unit.write_text(service.replace("[Service]\n", "[Service]\n" + extra))
        before, seen = sent(), {i["id"] for i in queue()["items"]}

        # The suite hides the session's runtime directory from its checks.
        bus = {**os.environ, "XDG_RUNTIME_DIR": f"/run/user/{os.getuid()}"}

        def manage(*args):
            return cyc.subprocess.run(
                [control, "--user", *args], env=bus, capture_output=True, text=True, timeout=90, check=True
            ).stdout

        manage("link", "--runtime", str(unit))
        try:
            manage("start", unit.name)
            assert "success" in manage("show", "-p", "Result", unit.name)
        finally:
            manage("disable", "--runtime", unit.name)
        [fresh] = [i for i in queue()["items"] if i["id"] not in seen]
        assert fresh["outcome"] == "verified" and sent() == before + 3, fresh
        # It counts, and names no goal and no project.
        assert len(told()) == 2 and " Formation is done for now 1 result is ready. " in told()[1], told()
        assert fresh["goal"] not in told()[1] and fresh["name"] not in told()[1], told()
        assert "not-found" in manage("show", "-p", "LoadState", unit.name)
        ask(env, action="end_repeat", repeat=queue()["repeats"][0]["id"])

    # Nothing to do is nothing to tell.
    seen = len(told())
    attend()
    assert "tell" not in ask(env, action="set_notice", on=False)["policy"] and len(told()) == seen, told()

    ask(env, action="set_background", on=False)
    assert queue()["background"] == {"on": False} and {p.name for p in services.iterdir()} == {"asked"}

    # The linked repositories were only read and no check outlived its run.
    for source, commits in zip(sources, "161", strict=True):
        assert git(source, "status", "--porcelain") == "" and git(source, "rev-list", "--count", "HEAD").strip() == commits
    deadline = time.monotonic() + 5
    while cyc.scopes() - scopes and time.monotonic() < deadline:
        time.sleep(0.1)
    assert cyc.scopes() <= scopes, "a check scope was left behind"
    assert exchange(env, {"action": "queue"})[0] == 0
    print(
        "Synthetic clients worked a queue through two projects: order, turns, one run per project, two at once, pause, waiting for "
        "power, memory and processor, "
        "stop, and a lost worker with and without a request in flight passed. Nothing uncertain was sent again. "
        "Woken by the service, it went on with started work, repeated what was due and left the rest."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="formation-queue-") as tmp:
        try:
            test(Path(tmp))
        finally:
            for left in cyc.STARTED:
                if left.poll() is None:
                    left.kill()
