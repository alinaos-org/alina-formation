"""Use one external tool by keyboard. No actual command or service is launched."""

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
from check_develop_ui import ready
from check_local_ui import states
from check_native import Walkthrough
from check_scheduler import counts

OUT = ROOT / "target/manual-check"
TEXT = """Keep one idempotency key per job. Record it before any dispatch.

After a crash, look up the key and keep the partial answer visible. When the provider has no lookup, mark the outcome uncertain.

A useful test stops the process just after it sends a request."""


def test(home, seat, log):
    profile = home / "profile"
    root = profile / "DATA/formation"
    db = root / "chats.sqlite3"
    check_live.setup(home, root.parent)
    marker = home / "used-tool"
    for name in ("codex", "claude", "agy", "grok", "cursor", "alina-task"):
        exe = home / name
        exe.write_text("#!/bin/sh\ntouch " + str(marker) + "\nexit 1\n")
        exe.chmod(0o700)
    env = host_env(seat, "gpui", profile)
    env.update(HOME=str(home), PATH=f"{home}:{env['PATH']}")
    check_local.call(env, op="create_project", name="Queue service · Simulation")

    def clipboard():
        return subprocess.check_output(
            ["wl-paste", "--no-newline"], env=env, timeout=6
        ).decode()

    def supply(text):
        subprocess.run(["wl-copy", text], env=env, timeout=6, check=True)

    with (
        process(["formation-test-pointer"], env, log),
        process([*HOSTS["gpui"], "--develop"], env, log) as proc,
    ):
        p = Walkthrough(env, "gpui", proc)

        def capture(name, delay=0.55):
            sleep(delay)
            p.capture("manual-" + name)
            assert not marker.exists() and counts(root) == [0] * 3
            print("Checked", name, flush=True)

        try:
            ready(p)
            p.shortcut("e")
            p.shortcut("k")
            capture("tools", 0.9)
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "620x770")
            capture("narrow")
            p.shortcut("l")
            p.type_text("unharnessed")
            capture("filter")
            p.shortcut("1")
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
            capture("brief")
            p.shortcut("Return")
            capture("review")
            p.shortcut("b")
            capture("waiting")
            sent = clipboard()
            assert json.loads(sent)["member"]["provider"] == "unharnessed"
            p.shortcut("v")
            p.shortcut("s")
            sleep(0.5)
            assert not states(db)
            supply("Authorization: Bearer example")
            p.shortcut("v")
            p.shortcut("s")
            sleep(0.4)
            assert not states(db)
            result = {
                "id": "abcd1234eeee",
                "backend": "claude-cli",
                "status": "done",
                "turns": 3,
                "tokens": 91,
                "answer": TEXT,
            }
            for denied in (
                result | {"status": "failed"},
                result | {"transcript": []},
                result | {"answer": "access_token=TEST"},
            ):
                supply(json.dumps(denied))
                p.shortcut("v")
                p.shortcut("s")
                sleep(0.3)
                assert not states(db)
            pasted = json.dumps(result)
            supply(pasted)
            p.shortcut("v")
            capture("paste")
            assert not states(db) and clipboard() == pasted
            p.press("Escape")
            sleep(0.4)
            p.shortcut("r")
            capture("resume")
            p.shortcut("s")
            p.until(lambda: states(db) == ["complete"], "saved imported reply", 10)
            capture("saved")
            p.tap("Open chat")
            capture("chat", 0.8)
            p.shortcut("d")
            sleep(0.4)
            p.type_text("Look up the original dispatch before retrying.")
            p.shortcut("s")

            def cited():
                with sqlite3.connect(db) as conn:
                    return conn.execute(
                        "SELECT count(*) FROM evidence JOIN decisions USING(thread) WHERE conclusion LIKE 'Look up%'"
                    ).fetchone() == (1,)

            p.until(cited, "manual answer cited", 8)
            capture("decision")
            p.press("F7")
            sleep(0.35)
            p.press("F8")
            capture("relay")
            p.shortcut("Return")
            capture("next")
            p.shortcut("b")
            sleep(0.5)
            assert clipboard() == pasted
            p.shortcut("e")
            p.shortcut("b")
            sleep(0.6)
            evidence = json.loads(clipboard())["evidence"]
            assert evidence["quote"] == TEXT and evidence["unverified_manual"]
            assert "abcd1234eeee" not in clipboard() and "claude-cli" not in clipboard()
            assert states(db) == ["complete"] and proc.poll() is None
        except Exception:
            if proc.poll() is None:
                p.capture("manual-failure")
            raise

    with sqlite3.connect(db) as conn:
        assert conn.execute("SELECT prompt,answer FROM turns").fetchall() == [
            (sent, TEXT)
        ]
        assert conn.execute("SELECT count(*) FROM live_routes").fetchone() == (0,)
        assert conn.execute("SELECT count(*) FROM turn_metrics").fetchone() == (0,)
    with process([*HOSTS["gpui"], "--develop"], env, log) as proc:
        p = Walkthrough(env, "gpui", proc)
        ready(p)
        p.shortcut("h")
        capture("recent", 0.8)
        assert states(db) == ["complete"]
    print(
        "Tool filtering, manual clipboard, private preview, same-message and credential denial, save, reviewed relay and restart without client calls passed."
    )


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    check_native.OUT = OUT
    with (
        tempfile.TemporaryDirectory() as tmp,
        (OUT / "desktop.log").open("w") as log,
        display(log) as seat,
    ):
        test(Path(tmp), seat, log)
