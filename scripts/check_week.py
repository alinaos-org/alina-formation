"""Leave Formation alone for a simulated week, and break things while it works.

Every client is a synthetic script and every project is disposable. No model,
account or network is used. A small library loaded into the worker moves its
clock, ends it at a chosen durable write and fills its disk. The worker itself
is the packaged one and knows nothing of this. Each part has a home of its own,
so the parts run side by side.

Name parts to run only those: crash shift week disk clock sleep network upgrade
damage. A normal run ends the worker after every durable write of one run, and
after every eighth of a run that looks for work itself. Add `every` for all.
"""

import itertools
import json
import os
import shutil
import signal
import sqlite3
import subprocess
import sys
import tempfile
import threading
import time
import traceback
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from threading import Lock

PARTS = [a for a in sys.argv[1:] if "/" not in a]
sys.argv[1:] = [a for a in sys.argv[1:] if "/" in a]

import check_cycle as cyc
import check_shift as sh
from check_cycle import CALC, ROOT, ask, git, start
from check_live import CLIENT

DAY = 86_400
FAULT = str((ROOT / "result-tools/fault.so").resolve())
# Central Europe by rule, so no time zone files are needed. Summer time
# begins on 28 March 2027 at 02:00, inside the simulated week.
ZONE = "CET-1CEST,M3.5.0,M10.5.0/3"
HOUR = 3600
# Thursday 25 March 2027, 12:00 in that zone.
NOON = 1_805_972_400
ASKS = {"client": "claude"}
CHECKS = {"client": "codex"}


