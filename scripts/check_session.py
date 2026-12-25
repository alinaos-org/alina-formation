"""Exercise the local session launcher under signals with a disposable stand-in."""

import os
import shutil
import signal
import socket
import subprocess
import tempfile
from pathlib import Path
from time import monotonic, sleep

ROOT = Path(__file__).resolve().parents[1]

DAEMON = """#!/usr/bin/env python3
import os, signal,sys
from pathlib import Path
from http.server import BaseHTTPRequestHandler, HTTPServer

if sys.argv[1] == 'create':
    sys.exit(0)
assert sys.argv[1:] == ['serve']
assert os.environ['OLLAMA_NO_CLOUD']=='1'
assert Path.home().parent == Path(os.environ['TMPDIR'])
assert not any(os.environ.get(k) for k in ('OLLAMA_API_KEY','ALL_PROXY','HTTPS_PROXY'))
mode=os.environ['CHECK_CASE']
def stop(*args):
    if mode=='ignore':
        return
    if mode=='group':
        signal.signal(signal.SIGTERM,signal.SIG_IGN)
        # Only signal a private session belonging to this test. The launcher
        # runs in its own session even when testing an old helper.
        assert os.getsid(0) in (os.getpid(),os.getppid())
        assert os.getpgrp()==os.getsid(0)
        os.killpg(os.getpgrp(),signal.SIGTERM)
    sys.exit(0)
signal.signal(signal.SIGTERM,stop)
Path('service').write_text(f'{os.getpid()} {os.getsid(0)}')
class Status(BaseHTTPRequestHandler):
    def do_GET(self):
        assert self.path=='/api/status'
        self.send_response(200)
        self.end_headers()
        self.wfile.write(b'{"cloud":{"disabled":true}}')
HTTPServer(('127.0.0.1',11434),Status).serve_forever()
"""

TEST = """from pathlib import Path
import os,time
mode=os.environ["CHECK_CASE"]
Path("running").touch()
if mode in ("INT","TERM","HUP"):
    time.sleep(0.5)
if mode=="error":
    raise SystemExit(23)
"""


def write(p, text):
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(text)
    p.chmod(0o700)


def run(home, mode, expected):
    launcher = home / "scripts/local_session.sh"
    launcher.parent.mkdir()
    shutil.copy2(ROOT / "scripts/local_session.sh", launcher)
    write(home / "result/bin/formation-local", "#!/bin/sh\nexit 1\n")
    write(
        home / "result-converter/bin/formation-convert",
        '#!/usr/bin/env bash\necho test > "$2"\n',
    )
    write(home / "result-ollama/bin/ollama", DAEMON)
    write(home / "scripts/check_local.py", TEST)
    model = home / "snapshot"
    for name in (
        "config.json",
        "tokenizer.json",
        "tokenizer_config.json",
        "model.safetensors",
    ):
        write(model / name, "test")
    tmp = home / "disposable"
    tmp.mkdir()
    env = {
        "HOME": str(home),
        "PATH": os.environ["PATH"],
        "TMPDIR": str(tmp),
        "CHECK_CASE": mode,
        "LANG": "C.UTF-8",
    }
    with subprocess.Popen(
        ["bash", launcher, "--isolated", "test", model, ""],
        cwd=home,
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        start_new_session=True,
    ) as p:
        try:
            if mode in ("INT", "TERM", "HUP"):
                end = monotonic() + 8
                while (
                    not (home / "running").exists()
                    and p.poll() is None
                    and monotonic() < end
                ):
                    sleep(0.02)
                assert (home / "running").exists()
                p.send_signal(getattr(signal, "SIG" + mode))
            out, err = p.communicate(timeout=12)
            pid, sid = map(int, (home / "service").read_text().split())
            assert p.returncode == expected, (mode, p.returncode, out, err)
            assert sid == pid and sid != p.pid, (mode, pid, sid, p.pid)
            assert not Path(f"/proc/{pid}").exists()
            assert not list(tmp.iterdir())
            assert b"Local Qwen3 ready" in out
            assert (b"grace period" in err) == (mode == "ignore")
            assert all(p.read_text() == "test" for p in model.iterdir())
            print(mode, expected, "private service stopped and original inputs intact")
        finally:
            if p.poll() is None:
                p.kill()
                p.wait(timeout=4)


if __name__ == "__main__":
    if not __debug__ or [n for _, n in socket.if_nameindex()] != ["lo"]:
        raise SystemExit("Use a private loopback-only network and enable assertions.")
    for mode, expected in [
        ("group", 0),
        ("error", 23),
        ("HUP", 129),
        ("INT", 130),
        ("TERM", 143),
        ("ignore", 1),
    ]:
        with tempfile.TemporaryDirectory() as root:
            run(Path(root), mode, expected)
