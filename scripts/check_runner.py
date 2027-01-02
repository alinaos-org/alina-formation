"""Run owner-granted checks in a private copy and prove what contains them.

Every repository, profile, program and result here is synthetic. No model,
account or network is used. This check needs the user's systemd service
manager, unprivileged user namespaces and the Nix store query program, so it
runs outside the offline test namespace. The checks it starts have no network.
"""

import glob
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
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
WORKER = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "result") / "bin/formation-local"
GIT = str(Path(shutil.which("git")).resolve())
# The same user and files with the user's service manager hidden, so no
# limited scope can be made.
ISOLATE = [
    str((ROOT / "result-isolation/bin/bwrap").resolve(strict=True)),
    "--dev-bind",
    "/",
    "/",
    "--tmpfs",
    f"/run/user/{os.getuid()}",
    "--",
]

CALC = "def double(n):\n    return n + n\n"
WRONG = "def double(n):\n    return n + n + 1\n"
UNIT = """import sys
import unittest

sys.path.insert(0, "src")
import calc


class Doubling(unittest.TestCase):
    def test_double(self):
        self.assertEqual(calc.double(4), 8)
"""

PROBE = r"""
import json, os, pathlib, socket, sys
facts = {"env": dict(os.environ), "cwd": os.getcwd(), "ids": [os.getuid(), os.getgid()]}
facts["host"] = socket.gethostname()
facts["root"] = sorted(os.listdir("/"))
facts["home"] = sorted(os.listdir(os.environ["HOME"]))
facts["tool"] = pathlib.Path(os.environ["HOME"], ".config/tool.toml").read_text()
facts["outside"] = [os.path.lexists(p) for p in sys.argv[1:]]
facts["processes"] = len([p for p in os.listdir("/proc") if p.isdigit()])
facts["interfaces"] = [name for _, name in socket.if_nameindex()]
try:
    socket.create_connection(("192.0.2.1", 53), timeout=2)
    facts["network"] = "connected"
except OSError as error:
    facts["network"] = type(error).__name__
facts["sh"] = os.path.exists("/bin/sh") and os.path.exists("/bin/bash")
facts["envtool"] = os.path.exists("/usr/bin/env")
facts["shell"] = os.popen("echo from-shell").read().strip()
try:
    open(sys.executable, "ab").close()
    facts["store"] = "writable"
except OSError as error:
    facts["store"] = type(error).__name__
try:
    os.unshare(os.CLONE_NEWUSER)
    facts["userns"] = "allowed"
except OSError as error:
    facts["userns"] = type(error).__name__
# What a careless or hostile build might leave in the tree.
pathlib.Path("left.txt").write_text("stray\n")
pathlib.Path("src/calc.py").write_text("tampered\n")
os.makedirs(".git/hooks")
pathlib.Path(".git/hooks/post-checkout").write_text("#!/bin/sh\n")
os.makedirs("locked/inner")
pathlib.Path("locked/inner/file").write_text("x")
os.symlink("/", "escape")
print("\x1b[31mred\x1b[0m \u202eflipped")
print("FACTS " + json.dumps(facts), flush=True)
# Last, because a check is ended when its folders are measured while one is
# locked, and that happens every half second.
os.chmod("locked", 0)
"""

LONG = r"""
import os, time
if os.fork() == 0:
    os.setsid()
    if os.fork() == 0:
        while True:
            with open("/cache/beat", "a") as beat:
                beat.write("b")
            time.sleep(0.05)
    os._exit(0)
print("started", flush=True)
time.sleep(600)
"""

HOG = 'blocks = []\nwhile True:\n    blocks.append(b"x" * (8 << 20))\n'
FORKS = r"""
import os, sys, time
kids = 0
try:
    while kids < 200:
        if os.fork() == 0:
            time.sleep(30)
            os._exit(0)
        kids += 1
except OSError as error:
    print(f"refused after {kids}", flush=True)
    sys.exit(3)
print("never limited")
"""
FLOOD = 'import sys\nwhile True:\n    sys.stdout.write("x" * 1023 + "\\n")\n'
FILL = r"""
import time
count = 0
while True:
    with open(f"/cache/blob{count}", "wb") as blob:
        blob.write(b"\0" * (1 << 20))
    count += 1
    time.sleep(0.02)
"""
HIDDEN = 'import os, time\nos.makedirs("/cache/secret/inner")\nos.chmod("/cache/secret", 0)\ntime.sleep(600)\n'
STAMP = r"""
import pathlib
count = pathlib.Path("/cache/count")
n = int(count.read_text()) + 1 if count.exists() else 1
count.write_text(str(n))
print("count", n)
"""
NAP = 'import time\nprint("napping", flush=True)\ntime.sleep(600)\n'


