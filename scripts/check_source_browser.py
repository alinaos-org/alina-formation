"""Local source selection and isolated Git queries. No actual development checkout."""

import hashlib
import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

import check_live
from check_scheduler import counts, run

SOURCE = """\
pub struct Queue {
    next: u64,
}

impl Queue {
    pub fn claim(&mut self) -> u64 {
        let id = self.next;
        self.next += 1;
        id
    }
}
"""
CHANGED = SOURCE.replace("self.next += 1;", "self.next = self.next.saturating_add(1);")
REL = "src/queue.rs"


def project(home):
    root = home / "workstation"
    path = root / REL
    path.parent.mkdir(parents=True)
    path.write_text(SOURCE)
    (root / "README.md").write_text("# Dispatch queue\n")
    (root / "tests").mkdir()
    (root / "tests/claim.rs").write_text("// Unit tests go here.\n")
    (root / ".gitignore").write_text("target/\n")
    git = str(Path(shutil.which("git")).resolve())

    def local_git(*args):
        subprocess.run(
            [
                git,
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=test@example.invalid",
                *args,
            ],
            cwd=root,
            env={
                "HOME": str(home),
                "PATH": os.environ["PATH"],
                "GIT_CONFIG_NOSYSTEM": "1",
                "GIT_CONFIG_GLOBAL": "/dev/null",
                "GIT_ALLOW_PROTOCOL": "",
            },
            capture_output=True,
            timeout=6,
            check=True,
        )

    local_git("init", "-q", "-b", "main")
    local_git("add", "--", "src/queue.rs", "tests/claim.rs", "README.md", ".gitignore")
    local_git("commit", "-qm", "Fixture")
    path.write_text(CHANGED)
    (root / "tests/claim.rs").write_text(
        "// Check boundary values before claiming a slot.\n"
    )
    (root / "notes.md").write_text("What happens after the last valid ID?\n")
    return root


