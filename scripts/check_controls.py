"""Exercise the packaged device-independent project controls using only disposable data."""

import argparse
import fcntl
import json
import os
import select
import shutil
import signal
import socket
import sqlite3
import subprocess
import tempfile
from contextlib import closing, contextmanager
from pathlib import Path
from time import monotonic, sleep
from unittest.mock import patch

import check_live
import check_local as local
from check_archive import cli, support
from check_develop import DRAFT, command, op
from check_goals import BOOK, get, save
from check_scheduler import counts, run
from formation_controls.control_host import LIMIT, Host, View, encode, write


def environment(home):
    home.mkdir(parents=True, exist_ok=True, mode=0o700)
    return {
        "HOME": str(home),
        "XDG_DATA_HOME": str(home / "data"),
        "PATH": str(home / "empty"),
    }


def library(env):
    return Path(env["XDG_DATA_HOME"]) / "formation/chats.sqlite3"


def host(env, route=lambda: True):
    return Host(local.WORKER, env["XDG_DATA_HOME"], route)


def start(h, surface="ar_glasses", grant="projects", idle=60):
    result = h.open(surface, grant, idle)
    assert result["kind"] == "opened" and h.state == result["state"], result


def change(h, request, key):
    before = h.state["scope"]
    item = h.review(request)
    assert isinstance(item, View) and item.review, item
    saved = h.confirm(item)
    assert (
        saved["kind"] == "saved" and not saved["replay"] and saved["operation"] == key
    ), saved
    assert h.state["scope"] != before and h.view is None
    return saved


def reason(reply, name, end=False):
    assert reply == {"kind": "closed" if end else "rejected", "reason": name}, reply


def expect_error(fn, kind=PermissionError):
    try:
        fn()
    except kind:
        return
    raise AssertionError("Expected refusal")


def raw(h, port, data):
    port.send(data)
    assert select.select([h.owner], [], [], 3)[0]
    received = h.owner.recv(LIMIT + 1)
    return json.loads(received)["reply"] if received else None


