#!/usr/bin/env python3
"""Generates the key tables of chapter 6 (the settings reference) of the VictiDE manual.

Reads, as files:

  victi-config/defaults/*.toml     the default of every key the file sets
  victi-config/src/schema/*.rs     the list of keys (struct fields)
  tools/settings-meta.toml         what a person needs to know about each key
                                   besides its default: type, allowed values,
                                   whether a change applies live, a sentence
                                   (written by hand from the schema's validation
                                   code; this is the part that is not generated)

Each block names its sources by a hash of the files above (every one the
script reads), not by a commit: `--check` fails when one of them changed, and
only then, with or without git.

It fails when the schema has a key that settings-meta.toml lacks, or the other
way round, so a key cannot be added, renamed or removed unnoticed. A default
comes from the default file wherever the file sets the key; otherwise from the
`default` field of the entry.

Usage:
  gen-settings.py [--root DIR] [--write FILE] [--check FILE]

  --write FILE  replace the text between `<!-- BEGIN GENERATED: settings FILE.toml -->`
                and `<!-- END GENERATED: settings FILE.toml -->` markers, per file
  --check FILE  exit 1 when a block is out of date, or a key is missing
Without either, the blocks are printed.
"""
import argparse
import hashlib
import json
import pathlib
import re
import sys
import tomllib

HERE = pathlib.Path(__file__).resolve().parent

FILES = ["victi.toml", "metator.toml", "limen.toml", "shell.toml"]

