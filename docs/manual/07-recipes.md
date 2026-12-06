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

**Key bindings follow the first layout.** A binding stays on the same physical key whichever layout is active: `Super+Shift+S` is on the `S` key of the first layout (here `us`) also while `de` is active, and `Super+period` is on the key that types a full stop in `us`. A key that only a later layout has (a letter of a Cyrillic layout, say) is bound on the key where that layout has it. A keymap with only one non-Latin layout uses US key positions. So put the layout your bindings are written for first.

The lock and login screens say which layout is active, and so does the on-screen display when you switch (not Caps Lock or Num Lock: chapter 4). While there is more than one layout, the bar shows the active one, and a click switches to the next. For a key of your own, give `metator.toml` a binding with the `switch-layout` action (no key has it by default; `keyboard_layout` is `"next"` or a number from 0), or bind the xkb option as above. A binding list of your own replaces the default keys (chapter 5), so copy the default list first. From a terminal or a script: `metator msg action switch-layout next`. Multiple layouts have not been tried by the project on real hardware; the mechanism is xkb's own.

Without a `layout` in `limen.toml`, limen takes the system's keyboard layouts from the files systemd-localed keeps (`/etc/X11/xorg.conf.d/00-keyboard.conf`, else the `XKB*` lines of `/etc/vconsole.conf`, which `localectl set-x11-keymap` writes), and `us` when there are none. A `layout` in the file wins over them.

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

The Settings app's Default apps page chooses the terminal for `Super+Return` and for the launcher's and dock's entries that run in a terminal (chapter 4, "Default applications"). By hand, the same is the first line of `~/.config/xdg-terminals.list`, a desktop entry's name:

```
kitty.desktop
```

`victi-shell terminal` opens it, so a new choice counts at the next terminal. To run something else than the default terminal, there are two places: the key that opens a terminal, and the program the launcher uses for entries that run in a terminal.

The launcher, in `shell.toml` (empty, the default, means the default terminal):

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

(In the copied file this replaces the existing `victi-shell terminal` entry; two entries with one chord are an error.) The price: a file with its own `[[bindings]]` no longer gets keys that later versions add to the defaults, and a key a newer version adds is not there until you copy it in.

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

`x = 1920` is the logical width of the first monitor, so the second starts where it ends. For a first monitor of 2560 pixels at scale 1.25, use `2048`. Give a position to every monitor when you give one to any: a monitor with no position goes into the leftmost free place, which is not always the one you want. To line up the bottoms of a tall and a short monitor, change `y`.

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

To keep a window **on top** or **on all workspaces**, add `always_on_top = true` or `all_workspaces = true` to the rule. For a window that is already open, use `Super+Shift+T` and `Super+Shift+A`.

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

`spawn` runs a program directly, not through a shell. Start from the default list and add your entries at the end (the chord of each must be one the default list does not use; chapter 5 lists them):

```
victi-config defaults metator > ~/.config/victi/metator.toml
cat >> ~/.config/victi/metator.toml <<'EOT'

[[bindings]]
chord = "XF86AudioPlay"
action = "spawn"
command = ["playerctl", "play-pause"]

[[bindings]]
chord = "Super+E"
action = "spawn"
command = ["sh", "-c", "notify-send \"$(date)\""]
EOT
victi-config check
```

The two entries on their own, as a file:

```toml metator.toml
[[bindings]]
chord = "XF86AudioPlay"
action = "spawn"
command = ["playerctl", "play-pause"]

[[bindings]]
chord = "Super+E"
action = "spawn"
command = ["sh", "-c", "notify-send \"$(date)\""]
```

`playerctl` is a separate program; the commands are examples and have not been run on VictiDE. A `playerctl` binding like the first works at the lock screen too (its `allow_when_locked` is on by default, chapter 5); the second would need `allow_when_locked = true` written, and then anyone at the locked computer could run it. Use `["sh", "-c", "..."]` when you need pipes or variables. Programs started this way get the session's `PATH` and its normal Wayland socket. A chord bound twice in the file is an error, and that includes a default chord you copied: if you want `Super+E` for something else, delete the default entry of that chord first (there is none for `Super+E`). The volume, backlight, screenshot and clipboard keys are in the default list already (chapter 5).

