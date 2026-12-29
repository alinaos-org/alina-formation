"""Work that is right is not lost over its formatting or its place.

A small Rust library and recorded replies. Where its owner allowed `cargo fmt
--check`, the same tool formats the files a reply wrote, in the same sandbox,
and touches no other. Tests put into the very file that has to change are
asked for once more, in a file of their own. No model, account or network is
used. Pass a worker to test another build.
"""

import os
import sys
import tempfile
from pathlib import Path

import check_cycle as fx
import packages
from bench import ROOT

if len(sys.argv) > 1:
    fx.WORKER = Path(sys.argv[1]).resolve() / "bin/formation-local"
GOAL = "Add twice(n), which returns 2 * n."
LIB = 'pub fn hello() -> &\'static str {\n    "hello"\n}\n\n#[test]\nfn says_hello() {\n    assert_eq!(hello(), "hello");\n}\n'
# Neither is how rustfmt would write it.
TEST = "#[test]\nfn doubles() { for (n, two) in [(0, 0), (1, 2), (21, 42)] { assert_eq!(app::twice(n), two, \"twice {n}\"); } }\n"
TWICE = "\npub fn twice(n:i64)->i64 { 2*n }\n"
EXPECT = [("rust-tests", "fails"), ("rust-lint", "any"), ("rust-format", "passes")]


