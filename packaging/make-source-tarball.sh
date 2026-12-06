#!/bin/sh
# One source tarball of the working set: victide-VERSION.tar.zst with the nine trees
# side by side (the layout the parts build in), plus VERSION and REVISIONS at the top.
#
#   make-source-tarball.sh [--version V] [--out DIR] [--side DIR] [--ref REF]
#
# The revisions are the ones victi-session records in repos/ at REF (default HEAD);
# nothing is fetched from the network. Where a part's git objects come from: its
# initialised submodule repos/NAME, else DIR/NAME or DIR/NAME.git (--side, default
# the directory above victi-session: the side-by-side checkouts). victi-session
# itself is taken at REF. Without --version, the version is victi-session's VERSION at
# REF (see release.md). Every tree's .git_archival.txt holds its commit (export-subst),
# which the programs' build.rs reads when there is no git (dev/README.md).
#
# The tarball is reproducible: files sorted, owner 0, times of victi-session's commit
# REF, zstd with fixed settings. It needs GNU tar (gtar on macOS), git and zstd.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
top=$(git -C "$here" rev-parse --show-toplevel)
version=
out=$PWD
side=$(dirname "$top")
ref=HEAD
while [ $# -gt 0 ]; do
    case "$1" in
        --version) version=$2; shift 2 ;;
        --out) out=$2; shift 2 ;;
        --side) side=$2; shift 2 ;;
        --ref) ref=$2; shift 2 ;;
        -h|--help) sed -n '2,15p' "$0"; exit 0 ;;
        *) echo "unknown argument $1" >&2; exit 2 ;;
    esac
done
[ -n "$version" ] || version=$(git -C "$top" show "$ref:VERSION" | tr -d '[:space:]')
[ -n "$version" ] || { echo "no VERSION at $ref: say --version" >&2; exit 1; }
tar=tar
command -v gtar >/dev/null 2>&1 && tar=gtar
$tar --version 2>/dev/null | grep -q 'GNU tar' || { echo "GNU tar is needed (gtar)" >&2; exit 1; }
command -v zstd >/dev/null 2>&1 || { echo "zstd is needed" >&2; exit 1; }

name=victide-$version
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
tree=$work/$name
mkdir -p "$tree"
stamp=$(git -C "$top" log -1 --format=%ct "$ref")

: > "$tree/REVISIONS"
for r in limen limen-protocols metator scaena victi-shell victi-portal victi-config; do
    rev=$(git -C "$top" ls-tree "$ref" "repos/$r" | awk '$2 == "commit" { print $3 }')
    [ -n "$rev" ] || { echo "repos/$r is not recorded at $ref" >&2; exit 1; }
    repo=
    for c in "$top/repos/$r" "$side/$r" "$side/$r.git"; do
        if [ -e "$c/.git" ] || [ -f "$c/HEAD" ]; then
            git -C "$c" cat-file -e "$rev^{commit}" 2>/dev/null && { repo=$c; break; }
        fi
    done
    [ -n "$repo" ] || { echo "no repository with $r $rev (looked in repos/, $side)" >&2; exit 1; }
    mkdir "$tree/$r"
    git -C "$repo" archive "$rev" | $tar -x -C "$tree/$r"
    echo "$r $rev" >> "$tree/REVISIONS"
done
# victi-settings is no submodule yet: its tag v$version from the checkout next to
# victi-session (the release has the same tag in all nine repositories), else, for a
# build of untagged state, that checkout's HEAD.
srev=$(git -C "$side/victi-settings" rev-parse -q --verify "v$version^{commit}" 2>/dev/null) \
    || { srev=$(git -C "$side/victi-settings" rev-parse HEAD) && echo "note: victi-settings has no tag v$version: its HEAD $srev" >&2; }
mkdir "$tree/victi-settings"
git -C "$side/victi-settings" archive "$srev" | $tar -x -C "$tree/victi-settings"
echo "victi-settings $srev" >> "$tree/REVISIONS"
mkdir "$tree/victi-session"
git -C "$top" archive "$ref" | $tar -x -C "$tree/victi-session"
# The submodules are placeholders in an archive; the parts are next to it.
rm -rf "$tree/victi-session/repos"
echo "victi-session $(git -C "$top" rev-parse "$ref")" >> "$tree/REVISIONS"
echo "$version" > "$tree/VERSION"

mkdir -p "$out"
$tar --sort=name --mtime="@$stamp" --owner=0 --group=0 --numeric-owner \
    --format=posix --pax-option=exthdr.name=%d/PaxHeaders/%f,delete=atime,delete=ctime \
    -C "$work" -cf - "$name" | zstd -q -19 -T0 --no-progress -f -o "$out/$name.tar.zst"
(cd "$out" && { sha256sum "$name.tar.zst" 2>/dev/null || shasum -a 256 "$name.tar.zst"; } > "$name.tar.zst.sha256")
echo "$out/$name.tar.zst"
cat "$tree/REVISIONS"
