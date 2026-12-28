"""Bring four synthetic answers together, choose passages, and check one reviewed send."""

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
from check_develop import DRAFT, PLAN, command
from check_develop_compare_ui import FIRST, SECOND
from check_develop_ui import ready, submit
from check_native import Walkthrough
from check_role_review import pasted
from check_scheduler import counts, run

OUT = ROOT / "target/relay-check"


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
    _, req, key = command(env, draft | {"also": ["gemini"]})
    run(env, req, key)
    first = "Persist the request key and initial status in one transaction."
    pasted(
        env,
        draft | {"member": PLAN | {"provider": "unharnessed", "role": "Developer"}},
        first + "\n\nThen queue the job. Private note for the developer.",
    )
    pasted(
        env,
        draft | {"member": PLAN | {"provider": "grok_build", "role": "Tester"}},
        "Check that cancellation leaves a record. " * 24 + "\nRun a crash test.",
    )
    expected = [0, 1, 1]
    assert counts(root) == expected

    def query(sql):
        with sqlite3.connect(db) as con:
            return con.execute(sql).fetchall()

    def links():
        return query("select position,source_turn from role_passages order by position")

    with process([*HOSTS["gpui"], "--develop"], env, log) as proc:
        p = Walkthrough(env, "gpui", proc)

        def capture(name, delay=0.6):
            sleep(delay)
            assert proc.poll() is None and counts(root) == expected
            p.capture("relay-" + name)
            print("Verified", name, flush=True)

        def replace(text):
            p.shortcut("a")
            p.type_text(text)

        try:
            ready(p)
            p.shortcut("h")
            sleep(0.7)
            for n in "4231":
                p.shortcut(n)
            p.shortcut("Return")
            sleep(0.6)
            p.shortcut("j")
            capture("blocked")
            p.shortcut("e")
            capture("inputs")
            p.shortcut("j")
            capture("open")
            p.press("Escape")
            sleep(0.4)
            p.shortcut("j")
            sleep(0.45)
            p.shortcut("2")
            sleep(0.35)
            replace("Made up text.")
            p.shortcut("Return")
            capture("invalid")
            p.shortcut("r")
            sleep(0.35)
            replace(first)
            capture("selected")
            p.shortcut("4")
            sleep(0.35)
            p.shortcut("Page_Down")
            sleep(0.5)
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "760x780")
            capture("narrow")
            replace("Run a crash test.")
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
            sleep(0.5)
            p.shortcut("Return")
            capture("attached")
            p.shortcut("j")
            sleep(0.5)
            p.shortcut("2")
            sleep(0.35)
            replace("one transaction")
            p.press("Escape")
            sleep(0.45)
            p.shortcut("s")
            p.until(
                lambda: len(query("SELECT id FROM dev_tasks")) == 1, "saved task", 7
            )
            sleep(0.3)
            saved = query("SELECT document FROM dev_tasks")
            assert set(json.loads(saved[0][0])) == {"schema", "brief", "member"}
            assert len(saved) == 1 and all(
                t not in saved[0][0]
                for t in [
                    first,
                    "Private note",
                    "Run a crash test.",
                    "review_hash",
                ]
            )
            p.shortcut("Return")
            capture("review")
            p.shortcut("u")
            sleep(1.2)
            p.shortcut("y")
            submit(p)
            assert counts(root) == expected and not links()
            p.shortcut("e")
            capture("ready")
            submit(p)
            p.until(
                lambda: (
                    len(links()) == 4
                    and query("SELECT state FROM turns ORDER BY id DESC LIMIT 1")
                    == [("complete",)]
                ),
                "one synthetic reviewer",
                13,
            )
            expected[1] += 1
            capture("done")
            assert links() == [(0, 1), (1, 3), (2, 2), (3, 4)]
            packet = json.loads((root / "claude/requests").read_text().splitlines()[-1])
            data = json.loads(packet)
            assert data["member"]["role"] == "Reviewer"
            assert (
                "Private note" not in packet
                and "unharnessed" not in packet
                and "grok_build" not in packet
            )
            assert [p["quote"] for p in data["reply_review"]["passages"]] == [
                FIRST,
                first,
                SECOND,
                "Run a crash test.",
            ]
            assert not query("SELECT * FROM role_reviews") and query(
                "SELECT count(*) FROM role_runs"
            ) == [(4,)]
        except Exception:
            if proc.poll() is None:
                p.capture("relay-failure")
            raise
    print(
        "Four replies, changed and exact passages, section navigation, cancellation, local task, evidence and usage gates and one simulated reviewer passed."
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
