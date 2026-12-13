#!/bin/sh
# A Void Linux root file system in a directory, used without root: for building the
# Void packages with xbps-src on a machine that does not run Void.
#
#   rootfs.sh fetch DIR [--date YYYYMMDD] [--arch x86_64|x86_64-musl] [--key FILE]
#   rootfs.sh enter DIR [--root] [--] COMMAND [ARGS...]
#   rootfs.sh remove DIR
#
# fetch   downloads Void's official ROOTFS tarball, its sha256sum.txt and sha256sum.sig
#         from the mirror into DIR/dl, verifies the signature of sha256sum.txt with the
#         image's minisign key and the tarball's sha256 against it, and only then unpacks
#         it into DIR/root. The key of the 20250202 images is the one below, as published
#         in void-packages (srcpkgs/void-release-keys/files/void-release-20250202.pub) and
#         in Void's handbook ("Downloading", "Verifying images"); another date needs
#         --key FILE with the key of that date from the same place. Verification uses
#         minisign if it is installed, else Python's `cryptography` module; with neither
#         nothing is unpacked. A user `builder` (uid 1000) is added for xbps-src, which
#         refuses to run as root.
# enter   runs COMMAND inside DIR/root with bubblewrap in a user namespace: as `builder`
#         (uid 1000), or as root with --root (for xbps-install). The host's network and
#         /etc/resolv.conf are shared; nothing of the host is writable but DIR/root.
#         xbps-src started inside uses its own user namespaces (xbps-uunshare).
# remove  deletes DIR.
#
# Nothing here needs root or changes the host: every file is the caller's, below DIR.
# Needs: curl, tar with xz, sha256sum, bubblewrap (bwrap), unprivileged user namespaces,
# and minisign or python3 with `cryptography`.
set -eu

