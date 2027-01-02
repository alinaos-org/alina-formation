"""No personal profile or client. Exercise support summary shape and failure states."""

import json
import os
import sqlite3
import stat
import subprocess
import tempfile
from pathlib import Path

import check_local as local


def test(home):
    sentinel = "PRIVATE_MARKER_never_in_diagnostics"
    data = home / sentinel
    root = data / "formation"
    path = root / "chats.sqlite3"
    env = {
        "HOME": str(home),
        "XDG_DATA_HOME": str(data),
        "PATH": str(home),
        "OPENAI_API_KEY": sentinel,
        "ANTHROPIC_API_KEY": sentinel,
        "WAYLAND_DISPLAY": sentinel,
    }

    def run(*args, ok=True):
        p = subprocess.run(
            [local.WORKER, "--support", *args],
            env=env,
            capture_output=True,
            timeout=10,
            check=False,
        )
        assert (p.returncode == 0) == ok and not p.stderr
        assert sentinel.encode() not in p.stdout and str(home).encode() not in p.stdout
        return p.stdout

    def state(expected):
        result = json.loads(run())
        assert set(result) == {
            "format",
            "version",
            "os",
            "arch",
            "expected_schema",
            "database",
            "totals",
            "workbench",
            "upgrade_copies",
        }
        # Nothing here links a repository, so there is no second ledger.
        assert result["workbench"]["totals"] is None
        assert result["format"] == "formation-support/v1"
        assert result["database"] == expected, result
        if expected != "ready":
            assert result["totals"] is None
        return result

    state("missing")
    assert not data.exists()
    local.call(env, op="history", id=None)
    assert state("ready")["totals"]["chats"] == 0
    with sqlite3.connect(path) as db:
        db.execute(
            "INSERT INTO threads(title,model,digest) VALUES(?,?,?)", (sentinel,) * 3
        )
        db.execute(
            "INSERT INTO turns(thread,prompt,answer,state) VALUES(1,?,?,'streaming')",
            (sentinel,) * 2,
        )
        db.execute("UPDATE native_limits SET daily=0 WHERE origin='gemini'")
        db.execute("UPDATE projects SET name=?", (sentinel,))
    before = state("ready")
    assert before["totals"] == {
        "projects": 1,
        "chats": 1,
        "turns": 1,
        "incomplete_turns": 0,
        "active_or_unrecovered": 1,
        "decisions": 0,
        "missing_receipt_targets": 0,
        "unresolved_reservations": 0,
        "paused_clients": 1,
    }
    dest = home / (sentinel + ".json")
    run(dest)
    assert (
        json.loads(dest.read_bytes()) == before
        and stat.S_IMODE(dest.stat().st_mode) == 0o600
    )
    run(dest, ok=False)
    run(home / "bad.log", ok=False)
    link = home / "link.json"
    link.symlink_to(dest)
    run(link, ok=False)
    assert json.loads(dest.read_bytes()) == before
    assert not list(home.glob(".formation-support-*"))
    with sqlite3.connect(path) as db:
        assert db.execute("SELECT state FROM turns").fetchone() == ("streaming",)
        db.execute("PRAGMA user_version=99")
    state("newer_schema")
    with sqlite3.connect(path) as db:
        db.execute("PRAGMA user_version=16")
    state("older_schema")
    with sqlite3.connect(path) as db:
        assert db.execute("PRAGMA user_version").fetchone() == (16,)
        db.execute(f"PRAGMA user_version={before['expected_schema']}")
        db.execute("UPDATE native_limits SET queue_position=0")
    state("failed_checks")
    root.chmod(0o755)
    state("private_directory_required")
    root.chmod(0o700)
    moved = path.with_suffix(".real")
    path.rename(moved)
    path.symlink_to(moved)
    state("private_directory_required")
    path.unlink()
    path.write_bytes(os.urandom(512))
    path.chmod(0o600)
    state("unavailable")
    print(
        "Private support summary, no recovery side effects, aggregate allowlist, incompatible schemas, invalid order, corruption, symlinks and exclusive output passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        test(Path(tmp))
