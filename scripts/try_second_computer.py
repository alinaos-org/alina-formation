"""Use another computer with the formation command, where that computer is a VM.

check_cli_remote.py plays the other computer with an SSH server on this one, so
both sides share a kernel, a service manager and a Nix store. Here they do not.
The VM of scripts/second_computer.nix has its own kernel, store and disk, an
ordinary account and only the narrow key the guide describes. This check copies
the tools it lacks, runs checks there, answers a run there with a synthetic
client, cuts the network, and cuts the power.

It asks no model. The VM may reach the public Nix cache. It needs KVM, about
2 GB of memory and a few minutes, so it is not part of verify_phase_two.py.

Usage:
    scripts/second_computer.sh
"""

import json
import os
import signal
import socket
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import check_cycle as cyc
import check_shift as shift
from check_cli import BIN, FORMATION, TRIPLE, synthetic
from check_cycle import CALC, GOOD, ROOT, git
from check_remote import KEYGEN, descendants

NAME = "Tower"
SSH = Path(KEYGEN).with_name("ssh")
PROGRAM = "/run/current-system/sw/bin/formation-local"
WHO = ["--answers", "claude:claude-sonnet-5-6", "--reviews", "claude:claude-haiku-5-5"]
STARTED = time.monotonic()


def say(text):
    print(f"[{time.monotonic() - STARTED:5.0f}s] {text}", flush=True)


def until(ready, what, seconds):
    end = time.monotonic() + seconds
    while not (found := ready()):
        assert time.monotonic() < end, f"waited too long for {what}"
        time.sleep(0.5)
    return found


class Vm:
    def __init__(self, base, runner, admin):
        self.base, self.runner, self.admin = base, runner, admin
        self.child = None
        with socket.socket() as probe:
            probe.bind(("127.0.0.1", 0))
            self.port = probe.getsockname()[1]

    def up(self):
        env = {
            "PATH": os.environ["PATH"],
            "TMPDIR": str(self.base),
            "NIX_DISK_IMAGE": str(self.base / "disk.qcow2"),
            "QEMU_NET_OPTS": f"hostfwd=tcp:127.0.0.1:{self.port}-:22",
            "QEMU_OPTS": f"-monitor unix:{self.base / 'monitor'},server,nowait",
        }
        self.child = subprocess.Popen(
            [self.runner], env=env, cwd=self.base, stdin=subprocess.DEVNULL,
            stdout=(self.base / "console").open("ab"), stderr=subprocess.STDOUT, process_group=0,
        )  # fmt: skip

        def answers():
            assert self.child.poll() is None, (self.base / "console").read_text(errors="replace")[-3000:]
            return self.ssh("true", check=False).returncode == 0

        until(answers, "the VM", 240)

    def cut_power(self):
        for pid in [*descendants(self.child.pid), self.child.pid]:
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
        self.child.wait()

    def network(self, on):
        """Plug the network cable in or out, as the VM's hardware."""
        with socket.socket(socket.AF_UNIX) as line:
            line.connect(str(self.base / "monitor"))
            line.settimeout(5)

            def heard():
                text = b""
                while not text.rstrip().endswith(b"(qemu)"):
                    text += line.recv(65536)
                return text.decode()

            heard()
            line.sendall(f"set_link user.0 {'on' if on else 'off'}\n".encode())
            answer = heard()
            assert "not found" not in answer, answer

    def line(self, user="owner"):
        return [
            SSH, "-F", "none", "-i", self.admin, "-p", str(self.port), "-o", "IdentitiesOnly=yes", "-o", "IdentityAgent=none",
            "-o", "BatchMode=yes", "-o", "ConnectTimeout=5", "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=/dev/null",
            "-o", "LogLevel=ERROR", f"{user}@127.0.0.1",
        ]  # fmt: skip

    def ssh(self, command, user="owner", check=True, timeout=120, **more):
        run = subprocess.run([*self.line(user), command], capture_output=True, text=True, timeout=timeout, check=False, **more)
        assert not check or run.returncode == 0, (command, run.stdout, run.stderr)
        return run if not check else run.stdout