class Lab:
    """One disposable library with a project, its checks and its clients."""

    def __init__(self, home, name):
        self.home = home / name
        self.data = self.home / "data"
        self.profile = self.data / "formation"
        self.services = self.home / "services"
        self.clock = self.home / "clock"
        self.full = self.home / "full"
        self.home.mkdir()
        self.seen = {}
        self.most = 0
        self.services.mkdir()
        fake = CLIENT.replace("#!/usr/bin/env python3", f"#!{sys.executable}")
        pick = """    import re
    ask=json.loads(asked[-1].split("REQUEST\\n")[1])
    piece=re.search(r"calc\\.(\\w+)\\(",ask["goal"].split("\\n")[0])
    later="Done already" in ask["goal"] or "Tried and left out" in ask["goal"]
    file=root/("answer-%s-%s"%(ask["ask"],piece[1] if piece else "again" if later else "whole"))
"""
        for old, new in [
            ("def record(prompt):\n", "asked=[]\ndef record(prompt):\n    asked.append(prompt)\n    hook()\n"),
            # Something that happens once, while a request is on its way.
            ("def flag(name):\n", "def hook():\n    f,g=root/\"hook\",root/(\"hook.%d\"%os.getpid())\n    if f.exists():\n        f.rename(g)\n        exec(g.read_text())\ndef flag(name):\n"),
            ('    file=root/"synthesis"\n', pick),
            # A request that leaves and is never answered.
            ("def reply(default):\n", 'def reply(default):\n    if (root/"cut").exists():sys.exit(2)\n'),
        ]:
            assert fake.count(old) == 1, old
            fake = fake.replace(old, new)
        for sub in ("", "codex", "claude", "claude/config"):
            (self.profile / sub).mkdir(parents=True, exist_ok=True, mode=0o700)
        for client in ("codex", "claude"):
            (self.home / client).write_text(fake)
            (self.home / client).chmod(0o700)
            for key, answer in sh.ANSWERS.items():
                (self.profile / client / f"answer-{key}").write_text(json.dumps(answer))
        (self.profile / "claude/claude").symlink_to(self.home / "claude")
        self.room = self.home / "room"
        (self.room / "proc/pressure").mkdir(parents=True)
        (self.room / "proc/net").mkdir(parents=True)
        (self.room / "proc/meminfo").write_text("MemTotal: 64000000 kB\nMemAvailable: 32000000 kB\n")
        (self.room / "proc/loadavg").write_text("0.10 0.10 0.10 1/100 1\n")
        (self.room / "proc/pressure/memory").write_text("some avg10=0.00 avg60=0.00 avg300=0.00 total=0\n")
        self.network(True)
        self.disk(50_000)
        self.env = {
            "HOME": str(self.home),
            "XDG_DATA_HOME": str(self.data),
            "LANG": "C.UTF-8",
            "PATH": str(self.home),
            "TZ": ZONE,
            "LD_PRELOAD": FAULT,
            "FAULT_CLOCK": str(self.clock),
            "FAULT_FULL": str(self.full),
            "FORMATION_SYNTHETIC_ROOM": str(self.room),
            "FORMATION_SYNTHETIC_SERVICES": str(self.services),
        }
        found = ask(
            {**self.env, "PATH": os.pathsep.join([str(ROOT / "result-tools/bin"), os.environ.get("PATH", "")])},
            action="toolchain",
            programs=["python3", "sh", "env"],
        )
        self.source = self.home / "projects/calculator"
        (self.source / "src").mkdir(parents=True)
        (self.source / "tests").mkdir()
        (self.source / "src/calc.py").write_text(CALC)
        (self.source / "tests/test_calc.py").write_text(cyc.UNIT)
        git(self.source, "init", "-q", "-b", "main")
        self.commit("First")
        self.project = ask(self.env, action="adopt", root=str(self.source))["project"]
        self.runner = {
            "schema": "formation.runner/1",
            "roots": found["roots"],
            "path": found["path"],
            "checks": [
                {
                    "name": "unit",
                    "argv": ["python3", "-B", "-m", "unittest", "discover", "-s", "tests", "-q"],
                    "limits": cyc.limits(memory_mib=256, cpus=1),
                }
            ],
        }
        ask(self.env, action="save_runner", project=self.project, previous=0, runner=self.runner)

    # ---- What surrounds the worker.
    def network(self, on):
        routes = "Iface\tDestination\tGateway\n" + ("wlan0\t00000000\t0100A8C0\n" if on else "")
        (self.room / "proc/net/route").write_text(routes)

    def disk(self, free):
        (self.room / "disk").write_text(f"{free}\n")

    def at(self, moment):
        """Set the worker's clock to this moment. It runs on from there."""
        new = self.clock.with_suffix(".new")
        new.write_text(str(round(moment - time.time())))
        new.rename(self.clock)

    def now(self):
        return time.time() + (int(self.clock.read_text()) if self.clock.exists() else 0)

    def commit(self, text):
        (self.source / "note.txt").write_text(f"{text}\n")
        git(self.source, "add", "-A")
        git(self.source, "commit", "-q", "-m", text)

    # ---- What its owner asks.
    def do(self, **action):
        return ask(self.env, **action)

    def attend(self, **faults):
        """What the service manager does. Returns the exit code."""
        env = {**self.env, **{k: str(v) for k, v in faults.items()}}
        worker = start(env, action="attend")
        # Read it, because a shift writes more than a pipe holds.
        out = []
        reader = threading.Thread(target=lambda: out.append(len(worker.stdout.read())), daemon=True)
        reader.start()
        try:
            code = worker.wait(timeout=120)
        except subprocess.TimeoutExpired:
            waits = [p.read_text() for p in Path(f"/proc/{worker.pid}/task").glob("*/wchan")]
            raise AssertionError((waits, self.sql("SELECT id,state,note FROM queue"))) from None
        reader.join(10)
        self.most = max(self.most, *out, 0)
        return code

    def work(self, **policy):
        policy = {"consults": 30, "rehearse": False, **policy}
        goal = sh.GOAL if "shift" in policy else sh.IDEAS["triple"][0]
        return dict(project=self.project, goal=goal, policy=policy, advisor=ASKS, reviewer=CHECKS)

    def shift(self, most=2, minutes=0):
        return self.work(shift={"most": most, "minutes": minutes}, preapproved=True, rehearse=True)

    def repeat(self, work=None, days=1, at=120):
        return self.do(action="repeat", **(work or self.work()), every={"days": days, "at": at})["repeats"][-1]

    # ---- What became of it.
    def sql(self, text, *args):
        db = sqlite3.connect(self.profile / "workbench.sqlite3", timeout=20)
        try:
            with db:
                return db.execute(text, args).fetchall()
        finally:
            db.close()

    def queue(self):
        return self.do(action="queue")

    def items(self):
        return sorted(self.queue()["items"], key=lambda i: i["id"])

    def sent(self):
        """Every request a client received."""
        texts = []
        for client in ("claude", "codex"):
            path = self.profile / client / "requests"
            texts += path.read_text().splitlines() if path.exists() else []
        return texts

    def once(self):
        """No request was made twice since this was last asked. Another run
        of the same goal asks the same, so ask after each. Each client keeps
        its own list, so each is counted by itself."""
        for client in ("claude", "codex"):
            path = self.profile / client / "requests"
            texts = path.read_text().splitlines() if path.exists() else []
            asked = texts[self.seen.get(client, 0) :]
            self.seen[client] = len(texts)
            assert len(asked) == len(set(asked)), f"a request was sent twice to {client}"

    def whole(self):
        """The ledger is sound and nothing is left over from a lost worker."""
        assert self.sql("PRAGMA integrity_check") == [("ok",)] and not self.sql("PRAGMA foreign_key_check")
        copies = {i for (i,) in self.sql("SELECT id FROM spaces")}
        used = {i for (i,) in self.sql("SELECT space FROM runs")}
        folders = {p.name for p in (self.profile / "workbench").iterdir()}
        assert copies == used, f"{len(copies - used)} private copies belong to no run"
        assert folders == copies, f"{len(folders - copies)} folders belong to no copy"
        assert not self.sql("SELECT 1 FROM checks WHERE settled=0"), "a check was left open"


    def hook(self, code, client="claude"):
        (self.profile / client / "hook").write_text(f"import sqlite3,time\n{code}\n")

    def leap(self, seconds):
        """Code for a hook that moves the clock while a request is out."""
        path = str(self.clock)
        return f"p=Path({path!r});n=int(p.read_text());q=p.with_suffix('.hook');q.write_text(str(n+{seconds}));q.rename(p)"

    def health(self):
        view = self.do(action="health")
        return view["well"], {n["key"]: n for n in view["needs"]}

    def last(self):
        return self.items()[-1]

    def clear(self):
        """Forget every run and entry, so the next trial starts alike."""
        for item in self.items():
            self.do(action="dequeue", item=item["id"])
        for (run,) in self.sql("SELECT id FROM runs WHERE whole IS NULL"):
            self.do(action="discard", run=run, confirmed=True)
        for (space,) in self.sql("SELECT id FROM spaces"):
            self.do(action="close", space=space, confirmed=True)


