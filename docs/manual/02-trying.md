# 2. Trying it

There are two ways to see VictiDE. The safe one runs it as a window inside the Wayland desktop you already use. The real one runs it on a console and takes over the screen. Start with the window.

Both need the programs built first. Chapter 3 explains building; the short version is below.

## What you need

- Linux with a Vulkan driver. On NVIDIA that is the proprietary driver with its DRM kernel modesetting on (`nvidia_drm.modeset=1`). Without a usable GPU driver, use `--software` (lavapipe, software Vulkan), which is slow.
- A Rust toolchain and [`just`](https://github.com/casey/just).
- For the window: a running Wayland desktop (niri and KWin were tried), and `dbus-daemon`.
- Optional, each adds something to the trial: a terminal (`foot`, or any other: `Super+Return` opens the default one), a GTK 4 program (the script looks for `gtk4-widget-factory`, `gtk4-demo`, `gnome-text-editor`, `gnome-calculator` or `zenity`), `xwayland-satellite` (X11 programs), `pipewire` and `xdg-desktop-portal` (the portal: GTK and Qt programs come up dark, screenshots, screen sharing).

The project does not list its build dependencies. From its `Cargo.toml` files they include libwayland, libxkbcommon, libinput, libudev, libseat, libgbm, PAM and PipeWire development files. Your distribution's package names are yours to find; the build stops with a clear message when one is missing.

## In a window

### Get and build it

The eight repositories must sit side by side. `dev/setup.sh` clones the missing ones next to `victi-session`:

```
git clone https://github.com/VictiDE/victi-session.git
cd victi-session
sh dev/setup.sh --dry-run
sh dev/setup.sh
just build
```

`--dry-run` only says what it would clone. `just build` runs `cargo build --release` in every part. It takes a while and a lot of memory.

### Run it

From a terminal inside your graphical session, not over ssh (the window has to open on that session's display):

```
just try
```

Options go after `try`:

```
just try --software --size 1600x900
just try --outputs 2
```

The same without `just`, from the `victi-session` directory:

```
sh dev/try.sh --dev-root .. --software
```

| Option | What it does |
|---|---|
| `--software` | Render with software Vulkan (lavapipe) instead of the GPU. Needs lavapipe installed (`vulkan-swrast` or `mesa-vulkan-drivers`). |
| `--size WxH` | The window size to ask for. Your desktop may tile the window anyway. |
| `--outputs N` | Open N windows, 1 to 8, each one monitor of VictiDE, each with its own bar. |
| `--audio` | Let the session's programs and the bar's volume module use your sound server. Without it, the session has a PipeWire of its own and your sound is left alone. |
| `--keep` | Keep the temporary directory (the settings and the session's log) when the session ends. |
| `--dev-root DIR` | Take the programs from a source tree (what `just try` passes). Without it, from `bin/` next to the script. |
| anything else | Passed to `victi-session`, for example `--lock-idle-after 30`. |

`-h` or `--help` prints the script's own header.

To keep a ready-to-run copy of the programs, scenes and default settings in one directory (by default `$XDG_RUNTIME_DIR/victi-try`; the recipe makes it with mode 0700, or uses one of yours that exists, and refuses one that is not yours; `just stage-try DIR` names another):

```
just stage-try
"$XDG_RUNTIME_DIR/victi-try/try.sh"
```

### What happens, and what you see

Nothing of your desktop is touched. The session gets a temporary directory with its own runtime directory, settings, D-Bus session bus and PipeWire. Everything is removed when it ends. Nothing is imported into your systemd user manager or your D-Bus.

A window titled `limen` opens. Inside it you see:

- The glass bar along the top.
- A terminal (`foot`) and a GTK program in scrolling columns, if you have them.
- A thin frame round each tiled window, lit in the accent colour for the focused one.
- The wallpaper behind everything: VictiDE's own picture, Tide (or the shell's own gradient, if the pictures were not staged).

The script prints the path of the settings copy and of the log, the X11 `DISPLAY`, and the keys.

Programs you start from the terminal inside the window belong to the session: `notify-send hello` shows a notification, `metator msg state` and `victi-shell msg status` talk to the session's own parts, and `xterm` or `glxgears` open as VictiDE windows.

The settings are a **copy** of the defaults in the temporary directory (`config/`). Edit those files while it runs: `mode = "stacking"` in `metator.toml`, `scheme = "light"` in `victi.toml`, the bar's modules in `shell.toml`. They apply at once. Changes to the copy do not outlast the session unless you used `--keep`.

### Keys while it runs

Your desktop keeps its own shortcuts until you give VictiDE the keyboard.

| Key | What it does |
|---|---|
| `Ctrl+Alt+G` | Grab the keyboard and pointer for VictiDE, so that Super keys reach it. Press again to release. The window title says when it is grabbed. |
| `Super+Return` | A terminal |
| `Super+D` | The launcher |
| `Super+Space` | The next window arrangement: scrolling, tiling, stacking |
| `Super+Tab` | The overview |
| `Alt+Tab` | The window switcher |
| `Super+L` | Lock (your own password unlocks) |
| `Super+Shift+S` | A screenshot of a region (chapter 4) |
| `Super+Escape` | The session menu (see the warning below) |

The rest is in chapter 5.

**Do not use Suspend, Hibernate, Restart or Power off of the session menu in the trial window.** The trial gives the session a private session bus but not a private system bus, so the menu asks your computer's own logind, and what it allows, it does. The project has not tried it, and does not know that the countdown or the menu stops it. Lock and Log out are safe: Log out ends the trial.

The lock also engages after 5 minutes without input. The trial does not lock before your machine sleeps (your desktop does that).

### Leaving

Close the window, or press `Ctrl+C` in the terminal you started it from. Everything the session started stops, and so do programs you started from its launcher or terminal. If the session fails, the end of its log is printed.

If the lock is showing and you cannot unlock it, close the window.

## On a console

On a console, limen drives the monitors directly (DRM/KMS) and VictiDE replaces the desktop. This has been done on one machine only (chapter 1): limen alone, and a whole session, ran there on a console (an RTX 4060, one monitor). Do it in steps, and keep another way in: a second computer with ssh, or a desktop session on another console.

You need a console login (not ssh, not a terminal in another desktop). limen gets the screen and the input devices through logind (`libseat`). If you have neither logind nor seatd, it exits with a message.

### Step 1: ask what it would do

The probe reads the state of the graphics card and tests what limen would do. It never takes the screen. Run it as your user, inside your desktop:

```
limen --drm-probe
```

Look for these lines in the output:

- `atomic modesetting: yes`.
- Your monitor's modes, one marked `<- chosen`, and under each connected connector `would be driven by CRTC N with primary plane P`.
- Under "What --backend drm would drive", one line for each monitor and no line saying a connector is "not driven".
- `IN_FENCE_FD true` and a non-empty list of common modifiers.
- `ADDFB2 on the card: ok` for Vulkan and for Gbm. A failure for Vulkan alone is fine: limen then uses GBM.

If your desktop is the DRM master, the probe says "not master". That is expected.

### Step 2: run limen alone for 30 seconds

Switch to a free console with `Ctrl+Alt+F3`, log in, and run limen's first-run script. It writes a report to a directory, runs limen for 30 seconds with two test windows, and then stops by itself:

```
LIMEN_BIN=/path/to/limen/target/release /path/to/limen/tools/drm-first-run.sh ~/limen-run-1 --drm-format xrgb8888
```

`--drm-format xrgb8888` asks for ordinary 8-bit output, the most common path. Move the mouse: the cursor must follow. When it works, run it again with the defaults (10-bit output, which has also worked on the test machine, at 60 Hz and at 240 Hz):

```
LIMEN_BIN=/path/to/limen/target/release /path/to/limen/tools/drm-first-run.sh ~/limen-run-2
```

What to look for and what each failure means is in limen's `docs/drm.md`, sections "First run" and "How it can fail on NVIDIA". The report directory holds what to attach to a bug report (chapter 9).

### Step 3: the whole session

From a console login:

```
exec victi-session --backend drm
```

Use `exec`: the session then takes your login shell's place, and when it ends the console asks for a login again. Without it, the shell you typed into would come back, logged in as you, if the compositor stopped while the screen was locked; VictiDE ends your login session in that case (`loginctl terminate-session`), and `exec` covers the rest.

On a console, with no `WAYLAND_DISPLAY` set, `--backend drm` is the default, so `victi-session` alone does the same. From a source tree that is not installed:

```
exec /path/to/victi-session/launcher/target/release/victi-session --dev --backend drm
```

limen's own DRM options pass through `--limen-arg`. Each word is one argument:

```
exec victi-session --backend drm --limen-arg --drm-connector --limen-arg HDMI-A-1
exec victi-session --backend drm --limen-arg --drm-format --limen-arg xrgb8888
```

The first drives only one connector. The second asks for 8-bit output. `limen --help` lists every DRM option. Two experimental ones, `--drm-direct-scanout` and `--drm-cursor-plane`, have never been run on a display; leave them off.

The launcher writes one line per step to its standard error. From a console that is your terminal; to keep it, redirect it:

```
exec victi-session --backend drm 2> ~/victi-session.log
```

### Getting out when something goes wrong

limen reads these keys itself, before any program or key binding sees them, so they work without any window having focus.

| What | How |
|---|---|
| Stop the session | `Ctrl+Alt+Backspace`. It stops limen, and the launcher stops everything else. You are back at the console's login prompt (with `exec`; without it, at your shell). |
| ... while the screen is locked | `Ctrl+Alt+Backspace` is **ignored** while locked: stopping limen would end the lock and hand you the console. Use the next two lines. |
| Switch to another console | `Ctrl+Alt+F1` to `Ctrl+Alt+F12`. This works while locked and while a program hangs. VictiDE keeps running on its console; switch back to see it. |
| From another computer | `ssh` in and run `pkill -TERM -u "$USER" victi-session`. If the launcher itself is stuck, `pkill -TERM limen`, then `pkill -KILL limen`. If the screen was locked, the launcher then ends your login session on that console (`loginctl terminate-session`): you are logged out there, and nothing of yours is left open on it. |
| From another console | Log in on `Ctrl+Alt+F2` and run the same `pkill` as above. |

Ending the session is also how you log out. The session menu (`Super+Escape` or the bar's power button) has a Log out entry that does the same as stopping the launcher; `Ctrl+Alt+Backspace` is the way out when nothing responds. Either way the screen goes back to the text console.

If the screen is black, see chapter 9, "Black screen".
