#!/usr/bin/env python3
"""Checks the examples of the manual.

1. Every ```toml block whose fence names a settings file (```toml limen.toml)
   is written to a temporary directory under that name and run through
   `victi-config check`.
2. Every command in a code block that starts with one of the project's
   programs is checked against that program's usage text, read from its
   source:
     limen            options against USAGE in limen/src/main.rs
     victi-session    options against USAGE in launcher/src/config.rs
     victi-lock       options against HELP in victi-shell/lock/src/main.rs
     victi-shell      `msg` orders against HELP in victi-shell/supervisor/src/main.rs
     metator          `msg` requests and action names against metator's source
     victi-config     subcommands (check, defaults NAME)
     try.sh, just try options against the header of dev/try.sh
   A command that uses an option or an order the usage text does not have fails.

Usage: check-examples.py [--root DIR] [--victi-config PATH] [FILE.md ...]
Default files: every *.md of docs/manual. Default victi-config: $VICTI_CONFIG,
else `victi-config` on PATH, else victi-config/target/{release,debug}/victi-config
under the root.
"""
import argparse
import os
import pathlib
import re
import shlex
import shutil
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parents[2]  # the victi-session checkout this script is in
FENCE = re.compile(r"^```(\S*)[ \t]*(\S*)[ \t]*\n(.*?)^```[ \t]*$", re.S | re.M)
SETTINGS = {"victi.toml", "metator.toml", "limen.toml", "shell.toml"}

errors = []


def fail(where, msg):
    errors.append("%s: %s" % (where, msg))


def source_text(root, rel, start, end=None):
    text = (root / rel).read_text()
    i = text.index(start)
    j = text.index(end, i) if end else len(text)
    return text[i:j]


def flags_of(text):
    return set(re.findall(r"(?<![\w-])(--[a-z][a-z0-9-]*)", text))


def find_victi_config(root, given):
    cands = [given, os.environ.get("VICTI_CONFIG"), shutil.which("victi-config"),
             root / "victi-config/target/release/victi-config",
             root / "victi-config/target/debug/victi-config"]
    for c in cands:
        if c and pathlib.Path(c).exists():
            return str(c)
    sys.exit("check-examples: no victi-config binary; build it (cargo build in victi-config) or pass --victi-config")


def check_toml(binary, where, name, body):
    with tempfile.TemporaryDirectory() as d:
        path = pathlib.Path(d) / name
        path.write_text(body)
        r = subprocess.run([binary, "check", str(path)], capture_output=True, text=True)
        if r.returncode != 0:
            fail(where, "%s does not pass victi-config check: %s" % (name, (r.stderr or r.stdout).strip()))


class Usage:
    def __init__(self, root):
        self.limen = flags_of(source_text(root, "limen/src/main.rs", "const USAGE", "/// What the command line asks for"))
        self.session = flags_of(source_text(REPO.parent, REPO.name + "/launcher/src/config.rs", "pub const USAGE", "#[derive"))
        self.lock = flags_of(source_text(root, "victi-shell/lock/src/main.rs", "const HELP", "#[derive"))
        self.try_sh = flags_of(source_text(REPO.parent, REPO.name + "/dev/try.sh", "# try.sh", "set -eu"))
        self.shell_help = source_text(root, "victi-shell/supervisor/src/main.rs", "victi-shell msg COMPONENT", "#[derive")
        actions = (root / "metator/src/bindings/actions.rs").read_text()
        simple = re.findall(r'\(\s*"([a-z-]+)",\s*Action::', actions)
        # The ones with an argument besides the four below (ARGUMENT_ACTIONS).
        arguments = []
        if "pub const ARGUMENT_ACTIONS" in actions:
            start = actions.index("pub const ARGUMENT_ACTIONS")
            arguments = re.findall(r'"([a-z-]+)"', actions[start:actions.index("];", start)])
        # The names only the socket has are in ipc/mod.rs (`switch-layout`, `focus-output`).
        self.actions = set(simple) | set(arguments) | {"focus-workspace", "spawn", "set-layout", "set-mode", "focus-output", "switch-layout"}
        self.metator_flags = flags_of((root / "metator/src/main.rs").read_text().split("struct Args")[0])


