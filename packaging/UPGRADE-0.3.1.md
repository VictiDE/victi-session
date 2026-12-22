# Upgrading to 0.3.1

What changed is in [CHANGELOG.md](CHANGELOG.md), "0.3.1". This note holds what a person upgrading from 0.2.4 must do by hand, the new defaults that act without being asked, and what reaches the network.

## Every package at once

limen-protocols is at the sixth revision of the window-manager protocol: limen and metator of 0.3.1 refuse those of 0.2.4. Install every VictiDE package in one transaction and start a new session (log out and in); never upgrade limen or metator alone under a running session.

The meta package is now called `victi`: it replaces `victide` in the same transaction (`pacman -U` of the whole set, or `pacman -S victi` from a repository), nothing to remove by hand. `pacman -Q victi` says the release from then on. `victi-session --version --all` lists what is installed and what runs; after the upgrade, before logging out, it names the parts the session still runs from 0.2.4.

Then, after logging in again: `victi-config check` on each of your files in `~/.config/victi/` (it says what an older file now means, below), and `victi-shell msg status` for what the shell runs.

## New defaults that act by themselves

Files written before this release do not have the new tables, so these defaults apply to them as they are. Each is a line in `shell.toml` (or a switch in Settings) to turn it off:

| Default | What it does | Off |
|---|---|---|
| The shell's own polkit dialog, **on** | asks for the password when a program wants to act as another user (mounting a disk, `pkexec`, a system setting); steps aside while polkit-gnome or polkit-kde-agent holds the session, takes over when it goes | `[polkit] agent = false`; Settings, Lock & power, "Ask for passwords" |
| The network and Bluetooth dialog, **on** | NetworkManager's secret agent (a Wi-Fi or VPN password the first time) and BlueZ's default pairing agent; steps aside while nm-applet or blueman-applet runs | `[network] agent = false`, `[bluetooth] agent = false`; Settings, Network and Bluetooth |
| The wallpaper published for the login screen and the lock, **on** | the first monitor's wallpaper as a copy made to fit 2560 × 1600 (or the name of VictiDE's own, or the colour) in `/var/lib/victi-greeter-public/UID/` where victi-greeter is installed, and in `$XDG_STATE_HOME/victi-shell/login-screen/UID/` for the lock; never the original file | `[wallpaper] login_screen = false`; Settings, the switch beside the wallpaper |
| Finding files from the launcher, **on** | the shell walks your folders (Desktop, Documents, Downloads, Music, Pictures, Videos, the home folder two levels down) once, keeps the names in memory and in `~/.cache/victi-shell/files.idx` (yours alone) and follows changes with inotify; contents are never read | `[launcher.files] enabled = false`; Settings, Bar & notifications, Files in the launcher |
| Pending updates, **off** | nothing is counted unless `[updates] check = true` | — |
| Super+Return | runs `victi-shell terminal`: the default terminal of `xdg-terminals.list` (Settings, Default apps), foot without a choice; `[launcher] terminal` is empty (the default terminal) unless set. Only where metator.toml has no `[[bindings]]` list of its own (below) | your own `[[bindings]]` entry |
| The dock | 44 px icons at 1.4 magnification (was 48 and 1.6); a `version = 1` file that writes the old numbers is read as the new ones (below) | — |
| Desktop widgets | `[widgets]` is on with no widgets: nothing shows until one is added | `[widgets] enabled = false` |
| The full-screen player | Super+Alt+M and the media key open it; lyrics are off | `[player] enabled = false` |
| The overview's corner | the pointer resting in the top-left corner of a monitor opens the overview | `[overview] hot_corner = "none"` in metator.toml; Settings, Windows, Overview |
| The welcome tour | opens once at the first session start | skip it, or `show = false` under `[welcome]` in shell.toml before logging in |
| Secret windows in captures | a password manager's window is a plain plate in screenshots and screen sharing | `[capture] hide_secret = false` in limen.toml |

### metator.toml with a `[[bindings]]` list of its own