def main():
    with tempfile.TemporaryDirectory(prefix="formation-tidy-") as folder:
        base = Path(folder)
        (base / "data").mkdir(mode=0o700)
        env = {
            "HOME": str(base),
            "XDG_DATA_HOME": str(base / "data"),
            "LANG": "C.UTF-8",
            "PATH": os.pathsep.join([str(ROOT / "result-tools/bin"), "/run/current-system/sw/bin", os.environ["PATH"]]),
            "CARGO_HOME": str(base / "cargo"),
        }
        tools = fx.ask(env, action="toolchain", programs=["cargo", "rustc"])
        if tools["missing"]:
            print("SKIPPED: Rust is not in this computer's Nix store")
            return
        root = base / "rust"
        packages.rust(fx.git, root, "")
        assert (root / "src/lib.rs").read_text() == LIB
        project = fx.ask(env, action="adopt", root=str(root))["project"]
        ready = fx.ask(env, action="suggest", project=project, prepare=True)
        names = [c["name"] for c in ready["runner"]["checks"]]
        assert names == ["rust-tests", "rust-lint", "rust-format"], names
        fx.ask(env, action="save_runner", project=project, previous=0, runner=ready["runner"])

        def begin(**policy):
            policy = {"rehearse": True, "review": "off", "attempts": 3} | policy
            view = fx.ask(env, action="begin", project=project, goal=GOAL, policy=policy)
            assert view["state"] == "waiting" and view["ask"]["ask"] == "evidence", view
            return say(view, "scout", answer="evidence", paths=["src/lib.rs"])[0]

        def say(view, by, **answer):
            view, stages, _ = fx.reply(env, view["id"], view["step"], by, **answer)
            return view, [s["say"] for s in stages]

        def freeze(view, tests):
            frozen = fx.criteria(EXPECT, tests, statement="twice(n) returns 2 * n.")
            return say(view, "tester", answer="criteria", criteria=frozen)

        def made(run):
            return fx.ask(env, action="evidence", run=run)["bundle"]

        # ---- Tests and a change that only their formatting would have failed.
        view, said = freeze(begin(), [fx.write("tests/twice.rs", TEST)])
        assert any(s.startswith("Formatted 1 file of the acceptance tests with check rust-format. Their digest") for s in said), said
        assert view["state"] == "waiting" and view["ask"]["ask"] == "change", (view["state"], said)
        [test] = view["criteria"]["tests"]
        assert "fn doubles() {\n    for (n, two) in" in test["text"] and view["ask"]["criteria"] == view["criteria"], test
        view, said = say(view, "builder", **fx.change(LIB + TWICE, "Add twice", "src/lib.rs"))
        assert "Formatted 1 file of the change with check rust-format." in said, said
        assert view["state"] == "verified" and view["attempt"] == 1, (view["state"], said)
        assert {r["check"]: (r["before"], r["after"]) for r in view["table"]}["rust-format"] == ("passed", "passed"), view["table"]
        patch = made(view["id"])["patch"]
        assert "+pub fn twice(n: i64) -> i64 {\n+    2 * n\n+}" in patch and "+    for (n, two) in" in patch, patch
        assert "-" not in [line[:1] for line in patch.splitlines() if not line.startswith("---")], patch
        there = fx.ask(env, action="deliver", run=view["id"], branch="twice", confirmed=True)["delivered"]
        assert fx.git(root, "rev-list", "--count", f"main..{there['branch']}").strip() == "1", "more than one commit"

        # ---- What does not parse is left as it is, and the check says why.
        view, _ = freeze(begin(), [fx.write("tests/twice.rs", TEST)])
        view, said = say(view, "builder", **fx.change(LIB + "\npub fn twice(n: i64 {\n", "Add twice", "src/lib.rs"))
        assert not any("of the change" in s for s in said) and view["ask"]["attempt"] == 2, said
        fx.ask(env, action="discard", run=view["id"], confirmed=True)

        # ---- Tests in the file that has to change. No change could be made.
        inside = LIB + "\n#[test]\nfn doubles() {\n    assert_eq!(twice(21), 42);\n}\n"
        for answer in (
            fx.change(inside + TWICE, "Add twice", "src/lib.rs"),
            {"answer": "decline", "reason": "The tests froze src/lib.rs."},
        ):
            view, _ = freeze(begin(), [fx.write("src/lib.rs", inside)])
            assert view["ask"]["ask"] == "change", view
            view, said = say(view, "builder", **answer)
            assert "Asked once for tests in a file of their own." in said[-1] and view["ask"]["ask"] == "criteria", said
            [why] = view["ask"]["feedback"]
            assert why["kind"] == "refused" and "has to edit src/lib.rs" in why["detail"], why
            assert "criteria" not in view and fx.ask(env, action="patch", space=view["space"])["files"] == [], view
            again = view
        view, said = freeze(again, [fx.write("tests/twice.rs", TEST)])
        assert view["ask"]["ask"] == "change" and view["ask"]["feedback"] == [] and view["ask"]["attempt"] == 2, view["ask"]
        view, said = say(view, "builder", **fx.change(LIB + TWICE, "Add twice", "src/lib.rs"))
        assert view["state"] == "verified", said

        # Declined for another reason, the tests stay as they are.
        view, _ = freeze(begin(), [fx.write("src/lib.rs", inside)])
        view, said = say(view, "builder", answer="decline", reason="The goal is not clear.")
        assert view["ask"]["ask"] == "change" and view["ask"]["attempt"] == 2, said
        fx.ask(env, action="discard", run=view["id"], confirmed=True)

        # It is asked once. A second set in the wrong place uses up the run.
        view, _ = freeze(begin(), [fx.write("src/lib.rs", inside)])
        view, _ = say(view, "builder", answer="decline", reason="The tests froze src/lib.rs.")
        view, _ = freeze(view, [fx.write("src/lib.rs", inside)])
        for _ in range(2):
            assert view["ask"]["ask"] == "change", view
            view, said = say(view, "builder", answer="decline", reason="The tests froze src/lib.rs.")
        assert view["state"] == "unverified", said
        assert fx.git(root, "status", "--porcelain") == "" and (root / "src/lib.rs").read_text() == LIB
    print(
        "The owner's own formatting check formatted the tests and the change that recorded replies wrote, and no other "
        "line. Code that does not parse was left alone. Tests in the file that had to change were asked for once more."
    )


if __name__ == "__main__":
    main()
