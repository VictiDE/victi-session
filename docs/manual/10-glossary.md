# 10. Glossary

The project's names, and the words they use for things. Where a word has a technical meaning in Wayland, that is the meaning here.

**accent**: The colour in `victi.toml` that marks focus and selections.

**action**: What a key binding does: a name such as `close-window`. A few take an argument (`spawn`, `focus-workspace`). Chapter 6.3.

**app id**: The identifier a program gives its window (`foot`, `org.gnome.Calculator`). Rules match on it. `metator msg state` shows it.

**AT-SPI**: The Linux accessibility bus, over which programs describe what is on screen to a screen reader. VictiDE's parts use it (chapter 4, "Accessibility").

**bar**: The glass strip of the shell, one per monitor.

**chord**: A key combination in a binding: modifiers and one key, `Super+Shift+Return`. A *pointer chord* ends in a mouse button.

**column**: In scrolling mode, a vertical stack of windows on the horizontal strip. A new window opens in a new column. Windows in a column share its height.

**compositor**: The program that owns the screen and the input devices, and shows the programs' windows. In VictiDE, limen.

**connector**: A monitor's port on the graphics card (`DP-1`, `HDMI-A-1`, `eDP-1`). It names an output in `limen.toml` and in rules.

**decoration**: A surface the window manager attaches to a window to draw its frame.

**DRM/KMS**: The Linux kernel's graphics interface. limen's "DRM backend" uses it to drive monitors directly, on a console.

**EDID**: The data a monitor reports about itself: make, model, serial number. limen uses it to recognise a monitor.

**frame**: The border and title bar metator draws round a window, with a scene from the shell. Chapter 4.

**free window**: A window that has its own size and place instead of a slot in a layout: every window in stacking mode, and floating windows in scrolling and tiling mode.

**gesture**: A swipe of three or four fingers on a touchpad, which metator uses to move the strip, switch workspaces and open the overview. Only the overview's can be changed. Chapter 4.

**glass**: The blurred, tinted, refracting look of the bar, cards and frames. Drawn by limen. See *material*.

**greeter**: A login screen. `victi-greeter` is one for `greetd`.

**headless**: A limen backend with no real screen, rendering into memory. Used by tests.

**high contrast**: A setting that makes glass opaque and text full strength.

**layer, layer surface**: A surface that is not a window but sits on a fixed layer of the screen, such as the bar (top layer) or notifications (overlay). Its protocol is layer-shell. metator hides the top layer under a fullscreen window that covers its monitor (one that has the focus); the overview shows it again.

**keyboard layout**: A set of letters on the keys (`us`, `ru`), from `[input.keyboard] layout` of `limen.toml`. Not the same as a *layout* of tiled windows. `switch-layout` and the bar's `EN`/`RU` label are about this one. Chapter 4.

**layout**: The arrangement of the tiled windows of one workspace in tiling mode: `master-stack`, `monocle`, `grid`, `spiral`, `dwindle` (and scripted ones). In scrolling mode every workspace has scrolling columns (`columns`, as `set-layout` names them).

**lavapipe**: Mesa's software Vulkan driver, which `--software` uses.

**limen**: The compositor. Has no interface of its own.

**live**: Of a setting: applied as soon as the file is saved, without a restart.

**logical pixel**: A pixel before the monitor's scale is applied. A 3840 pixel wide monitor at scale 2 is 1920 logical pixels wide.

**lock, session lock**: The screen lock. `victi-lock` is the program; `ext-session-lock-v1` is the protocol through which limen shows only the lock and gives input to nothing else.

**material**: A named look a surface asks limen to draw under it: blur, refraction, frost, tint, rim light. Glass is the main one. `limen_materials_v1` is the protocol.

**metator**: The window manager.

**mode** (of the system): Scrolling, tiling or stacking. One value for the whole session.

**mode** (of a monitor): Its resolution and refresh rate, for example `1920x1080@240`.

**monocle**: A layout in which one window fills the area and the others are hidden.

**nested**: Of limen: running as a window inside another Wayland desktop.

**node**: In limen, the drawable thing that stands for a window, a shell surface or a layer surface: it has a position, size, scale, opacity and clip, each moved by a spring. The window manager gives nodes targets; limen moves them.

**output**: A monitor, as limen and `[[output]]` see it.

**primary output**: The monitor where things go that belong to no monitor yet; set with `primary = true` in `[[output]]`, else the one at the origin of the layout.

**overview**: Every workspace of each monitor zoomed out, one below the other, over the wallpaper, with its windows live where they are. `Super+Tab`, the top-left corner, or four fingers up.

**pattern**: A glob or a `/regular expression/` used in rules.

**pleamar**: The upstream project scaena is a fork of. You may see its name in environment variables (`PLEAMAR_DISPLAY`) and in some log prefixes.

**portal**: `xdg-desktop-portal`, the service programs ask for screenshots, screen sharing and the colour scheme; `victi-portal` is VictiDE's backend for it.

**rule**: A `[[rules]]` entry that decides what happens to a window when it opens.

**Settings app**: `victi-settings`, a window that edits the four settings files (chapter 6.12).

**scaena**: The scene runtime: the program (and library) that draws and animates the shell's scenes and runs their logic in Luau.

**scene**: A `.scn` file that describes something on screen (the bar, the lock, a window frame) and how it reacts. Scenes live in `share/victi/scenes/`. A scene draws what the program tells it; it does not read your keys or passwords itself.

**script**: A `.luau` file in `~/.config/victi/metator/` that adds a layout, rules, hooks, key bindings or actions to metator (chapter 8). Not the same as a *scene*.

**scratchpad**: A hidden place for one or more windows, shown with `Super+S`.

**scrolling**: The default mode: windows in columns on a strip that scrolls; new windows open to the right.

**slot**: The rectangle a layout gives a tiled window.

**snap**: Putting a free window on a half or a quarter of the monitor, or maximizing it, by dragging to an edge or with `Super+Alt+Arrow`.

**stacking**: The mode in which windows are free-floating and overlap.

**strip**: In scrolling mode, the row of columns, wider than the screen. The screen shows part of it.

**supervisor**: The `victi-shell` process that starts and restarts the bar, notifications, launcher and components.

**switcher**: The `Alt+Tab` card.

**tiling**: The mode in which a layout arranges the windows of a workspace so that they share the screen.

**tray**: The bar module that shows status icons of programs (StatusNotifierItem).

**update**: In the window-management protocol, one atomic batch of changes that metator sends and limen applies in a single frame.

**usable area**: A monitor's area minus what bars reserve (`usable_area` in the state).

**victi-config**: The settings crate and its command, `victi-config`.

**VT**: A virtual terminal: a text console, `Ctrl+Alt+F1` to `F12`.

**wallpaper**: What the shell draws on the background layer of each monitor (`[wallpaper]` in `shell.toml`).

**window manager socket**: The socket on which limen offers `limen_window_manager_v1`. Only metator may use it. Not the same as the ordinary client socket (`wayland-victi`). Under the launcher channel (chapter 4, the lock) there is no such socket: the launcher hands metator its connection.

**launcher channel**: A private socket between `victi-session` and limen. Through it the launcher hands metator and the lock program their connections, so that no other program can be the window manager or lock the screen.

**workspace**: A list of windows shown together on one monitor. Workspaces are per monitor and dynamic: there is always one empty at the end (named workspaces from `[[workspaces]]` stay when empty). Not the same as the *virtual desktops* of other systems, which are shared by all monitors.

**xwayland-satellite**: The program that serves X11 programs on limen.
