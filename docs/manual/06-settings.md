# 6. Settings reference

VictiDE is configured with four TOML files in `~/.config/victi/` (`$XDG_CONFIG_HOME/victi/`). You need none of them: every key has a default, and the defaults make a usable session.

| File | Read by | What is in it |
|---|---|---|
| `victi.toml` | every part | Appearance shared by all: light or dark, accent colour, font, font size, reduced motion, high contrast. |
| `metator.toml` | metator | Key bindings, pointer bindings, window rules, window frames, focus, the starting mode, the layouts and their sizes, snapping and remembered window places, named workspaces. |
| `limen.toml` | limen | Keyboard layouts, mouse and touchpad, monitors (mode, scale, position, rotation, VRR), cursor, motion, GPU, X11. |
| `shell.toml` | victi-shell, victi-lock | The bar, notifications, the launcher, the lock, the wallpaper, the on-screen display, the session menu, screenshots, the clipboard history, the player, how the scenes run, extra scenes. |

A fifth file, `portal.toml`, belongs to victi-portal and is not part of this schema (section 6.10). The Settings app (chapter 6.12) writes the four files of the schema for you.

The key tables in sections 6.6 to 6.9 are **generated** from victi-config's source and default files (section 6.11). The text around them is written by hand.

## 6.1 How the files are read

- **A missing file means defaults.** So does a missing key: a file only needs the keys you change.
- **Start the file with `version = 1`.** It is optional, but a file with another number is an error.
- **Lists of tables replace, they do not merge.** If you write one `[[bindings]]` entry, the whole default list of bindings is gone, and only yours exist. Every default key, including the ones for layouts, snapping, the volume keys and the screenshot keys, is in that list. The same for `[[pointer_bindings]]`. In `shell.toml`, each of the three `modules_` lists replaces its own default, and so does `actions` in `[session]`, `cycle` in `[layout]` and `presets` in `[columns]`.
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
| Media and brightness | `XF86AudioRaiseVolume`, `XF86AudioLowerVolume`, `XF86AudioMute`, `XF86AudioPlay`, `XF86AudioNext`, `XF86AudioPrev`, `XF86AudioMedia`, `XF86MonBrightnessUp`, `XF86MonBrightnessDown` |

Other xkb key names are not accepted. For a key that is not in the list, ask for it to be added. Pointer chords use `MouseLeft`, `MouseRight`, `MouseMiddle`, `MouseBack` and `MouseForward` in place of a key (section 6.7).

## 6.3 Actions

`action` in `[[bindings]]` is one of these 61 names (`victi-config` and metator know the same list). Five take an argument as further keys of the same entry; an argument on any other action is an error. Every binding may also have `repeat`, `allow_when_locked` and `allow_inhibiting` (section 6.7 and chapter 5). The same names, with the arguments as words, are what `metator msg action NAME ...` takes (chapter 8). What each does in each mode is in chapter 5.

| Action | Argument | What it does |
|---|---|---|
| `close-window` | | Close the focused window. |
| `focus-left`, `focus-right`, `focus-up`, `focus-down` | | Move focus. |
| `focus-output-left`, `focus-output-right` | | Focus the monitor on that side. |
| `move-column-left`, `move-column-right` | | Move the focused column (list layouts: the window). |
| `swap-left`, `swap-right`, `swap-up`, `swap-down` | | Swap the focused window with its neighbour in that direction. |
| `consume-into-column-left`, `consume-into-column-right` | | Columns: put the window into the neighbouring column. |
| `expel-from-column` | | Columns: take the window out into its own column. |
| `grow-column`, `shrink-column` | | Make the column (or master area, or split) bigger or smaller by 0.1. |
| `cycle-column-width`, `cycle-column-width-back` | | Columns: the next or previous width of `[columns] presets`. |
| `toggle-tabbed-column` | | Columns: show the column's windows as tabs, or stacked again. |
| `centre-column` | | Columns: scroll so that the focused column is in the middle. |
| `increase-masters`, `decrease-masters` | | Master and stack: one more or one fewer window in the master area. |
| `rotate-layout` | | Master and stack: turn the master area a quarter turn. Spiral and dwindle: turn the first split. |
| `toggle-mode` | | The next mode: scrolling, tiling, stacking, scrolling again. |
| `set-mode` | `mode = "scrolling"`, `"tiling"` or `"stacking"` | Switch to that mode. |
| `toggle-floating` | | Float or tile the focused window. |
| `toggle-maximize` | | Maximize or restore. |
| `toggle-fullscreen` | | Fullscreen or restore. |
| `toggle-always-on-top` | | Keep the focused window above the others, or stop. |
| `toggle-on-all-workspaces` | | Show the focused window on every workspace of its monitor, or stop. |
| `snap-left`, `snap-right`, `snap-up`, `snap-down` | | Free window: snap to a half, a quarter or maximized, or back (chapter 4). |
| `move-to-scratchpad`, `toggle-scratchpad` | | Hide the focused window in the scratchpad; show the scratchpad's last window, or hide it again. |
| `switch-workspace-up`, `switch-workspace-down` | | Show the workspace above or below. |
| `focus-workspace-previous` | | Show the workspace the monitor showed before. |
| `move-window-to-workspace-up`, `move-window-to-workspace-down` | | Send the window to the workspace above or below. |
| `move-column-to-workspace-up`, `move-column-to-workspace-down` | | Send the column (list layouts: the window) to the workspace above or below. |
| `move-window-to-output-left`, `move-window-to-output-right` | | Send the window to the monitor on that side. |
| `move-column-to-output-left`, `move-column-to-output-right` | | Send the column to the monitor on that side. |
| `move-workspace-to-output-left`, `move-workspace-to-output-right` | | Move the shown workspace, with its windows, to the monitor on that side. |
| `next-layout`, `previous-layout` | | Tiling mode: the next or previous layout of `[layout] cycle` on the focused workspace. Nothing in scrolling and stacking mode. |
| `set-layout` | `layout = "NAME"` (required) | Tiling mode (switched to if it is not on), with that layout on the focused workspace: `master-stack`, `monocle`, `grid`, `spiral` or `dwindle`; `columns` switches to scrolling mode. |
| `switch-layout` | `keyboard_layout = "next"` (the default) or a number from 0 | Switch the keyboard to its next layout, or to the one with that number in `[input.keyboard] layout`. No default key: xkb options such as `grp:alt_shift_toggle` already switch (recipe 1). |
| `switcher-next`, `switcher-previous` | | The window switcher; the chord's modifiers held keep it open. |
| `toggle-overview` | | The overview. |
| `focus-workspace` | `workspace = N` (required): a number from 1, or the name of a `[[workspaces]]` entry | Show that workspace of the focused monitor. |
| `toggle-keyboard-shortcuts-inhibit` | | A window that takes every key (a virtual machine, a remote desktop) gives the keys back to the desktop, or takes them again. Its binding always reaches the desktop (chapter 5). |
| `spawn` | `command = ["program", "arg", ...]` (required) | Run a program. It is started directly, not through a shell, with `WAYLAND_DISPLAY` set to the normal client socket; the `PATH` is the session's, with `victi-shell` and `victi-lock` first. |

Scripts (chapter 8) can add key bindings and actions of their own.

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
- `secret = true` is the exception to "once": it applies to every window it matches, at once. A secret window is never shown to a plugin (its window thumbnail is a blank plate with the app's icon, and it counts as grey in the screen's colours a plugin may hear). The default rules mark the common password managers secret; Settings, Window rules, lists them with a "Secret" switch.

The rule keys are in section 6.7.

### Frame rules

`[[frames.rules]]` match the same way and say only whether a matching window gets a frame (`frame = true` or `false`). Every matching rule applies in order and the last one decides.

## 6.5 Outputs (monitors)

`[[output]]` entries in `limen.toml` configure monitors. There are none by default: each monitor takes its preferred mode, scale 1, and a place to the right of the others.

