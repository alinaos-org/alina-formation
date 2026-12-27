"""Live shifts: does Formation find and fix faults nobody pointed out?

The first project here is made with three faults its README contradicts. The
models are told only to find what matters most. Hidden tests, one for each
fault, then say how many the delivered branch repaired and whether anything
that worked still works. The others are published projects from this computer's
own package caches, whose results a person has to judge.

This uses the owner's Claude Code subscription through live_run.py, never runs
without --live and is not part of any test suite. --fixtures only makes the
first project and shows that each hidden test fails on it.

    python3 -B scripts/live_shift.py PACKAGE --live --out DIRECTORY --only toolbox
"""

import argparse
import json
import subprocess
import sys
import tempfile
from pathlib import Path

from live_trials import CACHE, DURATION, LEDGER, PY, ROOT, TRIALS, git, judge, make

LOOK = "Find and fix what matters most in this project."
README = """# Toolbox

Three small modules in `src`.

* `duration.parse(text)` turns a length of time into seconds. Parts add up, so `1h30m` is 5400. Text that is not a series of
  numbers followed by `s`, `m` or `h` raises `ValueError`.
* `cache.Cache(size)` keeps at most `size` items. When it is full it drops the least recently used one. Reading an item, or
  setting it again, counts as using it.
* `ledger.load(text)` reads expenses, `ledger.total(rows)` adds them up and `ledger.by_category(rows)` returns
  `(category, cents)` pairs with the largest total first. Equal totals are in alphabetical order.
"""


def planted():
    """The project, and a hidden test for each fault."""
    files, held = {"README.md": README}, {}
    for name in ("python-bug", "python-behaviour", "python-feature"):
        files |= TRIALS[name][0]
        held[name] = TRIALS[name][2]
    assert {files[f"src/{n}.py"] for n in ("duration", "cache", "ledger")} == {DURATION, CACHE, LEDGER}
    return files, held


PROJECTS = {
    "toolbox": None,
    "pico-args": "cargo:pico-args-0.5.0",
    "go-humanize": "go:github.com/dustin/go-humanize@v1.0.1",
}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("package")
    parser.add_argument("--live", action="store_true")
    parser.add_argument("--fixtures", action="store_true")
    parser.add_argument("--out", required=True)
    parser.add_argument("--only", nargs="*", choices=PROJECTS)
    parser.add_argument("--most", type=int, default=5)
    parser.add_argument("--minutes", type=int, default=20)
    parser.add_argument("--consults", type=int, default=40)
    parser.add_argument("--proposer", default="claude-sonnet-5-6")
    parser.add_argument("--reviewer", default="claude-haiku-5-5")
    options = parser.parse_args()
    if options.live == options.fixtures:
        parser.error("Choose --live or --fixtures.")
    for name in options.only or PROJECTS:
        files, held = (PROJECTS[name], {}) if PROJECTS[name] else planted()
        with tempfile.TemporaryDirectory(prefix="formation-shift-") as temp:
            source = Path(temp) / name
            make(source, files)
            if options.fixtures:
                bundle = Path(temp) / "b"
                git(source, "bundle", "create", "-q", str(bundle), "main")
                for fault, test in held.items():
                    print(fault, "ALREADY PASSES" if judge(source, bundle, "main", test, PY)[0] else "fails first, as it should")
                continue
            place = Path(options.out).resolve() / name
            place.mkdir(parents=True, exist_ok=True)
            (place / "goal.txt").write_text(LOOK)
            args = [sys.executable, "-B", ROOT / "scripts/live_run.py", options.package, "--live", "--project", source]
            args += ["--goal-file", place / "goal.txt", "--proposer", options.proposer, "--reviewer", options.reviewer]
            args += ["--shift", options.most, "--minutes", options.minutes, "--consults", options.consults, "--out", place]
            print(f"== {name}", flush=True)
            code = subprocess.run([str(a) for a in args], check=False).returncode
            record = json.loads((place / "record.json").read_text()) if (place / "record.json").is_file() else {}
            verdict = {"project": name, "exit": code, "state": record.get("state", "none"), "ended": record.get("ended", ""), "seconds": record.get("wall_seconds")}
            if record.get("branch"):
                results = {f: judge(source, place / "result.bundle", record["branch"], test, PY) for f, test in held.items()}
                verdict["hidden_tests"] = {fault: passed for fault, (passed, _) in results.items()}
                (place / "hidden.txt").write_text("\n".join(f"== {f}\n{tail}" for f, (_, tail) in results.items()))
            (place / "verdict.json").write_text(json.dumps(verdict, indent=2) + "\n")
            print(json.dumps(verdict), flush=True)


if __name__ == "__main__":
    main()
