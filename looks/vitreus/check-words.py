#!/usr/bin/env python3
"""Fails when a string of the built look names Hyprland or its tools.

    looks/vitreus/check-words.py TREE

As a VictiDE look, what Vitreus shows names VictiDE's things in VictiDE's
words: no label, title, help line, tooltip, search word, notification or
message says Hyprland, hyprctl, hypridle, hyprlock, hyprsunset, hyprpaper,
awww, "dispatch" or "keyword" about something that is VictiDE's. Every
string literal of the look's scenes (.plm) and logic (.luau) is read, in
double or single quotes, comments left out; one that has one of those words
fails the build unless check-words.allow names it (the file, and a piece of
the string), with why it may stay: a program's name in a command it runs,
a file it writes for another window manager, a fact about Vitreus.

Exit status 1 and a line for each string that is not allowed.
"""
import os
import re
import sys

WORDS = re.compile(r"hypr|awww|\bdispatch\b|\bkeyword\b", re.I)
STRING = re.compile(r'"(?:[^"\\\n]|\\.)*"|\'(?:[^\'\\\n]|\\.)*\'')
HERE = os.path.dirname(os.path.abspath(__file__))


def allowed():
    out = []
    with open(os.path.join(HERE, "check-words.allow"), encoding="utf-8") as f:
        for n, line in enumerate(f, 1):
            line = line.rstrip("\n")
            if not line.strip() or line.lstrip().startswith("#"):
                continue
            parts = line.split("\t")
            if len(parts) != 3 or not all(p.strip() for p in parts):
                sys.exit(f"check-words.allow:{n}: FILE<TAB>PIECE<TAB>WHY")
            out.append((parts[0], parts[1], [0]))
    return out


def code_of(line, ext):
    """The line without its comment (a comment marker inside a string is
    kept: the strings are found first)."""
    marker = "--" if ext == ".luau" else "//"
    pos = 0
    while True:
        i = line.find(marker, pos)
        if i < 0:
            return line
        # inside a string? count the quotes before it
        before = STRING.sub(lambda m: "x" * len(m.group(0)), line[:i])
        if before.count('"') % 2 == 0 and before.count("'") % 2 == 0:
            return line[:i]
        pos = i + len(marker)


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    tree = sys.argv[1]
    allow = allowed()
    bad = []
    for root, dirs, files in os.walk(tree):
        dirs[:] = sorted(d for d in dirs if d != ".git")
        for name in sorted(files):
            ext = os.path.splitext(name)[1]
            if ext not in (".plm", ".luau"):
                continue
            path = os.path.join(root, name)
            rel = os.path.relpath(path, tree)
            with open(path, encoding="utf-8", errors="replace") as f:
                in_block = False
                for n, line in enumerate(f, 1):
                    # Luau's block comments --[[ … ]]
                    if ext == ".luau":
                        if in_block:
                            if "]]" in line:
                                in_block = False
                                line = line.split("]]", 1)[1]
                            else:
                                continue
                        if "--[[" in line and "]]" not in line.split("--[[", 1)[1]:
                            in_block = True
                            line = line.split("--[[", 1)[0]
                    for m in STRING.finditer(code_of(line, ext)):
                        s = m.group(0)
                        if not WORDS.search(s):
                            continue
                        hit = [a for a in allow if a[0] == rel and a[1] in s]
                        if hit:
                            for a in hit:
                                a[2][0] += 1
                            continue
                        bad.append(f"{rel}:{n}: {s}")
    for line in bad:
        print(f"check-words: {line}")
    unused = [f"{a[0]}\t{a[1]}" for a in allow if a[2][0] == 0]
    for u in unused:
        print(f"check-words: allowed but not found (take it out of check-words.allow): {u}")
    if bad or unused:
        print(f"check-words: {len(bad)} string(s) name Hyprland or its tools; see looks/vitreus/check-words.py", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
