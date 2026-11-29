# 6. Settings reference

VictiDE is configured with four TOML files in `~/.config/victi/` (`$XDG_CONFIG_HOME/victi/`). You need none of them: every key has a default, and the defaults make a usable session.

| File | Read by | What is in it |
|---|---|---|
| `victi.toml` | every part | Appearance shared by all: light or dark, accent colour, font, font size, reduced motion, high contrast. |
| `metator.toml` | metator | Key bindings, pointer bindings, window rules, window frames, focus, the columns' sizes, the starting mode. |
| `limen.toml` | limen | Keyboard layouts, mouse and touchpad, monitors (mode, scale, position, rotation, VRR), cursor, motion, GPU, X11. |
| `shell.toml` | victi-shell, victi-lock | The bar, notifications, the launcher, the lock, extra scenes. |

A fifth file, `portal.toml`, belongs to victi-portal and is not part of this schema (section 6.10).

The key tables in sections 6.6 to 6.9 are **generated** from victi-config's source and default files (section 6.11). The text around them is written by hand.

## 6.1 How the files are read

- **A missing file means defaults.** So does a missing key: a file only needs the keys you change.
- **Start the file with `version = 1`.** It is optional, but a file with another number is an error.
- **Lists of tables replace, they do not merge.** If you write one `[[bindings]]` entry, the whole default list of bindings is gone, and only yours exist (the built-in chords of chapter 5 stay). The same for `[[pointer_bindings]]`. In `shell.toml`, each of the three `modules_` lists replaces its own default.
- **An unknown key, a misspelt value or an out-of-range number is an error** that names the file, line and column. The **whole file** is then refused: nothing in it applies.
  - At start, a refused file means the defaults for that file.
  - While running, the last good settings stay in force, and the error goes to the part's log (the session's standard error; chapter 9). **No message appears on screen.**
- **Changes apply live.** The parts watch the directory (so a save by "write a new file and rename it" is seen), wait 100 ms for the editor to finish, then re-read. The "Applies" column of each table says where a key is different.
- **Check before you rely on it:**

```
victi-config check
victi-config check ~/.config/victi/metator.toml ~/.config/victi/limen.toml
```

Without arguments, `check` reads the four files in `~/.config/victi/`. A file that does not exist counts as fine (`ok`). The exit code is 0 when all files are valid, 1 when one is not, and 2 for a usage error. It decides which schema to use from the file name: a name that contains `metator`, `limen`, `shell` or `victi` (checked in that order), so `metator-test.toml` is checked as `metator.toml`.

What `check` does **not** find:

- a regular expression that does not compile (metator compiles them; section 6.4);
- a `scene` path of a component, or a PAM service that is not installed;
- a connector name that does not exist, or a workspace number that is not there;
- anything in `portal.toml`.

To see the default file, with its comments:

```
victi-config defaults metator
victi-config defaults limen
victi-config defaults shell
victi-config defaults victi
```

Each prints the same text as the file in `share/victi/defaults/`. A good way to begin is to redirect one into a file in `~/.config/victi/` and delete what you do not change:

```
mkdir -p ~/.config/victi
victi-config defaults metator > ~/.config/victi/metator.toml
```

## 6.2 Key names

A key chord is written `Super+Shift+Return`: modifiers, then one key, joined with `+`, no spaces needed (spaces round names are allowed). Case does not matter.

- **Modifiers:** `Super`, `Ctrl`, `Alt`, `Shift`. Each at most once.
- **Keys:** a letter (`a` to `z`), a digit (`0` to `9`), `F1` to `F24`, or one of these names:

| Group | Names |
|---|---|
| Editing and moving | `Return`, `Escape`, `Tab`, `Space`, `BackSpace`, `Delete`, `Insert`, `Home`, `End`, `Page_Up`, `Page_Down`, `Left`, `Right`, `Up`, `Down`, `Print` |
| Punctuation | `comma`, `period`, `minus`, `equal`, `plus`, `slash`, `backslash`, `semicolon`, `apostrophe`, `grave`, `bracketleft`, `bracketright` |
| Media and brightness | `XF86AudioRaiseVolume`, `XF86AudioLowerVolume`, `XF86AudioMute`, `XF86AudioPlay`, `XF86AudioNext`, `XF86AudioPrev`, `XF86MonBrightnessUp`, `XF86MonBrightnessDown` |

Other xkb key names are not accepted. For a key that is not in the list, ask for it to be added. Pointer chords use `MouseLeft`, `MouseRight`, `MouseMiddle`, `MouseBack` and `MouseForward` in place of a key (section 6.7).

## 6.3 Actions

`action` in `[[bindings]]` is one of these 29 names. Two take an argument as further keys of the same entry; an argument on any other action is an error.

