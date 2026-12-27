"""Link a throwaway repository, change a private copy and recover it.

Every repository, profile and change here is synthetic. No model, account or
network is used. The linked checkout must be byte-identical afterwards.
"""

import fcntl
import hashlib
import json
import os
import shutil
import sqlite3
import stat
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
WORKER = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "result") / "bin/formation-local"
GIT = str(Path(shutil.which("git")).resolve())

LIB = "pub fn double(n: u32) -> u32 {\n    n + n\n}\n"
SAFER = "pub fn double(n: u32) -> u32 {\n    n.saturating_mul(2)\n}\n"
TOOL = "#!/bin/sh\necho ready\n"


def git(root, *args, text=True):
    return subprocess.run(
        [
            GIT,
            *("-c", "user.name=Fixture", "-c", "user.email=test@example.invalid"),
            # The fixture's own Git must not run the planted settings either.
            *("-c", "core.fsmonitor=false", "-c", "core.hooksPath=/dev/null"),
            *args,
        ],
        cwd=root,
        env={
            "HOME": str(root.parent),
            "PATH": os.environ.get("PATH", ""),
            "GIT_CONFIG_NOSYSTEM": "1",
            "GIT_CONFIG_GLOBAL": "/dev/null",
            "GIT_ALLOW_PROTOCOL": "",
        },
        capture_output=True,
        check=True,
        text=text,
    ).stdout


def repository(home):
    root = home / "projects/calculator"
    (root / "src").mkdir(parents=True)
    (root / "docs").mkdir()
    (root / "src/lib.rs").write_text(LIB)
    (root / "README.md").write_text("# Calculator\n")
    (root / "run.sh").write_text(TOOL)
    (root / "run.sh").chmod(0o755)
    (root / ".gitignore").write_text("build/\n*.tmp\n")
    git(root, "init", "-q", "-b", "main")
    git(root, "add", "-A")
    git(root, "commit", "-q", "-m", "First")
    first = git(root, "rev-parse", "HEAD").strip()
    # Tracked despite the ignore rule, plus a link that must stay a link.
    (root / "docs/notes.tmp").write_text("kept\n")
    (root / "docs/latest").symlink_to("notes.tmp")
    git(root, "add", "-A", "-f")
    git(root, "commit", "-q", "-m", "Second")
    # A hostile hook and configuration that no workbench command may run.
    marker = home / "hook-ran"
    hook = root / ".git/hooks/post-checkout"
    hook.write_text(f"#!/bin/sh\ntouch {marker}\n")
    hook.chmod(0o755)
    with (root / ".git/config").open("a") as config:
        config.write(f'[core]\n\tfsmonitor = "touch {marker}"\n\tpager = "touch {marker}"\n')
    # Uncommitted work that belongs to the owner and must never be copied.
    (root / "src/lib.rs").write_text(LIB + "// unsaved idea\n")
    (root / "scratch.txt").write_text("private draft\n")
    return root, first, git(root, "rev-parse", "HEAD").strip(), marker


def fingerprint(root):
    """Every file under the checkout, including Git's own directory."""
    digest = hashlib.sha256()
    for path in sorted(root.rglob("*")):
        info = path.lstat()
        digest.update(f"{path.relative_to(root)}\0{stat.S_IFMT(info.st_mode)}\0".encode())
        if stat.S_ISLNK(info.st_mode):
            digest.update(os.readlink(path).encode())
        elif stat.S_ISREG(info.st_mode):
            digest.update(f"{info.st_mode:o}\0".encode() + path.read_bytes())
    return digest.hexdigest()


def exchange(env, action, raw=None):
    body = raw if raw is not None else json.dumps({"v": 1, "action": action})
    run = subprocess.run(
        [WORKER, "--workbench"],
        input=body.encode(),
        env=env,
        capture_output=True,
        timeout=120,
        check=False,
    )
    [line] = run.stdout.splitlines() or [b"{}"]
    return run.returncode, json.loads(line)


def ask(env, **action):
    code, event = exchange(env, action)
    assert code == 0 and event["event"] == "view" and event["v"] == 1, event
    say = event["say"]
    assert say and len(say) < 200 and "/" not in say and "\n" not in say, say
    return event["view"]


def refuse(env, needle, **action):
    code, event = exchange(env, action)
    assert code == 1 and event["event"] == "error", event
    assert needle in event["message"], (needle, event["message"])


def main_worker(env, **command):
    run = subprocess.run(
        [WORKER],
        input=(json.dumps({"v": 1, "command": command}) + "\n").encode(),
        env=env,
        capture_output=True,
        timeout=60,
        check=False,
    )
    return run.returncode, [json.loads(x) for x in run.stdout.splitlines()]


