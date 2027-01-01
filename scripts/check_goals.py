"""Project isolation, target selection and immutable reviewed handoffs. No live clients."""

import argparse
import json
import sqlite3
import subprocess
import tempfile
from contextlib import ExitStack
from pathlib import Path
from unittest.mock import patch

import check_live
import check_local as local
from check_archive import cli, support
from check_develop import DRAFT, PLAN, command, op, preview
from check_manual import manual
from check_scheduler import counts, policy, run
from check_tasks import DOC, save_task

GOAL = {
    "outcome": "Make the log parser faster.",
    "verify": "Reduce p95 by 10% on fresh inputs. Preserve invalid input errors.",
    "feedback": "Use at most 128 MiB. Test a deeply nested record.",
    "workload": "auto",
}
BOOK = {
    "target": "linux_x64",
    "rattle": "auto",
    "goals": [GOAL, GOAL | {"outcome": "Private inactive objective"}],
    "active": 0,
}
PROVIDERS = (
    "claude_code",
    "gemini",
    "codex",
    "ollama",
    "grok_build",
    "cursor",
    "git_hub_copilot",
    "open_code",
    "chat_gpt",
    "gemini_cli",
    "claude_desktop",
    "other",
    "unharnessed",
)


def save(env, plan, previous=0, project=1, ok=True):
    result = op(env, "save_goals", ok=ok, project=project, previous=previous, plan=plan)
    if ok:
        assert result == {
            "kind": "goals",
            "project": project,
            "book": {"revision": previous + 1, "plan": plan},
        }
    return previous + 1


def get(env, project=1):
    return op(env, "goals", project=project)["book"]


def routes(env):
    rev = 0
    for target, preference, work, answer in [
        ("unknown", "auto", "kernel", "assess"),
        ("unknown", "required", "auto", "assess"),
        ("other", "required", "kernel", "incompatible"),
        ("other", "auto", "kernel", "standard"),
        ("linux_x64", "auto", "application", "standard"),
        ("linux_x64", "required", "application", "rattle_kernel"),
        ("linux_x64", "off", "kernel", "standard"),
        ("linux_x64", "auto", "kernel", "rattle_kernel"),
        ("linux_x64", "auto", "auto", "rattle_kernel"),
    ]:
        plan = BOOK | {
            "target": target,
            "rattle": preference,
            "goals": [GOAL | {"workload": work}],
        }
        rev = save(env, plan, rev)
        packet = preview(env, DRAFT | {"goals_revision": rev})
        detail = json.loads(packet["text"])["goal"]
        assert detail["approach"] == answer
        assert detail["rattle"] == preference and detail["target"] == target
    return rev


def rattle_handoffs(home):
    env = check_live.setup(home, home / "data")
    project = home / "search"
    fixture = Path(__file__).parent / "rattle-goal/scan"
    team = json.loads(
        (local.ROOT / "desktop/gpui/src/develop/teams/optimize.json").read_text()
    )
    rev = save(env, BOOK)
    terms = ("AnTT", "faults", "primitives", "invariants", "O3", "uncertainty")
    assert len(team["members"]) == len(terms)
    for rel in (
        "src/main.rt",
        "specs/Lib.antt",
        "proofs/Invariants.antt",
        "BUILD.bazel",
    ):
        path = project / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes((fixture / rel).read_bytes())
        query = {"root": str(project), "relative": rel, "first": 1, "changes": False}
        page = op(env, "read_file", project=1, query=query)["page"]
        end = min(len(page["text"].splitlines()), 16)
        excerpt = "".join(page["text"].splitlines(keepends=True)[:end])
        file = {"path": str(path), "lines": [1, end], "proof": page["proof"]}
        for member, term in zip(team["members"], terms, strict=True):
            assert term in member["instructions"]
            draft = DRAFT | {"goals_revision": rev, "member": member, "file": file}
            packet = preview(env, draft)
            record = json.loads(packet["text"])
            assert record["member"] == member
            assert record["goal"]["approach"] == "rattle_kernel"
            assert record["file"]["text"] == excerpt and str(home) not in packet["text"]
            assert packet["needs_evidence"]
        path.write_text(path.read_text() + "\n")
        op(
            env,
            "copy_packet",
            draft=draft,
            ticket=packet["ticket"],
            share_evidence_confirmed=True,
            ok=False,
        )
    for text, want in [
        ("Write documentation for a parser", "standard"),
        ("Implement the iPhone decoder screen", "standard"),
        ("Sort log records quickly", "rattle_kernel"),
        ("Improve indexing time", "assess"),
    ]:
        rev = save(env, BOOK | {"goals": [GOAL | {"outcome": text}]}, rev)
        packet = preview(env, DRAFT | {"goals_revision": rev})
        assert json.loads(packet["text"])["goal"]["approach"] == want
    assert counts(home / "data/formation") == [0] * 3
    print(
        "All six roles previewed exact Rattle, AnTT, proof and Bazel excerpts. Stale inputs blocked."
    )


