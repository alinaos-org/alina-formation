"""Check the small things that make Formation pleasant to leave alone.

It covers staying awake while a run works, work that starts at a set time,
finding an earlier run, cleaning up by a rule, use over time and the newest
version, each also when it is refused, stopped or cut short.

Every client is a synthetic script and every project is disposable. No model,
account or network is used. Requests to hold off sleep and the question for the
newest version are written to a file instead of being made. The worker's clock
is moved by the same small library as in the week check.
"""

import signal
import sys
import tempfile
import time
import traceback
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

PARTS = [a for a in sys.argv[1:] if "/" not in a]
sys.argv[1:] = [a for a in sys.argv[1:] if "/" in a]

import check_cycle as cyc
from check_cycle import git, refuse, start, wait_for
from check_week import DAY, HOUR, NOON, Lab, verified


def asked(lab, *words):
    """How often the computer or GitHub was asked for this."""
    path = lab.services / "asked"
    lines = path.read_text().splitlines() if path.exists() else []
    return sum(any(line.startswith(w) for w in words) for line in lines)


def add(lab, **more):
    return max(i["id"] for i in lab.do(action="enqueue", **{**lab.work(), **more})["items"])


def item(lab, number):
    return next(i for i in lab.items() if i["id"] == number)


def done(lab):
    """One more finished run, by the queue."""
    number = add(lab)
    _, view, _ = finished(lab, "work_queue")
    verified(item(lab, number))
    return item(lab, number)["run"]


def finished(lab, action):
    worker = start(lab.env, action=action)
    view, events, say = cyc.finish(worker, seconds=120)
    return worker, view, say


def power(lab, status):
    battery = lab.room / "sys/class/power_supply/BAT0"
    battery.mkdir(parents=True, exist_ok=True)
    for name, value in [("type", "Battery"), ("status", status), ("capacity", "90")]:
        (battery / name).write_text(f"{value}\n")


# ---- Staying awake.
def awake(home):
    lab = Lab(home, "awake")
    hold = lab.profile / "claude/hold"
    held, let = "inhibit idle:sleep", "release idle:sleep"
    power(lab, "Charging")
    # Off unless its owner turned it on.
    assert "awake" not in lab.queue()["policy"]
    done(lab)
    assert asked(lab, held) == 0
    # Turning it on tries it once.
    assert lab.do(action="set_awake", on=True)["policy"]["awake"]
    assert asked(lab, held) == asked(lab, let) == 1
    # Held only while a run works, and let go when it ends.
    hold.touch()
    number = add(lab)
    worker = start(lab.env, action="work_queue")
    wait_for(lambda: asked(lab, held) == 2, "sleep to be held off")
    assert asked(lab, let) == 1
    # On battery it is let go within seconds, and held again on mains power.
    power(lab, "Discharging")
    wait_for(lambda: asked(lab, let) == 2, "the hold to end on battery")
    power(lab, "Charging")
    wait_for(lambda: asked(lab, held) == 3, "the hold to return on mains power")
    # A stop ends it with the work.
    lab.do(action="stop_queue")
    cyc.finish(worker, seconds=60)
    hold.unlink()
    assert asked(lab, held) == asked(lab, let) == 3 and item(lab, number)["outcome"] == "stopped"
    # Turned off while a run works, it ends at once.
    lab.do(action="set_queue", previous=lab.queue()["policy"]["revision"], paused=False, slots=1)
    hold.touch()
    add(lab)
    worker = start(lab.env, action="work_queue")
    wait_for(lambda: asked(lab, held) == 4, "sleep to be held off again")
    lab.do(action="set_awake", on=False)
    wait_for(lambda: asked(lab, let) == 4, "the hold to end with the setting")
    hold.unlink()
    cyc.finish(worker, seconds=60)
    assert asked(lab, held) == 4
    lab.whole()
    return "held on mains power only, and let go on battery, at a stop and when turned off"