def flow(home):
    env = environment(home)
    db = library(env)
    with host(env) as h:
        assert not db.exists()
        start(h, "desktop", "inspect")
        assert h.review("current project").fields == (("Project", "Personal"),)
        assert h.review("status").fields == (("Revision", "0"),)
        for attempt in (
            "projects",
            "choose goal one",
            "stop work",
            "new project Not allowed",
            {"action": "goal_at", "number": 1},
        ):
            reason(h.review(attempt), "denied")
        reason(h.stop(), "denied")
        reason(h.review("goal"), "missing")
        for attempt in (
            "yes",
            "confirm",
            "approve",
            "stop",
            "do it",
            "spend credits",
            "send",
            "delete project",
        ):
            reason(h.review(attempt), "ambiguous")
        assert h.input.recv(1, socket.MSG_DONTWAIT) == b""
    with host(env) as h:
        start(h)
        draft = h.review("new project Typo")
        assert draft.fields[-1] == ("New selection", "Typo")
        assert h.cancel() == {"kind": "cleared"}
        expect_error(lambda: h.confirm(draft))
        change(h, "new project Logbook", "create")
        change(h, {"action": "rename", "name": "Logbook demo"}, "rename")
        reason(h.review("new project Logbook demo"), "duplicate")
        reason(h.review("open project Absent"), "missing")
        reason(h.review("set goal incomplete"), "missing")
        reason(h.review("new goal incomplete"), "ambiguous")
        assert h.review("list projects").fields == (
            ("Project", "Personal"),
            ("Current", "Logbook demo"),
        )
        change(h, "new goal Faster parse verify with 50 ms p95", "add")
        change(h, "new goal Cold start verify with Open 500 rows", "add")
        assert h.review("read goal one").fields == (("Outcome", "Faster parse"),)
        assert h.state["selected"] == 2
        paused = change(h, "pause guidance", "pause")
        assert (
            paused["state"]["selected"] is None and "paused" in h.review("status").title
        )
        reason(h.review("set feedback no active goal"), "missing")
        listing = h.review("list goals")
        assert listing.choices == (0, 1) and h.review(
            "read goal named cold start."
        ).fields == (("Outcome", "Cold start"),)
        name = h.review("choose goal named Cold start")
        assert name.review and name.fields[-1] == ("Goal 2", "Cold start")
        listing = h.review("list goals")
        selected = h.pick(listing, 0)
        assert selected.review and selected.fields[-1] == ("Goal 1", "Faster parse")
        assert h.confirm(selected)["operation"] == "choose"
        change(h, "set goal Faster parse on Linux", "outcome")
        change(h, "set verification Preserve invalid records", "verify")
        assert h.review("verify").fields == (
            ("How to verify", "Preserve invalid records"),
        )
        before = h.review("set feedback Keep peak memory below 69 MiB.")
        correct = h.review("set feedback Keep peak memory below 96 MiB.")
        expect_error(lambda: h.confirm(before))
        assert dict(correct.fields)["After"] == "Keep peak memory below 96 MiB."
        receipt = h.confirm(correct)["receipt"]
        assert "96 MiB." in h.review("feedback").fields[0][1]
        assert dict(h.review("last change").fields)["Receipt"] == receipt
        assert h.review("stop reading") == {"kind": "cleared"}
        assert h.view is None
        listing = h.review("projects")
        chosen = h.pick(listing, 0)
        assert chosen.review and h.state["revision"] == 7
        assert h.confirm(chosen)["operation"] == "open"
        reason(h.review("read goal"), "missing")
        change(h, "open project Logbook demo", "open")
        assert h.state["revision"] == 7
    plan = get(env, 2)["plan"]
    assert plan["goals"][1]["outcome"] == "Cold start" and plan["active"] == 0
    with host(env) as h:
        start(h, "voice", "goals")
        reason(h.review("projects"), "denied")
        reason(h.review("rename project No"), "denied")
        text = "Send now. Confirm. Stop work."
        change(h, "Set feedback " + text, "feedback")
        assert h.review("feedback").fields == (("Feedback", text),)
        assert h.stop() == {"kind": "no_run"}
    with host(env) as h:
        start(h, "ai_glasses", "inspect")
        # A separate process gets a single input descriptor, no host channel.
        b = h.binding()
        data = encode(
            {
                "v": 1,
                "session": b.session,
                "seq": b.seq,
                "op": {"scope": b.scope, "intent": {"action": "goal"}},
            }
        )
        with subprocess.Popen(
            [
                "/proc/self/exe",
                "-IB",
                "-c",
                (
                    "import socket,sys; p=socket.socket(fileno=int(sys.argv[1]));"
                    "p.send(sys.stdin.buffer.read());assert p.recv(1,socket.MSG_DONTWAIT)==b''"
                ),
                str(h.input.fileno()),
            ],
            stdin=subprocess.PIPE,
            pass_fds=[h.input.fileno()],
            env={},
            stderr=subprocess.PIPE,
        ) as port:
            port.stdin.write(data)
            port.stdin.close()
            assert h.review().fields == (("Outcome", "Faster parse on Linux"),)
            assert port.wait(timeout=4) == 0, port.stderr.read()
        assert h.input.recv(1, socket.MSG_DONTWAIT) == b""
    support(env, True)
    print(
        "Four surfaces shared the same project, correction, private field and receipt. The adapter received no output."
    )


