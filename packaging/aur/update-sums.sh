#!/bin/bash
# Fill the sha256sums of the AUR recipes, before anything is published.
#
#   update-sums.sh [--side DIR] [--ref REF] [--tarballs DIR] [--remote [--accept-remote]]
#                  [--void DIR | --no-void] [--vitreus FILE]
#   update-sums.sh --bin SHA256SUMS
#
# Source recipe (victi/PKGBUILD): for each of the nine repositories, the tag tarball as
# GitHub serves it from https://github.com/VictiDE/REPO/archive/refs/tags/vX.Y.Z.tar.gz is
# made here from the local repository: `git archive --format=tar --prefix=REPO-X.Y.Z/ vX.Y.Z`
# (export-subst applied, as GitHub does) compressed with `gzip -cn` (GNU gzip, level 6, no
# name or time: what git's tar.gz format ran before git 2.38 and what GitHub's archives have
# matched since GitHub reverted its 2023 compression change). The sums go into the PKGBUILD
# and, where makepkg exists, .SRCINFO is regenerated.
#
#   --side DIR      where the nine repositories are (default: the directory above
#                   victi-session; a worktree can stand in: NAME is looked up as DIR/NAME)
#   --ref REF       archive REF instead of the tag vX.Y.Z (local test builds of untagged
#                   state; the tarballs keep the names the PKGBUILD expects)
#   --into DIR      write the sums into DIR/PKGBUILD (and DIR/.SRCINFO) instead of
#                   victi/PKGBUILD (build-local.sh: a copy for a local build)
#   --tarballs DIR  also write the tarballs to DIR (makepkg takes a source file it finds
#                   next to the PKGBUILD or in SRCDEST instead of downloading it)
#   --void DIR      write the Void template's sums into DIR/srcpkgs/victi/template (a copy
#                   for a local build: ../void/build-local.sh). Without --into or --no-void
#                   the tracked ../void/srcpkgs/victi/template gets them too, with the
#                   recipe's: the same nine tarballs, and the tarball GitHub makes of
#                   Vitreus's pinned commit (downloaded, or --vitreus FILE), since XBPS
#                   fetches no git sources (../void/README.md).
#   --vitreus FILE  that tarball, already downloaded
#   --remote        once the repositories are public and tagged: download what GitHub
#                   serves and compare. Equal sums: nothing to do. Different sums but the
#                   same tar inside: GitHub compressed differently; with --accept-remote
#                   GitHub's sums are written (that is what users download), else exit 1.
#                   Different contents: exit 1 (a moved tag, a missing export-subst, the
#                   wrong commit): do not publish.
#
# -bin recipe (victi-bin/PKGBUILD): --bin FILE reads the SHA256SUMS the release workflow
# attached (packaging/ci/release.yml) and writes the package files' sums.
#
# Needs bash, git, GNU gzip (Linux; macOS's gzip writes other bytes: run it on Linux for the
# sums that go to the AUR), sha256sum or shasum, curl for --remote.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
top=$(git -C "$here" rev-parse --show-toplevel)
side=$(dirname "$top")
ref=
tarballs=
remote=0
accept=0
bin=
into=$here/victi
void=$here/../void
vitreus=
while [ $# -gt 0 ]; do
    case "$1" in
        --side) side=$2; shift 2 ;;
        --ref) ref=$2; shift 2 ;;
        --tarballs) tarballs=$2; shift 2 ;;
        --into) into=$(cd "$2" && pwd); [ "$void" = "$here/../void" ] && void=; shift 2 ;;
        --void) void=$(cd "$2" && pwd); shift 2 ;;
        --no-void) void=; shift ;;
        --vitreus) vitreus=$2; shift 2 ;;
        --remote) remote=1; shift ;;
        --accept-remote) accept=1; shift ;;
        --bin) bin=$2; shift 2 ;;
        -h|--help) sed -n '2,46p' "$0"; exit 0 ;;
        *) echo "unknown argument $1" >&2; exit 2 ;;
    esac
done

sha() { { sha256sum "$1" 2>/dev/null || shasum -a 256 "$1"; } | cut -d' ' -f1; }

# Rewrite the ARRAY=( ... ) of sums (sha256sums, sha256sums_x86_64) of PKGBUILD $2 with the
# sums in the remaining arguments.
write_sums() {
    local array=$1 pkgbuild=$2; shift 2
    python3 - "$array" "$pkgbuild" "$@" <<'EOF'
import re, sys
array, path, sums = sys.argv[1], sys.argv[2], sys.argv[3:]
text = open(path).read()
pad = " " * len(array + "=(")
new = array + "=(" + ("\n" + pad).join("'%s'" % s for s in sums) + ")"
text, n = re.subn(r"^%s=\([^)]*\)" % array, new, text, count=1, flags=re.M)
if n != 1:
    sys.exit("%s: no %s=( ... )" % (path, array))
open(path, "w").write(text)
EOF
}

srcinfo() { # srcinfo DIR
    if command -v makepkg >/dev/null; then
        (cd "$1" && makepkg --printsrcinfo > .SRCINFO) && echo "$1/.SRCINFO regenerated"
    else
        echo "note: no makepkg here: regenerate $1/.SRCINFO on Arch (makepkg --printsrcinfo > .SRCINFO)" >&2
    fi
}

