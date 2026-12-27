"""Test projects that use outside packages, copied offline into the Nix store.

Go, Python and Node.js projects are made here with the caches their own tools
would have left. Formation offers to copy the packages, grants nothing by
itself, and the checks then pass with no network. A link that leaves the
packages is not followed. Pass a worker to test another build.
"""

import os
import subprocess
import sys
import tempfile
from pathlib import Path

import check_cycle as fx
import packages
from bench import ROOT

if len(sys.argv) > 1:
    fx.WORKER = Path(sys.argv[1]).resolve() / "bin/formation-local"
FOUND = {"go": "Go", "python": "Python", "node": "Node.js"}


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
        }
        tools = fx.ask(env, action="toolchain", programs=["go", "npm", "node", "python3", "sh", "env"])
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
        assert not list((data / "formation/workbench").glob("prepare-*")), "a preparation folder was left behind"
        subprocess.run(["chmod", "-R", "u+rwX", str(base)], check=True)
    assert "python-tests" in tested
    print(f"Outside packages were copied offline and these checks passed with no network: {', '.join(tested)}.")


if __name__ == "__main__":
    main()