# struct name -> (schema file, table path of the file it is the content of).
# "[]" marks an array of tables. Fields that hold another struct are listed in
# TABLES and skipped as keys.
STRUCTS = {
    "SharedConfig": ("victi.toml", ""),
    "Appearance": ("victi.toml", "appearance"),
    "Palette": ("victi.toml", "theme.palette"),
    "LookConfig": ("victi.toml", "look"),
    "PluginsConfig": ("victi.toml", "plugins"),
    "MetatorConfig": ("metator.toml", ""),
    "ColumnsConfig": ("metator.toml", "columns"),
    "LayoutConfig": ("metator.toml", "layout"),
    "MasterStackConfig": ("metator.toml", "layout.master_stack"),
    "SpiralConfig": ("metator.toml", "layout.spiral"),
    "StrutsConfig": ("metator.toml", "layout.struts"),
    "FixedWorkspacesConfig": ("metator.toml", "fixed_workspaces"),
    "StackingConfig": ("metator.toml", "stacking"),
    "WorkspaceConfig": ("metator.toml", "workspaces[]"),
    "RawBinding": ("metator.toml", "bindings[]"),
    "FocusConfig": ("metator.toml", "focus"),
    "SwitcherConfig": ("metator.toml", "switcher"),
    "HotCornersConfig": ("metator.toml", "hot_corners"),
    "OverviewConfig": ("metator.toml", "overview"),
    "RawCorner": ("metator.toml", "hot_corners.corner[]"),
    "PointerBinding": ("metator.toml", "pointer_bindings[]"),
    "Rule": ("metator.toml", "rules[]"),
    "RuleTint": ("metator.toml", "rules[].tint"),
    "EffectsConfig": ("metator.toml", "effects"),
    "FramesConfig": ("metator.toml", "frames"),
    "FrameRule": ("metator.toml", "frames.rules[]"),
    "LimenConfig": ("limen.toml", ""),
    "KeyboardConfig": ("limen.toml", "input.keyboard"),
    "PointerConfig": ("limen.toml", "input.pointer"),
    "TouchpadConfig": ("limen.toml", "input.touchpad"),
    "OutputConfig": ("limen.toml", "output[]"),
    "Position": ("limen.toml", "output[].position"),
    "CursorConfig": ("limen.toml", "cursor"),
    "MotionConfig": ("limen.toml", "motion"),
    "ShadersConfig": ("limen.toml", "motion.shaders"),
    "RenderConfig": ("limen.toml", "render"),
    "XwaylandConfig": ("limen.toml", "xwayland"),
    "CaptureConfig": ("limen.toml", "capture"),
    "ShellConfig": ("shell.toml", ""),
    "BarConfig": ("shell.toml", "bar"),
    "ClockConfig": ("shell.toml", "bar.clock"),
    "NotificationsConfig": ("shell.toml", "notifications"),
    "LauncherConfig": ("shell.toml", "launcher"),
    "FilesConfig": ("shell.toml", "launcher.files"),
    "RatesConfig": ("shell.toml", "launcher.rates"),
    "DockConfig": ("shell.toml", "dock"),
    "LockConfig": ("shell.toml", "lock"),
    "WallpaperConfig": ("shell.toml", "wallpaper"),
    "WallpaperOutput": ("shell.toml", "wallpaper.outputs.NAME"),
    "OsdConfig": ("shell.toml", "osd"),
    "SessionConfig": ("shell.toml", "session"),
    "ScreenshotConfig": ("shell.toml", "screenshot"),
    "ClipboardConfig": ("shell.toml", "clipboard"),
    "PlayerConfig": ("shell.toml", "player"),
    "NightLightConfig": ("shell.toml", "night_light"),
    "WidgetsConfig": ("shell.toml", "widgets"),
    "WeatherConfig": ("shell.toml", "widgets.weather"),
    "WidgetItem": ("shell.toml", "widgets.item[]"),
    "HostConfig": ("shell.toml", "shell"),
    "PolkitConfig": ("shell.toml", "polkit"),
    "WelcomeConfig": ("shell.toml", "welcome"),
    "NetworkConfig": ("shell.toml", "network"),
    "BluetoothConfig": ("shell.toml", "bluetooth"),
    "UpdatesConfig": ("shell.toml", "updates"),
    "ComponentConfig": ("shell.toml", "components.NAME"),
}
# Fields that are tables or lists of tables, documented through their own
# struct: (struct, field).
TABLE_FIELDS = {
    ("SharedConfig", "appearance"), ("SharedConfig", "theme"), ("Theme", "palette"), ("SharedConfig", "look"),
    ("SharedConfig", "plugins"),
    ("MetatorConfig", "columns"), ("MetatorConfig", "bindings"), ("MetatorConfig", "focus"),
    ("MetatorConfig", "pointer_bindings"), ("MetatorConfig", "rules"), ("MetatorConfig", "frames"),
    ("MetatorConfig", "layout"), ("MetatorConfig", "stacking"), ("MetatorConfig", "workspaces"),
    ("MetatorConfig", "hot_corners"), ("MetatorConfig", "switcher"), ("HotCornersConfig", "corners"),
    ("MetatorConfig", "effects"), ("Rule", "tint"),
    ("LayoutConfig", "master_stack"), ("LayoutConfig", "spiral"), ("LayoutConfig", "struts"),
    ("MetatorConfig", "fixed_workspaces"), ("MetatorConfig", "overview"),
    ("FramesConfig", "rules"),
    ("LimenConfig", "input"), ("LimenConfig", "outputs"), ("LimenConfig", "cursor"),
    ("LimenConfig", "motion"), ("LimenConfig", "render"), ("LimenConfig", "xwayland"), ("LimenConfig", "capture"),
    ("MotionConfig", "shaders"),
    ("InputConfig", "keyboard"), ("InputConfig", "pointer"), ("InputConfig", "touchpad"),
    ("ShellConfig", "bar"), ("ShellConfig", "notifications"), ("ShellConfig", "launcher"), ("ShellConfig", "dock"),
    ("ShellConfig", "lock"), ("ShellConfig", "components"),
    ("ShellConfig", "wallpaper"), ("ShellConfig", "osd"), ("ShellConfig", "session"),
    ("ShellConfig", "screenshot"), ("ShellConfig", "clipboard"), ("ShellConfig", "player"),
    ("ShellConfig", "night_light"),
    ("ShellConfig", "shell"), ("ShellConfig", "widgets"), ("ShellConfig", "polkit"),
    ("ShellConfig", "network"), ("ShellConfig", "bluetooth"), ("ShellConfig", "updates"),
    ("ShellConfig", "welcome"),
    ("WidgetsConfig", "weather"), ("WidgetsConfig", "items"),
    ("WallpaperConfig", "outputs"),
    ("BarConfig", "clock"),
    ("LauncherConfig", "files"), ("LauncherConfig", "rates"),
}
# Struct field name in Rust -> name in the file.
RENAMED = {("LimenConfig", "outputs"): "output"}
# A key whose field in Rust has another name (`#[serde(rename = …)]`).
FIELD_RENAMED = {("WidgetItem", "kind"): "type"}
# A table that is documented but whose fields come with the path of another.
EXTRA_TABLES = {
    "output[].position": "position",
}

