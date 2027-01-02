"""One live conversation with an agent that edits a private copy.

This script stands in for the owner. It makes a disposable profile and a small
synthetic project, asks a real client for a change, says more while it works,
comments on a line, goes back, and puts the result on a branch. One check takes
longer than two minutes, because a client could give up on a tool by then.

Only the client's sign-in is real. It is mounted at its usual place in a
private mount namespace, so it is used where it is and copied nowhere. It
spends included subscription usage. It never runs without --live, and it is not
part of any test suite.

Usage:
    python3 -B scripts/live_talk.py PACKAGE --live --client claude \
        --program /path/to/claude --model claude-haiku-5-5 --out DIRECTORY
"""

import argparse
import json
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

INSIDE = "FORMATION_LIVE_INSIDE"
CALC = '"""Small sums."""\n\n\ndef double(n):\n    return n + n\n'
UNIT = '''import sys
import unittest

sys.path.insert(0, "src")
from calc import double


class Sums(unittest.TestCase):
    def test_double(self):
        self.assertEqual(double(4), 8)


if __name__ == "__main__":
    unittest.main()
'''


def enter(home, options):
    """Run this script again where only the client's sign-in is the real one."""
    real = Path(os.environ.get("XDG_DATA_HOME") or Path.home() / ".local/share") / "formation" / options.client
    place = home / "data/formation" / options.client
    place.mkdir(parents=True, mode=0o700)
    for folder in (home, home / "data", home / "data/formation"):
        folder.chmod(0o700)
    if options.client == "claude":
        # The program is this trial's choice. The profile's own link stays.
        (place / "claude").symlink_to(Path(options.program).resolve())
        real, place = real / "config", place / "config"
        place.mkdir(mode=0o700)
    if real.is_symlink() or not real.is_dir():
        raise SystemExit(f"Sign in the managed {options.client} profile first.")
    keep = ("PATH", "LANG", "XDG_RUNTIME_DIR", "DBUS_SESSION_BUS_ADDRESS")
    env = {key: os.environ[key] for key in keep if key in os.environ} | {"HOME": str(home), INSIDE: str(home)}
    script = (
        'mount --bind "$1" "$2"; shift 2; '
        'exec setpriv --bounding-set=-all --inh-caps=-all --ambient-caps=-all -- "$@"'
    )
    command = ["unshare", "-Um", "--map-current-user", "--keep-caps", "bash", "--norc", "-ec", script, "bash"]
    return subprocess.run(
        [*command, str(real), str(place), sys.executable, "-B", *sys.argv], env=env, check=False
    ).returncode


