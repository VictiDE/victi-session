#!/usr/bin/env python3
"""Generates the default key table of chapter 5 of the VictiDE manual.

Sources, read as files (nothing is run):

  victi-config/defaults/metator.toml   the default [[bindings]] and
                                       [[pointer_bindings]] (the same text
                                       `victi-config defaults metator` prints)
  metator/src/bindings/actions.rs      the names of every action metator runs
                                       (SIMPLE_ACTIONS, plus focus-workspace,
                                       spawn, set-layout, set-mode and
                                       switch-layout)

What this script adds by hand (the dictionaries below): the group of each action,
a one-line description, and the mode(s) in which it does something. An action
with no entry makes the script fail, so a new action cannot go undocumented.
The "Also" column comes from each binding's switches in the defaults file
(repeat, allow_when_locked, allow_inhibiting; left out: false, false, true).

The block names its sources by a hash of those two files, not by a date or a
commit: `--check` fails when one of them changed, and only then, with or
without git.

Usage:
  gen-shortcuts.py [--root DIR] [--write FILE] [--check FILE]

  --root DIR    the directory that holds the repositories side by side
                (default: three levels above this script's repository,
                that is, the directory above victi-session)
  --write FILE  replace the text between the GENERATED markers of FILE
  --check FILE  exit 1 if FILE's generated block is out of date
Without --write or --check the block is printed.
"""
import argparse
import hashlib
import pathlib
import re
import sys
import tomllib

BEGIN = "<!-- BEGIN GENERATED: shortcuts -->"
END = "<!-- END GENERATED: shortcuts -->"

