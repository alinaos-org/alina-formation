"""Check that one goal can work across several repositories.

Every repository, profile and reply here is synthetic. No model, account or
network is used. The check covers submodules, repositories side by side, one
that is only read, closed folders, a branch in every repository or in none, a
delivery that is refused, blocked or cut off halfway, taking it back, a
conversation's own view of it, and a project that moves on in one repository.
The linked checkouts must keep every file, and everything in their Git folder
except the new objects and the new branch.
"""

import json
import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
from pathlib import Path

import check_cycle as cyc
from check_cycle import ROOT, ask, criteria, git, refuse, scripted, write
from check_live import CLIENT as LIVE
from check_revise import ACCEPT

GOAL = "Add a triple endpoint and show it on the page."
SERVER = "def double(n):\n    return n + n\n"
CLIENT = 'CALLS = ["double"]\n'
LIBRARY = "LIMIT = 100\n"
UNIT = """import pathlib
import sys
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "api"), str(ROOT / "api/vendor/limits"), str(ROOT / "web")]
import client
import limits
import server


class Together(unittest.TestCase):
    def test_every_call_is_served(self):
        self.assertEqual(limits.LIMIT, 100)
        self.assertTrue((ROOT / "docs/README.md").is_file())
        for name in client.CALLS:
            self.assertTrue(hasattr(server, name), name)
"""
TEST = """import pathlib
import sys
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "api"), str(ROOT / "web")]
import client
import server


class Triple(unittest.TestCase):
    def test_triple(self):
        self.assertEqual(server.triple(4), 12)
        self.assertIn("triple", client.CALLS)
"""
TRIPLE = SERVER + "\n\ndef triple(n):\n    return 3 * n\n"
SHOWN = 'CALLS = ["double", "triple"]\n'


def change(*edits, summary="Add triple"):
    return {"answer": "change", "summary": summary, "edits": list(edits)}


def script(*changes):
    wanted = criteria(
        [("unit", "fails")],
        tests=[write("api/tests/test_triple.py", TEST)],
        statement="The server has triple and the page calls it.",
    )
    return scripted(
        ("script: scout", {"answer": "evidence", "paths": ["api/server.py", "web/client.py"]}),
        ("script: planner", {"answer": "criteria", "criteria": wanted}),
        *[("script: builder", c) for c in changes],
        ("script: reviewer", ACCEPT),
    )


GOOD = change(write("api/server.py", TRIPLE), write("web/client.py", SHOWN))


def repository(root, files):
    for path, text in files.items():
        (root / path).parent.mkdir(parents=True, exist_ok=True)
        (root / path).write_text(text)
    git(root, "init", "-q", "-b", "main")
    git(root, "add", "-A")
    git(root, "commit", "-q", "-m", "First")
    return git(root, "rev-parse", "HEAD").strip()


def state(root):
    """What must not change: every file, the index, HEAD, settings and refs."""
    return {
        str(p.relative_to(root)): p.read_bytes()
        for p in sorted(root.rglob("*"))
        if p.is_file() and not p.is_symlink() and "objects" not in p.relative_to(root).parts
    }


def branches(*roots):
    return [git(r, "branch", "--list", "--format=%(refname:short)").split() for r in roots]


