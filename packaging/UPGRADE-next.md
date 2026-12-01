# Upgrading to the next release (stub)

What changed is in [CHANGELOG.md](CHANGELOG.md), "Unreleased". This note is filled in when the release is made; for now it holds what a person upgrading must do by hand.

## Every package at once

limen-protocols is at the sixth revision of the window-manager protocol: limen and metator of the next release refuse those of 0.2.4. Install every VictiDE package in one transaction and start a new session (log out and in); never upgrade limen or metator alone under a running session.

## The settings files in `~/.config/victi/`

### shell.toml: `[bar] height` is the islands' height

The bar is floating islands now, and `[bar] height` is their height (default 30); the bar keeps that and 8 px either side (46 px at 30). There is no migration: a shell.toml that sets `height = 40` (a copy of the old defaults, or one Settings wrote) now gets 40 px islands and a 56 px bar. Set it to 30, or remove the line:

```
cd ~/.config/victi
grep -n '^height' shell.toml          # under [bar]
sed -i.bak '/^\[bar\]/,/^\[/ s/^height = 40$/height = 30/' shell.toml
victi-config check shell.toml
```

The same holds for `[dock] icon_size = 48` and `magnification = 1.6`, the old defaults written out: the new ones are 44 and 1.4.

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
