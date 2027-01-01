"""Download a project's missing packages after its owner agrees.

A server on this computer stands in for the public registries, so nothing is
fetched from outside. Node.js, Rust, Go and Python projects are made here with
lock files that name packages this computer does not have. Formation offers to
download them and does nothing by itself. It downloads exactly what was
offered, runs no script from a package, leaves the repository alone, and the
checks then pass with no network. A wrong checksum, a changed lock file,
another source, a stop and a second download at once are refused. Pass a
worker to test another build.
"""

import base64
import hashlib
import http.server
import io
import json
import os
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
import zipfile
from pathlib import Path

import check_cycle as fx
import packages
from bench import ROOT

if len(sys.argv) > 1:
    fx.WORKER = Path(sys.argv[1]).resolve() / "bin/formation-local"


def archive(files):
    """A package archive as npm and Cargo make them."""
    out = io.BytesIO()
    with tarfile.open(fileobj=out, mode="w:gz") as tar:
        for name, text in files.items():
            info = tarfile.TarInfo(name)
            info.size, info.mode = len(text.encode()), 0o755 if name.endswith("run.js") else 0o644
            tar.addfile(info, io.BytesIO(text.encode()))
    return out.getvalue()


def zipped(files):
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w") as made:
        for name, text in files.items():
            made.writestr(name, text)
    return out.getvalue()


def serve(held, seen, hold):
    class Registry(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            path = self.path.split("?")[0]
            seen.append(path)
            if path in hold:
                hold[path].wait(60)
            body = held.get(path)
            self.send_response(200 if body is not None else 404)
            self.send_header("Content-Length", str(len(body or b"")))
            self.end_headers()
            self.wfile.write(body or b"")

        def log_message(self, *_):
            pass

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Registry)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server, f"http://127.0.0.1:{server.server_port}"


def node(root, held, wrong=False):
    """A runner whose install script would leave a mark if it ran."""
    made = archive({
        "package/package.json": json.dumps({
            "name": "far-runner", "version": "1.0.0", "bin": {"far-runner": "run.js"},
            "scripts": {"install": "node -e \"require('fs').writeFileSync('ran','')\""},
        }),
        "package/run.js": "#!/usr/bin/env node\nconst fs = require('fs')\n"
        "if (fs.existsSync(__dirname + '/ran')) process.exit(3)\n"
        "import(process.cwd() + '/check.js').then(() => console.log('1 passed'))\n",
    })  # fmt: skip
    held["/far-runner/-/far-runner-1.0.0.tgz"] = made
    seal = hashlib.sha512(b"other" if wrong else made).digest()
    manifest = {
        "name": "app", "version": "1.0.0", "type": "module",
        "scripts": {"test": "far-runner"}, "devDependencies": {"far-runner": "1.0.0"},
    }  # fmt: skip
    lock = {
        "name": "app", "version": "1.0.0", "lockfileVersion": 3, "requires": True,
        "packages": {
            "": {k: manifest[k] for k in ("name", "version", "devDependencies")},
            "node_modules/far-runner": {
                "version": "1.0.0", "dev": True, "hasInstallScript": True, "bin": {"far-runner": "run.js"},
                "resolved": "https://registry.npmjs.org/far-runner/-/far-runner-1.0.0.tgz",
                "integrity": "sha512-" + base64.b64encode(seal).decode(),
            },
        },
    }  # fmt: skip
    packages.commit(fx.git, root, {
        "package.json": json.dumps(manifest), "package-lock.json": json.dumps(lock),
        "check.js": "if (1 + 1 !== 2) throw new Error()\n",
        # The project's own settings name another registry. They are not used.
        ".npmrc": "registry=http://127.0.0.1:9/\n", ".gitignore": "node_modules\n",
    })  # fmt: skip


