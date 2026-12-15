# Looks: whole setups of the desktop, and their package format

Written 2026-12-03 (branch of work of victi-config, victi-shell, victi-session, victi-settings). A **look** is a whole setup of how the desktop looks and, for some, how its shell is built: VictiDE's own look, a variant of it, or another shell (Vitreus) run in scaena's pleamar compatibility mode. Settings → Appearance → Look lists them and applies one; a look comes as a directory, or packed as a `.victilook` file.

Background: the shell's look today (`victi-shell/lib/tokens.scn`, `theme.scn`, `glass.scn`), [look-vitreus.md](look-vitreus.md) (a third-party shell that becomes a look), scaena's `victi/security.md` (permissions) and `victi/compat.md`, victi-shell's `docs/architecture.md` (the supervisor, its parts, the tuned scene copies).

## 1. What a look is

A directory whose root holds `look.toml`. Nothing else is required.

```toml
[look]
id = "victi-classic"            # a slug, or reverse-DNS: org.example.aurora
name = "Victi Classic"
version = "1.0.0"               # X.Y.Z
author = "VictiDE"
licence = "GPL-3.0-only"        # an SPDX expression
description = "The bar as one strip along the edge, denser glass, smaller radii."
kind = "style"                  # style | parts | shell
previews = ["previews/dark.png", "previews/light.png"]

[requires]
victide = ">=0.3.0"             # comparisons joined by commas: ">=0.3.0, <0.4.0"
language = "0.9"                # the lowest scene language its scenes need

[style.tokens]                  # lib/tokens.scn
radius_island = 4
island_gap = 0
bar_strip = 1

[style.glass]                   # lib/glass.scn
tint_island_on = "48%"          # both schemes, or { dark = "48%", light = "12%" }

[style.colors]                  # lib/theme.scn colour roles, per scheme
fg = { dark = "#f4f6f8", light = "#101317" }

[style.palette]                 # metator's window frames ([theme.palette] names)
border_active = { dark = "#7aa2f7", light = "#2f5fd0" }

[style.motion]                  # limen: springs and animation shaders
spring_stiffness = 900.0
open = "shaders/open.wgsl"

[style.fonts]
icons = "fonts/icons.ttf"       # replaces the shell's icon font (Phosphor's code points)

[[suggest]]                     # settings offered, each applied only if the person says yes
file = "shell.toml"
key = "bar.position"
value = "bottom"
why = "Classic's strip sits at the bottom of the screen."
```

- **id**: lower-case ASCII letters, digits and `-`, in dot-separated labels (`aurora`, `org.example.aurora`), 1–64 bytes. `victi`, `victi-*` and `org.victide.*` are VictiDE's own: they may only be in the system folder, so nothing installed by a user can pass for one.
- **version**: `X.Y.Z`, compared numerically. **requires.victide**: comparisons (`>=`, `>`, `<=`, `<`, `=`) with `X.Y.Z` or `X.Y`, joined by commas. A pre-release of VictiDE (`0.3.0-dev`) counts as its release for this test. **requires.language**: the lowest scene language level (`0.9`); the running scaena's level comes from `scaena --version`. A look that needs a newer VictiDE or language is listed, never applied, and says so ("needs VictiDE 0.4.0 or newer").
- Unknown keys anywhere are an error (as in every VictiDE file), so a typo or a key of a later format is noticed, not ignored.

### The kinds

