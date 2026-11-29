#!/bin/bash
# Run the whole session from extracted packages, headless, without installing anything.
#
#   smoke-test.sh ROOT [OUTDIR]
#
# ROOT is a directory the packages were extracted into (verify.sh DIR does that, as
# DIR/root). The session is victi-session from ROOT/usr/bin with limen's headless
# backend on software Vulkan (lavapipe), a private runtime directory, a dead session
# bus and system bus (nothing of the desktop it runs on is touched: no X11, no lock
# inhibitor, no environment import), and ROOT/usr/share in XDG_DATA_DIRS. It then asks
# limen's debug socket whether the bar is up, starts `foot` through metator and checks
# that it is tiled with a frame, and saves state.json and screenshot.png in OUTDIR.
# Needs: python3, foot, a Vulkan loader and lavapipe (VK_ICD_FILENAMES to override).
set -u
root=$(cd "$1" && pwd)
out=${2:-$PWD}
mkdir -p "$out"
out=$(cd "$out" && pwd)
icd=${VK_ICD_FILENAMES:-/usr/share/vulkan/icd.d/lvp_icd.json}
[ -x "$root/usr/bin/victi-session" ] || { echo "no $root/usr/bin/victi-session" >&2; exit 2; }
rt=$(mktemp -d /tmp/victi-smoke.XXXXXX)
chmod 700 "$rt"
mkdir -p "$rt/run" "$rt/home/.config" "$rt/home/.local/share"
chmod 700 "$rt/run"
pid=
cleanup() {
    # Only the launcher we started, by pid: it stops its parts (process groups) itself.
    if [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null; then
        kill -TERM "$pid" 2>/dev/null
        for _ in $(seq 1 100); do kill -0 "$pid" 2>/dev/null || break; sleep 0.1; done
        kill -0 "$pid" 2>/dev/null && { echo "launcher did not end; killing $pid"; kill -KILL "$pid"; }
    fi
    cp "$rt/session.log" "$out/session.log" 2>/dev/null
    rm -rf "$rt"
}
trap cleanup EXIT

env -i PATH=/usr/bin:/bin HOME="$rt/home" USER=smoke LANG=C.UTF-8 \
    XDG_RUNTIME_DIR="$rt/run" XDG_CONFIG_HOME="$rt/home/.config" XDG_DATA_HOME="$rt/home/.local/share" \
    XDG_DATA_DIRS="$root/usr/share:/usr/share" \
    DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent/bus DBUS_SYSTEM_BUS_ADDRESS=unix:path=/nonexistent/system_bus \
    VK_ICD_FILENAMES="$icd" \
    "$root/usr/bin/victi-session" --backend headless --size 1280x720 --socket smoke \
        --no-env-import --no-xwayland --lock-arg --no-lock-before-sleep \
        --limen-arg --debug-socket --limen-arg dbg \
    > "$rt/session.log" 2>&1 < /dev/null &
pid=$!
echo "launcher pid $pid, runtime $rt"

limen_env=(env -i PATH=/usr/bin:/bin XDG_RUNTIME_DIR="$rt/run")
dbg() { "${limen_env[@]}" "$root/usr/bin/limen" debug dbg "$@"; }
check() { python3 -I - "$@"; }

# 1. the bar
for _ in $(seq 1 150); do
    s=$(dbg state 2>/dev/null) && echo "$s" | python3 -I -c '
import json,sys
s=json.load(sys.stdin)
sys.exit(0 if any(str(l.get("namespace","")).startswith("victi-bar-") and l.get("mapped") for l in s["layers"]) else 1)' && break
    sleep 0.5
done
dbg state > "$out/state-bar.json" 2>/dev/null || { echo "FAIL: limen's debug socket never answered"; tail -20 "$rt/session.log"; exit 1; }
check "$out/state-bar.json" <<'PY' || { echo "FAIL: no bar"; tail -30 "$rt/session.log"; exit 1; }
import json,sys
s=json.load(open(sys.argv[1]))
bars=[l for l in s["layers"] if str(l.get("namespace","")).startswith("victi-bar-") and l.get("mapped")]
print("bar:", bars[0]["namespace"], "rect", bars[0]["rect"], "layer", bars[0].get("layer"), "exclusive_zone", bars[0].get("exclusive_zone"))
print("usable area:", s["outputs"][0].get("usable_area"))
sys.exit(0 if bars else 1)
PY

# 2. a window: foot, started by metator (its `action spawn`), gets a tile and a frame
"${limen_env[@]}" METATOR_SOCKET="$rt/run/metator-smoke.sock" "$root/usr/bin/metator" msg action spawn foot \
    > "$out/spawn.log" 2>&1 || { echo "FAIL: metator msg action spawn foot"; cat "$out/spawn.log"; }
ok=0
for _ in $(seq 1 120); do
    s=$(dbg state 2>/dev/null) && echo "$s" | python3 -I -c '
import json,sys
s=json.load(sys.stdin)
w=[w for w in s["windows"] if w.get("app_id")=="foot" and w.get("visible")]
sys.exit(0 if w and w[0].get("decorations") and s.get("settled") else 1)' && { ok=1; break; }
    sleep 0.5
done
dbg state > "$out/state.json"
dbg screenshot "$out/screenshot.png" > /dev/null
check "$out/state.json" <<'PY'
import json,sys
s=json.load(open(sys.argv[1]))
ws=[w for w in s["windows"] if w.get("app_id")=="foot"]
bad=0
if not ws: print("FAIL: no foot window"); sys.exit(1)
w=ws[0]
print("foot window: rect", w["rect"], "visible", w.get("visible"), "focused", w.get("focused"), "decorations", len(w.get("decorations") or []))
if not w.get("decorations"): print("FAIL: no frame (decoration) on the window"); bad=1
u=s["outputs"][0].get("usable_area")
if u:
    x,y,ww,hh=w["rect"]
    if y < u[1]-1 or x < u[0]-1 or x+ww > u[0]+u[2]+1 or y+hh > u[1]+u[3]+1: print("FAIL: window outside the usable area", u); bad=1
    else: print("window inside the usable area", u)
print("shells:", [x.get("kind") or x.get("namespace") for x in s.get("shells", [])])
print("wm bound:", s.get("wm"))
sys.exit(bad)
PY
rc=$?
# 3. the greeter, only as far as it can go without greetd: usage, and a clean refusal
echo "--- victi-greeter without greetd"
"${limen_env[@]}" "$root/usr/bin/victi-greeter" --help > "$out/greeter-help.txt" 2>&1 \
    && echo "victi-greeter --help: ok ($(head -1 "$out/greeter-help.txt"))" || { echo "FAIL: victi-greeter --help"; rc=1; }
"${limen_env[@]}" "$root/usr/bin/victi-greeter-session" --help > /dev/null 2>&1 \
    && echo "victi-greeter-session --help: ok" || { echo "FAIL: victi-greeter-session --help"; rc=1; }
g=$("${limen_env[@]}" timeout 10 "$root/usr/bin/victi-greeter" 2>&1 < /dev/null); gr=$?
if [ $gr -ne 0 ] && [ $gr -lt 124 ] && echo "$g" | grep -q GREETD_SOCK; then
    echo "victi-greeter without GREETD_SOCK: exit $gr, says: $g"
else
    echo "FAIL: victi-greeter without GREETD_SOCK: exit $gr: $g"; rc=1
fi
[ -f "$root/usr/share/victi/scenes/greeter/greeter.scn" ] && [ -f "$root/usr/share/victi/scenes/greeter/backdrop.wgsl" ] \
    && echo "greeter scene and backdrop.wgsl installed" || { echo "FAIL: greeter scene files"; rc=1; }
echo "--- the parts the launcher started"
grep -E "started|starting|ready|not found|skipped|given up" "$rt/session.log" | head -20
[ $ok = 1 ] && [ $rc = 0 ] && echo "smoke test: passed (screenshot $out/screenshot.png)" || { echo "smoke test: FAILED"; tail -40 "$rt/session.log"; exit 1; }
