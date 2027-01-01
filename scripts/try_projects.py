"""See how far Formation gets with real projects before any model is asked.

For each prepared folder it makes a disposable profile, links the folder, reads
Formation's own suggestion with the outside packages brought in, grants it and
runs every suggested check on the untouched code. Tests that already fail can
be left out the way an owner would. The last grant is kept beside the result,
so scripts/live_run.py can use it. It calls no model and no network, and it
is not part of any test suite, because the projects are not in this repository.

Each folder must be a Git repository made for this, with whatever its own tools
installed beside it. The folder is read and never changed.

Usage:
    flock /tmp/formation-checks.lock python3 -B scripts/try_projects.py \
        result-self-worker --out DIRECTORY FOLDER [FOLDER ...]
"""

import argparse
import json
import os
import sqlite3
import subprocess
import tempfile
import time
from pathlib import Path

from demo_self_development import Formation, git, scopes, state


def attempt(worker, folder, aside, tail, only=()):
    """One project in one disposable profile."""
    folder = Path(folder).resolve()
    names = git(folder, "ls-files", "-z").split("\0")
    out = {"project": folder.name, "commit": git(folder, "rev-parse", "HEAD").strip(), "files": len(names) - 1}
    before, live = state(folder), scopes()
    with tempfile.TemporaryDirectory(prefix="formation-try-", ignore_cleanup_errors=True) as temp:
        home = Path(temp)
        env = {"HOME": temp, "XDG_DATA_HOME": f"{temp}/data", "LANG": "C.UTF-8", "PATH": os.environ["PATH"]}
        # Where this computer's own tools keep what they already downloaded.
        env["CARGO_HOME"] = os.environ.get("CARGO_HOME") or str(Path.home() / ".cargo")
        env["GOMODCACHE"] = os.environ.get("GOMODCACHE") or str(Path.home() / "go/pkg/mod")
        env |= {k: os.environ[k] for k in ("XDG_RUNTIME_DIR", "DBUS_SESSION_BUS_ADDRESS") if k in os.environ}
        make = json.dumps({"v": 1, "command": {"op": "create_project", "name": "Trial"}}) + "\n"
        subprocess.run([worker], input=make.encode(), env=env, capture_output=True, check=True)
        with sqlite3.connect(home / "data/formation/chats.sqlite3") as db:
            [(project,)] = db.execute("SELECT id FROM projects WHERE name='Trial'")
        formation = Formation(worker, env)
        formation.ask(action="link", project=project, root=str(folder))
        began = time.monotonic()
        offer = formation.ask(action="suggest", project=project, prepare=True)
        out |= {"kinds": offer["kinds"], "notes": offer["notes"], "suggest_seconds": round(time.monotonic() - began, 1)}
        runner = offer.get("runner")
        out["checks"] = []
        if runner and only:
            # As an owner would, keep some of the suggested checks.
            out["suggested"] = [c["name"] for c in runner["checks"]]
            runner["checks"] = [c for c in runner["checks"] if c["name"] in only]
            assert runner["checks"], f"none of {out['suggested']} was chosen"
        if runner:
            grant = formation.ask(action="save_runner", project=project, previous=0, runner=runner)
            space = formation.ask(action="open", project=project)["space"]["id"]

            def run(name):
                began = time.monotonic()
                record = formation.ask(action="check", space=space, name=name)["record"]
                found = {"name": name, "outcome": record["outcome"], "seconds": round(time.monotonic() - began, 1)}
                if record["outcome"] != "passed":
                    found |= {"reason": record["detail"]["reason"], "output_tail": record["output"][-tail:]}
                print(f"  {folder.name} {name} {record['outcome']} {found['seconds']}s", flush=True)
                return found

            out["checks"] = [
                run(c["name"]) | {"argv": c["argv"], "folder": c.get("folder", "")} for c in runner["checks"]
            ]
            failed = [c for c in out["checks"] if c["outcome"] == "failed" and c["name"].endswith("tests")]
            if aside and failed:
                began = time.monotonic()
                code, events = formation.send({"action": "set_aside", "project": project}, check=False)
                view = events[-1].get("view", {})
                out["set_aside"] = {
                    "notes": view.get("notes") or [events[-1].get("message", "")],
                    "seconds": round(time.monotonic() - began, 1),
                    "offered": not code and bool(view.get("runner")),
                }
                if out["set_aside"]["offered"]:
                    formation.ask(
                        action="save_runner", project=project, previous=grant["revision"], runner=view["runner"]
                    )
                    out["checks_after"] = [run(c["name"]) for c in failed]
            formation.ask(action="close", space=space, confirmed=True)
            out["runner"] = view["runner"] if out.get("set_aside", {}).get("offered") else runner
    out["folder_unchanged"] = state(folder) == before
    out["check_scopes_left"] = len(scopes() - live)
    return out


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("package", help="a built package root holding bin/formation-local")
    parser.add_argument("folders", nargs="+", metavar="FOLDER")
    parser.add_argument("--out", required=True)
    parser.add_argument("--no-set-aside", action="store_true", help="do not try to leave out tests that already fail")
    parser.add_argument("--only", action="append", default=[], metavar="CHECK", help="keep only this suggested check")
    parser.add_argument("--tail", type=int, default=3000, help="how much output of a failed check to keep")
    options = parser.parse_args()
    out = Path(options.out)
    out.mkdir(parents=True, exist_ok=True)
    for folder in options.folders:
        worker = str(Path(options.package).resolve() / "bin/formation-local")
        try:
            found = attempt(worker, folder, not options.no_set_aside, options.tail, options.only)
        except AssertionError as error:
            found = {"project": Path(folder).resolve().name, "stopped": str(error)[:2000]}
        if granted := found.pop("runner", None):
            (out / f"{found['project']}.runner.json").write_text(json.dumps(granted, indent=2) + "\n")
        (out / f"{found['project']}.json").write_text(json.dumps(found, indent=2) + "\n")
        shown = {k: found.get(k) for k in ("project", "kinds", "notes", "stopped", "set_aside") if found.get(k)}
        print(json.dumps(shown), flush=True)