# (group, description, mode note). The mode note says where the action does
# something: "any", "tiled" (scrolling or tiling mode, on a tiled window),
# "scrolling" (scrolling mode: the columns), "tiling" (tiling mode: its
# layouts), "free" (a window that is free: stacking mode or floating).
ACTIONS = {
    # programs
    "spawn": ("Programs and the session", None, "any"),
    "toggle-keyboard-shortcuts-inhibit": ("Programs and the session", "Make a window that takes every key (a virtual machine, a remote desktop) give the keys back to the desktop, or take them again (¹).", "any"),
    # windows
    "close-window": ("Windows", "Close the focused window.", "any"),
    "toggle-maximize": ("Windows", "Maximize the focused window, or restore it. A tiled window's column takes the full width.", "any"),
    "toggle-fullscreen": ("Windows", "Fullscreen the focused window over the whole output (the bar hides), or restore it.", "any"),
    "toggle-floating": ("Windows", "Float the focused window above the layout, or tile it again.", "tiled"),
    "toggle-always-on-top": ("Windows", "Keep the focused window above the others, or stop.", "any"),
    "toggle-on-all-workspaces": ("Windows", "Show the focused window on every workspace of its output (it becomes a free window), or stop.", "any"),
    "snap-left": ("Windows", "Free window: left half; from the right half back to where it was.", "free"),
    "snap-right": ("Windows", "Free window: right half; from the left half back to where it was.", "free"),
    "snap-up": ("Windows", "Free window: maximize, or from a bottom half or quarter up.", "free"),
    "snap-down": ("Windows", "Free window: from maximized back, or down to a half or quarter.", "free"),
    "move-to-scratchpad": ("Windows", "Put the focused window in the scratchpad (hidden, free).", "any"),
    "toggle-scratchpad": ("Windows", "Show the scratchpad's last window centred on the focused output, or hide it again.", "any"),
    # focus
    "focus-left": ("Focus", "Focus the window to the left.", "any"),
    "focus-right": ("Focus", "Focus the window to the right.", "any"),
    "focus-up": ("Focus", "Focus the window above.", "any"),
    "focus-down": ("Focus", "Focus the window below.", "any"),
    "focus-output-left": ("Focus", "Focus the output to the left.", "any"),
    "focus-output-right": ("Focus", "Focus the output to the right.", "any"),
    # arranging
    "move-column-left": ("Arranging tiled windows", "Move the focused column (list layouts: window) left.", "tiled"),
    "move-column-right": ("Arranging tiled windows", "Move the focused column (list layouts: window) right.", "tiled"),
    "swap-up": ("Arranging tiled windows", "Swap the focused window with the one above (columns: move it up in its column).", "tiled"),
    "swap-down": ("Arranging tiled windows", "Swap the focused window with the one below.", "tiled"),
    "swap-left": ("Arranging tiled windows", "Swap with the window on the left.", "tiled"),
    "swap-right": ("Arranging tiled windows", "Swap with the window on the right.", "tiled"),
    "consume-into-column-left": ("Arranging tiled windows", "Columns: put the window at the bottom of the column on its left.", "scrolling"),
    "consume-into-column-right": ("Arranging tiled windows", "Columns: put the window at the bottom of the column on its right.", "scrolling"),
    "expel-from-column": ("Arranging tiled windows", "Columns: take the window out of its column into a new one on the right.", "scrolling"),
    "grow-column": ("Arranging tiled windows", "Columns: widen the column by 0.1 of the usable width. Master and stack: widen the master area.", "tiled"),
    "shrink-column": ("Arranging tiled windows", "The opposite of grow-column.", "tiled"),
    "cycle-column-width": ("Arranging tiled windows", "Columns: the next preset width (a third, a half, two thirds, full).", "scrolling"),
    "cycle-column-width-back": ("Arranging tiled windows", "Columns: the previous preset width.", "scrolling"),
    "cycle-window-height": ("Arranging tiled windows", "The focused window's next preset height in its column (a third, a half, two thirds).", "scrolling"),
    "cycle-window-height-back": ("Arranging tiled windows", "The focused window's previous preset height.", "scrolling"),
    "toggle-tabbed-column": ("Arranging tiled windows", "Columns: show the column's windows as tabs, or stacked again.", "scrolling"),
    "centre-column": ("Arranging tiled windows", "Columns: scroll so that the focused column is in the middle.", "scrolling"),
    "increase-masters": ("Arranging tiled windows", "Master and stack: one more window in the master area.", "tiling"),
    "decrease-masters": ("Arranging tiled windows", "Master and stack: one fewer window in the master area.", "tiling"),
    "rotate-layout": ("Arranging tiled windows", "Master and stack: turn the master area a quarter turn. Spiral and dwindle: turn the first split.", "tiling"),
    # mode and layout
    "toggle-mode": ("Mode and layout", "The next mode for the whole system: scrolling, tiling, stacking, scrolling again.", "any"),
    "set-mode": ("Mode and layout", "Switch the whole system to the named mode: scrolling, tiling or stacking.", "any"),
    "next-layout": ("Mode and layout", "The next tiling layout on the focused workspace (nothing in scrolling and stacking mode).", "tiling"),
    "previous-layout": ("Mode and layout", "The previous tiling layout on the focused workspace (nothing in scrolling and stacking mode).", "tiling"),
    "set-layout": ("Mode and layout", "Tiling mode, with the named layout on the focused workspace (`columns`: scrolling mode).", "any"),
    "switch-layout": ("Mode and layout", "Switch the keyboard to its next layout, or to one by number (from 0).", "any"),
    # workspaces
    "focus-workspace": ("Workspaces and outputs", None, "any"),
    "switch-workspace-up": ("Workspaces and outputs", "Show the workspace above.", "any"),
    "switch-workspace-down": ("Workspaces and outputs", "Show the workspace below.", "any"),
    "focus-workspace-previous": ("Workspaces and outputs", "Show the workspace this output showed before (back and forth).", "any"),
    "move-window-to-workspace-up": ("Workspaces and outputs", "Send the focused window to the workspace above; the view follows.", "any"),
    "move-window-to-workspace-down": ("Workspaces and outputs", "Send the focused window to the workspace below; the view follows.", "any"),
    "move-column-to-workspace-up": ("Workspaces and outputs", "Send the focused column (list layouts: window) to the workspace above.", "any"),
    "move-column-to-workspace-down": ("Workspaces and outputs", "Send the focused column (list layouts: window) to the workspace below.", "any"),
    "move-window-to-output-left": ("Workspaces and outputs", "Send the focused window to the output on the left; focus follows.", "any"),
    "move-window-to-output-right": ("Workspaces and outputs", "Send the focused window to the output on the right; focus follows.", "any"),
    "move-column-to-output-left": ("Workspaces and outputs", "Send the focused column to the output on the left.", "any"),
    "move-column-to-output-right": ("Workspaces and outputs", "Send the focused column to the output on the right.", "any"),
    "move-workspace-to-output-left": ("Workspaces and outputs", "Move the shown workspace, with its windows, to the output on the left.", "any"),
    "move-workspace-to-output-right": ("Workspaces and outputs", "Move the shown workspace, with its windows, to the output on the right.", "any"),
    # the strip, the outputs, floating windows (niri's verbs)
    "focus-column-first": ("Focus", "Focus the first column of the strip (list layouts: the first window).", "tiled"),
    "focus-column-last": ("Focus", "Focus the last column of the strip (list layouts: the last window).", "tiled"),
    "focus-column-right-or-first": ("Focus", "Focus the column on the right; from the last, the first.", "any"),
    "focus-column-left-or-last": ("Focus", "Focus the column on the left; from the first, the last.", "any"),
    "focus-column": ("Focus", "Focus column N of the strip (list layouts: window N).", "tiled"),
    "focus-left-or-output": ("Focus", "Focus the window to the left; with none, the output to the left.", "any"),
    "focus-right-or-output": ("Focus", "Focus the window to the right; with none, the output to the right.", "any"),
    "focus-up-or-output": ("Focus", "Focus the window above; with none, the output above.", "any"),
    "focus-down-or-output": ("Focus", "Focus the window below; with none, the output below.", "any"),
    "focus-up-or-workspace": ("Focus", "Focus the window above; with none, the workspace above.", "any"),
    "focus-down-or-workspace": ("Focus", "Focus the window below; with none, the workspace below.", "any"),
    "focus-down-or-left": ("Focus", "Focus the window below; with none, the one to the left.", "any"),
    "focus-down-or-right": ("Focus", "Focus the window below; with none, the one to the right.", "any"),
    "focus-up-or-left": ("Focus", "Focus the window above; with none, the one to the left.", "any"),
    "focus-up-or-right": ("Focus", "Focus the window above; with none, the one to the right.", "any"),
    "focus-down-or-top": ("Focus", "Focus the window below; from the bottom of the column, its top.", "scrolling"),
    "focus-up-or-bottom": ("Focus", "Focus the window above; from the top of the column, its bottom.", "scrolling"),
    "focus-window-top": ("Focus", "Focus the top window of the focused column.", "scrolling"),
    "focus-window-bottom": ("Focus", "Focus the bottom window of the focused column.", "scrolling"),
    "focus-window-previous": ("Focus", "Focus the window that had focus before, on the same workspace.", "any"),
    "focus-floating": ("Focus", "Focus the topmost floating window.", "tiled"),
    "focus-tiling": ("Focus", "Focus the tiled window that had focus last.", "tiled"),
    "switch-focus-floating-tiling": ("Focus", "Go between the floating windows and the tiled ones with the keyboard.", "tiled"),
    "focus-output-up": ("Focus", "Focus the output above.", "any"),
    "focus-output-down": ("Focus", "Focus the output below.", "any"),
    "focus-output-next": ("Focus", "Focus the next output (left to right, then top to bottom, round).", "any"),
    "focus-output-previous": ("Focus", "Focus the previous output.", "any"),
    "focus-output": ("Focus", "Focus the output with that connector name.", "any"),
    "move-window-to-floating": ("Windows", "Float the focused window (nothing if it floats).", "any"),
    "move-window-to-tiling": ("Windows", "Tile the focused window again (nothing if it is tiled).", "any"),
    "move-column-to-first": ("Arranging tiled windows", "Move the focused column to the start of the strip (list layouts: the window to the first place).", "tiled"),
    "move-column-to-last": ("Arranging tiled windows", "Move the focused column to the end of the strip.", "tiled"),
    "move-column-to-index": ("Arranging tiled windows", "Move the focused column to place N of the strip.", "tiled"),
    "move-window-up-or-to-workspace-up": ("Arranging tiled windows", "Move the window up in its column; from the top, to the workspace above.", "any"),
    "move-window-down-or-to-workspace-down": ("Arranging tiled windows", "Move the window down in its column; from the bottom, to the workspace below.", "any"),
    "move-column-left-or-to-output-left": ("Arranging tiled windows", "Move the column left; from the strip's start, to the output on the left.", "any"),
    "move-column-right-or-to-output-right": ("Arranging tiled windows", "Move the column right; from the strip's end, to the output on the right.", "any"),
    "consume-or-expel-left": ("Arranging tiled windows", "Columns: take the window out of its column to the left, or, alone, into the column on the left.", "scrolling"),
    "consume-or-expel-right": ("Arranging tiled windows", "Columns: the same to the right.", "scrolling"),
    "centre-visible-columns": ("Arranging tiled windows", "Columns: scroll so that the columns shown whole are in the middle together.", "scrolling"),
    "expand-column-to-available-width": ("Arranging tiled windows", "Columns: widen the focused column into the room the other columns on screen leave.", "scrolling"),
    "set-column-width": ("Arranging tiled windows", "Set the column's width (50%) or change it (+10%, -10%).", "tiled"),
    "set-window-height": ("Arranging tiled windows", "Set the window's share of its column's height (50%) or change it (+10%, -10%).", "scrolling"),
    "reset-window-height": ("Arranging tiled windows", "Columns: the windows of the focused column share its height equally again.", "scrolling"),
    "move-window-to-workspace": ("Workspaces and outputs", None, "any"),
    "move-column-to-workspace": ("Workspaces and outputs", None, "any"),
    "move-workspace-up": ("Workspaces and outputs", "Move the shown workspace one place up on its output.", "any"),
    "move-workspace-down": ("Workspaces and outputs", "Move the shown workspace one place down on its output.", "any"),
    "move-workspace-to-index": ("Workspaces and outputs", "Move the shown workspace to place N on its output.", "any"),
    "move-window-to-output-up": ("Workspaces and outputs", "Send the focused window to the output above.", "any"),
    "move-window-to-output-down": ("Workspaces and outputs", "Send the focused window to the output below.", "any"),
    "move-window-to-output-next": ("Workspaces and outputs", "Send the focused window to the next output.", "any"),
    "move-window-to-output-previous": ("Workspaces and outputs", "Send the focused window to the previous output.", "any"),
    "move-window-to-output": ("Workspaces and outputs", "Send the focused window to the output with that connector name.", "any"),
    "move-column-to-output-up": ("Workspaces and outputs", "Send the focused column to the output above.", "any"),
    "move-column-to-output-down": ("Workspaces and outputs", "Send the focused column to the output below.", "any"),
    "move-column-to-output-next": ("Workspaces and outputs", "Send the focused column to the next output.", "any"),
    "move-column-to-output-previous": ("Workspaces and outputs", "Send the focused column to the previous output.", "any"),
    "move-column-to-output": ("Workspaces and outputs", "Send the focused column to the output with that connector name.", "any"),
    "move-workspace-to-output-up": ("Workspaces and outputs", "Move the shown workspace to the output above.", "any"),
    "move-workspace-to-output-down": ("Workspaces and outputs", "Move the shown workspace to the output below.", "any"),
    "move-workspace-to-output-next": ("Workspaces and outputs", "Move the shown workspace to the next output.", "any"),
    "move-workspace-to-output-previous": ("Workspaces and outputs", "Move the shown workspace to the previous output.", "any"),
    "move-workspace-to-output": ("Workspaces and outputs", "Move the shown workspace to the output with that connector name.", "any"),
    # overview, switcher
    "switcher-next": ("Switcher and overview", "Open the window switcher, or move on while it is open. Let the modifier go to pick.", "any"),
    "switcher-previous": ("Switcher and overview", "The same, backwards.", "any"),
    "toggle-overview": ("Switcher and overview", "Show or leave the overview.", "any"),
    "window-menu": ("Windows", "Open or close the focused window's menu, also for a window without a frame.", "any"),
}