def verified(item):
    assert item["state"] == "done" and item["outcome"] == "verified", item


UNSURE = "Whether that was counted is not known"


def crash(home, name, work, step=1, shards=4):
    """End the worker after each durable write of repeated work, from the
    moment it falls due, then let it go on by itself."""
    numbers, guard, said, waits, ends = itertools.count(1, step), Lock(), {}, [], []

    def shard(n):
        lab = Lab(home, f"{name}{n}")
        syncs = lab.home / "syncs"
        lab.repeat(work(lab))
        while not ends:
            with guard:
                number = next(numbers)
            lab.commit(f"Round {number}")
            lab.sql("UPDATE repeats SET due=1")
            syncs.unlink(missing_ok=True)
            code = lab.attend(FAULT_SYNCS=syncs, FAULT_KILL=number)
            if code == 0:
                ends.append(number)
                lab.once()
                verified(lab.last())
                break
            try:
                assert code == -signal.SIGKILL, f"it ended with {code}"
                for _ in range(3):
                    assert lab.attend() == 0, "it could not go on"
                    if all(i["state"] == "done" for i in lab.items()) and lab.items():
                        break
                [item] = lab.items()
                lab.once()
                assert item["state"] == "done", item["note"]
                if item["outcome"] != "verified":
                    # Only a request that may have left is a reason to wait.
                    assert UNSURE in item["note"], item["note"]
                    waits.append(number)
                lab.whole()
            except AssertionError as e:
                said.setdefault(str(e)[:200], []).append(number)
            lab.seen = {c: len(p.read_text().splitlines()) for c in ("claude", "codex") if (p := lab.profile / c / "requests").exists()}
            lab.clear()

    with ThreadPoolExecutor(shards) as pool:
        for job in [pool.submit(shard, n) for n in range(shards)]:
            job.result()
    assert not said, said
    return f"{min(ends) - 1} durable writes, {len(waits)} left to the owner because a request was out"


