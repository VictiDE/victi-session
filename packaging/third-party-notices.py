#!/usr/bin/env python3
"""Third-party notices and a GPL-3.0 compatibility check for a Cargo crate.

    third-party-notices.py --crate DIR                 notices text on stdout
    third-party-notices.py --crate DIR --report        licence table and findings

DIR is a crate (or workspace member) whose dependencies are already fetched; the
crate list is `cargo metadata --frozen --filter-platform <host>` restricted to what
the program links (normal and build dependencies, no dev-dependencies). Crates that
live in a path (VictiDE's own parts) are left out when they carry the program's own
licence; a part under another licence that the program compiles in (scaena,
BSD-3-Clause, in metator, victi-lock, victi-greeter, victi-portal and victi-settings;
limen-protocols, MIT, in limen, metator and scaena) is listed with its licence text,
since BSD-3-Clause and MIT require their notice to travel with binaries. Crates
vendored under a `vendor/` folder (scaena's `[patch.crates-io]`: crates of crates.io
kept with a change) are third parties and are marked as vendored.
The notices carry, per crate, name, version, licence expression and, once per
distinct text, the licence files found in the crate's sources: the copyright
notices that MIT, BSD and Apache-2.0 require to travel with binaries.

Only the standard library is used.
"""
import argparse
import glob
import hashlib
import json
import os
import re
import subprocess
import sys

# SPDX identifiers that can be combined into a GPL-3.0-only program and distributed.
COMPATIBLE = {
    "MIT", "MIT-0", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "ISC", "Zlib", "0BSD",
    "Unlicense", "CC0-1.0", "BSL-1.0", "Unicode-3.0", "Unicode-DFS-2016", "MPL-2.0",
    "LGPL-2.1", "LGPL-2.1-only", "LGPL-2.1-or-later", "LGPL-3.0", "LGPL-3.0-only",
    "LGPL-3.0-or-later", "GPL-3.0", "GPL-3.0-only", "GPL-3.0-or-later",
    "GPL-2.0-or-later", "AGPL-3.0", "AGPL-3.0-only", "AGPL-3.0-or-later", "OFL-1.1",
    "BSD-3-Clause-Clear", "CDLA-Permissive-2.0", "NCSA", "Ubuntu-font-1.0", "bzip2-1.0.6",
    "LLVM-exception", "Apache-2.0 WITH LLVM-exception", "WTFPL", "Python-2.0", "Libpng",
}
# Known to clash with GPL-3.0 (or needing an explicit decision).
INCOMPATIBLE = {
    "GPL-2.0", "GPL-2.0-only", "Apache-1.0", "Apache-1.1", "OpenSSL", "CDDL-1.0", "CDDL-1.1",
    "EPL-1.0", "EPL-2.0", "SSPL-1.0", "BUSL-1.1", "Elastic-2.0", "CC-BY-NC-4.0", "JSON",
}
# Generic texts for a crate that ships no licence file: VictiDE's (packaging/licences/spdx/,
# the licences Arch's `licenses` package does not carry, MIT above all), then the system's.
SPDX_DIRS = [os.path.join(os.path.dirname(os.path.abspath(__file__)), "licences", "spdx"),
             "/usr/share/licenses/spdx"]
LICENCE_FILE = re.compile(r"^(LICEN[CS]E|COPYING|UNLICENSE|NOTICE|COPYRIGHT)([-_.].*)?$", re.I)


def cargo_metadata(crate):
    out = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--frozen",
         "--filter-platform", "x86_64-unknown-linux-gnu"],
        cwd=crate, check=True, capture_output=True, text=True).stdout
    return json.loads(out)


def linked_packages(meta):
    """The packages the root links: normal and build dependencies, transitively."""
    pkgs = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    root = meta["resolve"]["root"]
    if root is None:  # a virtual workspace: take every member
        start = list(meta["workspace_members"])
    else:
        start = [root]
    seen, todo = set(), list(start)
    while todo:
        pid = todo.pop()
        if pid in seen:
            continue
        seen.add(pid)
        for dep in nodes[pid]["deps"]:
            if any(k["kind"] in (None, "build") for k in dep["dep_kinds"]):
                todo.append(dep["pkg"])
    return [pkgs[i] for i in sorted(seen) if i not in start]


def tokens(expr):
    return re.findall(r"\(|\)|[^\s()]+", expr.replace("/", " OR "))


def evaluate(expr):
    """True, False or None (unknown identifier) for: can this be distributed under GPL-3.0?

    `A OR B`: either; `A AND B`: both; `A WITH E`: the exception only widens A."""
    toks = tokens(expr)
    pos = 0

    def ident():
        nonlocal pos
        t = toks[pos]; pos += 1
        if t == "(":
            v = alternatives()
            pos += 1  # ")"
            return v
        t = t.rstrip("+") if t.rstrip("+") in COMPATIBLE | INCOMPATIBLE else t
        if pos < len(toks) and toks[pos].upper() == "WITH":
            pos += 2
        if t in INCOMPATIBLE:
            return False
        return True if t in COMPATIBLE else None

    def conj():
        nonlocal pos
        vals = [ident()]
        while pos < len(toks) and toks[pos].upper() == "AND":
            pos += 1
            vals.append(ident())
        if False in vals:
            return False
        return None if None in vals else True

    def alternatives():
        nonlocal pos
        vals = [conj()]
        while pos < len(toks) and toks[pos].upper() == "OR":
            pos += 1
            vals.append(conj())
        if True in vals:
            return True
        return None if None in vals else False

    return alternatives()