SPAWN = {
    ("victi-shell", "terminal"): "Open the default terminal (Settings, Default apps; foot when none is chosen).",
    ("victi-shell", "msg", "launcher", "toggle"): "Open or close the launcher.",
    ("victi-lock",): "Lock the screen.",
    ("victi-shell", "msg", "notifications", "centre"): "Open or close the notification centre.",
    ("victi-shell", "msg", "bar", "focus"): "Put the keyboard on the bar (arrows, Enter, Escape).",
    ("victi-shell", "msg", "osd", "volume", "up"): "Raise the volume by a step and show it on screen.",
    ("victi-shell", "msg", "osd", "volume", "down"): "Lower the volume by a step and show it on screen.",
    ("victi-shell", "msg", "osd", "volume", "mute"): "Mute or unmute the speakers and show it.",
    ("victi-shell", "msg", "osd", "mic", "mute"): "Mute or unmute the microphone and show it.",
    ("victi-shell", "msg", "osd", "brightness", "up"): "Raise the backlight by a step and show it (where there is one).",
    ("victi-shell", "msg", "osd", "brightness", "down"): "Lower the backlight by a step and show it (where there is one).",
    ("victi-shell", "msg", "screenshot", "region"): "Take a screenshot of a region you drag over the frozen screen.",
    ("victi-shell", "msg", "screenshot", "output"): "Take a screenshot of the whole output the pointer is on, at once.",
    ("victi-shell", "msg", "screenshot", "window"): "Take a screenshot of one window you pick.",
    ("victi-shell", "msg", "session"): "Open the session menu (lock, log out, suspend, restart, power off).",
    ("victi-shell", "msg", "clipboard"): "Open the clipboard history.",
    ("victi-shell", "msg", "player", "toggle"): "Open or close the full-screen player (what plays now).",
}

