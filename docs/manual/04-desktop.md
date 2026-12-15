# 4. The desktop

This chapter describes what you see and do. Every key named here is in chapter 5, with its action name and the modes it works in. Where a behaviour can be changed, the setting is named and chapter 6 describes it.

## The first login: the welcome tour

The first time you log in, a short tour opens over the desktop once the bar is up: a glass sheet of six pages, about a minute in all. Each page shows one thing in a picture drawn with the desktop's own glass: how windows scroll, tile or stack and how workspaces stack (and lets you pick the mode), how the launcher opens programs, how to choose a look, light or dark and an accent, where in Settings the widgets, the night light and plugins wait, and the three keys worth remembering. The keys it names are your own bindings, read from `metator.toml`.

It changes nothing unless you press something, and everything it changes it changes as Settings would, with an **Undo** beside it: the window mode, the scheme and the accent go through the same interface as Settings; a look is applied with its usual trial (it turns back by itself if one of its parts keeps failing) and **Go back** returns to the look before. Its look cards are the looks installed, as Settings, Appearance lists them (VictiDE's own first, then the ones you installed; up to six cards, and past six a line saying how many more Settings has), a shell look such as Vitreus among them: its card says whose project it is and that it replaces the whole shell. A look that runs logic and that you have not approved asks first, in Settings' usual dialog (what it asks, **Cancel** or **Allow and apply**); the tour steps aside for it and comes back once you have answered, with the look you chose on trial or the one you had. The tour never approves a look itself. Under a shell look the tour stays in VictiDE's own style, so changing to Vitreus and back from the tour keeps it open.

Use it with the keyboard: Left and Right (or Page Up and Page Down) turn the pages (they stop at the last one, which ends with its own button or Enter), Tab and Shift+Tab walk the controls, Enter or Space presses the one with the ring (Enter alone presses the page's main button), Escape skips. On the first two pages Escape asks once before skipping. With a pointer, press the buttons or the dots, or swipe across the sheet. While you try the launcher on the third page the tour steps aside, so the launcher gets your keys; it comes back when the launcher closes (under a look with a launcher of its own, press the tour or its **Back to the tour** button).

It shows on the screen that has the focus, never while the session is locked and never over a full-screen window (it waits until both have ended). Once you finish or skip it, it does not show by itself again; a session that ended while it was open shows it again next time. To see it again:

- the launcher's **Welcome tour**;
- Settings, About, **Welcome tour**: **Open the tour**;
- `victi-shell msg welcome open` (and `close`, `status`, which says whether it is open and whether it was finished, and `reset`, after which the next login shows it again).

To keep it from showing by itself, for example on a machine you set up for someone else who needs no introduction, turn off **Show the welcome tour on the first login** on the same About page, or write `show = false` under `[welcome]` in `shell.toml`. The tour's words are in English for now.

## Windows: three modes

VictiDE has **one switch for the whole system**, with three positions:

- **Scrolling** (the default): the windows of every workspace sit in columns on a strip wider than the screen. A new window opens in a new column to the right, and the strip scrolls; with two windows of half the width each the screen looks split in two, but a third goes past the edge instead of squeezing the others.
- **Tiling**: the windows of a workspace share the screen in the workspace's *layout* (a master window beside a stack, one at a time, a grid, a spiral). They do not overlap and nothing scrolls.
- **Stacking**: windows are free-floating rectangles that overlap, each with a title bar.

`Super+Space` goes to the next one: scrolling, tiling, stacking, scrolling again. The bar's mode button does the same, and says the mode in words when you rest the pointer on it. The change is one animation: every window moves to its new place at once. From a terminal, `metator msg action set-mode tiling` (or `scrolling`, `stacking`) goes straight to one.

Every window keeps **its places**. Its slot is kept while it floats, and the size and position you gave it are kept while it is tiled. Switch back and each window returns to where it was: from tiling back to scrolling, the columns come back as they were (their widths, which windows shared a column, tabs) as long as the same windows are there; from scrolling back to tiling, each workspace finds the layout it had.

A window can also float by itself in scrolling or tiling mode: `Super+F` takes the focused window out of the layout and floats it above the others; again to tile it. Dialogs, and windows that cannot be resized, float by themselves, centred over their parent. Floating windows always stay above the tiled ones.

The mode a session starts in is `mode` in `metator.toml` (the Settings app's Windows page, "Window arrangement"). Writing another mode there switches the running session too.

A `metator.toml` from before 0.3 (VictiDE 0.2.4 and older) said `mode = "tiling"` for scrolling columns, which were then tiling mode's first layout: such a file still means scrolling, without an edit. It means tiling only where its `[layout] default` names another layout, as it did then.

## Layouts

In tiling mode, a layout decides where the tiled windows of **one workspace** go. Each workspace has its own; new workspaces get `[layout] default` (master and stack). Change the focused workspace's layout with `Super+Shift+Space` (next) and `Super+Ctrl+Space` (previous), which go through the five tiling layouts in order, or from a terminal:

```
metator msg action set-layout grid
metator msg action next-layout
```

The layout keys do nothing in scrolling and stacking mode: no key turns a scrolling workspace into tiles by accident. `set-layout` with a name is a choice of the mode as well: `set-layout grid` switches to tiling mode with the grid on the focused workspace, and `set-layout columns` switches to scrolling mode.

The tiling layout names are `master-stack`, `monocle`, `grid`, `spiral`, `dwindle`. When a workspace changes layout, its tiled windows go along in the same order with the same window active; going back to a layout finds what only it knew (a ratio you changed) again.

The gap between windows and from the screen edge is `gap` and `outer_gap` in `[columns]` of `metator.toml`, for every layout. The other layout settings are in the file too: `[layout]` (which tiling layout new workspaces get, and which layouts the cycle visits), `[layout.master_stack]` (the master area's share, the number of masters, the side), `[layout.spiral]` (the split ratio) and `[columns]` (scrolling mode's width, centring, the preset widths). Chapter 6 has them all; they apply live. A workspace that exists keeps the layout it has when you change `[layout] default`.

### Scrolling columns (scrolling mode)

The default mode. Windows sit in columns on a strip that is wider than the screen. The strip scrolls so that the focused column is in view; there is no scrollbar. On a touchpad, three fingers move the strip (see "Touchpad gestures").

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
- `Super+W` shows a column's windows as tabs: one window shown at the size of the column, the others hidden; `Super+Up` and `Super+Down` go from tab to tab. The shown window gets a title bar that is split into one tab for each window of the column (the shipped frame scene draws it); a click on a tab shows that window. `Super+C` scrolls the focused column to the middle.
- `Super+M` maximizes: the column takes the full width of the strip; its neighbours stay one column away.
- `Super+Home` / `Super+End` focus the first and last column; `Super+Ctrl+Home` / `Super+Ctrl+End` move the focused column there. `Super+Ctrl+F` widens the focused column into the room the other columns on screen leave, `Super+Ctrl+C` centres the columns shown whole together, `Super+Ctrl+R` gives the windows of a column equal heights again.
- `Super+Shift+V` goes between the floating windows and the tiled ones (the arrow keys stay among the tiled ones).
- A window that opens next to the focused column and closes again before you move elsewhere gives the view back: the strip shows what it showed before it opened.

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

The layout keys (`Super+Shift+Left`, `Super+[` ... `Super+C`, `Super+I`, `Super+O` and the others of "Arranging tiled windows" in chapter 5) do nothing in stacking mode, and nothing on a floating window; the column keys (`Super+[`, `Super+W`, `Super+R` ...) act in scrolling mode only, the master keys (`Super+I`, `Super+O`) in tiling mode only. `Super+Left` and the other focus keys then go to the nearest window in that direction.

## Frames

metator draws a frame round each window: a border, and sometimes a title bar. The frame is part of the window's box. It is drawn by the shell's `wm/frame` scene, in the accent colour for the focused window.

| Window | Frame |
|---|---|
| Tiled, `tiled = "border"` (the default) | A 2 px border that is lit when the window has focus. |
| Tiled, `tiled = "title"` | Border and title bar. |
| Floating, or any window in stacking mode | Border and title bar. |
| Maximized | The frame stays, with square corners: a free window keeps its title bar (the frame is part of the box that fills the usable area), so there is always something to double click or drag. |
| Fullscreen | None. |

A window that would rather draw its own title bar (many GTK programs) is left alone as a free window, unless a `[[frames.rules]]` entry says `frame = true` for it. A tiled window of that kind keeps its own bar and still gets the border round it, so that focus looks the same everywhere. A window that can only draw its own decorations cannot be given a frame at all. `frame = false` in a rule removes the frame; `enabled = false` in `[frames]` removes every frame (recipe 11).

The title bar has the title and, by default, three buttons on the right: **minimize**, **maximize** and **close**. `buttons = "close:minimize,maximize"` puts the close button on the left instead (`LEFT:RIGHT`). The bar's height is `title_height`.

On the title bar:

- A **double click** maximizes, or restores.
- A **drag** moves the window. It starts after the pointer has moved 4 px, so a double click is not mistaken for a drag.
- A **right click** opens the window menu.
- The window's edges and corners, and an 8 px strip outside the frame, **resize** it. The cursor changes over them.

A window that wants your attention (it asks for focus on another workspace, or rings the terminal bell while unfocused) gets a frame outline in the warning colour, a dot in the switcher and a ring in the overview.

### The window menu

A right click on a title bar. It lists, for that window: Minimize; Maximize or Restore; Fullscreen; Float or Tile (in scrolling and tiling mode); Move to workspace above and Move to workspace below (when there is one); Always on top or Not always on top; On all workspaces or Only on this workspace; and Close. Use Up, Down, Home, End, Return and Escape, or the pointer.

## Moving and resizing

### With the pointer

Hold `Super` and drag with the **left** button to move the window under the pointer, or with the **right** button to resize it. Those are the default pointer bindings (`[[pointer_bindings]]`, chapter 6). A window's own title bar and edges also work.

- **A free window** (stacking mode or floating) follows the pointer exactly and lands where you drop it, on the monitor under the pointer. Resizing takes the edge or corner nearest where you grabbed (the outer thirds take that edge, the middle takes the nearest corner), within the window's size hints and at least 32 by 32.
- **A tiled window** is lifted out of its slot while you drag, and a hint shows where it would land: between two columns, in a column, or in another layout's cell. Drop it and it flies into place, also on another workspace or monitor. Resizing a tiled window changes its column's width (move sideways) and its share of the column's height (move up or down).

### With the keyboard

Focus, move, grow and shrink keys are in chapter 5. For free windows, `Super+Alt+Arrow` snaps (below).

## Snapping, magnetic edges, and memory (free windows)

These apply to free windows: stacking mode and floating windows. The numbers below are the defaults of `[stacking]` in `metator.toml` (`snap`, `snap_edge`, `snap_corner`, `magnet`, `remember`, `state_file`, chapter 6) and change live.

- **Snapping by dragging.** Drag a free window until the pointer is within 8 px of the left or right edge of its monitor: it takes that half of the usable area. In the top or bottom quarter of the edge's height, it takes a quarter (a corner). At the top edge it maximizes. A hint shows the zone while you are in it. Drag it away and it takes its old size back under the pointer.
- **Snapping by keyboard.** `Super+Alt+Left` and `Super+Alt+Right` go to the left and right halves. `Super+Alt+Up` goes from a half to its top quarter, or from nothing to maximized. `Super+Alt+Down` goes back down. The arrow away from the side it is on puts the window back to the rectangle it had.
- **Magnetic edges.** While you move a free window, an edge within 12 px of the usable area's edge, or of another window's edge, sticks to it. While you resize it, the edges you drag do the same.
- **Cascade.** New free windows open centred; each next one 32 px down and right of the last.
- **Memory.** When a free window with an app id closes (not a dialog, not maximized or fullscreen), its size and place are kept, and the next window of the same app opens there, unless a rule says otherwise. This lasts until metator restarts, unless `state_file` in `[stacking]` (or the environment variable `METATOR_STATE_FILE`) names a file to keep them in. `remember = false` turns it off.
- **Staying on screen.** If a monitor's size changes, or a bar appears, free windows that no longer fit are moved back, and shrunk if too big.

## Maximize, fullscreen, minimize

- **Maximize** (`Super+M`, the title bar button, a double click on the title bar): a free window covers the usable area (the monitor minus the bar); a tiled window's column takes the full width. Again to restore. The window's own size and place are untouched, so leaving the state puts it back exactly.
- **Fullscreen** (`Super+Shift+F`, the window menu, or the program asks): while it has the focus, the window covers the whole monitor, above everything; the bar (and the dock) on that monitor hide, notifications stay. Go to another window (the focus keys, `Alt+Tab`, the overview, the dock) and the fullscreen window stays fullscreen in its own place, below the other windows, with the bar back; in scrolling columns it stays a column the width of the screen. Come back to it and it covers the monitor again. It leaves fullscreen by itself only when the window you go to has nowhere else to be seen: a window of its own column, or any window when the fullscreen one is free (floating, or stacking mode).
- **Minimize** (the button or the menu): the window is hidden and leaves the tiled layout. Bring it back with the switcher (`Alt+Tab` lists minimized windows too) or the overview.

## Always on top, on all workspaces, scratchpad

- **Always on top** (`Super+Shift+T`, or the window menu): the window stays above the others, except fullscreen ones.
- **On all workspaces** (`Super+Shift+A`, or the menu): the window follows you to whichever workspace of its monitor you show. It becomes a free window; tile it again to end this.
- **Scratchpad** (`Super+Shift+minus` puts the focused window away, `Super+S` brings it back): the window is hidden. `Super+S` shows the scratchpad's last window centred on the focused monitor, on top and focused, and hides it again when you press it once more. It is not listed in the switcher or the overview. Tile the window to take it out of the scratchpad.

A rule can set the first two when a window opens (`always_on_top = true`, `all_workspaces = true`, chapter 6.7), and a rule can also open a window snapped (`snap = "left"` and the other zones).

## Workspaces

- **Per monitor.** Each monitor has its own list of workspaces and shows one.
- **Dynamic.** There is always exactly one empty workspace at the end of the list. An empty workspace anywhere else disappears when you leave it. So numbers change as workspaces come and go.
- **Switching.** `Super+1` to `Super+9` show workspace 1 to 9 of the focused monitor; one past the last shows the empty one. `Super+Page_Up` and `Super+Page_Down` go up and down. `Super+grave` (the key above Tab) goes back to the workspace you were on before. In the bar, a click on a workspace shows it, and the wheel cycles. On a touchpad, three fingers up and down switch ("Touchpad gestures").
- **How a switch looks.** The windows of the workspace you leave and of the one you go to move as one sheet, up or down in the direction of the list (the next workspace comes up from below), with the spring of the look; the bar, panels, the wallpaper and windows on all workspaces stay still, and only the monitor that switches moves. A second switch on the way turns the sheet round from where it is. `[motion] workspace` in limen.toml chooses a slide (the default), a fade or none (Settings, Appearance, Motion, "Switching workspace"); with reduced motion the switch is at once.
- **Moving windows.** `Super+Shift+Page_Up` and `Super+Shift+Page_Down` send the focused window to the workspace above or below, and the view follows. `Super+Ctrl+Page_Up` / `Super+Ctrl+Page_Down` send its whole column. In the overview, drag a window onto a workspace in the strip.
- **Between monitors.** `Super+Alt+Shift+Left` and `Super+Alt+Shift+Right` move the shown workspace, with its windows, to the monitor on that side.
- **Named workspaces.** `[[workspaces]]` in `metator.toml` names workspaces that stay when empty, each on a monitor of your choice and with a layout of its own if you like. A binding of `focus-workspace` with `workspace = "name"`, or `metator msg action focus-workspace NAME`, shows one. A name is a word, not a number.
- **Fixed workspaces instead.** `[fixed_workspaces] count = 10` in `metator.toml` (or Settings, Windows, Workspaces) gives the whole desktop exactly ten workspaces, numbered 1 to 10 across all monitors, as Hyprland numbers them: each lives on one monitor, empty ones stay, and `Super+3` always shows workspace 3, wherever it is, and moves the focus to its monitor. At login the first monitor has them all; a second monitor takes the lowest-numbered empty one no monitor shows (the lowest-numbered empty one; with ten, an empty desktop and two monitors: 2), and gives it back when unplugged. Named workspaces then name the numbered ones in order. Reordering workspaces does nothing, since the numbers are the order. `count = 0` (the default) is the dynamic workspaces above. Recipe 20.
- **A window to a workspace without following it**: `metator msg action move-window-to-workspace 3 --window ID` (the window's `id` from `metator msg state`; `id:K` for a workspace by its `id`, `--follow` to go along).

## Several monitors

- Each monitor is an output. limen places them left to right unless `limen.toml` gives positions (`[[output]]`, recipe 5). New windows open on the **focused** monitor.
- One monitor is the **primary** one: where a window goes before metator has placed it, and where the session starts (the first workspace). It is the monitor whose `[[output]]` says `primary = true`, else the one at the origin of the layout (0, 0). The Settings app's Displays page sets it.
- **What you open goes where you are:** the launcher, the session menu, the clipboard history, the player, the notification centre (`Super+N`) and the screenshot tool (`Print`; a whole-monitor screenshot, `Shift+Print`, takes that monitor too) open on the monitor the **mouse pointer** is on, even when the window with the keyboard focus is on another monitor (the launcher then takes the keyboard). The pointer's place is the one metator last heard from limen: pressing a key such as `Super+D` tells it, so a key always opens things under the pointer; `victi-shell msg …` from a script uses where the pointer was at the last change of windows or focus. Before metator knows where the pointer is, they open on the monitor with the focus. A bar's own buttons open things on that bar's monitor instead: the power button the session menu, the bell the notification centre. `victi-shell msg launcher toggle OUTPUT` opens the launcher on a named monitor.
- **What appears by itself stays on the primary monitor:** notification popups and the on-screen display. Changing the primary monitor applies to what shows next; popups already showing stay.
- A workspace's scrolling strip stays on its own monitor: columns scrolled out of one monitor's edge are not drawn on its neighbour.
- `Super+Ctrl+Left` and `Super+Ctrl+Right` move focus to the monitor on that side. `Super+Ctrl+Shift+Left` and `Right` send the focused window there. Monitors above, below, next and previous, and by name, have actions without a default key (chapter 6, section 6.3).
- A bar shows on every monitor (`[bar] outputs` can limit that).
- Monitors are known by connector name (`DP-1`) and by make, model and serial. Unplug one and its workspaces move to the focused monitor, with their windows; plug it back in and they return, even on another port.
- Per-monitor mode, scale, position, rotation and refresh rate are in `limen.toml`; `wlr-randr` and similar tools also work through `wlr-output-management`.

## Touchpad gestures

Three and four fingers on a touchpad do these things. They are fixed: `metator.toml` has no setting for them, and there is no pinch or hold gesture.

| Gesture | What it does |
|---|---|
| Three fingers, left or right | In scrolling columns, the strip follows your fingers (past either end it is held back, like a rubber band). When you lift them, the strip comes to rest on a column's edge or centre, the one nearest to where your speed would carry it, and the last column it shows whole in the direction you swiped takes the focus. In the other layouts and in stacking mode nothing follows the fingers: a swipe of 80 px, or a shorter one released at 600 px/s or faster, focuses the window on the side your fingers bring in (fingers to the right: the window on the left). |
| Three fingers, up or down | Show the workspace below (swipe up: the content follows your fingers) or above. |
| Four fingers, up or down | Up opens the overview of the focused monitor; down closes it. |

A swipe's direction is decided after the fingers have moved 16 px and stays. If a finger is added or lifted, the gesture is cancelled and does nothing (a strip it moved springs back). While the overview or the switcher is open, three fingers do nothing. Gestures act on the monitor with the focus, as the keys do, not on the one under the pointer. A gesture that starts while the strip is still moving starts from where the strip is heading, so the view may jump there first. The project tests the gestures against limen with simulated input; no real touchpad is among the hardware it reports having tried (chapter 1).

## Hot corners

A **hot corner** runs something when you rest the mouse pointer in a corner of a monitor: the overview, the launcher, any action a shortcut can run. One is set up by default: the top-left corner opens the overview (Settings, Windows, Overview, "Hot corner"; `[overview] hot_corner`). The others you set up yourself. Settings, Windows, "Hot corners" sets them (each of the four corners: an action from a list, or a command of your own, its delay, and whether it works over a fullscreen window), or `metator.toml`:

```toml metator.toml
[[hot_corners.corner]]
corner = "top-left"
action = "toggle-overview"

[[hot_corners.corner]]
corner = "bottom-right"
action = "spawn"
command = ["victi-shell", "msg", "launcher", "toggle"]
```

- **Rest, not touch.** The corner runs when the pointer has stayed in it for a moment (200 ms; `[hot_corners] delay`, or `delay` on one corner), and once: rest there as long as you like, nothing more happens. Move away and come back to run it again.
- **Not by accident.** Nothing runs while you hold a mouse button (dragging a file or a window into the corner), while a menu or the launcher has the pointer, while a game has locked or confined the pointer, at the lock screen, or while the switcher or a window's menu is open. Something that happens while the pointer waits in the corner cancels it until you leave and come back. The pointer starts in the top-left corner when the session starts: a corner it is in then (or when the window manager starts again) runs nothing until you leave and come back.
- **Games and films.** Over a fullscreen window a corner does nothing, so a game that needs the corner of the screen keeps it. `in_fullscreen = true` on a corner makes it work there too.
- **Between two monitors.** Where two monitors meet (side by side: the right corners of the left monitor touch the left corners of the right one), the pointer crosses the corner on its way to the other monitor, so those corners do nothing unless the corner says `inner = true`. With it, the corner is the last column of pixels before the other monitor: stop the pointer there, just under the top edge (or above the bottom edge), and wait. Crossing over at any normal speed runs nothing. The outer corners (the far left and far right ones) are the easy ones: push the pointer into them.
- **One monitor or all.** A corner runs on every monitor unless it says `on_output = "DP-1"`; a monitor's own entry wins over one for every monitor.
- `metator msg corners` shows where the corners are and which ran last; `metator msg corner trigger DP-1 top-left` runs one without the mouse.

## The overview

The overview shows **every workspace at once**. The whole screen zooms out: each workspace shrinks to half its size (Settings, Windows, Overview, "Zoom"), and they stand one below the other with a gap between them, the one you were on in the middle and the empty one at the end too, each with its number (or its name) above it. Behind them is your wallpaper, blurred and darkened a little so the workspaces stand out. The bar stays as it is, at full size, and you can use it.

Open it with `Super+Tab`, by resting the pointer in the **top-left corner** of a monitor, with a **four-finger swipe up** on a touchpad, or from a shell look's own button (Vitreus's overview button opens this one). The swipe follows your fingers: lift them past half way, or flick, and it opens; less, and it springs back. Leave it with `Super+Tab` again, `Escape`, `Return`, by typing, by clicking, from the corner again or with a four-finger swipe down.

What you see are the windows themselves, live, exactly where they are: a video keeps playing, a terminal keeps scrolling. In the scrolling layout a workspace is its whole row of columns, and the columns that were off the screen are there beside it, past the edges.

| Do this | What happens |
|---|---|
| `Left`, `Right` | The window beside the focused one (in the scrolling layout the next column, which the row scrolls to) |
| `Up`, `Down` | The window above or below, then the workspace above or below |
| `Home`, `End` | The first or last column |
| Your own shortcuts (`Super+Up`, `Super+Shift+Down`, ...) | Work as outside: the overview shows what they did |
| The mouse wheel, or two fingers up and down | The workspace above or below |
| Sideways: a wheel tilted, two fingers left and right | Along the row of the workspace |
| Click a window | Focus it and leave |
| Click an empty part of a workspace | Show that workspace and leave |
| Click between or beside the workspaces | Leave |
| Drag a window (more than 8 px) onto another workspace | Move it there, where you let go: between two columns, or in a column, where the accent bar shows; a floating window lands where you let go of it |
| Drag a window within its own workspace | Move it to another place in its layout, as the accent bar shows; a floating window to the place you let go of it |
| Drag a window into the gap between two workspaces | A new workspace there, with the window. Not with fixed workspaces (`[fixed_workspaces]`), where there are no new ones |
| `Escape`, `Return`, `Space`, or any text | Leave |

The overview looks like the look you use: VictiDE's own has frosted glass panels and an accent ring round the focused window; Planum has flat panels with square corners and solid labels; a shell look's has its own colours and corners. The darkening and the blur are the look's, unless Settings, Windows, Overview, "Dim and blur" is set to your own, with "Backdrop dim" and "Backdrop blur" (0 leaves the wallpaper as it is). With no wallpaper, or "Wallpaper behind" off, a plain colour of the light or dark scheme is behind.

- **In every mode.** Tiling and stacking show the same overview. Between workspaces you can drag any window. Within a workspace: a tiled window goes to the place in its layout the bar shows (in the scrolling layout, a column or a place in one; in a tiling layout, a place in its order); a floating or stacking window to the point you let it go.
- **What is not shown.** Minimized windows and the scratchpad's stay hidden (the switcher and the dock bring them back). A secret or protected window (a password prompt) is shown just as it is on the screen; nothing takes a picture of any window, so nothing new can read one.
- **Motion.** With reduced motion (Settings, Accessibility) the windows jump and the overview fades in and out; with animations off it is there at once. While the screen is locked nothing opens it, and locking closes it.
- **The dock's "Show All Windows".** One program's windows on a grid, as before: arrow keys and `Return` pick, `Escape` leaves, typing filters.

## The switcher

`Alt+Tab` opens a card in the middle of the screen listing the windows of the focused monitor's shown workspace, **most recently used first** (minimized ones too). The one before the focused window is selected. Each row shows a live miniature of the window, its icon, its title and its app id. A look may show the windows as a row of cards instead (Vitrum does): each card has the window's live miniature, its icon and the number of its workspace, the selected card is tinted with the accent colour, and its title is written under the row. On a card, a secret window (a password manager, a password prompt, a window a rule marks `secret`) shows a plain plate where its miniature would be.

While you hold `Alt`, `Tab` and `Shift+Tab` (or `Alt+Shift+Tab`) move the selection. **Let go of `Alt` and the selected window gets the focus** (it is shown again if it was minimized). `Escape` cancels. `Return` or a click picks. If you start the switcher from a script (`metator msg action switcher-next`), no key is held, so it stays open until you press `Return`, `Escape` or click.

## Focus

Focus follows clicks. `follows_mouse` in `[focus]` exists but is unreliable today (chapter 6 and 9). With `warp_pointer = true` in `[focus]` (Settings, Windows, Focus: *Pointer follows the keyboard focus*), a shortcut that focuses another window takes the pointer to the middle of that window, on another monitor too; a click, the dock or the bar never move it, and nothing moves it while the screen is locked, during a drag or in a game that holds the pointer. When a window closes, focus goes back to the window you used before it on that workspace. A window with a modal dialog open gives the focus to the dialog.

## Keyboard layouts

The layouts are the ones in `[input.keyboard] layout` of `limen.toml` (recipe 1; the Settings app's Keyboard page edits them). You can switch in these ways:

- An xkb option such as `grp:alt_shift_toggle` in `limen.toml`: limen switches on that key itself.
- A key for the `switch-layout` action. No key is bound to it by default (the xkb options already switch). Give one a `[[bindings]]` entry with `action = "switch-layout"` and `keyboard_layout = "next"` (the default) or a layout's number from 0; the Shortcuts page of the Settings app lists it. Remember that your own `[[bindings]]` list replaces the default keys (chapter 5). From a terminal: `metator msg action switch-layout next`.
- A click on the layout in the bar, which switches to the next one. The bar shows the active layout's short name only while there is more than one layout.

Whatever way you switch, the on-screen display shows the new layout's name for a moment, and the lock and login screens say the active layout. Key bindings stay on the keys of the first layout (chapter 5). Caps Lock and Num Lock are not shown on screen by themselves (see "The on-screen display").

## The bar

Floating islands of glass on each monitor, top or bottom: rounded pieces 30 px high by default (`[bar] height`), 8 px from the edge and from each other, so the bar keeps 46 px of the screen from the windows. The modules of each side share an island, the window title has its own, and so do the capture mark and the power button; an island grows and shrinks with what it holds, and what is on in it (the shown workspace, an open calendar, the night light) is lit: lighter, frostier glass with a soft light of the accent colour under it. What opens from the bar (the calendar, a tray icon's menu, a tooltip) flows out of its island: a short neck grows, then the sheet widens and swells, one piece of glass with the island. One is open at a time; a click anywhere else, or `Escape`, closes it, and the click does nothing more. With reduced motion it appears at once. On a compositor other than limen the sheet is its own piece under the island. The default has, left to right:

| Side | Module | What it shows, and what you can do |
|---|---|---|
| Left | `workspaces` | The workspaces, as small marks: the shown one is wider and lit, occupied ones brighter, urgent ones in the warning colour. A click switches; the wheel cycles. |
| Left | (the mode switch) | The window manager's mode, as a glyph: columns with one more on the right (scrolling), a master beside a stack (tiling), windows over each other (stacking). Resting the pointer on it names the mode in words. A click goes to the next mode, as `Super+Space` does. |
| Left | `title` | The focused window's title and app id, in an island of its own. |
| Middle | `clock` | The time (`format`) and the date (`show_date`). A click hangs a month calendar under it; Up and Down page through months. |
| Right | `tray` | StatusNotifierItem icons, with their menus. Needs a D-Bus session bus. |
| Right | `night_light` | The night light's switch: a moon, lit and with its stars in the accent colour while the screen is warmed. A click turns it on or off until the next scheduled change; the tooltip says what it does and until when. Takes no room where no monitor takes gamma ramps (see "The night light"). |
| Right | `network` | The connection: wired, Wi-Fi (its strength), offline or airplane mode. A click drops the network's sheet (below). Only shown when it has something to say. |
| Right, beside `network` | Bluetooth | Bluetooth's rune (with its arcs while a device is connected, struck through while the adapter is off), only on a machine with an adapter. A click drops Bluetooth's sheet. It goes in the network's island; it is not one of the `modules_` lists. |
| Right, beside `network` | updates | An arrow and the number of pending updates, only while `[updates] check` is on and there are some (see "Updates"). A click drops the updates' sheet. |
| Right | `volume` | The sound volume. The wheel changes it; a click mutes. Needs PipeWire or PulseAudio. |
| Right | `battery` | The charge, on a machine with a battery; the power mode's glyph (a leaf, scales, a gauge) on one without a battery but with power-profiles-daemon. A click drops the power sheet. Takes no room with neither. (Not tested with real battery data.) |
| Right, at the end | the keyboard layout | The active layout's short name (`EN`, `RU`), only while `limen.toml` has more than one layout. A click switches to the next layout; the tooltip gives its full name. It is not one of the `modules_` lists: it takes no room with one layout. |
| Right, at the end | the bell | Notifications. A click opens the notification centre. |
| Before the right island | the power button | In an island of its own: a click opens the session menu (lock, log out, suspend, restart, power off). |
| Before the right island | capture mark | In an island of its own, only while something captures the screen or a window: the compositor counts every capture, whatever program takes it, and the mark stays a few seconds after one ends, so a screenshot shows it too ("Screen sharing", below). |

**The status island's sheets.** The network's, Bluetooth's and the battery's modules drop sheets as the clock drops its calendar:

- **Network**: Wi-Fi's switch; the connection in use; the networks in range, the strongest first, each with its strength, a padlock when it needs a password, a tick on the one in use and "Saved" on one this computer knows (the sheet asks for a scan only while it is open); a click joins one: a saved network as it was saved, an open one at once, a new secured one by asking its password in the network dialog (below, "Networks and Bluetooth"); airplane mode; what did not work ("No password was given, or it was wrong"); **Network settings…**, which opens Settings on its Network page.
- **Bluetooth**: the adapter's switch; the paired devices, the connected first, with their kind and battery; a click connects one, or disconnects it if it is connected; **Bluetooth settings…** (pairing new devices is there).
- **Power**: the battery's charge and whether it charges, when there is one; the power mode, three tiles: Power saver, Balanced, Performance (power-profiles-daemon; one the machine does not offer is dimmed), with why performance is held back ("the computer is on a lap", "too hot") and which program holds a mode; **Power settings…** (Settings, Lock & power). Without power-profiles-daemon there are no tiles.
- **Updates**: see "Updates".

From the keyboard: Up and Down move between a sheet's rows, `Enter` presses one, Left and Right choose the power mode beside, `Escape` closes.

A module whose data is missing takes no room, so the same file works on a desktop and a laptop. The list of modules and their order are `modules_left`, `modules_center` and `modules_right` in `shell.toml` (recipe, chapter 6). Hover a module for half a second to see its tooltip.

**The bar from the keyboard**: `Super+B` puts the keyboard on the bar; use the arrow keys, `Enter` and `Escape`. A ring shows where you are.

## The dock

A glass strip at the bottom middle of every monitor (`[dock] outputs`). Left to right: the **applications button** (a grid; it opens the launcher on that monitor), the programs **kept in the dock** (`[dock] pinned`, in that order), a thin line, and the programs **running on that monitor** that are not kept, in the order they started. Each program is one icon, whatever number of windows it has; under a running one, a short mark, and a wider one shading from the accent colour to its second hue for the program with the focus (how many windows it has is said to screen readers: "running, 3 windows"). A program without a desktop entry gets a plain window icon and its app id as its name.

- **Click** a program that is not running to start it; its window opens on this monitor. Click a running one to go to its window you used last on this monitor (its workspace is shown, a minimized window comes back); click again, with several windows, for the next one. **Middle-click** for a new window.
- **Right-click** for its menu: its windows (click one to go to it), **Options ▸** (**Keep in Dock** or **Remove from Dock**, and **Open at Login**, which starts the program with the session through `~/.config/autostart`), **Show All Windows**, **Minimize All Windows** (in stacking mode only) and **Quit**. A program that is not running has **Open** and **Options**.
- **Quit** asks each window of the program to close, on every monitor, as its close button would, so a program may ask whether to save. Once all its windows have gone, a program that is still running (one that stays in the tray, such as a messenger) is sent SIGTERM, and its tray icon goes with it. If a window is still open after a few seconds (the program is asking you something), nothing more happens: a program is never ended while it asks. X11 programs and sandboxed ones (Flatpak) only have their windows closed.
- **Hiding.** The dock takes no room from the windows. With `hide = "under-windows"` (the default) it is there on an empty desktop and slides below the edge when a window covers it, which with tiled windows is most of the time; hold the pointer at the bottom edge of the screen, under where the dock is, to bring it up; it goes again shortly after the pointer leaves it. `hide = "always"`: only at the edge. `hide = "never"`: always there, and windows leave its strip free. A full-screen window hides it while it covers the monitor (while it has the focus).
- **Magnification**: the icons near the pointer grow, the one under it most (`magnification`, 1.4; 1.0 turns it off, and so does reduced motion). On a monitor too narrow for every icon, the icons get smaller, down to 24 px, and then the last ones are left out.
- **From the keyboard**: `victi-shell msg dock focus` puts the keyboard on the dock of the focused monitor (bind it to a key as for the bar); `Left` and `Right` move, `Enter` presses, `Up` opens the menu (in it: `Up`, `Down`, `Right` into Options, `Left` back, `Enter`, `Escape`), `Escape` leaves.
- **Reordering** the kept programs: in Settings (Bar & notifications, Dock), or `victi-shell msg dock move ID PLACE`. Dragging icons along the dock is not supported.

```
victi-shell msg dock pin firefox
victi-shell msg dock unpin firefox
victi-shell msg dock autostart foot on
```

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

`Super+D` opens a search box over the screen. Type to filter the installed applications (their desktop entries); the ones you use most, and most recently, come first. `Up` and `Down`, `Tab` and `Shift+Tab`, or `Ctrl+N` and `Ctrl+P` choose; `Enter` starts the program; `Escape` closes the launcher. The same key closes it again. Entries that need a terminal (`Terminal=true`) open in the default terminal (see "Default applications" below), or in `[launcher] terminal` when it names a program.

From a script: `victi-shell msg launcher toggle` (or `open`, `close`).

### Finding files

Typing in the launcher also finds **files by their names** (never by what is in them), in a section below the applications: two letters or more, each word in the name (or in a folder above it, as long as one word is in the name). Each row shows a sign for the kind of file, the name with what you typed lit, the folder it is in (`~` is your home folder; a long one is cut in the middle) and when it was last changed. The best matches come first; files changed lately, files you opened from the launcher before, and files nearer the top of their folder rise.

- `Enter` opens the chosen file in the default application for its type (Settings, Default apps). Nothing found is ever run as a program: a desktop entry (`.desktop`) or a script opens in your text editor, and a program is shown in its folder instead.
- `Ctrl+Enter` (or `Ctrl+O`) shows the file in your file manager (Files, Dolphin and others that offer it; otherwise its folder opens). `Ctrl+C` copies its full path (it goes into the clipboard history too) when nothing is selected in the search box; `Alt+C` does the same. What opens comes to the front, like a program started from the launcher.
- Typing a path, starting with `/` or `~/`, lists what is in that folder that starts with what follows the last `/` (folders first; hidden ones only after a dot); `Tab` takes the chosen one into the box, so you can go on typing.

**What is searched.** By default: your own folders (Desktop, Documents, Downloads, Music, Pictures, Videos, wherever `~/.config/user-dirs.dirs` puts them) all the way down, and your home folder itself two levels down. Left out: hidden files and folders (names starting with a dot), build, version control and cache folders (`node_modules`, `target`, `.git`, `__pycache__`, `venv`, `cache`…), compiled and temporary files (`*.pyc`, `*.o`, `*.swp`, `*~`, `*.part`…), and any folder holding a file named `.noindex` (make one to keep a folder out: `touch ~/Private/.noindex`). Symbolic links are listed but never followed; other disks and network folders are not entered unless you add them. Settings, **Bar & notifications**, "Files in the launcher" and "File index", or `[launcher.files]` in `shell.toml` (chapter 6): turn it off, add folders, show hidden files, change what is left out, ask `plocate` too.

**What it keeps, and where.** The shell keeps a list of the names (not the contents) in memory and in `~/.cache/victi-shell/files.idx`, a file only you can read; nothing leaves your computer. It follows changes as they happen (the kernel tells it), so a file you save or rename is found by its new name at once, and does nothing while nothing changes. The first time, and after a change of folders, it reads the folders at the lowest priority (a million files take a few seconds); at the next login it reads only the folders that changed meanwhile. It waits while the battery is below 20 % or a window is full screen. With it turned off, there is no list and no file. `victi-shell msg files status` says how many files it knows, `victi-shell msg files rebuild` reads everything again (Settings has a button for it).

- **Limits.** At most 500 000 files and folders by default (`max_files`; about 45 bytes of memory each). A folder past the system's limit of folders followed (`fs.inotify.max_user_watches`, half of it at most, 100 000 at most) is looked at again when the launcher opens, at most every ten minutes. A user folder made after the session started is searched (beyond the home folder's two levels) from the next login or a rebuild.

## Default applications

Which program opens a web link, a `mailto:` link, a folder, a text file, a picture, a film, music, a PDF or an archive, and which terminal opens, is not a VictiDE setting: it is the freedesktop.org standard every program follows, so the choice holds for all of them (GTK and Qt programs, links opened through the portal, `xdg-open`, VictiDE's own parts).

- **Choosing.** The Settings app's **Default apps** page (`victi-settings --page default-apps`) has a row for each: Web browser, Mail, Calendar, File manager, Terminal, Text editor, Document viewer, Archive manager, Image viewer, Video player, Music player. Each lists the installed programs that open that kind of file (their desktop entries say so), with their icons; "None installed" when there is none. A default that names a program no longer installed is said under the row, with the one used instead.
- **Where it is written.** `~/.config/mimeapps.list`, `[Default Applications]`: for every type of the kind (the browser gets `x-scheme-handler/http` and `https`, `text/html`, `x-scheme-handler/about` and `unknown`; the image viewer every picture type it opens; …). The rest of the file is kept as it was. The terminal is the first line of `~/.config/xdg-terminals.list` (the proposed xdg-terminal-exec standard). You can edit both files by hand; the page reads them each time it is shown. Files under `/etc` and `/usr` are never written. The session names the desktop `victi:X-victi`, so `~/.config/victi-mimeapps.list` and `~/.config/victi-xdg-terminals.list`, if you make them, win over the plain files for VictiDE only; Settings changes the lines they already have.
- **What follows it in VictiDE.** `Super+Return` runs `victi-shell terminal`, which opens the default terminal (foot when none is chosen and foot is installed, else another installed terminal); the launcher's and the dock's entries that run in a terminal open in it; a screenshot's Open opens the default image viewer; Settings opens its files in the default text editor and folders in the default file manager.
- **Overrides.** `[launcher] terminal` in `shell.toml` still names a program for terminal entries; a `Super+Return` binding of your own runs what it says (recipe 4).

## Networks and Bluetooth

VictiDE runs no network daemon of its own: NetworkManager and BlueZ (bluetoothd) do the work, as on any desktop, and VictiDE's parts speak to them over D-Bus.

- **Settings.** The **Network** page (`victi-settings --page network`) has airplane mode; Wi-Fi (the switch, the networks in range with their strength and whether they ask for a password, joining one by Enter on it, a hidden one by its name); the wired devices (connect, disconnect, the link speed); the VPNs and WireGuard tunnels (up and down, and **Import a VPN from a file**: a WireGuard `.conf` as wg-quick reads it, or an OpenVPN `.ovpn` when NetworkManager's OpenVPN plugin, `networkmanager-openvpn`, is installed); and every saved connection, whose sheet shows what it has in effect (addresses, gateway, DNS, link speed) and changes its IPv4 and IPv6 method, addresses and DNS servers, whether it is metered, whether it connects by itself, or forgets it. The **Bluetooth** page (`--page bluetooth`) has the adapter's switch, whether other devices can see it, the paired devices (connected or not, their battery when they report it), and while the page is shown the devices nearby: Enter on one pairs it, and what pairing asks (a number to compare, a PIN or a passkey to type, a code to type on the device) is asked in the window. A paired device's sheet connects or disconnects it, trusts it, names it, forgets it. The pages scan for networks and devices only while they are shown.
- **Passwords: the network dialog.** Settings and the bar never take a Wi-Fi or VPN password. Joining a network that needs one, NetworkManager asks the session's *secret agent*, which is the shell's network dialog (`victi-shell/netagent/`): a card over the screen on the monitor the pointer is on, with a hidden field. A wrong password is asked again; Escape cancels. The same dialog asks a Bluetooth device that pairs by itself (BlueZ's default agent), and whether a paired, untrusted device may use a service. The shell keeps it running (it comes back by itself if it fails), hides it while the screen is locked (its field emptied; a question asked meanwhile waits, and NetworkManager gives up after two minutes), and leaves its work to **nm-applet** or **blueman-applet** while they run (each role on its own: NetworkManager asks the agent registered last first, and BlueZ has one default agent, so two would fight), taking it back when they quit. `victi-shell msg status` says where each role stands (`network agent: … · bluetooth agent: …`). `[network] agent` and `[bluetooth] agent` in `shell.toml` turn the roles off (Settings: the Network page's "Ask for network passwords", the Bluetooth page's "Answer pairing requests"). With the network role off and no other agent, joining a new secured network fails and the Network page says that no password was given.
- **Where a password is kept** is NetworkManager's to say, per connection: by default NetworkManager keeps it with the connection (system-owned: the network is joined before anyone logs in); a connection whose secret is marked as its agent's (`psk-flags=1`) keeps it in your keyring (GNOME Keyring, which the session starts), where the dialog finds it the next time without asking; one marked never to be saved is asked every time. Settings makes new connections system-owned, unless your polkit rules let you change only your own connections: then it makes it yours, with its password in your keyring.
- **Administrator's password.** Changing a connection for the whole machine, and on some systems turning the radio off, is a polkit action of NetworkManager's: the polkit dialog asks for an administrator's password when your account is not allowed it outright. Without the polkit agent, NetworkManager refuses, and the page says "not allowed".
- **States the pages say.** NetworkManager or bluetoothd not running (the page follows them once they start), no Wi-Fi device, no Bluetooth adapter, and a radio kept off by rfkill (a hardware switch, or airplane mode).

### Trying it on a machine whose network matters

The order below never takes the connection you are using away until the last step. Every step but the last is undone by itself or by one click.

1. Open **Network**: check that the list matches `nmcli device` and `nmcli connection show` (devices, saved connections, VPNs, the network in use marked). Nothing is changed by looking.
2. Open a saved connection that is *not* the one in use (a tunnel that is down, a Wi-Fi network not in range): its sheet shows its settings; press Back without saving.
3. Open the wired connection you are using: the sheet shows its live addresses, gateway, DNS and speed. Do not save.
4. Bring a tunnel you already use up and down from its switch (`nmcli connection show --active` confirms). If its password is asked, the network dialog must come up (`victi-shell msg status` says `network agent: NetworkManager's secret agent`).
5. Import a test WireGuard file you do not need (any valid `.conf`; it is saved with autoconnect off and stays down), see it listed, then forget it from its sheet.
6. Turn Wi-Fi off and on while the wired connection carries your traffic; then join a Wi-Fi network: one already saved first, then a new one, giving its password in the dialog (once wrong, to see it asked again). The wired connection stays the main one.
7. Bluetooth: turn visibility on and off; pair a device (a pair of headphones), compare its number, connect, disconnect, forget it, pair it again.
8. Airplane mode last, while sitting at the machine: it turns Wi-Fi (and the Bluetooth adapter) off but not the wired link; turn it off again from the same switch.
9. Only on a machine you can reach by hand: disconnect the wired device from its switch, and connect it again.

## Updates

VictiDE has no updater: updating a running system from a button is not safe (a library replaced under the running desktop, a kernel without its modules until the restart, a question pacman asks that a button cannot answer). It can **count** pending updates and open a terminal that installs them.

- **Off by default.** `[updates] check = true` in `shell.toml` (Settings: Bar & notifications, Updates) turns it on. The default count, pacman-contrib's `checkupdates`, downloads the package lists into a private copy of the database: that is a request to your mirrors, every `interval` hours (6 by default), which is why it is off until you choose it. It never counts while the connection is metered (NetworkManager's metered flag: a phone's hotspot) or while the machine runs on a battery below 20 %; it tries again half an hour later.
- **In the bar**: an arrow and the number, in the status island, only while there are some. Its sheet lists them (the first eight by name and new version, then how many more), with **Update…**, which runs `action` (by default the default terminal with `sudo pacman -Syu` in it: you read what pacman says and type your password there; when pacman ends, the terminal says how it ended, its exit status, and stays open until you press a key, whichever terminal you use), and **Later**, which hides the count until the list changes. Once the terminal closes, the count is taken again.
- **A notification** only when updates appear after the system was up to date (the last count was 0), not at every count.
- **As you, never as root.** The count runs as your user at the lowest priority; a `command` or an `action` that starts with `sudo`, `doas`, `pkexec`, `su` or `run0` is refused (an action opens a terminal, and sudo runs inside it). `aur_command` adds an AUR helper's count (`["paru", "-Qua"]`).
- `victi-shell msg updates` says where it stands; `msg updates check` counts now (also with `check` off); `later` and `run` are the sheet's buttons.

## The lock screen

`Super+L` locks the screen. Over your wallpaper, blurred, a large clock and the date, your picture (`~/.face`, else your initial) in a ring of lit glass, your name and the password field, on every monitor. Type your account's password and press `Enter`. `Backspace` deletes a character; `Escape` or `Ctrl+U` clears the field. Caps Lock is said on the screen, and so is the active keyboard layout when there is more than one.

- **Typing the password.** The lock reads the keyboard itself, with the layout in effect and the locale's compose table: dead keys and the Compose key work (on US international, `'` then `e` types é), and each layout types its own letters, so a password with Cyrillic letters is typed with the Russian layout active. Key bindings do not work on the lock screen.
- A wrong password clears the field and says so. From the third wrong try in a row, the next try waits 5 seconds, then 10, and so on up to 60.
- `victi-lock --daemon`, which the session starts, also locks after `idle_after` seconds without input (300 by default; 0 never) and before the system suspends (`lock_before_sleep`). `loginctl lock-session` locks too (the daemon listens to logind). `loginctl unlock-session` does nothing: only the password unlocks.
- The password is checked by PAM through the service `victi-lock` (`/etc/pam.d/victi-lock`, installed by `just install /usr` and by the package). Where that file is missing, `login` is used. `pam_service` in `shell.toml` can name only `victi-lock`, `login`, `system-auth`, `system-local-login` or `common-auth`; any other name is ignored.
- **Coming and going.** The screen goes black the moment the lock is asked for (nothing of the session is drawn from then on), and the lock comes in out of that black: its backdrop brightens, the clock and the field rise a little into place. Going to sleep never waits for it. After the right password the lock fades out over your desktop (about 200 ms, the closing animation's `close_duration` in limen.toml, at most 300 ms). With reduced motion both are at once. A look changes the pace of the entrance through its motion tokens, never what is shown under the lock.
- The compositor holds the lock: while it is locked, limen draws nothing but the lock and gives input to nothing else. If the lock program crashes, the screen stays locked and black, and the session launcher starts a new lock program at once, which takes over and shows the password box again.
- **Only the session's own lock program can lock.** limen hides the lock interface from every other program, so another screen locker (`swaylock` and the like), a `victi-lock` you start by hand, or a program that tries to lock the screen by itself, cannot lock a VictiDE session. `Super+L` and `loginctl lock-session` work: `victi-lock` asks the lock daemon the session started; if none answers it asks the session launcher, which starts the lock program through its private channel to limen. Only when neither answers (a session without the channel, another compositor) does it try on its own, and under the channel that fails with a message on its standard error.
- **If limen stops while the screen is locked**, the launcher ends your login session (`loginctl terminate-session`) when the session runs on the DRM backend, that is, from a console or a display manager: there is no console shell left behind the lock, and a display manager shows its login screen again. This is by design. Start a console session with `exec` (chapter 2). In a trial window the login session is left alone.
- **The picture comes a moment late.** The lock is asked of the compositor before the lock program draws anything, so after `Super+L` the screen goes black first and the lock's picture follows after a fraction of a second (the project measured about 0.1 s on software rendering and 0.3 s on the test machine's GPU). The session is hidden from the moment the lock starts.
- **Monitors plugged in or out while locked, or while the daemon is idle,** are covered: a monitor that appears while locked gets a lock surface, and one unplugged is let go of, so a later lock covers every monitor that is there. The project tests this with made-up monitors; hot-plugging a real monitor has not been tried (chapter 1). Up to four monitors show the lock's picture; any further monitor is plain dark.
- **Screen readers.** The lock screen is a window "Lock screen" for assistive technologies: they can read the clock, the date, the user's name, the field named "Password" (with the layout's name when there is more than one), the message under it ("Wrong password", the countdown), Caps Lock and the layout. The password is not there, and neither is how many characters you have typed, so nothing a screen reader or another program on the accessibility bus can read tells that.

## Authorisation dialogs

When a program asks for something only an administrator may do (`pkexec`, mounting a disk, changing a system setting, restarting while someone else is logged in), the system's polkit asks the session for a password, and the shell shows its own dialog over everything on the monitor the pointer is on: what is wanted, the action's name in small print, whose password it takes ("As root", or your own name when you are an administrator), and a password field. Type it and press `Enter` (or Authenticate); `Escape` (or Cancel) refuses, and the program is told so. A wrong password shakes the card, says so, empties the field and asks again; after three wrong tries the program is refused. Caps Lock and the keyboard layout (when there is more than one) are shown under the field, as on the lock screen.

- **One at a time.** When several programs ask at once, the dialog shows them one after the other; from the second on, its corner says "Request 2", "Request 3".
- **Never while the screen is locked.** A request that comes while locked waits, unseen, and the dialog shows it after you unlock; one that was open when the screen locked is hidden, its field emptied, and comes back after the unlock.
- **The password goes to polkit only.** The dialog hands what you type to polkit's own helper, which checks it; nothing is written in a log, the field is emptied after every answer, and the shell keeps no copy. Copying from the field (`Ctrl+A`, `Ctrl+C`) does not reach the clipboard history; the clipboard gets back what it had before.
- **Only one agent per session.** If you start another polkit agent yourself (polkit-kde-agent, polkit-gnome), it answers instead and the shell's stays out of the way, taking over when that one quits. `victi-shell msg status` says which (`polkit agent: …`). To run your own agent for good, set `[polkit] agent = false` in `shell.toml` (Settings: Lock & power, "Ask for passwords").

## Passwords and the keyring

Programs keep their passwords in the session's **keyring**, through the Secret Service (`org.freedesktop.secrets`): browsers, mail programs, `git`'s credential helper (`git-credential-libsecret`), NetworkManager's per-user Wi-Fi passwords. VictiDE writes no keyring of its own: it uses GNOME Keyring, and opens it with your login password, so nothing asks for a keyring password after you log in.

- **At login,** PAM hands your password to the keyring: the display manager's PAM file needs `pam_gnome_keyring.so` in its `auth` and `session` stacks. SDDM's file on Arch has them already. greetd's does not: the login screen's kit adds them (`packaging/greetd/prepare.sh --keyring gnome`, chapter 3; the lines start with `-` and are `optional`, so they do nothing where GNOME Keyring is not installed). Then `victi-session` asks the keyring for its Secret Service component (`gnome-keyring-daemon --start --components=secrets`) before the desktop's parts start, so the name is there, unlocked, from the first moment (GNOME Keyring before version 46 also printed `GNOME_KEYRING_CONTROL`, which the parts and the user manager then get; version 51 prints nothing, and programs find it in the runtime directory). `victi-session --keyring-components secrets,pkcs11,ssh` asks for more; with `ssh`, `SSH_AUTH_SOCK` is set to the keyring's agent (GNOME Keyring 46 and later has none of its own: then gcr's, `systemctl --user enable --now gcr-ssh-agent.socket`).
- **At unlock,** the lock screen's PAM file (`/etc/pam.d/victi-lock`) unlocks the keyring too if something locked it meanwhile.
- **When it still asks:** if your keyring's password is not your login password (you changed one without the other), or a program wants a keyring that does not exist yet, GNOME Keyring asks in a small window of its own (gcr's prompter, a GTK program, `/usr/lib/gcr-prompter`, started on demand). To make the keyring's password your login password again, change it in Seahorse ("Passwords and Keys": right-click "Login", Change Password).
- **KWallet instead.** `victi-session --keyring kwallet` runs kwallet-pam's `pam_kwallet_init` at login instead of GNOME Keyring, and `prepare.sh --keyring kwallet` writes `pam_kwallet5.so` into greetd's PAM file (SDDM's has both). KWallet serves the Secret Service once its own Secret Service support is on (KWallet's settings). Do not use both: whichever takes `org.freedesktop.secrets` first serves it, and with GNOME Keyring installed its D-Bus activation file starts GNOME Keyring for a program that asks before KWallet has taken the name. `--keyring none` starts neither.
- **Is it working?** In a terminal of the session: `busctl --user status org.freedesktop.secrets` names the daemon (gnome-keyring-daemon), and `secret-tool store --label=test victi test` then `secret-tool lookup victi test` gives back what you typed without a prompt.

## Screenshots

The shell has its own screenshot tool. It saves a PNG, puts the picture on the clipboard, and says so in a notification with "Open" and "Copy path".

| Keys | What it does |
|---|---|
| `Print`, or `Super+Shift+S` | Take a region: the screen freezes, drag a rectangle (or press an arrow for one in the middle; `Shift` moves by ten, `Ctrl` with an arrow resizes), `Enter` takes it, `Escape` cancels. `Tab` switches to picking a window. |
| `Shift+Print` | The whole monitor the mouse pointer is on, at once. |
| `Super+Shift+W` | One window: the one under the pointer lights up, a click takes it. The window is captured as its program drew it, without VictiDE's frame. |

From a terminal: `victi-shell msg screenshot [region|window|output]`. Pictures go to `~/Pictures/Screenshots` (or the pictures folder of `user-dirs.dirs`), named `Screenshot_YYYY-MM-DD_HH-MM-SS.png` in local time. `[screenshot]` in `shell.toml` changes the folder, the name, whether the picture is copied and whether you are told (chapter 6.9). The cursor is not in the picture.

## Clipboard history

`Super+V` opens a list of what you copied lately, text and pictures: type to filter, `Up` and `Down`, `Enter` puts the entry back on the clipboard, `Delete` removes it, `Shift+Delete` forgets everything, `Escape` closes. The history is kept in memory only (50 entries and 64 MiB at most), never holds what a password manager marks secret, and is cleared when the screen locks. What you copied stays on the clipboard after the program that copied it quits. `[clipboard]` in `shell.toml` changes the limits or turns it off.

## The player

`Super+Alt+M` (or the media key some keyboards have) opens what plays now, full screen, on the monitor the pointer is on, over its own cover blurred: the cover, the title, the artist and the album, the song's progress as a wave in the cover's colour (click or drag along it to go somewhere in the song), the time gone and the time left, shuffle, previous, play or pause, next and loop, the player's own volume, and, when several programs play, a button for each to choose which one you see and steer. Along the bottom the sound's spectrum moves in the cover's colour. It stays on that monitor while it is open, and closes by itself when nothing has been playing for 4 seconds.

Keys: `Space` plays and pauses, `Left`/`Right` seek 5 seconds, `N` and `P` the next and the previous track, `S` shuffle, `R` loop, `Up`/`Down` the player's volume, `Tab` the next player, `Escape` closes.

**Lyrics are off by default**, because they come from the internet: with `[player] lyrics = true` in `shell.toml` (or "Lyrics from the internet" on the Settings app's Bar page) the shell asks lrclib.net for the lyrics of what plays while the player is open, sending the artist, title, album and length and nothing else, and keeps the answers in `~/.cache/victi-shell/lyrics`. Timed lyrics scroll with the song, the line being sung large; click a line to go to it. With the setting off, nothing is asked. `[player]` also turns the spectrum off (then the player does not listen to the sound at all) or changes its bands (chapter 6.9).

The player shows what programs say through MPRIS (most music and video players, browsers). A program that does not let itself be moved through the song has no line to click; one that does not let itself be controlled has its shuffle, loop and volume dimmed. A cover the program gives as a web address is fetched from there.

## Desktop widgets

Widgets are small glass plates on the desktop, under every window and over the wallpaper: a clock (digital or analog), the month, the moon, what plays (with its cover and controls, and a button for the full-screen player where the shell has one), a visualizer of what plays, the volume, the battery, the network, the batteries of Bluetooth devices, the notifications waiting and do not disturb, the workspaces, the keyboard layout, the night light, a note, a row of programs to start, the machine's figures (processor, memory, temperature, graphics card), their history over the last minute and a half, the network's throughput, the disks, the busiest processes, and the weather. Each monitor has its own.

**There are none until you add one.** `victi-shell msg widgets edit` (or **Edit the desktop** on the Settings app's Widgets page, or a right-click on a widget) opens the edit mode on every monitor: the widgets rise over the windows, the desktop dims and shows its grid, and a sheet at the foot lists the widgets there are; a press adds one to that monitor at the first free place. Drag a widget to move it: it snaps to the grid as it goes and, let go, lines up with the widgets beside it. The letter at its top left is its size (S, M, L, XL, as the widget allows); a press takes the next. The cross at its top right removes it. From the keyboard: `Tab` chooses the next widget, the arrows move it a grid step (`Shift`: a whole cell), `S` sizes it, `Delete` removes it. **Done** or `Escape` ends the edit mode.

Outside the edit mode a widget takes no keyboard and no room from the windows: a note takes the keyboard only while you write in it (a press on it; `Enter`, `Escape` or a press elsewhere ends it), the media, volume, notifications, workspaces, keyboard layout, night light and shortcuts widgets take presses, the others let nothing through but a right-click.

Where they are is saved in `shell.toml` as `[[widgets.item]]` tables, the file's comments kept (chapter 6.9): each widget's monitor by its make and model, so it follows the monitor to another connector and comes back when it is plugged in again; with two monitors of one kind, by make, model and connector. A note's text is kept apart, in `~/.local/share/scaena/widgets/note-ID.txt`.

**What they cost.** A monitor without widgets runs nothing for them. A widget reads its data only while it is shown: under a full-screen window, or with the monitor off, the widgets' surface is closed and the clock's seconds, the visualizer's sound and the machine's figures stop being read (the clock's minute goes on). The clock wakes the desktop once a minute unless a clock there shows the seconds.

**The weather asks the internet, so it is off.** A weather widget says "Weather is off" until `[widgets.weather]` has `enabled = true` and a `location` (a town, or latitude and longitude, typed in: the place is never found out by itself); Settings has both on its Widgets page. Then the shell asks Open-Meteo (open-meteo.com) every 30 minutes while a weather widget is shown, sending only the place, and keeps the answer in `~/.cache/victi-shell/weather.json`. No other widget asks the internet for anything.

## Looks

A **look** is a whole setup of the desktop: the shell's colours, glass, radii, spacing and motion, the window frames' colours and the window animations, and for some looks parts of the shell or a whole other shell. Settings, Appearance, **Look** lists the looks installed, each with a preview, its author and its kind; **Apply** puts one on at once, **Revert to previous** goes back. VictiDE ships four: **VictiDE** (`victi`, its own look: floating glass islands), **Victi Classic** (`victi-classic`: the bar as one strip of glass along the edge, squarer pieces, denser glass), **Planum** (`victi-planum`: a classic desktop, one panel along the bottom with an application menu, the programs' buttons, the tray and a clock) and **Vitrum** (`victi-vitrum`: a glass desktop of floating islands coloured by the wallpaper, with a dock). Planum and Vitrum run parts of their own, so they ask before they are first applied. The same from a terminal: `victi-shell msg look list`, `msg look apply victi-classic`, `msg look revert`, `msg look status`. The look in use is `[look] id` in `victi.toml`.

- **Your settings stay yours.** The accent, the scheme, the font, the bar's modules and every other setting stay in your files and lie over the look; changing or updating a look leaves them. A look may *suggest* settings of its own (a wallpaper, the bar at the bottom): after it is applied, Settings offers them one at a time, and writes only those you accept.
- **Nothing half-applied.** Before anything changes the shell checks the look whole (every scene with scaena, its shaders, its requirements: "needs VictiDE 0.4.0" is said and nothing changes). Once applied, it is tried: if a part of the shell does not come up within 20 seconds, or keeps stopping in the first minute, the previous look comes back by itself and a notification says why.
- **Kinds.** A *style* changes only how the shell's own parts look: it holds no program of any kind and installs without a question. A *parts* look replaces some parts (the bar, the dock, the launcher…) with scenes of its own; a *shell* look runs a whole other shell (one written for pleamar) in compatibility mode. Those two run logic: Settings lists exactly what they ask (services, programs, the network) before they are installed and again before they are first applied, and an update that asks for more asks again.
- **Never replaced** by any look: the lock, the login screen, the administrator password dialog, the network and Bluetooth password dialog, and the screen-sharing pickers. A look may only colour them. The file chooser is GTK's (xdg-desktop-portal-gtk) and keeps its own look.
- **Faces.** A look may also bring a *face* for the lock screen and one for the login screen: everything around the password field (the background, the clock, the date, your picture and name, decorations, their layout and motion). The password field, what you type, the checking of your password, the waits after wrong ones, Caps Lock and the layout, and every button stay VictiDE's own: the lock draws them last, on a plate of its own, in one of a few fixed places the look chooses; the face is drawn below and never sees a key. A face runs in a separate process that can reach no network, run no program and read no file but its own; the screen is locked with VictiDE's own face first, and a face that fails, hangs, takes too much memory or processor time, or is slow to draw is dropped at once, the lock's own face there underneath, typing going on all along. A face that moves by itself must say so; it is paused on battery and while the monitors are off. Applying a look applies its face unless **Lock screen follows the look** is off (Settings, Lock & power). `victi-look info` and the install dialog say "gives the lock screen a face". Victi Classic has one. The login screen shows a face only when the computer's administrator chose a system look for it (`sudo victi-look install FILE --system`, then `sudo victi-greeter-session set-face ID`; `set-face none` undoes it): applying a look as yourself never changes the login screen.
- **Installing.** A look comes as a `.victilook` file. Double-click it, or Settings, Look, **Install from file…**: Settings shows what it is, what it changes, what it asks and whether it is signed, and installs it into `~/.local/share/victi/looks/` when you say so. Nothing contacts the network: there is no gallery. From a terminal: `victi-look install FILE`, `victi-look list`, `victi-look info ID|FILE`, `victi-look remove ID`.
- **Taking yours along.** Settings, Look, **Export my look…** (or `victi-look export`) writes what you changed of the look in use —its options, how you arranged its panel and menus, your frame colours, your wallpaper— as a `.victilook` made on it, to install on another machine that has that look.
- **Looks made on others.** A derived look stands on a look you have installed and changes only a few things of it: colours, options, where the panel's pieces go, a wallpaper, or its own drawing of a piece such as the clock. It follows its base's updates; if the base changes a piece it draws, the base is used in its place and you are told once. Settings lists it with the look it is made on. How to make one: writing-a-look.md, §8.
- **Arranging it.** Settings, Appearance, **Arrange** shows the look's places (its bar or panel, its menus, the tray, the session menu) as columns of items: drag an item to another place or out to *Not shown*, or move the focused one with Shift and the arrows; **Add to …** puts back what is not shown, a plugin's indicator, a space or a separator. Each look keeps its own arrangement (`[look.arrangement.ID]` in `victi.toml`), through its updates; **Arrange as it comes** (or `victi-shell msg arrange reset`) undoes it. A plugin you allowed to "arrange the shell" may move things too; Settings says which ("moved by …"), your own choice always wins, and turning it off undoes what it did. The screen-sharing and screen-reading indicators are never hidden, and no plugin may hide or move Lock. A look that runs a whole other shell (Vitreus) arranges its own and has no Arrange. From a terminal: `victi-shell msg arrange` (what is where), `msg settings add arrange:hidden clock`, `msg settings add arrange:bar_end workspaces 0`.

How to make one: [Writing a look](../writing-a-look.md). The format: [looks.md](../looks.md).

Plugins add to the desktop under every look: an indicator and its popup in the bar, a desktop widget, results in the launcher, an automation or a window layout. Settings → Plugins lists them; turning one on shows what it may do and asks first. Seven come with VictiDE, all off (Weather, System monitor, Calculator, Clipboard history, Window switcher, Centred master, Monitor rules). A plugin's popup is reached from the keyboard as the bar's own sheets are (the bar's ring on its indicator, Enter; then Tab, the arrows, Enter and Escape). `victi-plugin install FILE` installs one from a file; nothing is fetched by itself. The format: [plugins.md](../plugins.md); how to make one: [Writing a plugin](../writing-a-plugin.md).

**Plugins that show your windows.** A plugin whose install dialog says "SHOWS LIVE PICTURES OF YOUR WINDOWS" may show small pictures of your windows in its popup, and only while that popup is open: 320 pixels at most, four times a second at most. The plugin places them but never gets them: the shell draws them. While one does, the bar shows an **eye** with the plugin's name (a shell look shows it in its tray); press it to see which plugins can see your screen, each with **Stop**, which turns it off for the rest of the session. Settings → Plugins, **Screen sampling**, shows the stopped plugin's switch off; turn it on there to let it again. No plugin ever sees the lock screen, a password, authorization or secret prompt, a screen-sharing picker, or a window a window rule marks **secret**: they show as a blank plate with the program's icon. The common password managers are secret by default (Settings → Window rules lists them, each with its "Secret" switch; chapter 6.4).

## The session menu

`Super+Escape`, or the bar's power button, opens a menu: a Settings tile at the left (it opens the Settings app, chapter 6.12; if `victi-settings` is not installed, a notification says so), then lock, log out, suspend, hibernate (where the system can), restart and power off. Log out, restart and power off count down (10 seconds by default) before they go ahead, and the menu says who holds an inhibitor and asks before going past it. `[session]` in `shell.toml` changes the countdown and which actions are offered. Log out ends the VictiDE session. The actions after Log out ask the system's logind (`org.freedesktop.login1`), so they act on the computer: inside the trial window of chapter 2 that is your real computer.

## The wallpaper

The shell draws a wallpaper on every monitor. By default it is VictiDE's own picture, **Tide** (layered waves, dark teal to mint), covering each monitor. Two more pictures come with it, **Blinds** and **Light**; the Settings app's Appearance page shows all three as thumbnails and sets any of them, your own picture, the shell's own soft gradient in the accent's colours, or a plain colour. The same choices are `[wallpaper]` in `shell.toml` (recipe 15): `mode = "default"` is Tide, `mode = "generated"` the gradient. The pictures are in `share/victi/wallpapers/` (`/usr/share/victi/wallpapers/` from the packages).

A `shell.toml` that says `mode = "generated"` keeps the gradient, also after an update; one that does not say `mode` (or has no `[wallpaper]`) shows Tide. A `shell.toml` copied from the default files of an earlier version, or made by Settings from them, does say `mode = "generated"`: change it to `"default"`, or remove the line, to get Tide. Where the picture is not installed (a build without it), the shell shows the gradient and says so in its log.

Each monitor gets a copy of the picture made at its own size, kept in `~/.cache/victi-shell/wallpaper/`, so later logins show it without reading the large file again. Until the picture is ready the background is a plain dark colour, and the picture fades in over it; it never shows the gradient first.

A program can set the desktop wallpaper through the portal (a "set as wallpaper" command in an image viewer or browser). The first time, `xdg-desktop-portal` asks you whether that program may set backgrounds, and the portal can show the picture. The picture then covers the wallpaper until you run `victi-shell msg wallpaper reset` or change `[wallpaper]` in `shell.toml`. Setting the lock screen only is refused, because the lock screen has no wallpaper of its own. The command that does this is `wallpaper` in `portal.toml` (chapter 6.10).

## The night light

The night light makes every monitor warmer (less blue) in the evening. It is off by default. Turn it on on the Displays page of the Settings app, or with `[night_light]` in `shell.toml` (chapter 6.9, recipe 17):

- **When.** Between two times every day, on your local clock: by default from 21:00 to 07:00. Each time is when a fade begins: at 21:00 the screen fades from its own white to the night's temperature over `transition` minutes (20 by default), at 07:00 it fades back. A night may cross midnight. The times stay right on the days the clocks change for daylight saving. Or always (`schedule = "manual"`): on whenever it is enabled. **There is no sunset or sunrise schedule**: VictiDE does not know where you are, and this version has only fixed times.
- **How warm.** `temperature`, from 2500 K (very warm) to 6500 K (the screen's own white, no tint); 4000 K by default.
- **For the moment.** The bar's moon switch, or `victi-shell msg night-light on`, `off` or `toggle`, changes it without touching the file. On a schedule, "on" lasts until the next morning time and "off" until the next evening time; after that the schedule takes over. With `schedule = "manual"` (or with the night light off in the file) it lasts until you log out or edit `[night_light]`. Any edit of `[night_light]` applies at once and ends what you switched by hand. `victi-shell msg night-light status` says what it is doing.
- **Every monitor**, also one you plug in later.
- **Screenshots and screen sharing are not tinted.** The shell sets each monitor's gamma ramps (`wlr-gamma-control`), which the display applies after the picture is made; screenshots and screen casts read the picture before that, as on other Wayland desktops.
- **It goes with the shell.** If the shell stops or crashes, the monitors are back to their own colours at once.
- **Another night light program** (`wlsunset`, `gammastep`) and this one cannot both hold a monitor: whichever asks first gets it. Leave this one off while you use another.
- **Where it does nothing.** Inside another desktop (`just try`, limen nested) there are no gamma ramps: the host desktop's own night light already applies to the window. The bar's switch is then not shown.

Not yet tried on a real monitor: the project's tests run it on limen's headless backend, which applies the ramp in software. How limen hands the ramp to the graphics card (the CRTC's `GAMMA_LUT`) is written and unit-tested in limen but has not been seen on a monitor; on NVIDIA in particular, whether the driver takes each new ramp of a fade without a mode set is still open (limen's `docs/drm.md`, its gamma checklist). If the screen flickers black at each step of a fade, set `transition = 0`, and report it (chapter 9).

## The on-screen display

The volume, microphone and backlight keys show the new level in a small sheet that flows out of the bar's middle island on the primary monitor, one piece of glass with it (on limen; while a sheet already hangs from that island it shows nothing). Over a full-screen window, with no bar there, or on another compositor, it is a small pill hanging under the bar's islands instead (above them with a bottom bar). It also shows the keyboard layout name whenever the active layout changes, however you changed it. It does **not** show Caps Lock or Num Lock by itself: metator does not know their state. They appear only when something asks, with `victi-shell msg osd caps on` (or `off`) and `victi-shell msg osd num on` (or `off`). The backlight keys do nothing visible on a machine without a backlight. `[osd]` in `shell.toml` changes how long it stays and the step of the keys.

## Screen sharing, and screenshots from other programs

Programs that ask `xdg-desktop-portal` (a browser's share button, OBS, other screenshot tools) are served by `victi-portal`. It asks you first, every time, in a VictiDE dialog:

- **Screen sharing** (ScreenCast, through PipeWire; whole monitors and single windows, with dmabuf where possible): a picker shows the monitors (a picture taken as it opened) and the windows (live miniatures), with "Show the pointer" and "Remember this choice" when the program allows them. Choices you asked to remember are listed, and can be taken back, in the Settings app's Privacy page. While a program is sharing, the bar shows the capture mark. `RemoteDesktop` (remote control) is not done.
- **Screenshots** from a program: an interactive one (the program wants you to choose) shows the same picker, with an area to drag as well; one without a choice first shows an "Allow ... to take a screenshot?" dialog and then saves a PNG of one monitor as `Screenshot from YYYY-MM-DD HH-MM-SS.png` (the time is UTC) in the portal's `screenshot_dir`, and tells the program.
- Nothing is shared or saved while the screen is locked.
- **Command-line tools.** limen serves the standard capture protocols, so tools such as `grim` and `wf-recorder` work against it, according to limen's README. This manual has not tried them.

**You always see when the screen is captured.** limen counts every capture of a monitor or of a window, by any program and through any of its capture protocols (a screen share through the portal, a recorder, `grim`, VictiDE's own screenshot tool and plugins' window pictures), from the moment it begins until three seconds after it ends, so a single screenshot is seen too. The shell shows it, whatever look you use: the bar's capture mark (VictiDE's own bar, Planum's panel, Vitrum's bar), or, on a monitor where no bar shows it (the bar is off or on other monitors only, a look's bar that does not show it, a bar that is not running, a window full screen over it), a red dot in the top right corner that nothing a look draws can cover. It takes no clicks, and it is not left out of recordings: a recording shows what you saw. A program that captures in a way limen cannot see (an X11 program reading other X11 windows) can still say so with `victi-shell msg bar capture on`; that turns the mark on, and its `off` never hides a capture limen counts. Which microphone or camera is in use is not shown yet.

The portal's own settings are in `~/.config/victi/portal.toml`. This file is **not** part of victi-config: `victi-config check` does not look at it, and a typo makes the portal refuse the file (chapter 6.10).

```toml
screenshot_dir = "~/Pictures/Screenshots"
max_framerate = 60
dmabuf = true
```

The portal also tells GTK 4 and Qt 6 programs about the colour scheme, accent colour, contrast, reduced motion, font and cursor from `victi.toml` and `limen.toml`, and they follow changes while running.

## Programs that are not Wayland programs

X11 programs run through `xwayland-satellite`, which limen starts. They appear as ordinary windows with VictiDE's frames. `DISPLAY` is set for programs started from the session. `[xwayland] enabled = false` in `limen.toml` turns this off. The project has checked simple programs (`xterm`, `xmessage`, `glxgears`).

On monitors of different scales, an X11 window used to grow without end (each layout change multiplied its size by the scale). limen now reports such a window to the window manager at its size on screen (0.2.2), and metator keeps the size a free window commits to at most its monitor's usable area. This was found with made-up monitors of different scales; the project has not tried two real monitors of different scales.

## Accessibility

What VictiDE can say to a screen reader and what it cannot.

- **Keyboard and looks.** Everything can be reached from the keyboard, focus is drawn, and large text, high contrast and reduced motion are settings (recipes 8 and 9; the login screen has a menu for them).
- **What describes itself over AT-SPI** (the Linux accessibility bus), with roles and names for what can be read or pressed:
  - the shell's scenes: the bar, the launcher, the notifications and the others it runs;
  - metator's: window frames (named "frame of" the window's title, with the title bar, Close, Maximize and Minimize buttons and the resize edges, which can be pressed through the bus), the window menu, the switcher and the overview (the windows on each monitor by title, the workspaces by name, the focus moving with the arrows). They are on the bus only while an assistive technology is listening;
  - the lock screen, as described above (never the password, never how much of it is typed);
  - the login screen, as the window "Login" of `victi-greeter` (the users, the bar's buttons, the menus, PAM's questions and messages, never a hidden answer);
  - the portal's dialogs (the picker, the area selection, the colour picker and the Access dialog), with the focus following;
  - the Settings app, as the window "Settings".
- **How to turn a screen reader on.** VictiDE starts none, in the session or on the login screen, and has no setting for one. Start your own in the session (for example Orca, from the launcher or as an autostart entry, chapter 3). The scenes tell the accessibility bus nothing until it reports that assistive technologies are on (`org.a11y.Status.IsEnabled`, the desktop's flag for "assistive technologies are on"; the project did not check what sets it with Orca), so they cost nothing without one. `PLEAMAR_NO_A11Y=1` in the environment of a part turns the telling off for that part (this is scaena's switch, hence the name). On the login screen a screen reader would have to run in the greeter's own session, and nothing starts one there.
- **What has not been checked.** The project's tests read these windows with a test client of the accessibility bus and press buttons through it. The project has not tried VictiDE with Orca or another real screen reader, so what it sounds like, and whether the focus follows well enough to use the desktop, is not known. Text fields of the scenes (the launcher's search, the Settings app's fields) do not give the bus a caret position or a selection.
