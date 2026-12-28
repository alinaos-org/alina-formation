"""Run checks and whole runs on another computer over SSH, and prove its limits.

The other computer is a throwaway SSH server on this one: an unprivileged
sshd on a loopback port with its own keys and a home, data folder and Formation
library of its own. Every repository, key, reply and result is synthetic, and
no model, account or outside network is used. Like the runner check this needs
the user's systemd service manager, so it runs outside the test namespace. It
does not show how a second kernel, processor or real network behaves.
"""

import glob
import json
import os
import shutil
import signal
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import check_cycle as cycle
from check_cycle import CALC, EVIDENCE, GOAL, GOOD, ROOT, TRIPLE_TEST, UNIT, WORKER
from check_cycle import ask, call, change, criteria, exchange, finish, git, limits, refuse, scripted, start, wait_for, write

SSHD = str(Path(shutil.which("sshd") or "/run/current-system/sw/bin/sshd").resolve())
KEYGEN = str(Path(shutil.which("ssh-keygen")).resolve())
NAME = "Tower"
# Counts its starts in the kept cache and waits there until a gate opens.
GATE = r"""
import pathlib, sys, time
if len(sys.argv) > 1 and not pathlib.Path(sys.argv[1]).exists():
    sys.exit()
cache = pathlib.Path("/cache")
count = cache / "starts"
n = int(count.read_text()) + 1 if count.exists() else 1
count.write_text(str(n))
end = time.monotonic() + 100
while not (cache / "go").exists() and time.monotonic() < end:
    time.sleep(0.05)
print("start", n)
"""
# Leaves a process of its own session behind it, which only the scope holds.
LONG = r"""
import os, time
if os.fork() == 0:
    os.setsid()
    while True:
        open("/cache/beat", "a").write("b")
        time.sleep(0.05)
open("/cache/ready", "w").close()
time.sleep(600)
"""


def descendants(pid):
    parents = {}
    for stat in glob.glob("/proc/[0-9]*/stat"):
        try:
            text = Path(stat).read_text()
        except OSError:
            continue
        child = int(text.split(" ", 1)[0])
        parents.setdefault(int(text.rsplit(")", 1)[1].split()[1]), []).append(child)
    found, todo = [], [pid]
    while todo:
        kids = parents.get(todo.pop(), [])
        found += kids
        todo += kids
    return found