def week(home):
    """Eight days on its own, woken every hour. The project changes on most of
    them, and one night has no two o'clock."""
    lab = Lab(home, "week")
    lab.at(NOON)
    lab.do(action="set_background", on=True)
    lab.repeat(lab.shift(most=2))
    lab.do(action="set_notice", on=True)
    starts, days = [], 8
    for hour in range(24 * days):
        lab.at(NOON + hour * HOUR + 300)
        # Its owner commits every evening but the fifth.
        if hour % 24 == 6 and hour // 24 != 4:
            lab.commit(f"Day {hour // 24}")
        had = len(lab.sql("SELECT id FROM queue"))
        # Asleep over the second night, so that one is done late.
        if hour in range(36, 46):
            continue
        assert lab.attend() == 0, hour
        if len(lab.sql("SELECT id FROM queue")) > had:
            starts.append(hour)
        lab.once()
        if hour % 12 == 11:
            well, lines = lab.health()
            assert well, (hour, lines)
            assert (lab.profile / "workbench-copy.sqlite3").exists()
    print("Most one worker wrote:", lab.most, "bytes")
    items = lab.items()
    assert len(items) == days - 1, starts
    for item in items:
        verified(item)
    # Two o'clock is hour 14 in winter and 13 in summer, and the third night
    # has none. After the fifth it waits for a commit, which comes at hour 6.
    assert starts == [14, 46, 62, 85, 126, 150, 174], starts
    lab.whole()
    notices = (lab.services / "asked").read_text().count("Formation is done for now")
    assert notices == len(items), notices
    return f"{len(items)} pieces of work in {days} days, one late after sleep, one night without two o'clock, one without a commit"


def disk(home):
    lab = Lab(home, "disk")
    # Too little for its checks: it waits, and says so.
    lab.disk(1000)
    lab.repeat()
    lab.sql("UPDATE repeats SET due=1")
    assert lab.attend() == 0
    item = lab.last()
    assert item["state"] == "queued" and "disk space" in item["note"] and not lab.sent(), item
    well, lines = lab.health()
    assert not well and not lines["disk"]["done"], lines
    lab.disk(50_000)
    assert lab.attend() == 0
    verified(lab.last())
    lab.once()
    lab.clear()
    # It runs out between two requests, and the run waits where it is.
    lab.commit("Fuller")
    lab.sql("UPDATE repeats SET due=1")
    lab.hook(f"Path({str(lab.room / 'disk')!r}).write_text('100')")
    before = len(lab.sent())
    assert lab.attend() == 0
    assert lab.last()["state"] == "queued" and "Only 100 MiB" in lab.last()["note"], lab.last()
    assert len(lab.sent()) == before + 1
    lab.disk(50_000)
    assert lab.attend() == 0
    verified(lab.last())
    lab.once()
    lab.clear()
    # The disk is really full, from a chosen write on.
    unsure = 0
    syncs = lab.home / "syncs"
    writes = (1, 4, 9, 16, 25, 36, 49)
    for number in writes:
        lab.commit(f"Full {number}")
        lab.sql("UPDATE repeats SET due=1")
        syncs.unlink(missing_ok=True)
        worker = start({**lab.env, "FAULT_SYNCS": str(syncs)}, action="attend")
        while worker.poll() is None and not (syncs.exists() and syncs.stat().st_size >= number):
            time.sleep(0.002)
        lab.full.touch()
        lab.disk(0)
        worker.wait(timeout=120)
        lab.attend()
        lab.full.unlink()
        lab.disk(50_000)
        for _ in range(3):
            assert lab.attend() == 0
        item = lab.last()
        if item["outcome"] != "verified":
            assert item["state"] == "done" and UNSURE in item["note"], (number, item)
            unsure += 1
        lab.once()
        lab.whole()
        lab.clear()
    return f"full at {len(writes)} places, {unsure} left to the owner because a request was out"


