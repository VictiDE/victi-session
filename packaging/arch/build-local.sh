#!/bin/sh
# Build the Arch packages of the working set from the repositories on this machine.
#
#   build-local.sh [--layout side|repos] [--workdir DIR] [MAKEPKG ARGS...]
#
# The PKGBUILD takes its sources from git. Here the git repositories are the ones
# next to victi-session (layout side, the default) or its submodules (layout repos):
# they are cloned bare into DIR/mirrors, and makepkg runs against those through
# VICTIDE_GIT_BASE, at the revisions PKGBUILD pins (the working set), with
# victi-session itself at its current commit. Packages end up in DIR (default
# packaging/arch/build). Further arguments go to makepkg (-s, --nodeps, --nocheck, ...).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
top=$(git -C "$here" rev-parse --show-toplevel)
layout=side
workdir=$here/build
while [ $# -gt 0 ]; do
    case "$1" in
        --layout) layout=$2; shift 2 ;;
        --workdir) workdir=$2; shift 2 ;;
        *) break ;;
    esac
done
case "$layout" in
    side) root=$(dirname "$top") ;;
    repos) root=$top/repos ;;
    *) echo "layout: side or repos" >&2; exit 2 ;;
esac
git -C "$top" diff --quiet HEAD -- . 2>/dev/null || echo "note: victi-session has uncommitted changes; the packages get the committed state" >&2

mkdir -p "$workdir/mirrors"
for r in limen limen-protocols metator scaena victi-shell victi-portal victi-config; do
    [ -e "$root/$r/.git" ] || { echo "$root/$r is not a git checkout" >&2; exit 1; }
    rm -rf "$workdir/mirrors/$r.git"
    git clone -q --bare "$root/$r" "$workdir/mirrors/$r.git"
done
rm -rf "$workdir/mirrors/victi-session.git"
git clone -q --bare "$top" "$workdir/mirrors/victi-session.git"

mkdir -p "$workdir/pkg"
cp "$here"/PKGBUILD "$here"/PKGBUILD-git "$here"/*.install "$workdir/pkg/"
cd "$workdir/pkg"
export VICTIDE_GIT_BASE=file://$workdir/mirrors
export VICTIDE_SESSION_REF=commit=$(git -C "$top" rev-parse HEAD)
export PKGDEST=$workdir
exec makepkg -f --noconfirm "$@"
