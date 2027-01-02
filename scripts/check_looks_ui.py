"""Allow a check of a project's pages and read its result in the window.

The project and every reply are synthetic and no model is asked. The result
must be as clear to a screen reader as to someone who sees the pictures.
Pass a package root to check a build other than ./result.
"""

import os
import sys
from pathlib import Path
from time import monotonic, sleep

import check_looks as looks
import check_native
import dbus
from accessible import display
from bench import ROOT, host_env, process
from check_accessibility import TOOLS, accessibility_bus, inspect, isolated
from check_native import Walkthrough

PACKAGE = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "result").resolve()
OUT = ROOT / "target/looks-check"


def run():
    OUT.mkdir(parents=True, exist_ok=True)
    home = Path.home()
    data = home / "profile/DATA"
    path = os.pathsep.join([str(ROOT / "result-tools/bin"), os.environ.get("PATH", "")])
    worker = {"HOME": str(home), "XDG_DATA_HOME": str(data), "LANG": "C.UTF-8", "PATH": path}
    source = home / "projects/notes"
    source.mkdir(parents=True)
    page = looks.HOME.replace("HOST", "127.0.0.1").replace("PORT", "9")
    for name, text in {"index.html": page, "settings.html": looks.SETTINGS, "style.css": looks.STYLE}.items():
        (source / name).write_text(text)
    looks.git(source, "init", "-q", "-b", "main")
    looks.git(source, "add", "-A")
    looks.git(source, "commit", "-q", "-m", "First")
    project = looks.ask(worker, action="adopt", root=str(source))["project"]
    addr, bus = accessibility_bus()
    with (
        (OUT / "session.log").open("w") as log,
        display(log) as seat,
        process([TOOLS / "libexec/at-spi2-registryd"], dict(seat, AT_SPI_BUS_ADDRESS=addr), log),
        process(["formation-test-pointer"], seat, log),
    ):
        env = dict(host_env(seat, "gpui", home / "profile"), PATH=os.pathsep.join([path, seat["PATH"]]))

        def names():
            try:
                return [name for name, _ in inspect(bus) if name]
            except dbus.DBusException:
                return []

        def said(text, seconds=20):
            end = monotonic() + seconds
            while not any(text in name for name in names()):
                assert monotonic() < end, (text, [n[:120] for n in names()][:60])
                sleep(0.1)

        with process([PACKAGE / "bin/formation-desktop", "--runs"], env, log) as proc:
            p = Walkthrough(env, "gpui", proc)

            def shifted(key):
                p.call("wtype", "-M", "ctrl", "-M", "shift", "-k", key, "-m", "shift", "-m", "ctrl")

            def shot(name):
                sleep(0.8)
                assert proc.poll() is None
                p.capture("looks-" + name)

            # The owner asks for the page check and reads all of it before
            # anything is allowed.
            said("Project notes, selected.")
            p.shortcut("u")
            said("Look at the pages too   Ctrl Shift X")
            sleep(0.5)
            shifted("x")
            said("Then opens in")
            said("home at /; settings at /settings.html")
            assert "runner" not in looks.ask(worker, action="runner", project=project)
            shot("offer")
            shifted("u")
            end = monotonic() + 20
            while "runner" not in looks.ask(worker, action="runner", project=project):
                assert monotonic() < end, "the grant was not saved"
                sleep(0.2)
            criteria = looks.criteria(still=["home"])
            criteria["criteria"]["expect"] = criteria["criteria"]["expect"][:1]
            view = looks.ask(
                worker,
                action="begin",
                project=project,
                goal=looks.GOAL,
                policy={"attempts": 1, "review": "off"},
                script=looks.scripted(
                    ("script: scout", looks.EVIDENCE),
                    ("script: planner", criteria),
                    ("script: builder", looks.change(settings_html=looks.DARK)),
                ),
            )
            assert view["state"] == "verified", view["journal"][-3:]
            p.press("F5")
            sleep(1)
            p.shortcut("1")
            said("Pages before and after")
            said("Home at 1280 by 800 looks the same.")
            said("It now shows the button “Dark mode”")
            said("The page dark after the change")
            said("The page settings before the change")
            for _ in range(2):
                p.press("Next")
                sleep(0.3)
            shot("result")
            p.press("Next")
            shot("result-more")
    print("The page check was offered, read and allowed by keyboard. The result showed each page before and after, and said the same in words.")


if __name__ == "__main__":
    check_native.OUT = OUT
    isolated(run, __file__, sys.argv[1:])
