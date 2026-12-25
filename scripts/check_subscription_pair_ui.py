"""Exercise subscription drafts in the packaged GPUI app on a private Wayland seat."""

import json
import sqlite3
import subprocess as sp
import tempfile
from pathlib import Path
from time import sleep

import check_live
import check_local
import check_native
import review_pilot
from bench import HOSTS, display, host_env, process
from check_isolation import menu_commands, store_path
from check_local_ui import OUT, live_controls, states
from check_native import Walkthrough
from check_scheduler import counts


def blank_comparison(home, log, seat):
    """Open the menu action with no draft or saved project. No implicit probes."""
    profile = home / "profile"
    data = profile / "DATA"
    check_live.setup(home, data)
    env = host_env(seat, "gpui", profile)
    env.update(HOME=str(home), PATH=f"{home}:{env['PATH']}")
    root = data / "formation"
    path = root / "chats.sqlite3"
    # The fixture logs every invocation including status calls.
    for client in ("claude", "agy", "codex"):
        exe = home / client
        exe.write_text(
            exe.read_text().replace(
                "root=Path.home()", "root=Path.home()\n(root/'opened').touch()"
            )
        )
    launch = menu_commands(store_path(HOSTS["gpui"][0]))["Action Subscriptions"]
    invalid = sp.run(
        [*launch, "--live"], env=env, capture_output=True, timeout=6, check=False
    )
    assert invalid.returncode == 2 and not path.exists()
    server = check_local.fixture()
    try:
        with (
            process(["formation-test-pointer"], env, log),
            process(launch, env, log) as proc,
        ):
            p = Walkthrough(env, "gpui", proc)

            def selected():
                return all(
                    bytes.fromhex("80e0c7") in p.pixels(f"{x},535 220x36")
                    for x in (862, 1157)
                )

            p.until(selected, "blank subscription pair", 12)
            sleep(0.4)
            p.capture("sub-menu")
            assert not list(root.glob("*/opened")) and not server.seen
            assert not states(path)
            p.type_text("A private test question")
            row, ready = live_controls(p)
            p.click(1365, 366)
            p.until(lambda: len(list(root.glob("*/opened"))) == 2, "selected clients")
            assert {file.parent.name for file in root.glob("*/opened")} == {
                "claude",
                "antigravity",
            }
            sleep(0.4)
            assert not ready() and counts(root) == [0, 0, 0] and not server.seen
            p.click(390, row)
            p.until(ready, "initial two-model confirmation", 8)
            p.press("Escape")
            sleep(0.3)
            p.shortcut("l")
            p.until(selected, "blank pair after cancelling", 12)
            assert not ready() and counts(root) == [0, 0, 0] and not server.seen
            print(
                "Subscription launcher, explicit checks, no local discovery, cancelled consent and no prompts passed."
            )
    finally:
        server.shutdown()
        server.server_close()