SCHEMA_FILES = ["shared.rs", "metator.rs", "corners.rs", "rules.rs", "frames.rs", "layout.rs", "workspaces.rs", "features.rs", "limen.rs", "shell.rs", "widgets.rs", "effects.rs", "overview.rs"]


def die(msg):
    sys.exit("gen-settings: " + msg)


def schema_keys(root):
    """The set of (file, 'table.path.key') the schema defines."""
    found = set()
    seen_structs = set()
    for name in SCHEMA_FILES:
        text = (root / "victi-config/src/schema" / name).read_text()
        for m in re.finditer(r"^(?:pub )?struct (\w+) \{\n(.*?)^\}", text, re.S | re.M):
            struct, body = m.group(1), m.group(2)
            if struct not in STRUCTS:
                continue  # InputConfig, ComponentName ... hold no keys of their own
            seen_structs.add(struct)
            fname, table = STRUCTS[struct]
            skip = False  # a field `#[serde(skip)]` is not in the file
            for line in body.splitlines():
                if line.strip() == "#[serde(skip)]":
                    skip = True
                    continue
                fm = re.match(r"\s+(?:pub )?(\w+):\s", line)
                if not fm:
                    continue
                if skip:
                    skip = False
                    continue
                if (struct, fm.group(1)) in TABLE_FIELDS:
                    continue
                key = FIELD_RENAMED.get((struct, fm.group(1)), fm.group(1))
                found.add((fname, (table + "." if table else "") + key))
    missing = set(STRUCTS) - seen_structs
    if missing:
        die("structs not found in the schema: %s" % ", ".join(sorted(missing)))
    return found


def meta(path):
    data = tomllib.loads(path.read_text())
    out = {}
    for k in data["key"]:
        key = (k["file"], k["path"])
        if key in out:
            die("duplicate entry %s %s" % key)
        out[key] = k
    return out


def literal(v):
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, str):
        return json.dumps(v)
    if isinstance(v, list):
        return "[" + ", ".join(literal(x) for x in v) + "]"
    return repr(v)


def default_of(file_defaults, path):
    """The value the default file sets for `path`, or None."""
    node = file_defaults
    for part in path.split("."):
        if not isinstance(node, dict) or part not in node:
            return None
        node = node[part]
    return None if isinstance(node, dict) else node


def md(s):
    return s.replace("|", "\\|")


def inputs(root):
    """Every file the tables are made from, as (name in the stamp, path)."""
    files = [("victi-config/src/schema/" + n, root / "victi-config/src/schema" / n) for n in SCHEMA_FILES]
    files += [("victi-config/defaults/" + f, root / "victi-config/defaults" / f) for f in FILES]
    files.append(("docs/manual/tools/settings-meta.toml", HERE / "settings-meta.toml"))
    return files


def stamp(files):
    """A hash of exactly these files' names and contents: the tables change
    only when it does, and it needs no git (a tree copied without .git, a
    source tarball)."""
    h = hashlib.sha256()
    for name, path in files:
        data = path.read_bytes()
        h.update(b"%s\0%d\0" % (name.encode(), len(data)))
        h.update(data)
    return h.hexdigest()[:16]


