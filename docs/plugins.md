# Plugins: small additions that work under any look

Written for release 0.3.0. A **plugin** adds one thing to the desktop: an indicator in the panel with its popup, a widget on the desktop, results in the launcher, an automation that runs without an interface, or a window layout. Many plugins are enabled at once, and each works under every look; a look stays one. This document is the specification: the model, the manifest, the permissions, the life of a plugin, its limits, and what a look does to show plugins. The guide with a complete example of each kind is [writing-a-plugin.md](writing-a-plugin.md).

Background: [looks.md](looks.md) (the package format, the content hash, approvals and signatures plugins share with looks), metator's `docs/scripting.md` (the Luau engine, its sandbox and its budgets, which plugins use as they are), victi-shell's `docs/architecture.md` (the supervisor), victi-config's settings interface (`settings::iface`).

## 1. The model

| | A look | A plugin |
|---|---|---|
| How many | one at a time | any number at once |
| What it changes | how the whole desktop looks, or which shell runs | adds one thing; never changes how anything looks |
| Logic | none (style), or scenes with their Luau (parts, shell) | Luau only, in a sandbox, through a narrow API |
| Drawing | its own (scenes, a whole shell) | **none**: it says what to show as data, the look draws it |

Three kinds in this version:

- **Shell additions** (`kind = "shell"`): a panel indicator (icon, text, tooltip, state, menu), an applet popup, a desktop widget, search providers for the launcher. The plugin's Luau runs in a **host process of its own** (§5) and hands the shell data: what the indicator says, a tree of **kit** elements for the popup and the widget (§4), results for a query. The look draws all of it with its own components, so a plugin is always in the look's one style, and changes with it.
- **Automation** (`kind = "automation"`): logic without an interface: hooks on what happens (an output appears, a window opens), timers, rules. Either in metator (the window manager's script engine: windows, workspaces, outputs) or in a host process (anything else the plugin's permissions allow), or both.
- **Window layouts** (`kind = "layout"`): a layout metator arranges tiled windows with, written as metator's scripted layouts are.

Not in this version: compositor effects, plugins that draw, replace a part of the shell or change the look.

**Luau only.** A plugin's metator part is loaded by metator's existing script engine (`src/script/`: a VM per script, the sandbox, the step budget, the 100 ms deadline, the memory cap) exactly as a loose script of `~/.config/victi/metator/` is; a plugin is the packaged form of such scripts. Loose scripts keep working unchanged. A plugin's shell part runs in a host built on the same Luau with the same budgets.

## 2. Where plugins live, and which are on

- System: `victi/plugins/ID/` in each of `$XDG_DATA_DIRS` (`/usr/share/victi/plugins/ID/`), shipped by packages. User: `$XDG_DATA_HOME/victi/plugins/ID/` (`~/.local/share/victi/plugins/ID/`). The user's folder wins for the same id, except for VictiDE's reserved ids (`victi`, `victi-*`, `org.victide.*`), which only the system folder may hold. `VICTI_PLUGINS_SYSTEM` names the system folders outright (tests, a build tree), as `VICTI_LOOKS_SYSTEM` does for looks.
- **Which are enabled** is the person's, in `victi.toml`:

  ```toml
  [plugins]
  enabled = ["weather", "system-monitor"]

  [plugins.options.weather]
  location = "Lisbon"
  units = "metric"
  ```

  A plugin is never enabled by installing it, by a package, or by a look. A plugin that is enabled but not installed, not approved or needing a newer VictiDE is listed with why, and nothing of it runs.
- A plugin's own data: `$XDG_DATA_HOME/victi/plugin-data/ID/` (files it writes, and `store.json`, its key-value store). Removing a plugin leaves its data; `victi-plugin remove ID --data` takes it too.

## 3. The manifest: `plugin.toml`

```toml
[plugin]
id = "weather"                  # a slug, or reverse-DNS: org.example.weather
name = "Weather"
version = "1.0.0"               # X.Y.Z
author = "VictiDE"
licence = "GPL-3.0-only"        # an SPDX expression
description = "The temperature in the panel, the forecast in its popup."
kind = "shell"                  # shell | automation | layout
icon = "cloud-sun"              # a kit icon (§4.4): Settings' list, the indicator's default

[requires]
api = 1                         # the plugin API level it is written against (§7)
victide = ">=0.3.0"             # as a look's: comparisons joined by commas

[shell]                         # logic run in a host process of its own
main = "main.luau"
provides = ["indicator", "applet"]   # indicator | applet | widget | search
timer = 900                     # seconds: the fastest timer it sets (at least 1)
search = { prefix = "", why = "" }   # with "search": the words that make the launcher ask it first

[metator]                       # scripts metator loads (layouts, rules, hooks, timers)
scripts = ["layout.luau"]

[permissions]                   # nothing but what is here (§6)
network = ["api.open-meteo.com", "geocoding-api.open-meteo.com"]
run = []
read = []
control = []
clipboard_history = false
clipboard_write = false
notify = false
wm = []                         # what its metator scripts may do beyond layouts and hooks

[permissions.why]               # one line each, shown with the permission
network = "asks Open-Meteo for the forecast of the place you choose"

[options.location]              # its own settings, shown as rows (§8)
kind = "text"
label = "Place"
help = "A town's name, or latitude and longitude"
default = ""

[options.units]
kind = "choice"
label = "Units"
choices = [{ value = "metric", label = "Celsius, km/h" }, { value = "imperial", label = "Fahrenheit, mph" }]
default = "metric"
```

- **id**, **version**, **requires.victide**: as a look's ([looks.md](looks.md), §1). **requires.api**: a whole number, required. Unknown keys anywhere are an error.
- **kind** says what Settings calls it; it must fit what the plugin has: `shell` has `[shell]` providing at least one of `indicator`, `applet`, `widget`, `search`; `layout` has `[metator]`; `automation` has `[metator]` or a `[shell]` that provides nothing.
- **[shell]**: `main` is the Luau file the host runs (other `.luau` files of the plugin are reached with `require("name")`, inside the plugin's folder only). `provides` declares what it shows; showing something it does not declare is an error at run time. `applet` needs `indicator` (the popup opens from it). `timer` is the floor for its timers (§5.4): a timer asked for faster runs at the floor, and the floor is never under 1 second.
- **[metator]**: `scripts`, the Luau files metator loads, each named `plugin:ID` (one file) or `plugin:ID/NAME` (several) in its logs and `metator msg script list`.
- **[options.KEY]**: §8.
- **No colours, fonts or sizes.** There is no key for them, and `verify` refuses a plugin whose Luau writes a literal colour (`"#3584e4"`, `rgb(…)`, `hsl(…)`), or sets `color`, `colour`, `background`, `font`, `family`, `radius`, `corner` or `size_px` in a table (§4.5).

What a plugin folder may hold, checked by extension and content: `plugin.toml`, Luau (`.luau`), pictures (PNG, JPEG, WebP, SVG) for canvas images, plain text (`README`, `LICENSE`, `.md`, `.txt`) and data (`.json`, `.toml`) read with `victi.files.own`. No scenes, no shaders, no fonts, no executables, no links, nothing else. At most 512 files, 1 MiB each Luau file, 16 MiB a file and 32 MiB in all.

## 4. The kit: what a plugin shows

A plugin never draws. It hands the shell **data**, and the look draws it with its own components.

### 4.1. The indicator

```lua
victi.indicator({
    icon = "cloud-sun",          -- a kit icon
    text = "14°",                -- short: at most 24 characters are shown
    tooltip = "Lisbon: clear, 14 °C",
    state = "normal",            -- normal | active | attention | warning | busy | idle
    menu = {                     -- its right-click menu (optional)
        { id = "refresh", label = "Refresh now" },
        "-",                     -- a separator
        { label = "Units", items = {     -- a submenu (one level deep)
            { id = "metric", label = "Celsius", checked = true },
            { id = "imperial", label = "Fahrenheit", checked = false },
        } },
    },
})
victi.indicator(nil)             -- hidden
```

A menu has at most 24 items, a submenu's counted; a submenu is opened, not chosen (its `id` may be left out), and holds no submenu of its own. `idle` is an indicator with nothing to say now: VictiDE's bar draws it as `busy`, and a look's tray may hide it (§10). A plugin may carry an `icon.png` in its folder (at most 256 KiB, a PNG up to 1024 pixels a side): a look's tray shows it besides the kit's icon; VictiDE's bar always draws the kit's icon.

A press on it opens the applet's popup when the plugin provides one (the plugin hears `open`), else the plugin hears `press`. The middle button is `press` with `"middle"`; the wheel is `scroll` with `1` or `-1`.

### 4.2. The popup and the widget

`victi.popup(tree)` and `victi.widget(tree)` give the whole content of the applet's popup and of the desktop widget: a list of **blocks**, top to bottom. Each call replaces the last; the host sends only what changed.

```lua
local kit = victi.kit
victi.popup({
    kit.stat({ icon = "cloud-sun", value = "14°", label = "Clear · Lisbon" }),
    kit.card({
        kit.row({ label = "Feels like", value = "12°" }),
        kit.row({ label = "Wind", value = "9 km/h" }),
    }),
    kit.buttons({ kit.button({ id = "refresh", label = "Refresh", icon = "arrows-clockwise" }) }),
})
```

| Block | Fields | What the look draws |
|---|---|---|
| `heading{text}` | | a section's title |
| `text{text, style, tone}` | `style`: `body`, `secondary`, `caption`, `large`, `display`; at most 512 characters, wrapped | words |
| `stat{value, label, icon, tone}` | | a large figure with its label and icon |
| `row{label, sub, icon, value, tone}` | | a line of a list of facts: label, its value on the right |
| `toggle{id, label, sub, on}` | | a switch row |
| `slider{id, label, value, min, max, step}` | | a slider row |
| `button{id, label, icon, style}` | `style`: `normal`, `primary`, `danger` | a button on a line of its own |
| `buttons{button, …}` | at most 4 | buttons side by side |
| `list{id, items, max}` | `items`: `{id, title, subtitle, icon, value}`; `max` rows shown (at most 50) | rows that can be chosen |
| `field{id, text, placeholder, secret}` | `text` at most 256 bytes | a text field: a press on it (or Enter on it from the keyboard) writes in it, with all a field of the shell has (an input method, the selection, Ctrl+C, Ctrl+X, Ctrl+V and Ctrl+A inside it, undo); Enter sends its words. `secret = true` shows dots for what is typed (a key, a token); it starts empty whatever `text` says, what was typed is emptied once sent or left, and it is never in any scene's line. A popup or widget with a field never asks in a login's words (`password`, `passphrase`, `unlock`, `sign in`, `log in`, `type your`, `enter your`, in a few languages) nor shows a row of a password field's dots, anywhere in its blocks, however written (read as a person reads them: look-alike letters, accents and invisible characters taken off, letters written apart and the blocks' texts in order put together; words drawn on a canvas are not read): it cannot pass for VictiDE's password dialog, which it is never drawn as (the kit's own field, under the plugin's name). Say what the field is for in other words ("API token", "Wi-Fi key") |
| `progress{value, label, tone}` | `value` 0 to 1 | a bar |
| `icon{name, label, tone}` | | an icon on a line of its own, large, with an optional caption |
| `separator{}` | | a hairline |
| `card{block, …}` | not inside another card | its blocks on one card of the look's |
| `canvas{height, items}` | `height` 24 to 240 px; width is the popup's or widget's | §4.3 |
| `thumbnail{window, label}` | `window` an id the `windows` read gave; `label` at most 120 characters; a popup's only, at most 8, and only with `window_thumbnails` (§6.3) | a live picture of that window, drawn by the shell (a blank plate with the app's icon for a protected or secret window); a press is `action(id, window)` |

