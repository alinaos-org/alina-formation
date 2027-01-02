"""Test projects that use outside packages, copied offline into the Nix store.

Go, Python, Node.js and Rust projects are made here with the caches their own tools
would have left. Formation offers to copy the packages, grants nothing by
itself, and the checks then pass with no network. A link that leaves the
packages is not followed. Pass a worker to test another build.
"""

import http.server
import json
import os
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

import check_cycle as fx
import packages
from bench import ROOT

if len(sys.argv) > 1:
    fx.WORKER = Path(sys.argv[1]).resolve() / "bin/formation-local"
FOUND = {"go": "Go", "python": "Python", "node": "Node.js"}


def moved(env, base, project):
    """The command finds packages in folders the owner chose for a tool, and
    not only in the usual ones."""
    away = base / "elsewhere/pkg"
    away.mkdir(parents=True)
    (away / "mod").symlink_to(base / "gomod")
    env = {k: v for k, v in env.items() if k != "GOMODCACHE"}
    said = []
    for more in ({}, {"GOPATH": str(base / "elsewhere")}):
        done = subprocess.run(
            [fx.WORKER.with_name("formation"), "checks", "--suggest", "--packages", "--project", str(project), "--json"],
            env=env | more, stdin=subprocess.DEVNULL, capture_output=True, text=True, check=False,
        )  # fmt: skip
        said.append("this computer does not have" in done.stdout)
    assert said == [True, False], (said, done.stdout, done.stderr)


def library(env, base):
    """A Rust library that commits no lock file, as many do."""
    root = base / "rust"
    packages.rust(fx.git, root, "")
    project = fx.ask(env, action="adopt", root=str(root))["project"]
    offer = fx.ask(env, action="suggest", project=project)
    assert offer["prepare"] and "runner" not in offer and "no Cargo.lock" in offer["notes"][0], offer
    ready = fx.ask(env, action="suggest", project=project, prepare=True)
    assert ready["kinds"] == ["Rust"] and len(ready["notes"]) == 1, ready
    assert "versions Formation chose" in ready["notes"][0], ready
    assert not any("--locked" in check["argv"] for check in ready["runner"]["checks"]), ready
    fx.ask(env, action="save_runner", project=project, previous=0, runner=ready["runner"])
    space = fx.ask(env, action="open", project=project)["space"]["id"]
    for _ in range(2):
        # The lock file each check writes is dropped before the next one.
        done = fx.ask(env, action="check", space=space, name="rust-tests")
        assert "'outcome': 'passed'" in str(done), done
    fx.ask(env, action="close", space=space, confirmed=True)
    assert fx.git(root, "status", "--porcelain") == "" and not (root / "Cargo.lock").exists()

    # A crate this computer does not have is named as the reason.
    root = base / "rust-missing"
    packages.rust(fx.git, root, 'formation-no-such-crate = "1"\n')
    project = fx.ask(env, action="adopt", root=str(root))["project"]
    ready = fx.ask(env, action="suggest", project=project, prepare=True)
    assert "runner" not in ready and "not on this computer" in ready["notes"][0], ready


def compiled(env, base):
    """Compiled Python packages that ask for libraries from the system."""
    root = base / "compiled"
    packages.python(fx.git, root, Path(os.path.realpath(sys.executable)).parent)
    test = "import ctypes\n\ndef test_library():\n    assert ctypes.CDLL('libz.so.1').zlibVersion\n"
    (root / "tests/test_app.py").write_text(test)
    fx.git(root, "commit", "-qam", "Use a compiled library")
    [site] = (root / ".venv/lib").glob("python3*/site-packages")
    (site / "fast.so").write_bytes(packages.library(["libz.so.1", "libc.so.6", "libformation-none.so.1"]))
    project = fx.ask(env, action="adopt", root=str(root))["project"]
    ready = fx.ask(env, action="suggest", project=project, prepare=True)
    # The one library this computer's Python lacks is named, and only that one.
    [note] = ready["notes"]
    assert "ask for libformation-none.so.1, which" in note, note
    runner = ready["runner"]
    place = Path(runner["env"]["LD_LIBRARY_PATH"])
    assert [p.name for p in place.iterdir()] == ["libz.so.1"], list(place.iterdir())
    assert any((place / "libz.so.1").resolve().is_relative_to(r) for r in runner["roots"]), runner["roots"]
    bare = {**runner, "env": {k: v for k, v in runner["env"].items() if k != "LD_LIBRARY_PATH"}}
    for previous, (grant, wanted) in enumerate(((runner, "passed"), (bare, "failed"))):
        fx.ask(env, action="save_runner", project=project, previous=previous, runner=grant)
        space = fx.ask(env, action="open", project=project)["space"]["id"]
        done = fx.ask(env, action="check", space=space, name="python-tests")
        assert f"'outcome': '{wanted}'" in str(done), (wanted, done)
        fx.ask(env, action="close", space=space, confirmed=True)


