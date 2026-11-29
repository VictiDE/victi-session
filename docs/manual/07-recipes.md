# 7. Recipes

Short how-tos. Each edits a file in `~/.config/victi/` and applies live unless it says otherwise. Create the file if it is not there; start it with `version = 1`. After each edit, check the file:

```
victi-config check
```

If you have not read section 6.1, read it first: in particular, **a `[[bindings]]` list replaces the whole default list** (recipes 4 and 10 show how to work with that).

Recipes that touch monitors use connector names such as `DP-1`. Find yours:

```
metator msg state | jq '.state.outputs[] | {name, rect}'
```

The examples marked as files are checked by `victi-config check` every time this manual is checked (chapter 6.11). Whether they do what they say on your hardware is not: where the project has not tried something on a real machine, the recipe says so.

## 1. A second keyboard layout, and a key to switch

`limen.toml`:

```toml limen.toml
version = 1

[input.keyboard]
layout = "us,de"
options = "grp:alt_shift_toggle"
```

`layout` is a comma-separated list of xkb layouts, and `options` is any xkb option string: `grp:alt_shift_toggle` switches between the layouts when you press `Alt` and `Shift` together; `grp:caps_toggle` uses Caps Lock. Do not use a switch key that VictiDE already uses (`Super+Space` is the tiling switch). Variants go in `variant`, one per layout, with an empty entry for a layout without one: `variant = ",nodeadkeys"`. The new keymap reaches running programs at once.

The lock and login screens say which layout is active. The bar has no layout indicator. Multiple layouts have not been tried by the project on real hardware; the mechanism is xkb's own. `localectl set-x11-keymap` does not affect the session, only the login screen.

## 2. A 240 Hz monitor mode

`limen.toml`:

```toml limen.toml
version = 1

[[output]]
name = "HDMI-A-1"
mode = "1920x1080@240"
```

Use your connector name and your monitor's size. limen takes the mode of that size whose real refresh rate is closest to 240 (on the test machine, a 239.757 Hz mode); with no `@240` it takes the highest rate of that size. It applies live: the monitor does a mode set. It works on a console session; inside another desktop the window has the size the host gives it.

This was run on the test machine: limen on a console at 1920x1080@240, the bar reporting 240 Hz. Variable refresh rate (`vrr`) has not been tried on real hardware.

## 3. Fractional scaling

`limen.toml`:

```toml limen.toml
version = 1

[[output]]
name = "eDP-1"
scale = 1.5
```

`scale` takes 0.5 to 4.0. Programs that support fractional scale (GTK 4 and Qt 6 do) draw sharp at 1.5; the shell, the frames and the lock do. Positions, in `position` and in window rules, are in logical pixels: a 3840x2160 monitor at scale 1.5 is 2560x1440 logical pixels. The project has tested fractional scales only headless and nested.

## 4. Change the terminal

Two places: the key that opens a terminal, and the program the launcher uses for entries that run in a terminal.

The launcher, in `shell.toml`:

```toml shell.toml
version = 1

[launcher]
terminal = ["alacritty", "-e"]
```

The program and its arguments come first; the entry's own command is added after them. `foot` needs no `-e`; most other terminals do.

The key, in `metator.toml`. The default list is replaced as a whole, so start from it:

```
victi-config defaults metator > ~/.config/victi/metator.toml
```

Then change the entry with `chord = "Super+Return"`:

```toml metator.toml
[[bindings]]
chord = "Super+Return"
action = "spawn"
command = ["alacritty"]
```

(In the copied file this replaces the existing `foot` entry; two entries with one chord are an error.) The price: a file with its own `[[bindings]]` no longer gets keys that later versions add to the defaults. Built-in chords (chapter 5) are not affected.

## 5. Two monitors side by side

`limen.toml`:

```toml limen.toml
version = 1

[[output]]
name = "DP-1"
position = { x = 0, y = 0 }

[[output]]
name = "HDMI-A-1"
position = { x = 1920, y = 0 }
```

`x = 1920` is the logical width of the first monitor, so the second starts where it ends. For a first monitor of 2560 pixels at scale 1.25, use `2048`. Give a position to every monitor when you give one to any: a monitor with no position goes after the others, and that can leave a gap at the left. To line up the bottoms of a tall and a short monitor, change `y`.

`Super+Ctrl+Left` and `Super+Ctrl+Right` move focus between them; `Super+Ctrl+Shift+Left` and `Right` send a window. Several real monitors have not been tried by the project. If one stays dark, chapter 9.

## 6. Make an app always float, or open on a workspace

`metator.toml`:

```toml metator.toml
version = 1

[[rules]]
app_id = "org.gnome.Calculator"
floating = true
size = [360, 520]
position = "centre"

[[rules]]
app_id = "firefox"
workspace = 2
```

The first opens the calculator as a small floating window in the middle. The second opens Firefox on workspace 2 of the focused monitor (or on the empty one at the end, if there are fewer). `output = "DP-1"` picks the monitor.

Find the app id of a program by running it and asking:

```
metator msg state | jq '.state.windows[] | {app_id, title}'
```

