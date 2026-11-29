#!/bin/sh
# try.sh [--dev-root DIR] [--software] [--size WxH] [--audio] [--keep]
#        [victi-session options...]
#
# Shows the whole VictiDE session as one window of the Wayland session this
# runs in (niri, KWin, GNOME, ...): limen nested, metator with its window
# frames, switcher and overview, the shell's bar, notifications and
# launcher, the lock daemon, X11 through xwayland-satellite, and real
# programs: foot and a GTK program if installed (limen's test windows
# otherwise).
#
# Nothing of the desktop you are in is touched. The session gets a runtime
# directory, settings, data and state of its own under one temporary
# directory, and a D-Bus session bus of its own (a private dbus-daemon, for
# the notifications and the tray), all removed when it ends. Nothing is
# imported into your systemd user manager or your D-Bus, the portal is not
# started, and your sound server is left alone unless --audio is given.
#
# Run it from a terminal inside the graphical session, not over ssh: the
# window has to open on that session's display.
#
#   --dev-root DIR    take the programs from a source tree (DIR/limen/target/release/...,
#                     what `just try` passes); without it they are taken from bin/ next
#                     to this script (the staged tree of `just stage-try`)
#   --software        render with software Vulkan (lavapipe) instead of the GPU
#   --size WxH        the size of the window (and of VictiDE's screen) to ask for
#   --audio           let the session's programs and the bar's volume use the sound
#                     server of the desktop you are in (PipeWire / PulseAudio)
#   --keep            keep the temporary directory (settings, logs) afterwards
#
# Anything else goes to victi-session (victi-session --help), for example
# --lock-idle-after 30.
#
# Leave: close the window, or press Ctrl+C here.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
dev_root=""
keep=0
software=0
audio=0
size=""
while [ $# -gt 0 ]; do
    case "$1" in
        --dev-root) dev_root=$2; shift 2 ;;
        --keep|--keep-config) keep=1; shift ;;
        --software) software=1; shift ;;
        --audio) audio=1; shift ;;
        --size) size=$2; shift 2 ;;
        --size=*) size=${1#--size=}; shift ;;
        -h|--help) sed -n '2,34p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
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
case "$WAYLAND_DISPLAY" in
    /*) host=$WAYLAND_DISPLAY ;;
    *) host=$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY ;;
esac
[ -S "$host" ] || { echo "no Wayland display at $host" >&2; exit 1; }
case "$size" in
    ""|[0-9]*x[0-9]*) ;;
    *) echo "--size takes WIDTHxHEIGHT, for example 1600x900" >&2; exit 2 ;;
esac

# The programs: a source tree, or the staged tree this script is part of.
if [ -n "$dev_root" ]; then
    r=$(cd "$dev_root" && pwd)
    # This checkout's launcher (it may be a worktree with another name).
    session=$here/../launcher/target/release/victi-session
    stub=$r/limen/target/release/stub-client
    scenes=$r/victi-shell
    defaults=$r/victi-config/defaults
    desktop=$here/../data/defaults
    programs="--limen $r/limen/target/release/limen --metator $r/metator/target/release/metator
        --shell $r/victi-shell/supervisor/target/release/victi-shell
        --lock $r/victi-shell/lock/target/release/victi-lock
        --scaena $r/scaena/target/release/scaena --scenes $scenes"
    for p in $programs; do
        case "$p" in --*) ;; *) [ -e "$p" ] || { echo "missing: $p (run 'just build')" >&2; exit 1; } ;; esac
    done
else
    # victi-session finds the programs next to itself and the scenes in
    # ../share/victi/scenes, as in an installed prefix.
    session=$here/bin/victi-session
    stub=$here/bin/stub-client
    scenes=$here/share/victi/scenes
    defaults=$here/config
    desktop=""
    programs=""
fi
[ -x "$session" ] || { echo "missing: $session (run 'just build', or 'just stage-try')" >&2; exit 1; }

if [ "$software" -eq 1 ]; then
    lvp=/usr/share/vulkan/icd.d/lvp_icd.json
    [ -f "$lvp" ] || { echo "--software needs lavapipe ($lvp, package vulkan-swrast or mesa-vulkan-drivers)" >&2; exit 1; }
    export VK_ICD_FILENAMES="$lvp" LIBGL_ALWAYS_SOFTWARE=1
fi

# The desktop's runtime directory, for --audio.
outer_runtime=$XDG_RUNTIME_DIR

# One directory for everything of this session.
top=$(mktemp -d "${TMPDIR:-/tmp}/victi-try.XXXXXX")
chmod 700 "$top"
run=$top/run
config=$top/config
mkdir -p "$run" "$config" "$top/data" "$top/state"
chmod 700 "$run"

# Settings: victi-config's defaults with the session's own on top (the
# whole bar, the launcher and lock keys).
for f in "$defaults"/*.toml; do cp "$f" "$config/"; done
if [ -n "$desktop" ]; then
    for f in "$desktop"/*.toml; do cp "$f" "$config/"; done
fi
# The lock checks passwords with PAM. Its own service file is installed by
# `just install /usr`; until then the standard login service does the same.
# victi-session passes [lock] pam_service of shell.toml on to the lock daemon;
# the lock of Super+L is told in metator.toml.
if [ ! -f /etc/pam.d/victi-lock ]; then
    sed 's|^pam_service = "victi-lock"$|pam_service = "login"|' \
        "$config/shell.toml" > "$config/shell.toml.new"
    mv "$config/shell.toml.new" "$config/shell.toml"
    sed 's|^command = \["victi-lock"\]$|command = ["victi-lock", "--pam-service", "login"]|' \
        "$config/metator.toml" > "$config/metator.toml.new"
    mv "$config/metator.toml.new" "$config/metator.toml"
fi

session_pid=""
bus_pid=""
clients=""
status=0

# Every process of this session has XDG_RUNTIME_DIR=$run in its environment
# (programs the launcher started detached too); those are the only ones
# stopped here.
ours() {
    for e in /proc/[0-9]*/environ; do
        p=${e#/proc/}; p=${p%/environ}
        [ "$p" = "$$" ] && continue
        if { tr '\0' '\n' < "$e"; } 2>/dev/null | grep -qx "XDG_RUNTIME_DIR=$run"; then echo "$p"; fi
    done
}
cleanup() {
    trap - EXIT INT TERM HUP
    # shellcheck disable=SC2086
    [ -z "$clients" ] || kill $clients 2>/dev/null || true
    if [ -n "$session_pid" ] && kill -0 "$session_pid" 2>/dev/null; then
        kill -TERM "$session_pid" 2>/dev/null || true
        i=0
        while kill -0 "$session_pid" 2>/dev/null && [ "$i" -lt 100 ]; do sleep 0.1; i=$((i + 1)); done
    fi
    [ -z "$bus_pid" ] || kill -TERM "$bus_pid" 2>/dev/null || true
    left=$(ours)
    # shellcheck disable=SC2086
    [ -z "$left" ] || { kill -TERM $left 2>/dev/null || true; sleep 0.5; }
    left=$(ours)
    # shellcheck disable=SC2086
    [ -z "$left" ] || kill -KILL $left 2>/dev/null || true
    if [ "$status" -ne 0 ] && [ -f "$top/session.log" ]; then
        echo "--- the end of the session's log ---" >&2
        grep -v "frame rendered" "$top/session.log" | tail -n 30 >&2
    fi
    if [ "$keep" -eq 1 ]; then
        rm -rf "$run"
        echo "kept: $top (settings in config/, the log in session.log)"
    else
        rm -rf "$top"
    fi
}
trap cleanup EXIT
trap 'exit 130' INT TERM HUP