def trial(home):
    env = check_live.setup(home, home / "data")
    root = home / "data/formation"
    before = policy(env)
    plain = preview(env, DRAFT)
    assert "goal" not in json.loads(plain["text"]) and not plain["needs_evidence"]
    assert get(env)["revision"] == 0
    for edit in [
        {"goals": []},
        {"active": 7},
        {"active": -1},
        {"goals": [GOAL] * 13},
        {"rattle": "skip_proof"},
        {"target": "guess"},
        {"execution": True},
        {"goals": [GOAL | {"feedback": "api_key=invalid"}]},
        {"goals": [GOAL | {"feedback": "x" * 361}]},
        {"goals": [GOAL | {"outcome": "  "}]},
        {"goals": [GOAL | {"verify": "\u202e"}]},
        {"goals": [GOAL | {"deploy": True}]},
    ]:
        save(env, BOOK | edit, ok=False)
    assert get(env)["revision"] == 0
    rev = save(env, BOOK)
    assert get(env) == op(env, "home")["home"]["goals"]
    save(env, BOOK, ok=False)  # replay of stale window
    op(env, "preview", ok=False, draft=DRAFT)
    op(
        env,
        "copy_packet",
        ok=False,
        draft=DRAFT,
        ticket=plain["ticket"],
        share_evidence_confirmed=False,
    )
    base = DRAFT | {"goals_revision": rev}
    contents = []
    for tool in PROVIDERS:
        draft = base | {"member": PLAN | {"provider": tool}}
        if tool == "ollama":
            draft["local"] = local.MODEL
        packet = preview(env, draft)
        assert packet["needs_evidence"]
        raw = packet["text"]
        assert "Private inactive" not in raw and "goals_revision" not in raw
        detail = json.loads(raw)["goal"]
        assert detail["goal"] == GOAL and detail["schema"] == "formation.goal/1"
        assert all(
            term in detail["method"]
            for term in ("AnTT", "O3", "Bazel", "faults", "axioms")
        )
        contents.append(detail)
        params = {"draft": draft, "ticket": packet["ticket"]}
        op(env, "copy_packet", ok=False, share_evidence_confirmed=False, **params)
        assert (
            op(env, "copy_packet", share_evidence_confirmed=True, **params)["text"]
            == raw
        )
    assert len(contents) == 13 and all(entry == contents[0] for entry in contents)
    assert counts(root) == [0] * 3
    print("13 identical goal contexts, no other goal text, no provider calls.")

    peer = base | {"also": ["codex", "gemini"]}
    msg, req, key = command(env, peer)
    assert json.loads(msg["text"])["goal"] == contents[0]
    manual_draft = base | {"member": PLAN | {"provider": "unharnessed"}}
    pending = manual(manual_draft, preview(env, manual_draft))
    rev = save(
        env, BOOK | {"goals": [GOAL | {"feedback": "Recheck error codes."}]}, rev
    )
    run(env, req, key, False)
    op(env, "record_manual", ok=False, **pending)
    assert counts(root) == [0] * 3
    other = local.call(env, op="create_project", name="Independent")[-1]["project"]
    op(env, "goals", ok=False, project=1)
    save(env, BOOK, previous=rev, ok=False)
    assert get(env, other)["revision"] == 0
    save(env, BOOK, project=other)
    local.call(env, op="delete_project", id=other, ok=False)
    # An inactive saved goal still prevents deleting a nonempty project.
    save(env, BOOK | {"active": None}, 1, other)
    local.call(env, op="delete_project", id=other, ok=False)
    save(env, BOOK | {"active": None, "goals": []}, 2, other)
    local.call(env, op="delete_project", id=other)
    assert get(env)["revision"] == rev

    changed = manual_draft | {"goals_revision": rev}
    text = preview(env, changed)
    assert "Recheck error codes." in text["text"] and "128 MiB" not in text["text"]
    op(env, "record_manual", **manual(changed, text))
    rev = save(env, BOOK | {"active": None}, rev)
    assert preview(env, DRAFT | {"goals_revision": rev})["text"] == plain["text"]
    rev = save(env, BOOK, rev)
    op(env, "record_manual", ok=False, **pending)
    assert counts(root) == [0] * 3 and policy(env) == before
    support(env, True)
    print(
        "Rejected stale review, replay, run, pasted answer and cross-project edits. Pause keeps history."
    )

    archive = home / "goals.sqlite3"
    cli(env, "--backup", archive)
    restored = home / "restored"
    recovered = check_live.setup(restored, restored / "data")
    cli(recovered, "--restore", archive)
    assert get(recovered) == get(env)
    support(recovered, True)
    for i, sql in enumerate(
        [
            "UPDATE project_goals SET revision=revision+1",
            "UPDATE project_goals SET document='{}'",
            "UPDATE project_goals SET digest=printf('%064d',0)",
        ]
    ):
        folder = home / f"bad-{i}"
        fork = check_live.setup(folder, folder / "data")
        cli(fork, "--restore", archive)
        with sqlite3.connect(folder / "data/formation/chats.sqlite3") as con:
            con.execute(sql)
        support(fork, False)
        op(fork, "preview", ok=False, draft=DRAFT | {"goals_revision": rev})
    print(
        "Recovered the active goal and its historical handoff. Rejected three corrupt archives."
    )