def licence_files(pkg):
    d = os.path.dirname(pkg["manifest_path"])
    found = []
    for path in sorted(glob.glob(os.path.join(d, "*"))):
        if os.path.isfile(path) and LICENCE_FILE.match(os.path.basename(path)):
            found.append(path)
    if not found:
        for path in sorted(glob.glob(os.path.join(d, "*", "LICEN[CS]E*"))):
            if os.path.isfile(path):
                found.append(path)
    return d, found


def root_licence(meta):
    root = meta["resolve"]["root"]
    for p in meta["packages"]:
        if p["id"] == root:
            return p["license"]
    return None


def other_part(pkg, own):
    """A VictiDE part (a path crate, not vendored) under another licence than the program's."""
    return pkg["source"] is None and not vendored(pkg) and pkg["license"] != own


def generic_texts(expr):
    """[(id, path)] of the generic texts for the identifiers of a licence expression."""
    out = []
    for t in tokens(expr or ""):
        if t in ("(", ")") or t.upper() in ("AND", "OR", "WITH"):
            continue
        for d in SPDX_DIRS:
            path = os.path.join(d, t.rstrip("+") + ".txt")
            if os.path.isfile(path):
                out.append((t, path))
                break
    return out


def vendored(pkg):
    """A crate of crates.io kept in a vendor/ folder with a change (a [patch.crates-io] path)."""
    return pkg["source"] is None and f"{os.sep}vendor{os.sep}" in pkg["manifest_path"]


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--crate", required=True, help="crate directory (dependencies fetched)")
    ap.add_argument("--report", action="store_true", help="licence table and findings, no texts")
    a = ap.parse_args()

    meta = cargo_metadata(a.crate)
    own = root_licence(meta)
    pkgs = [p for p in linked_packages(meta) if p["source"] is not None or vendored(p) or other_part(p, own)]
    pkgs.sort(key=lambda p: (p["name"], p["version"]))

    if a.report:
        by = {}
        for p in pkgs:
            by.setdefault(p["license"] or "(none)", []).append(f'{p["name"]} {p["version"]}' + (" (vendored)" if vendored(p) else ""))
        print(f"{len(pkgs)} third-party crates")
        for expr, names in sorted(by.items(), key=lambda kv: -len(kv[1])):
            v = evaluate(expr) if expr != "(none)" else None
            mark = {True: "ok", False: "INCOMPATIBLE", None: "REVIEW"}[v]
            print(f"{len(names):5}  {mark:12}  {expr}")
            if v is not True:
                for n in names:
                    print(f"                      {n}")
        bare = [f'{p["name"]} {p["version"]}' for p in pkgs if not licence_files(p)[1]]
        if bare:
            print(f"{len(bare)} crates carry no licence file (the notice names their licence only):")
            for n in bare:
                print(f"                      {n}")
        return

    print("Third-party software in this program")
    print("=" * 36)
    print()
    print(f"{len(pkgs)} Rust crates are compiled into it. Their names, versions and licences, then")
    print("the licence texts and copyright notices found in their sources.")
    print()
    texts = {}  # sha -> (text, [crate names])
    for p in pkgs:
        mark = " (vendored with changes, see its folder's README)" if vendored(p) else ""
        if other_part(p, own):
            mark = " (a part of VictiDE under its own licence)"
        print(f'{p["name"]} {p["version"]}: {p["license"] or "see its files"}{mark}')
        d, files = licence_files(p)
        for f in files:
            text = open(f, errors="replace").read().strip()
            h = hashlib.sha256(text.encode()).hexdigest()
            texts.setdefault(h, (text, []))[1].append(f'{p["name"]} {p["version"]}')
        if not files:
            # The crate as published carries no licence file: the generic text of each licence
            # it names (no copyright line of its own to reproduce).
            for ident, path in generic_texts(p["license"]):
                text = "(The crates below ship no licence file; the text of %s follows.)\n\n%s" % (
                    ident, open(path, errors="replace").read().strip())
                h = hashlib.sha256(text.encode()).hexdigest()
                texts.setdefault(h, (text, []))[1].append(f'{p["name"]} {p["version"]}')
            print(f"    (no licence file in {p['name']} {p['version']}; licence field: {p['license']})", file=sys.stderr)
    print()
    for text, names in sorted(texts.values(), key=lambda t: t[1][0]):
        print("-" * 78)
        print("Applies to: " + ", ".join(names))
        print()
        print(text)
        print()


if __name__ == "__main__":
    main()