| Action | Argument | What it does |
|---|---|---|
| `close-window` | | Close the focused window. |
| `focus-left`, `focus-right`, `focus-up`, `focus-down` | | Move focus. |
| `move-column-left`, `move-column-right` | | Move the focused column (list layouts: the window). |
| `toggle-mode` | | Tiling or stacking. |
| `toggle-floating` | | Float or tile the focused window. |
| `switch-workspace-up`, `switch-workspace-down` | | Show the workspace above or below. |
| `consume-into-column-left`, `consume-into-column-right` | | Columns: put the window into the neighbouring column. |
| `expel-from-column` | | Columns: take the window out into its own column. |
| `grow-column`, `shrink-column` | | Make the column (or master area, or split) bigger or smaller by 0.1. |
| `move-window-to-workspace-up`, `move-window-to-workspace-down` | | Send the window to the workspace above or below. |
| `focus-output-left`, `focus-output-right` | | Focus the monitor on that side. |
| `toggle-maximize` | | Maximize or restore. |
| `toggle-fullscreen` | | Fullscreen or restore. |
| `move-window-to-output-left`, `move-window-to-output-right` | | Send the window to the monitor on that side. |
| `switcher-next`, `switcher-previous` | | The window switcher; the chord's modifiers held keep it open. |
| `toggle-overview` | | The overview. |
| `focus-workspace` | `workspace = N` (required, from 1) | Show workspace N of the focused monitor. |
| `spawn` | `command = ["program", "arg", ...]` (required) | Run a program. It is started directly, not through a shell, with `WAYLAND_DISPLAY` set to the normal client socket; the `PATH` is the session's, with `victi-shell` and `victi-lock` first. |

metator has more actions (layouts, snapping, the scratchpad, ...). They cannot be bound in a file yet; chapter 5 lists their built-in keys and chapter 8 shows how to run them from a script.

## 6.4 Patterns and rules

### Patterns

`app_id` and `title` of a rule take a **pattern**, which is one of two kinds:

| Written as | Kind | Meaning |
|---|---|---|
| `"foot"`, `"org.gnome.*"`, `"?dit"` | **glob** | `*` matches any run of characters, `?` any one character, everything else itself. It must match the **whole** value. |
| `"/Preferences$/"`, `"/^Calc/"` | **regular expression** | Between slashes. It matches **anywhere** in the value, unless you anchor it with `^` and `$`. |

A value is a regular expression only if it starts and ends with a slash. `"/"` and `"/usr/bin"` are globs. `"//"` (empty) is refused, and so is an expression that ends in a lone backslash.

Regular expressions use the Rust `regex` syntax, which metator compiles when it reads the file. Two things to know:

- metator is built without the Unicode case and property tables. `(?i)` alone is therefore **refused**; write `(?i-u)` for ASCII case-insensitive matching (for example `"/(?i-u)^firefox/"`). `\p{L}` is refused; `\w`, `\d` and `[[:alpha:]]` work.
- A pattern that victi-config accepts and metator then cannot compile makes metator refuse the **whole `metator.toml`**: at start it uses the default configuration, on a reload it keeps the last good one, and the error is in its log (`rules[N]: invalid regular expression ...`). `victi-config check` does not see this. Test a new rule by looking at the log, or by checking that it did what you meant.

Find the values to match on a running window:

```
metator msg state | jq '.state.windows[] | {app_id, title}'
```

(`jq` is a separate program. Without it, `metator msg state` prints the same JSON on one line.)

### Window rules

`[[rules]]` entries decide what happens to a window **when it opens**, using the app id and title it has then:

- An entry needs `app_id` or `title`. To match every window, write `app_id = "*"`.
- When both are given, **both** must match.
- **Every matching rule applies, in the order written,** and a later one overrides what an earlier one set. Keys a rule does not mention leave the window alone.
- Rules apply **once**, at open. A rule you add does not move windows that are already open; a window whose title changes later (a browser tab) is not matched again.
- A dialog (a window with a parent) opens on its parent's workspace, whatever a rule says.

The rule keys are in section 6.7. `layout`, `always_on_top`, `all_workspaces` and `snap` exist in metator but are not read from the file yet.

### Frame rules

`[[frames.rules]]` match the same way and say only whether a matching window gets a frame (`frame = true` or `false`). Every matching rule applies in order and the last one decides.

## 6.5 Outputs (monitors)

`[[output]]` entries in `limen.toml` configure monitors. There are none by default: each monitor takes its preferred mode, scale 1, and a place to the right of the others.

