"""Keyboard from a role to two fixture clients, a citation and a third review."""

import json
import sqlite3
import tempfile
from pathlib import Path
from time import sleep

import check_live
import check_local
import check_native
from accessible import display
from bench import HOSTS, ROOT, host_env, process
from check_develop_ui import ready, submit
from check_local_ui import states
from check_native import Walkthrough
from check_scheduler import counts

OUT = ROOT / "target/develop-compare-check"
FIRST = """Use one idempotency key per user action. Write it to the journal before dispatch.

If the app restarts after sending a job, show the last known state and look up the key. A fresh key represents a separate operation.

Test a crash between dispatch and the first reply."""
SECOND = """Keep the partial response and mark the attempt as interrupted.

I would also test the case where the provider cannot look up the original request. The app should show that the outcome is unknown and leave the decision to retry with the user.

Document the difference between queued and started jobs."""


def test(home, seat, log):
    profile = home / "profile"
    root = profile / "DATA/formation"
    db = root / "chats.sqlite3"
    check_live.setup(home, root.parent)
    env = host_env(seat, "gpui", profile)
    env.update(HOME=str(home), PATH=f"{home}:{env['PATH']}")
    check_local.call(env, op="create_project", name="Queue service · Simulation")
    (root / "claude/synthesis").write_text(FIRST)
    (root / "antigravity/synthesis").write_text(SECOND)

    def saved():
        with sqlite3.connect(db) as conn:
            return conn.execute(
                "SELECT count(*) FROM evidence JOIN decisions USING(thread) WHERE conclusion LIKE 'Preserve partial%'"
            ).fetchone() == (2,)

    with process([*HOSTS["gpui"], "--develop"], env, log) as proc:
        p = Walkthrough(env, "gpui", proc)

        def capture(name, delay=0.6):
            sleep(delay)
            p.capture("compare-" + name)

        try:
            ready(p)
            p.shortcut("e")
            p.shortcut("m")
            capture("task")
            p.shortcut("Return")
            capture("review")
            submit(p)
            assert counts(root) == [0] * 3
            p.shortcut("u")
            sleep(1.2)
            p.shortcut("y")
            capture("confirmed")
            submit(p)
            p.until(lambda: states(db) == ["complete"] * 2, "both synthetic roles", 14)
            capture("answers")
            p.press("F10")
            capture("input-set")
            p.shortcut("j")
            capture("group")
            p.press("Escape")
            sleep(0.4)
            p.press("Escape")
            sleep(0.6)
            assert counts(root) == [0, 1, 1]
            p.shortcut("d")
            sleep(0.5)
            p.type_text(
                "Preserve partial replies. Never resend an uncertain job on restart."
            )
            capture("decision")
            p.shortcut("s")
            p.until(saved, "two cited role replies", 10)
            sleep(0.65)
            p.capture("compare-saved")
            p.press("F7")
            p.press("F7")
            p.press("F8")
            capture("handoff")
            p.shortcut("Return")
            capture("next")
            p.shortcut("u")
            sleep(1)
            p.shortcut("y")
            submit(p)
            assert counts(root) == [0, 1, 1]
            p.shortcut("e")
            submit(p)
            p.until(lambda: states(db) == ["complete"] * 3, "one new reviewed role", 14)
            capture("relayed")
            assert counts(root) == [0, 1, 2]
            p.shortcut("h")
            capture("history")
        except Exception:
            if proc.poll() is None:
                p.capture("compare-failure")
            raise

    with sqlite3.connect(db) as conn:
        turns = conn.execute(
            "select id,prompt,answer from turns order by id"
        ).fetchall()
        assert turns[0][1] == turns[1][1] and [t[2] for t in turns] == [
            FIRST,
            SECOND,
            SECOND,
        ]
        original = json.loads(turns[0][1])
        following = json.loads(turns[2][1])
        assert original["also"] == ["gemini"] and "also" not in following
        assert following["evidence"]["quote"] == SECOND
        assert FIRST not in turns[2][1] and following["member"]["role"] == "Developer"
        assert conn.execute(
            "select input_turn,destinations from role_runs order by thread"
        ).fetchall() == [(None, 2), (2, 1)]
    print(
        "Independent role comparison, cited decision, F7/F8 keyboard relay of one answer and new evidence confirmation passed."
    )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with (
        tempfile.TemporaryDirectory() as tmp,
        (OUT / "check.log").open("w") as log,
        display(log) as seat,
    ):
        test(Path(tmp), seat, log)
