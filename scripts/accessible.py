"""Find what a private window says and where, through its accessibility tree.

Every bus here is disposable. The owner's session bus is never opened.
"""

import json
import os
import re
import subprocess as sp
from collections import Counter
from contextlib import contextmanager
from itertools import groupby
from pathlib import Path
from time import sleep
from typing import NamedTuple

import bench
import dbus

ACCESS = bench.ROOT / "result-a11y"
NODE = "org.a11y.atspi.Accessible"
PLACE = "org.a11y.atspi.Component"
PROPERTIES = "org.freedesktop.DBus.Properties"
ROOT_NODE = ("org.a11y.atspi.Registry", "/org/a11y/atspi/accessible/root")
STATES = {"checked": 4, "focused": 12, "pressed": 20, "selected": 23, "enabled": 8}
ROLES = {
    7: "check box", 11: "combo box", 23: "frame", 27: "image", 29: "label", 31: "list", 32: "list item",
    37: "tab", 39: "panel", 43: "button", 44: "radio button", 50: "separator", 51: "slider",
    61: "text", 62: "toggle button", 75: "application", 79: "entry", 88: "link",
}
CONTROLS = {
    "check box", "combo box", "tab", "button", "radio button", "separator", "slider",
    "toggle button", "entry", "link",
}
# A window that is just opening can miss a request. Ask again after this many
# seconds instead of the bus's usual 25.
WAIT = 3
GONE = {"UnknownObject", "UnknownInterface", "ServiceUnknown", "NameHasNoOwner", "NoReply", "Disconnected"}
SHORTCUT = re.compile(
    r"\s{2,}(?:(?:Ctrl|Shift|Alt|Esc|Escape|Enter|Return|Tab|Home|End|F\d+)\b.*)$"
)
BOX = re.compile(r"^\s*\[\s*[x✓✔]?\s*\]")
MARKS = " \t\n↻⟳‹›«»←→↑↓↗↘▸▾▴▶✓✔✕✗×+•·●○◉☰…"


def plain(name):
    """A name in lower case without its shortcut, arrow, plus sign or check mark."""
    return re.sub(r"\s{2,}", " ", BOX.sub("", SHORTCUT.sub("", name)).strip(MARKS)).casefold()


class Element(NamedTuple):
    name: str
    role: str
    states: frozenset
    x: int
    y: int
    w: int
    h: int
    depth: int
    route: tuple

    @property
    def middle(self):
        return self.x + self.w / 2, self.y + self.h / 2

    def around(self, x, y):
        return self.x <= x < self.x + self.w and self.y <= y < self.y + self.h


def matches(found, name, role=None):
    """Elements with this plain name, or that begin with it when none is equal."""
    want = plain(name)
    named = [(e, plain(e.name)) for e in found if role in (None, e.role)]
    return [e for e, own in named if own == want] or [
        e for e, own in named if want and own.startswith(want)
    ]


def bus_of(session):
    """The accessibility bus of a disposable session bus, and its address."""
    status = session.get_object("org.a11y.Bus", "/org/a11y/bus")
    status.Set("org.a11y.Status", "IsEnabled", dbus.Boolean(True), dbus_interface=PROPERTIES)
    address = str(status.GetAddress(dbus_interface="org.a11y.Bus"))
    return address, dbus.bus.BusConnection(address)


@contextmanager
def display(log):
    """A private display whose windows can also be read by name."""
    with bench.display(log) as env:
        if os.environ.get("FORMATION_TEST_ATSPI") == "1":
            yield env  # The caller already runs its own bus and registry.
            return
        folder = Path(env["XDG_RUNTIME_DIR"])
        socket = folder / "session-bus"
        env.pop("AT_SPI_BUS_ADDRESS", None)
        env.update(DBUS_SESSION_BUS_ADDRESS=f"unix:path={socket}", FORMATION_TEST_ATSPI="1")
        own = dict(
            env,
            HOME=str(folder),
            XDG_DATA_DIRS=str(ACCESS / "share"),
            AT_SPI_BUS="dbus-daemon",
            GSETTINGS_BACKEND="memory",
        )
        # Only the accessibility bus may start here, not the system's portals.
        config = folder / "session-bus.conf"
        config.write_text(
            f"<busconfig><type>session</type><listen>unix:path={socket}</listen>"
            f"<auth>EXTERNAL</auth><servicedir>{ACCESS}/share/dbus-1/services</servicedir>"
            '<policy context="default"><allow send_destination="*" eavesdrop="true"/>'
            '<allow eavesdrop="true"/><allow own="*"/></policy></busconfig>'
        )
        daemon = ["dbus-daemon", "--nofork", "--nosyslog", f"--config-file={config}"]
        with bench.process(daemon, own, log):
            for _ in range(100):
                if socket.is_socket():
                    break
                sleep(0.05)
            session = dbus.bus.BusConnection(env["DBUS_SESSION_BUS_ADDRESS"])
            address, bus = bus_of(session)
            registry = [ACCESS / "libexec/at-spi2-registryd"]
            with bench.process(registry, dict(own, AT_SPI_BUS_ADDRESS=address), log):
                try:
                    yield env
                finally:
                    bus.close()
                    session.close()