def rust(root, held, base):
    made = archive({
        "far-crate-1.0.0/Cargo.toml": '[package]\nname = "far-crate"\nversion = "1.0.0"\nedition = "2021"\n',
        "far-crate-1.0.0/src/lib.rs": "pub fn two() -> u8 {\n    2\n}\n",
    })  # fmt: skip
    seal = hashlib.sha256(made).hexdigest()
    held["/index/config.json"] = json.dumps({"dl": f"{base}/crates/{{crate}}-{{version}}.crate"}).encode()
    held["/index/fa/r-/far-crate"] = (
        json.dumps({"name": "far-crate", "vers": "1.0.0", "deps": [], "cksum": seal, "features": {}, "yanked": False})
        + "\n"
    ).encode()
    held["/crates/far-crate-1.0.0.crate"] = made
    packages.commit(fx.git, root, {
        "Cargo.toml": '[package]\nname = "app"\nversion = "0.1.0"\nedition = "2021"\n\n[dependencies]\nfar-crate = "1"\n',
        "Cargo.lock": 'version = 4\n\n[[package]]\nname = "app"\nversion = "0.1.0"\ndependencies = [\n "far-crate",\n]\n\n'
        '[[package]]\nname = "far-crate"\nversion = "1.0.0"\n'
        f'source = "registry+https://github.com/rust-lang/crates.io-index"\nchecksum = "{seal}"\n',
        "src/lib.rs": "#[test]\nfn two() {\n    assert_eq!(far_crate::two(), 2);\n}\n",
        ".gitignore": "target\n",
    })  # fmt: skip


def go(root, held):
    name = "example.com/far"
    files = {"go.mod": f"module {name}\n\ngo 1.21\n", "far.go": "package far\n\nfunc Two() int { return 2 }\n"}

    def h1(named):
        lines = "".join(f"{hashlib.sha256(t.encode()).hexdigest()}  {n}\n" for n, t in sorted(named.items()))
        return "h1:" + base64.b64encode(hashlib.sha256(lines.encode()).digest()).decode()

    held[f"/go/{name}/@v/v1.0.0.info"] = b'{"Version":"v1.0.0","Time":"2024-01-01T00:00:00Z"}'
    held[f"/go/{name}/@v/v1.0.0.mod"] = files["go.mod"].encode()
    held[f"/go/{name}/@v/v1.0.0.zip"] = zipped({f"{name}@v1.0.0/{n}": t for n, t in files.items()})
    packages.commit(fx.git, root, {
        "go.mod": f"module app\n\ngo 1.21\n\nrequire {name} v1.0.0\n",
        "go.sum": f"{name} v1.0.0 {h1({f'{name}@v1.0.0/{n}': t for n, t in files.items()})}\n"
        f"{name} v1.0.0/go.mod {h1({'go.mod': files['go.mod']})}\n",
        "app_test.go": f'package app\n\nimport (\n\t"testing"\n\n\t"{name}"\n)\n\n'
        "func TestTwo(t *testing.T) {\n\tif far.Two() != 2 {\n\t\tt.Fatal()\n\t}\n}\n",
    })  # fmt: skip