Every action of chapter 6.3 can be bound, with its arguments. A key for tiling mode with the grid layout:

```toml metator.toml
[[bindings]]
chord = "Super+Alt+G"
action = "set-layout"
layout = "grid"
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

## 15. A wallpaper

`shell.toml`:

```toml shell.toml
version = 1

[wallpaper]
mode = "picture"
path = "~/Pictures/wall.jpg"
fit = "cover"
```

`fit` is `cover` (the whole monitor, the picture cut to its shape), `contain`, `center` or `tile`. A picture that is missing or cannot be read is reported in the shell's log when it is shown; `victi-config check` only checks the key. With `mode = "color"` and `color = "#1e2127"` you get a plain colour; with `mode = "generated"`, the shell's own soft gradient in the accent's family; with no `[wallpaper]` at all (or `mode = "default"`), VictiDE's own picture, Tide. The other two pictures that come with VictiDE are `path = "/usr/share/victi/wallpapers/victi-blinds.png"` and `victi-light.png` (with `mode = "picture"`; under another prefix, its `share/victi/wallpapers/`). One monitor can have its own choice:

```toml shell.toml
[wallpaper]
mode = "picture"
path = "~/Pictures/wall.jpg"

[wallpaper.outputs.DP-2]
mode = "color"
color = "#101418"
```

`span = true` lays one picture across all monitors that have no choice of their own. For a quick try from a terminal: `victi-shell msg wallpaper set ~/Pictures/wall.jpg` (and `victi-shell msg wallpaper reset` to go back to the file; `msg wallpaper default` is Tide, `msg wallpaper generated` the gradient).

## 16. Tiling mode, another cycle, and a named workspace

`metator.toml`:

```toml metator.toml
version = 1
mode = "tiling"

[layout]
default = "master-stack"
cycle = ["master-stack", "grid", "monocle"]

[layout.master_stack]
ratio = 0.6
masters = 1
orientation = "left"

[[workspaces]]
name = "chat"
layout = "monocle"
```

The session starts in tiling mode (write `mode = "tiling"` with a tiling layout in `[layout] default`: a file that says tiling and no layout, or `"columns"`, is one from before 0.3 and means scrolling). New workspaces get `master-stack`; `Super+Shift+Space` goes through the three layouts of `cycle`, in tiling mode. The workspace `chat` is made at the top of the first monitor and stays when it is empty. Show it with a binding of `focus-workspace` with `workspace = "chat"` (recipe 10 shows how to add one), or from a terminal:

```
metator msg action focus-workspace chat
```

Workspaces that exist when you save the file keep the layout they have.

## 17. A warmer screen at night

`shell.toml`:

```toml shell.toml
version = 1

[night_light]
enabled = true
temperature = 3400
from = "22:30"
to = "06:30"
transition = 30
```

From 22:30 the screen fades to 3400 K over half an hour, and from 06:30 back. The Displays page of the Settings app has the same settings. To keep it on all the time while it is enabled, `schedule = "manual"`. For a moment, without editing the file (until the next scheduled change):

```
victi-shell msg night-light toggle
victi-shell msg night-light status
```

There is no sunset schedule. Not tried on a real monitor yet (chapter 4, "The night light").

## 18. Window animations of your own

limen can draw a window opening, closing and changing size through a shader you write: a short WGSL function that gets the window's picture and how far the animation has come, and returns the colour of each pixel. Without one, windows appear, go and change size as they always have.

limen's sources ship four to start from, in `examples/shaders/`: `fade-scale.wgsl` (fade in and grow, fade out and shrink), `glass-melt.wgsl` (the window dissolves into frosted glass), `wipe.wgsl` (uncovered from left to right) and `crossfade.wgsl` (a resize as a crossfade). Copy them to `~/.config/victi/shaders/`, then in `limen.toml`:

```toml limen.toml
version = 1

