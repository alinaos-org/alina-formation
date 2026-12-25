"""Carry a conclusion and dissent to new tools without copying the underlying chat."""

import json
import sqlite3
import tempfile
from pathlib import Path

import check_live
import check_local as local
from check_archive import SENTINEL, cli, support
from check_develop import DRAFT, PLAN, command, op, preview
from check_manual import manual
from check_role_review import pasted, prepare, save
from check_scheduler import counts, run
from check_tasks import DOC, save_task

EXTERNAL = DRAFT | {"member": PLAN | {"provider": "unharnessed"}}
OUTCOME = "Keep a journal of every attempt."
OBJECTION = "A database transaction may be simpler."
NAME = "Recover a queued request"
NOTE = "Révision interne"
TEXT = "Acknowledge the request after recording the claim."


def decision(env, path=None, extra=True):
    draft = EXTERNAL
    if path:
        path.write_text("Avoid repeats.\nHidden example line.\n")
        draft |= {"file": {"path": str(path), "lines": [1, 1]}}
    link = pasted(env, draft, TEXT)
    record = {
        "title": NAME,
        "conclusion": OUTCOME + (" " + NOTE if extra else ""),
        "dissent": OBJECTION,
        "revision": 0,
        "citations": [{"turn": link["turn"], "quote": TEXT}],
    }
    saved = local.call(env, op="save_decision", id=link["thread"], decision=record)[-1][
        "decision"
    ]
    return link, saved