def git(root, *args):
    return subprocess.run(
        [GIT, "-c", "user.name=Fixture", "-c", "user.email=test@example.invalid", *args],
        cwd=root,
        env={"HOME": str(root.parent), "PATH": os.environ.get("PATH", ""), "GIT_CONFIG_GLOBAL": "/dev/null"},
        capture_output=True,
        check=True,
        text=True,
    ).stdout


def exchange(env, action, prefix=()):
    run = subprocess.run(
        [*prefix, WORKER, "--workbench"],
        input=json.dumps({"v": 1, "action": action}).encode(),
        env=env,
        capture_output=True,
        timeout=180,
        check=False,
    )
    events = [json.loads(line) for line in run.stdout.splitlines()]
    return run.returncode, events


def ask(env, prefix=(), **action):
    code, events = exchange(env, action, prefix)
    assert code == 0 and events, (code, events)
    *progress, event = events
    assert event["event"] == "view" and event["v"] == 1, event
    assert all(p["event"] == "progress" for p in progress), progress
    say = event["say"]
    assert say and len(say) < 240 and "/" not in say and "\n" not in say, say
    return event["view"]


def refuse(env, needle, **action):
    code, events = exchange(env, action)
    assert code == 1 and events[-1]["event"] == "error", events
    assert needle in events[-1]["message"], (needle, events[-1]["message"])


def check(env, space, name, prefix=()):
    record = ask(env, prefix, action="check", space=space, name=name)["record"]
    assert record["name"] == name and record["space"] == space, record
    assert record["finished"] is not None and record["outcome"] != "running", record
    return record


def limits(**changed):
    base = {"seconds": 60, "memory_mib": 512, "tasks": 64, "cpus": 2, "output_kib": 256, "disk_mib": 64}
    return {**base, **changed}


def scopes():
    uid = os.getuid()
    return glob.glob(
        f"/sys/fs/cgroup/user.slice/user-{uid}.slice/user@{uid}.service/app.slice/formation-check-*.scope"
    )


def settles(path, grace=1.0):
    """True once a file a check kept writing has stopped growing."""
    first = path.stat().st_size
    time.sleep(grace)
    return path.stat().st_size == first


STARTED = []