[motion.shaders]
open = "shaders/fade-scale.wgsl"
close = "shaders/fade-scale.wgsl"
resize = "shaders/crossfade.wgsl"
open_duration = 250
close_duration = 200
open_curve = "ease-out"
```

Paths are relative to `~/.config/victi/`. The Appearance page of the Settings app has the same keys under "Animation shaders".

A shader of your own: one function per animation, named `open_color`, `close_color` or `resize_color`, each `(coords: vec2<f32>, anim: WindowAnim) -> vec4<f32>`. This one fades a window in:

```wgsl
fn open_color(coords: vec2<f32>, anim: WindowAnim) -> vec4<f32> {
    return window_picture(coords) * anim.progress;
}
```

- `coords` is where the pixel is in the window: (0, 0) its top-left corner, (1, 1) its bottom-right. The function also runs a little around the window (its frame, its shadow, a margin), where `coords` goes below 0 and past 1.
- `window_picture(coords)` is the window there, as it would be drawn: content, frame and glass in one picture. For a resize, `window_picture` is the new picture and `window_prev_picture` the old one, both stretched to the window's size as it moves.
- `anim.progress` runs from 0 to 1 (for a close too: 0 is the whole window, 1 gone); `anim.progress_raw` is the same before clamping (it passes 1 on a curve that overshoots); `anim.time` is seconds since the start; `anim.seed` a random number per animation; `anim.size`, `anim.size_from` and `anim.size_to` sizes in logical pixels; `anim.scale` the display's scale.
- Colours are linear light with premultiplied alpha: multiplying by a number fades, and a colour's channels must not exceed its alpha unless you mean light.

The whole interface is in limen's `docs/animation-shaders.md`.

**When it goes wrong.** A shader that does not compile is never used: windows open and close as without it, limen's log says once what is wrong, with the file, line and column (`[motion.shaders] open: shaders/open.wgsl:12:5: ...`; where the log is: chapter 9), and the Appearance page of the Settings app shows the same message under "Animation shaders". Fix the file and save: limen reads it again for the next window that opens (or closes, or resizes). A shader that compiles but loops for ever hangs the graphics card like any shader would; that is the shader's to fix.

**Off.** Reduced motion (recipe 9) and `[motion] enabled = false` turn the shaders off too: no animation, and no picture of a closing window is kept.

Tried in the project's tests on a software renderer; not yet looked at on a real graphics card.

## 19. Run a shell written for pleamar (Vitreus)

Shells written for upstream pleamar, such as [Vitreus](https://github.com/natepayn3/Vitreus), call the program `pleamar`, use pleamar's folders and sockets, and ask Hyprland things through `hyprctl`. VictiDE can run such a shell **unmodified** in scaena's *pleamar compatibility mode*; what that mode changes and what it never changes is scaena's `victi/compat.md`. This is a trial, not a supported session yet: the "Look" mechanism that would offer such a shell at login is not built.

Two programs make it work, and neither is on your PATH: the folder `/usr/lib/victi/compat/bin` holds `pleamar` (scaena under upstream's name) and `hyprctl` (`victi-hypr`, which answers Hyprland's questions from metator). Only the shell's own processes get that folder first on their PATH, so a Hyprland installed beside VictiDE is never confused. From a terminal inside a VictiDE session:

```
eval "$(scaena compat-env)"
victi-hypr serve &
pleamar --scene ~/.config/pleamar/shells/vitreus/vitreus.plm
```

`scaena compat-env` prints the PATH and the `HYPRLAND_INSTANCE_SIGNATURE` the shell needs; `victi-hypr serve` answers on Hyprland's two sockets for that instance (the shell's event listener, and scaena's own workspace and window services, read them). A shell started with `pleamar --autostart` reads `~/.config/pleamar/autostart`, as upstream does. Do not run a third-party shell's installer: it installs packages and rewrites compositor configuration that VictiDE does not use.

What stays VictiDE's:

- **The lock.** Only victi-lock locks the session. A shell's own lock screen is refused with one line (`lock refused: …`), and its "lock" button reports that it could not lock. Bind your lock key to `loginctl lock-session` (recipe 10) or keep VictiDE's default.
- **Passwords for administrator actions.** A shell's polkit dialog cannot read its own password field (scaena never gives a secret field's text away), so keep VictiDE's polkit dialog: leave victi-shell running for it.
- **The glass.** A shell's own glass falls back to what limen draws (see scaena's `victi/materials.md`).

What does not work yet includes the pointer position, moving a window to another workspace without following it, room for a frame on several sides of the screen, monitor scale and modes, and more. `hyprctl` says `not yet: …` for each and fails, which a shell written for several desktops is ready for.

## 20. Ten fixed workspaces, and another shell's bar

Shells and bars written for Hyprland (pleamar shells such as Vitreus) count on ten workspaces numbered 1 to 10 that are always there. In `metator.toml`:

```toml metator.toml
version = 1

