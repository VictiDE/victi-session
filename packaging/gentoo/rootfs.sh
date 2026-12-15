#!/bin/sh
# A Gentoo root file system (a stage3) in a directory, used without root: for building
# and checking the overlay's ebuilds on a machine that does not run Gentoo.
#
#   rootfs.sh fetch DIR [--flavour openrc|systemd] [--mirror URL]
#   rootfs.sh enter DIR [--bind SOURCE:TARGET]... [--] COMMAND [ARGS...]
#   rootfs.sh remove DIR
#
# fetch   downloads the current stage3 (amd64, OpenRC by default) from Gentoo's mirror
#         into DIR/dl with its detached signature and its signed list of digests,
#         verifies both with Gentoo's release key, compares the tarball's SHA512 and
#         BLAKE2B with the signed list, and only then unpacks it into DIR/root. The key
#         is taken from Gentoo's published key bundle (https) and accepted only when its
#         fingerprint is the one below, as Gentoo prints it on
#         https://www.gentoo.org/downloads/signatures/ ("Automated Weekly Release Key").
# enter   runs COMMAND as root inside DIR/root: in a user namespace that maps the
#         caller to root and the caller's subordinate ids (/etc/subuid, /etc/subgid) to
#         the other users, then bubblewrap for the mounts. Portage changes owners and
#         drops to its own user while it builds, which a namespace of one user cannot
#         do; that is why this is not the one-user namespace of ../void/rootfs.sh. The
#         host's network and /etc/resolv.conf are shared; nothing of the host is
#         writable but DIR/root and what --bind names (SOURCE read-only at TARGET).
# remove  deletes DIR (from inside the namespace: the files of other users in it are
#         not the caller's to delete from outside).
#
# Nothing here needs root or changes the host: every file is below DIR.
# Needs: curl, tar with xz, gpg, sha512sum, b2sum, util-linux's unshare with --map-auto
# (2.38), newuidmap and newgidmap with a range for the caller, bubblewrap (bwrap).
set -eu

