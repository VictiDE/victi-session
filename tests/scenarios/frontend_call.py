#!/usr/bin/env python3
"""Stands in for xdg-desktop-portal for one call to victi-portal.

    frontend_call.py BUS_ADDRESS TOKEN

victi-portal answers its impl interfaces only to the owner of
org.freedesktop.portal.Desktop (the frontend). On a scenario's private
session bus this takes that name, asks victi-portal for a non-interactive
screenshot (what the frontend does once the user allowed it) and prints the
response code and the results, then lets the name go.
"""
import sys

import dbus

bus = dbus.bus.BusConnection(sys.argv[1])
if bus.request_name("org.freedesktop.portal.Desktop", dbus.bus.NAME_FLAG_DO_NOT_QUEUE) != dbus.bus.REQUEST_NAME_REPLY_PRIMARY_OWNER:
    print("name-taken")
    sys.exit(1)
portal = bus.get_object("org.freedesktop.impl.portal.desktop.victi", "/org/freedesktop/portal/desktop")
screenshot = dbus.Interface(portal, "org.freedesktop.impl.portal.Screenshot")
handle = dbus.ObjectPath(f"/org/freedesktop/portal/desktop/request/1_1/{sys.argv[2]}")
response, results = screenshot.Screenshot(handle, "victi-scenario", "", dbus.Dictionary({}, signature="sv"), timeout=60)
print(f"response {int(response)} {results.get('uri', '')}")
