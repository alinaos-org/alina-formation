"""Byte-for-byte versioned exports and local evidence checks on disposable data."""

import json
import sqlite3
import tempfile
from pathlib import Path

import check_local as local
from check_scheduler import run
from check_shared_sources import profile
from verify_review import digest, verify


def seed(home, server):
    env = profile(home)
    server.multi = True
    a = home / "design.txt"
    b = home / "limits.md"
    a.write_text("unselected-private\nselected-α\nlast note\n")
    b.write_text("private first line\nlocal only\n")
    q = "Review the recovery plan λ."
    selection = {
        "project": 1,
        "id": None,
        "model": local.MODEL,
        "second": local.SECOND,
        "prompt": q,
        "path": str(a),
        "lines": [2, 3],
        "additional": [{"path": str(b), "lines": [2, 2]}],
    }
    snap = local.call(env, op="source", selection=selection)[-1]["snapshot"]
    cmd = {"op": "source", "selection": selection, "proof": snap["proof"]}
    h = run(env, cmd, "detailed-report-seed1")[-1]
    assert h["threads"][0]["title"] == q
    cites = [{"turn": t["id"], "quote": t["answer"].split()[0]} for t in h["turns"]]
    record = {
        "title": "On restart",
        "conclusion": "Recover both lanes.\n# Literal heading",
        "dissent": "Check the second model.",
        "citations": cites,
        "revision": 0,
    }
    decision = local.call(env, op="save_decision", id=h["id"], decision=record)[-1][
        "decision"
    ]
    return env, h, decision, [a, b], q


def rejects(check):
    try:
        check()
    except ValueError:
        return
    raise AssertionError("Bad source accepted")