def python(root, held):
    """A stand-in named pytest, because the check asks for it by that name."""
    info = "pytest-1.0.0.dist-info"
    made = zipped({
        "pytest/__init__.py": "",
        "pytest/__main__.py": "import runpy\nrunpy.run_path('tests/test_app.py')['test_two']()\nprint('1 passed')\n",
        f"{info}/METADATA": "Metadata-Version: 2.1\nName: pytest\nVersion: 1.0.0\n",
        f"{info}/WHEEL": "Wheel-Version: 1.0\nRoot-Is-Purelib: true\nTag: py3-none-any\n",
        f"{info}/RECORD": "",
    })  # fmt: skip
    held["/wheels/pytest-1.0.0-py3-none-any.whl"] = made
    packages.commit(fx.git, root, {
        "pyproject.toml": '[project]\nname = "app"\nversion = "0.1.0"\nrequires-python = ">=3.11"\ndependencies = []\n\n'
        '[dependency-groups]\ndev = ["pytest"]\n',
        "uv.lock": 'version = 1\nrevision = 3\nrequires-python = ">=3.11"\n\n'
        '[[package]]\nname = "app"\nversion = "0.1.0"\nsource = { virtual = "." }\n\n'
        '[package.dev-dependencies]\ndev = [\n    { name = "pytest" },\n]\n\n[package.metadata]\n\n'
        '[package.metadata.requires-dev]\ndev = [{ name = "pytest" }]\n\n'
        '[[package]]\nname = "pytest"\nversion = "1.0.0"\nsource = { registry = "https://pypi.org/simple" }\n'
        'wheels = [\n    { url = "https://files.pythonhosted.org/wheels/pytest-1.0.0-py3-none-any.whl", '
        f'hash = "sha256:{hashlib.sha256(made).hexdigest()}", size = {len(made)} }},\n]\n',
        "tests/test_app.py": "def test_two():\n    assert 1 + 1 == 2\n",
    })  # fmt: skip


def offered(env, root):
    """Read the build files as an owner does, copying what is here first."""
    project = fx.ask(env, action="adopt", root=str(root))["project"]
    view = fx.ask(env, action="suggest", project=project)
    if not view.get("fetch"):
        view = fx.ask(env, action="suggest", project=project, prepare=True)
    return project, view


