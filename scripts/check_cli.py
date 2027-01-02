"""Follow the getting started guide with the formation command, over SSH.

Every client is a synthetic script. No model, account or network is used. The
guide is typed into a shell behind a real SSH connection to a private server
that this check starts for itself. It listens on no port, accepts one key made
here and only ever starts a shell in the disposable home. The rest covers JSON
output, what is refused, work that outlives its terminal, a delivered branch
that is taken back, shifts, the queue, completions and the manual page.
"""

import difflib
import json
import os
import pty
import re
import select
import shlex
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import tomllib
from pathlib import Path

import check_cycle as cyc
import check_revise as revise
import check_shift as shift
from check_cycle import CALC, GOOD, ROOT, git, wait_for
from check_live import CLIENT
from check_parts import BOTH

PACKAGE = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "result").resolve()
BIN = PACKAGE / "bin"
FORMATION = str(BIN / "formation")
TRIPLE = "calc.triple(n) returns 3 * n."

# The server side of a terminal. When the connection ends, the terminal hangs
# up, as it does with a login shell. This check may run where a server cannot
# give a terminal to a client itself.
TERMINAL = """import os, pty, select, sys
os.chdir(os.environ["HOME"])
pid, master = pty.fork()
if pid == 0:
    os.execvp(sys.argv[1], sys.argv[1:])
while True:
    ready, _, _ = select.select([0, master], [], [])
    try:
        if master in ready:
            data = os.read(master, 65536)
            if not data:
                break
            os.write(1, data)
        if 0 in ready:
            data = os.read(0, 65536)
            if not data:
                break
            os.write(master, data)
    except OSError:
        break
"""


class Shell:
    """A shell somebody types into, through a pair of pipes or a terminal."""

    def __init__(self, argv, env):
        self.child = subprocess.Popen(argv, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, env=env)
        self.text = ""
        cyc.STARTED.append(self.child)

    def type(self, line):
        self.child.stdin.write(line.encode())
        self.child.stdin.flush()

    def until(self, needle, seconds=90):
        """What was shown up to and with some text."""
        deadline = time.monotonic() + seconds
        out = self.child.stdout.fileno()
        while needle not in self.text:
            left = deadline - time.monotonic()
            ready = left > 0 and select.select([out], [], [], left)[0]
            data = os.read(out, 65536) if ready else b""
            assert data, (f"{needle!r} was not shown", self.text[-3000:])
            self.text += re.sub(r"\x1b\[[0-9;?]*[a-zA-Z]", "", data.decode(errors="replace")).replace("\r\n", "\n")
        before, self.text = self.text.split(needle, 1)
        return before + needle

    def run(self, command, *answers, code=0, seconds=90):
        """Type a command, answer what it asks and read its exit status."""
        # The quotes keep what is typed apart from what is printed.
        self.type(command + '; echo "status"=$?.\n')
        shown = ""
        for question, answer in answers:
            shown += self.until(question, seconds)
            self.type(answer + "\n")
        shown += self.until("status=", seconds)
        got = self.until(".\n", 10)
        assert got == f"{code}.\n", (command, got, shown)
        return shown

    def cut(self):
        self.child.kill()
        self.child.wait()


def server(home, inside):
    """An SSH server for one connection, over a pipe instead of a port."""
    ssh = Path(shutil.which("ssh")).resolve()
    sshd = next(p for p in (ssh.with_name("sshd"), Path(shutil.which("sshd") or "/missing")) if p.exists())
    keys = home / "ssh"
    keys.mkdir(mode=0o700)
    for name in ("host", "key"):
        subprocess.run([ssh.with_name("ssh-keygen"), "-q", "-t", "ed25519", "-N", "", "-f", keys / name], check=True)
    (keys / "terminal.py").write_text(TERMINAL)
    shell = ["env", "-i", *(f"{k}={v}" for k, v in inside.items()), sys.executable, "-B", str(keys / "terminal.py"), "bash", "--norc", "--noprofile"]
    (keys / "server").write_text(
        f"HostKey {keys}/host\nAuthorizedKeysFile {keys}/key.pub\nStrictModes no\nUsePAM no\nPidFile none\n"
        "PasswordAuthentication no\nKbdInteractiveAuthentication no\nDisableForwarding yes\n"
        f"ForceCommand {shlex.join(shell)}\n"
    )
    user = subprocess.run(["id", "-un"], capture_output=True, text=True, check=True).stdout.strip()
    return [
        str(ssh), "-T", "-F", "none", "-i", str(keys / "key"),
        "-o", "IdentitiesOnly=yes", "-o", "IdentityAgent=none", "-o", "BatchMode=yes",
        "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=/dev/null", "-o", "LogLevel=ERROR",
        "-o", f"ProxyCommand={sshd} -i -f {keys}/server", f"{user}@formation-check",
    ]  # fmt: skip