# The session's environment: its own runtime directory, data and state, no
# X display or socket of the desktop around it.
export XDG_RUNTIME_DIR="$run"
export XDG_DATA_HOME="$top/data" XDG_STATE_HOME="$top/state"
# The applications you have are still listed by the launcher.
export XDG_DATA_DIRS="${HOME:-/nonexistent}/.local/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
# GTK programs keep their settings in memory and look for no gvfs, portal
# or accessibility bus (there are none on the private bus).
export GSETTINGS_BACKEND=memory GIO_USE_VFS=local GVFS_DISABLE_FUSE=1 NO_AT_BRIDGE=1
export PLEAMAR_NO_PORTAL=1
unset DISPLAY WAYLAND_SOCKET DBUS_SESSION_BUS_ADDRESS
unset PIPEWIRE_RUNTIME_DIR PIPEWIRE_REMOTE PULSE_SERVER
if [ "$audio" -eq 1 ]; then
    export PIPEWIRE_RUNTIME_DIR="$outer_runtime"
    [ -S "$outer_runtime/pulse/native" ] && export PULSE_SERVER="unix:$outer_runtime/pulse/native"
fi
# The nested limen is a client of the desktop's display.
export WAYLAND_DISPLAY="$host"

# A session bus of the session's own: no services are activated on it.
if command -v dbus-daemon >/dev/null 2>&1; then
    cat > "$top/bus.conf" <<EOF
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>unix:path=$run/bus</listen>
  <auth>EXTERNAL</auth>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
