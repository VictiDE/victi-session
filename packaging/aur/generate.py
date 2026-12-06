#!/usr/bin/env python3
"""victi-git/PKGBUILD and victi-bin/PKGBUILD from victi/PKGBUILD.

    generate.py            rewrite the generated part of both
    generate.py --check    exit 1 if either is not what victi/PKGBUILD makes

The AUR wants each recipe to stand alone, so the three are three files; this keeps
them one recipe. victi/PKGBUILD is the one to edit. Each of the other two has a
header of its own (sources, sums, pkgver(), how a package is unpacked), kept as it
is, up to the line MARKER; everything after it is written here:

  victi-git  the part of victi/PKGBUILD below its line "---- common to victi and
             victi-git" (helpers, prepare, build, check, the package functions),
             each package NAME renamed NAME-git, providing NAME and conflicting
             with it; a dependency on another VictiDE package NAME=$pkgver
             becomes NAME-git (all are built from one pkgbase, together).
  victi-bin  the package functions' metadata (pkgdesc, arch, license, depends,
             optdepends, backup, install, provides, conflicts), each package NAME
             renamed NAME-bin the same way, with NAME-bin=$pkgver for the VictiDE
             dependencies; the body only unpacks NAME's prebuilt package
             (_unpack_pkg, in the header).

The install scriptlet (victi-greeter.install) is copied beside both.
Only the standard library is used.
"""
import os
import re
import shutil
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
COMMON = "# ---- common to victi and victi-git"
MARKER = "# ---- generated from ../victi/PKGBUILD by ../generate.py: edit that file, not below ----"
META = ("pkgdesc", "arch", "license", "depends", "optdepends", "backup", "install",
        "replaces", "provides", "conflicts")
OURS = ("limen", "limen-protocols", "metator", "scaena", "victi-shell", "victi-greeter",
        "victi-portal", "victi-config", "victi-session", "victi-settings", "victi")
FUNC = re.compile(r"^package_([a-z0-9-]+)\(\) \{$")


def statement_end(lines, i):
    """Index after the shell statement that starts at lines[i] (parentheses balanced
    outside quotes)."""
    depth = 0
    while True:
        quote = None
        for ch in lines[i]:
            if quote:
                if ch == quote:
                    quote = None
            elif ch in "'\"":
                quote = ch
            elif ch == "(":
                depth += 1
            elif ch == ")":
                depth -= 1
        i += 1
        if depth <= 0:
            return i


def functions(text):
    """[(name, [lines of the body], start, end)] of every package function."""
    lines = text.split("\n")
    out = []
    i = 0
    while i < len(lines):
        m = FUNC.match(lines[i])
        if m:
            j = i + 1
            while lines[j] != "}":
                j += 1
            out.append((m.group(1), lines[i + 1:j], i, j + 1))
            i = j
        i += 1
    return lines, out


def split_body(body):
    """(metadata statements as {key: [lines]} in order, the other lines)."""
    meta, rest = {}, []
    i = 0
    while i < len(body):
        m = re.match(r"^    (%s)=" % "|".join(META), body[i])
        if m:
            j = statement_end(body, i)
            meta[m.group(1)] = body[i:j]
            i = j
        else:
            rest.append(body[i])
            i += 1
    return meta, rest


def rename_deps(lines, suffix, versioned):
    """NAME=$pkgver of our packages: NAME-SUFFIX (=$pkgver if versioned); optdepends 'NAME: '."""
    out = []
    for line in lines:
        def dep(m):
            name = m.group(1)
            if name not in OURS:
                return m.group(0)
            return '"%s%s=$pkgver"' % (name, suffix) if versioned else name + suffix
        line = re.sub(r'"([a-z0-9-]+)=\$pkgver"', dep, line)
        line = re.sub(r"'(%s): " % "|".join(re.escape(n) for n in OURS),
                      lambda m: "'%s%s: " % (m.group(1), suffix), line)
        out.append(line)
    return out


def variant_meta(name, meta, suffix, versioned):
    """The metadata statements of NAME's package in a variant: renamed dependencies, and
    the variant provides NAME (and what NAME provides) and conflicts with NAME (and what
    NAME conflicts with); no replaces (a variant replaces nothing)."""
    provides = ['"%s=$pkgver"' % name]
    conflicts = [name]
    for key, into in (("provides", provides), ("conflicts", conflicts)):
        if key in meta:
            inner = " ".join(meta[key]).split("=(", 1)[1].rsplit(")", 1)[0]
            into += inner.split()
    out = []
    for key, lines in meta.items():
        if key in ("provides", "conflicts", "replaces"):
            continue
        out += rename_deps(lines, suffix, versioned) if key in ("depends", "optdepends") else lines
    out.append("    provides=(%s)" % " ".join(provides))
    out.append("    conflicts=(%s)" % " ".join(conflicts))
    return out


def header(path):
    text = open(path).read()
    if MARKER not in text:
        sys.exit("%s: no line %r" % (path, MARKER))
    return text.split(MARKER, 1)[0] + MARKER + "\n"


def make_git(source):
    common = source[source.index(COMMON):]
    common = common.split("\n", 1)[1].lstrip("\n")
    lines, funcs = functions(common)
    for name, body, start, end in reversed(funcs):
        meta, rest = split_body(body)
        new = ["package_%s-git() {" % name] + variant_meta(name, meta, "-git", False) + rest + ["}"]
        lines[start:end] = new
    return "\n".join(lines)


def make_bin(source):
    _, funcs = functions(source)
    out = []
    for name, body, _, _ in funcs:
        meta, _ = split_body(body)
        out.append("package_%s-bin() {" % name)
        out += variant_meta(name, meta, "-bin", True)
        out.append("    _unpack_pkg %s" % name)
        out.append("}")
        out.append("")
    return "\n".join(out)


def names_in(path):
    text = open(path).read()
    m = re.search(r"^pkgname=\(([^)]*)\)", text, re.M)
    return m.group(1).split() if m else []


def main():
    check = "--check" in sys.argv[1:]
    src_path = os.path.join(HERE, "victi", "PKGBUILD")
    source = open(src_path).read()
    names = [n for n, *_ in functions(source)[1]]
    wanted = {
        "victi-git": header(os.path.join(HERE, "victi-git", "PKGBUILD")) + "\n" + make_git(source),
        "victi-bin": header(os.path.join(HERE, "victi-bin", "PKGBUILD")) + "\n" + make_bin(source),
    }
    stale = []
    for variant, text in wanted.items():
        path = os.path.join(HERE, variant, "PKGBUILD")
        suffix = variant[len("victi"):]
        listed = names_in(path)
        if listed != [n + suffix for n in names]:
            # pkgname is the header's (the -bin one is built from it); it must follow.
            stale.append("%s: pkgname=(%s) should be (%s)" % (path, " ".join(listed),
                                                               " ".join(n + suffix for n in names)))
        if open(path).read() != text:
            if check:
                stale.append("%s: not what generate.py makes from victi/PKGBUILD" % path)
            else:
                open(path, "w").write(text)
                print("wrote", path)
        install = os.path.join(HERE, "victi", "victi-greeter.install")
        dest = os.path.join(HERE, variant, "victi-greeter.install")
        if not os.path.exists(dest) or open(dest).read() != open(install).read():
            if check:
                stale.append("%s: differs from victi's" % dest)
            else:
                shutil.copyfile(install, dest)
    for s in stale:
        print(s, file=sys.stderr)
    return 1 if stale else 0


if __name__ == "__main__":
    sys.exit(main())