def already(env, base):
    """Tests that fail before anyone changes anything are found and left out."""

    def adopt(name, files):
        root = base / name
        packages.commit(fx.git, root, files)
        project = fx.ask(env, action="adopt", root=str(root))["project"]
        runner = fx.ask(env, action="suggest", project=project)["runner"]
        fx.refuse(env, "Grant this project's checks first", action="set_aside", project=project)
        fx.ask(env, action="save_runner", project=project, previous=0, runner=runner)
        return root, project, runner

    def test(name, body):
        return f"#[test]\nfn {name}() {{\n    {body}\n}}\n"

    manifest = '[package]\nname = "app"\nversion = "0.1.0"\nedition = "2021"\n'
    files = {
        "Cargo.toml": manifest,
        "Cargo.lock": 'version = 4\n\n[[package]]\nname = "app"\nversion = "0.1.0"\n',
        "src/lib.rs": test("adds", "assert_eq!(1 + 1, 2);") + test("broken_here", "assert_eq!(1, 2);"),
        # Cargo stops at the first group that fails, so this one shows later.
        "tests/more.rs": test("holds", "assert!(true);") + test("broken_there", "panic!();"),
        ".gitignore": "target\n",
    }
    root, project, granted = adopt("failing", files)
    offer = fx.ask(env, action="set_aside", project=project)
    tests = {c["name"]: c["argv"] for c in offer["runner"]["checks"]}
    before = {c["name"]: c["argv"] for c in granted["checks"]}
    assert tests["rust-tests"] == [*before["rust-tests"], "--", "--skip=broken_here", "--skip=broken_there"], tests
    assert {**tests, "rust-tests": 0} == {**before, "rust-tests": 0}, "another check changed"
    assert "Without 2 tests that already fail" in offer["notes"][0] and "will not see" in offer["notes"][0], offer
    # Trying grants nothing and leaves nothing behind.
    held = fx.ask(env, action="runner", project=project)
    assert held["revision"] == 1 and held["runner"] == granted, held
    assert fx.ask(env, action="desk", project=project)["spaces"] == [], "the copy was left"
    assert fx.git(root, "status", "--porcelain") == ""
    fx.ask(env, action="save_runner", project=project, previous=1, runner=offer["runner"])
    again = fx.ask(env, action="set_aside", project=project)
    assert "runner" not in again and "The granted tests pass" in again["notes"][0], again

    # A failure that names no test is reported, and the check stays as it is.
    _, project, _ = adopt("unbuilt", {**files, "src/lib.rs": "fn broken( {}\n"})
    offer = fx.ask(env, action="set_aside", project=project)
    assert "runner" not in offer and "names no test" in offer["notes"][0], offer

    # A trial can be stopped from anywhere. It then proposes nothing.
    slow = test("waits", "std::thread::sleep(std::time::Duration::from_secs(300));")
    _, project, _ = adopt("slow", {**files, "src/lib.rs": slow})
    fx.refuse(env, "running a check now", action="stop_checks", project=project)
    said = []

    def attempt():
        fx.refuse(env, "Stopped on request", action="set_aside", project=project)
        said.append(True)

    trial = threading.Thread(target=attempt)
    trial.start()
    for _ in range(200):
        time.sleep(0.1)
        spaces = fx.ask(env, action="desk", project=project)["spaces"]
        if spaces and "running" in str(fx.ask(env, action="results", space=spaces[0]["id"])):
            break
    time.sleep(1)
    assert fx.ask(env, action="stop_checks", project=project)["requested"]
    trial.join(60)
    assert said and not trial.is_alive(), "the trial did not stop"
    assert fx.ask(env, action="desk", project=project)["spaces"] == [], "the stopped copy was left"


