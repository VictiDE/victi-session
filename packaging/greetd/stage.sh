#!/bin/sh
# stage.sh [--dry-run] [--prefix DIR] [--revision TEXT] FROM
# stage.sh [--dry-run] [--prefix DIR] --remove
#
# Puts a build of victi-greeter where greetd can run it without a package:
# PREFIX/bin/victi-greeter and victi-greeter-session, the scene in
# PREFIX/share/victi/scenes/greeter and the shell's scene library it imports
# in PREFIX/share/victi/scenes/lib (default PREFIX: /opt/victi-greeter).
# limen stays the installed one (/usr/bin/limen; prepare.sh --prefix PREFIX
# names it). The release binaries find their scene next to themselves
# (PREFIX/share/victi/scenes). Nothing outside PREFIX is touched; --remove
# deletes PREFIX again (only a PREFIX this script made).
#
# FROM is a victi-shell checkout with `cargo build --release` done in
# greeter/ (greeter/target/release/...), or a tree laid out like PREFIX
# (its REVISION, if any, is kept).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source-path=SCRIPTDIR source=lib.sh
. "$here/lib.sh"

prefix=/opt/victi-greeter revision='' remove=0 from=''
while [ $# -gt 0 ]; do
    case $1 in
        --dry-run) DRY=1; shift ;;
        --prefix) [ $# -ge 2 ] || die "--prefix needs a directory"; prefix=${2%/}; shift 2 ;;
        --revision) [ $# -ge 2 ] || die "--revision needs a text"; revision=$2; shift 2 ;;
        --remove) remove=1; shift ;;
        -h | --help) sed -n '2,16p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        -*) die "unknown argument '$1' (see --help)" ;;
        *) from=$1; shift ;;
    esac
done
need_root
case $prefix in /usr | /usr/* | / | '') die "--prefix $prefix: that is the package's place; stage.sh only fills a directory of its own (default /opt/victi-greeter)" ;; esac
marker="$prefix/.victi-greetd-kit-stage"

if [ "$remove" = 1 ]; then
    if [ ! -e "$prefix" ]; then say "nothing to remove: no $prefix"; exit 0; fi
    [ -f "$marker" ] || die "$prefix was not made by stage.sh (no $marker): not removing it"
    if grep -q "$prefix/bin/victi-greeter-session" /etc/greetd/config.toml 2>/dev/null; then
        warn "/etc/greetd/config.toml still runs $prefix/bin/victi-greeter-session"
    fi
    run rm -rf "$prefix"
    exit 0
fi

[ -n "$from" ] || die "FROM is missing (see --help)"
if [ -f "$from/greeter/Cargo.toml" ]; then
    bin="$from/greeter/target/release"
    scene="$from/greeter"
    lib="$from/lib"
elif [ -x "$from/bin/victi-greeter" ]; then
    bin="$from/bin"
    scene="$from/share/victi/scenes/greeter"
    lib="$from/share/victi/scenes/lib"
else
    die "$from is neither a victi-shell checkout nor a staged tree"
fi
for f in "$bin/victi-greeter" "$bin/victi-greeter-session"; do
    [ -x "$f" ] || die "no $f (cargo build --release in greeter/ first)"
done
for f in "$scene/greeter.scn" "$scene/backdrop.wgsl" "$lib/tokens.scn"; do
    [ -f "$f" ] || die "no $f"
done
"$bin/victi-greeter" --help 2>/dev/null | grep -q -- --login-shell ||
    die "$bin/victi-greeter has no --login-shell: it is older than the greetd branch"
if [ -z "$revision" ] && [ -f "$from/REVISION" ]; then
    revision=$(head -1 "$from/REVISION")
fi
if [ -z "$revision" ] && [ -d "$from/.git" ] && have git; then
    revision="victi-shell $(git -C "$from" rev-parse HEAD 2>/dev/null || echo '?')$(git -C "$from" diff --quiet HEAD 2>/dev/null || echo ' (with local changes)')"
fi

say "stage.sh: $from -> $prefix$([ "$DRY" = 1 ] && echo ' (dry run)')"
run install -d -m 0755 "$prefix/bin" "$prefix/share/victi/scenes/greeter" "$prefix/share/victi/scenes/lib"
run install -m 0755 "$bin/victi-greeter" "$bin/victi-greeter-session" "$prefix/bin/"
run install -m 0644 "$scene/greeter.scn" "$scene/backdrop.wgsl" "$prefix/share/victi/scenes/greeter/"
# shellcheck disable=SC2046
run install -m 0644 $(find "$lib" -maxdepth 1 -name '*.scn' | sort) "$prefix/share/victi/scenes/lib/"
if [ "$DRY" = 1 ]; then
    say "would write $prefix/REVISION (${revision:-unknown}) and $marker"
else
    printf '%s\nstaged %s from %s\n' "${revision:-unknown}" "$(date '+%F %T %z')" "$from" > "$prefix/REVISION"
    printf 'made by victi-session packaging/greetd/stage.sh; stage.sh --remove deletes this directory\n' > "$marker"
    say "wrote $prefix/REVISION: $(head -1 "$prefix/REVISION")"
    "$prefix/bin/victi-greeter" --version
fi
say "Next: prepare.sh --prefix $prefix ..."
