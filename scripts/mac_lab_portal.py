"""Minimal file chooser fixture on a private bus, never the desktop's bus."""

import ctypes
import re
import sys
from pathlib import Path
from time import sleep

import dbus
import dbus.mainloop.glib
import dbus.service

DESKTOP = "/org/freedesktop/portal/desktop"
CHOOSER = "org.freedesktop.portal.FileChooser"
PROPS = "org.freedesktop.DBus.Properties"


class Request(dbus.service.Object):
    @dbus.service.signal("org.freedesktop.portal.Request", signature="ua{sv}")
    def Response(self, code, values):
        pass


class Portal(dbus.service.Object):
    pending = None

    @dbus.service.method(PROPS, in_signature="ss", out_signature="v")
    def Get(self, interface, prop):
        if prop != "version" or interface != CHOOSER:
            raise dbus.exceptions.DBusException("Unsupported property")
        return dbus.UInt32(4)

    @dbus.service.method(PROPS, in_signature="s", out_signature="a{sv}")
    def GetAll(self, interface):
        return {"version": dbus.UInt32(4)} if interface == CHOOSER else {}

    @dbus.service.method(
        CHOOSER, in_signature="ssa{sv}", out_signature="o", sender_keyword="sender"
    )
    def OpenFile(self, parent, title, options, sender):
        assert title == "Open Folder"
        assert options["directory"] and not options["multiple"]
        assert options["accept_label"] == "Check Pocket Check evidence"
        token = options["handle_token"]
        assert re.fullmatch("[a-zA-Z0-9_]+", token)
        name = sender[1:].replace(".", "_")
        path = f"{DESKTOP}/request/{name}/{token}"
        self.pending = Request(self.connection, path)
        return dbus.ObjectPath(path)


def run(folder):
    assert folder.is_absolute() and (folder / "bus").is_socket()
    dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
    bus = dbus.bus.BusConnection("unix:path=" + str(folder / "bus"))
    name = dbus.service.BusName(
        "org.freedesktop.portal.Desktop", bus, do_not_queue=True
    )
    service = Portal(name, DESKTOP)
    # Iterate the GLib loop already linked by dbus-python, without a GTK app.
    iteration = ctypes.CDLL("libglib-2.0.so.0").g_main_context_iteration
    iteration.argtypes = [ctypes.c_void_p, ctypes.c_int]
    (folder / "ready").touch()
    calls = 0
    while True:
        iteration(None, 1)
        if service.pending is None:
            continue
        request, service.pending = service.pending, None
        sleep(0.1)
        calls += 1
        if calls == 1:
            request.Response(1, {})
        else:
            request.Response(
                0, {"uris": dbus.Array(["file:///profile/artifacts"], "s")}
            )
        bus.flush()
        (folder / f"selection-{calls}").touch()
        request.remove_from_connection()


if __name__ == "__main__":
    run(Path(sys.argv[1]))