def start(env, space, name):
    """Begin a check in the background. The caller waits for its heartbeat."""
    worker = subprocess.Popen(
        [WORKER, "--workbench"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        env=env,
    )
    worker.stdin.write(json.dumps({"v": 1, "action": {"action": "check", "space": space, "name": name}}).encode())
    worker.stdin.close()
    STARTED.append(worker)
    return worker


def test(home):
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
    # Personal files a check must never see.
    (home / ".ssh").mkdir()
    (home / ".ssh/id_fixture").write_text("synthetic key\n")
    secret = home / "notes.txt"
    secret.write_text("synthetic private note\n")

    run = subprocess.run(
        [WORKER],
        input=b'{"v":1,"command":{"op":"create_project","name":"Calculator"}}\n',
        env=env,
        capture_output=True,
        check=True,
    )
    assert run.returncode == 0
    with sqlite3.connect(data / "formation/chats.sqlite3") as db:
        [(project,)] = db.execute("SELECT id FROM projects WHERE name='Calculator'")

    # Finding programs lists store paths. It saves nothing and runs nothing.
    tools = ROOT / "result-tools/bin"
    found = ask(
        {**env, "PATH": os.pathsep.join([str(tools), os.environ.get("PATH", "")])},
        action="toolchain",
        programs=["python3", "sh", "env", "formation-no-such-program"],
    )
    assert found["missing"] == ["formation-no-such-program"], found["missing"]
    assert len(found["roots"]) > 3 and all(r.startswith("/nix/store/") and r.count("/") == 3 for r in found["roots"])
    assert 1 <= len(found["path"]) <= 3 and all(p.startswith("/nix/store/") for p in found["path"])
    refuse(env, "without a folder", action="toolchain", programs=["/bin/sh"])
    refuse(env, "whole Nix store paths", action="toolchain", programs=["sh"], extra=["/home"])

    def command(name, code, *more, folder="", cache="fresh", **changed):
        return {
            "name": name,
            "argv": ["python3", "-B", "-c", code, *more],
            "folder": folder,
            "cache": cache,
            "limits": limits(**changed),
        }

    ledger = data / "formation/workbench.sqlite3"
    runner = {
        "schema": "formation.runner/1",
        "roots": found["roots"],
        "path": found["path"],
        "env": {"FORMATION_FIXTURE": "synthetic"},
        "files": {".config/tool.toml": "offline = true\n"},
        "checks": [
            {
                "name": "unit",
                "argv": ["python3", "-B", "-m", "unittest", "discover", "-s", "tests", "-q"],
                "limits": limits(),
            },
            command("probe", PROBE, str(home), str(secret), str(source), str(ledger), str(data), "/home", "/run"),
            command("nap", NAP, seconds=3),
            command("long", LONG, cache="kept", seconds=120),
            command("hog", HOG, memory_mib=128),
            command("forks", FORKS, tasks=16),
            command("flood", FLOOD, output_kib=64),
            command("fill", FILL, disk_mib=8),
            command("hidden", HIDDEN),
            command("stamp", STAMP, cache="kept"),
            command("stamp-fresh", STAMP),
            command("elsewhere", NAP, folder="no/such/folder"),
        ],
    }

    # A grant belongs to a linked project and is replaced only knowingly.
    assert ask(env, action="runner", project=project) == {"kind": "runner", "project": project, "revision": 0, "digest": ""}
    refuse(env, "Link a repository", action="save_runner", project=project, previous=0, runner=runner)
    refuse(env, "Link a repository", action="suggest", project=project)
    ask(env, action="link", project=project, root=str(source))

    # A suggestion comes from file names in the commit. It saves nothing, and
    # a program that cannot be found is said rather than granted.
    searching = {**env, "PATH": os.pathsep.join([str(tools), os.environ.get("PATH", "")])}
    offered = ask(searching, action="suggest", project=project)
    assert offered["kinds"] == ["Python"] and offered["notes"] == [], offered
    [proposal] = offered["runner"]["checks"]
    assert proposal["argv"] == ["python3", "-B", "-m", "unittest", "discover", "-s", "tests"], proposal
    without = ask(env, action="suggest", project=project)
    assert "runner" not in without and "did not find in the Nix store" in without["notes"][0], without
    assert ask(env, action="runner", project=project)["revision"] == 0
    [listed] = ask(env, action="projects")["projects"]
    assert listed["checks"] == 0 and project not in [
        p["project"] for p in ask(env, action="projects")["unlinked"]
    ], listed
    # The owner can grant it as it stands, and it runs.
    trial = ask(env, action="open", project=project)["space"]["id"]
    ask(env, action="save_runner", project=project, previous=0, runner=offered["runner"])
    assert check(env, trial, "python-tests")["outcome"] == "passed"
    ask(env, action="close", space=trial, confirmed=True)
    with sqlite3.connect(ledger) as db:
        db.execute("DELETE FROM runners")

    space = ask(env, action="open", project=project)["space"]
    sid, origin = space["id"], space["origin"]
    refuse(env, "Save a runner", action="check", space=sid, name="unit")
    for spoil, needle in [
        (lambda r: r.update(schema="formation.runner/9"), "Unknown runner format"),
        (lambda r: r["roots"].append("/nix/store/" + "0" * 32 + "-absent"), "not on this computer"),
        (lambda r: r.update(path=["/usr/bin"]), "inside a listed root"),
        (lambda r: r["roots"].append("/home"), "one version of a language tool"),
        (lambda r: r["roots"].append("/home/formation-absent/.rustup/toolchains/stable"), "not on this computer"),
        (lambda r: r["env"].update(PATH="/bin"), "HOME, PATH and TMPDIR are fixed"),
        (lambda r: r["checks"][0]["argv"].__setitem__(0, "/bin/sh"), "program name"),
        (lambda r: r["checks"][0]["argv"].__setitem__(0, "formation-absent"), "no program for the check named unit"),
        (lambda r: r["checks"][0]["limits"].update(memory_mib=1), "outside the supported range"),
        (lambda r: r["checks"][0].update(folder="../.."), "plain relative"),
    ]:
        broken = json.loads(json.dumps(runner))
        spoil(broken)
        refuse(env, needle, action="save_runner", project=project, previous=0, runner=broken)
    saved = ask(env, action="save_runner", project=project, previous=0, runner=runner)
    assert saved["revision"] == 1 and len(saved["digest"]) == 64 and saved["runner"]["checks"][0]["name"] == "unit"
    refuse(env, "changed since it was read", action="save_runner", project=project, previous=0, runner=runner)
    assert ask(env, action="save_runner", project=project, previous=1, runner=runner)["revision"] == 2
    refuse(env, "no check with that name", action="check", space=sid, name="absent")

    # Success, then an honest failure after a change, then success after rollback.
    passed = check(env, sid, "unit")
    assert passed["outcome"] == "passed" and passed["detail"]["exit"] == 0 and passed["detail"]["ended"], passed
    assert passed["checkpoint"] == origin and passed["detail"]["left_behind"] == 0, passed
    assert passed["detail"]["peak_memory"] > 1 << 20, passed
    change = {
        "schema": "formation.change/1",
        "parent": origin,
        "summary": "Break doubling",
        "edits": [{"edit": "write", "path": "src/calc.py", "text": WRONG}],
    }
    broken = ask(env, action="apply", space=sid, change=change)["space"]["head"]
    failed = check(env, sid, "unit")
    assert failed["outcome"] == "failed" and failed["detail"]["exit"] == 1, failed
    assert failed["checkpoint"] == broken and "AssertionError: 9 != 8" in failed["output"], failed
    assert failed["command"] != passed["command"], "the checkpoint is part of the command identity"
    ask(env, action="rollback", space=sid, checkpoint=origin)
    again = check(env, sid, "unit")
    assert again["outcome"] == "passed" and again["command"] == passed["command"], again

    # What a check can see, reach and leave behind.
    probe = check(env, sid, "probe")
    assert probe["outcome"] == "passed", probe
    [line] = [x for x in probe["output"].splitlines() if x.startswith("FACTS ")]
    facts = json.loads(line[6:])
    assert facts["env"] == {
        "HOME": "/home/check",
        "USER": "check",
        "LOGNAME": "check",
        "LANG": "C.UTF-8",
        "TMPDIR": "/tmp",
        "PATH": ":".join(found["path"]),
        "FORMATION_FIXTURE": "synthetic",
        "PWD": "/work",
    }, facts["env"]
    assert facts["cwd"] == "/work" and facts["ids"] == [1000, 1000] and facts["host"] == "formation-check", facts
    assert facts["root"] == ["bin", "cache", "dev", "etc", "home", "nix", "proc", "tmp", "usr", "work"], facts["root"]
    assert facts["home"] == [".config"] and facts["tool"] == "offline = true\n", facts
    assert facts["outside"] == [False] * 5 + [True, False], facts["outside"]
    assert facts["processes"] <= 3, facts["processes"]
    assert facts["interfaces"] == ["lo"] and facts["network"] != "connected", facts
    assert facts["sh"] and facts["envtool"] and facts["shell"] == "from-shell", facts
    assert facts["store"] != "writable" and facts["userns"] != "allowed", facts
    assert "\x1b" not in probe["output"] and "\u202e" not in probe["output"], "control characters were kept"
    assert "red flipped" in probe["output"], probe["output"]
    assert probe["detail"]["left_behind"] == 4, probe["detail"]
    tree = data / "formation/workbench" / sid / "tree"
    assert sorted(p.name for p in tree.iterdir()) == ["src", "tests"], "the tree was not restored"
    assert (tree / "src/calc.py").read_text() == CALC
    assert not (data / "formation/workbench" / sid / "run").exists()
    assert check(env, sid, "unit")["outcome"] == "passed"

    # A time limit ends the check and reports progress while it waits.
    code, events = exchange(env, {"action": "check", "space": sid, "name": "nap"})
    assert code == 0 and events[-1]["event"] == "view", events
    assert any(e["event"] == "progress" and e["check"] == "nap" for e in events[:-1]), events
    nap = events[-1]["view"]["record"]
    assert nap["outcome"] == "timed_out" and nap["detail"]["ended"] and "3 second limit" in nap["detail"]["reason"], nap
    assert 3000 <= nap["detail"]["millis"] < 9000 and "napping" in nap["output"], nap

    # Each ceiling ends the whole check and names itself.
    hog = check(env, sid, "hog")
    assert hog["outcome"] == "limit" and "128 MiB memory ceiling" in hog["detail"]["reason"], hog
    assert hog["detail"]["peak_memory"] <= 128 << 20 and hog["detail"]["ended"], hog
    forks = check(env, sid, "forks")
    assert forks["outcome"] == "failed" and forks["detail"]["exit"] == 3, forks
    assert "task ceiling" in forks["detail"]["reason"], forks
    [refusal] = [x for x in forks["output"].splitlines() if x.startswith("refused after ")]
    assert 1 <= int(refusal.split()[2]) <= 16, refusal
    flood = check(env, sid, "flood")
    assert flood["outcome"] == "limit" and "64 KiB of output" in flood["detail"]["reason"], flood["detail"]
    assert flood["detail"]["output_bytes"] > 64 * 1024 and len(flood["output"]) <= 64 * 1024, flood["detail"]
    fill = check(env, sid, "fill")
    assert fill["outcome"] == "limit" and "8 MiB of disk" in fill["detail"]["reason"], fill["detail"]
    assert fill["detail"]["millis"] < 20000, fill["detail"]
    hidden = check(env, sid, "hidden")
    assert hidden["outcome"] == "limit" and "cannot be measured" in hidden["detail"]["reason"], hidden["detail"]
    assert not (data / "formation/workbench" / sid / "run").exists(), "scratch files were kept"

    # A fresh cache forgets. A kept cache remembers within this copy only.
    assert [check(env, sid, "stamp-fresh")["output"].strip() for _ in range(2)] == ["count 1", "count 1"]
    assert [check(env, sid, "stamp")["output"].strip() for _ in range(2)] == ["count 1", "count 2"]

    # Nothing runs when the grant cannot be honoured or limits cannot be enforced.
    elsewhere = check(env, sid, "elsewhere")
    assert elsewhere["outcome"] == "refused" and "folder is not in the copy" in elsewhere["detail"]["reason"], elsewhere
    unlimited = check(env, sid, "stamp", prefix=ISOLATE)
    assert unlimited["outcome"] == "refused" and "enforced limits" in unlimited["detail"]["reason"], unlimited
    assert unlimited["detail"]["ended"] and check(env, sid, "stamp")["output"].strip() == "count 3"

    # A service manager that answers late costs a moment. The check runs once.
    here, there = data / "late-manager", data / "real-manager"
    here.mkdir()
    there.mkdir()
    runtime = f"/run/user/{os.getuid()}"
    late = [ISOLATE[0], "--dev-bind", "/", "/", "--bind", runtime, str(there), "--bind", str(here), runtime, "--"]
    arrive = threading.Timer(0.6, lambda: [(here / name).symlink_to(there / name) for name in ("bus", "systemd")])
    arrive.start()
    begun = time.monotonic()
    delayed = check(env, sid, "stamp", prefix=late)
    arrive.join()
    assert delayed["outcome"] == "passed" and delayed["output"].strip() == "count 4", delayed
    assert time.monotonic() - begun >= 1, "the first try did not meet a missing manager"

    # Stopping is a request. The result says what ended, including a detached child.
    idle = set(scopes())
    beat = data / "formation/workbench" / sid / "cache/kept/beat"
    assert ask(env, action="stop", space=sid) == {"kind": "stopping", "space": sid, "requested": False}
    worker = start(env, sid, "long")
    deadline = time.monotonic() + 30
    while not beat.exists() or beat.stat().st_size < 5:
        assert time.monotonic() < deadline and worker.poll() is None, "the long check never started"
        time.sleep(0.05)
    assert not settles(beat, 0.5), "the detached child is not writing"
    assert len(set(scopes()) - idle) == 1, scopes()
    running = ask(env, action="results", space=sid)["records"][0]
    assert running["name"] == "long" and running["outcome"] == "running" and "finished" not in running, running
    refuse(env, "Another operation is using this private copy", action="check", space=sid, name="unit")
    refuse(env, "Another operation is using this private copy", action="apply", space=sid, change=change)
    assert ask(env, action="stop", space=sid)["requested"] is True
    out, _ = worker.communicate(timeout=30)
    stopped = json.loads(out.splitlines()[-1])["view"]["record"]
    assert stopped["outcome"] == "stopped" and stopped["detail"]["ended"], stopped
    assert "Stopped on request" in stopped["detail"]["reason"] and "started" in stopped["output"], stopped
    # A check that had to be ended was killed mid-write, so its kept cache is
    # discarded. A detached child that survived would write the file again.
    time.sleep(1.0)
    assert not beat.exists(), "a stopped check kept its cache, or a detached child outlived the stop"
    assert set(scopes()) <= idle, scopes()
    assert check(env, sid, "stamp")["output"].strip() == "count 1", "a stopped check's cache was carried forward"

    # Losing the worker ends the check. The next request records that honestly.
    worker = start(env, sid, "long")
    deadline = time.monotonic() + 30
    while not beat.exists() or beat.stat().st_size < 5:
        assert time.monotonic() < deadline and worker.poll() is None, "the long check never restarted"
        time.sleep(0.05)
    worker.send_signal(signal.SIGKILL)
    worker.wait(timeout=10)
    time.sleep(0.3)
    assert settles(beat), "the check outlived its worker"
    assert set(scopes()) <= idle, scopes()
    lost = ask(env, action="results", space=sid)["records"][0]
    assert lost["name"] == "long" and lost["outcome"] == "interrupted" and lost["detail"]["ended"], lost
    assert "There is no result" in lost["detail"]["reason"] and lost["finished"] is not None, lost
    assert not beat.exists(), "an interrupted check's cache was carried forward"
    assert check(env, sid, "unit")["outcome"] == "passed", "the copy did not recover"
    ask(env, action="apply", space=sid, change=change)

    # The journal keeps every result in order. Removal takes it all.
    records = ask(env, action="results", space=sid)["records"]
    names = [r["name"] for r in reversed(records)]
    assert names[:5] == ["unit", "unit", "unit", "probe", "unit"] and names[-2:] == ["long", "unit"], names
    assert all(r["outcome"] != "running" for r in records)
    with sqlite3.connect(ledger) as db:
        assert db.execute("SELECT count(*) FROM checks WHERE settled=0").fetchone() == (0,)
        assert db.execute("PRAGMA user_version").fetchone() == (16,)
    assert git(source, "status", "--porcelain") == "", "the linked checkout changed"
    ask(env, action="close", space=sid, confirmed=True)
    assert not (data / "formation/workbench" / sid).exists()
    ask(env, action="unlink", project=project, confirmed=True)
    with sqlite3.connect(ledger) as db:
        assert db.execute("SELECT (SELECT count(*) FROM checks),(SELECT count(*) FROM runners)").fetchone() == (0, 0)
    assert set(scopes()) <= idle
    print(
        "Passed, failed, timed out, stopped, interrupted and refused checks were recorded. "
        "Memory, task, output and disk ceilings each ended the whole check. "
        "No network, host home, user namespace or stray file survived."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="formation-runner-") as tmp:
        try:
            test(Path(tmp))
        finally:
            # A failed assertion must not leave a check running. Losing its
            # worker ends it.
            for worker in STARTED:
                if worker.poll() is None:
                    worker.kill()
                    worker.wait()
            time.sleep(0.3)
