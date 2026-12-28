"""Use another computer with the formation command.

The other computer is the throwaway SSH server of check_remote, with a home and
a synthetic client of its own. The key is only in an SSH agent that this check
starts. No model, account or outside network is used. It covers what the
command adds: how a key is confirmed, what is asked before anything is sent,
a run that a client there answers, a stop that is not confirmed, a run taken
back, and queued work.
"""

import json
import os
import signal
import subprocess
import sys
import tempfile
from pathlib import Path

import check_cycle as cyc
import check_shift as shift
from check_cli import BIN, FORMATION, TERMINAL, TRIPLE, Shell, synthetic
from check_cycle import CALC, GOOD, ROOT, git, wait_for
from check_remote import KEYGEN, NAME, Tower, descendants

AGENT = Path(KEYGEN).with_name("ssh-agent")
WHO = ["--answers", "claude:claude-sonnet-5-6", "--reviews", "claude:claude-haiku-5-5"]


def test(home, tower):
    sock = home / "agent"
    agent = subprocess.Popen([AGENT, "-D", "-a", str(sock)], stdout=subprocess.DEVNULL)
    cyc.STARTED.append(agent)
    wait_for(sock.exists, "the SSH agent")
    held = {"SSH_AUTH_SOCK": str(sock)}
    subprocess.run([AGENT.with_name("ssh-add"), "-q", str(tower.etc / "owner")], env=held, check=True)
    outside = [p for p in os.environ["PATH"].split(":") if p.startswith("/")]
    env = {
        "HOME": str(home),
        "XDG_DATA_HOME": str(home / "data"),
        "LANG": "C.UTF-8",
        "TERM": "xterm",
        "PATH": ":".join([str(BIN), str(ROOT / "result-tools/bin"), *outside]),
        "PS1": "$ ",
        "HISTFILE": "/dev/null",
        "GIT_CONFIG_GLOBAL": "/dev/null",
        **held,
    }
    source = home / "projects/calculator"
    (source / "src").mkdir(parents=True)
    (source / "tests").mkdir()
    (source / "src/calc.py").write_text(CALC)
    (source / "tests/test_calc.py").write_text(cyc.UNIT)
    git(source, "init", "-q", "-b", "main")
    git(source, "add", "-A")
    git(source, "commit", "-q", "-m", "First")

    def formation(*args, code=0, **more):
        run = subprocess.run(
            [FORMATION, *args], env={**env, **more}, cwd=source, stdin=subprocess.DEVNULL,
            capture_output=True, text=True, timeout=240, check=False,
        )  # fmt: skip
        assert run.returncode == code, (args, run.returncode, run.stdout[-3000:], run.stderr)
        return " ".join((run.stdout + run.stderr).split())

    def last(*args, code=0):
        run = subprocess.run([FORMATION, *args, "--json"], env=env, cwd=source, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=240, check=False)
        assert run.returncode == code, (args, run.returncode, run.stdout[-3000:], run.stderr)
        event = json.loads(run.stdout.splitlines()[-1])
        assert event["event"] == "view", event
        return event["view"].get("run", event["view"]) if event["view"]["kind"] == "run" else event["view"]

    # ---- A computer is named, and only a compared key is confirmed.
    formation("link", "--yes")
    formation("checks", "--suggest", "--yes")
    assert formation("--words", "computers") == ""
    assert "formation help computer" in formation("computer")
    assert "No other computer is set up" in formation("computer", "use", NAME, code=1)
    tower.up()
    user = tower.reach()["user"]
    where = ["--at", f"{user}@127.0.0.1:{tower.port}", "--program", str(tower.program)]
    assert "Add --at" in formation("computer", "add", NAME, code=2)
    assert "Add --program" in formation("computer", "add", NAME, *where[:2], code=2)
    for only_yes in ([], ["--yes"]):
        assert "--fingerprint" in (shown := formation("computer", "add", NAME, *where, *only_yes, code=2)) and tower.print() in shown, shown
    assert "not the fingerprint you gave" in formation("computer", "add", NAME, *where, "--fingerprint", "SHA256:other", "--yes", code=1)
    assert "Its key is not confirmed" in formation("computer")
    assert "confirm the key" in formation("computer", "look", NAME, code=1)
    assert not (tower.home / "data").exists(), "something ran there before the key was confirmed"
    shell = Shell([sys.executable, "-B", "-c", TERMINAL, "bash", "--norc", "--noprofile"], env)
    shell.run(f"cd '{source}'")
    add = f"formation computer add {NAME} {' '.join(where)}"
    shell.run(add, ("same text? [y/N]", "n"), code=1)
    assert "Its key is not confirmed" in formation("computer")
    shown = shell.run(add, ("same text? [y/N]", "y"))
    assert tower.print() in shown and f"formation computer use {NAME}" in shown, shown

    # ---- What it is used for is asked first, and shown afterwards.
    assert "can hold a check" in formation("computer", "look", NAME)
    # The key is only in the agent, so without it nothing there answers.
    assert "sign-in" in formation("computer", "look", NAME, code=1, SSH_AUTH_SOCK="")
    for asks in (["computer", "prepare", NAME], ["computer", "use", NAME], ["computer", "remove", NAME]):
        assert "Nothing was done. Add --yes" in formation(*asks, code=2)
    formation("computer", "prepare", NAME, "--yes")
    assert f"run on {NAME} from now on" in formation("computer", "use", NAME, "--yes")
    assert f"They run on {NAME}." in formation("checks")
    assert "The checks of calculator run there." in formation("computer")
    assert "still has a project" in formation("computer", "remove", NAME, "--yes", code=1)
    assert "run on this computer" in formation("computer", "use", "here")
    assert "They run on" not in formation("checks")
    assert formation("--words", "computers") == NAME

    # ---- Nobody is signed in here. The client signed in there answers.
    profile = tower.home / "data/formation"
    (profile / "claude/config").mkdir(parents=True, mode=0o700)
    for folder in (profile, profile / "claude"):
        folder.chmod(0o700)
    client = tower.home / "claude"
    client.write_text(synthetic())
    client.chmod(0o700)
    (profile / "claude/claude").symlink_to(client)
    (profile / "claude/config/.credentials.json").write_text("{}")
    for key, answer in shift.ANSWERS.items():
        (profile / f"claude/answer-{key}").write_text(json.dumps(answer).replace('"unit"', '"python-tests"'))

    def sent():
        path = profile / "claude/requests"
        return len(path.read_text().splitlines()) if path.exists() else 0

    def waiting():
        """A run whose first request could not leave this computer."""
        formation("improve", TRIPLE, *WHO, "--yes", code=3)
        return last("show")["bundle"]["run"]

    run = waiting()
    assert sent() == 0
    shown = formation("send", NAME, code=2)
    for part in ("No sign-in or key is sent", f"a subscription signed in on {NAME}", "Nothing was done"):
        assert part in shown, (part, shown)
    assert "API accounts answer only" in formation("send", NAME, run, "--answers", "openai-api:gpt-6-luna", "--yes", code=1)
    assert "away" not in last("status", run)
    shown = formation("send", NAME, run, *WHO, "--yes")
    assert sent() == 4 and f"formation deliver {run[:8]}" in shown, (sent(), shown)
    assert f"ran on {NAME}, and are that computer's word" in formation("show", run)
    there = last("deliver", run, "--yes")["delivered"]["branch"]
    assert git(source, "show", f"{there}:src/calc.py") == GOOD

    # ---- Without a connection a stop is not claimed. Following settles it.
    hold = profile / "claude/hold"

    def away(run, *more):
        """Send it and leave it there at its first request."""
        before = sent()
        hold.touch()
        sender = subprocess.Popen([FORMATION, "send", NAME, run, *WHO, "--yes", *more], env=env, cwd=source, stdout=subprocess.PIPE, text=True)
        cyc.STARTED.append(sender)
        wait_for(lambda: sent() == before + 1, "the request there", 90)
        for pid in [*descendants(sender.pid), sender.pid]:
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
        sender.wait()

    run = waiting()
    away(run)
    assert f"on {NAME}" in (shown := formation("status")), shown
    assert f"on {NAME} already" in formation("send", NAME, run, "--yes", code=1)
    tower.down()
    shown = formation("stop", run, code=1)
    assert f"{NAME} has not confirmed the stop." in shown and "--follow" in shown, shown
    tower.up()
    hold.unlink()
    back = last("status", run, "--follow", code=5)
    assert back["state"] == "stopped" and "away" not in back, back

    # ---- One that will not answer is taken back as it was.
    run = waiting()
    away(run)
    tower.down()
    assert "without what Tower did" in formation("take-back", code=2)
    mine = last("take-back", "--yes")
    assert mine["id"] == run and "away" not in mine and "did not confirm" in mine["journal"][-1]["summary"], mine
    assert "no run on another computer" in formation("take-back", code=1)
    tower.up()
    hold.unlink()
    formation("computer", "look", NAME)

    # ---- A queued entry can be done there, or here again.
    formation("improve", "--queue", TRIPLE, *WHO)
    [entry] = last("queue")["items"]
    number = str(entry["id"])
    assert "Nothing was done" in formation("queue", "place", number, NAME, code=2)
    assert f"{number} Queued on {NAME}." in formation("queue", "place", number, NAME, "--yes")
    assert "still" in formation("computer", "remove", NAME, "--yes", code=1)
    assert f"{number} Queued." in formation("queue", "place", number, "here")
    formation("queue", "remove", number)

    assert "forgotten" in formation("computer", "remove", NAME, "--yes")
    assert last("computer")["machines"] == []
    print("The formation command named another computer, compared its key, ran checks there, and sent, followed, stopped and took back runs. Synthetic clients only.")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="formation-cli-remote-", ignore_cleanup_errors=True) as folder:
        base = Path(folder)
        (base / "home").mkdir()
        tower = Tower(base)
        try:
            test(base / "home", tower)
        finally:
            tower.finish()
            for left in cyc.STARTED:
                if left.poll() is None:
                    left.kill()
                    left.wait()
