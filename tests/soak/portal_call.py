#!/usr/bin/env python3
"""An application's calls on xdg-desktop-portal (the frontend), for the soak.

    portal_call.py screenshot BUS_ADDRESS TOKEN
    portal_call.py screencast BUS_ADDRESS TOKEN TYPES CURSOR WATCH_MS GST [PACE]
    portal_call.py inhibit BUS_ADDRESS SECONDS

victi-portal answers its impl interfaces only to the frontend, so the soak
asks the frontend, as applications do: org.freedesktop.portal.Screenshot,
or org.freedesktop.portal.ScreenCast CreateSession, SelectSources, Start
and OpenPipeWireRemote, each answered by its Request's Response signal.

screenshot prints `response CODE URI`.

screencast prints `start CODE NODE` once Start has answered (NODE is -1
without a stream), then, with GST=1, reads the node for WATCH_MS through
`gst-launch-1.0 pipewiresrc fd=N path=NODE` on the restricted PipeWire
connection the frontend hands out, prints `gst EXIT`, closes the session
(`Session.Close`) and prints `closed`. Any failure prints `error STAGE
MESSAGE` and exits 1. The session is the caller's: it lives as long as
this connection, so the script stays up until it has closed it. With
PACE=1 it also prints `buf EPOCH` for every buffer GStreamer received (the
wall clock when its line came), for the soak to count against limen's frames.

inhibit holds an org.freedesktop.ScreenSaver Inhibit (victi-portal's) for
SECONDS: prints `cookie N`, then `released` after UnInhibit.
"""
import os
import signal
import subprocess
import sys
import time

import dbus
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

DESKTOP = "org.freedesktop.portal.Desktop"
DESKTOP_PATH = "/org/freedesktop/portal/desktop"


def say(text):
    print(text, flush=True)


def fail(stage, message):
    say(f"error {stage} {message}")
    sys.exit(1)


class Portal:
    def __init__(self, address):
        DBusGMainLoop(set_as_default=True)
        self.bus = dbus.bus.BusConnection(address)
        self.sender = self.bus.get_unique_name()[1:].replace(".", "_")
        self.obj = self.bus.get_object(DESKTOP, DESKTOP_PATH)

    def request(self, interface, method, token, args, timeout=60):
        """Calls METHOD (its last argument the options, with handle_token)
        and waits for its Response: (code, results)."""
        path = f"{DESKTOP_PATH}/request/{self.sender}/{token}"
        loop = GLib.MainLoop()
        got = {}

        def on_response(code, results):
            got["r"] = (int(code), results)
            loop.quit()

        match = self.bus.add_signal_receiver(
            on_response,
            signal_name="Response",
            dbus_interface="org.freedesktop.portal.Request",
            path=path,
        )
        try:
            handle = self.obj.get_dbus_method(method, interface)(*args, timeout=timeout)
            if str(handle) != path:
                # An old frontend's handle: listen there too.
                self.bus.add_signal_receiver(
                    on_response,
                    signal_name="Response",
                    dbus_interface="org.freedesktop.portal.Request",
                    path=str(handle),
                )
            GLib.timeout_add(int(timeout * 1000), loop.quit)
            if "r" not in got:
                loop.run()
        finally:
            match.remove()
        if "r" not in got:
            raise TimeoutError(f"{method}: no Response in {timeout} s")
        return got["r"]


def screenshot(address, token):
    p = Portal(address)
    try:
        code, results = p.request(
            "org.freedesktop.portal.Screenshot",
            "Screenshot",
            token,
            ["", dbus.Dictionary({"handle_token": token}, signature="sv")],
        )
    except Exception as e:  # noqa: BLE001
        fail("Screenshot", str(e).replace("\n", " "))
    say(f"response {code} {results.get('uri', '')}")


