#!/usr/bin/env python3
"""Hold the Void dependency map (xbps.py) to Void's repository index.

    repo-check.py [--arch x86_64|x86_64-musl] [--mirror URL] [--index FILE]

Downloads ARCH-repodata of the main repository (and of nonfree, for what is only
there) from the mirror, or reads FILE, and says for every Void package the template
names (RUN, BUILD, CHECK in xbps.py) whether the index has it and at which version, and
for every Arch name marked MISSING whether Void still has nothing by that name. Exit 1
if a named package is not in the index. Needs the network (or --index), Python 3 and
`zstd` (the index is a zstd-compressed tar of plists); only the standard library.
"""
import argparse
import io
import os
import plistlib
import subprocess
import sys
import tarfile
import tempfile
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import xbps  # noqa: E402


def index(data):
    raw = subprocess.run(["zstd", "-dc"], input=data, capture_output=True, check=True).stdout
    with tarfile.open(fileobj=io.BytesIO(raw)) as t:
        return plistlib.load(t.extractfile("index.plist"))


def fetch(url):
    with urllib.request.urlopen(url, timeout=60) as r:
        return r.read()


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--arch", default="x86_64")
    p.add_argument("--mirror", default="https://repo-default.voidlinux.org")
    p.add_argument("--index", help="a downloaded ARCH-repodata instead of the mirror's")
    a = p.parse_args()
    base = a.mirror + "/current" + ("/musl" if a.arch.endswith("-musl") else "")
    if a.index:
        repos = {"main": index(open(a.index, "rb").read())}
    else:
        repos = {"main": index(fetch("%s/%s-repodata" % (base, a.arch)))}
        try:
            repos["nonfree"] = index(fetch("%s/nonfree/%s-repodata" % (base, a.arch)))
        except Exception as e:  # nonfree is optional here
            print("note: no nonfree index (%s)" % e, file=sys.stderr)
    named = {}
    for arch_name, (void, _) in xbps.RUN.items():
        for v in void:
            named.setdefault(v, []).append("run " + arch_name)
    for arch_name, (_, void, _) in xbps.BUILD.items():
        for v in void:
            named.setdefault(v, []).append("build " + arch_name)
    for h in xbps.HOST_EXTRA:
        named.setdefault(h, []).append("build (base-devel)")
    for c in xbps.CHECK_EXTRA:
        named.setdefault(c, []).append("check (the build host's on Arch)")
    for t in xbps.TARGET_EXTRA:
        named.setdefault(t, []).append("build (bundled on Arch)")
    for arch_name, (void, _) in xbps.CHECK.items():
        for v in void:
            named.setdefault(v, []).append("check " + arch_name)
    bad = 0
    print("Void %s, %s" % (a.arch, base))
    for name in sorted(named, key=str.lower):
        where = [(r, i[name]["pkgver"]) for r, i in repos.items() if name in i]
        if where:
            print("  ok       %-26s %s%s" % (name, where[0][1], "" if where[0][0] == "main" else " (%s)" % where[0][0]))
        else:
            print("  MISSING  %-26s (for %s)" % (name, ", ".join(named[name])))
            bad = 1
    for arch_name, (void, note) in sorted(xbps.RUN.items()):
        if not void and note.startswith("MISSING"):
            there = [n for i in repos.values() for n in i if n == arch_name]
            print("  %-8s %-26s %s" % ("absent" if not there else "PRESENT", arch_name,
                                        "as the map says" if not there else "now in Void: update xbps.py"))
            bad |= bool(there)
    return bad


if __name__ == "__main__":
    sys.exit(main())