class Tower:
    """The other computer."""

    def __init__(self, base):
        self.home = base / "tower"
        self.etc = base / "sshd"
        self.home.mkdir()
        self.etc.mkdir()
        for key in ("host", "other", "owner", "stranger"):
            subprocess.run([KEYGEN, "-q", "-t", "ed25519", "-N", "", "-C", "synthetic", "-f", self.etc / key], check=True)
        self.program = self.home / "formation-local"
        # Everything there lives in the synthetic home, whatever the login does.
        self.program.write_text(
            "#!/bin/sh\n"
            f"export HOME='{self.home}' XDG_DATA_HOME='{self.home / 'data'}'\n"
            f"exec '{WORKER.resolve()}' \"$@\"\n"
        )
        self.program.chmod(0o700)
        # The narrowest key an owner can give: this one program and no more.
        public = (self.etc / "owner.pub").read_text()
        (self.etc / "keys").write_text(f'restrict,command="{self.program} --remote-host" {public}')
        with socket.socket() as probe:
            probe.bind(("127.0.0.1", 0))
            self.port = probe.getsockname()[1]
        self.server = None

    def up(self, key="host"):
        config = self.etc / "config"
        config.write_text(
            f"Port {self.port}\nListenAddress 127.0.0.1\nHostKey {self.etc / key}\n"
            f"AuthorizedKeysFile {self.etc / 'keys'}\nPidFile none\nUsePAM no\nStrictModes no\n"
            "PasswordAuthentication no\nKbdInteractiveAuthentication no\n"
            f"SetEnv HOME={self.home}\n"
        )
        self.server = subprocess.Popen(
            [SSHD, "-D", "-e", "-f", str(config)], stderr=(self.etc / "log").open("ab"), stdin=subprocess.DEVNULL
        )

        def answers():
            assert self.server.poll() is None, (self.etc / "log").read_text()[-2000:]
            with socket.socket() as probe:
                return probe.connect_ex(("127.0.0.1", self.port)) == 0

        wait_for(answers, "the SSH server")

    def down(self):
        """The network goes away: every connection ends and none can be made."""
        if self.server:
            for pid in [*descendants(self.server.pid), self.server.pid]:
                try:
                    # Only SSH itself. What Formation started there stays.
                    if "sshd" in Path(f"/proc/{pid}/comm").read_text():
                        os.kill(pid, signal.SIGKILL)
                except OSError:
                    pass
            self.server.wait()
            self.server = None

    def finish(self):
        """Go away, and end anything a failed test left running there."""
        self.down()
        for unit in glob.glob(str(self.home / "data/formation/remote/*/workbench/*/jobs/*")):
            for name in (f"{Path(unit).name}.scope", f"{Path(unit).name}-keeper.service"):
                subprocess.run(["systemctl", "--user", "stop", name], capture_output=True, check=False)
        for trip in glob.glob(str(self.home / "data/formation/remote/*/runs/*.json")):
            pattern = f"formation-run-{Path(trip).stem}-*"
            subprocess.run(["systemctl", "--user", "stop", pattern], capture_output=True, check=False)

    def print(self):
        out = subprocess.run([KEYGEN, "-lf", self.etc / "host.pub"], capture_output=True, text=True, check=True).stdout
        return out.split()[1]

    def reach(self, **changed):
        base = {
            "name": NAME,
            "host": "127.0.0.1",
            "user": os.environ.get("USER") or __import__("pwd").getpwuid(os.getuid()).pw_name,
            "port": self.port,
            "key_file": str(self.etc / "owner"),
            "program": str(self.program),
        }
        return {**base, **changed}

    def house(self):
        [house] = (self.home / "data/formation/remote").iterdir()
        return house

    def cache(self, space):
        return self.house() / "workbench" / space / "cache/kept"


