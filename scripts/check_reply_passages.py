"""Group exact excerpts from two through four tools with no real client or model."""

import json
import sqlite3
import tempfile
from pathlib import Path

import check_live
import check_local as local
from check_archive import cli, support
from check_develop import DRAFT, PLAN, command, op, preview
from check_manual import manual
from check_role_review import pasted, prepare, save
from check_scheduler import counts, run
from check_scores import by_origin, scores


def passages(env, turns, quotes=None):
    data = prepare(env, turns)
    if quotes is None:
        quotes = [item["answer"] for item in data["items"]]
    return {
        "review_hash": data["review_hash"],
        "accept_different": data["different"],
        "quotes": [
            {"turn": turn, "quote": quote}
            for turn, quote in zip(turns, quotes, strict=True)
        ],
    }


def test(home, server):
    env = check_live.setup(home, home / "data")
    root = home / "data/formation"
    db_path = root / "chats.sqlite3"

    def query(sql):
        with sqlite3.connect(db_path) as db:
            return db.execute(sql).fetchall()

    def mutate(sql):
        with sqlite3.connect(db_path) as db:
            assert db.execute(sql).rowcount

    path = home / "cache.rs"
    path.write_text("untouched\nconst NO_DISCLOSURE: u8 = 0;\n")
    input_a = DRAFT | {
        "member": PLAN | {"provider": "unharnessed", "role": "Original marker"},
        "brief": DRAFT["brief"] | {"objective": "Confidential original request."},
        "file": {"path": str(path), "lines": [2, 2]},
    }
    first = pasted(
        env, input_a, "Unselected preface\nCheck 東京 first.\nPrivate footer"
    )
    second = pasted(env, input_a, "A write and a receipt must commit together.")
    _, send, key = command(env, DRAFT | {"also": ["gemini"]})
    pair = run(env, send, key)[-1]
    a, b = [t["id"] for t in pair["turns"]]
    offline = DRAFT | {"member": PLAN | {"provider": "ollama"}, "local": local.MODEL}
    _, send, key = command(env, offline)
    third = run(env, send, key)[-1]
    c = third["turns"][0]["id"]
    turns = [first["turn"], b, c, a]
    data = prepare(env, turns)
    texts = [x["answer"] for x in data["items"]]
    texts[0] = "東京 first."
    group = passages(env, turns, texts)
    msg = DRAFT | {
        "member": PLAN | {"provider": "codex", "role": "Reviewer"},
        "passages": group,
    }
    before = counts(root)
    local_calls = list(server.seen)
    assert before == [0, 1, 1]
    assert len(by_origin(scores(env))) == 3
    for selected, different, repeated in [
        ([a, b], False, False),
        ([first["turn"], second["turn"]], False, True),
        ([a, b, first["turn"]], True, False),
        ([a, b, first["turn"], second["turn"]], True, True),
    ]:
        choice = passages(env, selected)
        assert choice["accept_different"] == different
        result = json.loads(preview(env, msg | {"passages": choice})["text"])[
            "reply_review"
        ]
        assert (
            result["different_inputs"] == different
            and result["repeated_tool"] == repeated
        )
    print("Groups of 2, 3 and 4, repeated tools, equal and different inputs passed.")
    bad = group["quotes"]
    wrong = [
        {"review_hash": "a" * 64},
        {"accept_different": False},
        {"quotes": []},
        {"quotes": bad[:1]},
        {"quotes": bad + [bad[0]]},
        {"quotes": bad[::-1]},
        {"quotes": [bad[0], bad[0]]},
        {"quotes": [bad[0] | {"quote": "東京 footer"}] + bad[1:]},
        {"quotes": [bad[0] | {"quote": " "}] + bad[1:]},
        {"quotes": [bad[0] | {"quote": "東京 first.", "manual": False}] + bad[1:]},
    ]
    for diff in wrong:
        op(env, "preview", False, draft=msg | {"passages": group | diff})
    op(env, "preview", False, draft=msg | {"prior": bad[0]})
    local.call(env, op="create_project", name="Other project")
    op(env, "preview", False, draft=msg | {"project": 2})
    local.call(env, op="select_project", id=1)
    too_large = pasted(env, input_a, "界" * 2300)
    huge = passages(env, [a, too_large["turn"]])
    assert "6144" in op(env, "preview", False, draft=msg | {"passages": huge})
    local.call(env, op="delete", id=too_large["thread"])
    packet, req, nonce = command(env, msg)
    assert packet["needs_evidence"] and len(packet["text"].encode()) <= 6144
    assert all(
        x not in packet["text"]
        for x in [
            "Private footer",
            "Unselected preface",
            "NO_DISCLOSURE",
            "Confidential original",
            "Original marker",
            "unharnessed",
            "-example",
            "review_hash",
            "source_turn",
            str(path),
        ]
    )
    info = json.loads(packet["text"])["reply_review"]
    assert info == {
        "different_inputs": True,
        "repeated_tool": False,
        "passages": [
            {
                "label": "ABCD"[i],
                "unverified_manual": i == 0,
                "partial": i == 0,
                "quote": t,
            }
            for i, t in enumerate(texts)
        ],
    }
    for delta in [
        {"share_evidence_confirmed": False},
        {"included_only_confirmed": False},
        {
            "draft": msg
            | {"passages": group | {"quotes": [bad[0] | {"quote": "東京"}] + bad[1:]}}
        },
        {"draft": msg | {"passages": None}},
        {"draft": msg | {"passages": group | {"quotes": bad[::-1]}}},
    ]:
        run(env, req | {"delivery": req["delivery"] | delta}, nonce, False)
    mutate(f"UPDATE turns SET answer=answer || '!' WHERE id={a}")
    run(env, req, nonce, False)
    mutate(f"UPDATE turns SET answer=substr(answer,1,length(answer)-1) WHERE id={a}")
    assert (
        counts(root) == before
        and server.seen == local_calls
        and not query("SELECT * FROM role_passages")
    )
    print(
        "Changed, inexact, repeated, reordered, cross-project, over-limit and unconfirmed selections denied with zero starts."
    )
    result = run(env, req, nonce)[-1]
    assert run(env, req, nonce)[0]["phases"] == ["complete"]
    assert counts(root) == [1, 1, 1] and server.seen == local_calls
    destination = result["id"]
    assert result["turns"][0]["prompt"] == packet["text"]
    assert (
        json.loads((root / "codex/requests").read_text().splitlines()[-1])
        == packet["text"]
    )
    assert query("SELECT source_turn FROM role_passages ORDER BY position") == [
        (i,) for i in turns
    ]
    assert query(
        "SELECT count(*) FROM source_spans WHERE thread=" + str(destination)
    ) == [(1,)]
    assert len(by_origin(scores(env))) == 4
    manual_dest = msg | {"member": PLAN | {"provider": "cursor"}}
    pending = manual(manual_dest, preview(env, manual_dest), "Summarize the conflict.")
    op(env, "record_manual", False, **(pending | {"share_evidence_confirmed": False}))
    recorded = op(env, "record_manual", **pending)["answer"]
    assert recorded["link"]["model"].startswith("Cursor")
    assert (
        len(by_origin(scores(env))) == 4
        and len(query("SELECT * FROM role_passages")) == 8
    )
    # A downstream original inherits the file even when the immediate inputs are excerpts.
    onward = pasted(
        env,
        DRAFT
        | {
            "member": PLAN | {"provider": "other"},
            "prior": {"turn": recorded["link"]["turn"], "quote": "the conflict"},
        },
        "Document the final choice.",
    )
    support(env, True)
    backup = home / "archive.sqlite3"
    cli(env, "--backup", backup)
    print(
        "Exact reviewed bytes sent once, manual destination, replay and downstream withdrawal links passed."
    )
    for i, sql in enumerate(
        [
            "DELETE FROM role_passages WHERE position=2",
            "UPDATE role_passages SET source_hash=lower(hex(zeroblob(32))) WHERE position=0",
            "UPDATE role_passages SET link_hash=lower(hex(zeroblob(32))) WHERE position=1",
            f"UPDATE role_passages SET source_turn={second['turn']} WHERE position=0",
            f"UPDATE role_passages SET source_chat={second['thread']} WHERE position=0",
            f"UPDATE turns SET answer='mismatch' WHERE id={b}",
            f"DELETE FROM source_spans WHERE thread={destination}",
            f"DELETE FROM source_spans WHERE thread={onward['thread']}",
            "DROP INDEX role_passage_origins",
        ]
    ):
        fresh = home / str(i)
        clone = check_live.setup(fresh, fresh / "data")
        cli(clone, "--restore", backup)
        with sqlite3.connect(fresh / "data/formation/chats.sqlite3") as db:
            db.execute(sql)
        support(clone, False)
    print(
        "Nine damaged archives rejected. Surviving sources match the checked inputs and passages."
    )
    old = manual(manual_dest, preview(env, manual_dest))
    local.call(env, op="delete", id=first["thread"])
    op(env, "record_manual", False, **old)
    op(env, "preview", False, draft=msg)
    support(env, True)
    local.call(env, op="delete", id=pair["id"])
    local.call(env, op="delete", id=third["id"])
    support(env, True)
    kept = local.call(env, op="history", id=destination)[-1]
    assert kept["turns"][0]["prompt"] == packet["text"]
    ref = kept["files"][0]["id"]
    plan = local.call(
        env, op="preview_cleanup", project=1, scope={"source": {"reference": ref}}
    )[-1]["plan"]
    local.call(env, op="apply_cleanup", ticket=plan["ticket"], confirmation="DELETE 4")
    support(env, True)
    assert not query("SELECT * FROM role_passages") and not query(
        "SELECT * FROM role_runs"
    )
    assert counts(root) == [1, 1, 1] and path.read_text().startswith("untouched")
    print(
        "Deletion withheld a pending transfer. Removing all parents retained the prior packet. Withdrawing the file erased all four linked chats."
    )