def clock(home):
    lab = Lab(home, "clock")
    lab.at(NOON)
    lab.do(action="set_background", on=True)
    lab.repeat()
    assert lab.attend() == 0 and not lab.items()
    # A dead battery says it is years later. The work due is done once.
    lab.at(NOON + 5 * 365 * DAY)
    assert lab.attend() == 0 and lab.attend() == 0
    assert len(lab.items()) == 1
    verified(lab.last())
    lab.once()
    # The clock is right again, and the next night still comes.
    lab.at(NOON + HOUR)
    lab.commit("Right again")
    assert lab.attend() == 0
    [again] = lab.queue()["repeats"]
    assert NOON < again["due"] < NOON + DAY, again
    lab.at(NOON + DAY)
    assert lab.attend() == 0 and len(lab.items()) == 2
    verified(lab.last())
    lab.once()
    # It moves in the middle of a request, both ways.
    for move in (-3 * DAY, 3 * DAY):
        lab.commit(f"Moved {move}")
        lab.sql("UPDATE repeats SET due=1")
        lab.hook(lab.leap(move))
        assert lab.attend() == 0
        verified(lab.last())
        lab.once()
    lab.whole()
    return "five years ahead and back, and days either way during a request"


def sleep(home):
    lab = Lab(home, "sleep")
    lab.at(NOON)
    # An hour to work, and the computer sleeps all night in its first request.
    lab.repeat(lab.shift(minutes=60))
    lab.sql("UPDATE repeats SET due=1")
    lab.hook(lab.leap(9 * HOUR))
    assert lab.attend() == 0
    item = lab.last()
    verified(item)
    parts = lab.do(action="run", run=item["run"])["parts"]
    assert len([p for p in parts if p.get("done")]) == 2, parts
    lab.once()
    lab.whole()
    return "nine hours asleep in a shift of one hour, and it still made both improvements"


def network(home):
    lab = Lab(home, "network")
    lab.at(NOON)
    lab.network(False)
    lab.repeat()
    lab.sql("UPDATE repeats SET due=1")
    assert lab.attend() == 0
    assert lab.last()["state"] == "queued" and "network" in lab.last()["note"], lab.last()
    lab.network(True)
    # It goes away after the first request.
    lab.hook(f"p=Path({str(lab.room / 'proc/net/route')!r});p.write_text(p.read_text().splitlines()[0]+chr(10))")
    assert lab.attend() == 0
    assert lab.last()["state"] == "queued" and len(lab.sent()) == 1, (lab.last(), lab.sent())
    assert lab.attend() == 0 and len(lab.sent()) == 1
    lab.network(True)
    assert lab.attend() == 0
    verified(lab.last())
    lab.once()
    # Its client is gone for a while, as during its own update. Nothing leaves,
    # nothing counts, and it tries less and less often.
    lab.commit("Client gone")
    lab.sql("UPDATE repeats SET due=1")
    link = lab.profile / "claude/claude"
    link.rename(link.with_suffix(".away"))
    sent, tries = len(lab.sent()), []
    for quarter in range(24):
        lab.at(NOON + quarter * 15 * 60 + 30)
        assert lab.attend() == 0
        run = lab.last()["run"]
        [(memo,)] = lab.sql("SELECT memo FROM runs WHERE id=?", run)
        memo = json.loads(memo)
        assert memo["consults"] == 0, memo["consults"]
        tries.append(len(memo["exchanges"]))
    assert tries[0] == 1 and tries[-1] in (4, 5), tries
    assert lab.last()["state"] == "queued" and "tries again" in lab.last()["note"] and len(lab.sent()) == sent, lab.last()
    link.with_suffix(".away").rename(link)
    lab.at(NOON + 13 * HOUR)
    assert lab.attend() == 0
    verified(lab.last())
    lab.once()
    # A request leaves and nothing comes back. It is not sent again, and the
    # next night tries the same commit afresh.
    lab.commit("Cut")
    lab.sql("UPDATE repeats SET due=1")
    cut = lab.profile / "claude/cut"
    cut.touch()
    assert lab.attend() == 0 and lab.attend() == 0
    lost = lab.last()
    assert lost["state"] == "done" and lost["outcome"] == "waiting" and len(lab.sent()) >= sent + 1, lost
    cut.unlink()
    lab.sql("UPDATE repeats SET due=1")
    assert lab.attend() == 0
    assert lab.last()["id"] != lost["id"]
    verified(lab.last())
    lab.whole()
    return f"gone before, between and during requests, and {tries[-1]} tries in six hours without a client"


