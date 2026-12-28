"""Use a mixed set of earlier role replies to decide offline with the keyboard."""

import json
import sqlite3
import subprocess
import tempfile
from pathlib import Path
from time import sleep

import check_live
import check_local
import check_native
from accessible import display
from bench import HOSTS, ROOT, host_env, process
from check_develop import DRAFT, PLAN, command
from check_develop_compare_ui import FIRST, SECOND
from check_develop_ui import ready
from check_native import Walkthrough
from check_role_review import pasted
from check_scheduler import counts, run

OUT = ROOT / "target/replies-check"


def test(home, seat, log):
    profile = home / "profile"
    root = profile / "DATA/formation"
    db = root / "chats.sqlite3"
    check_live.setup(home, root.parent)
    env = host_env(seat, "gpui", profile)
    env.update(HOME=str(home), PATH=f"{home}:{env['PATH']}")
    project = check_local.call(
        env, op="create_project", name="Queue service · Simulation"
    )[-1]["project"]
    draft = DRAFT | {
        "project": project,
        "brief": DRAFT["brief"]
        | {"objective": "Recover interrupted jobs without duplicate delivery."},
    }
    (root / "claude/synthesis").write_text(FIRST)
    (root / "antigravity/synthesis").write_text(SECOND)
    for n, provider in enumerate(("claude_code", "gemini")):
        member = PLAN | {"provider": provider, "role": ["Planner", "Reviewer"][n]}
        if n == 1:
            member.update(
                instructions="Find gaps in recovery behavior.",
                deliverable="Failures and missing tests.",
            )
        _, cmd, key = command(env, draft | {"member": member})
        run(env, cmd, key)
    external = draft | {
        "member": PLAN
        | {
            "provider": "unharnessed",
            "role": "Developer",
            "instructions": "Propose a small implementation change.",
            "deliverable": "Solution and test.",
        }
    }
    pasted(
        env,
        external,
        "Persist the request key and initial status in one transaction.\n\nOnly enqueue work after the commit succeeds. Test a crash on each side of that commit.",
    )
    expected = [0, 1, 1]
    assert counts(root) == expected

    def count(table):
        with sqlite3.connect(db) as conn:
            return conn.execute("SELECT count(*) FROM " + table).fetchone()[0]

    with process([*HOSTS["gpui"], "--develop"], env, log) as proc:
        p = Walkthrough(env, "gpui", proc)

        def capture(name, delay=0.55):
            sleep(delay)
            assert counts(root) == expected and proc.poll() is None
            p.capture("saved-" + name)
            print("Verified", name, flush=True)

        try:
            ready(p)
            p.shortcut("h")
            sleep(0.6)
            p.shortcut("Return")
            sleep(0.4)
            assert count("role_reviews") == 0
            for n in ("3", "1", "2", "2", "2"):
                p.shortcut(n)
            capture("select")
            p.shortcut("Return")
            capture("inputs")
            p.shortcut("i")
            capture("exact")
            p.shortcut("i")
            p.shortcut("s")
            sleep(0.4)
            assert count("role_reviews") == 0
            p.shortcut("e")
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "780x760")
            capture("narrow")
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
            sleep(0.5)
            p.shortcut("s")
            p.until(lambda: count("role_copies") == 3, "three saved replies", 8)
            capture("comparison")
            p.press("F10")
            capture("existing")
            p.shortcut("e")
            p.shortcut("j")
            capture("passages")
            p.press("Escape")
            sleep(0.4)
            p.press("Escape")
            sleep(0.6)
            assert count("role_reviews") == 1 and count("role_passages") == 0
            p.shortcut("d")
            sleep(0.55)
            p.type_text(
                "Persist the claim before enqueueing work. Reconcile interrupted jobs explicitly."
            )
            p.shortcut("s")
            p.until(lambda: count("evidence") == 3, "cited copies", 10)
            capture("decision")
            p.press("F7")
            p.press("F7")
            p.press("F8")
            capture("relay")
            p.shortcut("Return")
            sleep(0.5)
            p.shortcut("e")
            p.shortcut("b")
            sleep(0.5)
            text = subprocess.check_output(
                ["wl-paste", "--no-newline"], env=env, timeout=5
            ).decode()
            assert json.loads(text)["evidence"]["unverified_manual"]
            assert counts(root) == expected
        except Exception:
            if proc.poll() is None:
                p.capture("saved-failure")
            raise
    with sqlite3.connect(db) as conn:
        assert conn.execute(
            "SELECT origin FROM role_copies ORDER BY position"
        ).fetchall() == [("claude_code",), ("manual",), ("gemini",)]
    assert count("role_runs") == 3 and count("role_reviews") == 1
    print(
        "Selection order, exact inputs, difference confirmation, saved review, three citations and unverified relay passed without another call."
    )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with (
        tempfile.TemporaryDirectory() as tmp,
        (OUT / "ui.log").open("w") as log,
        display(log) as seat,
    ):
        test(Path(tmp), seat, log)
