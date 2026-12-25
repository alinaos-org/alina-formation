"""Rehearse goal reads on a display-free Linux worker. No device or speech simulation."""

import argparse
import fcntl
import json
import shutil
import sqlite3
import subprocess
import tempfile
from contextlib import closing
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def exercise(worker, unshare, home):
    # New process per request, private data and pipes, no login environment,
    # terminal, compositor, client programs or route to an inference service.
    env = {
        "HOME": str(home),
        "LANG": "C.UTF-8",
        "PATH": str(home / "empty"),
        "XDG_RUNTIME_DIR": str(home),
        "XDG_DATA_HOME": str(home / "data"),
    }
    path = home / "data/formation/chats.sqlite3"

    def call(op, error=None, **params):
        frame = {"v": 1, "command": {"op": op, **params}}
        proc = subprocess.run(
            [unshare, "--user", "--map-current-user", "--net", worker],
            input=json.dumps(frame) + "\n",
            check=False,
            capture_output=True,
            cwd=home,
            env=env,
            start_new_session=True,
            timeout=15,
            text=True,
        )
        assert not proc.stderr, proc.stderr
        event = json.loads(proc.stdout)
        if error:
            assert proc.returncode == 1 and event == {
                "event": "error",
                "message": error,
            }, event
        else:
            assert proc.returncode == 0 and event["event"] != "error", event
        return event

    project = call("create_project", name="Private project name")["project"]

    def develop(action, error=None, **params):
        request = {"action": action, "project": project, **params}
        event = call("develop", error, request=request)
        if not error:
            assert event.keys() == {"event", "view"} and event["event"] == "development"
            return event["view"]

    def save(previous, plan):
        assert develop("save_goals", previous=previous, plan=plan) == {
            "kind": "goals",
            "project": project,
            "book": {"revision": previous + 1, "plan": plan},
        }

    def status(revision, focus, **fields):
        # Exact equality catches extra fields including any private or inactive text.
        summary = {
            "kind": "goal_brief",
            "project": project,
            "revision": revision,
            "focus": focus,
        }
        assert develop("goal_brief") == summary
        for field, text in fields.items():
            detail = {"revision": revision, "field": field}
            assert develop("goal_brief", detail=detail) == summary | {
                "detail": {"field": field, "text": text}
            }

    def denied(revision, error):
        develop("goal_brief", error, detail={"revision": revision, "field": "outcome"})

    inactive = "No goal selected for handoffs."
    stale = "Goal changed. Refresh the goal status."
    wrong = "Project changed. Choose the project again."
    status(0, "empty")
    denied(0, inactive)
    fields = {
        "outcome": "Reduce log parsing time.",
        "verify": "Save 20% on new logs.\nPreserve every error.",
        "feedback": "",
    }
    goal = fields | {"workload": "auto"}
    plan = {
        "active": 1,
        "target": "unknown",
        "rattle": "auto",
        "goals": [goal | {"outcome": "Private inactive goal"}, goal],
    }
    save(0, plan)
    status(1, "selected", **fields)
    for extra in [
        {"detail": {"field": "outcome"}},
        {"detail": {"field": "all", "revision": 1}},
        {"detail": {"field": "feedback", "revision": 1, "index": 0}},
        {"confirmed": True},
    ]:
        develop("goal_brief", "Invalid local request", **extra)

    # A correction invalidates the old request even if the outcome is unchanged.
    feedback = "Keep peak memory ≤ 96 MiB. “Send now” is sample text."
    plan = plan | {"goals": [plan["goals"][0], goal | {"feedback": feedback}]}
    save(1, plan)
    denied(1, stale)
    develop(
        "save_goals",
        "Project goals changed. Reload the goals before continuing.",
        previous=1,
        plan=plan | {"active": 0},
    )
    status(2, "selected", feedback=feedback)
    save(2, plan | {"active": None})
    status(3, "paused")
    denied(2, stale)
    denied(3, inactive)
    save(3, plan)
    denied(2, stale)
    status(4, "selected", feedback=feedback)
    call("select_project", id=1)
    develop("goal_brief", wrong)
    denied(4, wrong)
    call("select_project", id=project)
    status(4, "selected", verify=fields["verify"])

    # A competing writer or damaged document must never yield cached details.
    with path.with_name("local.lock").open("rb") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        denied(4, "Another local operation is running")
    status(4, "selected", feedback=feedback)
    with closing(sqlite3.connect(path, isolation_level=None)) as db:
        (digest,) = db.execute("SELECT digest FROM project_goals").fetchone()
        db.execute("UPDATE project_goals SET digest=?", ("0" * 64,))
        develop("goal_brief", "Invalid saved project goals.")
        denied(4, "Invalid saved project goals.")
        db.execute("UPDATE project_goals SET digest=?", (digest,))
    status(4, "selected", feedback=feedback)
    assert_idle(path)
    save(4, plan | {"goals": [], "active": None})
    status(5, "empty")
    denied(4, stale)
    call("delete_project", id=project)
    denied(5, wrong)
    assert_idle(path, deleted=True)


def assert_idle(path, deleted=False):
    with closing(sqlite3.connect(f"{path.as_uri()}?mode=ro", uri=True)) as db:
        assert db.execute("PRAGMA integrity_check").fetchall() == [("ok",)]
        assert not db.execute("PRAGMA foreign_key_check").fetchall()
        assert db.execute("SELECT count(*) FROM project_goals").fetchone() == (
            0 if deleted else 1,
        )
        for table in (
            "role_runs",
            "turns",
            "receipts",
            "local_outbox",
            "native_usage",
            "reservations",
        ):
            assert db.execute(f"SELECT count(*) FROM {table}").fetchone() == (0,), table
        assert db.execute("SELECT revision,daily FROM spending_policy").fetchall() == [
            (0, 0)
        ]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", type=Path, nargs="?", default=ROOT / "result")
    worker = parser.parse_args().package.resolve() / "bin/formation-local"
    unshare = shutil.which("unshare")
    if not __debug__ or not worker.is_file() or not unshare:
        parser.error("Use ordinary Python, a built native package and Linux unshare.")
    with tempfile.TemporaryDirectory(prefix="formation-monitorless-") as root:
        exercise(worker, unshare, Path(root))
    print(
        "Goal status and exact fields passed without a display or TTY. No model runs."
    )
    print("Glasses, pairing, speech and AR remain untested.")


if __name__ == "__main__":
    main()
