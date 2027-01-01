"""Have real models on another computer answer development runs there.

The other computer is the VM of scripts/second_computer.nix with Ollama. The
models are GGUF files named on the command line. They are copied there, so
nobody signs in, nothing is downloaded and no request leaves the VM. Each trial
is a small synthetic project. Its owner writes the acceptance criteria, or
leaves them to the model as well. The owner's also protect the project's old
test: without that, a model once renamed the old function and its test to pass.

This measures and reports. A model that fails its trial is a result, not an
error. Only what must hold for any answer is asserted: the work happened
there, its record came back, and nothing was verified without its checks.

Usage:
    scripts/second_computer.sh WRITER.gguf [REVIEWER.gguf]
"""

import hashlib
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

import check_cycle as cyc
from check_cli import BIN, FORMATION
from check_cycle import CALC, EVIDENCE, ROOT, ask, criteria, git, reply, write
from check_remote import KEYGEN
from try_second_computer import NAME, PROGRAM, Vm, say

TRIALS = {
    "triple": ("calc.triple(n) returns 3 * n.", cyc.TRIPLE_TEST),
    "is_even": (
        "calc.is_even(n) returns True for an even whole number and False for an odd one.",
        cyc.TRIPLE_TEST.replace("Tripling", "Even").replace("test_triple", "test_even")
        .replace("self.assertEqual(calc.triple(4), 12)", "self.assertIs(calc.is_even(4), True)")
        .replace("self.assertEqual(calc.triple(-1), -3)", "self.assertIs(calc.is_even(-1), False)"),
    ),
    "clamp": (
        "calc.clamp(n, low, high) returns n, but never less than low and never more than high.",
        cyc.TRIPLE_TEST.replace("Tripling", "Clamping").replace("test_triple", "test_clamp")
        .replace("self.assertEqual(calc.triple(4), 12)", "self.assertEqual([calc.clamp(n, 0, 5) for n in (-3, 2, 9)], [0, 2, 5])")
        .replace("self.assertEqual(calc.triple(-1), -3)", "self.assertEqual(calc.clamp(7, 7, 7), 7)"),
    ),
}  # fmt: skip


def digest(file):
    with file.open("rb") as weights:
        return hashlib.file_digest(weights, "sha256").hexdigest()


def test(base, vm, files):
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

    def formation(*args, code=0, seconds=5400):
        done = subprocess.run([FORMATION, *args], env=env, cwd=source, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=seconds, check=False)
        assert code is None or done.returncode == code, (args, done.returncode, done.stdout[-4000:], done.stderr[-4000:])
        return done

    vm.up()
    key = base / "formation"
    subprocess.run([KEYGEN, "-q", "-t", "ed25519", "-N", "", "-C", "formation", "-f", key], check=True)
    line = f'restrict,command="{PROGRAM} --remote-host" {key.with_suffix(".pub").read_text()}'
    vm.ssh("mkdir -p -m 700 ~/.ssh && cat > ~/.ssh/authorized_keys && chmod 600 ~/.ssh/authorized_keys", input=line)
    printed = vm.ssh("ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub").split()[1]

    # ---- The models go into Ollama there. It pulls nothing.
    names = []
    for file in files:
        name = file.stem.lower().replace("_", "-") + ":file"
        with file.open("rb") as weights:
            subprocess.run([*vm.line("root"), "cat > /tmp/model.gguf"], stdin=weights, check=True, timeout=1800)
        vm.ssh(f"cd /tmp && echo 'FROM ./model.gguf' > Modelfile && ollama create {name} -f Modelfile && rm model.gguf", user="root", timeout=1800)
        names.append(name)
    say(f"Ollama there has {', '.join(names)}")

    formation("link", "--yes")
    formation("checks", "--suggest", "--yes")
    formation("computer", "add", NAME, "--at", f"owner@127.0.0.1:{vm.port}", "--key", str(key), "--program", PROGRAM, "--fingerprint", printed)
    formation("computer", "prepare", NAME, "--yes")
    who = ["--answers", f"ollama:{names[0]}", "--reviews", f"ollama:{names[1]}" if len(names) > 1 else "none"]
    # The reviewer is the other model. With one model, the run waits there.
    project = ask(env, action="projects")["projects"][0]["project"]

    rows = []
    for title, (goal, tested) in TRIALS.items():
        for written in ("owner", "model"):
            view = ask(env, action="begin", project=project, goal=goal, policy={"consults": 12})
            run = view["id"]
            if written == "owner":
                view = reply(env, run, view["step"], "Owner", **EVIDENCE)[0]
                answer = criteria([("python-tests", "fails")], tests=[write(f"tests/test_{title}.py", tested)], protect=["tests/test_calc.py"], statement=goal)
                view = reply(env, run, view["step"], "Owner", answer="criteria", criteria=answer)[0]
                assert view["ask"]["ask"] == "change", view
            # A reply of no use leaves the run waiting. Its owner asks again.
            for _ in range(4):
                formation("send", NAME, run, *who, "--yes", code=None)
                view = ask(env, action="run", run=run)
                if view["state"] != "waiting" or (view["ask"]["ask"] == "review" and len(names) == 1):
                    break
            assert "away" not in view, view
            bundle = ask(env, action="evidence", run=run)["bundle"]
            asked = bundle["exchanges"]
            assert asked and all(e["by"].startswith("Ollama ") for e in asked), asked
            after = {row["check"]: row.get("after") for row in view["table"]}
            assert view["state"] != "verified" or set(after.values()) == {"passed"}, view
            patch = bundle.get("patch") or (view.get("ask") or {}).get("patch", "")
            keep = ("request", "by", "sent", "used", "unusable", "declined", "unseen", "input_tokens", "output_tokens", "millis")
            rows.append({
                "goal": goal,
                "criteria_by": written,
                "state": view["state"],
                "waits_for": view["ask"]["ask"] if view["state"] == "waiting" else None,
                "checks_after": after,
                "requests": [{k: e[k] for k in keep if k in e} for e in asked],
                # A pass that rewrote the old test says little, so it is named.
                "patch": patch,
                "changed_the_old_test": "tests/test_calc.py" in patch,
                "journal": [line["summary"] for line in view["journal"]],
            })  # fmt: skip
            say(f"{title}, criteria by the {written}: {view['state']} after {len(asked)} requests in {sum(e['millis'] for e in asked) / 1000:.0f}s")
            for e in asked:
                say(f"    {e['request']} from {e['by']}: {'used' if e['used'] else e.get('unusable') or e.get('declined')}")
    record = {
        "schema": "formation.own-model/1",
        "models": [{"name": n, "file": f.name, "sha256": digest(f)} for n, f in zip(names, files)],
        "simulated": False,
        "trials": rows,
    }
    if out := os.environ.get("FORMATION_TRIAL_OUT"):
        Path(out, "own-model.json").write_text(json.dumps(record, indent=2) + "\n")
    print(json.dumps(record, indent=2))


if __name__ == "__main__":
    runner, admin = sys.argv.pop(), sys.argv.pop()
    files = [Path(f) for f in sys.argv[2:]]
    with tempfile.TemporaryDirectory(prefix="formation-vm-", ignore_cleanup_errors=True) as name:
        vm = Vm(Path(name), runner, admin)
        try:
            test(Path(name), vm, files)
        finally:
            if vm.child and vm.child.poll() is None:
                vm.cut_power()
