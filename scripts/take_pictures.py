"""Take the README's pictures of the packaged window on a private display.

Three made-up projects, scripted replies and a disposable profile. No model,
account or network is used, and the owner's library and windows are not touched.
The pictures go to docs/previews. Pass a package root to use a build other
than ./result, and --out to write somewhere else.

    flock /tmp/formation-checks.lock result-a11y/bin/python3 -B scripts/take_pictures.py
"""

import argparse
import json
import sqlite3
import subprocess
import sys
import tempfile
from pathlib import Path
from time import sleep

parser = argparse.ArgumentParser()
parser.add_argument("package", nargs="?", default="result")
parser.add_argument("--out", type=Path)
OPTIONS = parser.parse_args()
sys.argv[1:] = [OPTIONS.package]

import check_cycle as fx
import check_native
from accessible import display
from bench import ROOT, host_env, process
from check_native import Walkthrough

OUT = (OPTIONS.out or ROOT / "docs/previews").resolve()
PACKAGE = Path(OPTIONS.package).resolve()

INVOICE = '''"""Totals for a small invoice."""


def total(lines):
    """Add quantity times price for each line, in cents."""
    return sum(quantity * price for quantity, price in lines)
'''
INVOICE_TEST = '''import sys
import unittest

sys.path.insert(0, "src")
from invoice import total


class Totals(unittest.TestCase):
    def test_adds_each_line(self):
        self.assertEqual(total([(2, 350), (1, 199)]), 899)
'''
REFUSES = '''import sys
import unittest

sys.path.insert(0, "src")
from invoice import total


class Refusals(unittest.TestCase):
    def test_names_the_line(self):
        with self.assertRaisesRegex(ValueError, "line 2"):
            total([(1, 100), (-3, 50)])
'''
FIRST = INVOICE.replace(
    "    return sum(",
    "    if any(quantity < 0 for quantity, _ in lines):\n"
    '        raise ValueError("negative quantity")\n'
    "    return sum(",
)
SECOND = INVOICE.replace(
    "    return sum(",
    "    for number, (quantity, price) in enumerate(lines, start=1):\n"
    "        if quantity < 0 or price < 0:\n"
    '            raise ValueError(f"line {number} has a negative amount")\n'
    "    return sum(",
)
REFUSE = "Refuse a negative quantity or price, and name the line that has it."
PLAIN = "def {0}(value):\n    return value\n"
PLAIN_TEST = 'import sys\nimport unittest\n\nsys.path.insert(0, "src")\nfrom {0} import {0}\n\n\nclass Works(unittest.TestCase):\n    def test_it(self):\n        self.assertEqual({0}(4), 4)\n'


def seen(*paths):
    return {"answer": "evidence", "paths": list(paths)}


