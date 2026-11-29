# 1. What VictiDE is

VictiDE is a desktop environment for Linux made of several programs that talk to each other. You start one launcher, `victi-session`, and it starts the rest. Everything is written in Rust, apart from the scenes of the shell, which are written in a small language of their own.

It is a young project with one test machine. This page says what each part does, what works today, and what does not.

## The parts

| Part | Program | What it does |
|---|---|---|
| limen | `limen` | The **compositor**. It owns the screen and the input devices, runs Wayland programs, draws everything (including the glass effect: blur, refraction, tint), and moves windows to the places the window manager asks for. It has no interface of its own. |
| metator | `metator` | The **window manager**. It decides which window is where, on which workspace, with which focus, and what the keys do. It also draws window frames, the window menu, the window switcher (Alt+Tab) and the overview. |
| scaena | `scaena` | The **scene runtime**. The shell's visible parts are "scenes" (`.scn` files) that scaena draws and animates. You only meet it by name in the process list; metator, the lock and the greeter use it as a library. |
| victi-shell | `victi-shell`, `victi-lock`, `victi-greeter` | The **shell**: the bar, notifications, the launcher, the screen lock, and the login screen. `victi-shell` is the program that starts and restarts the bar, notifications and launcher. |
| victi-portal | `victi-portal` | The backend of `xdg-desktop-portal`: screenshots, screen sharing, and the light or dark setting that GTK and Qt programs follow. |
| victi-config | `victi-config` | The **settings**: the files in `~/.config/victi/`, their defaults, and a checker (`victi-config check`). All other parts read their settings through it. |
| limen-protocols | (none) | The protocol definitions limen and metator use to talk to each other. You never touch it. |
| victi-session | `victi-session` | The **session launcher**, the build and install recipes (`just`), and the scripts for trying the desktop. |

How they fit: limen is the base. metator is the only program allowed on limen's window-manager socket. The shell's programs, your applications and the portal are ordinary Wayland clients of limen. If limen stops, the session ends. If metator, the shell or the portal stops, `victi-session` starts it again and your windows stay where they are.

## What works today

Checked by the project's own tests (on software rendering and on the test machine's GPU) unless noted:

- **The compositor**: windows, glass, fractional scale, several monitors, X11 programs (through `xwayland-satellite`), clipboard, drag and drop, input methods (fcitx5), the session lock, screen capture. It runs as a window inside another Wayland desktop, and on the console (DRM). On the console it ran on the test machine on 2026-11-29: 10-bit output, a 240 Hz mode, a switch to another console and back.
- **The window manager**: scrolling columns (the default layout), five other layouts (master and stack, monocle, grid, spiral, dwindle), one switch between tiling and stacking for the whole system, workspaces per monitor, window frames with buttons and a window menu, the switcher with live miniatures, the overview, snapping of free windows, always-on-top, "on all workspaces", a scratchpad, window rules.
- **The shell**: a bar on each monitor (workspaces, mode switch, title, clock and calendar, tray, network, volume, battery, notification bell), notifications and a notification centre, a launcher, a screen lock with a daemon that locks when you are idle, on request, and before the system sleeps.
- **The portal**: screenshots, screen sharing through PipeWire, and the colour scheme, accent colour, contrast, reduced motion, font and cursor that GTK 4 and Qt 6 programs follow.
- **Settings**: four TOML files, all reloaded live, with the defaults making a usable session when you have no file at all.

## What does not work yet

Plainly, and roughly from what you will notice first to what you will notice later.

- **There is no package.** You build from source. Packaging is being worked on and is not covered here.
- **One test machine.** Everything on real hardware was tried on one computer: an NVIDIA GeForce RTX 4060 with NVIDIA's driver 620.73.04 (open kernel module), Linux 7.3.6, one Samsung Odyssey G40B monitor on HDMI-A-1. Mesa drivers (AMD, Intel) have not been tried, nor a laptop, nor a second real monitor. Several monitors work only on made-up tables and in the headless and nested tests.
- **The login screen has never run on a real machine.** It is written and tested against a fake `greetd`. Until you have tried it yourself, log in from a console or from a display manager that lists Wayland sessions (chapter 3).
- **No settings program.** You edit text files. A mistake in a file is logged, not shown on the screen: the last good settings stay in force. Run `victi-config check` after you edit (chapter 6).
- **Some window-manager features cannot be set from the files yet.** The layouts, named workspaces, snapping and the scratchpad work, but their settings and their key bindings are fixed in metator, and a file cannot change them. You can run them from a terminal with `metator msg action ...` (chapter 8). Chapter 5 lists the built-in keys.
- **Missing things you may expect from a desktop:**
  - no wallpaper;
  - no log out, restart or power menu in the session (log out with Ctrl+Alt+Backspace on a console, chapter 2);
  - no automatic screen blanking or suspend when idle (the lock locks, nothing more);
  - no key or button for screenshots (programs ask the portal for one, chapter 4);
  - no screen-sharing picker (a setting chooses what is shared, chapter 4);
  - no settings, network, Bluetooth or display-configuration windows (display settings go in `limen.toml`; `wlr-randr` and similar tools work, since limen serves `wlr-output-management`);
  - no touchpad gestures, no tablet support beyond a pointer;
  - no brightness or media keys bound (the key names exist, chapter 6, and you can bind them to commands, chapter 7).
- **Accessibility is partial.** The bar, launcher and notifications tell a screen reader what they are (through AT-SPI). The window frames, switcher, overview, lock screen and login screen do not yet. VictiDE is not usable with a screen reader today. Large text, high contrast and reduced motion work (recipes 8 and 9).
- **Rough edges the project knows of** are in chapter 9.

## What was and was not tried on the hardware

| Tried on the test machine | Not tried |
|---|---|
| limen alone on the console: 8-bit and 10-bit, 60 Hz and 240 Hz | Several real monitors, hot-plug of a real monitor |
| A whole session on the console (limen, metator, the shell, X11): the bar showed 240 Hz. limen's notes do not say it was started with `victi-session` | The session started by a display manager; the login screen with real `greetd` |
| One switch to another console and back | Several switches in a row, a switch during a flip |
| Nested inside niri, KWin and limen itself | Nested inside GNOME |
| Software rendering (lavapipe) and the RTX 4060 | AMD, Intel; Mesa on NVIDIA |
| The lock, locked, with the daemon killed and taken over | Sleep and resume on real hardware |
| | Variable refresh rate, HDR, direct scan-out, the hardware cursor plane (the last two are behind flags that are off) |
| | Battery data from a real battery; Wi-Fi |