def suite(home):
    from check_develop import DRAFT, command, op

    env = check_live.setup(home, home / "data")
    root = project(home)
    data = home / "data/formation"
    source = root / REL

    def browse(ok=True, **opts):
        a = op(env, "browse", project=1, location={"root": str(root), **opts}, ok=ok)
        if ok:
            return a["listing"]

    def read(ok=True, **opts):
        a = op(
            env,
            "read_file",
            project=1,
            query={
                "root": str(root),
                "relative": REL,
                "first": 1,
                "changes": False,
                **opts,
            },
            ok=ok,
        )
        if ok:
            return a["page"]

    assert [e["relative"] for e in browse()["entries"]] == [
        "src",
        "tests",
        "notes.md",
        "README.md",
    ]
    assert browse(relative="src", filter="QUE")["entries"][0]["relative"] == REL
    assert read()["text"] == CHANGED
    assert read(first=9, find="NEXT")["query"]["first"] == 2
    print("Explicit folder, subfolder, name filter and wrapped text search passed.")
    # Exclude project configuration and hooks from the worker namespace.
    marker = home / "ran"
    trigger = home / "untrusted"
    trigger.write_text("#!/bin/sh\ntouch " + str(marker) + "\nexit 1\n")
    trigger.chmod(0o700)
    with (root / ".git/config").open("a") as f:
        f.write(
            f'[core]\n fsmonitor = {trigger}\n[diff]\n external = {trigger}\n[filter "untrusted"]\n clean = {trigger}\n required = true\n'
        )
    (root / ".gitattributes").write_text("*.rs filter=untrusted\n")
    exe = home / "git"
    exe.symlink_to(trigger)
    env.update(
        GIT_EXTERNAL_DIFF=str(trigger),
        GIT_DIR="/bogus",
        GIT_CONFIG_COUNT="1",
        GIT_CONFIG_KEY_0="core.fsmonitor",
        GIT_CONFIG_VALUE_0=str(trigger),
    )

    def state():
        return {
            str(p.relative_to(root)): (
                p.stat().st_mtime_ns,
                hashlib.sha256(p.read_bytes()).hexdigest(),
            )
            for p in root.rglob("*")
            if p.is_file()
        }

    before = state()
    status = {e["relative"]: e["status"] for e in browse(changes=True)["entries"]}
    assert status == {"src/queue.rs": " M", "tests/claim.rs": " M", "notes.md": "??"}, (
        status
    )
    delta = read(changes=True)
    body = delta["text"]
    assert (
        body.startswith("@@")
        and "-        self.next += 1;" in body
        and "+        self.next = self.next.saturating_add(1);" in body
    ), body
    assert REL not in body and str(root) not in body
    assert not marker.exists() and before == state()
    print(
        "Changed and new files, bounded Git diff, no repository writes or client/configured helper calls passed."
    )
    added = next(
        i for i, line in enumerate(body.splitlines(), 1) if line.startswith("+")
    )
    choice = {"path": str(source), "proof": delta["proof"], "lines": [added, added]}
    draft = DRAFT | {"file": choice}
    packet, cmd, key = command(env, draft)
    item = json.loads(packet["text"])["file"]
    assert item["git_diff_sha256"] == hashlib.sha256(body.encode()).hexdigest()
    assert (
        item["text"] == body.splitlines(keepends=True)[added - 1]
        and str(root) not in packet["text"]
        and REL not in packet["text"]
    )
    source.write_text(CHANGED + "// edit after the selected line\n")
    op(env, "preview", draft=draft, ok=False)
    op(
        env,
        "copy_packet",
        draft=draft,
        ticket=packet["ticket"],
        share_evidence_confirmed=True,
        ok=False,
    )
    run(env, cmd, key, False)
    source.write_text(CHANGED)
    run(env, cmd, key, False)
    assert not marker.exists() and counts(data) == [0, 0, 0]
    print(
        "Hunk-only review, pre-preview edits, stale copy and stale send refused before dispatch."
    )
    assert read(changes=True, relative="notes.md", ok=False) is None
    assert read(changes=True, relative="README.md", ok=False) is None
    history = root / ".git/refs/heads/main"
    saved = history.read_bytes()
    history.write_text("0" * 40 + "\n")
    op(env, "preview", draft=draft, ok=False)
    history.write_bytes(saved)
    read(find="no such text", ok=False)
    op(env, "browse", project=2, location={"root": str(root)}, ok=False)
    for rel in ("/tmp", "src/../tests", "./tests", "src//queue", ".git", "src/"):
        browse(relative=rel, ok=False)
    for illegal in (
        "/",
        "/proc",
        "/dev",
        "/sys",
        "/home",
        str(home),
        str(data),
        str(data.parent),
    ):
        browse(root=illegal, ok=False)
    (root / "outside").symlink_to(home)
    (root / "link.rs").symlink_to(source)
    os.mkfifo(root / "pipe.rs")
    (root / "other.rs").hardlink_to(root / "notes.md")
    for path in (
        ".env.dev",
        "cache.sqlite",
        "token.txt",
        "id_ed25519",
        "secret.pem",
        "private.key",
        "bad\u202e.rs",
        "secrets.json",
    ):
        (root / path).write_text("not for selection")
        read(relative=path, ok=False)
    for path in (
        "link.rs",
        "pipe.rs",
        "outside/workstation/src/queue.rs",
        "notes.md",
        ".git/config",
        "../untrusted",
    ):
        read(relative=path, ok=False)
    (root / "binary.rs").write_bytes(b"binary\0content")
    read(relative="binary.rs", ok=False)
    (root / "binary.rs").write_bytes(b"text\x1b[33m")
    read(relative="binary.rs", ok=False)
    (root / "large.rs").write_bytes(b"x" * 1048577)
    read(relative="large.rs", ok=False)
    (root / "long.rs").write_text("a" * 26000 + "\nsecond\n")
    read(relative="long.rs", ok=False)
    assert read(relative="long.rs", first=2)["text"] == "second\n"
    page = root / "dev"
    page.mkdir()
    for n in range(87):
        (page / f"{n:03d}.txt").write_text(f"File {n}\n" * 160)
    assert browse(relative="dev", offset=80)["entries"][-1]["relative"] == "dev/086.txt"
    assert read(relative="dev/060.txt", first=49)["last"] == 96
    assert browse(changes=False)["skipped"] >= 11
    read(root=str(page), relative="000.txt", changes=True, ok=False)
    (root / ".git/index").rename(root / ".git/real-index")
    (root / ".git/index").symlink_to("real-index")
    browse(changes=True, ok=False)
    assert read()["text"] == CHANGED
    assert counts(data) == [0, 0, 0] and not marker.exists()
    print(
        "Denied cross-project, private, escaped, special, stale-base and oversize inputs. File-only fallback and pagination passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp:
        suite(Path(temp))
