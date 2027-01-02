"""Disposable offline GPUI demo with invented history and temporary client stubs."""

import os
import shutil
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import check_live
import check_local
import check_local_history
from bench import HOSTS, host_env

MODELS = [
    ("ollama", check_local.MODEL["name"], check_local.MODEL["digest"]),
    ("codex", "codex-example", ""),
    ("claude_code", "claude-example", ""),
    ("gemini", check_live.GEMINI, ""),
]

TOPICS = [
    "an offline editor",
    "an event log",
    "a packet parser",
    "a metrics dashboard",
    "a light sensor",
    "a test harness",
    "an image cache",
    "a document viewer",
    "a note importer",
    "a weather station",
    "a map renderer",
    "a file index",
]


def examples(i):
    topic = TOPICS[i]
    return [
        ("math", f"What is {i + 12} * 9?"),
        ("research", f"Research options for {topic}."),
        ("writing", f"Draft an invitation to test {topic}."),
        ("code", f"Implement a Rust smoke test for {topic}."),
    ]


def seed(home):
    """Requires an empty temporary directory. Never point stubs at a personal profile."""
    if any(home.iterdir()):
        raise ValueError("Expected an empty temporary home")
    data = home / "profile/DATA"
    env = check_live.setup(home, data)
    check_local.call(env, op="history", id=None)
    path = data / "formation/chats.sqlite3"
    now = int(time.time())
    with sqlite3.connect(path) as db:
        db.execute("PRAGMA foreign_keys=ON")
        db.execute("UPDATE projects SET name='Synthetic lab' WHERE id=1")
        for i in range(len(TOPICS)):
            for j, (task, prompt) in enumerate(examples(i)):
                k = 4 * i + j
                created = now - (88 - k * 88 // 47) * 86400
                chat = db.execute(
                    "INSERT INTO threads(title,model,digest,created) VALUES(?,?,?,?)",
                    ("Demo · " + prompt, *MODELS[0][1:], created),
                ).lastrowid
                cited = []
                for lane, (origin, name, digest) in enumerate(MODELS):
                    stopped = (k, lane) in [(2, 2), (31, 0)]
                    fail = (
                        stopped
                        or k
                        in ([3, 9, 18, 22, 29, 33], [4, 13], [8, 25, 30], [10, 20, 35])[
                            lane
                        ]
                    )
                    state = "interrupted" if fail else "complete"
                    answer = "Synthetic example for the performance dashboard."
                    if task == "math":
                        answer = str((i + 12) * 9 + int(i < [4, 0, 2, 1][lane]))
                    if fail:
                        answer = ""
                    turn = db.execute(
                        "INSERT INTO turns(thread,prompt,answer,state,created) VALUES(?,?,?,?,?)",
                        (chat, prompt, answer, state, created),
                    ).lastrowid
                    db.execute(
                        """INSERT INTO live_routes(thread,position,turn,origin,model,digest,series,dispatch)
                        VALUES(?,?,?,?,?,?,?,'started')""",
                        (chat, lane, turn, origin, name, digest, chat),
                    )
                    pref = None
                    if not fail and (j == 3 or (k + lane) % 5):
                        good = (i + j * 3) % 12 < [6, 10, 9, 8][lane]
                        if j == 3:
                            good = lane in [2, 3] if i != 1 else lane == 1
                        pref = "useful" if good else "missed"
                    elapsed = (
                        [605, 1450, 3620, 2840][lane] + 19 * (k % 7) + 27 * (12 - i)
                    )
                    db.execute(
                        "INSERT INTO turn_metrics(turn,task,elapsed_ms,preference,revision,stopped) VALUES(?,?,?,?,?,?)",
                        (turn, task, elapsed, pref, int(pref is not None), stopped),
                    )
                    if not fail and (k + lane) % 4 in (1, 2):
                        cited.append((turn, len(answer.encode())))
                if cited and k % 3 == 0:
                    db.execute(
                        "INSERT INTO decisions(thread,revision,title,conclusion,dissent) VALUES(?,?,?,?,?)",
                        (
                            chat,
                            chat,
                            "Example decision",
                            "Test the proposed change.",
                            "Verify assumptions.",
                        ),
                    )
                    for position, (turn, size) in enumerate(cited):
                        db.execute(
                            "INSERT INTO evidence VALUES(?,?,?,0,?)",
                            (chat, position, turn, size),
                        )
        db.execute(
            "UPDATE decision_clock SET revision=(SELECT max(revision) FROM decisions)"
        )
        assert db.execute("PRAGMA foreign_key_check").fetchone() is None
    return env, path


if __name__ == "__main__":
    if [name for _, name in socket.if_nameindex()] != ["lo"]:
        raise SystemExit(
            "Run the demo in a private loopback-only network namespace. See README."
        )
    with tempfile.TemporaryDirectory() as tmp:
        home = Path(tmp)
        _, path = seed(home)
        # Keep normal provider executables outside the search path even if a
        # stub is missing. Use only the fixture clients and their launch tools.
        for tool in ("timeout", "unshare", "setpriv"):
            binary = shutil.which(tool)
            if not binary:
                raise SystemExit(f"Missing {tool} for the offline demo")
            (home / tool).symlink_to(Path(binary).resolve())
        (home / "python3").symlink_to(sys.executable)
        clean = {
            k: os.environ[k]
            for k in ["XDG_RUNTIME_DIR", "WAYLAND_DISPLAY", "LANG"]
            if k in os.environ
        }
        # A window check reads the demo over its own private session bus, and
        # names the graphics driver.
        if os.environ.get("FORMATION_TEST_ATSPI") == "1":
            clean |= {
                k: os.environ[k]
                for k in ("DBUS_SESSION_BUS_ADDRESS", "FORMATION_TEST_ATSPI", "VK_DRIVER_FILES")
                if k in os.environ
            }
        env = host_env(
            dict(clean, HOME=str(home), PATH=str(home)), "gpui", home / "profile"
        )
        server = check_local.fixture()
        try:
            server.multi = True
            local_project = check_local.call(
                env, op="create_project", name="Local pairs"
            )[-1]["project"]
            check_local_history.seed(
                env, path, [False, True] * 6, demo_project=local_project
            )
            changes = check_local.call(
                env, op="create_project", name="Changing leader"
            )[-1]["project"]
            check_local_history.seed(
                env, path, [False, True] * 24, demo_project=changes, reverse_after=24
            )
            check_local.call(env, op="select_project", id=1)
            server.seen.clear()
            print(
                "Synthetic lab. Press Ctrl+P for Performance or Ctrl+L to try routing. Closing discards this demo.",
                flush=True,
            )
            subprocess.run([*HOSTS["gpui"], "--local"], env=env, check=True)
        finally:
            server.shutdown()
            server.server_close()
