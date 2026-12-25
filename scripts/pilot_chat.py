"""Open one empty native chat for the attended separate-chat baseline on Linux."""

import argparse
import json
import os
import secrets
import sqlite3
import subprocess
import sys
import tempfile
from contextlib import closing, contextmanager
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MODEL = "gemini-4-hydrogen-medium"


def local_settings(root, provider):
    # A direct conversation takes place outside the worker. Do not open
    # it when there is a local limit it cannot enforce for each message.
    path = root / "chats.sqlite3"
    if root.is_symlink() or path.is_symlink() or root.stat().st_mode & 0o077:
        raise ValueError("Select a private Formation profile.")
    with closing(sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)) as db:
        db.execute("PRAGMA trusted_schema=OFF")
        rows = db.execute(
            """SELECT blocked, daily, reserve_pct FROM native_limits
               CROSS JOIN native_policy WHERE origin=?""",
            (provider,),
        ).fetchall()
    if rows != [(0, None, 0)]:
        raise ValueError("Separate chats cannot enforce the active limits or pause.")


def preflight(root, provider, env):
    local_settings(root, provider)
    request = {
        "op": "check_usage",
        "claude": provider == "claude_code",
        "gemini": provider == "gemini",
        "codex": False,
    }
    check = subprocess.run(
        [ROOT / "result/bin/formation-local"],
        input=json.dumps({"v": 1, "command": request}).encode(),
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        timeout=35,
        env=env,
        check=True,
    )
    results = [json.loads(line) for line in check.stdout.splitlines()]
    if (
        len(results) != 2
        or results[0].get("event") != "plan"
        or results[0].get("origin") != provider
        or results[1].get("event") != "usage_checked"
    ):
        raise ValueError("No single matching subscription check.")
    status = results[0]["status"]
    if provider == "claude_code":
        if status["kind"] != "claude" or status.get("limited") is not False:
            raise ValueError("Claude is unavailable or limited.")
    elif provider == "gemini":
        remaining = status.get("minimum_remaining")
        if not (
            status["kind"] == "gemini"
            and status.get("available") is True
            and type(remaining) is int
            and 0 < remaining <= 100
        ):
            raise ValueError("Unable to confirm included Gemini allowance.")
    else:
        raise ValueError("Unsupported baseline.")
    local_settings(root, provider)


@contextmanager
def text_agent(home):
    folder = home
    for piece in (".gemini", "config", "agents"):
        folder = folder / piece
        folder.mkdir(mode=0o700, exist_ok=True)
        if folder.is_symlink() or folder.stat().st_mode & 0o022:
            raise ValueError("Unsafe agent directory.")
    name = "pilot-text-" + secrets.token_hex(12)
    file = folder / f"{name}.md"
    spec = (
        f"---\nname: {name}\ndescription: Answer a self-contained question in plain text.\n"
        "excludeDefaultComponents: true\ntools: []\n---\n"
        "Answer the user's question directly in plain text. Do not use tools.\n"
    ).encode()
    with file.open("xb") as stream:
        stream.write(spec)
        inode = os.fstat(stream.fileno())
    try:
        yield name
    finally:
        if (
            file.exists()
            and os.path.samestat(inode, file.lstat())
            and file.read_bytes() == spec
        ):
            file.unlink()


def open_chat(provider):
    if not (sys.stdin.isatty() and sys.stdout.isatty()):
        raise ValueError("Run from an attended terminal. No prompt input is accepted.")
    os.umask(0o077)
    data = Path(os.environ.get("XDG_DATA_HOME") or Path.home() / ".local/share")
    if not data.is_absolute():
        raise ValueError("Select an absolute data directory.")
    root = data / "formation"
    env = {
        "HOME": str(Path.home()),
        "XDG_DATA_HOME": str(data),
        "PATH": os.pathsep.join(p for p in os.get_exec_path() if os.path.isabs(p)),
        "LANG": "C.UTF-8",
        "TERM": os.environ.get("TERM", "xterm"),
    }
    preflight(root, provider, env)
    print(
        "Separate chat. Check the account, model and included allowance before pasting. Decline any paid option or tool request.",
        flush=True,
    )
    if provider == "claude_code":
        print(
            "Run /usage first. Require usage credits off and verify the original model.",
            flush=True,
        )
        return subprocess.call([ROOT / "scripts/claude_profile.sh", "open"], env=env)
    home = root / "antigravity"
    if (
        home.is_symlink()
        or home.stat().st_mode & 0o077
        or home.stat().st_uid != os.getuid()
    ):
        raise ValueError("Gemini requires a private native profile.")
    env.update(HOME=str(home))
    env.pop("XDG_DATA_HOME")
    settings = json.dumps(
        {
            "useG1Credits": False,
            "toolPermission": "request-review",
            "allowNonWorkspaceAccess": False,
            "permissions": {
                "deny": [
                    "command(*)",
                    "read_file(*)",
                    "write_file(*)",
                    "read_url(*)",
                    "mcp(*)",
                    "execute_url(*)",
                    "download_url(*)",
                ]
            },
        }
    )
    print(
        "Use Gemini 4 Hydrogen Medium with credit fallback off. Stop if the session differs.",
        flush=True,
    )
    with (
        text_agent(home) as name,
        tempfile.TemporaryDirectory(prefix="pilot-chat-") as work,
    ):
        return subprocess.call(
            [
                "agy",
                "--no-server",
                "--agent",
                name,
                "--model",
                MODEL,
                "--sandbox",
                "--settings",
                settings,
            ],
            cwd=work,
            env=env,
        )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("provider", choices=["claude", "gemini"])
    args = parser.parse_args()
    try:
        sys.exit(open_chat("claude_code" if args.provider == "claude" else "gemini"))
    except (
        OSError,
        sqlite3.Error,
        ValueError,
        TypeError,
        KeyError,
        AttributeError,
        subprocess.SubprocessError,
    ):
        sys.exit(
            "Baseline unavailable. Use a private terminal, check subscription limits, login and coverage. No automatic retry."
        )
