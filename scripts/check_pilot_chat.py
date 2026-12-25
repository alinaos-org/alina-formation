"""Check empty standalone chats with a private pseudoterminal and fake clients."""

import os
import pty
import subprocess
import sys
import tempfile
from pathlib import Path

import check_live
import check_scheduler as scheduler
from check_local import ROOT

CLAUDE = """
    if "--session-id" in a:
        assert a[:-1]==["--safe-mode","--tools","","--strict-mcp-config","--no-chrome","--permission-mode","dontAsk","--session-id"]
        assert sys.stdin.isatty() and sys.stdout.isatty()
        (root/"interactive").touch()
        sys.exit()
"""
GEMINI = """
    if "--input-format" not in a:
        assert a==["--no-server","--agent",flag("--agent"),"--model","gemini-4-hydrogen-medium","--sandbox","--settings",flag("--settings")]
        assert sys.stdin.isatty() and sys.stdout.isatty() and not list(Path.cwd().iterdir())
        assert not opts["allowNonWorkspaceAccess"] and opts["toolPermission"]=="request-review"
        spec=root/".gemini/config/agents"/(flag("--agent")+".md")
        assert "tools: []" in spec.read_text() and not (spec.stat().st_mode & 0o077)
        (root/"interactive").touch()
        sys.exit(1 if (root/"crash").exists() else 0)
"""


def run(home):
    data = home / "DATA"
    env = check_live.setup(home, data)
    root = data / "formation"
    command = [sys.executable, "-B", ROOT / "scripts/pilot_chat.py"]
    for name, prefix, extra in (
        ("claude", '    assert "-p" in a', CLAUDE),
        ("agy", '    assert "--sandbox" in a', GEMINI),
    ):
        assert check_live.CLIENT.count(prefix) == 1
        (home / name).write_text(check_live.CLIENT.replace(prefix, extra + prefix))
    before = scheduler.policy(env)
    assert before["starts"] == [0, 0, 0]
    first, second = root / "claude", root / "antigravity"

    def launch(provider, ok=False):
        fd, terminal = pty.openpty()
        try:
            call = subprocess.run(
                [*command, provider],
                env=env,
                stdin=terminal,
                stdout=terminal,
                stderr=subprocess.PIPE,
                timeout=12,
                check=False,
            )
            assert (call.returncode == 0) == ok, call.stderr
            assert b"PRIVATE_SENTINEL" not in call.stderr
            if ok:
                message = os.read(fd, 4096)
                assert (
                    b"Separate chat." in message and b"PRIVATE_SENTINEL" not in message
                )
        finally:
            os.close(fd)
            os.close(terminal)

    for args in (["gemini"], ["claude", "unrequested argument"], ["codex"]):
        assert subprocess.run(
            [*command, *args],
            env=env,
            input=b"never send",
            capture_output=True,
            timeout=6,
            check=False,
        ).returncode
    for home_dir, name, fault in (
        (first, "claude", "deny"),
        (second, "gemini", "deny"),
        (second, "gemini", "ambiguous-login"),
        (second, "gemini", "signed-out"),
    ):
        (home_dir / fault).touch()
        launch(name)
        (home_dir / fault).unlink()
    settings = second / ".gemini/antigravity-cli/settings.json"
    settings.parent.mkdir(parents=True)
    settings.write_text('{"useG1Credits":true}')
    launch("gemini")
    assert settings.read_text() == '{"useG1Credits":true}'
    settings.unlink()
    assert not list(root.glob("*/interactive"))
    launch("claude", True)
    launch("gemini", True)
    for directory in (first, second):
        marker = directory / "interactive"
        assert marker.is_file()
        marker.unlink()
    (second / "crash").touch()
    launch("gemini")
    (second / "interactive").unlink()
    assert not list((second / ".gemini/config/agents").iterdir())
    (second / "crash").unlink()
    assert scheduler.policy(env) == before
    scheduler.save(env, daily=[None, 0, 0])
    launch("claude")
    launch("gemini")
    assert not list(root.glob("*/interactive")) and not list(root.glob("*/requests"))
    print(
        "Native baseline terminal, no prompt arguments, no inherited API keys, client checks, credit veto, pauses and agent cleanup passed with fixtures."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        run(Path(tmp))