# ---- A set time.
def later(home):
    lab = Lab(home, "later")
    lab.at(NOON)
    clock = lambda at: time.gmtime(at + HOUR)[3:5]  # noqa: E731 - winter in that zone
    # A time that is none is refused, and nothing is added.
    for wrong in ({"at": 1440}, {"at": 0, "days": 31}):
        refuse(lab.env, "Name a time of day", action="enqueue", **lab.work(), start=wrong)
    assert lab.items() == []
    number = add(lab, start={"at": 22 * 60 + 30})
    plain = add(lab)
    due = item(lab, number)["due"]
    assert clock(due["at"]) == (22, 30) and "22:30" in due["say"] and NOON < due["at"] < NOON + DAY, due
    assert "due" not in item(lab, plain)
    # Nothing is there to start it, and the health report says so.
    well, lines = lab.health()
    assert not well and "nothing is there to start it" in lines["queue"]["detail"], lines
    lab.do(action="set_background", on=True)
    well, lines = lab.health()
    assert well and "The next one starts at" in lines["queue"]["detail"], lines
    # Before its time nobody is asked, however often the timer looks.
    for hours in (1, 5, 10):
        lab.at(NOON + hours * HOUR)
        assert lab.attend() == 0
    assert not lab.sent() and item(lab, number)["state"] == "queued"
    # At its time it starts alone. The entry without a time waits for its owner.
    lab.at(due["at"] + 60)
    assert lab.attend() == 0
    verified(item(lab, number))
    assert "due" not in item(lab, number) and item(lab, plain)["state"] == "queued"
    lab.once()

    # The timer comes every quarter of an hour. One that is due sooner than
    # the next look is waited for, so it is not late.
    lab.commit("Sooner")
    number = add(lab, start={"at": 6 * 60})
    due = item(lab, number)["due"]["at"]
    lab.at(due - 4 * 60)
    worker = start(lab.env, action="attend")
    time.sleep(3)
    assert worker.poll() is None and item(lab, number)["state"] == "queued"
    lab.at(due + 1)
    cyc.finish(worker, seconds=120)
    verified(item(lab, number))
    lab.once()

    # Asleep at its time, it starts late, once.
    lab.commit("Late")
    number = add(lab, start={"at": 6 * 60, "days": 2})
    due = item(lab, number)["due"]["at"]
    assert due > lab.now() + DAY
    lab.at(due + 3 * DAY)
    assert lab.attend() == 0 and lab.attend() == 0
    verified(item(lab, number))
    lab.once()

    # The owner changes the time, takes it back, and a stop takes it back too.
    lab.commit("Changed")
    before = len(lab.sent())
    lab.do(action="start_at", item=plain, start={"at": 60})
    first = item(lab, plain)["due"]["at"]
    lab.do(action="start_at", item=plain, start={"at": 60, "days": 3})
    assert item(lab, plain)["due"]["at"] > first
    lab.at(first + 60)
    assert lab.attend() == 0 and item(lab, plain)["state"] == "queued"
    lab.do(action="start_at", item=plain)
    assert "due" not in item(lab, plain)
    lab.at(first + 9 * DAY)
    assert lab.attend() == 0 and item(lab, plain)["state"] == "queued"
    lab.do(action="start_at", item=plain, start={"at": 60})
    lab.do(action="stop_queue")
    assert "due" not in item(lab, plain)
    lab.at(first + 12 * DAY)
    assert lab.attend() == 0 and item(lab, plain)["state"] == "queued" and len(lab.sent()) == before
    refuse(lab.env, "has not begun", action="start_at", item=number, start={"at": 60})
    refuse(lab.env, "has not begun", action="start_at", item=9999, start={"at": 60})
    # A pause holds it, and it starts once the pause ends.
    lab.do(action="start_at", item=plain, start={"at": 60})
    well, lines = lab.health()
    assert "but it is paused" in lines["queue"]["detail"], lines
    lab.at(item(lab, plain)["due"]["at"] + 60)
    assert lab.attend() == 0 and item(lab, plain)["state"] == "queued" and len(lab.sent()) == before
    lab.do(action="set_queue", previous=lab.queue()["policy"]["revision"], paused=False, slots=1)
    assert lab.attend() == 0
    verified(item(lab, plain))
    lab.once()

    # Without the background a worker of its own waits, and a lost one is
    # replaced by the next without starting anything twice.
    lab.do(action="set_background", on=False)
    lab.commit("Alone")
    number = add(lab, start={"at": 12 * 60})
    due = item(lab, number)["due"]["at"]
    lab.at(due - 5 * HOUR)
    worker = start(lab.env, action="carry_on")
    time.sleep(2)
    assert worker.poll() is None and lab.queue()["working"]
    worker.send_signal(signal.SIGKILL)
    worker.wait()
    worker = start(lab.env, action="carry_on")
    time.sleep(1)
    assert worker.poll() is None and item(lab, number)["state"] == "queued"
    lab.at(due + 1)
    cyc.finish(worker, seconds=120)
    verified(item(lab, number))
    lab.once()
    # Removed while it waits, it never starts.
    number = add(lab, start={"at": 12 * 60})
    before = len(lab.sent())
    lab.do(action="dequeue", item=number)
    lab.at(due + 3 * DAY)
    assert lab.attend() == 0 and len(lab.sent()) == before
    lab.whole()
    return "on time, late after sleep, changed, taken back, paused, stopped, lost and removed"


