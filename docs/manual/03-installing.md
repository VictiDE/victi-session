# 3. Installing

This chapter describes what `victi-session`'s `just` recipes do on `main`: build, install, uninstall, from source. (`packaging/` in the repository has recipes for Arch Linux packages and notes for other distributions; see its README. They are not described here.) Read chapter 2 first: do not install a desktop you have not seen run.

## What you need

- Linux, with logind (or seatd) for the console.
- A Vulkan driver for your GPU.
- A Rust toolchain. The code uses edition 2024 and let-chains, so Rust 1.88 or newer. The project does not state a minimum.
- [`just`](https://github.com/casey/just), `git`, `sh`.
- Development files for libwayland, libxkbcommon, libinput, libudev, libseat, libgbm, PAM and PipeWire. This is inferred from the `Cargo.toml` files and is not an official list.
- To run the full session: `xwayland-satellite` (X11 programs), `foot` (the default terminal), `xdg-desktop-portal` and `xdg-desktop-portal-gtk` (the file chooser comes from it), PipeWire, and a D-Bus session bus. The session starts without them, and the matching function is missing: no X11 programs without `xwayland-satellite`, `Super+Return` does nothing without `foot` (change it, recipe 4), no dark GTK programs, screenshots or screen sharing without the portal and PipeWire.

## Build

The repositories must sit side by side, as in chapter 2:

```
git clone https://github.com/VictiDE/victi-session.git
cd victi-session
sh dev/setup.sh
just build
```

`just build` runs `cargo build --release` in limen, metator, scaena, victi-shell's supervisor (`victi-shell`), lock (`victi-lock`) and greeter (`victi-greeter`, `victi-greeter-session`), victi-portal, victi-config and the launcher (`victi-session`). It does not build victi-settings, the Settings app (chapter 6.12).

Two things to know:

- It builds what is in the sibling directories. They should all be on `main`. The submodules in `repos/` record an older set; `just layout=repos build` builds that, and this manual does not describe it.
- The login screen's files are installed, but nothing switches your display manager to it. See "The login screen" below.

`just check` runs formatting, lints and tests everywhere. You do not need it to install.

## Install

```
just install /usr
```

Run it as root, or collect the files in a directory for a package:

```
sudo just install /usr
DESTDIR=/tmp/pkg just install /usr
```

`just install PREFIX` needs the build to exist. It copies:

| What | Where (under `PREFIX`; `/etc` for `/usr`, `PREFIX/etc` otherwise) |
|---|---|
| `limen`, `metator`, `scaena`, `victi-shell`, `victi-lock`, `victi-greeter`, `victi-greeter-session`, `victi-config`, `victi-session` | `bin/` |
| `victi-portal` | `lib/victi-portal` (it is started by D-Bus or by the session, not from `PATH`) |
| Every scene directory of victi-shell (bar, lib, wm, notifications, launcher, lock, wallpaper, osd, session, screenshot, clipboard, greeter: whatever has a scene in it) | `share/victi/scenes/` |
| The session entry for display managers | `share/wayland-sessions/victi.desktop` |
| The default settings as files | `share/victi/defaults/*.toml` |
| The greeter's system user and state directory (`victi-greeter.sysusers.conf`, `victi-greeter.tmpfiles.conf`) | `lib/sysusers.d/`, `lib/tmpfiles.d/` |
| An example `greetd` configuration, for you to read and copy; it is never put in `/etc/greetd` | `share/victi/greeter/greetd-config.toml` |
| The portal's files | `share/xdg-desktop-portal/portals/victi.portal`, `share/xdg-desktop-portal/victi-portals.conf`, `share/dbus-1/services/org.freedesktop.impl.portal.desktop.victi.service` |
| `victi-portal.service` and `victi-session.target` | `lib/systemd/user/` |
| The PAM service of the lock | `/etc/pam.d/victi-lock` |
| A list of everything installed, as the paths of the installed system (without `DESTDIR`) | `share/victi/install-manifest` |

`just uninstall PREFIX` removes exactly the files in that manifest.

The installed session needs no settings files. Without any file in `~/.config/victi/`, every part uses victi-config's defaults, which make a usable session. The files in `share/victi/defaults/` are those defaults with comments. To change something, copy them:

```
mkdir -p ~/.config/victi
cp /usr/share/victi/defaults/*.toml ~/.config/victi/
victi-config check
```

You can also copy only the file you want to change, and delete everything in it but the keys you change. Chapter 6 explains the files.

## Logging in

### From a display manager

`just install` puts `victi.desktop` in `share/wayland-sessions/`. Any display manager that lists Wayland sessions will then offer "VictiDE". It runs `victi-session`, which starts limen on DRM, then metator, the shell, the lock daemon and the portal.

On the test machine, a login through SDDM worked. The project has not chosen a reference display manager, and has not tried others. If your display manager does not list the session, check that the file is where it looks (`/usr/share/wayland-sessions/`). The session needs a logind session with a seat, which a display manager gives it.

### From a console

Log in on a text console, then:

```
exec victi-session
```

`exec` replaces your login shell with the session, so that no logged-in shell is waiting on that console behind a locked screen (chapter 2).

With no Wayland display in the environment, the launcher uses the DRM backend. Chapter 2 explains the options and how to get out.

### Environment the session sets

The launcher gives every part `XDG_CURRENT_DESKTOP=victi:X-victi`, `XDG_SESSION_DESKTOP=victi`, `XDG_SESSION_TYPE=wayland`, `DESKTOP_SESSION=victi`, `MOZ_ENABLE_WAYLAND=1`, `ELECTRON_OZONE_HINT=auto`, and `QT_QPA_PLATFORMTHEME=xdgdesktopportal` (unless you set your own Qt theme), plus `WAYLAND_DISPLAY` and, when X11 is on, `DISPLAY`. It imports them into your systemd user manager and the D-Bus activation environment, and starts `victi-session.target`. That target pulls in `graphical-session.target` and XDG autostart (`~/.config/autostart/*.desktop` and `/etc/xdg/autostart/*.desktop`, with `OnlyShowIn=` checked against `victi` and `X-victi`).

So services and autostart entries that follow the usual graphical-session rules start with VictiDE. There is no VictiDE-specific autostart. To start a program with the session, give it an XDG autostart entry or a systemd user unit `WantedBy=graphical-session.target`.

## The login screen

VictiDE has its own login screen, `victi-greeter`, a greeter for [greetd](https://git.sr.ht/~kennylevinsen/greetd). State of it:

- It exists on victi-shell's `main`, with tests against a fake `greetd`.
- It has **not** been run with a real `greetd` on a real machine. victi-shell's `greeter/README.md` ends with a checklist of what only such a machine can show.
- `just install` installs its programs, its scene, and the sysusers and tmpfiles snippets (table above), but not `greetd` itself, its configuration, or the switch of your display manager. That is what is left to do by hand, as root: install `greetd`; run `systemd-sysusers` and `systemd-tmpfiles --create` for the two snippets, which make the `greeter` user and its state directory; put a `greetd` configuration in `/etc/greetd/config.toml` (the sample is `share/victi/greeter/greetd-config.toml`); then switch your display manager to `greetd`. Read the greeter's README in full before you do any of it: it is written for Arch Linux and its install section lists the same steps as copy commands. A wrong display manager switch can leave you at a text console; know how to switch back (`systemctl disable greetd; systemctl enable <your old display manager>`).

What the screen does, from its README: lists the users (picture or initials), asks the questions PAM asks, lists the Wayland and X sessions (VictiDE first), has suspend, restart and power off, an accessibility menu (high contrast, large text, reduced motion, light appearance), works on every monitor, and remembers the last user and session.

Its settings are the system's `/etc/victi/victi.toml` (the `[appearance]` table) and `/etc/victi/limen.toml` (keyboard layouts, outputs). The wrapper also takes the keyboard layouts that `localectl set-x11-keymap` keeps.

## Updating and removing

To update, pull the repositories, `just build`, and `just install` again. A running session keeps the programs it started; log out and in to get the new ones, and do not install over a running session (chapter 9, "After an upgrade"). All parts must come from one set of revisions. To remove: `sudo just uninstall /usr`.