EOF
    dbus-daemon --config-file="$top/bus.conf" --nofork --nopidfile > /dev/null 2>&1 &
    bus_pid=$!
    i=0
    while [ ! -S "$run/bus" ] && [ "$i" -lt 50 ]; do sleep 0.1; i=$((i + 1)); done
fi
if [ -S "$run/bus" ]; then
    export DBUS_SESSION_BUS_ADDRESS="unix:path=$run/bus"
else
    echo "no dbus-daemon: the session runs without notifications and tray" >&2
fi

socket=wayland-victi
[ -f /etc/pam.d/victi-lock ] && lock_key="Super+L" || lock_key="Super+L (your password, PAM service login)"

cat <<EOF
VictiDE opens as a window of this desktop.

  Ctrl+Alt+G           grab keyboard and pointer for VictiDE (Super keys reach it); again to release
  Super+Return         terminal (foot)             Super+D            launcher (type, Enter)
  Super+Q              close the window            ${lock_key}
  Super+Left/Right/Up/Down  focus                  Super+Shift+Left/Right  move the column
  Super+1 .. 9         workspace 1 .. 9            Super+Page_Up/Down  workspace above / below
  Super+Shift+Page_Up/Down  window to the workspace above / below
  Super+Space          tiling <-> stacking         Super+F            float the window
  Super+M              maximize                    Super+Shift+F      fullscreen
  Super+Tab            overview                    Alt+Tab            switch windows
  Super+N              notification centre         Super+B            the bar from the keyboard
  Super+drag           move (left button) / resize (right button)
  Leave: close the window, or Ctrl+C here.

  settings: $config (edits apply live; metator.toml has every key)
EOF

# The launcher's standard output carries limen's start-up lines (and the
# lock's); its log goes to a file, shown if the session fails.
size_arg=""
[ -z "$size" ] || size_arg="--size $size"
# shellcheck disable=SC2086
"$session" --backend nested --socket "$socket" --no-env-import \
    --only limen,metator,shell,lock --config-dir "$config" \
    $programs $size_arg "$@" > "$top/session.out" 2> "$top/session.log" &
session_pid=$!
echo "  log: $top/session.log"

# The clients come once limen serves and metator has bound.
i=0
until [ -S "$run/$socket" ] && [ -S "$run/metator-$socket.sock" ]; do
    if ! kill -0 "$session_pid" 2>/dev/null; then
        status=0; wait "$session_pid" || status=$?
        [ "$status" -ne 0 ] || status=1
        echo "the session ended before it came up" >&2
        exit "$status"
    fi
    i=$((i + 1))
    [ "$i" -lt 300 ] || { status=1; echo "the session did not come up within 30 s" >&2; exit 1; }
    sleep 0.1
done
# limen's X display, for X11 programs started from the windows below.
x_display=$(sed -n 's/^DISPLAY=//p' "$top/session.out" | tail -n 1)
if [ -n "$x_display" ]; then
    echo "  X11 programs: DISPLAY=$x_display"
    export DISPLAY="$x_display"
fi
# The programs started here see the session's own (metator msg, victi-shell msg).
links=$run/victi-session-$socket/bin
[ -d "$links" ] && export PATH="$links:$PATH"
client() {
    (cd "${HOME:-/}" && WAYLAND_DISPLAY=$socket exec "$@" > /dev/null 2>&1) &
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
    zenity) client zenity --info --title "GTK in VictiDE" --text "A GTK window inside VictiDE."; started=1 ;;
    *) client "$gtk"; started=1 ;;
esac
if [ "$started" -eq 0 ] && [ -x "$stub" ]; then
    client "$stub" --window showcase=000000 --pattern showcase
    client "$stub" --window stripes=000000 --pattern stripes
fi

# wait returns early when a signal is trapped; the launcher's own status
# is the one that counts.
while kill -0 "$session_pid" 2>/dev/null; do
    status=0
    wait "$session_pid" || status=$?
done
session_pid=""
exit "$status"