def exercise(home, log, seat):
    profile = home / "profile"
    check_live.setup(home, profile / "DATA")
    root = profile / "DATA/formation"
    path = root / "chats.sqlite3"
    env = host_env(seat, "gpui", profile)
    env["HOME"] = str(home)
    env["PATH"] = f"{home}:{env['PATH']}"
    check_local.call(env, op="create_project", name="Pilot rehearsal")
    folder = home / "private"
    review_pilot.prepare(folder)
    sp.run(
        [
            "python3",
            "-B",
            str(review_pilot.ROOT / "scripts/review_pilot.py"),
            str(folder),
            "--subscription-draft",
            "1",
            "--project",
            "Pilot rehearsal",
        ],
        check=True,
        env=env,
        timeout=6,
        stdout=log,
        stderr=log,
    )
    file = folder / "01-draft.json"
    draft = json.loads(file.read_bytes())
    question = (folder / "01-question.txt").read_text().rstrip("\n")
    assert question == draft["prompt"] and draft["project"] != 1
    for extra in (
        {"included_only_confirmed": True},
        {"path": "some-file"},
        {"prompt": "/usage"},
        {"project": 0},
        {"prompt": "x" * 6145},
    ):
        invalid = sp.run(
            [*HOSTS["gpui"], "--subscription-draft"],
            check=False,
            input=json.dumps(draft | extra).encode(),
            env=env,
            timeout=6,
            capture_output=True,
        )
        assert invalid.returncode == 2 and question.encode() not in invalid.stderr
    launch = [
        "bash",
        "-c",
        'exec "$1" --subscription-draft < "$2"',
        "bash",
        HOSTS["gpui"][0],
        file,
    ]
    # A project change between preparation and launch must discard the text.
    stale = home / "stale.json"
    stale.write_text(json.dumps(draft | {"project": 1}))
    with process([*launch[:-1], stale], env, log) as proc:
        p = Walkthrough(env, "gpui", proc)
        sleep(1.5)
        assert proc.poll() is None
        p.capture("sub-stale")
        assert not any(counts(root)) and not states(path)
        assert bytes.fromhex("80e0c7") not in p.pixels("862,618 215x31")
    with (
        process(["formation-test-pointer"], env, log),
        process(launch, env, log) as proc,
    ):
        p = Walkthrough(env, "gpui", proc)
        p.until(
            lambda: bytes.fromhex("80e0c7") in p.pixels("862,618 215x31"),
            "Claude selected for the matching project",
            12,
        )
        sleep(1.2)
        assert proc.poll() is None
        p.capture("sub-draft")
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "931x1116")
        sleep(0.35)
        p.capture("sub-draft-tiled")
        p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
        sleep(0.35)
        assert counts(root) == [0] * 3 and states(path) == []
        p.click(1364, 448)
        sleep(0.65)
        p.capture("sub-usage")
        assert counts(root) == [0] * 3 and states(path) == []

        row, ready = live_controls(p)
        p.click(393, row)
        p.capture("sub-ready")
        p.until(ready, "renewed confirmation after Assistants", 8)
        p.shortcut("5")
        sleep(0.25)
        p.capture("sub-assistants")
        assert not ready()
        p.press("Escape")
        sleep(0.3)
        assert not ready() and counts(root) == [0] * 3
        p.click(393, row)
        p.until(ready, "renewed confirmation after reselecting a provider", 8)
        p.click(983, 637)
        p.click(983, 637)
        p.until(lambda: not ready(), "selection clears consent")
        p.click(392, row)
        p.until(ready, "renewed confirmation after editing and undo", 8)
        p.click(419, 246)
        p.type_text("x")
        p.shortcut("z")
        p.until(lambda: not ready(), "editing clears consent")
        p.click(1342, row)
        assert counts(root) == [0] * 3 and states(path) == []
        p.click(390, row)
        assert ready()
        p.click(1342, row)
        p.until(
            lambda: states(path) == ["complete"] * 2, "two subscription replies", 12
        )
        sleep(0.5)
        p.capture("sub-pair")
        assert counts(root) == [0, 1, 1]
        for client in ("claude", "antigravity"):
            assert (root / client / "requests").read_text().splitlines() == [
                json.dumps(question)
            ]
        region = "266,334 1090x212"
        answers = p.pixels(region)
        # The question takes a second line with the clean guest's DejaVu
        # fonts. Locate the control in the first or second expected row.
        toggles = [
            y
            for y in (253, 281)
            if sum(r > 140 for r in p.pixels(f"264,{y - 3} 110x7")[::3]) > 100
        ]
        assert len(toggles) == 1, toggles
        p.click(317, toggles[0])
        p.until(lambda: p.pixels(region) != answers, "expanded source text")
        p.click(317, toggles[0])
        p.until(lambda: p.pixels(region) == answers, "collapsed source text")
        p.shortcut("d")
        sleep(0.4)
        p.capture("sub-decision")
        p.type_text("Preserve the relevant evidence.")
        p.shortcut("s")

        def saved():
            with sqlite3.connect(path) as db:
                return db.execute(
                    "SELECT count(*) FROM evidence JOIN decisions USING(thread) WHERE conclusion = ?",
                    ("Preserve the relevant evidence.",),
                ).fetchone() == (2,)

        p.until(saved, "one saved decision")
        sleep(0.3)
        p.capture("sub-saved")
        p.press("F10")
        sleep(0.75)
        p.capture("sub-inputs")
        p.shortcut("j")
        sleep(0.45)
        p.capture("sub-passages")
        p.shortcut("Return")
        sleep(0.5)
        p.shortcut("s")

        def local_only():
            with sqlite3.connect(path) as db:
                return db.execute("SELECT count(*) FROM dev_tasks").fetchone() == (1,)

        p.until(local_only, "local review brief", 8)
        with sqlite3.connect(path) as db:
            (document,) = db.execute("SELECT document FROM dev_tasks").fetchone()
            assert json.loads(document)["member"]["role"] == "Reviewer"
            assert question[:32] not in document and "reply_review" not in document
            assert db.execute("SELECT count(*) FROM role_runs").fetchone() == (0,)
        p.shortcut("Return")
        sleep(0.65)
        p.capture("sub-new-review")
        assert saved()
        assert counts(root) == [0, 1, 1]
        print(
            "Draft validation, no automatic sends, confirmation reset on selection and edit, equal prompts, both replies, decision save and F10 review without a third request passed."
        )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with (
        tempfile.TemporaryDirectory() as tmp,
        (OUT / "sub-ui.log").open("w") as log,
        display(log) as seat,
    ):
        blank_comparison(Path(tmp) / "blank", log, seat)
        exercise(Path(tmp), log, seat)
