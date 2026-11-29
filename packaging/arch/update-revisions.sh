#!/bin/sh
# Rewrite the _rev_* lines of PKGBUILD from the revisions victi-session records in repos/
# (the working set). Run from anywhere, inside victi-session's checkout.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
top=$(git -C "$here" rev-parse --show-toplevel)
for r in limen limen-protocols metator scaena victi-shell victi-portal victi-config; do
    rev=$(git -C "$top" ls-tree HEAD "repos/$r" | awk '$2 == "commit" { print $3 }')
    [ -n "$rev" ] || { echo "repos/$r is not recorded in HEAD" >&2; exit 1; }
    var=_rev_$(echo "$r" | tr - _)
    sed -i.bak "s/^$var=.*/$var=$rev/" "$here/PKGBUILD"
    echo "$var=$rev"
done
rm -f "$here/PKGBUILD.bak"