- **Selecting.** An entry names `name` (the connector: `DP-1`, `HDMI-A-1`, `eDP-1`), or `make`, `model` and `serial` (the monitor's EDID), or a mix. **Every key you give must match.** The first entry in the file that matches a monitor is used. At least one selector is required, and two entries may not select the same way.
- **Finding the names.** With the session running: `metator msg state | jq '.state.outputs[] | {name, rect}'`. Or `wlr-randr`, if you have it. The Settings app's Displays page lists them too (section 6.12).
- **What you can set:** `mode`, `scale`, `position`, `transform`, `vrr`, `enabled`, `primary`. All apply live. A command-line flag wins over the file: `--drm-mode` pins every monitor's mode, `--scale` pins the scale of headless outputs.
- **`mode`**: `"2560x1440@144"`, or `"2560x1440"` to let limen take the best rate of that size. With a rate, limen takes the mode whose true rate (from its timings) is closest, so `@240` finds a 239.757 Hz mode. If the monitor has no mode of that size, limen uses its default mode (the preferred one, at its highest rate) and logs a warning, `no mode WxH on this connector`. Interlaced modes are avoided when there is a progressive one.
- **`scale`**: 0.5 to 4.0. Fractions are allowed (`1.25`, `1.5`). Programs get the fractional scale through `wp-fractional-scale`, so text stays sharp in programs that support it.
- **`position`**: `{ x = 1920, y = 0 }`, in logical pixels, of the monitor's top-left corner in the shared space. Without it, the monitor goes, in the order limen lists them, into the leftmost free place among x = 0 and the right edges of the monitors placed so far, top-aligned with the topmost one, so a gap left at x = 0 by positioned monitors is filled first. A position that overlaps a monitor placed before it is ignored (limen logs it) and the monitor is placed as if it had none. Giving positions to every monitor still leaves nothing to chance (recipe 5).
- **`transform`**: `"normal"`, `"90"`, `"180"`, `"270"`, `"flipped"`, `"flipped-90"`, `"flipped-180"`, `"flipped-270"`. It is a string: `transform = 90` is an error.
- **`vrr`**: `"off"`, `"on"`, `"fullscreen"`. On a console only; `"fullscreen"` is treated as `"off"` for now. limen sets the connector's `VRR_ENABLED` where the monitor says it can, but its frame clock does not schedule for variable refresh yet. Not tried by the project on a real monitor.
- **`primary = true`** names the main monitor: where a window goes before the window manager has placed it, and where a bar goes that names no monitor. At most one entry may say it. Without it, the monitor at the origin (0, 0) of the layout is the main one, so swapping the positions of two monitors swaps the main one too. Choosing another one moves nothing that is already placed.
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

*Generated by `docs/manual/tools/gen-settings.py` from `victi-config/defaults/victi.toml` and `src/schema/` (sources 889b235b21d1a00f: a hash of every file the script reads). The default column is read from the default file; type, allowed values and "applies" were written by hand from the schema and the parts' code (`tools/settings-meta.toml`).*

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

#### `[theme.palette]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `surface` | string | unset (the scheme's and the accent's) | a colour, "#rrggbb" | yes | The window frames' body: their glass is tinted with it. A shell that themes itself can push a palette over this one (metator's `set-palette`). |
| `text` | string | unset (the scheme's and the accent's) | a colour, "#rrggbb" | yes | The frames' title and the buttons' glyphs. A shell that themes itself can push a palette over this one (metator's `set-palette`). |
| `border_active` | string | unset (the scheme's and the accent's) | a colour, "#rrggbb" | yes | The outline of the focused window. A shell that themes itself can push a palette over this one (metator's `set-palette`). |
| `border_inactive` | string | unset (the scheme's and the accent's) | a colour, "#rrggbb" | yes | The outline of the other windows, drawn whole (without a palette it is the text colour, faint). A shell that themes itself can push a palette over this one (metator's `set-palette`). |
| `accent` | string | unset (the scheme's and the accent's) | a colour, "#rrggbb" | yes | The shown tab of a tabbed column. A shell that themes itself can push a palette over this one (metator's `set-palette`). |
| `accent2` | string | unset (the scheme's and the accent's) | a colour, "#rrggbb" | yes | The tabs of a tabbed column that are not shown. A shell that themes itself can push a palette over this one (metator's `set-palette`). |
| `urgent` | string | unset (the scheme's and the accent's) | a colour, "#rrggbb" | yes | The outline of a window that asks for attention, and the close button under the pointer. A shell that themes itself can push a palette over this one (metator's `set-palette`). |

#### `[look]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `id` | string | `"victi"` | a look's id: lower-case letters, digits and `-` in dot-separated parts, at most 64 bytes (`victi-classic`, `org.example.aurora`) | yes, checked first; turned back if a part does not come up | The look the desktop wears (chapter 4, "Looks"): `victi` is VictiDE's own, `victi-classic` the other shipped one; others are installed with `victi-look install` or Settings. Your own settings in these files lie over the look's. Settings (Appearance, Look) writes it. |
| `options` | tables, one per look id | unset (every option its default) | each look's options as its `look.toml` declares them; a value that does not fit is not used and said | yes | `[look.options.ID]`: the options set for look ID (Settings, Appearance, while that look is applied). An option left out has its default. |
| `arrangement` | tables, one per look id, of lists of item names | unset (every place as the look has it) | `[look.arrangement.ID]`: for a place of the look (its `places.toml`, chapter 4) the items it shows, in order (`bar_end = ["clock", "battery"]`), and `hidden`, the items not shown; an item is a name the look declares, `plugin:ID` (a plugin's indicator), `tray:ID` (a tray item), `spacer:N` or `separator:N` (N from 1 to 8). The recording and screen-reading indicators are never hidden | yes | What the look's panel and menus show, and where (Settings, Appearance, Arrange; `victi-shell msg settings add arrange:PLACE ITEM`). A place or item the look does not have is left out with a note; the arrangement survives the look's updates. `victi-shell msg arrange reset` (or Settings' "Arrange as it comes") removes it. Not for a shell look (Vitreus), which arranges its own shell. |

#### `[plugins]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `enabled` | list of strings | empty (none on) | plugin ids (lower-case letters, digits and `-` in dot-separated parts, at most 64 bytes), each once, at most 256 | yes | The plugins turned on, in the order they were (search results come in this order). A plugin runs only with its files approved (`victi-plugin approve`, or Settings when it is turned on). Settings (Plugins) writes it. |
| `options` | tables, one per plugin id | unset (every option its default) | each plugin's options as its `plugin.toml` declares them; a value that does not fit is not used and said | yes | `[plugins.options.ID]`: the options set for plugin ID (Settings, Plugins, under each plugin). An option left out has its default. |
| `keys` | tables, one per plugin id, of action = shortcut | unset (each shortcut on the keys its plugin proposes, if they are free) | `[plugins.keys.ID]`: each of the plugin's declared shortcut names, set to a chord (`Super+Alt+K`) or `""` for none; keys another shortcut has, or the session keeps (Escape, Ctrl+Alt+F1 to F12, Ctrl+Alt+Delete, Ctrl+Alt+Shift+Escape, Super+L), are refused | yes | The keys you chose for plugins' shortcuts (Settings, Keyboard shortcuts, Plugins). A shortcut left out has the keys its plugin proposes; a binding of metator.toml always wins over it. |
| `keys_off` | list of plugin ids | `[]` (every enabled plugin's key remaps and keyboard mode on) | plugin ids (lower-case letters, digits and `-` in dot-separated parts, at most 64 bytes), each once, at most 256 | yes | The plugins whose key remaps and keyboard mode are off, though the plugin runs (Settings, Keyboard, Plugins' keys). The panic combination, Ctrl+Alt+Shift+Escape, turns them all off for the session without writing here; turning a plugin's switch on in Settings brings its keys back. |

<!-- END GENERATED: settings victi.toml -->

How the parts use it:

- **Shell, frames, switcher, overview, lock**: the whole palette follows `scheme` and `accent`; `font` and `font_size` set the text; sizes of title bars, bar items and cards grow with `font_size / 11`.
- **Reduced motion** and **high contrast** are the project's two accessibility switches, and they win over other settings. With `reduced_motion`, springs settle at once in the shell, the frames and the overview, and limen's own motion becomes a cut whatever `[motion] enabled` says. With `high_contrast`, glass becomes opaque fills (limen draws every glass region as one opaque `#202020` plate and tells programs), borders and text get full strength, and the backdrops of the lock and login screens go black or white.
- **Portal**: GTK 4 (libadwaita) and Qt 6 programs follow `scheme`, `accent`, `high_contrast`, `reduced_motion`, `font` and `font_size` through the Settings portal, live. Qt programs need `QT_QPA_PLATFORMTHEME=xdgdesktopportal`, which the session sets unless you set a Qt theme of your own.

## 6.7 `metator.toml`: the window manager

```toml metator.toml
version = 1
mode = "scrolling"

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

(That is an example, not the default: the default's `[[rules]]` are one per password manager, marking its windows `secret`, and it has many `[[bindings]]`. A file with that one `[[bindings]]` entry would leave you with that one key binding and no other: the default list is gone, including `Super+Q` and the keys for the launcher. The same goes for that one `[[rules]]` entry: the password managers are no longer secret unless you keep their rules. Settings, Window rules, writes the whole default list into the file the first time you change a rule, so nothing is lost there.)

<!-- BEGIN GENERATED: settings metator.toml -->

*Generated by `docs/manual/tools/gen-settings.py` from `victi-config/defaults/metator.toml` and `src/schema/` (sources 889b235b21d1a00f: a hash of every file the script reads). The default column is read from the default file; type, allowed values and "applies" were written by hand from the schema and the parts' code (`tools/settings-meta.toml`).*

#### Top of the file

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `version` | integer | `1` | 1 | - | The schema version. |
| `mode` | string | `"scrolling"` | "scrolling", "tiling" or "stacking" | yes: at start, and another mode written switches at once | How windows are arranged, for every workspace: scrolling columns, tiling layouts or free windows. `toggle-mode` (Super+Space) goes to the next, `set-mode` to one. A file from before 0.3 that says `"tiling"` with `[layout] default = "columns"` or no default means scrolling (left out: scrolling, unless `[layout] default` names a tiling layout: tiling). |

#### `[columns]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `default_width` | number | `0.5` | 0.1 to 1.0 | yes | Width of a new column, as a fraction of the usable width. A column you resized keeps its width. |
| `gap` | number | `8.0` | 0 to 512, logical pixels | yes | Space between columns and between windows in a column. All layouts use it, not only columns. |
| `outer_gap` | number | `8.0` | 0 to 512, logical pixels | yes | Space between the layout and the edge of the usable area. |
| `centre` | string | `"never"` | "never", "always" or "on-overflow" | yes | Where the view goes for the focused column. `never`: scroll as little as possible. `always`: keep it in the middle, also at the ends of the strip. `on-overflow`: centre it when it does not fit on screen together with the column focus came from (niri's rule), otherwise as `never`. |
| `centre_single` | boolean | `false` | true or false | yes | A workspace with a single column shows it in the middle of the screen, whatever `centre` says (niri's `always-center-single-column`). |
| `presets` | list of numbers | `[0.3333333333333333, 0.5, 0.6666666666666666, 1.0]` | 1 to 8 widths, each 0.1 to 1.0, each larger than the one before | yes | The widths `cycle-column-width` goes through, as fractions of the usable width. |
| `height_presets` | list of numbers | `[0.3333333333333333, 0.5, 0.6666666666666666]` | 1 to 8 heights, each 0.1 to 1.0, each larger than the one before | yes | The heights `cycle-window-height` gives the focused window in its column, as fractions of the column's height. |

#### `[layout]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `default` | string | `"master-stack"` | "master-stack", "monocle", "grid", "spiral" or "dwindle" ("columns", from older files: master-stack, and scrolling at start) | yes, for new workspaces | The tiling layout a new workspace gets, shown in tiling mode. Workspaces that exist keep theirs. |
| `cycle` | list of strings | `["master-stack", "monocle", "grid", "spiral", "dwindle"]` | at least one layout name, each at most once ("columns", from older files, is left out) | yes | The tiling layouts `next-layout` and `previous-layout` go through in tiling mode, in this order. In scrolling and stacking mode they do nothing. |

#### `[layout.master_stack]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `ratio` | number | `0.55` | 0.1 to 0.9 | yes | The master area's share of the usable area. `grow-column` and `shrink-column` change it by 0.1 while the workspace runs. |
| `masters` | integer | `1` | 0 to 64 | yes | How many windows the master area holds. |
| `orientation` | string | `"left"` | "left", "top", "right" or "bottom" | yes | The side the master area is on. |

#### `[layout.spiral]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `ratio` | number | `0.5` | 0.1 to 0.9 | yes | Each split's share for the window it gives, in `spiral` and `dwindle`. |

#### `[layout.struts]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `left` | integer | `0` | 0 to 2048, logical pixels | yes | Room kept free at the left of every monitor, in every mode, beside what panels reserve: windows are laid out in what is left. A shell can ask for more while it runs (metator's `set-struts`). |
| `top` | integer | `0` | 0 to 2048, logical pixels | yes | Room kept free at the top of every monitor, in every mode, beside what panels reserve: windows are laid out in what is left. A shell can ask for more while it runs (metator's `set-struts`). |
| `right` | integer | `0` | 0 to 2048, logical pixels | yes | Room kept free at the right of every monitor, in every mode, beside what panels reserve: windows are laid out in what is left. A shell can ask for more while it runs (metator's `set-struts`). |
| `bottom` | integer | `0` | 0 to 2048, logical pixels | yes | Room kept free at the bottom of every monitor, in every mode, beside what panels reserve: windows are laid out in what is left. A shell can ask for more while it runs (metator's `set-struts`). |

#### `[stacking]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `snap` | boolean | `true` | true or false | yes, from the next drag | Snap a free window by dragging it against an edge of its monitor: the left and right edges give a half (a quarter near the top and bottom), the top edge maximizes. |
| `snap_edge` | integer | `8` | 0 to 256, logical pixels | yes, from the next drag | How near the edge the pointer must be to snap. |
| `snap_corner` | number | `0.25` | 0.0 to 0.5 | yes, from the next drag | The part of a side edge's height, at its top and at its bottom, that gives a quarter instead of a half. |
| `magnet` | integer | `12` | 0 to 256, logical pixels | yes, from the next drag | How near an edge must come to another window's edge, or to the monitor's, to stick to it while a window moves or resizes. 0 turns magnetic edges off. |
| `remember` | boolean | `true` | true or false | yes | Keep the size and place of a free window by app id, and open the next window of that app there. |
| `state_file` | string | `""` | a path, a leading `~/` is the home directory; empty keeps them in memory only | yes | Where the remembered sizes and places are kept between runs, for example `~/.local/state/victi/metator-windows.json`. If empty, the environment variable `METATOR_STATE_FILE` is used when it is set. |

#### `[fixed_workspaces]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `count` | integer | `0` | 0 to 99 | yes | 0 keeps workspaces dynamic. N gives the desktop exactly N workspaces numbered 1 to N across all monitors (each on one monitor, empty ones kept, `focus-workspace N` shows N wherever it is); named workspaces then name them in order. Chapter 4, Workspaces. |

#### `[[workspaces]]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `name` | string | - | a word that is not a number, not empty, used once. Required | yes | The workspace's name, which `focus-workspace` takes. It is made at the top of its monitor and stays when empty. |
| `output` | string | - | a connector name, not empty | yes | The monitor it is made on. Without it, the first monitor that has none of the named workspaces yet. |
| `layout` | string | - | "master-stack", "monocle", "grid", "spiral" or "dwindle" ("columns": none of its own) | yes | The workspace's tiling layout, instead of `[layout] default` (shown in tiling mode). |

#### `[[bindings]]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `chord` | string | the list in chapter 5 | modifiers (`Super`, `Ctrl`, `Alt`, `Shift`, each at most once) and one key, joined with `+`; case does not matter | yes | The keys. A chord may be bound once. The key is a letter or digit, `F1` to `F24`, or a name from the list in section 6.2, or a step of the wheel or the touchpad (`Super+WheelDown`, section 6.2). |
| `action` | string | - | one of the 124 names in section 6.3 | yes | What the chord does. Required. |
| `repeat` | boolean | by what the binding runs (chapter 5) | true or false | yes | Held down, the action runs again at the keyboard's repeat delay and rate (`[input.keyboard]` of limen.toml) until the key is let go. Left out: true for the volume and backlight keys and the actions that move or resize one step, false for the rest (chapter 5). |
| `allow_when_locked` | boolean | by what the binding runs (chapter 5) | true or false; true only with `action = "spawn"` or `"switch-layout"` | yes | The binding also works while the screen is locked. Left out: true for `switch-layout`, the shell's volume, microphone and brightness orders and `playerctl` play-pause, play, pause, stop, next, previous; false for any other program, which anyone at the locked computer could then start (chapter 5). limen still keeps every key a password could need for the lock (chapter 5). |
| `allow_inhibiting` | boolean | by what the binding runs (chapter 5) | true or false; not true with `action = "toggle-keyboard-shortcuts-inhibit"` | yes | A window that asks for every key (a virtual machine, a remote desktop) gets the chord instead. Left out: true, except for `victi-lock`, `victi-shell msg session` and `toggle-keyboard-shortcuts-inhibit`. |
| `cooldown_ms` | integer | 150 for a wheel or touchpad chord | 0 to 5000; only with a wheel or touchpad chord (`Super+WheelDown`) | yes | After the binding acted, steps of the wheel or the touchpad act again only once this many milliseconds have passed (chapter 5, "The wheel and the touchpad as keys"). 0 lets every step act. |
| `command` | list of strings | - | non-empty; the first word is not empty. Only with `action = "spawn"` | yes | The program and its arguments. Not run through a shell. |
| `workspace` | integer or string | - | a number from 1, or the name of a workspace from `[[workspaces]]`. Only with `action = "focus-workspace"`, `"move-window-to-workspace"` or `"move-column-to-workspace"`, and then required; with `"move-workspace-to-index"` a number | yes | The workspace to show or send to: its number, counting from 1, or its name; for `move-workspace-to-index` the place. |
| `column` | integer | - | a number from 1. Only with `action = "focus-column"` or `"move-column-to-index"`, and then required | yes | The column to focus, or the place to move the focused column to, counting from 1. |
| `output` | string | - | a connector name, not empty. Only with `action = "focus-output"`, `"move-window-to-output"`, `"move-column-to-output"` or `"move-workspace-to-output"`, and then required | yes | The monitor, by its connector name (`DP-1`). |
| `width` | string | - | `"N%"` (1 to 100) to set, `"+N%"` or `"-N%"` (1 to 100) to change; whole percent. Only with `action = "set-column-width"`, and then required | yes | The column's width as a share of the usable width, or the change of it. |
| `height` | string | - | as `width`. Only with `action = "set-window-height"`, and then required | yes | The window's share of its column's height, or the change of it. |
| `layout` | string | - | "columns", "master-stack", "monocle", "grid", "spiral" or "dwindle". Only with `action = "set-layout"`, and then required | yes | The tiling layout the focused workspace takes, in tiling mode (switched to if it is not on); "columns" switches to scrolling mode. |
| `mode` | string | - | "scrolling", "tiling" or "stacking". Only with `action = "set-mode"`, and then required | yes | The mode `set-mode` switches to. |
| `keyboard_layout` | string or integer | `"next"` | `"next"` or a number from 0 (the keyboard layout's place in `[input.keyboard] layout`). Only with `action = "switch-layout"`; left out it means `"next"` | yes | The keyboard layout `switch-layout` switches to: the next one (after the last, the first), or one by number. |

#### `[focus]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `follows_mouse` | boolean | `false` | true or false | yes | Focus the window under the pointer, without raising it. Known limit: metator does not switch pointer tracking on yet, so focus follows only when something else makes metator update (chapter 9). |
| `on_activation` | string | `"smart"` | "focus", "smart" or "urgent" | yes | What a window asking for attention gets. `focus`: always focus it and show its workspace. `smart`: focus it if it is on the shown workspace of the focused output, otherwise mark it urgent. `urgent`: only mark it. |
| `workspace_back_and_forth` | boolean | `false` | true or false | yes | `focus-workspace N` on the workspace already shown goes back to the one shown before. |
| `warp_pointer` | boolean | `false` | true or false | yes | When a key binding moves the focus to another window (also on another monitor), the pointer goes to its centre; never when the pointer itself moved the focus, while locked, during a drag or in a game that holds the pointer. |

#### `[overview]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `zoom` | number | `0.5` | 0.2 to 0.8 | yes | How large a workspace is drawn in the overview, as a part of its monitor: 0.5 is half its width and height (chapter 4, "The overview"). |
| `wallpaper` | boolean | `true` | true or false | yes | The monitor's wallpaper behind the zoomed-out workspaces, blurred and darkened as below. `false`, or no wallpaper at all: a plain fill of the scheme's background. |
| `backdrop` | string | `"look"` | "look" or "own" | yes | Whose dim and blur the wallpaper behind the overview gets: the applied look's (its `ov_backdrop_dim` and `ov_backdrop_blur`; VictiDE's own darkens by 30 % and blurs by 16 px, Planum 40 % and 24 px), or `backdrop_dim` and `backdrop_blur` below. |
| `backdrop_dim` | integer | `30` | 0 to 90, percent | yes | With `backdrop = "own"`: how much darker the wallpaper behind the overview is. 0 leaves it as it is. |
| `backdrop_blur` | integer | `16` | 0 to 64, logical pixels | yes | With `backdrop = "own"`: how much the wallpaper behind the overview is blurred. 0 leaves it sharp. |
| `hot_corner` | string | `"top-left"` | "top-left", "top-right", "bottom-left", "bottom-right" or "none" | yes | The corner of every monitor that opens and closes the overview when the pointer rests in it, as a `[[hot_corners.corner]]` with `toggle-overview` would (the outer corners only; `[hot_corners] delay` and `enabled` apply). An entry of your own for the same corner takes its place. |
| `gesture_fingers` | string | `"four"` | "three", "four" or "off" | yes | The touchpad swipe up that opens the overview (down closes it). It follows the fingers; let go past half way, or flick, and it opens. `"three"`: a vertical three-finger swipe then opens the overview instead of switching workspaces. |

#### `[hot_corners]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `enabled` | boolean | `true` | true or false | yes | Every hot corner on, or off without losing the list. The only corner configured by default is the overview's, top left (`[overview] hot_corner`): add a `[[hot_corners.corner]]` for each other (chapter 4, "Hot corners"). |
| `size` | integer | `3` | 1 to 64, logical pixels | yes | The side of a corner's square. A corner two monitors share (`inner = true`) is one pixel thick on the shared side whatever this says. |
| `delay` | integer | `200` | 0 to 5000, milliseconds | yes | How long the pointer must rest in a corner before its action runs, for the corners that do not set their own. |

#### `[[hot_corners.corner]]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `corner` | string | - | "top-left", "top-right", "bottom-left" or "bottom-right" | yes | Which corner. Required. Two entries for the same corner of the same monitor (or both of every monitor) are an error. |
| `on_output` | string | every monitor | a connector name such as "DP-1", not empty | yes | Only that monitor's corner. An entry for one monitor wins over one for every monitor. |
| `action` | string | - | one of the names in section 6.3, as for `[[bindings]]` | yes | What runs. Required. It takes the same arguments as a binding's (`command`, `workspace`, `column`, `output`, `width`, `height`, `layout`, `keyboard_layout`), with the same rules. |
| `delay` | integer | `[hot_corners] delay` | 0 to 5000, milliseconds | yes | This corner's own delay. |
| `in_fullscreen` | boolean | `false` | true or false | yes | Also when a fullscreen window (a game, a film) covers that monitor. Left out, the corner does nothing over one. |
| `inner` | boolean | `false` | true or false | yes | Also where another monitor continues past the corner (between two monitors side by side). The pointer then has to stop on the corner's last pixel column (or row) before the other monitor, so crossing to it near the edge runs nothing. Left out, such corners do nothing. |
| `command` | list of strings | - | non-empty; the first word is not empty. Only with `action = "spawn"` | yes | As in `[[bindings]]`: the program and its arguments. |
| `workspace` | integer or string | - | as in `[[bindings]]` | yes | As in `[[bindings]]`. |
| `column` | integer | - | as in `[[bindings]]` | yes | As in `[[bindings]]`. |
| `output` | string | - | as in `[[bindings]]` | yes | As in `[[bindings]]`: the monitor `focus-output` and the `move-...-to-output` actions act on (not the corner's monitor: that is `on_output`). |
| `width` | string | - | as in `[[bindings]]` | yes | As in `[[bindings]]`. |
| `height` | string | - | as in `[[bindings]]` | yes | As in `[[bindings]]`. |
| `layout` | string | - | as in `[[bindings]]` | yes | As in `[[bindings]]`. |
| `mode` | string | - | as in `[[bindings]]` | yes | As in `[[bindings]]`. |
| `keyboard_layout` | string or integer | - | as in `[[bindings]]` | yes | As in `[[bindings]]`. |

#### `[effects]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `inactive_opacity` | number | `1.0` | 0.1 to 1.0 | yes | How opaque windows without the focus are; 1 leaves them as they are. |
| `blur` | number | `0` | 0 to 64, logical pixels | yes | Blur behind translucent windows (σ); 0 is off. |
| `blur_tint` | number | `0` | 0.0 to 1.0 | yes | How much the blur behind windows is tinted with `blur_tint_color`. |
| `blur_tint_color` | string | unset | "#rrggbb" | yes | The blur's tint; the palette's `surface` when unset. |
| `corner_radius` | number | `0` | 0 to 64, logical pixels | yes | Every window's corners cut round (drawn only: clicks in a corner still reach the window); 0 is square. |
| `corner_radius_free` | number | unset: as `corner_radius` | 0 to 64, logical pixels | yes | The corner radius of a free window (floating, or any window in stacking mode). |
| `shadow` | boolean | `false` | true or false | yes | A shadow under every window. |
| `shadow_radius` | number | `24` | 0 to 128, logical pixels | yes | How far the shadow reaches. |
| `shadow_offset` | array | `[0, 6]` | [x, y], logical pixels | yes | Where the shadow falls. |
| `shadow_color` | string | unset | "#rrggbb" | yes | The shadow's colour; black when unset. |
| `shadow_opacity` | number | `0.45` | 0.0 to 1.0 | yes | The shadow's opacity. |
| `shadow_active` | number | `1.25` | 1.0 to 2.0 | yes | The focused window's shadow is this much larger and darker. |
| `shadow_spread` | number | `0` | 0 to 64, logical pixels | yes | How much the shadow's shape is grown before it is blurred. |
| `shadow_focused` | table | unset | `radius` (0 to 128), `offset` ([x, y]), `opacity` (0 to 1), `spread` (0 to 64), `color`; each optional | yes | The focused window's shadow: what it sets takes the place of the plain shadow's values (and of `shadow_active`'s growth). |
| `shadow_free` | table | unset | as `shadow_focused` | yes | A free window's shadow (floating, or any window in stacking mode) while it does not have the focus. |
| `shadow_cast` | table | unset: no mark | as `shadow_focused` | yes | The mark of a window shared on its own (a screen cast or a recording of it, as limen says): drawn in place of its shadow, also where it has none. Yours to set: a look may not suggest it. |
| `inactive_dim` | number | `0` | 0.0 to 1.0 | yes | How much windows without the focus are dimmed towards `dim_color`; 0 is off. |
| `dim_color` | string | unset | "#rrggbb" | yes | The dim's colour; the palette's `surface` when unset. |
| `fullscreen` | boolean | `false` | true or false | yes | Effects on full-screen windows too. Off, a full-screen window is shown as it is (and may be scanned out directly). |
| `shader` | string | `""` | a path to a WGSL file (`~` is your home folder); empty: none | yes | A window shader every window is drawn through: `fn window_effect(coords: vec2<f32>, w: WindowEffect) -> vec4<f32>`, reading the window with `window_picture(coords)`; the limits of material shaders. One that limen refuses, or that takes more than 6 ms of a frame, is switched off with a notification. |
| `shader_animated` | boolean | `false` | true or false | yes | The shader uses `w.time`: frames keep coming while a window using it is shown, none otherwise. |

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
| `position` | string, list of two integers, or table | unset | "centre" (or "center"), `[x, y]` from the top-left corner of the usable area, or `{ corner = "bottom-right", x = 24, y = 24 }`: that corner of the window `x` and `y` pixels in from the same corner of the usable area (`top-left`, `top-right`, `bottom-left`, `bottom-right`), kept inside it | yes, for windows that open afterwards | Where the free geometry sits. |
| `workspace` | integer | unset | 1 or more | yes, for windows that open afterwards | The workspace on the output, counting from 1. Past the last one, the empty workspace at the end. |
| `output` | string | unset | not empty; a connector name such as "DP-1" | yes, for windows that open afterwards | The output, by connector name. If no output has that name the rule's `workspace` (if any) applies on the focused output, and without a `workspace` the window opens where it would have. A dialog opens on its parent's workspace whatever the rules say. |
| `column_width` | number | unset | 0.1 to 1.0 | yes, for windows that open afterwards | Width of the window's column, as a fraction of the usable width. |
| `fullscreen` | boolean | unset | true or false | yes, for windows that open afterwards | Open fullscreen. |
| `maximized` | boolean | unset | true or false | yes, for windows that open afterwards | Open maximized. |
| `focus` | boolean | unset | true or false | yes, for windows that open afterwards | `false`: the window does not take focus when it opens. |
| `opacity` | number | unset | 0.0 to 1.0 | yes, for windows that open afterwards | How opaque the window is. |
| `layout` | string | unset | "master-stack", "monocle", "grid", "spiral" or "dwindle" ("columns": leaves it as it is) | yes, for windows that open afterwards | The tiling layout of the workspace the window opens on, when it is the first window there (shown in tiling mode; the mode stays). |
| `always_on_top` | boolean | unset | true or false | yes, for windows that open afterwards | Keep the window above the others. |
| `all_workspaces` | boolean | unset | true or false | yes, for windows that open afterwards | Show the window on every workspace of its monitor. |
| `snap` | string | unset | "left", "right", "top-left", "top-right", "bottom-left", "bottom-right" or "maximize" | yes, for windows that open afterwards | Open the window snapped to that part of the usable area (this becomes its free geometry). |
| `inactive_opacity` | number | unset | 0.0 to 1.0 | yes, at the next update, for every window it matches | The window's opacity while another window has the focus, over `[effects] inactive_opacity`. |
| `blur` | number | unset | 0 to 64, logical pixels | yes, at the next update, for every window it matches | Blur behind the window (seen where it is translucent), over `[effects] blur`. |
| `corner` | number | unset | 0 to 64, logical pixels | yes, at the next update, for every window it matches | The window's corner radius, over `[effects] corner_radius`. |
| `shadow` | boolean | unset | true or false | yes, at the next update, for every window it matches | A shadow under the window or none, over `[effects] shadow`. |
| `dim` | number | unset | 0.0 to 1.0 | yes, at the next update, for every window it matches | How much the window is dimmed while another window has the focus, over `[effects] inactive_dim`. |
| `shader` | string | unset | a path to a WGSL file (`~` is your home folder); empty: none | yes, at the next update, for every window it matches | A window shader for the window, over `[effects] shader` (see `[effects] shader`). |
| `shader_animated` | boolean | unset | true or false | yes, at the next update, for every window it matches | The rule's shader uses its time. |
| `override_redirect` | boolean | unset | true or false | yes, at the next update, for every window it matches | Effects also on the windows the rule matches that place themselves (X11 tooltips and menus), which get none otherwise. |
| `look` | string | unset | a look's id | yes, at the next update | Written by Settings on a rule a look suggested and you accepted: such a rule never applies to a password, polkit or secret prompt or a screen-sharing picker, and it is taken out of the file when another look is applied. Delete the key to keep the rule as your own. |
| `secret` | boolean | unset (the default list marks the password managers' windows) | true or false | yes, at the next update, for every window it matches | Never shown to plugins: a plugin's window thumbnail of it is a blank plate with the app's icon, and it counts as grey in the screen's colours a plugin may hear. In screenshots, recordings and screen sharing it is a plain grey plate (limen.toml `[capture] hide_secret`). Password, polkit and secret prompts and the screen-sharing pickers are kept from plugins anyway. KeePassXC, Bitwarden, 1Password, GNOME's Secrets, Passwords and Keys and KDE's KWallet Manager are secret unless a rule says `secret = false` for them, also when a `[[rules]]` of your own replaced the default list. |

#### `[rules[].tint]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `color` | string | unset | "#rrggbb" | yes, at the next update, for every window it matches | The colour mixed into the window; the palette's `accent` when unset. |
| `amount` | number | `0` | 0.0 to 1.0 | yes, at the next update, for every window it matches | How much of `color` is mixed in. |
| `saturation` | number | `1` | 0.0 to 4.0 | yes, at the next update, for every window it matches | The window's saturation: 0 grey, 1 as drawn. |
| `brightness` | number | `1` | 0.0 to 4.0 | yes, at the next update, for every window it matches | The window's brightness: 0 black, 1 as drawn. |

#### `[frames]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `enabled` | boolean | `true` | true or false | yes | `false`: no window gets a frame from metator, and `[[frames.rules]]` are not consulted. |
| `tiled` | string | `"border"` | "border", "title" or "none" | yes | What the frame of a tiled window shows: the border only, border and title bar, or nothing. |
| `free` | string | `"title"` | "title", "border" or "none" | yes | What the frame of a free window (floating, or any window in stacking mode) shows: border and title bar, the border only, or nothing (moved with Super and a drag; its menu with the `window-menu` action). |
| `title_height` | integer | `32` | 16 to 96, logical pixels | yes | Height of the title bar. It also grows with `font_size`. |
| `buttons` | string | `":minimize,maximize,close"` | `"LEFT:RIGHT"`: each side a comma list of `close`, `maximize`, `minimize`, left to right; either side may be empty; each button at most once; spaces round a name are allowed | yes | Which title bar buttons there are and where. `"close:"` puts only a close button on the left; `":"` has none. |

#### `[switcher]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `windows` | string | `"workspace"` | "workspace" or "all" | yes | The windows Alt+Tab lists: the focused output's shown workspace's, or every window on every workspace and output (choosing one on another workspace shows it); the one focused last first. |

#### `[[frames.rules]]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `app_id` | pattern | - | a glob or `/regex/`. At least one of `app_id` and `title` is required | yes | As in `[[rules]]`. |
| `title` | pattern | - | a glob or `/regex/` | yes | As in `[[rules]]`. |
| `frame` | boolean | - | true or false (required) | yes | `true`: a frame even if the window would rather draw its own. `false`: no frame from metator. Every matching rule applies in the order written; the last one decides. |

<!-- END GENERATED: settings metator.toml -->

The default bindings are the table in chapter 5; `victi-config defaults metator` prints them as `[[bindings]]` entries. The default pointer bindings are `Super+MouseLeft` = `move-window` and `Super+MouseRight` = `resize-window`.

**Layouts, snapping and named workspaces** (`[layout]`, `[stacking]`, `[[workspaces]]`, and the `layout`, `always_on_top`, `all_workspaces` and `snap` keys of a rule) are read from the file and apply live. A change to `[layout] default` is taken by the empty workspace at the end of each monitor; a workspace that already has a layout keeps it. `[stacking]` changes apply from the next drag.

A sample, with the three kinds of table:

```toml metator.toml
version = 1

[layout]
default = "columns"
cycle = ["columns", "master-stack", "monocle"]

[layout.master_stack]
ratio = 0.6
orientation = "right"

[stacking]
magnet = 0

[[workspaces]]
name = "web"
layout = "monocle"
```

A named workspace is made at the top of its monitor and stays when it is empty. `focus-workspace` with `workspace = "web"` shows it. If you write a `[[bindings]]` entry for `set-layout` or `focus-workspace`, remember that your list replaces the default one.

Scripts in `~/.config/victi/metator/*.luau` are not part of `metator.toml` (chapter 8).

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

*Generated by `docs/manual/tools/gen-settings.py` from `victi-config/defaults/limen.toml` and `src/schema/` (sources 889b235b21d1a00f: a hash of every file the script reads). The default column is read from the default file; type, allowed values and "applies" were written by hand from the schema and the parts' code (`tools/settings-meta.toml`).*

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
| `primary` | boolean | `false` | true or false; at most one entry | yes | The main monitor: where things go that belong to no monitor yet (a window before the window manager places it, a bar that names no monitor, the first workspace). Without one, the monitor at the layout's origin (0, 0) is the main one. |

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
| `workspace` | string | `"slide"` | "slide", "fade", "none", "look" | yes, from the next switch | How switching workspace looks: the two workspaces' windows slide as one sheet in the direction of the switch, cross-fade, or change at once. They move with the spring above; the bar, panels, the wallpaper and windows on all workspaces stay still. `"look"`: drawn by the `workspace` effect of the look in use, the slide when it has none; applying a look with such an effect sets it where the look's `[style.motion]` says nothing. At once with `enabled = false` or reduced motion. A look may set it (`[style.motion] workspace`). Settings: Appearance, Motion, "Switching workspace". |
| `effects` | table: one key per hook | every hook `"look"` | keys `open`, `close`, `resize`, `minimize`, `restore`, `to_workspace`, `focus`, `lock`, `unlock`, `move`, `post`; each `"look"` or `"builtin"` | yes, from the next effect | `[motion.effects]`: per hook, whether the effect of the look in use (or of an enabled plugin allowed window effects) draws it, `"look"`, or limen's own, `"builtin"`: nothing for most hooks, the stretched new picture for `resize`, the fade for `unlock`. `"look"` draws limen's own too when the look has no effect for the hook. The workspace switch is chosen by `workspace` above. Your own `[motion.shaders]` come before the look's for open, close and resize. Settings: Appearance, "Look effects". |
| `look_effects` | string | unset: no look effects | the path of a plan file | yes | Written by the shell when it applies a look: the file, `$XDG_STATE_HOME/victi/effects/HASH.toml`, that says what the effects of the look (and of enabled plugins allowed window effects) resolve to, which limen and metator read. Not for editing by hand. A plan that cannot be read is said in limen's log, and the look's effects are not used. |

#### `[motion.shaders]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `open` | string | unset: no shader | a WGSL file (relative to `~/.config/victi/`, `~/...` or absolute), or WGSL itself (a value with a newline or a `{`); at most 64 KiB | yes, from the next window that opens; a changed file is read again then | A shader that draws windows as they open (section 7.18). One that cannot be used leaves the built-in look and is reported in limen's log and on the Appearance page of Settings. |
| `close` | string | unset: no shader | as `open` | yes, from the next window that closes | A shader that draws windows as they close, from a picture of the window taken as it goes. |
| `resize` | string | unset: no shader | as `open` | yes, from the next resize | A shader that draws a window changing size from its old picture and its new one. It follows the window's spring, so it has no duration of its own; not while you resize with the pointer. |
| `open_duration` | integer | `250` | 50 to 5000, milliseconds | yes, from the next window that opens | How long the opening shader runs. |
| `close_duration` | integer | `200` | 50 to 5000, milliseconds | yes, from the next window that closes | How long the closing shader runs. |
| `open_curve` | string or array | `"ease-out"` | "linear", "ease", "ease-in", "ease-out", "ease-in-out", `[x1, y1, x2, y2]` (a cubic Bézier: x within 0 to 1, y within -2 to 3), or "spring" (the spring above; the duration is then the spring's) | yes, from the next window that opens | How the opening shader's progress runs from 0 to 1. A curve whose y goes past 1 overshoots: the shader sees that in `progress_raw`. |
| `close_curve` | string or array | `"ease-out"` | as `open_curve` | yes, from the next window that closes | How the closing shader's progress runs from 0 to 1. |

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

#### `[capture]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `hide_secret` | boolean | `true` | true or false | yes, from the next frame | Secret windows (the password managers, password and polkit prompts, and windows a rule marks `secret`) are a plain grey plate in every screenshot, recording and screen share, of the whole screen or of the window; on the screen they stay as they are. `false` shows them in captures too. Settings, Privacy. |

<!-- END GENERATED: settings limen.toml -->

Notes:

- **Command-line flags win over the file**, also after a reload: `--scale`, `--drm-mode`, `--high-contrast`, `--no-tap`, `--natural-scroll`, and the `XCURSOR_THEME` and `XCURSOR_SIZE` environment variables. `victi-session` passes none of these on its own.
- **limen reads `victi.toml` too**: `reduced_motion` and `high_contrast`, live.
- **libinput settings** (`[input.pointer]`, `[input.touchpad]`) are applied on a console session. Inside another desktop, that desktop does the input. There is no setting per device: one `[input.pointer]` for all mice, one `[input.touchpad]` for all touchpads.
- **A touch screen** is mapped onto the primary monitor (the `primary` entry above). limen cannot tell yet which monitor it belongs to.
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

*Generated by `docs/manual/tools/gen-settings.py` from `victi-config/defaults/shell.toml` and `src/schema/` (sources 889b235b21d1a00f: a hash of every file the script reads). The default column is read from the default file; type, allowed values and "applies" were written by hand from the schema and the parts' code (`tools/settings-meta.toml`).*

#### Top of the file

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `version` | integer | `2` | 2, or 1 for a file from VictiDE 0.2.4 and older | - | The schema version. In a file of version 1 `[bar] height` was the bar's whole height: it is read as it was meant (40 as the new default 30, another height as 16 less), and so are the dock's old defaults `icon_size = 48`, `magnification = 1.6`, each with a note in `victi-config check`; Settings writes the file as version 2 when it changes one of them. |

#### `[bar]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `enabled` | boolean | `true` | true or false | yes | `false`: no bar. |
| `position` | string | `"top"` | "top" or "bottom" | yes | The edge the bar sits on. |
| `height` | integer | `30` | 16 to 256, logical pixels | yes | The height of the bar's islands. They float 8 px from the edge, and the bar keeps that and 8 px either side from the windows (46 px at 30). It grows when the text needs more (twice the body text). |
| `outputs` | string or list of strings | `"all"` | "all", or a non-empty list of connector names without empty names | yes | Which outputs get a bar. |
| `modules_left` | list of strings | `["workspaces", "title"]` | any of `workspaces`, `title`, `clock`, `tray`, `battery`, `network`, `volume`, `night_light`; a module may appear once in all three lists together | yes | Left side, in order. A file that sets one side keeps the defaults of the sides it does not set, so moving a module also means emptying its old side (`[]` is allowed). |
| `modules_center` | list of strings | `["clock"]` | as `modules_left` | yes | The middle. |
| `modules_right` | list of strings | `["tray", "night_light", "network", "volume", "battery"]` | as `modules_left` | yes | Right side, in order. |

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
| `terminal` | list of strings | `[]` | empty, or a list whose first word is not empty | yes | Empty: launcher and dock entries that run in a terminal (`Terminal=true`) open in the default terminal (`xdg-terminals.list`, chosen on Settings' Default apps page), through `victi-shell terminal`. Otherwise the program and its arguments for them; the entry's command is added after them. |

#### `[launcher.files]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `enabled` | boolean | `true` | true or false | yes | The launcher finds files by name too, from the shell's own index of the folders below (in `~/.cache/victi-shell/files.idx`, readable by you alone; nothing leaves the computer). `false`: no index, no folder read, the index file removed. |
| `user_folders` | boolean | `true` | true or false | yes | Your own folders (Desktop, Documents, Downloads, Music, Pictures, Videos, wherever `~/.config/user-dirs.dirs` puts them) all the way down, and the home folder itself to `home_depth`. |
| `home_depth` | integer | `2` | 0 to 8 | yes | How many levels of the home folder itself are searched with `user_folders`: 2 is what is in it and in the folders directly in it; 0 leaves it out. |
| `folders` | list of strings | `[]` | full paths, or paths starting with `~/` | yes | More folders, searched all the way down. Another disk or a network folder is entered only when listed here. |
| `exclude` | list of strings | `["node_modules", "target", "__pycache__", ".git", ".hg", ".svn", "venv", ".venv", "Cache", "cache", "*.pyc", "*.o", "*.class", "*.swp", "*~", "*.tmp", "*.part", "*.crdownload"]` | non-empty glob patterns | yes | Names left out, with everything under a folder of such a name: `*` any letters, `?` one; a pattern with a `/` is matched against the whole path (`~/` is the home folder, `**` crosses folders). A list written here replaces the default one. A folder holding a file named `.noindex`, or a `CACHEDIR.TAG`, is left out too. |
| `hidden` | boolean | `false` | true or false | yes | Names that start with a dot too. |
| `max_files` | integer | `500000` | 1000 to 10000000 | yes | At most this many files and folders are kept in the index (about 45 bytes of memory each). |
| `locate` | boolean | `false` | true or false | yes | Also ask `plocate`, where it is installed, for files of the home folder outside these folders (its list is the system's, made once a day; slow on a large disk, so its rows come after the index's). |

#### `[launcher.rates]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `enabled` | boolean | `false` | true or false | yes | A look's launcher that converts money (Vitrum's: `100 usd in eur`, `5000 ₽ in eur`) may be told the daily exchange rates of the central bank `source` names: the shell asks for the whole day's table (https, 10 s at most, 64 KiB at most, through `curl`), at most once every 6 hours while this is true and such a launcher runs, keeping it in `~/.cache/victi-shell/rates-SOURCE.json`. Nothing you type is sent. Off: nothing is asked, and Vitrum's launcher says that conversion is off. |
| `source` | string | `"ecb"` | `"ecb"` or `"cbr"` | yes | Whose table, never an address: `ecb`, the European Central Bank's reference rates (ecb.europa.eu: the euro and 30 other currencies), or `cbr`, the Bank of Russia's official rates (cbr.ru: the rouble and 54 others, among them the hryvnia, the tenge, the lari and the dram). Each is kept apart; two currencies of the table convert through its base (the euro, the rouble). |

#### `[dock]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `enabled` | boolean | `true` | true or false | yes | `false`: no dock. |
| `outputs` | "all" or list of strings | `"all"` | `"all"`, or a non-empty list of output names | yes | Which monitors get a dock, as `[bar] outputs`. Each dock shows the windows of its own monitor. |
| `pinned` | list of strings | `[]` | desktop file ids (the file name without `.desktop`; a written `.desktop` is dropped), no `/`, no spaces, none twice | yes | The programs kept in the dock, in order. The dock's menu (Options, Keep in Dock or Remove from Dock), `victi-shell msg dock pin\|unpin\|move` and Settings edit it, keeping your comments. |
| `icon_size` | integer | `44` | 24 to 128, logical pixels | yes (the docks start again) | An icon's size at rest. A monitor too narrow for them all gets smaller ones, down to 24, then the last are left out. |
| `magnification` | float | `1.4` | 1.0 to 2.5 | yes (the docks start again) | How much the icon under the pointer grows; its neighbours less. 1.0 is off; reduced motion turns it off too. |
| `hide` | string | `"under-windows"` | `"under-windows"`, `"always"`, `"never"` | yes | `under-windows`: shown while no window covers it, otherwise slid below the edge until the pointer is held at the bottom edge. `always`: only then. `never`: always shown, and windows keep its strip free. A full-screen window hides it in every case. |
| `launcher_button` | boolean | `true` | true or false | yes | The button that opens the launcher, first in the dock. |

#### `[lock]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `idle_after` | integer | `300` | 0 to 86400, seconds | yes (read before each wait) | Lock after this long without input; 0 never. The lock program's `--idle-after` option wins over it. |
| `monitors_off_after` | integer | `600` | 0 to 86400, seconds | yes (read before each wait) | Power the monitors off after this long without input, counted like `idle_after` (with the defaults: locked at 5 minutes, dark at 10); 0 never. Any key, click or motion wakes them; a video that keeps the screen awake keeps them on. The lock program's `--monitors-off-after` option wins over it. |
| `pam_service` | string | `"victi-lock"` | a file name in `/etc/pam.d`: letters, digits, `-`, `_`, `.`, not starting with a dot, at most 255 bytes | at start of victi-lock (restart it) | The PAM service that checks your password. victi-lock takes only `victi-lock`, `login`, `system-auth`, `system-local-login` or `common-auth` (and only if PAM has a file for it); any other name is ignored with a line in the log and `victi-lock` is used. If that file is missing, victi-lock uses `login`. |
| `lock_before_sleep` | boolean | `true` | true or false | at start of victi-lock (restart it) | Lock before the system suspends or hibernates. |
| `keep_warm` | integer | `60` | 0 to 3600, seconds | at start of victi-lock (restart it) | After an unlock, keep the lock screen ready on the graphics card this long, so a lock soon after shows sooner; 0 lets go of it at once. The lock program's `--keep-warm` option wins over it. |
| `follow_look` | boolean | `true` | `true`, `false` | at start of victi-lock (restart it) | The applied look may give the lock screen its face: everything around the password field. The field, the password check and the keyboard stay the lock's own. Off: the lock's own face always. |
| `media_title` | boolean | `false` | `true`, `false` | at start of victi-lock (restart it) | A look's face on the lock screen may show the title of what plays. Off, it is told only whether something plays. |

#### `[wallpaper]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `enabled` | boolean | `true` | true or false | yes | Draw a wallpaper. Off: limen's plain background shows. |
| `mode` | string | `"default"` | "default", "generated", "picture" or "color" | yes | `default`: VictiDE's own picture, Tide (`share/victi/wallpapers/victi-tide.png`, found by the shell where it is installed, so no path is written), fitted as `fit` says; where it is not installed, the gradient, with a line in the log. `generated`: the shell's own soft gradient in the accent's family (dark or light with the scheme, flat in high contrast). `picture`: the file at `path`; the other two pictures that come with VictiDE are `victi-blinds.png` and `victi-light.png` in the same folder (Settings offers all three). `color`: the plain colour `color`. A file without `mode` gets `default`; one that says `generated` keeps the gradient. |
| `path` | string | `""` | a file name; a leading `~` is the home directory | yes | The picture for `mode = "picture"`. A picture that is missing or unreadable is reported by the shell when it shows it, not when the file is read. |
| `fit` | string | `"cover"` | "cover", "contain", "center" or "tile" | yes | How a picture (the default one too) fills a monitor. `cover`: the whole monitor, the picture cut to its shape. `contain`: the whole picture. `center`: its own pixels in the middle. `tile`: its own pixels, repeated. |
| `color` | string | `"#1e2127"` | "#rrggbb" | yes | The colour of `mode = "color"`. |
| `background` | string | `""` | "#rrggbb", or empty | yes | What lies round a `contain`ed or `center`ed picture. Empty: the picture's own mean colour, a little darker. |
| `span` | boolean | `false` | true or false | yes | Lay one picture across every monitor that has no choice of its own, each showing its part. |
| `login_screen` | boolean | `true` | true or false | yes | Show the first monitor's wallpaper on the login screen and the lock too: a smaller copy (or the name of VictiDE's own picture, or the colour) is published where the login screen can read it, so it is seen before anyone logs in. False keeps it to the desktop. |

#### `[wallpaper.outputs.NAME]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `mode` | string | `"default"` | "default", "generated", "picture" or "color" | yes | One monitor's own choice, by connector name (`[wallpaper.outputs.DP-1]`). It has the keys `mode`, `path`, `fit`, `color` and `background`; a key it leaves out takes the default, not the value of `[wallpaper]`. |
| `path` | string | `""` | as `wallpaper.path` | yes | As `wallpaper.path`, for this monitor. |
| `fit` | string | `"cover"` | as `wallpaper.fit` | yes | As `wallpaper.fit`, for this monitor. |
| `color` | string | `"#1e2127"` | "#rrggbb" | yes | As `wallpaper.color`, for this monitor. |
| `background` | string | `""` | "#rrggbb", or empty | yes | As `wallpaper.background`, for this monitor. |

#### `[osd]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `enabled` | boolean | `true` | true or false | yes | The small card that shows the volume, the microphone, the backlight and the keyboard's layout and locks. |
| `timeout_ms` | integer | `1600` | 100 to 60000 | yes | How long the card stays after the last change, in milliseconds. |
| `step` | integer | `5` | 1 to 25 | yes | How many per cent a volume or brightness key moves. |

#### `[session]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `enabled` | boolean | `true` | true or false | yes | The session menu (lock, log out, suspend, hibernate, restart, power off). |
| `countdown` | integer | `10` | 1 to 300, seconds | yes | Seconds before log out, restart and power off go ahead on their own. |
| `lock_command` | list of strings | `["victi-lock"]` | non-empty; the first word is not empty | yes | The program and its arguments that lock the screen. |
| `actions` | list of strings | `["lock", "logout", "suspend", "hibernate", "reboot", "poweroff"]` | any of `lock`, `logout`, `suspend`, `hibernate`, `reboot`, `poweroff` | yes | The actions the menu offers. The others are dimmed (hibernate is not shown) and refused by `victi-shell msg session ACTION`. |

#### `[screenshot]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `enabled` | boolean | `true` | true or false | yes | The screenshot tool. |
| `folder` | string | `""` | a path; a leading `~` is the home directory, a relative name lies under it | yes | Where pictures are saved. Empty: `$XDG_PICTURES_DIR/Screenshots`, else the pictures folder of `user-dirs.dirs`, else `~/Pictures/Screenshots`. Created when needed. |
| `file_name` | string | `"Screenshot_%Y-%m-%d_%H-%M-%S.png"` | a strftime pattern in local time, ending in `.png`, with no `/` | yes | The file's name. `-2`, `-3` and so on are added when the name is taken. |
| `copy` | boolean | `true` | true or false | yes | Put the picture on the clipboard. |
| `notify` | boolean | `true` | true or false | yes | Say with a notification that it is saved (a failure is always said). |

#### `[clipboard]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `enabled` | boolean | `true` | true or false | yes | The clipboard history. It is kept in memory only, and never holds what a password manager marks secret. |
| `max_entries` | integer | `50` | 1 to 1000 | yes | Entries kept; the oldest go first. |
| `max_bytes` | integer | `67108864` | 1048576 to 1073741824, bytes | yes | All entries together. |
| `clear_on_lock` | boolean | `true` | true or false | yes | Forget the history when the session locks. |
| `keep_pictures` | boolean | `true` | true or false | yes | Keep pictures too. Off keeps text only. |

#### `[player]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `enabled` | boolean | `true` | true or false | yes | The full-screen player (`Super+Alt+M`): what plays now, over its own cover. |
| `lyrics` | boolean | `false` | true or false | yes | Synced lyrics from lrclib.net. Off by default. On, the artist, title, album and length of what plays are sent there while the player is open (nothing else), and the answers are kept in `~/.cache/victi-shell/lyrics`. Off, nothing is asked. |
| `spectrum` | boolean | `true` | true or false | yes | The spectrum of what plays along the player's bottom edge. Off, the player does not listen to the sound at all. |
| `bands` | integer | `24` | 8 to 48 | yes | How many bands the spectrum has. |

#### `[night_light]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `enabled` | boolean | `false` | true or false | yes | The night light: a warmer screen at night, on every monitor (also one plugged in later), through the monitors' gamma ramps. Screenshots and screen sharing are not tinted. The bar's switch and `victi-shell msg night-light` change it for the moment. |
| `temperature` | integer | `4000` | 2500 to 6500, kelvin | yes | The colour temperature at night. Lower is warmer; 6500 is no tint. |
| `schedule` | string | `"times"` | `"times"` or `"manual"` | yes | `"times"`: from `from` to `to` every day, on the local clock. `"manual"`: always on while `enabled`. There is no sunset or location schedule. |
| `from` | string | `"21:00"` | `"HH:MM"`, 24 hours (`"7:00"` is read too); must differ from `to` while `schedule = "times"` | yes | When the evening fade begins, local time. |
| `to` | string | `"07:00"` | as `from` | yes | When the morning fade begins, local time. A night may cross midnight (the default does). |
| `transition` | integer | `20` | 0 to 120, minutes | yes | How long each fade lasts; 0 changes at once. A fade never lasts longer than the part of the day it begins. |

#### `[widgets]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `enabled` | boolean | `true` | true or false | yes | The desktop widgets. On by default with none on the desktop: a monitor without widgets runs nothing for them. False hides every widget and keeps where they are. |
| `grid` | integer | `8` | 1 to 64 | yes | The step, in logical pixels, a moved widget lands on; it also lines up with the edges of the widgets beside it (within 12 px, or 16 px apart). 1: no grid. |

#### `[widgets.weather]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `enabled` | boolean | `false` | true or false | yes | The weather widget may ask Open-Meteo (open-meteo.com) for the weather of `location`, every 30 minutes while a weather widget is shown (https, 10 s at most, through `curl`), keeping the answer in `~/.cache/victi-shell/weather.json`. Nothing is asked until this is true **and** a location is written. |
| `location` | string | `""` | a town (`"Berlin"`, looked up through Open-Meteo's place search) or `"latitude, longitude"` | yes | Where the weather is for, as typed: never found out by itself. |
| `units` | string | `"metric"` | `"metric"` (°C, km/h) or `"imperial"` (°F, mph) | yes | How the weather says its figures. |

#### `[[widgets.item]]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `id` | string | none: each `[[widgets.item]]` has one | 1 to 64 letters, digits, `-`, `_`; unique | yes | What the edit mode and `victi-shell msg widgets remove ID` name it by. The shell writes `[[widgets.item]]` itself (the edit mode, `msg widgets`, Settings), keeping the file's comments. |
| `type` | string | none | `clock`, `analog`, `calendar`, `moon`, `media`, `visualizer`, `volume`, `battery`, `network`, `devices`, `notifications`, `workspaces`, `keyboard`, `nightlight`, `note`, `shortcuts`, `system`, `monitor`, `netspeed`, `disks`, `processes`, `weather` | yes | What it is. A type this version does not know is kept and shown as a plate that says so. |
| `output` | string | none | a monitor's make and model (`"Dell Inc. DELL U2720Q"`), with its connector when two of one kind are plugged in, a connector (`"DP-1"`), or `"*"` | yes | The monitor whose desktop it is on; by make and model it follows the monitor to another connector. `"*"`: on every monitor's desktop, at the same place on each. |
| `x` | integer | none | -100000 to 100000 | yes | Logical pixels from the monitor's left edge; the shell keeps the widget on its monitor whatever this says. |
| `y` | integer | none | -100000 to 100000 | yes | Logical pixels from the monitor's top edge. |
| `size` | string | `"m"` | `"s"` (2 × 2 cells), `"m"` (4 × 2), `"l"` (4 × 4), `"xl"` (6 × 4), as the type allows; a cell is 72 px, 16 between two | yes | A size the type does not come in is its default size. |
| `w` | integer | none | 120 to 4096, with `h` | yes | A free width in logical pixels, which a look whose editor sizes widgets freely writes (with `size` the size class it falls in). A look that sizes by class alone uses `size` and keeps it. |
| `h` | integer | none | 80 to 4096, with `w` | yes | A free height in logical pixels; `w` and `h` are written both or neither. |
| `options` | table | none | switches, integers, words and lists of words | yes | What it shows: `seconds` and `date` (clock), `seconds` (analog clock), `monday` (calendar), `mirror` (visualizer), `apps` (shortcuts: desktop ids; without them the dock's kept programs), `count` (top processes, 3 to 8). An option of another kind is its default; one a type does not know is kept. |

#### `[shell]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `host` | boolean | `true` | true or false | yes | Run the scenes in two shared `scaena host` processes. Off: a process for each scene (slower to start; a crash takes down one scene only). The environment variable `VICTI_SHELL_HOST=on\|off` overrides it. |

#### `[polkit]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `agent` | boolean | `true` | true or false | yes | The shell's own polkit authentication agent: the dialog that asks for a password when a program needs an administrator's (pkexec, mounting, system settings). It stays passive while another agent holds the session and takes over when that one goes. Off: the shell runs none (chapter 4, "Authorisation dialogs"). |

#### `[welcome]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `show` | boolean | `true` | true or false | yes (for the next session start) | The welcome tour shows by itself on the first login, once: it is not shown again after it was finished or skipped (the marker `$XDG_STATE_HOME/victi-shell/welcome-done`). Off: never by itself; the launcher's "Welcome tour", Settings' About page and `victi-shell msg welcome open` still open it (chapter 4, "The first login: the welcome tour"). |

#### `[network]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `agent` | boolean | `true` | true or false | yes | The shell's network dialog as NetworkManager's secret agent: it asks for a Wi-Fi or VPN password when a network is joined. It leaves that to nm-applet while nm-applet runs, and takes it back when it quits. Off: the shell asks for none, and joining a new secured network needs another agent (chapter 4, "Networks and Bluetooth"). |

#### `[bluetooth]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `agent` | boolean | `true` | true or false | yes | The same dialog as BlueZ's default pairing agent: a device that pairs by itself, or a paired untrusted one that wants a service, asks here. It leaves that to blueman-applet while blueman-applet runs. |

#### `[updates]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `check` | boolean | `false` | true or false | yes | Count the pending updates: an arrow and the number in the bar's status island, a sheet that lists them, Update… and Later. Off by default: the default `command` asks your mirrors. Never counts on a metered connection or on a battery below 20 % (chapter 4, "Updates"). |
| `interval` | integer | `6` | 1 to 168 (hours) | yes | Hours between two counts. The first is a minute after the session starts when the last one is older than this. |
| `command` | list of strings | `["checkupdates"]` | not empty; never `sudo`, `doas`, `pkexec`, `su` or `run0` first | yes | What counts them: a program printing a line an update (`name old -> new`, as pacman-contrib's `checkupdates` prints them), exiting 0 with some and 2 with none. Run as you, at the lowest priority, for at most ten minutes. |
| `aur_command` | list of strings | `[]` | empty, or a command | yes | A second count, for the AUR: an AUR helper's, such as `["paru", "-Qua"]`. Its failure leaves the system's count standing. |
| `action` | list of strings | `["victi-shell", "terminal", "--", "victi-shell", "hold", "--", "sudo", "pacman", "-Syu"]` | not empty; never `sudo`, `doas`, `pkexec`, `su` or `run0` first | yes | What the bar's Update… runs: by default the default terminal (`victi-shell terminal`) with `sudo pacman -Syu` in it, where you read pacman and type your password; once pacman ends the terminal says its exit status and stays open until you press a key (`victi-shell hold`). The count is taken again once it ends. |

#### `[components.NAME]`

| Key | Type | Default | Allowed | Applies | What it does |
|---|---|---|---|---|---|
| `enabled` | boolean | `true` | true or false | yes | Whether this extra scene runs. |
| `scene` | string | - | not empty; the path of a scene file. Required. The name is letters, digits, `-`, `_` | yes | An extra scene the shell's supervisor starts and restarts, for example a desktop widget. The path is not checked when the file is read. |

<!-- END GENERATED: settings shell.toml -->

Notes:

- **Modules** are `workspaces`, `title`, `clock`, `tray`, `battery`, `network`, `volume`, `night_light` (the night light's switch). The notification bell and the capture mark always sit at the far end of the right side. A module whose data source is missing takes no room.
- **The built-in features** (`[wallpaper]`, `[osd]`, `[session]`, `[screenshot]`, `[clipboard]`) are on by default, each with its own `enabled`; `[night_light]` is off by default (chapter 4, "The night light"). They are not `[components]`: turn one off with its own `enabled = false`. The keys that open them are in chapter 5 (`Print`, `Super+Shift+S`, `Super+Escape`, `Super+V`, the volume and backlight keys).
- **The wallpaper** can also be set from a terminal, over the file, until the next edit of `[wallpaper]`: `victi-shell msg wallpaper set PATH`, and `victi-shell msg wallpaper reset` to go back to the file.
- **`[shell] host`**: with `true` (the default) the shell runs its scenes in two shared `scaena host` processes. A crash in one takes its scenes down until the supervisor starts them again, a second or so later.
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
| `indicator` | string | `victi-shell msg bar capture` | A command the portal runs with `on` or `off` when a program starts or stops capturing the screen (it switches the bar's capture mark). `""` runs nothing. |
| `wallpaper` | string | `victi-shell msg wallpaper set` | The command the portal runs when a program sets the wallpaper, with the picture's path and `background`, `lockscreen` or `both`. The default sets the desktop wallpaper for `background` and `both` and refuses `lockscreen`. Its exit status is the answer to the program. |
| `access` | string | `"ask"` | `"ask"` shows the Access dialog; `"deny"` refuses without asking. `"grant"` is allowed only together with `unattended`. |
| `unattended` | boolean | false | **Ask nobody.** Any program can then capture the screen without you knowing. Only for kiosks and tests. |

Environment variables for the same: `VICTI_PORTAL_SOURCE`, `VICTI_PORTAL_SCREENSHOT_DIR`, `VICTI_PORTAL_MAX_FRAMERATE`, `VICTI_PORTAL_NO_DMABUF=1`, `VICTI_PORTAL_ACCESS`, `VICTI_PORTAL_UNATTENDED=1`, `VICTI_PORTAL_INDICATOR`, `VICTI_PORTAL_WALLPAPER`. `VICTI_PORTAL_LOG` sets the log filter (default `info`).

### The settings directory

Every part takes `--config-dir DIR`. Without it, the directory is `$XDG_CONFIG_HOME/victi`, else `~/.config/victi`. victi-portal also reads `VICTI_CONFIG_DIR`. `victi-session --config-dir DIR` passes `DIR` to all parts.

### System-wide

Only the login screen reads `/etc/victi/victi.toml` and `/etc/victi/limen.toml` (chapter 3). The session's parts read your own `~/.config/victi/`, and nothing under `/etc`.

## 6.12 The Settings app

`victi-settings` is a window in which you change these files without writing TOML. It is its own repository (`victi-settings`), and the session does not start it by itself. Where things stand on `main`:

- `just build` and `just install` of victi-session do not build or install it, and `dev/setup.sh` does not clone it. The Arch packages (chapter 3) do include it, as the `victi-settings` package that the `victi` package depends on. From source, build it from its own checkout, next to victi-shell (it uses the shell's `lib/` scenes), with `cargo build --release`, and install it with `./install.sh --prefix /usr`. Its README lists what it needs at run time (a Vulkan driver, `xkeyboard-config`, `fc-list`, `xdg-open` where no default application is chosen, a session bus and victi-portal for the Privacy page).
- **Ways to open it.** The session menu (`Super+Escape`, or the bar's power button) has a Settings tile at its left end. `victi-shell msg settings` opens it, and `victi-shell msg settings displays` opens it on a page (the page names are those of `--list-pages`); if it is already open, that window shows the page instead of a second one opening. When `victi-settings` is not installed, the order says so and a notification does too. The bar has no button for it. Once its desktop entry is installed (`victi-settings.desktop`, `OnlyShowIn=X-victi`, which matches the session's `XDG_CURRENT_DESKTOP=victi:X-victi`) the launcher lists it. To open it with a key, add a binding (writing a `[[bindings]]` list replaces the default list, section 6.1; the Settings app's Shortcuts page, "Add a shortcut for a command", does this for you):

```toml
[[bindings]]
chord = "Super+comma"
action = "spawn"
command = ["victi-settings"]
```

```
victi-settings                       # open, or show the window already open
victi-settings --page displays       # open on a page
victi-settings --list-pages
```

The pages are Appearance (scheme, accent, wallpaper, font, text size, high contrast, reduced motion, cursor, window animations), Displays, Keyboard (layouts, repeat, Num Lock), Mouse and touchpad, Windows (mode, layouts, columns, snapping, named workspaces, frames, focus), Shortcuts, Window rules, Bar and notifications, Screenshots and clipboard, Default apps, Lock and power, Privacy, Advanced and About (VictiDE's version, the version and revision of each part as its binary says it, and a request to restart the session when the running parts are older than the installed ones: chapter 9, "Versions"). Each page edits keys of the files in this chapter, and the Advanced page lists every key victi-config knows, with its value in effect, so a key the other pages do not cover can still be edited there.

How it behaves:

- **It writes valid files only.** Every change is checked with victi-config before it is written, and the message of a refusal appears under the control you changed. Comments, key order and blank lines in your files are kept; a key set back to its default is removed. A file with an error made elsewhere is not written to until you fix it (a banner shows victi-config's message and line). The change is written at once and the parts apply it live, as for a file you edit yourself. Undo (`Ctrl+Z`) puts the file back as it was before the last change.
- **Displays.** Arrange the monitors by dragging them (edges snap, the layout starts at 0, 0) or in words: place one monitor left of, right of, above or below another, or swap two. Each monitor has on or off, resolution and refresh rate (from the modes the compositor lists), scale, rotation and variable refresh rate. **Apply** first has the compositor test the configuration, so that nothing on screen changes when it cannot be shown, then applies it live and asks whether to keep it. Without an answer in 15 seconds (or on Escape or Revert) the previous settings come back. Keeping writes `[[output]]` entries, chosen by make, model and serial where the monitor has one (the connector name where it has no serial), changing the entry that matches rather than adding another. Choosing the **primary display** is saved at once, without the test and the 15 seconds, because limen reads `primary = true` from the file and nothing on screen moves.
- **Keyboard** lists the layouts from the system's xkb registry: add one from a filtered list, reorder, remove, give each a variant, and choose the key that switches (the `grp:` options). With two or more layouts it marks the first, the one shortcuts follow (chapter 5). It also sets the repeat delay and rate, Num Lock, the keyboard model and other xkb options.
- **Shortcuts** shows every binding by purpose, and you press the new keys to change one. Because a `[[bindings]]` list replaces the defaults, the page follows one rule so that nobody loses a default they did not touch:
  - With no `[[bindings]]` list in the file, the page shows the defaults, and the first change (a new key, a removal, a command shortcut) writes the whole default list with that change made.
  - With a list in the file, the list is yours: a change edits only that list. A default it leaves out (you removed it, gave its key away, or it was added to the defaults after you wrote the list) shows as "Not set" with its default key; pressing it binds it again at the end of the list.
  - Giving a key to an action that another one has takes it from the other, which then shows as "Not set".
  - "Reset all shortcuts" removes the lists, so the defaults apply again, including keys added since. Only this page writes the lists: removing a window rule or a named workspace in the app does not.
- **Default apps** chooses the program that opens web links, mail, calendar files, folders, text, documents, archives, pictures, films and music, and the terminal, for every program: it writes `~/.config/mimeapps.list` and `~/.config/xdg-terminals.list`, the freedesktop.org files, not `~/.config/victi/` (chapter 4, "Default applications"). These rows have no undo or reset: choose another program to go back.
- **Privacy** shows which programs are sharing the screen now and the sharing choices the portal remembers, from victi-portal. It needs a session bus and a running portal.
- Search (type anywhere, or `Ctrl+F`), reset to default (`Ctrl+R`), open the file (`Ctrl+E`).

Its own tests run it under a headless limen and metator. It is not part of this repository's end-to-end scenarios, and the project has not tried it on the test machine's console session.

The **Network** and **Bluetooth** pages write no file: they speak to NetworkManager and BlueZ, which keep their own settings (`/etc/NetworkManager/system-connections/`, `/var/lib/bluetooth/`). See chapter 4, "Networks and Bluetooth".

## 6.11 Keeping this chapter true

The block of each file is made by `tools/gen-settings.py` from three inputs:

- the **default** of each key comes from `victi-config/defaults/<file>`: a key the file sets is never typed here by hand;
- the **list of keys** comes from the structs of `victi-config/src/schema/*.rs`;
- the **type, allowed values, "applies" and description** are written in `tools/settings-meta.toml`, by hand, from the schema's validation code and from limen, metator and the shell's code.

Each block's first line names its sources by a hash of every file the script reads (the schema files, the four default files, `settings-meta.toml`), not by a commit: `--check` fails when one of them changed and only then, and works in a tree without git (a copy, the source tarball the packages are built from, whose `check()` runs `check.sh`).

The script stops with a message when the schema has a key that `settings-meta.toml` does not, or the other way round, so a new, renamed or removed key cannot go unnoticed. It cannot notice a changed range or a changed meaning; those need a person reading the schema.

```
python3 docs/manual/tools/gen-settings.py --write docs/manual/06-settings.md
python3 docs/manual/tools/gen-settings.py --check docs/manual/06-settings.md
sh docs/manual/tools/check.sh
```

`check.sh` runs both generators in `--check` mode and `tools/check-examples.py`, which runs every TOML example of the manual through `victi-config check`.
