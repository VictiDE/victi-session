# Vitreus as a VictiDE look

Vitreus (natepayn3, MIT, <https://github.com/natepayn3/Vitreus>) runs whole
on VictiDE as a `shell` look: its own scenes in scaena's pleamar
compatibility mode, in place of every replaceable part of VictiDE's shell.
The lock, the login screen, the polkit dialog, the network and Bluetooth
secret dialog and the portal's pickers stay VictiDE's.

- The recipe: `looks/vitreus/` (README: where the package lives and why,
  how to make it). The package: `victi-look-vitreus`,
  `vitreus-2026.12.5.victilook`, from upstream commit `cd0eeef` (2026-12-05).
- The mechanism: [looks.md](looks.md) §1 (`shell`), §9.
- The compatibility layer: scaena's `victi/compat.md`, `victi-hypr`
  (`compat/hypr`), [the notes].
- What limen would need for the rest of its glass:
  [the notes].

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

- **Where.** `victi-look install` puts the package in
  `~/.local/share/victi/looks/vitreus/` (read-only for the shell: its hash is
  what was approved). Applied, the supervisor copies it to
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
- **VictiDE's bindings.** `[shell.msg]` answers VictiDE's own orders with
  Vitreus's surfaces: Super+D (launcher), Super+N (notifications),
  Super+V (the launcher: its clipboard search is a mode of it), Super+Escape
  (its power menu), Super+Alt+M (its player), Print and Shift+Print
  (its screenshots), the volume, microphone and brightness keys
  (`wpctl`/`brightnessctl`, Vitreus shows the change). Super+L stays
  `victi-lock`.
- **Vitreus's own chords** are offered, one at a time, for consent
  (`[[suggest]]` of one binding each, victi-config `suggest::binding_chord`,
  written by Settings in place of the binding of the same chord): Super+Space
  (launcher), Super+Shift+Space (settings), Super+C (controls), Super+B
  (wallpaper picker), Super+Tab (overview), Super+Shift+D (dashboard),
  Super+A / Super+Ctrl+A (screenshots), Super+Shift+A (recording). Not
  offered: Super+D (Vitreus's "show desktop": VictiDE's launcher key, which
  already opens Vitreus's launcher), Super+E (Files: a program of the look's
  `bin/`, not on the session's PATH; Files opens from the launcher), Caps Lock
  and Num Lock (Hyprland's non-consuming binds; metator's take the key).
- **Workspaces.** `metator.toml` `fixed_workspaces.count = 10`, suggested.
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

Left out of the package (build.sh lists them with why): `install.sh`,
`dev/`, `udev/`, `*/integrate.sh`, `peekrun/make_sprites.py` (installers
and developer scripts); `sddm/`, `bin/vitreus-greeter` (the login screen);
`pleamar-wm/`; `lockscreen/` but `shapes.svg`; `bin/vitreus-polkit-agent`;
`bin/vitreus-mail` (a Rust crate), `vitreus-inhibit.c`, `vitreus-watch.rs`
(sources); `bin/vitreus-vpn-split-daemon` (root); `bin/vitreus-sync-addons`
(self-update from the network); README pictures and notes.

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
- **Power menu**: Sleep/Restart/Power off run `systemctl` (logind's
  polkit rules; VictiDE's polkit dialog if asked); Log out runs `hyprctl
  dispatch hl.dsp.exit()`, which victi-hypr turns into `victi-shell msg
  session logout` (VictiDE's own way out).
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
- **Workspaces, struts, monitors**: ten fixed workspaces offered as a
  suggestion; the bar's room comes from victi-hypr's `set-struts`; a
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

## Settings, entry by entry

What each page of Vitreus's Settings does in the look (code read at the
pinned commit, with the patches; the headless run's pictures:
`vitreus-shots/owner4/1-*`). "Works": it does what it says. "Wired": it
works through VictiDE (what it calls is answered by victi-hypr, the
supervisor or metator). "Dead": what it calls has no answer here; "hidden":
not shown.

| Page | Entry | State | Why, and what it calls |
|---|---|---|---|
| Wallpaper | folder, browser, sort, parallax, one per workspace, Wallhaven search and keys | works | `awww`, the shell's own helpers (python3), the network for Wallhaven |
| Wallpaper | Iris: colours from the wallpaper | wired | `bin/iris`: Iris where installed, else `victi-shell palette` (a translation of Iris's generator, MIT); before, Iris was not installed and the colours never followed |
| Wallpaper | the picture chosen in VictiDE (Settings, `msg wallpaper set`) | wired | the manifest's `[shell] wallpaper = ["awww", "img"]`: the supervisor tells the look every change |
| Theme, Glass, Style | every entry | works | the scene's own settings; the glass is limen's (materials) |
| Theme | font | works | patch 0008: Space Grotesk where a theme names a font not installed |
| Bar | modules, size, auto-hide, docks, position (Island, Frame) | works | Frame's room: victi-hypr's daemon holds the struts (before: dropped at once, windows under the frame) |
| Workspaces, Widgets | every entry | works | metator's ten fixed workspaces (`[shell.suggest]`); widgets are satellites |
| Add-ons | list, reorder, remove | works | install and update need the network (`vitreus-addons`) |
| Notifications | quiet hours, size, sound | works | the scene's own server |
| Notifications | mail account | dead | `bin/vitreus-mail` is left out (a Rust crate); the page says so ("Mail needs vitreus-mail, which is not built yet") and offers Build it, which needs cargo |
| Lock screen | the sidebar row | opens VictiDE's Settings | patch 0011: upstream's lock screen is excluded and its page could change nothing; the row opens Settings > Lock & power (`victi-settings --page lock`: idle lock, monitors off, lock before sleep, keep warm, the lock's face with the look) |
| Display | the monitors, read | wired | `hyprctl monitors` answered by victi-hypr |
| Display | Apply (a mode, a scale, a position) | opens VictiDE's Settings | patch 0011: opens Settings > Displays, which writes limen.toml and asks before keeping a change (`hl.monitor` stays ignored: a trial with its own revert is the Displays page's) |
| Night mode | on, off, schedule | wired where `hyprsunset` is installed, dead without | `hyprctl hyprsunset temperature`/`identity` → VictiDE's night light (`msg night-light on/off`); the temperature is VictiDE's (shell.toml `[night_light]`), not the slider's. Without `hyprsunset` Vitreus sets a screen shader instead, which victi-hypr refuses |
| Idle | Lock the screen, Turn the screen off | wired | patch 0011: shell.toml `[lock] idle_after`, `monitors_off_after` through `hyprctl victi-idle` (read when the page loads, written when a slider moves); no hypridle (patch 0005) |
| Idle | Sleep (suspend), Lock even while video plays | faded | VictiDE has no sleep after idle, and its lock daemon honours every inhibitor |
| Greeter | — | hidden | patch 0009: the login screen is VictiDE's |
| Hyprland | Layout | wired | patch 0010 and victi-hypr: metator's mode (Super+Space switches it, the row follows) |
| Hyprland | Gaps (`gaps_in`), Corner rounding | wired | patch 0011 and victi-hypr: metator.toml `[columns] gap` (twice `gaps_in`), `[effects] corner_radius`; a theme no longer changes the corners. The room round the windows (`gaps_out`) is not a row: the bar sends it for its layout, and victi-hypr's daemon holds it as metator struts |
| Hyprland | Window manager animations | wired | limen.toml `[motion] enabled` (the system's reduced motion is VictiDE's `reduced_motion`, not sent as off) |
| Hyprland | Sensitivity, Follow mouse, Natural scroll (touchpad) | wired | limen.toml `[input.pointer]`/`[input.touchpad] accel_speed`, metator.toml `[focus] follows_mouse` (Off / On, Loose, Full), limen.toml `[input.touchpad] natural_scroll` |
| Hyprland | Border thickness, Resize from border | opens VictiDE's Settings | the frames' (Settings > Windows); faded |
| Hyprland | Allow screen tearing | faded | nothing in VictiDE: each window's own request |
| Keybinds | the sidebar row | opens VictiDE's Settings | patch 0011: its page reads and writes Hyprland's binds (`hl.bind`), which a VictiDE session does not have ("No keybinds found"); the row opens Settings > Shortcuts (metator.toml's `[[bindings]]`) |
| System monitor | every entry | works | `vitreus-sysmon` (python3) |
| Network | Wi-Fi, address | works | `nmcli` where NetworkManager runs |
| Network | VPN profiles, NordVPN | works where installed | `nmcli`, `nordvpn` |
| Network | VPN split | dead | its root daemon is left out |
| Controls | Caffeine | hidden | upstream hides it without `vitreus-inhibit` (left out: C) |
| About | version, build | works | patch 0004: no update check (the look is updated as a package) |

Nothing is hidden for being VictiDE's: an entry VictiDE has sets it
(through victi-hypr), or its row opens the page of VictiDE's Settings that
has it, this panel put away (`victi-settings --page`). Faded, with nothing
in VictiDE: Allow screen tearing, Idle's Sleep and Lock even while video
plays. Hidden: the Greeter page (the login screen is VictiDE's greeter) and
Caffeine (upstream hides it without its helper). Still dead and shown: the
mail account (the page says why and offers to build the helper) and the VPN
split. Glass's blur is Vitreus's own glass (limen's material), not
Hyprland's window blur, and VictiDE's window blur is Settings > Windows.

VictiDE's own Settings say plainly what the look owns: with a shell look
applied, Appearance says it draws the bar, dock, launcher and panels with
its own theme and that its colours follow the wallpaper; Bar says its
settings come back when VictiDE's shell does; Windows → Effects says the
window effects, frames and gaps stay VictiDE's and that the look's own
settings for them are faded.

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

