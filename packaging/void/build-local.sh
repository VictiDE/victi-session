#!/bin/sh
# Build the Void packages from the repositories on this machine, with the template.
#
#   build-local.sh kit DIR [--layout side|repos] [--ref REF] [--vitreus FILE]
#   build-local.sh install DIR VOID_PACKAGES
#
# srcpkgs/victi/template takes the nine tag tarballs GitHub makes and Vitreus at its
# pinned commit. `kit` makes them here instead, `git archive REF` of each local repository
# (REF default HEAD; layout side: the checkouts next to victi-session, repos: the
# submodules, victi-settings from next to it), under the names the template expects, with
# packaging/aur/update-sums.sh, and writes into DIR:
#
#   DIR/srcpkgs/                    a copy of srcpkgs/ (the template with those sums,
#                                   files/, the messages, the subpackages' links)
#   DIR/sources/victi-VERSION/      the ten tarballs, where xbps-src looks before it
#                                   downloads (hostdir/sources/PKGNAME-VERSION/)
#
# Only committed state goes in, and nothing is tagged or changed in the tree. Vitreus's
# tarball is downloaded from GitHub (or --vitreus FILE). A kit is made where the
# repositories are (any system with git and Python) and built where xbps-src runs:
#
#   install   copies DIR's srcpkgs/ and sources/ into a void-packages checkout (its
#             srcpkgs/ and hostdir/sources/); then, there: ./xbps-src pkg victi
#             (-Q runs the tests too). The packages are in hostdir/binpkgs/.
#
# Not on Void: rootfs.sh makes a Void root file system in a directory and enters it
# without root, where xbps-src runs as on Void (README.md, "Building").
set -eu
here=$(cd "$(dirname "$0")" && pwd)
top=$(cd "$here/../.." && pwd)
die() { echo "build-local.sh: $*" >&2; exit 1; }

kit() {
    out=$1; shift
    layout=side ref=HEAD vitreus=
    while [ $# -gt 0 ]; do
        case "$1" in
            --layout) layout=$2; shift 2 ;;
            --ref) ref=$2; shift 2 ;;
            --vitreus) vitreus=$2; shift 2 ;;
            *) die "kit: unknown argument $1" ;;
        esac
    done
    case "$layout" in
        side) side=$(dirname "$top") ;;
        repos) side=$top/repos ;;
        *) die "layout: side or repos" ;;
    esac
    git -C "$top" diff --quiet HEAD -- . 2>/dev/null ||
        echo "note: victi-session has uncommitted changes; the kit gets the committed state" >&2
    [ ! -e "$out" ] || die "$out exists already"
    version=$(sed -n 's/^version=//p' "$here/srcpkgs/victi/template")
    mkdir -p "$out/sources/victi-$version" "$out/recipe"
    cp -R "$here/srcpkgs" "$out/srcpkgs"
    # update-sums.sh writes a PKGBUILD's sums too: a copy of it, thrown away.
    cp "$top/packaging/aur/victi/PKGBUILD" "$out/recipe/"
    set -- --side "$side" --ref "$ref" --tarballs "$out/sources/victi-$version" \
        --into "$out/recipe" --void "$out"
    [ -n "$vitreus" ] && set -- "$@" --vitreus "$vitreus"
    bash "$top/packaging/aur/update-sums.sh" "$@"
    rm -rf "$out/recipe"
    echo "kit in $out: build-local.sh install $out VOID_PACKAGES, then ./xbps-src pkg victi there"
}

install_kit() {
    kit=$1 vp=$2
    [ -f "$kit/srcpkgs/victi/template" ] || die "$kit is no kit (build-local.sh kit DIR)"
    [ -x "$vp/xbps-src" ] || die "$vp is no void-packages checkout"
    for d in "$kit"/srcpkgs/*; do
        rm -rf "${vp:?}/srcpkgs/$(basename "$d")"
        cp -R "$d" "$vp/srcpkgs/"
    done
    mkdir -p "$vp/hostdir/sources"
    cp -R "$kit"/sources/* "$vp/hostdir/sources/"
    echo "installed into $vp: cd $vp && ./xbps-src pkg victi"
}

case "${1:-}" in
    kit) [ $# -ge 2 ] || die "kit DIR"; shift; kit "$@" ;;
    install) [ $# -eq 3 ] || die "install DIR VOID_PACKAGES"; install_kit "$2" "$3" ;;
    *) sed -n '2,29p' "$0"; exit 2 ;;
esac
