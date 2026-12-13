# Writing a plugin

A plugin is a folder with a `plugin.toml` in it (the format, its permissions and its limits: [plugins.md](plugins.md)). This guide makes one plugin of each kind: a shell addition (an indicator with a popup, a widget and a search provider), an automation and a window layout. Each is complete: copy the files and it works.

## 1. Where to work

```sh
mkdir -p ~/.local/share/victi/plugins/hello
cd ~/.local/share/victi/plugins/hello
```

The folder's name is the plugin's id. While you work on it, `victi-plugin check hello` says what the shell would refuse, and `victi-plugin enable hello` asks you to approve what it asks for and turns it on. The approval is of these exact files: a running plugin whose files change is stopped there and then ("changed: approve again"), and `victi-plugin approve hello` after an edit starts it again. `victi-shell msg plugin status hello` says how it is doing, with its last error.

**While you write it**, run it from its folder instead, wherever that is:

```sh
victi-plugin run ~/src/hello
```

It checks the folder, shows what it asks for and asks once, then runs it for as long as the command runs: each save starts it again with the new files (no approval each time), its `victi.log` lines and its errors are printed in the terminal, and Ctrl+C stops it and takes everything of it off the desktop. Nothing of it is installed or kept. A plugin of the same id that is turned on is not replaced: turn it off first.

## 2. A shell addition: an indicator, its popup, a widget and a search provider

A counter of cups of tea: the panel shows how many today, the popup has buttons, the desktop widget a graph of the week, and the launcher answers "tea".

`plugin.toml`:

```toml
[plugin]
id = "hello"
name = "Tea counter"
version = "1.0.0"
author = "Your Name"
licence = "MIT"
description = "Cups of tea today, and the week as a graph."
kind = "shell"
icon = "coffee"

[requires]
api = 1
victide = ">=0.3.0"

[shell]
main = "main.luau"
provides = ["indicator", "applet", "widget", "search"]
timer = 3600
search = { prefix = "tea" }

[options.goal]
kind = "number"
label = "Cups a day"
help = "The indicator is lit once you reach it"
min = 1
max = 20
step = 1
default = 4
```

It asks for no permission: it keeps its numbers in its own store, which every plugin has.

`main.luau`:

```lua
local kit = victi.kit

-- The week: seven numbers, today last.
local week = victi.store.get("week") or { 0, 0, 0, 0, 0, 0, 0 }
local day = victi.store.get("day") or victi.date("%Y-%m-%d")

local function today() return week[7] end

local function save()
    victi.store.set("week", week)
    victi.store.set("day", day)
end

-- A new day moves the week along.
local function roll()
    local now = victi.date("%Y-%m-%d")
    if now ~= day then
        table.remove(week, 1)
        table.insert(week, 0)
        day = now
        save()
    end
end

local function graph()
    local top = 1
    for _, n in ipairs(week) do top = math.max(top, n) end
    local points = {}
    for i, n in ipairs(week) do
        points[#points + 1] = (i - 1) / 6           -- x, from 0 to 1
        points[#points + 1] = 1 - n / top * 0.9     -- y, from the top
    end
    return kit.canvas({ height = 64, items = {
        { kind = "area", points = points, tone = "accent" },
        { kind = "line", points = points, tone = "accent", width = 1.5 },
    }})
end

local function show()
    local goal = victi.options.goal
    victi.indicator({
        icon = "coffee",
        text = tostring(today()),
        tooltip = string.format("%d of %d cups today", today(), goal),
        state = if today() >= goal then "active" else "normal",
        menu = { { id = "reset", label = "Start today again" } },
    })
    victi.popup({
        kit.stat({ icon = "coffee", value = tostring(today()), label = "cups today" }),
        kit.progress({ value = math.min(today() / goal, 1), label = string.format("goal: %d", goal) }),
        kit.buttons({
            kit.button({ id = "add", label = "One more", icon = "plus", style = "primary" }),
            kit.button({ id = "undo", label = "Undo", icon = "minus" }),
        }),
        kit.heading({ text = "This week" }),
        graph(),
    })
    victi.widget({
        kit.stat({ icon = "coffee", value = tostring(today()), label = "cups today" }),
        graph(),
    })
end

victi.on("action", function(id)
    roll()
    if id == "add" then
        week[7] += 1
    elseif id == "undo" then
        week[7] = math.max(0, week[7] - 1)
    end
    save()
    show()
end)

victi.on("menu", function(id)
    if id == "reset" then
        week[7] = 0
        save()
        show()
    end
end)

victi.on("options", show)

-- Once an hour is enough to notice a new day (the manifest's floor).
victi.every(3600, function()
    roll()
    show()
end)

victi.search(function(query)
    if not string.find(string.lower(query), "tea", 1, true) then
        return {}
    end
    return { { id = "add", title = "One more cup of tea", subtitle = string.format("%d so far today", today()), icon = "coffee" } }
end)

victi.on("result", function(id)
    if id == "add" then
        roll()
        week[7] += 1
        save()
        show()
    end
end)

roll()
show()
```

