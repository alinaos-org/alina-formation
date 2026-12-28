"""Select one earlier decision on a private seat. All tools are fixtures."""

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
from check_decision_handoff import NAME, OBJECTION, OUTCOME, TEXT, decision
from check_develop_ui import ready, submit
from check_local_ui import states
from check_native import Walkthrough
from check_scheduler import counts
from check_tasks_ui import shifted

OUT = ROOT / "target/decision-handoff-check"


def test(home, seat, log):
    profile = home / "profile"
    root = profile / "DATA/formation"
    db = root / "chats.sqlite3"
    check_live.setup(home, root.parent)
    env = host_env(seat, "gpui", profile)
    env.update(HOME=str(home), PATH=f"{home}:{env['PATH']}")
    check_local.call(env, op="rename_project", id=1, name="Queue service · Simulation")
    prior, record = decision(env, extra=False)
    (root / "claude/synthesis").write_text(
        "Add the attempt to the journal before sending, then simulate a crash."
    )

    def query(sql):
        with sqlite3.connect(db) as conn:
            return conn.execute(sql).fetchall()

    def capture(label):
        sleep(0.68)
        p.capture("context-" + label)
        print("Verified", label, flush=True)
        assert proc.poll() is None

    with process([*HOSTS["gpui"], "--develop"], env, log) as proc:
        p = Walkthrough(env, "gpui", proc)
        try:
            ready(p)
            p.shortcut("e")
            p.shortcut("d")
            sleep(0.55)
            p.type_text("transaction")
            p.shortcut("Return")
            capture("list")
            p.shortcut("1")
            capture("details")
            p.shortcut("1")
            p.shortcut("a")
            p.type_text("Do something else.")
            p.shortcut("Return")
            capture("denied")
            p.shortcut("r")
            p.shortcut("2")
            p.shortcut("a")
            p.press("BackSpace")
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "560x920")
            capture("narrow")
            p.shortcut("Return")
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
            capture("omitted")
            p.shortcut("s")
            p.until(
                lambda: len(query("select document from dev_tasks")) == 1,
                "save without attached decision",
                8,
            )
            task = query("select document from dev_tasks")[0][0]
            assert not any(x in task for x in (NAME, OUTCOME, OBJECTION))
            shifted(p, "d")
            p.shortcut("Return")
            capture("removed")
            p.press("Escape")
            p.shortcut("4")
            sleep(0.75)
            p.shortcut("h")
            sleep(0.7)
            p.shortcut("Home")
            sleep(0.4)
            p.press("Return")
            capture("saved")
            p.press("F9")
            capture("direct")
            p.shortcut("Return")
            capture("attached")
            p.shortcut("Return")
            capture("message")
            p.shortcut("u")
            sleep(1.2)
            p.shortcut("y")
            submit(p)
            assert counts(root) == [0] * 3 and states(db) == ["complete"]
            p.shortcut("e")
            submit(p)
            p.until(
                lambda: states(db) == ["complete"] * 2, "reviewed decision handoff", 14
            )
            capture("answer")
            assert counts(root) == [0, 1, 0]
            assert query("SELECT source_chat,revision FROM role_decisions") == [
                (prior["thread"], record["revision"])
            ]
            raw = query("select prompt from turns order by id desc limit 1")[0][0]
            ref = json.loads(raw)["decision"]
            assert (
                ref["conclusion"]["quote"] == OUTCOME
                and ref["dissent"]["quote"] == OBJECTION
                and ref["cites_unverified"]
            )
            assert NAME not in raw and TEXT not in raw
        except Exception:
            if proc.poll() is None:
                p.capture("context-failure")
            raise
    print(
        "Decision search, exact excerpt validation, omitted dissent, task boundary, F9, coverage and evidence gates, one simulated request passed."
    )


if __name__ == "__main__":
    OUT.mkdir(exist_ok=True, parents=True)
    check_native.OUT = OUT
    with (
        tempfile.TemporaryDirectory() as tmp,
        (OUT / "check.log").open("w") as log,
        display(log) as seat,
    ):
        test(Path(tmp), seat, log)