mirror=${GENTOO_MIRROR:-https://distfiles.gentoo.org}
keys_url=https://qa-reports.gentoo.org/output/service-keys.gpg
# Gentoo Linux Release Engineering (Automated Weekly Release Key).
release_key=13EBBDBEDE7A12775DFDB1BABB572E0E2D182910
flavour=openrc

die() { echo "rootfs.sh: $*" >&2; exit 1; }

inside() { unshare --map-root-user --map-auto -- "$@"; }

# signed_by_release_key FILE [SIGNATURE]: a good signature whose primary key is the
# release key. With one argument FILE is clear-signed and its text is printed.
signed_by_release_key() {
    if [ $# -eq 2 ]; then
        status=$(gpg --homedir "$gnupg" --batch --status-fd 1 --verify "$2" "$1" 2>/dev/null) || return 1
    else
        status=$(gpg --homedir "$gnupg" --batch --status-fd 3 --output "$1.text" --yes --decrypt "$1" 3>&1 >/dev/null 2>/dev/null) || return 1
    fi
    # VALIDSIG's last field is the fingerprint of the primary key.
    echo "$status" | awk -v k="$release_key" '$2 == "VALIDSIG" && $NF == k { ok = 1 } END { exit !ok }'
}

fetch() {
    dir=$1
    [ ! -e "$dir/root" ] || die "$dir/root exists already (rootfs.sh remove $dir)"
    for tool in curl tar gpg sha512sum b2sum unshare newuidmap bwrap; do
        command -v "$tool" >/dev/null || die "$tool is needed"
    done
    mkdir -p "$dir/dl"
    gnupg=$dir/dl/gnupg
    rm -rf "$gnupg"; mkdir -m 700 "$gnupg"
    # gpg starts an agent for this home; it must not outlive the script.
    trap 'gpgconf --homedir "$gnupg" --kill all 2>/dev/null || true' EXIT
    base=$mirror/releases/amd64/autobuilds
    latest=latest-stage3-amd64-$flavour.txt
    curl -fsSL --retry 2 -o "$dir/dl/service-keys.gpg" "$keys_url"
    gpg --homedir "$gnupg" --batch --quiet --import "$dir/dl/service-keys.gpg" 2>/dev/null ||
        die "Gentoo's key bundle could not be read"
    gpg --homedir "$gnupg" --batch --list-keys "$release_key" >/dev/null 2>&1 ||
        die "the key bundle has no key $release_key"
    curl -fsSL --retry 2 -o "$dir/dl/$latest" "$base/$latest"
    signed_by_release_key "$dir/dl/$latest" || die "$latest: not signed by $release_key"
    path=$(sed -n 's|^\([0-9TZ]*/stage3-amd64-[A-Za-z0-9-]*\.tar\.xz\) [0-9]*$|\1|p' "$dir/dl/$latest.text" | head -n 1)
    [ -n "$path" ] || die "$latest names no stage3"
    tarball=$(basename "$path")
    for f in "$tarball" "$tarball.asc" "$tarball.DIGESTS"; do
        [ -s "$dir/dl/$f" ] || curl -fsSL --retry 2 -o "$dir/dl/$f" "$base/$(dirname "$path")/$f"
    done
    signed_by_release_key "$dir/dl/$tarball" "$dir/dl/$tarball.asc" ||
        die "$tarball: signature not verified; nothing unpacked"
    signed_by_release_key "$dir/dl/$tarball.DIGESTS" ||
        die "$tarball.DIGESTS: signature not verified; nothing unpacked"
    for sum in SHA512:sha512sum BLAKE2B:b2sum; do
        want=$(awk -v h="# ${sum%%:*} HASH" -v f="$tarball" '$0 == h { on = 1; next } on && $2 == f { print $1; exit } on { on = 0 }' "$dir/dl/$tarball.DIGESTS.text")
        [ -n "$want" ] || die "$tarball.DIGESTS has no ${sum%%:*} of $tarball"
        got=$("${sum##*:}" "$dir/dl/$tarball" | cut -d' ' -f1)
        [ "$got" = "$want" ] || die "$tarball: ${sum%%:*} $got, the signed list says $want; nothing unpacked"
    done
    echo "$tarball: signed by $release_key; SHA512 and BLAKE2B as its signed list says"
    mkdir "$dir/root"
    # Owners, modes and extended attributes as Gentoo's handbook unpacks a stage3; its
    # two device nodes cannot be made in a user namespace (enter gives a /dev of its own).
    inside tar -xpf "$dir/dl/$tarball" -C "$dir/root" --xattrs-include='*.*' --numeric-owner \
        --exclude='./dev/*'
    echo "unpacked into $dir/root"
}

enter() {
    dir=$1; shift
    [ -x "$dir/root/usr/bin/emerge" ] || die "$dir/root: no Gentoo root file system (rootfs.sh fetch $dir)"
    command -v bwrap >/dev/null || die "bubblewrap (bwrap) is needed"
    binds=
    while [ "${1:-}" = --bind ]; do
        [ -e "${2%%:*}" ] || die "--bind: no ${2%%:*}"
        binds="$binds --ro-bind ${2%%:*} ${2#*:}"
        shift 2
    done
    [ "${1:-}" = -- ] && shift
    [ $# -gt 0 ] || set -- /bin/bash -l
    # shellcheck disable=SC2086
    exec unshare --map-root-user --map-auto -- bwrap --unshare-pid --unshare-ipc --unshare-uts \
        --hostname gentoo --die-with-parent --cap-add ALL \
        --bind "$dir/root" / --dev /dev --proc /proc --ro-bind /sys /sys --tmpfs /tmp --tmpfs /run \
        --ro-bind /etc/resolv.conf /etc/resolv.conf $binds --chdir /root \
        /usr/bin/env -i HOME=/root USER=root PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin \
        TERM="${TERM:-dumb}" LANG=C.UTF-8 "$@"
}

cmd=${1:-}; [ $# -gt 0 ] && shift
dir=${1:-}; [ $# -gt 0 ] && shift
[ -n "$dir" ] || { sed -n '2,31p' "$0"; exit 2; }
case "$cmd" in
    fetch)
        while [ $# -gt 0 ]; do
            case "$1" in
                --flavour) flavour=$2; shift 2 ;;
                --mirror) mirror=$2; shift 2 ;;
                *) die "fetch: unknown argument $1" ;;
            esac
        done
        fetch "$dir" ;;
    enter) enter "$dir" "$@" ;;
    remove)
        if [ -d "$dir/root" ]; then inside rm -rf "$dir/root"; fi
        rm -rf "$dir" ;;
    *) sed -n '2,31p' "$0"; exit 2 ;;
esac
