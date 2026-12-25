"""Exercise the packaged Mac ledger with a closed CLI fixture in an empty root."""

import base64
import errno
import hashlib
import json
import os
import re
import sqlite3
import subprocess
import tempfile
from contextlib import closing
from datetime import UTC, datetime, timedelta
from pathlib import Path
from time import monotonic, sleep

from bench import HOSTS
from check_isolation import isolated_root, store_path

AGENT = "bc-00000000-0000-0000-0000-000000000001"
CLI = "/run/current-system/sw/bin/grok"
SENTINEL = "synthetic-private-value"


def write(home, name, obj):
    if name in {"who", "usage", "meta"}:
        home = home / ".grok"
    (home / name).write_text(json.dumps(obj))


def setup(root, home, cmd, package):
    shell = (package / "bin/formation-desktop").read_text().splitlines()[0].split()[1]
    assert shell.startswith("/nix/store/") and shell.endswith("/bin/bash")
    assert "--unshare-all" in cmd and "--clearenv" in cmd
    (home / ".grok").mkdir(mode=0o700)
    (home / "private-project").touch()
    stub = root / "grok"
    stub.write_text(
        f"#!{shell}\n"
        + r"""
set -eu
[[ "$HOME" == /profile && "$PWD" == / && "$PATH" == /run/current-system/sw/bin ]] || exit 33
[[ -z "${XAI_API_KEY:-}" && -z "${GROK_API_KEY:-}" && -z "${HTTPS_PROXY:-}" ]] || exit 34
[[ "$GROK_AGENT_HOST_SOCKET" == /tmp/formation.sock && "$GROK_AGENT_HOST_EXECUTE_WORKFLOWS" == 0 ]] || exit 36
[[ ! -e /profile/private-project && ! -e /profile/DATA && -z "${DBUS_SESSION_BUS_ADDRESS:-}" ]] || exit 37
printf '%s\n' "$*" >> /profile/.grok/commands
case "$*" in
    --version) printf '%s\n' 'grok 2.0.15 (synthetic)' ;;
    'whoami --format json') printf '%s\n' "$(< /profile/.grok/who)" ;;
    'usage --json')
        if [[ -p /profile/.grok/hold ]]; then
            exec 9<>/profile/.grok/hold
            printf started >/profile/.grok/reading
            IFS= read -r -t 25 answer <&9 || exit 38
        fi
        printf '%s\n' "$(< /profile/.grok/usage)" ;;
    'cloud get --format json bc-00000000-0000-0000-0000-000000000001') printf '%s\n' "$(< /profile/.grok/meta)" ;;
    *) exit 35 ;;
esac
"""
    )
    stub.chmod(0o700)
    cmd.extend(["--ro-bind", stub, CLI])
    for key in ["XAI_API_KEY", "GROK_API_KEY", "HTTPS_PROXY"]:
        cmd.extend(["--setenv", key, SENTINEL])
    who = {
        "status": "authenticated",
        "isAuthenticated": True,
        "hasAccessToken": True,
        "hasRefreshToken": True,
        "userInfo": {
            "email": SENTINEL + "@example.invalid",
            "userId": 1256,
            "firstName": SENTINEL,
            "lastName": SENTINEL,
            "createdAt": "2000-01-01",
        },
    }
    reset = datetime.now(UTC) + timedelta(days=2)
    usage = {
        "status": "ok",
        "plan": "Premium",
        "period": "weekly",
        "usedPercent": 25,
        "resetsAt": reset.strftime("%Y-%m-%dT%H:%M:%SZ"),
        "payAsYouGo": {"mode": "off", "usedCents": 0},
        "partialFailure": None,
    }
    meta = {
        "id": AGENT,
        "status": "ACTIVE",
        "platform": "macos",
        "model": "grok-4.7",
        "name": SENTINEL,
    }
    for name, obj in [("who", who), ("usage", usage), ("meta", meta)]:
        write(home, name, obj)
    return who, usage, meta


def confirm(source):
    return {
        "source": source,
        "personal_account": True,
        "zero_credits": True,
        "paid_extras_off": True,
        "fixed_included_model": True,
        "empty_mac": True,
    }