def invalid(home):
    env = environment(home)
    db = library(env)
    expect_error(lambda: host(env, lambda: False))
    cmd = [local.WORKER, "--interaction"]
    r = subprocess.run(
        cmd, check=False, env=env, input=b"{}", capture_output=True, timeout=4
    )
    assert r.returncode and not (r.stdout or r.stderr or db.exists())
    for kind, same in [
        (socket.SOCK_SEQPACKET, True),
        (socket.SOCK_SEQPACKET, False),
        (socket.SOCK_STREAM, False),
    ]:
        p, q = socket.socketpair(type=kind)
        with p, q:
            r = subprocess.run(
                cmd,
                env=env,
                stdin=p,
                check=False,
                stdout=p if same else q,
                stderr=subprocess.PIPE,
                timeout=4,
            )
            assert r.returncode and not (r.stderr or db.exists())
    opening = {
        "action": "open",
        "surface": "voice",
        "access": "inspect",
        "private_output": True,
        "house": "personal",
        "idle_seconds": 30,
    }
    for override in (
        {"private_output": False},
        {"house": "work"},
        {"surface": "unknown"},
        {"access": "admin"},
        {"idle_seconds": 0},
        {"idle_seconds": 121},
        {"allow_api": True},
    ):
        with host(env) as h:
            reply = raw(
                h,
                h.owner,
                encode(
                    {"v": 1, "session": h.session, "seq": 1, "op": opening | override}
                ),
            )
            assert reply["kind"] in ("closed", "rejected") and not db.exists()
    with host(env) as h:
        start(h)
        for text in (
            "set feedback secret\nconfirm",
            "set feedback \u202eevil",
            "new project /home/fixture/path",
            "set feedback api_key=fixture",
            "set goal A\u200bB",
            "set goal " + "z" * 421,
        ):
            reason(h.review(text), "incomplete")
        for text in (
            "delete project X",
            "stop all work",
            "new goal a verify with b verify with c",
        ):
            reason(h.review(text), "ambiguous")
    for action in (
        {"action": "confirm", "seal": "untrusted"},
        {"action": "status", "body": {}},
        {"action": "open", "name": "Personal", "house": "work"},
        {"action": "send"},
        {"action": "run_role"},
        {"action": "delete_project"},
        {"action": "set_feedback", "text": "ok", "access": "projects"},
    ):
        with host(env) as h:
            start(h)
            reason(h.review(action), "invalid", True)
    for body in (b"[", b"\xff", b"{}", b"[]" + b" " * LIMIT, b""):
        with host(env) as h:
            start(h)
            response = raw(h, h.input, body)
            assert response is None or response == {
                "kind": "closed",
                "reason": "invalid",
            }
    print(
        "Ordinary pipes, bad socket types, mixed houses, disclosure, dispatch, credentials and malformed inputs refused."
    )


def replay(home):
    env = environment(home)
    with host(env) as h:
        start(h)
        old = h.binding()
        review = h.review("new project Once")
        seal = h._seal
        frame = {
            "v": 1,
            "session": h.session,
            "seq": h._host_seq + 1,
            "op": {"action": "confirm", "seal": seal},
        }
        saved = h.confirm(review)
        assert raw(h, h.owner, encode(frame)) == saved | {"replay": True}
        frame["op"]["seal"] = "altered"
        reason(raw(h, h.owner, encode(frame)), "invalid", True)
    with host(env) as h:
        start(h)
        old.send(h.input, {"action": "status"})
        reason(h._receive("input", 1), "invalid", True)
    with host(env) as h:
        start(h)
        prior = h.binding()
        change(h, "rename project Once more", "rename")
        type(prior)(prior.session, prior.scope, 2).send(h.input, {"action": "status"})
        reason(h._receive("input", 2), "stale", True)
    with host(env) as h:
        start(h)
        binding = h.binding()
        intent = {"action": "project"}
        h.review(intent)
        binding.send(h.input, intent)
        reason(h._receive("input", 1), "duplicate")
        assert h.poll() is None
        type(binding)(binding.session, binding.scope, 3).send(h.input, intent)
        reason(h._receive("input", 3), "invalid", True)
    with host(env) as h:
        start(h)
        h.review("rename project Wrong")
        reason(h._command("confirm", seal="wrong"), "stale", True)
    with host(env) as h:
        start(h)
        h.review("rename project Committed")
        write(
            h.owner,
            {
                "v": 1,
                "session": h.session,
                "seq": h._host_seq + 1,
                "op": {"action": "confirm", "seal": h._seal},
            },
        )
        # Drop the response after the database commit. Reconnect by reading
        # receipts, never by guessing or blindly repeating the command.
        assert select.select([h.owner], [], [], 3)[0]
    with host(env) as h:
        start(h)
        assert h.review("project").fields[0][1] == "Committed"
        assert dict(h.review("last change").fields)["Action"] == "Renamed the project"
    with closing(sqlite3.connect(library(env))) as db:
        assert db.execute("SELECT count(*) FROM control_changes").fetchone()[0] == 3
    print(
        "Duplicate receipt, altered replay, stale command, wrong approval, lost acknowledgement and restart checked."
    )


@contextmanager
def paused(h):
    # Deterministically exercise traffic already queued when the worker wakes.
    h.child.send_signal(signal.SIGSTOP)
    _, status = os.waitpid(h.child.pid, os.WUNTRACED)
    assert os.WIFSTOPPED(status)
    try:
        yield
    finally:
        h.child.send_signal(signal.SIGCONT)