def competing_edits(home):
    """Only one writer may replace each exact revision, even after a pause."""
    env = check_live.setup(home, home / "data")
    rev = save(env, BOOK)
    for n in range(8):
        old = DRAFT | {"goals_revision": rev}
        preview(env, old)
        plans = [
            BOOK
            | {
                "active": None if n % 2 else 0,
                "goals": [GOAL | {"feedback": f"Change {n} from window {i}."}],
            }
            for i in range(4)
        ]
        accepted = []
        with ExitStack() as stack:
            children = [
                stack.enter_context(
                    subprocess.Popen(
                        [local.WORKER],
                        env=env,
                        stdin=subprocess.PIPE,
                        stdout=subprocess.PIPE,
                        stderr=subprocess.PIPE,
                    )
                )
                for _ in plans
            ]
            for child, plan in zip(children, plans, strict=True):
                child.stdin.write(
                    local.request(
                        op="develop",
                        request={
                            "action": "save_goals",
                            "project": 1,
                            "previous": rev,
                            "plan": plan,
                        },
                    )
                )
                child.stdin.flush()
            for child, plan in zip(children, plans, strict=True):
                raw, _ = child.communicate(timeout=15)
                reply = json.loads(raw.splitlines()[-1])
                if child.returncode == 0:
                    assert reply["view"]["book"] == {"revision": rev + 1, "plan": plan}
                    accepted.append(plan)
                else:
                    assert reply["event"] == "error" and (
                        "Another local operation" in reply["message"]
                        or "Project goals changed" in reply["message"]
                    ), reply
        assert len(accepted) == 1 and get(env) == {
            "revision": rev + 1,
            "plan": accepted[0],
        }
        op(env, "preview", ok=False, draft=old)
        rev += 1
    assert counts(home / "data/formation") == [0] * 3
    print(
        "Eight competing edits with four workers each. One commit per revision, no stale overwrite."
    )


def measured_goals(home):
    from check_rattle_evidence import attach_trial, measured_plan

    env = check_live.setup(home, home / "data")
    plan = measured_plan()
    rev = 0
    for i, g in enumerate(plan["goals"]):
        rev = save(env, plan | {"active": i}, rev)
        draft = DRAFT | {"goals_revision": rev}
        goal = json.loads(preview(env, draft)["text"])["goal"]
        assert goal["goal"] == g and goal["approach"] == "retain"
        assert "Keep Rust" in goal["method"] and "synthetic" in goal["method"]
    for field in ("feedback", "outcome", "verify"):
        save(env, plan | {"goals": [g | {field: "Changed context."}]}, rev, ok=False)
    trial = g["synthetic_trial"]
    for invalid in [
        {"upper_ratio_bp": 1},
        {"pairs": 0},
        {"minimum_gain_bp": 0},
        {"report_sha256": "?" * 64},
        {"scope_sha256": "f" * 64},
        {"rust_ns": 0},
        {"rattle_ns": 0},
        {"executed": True},
    ]:
        save(
            env,
            plan | {"goals": [g | {"synthetic_trial": trial | invalid}]},
            rev,
            ok=False,
        )
    save(env, plan | {"target": "unknown"}, rev, ok=False)
    save(env, plan | {"goals": [g | {"workload": "application"}]}, rev, ok=False)
    assert get(env)["revision"] == rev
    for pairs, upper, preference, want in [
        (21, 9500, "auto", "rattle_kernel"),
        (21, 9501, "auto", "retain"),
        (20, 7000, "auto", "retain"),
        (21, 2**32 - 1, "auto", "retain"),
        (21, 11500, "required", "rattle_kernel"),
        (21, 6000, "off", "standard"),
    ]:
        sample = attach_trial(
            GOAL | {"workload": "kernel"}, "e" * 64, pairs, 10000, 8000, upper, 500
        )
        rev = save(
            env, plan | {"goals": [sample], "active": 0, "rattle": preference}, rev
        )
        packet = preview(env, DRAFT | {"goals_revision": rev})
        assert json.loads(packet["text"])["goal"]["approach"] == want
    assert counts(home / "data/formation") == [0] * 3
    print(
        "Four paired experiments, minimum gain, one basis point miss, sample floor, overrides and stale scope passed."
    )