def sandbox(env):
    """Options that let a bubblewrap window reach this private bus and no other."""
    folder = env["XDG_RUNTIME_DIR"]
    args = []
    for path in (f"{folder}/session-bus", f"{folder}/at-spi"):
        args += ["--ro-bind", path, path]
    return [*args, "--setenv", "DBUS_SESSION_BUS_ADDRESS", env["DBUS_SESSION_BUS_ADDRESS"]]


def ground(raw):
    """The most common colour of some pixels."""
    return bytes(Counter(zip(raw[::3], raw[1::3], raw[2::3], strict=True)).most_common(1)[0][0])


def ink(raw, contrast=60):
    """How many pixels stand out from the most common colour."""
    base = ground(raw)
    return sum(
        max(abs(a - b) for a, b in zip(raw[i : i + 3], base, strict=True)) >= contrast
        for i in range(0, len(raw), 3)
    )


def covered(tree, target):
    """Whether another control lies over the middle of this one, as at a page's edge."""
    at = tree.index(target)
    end = at + 1
    while end < len(tree) and tree[end].depth > target.depth:
        end += 1
    above, depth = set(), target.depth
    for i in range(at - 1, -1, -1):
        if tree[i].depth < depth:
            depth = tree[i].depth
            above.add(i)
    return any(
        e.role in CONTROLS and e.around(*target.middle)
        for i, e in enumerate(tree)
        if not at <= i < end and i not in above
    )