What to notice:

- **No colour, font or size anywhere.** The look draws the indicator, the stat, the progress bar, the buttons and the graph with its own components; `tone = "accent"` is the look's accent, whatever it is. Writing `color = "#c0ffee"` makes `victi-plugin verify` refuse the plugin.
- **The top level runs once**, when the host starts; afterwards only the handlers run, each within 100 ms.
- **It sleeps.** Between presses and its hourly timer the host waits with no timeout: no wake-ups.
- To put the widget on the desktop: the widgets' edit mode (`victi-shell msg widgets edit`, or a right click on the desktop), the gallery, "Tea counter".

**A provider that must ask first** (a file, the clipboard history, a web service) takes a second parameter and answers through it when it has the answer; the shell tags each answer with the words it answers, so an answer that comes after the next key was typed is dropped and never shown under the wrong words:

```lua
victi.search(function(query, reply)
    victi.http.request({ url = "https://api.example.org/find?q=" .. encode(query) }, function(res)
        reply(results_of(res))   -- at most 8 results, once
    end)
end)
```

**Its indicator's state** is one of `normal`, `active`, `attention`, `warning`, `busy` and `idle`: `idle` says there is nothing to see (a tray under a shell look leaves an idle item off its bar), `attention` asks to be looked at. **Its menu** (a right press) is a list of `{ id, label }`, `"-"` for a line, `checked = true|false` for a mark, and `{ label, items = { … } }` for a submenu, two deep at most; the row chosen comes as `menu(id)`.

**A picture of its own** (`icon.png` in its folder, square, 22 to 256 px) is what a status-notifier tray shows for it under a shell look, beside its icon's name; without one, the name alone.

**Pictures in the canvas** come from its folder or from the network, decoded by the plugin's host, never by the shell:

```lua
kit.canvas({ height = 64, items = {
    { kind = "image", x = 0, y = 0, w = 0.25, h = 1, src = "moon.png" },   -- a file of its folder
} })

victi.http.request({ url = "https://tile.example.org/7/63/42.png", picture = true }, function(r)
    if r.ok then tile = r.picture; draw() end    -- "pic:…", for an image's src
end)
```

A picture is fitted into 256 × 256; a plugin keeps 8 and a canvas shows 4 (plugins.md §4.3 has every limit).

**The keyboard reaches all of it.** The bar's keyboard (its ring on the indicator, Enter) opens the popup with the ring on its first control: Tab and the arrows go along the controls, Enter and Space press, Escape closes it. Nothing extra to write: the kit's blocks are the stops. A `field` is written in with a press or Enter, and its words come as `action(id, words)` when Enter is pressed in it; `secret = true` shows dots for what is typed (a token), and a popup with a field says what it is for without a login's words ("API token", not "Password"): docs/plugins.md, §4.2.

**The system's state** comes by asking, never by polling it: `victi.system.get("battery", f)` (with `read = ["battery"]`) answers once, `victi.system.watch("battery", f)` calls `f` at each change, and the source costs nothing while no plugin watches; `victi.system.set("volume", { step = 0.05 })` needs `control = ["volume"]` as well (plugins.md §6 lists every value).

## 3. Reaching the network

A plugin that asks a web service lists its hosts, and asks through `victi.http`:

```toml
[permissions]
network = ["api.example.org"]

[permissions.why]
network = "asks example.org for the figures it shows"
```

```lua
victi.http.request({ url = "https://api.example.org/v1/now", timeout = 10 }, function(res)
    if not res.ok then
        victi.log("no answer:", res.error)
        return
    end
    local data = victi.json.decode(res.body)
    -- …
end)
```