def test(home):
    env = check_live.setup(home, home / "data")
    root = home / "data/formation"

    def find(query="", page=0):
        return op(env, "find_decisions", project=1, query=query, page=page)

    def inspect(key, project=1, ok=True):
        return op(env, "decision_source", project=project, key=key, ok=ok)

    assert not find()["total"]
    for _ in range(9):
        decision(env)
    path = home / "queue.rs"
    link, record = decision(env, path)
    assert find("réVISION")["total"] == 10 and len(find()["matches"]) == 9
    assert len(find("TRANSACTION", 1)["matches"]) == 1
    assert not find(TEXT)["total"]
    info = find("queued")["matches"][0]
    key = info["key"]
    origin = link["thread"]
    assert (
        key == {"thread": origin, "revision": record["revision"]}
        and info["has_dissent"]
    )
    assert set(info) == {"key", "title", "has_dissent"}
    source = inspect(key)["source"]
    assert source["citations"] == 1 and source["cites_unverified"]
    assert (
        source["conclusion"] == record["conclusion"] and source["dissent"] == OBJECTION
    )
    inspect(key | {"revision": key["revision"] - 1}, ok=False)
    other = local.call(env, op="create_project", name="Elsewhere")[-1]["project"]
    inspect(key, other, False)
    op(env, "find_decisions", False, query="", project=1, page=0)
    local.call(env, op="select_project", id=1)
    choice = {"key": key, "conclusion": OUTCOME, "dissent": OBJECTION}
    draft = DRAFT | {"decision": choice, "also": ["gemini"]}
    save_task(env, DOC | {"decision": choice}, 1, ok=False)
    for edit in [
        {"conclusion": "A fabricated sentence."},
        {"conclusion": OBJECTION},
        {"dissent": "An invented caveat."},
        {"conclusion": "", "dissent": ""},
        {"conclusion": "api_key=fixture"},
        {"cites_unverified": False},
        {"key": key | {"revision": key["revision"] - 1}},
    ]:
        op(env, "preview", False, draft=draft | {"decision": choice | edit})
    for skip in ("dissent", "conclusion"):
        part = json.loads(
            preview(env, draft | {"decision": choice | {skip: ""}})["text"]
        )["decision"]
        assert skip not in part and part["has_dissent"]
    packet, request, nonce = command(env, draft, share_evidence_confirmed=False)
    assert packet["needs_evidence"]
    data = json.loads(packet["text"])["decision"]
    assert data["conclusion"] == {"quote": OUTCOME, "partial": True}
    assert data["dissent"] == {"quote": OBJECTION, "partial": False}
    assert data["cites_unverified"] and data["has_dissent"]
    assert all(
        x not in packet["text"]
        for x in (
            NAME,
            NOTE,
            TEXT,
            "revision",
            "thread",
            path.name,
            "Avoid repeats.",
            "Hidden example line.",
        )
    )
    run(env, request, nonce, False)
    packet, request, nonce = command(env, draft)
    request["delivery"]["draft"] = draft | {"decision": choice | {"dissent": ""}}
    run(env, request, nonce, False)
    assert counts(root) == [0, 0, 0]
    print(
        "Unicode search and paging, project boundary, no implicit task retention, exact quotes, withheld fields, dissent and evidence confirmation passed."
    )

    packet, request, nonce = command(env, draft)
    pair = run(env, request, nonce)[-1]
    assert len(pair["turns"]) == 2 and all(
        t["prompt"] == packet["text"] for t in pair["turns"]
    )
    assert run(env, request, nonce)[0]["phases"] == ["complete", "complete"]
    manual_draft = EXTERNAL | {
        "decision": choice,
        "prior": {"turn": link["turn"], "quote": TEXT},
        "file": {"path": str(path), "lines": [1, 1]},
    }
    onward = pasted(env, manual_draft, "Track outstanding claims locally.")
    assert counts(root) == [0, 1, 1]
    support(env, True)
    dbfile = root / "chats.sqlite3"
    with sqlite3.connect(dbfile) as db:
        assert db.execute("select count(*) from role_decisions").fetchone() == (2,)
        assert db.execute(
            "select count(*) from source_spans where thread=?", (onward["thread"],)
        ).fetchone() == (1,)
    saved = save(env, prepare(env, [link["turn"], pair["turns"][0]["id"]]))
    record2 = record | {
        "revision": 0,
        "title": "Earlier review",
        "citations": [{"turn": saved["turns"][0]["id"], "quote": TEXT}],
    }
    second = local.call(env, op="save_decision", id=saved["id"], decision=record2)[-1][
        "decision"
    ]
    assert inspect({"thread": saved["id"], "revision": second["revision"]})["source"][
        "cites_unverified"
    ]
    print(
        "Confirmed independent delivery, replay, manual relay, unverified comparison and deduplicated file lineage passed."
    )

    backup = home / "snapshot.sqlite3"
    cli(env, "--backup", backup)
    for i, stmt in enumerate(
        [
            "delete from role_decisions",
            "update role_decisions set revision=1",
            "update role_decisions set link_hash=lower(hex(zeroblob(32)))",
            f"update decisions set conclusion='edited' where thread={origin}",
            f"delete from source_spans where thread={pair['id']}",
            "drop index role_decision_origins",
        ]
    ):
        dst = home / f"copy-{i}"
        clone = check_live.setup(dst, dst / "data")
        cli(clone, "--restore", backup)
        support(clone, True)
        with sqlite3.connect(dst / "data/formation/chats.sqlite3") as db:
            db.execute(stmt)
        support(clone, False)

    _, stale, old_id = command(env, draft)
    held = manual(manual_draft, preview(env, manual_draft))
    edited = record | {"conclusion": SENTINEL, "dissent": ""}
    changed = local.call(env, op="save_decision", id=origin, decision=edited)[-1][
        "decision"
    ]
    assert changed["revision"] > key["revision"]
    inspect(key, ok=False)
    run(env, stale, old_id, False)
    op(env, "record_manual", False, **held)
    op(env, "preview", False, draft=draft)
    assert run(env, request, nonce)[0]["phases"] == ["complete", "complete"]
    assert counts(root) == [0, 1, 1]
    support(env, True)
    local.call(env, op="delete", id=origin)
    support(env, True)
    old = local.call(env, op="history", id=pair["id"])[-1]
    assert old["turns"] == pair["turns"]
    ref = old["files"][0]["id"]
    plan = local.call(
        env, op="preview_cleanup", project=1, scope={"source": {"reference": ref}}
    )[-1]["plan"]
    local.call(env, op="apply_cleanup", ticket=plan["ticket"], confirmation="DELETE 3")
    with sqlite3.connect(dbfile) as db:
        assert db.execute("SELECT count(*) FROM role_decisions").fetchone() == (0,)
    assert counts(root) == [0, 1, 1]
    support(env, True)
    print(
        "Six damaged archives rejected. Changes and deletion blocked stale reuse. Preserved prior inputs, independent removal and withdrawal passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        test(Path(tmp))
