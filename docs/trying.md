# Trying VictiDE

For a person who wants to see the desktop. Start with a window inside the desktop you already use; the real session on the console comes after the compositor's first DRM run.

## 1. In a window (recommended first)

The whole session (limen as a window, metator, the bar, the lock daemon, X11) opens as one window of the Wayland desktop you are in (niri, KWin, GNOME, ...). Nothing of your desktop is touched: your settings are not read (a throwaway copy of the defaults is used), nothing is imported into your systemd user manager or D-Bus, and the portal is not started.

Run it **from a terminal inside your graphical session**, not over ssh: the window has to open on that session's display.

### From a staged tree

On the test machine a ready tree is staged in `/tmp/victi-try/` (release binaries of the current working set, the scenes, the default settings):

```
/tmp/victi-try/try.sh
```

If `/tmp` was cleared, stage it again on the build host from this repository: `just build && just stage-try` (or `just stage-try DIR` elsewhere).

### From the source tree

With the repositories side by side and built (`just build`):

```
just try
```

### What you see

- A window titled `limen`. Inside: a glass bar along the top with a clock, a foot terminal and a GTK program in columns (limen's test windows instead if neither foot nor a GTK program is installed).
- The terminal shows where the settings are: a temporary directory with `victi.toml`, `metator.toml`, `limen.toml` and `shell.toml`. Edits apply live (try `mode = "stacking"` in `metator.toml`, or `accent` in `victi.toml`).
- X11 programs work: try.sh prints `DISPLAY=:N` (limen's xwayland-satellite) and the foot inside has it set, so `xterm` or `glxgears` typed there open as windows of VictiDE.

### Keys

Your desktop keeps its own shortcuts until you grab the input:

| Key | |
|---|---|
| Ctrl+Alt+G | grab the keyboard and pointer for VictiDE (Super keys reach it), and release them |
| Super+Return | a terminal (foot) |
| Super+Q | close the focused window |
| Super+Left / Right / Up / Down | move the focus |
| Super+Shift+Left / Right | move the column |
| Super+Space | tiling and stacking |
| Super+Page_Down / Page_Up | next / previous workspace |
| Super+F | float the focused window |

The full list is the `[[bindings]]` of `metator.toml`.

The lock engages after 5 minutes without input (`--lock-idle-after SECONDS` to change it: `try.sh --lock-idle-after 30`). Your own password unlocks it (through the PAM service `login` while `/etc/pam.d/victi-lock` is not installed).

### Leaving

Close the window, or press Ctrl+C in the terminal you started it from. Everything stops and the settings directory is removed (`--keep-config` keeps it).

## 2. Installed, from a display manager

```
just build
sudo just install /usr          # or DESTDIR=... just install /usr for a package
```

This installs the binaries, `/usr/lib/victi-portal`, the scenes in `/usr/share/victi/scenes`, the session entry `/usr/share/wayland-sessions/victi.desktop`, the portal's files, `victi-session.target` and `victi-portal.service` in `/usr/lib/systemd/user`, `/etc/pam.d/victi-lock`, and the default settings in `/usr/share/victi/defaults` (copy them to `~/.config/victi/` to edit). `just uninstall /usr` removes exactly what was installed.

A display manager then lists "VictiDE"; it runs `victi-session`, which starts limen on DRM. Do this only after the first DRM run below has worked on the machine.

## 3. On the console (the first DRM run)

limen's DRM backend has been proven on the RTX 4060 without a display, but its first run on a real monitor needs a person at the machine. Follow limen's [`docs/drm.md`](../../limen/docs/drm.md) ("First run": the probe inside your desktop, then `drm-first-run.sh` from a free VT) before trying the session there.

After that, from a text console login (Ctrl+Alt+F3, log in):

```
victi-session --backend drm                                                       # installed
/path/to/victi-session/launcher/target/release/victi-session --dev --backend drm  # from a source tree
```

limen's DRM options pass through, for example `--limen-arg --drm-connector --limen-arg HDMI-A-1` or `--limen-arg --drm-format --limen-arg xrgb8888`. Ctrl+Alt+F1..F12 switch VTs; Ctrl+Alt+Backspace stops limen and with it the session.

## When something goes wrong

The launcher writes one line per step on its standard error (`victi-session: started metator (pid ...)`, `victi-lock exited ...`, `giving up on ...`), followed by the parts' own lines. A part that keeps failing is given up after five quick tries and the session goes on without it; limen exiting ends the session. See [session.md](session.md) for the rules.