def test(home, tower):
    data = home / "data"
    env = {"HOME": str(home), "XDG_DATA_HOME": str(data), "LANG": "C.UTF-8", "PATH": "/nonexistent"}
    source = home / "projects/calculator"
    (source / "src").mkdir(parents=True)
    (source / "tests").mkdir()
    (source / "src/calc.py").write_text(CALC)
    (source / "tests/test_calc.py").write_text(UNIT)
    git(source, "init", "-q", "-b", "main")
    git(source, "add", "-A")
    git(source, "commit", "-q", "-m", "First")
    (source / "secret.txt").write_text("synthetic, not committed\n")
    subprocess.run(
        [WORKER],
        input=b'{"v":1,"command":{"op":"create_project","name":"Calculator"}}\n',
        env=env,
        capture_output=True,
        check=True,
    )
    with sqlite3.connect(data / "formation/chats.sqlite3") as db:
        [(project,)] = db.execute("SELECT id FROM projects WHERE name='Calculator'")
    ask(env, action="link", project=project, root=str(source))
    tools = ROOT / "result-tools/bin"
    found = ask(
        {**env, "PATH": os.pathsep.join([str(tools), os.environ.get("PATH", "")])},
        action="toolchain",
        programs=["python3", "sh", "env"],
    )

    def python(name, *code, cache="fresh", **changed):
        return {"name": name, "argv": ["python3", "-B", *code], "cache": cache, "limits": limits(**changed)}

    runner = {
        "schema": "formation.runner/1",
        "roots": found["roots"],
        "path": found["path"],
        "checks": [
            python("unit", "-m", "unittest", "discover", "-s", "tests", "-q"),
            python("gate", "-c", GATE, cache="kept", seconds=120),
            python("soak", "-c", GATE, "tests/test_triple.py", cache="kept", seconds=120),
            python("long", "-c", LONG, cache="kept", seconds=100),
        ],
    }
    ask(env, action="save_runner", project=project, previous=0, runner=runner)

    def rows(sql, *args):
        with sqlite3.connect(data / "formation/workbench.sqlite3") as db:
            return db.execute(sql, args).fetchall()

    def check(space, name):
        return ask(env, action="check", space=space, name=name)["record"]

    def scope():
        """Checks of the other computer that are alive. Others may run here."""
        known = {Path(p).name for p in glob.glob(str(tower.house() / "workbench/*/jobs/*"))}
        ledger = tower.house() / "workbench.sqlite3"
        if ledger.exists():
            with sqlite3.connect(ledger) as db:
                known |= {Path(unit).stem for (unit,) in db.execute("SELECT unit FROM checks")}
        return [p for p in cycle.scopes() if Path(p).stem in known]

    # ---- A computer is named, its key compared, and only then used.
    refuse(env, "plain host name", action="add_machine", machine=tower.reach(host="-oProxyCommand=true"))
    tower.up()
    listed, _, said = call(env, action="add_machine", machine=tower.reach())
    [machine] = listed["machines"]
    tower_id = machine["id"]
    assert machine["fingerprint"] == tower.print() and not machine["trusted"], machine
    assert "Compare" in said and machine["fingerprint"] in listed["note"], (said, listed)
    refuse(env, "confirm the key", action="probe_machine", machine=tower_id)
    refuse(env, "confirm the key", action="use_machine", project=project, machine=tower_id, confirmed=True)
    refuse(env, "exact fingerprint", action="trust_machine", machine=tower_id, fingerprint="SHA256:x", confirmed=True)
    refuse(env, "exact fingerprint", action="trust_machine", machine=tower_id, fingerprint=tower.print())
    assert not (tower.home / "data").exists(), "something ran there before the key was confirmed"
    ask(env, action="trust_machine", machine=tower_id, fingerprint=tower.print(), confirmed=True)
    probed = ask(env, action="probe_machine", machine=tower_id, project=project)["machines"][0]
    assert probed["facts"]["needs"] == [] and probed["facts"]["missing"] == 0 and probed["facts"]["cpus"] > 0, probed
    refuse(env, "Confirm adding", action="prepare_machine", machine=tower_id, project=project)
    ask(env, action="prepare_machine", machine=tower_id, project=project, confirmed=True)
    refuse(env, "Confirm sending", action="use_machine", project=project, machine=tower_id)

    # ---- One check there, with the same answer and its place on record.
    space = ask(env, action="open", project=project)["space"]
    sid, origin = space["id"], space["origin"]
    assert check(sid, "unit").get("place") is None
    used, _, said = call(env, action="use_machine", project=project, machine=tower_id, confirmed=True)
    assert used["machines"][0]["projects"] == [project] and f"run on {NAME}" in said, (used, said)
    there = check(sid, "unit")
    assert there["outcome"] == "passed" and there["place"] == NAME and there["checkpoint"] == origin, there
    assert there["detail"]["ended"] and there["detail"]["exit"] == 0 and f"ran on {NAME}" in there["detail"]["reason"], there
    broken = {
        "schema": "formation.change/1",
        "parent": origin,
        "summary": "Break doubling",
        "edits": [write("src/calc.py", CALC.replace("n + n", "n + n + 1"))],
    }
    ask(env, action="apply", space=sid, change=broken)
    failed = check(sid, "unit")
    assert failed["outcome"] == "failed" and "9 != 8" in failed["output"], failed
    ask(env, action="rollback", space=sid, checkpoint=origin)
    # Only this copy's files went there, in a folder of this sender's own.
    here = tower.home / "data/formation"
    assert sorted(p.name for p in here.iterdir()) == ["remote"], list(here.iterdir())
    assert sorted(p.name for p in (tower.house() / "workbench").iterdir()) == [sid]
    grep = subprocess.run(["grep", "-rlE", "secret.txt|not committed|Calculator", str(here)], capture_output=True, text=True)
    assert grep.stdout == "", grep.stdout

    # ---- A lost connection ends nothing, and nothing runs twice.
    cache = tower.cache(sid)
    follower = start(env, action="check", space=sid, name="gate")
    wait_for((cache / "starts").exists, "the gate check")
    tower.down()
    time.sleep(2)
    assert follower.poll() is None and len(scope()) == 1, "the lost connection ended the check"
    tower.up()
    (cache / "go").touch()
    view, _, _ = finish(follower)
    gate = view["record"]
    assert gate["outcome"] == "passed" and gate["output"] == "start 1\n", gate

    # ---- A lost worker here finds the same check again.
    (cache / "go").unlink()
    follower = start(env, action="check", space=sid, name="gate")
    wait_for(lambda: (cache / "starts").read_text() == "2", "the second gate check")
    follower.kill()
    follower.wait()
    kept = ask(env, action="results", space=sid)["records"][0]
    assert kept["outcome"] == "interrupted" and "other computer" in kept["detail"]["reason"], kept
    assert len(scope()) == 1, "the check did not outlive the worker here"
    (cache / "go").touch()
    again = check(sid, "gate")
    assert again["id"] == kept["id"] and again["outcome"] == "passed" and again["output"] == "start 2\n", again

    # ---- A stop is confirmed by the computer that ran it.
    follower = start(env, action="check", space=sid, name="long")
    wait_for((cache / "ready").exists, "the long check")
    call(env, action="stop", space=sid)
    view, _, _ = finish(follower)
    stopped = view["record"]
    assert stopped["outcome"] == "stopped" and stopped["detail"]["ended"] and not scope(), (stopped, scope())

    # ---- With no connection a stop is not claimed, and is confirmed later.
    follower = start(env, action="check", space=sid, name="long")
    wait_for((cache / "ready").exists, "the long check again")
    tower.down()
    call(env, action="stop", space=sid)
    view, _, _ = finish(follower, 90)
    lost = view["record"]
    assert lost["outcome"] == "interrupted" and not lost["detail"]["ended"], lost
    assert "not confirmed" in lost["detail"]["reason"] and len(scope()) == 1, lost
    tower.up()
    assert check(sid, "unit")["outcome"] == "passed" and not scope(), scope()
    [settled] = [r for r in ask(env, action="results", space=sid)["records"] if r["id"] == lost["id"]]
    assert settled["outcome"] == "interrupted" and settled["detail"]["ended"], settled

    # ---- A different host key, a refused key and a missing program run nothing.
    tower.down()
    tower.up("other")
    other = check(sid, "unit")
    assert other["outcome"] == "refused" and "key you confirmed" in other["detail"]["reason"], other
    tower.down()
    tower.up()
    ask(env, action="add_machine", machine=tower.reach(key_file=str(tower.etc / "stranger")))
    other = check(sid, "unit")
    assert other["outcome"] == "refused" and "sign-in" in other["detail"]["reason"], other
    # The same key at a corrected address needs no second confirmation.
    assert ask(env, action="add_machine", machine=tower.reach())["machines"][0]["trusted"]
    assert check(sid, "unit")["outcome"] == "passed"
    refuse(env, "still has a project", action="remove_machine", machine=tower_id, confirmed=True)

    # ---- A closed copy is removed there too.
    ask(env, action="close", space=sid, confirmed=True)
    assert not (tower.house() / "workbench" / sid).exists()
    assert rows("SELECT * FROM copies") == []

    # ---- A whole run moves there, goes on without this computer, comes back.
    ask(env, action="use_machine", project=project)
    planned = {
        "answer": "criteria",
        "criteria": criteria([("unit", "fails"), ("soak", "any")], tests=[write("tests/test_triple.py", TRIPLE_TEST)]),
    }
    script = scripted(
        ("script: scout", EVIDENCE),
        ("script: planner", planned),
        ("script: builder", change(GOOD)),
        ("script: reviewer", {"answer": "review", "verdict": "accept"}),
    )

    def leave():
        """A run stopped in the middle of its first measurement here."""
        worker = start(env, action="begin", project=project, goal=GOAL, script=script, policy={"rehearse": False, "choosing": {"among": ["openai_api"]}})
        wait_for(lambda: glob.glob(str(data / "formation/workbench/*/cache/kept/starts")), "the run's own check", 90)
        [(run,)] = rows("SELECT id FROM runs WHERE state='working'")
        call(env, action="halt", run=run)
        view, _, _ = finish(worker)
        assert view["state"] == "stopped", view["state"]
        return view

    def send(run, **more):
        return start(env, action="send_run", run=run, machine=tower_id, confirmed=True, **more)

    view = leave()
    run, copy = view["id"], view["space"]
    before = rows("SELECT id,unit,outcome FROM checks WHERE space=? ORDER BY id", copy)
    metered = {"client": "openai_api", "model": "gpt-6-luna"}
    refuse(env, "only on this computer", action="send_run", run=run, machine=tower_id, confirmed=True, advisor=metered)
    # Nor may an automatic choice reach one there.
    refuse(env, "only on this computer", action="send_run", run=run, machine=tower_id, confirmed=True, advisor={"client": "auto"})
    refuse(env, "Confirm moving", action="send_run", run=run, machine=tower_id)
    follower = send(run)
    away = tower.cache(copy)
    wait_for((away / "starts").exists, "the run's check there", 60)
    # The follower passes on a new state within a second.
    wait_for(lambda: ask(env, action="run", run=run)["active"], "the view of the run there")
    shown = ask(env, action="run", run=run)
    assert shown["away"]["name"] == NAME and shown["state"] == "working", shown
    for action in (
        {"action": "resume", "run": run},
        {"action": "discard", "run": run, "confirmed": True},
        {"action": "deliver", "run": run, "confirmed": True},
    ):
        if action["action"] != "resume":
            refuse(env, "on another computer", **action)
    # This computer goes away and so does the network.
    follower.kill()
    follower.wait()
    tower.down()
    (away / "go").touch()
    house = tower.house() / "workbench.sqlite3"

    def state():
        with sqlite3.connect(house) as db:
            return db.execute("SELECT state FROM runs WHERE id=?", (run,)).fetchone()[0]

    wait_for(lambda: state() == "verified", "the run to finish by itself", 90)
    tower.up()
    back, stages, _ = call(env, action="follow_run", run=run)
    assert back["state"] == "verified" and "away" not in back, back
    assert stages and any("Came back from Tower." == s["summary"] for s in back["journal"]), back["journal"]
    bundle = ask(env, action="evidence", run=run)["bundle"]
    places = {r["name"]: r.get("place", "") for r in bundle["results"]}
    assert places == {"unit": NAME, "soak": NAME} or places["soak"] == NAME, places
    after = rows("SELECT id,unit,outcome FROM checks WHERE space=? ORDER BY id", copy)
    assert after[: len(before)] == before and len(after) > len(before), (before, after)
    assert "return 3 * n" in bundle["patch"], bundle["patch"]
    with sqlite3.connect(house) as db:
        assert db.execute("SELECT count(*) FROM runs").fetchone() == (0,), "a copy stayed there"
    assert not (tower.house() / "workbench" / copy).exists() and rows("SELECT * FROM copies") == []
    done = ask(env, action="deliver", run=run, confirmed=True)
    assert "return 3 * n" in git(source, "show", f"{done['delivered']['branch']}:src/calc.py")

    # ---- A run there stops on request and comes back stopped.
    run = leave()["id"]
    copy = ask(env, action="run", run=run)["space"]
    follower = send(run)
    wait_for((tower.cache(copy) / "starts").exists, "the second run's check there", 60)
    halted = ask(env, action="halt", run=run)
    assert halted["state"] == "stopped" and "away" not in halted and not scope(), halted
    finish(follower)

    # ---- One that will not answer is taken back as it was, and cleaned later.
    follower = send(run)
    wait_for((tower.cache(copy) / "starts").exists, "the same run there again", 60)
    follower.kill()
    follower.wait()
    tower.down()
    refuse(env, "Confirm going on", action="reclaim_run", run=run)
    mine = ask(env, action="reclaim_run", run=run, confirmed=True)
    assert mine["state"] == "stopped" and "away" not in mine, mine
    assert "did not confirm" in mine["journal"][-1]["summary"], mine["journal"][-1]
    assert len(scope()) == 1, "the other copy was expected to work on"
    tower.up()
    ask(env, action="probe_machine", machine=tower_id)
    assert not scope() and rows("SELECT * FROM copies") == [], (scope(), rows("SELECT * FROM copies"))

    # ---- A run that never reached it stays here.
    tower.down()
    tower.up("other")
    stayed = ask(env, action="send_run", run=run, machine=tower_id, confirmed=True)
    assert "away" not in stayed and "stayed on this computer" in stayed["journal"][-1]["summary"], stayed["journal"][-1]
    tower.down()
    tower.up()
    ask(env, action="discard", run=run, confirmed=True)

    # ---- Queued for it at night while it cannot be reached, the same run waits
    # and goes there once it answers. No client is connected there.
    items = ask(env, action="enqueue", project=project, goal=GOAL, policy={"rehearse": False, "consults": 4}, advisor={"client": "claude"}, reviewer={"client": "codex"})["items"]
    item = max(i["id"] for i in items)
    ask(env, action="place_entry", item=item, machine=tower_id, confirmed=True)
    with sqlite3.connect(data / "formation/workbench.sqlite3") as db:
        db.execute("UPDATE queue SET cleared=1")
    tower.down()
    room = home / "room"
    (room / "proc/pressure").mkdir(parents=True)
    (room / "proc/meminfo").write_text("MemTotal: 64000000 kB\nMemAvailable: 32000000 kB\n")
    (room / "proc/loadavg").write_text("0.10 0.10 0.10 1/100 1\n")
    (room / "proc/pressure/memory").write_text("some avg10=0.00 avg60=0.00 avg300=0.00 total=0\n")
    calm = {**env, "FORMATION_SYNTHETIC_ROOM": str(room)}
    entry = lambda view: next(i for i in view["items"] if i["id"] == item)  # noqa: E731
    night = entry(ask(calm, action="attend"))
    assert night["state"] == "queued" and "tries again" in night["note"], night
    tower.up()
    day = entry(ask(calm, action="attend"))
    assert day["state"] == "done" and day["outcome"] == "waiting" and day["run"] == night["run"], day
    home_again = ask(env, action="run", run=day["run"])
    assert "away" not in home_again and any("Sent to Tower" in s["summary"] for s in home_again["journal"]), home_again
    ask(env, action="discard", run=day["run"], confirmed=True)

    left = ask(env, action="remove_machine", machine=tower_id, confirmed=True)
    assert left["machines"] == [] and "forgotten" in left["note"], left
    assert sorted(p.name for p in (tower.house() / "workbench").iterdir() if p.is_dir()) == []
    # Nothing keeps the tools from being cleaned up there.
    assert not (tower.house() / "roots").exists()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="formation-remote-") as folder:
        base = Path(folder)
        (base / "home").mkdir()
        tower = Tower(base)
        try:
            test(base / "home", tower)
        finally:
            tower.finish()
            for worker in cycle.STARTED:
                if worker.poll() is None:
                    worker.kill()
                    worker.wait()
    print("remote checks and runs: ok")