def test(home):
    data = home / "data"
    env = {"HOME": str(home), "XDG_DATA_HOME": str(data), "LANG": "C.UTF-8", "PATH": "/nonexistent"}
    work = home / "projects"
    api, web, docs, library = (work / n for n in ("api", "web", "docs", "limits"))
    pinned = repository(library, {"limits.py": LIBRARY})
    repository(api, {"server.py": SERVER, "tests/test_all.py": UNIT, "secrets/key.txt": "none\n"})
    repository(web, {"client.py": CLIENT, "style.css": "body {}\n"})
    repository(docs, {"README.md": "# Calculator\n"})

    def rows(sql, *args):
        with sqlite3.connect(data / "formation/workbench.sqlite3") as db:
            return db.execute(sql, args).fetchall()

    def run(sql, *args):
        with sqlite3.connect(data / "formation/workbench.sqlite3") as db:
            db.execute(sql, args)

    # ---- A submodule is read at the commit its repository names.
    git(api, "-c", "protocol.file.allow=always", "submodule", "--quiet", "add", str(library), "vendor/limits")
    git(api, "commit", "-q", "-m", "Use the limits")
    project = ask(env, action="adopt", root=str(api))["project"]
    desk = ask(env, action="desk", project=project)
    assert desk["submodules"] == [{"at": "vendor/limits", "commit": pinned}], desk
    space = ask(env, action="open", project=project)["space"]
    roles = [(m["at"], m["role"]) for m in space["members"]]
    assert roles == [("", "change"), ("vendor/limits", "pinned")], roles
    sid, head = space["id"], space["head"]
    tree = data / "formation/workbench" / sid / "tree"
    assert (tree / "vendor/limits/limits.py").read_text() == LIBRARY
    assert not (tree / "vendor/limits/.git").exists()

    def apply(space, parent, *edits):
        body = {"schema": "formation.change/1", "parent": parent, "summary": "Edit", "edits": list(edits)}
        return {"action": "apply", "space": space, "change": body}

    refuse(env, "is a submodule", **apply(sid, head, write("vendor/limits/limits.py", "LIMIT = 1\n")))
    refuse(env, "where the submodules come from", **apply(sid, head, write(".gitmodules", "")))
    ask(env, **apply(sid, head, write("server.py", TRIPLE)))
    ask(env, action="close", space=sid, confirmed=True)

    # One that is not here is named, with the command that brings it.
    moved = api / ".git/modules/vendor/limits"
    aside = home / "aside"
    moved.rename(aside)
    refuse(env, "git submodule update --init", action="open", project=project)
    assert "not checked out" in ask(env, action="desk", project=project)["submodules"][0]["reason"]
    # A link in its place could lead anywhere.
    moved.symlink_to(aside)
    refuse(env, "git submodule update --init", action="open", project=project)
    moved.unlink()
    aside.rename(moved)

    # ---- Repositories side by side.
    found = ask(
        {**env, "PATH": os.pathsep.join([str(ROOT / "result-tools/bin"), os.environ.get("PATH", "")])},
        action="toolchain",
        programs=["python3", "sh", "env"],
    )
    small = cyc.limits(memory_mib=256, cpus=1)
    unit = ["python3", "-B", "-m", "unittest", "discover", "-s", "tests", "-q"]
    runner = {
        "schema": "formation.runner/1",
        "roots": found["roots"],
        "path": found["path"],
        "checks": [{"name": "unit", "argv": unit, "limits": small}],
    }
    ask(env, action="save_runner", project=project, previous=0, runner=runner)
    refuse(env, "", action="add_repository", project=project, root=str(work))
    desk = ask(env, action="add_repository", project=project, root=str(web))
    assert (desk["at"], [c["at"] for c in desk["companions"]]) == ("api", ["web"]), desk
    desk = ask(env, action="add_repository", project=project, root=str(docs), read_only=True)
    assert [(c["at"], c["read_only"]) for c in desk["companions"]] == [("web", False), ("docs", True)]
    # The saved check follows the repository into its folder.
    [check] = ask(env, action="runner", project=project)["runner"]["checks"]
    assert check["folder"] == "api", check
    # The same one again settles what a goal may do with it.
    ask(env, action="add_repository", project=project, root=str(api), closed=["secrets"])
    assert ask(env, action="desk", project=project)["closed"] == ["secrets"]
    refuse(env, "first repository", action="remove_repository", project=project, at="api", confirmed=True)
    refuse(env, "Confirm", action="remove_repository", project=project, at="web", confirmed=False)

    before = [state(r) for r in (api, web, docs, library)]

    def same():
        assert [state(r) for r in (api, web, docs, library)] == before, "a linked checkout changed"

    def begin(*changes, **policy):
        return ask(
            env, action="begin", project=project, goal=GOAL, policy={"attempts": 3, **policy}, script=script(*changes)
        )

    def look(run):
        return ask(env, action="run", run=run)

    def drop(run):
        ask(env, action="discard", run=run, confirmed=True)

    # ---- One goal, one frozen set of checks, two repositories. What it may
    # not touch is refused first, and the next try is its own.
    done = begin(
        change(write("docs/README.md", "no\n"), write("api/server.py", TRIPLE)),
        change(write("api/secrets/key.txt", "no\n"), write("api/server.py", TRIPLE)),
        GOOD,
    )
    lines = [line["summary"] for line in done["journal"]]
    assert done["state"] == "verified" and done["lands"] == ["api", "web"], lines
    assert done["policy"]["allow"] == ["api", "web"], done["policy"]
    assert set(done["policy"]["deny"]) == {"docs", "api/secrets", "api/vendor/limits", "api/.gitmodules"}, done["policy"]
    one = done["id"]
    bundle = ask(env, action="evidence", run=one)["bundle"]
    assert [m["at"] for m in bundle["members"]] == ["api", "web", "docs", "api/vendor/limits"], bundle["members"]
    assert "a/web/client.py" in bundle["patch"] and bundle["moved"] is False
    refuse(env, "no repository this goal may change", action="begin", project=project, goal=GOAL, policy={"allow": ["src"]})
    same()

    # ---- A question about it is asked with both changes and what the folders
    # are. The synthetic client is gone again afterwards.
    told = {"answer": "told", "short": "Both gained triple.", "more": [], "known": True}
    client = data / "formation/claude"
    (client / "config").mkdir(parents=True, mode=0o700)
    client.chmod(0o700)
    (client / "config/.credentials.json").write_text("{}")
    (home / "claude").write_text(LIVE.replace("#!/usr/bin/env python3", f"#!{sys.executable}"))
    (home / "claude").chmod(0o700)
    (client / "claude").symlink_to(home / "claude")
    (client / "synthesis").write_text(json.dumps({**told, "files": ["api/server.py", "web/client.py", "server.py"]}))
    asked = ask(env, action="question", run=one, question="What changed?", advisor={"client": "claude"})
    [asked] = asked["questions"]
    assert asked["state"] == "answered" and asked["astray"] == 1, asked
    assert asked["files"] == ["api/server.py", "web/client.py"], asked
    [sent] = (client / "requests").read_text().splitlines()
    sent = json.loads(json.loads(sent).split("REQUEST\n")[1])
    assert {"api/server.py", "web/client.py"} <= {e["path"] for e in sent["evidence"]}, sent["evidence"]
    assert "several Git repositories" in sent["goal"], sent["goal"]
    shutil.rmtree(client)
    same()

    # ---- A branch in each, or in none.
    refuse(env, "Confirm", action="deliver", run=one, branch="triple", confirmed=False)
    git(web, "branch", "triple")
    refuse(env, "web already has a branch", action="deliver", run=one, branch="triple", confirmed=True)
    assert branches(api, web) == [["main"], ["main", "triple"]]
    git(web, "branch", "-D", "triple")
    # Git refuses one name in the second repository, so the first loses it too.
    git(web, "branch", "triple/old")
    refuse(env, "added to no repository", action="deliver", run=one, branch="triple", confirmed=True)
    assert branches(api, web) == [["main"], ["main", "triple/old"]] and rows("SELECT * FROM landings") == []
    git(web, "branch", "-D", "triple/old")

    there = ask(env, action="deliver", run=one, branch="triple", confirmed=True)["delivered"]
    assert [p["at"] for p in there["places"]] == ["api", "web"] and there["commit"] == there["places"][0]["commit"]
    assert branches(api, web, docs) == [["main", "triple"], ["main", "triple"], ["main"]]
    for root, place in zip((api, web), there["places"]):
        assert git(root, "rev-parse", "triple", "triple~1").split() == [
            place["commit"],
            git(root, "rev-parse", "main").strip(),
        ]
        assert "Formation-Repositories: api, web" in git(root, "log", "-1", "--format=%B", "triple")
        git(root, "fsck", "--strict", "--no-dangling")
    assert git(api, "diff", "--name-only", "main", "triple").split() == ["server.py", "tests/test_triple.py"]
    assert git(web, "diff", "--name-only", "main", "triple").split() == ["client.py"]
    # The submodule is still a submodule, at its commit.
    assert f"160000 commit {pinned}" in git(api, "ls-tree", "triple", "vendor/limits")
    assert rows("SELECT * FROM landings") == []

    # ---- Taken back from every one, or from none.
    git(web, "branch", "-f", "triple", "main")
    refuse(env, "moved in web", action="undeliver", run=one, confirmed=True)
    assert "triple" in branches(api)[0]
    git(web, "branch", "-f", "triple", there["places"][1]["commit"])
    extra = home / "extra"
    git(web, "worktree", "add", "-q", str(extra), "triple")
    refuse(env, "worktree of web", action="undeliver", run=one, confirmed=True)
    assert "triple" in branches(api)[0]
    git(web, "worktree", "remove", "--force", str(extra))
    view = ask(env, action="undeliver", run=one, confirmed=True)
    assert "delivered" not in view and branches(api, web) == [["main"], ["main"]]

    # ---- Cut off between the two. The record is written before the first
    # branch, so a lost worker leaves exactly this behind.
    there = ask(env, action="deliver", run=one, branch="triple", confirmed=True)["delivered"]

    def cut_off():
        [(copy, memo)] = rows("SELECT space,memo FROM runs WHERE id=?", one)
        memo = json.loads(memo)
        memo.pop("delivered", None)
        run("UPDATE runs SET memo=? WHERE id=?", json.dumps(memo), one)
        run("INSERT OR REPLACE INTO landings VALUES(?,?,?,0)", copy, "triple", json.dumps(there["places"]))
        git(web, "branch", "-D", "triple")

    cut_off()
    view = look(one)
    assert view["unfinished"] == {"branch": "triple", "with": ["api"], "without": ["web"]}, view["unfinished"]
    assert view["branch"] == "triple" and "delivered" not in view
    refuse(env, "interrupted", action="discard", run=one, confirmed=True)
    refuse(env, "Take it back before", action="deliver", run=one, branch="other", confirmed=True)
    assert branches(api, web) == [["main", "triple"], ["main"]]
    # Blocked while finishing, it takes back the first one as well.
    git(web, "branch", "triple/old")
    refuse(env, "added to no repository", action="deliver", run=one, branch="triple", confirmed=True)
    assert branches(api)[0] == ["main"] and "unfinished" not in look(one)
    git(web, "branch", "-D", "triple/old")
    # Finished by asking again, without a name.
    ask(env, action="deliver", run=one, branch="triple", confirmed=True)

    # ---- Cleaning up takes a result only while every repository has it on a
    # branch. The newest three always stay, so three more are made first.
    newer = [begin(GOOD)["id"] for _ in range(3)]
    run("UPDATE runs SET updated=updated-40*86400 WHERE id=?", one)
    spare = lambda: [h["run"]["id"] for h in ask(env, action="clean", days=30)["hits"]]  # noqa: E731
    assert spare() == [one]
    for root in (web, api):
        tip = git(root, "rev-parse", "triple").strip()
        git(root, "branch", "-D", "triple")
        assert spare() == [], f"{root.name} no longer has the change"
        assert ask(env, action="clean", days=30, runs=[one], confirmed=True)["hits"] == []
        git(root, "branch", "triple", tip)
    assert spare() == [one] and look(one)["state"] == "verified"
    run("UPDATE runs SET updated=updated+40*86400 WHERE id=?", one)
    for other in newer:
        drop(other)

    cut_off()
    again = ask(env, action="deliver", run=one, branch="", confirmed=True)
    assert again["delivered"]["places"] == there["places"] and "unfinished" not in again
    # Or taken back.
    cut_off()
    view = ask(env, action="undeliver", run=one, confirmed=True)
    assert "unfinished" not in view and branches(api, web) == [["main"], ["main"]]
    assert rows("SELECT * FROM landings") == []

    # ---- A change in one repository leaves the other one alone.
    single = [("script: builder", change(write("api/server.py", TRIPLE)))]
    wanted = criteria([("unit", "fails")], tests=[write("api/tests/test_triple.py", TEST.replace("        self.assertIn", "        # self.assertIn"))])
    two = ask(
        env,
        action="begin",
        project=project,
        goal="Only the server",
        policy={"attempts": 1},
        script=scripted(
            ("script: scout", {"answer": "evidence", "paths": ["api/server.py"]}),
            ("script: planner", {"answer": "criteria", "criteria": wanted}),
            *single,
            ("script: reviewer", ACCEPT),
        ),
    )
    assert two["state"] == "verified" and two["lands"] == ["api"], [x["summary"] for x in two["journal"]]
    there = ask(env, action="deliver", run=two["id"], branch="server", confirmed=True)["delivered"]
    assert [p["at"] for p in there["places"]] == ["api"] and branches(web) == [["main"]]
    assert "Formation-Repositories" not in git(api, "log", "-1", "--format=%B", "server")
    ask(env, action="undeliver", run=two["id"], confirmed=True)
    drop(two["id"])

    # ---- The project moves on in the second repository only.
    (web / "style.css").write_text("body { color: red }\n")
    git(web, "commit", "-q", "-am", "Colour")
    assert ask(env, action="evidence", run=one)["bundle"]["moved"] is True
    fresh = ask(env, action="refresh", run=one)
    assert fresh["state"] == "verified" and fresh["revises"]["how"] == "move", [x["summary"] for x in fresh["journal"]]
    assert ask(env, action="evidence", run=fresh["id"])["bundle"]["moved"] is False
    ask(env, action="deliver", run=fresh["id"], branch="newer", confirmed=True)
    assert git(web, "show", "newer:style.css") == "body { color: red }\n"
    for root in (api, web):
        git(root, "merge", "-q", "--ff-only", "newer")
    assert ask(env, action="evidence", run=fresh["id"])["bundle"]["moved"] is False, "a merged result counts as behind"
    refuse(env, "already holds", action="refresh", run=one)

    # ---- The same from a terminal, inside any of the repositories.
    def formation(*args, folder=web, code=0):
        command = [cyc.WORKER.parent / "formation", *args]
        done = subprocess.run(command, env=env, cwd=folder, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=120, check=False)  # fmt: skip
        assert done.returncode == code, (args, done.returncode, done.stdout, done.stderr)
        return done.stdout + done.stderr

    listed = formation("repositories")
    for part in (f"api: {api}", f"web: {web}", f"docs: {docs}", "never changed", "secrets", "api/vendor/limits: a submodule"):
        assert part in listed, listed
    formation("repositories", "--read-only", code=2)
    shown = formation("show", one)
    assert "api" in shown and "web" in shown, shown
    formation("deliver", one, "--branch", "typed", "--yes")
    assert "typed" in branches(api)[0] and "typed" in branches(web)[0]
    formation("undo", one, "--yes")
    assert "typed" not in branches(api)[0] + branches(web)[0]
    formation("repositories", str(docs), "--read-only", "--closed", "private", folder=api)
    assert ask(env, action="desk", project=project)["companions"][1]["closed"] == ["private"]

    # ---- Other repositories than when a result was made.
    waiting = ask(env, action="begin", project=project, goal=GOAL)["id"]
    refuse(env, "unfinished runs", action="remove_repository", project=project, at="docs", confirmed=True)
    drop(waiting)
    ask(env, action="remove_repository", project=project, at="docs", confirmed=True)
    refuse(env, "other repositories now", action="refresh", run=one)
    ask(env, action="remove_repository", project=project, at="web", confirmed=True)
    desk = ask(env, action="desk", project=project)
    assert desk.get("at", "") == "" and "companions" not in desk and desk["closed"] == ["secrets"], desk
    [check] = ask(env, action="runner", project=project)["runner"]["checks"]
    assert check.get("folder", "") == "", check
    refuse(env, "no longer one of", action="deliver", run=one, branch="late", confirmed=True)
    assert "late" not in branches(api)[0]
    drop(fresh["id"])
    drop(one)
    assert rows("SELECT * FROM layouts") == [] and not list((data / "formation/workbench").glob("?" * 32))
    ask(env, action="unlink", project=project, confirmed=True)
    assert rows("SELECT * FROM seats") == [] == rows("SELECT * FROM companions")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="formation-repositories-") as place:
        test(Path(place).resolve())
    print("One goal works across several repositories: submodules, closed folders, one branch in each or in none, a cut-off delivery, and a project that moved on.")