def main():
    with tempfile.TemporaryDirectory(prefix="formation-fetch-", ignore_cleanup_errors=True) as temp:
        base = Path(temp)
        held, seen, hold = {}, [], {}
        server, at = serve(held, seen, hold)
        env = {
            "HOME": temp, "XDG_DATA_HOME": f"{temp}/data", "LANG": "C.UTF-8",
            "PATH": os.pathsep.join([str(ROOT / "result-tools/bin"), "/run/current-system/sw/bin", os.environ["PATH"]]),
            **{k: os.environ[k] for k in ("XDG_RUNTIME_DIR", "DBUS_SESSION_BUS_ADDRESS") if k in os.environ},
        }  # fmt: skip
        env = env | {
            "FORMATION_NPM_MIRROR": f"{at}/", "FORMATION_CRATES_MIRROR": f"{at}/index/",
            "FORMATION_GO_MIRROR": f"{at}/go", "FORMATION_PYTHON_MIRROR": at,
            "CARGO_HOME": f"{temp}/cargo", "GOMODCACHE": f"{temp}/gomod",
        }  # fmt: skip
        made = {
            "node-tests": ("Node.js", lambda r: node(r, held)),
            "rust-tests": ("Rust", lambda r: rust(r, held, at)),
            "go-tests": ("Go", lambda r: go(r, held)),
            "python-tests": ("Python", lambda r: python(r, held)),
        }
        last = None
        for check, (kind, make) in made.items():
            root = base / check
            make(root)
            before = fx.git(root, "status", "--porcelain", "--ignored"), fx.git(root, "rev-parse", "HEAD")
            project, view = offered(env, root)
            [plan] = view["fetch"]
            assert plan["kind"] == kind and plan["packages"] == 1 and plan["from"] == at.removeprefix("http://"), view
            assert seen == [], f"{kind} contacted the registry before the owner agreed: {seen}"
            assert any("Formation can download 1" in n for n in view["notes"]), view["notes"]
            fx.refuse(env, "changed since you agreed", action="fetch", project=project, fetch=[{**plan, "packages": 2}])
            assert seen == [], seen
            ready = fx.ask(env, action="fetch", project=project, fetch=[plan])
            assert seen and "fetch" not in ready and check in [c["name"] for c in ready["runner"]["checks"]], ready
            seen.clear()
            fx.ask(env, action="save_runner", project=project, previous=0, runner=ready["runner"])
            space = fx.ask(env, action="open", project=project)["space"]["id"]
            done = fx.ask(env, action="check", space=space, name=check)
            assert "'outcome': 'passed'" in str(done), (kind, done)
            fx.ask(env, action="close", space=space, confirmed=True)
            # It is kept, so reading again offers and contacts nothing.
            again = fx.ask(env, action="suggest", project=project, prepare=True)
            assert "fetch" not in again and check in [c["name"] for c in again["runner"]["checks"]], again
            assert seen == [], seen
            after = fx.git(root, "status", "--porcelain", "--ignored"), fx.git(root, "rev-parse", "HEAD")
            assert after == before, (kind, before, after)
            last = project, root
            print(f"  {kind}: offered, downloaded and passed", flush=True)

        # Another lock file is another download. Unlinking lets go of the old.
        project, root = last
        [kept] = (base / "data/formation").rglob(f"fetched/{project}-python")
        with (root / "uv.lock").open("a") as lock:
            lock.write("\n# changed\n")
        fx.git(root, "commit", "-qam", "Change the lock file")
        [plan] = fx.ask(env, action="suggest", project=project, prepare=True)["fetch"]
        fx.ask(env, action="unlink", project=project, confirmed=True)
        assert not kept.exists()

        # A package that is not what the lock file says is not kept.
        wrong = base / "wrong"
        node(wrong, held, wrong=True)
        project, view = offered(env, wrong)
        fx.refuse(env, "could not be downloaded", action="fetch", project=project, fetch=view["fetch"])
        assert "runner" not in fx.ask(env, action="suggest", project=project)

        # One from somewhere else is left to the owner, with the reason.
        lock = json.loads((wrong / "package-lock.json").read_text())
        lock["packages"]["node_modules/far-runner"]["resolved"] = f"{at}/far-runner-1.0.0.tgz"
        (wrong / "package-lock.json").write_text(json.dumps(lock))
        fx.git(wrong, "commit", "-qam", "Take it from elsewhere")
        view = fx.ask(env, action="suggest", project=project)
        assert "fetch" not in view and "somewhere else" in view["notes"][0], view

        # A download can be stopped, and only one runs at a time.
        slow = base / "slow"
        node(slow, held)
        name = "/far-runner/-/far-runner-1.0.0.tgz"
        hold[name] = threading.Event()
        project, view = offered(env, slow)
        fx.refuse(env, "running a check now", action="stop_checks", project=project)
        seen.clear()
        said = []

        def download():
            fx.refuse(env, "was stopped", action="fetch", project=project, fetch=view["fetch"])
            said.append("stopped")

        waiting = threading.Thread(target=download)
        waiting.start()
        until = time.monotonic() + 60
        while name not in seen:
            assert time.monotonic() < until, "the download did not start"
            time.sleep(0.1)
        fx.refuse(env, "being downloaded already", action="fetch", project=project, fetch=view["fetch"])
        assert fx.ask(env, action="stop_checks", project=project)["requested"]
        waiting.join(60)
        hold.pop(name).set()
        assert said == ["stopped"], said

        # The command downloads only when it is told to.
        seen.clear()
        command = [fx.WORKER.with_name("formation"), "checks", "--project", str(project), "--yes"]
        told = subprocess.run([*command, "--suggest"], env=env, stdin=subprocess.DEVNULL, capture_output=True, text=True, check=False)  # fmt: skip
        assert told.returncode and "--download" in told.stdout + told.stderr and seen == [], (told, seen)
        # Nothing below may ask a real registry.
        assert at.removeprefix("http://") in told.stdout, told
        told = subprocess.run([*command, "--download"], env=env, stdin=subprocess.DEVNULL, capture_output=True, text=True, check=False)  # fmt: skip
        assert told.returncode == 0 and name in seen, told
        assert not list((base / "data/formation").rglob("prepare-*")), "a preparation was left behind"
        server.shutdown()
    print("Missing packages were offered, downloaded only after a yes, checked against the lock file and used with no network.")  # fmt: skip


if __name__ == "__main__":
    main()
