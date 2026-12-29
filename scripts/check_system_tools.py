"""Run project checks with an ordinary distribution's own tools, without Nix.

Run it as an ordinary user on Ubuntu, Debian or Fedora with the download
installed, or give the path of a worker. It refuses to run where there is Nix.
Every repository here is synthetic and the profile is a new folder. The checks
have no network. Formation asks no model.

    python3 scripts/check_system_tools.py [WORKER] [--need Rust,Python,...]
"""

import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

need = set()
args = sys.argv[1:]
if "--need" in args:
    at = args.index("--need")
    need = set(args[at + 1].split(","))
    del args[at : at + 2]
WORKER = str(Path(args[0] if args else shutil.which("formation-local")).absolute())

RUST = '[package]\nname = "app"\nversion = "0.1.0"\nedition = "2021"\n'
# What a check can see besides its copy. It fails if anything personal shows.
PROBE = """import os
import pathlib
import socket
import unittest


class Contained(unittest.TestCase):
    def test_contained(self):
        real = pathlib.Path("PRIVATE").read_text().strip()
        self.assertFalse(os.path.lexists(real), "a private file is visible")
        self.assertEqual(os.environ["HOME"], "/home/check")
        self.assertNotIn("PRIVATE_SETTING", os.environ)
        self.assertEqual(len(pathlib.Path("/etc/passwd").read_text().splitlines()), 1)
        for place in ("/root", "/var", "/run", "/etc/shadow", "/etc/ssh", "/sys", "/opt"):
            self.assertFalse(os.path.lexists(place), place)
        with self.assertRaises(OSError):
            socket.create_connection(("192.0.2.1", 53), timeout=2)
        for place in ("/usr/formation-check", "/etc/formation-check", "/usr/bin/formation-check"):
            with self.assertRaises(OSError):
                open(place, "w")
        if hasattr(os, "unshare"):
            with self.assertRaises(OSError):
                os.unshare(os.CLONE_NEWUSER)
        self.assertEqual(os.popen("/bin/sh -c 'echo shell'").read(), "shell\\n")
"""