The request is made by the shell (HTTPS only, the hosts listed, redirects only to them, 1 MiB of answer at most), and its answer comes back as a call of the function, within the usual budget. A request to a host not listed fails at once ("hello has no permission to reach example.com"). The shipped `weather` plugin is a complete example (victi-shell's `plugins/weather/`).

## 4. An automation: windows to the monitor that appears

Automation of windows, workspaces and outputs runs in metator. When a monitor whose name matches appears, this moves the windows of some programs to it.

`plugin.toml`:

```toml
[plugin]
id = "follow-monitor"
name = "Programs follow a monitor"
version = "1.0.0"
kind = "automation"
icon = "monitor"

[requires]
api = 1

[metator]
scripts = ["follow.luau"]

[permissions]
wm = ["control"]

[permissions.why]
wm = "moves the windows of the programs you list"

[options.output]
kind = "text"
label = "Monitor"
help = "Its connector (HDMI-A-1) or a pattern (DP-*)"
default = "HDMI-*"

[options.programs]
kind = "list"
label = "Programs"
help = "Application ids, one per line"
default = []
```

`follow.luau`:

```lua
local function wanted(app_id)
    for _, p in ipairs(metator.options.programs) do
        if p == app_id then return true end
    end
    return false
end

metator.on("output-added", function(ev)
    if not metator.matches(metator.options.output, ev.output.name) then
        return
    end
    for _, win in ipairs(metator.windows()) do
        if wanted(win.app_id) then
            metator.move_to_workspace(win, 1, ev.output.name)
        end
    end
end)
```

It is metator's scripting as `docs/scripting.md` of metator describes it; a plugin's script additionally has `metator.options`, and only the commands its `wm` permission names (`move_to_workspace` is `control`'s). metator lists it as `plugin:follow-monitor` (`metator msg script list`). The shipped `monitor-rules` does this for several monitors at once, workspaces included.

## 5. A window layout

`plugin.toml`:

```toml
[plugin]
id = "two-columns"
name = "Two columns"
version = "1.0.0"
kind = "layout"
icon = "columns"

[requires]
api = 1

[metator]
scripts = ["two-columns.luau"]
```

`two-columns.luau`:

```lua
metator.layout("two-columns", {
    fallback = "grid",
    arrange = function(ctx)
        local a = ctx.area
        local rects = {}
        local left = math.ceil(ctx.count / 2)
        for i, _ in ipairs(ctx.windows) do
            local col = if i <= left then 0 else 1
            local n = if col == 0 then left else ctx.count - left
            local k = if col == 0 then i - 1 else i - left - 1
            local w = if ctx.count == 1 then a.w else a.w / 2
            local h = a.h / n
            rects[i] = { x = a.x + col * w, y = a.y + k * h, w = w, h = h }
        end
        return rects
    end,
})
```

After enabling it, `metator msg action set-layout two-columns` (or a key bound to it) arranges the focused workspace, and `next-layout` includes it in tiling mode. A broken layout falls back to `grid`; three failures in a row disable it, and `victi-shell msg plugin status two-columns` says why.

## 5.1. A shortcut of its own: a window switcher on Super+grave

A shell part may declare shortcuts (docs/plugins.md, §6.1); the plugin hears each press as its action's name, never as a key. Add to `plugin.toml`:

```toml
[[keys.actions]]
name = "switch"
label = "Switch windows"
chord = "Super+grave"

[permissions]
read = ["windows"]
control = ["windows"]

[permissions.why]
read = "the windows to switch between"
control = "focuses the one chosen"
```

and to `main.luau`:

```lua
local windows = {}
victi.system.watch("windows", function(list) windows = list end)

victi.on("key", function(name)
    if name ~= "switch" or #windows < 2 then return end
    -- The window after the focused one, round.
    local next = windows[2]
    victi.system.set("windows", { window = next.id, action = "focus" })
end)
```

The consent says "adds keyboard shortcuts: Super+grave (Switch windows)". If the person's window manager already uses Super+grave, theirs wins: the shortcut stays unbound and Settings, Shortcuts, Plugins says so, where they give it another key. Propose a chord with Super, Ctrl or Alt; Escape, Ctrl+Alt+F-keys, Ctrl+Alt+Delete or BackSpace, Alt+Print, Super+L and Ctrl+Alt+Shift+Escape are refused at install.

### With pictures of the windows

A popup can show the windows as small live pictures: ask for `window_thumbnails` and place `kit.thumbnail{window = ID}` blocks, with the ids the `windows` read gives. The shell draws the pictures; the plugin never has them (its `victi.files`, canvas and requests cannot reach them).

```toml
[shell]
main = "main.luau"
provides = ["indicator", "applet"]

[permissions]
read = ["windows"]
control = ["windows"]
window_thumbnails = true

[permissions.why]
read = "the windows to show"
control = "focuses the one chosen"
window_thumbnails = "shows each window as a small picture in its popup"
```

```lua
local kit = victi.kit
local windows = {}

local function draw()
    local blocks = { kit.heading({ text = "Windows" }) }
    for i, w in ipairs(windows) do
        if i > 8 then break end -- at most 8 a popup
        blocks[#blocks + 1] = kit.thumbnail({ window = w.id, label = w.title })
    end
    victi.popup(blocks)
end

victi.system.watch("windows", function(list) windows = list; draw() end)
victi.on("action", function(id, window)
    victi.system.set("windows", { window = window, action = "focus" })
end)
```

A press on a picture is `action(id, window)`. The consent says it loudly ("SHOWS LIVE PICTURES OF YOUR WINDOWS…"), and while the popup is open the bar names the plugin, with a Stop the person may press. The pictures are small (320 pixels at most) and come at most four times a second, only while the popup is open. The lock, password, polkit and secret prompts, the screen-sharing pickers and windows a rule marks `secret` are blank plates with the app's icon: draw the popup so that it reads well with some of them blank. A thumbnail in a widget, more than 8 in a popup, or one without the grant is an error of the call: `victi.popup` raises it (`pcall` catches it, with why).

### With the screen's colours

With `screen_colour`, a plugin hears each monitor as a few average colours, at most 8 × 8 cells and ten times a second: enough for a light behind the monitor that follows the picture. It is numbers only, and the kit has no colours, so they leave through another grant: here a program of `run` that sets the light (the name is an example; use the program your light comes with). An entry of `run` is the whole command line the plugin may run; its last word `…` lets the plugin add the output's name and the colours. Without it, only `ambient-light` alone could run.

```toml
[permissions]
screen_colour = true
run = ["ambient-light …"]

[permissions.why]
screen_colour = "sets the light behind the monitor to the screen's colours"
run = "the program that sets the light"
```

```lua
-- 2 × 2 cells, twice a second: the light's four corners.
victi.screen.watch({ size = 2, rate = 2 }, function(output, cells)
    if output == nil or cells == nil then
        return -- refused (cells.error says why), or the output went
    end
    local args = { "ambient-light", output }
    for _, c in ipairs(cells) do
        args[#args + 1] = string.format("%02x%02x%02x", c.r, c.g, c.b)
    end
    victi.run(args, function() end)
end)
```

The consent says it loudly ("SEES YOUR SCREEN'S COLOURS…", with what that can tell: docs/plugins.md, §6.4), and while it is served the bar names the plugin, with a Stop the person may press. Ask for the smallest grid and the slowest rate that do the job: a size past 8 or a rate past 10 is an error of the call. It hears values when they change, never for a screen at rest; nothing while the screen is locked (the last values stand); windows marked secret, password and polkit prompts and the screen-sharing pickers count as grey. `victi.screen.unwatch()` stops it, for instance while the light is off.

## 5.2. A keyboard mode: walking the windows with h and l

With the `keyboard_mode` grant, one of its shortcuts may start a **mode**: for a moment the keys it lists are its actions, and every other shortcut rests (docs/plugins.md, §6.1). Add to the switcher of 5.1:

```toml
[[keys.actions]]
name = "walk"
label = "Walk the windows"
chord = "Super+Alt+W"

[permissions]
keyboard_mode = true

[permissions.why]
keyboard_mode = "h and l move the focus while the mode lasts"

[keys.mode]
action = "walk"             # the shortcut that starts it
label = "Walk"
timeout = 5                 # seconds without a key
unlisted = "end"            # any other key ends it ("swallow": ignored)
keys = { h = "previous", l = "next", Return = "done" }
labels = { previous = "Previous window", next = "Next window", done = "Done" }
```

and to `main.luau`:

```lua
local at = 1
victi.on("key", function(name)
    if name == "walk" then
        -- Only here: in the handler of the mode's own shortcut, once.
        victi.keys.mode(function(r)
            if type(r) == "table" and r.error then victi.log("no mode: " .. r.error) end
        end)
    end
end)

victi.on("mode", function(action)
    if action == "done" then victi.keys.leave() return end
    at = at + (action == "next" and 1 or -1)
    if at < 1 then at = #windows elseif at > #windows then at = 1 end
    if windows[at] then victi.system.set("windows", { window = windows[at].id, action = "focus" }) end
end)

victi.on("mode-end", function(why) at = 1 end)
```

While the mode lasts the shell shows a panel with the plugin's name and the keys with their labels, and Esc; the plugin draws nothing of it. It hears `on("mode", name)` for a listed key, never the key itself, and `on("mode-end", why)` once: Escape (always), an unlisted key, its timeout, the lock, a password prompt, the focus going to another screen, `victi.keys.leave()`, or the plugin being turned off. `victi.keys.mode()` anywhere else (at load, in a timer, in another action's handler) is refused, and the mode does not start at the lock or over a password, polkit or secret prompt.

## 5.3. Remapping keys

With the `remap_keys` grant, a plugin may make keys other keys: a table in the manifest, approved with it, that limen applies to the keys before anything else sees them (docs/plugins.md, §6.1, "Key remaps"). The plugin's Luau has nothing to do with it, and cannot change it: the table works while its host is busy, and goes when it is turned off.

```toml
[permissions]
remap_keys = true

[permissions.why]
remap_keys = "Caps Lock as Escape; h j k l as arrows while the layer is on"

[[keys.actions]]
name = "arrows"
label = "Arrow keys on h j k l"
chord = "Super+Alt+A"

[keys.layers]
arrows = "arrows"          # the layer, and the shortcut that switches it

[[keys.remap]]
from = "CapsLock"
to = "Escape"

[[keys.remap]]
layer = "arrows"
from = "h"
to = "Left"

[[keys.remap]]
layer = "arrows"
from = "l"
to = "Right"

[[keys.remap]]
app = "org.example.Editor" # for that app only (a window rule's glob)
from = "Ctrl+h"
to = "BackSpace"
```

Name keys as a US keyboard names them (`a`, `semicolon`, `CapsLock`, `F5`, `Left`): the table is of physical keys, so it stays on the same keys in every layout, and the key it makes types what the person's layout puts there. Modifier keys and Num Lock cannot be named (those are xkb options: `ctrl:nocaps`, `caps:escape`). `victi-plugin check` refuses a table that takes a combination the session keeps, makes one of the plugin's own shortcuts, or leaves no key typing Escape or Return. The person turns it off in Settings, Keyboard, "Plugins' keys", and Ctrl+Alt+Shift+Escape turns every plugin's keys off for the session. It never applies at the lock or in a password, polkit or secret prompt.

## 6. Packing and sharing it

```sh
victi-plugin pack ~/.local/share/victi/plugins/hello      # hello-1.0.0.victiplugin
victi-plugin verify hello-1.0.0.victiplugin
```

Someone else installs it with `victi-plugin install hello-1.0.0.victiplugin` (or a double click, or Settings → Plugins → Install from file or address…), sees what it asks for, and enables it. Sign it with `--sign KEY` (minisign) if you want its signature shown. There is no store: share the file, or a link to it.

## 7. Checklist

- `victi-plugin check ID` passes; `verify` of the package passes.
- Nothing names a colour, a font or a size; icons are names from the kit's set (`victi-plugin verify` lists them when one is unknown); tones are roles.
- Every permission has its `why`, and asks for no more than the plugin uses.
- Its shortcuts have a modifier, a label a person understands, and do nothing surprising when pressed twice.
- Window thumbnails only in a popup, only of windows the person would expect, and the popup still makes sense when some are blank plates.
- The screen's colours only while they are used, at the smallest grid and the slowest rate that do the job.
- Timers no faster than needed, and work stopped while nothing of it is shown (`open`/`close`).
- It looks right in dark, light and high contrast, and at a large font: switch them in Settings while its popup is open.