A `[[bindings]]` list in metator.toml replaces the default list as a whole (victi-config's docs/architecture.md). A file that has one (a copy of an older release's defaults, or one Settings wrote) keeps exactly those keys: Super+Return does what it did there (`spawn foot` in 0.2.4's defaults), and the new keys are missing, the full-screen player's above all. `victi-config check` passes such a file. To have them, add to its list:

```toml
[[bindings]]
chord = "Super+Alt+M"
action = "spawn"
command = ["victi-shell", "msg", "player", "toggle"]

[[bindings]]
chord = "XF86AudioMedia"
action = "spawn"
command = ["victi-shell", "msg", "player", "toggle"]
```

and, for the default terminal of Settings' Default apps, change Super+Return's `command` to `["victi-shell", "terminal"]`. A file without `[[bindings]]` gets every new default.

## What reaches the network, and when

Nothing of VictiDE talks to the internet unless one of these is on and in use:

- **Pending updates** (`[updates] check`, off by default): `checkupdates` downloads the package lists from your mirrors every `interval` hours (6), never on a metered connection, never on a battery under 20 %, never as root.
- **Lyrics** (`[player] lyrics`, off by default): while the player is open, the artist, title, album and length of what plays go to lrclib.net; answers are kept in `~/.cache/victi-shell/lyrics`.
- **Exchange rates** (`[launcher.rates] enabled`, off by default): while a launcher that converts money runs, the day's table is asked of the central bank chosen, at most every 6 hours; nothing you type is sent.
- **The weather widget** (off until you add it and type a place): the place is looked up and the forecast asked from Open-Meteo while the widget is shown.
- **Covers of what plays**: a player that gives its cover as an `http(s)` address (browsers, some streaming programs) has it fetched with curl as soon as the shell hears of it (the bar's now-playing element, the player and the media widget follow what plays): only from internet addresses (never this machine or the local network), 4 MB and 20 s at most, the newest 64 kept for a week in `$XDG_RUNTIME_DIR/scaena/media/net/`.

On your own machine and network only: the network sheet asks NetworkManager to scan for Wi-Fi networks while it is open, and the Bluetooth sheet asks BlueZ to look for devices while it is open; the file index reads only names, in your own folders.

## The settings files in `~/.config/victi/`

### shell.toml: `[bar] height` is the islands' height (version 2)

The bar is floating islands now, and `[bar] height` is their height (default 30); the bar keeps that and 8 px either side (46 px at 30). Before, it was the bar's whole height (default 40). shell.toml is now `version = 2`; a file that says `version = 1` (every file of 0.2.4 and older that has a `version` line) keeps its meaning with no edit, and victi-config reads it so (victi-config's `ShellConfig::resolve`):

| In a `version = 1` file | Read as | Why |
|---|---|---|
| `[bar] height = 40` | `30` (a 46 px bar) | 40 was the default then, written out by Settings or a copy of the defaults: not a choice, so the new default |
| `[bar] height = H`, any other | `H − 16`, at least 16 | a bar as tall as before (the islands and 8 px either side); the shell makes the islands taller when the font needs it (30 at the default 11 pt) |
| `[dock] icon_size = 48`, `magnification = 1.6` | `44`, `1.4` | the old defaults written out; other values are kept |

Each such reading is a `note:` in `victi-config check shell.toml` and a `victi-shell: shell.toml: note: ...` line in the session's log, naming the key, the old meaning and the new value. Settings writes the file as `version = 2` (every value above written as it is read, comments kept) the first time it changes one of those keys; other changes leave it at version 1. A file without a `version` line is read as written (version 2). To make it version 2 by hand: write `version = 2` and the values the notes give, or remove those lines for the defaults.

### metator.toml: three modes, nothing to edit

Scrolling columns are a mode of their own now: `mode` is `"scrolling"`, `"tiling"` or `"stacking"`, Super+Space goes scrolling → tiling → stacking → scrolling, and `next-layout` / `previous-layout` (Super+Shift+Space, Super+Ctrl+Space) act in tiling mode only. Until now scrolling columns were tiling mode's default layout, so every metator.toml written before says `mode = "tiling"` for them. Such a file keeps its meaning without an edit; victi-config reads it so (victi-config's docs/architecture.md, "Three modes, and files from before"):

| The file says | It means now |
|---|---|
| `mode = "tiling"` and `[layout] default = "columns"`, or no `default` (the defaults of 0.1.0 to 0.2.4) | scrolling; tiling layout master-stack |
| `mode = "tiling"` and `[layout] default = "grid"` (any other layout) | tiling with that layout |
| no `mode`, `[layout] default = "grid"` | tiling with grid |
| `mode = "stacking"` | stacking |
| `"columns"` in `[layout] cycle` | left out of the cycle |
| `layout = "columns"` in a rule, a named workspace or a `set-layout` binding | kept: no tiling layout of its own; `set-layout columns` is scrolling mode |

**A user's file** (0.2.4's defaults with `magnet = 20`). Before, the lines that count:

```toml
mode = "tiling"
[layout]
default = "columns"
cycle = ["columns", "master-stack", "monocle", "grid", "spiral", "dwindle"]
[stacking]
magnet = 20
```

meant tiling mode with scrolling columns, the cycle going through all six. After the upgrade the file is the same, byte for byte, and means: scrolling mode, master-stack as the tiling layout, the cycle `["master-stack", "monocle", "grid", "spiral", "dwindle"]` in tiling mode, magnet 20. `victi-config check` says so and still passes:

```
$ victi-config check ~/.config/victi/metator.toml
/home/…/.config/victi/metator.toml: ok
  note: [layout] default = "columns": scrolling columns are a mode of their own now (mode = "scrolling"); the tiling layout is master-stack
  note: mode = "tiling" with scrolling columns as the layout (no other [layout] default): read as mode = "scrolling"; write [layout] default = "master-stack" (or another tiling layout) for tiling mode
  note: [layout] cycle: "columns" left out: scrolling columns are a mode of their own now (toggle-mode, set-mode), not a layout of the cycle
```

metator logs the same lines when it reads the file. To make the file say it in the new words (not needed), choose "Scrolling" under Windows → Window arrangement in Settings, which writes `mode = "scrolling"` and `default = "master-stack"` and leaves the rest; or by hand:

```
cd ~/.config/victi
cp metator.toml metator.toml.bak
sed -i 's/^mode = "tiling"$/mode = "scrolling"/; /^\[layout\]/,/^\[/ s/^default = "columns"$/default = "master-stack"/' metator.toml
victi-config check metator.toml
```

A file the Settings app of 0.2.4 wrote while looking for scrolling (`mode = "tiling"` with `[layout] default = "grid"`) means what it said: tiling with the grid. Choose Scrolling on the Windows page (or write `mode = "scrolling"`).

**Restarting.** limen and metator restart together with the session, so a new metator does not meet an old one's windows. If metator alone is restarted across the upgrade, it reads the old one's window tags (`mode=tiling lay=columns`) and state file as scrolling. An old metator that reads a new one's state file finds `"mode": "tiling"` for scrolling and tiling alike, with its workspaces' layouts (scrolling columns for scrolling), which is its own tiling with columns; tags saying `mode=scrolling` it reads as its tiling. Nothing crashes either way. The socket's `mode` says `"scrolling"` now where it said `"tiling"` with `"layout": "columns"`; the shell, the dock, Settings and the soak tool of this release read the three values.