# Actions numbered by a workspace in the defaults: the description of one
# binding, and of the row that gathers 1 to 9.
WORKSPACE_ROWS = {
    "focus-workspace": "Show workspace %s of the focused output.",
    "move-window-to-workspace": "Send the focused window to workspace %s of its output; the view follows.",
    "move-column-to-workspace": "Send the focused column to workspace %s of its output; the view follows.",
}
COLLAPSED = {
    "focus-workspace": "Show workspace 1 to 9 of the focused output.",
    "move-window-to-workspace": "Send the focused window to workspace 1 to 9 of its output; the view follows.",
    "move-column-to-workspace": "Send the focused column (list layouts: window) to workspace 1 to 9; the view follows.",
}

# The actions with an argument, as the list of actions with no key writes them.
ARGUMENTS = {
    "focus-column": "focus-column N",
    "move-column-to-index": "move-column-to-index N",
    "move-window-to-workspace": "move-window-to-workspace NAME",
    "move-column-to-workspace": "move-column-to-workspace NAME",
    "move-workspace-to-index": "move-workspace-to-index N",
    "focus-output": "focus-output NAME",
    "move-window-to-output": "move-window-to-output NAME",
    "move-column-to-output": "move-column-to-output NAME",
    "move-workspace-to-output": "move-workspace-to-output NAME",
    "set-column-width": "set-column-width SIZE",
    "set-window-height": "set-window-height SIZE",
}