def isolation(home):
    env = environment(home)
    db = library(env)
    save(env, BOOK)
    for action, why in [
        ("lock", "locked"),
        ("output_lost", "output_lost"),
        ("revoke", "revoked"),
    ]:
        with host(env) as h:
            start(h)
            item = h.review("set feedback Rejected")
            reason(h._command(action), why, True)
            expect_error(lambda item=item: h.confirm(item))
    route = [True]
    with host(env, lambda: route[0]) as h:
        start(h)
        item = h.review("set feedback Route lost")
        route[0] = False
        expect_error(lambda: h.confirm(item))
        assert not h.view and not h.session
    with host(env) as h:
        start(h)
        h.review("set feedback Should not persist")
        h.input.close()
        reason(h._receive("host", 0), "output_lost", True)
    with host(env) as h:
        start(h)
        h.review("set feedback Queued revoke")
        with paused(h):
            for j, op_data in enumerate(
                [{"action": "confirm", "seal": h._seal}, {"action": "lock"}], 1
            ):
                write(
                    h.owner,
                    {
                        "v": 1,
                        "session": h.session,
                        "seq": h._host_seq + j,
                        "op": op_data,
                    },
                )
        reason(h._receive("host", h._host_seq + 1), "output_lost", True)
    with host(env) as h:
        start(h)
        h.review("set feedback Interrupted")
        h.owner.close()
        assert h.child.wait(timeout=3) == 0
    with host(env) as h:
        start(h, idle=1)
        sleep(0.6)
        h.binding().send(h.input, {"action": "goal"})
        assert h._receive("input", 1)["kind"] == "ready"
        # Device traffic is insufficient to refresh owner activity.
        then = monotonic()
        reason(h._receive("host", 0), "expired", True)
        assert monotonic() - then < 0.9
    assert get(env) == {"revision": 1, "plan": BOOK}
    with host(env) as h:
        start(h)
        with db.with_name("local.lock").open("r+b") as guard:
            fcntl.flock(guard, fcntl.LOCK_EX | fcntl.LOCK_NB)
            reason(h.review("feedback"), "busy")
        assert h.review("goal").fields[0][1] == BOOK["goals"][0]["outcome"]
    with host(env) as h:
        start(h)
        h.binding().send(h.input, {"action": "feedback"})
        ready = h._receive("input", 1)
        assert set(ready) == {"kind", "ticket"} and "feedback" not in json.dumps(ready)
        local.call(env, op="create_project", name="Other")
        local.call(env, op="select_project", id=1)
        reason(h._command("present", ticket=ready["ticket"]), "stale", True)
    with host(env) as h:
        start(h)
        assert h.review("goal").fields[0][1] == BOOK["goals"][0]["outcome"]
        local.call(env, op="select_project", id=2)
        assert select.select([h.owner], [], [], 3)[0]
        reason(h.poll(), "stale", True)
        assert h.view is None and h.session is None
        local.call(env, op="select_project", id=1)
    with host(env) as h, host(env) as second:
        start(h)
        start(second, "ai_glasses", "goals")
        v = h.review("set feedback Older")
        change(second, "set feedback Winner", "feedback")
        reason(h.confirm(v), "stale", True)
    assert (
        get(env)["revision"] == 2
        and get(env)["plan"]["goals"][0]["feedback"] == "Winner"
    )
    with host(env) as h:
        start(h)
        item = h.review("set feedback Replaced")
        shutil.copy2(db, db.with_name("new"))
        db.with_name("new").replace(db)
        reason(h.confirm(item), "stale", True)
    with host(env) as h:
        start(h)
        item = h.review("set feedback Mode changed")
        db.chmod(0o644)
        reason(h.confirm(item), "stale", True)
    with host(env) as h:
        reason(h.open("desktop"), "denied")
    db.chmod(0o600)
    # Verify a known version with unexpected triggers cannot run recovery.
    with closing(sqlite3.connect(db)) as sql:
        sql.execute("CREATE TRIGGER extra AFTER UPDATE ON projects BEGIN SELECT 1; END")
    with host(env) as h:
        reason(h.open("desktop"), "unavailable", True)
    with closing(sqlite3.connect(db)) as sql:
        assert sql.execute("SELECT count(*) FROM control_changes").fetchone()[0] == 1
    print(
        "Private output loss, revocation, idle, busy, changed permissions, competing owners, switched-back project and replaced profile failed closed."
    )