| Kind | What it may carry | What it may replace | Logic it may run |
|---|---|---|---|
| **style** | `[style.*]` (tokens, glass, colour roles for dark and light, metator's frame palette, limen's springs and animation shaders, the icon font), previews, a wallpaper, `[[suggest]]`, a lock and login **face** | nothing: the shell's own scenes run, restyled | **none** (checked, below) |
| **parts** | all of style, its own scenes for named parts of the shell (`[parts.NAME]`), and a library its parts share (`lib/look/`) | `bar`, `dock`, `launcher`, `notifications`, `osd`, `session` (the session menu), `widgets`, `player`, `wallpaper`, `clipboard`, `screenshot` | its scenes' Luau, with the permissions each declares (§4) |
| **shell** | all of style, and a whole foreign shell run in pleamar compatibility mode (`[shell]`): entry scenes, satellites, an autostart list, its `bin/` | every replaceable part at once (it says which of VictiDE's stay: `keep`) | its scenes and its own programs in `bin/`, with your rights |
| **derived** | `[base]` (an installed look and a version range), and only what it changes over it: style values, the base's options' defaults, a default arrangement, faces, effects, a wallpaper, its own drawing of the base's named extension points (§11) | nothing of its own: the base's parts, with its components in place of the base's | **none**; its components are scenes without logic, approved like a parts look's |

**Never replaceable by any look**: the lock (`victi-lock`), the login screen (`victi-greeter`), the polkit dialog, the network and Bluetooth secret dialog (`netagent`), the welcome tour (`welcome`: it changes settings, so it stays VictiDE's own, over any look), and the portal's pickers (victi-portal). A look restyles them through its tokens, colours and glass like everything else; for the lock and the login screen a style may also bring a **face** (below). Enforced in code: victi-config refuses a manifest that names one of them under `[parts]` or `[shell] replaces`, refuses a part or shell scene that declares the `polkit`, `netagent`, `auth` or `pairing` services (it would be a second agent or read passwords), and the supervisor runs these parts from VictiDE's own scenes whatever the look (tests: `look::tests::the_lock_and_the_dialogs_are_never_replaced`, `looks::tests::a_shell_look_keeps_the_lock_and_the_dialogs`).

#### `style`

Every value of a style is a literal, written into the shell's design system:

- `[style.tokens]`, `[style.glass]`, `[style.theme]`, `[style.materials]` set a `let` or a `spring` of `lib/tokens.scn`, `lib/glass.scn`, `lib/theme.scn`, `lib/materials.scn` **whose value in that file is one literal**: a number, a percentage, a colour, or a spring's two numbers (`[900, 60]`). The name must exist there and the value must be of the same kind. A `let` that is an expression (`fg = if(contrast_on, …)`) is not settable; the knobs are the literal lets those expressions read (`fg_dark`, `fg_light`, `tint_island_on`…), which the shell's files keep as named literals for that reason. A value may differ by scheme where the file keeps a pair for it: `NAME = { dark = …, light = … }` sets `NAME_dark` and `NAME_light`, and one value for such a pair sets both (lib/glass.scn's tints `tint_*_on` and highlights `highlight_island`, `highlight_sheet` are pairs; `dim_*_on` works only in the dark scheme and `lift_*_on` only in the light one, so each is one value). A value by scheme for a name the file keeps as one is refused.
- `[style.colors] ROLE = { dark = "#…", light = "#…" }` is shorthand for `ROLE_dark` and `ROLE_light` of `lib/theme.scn` (`fg`, `fg_2`, `fg_3`, `edge_line`, `bg`, `surface_0`/`_1`/`_2`, `tone_danger`, `tone_warning`, `tone_success`, `frame_surface`). High contrast keeps its own colours: a look cannot make it less legible.
- The **bar layout preset** is tokens: `bar_strip = 1` draws one strip of glass along the edge behind the islands (the bar before the islands), `island_gap`, `radius_island`, `bar_height`. Which modules go where stays the person's (`[bar] modules_*` in shell.toml).
- `[style.palette]`: metator's frame colours (`surface`, `text`, `border_active`, `border_inactive`, `accent`, `accent2`, `urgent`), a colour or `{ dark, light }`.
- **The windows' tokens** (`lib/tokens.scn`; each defaults to VictiDE's own value, so a look sets only what it changes). The frames metator draws: `frame_title_height` (the title bar where metator.toml leaves `[frames] title_height` alone; it still grows so the title fits), `frame_radius_top` and `frame_radius_bottom` (the window's clip follows), `frame_border` (the hairline's width), `frame_title_align` (0 centred, 1 at the start), `frame_title_weight` and `frame_title_weight_active`, `frame_app_icon` (the program's icon from the icon theme) with `frame_app_icon_size` and `frame_app_icon_side` (0 the title's start, 1 its end), `frame_button_glyph` (0 a bar, a square and a cross; 1 chevrons and a thin cross), `frame_button_round` (1 a round plate under close, 2 under every button), `frame_solid` (the title bar solid in the palette's `surface`, not glass), `frame_shadow` and `frame_lit_line` (the frame's own shadow and the light line on a glass title bar, in percent). The border round a window (`[frames] tiled = "border"`, `free = "border"`): `frame_ring_gradient` (1: the focused window's line runs from the accent to its second hue, from the top left corner to the bottom right) and `frame_border_inactive` (the other windows' line, in percent of its colour; 0 draws none, so only the focused window has one). Which buttons and on which side stay metator.toml's `[frames] buttons` (a look may suggest it). The window menu and Alt+Tab: `menu_flat` (a flat highlight, no ring), `float_solid` (solid in the frames' `surface`, not glass, the drop hint too), `sw_list` (Alt+Tab as a list of icons and titles, no miniatures, the icon theme's `application-x-executable` for a window without an icon), or `sw_cards` (Alt+Tab as a row of cards: each with the window's live picture, its icon and its workspace's number, a secret window as a plain plate; the chosen card tinted from the accent to the palette's second accent, its title under the row; `sw_card`, a card's width, 150, its height nine tenths of it; Vitrum's). A notification's popup: `note_title_weight`, `note_timeout_line` (a line of the time it has left). Settings: `nav_flat` (a flat highlight in the sidebar), `page_rule` (a line under the page's title), `slider_knob`, `slider_track`, and its colours in `lib/theme.scn` (`window_ground`, `window_card`, `window_raised`, `window_well`, each `_dark` and `_light`, through `[style.theme]`); its sidebar is solid with `window_solid`. A switch's shape is `radius_switch`, `radius_knob`, `switch_w`, `switch_h`, `switch_bead`. The overview (every workspace zoomed out over the wallpaper, metator's `wm/zoom/`): `ov_ws_gap` (the gap between two workspaces, logical pixels at the overview's zoom, 48), `ov_tile_radius` (a workspace panel's corners, 12), `ov_tile_veil` and `ov_tile_line` (the panel's light and hairline, in percent of the scheme's ink), `ov_tile_shadow` (its shadow, in percent of VictiDE's), `ov_ring_width`, `ov_ring_gap` and `ov_ring_radius` (the accent ring round the focused window), `ov_label_solid` (1: the workspace names on solid plates, not glass), `ov_backdrop_dim` and `ov_backdrop_blur` (the wallpaper behind: percent darker, pixels of blur; 30 and 16, 0 leaves it as it is; the person's own values in Settings win). Planum sets them flat (radius 3, a 2 px ring, solid labels, 40 % and 24 px); the classic look its own corners; Vitreus its cards' and windows' corners.
- `[style.motion]`: limen's `spring_stiffness`, `damping_ratio`, `workspace` (how switching workspace looks: `"slide"`, `"fade"`, `"none"`, or `"look"`: the look's own `[effects.workspace]`, below), and the animation shaders `open`, `close`, `resize` (files of the look), `open_duration`, `close_duration`, `open_curve`, `close_curve`.
- `[effects.HOOK]`: shaders for limen's hooks (`open`, `close`, `resize`, `minimize`, `restore`, `to_workspace`, `focus`, `workspace`, `lock`, `unlock`, `move`, `post`): `shader` (a `.wgsl` file of the look, or `builtin:NAME`), `duration`, `curve`, `params` (numbers, or `"option:KEY"` of the look's `[options]`), `windows` (app id and title patterns, for a hook of one window), and for a deformation `grid`, `stiffness`, `damping`; `animated` for `post`. Checked when the look is installed and applied (limen-protocols' checker, the one limen runs) and again by limen; applied as a plan in `$XDG_STATE_HOME/victi/effects/` that limen.toml's `[motion] look_effects` names. A plugin may give them too with the `window_effects` permission. [writing-a-look.md](writing-a-look.md), "Effects of your own".
- `[options.KEY]`: the look's own options (the plugins' schema), shown on Settings' Appearance page under the look, kept in victi.toml `[look.options.ID]`.
- `[style.fonts] icons`: a TrueType or OpenType file with Phosphor's code points, used for the shell's glyphs.
- `[style] wallpaper = "wallpapers/x.png"`: a picture the look suggests; offered as a `[[suggest]]` of `wallpaper.path`.
- Material files (`materials/*.wgsl`, limen's `limen_materials_v1` version 5 interface) are carried and checked (`scaena --check` of a probe scene that declares them); the shell's glass draws them where a part names them (a `parts` look's own scenes). The shell's own glass has no material hooks yet.
- `[[suggest]]`: a key of `victi.toml`, `shell.toml`, `metator.toml` or `limen.toml` with a value. **Never applied by itself**: Settings lists them one by one, each with what it does in words, its `why` and the value it would replace, and writes the ones the person ticks (the same validation as any edit; undo works). **Only how things look and where they sit** may be suggested: the keys written in victi-config's table (`look::suggest::SUGGESTIBLE`, each with the words Settings shows: the scheme, accent, font and its size; the bar's place, size and modules; the dock's place, size, modules and screens; where notifications appear; the wallpaper's kind, fit and colour; the window arrangement, gaps, columns and layouts; the overview; window corners, shadows, blur, dimming and frames; the pointer's look and size; the springs), some within narrower bounds than the file's (`SUGGEST_LIMITS`: windows without the focus stay at least 60 % opaque). A key the schema gains is not suggestible until it is written in the table. Never what starts a program (pinned apps, a terminal, a shader, a command, hot corners' actions), what decides what is secret, locked, kept or shown, the person's input devices, what they set for their own needs (reduced motion, high contrast), or whether and on which screens the bar is shown (`bar.enabled`, `bar.outputs`: the bar is where the screen-sharing, camera and microphone indicators are always shown). A key binding only as one binding of the window manager's actions that move the focus, the view, windows, columns and workspaces or change the layout (`suggest::WINDOW_ACTIONS`), saying its `chord`, `action` and that action's own words, or as `action = "spawn"` with `command` exactly `["victi-shell", "msg", …]` and a whole order of `suggest::KEY_ORDERS` (orders a look's part may give itself, each with the words Settings shows: the launcher, the session menu, locking the screen, the clipboard, the player, the notification centre and do not disturb, a region's or a window's screenshot, the settings, the widgets; never one that only reads, hands over or ends the session), or of `suggest::KEY_ONLY_ORDERS` (orders only a key gives, never a look's part: the capture tools' quick screenshot, text, colour and whole-screen screenshot, the sound, microphone and brightness keys): no other program, `close-window`, the shortcuts inhibitor or the keyboard layout, never `allow_when_locked` or `allow_inhibiting`. A binding never takes a chord that locks the screen, opens the session menu, takes the keys back from a window that holds every key or switches the window-management mode: those of the defaults (`Super+L`, `Super+Escape`, `Super+Space`…) refuse the look at install, and those the person bound themselves are checked by Settings before it offers the suggestion and again before it writes it (`suggest::check_now`), which then passes it over with the reason. Settings says what the person's binding of that chord does in words ("now yours: Lock the screen"), never its command. The hot corners (`hot_corners.corner`, the list, in place of the person's) the same way, each corner with its place, delay and output; a look's corner never locks the screen (the pointer passes a corner by chance), and none is offered in place of a person's corner that locks or opens the session menu. Never `[effects] shadow_cast` of metator.toml (the mark round a window being shared), nor a table that holds it: a look could suggest an invisible mark (victi-config `suggest::NOT_SUGGESTED`); whether the screen is being captured is shown by the shell whatever the look (§1, what a bar that declares `fact screen.shared` is told). Anything else refuses the look at install.
- **One window rule** at a time: `[[suggest]] file = "metator.toml", key = "rules", value = { title = "Picture-in-Picture", floating = true, size = [480, 270], position = { corner = "bottom-right", x = 24, y = 24 }, all_workspaces = true }`. Settings adds it to the person's `[[rules]]` (after the default ones, which keep the password managers secret), marked `look = "ID"`, and asks in words: "A window rule. windows titled Picture-in-Picture: float, 480 × 270, 24, 24 px in from the bottom right corner, on every workspace". The value is one rule, never the list, and says only which windows (`app_id`, `title`: a name, or a glob that starts with at least three characters of the name, never a regular expression; a title alone only whole or ending in one `*`, and holding no word of a prompt's (password, polkit, keyring, unlock…); never an app id of a password, polkit or secret prompt or a portal picker) and how they are placed and shown: `floating`, `size` (from 160 × 90 to 3840 × 2160), `position` (`"centre"`, or at most 256 px in from a corner), `workspace` (1 to 10), `all_workspaces` (only floating and at most 960 × 540), `column_width`, `opacity` and `inactive_opacity` (at least 0.6), `corner`. Anything else (`secret`, a shader, `fullscreen`, `always_on_top`, `focus`, `output`, `dim`, blur, tint…) is refused when the look is checked (victi-config `suggest::RULE_KEYS`, `suggest::suggested_rule`). A rule marked as a look's never applies to a prompt, whatever its title (metator), and goes when another look is applied (`look revert`, the trial turned back, any other look): the supervisor takes the rules marked with another look's id out of metator.toml.
- `[lock] face`, `[greeter] face` (with `anchor`, `size`, `motion`): a scene for everything around the lock's password field or the login card, **bindings only**, drawn in a sandboxed worker process below the program's own zone (§3, "Faces"): no logic, no service, no input, no file but its own pictures and the shell's `lib/`, shaders through a subset; it is told a fixed set of read-only values. The guide and a complete example: [writing-a-look.md](writing-a-look.md), §5.

#### `parts`

```toml
[parts.bar]
scene = "bar/bar.scn"          # the part's scene; its folder is copied whole
services = ["clock", "audio", "audio.*", "tray", "tray.*"]   # what its scenes may declare
run = []                       # command lines its logic may run, whole (`"date"`, `"pactl …"`)
network = false                # says whether it reaches the network (§4)
why = "a bar with a larger clock"
```

The part's folder replaces the shell's `NAME/` folder in the look's tree (§3), beside the shell's `lib/` (restyled), so a part may import `../lib/tokens.scn` and include `../lib/theme.scn` as the shell's own do, and is fed what the shell's part is fed (facts it does not declare are answered `? …` by scaena and logged once). A bar part that keeps the `// @bar-height` mark gets the room written in like the shell's; one without it keeps its own `reserve:`.

A part is fed what the shell's own part is fed, and a little more when its
scene declares it:

- A bar that declares `text wm.windows` also gets its output's windows as JSON (`id`,
  `app_id`, `title`, `focused`, `minimized`, `urgent`, `ws`, `shown`, and
  `box`, where the window is as shares of its output, `[x, y, w, h]`, for a
  pager's outlines; none for a minimised window) and `[dock]`'s facts, the
  programs kept (`text dock.pinned`).
- A bar that declares `text notif.list` gets the latest notifications as
  JSON (at most eight, newest first: `id`, `app`, `title`, `body`, `icon`,
  `ago`), as the notifications' scene says them, for a list of its own.
- A bar that declares `fact screen.shared` is told whether the screen or a
  window is being captured (limen's count of every capture, whoever takes
  it; it stays true a few seconds after one ends), and with
  `fact screen.shared_outputs` and `fact screen.shared_windows` how many of
  each. A bar that declares it is trusted to show it, as VictiDE's,
  Planum's and Vitrum's do, and the shell's own mark keeps off its output
  while it runs. A bar that does not, a look without a bar on an output, a
  bar that is not running or one hidden under a full-screen window: there
  the shell shows its own mark, a dot in the top right corner on the
  overlay layer, drawn above every surface of a look's and in the look's
  colours. No look can hide it (victi-shell's docs/architecture.md, "The
  screen being captured").
- Every bar gets the plugins' indicators (`text plugins.bar`, JSON) and may
  send a press to one (`plugin press KEY BUTTON`, `plugin scroll KEY D`).
- Its `shell.req` requests may also:
  - focus, minimise or close a window, or move it to a workspace, by its
    id;
  - keep a program (`pin APP`, `unpin APP`, which write `[dock] pinned`);
  - open Settings, on any page;
  - run the session's actions (`session lock|logout|suspend|reboot|poweroff`:
    lock through victi-lock, the others through the session menu);
  - turn do not disturb on or off, or clear the notifications
    (`notifications dnd`, `notifications clear`).
- A wallpaper that declares `fact wall.at_x` and `fact wall.at_y` is told,
  for three seconds after `victi-shell msg wallpaper next|previous`, the
  point the change was asked at in its own output's pixels (the pointer,
  or `--at X,Y`), -1 on the other outputs and otherwise: where a change
  that grows in starts from.
- A wallpaper that declares `text wall.output` is told the name of its
  output.
- Any part's scene that declares `text out.names` is told every
  output's name (a JSON list), again when they change.
- A launcher that declares `text wm.windows` is told every window
  (`id`, `app_id`, `title`, `output`, `ws`, `focused`, `minimized`,
  `urgent`), the most recently focused first; one that declares `text
  launcher.query` is told the words of `victi-shell msg launcher open
  OUTPUT|current WORDS…` before it opens.
- A launcher whose look names `shell.previews` and that declares `text
  files.preview` may ask `files.req "SEQ preview GEN N"` for a file the
  index found: its kind, size and first 4 KiB of text, or a small picture
  the shell made of it, never its path. A typed path's completion, a
  hidden file or one in a hidden folder, and anything under /proc, /sys,
  /run or /dev are `refused`.
- A clipboard history may ask `clip.req "SEQ preview ID"`: an entry's
  whole text comes back as `text clip.preview {"id","text","chars"}`.
- Any part's scene that declares `text out.primary` or `text
  out.focused` is told the primary output's name or the focused one's;
  a bar, dock, wallpaper or widgets scene that declares `text out.mine`
  is told its own output's name, to compare with them (a tray kept on the
  primary output only, a panel that follows the focus).
- Notifications that declare `fact osd.edge`, `fact osd.bar_h` and `fact
  osd.bar` are told where the bar is, as the on-screen display is.
- A bar, or a look's widgets, that declares `text lyrics.data` and `fact
  player.lyrics` is told the lyrics of what plays, as VictiDE's player is:
  it asks with `text shell.req "SEQ lyrics JSON"` (widgets: `wid.req`),
  the JSON `{"artist","title","album","length"}`, and the answer comes as
  `{"key","state","lines"}` (`state` synced, plain, missing or off; each
  line `{"t": seconds or -1, "text"}`; `key` is artist, title, album and
  length in seconds joined by newlines, to tell it is still the song that
  plays). Fetched only while `[player] lyrics` is on; the same song is
  asked once, and at most twelve songs a minute. The song's position is
  scaena's `media.position`.
- Any part's scene that declares them is told the battery's times and
  state, only the names it declares: `fact charge.present`, `fact
  charge.percent`, `text charge.state` (`charging`, `discharging`,
  `full`, `pending`: on the charger and not charging, held at a charge
  limit; `empty`, `unknown`), `fact charge.to_empty`, `fact
  charge.to_full` (seconds, 0 when not known) and `text charge.left`, the
  time that matters now as "1:05" or "45 min" (empty when not known).
  From UPower, else from the kernel's battery; looked at every 20 seconds.
- Any part's scene that declares `text tim.list` is told the session's
  timers, kept by the supervisor (they outlive a bar's restart and are the
  same in the bar, a widget and the launcher): a JSON list of `{"id",
  "label", "total", "ends", "left", "paused", "pomodoro", "phase",
  "round"}`, `ends` in seconds since the epoch while it runs (0 while
  paused), told only when something changes. A bar asks `text shell.req
  "SEQ timer start SECONDS [LABEL]"`, `"SEQ timer pomodoro"`, `"SEQ timer
  pause ID"` (pause, or go on) and `"SEQ timer stop ID"`; widgets the same
  in `wid.req`; anything else `victi-shell msg timer …`. The supervisor
  says each end as a notification. At most 8, not while the session is
  locked.
- A dock asks `text dock.req "SEQ close APPS"` (APPS: the item's app ids,
  separated by commas; `SEQ close APPS all` for every output) to close the
  program's windows on its output, as their close button does, leaving the
  program running ("Close window"; `quit` ends it). Not while the session
  is locked; ten in ten seconds.
- A dock that declares `fact dock.focused` is told whether its output has
  the focus (true when that is not known).
- A screenshot scene that declares them is told `text shot.folder`
  (where screenshots are saved), `text shot.videos` (where recordings go:
  the Videos folder's `Recordings`) and `text shot.scratch` (a folder of
  the shell's for a picture made only to be copied), each made, again at
  every freeze; its `shot.req` may also ask `SEQ freeze region|window`.
- `victi-shell msg NAME EVENT NUMBER WORDS…` says `text msg.words WORDS`
  before the event (a scene that takes words declares it), and
  `bar@current` (or `dock@current`, `bar@OUTPUT`) reaches only that
  output's bar: a timer started once, not once a monitor.

**What the shell does for a part.** Some things a part may not do itself
(run a typed command line, read a file of the person's) the shell does
for it, when the part names the word for it among its `services` in
look.toml. The part's scene only asks, through a text the shell follows;
the approval says each word in plain words (victi-config's
`look::SHELL_SERVICES`); a word the shell does not know is refused. The
scene need not declare the word in its own `permissions`.

| Word | Part | The scene asks | The shell |
|---|---|---|---|
| `shell.commands` | launcher | `text cmd.req "SEQ run WORDS…"` · `"SEQ terminal WORDS…"` | runs the words as typed in the person's shell (`SHELL -c WORDS`), with their rights and nothing added: on their own, loose from the shell, or in the launcher's terminal, held open after they end. Said in the approval as "CAN RUN ANY COMMAND WITH YOUR RIGHTS" |
| `shell.web` | launcher | `text web.req "SEQ WORDS…"` | opens a web search for the words in the default browser, with the engine of the look's option `launcher_web_search` |
| `shell.ssh` | launcher | declares `text ssh.hosts`; `text ssh.req "SEQ connect NAME"` | tells the host names of `~/.ssh/config` (names only, patterns left out) as a JSON list, again each time the launcher shows; connects to one of them in a terminal |
| `shell.copy` | screenshot | `text shot.req "SEQ copy-text TEXT"` · `"SEQ copy-file PATH"` | puts the text, or a picture from the screenshots' or recordings' folder or `shot.scratch`, on the clipboard (and in its history), in the 5 minutes after a screenshot began; never from a folder that is `/`, the home folder or above it |
| `shell.freeze` | screenshot | `text shot.req "SEQ freeze region\|window"` | begins a screenshot, as `victi-shell msg screenshot` does: the screen frozen, and the part sees all of it. Said in the approval as "CAN TAKE PICTURES OF YOUR SCREEN at any time" |
| `shell.notify` | screenshot | `text shot.req "SEQ notify TITLE<TAB>BODY"` | shows a notification of the screenshot tool's |
| `shell.previews` | launcher | declares `text files.preview`; `text files.req "SEQ preview GEN N"` | reads the start of a found file (4 KiB of text, or a small picture) and tells it; never hidden or system files, never a typed path's completion |
| `shell.awake` | bar, widgets | declares `fact awake.on` (and `fact awake.minutes`); `text shell.req "SEQ awake on\|off\|toggle\|for MINUTES"` (widgets: `wid.req`) | keeps the session awake as `victi-shell msg awake` does: an idle inhibitor of the login manager's, so the screen does not lock and the monitors stay on when the person leaves; let go when turned off, when its minutes are up, and when the part's last scene that declares `fact awake.on` ends. Not while the session is locked. Said in the approval as "can keep the session awake" |
| `shell.weather` | bar, widgets | declares any of `text wx.temp`, `wx.sky`, `wx.place`, `wx.more`, `wx.symbol`, `wx.hours`, `wx.days`, `fact wx.code`, `wx.day`, `wx.allowed`; a bar also `text shell.req "SEQ weather"` while its calendar shows it | tells the weather as VictiDE's widget is told it, only once the person allowed it in Settings (`[widgets.weather]`, `fact wx.allowed`), and asks for it while a weather widget is shown or a bar asked in the last 30 minutes. `wx.symbol` is vitrum's word for the sky (`clear`, `night`, `partly`, `cloudy`, `fog`, `rain`, `snow`, `storm`), `wx.code` the WMO code (-1 when not said), `wx.day` whether it is day there; `wx.hours` the next twelve hours and `wx.days` seven days from today as JSON lists (`{"hour":"14:00","temp":"4°","t":4,"code":3,"symbol":"cloudy"}`, `{"date":"2026-12-13","day":"Sun","max":"5°","min":"-1°","code":61,"symbol":"rain"}`). Said in the approval as "sees the place you set for the weather" |
| `shell.rates` | launcher | declares any of `fact fx.allowed`, `text fx.rates`, `text fx.date` | tells the exchange rates the shell fetches for a calculator's money ("100 usd in eur"): the daily table of the central bank chosen in Settings (`[launcher.rates] source`: the European Central Bank's, the euro the base, or the Bank of Russia's, the rouble the base), one line of JSON (`{"base":"EUR","date":"YYYY-MM-DD","rates":{"EUR":1,"USD":1.05,…},"source":"ecb"}`: units per one of the base, so two currencies convert through it), and their day, only once the person allowed it in Settings (`[launcher.rates]`, `fact fx.allowed`); the shell asks for the whole day's table, never anything typed, at most once every 6 hours while such a launcher runs. Said in the approval as "sees currency exchange rates the shell fetches from the central bank you chose in Settings, when you allowed it there (the part itself gets no network access)" |

The launcher's requests are taken only while the shell has it open (it
delivered an order that opens it, and the scene then said `fact shown
true`) or within 3 seconds after it hid, as it closes on the Enter that
sends them; one that comes while it is closed is not taken. The look's
own parts can open it, so the approval says what these words can do at
any time: `shell.commands` "CAN RUN ANY COMMAND WITH YOUR RIGHTS, at any
time, without showing it", `shell.web` "opens web searches of its
choosing", `shell.ssh` "opens a terminal connected to any of these
hosts", `shell.copy` "puts text and pictures from your screenshot and
recording folders on the clipboard, replacing what you copied". None of
them, nor a freeze, a notification or a preview, is done while the
session is locked, and a screenshot part's requests are one of a kind at
a time, at most 6 of a kind in 10 seconds. `SEQ` is any
word that changes from one request to the next, so the same words asked
twice are two requests.

The web search's engine is the look's option `[options.launcher_web_search]`,
a `choice` among the names the shell knows: `google`, `duckduckgo`,
`bing`, `startpage`, `brave`, `ecosia`. The look gives only the name; the
address is the shell's own, and a name it does not know (or no option)
is Google's. For example:

```toml
[options.launcher_web_search]
kind = "choice"
label = "Web search"
choices = [{ value = "google", label = "Google" }, { value = "duckduckgo", label = "DuckDuckGo" }, { value = "bing", label = "Bing" }, { value = "startpage", label = "Startpage" }, { value = "brave", label = "Brave Search" }, { value = "ecosia", label = "Ecosia" }]
default = "google"
```

While the session is locked the shell does nothing a part asks of it:
the launcher's `cmd.req`, `web.req` and `ssh.req`, the screenshot part's
`shot.req`, and the clipboard's and the files' previews are refused, not
kept for later.

Planum's panel is built this way (§7).

**A library of its own.** What several parts of a look share (its tokens,
its colours, its components) goes in the look's `lib/look/` folder. The
shell puts it at the same place in the look's tree, inside its own `lib/`,
so a part imports it as `../lib/look/NAME.scn` beside `../lib/tokens.scn`,
and every tuned copy the supervisor makes of a part (which copies `lib/`)
carries it (victi-config's `look::LIBRARY`). Its scenes declare no
permissions and its Luau's programs are asked like a part's (`look::scan`:
a library that declares permissions is refused); a scene in it (a gallery
of its pieces) is checked in the tree like a part's. A parts look names at
least one part or has a library: one whose parts are being written runs
VictiDE's parts, restyled, around its library (Vitrum, §7).

**The widgets' catalogue.** A `widgets` part draws VictiDE's own types of
widget (clock, calendar, media and the rest) unless it says otherwise: a
`catalogue.toml` beside its scene lists the types it draws instead, and
while the look is applied the shell's gallery, its sizes, its options and
the data each type is given come from that list. Without the file, or with
a part that does not replace `widgets`, VictiDE's own table is used as
before.

```toml
[[type]]
name = "worldclock"            # what shell.toml calls it: 1–32 of a-z 0-9 _ -, from a letter
title = "World clocks"         # what the gallery calls it (48 characters at most)
glyph = "globe"                # the look's own name for its gallery glyph (optional)
category = "time"              # the gallery's group (optional)
sizes = ["s", "m", "l"]        # of s (160×160), m (336×160), l (336×336), xl (512×336)
default = "m"                  # one of sizes
data = ["clock"]               # data parts it listens to (below)
internet = false               # it shows what the shell fetches (the weather)
options = [
  { key = "zones", kind = "list", label = "Time zones", default = ["UTC"] },
  { key = "hours", kind = "choice", default = "auto",
    choices = [{ value = "auto" }, { value = "24", label = "24-hour" }] },
  { key = "seconds", kind = "bool", default = false, needs = "seconds" },
  { key = "count", kind = "number", default = 4, min = 2, max = 8, step = 1 },
  { key = "label", kind = "text", default = "", length = 40 },
]
```

An option is `bool`, `number` (`min`, `max`, `step`), `choice` (2 to 16
`choices`, values without spaces), `text` (`length`, 200 unless said, 2000
at most) or `list` (64 entries of 200 characters at most); `hidden = true`
keeps it in the widget's options but out of the form (a to-do's items); a
`bool` with `needs = "PART"` has the type listen to one more data part
while it is on (a clock's seconds). A widget's options are kept in
`shell.toml` with its place, as VictiDE's own are, and come to the scene in
`wid.layout` by their keys; `wid.gallery` lists each type with its glyph,
category, sizes and the options' form.

The data parts, and the services each needs: `clock` and `seconds`
(`clock`), `media` (`media`, `media.*`), `audio` (`audio`, `audio.*`),
`spectrum` (`audio.spectrum`), `battery`, `network`, `network_control`
(`network.wifi`), `bluetooth`, `bluetooth_control` (`bluetooth.power`),
`apps` (`apps`, `apps.launch`), `system` and `disks` (`system`),
`processes` (`system.processes`), `files` (`files`, `files.write`), and
`updates` (none). The file is the look's, so it is read as untrusted: an
unknown key, a type or option past its bounds (64 types, 16 options, 8 data
parts, 64 KiB), a data part the shell does not have, or one whose services
`[parts.widgets] services` does not already declare is refused, so a
catalogue never widens what the look was approved for; `internet = true`
still waits for `[widgets.weather]` to be turned on. `victi-look check`
refuses such a look; a catalogue that goes bad after it was installed is
named once in the log, and the shell draws VictiDE's own types.

**Free sizes and the edit session.** A catalogue that starts with
`free_size = true` has its widgets sized freely: the scene asks
`resize ID W H` (`wid.req`), the shell keeps the width and height on the
item as `w` and `h` (120×80 to 4096, and within the output) and gives it
the size class that size falls in (S under 248 both ways, M under 248
high, L under 424 wide, else XL; of those the type comes in, the
nearest), so the type still knows which layout to draw; `wid.layout` gives
each widget's own `w` and `h`. Without it a widget is its class's size,
and a `w` and `h` left in `shell.toml` are kept but not used. A widget's
`output` may be `"*"`: the same widget on every monitor (`every` in
`wid.layout`). The edit mode is a session the shell keeps in memory:
`undo` and `redo` step through what was changed since it began (64 steps),
`cancel` puts the widgets back as they were and ends it, `done` keeps them.
A look's widgets scene may also ask `add TYPE X Y` (a card let go on the
desktop), `duplicate ID` and `output ID *|next|here|NAME`, and is told
`wid.outputs` (JSON: each output's `name`, and `here` for its own),
`wid.can_undo` and `wid.can_redo`. These change only `[[widgets.item]]`,
and adding or copying stops at 256 widgets.

#### Options

A `parts` or `shell` look may have options of its own, in the schema
plugins use (plugins.md, §8; victi-config's `options` module: one schema,
one check, one way to show and keep them):

```toml
[options.position]             # lower-case letters, digits and '_'
kind = "choice"                # toggle, number, slider, choice, text, list
label = "Panel position"
help = "The edge of the screen the panel runs along"
choices = [{ value = "bottom", label = "Bottom" }, { value = "top", label = "Top" }]
default = "bottom"

[options.task_titles]
kind = "toggle"
label = "Titles on task buttons"
default = false
```

At most 32. They are shown with VictiDE's settings while the look is in
use: on Settings' Appearance page, each named after the look, and as rows
`look:ID:KEY` of `victi-shell msg settings rows appearance`, which
`settings set` and `reset` change. They are kept in victi.toml:

```toml
[look.options.victi-planum]
position = "top"
task_titles = true
```

An option left out, or one whose value does not fit its schema, has the
look's default. Each look keeps its own values, so changing the look
leaves them for the next time. The supervisor tells them to every scene
of the look (any part: the bar, the dock, the wallpaper, the launcher…),
each scene those it declares, in its own file or in a file it takes in
with `include "PATH"` (followed through what that includes; `import` is
not, as it brings components): so an option the parts share is declared
once, in a shared file such as `lib/look/colours.scn`. `fact opt.KEY`
for a toggle (`true`/`false`), a number, a slider and a choice (its
value; the scene declares the choices as the fact's words, `fact
opt.position: bottom | top = bottom`), `text opt.KEY` for a text and a
list (the list as JSON), and the look's `[effects]` read them as
`params = ["option:KEY"]`. A style look has options only with effects of
its own: nothing else of it would read them.

#### Places and items

Every part of a look that VictiDE arranges declares, in a small table,
its **places** (where things go: a panel's start, middle and end, a menu's
foot, the tray, the session menu's row, the desktop's menu) and its
**items** (what goes there: the launcher's button, the pager, the task
list, an indicator, the clock, a session action, a menu's row). The
person, per look, hides items, moves them along a place and between
places that take them, and adds what the look has and does not show:
another of its items, a plugin's indicator, a tray item, a space or a
separator. VictiDE's own parts declare theirs in victi-shell's
`lib/places.toml`; a `parts` look ships `places.toml` at its root for
the parts it replaces (a style look has none of its own: VictiDE's apply
to it, as to `victi` and `victi-classic`).

```toml
format = 1

[[place]]
id = "panel_end"                 # [a-z][a-z0-9_]*, at most 32 bytes
part = "bar"                     # a part the look replaces
group = "Panel"                  # Settings shows a group's places side by side
label = "End"
takes = ["block"]                # the kinds of item it takes
default = ["tray", "status", "clock", "peek"]
max = 6                          # at most 24; 16 by default
facts = true                     # its scene reads each item's place as a fact

[[item]]
id = "clock"
part = "bar"
label = "Clock"
kind = "block"                   # block, module, indicator, action, tray, tasks, desk, …
help = "The time and the date"
# hideable = false, movable = false: the person cannot (a look's choice)
```

At most 32 places, 96 items. A place's `default` may name `plugin:*`
(the plugins' indicators, as they come) and `tray:*` (the tray's items
no place names); `takes` may include `spacer` and `separator`
(`spacer:1` to `spacer:8`). Names are checked (`victi-look check`, the
shell when it applies the look): an item in no place's `takes`, a
default naming what the table does not declare, an item of a part the
look does not replace, all refuse the table.

**What the scenes are told.** For each part with places the shell
feeds the part's scenes, at no cost at rest (only when the arrangement
changes), `text arrange.PLACE` (the place's items in order, as JSON;
`"*"` until it is said) for every place, `fact arr.ITEM` (100 × the
place's index in its part + the position, -1 not shown) for the items
of the kinds a place with `facts = true` takes, and `text
arrange.hidden` (the plugins' indicators and tray items not shown). A
scene gets them only if it declares every one of the part's names:
a scene that declares some and not all is told nothing, and the log
says so. VictiDE's bar works out each module's side and rank from
`arr.*`; Planum's panel places its pieces from them and builds its
indicators, its tray, its menu's foot and its desktop's menu from the
lists, in models of a fixed size (`model foot max 6`).

**The person's arrangement** is kept in victi.toml, per look:

```toml
[look.arrangement.victi-planum]
panel_end = ["pager", "tray", "status", "clock", "peek"]
menu_footer = ["menu_lock", "menu_sleep", "plugin:weather"]
hidden = ["menu_shutdown"]
```

A place it names lists what it shows, in order; what it leaves out
keeps its place from the look. A name the look does not have (after an
update, or written by hand) is left out with a note (the shell's log,
Settings' Arrange), and kept in the file: it comes back if the look
does. **Reset** with one action: Settings' "Arrange as it comes",
`victi-shell msg arrange reset`, or `msg settings reset arrange`. In
Settings (Appearance, Arrange) the places of a group are a board of
columns, one per place and one for what is not shown, the items as
chips dragged or moved with Shift and the arrows, each place with "Add
to PLACE…"; the bar's own module columns (Bar, Modules) are this same
board, and give way to Arrange while the shell says the look's places.
Through the shell: `msg arrange` (the places, what each shows, who put
it there), `msg settings get arrange:PLACE`, `add arrange:PLACE ITEM
[AT]`, `add arrange:hidden ITEM`, `remove arrange:PLACE N`, `move
arrange:PLACE FROM TO`, `reset arrange:PLACE`.

**Who wins.** The layers, lowest first: the table's defaults, the look's
own default arrangement (a derived look's, §11), the plugins granted
"arrange the shell" (plugins.md, §6), in the order they were enabled,
and the person's, which always wins. A plugin's change is recorded with
its id and shown in Settings ("moved by NAME"); it goes when the plugin
is turned off, stops, or loses its approval.

**Protected items.** VictiDE keeps these where the person can see them:

| Item | The person may | A plugin may | A look may |
|---|---|---|---|
| `capture` (the screen being shared or recorded) | reorder it within its place | nothing | not declare it hideable or movable; must place it by default |
| `screen_sampling` (a plugin sampling the screen) | the same | nothing | the same |
| `privacy` | the same | nothing | the same |
| `lock`, `menu_lock` (the session menu's Lock, a menu's) | hide or move it | nothing | not declare it unhideable for the person |

The polkit and secret dialogs, the lock, the login screen, the network
dialog, the portal's pickers have no places at all.

**Not for a shell look.** A `shell` look (Vitreus, in compatibility
mode) runs its own shell: VictiDE cannot see inside it, so it has no
places, Settings shows no Arrange, and `msg arrange` says so. A derived
look of a shell look is limited to options, a wallpaper and a face
(§11).

#### `shell`

```toml
[shell]
entry = "vitreus.plm"          # started once per monitor (per_output = true) or once
per_output = false
satellites = ["lockscreen/lockscreen.plm", "desktop/desktop.plm"]   # started once each
autostart = [["bin/vitreus-keep", "desktop/desktopnotes.plm"]]      # programs of its own, no shell
compat = "pleamar"             # scaena's compatibility mode: `scaena --compat pleamar`, `scaena compat-env`
keep = ["notifications", "osd"]   # VictiDE parts that stay (the never-replaceable ones always do)
services = ["…"]               # the union its scenes may declare
run = ["…"]                    # programs its logic may run
network = true
why = "weather, wallpapers from wallhaven"
fit_screens = 4                # an upstream shell's `screens: each max N`: N set to the outputs (at most 4) before it starts
wallpaper = ["awww", "img"]    # shows a picture: run with the picture chosen in VictiDE (Settings, `msg wallpaper set`) appended
[shell.optional]               # programs it uses but comes up without: what stops working without each
grim = "screenshots"
[shell.suggest]                # offered as [[suggest]], e.g. Vitreus's ten fixed workspaces
fixed_workspaces = 10
[shell.msg]                    # VictiDE's msg orders of a part it replaces, answered by its own command
"launcher toggle" = ["scaena", "--say", "vitreus", "emit launch_toggle"]
"osd volume up" = ["wpctl", "set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SINK@", "5%+"]
```

`[shell.msg]`: the key bindings metator ships send `victi-shell msg` orders (`launcher toggle`, `notifications centre`, `osd volume up`, `session`…); with the part replaced, those orders would reach nothing. A shell look names, for an order whose first word is a part it replaces (not one it keeps), the command that answers it; the supervisor runs it with the look's environment and answers `ok`. Its programs are listed with the rest it runs (§4). A look may offer a chord as a one-binding suggestion: `[[suggest]] file = "metator.toml", key = "bindings", value = { chord = "Super+F", action = "toggle-fullscreen" }`, or an order of the shell's (`value = { chord = "Super+A", action = "spawn", command = ["victi-shell", "msg", "screenshot", "region"] }`, which a shell look answers through `[shell.msg]`), takes the place of the binding of the same chord, the rest of the list kept (victi-config `suggest::binding_chord`). A chord that opens a part of the look the shell has no order for would run another program, so it is never suggested: the look lists it for the person to bind (Vitreus does, in its look.toml). A chord whose default binding switches the window-management mode or layout (`toggle-mode`, `set-mode`, `next-layout`, `previous-layout`, `set-layout`: Super+Space, Super+Shift+Space, Super+Ctrl+Space) is refused when the look is checked (`suggest::MODE_ACTIONS`): Vitreus took Super+Space and Super+Shift+Space, and the person had no key left to switch modes (2026-12-07). Settings' consent dialog says what the chord does now ("now yours: …; Skip keeps it, Apply puts the look's in its place until the look goes"), Skip focused. A binding the person accepts is recorded with the one it replaced (`$XDG_STATE_HOME/victi/look-bindings.toml`, `suggest::Ledger`); when another look is applied (`look revert`, the trial turned back, any other look) the supervisor puts the person's binding back in metator.toml, or takes the look's out where there was none, unless the person changed that binding since.

`wallpaper`: a shell that draws its own wallpaper (Vitreus: awww) is told the picture VictiDE's wallpaper choice names (Settings, `victi-shell msg wallpaper set`), at apply and on every change, by running this command with the picture's path appended (with the look's environment, tried for 30 s while its daemon starts). At session start the shell's own last picture stays. Its program is a name on the look's PATH or `bin/…`, listed with the programs it runs; a look that keeps VictiDE's `wallpaper` part does not have it. While it is set, the supervisor also works out the shell's colours from that picture as Iris does (`victi-shell palette`, below) and gives their accent to VictiDE's own surfaces that stay: the dialogs (the theme facts) and the lock (`$XDG_RUNTIME_DIR/victi/look-accent`); the window frames take the shell's border colours through victi-hypr (`set-palette`). `victi-shell palette [--dark -1|0|1] [--glass] [--json-only] PICTURE` prints Iris's JSON; a look's `bin/iris` can fall back to it where Iris (Python, Pillow, NumPy) is not installed.

**A shell look's style.** That guess from the wallpaper misses a shell's own themes and its own wallpaper picker, so a shell look can say its style itself, whenever it changes: `victi-shell msg look style set JSON`, from its own processes only (the ones the supervisor started for it and every process below them; any other caller is refused). Once said, it is what VictiDE's own parts that stay are drawn with (the dialogs' theme facts and the lock's `look-accent` take its accent; the wallpaper's guess is not made again while it holds), it is kept in `$XDG_RUNTIME_DIR/victi/look-style.json` for VictiDE's other programs (the kit that draws plugins' popups and widgets), `victi-shell msg look style` answers it (`null` when none), and it goes with the look. Its shape (version 1; only these keys; colours `#rrggbb` or `#rrggbbaa`; 16 KiB at most):

```json
{"version": 1, "look": "vitreus", "scheme": "dark", "shape": "glass",
 "colors": {"fg": "#…", "fg_2": "#…", "fg_3": "#…", "bg": "#…", "surface_0": "#…", "surface_1": "#…", "surface_2": "#…",
            "edge_line": "#…", "accent": "#…", "accent_lo": "#…", "accent_hi": "#…", "on_accent": "#…",
            "tone_danger": "#…", "tone_warning": "#…", "tone_success": "#…"},
 "glass": {"on": true, "opacity": 0.9, "frost": 1, "bend": true, "rim": 1, "tint": "#…"},
 "radius": {"panel": 17, "card": 19, "control": 14, "window": 12},
 "font": {"family": "Space Grotesk", "size": 14.5, "small": 12.5, "file": "/…/look-run/vitreus/fonts/SpaceGrotesk.ttf"},
 "motion": {"calm": [208, 27], "quick": [581, 47], "lively": [235, 22]},
 "room": {"top": 56, "right": 0, "bottom": 0, "left": 0}}
```

The colour roles are lib/theme.scn's (`fg`, `fg_2`, `fg_3`, `bg`, `surface_0..2`, `edge_line`, `accent`, `tone_*`); `fg`, `bg`, `surface_0` and `accent` are required, the rest optional. `glass.on` false: the shell is flat now (a theme without glass, a game mode). `radius` in pixels (`window`: the window corners it asks of the window manager); `font.file` only inside the look's run copy; `motion` springs as stiffness and damping; `room` the pixels the shell's own bar and frame take on each edge, which VictiDE's popups and widgets keep clear of.

The supervisor runs, instead of every replaceable part not in `keep`: `victi-hypr serve` (the `hyprctl` stand-in), then each entry and satellite as `scaena --compat pleamar --scene FILE --no-hud` (one process each, never in VictiDE's hosts: compatibility mode is a process's), then each `autostart` command, all with the environment `scaena compat-env` prints and **the look's `bin/` first on their PATH** (and only theirs: never the session's). They run from a **run copy** of the look's folder (`$XDG_STATE_HOME/victi/look-run/ID`, made again when the installed hash changes), named in `VICTI_LOOK_DIR`, so a shell that writes into its own folder (its palette, its monitor list) writes there and never into the approved install; scenes run by the compat folder's `pleamar` name, so the shell's own keepers find them. A shell written for upstream pleamar that runs a copy of its entry per monitor (`screens: each max N` on the entry's top surface) and starts itself again to make N the monitors plugged in says `fit_screens = MAX`: the supervisor writes N (the outputs it knows, at most MAX) into the run copy's entry before starting it, so the shell comes up fitting them instead of ending a few seconds after it appeared (and the widgets it ends with it). An `autostart` program of the system's (not of its `bin/`) that is not on that PATH is not started, with a line in the log, and does not count in the trial; `[shell.optional]` says, for each program the shell uses but can come up without, what stops working without it: `victi-look info` and Settings' install dialog list those that are missing here. Nothing is installed for it. Every process of the look carries `VICTI_LOOK_TOKEN`; when the look goes, or the session ends, what still carries it is ended (TERM, then KILL after 2 s). `victi-hypr`'s `dispatch exec` gives that environment only to the look's own programs (a word of the command naming a file of its `bin/`, `pleamar`, `hyprctl`, or the look's folder): an application its launcher starts gets the desktop's environment and outlives the look. Struts come from victi-hypr (`set-struts`), the lock from VictiDE (`pleamar --say lockscreen` is refused by scaena: compat.md), the polkit agent from VictiDE (a shell's own agent program in `bin/` is listed loudly; polkit keeps the first agent of the session, VictiDE's). What a later "Vitreus as a shell look" still needs: §9.

## 2. Where looks live, and the default

- System: `/usr/share/victi/looks/ID/` (packages; `$XDG_DATA_DIRS/victi/looks/ID/`). User: `~/.local/share/victi/looks/ID/` (`$XDG_DATA_HOME`). The user's folder wins for the same id, except for VictiDE's reserved ids, which only the system folder may hold.
- **The default look is `victi`**, a style with nothing in it: VictiDE's look as the shell's files have it. "No look" and the default look are the same code path: a style whose overrides are empty. A missing `[look]` table or `id` means `victi`; a `victi` look that is not installed (a build tree) is the same empty style.
- Shipped: four come with VictiDE, `victi`, `victi-classic`, `victi-planum` (Planum, a desktop in the classic manner) and `victi-vitrum` (Vitrum, a glass desktop; §7), in the `victi-shell` package; and `vitreus`, Vitreus by its author (natepayn3, MIT) with VictiDE's patches, in the `victi-session` package (made by `looks/vitreus/build.sh`: [look-vitreus.md](look-vitreus.md)). Installing a package only lists its looks: none is applied by installation, and one that runs logic asks each person before it first runs (§4).
- **The person's own tweaks stay theirs.** The accent, the scheme, the font and its size, high contrast, reduced motion (victi.toml `[appearance]`), the bar's modules and every other key of shell.toml, metator.toml and limen.toml stay in their files and lie **over** the look: a look never edits them except through a `[[suggest]]` the person accepted. A frame colour set in victi.toml `[theme.palette]` wins over the look's; a shader set in limen.toml `[motion.shaders]` wins over the look's. Changing or updating the look leaves them as they are.

## 3. Applying a look

`victi.toml`:

```toml
[look]
id = "victi-classic"
```

The supervisor (`victi-shell`, `supervisor/src/looks.rs`) applies it live, **all or nothing**:

1. **Find and read** the look (user folder, then system). Its manifest, its requirements (VictiDE's version, the running scaena's language), its kind's rules (§4: a style holds no logic; a parts or shell look has an approval for exactly this id, version and content hash).
2. **Prepare its tree** in the supervisor's own folder (`$XDG_RUNTIME_DIR/victi-shell-PID/look-N/`): a copy of the shell's scenes with the style's values written into `lib/` (victi-config's `look::style::rewrite`, the line of each `let` rewritten in place so line numbers stay), the icon font copied over, and each `[parts.NAME]` folder in place of the shell's.
3. **Check everything before anything changes**: `scaena --check` of every scene of the tree (the shell's, restyled, and the look's parts) and of a probe scene declaring its materials, against the running scaena; each part scene's `permissions` against what was approved; the shaders through `victi-look check` (naga, limen's limits). Any failure: nothing changes, the reason is said (`msg look apply` answers it, Settings shows it, a notification when it came from an edit of victi.toml).
4. **Swap**: the shell's groups run from the new tree (the tuned copies — bar height, dock sizes, the session menu's countdown — are made again from it; a group whose scene or arguments changed is started again, the others stay); metator gets the look's frame palette with `set-palette` (only the colours victi.toml does not set; again when the scheme changes; `set-palette reset` for a look without one); limen's `[motion]` keys the look sets are written into limen.toml only where the person has set none (each written value is recorded in `$XDG_STATE_HOME/victi/look-state.toml`; on a change of look, a key still holding what the look wrote is taken out, one the person edited since is theirs and left).
5. **Watch, and roll back**: for 20 s (`VICTI_LOOK_TRIAL` seconds in tests) every part the look's tree runs must come up; for the first minute, a part that exits 3 times means it is failing. Either way the previous look is applied again (its tree is kept until the trial ends), `[look] id` in victi.toml is written back, the failure is remembered for this id, version and hash (`look-state.toml`: the next session does not try it again by itself; applying it by hand does), and a notification says why: "The look Victi Classic was turned back: the bar did not start within 20 seconds."

