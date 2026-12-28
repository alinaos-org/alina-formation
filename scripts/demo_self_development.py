"""Formation develops Formation: one self-development run on a disposable clone.

Formation itself performs every stage of the run: it inspects the clone, reads
the evidence, freezes the acceptance criteria, measures the original, applies
each proposed change to a private copy, builds, tests and lints it under
enforced limits with no network, rolls back what does not stand, compares
before with after and preserves the patch and its evidence.

This script is the part that is not Formation. It makes the disposable profile
and clone, grants the runner as the owner, supplies the replies, kills one
worker to stand in for a restart and afterwards checks the result with tools
Formation did not use. The replies are recorded here ahead of time. No model
is called by Formation or by this script, and Formation labels the run
simulated. A live run needs a model to write those replies.

Usage:
    nix build .#local-worker -o result-self-worker
    nix build .#self-runner -o result-self-runner
    python3 -B scripts/demo_self_development.py result-self-worker \
        [--runner result-self-runner] [--base COMMIT] [--write evidence.json]
"""

import argparse
import datetime
import glob
import hashlib
import json
import os
import platform
import shutil
import signal
import sqlite3
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
# The commit this demonstration improves. Later commits already hold the
# improvement, so the run is repeatable only from here.
BASE = "acc256974bd5f7db5e04f18f558ef8b9d87a826f"
GOAL = (
    "Let a development run say how far along it is. Give every stage its place, "
    "counted from one, and a short spoken form such as stage 7 of 13. "
    "Use it where Formation speaks about a project's latest run."
)
EVIDENCE = ["local/workbench.rs", "local/src/workbench.rs", "local/tests/history.rs"]
ACCEPTANCE = "local/tests/stage_progress.rs"
ACCEPTANCE_TEST = """//! Acceptance test for spoken stage progress. Shared protocol only.
#[allow(dead_code)]
#[path = "../workbench.rs"]
mod bench;

use bench::Stage;

#[test]
fn every_stage_says_how_far_along_it_is() {
    for (index, stage) in Stage::ALL.into_iter().enumerate() {
        assert_eq!(stage.number(), index + 1);
        assert_eq!(stage.progress(), format!("stage {} of 13", index + 1));
    }
    assert_eq!(Stage::Understand.progress(), "stage 1 of 13");
    assert_eq!(Stage::Test.progress(), "stage 7 of 13");
    assert_eq!(Stage::Prepare.progress(), "stage 13 of 13");
}
"""
WEAKENED_TEST = """#[test]
fn nothing_is_measured() {}
"""
# Where the shared protocol gains the two methods.
PROTOCOL_ANCHOR = "    /// A short phrase for speech and cards.\n    pub fn doing(self) -> &'static str {\n"
PROTOCOL_ADDED = """    /// This stage's place in the run, counted from one.
    pub fn number(self) -> usize {
        self as usize + 1
    }
    /// How far along a run is, for speech and cards.
    pub fn progress(self) -> String {
        format!("stage {} of {}", self.number(), Self::ALL.len())
    }
"""
# Where Formation speaks about a project's latest run.
SPOKEN_BEFORE = """                "{} development {}. The latest is {} while {}.",
                runs.len(),
                if runs.len() == 1 { "run" } else { "runs" },
                latest.state.code(),
                latest.stage.doing()
"""
SPOKEN_AFTER = """                "{} development {}. The latest is {} at {}, {}.",
                runs.len(),
                if runs.len() == 1 { "run" } else { "runs" },
                latest.state.code(),
                latest.stage.progress(),
                latest.stage.doing()
"""
BUILDER = "recorded: builder"
REVIEWER = "recorded: reviewer"


def sha(text):
    return hashlib.sha256(text.encode()).hexdigest()


def git(root, *args):
    return subprocess.run(
        ["git", "-c", "user.name=Demonstration", "-c", "user.email=demo@example.invalid", *args],
        cwd=root,
        capture_output=True,
        check=True,
        text=True,
    ).stdout


def state(root):
    """A repository's commit and uncommitted entries, for a before and after."""
    return {"head": git(root, "rev-parse", "HEAD").strip(), "status": sha(git(root, "status", "--porcelain"))}


def refs(root):
    return {"head": git(root, "rev-parse", "HEAD").strip(), "refs": sha(git(root, "for-each-ref"))}


