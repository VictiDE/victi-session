# Vitreus as a VictiDE look

Vitreus (natepayn3, MIT, <https://github.com/natepayn3/Vitreus>) runs whole
on VictiDE as a `shell` look: its own scenes in scaena's pleamar
compatibility mode, in place of every replaceable part of VictiDE's shell.
The lock, the login screen, the polkit dialog, the network and Bluetooth
secret dialog and the portal's pickers stay VictiDE's.

- The recipe: `looks/vitreus/` (README: what it holds, how to make the
  look). The look: `vitreus-2026.12.5-29.victilook`, from upstream commit
  `cd0eeef` (2026-12-05).
- Where it ships: inside the `victi-session` package (Vitreus by its
  author, with VictiDE's patches), in `/usr/share/victi/looks/vitreus/`;
  it is listed, never applied by the installation, and asks each person
  before its first start (packaging/README.md, "Looks in the packages"). The
  same `.victilook` can be installed by hand (`victi-look install`).
- The mechanism: [looks.md](looks.md) §1 (`shell`), §9.
- The compatibility layer: scaena's `victi/compat.md`, `victi-hypr`
  (`compat/hypr`).

## Completeness

The original (upstream's tree at the pinned commit, palettes made as its
installer makes them, run by `tests/compat/vitreus-headless.sh` with
`VITREUS_GALLERY=1`: compatibility mode, no VictiDE shell, two 1920×1080
headless outputs, lavapipe, no network, no buses) and the look (victi-shell's
e2e `--look-vitreus`: installed from the package, applied in a whole
VictiDE session, two 1920×1080 outputs, lavapipe) photographed the same way:
every line of `tests/compat/vitreus-surfaces.txt` opened, photographed on
the first output, closed. Then both against the README's pictures
(`assets/screenshots`, taken by upstream on a real desktop with a wallpaper
and Iris colours). The pictures were kept out of the repository; the last
run's are in `shots/` of the worktree: original/, look/, pairs/ (the
original on the left, the look on the right), readme/.

"Identical": the same drawing, apart from what the session holds (the trial's
two stub windows and the window title on the bar, the apps installed, audio
present or not, the clock). Against the README, every picture differs in
wallpaper and Iris tint (none in either test) and in the date; that alone is
not counted as a difference.

| Surface | State | Original vs look | vs README | |
|---|---|---|---|---|
| Bar | at rest | identical | differs: README is older (dots for workspaces, a tinted palette) | |
| Bar's glass | the wave moving (a beat, a hover) | differs | — | the glass is limen's and bends with the wave, its edge out and in (`waveglass`, patch 0006, with scaena's branch of work); the Frame layout's slow ripple along the screen's edges too, paced at 20 steps a second (limen of materials version 6; with version 5 the glass stands still under the rippling text); the visualiser's bodies and the desktop clock's digits are limen's glass at version 6 (122 slots), blur strips at version 5 (§0) |
| Launcher | open (Super+D / Super+Space) | identical | identical in layout (search, mode row, list, footer) | |
| Launcher | clipboard mode (Super+V) | identical | — | |
| Settings | open, Wallpaper page | identical | identical in layout (settings-about's frame) | the Greeter row hidden in both (patch 0009) |
| Settings | Greeter page | missing | — | by design: the login screen is VictiDE's |
| Settings | About | differs | differs | no git checkout in a look (patch 0004): its build line says so |
| Controls | open (Super+C) | identical | identical in layout (control-center) | |
| Controls | Wi-Fi | identical | — | |
| Controls | Bluetooth | identical | — | |
| Controls | Power | identical | — | Lock runs VictiDE's lock (patch 0003) |
| Calendar | open | identical | identical in layout (calendar: weather, day, month, reminder field) | "Loading weather…" in both: no network in the tests |
| Calendar | Notifications tab (Super+N) | identical | — | |
| Player | nothing playing | identical | — | |
| Player | playing | not checked | — | no player in the tests |
| Tray | an item's menu | identical | identical in layout (system-tray) | |
| Battery | open | identical | — | |
| Desk (myPad) | open | identical | identical in layout (desk) | |
| Wallpaper picker | open, no pictures | identical | differs: README's has pictures (wallpaper-demo) | |
| Overview | open | identical | — | |
| Dashboard | open | identical | identical in layout (dashboard) | |
| Desktop clock | on the desktop | identical (the look runs it as a satellite; upstream through its keeper) | differs: README's is the stacked style, a setting | |
| Desktop system monitor | on the desktop | not checked | — | off until placed, in both |
| Volume pill | a volume key | identical | — | the look's: VictiDE's volume keys through `[shell.msg]` |
| Brightness pill, lock keys pill | a key | not checked | — | gone before the picture (4 s) in both |
| Notification toast | one arrives | not checked | — | the trial has no bus; the look's shows (vitreus-01-toast) |
| Lock screen | locked | differs | differs | by design: VictiDE's lock (lockscreen) |
| Polkit dialog | asked | differs | — | by design: VictiDE's |
| Theme typefaces | a theme with its own font | differs | — | patch 0008: the shell is drawn in Space Grotesk |
| Wallhaven key field | a key saved | differs | — | patch 0007: the placeholder does not say "saved" |
| View | a picture opened | differs | — | opens tiled: `setfloating`/`movewindowpixel` are "not yet" in victi-hypr |
| Snap (screenshot editor) | open | not checked | — | |
| Files | a window | not checked | — | |
| Frame layout (the bar along the left) | on | not checked | — | (tour, themes-tour) |
| Caffeine tile | — | missing | — | needs vitreus-inhibit (a C source) |
| Mail card | — | missing | — | needs vitreus-mail (a Rust crate) |
| VPN split | — | missing | — | needs its root daemon |
| Games (Peek Run, Vetris) | — | missing | — | language 0.15 |

Counts (original vs look): **identical 19, differs 7, missing 5, not
checked 7** (38 surface-states). Fixed on the way: the shell restarting
itself started a second copy (patch 0008), the Greeter row opened a page
that could not work (0009), Super+N opened a panel value upstream no
longer draws (now the calendar's Notifications tab), a scene that would
not load (0007), the supervisor restarting the look at each reconcile and
knocking on it 30 times a second (victi-shell). What is left: the spec
below.

### Spec for the rest

1. **The keeper's start** (theme typefaces, GPU choice, `--screen`): a
   `[shell] prestart = ["bin/vitreus-fonts", "DATA"]` whose output names
   environment for the scenes (`FONTCONFIG_FILE=`), run by the supervisor
   before each start of the entry; or the entry run through its own keeper
   with the supervisor watching the keeper (needs the keeper to end its
   scene on TERM, which upstream's does not: it waits for it).
2. **vitreus-watch / vitreus-inhibit / vitreus-mail**: built at pack time
   for the package's architecture (`rustc -O`, `cc`), listed as programs;
   or kept out and their surfaces hidden (today: Caffeine hidden by
   upstream itself, mail says no account, the watcher's timers used).
3. **View's floating window**: victi-hypr `setfloating`,
   `resizewindowpixel exact`, `movewindowpixel exact` on metator's
   `move-window-to-floating` and a floating window's position and size
   (metator has no absolute move yet: a metator need, not limen's).
4. **The glass**: done with `limen_materials_v1` version 6
   (limen-protocols' `docs/material-shaders.md`); on lavapipe limen's default budget switches
   the rippling glass off (a real GPU is not measured here).

## How it runs

- **Where.** The `victi-session` package puts it in
  `/usr/share/victi/looks/vitreus/`; a `.victilook` of it installed with
  `victi-look install` is the person's own copy, in
  `~/.local/share/victi/looks/vitreus/`, used instead (docs/looks.md, §2).
  Either is read-only for the shell: its hash is what was approved. A
  build an upgrade brings that asks for no more is carried over; one that
  asks for more is not run until allowed again, and the person is told
  once (docs/looks.md, §4). An approval of a build before 2026.12.5-8,
  recorded by a VictiDE that did not keep settings access and optional
  programs, cannot say whether those were allowed: Vitreus asks for
  both, so it is allowed again once. Applied, the supervisor copies it to
  `$XDG_STATE_HOME/victi/look-run/vitreus/` (kept while the hash is the same)
  and runs it from there, `VICTI_LOOK_DIR` naming the copy: Vitreus writes
  into "its folder" (its palette from the wallpaper, its `screens:` line, the
  Hyprland snippets it derives from it), and those writes land in the copy,
  never in `~/.config`. Its data is its own: `~/.local/share/pleamar/vitreus`.
- **What.** The entry `vitreus.plm` (one process, every monitor), satellites
  `wptrans` (the wallpaper picker's dissolve), `desktopclock`,
  `desktopsysmon`; autostart `awww-daemon` (its wallpaper) and
  `wl-paste --watch cliphist store` (its clipboard history), all with the
  compat environment and the look's `bin/` first on their PATH; `victi-hypr
  serve` answers its `hyprctl`. Its scenes run by the compat folder's
  `pleamar` name, as its keepers (`vitreus-keep`) look for them.
- **Tokens.** Every process of the look carries `VICTI_LOOK_TOKEN`; when the
  look goes (revert, another look, a turn-back) or the session ends, the
  supervisor ends what still carries it (its keepers, what it started with
  `setsid`, its add-ons), TERM then KILL after 2 s.
- **No leak.** An application Vitreus's launcher starts goes through
  `hyprctl dispatch exec`; `victi-hypr` gives the compat environment only to
  the look's own programs (a word of the command naming one of its `bin/`,
  `pleamar`, `hyprctl` or its folder). Applications get the desktop's
  environment: no `bin/`, no stand-in `hyprctl`, no token (they outlive the
  look).
- **Which monitor.** What its launcher, dock, shelf or app grid starts
  opens on the monitor where it was pressed or typed into: scaena runs
  `hyprctl` with that output and the time of the press
  (`VICTI_LAUNCH_OUTPUT`, `VICTI_LAUNCH_TIME`), `victi-hypr` focuses that
  output and passes both to the program, and metator opens its windows
  there even if the focus moves before they come (metator's `docs/ipc.md`,
  "Where a started program's windows open"). No Vitreus patch is needed.
  Without them (a command run by other means), the monitor Hyprland would
  call focused, the pointer's.
- **VictiDE's bindings.** `[shell.msg]` answers VictiDE's own orders with
  Vitreus's surfaces: Super+D (launcher), Super+N (notifications),
  Super+V (the launcher: its clipboard search is a mode of it), Super+Escape
  (its power menu), Super+Alt+M (its player), Print and Shift+Print
  (its screenshots), the volume, microphone and brightness keys
  (`wpctl`/`brightnessctl`, Vitreus shows the change). Super+L stays
  `victi-lock`.
- **Vitreus's own chords**: a look's suggested key binding moves windows,
  the focus or the view, or gives the shell one of its orders word for word,
  and never runs another program (victi-config `suggest::WINDOW_ACTIONS`,
  `suggest::KEY_ORDERS`). Two are offered for consent, one at a time:
  Super+Tab (the overview, `toggle-overview`) and Super+A (a region's
  screenshot, `victi-shell msg screenshot region`, which the shell hands to
  Vitreus through `[shell.msg]`). The rest are listed in its look.toml for
  the person to bind in Settings, Shortcuts (each a command `scaena --say
  vitreus emit …`): Super+C (controls), Super+B (wallpaper picker),
  Super+Shift+D (dashboard), Super+Ctrl+A (the whole screen; the shell has
  no order for it), Super+Shift+A (recording). Its launcher and settings
  come through VictiDE's own keys (`[shell.msg]`). Not
  offered: Super+D (Vitreus's "show desktop": VictiDE's launcher key, which
  already opens Vitreus's launcher), Super+E (Files: a program of the look's
  `bin/`, not on the session's PATH; Files opens from the launcher), Caps Lock
  and Num Lock (Hyprland's non-consuming binds; metator's take the key).
- **Workspaces.** VictiDE's, as the person has them: dynamic by default
  (`metator.toml` `fixed_workspaces.count = 0`), nothing suggested. Its
  Settings' Workspaces page offers "Ten fixed" or "As needed" and writes
  VictiDE's `fixed_workspaces` (`[shell.owns]`). "Workspaces", below.
- **Frames.** `[style.palette]` from its stock palette (mint on the focused
  window, a quiet grey on the others); its live palette (from the wallpaper)
  goes to Hyprland through `hyprctl`, which `victi-hypr` maps where metator
  has a setting.
- **Keep: none.** Every replaceable part is Vitreus's (`keep = []`): its
  bar, dock, launcher, notifications, OSD pills, session menu, widgets,
  player, wallpaper, clipboard and screenshots each have a Vitreus surface,
  and keeping one of VictiDE's would put two of a kind on screen (two
  bars, two toasts). The never-replaceable ones stay VictiDE's anyway.
- **Notifications.** Vitreus's own: its scene takes
  `org.freedesktop.Notifications` (scaena asks for it with
  `ReplaceExisting`, `AllowReplacement`), VictiDE's notifications part does
  not run, and on revert VictiDE's takes it back: never two servers at once.
- **OSD.** Vitreus's own pills (its scene watches the volume and
  brightness); VictiDE's OSD part does not run.
- **Restarts.** Vitreus restarts its own scene when its monitors change
  (it rewrites `screens:` and quits); the supervisor starts it again. Its
  first start is fitted (`[shell] fit_screens = 4`): the supervisor writes
  `screens: each max N` for the outputs into the run copy before starting
  it. Shipped as `each max 1`, on two monitors it came up, ended itself
  and its desktop widgets about 3 s later (status 0, the whole look in
  the log as if it had crashed) and drew nothing for
  several seconds more; applied by hand on a busy machine that looked like
  a look that draws nothing. Now one start, the bar at about 4 s.
- **Programs it does without.** look.toml's `[shell.optional]` names the
  programs Vitreus uses but comes up without (awww, wl-clipboard, cliphist,
  grim, slurp, playerctl, brightnessctl, wpctl, socat, python3, wf-recorder,
  ffmpeg, ImageMagick, cava, tesseract, yt-dlp, udisksctl, iris, hyprsunset) and what stops
  working without each; `victi-look info vitreus` and Settings' install
  dialog list those missing on this machine. Nothing is installed. An
  `autostart` program that is missing (`awww-daemon`) is not started, with
  a line in the log, and is not counted in the trial.
  What upstream's keeper adds to such a start is not passed (patch 0008):
  a theme's own typeface (`vitreus-fonts`' fontconfig file: the shell is
  drawn in Space Grotesk whatever the theme), the discrete-GPU choice
  (`PLEAMAR_GPU`), and `--screen` from `bar-screens` (the bar goes on every
  monitor its `screens:` names).
- **Idle and lock.** VictiDE's lock daemon keeps the idle times; Vitreus's
  idle page does not start hypridle (patch 0005); every lock button of it
  runs `victi-shell msg session lock` (patch 0003).

## The patches

Each in `looks/vitreus/patches/`, with what it changes and why at its top:

| # | Patch | Files |
|---|---|---|
| 0001 | Run from the folder VictiDE gives the look (`VICTI_LOOK_DIR`) | 8 files: vitreus.luau, logic/clock.luau, logic/capture_power.luau, desktopedit, recframe, snap, view, wptrans |
| 0002 | Ask for no service a look is never given (`auth`, `say:*` → the bundled add-ons' names) | vitreus.plm |
| 0003 | Lock with VictiDE's lock; leave the polkit agent to VictiDE | vitreus.luau, vitreus.plm, logic/capture_power.luau |
| 0004 | git only in the shell's own repository (Settings > About finds none in the look) | logic/updates.luau |
| 0005 | Idle: no hypridle as a look | logic/idle.luau |
| 0006 | The bar's glass bent by its wave where limen draws it (`waveglass` material: wave.wgsl's bend on the backdrop and on the body's outline, from the group's box; and the Frame layout's ripple along the screen's edges, paced (`MATERIAL_FPS 20`, `material_time()`); needs scaena with strokes and parked shapes in outlines, and for the ripple materials version 6) | vitreus.plm, pages/bar_glass.plm (+ waveglass.wgsl, added) |
| 0007 | The Wallhaven key's field: a placeholder scaena can read (a quoted string; the "saved" wording is lost) | pages/wallpaper.plm |
| 0008 | As a look, the shell's restarts leave starting it again to VictiDE (its keeper made a second copy) | vitreus.luau, logic/bar_monitors.luau, logic/updates.luau, logic/gpu.luau |
| 0009 | No Greeter page: the login screen is VictiDE's (the row is hidden, as upstream hides it without SDDM) | vitreus.plm |
| 0010 | The Hyprland page's Layout is VictiDE's window-management mode: Tiling, Stacking, Scrolling (victi-hypr maps `general:layout` to metator's mode), read again when the mode changes by keys (`victimode>>`); (its fading of the other rows is taken back by 0011) the rows victi-hypr does not apply (gaps inside, rounding, border, blur, animations, input) faded, their sections titled "VictiDE's settings" | vitreus.luau, pages/hyprland.plm |
| 0011 | Settings that are VictiDE's: the Hyprland page's gaps, corners, animations and input write VictiDE's settings through victi-hypr (in place of 0010's fading), its border and resize rows open Settings > Windows; Idle's times are shell.toml's `[lock]`; the Lock screen and Keybinds rows and Display's Apply open VictiDE's Settings on their page | vitreus.luau, logic/idle.luau, pages/hyprland.plm, pages/idle.plm, pages/settings_panel.plm |
| 0012 | VictiDE's settings drawn in the Settings panel from VictiDE's settings interface (`victi-shell msg settings`): every VictiDE page in the sidebar's VICTIDE section with VictiDE's page glyphs, its rows drawn with Vitreus's own rows (help on as many lines as it takes, a colour's swatch; a setting Vitreus has its own control for, a button to it: `[shell.owns]`), kept in step by `settings watch`; shortcuts recorded in place; Display's Apply tried by VictiDE's Settings (`--try-displays`); the pages it replaces (Hyprland, Idle, Night mode, Lock screen, Greeter, Keybinds, and niri's) removed by build.sh. Takes the place of 0010's and 0011's rows | vitreus.luau, vitreus.plm, pages/settings_panel.plm, pages/wallpaper.plm, pages/victi.plm, pages/victi_keys.plm, logic/victi_settings.luau (the last three new) |
| 0013 | Words: no string a person reads names Hyprland or its tools where the thing is VictiDE's ("Words", below; `check-words.py` fails the build otherwise) | vitreus.luau, pages/controls_drawer.plm, pages/display.plm, pages/glass.plm, files/files.luau, view/view.luau, addons/pleamar-themes/pleamarthemes.luau |
| 0014 | VictiDE's pages in the Settings panel scroll as Vitreus's do (scrollbar, fade, More cue; Up, Down, Page Up, Page Down, Space, Home, End, Tab), start at their top, and keep the sidebar's row in sight; an empty text shows what empty means; a page Vitreus had and VictiDE has now, or an id VictiDE does not have, opens VictiDE's page (its first one); lists are edited in place (the interface's `list` and `records`: add from the choices or typed, move, take out; a window rule's and a shortcut's own page, a new one kept until Add); a value set or taken out keeps the page where it is; its cards backed more than Vitreus's, so the desktop clock's digits do not read through the rows (limen's plain background blur, which `frost:` does not change) | vitreus.plm, pages/victi.plm, pages/settings_panel.plm, logic/victi_settings.luau |
| 0015 | The Theme page's font sample is drawn in the font it names (the look's own Space Grotesk, which the system's fontconfig does not know), its columns laid out round the More cue | vitreus.luau |
| 0016 | The More cue sits in a strip of its own at the foot of a page's view while there is more below (the page clipped above it, a zone over it keeping presses off hidden controls), never over the last row's control: VictiDE's pages and Vitreus's own | pages/victi.plm, pages/bar.plm, pages/clock.plm, pages/display.plm, pages/glass.plm, pages/hyprland.plm, pages/lockscreen.plm, pages/notifications.plm, pages/pleamar_wm.plm, pages/sysmon.plm, pages/theme.plm, pages/vpn.plm, pages/wallpaper.plm, pages/workspaces.plm |
| 0017 | The sidebar's foot fades while it goes on below; a VictiDE page's title longer than the row has a shorter name there ("Shots & clipboard"); a note is as tall as its lines | pages/settings_panel.plm, logic/victi_settings.luau |
| 0018 | A shortcut's or a window rule's own page ends with Remove (`settings remove LIST N`); a default shortcut stays listed as Not set | logic/victi_settings.luau |
| 0019 | The sidebar's head fades once it has been scrolled, as its foot does (a heading half out at the top is not cut through its letters); a VictiDE page's view the same at its head | pages/settings_panel.plm, pages/victi.plm |
| 0020 | Session and power through VictiDE's session: the Power window's and the dashboard's Sleep, Log out, Restart and Power off, and the launcher's Suspend, ask `victi-shell msg session ACTION now` (the tile held 0.7 s is the one confirmation) in place of `systemctl` and `hyprctl dispatch exit`; a refusal or failure is said in a notification ("Session and power", below) | logic/capture_power.luau, vitreus.luau |
| 0021 | The Power window from the keyboard: it takes the keyboard when it opens (a keyboard catcher, as the wallpaper picker's), Left/Right/Tab put a ring round a button, Return held 0.7 s acts as the pointer's hold (the same countdown), Escape closes it; opened from outside by one event, `pw_open` (`[shell.msg]` "session"), in place of two facts the control centre's own rule could undo (the second Super+Escape opened the control centre without its Power window) | vitreus.plm, pages/controls_drawer.plm |
| 0030 | The tray as on VictiDE's own bar (where plugins' indicators show): the middle button is an item's second action (`SecondaryActivate`) and the wheel scrolls it, on the bar and in the panel; an idle item (`Passive`) is left off the bar and stays listed; one asking for attention carries a dot in the alert colour; what it says on hover (its tooltip, else its title) is shown on a plate beside its icon, away from the bar's edge; the icon's zone carries the item's title | vitreus.plm, pages/bar_icons.plm, pages/panel_frame.plm, logic/tray.luau |
| 0031 | Vitreus's style told to VictiDE as its tokens (`victi-shell msg look style set`): its palette in VictiDE's colour roles, its glass, corners, typeface, springs and the bar's room, whenever one changes (a theme, Iris's colours, the Glass page, Game Mode, the layout); VictiDE's dialogs, lock and plugins' popups take them ("Plugins under Vitreus") | vitreus.luau, logic/victi_style.luau (new) |
| 0040 | The desktop widgets' words read over any wallpaper ("Legibility of the desktop widgets", below): the calendar's, the reminders', the system monitor's and the sun clock's glass `dim: 55%`, the cards' words a soft shadow, the other months' days at 65 %, a ticked reminder at 85 %, the small labels at 90 % on the other themes' plates; the clock's glass digits `dim: 30%` and `lift: 50%`, their shadow half as dark; Milkbox's ink, faint and accent darker | desktopcards/desktopcards.plm, desktopclock/clockface_styled.plm, desktopsun/desktopsun.plm, desktopsysmon/desktopsysmon.plm, themes/milk.toml |
| 0041 | The clock's digits read over any wallpaper: each glass digit lies on a smoked glass of its own strokes, a little wider (`dim: 86%`), and is lifted (`lift: 64%`), a light frosted digit on a smoked edge; Milkbox's flat digits lie on a ribbon of its pale material raised by its soft shadow, drawn in its ink | desktopclock/clockface_styled.plm |
| 0042 | The bar's glass keeps its dim when its material is off: the bodies drawn by `waveglass` say `dim: 70%` where the words are lighter than the glass, the material's own 30% ceiling, which limen's and scaena's built-in glass keep where the material is not drawn | pages/bar_glass.plm |
| 0043 | The words on the bar and its panels read over a light wallpaper: the day, the am/pm and the focused app's name beside the clock in ink, the clock card's mint wash 6%; the launcher's chosen row's note in ink, its footer not faded; the OSDs', notifications', poke popup's, overview's and dashboard's glass `dim: 70%` under light words; the overview's "Nothing here" not faded | vitreus.plm, pages/overview.plm, pages/dashboard.plm |
| 0044 | The themes' faint, accent and off fill hold 4.5:1 on their own plates: Retro, UwU, Paper (faint, accent, off), Doodle (accent, off), Cyber (off); the preview cards in Settings with them | themes/cyber.toml, themes/doodle.toml, themes/paper.toml, themes/retro.toml, themes/uwu.toml |
| 0045 | The panels' secondary words are not faded twice: faint words at full strength where they were drawn at 60–90% (a fade that animates is kept); the dashboard calendar's days of other months in faint, not in ink at 38% | pages/addons.plm, pages/battery_card.plm, pages/controls_drawer.plm, pages/desk.plm, pages/desk_decl.plm, pages/display.plm, pages/keybinds.plm, pages/lockscreen.plm, pages/media_float.plm, pages/panel_frame.plm, pages/vpn.plm |
| 0046 | VictiDE's settings pages say when their rows are laid out and in place: `vd_laid`, how many rows the open page has laid out, and `vd_filled`, the scroll its 16 row slots were last filled for (every path that changes the rows already fills all 16 in one go); e2e waits on them instead of a fixed pause | logic/victi_settings.luau, vitreus.plm |
| 0047 | The chosen choice and the chosen page read on their wash: a picker's chosen choice (SetPick) and the Settings sidebar's chosen page lie on the accent taken halfway to the glass's colour, its shading too, not the accent itself (with Iris's colours from a light wallpaper the chosen word read at 2.7:1, the chosen page's name, accent on accent, at 1.9:1 to 4:1) | vitreus.plm, pages/settings_panel.plm |
| 0048 | The dashboard's speaker and sun read on their level: drawn in ink, not the accent, on the volume and brightness sliders' accent wash (the speaker, also the Mute button, read at 1.5:1 to 2.6:1); muted, the speaker is faint as before | pages/dashboard.plm |
| 0050 | Workspaces as VictiDE has them: with dynamic workspaces (the default) each copy of the bar shows its own output's workspaces in order, the empty one at the end as the last mark (the + left out), the shown one and urgent ones marked, a click and the wheel acting on that output; the overview, the wallpaper per workspace, the window marks and moving a window by place on the focused output; the Workspaces page's choice of ten fixed or as needed (`fixed_workspaces`, read and watched through `victi-shell msg settings`); fixed workspaces as before | vitreus.plm, vitreus.luau, pages/bar_glass.plm, pages/bar_icons.plm, pages/workspaces.plm, logic/victi_settings.luau, logic/victi_workspaces.luau (new), logic/ws_marks.luau, logic/ws_wallpaper.luau |
| 0051 | Every page of VictiDE's in the settings sidebar has a glyph: the Plugins page (icon "plugin") a plug of its own, and a page whose icon has none here a generic one (a square with a dot), never none; the logic says how many rows have a glyph and how many the generic one (`vd_glyphs`, `vd_generic`), which e2e `--look-vitreus` checks against the pages the settings interface lists | vitreus.plm, pages/settings_panel.plm, logic/victi_settings.luau |
| 0052 | The overview is VictiDE's: the bar's overview button, the launcher's "Workspace overview" and Super+Tab toggle metator's overview (every workspace zoomed out over the wallpaper) through `hyprctl dispatch overview:toggle`, which victi-hypr turns into `toggle-overview`; Vitreus's own overview stays for Hyprland and niri | vitreus.luau |
| 0056 | The clock's digits are frosted on a wider smoked edge: each glass digit, the colon's dots and the bar frosted (`frost: 300%`), lifted to 84% and on a smoked edge 12 px wide instead of 8; in Glass they read at 1.5:1 to 3.7:1 over a light and busy wallpaper (by the time shown), now 4.7:1 to 5.5:1 over the six test wallpapers |
| 0057 | The dashboard's speaker and sun lie on a disc of the accent, drawn in the colour on the accent (`onmint`), where the theme's words are lighter than its glass, as the power button's plug; muted, the off fill and the speaker faint. In Glass 2.3:1 to 2.6:1 before, 8:1 or better now |
| 0058 | The launcher's chosen note reads on its row's wash: the chosen row's wash is the accent halfway to the glass's colour (as 0047); in Glass the note read at 4.6:1 over a light and busy wallpaper, now 5.3:1 or better |
| 0059 | The tray menu's row under the pointer reads on its plate: where the words are lighter than the glass, no veil of ink and no wash of the accent under the pointer (the bar, the dot and the label stepping in mark it); in Glass "Quit" under the pointer read at 2.6:1 to 3.1:1, now 5:1 or better |

Left out of the package (build.sh lists them with why): `install.sh`,
`dev/`, `udev/`, `*/integrate.sh`, `peekrun/make_sprites.py` (installers
and developer scripts); `sddm/`, `bin/vitreus-greeter` (the login screen);
`pleamar-wm/`; `lockscreen/` but `shapes.svg`; `bin/vitreus-polkit-agent`;
`bin/vitreus-mail` (a Rust crate), `vitreus-inhibit.c`, `vitreus-watch.rs`
(sources); `bin/vitreus-vpn-split-daemon` (root); `bin/vitreus-sync-addons`
(self-update from the network); README pictures and notes.

## Workspaces

Vitreus was written for Hyprland set up with ten workspaces, numbered 1
to 10 across all monitors. VictiDE's are dynamic by default (each output
its own, an empty one always at the end, an emptied one gone once left)
and fixed on request (`[fixed_workspaces] count = N`, numbered 1 to N
across the outputs, as Hyprland's). Vitreus works with both; the person
chooses on its Settings' Workspaces page ("Which ones": "Ten fixed" or "As
needed"), which writes VictiDE's `fixed_workspaces` (10 or 0), and both
switch live.

**What Vitreus is told.** victi-hypr says each mode in Hyprland's shapes.
Fixed: a workspace's id is its number. Dynamic: its id is metator's id + 1
(kept while it lives), its name its place on its output (1, 2, …), and
`hyprctl workspaces` lists every workspace of every output, output by
output, the empty one at the end of each too; a dispatcher's number is a
workspace's id (one no workspace has: the N-th of the focused output). A
workspace named so is shown where it is, also where metator's
`focus-workspace N` would keep the one an N showed before the places
moved up (that is for the same key pressed twice; victi-hypr then takes
one step towards it and asks again).

**Its bar** (patch 0050), in every layout (the Island, the Frame on each
edge, the Notches), on each output: dynamic, each copy shows its own
output's workspaces, in order, the empty one at the end as the last mark
(the + that made a new one is left out: that mark is it), the one its
output shows marked, one asking for attention pulsed; a click shows that
workspace on that output, the wheel the next or the one before on that
output. A mark per workspace up to ten: an output with more shows the
first ten. Fixed: as Vitreus had it (numbers 1 to 10, global).

**The overview** (patch 0052) is VictiDE's: its bar button, its
launcher's "Workspace overview" and Super+Tab toggle metator's overview
(every workspace of each monitor zoomed out over the wallpaper Vitreus
draws, see the manual's desktop chapter) through `hyprctl dispatch
overview:toggle`, which `victi-hypr` turns into `toggle-overview`. The hot
corner and the four-finger swipe up are metator's own. Vitreus's own
overview (five cards with a picture of each window) stays for Hyprland and
niri.

**The rest.** The wallpaper per workspace is kept by place on the
focused output, wrapping at ten (place 11 has place 1's picture), or by
name for a named workspace; by number with fixed workspaces. The window
switcher (Alt+Tab) is metator's, by window, the same in both modes.
Keyboard: VictiDE's Super+1…9 and Super+Shift+1…9 show, or move the
window to, the N-th workspace of the focused output (dynamic) or
workspace N (fixed); Vitreus suggests no keys for workspaces. The
launcher's window rows say "workspace N" by the place on the window's own
output, and the dashboard's Apps tab groups windows by that place, so two
outputs' second workspaces share a group. Nothing in Vitreus says "of 10".

**Switching live** (metator, `set_fixed`; no window is closed or moved to
another output):

- *Ten fixed to as needed*: every number is taken away; workspaces with
  windows stay where they are, in their order; the empty ones no output
  shows go; each output gets its empty one at the end. So the windows on
  workspaces 4 to 10 stay on their outputs, at the places their order
  gives (with 1, 3 and 7 holding windows on one output: places 1, 2, 3).
- *As needed to ten fixed*: every workspace with windows, and each one
  an output shows, is given one of the numbers 1 to 10 no workspace holds,
  and stays where it is; the numbers left are made as empty workspaces on
  the primary output; the other empty ones go. An output with a long list
  keeps it all while there are numbers: past ten workspaces with windows,
  the rest stay unnumbered (no mark, not reachable by a number) until they
  are emptied, when they go. Which number a workspace is given is
  metator's choice, not necessarily the place it had, so a window is found
  by its mark, not by that place.

**Layouts.** What the bar shows of a workspace (busy or not, its windows'
icons, the count) is the number of windows on it, whatever metator's
layout: scrolling, tiling and stacking alike, and the marks do not depend
on it. The layout Vitreus shows and sets is metator's mode
(`general:layout` as victi-hypr answers it: tiling, stacking or
scrolling); the room it keeps for its bar is the same in every mode
(metator adds none at the sides in scrolling, as Hyprland's scrolling
layout does); its gaps go to metator through victi-hypr where metator has
a setting.

e2e `--look-vitreus` (`vitreus_workspaces`) proves it on two outputs: one
mark each at the start, a window's workspace and the empty one after it,
a click on the empty mark, Super+1, the wheel, a workspace emptied gone
from the bar, the second output's own marks and clicks, each layout
photographed with a click, ten fixed and back to as needed with no window
lost.

## Plugins under Vitreus

VictiDE's plugins (docs/plugins.md) reach a shell look through three doors,
each of which Vitreus has as of 2026.12.5-7:

- **Indicators in its tray.** A plugin's indicator comes to a shell look as
  a status-notifier item, which Vitreus's tray shows on its bar in every
  layout (the Island, the Frame on each edge, the Notches) on every output.
  Patch 0030 makes it do what VictiDE's own bar does with one: left button
  `Activate`, middle button `SecondaryActivate`, wheel `Scroll`, right
  button its menu (dbusmenu, drawn by Vitreus's panel: submenus unfolded in
  place, checkmarks and radio items, separators, disabled rows faded); an
  idle item (`Passive`) off the bar, one asking for attention marked with
  a dot, what it says on hover beside its icon. e2e `--look-vitreus`
  (`vitreus_tray`) proves it with a test item by name and one by pixels.
  The bar holds 8 items; more are in the panel's list.
- **Its style for VictiDE's kit.** Patch 0031 tells VictiDE Vitreus's
  palette in VictiDE's colour roles, its glass, corners, typeface, springs
  and the room its bar takes (`msg look style`, docs/looks.md "A shell
  look's style"), live: a theme picked, Iris's colours, the Glass page,
  Game Mode, the layout. The kit that draws a plugin's popup and widgets in
  a surface of VictiDE's own reads it from `look-style.json`, so they are
  drawn in Vitreus's colours and glass, not VictiDE's. e2e `--look-vitreus`
  (`vitreus_style`) checks it against Vitreus's `palette.json`, through a
  theme (Retro), the glass made flat and the Frame layout, and that only
  the look's own processes may set it.
- **Its settings.** Settings draws every page of VictiDE's settings
  interface in its VICTIDE section (patch 0012), so a Plugins page there,
  and each plugin's options as rows, appear without a patch of their own.

Where things go (the placement VictiDE's popup and widget surfaces for a
shell look are to follow; those surfaces are not drawn yet, below):

- **Popups** open against their tray icon on the side away from the bar's
  edge (the icon's place is the item's `Activate` x and y, or the pointer's
  at the press), kept inside the output's usable area less the `room` of the
  style: under the Island and the top frame, over the bottom frame, beside
  a side frame. The corners are Vitreus's own (the corner dock and the
  add-on pill, pulled out from the bottom corners): a popup does not cover
  them.
- **Widgets** sit on the desktop layer inside the usable area less the
  `room`, clear of Vitreus's desktop clock, system monitor and cards (its
  `desktopedit` places those; VictiDE's widgets keep to the places they
  were given and are moved by VictiDE's own edit mode).
- **Settings, Add-ons** is Vitreus's manager of its own scene add-ons
  (`~/.config/pleamar/vitreus-addons`), with their pill and drawers: a
  plugin is not one of them, and listing plugins there would mix two kinds
  with different trust and lifecycles. The Plugins list belongs to
  VictiDE's settings interface (and so to the VICTIDE section, above); the
  Add-ons page can carry one row that opens it.
- **The launcher** searches with Vitreus's own providers and merges results
  that come late (the open windows); plugin search providers fit the same
  way: each query also asks `victi-shell msg plugin search`, and its hits
  are appended under their own heading when they come, a press running
  `plugin result KEY ID`. Not done: it waits for `plugin search` in
  VictiDE (and a patch here: the launcher's `search()` asking it, as it
  asks for the open windows).

Still to come from VictiDE for the rest: a surface of its own that draws
a plugin's popup with the kit for a shell look, opened by the item's
press and placed as above; the kit reading `look-style.json` (colours,
glass, corners, type) instead of `lib/tokens.scn` when a shell look gave
one; and the widgets' layer for a shell look, inside the `room`.

## The helpers (`bin/`)

The 25 programs the package ships, run with the person's rights, only from
the look's run copy (its `bin/` is first on the PATH of the look's own
processes and nobody else's); `victi-look install` lists them before
installing. Needs: what must be installed for it to work (→ the package's
optdepends). hyprctl: its own calls, answered by `victi-hypr` in the e2e
(`--look-vitreus`, `helpers_hyprctl` of vitreus-report.json). Runs: when it
is started, and whether it wakes the machine at rest.

| Program | What it does | Needs | hyprctl | Network | Runs | Status |
|---|---|---|---|---|---|---|
| vitfetch | the system's details over a pixel-art picture, in the shell's colours (a terminal command) | python3 | — | — | by hand | works |
| vitreus-addons | lists the add-on folders into addons.json (Settings > Widgets > Add-ons) | python3 | — | — (makes github.com links it shows) | when the page opens | works |
| vitreus-battery | the battery's charge limit and Dell's charge modes | python3, `/sys/class/power_supply`; root writes through `pkexec` | — | — | from Settings > Battery | works; the password is asked by VictiDE's polkit dialog |
| vitreus-btnwait | tells a dragged desktop widget the button came up on another monitor | python3, read access to `/dev/input` (`input` group) | — | — | while a widget is carried across monitors | degraded without the `input` group (exit 2: the widget drops where the monitor ends) |
| vitreus-calsync | the calendar's subscriptions (ICS links) into a cache | python3 | — | the person's own calendar links (https) | every 15 min while subscriptions exist | works |
| vitreus-clipimg | thumbnails and copies of images in the clipboard history | cliphist, wl-clipboard, imagemagick | — | — | when the clipboard search shows images | works |
| vitreus-edit | opens a text file in the person's editor | `$VISUAL`/`$EDITOR` or xdg-mime's default, `gio` | — | — | from Settings (edit a file) | works |
| vitreus-eq | the Equalizer add-on: PipeWire's filter-chain as a virtual sink | pipewire, wpctl, pw-dump; lsp-plugins (limiter, optional) | — | — | while the EQ is on (no timer at rest) | works |
| vitreus-feedfetch | the desktop feed widget's RSS/Atom feeds | python3 | the feeds the person lists (defaults: BBC, Ars Technica, Axios, 9to5Google, CNN…) | every 30 min while the feed widget is on | works (off unless the widget is placed) |
| vitreus-filemanager | answers `org.freedesktop.FileManager1` with Vitreus's Files | python3-gobject, python-dbus | — | — | D-Bus activation through a service file upstream's installer writes | not active: the look writes no D-Bus service file (no install scripts); the desktop's file manager answers |
| vitreus-files | opens Files (files/files.plm) in a window | pleamar (the compat name) | — | — | from the launcher | works |
| vitreus-fonts | the font setup that draws the shell in the theme's typeface | python3, fontconfig (`fc-list`, `fc-match`) | — | — | at the shell's start, and when the theme's font changes | works |
| vitreus-keep | runs a scene again when it stops; gives Hyprland's gaps back at the end | sh, pgrep | `eval` (the gaps), `reload` | — | the desktop widgets Vitreus starts itself (notes, sun, cards, add-ons); not the shell, which VictiDE keeps (patch 0008) | works: `eval` and `reload` answered `ok` by victi-hypr |
| vitreus-lyrics | a song's timed lyrics for the player | python3 | — | lrclib.net | when a song starts with the lyrics view open | works |
| vitreus-nettraf | bytes in and out of an adapter, for the chart on Settings > Network | python3, `/proc/net/dev` | — | — | 4/s while that page is open; nothing otherwise | works |
| vitreus-portal | answers the portal's file chooser with Files | python3-gobject, xdg-desktop-portal | — | — | only if the portal is configured to use it (the installer does that) | not used: the portal's pickers are VictiDE's (never replaced) |
| vitreus-rec | screen recording that pauses and moves (pieces joined with ffmpeg) | wf-recorder, ffmpeg | — | — | while recording | works (limen has wlr-screencopy) |
| vitreus-report | a bug report of the person's system for upstream's issue form | sh, git, curl | `version`, `monitors`, `layers` (answered; `layers` empty) | github.com (opens the issue form; the person sends it) | by hand | works (VictiDE never runs it) |
| vitreus-sysmon | CPU, memory, disks, temperatures, processes for Settings > System monitor | python3, `/proc`, `/sys` | — | — | 1/s while that page is open; nothing otherwise | works |
| vitreus-themes | lists the themes into themes.json | python3 | — | — | at start and on a theme change | works |
| vitreus-tvremote | the TV Remote add-on: Android TV remote protocol v2 | python3, openssl | — | the TV on the local network (6466/6467) | while the add-on is open | works (off unless the add-on is used) |
| vitreus-view | pictures and videos in View | pleamar, mpv, jq; yt-dlp for web links | `-j clients`, `--batch` (`setfloating`, `resizewindowpixel`, `movewindowpixel`) | the links the person opens | by hand / from Files | degraded: `-j clients` answered; `setfloating`, `resizewindowpixel`, `movewindowpixel` answered "not yet" (metator has no absolute move of a floating window): View opens tiled |
| vitreus-vpn-split | which apps skip the VPN (nftables mark) | nft, ip, systemd; root through `pkexec` | — | — | from the VPN page | missing: its root half (`vitreus-vpn-split-daemon`) is left out of the package; `setup` fails and says so |
| vitreus-wallhaven | searches and downloads wallpapers from wallhaven.cc | python3 | — | wallhaven.cc (API, w./th. pictures); an API key if the person sets one | from the wallpaper picker; waits 15 s when told to slow down | works |
| vitreus-zen | Zen Browser in the shell's colours | python3 | — | — | from Settings > Apps, and on a palette change if a profile wears it | works (writes into Zen's profiles, as upstream) |

Left out, and what that costs:

| Program | Why left out | Effect on the look |
|---|---|---|
| vitreus-watch (`vitreus-watch.rs`) | a Rust source upstream's installer compiles: a look ships no compiled programs | the shell asks on its timers instead (its own fallback): `socat` to the compositor twice a second, the cameras' state every 2 s, awww's cache by timer: see the idle numbers |
| vitreus-inhibit (`vitreus-inhibit.c`) | a C source, compiled by the installer | the Awake (Caffeine) tile is hidden (`which vitreus-inhibit` fails); VictiDE's idle inhibit is the shell's |
| vitreus-mail | a Rust crate | the mail card says no mail account |
| vitreus-greeter, vitreus-polkit-agent | the login screen and the polkit dialog are VictiDE's | none: VictiDE's are used |
| vitreus-vpn-split-daemon | a root daemon | split tunnelling unavailable |
| vitreus-sync-addons | updates the add-ons from the network into the shell's folder | add-ons follow the package |
| vitreus-peekrun, vitreus-vetris | the games need pleamar language 0.15 | the Games entries do nothing |
| vitreus-thumb, vitreus-term | not in upstream's tree at this commit (the scenes check with `which`) | none (upstream's fallbacks) |

### Other things checked

- **Wallpaper**: `awww-daemon` started with the look; the picker
  (`wptrans` satellite for its dissolve) lists `~/Pictures/Wallpapers`
  and sets it with `awww img`. Works; VictiDE's wallpaper part does not
  run. The wallhaven search needs the network.
- **Palette pipeline**: from the wallpaper through `iris` (not packaged on
  the test host: the shell falls back to its stock or named palettes, as
  upstream does without it); the palette is written into the run copy
  (`palette.plm`, `palette.json`), frames get it through `hyprctl eval`
  (victi-hypr → metator's palette); the look's `[style.palette]` is the
  stock one for the time before.
- **Screenshots**: Vitreus's own (`snap/`, grim + slurp, limen's
  screencopy) on its Super+A chords; VictiDE's Print/Shift+Print go to it
  through `[shell.msg]`. Screen recording: `vitreus-rec` (wf-recorder).
- **Clipboard**: `wl-paste --watch cliphist store` from autostart (the
  data-control protocol is allowed to non-sandboxed clients); the
  history is a mode of its launcher; VictiDE's clipboard part does not run.
- **Lock**: every lock button and its power menu's Lock run
  `victi-shell msg session lock` (patch 0003): e2e, Super+L and
  `emit pow_press 0` both reach `victi-lock`.
- **Power menu**: Sleep, Log out, Restart and Power off ask VictiDE's
  session (patch 0020; "Session and power", below).
- **Night light**: needs `hyprsunset` installed (the manifest lists it as
  optional). Vitreus asks `which hyprsunset` (`logic/nightmode.luau`); with
  it, it starts the daemon and sends `hyprctl hyprsunset temperature K` /
  `identity`, which victi-hypr maps to VictiDE's night light on and off (the
  temperature is shell.toml's `[night_light]`, not K). Without it, Vitreus
  falls back to a Hyprland screen shader (`decoration:screen_shader`), which
  victi-hypr refuses ("screen shaders are not offered"): Night mode then
  does nothing.
- **Network, Bluetooth, audio**: through scaena's services (NetworkManager,
  BlueZ, PipeWire), the same ones VictiDE's shell uses; secrets and
  pairing go to VictiDE's agents (`netagent`, never replaced). Volume and
  brightness keys: `[shell.msg]` → `wpctl` / `brightnessctl`, Vitreus's
  own pills show them.
- **Notifications**: one server at a time (e2e: Vitreus owns the name
  while applied, VictiDE's host again after the revert).
- **Workspaces, struts, monitors**: workspaces as VictiDE has them,
  dynamic or fixed ("Workspaces", below); the bar's room comes from victi-hypr's `set-struts`; a
  second monitor added later makes it restart itself to fit (`screens:`
  rewritten in the run copy), and VictiDE starts it again: one copy,
  patch 0008; on two monitors from the start it is fitted before its first
  start and starts once (e2e `--look-vitreus`, also from the installed
  tree with `VICTI_E2E_PREFIX`); the pictures are of
  the first monitor only. `hyprctl reload` is answered.
- **Network endpoints of the scenes** (not of a helper): Open-Meteo
  (`api.open-meteo.com`, `geocoding-api.open-meteo.com`) every 30 min for
  the weather, `ipwho.is` for the place unless one is set; the AUR's
  updates through `paru`/`yay` every 30 min if one is installed; the Home
  Assistant add-on (the person's server, iTunes and AniList for artwork);
  the launcher's web shortcuts only open the browser.

## Session and power

Every way Vitreus has to lock, sleep, log out, restart or power off, and
what each does as a VictiDE look:

| Where | Upstream runs | As a look |
|---|---|---|
| Power window of the control centre (Super+Escape, or its Power tile): Lock | `pleamar --say lockscreen` | `victi-shell msg session lock` (0003): victi-lock |
| … Sleep | `systemctl suspend` | `victi-shell msg session suspend now` (0020) |
| … Log out | `hyprctl dispatch hl.dsp.exit()` | `victi-shell msg session logout now` (0020) |
| … Restart | `systemctl reboot` | `victi-shell msg session reboot now` (0020) |
| … Power off | `systemctl poweroff` | `victi-shell msg session poweroff now` (0020) |
| The dashboard's power card (Lock, Sleep, Log out, Restart, Shut down) | the same (`pow_press`) | the same as the Power window |
| The launcher's "Lock session" | `pleamar --say lockscreen` | `victi-shell msg session lock` (0003) |
| The launcher's "Suspend" | `systemctl suspend` | `victi-shell msg session suspend now` (0020) |
| Idle (Settings > Idle) | a hypridle file with `systemctl suspend` | not started (0005); VictiDE's `[lock]` times |
| Its lock screen | `loginctl`, its own session calls | left out of the package; victi-lock locks |
| Its key bindings | none for the session | VictiDE's Super+L (victi-lock), Super+Escape (this Power window) |

- **One confirmation.** Each tile acts once held for 0.7 s (a countdown
  ring and "Hold one to confirm"); a click does nothing. That hold is the
  confirmation, so `session ACTION now` acts at once: VictiDE's session
  menu, which asks again with its countdown, does not run under a shell
  look. `victi-shell msg session ACTION` without `now` (a script, a key of
  VictiDE's) opens this Power window, where the person holds the tile.
- **Log out** is VictiDE's: the session launcher is told to end
  (SIGTERM), stops every part and the look, and exits with status 0, which
  ends the session for a display manager as from a console. Nothing of
  the look is left (its processes carry its token and go with it).
- **Sleep, restart, power off** go to logind through the shell, with
  `[session] actions` (an action left out is refused, and Vitreus's
  notification says so: "Couldn't power off"). Polkit's question, if
  logind asks one (another user logged in: `*-multiple-sessions`), comes
  from VictiDE's agent. An inhibitor (a program holding off sleep or
  shutdown) is named in the shell's log (`session: poweroff asked past an
  inhibitor: …; logind decides`); logind's own rules decide, as for
  `systemctl`.
- **victi-hypr** answers the same for any shell written for Hyprland:
  `dispatch exit` is a log out at once, and an `exec` of `hyprlock`,
  `loginctl lock-session`/`terminate-user`/`terminate-session`,
  `systemctl suspend`/`hibernate`/`reboot`/`poweroff`, `hyprctl dispatch
  exit` or `uwsm stop` (alone or in a short `;`/`&&` line) becomes the
  matching session order in place of the command.
- **Before** (look 2026.12.5-6 and VictiDE 0.3.0-rc.2): Log out did
  nothing: `hyprctl dispatch exit` asked VictiDE's session menu, which a
  shell look does not run, and Vitreus dropped the answer. Sleep, Restart
  and Power off went straight to `systemctl`, past `[session] actions`
  and the shell's log. Super+Escape opened the Power window the first
  time; after that it mostly opened the control centre without it (its
  `[shell.msg]` set two facts, the second undone by the control centre's
  own rule), and the window had no keyboard. With the new VictiDE
  packages and the old look, Log out works (victi-hypr's `dispatch exit`
  is a log out at once; e2e); the rest needs the new look.
- **Keyboard** (patch 0021): the Power window opens from Super+Escape
  with the keyboard; Left and Right (or Tab) put a ring round a button,
  Return held on it for 0.7 s acts (the same countdown as the pointer's
  hold; let go early, nothing), Escape closes it. Upstream has no keys
  for it. The launcher's "Suspend" and "Lock session" are reached by
  typing and Enter.

The e2e (`--look-vitreus`, `vitreus_session_buttons`, report
`session_buttons` in vitreus-report.json) holds each tile with the pointer
against a stand-in logind and checks the request; the scenario
`tests/scenarios/tests/look.rs` holds Log out in a session of the real
launcher and checks its status and that nothing is left.

## Idle

Wake-ups a second at rest, every process of the session but the fixtures
(limen, metator, the buses, PipeWire), each process's threads summed, the
best of three 10 s windows (e2e `--look-vitreus`, lavapipe, 1920×1080, two
outputs):

| | wake-ups/s |
|---|---|
| VictiDE's shell (before applying) | 0.0 |
| Vitreus, total | 82.5 (79.7 in the run before) |
| — its entry scene (`vitreus.plm`) | 77.5 (74.8) |
| — `desktopclock`, `desktopsysmon` | 2.2 and 2.2 (2.3 and 2.2) |
| — `awww-daemon`, the `wptrans` satellite | 0.2, 0.3 |
| — victi-shell itself while the look is applied | 0.1 (it was ~30 before the fix that stops knocking on the look's processes) |

For scale, VictiDE's own whole shell in `run.py --idle` (same host, the
same day): 1.3 wake-ups/s.

What polls, in the entry scene's own logic: nineteen 1 s timers (the clock,
battery, network rates, the bar's modules), ten 2 s and ten 5 s ones, and
without `vitreus-watch` (left out: a compiled helper) its fallback asks the
compositor's socket twice a second and the cameras every 2 s. Helpers
that run on their own clock only while a page needs them: `vitreus-sysmon`
1/s (Settings > System monitor), `vitreus-nettraf` 4/s (Settings >
Network), `vitreus-calsync` every 15 min, the weather every 30 min,
`vitreus-feedfetch` with the News add-on, `vitreus-keep` every 30 s for a
widget it keeps. None of it runs once the look is reverted (e2e: nothing
with the look's token left).

## One place for settings

With Vitreus applied, its Settings panel is the one place for settings: it
shows Vitreus's own pages and every page of VictiDE's Settings, drawn with
Vitreus's own rows (patch 0012). VictiDE's Settings window keeps working
beside it, and the two stay in step: a change in either, or in an editor,
shows in the other at once.

- **Where.** The sidebar's VICTIDE section (in place of SCREEN) lists
  VictiDE's pages as `victi-shell msg settings pages` gives them, in
  VictiDE's order and names, each with the glyph VictiDE's Settings has
  for it (its `icons.scn`, drawn in Vitreus's pencil): Appearance, Displays, Network, Bluetooth,
  Keyboard, Mouse & touchpad, Windows, Shortcuts, Window rules, Bar &
  notifications, Screenshots & clipboard, Widgets, Default apps, Lock &
  power, Privacy, Advanced, About. Vitreus's own pages (Wallpaper, Theme,
  Glass, Style, Bar, Workspaces, Widgets, Add-ons, Notifications, Display,
  System monitor, Network, About) stay as they were. The launcher's
  "Settings: …" entries open the matching page.
- **How.** A page is drawn from `settings rows PAGE` (the interface:
  [writing-a-look.md](writing-a-look.md), "Showing VictiDE's settings in
  your look"): a card for each section, its name above it; a switch for a
  toggle; Vitreus's segmented picker for two or three short choices; a
  stepper for longer lists; a slider with its value for a number with a
  range; a value with Edit for text, commands, colours (with a swatch of
  the colour) and the rest; a help line on as many lines as it takes (the
  logic measures it with the advances of the package's Space Grotesk, and
  the row grows with it); a dot
  at the card's edge when the value is not the default, which puts it
  back. A change is `settings set`, checked and written by VictiDE as its
  Settings writes it; a refused value says why under the row (in the
  editor) or at the foot of the page. `settings watch`, kept open by the
  logic (`spawn`), redraws a row when it changes anywhere; nothing polls.
  The rows are drawn in 16 slots filled with the ones round the part in
  view, so a page of any length costs the scene the same.
- **Once.** The pages that set VictiDE's settings in Hyprland's terms are
  gone (build.sh removes them, patch 0012 takes their rows out): Hyprland,
  Idle, Night mode, Lock screen, Greeter, Keybinds (and niri's). What 0011
  wired there (gaps, corner rounding, animations, sensitivity, follow
  mouse, natural scroll, the layout, the idle times) and what it handed off
  (the lock, the shortcuts, the displays) is now VictiDE's own row, once:
  e2e checks that no setting id is on two pages.
- **Each setting once, with Vitreus's own.** Where Vitreus has a control
  of its own for one of VictiDE's settings, the manifest says so
  (`[shell.owns]`) and VictiDE's row is a button to Vitreus's page instead
  of a second control: the accent (while Vitreus is applied VictiDE's own
  surfaces take the accent of Vitreus's colours, its theme and Iris from
  its wallpaper) and the font, Theme's; the wallpaper (the picture, its
  mode, fit, colour, rounding and spanning), Wallpaper's. A font picked on
  Theme is VictiDE's too (`settings set font`), so VictiDE's windows,
  dialogs and lock follow the shell's face. The light or dark Style is
  VictiDE's alone (Vitreus's Style page is its drawing style: line and
  fill), and so is the picture on the lock and login screens. VictiDE's
  Settings window keeps all of these as its own rows.
- **Shortcuts, in place.** Each shortcut is a row; Edit records the keys
  pressed (pages/victi_keys.plm) or takes them typed (`Super+Shift+T`);
  empty takes them off. A clash says which shortcut has the keys, with Use
  it anyway (`settings take`: that one loses them). Chords VictiDE itself
  binds never reach the panel, so those are typed. A shortcut's own page
  ends with Remove (`settings remove bindings N`): an added one goes, a
  default one stays listed as Not set and its dot binds it again; a window
  rule's page has the same.
- **Displays, in place.** Displays' Arrange opens Vitreus's own Display
  page (the monitors on a canvas, modes, scale, rotation). Its Apply hands
  the layout to VictiDE's Settings, `victi-settings --try-displays
  'NAME,on,WxH@HZ,X,Y,SCALE,TRANSFORM;…'`, which shows VictiDE's own
  "keep these settings?" countdown and reverts when it runs out: the safety
  is VictiDE's dialog's, whoever asked. Displays' other rows (the GPU, the
  night light and its schedule) are drawn on the page.
- **The look.** Appearance's first row is the look applied; choosing
  another applies it (`settings set look ID`): the panel is put away first
  and Vitreus ends as VictiDE's own shell comes back (e2e reverts this
  way).
- **Privileged settings.** The polkit agent and the lock's command are
  plain rows (shell.toml); the greeter's settings are the administrator's
  (`victi-greeter`) and are not among VictiDE's Settings' rows, so there is
  nothing of them to draw; the displays' trial is VictiDE's dialog.

Hand-offs: one clearly marked button (Open) that puts the panel away and
opens VictiDE's Settings on that page, for each part VictiDE's settings
interface does not express as rows yet. The list is the settings
interface's own (`elsewhere` in victi-config's `settings/iface.rs`): what
is not in it is drawn in place.

| Page | Button | What it would need to be drawn in place |
|---|---|---|
| Keyboard | A layout's variants and other options | xkb's variants of each layout to choose from, the compose key and the other xkb options (the layouts themselves, their order and the switch key are rows) |
| Windows | Named workspaces and hot corners | named records (workspaces) and a choice per corner of the screen (the column widths and layouts are rows) |
| Shortcuts | Layout switches and the lock screen | a shortcut that goes to one keyboard layout, and each shortcut's behaviour on the lock screen (adding, changing and removing a shortcut is in place) |
| Window rules | Frame rules | which windows get a frame of metator's (the rules themselves are records, added, changed and removed in place) |
| Widgets | Desktop widgets | VictiDE's widgets' places and options (Vitreus draws its own widgets) |
| Default apps | Default apps | choices filled from the desktop entries that open each type |
| Lock & power | Power mode | a live choice from power-profiles-daemon (Vitreus's Controls have it too) |
| Privacy | Screen sharing | live portal state |
| Network, Bluetooth | Networks, Devices | live D-Bus state (Vitreus's own Network page and Controls have them) |
| Advanced | Every key as TOML | a text editor of the files |
| About | About VictiDE | kept as a hand-off: VictiDE's About (and its logo) is VictiDE's window's only |

Not hand-offs any more: Appearance's "Pictures that come with VictiDE",
with the wallpaper's other rows, is a button to Vitreus's own Wallpaper
page (`[shell.owns]`), which chooses the picture in place; Displays'
Arrangement is Vitreus's own Display page (Arrange, above); the bar's
modules, kept programs and file folders are list rows of the Bar page
(while Vitreus is applied its own bar is what shows); the keyboard
layouts, the column widths and layouts, adding a shortcut and the window
rules are rows and records drawn in place (patch 0014).

## Settings, entry by entry

What each page of Vitreus's Settings does in the look (code read at the
pinned commit, with the patches; the headless run's pictures:
`vitreus-shots/uset/after/`, and rc2's, before patch 0012,
`vitreus-shots/uset/before/`). "Works": it does what it says. "Wired": it
works through VictiDE (what it calls is answered by victi-hypr, the
supervisor or metator). "Dead": what it calls has no answer here; "hidden":
not shown.

| Page | Entry | State | Why, and what it calls |
|---|---|---|---|
| Wallpaper | folder, browser, sort, parallax, one per workspace, Wallhaven search and keys | works | `awww`, the shell's own helpers (python3), the network for Wallhaven |
| Wallpaper | Iris: colours from the wallpaper | wired | `bin/iris`: Iris where installed, else `victi-shell palette` (a translation of Iris's generator, MIT); before, Iris was not installed and the colours never followed |
| Wallpaper | the picture chosen in VictiDE (Settings, `msg wallpaper set`) | wired | the manifest's `[shell] wallpaper = ["awww", "img"]`: the supervisor tells the look every change |
| Theme, Glass, Style | every entry | works | the scene's own settings; the glass is limen's (materials) |
| Theme | font | works | patch 0008: Space Grotesk where a theme names a font not installed; Space Grotesk itself comes with the package (`files/fonts/`, read by each scene with `font file`: before, a machine without it drew the shell in a fallback whose spacing left wide gaps between words); a font picked here is VictiDE's too |
| Bar | modules, size, auto-hide, docks, position (Island, Frame) | works | Frame's room: victi-hypr's daemon holds the struts (before: dropped at once, windows under the frame) |
| Workspaces, Widgets | every entry | works | "Which ones": ten fixed or as needed, VictiDE's `fixed_workspaces` (patch 0050); widgets are satellites |
| Add-ons | list, reorder, remove | works | install and update need the network (`vitreus-addons`) |
| Notifications | quiet hours, size, sound | works | the scene's own server |
| Notifications | mail account | dead | `bin/vitreus-mail` is left out (a Rust crate); the page says so ("Mail needs vitreus-mail, which is not built yet") and offers Build it, which needs cargo |
| Display | Apply (a mode, a scale, a position) | wired | patch 0012: VictiDE's Settings tries it (`victi-settings --try-displays`), with its own keep-or-revert countdown |
| Desktop | every page of VictiDE's Settings | wired | patch 0012: drawn from VictiDE's settings interface (One place for settings, above); in place of the Hyprland, Idle, Night mode, Lock screen, Greeter and Keybinds pages, removed |
| Display | the monitors, read | wired | `hyprctl monitors` answered by victi-hypr |
| System monitor | every entry | works | `vitreus-sysmon` (python3) |
| Network | Wi-Fi, address | works | `nmcli` where NetworkManager runs |
| Network | VPN profiles, NordVPN | works where installed | `nmcli`, `nordvpn` |
| Network | VPN split | dead | its root daemon is left out |
| Controls | Caffeine | hidden | upstream hides it without `vitreus-inhibit` (left out: C) |
| About | version, build | works | patch 0004: no update check (the look is updated as a package) |

Nothing is hidden for being VictiDE's: VictiDE's settings are VictiDE's
own rows under VICTIDE, once, and the parts its interface does not draw
yet open its Settings on their page. Hidden: Caffeine (upstream hides it
without its helper). Still dead and shown: the mail account (the page says
why and offers to build the helper) and the VPN split. Glass's blur is
Vitreus's own glass (limen's material); VictiDE's window blur is VictiDE >
Windows.

VictiDE's own Settings say plainly what the look owns: with a shell look
applied, Appearance says it draws the bar, dock, launcher and panels with
its own theme and that its colours follow the wallpaper; Bar says its
settings come back when VictiDE's shell does; Windows → Effects says the
window effects, frames and gaps stay VictiDE's and that the look's
settings show these same settings.

## Words

As a VictiDE look, nothing a person reads in Vitreus names Hyprland or one
of its tools (hyprctl, hypridle, hyprlock, hyprsunset, hyprpaper, awww,
"dispatch", "keyword") where the thing is VictiDE's. Every string of the
look's scenes and logic at the pinned commit with those words was read
(the method: `looks/vitreus/check-words.py` lists them); the ones a person
sees are changed by patches (0012 for the settings and the launcher, 0013
for the rest, chosen over a table of overrides applied to the run copy so
that each change sits beside the code that shows it and fails loudly when
upstream moves), and the build fails when a string still names them,
unless `check-words.allow` names it with why it may stay: the 76 kept are
program names in the commands the look runs (`run("hyprctl", …)`, the
compat folder's hyprctl answers for VictiDE), shell commands, environment
variables, and the text of files it writes for another window manager;
none of them is shown. Vitreus has no translations (no locale files at the
pinned commit): English only, so there is nothing else to treat.

| String | Where it is shown | Now |
|---|---|---|
| "No hypridle" | Controls, the Caffeine tile without an idle daemon | "Not available" |
| "HDR is experimental in Hyprland: some apps look washed out." | Settings > Display, under the monitors | "HDR is experimental: some apps may look washed out." |
| "Hyprland did not take it: …" | Settings > Display, after Apply | "The displays did not take it: …" (on VictiDE, Apply asks VictiDE's Settings, whose own dialog answers) |
| "Hyprland's blur, for the flat look and glass that doesn't bend; see Frost" | Settings > Glass, Blur | "The desktop's blur, for the flat look and glass that doesn't bend; see Frost" |
| "Could not change the wallpaper (is awww running?)" | Files, Set as wallpaper | "Could not change the wallpaper" |
| "The wallpaper could not be changed (is awww running?)" | View, Set as wallpaper | "The wallpaper could not be changed" |
| "Pywalfox: no wallpaper (awww) — the theme goes without it." | Settings > Theme, the Pleamar themes add-on | "Pywalfox: no wallpaper is set — the theme goes without it." |
| Sidebar "Hyprland", "Idle", "Night mode", "Lock screen", "Keybinds" ("Greeter" hidden since 0009), their crumbs, and "niri"'s | Settings | removed: VictiDE's own pages in their place, under VICTIDE, in VictiDE's names (Windows, Pointer, Lock & power, Displays, Shortcuts…) |
| Sidebar heading "SCREEN" | Settings | "VICTIDE" (VictiDE's pages, then Vitreus's Display) |
| 0011's rows: "Window manager animations — Hyprland's own window and workspace motion", "Gaps", "Corner rounding", "Follow mouse", sections "· VICTIDE'S SETTINGS"; "opens VictiDE Settings" rows | Settings > Hyprland, Idle, Lock screen, Keybinds | gone with their pages: VictiDE's rows, VictiDE's labels and help ("Window animations — Off makes every window change instant", "Rounded corners", "Focus follows the mouse"…) |
| Idle's texts (hypridle, "Sleep (suspend)", "Lock even while video plays") | Settings > Idle | gone: Settings > Lock & power (idle lock, monitors off, lock before sleep) |
| "Settings: Hyprland", "Settings: Idle and sleep", "Settings: Night mode", "Settings: Display", "Settings: Lock screen", "Settings: Keybinds"; search words "hypridle" | Launcher | "Settings: Windows", "Settings: Lock & power", "Settings: Night light", "Settings: Displays", "Settings: Shortcuts", and new "Settings: Mouse & touchpad", "Keyboard", "Appearance" |
| "Settings: Greeter", "Settings: Pleamar-WM", "Reload Hyprland" | Launcher | hidden: no equivalent (the login screen is VictiDE's; VictiDE takes every setting at once, there is nothing to reload) |
| look.toml: hyprsunset "Vitreus takes Hyprland's screen shader instead…", socat "Hyprland's event socket", awww-daemon "the wallpaper (awww)", the workspaces suggestion "as Hyprland's are in its setup" | `victi-look info`, the install dialog | reworded in VictiDE's words |
| "hyprctl", "awww", "hyprsunset" in the list of programs the look runs, and as optional programs | `victi-look info`, the install dialog | kept: they are facts about what the look runs (a program's name) |
| Settings > About: Vitreus, its author, its licence | Settings > About | kept: facts about Vitreus |

Before and after: `vitreus-shots/uset/before/` (rc2's Settings, every
page) and `vitreus-shots/uset/after/` (`uset-after-pg_glass.png`,
`uset-after-pg_disp.png` for the renamed texts).

## Legibility of the desktop widgets and the panels

Reported on a real machine (0.3.0-rc.2's package, a wallpaper of one's
own): the widgets' words, the calendar's most, and the Control Center's
were hard to read. Measured headless (two 1920×1080 outputs, lavapipe,
limen's material budget raised as a graphics card keeps it) over six test
wallpapers made by `tests/e2e/run.py --legibility` (victi-shell): light
and busy, light and flat, dark, half light and half dark, saturated, and
VictiDE's stock light one; in the Glass theme (Iris's colours from the
wallpaper) and in Milkbox (a light theme with plates). Each word's
contrast is WCAG's, read off the screen (the glyphs' cores against what is
right round them); a panel's is the palette's ink and faint against the
worst plate under its worded controls (tiles, rows, the sliders' row),
read off the screen.

What was behind the words, and why so little:

- **The glass without a lens** (the four desktop cards', the
  dashboard's, the overview's: `lens: false`). Upstream, on
  Hyprland, it is its colour at 36 % over Hyprland's blur, which also
  takes some contrast out of what it shows (white comes to about 0.77).
  scaena mapped it as its own glass: 22 % of the colour in linear light at
  the shell's opacity (the cards' 85 % let 15 % of the sharp wallpaper
  through), about half the backing. Fixed in scaena (compatibility mode
  only, `materials::as_upstream_fill`): limen now draws upstream's
  backing.
- **The bar's glass** (the bar, and the Control Center, the launcher,
  the notifications and the other drawers that grow out of it: patch
  0006's `waveglass`). The same 22 % in linear light.
  `files/waveglass.wgsl` now lays upstream's 36 % fill over Hyprland's
  levels.
- **Upstream itself** is not legible over a light wallpaper: its light
  words on that backing read at about 2.6:1 there, the other months' days
  (30 %) at under 2:1. So the cards' glass takes limen's adaptive dim
  (patch 0040: a light wallpaper brought down to a grey, a dark one left),
  and so does the bar's glass (in `waveglass.wgsl`, the same curve, to
  40 % grey): the glass still shows the wallpaper, blurred and darker
  where it is light. The launcher's chosen row, the one light plate on
  that glass, takes a lighter wash and its description in ink (0040).
- **Milkbox's palette**: its ink was 3.0:1 to 3.7:1 on its own plates
  and panels, its faint 1.7:1 to 2:1, white on its accent 3:1 (patch
  0040 darkens the three).

Lowest contrast of each kind of words over the six wallpapers, before
(the package 2026.12.5-6 with scaena as in 0.3.0-rc.2; the package of
0.3.0-rc.2, 2026.12.5, has the same worst cases: its glass is the same)
and after (2026.12.5-23 with this scaena):

| Surface | Words | Before | After |
|---|---|---|---|
| Calendar | days | 1.00 (half and half) | 6.38 (saturated) |
| Calendar | other months' days (3:1) | 1.00 | 4.49 |
| Calendar | weekdays, week | 1.00 | 4.50 (at the light and dark halves' edge) |
| Reminders | items, title | 1.24 | 6.65 |
| Reminders | "clear done" | 1.22 | 4.56 |
| System monitor | labels | 1.15 | 5.12 |
| Sun clock | labels | 1.22 | 5.07 |
| Control Center | ink (titles, values) | 2.24 | 6.62 |
| Control Center | faint (a tile's state, "Off") | 1.42 | 4.19 (saturated; 5.00 or more elsewhere) |
| Launcher | ink on the chosen row | 2.14 | 5.11 |
| Launcher | faint on the chosen row (its right-hand note) | 1.35 | 3.23 |
| Bar | ink on the clock's pill | 1.22 | 3.23 |
| Milkbox, every card | days, labels; today | 1.40 to 3.70; 2.96 | 3.16 (other months) to 7.15; 5.72 |
| Milkbox, panels and bar | ink; faint | 3.01; 1.66 | 6.7; 4.8 |

The panels' rows are Vitreus's Glass palette (ink #f5f7f5, faint
#c2c7cc) against the plates measured; with Iris's colours from these
wallpapers faint is lighter, and the run's own table has the Control
Center at 6.7:1 or more and the launcher at 4.5:1 or more for both.
Milkbox's panels are opaque plates: the after figures are its new ink and
faint against the plates measured. What stayed under then (the bar's clock
pill under Vitreus's highlight, the note at the right of the launcher's
chosen row, the clock's glass digits over a light and busy wallpaper) was
taken up by the second pass below.

### Every surface, every theme (2026.12.5-26)

The second pass measured what the first did not: notifications (the popups
and the centre), the OSDs, the tray panel and its menus, the media and
battery popups, the power window, tooltips, context menus, the wallpaper
picker, the overview's labels, the dashboard and Settings (Vitreus's own
pages, the VICTIDE pages and the sidebar), the bar in its six layouts; for
the eight Vitreus themes (Iris for Glass), each over the light and busy, the
light and flat and the dark wallpaper (`run.py --surfaces vitreus`, with
`VICTI_LEG_THEMES`, `VICTI_LEG_WALLPAPERS`, `VICTI_LEG_LAYOUTS` and
`VICTI_LEG_SURFACES` to narrow it). The words are those the scene describes
inside the surface (a zone's label where it has no texts of its own, read as
a graphic at 3:1); their contrast is read off the screen as before; a number
17 px tall or more is large text (3:1), other words body text (4.5:1). A
workspace card of the overview is one zone with its words in its label: it
is cut into cells, its words found by the pixels. What WCAG asks no contrast
of is still listed where the scene does not say so (a disabled control, an
illustration, a preview): the table counts it.

Fixed by patches 0041 to 0048 (the table at the top has each one's
details): the clock's digits on a smoked edge of their own (0041); the bar's
glass keeping its dim when its material is off (0042); the words beside the
clock, the launcher's chosen-row note, and the glass of the OSDs,
notifications, overview and dashboard dimmed under light words (0043); the
themes' faint, accent and off fill at 4.5:1 on their own plates (0044);
secondary words no longer faded twice (0045); Settings' rows saying when
they are laid out, so the test waits for them (0046); the chosen choice and
the sidebar's chosen page on a half-accent wash (0047); the dashboard's
speaker and sun in ink (0048). In VictiDE's own shell (victi-shell): the
arrangement glyph on the workspaces in full ink over glass.

Lowest contrast of each surface over every theme and wallpaper, before
(2026.12.5-24) and after (2026.12.5-25 and -26: the overview, the toasts,
the volume OSD and the dashboard with -26), and how many of its rows (one per
theme and wallpaper, its worst words) stay under. The table row by row is
kept with the pictures. The battery's and the media popups' words are one
zone each over a card: they had a figure before (the whole card's), not
after; the tooltips' words are not described. In the pictures all three
read.

| Surface | Before | After | Rows under, before → after | Lowest after |
|---|---|---|---|---|
| Bar (six layouts) | 1.81 | 1.90 | 43 of 57 → 31 of 57 | the clock's minutes (Cyber, light and busy; 3.4 in another run) |
| Calendar | 1.54 | 2.34 | 27 of 27 → 20 of 27 | the light themes' days on their tinted cells |
| Control Center, its network and Bluetooth pages, power window | 1.88 | 2.17 | 40 of 94 → 32 of 92 | the screen recorder's icon |
| Launcher | 1.66 | 2.12 | 18 of 27 → 18 of 27 | the prefix chips' glyphs ("= calc") |
| Notification centre | 1.46 | 2.33 | 18 of 27 → 15 of 27 | its tab icons |
| Toasts | 2.41 | 3.36 | 10 of 20 → 0 of 22 | |
| Volume OSD | 2.13 | 2.93 | 5 of 11 → 2 of 14 | Paper's faint on its paper |
| Overview | 1.25 (whole cards) | 1.09 (cells, 4.5:1) | 12 of 27 → 16 of 16 | Cyber's glyph rain, the clock seen through a card; "Nothing here" in faint |
| Dashboard | 1.16 | 1.48 | 26 of 27 → 26 of 27 | the cat (an illustration); the speaker 1.6:1 to 2.6:1 in Glass and Cyber |
| Settings, every page | 1.26 | 1.34 | 137 of 162 → 109 of 161 | disabled segments, theme cards, thin icons |
| Tray and its menu | 1.60 | 1.66 | 29 of 54 → 28 of 54 | the menu's last row as a whole |
| Wallpaper picker | 3.20 | 3.20 | 0 of 20 → 0 of 21 | |
| Desktop widgets (no clock) | 1.37 | 3.16 | 37 of 107 → 11 of 108 | small secondary words on Cyber's and Paper's plates |
| Clock | 0.00 | 0.00 | 17 of 27 → 17 of 27 | digits not found in a picture (the minute turning); 1.1:1 to 2.5:1 otherwise |

What stays under, and why:

- **Thin strokes and small glyphs.** An icon drawn in a palette's ink
  (10:1 as colours) reads at 2.4:1 to 2.9:1 off the screen when its strokes
  are a pixel wide (Phosphor Light at 14 px: the panels' tab icons, the
  launcher's prefix chips "= calc" and "+ packages", the calendar's month
  arrows): the measurement takes the glyph's anti-aliased core.
- **Disabled controls and previews**, which WCAG does not ask contrast
  of, are left out where the scene says so; where it does not (Iris's and
  Motion's segments when they do not apply, the Transition segments under
  the page's bottom fade, theme and wallpaper cards) they show in the
  table as under.
- **Illustrations** ("Poke the cat", the dashboard's room).
- **The calendar's days in the light themes** over its tinted day cells:
  2.3:1 (Paper) to 3:1 (Doodle, Milkbox).
- **The overview's "Nothing here" and window count**, in faint on the
  card's darkened screen: 1.6:1 (UwU) to 3.6:1; lower where a cell takes
  Cyber's glyph rain over the cards or the clock seen blurred through a
  card (Glass over the dark wallpaper, 1.1:1).
- **The dashboard's speaker** (also the Mute button) among the level's
  hatching: drawn in ink (0048) it reads in the light themes, and at 1.6:1 to
  2.6:1 in Cyber, as the accent did (1.6:1 to 2.8:1). In Glass it lies on a
  disc of the accent (0057), 8:1 or better.
- **The clock's glass digits**: 1.1:1 to 2.5:1 over the light and busy
  wallpaper in the other themes, and a picture now and then with no digits
  found in it (the minute turning between it and the one without the
  clock). In Glass, frosted on a wider edge (0056), 4.7:1 or better.
- **Paper's volume OSD**: its percentage in faint on the OSD's paper,
  2.9:1; the other themes' read at 4:1 or more.
- **The tray menu's last row** ("Quit") reads at 1.7:1 as a whole row: its
  word is legible, the measurement takes the row's divider. Measured as a
  word, in Glass, it reads at 5:1 or better, at rest and under the pointer
  (0059).

In Glass, `--legibility` and `--look-vitreus` also measure four places on
their own, over each wallpaper they use, and fail under the threshold
whether strict or not: the clock's digits (3:1), the dashboard's speaker
(3:1), the note on the launcher's chosen row (4.5:1) and the tray menu's
"Quit", at rest and under the pointer (4.5:1).

With the material off (`VICTI_LEG_MATERIALS=off`, as a card that switches
`waveglass` off for time): the bar's and the panels' glass keep the dim
(the panels grey over a light wallpaper, not white), and every word of
the panels reads over the dark wallpaper (3.8:1 or more). Over the light
ones the words read; the tab icons and the month arrows, thin strokes on
a lighter grey than the material's, read at 2.3:1 to 3:1, and the clock's
glass digits at 1.3:1 (busy) and 2.2:1 (flat).

#### What a graphics card could still change

Every figure above is lavapipe's, with limen's material budget raised so
the materials stay on, as a graphics card keeps them. On a real card:

- **The bar's material could be switched off for time.** limen then
  logs, once, `material shader: <name>: frames drawing it took more than
  <N> ms of the GPU, <K> times in its last <M> frames; switched off until
  its source changes; its regions are drawn with the built-in glass`
  (a warning), and scaena logs `render · the compositor does not draw a
  glass as asked: … (its built-in glass instead)`. The bar's bodies then
  keep their `dim: 70%` (patch 0042): checked by forcing the switch-off
  (`VICTI_LEG_MATERIALS=off`), the figures above.
- **A body with more shapes than limen's slots** (the bar's notches and
  frame layouts) is drawn in strips: scaena's `--check` note "with more it
  is the compositor's built-in glass in strips (its tint, dim and lift
  kept)"; the dim is kept there too.
- **Blur.** limen's blur on a card is the same filter, but the radius and
  the levels of Hyprland's blur that `waveglass.wgsl` copies are
  Hyprland's documented defaults, not measured against a Hyprland on the
  same wallpaper. A wider blur makes a busy wallpaper calmer behind the
  words (better); the dim's ceiling does not depend on it.
- **The clock's halo** (patch 0041) is a body glass with `dim: 86%`; a
  card that has no room for it in limen's slots draws it in strips, its
  dim kept. limen logs `material shader in use` when a body's material
  is drawn by the card.

## Defects found in daily use (2026-12-07)

Found on a real machine (0.3.0-rc.1, RTX 4060, two 1080p outputs),
reproduced headless (two 1920×1080 outputs, lavapipe, limen with a raised
material budget).

1. **Settings that did nothing**: above. Each entry with a VictiDE equivalent now sets it or opens it (patch 0011, victi-hypr's `wired.rs`, `victi-idle`); e2e `--look-vitreus` moves Corner rounding, Natural scroll and Idle's lock time and reads metator.toml, limen.toml and shell.toml, and presses the Lock screen and Keybinds rows and Display's Apply (VictiDE's Settings started on `lock`, `shortcuts`, `displays`).
2. **A strong glow along the glass's edges.** scaena paints the glass's
   highlight over limen's glass with upstream's alpha, mixed by upstream in
   sRGB values; limen blends in linear light, where its faint tail
   (`0.14 × exp(−d/10)`, about 30 px in) over a dark glass lifts it about
   three times as much (inside the control centre's edge: 105 with
   materials, 74 without; the README's picture ≈ 85). scaena now gives the
   alpha that, blended in linear light over the glass's own colour, gives
   the sRGB mix (`lit_alpha` in shape.wgsl); scaena's test
   `the_highlight_over_limen_s_glass_is_not_a_glow` compares the lift with
   and without materials.
3. **Colours that did not follow the wallpaper.** Iris was not installed
   (Vitreus runs it on every change), VictiDE's wallpaper choice never
   reached awww, and Vitreus's border colours were ignored. Now: `bin/iris`,
   the manifest's `wallpaper` command, border colours to metator's palette,
   and the dialogs and the lock take the look's accent.
4. **No way to switch modes.** The look's suggestions took Super+Space
   (toggle-mode) and Super+Shift+Space (next-layout); `general:layout` was
   a fixed "scrolling" and a layout set was ignored. Now the suggestions
   are gone, victi-config refuses a look that takes those keys, a ticked
   suggestion is undone when the look goes, and the Hyprland page's Layout
   is metator's mode.
5. **The launcher and programs only on the second monitor.** victi-hypr
   called metator's keyboard-focused output Hyprland's focused monitor;
   Hyprland's is the pointer's. Now the pointer's, and what is launched
   opens there.
6. **Windows flush against the bars.** In the Frame layouts the room Vitreus
   asks for (`gaps_out`) was held by the short-lived `hyprctl` process, so
   metator let it go at once: windows under the frame, 24–36 of 48 presses
   on window edges reaching Vitreus's surface. Island's exclusive zone was
   right. Now held by victi-hypr's daemon, per output, and whole: with
   `outer_gap` taken off (as first done) the stacking windows, put against
   the usable area's edge, still lost 3 px of their edge to the frame's
   glass (4 of 48 presses); a side wider than `outer_gap` is the look's and
   held whole, so tiled windows keep 8 px more than under Hyprland;
   e2e `--look-vitreus` presses every edge of four windows on two outputs in
   every mode and both layouts (limen's debug `under X Y`).

