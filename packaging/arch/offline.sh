#!/bin/sh
# Run a command without network, as the calling user, with loopback up:
#
#   offline.sh COMMAND [ARGS...]
#
# For the build half of a package build (`makepkg --noextract` after `makepkg --nobuild`):
# proof that build() and check() fetch nothing. Tests that talk to themselves over
# 127.0.0.1 (scaena's cover fetch) still work. Needs unprivileged user namespaces
# (util-linux unshare >= 2.38, iproute2); no root.
set -eu
[ $# -gt 0 ] || { echo "offline.sh COMMAND [ARGS...]" >&2; exit 2; }
uid=$(id -u)
gid=$(id -g)
exec unshare --user --map-root-user --net sh -c '
    ip link set lo up || exit 1
    uid=$1 gid=$2; shift 2
    exec unshare --user --map-user="$uid" --map-group="$gid" "$@"
' offline "$uid" "$gid" "$@"