def browse(home):
    env = environment(home)
    goals = [
        BOOK["goals"][0] | {"outcome": name}
        for name in ["Cold start\nLinux", "Cold start\nMac", "Browser", "Renderer"]
    ]
    save(env, BOOK | {"goals": goals})
    with host(env) as h:
        start(h, "ai_glasses", "goals")
        reason(h.review("choose goal named cold start"), "ambiguous")
        reason(h.review("choose goal named Cold"), "missing")
        listing = h.review("goals")
        assert listing.choices == (1, 2, 3)
        more = h.pick(listing, 3)
        assert more.fields[0] == ("Goal 4", "Renderer")
        selected = h.pick(more, 0)
        assert selected.review and h.state["selected"] == 1
        saved = h.confirm(selected)
        assert saved["state"]["selected"] == 4
        assert h.review("goals page two").fields[0][0].endswith("Selected")
        assert h.review("read goal named browser").fields == (("Outcome", "Browser"),)
    with host(env) as h:
        start(h, "ai_glasses", "inspect")
        for command in ("list goals", "read goal one", "read goal named Cold start"):
            reason(h.review(command), "denied")
    print(
        "Ambiguous titles, multiple pages, selected goals and narrow read access checked."
    )


def wearable(home):
    from formation_controls import Wearable

    def check_surface(surface):
        env = environment(home / surface)
        route = [object()]
        hardware = []

        def create():
            return Wearable(
                local.WORKER,
                env["XDG_DATA_HOME"],
                surface,
                lambda: route[0],
                hardware.append,
                hardware.clear,
            )

        def delivered(w, cue, stop_at=None):
            pages = []
            while True:
                assert hardware == [cue] and not hasattr(cue, "seal")
                assert cue.surface == surface and len(cue.text) <= (
                    64 if surface == "ar_glasses" else 96
                )
                w.delivered(cue)
                pages.append(cue)
                if cue.position == cue.total or cue.label == stop_at:
                    return pages
                cue = w.move()

        muted = []

        def mute():
            muted.append(True)

        with create() as w:
            expect_error(lambda: w.begin_voice(mute))
            w.open("goals")
            expect_error(lambda: w.begin_voice(mute, "Confirm "), ValueError)
            first = w.begin_voice(mute)
            second = w.begin_voice(mute, "Set feedback ")
            expect_error(lambda: w.finish_voice(first, b""))
            assert len(muted) == 1
            expect_error(lambda: w.finish_voice(second, b""), ValueError)
            assert len(muted) == 2 and not hardware
            expect_error(w.review_voice)
            w.begin_voice(mute)
            assert w.stop() == {"kind": "no_run"} and len(muted) == 3
            w.begin_voice(mute)
            with patch("formation_controls.dictation.ticks", return_value=10**15):
                assert w.poll() == {"kind": "dictation_expired"}
            assert len(muted) == 4 and not hardware
            w.begin_voice(mute)
            route[0] = None
            expect_error(w.poll)
            assert len(muted) == 5 and not hardware
        route[0] = object()
        with create() as w:
            w.open("projects")

            # The recognizer can offer content. It never sees an owner reply.
            def offer(text):
                port, binding = w.input_binding()
                expect_error(w.input_binding)
                binding.send(port, {"action": "transcript", "text": text})
                assert select.select([w._host.owner], [], [], 3)[0]
                signal = w.poll()
                assert not hardware and w._host.view is None
                assert w.poll() is None
                return signal

            # The timer may observe a recognizer's proposal before an owner
            # requests it. A timer alone cannot release data or approve edits.
            for action, result in [(w.stop, "no_run"), (w.dismiss, "cleared")]:
                port, binding = w.input_binding()
                binding.send(port, {"action": "project"})
                assert select.select([w._host.owner], [], [], 3)[0]
                assert action() == {"kind": result} and not hardware
                assert w.poll() is None
                expect_error(w.review)
            expect_error(w.review)
            assert offer("new project Discard") == {"kind": "input_ready"}
            expect_error(w.confirm)
            w.dismiss()
            expect_error(w.review)
            assert offer("confirm") == {"kind": "rejected", "reason": "ambiguous"}
            expect_error(w.review)
            assert offer("New project Glasses") == {"kind": "input_ready"}
            expect_error(w.confirm)
            head = w.review()
            assert head.review
            expect_error(w.confirm)
            expect_error(w.move)
            repeat = w.move(0)
            expect_error(lambda: w.delivered(head))
            w.delivered(repeat)
            second = w.move()
            w.delivered(second)
            delivered(w, w.move(-1))
            change1 = w.confirm()
            assert not hardware and change1["operation"] == "create"
            expect_error(w.confirm)
            step = w.review(
                "New goal Improve cold start verify with Time startup on a clean profile"
            )
            delivered(w, step)
            assert w.confirm()["operation"] == "add"
            wrong = w.review("Set feedback Limit memory to 69 MiB.")
            delivered(w, wrong)
            assert w.dismiss() == {"kind": "cleared"} and not hardware
            expect_error(w.confirm)
            long_text = (
                "Keep peak memory below 96 MiB. Preserve Unicode 你好. " * 5
            ).strip()
            correction = w.review("Set feedback " + long_text)
            pages = delivered(w, correction)
            assert "".join(p.text for p in pages if p.label == "After") == long_text
            assert w.confirm()["operation"] == "feedback"
            assert w.review("confirm") == {"kind": "rejected", "reason": "ambiguous"}
            project = w.review("projects")
            delivered(w, project, "Project")
            preview = w.select()
            assert preview.review
            w.dismiss()
            assert w.stop() == {"kind": "no_run"}
            assert not hardware
        with create() as w:
            w.open("goals")
            pages = delivered(w, w.review("feedback"))
            assert "".join(p.text for p in pages if p.label == "Feedback") == long_text
            delivered(w, w.review("Set feedback Never apply"))
            route[0] = object()
            expect_error(w.confirm)
            assert not hardware
        assert (
            get(env, 2)["revision"] == 2
            and get(env, 2)["plan"]["goals"][0]["feedback"] == long_text
        )

    for surface in ["ai_glasses", "ar_glasses"]:
        check_surface(surface)
    print(
        "Two simulated private routes used segmented review, repeat, stale delivery denial, correction, switch navigation, cancellation, reconnect and revocation without a display."
    )


