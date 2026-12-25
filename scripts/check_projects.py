"""Exercise projects and two local models using a temporary personal profile."""

import argparse
import json
import os
import subprocess
import tempfile

import check_local as local
from check_decisions import review


def checks(env, server):
    def run(op, **cmd):
        return local.call(env, op=op, **cmd)[-1]

    def chats():
        return [body for path, body in server.seen if path == "/api/chat"]

    if server:
        server.multi = True
    models = run("models")["models"][:2]
    assert len(models) == 2
    run("delete_project", id=1, ok=False)
    run("create_project", name="   ", ok=False)
    project = run("create_project", name="Ideas")["project"]
    run("rename_project", id=project, name="Travel")
    run("create_project", name="travel", ok=False)
    assert run("history")["project"] == project
    shared = {
        "project": project,
        "models": models,
        "prompt": "What is the capital of France? Reply in one short sentence.",
    }
    run("compare", **dict(shared, models=models[:1] * 2), ok=False)
    run(
        "compare",
        **dict(shared, models=[models[0], dict(models[1], digest="0" * 64)]),
        ok=False,
    )
    assert not run("history")["threads"]
    if server:
        assert not chats()
    events = local.call(env, op="compare", **shared)
    assert {e["lane"] for e in events if e["event"] == "delta"} == {0, 1}
    result = events[-1]
    tid = result["id"]
    assert run("history", id=tid) == result
    for i, t in enumerate(result["turns"]):
        assert (
            t["lane"] == i
            and t["state"] == "complete"
            and t["answer"].strip()
            and t["output_tokens"] > 0
        )
        print(
            models[i]["name"],
            models[i]["digest"][:12],
            t["output_tokens"],
            "tokens",
            t["answer"][:100],
        )
    if not server:
        review(env, result)
    if server:
        assert chats()[0]["messages"] == chats()[1]["messages"]
    run("rename", id=tid, title="Capitals")
    assert run("search", query="CAPITALS")["threads"][0]["id"] == tid
    assert run("search", query="France")["threads"][0]["snippet"]
    if server:
        assert run("search", query="OTHER world")["threads"][0]["id"] == tid
    run("delete_project", id=project, ok=False)
    run("select_project", id=1)
    assert not run("search", query="France")["threads"]
    run("history", id=tid, ok=False)
    run("delete", id=tid, ok=False)
    run("rename", id=tid, title="Hidden", ok=False)
    run("fork", id=tid, turn=result["turns"][0]["id"], ok=False)
    run("compare", **shared, ok=False)
    run("select_project", id=project)
    run("send", id=tid, lane=1, model=models[0], prompt="Model mismatch", ok=False)
    follow = run(
        "send", id=tid, lane=1, model=models[1], prompt="Name one museum there."
    )
    assert follow["turns"][-1]["state"] == "complete"
    later = run(
        "compare",
        id=tid,
        **dict(shared, prompt="Which river flows through the city? Reply briefly."),
    )
    assert len(later["turns"]) == 5 and all(
        t["state"] == "complete" for t in later["turns"]
    )
    if server:
        by_model = {
            b["model"]: [m["content"] for m in b["messages"]] for b in chats()[-2:]
        }
        left, right = [by_model[m["name"]] for m in models]
        assert len(left) == 3 and left[1] == "Hello world"
        assert len(right) == 5 and right[1:4] == [
            "Other world",
            "Name one museum there.",
            "Other world",
        ]
    branch = run(
        "fork", id=tid, turn=follow["turns"][-1]["id"], edit="Name a landmark there."
    )
    assert (
        len(branch["turns"]) == 2
        and branch["turns"][0]["answer"] == result["turns"][1]["answer"]
    )
    assert branch["turns"][1]["state"] == "complete"
    metadata = next(t for t in branch["threads"] if t["id"] == branch["id"])
    assert metadata["parent"] == tid and metadata["second"] is None
    assert metadata["title"] == f"Branch {branch['id']} · Name a landmark there."
    if server:
        assert [m["content"] for m in chats()[-1]["messages"]] == [
            shared["prompt"],
            "Other world",
            "Name a landmark there.",
        ]
    assert run("history", id=tid)["turns"] == later["turns"]
    fork = run("fork", id=tid, turn=result["turns"][0]["id"])
    assert len(fork["turns"]) == 1
    run("delete", id=tid)
    reopened = run("history", id=branch["id"])
    assert reopened["turns"] == branch["turns"]
    assert all(t["parent"] is None for t in reopened["threads"])
    for thread in [fork, branch]:
        run("delete", id=thread["id"])
    assert run("search", query="France")["threads"] == []
    print(
        "Project isolation, search, both lanes, private follow-up and independent branches passed."
    )
    if server:
        server.kind = "drop_second"
        failed = local.call(env, op="compare", ok=False, **shared)
        assert [t["state"] for t in failed[-2]["turns"]] == ["complete", "interrupted"]
        run("fork", id=failed[0]["id"], turn=failed[-2]["turns"][1]["id"], ok=False)
        run("delete", id=failed[0]["id"])
        server.kind = "hold_second"
        with subprocess.Popen(
            [local.WORKER], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE
        ) as proc:
            proc.stdin.write(local.request(op="compare", **shared))
            proc.stdin.flush()
            while True:
                event = json.loads(proc.stdout.readline())
                if event["event"] == "delta" and event["lane"] == 1:
                    break
            rest, _ = proc.communicate(b'{"stop":1}\n', timeout=6)
            server.release.set()
            history = json.loads(rest.splitlines()[-1])
            assert [t["state"] for t in history["turns"]] == ["complete", "interrupted"]
            assert run("history", id=history["id"]) == history
            run("delete", id=history["id"])
        print("Independent failure and per-lane cancellation passed.")
    assert run("delete_project", id=project)["project"] == 1


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    cli.add_argument("--live", action="store_true")
    args = cli.parse_args()
    with tempfile.TemporaryDirectory() as profile:
        server = None if args.live else local.fixture()
        try:
            checks(dict(os.environ, XDG_DATA_HOME=profile, HOME=profile), server)
        finally:
            if server:
                server.release.set()
                server.shutdown()
                server.server_close()
