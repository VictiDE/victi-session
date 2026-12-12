#!/bin/bash
# Compare the Void packages' files with what the Arch recipe makes of the same build.
#
#   compare-arch.sh WRKSRC BINPKGS
#
# WRKSRC is xbps-src's build directory of the template (masterdir/builddir/victi-VERSION,
# kept with `./xbps-src -C pkg victi`): the nine trees, the staging tree `stage/`, the
# notices and REVISIONS. The Arch recipe's package functions (packaging/aur/victi/PKGBUILD,
# from the victi-session tree in WRKSRC) are run on that same staging tree into a
# temporary directory, so the two sides differ only by what the recipes do. BINPKGS holds
# the .xbps files (hostdir/binpkgs). For each package: the files only one side has, and
# a summary. Expected differences (packaging/void/README.md): the systemd units and the
# sysusers and tmpfiles files (not on Void), the link /usr/share/doc/victide (Arch's
# history), Void's README.voidlinux files. Needs bash, GNU tar with zstd; no root.
set -euo pipefail
wrksrc=$(cd "$1" && pwd)
binpkgs=$(cd "$2" && pwd)
recipe=$wrksrc/victi-session/packaging/aur/victi/PKGBUILD
[ -d "$wrksrc/stage" ] || { echo "$wrksrc has no stage/ (keep the build: xbps-src -C)" >&2; exit 1; }
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

names=$(bash -c 'source "$1" >/dev/null 2>&1; echo "${pkgname[@]}"' _ "$recipe")
for n in $names; do
    mkdir -p "$work/arch/$n"
    (
        # The recipe's package functions read these.
        # shellcheck disable=SC2034
        srcdir=$wrksrc pkgdir=$work/arch/$n pkgname=$n
        # shellcheck disable=SC1090
        source "$recipe" >/dev/null
        # shellcheck disable=SC2034
        pkgname=$n
        cd "$wrksrc"
        "package_$n" >/dev/null
    ) || { echo "$n: the Arch package function failed" >&2; exit 1; }
    (cd "$work/arch/$n" && find . \( -type f -o -type l \) | sed 's|^\./||' | LC_ALL=C sort) > "$work/$n.arch"
    xbps=$(ls "$binpkgs/$n"-[0-9]*.xbps 2>/dev/null | head -n 1 || true)
    if [ -z "$xbps" ]; then
        echo "== $n: no .xbps in $binpkgs"
        continue
    fi
    tar --zstd -tf "$xbps" | sed 's|^\./||' | grep -v -e '/$' -e '^props\.plist$' -e '^files\.plist$' \
        -e '^INSTALL$' -e '^INSTALL\.msg$' -e '^REMOVE$' -e '^REMOVE\.msg$' | LC_ALL=C sort > "$work/$n.void"
    only_arch=$(comm -23 "$work/$n.arch" "$work/$n.void")
    only_void=$(comm -13 "$work/$n.arch" "$work/$n.void")
    printf '== %s: Arch %d files, Void %d (%s, %s)\n' "$n" "$(wc -l < "$work/$n.arch")" \
        "$(wc -l < "$work/$n.void")" "$(basename "$xbps")" "$(du -h "$xbps" | cut -f1)"
    [ -z "$only_arch" ] || printf '%s\n' "$only_arch" | sed 's|^|   only Arch: /|'
    [ -z "$only_void" ] || printf '%s\n' "$only_void" | sed 's|^|   only Void: /|'
done