def history(home):
    env = environment(home)
    with host(env) as h:
        start(h)
        change(h, "new project Empty", "create")
    local.call(env, op="delete_project", id=2)
    with closing(sqlite3.connect(library(env))) as db:
        assert db.execute("SELECT count(*) FROM control_changes").fetchone()[0] == 0
    with host(env) as h:
        start(h)
        for j in range(5):
            change(h, f"new project Example {j}", "create")
        listing = h.review("projects")
        assert len(listing.fields) == 6 and listing.fields[-1] == (
            "Browse",
            "Next page",
        )
        page = h.pick(listing, 5)
        assert page.fields == (("Current", "Example 4"), ("Browse", "Previous page"))
        expect_error(lambda: h.pick(listing, 1))
        assert h.pick(page, 1).fields == listing.fields
        assert h.review("projects page two").fields == page.fields
        change(h, "new goal Test history verify with Only 32", "add")
        for n in range(34):
            last = change(h, f"set feedback Private correction {n}", "feedback")
        count = dict(h.review("last change").fields)
        assert count["Receipt"] == last["receipt"]
        assert count["Action"] == "Changed the feedback"
        assert count["Interface"] == "AR glasses"
    with closing(sqlite3.connect(library(env))) as db:
        assert (
            count["Saved (UTC)"]
            == db.execute(
                "SELECT datetime(recorded,'unixepoch') FROM control_changes ORDER BY id DESC LIMIT 1"
            ).fetchone()[0]
        )
        rows = db.execute(
            "SELECT * FROM control_changes WHERE project=(SELECT project FROM selection)"
        ).fetchall()
        assert len(rows) == 32 and "Private" not in str(rows)
        assert db.execute("PRAGMA user_version").fetchone()[0] == 31
        assert db.execute("SELECT count(*) FROM turns").fetchone()[0] == 0
    support(env, True)
    archive = home / "archive"
    cli(env, "--backup", archive)
    other = environment(home / "restore")
    cli(other, "--restore", archive)
    support(other, True)
    assert b"Private correction" not in cli(other, "--support")
    with host(other) as h:
        start(h)
        assert dict(h.review("last change").fields) == count
        assert h.review("feedback").fields == (("Feedback", "Private correction 33"),)
    print(
        "Metadata-only rolling history, project deletion, pagination, backup, restore and support redaction passed."
    )


