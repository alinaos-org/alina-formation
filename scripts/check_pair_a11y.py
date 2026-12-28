"""Follow the first review by keyboard on private Wayland with simulated clients."""

import os
from pathlib import Path
from time import sleep

import check_live
import check_local
import review_pilot as pilot
from accessible import display
from bench import HOSTS, host_env, process
from check_accessibility import TOOLS, accessibility_bus, inspect, isolated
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
        os.environ["XDG_DATA_HOME"] = env["XDG_DATA_HOME"]
        check_local.call(env, op="create_project", name="Rehearsal")
        work = home / "pilot"
        pilot.prepare(work)
        pilot.subscription_draft(work, 1, "Rehearsal")
        launch = [
            "bash",
            "-c",
            'exec "$1" --subscription-draft < "$2"',
            "bash",
            HOSTS["gpui"][0],
            work / "01-draft.json",
        ]
        with process([TOOLS / "bin/orca", "--debug-file", speech], env, log) as reader:
            sleep(2)
            with process(launch, env, log) as proc:
                p = Walkthrough(env, "gpui", proc)

                def focused(label):
                    def ready():
                        sleep(0.1)
                        return any(
                            selected and name.startswith(label)
                            for name, selected in inspect(bus)
                        )

                    p.until(ready, label, 12)

                def spoken(key, label):
                    start = speech.stat().st_size
                    p.press(key)
                    focused(label)

                    def heard():
                        sleep(0.1)
                        with speech.open("rb") as stream:
                            stream.seek(start)
                            return any(
                                b" - SPEECH OUTPUT: " in line and label.encode() in line
                                for line in stream
                            )

                    p.until(heard, "Orca reading " + label)

                def status():
                    sleep(0.1)
                    return pilot.inspect_subscription(work, 1, "Rehearsal")["status"]

                focused("Ask the selected models")
                scope = "Subscriptions only. Claude Code, Gemini Medium. API fallback is off."
                spoken("Tab", "Check usage. " + scope)
                p.press("Return")
                p.until(
                    lambda: any("76% left" in name for name, _ in inspect(bus)),
                    "simulated allowance",
                )
                for label in (
                    "Include Ollama",
                    "Codex subscription. Off",
                    "Claude Code subscription. Selected. Verify credits off in /usage",
                    "Gemini subscription. Selected. 76% left",
                    "Gemini effort. Low",
                    "Gemini effort. Medium. Selected",
                    "Gemini effort. High",
                    "Gemini effort. XHigh",
                    "Confirm included usage and paid extras off. " + scope,
                ):
                    spoken("Tab", label)
                p.press("Return")
                focused("Included usage and paid extras off confirmed")
                spoken("Tab", "Ask 2 models. " + scope)
                assert status() == "no_matching_record" and counts(root) == [0, 0, 0]
                p.press("Return")
                p.until(lambda: status() == "ready_for_decision", "two replies", 12)
                p.until(
                    lambda: any(
                        name.startswith("Use passages from this comparison")
                        for name, _ in inspect(bus)
                    ),
                    "both displayed replies available for handoff",
                    12,
                )
                spoken("F10", "Review inputs. Original answers only.")
                p.shortcut("j")
                focused("Select reply passages. 2 replies.")
                p.shortcut("2")
                focused("Reply B passage")
                spoken("F6", "Select reply passages.")
                p.press("Escape")
                sleep(0.4)
                p.press("Escape")
                p.until(
                    lambda: any(
                        name.startswith("Column B.") for name, _ in inspect(bus)
                    ),
                    "return to displayed answers",
                )
                previous = set()
                for visit in range(2):
                    objects = set()
                    inspect(bus, columns=objects)
                    assert len(objects) == 2 and previous.isdisjoint(objects)
                    previous = objects
                    spoken("F7", "Column A. Claude Code.")
                    spoken("F7", "Column B. Gemini.")
                    p.shortcut("d")
                    focused("What did you choose, and why?")
                    if not visit:
                        p.press("Escape")
                        p.until(
                            lambda: any(
                                name.startswith("Column B.") for name, _ in inspect(bus)
                            ),
                            "return to the comparison",
                        )
                p.type_text("A conclusion for the keyboard test")
                p.shortcut("s")
                p.until(
                    lambda: status() == "decision_with_both_citations",
                    "two saved quotes",
                )
                assert counts(root) == [0, 1, 1] and reader.poll() is None
                assert pilot.summarize(work)["formation"]["saved"] == 0
                print(
                    "Keyboard and Orca verified both recipients, effort, confirmation, F10 inputs, F6 passages, remounted answers and a two-citation save. Fixtures only."
                )


if __name__ == "__main__":
    isolated(run, __file__)