def upgrade(home):
    lab = Lab(home, "upgrade")
    # This worker's file is replaced and the ledger moves on while it works.
    own = lab.home / "formation/bin/formation-local"
    own.parent.mkdir(parents=True)
    shutil.copy(cyc.WORKER, own)
    lab.do(action="enqueue", **lab.work())
    lab.do(action="enqueue", **lab.work())
    lab.sql("UPDATE queue SET cleared=1")
    ledger = str(lab.profile / "workbench.sqlite3")
    [(version,)] = lab.sql("PRAGMA user_version")
    lab.hook(f"os.unlink({str(own)!r});d=sqlite3.connect({ledger!r},timeout=20);d.execute('PRAGMA user_version=99');d.close()")
    request = json.dumps({"v": 1, "action": {"action": "attend"}})
    done = subprocess.run([own, "--workbench"], input=request.encode(), env=lab.env, capture_output=True, timeout=120, check=False)
    lab.sql(f"PRAGMA user_version={version}")
    assert done.returncode == 0 and not own.exists(), done.stderr[-300:]
    states = [i["state"] for i in lab.items()]
    assert states[0] == "done" and states[1] == "queued", lab.items()
    verified(lab.items()[0])
    lab.once()
    # The new version goes on.
    assert lab.attend() == 0
    verified(lab.last())
    lab.once()
    # An upgrade of the system starts the service manager again, so two
    # checks in a row get no sandbox. They wait and are tried once more.
    lab.commit("System upgrade")
    lab.do(action="enqueue", **lab.work())
    lab.sql("UPDATE queue SET cleared=1")
    scope = lab.home / "scope"
    scope.write_text("..")
    assert lab.attend(FAULT_SCOPE=scope) == 0 and scope.read_text() == ""
    assert all(i["state"] == "done" for i in lab.items()), lab.items()
    for item in lab.items():
        verified(item)
    lab.once()
    # An old version says plainly that it cannot read a newer ledger.
    lab.sql("PRAGMA user_version=99")
    assert lab.attend() == 1
    _, lines = lab.health()
    assert "newer Formation" in lines["ledger"]["detail"], lines
    lab.sql(f"PRAGMA user_version={version}")
    lab.once()
    lab.whole()
    return "its program and its ledger replaced during a run, and the service manager away for two checks"