def trial(home, options):
    worker = Path(options.package).resolve() / "bin/formation-local"
    env = {k: v for k, v in os.environ.items() if k != INSIDE} | {"XDG_DATA_HOME": str(home / "data")}
    began = time.monotonic()

    def begin(**action):
        run = subprocess.Popen(
            [worker, "--workbench"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env, text=True
        )
        run.stdin.write(json.dumps({"v": 1, "action": action}) + "\n")
        run.stdin.close()
        return run

    def end(run):
        last = None
        for line in run.stdout:
            last = json.loads(line)
            if last["event"] == "said":
                said = last["item"]["said"]
                print(f"{time.monotonic() - began:6.1f} s  {last['item'].get('fate', ''):8} {json.dumps(said)[:400]}", flush=True)
        run.wait()
        if last["event"] != "view":
            raise SystemExit(f"Refused: {last}")
        return last["view"]

    def ask(**action):
        return end(begin(**action))

    def git(*args):
        return subprocess.run(["git", "-C", str(source), *args], check=True, capture_output=True, text=True).stdout

    source = home / "projects/sums"
    (source / "src").mkdir(parents=True)
    (source / "tests").mkdir()
    (source / "src/calc.py").write_text(CALC)
    (source / "tests/test_calc.py").write_text(UNIT)
    git("init", "-q", "-b", "main")
    git("config", "user.name", "Trial")
    git("config", "user.email", "trial@example.invalid")
    git("add", "-A")
    git("commit", "-q", "-m", "First")
    ask(action="adopt", root=str(source))
    [project] = [p["project"] for p in ask(action="projects")["projects"]]
    found = ask(action="toolchain", programs=["python3", "sh", "env"])
    limits = {"seconds": 400, "memory_mib": 1024, "tasks": 64, "cpus": 1, "output_kib": 256, "disk_mib": 256}
    slow = f"import time; time.sleep({options.slow}); print('The slow check is done.')"
    checks = [
        {"name": "unit", "argv": ["python3", "-B", "-m", "unittest", "discover", "-s", "tests"], "limits": limits},
        {"name": "slow", "argv": ["python3", "-B", "-c", slow], "limits": limits},
    ]
    runner = {"schema": "formation.runner/1", "roots": found["roots"], "path": found["path"], "checks": checks}
    ask(action="save_runner", project=project, previous=0, runner=runner)

    advisor = {"client": options.client, "model": options.model}
    text = "Add a function triple(n) to src/calc.py with a test in tests/test_calc.py. Read both files first. Run the unit check when done."
    run = begin(action="talk_start", project=project, text=text, advisor=advisor)
    talk = None
    while run.poll() is None:
        [*talks] = ask(action="talks", project=project)["talks"]
        if talks:
            talk = talks[0]["id"]
            items = ask(action="talk", talk=talk)["talk"]["items"]
            if any(i["said"]["kind"] == "did" for i in items):
                print(f"{time.monotonic() - began:6.1f} s  The owner says more.", flush=True)
                ask(action="talk_say", talk=talk, text="Also add quadruple(n) the same way, with its test, before you finish.")
                break
        time.sleep(0.3)
    first = end(run)["talk"]
    patch = ask(action="talk_patch", talk=talk)["patch"]
    assert "def triple" in patch and "def quadruple" in patch, patch
    asked = [i for i in first["items"] if i["said"]["kind"] == "ask"]
    assert [i["fate"] for i in asked] == ["read", "read"], asked

    lines = (subprocess.run([worker, "--workbench"], input=json.dumps({"v": 1, "action": {"action": "read", "space": first["space"], "path": "src/calc.py"}}) + "\n", env=env, text=True, capture_output=True, check=True).stdout.splitlines())
    content = json.loads(lines[-1])["view"]["text"].splitlines()
    at = next(n for n, line in enumerate(content, 1) if "def triple" in line)
    remark = {"path": "src/calc.py", "line": at, "text": "Name this thrice, here and in the test."}
    second = ask(action="talk_say", talk=talk, text="Then run the check named slow too.", remarks=[remark], seen=first["head"])["talk"]
    patch = ask(action="talk_patch", talk=talk)["patch"]
    assert "def thrice" in patch and "def triple" not in patch, patch
    passed = {c["name"]: c.get("outcome") for c in second["checks"]}

    third = [i for i in second["items"] if i["said"]["kind"] == "ask"][-1]["seq"]
    back = ask(action="talk_rewind", talk=talk, item=third)["talk"]
    assert back["head"] == first["head"]
    last = ask(action="talk_say", talk=talk, text="In one sentence: which functions does src/calc.py have now? Change nothing.")["talk"]
    reply = [i["said"]["text"] for i in last["items"] if i["said"]["kind"] == "reply" and not i.get("undone")][-1]
    assert "triple" in reply and "thrice" not in reply, reply
    ask(action="talk_forward", talk=talk) if last.get("forward") else None
    final = ask(action="talk_check", talk=talk)["talk"]
    done = ask(action="talk_deliver", talk=talk, confirmed=True)["talk"]
    branch = done["delivered"]["branch"]
    assert branch in git("branch")
    out = Path(options.out)
    out.mkdir(parents=True, exist_ok=True)
    ends = [i["said"] for i in done["items"] if i["said"]["kind"] == "ended"]
    record = {
        "client": options.client,
        "turns": ends,
        "asked": [i for i in done["items"] if i["said"]["kind"] == "ask"],
        "checks_after_the_comment": passed,
        "checks_before_the_branch": final["checks"],
        "after_going_back": reply,
        "seconds": round(time.monotonic() - began),
    }
    (out / f"talk-{options.client}.json").write_text(json.dumps(record, indent=2) + "\n")
    (out / f"talk-{options.client}.patch").write_text(git("diff", "main", branch))
    print(json.dumps(record, indent=2))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("package")
    parser.add_argument("--live", action="store_true", required=True)
    parser.add_argument("--client", choices=["claude", "codex"], required=True)
    parser.add_argument("--program", default="", help="The Claude Code program to use")
    parser.add_argument("--model", default="")
    parser.add_argument("--slow", type=int, default=150, help="Seconds the slow check takes")
    parser.add_argument("--out", required=True)
    options = parser.parse_args()
    if options.client == "claude" and not options.program:
        parser.error("--program names the Claude Code program")
    if INSIDE in os.environ:
        return trial(Path(os.environ[INSIDE]), options)
    options.out = str(Path(options.out).resolve())
    with tempfile.TemporaryDirectory() as home:
        return enter(Path(home), options)


if __name__ == "__main__":
    sys.exit(main())
