#!/bin/sh
# dev/setup.sh [--dry-run]
# Clones every VictiDE repository next to this one if it is missing, so that
# the side-by-side layout (../limen, ../metator, ...) exists. Existing
# directories are left alone, so it is safe to run again.
#
# victi-settings (the settings window) has no remote yet: it is not cloned,
# and a missing ../victi-settings is reported, not an error. Put a checkout of
# it next to this one by hand when you want it.
#
#   VICTI_GIT_BASE   where the repositories come from
#                    (default: https://github.com/VictiDE)
set -eu

repos="limen limen-protocols metator scaena victi-shell victi-portal victi-config"
# Listed, but not cloned: there is nothing to clone it from yet.
local_only="victi-settings"
base=${VICTI_GIT_BASE:-https://github.com/VictiDE}
dry_run=0

case "${1:-}" in
    "") ;;
    --dry-run) dry_run=1 ;;
    -h|--help)
        echo "usage: dev/setup.sh [--dry-run]"
        exit 0 ;;
    *)
        echo "usage: dev/setup.sh [--dry-run]" >&2
        exit 2 ;;
esac

here=$(cd "$(dirname "$0")/.." && pwd)
parent=$(dirname "$here")
echo "repositories go in $parent"

cloned=0 present=0 failed=0
for name in $repos; do
    target="$parent/$name"
    if [ -e "$target" ]; then
        echo "present  $name"
        present=$((present + 1))
    elif [ "$dry_run" -eq 1 ]; then
        echo "would clone  $base/$name.git -> $target"
        cloned=$((cloned + 1))
    elif git clone "$base/$name.git" "$target"; then
        echo "cloned   $name"
        cloned=$((cloned + 1))
    else
        echo "FAILED   $name" >&2
        failed=$((failed + 1))
    fi
done

for name in $local_only; do
    if [ -e "$parent/$name" ]; then
        echo "present  $name"
    else
        echo "skipped  $name (no remote yet: put a checkout at $parent/$name by hand)"
    fi
done

if [ "$dry_run" -eq 1 ]; then
    echo "dry run: $cloned to clone, $present already present"
else
    echo "done: $cloned cloned, $present already present, $failed failed"
fi
[ "$failed" -eq 0 ]
