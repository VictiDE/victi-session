#!/bin/sh
# build/check-init-calls.sh ROOT [NAME=PATH]...
#
# The rule of docs/init-systems.md: no part of VictiDE talks to the init
# system, the service manager or the login manager directly; victi-init
# (victi-config/init/) is the one place that does. This searches every
# repository of the working set under ROOT (NAME=PATH puts a checkout
# elsewhere in a repository's place, e.g. a worktree) for the tools and
# D-Bus names of those systems, and every Cargo.lock for crates that link
# libsystemd, and fails on any hit that build/init-calls.allow does not
# allow. Documentation (*.md) is not searched: it may describe systemd.
set -eu
[ $# -ge 1 ] || { echo "usage: build/check-init-calls.sh ROOT [NAME=PATH]..." >&2; exit 2; }
root=$1; shift
here=$(cd "$(dirname "$0")/.." && pwd)
allow="$here/build/init-calls.allow"
pattern='systemctl|loginctl|systemd-run|busctl|org\.freedesktop\.login1|org\.freedesktop\.systemd1'
crates='^name = "(libsystemd|libsystemd-sys|systemd|sd-notify|sd-journal|systemd-journal-logger|tracing-journald)"$'

where() {
    for o in "$@"; do
        case "$o" in "$name="*) echo "${o#*=}"; return ;; esac
    done
    if [ "$name" = victi-session ]; then echo "$here"; else echo "$root/$name"; fi
}

hits=$(mktemp)
trap 'rm -f "$hits"' EXIT
for name in limen limen-protocols metator scaena victi-shell victi-portal victi-config victi-settings victi-session; do
    dir=$(where "$@")
    [ -d "$dir" ] || { echo "check-init-calls: no $name at $dir: not searched"; continue; }
    # Tracked and new files alike; the crate itself is the one place allowed.
    git -C "$dir" grep -n -I -E --untracked "$pattern" -- . ':!*.md' ':!*Cargo.lock' \
        | sed "s|^|$name/|" | grep -v -E '^victi-config/init/(src|tests)/' >> "$hits" || true
    git -C "$dir" grep -n -E --untracked "$crates" -- '*Cargo.lock' \
        | sed "s|^|$name/|;s|\$| (links libsystemd)|" >> "$hits" || true
done

# An allow line: PATH|TEXT|REASON. PATH is a file, or a directory ending in
# `/`; TEXT is `*` (every hit in it) or text the line must contain.
bad=0
while IFS= read -r hit; do
    file=${hit%%:*}
    rest=${hit#*:}
    line=${rest#*:}
    ok=0
    while IFS='|' read -r path text reason; do
        case "$path" in '' | '#'*) continue ;; esac
        case "$path" in
            */) case "$file" in "$path"*) ;; *) continue ;; esac ;;
            *) [ "$file" = "$path" ] || continue ;;
        esac
        if [ "$text" = '*' ]; then ok=1; break; fi
        case "$line" in *"$text"*) ok=1; break ;; esac
    done < "$allow"
    if [ $ok -eq 0 ]; then
        echo "$hit"
        bad=1
    fi
done < "$hits"
if [ $bad -ne 0 ]; then
    echo "check-init-calls: the lines above talk to the init system or the login manager directly;"
    echo "go through victi-init (victi-config/init/), or add a reason to build/init-calls.allow"
    exit 1
fi
echo "check-init-calls: no part talks to the init system or the login manager but victi-init"