def damage(home):
    lab = Lab(home, "damage")
    lab.at(NOON)
    lab.do(action="set_background", on=True)
    lab.do(action="set_notice", on=True)
    lab.repeat()
    lab.sql("UPDATE repeats SET due=1")
    assert lab.attend() == 0
    verified(lab.last())
    # One entry and one repeat that cannot be read do not stop the others.
    lab.do(action="enqueue", **lab.work())
    lab.do(action="enqueue", **lab.work())
    lab.repeat()
    lab.sql("UPDATE queue SET cleared=1")
    lab.sql("UPDATE queue SET policy='{' WHERE id=(SELECT min(id) FROM queue WHERE state='queued')")
    lab.sql("UPDATE repeats SET advisor='nobody' WHERE id=(SELECT max(id) FROM repeats)")
    assert lab.attend() == 0
    assert [i["state"] for i in lab.items()] == ["done", "failed", "done"], lab.items()
    verified(lab.last())
    well, lines = lab.health()
    assert not well and not lines["queue"]["done"], lines
    lab.clear()
    lab.do(action="end_repeat", repeat=lab.queue()["repeats"][-1]["id"])

    # The daily copy, then a ledger that is damaged, cut short or empty.
    ledger, copy = lab.profile / "workbench.sqlite3", lab.profile / "workbench-copy.sqlite3"
    day = 1
    for kind in ("noise", "short", "empty"):
        day += 2
        lab.at(NOON + day * DAY)
        lab.commit(kind)
        lab.do(action="set_queue", previous=lab.queue()["policy"]["revision"], paused=False, slots=1)
        assert lab.attend() == 0
        verified(lab.last())
        assert copy.exists() and copy.stat().st_mode & 0o77 == 0
        lab.sql("PRAGMA wal_checkpoint(TRUNCATE)")
        kept = copy.read_bytes()
        whole = ledger.read_bytes()
        ledger.write_bytes({"noise": b"\x5a" * len(whole), "short": whole[: len(whole) // 3], "empty": b""}[kind])
        for end in ("-wal", "-shm"):
            ledger.with_name(ledger.name + end).unlink(missing_ok=True)
        told = (lab.services / "asked").read_text().count("Formation needs you")
        for hour in range(1, 7):
            lab.at(NOON + day * DAY + hour * DAY)
            assert lab.attend() == 1, kind
        assert (lab.services / "asked").read_text().count("Formation needs you") == told + 1, "one notice, not six"
        assert copy.read_bytes() == kept, "a damaged ledger replaced its copy"
        well, lines = lab.health()
        assert not well and "repair" in lines["ledger"]["detail"], lines
        cyc.refuse(lab.env, "Confirm", action="mend")
        assert lab.do(action="mend", confirmed=True)["well"] in (True, False)
        view = lab.queue()
        assert view["policy"]["paused"] and not [i for i in view["items"] if i["state"] == "running"], view
        cyc.refuse(lab.env, "nothing to repair", action="mend", confirmed=True)
        assert lab.health()[1]["ledger"]["done"]
        day += 7
    assert len(list(lab.profile.glob("damaged-workbench-*.sqlite3"))) >= 2
    # Turned off, nothing keeps a copy.
    lab.do(action="set_background", on=False)
    assert not copy.exists()
    return "unreadable entries, and a ledger of noise, cut short and emptied, each repaired"


def main():
    every = "every" in PARTS
    with tempfile.TemporaryDirectory(prefix="formation-week-") as tmp:
        home = Path(tmp)
        jobs = {
            "crash": lambda: crash(home, "crash", Lab.work),
            "shift": lambda: crash(home, "shift", Lab.shift, step=1 if every else 8),
            **{f.__name__: lambda f=f: f(home) for f in (week, disk, clock, sleep, network, upgrade, damage)},
        }
        chosen = [n for n in jobs if n in PARTS] or list(jobs)
        with ThreadPoolExecutor(4) as pool:
            running = {name: pool.submit(jobs[name]) for name in chosen}
            failed = []
            for name, job in running.items():
                try:
                    print(f"{name}: {job.result()}", flush=True)
                except Exception:
                    traceback.print_exc()
                    failed.append(name)
        for left in cyc.STARTED:
            if left.poll() is None:
                left.kill()
        if failed:
            raise SystemExit("Failed: " + ", ".join(failed))


if __name__ == "__main__":
    main()
