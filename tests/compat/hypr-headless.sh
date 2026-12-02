#!/bin/sh
# tests/compat/hypr-headless.sh BIN [OUT]
#
# victi-hypr against the real thing: headless limen + metator, a stub window,
# then `hyprctl` (victi-hypr by that name) and Hyprland's two sockets
# (`victi-hypr serve`) checked: the queries' JSON, the dispatchers' effect on
# metator's state, and the events a window, a workspace switch and a close
# make. BIN holds limen, stub-client, metator and victi-hypr. Needs socat and
# jq. Prints one line per check; fails if any failed.
set -eu
bin=$(cd "${1:?usage: hypr-headless.sh BIN [OUT]}" && pwd)
out=${2:-$(mktemp -d "${TMPDIR:-/tmp}/hypr-headless.XXXXXX")}
mkdir -p "$out"; out=$(cd "$out" && pwd)
run="$out/run"; rm -rf "$run"; mkdir -m 0700 "$run"
export XDG_RUNTIME_DIR="$run" XDG_CONFIG_HOME="$out/config"
export DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent
export VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json
unset WAYLAND_DISPLAY DISPLAY 2> /dev/null || true
pids=""
cleanup() { for p in $pids; do kill "$p" 2> /dev/null || true; done; }
trap cleanup EXIT INT TERM
failed=0
check() { # check WHAT COMMAND...: the command's status
    what=$1; shift
    if "$@" > /dev/null 2>&1; then echo "ok    $what"; else echo "FAIL  $what"; failed=$((failed + 1)); fi
}
wait_for() { i=0; while [ ! -S "$1" ]; do i=$((i + 1)); [ $i -lt 200 ] || { echo "FAIL  $1 never came"; exit 1; }; sleep 0.1; done; }

"$bin/limen" --backend headless --socket "$run/w" --size 1280x720 --scale 1 > "$out/limen.log" 2>&1 &
pids="$pids $!"; wait_for "$run/w"
WAYLAND_DISPLAY=w-wm "$bin/metator" --no-scenes > "$out/metator.log" 2>&1 &
pids="$pids $!"; wait_for "$run/metator-w.sock"
export WAYLAND_DISPLAY=w HYPRLAND_INSTANCE_SIGNATURE=victi-test
"$bin/victi-hypr" serve > "$out/serve.log" 2>&1 &
pids="$pids $!"; wait_for "$run/hypr/victi-test/.socket2.sock"
socat -u "UNIX-CONNECT:$run/hypr/victi-test/.socket2.sock" - > "$out/events.log" 2>&1 &
pids="$pids $!"
mkdir -p "$out/bin"; ln -sf "$bin/victi-hypr" "$out/bin/hyprctl"
hyprctl() { "$out/bin/hyprctl" "$@"; }

"$bin/stub-client" --window red=c02020 > "$out/stub.log" 2>&1 &
pids="$pids $!"
i=0; until hyprctl clients -j | jq -e 'length == 1' > /dev/null 2>&1; do i=$((i + 1)); [ $i -lt 100 ] || break; sleep 0.1; done

check "monitors -j: one monitor, 1280 wide, focused" sh -c "\"$out/bin/hyprctl\" monitors -j | jq -e '.[0].width == 1280 and .[0].focused == true and .[0].activeWorkspace.id == 1'"
check "clients -j: the stub, its class, workspace 1, focused first" sh -c "\"$out/bin/hyprctl\" clients -j | jq -e '.[0].class == \"red\" and .[0].workspace.id == 1 and .[0].focusHistoryID == 0 and (.[0].address | startswith(\"0x\"))'"
check "activewindow -j is the stub" sh -c "\"$out/bin/hyprctl\" activewindow -j | jq -e '.class == \"red\"'"
check "workspaces -j: workspace 1 with one window" sh -c "\"$out/bin/hyprctl\" workspaces -j | jq -e 'map(select(.id == 1))[0].windows == 1'"
check "clients (text): Window ADDR -> TITLE" sh -c "\"$out/bin/hyprctl\" clients | grep -q '^Window [0-9a-f]* -> '"
check "the request socket answers j/monitors" sh -c "printf 'j/monitors' | socat -t2 - UNIX-CONNECT:$run/hypr/victi-test/.socket.sock | jq -e 'length == 1'"
check "the request socket answers j/activeworkspace" sh -c "printf 'j/activeworkspace' | socat -t2 - UNIX-CONNECT:$run/hypr/victi-test/.socket.sock | jq -e '.id == 1'"

hyprctl dispatch 'hl.dsp.focus({ workspace = 2 })' > /dev/null
sleep 0.5
check "dispatch focus workspace 2: metator shows workspace 2" sh -c "\"$bin/metator\" msg state | jq -e '.state.outputs[0].workspaces[] | select(.active) | .index == 2'"
hyprctl dispatch workspace 1 > /dev/null
sleep 0.5
check "dispatch workspace 1: back" sh -c "\"$bin/metator\" msg state | jq -e '.state.outputs[0].workspaces[] | select(.active) | .index == 1'"
addr=$(hyprctl clients -j | jq -r '.[0].address')
check "dispatch closewindow by address" hyprctl dispatch closewindow "address:$addr"
i=0; until [ "$(hyprctl clients -j | jq length)" = 0 ]; do i=$((i + 1)); [ $i -lt 50 ] || break; sleep 0.1; done
check "the stub closed" sh -c "\"$out/bin/hyprctl\" clients -j | jq -e 'length == 0'"
check "cursorpos answers where the pointer was at metator's last update" sh -c "\"$out/bin/hyprctl\" cursorpos | grep -qE '^-?[0-9]+, -?[0-9]+$'"
sleep 0.5
bare=${addr#0x}
for e in "openwindow>>$bare," "activewindowv2>>$bare" "workspace>>2" "workspacev2>>2,2" "workspace>>1" "closewindow>>$bare"; do
    check "event $e" grep -qF "$e" "$out/events.log"
done
echo "checks failed: $failed (logs in $out)"
[ "$failed" -eq 0 ]
