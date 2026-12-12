# Trying VictiDE

For a person who wants to see the desktop. Start with a window inside the desktop you already use; the real session on a console is described below, with what has been tried on hardware.

## 1. In a window (recommended first)

The whole session opens as one window of the Wayland desktop you are in (niri, KWin, GNOME, ...): limen nested, metator with its window frames, switcher and overview, the shell's bar, notifications and launcher, the lock daemon, the Settings portal, X11, a terminal and a GTK program. Nothing of your desktop is touched: the session gets its own runtime directory, settings (a copy of the defaults), data and state under one temporary directory and its own D-Bus session bus (a private `dbus-daemon`, for the notifications, the tray and the portal), and all of it goes when the session ends. On that bus `xdg-desktop-portal` and `victi-portal` run with a PipeWire of the session's own (victi-portal does not start without one), so GTK and Qt programs inside follow `victi.toml`'s colour scheme (dark by default) while your desktop's portal and PipeWire are not used. Nothing is imported into your systemd user manager or your D-Bus, and your sound server is left alone unless you pass `--audio`. The lock does not lock before the machine sleeps (your desktop does; it would hold a sleep inhibitor of the system's logind).

Run it **from a terminal inside your graphical session**, not over ssh: the window has to open on that session's display.

### From a staged tree

`just build && just stage-try` copies everything the session needs (release binaries, every scene of victi-shell, the portal's files, the default settings) into one directory, so it can be run without the source trees:

```
"$XDG_RUNTIME_DIR/victi-try/try.sh"
```

The default directory is `$XDG_RUNTIME_DIR/victi-try` (it goes at logout), or `/tmp/victi-try-UID` without a runtime directory; `just stage-try DIR` puts it elsewhere. The recipe makes it with mode 0700 or refuses a directory of that name that is not yours (another user could have made it, with links in it, and have you run their programs): `just stage-try /tmp/victi-try` is only for a machine you are alone on.

### From the source tree

With the repositories side by side and built (`just build`):

```
just try
```

### Options

| Option | |
|---|---|
| `--software` | render with software Vulkan (lavapipe) instead of the GPU |
| `--size WxH` | the window size to ask for (your compositor may tile it anyway) |
| `--outputs N` | N windows, each one output of VictiDE (1 to 8): a bar on each; Super+Ctrl+Left/Right moves the focus between them, Super+Ctrl+Shift+Left/Right the window |
| `--audio` | let the session's programs and the bar's volume module use your PipeWire / PulseAudio (the portal's screen casts then go there too, instead of to the session's own PipeWire) |
| `--keep` | keep the temporary directory (settings, the session's log) afterwards |
| anything else | goes to `victi-session`, for example `--lock-idle-after 30` |

### What you see

- A window titled `limen`. Inside, along the top, the glass bar: on the left the workspaces (the one shown is lit; a click switches, the wheel cycles), the mode switch (scrolling, tiling, stacking) and the focused window's title; the clock with the date in the middle (a click opens a month calendar); on the right the tray, network, volume and battery where there is something to show, and the notification bell.
- A foot terminal and a GTK program (zenity's info dialog, dark through the portal) in scrolling columns. Tiled windows have a thin frame that is lit in the accent colour for the focused one; in stacking mode (Super+Space) every window has a glass title bar with minimize, maximize and close buttons (a double click on it maximizes, a right click opens the window menu, a drag moves the window, the edges resize).
- The terminal is inside the session: `notify-send hello` shows a notification card at the top right, `metator msg state` and `victi-shell msg status` talk to the session's parts, X11 programs (`xterm`, `glxgears`) open as windows of VictiDE (`DISPLAY` is limen's xwayland-satellite, printed by try.sh).
- Settings are a temporary copy (path printed at start): `victi.toml`, `metator.toml`, `limen.toml`, `shell.toml`. Edits apply live: try `mode = "stacking"` in `metator.toml`, `accent` or `scheme` in `victi.toml`, the bar's modules in `shell.toml`.

### Keys

Your desktop keeps its own shortcuts until you grab the input:

| Key | |
|---|---|
| Ctrl+Alt+G | grab the keyboard and pointer for VictiDE (Super keys reach it), and release them |
| Super+Return | a terminal (foot) |
| Super+D | the launcher: type to filter, Up/Down to choose, Enter to open, Escape to close |
| Super+L | lock: the lock daemon locks (your own password unlocks; PAM service `login` while `/etc/pam.d/victi-lock` is not installed) |
| Super+Q | close the focused window |
| Super+Left / Right / Up / Down | move the focus |
| Super+Shift+Left / Right | move the column |
| Super+1 .. Super+9 | workspace 1 .. 9 |
| Super+Page_Up / Page_Down | the workspace above / below |
| Super+Shift+Page_Up / Page_Down | move the window to the workspace above / below |
| Super+Space | the next mode: scrolling, tiling, stacking |
| Super+F | float the focused window (tiling mode) |
| Super+M | maximize |
| Super+Shift+F | fullscreen |
| Super+Tab | the overview: every workspace zoomed out; arrows move, a click picks a window, a drag moves one, Escape leaves |
| Alt+Tab, Alt+Shift+Tab | the window switcher; letting Alt go focuses the selected window |
| Super+N | the notification centre |
| Super+B | the bar from the keyboard (arrows, Enter, Escape) |
| Super+[ / Super+] / Super+. | consume into the column on the left / right, expel from the column |
| Super+= / Super+- | grow / shrink the column |
| Super+Ctrl+Left / Right | focus the output on the left / right (`--outputs 2`) |
| Super+Ctrl+Shift+Left / Right | move the window to the output on the left / right |
| Super + left drag, right drag | move, resize the window under the pointer |

The full list is the `[[bindings]]` of `metator.toml`; its `[frames]` set what the frames look like (`tiled = "title"` gives tiled windows title bars too).

The lock also engages after 5 minutes without input (`[lock] idle_after` in `shell.toml`, or `try.sh --lock-idle-after 30`).

### Leaving

Close the window, or press Ctrl+C in the terminal you started it from. Everything the session started stops (also programs started from its launcher or terminal: every process with the session's runtime directory) and the temporary directory is removed (`--keep` keeps it). If the session fails, the end of its log is printed.

## 2. Installed, from a display manager

```
just build
sudo just install /usr          # or DESTDIR=... just install /usr for a package
```

This installs the binaries (including the login screen's `victi-greeter` and `victi-greeter-session`, which nothing starts until you set up `greetd`, manual chapter 3), `/usr/lib/victi-portal`, every scene directory of victi-shell in `/usr/share/victi/scenes`, its three wallpapers in `/usr/share/victi/wallpapers`, the session entry `/usr/share/wayland-sessions/victi.desktop`, the portal's files, `victi-session.target` and `victi-portal.service` in `/usr/lib/systemd/user`, `/etc/pam.d/victi-lock`, and victi-config's default settings in `/usr/share/victi/defaults`. Without any file in `~/.config/victi/` the parts use those same defaults (the whole bar, frames, the launcher and lock keys); copy the files there to change them. `just uninstall /usr` removes exactly what was installed.

A display manager then lists "VictiDE"; it runs `victi-session`, which starts limen on DRM. Do this only after the console steps below have worked on the machine.

## 3. On the console

limen has run on a real monitor (an NVIDIA RTX 4060 with the open kernel module, one monitor on HDMI) from a text console: 8-bit output at 1920x1080@60, 10-bit output at 60 Hz, and 10-bit at 240 Hz; then a whole session (limen, metator, the shell, X11) on a console, in which the bar reported 240 Hz and one switch to another console and back worked; and a login through SDDM. The record, with what the runs found and fixed, is limen's [`docs/drm.md`](../../limen/docs/drm.md), "What the real runs proved". Not tried: several monitors, several console switches in a row or one during a flip, direct scan-out, the hardware cursor plane, variable refresh rate.

To run it on a machine for the first time, follow limen's [`docs/drm.md`](../../limen/docs/drm.md) ("First run": the probe inside your desktop, then `drm-first-run.sh` from a free VT).

After that, from a text console login (Ctrl+Alt+F3, log in):

```
exec victi-session --backend drm                                                       # installed
exec /path/to/victi-session/launcher/target/release/victi-session --dev --backend drm  # from a source tree
```

`exec`: the launcher takes the login shell's place, so when the session ends the console shows a login prompt, not your shell, logged in. If limen stops while the screen is locked (a crash, a GPU fault), the launcher ends the login session itself (`loginctl terminate-session`, [session.md](session.md#a-locked-session-never-falls-back-to-an-open-console)); `exec` makes sure nothing is left behind even when that cannot be done.

limen's DRM options pass through, for example `--limen-arg --drm-connector --limen-arg HDMI-A-1` or `--limen-arg --drm-format --limen-arg xrgb8888`. Ctrl+Alt+F1..F12 switch VTs; Ctrl+Alt+Backspace stops limen and with it the session.

## When something goes wrong

The launcher writes one line per step on its standard error (`victi-session: started metator (pid ...)`, `victi-lock exited ...`, `giving up on ...`), followed by the parts' own lines. A part that keeps failing is given up after five quick tries and the session goes on without it; limen exiting ends the session. See [session.md](session.md) for the rules.
