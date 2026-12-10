# Planum

Planum (`victi-planum`) is the second look VictiDE ships with its own
scenes: a classic desktop layout familiar from KDE Plasma. One panel runs
along the bottom of every screen, an application menu opens from its left
end, and windows stack. Everything in it was written for VictiDE in
pleamar scenes and Luau. It copies no other project's artwork, icons,
names or text, and it shows no logo.

- The look: victi-shell's `looks/victi-planum/` (a `parts` look; how the
  format works is in [looks.md](looks.md) §1).
- Its name appears in one place only, `name` in its `look.toml`.

## Design rules

One set of rules for every piece. Sizes are logical pixels at the
default text size; everything scales with it. Spacing is on a 4/8 grid
(small 4, large 8). Icons come only in 16, 22, 32, 48 and 64. The font
is the system's UI font (a suggestion sets VictiDE's to it): the look
brings none.

Corners are nearly square. There is one radius per class, set in the
look's `[style.tokens]`; raise a class there by raising its lines
together:

| Class | Token | Default | Where |
|---|---|---|---|
| window | `radius_lg` | 3 | the window frames (the compositor rounds all four corners alike, so the bottom ones are 3 too) |
| surface | `radius_panel` (and `radius_xl`, `radius_widget`, `radius_island`) | 3 | popups, menus, tooltips, notifications, the switcher; the panel while it floats takes 2 more (5) |
| control | `radius_button` (and `radius_sm`, `radius_md`, `radius_inner`, `radius_tile`, `radius_switch`, `radius_knob`, `radius_meter`, `radius_mark`) | 2 | buttons, fields, list highlights, pager and task cells, slider handles, switches (small tracks, not pills) |

The only circles are the menu's avatar and the plate under a window's
close button. The panel is flush with the edge and square by default.