def scripted(env, base):
    """Node.js tests that already fail are left out through the test script."""

    def adopt(name, script, files):
        root = base / name
        manifest = json.dumps({"name": "app", "scripts": {"test": script}})
        packages.commit(fx.git, root, {"package.json": manifest, **files})
        project = fx.ask(env, action="adopt", root=str(root))["project"]
        offer = fx.ask(env, action="suggest", project=project)
        fx.ask(env, action="save_runner", project=project, previous=0, runner=offer["runner"])
        return root, project

    tests = (
        "const { test } = require('node:test')\nconst same = require('node:assert').equal\n"
        "test('adds', () => same(1 + 1, 2))\ntest('old (x)', () => same(1, 2))\n"
        "test('outer', async (t) => { await t.test('inner', () => same(1, 2)) })\n"
    )
    root, project = adopt("scripted", "node --test", {"app.test.js": tests})
    offer = fx.ask(env, action="set_aside", project=project)
    [check] = offer["runner"]["checks"]
    skip = "--test-skip-pattern="
    assert check["argv"] == ["npm", "test", "--", f"{skip}/^old \\(x\\)$/", f"{skip}/^inner$/"], offer
    assert "Without 2 tests that already fail" in offer["notes"][0], offer
    # The proposal is read again as it is once it is granted.
    fx.ask(env, action="save_runner", project=project, previous=1, runner=offer["runner"])
    again = fx.ask(env, action="set_aside", project=project)
    assert "The granted tests pass" in again["notes"][0], again
    # A test that breaks later is still noticed.
    space = fx.ask(env, action="open", project=project)["space"]
    edit = {"edit": "write", "path": "app.test.js", "text": tests.replace("1 + 1", "1 + 2")}
    change = {"schema": "formation.change/1", "parent": space["head"], "summary": "Break it", "edits": [edit]}
    fx.ask(env, action="apply", space=space["id"], change=change)
    done = fx.ask(env, action="check", space=space["id"], name="node-tests")
    assert "'outcome': 'failed'" in str(done), done
    fx.ask(env, action="close", space=space["id"], confirmed=True)
    assert fx.git(root, "status", "--porcelain") == ""

    # A script of the project's own takes no such words, so nothing is guessed.
    _, project = adopt("own-runner", "node run.js", {"run.js": "process.exit(1)\n"})
    offer = fx.ask(env, action="set_aside", project=project)
    assert "runner" not in offer and "runs one of those directly" in offer["notes"][0], offer


def vendored(env, base):
    """A Go project that commits its packages needs none from this computer."""
    root = base / "vendored"
    name = "example.invalid/greeting"
    files = {
        "go.mod": f"module example.invalid/app\n\ngo 1.21\n\nrequire {name} v1.0.0\n",
        "vendor/modules.txt": f"# {name} v1.0.0\n## explicit; go 1.21\n{name}\n",
        f"vendor/{name}/greeting.go": 'package greeting\n\nfunc Hello() string { return "hello" }\n',
        "app_test.go": 'package app\n\nimport (\n\t"testing"\n\n\tgreeting "example.invalid/greeting"\n)\n\nfunc TestHello(t *testing.T) {\n\tif greeting.Hello() != "hello" {\n\t\tt.Fatal("wrong")\n\t}\n}\n',
    }
    packages.commit(fx.git, root, files)
    project = fx.ask(env, action="adopt", root=str(root))["project"]
    offer = fx.ask(env, action="suggest", project=project)
    assert offer["kinds"] == ["Go"] and not offer["notes"] and not offer["prepare"], offer
    fx.ask(env, action="save_runner", project=project, previous=0, runner=offer["runner"])
    space = fx.ask(env, action="open", project=project)["space"]["id"]
    for check in offer["runner"]["checks"]:
        done = fx.ask(env, action="check", space=space, name=check["name"])
        assert "'outcome': 'passed'" in str(done), (check["name"], done)
    fx.ask(env, action="close", space=space, confirmed=True)


