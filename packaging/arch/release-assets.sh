#!/usr/bin/env bash
# The files of a GitHub release of victi-session, from a directory of built packages.
#
#   release-assets.sh [--version X.Y.Z] PKGDIR OUTDIR
#
# PKGDIR holds the packages of one build of the recipe (packaging/arch/build after
# `just package-arch`, the release workflow's output, ...); it may hold other files and
# other versions too. OUTDIR (new, or empty) receives exactly what the release carries for
# installing:
#
#   NAME-PKGVER-PKGREL-ARCH.pkg.tar.zst   every package of the release, one build of each
#   SHA256SUMS                            their sha256, `sha256sum` format, nothing else
#   install-victi.sh                      the installer, stamped with this version
#
# The list of packages is the installer's own (install-victi.sh --list-packages), and
# the directory is checked at the end with the installer's own check (--verify), so the
# release and the installer agree on every name. The version is the one the installer is
# stamped with (dev/set-version); --version X.Y.Z only makes sure it is that one.
# Nothing is uploaded: packaging/release.md has the commands that publish OUTDIR.
set -euo pipefail
umask 022
export LC_ALL=C

here=$(cd "$(dirname "$0")" && pwd)
installer=$here/install-victi.sh
me=release-assets

die() {
    printf '%s: %s\n' "$me" "$*" >&2
    exit 1
}

want=
while (($# > 0)); do
    case $1 in
        --version)
            (($# >= 2)) || die "--version needs X.Y.Z"
            want=$2
            shift 2
            ;;
        -h | --help)
            sed -n '2,/^set -euo/p' "$0" | sed -e '$d' -e 's/^# \{0,1\}//'
            exit 0
            ;;
        -*) die "unknown option $1" ;;
        *) break ;;
    esac
done
(($# == 2)) || die "usage: release-assets.sh [--version X.Y.Z] PKGDIR OUTDIR"
pkgdir=$1
out=$2
[[ -d $pkgdir ]] || die "no directory $pkgdir"

# The version the installer installs by default: its `release_version=` line, the one
# dev/set-version writes.
stamped=$(sed -n 's/^release_version=\([^[:space:]]*\)$/\1/p' "$installer")
[[ -n $stamped ]] || die "$installer has no release_version= line"
if [[ -n $want && $want != "$stamped" ]]; then
    die "the installer is stamped $stamped, not $want: dev/set-version $want first (packaging/release.md)"
fi
[[ $stamped == *-* ]] && echo "$me: note: $stamped is a development version, not a release" >&2

# NAME PKGVER ARCH of every package, from the installer.
mapfile -t list < <(bash "$installer" --version "$stamped" --list-packages)
((${#list[@]} > 0)) || die "the installer lists no packages"

files=()
rel=
for line in "${list[@]}"; do
    read -r name pkgver arch <<<"$line"
    found=()
    for f in "$pkgdir/$name-$pkgver-"*"-$arch.pkg.tar.zst"; do
        [[ -f $f ]] || continue
        r=${f#"$pkgdir/$name-$pkgver-"}
        r=${r%"-$arch.pkg.tar.zst"}
        [[ $r =~ ^[1-9][0-9]*(\.[0-9]+)?$ ]] || continue
        found+=("$f")
    done
    ((${#found[@]} > 0)) || die "$pkgdir has no package $name $pkgver ($arch)"
    ((${#found[@]} == 1)) || die "$pkgdir has more than one build of $name $pkgver: ${found[*]##*/} (keep one)"
    r=${found[0]#"$pkgdir/$name-$pkgver-"}
    r=${r%"-$arch.pkg.tar.zst"}
    [[ -z $rel || $r == "$rel" ]] || die "$pkgdir mixes builds: ${found[0]##*/}, and others of package release $rel"
    rel=$r
    files+=("${found[0]}")
done

if [[ -e $out ]]; then
    [[ -d $out ]] || die "$out exists and is no directory"
    [[ -z $(ls -A -- "$out") ]] || die "$out is not empty"
fi
mkdir -p -- "$out"
for f in "${files[@]}"; do
    cp -- "$f" "$out/"
    chmod 644 "$out/${f##*/}"
done
names=("${files[@]##*/}")
(cd -- "$out" && sha256sum -- "${names[@]}") >"$out/SHA256SUMS"
install -m 755 "$installer" "$out/install-victi.sh"

# The installer's own check of what it would download: names, sums, nothing missing or extra.
bash "$out/install-victi.sh" --verify "$out"

echo "Assets of VictiDE $stamped (tag v$stamped) in $out:"
(cd -- "$out" && ls -l -- install-victi.sh SHA256SUMS "${names[@]}")
