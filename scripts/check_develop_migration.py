"""Open a pre-Develop subscription decision twice, migrate a copy and fail closed."""

import argparse
import json
import sqlite3
import tempfile
from contextlib import closing
from pathlib import Path
from unittest.mock import patch

import check_live
import check_local as local
from check_archive import cli, support
from check_develop import DRAFT, PLAN, op, preview
from check_scheduler import counts, policy, run, save
from check_subscription_pair import PAIR

REQUEST = "migration-fixture-pair"


def catalog(db):
    return db.execute(
        "SELECT type,name,sql FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%' ORDER BY name"
    ).fetchall()


def version(db):
    return db.execute("PRAGMA user_version").fetchone()[0]


def legacy(home, previous):
    """The published test can run on the new binary alone.

    When the preceding package is available the same exercise can use its
    original writer. Otherwise remove only empty post-v22 fixture tables.
    Compare both forms of the seed with the actual 22 migration scripts.
    """
    env = check_live.setup(home, home / "data")
    file = home / "data/formation/chats.sqlite3"
    with patch.object(local, "WORKER", previous or local.WORKER):
        save(env, parallel=1)
        pair = run(env, PAIR, REQUEST)[-1]
        decision = {
            "title": "Interrupted requests",
            "conclusion": "Retain the last known status.",
            "dissent": "Delivery can be uncertain.",
            "citations": [
                {"turn": t["id"], "quote": t["answer"]} for t in pair["turns"]
            ],
            "revision": 0,
        }
        saved = local.call(env, op="save_decision", id=pair["id"], decision=decision)[
            -1
        ]["decision"]
        settings = policy(env)
    with (
        closing(sqlite3.connect(file)) as db,
        closing(sqlite3.connect(":memory:")) as baseline,
    ):
        for n in range(1, 23):
            baseline.executescript((local.ROOT / f"local/src/v{n}.sql").read_text())
        if previous is None:
            db.execute("DROP VIEW comparison_sources")
            for name in (
                "control_changes",
                "project_goals",
                "role_passages",
                "role_decisions",
                "task_runs",
                "task_saves",
                "dev_tasks",
                "role_copies",
                "role_reviews",
                "role_runs",
                "teams",
                "comparison_triples",
            ):
                assert db.execute(f"SELECT count(*) FROM {name}").fetchone() == (0,)
                db.execute(f"DROP TABLE {name}")
            db.execute("DROP TRIGGER control_selection")
            db.execute("DROP TRIGGER control_rename")
            db.execute("DROP TABLE control_scope")
            # v32 fills one of its tables, so neither is counted above.
            db.execute("DROP TABLE api_charges")
            db.execute("DROP TABLE api_accounts")
            db.execute("ALTER TABLE native_limits DROP COLUMN resumes")
            db.execute("ALTER TABLE native_policy DROP COLUMN grok")
            db.execute("DROP TABLE api_prices")
            # v27 renamed the empty v6 table. Rebuild that table and its
            # original v18 trigger verbatim for an exact old catalog.
            for name in ("comparison_sources", "inherit_on_comparison"):
                sql = baseline.execute(
                    "SELECT sql FROM sqlite_schema WHERE name=?", [name]
                ).fetchone()[0]
                db.execute(sql)
            db.execute("PRAGMA user_version = 22")
            db.commit()
        assert version(db) == version(baseline) == 22
        assert catalog(db) == catalog(baseline)
    return env, file, pair, saved, settings


def catalog_matrix(home):
    """Recreate the published SQL migrations without using any owner backup."""
    with closing(sqlite3.connect(":memory:")) as db:
        db.execute("PRAGMA foreign_keys=ON")
        for n in range(1, 35):
            db.executescript((local.ROOT / f"local/src/v{n}.sql").read_text())
            assert version(db) == n
            base = home / f"schema-{n}"
            env = check_live.setup(base, base / "data")
            archive = base / "input.sqlite3"
            archive.touch(mode=0o600)
            with closing(sqlite3.connect(archive)) as sample:
                db.backup(sample)
            cli(env, "--restore", archive)
            support(env, True)
            active = base / "data/formation/chats.sqlite3"
            with (
                closing(sqlite3.connect(active)) as restored,
                closing(sqlite3.connect(archive)) as source,
            ):
                assert version(restored) == 34 and version(source) == n
                assert catalog(source) == catalog(db)
                assert not restored.execute("PRAGMA foreign_key_check").fetchall()
            assert counts(active.parent) == [0, 0, 0]
    print(
        "All 34 original SQL catalogs restored into fresh profiles. No input migrated in place and no provider calls."
    )


def migrated_review(env, pair):
    """Resolve the old pair as displayed by F10 and build a local preview only."""
    comparison = pair["id"]
    selected = op(env, "review_current", project=1, thread=comparison)["preview"]
    assert selected["comparison"] == comparison and not selected["different"]
    spans = [
        {"turn": item["source"]["turn"], "quote": item["answer"]}
        for item in selected["items"]
    ]
    assert spans == [
        {"turn": item["id"], "quote": item["answer"]} for item in pair["turns"]
    ]
    choice = {
        "comparison": comparison,
        "review_hash": selected["review_hash"],
        "accept_different": False,
        "quotes": spans,
    }
    message = preview(
        env, DRAFT | {"member": PLAN | {"role": "Reviewer"}, "passages": choice}
    )["text"]
    assert "Source evidence" not in message and "End of both excerpts" not in message
    group = json.loads(message)["reply_review"]["passages"]
    assert [p["label"] for p in group] == ["A", "B"]
    assert [p["quote"] for p in group] == [s["quote"] for s in spans]


