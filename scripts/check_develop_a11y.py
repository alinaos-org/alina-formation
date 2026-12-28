"""Check Develop on a private accessibility bus with only fixture clients."""

from pathlib import Path
from time import sleep

import check_live
import check_local
from accessible import display
from bench import HOSTS, host_env, process
from check_accessibility import TOOLS, accessibility_bus, inspect, isolated
from check_develop_ui import submit
from check_local_ui import states
from check_native import Walkthrough
from check_scheduler import counts


def run():
    addr, bus = accessibility_bus()
    home = Path.home()
    root = home / "profile/DATA/formation"
    check_live.setup(home, root.parent)
    speech = home / "speech.log"
    with (
        (home / "seat.log").open("w") as log,
        display(log) as seat,
        process(
            [TOOLS / "libexec/at-spi2-registryd"],
            dict(seat, AT_SPI_BUS_ADDRESS=addr),
            log,
        ),
    ):
        env = host_env(seat, "gpui", home / "profile")
        env.update(HOME=str(home), PATH=f"{home}:{env['PATH']}")
        with process([TOOLS / "bin/orca", "--debug-file", speech], env, log) as reader:
            sleep(2)
            with process([*HOSTS["gpui"], "--develop"], env, log) as proc:
                p = Walkthrough(env, "gpui", proc)

                def present(label, focus=False):
                    def visible():
                        sleep(0.12)
                        return any(
                            name.startswith(label) and (selected or not focus)
                            for name, selected in inspect(bus)
                        )

                    try:
                        p.until(visible, label, 9)
                    except Exception:
                        print(
                            "Accessible entries in synthetic test",
                            [(name[:54], f) for name, f in inspect(bus) if name][:32],
                            flush=True,
                        )
                        raise

                def speak(prefix, words, shortcut=None):
                    start = speech.stat().st_size
                    if shortcut is None:
                        p.press("F6")
                    else:
                        p.shortcut(shortcut)
                    present(prefix, True)

                    def heard():
                        sleep(0.12)
                        with speech.open("rb") as stream:
                            stream.seek(start)
                            return any(
                                b" - SPEECH OUTPUT: " in line and words.encode() in line
                                for line in stream
                            )

                    p.until(heard, "Orca reading " + words, 10)

                present("Objective", True)
                p.press("F7")
                present("Project goal", True)
                speak("Project goals.", "Rattle")
                p.shortcut("2")
                present("How to verify", True)
                p.shortcut("3")
                present("Current feedback", True)
                p.press("Escape")
                present("Objective", True)
                speak("Team templates. Debug a regression.", "Debug a regression", "i")
                speak("Team templates. SwiftUI prototype.", "Grok Build", "3")
                speak("Team templates. Optimize a kernel.", "Optimize a kernel", "6")
                p.press("Escape")
                present("Objective", True)
                speak("Team settings. Engineering.", "Role 1 of 3", "t")
                speak("Team settings. Engineering. Role 3 of 3.", "Reviewer", "Page_Up")
                speak(
                    "Team settings. Engineering. Role 1 of 3.", "Planner", "Page_Down"
                )
                p.press("Escape")
                p.shortcut("l")
                present("Objective", True)
                p.shortcut("k")
                present("Find a tool", True)
                p.type_text("alina-task")
                present("Use Unharnessed for Planner")
                speak("Choose a tool for Planner.", "Choose a tool")
                p.press("Escape")
                p.shortcut("l")
                present("Objective", True)
                p.shortcut("o")
                present("Project folder", True)
                p.press("Escape")
                p.shortcut("e")
                present("Objective", True)
                p.shortcut("u")
                present("Suggest a tool.", True)
                p.shortcut("Return")
                present("Suggested for", True)
                present("Use Gemini")
                assert counts(root) == [0, 0, 0]
                p.press("Escape")
                present("Objective")
                p.shortcut("s")
                present("Update task")
                p.shortcut("b")
                present("Find a saved task", True)
                p.shortcut("1")
                present("Resume task")
                speak("Saved task 1. Version 1.", "Saved task")
                p.shortcut("Return")
                present("Objective", True)
                p.shortcut("Return")
                present("Check usage")
                speak("Review handoff to Claude Code.", "Claude Code")
                p.shortcut("u")
                present("Confirm included usage")
                assert counts(root) == [0, 0, 0]
                p.shortcut("y")
                present("Send to Claude Code")
                submit(p)
                p.until(
                    lambda: states(root / "chats.sqlite3") == ["complete"],
                    "first synthetic role",
                    12,
                )
                sleep(0.6)
                p.press("F6")
                present("claude", True)
                p.shortcut("j")
                present("Exact passage from previous answer")
                p.shortcut("Return")
                present("Confirm selected evidence")
                speak("Review handoff to Gemini.", "Gemini")
                p.shortcut("u")
                present("Confirm included usage")
                p.shortcut("y")
                submit(p)
                assert counts(root) == [0, 1, 0]
                p.shortcut("e")
                present("Send to Gemini")
                submit(p)
                p.until(
                    lambda: states(root / "chats.sqlite3") == ["complete"] * 2,
                    "second synthetic role",
                    14,
                )
                sleep(0.7)
                p.shortcut("h")
                present("Compare saved replies. 0 selected.")
                p.shortcut("1")
                p.shortcut("2")
                present("Compare saved replies. 2 selected.")
                p.shortcut("Return")
                present("Compare different inputs")
                speak("Review inputs. Saved copies only.", "Review inputs")
                p.shortcut("e")
                present("Save comparison")
                # Add a record through the worker after the two measured
                # sends. The visible comparison remains a preview.
                answer = check_local.call(env, op="history", id=1)[-1]["turns"][0]
                check_local.call(
                    env,
                    op="save_decision",
                    id=1,
                    decision={
                        "title": "Keep a recovery record",
                        "conclusion": "Wait for a receipt.",
                        "dissent": "Polling could take too long.",
                        "revision": 0,
                        "citations": [
                            {"turn": answer["id"], "quote": answer["answer"]}
                        ],
                    },
                )
                p.press("Escape")
                present("Compare saved replies.")
                p.press("Escape")
                present("Objective")
                p.shortcut("d")
                present("Find a decision", True)
                speak("Project decisions. 1 found.", "Project decisions")
                p.shortcut("1")
                present("Conclusion to include")
                speak("Use a saved decision.", "Use a saved decision")
                p.shortcut("2")
                present("Dissent to include", True)
                p.shortcut("Return")
                present("Remove decision")
                p.shortcut("Return")
                present("Confirm selected evidence")
                assert counts(root) == [0, 1, 1]
                assert reader.poll() is None and proc.poll() is None
                print(
                    "Develop keyboard, suggestion focus, tool filter, file chooser, role and evidence focus, Orca handoff and comparison speech, separate confirmation, saved decision focus and two saved replies passed. No real models."
                )


if __name__ == "__main__":
    isolated(run, __file__)
