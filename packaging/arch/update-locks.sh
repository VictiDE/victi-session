#!/bin/sh
# Write locks/NAME.lock for every program whose own Cargo.lock does not hold (a lock
# that is missing or stale for the path dependencies of the working set), so that the
# package builds with --locked whatever the repositories say.
#
#   update-locks.sh TREE
#
# TREE holds the eight repositories side by side at the revisions of PKGBUILD, as the
# PKGBUILD's sources do (a makepkg srcdir, or the output of make-source-tarball.sh).
# Needs the network (cargo fetch). A crate whose lock holds as it is gets no file (and a
# stale file of an earlier run is removed). Review the diff before committing: the
# versions chosen are the newest the registry offers today for what the lock lacks.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
tree=$(cd "$1" && pwd)
target=x86_64-unknown-linux-gnu
mkdir -p "$here/locks"
# limen-protocols and victi-init (libraries, tested by the packages' check()) and victi-config
# (a program) have no lock of their own: they are seeded from limen's, victi-portal's and
# metator's, last so those are final.
for c in limen metator scaena victi-shell/supervisor victi-shell/lock victi-shell/greeter victi-portal victi-session/launcher victi-session/compat/hypr victi-session/look victi-settings limen-protocols victi-config/init victi-config; do
    n=$(echo "$c" | tr / -)
    lock=$tree/$c/Cargo.lock
    if { [ "$c" = victi-config ] || [ "$c" = limen-protocols ] || [ "$c" = victi-config/init ]; } && [ ! -f "$lock" ]; then
        # The same crates as the other parts, at the versions their locks pin.
        from=metator; [ "$c" = limen-protocols ] && from=limen; [ "$c" = victi-config/init ] && from=victi-portal
        if [ -f "$here/locks/$from.lock" ]; then cp "$here/locks/$from.lock" "$lock"; else cp "$tree/$from/Cargo.lock" "$lock"; fi
        (cd "$tree/$c" && cargo fetch --target "$target")
        cp "$lock" "$here/locks/$n.lock"
        rm "$lock"
        echo "$n: seeded from $from"
        continue
    fi
    rm -f "$here/locks/$n.lock"
    cp "$lock" "$lock.orig"
    if (cd "$tree/$c" && cargo fetch --locked --target "$target" >/dev/null 2>&1); then
        echo "$n: holds"
    else
        (cd "$tree/$c" && cargo fetch --target "$target")
        cp "$lock" "$here/locks/$n.lock"
        echo "$n: stale, $(diff "$lock.orig" "$lock" | grep -c '^>') lines added"
    fi
    cp "$lock.orig" "$lock"; rm "$lock.orig"
done
