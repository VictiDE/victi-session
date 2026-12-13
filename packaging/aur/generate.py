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

The look `vitreus` (victi-session's looks/vitreus/, built into the package victi-session)
has one source of truth, that folder. From it, into victi/PKGBUILD's header:

  _vitreus_commit   upstream.toml's commit, which the recipe's source= fetches
  _vitreus_version  look.toml's version
  _vitreus_recipe   the sha256 of the folder's files (but its README)

A folder that changed under the same version is refused: what is packaged changed, so
the look's revision must (look.toml: 2026.12.5-6 becomes 2026.12.5-7); --same-look
records it all the same, for a change that leaves the package as it was (a comment).
--check also holds the optdepends "for the Vitreus look" of package_victi-session to
look.toml's [shell.optional], by the table PROGRAM_PACKAGE below.

The Void template (../void/srcpkgs/victi/template) is made from victi/PKGBUILD and
../void/template.in by ../void/xbps.py (its head says what comes from where), and the
dependency table of ../void/README.md with it; --check compares both.

The Gentoo overlay (../gentoo/: an ebuild of every package, for git and for the tag
tarballs, and each metadata.xml) is made from victi/PKGBUILD by ../gentoo/gentoo.py (its
head says what comes from where), and the dependency table of ../gentoo/README.md with
it; --check compares them all, and an ebuild of another version than VERSION's is removed
(dev/set-version renames them). The CRATES lists inside the ebuilds are kept as they are:
`../gentoo/gentoo.py crates` writes them from the lock files.

Each recipe's .SRCINFO (what the AUR reads) follows its PKGBUILD. Where makepkg is
installed it is `makepkg --printsrcinfo`, written here and compared by --check. Without
makepkg nothing is written, and both forms compare what can be read without running the
PKGBUILD: pkgver, pkgrel, the arrays of the header written as one statement, the sources
added one at a time, and every package's pkgdesc, arch, license, depends, optdepends,
backup, install, provides and conflicts. A .SRCINFO that differs there fails; write it on
a machine with makepkg (generate.py, or `makepkg --printsrcinfo > .SRCINFO` in the folder).
Only the standard library is used (tomllib: Python 3.11).
"""
import hashlib
import os
import re
import shlex
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "void"))
import xbps  # noqa: E402  (packaging/void/xbps.py)
sys.path.insert(0, os.path.join(HERE, "..", "gentoo"))
import gentoo as gentoo_overlay  # noqa: E402  (packaging/gentoo/gentoo.py)
COMMON = "# ---- common to victi and victi-git"
MARKER = "# ---- generated from ../victi/PKGBUILD by ../generate.py: edit that file, not below ----"
META = ("pkgdesc", "arch", "license", "depends", "optdepends", "backup", "install",
        "replaces", "provides", "conflicts")
OURS = ("limen", "limen-protocols", "metator", "scaena", "victi-shell", "victi-greeter",
        "victi-portal", "victi-config", "victi-session", "victi-settings", "victi")
FUNC = re.compile(r"^package_([a-z0-9-]+)\(\) \{$")
LOOK_DIR = os.path.join(HERE, "..", "..", "looks", "vitreus")
# Arch's package of each program look.toml's [shell.optional] names.
PROGRAM_PACKAGE = {
    "iris": "iris-colors", "hyprsunset": "hyprsunset", "awww-daemon": "awww", "awww": "awww",
    "wl-paste": "wl-clipboard", "wl-copy": "wl-clipboard", "cliphist": "cliphist",
    "grim": "grim", "slurp": "slurp", "playerctl": "playerctl",
    "brightnessctl": "brightnessctl", "wpctl": "wireplumber", "socat": "socat",
    "python3": "python", "wf-recorder": "wf-recorder", "ffmpeg": "ffmpeg",
    "magick": "imagemagick", "cava": "cava", "tesseract": "tesseract", "yt-dlp": "yt-dlp",
    "udisksctl": "udisks2",
}
# Python modules the look's helpers in bin/ import (namcap names them on the package).
HELPER_PACKAGES = {"python-gobject", "python-numpy", "python-pillow"}
LOOK_NOTE = "for the Vitreus look: "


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


def look_recipe_digest(folder):
    """The sha256 of `sha256sum` of every file of the look's recipe but its README, by
    path: what victi/PKGBUILD's _look_recipe computes at build time."""
    names = []
    for base, _, files in os.walk(folder):
        for f in files:
            rel = "./" + os.path.relpath(os.path.join(base, f), folder).replace(os.sep, "/")
            if rel != "./README.md":
                names.append(rel)
    lines = b""
    for rel in sorted(names, key=lambda n: n.encode()):
        with open(os.path.join(folder, rel[2:]), "rb") as f:
            lines += ("%s  %s\n" % (hashlib.sha256(f.read()).hexdigest(), rel)).encode()
    return hashlib.sha256(lines).hexdigest()


def look_values(folder):
    """{line's name: value} of the three lines victi/PKGBUILD records of the look, and
    the packages its optional programs come in."""
    import tomllib
    with open(os.path.join(folder, "upstream.toml"), "rb") as f:
        upstream = tomllib.load(f)["upstream"]
    with open(os.path.join(folder, "look.toml"), "rb") as f:
        look = tomllib.load(f)
    values = {
        "_vitreus_commit": upstream["commit"],
        "_vitreus_version": look["look"]["version"],
        "_vitreus_recipe": look_recipe_digest(folder),
    }
    programs = sorted(look.get("shell", {}).get("optional", {}))
    return values, programs


def look_lines(source, values, same_look):
    """victi/PKGBUILD with the look's three lines as VALUES, and what is wrong with it as
    it is: [problems]. A recipe that changed under the same version is not rewritten."""
    problems = []
    old = {}
    for key in values:
        m = re.search(r"^%s=(\S*)$" % key, source, re.M)
        if not m:
            sys.exit("victi/PKGBUILD: no line %s=" % key)
        old[key] = m.group(1)
    if old == values:
        return source, problems
    same_version = old["_vitreus_version"] == values["_vitreus_version"]
    recorded = old["_vitreus_recipe"].strip("0") != ""
    if same_version and recorded and old["_vitreus_recipe"] != values["_vitreus_recipe"] \
            and not same_look:
        problems.append(
            "looks/vitreus changed and its version is still %s: what is packaged changed, so "
            "raise the revision in look.toml (the number after the hyphen), then generate.py; "
            "--same-look only if the package is the same" % values["_vitreus_version"])
        return source, problems
    for key, value in values.items():
        if old[key] != value:
            problems.append("victi/PKGBUILD: %s=%s, looks/vitreus says %s" % (key, old[key], value))
        source = re.sub(r"^%s=\S*$" % key, "%s=%s" % (key, value), source, flags=re.M)
    return source, problems


def look_optdepends(source, programs):
    """What is wrong between package_victi-session's optdepends for the look and the
    programs look.toml calls optional."""
    problems = []
    body = next(b for n, b, _, _ in functions(source)[1] if n == "victi-session")
    has = set(re.findall(r"'([^':]+): %s" % re.escape(LOOK_NOTE), "\n".join(body)))
    want = set(HELPER_PACKAGES)
    for p in programs:
        if p not in PROGRAM_PACKAGE:
            problems.append("look.toml [shell.optional] names %s: say its package in "
                            "generate.py's PROGRAM_PACKAGE" % p)
        else:
            want.add(PROGRAM_PACKAGE[p])
    for name in sorted(want - has):
        problems.append("victi/PKGBUILD: package_victi-session has no optdepends '%s: %s...' "
                        "(look.toml [shell.optional])" % (name, LOOK_NOTE))
    for name in sorted(has - want):
        problems.append("victi/PKGBUILD: package_victi-session's optdepends '%s: %s...' is of "
                        "no program look.toml calls optional (nor in HELPER_PACKAGES)"
                        % (name, LOOK_NOTE))
    return problems


HEADER_ARRAYS = ("arch", "license", "makedepends", "checkdepends", "options")


def shell_words(lines, values):
    """The words of a statement NAME=(...) or NAME=word, with $name and ${name} of
    VALUES put in."""
    text = "\n".join(lines).split("=", 1)[1].strip()
    if text.startswith("("):
        text = text[1:text.rindex(")")]
    words = shlex.split(text, comments=True)
    return [re.sub(r"\$\{?(\w+)\}?", lambda m: values.get(m.group(1), m.group(0)), w) for w in words]


def srcinfo_sections(text):
    """(the pkgbase section, {pkgname: section}) of a .SRCINFO, each {key: [values]}."""
    base, packages, now = {}, {}, None
    for line in text.split("\n"):
        if " = " not in line and not line.rstrip().endswith(" ="):
            continue
        key, _, value = line.strip().partition(" =")
        value = value.strip()
        if key == "pkgname":
            now = packages.setdefault(value, {})
        elif key != "pkgbase":
            (base if now is None else now).setdefault(key, []).append(value)
    return base, packages


def srcinfo_differences(source, srcinfo):
    """What a .SRCINFO says otherwise than its PKGBUILD, as far as the PKGBUILD can be
    read without running it: [problems]."""
    problems = []
    lines, funcs = functions(source)
    top = lines[:funcs[0][2]] if funcs else lines
    values = dict(re.findall(r"^(\w+)=([^\s()'\"$]+)$", "\n".join(top), re.M))
    base, packages = srcinfo_sections(srcinfo)

    def some(words):
        return ", ".join(w if len(w) < 48 else w[:45] + "..." for w in words[:3]) + (" and %d more" % (len(words) - 3) if len(words) > 3 else "")

    def differ(where, key, want, has):
        has = [v for v in has if v != ""]
        if want == has:
            return
        only = [w for w in want if w not in has], [h for h in has if h not in want]
        said = "; ".join("%s only: %s" % (which, some(words))
                         for which, words in zip(("the PKGBUILD", ".SRCINFO"), only) if words)
        problems.append("%s: %s differs (%s)" % (where, key, said or "the order"))

    for key in ("pkgver", "pkgrel"):
        differ("pkgbase", key, [values.get(key, "")], base.get(key, []))
    i = 0
    while i < len(top):
        m = re.match(r"^(%s)=\(" % "|".join(HEADER_ARRAYS), top[i])
        if m:
            j = statement_end(top, i)
            differ("pkgbase", m.group(1), shell_words(top[i:j], values), base.get(m.group(1), []))
            i = j
            continue
        m = re.match(r'^source\+=\("([^"]*)"\)$', top[i])
        if m:
            one = re.sub(r"\$\{?(\w+)\}?", lambda v: values.get(v.group(1), v.group(0)), m.group(1))
            if one not in base.get("source", []):
                problems.append("pkgbase: no source %s" % one)
        i += 1
    names = [n for n, *_ in funcs]
    if names != list(packages):
        problems.append("pkgname: %s, the PKGBUILD has %s" % (" ".join(packages), " ".join(names)))
    for name, body, _, _ in funcs:
        meta, _ = split_body(body)
        has = packages.get(name, {})
        for key in META:
            differ(name, key, shell_words(meta[key], values) if key in meta else [], has.get(key, []))
    return problems


def srcinfo(variant, check):
    """VARIANT's .SRCINFO held to its PKGBUILD (written, without --check, where makepkg
    can print it): [problems]."""
    folder = os.path.join(HERE, variant)
    path = os.path.join(folder, ".SRCINFO")
    old = open(path).read() if os.path.exists(path) else ""
    how = "generate.py on a machine with makepkg"
    if shutil.which("makepkg"):
        made = subprocess.run(["makepkg", "--printsrcinfo"], cwd=folder, capture_output=True, text=True)
        if made.returncode != 0:
            return ["%s: makepkg --printsrcinfo failed: %s" % (variant, made.stderr.strip())]
        if made.stdout == old:
            return []
        if not check:
            open(path, "w").write(made.stdout)
            print("wrote", path)
            return []
        return ["%s/.SRCINFO: not what makepkg --printsrcinfo prints (generate.py writes it)" % variant]
    return ["%s/.SRCINFO: %s (%s)" % (variant, p, how)
            for p in srcinfo_differences(open(os.path.join(folder, "PKGBUILD")).read(), old)]


def set_version():
    """dev/set-version as a module: its forms of VERSION."""
    import types
    path = os.path.join(HERE, "..", "..", "dev", "set-version")
    module = types.ModuleType("set_version")
    code = open(path).read().replace('if __name__ == "__main__":', "if False:")
    exec(compile(code, path, "exec"), module.__dict__)
    return module


def void(source, values, check):
    """The Void template and the README's dependency table, from victi/PKGBUILD: [problems]."""
    sv = set_version()
    version = open(os.path.join(HERE, "..", "..", "VERSION")).read().strip()
    _, funcs = functions(source)
    text, problems = xbps.render(source, funcs, split_body, version, sv.void_version(version),
                                 values, xbps.current_checksum())
    old = open(xbps.TEMPLATE).read() if os.path.exists(xbps.TEMPLATE) else ""
    if old != text:
        if check:
            problems.append("%s: not what generate.py makes from victi/PKGBUILD and template.in" % xbps.TEMPLATE)
        else:
            os.makedirs(os.path.dirname(xbps.TEMPLATE), exist_ok=True)
            open(xbps.TEMPLATE, "w").write(text)
            print("wrote", xbps.TEMPLATE)
    readme = open(xbps.README).read()
    new = xbps.readme_with_table(readme, xbps.table(source, funcs, split_body))
    if new is None:
        problems.append("%s: no dependency table markers" % xbps.README)
    elif new != readme:
        if check:
            problems.append("%s: the dependency table is not what generate.py makes" % xbps.README)
        else:
            open(xbps.README, "w").write(new)
            print("wrote", xbps.README)
    if re.search(r'^checksum="[^"]*\b0{64}\b', text, re.M):
        print("note: %s has no sums yet (packaging/aur/update-sums.sh --void)" % xbps.TEMPLATE, file=sys.stderr)
    return problems


def gentoo(source, values, check):
    """The Gentoo overlay's ebuilds, metadata and the README's dependency table, from
    victi/PKGBUILD: [problems]."""
    sv = set_version()
    version = open(os.path.join(HERE, "..", "..", "VERSION")).read().strip()
    g = gentoo_overlay
    _, funcs = functions(source)
    files, problems = g.render(source, funcs, split_body, xbps, sv.gentoo_version(version), version, values)
    if problems:
        return problems
    for rel, text in sorted(files.items()):
        path = os.path.join(g.HERE, rel)
        old = open(path).read() if os.path.exists(path) else ""
        if old != text:
            if check:
                problems.append("%s: not what generate.py makes from victi/PKGBUILD and gentoo.py" % path)
            else:
                os.makedirs(os.path.dirname(path), exist_ok=True)
                open(path, "w").write(text)
                print("wrote", path)
    for rel in g.generated_files():
        if rel not in files:
            path = os.path.join(g.HERE, rel)
            if check:
                problems.append("%s: an ebuild of no package or version generate.py makes" % path)
            else:
                os.remove(path)
                print("removed", path)
    readme = open(g.README).read() if os.path.exists(g.README) else ""
    new = g.readme_with_table(readme, g.table(source, funcs, split_body, xbps))
    if new is None:
        problems.append("%s: no dependency table markers" % g.README)
    elif new != readme:
        if check:
            problems.append("%s: the dependency table is not what generate.py makes" % g.README)
        else:
            open(g.README, "w").write(new)
            print("wrote", g.README)
    return problems


def names_in(path):
    text = open(path).read()
    m = re.search(r"^pkgname=\(([^)]*)\)", text, re.M)
    return m.group(1).split() if m else []


def main():
    check = "--check" in sys.argv[1:]
    src_path = os.path.join(HERE, "victi", "PKGBUILD")
    source = open(src_path).read()
    stale = []
    # The look's pin, version and recipe, from looks/vitreus into victi/PKGBUILD.
    values, programs = look_values(LOOK_DIR)
    new_source, problems = look_lines(source, values, "--same-look" in sys.argv[1:])
    if new_source != source and not check:
        open(src_path, "w").write(new_source)
        print("wrote", src_path)
        source, problems = new_source, [p for p in problems if "raise the revision" in p]
    stale += problems
    stale += look_optdepends(source, programs)
    # victi-git takes the pin from its checkout of victi-session: its header names the
    # repository, no commit.
    git_header = header(os.path.join(HERE, "victi-git", "PKGBUILD"))
    if not re.search(r'^source\+=\("Vitreus::git\+[^#"]*"\)$', git_header, re.M):
        stale.append("victi-git/PKGBUILD: its header needs the source Vitreus::git+URL (no commit)")
    names = [n for n, *_ in functions(source)[1]]
    wanted = {
        "victi-git": header(os.path.join(HERE, "victi-git", "PKGBUILD")) + "\n" + make_git(source),
        "victi-bin": header(os.path.join(HERE, "victi-bin", "PKGBUILD")) + "\n" + make_bin(source),
    }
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
    stale += void(source, values, check)
    stale += gentoo(source, values, check)
    # Last, with the three recipes as they now are: each one's .SRCINFO.
    for variant in ("victi", "victi-git", "victi-bin"):
        stale += srcinfo(variant, check)
    for s in stale:
        print(s, file=sys.stderr)
    return 1 if stale else 0


if __name__ == "__main__":
    sys.exit(main())