def from_comparison(home):
    from check_followups import command as private
    from check_subscription_pair import PAIR

    env = check_live.setup(home, home / "data")
    root = home / "data/formation"
    data = run(env, PAIR, "current-open-pair-check")[-1]
    turns = [t["id"] for t in data["turns"]]

    def inspect(thread, ok=True):
        return op(env, "review_current", project=1, thread=thread, ok=ok)

    def source(thread):
        p = inspect(thread)["preview"]
        assert p["comparison"] == thread
        return {
            "comparison": thread,
            "review_hash": p["review_hash"],
            "accept_different": p["different"],
            "quotes": [
                {"turn": i["source"]["turn"], "quote": i["answer"]} for i in p["items"]
            ],
        }

    group = source(data["id"])
    assert (
        turns == [i["turn"] for i in group["quotes"]] and not group["accept_different"]
    )
    prepare(env, turns, False)
    follow = private(data, 0, "Follow-up limited to the first lane.")
    run(env, follow | {"included_only_confirmed": True}, "current-private-follow")
    assert group == source(data["id"]) and "Follow-up limited" not in json.dumps(
        inspect(data["id"])
    )
    for bad in [
        {"quotes": group["quotes"][::-1]},
        {"comparison": None},
        {"comparison": 999},
    ]:
        op(env, "preview", False, draft=DRAFT | {"passages": group | bad})
    target = DRAFT | {"member": PLAN | {"provider": "other"}, "passages": group}
    packet = preview(env, target)
    assert (
        PAIR["prompt"] not in packet["text"] and "Source evidence" not in packet["text"]
    )
    pasted(env, target, "Confirm the receipt before trying again.")
    support(env, True)
    assert counts(root) == [0, 2, 1]
    # Original replies stay usable after any later independent attempt.
    retry = {
        "op": "retry_live",
        "id": data["id"],
        "project": 1,
        "turn": turns[0],
        "included_only_confirmed": True,
    }
    ret = run(env, retry, "current-later-attempt")[-1]
    inspect(ret["id"], False)
    assert group == source(data["id"])
    support(env, True)
    # Reject the entire group if any lane is incomplete or cannot be verified.
    with sqlite3.connect(root / "chats.sqlite3") as db:
        for field, updated in [
            ("dispatch", "'queued'"),
            ("attempt", "2"),
            ("problem", "'stop'"),
            ("origin", "'ollama'"),
        ]:
            db.execute(
                f"UPDATE live_routes SET {field}={updated} WHERE turn=?", [turns[0]]
            )
            db.commit()
            inspect(data["id"], False)
            op(env, "preview", False, draft=target)
            db.execute(
                f"UPDATE live_routes SET {field}=? WHERE turn=?",
                [
                    {
                        "dispatch": "started",
                        "attempt": 1,
                        "origin": "claude_code",
                        "problem": None,
                    }[field],
                    turns[0],
                ],
            )
            db.commit()
    support(env, True)
    print(
        "Original subscription pair, private follow-up exclusion, retry, altered order and blocked lanes passed."
    )

    _, q, k = command(env, DRAFT | {"also": ["gemini"]})
    role = run(env, q, k)[-1]
    original = source(role["id"])
    review = prepare(env, [t["id"] for t in role["turns"]])
    saved = save(env, review)
    copied = source(saved["id"])
    assert copied["quotes"] == original["quotes"]
    pending = DRAFT | {"passages": copied}
    assert preview(env, pending)["needs_evidence"]
    local.call(env, op="delete", id=role["id"])
    inspect(saved["id"], False)
    op(env, "preview", False, draft=pending)
    support(env, True)
    local.call(env, op="delete", id=data["id"])
    support(env, True)
    op(env, "preview", False, draft=target)
    print(
        "Original roles and saved copies require matching live sources. Independent removals preserve historical packets."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        server = local.fixture()
        try:
            test(Path(tmp), server)
            from_comparison(Path(tmp) / "direct")
        finally:
            server.release.set()
            server.shutdown()
            server.server_close()
