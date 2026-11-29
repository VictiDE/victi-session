# 4. The desktop

This chapter describes what you see and do. Every key named here is in chapter 5, with its action name and whether it works in tiling mode, stacking mode or both. Where a behaviour can be changed, the setting is named and chapter 6 describes it.

## Windows: two modes

VictiDE has **one switch for the whole system**: tiling or stacking.

- **Tiling**: the windows of a workspace are arranged for you by the workspace's *layout*. They do not overlap.
- **Stacking**: windows are free-floating rectangles that overlap, each with a title bar.

Switch with `Super+Space`, or click the mode icon in the bar. The change is one animation: every window moves to its new place at once.

Every window keeps **both places**. Its slot in the layout is kept while it floats, and the size and position you gave it are kept while it is tiled. Switch back and each window returns to where it was.

A window can also float by itself in tiling mode: `Super+F` takes the focused window out of the layout and floats it above the others; again to tile it. Dialogs, and windows that cannot be resized, float by themselves, centred over their parent. Floating windows always stay above the tiled ones.

The mode a session starts in is `mode` in `metator.toml`. A running session keeps its own mode when you edit the file.

## Layouts

A layout decides where the tiled windows of **one workspace** go. Each workspace has its own. New workspaces get scrolling columns. Change the focused workspace's layout with `Super+Shift+Space` (next) and `Super+Ctrl+Space` (previous), which go through all six in order, or from a terminal:

```
metator msg action set-layout grid
metator msg action next-layout
```

