"""A live night and the morning after, with the `formation` command alone.

Real models work through a queue over several projects. Then this script stands
in for the owner in the morning: it puts one result on a branch, merges it and
lets the others follow the project, until every result is merged or lost. Each
step is a command that an owner would type. The script reads no reply, repairs
nothing and names no fault.

The conversation library and the workbench are disposable, and so are the
copies of the projects. Only the managed Claude profile is real. It is mounted
where Formation expects it, as in live_run.py. This spends included
subscription usage, never runs without --live and is no part of a test suite.

The night is a JSON file:

    {"projects": [{"name": "humanize", "path": "/a/git/repository",
                   "test": ["go", "test", "./..."],
                   "work": [["shift", "--most", "1", "What to look for"],
                            ["improve", "What should be true"]]}]}

A project can also name a "runner" file. Without one, Formation's own
suggestion is allowed.

    python3 -B scripts/live_night.py PACKAGE --live --night FILE --home NEW --out DIRECTORY
"""

import argparse
import datetime
import json
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

from demo_self_development import git, scopes
from live_run import INSIDE, enter

ROOT = Path(__file__).resolve().parents[1]


class Owner:
    """Types commands in one project's folder and keeps what was said."""

    def __init__(self, command, env, folder, log):
        self.command, self.env, self.folder, self.log = command, env, folder, log

    def run(self, *args, ok=(0,)):
        before = time.monotonic()
        done = subprocess.run(
            [self.command, *args, "--yes", "--json"],
            cwd=self.folder, env=self.env, stdin=subprocess.DEVNULL, capture_output=True, text=True, check=False,
        )  # fmt: skip
        events = [json.loads(line) for line in done.stdout.splitlines() if line.startswith("{")]
        last = events[-1] if events else {}
        said = last.get("say") or last.get("message") or done.stderr.strip()[-600:]
        entry = {"in": self.folder.name, "typed": " ".join(args)[:300], "code": done.returncode, "said": said, "seconds": round(time.monotonic() - before)}
        self.log.append(entry)
        print(f"  {json.dumps(entry)}", flush=True)
        if done.returncode not in ok:
            print(done.stdout[-3000:], flush=True)
            raise SystemExit(f"{args[0]} ended with {done.returncode}: {said}")
        self.events = events
        return done.returncode, last.get("view") or {}

    def runs(self):
        """Every run of this project and how it stands, oldest first."""
        self.run("status", "--project", self.folder.name)
        [runs] = [e["view"]["runs"] for e in self.events if e.get("view", {}).get("kind") == "runs"]
        return {r["id"]: r["state"] for r in reversed(runs)}


def outside(project, folder, env):
    """The project's own tests, run by this script and not by Formation."""
    if not project.get("test"):
        return None
    done = subprocess.run(project["test"], cwd=folder, env=env, capture_output=True, text=True, check=False)
    return {"code": done.returncode, "tail": (done.stdout + done.stderr)[-1500:] if done.returncode else ""}


def result(owner, run):
    """What one finished run holds, for the record."""
    bundle = owner.run("show", run)[1]["bundle"]
    kept = ("run", "goal", "state", "criteria", "table", "attempts", "opinions", "exchanges", "journal", "files", "patch", "altered", "searching")
    return {k: bundle[k] for k in kept if k in bundle}


def morning(owner, folder, env, project, results, team):
    """Merge one result after another and let the rest follow."""
    now = {run: run for run in results}
    story = {run: [] for run in results}
    merged = []
    while now:
        first = next(iter(now))
        run = now.pop(first)
        view = owner.run("deliver", run)[1]
        branch = view.get("run", view)["delivered"]["branch"]
        git(folder, "merge", "--no-edit", "-q", branch)
        story[first].append("merged")
        merged.append(run)
        if not now:
            break
        by = {run: one for one, run in now.items()}
        _, view = owner.run("refresh", "--all", ok=(0, 3))
        for r in view["results"]:
            one = by.get(r["run"])
            if one is None:
                continue
            new, how = r.get("new"), r["became"]
            if how == "left" and new:
                # It came out different, so another model has to accept it.
                story[one].append(f"needs its owner: {r['why']}")
                code, _ = owner.run("resume", new, *team, ok=(0, 3, 4, 5, 1))
                how = "reviewed again" if code == 0 else "lost"
            elif how == "left":
                story[one].append(f"left: {r['why']}")
                code, view = owner.run("refresh", r["run"], "--redo", *team, ok=(0, 3, 4, 5, 1))
                new = view.get("run", view).get("id") if code == 0 else None
                how = "done again" if code == 0 else "lost"
            story[one].append(how)
            if how in ("held", "lost"):
                now.pop(one)
            else:
                now[one] = new
    return {"story": story, "merged": merged, "tests_outside_formation": outside(project, folder, env)}


