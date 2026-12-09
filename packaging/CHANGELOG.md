# VictiDE changelog

What changed for people using the desktop, by part. The revisions of each release are its tag `vX.Y.Z` in the nine repositories (and `repos/` records a working set).

## Unreleased

On `main` since 0.2.4-1, checked together on 2026-12-02: limen d6e93b4, limen-protocols a7b7e07, metator 5088eca, scaena 2620e2d, victi-shell b8a6893, victi-portal 1e81382, victi-config 2707b94, victi-session 0b3cc50, victi-settings 37af718, with the fixes of that check (the integration fixes: metator's and victi-portal's Cargo.lock, scaena's scrolling rounds, victi-shell's settings refresh and e2e waits, victi-session's scenarios, installed scene files, verify and smoke test). The check before, on 2026-12-01: limen fcfbba6, metator dc31213, scaena 382b66a, victi-shell fde44b0.

**The sixth revision of the window-manager protocol** (limen-protocols, limen, metator): revisions are told apart when the window manager binds (an earlier one is refused with a revision error), capabilities come first, `propose_size` and the dimensions carry serials that say which proposal a commit answers, output scales are told in 120ths and tiles sit on whole physical pixels. limen and metator of this release do not work with those of 0.2.4 (or the reverse): install every package at once and start a new session. The materials protocol is at version 6 (below: a shader's time paced, 122 shapes to a glass body, outlines of paths).

### New

- **Effects over windows** (limen, limen-protocols, metator, victi-config, victi-settings): every window can have rounded corners (drawn only: clicks in a corner still reach the window), a shadow (larger under the focused window), blur behind it where it is translucent, a lower opacity and a dim while another window has the focus, a tint, saturation and brightness, and a window shader of your own (WGSL, `fn window_effect`, the limits of glass shaders; animated only when it says so and only while a window using it is shown; switched off with a notification when limen refuses it or a frame of it takes more than 6 ms). **All off by default.** `[effects]` in metator.toml for every window, the effect keys of `[[rules]]` (`inactive_opacity`, `blur`, `corner`, `shadow`, `dim`, `tint`, `shader`, `shader_animated`, `override_redirect`) for one application, `metator msg window-effect [--window ID] KEY VALUE|default|reset` for one window (kept across a restart of metator). Unset colours follow the palette. A full-screen window gets none unless `[effects] fullscreen = true`, so it can still be scanned out directly; X11 tooltips and menus get none unless a rule says so. A window captured alone shows only its own pixels (no blur of what is behind it, no shadow, no shader), and nothing of any window is drawn while the screen is locked. At rest nothing is drawn. limen draws them for the window manager only, behind the capability `window_effects` within the sixth revision of the window-manager protocol (`limen_window_effects_v1`, `limen_window_shader_v1`), so a limen without it and this metator, or the reverse, still work together (an older limen gets the opacity alone). Settings: an Effects section on the Windows page (opacity and dim without the focus, blur, rounded corners, shadows and their size, full-screen windows, the window shader from a list of WGSL files), and the rule editor has a window's own. Manual: recipe 21; limen's `docs/window-effects.md`. Tried in the project's tests on a software renderer; not yet looked at on a real graphics card.
- **Glass that moves in steps, of more shapes, and in the shape of a path** (limen-protocols, limen, scaena, victi-session): `limen_materials_v1` version 6. A glass shader may be **paced** (`const MATERIAL_FPS: f32 = N;`, 1 to 30, with the `paced` flag): its time moves in steps of 1/N s and limen draws it at most N times a second while it is shown, and never while it is off the screens, covered, its monitor is off or the screen is locked; `material_time()` gives the time to a shader's own outline too. A region has 256 parameters instead of 128, so a glass body of up to about 120 shapes, or of paths (a digit drawn as one stroke), is one glass drawn by limen (scaena: a box or an ellipse takes one of 122 slots, a path one and one for every four of its points); a shader with its own outline that limen switches off draws nothing in its box any more (the program falls back to its own glass). Vitreus: the Frame layout's slow ripple is now in the bar's glass (20 steps a second, only while the bar's wave runs: nothing at rest), the visualiser's bodies (68 and 108 shapes) and the desktop clock's glass digits are limen's glass. An older scaena (version 5) on this limen, and this scaena on an older limen, keep working as before: a paced glass stands still there. A change to such a glass that changes nothing scaena paints itself (a material's parameter alone) now takes effect at once; it waited for something else on the surface to move. The VictiDE shell itself is unchanged.
- **Looks** (victi-shell, victi-config, victi-settings, victi-session): whole setups of the desktop, chosen in Settings, Appearance, **Look** (cards with a preview, author and kind; Apply, Revert to previous, details, Install from file…, Remove, Export my look…) or with `victi-shell msg look list|apply ID|revert|status`; `[look] id` in victi.toml. Three come with VictiDE: **VictiDE** (`victi`, its own look), **Victi Classic** (`victi-classic`: the bar as one strip of glass along the edge, squarer pieces, denser glass, quicker motion) and **Planum** (below). A look is checked whole before anything changes (every scene with scaena, its shaders, the VictiDE version it needs), applied live (the shell's scenes from a restyled copy, metator's frame colours, limen's animation keys only where you set none), and turned back by itself, with a notification saying why, if a part does not come up within 20 s or keeps stopping in its first minute. Your own settings lie over the look and survive changing it. A *style* holds no logic and installs without a question; *parts* and *shell* looks list exactly what they ask (services, programs, the network: as declared and as found in their scenes and logic) before they are installed and before they are first applied, and an update asking more asks again. The lock, the login screen, the polkit and network dialogs and the portal's pickers are never replaced by a look. The lock wears the look's colours (a restyled copy of its own scene; its own if that fails). docs/looks.md has the format, docs/writing-a-look.md how to make one.
- **Planum** (victi-shell, victi-config, victi-settings, victi-session): a third look that comes with VictiDE (`victi-planum`), a classic desktop of its own. One panel runs along the bottom of every screen, flush with the edge, and holds an application menu, a pager, the programs' icons, the tray, the indicators and a two-line clock. Neutral greys, a sky-blue highlight (your accent replaces it), flat highlight fills, nearly square corners, and a calm wallpaper of its own, painted by a shader.
  - Task manager: icons only (titles as an option), grouped by program, a line under running ones, the focused one lit. A click minimises or restores, a middle click closes, the wheel cycles, and a right click opens a menu (keep on the panel, move to a workspace or to a new one, close).
  - The pager shows the screen's workspaces as metator makes them, with the empty one at the end (one workspace in use: two cells), follows every change at once, and switches with a click or the wheel. Only its switch hides it.
  - Popups, one frame with a header (title, configure): volume per device and per program, networks, Bluetooth, battery and power mode, keyboard, updates. The tray's and indicators' icons come from the icon theme. The calendar opens from the clock, with an agenda pane.
  - The application menu: search first (applications, then Settings pages), favourites, categories, Sleep, Restart and Shut down with Lock and Log out behind a button. Programs start on the screen the menu was opened on.
  - A right click on the desktop opens a menu with the wallpaper, the displays and Settings.
  - Options: titles on task buttons, the pager, a floating panel (it settles against the edge while a window reaches it), a see-through panel.
  - Window frames in its colours: the title bar in the window colour, neutral hairlines in place of the accent. Notifications, their centre and the on-screen display are solid in the window colour.

  Notifications, the switcher, the overview, the lock and the dialogs stay VictiDE's, in Planum's colours. It suggests its highlight as the accent, the system's interface font, stacking windows, notifications at the bottom right and no dock, and applies none of them by itself. It runs logic of its own, so it asks before it is applied. docs/look-planum.md.
- **Plugins** (victi-config, victi-shell, victi-session, victi-settings, metator): small additions that work under every look, many at once, in three kinds: **shell additions** (an indicator in the bar with a tooltip and a menu, an applet popup hung from it, a desktop widget of type `plugin:ID`, results in the launcher), **automations** and **window layouts** (metator's scripting). A plugin is Luau and data: it says *what* to show with a kit of blocks (headings, text, stats, rows, switches, sliders, buttons, lists, progress, a canvas of series and shapes in the look's roles), and the look draws it, so a plugin never names a colour, a font or a size (`victi-plugin verify` refuses one). Each shell plugin runs in a sandboxed host process of its own (`victi-shell plugin-host`), with a time limit per call, a memory cap, a watchdog and restarts with back-off; nothing runs for a plugin that is off, and an idle plugin wakes nothing. **Permissions** are declared, shown before installing and turning on, and approved for exactly those files (their hash); an update that asks for more asks again, and an upgrade of VictiDE keeps every approval. The network goes only to listed hosts through the host, programs only by exact name, files only in the plugin's own folder and a small store; the clipboard history is a permission of its own said in capitals. **`victi-plugin`**: `pack`, `verify`, `check`, `install FILE|URL`, `get`, `list`, `info`, `enable`, `disable`, `approve`, `remove`; `.victiplugin` files (MIME type `application/x-victi-plugin`) open Settings' install dialog. No store and no update checks. Settings has a **Plugins** page (turning on with the consent dialog, details, options, remove, install from a file or an address); `victi-shell msg plugin list|status|enable|disable|restart|search|show|watch`. Under a look with a shell of its own (Vitreus) plugin indicators are status-notifier items with their menus. Six plugins come with VictiDE, all off: Weather, System monitor, Calculator, Clipboard history, Centred master (a layout) and Monitor rules (an automation). docs/plugins.md has the format and the API, docs/writing-a-plugin.md how to make one.
- **A look's own switches** (victi-config, victi-shell, victi-settings): `[options.NAME]` in a look's manifest (`label`, `help`, `default`) shows as switches on Settings' Appearance page while that look is in use, and through `victi-shell msg settings` (`look_option:NAME`). The values are kept in victi.toml under `[look.options.ID]` and told to the look's scenes as `fact opt.NAME`. A look's panel can show task buttons: a bar part that declares `text wm.windows` gets its output's windows. Its requests can focus, minimise, close or move a window by id, keep a program on the panel, open any Settings page and run the session's actions. Window frames can show the program's icon (`frame_app_icon`, a token a look sets).
- **`victi-look`** (victi-session): `.victilook` packages (zstd-compressed tar, `files.sha256`, an optional minisign signature; files and folders only, no links, no programs but a shell look's `bin/`, no install scripts, size caps): `pack`, `verify`, `check`, `install [--system]`, `list`, `info`, `remove`, `approve`, `export`. A double click on a `.victilook` (MIME type `application/x-victi-look`) opens Settings' install dialog (`victi-settings --install-look FILE`). Nothing contacts the network.
- **Bars and taskbars of other projects** (limen, limen-protocols, metator, scaena): limen serves `ext-workspace-v1` (the workspaces, fed by metator: one group per monitor, names and order as metator counts them, the shown and urgent ones marked, the empty one at the end of dynamic workspaces hidden until shown; a click shows a workspace, `assign` moves one to another monitor) and `wlr-foreign-toplevel-management` (every window with its title, app id, monitors, parent, and maximized, minimized, focused and fullscreen; a taskbar's activate, minimize, maximize, fullscreen and close run what metator's keys run), beside `ext-foreign-toplevel-list`, which lists the same windows. Sandboxed programs see neither. waybar's `ext/workspaces` and `wlr/taskbar`, `lswt`, `wlrctl` and scaena's `workspaces` and `window` services work on VictiDE (tried with limen's test clients and scaena; waybar, lswt and wlrctl were not on the test machine). The window-manager protocol grew within its sixth revision behind capability bits (`workspaces`, `toplevel_management`, `output_details`), so limen and metator of 0.2.4 still work together, and the new ones together.
- **The pointer anywhere, for trusted programs** (limen, limen-protocols, scaena): `limen_pointer_position_v1` tells a program that asks where the pointer is on the whole desktop, at most once a frame and only while it moves; scaena's `cursor.x` and `cursor.y` use it (a wallpaper that follows the pointer, a cursor trail on a surface that takes no input). Nothing is sent, and nothing wakes, while no program asks. Sandboxed programs never see it, and nothing is said while the screen is locked.
- **Fixed workspaces** (metator, victi-config, victi-settings): `[fixed_workspaces] count = N` gives the desktop exactly N workspaces, numbered across all monitors as Hyprland numbers them (each on one monitor, empty ones kept, `focus-workspace N` showing N wherever it is). 0, the default, keeps dynamic workspaces. Settings: Windows, Workspaces. Restarts keep each window on its numbered workspace.
- metator: `move-window-to-workspace N|NAME|id:K --window ID [--follow]` moves any window by its id, following it or not; `set-struts NAME OUTPUT L T R B` keeps room at the screen's edges while the asking connection stays open, and `[layout.struts]` does so from the file; `set-palette` and victi.toml's `[theme.palette]` (surface, text, border_active, border_inactive, accent, accent2, urgent) colour the window frames, the scheme's colours where one is not set; the state says each monitor's `scale`, `transform`, current `mode` and `modes`, and `fixed_workspaces`.
- **Three window modes** (metator, victi-config, victi-shell, victi-settings): scrolling is a mode of its own, beside tiling and stacking. **Scrolling** (the default) is the columns with everything they have (widths, presets, tabbed columns, centring, the three-finger strip); **tiling** is master-stack, monocle, grid, spiral, dwindle and scripted layouts; **stacking** is free windows. Super+Space and the bar's mode button go scrolling → tiling → stacking → scrolling; `set-mode scrolling|tiling|stacking` goes to one (a binding, a hot corner, `metator msg action set-mode tiling`). `next-layout` / `previous-layout` (Super+Shift+Space, Super+Ctrl+Space) act in tiling mode only, so no key turns a scrolling workspace into tiles any more; `set-layout NAME` switches to tiling with that layout, `set-layout columns` to scrolling. Each workspace keeps its tiling layout through scrolling, and its columns (widths, tabs, which windows share one) through tiling while its windows are the same. A changed `mode` in metator.toml switches at once. The socket's `mode` says `"scrolling"` where it said `"tiling"` with the layout `"columns"`; metator's docs/ipc.md.
- Existing metator.toml files mean what they meant: `mode = "tiling"` with `[layout] default = "columns"` or no default (every default file so far) is scrolling, `"columns"` in `[layout] cycle` is left out, with a note in the log and in `victi-config check`; the new defaults say `mode = "scrolling"`, `[layout] default = "master-stack"` and a cycle of the five tiling layouts. See UPGRADE-next.md. A restarted metator reads an older one's tags and state file the same way.
- The bar's mode button has a glyph for each mode (columns with one more on the right, a master beside a stack, windows over each other) and says the mode in words on hover and to screen readers. The dock's "Minimize All Windows" stays a stacking-only row.
- Settings, Windows: one control at the top, **Window arrangement**, with the three modes as pictures and a line on each, the keys that switch them (from the bindings in effect), then each mode's options, the one in use first (scrolling: a new column's width as 1/3, 1/2, 2/3 or full, or a width of one's own, gaps, centring in plain words, the widths to cycle through; tiling: the layout for new workspaces and the cycle, without columns; stacking: snapping and magnetic edges), the others below saying they are not in use. Choosing a mode writes `mode`, and `[layout] default` where the file would otherwise be read another way; the page opened on an older file shows what it means. The hot corners' list says "Next arrangement".
- **The network and Bluetooth dialog runs by itself** (victi-shell): the shell keeps it as it keeps the polkit dialog (in its private host, started again when it fails, on the monitor the pointer is on, hidden while the screen is locked), so joining a new secured Wi-Fi network asks for its password instead of failing with "no password was given". It leaves its roles to nm-applet and blueman-applet while they run. `[network] agent` and `[bluetooth] agent` in shell.toml (on by default); Settings has their switches on the Network and Bluetooth pages. `victi-shell msg status` says where each stands.
- **The bar's status island drops sheets** (victi-shell): the network's (Wi-Fi's switch, the networks in range, scanned for only while it is open, joining one in a click, airplane mode, Network settings…), Bluetooth's from a new Bluetooth module shown where there is an adapter (the paired devices with their batteries, connect and disconnect, Bluetooth settings…), and the battery's power sheet (the battery, the power mode, Power settings…).
- **Power modes** (scaena, victi-shell, victi-settings): power-profiles-daemon's profiles (power saver, balanced, performance) as three tiles in the bar's power sheet and a Power section on Settings' Lock & power page, with why performance is held back and which program holds a mode; on a machine without a battery the battery module shows the mode's glyph. Nothing is shown without the daemon. scaena has a `power` service for it.
- **Pending updates** (victi-shell, victi-config, victi-settings): `[updates] check = true` counts them with pacman-contrib's `checkupdates` every 6 hours (`interval`), never on a metered connection or a battery under 20 %, never as root: an arrow and the number in the bar, a sheet listing them, **Update…** opening the default terminal with `sudo pacman -Syu` (`action`), **Later** until the list changes, and one notification when updates come after none. Off by default, because checkupdates asks the mirrors; Settings says so (Bar & notifications, Updates). No updater: updating a running desktop from a button is not safe.
- **The night light** (victi-shell): a warmer screen at night on every monitor (also one plugged in later), through the compositor's gamma ramps. `[night_light]` in shell.toml: off by default; 4000 K from 21:00 to 07:00 on the local clock with 20-minute fades, or always (`schedule = "manual"`). The bar's `night_light` switch (a crescent, filled while it is on; shown only on monitors that take ramps) and `victi-shell msg night-light on|off|toggle|status` change it for the moment, until the next scheduled change. Screenshots and screen sharing are not tinted. No sunset or location schedule. Not yet tried on a real monitor, only on headless limen's test path (manual, chapter 4, "The night light").
- victi-config: the `[night_light]` table (`enabled`, `temperature` 2500 to 6500 K, `schedule`, `from`, `to`, `transition`) and the `night_light` bar module, which the default bar has on its right side. Files without them load as before.
- victi-settings: a Night light section on the Displays page (on, the temperature on a slider, between two times or always, the times, the fade), and the `night_light` module among the bar's.
- **Hot corners** (metator, limen, limen-protocols, victi-config, victi-settings): the pointer resting in a corner of a monitor runs any action a key binding can run. `[hot_corners]` in metator.toml, none set by default (`[[hot_corners.corner]]` with `corner`, `action`, its own `delay`, `on_output`, `in_fullscreen`, `inner`; `size` 3 px and `delay` 200 ms for all). A corner runs once each time the pointer comes into it, never while a button is held or a window is moved, at the lock screen, while a menu or the launcher holds the pointer or a game has locked it; a corner where another monitor continues does nothing unless `inner`. limen tells the window manager when the pointer enters and leaves regions it declares (window management's pointer regions, behind a capability). Settings: a Hot corners section on the Windows page.
- **Window animations through your own shaders** (limen, victi-config, victi-settings): `[motion.shaders]` in limen.toml draws opening, closing and resizing windows with WGSL of your own (a file or the text), with `open_duration`, `close_duration` and curves; each is optional, all are off with reduced motion; the interface is limen's `docs/animation-shaders.md`. Settings: the Appearance page lists them, a file per animation and what the compositor said of it.
- **Desktop widgets** (victi-shell, victi-config, victi-settings): widgets on the desktop of each monitor (clocks, the calendar, a note, the machine's figures, disks and processes, the network and its speed, media and a visualizer, the weather and more), placed and sized in an edit mode, kept in `[[widgets.item]]` of shell.toml; `[widgets]` is on with no widgets until one is added; `victi-shell msg widgets`. The weather asks Open-Meteo only once turned on with a typed place. Settings has a Widgets page.
- **The shell's own polkit dialog** (victi-shell, victi-config, victi-settings): the password dialog for a program that wants to act as another user (mounting a disk, `pkexec`, a system setting), in the shell's glass. `[polkit] agent` in shell.toml, **on by default**; it steps aside while another agent (polkit-gnome, polkit-kde-agent) holds the session and takes over when that one goes. Settings: "Ask for passwords" on Lock & power.
- **Default applications** (victi-config, victi-shell, victi-settings, metator): a Default apps page in Settings chooses the program for links, mail, folders, text, documents, archives, pictures, films, music and the terminal, written to `mimeapps.list` and `xdg-terminals.list` as the standards say. `victi-shell terminal` opens the default terminal and Super+Return runs it by default; `[launcher] terminal` is empty unless set; a screenshot's Open uses the default image viewer.
- **The login screen** (victi-shell, victi-config, victi-settings): the last person to log in is chosen without asking (from `wtmp` when nothing is remembered, an Other users button for the rest); the wallpaper of the person's desktop is the backdrop of the login screen and of the lock (`[wallpaper] login_screen`, on by default: the session publishes a smaller copy of the picture, or the name of one VictiDE ships, or the colour, where the login screen can read it); `--plain-backdrop` and `--no-glass` for a card that faults. Settings: a switch beside the wallpaper.
- **GNOME Keyring at login** (victi-session): the launcher runs `gnome-keyring-daemon --start --components=secrets` before the parts, so the Secret Service is there from the start (`--keyring gnome|kwallet|none`, `--keyring-components`). The greetd kit (`packaging/greetd`) adds the keyring's PAM lines to greetd's file (`prepare.sh --keyring`, tested by `test-keyring.sh`), keeps the published wallpapers' directory and the trial's memory, and has the next run's checklist.
- **Finding files from the launcher** (victi-shell, victi-config, victi-settings): typing in the launcher also finds files by name, below the applications: a glyph of the kind, the name with the match lit, its folder, when it changed. Enter opens a file in its type's default application (never runs it) and its window comes to the front, Ctrl+Enter shows it in the file manager, Ctrl+C copies its path; `/…` and `~/…` complete a path (Tab). The shell keeps its own index of the names in your folders (Desktop, Documents, Downloads, Music, Pictures, Videos, the home folder two levels down, and folders you add), in memory and in `~/.cache/victi-shell/files.idx` (yours alone, nothing leaves the computer), follows changes with inotify and does nothing at rest; hidden files, build and cache folders and folders with a `.noindex` are left out. `[launcher.files]` in shell.toml (on by default), `victi-shell msg files status|rebuild`; Settings, Bar & notifications: Files in the launcher and File index (folders added and removed, what is left out, the index's state, Rebuild). Measured with a million files: a 1.3 s walk, 57 bytes a file in memory, 5–15 ms for three letters.
- **The full-screen player** (victi-shell, victi-config, victi-settings): what plays now over its own cover blurred, on the monitor the pointer is on: the cover, the title, artist and album, the progress as a wave in the cover's colour, shuffle, previous, play or pause, next, loop, the player's volume, a spectrum of what plays along the bottom, and synced lyrics. Super+Alt+M, the media key (`XF86AudioMedia`) and `victi-shell msg player [toggle|open|close]` open it; Escape closes it, and it closes itself when nothing has played for 4 s. The bar shows a now-playing element before the clock while something plays (its title scrolling, play and pause on a click, the player on a right click). `[player]` in shell.toml (`enabled`, `lyrics`, `spectrum`, `bands`); lyrics are **off by default**: with them on, the artist, title, album and length of what plays are sent to lrclib.net and its answers kept in `~/.cache/victi-shell/lyrics`. Settings: a Player section on the Bar page, the player's keys in Shortcuts.
- The bar: a tray menu taller than the room under the bar scrolls (the wheel, the touchpad, the keys) and is told whole to screen readers.
- scaena: a field hands Enter with Ctrl, Alt or Super to a rule of the scene's that holds for it (it submits otherwise), and Ctrl+C with nothing selected to the scene; `sys.ask("apps.token")` gives an activation token for a program another one starts for the scene.
- **scaena**, the scenes' language and services: colours with alpha everywhere a colour goes (`#rrggbbaa`, `rgb(…, 50%)`), colour maths (hue, saturation, lightness; a colour turned, lightened or faded; its parts as numbers), each corner of a box its own radius, frost past 100 %, tabular figures and tracking, a mask faded at both ends, paths of several strokes; `dim:` and `vivid:` become the backdrop's tone on limen (materials version 3) and shapes that melt are one piece of glass (version 4), with fallbacks for older compositors; `scroll.*` as the compositor reports it (fingers, wheel, high-resolution wheel) and lists that follow the fingers and glide; `audio.spectrum`; media with the cover's colour, shuffle, loop and the player's volume (covers fetched over http(s)); `system`, `system.disks` and `system.processes`, read only while a scene that listens shows something; a secret field's text is hidden from `get`, `wait` and copy, cut and carrying out; the language version is read as two numbers (0.10 after 0.9).
- **Packages for the Arch User Repository** (packaging): `victi` (built from the release tags of the nine repositories), `victi-git` (the tips of `main`) and `victi-bin` (the release's prebuilt packages), each the same split packages; `yay -S victi` pulls every part. The meta package `victi` replaces `victide`. Each package carries the notices of every crate its programs compile in, scaena's BSD and limen-protocols' MIT notices included where they are compiled into the GPL programs.
- **Faces for the lock and the login screen** (victi-lock, victi-greeter, victi-config, victi-session): a style look may bring a `[face] lock` and a `[face] greeter`, a scene shown under the program's own password field or login card: the clock, the date, the person, the battery, the messages, the layout, the wallpaper's treatment, and where the field goes. The field, what is typed (never told to the face), the PAM or greetd conversation, the failures and waits, the decision to unlock and every button stay the program's own; the face takes no key and no pointer. A face is checked when the look is installed and again when it is loaded (no logic, no service, no input, no file but its pictures and the shell's `lib/`, shaders through a subset, size limits), compiled first in a process of its own, and taken away at once, with a line in the log, when it is slow or stops: the lock's own face is always underneath. The lock loads it when the look is applied, so locking is as quick as before. The login screen shows a face only when an administrator chose a system look's (`victi-look install FILE --system`, then `victi-greeter-session set-face ID`; `set-face none` to undo). Victi Classic has both faces. docs/writing-a-look.md, §5, has the contract and an example.
- **Victi Classic and VictiDE have preview pictures** (dark and light), made under software Vulkan by victi-shell's `tests/e2e/render-previews`.
- **The portal's dialogs wear the look** (victi-portal): the screen cast's and screenshot's source picker, the area and colour picker and the Access dialog take the look's tokens, colours and glass, as the polkit dialog does. The file chooser stays xdg-desktop-portal-gtk's.
- **Vitreus, a shell look** (victi-session, victi-shell, victi-config, victi-settings): the Vitreus shell written for upstream pleamar, packaged by `looks/vitreus/build.sh` as a `.victilook` (`victi-look install`, then Settings, Appearance, Look, or `victi-shell msg look apply vitreus`). It runs from a copy of its own under scaena's pleamar compatibility mode, with `hyprctl` answered by `victi-hypr`, a token for its orders, a 20 s trial turned back on a crash, and VictiDE's lock, polkit dialog and portal kept; its entry is fitted to the outputs before it starts (`[shell] fit_screens`), and the programs it uses but does not need (`[shell.optional]`) are listed with what stops working without each by `victi-look info` and the install dialog, never installed (docs/look-vitreus.md).
- **scaena follows pleamar to 0.8.0-exp.63, language 0.14** (scaena): the levels up to upstream's 0.15 (what 0.15 adds that scaena refuses is refused where it is written, with why), a surface drawn bigger with its letters (`zoom:`), a digit as a key, `hints` as a word of its own, lists with identity and a list's window worked out by its layout, images and windows drawn smaller than they are averaged under each screen pixel; `scaena --version` says `pleamar-compatible 0.8.0-exp.63 · language 0.15 + victi 3`, `pleamar --version` in compatibility mode `pleamar 0.8.0-exp.63 · language 0.14`.
- **App windows from scenes** (scaena): a scene's window opens popups and draws its own frame, acknowledges a configure with its first frame painted at the size it gives, and moves as one with rich text in it.
- **Materials version 5** (limen-protocols, limen, scaena): a scene's glass drawn by a shader of its own on limen (`limen_materials_v1` version 5: its own outline, 128 parameters, nothing run outside the outline, an unchanged frame kept), sandboxed clients refused, a frame-time watchdog and the first device loss forgiven; `[render] material_shaders` in limen.toml forbids clients' shaders. pleamar's own glass for dispersion, a dome and a pointer's shine, and bodies of any shape as one outline.


### Changed and fixed

- **Less video memory** (limen, scaena, victi-shell, metator): limen's allocator takes blocks of 16 and 32 MiB instead of 128 and 256; an output powered off lets go of its working image, glass ladder and layers at once, one without glass for 120 frames of its ladder, and every output trims them when the card refuses an allocation or on `memory trim`; scene hosts keep only the frame on screen of a surface at rest, open no card ahead and let an idle host's card go; `gpu-memory` on the debug socket (and metator's) reports what is held. The shell's scenes on lavapipe: 448 MiB held at rest before, 268 after (170 trimmed), with a bound tested in limen's `tests/perf/vram.rs`.
- **The login screen and the lock no longer hang** (scaena): a new shared atlas is cleared on the card before another thread can write into it (wgpu's `write_texture` and `submit` took two locks in opposite orders: victi-greeter's render and the workshop waited for each other for good), and a layer surface goes after the last frame on its way (a frame committed after its monitor's surface was destroyed ended the host).
- **`victi-session --version --all` and Settings' About page count only this session** (every repository's `victi_version.rs`): the running builds are those of processes whose `VICTI_SESSION_PID` is this session's launcher (the launcher exports it to systemd and D-Bus too), so a second session, the greeter's or a test's, no longer adds its parts or asks for a restart.
- **A shell.toml of version 1 is read as it was meant** (victi-config, victi-shell, victi-settings): `[bar] height` was the whole bar's there and is the islands' now; a file that says `version = 1` (or none) gets its old height less the 8 px either side (40 → 30), the dock's 48 → 44 and 1.6 → 1.4, and `victi-config check` and the shell's log say so; Settings writes `version = 2` with the converted values when it next changes one of them (UPGRADE-next.md).
- **A Vitreus applied by hand shows its bar at once and keeps it** (victi-shell, victi-session): its entry started for one monitor on two, and its own logic ended it, the satellites with it, a few seconds after it came up to start it again for two: an empty desktop for seconds, and status 0 exits that looked like a crash. The supervisor now writes the outputs into its run copy first; e2e `--look-vitreus` runs from an installed tree too (`VICTI_E2E_PREFIX`).
- **A window gets its geometry whatever its client commits late** (metator, scaena): a window brought back from maximized, full screen or a snap zone keeps the geometry metator gave it; a client acks a configure with the frame that answers it (scaena's windows do it with their first frame painted at the new size).
- **The glass ladder's finest levels go by time too** (limen): read once (the lock face's glass), they stayed while the output drew a frame a minute, for hours (208 MiB of output images at rest instead of 123); they now go at the first frame 10 s after the last that read them, as well as 600 frames after.
- **Quieter logs** (limen, victi-shell): a material or window shader the GPU's time budget switches off (lavapipe under load) is a warning, not an error; calloop's "Received an event for non-existent source" is no longer logged; the supervisor says a part is restarting after its wait, so a session's end no longer logs a restart.
- **The network service reads each access point in one call** (scaena): on each burst of NetworkManager's signals and every 20 s it read six properties of every access point in range one by one.
- **The player's lyrics clip without a compiler note** (victi-shell): the clip and the lines it holds are a group of their own.

- **Update… stays open on what pacman said** (victi-shell, victi-config): the terminal it opens says how the update ended (its exit status) and stays open until a key is pressed, whichever terminal is the default (`victi-shell hold`, the new default `action`: `victi-shell terminal -- victi-shell hold -- sudo pacman -Syu`). A shell.toml that names its own `action` keeps it.
- **A wallpaper picture that could not be read is tried again sooner** (scaena): after 5 s, then 10 s, 20 s, and every 60 s from then on, and at once when the file changes (it was a fixed minute).
- **One version for VictiDE** (every repository): every crate is at VictiDE's version (`0.3.0-dev` until 0.3.0; they all said 0.1.0, and scaena pleamar's 0.8.0-exp.63), kept in victi-session's `VERSION` and written everywhere by `dev/set-version`, whose `--check` is part of `just check` and of the package's `check()`. Every program's `--version` says `NAME 0.3.0 (VictiDE 0.3.0, REVISION)`, REVISION the commit it was built from (`victi-portal`, `victi-config`, `victi-session`, `victi-hypr` and `victi-greeter-session` answer `--version` for the first time). `scaena --version` adds the pleamar release it is compatible with and its language (`· pleamar-compatible 0.8.0-exp.63 · language 0.15 + victi 3`: the pleamar release whose language it reads whole, the newest level whose headers it reads, its own level); `pleamar --version` in compatibility mode is unchanged. `victi-session --version --all` lists every part's installed build and the builds running, and says to restart the session when a running part is older than the installed one; Settings' About page says the same. Protocol and file-format numbers are unchanged and move on their own (manual, chapter 9, "Versions").
- **The meta package is `victi`** (Arch): it was `victide`, which it replaces on upgrade. Its record of the revisions is `/usr/share/doc/victi/REVISIONS` (the old path is a link to it).
- **Tertiary text reads on the clear glass** (victi-shell): the theme's tertiary text colour (`fg_3`) read 2.35:1 on the light launcher over a black window; it and the secondary (`fg_2`) are a step stronger, so each reads at 4.5:1 or better on every glass it is written on, in both schemes, over black and white windows (the tertiary is no longer written on the bar's islands; the login screen's card takes limen's dim or lift; the widgets' plate is dimmed as much as the launcher). The out-of-month days of the calendar are no longer faded further.
- **limen at rest** wakes a couple of times in ten seconds instead of about forty: the timer that enables a listener again after a failed `accept` is armed only while one is paused.
- No part of the shell draws scaena's frame-time graph (the strip at the bottom of the network dialog's first pictures came from a test that started it without `--no-hud`).
- Settings shows the Passwords section (the polkit dialog's switch) on Lock & power; it was only found by searching.

- **The look** (victi-shell, victi-config, victi-settings): the shell takes over the glass of an earlier design. The bar is floating islands; what is on is lit glass (lighter, frostier, the accent's light under it); icons are Phosphor Light (MIT); the on-screen display is a pill under the bar; notifications, the session menu and the launcher are restyled; the dock shows one mark under a running program and defaults to 44 px icons at 1.4 magnification.
- **The look, second step** (victi-shell): the bar's calendar, tray menus and tooltip, and the on-screen display, flow out of their island as one piece of glass with it (limen's region groups), on one bar surface as tall as the monitor that lets the pointer through everywhere but its islands and an open sheet; a click elsewhere or `Escape` closes a sheet, one at a time. Where the bar cannot be seen (a full-screen window) or the compositor is not limen, the display is the pill and sheets are their own pieces. The glass blurs at that design's strengths; in the dark scheme the notification cards, the centre, the display's pill, the session menu and the dock are lighter glass over limen's dim, and the launcher nearly clear with lifted colours. Every number has tabular figures. The lock screen and the login screen take an open layout: no card, a large clock cut out of glass that bends the blurred wallpaper, the date, the avatar in a ring of lit glass (`~/.face` on the lock), the glass field lit as it fills, a short shake on a wrong password, over the blurred wallpaper.
- **`[bar] height` now means the height of the bar's islands** (default 30, was the whole bar's, 40). The bar keeps that and 8 px either side (46 px at 30). A shell.toml that sets `height = 40` now gets 40 px islands and a 56 px bar: set 30, or remove the line ([UPGRADE-next.md](UPGRADE-next.md)). Settings calls it "Island height".
- **The dock**: the app ids of one desktop entry are one item, so a program whose windows say two app ids (its desktop id and its `StartupWMClass`, an X11 class beside a Wayland id, the same id in another case) is one item, running and kept, its presses going round the windows of both. Options in its menu has a solid submenu arrow pointing the way the submenu opens; where it opens to the left, Left enters it and Right leaves it.
- victi-settings: on the Dock section, a kept program is dragged with the pointer to another place in the list, the others making room; `[dock] pinned` is written once, on the drop.
- The screenshot tool's window picker stacks the windows as metator does (fullscreen ones below or above the others as focus says).
- The wheel and the touchpad: in the launcher and the clipboard history the choice moves a row a notch, a high-resolution wheel's small steps added up into notches (not a row each); the notification centre scrolls about a row a notch.
- metator, victi-portal, victi-settings: a modifier (Shift, Super …) held as the keyboard leaves a scene's surface is no longer taken as still held when the keyboard comes back (`wl_keyboard.leave` is passed to scaena's host).
- **The look, continued** (victi-shell): on the dark scheme the bar's islands and the hanging sheets take limen's dim over a bright window (the old tints where there are no materials); lit glass is tinted so words on it read over a white window; the bar no longer paints at rest (it painted 65 times a second once its islands' springs had settled). The light scheme is as clear as the dark (the islands and the dock 22 %, sheets, cards, the centre and the display's pill 62 %, the launcher 30 %, the session menu's scrim 70 %) over limen's lift, which keeps dark words readable over a black window.
- limen: the materials protocol's version 3 (the backdrop's saturation and vibrance, a luminance ceiling and floor) and version 4 (groups of regions drawn as one piece of glass, melted by a smooth union).
- limen: X11 popups far from their parent (override-redirect toasts, through xwayland-satellite) are placed where they asked; metator shows X11 windows that place themselves (notifications, override-redirect windows, Steam's toasts) where they ask on either output, never tiled, framed, focused or listed.
- limen: a window manager the launcher started is told apart from a stuck one by the process at the other end of its socket (it used to be the launcher's CPU time, so a busy metator was cut 10 s into an update); an update still open halfway to the timeout is warned about with what it did.
- limen's memory in long use: outputs forget the destroyed surfaces that entered them, the shm upload scratch is given back once uploads stay small, an output's cursor-plane state goes with the output, a nested popup grab with its parent's serial keeps the keyboard, a scan-out buffer refused for memory is tried again; a still desktop after mixed use is as idle as a fresh one (a test).
- metator: eight decisions on window behaviour (2026-12-01): a minimized tiled window comes back next to the active one; a press on a maximized or snapped window leaves it so and a cancelled drag gives the state back; a window being moved goes along to a workspace shown meanwhile; a restart applies no rules to the windows it takes over; windows on all workspaces go back to their output when it comes back; `focus-workspace N` twice lands where it landed once; no tile below 32 px, narrow columns scroll; a named workspace without an output goes to the first output without one.
- metator: centring the visible columns no longer moves the view again and again (a fixed point of following the active column); an update start another thread read is handled at once (it could wait for the next event); restyles of the frames are spread over a few frames, never waiting for the scenes one after another inside an update; the watchdog watches the whole main loop.
- The screenshot tool's `screenshot output` (Shift+Print) takes the monitor the pointer is on, where the launcher opens, not the one with the focus.
- A touchpad's fingers move the choice in the launcher and the clipboard history, and the portal's picker grid, a row for every row they travel; the notification centre glides.
- scaena: the shared workshop no longer works the queued jobs of a scene instance that is gone; a stopping scene drops its open popups newest first, so a nested submenu goes before its menu.
- victi-settings: Default apps, Widgets, Hot corners (Windows page) and animation shaders (Appearance) as above; switches for the polkit agent and for the wallpaper on the login and lock screens; the bar's height is "Island height".
- The manual (victi-session): hot corners, desktop widgets, default applications, window animation shaders, the keyring, Shift+Print; the generated key and settings tables are stamped with the sources they were made from. The soak tool has new classes (night light, scale and tiling, dock restarts, clipped outputs, shell rewrites).
- **A new window never shows without its frame** (metator, limen): metator keeps a new window's node hidden from its first update until its frame's first picture is drawn (I-T4; a frame that never comes is waited for 10 s, then the window shows without it), and limen holds a window's first picture until the update that reports it has finished (within four hold times), so the window and its frame appear together; a window met after the first update is new even when it already has a picture. A node hidden before its first picture shows at its size instead of growing from nothing.
- metator: the window menu opens where the right click that asked for it was, wherever the pointer went before the frame's scene asked (I-U4).
- Sockets in long runtime directories (limen, metator, scaena, victi-shell, the lock, victi-settings, the launcher): every control and debug socket is bound and reached past the 108 bytes a socket address holds (one shared `sockpath.rs`, kept the same in every part by `just check`); a Wayland socket path that is too long is said with the path and the limit.
- The launcher (victi-session): ending a locked session no longer depends on whether limen's exit or the lock's is seen first.
- scaena: a menu and its submenu moved while open (the monitor rescaled or moved, the dock's menu as it grows) are moved where they are (`xdg_popup.reposition`) and keep their grab, so the keyboard stays theirs and two Escapes close them; the scene host forgets the compiled scenes no slot runs any more, so each new setting of the bar or the dock no longer keeps some 12 MB for good; the shell's supervisor bounds malloc's arenas as the scene host does, and its blocking pool's idle threads end (zbus's connecting thread woke twice a second for good).
- scaena: services for the new sheets and dialogs: `network` (NetworkManager's devices, saved connections, VPNs, airplane mode, scans while shown), `bluetooth` (followed while bluetoothd is away; pairing, trust, discovery while shown), `netagent` (NetworkManager's secret agent and BlueZ's default agent, secrets the agent owns kept in the keyring), `power` (power-profiles-daemon); `materials.version`, a fact saying whether the compositor draws the glass and at which version; `lift:` beside `dim:`, the floor of limen's luminance range (dark words over a black window); glass in the shape of letters (a text inside a body is one of its shapes: the lock's and the login screen's clock); `say:PREFIX*` permissions for the scenes whose names start so (a bar per monitor). A container is described as inside another only when the other is bigger (a menu and its scrolling list were told as each other's).
- The shell: shell.toml and victi.toml changed at the same moment (Settings writing both, or a script) no longer leave the bar, the dock, the display or the widgets with the settings from before one of the changes (the dock kept its old magnification until the next edit).
- scaena: a wheel's notch right after the fingers were lifted from the touchpad is no longer counted into the movement they ended (the launcher's and the clipboard history's choice lost the first quarter of a high-resolution wheel's notch).
- scaena: two races that could end a scene host's Wayland connection with a clipboard offer's id (and so restart the shell's scenes in that host) are fixed: the vendored smithay-client-toolkit destroys each offer with a read of the connection held, and a stopping scene's data device is kept until the compositor has read its release.
- Looks: an update of VictiDE no longer takes back the approval of a look whose files did not change (0.3.0-rc.4 read a look's commands otherwise, so Vitreus was refused after the upgrade as "not approved as it is now"); an approval is of the look's files, and only a change of them asks again. A look that needs a newer VictiDE package says so in those words (victi-config, victi-shell).
- Settings, Shortcuts: adding a shortcut marks only it as changed (a default that does the same thing as another kept its dot); Reset on an added shortcut removes it (victi-config, victi-settings).
- Settings, Window rules: a new rule's fields show examples in their units (Blur behind 16, Corner radius 12 pixels; opacity 0.9) (victi-config, victi-settings).
- victi-hypr: the keyboard's layouts put in another order, or one added, with the active one keeping its place in the list, now tell a look's bar the layout name it shows (`activelayout`).
- Vitreus look (2026.12.5-5): the More cue sits in a strip of its own, never over a control; the settings sidebar fades at its foot and its rows fit; a one-line note is as tall as its line; a shortcut's and a window rule's own page can remove it.
- Vitreus look (2026.12.5-6): the settings sidebar and VictiDE's pages fade at their head once scrolled, as at their foot (a heading half out at the top was cut through its letters).
- Vitreus look (2026.12.5-7): its tray does what VictiDE's bar does with an item (the middle button, the wheel, an idle item off the bar, one asking for attention marked, what it says on hover); its palette, glass, corners and typeface are told to VictiDE as it changes, so VictiDE's dialogs and lock take its theme's colours, not a guess from the wallpaper.
- The shell: a shell look can tell VictiDE its style (`msg look style set JSON`, from the look's own processes only; `look-style.json` in the runtime folder), which VictiDE's own surfaces that stay take in place of the accent worked out from the wallpaper.
- victi-hypr: `devices` says the keyboard's layouts as Hyprland does, xkb codes without spaces (`us`; `us,ru`), whether limen.toml writes `layout` or not: with one layout and no `layout` key the names were given (`English (US)`), which a look read as two layouts (Vitreus showed its layout chip, "ENG"). `getoption input:kb_layout`, `kb_variant` and `kb_options` answer too.
- metator: a window of a process started without the launch variables (a sandbox, a child given another environment) opens where its parent was started: up to four processes above it are asked, of the same user, below metator (docs/ipc.md).
- Settings: a list that says what the defaults say again leaves the file (a shortcut added and removed no longer leaves the whole default list in metator.toml; so for the other lists, and the default keyboard layout alone) (victi-config).

## 0.2.4 (2026-12-01)

Revisions: limen 2661d90, limen-protocols 0f87ea3, metator a786780, scaena ebedf87 (a452c03 and a docs-only commit adding the vendored accesskit_atspi_common to its THIRD-PARTY.md), victi-shell 6ef6e64, victi-portal 08af850, victi-config 74d8395, victi-settings d72f045; victi-session: the packaging branch's commit in `/usr/share/doc/victi-session/REVISION`. Upgrading: [UPGRADE-0.2.4.md](UPGRADE-0.2.4.md), from 0.2.3 or from the preview 0.2.4-0.1.

**The fifth revision of the window-manager protocol**: limen 0.2.4 and metator 0.2.3 (or the reverse) do not work together. Install every package at once and start a new session.

A preview, 0.2.4-0.1, was built on 2026-11-30 from earlier revisions (limen 12efd4c, metator 3c23dc8, scaena ec2149f, victi-shell 62f84eb) without `check()`; 0.2.4-1 installs over it.

### New

- **The dock** (victi-shell): one per monitor at the bottom, the launcher's button, kept programs and running ones (dots per window), magnification; hides under windows by default (`[dock] hide`), comes back at the bottom edge; a menu per program (its windows, Show All Windows, Minimize All, Quit, Keep in Dock, Open at Login); programs carried along it to reorder; Quit ends Wayland, X11 and Flatpak programs whole. Settings → Bar has a Dock section.
- **Wallpapers**: VictiDE's own picture, Tide, is the default (`[wallpaper] mode = "default"`), with Blinds and Light offered in Settings; installed in `/usr/share/victi/wallpapers/`.
- **Monitors off** after `[lock] monitors_off_after` seconds of idle time (600 by default, 0 never); any input wakes them to the lock. The lock screen stays ready for `keep_warm` seconds after an unlock.
- **Caps Lock and Num Lock** shown in the bar beside the layout and on the on-screen display (metator's `keyboard.caps_lock`, `num_lock`).
- **Bindings**: may repeat while held, may work at the lock screen (never on a key a password needs) or over a program that grabs all keys; `toggle-keyboard-shortcuts-inhibit`.
- **Scrolling columns as niri has them**: 53 more actions for the strip, outputs and floating windows (`focus-floating` …), `[columns] centre_single`, flicks that rest on a column, windows sized within their size hints (min/max), at most eight hint changes a second per window.
- limen: powers monitors off (wlr-output-power-management), the lid and tablet-mode switches, VR headsets are not outputs, a hardware cursor from CPU buffers.
- victi-portal: `org.freedesktop.ScreenSaver` and `PowerManagement.Inhibit` for programs that keep the screen awake.
- victi-settings: the dock, the wallpapers as tiles, a shortcut's own editor (repeat, lock screen, inhibitors), monitors-off on Lock & power, the logo on About.

### Since the preview 0.2.4-0.1

- **The scene host's memory** (scaena): every `wl_data_offer` the host received (each copy on the clipboard, each time it got the keyboard, one per data device) was kept for good with its event queue, about 1.4 KB each and a stopped scene's queue with it: fixed by a vendored smithay-client-toolkit 0.21.1 in which a destroyed offer lets go of itself, and by stopped scenes destroying their offers; malloc is kept to two arenas and gives its free pages back after scenes stop; a host answers `memory` (malloc's blocks and arenas, scenes alive, each device's objects). In the preview, ten monitor plug/unplug cycles with a copy each grew the offers by 3 a cycle and the host by about 40 MB; the smoke test now checks that they stay flat.
- metator: malloc kept to two arenas from the start, as scaena's host keeps it, and its free pages given back 2 s after scene instances are dropped (frames, menus, the overview going).
- scaena: embedders get `bound_malloc` and `trim_memory`; the materials manager keeps one contrast listener per instance's render and forgets it when the instance stops (it used to keep one per instance for good).
- scaena: a scene's teardown no longer races its last round trip (embedded scenes: nothing is sent on a surface once its sheet is let go of); the card running out of memory holds the last frame and tries again with back-off.
- metator: a held binding's repeat queued when the session locks is not applied behind the lock; an Escape typed before the overview holds the keyboard closes it; a restart with window rules keeps layouts and focus (a modal dialog's parent, a window kept from focus); a fullscreen window that focus left goes below every other window; a new mode is written to the state file at once; a scene's surface is destroyed only once its render has let go of it.
- limen: a motion ends on its targets while no output presents (monitors off); a popup grab ends as soon as its last popup goes; the card out of memory keeps a client's last buffer and the last frame; powered-off monitors throttle clients; the debug state reports limen's own GPU objects.
- victi-shell: a scene's copy is written whole before a scene is told of it.

### The dock and the wallpapers in detail: victi-shell

- **A dock.** A glass strip at the bottom middle of every monitor with an applications button, the programs you keep in it and the ones running on that monitor, a dot per window. Click to start a program or go to its window, middle-click for a new window, right-click for its windows, Options (Keep in Dock, Remove from Dock, Open at Login), Show All Windows, Minimize All Windows (stacking mode) and Quit (closes its windows; a program left in the tray is then ended, never one that asks to save). It takes no room: it slides away under windows and comes back when the pointer is held at the bottom edge. The icons near the pointer grow. `[dock]` in shell.toml; `victi-shell msg dock focus|pin|unpin|move|autostart|quit`.

- **VictiDE has wallpapers of its own.** At the first login every monitor shows **Tide** (layered waves, dark teal to mint), covering it; **Blinds** and **Light** come with it and can be chosen in Settings (Appearance, as thumbnails). The pictures are in `/usr/share/victi/wallpapers/` (victi-shell's package). Until the picture is ready the background is a plain dark colour and the picture fades in: the shell's gradient no longer shows first.
- Each monitor's copy of the picture is kept in `~/.cache/victi-shell/wallpaper/` across logins (it used to be emptied at every start, so every login decoded the picture again), and is made without holding a second full-size copy of the file in memory.
- `victi-shell msg wallpaper default` is now VictiDE's own picture; the gradient is `msg wallpaper generated`.

#### victi-config

- `shell.toml` has a `[dock]` table: `enabled`, `outputs`, `pinned` (none by default), `icon_size`, `magnification`, `hide` (`"under-windows"`, `"always"`, `"never"`), `launcher_button`. Files without it load as before.
- `[wallpaper] mode` has a new value, `"default"` (VictiDE's own picture, found where the shell is installed; no path), and it is the default. A `shell.toml` that says `mode = "generated"` keeps the gradient: one copied from the default files of an earlier version, or made by Settings from them, says so; remove the line (or write `"default"`) to get Tide.

#### metator

- The socket takes `focus-window ID`, `close-window ID` and `minimize-window ID` (a window by its `windows[].id`), which the dock uses.

#### victi-settings

- A Dock section on the Bar & notifications page (show it, when it hides, icon size, magnification, the applications button, the kept programs to reorder or remove), and "The dock on this display" on the Displays page.
- The Appearance page offers the three pictures as thumbnails (Tide, Blinds, Light), next to your own picture, the gradient and a colour.

### Known issues

- The vendored smithay-client-toolkit (scaena's `[patch.crates-io]`) applies where scaena is built as its own workspace (`scaena`, the shell's scene hosts); the programs that embed scaena as a library (metator, victi-lock, victi-greeter, victi-settings, victi-portal) build against the published crate, as scaena's `vendor/README.md` says.
- The vendored accesskit_atspi_common (MIT OR Apache-2.0) carries no licence file (neither does the published crate): the notices (scaena's `THIRD-PARTY.md`, `THIRD-PARTY-scaena.txt`) name it and its licence, without a text.
- The lock daemon's resident memory 3 s after an unlock is 126 MB on lavapipe (91 MB while locked the first time): `[lock] keep_warm` (60 s by default) keeps the lock screen ready after an unlock by design; what it is after keep_warm was not measured.
- The dock's surface stays mapped while hidden (the strip slides inside it); checks must ask the dock's scene (`dock.covered`, `up_t`), not limen's layer list.


## 0.2.3 (2026-11-30)

Revisions: limen 32da904, metator 4dcf12d, scaena 6407c2e, victi-shell f81c0e6; unchanged from 0.2.2: limen-protocols 12a442d, victi-portal 0636230, victi-config ade5ec6, victi-settings e29c4e7; victi-session: the packaging branch's commit in `/usr/share/doc/victi-session/REVISION`. Upgrading: [UPGRADE-0.2.3.md](UPGRADE-0.2.3.md) (from 0.1.0 or from 0.2.2). As before, install every package together and restart the session.

A fix release for two bugs of 0.2.2, and a lighter lock screen.

### victi-shell

- **The lock screen lets go of the graphics card between locks** (on a GPU about 172 MB less while unlocked); it asks for the lock before its scene starts, so the screen is black for about 0.3 s before the lock picture appears.
- The lock and the login screen take the keyboard's state and focus from scaena; neither contains the build path any more.
- Two lock daemons can no longer both think they own the control socket after one died (an exclusive lock file decides, not check-then-bind).
- Fewer wake-ups: scenes run no timer while nothing they keep up to date shows; the supervisor asks each host once for all its scenes.

### limen

- **Animations run their whole length again.** In 0.2.2 (release builds, so the packages, also on real hardware) frames that showed nothing new were not paced, so the rule that ends a motion after 30 unchanged frames fired at once: window moves, workspace switches and other motions jumped after their first frame. Unchanged frames are paced now, and unseen motion is counted per output.
- Nothing of an unplugged output is kept (per-output leaks).

### metator

- **A second right click on a title bar while the window menu is open no longer restarts metator**: the open menu's popup is destroyed at once, before its frame, and the new menu opens.
- Fewer stalls: a starting scene's surfaces are kept until its thread has let go of them.

### scaena

- Idle wake-ups down to almost none (services look on a timer only while a listening scene shows something; a surface the compositor does not show is not painted; network scan events are no change).
- Popups: a popup that would open without a grab takes one or closes (a second menu closes the first); embedded scenes can let go of the card, fonts and glyphs between showings (`release_idle`).

### Known issues

- Upgrading from 0.1.0: everything of the 0.2.0 notes applies (all packages together, restart, regenerate a metator.toml that copies the old defaults).
- No program contains the build directory any more; `verify.sh` fails on any host path.
- On lavapipe the lock daemon's resident memory falls only a little after an unlock (91 → 82 MB, 113 → 86 MB with two outputs); the saving victi-shell measured (172 → 57 MB) is on a GPU, where the card's memory is let go of.
- The smoke test's animation check passes on 0.2.2 as well in a headless session: it shows that 0.2.3 animates, not that 0.2.2 did not; limen's nested test is what catches that regression.
- Every program's own `Cargo.lock` holds; `packaging/arch/locks/` keeps only victi-config's and limen-protocols's, which have none.

## 0.2.2 (2026-11-30)

Revisions: limen b66cd8f, limen-protocols 12a442d, metator 6c976e6, scaena d16dc47, victi-shell d06bc83, victi-portal 0636230, victi-config ade5ec6, victi-settings e29c4e7 (both as in 0.2.1), victi-session: the packaging branch's commit in `/usr/share/doc/victi-session/REVISION` (main 1195d6b). Upgrading: [UPGRADE-0.2.2.md](UPGRADE-0.2.2.md) (from 0.1.0 or from 0.2.1). As before, install every package together and restart the session.

Mostly fixes found by a long randomised run of the whole session (the soak, `tests/soak`) and a protocol fuzzer.

### victi-shell

- **The lock no longer locks you out after a monitor is unplugged** while the lock daemon waits: it lets go of an unplugged monitor, keys monitors by an id of its own, and never leaves one uncovered.
- Far fewer wake-ups when idle (the supervisor sleeps until something happens instead of looking every 50 ms; notification timers run only while a card shows): about 20 a second instead of 324.
- The lock and the login screen make keys with scaena's keyboard (the layout in effect, composed characters), and tell screen readers which layout the password field uses.

### limen

- A menu's (popup's) keyboard grab ends as soon as its popups are gone, whatever closed them, and never takes the keyboard from an exclusive layer surface (the lock, the launcher).
- A slow window manager stays connected (up to 4 MiB queued, 10 s); a removed output's registry name is never reused; an X11 window that grows with every size it is offered is held at its size.
- Per-client limits (buffers, held commits, objects); the nested backend recovers from a lost GPU device; DRM cursor and modeset improvements.
- The launcher channel answers the launcher, `limen --features`, and keeps the lock state in a file for the launcher.

### metator

- A restart of metator keeps everything: each window's whole state is kept in its tag (place in its layout, floating size, workspace).
- The switcher and the overview take the keyboard only once drawn, and close cleanly without it.
- A watchdog logs every thread's stack once an update has been open for 1 s; metator ends with one clear line when the compositor goes.
- Keys come from scaena's keyboard; frames, the window menu, the switcher and the overview are told to screen readers.

### scaena

- Popup grabs: a tooltip never grabs, and only one popup of a process holds a grab.
- A scene that shows nothing sleeps (idle cost); an AT-SPI press acts on the node; keys follow the layout in effect, Caps Lock and Num Lock.

### victi-portal

- A release binary no longer contains the build path; the dialogs tell screen readers where the focus is; keys from the compositor's keymap.

### victi-session

- The launcher asks limen for its features (`--features`), reads its replies on the channel, and decides from limen's lock-state file whether a stop happened while locked; it sleeps until something happens instead of looking every 20 ms.
- The soak tool (`tests/soak`) and its findings.

### Known issues

- Upgrading from 0.1.0: everything of the 0.2.0 notes applies (all packages together, restart, regenerate a metator.toml that copies the old defaults).
- victi-lock and victi-greeter still contain the build directory as a last-resort scene path; victi-settings and victi-portal no longer do.
- The parts' own `Cargo.lock` still do not hold for limen, metator and victi-shell's lock and greeter; the packages use `packaging/arch/locks/`.
- **A second right click on a title bar while the window menu is open restarts metator**: metator asks for a new grabbing menu popup on the frame while the old one is still the topmost popup, and limen ends its connection (`xdg_popup was not created on the topmost popup`). The session starts metator again at once and the windows stay where they were; the menu does not open. Also in 0.2.1. To fix in metator (close the open menu first) or in how limen lets metator's own surfaces through the grab.
- limen's test `nested::frames_follow_each_host_window` fails every time at b66cd8f (the still-shown output draws 0 or 1 frames for a motion after the host hid the other window; it passed at 0948d5d). Nested backend only (limen in a window of another compositor), not a session on hardware. Either a regression of "no frame without a change" (found in a soak run) or of the nested device-loss recovery, or the test; for limen.
- metator's end-to-end test fails two tests when its tests run in parallel (`gestures_under_limen`, `metator_under_limen`: one session sees another test's window); all 23 pass one at a time.

## 0.2.1 (2026-11-29)

Revisions: limen 0948d5d, limen-protocols 12a442d (both as in 0.2.0), metator 4fc67b2, scaena 8f6c7bf, victi-shell 215c415, victi-portal 325f563, victi-config ade5ec6, victi-settings e29c4e7, victi-session: the packaging branch's commit in `/usr/share/doc/victi-session/REVISION` (main 93d49e9). Upgrading: [UPGRADE-0.2.1.md](UPGRADE-0.2.1.md) (from 0.1.0 or from 0.2.0). As with 0.2.0, install every package together and restart the session.

### victi-shell

- **The keyboard layout in the bar** (when limen.toml has more than one): its name, and a click switches to the next; the on-screen display shows a layout change.
- **Settings from the shell**: a Settings tile in the session menu, and `victi-shell msg settings [PAGE]`.
- One-monitor overlays (launcher, session menu, screenshot tool, clipboard) open on the primary monitor; a bar's button opens them on its own monitor.
- The volume keys step from what the last key asked, not from the last report.
- `victi-shell msg wallpaper set` takes the portal's `background`/`both` target, so an application's "set as wallpaper" (Wallpaper portal) works.
- Security: the lock takes a PAM service from shell.toml only from a fixed list (`victi-lock`, `login`, `system-auth`, `system-local-login`, `common-auth`; anything else falls back to `victi-lock`); sockets and state only in a runtime directory that is the user's alone.

### metator

- **Touchpad gestures**: three fingers scroll the strip and switch workspaces, four open the overview.
- **`switch-layout`** binding action (next layout, or one by number); not bound by default (xkb options such as `grp:alt_shift_toggle` already switch).
- Programs started from bindings inherit no descriptor of metator's.
- Fixes: a frame no longer redraws out of step with its window; a closed window leaves the switcher at once; the switcher, overview and menus give the keyboard back; windows report their pid.

### victi-settings

- Displays: place a display beside another or swap two, mark the primary on the arrangement, and the compositor tests a configuration before it is applied.
- Shortcuts and Keyboard say which layout shortcuts follow; removing a rule or a workspace no longer writes the default shortcuts into metator.toml.
- The desktop entry is `OnlyShowIn=X-victi` (valid); a release binary no longer contains the build path.

### victi-config

- metator.toml: the `switch-layout` action (`keyboard_layout = "next"` or a number).

### scaena, victi-portal

- scaena checks a dmabuf's planes, layout, sizes and format before importing or exporting it; window thumbnails only in a private runtime folder.
- The portal's picker keeps its pictures in a new private folder, never a guessable `/tmp` name.

### victi-session

- The session is `XDG_CURRENT_DESKTOP=victi:X-victi` (`DesktopNames=victi;X-victi`), so entries with `OnlyShowIn=X-victi` show.
- Without `XDG_SESSION_ID`, the launcher finds its login session through logind by its pid (to end it when limen stops while locked).
- The manual brought up to these revisions.

### Known issues

- Upgrading from 0.1.0: everything in 0.2.0's notes applies (all packages together, restart, regenerate a metator.toml that copies the old defaults).
- victi-lock, victi-greeter and victi-portal still contain the build directory as a last-resort scene path (`env!("CARGO_MANIFEST_DIR")`); victi-settings no longer does.
- The parts' own `Cargo.lock` still do not hold for the working set for limen, metator (now also missing `libc`), victi-portal and victi-shell's lock and greeter; the packages use `packaging/arch/locks/`. victi-settings's holds.
- Tests that can fail in `check()`:
  - victi-shell's greeter test `sessions::tests::victi_sessions_entry_is_read` compares a copy of victi-session's `data/victi.desktop`, which now says `DesktopNames=victi;X-victi;`: the test's copy (and its expected `XDG_CURRENT_DESKTOP=victi`) needs updating in victi-shell. Test drift, not a fault of the greeter.
  - scaena's `logic_luau::tests::timers_and_programs_are_bounded` (a handler's 2 s budget) can fail under heavy load; it passes alone and in the whole suite again, parallel and single-threaded. scaena's other test targets, which cargo skipped after it, pass when run.
  - metator's `sandbox::a_script_that_takes_too_much_memory_fails_alone` is load-sensitive (see 0.2.0).

## 0.2.0 (2026-11-29)

Revisions: limen 0948d5d, limen-protocols 12a442d, metator a4b5da2, scaena c78f7a8, victi-shell d7ebc3b, victi-portal 9ae2b8f, victi-config ac2d797, victi-settings 4e276c3 (new), victi-session: the packaging branch's commit in `/usr/share/doc/victi-session/REVISION` (main 439f268 merged). Compared with 0.1.0: limen 3d84abd, limen-protocols e073160, metator 51995a8, scaena 5401f85, victi-shell 0bc30ef, victi-portal dc3f8db, victi-config 9a3ef9a.

**Upgrade all packages together and restart the session** (log out and in): the window-manager protocol between limen and metator changed incompatibly, and a new limen with an old metator (or the reverse) cannot talk to each other. The packages now depend on each other at the same version. If your `~/.config/victi/metator.toml` has a `[[bindings]]` list, it hides every new default key: see [UPGRADE-0.2.0.md](UPGRADE-0.2.0.md).

### New: Settings (victi-settings)

- A settings window: Appearance (light/dark, accent, wallpaper, font, text size, contrast, motion, cursor, animations), Displays (arrange monitors, mode, scale, rotation, VRR, the primary display; applied live, reverted after 15 s unless kept), Keyboard (layouts, the switch key, repeat), Mouse & touchpad, Windows, Shortcuts (record a chord), Window rules, Bar & notifications, Screenshots & clipboard, Lock & power, Privacy (what is sharing the screen, remembered sharing choices), Advanced, About.
- It edits `~/.config/victi/*.toml` in place, keeping comments and order, and checks every change with victi-config before writing. Search (Ctrl+F), undo (Ctrl+Z), reset to default (Ctrl+R).
- Start it from the launcher ("Settings") or `victi-settings --page NAME`. The bar has no button for it yet.

### victi-shell: the shell

- **Wallpaper** per monitor (`[wallpaper]` in shell.toml; `victi-shell msg wallpaper set PATH`, `... reset`).
- **On-screen display** for volume and brightness keys.
- **Session menu** (lock, log out, suspend, reboot, power off, with a countdown) from the bar's new power button or its key.
- **Screenshot tool**: a region, a window or the whole monitor (`victi-shell msg screenshot region|window|output`; Print, Shift+Print, Super+Shift+S by default); saved to `~/Pictures/Screenshots/`, copied, announced with "Open" and "Copy path".
- **Clipboard history** with a picker (Super+V), forgotten on lock if you want.
- Each of these has its own table in shell.toml (`enabled = false` turns it off). The old `[components]` stop-gap entries for them are now an error that says which table to use.
- The overview filters windows as you type, takes windows dropped on the workspace strip and shows workspace names; tabbed columns show their windows as tabs in the title bar; snapping shows the whole zone.
- The scenes now share two scaena processes instead of one each: much less memory.
- The lock tells the shell when the session is locked, sets logind's `LockedHint` and locks on logind's Lock signal (`loginctl lock-session`).
- Super+L when no lock daemon answers asks the session launcher, which starts a trusted lock (only it may lock now).

### metator: the window manager

- **The primary monitor**: the session starts there, and metator's state says which output it is.
- The shell sees and switches the keyboard layout through metator.
- **Layouts per workspace**: scrolling columns, master-stack, monocle, grid, spiral, dwindle (`set-layout NAME`, a cycle key); a workspace remembers its earlier layouts.
- Columns: centring, preset widths, tabbed columns, moving whole columns between workspaces and monitors.
- Floating windows snap, stick to edges magnetically, are remembered and kept on screen; always on top; on all workspaces.
- Workspaces: named, moved to another monitor, back and forth; the overview drags, filters and closes windows.
- A scratchpad (move a window there, toggle it back).
- Window rules choose a layout, on top, all workspaces and a snap zone.
- **Scripting** in Luau: your own layouts, rules, hooks, key bindings and actions (sandboxed, with time budgets).
- Windows go back where they were when metator restarts; replugging a monitor keeps its workspaces.
- Fixes: dialogs centred over their parent with their own size; a maximized window keeps its title bar; a dragged tiled window lands where the pointer is; the pointer hits what is drawn; nothing of a workspace's strip is drawn on the next monitor (each strip is confined to its output).
- Robustness: metator never waits on a scene or a file inside an update (a watchdog says what took too long), and a client of its socket cannot make it hold unbounded data.

### limen: the compositor

- **Keyboard layouts**: key bindings work in every layout, and sit on the key of the first layout (with `us,ru`, Super+Q is the same key in both). With no layout in limen.toml, the system's (systemd-localed) is used.
- **Primary monitor**: `primary = true` in an `[[output]]` entry of limen.toml.
- The cursor appears in screenshots and screen casts.
- Touchpad gestures for the window manager.
- On real hardware (DRM): switching between compositors without a blank screen, failed page flips retried, a lost GPU device recreated, several buffer and cursor-plane fixes; faster with fully covered windows (their frame callbacks are throttled) and less glass drawn under opaque windows.
- Security: the lock screen keeps the keyboard and gets no gestures, touches or input-method grabs from elsewhere; sandboxed clients do not see layer-shell and cannot inhibit shortcuts; the debug socket is private; screenshots and dumps are mode 0600; malformed buffers and descriptor exhaustion no longer crash limen.
- Robustness against misbehaving clients (found by a Wayland protocol fuzzer): a client whose requests make limen panic is disconnected instead of ending the session; limits on what one client can make limen hold, on subsurface nesting, on sizes, positions and damage; popup grabs and activation tokens only with the client's own input; keyboard grabs taken while locked are ended; xdg-foreign and xdg-dialog without the library's deadlock and leak.
- Kiosk mode (`limen --kiosk -- COMMAND`).
- **The launcher channel** (`--launcher-fd`, used by victi-session): metator and the lock program are handed to limen by the session launcher; no window-manager socket is bound, and only the session's lock program may lock the screen.

### limen-protocols

- Revision 4 of the window-manager protocol: gestures, node groups, window pids, keyboard layouts, the primary output, nodes confined to an output. Incompatible with 0.1.0's.

### scaena: the scene runtime

- `scaena host`: several scenes in one process (what the shell's memory saving uses).
- Accessibility: embedded scenes (the lock, Settings) are announced to screen readers (AT-SPI) without revealing secrets; the keyboard focus is reported; composed characters (dead keys, Compose) work in embedded scenes.
- Launcher entries that need a terminal open in the configured terminal; a desktop entry's `Exec=` is run as words, never through a shell.
- Security fixes from a security audit: control sockets answer only their user; every value a service gives a scene is checked against its permissions; pictures, notification and tray icon sizes are checked.
- Leaner: less memory and fewer wake-ups (files watched with inotify, pipelines built when first used, smaller glyph atlases), survives a lost GPU device.

### victi-portal: screen sharing and screenshots for applications

- **You choose what to share**: a picker for screen casts and interactive screenshots (screens, windows with live miniatures, an area), a loupe for picking a colour, and an Access dialog before a non-interactive screenshot. Nothing is shared without asking; nothing while the session is locked; a dialog ignores confirmation in its first half second.
- Remembered choices can be taken back (Settings → Privacy).
- New portals: Inhibit (suspend and idle), Wallpaper (through the shell), and the cursor as metadata in casts.
- Survives limen and PipeWire restarting.
- Knows the session is locked from logind's `LockedHint` of its own session.

### victi-config: settings files

- shell.toml: `[wallpaper]`, `[osd]`, `[session]`, `[screenshot]`, `[clipboard]`, `[shell] host`.
- metator.toml: `[layout]`, `[stacking]`, `[[workspaces]]`, new rule keys, metator's own actions; media and system key names; **new default bindings** for the screenshot tool, the session menu, the clipboard history, volume and brightness keys, layouts.
- limen.toml: `[[output]] primary`.

### victi-session: the session launcher

- **The launcher channel**: limen gets `--launcher-fd`; metator and the lock are handed to it as the only trusted clients (`--no-launcher-channel` for the old way).
- A request socket (`VICTI_SESSION_SOCKET`) through which a part asks the launcher to lock.
- When limen stops while the session is locked on real hardware, the login session is ended (`loginctl terminate-session`), so no logged-in console is left behind (`--on-locked-exit`).
- The debug socket only in the session's private runtime directory.
- Every part gets `VICTI_SESSION_PID` (and can end the session with SIGTERM to it).
- Packaging: the victi-settings package, the portal's dialog scenes, same-version dependencies, `/usr/share/doc/PKG/REVISION`.

### Known issues

- **Restart required, all at once**: see the top. The 0.1.0 packages do not prevent a partial upgrade (they had no versioned dependencies); 0.2.0's do.
- **A `[[bindings]]` list in metator.toml replaces every default binding**, so a copy of 0.1.0's defaults hides the new keys (screenshots, session menu, clipboard, layouts). Regenerate it from the new defaults (UPGRADE-0.2.0.md).
- The bar has no button for Settings yet (use the launcher, or bind `victi-settings`).
- victi-settings.desktop says `OnlyShowIn=victi;`, which matches the session's `DesktopNames=victi` but which `desktop-file-validate` rejects (unregistered names should be `X-...`).
- The victi-session package no longer ships the code and security audit documents (they are review records that name the developers' machines).
- Four programs keep the build directory as their last-resort scene path (`env!("CARGO_MANIFEST_DIR")`): victi-lock, victi-greeter, victi-settings, victi-portal. Harmless on an installed system (the installed scenes are found first), but the build host's path is in the binaries.
- metator's test `sandbox::a_script_that_takes_too_much_memory_fails_alone` can fail on a heavily loaded machine (the script's 100 ms time budget runs out before its memory limit); it passes on its own.
- Several parts' `Cargo.lock` do not hold for the working set (limen's misses `toml`, which limen added; metator's, victi-portal's, victi-shell lock's and greeter's, victi-settings's do not follow scaena's `xkbcommon` and its `blocking ~1.6.2`; victi-settings's is a renamed copy of the greeter's). The packages build with `packaging/arch/locks/`.