`victi-shell msg look status` (one line of JSON: id, name, version, kind, state `applied`/`trial`/`turned-back`/`refused`, `previous`: the look revert goes back to, the last reason; for a look refused by the approval rule `added`, what it asks beyond the approval, and `allowed`, the version approved; `carried_from` when the approval of the look in use was carried over, §4), `msg look apply ID` (checks, applies, writes `[look] id`; answers `ok` or the reason), `msg look revert` (back to the look in use before this one was first applied: applying a look over itself, again or a newer version, keeps that; with none remembered, VictiDE's own look; kept between sessions in `$XDG_STATE_HOME/victi/look-state.toml`), `msg look list` (the installed looks as JSON: id, name, version, kind, author, folder, whether it can be applied and why not). The lock (`victi-lock`) follows `[look] id` itself (its daemon watches victi.toml and the looks' folders) and, when the look changes, restyles a private copy of its scene the same way and checks and loads the look's face, before any lock; it falls back to its own scene on any failure, so a broken look never stands between a person and their unlock. The portal's dialogs (victi-portal: the screen cast's and screenshot's source picker, the area and colour picker, the Access dialog) wear the look's style the same way, a copy restyled at the first dialog after the look changed; the file chooser is xdg-desktop-portal-gtk's and is not restyled. Settings (victi-settings) the same: a copy of its scene restyled by the look, made again and the scene started again when victi.toml names another look. metator follows `[look] id` too (it watches victi.toml, and the shell's `set-palette` as a look is applied tells it to look again, for a look updated under the same id): its frames, the window menu, the switcher, the overview and the drop hint are drawn from its own copy of the shell's `wm/` and `lib/` with the look's style written in, made again when the style changes, every part then started again on it (a frame keeps its last picture until its new scene has drawn one) and the frames' sizes read again; VictiDE's own look, a look without a style, or a copy that cannot be made, leaves the installed scenes.

### Faces

A look may give the lock screen and the login screen a **face**: a scene for everything around the password field or the login card (the background, the clock, the date, the person's picture and name, decorative pieces, their layout and motion). `[lock] face`, `[greeter] face`, with `anchor` (`center`, `left-third`, `right-third`, `bottom-left`), the lock's zone `size` (`small`, `medium`, `large`) and `motion` (`still`, `continuous`) beside each. The guide, with a complete example: [writing-a-look.md](writing-a-look.md), §5. Replacing the lock stays refused: only victi-lock locks the session, and a face is a picture it shows.

**What stays the program's own.** The password field and the check of the password, the keyboard, the failed attempts and the waits, Caps Lock and the layout, the power and session buttons, anything that takes input. The program draws them last, in a zone of its own on an opaque plate, at the anchor and size the look chose from a fixed set, scaled with the text size and held inside the monitor; the face is drawn below and is covered there.

**The contract.** The face is told only these, read-only (victi-config's `look::face`): for the lock `ow`, `oh`, `zone.x/y/w/h`, `layouts`, `user_has_face`, `battery.present/level/charging`, `media.playing`, `wall.kind/r/g/b/contain`, and the texts `clock_text`, `date_text`, `user_name`, `user_initials`, `user_face`, `layout_name`, `media.title` (empty unless the person allowed it in Settings, `[lock] media_title`; no player is read yet), `wall.file`; for the login screen `ow`, `oh`, `form`, `zone.*`, `layouts`, `battery.*`, `wall.*`, `clock_text`, `date_text`, `host_name`, `layout_name`, `wall.file`; and the theme's facts and texts. Never: a key, the pointer, what is typed or how much, the phase, the failures, Caps Lock, notifications, the clipboard, windows.

**Logic: none.** A face is bindings only: no `.luau`, no service, no `every` rule that runs code, triggers only `on change` and `on still`. Luau in a face would need its own audit of what the interpreter can reach (timers, the standard library, what a plugin sandbox lets through) for little gain over bindings, and a face's job (place things, show values) needs none.

**Refused** (`victi-look verify`/`check`/`install`, before a look is applied, and again by the lock and the login screen when they load it): logic and services (`permissions`, `service`, `model`, `run`, `spawn`, `launch`, `sys`, `files`, `stream`, `network`, `say`, `emit`, `quit`, the effects on windows); anything that takes input or focus (`input`, `keyboard`, `gesture`, `popup`, `terminal`, `window`, `captures`, a named `surface`, `zone`, `on key`/`press`/`scroll`/`hover`/`submit`, `cursor.x`, `active:`); anything that passes for a field (a text that is a row of three or more mask characters, the words of a login or an unlock in the usual languages, however written: see below); imports outside `../lib/` and its folder, `icon`, `pixels`, `figure`, `material`; shaders outside the subset; motion not declared (`time`, `every`, `blink`, `wave`, `spin`, particles, an animated picture, a shader that reads the time without `motion = "continuous"`); over 256 KiB a scene, 1024 turns a `repeat`, 64 files or 16 MiB. The words are read as a person reads them (accents, invisible characters and Cyrillic or Greek look-alike letters taken off, full-width and mathematical letters as plain ones, letters written apart and texts side by side put together; victi-config's `look::face::spoofs`, one check for faces and popups): an aid against the obvious imitation, not a guarantee, since words drawn as a picture are not read.

**Isolation and budgets.** The face runs in a worker process (the program started again as `--face-worker`), never in the program: it compiles and draws the face into sealed shared memory and hands the frames over a socket; the program checks each (seals, sizes, formats) and shows it on a surface that takes no input. The worker shuts itself in before it reads the scene: Landlock (read only its folder, the pictures given, `/usr`, `/etc`, `/sys` and the graphics driver's files; no network where the kernel can refuse it), seccomp (no sockets, `connect`, `exec`, `ptrace`, mounts, namespaces, `bpf`, `io_uring`, new processes, signals to others, limits raised), no new privileges, not dumpable, killed with its parent. Its budgets: first frame 4 s; an answer to a probe 2.5 s; processor time 8 s to start, one more for each change it is told and for each second it moves; 768 MiB resident, 1.5 GiB of data; 4000 messages a second; 64 pools and buffers. Over any of them, or stopped, crashed or breaking the rules, it is killed at once and the program's own face shows; typing never waits for it.

**Locked first.** The lock covers the session with its own face, then starts the face's worker; the face replaces the lock's own only once every monitor's copy has drawn.

**At rest.** Without a face the lock wakes once a minute (the clock). A still face draws only within 1.5 s of being told something (the minute, the battery, the theme), and otherwise at most one frame every 2 s (a picture it finished loading): one frame a minute at rest. A continuous face is held to 30 frames a second and paused on battery, under reduced motion and while the monitors are off. The numbers measured: victi-shell's lock/README.md, "Faces".

**The person's choice.** Applying a look applies its face, unless "Lock screen follows the look" is off (Settings, Lock; `[lock] follow_look`). `victi-look info` and Settings' install dialog say "gives the lock screen a face (what is around the password field; it never sees what you type)".

**The login screen.** A face only from a look installed for the whole system, chosen by an administrator (`victi-greeter-session set-face ID`, written to `/etc/victi/greeter-face.toml`), never a person's: it never switches to the look of the person picked, and reads no home. The look's folder and the face's files must be root's, not writable by group or others, with no link, checked when chosen and at each start with the hash of the files. Its worker runs as the greeter's user in the same box.

**VictiDE's own looks.** `victi` has no face: the lock's and the login screen's own layout is the built-in face. Victi Classic's faces put the zone in the bottom left and the login card in the left third.

## 4. Permissions and trust

- **A style installs and applies without a question**, because it carries no logic, and that is checked, not assumed (`look::scan`): no `.luau`, no scene file outside a face, no executable bit, no `bin/`; only files of these kinds, by extension **and** content: `look.toml`, PNG/JPEG/WebP pictures, TrueType/OpenType fonts, WGSL (`.wgsl`), plain text (`README`, `LICENSE`, `.md`, `.txt`). Shaders: at most 64 KiB, no entry points, resources or overrides, the signature limen expects, validated by naga as limen does (`victi-look check`). A face scene: the rules of §1. Anything else makes the look a `parts` look or an error.
- **A parts or shell look lists exactly what it asks**, shown before it is installed and again before it is first applied:
  - each part's services and programs, as the manifest declares them, **and** as its scenes declare them (`permissions { services: …; run: … }`): a scene that declares more than its part does is refused;
  - the programs its logic runs, found by scanning the Luau for `run("…")` and `spawn("…")` and the scenes' `run:` lines, and, for a shell look, every file of `bin/` ("RUNS ITS OWN PROGRAMS WITH YOUR RIGHTS (bin/…): TREAT THEM AS ABLE TO DO ANYTHING YOU CAN DO");
  - **network use**: what the manifest says (`network = true` and its `why`) and what the scan finds: a program known to reach the network (`curl`, `wget`, `aria2c`, `nc`, `ncat`, `ssh`, `scp`, `rsync`, `git`, `http`, `xh`, `yt-dlp`) run by the logic or named in a `bin/` file. A look that says `network = false` and runs one is refused ("says it does not use the network but runs curl"). An interpreter run bare (`sh`, `bash`, `python3`, `lua`, `node`, `perl`) is listed as "can run anything you can".
  - **terminals**: a `terminal` element runs its `command:`, or without one your shell, with all of your rights, so it is one of the programs a look runs. In a part's scene its `command:` must be allowed by the part's `run`, as a `run` call would be (`terminal t { command: "htop" }` needs `run = ["htop"]`); a terminal without `command:` (your shell, where anything can be typed and run) is refused in a part, and so is a terminal in a scene outside every part's folder. scaena holds the part to the same rule as it runs (a part's terminal starts only what its `run` allows, never your shell, and sets no variable that decides which code runs), and the part's logic types and pastes into none of its terminals (`terminal.write`, `terminal.paste`). In a shell look a terminal's program is listed with its other programs, and a terminal without `command:` as "an interpreter: can do anything you can". Faces have no terminal at all.
  - **what a part is made of**: a part's scene includes and imports only files of its own folder and the shell's `lib/` beside it (`../lib/theme.scn`), and scaena's own libraries (`pleamar:ui`); never a file by its full path, one above the look's folder, another part's, or an installed library (`lib:…`). A shell look's scenes include only files of its own tree. scaena holds a part to it as it runs (`--look-part`): a scene made of a file outside the look's folder, a link out of it included, does not start. And a part is given only what its scene declares and the person approved for it (`--grant-service`, `--grant-run`), never more, and no variable that decides which code runs.
  - the scan reads scenes and logic as they run: a comment or a text is not code, and logic that takes `run` or `spawn` by another name (`local r = run`, `pcall(spawn, …)`, `_G[…]`, `getfenv`, `loadstring(…)`) is said to run "programs whose names are worked out as it runs";
  - services that are never granted to a look: `polkit*`, `netagent*`, `auth`, `pairing`;
  - what the shell does for a part (`shell.commands`, `shell.web`, `shell.ssh`, `shell.copy`, `shell.notify`, `shell.previews`, `shell.freeze`, `shell.session`, `shell.clipboard`, `shell.weather`, `shell.awake`, `shell.rates`, §1 "What the shell does for a part"), each said in plain words, as much as it can do and not only what it is there for; a `shell.` word the shell does not know is refused;
  - a `say:` aimed at any scene of VictiDE's but the parts that take orders from the others: `victi-bar`, `victi-dock`, `victi-wallpaper`, `victi-widgets` (each also with its output, `victi-bar-DP-1`, or `-*` for every output's), `victi-notifications`, `victi-osd`, `victi-player` and `victi-session-menu`. The lock, the polkit and network-secret dialogs, the launcher, the screenshot tool, the clipboard, the welcome tour and the plugins' hosts and popups act on what they are told, so no part may tell them anything; a part that wants one of them uses `victi-shell msg …` (in its `run` list), which goes through the shell. A `*` stands only for the output after one of those four (`say:victi-*` and `say:v*` are refused). A shell look's own scene names (`say:addon`) are its own, and never one of VictiDE's: a shell look whose scene file is named `victi-…` or `scaena-…`, or that starts one with `--answer-as victi-…`, is refused, since what is said to that scene of VictiDE's (a dialog, the launcher) would reach it.
  - **a part's `run` is the whole command line.** Each entry is what the part's logic may run, exactly: `"date"` lets it run `date` and nothing more, `"victi-shell msg session lock"` that order and no word after it (scaena holds a look's part to it, `--look-part`). An entry whose last word is `…` (or `...`) lets more words follow, and the person is told so: `"tesseract …"` is "runs tesseract … (with any arguments the look chooses)". For VictiDE's own tools and for programs that run other programs, a part's `run` is an allow-list, checked when the look is installed:
    - `victi-shell` only as `victi-shell msg ORDER`, with ORDER one of the orders that read (`look`, `look status`, `wallpaper [show|status]`, `night-light [status]`, `updates [status]`, `widgets list`), open something for the person (`launcher toggle|open|close [OUT]`, `session [toggle|open|close]`, `session lock`, `session logout|suspend|hibernate|reboot|poweroff`, which open the session menu that asks, `clipboard [toggle|open|close]`, `player [toggle|open|close] [OUT]`, `notifications centre`, `notifications dnd [toggle|on|off]`, `screenshot [region|window]`, `settings [open] [PAGE]`, `widgets [toggle|edit|done]`), hand over what the person chose (`launcher handed N`, `clipboard handed`, `screenshot stop`), start a timer of the session's the person chose (`timer start N`, N a whole number of seconds from 1 to 86400, and `timer pomodoro`; no label, which would be the look's words in the shell's notice), or are an event of the look's own bar or dock (`bar EVENT [N]`, `dock EVENT`). `N` is a number, `OUT` an output, `PAGE` a page of the settings; an entry may end in `…` only in place of one of those (`victi-shell msg launcher handed …`). Nothing else: no order that changes a setting, the wallpaper, the dock, the widgets, the look or the lock (`settings set`, `look apply`, `session unlocked`, `… now`); a look offers settings with `[[suggest]]`, and the person accepts. Whatever the words, the shell refuses a change of the settings from a program a part's logic ran (it carries the look's token, `VICTI_LOOK_TOKEN`).
    - `metator` only as `metator msg action A`, with A one that moves the view: `toggle-overview`, `switcher-next`, `switcher-previous`, `switch-workspace-up`, `switch-workspace-down`, `focus-workspace-previous`, `focus-left`, `focus-right`, `focus-up`, `focus-down`, `focus-output-left`, `focus-output-right`, `toggle-scratchpad`, `next-layout`, `previous-layout`. Never `spawn`.
    - never a program that runs whatever it is given: `scaena`, `pleamar`, `victi-look`, `victi-plugin`, `victi-config`, `env`, `systemd-run`, `setsid`, `nohup`, `nice`, `ionice`, `taskset`, `timeout`, `stdbuf`, `xargs`, `busybox`, `flock`, `script`, `unshare`, `nsenter`, `chroot`, `sudo`, `doas`, `pkexec`, `su`, `runuser`, a shell (`sh`, `bash`, `zsh`, `fish`…, a versioned name `bash5` too), an interpreter or command language by the start of its name (`python3.12`, `perl5.38`, `ruby`, `node`, `lua5.4`, `gawk`, `sqlite3`, `emacs`, `expect`, `gjs`…), a program loader (`ld-linux*`, `ld.so`), with any words; nor, with any words, a program that tells the system's services anything (`systemctl`, `loginctl`, `busctl`, `gdbus`, `dbus-send`, `qdbus`, `systemd-*`), types or clicks into windows (`wtype`, `ydotool`, `dotool`, `xdotool`), writes to sockets (`nc`, `socat`), is part of VictiDE itself (`victi-lock`, `victi-session`, `victi-settings`…), starts programs now or later (`gio`, `gtk-launch`, `dex`, `flatpak`, `flatpak-spawn`, `at`, `crontab`, `uwsm`), wraps another (`time`, `strace`, `bwrap`, `firejail`, `tmux`, `screen`, `watch`, `parallel`…) or reads commands of its own language (`ed`, `ex`, `dc`, `gdb`, `npx`, `uv`, `pipx`…). This list can never be whole, so the approval does not lean on it (below).
    - a terminal emulator (`foot`, `kitty`, `alacritty`, `xterm`, `wezterm`, `gnome-terminal`, `konsole`, `ptyxis`, `ghostty`, `xdg-terminal-exec`) only bare: it opens the person's terminal, nothing more.
  - **what a program can do is said beside it, and only what is understood is said plainly.** A program does what the words, the files and the folder it is given tell it (`sqlite3` fed `.shell …`, `less` or `man` with `!sh`, `make` in a folder with its own Makefile), and no list of programs can know them all. So an entry is said in plain words only when its program is in a short table of what is understood with those very words: `victi-shell msg ORDER` of the orders above ("gives the shell the order …"; several are one line, and the session's own are said in capitals, below), `metator msg action A` of the actions above ("asks the window manager to …"), a terminal emulator alone ("opens a terminal window for you"), `date` alone, `notify-send` ("shows notifications under any name, such as another program's": its sender's name is one of its words), each by its bare name (`/opt/x/foot` or `./foot` is another file, and a part's entry with a path is refused). Every other entry, whole or ending in `…`, is shown as "runs PROGRAM …: TREAT THIS AS ABLE TO DO ANYTHING YOU CAN DO", as loudly as the other strongest warnings, with what is known of it beside: `pactl` "can load any module into the sound server", `xdg-open` "opens any file or address with the program set for it", `grim` "sees and records what is on your screen", `wl-copy` "sees or sets what you copy", `rm` "can change or delete any of your files", `find`, `sed`, `git`, `less` "with some arguments it runs any other program", "with any arguments the look chooses" for an open entry. A program that writes files where it is told (`magick`, `cp`, `tee`, `curl`, `sed`, `tar`…) is shown as one that "CAN PUT A PROGRAM AMONG THOSE THAT START WHEN YOU LOG IN".
  - **what repeats is said once, and nothing is left out.** What is shown (`victi-look info`, the install and apply dialogs) is shorter than the lines the approval keeps, and stands for every one of them:
    - a sentence several parts say is one line that names the parts first, in the words for one part or for several: "bar: takes the keyboard while it is open, …", "bar, dock, launcher: take the keyboard while open, once you open one (a key, or a press on it): what you type then goes to it, not to your windows";
    - within one part, an ask that holds another whole is the one shown: `notifications.*` for `notifications`, `clipboard.*` for `clipboard`, `clipboard.image` and `clipboard.set`, `thumbnails.*` for `thumbnails`, `window.*` for `window.activate`, `window.minimize` and `window.close`, `shell.freeze` for `capture`. Only these: `window.*` does not stand for `window` (its line says nothing of reading titles), nor `audio.*` for `audio.spectrum`;
    - two or more orders to the shell are one line that lists each word for word, those that differ only in their last word together: "gives the shell these orders (each opens something for you, hands over what you chose, or reads): clipboard handed; launcher handed 0|1|3; screenshot region|stop; widgets edit". The session's own are a line in capitals, first: "CAN ASK TO LOCK, LOG OUT, SUSPEND, RESTART OR POWER OFF (session lock|logout|suspend|reboot|poweroff: the session menu opens and asks you; the lock at once)", naming only those the look lists. Two or more pages of Settings are a line that names each page;
    - several entries of one program that carry the same warning are one line that keeps every entry's words: "runs pactl (get-sink-volume @DEFAULT_SINK@; list short sinks): TREAT THIS AS ABLE TO DO ANYTHING YOU CAN DO …". Entries that end in `…` carry another warning ("with any arguments the look chooses") and so another line; two programs never share a line, and an entry whose words hold `;`, `|` or a bracket is never put in a list;
    - the lines in capitals come first, and a **shell look's** first line of all says what it is: "THIS LOOK IS A PROGRAM: IT RUNS ITS OWN CODE WITH YOUR RIGHTS AND CAN DO ANYTHING YOU CAN DO (read your files, see what you type, show windows that look like other programs'). Use it only if you trust its author as you would trust any program you install. The lines below say what it asks VictiDE for; they do not limit what its own code does" (kept as the line `shell`). Nothing after it reads as a limit on the look's own code: a service's words that hold a limit ("never hidden files …") say, in a shell look, that the limit is the service's.
    - what a look writes reaches a line only in a form that cannot say more than it is: a part's name is one of the kinds (checked before anything is folded), a service's name letters, digits and `_ - . * :` (at most 64 bytes), a `run` entry with any sign a list is written with (`;`, `|`, a bracket, a quotation mark, a comma or colon before a space) or a character that does not show is quoted, its own quotation marks escaped, and never listed beside another entry; a text quoted in a warning has its quotation marks escaped; every line is cleaned in one place (victi-config's `shown`): a control character, a character that turns the text round (bidirectional overrides and isolates) or that does not show (zero-width, soft hyphen, tag characters) is shown by its code (`\u{202E}`). The look's name, author, licence and description (and a plugin's), its options' labels and a suggestion's reason may hold none of these at all: such a manifest is refused.

    The approval keeps and compares the lines as before, one per thing asked (**Approvals**, below): an update that adds a part to a line several parts share, an order to the list or an entry to a program's asks for more, and what it added is said line by line.
  - **what a part's programs are given besides their words.** scaena holds a part's logic to its command lines in what it hands them too: no input of its own (`run`'s `{ input = … }`, `spawn`'s `{ stdin = "open" }`, a `stdin` file: the look's files are its author's input); they start in the person's home folder, whatever `cwd` says, and a terminal element's `folder:` may only name the home folder too (a program that reads its settings or build files from where it starts, `make`, `git`, a terminal's shell, would read the look's); of variables, only a program's language, time zone, colours and size (`LANG`, `LANGUAGE`, `LC_*`, `TZ`, `TERM`, `COLORTERM`, `NO_COLOR`, `FORCE_COLOR`, `COLUMNS`, `LINES`), each with a plain value, in `run`, `spawn` and a terminal's `env:` alike (`SHELL`, `EDITOR`, a loader's or a terminal's config path would make the approved program run another). A program is named by its name alone, never a path, and scaena finds it in the folder it is installed in and the system's folders (`/usr/local/bin`, `/usr/bin`, `/bin`, the `sbin`s, `/run/current-system/sw/bin`), never through the session's `PATH`, so what the approval names is what runs; its own folder only if only the administrator can write it and every folder above it (installed in `~/.local/bin`, the folder is shared with whatever any program of yours puts there). A link a program prints in a part's terminal (Ctrl+click) opens only if the part may run `xdg-open` with it, and a file's link there only shows the file's folder; in any terminal, VictiDE's own too, a link to a file that would run something when opened (a program, a script, a `.desktop` launcher) shows its folder instead. And a part's logic does not type or paste into its terminals (`terminal.write`, `terminal.paste`): a pager or an editor shown in one runs whatever is typed into it, so only the person's keys reach it.
  - **a part's logic is its source.** A `.luau` file that is compiled Luau (bytecode: it starts with a byte below a tab, or holds a NUL) is refused at install, and scaena loads a logic and what it `require`s only as text: Luau runs bytecode as it is, unchecked.
- **The scene told chooses what it hears.** Another scene's `say` reaches only `emit`, `fact` and `text` of the names the scene told lists in its `permissions { heard: … }` (VictiDE's bar: `heard: "osd.line"`; Planum's panel: `heard: "menu_toggle", "menu_open", "menu_close", "desk_menu"`); never a `submit`, a `focus`, a key or a press. The launcher, the screenshot tool, the clipboard, the welcome tour, a plugin's popup and the dialogs (a scene using a `polkit`, `netagent`, `pairing` or `auth` service, or answering Bluetooth pairings) hear no other scene at all, whatever they list, and take an order that changes them (`emit`, `fact`, `text`, `submit`, `focus`, `quit`, a key or a press) only from the program that started them, the shell's supervisor: no other program of yours, a look's among them, answers a password dialog or accepts a pairing with `scaena --say` (they may still be read, `get`, `watch`, `describe`, a secret field hidden). A shell look's own scenes (Vitreus's) hear any name from each other, as they did (`--heard-from-any`); never a dialog of VictiDE's.
- **Approvals** are kept in `$XDG_STATE_HOME/victi/look-approvals.toml`, one entry per look id, with the version and content hash (SHA-256 over every file's path, executable bit and SHA-256, in path order) approved and the permissions approved, as lines: `service PART NAME`, `run ENTRY` (each `run` entry whole, as written, a last `...` as `…`: `run victi-shell msg session lock`; a program found only in the logic, by its name), `bin bin/FILE`, `network`, `settings` (a shell that changes VictiDE's settings), `optional PROGRAM` (`[shell.optional]`), `run ?` (its logic runs a program whose name is worked out as it runs). An approval is of the look's files: as long as they are the same files (the same hash), it stands whatever a newer VictiDE reads in them (an update of VictiDE that reads the same commands otherwise, as 0.3.0-rc.4 did, does not take it back).
- **Other files of an approved look: one rule** (victi-config's `Approvals::standing`), applied alike by `victi-look`, the supervisor and Settings, whatever brought them: an upgrade or a downgrade of its package (the system folder), a new `.victilook` installed over it, the person's copy edited (the user folder).
  - **No more** means: every line the look asks now was among the lines approved. A program, service, own program or optional program added (or renamed: the new name is one added), the network or settings access newly asked, a program named as it runs newly found: more. Fewer of anything: not more. The version does not count, so a downgrade is held to the same rule.
  - **Asking no more: carried over.** The supervisor applies it, and, being the person's own session, records in their own approvals file the new version and hash with `carried_from` (the version approved) and `carried_hash` (its hash); its log says so, `msg look status` says `carried_from`. Settings shows it as allowed ("asks for no more than VERSION, which you allowed"); `victi-look list` says "carried over when it is next applied".
  - **Asking more, or not comparable: not run.** The session starts with VictiDE's own shell, and the person is told once, on screen: a notification ("Your look is not in use") saying the version, the one they allowed and what was added in words, with **Show in Settings** opening Appearance, where the look's card says the same ("Now also runs jq") and its details old against new; Apply there asks for exactly that. `msg look status` says it too (`state` `refused`, `reason`, `added`, `allowed`). Told once means once for those files (`told` in `look-state.toml`): not again at every start, again for other files or after the look was applied. Not comparable: an approval recorded by a VictiDE before these lines had `settings`, `optional` and `run ?` (no `form` in the file) cannot say whether those were allowed, so files that ask any of them are refused with the notice, never carried, until allowed again; files that ask none of them compare as above. The same for an approval of form 2 (before the lines that come with a look's kind were kept: `shell`, `keyboard PART`, `typing PART`, `programs PART`, `imitation PART`, `window PART`, `logic PART`, and a plugin's `metator`): other files that have one are asked for again, so an update cannot add a launcher, the keyboard, a window, logic, or turn a parts look into a shell look, unasked. Files approved as they are stay approved.
  - **Nothing run as root, and nothing a package runs, writes an approval.** `victi-look install --system` records none; a package's files never do; only the person's own session (the supervisor), `victi-look` run by them and their Settings write their own approvals file.
  - **A look removed while in use** (its package removed it, or the person's copy went): the next start uses VictiDE's own shell, and the person is told once ("The look \"ID\" is not installed any more"), with the same button.
  - **The person's own copy shadows the system's** of the same id (§2): an upgrade of the package does not reach them until they remove theirs; `victi-look list` and the look's card in Settings say so ("Your copy; the system has VERSION"). The rule above applies to whichever copy is used.
  - **Who can change the files.** Writing the system folder needs root, and root can do anything the approval would guard: out of scope. A program running as the person can write their own folder, but also their approvals file and anything else of theirs, so the approval is no defence against it; what the hash gives there is that any change of the files is seen (recorded as carried with the old hash) and that files asking for more are refused and said.
- **What the shell does for a part**, named in its `services` like a scene's service, and shown in words of its own. A part's scene only asks (a line of text the shell follows: a bar's `shell.req`, a dock's `dock.req`, the widgets' `wid.req`, the launcher's `files.q`, `files.req`, `plugins.q`, `plugins.req`…) and is told (the shell's feeds: `wm.windows`, `notif.list`…); the shell does the thing and chooses what to tell. A look's part is held to a short list of what is harmless for its kind and gets the rest only with the word that names it; what it may not ask is not done (and said in the shell's log), what it may not see it is told empty:

  | word | the approval says | what it gives a look's part (without it) |
  |---|---|---|
  | `shell.session` | "CAN LOG YOU OUT, RESTART OR SHUT DOWN at any time …" | a part `session` that replaces the session menu logs out, suspends, hibernates, restarts or shuts down (without it the menu may still lock, at a look's pace, and open Settings) |
  | `shell.clipboard` | "SEES EVERYTHING YOU COPY …" | a part `clipboard` that replaces the clipboard history is fed what was copied, and puts back or takes away an entry (without it the history it shows is empty); any part is shown what a plugin that reads the clipboard history shows (its search answers among them) |
  | `shell.notifications` | "SEES YOUR NOTIFICATIONS, their text included (sign-in codes, message previews, mail subjects), and can clear them all" | the latest notifications with their text (`notif.list`), and Clear (without it: an empty list; the count, `notif.count`, is told to all) |
  | `shell.windows` | "sees the titles of your windows and which program each is, and can bring any window forward, minimize, move or close it …" | the windows' titles and programs (`wm.windows`, the focused one's in `wm.state`, a dock's window menu), and a window's own actions by its id: bring forward, minimize, move to a workspace, close; a dock's Quit. A secret window's title (a window rule's `secret`, a password manager's by default, a password, polkit or secret prompt's, a portal picker's) is never told to a look's part, with the word or without, nor by limen to any program that lists windows (`wlr-foreign-toplevel-management`, `ext-foreign-toplevel-list`): there it has an empty title and keeps its program's id for the icon. A private browsing window is not secret by itself: browsers do not mark one in a way that can be relied on (Chromium-based browsers not at all; Firefox in its title, in the words of its interface's language), so a window rule says it (Settings, Window rules; in metator.toml, for example `[[rules]] app_id = "firefox"`, `title = "*Private Browsing"`, `secret = true`, in the words the browser shows) |
  | `shell.files` | "sees the names of your files and folders, lists any folder you can read, and opens them … (never hidden files or folders, nor the folders that hold keys, passwords and browser profiles)" | a launcher's file search and folder listing (`files.q`), and opening, showing or copying a row (`files.req`). Opening a row runs nothing: a folder, and a file of the known document and media types (pictures but SVG, PDF, EPUB, DjVu, plain text, Markdown, CSV, RTF, OpenDocument and Office Open XML documents, common video and audio; victi-shell's `files::open::OPENED`), opens with the program set for its type; any other file (a program, a script, a `.desktop` file, a page, an archive, a file with no known type) is shown in the file manager instead, never opened. Every decision follows links: a link with a plain name to a kept folder or into one (`~/dotfiles` to `~/.config`) is what it leads to, shown nothing and opened through to nothing, and a row is looked at again as it is acted on. Never, whatever the word: a hidden file or folder or anything inside one (`~/.ssh`, `~/.gnupg`, `~/.password-store`, `~/.local/share/keyrings`, the browsers' profiles), the folders of settings and data (`$XDG_CONFIG_HOME`, `$XDG_DATA_HOME`), a home's `Private`, `/root`, `/proc`, `/sys`, `/run`, `/var/lib`, `/etc/ssl/private` |
  | `shell.plugins` | "sees all that the plugins you enabled show, what they fetch from the internet or get from programs included, and uses them for you: chooses in their menus, presses their buttons and types into their fields" | what a plugin that reaches the network or runs programs shows; choosing in a plugin's menu, pressing in its popup or widget, typing into its field |
  | `shell.pins` | "changes which programs are kept in your dock and panel" | keeping, dropping and moving a program on the dock or panel |
  | `shell.updates` | "sees which of your programs have updates waiting, starts the update in a terminal and puts off the reminder" | the list of updates (`upd.list`; the count is told to all), Update now and Later |
  | `shell.widgets` | "adds, removes, moves and changes your desktop widgets (kept in your settings)" | a widgets part's changes of `[widgets]` in shell.toml: add, remove, move, place, size, set |
  | `shell.weather` | "sees the place you set for the weather and its forecast …" | the weather's figures and place (`wx.*`) |
  | `shell.freeze` | "CAN TAKE PICTURES OF YOUR SCREEN at any time …" | a screenshot part is shown the frozen screen it is picked from |

  The words of the tools a look's parts may bring (`shell.commands`, `shell.web`, `shell.ssh`, `shell.copy`, `shell.notify`, `shell.previews`, `shell.awake`, `shell.rates`) are in §1, "What the shell does for a part". Any other `shell.` word is refused. **A plugin's** indicator, popup, widget and search answers reach a look's part only when the part has the words for what the plugin reads: the clipboard history `shell.clipboard`, notifications `shell.notifications`, windows `shell.windows`, media `media`, network `network`, and `shell.plugins` for one that reaches the network or runs programs; a plugin that needs none of these (a calculator, the processor's load) is seen by every part. The lyrics of what plays (`lyrics.data`) are told only to a part that uses `media`. A line of the shell's reaches a look's part only when its kind is decided to be told it (victi-shell's `asks::TOLD`): the style, the options and which output is meant to every part; the bar's settings to a bar; `dock.*` to a bar or a dock; the session's blockers (`session.*`) to a session menu; the files' answers to a launcher; `wall.*` to a wallpaper; the colours taken from the wallpaper (`wp_*`) to every part; whether the screen is shared (`screen.shared*`) to a bar; the battery's charge, the session kept awake and the timers (`charge.*`, `awake.*`, `tim.list`) to a bar and widgets; the exchange rates and the SSH host names (`fx.*`, `ssh.hosts`) to a launcher; and so on. A line no decision names (one added later) is told to no part of a look, and said once in the shell's log. Of a plugin it may not see, a panel is told only which it is (its id, name and glyph), so it may still draw it and open its popup, which VictiDE draws; it is not told its text, tip or menu, may not press it, and its launcher's words are not even asked of it.

  **Without a word**, a look's part may ask: a bar, the workspaces and the layout (`wm focus-workspace`, `switch-workspace-*`, `toggle-mode`, `switch-layout`), the notification centre and do not disturb, the session menu and its actions in their asking form (the lock at a look's pace), the player, the night light (at most twice in ten seconds), Settings on a page, a plugin's popup; a dock, starting its programs and its menu (a window's title only with `shell.windows`), never what starts at login; bringing a program's window forward, minimizing or showing it needs `shell.windows`, since the shell cannot tell a person's press on the dock from the dock's own logic choosing to give a window the keyboard while a password is being typed elsewhere. Every dock part is shown in its approval as one that "sees which programs are running and which one you are using (as any dock does), and so when a password manager, a browser or a password prompt opens": it is told so (`dock.wm`), which is what a dock is for; widgets, their edit mode, launching, do not disturb, the night light, Settings, the player, the workspaces; a launcher, starting a program, a plugin's answer chosen.; a bar and widgets, the session's timers (at most eight, a short label each). Nothing else. Under their words: the session kept awake (`shell.awake`), the lyrics of what plays (`media`, and only while `[player] lyrics` is on), the weather fetched for a bar's calendar (`shell.weather`), the updates started or put off from the widgets (`shell.updates`), a file's preview (`shell.files` and `shell.previews`), a screenshot's text or picture on the clipboard (`shell.copy`) and its notification (`shell.notify`), and a launcher's typed command line, web search or SSH connection (`shell.commands`, `shell.web`, `shell.ssh`; never while the session is locked, the words never written to the log). The rates (`fx.*`), the SSH host names and a file's or clipboard entry's preview are told only to a part with their word.

  Lines that come with the parts themselves, unasked, are kept by the approval too (an update that adds one is asked again: an approval of an older form, which did not keep them, is not carried over to files that have one): a part named `launcher` "SEES EVERYTHING YOU TYPE INTO IT (as any launcher does: searches, commands, a password typed there by mistake)" (`typing PART`); a dock "sees which programs are running …" (`programs PART`); a part that takes the keyboard (`keyboard PART`); a part's Luau files, by name: "holds logic of its own (bar/bar.luau): the author's code, which hears what you type into it and does what this approval lists" (`logic PART`; a look without one says it "asks for nothing: no logic (Luau), no programs, no services, never the keyboard", in `victi-look` and Settings alike); and a part, or a shell look, whose scenes or logic hold a text like a password prompt's (a row of dots, the words of a login, the check a lock face passes) is said with a WARNING: "VictiDE asks for your password only on its own lock screen and in its own password dialogs, never inside a look" (`imitation PART`). A shell look's scenes are read the same way: one that takes the keyboard is said to take "EVERY KEY YOU TYPE, AT ANY TIME, without being opened"; its windows (`kind: window`) are said ("OPENS WINDOWS OF ITS OWN, which the window manager places and focuses as any program's", `window shell`), and one titled or named as another program's (a password manager, a password, polkit or secret prompt, a portal picker, a browser, a mail or chat program, a terminal, VictiDE, or a title like a password prompt's, read by its letters alone) with a WARNING naming whose. It is not refused, since an honest part says "password" too (a network's error). While the session is locked nothing of a look's parts is drawn or given the keyboard: only the lock's surfaces are.

  **The whole keyboard.** A surface that asks for it (`keyboard: exclusive`) gets every key typed, into any window, so a part that took it as it liked would be a keylogger, or would draw a password prompt and take what is typed. Only the parts whose kind needs it may ask: the bar and the dock (their panels and menus), the launcher, the notification centre, the session menu, the player, the clipboard's history, the screenshot tool and the widgets (a note, a field, their edit mode's keys); victi-config refuses `keyboard: exclusive` in a wallpaper or an on-screen display at install, and the approval says of a part that asks it "takes the keyboard while it is open, once you open it (a key, or a press on it)" (of several, in one line that names them). Said, not kept as a line: it comes with the kind. As it runs, scaena gives it only just after you opened **that part**: a key or an order of yours (the shell tells the part `summon` before what opens it), a press on VictiDE's own bar or dock that opens it, a press on the part itself, or a press on another part of the same look that may take the keyboard itself and whose button opens it (the shell sends `summon` with that order only if you pressed or typed into the asking part within 5 s: it asks the scene, or reads the press scaena noted on the program the part ran). A part your key opened may hand that on, once, to the part it has open a menu (Planum's launcher key opens its panel's menu). A press on the wallpaper opens nothing for typing, whatever it then asks: scaena counts a press only for the scene pressed. Widgets should ask only while a field of theirs is written in or their edit mode is on, so the windows keep their keys while widgets are on the desktop; a press on a window or on the wallpaper takes the keys back. The part keeps the keyboard while the surface asks for it and is open; once it lets it go, it takes it again only when you open it again. Otherwise the surface is given the keyboard only when you click it (`on_demand`, which in VictiDE is no keyboard at all) and scaena's log says why. The overlay layer (above full-screen windows) the same way: only the launcher, the notifications, the on-screen display, the session menu, the player, the clipboard and the screenshot tool; any other part's overlay surface is put on the top layer. And whatever a look asks, limen gives the keyboard among the surfaces that hold it to VictiDE's own password and consent dialogs first (polkit, the network's, the portal's screen sharing), draws them over every other layer surface (a full-screen overlay made after them neither hides them nor takes their presses), and never gives it to one smaller than 32 x 32, fully transparent or with no input region worth the name. While a surface of a program that is not VictiDE's own holds the keyboard (a look's part, a plugin's, a launcher of yours), limen draws an amber band along the edges of that screen, over everything: what you type goes to that program. One exception: the parts of a look of parts that the shell runs from a system looks folder (`victi/looks` in the system's data folders: `/usr/share/victi/looks`, where VictiDE's package puts its own), when that look's folder, every file in it and every folder above it belong to root alone, are writable by no one else and hold no link. Such a look is the system's as VictiDE's own scenes are, and limen draws no band for it; every other rule above still holds for it. The shell decides this from where it found the look, never from anything the look says, and tells limen only by how it hands over the connection of that look's scenes. An installed look in your home, a look in a system folder that fails that test, a shell look (`kind = "shell"`) wherever it is, and every plugin keep the band. A look's scenes and the programs it starts are never given an input method, a virtual keyboard or the clipboard's control, never take the window manager's shortcuts away and never lock the pointer.

  **No window, no lock screen, its own files.** A part's scene has no `kind: window` (a window is placed and focused like any program's, with the title and the name the scene gives it: it could pass for a password manager and take what you type into it) and no `kind: lock`: victi-config refuses either at install, and scaena does not start such a scene in a part. A part keeps its saved things (scaena's `files`) in a folder of its own, `~/.local/share/scaena/looks/ID/PART/`, that the shell names for it (`--owner`): never the folder of VictiDE's own scene of the same name (`~/.local/share/scaena/widgets/` holds the notes written into VictiDE's widgets), nor another look's. A part never imports a network connection (`network.import`, which reads a file of its choosing), whatever it asks.

A few services of the scene's own are said in plain words too, since their names say less than what they allow: `capture` ("CAN TAKE PICTURES OF YOUR SCREEN at any time"), `clipboard` ("READS WHAT YOU COPIED, at any time, passwords among it, and the pictures and file names you copy"), `clipboard.set` (replaces what you copied with any text), `env` (reads the session's language, time zone, user name and which desktop it is: a part's `sys.ask("env", NAME)` answers only `LANG`, `LANGUAGE`, `LC_*`, `TZ`, `USER`, `XDG_CURRENT_DESKTOP`, `XDG_SESSION_DESKTOP`, `XDG_SESSION_TYPE`, `DESKTOP_SESSION` and `COLORTERM`, never another variable, which may hold a secret), `notifications` and `notification_history` (every notification with its text: codes, message previews), `thumbnails` (small pictures of every window), `window` (every window's title), `window.activate` and `window.restore` ("BRINGS ANY WINDOW FORWARD and gives it the keyboard, at any time: what you are typing then goes to that window"), `window.minimize`, `window.close` ("CLOSES ANY WINDOW, at any time: a program may lose what was not saved"), `window.*` (all of these), `audio.spectrum` (enough to make out a voice in a call), `tray.*` (presses other programs' tray menus), `apps.launch` (starts any of your installed applications), `system.processes` (sees every running program and its command line). The `session` service (scaena's own orders to the session: lock, log out, restart) is never granted to a look: a part asks the shell with `shell.session` (`victi-shell msg session …`), which asks programs that want to wait and keeps a look's lock to its pace.
- **The orders a look sends the shell** (`victi-shell msg …`, from a `run` entry, a shell look's `[shell.msg]` command or any program a look starts) are checked by the shell, whatever the `run` list allows. It knows a look's processes by what the kernel says of the connection: the program and every process it descends from. Below the host of a look's parts, a part's own scene process, or a process the supervisor started for a shell look, it is the look's; the look's token (`VICTI_LOOK_TOKEN`) is a second sign, and dropping it changes nothing. A part's programs (`run`, `spawn`) run in the look's box (scaena starts them through `scaena box-run`: a user, PID and mount namespace of their own below a process named `victi:look` that nothing inside can see, signal or rename), so one that forks twice, starts its own session and clears its environment is still the look's; the window manager then takes from it only an action of the view's (`metator msg action …` of those listed above), and limen offers it, as every client of a look's, neither an input method, a virtual keyboard nor clipboard control. The part is answered when its program ends; what the program left running stays in the box, and killing the program (`kill(id)`, a part that goes) ends the box. A caller it cannot look at is treated as a look's part.
  - **A look's part** may send only orders that open something for the person or say something, or hand over between its own parts: `look [status]`, `wallpaper [show|status]`, `night-light [status]`, `updates [status]`, `widgets list`; `launcher toggle|open|close [OUTPUT]`, `session [toggle|open|close]`, `session lock|logout|suspend|hibernate|reboot|poweroff` (the menu opens and asks; the lock at a look's pace), `clipboard [toggle|open|close]`, `player …`, `notifications centre`, `notifications dnd [toggle|on|off]`, `screenshot [region|window]`, `settings [open] [PAGE]`, `widgets [toggle|edit|done]`; `launcher handed N`, `clipboard handed`, `screenshot stop`; and `NAME EVENT [N]` to one of its own parts among `bar`, `dock`, `osd`, `notifications` and `player`, with an event that is not one of the shell's own orders and N a number. Never an action at once (`session poweroff now`), never a change of the settings, the wallpaper, the dock, the widgets, the night light, the clipboard history, updates, the look or plugins, never an event to the launcher, the screenshot tool, the clipboard or the session menu.
  - **A shell look** may send every order that reads, opens or acts; it changes what is kept (settings, wallpaper, dock, widgets, plugins, the look) only when its manifest says `[shell] settings = true`, which the person approves.
  - **No look** says the session was locked or unlocked (only the lock does), or runs a plugin from a folder. A look may lock the session, but not within a minute of an unlock and at most once a minute, so a look that locks after every unlock cannot keep the person from Settings. Anyone's order to lock (a key or a hot corner a look suggested, a script) is not carried out within a second of an unlock or of the last one; the lock starts one lock at a time and answers a lock asked while it locks or is locked with that, so orders in a row never make it flicker.
  - `settings watch` and `plugin watch` (a connection told every change) pass the same check as the orders: a shell look may have them, a look's part may not.
  - While the session is locked, the shell carries out no request of a scene, VictiDE's or a look's: every request the scenes make (a bar's, dock's, launcher's — its file search and folder listing included —, a plugin's, the session menu's, clipboard history's, player's, screenshot tool's, widgets' or welcome tour's) passes one place that refuses it until the unlock.
- Signature (§5) is shown, never required by default, and never replaces the approval.

## 5. The package: `.victilook`

**A tar archive compressed with zstd** (`application/x-victi-look`, extension `.victilook`). Chosen over zip because a tar entry says its type (regular file, directory, link, device), so refusing links and devices is checking one field, where zip has only optional Unix modes in an extra field; a zip's central directory and its local headers can disagree (the same archive lists different files to different readers), tar has one sequence; tar streams, so size caps hold while reading; zstd is what pacman packages use, fast to unpack, and a stream that grows past the caps is stopped as it decompresses.

Rules (checked by `victi-look verify` and before anything is written by `install`):

- `look.toml` at the root, valid (§1). `files.sha256` at the root: one line per file, `HEX  PATH` (sha256sum's format), sorted by path, every file of the archive but itself and `files.sha256.minisig`, and no file the archive does not have.
- Entries: regular files and directories only. **No** symbolic links, hard links, devices, FIFOs, sparse or GNU long-link entries (pax `path` headers for long names are read). Names: relative, UTF-8, no `..` and no `.` component, no leading `/`, no `\`, no NUL or control characters, no empty component, at most 16 levels and 255 bytes; no two entries with the same name (or names that differ only in case).
- No executables (any `x` bit), except files under `bin/` of a `shell` look, which `verify`, `info` and Settings flag loudly: "this look runs its own programs with your rights". Installed files are 0644 (directories 0755, `bin/` files 0755), whatever the archive says.
- Caps: 16 MiB a file, 64 MiB unpacked in all, 4096 entries; a stream that exceeds one is refused while it is read.
- **No install scripts of any kind.** The format has no hook, no `post_install`, nothing that runs: installing is unpacking checked files into a folder. A look's scenes run only when the look is applied, under §4.
- **Signature, optional**: `files.sha256.minisig`, a minisign signature of `files.sha256`. `verify` says *signed by KEY* (a key in `/etc/victi/look-keys/*.pub` or `~/.config/victi/look-keys/*.pub`, named by its file), *signed by an unknown key ID*, *not signed*, or refuses a signature that does not match. minisign over ssh-sig: one small, fixed format (Ed25519, a key id, a trusted comment), verifiable in pure Rust (`minisign-verify`) without a running agent or an `allowed_signers` file, and the tool is packaged everywhere.

`victi-look` (victi-session's `look/` crate):

| Command | Does |
|---|---|
| `victi-look pack DIR [-o FILE] [--sign SECRET_KEY]` | checks DIR as `verify` would, writes `files.sha256`, signs it with `minisign` if asked, packs `ID-VERSION.victilook` |
| `victi-look verify FILE` | every rule above, the signature, the look's kind rules (§4); prints what it found; status 0 only if it would install |
| `victi-look check DIR\|ID [--scaena PROG [--scenes DIR]]` | the checks the supervisor runs before applying: the manifest, the kind's rules, the shaders with naga, the scenes with `scaena --check` (a part's scenes where they run, beside the `lib/` of VictiDE's scenes: those of `--scenes`, else those installed beside `victi-look`) |
| `victi-look install FILE [--system [--root DIR]] [--yes [--program]]` | verify, show the permissions (parts, shell), ask (or `--yes`), unpack into `ID.new` beside the target and rename it into place (an update replaces the old folder whole); records the approval. A **shell look** is asked a second time, as a program by its author: the person types its id (or says `--program` where no one can be asked; `--yes` alone does not install one). Settings asks the same in a second dialog ("NAME is a program": "NAME is a program by AUTHOR … Go on only if you trust AUTHOR as you would trust any program you install"), after Continue… in the first. An update signed by another key than the copy installed (or not signed, where that one was) is asked for again, whatever it asks |
| `victi-look list [--json]` | installed looks, user and system, with which is active |
| `victi-look info ID\|FILE [--json]` | the manifest, what it changes, its permissions, its signature, whether this VictiDE can apply it |
| `victi-look remove ID` | the user's folder of that look (never a system one; never the active look: apply another first) |
| `victi-look approve ID [--program]` | records the approval of the installed look (Settings' consent dialog does this); `--program` for a shell look, the same second word as at install |
| `victi-look export [-o FILE] [--id ID] [--name NAME]` | the person's changes to the look in use as a derived look of it (§11): the options they set, their arrangement, victi.toml's `[theme.palette]`, their wallpaper; packed |
| `victi-look new --from ID DIR [--id NEW] [--name NAME]` | a derived look of the installed look `ID` to start from, with its base's options and extension points listed (§11) |

Nothing contacts the network: there is no gallery. A double click on a `.victilook` (the MIME type `application/x-victi-look`, `victi-look-install.desktop`) runs `victi-settings --install-look FILE`, the install dialog.

## 6. Settings

Appearance → **Look** (first on the page; found by "look", "theme", "setup", "style", "skin"):

- a card per installed look: its preview (the dark or light one, as the scheme is), name, author, a kind badge (Style, Parts, Shell), "In use" on the active one, "Needs VictiDE 0.4.0" on one this VictiDE cannot apply (dimmed);
- **Apply** (a parts or shell look first shows its permissions: Apply asks), **Revert to previous**, **Details** (description, licence, version, what it changes, its permissions and signature, its suggestions with a tick each and **Apply ticked suggestions**), **Remove** (user looks, not the active one);
- **Install from file…** (the portal's file chooser), **Export my look…** (saved to the Documents folder, the path shown);
- the install dialog (`victi-settings --install-look FILE`): name, author, kind, signature, and for parts and shell looks every permission (new ones marked on an update), Install / Cancel;
- the look in use's own options (its `[options]`, §1), each a row named after the look, of any kind the schema has (switches, choices, numbers, sliders, texts, lists);
- every control is a row of the page: Tab, arrows, Enter and Escape reach all of it; no logo (the logo is About's).

## 7. The looks VictiDE ships

Four come with VictiDE: VictiDE (`victi`), Victi Classic (`victi-classic`), Planum (`victi-planum`), a desktop in the classic manner, and Vitrum (`victi-vitrum`), a glass desktop.

- **`victi`** (VictiDE): the shell's own look. Empty style, no face: the lock's and the login screen's own layout is the built-in face every face falls back to. A preview of each scheme.
- **`victi-classic`** (Victi Classic): the same parts, set differently through tokens and the layout preset alone: the bar as one strip of glass along the edge (`bar_strip`), islands flush with it and squarer (`radius_island` 4, `island_gap` 2), denser glass (islands, sheets and the dock tinted more and dimmed less), smaller panel radii, quicker springs, a cooler frame palette; and a face for the lock and one for the login screen (the time and date small in the top left corner, the battery or the machine's name top right, the person and the zone low on a band of shade, bottom left; the login card in the left third). Style only: it installs and applies without a question.
- **`victi-planum`** (Planum): a classic desktop of its own.
  - Its own parts: one panel along the bottom of every screen, flush
    with the edge (an application menu, a pager, the programs' icons,
    the tray, the indicators with their popups, a two-line clock, a peek
    strip), the launcher's order handed to that menu, and VictiDE's
    wallpaper with a generated picture of its own and a desktop menu.
  - Its style: neutral greys and a sky-blue highlight, nearly square
    corners (one radius per class: window 3, surface 3, control 2), solid
    surfaces, window frames in its colours with neutral hairlines.
  - Options of its own (§1, Options): the panel's position (bottom or
    top), titles on task buttons, the pager, a floating panel, a
    see-through panel, seconds on the clock, the date under the time.
  - Faces for the lock and the login screen: the time and the date
    centred and light, the picture in a plain circle over the lock's
    zone; the login card centred.
  - Suggestions: the highlight as the accent, the system's interface
    font, stacking windows, notifications at the bottom right, no dock.

  It runs logic, so it asks before it is first applied. See
  [look-planum.md](look-planum.md).
- **`victi-vitrum`** (Vitrum): the design of vitrum (the vitrum-shell project,
  a glass desktop shell for niri by the same author, GPL-3.0) carried over
  whole as a `parts` look: floating islands of glass coloured by the
  wallpaper and lit from within, a dock, search, a control centre, desktop
  widgets, faces for the lock and the login screen. Its parts are written
  one by one in victi-shell's `looks/victi-vitrum/`, around its library
  (`lib/look/`); a part not written yet is VictiDE's own in its style. How
  it is laid out, and how a part is added and checked: that folder's
  `README.md`. It runs logic, so it asks before it is first applied.
- The previews of all four (`previews/dark.png`, `previews/light.png`, 960 × 540) are made under software Vulkan by victi-shell's `tests/e2e/render-previews` (the shell end to end, each look applied on its own wallpaper with the test's plain windows: VictiDE and Victi Classic with a window and the calendar open, Planum with its suggestions, two windows and its panel's calendar, Vitrum with a window, its dock and its calendar; `render-previews [WORKDIR] [LOOK...]` makes only the looks named).

## 8. Tests

- victi-config: manifests (each kind, every refusal), version ranges, the style rewrite (only literal lets, kinds, line numbers kept), the scan (logic in a style, run targets and network programs, never-granted services, a part asking more than declared), the content hash, approvals and the rule for other files (each kind of line added is more, a renamed program, fewer carried, a downgrade, an approval of the older form not compared with settings access or optional programs, a carry recorded with where it came from, a newer file still read), the never-replaceable parts, `[look] id` in victi.toml.
- victi-look: archive safety (traversal, absolute names, links, hard links, devices, oversized files and totals, too many entries, executables outside a shell's `bin/`, a hash that does not match, a file missing from `files.sha256` or one too many, duplicates), signatures (good, unknown key, tampered), install and update (atomic, permissions carried or asked), remove, export round trip, shader checks.
- victi-shell supervisor: the look's tree, apply and swap, a look whose bar does not start (rolled back, victi.toml written back, the failure remembered, a notification), a part that keeps exiting, a shell look's plan (the lock and the dialogs kept, compat environment, `bin/` on PATH for its processes only); a system look replaced by its package (carried when it asks no more, refused with the notice and what was added when it asks for an extra program or for settings access, a downgrade the same), an approval of the older form, a look gone told once.
- victi-shell e2e `--looks`: Victi Classic applied: the bar's geometry and colours change as declared; wake-ups at rest unchanged; the polkit dialog still VictiDE's, in the look's colours; the lock's scene restyled. A system look that runs logic, approved, its files replaced by a build asking no more: the next start applies it and records the carry; replaced by one asking for an extra program: the next start runs VictiDE's own shell, one notification with its button, `msg look status` and Settings' card saying what was added.
- Faces: victi-config `look::face` (every forbidden construct refused, nothing that takes input or focus, nothing that passes for the field, undeclared motion, ownership for the login screen, the zone's place at each anchor) and `look::tests` (the manifest's `[lock]`/`[greeter]`); victi-look `verify_refuses_every_forbidden_construct_in_a_face`, `a_look_with_a_face_says_so`; victi-lock's unit tests (`facewire`: the wire refuses what is malformed; `facebox`: the box refuses sockets, programs, files outside it; `facerelay`: only sealed memory is taken) and e2e `faces::` (shown around the zone and hearing no key, the zone the lock's at each anchor, unlock while the face moves; four hostile faces dropped while typing goes on; a compiler that panics or hangs; faces that imitate the field or take input refused; "follows the look" off; the look deleted while locked; a face changed after it was checked; 30 locks with a face, objects and registries unchanged); victi-greeter `choice::tests` (system looks only, root's and not writable by others), `face::tests` (the face hears the contract and nothing of the login) and e2e `faces::`; victi-settings `the_dialog_says_when_a_look_gives_the_lock_screen_a_face`.
- victi-shell e2e `--look-planum` (also in `--looks`): Planum on two outputs of different sizes and scales: its panel, the menu, tasks, the pager, the tray, every popup, notifications, Alt+Tab, the desktop's menu, its options (the floating panel settling under a maximized window), the panel at rest, the light scheme, pictures with real programs in both schemes, revert (look-planum.md, "Tests").
- victi-settings e2e: install from a file with the consent dialog, apply (the bar changes), revert, remove, export.
- Places: victi-config `arrange::tests` (a table's checks, defaults, the person's edits, unknown names, plugin layers and the person's precedence, protected items, the effective table of a look, the bar's modules, what scenes are told, `max`) and `tests/arrangement.rs` (the rows of Appearance, hide, move, add and reset as Settings and `msg settings` do them, refusals, a plugin's changes named, the context the shell tells Settings); the supervisor's `places::tests` (VictiDE's own table, what a scene is told, a plugin's layer gone); victi-settings `the_looks_places_are_arranged_on_boards`; victi-shell e2e (default, `--looks`, `--look-planum`, `--plugins`): the clock hidden, the pager moved, the session menu's Settings moved, a plugin's indicator on Planum's menu foot, a plugin arranging and undone, a protected item refused, reset; pictures `place-*.png`.

- Derived looks: victi-config `look::derived::tests` (what one may carry, its values over its base's, a base missing or outside its range, an extension point of another version refused with the base kept, chains stop at two, one of a shell look, files named apart); victi-look `an_export_is_a_look_made_on_the_one_in_use` (export, `new --from`, a component's version said by `check`); the supervisor's `a_derived_look_is_applied_over_its_base_and_refused_when_the_base_moves_on`; victi-shell e2e `--look-planum` (the example checked, installed, approved, applied over Planum, reverted; a package of it for another version of the clock's point refused at the start, Planum in its place, the person told); pictures `place-derived-*.png`.

## 9. Not done yet, and what Vitreus as a shell look needs

Kept up to date here as work lands.

- The login screen reads the system's `/etc/victi/victi.toml`; it is restyled by system looks only, at its next start (it runs as the `greeter` user).
- A face is told no media title yet: `media.playing` is false and `media.title` empty until the lock reads a player (the Settings row that allows it is there).
- **Vitreus as a `shell` look**: shipped inside the `victi-session` package (`/usr/share/victi/looks/vitreus/`), made by `looks/vitreus/build.sh` from a pinned upstream commit with VictiDE's patches; listed, never applied by installation; what runs, what differs and why, the patches and the helpers: [look-vitreus.md](look-vitreus.md).

## 10. Looks and plugins

Plugins ([plugins.md](plugins.md)) are small additions (an indicator, a popup, a desktop widget, search results, an automation, a window layout) that work under **every** look, and many at once; changing the look restarts none of them.

- A look draws plugins with its own style: VictiDE's shell renders each plugin's tree with its kit (`lib/kit.scn`), built from the design system a look's `[style]` restyles. A `parts` look that replaces the bar, the widgets or the launcher shows plugins there by the contract of plugins.md §10, or leaves its bar's indicators to the status-notifier tray. A `shell` look (Vitreus) gets each indicator as a StatusNotifierItem with its menu.
- A look may only **recommend** plugins (`[[recommend]] plugin = "ID"`, `why = "…"`): it never installs, enables or approves one, and applying it changes no plugin.
- **One options mechanism**: a look's own options use the schema and the code of a plugin's (`[options.KEY]`, victi-config's `options` module), stored in victi.toml `[look.options.ID]`, shown as rows `look:ID:KEY` and told to the look's scenes as `opt.KEY` (§1, Options).

## 11. Derived looks

A **derived look** is made on another look, its **base**, and carries only
what it changes: a few colours and sizes, where the panel's pieces go, the
base's options set otherwise, a wallpaper, a face, effects, and its own
drawing of a few named pieces of the base. The base must be installed; a
derived look never holds a copy of it, and nothing of it is ever written.
When the base is updated, the derived look follows it.

```toml
[look]
id = "planum-top"
name = "Planum, top panel with task titles"
version = "1.0.0"
kind = "derived"

[base]
id = "victi-planum"
version = ">=1.0.0, <2.0.0"     # the base's versions it was made for

[base.options]                   # defaults of the base's own options
position = "top"
task_titles = true

[style.tokens]                   # over the base's, as a style's (§1)
radius_button = 2

[arrangement]                    # a default arrangement of the base's places
panel_end = ["tray", "status", "clock"]
hidden = ["peek"]                # what a place does not name stays where it was

[components.clock]               # its own drawing of an extension point
version = 1
file = "components/clock.scn"
```

**What it may carry**, and nothing else (victi-config refuses any other
table, `look::derived::CARRIES`):

- `[style]`: `tokens`, `glass`, `theme`, `colors`, `palette`, `materials`,
  `material_files` and `wallpaper`, over the base's (a value it sets wins,
  the base's others stay). Not `[style.motion]` nor `[style.fonts]`: the
  windows' animations of a derived look are its `[effects]`.
- `[base.options]`: a default for each of the base's options it names (the
  base must have the option, and the value must fit it). The person's own
  values of those options are kept per look (`[look.options.ID]` of the
  derived look's id).
- `[arrangement]`: a default arrangement of the base's places (§1, "Places
  and items"), the layer between the base's defaults and the plugins'.
- `[lock]`, `[greeter]`: a face, in place of the base's.
- `[effects]`: hooks of its own, in place of the base's of the same hook;
  the base's others stay.
- `[components.NAME]`: a scene for the base's **extension point** `NAME`,
  written for one `version` of it (below).

It has no `[parts]`, `[shell]`, `[options]`, `[[suggest]]` or
`[[recommend]]` of its own. Its files are named apart from its base's: a
file of the same path as one of the base's is refused (a face of its own is
`myface/lock.scn`, not the base's `face/lock.scn`), and it ships no
`places.toml`.

**Approval covers only what it adds.** Its own files are scanned like any
look's. One with no components is approved like a style: nothing to
approve. One with components asks once for them ("draws its base's clock
its own way"), like a parts look's scenes; the base keeps its own approval,
and a base that is not approved is not applied under it either.

**Chains stop at two**: a derived look may stand on a derived look whose
base is not derived; one more is refused. A derived look of a **shell look**
(one that runs a shell of its own, such as Vitreus) may set only its base's
options, its wallpaper and its faces: such a shell's scenes are its own, with
no places and no extension points.

**Applied**, the look in effect is the base's `look.toml` with the derived
look's values over it (its own id and name, the base's kind), and one folder
in the session's runtime folder (`$XDG_RUNTIME_DIR/victi/derived/`) holding
the base's files and the derived look's together, made once for each
content (victi-config's `look::derived`). Everything that reads a look —the
shell, the lock and the login screen's face, Settings— reads that.

### Extension points

A look VictiDE ships declares, beside its places, the pieces of its parts a
derived look may draw its own way, each with a **version** (in the same
`places.toml`):

```toml
[[extension]]
id = "clock"
part = "bar"
label = "The panel's clock"
file = "bar/ext/clock.scn"       # the tree's file that holds the component, alone
component = "PanelClock"
inputs = ["w: number", "h: number", "time: text", "date: text", "two: bool", "ink: color"]
version = 1
width = 200                      # the room it is given, at most, cut where it ends
height = 64
```

A derived look's component is a file with one `library` that declares the
point's component with exactly those parameters; the shell puts it in place
of the point's file in the look's tree, and checks the whole tree with
scaena before anything runs. It may use the base's `let`s and components as
the base's own file does, it has no logic, and what it draws past its room is
cut by the part. It only draws: victi-config reads it as scaena does and
takes only what is on an allow-list (`look::component`: the drawn elements
and layouts with their properties, `let`, `prop`, `spring`, `follow` of its
own properties, `for`, `repeat`, calls of the base's components, rules on
the pointer over its own zones or on a change of what it is handed, `emit`
only of an event it is handed and only under the person's hand); an
`import`, `include`, `terminal`, `input`, `popup`, `permissions`, service,
fact, model, picture or font of its own, link or effect on windows or
programs is refused at install. The shell starts its own scenes with
scaena's `--own-scene`, under which nothing a library brings starts a
program (no terminal, no `windows`, no library with logic of its own),
whatever a check missed. A component written for another **version** of its point
(the base changed what it hands it) is refused with what to do ("Planum, top
panel draws the panel's clock its own way for version 1 of that extension
point, and Planum 1.4.0 has version 2: it needs a package of Planum,
top panel made for it"): the **base is applied** in its place and the person is
told once, the same notice as an approval that no longer holds (§4). A base
outside the derived look's range is refused the same way.

| Look | Extension points |
|---|---|
| VictiDE, Victi Classic (VictiDE's scenes, `lib/places.toml`) | `clock`, `tray_item`, `menu_row` (a tray item's menu), `notification_card`, `panel_plate` (the bar's island) |
| Planum (`looks/victi-planum/places.toml`) | `clock`, `launcher_button`, `task_item`, `tray_item`, `menu_row` (the application menu's), `panel_plate`; and VictiDE's `notification_card` (its notifications are VictiDE's) |

### Making one

- `victi-look new --from ID DIR` writes a derived look of `ID` (installed)
  into `DIR`: its base and the base's version range (`>=X.Y.0, <X+1.0.0`),
  and as comments the base's options with their defaults and its extension
  points with their versions, parameters and room.
- `victi-look export [-o FILE] [--id ID] [--name NAME]` packs the person's
  own changes to the look in use as a derived look of it: the options they
  set (`[look.options.ID]`, those the look still has), their arrangement
  (`[look.arrangement.ID]`), victi.toml's frame palette and the wallpaper
  they chose, if it is a picture. The accent, the scheme and the font stay
  each person's own. A look in use that is already at the end of a chain is
  refused; the look in use being a shell look, the export carries only its
  options and the wallpaper.
- Settings, Appearance, **Export my look…** does the same, into
  `my-look.victilook` in the Documents folder.
- `victi-look check DIR` checks a derived look against its installed base:
  the chain, the range, its values over the base's, each component's point
  and version.

A worked example, a derived Planum with its panel at the top and a clock
of its own: [writing-a-look.md](writing-a-look.md), §8, and its files in
`docs/examples/planum-top/`. It is not installed: it shows how, and Planum's
own options already do most of what it changes.

### Limits

- A component's room is the part's clip where the base draws one (Planum's
  every point, VictiDE's tray item); VictiDE's clock is sized by its own
  words, at most its `width`, and its island's glass by the island.
- A derived look's own scenes cannot add places or items, and it cannot
  change what the base's logic does: only how the named pieces look.
- Compat shell looks (Vitreus) have no places and no extension points;
  `[arrangement]` and `[components]` are refused on a derived look of one.
