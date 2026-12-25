"""Patch review with private temporary files and an independent Git apply."""

import hashlib
import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

import check_live
from check_develop import DRAFT, command, op
from check_scheduler import counts, run


def sha(text):
    return hashlib.sha256(text.encode()).hexdigest()


def verify(home, root, relative, prior, text, expected, preview):
    # Apply only to a fresh copy made by this test. A successful apply must
    # reproduce the worker's exact postimage, even across newline styles.
    with tempfile.TemporaryDirectory(dir=home) as tmp:
        target = Path(tmp) / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(prior.encode())
        subprocess.run(
            [shutil.which("git"), "apply", "--whitespace=nowarn", "-"],
            cwd=tmp,
            input=text.encode(),
            env={
                "PATH": os.environ["PATH"],
                "HOME": str(home),
                "GIT_CONFIG_NOSYSTEM": "1",
                "GIT_CONFIG_GLOBAL": "/dev/null",
                "GIT_ALLOW_PROTOCOL": "",
            },
            timeout=6,
            check=True,
        )
        assert target.read_bytes() == expected.encode(), (target.read_bytes(), expected)
    assert (root / relative).read_bytes() == prior.encode()
    assert preview["result_sha256"] == sha(expected)


def trial(home):
    root = home / "project"
    (root / "src").mkdir(parents=True)
    env = check_live.setup(home, home / "data")
    data = home / "data/formation"
    relative = "src/queue.rs"
    original = "fn next(slot: u64) -> u64 {\n    slot + 1\n}\n"
    replacement = '    slot.checked_add(1).expect("queue full")'
    path = root / relative
    path.write_text(original)

    def request(rel, source, lines, new):
        return {
            "project": 1,
            "root": str(root),
            "path": str(root / rel),
            "sha256": sha(source),
            "edit": {"lines": lines, "text": new},
        }

    draft = request(relative, original, [2, 2], replacement)

    def preview(req, ok=True):
        v = op(env, "preview_patch", request=req, ok=ok)
        return v["preview"] if ok else v

    def export(req, ticket, where="clipboard", ok=True):
        return op(
            env, "export_patch", request=req, ticket=ticket, destination=where, ok=ok
        )

    first = preview(draft)
    assert first["added"] == first["removed"] == 1
    assert first["relative"] == relative and str(root) not in first["diff"]
    verified = export(draft, first["ticket"])
    assert verified["text"] == first["diff"]
    verify(
        home,
        root,
        relative,
        original,
        verified["text"],
        original.replace("    slot + 1", replacement),
        first,
    )
    saved = Path(export(draft, first["ticket"], "downloads")["path"])
    assert saved.parent == home / "Downloads" and saved.suffix == ".patch"
    assert (
        saved.stat().st_mode & 0o777 == 0o600
        and saved.read_bytes() == first["diff"].encode()
    )
    export(draft, first["ticket"], "downloads", False)
    assert saved.read_bytes() == first["diff"].encode()
    export(draft, first["ticket"] | {"issued_at": 0}, ok=False)
    export(
        draft | {"edit": draft["edit"] | {"text": "other"}}, first["ticket"], ok=False
    )
    print(
        "Read-only patch construction, Git check and independent apply, exact copy, private file export, no overwrite and expiry passed."
    )
    for bad in [
        {"project": 2},
        {"sha256": "0" * 64},
        {"root": str(home)},
        {"edit": {"lines": [2, 2], "text": "    slot + 1"}},
        {"edit": {"lines": [0, 1], "text": "x"}},
        {"edit": {"lines": [2, 4], "text": "x"}},
        {"edit": {"lines": [1, 3], "text": ""}},
        {"edit": {"lines": [1, 2], "text": "x" * 32769}},
        {"edit": {"lines": [2, 2], "text": "hidden\u202e.rs"}},
        {"edit": {"lines": [2, 2], "text": "Authorization: Bearer fixture"}},
        {"command": "bash"},
    ]:
        preview(draft | bad, ok=False)
    cases = [
        (
            "space name.txt",
            "one\nsecond\nthird\n",
            [2, 2],
            "duo\nextra",
            "one\nduo\nextra\nthird\n",
        ),
        ("é.txt", "α\nlast", [2, 2], "ω", "α\nω"),
        ("src/app/editor/actions.rs", "let n = 1;", [1, 1], "let n = 2;", "let n = 2;"),
        ("one.rs", "before", [1, 1], "after\n", "after\n"),
        ("crlf.rs", "\tx\r\ny\r\n", [1, 1], "a\nb", "a\r\nb\r\ny\r\n"),
        ("delete.rs", "a\nb\nc\n", [1, 2], "", "c\n"),
        ("dup.rs", "x\n" * 13, [7, 7], "x\nx", "x\n" * 14),
        ("remove.rs", "a\n" * 20, [18, 19], "a", "a\n" * 19),
        (
            "safe.rs",
            "a\nb\nc\n",
            [2, 2],
            "--- /elsewhere\n+++ /elsewhere\n@@",
            "a\n--- /elsewhere\n+++ /elsewhere\n@@\nc\n",
        ),
    ]
    for name, source, lines, new, expected in cases:
        (root / name).parent.mkdir(exist_ok=True, parents=True)
        (root / name).write_bytes(source.encode())
        req = request(name, source, lines, new)
        view = preview(req)
        verify(home, root, name, source, view["diff"], expected, view)
    print(
        "Nested directories, spaces, Unicode, final newlines, CRLF, tabs, deletion, repeated lines and diff-looking replacement text passed."
    )
    file = {
        "path": str(path),
        "lines": [1, first["lines"]],
        "proposal": draft["edit"],
        "proof": {
            "sha256": sha(original),
            "change": {"root": str(root), "sha256": first["hunk_sha256"]},
        },
    }
    task = DRAFT | {"file": file}
    msg, cmd, key = command(env, task)
    packet = json.loads(msg["text"])["file"]
    assert packet["proposed_diff_sha256"] == first["hunk_sha256"]
    assert (
        "git_diff_sha256" not in packet
        and relative not in msg["text"]
        and str(home) not in msg["text"]
    )
    assert packet["text"] == first["diff"].split("\n", 2)[2]
    op(
        env,
        "preview",
        ok=False,
        draft=task
        | {"file": file | {"proposal": draft["edit"] | {"text": "tampered"}}},
    )
    op(env, "preview", ok=False, draft=task | {"file": file | {"proof": None}})
    path.write_text(original + "// new text\n")
    export(draft, first["ticket"], ok=False)
    run(env, cmd, key, False)
    assert counts(data) == [0] * 3
    path.write_text(original)
    export(draft, first["ticket"], ok=False)
    run(env, cmd, key, False)
    fresh, cmd, key = command(env, task)
    completed = run(env, cmd, key)[-1]
    assert len(completed["files"]) == 1 and counts(data) == [0, 1, 0]
    assert json.loads((data / "claude/requests").read_text()) == fresh["text"]
    assert path.read_bytes() == original.encode()
    print(
        "Proposed hunk as evidence, omitted path, stale file and approval denial and one simulated review passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        trial(Path(tmp))