def cmake(env, base):
    """A C project with CTest is configured, built and tested, and tests that
    already fail are found by name."""
    root = base / "cmake"
    top = (
        "cmake_minimum_required(VERSION 3.19)\nproject(app C)\nenable_testing()\nadd_executable(app app.c)\n"
        'add_test(NAME adds COMMAND app 2)\nadd_test(NAME "c++ (old)" COMMAND app 3)\n'
    )
    files = {"CMakeLists.txt": top, "app.c": "int main(int n, char **v) { return v[1][0] != '2'; }\n"}
    packages.commit(fx.git, root, files)
    project = fx.ask(env, action="adopt", root=str(root))["project"]
    offer = fx.ask(env, action="suggest", project=project)
    assert offer["kinds"] == ["CMake"] and not offer["notes"], offer
    fx.ask(env, action="save_runner", project=project, previous=0, runner=offer["runner"])
    ready = fx.ask(env, action="set_aside", project=project)
    [check] = ready["runner"]["checks"]
    assert check["argv"][-2:] == ["-E", "^(c\\+\\+ \\(old\\))$"], ready
    fx.ask(env, action="save_runner", project=project, previous=1, runner=ready["runner"])
    space = fx.ask(env, action="open", project=project)["space"]
    done = fx.ask(env, action="check", space=space["id"], name="cmake-tests")
    assert "'outcome': 'passed'" in str(done), done
    # The build folder is kept, and a change is still built and noticed.
    edit = {"edit": "write", "path": "app.c", "text": "int main(void) { return 1; }\n"}
    change = {"schema": "formation.change/1", "parent": space["head"], "summary": "Break it", "edits": [edit]}
    fx.ask(env, action="apply", space=space["id"], change=change)
    done = fx.ask(env, action="check", space=space["id"], name="cmake-tests")
    assert "'outcome': 'failed'" in str(done) and "adds" in str(done), done
    fx.ask(env, action="close", space=space["id"], confirmed=True)
    assert fx.git(root, "status", "--porcelain") == ""

    root = base / "cmake-untested"
    packages.commit(fx.git, root, {**files, "CMakeLists.txt": top.replace("enable_testing()", "# enable_testing()")})
    project = fx.ask(env, action="adopt", root=str(root))["project"]
    offer = fx.ask(env, action="suggest", project=project)
    assert "runner" not in offer and "does not turn on CTest" in offer["notes"][0], offer


def fetches(env, base):
    """Reading a project's Nix shell asks the network for nothing, even when
    the shell names something that is not here."""
    asked = []

    class Answer(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            asked.append(self.path)
            self.send_error(404)

        do_HEAD = do_GET

        def log_message(self, *_):
            pass

    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Answer) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        address = f"http://127.0.0.1:{server.server_port}/absent.tar.gz"
        root = base / "shell"
        flake = f'{{ inputs.absent.url = "tarball+{address}"; outputs = {{ absent, ... }}: absent; }}\n'
        packages.commit(fx.git, root, {"flake.nix": flake, "go.mod": "module a\n\ngo 1.21\n"})
        project = fx.ask(env, action="adopt", root=str(root))["project"]
        ready = fx.ask(env, action="suggest", project=project, prepare=True)
        server.shutdown()
    assert "development shell could not be read" in ready["notes"][0], ready
    assert ready["kinds"] == ["Go"] and not asked, asked