mirror=${VOID_MIRROR:-https://repo-default.voidlinux.org}
date=20250202
arch=x86_64
key=

die() { echo "rootfs.sh: $*" >&2; exit 1; }

# The minisign public key of Void's images of 20250202.
key_20250202='untrusted comment: minisign public key 4D56E70F102AF9F9
RWT5+SoQD+dWTeOdNuc4Q/jq2+3+jpql7+JJp4WukkxTdpsZlk2EGuPj'

# verify KEYFILE SIGFILE FILE: a minisign signature (and its trusted comment).
verify() {
    if command -v minisign >/dev/null 2>&1; then
        minisign -V -p "$1" -x "$2" -m "$3"
        return
    fi
    python3 -I - "$1" "$2" "$3" <<'EOF'
import base64, hashlib, sys
try:
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
    from cryptography.exceptions import InvalidSignature
except ImportError:
    sys.exit("no minisign and no Python module cryptography: cannot verify, nothing unpacked")
keyfile, sigfile, msgfile = sys.argv[1:]
pk = base64.b64decode(open(keyfile).read().splitlines()[1])
if len(pk) != 42 or pk[:2] != b"Ed":
    sys.exit("%s: not a minisign public key" % keyfile)
lines = open(sigfile).read().splitlines()
sig = base64.b64decode(lines[1])
if len(sig) != 74 or sig[:2] not in (b"Ed", b"ED"):
    sys.exit("%s: not a minisign signature" % sigfile)
if sig[2:10] != pk[2:10]:
    sys.exit("signed by key %s, not by %s" % (sig[2:10][::-1].hex().upper(), pk[2:10][::-1].hex().upper()))
data = open(msgfile, "rb").read()
# "ED": the signature is over BLAKE2b-512 of the file (minisign's default since 0.8).
message = hashlib.blake2b(data).digest() if sig[:2] == b"ED" else data
key = Ed25519PublicKey.from_public_bytes(pk[10:])
trusted = lines[2]
if not trusted.startswith("trusted comment: "):
    sys.exit("%s: no trusted comment" % sigfile)
try:
    key.verify(sig[10:], message)
    key.verify(base64.b64decode(lines[3]), sig[10:] + trusted[len("trusted comment: "):].encode())
except InvalidSignature:
    sys.exit("BAD SIGNATURE: %s is not what the key signed" % msgfile)
print("Signature and comment signature verified")
print("Trusted comment: " + trusted[len("trusted comment: "):])
EOF
}

fetch() {
    dir=$1
    tarball=void-$arch-ROOTFS-$date.tar.xz
    [ ! -e "$dir/root" ] || die "$dir/root exists already (rootfs.sh remove $dir)"
    mkdir -p "$dir/dl"
    if [ -z "$key" ]; then
        [ "$date" = 20250202 ] || die "no key known for $date: --key FILE (void-release-$date.pub)"
        key=$dir/dl/void-release-$date.pub
        printf '%s\n' "$key_20250202" > "$key"
    fi
    for f in sha256sum.txt sha256sum.sig "$tarball"; do
        [ -s "$dir/dl/$f" ] || curl -fL --retry 2 -o "$dir/dl/$f" "$mirror/live/$date/$f"
    done
    verify "$key" "$dir/dl/sha256sum.sig" "$dir/dl/sha256sum.txt" \
        || die "sha256sum.txt: signature not verified; nothing unpacked"
    want=$(sed -n "s/^SHA256 ($tarball) = \([0-9a-f]\{64\}\)\$/\1/p" "$dir/dl/sha256sum.txt")
    [ -n "$want" ] || die "sha256sum.txt names no $tarball"
    got=$(sha256sum "$dir/dl/$tarball" | cut -d' ' -f1)
    [ "$got" = "$want" ] || die "$tarball: sha256 $got, the signed list says $want; nothing unpacked"
    echo "$tarball: sha256 $got, as the signed list says"
    mkdir "$dir/root"
    # Every file the caller's: no owners kept (they are root's in the tarball).
    tar -xJf "$dir/dl/$tarball" -C "$dir/root" --no-same-owner --no-same-permissions --delay-directory-restore
    chmod -R u+rwX "$dir/root"
    grep -q '^builder:' "$dir/root/etc/passwd" ||
        echo 'builder:x:1000:1000:builder:/home/builder:/bin/bash' >> "$dir/root/etc/passwd"
    grep -q '^builder:' "$dir/root/etc/group" || echo 'builder:x:1000:' >> "$dir/root/etc/group"
    mkdir -p "$dir/root/home/builder"
    [ -e "$dir/root/etc/resolv.conf" ] || : > "$dir/root/etc/resolv.conf"
    echo "unpacked into $dir/root"
}

enter() {
    dir=$1; shift
    uid=1000 home=/home/builder
    if [ "${1:-}" = --root ]; then uid=0 home=/root; shift; fi
    [ "${1:-}" = -- ] && shift
    [ $# -gt 0 ] || set -- /bin/bash -l
    [ -x "$dir/root/usr/bin/xbps-install" ] || die "$dir/root: no Void root file system (rootfs.sh fetch $dir)"
    command -v bwrap >/dev/null || die "bubblewrap (bwrap) is needed"
    exec bwrap --unshare-user --uid "$uid" --gid "$uid" --unshare-pid --unshare-ipc --unshare-uts \
        --hostname void --die-with-parent \
        --bind "$dir/root" / --dev /dev --proc /proc --ro-bind /sys /sys --tmpfs /tmp \
        --ro-bind /etc/resolv.conf /etc/resolv.conf --chdir "$home" \
        /usr/bin/env -i HOME="$home" USER="$( [ "$uid" = 0 ] && echo root || echo builder)" \
        PATH=/usr/bin:/usr/sbin:/bin:/sbin TERM="${TERM:-dumb}" LANG=C.UTF-8 "$@"
}

cmd=${1:-}; [ $# -gt 0 ] && shift
dir=${1:-}; [ $# -gt 0 ] && shift
[ -n "$dir" ] || { sed -n '2,30p' "$0"; exit 2; }
case "$cmd" in
    fetch)
        while [ $# -gt 0 ]; do
            case "$1" in
                --date) date=$2; shift 2 ;;
                --arch) arch=$2; shift 2 ;;
                --key) key=$2; shift 2 ;;
                *) die "fetch: unknown argument $1" ;;
            esac
        done
        fetch "$dir" ;;
    enter) enter "$dir" "$@" ;;
    remove) chmod -R u+rwX "$dir" 2>/dev/null || true; rm -rf "$dir" ;;
    *) sed -n '2,30p' "$0"; exit 2 ;;
esac