def stage(home):
    """Three linked projects: a verified run, and one that waits for a reply."""
    env = {"HOME": str(home), "XDG_DATA_HOME": str(home / "profile/DATA"), "LANG": "C.UTF-8", "PATH": "/nonexistent"}
    path = str(ROOT / "result-tools/bin")
    tools = fx.ask({**env, "PATH": path}, action="toolchain", programs=["python3"])
    assert not tools["missing"], tools
    runner = {
        "schema": "formation.runner/1",
        "roots": tools["roots"],
        "path": tools["path"],
        "checks": [
            {"name": "unit-tests", "argv": ["python3", "-B", "-m", "unittest", "discover", "-s", "tests", "-q"], "limits": fx.limits()},
            {"name": "syntax", "argv": ["python3", "-B", "-m", "compileall", "-q", "src"], "limits": fx.limits()},
        ],
    }
    projects = {}
    for name, module, source, test in [
        ("Recipe scaler", "scale", PLAIN.format("scale"), PLAIN_TEST.format("scale")),
        ("Tide tables", "tides", PLAIN.format("tides"), PLAIN_TEST.format("tides")),
        ("Invoices", "invoice", INVOICE, INVOICE_TEST),
    ]:
        root = home / "projects" / name.lower().replace(" ", "-")
        for part, text in [(f"src/{module}.py", source), (f"tests/test_{module}.py", test)]:
            (root / part).parent.mkdir(parents=True, exist_ok=True)
            (root / part).write_text(text)
        fx.git(root, "init", "-q", "-b", "main")
        fx.git(root, "add", "-A")
        fx.git(root, "commit", "-q", "-m", "First")
        subprocess.run(
            [fx.WORKER],
            input=json.dumps({"v": 1, "command": {"op": "create_project", "name": name}}).encode() + b"\n",
            env=env,
            capture_output=True,
            check=True,
        )
        with sqlite3.connect(home / "profile/DATA/formation/chats.sqlite3") as db:
            [(projects[name],)] = db.execute("SELECT id FROM projects WHERE name=?", (name,))
        fx.ask(env, action="link", project=projects[name], root=str(root))
        fx.ask(env, action="save_runner", project=projects[name], previous=0, runner=runner)
    fx.ask(
        env,
        action="begin",
        project=projects["Tide tables"],
        goal="Show high tide in the reader's own time zone.",
        script=fx.scripted(("scout", seen("src/tides.py", "tests/test_tides.py"))),
    )
    run = fx.ask(
        env,
        action="begin",
        project=projects["Invoices"],
        goal=REFUSE,
        script=fx.scripted(
            ("scout", seen("src/invoice.py", "tests/test_invoice.py")),
            (
                "planner",
                {
                    "answer": "criteria",
                    "criteria": fx.criteria(
                        [("unit-tests", "fails"), ("syntax", "passes")],
                        [fx.write("tests/test_refusals.py", REFUSES)],
                        ["tests"],
                        "total() raises ValueError and names the line when a quantity or price is negative.",
                    ),
                },
            ),
            ("builder", fx.change(FIRST, "Refuse a negative quantity", "src/invoice.py")),
            ("builder", fx.change(SECOND, "Refuse negative amounts and name the line", "src/invoice.py")),
            ("reviewer", {"answer": "review", "verdict": "accept", "findings": ["The error names the line, and earlier totals are unchanged."]}),
        ),
    )
    assert run["state"] == "verified", run


def sharp(p, on):
    """Twice the pixels for a picture. Controls are pressed at the usual scale."""
    p.call("swaymsg", "output", "HEADLESS-1", "mode", "2560x1640" if on else "1280x820", "scale", "2" if on else "1")
    sleep(0.4)


def run(home):
    OUT.mkdir(parents=True, exist_ok=True)
    stage(home)
    with (home / "session.log").open("w") as log, display(log) as seat, process(["formation-test-pointer"], seat, log):
        env = dict(host_env(seat, "gpui", home / "profile"), HOME=str(home))
        look = Path(env["XDG_CONFIG_HOME"]) / "formation/appearance.json"
        look.parent.mkdir(parents=True)
        for mode in ("light", "dark"):
            look.write_text(json.dumps({"mode": mode}))
            with process([PACKAGE / "bin/formation-desktop"], env, log) as proc:
                p = Walkthrough(env, "gpui", proc)
                sharp(p, False)

                def shot(name, text):
                    p.until(lambda: p.shows(text), text)
                    sharp(p, True)
                    p.cursor("set", "1279", "819")
                    sleep(0.6)
                    assert proc.poll() is None
                    p.capture(f"readme-{name}-{mode}")
                    sharp(p, False)

                shot("home", "Improve a project. Describe a change")
                p.tap("Show the runs of Invoices. 0 open.")
                p.until(lambda: p.shows("Open run 1"), "the finished run")
                p.tap("Open run 1")
                shot("run", "Check unit-tests. Before the change: failed")
        look.write_text(json.dumps({"mode": "dark"}))
        with process([PACKAGE / "bin/formation-desktop", "--appearance"], env, log) as proc:
            p = Walkthrough(env, "gpui", proc)
            p.until(lambda: p.shows("Mode: Dark, selected"), "the Appearance page")
            sharp(p, True)
            p.cursor("set", "1279", "819")
            sleep(0.6)
            p.capture("readme-look")
    print("Pictures are in", OUT)


if __name__ == "__main__":
    check_native.OUT = OUT
    with tempfile.TemporaryDirectory(prefix="formation-pictures-") as folder:
        run(Path(folder))