def revised_goals(home):
    from check_rattle_feedback import example

    env = check_live.setup(home, home / "data")
    (baseline, revised), team, task = example()
    old = save(env, baseline)
    former = DRAFT | {"goals_revision": old}
    first = preview(env, former)
    assert json.loads(first["text"])["goal"]["goal"]["feedback"] == ""
    current = save(env, revised, old)
    assert "changed" in op(env, "preview", draft=former, ok=False).lower()
    key = save_task(env, task, 3456)
    read = op(env, "read_task", key=key, project=1)
    assert read["data"] == task and not read["replies"]
    for member in team["members"]:
        packet = preview(
            env,
            DRAFT
            | {"goals_revision": current, "member": member, "brief": task["brief"]},
        )
        detail = json.loads(packet["text"])
        assert detail["goal"]["goal"] == revised["goals"][0]
        assert detail["brief"] == task["brief"] and packet["needs_evidence"]
        assert detail["goal"]["approach"] == "rattle_kernel"
    assert counts(home / "data/formation") == [0] * 3
    print(
        "Old goal retired. All six role previews carried the revised goal and recorded result."
    )


def previous_worker(home, previous):
    """Test an actual v29 reader and writer with synthetic data only."""
    before = home / "before"
    env = check_live.setup(before, before / "data")
    profile = before / "data/formation"
    db = profile / "chats.sqlite3"
    archive = home / "v29.sqlite3"

    def schema(path):
        with sqlite3.connect(path) as con:
            return con.execute("PRAGMA user_version").fetchone()[0]

    with patch.object(local, "WORKER", previous):
        key = save_task(env, DOC, 1)
        original = preview(env, DRAFT)
        cli(env, "--backup", archive)
        assert schema(db) == schema(archive) == 29
    assert get(env)["revision"] == 0 and schema(db) == 33
    assert op(env, "read_task", project=1, key=key)["data"] == DOC
    assert preview(env, DRAFT)["text"] == original["text"]
    save(env, BOOK)
    for worker in (previous, local.WORKER):
        with patch.object(local, "WORKER", worker):
            op(
                env,
                "copy_packet",
                draft=DRAFT,
                ticket=original["ticket"],
                share_evidence_confirmed=True,
                ok=False,
            )
    with patch.object(local, "WORKER", previous):
        op(env, "read_task", project=1, key=key, ok=False)
        rolled = home / "rollback"
        old = check_live.setup(rolled, rolled / "data")
        cli(old, "--restore", archive)
        assert op(old, "read_task", project=1, key=key)["data"] == DOC
        assert preview(old, DRAFT)["text"] == original["text"]
        assert schema(archive) == schema(rolled / "data/formation/chats.sqlite3") == 29
    assert get(env)["plan"] == BOOK and schema(db) == 33
    assert counts(profile) == counts(rolled / "data/formation") == [0] * 3
    print(
        "Real v29 worker retained the pre-upgrade task, refused v31 and restored its original backup."
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--previous", type=Path, help="Explicitly trusted offline v29 worker."
    )
    parser.add_argument(
        "--measured",
        action="store_true",
        help="Check the fixed timing trials and stale inputs.",
    )
    opts = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        if opts.previous:
            previous_worker(root / "previous", opts.previous.resolve(strict=True))
        if opts.measured:
            measured_goals(root / "timings")
            revised_goals(root / "feedback")
        competing_edits(root / "race")
        trial(root / "goals")
        rattle_handoffs(root / "examples")
        assert routes(check_live.setup(root / "routes", root / "routes/data")) == 9
        print("Nine platform, workload and Rattle policy combinations passed.")
