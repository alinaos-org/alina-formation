"""Exercise a fixed recovery check in an isolated, disposable Linux process.

The test takes no paths, programs or commands from a caller. Only the synthetic
policy and Formation's exported patch cross the namespace as data.
"""

import os
import select
import socket
import subprocess as sp
import tempfile
from contextlib import ExitStack
from pathlib import Path

from check_developer_case import POLICY, trial
from check_isolation import ROOT, TOOLS, closure, store_path

PYTHON = (ROOT / "result-tools/bin/python3").resolve(strict=True)
BWRAP = (TOOLS / "bin/bwrap").resolve(strict=True)

# A trusted invariant over three known JSON keys. Project code never runs.
PROBE = r"""
import errno
import json
import os
import resource
import signal
import socket
import subprocess
import sys
import time
from pathlib import Path

for key, limit in (
    (resource.RLIMIT_CORE, 0),
    (resource.RLIMIT_CPU, 4),
    (resource.RLIMIT_FSIZE, 65536),
    (resource.RLIMIT_NOFILE, 64),
    (resource.RLIMIT_AS, 268435456),
):
    resource.setrlimit(key, (limit, limit))
assert not set(os.environ).intersection(("HOME", "FORMATION_OUTER", "PATH"))
assert [name for _, name in socket.if_nameindex()] == ["lo"]
assert not any(
    Path(p).exists()
    for p in ("/home", "/run", "/proc", "/sys", "/root", "/tmp", "/etc/passwd")
)
assert set(Path("/input").iterdir()) == {Path("/input/policy"), Path("/input/diff")}
target = Path("/work/config/recovery.json")
target.parent.mkdir()
original = Path("/input/policy")
try:
    with original.open("ab"):
        raise AssertionError("Input unexpectedly writable")
except OSError as exc:
    assert exc.errno in (errno.EROFS, errno.EACCES)
mode, git, port = sys.argv[1:]
with socket.socket() as client:
    client.settimeout(1)
    assert client.connect_ex(("127.0.0.1", int(port))) in (
        errno.ECONNREFUSED,
        errno.ENETUNREACH,
    )

target.write_bytes(original.read_bytes())
if mode == "stop":
    if os.fork() == 0:
        os.setsid()
        signal.signal(signal.SIGTERM, signal.SIG_IGN)
        print("descendant ready", flush=True)
    time.sleep(40)
    sys.exit(1)
if mode != "before":
    result = subprocess.run(
        [git, "apply", "--no-index", "--whitespace=nowarn", "-"],
        input=Path("/input/diff").read_bytes(),
        env={
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_CONFIG_GLOBAL": "/dev/null",
            "GIT_ALLOW_PROTOCOL": "",
        },
        stderr=subprocess.DEVNULL,
        timeout=5,
        check=False,
    )
    if mode == "drift":
        assert result.returncode != 0 and target.read_bytes() == original.read_bytes()
        print("stale base refused")
        sys.exit(0)
    assert result.returncode == 0
policy = json.loads(target.read_bytes())
assert set(policy) == {"queued", "started", "completed"}
assert policy["queued"] == "wait" and policy["completed"] == "show"
if policy["started"] != "reconcile":
    assert policy["started"] == "retry"
    print("duplicate risk")
    sys.exit(3)
print("three states passed")
"""


def family(pid):
    children = Path(f"/proc/{pid}/task/{pid}/children").read_text().split()
    yield pid
    for child in children:
        yield from family(int(child))


def interrupt(proc, stack):
    assert select.select([proc.stdout], [], [], 8)[0], "No cancellation marker"
    assert os.read(proc.stdout.fileno(), 48) == b"descendant ready\n"
    # Pin process identities while the child and its detached descendant sleep.
    handles = []
    for pid in family(proc.pid):
        fd = os.pidfd_open(pid)
        stack.callback(os.close, fd)
        handles.append(fd)
    assert len(handles) >= 3
    proc.kill()
    proc.wait(5)
    assert all(select.select([fd], [], [], 3)[0] for fd in handles)
    assert select.select([proc.stdout], [], [], 1)[0] and not proc.stdout.read(1)
    print(
        f"Cancellation ended all {len(handles)} observed processes, including the detached child."
    )


def exercise(mode, source, patch, git, roots):
    args = [
        BWRAP,
        "--unshare-all",
        "--unshare-user",
        "--disable-userns",
        "--new-session",
        "--die-with-parent",
        "--clearenv",
        "--cap-drop",
        "ALL",
        "--dev",
        "/dev",
        "--size",
        "4194304",
        "--tmpfs",
        "/work",
        "--dir",
        "/input",
    ]
    for root in roots:
        args.extend(["--ro-bind", root, root])
    with ExitStack() as stack:
        # Positive control in the outer, loopback-only test namespace.
        listener = stack.enter_context(socket.socket())
        listener.bind(("127.0.0.1", 0))
        listener.listen(1)
        listener.settimeout(2)
        with socket.create_connection(listener.getsockname(), timeout=1):
            connection, _ = listener.accept()
            connection.close()
        fds = []
        for name, content in [("policy", source), ("diff", patch)]:
            assert 0 < len(content) < 4096
            stream = stack.enter_context(os.fdopen(os.memfd_create(name), "w+b"))
            stream.write(content)
            stream.seek(0)
            fd = stream.fileno()
            args.extend(["--ro-bind-data", str(fd), "/input/" + name])
            fds.append(fd)
        args.extend(
            [
                "--remount-ro",
                "/",
                "--chdir",
                "/work",
                "--",
                PYTHON,
                "-ISB",
                "-c",
                PROBE,
                mode,
                git,
                str(listener.getsockname()[1]),
            ]
        )
        with sp.Popen(
            args,
            stdin=sp.DEVNULL,
            stdout=sp.PIPE,
            pass_fds=fds,
            env={"HOME": "/unavailable", "FORMATION_OUTER": "test", "PATH": "/empty"},
        ) as proc:
            try:
                if mode == "stop":
                    interrupt(proc, stack)
                    return
                output, _ = proc.communicate(timeout=9)
                assert (proc.returncode, output) == {
                    "before": (3, b"duplicate risk\n"),
                    "after": (0, b"three states passed\n"),
                    "drift": (0, b"stale base refused\n"),
                }[mode], (mode, proc.returncode, output)
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.wait(5)
                assert not select.select([listener], [], [], 0)[0]


def test(home):
    trial(home)
    [export] = (home / "Downloads").glob("*.patch")
    original = home / "source/config/recovery.json"
    source, patch = original.read_bytes(), export.read_bytes()
    assert source == POLICY.encode()
    [git] = [
        Path(p) / "bin/git"
        for p in closure(store_path(ROOT / "result"))
        if "-git-minimal-" in p and (Path(p) / "bin/git").is_file()
    ]
    roots = closure(store_path(git), store_path(PYTHON))
    exercise("before", source, patch, git, roots)
    exercise("after", source, patch, git, roots)
    exercise("drift", source.replace(b"retry", b"stop"), patch, git, roots)
    exercise("stop", source, patch, git, roots)
    assert original.read_bytes() == source and export.read_bytes() == patch
    print(
        "Expected failure before the patch, passing controls after it, stale refusal, isolated loopback, unchanged source and export."
    )


if __name__ == "__main__":
    if not __debug__ or [name for _, name in socket.if_nameindex()] != ["lo"]:
        raise SystemExit("Use the offline regression runner without -O.")
    with tempfile.TemporaryDirectory() as tmp:
        test(Path(tmp))
