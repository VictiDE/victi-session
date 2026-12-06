#!/bin/sh
# Build the Arch packages from the repositories on this machine, with the AUR's recipe.
#
#   build-local.sh [--layout side|repos] [--ref REF] [--workdir DIR] [MAKEPKG ARGS...]
#
# packaging/aur/victi/PKGBUILD takes the nine tag tarballs GitHub makes. Here they are
# made from the local repositories instead (`git archive REF`, REF default HEAD of each:
# the side-by-side checkouts, layout side, or repos/, layout repos, with victi-session
# itself), under the names the PKGBUILD expects, next to a copy of it whose sums
# update-sums.sh fills in; makepkg takes a source file it finds there instead of
# downloading it. Nothing is tagged and the tracked PKGBUILD is not changed. Only
# committed state is built. Packages end up in DIR (default packaging/arch/build).
# Further arguments go to makepkg (-s, --nocheck, ...).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
top=$(git -C "$here" rev-parse --show-toplevel)
layout=side
ref=HEAD
workdir=$here/build
while [ $# -gt 0 ]; do
    case "$1" in
        --layout) layout=$2; shift 2 ;;
        --ref) ref=$2; shift 2 ;;
        --workdir) workdir=$2; shift 2 ;;
        *) break ;;
    esac
done
case "$layout" in
    side) side=$(dirname "$top") ;;
    repos) side=$top/repos ;;
    *) echo "layout: side or repos" >&2; exit 2 ;;
esac
git -C "$top" diff --quiet HEAD -- . 2>/dev/null || echo "note: victi-session has uncommitted changes; the packages get the committed state" >&2

rm -rf "$workdir/pkg"
mkdir -p "$workdir/pkg"
cp "$top"/packaging/aur/victi/PKGBUILD "$top"/packaging/aur/victi/*.install "$workdir/pkg/"
"$top/packaging/aur/update-sums.sh" --side "$side" --ref "$ref" \
    --tarballs "$workdir/pkg" --into "$workdir/pkg"
cd "$workdir/pkg"
export PKGDEST=$workdir
exec makepkg -f --noconfirm "$@"