def main():
    with tempfile.TemporaryDirectory(prefix="formation-packages-") as folder:
        base = Path(folder)
        data = base / "data"
        data.mkdir(mode=0o700)
        env = {
            "HOME": str(base),
            "XDG_DATA_HOME": str(data),
            "LANG": "C.UTF-8",
            "PATH": os.pathsep.join([str(ROOT / "result-tools/bin"), "/run/current-system/sw/bin", os.environ["PATH"]]),
            "GOMODCACHE": str(base / "gomod"),
            "CARGO_HOME": str(base / "cargo"),
        }
        tools = fx.ask(env, action="toolchain", programs=["cargo", "rustc", "go", "npm", "node", "python3", "sh", "env", "ctest", "cmake", "make", "cc"])
        packages.go(fx.git, base / "go", base / "gomod")
        packages.python(fx.git, base / "python", Path(os.path.realpath(sys.executable)).parent)
        packages.node(fx.git, base / "node")
        absent = {"go": {"go"}, "node": {"npm", "node"}, "python": set()}
        tested = []
        for name, kind in FOUND.items():
            if absent[name] & set(tools["missing"]):
                print(f"SKIPPED {kind}: its tools are not in this computer's Nix store")
                continue
            project = fx.ask(env, action="adopt", root=str(base / name))["project"]
            fx.refuse(env, "already linked", action="adopt", root=str(base / name))
            offer = fx.ask(env, action="suggest", project=project)
            assert offer["prepare"] and "runner" not in offer, offer
            assert "Nothing is downloaded" in offer["notes"][0], offer
            ready = fx.ask(env, action="suggest", project=project, prepare=True)
            assert ready["kinds"] == [kind] and not ready["prepare"] and not ready["notes"], ready
            # Nothing is granted by looking or by copying.
            assert fx.ask(env, action="runner", project=project)["revision"] == 0
            if name == "go":
                moved(env, base, project)
                assert fx.ask(env, action="runner", project=project)["revision"] == 0
            runner = ready["runner"]
            links = sorted((data / "formation/workbench/packages").glob(f"{project}-*"))
            assert len(links) == 1 and str(links[0].resolve()) in runner["roots"], links
            if name == "python":
                assert not (links[0].resolve() / "secret").is_symlink(), "a link out of the packages was kept"
                assert (links[0].resolve() / "greeting.py").is_file()
            fx.ask(env, action="save_runner", project=project, previous=0, runner=runner)
            space = fx.ask(env, action="open", project=project)["space"]["id"]
            for check in runner["checks"]:
                done = fx.ask(env, action="check", space=space, name=check["name"])
                assert "'outcome': 'passed'" in str(done), (check["name"], done)
                tested.append(check["name"])
            # The copy is what makes them pass.
            bare = {**runner, "env": {k: v for k, v in runner["env"].items() if k not in ("PYTHONPATH", "GOPROXY")}}
            bare.pop("modules", None)
            fx.ask(env, action="save_runner", project=project, previous=1, runner=bare)
            # A new copy, because Go keeps passed results in this one's cache.
            fx.ask(env, action="close", space=space, confirmed=True)
            space = fx.ask(env, action="open", project=project)["space"]["id"]
            done = fx.ask(env, action="check", space=space, name=runner["checks"][0]["name"])
            assert "'outcome': 'failed'" in str(done), done
            fx.ask(env, action="close", space=space, confirmed=True)
            assert fx.git(base / name, "status", "--porcelain") == ""
        if {"cargo", "rustc"} & set(tools["missing"]):
            print("SKIPPED Rust: its tools are not in this computer's Nix store")
        else:
            library(env, base)
            already(env, base)
            tested.append("rust-tests")
        if {"npm", "node"} & set(tools["missing"]):
            print("SKIPPED Node.js test scripts: Node.js is not in this computer's Nix store")
        else:
            scripted(env, base)
            tested.append("node-tests with a test script")
        compiled(env, base)
        tested.append("python-tests with a compiled package")
        if "go" not in tools["missing"]:
            vendored(env, base)
            tested.append("go-tests with a vendor folder")
            fetches(env, base)
        if {"ctest", "cmake", "make", "cc"} & set(tools["missing"]):
            print("SKIPPED CMake: its tools are not in this computer's Nix store")
        else:
            cmake(env, base)
            tested.append("cmake-tests")
        assert not list((data / "formation/workbench").glob("prepare-*")), "a preparation folder was left behind"
        subprocess.run(["chmod", "-R", "u+rwX", str(base)], check=True)
    assert "python-tests" in tested
    print(f"Outside packages were copied offline and these checks passed with no network: {', '.join(tested)}. Tests that already failed were left out only in a proposal.")


if __name__ == "__main__":
    main()
