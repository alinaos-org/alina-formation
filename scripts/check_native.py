"""Drive the packaged GPUI preview on a private Wayland seat with a temporary HOME."""

import subprocess as sp
from pathlib import Path
from time import sleep

from bench import HOSTS, ROOT, Probe, display, host_env, process


class Walkthrough(Probe):
    def call(self, *command):
        sp.run(command, env=self.env, check=True, timeout=10, stdout=sp.DEVNULL)
        sleep(0.12)

    def capture(self, name):
        self.call("grim", str(OUT / f"{name}.png"))

    def cursor(self, *args):
        self.call("swaymsg", "seat", "seat0", "cursor", *args)

    def click(self, x, y):
        self.cursor("set", str(x), str(y))
        self.cursor("press", "button1")
        self.cursor("release", "button1")

    def shortcut(self, key, modifier="ctrl"):
        self.call("wtype", "-M", modifier, "-k", key, "-m", modifier)

    def type_text(self, text):
        self.call("wtype", "-d", "12", text)
        sleep(0.25)

    def press(self, key):
        self.call("wtype", "-k", key)

    def save_and_read(self, index):
        self.shortcut("s")
        self.shortcut("h")
        self.shortcut("e")
        suffix = f"-{index}" if index else ""
        file = Path(self.env["HOME"]) / "Downloads" / f"formation-decision{suffix}.md"
        self.until(file.exists, "exported decision")
        content = file.read_text()
        self.press("Escape")
        return content

    def run(self):
        self.ready()
        self.cursor("set", "240", "750")
        self.capture("compare")
        self.replay(cancel=True)
        self.press("Return")
        self.click(311, 435)  # stop only the first lane before the second completes
        self.until(self.enabled, "second answer finished")
        self.capture("partial")
        self.click(311, 660)  # retry first lane beside complete answer
        self.until(lambda: not self.enabled(), "retry")
        self.ready()
        # Drag the beginning of the first answer into the clipboard.
        self.call("formation-test-pointer", "drag")
        self.capture("drag")
        self.shortcut("c")
        self.click(340, 660)
        self.click(747, 718)
        self.type_text("Use worktrees for edits and sandboxes for execution.")
        self.press("Return")
        self.type_text("Verify the combined patch.")
        self.capture("decision")
        self.press("Return")
        self.shortcut("v")
        saved = self.save_and_read(0)
        assert all(
            s in saved
            for s in [
                "— GPT",
                "— Claude Opus",
                "architecture.md",
                "workspace-policy.md",
                "execution.\nVerify the combined patch.\nStart each agent",
            ]
        ), saved
        print(
            "Independent replay, two excerpts and multiline decision export passed",
            flush=True,
        )

        self.shortcut("1", "alt")
        self.shortcut("i")
        self.click(1170, 401)  # remove policy file
        self.click(1195, 266)  # remove instructions
        self.click(1190, 532)
        self.capture("context")
        self.press("Escape")
        self.click(342, 276)
        self.capture("models")
        self.click(500, 423)  # Qwen
        self.shortcut("i")
        self.capture("single")
        self.click(324, 678)
        single = self.save_and_read(1)
        assert (
            "— Qwen" in single
            and "architecture.md" in single
            and "workspace-policy.md" not in single
        ), single

        self.shortcut("3")
        self.capture("apps")
        self.click(1170, 446)
        self.click(430, 658)  # include the pending-charge test
        self.capture("review")
        self.click(519, 698)
        self.capture("description")
        self.click(519, 698)
        self.click(360, 698)
        self.press("Escape")
        self.shortcut("3", "alt")
        self.capture("formation")
        self.press("Return")
        sleep(1.3)
        self.press("Escape")
        self.capture("stopped")
        self.click(1290, 278)
        tests = self.save_and_read(2)
        assert (
            "pending after a restart" in tests
            and "maximum cost" not in tests
            and "budget.md" in tests
            and "— Qwen" in tests
        ), tests
        print("Model selection, context, checklist and handoff passed", flush=True)

        self.shortcut("k")
        self.type_text("isolation")
        self.press("Return")
        self.shortcut("2", "alt")
        self.ready()
        for factor in (1.25, 1.5, 2, 1):
            mode = f"{int(1440 * factor)}x{int(960 * factor)}"
            self.call(
                "swaymsg", "output", "HEADLESS-1", "mode", mode, "scale", str(factor)
            )
            sleep(0.35)
            self.capture(f"scale-{factor}")
            self.ready()
        print("Visible comparison at four Wayland scales passed", flush=True)
        for width, height in [(1920, 1200), (1280, 800), (820, 680), (390, 844)]:
            self.call("swaymsg", "output", "HEADLESS-1", "mode", f"{width}x{height}")
            self.capture(f"width-{width}")
        self.shortcut("i")
        self.capture("compact-context")
        self.press("Escape")
        self.shortcut("n")
        self.type_text("A simulated request")
        self.press("Return")
        sleep(2.3)
        self.capture("new-thread")
        self.shortcut("d")
        self.type_text("replace this")
        self.shortcut("a")
        self.type_text("Check")
        self.shortcut("a")
        self.shortcut("c")
        self.press("Right")
        self.press("Return")
        self.shortcut("v")
        self.shortcut("z")
        self.shortcut("y")
        note = self.save_and_read(3)
        assert (
            "A simulated request" in note
            and "Check\nCheck" in note
            and "replace this" not in note
        ), note
        print("Search, resize, new thread and editor shortcuts passed", flush=True)


if __name__ == "__main__":
    OUT = ROOT / "target/native-check"
    OUT.mkdir(parents=True, exist_ok=True)
    with (OUT / "run.log").open("w") as log, display(log) as env:
        home = Path(env["XDG_RUNTIME_DIR"])
        env = host_env(env, "gpui", home / "profile")
        env["HOME"] = str(home)
        with process(["formation-test-pointer"], env, log) as pointer:
            sleep(0.2)
            if pointer.poll() is not None:
                raise RuntimeError("No test pointer")
            with process(HOSTS["gpui"], env, log) as proc:
                Walkthrough(env, "gpui", proc).run()