def check_command(usage, where, words):
    prog = words[0]
    rest = words[1:]
    if prog == "limen":
        if rest[:1] == ["debug"]:
            return
        for f in flags_of(" ".join(rest)):
            if f not in usage.limen:
                fail(where, "limen has no option %s" % f)
    elif prog == "victi-session":
        for f in flags_of(" ".join(rest)):
            # after --limen-arg the next word is limen's own flag
            if f not in usage.session and f not in usage.limen:
                fail(where, "victi-session has no option %s" % f)
        for i, w in enumerate(rest):
            if w == "--limen-arg" and i + 1 < len(rest) and rest[i + 1].startswith("--"):
                if rest[i + 1] not in usage.limen:
                    fail(where, "limen has no option %s (after --limen-arg)" % rest[i + 1])
    elif prog == "victi-lock":
        for f in flags_of(" ".join(rest)):
            if f not in usage.lock:
                fail(where, "victi-lock has no option %s" % f)
    elif prog == "victi-config":
        if not rest or rest[0] not in ("check", "defaults"):
            fail(where, "victi-config has no subcommand %r" % (rest[:1],))
        elif rest[0] == "defaults" and (len(rest) != 2 or rest[1] not in ("victi", "metator", "limen", "shell")):
            fail(where, "victi-config defaults needs victi, metator, limen or shell")
    elif prog == "victi-shell":
        if rest[:1] == ["msg"]:
            order = " ".join(rest[1:])
            ok = False
            for line in usage.shell_help.splitlines():
                line = line.strip()
                m = re.match(r"([a-z]+(?: [a-z]+)?(?: \[?[a-z|]+\]?)?)\s{2,}", line)
                if not m:
                    continue
                pattern = m.group(1)
                head = pattern.split(" ")[0]
                if head.isupper():
                    continue
                if rest[1:2] == [head] or (head == "status" and rest[1:2] == ["status"]):
                    ok = True
            if not ok and rest[2:3]:
                ok = True  # NAME EVENT [NUMBER] to a component
            if not ok:
                fail(where, "victi-shell msg %s is not in its usage text" % order)
        else:
            for f in flags_of(" ".join(rest)):
                if f not in ("--scenes", "--scaena", "--config-dir", "--version", "--help"):
                    fail(where, "victi-shell has no option %s" % f)
    elif prog == "metator":
        if rest[:1] == ["msg"]:
            args = [w for w in rest[1:]]
            if args[:1] == ["--socket"]:
                args = args[2:]
            if not args or args[0] not in ("state", "subscribe", "version", "action", "script", "corners", "corner", "window-effect", "--help"):
                fail(where, "metator msg has no request %r" % (args[:1],))
            elif args[0] == "action" and (len(args) < 2 or (args[1] not in usage.actions and not args[1].isupper())):
                fail(where, "metator has no action %r" % (args[1:2],))
        else:
            for f in flags_of(" ".join(rest)):
                if f not in usage.metator_flags:
                    fail(where, "metator has no option %s" % f)
    elif prog in ("try.sh",) or (prog == "sh" and rest[:1] == ["dev/try.sh"]) or (prog == "just" and rest[:1] == ["try"]):
        for f in flags_of(" ".join(rest)):
            if f not in usage.try_sh and f not in usage.session:
                fail(where, "try.sh has no option %s" % f)
    elif prog == "just":
        recipes = {"build", "test", "clippy", "fmt-check", "check", "check-scenes", "build-test-lock", "scenario",
                   "try", "stage-try", "install", "uninstall", "run-headless", "look-vitreus", "package-arch"}
        r = [w for w in rest if not w.startswith("layout=") and not w.startswith("parts=")]
        if not r or r[0] not in recipes:
            fail(where, "just has no recipe %r" % (r[:1],))


PROGRAMS = {"limen", "victi-session", "victi-lock", "victi-config", "victi-shell", "metator", "just", "try.sh", "sh"}


def commands(body):
    """Yield word lists for the commands of a shell code block."""
    lines = body.splitlines()
    skip = None
    for line in lines:
        if skip:
            if line.strip() == skip:
                skip = None
            continue
        m = re.search(r"<<'?(\w+)'?", line)
        for seg in re.split(r"\s*(?:\|\||&&|\||;)\s*", line.strip()):
            seg = re.sub(r"\s*\d*>>?\s*\S+", "", seg)  # redirections
            seg = re.sub(r"\s*<<.*$", "", seg)
            seg = re.sub(r"\s+#.*$", "", seg)
            seg = re.sub(r"^\w+=\S+\s+", "", seg)       # VAR=value prefix
            seg = re.sub(r"^\w+=\S+\s+", "", seg)
            seg = re.sub(r"^DESTDIR=\S+\s+", "", seg)
            if not seg or seg.startswith("#"):
                continue
            try:
                words = shlex.split(seg)
            except ValueError:
                continue
            if words and (words[0] in PROGRAMS or words[0].endswith("/try.sh") or words[0].endswith("/limen")
                          or words[0].endswith("/victi-session")):
                words[0] = os.path.basename(words[0])
                yield words
        if m:
            skip = m.group(1)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--root", type=pathlib.Path, default=HERE.parents[3])
    ap.add_argument("--victi-config")
    ap.add_argument("files", nargs="*", type=pathlib.Path)
    a = ap.parse_args()
    files = a.files or sorted(HERE.parent.glob("*.md"))
    binary = find_victi_config(a.root, a.victi_config)
    usage = Usage(a.root)
    n_toml = n_cmd = 0
    for f in files:
        text = f.read_text()
        for m in FENCE.finditer(text):
            lang, name, body = m.group(1), m.group(2), m.group(3)
            line = text[: m.start()].count("\n") + 1
            where = "%s:%d" % (f.name, line)
            if lang == "toml" and name in SETTINGS:
                check_toml(binary, where, name, body)
                n_toml += 1
            elif lang in ("", "sh", "console", "bash"):
                for words in commands(body):
                    check_command(usage, where, words)
                    n_cmd += 1
            elif lang == "toml" and name:
                fail(where, "the fence names %r, which is not a settings file" % name)
    print("checked %d TOML examples and %d commands" % (n_toml, n_cmd))
    for e in errors:
        print("FAIL " + e, file=sys.stderr)
    sys.exit(1 if errors else 0)


if __name__ == "__main__":
    main()
