"""Read one local Git diff and attach two lines in a fake development session."""

import json
import sqlite3
import tempfile
from pathlib import Path
from time import sleep

import check_live
import check_local
import check_native
from bench import HOSTS, ROOT, display, host_env, process
from check_develop_ui import ready, submit
from check_local_ui import states
from check_native import Walkthrough
from check_scheduler import counts
from check_source_browser import project

OUT = ROOT / "target/source-browser-check"


def test(home, seat, log):
    checkout = project(home)
    profile = home / "profile"
    data = profile / "DATA"
    env_probe = check_live.setup(home, data)
    status = check_local.call(
        env_probe,
        op="develop",
        request={
            "action": "browse",
            "project": 1,
            "location": {"root": str(checkout), "changes": True},
        },
    )[-1]["view"]["listing"]
    assert status["entries"][1]["relative"] == "src/queue.rs"
    diff = check_local.call(
        env_probe,
        op="develop",
        request={
            "action": "read_file",
            "project": 1,
            "query": {
                "root": str(checkout),
                "relative": "src/queue.rs",
                "first": 1,
                "changes": True,
            },
        },
    )[-1]["view"]["page"]
    assert diff["text"].splitlines()[5].startswith("+")
    print("Pinned worker listed changes and loaded the selected file diff.", flush=True)
    store = data / "formation"
    db = store / "chats.sqlite3"
    env = host_env(seat, "gpui", profile)
    env.update(HOME=str(home), PATH=f"{home}:{env['PATH']}")
    with (
        process(["formation-test-pointer"], env, log),
        process([*HOSTS["gpui"], "--develop"], env, log) as proc,
    ):
        p = Walkthrough(env, "gpui", proc)

        def capture(name, delay=0.85):
            sleep(delay)
            p.capture("source-" + name)
            if name in ("diff", "selected", "small"):
                w, h = (800, 720) if name == "small" else (1440, 960)
                pixels = p.pixels(f"0,0 {w}x{h}")
                assert pixels.count(bytes.fromhex("16342e")) > 1000, (
                    "missing added line",
                    name,
                )
                assert pixels.count(bytes.fromhex("3d2429")) > 1000, (
                    "missing removed line",
                    name,
                )
            print("Verified frame", name, flush=True)

        try:
            p.until(lambda: db.exists() and db.stat().st_size > 0, "project opened", 15)
            ready(p)
            p.shortcut("l")
            p.type_text(
                "The queue must issue a unique slot for every job. Can this change return the same slot twice?"
            )
            p.shortcut("o")
            p.type_text(str(checkout))
            p.shortcut("Return")
            capture("tree")
            p.shortcut("g")
            capture("changes", 1)
            p.shortcut("2")
            capture("diff", 1)
            p.shortcut("i")
            capture("file")
            p.shortcut("f")
            p.type_text("saturating")
            p.shortcut("j")
            capture("find")
            p.shortcut("i")
            sleep(0.8)
            p.shortcut("l")
            p.shortcut("a")
            p.type_text("5-6")
            capture("selected")
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "800x720")
            capture("small")
            p.call("swaymsg", "output", "HEADLESS-1", "mode", "1440x960")
            sleep(0.5)
            p.shortcut("Return")
            capture("task")
            p.shortcut("Return")
            capture("review")
            p.press("Page_Down")
            capture("preview")
            assert not states(db) and counts(store) == [0, 0, 0]
            p.shortcut("u")
            sleep(1.6)
            p.shortcut("y")
            p.shortcut("e")
            capture("confirmed")
            submit(p)
            p.until(lambda: states(db) == ["complete"], "synthetic reply", 12)
            sleep(0.6)
            assert counts(store) == [0, 1, 0] and proc.poll() is None
        except Exception:
            if proc.poll() is None:
                p.capture("source-failure")
            raise
    with sqlite3.connect(db) as conn:
        prompt = conn.execute("SELECT prompt FROM turns").fetchone()[0]
        assert conn.execute("SELECT count(*) FROM source_spans").fetchone()[0] == 1
    assert json.loads((store / "claude/requests").read_text()) == prompt
    item = json.loads(prompt)["file"]
    assert item["lines"] == [5, 6] and "git_diff_sha256" in item
    assert (
        item["text"]
        == "-        self.next += 1;\n+        self.next = self.next.saturating_add(1);\n"
    ), item
    assert (
        "queue.rs" not in prompt
        and str(checkout) not in prompt
        and "same slot twice" in prompt
    )
    print(
        "Local project, Git changes, diff, search, two-line selection, narrow view and exact fake delivery passed."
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