A popup holds at most 32 blocks (cards' blocks counted, and each item of a list), a widget 24. Its width is the look's (a popup's, a widget's size step); its height follows its blocks, and the look scrolls a popup taller than the screen. Every `id` is the plugin's own word (at most 64 characters).

What a person does with them comes back as `action`: `victi.on("action", function(id, value) … end)`: a button (`value` nil), a toggle (`true`/`false`), a slider (the number, once let go), a list row (its item's `id`), a field (its text, on Enter, exactly as written). The popup's opening and closing are `open` and `close` (with `"popup"`), a widget shown or hidden on a desktop `open`/`close` with `"widget"`: a plugin can stop its work while nothing of it is seen.

**The keyboard in a popup** is the bar's own sheets' (`bar/modules/plgsheet.scn`): a popup opened from the keyboard (the bar's ring on the indicator, Enter) starts with the ring on its first control; Tab and Down go to the next control, Shift+Tab and Up to the one before (a list's items one by one; Tab goes round), Left and Right go along a row of buttons or step a slider, Enter and Space press (Enter on a field writes in it, and Enter again sends its words), Escape in a field leaves it, and Escape otherwise closes the popup with the ring back on its indicator. The ring is the look's focus ring. Keys reach a plugin only as the `action` of what they pressed, and the words of its own field: never anything typed elsewhere.

### 4.3. The canvas

For graphs and pictures, in a box `height` tall and as wide as the block, with coordinates from `0, 0` (top left) to `1, 1` (bottom right) so a graph fits any width:

```lua
kit.canvas({ height = 72, items = {
    { kind = "area", points = cpu, tone = "accent" },      -- {x1, y1, x2, y2, …}, filled to the bottom, light
    { kind = "line", points = cpu, tone = "accent", width = 1.5 },
    { kind = "line", points = mem, tone = "accent2", width = 1.5 },
    { kind = "rect", x = 0, y = 0.5, w = 1, h = 0.002, tone = "muted" },
    { kind = "circle", x = 0.98, y = 0.2, r = 0.02, tone = "warning" },
    { kind = "text", x = 0.01, y = 0.05, text = "CPU", tone = "secondary" },
    { kind = "image", x = 0, y = 0, w = 0.2, h = 1, src = "moon.png" },   -- a picture of the plugin's
}})
```

At most 4 lines or areas of 128 points each, 32 other items. Colours are **tones**, never values (§4.5); a line's `width` is 1 to 4 px.

**Pictures** come from two places only: a file of the plugin's own folder (`src = "moon.png"`: `.png`, `.jpg`, `.webp`, inside the folder, no link out of it), or one it fetched through its network grant, asked for as a picture:

```lua
victi.http.request({ url = "https://tile.example.org/7/63/42.png", picture = true }, function(r)
    if r.ok then
        tile = r.picture                -- "pic:…": its name, for an image's src
    end
end)
```

Either is decoded **in the plugin's host process**, never in the shell: PNG, JPEG, WebP or GIF (its first frame), at most 4 MiB as it is and 4096 pixels a side, fitted into 256 × 256 and written again as a plain PNG of at most 120 KiB (a busier one is made smaller). Only that PNG reaches the shell, which checks its header, keeps it in the session's runtime folder (`$XDG_RUNTIME_DIR/victi/plugin-pictures/`, removed with the plugin) and draws it with the scene's own picture reader. A plugin keeps 8 pictures at most (the oldest forgotten), a canvas shows 4; an SVG, or a name that is not one of its pictures, is an error of the call. A fetched picture's bytes are never handed to the plugin's Luau.

### 4.4. Icons and tones

- **Icons** are names of the kit's icon set: the shell's glyphs (Phosphor's names: `cloud-sun`, `cpu`, `calculator`, `clipboard-text`, `squares-four`, `monitor`, `bell`, `wifi-high`, `battery-full`, `thermometer`, `wind`, `drop`, `arrows-clockwise`, `gear`, `play`, `pause`, `warning`, `check`, `x`…; `victi-plugin verify` refuses a name not in the set and lists the set). A look's icon font replaces their drawing, never their names.
- **Tones** are the look's colour roles: `normal` (the text colour), `secondary`, `muted`, `accent`, `accent2`, `success`, `warning`, `danger`. The look says what each is, in each scheme and in high contrast.

### 4.5. Why no colours

So that every plugin is in the look's one style, and stays legible when the person switches between dark, light and high contrast, a plugin carries no colour, font, radius or size. The kit refuses them at run time (an unknown field of a block is an error of the call), and `victi-plugin verify` refuses them before install: a string that is a colour (`"#rgb"`, `"#rrggbb"`, `"#rrggbbaa"`, `rgb(`, `rgba(`, `hsl(`), or a table field named `color`, `colour`, `background`, `font`, `family`, `radius`, `corner` or `size_px`, anywhere in its Luau.

### 4.6. Search providers

```lua
victi.search(function(query)
    return { { id = "r1", title = "42", subtitle = "6 × 7", icon = "calculator" } }
end)
victi.on("result", function(id) … end)      -- the person chose one

-- A provider that must ask first (a file, the clipboard history, the
-- network) takes a second parameter and answers through it, now or later:
victi.search(function(query, reply)
    victi.clipboard.history(function(list) reply(matches(list, query)) end)
end)
```

The launcher asks every enabled provider when the words have not changed for 120 ms (as it asks for files), shows at most 8 results of each under the applications, in the order the providers were enabled; a provider whose `prefix` the query starts with is asked first and its results come first. The function runs within the call budget (§5.3) and gives at most 8 results. **Every answer is tagged with the words it answers**: what the providers gave within 300 ms is shown together; a provider that answers later (up to 3 s) adds its results then, while those words are still the ones in the launcher; an answer to words typed before (a `reply` called after the next query was asked) is dropped by the host, by the supervisor and by the launcher, and a `reply` called twice answers once. A row shown is chosen only while it answers the words in the field.

## 5. How a plugin runs

### 5.1. Processes

- **Nothing runs for a plugin that is not enabled**: no process, no VM, no thread, no timer, no file watched beyond what VictiDE watches anyway. With no plugin enabled, the shell and metator do exactly what they did before plugins existed (§10).
- **A shell part runs in its own host process**: `victi-shell plugin-host`, started by the shell's supervisor, one process per enabled plugin, talking to the supervisor over a pipe (JSON lines). The process has: `PR_SET_NO_NEW_PRIVS`; the supervisor's death as its own (`PR_SET_PDEATHSIG`); an address-space limit (`RLIMIT_AS`, 1 GiB) and no core files; at most 64 open files; `nice` 10; its working folder is its data folder (the programs it runs start in the home folder, never there: the plugin writes that folder); a clean environment (`HOME`, `LANG`, `PATH`, `XDG_*`, nothing else). It has no Wayland connection, no D-Bus connection and no socket of the shell: the plugin's Luau reaches only the API of §6; the host's own code (VictiDE's) makes the requests and runs the programs that API allows, and asks the supervisor for system state and the clipboard history.
- **A metator part runs in metator**, as the loose scripts do (metator's `docs/scripting.md`, "Safety"): a VM of its own per file, the sandbox, the memory cap, the step budget and the deadline, the fallback layout, three failures in a row disabling it.

### 5.2. The sandbox

The host's Luau has what metator's has: the base library, `string`, `table`, `math`, `coroutine`, `utf8`, `bit32`, `buffer`, `vector`; no `io`, `os`, `debug`, `loadstring`, `load`, `dofile`, `getfenv`, `setfenv`, no native modules; Luau's sandbox on (the libraries and `victi` are read-only). `require("name")` loads `name.luau` of the plugin's own folder and nothing else. Every Luau file is loaded as text only: a file of compiled Luau (bytecode, which Luau would run unchecked: it starts with a byte below a tab or holds a NUL) is refused at install (`victi-plugin verify`) and by the host. `victi.json.encode`/`decode`, `os.time()`-like `victi.now()` and `victi.date(fmt)` are given.

### 5.3. Budgets

| | |
|---|---|
| Each call (an event, a timer, a search, a callback) | 2,000,000 steps and 100 ms, checked by Luau's interrupt as metator does; past either the call fails and keeps failing until it returns, so `pcall` does not escape it |
| The main file's top level | 10 times that: 20,000,000 steps and 1 s |
| Memory | 64 MiB of Luau heap: an allocation past it fails inside the call; the process's address space 1 GiB |
| Failures | 3 failed calls in a row (errors, cut-offs, a tree the kit refuses) and the plugin stops, marked **failed** with the last reason; it is started again when its files change, its options change, or it is enabled again |
| Answers | the host answers each message of the supervisor within 3 s; a host that does not is **stopped** (SIGKILL) and counted as a crash |
| Crashes | a host that exits or is stopped is started again after 1, 2, 4, 8 and 16 s; the sixth crash within 10 minutes marks it **failed** ("stopped 6 times in 10 minutes; the last time: …") until it is enabled again or its files change |
| Requests | at most 4 network requests and 2 programs at once; each 10 s at most (`timeout`, up to 30 s), 1 MiB of answer, 64 KiB of request body |
| What it shows | popup 32 blocks, widget 24, indicator text 24 characters, each text 512, a canvas 4 × 128 points and 32 items; a tree of more than 64 KiB is refused |

The watchdog is driven by what is asked, never by a clock: the supervisor only waits for an answer when it has asked something (an event, a query), so an idle plugin wakes nothing (§5.4). The panel never waits for a plugin: what the bar draws is the last data the supervisor has, a press is queued to the host, and a host that hangs is stopped without the bar noticing.

### 5.4. Timers and idle cost

`victi.after(seconds, f)`, `victi.every(seconds, f)` and `victi.cancel(id)`: at most 16 per plugin. A timer runs no faster than `[shell] timer` and never under 1 s; **timers are coalesced**: they run at whole seconds of the clock, and every timer due within the same second runs in one wake-up. A host with no timer due and nothing asked sleeps in `poll` with no timeout: **an idle plugin costs no wake-ups**. The floor: a plugin with `timer = T` wakes at most once every `T` seconds by itself (and at most once a second whatever it declares); the shipped ones say theirs (§11).

A metator part's timers are metator's (`metator.after`, `metator.every`, at least 10 ms; at most 64): as a loose script's.

### 5.5. States

`victi-shell msg plugin list` and Settings say, for each installed plugin, one of: `disabled`, `needs-approval` (enabled, but its files are not the approved ones), `unsupported` (enabled, needs a newer VictiDE or API: "needs plugin API 2; this VictiDE has 1"), `starting`, `running`, `restarting` (a crash, waiting its back-off), `failed` (with the reason). A metator part's state is metator's (`running`, `failed`, `disabled`).

## 6. Permissions

A plugin can do only what its manifest declares under `[permissions]` and the person approved. Everything is checked where it happens (the API function refuses: "weather has no permission to reach example.com"), not only at install.

| Permission | What it gives | How it is narrowed |
|---|---|---|
| (always) | its own data folder and a key-value store (`victi.files`, `victi.store`), its own folder read-only (`victi.files.own`), the time | names inside the folder only: relative, no `..`, no links followed; 16 MiB in all, store 1 MiB |
| `network = ["host", "*.host"]` | `victi.http.request` to those hosts | HTTPS only (TLS checked); a host exactly as listed, `*.example.org` for its subdomains; redirects followed (at most 3) only to listed hosts; the limits of §5.3; done by VictiDE's request function in the host (`curl` run with `--proto =https`, no `.netrc`, no cookies, no configuration file, its argument list built by VictiDE), never a socket the plugin's Luau opens |
| `run = ["name arg …"]` | `victi.run({"name", "arg", …}, f)` (`f` gets `{ok, code, out, err}`) | **a whole command line**: what the plugin runs must be one of its entries word for word; a last word `…` (or `...`) lets more words follow, and only then (`run = ["date"]` runs `date` and never `date -u`). The program by its name, found only in the system's folders (`/usr/local/bin`, `/usr/bin`, `/bin`, the `sbin`s, `/run/current-system/sw/bin`; never a path, never the plugin's own file); the arguments as a list, no shell; stdin empty; in its environment only `PATH`, the language, the time zone, `HOME` and `VICTI_PLUGIN_ID` (the plugin's id), never the runtime folder, the session bus, the display or a look's token; started in the home folder; 10 s; 1 MiB of output. It runs in a box of its own (a user, PID and mount namespace: it sees only its own processes, and nothing it starts, not even a program that forks twice and leaves its session, gets out from under the box, which ends with the plugin's host; the program is never root there, so a set-user program does not run as another user). A program that carries `VICTI_PLUGIN_ID`, or descends from one that does, is held by the shell's socket to what a look's part may send of nobody's scenes (it presses nothing of the bar, a dock or the tray, hands nothing over, changes no setting: victi-shell's `gate::plugin_may`) and by metator's to reading the state without a secret window's title and the view's actions (metator's docs/ipc.md); it finds neither socket by itself. The rules are a look's part's, from the same code (victi-config's `run` module): never a program that runs any program or code it is given (a shell, an interpreter by any version, `python3.12`, `perl5.38`, `node18`, any `…awk`, `env`, `xargs`, `timeout`, `nice`, `sudo`, `make`, an editor, a terminal with a command), never words that make a plain program run another (`git -c` or `git config`, `find -exec`, `tar --to-command`, `ssh -o`, `rsync -e`; an entry of `git`, `find`, `tar`, `rsync`, `ssh`, `sed`, `less` or `man` ending in `…` is refused), `victi-shell` only with the orders a look's part may give and never the bar's or a dock's events nor a hand-over between a look's parts, `metator msg` only `action`. Checked at install and enable, and again by the host at every call. The approval says each entry as a look's: what it does in plain words only for what VictiDE understands with its words ("runs `date` and reads what it prints"), any other in capitals, as able to do anything you can |
| `read = [...]` | `victi.system.get(what, f)`, `victi.system.watch(what, f)` (`f` hears it as it is at once, then each change) | each one separately, every one served (table below): `windows`, `outputs`, `workspaces`, `layout` (keyboard), `battery`, `volume`, `network`, `media`, `notifications`, `load` (CPU, memory, disks, temperatures, load averages; read on a timer, it has nothing to watch) |
| `control = [...]` | `victi.system.set(what, args, f)` (`f`, optional, is called with `true` once it is done, or `{error = …}`) | each one separately, and never given by `read`: `windows` (`{window = ID, action = "focus" \| "close" \| "minimize" \| "move", workspace = N}`, ID as the `windows` read gives it, of a window that is there), `workspaces` (`{workspace = N}`), `volume` (`{volume = 0 to 1.5}`, `{step = ±0.05}`, `{muted = true \| false}`), `media` (`{action = "play" \| "pause" \| "play-pause" \| "next" \| "previous" \| "stop"}`, to the player that plays, else the paused one), `notifications` (`{dnd = true \| false}`), `night-light` (`{on = true \| false}`). `windows` **said loudly**: "FOCUSES, CLOSES, MINIMIZES AND MOVES ANY WINDOW: a window it focuses gets what you type next" |
| `clipboard_history = true` | `victi.clipboard.history(f)` (`f` gets `[{id, text, when}]`), `victi.clipboard.restore(id)` | **said loudly**: "can read everything you copy while VictiDE keeps it (the clipboard history)". Only through VictiDE's clipboard history service (the supervisor's, `[clipboard]` of shell.toml): never the live clipboard, never what a password manager marks secret, nothing while the session is locked or the history is off |
| `clipboard_write = true` | `victi.clipboard.copy(text)` | text only, through the history service, which offers it as its own |
| `notify = true` | `victi.notify{title, body}` | the plugin's name shown as the sender; at most one a minute |
| `remap_keys = true` | `[[keys.remap]]` in the manifest: keys made other keys, in every window or a window rule's app ids, with named layers its own shortcuts switch (§6.1, "Key remaps") | **said loudly**: "CHANGES WHAT KEYS DO: N keys remapped in every window…". The table is the approved manifest's, applied by limen; never at the lock, in the greeter, in a password, polkit or secret prompt or a portal picker; Escape and Return always typable; no reserved combination as a source or a target; off in Settings, Keyboard, and for the session with Ctrl+Alt+Shift+Escape |
| `window_thumbnails = true` | `kit.thumbnail{window = ID}` in its popup (§4.2, §6.3) | **said loudly**: "SHOWS LIVE PICTURES OF YOUR WINDOWS in its popup: small (320 pixels at most, 4 a second, only while its popup is open); it can place them but never read them; never of the lock screen, a password, polkit or secret prompt, a portal picker or a window marked secret (Settings, Window rules), which show a blank plate with the app's icon". The pictures are the shell's: the plugin has the window's id only |
| `screen_colour = true` | `victi.screen.watch({size = N, rate = R}, f)`, `victi.screen.unwatch()`: each output as `N` × `N` average colours (§6.4) | **said loudly**: "SEES YOUR SCREEN'S COLOURS: each monitor as 8 × 8 average colours, up to 10 times a second, only while it asks and runs; …". At most 8 × 8 cells an output and 10 a second, whatever it asks; only while it asks, runs and was not stopped; computed by limen from the frame it composes, with secret windows, password, polkit and secret prompts, portal pickers and the lock counted as grey; nothing while the screen is locked; numbers only, never a picture |
| `window_effects = true` | `[effects.HOOK]` in the manifest: shaders limen draws windows with at its hooks (as a look's, docs/looks.md) | said: "changes how windows open, close and move"; checked as a look's effects are; the person's choice of VictiDE's own per hook (Settings, Appearance, Look effects) wins |
| `arrange = true` | `victi.arrange.place(item, place, {before = ITEM \| at = N}, f)`, `victi.arrange.hide(item, f)`, `victi.arrange.reset(f)`, `victi.arrange.places(f)` (the places, what each shows, who put it there) | **said loudly**: "CAN HIDE, MOVE AND ADD THINGS IN YOUR PANEL AND MENUS (never the recording or screen-reading indicators, nor Lock); what it changes is undone when it is turned off, and your own arrangement always wins". Only through the same data as the person's (looks.md, "Places and items"): at most 32 changes, kept by the shell while the plugin runs, recorded with its id and shown in Settings ("moved by NAME"), gone when it is turned off, stops or loses its approval; never `capture`, `screen_sampling`, `privacy`, `lock` or `menu_lock` (refused in the plugin and again in the shell); under a shell look its changes wait |
| (a metator part) | layouts, rules, hooks, timers, and reading the windows: titles, programs, where each is, which has focus | **said** whether or not `read` lists `windows`: "reads the open windows: their titles (never a secret window's) and programs, where each is and which has focus". A secret window's title (a window rule's `secret`, a password, polkit or secret prompt, a portal picker) is empty in everything the script is told: the read API, every hook (a title change's old title too), a layout's windows, and no rule of the plugin's applies to it (metator's docs/scripting.md, "Plugins' scripts"). And **said**, kept as the line `metator` (an update that adds a metator part is asked again): "arranges your windows: as one opens it can choose its layout, its size, whether it floats and its column's width, and its own layouts place the windows of a workspace you set to one; never a password, polkit or secret prompt, a portal picker or a window marked secret, which open as VictiDE places them". Its rules set only that without `wm = ["control"]`: what moves the keyboard or covers windows (`focus`, `always_on_top`, `fullscreen`, `maximized`, `opacity`, `position`, `snap`, `workspace`, `output`, `all_workspaces`) needs `control`, whose line says it. A secret window keeps the fallback's place in a plugin's layout, is never hidden by one, and nothing the plugin asks is applied while one has the focus (metator's `script::engine::RULE_PROPERTIES` and `PLUGIN_API`, the table of every door) |
| `wm = [...]` (metator part) | beyond layouts, rules and hooks, which every metator part has: `control` (focus, close, float, move, size windows; switch layouts), `bindings` (`metator.bind`, `metator.action`), `spawn` (`metator.spawn`: only the command lines of `run`, matched whole as the host matches them) | the commands not granted are not in its `metator` table. `control` **said loudly**: "MOVES, FOCUSES AND CLOSES ANY WINDOW, …; AS A WINDOW OPENS IT CAN KEEP THE KEYBOARD FROM IT, KEEP IT ABOVE THE OTHERS, MAKE IT FULL SCREEN OR SEE-THROUGH, PLACE IT AND SEND IT TO ANOTHER WORKSPACE OR SCREEN: a window it focuses gets what you type next, …" (the rest of what its rules may set); never to a password, polkit or secret prompt, a portal picker or a window marked secret; its `run` reaches VictiDE's actions and the plugin's own, never another script's. `bindings`: keys with Super, Ctrl or Alt or a function or media key only (never one that types), each running an action of the plugin's, never `spawn` by name. `spawn`: the program runs as `run`'s do above (the system's folders, the home folder, the same environment, no display: it cannot open a window), started by metator with `VICTI_PLUGIN_ID` set, said "starts the programs it lists, as said beside each: … with none of your windows, nor the session's bus, nor the shell's or the window manager's controls" |

What each `read` gives (`get` and each change of a `watch`):

| `read` | The value | From |
|---|---|---|
| `windows` | `[{id, app_id, title, output, visible}]` | metator's state, as the bar has it; the title of a window marked secret (a window rule's `secret`, a password manager's, a password, polkit or secret prompt's) is empty, in what it gets and in what it watches, by the rule a look's part is told windows with |
| `outputs` | `[{name, focused, primary, rect}]` | the same |
| `workspaces` | `[{output, index, active, occupied}]` | the same |
| `layout` | `{layout, keyboard}` (the layout's mode and the keyboard layout's name) | the same |
| `battery` | `{present, percent, charging, full}` (the machine's battery, not a mouse's) | the kernel's power-supply class, read on its events (and a look a minute while one is there and watched: a charge's percent has no event of its own) |
| `volume` | `{present, volume, muted}` of the default output, `volume` 0 to 1.5 | the sound server (PulseAudio's protocol, which PipeWire speaks), its subscription |
| `network` | `{online, connecting, kind, name, connectivity}` (`kind`: `wifi`, `ethernet`, `vpn`, `mobile`, `bluetooth`, `other`; `name` the connection's, never an address) | NetworkManager's properties; without it, the kernel's routing messages |
| `media` | `{present, playing, status, title, artist, album, player}` | the MPRIS players on the session bus, their changes (no cover, no file, no position) |
| `notifications` | `{count, dnd}` (how many the centre holds, never what they say) | the shell's notification centre |
| `load` | `{cpu, cores, memory, disk, temperatures}` | read by the host itself from `/proc` and `/sys` |

**One source, fanned out, and nothing while nobody watches**: the supervisor reads the battery, the volume, the network and what plays once for every plugin that watches it, never a connection per plugin (a host has no socket but its pipe). A source starts when the first plugin watches it and ends when none does; a `get` with none running is read once and nothing stays open. A plugin that watches nothing costs nothing.

**Never, for any plugin** (no permission names them, and the API has no way to them): passwords and the secret and polkit dialogs, the lock, the login screen, the portal's pickers, keyboard input outside its own popup's field, the screen's pixels (window thumbnails are drawn by the shell where a plugin places them, never given to it: §6.3; the screen's colours are 8 × 8 averages at most: §6.4), the live clipboard, the session's processes, another plugin's data, VictiDE's settings files (a plugin's own options are given to it; it cannot write them).

**Shown at install and approved by the person.** `victi-plugin install` and Settings' install dialog list each permission in words with its `why`; nothing is installed without a yes. **Approval is bound to the content hash** (SHA-256 over every file's path, executable bit and SHA-256, the manifest included: looks' `scan::content_hash`), kept in `$XDG_STATE_HOME/victi/plugin-approvals.toml` with what was approved. Changed files ask again, and **at once**: the folder of every running plugin is watched (inotify, one thread only while some plugin runs, asleep until a file changes), and a plugin whose files no longer hash to the approved ones is stopped there and then, its state "needs approval", why "changed: approve again", until it is approved again (Settings, or `victi-plugin approve ID` and `msg plugin restart ID`). A file touched or written back the same changes nothing. An update that asks for no more than what was approved is carried over (said); one that asks for more must be approved, its new asks marked. **An upgrade of VictiDE never withdraws an approval of unchanged files**: the approval is of the files, whatever a newer VictiDE reads in them (`Approvals::standing`, the same function as looks'). The shipped plugins are approved the same way when the person enables them.

### 6.1. Keys

A shell part may declare shortcuts, and with a grant of its own a keyboard mode (`[keys]`, victi-config's `plugin::keys`). Everything below is checked at install and at every load; a manifest that breaks one rule is refused whole.

```toml
[[keys.actions]]
name = "resize"            # what the plugin hears: on("key", "resize")
label = "Resize mode"      # what Settings and the consent call it
chord = "Super+R"          # proposed; none: the person gives one

[permissions]
keyboard_mode = true       # [keys.mode]

[keys.mode]
action = "resize"          # the declared action that may start it
label = "Resize"
timeout = 10               # seconds without a key (1 to 60)
unlisted = "end"           # or "swallow"
keys = { h = "narrower", l = "wider", Return = "done" }
labels = { narrower = "Narrower", wider = "Wider", done = "Done" }  # the panel's words; none: the action's name
```

**Shortcuts** (no grant: shown in the consent as "adds keyboard shortcuts: Super+R (Resize mode)", and part of what is approved, so a new or changed shortcut asks again). Each is listed in Settings, Shortcuts, under **Plugins**, with the plugin's name; the person rebinds or removes it there (`[plugins.keys.ID]` of victi.toml: `action = "chord"`, `""` for removed; Reset gives back what the plugin proposes). A chord the window manager already binds (metator.toml's `[[bindings]]`, its defaults when it has none), the panic combination, or an earlier plugin's shortcut **wins**: the plugin's stays unbound, and its row says by what ("Super+D is already a shortcut in Settings, Keyboard shortcuts: not bound"). metator registers the rest after its own and the scripts' bindings (`plugin-keys`, metator's docs/ipc.md), with no repeat, not at the lock screen, and inhibitable by a window that takes every key; a press is told to the shell as the action's name only (`plugin-key`), never the key, and the plugin hears `on("key", name)`. They go when the plugin is turned off. A chord the session keeps cannot be proposed or chosen: Escape (with any modifier), Ctrl+Alt+F1 to F12 (virtual terminals), Ctrl+Alt+Delete and Ctrl+Alt+BackSpace, Alt+Print (SysRq), Super+L (the lock), Ctrl+Alt+Shift+Escape (the panic combination, which drops plugins' remaps and keyboard modes); nor a key that types (a letter, a digit, Space, Return, Tab or punctuation needs Super, Ctrl or Alt; function and media keys are free).

| Grant | Consent text (as shown; the counts and seconds are the manifest's) | Limits | Refused |
|---|---|---|---|
| (shortcuts, no grant) | adds keyboard shortcuts: CHORD (LABEL), … | 16 actions; names of lower-case letters, digits and '-' (32); labels one line of 60, no character that turns text round or hides | the reserved chords above; a chord proposed twice; a label with hidden characters |
| `remap_keys` | CHANGES WHAT KEYS DO: N keys remapped in every window (or: in the windows of APP, …)[, with N more layers its shortcuts switch]; never at the lock screen or in a password dialog; turn it off in Settings, Keyboard, or with Ctrl+Alt+Shift+Escape for the session | 64 rules, 4 named layers; keys of the table below; an app glob of 128 bytes | a modifier key or Num Lock named; a reserved combination as a source or a target; Escape as a source; a key made itself; a key remapped twice in one layer for the same windows; a rule that makes one of the plugin's own proposed shortcuts; a table, in any layer and for any app it names, that leaves no key typing Escape or Return; a layer whose action is not one of its own shortcuts, is its mode's, or switches two layers; a regular expression as the app |
| `keyboard_mode` | CAN TAKE THE KEYBOARD FOR A MOMENT (a keyboard mode): after its shortcut, the N keys it lists go to it instead of your windows, ended by any other key (or: swallowing any other key), until Escape or T seconds without a key; it is never told what you type, and a panel shows its keys while it lasts | a table of 32 keys, each a key alone or with Shift (Shift only with a letter or a named key); labels one line of 40, each naming one of the mode's actions; timeout 10 s by default, 60 s at most | without `[keys.mode]` (and the reverse); a mode whose `action` is not one of its own shortcuts; Escape in the table; a key with Ctrl, Alt or Super; a key listed twice; a label of no action of the mode; a timeout outside 1 to 60 |

**The keyboard mode** (served). The plugin starts it with `victi.keys.mode(f)` from its handler of the mode's own shortcut (`on("key", action)`), once a press: the host refuses a call anywhere else (at load, in a timer, from another action, a second time in one handler), and the shell checks again that the press came from metator within the last second (`supervisor/src/plugins/mode.rs`). The table metator gets is the approved manifest's, never anything the plugin says at run time. metator then holds the keyboard itself (metator's `src/chrome/keymode.rs`, `plugin-mode` in its docs/ipc.md): a surface of its own on the focused output takes the keyboard as its switcher's and overview's do, so the keys reach metator, not a client, and are matched by what they are on the keymap's first layout (as bindings are). While it lasts every binding of metator.toml, of the scripts and of the plugins is off, except those that cannot be inhibited (the lock, the session menu, the inhibitor's switch); limen's own keys (VT switching) never pass through metator. A listed key is told to the plugin as its action's name (`on("mode", name)`), never the key or a character; a modifier alone does nothing; Escape always leaves; any other key (a listed one with Ctrl, Alt or Super too) ends the mode, or is swallowed if the manifest says `unlisted = "swallow"`. It never starts while the session is locked, while another mode is on (the first wins), while the switcher, the overview or a window menu is open, while a layer surface holds the keyboard (the polkit and network dialogs, the portal's pickers, the launcher, the session menu, the screenshot tool), or while the window of a password, polkit or secret prompt is open (victi-config's `plugin::keys::PROTECTED_APPS`: gcr-prompter, pinentry, the KDE wallet, the polkit agents, the portal backends' pickers). It ends on Escape, after its timeout without a key (each listed key starts the timeout again), at the lock, when such a prompt appears, when its surface loses the keyboard or the focus goes to another output, when the switcher or the overview opens, when the plugin calls `victi.keys.leave()`, stops, is turned off, fails or hangs (its host stopped by the watchdog), on a press outside the panel, and when metator goes away. The plugin hears `on("mode-end", why)` (`escape`, `timeout`, `unlisted`, `lock`, `focus`, `protected`, `ended`, `no-keyboard`); `f` hears `true` once metator took the mode, or `{error = …}`. **The panel** is the shell's, never the plugin's: the plugin's icon and name with the mode's label, each key with its label, and Esc, in the look's style from the kit (the plugins' popup scene, `plugpop/`, its `keymode` surface; under a shell look too), centred near the bottom of the output the mode is on.

**Key remaps** (`remap_keys`). A table of rules, each a key or a combination made another, declared in the manifest and approved with it:

```toml
[permissions]
remap_keys = true

[[keys.actions]]
name = "nav"
label = "Navigation layer"
chord = "Super+Alt+N"

[keys.layers]
nav = "nav"                # a named layer, switched on and off by the plugin's own shortcut "nav"

[[keys.remap]]
from = "CapsLock"          # in every window, the base layer
to = "Escape"

[[keys.remap]]
layer = "nav"              # only while the layer is on
from = "h"
to = "Left"

[[keys.remap]]
app = "org.example.Editor" # a window rule's glob of app ids
from = "Ctrl+h"
to = "BackSpace"
```

- **Keys, not characters.** limen applies the table to the key codes the keyboard sends, **before the keymap** (limen's `src/input/remap.rs`). A Wayland client gets key codes and reads them with the keymap itself, so a remap after the keymap (on keysyms) would have to send a code for a keysym, which has none in many layouts. So a rule names **physical keys, as a US keyboard names them** (`a`, `semicolon`, `bracketleft`, `CapsLock`, `F5`, `Left`; victi-config's `plugin::remap::KEYS`), whatever the layout, and stays on the same keys in every layout. The key it makes types what the active layout puts there: `from = "q" to = "a"` makes the key left of W type a in US English and q in French AZERTY. Modifiers (Shift, Ctrl, Alt, AltGr, Super) and Num Lock can be neither a source nor a target: they are the keymap's (limen.toml's xkb options, `ctrl:nocaps`, `caps:escape`). Caps Lock can.
- **How a rule matches.** A rule with modifiers (`Ctrl+h`) matches when exactly those are held, and the held modifiers are released for the client while the key it makes is pressed (and pressed again after, if still held). A plain rule (`h`) matches whatever modifiers are held and keeps them: Shift+h is Shift+Left under `h` > `Left`; a rule that would make a reserved combination with the modifiers held does not apply (Shift+CapsLock stays Shift+CapsLock under `CapsLock` > `Escape`, Shift+Escape being the session's). A target with modifiers (`Ctrl+Tab`) presses them for the key and releases them at its release. A key's release always follows its press, as it was pressed, whatever the table became meanwhile: no key stays stuck when a table goes, a layer switches, or two keys make one. The output is never remapped again (one pass: no loop).
- **Which rules apply.** In the window that has focus: the layer that is on (the plugin's shortcut for it switches it; once more switches it off), then the base layer; in each, the rules for the window's app id before those for every window. With several plugins, the first enabled wins a key; a plugin whose rules, added to those before, would leave no key typing Escape or Return is left out (metator's `src/remaps.rs`).
- **Never** while the session is locked or in the greeter (limen applies no table while locked, and nothing is sent to the greeter), while a layer surface holds the keyboard (the polkit and network dialogs, the portal's pickers, the launcher, the session menu, the screenshot tool), while a window of a password, polkit or secret prompt or a portal picker has the focus (`PROTECTED_APPS`: metator sends no rules, limen checks it again), while the keyboard focus is on a popup of another client, or while metator holds the keyboard (the switcher, the overview, a window menu, a keyboard mode).
- **The session's keys are matched on true keys**, before any remap: the panic combination, VT switching and Ctrl+Alt+BackSpace (limen's DRM backend, before the seat), every binding that works at the lock or cannot be inhibited, and the reserved combinations (Escape with any modifier, Ctrl+Alt+F1 to F12, Delete or BackSpace, Alt+Print, Super+L). A rule cannot take them as a source; a rule cannot make them (refused in the manifest, refused again by metator and by limen).
- **The panic combination**, Ctrl+Alt+Shift+Escape (either Ctrl, Alt and Shift), matched by limen on the keys as pressed: every table goes at once (in limen, before anything is asked), a keyboard mode ends, and the shell turns the plugins' keys off **for the session**, with one notification naming them. Settings, Keyboard, "Plugins' keys" shows them off ("off for this session") until their switch is turned on again; a plugin whose keys are off can start no keyboard mode. The press and its release reach no window.
- **Where the table lives.** The shell reads it from each enabled plugin's **approved** manifest (never from its host: a plugin cannot change it at run time) and sends it to metator (`plugin-remaps`, metator's docs/ipc.md); metator gives limen the rules for the window with focus, in the same update as the focus (`limen_seat_v1.set_key_remaps`, limen-protocols' capability `key_remaps`). A plugin whose host hangs or crashes keeps its remaps; one turned off, changed (needs approval) or run from a folder (`victi-plugin run`) has none.
- **Settings**: Keyboard, "Plugins' keys", a switch per enabled plugin that remaps keys or has a keyboard mode (`pkeys:ID` in the settings interface, so a shell look's settings show it; `[plugins] keys_off` of victi.toml).
- **Cost**: none without a table. With none, limen's key path adds one comparison (the panic combination) and the count of held modifiers; metator sends nothing; the shell sends one request when the tables change.

**Picking a window or a screen** is the portal's (xdg-desktop-portal's ScreenCast and Screenshot, with victi-portal's picker): a plugin never has the screen's pixels, and a program that wants them asks the portal, which asks the person each time. Window thumbnails (§6.3) and the screen's average colours (§6.4) are grants of their own.

### 6.2. Threats: keys and the screen

What a hostile plugin could try with keys, what stops it, and the test that shows it (victi-config's `plugin::tests`, metator's and the supervisor's unit tests, victi-shell's `tests/e2e/run.py --plugins`).

| Attack | What stops it | Test |
|---|---|---|
| Propose Escape, Ctrl+Alt+F-keys, Ctrl+Alt+Delete or BackSpace, Alt+Print, Super+L or Ctrl+Alt+Shift+Escape, to trap the person | `keys::reserved`, at install and every load | `a_plugin_cannot_take_the_keys_the_session_needs` |
| Propose a plain letter or Space to see what is typed | `keys::shortcut`: a key that types needs Super, Ctrl or Alt | `a_plugin_cannot_take_the_keys_the_session_needs` |
| Take a chord the person already uses | `keys::effective`: the window manager's, Ctrl+Alt+Shift+Escape and earlier plugins' win; metator registers a plugin's chord only if nothing else has it | `a_plugin_s_shortcut_never_takes_a_bound_key_and_the_person_s_choice_wins`, metator `a_plugin_s_shortcut_comes_after_the_configuration_and_the_scripts`, e2e `plugin_shortcuts` |
| Learn which keys were pressed | metator tells the shell the action's name only (`plugin-key`); the plugin hears `on("key", name)` | e2e `plugin_shortcuts` ("heard as its action's name") |
| Act at the lock screen, or over a window that takes every key | a plugin's binding has no `when_locked` and is inhibitable | metator `a_plugin_s_shortcut_comes_after_the_configuration_and_the_scripts` |
| Fake a press of another plugin's action, or one it does not declare | the shell hands on only a declared action of a running plugin | supervisor `no_plugin_no_shortcut_and_an_undeclared_action_is_refused`, e2e `plugin_shortcuts` |
| Keep its shortcuts after being turned off | they are worked out from the enabled plugins only, and sent again on every change | e2e `plugins_kit` ("its shortcuts gone with it") |
| Add a shortcut or a grant in an update without asking | the approval keeps every shortcut and grant line; a changed set asks again | `declared_shortcuts_and_a_mode_are_shown_in_the_consent_and_kept_in_the_approval` |
| Hide what it asks behind text that turns round, or flood the consent | labels one line, no hidden characters; caps on every list | `a_hostile_manifest_s_keys_are_refused_whole` |
| Flood metator with shortcuts | 16 per plugin; metator refuses more than 256 or a malformed request whole | metator `plugin_keys_parse_as_triples` |
| Start a keyboard mode from another plugin's key | a mode's `action` must be one of its own shortcuts | `a_mode_needs_its_grant_its_own_action_and_a_bounded_table` |
| Start its mode at load, from a timer or from another of its actions | the host lets `victi.keys.mode()` be called only inside the handler of the mode's own shortcut; the shell wants metator's press of that shortcut within the last second | supervisor `a_mode_needs_a_press_of_its_own_shortcut_and_one_press_starts_one`, e2e `plugins_mode` ("a mode asked at load is refused", "two hundred asks from another action: none taken") |
| Flood: ask for the mode again and again, or start a second one | one press is spent by the first ask; metator refuses a second mode while one is on (the first wins) | supervisor `a_mode_needs_a_press_of_its_own_shortcut_and_one_press_starts_one`, e2e `plugins_mode` ("one ask of two hundred taken") |
| Change its table at run time, or send metator another | metator is sent the approved manifest's table, by the shell; metator checks it whole (32 keys, no Escape, a key alone or with Shift, 1 to 60 s) | supervisor `the_table_is_the_manifest_s_and_the_panel_lists_it`, metator `a_table_is_checked_whole` |
| Keep the keyboard: no way out, endless mode | Escape cannot be listed and always leaves; timeout 1 to 60 s; any unlisted key ends it unless the manifest says swallow; it ends with the plugin, the lock and metator | `a_mode_needs_its_grant_its_own_action_and_a_bounded_table`, metator `a_listed_key_is_its_action_escape_ends_and_others_end_or_are_swallowed`, supervisor `a_mode_ends_with_its_plugin_and_with_metator`, e2e `plugins_mode` ("Escape leaves", "its timeout ends it", "turning it off ends its mode") |
| Learn what is typed during the mode | the keys reach metator on a surface of its own, never a client; only a listed key's action name is told; the plugin never sees the panel's surface | metator `a_listed_key_is_its_action_escape_ends_and_others_end_or_are_swallowed`, e2e `plugins_mode` ("h heard as narrower") |
| Take the keyboard at the lock screen, or keep it when the session locks | metator refuses a mode while locked and ends one at the lock; the plugin's shortcut has no `when_locked`; the password reaches the lock | e2e `plugins_mode` (the real victi-lock: "the lock ends the mode", "metator refuses a mode at the lock", "nothing typed at the lock reached the plugin") |
| Take the keyboard over a password, polkit or secret prompt or a portal picker | refused while one has a window (`PROTECTED_APPS`) or a layer holds the keyboard; ended when one appears | victi-config `password_and_polkit_prompts_are_protected`, e2e `plugins_mode` ("a password prompt ends the mode", "no mode while a password prompt is shown") |
| Block the session's own keys during its mode | the bindings that cannot be inhibited (lock, session menu, the inhibitor's switch) stay; VT switching is limen's | metator `a_mode_keeps_only_the_keys_that_cannot_be_inhibited` |
| Show its own panel, or hide that a mode is on | the panel is the shell's (plugpop's `keymode` surface), with the plugin's name, drawn from metator's start to its end | e2e `plugins_mode` ("the panel shown", screenshot `plugins-mode-panel`) |
| A remap table that swallows Escape or Return, or takes a reserved combination (Ctrl+Alt+Delete, Super+L, the panic combination) as a source or makes one | refused whole at install and every load (`remap::validate`); refused again by metator (`parse_wire`) and by limen (`parse_rules`); limen matches the session's keys on true keys before any rule and never applies a rule whose result, with the modifiers held, is reserved | `a_hostile_remap_table_is_refused_whole`, metator `plugin_remaps_parse_as_groups` and `plugins_together_never_take_escape_or_return`, limen `reserved_combinations_are_neither_remapped_nor_made` and `a_table_is_checked_whole` |
| A remap that makes the plugin's own shortcut, to loop | a rule making one of its own proposed shortcuts is refused; the output of a rule is never remapped again (one pass), and a layer switch makes no key | `a_hostile_remap_table_is_refused_whole`, limen `a_key_becomes_another_and_its_release_follows_its_press` |
| Remap at the lock, to read or spoil the password | limen applies no table while locked and drops it for the lock's surfaces; the password typed through a table that makes every letter x unlocks | limen `nothing_is_remapped_while_the_table_does_not_apply`, e2e `plugins_remap` ("the password typed with every letter remapped unlocks") |
| Remap in a polkit dialog, a password, secret or portal prompt | none while a layer holds the keyboard, while the focused window is one of `PROTECTED_APPS` (metator sends none, limen checks again) or the keyboard is on another client's surface | e2e `plugins_remap` ("the polkit password typed with every letter remapped is accepted", "the prompt gets the keys as typed"), victi-config `password_and_polkit_prompts_are_protected` |
| Stuck keys: a key held while the table goes, a layer switches, two keys made one, modifiers held across a rule | a release always follows its press as it was pressed; target modifiers are released with their key; two keys made one are counted | limen `a_release_lets_go_of_what_the_press_became_whatever_the_table_is_now`, `the_table_removed_while_keys_are_held`, `two_keys_made_one`, `a_combination_s_modifiers_are_let_go_for_its_target`, `no_stuck_keys_whatever_the_order` (random orders), e2e `plugins_remap` ("x released, nothing stuck") |
| Flood table updates, or change the table at run time | a plugin has no API to its table: the shell sends the approved manifest's, only when it changed; metator refuses more than 64 rules a group or 512 in all, limen more than 512 | supervisor `nothing_enabled_nothing_sent_and_the_panic_drops_nothing`, metator `plugin_remaps_parse_as_groups`, limen `a_table_is_checked_whole` |
| Keep its remaps when the person wants them gone | Settings' switch; the panic combination drops every table in limen at once and keeps them off for the session; turned off, the plugin's tables go | limen `the_panic_combination_drops_the_table`, e2e `plugins_remap` ("dropped for the session", "a is a with its switch off", "turned off: no table") |

What a hostile plugin could try with window thumbnails (§6.3), what stops it, and the test that shows it (the supervisor's `plugins::thumbs`, `plugins::sampling`, `plugins::kit` and `wl::thumbs` unit tests, limen's `tests/capture` and `tests/clients/taskbars.rs`, metator's `rules`, victi-shell's `tests/e2e/run.py --plugins`, `plugins_thumbs`):

| Attack | What stops it | Test |
|---|---|---|
| Ask for thumbnails without the grant | the host refuses the block ("has no permission to show window thumbnails (window_thumbnails)") and the supervisor plans none | supervisor `a_thumbnail_is_a_handle_drawn_by_the_shell_and_a_popup_s_only`, e2e `plugins_thumbs` ("a thumbnail without the grant is an error of the call", "its popup has no thumbnail") |
| Show the lock | nothing captured while locked; limen blacks out window captures while locked | supervisor `what_a_thumbnail_shows_is_decided_here`, limen `capture_while_locked_gives_no_session_pixels`, e2e `plugins_thumbs` (the real lock: "nothing captured while locked", "every thumbnail blank while locked") |
| Show a secret window (a password manager), or one made secret while shown | a `secret` rule makes a blank plate at the next state; its picture is not kept | metator `rules` (`secret` sent per window), supervisor `what_a_thumbnail_shows_is_decided_here`, e2e `plugins_thumbs` ("the password manager's window a blank plate", "a window a rule makes secret: a blank plate", "its picture is not kept", screenshot `plugins-thumbs-secret`) |
| Show a polkit or password prompt, or a portal picker | `PROTECTED_APPS`: a blank plate | supervisor `what_a_thumbnail_shows_is_decided_here`, e2e `plugins_thumbs` ("the password prompt's window a blank plate") |
| Get the pixels through the canvas, a file or the network | the plugin has the window's id only; the picture's file is outside its folder (`victi.files` refuses), the canvas draws only its own pictures, its requests go only to its listed hosts over HTTPS | e2e `plugins_thumbs` ("a thumbnail in the plugin's hands is its window id only", "the thumbnail's file through canvas, file, own, net: refused", "no request was made") |
| Ask for more than 8, or a thumbnail in a widget | refused by the host as an error of the call | supervisor `a_thumbnail_is_a_handle_drawn_by_the_shell_and_a_popup_s_only`, e2e `plugins_thumbs` ("more than eight refused", the widget refused) |
| Go over the size or the rate | the supervisor makes every frame 320 pixels at most and asks for one at most every 250 ms | supervisor `a_frame_is_made_small_and_averaged`, `at_most_four_a_second`, e2e `plugins_thumbs` ("a thumbnail is at most 320 pixels a side", "at most four a second for a window that changes every frame") |
| Capture while hidden (popup closed), after disable, after Stop | capture only while its popup is open and names the window; disabled or stopped, the worker and its connection go | supervisor `thumbnails_are_live_only_while_the_popup_is_open_and_the_plugin_runs`, e2e `plugins_thumbs` ("its popup closed: nothing captured", "nothing captured once it is closed", "turned off: its popup and the capture gone", "stopped: its popup open, nothing captured") |
| Keep capturing from a hung host | a hung host is stopped (§5.3); a plugin that is not running has nothing live, its popup closes, and the capture ends with it (worked out again at every change of state) | supervisor `thumbnails_are_live_only_while_the_popup_is_open_and_the_plugin_runs` ("not live once its host is gone"), `a_host_that_does_not_answer_is_stopped_and_started_again` |
| Watch without the person knowing | the bar's protected item names it while it does; Stop and Settings' switch | supervisor `nothing_watched_nothing_shown`, e2e `plugins_thumbs` ("the bar's screen-sampling item shown", "it names the plugin", "Stop: stopped for the session", "Settings shows it stopped", screenshots `plugins-sampling-item`, `plugins-sampling-list`) |
| Take the list's name to fake the item | `screen_sampling` has an underscore, which no plugin id may have | supervisor `the_list_s_key_is_no_plugin_s` |
| Cost while nobody looks | no thread, no connection and no file while no thumbnail is live | e2e `plugins_thumbs` ("a closed popup costs nothing", the shell's wake-ups before and after) |

What a hostile plugin could try with the screen's colours (§6.4), what stops it, and the test that shows it (limen's `tests/clients/screen_colour.rs`, the supervisor's `plugins::colour`, `plugins::tests` and `wl::colour` unit tests, metator's `secret_windows_are_marked_for_limen`, victi-config's `screen_colour_is_said_with_its_limits`, victi-shell's `tests/e2e/run.py --plugins`, `plugins_colour`):

| Attack | What stops it | Test |
|---|---|---|
| Ask without the grant | the host refuses the call ("has no permission to see the screen's colours (screen_colour)"); a host that sends the ask anyway is refused by the supervisor, which checks the approved manifest | supervisor `the_screen_s_colours_are_served_only_while_asked_and_allowed`, e2e `plugins_colour` ("asked without the grant: refused", "nobody served, limen not asked") |
| Ask for more cells or a faster rate | a size outside 1 to 8 or a rate outside (0, 10] is refused, not clamped, by the host and again by the supervisor; the last ask stands. limen computes 8 × 8 and nothing finer, and samples an output at most every 100 ms whatever is asked | supervisor `a_size_past_eight_or_a_rate_past_ten_is_refused`, limen `samples_come_at_most_ten_times_a_second_and_the_last_frame_counts`, e2e `plugins_colour` ("asked {'size': 9}: refused, the last ask stands", the same for 0, 2.5, a rate of 20, 0, -1; "at most ten a second") |
| Use several plugins (or several watches) to sample more often | one source for the session: limen samples an output at most ten times a second whatever the number of watches, and the supervisor holds one watch for every plugin | limen `samples_come_at_most_ten_times_a_second_and_the_last_frame_counts` (eight watches), e2e `plugins_colour` ("two plugins: no more samples and no more each", "one watch at limen for every plugin") |
| Flood: ask again and again | 20 asks in 10 s for a host's process, then refused until the window passes, and said once in the log; stopping is never refused; asks in one call go as one; limen takes at most 64 watches a client | supervisor `the_screen_s_colours_are_served_only_while_asked_and_allowed` ("five hundred asks in one call went as one", ">= 5 refused"), limen `watch_floods_neither_sample_more_nor_grow`, e2e `plugins_colour` ("asked thirty times: refused past the limit", "its refusals said once in the log") |
| See a secret window, a password, polkit or secret prompt, a portal picker | before averaging, limen counts as grey every pixel of a window marked secret (metator marks it from the window rules, `set_secret`), of `PROTECTED_APPS` (password, polkit and secret prompts, the portal's pickers), of a layer surface that holds the keyboard exclusively (the shell's polkit and network dialogs, the launcher, the session menu), of the lock, and of glass that blurs any of them; a frame in which one of them animates is not sampled | limen `cells_average_the_frame_with_secret_windows_prompts_and_exclusive_layers_grey`, `glass_that_reads_a_secret_window_is_grey`, metator `secret_windows_are_marked_for_limen`, e2e `plugins_colour` ("the cells inside org.keepassxc.KeePassXC are grey", "the cells inside gcr-prompter are grey", "no cell shows the secret window's or the prompt's colour") |
| See a window made secret while it is watched | what is blanked is decided at each sample, from the window's state then | limen `a_window_marked_secret_later_is_grey_from_the_next_sample` |
| See the lock screen, or the session behind it | nothing is sampled or sent while the session is locked (limen), nobody is served (the supervisor), and a frame of the unlock is not sampled; the values heard before the lock stand | limen `nothing_is_sampled_or_sent_while_locked`, supervisor `only_a_plugin_that_may_is_served_and_nobody_while_locked`, e2e `plugins_colour` (the real lock: "nobody served while locked", "locked: nothing sampled and nothing heard over a busy window", "the last values stand") |
| Sample after being turned off, after Stop, from a hung or restarted host | served only while it asks and runs: an ask ends with the host's run that made it; turned off, failed or stopped, the worker and its connection go; the person's Stop lasts the session | supervisor `the_screen_s_colours_are_served_only_while_asked_and_allowed` ("stopped", "turned off", the host killed), e2e `plugins_colour` ("stopped: nobody served", "stopped: asking again is not served, nothing heard", "turned off: nobody served", "and limen's watch closed") |
| Sample while hidden from the person | the bar's `screen_sampling` item names it whenever it is served; the item is the shell's, and no plugin may hide or move it (`arrange` refuses it, in the plugin and again in the shell); Stop and Settings' switch | supervisor `the_screen_s_colours_are_served_only_while_asked_and_allowed`, e2e `plugins_colour` ("the bar's screen-sampling item shown", "it names the plugin", "Stop: stopped for the session", "Settings shows it stopped", screenshots `plugins-colour-item`, `plugins-colour-list`) |
| Make the screen repaint, to sample more | sampling only reads frames limen draws anyway: an idle screen is not drawn again and its last values stand | limen `an_idle_screen_is_not_sampled_again`, e2e `plugins_colour` ("an idle screen is not drawn or sampled for it", "watching an idle screen costs nothing") |
| Read text | 8 × 8 cells of a 1920 × 1080 screen are 240 × 135 pixels each: a line of text is a fraction of one cell's average. What can be learnt is said in §6.4, and in the consent | e2e `plugins_colour` (picture `plugins-colour-text`, below) |

### 6.3. Window thumbnails

`window_thumbnails = true` lets a plugin's popup show small live pictures of windows. The plugin never has a pixel: it reads the windows (`read = ["windows"]`: ids, app ids, titles) and places **handles**, `kit.thumbnail{window = ID}`; the shell draws the picture there. A handle is a window id the plugin already had, so it is worth nothing to the canvas (which draws only the plugin's own pictures), to `victi.files` (names inside its folder) or to the network (its listed hosts, its own requests).

**Where the pictures come from.** The supervisor captures a window only while the popup of a plugin with the grant is open and names it, and only while the plugin is running, approved and not stopped. It asks limen (`ext-foreign-toplevel-image-capture-source-v1` and `ext-image-copy-capture-v1`, on a connection of its own that lives only while some thumbnail does) for the window named by the `capture` identifier metator's state gives it (`limen-protocols`' `capture_identifiers`: never sent to a plugin). A frame is asked for at most every 250 ms after the last one came, and only after the window changed (limen sends a session's first frame at once and later ones only after damage): **at most 4 a second per window**, nothing for a still one. Each frame is made small in the supervisor (averaged down to **320 pixels on its longest side**, at most), written as a PNG of one of the popup's **8 slots** in the shell's own folder (`$XDG_RUNTIME_DIR/victi-shell-PID/thumbnails`, made 0700) and drawn by the plugins' popup scene (`plugpop/plugpop.scn`) over the plate the kit lays out. The popup closed, the plugin turned off, stopped, hung or gone: the capture ends, its connection closes and the slots are emptied.

**Never shown** (a blank plate with the app's icon instead, decided by the supervisor before anything is captured, `plugins::thumbs::plan`):

- anything while the session is **locked** (every plate blank, nothing captured; limen also blacks out every window capture while locked and ends the pending frames at the lock);
- `PROTECTED_APPS`: password, polkit and secret prompts and the portal's pickers;
- a window a **window rule marks `secret`** (`secret = true` in metator.toml's `[[rules]]`, Settings → Window rules). VictiDE's defaults mark the password managers and keyrings KeePassXC, Bitwarden (`Bitwarden`, `com.bitwarden.desktop`), 1Password, GNOME's Secrets and Passwords and Keys (Seahorse) and KDE's KWallet Manager (victi-config's `SECRET_APPS`); a person's own `[[rules]]` replace the defaults, and Settings writes them out whole the first time one is changed;
- a window with no capture identifier, and one the plugin did not name.

**The screen-sampling item.** While a plugin holds live thumbnails or is served the screen's colours (§6.4), the bar shows the protected item `screen_sampling`, an eye and the plugin's name (VictiDE's bar and the built-in looks; a shell look gets it as a status-notifier item of the shell's). A press lists the plugins that can see the screen, each with **Stop**; the plugin's popup, which covers the bar while it is open, passes a press on the item through (the bar tells the shell where the item is: `plugin sampling-at X Y W H`), so the list opens in the popup's place: a stop takes the thumbnails away for the session, and Settings → Plugins shows the plugin's switch off (`psample:ID`) until it is turned on there (`msg plugin sampling-on ID`), as the panic combination does for plugins' keys. Orders: `msg plugin sampling-stop ID`, `sampling-on ID`, `sampling-stopped`, `thumbs` (what is shown now, for tests).

**Why these limits.** 320 pixels and 4 a second are enough to recognise a window and too little to read small text or follow typing; 8 a popup bounds the work; only while the popup is open makes the cost and the exposure the person's choice, seen at the moment it happens.

### 6.4. Screen colour

`screen_colour = true` lets a plugin hear the screen as a few average colours: for a light behind the monitor that follows the picture, a lamp in the room, a mood that follows what is shown. It is numbers, never a picture, and the kit has no colours (§4.5), so a plugin cannot paint them anywhere in the shell: they go out through its other grants (a program of `run`, a host of `network`).

```lua
victi.screen.watch({ size = 4, rate = 2 }, function(output, cells)
    if output == nil then
        -- refused (asked too often): cells.error says why
    elseif cells == nil then
        -- the output went
    else
        -- cells[1] … cells[16]: {r = 0-255, g = …, b = …}, row by row from the top left
    end
end)
victi.screen.unwatch()
```

`size` is the grid's side, 1 to 8 (8 if left out); `rate` the most it hears a second, more than 0 and at most 10 (10 if left out). Anything else is an error of the call (`pcall` catches it), and the shell checks it again. A plugin has one watch: asking again changes it. It hears each output's values when it asks (if there are any yet), then each change, at most `rate` times a second; a change that comes between two turns is heard at the next one, so the last state of the screen is never missed.

**Where the numbers come from.** limen averages the frames it composes anyway: after drawing a frame of an output someone watches, one small pass on the GPU averages the frame into 64 × 64 blocks, which are read back without waiting (64 KiB) and summed into 8 × 8 cells in linear light, sent as sRGB bytes (`limen_screen_colour_manager_v1`, limen-protocols; a global the session's own clients see and sandboxed or Flatpak clients do not). An output is sampled at most every 100 ms: frames in between are skipped, and the last frame of a burst is sampled when its 100 ms are up, by one timer. Nothing makes limen draw a frame for it: a screen at rest has no new frames, so no new values, and the last ones stand. While someone watches, a full-screen window is composed instead of scanned out directly, so that its frames can be averaged. The supervisor holds one watch for every plugin, on a connection and a thread of its own that live only while some plugin is served, and gives each plugin the cells it asked for (8 × 8 averaged down to its size, in linear light, by area) at its pace.

**Counted as grey** (sRGB 128, 128, 128), pixel by pixel, before anything is averaged, decided at each sample from the windows' state then:

- a window a **window rule marks `secret`** (the same rules as §6.3; metator tells limen with `set_secret`, limen-protocols' capability `secret_windows`);
- `PROTECTED_APPS`: password, polkit and secret prompts, the portal's pickers;
- a layer surface that holds the keyboard exclusively: the shell's polkit and network dialogs, the launcher, the session menu, the screenshot tool;
- the lock's surfaces, and any glass whose blur reaches into one of the above;
- a surface limen cannot place in the frame.

A frame in which such a window or layer is moved by an animation (opening, closing, a workspace's slide that carries it), a frozen picture of one, the unlock's fade or the screen's veil, is not sampled at all.

**Nothing while locked.** From the lock to the unlock nothing is sampled or sent, and nobody is served: the values a plugin last heard stand, frozen, until the session is unlocked and limen draws a new frame. A plugin cannot tell the lock from a screen at rest, and sees nothing of the lock screen.

**Shown, and stopped by the person.** While a plugin is served, the bar's protected item `screen_sampling` names it (§6.3); a press lists it with **Stop**, which ends it for the session; Settings → Plugins shows its switch (`psample:ID`). Turned off, failed, hung or stopped, it is no longer served; an ask ends with the run of its host that made it. `msg plugin colour` says who is served, with what size and pace (for tests).

**What the numbers can tell, and what not.** Each cell is the average of an eighth of the screen's width by an eighth of its height: on a 1920 × 1080 screen, 240 × 135 pixels, some seven lines of ordinary text. From them, a plugin can tell:

- the colour and brightness of each part of the screen: a bright page or a dark film, roughly where a large window or a large picture is, the wallpaper's colours;
- when the screen changes, and how much: a window opening, scrolling, a video playing; in a large window that is otherwise still, typing changes a cell's average a little at each letter, so it can tell **when** someone types, not what;
- by comparing what it hears over time with a known recording (a film's cuts, a page's layout as it scrolls), **which** known film or page is shown: given a library to compare against, a few cells ten times a second can be enough;
- that something secret is shown, and where: a grey cell says that there is a protected window or prompt there, not what it holds.

It cannot read text, or tell one word from another: the picture below is what a plugin with the most the grant gives (8 × 8 at ten a second) hears of a screen of text (made by `tests/e2e/run.py --plugins`, `plugins_colour`, on a 1280 × 720 screen, where a cell is 160 × 90 pixels, smaller than on most screens). Text at a size a person reads is a small part of one cell's average: in the picture, the cells show the dark bar along the top and a light page below it, every cell of the page nearly the same grey; nothing of the words is left.

![A window of text and the 8 × 8 average colours a plugin hears of it](pictures/screen-colour-text.png)

**Why these limits.** 8 × 8 is enough for a light behind the monitor (such lights have a handful of zones on each edge) and too coarse for text at any size a person reads; a finer grid would start to show the shapes of windows and headings. Ten a second is enough for a light that follows the picture smoothly (it fades between values) and too slow to follow each frame of a video, which makes matching it against known films less precise and keeps the cost low. Only while it asks and runs, with the item shown, so that the cost and the exposure are the person's to see and end.

**What it costs.** Nothing while no plugin asks: limen has no watch, no pass, no timer and no readback, and the supervisor no thread and no connection. While one asks, a frame limen composes anyway costs one more GPU pass over it every 100 ms at most, a 64 KiB read back without waiting, and the sums of 4,096 values; a screen at rest costs nothing more (measured by `plugins_colour` on the software renderer, with a page of text on screen: no frame drawn at rest with a plugin watching or without one, the shell's wake-ups 0.00 a second either way, limen's between 0 and 1.6 a second either way, the page's own among them; a frame the bar draws by itself, its clock's minute, may be sampled as any frame drawn). Measured on the software renderer the tests use (lavapipe, 1920 × 1080, limen's docs/performance.md): a sample takes 2.6 ms of limen's thread to record and submit and 0.27 ms to read and sum, about 10 ms of the CPU that stands in for the GPU there, and its numbers come 12 ms after the frame. On a graphics card (an NVIDIA RTX 4060, the same test at 1280 × 720): 0.25 ms of limen's thread to record, 0.02 ms to read and sum, the numbers 1.2 ms after the frame, and a window redrawn every frame kept every frame of the 60 Hz output with a plugin watching or without one. The pass's own time on the card was not measured; it reads the frame once (about 16 MiB at 1920 × 1080), well under a millisecond for a card that reads hundreds of gigabytes a second; the copy back is 64 KiB.

## 7. The API level

`victi.api` is the level this VictiDE has: **1** in 0.3.0 (`victi_config::plugin::API`). A plugin says the level it needs in `requires.api`; one that needs a newer level is listed with why ("needs plugin API 2; this VictiDE has 1"), never run. A later VictiDE keeps every earlier level working or raises the major version of VictiDE.

## 8. A plugin's options

A plugin's own settings are a schema in its manifest, shown as rows through VictiDE's settings interface: `victi-shell msg settings rows plugin:ID`, Settings' Plugins page, and any look that shows VictiDE's settings. **One mechanism for plugins and looks**: victi-config's `options` module reads the schema (`[options.KEY]`), gives the rows (`settings::iface::Row`, the same kinds and fields as VictiDE's own settings) and checks and writes a value. A look's options use it with their own place in victi.toml (§12).

| `kind` | Fields | Value |
|---|---|---|
| `toggle` | | `true`/`false` |
| `number` | `min`, `max`, `step`, `unit` | a number |
| `slider` | `min`, `max`, `step`, `unit` | a number |
| `choice` | `choices = [{ value, label }]` | one of the values; up to 4 are drawn as segments, more as one row that drops them down (the row's `menu` is true, so a look that draws VictiDE's settings draws it the same way) |
| `text` | `placeholder`, `max_len` (at most 1024) | a line of text |
| `list` | `placeholder` | a list of lines (at most 64) |

Every option has `label`, an optional `help` and a `default` of its kind. Values are in `victi.toml`, `[plugins.options.ID]`, written by the settings interface as every setting is (checked against the schema, comments kept, the key taken out when set back to its default); a value that does not fit the schema is reported and the default used. Row ids are `plugin:ID:KEY`. The plugin reads them in `victi.options` (read-only) and hears `options` when they change; a metator part reads them in `metator.options`.

## 9. The tool, the shell's orders and Settings

`victi-plugin` (victi-session's `look/` crate, the same archive, signature and approval code as `victi-look`):

| Command | Does |
|---|---|
| `victi-plugin pack DIR [-o FILE] [--sign KEY]` | checks DIR as `verify` would, writes `files.sha256`, packs `ID-VERSION.victiplugin` |
| `victi-plugin verify FILE\|DIR [--json]` | every rule of the format (looks.md §5: tar + zstd, regular files only, names, caps, `files.sha256`, the optional signature) and of plugins (§3, §4.5); status 0 only if it would install |
| `victi-plugin check DIR\|ID` | what the shell checks before it runs a plugin: the manifest, the files, each Luau file compiled |
| `victi-plugin get URL -o FILE` | only fetches a package (as `install URL` does), for a dialog to show what is in it before it is installed from that same file |
| `victi-plugin run DIR [--yes]` | development: checks DIR as `check` does, shows what it asks and asks to agree, then runs it in the session's shell (`msg plugin dev DIR`) for as long as the command runs, printing each state it goes through and its `victi.log` lines and errors; every change of its files starts it again. Nothing is installed or approved, nothing stays; a plugin enabled from its installed copy under the same id must be disabled first |
| `victi-plugin install FILE\|URL [--yes]` | from a file, or a URL to a file (`https://` only, 32 MiB at most, through `curl`); verify, show the permissions, ask, unpack into `ID.new` and rename into place; records the approval. Does not enable it |
| `victi-plugin list [--json]` | installed plugins, enabled or not, with their state |
| `victi-plugin info ID\|FILE [--json]` | the manifest, its permissions in words, its signature, whether it can run here |
| `victi-plugin enable ID [--yes]` / `disable ID` | writes `[plugins] enabled`; enabling asks for approval first if the files are not approved |
| `victi-plugin approve ID` | records the approval of the installed files |
| `victi-plugin remove ID [--data]` | the user's folder of it (never a system one), disabling it first |

**No catalogue, no store, no update check.** Nothing contacts the network but `install URL` and `get URL`, which fetch that one file. A double click on a `.victiplugin` (`application/x-victi-plugin`) opens Settings' install dialog.

`victi-shell msg plugin …`:

| Order | Answer |
|---|---|
| `plugin list` | every installed plugin as JSON: `id`, `name`, `version`, `kind`, `origin`, `enabled`, `state`, `why`, `provides`, `permissions` |
| `plugin status ID` | one of them, with its process id, restarts, the last error, calls, time spent and memory |
| `plugin enable ID` / `disable ID` | as `victi-plugin`, but enabling refuses an unapproved plugin ("needs approval: Settings, or victi-plugin enable ID") |
| `plugin restart ID` | a failed or running plugin started again |
| `plugin press ID [left\|middle\|right]`, `plugin scroll ID ±1`, `plugin choose ID ITEM`, `plugin action ID ELEMENT [VALUE]`, `plugin act ID popup\|widget N`, `plugin field ID popup N HEX` (a field's words, as hex of their UTF-8), `plugin open ID [popup\|widget]`, `plugin close ID [popup\|widget]`, `plugin result ID RESULT` | what the panels send: for looks and tests |
| `plugin search WORDS…` | `{"q": WORDS, "hits": [{plugin, id, title, subtitle, icon, glyph, key, activate}]}`: the words it answers, then each provider's results (those that answered within 300 ms) in the launcher's order; `activate` is the order that chooses that hit, as a list of words (`["plugin", "result", PLUGIN, ID]`: `victi-shell msg plugin result PLUGIN ID`). This shape is stable for API level 1: a look's own launcher may read it |
| `plugin show ID` | the indicator, popup and widget it shows now, as JSON |
| `plugin watch` | the connection stays open: a line of JSON for each change of a plugin's state, indicator, popup or widget (what a look of its own renders from) |

Settings → **Plugins**: a row per installed plugin (name, kind, author, its state: On, Off, Starting, Restarting, Stopped, Waiting for approval, Cannot run here; one that is not running says why). Pressing it opens its details (description, kind and version, author, licence, what it shows, every permission with its why, the clipboard history first and in capitals) with **Turn on** (for an unapproved one **Allow and turn on**: the consent and the approval of these files at once; `victi-plugin enable --yes`) or **Turn off**; the remove button of a row removes one of the user's that is off. **Install from file…** (the portal's chooser) and **Install from an address** (a typed `https://` address, fetched once with `victi-plugin get` and installed from that same file) open the consent dialog: name, author, kind, signature, every permission in words, Install / Cancel; a plugin that asks for the clipboard history makes it a danger dialog. Under the list, each plugin that is on has a section of its options' rows (§8; a `list` option is one field, its entries apart by `;`). `victi-settings --install-plugin FILE` (what a double click on a `.victiplugin` runs) opens the page with that dialog. Every control is a row: Tab, arrows, Enter and Escape reach all of it.

## 10. Rendering: what the shell does and what a look must do

The supervisor keeps the **registry**: each running plugin's indicator, popup tree, widget tree and search provider, as data. VictiDE's own shell renders it, and so does every look that runs VictiDE's own parts (the built-in looks, every `style` look):

- **The bar** (`bar/modules/plugins.scn`): one island module with each enabled plugin's indicator (icon, text, its state as a tone: `attention` and `warning` lit, `busy` a moving mark, `active` lit glass), its tooltip, its menu as the tray's menus are drawn, a press opening its popup as a sheet hung from the island (as the bar's own sheets). On every bar of every output.
- **The kit** (`lib/kit.scn`): one component per block kind, built from the design system (`lib/tokens.scn`, `theme.scn`, `glass.scn`, `controls.scn`), so a look's style restyles the kit as it restyles everything else. The popup is drawn with `PopupGlass`, cards with the look's card surface, text with its type scale, tones with its roles.
- **The desktop**: a plugin's widget is a desktop widget of type `plugin:ID` (`[[widgets.item]]` of shell.toml, added from the widgets' gallery like the built-in ones), drawn on a plate of the look's glass with the kit.
- **The launcher**: providers' results under the applications, as the files' rows are drawn (icon, title, subtitle), Enter chooses.

The contract, for a `parts` look that replaces one of these parts and wants plugins in it (texts the supervisor sets on the scene, lines the scene writes into `shell.req`):

| Part | The supervisor sets | The scene sends |
|---|---|---|
| bar | `text plugins.bar`: `[{key, name, glyph, text, tip, state, menu, applet}]` (`menu`: `[{id, text, separator, checked, disabled}]`); `text plugins.popups`: `{KEY: {rows, h, segs, marks}}` (below) | into `shell.req`: `SEQ plugin press KEY left\|middle\|right`, `SEQ plugin scroll KEY ±1`, `SEQ plugin choose KEY ITEM`, `SEQ plugin open KEY`, `SEQ plugin close KEY`, `SEQ plugin act KEY popup N`, `SEQ plugin field KEY popup N HEX`; or, for a bar that leaves the popups to VictiDE, `SEQ plugin pop KEY X` (below) |
| widgets | `text plugins.widgets`: `{KEY: {rows, h, segs, marks, name, state}}` | into `wid.req`: `SEQ plugin act KEY widget N` |
| launcher | `fact plugins.search` (a provider is on); `text plugins.hits`: `{seq, q, hits: [{key, id, title, subtitle, icon, glyph, activate}]}` after the scene sets `text plugins.q` to `SEQ WORDS…`, perhaps several times for the same words (a slow provider's results added); a scene shows only the answer whose `q` is its words now | `text plugins.req`: `SEQ result KEY ID` |

The trees are laid out by the supervisor, so a scene only reads records (`lib/kit.scn` draws them): `rows` are the blocks flattened (§4.2) in order, each `{k, c, st, y, g, h, t, sub, value, glyph, tone, num, lo, hi, on, bs, bp, b0…b3}`: `k` the kind (1 heading, 2 text, 3 stat, 4 row, 5 toggle, 6 slider, 7 button, 8 buttons, 9 list item, 10 field, 11 progress, 12 icon, 13 separator), `c` its place in a card (0 none, 1 first, 2 middle, 3 last, 4 only), `y` and `h` in units of `ui`, `g` the gap above it, `tone` an index of the roles (0 `fg` … 7 `danger`), `glyph` the icon's character. `segs` (a canvas's series as segments `{x, y, x2, y2, tone, wd, area}`) and `marks` (`{k: 1 rect, 2 circle, 3 text, x, y, w, h, r, t, tone}`) are in the canvas's own units, 0 to its width and height. A scene never names a plugin's element: **`act KEY PLACE N`** says which control of which row (`N = row × 8 + what`: 0 the row itself or its switch or button, 1–4 the buttons of a `buttons` row, 5 and 6 a slider's minus and plus), and the supervisor finds the element and the value from its own copy of the tree.

**A look's own bar with VictiDE's popup.** A bar of a `parts` look may show the indicators itself and leave their popups to VictiDE: its left press sends `SEQ plugin pop KEY X` (`X` the press's x on that output), and the supervisor opens the plugin's popup in the on-demand popup scene (`plugpop/plugpop.scn`, run while the look is applied and a plugin is enabled), on the bar's output at that x, against the edge of the usable area the bar reserves, placed as under a shell look (below); a plugin without a popup hears `press`. The popup is drawn with the kit in the look's tree, so the look's tokens style it; `popup_flat = 1` (`[style.tokens]`) draws it as a flat window (solid, a hairline, the name over a rule) instead of glass. Planum does this (look-planum.md).

A `parts` look whose bar does not show plugins says nothing extra: the indicators are then exported to the status-notifier tray (below) so they are not lost.

**Compatibility looks** (a `shell` look such as Vitreus, a shell of its own run in scaena's pleamar mode) need no patch for plugins:

- **The tray.** Every plugin indicator is exported as a **StatusNotifierItem** by the supervisor (a connection of its own per indicator, registered by its unique name with the session's watcher, its menu as `com.canonical.dbusmenu` at `/MenuBar`): `IconName` (a freedesktop symbolic icon name chosen for the kit's icon, `application-x-addon-symbolic` when there is none: the look's icon theme draws it), `IconPixmap` (the plugin's `icon.png`, decoded by the shell at 22, 32, 48 pixels and its own size; empty without one), `Title` (the plugin's name and its text), `ToolTip`, `Status` (`idle` as `Passive`, `attention` and `warning` as `NeedsAttention`, the rest `Active`). The menu has the indicator's submenus and checkmarks; a choice is `choose`. A tray that starts after the items, or starts again, gets them: when the watcher's name gets an owner every item registers again. An item goes when its plugin stops, is disabled, or hides its indicator.
- **The popup.** `Activate x y` (the item's left button, at the point the tray says) opens the plugin's popup, drawn by VictiDE (`plugpop/plugpop.scn`) with the kit in the look's style: against that point, on the side away from the look's bar (the edge with the most `room` in its style; with none, away from the nearest edge), inside the output's usable area less that room, and 56 pixels clear of the output's corners. One popup at a time; it closes on a press outside it, Escape, or a second `Activate`, and goes when its plugin does. Its keyboard is the bar sheet's (§4.2). `msg plugin press ID left [X Y]` does what `Activate` does. A plugin without a popup hears `press`.
- **The style.** The popup and the plugins' widgets take the look's style (`msg look style set JSON`, `supervisor/src/lookstyle.rs`, checked strictly: `#rrggbb` colours, ranged numbers, a font file only inside the look's run copy): its colour roles, its corner radii (panel, card, control), its glass (on or flat, opacity, frost, rim, tint), its scheme and its typeface's family. A new style restyles what is open at once; a role the style leaves out, or no style, is VictiDE's.
- **The desktop.** A shell look's own desktop is its business: VictiDE draws only the plugins' widgets (`plugin:ID` items of shell.toml), on the desktop's level, under the look's panels, each kept inside the room the look's bar leaves.
- **Search.** `msg plugin search WORDS` answers `{"q": WORDS, "hits": [{key, plugin, id, title, subtitle, icon, glyph, activate}]}`, where `activate` is the order that chooses a hit (`["plugin", "result", KEY, ID]`): a look's launcher asks and shows them as it likes.

A look may still keep VictiDE's own bar or widgets (`[shell] keep`): then they are drawn as with any other look.

When the look changes, nothing of a plugin restarts: the registry stays, and the new look's parts draw it.

## 11. The shipped plugins

Seven plugins ship with victi-shell (its package installs them in `/usr/share/victi/plugins/`), **disabled**, as examples and as the proof of each extension point. Their sources: victi-shell's `plugins/`.

| id | Kind | Shows | Asks | Timer floor |
|---|---|---|---|---|
| `weather` | shell | indicator, applet (a 24-hour canvas), widget | `network` (Open-Meteo's two hosts) | 900 s (the forecast every 30 min by default) |
| `system-monitor` | shell | indicator (optional), applet and widget (canvas graphs) | `read = ["load"]` | 2 s while its popup or widget is shown; 60 s with only its indicator; none otherwise |
| `calculator` | shell | search (`=` or any expression) | `clipboard_write` | none |
| `clipboard-history` | shell | indicator, applet (the history as a list), search (`clip …`) | `clipboard_history`, `clipboard_write` | none |
| `window-switcher` | shell | indicator, applet (the open windows as live thumbnails, at most 8; choosing one focuses it) | `read = ["windows"]`, `control = ["windows"]`, `window_thumbnails` | none (the windows watched from the first opening of its popup) |
| `centred-master` | layout | a layout | — | none |
| `monitor-rules` | automation | — | `wm = ["control"]` | none |

None of them runs a program (`run` is empty in each).

## 12. Looks and plugins

- A look may **recommend** plugins: `[[recommend]] plugin = "weather"`, `why = "…"` in `look.toml`. Settings shows them with the look's details ("recommends Weather: …") with a link to the plugin when it is installed; a look never installs, enables or approves a plugin, and applying a look changes no plugin.
- **One options mechanism.** A look's own options (looks.md) are `[options.KEY]` in `look.toml` with the same schema (§8), read by the same `victi_config::options` functions, stored in victi.toml `[look.options.ID]`, shown as rows `look:ID:KEY` on the Appearance page. What the look side adopts is listed in victi-config's `options` module documentation.

## 13. Tests

victi-config: manifests (each kind, every refusal, literal colours and fonts), the scan, the hash, approvals (carried over, asked again, an upgrade of VictiDE keeping them), options (schema, values, rows, set and reset), `[plugins]` in victi.toml. victi-plugin: archives (looks' rules for a plugin), install from a file and a URL (a local HTTPS server is not needed: `file://` is refused, the URL path is tested with a fake fetcher), enable asking first, remove. victi-shell supervisor: the host (each grant enforced, an endless loop cut, the memory cap, a slow callback, a crash and its back-off, a hung host stopped, disabled meaning no process, idle wake-ups counted), the registry and `msg plugin`, the kit's checks. metator: plugins loaded as `plugin:ID` with their options and their `wm` grants. End to end (victi-shell `tests/e2e/run.py OUT --plugins`): install, consent, enable, the indicator on both outputs, the popup styled by the look and restyled when the look changes, a search provider, a widget, a layout, a monitor rule, window thumbnails and the screen's colours with their hostile cases (§6.2), disable, a hung plugin stopped with the bar responsive. limen: the screen's colours (`tests/clients/screen_colour.rs`: the cells, what is grey, the rate, the lock, an idle screen, floods).