Rules apply when a window opens. A rule written now does not move windows that are already open. Patterns are explained in section 6.4. A rule that opens on another workspace does not take you there; add `focus = false` if you also do not want the window to take focus.

Keeping a window **on top** or **on all workspaces** by rule is not possible yet; use `Super+Shift+T` and `Super+Shift+A` on the window.

## 7. Change the accent and the scheme

`victi.toml`:

```toml victi.toml
version = 1

[appearance]
scheme = "light"
accent = "#d9480f"
```

`accent` is `"#rrggbb"`. Both apply live to the shell, the frames, the lock, and, through the portal, to running GTK 4 and Qt 6 programs. Programs that do not ask the portal, such as many older GTK 3 programs, keep their own look.

## 8. Larger text

`victi.toml`:

```toml victi.toml
version = 1

[appearance]
font_size = 15.0
```

`font_size` is in points (6 to 96, default 11). The bar, notifications, launcher, frames' title bars, switcher and overview grow with it, and so does the portal's `font-name` for GTK and Qt programs. For the login screen, put the same in `/etc/victi/victi.toml`; its accessibility menu also has a "large text" switch.

## 9. High contrast, and less motion

`victi.toml`:

```toml victi.toml
version = 1

[appearance]
high_contrast = true
reduced_motion = true
```

`high_contrast` makes glass opaque and gives borders and text full strength, in the shell, the frames, the lock, and in limen (programs that use the glass are told). `reduced_motion` makes animations settle at once. Both are live. Combine with recipe 8 for large text.

## 10. Bind a key to a command

`spawn` runs a program directly, not through a shell. Start from the default list and add your entries at the end:

```
victi-config defaults metator > ~/.config/victi/metator.toml
cat >> ~/.config/victi/metator.toml <<'EOT'

[[bindings]]
chord = "XF86AudioRaiseVolume"
action = "spawn"
command = ["wpctl", "set-volume", "@DEFAULT_AUDIO_SINK@", "5%+"]

[[bindings]]
chord = "Super+E"
action = "spawn"
command = ["sh", "-c", "grim - | wl-copy"]
EOT
victi-config check
```

The two entries on their own, as a file:

```toml metator.toml
[[bindings]]
chord = "XF86AudioRaiseVolume"
action = "spawn"
command = ["wpctl", "set-volume", "@DEFAULT_AUDIO_SINK@", "5%+"]

[[bindings]]
chord = "Super+E"
action = "spawn"
command = ["sh", "-c", "grim - | wl-copy"]
```

`wpctl` (PipeWire's), `grim` and `wl-copy` are separate programs; the commands are examples and have not been run on VictiDE. Use `["sh", "-c", "..."]` when you need pipes or variables. Programs started this way get the session's `PATH` and its normal Wayland socket. A chord bound twice in the file is an error. A chord of the file that is also a built-in chord of chapter 5 wins over the built-in one. Look at the table in chapter 5 before you choose.

To run an action of metator that has no name in the file (a layout, snapping), bind a command that calls `metator msg`:

```toml metator.toml
[[bindings]]
chord = "Super+Alt+G"
action = "spawn"
command = ["metator", "msg", "action", "set-layout", "grid"]
```

## 11. Turn off the frame of one app, or of all

One app: `metator.toml`:

```toml metator.toml
version = 1

[[frames.rules]]
app_id = "mpv"
frame = false
```

`frame = false` removes metator's frame from windows that match. A tiled window then has no focus border either.

No frames at all, and no title bars on tiled windows:

```toml metator.toml
version = 1

[frames]
enabled = false
```

Programs that draw their own title bars keep them. If you only want tiled windows to have a title bar, `tiled = "title"`; to have no border, `tiled = "none"`.

## 12. Change the auto-lock time

`shell.toml`:

```toml shell.toml
version = 1

[lock]
idle_after = 900
```

Seconds without input before the screen locks (0 to 86400); `0` means never. The lock program reads it again before each wait, so the change applies without restarting anything. `Super+L` and lock-before-sleep still work with `0`. The two other keys of `[lock]`, `pam_service` and `lock_before_sleep`, are read when `victi-lock` starts: restart the session, or `pkill victi-lock` (the launcher starts it again), for a change to apply.

Nothing blanks or turns off the monitors, or suspends the machine, when it is idle.

## 13. Start with do not disturb

`shell.toml`:

```toml shell.toml
version = 1

[notifications]
do_not_disturb = true
timeout_ms = 8000
position = "bottom-right"
```

The switch in the notification centre, or `victi-shell msg notifications dnd toggle`, changes it for the running session only.

## 14. The bar at the bottom, with seconds

`shell.toml`:

```toml shell.toml
version = 1

[bar]
position = "bottom"

[bar.clock]
format = "%H:%M:%S"
show_date = true
```

`format` is a strftime string (`%a %d %b %H:%M` gives "Sat 29 Nov 14:05"). Seconds make the clock redraw every second. To change which modules are shown and where, set all three `modules_` lists (a module may appear once across all of them):

```toml shell.toml
version = 1

[bar]
modules_left = ["workspaces", "title"]
modules_center = []
modules_right = ["tray", "volume", "network", "battery", "clock"]
```
