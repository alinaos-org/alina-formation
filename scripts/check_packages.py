"""Test projects that use outside packages, copied offline into the Nix store.

Go, Python, Node.js and Rust projects are made here with the caches their own tools
would have left. Formation offers to copy the packages, grants nothing by
itself, and the checks then pass with no network. A link that leaves the
packages is not followed. Pass a worker to test another build.
"""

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
        tools = fx.ask(env, action="toolchain", programs=["cargo", "rustc", "go", "npm", "node", "python3", "sh", "env"])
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
        compiled(env, base)
        tested.append("python-tests with a compiled package")
        assert not list((data / "formation/workbench").glob("prepare-*")), "a preparation folder was left behind"
        subprocess.run(["chmod", "-R", "u+rwX", str(base)], check=True)
    assert "python-tests" in tested
    print(f"Outside packages were copied offline and these checks passed with no network: {', '.join(tested)}. Tests that already failed were left out only in a proposal.")


if __name__ == "__main__":
    main()