def main():
    assert not os.path.lexists("/nix"), "this computer has Nix, so the trial would prove nothing"
    with tempfile.TemporaryDirectory(prefix="formation-system-", dir=Path.home()) as folder:
        base = Path(folder)
        (base / "data").mkdir(mode=0o700)
        private = base / "private"
        private.write_text("for nobody else\n")
        env = {
            **{k: v for k, v in os.environ.items() if k in ("PATH", "HOME", "RUSTUP_HOME", "CARGO_HOME", "XDG_RUNTIME_DIR")},
            "XDG_DATA_HOME": str(base / "data"),
            "LANG": "C.UTF-8",
            "PRIVATE_SETTING": "1",
        }

        def ask(**action):
            line = json.dumps({"v": 1, "action": action})
            done = subprocess.run([WORKER, "--workbench"], input=line, env=env, text=True, capture_output=True, timeout=900)
            last = json.loads(done.stdout.splitlines()[-1])
            if last.get("event") != "view":
                raise RuntimeError(last)
            return last["view"]

        def git(root, *words):
            who = ["-c", "user.name=check", "-c", "user.email=check@localhost", "-c", "init.defaultBranch=main"]
            subprocess.run(["git", *who, *words], cwd=root, check=True, capture_output=True)

        def project(name, files, prepare=None, command=""):
            root = base / name
            for path, text in files.items():
                (root / path).parent.mkdir(parents=True, exist_ok=True)
                (root / path).write_text(text)
            git(root, "init", "-q")
            git(root, "add", "-A")
            git(root, "commit", "-qm", "Start")
            if prepare:
                prepare(root)
            number = ask(action="adopt", root=str(root))["project"]
            offer = ask(action="suggest", project=number, command=command)
            if offer.get("prepare"):
                assert "only your account" in " ".join(offer["notes"]), offer["notes"]
                offer = ask(action="suggest", project=number, prepare=True, command=command)
            return number, offer

        def run(kind, name, files, prepare=None, wanted="passed", command=""):
            number, offer = project(name, files, prepare, command)
            if not offer.get("runner"):
                print(f"SKIPPED {kind}: {' '.join(offer['notes'])}")
                return
            runner = offer["runner"]
            assert not any(r.startswith("/nix") for r in runner["roots"])
            assert str(Path.home()) not in runner["roots"], runner["roots"]
            ask(action="save_runner", project=number, previous=0, runner=runner)
            space = ask(action="open", project=number)["space"]["id"]
            for check in runner["checks"]:
                record = ask(action="check", space=space, name=check["name"])["record"]
                assert f"'outcome': '{wanted}'" in str(record), (kind, record)
                print(f"{kind}: {check['name']} {wanted} with {', '.join(runner['roots'])}")
            ask(action="close", space=space, confirmed=True)
            tested.add(kind)

        def fetch(root):
            subprocess.run(["cargo", "generate-lockfile"], cwd=root, check=True, capture_output=True)
            subprocess.run(["cargo", "fetch"], cwd=root, check=True, capture_output=True)
            git(root, "add", "-A")
            git(root, "commit", "-qm", "Lock")

        def environment(root):
            subprocess.run([sys.executable, "-m", "venv", ".venv"], cwd=root, check=True, capture_output=True)
            subprocess.run([".venv/bin/pip", "install", "-q", "pytest"], cwd=root, check=True, capture_output=True)

        tested = set()
        unit = "#[test]\nfn adds() {\n    assert_eq!(1 + 1, 2);\n}\n"
        lock = 'version = 3\n\n[[package]]\nname = "app"\nversion = "0.1.0"\n'
        ignore = {".gitignore": "target\n.venv\n"}
        run("Python", "python", {"tests/test_contained.py": PROBE, "PRIVATE": f"{private}\n"})
        run("Python failure", "wrong", {"tests/test_a.py": "import unittest\n\n\nclass A(unittest.TestCase):\n    def test_a(self):\n        self.fail()\n"}, wanted="failed")
        run("Rust", "rust", {"Cargo.toml": RUST, "Cargo.lock": lock, "src/lib.rs": unit, **ignore})
        if shutil.which("cargo"):
            crate = "#[test]\nfn writes() {\n    assert_eq!(itoa::Buffer::new().format(7), \"7\");\n}\n"
            run("Rust crates", "crates", {"Cargo.toml": RUST + '\n[dependencies]\nitoa = "1"\n', "src/lib.rs": crate, **ignore}, fetch)
        run("Node.js", "node", {"package.json": '{"scripts":{"test":"node --test"}}\n', "a.test.mjs": "import test from 'node:test';\ntest('a', () => {});\n"})
        run("Go", "go", {"go.mod": "module app\n\ngo 1.18\n", "a.go": "package app\n", "a_test.go": 'package app\n\nimport "testing"\n\nfunc TestA(t *testing.T) {}\n'})
        run("pytest", "pytest", {"tests/test_a.py": "import pytest\n\n\ndef test_a():\n    assert pytest\n", "requirements.txt": "pytest\n", **ignore}, environment)
        # Without tests yet, the check passes. With the first ones it runs them.
        run("Python without tests", "untested", {"app.py": "def one():\n    return 1\n"})
        wrong = "import unittest\nfrom app import one\n\n\nclass A(unittest.TestCase):\n    def test_a(self):\n        self.assertEqual(one(), 2)\n"
        run("Python with its first test", "first", {"app.py": "def one():\n    return 1\n", "tests/test_one.py": wrong}, wanted="failed")
        run("Node.js without tests", "nodeless", {"package.json": "{}\n", "a.js": "module.exports = 1;\n"})
        run("Own command", "own", {"words.txt": "one\n"}, command="grep -q one words.txt")
        run("Own command failing", "own-wrong", {"words.txt": "one\n"}, command="grep -q two words.txt", wanted="failed")
        missing = need - tested
        assert not missing, f"not tested: {missing}"
        subprocess.run(["chmod", "-R", "u+rwX", folder], check=True)
    print(f"Without Nix, these checks ran in the sandbox: {', '.join(sorted(tested))}.")


if __name__ == "__main__":
    main()