GROUPS = [
    "Programs and the session",
    "Windows",
    "Focus",
    "Arranging tiled windows",
    "Mode and layout",
    "Workspaces and outputs",
    "Switcher and overview",
]

MODE_TEXT = {
    "any": "every mode",
    "tiled": "scrolling and tiling mode, tiled windows",
    "scrolling": "scrolling mode",
    "tiling": "tiling mode",
    "free": "free windows (stacking mode, floating)",
}


def die(msg):
    sys.exit("gen-shortcuts: " + msg)


def action_names(actions_rs):
    """Every action name metator accepts: SIMPLE_ACTIONS, the four with
    arguments and ARGUMENT_ACTIONS (where there is that list)."""
    text = actions_rs.read_text()
    start = text.index("pub const SIMPLE_ACTIONS")
    end = text.index("];", start)
    names = re.findall(r'\(\s*"([a-z-]+)"\s*,\s*Action::\w+\s*,?\s*\)', text[start:end])
    if not names:
        die("no SIMPLE_ACTIONS found in " + str(actions_rs))
    names += ["focus-workspace", "spawn", "set-layout", "set-mode", "switch-layout"]
    if "pub const ARGUMENT_ACTIONS" in text:
        start = text.index("pub const ARGUMENT_ACTIONS")
        end = text.index("];", start)
        names += re.findall(r'"([a-z-]+)"', text[start:end])
    return names