def exercise(home, server):
    env, h, d, files, prompt = seed(home, server)
    dbfile = home / "formation/chats.sqlite3"
    before = len(server.seen)
    downloads = home / "Downloads"

    def call(op, ok=True, **fields):
        return local.call(env, op=op, ok=ok, **fields)[-1]

    options = {
        "project": 1,
        "id": h["id"],
        "revision": d["revision"],
        "format": "json",
        "questions": False,
    }

    def preview(**fields):
        return call("preview_report", options=options | fields)["preview"]

    def save(report, filename, ok=True, **patch):
        return call(
            "save_report", ok=ok, ticket=report["ticket"] | patch, filename=filename
        )

    no = preview()
    assert not downloads.exists()
    assert prompt not in no["text"] and all(
        x["question_omitted"] for x in json.loads(no["text"])["attempts"]
    )
    for name in [
        "",
        ".",
        "/dev/null",
        "a/b",
        "secret.json",
        "a" * 97,
        "..",
        "\\",
        "line\nbreak",
    ]:
        save(no, name, False)
    for fields in [
        {"options": options | {"questions": True}},
        {"proof": "0" * 64},
        {"issued": 0},
        {"issued": no["ticket"]["issued"] + 600},
    ]:
        save(no, "blocked", False, **fields)
    assert not downloads.exists()
    other = home / "other"
    other.mkdir()
    downloads.symlink_to(other, target_is_directory=True)
    save(no, "blocked", False)
    assert list(other.iterdir()) == []
    downloads.unlink()
    detailed = preview(questions=True)
    result = Path(save(detailed, "review-copy")["path"])
    assert result == downloads / "review-copy.json"
    assert (
        result.read_bytes() == detailed["text"].encode()
        and digest(result.read_bytes()) == detailed["sha256"]
    )
    assert result.stat().st_mode & 0o777 == 0o600
    save(no, "review-copy", False)
    assert digest(result.read_bytes()) == detailed["sha256"]
    broken = downloads / "duplicate.json"
    broken.symlink_to(home / "untouched")
    save(detailed, "duplicate", False)
    assert not (home / "untouched").exists() and len(list(downloads.iterdir())) == 2
    data = json.loads(result.read_text())
    assert (
        data["version"] == 2
        and data["thread"] == h["id"]
        and data["prepared_utc"].endswith("Z")
    )
    sources = {}
    for attempt, turn in zip(data["attempts"], h["turns"], strict=True):
        assert attempt["question"] == prompt and not attempt["question_omitted"]
        assert attempt["turn"] == turn["id"] and attempt["answer_sha256"] == digest(
            turn["answer"].encode()
        )
        assert (
            attempt["usage"]["input_tokens"] == 8
            and attempt["usage"]["output_tokens"] == 2
        )
        assert (
            attempt["usage"]["active_ms"] is not None
            and attempt["usage"]["retry"] is False
        )
        source = home / f"answer-{turn['id']}"
        source.write_bytes(turn["answer"].encode())
        sources[turn["id"]] = source
        with sqlite3.connect(dbfile) as db:
            payload = db.execute(
                "SELECT payload FROM local_outbox WHERE turn=?", [turn["id"]]
            ).fetchone()[0]
            assert attempt["staged_request_sha256"] == digest(payload)
        assert attempt["direct_file_ranges"] == [
            {"file_sha256": digest(f.read_bytes()), "first_line": 2, "last_line": last}
            for f, last in zip(files, [3, 2], strict=True)
        ]
    md = preview(format="markdown", questions=True)
    doc = Path(save(md, "review-copy")["path"])
    assert (
        doc.suffix == ".md"
        and doc.read_bytes() == md["text"].encode()
        and "\n    # Literal heading" in md["text"]
    )
    brief = Path(
        call("export_decision", format="json", id=h["id"], revision=d["revision"])[
            "path"
        ]
    )
    assert (
        json.loads(brief.read_text())["version"] == 1
        and prompt not in brief.read_text()
    )
    assert digest(files[0].read_bytes()) not in brief.read_text()
    for text in [detailed["text"], no["text"], md["text"]]:
        for secret in [
            "unselected-private",
            "selected-α",
            "last note",
            "private first line",
            "local only",
            str(home),
            "Hello world",
            "Other world",
            "PRIVATE_REASONING",
            "request_id",
        ]:
            assert secret not in text
    print(
        "Exact report previews, question opt-in, limited disclosures, private files, symlink, overwrite, expiry, ambiguous names and brief export compatibility passed."
    )
    info = verify(result, files, sources, detailed["sha256"])
    assert (
        info["all_referenced_originals_supplied"]
        and info["checked_excerpts"] == info["matched_file_versions"] == 2
    )
    assert not verify(result, files[:1], {})["all_referenced_originals_supplied"]
    changed = home / "changed"
    changed.write_text("Different bytes")
    rejects(lambda: verify(result, [changed], sources))
    rejects(lambda: verify(result, files, dict.fromkeys(sources, changed)))
    rejects(lambda: verify(result, files, sources, "0" * 64))
    for update in [
        {"answer_sha256": "garbage"},
        {"turn": True},
        {"question_omitted": True},
        {"direct_file_ranges": {}},
        {"file_contents_omitted": False},
    ]:
        invalid = json.loads(result.read_text())
        invalid["attempts"][0].update(update)
        changed.write_text(json.dumps(invalid))
        rejects(lambda: verify(changed, [], {}))
    changed.write_text('{"version":1,' + result.read_text()[1:])
    rejects(lambda: verify(changed, files, sources))
    data["evidence"][0]["quote"] = "World"
    changed.write_text(json.dumps(data))
    rejects(lambda: verify(changed, files, sources))
    data["evidence"][0]["quote"] = "Hello"
    data["attempts"][0]["direct_file_ranges"][0]["last_line"] = 500
    changed.write_text(json.dumps(data))
    rejects(lambda: verify(changed, files, sources))
    call("create_project", name="Other")
    save(no, "wrong-project", False)
    call("select_project", id=1)
    with sqlite3.connect(dbfile) as db:
        db.execute(
            "UPDATE turns SET answer=answer||' extra' WHERE id=?", [h["turns"][0]["id"]]
        )
    save(no, "stale", False)
    updated = preview()
    call("save_decision", id=h["id"], decision=d | {"conclusion": "New choice"})
    save(updated, "changed", False)
    call("preview_report", ok=False, options=options)
    call("delete", id=h["id"])
    save(updated, "gone", False)
    assert (
        not (downloads / "gone.json").exists()
        and result.read_bytes() == detailed["text"].encode()
        and len(server.seen) == before
    )
    print(
        "Independent answer, excerpt, offset, source version and preview hash checks passed. Rejected changed decisions, source answers, project switches and deletion."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        server = local.fixture()
        try:
            exercise(Path(tmp), server)
        finally:
            server.shutdown()
            server.server_close()