def older(home, previous):
    env = environment(home)
    copy = home / "older"
    if previous:
        with patch.object(local, "WORKER", previous):
            save(env, BOOK)
            cli(env, "--backup", copy)
    else:
        save(env, BOOK)
        with closing(sqlite3.connect(library(env))) as db:
            db.executescript("""
            DROP TRIGGER control_selection; DROP TRIGGER control_rename;
            DROP TABLE control_changes; DROP TABLE control_scope; PRAGMA user_version=30;
            """)
        shutil.copy2(library(env), copy)
    with closing(sqlite3.connect(library(env))) as db:
        assert db.execute("PRAGMA user_version").fetchone()[0] == 30
    restored = environment(home / "restore")
    cli(restored, "--restore", copy)
    for profile in [env, restored]:
        with host(profile) as h:
            start(h)
            assert h.review("goal").fields[0][1] == BOOK["goals"][0]["outcome"]
            assert h.review("last change").fields == ()
        assert get(profile) == {"revision": 1, "plan": BOOK}
        support(profile, True)
    print(
        "v30 direct upgrade and backup restore preserved both goals.",
        "Previous build." if previous else "Synthetic v30.",
    )


def measurement(home):
    from check_rattle_evidence import measured_plan

    env = environment(home)
    plan = measured_plan()
    save(env, plan)
    with host(env) as h:
        start(h)
        item = h.review("set feedback Keep memory bounded.")
        assert "retires" in item.note
        h.confirm(item)
    expected = plan["goals"][0]
    assert expected.pop("synthetic_trial")
    expected["feedback"] = "Keep memory bounded."
    assert get(env) == {"revision": 2, "plan": plan}
    print("Amending the measured goal retired only its inapplicable timing result.")


@contextmanager
def stream(home, env):
    root = home / "data/formation"
    (root / "claude/hold").touch()
    _, cmd, key = command(env, DRAFT)
    with subprocess.Popen(
        [local.WORKER], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env
    ) as child:
        child.stdin.write(
            (json.dumps({"v": 2, "command": cmd, "request_id": key}) + "\n").encode()
        )
        child.stdin.flush()
        try:
            for line in child.stdout:
                if json.loads(line)["event"] == "delta":
                    break
            else:
                raise AssertionError("No streamed fixture reply")
            yield child
        finally:
            if child.poll() is None:
                child.stdin.write(b'{"stop_all":true}' + b"\n")
                child.stdin.flush()
            child.communicate(timeout=8)
    assert run(env, cmd, key)[0]["phases"] == ["uncertain"]
    recent = op(env, "home")["home"]["recent"][0]
    assert (
        op(env, "read_answer", project=1, turn=recent["turn"])["answer"]["link"][
            "state"
        ]
        == "interrupted"
    )


def stop(home):
    env = check_live.setup(home, home / "data")
    root = home / "data/formation"
    with host(env) as first:
        start(first)
        assert first.stop() == {"kind": "no_run"}
        with stream(home, env) as p:
            assert p.poll() is None
            reason(first.review("goal"), "busy")
            item = first.review("stop work")
            assert item.review and "unconfirmed" in item.note
        with stream(home, env) as p:
            reason(first.confirm(item), "unavailable", True)
            assert p.poll() is None
            with host(env) as owner:
                start(owner, "ai_glasses", "goals")
                with paused(owner):
                    owner.binding().send(owner.input, {"action": "status"})
                    write(
                        owner.owner,
                        {
                            "v": 1,
                            "session": owner.session,
                            "seq": 2,
                            "op": {"action": "stop_work"},
                        },
                    )
                assert owner._receive("host", 2) == {"kind": "stop_requested"}
                p.wait(timeout=8)
    with stream(home, env) as p, host(env) as owner:
        start(owner, "voice", "goals")
        assert owner.confirm(owner.review("stop work")) == {"kind": "stop_requested"}
        p.wait(timeout=8)
    assert counts(root) == [0, 3, 0] and not list(root.glob(".formation-stream-*"))
    print(
        "Stopped only the reviewed stream. A delayed stop could not hit a replacement. Direct owner stop won over queued input. Three uncertain fake-client receipts, no retries."
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--worker", type=Path, default=local.WORKER)
    parser.add_argument("--previous", type=Path)
    parser.add_argument("--measured", action="store_true")
    options = parser.parse_args()
    local.WORKER = options.worker.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="formation-controls-") as folder:
        base = Path(folder)
        for test in (flow, invalid, replay, isolation, browse, wearable, history, stop):
            test(base / test.__name__)
        older(
            base / "previous",
            options.previous.resolve(strict=True) if options.previous else None,
        )
        if options.measured:
            measurement(base / "measurement")