def inputs(root):
    """Every file the table is made from, as (name in the stamp, path)."""
    return [
        ("victi-config/defaults/metator.toml", root / "victi-config/defaults/metator.toml"),
        ("metator/src/bindings/actions.rs", root / "metator/src/bindings/actions.rs"),
    ]


def stamp(files):
    """A hash of exactly these files' names and contents: the table changes
    only when it does, and it needs no git (a tree copied without .git, a
    source tarball)."""
    h = hashlib.sha256()
    for name, path in files:
        data = path.read_bytes()
        h.update(b"%s\0%d\0" % (name.encode(), len(data)))
        h.update(data)
    return h.hexdigest()[:16]


def describe(action, extra):
    group, desc, mode = ACTIONS[action]
    if action == "spawn":
        desc = SPAWN.get(tuple(extra["command"]), "Run `%s`." % " ".join(extra["command"]))
    return group, desc, mode


def build(root):
    cfg_path = root / "victi-config/defaults/metator.toml"
    cfg = tomllib.loads(cfg_path.read_text())
    names = action_names(root / "metator/src/bindings/actions.rs")
    for name in names:
        if name not in ACTIONS:
            die("action %r of metator has no entry in ACTIONS" % name)

    rows = []  # (group, chord, action label, description, mode, also)
    for b in cfg["bindings"]:
        action = b["action"]
        if action not in ACTIONS:
            die("action %r of the defaults has no entry in ACTIONS" % action)
        label = action
        if action == "spawn":
            label = "spawn " + " ".join(b["command"])
        if action in WORKSPACE_ROWS:
            label = "%s %s" % (action, b["workspace"])
        group, desc, mode = describe(action, b)
        if action in WORKSPACE_ROWS:
            desc = WORKSPACE_ROWS[action] % b["workspace"]
        rows.append((group, b["chord"], label, desc, mode, also(b)))
    bound = {b["action"] for b in cfg["bindings"]}
    unbound = sorted(n for n in set(names) if n not in bound and n not in ("set-layout", "set-mode", "focus-workspace", "switch-layout") and n not in ARGUMENTS)
    unbound += ["set-mode scrolling|tiling|stacking", "set-layout NAME", "focus-workspace NAME"]
    if "switch-layout" not in bound:
        unbound.append("switch-layout [next|N]")
    unbound += [ARGUMENTS[n] for n in names if n in ARGUMENTS]
    return cfg, rows, unbound


# What a binding does besides its action, from its switches.
LATER = "¹"


def also(b):
    out = []
    if b.get("repeat", False):
        out.append("repeats while held")
    if b.get("allow_when_locked", False):
        out.append("at the lock screen" + LATER)
    if not b.get("allow_inhibiting", True):
        out.append("over any window" + LATER)
    return ", ".join(out)