def table_title(table):
    if not table:
        return "top of the file"
    t = table
    if t.endswith("[]"):
        return "[[%s]]" % t[:-2]
    if t.endswith("[].position"):
        return "[[%s.position]]" % t[: -len("[].position")] + " (inline table)"
    return "[%s]" % t


def split_path(path):
    if "." not in path:
        return "", path
    # arrays of tables: bindings[].chord -> table bindings[], key chord
    table, key = path.rsplit(".", 1)
    return table, key


def block(file, entries, defaults):
    by_table = {}
    for (f, path), k in entries.items():
        if f != file:
            continue
        table, key = split_path(path)
        by_table.setdefault(table, []).append((key, path, k))
    lines = []
    # table order: as the keys appear in the metadata file
    order = []
    for (f, path), k in entries.items():
        if f == file:
            t = split_path(path)[0]
            if t not in order:
                order.append(t)
    for t in order:
        lines += ["#### %s" % ("`%s`" % table_title(t) if t else "Top of the file"), "",
                  "| Key | Type | Default | Allowed | Applies | What it does |", "|---|---|---|---|---|---|"]
        for key, path, k in by_table[t]:
            val = default_of(defaults, path)
            if val is not None:
                d = "`%s`" % literal(val)
            else:
                d = k.get("default", "")
                if d == "":
                    die("%s %s: not in the default file and no `default` in the metadata" % (file, path))
                if re.fullmatch(r'"[^"]*"|true|false|[0-9.]+', d):
                    d = "`%s`" % d
            lines.append("| `%s` | %s | %s | %s | %s | %s |" % (
                key, md(k["type"]), md(d), md(k["allowed"]), md(k["live"]), md(k["note"])))
        lines.append("")
    return "\n".join(lines)


def marks(file):
    return ("<!-- BEGIN GENERATED: settings %s -->" % file, "<!-- END GENERATED: settings %s -->" % file)


def render(root):
    schema = schema_keys(root)
    entries = meta(HERE / "settings-meta.toml")
    have = set(entries)
    problems = ["the schema has %s: %s but settings-meta.toml does not" % fp for fp in sorted(schema - have)]
    problems += ["settings-meta.toml has %s: %s but the schema does not" % fp for fp in sorted(have - schema)]
    if problems:
        die("\n  ".join(problems))
    out = {}
    sources = stamp(inputs(root))
    for f in FILES:
        defaults = tomllib.loads((root / "victi-config/defaults" / f).read_text())
        head = ("*Generated by `docs/manual/tools/gen-settings.py` from `victi-config/defaults/%s` and `src/schema/` "
                "(sources %s: a hash of every file the script reads). The default column is read from the default "
                "file; type, allowed values and \"applies\" were written by hand from the schema and the parts' code "
                "(`tools/settings-meta.toml`).*\n\n") % (f, sources)
        out[f] = head + block(f, entries, defaults)
    return out


def splice(text, file, body):
    b, e = marks(file)
    if b not in text or e not in text:
        die("markers for %s are not in the file" % file)
    return text[: text.index(b) + len(b)] + "\n\n" + body.rstrip("\n") + "\n\n" + text[text.index(e):]


def main():
    default_root = HERE.parents[3]
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--root", type=pathlib.Path, default=default_root)
    ap.add_argument("--write", type=pathlib.Path)
    ap.add_argument("--check", type=pathlib.Path)
    a = ap.parse_args()
    blocks = render(a.root)
    target = a.write or a.check
    if not target:
        for f in FILES:
            print("=== %s ===" % f)
            print(blocks[f])
        return
    text = target.read_text()
    new = text
    for f in FILES:
        new = splice(new, f, blocks[f])
    if a.write:
        target.write_text(new)
    elif new != text:
        print("%s: a generated settings block is out of date" % target, file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()