def trial(home, previous=None):
    env, file, pair, saved, settings = legacy(home / "initial", previous)
    snapshot = home / "verified.sqlite3"
    cli(env, "--backup", snapshot)
    with (
        closing(sqlite3.connect(file)) as existing,
        closing(sqlite3.connect(snapshot)) as after,
    ):
        assert version(existing) == 22 and version(after) >= 34
        assert after.execute("PRAGMA integrity_check").fetchone() == ("ok",)
        assert after.execute("PRAGMA foreign_key_check").fetchall() == []
    other = home / "recovered"
    recovery = check_live.setup(other, other / "data")
    cli(recovery, "--restore", snapshot)
    for key, root, expected in (
        (env, file.parent, [0, 1, 1]),
        (recovery, other / "data/formation", [0, 0, 0]),
    ):
        for _ in range(2):
            assert not op(key, "home")["home"]["recent"]
            read = local.call(key, op="history", id=pair["id"])[-1]
            assert not read["threads"][0].get("role_run")
            assert read["turns"] == pair["turns"]
            assert read["decision"] == saved and len(saved["citations"]) == 2
            assert policy(key) == settings
            assert run(key, PAIR, REQUEST)[0]["phases"] == ["complete", "complete"]
            assert counts(root) == expected
        migrated_review(key, pair)
        assert counts(root) == expected
        support(key, True)
    print(
        "Version 22, backup from the old schema, verified restore, both citations, two reopens, policy, receipt replay and a new two-passage preview without original instructions passed."
    )

    # Exercise failure halfway through a migration. Only touch this synthetic
    # database. Creating teams must roll back when role_runs already exists.
    broken = home / "collision"
    env, file, pair, _, _ = legacy(broken, previous)
    with closing(sqlite3.connect(file)) as db:
        db.execute("CREATE TABLE role_runs (old INTEGER)")
        db.commit()
        before = catalog(db)
    local.call(env, ok=False, op="history", id=pair["id"])
    with closing(sqlite3.connect(file)) as db:
        assert version(db) == 22 and catalog(db) == before
        assert db.execute("SELECT count(*) FROM evidence").fetchone() == (2,)
        assert counts(file.parent) == [0, 1, 1]
    print(
        "A migration conflict preserved version 22 and the original evidence without redispatch."
    )


def rollback(home, previous):
    """Exercise the prior version against its own pre-upgrade backup."""
    env, path, pair, decision, _ = legacy(home / "v22", previous)
    with sqlite3.connect(path) as db:
        assert version(db) == 22
    old = home / "before.sqlite3"
    new = home / "after.sqlite3"
    server = local.fixture()
    server.multi = True
    try:
        with patch.object(local, "WORKER", previous):
            first = local.call(
                env,
                op="compare",
                project=1,
                models=[local.MODEL, local.SECOND],
                prompt="Queue storage?",
            )[-1]
            a, b = [t["id"] for t in first["turns"]]
            external = local.call(
                env,
                op="import_answer",
                id=first["id"],
                turn=a,
                source={
                    "provider": "claude",
                    "answer": "Imported test reply",
                    "model": "Sample",
                },
            )[-1]
            turns = [b, external["turns"][1]["id"], a]
            review = local.call(
                env,
                op="save_comparison",
                project=1,
                turns=turns,
                allow_different_prompts=False,
            )[-1]
            cli(env, "--backup", old)
        seen = list(server.seen)
        with sqlite3.connect(old) as db:
            assert version(db) == 22
            assert db.execute("SELECT count(*) FROM comparison_sources").fetchone() == (
                3,
            )
        cli(env, "--backup", new)
        with sqlite3.connect(new) as db:
            assert version(db) == 34
            assert db.execute("SELECT count(*) FROM comparison_triples").fetchone() == (
                3,
            )
        with sqlite3.connect(path) as db:
            assert version(db) == 22
        for label, worker in [("rollback", previous), ("upgraded", local.WORKER)]:
            folder = home / label
            restored = check_live.setup(folder, folder / "data")
            with patch.object(local, "WORKER", worker):
                cli(restored, "--restore", old)
                assert (
                    local.call(restored, op="history", id=pair["id"])[-1]["decision"]
                    == decision
                )
                reopened = local.call(restored, op="history", id=review["id"])[-1]
                assert reopened["turns"] == review["turns"]
                assert (
                    reopened["threads"][0]["sources"] == review["threads"][0]["sources"]
                )
                assert run(restored, PAIR, REQUEST)[0]["phases"] == [
                    "complete",
                    "complete",
                ]
                if label == "upgraded":
                    migrated_review(restored, pair)
                assert counts(folder / "data/formation") == [0, 0, 0]
                support(restored, True)
        with patch.object(local, "WORKER", previous):
            local.call(restored, op="history", id=pair["id"], ok=False)
        assert server.seen == seen
        support(restored, True)
    finally:
        server.shutdown()
        server.server_close()
    print(
        "Original v22 writer restored a v22 backup. Both readers kept a legacy triple and two citations. Old writer refused v31."
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--previous",
        type=Path,
        help="An explicitly trusted v22 worker for the offline rollback test.",
    )
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        catalog_matrix(Path(tmp))
        trial(Path(tmp), args.previous)
        if args.previous:
            rollback(Path(tmp) / "rollback-case", args.previous)