def night(home, options):
    began = time.monotonic()
    real = Path(os.environ["FORMATION_LIVE_HOME"])
    env = {
        "HOME": str(home), "XDG_DATA_HOME": str(home / "data"), "LANG": "C.UTF-8",
        "PATH": os.pathsep.join(p for p in os.get_exec_path() if os.path.isabs(p)),
        "CARGO_HOME": str(real / ".cargo"), "GOMODCACHE": str(real / "go/pkg/mod"),
    } | {k: os.environ[k] for k in ("XDG_RUNTIME_DIR", "DBUS_SESSION_BUS_ADDRESS") if k in os.environ}  # fmt: skip
    package = Path(options.package).resolve()
    plan = json.loads(Path(options.night).read_text())
    log, projects, before = [], [], scopes()
    team = ["--answers", f"claude:{options.answers}", "--reviews", f"claude:{options.reviews}"]
    kept = home / "night.json"
    if options.morning:
        # The night is over and its library is kept. Only the morning is new.
        past = json.loads(kept.read_text())
        log += past["log"]
        for project, (tests, base) in zip(plan["projects"], past["before"]):
            folder = home / "projects" / project["name"]
            projects.append((project, folder, Owner(str(package / "bin/formation"), env, folder, log), tests, base))
        slept, health = past["slept"], past["health"]
    else:
        for project in plan["projects"]:
            folder = home / "projects" / project["name"]
            folder.parent.mkdir(exist_ok=True)
            # With what the project's own tools installed beside its commit.
            shutil.copytree(project["path"], folder, symlinks=True)
            git(folder, "checkout", "-q", "-B", "main")
            git(folder, "config", "user.name", "Owner")
            git(folder, "config", "user.email", "owner@example.invalid")
            owner = Owner(str(package / "bin/formation"), env, folder, log)
            owner.run("link", ".")
            owner.run("checks", *(["--file", project["runner"]] if project.get("runner") else ["--suggest", "--packages"]))
            projects.append((project, folder, owner, outside(project, folder, env), git(folder, "rev-parse", "HEAD").strip()))
        owner = projects[0][2]
        owner.run("limits", "--claude", str(options.daily))
        for project, _, own, *_ in projects:
            for what, *rest in project["work"]:
                *flags, words = rest
                own.run(what, *team, "--queue", *(["--alone"] if what == "shift" else []), *flags, words)
        if options.slots > 1:
            owner.run("queue", "slots", str(options.slots))
        owner.run("queue", "start", "--follow", ok=(0, 3, 4, 5))
        slept = round(time.monotonic() - began)
        _, health = owner.run("health", ok=(0, 1, 2, 3, 4, 5))
        kept.write_text(json.dumps({"slept": slept, "health": health, "log": log, "before": [p[3:] for p in projects]}))
    out, record = Path(options.out).resolve(), []
    out.mkdir(parents=True, exist_ok=True)
    for project, folder, own, tests, base in projects:
        ended = own.runs()
        results = [run for run, state in ended.items() if state == "verified"]
        found = [result(own, run) for run in ended]
        told = morning(own, folder, env, project, results, team) if results else {}
        last = own.runs()
        later = [result(own, run) for run in last if run not in ended]
        record.append(
            {
                "project": project["name"], "base_commit": base, "work": project["work"], "tests_before": tests, "night": found,
                "states": ended, "morning": told, "made_in_the_morning": later, "merged_history": git(folder, "log", "--format=%h %s", f"{base}..HEAD").splitlines(),
            }
        )  # fmt: skip
        git(folder, "bundle", "create", "-q", str(out / f"{project['name']}.bundle"), "main")
        (out / f"{project['name']}.patch").write_text(git(folder, "diff", base, "HEAD"))
    (out / "record.json").write_text(
        json.dumps(
            {
                "schema": "formation.live-night/1", "label": "live", "date_local": datetime.date.today().isoformat(), "worker": package.name,
                "models": {"answers": options.answers, "reviews": options.reviews}, "night_seconds": slept,
                "morning_seconds": round(time.monotonic() - began) - (0 if options.morning else slept), "health": health, "projects": record, "typed": log,
                "check_scopes_left": len(scopes() - before),
                "done_by_this_script": "Copied the projects, allowed the suggested checks, set the limit, typed each command and merged each branch. It supplied and repaired no reply.",
            },
            indent=2,
        ).replace(str(home), "/home/owner").replace(str(real), "/home/me")
        + "\n"
    )  # fmt: skip


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("package", help="a built package root holding bin/formation")
    parser.add_argument("--live", action="store_true", required=True, help="confirm that real requests may be sent")
    parser.add_argument("--night", required=True)
    parser.add_argument("--answers", default="claude-sonnet-5-6")
    parser.add_argument("--reviews", default="claude-haiku-5-5")
    parser.add_argument("--daily", type=int, default=150, help="the most requests")
    parser.add_argument("--slots", type=int, default=2)
    parser.add_argument("--home", required=True, help="a new folder for the library and the copies. It is kept")
    parser.add_argument("--morning", action="store_true", help="the queue has ended there, so only do the morning")
    parser.add_argument("--out", required=True)
    chosen = parser.parse_args()
    if INSIDE in os.environ:
        night(Path(os.environ[INSIDE]), chosen)
    else:
        place = Path(chosen.home).resolve()
        if chosen.morning:
            (place / "data/formation/claude").rmdir()
        else:
            place.mkdir(mode=0o700)
        sys.exit(enter(place))