def screencast(address, token, types, cursor, watch_ms, gst, pace=False):
    p = Portal(address)
    cast = "org.freedesktop.portal.ScreenCast"
    try:
        code, results = p.request(
            cast,
            "CreateSession",
            f"{token}c",
            [dbus.Dictionary({"handle_token": f"{token}c", "session_handle_token": f"{token}s"}, signature="sv")],
        )
    except Exception as e:  # noqa: BLE001
        fail("CreateSession", str(e).replace("\n", " "))
    if code != 0:
        fail("CreateSession", f"code {code}")
    session = dbus.ObjectPath(str(results["session_handle"]))

    def close():
        try:
            p.bus.get_object(DESKTOP, session).get_dbus_method(
                "Close", "org.freedesktop.portal.Session"
            )(timeout=20)
        except Exception as e:  # noqa: BLE001
            fail("Close", str(e).replace("\n", " "))
        say("closed")

    try:
        code, _ = p.request(
            cast,
            "SelectSources",
            f"{token}e",
            [
                session,
                dbus.Dictionary(
                    {
                        "handle_token": f"{token}e",
                        "types": dbus.UInt32(types),
                        "cursor_mode": dbus.UInt32(cursor),
                    },
                    signature="sv",
                ),
            ],
        )
    except Exception as e:  # noqa: BLE001
        fail("SelectSources", str(e).replace("\n", " "))
    if code != 0:
        say(f"start {code} -1 SelectSources")
        close()
        return
    try:
        code, results = p.request(
            cast,
            "Start",
            f"{token}t",
            [session, "", dbus.Dictionary({"handle_token": f"{token}t"}, signature="sv")],
        )
    except Exception as e:  # noqa: BLE001
        fail("Start", str(e).replace("\n", " "))
    streams = results.get("streams", []) if code == 0 else []
    node = int(streams[0][0]) if streams else -1
    say(f"start {code} {node}")
    if code != 0 or node < 0:
        close()
        return
    if gst:
        try:
            fd = p.obj.get_dbus_method("OpenPipeWireRemote", cast)(
                session, dbus.Dictionary({}, signature="sv"), timeout=20
            )
        except Exception as e:  # noqa: BLE001
            fail("OpenPipeWireRemote", str(e).replace("\n", " "))
        fd = fd.take()
        argv = ["gst-launch-1.0", "-q", "pipewiresrc", f"fd={fd}", f"path={node}",
                "do-timestamp=true", "!", "fakesink", "sync=false"]
        if pace:
            # -v prints fakesink's last-message ("chain ...") for every buffer.
            argv = ["stdbuf", "-oL", "gst-launch-1.0", "-v", "pipewiresrc", f"fd={fd}", f"path={node}",
                    "do-timestamp=true", "!", "fakesink", "sync=false", "silent=false"]
        env = dict(os.environ)
        if pace and os.environ.get("SOAK_GST_DEBUG"):
            env["GST_DEBUG"] = os.environ["SOAK_GST_DEBUG"]
        child = subprocess.Popen(
            argv,
            pass_fds=[fd],
            stdin=subprocess.DEVNULL,
            stdout=subprocess.PIPE if pace else None,
            stderr=subprocess.STDOUT if pace else None,
            text=True,
            env=env,
        )
        os.close(fd)
        if pace:
            import threading

            def read():
                other = 0
                for line in child.stdout:
                    if "chain" in line:
                        say(f"buf {time.time():.4f}")
                    elif other < 400:
                        other += 1
                        say(f"gst-line {line.strip()[:200]}")

            threading.Thread(target=read, daemon=True).start()
        time.sleep(watch_ms / 1000.0)
        child.send_signal(signal.SIGINT)
        try:
            status = child.wait(timeout=5)
        except subprocess.TimeoutExpired:
            child.kill()
            status = child.wait()
        say(f"gst {status}")
    else:
        time.sleep(watch_ms / 1000.0)
    close()


def inhibit(address, seconds):
    bus = dbus.bus.BusConnection(address)
    try:
        obj = bus.get_object("org.freedesktop.ScreenSaver", "/org/freedesktop/ScreenSaver")
        iface = dbus.Interface(obj, "org.freedesktop.ScreenSaver")
        cookie = int(iface.Inhibit("victi-soak", "the soak holds the screen awake", timeout=20))
    except Exception as e:  # noqa: BLE001
        fail("Inhibit", str(e).replace("\n", " "))
    say(f"cookie {cookie}")
    time.sleep(seconds)
    try:
        iface.UnInhibit(dbus.UInt32(cookie), timeout=20)
    except Exception as e:  # noqa: BLE001
        fail("UnInhibit", str(e).replace("\n", " "))
    say("released")


def main():
    what = sys.argv[1]
    if what == "screenshot":
        screenshot(sys.argv[2], sys.argv[3])
    elif what == "screencast":
        screencast(
            sys.argv[2],
            sys.argv[3],
            int(sys.argv[4]),
            int(sys.argv[5]),
            int(sys.argv[6]),
            sys.argv[7] == "1",
            len(sys.argv) > 8 and sys.argv[8] == "1",
        )
    elif what == "inhibit":
        inhibit(sys.argv[2], float(sys.argv[3]))
    else:
        fail("usage", __doc__)


if __name__ == "__main__":
    main()