def receipt(run):
    return {
        "v": 1,
        "source": run["source"],
        "request": run["key"]["id"],
        "xcode": "27.2",
        "device": "iPhone 17",
        "ios": "27.2",
        "result": "passed",
        "tests": 1,
        "cleaned": True,
        "screenshot_sha256": "a" * 64,
        "summary_sha256": "b" * 64,
    }


def inspect_script(package, script, state):
    # Parse the transfer without executing clipboard text.
    root = package / "share/formation/PocketCheck"
    assert script.startswith("python3 -I -B - <<'FORMATION_POCKET'\n")
    assert script.endswith("\nFORMATION_POCKET")
    assert state["current"]["key"]["id"] in script
    assert "root.mkdir(mode=0o700)" in script
    assert "except FileExistsError:" in script
    assert "('PocketCheck-' + request)" in script
    assert max(map(len, script.splitlines())) < 256
    decoded = {}
    for name, data in re.findall(
        r"\('([^']+)', base64\.b64decode\(\n(.*?),validate=True\)\)", script, re.DOTALL
    ):
        decoded[name] = base64.b64decode(
            "".join(re.findall(r"b'([a-zA-Z0-9+/=]+)'", data)), validate=True
        )
    assert len(decoded) == 6
    expected = {
        str(p.relative_to(root)): p.read_bytes() for p in root.rglob("*") if p.is_file()
    }
    assert decoded == expected
    manifest = "".join(
        f"{hashlib.sha256(b).hexdigest()}  {n}\n" for n, b in decoded.items()
    )
    assert hashlib.sha256(manifest.encode()).hexdigest() == state["source"]
    assert [(n, len(b)) for n, b in decoded.items()] == [
        tuple(p) for p in state["files"]
    ]
    for forbidden in [
        "git push",
        "git clone",
        "https://",
        "XAI_API_KEY",
        "grok cloud send",
        SENTINEL,
    ]:
        assert forbidden not in script
    compile(script.split("\n", 1)[1].rsplit("\n", 1)[0], "transfer", "exec")