def collapse(rows):
    """Super+1 ... Super+9 become one row, for each action numbered so."""
    for action, text in COLLAPSED.items():
        out, digits = [], []
        for r in rows:
            if r[2].startswith(action + " ") and re.fullmatch(r"[A-Za-z+]*\d", r[1]):
                digits.append(r)
            else:
                out.append(r)
        if digits:
            first, last = digits[0], digits[-1]
            merged = (first[0], "%s … %s" % (first[1], last[1]), action + " N", text, "any", first[5])
            # keep the merged row where the first digit was
            idx = next(i for i, r in enumerate(rows) if r is first)
            pos = len([r for r in rows[:idx] if r not in digits])
            out.insert(pos, merged)
        rows = out
    return rows


def esc(s):
    return s.replace("|", "\\|")


def render(root):
    cfg, rows, unbound = build(root)
    rows = collapse(rows)
    lines = [
        BEGIN,
        "",
        "*Generated by `docs/manual/tools/gen-shortcuts.py` from `victi-config/defaults/metator.toml` and "
        "`metator/src/bindings/actions.rs` (sources %s: a hash of the two files). Do not edit by hand; run the "
        "script again.*" % stamp(inputs(root)),
        "",
    ]
    for g in GROUPS:
        part = [r for r in rows if r[0] == g]
        if not part:
            continue
        lines += ["### " + g, "", "| Keys | Action | What it does | Works in | Also |", "|---|---|---|---|---|"]
        for _, chord, label, desc, mode, extra in part:
            lines.append("| `%s` | `%s` | %s | %s | %s |" % (chord, esc(label), esc(desc), MODE_TEXT[mode], extra))
        lines.append("")
    lines += [LATER + " limen applies it: at the lock screen a key a password could need still goes to the lock, and "
              "\"over any window\" means also over a window that takes every key (see \"Held keys, the lock "
              "screen and windows that take every key\" below).", ""]
    pointer = cfg.get("pointer_bindings", [])
    lines += ["### Pointer", "", "| Keys | Action | What it does |", "|---|---|---|"]
    ptxt = {"move-window": "Move the window under the pointer while the button is held.",
            "resize-window": "Resize the window under the pointer while the button is held."}
    for p in pointer:
        lines.append("| `%s` drag | `%s` | %s |" % (p["chord"], p["action"], ptxt[p["action"]]))
    lines += ["", "### Actions with no key", "",
              "These actions exist, but no key runs them by default. Write a `[[bindings]]` for one to give it a key "
              "(it replaces the whole default list: copy the list first, chapter 6), "
              "or run it with `metator msg action NAME` (chapter 8).", ""]
    bindable = [u for u in unbound]
    lines.append(", ".join("`%s`" % u for u in bindable) + ".")
    lines += ["", END]
    return "\n".join(lines) + "\n"


def splice(text, block):
    if BEGIN not in text or END not in text:
        die("the markers %s ... %s are not in the file" % (BEGIN, END))
    head = text[: text.index(BEGIN)]
    tail = text[text.index(END) + len(END):].lstrip("\n")
    return head + block.rstrip("\n") + "\n\n" + tail if tail else head + block


def main():
    here = pathlib.Path(__file__).resolve()
    default_root = here.parents[4]  # docs/manual/tools/gen-shortcuts.py -> repository -> parent
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--root", type=pathlib.Path, default=default_root)
    ap.add_argument("--write", type=pathlib.Path)
    ap.add_argument("--check", type=pathlib.Path)
    a = ap.parse_args()
    block = render(a.root)
    if a.write:
        a.write.write_text(splice(a.write.read_text(), block))
    elif a.check:
        current = a.check.read_text()
        want = splice(current, block)
        if current != want:
            print("%s: the generated block is out of date" % a.check, file=sys.stderr)
            sys.exit(1)
    else:
        sys.stdout.write(block)


if __name__ == "__main__":
    main()