# ---- Finding, use over time and cleaning up.
def old(home):
    lab = Lab(home, "old")
    lab.at(NOON)
    runs = []
    for n in range(6):
        lab.at(NOON + n * DAY)
        lab.commit(f"Day {n}")
        runs.append(done(lab))
        # A branch counts as a use of its run, so these two get theirs early.
        if n < 2:
            lab.do(action="deliver", run=runs[n], branch=("tripling", "again")[n], confirmed=True)
    for entry in lab.items():
        lab.do(action="dequeue", item=entry["id"])
    find = lambda text, **more: lab.do(action="find", text=text, **more)  # noqa: E731
    branch = "tripling"
    git(lab.source, "branch", "-D", "again")

    # Every word has to be there, in any place, in any project or one.
    hits = find("TRIPLE")["hits"]
    assert [h["run"]["id"] for h in hits] == runs[::-1], (runs, hits)
    assert [h["run"]["id"] for h in find("calc.py", project=lab.project)["hits"]] == runs[::-1]
    [hit] = find(f"{branch} triple")["hits"]
    assert hit["run"]["id"] == runs[0] and hit["branch"] == branch and "branch" in hit["why"], hit
    [hit] = find(runs[2][:10])["hits"]
    assert hit["run"]["id"] == runs[2]
    assert find("triple nowhere")["hits"] == []
    refuse(lab.env, "no longer exists", action="find", text="triple", project=999)
    refuse(lab.env, "", action="find", text="  ")

    # Use is counted by day, project and model, and only where it was made.
    used = lambda days: lab.do(action="used", days=days)["rows"]  # noqa: E731
    before = used(30)
    assert len({u["day"] for u in before}) == 6 and {u["project"] for u in before} == {lab.project}, before
    assert sum(u["requests"] for u in before) == len(lab.sent()), (before, len(lab.sent()))
    assert len({u["day"] for u in used(2)}) == 2
    for days in (0, 366):
        refuse(lab.env, "Look back 1 to 365 days", action="used", days=days)

    # What can go: old, and on a branch now. The newest three always stay.
    refuse(lab.env, "Name an age", action="clean", days=0)
    look = lambda days: [h["run"]["id"] for h in lab.do(action="clean", days=days)["hits"]]  # noqa: E731
    lab.at(NOON + 40 * DAY)
    assert look(30) == runs[:1], "the second has no branch any more, and the third never had one"
    assert look(60) == []
    refuse(lab.env, "Confirm removal", action="clean", days=30, runs=runs[:1])
    # A name that does not fit is not removed, whoever confirms it.
    gone = lab.do(action="clean", days=30, runs=runs[1:], confirmed=True)
    assert gone["hits"] == [] and gone["removed"]
    # Changes that wait for it keep it.
    waits = add(lab, goal="Name the function better.", revises=runs[0])
    assert look(30) == []
    lab.do(action="dequeue", item=waits)
    # Moved away from the branch, the change would be lost, so it stays.
    tip = git(lab.source, "rev-parse", branch).strip()
    git(lab.source, "update-ref", f"refs/heads/{branch}", "main")
    assert look(30) == []
    git(lab.source, "update-ref", f"refs/heads/{branch}", tip)

    # As a rule it needs a yes, and is then followed once a day.
    refuse(lab.env, "Confirm that finished runs", action="set_clean", days=30)
    assert lab.do(action="set_clean", days=30, confirmed=True)["policy"]["clean"] == 30
    assert "30 days" in lab.health()[1]["clean"]["detail"]
    lab.do(action="set_background", on=True)
    assert lab.attend() == 0
    left = [r for (r,) in lab.sql("SELECT id FROM runs ORDER BY rowid")]
    assert left == runs[1:], left
    assert "removed 1 run" in lab.health()[1]["clean"]["detail"], lab.health()
    assert git(lab.source, "rev-parse", branch).strip() == tip, "its branch is the owner's"
    lab.whole()
    # What the removed run used still counts.
    lab.at(NOON + 20 * DAY)
    assert used(30) == before
    # A second one that fits waits for the next day, and none goes when off.
    git(lab.source, "branch", "again", lab.sql("SELECT json_extract(memo,'$.delivered.commit') FROM runs WHERE id=?", runs[1])[0][0])
    lab.at(NOON + 40 * DAY + 2 * HOUR)
    assert lab.attend() == 0 and len(lab.sql("SELECT id FROM runs")) == 5
    lab.do(action="set_clean", days=0)
    lab.at(NOON + 45 * DAY)
    assert lab.attend() == 0 and len(lab.sql("SELECT id FROM runs")) == 5
    lab.do(action="set_clean", days=30, confirmed=True)
    assert lab.attend() == 0 and [r for (r,) in lab.sql("SELECT id FROM runs ORDER BY rowid")] == runs[2:]
    lab.whole()
    return "6 runs found, counted and cleaned up, and every change that is on no branch stayed"


