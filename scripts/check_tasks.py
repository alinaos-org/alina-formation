"""Persistent work without restoring attachments or permission to send."""

import json
import sqlite3
import tempfile
from pathlib import Path

import check_live
import check_local as local
from check_archive import cli, support
from check_develop import BRIEF, DRAFT, PLAN, command, op
from check_role_review import pasted
from check_scheduler import counts, policy, run

DOC = {"schema": "formation.task/1", "brief": BRIEF, "member": PLAN, "also": ["gemini"]}


def save_task(env, data, n, previous=None, ok=True, project=1):
    result = op(
        env,
        "save_task",
        ok=ok,
        project=project,
        data=data,
        request_id=f"{n:032x}",
        previous=previous,
    )
    if ok:
        return result["key"]


def trial(home):
    env = check_live.setup(home, home / "data")
    root = home / "data/formation"
    dbpath = root / "chats.sqlite3"
    before = policy(env)

    def tasks(query="", page=0):
        return op(env, "tasks", project=1, page=page, query=query)

    def read(key, ok=True, project=1):
        return op(env, "read_task", project=project, key=key, ok=ok)

    def remove(key, confirmed=True, ok=True, project=1):
        return op(
            env, "delete_task", project=project, key=key, confirmed=confirmed, ok=ok
        )

    assert tasks()["total"] == 0
    for idx, edit in enumerate(
        [
            {"schema": "formation.task/2"},
            {"file": "secret"},
            {"prior": {"turn": 1, "quote": "hidden"}},
            {"selected": "system model"},
            {"included_only_confirmed": True},
            {"run": True},
            {"reply": "raw answer"},
            {"member": PLAN | {"provider": "other"}},
            {"also": ["ollama"]},
            {"brief": BRIEF | {"constraints": "Authorization: Bearer sample"}},
            {"brief": BRIEF | {"decisions": "/home/fixture/token"}},
            {"brief": BRIEF | {"objective": "  "}},
            {"brief": BRIEF | {"questions": "\x1bTest"}},
        ]
    ):
        save_task(env, DOC | edit, 10 + idx, ok=False)
    thin = DOC | {"brief": BRIEF | {"constraints": "", "acceptance": ""}}
    first = save_task(env, thin, 1)
    save_task(env, DOC, 1, ok=False)
    assert read(first)["data"] == thin
    op(env, "preview", draft=DRAFT | {"task": first, "brief": thin["brief"]}, ok=False)
    key = save_task(env, DOC, 2, first)
    assert key == {"id": first["id"], "revision": 2}
    assert read(key)["data"] == DOC and not read(key)["replies"]
    read(first, False)
    save_task(env, thin, 3, first, False)
    remove(first, ok=False)
    remove(key, False, False)
    assert len(tasks("GEMINI")["tasks"]) == 1
    for i in range(10):
        save_task(
            env,
            DOC | {"brief": BRIEF | {"objective": f"Interruption {i} – Révision"}},
            100 + i,
        )
    assert tasks()["total"] == 11 and len(tasks()["tasks"]) == 9
    assert len(tasks(page=1)["tasks"]) == 2
    assert tasks("révision")["total"] == 10
    assert tasks("not found")["total"] == 0
    assert tasks("recOVERING")["total"] == 11
    assert policy(env) == before and counts(root) == [0, 0, 0]
    print(
        "Unfinished task, no grant, field restrictions, revision conflict, pagination, Unicode search and replay denial passed."
    )

    other = local.call(env, op="create_project", name="Separate")[-1]["project"]
    read(key, False, other)
    save_task(env, DOC, 200, key, False, other)
    remove(key, ok=False, project=other)
    other_key = save_task(env, DOC, 201, project=other)
    projects = local.call(env, op="history")[-1]["projects"]
    assert next(p for p in projects if p["id"] == other)["has_development"]
    local.call(env, op="delete_project", id=other, ok=False)
    local.call(env, op="select_project", id=1)
    op(env, "preview", draft=DRAFT | {"task": other_key}, ok=False)
    draft = DRAFT | {"task": key, "also": ["gemini"]}
    old, request, nonce = command(env, draft)
    latest = save_task(env, DOC, 202, key)
    run(env, request, nonce, False)
    assert counts(root) == [0, 0, 0]
    draft["task"] = latest
    packet, request, nonce = command(env, draft)
    assert packet["text"] == old["text"]
    assert (
        "task" not in json.loads(packet["text"]) and "request_id" not in packet["text"]
    )
    pair = run(env, request, nonce)[-1]
    assert counts(root) == [0, 1, 1]
    linked = DRAFT | {"member": PLAN | {"provider": "unharnessed"}, "task": latest}
    manual = pasted(env, linked, "Keep the original job identifier.")
    extra = pasted(
        env, DRAFT | {"member": PLAN | {"provider": "other"}}, "One separate reply."
    )
    assert not op(env, "read_answer", project=1, turn=extra["turn"])["answer"].get(
        "task"
    )
    links = read(latest)["replies"]
    assert [a["turn"] for a in links] == [
        manual["turn"],
        *[t["id"] for t in reversed(pair["turns"])],
    ]
    assert all(
        op(env, "read_answer", project=1, turn=t["turn"])["answer"]["task"] == latest
        for t in links
    )
    assert tasks("queue")["tasks"][0]["replies"] == 3
    support(env, True)
    print(
        "Project boundaries, denied nonempty removal, stale dispatch refusal, private task IDs and grouped original replies passed."
    )

    archive = home / "tasks.sqlite3"
    cli(env, "--backup", archive)
    copy = home / "restored"
    restored = check_live.setup(copy, copy / "data")
    cli(restored, "--restore", archive)
    assert op(restored, "read_task", project=1, key=latest) == read(latest)
    assert counts(copy / "data/formation") == [0, 0, 0]
    for i, sql in enumerate(
        [
            "UPDATE dev_tasks SET document='{}'",
            "UPDATE dev_tasks SET revision=revision+1",
            "UPDATE dev_tasks SET digest=printf('%064d',0)",
            f"UPDATE task_runs SET task={other_key['id']}, revision=1",
            f"DELETE FROM task_saves WHERE task={latest['id']} AND revision=1",
        ]
    ):
        folder = home / f"tamper-{i}"
        fork = check_live.setup(folder, folder / "data")
        cli(fork, "--restore", archive)
        with sqlite3.connect(folder / "data/formation/chats.sqlite3") as db:
            db.execute(sql)
        support(fork, False)
    remove(latest)
    read(latest, False)
    save_task(env, DOC, 1, ok=False)
    assert not op(env, "read_answer", project=1, turn=manual["turn"])["answer"].get(
        "task"
    )
    assert run(env, request, nonce)[-1]["phases"] == ["complete", "complete"]
    assert counts(root) == [0, 1, 1]
    with sqlite3.connect(dbpath) as db:
        assert db.execute("PRAGMA foreign_key_check").fetchall() == []
        assert db.execute("SELECT count(*) FROM task_runs").fetchone() == (0,)
        assert db.execute("SELECT count(*) FROM role_runs").fetchone() == (3,)
    local.call(env, op="select_project", id=other)
    remove(other_key, project=other)
    local.call(env, op="delete_project", id=other)
    support(env, True)
    print(
        "Restore, five invalid databases, safe task removal, retained chats, receipt and billing isolation passed."
    )


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        trial(Path(tmp))