[fixed_workspaces]
count = 10
```

`Super+1` to `Super+9` then show workspaces 1 to 9 wherever they are; with two monitors, the second one starts on workspace 2. The Settings app has it on the Windows page, under Workspaces ("Fixed workspaces").

A bar of another project works without metator's socket: limen serves the standard protocols for workspaces (`ext-workspace-v1`), for the windows (`wlr-foreign-toplevel-management`, which taskbars use to show, minimize and close windows) and for monitors (`wlr-output-management`), to programs that are not sandboxed. waybar's `ext/workspaces` and `wlr/taskbar` modules, `lswt`, `wlrctl` and scaena's `workspaces` and `window` services read them; a click on a workspace or a window does what the keys do. A dynamic workspace's empty one at the end is hidden in such bars until you go to it.

Room for a frame drawn round the screen (a shell that draws its own border into the wallpaper) without a panel on each edge: `[layout.struts]` in `metator.toml` keeps windows that far from each edge, on every monitor:

```toml metator.toml
version = 1

[layout.struts]
left = 12
top = 0
right = 12
bottom = 12
```

A shell can ask for the same while it runs (`set-struts`, metator's docs/ipc.md), and the room goes away with the shell. It can also give window frames its own colours (`set-palette`, or `[theme.palette]` in `victi.toml`, chapter 6).

Tried in the project's tests against headless limen; not yet with waybar, which is not on the test machine.


## 21. Effects over windows: rounded corners, shadows, blur, dim

limen can draw every window with rounded corners, a shadow, blur behind it where the window is translucent, lighter and dimmed while another window has the focus, and through a window shader of your own. metator decides who gets what; everything is off until you turn it on. In `metator.toml`:

```toml metator.toml
version = 1

[effects]
corner_radius = 10
shadow = true
inactive_opacity = 0.92
inactive_dim = 0.15
blur = 12

[[rules]]
app_id = "foot"
blur = 20
tint = { amount = 0.1 }

[[rules]]
app_id = "mpv"
corner = 0
shadow = false
```

Colours you do not set follow the palette (`[theme.palette]` in `victi.toml`): the dim and the blur's tint are its surface colour, a tint without a colour its accent. A full-screen window (a game, a film) gets none unless `fullscreen = true`, so it is shown exactly as the program draws it. X11 tooltips and menus get none unless a rule says `override_redirect = true`. Corners are only drawn: a click in a cut-off corner still reaches the window. Blur shows only where the window is translucent (a terminal with a transparent background, for example).

The Settings app has the main keys on the Windows page, under "Effects", and the rule editor has a window's own.

One window, for now: `metator msg window-effect` sets an effect on the focused window (or `--window ID`, an id from `metator msg state`) until you take it back; it lasts across a restart of metator, not across a new session.

```
metator msg window-effect blur 16
metator msg window-effect corner default
metator msg window-effect reset
```

**A window shader.** `shader = "~/.config/victi/shaders/look.wgsl"` in `[effects]` (or in a rule) draws windows through a WGSL function `fn window_effect(coords: vec2<f32>, w: WindowEffect) -> vec4<f32>` that reads the window with `window_picture(coords)` (`w.size`, `w.time`, `w.scale`; the same limits as glass shaders). Set `shader_animated = true` only if it uses `w.time`: then frames keep coming while a window using it is shown. A shader limen refuses, or one that takes more than 6 ms of a frame, is switched off, with a notification that says why; fix the file and save `metator.toml` to try it again. The interface is in limen's `docs/window-effects.md`.

**What it costs.** Corners, shadows, dim and colour cost a little drawing per window and no memory; blur needs the glass ladder of the monitor (as the bar's glass does); a window shader two more full-screen images while it is shown. At rest, none of it draws anything. Tried in the project's tests on a software renderer; not yet looked at on a real graphics card.
