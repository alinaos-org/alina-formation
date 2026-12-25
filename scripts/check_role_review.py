"""Offline review of independently prepared, local and pasted replies."""

import json
import sqlite3
import tempfile
from pathlib import Path

import check_live
import check_local as local
from check_archive import cli, support
from check_develop import DRAFT, PLAN, command, op, preview
from check_manual import manual
from check_scheduler import counts, policy, run
from check_scores import by_origin, scores


def pasted(env, draft, text):
    packet = preview(env, draft)
    result = op(env, "record_manual", **manual(draft, packet, text))
    return result["answer"]["link"]


def prepare(env, turns, ok=True, project=1):
    data = op(env, "preview_review", project=project, turns=turns, ok=ok)
    if ok:
        return data["preview"]


def save(env, preview, ok=True, **edits):
    args = {
        "project": 1,
        "turns": [i["source"]["turn"] for i in preview["items"]],
        "ticket": preview["ticket"],
        "accept_different": preview["different"],
    }
    return local.call(env, op="compare_roles", ok=ok, **(args | edits))[-1]


def test(home, server):
    env = check_live.setup(home, home / "data")
    root = home / "data/formation"
    path = home / "queue.rs"
    path.write_text("keep private\nlet attempt = next();\n")
    manual_draft = DRAFT | {
        "member": PLAN | {"provider": "unharnessed", "role": "Developer"},
        "file": {"path": str(path), "lines": [2, 2]},
    }
    one = pasted(env, manual_draft, "Reserve a slot before starting the job.")
    two = pasted(env, manual_draft, "Try a write-ahead record instead.")
    _, cmd, key = command(env, DRAFT | {"also": ["gemini"]})
    pair = run(env, cmd, key)[-1]
    chat = DRAFT | {"member": PLAN | {"provider": "ollama"}, "local": local.MODEL}
    _, cmd, key = command(env, chat)
    local_turn = run(env, cmd, key)[-1]["turns"][0]["id"]
    a, b = [t["id"] for t in pair["turns"]]
    inputs = [one["turn"], b, local_turn, a]
    before = policy(env)
    seen = list(server.seen)
    assert counts(root) == [0, 1, 1]
    assert len(by_origin(scores(env))) == 3
    for bad in [[], [a], [a, a], [a, b, b], inputs + [two["turn"]], [a, -1]]:
        prepare(env, bad, False)
    prepare(env, inputs, False, project=2)
    same = prepare(env, [a, b])
    assert not same["different"] and not same["repeated"]
    save(env, same, False, accept_different=True)
    same_copy = save(env, same)
    assert len(same_copy["turns"]) == 2
    repeated = prepare(env, [one["turn"], two["turn"]])
    assert repeated["repeated"] and not repeated["different"]
    three = prepare(env, [two["turn"], one["turn"], a])
    assert three["repeated"] and three["different"]
    three_chat = save(env, three)
    assert len(three_chat["turns"]) == 3
    prepare(env, [three_chat["turns"][0]["id"], a], False)
    review = prepare(env, inputs)
    assert review["different"] and not review["repeated"]
    assert "keep private" not in json.dumps(review) and str(home) not in json.dumps(
        review
    )
    ticket = review["ticket"]
    for change in [
        {"accept_different": False},
        {"project": 2},
        {"turns": inputs[::-1]},
        {"turns": inputs[:3]},
        {"ticket": ticket | {"issued_at": 0}},
        {"ticket": ticket | {"binding": "0" * 64}},
    ]:
        save(env, review, False, **change)
    history = save(env, review)
    save(env, review, False)
    thread = history["threads"][0]
    assert thread["role_run"] and not thread["live"]
    assert [s["turn"] for s in thread["sources"]] == inputs
    assert [s["origin"] for s in thread["sources"]] == [
        "manual",
        "gemini",
        "ollama",
        "claude_code",
    ]
    assert not history.get("ratings")
    assert [t["lane"] for t in history["turns"]] == list(range(4))
    assert [t["prompt"] for t in history["turns"]] == [
        i["prompt"] for i in review["items"]
    ]
    assert not local.call(env, op="comparison_choices", project=1)[-1]["choices"]
    assert len(op(env, "home")["home"]["recent"]) == 5
    print(
        "Two to four original replies, stable ordering, repeated tool disclosure, explicit differences and replay denial passed."
    )

    key = history["id"]
    first = history["turns"][0]["id"]
    local.call(
        env,
        op="rate",
        id=key,
        project=1,
        turn=first,
        revision=0,
        preference="useful",
        ok=False,
    )
    local.call(
        env,
        op="retry_live",
        id=key,
        project=1,
        turn=first,
        included_only_confirmed=True,
        ok=False,
    )
    decision = {
        "title": "Protect work across restarts",
        "conclusion": "Persist an attempt before dispatch.",
        "dissent": "Journal or database transaction?",
        "revision": 0,
        "citations": [
            {"turn": t["id"], "quote": t["answer"]} for t in history["turns"]
        ],
    }
    saved = local.call(env, op="save_decision", id=key, decision=decision)[-1][
        "decision"
    ]
    result = local.call(
        env, op="export_decision", id=key, revision=saved["revision"], format="json"
    )[-1]
    evidence = json.loads(Path(result["path"]).read_text())["evidence"]
    assert (
        "unverified" in evidence[0]["source"] and "Unharnessed" in evidence[0]["model"]
    )
    rows = by_origin(scores(env))
    assert len(rows) == 3 and all(row["cited"] == 1 for row in rows.values())
    handoff = DRAFT | {"prior": {"turn": first, "quote": "Reserve a slot"}}
    assert json.loads(preview(env, handoff)["text"])["evidence"]["unverified_manual"]
    assert policy(env) == before and server.seen == seen and counts(root) == [0, 1, 1]
    support(env, True)
    print(
        "No new runs, costs, ratings or retries. Four citations, original-only contributions and unverified manual relay passed."
    )

    backup = home / "review.sqlite3"
    cli(env, "--backup", backup)
    other = home / "copy"
    clone = check_live.setup(other, other / "data")
    cli(clone, "--restore", backup)
    assert local.call(clone, op="history", id=key)[-1]["decision"] == saved
    for i, sql in enumerate(
        [
            f"UPDATE turns SET prompt='changed' WHERE id={first}",
            f"UPDATE turns SET answer='changed' WHERE id={first}",
            f"UPDATE turns SET duration_ns=1 WHERE id={first}",
            f"DELETE FROM role_copies WHERE turn={first}",
            f"UPDATE role_copies SET source_turn={two['turn']} WHERE turn={first}",
            f"UPDATE role_copies SET model='Other' WHERE turn={first}",
            f"UPDATE role_reviews SET different=0 WHERE thread={key}",
            f"DELETE FROM source_spans WHERE thread={key}",
            "DROP TRIGGER inherit_on_role_copy",
        ]
    ):
        fresh = home / ("altered-" + str(i))
        fork = check_live.setup(fresh, fresh / "data")
        cli(fork, "--restore", backup)
        with sqlite3.connect(fresh / "data/formation/chats.sqlite3") as db:
            db.execute(sql)
        support(fork, False)
    print(
        "Verified backup and restore. Nine changes to saved provenance and copy integrity refused."
    )

    unsaved = prepare(env, inputs)
    local.call(env, op="delete", id=one["thread"])
    save(env, unsaved, False)
    support(env, True)
    kept = local.call(env, op="history", id=key)[-1]
    assert kept["decision"] == saved and kept["turns"] == history["turns"]
    assert json.loads(preview(env, handoff)["text"])["evidence"]["unverified_manual"]
    ref = kept["files"][0]["id"]
    plan = local.call(
        env, op="preview_cleanup", project=1, scope={"source": {"reference": ref}}
    )[-1]["plan"]
    local.call(env, op="apply_cleanup", ticket=plan["ticket"], confirmation="DELETE 3")
    op(env, "preview", False, draft=handoff)
    local.call(env, op="delete", id=same_copy["id"])
    save(env, same, False)
    support(env, True)
    assert counts(root) == [0, 1, 1] and server.seen == seen
    print(
        "Independent deletion, surviving provenance, source withdrawal, invalidated handoff and durable replay refusal passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        test(Path(tmp), local.fixture())
