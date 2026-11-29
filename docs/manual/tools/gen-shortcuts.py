#!/usr/bin/env python3
"""Generates the default key table of chapter 5 of the VictiDE manual.

Sources, read as files (nothing is run):

  victi-config/defaults/metator.toml   the bindings victi-config's defaults give,
                                       and the default pointer bindings
  metator/src/policy.rs                the built-in chords of metator's own
                                       actions (Seam::own_bindings)
  metator/src/bindings/actions.rs      the names of those actions (OWN_ACTIONS)

What this script adds by hand (the dictionaries below): the group of each action,
a one-line description, and the mode(s) in which it does something. An action
with no entry makes the script fail, so a new action cannot go undocumented.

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
import datetime
import pathlib
import re
import subprocess
import sys
import tomllib

BEGIN = "<!-- BEGIN GENERATED: shortcuts -->"
END = "<!-- END GENERATED: shortcuts -->"

# (group, description, mode note). The mode note says where the action does
# something: "any", "tiling" (tiling mode, on a tiled window), "free" (a window
# that is free: stacking mode or floating), "tiling+stacking" differs.
ACTIONS = {
    # programs
    "spawn": ("Programs and the session", None, "any"),
    # windows
    "close-window": ("Windows", "Close the focused window.", "any"),
    "toggle-maximize": ("Windows", "Maximize the focused window, or restore it. A tiled window's column takes the full width.", "any"),
    "toggle-fullscreen": ("Windows", "Fullscreen the focused window over the whole output (the bar hides), or restore it.", "any"),
    "toggle-floating": ("Windows", "Float the focused window above the layout, or tile it again.", "tiling"),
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
    "move-column-left": ("Arranging tiled windows", "Move the focused column (list layouts: window) left.", "tiling"),
    "move-column-right": ("Arranging tiled windows", "Move the focused column (list layouts: window) right.", "tiling"),
    "swap-up": ("Arranging tiled windows", "Swap the focused window with the one above (columns: move it up in its column).", "tiling"),
    "swap-down": ("Arranging tiled windows", "Swap the focused window with the one below.", "tiling"),
    "swap-left": ("Arranging tiled windows", "Swap with the window on the left.", "tiling"),
    "swap-right": ("Arranging tiled windows", "Swap with the window on the right.", "tiling"),
    "consume-into-column-left": ("Arranging tiled windows", "Columns: put the window at the bottom of the column on its left.", "tiling"),
    "consume-into-column-right": ("Arranging tiled windows", "Columns: put the window at the bottom of the column on its right.", "tiling"),
    "expel-from-column": ("Arranging tiled windows", "Columns: take the window out of its column into a new one on the right.", "tiling"),
    "grow-column": ("Arranging tiled windows", "Columns: widen the column by 0.1 of the usable width. Master and stack: widen the master area.", "tiling"),
    "shrink-column": ("Arranging tiled windows", "The opposite of grow-column.", "tiling"),
    "cycle-column-width": ("Arranging tiled windows", "Columns: the next preset width (a third, a half, two thirds, full).", "tiling"),
    "cycle-column-width-back": ("Arranging tiled windows", "Columns: the previous preset width.", "tiling"),
    "toggle-tabbed-column": ("Arranging tiled windows", "Columns: show the column's windows as tabs, or stacked again. The shipped frame scene draws no tab labels yet.", "tiling"),
    "centre-column": ("Arranging tiled windows", "Columns: scroll so that the focused column is in the middle.", "tiling"),
    "increase-masters": ("Arranging tiled windows", "Master and stack: one more window in the master area.", "tiling"),
    "decrease-masters": ("Arranging tiled windows", "Master and stack: one fewer window in the master area.", "tiling"),
    "rotate-layout": ("Arranging tiled windows", "Master and stack: turn the master area a quarter turn. Spiral and dwindle: turn the first split.", "tiling"),
    # mode and layout
    "toggle-mode": ("Mode and layout", "Switch the whole system between tiling and stacking.", "any"),
    "next-layout": ("Mode and layout", "The next layout on the focused workspace.", "any"),
    "previous-layout": ("Mode and layout", "The previous layout on the focused workspace.", "any"),
    "set-layout": ("Mode and layout", "The focused workspace takes the named layout.", "any"),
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
    # overview, switcher
    "switcher-next": ("Switcher and overview", "Open the window switcher, or move on while it is open. Let the modifier go to pick.", "any"),
    "switcher-previous": ("Switcher and overview", "The same, backwards.", "any"),
    "toggle-overview": ("Switcher and overview", "Show or leave the overview.", "any"),
}

SPAWN = {
    ("foot",): "Open a terminal (foot).",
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
    ("victi-shell", "msg", "screenshot", "output"): "Take a screenshot of the whole focused output at once.",
    ("victi-shell", "msg", "screenshot", "window"): "Take a screenshot of one window you pick.",
    ("victi-shell", "msg", "session"): "Open the session menu (lock, log out, suspend, restart, power off).",
    ("victi-shell", "msg", "clipboard"): "Open the clipboard history.",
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
    "any": "both modes",
    "tiling": "tiling mode, tiled windows",
    "free": "free windows (stacking mode, floating)",
}


def die(msg):
    sys.exit("gen-shortcuts: " + msg)


def own_actions(actions_rs):
    """OWN_ACTIONS: the Rust expression of each action -> its name."""
    text = re.sub(r"\s+", " ", actions_rs.read_text())
    start = text.index("pub const OWN_ACTIONS")
    end = text.index("];", start)
    table = {}
    for m in re.finditer(r'\( ?"([a-z-]+)", ?(Own::\w+(?:\([^()]*\))?) ?,? ?\)', text[start:end]):
        table[m.group(2)] = m.group(1)
    if not table:
        die("no OWN_ACTIONS found in " + str(actions_rs))
    return table


def own_chords(policy_rs, names):
    """Seam::default().own_bindings: [(chord, action name)]."""
    text = re.sub(r"\s+", " ", policy_rs.read_text())
    start = text.index("own_bindings: vec![")
    end = text.index("] ,", start) if "] ," in text[start:] else text.index("],", start)
    out = []
    for m in re.finditer(r'\( ?"([^"]+)", ?(Own::\w+(?:\([^()]*\))?) ?,? ?\)', text[start:end]):
        expr = m.group(2)
        if expr not in names:
            die("own binding %s has no name in OWN_ACTIONS" % expr)
        out.append((m.group(1), names[expr]))
    if not out:
        die("no own_bindings found in " + str(policy_rs))
    return out


def rev(repo):
    try:
        return subprocess.check_output(["git", "-C", str(repo), "rev-parse", "--short", "HEAD"], text=True).strip()
    except Exception:
        return "unknown"


def describe(action, extra):
    group, desc, mode = ACTIONS[action]
    if action == "spawn":
        desc = SPAWN.get(tuple(extra["command"]), "Run `%s`." % " ".join(extra["command"]))
    return group, desc, mode


def build(root):
    cfg_path = root / "victi-config/defaults/metator.toml"
    cfg = tomllib.loads(cfg_path.read_text())
    names = own_actions(root / "metator/src/bindings/actions.rs")
    own = own_chords(root / "metator/src/policy.rs", names)

    rows = []  # (group, chord, action label, description, mode, origin)
    used = set()
    for b in cfg["bindings"]:
        action = b["action"]
        if action not in ACTIONS:
            die("action %r of the defaults has no entry in ACTIONS" % action)
        used.add(b["chord"].lower())
        label = action
        if action == "spawn":
            label = "spawn " + " ".join(b["command"])
        if action == "focus-workspace":
            label = "focus-workspace %d" % b["workspace"]
        group, desc, mode = describe(action, b)
        if action == "focus-workspace":
            desc = "Show workspace %d of the focused output." % b["workspace"]
        rows.append((group, b["chord"], label, desc, mode, "defaults"))
    for chord, action in own:
        if action not in ACTIONS:
            die("own action %r has no entry in ACTIONS" % action)
        if chord.lower() in used:
            continue  # the configured list uses the chord: the built-in is not registered
        group, desc, mode = describe(action, {})
        rows.append((group, chord, action, desc, mode, "built in"))
    bound = {r[2] for r in rows}
    unbound = sorted(n for n in set(names.values()) if n not in bound) + ["set-layout NAME", "focus-workspace NAME"]
    return cfg, rows, unbound


def collapse(rows):
    """Super+1 ... Super+9 become one row."""
    out, digits = [], []
    for r in rows:
        if r[2].startswith("focus-workspace ") and re.fullmatch(r"[A-Za-z+]*\d", r[1]):
            digits.append(r)
        else:
            out.append(r)
    if digits:
        first, last = digits[0], digits[-1]
        merged = (first[0], "%s … %s" % (first[1], last[1]), "focus-workspace N",
                  "Show workspace 1 to 9 of the focused output.", "any", "defaults")
        # keep the merged row where the first digit was
        idx = next(i for i, r in enumerate(rows) if r is first)
        pos = len([r for r in rows[:idx] if r not in digits])
        out.insert(pos, merged)
    return out


def esc(s):
    return s.replace("|", "\\|")


def render(root):
    cfg, rows, unbound = build(root)
    rows = collapse(rows)
    today = datetime.date.today().isoformat()
    lines = [
        BEGIN,
        "",
        "*Generated by `docs/manual/tools/gen-shortcuts.py` on %s from `victi-config/defaults/metator.toml` (victi-config %s) and `metator/src/policy.rs` (metator %s). Do not edit by hand; run the script again.*" % (
            today, rev(root / "victi-config"), rev(root / "metator")),
        "",
    ]
    for g in GROUPS:
        part = [r for r in rows if r[0] == g]
        if not part:
            continue
        lines += ["### " + g, "", "| Keys | Action | What it does | Works in |", "|---|---|---|---|"]
        for _, chord, label, desc, mode, origin in sorted(part, key=lambda r: 0):
            mark = "" if origin == "defaults" else " (built in)"
            lines.append("| `%s` | `%s`%s | %s | %s |" % (chord, esc(label), mark, esc(desc), MODE_TEXT[mode]))
        lines.append("")
    pointer = cfg.get("pointer_bindings", [])
    lines += ["### Pointer", "", "| Keys | Action | What it does |", "|---|---|---|"]
    ptxt = {"move-window": "Move the window under the pointer while the button is held.",
            "resize-window": "Resize the window under the pointer while the button is held."}
    for p in pointer:
        lines.append("| `%s` drag | `%s` | %s |" % (p["chord"], p["action"], ptxt[p["action"]]))
    lines += ["", "### Actions with no key", "",
              "These actions exist, but no key runs them by default, and none of them can be given a key in `metator.toml` yet: "
              "they are metator's own actions and victi-config does not know their names. "
              "`metator msg action NAME` runs any of them (chapter 8).", ""]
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
        # the date line changes daily: compare without it
        strip = lambda t: re.sub(r"on \d{4}-\d\d-\d\d from", "on DATE from", t)
        if strip(current) != strip(want):
            print("%s: the generated block is out of date" % a.check, file=sys.stderr)
            sys.exit(1)
    else:
        sys.stdout.write(block)


if __name__ == "__main__":
    main()