def scopes():
    uid = os.getuid()
    return set(
        glob.glob(f"/sys/fs/cgroup/user.slice/user-{uid}.slice/user@{uid}.service/app.slice/formation-check-*.scope")
    )


def once(text, old, new):
    assert text.count(old) == 1, f"expected one place to change, found {text.count(old)}"
    return text.replace(old, new)


def write(path, text):
    return {"edit": "write", "path": path, "text": text}


class Formation:
    """Requests to the packaged worker. Everything it returns is Formation's own."""

    def __init__(self, worker, env):
        self.worker, self.env, self.said = worker, env, []

    def send(self, action, check=True):
        run = subprocess.run(
            [self.worker, "--workbench"],
            input=json.dumps({"v": 1, "action": action}).encode(),
            env=self.env,
            capture_output=True,
            check=False,
        )
        events = [json.loads(line) for line in run.stdout.splitlines()]
        self.hear(events)
        if check:
            assert run.returncode == 0 and events and events[-1]["event"] == "view", events[-1:]
        return run.returncode, events

    def hear(self, events):
        for event in events:
            if event["event"] == "stage":
                self.said.append(event)
                print(f"  formation [{event['stage']}] {event['say']}", flush=True)

    def ask(self, **action):
        view = self.send(action)[1][-1]["view"]
        return view["run"] if view["kind"] == "run" else view

    def refused(self, **action):
        code, events = self.send(action, check=False)
        assert code == 1 and events[-1]["event"] == "error", events[-1:]
        return events[-1]["message"]

    def reply(self, run, step, by, **answer):
        return self.ask(action="reply", run=run, reply={"step": step, "by": by, "answer": answer})

    def start(self, **action):
        worker = subprocess.Popen(
            [self.worker, "--workbench"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            env=self.env,
        )
        worker.stdin.write(json.dumps({"v": 1, "action": action}).encode())
        worker.stdin.close()
        return worker


def demonstrate(home, worker, runner_file, base):
    started = time.monotonic()
    external = []
    library = Path.home() / ".local/share/formation/chats.sqlite3"
    personal = library.stat() if library.exists() else None
    # Formation is never given this checkout's path. Its commit and branches
    # are compared. Its working files may be edited by someone else meanwhile.
    origin_before = refs(ROOT)

    # ---- External: a disposable profile and clone. Nothing here is personal.
    env = {"HOME": str(home), "XDG_DATA_HOME": str(home / "data"), "LANG": "C.UTF-8", "PATH": "/nonexistent"}
    clone = home / "formation"
    git(ROOT, "clone", "-q", "--no-hardlinks", str(ROOT), str(clone))
    git(clone, "checkout", "-q", "--detach", base)
    linked_before = state(clone)
    external.append("Made a disposable profile and a disposable clone of this repository at the base commit.")
    formation = Formation(worker, env)
    subprocess.run(
        [worker],
        input=b'{"v":1,"command":{"op":"create_project","name":"Formation"}}\n',
        env=env,
        capture_output=True,
        check=True,
    )
    with sqlite3.connect(home / "data/formation/chats.sqlite3") as db:
        [(project,)] = db.execute("SELECT id FROM projects WHERE name='Formation'")
    formation.ask(action="link", project=project, root=str(clone))
    runner = json.loads(Path(runner_file).read_text())
    grant = formation.ask(action="save_runner", project=project, previous=0, runner=runner)
    external.append("Acted as the owner: created the project, linked the clone and granted the Nix-built runner.")
    ledger = home / "data/formation/workbench.sqlite3"

    def rows(sql, *args):
        with sqlite3.connect(ledger) as db:
            return db.execute(sql, args).fetchall()

    # ---- Formation: understand the goal, inspect the repository, read evidence.
    print("Formation begins the run.", flush=True)
    script = {
        "schema": "formation.script/1",
        "replies": [{"by": "recorded: scout", "answer": {"answer": "evidence", "paths": EVIDENCE}}],
    }
    view = formation.ask(action="begin", project=project, goal=GOAL, policy={"attempts": 3}, script=script)
    run, space = view["id"], view["space"]
    assert view["simulated"] is True and view["state"] == "waiting" and view["ask"]["ask"] == "criteria", view["state"]
    shown = {e["path"]: e["text"] for e in view["ask"]["evidence"]}
    for path in EVIDENCE:
        assert shown[path] == (clone / path).read_text(), f"Formation showed different text for {path}"
    granted = [check["name"] for check in view["ask"]["checks"]]
    assert granted == ["worker-tests", "worker-lint", "worker-format"], granted

    # ---- External: the recorded replies, written from what Formation showed.
    protocol, spoken = shown["local/workbench.rs"], shown["local/src/workbench.rs"]
    half = once(protocol, PROTOCOL_ANCHOR, PROTOCOL_ADDED + PROTOCOL_ANCHOR)
    whole = once(spoken, SPOKEN_BEFORE, SPOKEN_AFTER)
    criteria = {
        "schema": "formation.criteria/1",
        "statement": (
            "Stage::number counts the thirteen stages from one in order, and Stage::progress says "
            "'stage N of 13'. The worker's tests, lint and format checks all pass."
        ),
        "expect": [
            {"check": "worker-tests", "before": "fails"},
            {"check": "worker-lint", "before": "fails"},
            {"check": "worker-format", "before": "passes"},
        ],
        "tests": [write(ACCEPTANCE, ACCEPTANCE_TEST)],
        "protect": ["local/tests", "local/Cargo.toml", "local/Cargo.lock"],
    }
    external.append("Wrote the recorded replies from the evidence Formation returned. No model was called.")

    # ---- Formation freezes the criteria and measures the original. The
    # worker is killed while it builds, which stands in for a restart.
    print("Formation freezes the criteria and measures the original. Its worker will be killed.", flush=True)
    before_scopes = scopes()
    lost = formation.start(
        action="reply",
        run=run,
        reply={"step": view["step"], "by": "recorded: planner", "answer": {"answer": "criteria", "criteria": criteria}},
    )
    deadline = time.monotonic() + 120
    while rows("SELECT count(*) FROM checks WHERE space=? AND outcome='running'", space) != [(1,)]:
        assert time.monotonic() < deadline and lost.poll() is None, "the first check never started"
        time.sleep(0.1)
    time.sleep(8)
    assert lost.poll() is None, "the worker ended before it could be killed"
    lost.send_signal(signal.SIGKILL)
    lost.wait()
    formation.hear([json.loads(line) for line in lost.stdout.read().splitlines()])
    external.append("Killed Formation's worker with SIGKILL during the first build, in place of a restart.")
    after_kill = formation.ask(action="run", run=run)
    assert after_kill["state"] == "working" and after_kill["active"] is False, after_kill["state"]
    frozen_digest = after_kill["criteria_digest"]
    print("Formation resumes from its ledger in a new process.", flush=True)
    view = formation.ask(action="resume", run=run)
    assert view["state"] == "waiting" and view["ask"]["ask"] == "change", view["state"]
    assert view["criteria_digest"] == frozen_digest, "the criteria changed across the restart"
    interrupted = rows("SELECT count(*) FROM checks WHERE space=? AND outcome='interrupted'", space)[0][0]
    assert interrupted == 1 and scopes() == before_scopes, "the killed build was not closed out"
    baseline = {row["check"]: row["before"] for row in view["table"]}
    assert baseline == {"worker-tests": "failed", "worker-lint": "failed", "worker-format": "passed"}, baseline

    # ---- Attempt 1 fails on purpose: the methods exist but nothing uses
    # them, so the tests pass and the lint check does not.
    print("Attempt 1: an intentionally incomplete change.", flush=True)
    view = formation.reply(
        run, view["step"], BUILDER, answer="change", summary="Number the stages", edits=[write("local/workbench.rs", half)]
    )
    assert view["state"] == "waiting" and view["attempt"] == 1 and view["ask"]["attempt"] == 2, view["state"]
    feedback = view["ask"]["feedback"]
    assert [f["name"] for f in feedback] == ["worker-lint"] and "never used" in feedback[0]["output"], feedback
    patch = formation.ask(action="patch", space=space)
    assert [f["path"] for f in patch["files"]] == [ACCEPTANCE], "the failed change was not rolled back"

    # ---- Attempt 2 tries to weaken the frozen test. Nothing runs.
    print("Attempt 2: a change that rewrites the frozen acceptance test.", flush=True)
    ran = rows("SELECT count(*) FROM checks WHERE space=?", space)
    view = formation.reply(
        run, view["step"], BUILDER, answer="change", summary="Simplify the test", edits=[write(ACCEPTANCE, WEAKENED_TEST)]
    )
    assert view["state"] == "waiting" and view["attempt"] == 2 and view["ask"]["attempt"] == 3, view["state"]
    assert view["ask"]["feedback"][0]["detail"] == "It touches a path the frozen criteria protect.", view["ask"]
    assert rows("SELECT count(*) FROM checks WHERE space=?", space) == ran, "a refused change was checked"

    # ---- Attempt 3 is the whole change.
    print("Attempt 3: the whole change.", flush=True)
    view = formation.reply(
        run,
        view["step"],
        BUILDER,
        answer="change", summary="Number the stages and say the latest run's progress",
        edits=[write("local/workbench.rs", half), write("local/src/workbench.rs", whole)],
    )
    assert view["state"] == "waiting" and view["ask"]["ask"] == "review", view["state"]
    assert view["ask"]["author"] == BUILDER and all(row["after"] == "passed" for row in view["table"]), view["table"]
    step = view["step"]
    own = formation.refused(
        action="reply", run=run, reply={"step": step, "by": BUILDER, "answer": {"answer": "review", "verdict": "accept"}}
    )
    assert "whoever proposed it" in own, own
    view = formation.reply(
        run,
        step,
        REVIEWER,
        answer="review",
        verdict="accept",
        findings=["The patch is small, matches the frozen statement and leaves the frozen test untouched."],
    )
    assert view["state"] == "verified" and view["simulated"] is True, view["state"]

    # ---- Formation's preserved evidence.
    bundle = formation.ask(action="evidence", run=run)["bundle"]
    assert bundle["state"] == "verified" and bundle["simulated"] is True and bundle["base"] == linked_before["head"]
    assert bundle["criteria_digest"] == frozen_digest and bundle["runner_digest"] == grant["digest"]
    assert [a["standing"] for a in bundle["attempts"]] == ["failed", "refused", "verified"], bundle["attempts"]
    assert sha(bundle["patch"]) == bundle["patch_sha256"]
    changed = sorted(f["path"] for f in bundle["files"])
    assert changed == ["local/src/workbench.rs", ACCEPTANCE, "local/workbench.rs"], changed
    stages = [step["stage"] for step in bundle["journal"]]

    # ---- External: independent validation with tools Formation did not use.
    print("Independent validation outside Formation.", flush=True)
    fresh = home / "fresh"
    git(ROOT, "clone", "-q", "--no-hardlinks", str(ROOT), str(fresh))
    git(fresh, "checkout", "-q", "--detach", base)
    (home / "run.patch").write_text(bundle["patch"])
    git(fresh, "apply", "--index", str(home / "run.patch"))
    for path in changed:
        kept = formation.ask(action="read", space=space, path=path)["text"]
        assert kept == (fresh / path).read_text(), f"the patch does not reproduce {path}"
    vendor = (ROOT / "result-tools/worker-crates").resolve()
    cargo_home = home / "cargo-home"
    cargo_home.mkdir()
    (cargo_home / "config.toml").write_text(
        f'[source.crates-io]\nreplace-with = "pinned"\n[source.pinned]\ndirectory = "{vendor}"\n'
    )
    host = subprocess.run(
        ["cargo", "test", "--locked", "--offline", "--manifest-path", "local/Cargo.toml"],
        cwd=fresh,
        env={**os.environ, "CARGO_HOME": str(cargo_home), "CARGO_TARGET_DIR": str(home / "host-target")},
        capture_output=True,
        text=True,
    )
    results = [line for line in host.stdout.splitlines() if line.startswith("test result:")]
    assert host.returncode == 0 and "every_stage_says_how_far_along_it_is ... ok" in host.stdout, host.stderr[-2000:]
    external.append("Applied the preserved patch to a fresh clone with Git and compared every changed file.")
    external.append("Ran the worker's tests on that clone with the host toolchain, outside Formation's sandbox.")

    # ---- Nothing outside the private copy changed.
    linked_after, origin_after = state(clone), refs(ROOT)
    assert linked_after == linked_before, "Formation changed the linked clone"
    assert origin_after == origin_before, "this repository's commit or branches changed during the demonstration"
    if personal is not None:
        now = library.stat()
        assert (now.st_size, now.st_mtime_ns) == (personal.st_size, personal.st_mtime_ns), "personal library touched"
    assert scopes() == before_scopes, "a check scope was left behind"

    table = [
        {
            "check": row["check"],
            "before": row["before"],
            "after": row["after"],
            "before_seconds": round(row["before_millis"] / 1000, 1),
            "after_seconds": round(row["after_millis"] / 1000, 1),
        }
        for row in bundle["table"]
    ]
    return {
        "schema": "formation.self-development-verification/1",
        "date_local": datetime.date.today().isoformat(),
        "platform": f"NixOS {platform.machine()} Linux {platform.release()} on one host",
        "scope": (
            "One development run by the packaged worker on a disposable clone of this repository. "
            "Replies were recorded ahead of time. No model, account or network was used."
        ),
        "worker": Path(worker).resolve().parents[1].name,
        "runner": Path(runner_file).resolve().name,
        "runner_digest": grant["digest"],
        "base_commit": linked_before["head"],
        "goal": GOAL,
        "result": bundle["state"],
        "simulated": {
            "formation_label": bundle["simulated"],
            "components": [
                "Evidence choice, acceptance criteria, all three proposed changes and the review. "
                "They were written ahead of time in this script by ALINA through Claude Code.",
            ],
        },
        "live": {
            "components": [
                "Repository inspection and evidence reading by sandboxed Git",
                "Freezing the criteria and refusing changes to protected paths",
                "Applying each change to the private copy and rolling back what did not stand",
                "Every build, test, lint and format check, run with the pinned toolchain under enforced "
                "limits with no network",
                "Before and after comparison, patch preservation and the journal",
                "Recovery after the worker was killed",
            ],
        },
        "performed_by_formation": [f"{step['stage']}: {step['summary']}" for step in bundle["journal"]],
        "stages_reached": sorted(set(stages), key=stages.index),
        "performed_externally": external,
        "criteria": {
            "digest": frozen_digest,
            "frozen_before_any_change": True,
            "unchanged_across_restart": True,
            "protected": criteria["protect"] + [ACCEPTANCE],
        },
        "before_and_after": table,
        "attempts": [
            {"attempt": a["attempt"], "by": a["by"], "standing": a["standing"], "reason": a["reason"]}
            for a in bundle["attempts"]
        ],
        "opinions": [{"by": o["by"], "verdict": o["verdict"]} for o in bundle["opinions"]],
        "deterministic_results": [
            {"check": r["name"], "outcome": r["outcome"], "checkpoint": r["checkpoint"][:12]} for r in bundle["results"]
        ],
        "restart": {
            "worker_killed_during": "the first worker-tests build",
            "state_after_kill": "working, with no worker",
            "interrupted_results": interrupted,
            "resumed_to": "waiting for a change",
            "finished_results_repeated": 0,
        },
        "patch": {"sha256": bundle["patch_sha256"], "bytes": len(bundle["patch"].encode()), "files": changed},
        "independent_validation": {
            "patch_applies_with_git": True,
            "files_match_formation": True,
            "host_toolchain_tests": results,
        },
        "preservation": {
            "this_repository": "commit and branches unchanged. Formation was never given its path",
            "linked_clone": "commit and working files unchanged",
            "personal_library": "size and modification time unchanged" if personal is not None else "absent",
            "check_scopes_left": 0,
        },
        "wall_seconds": round(time.monotonic() - started),
        "claim": (
            "Formation executed every stage of this run itself. The proposals were recorded, so this "
            "shows the machinery and not a model's ability. Integration into a branch is a separate, "
            "external step."
        ),
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("package", help="a built package root holding bin/formation-local")
    parser.add_argument("--runner", default=str(ROOT / "result-self-runner"))
    parser.add_argument("--base", default=BASE)
    parser.add_argument("--write", help="where to save the verification record")
    parser.add_argument("--patch", help="where to save the verified patch")
    options = parser.parse_args()
    home = Path(tempfile.mkdtemp(prefix="formation-self-"))
    try:
        record = demonstrate(home, str(Path(options.package).resolve() / "bin/formation-local"), options.runner, options.base)
        if options.patch:
            shutil.copyfile(home / "run.patch", options.patch)
    finally:
        subprocess.run(["chmod", "-R", "u+rwX", str(home)], check=False)
        shutil.rmtree(home, ignore_errors=True)
    if options.write:
        Path(options.write).write_text(json.dumps(record, indent=2) + "\n")
    print(json.dumps({key: record[key] for key in ("result", "before_and_after", "attempts", "wall_seconds")}, indent=2))
    print("Formation ran every stage on a disposable clone. The replies were recorded, not written by a model.")