def locks_agree():
    """The command adds no library that the worker's notices do not cover."""

    def packages(path):
        found = tomllib.loads((ROOT / path).read_text())["package"]
        return {(p["name"], p["version"], p["checksum"]) for p in found if "source" in p}

    extra = packages("cli/Cargo.lock") - packages("local/Cargo.lock")
    assert not extra, extra


def synthetic():
    """A client that signs in and answers by what it is asked."""
    fake = CLIENT.replace("#!/usr/bin/env python3", f"#!{sys.executable}")
    name = """    import re
    ask=json.loads(asked[-1].split("REQUEST\\n")[1])
    piece=re.search(r"calc\\.(\\w+)\\(",ask["goal"].split("\\n")[0])
    later="Done already" in ask["goal"] or "Tried and left out" in ask["goal"]
    file=root/("answer-%s-%s"%(ask["ask"],piece[1] if piece else "again" if later else "whole"))
"""
    for old, new in [
        ("def record(prompt):\n", "asked=[]\ndef record(prompt):\n    asked.append(prompt)\n    with (root/'models').open('a') as f:print(flag('--model') if '--model' in a else '',file=f)\n"),
        ('    file=root/"synthesis"\n', name),
        ('    if "--model" in a:assert flag("--model")=="claude-example"\n', ""),
        ('message={"model":"claude-example"}', 'message={"model":flag("--model") if "--model" in a else "claude-example"}'),
        (
            '    if a==["auth","status","--json"]:\n',
            '    if a==["auth","login","--claudeai"]:\n'
            '        input("Open the address on any device and paste the code here: ")\n'
            '        (root/"config/.credentials.json").write_text("{}")\n'
            '        sys.exit()\n'
            '    if a==["auth","status","--text"]:\n        print("Signed in.");sys.exit()\n'
            '    if a==["auth","status","--json"]:\n',
        ),
    ]:
        assert fake.count(old) == 1, old
        fake = fake.replace(old, new)
    return fake