class Reader:
    """Reading and pressing by name. Mixed into the probe of a private window."""

    bus = None
    places = None

    def elements(self):
        """Everything the window says, in tree order."""
        if self.bus is None:
            if self.env.get("FORMATION_TEST_ATSPI") != "1":
                raise RuntimeError("Expected a disposable accessibility bus")
            session = dbus.bus.BusConnection(self.env["DBUS_SESSION_BUS_ADDRESS"])
            self.bus = bus_of(session)[1]
        # An element or window can go away while the tree is being read.
        for _ in range(5):
            found = []
            try:
                self.visit(found, *ROOT_NODE, 0)
                # The window speaks a moment before it is on screen.
                return found if self.frame() else []
            except dbus.DBusException as error:
                if error.get_dbus_name().rpartition(".")[2] not in GONE:
                    raise
                sleep(0.05)
        return []

    def visit(self, found, name, path, depth):
        node = self.bus.get_object(name, path, introspect=False)
        label = str(node.Get(NODE, "Name", dbus_interface=PROPERTIES, timeout=WAIT))
        role = int(node.GetRole(dbus_interface=NODE, timeout=WAIT))
        role = ROLES.get(role, str(role))
        low = int(node.GetState(dbus_interface=NODE, timeout=WAIT)[0])
        states = frozenset(s for s, bit in STATES.items() if low >> bit & 1)
        box = self.box(node) if depth > 1 else (0, 0, 0, 0)
        found.append(Element(label, role, states, *box, depth, (name, path)))
        for child in node.GetChildren(dbus_interface=NODE, timeout=WAIT):
            self.visit(found, *map(str, child), depth + 1)

    @staticmethod
    def box(node):
        return tuple(map(int, node.GetExtents(dbus.UInt32(1), dbus_interface=PLACE, timeout=WAIT)))

    def find(self, name, nth=0, role=None):
        found = matches(self.elements(), name, role)
        return found[nth] if len(found) > nth else None

    def shows(self, name, role=None):
        return self.find(name, role=role) is not None

    def focused(self, name=""):
        return any("focused" in e.states and plain(e.name).startswith(plain(name)) for e in self.elements())

    def frame(self):
        """The window's place in the layout and the scale of its output."""

        def ask(what):
            data = sp.check_output(["swaymsg", "-t", what, "-r"], env=self.env, timeout=3)
            return json.loads(data)

        def windows(node):
            inner = [w for n in node["nodes"] + node["floating_nodes"] for w in windows(n)]
            return [node, *inner] if node.get("pid") else inner

        shown = sorted(windows(ask("get_tree")), key=lambda w: not w["focused"])
        if not shown:
            return None
        r = shown[0]["rect"]
        for output in ask("get_outputs"):
            o = output["rect"]
            if o["x"] <= r["x"] < o["x"] + o["width"] and o["y"] <= r["y"] < o["y"] + o["height"]:
                return r["x"], r["y"], r["width"], r["height"], output["scale"]
        raise RuntimeError("The window is on no output")

    def place(self, e):
        """An element's box in the layout: x, y, width and height."""
        left, top, _, _, scale = self.frame()
        return left + e.x / scale, top + e.y / scale, e.w / scale, e.h / scale

    def tap(self, name, nth=0, role=None):
        """Press the control with this name where it is, with the real pointer."""
        found = tree = None

        def ready():
            nonlocal found, tree
            tree = self.elements()
            named = matches(tree, name, role)
            found = named[nth] if len(named) > nth else None
            return found

        self.until(self.frame, "window")
        for _ in range(60):
            self.until(ready, f"control {name!r}")
            left, top, width, height, scale = self.frame()
            x, y = (v / scale for v in found.middle)
            if 0 <= y < height and not covered(tree, found):
                if self.still(found):
                    self.click(round(left + x), round(top + y))
                    return found
                continue
            # Turn the wheel over the page until the control is in view.
            self.wheel(left + min(max(x, 1), width - 2), top + height / 2, y >= height / 2)
        raise RuntimeError(f"Could not bring {name!r} into view")

    def still(self, e):
        try:
            node = self.bus.get_object(*e.route, introspect=False)
            return self.box(node) == (e.x, e.y, e.w, e.h)
        except dbus.DBusException:
            return False

    def wheel(self, x, y, down=True):
        self.cursor("set", str(round(x)), str(round(y)))
        # Sway sends a small part of a real wheel's notch each time.
        button = "button5" if down else "button4"
        turn = f"seat - cursor press {button}; seat - cursor release {button}"
        self.call("swaymsg", "; ".join([turn] * 160))

    def drag(self, x0, y0, x1, y1):
        """Drag between two points of the only output."""
        _, _, width, height, _ = self.frame()
        points = [width, height, x0, y0, x1, y1]
        self.call("formation-test-pointer", "path", *(str(round(v)) for v in points))

    def point(self, e):
        """The middle of an element, for pressing where it was."""
        x, y, w, h = self.place(e)
        return round(x + w / 2), round(y + h / 2)

    def side(self, e):
        """The main colour of each column of pixels around an element's left edge."""
        x, y, _, h = self.place(e)
        raw = self.pixels(f"{round(x) - 16},{round(y)} 22x{round(h)}")
        return [ground(b"".join(raw[i : i + 3] for i in range(3 * c, len(raw), 66))) for c in range(22)]

    def marked(self, name, other):
        """Whether the focused element is drawn differently from a like one without focus."""
        e = self.find(name)
        if not e or "focused" not in e.states or not self.seen(e):
            return False
        pairs = zip(self.side(e), self.side(self.find(other)), strict=True)
        return any(abs(a - b) > 30 for pair in pairs for a, b in zip(*pair, strict=True))

    def filled(self, e, contrast=30):
        """Whether a visible element stands out from what lies beside it, as focus does."""
        if not e or not self.seen(e):
            return False
        side = self.side(e)
        return any(max(line) - min(line) > contrast for line in zip(*side, strict=True))

    def under(self, e, deep=80):
        """The middle of the first line of text drawn under an element."""
        x, y, _, h = self.place(e)
        x, y = round(x), round(y + h)
        raw = self.pixels(f"{x},{y} 90x{deep}")
        rows = [ink(raw[270 * i : 270 * (i + 1)]) > 0 for i in range(deep)] + [False]
        first = rows.index(True)
        while not all(rows[first : first + 6]):
            first = rows.index(True, first + 1)
        return x, y + (first + rows.index(False, first)) // 2

    def seen(self, e):
        """Whether the whole element is inside the window."""
        frame = self.frame()
        return bool(frame) and 0 <= e.y and e.y + e.h <= frame[3] * frame[4]

    def diff_lines(self):
        """Whether wide green and wide red lines are drawn, as a diff has them."""
        left, top, wide, tall, _ = self.frame()
        raw = self.pixels(f"{left},{top} {wide}x{tall}")
        added = removed = False
        for row in range(0, len(raw), 3 * wide):
            line = raw[row : row + 3 * wide]
            dots = Counter(zip(line[::3], line[1::3], line[2::3], strict=True))
            for (r, g, b), n in dots.items():
                if n >= 300:
                    added |= g - r >= 8 and g - b >= 2
                    removed |= r - g >= 8 and r - b >= 8
        return added and removed

    def strokes(self, region):
        """The longest level stroke of each colour that stands out in a region."""
        raw, wide = self.pixels(region), int(region.split()[1].split("x")[0])
        paper, found = ground(raw), Counter()
        for row in range(0, len(raw), 3 * wide):
            for dot, run in groupby(raw[i : i + 3] for i in range(row, row + 3 * wide, 3)):
                if max(abs(a - b) for a, b in zip(dot, paper, strict=True)) >= 60:
                    found[dot] = max(found[dot], sum(1 for _ in run))
        return found

    def bar(self, region):
        """The length of the longest stroke, as a progress bar has."""
        return max(self.strokes(region).values(), default=0)

    def bars(self, region, least=60):
        """The colours of the long strokes in a region."""
        return [dot for dot, run in self.strokes(region).items() if run >= least]

    def region(self, name, nth=0, role=None):
        """The part of the screen an element covers, for reading its pixels."""
        x, y, w, h = self.place(self.find(name, nth, role))
        return f"{round(x)},{round(y)} {round(w)}x{round(h)}"

    def ink(self, region, contrast=60):
        """How many pixels stand out from the most common colour of a region."""
        return ink(self.pixels(region), contrast)

    def enabled(self):
        """The scripted comparison offers Replay below the prompt and nothing to stop."""
        tree = self.elements()
        entries = [i for i, e in enumerate(tree) if e.role == "entry"]
        after = tree[entries[0] :] if entries else []
        return bool(matches(after, "Replay")) and not matches(tree, "Stop all")

    def answers(self):
        return super().answers() if self.places else [0, 0]

    def ready(self):
        def drawn():
            self.places = self.locate() if self.enabled() else None
            return self.places and min(self.answers()) > 25

        return self.until(drawn, "visible comparison")

    def locate(self):
        """Where the scripted comparison draws Replay and the first words of each answer."""
        tree = self.elements()
        replay = matches(tree, "Replay", "button")
        quote = matches(tree, "Use in decision", "button")
        if len(replay) != 3 or len(quote) != 2 or matches(tree, "Stop all"):
            return None
        frame = self.frame()
        if not frame:
            return None  # The window speaks a moment before it is on screen.
        left, top, _, _, scale = frame
        words = []
        for foot in quote:
            # Each answer is drawn between its model button and its own row of buttons.
            models = [
                e
                for e in tree
                if e.role == "button"
                and e.y + e.h <= foot.y
                and e.x < foot.x + foot.w
                and e.x + e.w > foot.x
            ]
            over = max(models, key=lambda e: e.y)
            x, y = round(left + foot.x / scale), round(top + (over.y + over.h) / scale) + 1
            tall = round(top + foot.y / scale) - y
            raw = self.pixels(f"{x},{y} 60x{tall}")
            rows = [raw[180 * i : 180 * (i + 1)] for i in range(tall)]
            drawn = [ink(line) > 0 for line in rows] + [False]
            # The title is the first line of text and the answer is the second.
            lines, start = [], None
            for i, on in enumerate(drawn):
                if on and start is None:
                    start = i
                if not on and start is not None:
                    if i - start > 5:
                        lines.append((start, i))
                    start = None
            if len(lines) < 2:
                return None
            a, b = lines[1]
            paper = ground(b"".join(rows[a:b]))
            first = min(
                i
                for line in rows[a:b]
                for i in range(60)
                if max(abs(p - q) for p, q in zip(line[3 * i : 3 * i + 3], paper, strict=True)) >= 60
            )
            words.append(f"{x + first + 5},{y + a - 2} 31x{b - a + 4}")
        x, y, w, h = self.place(replay[-1])
        region = f"{round(x)},{round(y)} {round(w)}x{round(h)}"
        return {"answers": words, "replay": region, "fill": ground(self.pixels(region))}


def measure(command, log):
    """Where the native window draws what bench.py times by its pixels alone."""

    class Window(Reader, bench.Probe):
        pass

    with display(log) as env:
        home = Path(env["XDG_RUNTIME_DIR"])
        with bench.process(command, bench.host_env(env, "gpui", home / "measure"), log) as proc:
            window = Window(env, "gpui", proc)
            window.ready()
            return window.places
