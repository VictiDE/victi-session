#!/bin/sh
# Is packaging/aur/ ready to push to the AUR? Read-only; run on Arch (makepkg, namcap).
#
#   check.sh [--release] [--bin]
#
# Checks: victi-git and victi-bin are what generate.py makes from victi; every .SRCINFO is
# what `makepkg --printsrcinfo` prints for its PKGBUILD; each PKGBUILD's pkgver is
# VERSION's (dev/set-version); namcap on the three PKGBUILDs says nothing but the two
# verdicts README.md ("namcap") accepts for a recipe. --release: also VERSION is a
# release and victi's sha256sums are filled (update-sums.sh); --bin: victi-bin's are
# (update-sums.sh --bin, after the release workflow).
set -u
here=$(cd "$(dirname "$0")" && pwd)
top=$(cd "$here/../.." && pwd)
release=0
bin=0
for a in "$@"; do
    case "$a" in --release) release=1 ;; --bin) bin=1 ;; *) echo "check.sh [--release] [--bin]" >&2; exit 2 ;; esac
done
fail=0
bad() { echo "FAIL: $*"; fail=1; }

python3 "$here/generate.py" --check && echo "generate.py: victi-git and victi-bin follow victi" || bad "run generate.py"
want=$(python3 "$top/dev/set-version" --show --form arch)
for r in victi victi-git victi-bin; do
    d=$here/$r
    if command -v makepkg >/dev/null; then
        if [ -f "$d/.SRCINFO" ] && (cd "$d" && makepkg --printsrcinfo | cmp -s - .SRCINFO); then
            echo "$r/.SRCINFO: current"
        else
            bad "$r/.SRCINFO: not what makepkg --printsrcinfo prints (cd $r && makepkg --printsrcinfo > .SRCINFO)"
        fi
    fi
    v=$(sed -n 's/^pkgver=//p' "$d/PKGBUILD")
    case "$r" in
        victi-git) case "$v" in "$want".r*) ;; *) echo "note: victi-git pkgver=$v (makepkg rewrites it; VERSION is $want)" ;; esac ;;
        *) [ "$v" = "$want" ] || bad "$r: pkgver=$v, VERSION says $want (dev/set-version)" ;;
    esac
    if command -v namcap >/dev/null; then
        out=$(namcap "$d/PKGBUILD" 2>&1)
        # Accepted (README.md, "namcap"): the split packages' run-time dependencies are
        # not build dependencies; victi-bin's _pkgs names each package's architecture.
        known='Split PKGBUILD needs additional makedepends'
        [ "$r" = victi-bin ] && known="$known|Reference to x86_64 should be changed to "
        new=$(printf '%s\n' "$out" | grep -Ev "$known" | grep . || true)
        n=$(printf '%s\n' "$out" | grep -Ec "$known" || true)
        if [ -n "$new" ]; then
            printf '%s\n' "$new" | sed "s|^|$r: |"
            bad "$r: namcap says something README.md (\"namcap\") has no verdict on"
        else
            echo "$r: namcap: nothing new ($n accepted: README.md, \"namcap\")"
        fi
    fi
done
if [ $release = 1 ]; then
    case "$want" in *[a-z]*) bad "VERSION $want is not a release" ;; esac
    # One SKIP belongs there: the last source is Vitreus's repository at a pinned commit, which
    # build() checks itself; the nine tarballs before it all have a sum.
    [ "$(sed -n '/^sha256sums=(/,/)/p' "$here/victi/PKGBUILD" | grep -c SKIP)" = 1 ] ||
        bad "victi: sha256sums not filled (update-sums.sh)"
fi
if [ $bin = 1 ]; then
    grep -A20 '^sha256sums_x86_64=' "$here/victi-bin/PKGBUILD" | grep -q SKIP && bad "victi-bin: sha256sums not filled (update-sums.sh --bin SHA256SUMS)"
fi
[ $fail = 0 ] && echo "check.sh: ready" || { echo "check.sh: NOT ready"; exit 1; }
