#!/bin/sh
# try.sh [--dev-root DIR] [--keep-config] [victi-session options...]
#
# Shows the whole VictiDE session as one window of the Wayland session this
# runs in (niri, KWin, GNOME, ...): limen nested, metator, the shell's bar,
# the lock daemon, X11 through xwayland-satellite, and real programs: foot
# and a GTK program if installed (limen's test windows otherwise).
# Nothing of the desktop you are in is touched: no settings of
# yours are read (a throwaway settings directory is made from the defaults),
# nothing is imported into your systemd user manager or D-Bus, and the
# portal is not started (it would take a name on your session bus).
#
# Run it from a terminal inside the graphical session, not over ssh: the
# window has to open on that session's display.
#
#   --dev-root DIR    take the programs from a source tree (DIR/limen/target/release/...,
#                     what `just try` passes); without it they are taken from bin/ next
#                     to this script (the staged tree of `just stage-try`)
#   --keep-config     keep the settings directory afterwards (its path is printed)
#
# Leave: close the window, or press Ctrl+C here.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
dev_root=""
keep=0
while [ $# -gt 0 ]; do
    case "$1" in
        --dev-root) dev_root=$2; shift 2 ;;
        --keep-config) keep=1; shift ;;
        -h|--help) sed -n '2,21p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) break ;;
    esac
done

[ -n "${WAYLAND_DISPLAY:-}" ] || {
    echo "try.sh opens the session as a window: run it from a terminal inside a" >&2
    echo "Wayland session (on a build host reached over ssh: from a terminal on" >&2
    echo "that machine's own desktop)." >&2
    exit 1
}
: "${XDG_RUNTIME_DIR:?XDG_RUNTIME_DIR is not set}"

if [ -n "$dev_root" ]; then
    r=$(cd "$dev_root" && pwd)
    # This checkout's launcher (it may be a worktree with another name).
    session=$here/../launcher/target/release/victi-session
    limen=$r/limen/target/release/limen
    stub=$r/limen/target/release/stub-client
    metator=$r/metator/target/release/metator
    shell=$r/victi-shell/supervisor/target/release/victi-shell
    lock=$r/victi-shell/lock/target/release/victi-lock
    scaena=$r/scaena/target/release/scaena
    scenes=$r/victi-shell
    defaults=$r/victi-config/defaults
else
    session=$here/bin/victi-session
    limen=$here/bin/limen
    stub=$here/bin/stub-client
    metator=$here/bin/metator
    shell=$here/bin/victi-shell
    lock=$here/bin/victi-lock
    scaena=$here/bin/scaena
    scenes=$here/share/victi/scenes
    defaults=$here/config
fi
for p in "$session" "$limen" "$metator" "$shell" "$scaena"; do
    [ -x "$p" ] || { echo "missing: $p (run 'just build', or 'just stage-try')" >&2; exit 1; }
done

config=$(mktemp -d "${TMPDIR:-/tmp}/victi-try-config.XXXXXX")
for f in victi metator limen shell; do
    [ -f "$defaults/$f.toml" ] && cp "$defaults/$f.toml" "$config/"
done

socket=victi-try-$$
# The lock checks passwords with PAM. Its own service file is installed by
# `just install /usr`; until then the standard login service does the same.
lock_args=""
[ -f /etc/pam.d/victi-lock ] || lock_args="--lock-arg --pam-service --lock-arg login"

cat <<EOF
VictiDE opens as a window of this desktop.

  Ctrl+Alt+G        grab the keyboard and pointer for VictiDE (Super keys reach it), and release
  Super+Return      a terminal (foot)          Super+Q      close the window
  Super+Left/Right  focus left / right         Super+Space  tiling <-> stacking
  Super+Page_Down/Up  next / previous workspace
  Leave: close the window, or Ctrl+C here.

  settings: $config (the defaults; edits apply live)
EOF

# The launcher's standard output carries limen's start-up lines (and the
# lock's); its log stays on this terminal.
# shellcheck disable=SC2086
"$session" --backend nested --socket "$socket" --no-env-import \
    --only limen,metator,shell,lock \
    --limen "$limen" --metator "$metator" --shell "$shell" --lock "$lock" \
    --scaena "$scaena" --scenes "$scenes" --config-dir "$config" \
    $lock_args "$@" > "$config/session.out" &
launcher=$!
clients=""
cleanup() {
    # shellcheck disable=SC2086
    [ -z "$clients" ] || kill $clients 2>/dev/null || true
    if [ "$keep" -eq 1 ]; then echo "settings kept in $config"; else rm -rf "$config"; fi
}
trap 'kill -TERM $launcher 2>/dev/null || true' INT TERM

# The clients come once limen serves and metator has bound.
i=0
until [ -S "$XDG_RUNTIME_DIR/$socket" ] && [ -S "$XDG_RUNTIME_DIR/metator-$socket.sock" ]; do
    if ! kill -0 "$launcher" 2>/dev/null; then
        status=0; wait "$launcher" || status=$?
        cleanup; exit "$status"
    fi
    i=$((i + 1))
    [ "$i" -lt 300 ] || { echo "the session did not come up" >&2; kill -TERM "$launcher"; wait "$launcher" || true; cleanup; exit 1; }
    sleep 0.1
done
unset WAYLAND_SOCKET DISPLAY
# limen's X display, for X11 programs started from the windows below.
x_display=$(sed -n 's/^DISPLAY=//p' "$config/session.out" | tail -n 1)
if [ -n "$x_display" ]; then
    echo "  X11 programs: DISPLAY=$x_display"
    export DISPLAY="$x_display"
fi
client() {
    WAYLAND_DISPLAY=$socket "$@" >/dev/null 2>&1 &
    clients="$clients $!"
}
# Real programs: a terminal and a GTK program, whichever are installed;
# limen's test windows only if neither is.
started=0
if command -v foot >/dev/null 2>&1; then
    client foot
    started=1
fi
gtk=""
for app in gtk4-widget-factory gtk4-demo gnome-text-editor gnome-calculator zenity; do
    if command -v "$app" >/dev/null 2>&1; then gtk=$app; break; fi
done
case "$gtk" in
    "") ;;
    zenity) client zenity --info --title VictiDE --text "A GTK window inside VictiDE."; started=1 ;;
    *) client "$gtk"; started=1 ;;
esac
if [ "$started" -eq 0 ] && [ -x "$stub" ]; then
    client "$stub" --window showcase=000000 --pattern showcase
    client "$stub" --window stripes=000000 --pattern stripes
fi

# wait returns early when a signal is trapped; the launcher's own status
# is the one that counts.
status=0
while kill -0 "$launcher" 2>/dev/null; do
    status=0
    wait "$launcher" || status=$?
done
cleanup
exit "$status"
