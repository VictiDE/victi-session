# Trying VictiDE

For a person who wants to see the desktop. Start with a window inside the desktop you already use; the real session on the console comes after the compositor's first DRM run.

## 1. In a window (recommended first)

The whole session opens as one window of the Wayland desktop you are in (niri, KWin, GNOME, ...): limen nested, metator with its window frames, switcher and overview, the shell's bar, notifications and launcher, the lock daemon, X11, a terminal and a GTK program. Nothing of your desktop is touched: the session gets its own runtime directory, settings (a copy of the defaults), data and state under one temporary directory and its own D-Bus session bus (a private `dbus-daemon`, for the notifications and the tray), and all of it goes when the session ends. Nothing is imported into your systemd user manager or your D-Bus, the portal is not started, and your sound server is left alone unless you pass `--audio`.

Run it **from a terminal inside your graphical session**, not over ssh: the window has to open on that session's display.

### From a staged tree

On the test machine a ready tree is staged in `/tmp/victi-try/` (release binaries of the current working set, every scene of victi-shell, the default settings):

```
/tmp/victi-try/try.sh
```

If `/tmp` was cleared, stage it again on the build host from this repository: `just build && just stage-try` (or `just stage-try DIR` elsewhere).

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
| `--audio` | let the session's programs and the bar's volume module use your PipeWire / PulseAudio |
| `--keep` | keep the temporary directory (settings, the session's log) afterwards |
| anything else | goes to `victi-session`, for example `--lock-idle-after 30` |

### What you see

- A window titled `limen`. Inside, along the top, the glass bar: on the left the workspaces (the one shown is lit; a click switches, the wheel cycles), the tiling/stacking switch and the focused window's title; the clock with the date in the middle (a click opens a month calendar); on the right the tray, network, volume and battery where there is something to show, and the notification bell.
- A foot terminal and a GTK program (zenity's info dialog) in scrolling columns. Tiled windows have a thin frame that is lit in the accent colour for the focused one; in stacking mode (Super+Space) every window has a glass title bar with minimize, maximize and close buttons (a double click on it maximizes, a right click opens the window menu, a drag moves the window, the edges resize).
- The terminal is inside the session: `notify-send hello` shows a notification card at the top right, `metator msg state` and `victi-shell msg status` talk to the session's parts, X11 programs (`xterm`, `glxgears`) open as windows of VictiDE (`DISPLAY` is limen's xwayland-satellite, printed by try.sh).
- Settings are a temporary copy (path printed at start): `victi.toml`, `metator.toml`, `limen.toml`, `shell.toml`. Edits apply live: try `mode = "stacking"` in `metator.toml`, `accent` or `scheme` in `victi.toml`, the bar's modules in `shell.toml`.

### Keys

Your desktop keeps its own shortcuts until you grab the input:

| Key | |
|---|---|
| Ctrl+Alt+G | grab the keyboard and pointer for VictiDE (Super keys reach it), and release them |
| Super+Return | a terminal (foot) |
| Super+D | the launcher: type to filter, Up/Down to choose, Enter to open, Escape to close |
| Super+L | lock (your own password unlocks; PAM service `login` while `/etc/pam.d/victi-lock` is not installed) |
| Super+Q | close the focused window |
| Super+Left / Right / Up / Down | move the focus |
| Super+Shift+Left / Right | move the column |
| Super+1 .. Super+9 | workspace 1 .. 9 |
| Super+Page_Up / Page_Down | the workspace above / below |
| Super+Shift+Page_Up / Page_Down | move the window to the workspace above / below |
| Super+Space | tiling and stacking |
| Super+F | float the focused window (tiling mode) |
| Super+M | maximize |
| Super+Shift+F | fullscreen |
| Super+Tab | the overview: arrows and Enter or a click pick a window, 1 .. 9 show a workspace, Escape leaves |
| Alt+Tab, Alt+Shift+Tab | the window switcher; letting Alt go focuses the selected window |
| Super+N | the notification centre |
| Super+B | the bar from the keyboard (arrows, Enter, Escape) |
| Super+[ / Super+] / Super+. | consume into the column on the left / right, expel from the column |
| Super+= / Super+- | grow / shrink the column |
| Super+Ctrl+Left / Right | focus the output on the left / right |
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

This installs the binaries, `/usr/lib/victi-portal`, every scene directory of victi-shell in `/usr/share/victi/scenes`, the session entry `/usr/share/wayland-sessions/victi.desktop`, the portal's files, `victi-session.target` and `victi-portal.service` in `/usr/lib/systemd/user`, `/etc/pam.d/victi-lock`, and the default settings in `/usr/share/victi/defaults`: victi-config's, with the session's own (`data/defaults`: the whole bar, the launcher and lock keys, frames) over them. Copy them to `~/.config/victi/` before the first start: the parts read only that directory, and without it they use their built-in defaults (a bar with the clock alone, no key for the launcher or the lock). `just uninstall /usr` removes exactly what was installed.

A display manager then lists "VictiDE"; it runs `victi-session`, which starts limen on DRM. Do this only after the first DRM run below has worked on the machine.

## 3. On the console (the first DRM run)

limen's DRM backend has been proven on the RTX 4060 without a display, but its first run on a real monitor needs a person at the machine. Follow limen's [`docs/drm.md`](../../limen/docs/drm.md) ("First run": the probe inside your desktop, then `drm-first-run.sh` from a free VT) before trying the session there. On the test machine the binaries that page uses are staged in `/tmp/limen-drm/` (`limen`, `stub-client`, `drm-first-run.sh`, from limen's current main).

After that, from a text console login (Ctrl+Alt+F3, log in):

```
victi-session --backend drm                                                       # installed
/path/to/victi-session/launcher/target/release/victi-session --dev --backend drm  # from a source tree
```

limen's DRM options pass through, for example `--limen-arg --drm-connector --limen-arg HDMI-A-1` or `--limen-arg --drm-format --limen-arg xrgb8888`. Ctrl+Alt+F1..F12 switch VTs; Ctrl+Alt+Backspace stops limen and with it the session.

## When something goes wrong

The launcher writes one line per step on its standard error (`victi-session: started metator (pid ...)`, `victi-lock exited ...`, `giving up on ...`), followed by the parts' own lines. A part that keeps failing is given up after five quick tries and the session goes on without it; limen exiting ends the session. See [session.md](session.md) for the rules.