The layout names are `columns`, `master-stack`, `monocle`, `grid`, `spiral`, `dwindle`. When a workspace changes layout, its tiled windows go along in the same order with the same window active. What only the old layout knew (a column's width, tabs) is not kept.

The gap between windows and from the screen edge is `gap` and `outer_gap` in `[columns]` of `metator.toml`, for every layout. The other layout settings (the master area's size, the number of masters, which layouts the cycle visits, which layout new workspaces get) are fixed in metator today and cannot be set in a file.

### Scrolling columns (`columns`)

The default. Windows sit in columns on a strip that is wider than the screen. The strip scrolls so that the focused column is in view; there is no scrollbar and no touchpad scrolling yet.

```
the strip:    | A | B1 | C | D |        B has two windows: B1 above B2
                  | B2 |

the screen:   +----------------+
              | B1   |   C     |       only as much of the strip as fits is shown;
              |------|         |       it scrolls as you move focus
              | B2   |         |
              +----------------+
```

A new window opens in a new column next to the focused one, of width `default_width` (half the usable width by default). Windows in one column share its height.

What you can do:

- `Super+Left` / `Super+Right` move focus between columns; `Super+Up` / `Super+Down` between windows in a column.
- `Super+Shift+Left` / `Super+Shift+Right` move the column. `Super+Shift+Up` / `Super+Shift+Down` move the window up or down in its column.
- `Super+[` and `Super+]` put the window at the bottom of the column on its left or right. `Super+.` takes it out into a new column on the right.
- `Super+=` and `Super+-` grow and shrink the column by a tenth of the width. `Super+R` / `Super+Shift+R` step through preset widths (a third, a half, two thirds, the whole width).
- `Super+W` shows a column's windows as tabs: one window shown at the size of the column, the others hidden; `Super+Up` and `Super+Down` go from tab to tab. metator gives the shown window a title bar, but the frame scene that ships with victi-shell does not draw the list of tabs yet (a scene that does is in `metator/scenes-proposed/`), so you see an ordinary title bar. `Super+C` scrolls the focused column to the middle.
- `Super+M` maximizes: the column takes the full width of the strip; its neighbours stay one column away.

### Master and stack (`master-stack`)

One large master area (55% of the width by default) on the left, and the other windows stacked beside it, one more window per row:

```
+-------------+---------+
|             |    2    |
|      1      +---------+
|   (master)  |    3    |
|             +---------+
|             |    4    |
+-------------+---------+
```

`Super+=` and `Super+-` change the master area's size; so does a right-button drag with `Super` held on the line between master and stack. `Super+I` and `Super+Shift+I` add and remove master windows. `Super+O` turns the master area a quarter turn: left, top, right, bottom.

### Monocle (`monocle`)

Every window covers the whole area; only the focused one is shown. `Super+Left`/`Up` and `Super+Right`/`Down` go to the previous and next window. The bar's title module and `metator msg state` (`layout_state`: `index` of `count`) tell you which one you are on.

```
+--------------------+
|                    |
|   the focused      |        the others are hidden
|   window           |        but still there
|                    |
+--------------------+
```

### Grid (`grid`)

As many columns as the square root of the number of windows, rounded up; as many rows as needed. A last row that is not full shares its width among fewer windows.

```
+-------+-------+-------+
|   1   |   2   |   3   |
+-------+-------+-------+
|     4      |     5    |
+------------+----------+
```

### Spiral and dwindle (`spiral`, `dwindle`)

Each window except the last takes half of what is left (`0.5`; `Super+=` and `Super+-` change it) and leaves the rest to the next, with the splits turning between across and down. Spiral turns round inwards: left, top, right, bottom. Dwindle always takes the left or top part, so windows get smaller towards the bottom right.

```
spiral, 4 windows:        dwindle, 4 windows:
+---------+---------+     +---------+---------+
|         |    2    |     |         |    2    |
|    1    +----+----+     |    1    +----+----+
|         | 4  |  3 |     |         |  3 |  4 |
+---------+----+----+     +---------+----+----+
```

`Super+O` starts with a split down instead of across.

### In stacking mode

The layout keys (`Super+Shift+Left`, `Super+[` ... `Super+C`, `Super+I`, `Super+O` and the others of "Arranging tiled windows" in chapter 5) do nothing in stacking mode, and nothing on a floating window. `Super+Left` and the other focus keys then go to the nearest window in that direction.

## Frames

metator draws a frame round each window: a border, and sometimes a title bar. The frame is part of the window's box. It is drawn by the shell's `wm/frame` scene, in the accent colour for the focused window.

| Window | Frame |
|---|---|
| Tiled, `tiled = "border"` (the default) | A 2 px border that is lit when the window has focus. |
| Tiled, `tiled = "title"` | Border and title bar. |
| Floating, or any window in stacking mode | Border and title bar. |
| Maximized or fullscreen | None. |

A window that would rather draw its own title bar (many GTK programs) is left alone as a free window, unless a `[[frames.rules]]` entry says `frame = true` for it. A tiled window of that kind keeps its own bar and still gets the border round it, so that focus looks the same everywhere. A window that can only draw its own decorations cannot be given a frame at all. `frame = false` in a rule removes the frame; `enabled = false` in `[frames]` removes every frame (recipe 11).

The title bar has the title and, by default, three buttons on the right: **minimize**, **maximize** and **close**. `buttons = "close:minimize,maximize"` puts the close button on the left instead (`LEFT:RIGHT`). The bar's height is `title_height`.

On the title bar:

- A **double click** maximizes, or restores.
- A **drag** moves the window. It starts after the pointer has moved 4 px, so a double click is not mistaken for a drag.
- A **right click** opens the window menu.
- The window's edges and corners, and an 8 px strip outside the frame, **resize** it. The cursor changes over them.

A window that wants your attention (it asks for focus on another workspace, or rings the terminal bell while unfocused) gets a frame outline in the warning colour, a dot in the switcher and a ring in the overview.

### The window menu

A right click on a title bar. It lists, for that window: Minimize; Maximize or Restore; Fullscreen; Float or Tile (in tiling mode); Move to workspace above and Move to workspace below (when there is one); Always on top or Not always on top; On all workspaces or Only on this workspace; and Close. Use Up, Down, Home, End, Return and Escape, or the pointer.

## Moving and resizing

### With the pointer

Hold `Super` and drag with the **left** button to move the window under the pointer, or with the **right** button to resize it. Those are the default pointer bindings (`[[pointer_bindings]]`, chapter 6). A window's own title bar and edges also work.

- **A free window** (stacking mode or floating) follows the pointer exactly and lands where you drop it, on the monitor under the pointer. Resizing takes the edge or corner nearest where you grabbed (the outer thirds take that edge, the middle takes the nearest corner), within the window's size hints and at least 32 by 32.
- **A tiled window** is lifted out of its slot while you drag, and a hint shows where it would land: between two columns, in a column, or in another layout's cell. Drop it and it flies into place, also on another workspace or monitor. Resizing a tiled window changes its column's width (move sideways) and its share of the column's height (move up or down).

### With the keyboard

Focus, move, grow and shrink keys are in chapter 5. For free windows, `Super+Alt+Arrow` snaps (below).

## Snapping, magnetic edges, and memory (free windows)

These apply to free windows: stacking mode and floating windows. Their numbers are fixed in metator today.

- **Snapping by dragging.** Drag a free window until the pointer is within 8 px of the left or right edge of its monitor: it takes that half of the usable area. In the top or bottom quarter of the edge's height, it takes a quarter (a corner). At the top edge it maximizes. A hint shows the zone while you are in it. Drag it away and it takes its old size back under the pointer.
- **Snapping by keyboard.** `Super+Alt+Left` and `Super+Alt+Right` go to the left and right halves. `Super+Alt+Up` goes from a half to its top quarter, or from nothing to maximized. `Super+Alt+Down` goes back down. The arrow away from the side it is on puts the window back to the rectangle it had.
- **Magnetic edges.** While you move a free window, an edge within 12 px of the usable area's edge, or of another window's edge, sticks to it. While you resize it, the edges you drag do the same.
- **Cascade.** New free windows open centred; each next one 32 px down and right of the last.
- **Memory.** When a free window with an app id closes (not a dialog, not maximized or fullscreen), its size and place are kept, and the next window of the same app opens there, unless a rule says otherwise. This lasts until metator restarts; there is no setting for a file today.
- **Staying on screen.** If a monitor's size changes, or a bar appears, free windows that no longer fit are moved back, and shrunk if too big.

## Maximize, fullscreen, minimize

- **Maximize** (`Super+M`, the title bar button, a double click on the title bar): a free window covers the usable area (the monitor minus the bar); a tiled window's column takes the full width. Again to restore. The window's own size and place are untouched, so leaving the state puts it back exactly.
- **Fullscreen** (`Super+Shift+F`, the window menu, or the program asks): the window covers the whole monitor, above everything. The bar on that monitor hides while it is shown; notifications stay.
- **Minimize** (the button or the menu): the window is hidden and leaves the tiled layout. Bring it back with the switcher (`Alt+Tab` lists minimized windows too) or the overview.

## Always on top, on all workspaces, scratchpad

- **Always on top** (`Super+Shift+T`, or the window menu): the window stays above the others, except fullscreen ones.
- **On all workspaces** (`Super+Shift+A`, or the menu): the window follows you to whichever workspace of its monitor you show. It becomes a free window; tile it again to end this.
- **Scratchpad** (`Super+Shift+minus` puts the focused window away, `Super+S` brings it back): the window is hidden. `Super+S` shows the scratchpad's last window centred on the focused monitor, on top and focused, and hides it again when you press it once more. It is not listed in the switcher or the overview. Tile the window to take it out of the scratchpad.

None of the three can be set from a rule on `main` (the `always_on_top` and `all_workspaces` rule keys are in metator but victi-config does not read them yet).

## Workspaces

- **Per monitor.** Each monitor has its own list of workspaces and shows one.
- **Dynamic.** There is always exactly one empty workspace at the end of the list. An empty workspace anywhere else disappears when you leave it. So numbers change as workspaces come and go.
- **Switching.** `Super+1` to `Super+9` show workspace 1 to 9 of the focused monitor; one past the last shows the empty one. `Super+Page_Up` and `Super+Page_Down` go up and down. `Super+grave` (the key above Tab) goes back to the workspace you were on before. In the bar, a click on a workspace shows it, and the wheel cycles.
- **Moving windows.** `Super+Shift+Page_Up` and `Super+Shift+Page_Down` send the focused window to the workspace above or below, and the view follows. `Super+Ctrl+Page_Up` / `Super+Ctrl+Page_Down` send its whole column. In the overview, drag a window onto a workspace in the strip.
- **Between monitors.** `Super+Alt+Shift+Left` and `Super+Alt+Shift+Right` move the shown workspace, with its windows, to the monitor on that side.
- **Named workspaces.** metator can keep named workspaces that stay when empty, and `metator msg action focus-workspace NAME` shows one. A file cannot name any yet (no setting is read for it), so on `main` this is only for people who patch the code.

## Several monitors

- Each monitor is an output. limen places them left to right unless `limen.toml` gives positions (`[[output]]`, recipe 5). New windows open on the **focused** monitor.
- `Super+Ctrl+Left` and `Super+Ctrl+Right` move focus to the monitor on that side. `Super+Ctrl+Shift+Left` and `Right` send the focused window there.
- A bar shows on every monitor (`[bar] outputs` can limit that).
- Monitors are known by connector name (`DP-1`) and by make, model and serial. Unplug one and its workspaces move to the focused monitor, with their windows; plug it back in and they return, even on another port.
- Per-monitor mode, scale, position, rotation and refresh rate are in `limen.toml`; `wlr-randr` and similar tools also work through `wlr-output-management`.

## The overview

`Super+Tab` shows the windows of the focused monitor's shown workspace (at most 24, minimized ones too) as live, scaled copies on a grid. The desktop behind them is blurred and darkened, and the bar hides. At the bottom a strip shows the workspaces.

| Do this | What happens |
|---|---|
| Arrow keys | Move the selection |
| `Return`, or a click | Pick the window: leave the overview and focus it |
| `Escape`, or a click on nothing | Leave. If you have typed a filter, the first `Escape` clears it |
| `1` to `9`, or a click on the strip | Show that workspace, without leaving |
| Drag a window (more than 8 px) onto a workspace of the strip | Move the window there. Let go anywhere else and it goes back. The shipped scene does not light the workspace you are over |
| Type | Filter the grid to windows whose title or app id contains what you typed (case ignored). While you type, digits and space are text. The shipped overview scene does not show what you have typed; the grid just shrinks |
| Middle click on a window, or `Delete` | Ask the window to close |

With reduced motion the windows jump to the grid and back.

## The switcher

`Alt+Tab` opens a card in the middle of the screen listing the windows of the focused monitor's shown workspace, **most recently used first** (minimized ones too). The one before the focused window is selected. Each row shows a live miniature of the window, its icon, its title and its app id.

While you hold `Alt`, `Tab` and `Shift+Tab` (or `Alt+Shift+Tab`) move the selection. **Let go of `Alt` and the selected window gets the focus** (it is shown again if it was minimized). `Escape` cancels. `Return` or a click picks. If you start the switcher from a script (`metator msg action switcher-next`), no key is held, so it stays open until you press `Return`, `Escape` or click.

## Focus

Focus follows clicks. `follows_mouse` in `[focus]` exists but is unreliable today (chapter 6 and 9). When a window closes, focus goes back to the window you used before it on that workspace. A window with a modal dialog open gives the focus to the dialog.

## The bar

A glass bar on each monitor, top or bottom, 40 px high by default. The default has, left to right:

| Side | Module | What it shows, and what you can do |
|---|---|---|
| Left | `workspaces` | The workspaces: the shown one is lit, occupied ones are marked, urgent ones flag. A click switches; the wheel cycles. |
| Left | (the mode switch) | The window manager's mode. A click switches tiling and stacking. |
| Left | `title` | The focused window's title and app id. |
| Middle | `clock` | The time (`format`) and the date (`show_date`). A click opens a month calendar; Up and Down page through months. |
| Right | `tray` | StatusNotifierItem icons, with their menus. Needs a D-Bus session bus. |
| Right | `network` | The network state, as the kernel sees it. Only shown when it has something to say. |
| Right | `volume` | The sound volume. The wheel changes it; a click mutes. Needs PipeWire or PulseAudio. |
| Right | `battery` | The charge. Only on a machine with a battery. (Not tested with real battery data.) |
| Far right | the bell | Notifications. A click opens the notification centre. |
| Far right | capture mark | A mark for screen capture. It is switched by `victi-shell msg bar capture on` and `off`; the portal does not do that yet, so it does not light up when a program shares your screen. |

A module whose data is missing takes no room, so the same file works on a desktop and a laptop. The list of modules and their order are `modules_left`, `modules_center` and `modules_right` in `shell.toml` (recipe, chapter 6). Hover a module for half a second to see its tooltip.

**The bar from the keyboard**: `Super+B` puts the keyboard on the bar; use the arrow keys, `Enter` and `Escape`. A ring shows where you are.

## Notifications

victi-shell is the notification server (`org.freedesktop.Notifications`). `notify-send hello` is the quickest test.

- Popups are glass cards in the corner `position` names (top right by default), at most `max_visible` at a time, each for `timeout_ms` (5 seconds). The timeout pauses while the pointer is on the card. A card can have buttons for the program's actions.
- Dismiss a card by clicking it, clicking its cross, or swiping it.
- `Super+N` opens the **notification centre**: everything that came, with the **do not disturb** switch and a clear button.
- **Do not disturb**: popups are held and collect in the centre. Critical notifications still show. Switch it in the centre, or:

```
victi-shell msg notifications dnd toggle
victi-shell msg notifications dnd on
victi-shell msg notifications clear
```

`do_not_disturb = true` in `shell.toml` starts a session with it on. The centre's switch changes it for the running session only.

## The launcher

`Super+D` opens a search box over the screen. Type to filter the installed applications (their desktop entries); the ones you use most, and most recently, come first. `Up` and `Down`, `Tab` and `Shift+Tab`, or `Ctrl+N` and `Ctrl+P` choose; `Enter` starts the program; `Escape` closes the launcher. The same key closes it again. Entries that need a terminal (`Terminal=true`) open in `[launcher] terminal` (`foot`).

From a script: `victi-shell msg launcher toggle` (or `open`, `close`).

## The lock screen

`Super+L` locks the screen. A password box on a blurred backdrop shows the clock and date on every monitor. Type your account's password and press `Enter`. `Backspace` deletes a character; `Escape` or `Ctrl+U` clears the field. Caps Lock and the keyboard layout are said on the screen.

- A wrong password clears the field and says so. From the third wrong try in a row, the next try waits 5 seconds, then 10, and so on up to 60.
- `victi-lock --daemon`, which the session starts, also locks after `idle_after` seconds without input (300 by default; 0 never) and before the system suspends (`lock_before_sleep`).
- The password is checked by PAM through the service `victi-lock` (`/etc/pam.d/victi-lock`, installed by `just install /usr`). Where that file is missing, `login` is used.
- The compositor holds the lock: while it is locked, limen draws nothing but the lock and gives input to nothing else. If the lock program crashes, the screen stays locked and black, and the session launcher starts a new lock program at once, which takes over and shows the password box again.

## Screenshots and screen sharing

VictiDE has no screenshot key and no screenshot program of its own. There are two ways:

- **Programs that ask the portal.** A program (a browser's share button, OBS, a screenshot tool that uses `xdg-desktop-portal`) asks `victi-portal`.
  - **Screenshots**: saves a PNG of one monitor (the first one, or the one `source` names) as `Screenshot from YYYY-MM-DD HH-MM-SS.png` (the time is UTC) in `~/Pictures/Screenshots`, and tells the program. An `interactive` screenshot (choose a region) is answered like a plain one. `xdg-desktop-portal` may first show a dialog from `xdg-desktop-portal-gtk` asking whether to allow it.
  - **Screen sharing** (ScreenCast, through PipeWire; whole monitors and single windows, with dmabuf where possible): there is **no picker** yet. What is shared comes from the setting `source`, below. `RemoteDesktop` (remote control) is not done.
- **Command-line tools.** limen serves the standard capture protocols, so tools such as `grim` (screenshots) and `wf-recorder` work against it, according to limen's README. This manual has not tried them.

The portal's own settings are in `~/.config/victi/portal.toml`. This file is **not** part of victi-config: `victi-config check` does not look at it, and a typo makes the portal refuse the file.

```toml
# what a screen cast shares: output[:NAME], window[:APP_ID], comma-separated
source = "output:HDMI-A-1"
screenshot_dir = "~/Pictures/Screenshots"
max_framerate = 60
dmabuf = true
```

The same through the environment: `VICTI_PORTAL_SOURCE`, `VICTI_PORTAL_SCREENSHOT_DIR`, `VICTI_PORTAL_MAX_FRAMERATE`, `VICTI_PORTAL_NO_DMABUF=1`. The file is read when `victi-portal` starts; the project does not say it reloads.

The portal also tells GTK 4 and Qt 6 programs about the colour scheme, accent colour, contrast, reduced motion, font and cursor from `victi.toml` and `limen.toml`, and they follow changes while running.

## Programs that are not Wayland programs

X11 programs run through `xwayland-satellite`, which limen starts. They appear as ordinary windows with VictiDE's frames. `DISPLAY` is set for programs started from the session. `[xwayland] enabled = false` in `limen.toml` turns this off. The project has checked simple programs (`xterm`, `xmessage`, `glxgears`).