if [ -n "$bin" ]; then
    pkgbuild=$here/victi-bin/PKGBUILD
    files=$(cd "$here/victi-bin" && bash -c 'source ./PKGBUILD >/dev/null; for s in "${source_x86_64[@]}"; do echo "${s%%::*}"; done')
    sums=()
    for f in $files; do
        s=$(awk -v f="$f" '$2 == f || $2 == "*" f { print $1 }' "$bin")
        [ -n "$s" ] || { echo "$f is not in $bin" >&2; exit 1; }
        sums+=("$s")
    done
    write_sums sha256sums_x86_64 "$pkgbuild" "${sums[@]}"
    echo "victi-bin: ${#sums[@]} sums from $bin"
    srcinfo "$here/victi-bin"
    exit 0
fi

pkgbuild=$into/PKGBUILD
version=$(sed -n 's/^_version=//p' "$pkgbuild")
repos=$(sed -n 's/^_repos=(\(.*\))$/\1/p' "$pkgbuild")
[ -n "$version" ] && [ -n "$repos" ] || { echo "no _version or _repos in $pkgbuild" >&2; exit 1; }
tag=v$version
gzip --version 2>/dev/null | grep -q '^gzip' || echo "note: $(command -v gzip) is not GNU gzip: these sums will not be GitHub's" >&2

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
sums=()
bad=0
for r in $repos; do
    repo=$side/$r
    # victi-session: the checkout this script is in (a worktree too).
    [ "$r" = victi-session ] && repo=$top
    git -C "$repo" rev-parse --git-dir >/dev/null 2>&1 || { echo "$repo is not a git repository" >&2; exit 1; }
    want=${ref:-$tag}
    git -C "$repo" rev-parse -q --verify "$want^{commit}" >/dev/null || { echo "$r: no $want" >&2; exit 1; }
    name=$r-$version.tar.gz
    git -C "$repo" archive --format=tar --prefix="$r-$version/" "$want" > "$work/$r.tar"
    gzip -cn "$work/$r.tar" > "$work/$name"
    s=$(sha "$work/$name")
    if [ "$remote" = 1 ]; then
        url=https://github.com/VictiDE/$r/archive/refs/tags/$tag.tar.gz
        if ! curl -fsSL --retry 2 -o "$work/remote-$name" "$url"; then
            echo "$r: cannot download $url (public yet? tagged?)" >&2; bad=1; sums+=("$s"); continue
        fi
        rs=$(sha "$work/remote-$name")
        if [ "$rs" = "$s" ]; then
            echo "$r: GitHub serves the same bytes ($s)"
        elif gzip -dc "$work/remote-$name" | cmp -s - "$work/$r.tar"; then
            echo "$r: same tar, other compression (local $s, GitHub $rs)"
            if [ "$accept" = 1 ]; then s=$rs; else bad=1; fi
        else
            echo "$r: GitHub's tarball has OTHER CONTENTS than git archive $tag: do not publish" >&2
            bad=1
        fi
    else
        echo "$r: $want $(git -C "$repo" rev-parse --short "$want^{commit}") $s"
    fi
    [ -n "$tarballs" ] && { mkdir -p "$tarballs"; cp "$work/$name" "$tarballs/$name"; }
    sums+=("$s")
done
if [ "$bad" = 1 ]; then
    echo "sums NOT written: see above (--accept-remote takes GitHub's when only the compression differs)" >&2
    exit 1
fi
# The source after the nine tarballs is Vitreus's repository, a git source named by its
# commit (no sum: build() checks its tree's sha256, looks/vitreus/upstream.toml).
write_sums sha256sums "$pkgbuild" "${sums[@]}" SKIP
echo "$pkgbuild: ${#sums[@]} sums for $tag${ref:+ (from $ref, a local test build: do not publish these)}"
srcinfo "$into"

# The Void template: the same nine sums, and Vitreus's tarball's.
if [ -n "$void" ]; then
    template=$void/srcpkgs/victi/template
    commit=$(sed -n 's/^_vitreus_commit=//p' "$template")
    [ -n "$commit" ] || { echo "$template: no _vitreus_commit" >&2; exit 1; }
    name=Vitreus-$commit.tar.gz
    if [ -z "$vitreus" ]; then
        vitreus=$work/$name
        curl -fsSL --retry 2 -o "$vitreus" "https://github.com/natepayn3/Vitreus/archive/$commit.tar.gz" ||
            { echo "cannot download Vitreus at $commit (--vitreus FILE)" >&2; exit 1; }
    fi
    [ -n "$tarballs" ] && cp "$vitreus" "$tarballs/$name"
    python3 - "$template" "${sums[@]}" "$(sha "$vitreus")" <<'EOF'
import re, sys
path, sums = sys.argv[1], sys.argv[2:]
text = open(path).read()
text, n = re.subn(r'^checksum="[^"]*"', 'checksum="' + "\n ".join(sums) + '"', text, count=1, flags=re.M)
if n != 1:
    sys.exit("%s: no checksum=\"...\"" % path)
open(path, "w").write(text)
EOF
    echo "$template: $((${#sums[@]} + 1)) sums: $tag's tarballs and Vitreus's at ${commit:0:12}${ref:+ (local test build: do not publish these)}"
fi
