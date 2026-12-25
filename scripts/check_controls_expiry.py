"""Optional ten-minute boundary test using unmodified production timeouts.

Run against the packaged Linux worker in a disposable profile. Do not suspend
the test host. No wall-clock override, injected clock, clients or audio.
"""

import argparse
import json
import select
import tempfile
from contextlib import contextmanager
from pathlib import Path

import check_controls as app
from formation_controls.control_host import LIMIT, ticks, write


def event(h, start, seconds, expected):
    # Compare to a time taken before the worker receives the request. Allow
    # millisecond truncation in the broker and modest delays on a loaded host.
    assert select.select([h.owner], [], [], max(0, start + seconds + 5 - ticks()))[0]
    elapsed = ticks() - start
    msg = json.loads(h.owner.recv(LIMIT + 1))
    assert msg["session"] == h.session and msg["v"] == 1
    assert msg["channel"] == "host" and msg["seq"] == 0 and msg["reply"] == expected, (
        msg
    )
    assert seconds - 0.002 <= elapsed < seconds + 5, elapsed
    return elapsed


def before(h, start, seconds):
    # Unexpected early output (including EOF) must fail the test.
    until = start + seconds
    assert not select.select([h.owner], [], [], max(0, until - ticks()))[0]


def run(base):
    env = app.environment(base / "paused")
    expired = {"kind": "closed", "reason": "expired"}
    with (
        app.host(app.environment(base / "absolute")) as absolute,
        app.host(app.environment(base / "idle")) as idle,
        app.host(app.environment(base / "shown")) as shown,
        app.host(env) as paused,
    ):
        first = ticks()
        app.start(absolute, idle=120)
        second = ticks()
        app.start(idle, idle=120)
        app.start(shown, idle=120)
        app.start(paused, idle=120)
        # A valid confirm, queued with time to spare, must fail if the worker
        # is only able to apply it once the original review has expired.
        with queued(paused):
            third = ticks()
            review = shown.review("new project Expired review")
            assert review.review
            seal = shown._seal
            elapsed = event(shown, third, 30, {"kind": "cleared"})
            app.expect_error(lambda: shown.confirm(review))
            app.reason(shown._command("confirm", seal=seal), "stale", True)
            assert shown.view is None
        reply = paused._receive("host", 3)
        assert reply["kind"] == "closed" and reply["reason"] in {"expired", "stale"}, (
            reply
        )
        with app.host(env) as verify:
            app.start(verify)
            assert verify.review("current project").fields == (("Project", "Personal"),)
            assert verify.review("projects").fields == (("Current", "Personal"),)
        print(
            f"Review withdrawn at {elapsed:.3f}s. Late and queued confirmations could not save."
        )
        # Keep sending allowed proposals without owner interaction. No present
        # command is issued, so these may never refresh the idle timer.
        for at in (35, 75, 115):
            before(idle, second, at)
            idle.binding().send(idle.input, {"action": "transcript", "text": "status"})
            assert select.select([idle.owner], [], [], 3)[0]
            assert idle.poll() == {"kind": "input_ready"} and idle.view is None
            # Let the worker withdraw the offer without any owner command.
            if at < 115:
                assert select.select([idle.owner], [], [], 35)[0]
                assert idle.poll() == {"kind": "cleared"}
            assert absolute.cancel() == {"kind": "cleared"}
        elapsed = event(idle, second, 120, expired)
        assert idle.child.wait(timeout=3) == 0
        print(
            f"Untrusted activity did not renew the idle grant. Closed at {elapsed:.3f}s."
        )
        for at in range(150, 600, 60):
            before(absolute, first, at)
            assert absolute.cancel() == {"kind": "cleared"}
            print(f"Owner input accepted at {at}s.")
        elapsed = event(absolute, first, 600, expired)
        assert absolute.child.wait(timeout=3) == 0
        print(
            f"Active host could not extend the maximum grant. Closed at {elapsed:.3f}s."
        )


@contextmanager
def queued(h):
    assert h.review("new project Queued change").review
    with app.paused(h):
        write(
            h.owner,
            {
                "v": 1,
                "session": h.session,
                "seq": 3,
                "op": {"action": "confirm", "seal": h._seal},
            },
        )
        yield


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--worker", type=Path, default=app.local.WORKER)
    app.local.WORKER = parser.parse_args().worker.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="formation-expiry-") as folder:
        run(Path(folder))