- **Selecting.** An entry names `name` (the connector: `DP-1`, `HDMI-A-1`, `eDP-1`), or `make`, `model` and `serial` (the monitor's EDID), or a mix. **Every key you give must match.** The first entry in the file that matches a monitor is used. At least one selector is required, and two entries may not select the same way.
- **Finding the names.** With the session running: `metator msg state | jq '.state.outputs[] | {name, rect}'`. Or `wlr-randr`, if you have it.
- **What you can set:** `mode`, `scale`, `position`, `transform`, `vrr`, `enabled`. All apply live. A command-line flag wins over the file: `--drm-mode` pins every monitor's mode, `--scale` pins the scale of headless outputs.
- **`mode`**: `"2560x1440@144"`, or `"2560x1440"` to let limen take the best rate of that size. With a rate, limen takes the mode whose true rate (from its timings) is closest, so `@240` finds a 239.757 Hz mode. If the monitor has no mode of that size, limen uses its default mode (the preferred one, at its highest rate) and logs a warning, `no mode WxH on this connector`. Interlaced modes are avoided when there is a progressive one.
- **`scale`**: 0.5 to 4.0. Fractions are allowed (`1.25`, `1.5`). Programs get the fractional scale through `wp-fractional-scale`, so text stays sharp in programs that support it.
- **`position`**: `{ x = 1920, y = 0 }`, in logical pixels, of the monitor's top-left corner in the shared space. Without it, the monitor goes after the others, left to right. An unpositioned monitor goes after positioned ones even if that leaves a gap at the left; give positions to all of them when you give any (recipe 5).
- **`transform`**: `"normal"`, `"90"`, `"180"`, `"270"`, `"flipped"`, `"flipped-90"`, `"flipped-180"`, `"flipped-270"`. It is a string: `transform = 90` is an error.
- **`vrr`**: `"off"`, `"on"`, `"fullscreen"`. On a console only; `"fullscreen"` is treated as `"off"` for now. Never run on real hardware by the project.
- **`enabled = false`** turns the monitor off.

## 6.6 `victi.toml`: appearance

Read by every part. The login screen reads the system's copy, `/etc/victi/victi.toml`.

```toml victi.toml
version = 1

[appearance]
scheme = "light"
accent = "#e5483c"
font_size = 14.0
```

<!-- BEGIN GENERATED: settings victi.toml -->

*Generated by `docs/manual/tools/gen-settings.py` from `victi-config/defaults/victi.toml` and `src/schema/` (victi-config 9a3ef9a). The default column is read from the default file; type, allowed values and "applies" were written by hand from the schema and the parts' code (`tools/settings-meta.toml`).*

#### Top of the file

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `version` | integer | `1` | 1 (any other number is an error) | - | The schema version. Write `version = 1` at the top of every file. |

#### `[appearance]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `scheme` | string | `"dark"` | "light" or "dark" | yes | Light or dark for the shell, the frames, the lock and, through the Settings portal, GTK 4 and Qt programs. |
| `accent` | string | `"#5b8def"` | "#rrggbb": a hash and six hexadecimal digits | yes | The accent colour: focus rings, the focused window's frame, selections. Also given to programs through the portal. |
| `font` | string | `"Inter"` | a font family name | yes | The interface font of the shell, frames and lock, and what programs are told through the portal. VictiDE does not install it. |
| `font_size` | number | `11.0` | 6 to 96, in points | yes | The base text size. Bars, cards, frames and the switcher grow with it. |
| `reduced_motion` | boolean | `false` | true or false | yes | Animations settle at once: in the shell, the frames, the overview and (since limen ecb75fc) the compositor's own motion. |
| `high_contrast` | boolean | `false` | true or false | yes | Glass becomes opaque fills, borders and text get full strength. limen follows it too, and so does the portal's `contrast`. |

<!-- END GENERATED: settings victi.toml -->

How the parts use it:

- **Shell, frames, switcher, overview, lock**: the whole palette follows `scheme` and `accent`; `font` and `font_size` set the text; sizes of title bars, bar items and cards grow with `font_size / 11`.
- **Reduced motion** and **high contrast** are the project's two accessibility switches, and they win over other settings. With `reduced_motion`, springs settle at once in the shell, the frames and the overview, and limen's own motion becomes a cut whatever `[motion] enabled` says. With `high_contrast`, glass becomes opaque fills (limen draws every glass region as one opaque `#202020` plate and tells programs), borders and text get full strength, and the backdrops of the lock and login screens go black or white.
- **Portal**: GTK 4 (libadwaita) and Qt 6 programs follow `scheme`, `accent`, `high_contrast`, `reduced_motion`, `font` and `font_size` through the Settings portal, live. Qt programs need `QT_QPA_PLATFORMTHEME=xdgdesktopportal`, which the session sets unless you set a Qt theme of your own.

## 6.7 `metator.toml`: the window manager

```toml metator.toml
version = 1
mode = "tiling"

[columns]
default_width = 0.5
gap = 8.0
outer_gap = 8.0

[focus]
follows_mouse = false
on_activation = "smart"

[frames]
tiled = "border"
buttons = ":minimize,maximize,close"

[[bindings]]
chord = "Super+Return"
action = "spawn"
command = ["foot"]

[[rules]]
app_id = "org.gnome.Calculator"
floating = true
size = [360, 520]
position = "centre"
```

(That is an example, not the default: the default has no `[[rules]]` and many `[[bindings]]`. A file with that one `[[bindings]]` entry would leave you with only one binding of your own, plus the built-in chords.)

<!-- BEGIN GENERATED: settings metator.toml -->

*Generated by `docs/manual/tools/gen-settings.py` from `victi-config/defaults/metator.toml` and `src/schema/` (victi-config 9a3ef9a). The default column is read from the default file; type, allowed values and "applies" were written by hand from the schema and the parts' code (`tools/settings-meta.toml`).*

#### Top of the file

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `version` | integer | `1` | 1 | - | The schema version. |
| `mode` | string | `"tiling"` | "tiling" or "stacking" | at start | The mode the session starts in. A running session keeps its own mode when you edit this; switch with `toggle-mode` (Super+Space). |

#### `[columns]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `default_width` | number | `0.5` | 0.1 to 1.0 | yes | Width of a new column, as a fraction of the usable width. A column you resized keeps its width. |
| `gap` | number | `8.0` | 0 to 512, logical pixels | yes | Space between columns and between windows in a column. All layouts use it, not only columns. |
| `outer_gap` | number | `8.0` | 0 to 512, logical pixels | yes | Space between the layout and the edge of the usable area. |

#### `[[bindings]]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `chord` | string | the list in chapter 5 | modifiers (`Super`, `Ctrl`, `Alt`, `Shift`, each at most once) and one key, joined with `+`; case does not matter | yes | The keys. A chord may be bound once. The key is a letter or digit, `F1` to `F24`, or a name from the list in section 6.2. |
| `action` | string | - | one of the 29 names in section 6.3 | yes | What the chord does. Required. |
| `command` | list of strings | - | non-empty; the first word is not empty. Only with `action = "spawn"` | yes | The program and its arguments. Not run through a shell. |
| `workspace` | integer | - | 1 or more. Only with `action = "focus-workspace"`, and then required | yes | The workspace to show, counting from 1. |

#### `[focus]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `follows_mouse` | boolean | `false` | true or false | yes | Focus the window under the pointer, without raising it. Known limit: metator does not switch pointer tracking on yet, so focus follows only when something else makes metator update (chapter 9). |
| `on_activation` | string | `"smart"` | "focus", "smart" or "urgent" | yes | What a window asking for attention gets. `focus`: always focus it and show its workspace. `smart`: focus it if it is on the shown workspace of the focused output, otherwise mark it urgent. `urgent`: only mark it. |

#### `[[pointer_bindings]]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `chord` | string | `Super+MouseLeft`, `Super+MouseRight` | modifiers as for keys, then one of `MouseLeft`, `MouseRight`, `MouseMiddle`, `MouseBack`, `MouseForward`. No modifier is allowed | yes | Hold the button and drag. A chord may be bound once. |
| `action` | string | - | "move-window" or "resize-window" | yes | Required. The defaults are `move-window` on the left button and `resize-window` on the right one. |

#### `[[rules]]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `app_id` | pattern | - | a glob or `/regex/` (section 6.4). At least one of `app_id` and `title` is required | yes, for windows that open afterwards | Matched against the window's app id (`foot`, `org.gnome.Calculator`). `metator msg state` shows app ids. |
| `title` | pattern | - | a glob or `/regex/` | yes, for windows that open afterwards | Matched against the title the window has when it opens. |
| `floating` | boolean | unset | true or false | yes, for windows that open afterwards | Open as a floating window above the layout. |
| `size` | list of two integers | unset | `[width, height]`, each at least 1, logical pixels | yes, for windows that open afterwards | The size of the free geometry: used while the window floats or in stacking mode. |
| `position` | string or list of two integers | unset | "centre" (or "center"), or `[x, y]` from the top-left corner of the usable area | yes, for windows that open afterwards | Where the free geometry sits. |
| `workspace` | integer | unset | 1 or more | yes, for windows that open afterwards | The workspace on the output, counting from 1. Past the last one, the empty workspace at the end. |
| `output` | string | unset | not empty; a connector name such as "DP-1" | yes, for windows that open afterwards | The output, by connector name. If no output has that name the rule's `workspace` (if any) applies on the focused output, and without a `workspace` the window opens where it would have. A dialog opens on its parent's workspace whatever the rules say. |
| `column_width` | number | unset | 0.1 to 1.0 | yes, for windows that open afterwards | Width of the window's column, as a fraction of the usable width. |
| `fullscreen` | boolean | unset | true or false | yes, for windows that open afterwards | Open fullscreen. |
| `maximized` | boolean | unset | true or false | yes, for windows that open afterwards | Open maximized. |
| `focus` | boolean | unset | true or false | yes, for windows that open afterwards | `false`: the window does not take focus when it opens. |
| `opacity` | number | unset | 0.0 to 1.0 | yes, for windows that open afterwards | How opaque the window is. |

#### `[frames]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `enabled` | boolean | `true` | true or false | yes | `false`: no window gets a frame from metator, and `[[frames.rules]]` are not consulted. |
| `tiled` | string | `"border"` | "border", "title" or "none" | yes | What the frame of a tiled window shows: the border only, border and title bar, or nothing. Floating windows and every window in stacking mode always get border and title bar. |
| `title_height` | integer | `32` | 16 to 96, logical pixels | yes | Height of the title bar. It also grows with `font_size`. |
| `buttons` | string | `":minimize,maximize,close"` | `"LEFT:RIGHT"`: each side a comma list of `close`, `maximize`, `minimize`, left to right; either side may be empty; each button at most once; spaces round a name are allowed | yes | Which title bar buttons there are and where. `"close:"` puts only a close button on the left; `":"` has none. |

#### `[[frames.rules]]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `app_id` | pattern | - | a glob or `/regex/`. At least one of `app_id` and `title` is required | yes | As in `[[rules]]`. |
| `title` | pattern | - | a glob or `/regex/` | yes | As in `[[rules]]`. |
| `frame` | boolean | - | true or false (required) | yes | `true`: a frame even if the window would rather draw its own. `false`: no frame from metator. Every matching rule applies in the order written; the last one decides. |

<!-- END GENERATED: settings metator.toml -->

The default bindings are the table in chapter 5; `victi-config defaults metator` prints them as `[[bindings]]` entries. The default pointer bindings are `Super+MouseLeft` = `move-window` and `Super+MouseRight` = `resize-window`.

**Settings metator has but the file cannot reach yet.** victi-config refuses keys it does not know, so these cannot be written in `metator.toml` on `main`: the default and cycle of layouts (`[layout]`), the master area's ratio and count, the spiral's ratio, column centring and preset widths, snapping and magnetic edges, remembering window places, named workspaces (`[[workspaces]]`), the rule keys `layout`, `always_on_top`, `all_workspaces` and `snap`, and bindings for metator's own actions. Their values are built into metator (chapter 4). victi-config has a branch that adds them; it is not merged.

## 6.8 `limen.toml`: the compositor

```toml limen.toml
version = 1

[input.keyboard]
layout = "us,de"
options = "grp:alt_shift_toggle"

[input.touchpad]
natural_scroll = false

[[output]]
name = "HDMI-A-1"
mode = "1920x1080@240"
scale = 1.0
```

<!-- BEGIN GENERATED: settings limen.toml -->

*Generated by `docs/manual/tools/gen-settings.py` from `victi-config/defaults/limen.toml` and `src/schema/` (victi-config 9a3ef9a). The default column is read from the default file; type, allowed values and "applies" were written by hand from the schema and the parts' code (`tools/settings-meta.toml`).*

#### Top of the file

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `version` | integer | `1` | 1 | - | The schema version. |

#### `[input.keyboard]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `layout` | string | `"us"` | not empty; xkb layout names separated by commas, without spaces or control characters | yes (a new keymap goes to the programs) | `"us"`, or several layouts: `"us,de"`. With several, switch with an xkb option (recipe 1). |
| `variant` | string | `""` | xkb variant names, comma-separated, no spaces; empty is the layout's own | yes | One entry per layout when you list several (`",dvorak"` gives the first layout none and the second `dvorak`). |
| `options` | string | `""` | xkb options, comma-separated, no spaces; empty is none | yes | For example `"ctrl:nocaps,compose:ralt,grp:alt_shift_toggle"`. |
| `model` | string | `""` | an xkb model name without spaces; empty is the default model | yes | Rarely needed. |
| `repeat_delay` | integer | `600` | 100 to 5000, milliseconds | yes | How long a key is held before it repeats. |
| `repeat_rate` | integer | `25` | 1 to 200, per second | yes | How fast it repeats. |
| `numlock` | boolean | `false` | true or false | at start | Num Lock is on when the session starts. |

#### `[input.pointer]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `accel_speed` | number | `0.0` | -1.0 to 1.0 | yes, on a console (DRM) session | Pointer speed of mice and trackballs; -1 slowest, 1 fastest. |
| `accel_profile` | string | `"adaptive"` | "adaptive" or "flat" | yes, on a console (DRM) session | `adaptive` speeds the pointer up with the hand; `flat` does not. |
| `natural_scroll` | boolean | `false` | true or false | yes, on a console (DRM) session | Content follows the finger or wheel instead of the page moving the other way. |
| `left_handed` | boolean | `false` | true or false | yes, on a console (DRM) session | Swap the primary and secondary buttons. |
| `scroll_factor` | number | `1.0` | 0.1 to 10 | yes, on a console (DRM) session | Multiplier on scroll distance. |

#### `[input.touchpad]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `accel_speed` | number | `0.0` | -1.0 to 1.0 | yes, on a console (DRM) session | As for the pointer. |
| `accel_profile` | string | `"adaptive"` | "adaptive" or "flat" | yes, on a console (DRM) session | As for the pointer. |
| `natural_scroll` | boolean | `true` | true or false | yes, on a console (DRM) session | On by default for touchpads, off for mice. |
| `left_handed` | boolean | `false` | true or false | yes, on a console (DRM) session | Swap the buttons. |
| `scroll_factor` | number | `1.0` | 0.1 to 10 | yes, on a console (DRM) session | Multiplier on scroll distance. |
| `tap` | boolean | `true` | true or false | yes, on a console (DRM) session | Tapping clicks. The command-line flag `--no-tap` wins over the file. |
| `tap_drag` | boolean | `true` | true or false | yes, on a console (DRM) session | Tap, then tap again and hold to drag. |
| `disable_while_typing` | boolean | `true` | true or false | yes, on a console (DRM) session | Ignore the pad while keys are typed. |
| `click_method` | string | `"button_areas"` | "button_areas" or "clickfinger" (with an underscore) | yes, on a console (DRM) session | `button_areas`: the bottom corners of the pad are the buttons. `clickfinger`: the number of fingers down chooses the button. |
| `scroll_method` | string | `"two_finger"` | "two_finger" or "edge" (with an underscore) | yes, on a console (DRM) session | Scroll with two fingers, or along the pad's edge. |

#### `[[output]]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `name` | string | - | not empty; a connector name such as "DP-1" or "eDP-1" | yes | Which output the entry is for. At least one of `name`, `make`, `model`, `serial` is required, and every one you give must match. Two entries may not select the same way. |
| `make` | string | - | not empty | yes | The monitor's make as its EDID says (the PNP manufacturer id on a console session). |
| `model` | string | - | not empty | yes | The monitor's model, from its EDID. |
| `serial` | string | - | not empty | yes | The monitor's serial number, from its EDID. |
| `mode` | string | unset: the preferred mode | `"WxH"` or `"WxH@HZ"`: width and height 1 to 65535, rate above 0 and at most 1000, fractions allowed (`@59.94`) | yes | Without a rate, the best rate of that size. With one, the mode whose real rate is closest. |
| `scale` | number | `1.0` | 0.5 to 4.0, fractions allowed | yes | The output's scale (1.0 when the entry does not say). |
| `position` | table | unset: placed after the others | `{ x = 0, y = 0 }`: whole numbers, logical pixels | yes | Where the output's top-left corner sits in the shared space. Logical pixels: a 4K output at scale 2 is 1920 wide. |
| `transform` | string | `"normal"` | "normal", "90", "180", "270", "flipped", "flipped-90", "flipped-180", "flipped-270". Always a string: `transform = 90` is an error | yes | Rotation and mirroring. |
| `vrr` | string | `"off"` | "off", "on" or "fullscreen" | yes, on a console (DRM) session | Variable refresh rate, where the monitor says it can. `fullscreen` counts as `off` for now. Not checked on real hardware (chapter 1). |
| `enabled` | boolean | `true` | true or false | yes | `false` turns the output off. |

#### `[[output.position]] (inline table)`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `x` | integer | 0 (when the table is written without it) | any whole number | yes | Horizontal place. |
| `y` | integer | 0 (when the table is written without it) | any whole number | yes | Vertical place. |

#### `[cursor]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `theme` | string | `"default"` | not empty; an xcursor theme name | yes | The environment variables `XCURSOR_THEME` and `XCURSOR_SIZE`, when set for limen, win over these two keys. |
| `size` | integer | `24` | 8 to 256, logical pixels | yes | The cursor size. |

#### `[motion]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `enabled` | boolean | `true` | true or false | yes, for motion that starts afterwards | `false` makes every change instant. `reduced_motion` in `victi.toml` turns motion off whatever this says. |
| `spring_stiffness` | number | `800.0` | 10 to 10000 | yes, for motion that starts afterwards | Stiffness of the springs that move windows. Higher is quicker. |
| `damping_ratio` | number | `1.0` | 0.1 to 5 | yes, for motion that starts afterwards | 1.0 settles without overshoot; less bounces. |

#### `[render]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `gpu` | string | unset: limen picks | not empty; part of a GPU's name, or "software" | at start | Which GPU to render with. limen's own table lists `"software"` for the headless backend only; on a console session use the GPU name, and check the log to see which adapter was taken. |
| `max_blur_radius` | integer | unset: no limit | 1 to 256, logical pixels | yes | An upper limit for how strongly glass blurs. Lower it if a weak GPU is slow. |

#### `[xwayland]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `enabled` | boolean | `true` | true or false | at start | `false`: limen does not start the X11 server, and X11 programs do not work. |
| `command` | string | `"xwayland-satellite"` | not empty; a program name or path | at start | The program that serves X11 clients. |

<!-- END GENERATED: settings limen.toml -->

Notes:

- **Command-line flags win over the file**, also after a reload: `--scale`, `--drm-mode`, `--high-contrast`, `--no-tap`, `--natural-scroll`, and the `XCURSOR_THEME` and `XCURSOR_SIZE` environment variables. `victi-session` passes none of these on its own.
- **limen reads `victi.toml` too**: `reduced_motion` and `high_contrast`, live.
- **libinput settings** (`[input.pointer]`, `[input.touchpad]`) are applied on a console session. Inside another desktop, that desktop does the input. There is no setting per device: one `[input.pointer]` for all mice, one `[input.touchpad]` for all touchpads.
- **A touch screen** is mapped onto the primary monitor. limen cannot tell yet which monitor it belongs to.
- **The command-line flags of limen** that matter on a console (`--drm-connector`, `--drm-format`, `--drm-vrr`, ...) are in chapter 2; `limen --help` lists them all.

## 6.9 `shell.toml`: the shell

```toml shell.toml
version = 1

[bar]
position = "bottom"
modules_left = ["workspaces"]
modules_center = ["title"]
modules_right = ["tray", "volume", "clock"]

[bar.clock]
format = "%a %H:%M"
show_date = false

[lock]
idle_after = 600

[launcher]
terminal = ["foot"]
```

(A module may appear once across all three lists together. A file that sets only one side keeps the defaults of the other two, so moving a module means setting both its old side and its new one; `victi-config check` says so when a module ends up twice.)

<!-- BEGIN GENERATED: settings shell.toml -->

*Generated by `docs/manual/tools/gen-settings.py` from `victi-config/defaults/shell.toml` and `src/schema/` (victi-config 9a3ef9a). The default column is read from the default file; type, allowed values and "applies" were written by hand from the schema and the parts' code (`tools/settings-meta.toml`).*

#### Top of the file

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `version` | integer | `1` | 1 | - | The schema version. |

#### `[bar]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `enabled` | boolean | `true` | true or false | yes | `false`: no bar. |
| `position` | string | `"top"` | "top" or "bottom" | yes | The edge the bar sits on. |
| `height` | integer | `40` | 16 to 256, logical pixels | yes | The bar's height. |
| `outputs` | string or list of strings | `"all"` | "all", or a non-empty list of connector names without empty names | yes | Which outputs get a bar. |
| `modules_left` | list of strings | `["workspaces", "title"]` | any of `workspaces`, `title`, `clock`, `tray`, `battery`, `network`, `volume`; a module may appear once in all three lists together | yes | Left side, in order. A file that sets one side keeps the defaults of the sides it does not set, so moving a module also means emptying its old side (`[]` is allowed). |
| `modules_center` | list of strings | `["clock"]` | as `modules_left` | yes | The middle. |
| `modules_right` | list of strings | `["tray", "network", "volume", "battery"]` | as `modules_left` | yes | Right side, in order. |

#### `[bar.clock]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `format` | string | `"%H:%M"` | not empty; a strftime string. Each `%` must start a conversion from `aAbBcCdDeFgGhHIjmMnpPrRStTuUVwWxXyYzZ%`, with an optional flag `-_0^#:` | yes | How the time is written. `"%H:%M:%S"` adds seconds, `"%I:%M %p"` is 12-hour. |
| `show_date` | boolean | `true` | true or false | yes | Show the date next to the time. |

#### `[notifications]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `enabled` | boolean | `true` | true or false | yes | `false`: no notification server. |
| `position` | string | `"top-right"` | "top-left", "top-right", "bottom-left" or "bottom-right" | yes | The corner the popups stack in. |
| `timeout_ms` | integer | `5000` | 0 to 600000, milliseconds | yes | How long a popup stays; 0 keeps it until you dismiss it. It pauses while the pointer is on it. |
| `max_visible` | integer | `5` | 1 to 20 | yes | Popups shown at once; the rest wait. |
| `do_not_disturb` | boolean | `false` | true or false | yes | Start with do not disturb on: popups are held (critical ones are not) and collect in the notification centre. The switch in the centre changes it for the running session only. |

#### `[launcher]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `enabled` | boolean | `true` | true or false | yes | `false`: no launcher. |
| `terminal` | list of strings | `["foot"]` | non-empty; the first word is not empty | yes | The program and its arguments for launcher entries that run in a terminal (`Terminal=true`). The entry's command is added after them. |

#### `[lock]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `idle_after` | integer | `300` | 0 to 86400, seconds | yes (read before each wait) | Lock after this long without input; 0 never. The lock program's `--idle-after` option wins over it. |
| `pam_service` | string | `"victi-lock"` | a file name in `/etc/pam.d`: letters, digits, `-`, `_`, `.`, not starting with a dot, at most 255 bytes | at start of victi-lock (restart it) | The PAM service that checks your password. If the file is missing, victi-lock uses `login`. |
| `lock_before_sleep` | boolean | `true` | true or false | at start of victi-lock (restart it) | Lock before the system suspends or hibernates. |

#### `[components.NAME]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `enabled` | boolean | `true` | true or false | yes | Whether this extra scene runs. |
| `scene` | string | - | not empty; the path of a scene file. Required. The name is letters, digits, `-`, `_` | yes | An extra scene the shell's supervisor starts and restarts, for example a desktop widget. The path is not checked when the file is read. |

<!-- END GENERATED: settings shell.toml -->

Notes:

- **Modules** are `workspaces`, `title`, `clock`, `tray`, `battery`, `network`, `volume`. The notification bell and the capture mark always sit at the far end of the right side. A module whose data source is missing takes no room.
- **Extra scenes** (`[components]`): `name = { enabled = true, scene = "/path/to/file.scn" }`. The supervisor starts and restarts each as another scaena process. They need a scene file you write; the scene language is scaena's (`scaena --docs`).

```toml shell.toml
[components.desktop-widgets]
enabled = true
scene = "/usr/share/victi/widgets.scn"
```

## 6.10 Other settings

### `portal.toml`

`~/.config/victi/portal.toml`, read by victi-portal when it starts. Not validated by `victi-config check`; an unknown key makes victi-portal refuse the file.

| Key | Type | Default | What it does |
|---|---|---|---|
| `source` | string | the first output | What a screen cast shares: `output`, `output:NAME`, `window`, `window:APP_ID`, comma-separated. A source of a type the program did not ask for is skipped. |
| `screenshot_dir` | string | `$XDG_PICTURES_DIR/Screenshots`, else `~/Pictures/Screenshots` | Where screenshots are written. A leading `~` is the home directory. |
| `max_framerate` | integer | 60 | The highest frame rate a stream offers (1 to 1000). |
| `dmabuf` | boolean | true | Offer dmabufs to PipeWire consumers. |

Environment variables for the same: `VICTI_PORTAL_SOURCE`, `VICTI_PORTAL_SCREENSHOT_DIR`, `VICTI_PORTAL_MAX_FRAMERATE`, `VICTI_PORTAL_NO_DMABUF=1`. `VICTI_PORTAL_LOG` sets the log filter (default `info`).

### The settings directory

Every part takes `--config-dir DIR`. Without it, the directory is `$XDG_CONFIG_HOME/victi`, else `~/.config/victi`. victi-portal also reads `VICTI_CONFIG_DIR`. `victi-session --config-dir DIR` passes `DIR` to all parts.

### System-wide

Only the login screen reads `/etc/victi/victi.toml` and `/etc/victi/limen.toml` (chapter 3). The session's parts read your own `~/.config/victi/`, and nothing under `/etc`.

## 6.11 Keeping this chapter true

The block of each file is made by `tools/gen-settings.py` from three inputs:

- the **default** of each key comes from `victi-config/defaults/<file>`: a key the file sets is never typed here by hand;
- the **list of keys** comes from the structs of `victi-config/src/schema/*.rs`;
- the **type, allowed values, "applies" and description** are written in `tools/settings-meta.toml`, by hand, from the schema's validation code and from limen, metator and the shell's code.

The script stops with a message when the schema has a key that `settings-meta.toml` does not, or the other way round, so a new, renamed or removed key cannot go unnoticed. It cannot notice a changed range or a changed meaning; those need a person reading the schema.

```
python3 docs/manual/tools/gen-settings.py --write docs/manual/06-settings.md
python3 docs/manual/tools/gen-settings.py --check docs/manual/06-settings.md
sh docs/manual/tools/check.sh
```

`check.sh` runs both generators in `--check` mode and `tools/check-examples.py`, which runs every TOML example of the manual through `victi-config check`.
