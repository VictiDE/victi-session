#!/bin/sh
# tests/compat/bars-headless.sh BIN [OUT]
#
# Bars and taskbars of other projects on VictiDE, against headless limen and
# metator with ten fixed workspaces: what limen's stub client sees through
# the standard protocols (`stub-client --watch`: wlr-foreign-toplevel-
# management, ext-workspace-v1, limen_pointer_position_v1), and what a
# pleamar shell's scene reads from scaena's `window` and `workspaces`
# services (tests/compat/bars.plm, read back with `describe`). BIN holds
# limen, stub-client, metator and scaena. Needs jq and socat. Prints one line per
# check; fails if any failed.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
bin=$(cd "${1:?usage: bars-headless.sh BIN [OUT]}" && pwd)
out=${2:-$(mktemp -d "${TMPDIR:-/tmp}/bars-headless.XXXXXX")}
mkdir -p "$out"; out=$(cd "$out" && pwd)
run="$out/run"; rm -rf "$run"; mkdir -m 0700 "$run"
export XDG_RUNTIME_DIR="$run" XDG_CONFIG_HOME="$out/config"
export DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent
export VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json
unset WAYLAND_DISPLAY DISPLAY HYPRLAND_INSTANCE_SIGNATURE 2> /dev/null || true
mkdir -p "$out/config/victi"
printf 'version = 1\n[fixed_workspaces]\ncount = 10\n' > "$out/config/victi/metator.toml"
pids=""
cleanup() { for p in $pids; do kill "$p" 2> /dev/null || true; done; }
trap cleanup EXIT INT TERM
failed=0
check() { # check WHAT COMMAND...: the command's status
    what=$1; shift
    if "$@" > /dev/null 2>&1; then echo "ok    $what"; else echo "FAIL  $what"; failed=$((failed + 1)); fi
}
wait_for() { i=0; while [ ! -S "$1" ]; do i=$((i + 1)); [ $i -lt 200 ] || { echo "FAIL  $1 never came"; exit 1; }; sleep 0.1; done; }
until_true() { i=0; until "$@" > /dev/null 2>&1; do i=$((i + 1)); [ $i -lt 100 ] || return 1; sleep 0.1; done; }

"$bin/limen" --backend headless --socket "$run/w" --size 1280x720 --scale 1 --debug-socket "$run/dbg" > "$out/limen.log" 2>&1 &
pids="$pids $!"; wait_for "$run/w"
WAYLAND_DISPLAY=w-wm "$bin/metator" --no-scenes > "$out/metator.log" 2>&1 &
pids="$pids $!"; wait_for "$run/metator-w.sock"
export WAYLAND_DISPLAY=w
msg() { "$bin/metator" msg "$@"; }

"$bin/stub-client" --watch toplevels,workspaces,pointer > "$out/watch.log" 2>&1 &
pids="$pids $!"
"$bin/stub-client" --window red=c02020 > "$out/red.log" 2>&1 &
pids="$pids $!"
"$bin/stub-client" --window blue=2020c0 > "$out/blue.log" 2>&1 &
pids="$pids $!"
until_true sh -c "\"$bin/metator\" msg state | jq -e '.state.windows | length == 2'" || true

check "metator: ten fixed workspaces, numbered" sh -c "\"$bin/metator\" msg state | jq -e '.state.fixed_workspaces == 10 and ([.state.outputs[0].workspaces[].index] == [1,2,3,4,5,6,7,8,9,10])'"
check "a taskbar sees both windows" sh -c "grep -q 'app_id red' '$out/watch.log' && grep -q 'app_id blue' '$out/watch.log'"
check "a taskbar sees a window activated" grep -q "state \[\"activated\"\]" "$out/watch.log"
check "a bar sees ten workspaces in one group" sh -c "[ \$(grep -c ' name ' '$out/watch.log') -ge 10 ] && grep -q '^group [0-9]* output HEADLESS-1' '$out/watch.log'"
check "a bar sees workspace ids that last" grep -q " id number-3$" "$out/watch.log"
check "the pointer watch has the outputs" grep -q "^pointer-output HEADLESS-1 0 0 1280 720" "$out/watch.log"

# A window minimized as a taskbar sees it, back with focus-window.
red=$(msg state | jq -r '.state.windows[] | select(.app_id == "red") | .id')
msg action minimize-window "$red" > /dev/null
check "a taskbar sees the minimized state" until_true grep -q "state \[\"minimized\"\]" "$out/watch.log"
msg action focus-window "$red" > /dev/null
# Workspace 3 shown: a bar hears it active.
msg action focus-workspace 3 > /dev/null
check "metator shows workspace 3" until_true sh -c "\"$bin/metator\" msg state | jq -e '.state.outputs[0].workspaces[] | select(.active) | .index == 3'"
three=$(sed -n 's/^workspace \([0-9]*\) name 3$/\1/p' "$out/watch.log" | head -1)
echo "pointer 1250 700" | socat -t1 - "UNIX-CONNECT:$run/dbg" > /dev/null 2>&1 || true
check "the pointer watch hears a move" until_true grep -q "^pointer 1250 700 HEADLESS-1 1250 700$" "$out/watch.log"
check "a bar hears workspace 3 active" until_true grep -q "^workspace $three state 1$" "$out/watch.log"
msg action focus-workspace 1 > /dev/null

# A pleamar shell's scene: scaena's window and workspaces services.
"$bin/scaena" --scene "$here/bars.plm" > "$out/scene.log" 2>&1 &
pids="$pids $!"
until_true sh -c "\"$bin/scaena\" --say bars describe | grep -q blue" || true
"$bin/scaena" --say bars describe > "$out/describe.txt" 2>&1 || true
check "the window service lists both windows" sh -c "grep -q red '$out/describe.txt' && grep -q blue '$out/describe.txt'"
check "the workspaces service lists the numbered ones" sh -c "grep -qw 10 '$out/describe.txt' && grep -qw 3 '$out/describe.txt'"
echo "pointer 1270 710" | socat -t1 - "UNIX-CONNECT:$run/dbg" > /dev/null 2>&1 || true
sleep 2
cx=$("$bin/scaena" --say bars "get cx" 2>/dev/null || echo 0)
echo "      cursor.x in the scene: $cx"
check "cursor.x follows the pointer away from the scene" sh -c "awk 'BEGIN { exit !($cx > 400) }'"

echo "checks failed: $failed (logs in $out)"
[ "$failed" -eq 0 ]
