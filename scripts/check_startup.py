"""Upper bound from launch to verified text entry in a populated local project."""

import shutil
import sqlite3
import subprocess
import tempfile
from pathlib import Path
from statistics import median
from time import monotonic, sleep

import check_local as local
from accessible import display, ink
from bench import HOSTS, ROOT, host_env, process
from check_native import Walkthrough


TITLE = "Test conversation"


def seed(home):
    db = home / "DATA/formation/chats.sqlite3"
    local.call(
        {"HOME": str(home), "XDG_DATA_HOME": str(home / "DATA")}, op="history", id=None
    )
    with sqlite3.connect(db) as conn:
        conn.executemany(
            "INSERT INTO threads(title,model,digest) VALUES(?,?,?)",
            (
                (f"Test conversation {i}", local.MODEL["name"], local.MODEL["digest"])
                for i in range(500)
            ),
        )
        conn.executemany(
            "INSERT INTO turns(thread,prompt,answer,state) VALUES(?,?,?,'complete')",
            ((1 + i // 20, f"Question {i}", "Answer") for i in range(10000)),
        )
    conn.close()
    return db


def landmark(p, name):
    """Find a control by name once, then tell by its pixels alone if it is there."""
    p.until(lambda: p.shows(name) and p.focused(), name)
    sleep(0.4)
    region = p.region(name)
    sample = p.pixels(region)
    assert ink(sample) > 20, name
    return lambda: p.pixels(region) == sample


def locate(home, env, log):
    """Where the first saved title is drawn and the button that adds a project."""
    app = dict(host_env(env, "gpui", home), HOME=str(home))
    with process([*HOSTS["gpui"], "--local"], app, log) as proc:
        p = Walkthrough(app, "gpui", proc)
        p.until(lambda: p.shows(TITLE), "saved conversation")
        sleep(0.4)
        return p.region(TITLE), p.point(p.find("New project"))


def trial(home, env, log, places):
    title, new = places
    app = host_env(env, "gpui", home)
    app["HOME"] = str(home)
    with process(["formation-test-pointer"], env, log):
        start = monotonic()
        with process([*HOSTS["gpui"], "--local"], app, log) as proc:
            p = Walkthrough(app, "gpui", proc)

            def saved():
                return ink(p.pixels(title)) > 80

            ready = p.until(saved, "saved conversation title")
            for action in (
                ["set", *map(str, new)],
                ["press", "button1"],
                ["release", "button1"],
            ):
                subprocess.run(
                    ["swaymsg", "seat", "seat0", "cursor", *action],
                    check=True,
                    env=env,
                    stdout=log,
                    timeout=2,
                )
            subprocess.run(
                ["wtype", "-s", "60", "-k", "x", "-s", "20", "-k", "Return"],
                env=env,
                check=True,
                timeout=3,
            )
            with sqlite3.connect(home / "DATA/formation/chats.sqlite3") as db:
                end = p.until(
                    lambda: db.execute(
                        "SELECT 1 FROM projects WHERE name='x'"
                    ).fetchone(),
                    "persisted test key",
                )
            db.close()
            return round((ready - start) * 1000, 1), round((end - start) * 1000, 1)


if __name__ == "__main__":
    out = ROOT / "target/p1-bench"
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as folder, (out / "launch.log").open("w") as log:
        root = Path(folder)
        source = seed(root / "seed")
        with display(log) as env:
            places = locate(root / "seed", env, log)
        for fresh in (False, True):
            times = []
            for i in range(31):
                home = root / (f"fresh-{i}" if fresh else "reuse")
                # Keep desktop caches for reused trials. The database is reset every time.
                data = home / "DATA"
                if data.exists():
                    shutil.rmtree(data)
                db = data / "formation/chats.sqlite3"
                db.parent.mkdir(parents=True, mode=0o700)
                shutil.copy(source, db)
                with display(log) as env:
                    sample = trial(home, env, log, places)
                print("fresh" if fresh else "reuse", i, *sample, flush=True)
                if i > 0:
                    times.append(sample)
            for column in zip(*times):
                print("median", median(column), "p95", sorted(column)[28], flush=True)