| Role | Dark | Light |
|---|---|---|
| window (panel, popups, menus, title bars) | `#2a2e32` | `#eff0f1` |
| view (lists, fields, the menu's list) | `#1b1e20` | `#fcfcfc` |
| text | `#fcfcfc` | `#232629` |
| secondary text | `#a1a9b1` | `#707d8a` |
| separator, outline | text at 20 % | text at 20 % |
| highlight | `#3daee9`, or the accent the person chose | same |
| negative / neutral / positive | `#da4453` / `#f67400` / `#27ae60` | same |

| Element | Metrics | Colour roles | States |
|---|---|---|---|
| Panel | 44 high, full width, flush with the edge, square; a hairline on the side that faces the windows. The option `floating`: 8 off the edge and the sides, 5 corner, soft shadow, settling flat against the edge while a window reaches it | window, opaque; see-through as an option (blurred, uniform) | — |
| Launcher button | 38 × 38, a 32 mark of our own (three square tiles and one turned on its corner) | text | hover: highlight 18 %; open: highlight 30 % |
| Pager cell | about 32 × 20, 2 corner, 2 apart | view, outline at 30 % | shown: highlight 30 % fill and a 1 px highlight line; urgent: neutral line |
| Task (icons) | 48 wide, 32 icon | — | running: a 2 px highlight line on the panel's edge side; active: highlight 18 % fill; attention: neutral 45 % fill; several windows: a count |
| Task (with titles) | up to 200 wide, 22 icon, title | text | as above |
| Tray and indicators | 22 icons, 4 apart; hidden items behind an up chevron | symbolic icons of the theme, tinted text; our glyphs only without one | hover: highlight 18 % |
| Clock | time over date, centred, regular weight | text | hover: highlight 18 % |
| Peek strip | 8 wide at the far end | — | hover only: highlight 18 % |
| Popup (every applet, the calendar, tooltips) | 3 corner, 1 px outline, soft shadow; header 36 (title left, flat tool buttons right), 1 px separator, rows 28–30, padding 8 | window | hover: highlight 18 %; chosen: highlight 30 %; no outlines |
| Menu (desktop, task, tray item) | the popup without its header; rows 28, 22 icon column, separators, submenu arrows | window | hover: highlight 18 %, pressed 30 % |
| Application menu | header 56 (avatar 32, name, search filling the rest); categories 22 icons; list rows 44 with 32 icons; footer 44 with Sleep, Restart, Shut down and an overflow for Lock and Log out | window; lists on view | hover/selection: highlight 18 / 30 % fill |
| Buttons | 28–30 high, 2 corner, flat | text | hover: highlight 18 % and a 1 px highlight line |
| Switch | 32 × 16 track, 2 corner, square knob | view, outline; on: highlight | — |
| Window title bar | 30 high, solid; the program's 16 px icon at the left, the title centred in the regular weight; minimise and maximise as chevrons and a thin close cross at the right; 3 px top corners, square bottom ones | the palette: window colour, text | a round red plate under close only |
| Window outline | 1 px (VictiDE's width), no colour on the focused one | the palette: a dark (light: grey) hairline | — |
| Notifications, their centre, the on-screen display, the session menu | VictiDE's scenes, solid in the window colour, 380 wide notifications, the corners above | as above | as above |
| Alt+Tab | a list: the icon (the theme's `application-x-executable` without one) and the title, rows 36, no miniatures; solid, 3 px corners | window | the selected row a flat highlight |
| The window menu, the overview | VictiDE's scenes in Planum's tokens (solid, 3 px corners) | window | the window menu's row a flat highlight |
| Settings | VictiDE's window in Planum's tokens: the sidebar solid in the window colour with a flat highlight, a line under the page's title, the page and its groups on the view colour with a hairline, 3 px corners, small switches | window, view | flat highlight |

## What it has of its own

**The panel** (`bar/`): one per output, 44 px, along the bottom edge
(along the top if the bar is put there), the whole width of the screen,
flush with the edge. With the option "Floating panel" it keeps 8 px off
the edge and the sides, and settles flat against the edge while a window
of that output reaches it (a maximized one, or one dragged against it:
the supervisor's taskbar feed tells each window's `edge`). From left to
right it holds:

- **The menu button**: a mark of Planum's own (three square tiles and one
  turned on its corner).
- **The pager** (described below).
- **Task buttons**: one per program, its icon only (48 px cells, 32 px
  icons; with the option "Titles on task buttons", the icon and the
  title, up to 200 px). A program without an icon of its own gets the
  icon theme's generic one. A program with several windows gets one
  button with a count. A running program has a line of the highlight on
  the panel's edge side, the focused one also a faint fill, and one that
  asks for attention the neutral tone behind it. A program kept in
  `[dock] pinned` (the same list as the dock's) keeps its button while it
  is not running.
  - A click on a running program focuses it, minimises it when it already
    has the focus, and brings it back when it is minimised. With several
    windows, a click opens a card listing them.
  - A middle click closes the window.
  - The wheel moves between windows.
  - A right click opens the program's menu: launch, keep on the panel or
    remove from it, move to one of the screen's workspaces or to a new
    one (the empty workspace at the end), minimise or restore, close.
  - The panel shows only the windows of its own output. It shows those of
    the shown workspaces, so a window on another workspace has no button
    until that workspace is shown.
- **The pager**, after the menu button (each window a small outline in
  its workspace's cell, the focused one lined with the highlight): the workspaces of the panel's own screen, as the window
  manager has them: made as they are needed, with always one empty
  workspace at the end, so one workspace in use shows as two cells. It
  follows every change at once (a workspace made or gone, a window moved,
  a screen unplugged), marks the workspace shown and those asking for
  attention, shows a workspace on a click and goes through them with the
  wheel. The switch is the window manager's own, with its own motion; a
  card open on the panel closes when the workspace changes. It is hidden
  only by its switch, "Workspaces on the panel". It works the same with
  scrolling, tiling and stacking windows, and with fixed workspaces
  (`[fixed_workspaces]`), which Planum does not suggest.
- A flexible space.
- **The tray**: StatusNotifierItem icons with their menus, 22 px, 4 px
  apart. Items that ask to stay passive go behind an arrow pointing away
  from the edge.
- **The indicators**: keyboard layout (while there is more than one),
  screen capture, updates, night light, notifications (a count, and do
  not disturb), Bluetooth, network, volume, and battery or, without a
  battery, the power mode. They are drawn with the icon theme's symbolic
  icons (freedesktop names, in the text colour), and with the panel's own
  glyphs only where an entry has no such icon. They are a list of data
  built by `logic/indicators.luau` (`shell.add_indicator` appends more, and the plugins' indicators come after them: their text or their name's first letters, a press, a middle press and the wheel told to the plugin; a left press opening the plugin's popup at the indicator, VictiDE's on-demand `plugpop` in Planum's popup frame through `popup_flat`: plugins.md §10),
  and each opens a popup:
  - volume: "Sound out" (the output's slider, its devices), "Sound in"
    (the input's slider), then "Applications" with each program's volume;
  - network: Wi-Fi on or off, the networks in range (scanned only while
    the popup is open) with a Connect button under the pointer,
    disconnecting, airplane mode;
  - Bluetooth: on or off, the paired devices with connect and disconnect;
  - battery: its level and time, the power mode, Power settings;
  - keyboard: next layout;
  - updates: the list, Update now, Later.

  - notifications (the bell): do not disturb and "Clear all" at its
    head, then the latest notifications (the program's icon, the title,
    what it says and when), or "No new notifications"; one pressed opens
    VictiDE's centre, where the whole history is. The list is what the
    notifications' scene tells the supervisor (`text notif.list`, the
    latest eight), which relays it to a panel that declares it.

  A middle click on the volume mutes, the wheel changes
  the volume, and a middle click on the keyboard switches the layout.
- **The clock**: two lines, the time over the date, centred. A click
  opens the calendar: the month (today lined with the highlight), flat
  arrows, and the day's agenda beside it, which says "No events" (no
  calendar service gives events yet).
- **A peek strip** at the right end, seen only under the pointer. A click
  minimises every window of that output; a second click brings back the
  ones it minimised.

Every applet's popup is one frame: a header with its title at the left
and flat tool buttons at the right (configure, which opens Settings on
the applet's page where Settings has one), a separator, the rows. Menus
(a task's, a tray item's, the desktop's) are the same frame without the
header. Hovering over a task, a tray item or an indicator shows a
tooltip. Popups close with Escape or with a click outside them, and only
one is open at a time. Keys: Up and Down move through a card's rows, Left and Right change
a slider, Enter presses, Escape closes.

**The application menu** (`bar/parts/menu.scn`, `bar/logic/menu.luau`):
a card of the panel, opened by the menu button or by the launcher's
shortcut (Super+D) on the output the pointer is on.

- The search field has the keyboard as soon as the menu opens. Results
  come from a list of sources, in order: the applications, then Settings'
  pages. `shell.add_search_source` adds more.
- With no search, categories are on the left (Favourites, All
  applications, then the freedesktop categories present) and their
  programs are on the right. A star on each row adds the program to
  Favourites or removes it; Favourites are the programs kept on the panel.
- At the top are the user's initial and name, and the search field
  filling the rest. At the bottom right are Sleep, Restart and Shut down,
  each with its icon and word, and a button that opens Lock and Log out.
  Lock runs victi-lock; the others go through VictiDE's session menu,
  which asks before the destructive ones. Settings is found by searching.
- Keys: Up and Down (and Tab, Shift+Tab) move through the rows, Left and
  Right move between the categories while nothing is typed, Enter starts
  the program, and Escape clears the search, then closes the menu.
- A program starts on the output the menu was opened on
  (`VICTI_LAUNCH_OUTPUT`, as VictiDE's launcher does).

`launcher/` holds no window of its own. It passes the launcher's orders to
the panel of the right output.

**The wallpaper** (`wallpaper/`): VictiDE's own wallpaper scene with a
generated picture of Planum's own in place of VictiDE's mesh of light:
`planum.wgsl` paints a calm diagonal blend in the highlight's hue, deep in
the dark scheme and pale in the light one, with a few faint planes over
it. No image file is used. A picture or a colour chosen in Settings
replaces it, as with VictiDE's. There is one addition. A right click on the desktop opens the desktop's
menu: Change wallpaper…, Arrange displays…, Desktop settings…. The menu is
a card of that output's panel, so it shows above the windows. The
wallpaper scene tells the panel where the click was, and the supervisor
tells the wallpaper which output it is on (`text wall.output`).

**Its faces** (`face/lock.scn`, `face/greeter.scn`; docs/looks.md,
"Faces"). The lock: the wallpaper blurred and dimmed, the time large and
light and the date under it, centred, then the person's picture in a
plain circle (the initials where there is none) over the lock's own zone,
which says their name (`[lock] anchor = "center"`, `size = "medium"`). The
login screen: the time and the date at the top, centred, the machine's
name in the bottom right corner, the login card centred. Neither moves by
itself. The picture is a plain circle because the lock library's glass
avatar is not available to a face.

## What stays VictiDE's

These parts are VictiDE's own, restyled by the look's tokens and palette:

- notifications (popups at the corner set in `[notifications] position`,
  with their actions, the history and do not disturb): with Planum's
  `note_title_weight` their titles in the regular weight, and with
  `note_timeout_line` a line along each popup's foot of the time it has
  left;
- the on-screen display, the session menu, the screenshot tool, the
  clipboard history, the player and the widgets;
- the window manager's scenes: frames, the window menu, the Alt+Tab
  switcher and the overview, which metator draws from its own copy of
  them in the look's style (live when the look changes);
- Settings, in the look's style the same way (its own copy, live);
- the lock's and the login screen's zones (the field, the card), the
  polkit and network dialogs, and the portal's pickers, which no look
  replaces (the lock and the login screen wear Planum's faces around
  their zones).

The panel's own popups are not separate scenes but parts of the panel,
built from a small set of components (`bar/planum.scn`): `PanelPlate`,
`Popup` (the body), `PopupHead` (the header), `Veil` and `ButtonVeil` (a
row's or a button's hover, press and selection), `Heading`, `Rule`,
`Track` (a slider), `PlSwitch`, `LauncherMark`, and the row kinds of
`bar/parts/cards.scn` (item, switch, slider, separator, link, note, menu
item). They take their colours from the roles in "Design rules" and their
radii from the look's tokens.

**The style** (`[style]` in its look.toml):

- the radii of "Design rules", one value per class;
- the colours of "Design rules" (`[style.colors]`), and solid surfaces
  (`[style.glass]`: VictiDE's notifications, switcher, on-screen display
  and session menu carry their own colour, no dim, no rim light);
- 380 px notifications;
- the window frames' palette: the title bar in the window colour, the
  text colour, neutral hairlines (`border_active`, `border_inactive`)
  in place of the accent on the focused window;
- the window tokens (looks.md, §1, "The windows' tokens"): the frames'
  30 px title bar, 3 px top and square bottom corners, the title in the
  regular weight, the program's 16 px icon, chevrons and a thin cross,
  a round plate under close only, a solid title bar and 1 px hairlines;
  Alt+Tab as a list (`sw_list`), it and the window menu solid (`float_solid`) with flat highlights (`menu_flat`);
  Settings' flat, solid sidebar (`nav_flat`, `window_solid`), the line under its page's title
  (`page_rule`) and its colours on the view colour (`[style.theme]`
  `window_*`); notifications' regular titles and their time line. The
  buttons stay metator.toml's `[frames] buttons`, whose default is
  Planum's (minimise, maximise, close at the right).
- `glass_opaque = 1` (`lib/glass.scn`): VictiDE's glass pieces in the
  shell (notifications and their centre, the on-screen display, the
  session menu, the clipboard) are solid in the window colour.
- Light and dark, the text size, high contrast and reduced motion come
  from Appearance. An accent of the person's own replaces the highlight.

**What it suggests** (offered in Settings, never applied by itself): the
sky-blue highlight as the accent (so VictiDE's own pieces take it too),
the system's interface font (`appearance.font = ""`), stacking windows
(`metator.toml` `mode`), notifications at the bottom right, and no dock.

## Its options

Rows of Settings' Appearance page while Planum is applied, also reachable
through `victi-shell msg settings rows appearance` (ids
`look:victi-planum:KEY`):

- **Panel position** (`position`, a choice: bottom, the default, or
  top): the edge the panel runs along; its cards open away from it.
- **Titles on task buttons** (`task_titles`, off): on adds each
  program's title beside its icon.
- **Workspaces on the panel** (`pager`, on).
- **Floating panel** (`floating`, off): the panel keeps 8 px off the edge
  and the sides, with 5 px corners and a soft shadow, and settles flat
  against the edge while a window reaches it.
- **See-through panel** (`translucent`, off): the panel lets the wallpaper
  show through.
- **Seconds on the clock** (`clock_seconds`, off): the seconds after the
  minutes, where the bar's clock format has none (the clock then wakes
  once a second).
- **Date under the time** (`clock_date`, on): off shows the time alone;
  the date also follows the bar's clock settings.

The panel's height is not an option of its own: it is the bar's height
(Settings, Bar: 30 px islands and Planum's 7 px gap either side make the
44 px panel), since the room a panel keeps is a plain number of its
scene that the supervisor writes when it prepares the look.

They are declared in look.toml in the schema plugins use (`[options.KEY]`:
`kind`, `label`, `help`, `default`, a choice's `choices`) and kept in
victi.toml (`[look.options.victi-planum]`). The supervisor tells them to
the panel as `fact opt.KEY`. See [looks.md](looks.md) §1, Options.

## At rest

Nothing animates and nothing redraws while nothing changes. The clock's
service wakes once a minute, or once a second while its card is open. A
tooltip's wait, a card's scan of networks and the request queue run only
while something is happening. victi-shell's e2e `--look-planum` measures
the frames shown on each output, the commits of every client (limen's
`rates`, from two readings of `wakes`) and the shell's wake-ups with the
panel at rest.

## Tests

- `sh tests/check.sh` checks every scene of the look as it runs in the
  look's tree, beside `lib/`. It also checks that the bar's reserve
  matches its `island_gap`.
- `tests/e2e/run.py OUT --look-planum`, which is also part of `--looks`,
  runs on two outputs of different sizes and scales (1280×720 at 1 and
  1600×1000 at 1.25). It checks, in order:
  1. `victi-look check`, `pack` and `verify`;
  2. Planum refused until it is approved, then applied;
  3. a panel on each output;
  4. the menu from its button and from Super+D, a program started on the
     second output's menu opening there, and the search finding a Settings
     page;
  5. a task button that appears, minimises, comes back, opens its menu,
     and closes its window with a middle click;
  6. a tray item activated, and its menu;
  7. every indicator's card, the bell's with the notifications;
  8. the calendar;
  9. a notification at the bottom right, above the panel, with its action;
  10. do not disturb on the bell, the bell's card listing what came, its
      "Clear all", and "No new notifications";
  11. the frames in Planum's style (metator's copy of its scenes: the
      program's icon, a square bottom corner, no highlight round the
      focused window) and Alt+Tab;
  12. the desktop's menu opening Settings on Displays;
  13. the options through the settings interface (the panel moved to the
      top and back, the clock's seconds and date), and the floating panel
      settling under a maximized window;
  14. Settings in Planum's style (its copy with Planum's radius and solid
      surfaces, its sidebar solid in the window colour);
  15. the panel at rest;
  16. the light scheme;
  17. the revert, the frames back in VictiDE's style at once.

  It takes pictures, `planum-*-OUTPUT.png`, and, in the dark and the light
  scheme, `planum-hero-SCHEME-*.png`: the desktop with the machine's own
  programs where it has them (a terminal, a file manager, an editor in a
  terminal), with the menu, the volume popup and the calendar open.
- victi-config: `[options]` in manifests (the plugins' schema),
  `[look.options]` in victi.toml, the `look:ID:KEY` rows. victi-settings:
  the options on Appearance. The supervisor: the facts told, of each kind.
