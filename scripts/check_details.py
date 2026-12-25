"""Saved decision fields require a separate opt-in before portable export."""

import json
import tempfile
from pathlib import Path

import check_local as local
from check_reports import rejects, seed
from check_shared_sources import archive, profile
from verify_review import verify


def exercise(home, server):
    env, chat, saved, files, prompt = seed(home, server)
    before = len(server.seen)
    details = {
        "rationale": "Preserve the receipt.\n# Literal rationale Ω",
        "alternatives": "Submit again immediately.",
        "open_questions": "Has the client stopped?",
        "acceptance_evidence": "Two restart tests.\n\tA and B.",
    }

    def op(name, ok=True, **kw):
        return local.call(env, op=name, id=chat["id"], ok=ok, **kw)[-1]

    def preview(d, ok=True, **kw):
        options = {
            "project": 1,
            "id": chat["id"],
            "revision": d["revision"],
            "format": "json",
            "questions": False,
        }
        return local.call(env, op="preview_report", ok=ok, options=options | kw)[
            -1
        ].get("preview")

    preview(saved, False, include_details=True)
    for changes in (
        {"rationale": "\u0000"},
        {"open_questions": "X" * 2001},
        {"body": "unknown"},
    ):
        op("save_decision", False, decision=saved | {"details": details | changes})
    assert op("history")["decision"] == saved
    d = op("save_decision", decision=saved | {"details": details})["decision"]
    assert d["details"] == details and op("history")["decision"] == d
    for fmt in ("json", "markdown"):
        brief = Path(op("export_decision", revision=d["revision"], format=fmt)["path"])
        assert "Literal rationale" not in brief.read_text()
        assert "Literal rationale" not in preview(d, format=fmt, questions=True)["text"]
    md = preview(d, format="markdown", include_details=True)["text"]
    assert (
        "    # Literal rationale Ω" in md
        and prompt not in md
        and "\n# Literal rationale" not in md
    )
    both = preview(d, questions=True, include_details=True)
    assert (
        prompt in both["text"]
        and json.loads(both["text"])["decision_details"] == details
    )
    report = preview(d, include_details=True)
    ticket = report["ticket"]
    assert prompt not in report["text"]
    local.call(
        env,
        op="save_report",
        ticket=ticket | {"options": ticket["options"] | {"include_details": False}},
        filename="swapped",
        ok=False,
    )
    local.call(env, op="save_report", ticket=ticket, filename="review")
    path = home / "Downloads/review.json"
    assert (
        path.read_text() == report["text"]
        and verify(path, files, {}, report["sha256"])["matched_file_versions"] == 2
    )
    malformed = json.loads(path.read_text())
    malformed["decision_details"]["unexpected"] = 1
    bad = home / "malformed.json"
    bad.write_text(json.dumps(malformed))
    rejects(lambda: verify(bad, [], {}))
    # Existing clients do not know the fields. Omission is distinct from clearing.
    older = {k: v for k, v in d.items() if k != "details"}
    updated = op("save_decision", decision=older | {"title": "Keep receipts"})[
        "decision"
    ]
    assert updated["details"] == details
    op("save_decision", False, decision=d)
    local.call(env, op="save_report", ticket=ticket, filename="expired", ok=False)
    backup = home / "backup.sqlite3"
    archive(env, "--backup", backup)
    restored = profile(home / "other")
    archive(restored, "--restore", backup)
    assert local.call(restored, op="history", id=chat["id"])[-1]["decision"] == updated
    clear = op(
        "save_decision", decision=updated | {"details": dict.fromkeys(details, "")}
    )["decision"]
    assert "details" not in clear and "details" not in op("history")["decision"]
    preview(clear, False, include_details=True)
    assert len(server.seen) == before
    print(
        "Revision, legacy edits, separate permissions, Markdown, verified JSON, malformed data, stale tickets, restore and explicit clearing passed without model access."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        server = local.fixture()
        try:
            exercise(Path(tmp), server)
        finally:
            server.shutdown()
            server.server_close()