def change(parent, summary, *edits):
    return {"schema": "formation.change/1", "parent": parent, "summary": summary, "edits": list(edits)}


def write(path, text, **more):
    return {"edit": "write", "path": path, "text": text, **more}


def delete(path):
    return {"edit": "delete", "path": path}


def reproduce(home, source, base, patch, name):
    """Apply the exported patch with ordinary Git on a fresh clone of the base."""
    target = home / f"verify-{name}"
    shutil.copytree(source, target, symlinks=True)
    git(target, "checkout", "-q", "-f", "--detach", base)
    git(target, "clean", "-q", "-fdx")
    subprocess.run(
        [GIT, "-c", "core.fsmonitor=false", "apply", "--index", "--whitespace=nowarn", "-"],
        cwd=target,
        input=patch.encode(),
        check=True,
        env={"HOME": str(home), "PATH": os.environ.get("PATH", ""), "GIT_CONFIG_GLOBAL": "/dev/null"},
    )
    return target


def test(home):
    data = home / "data"
    env = {"HOME": str(home), "XDG_DATA_HOME": str(data), "LANG": "C.UTF-8", "PATH": "/nonexistent"}
    source, first, head, marker = repository(home)
    before = fingerprint(source)
    status = git(source, "status", "--porcelain")
    assert status == " M src/lib.rs\n?? scratch.txt\n", status
    assert not marker.exists()

    code, _ = main_worker(env, op="create_project", name="Calculator")
    assert code == 0
    with sqlite3.connect(data / "formation/chats.sqlite3") as db:
        [(project,)] = db.execute("SELECT id FROM projects WHERE name='Calculator'")
        schema = db.execute("PRAGMA user_version").fetchone()[0]

    # Nothing is linked or created by looking.
    desk = ask(env, action="desk", project=project)
    assert desk["name"] == "Calculator" and "repository" not in desk and desk["spaces"] == []
    refuse(env, "no longer exists", action="desk", project=999)
    refuse(env, "Link a repository", action="open", project=project)

    # Linking records a path and an identity. It reads the checkout only.
    refuse(env, "sandbox", action="link", project=project, root=str(home / "projects"))
    refuse(env, "Select a specific project", action="link", project=project, root=str(home))
    refuse(env, "no longer exists", action="link", project=999, root=str(source))
    alias = home / "alias"
    alias.symlink_to(source)
    refuse(env, "Choose a project folder", action="link", project=project, root=str(alias))
    desk = ask(env, action="link", project=project, root=str(source))
    repo = desk["repository"]
    assert repo["root"] == str(source) and repo["identity"] == first
    assert repo["checkout"] == {"state": "ready", "head": head, "branch": "main", "uncommitted": 2}
    refuse(env, "already has a repository", action="link", project=project, root=str(source))
    code, events = main_worker(env, op="delete_project", id=project)
    assert code == 1 and "Unlink" in events[-1]["message"], events

    # A private copy holds exactly the committed tree. Unsaved work stays behind.
    view = ask(env, action="open", project=project)
    space = view["space"]
    sid, origin = space["id"], space["origin"]
    assert space["base"] == head and space["head"] == origin and space["branch"] == "main"
    assert space["changes"] == 0 and view["history"] == []
    listing = ask(env, action="files", space=sid)
    assert listing["names"] == [".gitignore", "README.md", "docs/", "run.sh", "src/"]
    assert ask(env, action="files", space=sid, folder="docs")["names"] == ["latest", "notes.tmp"]
    read = ask(env, action="read", space=sid, path="src/lib.rs")
    assert read["text"] == LIB and read["sha256"] == hashlib.sha256(LIB.encode()).hexdigest()
    refuse(env, "plain relative", action="read", space=sid, path="../../data/formation/chats.sqlite3")
    refuse(env, "not in the copy", action="read", space=sid, path="scratch.txt")
    refuse(env, "full identifier", action="open", project=project, base="main")
    refuse(env, "not in the linked repository", action="open", project=project, base="0" * 40)
    old = ask(env, action="open", project=project, base=first)["space"]
    assert old["base"] == first and "branch" not in old
    assert ask(env, action="files", space=old["id"])["names"] == [".gitignore", "README.md", "run.sh", "src/"]
    tree = data / "formation/workbench" / sid / "tree"
    assert (tree / "docs/latest").is_symlink() and os.access(tree / "run.sh", os.X_OK)
    assert not (tree / ".git").exists() and not (tree / "scratch.txt").exists()
    assert stat.S_IMODE((data / "formation/workbench").stat().st_mode) == 0o700
    assert stat.S_IMODE((data / "formation/workbench.sqlite3").stat().st_mode) == 0o600

    # One change: edit, create, replace a script and delete. Modes are kept.
    first_change = change(
        origin,
        "Use saturating arithmetic",
        write("src/lib.rs", SAFER),
        write("src/extra/mod.rs", "pub const LIMIT: u32 = 8;\n"),
        write("run.sh", TOOL + "echo again\n"),
        write("build/kept.txt", "written despite the ignore rule\n"),
        delete("README.md"),
    )
    applied = ask(env, action="apply", space=sid, change=first_change)
    mark, one = applied["mark"], applied["space"]["head"]
    assert mark["seq"] == 1 and mark["kind"] == "change" and mark["files"] == 5
    assert mark["parent"] == origin and mark["checkpoint"] == one != origin
    assert mark["change"] == hashlib.sha256(
        json.dumps(first_change, separators=(",", ":")).encode()
    ).hexdigest()
    assert ask(env, action="read", space=sid, path="src/lib.rs")["text"] == SAFER
    assert os.access(tree / "run.sh", os.X_OK) and not (tree / "README.md").exists()
    patch = ask(env, action="patch", space=sid)
    assert patch["base"] == head and patch["head"] == one
    assert patch["files"] == [
        {"status": "D", "path": "README.md"},
        {"status": "A", "path": "build/kept.txt"},
        {"status": "M", "path": "run.sh"},
        {"status": "A", "path": "src/extra/mod.rs"},
        {"status": "M", "path": "src/lib.rs"},
    ]
    assert patch["sha256"] == hashlib.sha256(patch["patch"].encode()).hexdigest()
    target = reproduce(home, source, head, patch["patch"], "one")
    assert (target / "src/lib.rs").read_text() == SAFER and not (target / "README.md").exists()
    assert os.access(target / "run.sh", os.X_OK) and (target / "build/kept.txt").exists()

    # The same change again is stale. So is any change against the origin.
    refuse(env, "older checkpoint", action="apply", space=sid, change=first_change)
    refuse(env, "leaves every file", action="apply", space=sid, change=change(one, "No effect", write("src/lib.rs", SAFER)))
    cases = [
        ("plain relative", write("../escape.txt", "x")),
        ("plain relative", write("/etc/hosts", "x")),
        ("plain relative", write(".git/hooks/pre-commit", "x")),
        ("plain relative", write("src/.GIT/config", "x")),
        ("regular files only", write("docs/latest", "x")),
        ("regular files only", write("src", "x")),
        ("beneath an existing file", write("run.sh/inner", "x")),
        ("beneath an existing file", write("docs/latest/inner", "x")),
        ("not in the copy", delete("missing.rs")),
        ("regular files only", delete("docs")),
        ("text direction", write("a.rs", "let a = 1; \u202e")),
    ]
    for needle, edit in cases:
        refuse(env, needle, action="apply", space=sid, change=change(one, "Refused", edit))
    for raw in [
        {"v": 2, "action": {"action": "space", "space": sid}},
        {"v": 1, "action": {"action": "run", "space": sid, "command": "sh"}},
        {"v": 1, "action": {"action": "apply", "space": sid, "change": {**change(one, "x", write("a", "b")), "command": "sh"}}},
        {"v": 1, "action": {"action": "apply", "space": sid, "change": change(one, "x", {"edit": "link", "path": "a", "target": "/"})}},
    ]:
        code, event = exchange(env, None, raw=json.dumps(raw))
        assert code == 1 and event["event"] == "error", event
    assert ask(env, action="space", space=sid)["space"]["head"] == one

    # Leftovers from an interrupted write or a build never carry forward.
    outside = home / "outside.txt"
    outside.write_text("owner data\n")
    (tree / "src/lib.rs").write_text("corrupted\n")
    (tree / "stray.o").write_text("artifact\n")
    (tree / "build").mkdir(exist_ok=True)
    (tree / "build/cache.bin").write_text("ignored artifact\n")
    (tree / "escape").symlink_to(outside)
    (tree / ".git").mkdir()
    (tree / ".git/config").write_text("[core]\n\tfsmonitor = touch " + str(marker) + "\n")
    two_change = change(one, "Document the limit", write("docs/limit.md", "The limit is 8.\n"))
    two = ask(env, action="apply", space=sid, change=two_change)["space"]["head"]
    assert (tree / "src/lib.rs").read_text() == SAFER and (tree / "docs/limit.md").exists()
    assert not (tree / "stray.o").exists() and not (tree / "build/cache.bin").exists()
    assert not (tree / "escape").exists() and not (tree / ".git").exists()
    assert outside.read_text() == "owner data\n"

    # Roll back, branch from an earlier checkpoint and keep the whole history.
    refuse(env, "does not belong", action="rollback", space=sid, checkpoint="f" * 40)
    refuse(env, "does not belong", action="rollback", space=old["id"], checkpoint=one)
    back = ask(env, action="rollback", space=sid, checkpoint=origin)
    assert back["space"]["head"] == origin and back["space"]["changes"] == 2
    assert [m["kind"] for m in back["history"]] == ["rollback", "change", "change"]
    assert back["history"][0]["parent"] == two and back["history"][0]["checkpoint"] == origin
    assert (tree / "README.md").read_text() == "# Calculator\n" and (tree / "src/lib.rs").read_text() == LIB
    assert not (tree / "docs/limit.md").exists() and not (tree / "build").exists()
    assert ask(env, action="patch", space=sid)["files"] == []
    refuse(env, "older checkpoint", action="apply", space=sid, change=two_change)
    (tree / "README.md").unlink()
    same = ask(env, action="rollback", space=sid, checkpoint=origin)
    assert len(same["history"]) == 3 and (tree / "README.md").exists()
    (tree / ".git").write_text("gitdir: " + str(source / ".git") + "\n")
    forward = ask(env, action="rollback", space=sid, checkpoint=two)["space"]
    assert not (tree / ".git").exists()
    assert forward["head"] == two and (tree / "docs/limit.md").exists()
    final = ask(env, action="patch", space=sid)
    target = reproduce(home, source, head, final["patch"], "two")
    assert (target / "docs/limit.md").read_text() == "The limit is 8.\n"

    # One writer per copy. A held lease refuses; a race admits exactly one.
    with (data / "formation/workbench" / sid / "lock").open("r+") as held:
        fcntl.flock(held, fcntl.LOCK_EX)
        refuse(env, "Another operation", action="apply", space=sid, change=change(two, "Blocked", write("x.rs", "x\n")))
        refuse(env, "Another operation", action="rollback", space=sid, checkpoint=origin)
    racers = [change(two, f"Racer {i}", write(f"race-{i}.rs", "x\n")) for i in range(6)]
    with ThreadPoolExecutor(len(racers)) as pool:
        results = list(pool.map(lambda c: exchange(env, {"action": "apply", "space": sid, "change": c}), racers))
    won = [e for code, e in results if code == 0]
    assert len(won) == 1, results
    assert all("Another operation" in e["message"] or "older checkpoint" in e["message"] for code, e in results if code)
    after_race = ask(env, action="space", space=sid)
    assert after_race["space"]["head"] == won[0]["view"]["space"]["head"]
    assert sum(m["kind"] == "change" for m in after_race["history"]) == 3

    # A new process sees the same link, copies and history.
    desk = ask(env, action="desk", project=project)
    assert [s["id"] for s in desk["spaces"]] in ([sid, old["id"]], [old["id"], sid])
    assert desk["repository"]["checkout"]["head"] == head

    # The checkout was read, never written, and nothing of its own ran.
    assert fingerprint(source) == before and git(source, "status", "--porcelain") == status
    assert not marker.exists()
    with sqlite3.connect(data / "formation/chats.sqlite3") as db:
        assert db.execute("SELECT count(*) FROM turns").fetchone() == (0,)
        assert db.execute("PRAGMA user_version").fetchone() == (schema,)

    # Removal needs confirmation and happens in order.
    refuse(env, "Confirm", action="close", space=sid, confirmed=False)
    refuse(env, "Close this project's private copies", action="unlink", project=project, confirmed=True)
    for each in (sid, old["id"]):
        assert ask(env, action="close", space=each, confirmed=True) == {"kind": "closed", "space": each}
    assert not (data / "formation/workbench" / sid).exists()
    refuse(env, "no longer exists", action="space", space=sid)
    refuse(env, "Confirm", action="unlink", project=project, confirmed=False)
    assert "repository" not in ask(env, action="unlink", project=project, confirmed=True)
    code, _ = main_worker(env, op="delete_project", id=project)
    assert code == 0
    assert fingerprint(source) == before
    print(
        "Linked, copied, changed, exported, rolled back, raced, restarted and removed. "
        "Independent Git reproduced both patches. The checkout is byte-identical and no hook or configured command ran."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="formation-workbench-") as tmp:
        test(Path(tmp))