def test(base, vm):
    home = base / "home"
    source = home / "projects/calculator"
    (source / "src").mkdir(parents=True)
    (source / "tests").mkdir()
    (source / "src/calc.py").write_text(CALC)
    (source / "tests/test_calc.py").write_text(cyc.UNIT)
    git(source, "init", "-q", "-b", "main")
    git(source, "add", "-A")
    git(source, "commit", "-q", "-m", "First")
    outside = [p for p in os.environ["PATH"].split(":") if p.startswith("/")]
    env = {
        "HOME": str(home),
        "XDG_DATA_HOME": str(home / "data"),
        "LANG": "C.UTF-8",
        "PATH": ":".join([str(BIN), str(ROOT / "result-tools/bin"), *outside]),
        "GIT_CONFIG_GLOBAL": "/dev/null",
    }

    def run(*args, code=0):
        begun = time.monotonic()
        done = subprocess.run([FORMATION, *args], env=env, cwd=source, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=900, check=False)
        say(f"formation {' '.join(args)[:90]} -> {done.returncode} in {time.monotonic() - begun:.1f}s")
        assert code is None or done.returncode == code, (args, done.returncode, done.stdout[-4000:], done.stderr)
        return done

    def formation(*args, code=0):
        done = run(*args, code=code)
        return " ".join((done.stdout + done.stderr).split())

    def last(*args, code=0):
        view = json.loads(run(*args, "--json", code=code).stdout.splitlines()[-1])["view"]
        return view.get("run", view) if view["kind"] == "run" else view

    # ---- Set it up the way the guide says, with a key for that program alone.
    vm.up()
    there = vm.ssh("cat /proc/sys/kernel/random/boot_id; uname -r; hostname").split()
    assert there[0] != Path("/proc/sys/kernel/random/boot_id").read_text().strip()
    say(f"the VM is up: {there[2]}, Linux {there[1]}, and this computer has {os.uname().release}")
    key = base / "formation"
    subprocess.run([KEYGEN, "-q", "-t", "ed25519", "-N", "", "-C", "formation", "-f", key], check=True)
    line = f'restrict,command="{PROGRAM} --remote-host" {key.with_suffix(".pub").read_text()}'
    vm.ssh("mkdir -p -m 700 ~/.ssh && cat > ~/.ssh/authorized_keys && chmod 600 ~/.ssh/authorized_keys", input=line)
    printed = vm.ssh("ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub").split()[1]

    formation("link", "--yes")
    formation("checks", "--suggest", "--yes")
    formation("computer", "add", NAME, "--at", f"owner@127.0.0.1:{vm.port}", "--key", str(key), "--program", PROGRAM, "--fingerprint", printed)

    # ---- Its store lacks the project's tools until they are asked for.
    had = vm.ssh("ls -d /nix/store/*").split()
    shown = formation("computer", "look", NAME)
    say(shown)
    assert "store paths this project's checks use. Prepare it first." in shown, shown
    say(formation("computer", "prepare", NAME, "--yes"))
    held = vm.ssh("find .local/share/formation/remote -path '*/roots/*' -printf '%l\\n'").split()
    assert held, "nothing keeps the tools when that computer cleans its store"
    tool = next(h for h in held if h not in had)
    shown = formation("computer", "look", NAME)
    say(shown)
    assert "It lacks" not in shown, shown
    say("PASSED: the tools it lacked were brought there")
    formation("computer", "use", NAME, "--yes")

    # ---- The client signed in there answers, and the checks run there.
    vm.ssh("mkdir -p -m 700 ~/.local/share/formation/claude/config && chmod 700 ~/.local/share/formation ~/.local/share/formation/claude")
    folder = ".local/share/formation/claude"
    client = synthetic().replace(f"#!{sys.executable}", "#!/run/current-system/sw/bin/python3", 1)
    vm.ssh(f"cat > ~/client && chmod 700 ~/client && ln -s ~/client {folder}/claude && echo '{{}}' > {folder}/config/.credentials.json", input=client)
    for name, answer in shift.ANSWERS.items():
        vm.ssh(f"cat > {folder}/answer-{name}", input=json.dumps(answer).replace('"unit"', '"python-tests"'))

    def sent():
        return int(vm.ssh(f"cat {folder}/requests 2>/dev/null | wc -l"))

    def waiting():
        formation("improve", TRIPLE, *WHO, "--yes", code=3)
        return last("show")["bundle"]["run"]

    one = waiting()
    say(formation("send", NAME, one, *WHO, "--yes"))
    assert sent() == 4
    assert f"ran on {NAME}, and are that computer's word" in formation("show", one)
    branch = last("deliver", one, "--yes")["delivered"]["branch"]
    assert git(source, "show", f"{branch}:src/calc.py") == GOOD
    say("PASSED: a run was answered and checked on the VM, came back and was delivered")

    def sending(run_id):
        """Send it, and leave it at its first request there."""
        before = sent()
        vm.ssh(f"touch {folder}/hold")
        sender = subprocess.Popen([FORMATION, "send", NAME, run_id, *WHO, "--yes"], env=env, cwd=source, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        cyc.STARTED.append(sender)
        until(lambda: sent() == before + 1, "the request there", 90)
        return sender

    # ---- The network goes for a minute while it works, and comes back.
    two = waiting()
    sender = sending(two)
    before = sent()
    vm.network(False)
    time.sleep(60)
    assert sender.poll() is None, sender.communicate()[0]
    vm.network(True)
    until(lambda: vm.ssh("true", check=False).returncode == 0, "the network", 60)
    vm.ssh(f"rm {folder}/hold")
    out = sender.communicate(timeout=300)[0]
    say(" ".join(out.split())[-700:])
    assert sender.returncode == 0 and sent() == before + 3, (sender.returncode, sent())
    say("PASSED: a minute without a network neither ended the run nor repeated a request")

    # ---- Its power is cut while it works. Nothing is claimed until it is back.
    three = waiting()
    sender = sending(three)
    for pid in [*descendants(sender.pid), sender.pid]:
        try:
            os.kill(pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
    sender.wait()
    vm.ssh("sync")
    before = sent()
    vm.cut_power()
    shown = formation("stop", three, code=1)
    assert f"{NAME} has not confirmed the stop." in shown, shown
    vm.up()
    vm.ssh(f"rm -f {folder}/hold")
    done = run("status", three, "--follow", code=None)
    say(" ".join((done.stdout + done.stderr).split())[-900:])
    back = last("status", three, code=None)
    assert "away" not in back and back["state"] == "stopped", back
    assert sent() == before, "a request was repeated after the power cut"
    say("PASSED: after a power cut the stop was claimed only once the VM was back")

    # ---- The interrupted request may have been counted, so that is asked first.
    assert "Then add --ask-again" in formation("send", NAME, three, *WHO, "--yes", code=1)
    formation("send", NAME, three, *WHO, "--ask-again", "--yes")
    assert sent() == before + 4, sent()
    say("PASSED: the interrupted run finished there after its owner said to ask again")

    # ---- Forgetting it leaves nothing of the project there.
    formation("computer", "use", "here")
    say(formation("computer", "remove", NAME, "--yes"))
    remote = ".local/share/formation/remote"
    kept = vm.ssh(f"find {remote} -type l -o -type f").split()
    assert [Path(k).name for k in kept] == ["workbench.sqlite3"], kept
    vm.ssh("nix-collect-garbage", user="root")
    assert vm.ssh(f"test ! -e {tool} && echo gone", check=False).stdout.strip() == "gone", tool
    assert vm.ssh("systemctl --user list-units --plain --no-legend 'formation-*'").strip() == ""
    for text in ("triple", "calc.py", "calculator"):
        found = vm.ssh(f"grep -rlaF {text} {remote} || true").split()
        assert not found, (text, found)
    say("PASSED: no text of the project was left on the VM after it was forgotten")


if __name__ == "__main__":
    runner, admin = sys.argv.pop(), sys.argv.pop()
    with tempfile.TemporaryDirectory(prefix="formation-vm-", ignore_cleanup_errors=True) as name:
        vm = Vm(Path(name), runner, admin)
        try:
            test(Path(name), vm)
        finally:
            if vm.child and vm.child.poll() is None:
                vm.cut_power()
            for left in cyc.STARTED:
                if left.poll() is None:
                    left.kill()
                    left.wait()
