# 8. Controlling it from scripts

Three programs of the session answer to scripts: `metator msg` (windows, workspaces, layouts), `victi-shell msg` (bar, launcher, notifications, wallpaper, screenshots, the session menu and more), and `victi-lock` (the lock). metator also runs scripts of your own (below). A fourth, `limen debug`, is a tool for tests and bug reports and is off by default.

All of them find the running session through the environment of the program that starts them. A program started from a key binding, from the launcher or from a terminal of the session has the right one. From anywhere else (ssh, a program from another session) set `XDG_RUNTIME_DIR` and `WAYLAND_DISPLAY` to the session's: `wayland-victi` when `victi-session` runs it (its default `--socket`), else whatever limen printed.

## `metator msg`

```
metator msg state
metator msg subscribe
metator msg version
metator msg action NAME [ARGS...]
metator msg --socket PATH state
```

`metator msg` sends one request, prints the reply and exits (for `subscribe`: every event, until you interrupt). It exits non-zero on an error reply, with the error on standard error. `metator msg --help` shows the usage.

metator listens on `$XDG_RUNTIME_DIR/metator-<display>.sock`, where `<display>` is the client display (the session's `wayland-victi`, so `metator-wayland-victi.sock`). `METATOR_SOCKET` (a path) overrides it on both sides, and `--socket PATH` does for one call. The socket has no authentication of its own: it is as private as your runtime directory.

Every reply is one line of JSON: `{"ok":true,...}` or `{"ok":false,"error":"..."}`.

### `state`

The reply carries `state`, the state after the last update. Its main parts:

| Field | What it is |
|---|---|
| `version` | The IPC version, 1, and metator's (VictiDE's) version: the IPC version is not the product's (chapter 9, "Versions") |
| `mode` | `"scrolling"`, `"tiling"` or `"stacking"` (before 0.3 scrolling columns were reported as `"tiling"` with the layout `"columns"`) |
| `layout`, `layouts` | The layout of the focused output's shown workspace, and every layout name `set-layout` takes |
| `outputs[]` | `name` (the connector), `focused`, `rect` and `usable_area` (`[x, y, w, h]`, global logical pixels), and `workspaces[]` |
| `outputs[].workspaces[]` | `index` (from 1, changes as workspaces come and go), `id` (never reused), `active`, `occupied`, `urgent`, `focused`, `windows` (count), `layout`, `layout_state`, `name` (or `null`), `window_ids` |
| `focus` | The focused window: `window`, `app_id`, `title`, `output`, `workspace`, `floating`, `maximized`, `fullscreen`; or `null` |
| `attention[]` | Windows that ask for attention, until they get focus |
| `keyboard` | The keyboard's `layouts`, the active one (`layout`, `name`), and whether `caps_lock` and `num_lock` are on; `null` until limen has said the layouts |
| `switches` | `lid` (true while a laptop's lid is closed) and `tablet_mode`; each `null` when the computer has no such switch |
| `windows[]` | Every window: `id`, `app_id`, `title`, `output`, `workspace`, `workspace_id`, `rect` (as drawn, frame included), `content` (the window's own surface), and the flags `visible`, `focused`, `tiled`, `floating`, `maximized`, `fullscreen`, `minimized`, `urgent`, `always_on_top`, `all_workspaces`, `snapped`, `tabbed`, `scratchpad` |

The details, and every field, are in metator's `docs/ipc.md`. Clients should ignore fields they do not know: fields are added without raising the version.

```
metator msg state | jq -r '.state.focus.title'
metator msg state | jq '.state.windows[] | select(.floating) | {app_id, title}'
metator msg state | jq '.state.outputs[].workspaces[] | select(.occupied) | .index'
```

(`jq` is not part of VictiDE.)

### `subscribe`

Prints `{"ok":true}`, then the whole state as `{"event":"state","state":...}`, then one line for each change. After each update metator sends whichever parts changed, each whole:

| Event | Carries | When |
|---|---|---|
| `workspaces` | `outputs` | outputs or workspaces changed: one came or went, shown, occupied, urgent, focused |
| `focus` | `focus` | another window has focus, or the focused one changed its title, app id or a state |
| `mode` | `mode`, `layout` | the mode or the focused workspace's layout changed |
| `attention` | `attention` | a window began or stopped asking for attention |
| `windows` | `windows` | a window came, went, moved, was resized, or a flag changed |
| `bell` | `window` | a program rang the bell |
| `keyboard` | `keyboard` | the keyboard layout changed, or Caps Lock or Num Lock went on or off |
| `switches` | `switches` | a lid closed or opened, tablet mode went on or off |

```
metator msg subscribe | jq -c 'select(.event == "focus") | .focus.app_id'
```

A reader that is too slow does not hold metator up: events queue for it.

### `action`

`action NAME [ARGS...]` queues an action. It is applied in the next update. An unknown name or a wrong argument gives `{"ok":false,"error":...}`.

Every action that `[[bindings]]` can name works here, with the same names (chapter 6.3, 60 of them), and arguments as words:

```
metator msg action toggle-mode
metator msg action set-mode stacking
metator msg action focus-workspace 2
metator msg action focus-workspace web
metator msg action set-layout grid
metator msg action spawn foot --title scratch
metator msg action switch-layout next
```

Two forms exist only here:

```
metator msg action focus-workspace 2 DP-1
metator msg action focus-output DP-1
```

`focus-workspace N OUTPUT` and `focus-output OUTPUT` name a monitor by its connector. `switch-layout next` (or `switch-layout N`, counting from 0; in `[[bindings]]`, `keyboard_layout`) switches the keyboard to the next layout of `[input.keyboard] layout` (after the last, the first), for every program; a number one past the last is ignored.

A script's own actions (below) run the same way, when no built-in action has the name.

Calling the switcher from a script (`switcher-next`) holds no key, so it stays open until `Return`, `Escape` or a click.

A key for an action goes in `metator.toml` as a `[[bindings]]` entry (chapter 6.3, recipe 10). `switch-layout` takes a `[[bindings]]` entry like any other action (`action = "switch-layout"`, with `keyboard_layout = "next"` or a number from 0). A key for a script's action has to go through `spawn`: `command = ["metator", "msg", "action", "my-action"]`.

### Scripts in Luau

metator also runs your own scripts, in [Luau](https://luau.org): layouts, window rules, hooks on what happens, key bindings and actions. Settings stay in `metator.toml`; scripts are for what a setting cannot say.

- Every `*.luau` file in `~/.config/victi/metator/` is a script (`init.luau` first, then the others by name). They are loaded at start and again whenever a file in the folder changes.
- A script can register a layout (`metator.layout`), rules after `[[rules]]` (`metator.rule`), hooks (`metator.on("window-opened", ...)`; `metator.on("switch", ...)` hears a laptop's lid and tablet mode), key bindings (`metator.bind`), actions for `metator msg action` (`metator.action`) and timers. It can read the state (`metator.state()`) and ask for focus, closing, moving, floating, sizes, layouts and any action.
- A script runs in a sandbox: no files, no processes of its own, a memory cap and a time budget per call. A script that fails three calls in a row is switched off and its layouts use their fallback (`grid` unless the layout names another); it comes back when its file changes.
- A `[[bindings]]` entry of `metator.toml` wins over a script's binding of the same chord. Since the default list uses many chords, a script can take only the ones it does not use, unless your own `[[bindings]]` list frees them.
- `metator msg script list` shows each script, its status and its last error; `script reload`, `script enable NAME` and `script disable NAME` do what they say. `script eval` is off, and there is no key for it in `metator.toml` yet.

The reference is metator's `docs/scripting.md`, the types for an editor are in `scripts/metator.d.luau`, and there are examples in `scripts/examples/` (a centred-master layout, a floating rule, a workspace for each app).

## `victi-shell msg`

```
victi-shell msg launcher toggle
victi-shell msg bar focus
victi-shell msg notifications dnd toggle
victi-shell msg status
```

The full list:

| Order | What it does |
|---|---|
| `launcher toggle`, `launcher open`, `launcher close` | The launcher |
| `bar focus` | Put the keyboard on the bar of the focused output |
| `bar capture on`, `bar capture off` | A program says it captures the screen: the capture mark on, and back. It never hides a capture the compositor counts. |
| `notifications dnd [on\|off\|toggle]` | Do not disturb |
| `notifications centre` | Open or close the notification centre |
| `notifications clear` | Dismiss every notification |
| `wallpaper set PATH [cover\|contain\|center\|tile] [OUTPUT]` | A picture as the wallpaper, of every monitor or one |
| `wallpaper color #RRGGBB [OUTPUT]`, `wallpaper default [OUTPUT]`, `wallpaper generated [OUTPUT]` | A plain colour; VictiDE's own picture (Tide); the shell's own gradient |
| `wallpaper span on\|off` | One picture across every monitor |
| `wallpaper next [OUTPUT] [--at X,Y]`, `wallpaper previous …` | The next (previous) of your pictures, as Settings lists them (`~/Pictures` and `/usr/share/backgrounds`, three folders deep), after the one shown, set as `wallpaper set` sets one; a look's wallpaper may grow it in from the pointer, or from X,Y. Not while the session is locked |
| `wallpaper reset`, `wallpaper` | Back to `[wallpaper]` of `shell.toml`; what each monitor shows |
| `osd volume up\|down\|mute`, `osd mic mute`, `osd brightness up\|down` | Change it and show it on screen (what the volume and backlight keys run) |
| `osd layout NAME`, `osd caps on\|off`, `osd num on\|off` | Show a keyboard change |
| `session [toggle\|open\|close]` | The session menu |
| `session lock`, `session logout`, `session suspend`, `session hibernate`, `session reboot`, `session poweroff` | Lock now; or the menu, asking before it does that (with a look that draws its own power menu, that menu) |
| `session logout now`, `session suspend now`, `session hibernate now`, `session reboot now`, `session poweroff now` | Do it at once, without asking: for a script or a look that has asked already |
| `screenshot [region\|window\|output]` | Pick a region or a window over a frozen picture, or take the whole focused monitor now |
| `clipboard [toggle\|open\|close]`, `clipboard clear` | The clipboard history; forget it |
| `player [toggle\|open\|close]`, `player toggle\|open OUTPUT` | The full-screen player, on the monitor the pointer is on (or that one); it stays there while open |
| `widgets [toggle]`, `widgets edit`, `widgets done` | The desktop widgets' edit mode, on every monitor |
| `widgets add TYPE [OUTPUT]` | A widget (`clock`, `calendar`, `media`, `system`… chapter 6.9) on that monitor, else the one the pointer is on, at the first free place; answers its id |
| `widgets remove ID`, `widgets move ID X Y`, `widgets size ID [s\|m\|l\|xl]`, `widgets set ID KEY VALUE` | Remove a widget; move it (it lands as a drag does: on the grid, lined up with its neighbours); its next size, or the one named; an option (`widgets set clock-1 seconds on`) |
| `widgets duplicate ID`, `widgets output ID next\|*\|OUTPUT`, `widgets resize ID W H` | A copy beside it (answers its id); onto the next monitor, every monitor (`*`) or the one named; a free size in pixels, where the look sizes widgets freely (Vitrum) |
| `widgets undo`, `widgets redo`, `widgets cancel` | In the edit mode: a change back, again, or all of them back and the edit mode off |
| `widgets list`, `widgets on\|off` | Every widget as a line of JSON, with the monitor it is on now; show or hide them all (`[widgets] enabled`) |
| `night-light on\|off\|toggle` | The night light, for the moment: on until the next morning time of `[night_light]`, off until the next evening time (with `schedule = "manual"`, until `[night_light]` is edited). Answers with the state |
| `night-light status` | What the night light does: on or off and why, the temperature now (and during a fade, where it is going), each monitor's ramp |
| `NAME EVENT [NUMBER]` | Emit `EVENT` (with a number) to the scenes of that group: `bar`, `notifications`, `launcher`, `player`, or a component of `shell.toml` |
| `status` | What runs: the groups and their process ids |
| `timer start SECONDS [LABEL]`, `timer pomodoro`, `timer pause ID`, `timer stop ID`, `timer` | The session's timers (at most 8): a countdown, a pomodoro (25 minutes of work, 5 of break, 15 after the fourth round), pause or go on, stop; with no words, the list (`ID LEFT LABEL`). Each end is said as a notification; a look's bar and widgets show the same timers |
| `awake [on\|off\|toggle\|for MINUTES]` | Keep the session awake (no lock and no dark monitors when you leave the computer) until turned off, or for MINUTES; an idle inhibitor of the login manager's, listed as VictiDE's |

The socket is `$XDG_RUNTIME_DIR/victi-shell-<display>.sock` (`$VICTI_SHELL_SOCKET` names another path), one line each way. `victi-shell --help` prints the usage.

Not every scene reacts to every event; `NAME EVENT` is for the scenes you write yourself as components.

## `victi-lock`

```
victi-lock
victi-lock --daemon --idle-after 600
```

A plain `victi-lock` first asks the running daemon (the session starts one) over `$XDG_RUNTIME_DIR/victi-lock-<display>.sock` (`$VICTI_LOCK_SOCKET` names another), and exits once the daemon says `locked`. Only when no daemon answers does it lock by itself. A key binding therefore never starts a second lock program. `victi-lock --help` lists the options (`--lock-now`, `--daemon`, `--idle-after SECONDS`, `--lock-before-sleep`, `--no-lock-before-sleep`, `--pam-service NAME`, `--scene PATH`, `--config-dir DIR`).

## `victi-session` and `victi-config`

`victi-session --help` lists the launcher's options (chapter 2 uses the main ones). `victi-config check` and `victi-config defaults NAME` are in chapter 6.

## `limen debug`

limen can serve a **debug socket** with the scene as JSON, screenshots and injected input. It is for the project's tests and for bug reports. It is **off**: `victi-session` does not start it.

```
limen --backend nested --socket limen-try --debug-socket limen-dbg
limen debug limen-dbg state
limen debug limen-dbg screenshot /tmp/shot.png
```

The requests that `limen --help` lists:

| Request | What it does |
|---|---|
| `state` | The compositor's scene as JSON: outputs, windows, shell surfaces, layers, focus, motion, the session lock, and on a console the DRM backend's counters |
| `screenshot PATH` | Save the last frame of the primary output as a PNG |
| `dump DIR` | Write `DIR/state.json` and `DIR/frame.png` (the directory is created); this is what to attach to a bug report |
| `key CODE press` or `key CODE release` | Inject a key (a Linux key code) |
| `pointer X Y` | Move the pointer to a global position |
| `button CODE press` or `button CODE release` | Inject a pointer button (`BTN_LEFT` is 272) |

limen's own source (`src/debug.rs`) lists more (`screenshot-layout`, `motion`, `scroll`, headless `output-add` and friends); they are for the project's tests.

Anything that can reach the socket (it is in your runtime directory, or at the path you name) can read your screen and type for you. Turn it on only while you need it. To turn it on in a session started by `victi-session`:

```
victi-session --limen-arg --debug-socket --limen-arg limen-dbg
```

A name puts it in your runtime directory (`$XDG_RUNTIME_DIR`, which only you can enter). limen refuses a path in a directory that is not yours alone with mode 0700, such as `/tmp`. `dev/try.sh --debug` does this for a trial session.

`limen --help` describes `--debug-socket`.

## Environment variables that matter

| Variable | Read by | Meaning |
|---|---|---|
| `WAYLAND_DISPLAY` | all | The display to connect to. In a session it is limen's client socket; metator gets the window-manager socket (`...-wm`) instead, and gives its children the client socket. |
| `XDG_RUNTIME_DIR` | all | Where the sockets are. |
| `METATOR_SOCKET` | metator, `metator msg` | Path of metator's socket. |
| `METATOR_LOG` | metator | Log filter, for example `METATOR_LOG=debug`. Default `info`. |
| `METATOR_SCENES` | metator | The scene directory (the place `wm/` is in). |
| `METATOR_CLIENT_DISPLAY` | metator | The client display for programs metator starts. |
| `METATOR_STATE_FILE` | metator | A file where metator keeps the remembered window sizes and places between runs (JSON). Without it they are kept only while metator runs. |
| `RUST_LOG` | limen | Log filter, for example `RUST_LOG=info,limen=debug`. Default `info`. |
| `LIMEN_SOCKET` | limen | The client socket name. |
| `XCURSOR_THEME`, `XCURSOR_SIZE` | limen | Win over `[cursor]` of `limen.toml`. |
| `VICTI_SCENES` | metator, shell, lock | The shell's scene directory. `victi-session` sets it for every part. |
| `VICTI_CONFIG_DIR` | victi-session, victi-portal | The settings directory (`--config-dir`). |
| `VICTI_SHELL_SOCKET`, `VICTI_LOCK_SOCKET` | shell, lock | Paths of their sockets. |
| `PLEAMAR_DISPLAY` | shell, lock, scaena | The display name used to name sockets, when it is not `WAYLAND_DISPLAY`. |
| `VICTI_PORTAL_*`, `VICTI_PORTAL_LOG` | portal | Chapter 6.10. |
| `VICTI_LIMEN`, `VICTI_METATOR`, `VICTI_SHELL`, `VICTI_LOCK`, `VICTI_PORTAL`, `VICTI_SCAENA` | victi-session | The program to use for that part (the options `--limen`, ... win). |
| `VICTI_BACKEND`, `VICTI_SOCKET` | victi-session | `--backend` and `--socket`. |
| `VICTI_LOCK_IDLE_AFTER` | victi-session | `--lock-idle-after`. |
| `VICTI_DEV_ROOT` | victi-session | The directory with the repositories, for `--dev`. |

The session sets, for every part: `XDG_CURRENT_DESKTOP=victi:X-victi`, `XDG_SESSION_DESKTOP=victi`, `XDG_SESSION_TYPE=wayland`, `DESKTOP_SESSION=victi`, `VICTI_SCENES`, a `PATH` that starts with links to its own programs (`$XDG_RUNTIME_DIR/victi-session-<socket>/bin`), `MOZ_ENABLE_WAYLAND=1`, `ELECTRON_OZONE_HINT=auto`, and `QT_QPA_PLATFORMTHEME=xdgdesktopportal`. Programs that metator starts get none of metator's `METATOR_*` variables, `WAYLAND_SOCKET` or `LIMEN_WM_DISPLAY`.