def interrupt_read(cmd, worker, home, key):
    """Kill only the disposable namespace while the mock CLI owns a pipe."""
    fifo = home / ".grok/hold"
    os.mkfifo(fifo, 0o600)
    start = home / ".grok/reading"
    request = json.dumps({"v": 1, "key": key, "action": {"op": "check"}})
    with subprocess.Popen(
        [*cmd, worker, "--mac-lab"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    ) as probe:
        try:
            probe.stdin.write(request)
            probe.stdin.close()
            end = monotonic() + 8
            while not start.exists():
                assert probe.poll() is None and monotonic() < end, "missing native read"
                sleep(0.03)
        finally:
            probe.kill()
            probe.wait(timeout=5)
        assert probe.returncode != 0
        assert not probe.stdout.read()
    # A surviving descendant would keep the FIFO readable after the crash.
    end = monotonic() + 4
    while True:
        try:
            fd = os.open(fifo, os.O_WRONLY | os.O_NONBLOCK)
        except OSError as error:
            assert error.errno == errno.ENXIO
            break
        os.close(fd)
        assert monotonic() < end, "account helper survived"
        sleep(0.03)
    fifo.unlink()


def exercise(root):
    package = store_path(HOSTS["gpui"][0])
    home, cmd = isolated_root(root, package)
    who, usage, meta = setup(root, home, cmd, package)
    worker = package / "bin/formation-local"
    state = None

    def call(op, *, stale=None, fail=False, **fields):
        nonlocal state
        key = stale or (state and state["current"] and state["current"]["key"])
        p = subprocess.run(
            [*cmd, worker, "--mac-lab"],
            check=False,
            input=json.dumps({"v": 1, "key": key, "action": dict(op=op, **fields)}),
            text=True,
            capture_output=True,
            timeout=18,
        )
        assert SENTINEL not in p.stdout and SENTINEL not in p.stderr
        if fail:
            assert p.returncode != 0, (op, p.stdout[:80])
            return
        assert p.returncode == 0, (op, p.stdout[:120], p.stderr[:120])
        state = json.loads(p.stdout)
        assert state["v"] == 1
        if op not in {"issue", "transfer"}:
            assert state["copy"] is None
        return state["current"]

    call("read")
    assert not (home / ".grok/commands").exists() and not state["current"]
    call("read", prompt="denied", fail=True)
    first = call("prepare")
    permit = confirm(first["source"])
    write(
        home,
        "who",
        {
            "status": "unauthenticated",
            "isAuthenticated": False,
            "hasAccessToken": False,
            "hasRefreshToken": False,
            "message": "sign in",
        },
    )
    assert call("check")["check"]["state"] == "signed_out"
    assert "usage" not in (home / ".grok/commands").read_text()
    assert (
        call("issue", approval=permit)["phase"] == "prepared" and state["copy"] is None
    )
    write(home, "who", dict(who, authType="api_key"))
    assert call("check")["check"]["state"] == "subscription"
    write(home, "who", dict(who, isOrganization=True))
    assert call("check")["check"]["state"] == "identity"
    write(home, "who", who)
    for flag, bad, expected in [
        ("usedPercent", 100, "quota"),
        ("usedPercent", None, "incomplete"),
        ("autoTopUpEnabled", True, "extras"),
        ("prepaidBalanceCents", 1, "credits"),
        ("period", "monthly", "plan"),
        ("plan", "Plus", "plan"),
        ("payAsYouGo", {"mode": "unlimited", "usedCents": 0}, "unlimited"),
        ("partialFailure", "timeout", "incomplete"),
    ]:
        write(home, "usage", dict(usage, **{flag: bad}))
        assert call("check")["check"]["state"] == expected
    # A positive weekly allowance and zero paid cents don't identify top-up
    # state. An operator cannot override an unqualified unlimited response.
    write(
        home,
        "usage",
        dict(usage, payAsYouGo={"mode": "unlimited", "usedCents": 0}),
    )
    probe = subprocess.run(
        [*cmd, worker, "--grok-status"], check=True, capture_output=True, timeout=15
    )
    assert SENTINEL.encode() not in probe.stdout + probe.stderr
    check = json.loads(probe.stdout)
    assert check["automatic_dispatch"] is False
    assert check["check"]["state"] == "unlimited"
    assert check["check"]["extras"] == {
        "mode": "unlimited",
        "paid_use": False,
        "credit_balance": None,
        "auto_top_up": None,
        "on_demand": None,
    }
    call("check")
    assert call("issue", approval=permit)["phase"] == "prepared"
    assert state["copy"] is None
    before = state["current"]
    interrupt_read(cmd, worker, home, before["key"])
    assert call("read") == before
    (home / ".grok/usage").write_bytes(b"x" * 70000)
    assert call("check")["check"]["state"] == "unavailable"
    write(home, "usage", usage)
    assert call("check")["check"]["state"] == "needs_owner"
    call("issue", approval=dict(permit, zero_credits=False), fail=True)
    write(home, "who", dict(who, userInfo=dict(who["userInfo"], userId=1004)))
    assert (
        call("issue", approval=permit)["check"]["state"] == "changed"
        and state["copy"] is None
    )
    write(home, "who", who)
    ready = call("check")
    write(home, "usage", dict(usage, usedPercent=99.9))
    assert (
        call("issue", approval=permit)["check"]["state"] == "changed"
        and state["copy"] is None
    )
    write(home, "usage", usage)
    call("check")
    write(home, "usage", dict(usage, autoTopUpEnabled=True))
    assert (
        call("issue", approval=permit)["check"]["state"] == "extras"
        and state["copy"] is None
    )
    write(home, "usage", usage)
    call("check")
    call("issue", stale=ready["key"], approval=permit, fail=True)
    assert call("issue", approval=permit)["phase"] == "issued"
    assert state["copy"].startswith("Formation") and "SwiftUI" not in state["copy"]
    call("read")
    call("issue", approval=permit, fail=True)
    call("prepare", fail=True)
    call("link", agent="--help", fail=True)
    write(home, "meta", dict(meta, platform="ubuntu"))
    assert call("link", agent=AGENT)["status"] == "mismatch"
    write(home, "meta", meta)
    linked = call("link", agent=AGENT)
    assert linked["check"] is None and linked["phase"] == "linked"
    call("check")
    write(home, "meta", dict(meta, model="auto"))
    assert (
        call("transfer", approval=permit)["status"] == "mismatch"
        and state["copy"] is None
    )
    write(home, "meta", meta)
    transferred = call("transfer", approval=permit)
    assert transferred["phase"] == "transferred"
    inspect_script(package, state["copy"], state)
    call("read")
    call("transfer", approval=permit, fail=True)
    result = receipt(transferred)
    # Synthetic package checks. The existing desktop PNG is test data only.
    folder = home / "artifacts"
    folder.mkdir()
    png = (
        Path(__file__).resolve().parents[1] / "docs/previews/native-assistants.png"
    ).read_bytes()
    (folder / "screen.png").write_bytes(png)
    write(
        folder,
        "summary.json",
        {
            "result": "Passed",
            "totalTestCount": 1,
            "passedTests": 1,
            "failedTests": 0,
            "skippedTests": 0,
        },
    )
    result["screenshot_sha256"] = hashlib.sha256(png).hexdigest()
    result["summary_sha256"] = hashlib.sha256(
        (folder / "summary.json").read_bytes()
    ).hexdigest()
    write(folder, "receipt.json", result)
    call("match_files", directory="/profile/artifacts", fail=True)
    call("record", receipt=dict(result, request="0" * 32), fail=True)
    call("record", receipt=dict(result, unexpected="no"), fail=True)
    assert call("record", receipt=result)["receipt"] == result
    assert call("match_files", directory="/profile/artifacts")["files_match"]
    assert not call("match_files", directory="/profile/../profile/artifacts")[
        "files_match"
    ]
    (folder / "screen.png").rename(home / "original.png")
    os.symlink("/profile/original.png", folder / "screen.png")
    assert not call("match_files", directory="/profile/artifacts")["files_match"]
    (folder / "screen.png").unlink()
    (home / "original.png").rename(folder / "screen.png")
    write(folder, "summary.json", {"passedTests": 0})
    assert not call("match_files", directory="/profile/artifacts")["files_match"]
    call("stop_requested")
    write(home, "meta", dict(meta, status="FINISHED"))
    assert call("refresh")["phase"] == "stop_requested"
    call("confirm_included", fail=True)
    call("confirm_stopped")
    call("delete", fail=True)
    assert call("confirm_included")["phase"] == "reconciled"
    db = home / "DATA/formation/mac-lab.sqlite3"
    assert db.stat().st_mode & 0o777 == 0o600
    assert not (home / "DATA/formation/chats.sqlite3").exists()
    assert (
        SENTINEL.encode() not in db.read_bytes()
        and b"/profile/artifacts" not in db.read_bytes()
    )
    with closing(sqlite3.connect(db)) as sql:
        kinds = [
            row[0] for row in sql.execute("select kind from events order by revision")
        ]
        assert (
            kinds.count("terminal_released") == 1 and kinds.count("brief_released") == 1
        )
        assert kinds[-3:] == [
            "agent_checked",
            "owner_observed_stop",
            "owner_checked_included_only",
        ]
    call("delete")
    call("prepare")
    call("cancel")
    assert call("delete") is None
    assert set((home / ".grok/commands").read_text().splitlines()) == {
        "--version",
        "whoami --format json",
        "usage --json",
        "cloud get --format json " + AGENT,
    }
    db.unlink()
    os.symlink("/profile/.grok/usage", db)
    call("read", fail=True)
    assert json.loads((home / ".grok/usage").read_text()) == usage
    print(
        "PASS isolated subscription gates, interrupted check, helper exit, restart, replay, exact six-file transfer, shutdown, billing, deletion and symlink checks."
    )
    print("Synthetic CLI and receipt only. No provider, Mac or simulator contacted.")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        exercise(Path(tmp))