# ---- The newest version.
def news(home):
    lab = Lab(home, "news")
    lab.at(NOON)
    release = lab.services / "release"
    lab.do(action="set_background", on=True)
    assert lab.attend() == 0
    assert asked(lab, "ask release") == 0, "nobody is asked before the owner wants it"
    assert "news" not in lab.health()[1]
    # No answer, or a strange one, leaves it off and says so.
    for body in (None, "", "{}", '{"tag_name":"v9.9"}', '{"tag_name":"v9.9.9","prerelease":true}', '{"tag_name":"$(reboot)"}'):
        if body is not None:
            release.write_text(body)
        refuse(lab.env, "GitHub did not name", action="set_news", on=True)
    assert not lab.queue()["policy"].get("news")
    cargo = (cyc.ROOT / "local/Cargo.toml").read_text()
    own = next(line.split('"')[1] for line in cargo.splitlines() if line.startswith("version"))
    release.write_text('{"tag_name":"v0.0.1"}')
    asks = asked(lab, "ask release")
    lab.do(action="set_news", on=True)
    well, lines = lab.health()
    assert well and "the newest known" in lines["news"]["detail"] and own in lines["news"]["detail"], lines
    # Once a day, and a day without an answer changes nothing.
    lab.do(action="set_notice", on=True)
    told = lambda: (lab.services / "asked").read_text().count("A new version of Formation")  # noqa: E731
    release.write_text('{"tag_name":"v987.0.0"}')
    for hour in range(1, 20, 3):
        lab.at(NOON + hour * HOUR)
        assert lab.attend() == 0
    assert asked(lab, "ask release") == asks + 1 and told() == 0
    lab.at(NOON + DAY)
    assert lab.attend() == 0
    well, lines = lab.health()
    assert well and lines["news"]["title"] == "New version" and "987.0.0" in lines["news"]["detail"], lines
    release.unlink()
    for day in (2, 3):
        lab.at(NOON + day * DAY)
        assert lab.attend() == 0
    assert "987.0.0" in lab.health()[1]["news"]["detail"] and told() == 1, "one notice for one version"
    # Turned off, nobody is asked and nothing is said.
    lab.do(action="set_news", on=False)
    asks = asked(lab, "ask release")
    lab.at(NOON + 9 * DAY)
    assert lab.attend() == 0 and asked(lab, "ask release") == asks and "news" not in lab.health()[1]
    return f"{asks} questions, all after the owner turned it on"


def main():
    with tempfile.TemporaryDirectory(prefix="formation-everyday-") as tmp:
        jobs = {f.__name__: f for f in (awake, later, old, news)}
        chosen = [n for n in jobs if n in PARTS] or list(jobs)
        failed = []
        with ThreadPoolExecutor(4) as pool:
            running = {name: pool.submit(jobs[name], Path(tmp)) for name in chosen}
            for name, job in running.items():
                try:
                    print(f"{name}: {job.result()}", flush=True)
                except Exception:
                    traceback.print_exc()
                    failed.append(name)
        for left in cyc.STARTED:
            if left.poll() is None:
                left.kill()
        if failed:
            raise SystemExit("Failed: " + ", ".join(failed))


if __name__ == "__main__":
    main()