def test(home):
    locks_agree()
    profile = home / "data/formation"
    fake = synthetic()
    tools = home / "bin"
    tools.mkdir()
    (tools / "claude").write_text(fake)
    (tools / "claude").chmod(0o700)
    room = home / "room"
    (room / "proc/pressure").mkdir(parents=True)
    (room / "proc/meminfo").write_text("MemTotal: 64000000 kB\nMemAvailable: 32000000 kB\n")
    (room / "proc/loadavg").write_text("0.10 0.10 0.10 1/100 1\n")
    (room / "proc/pressure/memory").write_text("some avg10=0.00 avg60=0.00 avg300=0.00 total=0\n")
    outside = [p for p in os.environ["PATH"].split(":") if p.startswith("/")]
    env = {
        "HOME": str(home),
        "XDG_DATA_HOME": str(home / "data"),
        "LANG": "C.UTF-8",
        "TERM": "xterm",
        "PATH": ":".join([str(BIN), str(tools), str(ROOT / "result-tools/bin"), *outside]),
        "FORMATION_SYNTHETIC_ROOM": str(room),
        "PS1": "$ ",
        "HISTFILE": "/dev/null",
        "GIT_CONFIG_GLOBAL": "/dev/null",
    }
    source = home / "projects/calculator"
    (source / "src").mkdir(parents=True)
    (source / "tests").mkdir()
    (source / "src/calc.py").write_text(CALC)
    (source / "tests/test_calc.py").write_text(cyc.UNIT)
    git(source, "init", "-q", "-b", "main")
    git(source, "add", "-A")
    git(source, "commit", "-q", "-m", "First")
    first = git(source, "rev-parse", "HEAD").strip()
    scopes = cyc.scopes()

    def formation(*args, code=0, folder=source, text=None, **more):
        """One command with nobody to ask."""
        run = subprocess.run(
            [FORMATION, *args], env={**env, **more}, cwd=folder, input=text,
            stdin=subprocess.DEVNULL if text is None else None, capture_output=True, text=True, timeout=240, check=False,
        )  # fmt: skip
        assert run.returncode == code, (args, run.returncode, run.stdout[-3000:], run.stderr)
        assert "\x1b" not in run.stdout + run.stderr, args
        return run.stdout if code in (0, 3, 4, 5) else run.stderr or run.stdout

    def views(*args, **more):
        """The same with --json: every line is an event, and the last answers."""
        lines = [json.loads(line) for line in formation(*args, "--json", **more).splitlines()]
        assert lines and all("event" in line for line in lines), lines
        return lines

    def last(*args, **more):
        event = views(*args, **more)[-1]
        assert event["event"] == "view" and event["v"] == 1 and event["say"], event
        view = event["view"]
        return view.get("run", view) if view["kind"] == "run" else view

    def sent():
        path = profile / "claude/requests"
        return len(path.read_text().splitlines()) if path.exists() else 0

    def answers(**changed):
        # Setup allows the check that Formation itself suggests, by that name.
        for key, answer in {**shift.ANSWERS, **{k.replace("_", "-"): v for k, v in changed.items()}}.items():
            (profile / f"claude/answer-{key}").write_text(json.dumps(answer).replace('"unit"', '"python-tests"'))

    # ---- Words for a shell never create a library.
    assert formation("--words", "projects") == "" == formation("--words", "runs")
    assert not (home / "data").exists()
    assert "No project is linked yet" in formation("improve", TRIPLE, code=1)

    # ---- The guide, typed into a shell at the other end of an SSH connection.
    connect = server(home, env)
    shell = Shell(connect, env)
    shell.run("cd projects/calculator")
    shown = shell.run("formation")
    assert "formation setup" in shown and "Connect a subscription client" in shown, shown
    shown = shell.run(
        "formation setup",
        ("Which one? [1]", "1"),
        ("paste the code here:", "synthetic"),
        ("Link " + str(source), "y"),
        ("Allow these checks?", "y"),
    )
    assert "Describe one improvement with" in shown, shown
    answers()
    shown = shell.run(f"formation improve '{TRIPLE}'", ("Start? [y/N]", "n"), code=1)
    for part in ("claude-sonnet-5-6 answers", "claude-haiku-5-5 reviews", "up to", "sends project text", "Nothing was done."):
        assert part in shown, (part, shown)
    assert sent() == 0
    shown = shell.run(f"formation improve --answers auto '{TRIPLE}'", ("Start? [y/N]", "n"), code=1)
    for part in ("Formation picks who answers", "picks another model to review", "your signed-in subscriptions"):
        assert part in " ".join(shown.split()), (part, shown)
    assert sent() == 0
    shown = shell.run(f"formation improve '{TRIPLE}'", ("Start? [y/N]", "y"))
    run = re.search(r"Run ([0-9a-f]{8})\. It goes on if you leave", shown)[1]
    assert "failed before and passed after" in shown and f"formation deliver {run}" in shown, shown
    assert sent() == 4 and (profile / "claude/models").read_text().split() == ["claude-sonnet-5-6"] * 3 + ["claude-haiku-5-5"]
    assert f"✓ {run}  verified" in shell.run("formation status")
    shown = shell.run(f"formation show {run[:5]}")
    for part in ("What success means", "accepted change 1", "3 requests", "src/calc.py"):
        assert part in shown, (part, shown)
    assert "+def triple(n):" in shell.run("formation show --patch | cat")
    shown = shell.run("formation deliver", ("[y/N]", "y"))
    branch = re.search(r"git merge (\S+)", shown)[1]
    assert git(source, "show", f"{branch}:src/calc.py") == GOOD and git(source, "rev-parse", "main").strip() == first
    shown = shell.run("formation undo", (f"Remove branch {branch}", "y"))
    assert "The verified change is kept" in shown and git(source, "branch", "--list", branch) == "", shown
    shell.run("formation deliver --branch triple --yes")
    shell.run("git merge -q triple")
    assert (source / "src/calc.py").read_text() == GOOD

    # ---- A branch is only taken back while it is as Formation left it.
    whole = last("status", run)["id"]
    assert last("status", whole)["delivered"]["branch"] == "triple"
    tip = git(source, "rev-parse", "triple").strip()
    assert "Add --yes to confirm" in formation("undo", run, code=2)
    git(source, "switch", "-q", "triple")
    assert "A worktree is on that branch" in formation("undo", run, "--yes", code=1)
    git(source, "switch", "-q", "main")
    git(source, "worktree", "add", "-q", str(home / "side"), "triple")
    assert "A worktree is on that branch" in formation("undo", run, "--yes", code=1)
    git(source, "worktree", "remove", str(home / "side"))
    git(source, "branch", "-f", "triple", first)
    assert "has moved" in formation("undo", run, "--yes", code=1)
    assert git(source, "rev-parse", "triple").strip() == first
    git(source, "branch", "-f", "triple", tip)
    git(source, "pack-refs", "--all")
    # The sandbox does not let Git rewrite a packed branch, so it is refused in full.
    assert "git branch -D" in formation("undo", run, "--yes", code=1)
    assert git(source, "rev-parse", "triple").strip() == tip and last("status", run)["delivered"]
    git(source, "branch", "-D", "triple")
    assert "already gone" in formation("undo", run, "--yes")
    assert "delivered" not in last("status", run)
    assert "not on a branch" in formation("undo", run, "--yes", code=1)
    assert git(source, "rev-parse", "main").strip() == tip and git(source, "status", "--porcelain") == ""
    # Start again from the first commit.
    git(source, "reset", "-q", "--hard", first)

    # ---- Work outlives its terminal: an interrupt, then a lost connection.
    hold = profile / "claude/hold"
    before = sent()
    hold.touch()
    shell.type(f"formation improve --yes '{TRIPLE}'\n")
    run = re.search(r"Run ([0-9a-f]{8})\.", shell.until("if you leave"))[1]
    wait_for(lambda: sent() == before + 1, "the first request")
    shell.type("\x03")
    shell.run("true")
    hold.unlink()
    shown = shell.run("formation status --follow")
    assert f"formation deliver {run}" in shown and sent() == before + 4, shown
    before = sent()
    hold.touch()
    shell.type(f"formation improve --yes '{TRIPLE}'\n")
    lost = re.search(r"Run ([0-9a-f]{8})\.", shell.until("if you leave"))[1]
    wait_for(lambda: sent() == before + 1, "the first request")
    shell.cut()
    hold.unlink()
    assert last("status", lost, "--follow")["state"] == "verified" and sent() == before + 4

    # ---- Stop waits for the end. What was in flight is never sent again
    # unless its owner says so.
    before = sent()
    hold.touch()
    worker = subprocess.Popen([FORMATION, "improve", "--yes", "--json", TRIPLE], env=env, cwd=source, stdout=subprocess.PIPE, text=True)
    cyc.STARTED.append(worker)
    wait_for(lambda: sent() == before + 1, "the first request")
    stopped = last("stop")
    assert stopped["state"] in ("stopped", "waiting") and not stopped["active"], stopped
    lines = [json.loads(line) for line in worker.communicate(timeout=60)[0].splitlines()]
    assert worker.returncode in (1, 3, 5) and lines[-1]["event"] in ("view", "error"), (worker.returncode, lines[-1])
    hold.unlink()
    if stopped.get("unconfirmed"):
        assert "--ask-again" in formation("resume", "--yes", code=1) and sent() == before + 1
    finished = last("resume", "--yes", "--ask-again")
    assert finished["state"] == "verified", finished

    # ---- Changes to a finished result, with recorded replies and then asked.
    assert f"formation revise --run {finished['id'][:8]}" in formation("status", finished["id"])
    tests = [cyc.write("tests/test_strict.py", revise.STRICT_TEST)]
    asked = {"answer": "criteria", "criteria": cyc.criteria([("python-tests", "fails")], tests=tests)}
    (home / "replies.json").write_text(json.dumps(revise.replies(asked, cyc.change(revise.STRICT, "Refuse fractions"))))
    before = sent()
    newer = last("revise", "--script", str(home / "replies.json"), "--deny", "docs", revise.NOTE)
    assert newer["state"] == "verified" and newer["revises"]["run"] == finished["id"] and newer["policy"]["deny"] == ["docs"], newer
    assert sent() == before and last("status", finished["id"]) == finished
    shown = formation("show")
    assert f"Changes run {finished['id'][:8]}" in shown and TRIPLE in shown and revise.NOTE in shown, shown
    assert "Nothing was done" in formation("revise", "--run", finished["id"][:8], revise.NOTE, code=2) and sent() == before
    assert "Say what should be different" in formation("revise", code=2)

    # ---- The project moves on, and the result follows without a request.
    assert "still at the commit" in formation("refresh", newer["id"], code=1)
    was = cyc.git(source, "rev-parse", "HEAD").strip()
    (source / "moved.md").write_text("Moved on.\n")
    cyc.git(source, "add", "-A")
    cyc.git(source, "commit", "-q", "-m", "Move on")
    assert f"formation refresh {newer['id'][:8]}" in formation("show", newer["id"])
    moved = last("refresh", newer["id"])
    assert moved["state"] == "verified" and moved["revises"] | {"goals": [], "summary": ""} == {
        "run": newer["id"], "goals": [], "summary": "", "how": "move",
    }, moved["revises"]
    assert sent() == before and f"Brings run {newer['id'][:8]} up to date" in formation("show")
    assert "--script needs --redo" in formation("refresh", "--script", str(home / "replies.json"), code=2)
    # All of them at once: the other finished runs of this check come along,
    # and the one this one came from is left out.
    names = lambda: set(formation("--words", "runs").split())
    known = names()
    said = formation("refresh", "--all")
    others = len(names() - known)
    assert others and f"Brought {others} of {others} finished result" in said and "you." not in said.splitlines()[-1], said
    assert newer["id"][:8] not in said, said
    assert "No finished result has to be brought up to date." in formation("refresh", "--all")
    last("remove", moved["id"], "--yes")
    (source / "src/calc.py").write_text(CALC + "\n\ndef half(n):\n    return n / 2\n")
    cyc.git(source, "commit", "-q", "-a", "-m", "Halve")
    said = views("refresh", "--all", code=3)[-1]
    assert said["say"].startswith("Brought 0 of ") and {r["became"] for r in said["view"]["results"]} == {"left"}, said
    [left] = [r for r in said["view"]["results"] if r["run"] == newer["id"]]
    assert "the same place in src/calc.py" in left["why"] and "new" not in left, left
    assert left["why"] in formation("refresh", "--all", code=3)
    cyc.git(source, "reset", "-q", "--hard", "HEAD~1")
    assert "Brought 1 of 1 finished result up to date." in formation("refresh", "--all")
    for name in names() - known:
        last("remove", name, "--yes")
    cyc.git(source, "reset", "-q", "--hard", was)
    last("remove", newer["id"], "--yes")

    # ---- Nobody to ask means nothing is done.
    before = sent()
    for refused in (["improve", TRIPLE], ["revise", TRIPLE], ["shift"], ["deliver"], ["remove", lost], ["unlink"]):
        assert "Nothing was done. Add --yes" in formation(*refused, code=2)
        assert "Nothing was done" in views(*refused, code=2)[-1]["message"]
    for needle, code, *wrong in [
        ("no command", 2, "imrpove"),
        ("--sideways", 2, "status", "--sideways"),
        ("cannot review its own", 2, "improve", TRIPLE, "--answers", "claude:claude-example", "--reviews", "claude:claude-example"),
        ("Name the model too", 2, "improve", TRIPLE, "--answers", "openai-api"),
        ("second opinion", 2, "shift", "--alone", "--reviews", "none"),
        ("at least 4", 2, "status", "abc"),
        ("No run starts with", 1, "status", "00000000"),
        ("Name the run", 2, "remove"),
        ("No linked project is called nothing", 1, "improve", TRIPLE, "--project", "nothing"),
        ("not linked", 1, "improve", TRIPLE),
    ]:
        folder = source
        if needle == "not linked":
            folder = home / "projects/other"
            folder.mkdir()
            git(folder, "init", "-q")
        assert needle in formation(*wrong, code=code, folder=folder), wrong
    assert sent() == before

    # ---- Let Formation find the work, read its list, change it and start.
    split = last("shift", "--yes", "--most", "4", code=3)
    assert split["ask"]["ask"] == "approve", split["ask"]
    shown = formation("parts")
    assert "1  calc.triple(n)" in shown and "--start" in shown, shown
    made = last("parts", "--yes", "--file", "-", text=f"{TRIPLE}\n{shift.IDEAS['quadruple'][0]}\n")
    assert made["state"] == "verified" and [p["done"] for p in made["parts"]] == [True, True], made
    assert "calc.quadruple" in formation("show", "--part", "2", "--patch") or "quadruple" in formation("show", "--part", "2", "--patch")
    assert "Leave one out" in formation("status", made["id"])
    # ---- Leave one out, deliver the rest and take it back.
    assert "no improvement 7" in formation("leave-out", "7", "--yes", code=1)
    kept = last("leave-out", "2", "--yes")
    assert [p["done"] for p in kept["parts"]] == [True, False], kept
    there = last("deliver", "--yes")["delivered"]["branch"]
    assert git(source, "show", f"{there}:src/calc.py") == GOOD
    last("undo", "--yes")
    assert git(source, "branch", "--list", there) == ""

    # ---- A goal in parts waits for its owner before any part starts.
    answers(split_whole={"answer": "split", "parts": [TRIPLE, shift.IDEAS["quadruple"][0]]}, review_whole=shift.ACCEPT)
    split = last("improve", "--yes", "--split", "2", "Give the calculator triple and quadruple functions.", code=3)
    assert split["ask"]["parts"] == [TRIPLE, shift.IDEAS["quadruple"][0]], split["ask"]
    assert "waits for you to read" in views("resume", "--yes", code=3)[-1]["message"]
    made = last("parts", "--start", "--yes")
    assert made["state"] == "verified" and [p["done"] for p in made["parts"]] == [True, True], made

    # ---- The queue: add, follow and repeat.
    assert "formation queue start" in formation("improve", "--queue", TRIPLE)
    assert "1  Queued" in formation("queue")
    shown = formation("queue", "start", "--follow", "--yes")
    assert "Verified" in shown, shown
    view = last("shift", "--alone", "--every", "day", "--at", "01:30", "--yes")
    assert view["repeats"][0]["every"] == {"days": 1, "at": 90}, view["repeats"]
    number = str(view["repeats"][0]["id"])
    assert last("queue", "end-repeat", number)["repeats"] == []
    for item in last("queue")["items"]:
        last("queue", "remove", str(item["id"]))

    # ---- A set time: read and confirmed once, kept by a worker that waits,
    # and taken back. Nothing is asked before it.
    before = sent()
    soon = time.strftime("%H:%M", time.localtime(time.time() + 3 * 3600))
    assert "Name a time such as" in formation("improve", "--start", "25:00", "--yes", TRIPLE, code=2)
    assert "Nothing was done. Add --yes" in formation("improve", "--start", soon, TRIPLE, code=2)
    assert "Use --at with --every" in formation("shift", "--alone", "--every", "day", "--start", soon, "--yes", code=2)
    assert last("queue")["items"] == []
    shown = formation("improve", "--start", soon, "--yes", TRIPLE)
    assert "It waits for that time" in shown and "formation queue background on" in shown, shown
    wait_for(lambda: last("queue")["working"], "a worker that waits for the time")
    [item] = last("queue")["items"]
    assert soon in item["due"]["say"] and f"It starts by itself at {item['due']['say']}." in formation("queue"), item
    number = str(item["id"])
    assert "due" not in last("queue", "start-at", number, "off")["items"][0]
    wait_for(lambda: not last("queue")["working"], "the worker to end with nothing to wait for", 90)
    assert "Nothing was done. Add --yes" in formation("queue", "start-at", number, "tomorrow", soon, code=2)
    assert "due" in last("queue", "start-at", number, "tomorrow", soon, "--yes")["items"][0]
    last("queue", "stop", "--yes")
    assert "due" not in last("queue")["items"][0] and sent() == before
    wait_for(lambda: not last("queue")["working"], "the worker to stop")
    last("queue", "remove", number)

    # ---- Earlier runs by what is remembered of them, and what they used.
    hits = last("find", "TRIPLE", "calc.py")["hits"]
    assert whole[:8] in {h["run"]["id"][:8] for h in hits} or hits, hits
    assert "No run" in formation("find", "nowhere", "to", "be", "found") or not last("find", "nowhere")["hits"]
    assert "Say what to look for" in formation("find", code=2)
    rows = last("usage", "--days", "7")["rows"]
    assert sum(r["requests"] for r in rows) > 0 and "By day" in formation("usage"), rows
    assert "claude-sonnet-5-6" in formation("usage")

    # ---- Cleaning up lists, asks and then removes. A rule needs a yes too.
    assert last("clean")["hits"] == [] and not last("clean").get("removed")
    assert "Nothing was done. Add --yes" in formation("clean", "20", "--always", code=2)
    assert last("queue")["policy"].get("clean", 0) == 0
    formation("clean", "20", "--always", "--yes")
    assert last("queue")["policy"]["clean"] == 20 and "20 days" in formation("health")
    assert "by itself any more" in formation("clean", "off") and last("queue")["policy"].get("clean", 0) == 0

    # ---- One report says whether it can be left alone, and changes nothing.
    report = views("health")[-1]["view"]
    assert report["well"] and "Saved work" in formation("health"), report
    assert "Nothing was done. Add --yes" in formation("health", "--repair", code=2)
    assert "nothing to repair" in formation("health", "--repair", "--yes", code=1)

    # ---- Completion and the manual page.
    runs = formation("--words", "runs").split()
    assert lost in runs and formation("--words", "projects") == "calculator\n"
    script = 'source <(formation completion bash); COMP_WORDS=("$@"); COMP_CWORD=$(($#-1)); _formation; echo "${COMPREPLY[*]}"'

    def complete(*words):
        done = subprocess.run(["bash", "--norc", "-c", script, "bash", *words], env=env, cwd=source, capture_output=True, text=True, check=True)
        assert not done.stderr, done.stderr
        return done.stdout.split()

    assert complete("formation", "st") == ["status", "stop"]
    assert complete("formation", "improve", "--re") == ["--reviews", "--requests"]
    assert complete("formation", "improve", "--answers", "co") == ["codex"]
    assert complete("formation", "show", lost[:3]) == [r for r in runs if r.startswith(lost[:3])]
    for program, check in [("zsh", ["-n"]), ("fish", ["--no-execute"])]:
        if shutil.which(program):
            made = home / f"completion.{program}"
            made.write_text(formation("completion", program))
            subprocess.run([program, *check, str(made)], check=True)
    if (page := PACKAGE / "share/man/man1/formation.1.gz").exists():
        import gzip

        text = gzip.decompress(page.read_bytes()).decode()
        assert text == formation("man"), list(difflib.unified_diff(text.splitlines(), formation("man").splitlines()))[:10]
        for place in ("bash-completion/completions/formation", "zsh/site-functions/_formation", "fish/vendor_completions.d/formation.fish"):
            assert (PACKAGE / "share" / place).stat().st_size > 1000, place

    # ---- Removing asks first, and the repository was only given branches.
    formation("remove", lost, "--yes")
    formation("status", lost, code=1)
    assert lost not in formation("--words", "runs").split()
    assert git(source, "status", "--porcelain") == "" and git(source, "rev-parse", "HEAD").strip() == first
    deadline = time.monotonic() + 5
    while cyc.scopes() - scopes and time.monotonic() < deadline:
        time.sleep(0.1)
    assert cyc.scopes() <= scopes, "a check scope was left behind"
    print(
        "The guide passed from setup to a merged branch in a shell over SSH. Its terminal came from this check. "
        "Work went on after Ctrl+C and after a lost connection. Stop, resume, undo, parts, leaving out, the queue, "
        "a set time, a search, use, a clean-up, JSON output, completions and the manual page passed. Synthetic clients only."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="formation-cli-", ignore_cleanup_errors=True) as tmp:
        try:
            test(Path(tmp))
        finally:
            for left in cyc.STARTED:
                if left.poll() is None:
                    left.kill()
