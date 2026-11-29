#!/usr/bin/env python3
"""A stand-in for logind on a scenario's private "system" bus.

    fake_logind.py BUS_ADDRESS

Never the machine's logind: a scenario's lock and portal are pointed at this
bus with DBUS_SYSTEM_BUS_ADDRESS and VICTI_PORTAL_LOGIND_BUS.

One session, at /org/freedesktop/login1/session/_1 (id `victi-scenario`) and
at the alias /org/freedesktop/login1/session/auto: its properties Id and
LockedHint (Get, GetAll, PropertiesChanged from its own path when the hint
changes, as logind does), SetLockedHint, the Lock and Unlock signals. The
manager's GetSession (any id gives that session), GetSessionByPID and
Inhibit (refused: no scenario takes a sleep inhibitor). Says on stdout, one
line each:

    ready              the name is taken
    session ID         GetSession(ID) was called
    hint true|false    SetLockedHint was called

Orders on stdin: `lock-session` sends Lock, `unlock-session` Unlock, `quit`.
"""
import os
import sys

import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

DBusGMainLoop(set_as_default=True)
BUS = dbus.bus.BusConnection(sys.argv[1])
loop = GLib.MainLoop()
SESSION_ID = "victi-scenario"
SESSION_PATH = "/org/freedesktop/login1/session/_1"
SESSION_IFACE = "org.freedesktop.login1.Session"
PROPS = "org.freedesktop.DBus.Properties"
hint = {"locked": False}


def say(line):
    print(line, flush=True)


class Session(dbus.service.Object):
    def __init__(self, path, real):
        super().__init__(BUS, path)
        self.real = real

    def props(self):
        return {"Id": dbus.String(SESSION_ID), "LockedHint": dbus.Boolean(hint["locked"])}

    @dbus.service.method(PROPS, in_signature="ss", out_signature="v")
    def Get(self, iface, name):
        if iface != SESSION_IFACE or name not in self.props():
            raise dbus.exceptions.DBusException(f"no property {iface}.{name}")
        return self.props()[name]

    @dbus.service.method(PROPS, in_signature="s", out_signature="a{sv}")
    def GetAll(self, iface):
        return self.props() if iface == SESSION_IFACE else {}

    @dbus.service.signal(PROPS, signature="sa{sv}as")
    def PropertiesChanged(self, iface, changed, invalidated):
        pass

    @dbus.service.method(SESSION_IFACE, in_signature="b", out_signature="")
    def SetLockedHint(self, locked):
        say(f"hint {'true' if locked else 'false'}")
        if bool(locked) != hint["locked"]:
            hint["locked"] = bool(locked)
            sessions[0].PropertiesChanged(
                SESSION_IFACE, {"LockedHint": dbus.Boolean(hint["locked"])}, dbus.Array([], signature="s")
            )

    @dbus.service.signal(SESSION_IFACE, signature="")
    def Lock(self):
        pass

    @dbus.service.signal(SESSION_IFACE, signature="")
    def Unlock(self):
        pass


class Manager(dbus.service.Object):
    def __init__(self):
        super().__init__(BUS, "/org/freedesktop/login1")

    @dbus.service.method("org.freedesktop.login1.Manager", in_signature="s", out_signature="o")
    def GetSession(self, session_id):
        say(f"session {session_id}")
        return dbus.ObjectPath(SESSION_PATH)

    @dbus.service.method("org.freedesktop.login1.Manager", in_signature="u", out_signature="o")
    def GetSessionByPID(self, pid):
        say("session-by-pid")
        return dbus.ObjectPath(SESSION_PATH)

    @dbus.service.method("org.freedesktop.login1.Manager", in_signature="ssss", out_signature="h")
    def Inhibit(self, what, who, why, mode):
        raise dbus.exceptions.DBusException("no inhibitors in a scenario")


manager = Manager()
sessions = [Session(SESSION_PATH, True), Session("/org/freedesktop/login1/session/auto", False)]
NAME = dbus.service.BusName("org.freedesktop.login1", BUS)


def on_stdin(fd, condition):
    data = os.read(fd, 256).decode()
    if not data and condition & GLib.IO_HUP:
        loop.quit()
        return False
    for line in data.split("\n"):
        line = line.strip()
        if line == "lock-session":
            sessions[0].Lock()
        elif line == "unlock-session":
            sessions[0].Unlock()
        elif line == "quit":
            loop.quit()
            return False
    return True


GLib.io_add_watch(0, GLib.IO_IN | GLib.IO_HUP, on_stdin)
say("ready")
loop.run()
