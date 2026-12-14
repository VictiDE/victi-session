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
# that it is tiled with a frame, opens and closes the launcher, takes a screenshot of the
# output with the shell's tool (into a scratch pictures folder), opens victi-settings on
# its Appearance page, asks metator's socket for its state and a layout, and checks
# `victi-config check` on the default files and `limen --help`; that the session runs
# with the launcher channel (no window-manager socket, metator and the lock handed to
# limen as trusted clients), and last that `victi-lock` locks the session (the lock
# surface is up; no password is typed: a wrong one would count against the account in
# pam_faillock). It saves state.json, screenshot.png (foot), launcher.png, settings.png,
# shell-screenshot.png and lock.png in OUTDIR, and prints the REVISION of every package
# found in ROOT. The bar must see metator (its scene's wm.present and wm.state, with the workspaces
# and foot's title, asked on its control socket); metator's window menu, opened by a right click on a
# title bar and closed with Escape, must give the keyboard back (typed keys reach the window).
# A second right click with the menu open must keep metator connected and leave a menu open; a
# workspace switch and a window opening must animate for their whole length (limen's `motion`).
# 0.2.4-1: ten output plug/unplug cycles leave the scene host's wl_data_offer count and private
# memory flat; metator survives a burst of 20 output mode changes.
# 0.2.4: the dock shows on an empty desktop and goes under a window, the default wallpaper is the
# picture, msg status answers, focus-floating is taken, limen --features lists launcher-fd, Caps
# Lock shows in metator's keyboard.caps_lock.
# 0.3.0: the bar is one surface over the whole output reserving 46 px; Super+Return opens the default
# terminal (`victi-shell terminal`, foot without an xdg-terminals.list).
# The session runs with two keyboard layouts (limen.toml `us,ru`): metator's
# state must list both and `switch-layout` must make the second active (bar-layout.png shows
# the bar's layout module); `victi-shell msg settings` must open the settings window.
# With the headless backend and --on-locked-exit return, ending the
# session while it is locked never ends a login session.
# Needs: python3, foot (one that knows `locked-title`), a Vulkan loader and lavapipe (found by
# what its ICD manifest loads, libvulkan_lvp; VK_ICD_FILENAMES to name another).
set -u
root=$(cd "$1" && pwd)
out=${2:-$PWD}
mkdir -p "$out"
out=$(cd "$out" && pwd)
# lavapipe's ICD manifest, by what it loads: distributions name the file differently (Arch
# lvp_icd.json, Debian and Fedora lvp_icd.ARCH.json; another architecture's, lib32's
# lvp_icd.i686.json, is passed by).
lavapipe_icd() {
    local d f arch plain=
    arch=$(uname -m)
    for d in /usr/share/vulkan/icd.d /usr/local/share/vulkan/icd.d /etc/vulkan/icd.d; do
        for f in "$d"/*.json; do
            [ -f "$f" ] && grep -q 'libvulkan_lvp' "$f" || continue
            case ${f##*/} in
                *."$arch".json) echo "$f"; return 0 ;;
                *.*.json) ;;
                *) [ -n "$plain" ] || plain=$f ;;
            esac
        done
    done
    [ -n "$plain" ] && echo "$plain"
}
icd=${VK_ICD_FILENAMES:-$(lavapipe_icd)}
[ -n "$icd" ] || { echo "no lavapipe ICD manifest found (VK_ICD_FILENAMES names one)" >&2; exit 2; }
[ -x "$root/usr/bin/victi-session" ] || { echo "no $root/usr/bin/victi-session" >&2; exit 2; }
rt=$(mktemp -d /tmp/victi-smoke.XXXXXX)
chmod 700 "$rt"
mkdir -p "$rt/run" "$rt/home/.config/victi" "$rt/home/.local/share" "$rt/home/.local/state/victi-shell" "$rt/pictures"
# The welcome tour is done in this home: it would cover the desktop the checks look at.
echo "skip (smoke test)" > "$rt/home/.local/state/victi-shell/welcome-done"
chmod 700 "$rt/run"
# Two keyboard layouts, so that the bar shows its layout module and switch-layout has somewhere to go.
printf '[input.keyboard]\nlayout = "us,ru"\n' > "$rt/home/.config/victi/limen.toml"
# SMOKE_SHELL_TOML: a shell.toml to run with (the checks then say what it leaves in force)
[ -n "${SMOKE_SHELL_TOML:-}" ] && cp "$SMOKE_SHELL_TOML" "$rt/home/.config/victi/shell.toml"
pid=
spid=
cleanup() {
    # wl-copy, if 6c started one and it still runs: by its pid only.
    [ -n "${wlc_pid:-}" ] && kill -TERM "$wlc_pid" 2>/dev/null
    # victi-settings, if this script started it and it still runs: by its pid only.
    if [ -n "$spid" ] && kill -0 "$spid" 2>/dev/null; then kill -TERM "$spid" 2>/dev/null; sleep 1; kill -0 "$spid" 2>/dev/null && kill -KILL "$spid"; fi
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

# ROOT/usr/bin first: as on an installed system, what the parts look up on PATH (victi-settings
# for `msg settings`, victi-shell in key bindings) is the packages', not the build host's.
env -i PATH="$root/usr/bin:/usr/bin:/bin" HOME="$rt/home" USER=smoke LANG=C.UTF-8 \
    XDG_RUNTIME_DIR="$rt/run" XDG_CONFIG_HOME="$rt/home/.config" XDG_DATA_HOME="$rt/home/.local/share" \
    XDG_STATE_HOME="$rt/home/.local/state" \
    XDG_DATA_DIRS="$root/usr/share:/usr/share" XDG_PICTURES_DIR="$rt/pictures" \
    ${SMOKE_TEST_LOCK:+VICTI_LOCK_TEST_PASSWORD=victi} \
    DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent/bus DBUS_SYSTEM_BUS_ADDRESS=unix:path=/nonexistent/system_bus \
    VK_ICD_FILENAMES="$icd" \
    "$root/usr/bin/victi-session" --backend headless --size 1280x720 --socket smoke \
        --no-env-import --no-xwayland --lock-arg --no-lock-before-sleep --on-locked-exit return \
        ${SMOKE_TEST_LOCK:+--lock "$SMOKE_TEST_LOCK"} \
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

# 1b. the dock on the empty desktop (judged below, once the checks can fail). Its layer surface stays
# mapped (victi-dock-OUTPUT, as wide as the output at the bottom); hiding is the strip sliding down
# inside it. So its own scene is asked on its control socket: `dock.covered` (a window over its strip)
# and `up_t` (1 shown, 0 slid away).
dock_info() {
    local name m c u
    name=$(dbg state 2>/dev/null | python3 -I -c '
import json,sys
d=[l for l in json.load(sys.stdin)["layers"] if str(l.get("namespace","")).startswith("victi-dock-") and l.get("mapped")]
print(d[0]["namespace"] if d else "")')
    [ -n "$name" ] || { echo "none: no dock layer surface mapped"; return; }
    dsay() { env -i PATH=/usr/bin:/bin XDG_RUNTIME_DIR="$rt/run" WAYLAND_DISPLAY=smoke "$root/usr/bin/scaena" --display smoke --say "$name" "$1" 2>&1 | tr -d '\n'; }
    c=$(dsay "get dock.covered"); u=$(dsay "get up_t")
    case "$u" in 0|0.0*) echo "hidden $name covered=$c up_t=$u" ;; 1|1.0*|0.9*) echo "shown $name covered=$c up_t=$u" ;; *) echo "moving $name covered=$c up_t=$u" ;; esac
}
dock_empty=none
for _ in $(seq 1 60); do dock_empty=$(dock_info); case "$dock_empty" in shown*) break ;; esac; sleep 0.5; done
dbg screenshot "$out/empty-desktop.png" > /dev/null
# 2. a window: foot, started by metator (its `action spawn`), gets a tile and a frame. Its
# title is fixed (2c looks for it): the shell inside does not change it, whatever its prompt does.
smoke_title=victi-smoke-foot
"${limen_env[@]}" METATOR_SOCKET="$rt/run/metator-smoke.sock" "$root/usr/bin/metator" msg action spawn foot \
    --title="$smoke_title" --override=locked-title=yes \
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
fail() { echo "FAIL: $*"; rc=1; }
# 1c. the dock: shown on the empty desktop, slid away (or unmapped) under a window; maximised if a
# tiled window leaves its strip free
echo "--- dock"
case "$dock_empty" in shown*) echo "empty desktop: dock $dock_empty" ;; *) fail "empty desktop: the dock is not on screen: $dock_empty" ;; esac
d=; for _ in $(seq 1 20); do d=$(dock_info); case "$d" in hidden*) break ;; esac; sleep 0.25; done
how="a tiled foot"
case "$d" in hidden*) ;; *)
    "${limen_env[@]}" METATOR_SOCKET="$rt/run/metator-smoke.sock" "$root/usr/bin/metator" msg action toggle-maximize > /dev/null 2>&1
    for _ in $(seq 1 30); do d=$(dock_info); case "$d" in hidden*) break ;; esac; sleep 0.25; done; how="a maximised foot"
    "${limen_env[@]}" METATOR_SOCKET="$rt/run/metator-smoke.sock" "$root/usr/bin/metator" msg action toggle-maximize > /dev/null 2>&1; sleep 1 ;;
esac
case "$d" in hidden*) echo "under $how: dock $d" ;; *) fail "under a window the dock is still shown: $d" ;; esac
# 1d. the default wallpaper is VictiDE's picture (Tide), not the generated gradient
echo "--- wallpaper"
"${limen_env[@]}" WAYLAND_DISPLAY=smoke "$root/usr/bin/victi-shell" msg wallpaper > "$out/wallpaper-msg.log" 2>&1
echo "msg wallpaper: $(tr '\n' ' ' < "$out/wallpaper-msg.log" | cut -c1-200)"
grep -qi 'tide' "$out/wallpaper-msg.log" && ! grep -qi 'generated' "$out/wallpaper-msg.log" \
    && echo "the default wallpaper is the picture (Tide)" || fail "the wallpaper is not the default picture"
[ -f "$root/usr/share/victi/wallpapers/victi-tide.png" ] || fail "no usr/share/victi/wallpapers/victi-tide.png"
# 1e. victi-shell msg status answers with its groups
"${limen_env[@]}" WAYLAND_DISPLAY=smoke "$root/usr/bin/victi-shell" msg status > "$out/status-msg.log" 2>&1 \
    && grep -q '^bar:' "$out/status-msg.log" && grep -q '^dock:' "$out/status-msg.log" \
    && echo "msg status: $(wc -l < "$out/status-msg.log") lines, the bar and the dock among them" \
    || fail "victi-shell msg status: $(head -5 "$out/status-msg.log")"
# 1f. the bar (0.3.0): one layer surface over the whole output that reserves 46 px at its edge (30 px
# islands, `[bar] height`, and 8 px either side), windows below it
python3 -I - "$out/state-bar.json" <<'PY' || rc=1
import json,sys
s=json.load(open(sys.argv[1]))
o=s["outputs"][0]
b=[l for l in s["layers"] if str(l.get("namespace","")).startswith("victi-bar-") and l.get("mapped")][0]
u=o.get("usable_area") or []
if [round(v) for v in b["rect"]] != [round(v) for v in o["rect"]] or b.get("exclusive_zone") != 46 or [round(v) for v in u][1:2] != [46]:
    print("FAIL: the bar is not a surface over the whole output reserving 46 px:", b["rect"], b.get("exclusive_zone"), "usable", u); sys.exit(1)
print("the bar: over the whole output", b["rect"], "reserving", b.get("exclusive_zone"), "px; usable area", u)
PY
# 2b. the launcher channel: no window-manager socket; metator and the lock are limen's trusted clients
echo "--- launcher channel"
plain() { sed 's/\x1b\[[0-9;]*m//g' "$rt/session.log"; }
[ -e "$rt/run/smoke-wm" ] && fail "a window-manager socket smoke-wm exists: the channel is not used" \
    || echo "no window-manager socket in the runtime directory: $(cd "$rt/run" && ls | tr '\n' ' ')"
plain | grep -q "the launcher channel: only the session's metator and lock program are trusted" \
    && echo "launcher: the launcher channel is used" || fail "the launcher does not say it uses the channel"
for role in "window manager" lock; do
    plain | grep "a trusted client from the launcher" | grep -q "role=\"\?$role" \
        && echo "limen: a trusted client from the launcher, role $role" || fail "limen got no trusted $role client"
done
shell_env=(env -i PATH=/usr/bin:/bin XDG_RUNTIME_DIR="$rt/run" WAYLAND_DISPLAY=smoke HOME="$rt/home")
layer_mapped() { # layer_mapped NAMESPACE-PREFIX: 0 when such a layer surface is mapped
    dbg state 2>/dev/null | python3 -I -c '
import json,sys
s=json.load(sys.stdin)
sys.exit(0 if any(str(l.get("namespace","")).startswith(sys.argv[1]) and l.get("mapped") for l in s["layers"]) else 1)' "$1"
}
mmsg() { "${limen_env[@]}" METATOR_SOCKET="$rt/run/metator-smoke.sock" "$root/usr/bin/metator" msg "$@"; }
# 2c. the bar sees metator: its scene's facts, asked on its control socket (scaena --say NAME get FACT).
# 0.2.0 shipped a shell that refused metator's state and a bar without workspaces; nothing above caught it.
echo "--- the bar sees metator"
bar=$(dbg state 2>/dev/null | python3 -I -c '
import json,sys
print(next((l["namespace"] for l in json.load(sys.stdin)["layers"] if str(l.get("namespace","")).startswith("victi-bar-") and l.get("mapped")), ""))')
say() { env -i PATH=/usr/bin:/bin XDG_RUNTIME_DIR="$rt/run" WAYLAND_DISPLAY=smoke "$root/usr/bin/scaena" --display smoke --say "$@" 2>&1; }
wp=; ws=
for _ in $(seq 1 40); do
    wp=$(say "$bar" "get wm.present"); ws=$(say "$bar" "get wm.state")
    echo "$wp" | grep -q true && echo "$ws" | grep -q "$smoke_title" && break
    sleep 0.5
done
echo "$ws" > "$out/bar-wm-state.txt"
if echo "$wp" | grep -q true; then echo "bar $bar: wm.present = $(echo "$wp" | tr -d '\n')"; else fail "bar $bar: wm.present is not true: $wp"; fi
python3 -I - "$out/bar-wm-state.txt" "$smoke_title" <<'PY' || rc=1
import json,sys,re
t=open(sys.argv[1]).read().strip()
m=re.search(r"\{.*\}", t, re.S)
try:
    s=json.loads(m.group(0)) if m else None
except Exception as e:
    s=None
if not isinstance(s, dict):
    print("FAIL: the bar's wm.state is no JSON object:", t[:300]); sys.exit(1)
# The supervisor's digest of metator's state for this bar's output: workspaces, focus, mode.
ws=s.get("workspaces") or []
focus=s.get("focus") or {}
print("bar's wm.state: workspaces", [(w.get("n"), w.get("active"), w.get("occupied")) for w in ws], "mode", s.get("mode"), "focused title", repr(focus.get("title")))
if not any(w.get("active") and w.get("occupied") for w in ws): print("FAIL: the bar's wm.state has no shown, occupied workspace"); sys.exit(1)
if focus.get("title") != sys.argv[2]: print("FAIL: the bar's wm.state has not foot's title as the focus"); sys.exit(1)
PY
# 2d. metator's window menu on a frame, closed with Escape, then typing reaches the window (the popup
# grab must be let go of). A second foot runs `cat` into a file; stacking mode gives it a title bar.
echo "--- window menu, Escape, typing"
typed="$rt/typed.txt"
printf '#!/bin/sh\nexec cat > %s\n' "$typed" > "$rt/typer.sh"; chmod +x "$rt/typer.sh"
focused() { dbg state 2>/dev/null | python3 -I -c '
import json,sys
s=json.load(sys.stdin)
w=[w for w in s["windows"] if w.get("focused") and w.get("visible")]
if w:
    w=w[0]; d=(w.get("decorations") or [{}])[0]
    print(w["id"], *[int(v) for v in w["rect"]], *(d.get("offset") or [0,0]), len(d.get("popups") or []), 1 if s.get("settled") else 0)'; }
before=$(focused | cut -d" " -f1)
mmsg action spawn foot "$rt/typer.sh" > /dev/null 2>&1
f=; for _ in $(seq 1 60); do f=$(focused); [ -n "$f" ] && [ "${f%% *}" != "$before" ] && break; sleep 0.5; done
mmsg action set-mode stacking > /dev/null 2>&1
for _ in $(seq 1 40); do [ "$(mmsg state 2>/dev/null | python3 -I -c 'import json,sys; r=json.load(sys.stdin); print(r.get("state",r).get("mode"))')" = stacking ] && break; sleep 0.25; done
for _ in $(seq 1 40); do f=$(focused); [ "${f##* }" = 1 ] && break; sleep 0.25; done
read -r wid x y w h ox oy pops settled <<< "$f"
echo "typing window $wid at $x,$y ${w}x$h (frame offset $ox,$oy), mode stacking"
metators() { plain | grep -c "victi-session: started metator"; }
popups() { # every non-empty "popups" list anywhere in limen's state, and the keyboard's focus
    dbg state 2>/dev/null | python3 -I -c '
import json,sys
s=json.load(sys.stdin); n=0
def walk(v):
    global n
    if isinstance(v, dict):
        for k,x in v.items():
            if k=="popups" and isinstance(x, list): n+=len(x)
            walk(x)
    elif isinstance(v, list):
        for x in v: walk(x)
walk(s); print(n)'; }
m0=$(metators); p0=$(popups)
# The title bar: the frame's top above the content (offset), less its 10 px reach; its middle.
px=$((x + w / 2)); py=$((y + (oy + 10) / 2))
dbg pointer "$px" "$py" > /dev/null; sleep 0.3
dbg button 273 press > /dev/null; dbg button 273 release > /dev/null
menu=0; for _ in $(seq 1 20); do [ "$(popups)" -gt "$p0" ] && { menu=1; break; }; sleep 0.25; done
if [ $menu = 1 ]; then
    echo "right click at $px,$py on the title bar: the window menu is open (a popup in limen's state)"
    sleep 0.5; dbg screenshot "$out/window-menu.png" > /dev/null
    dbg key 1 press > /dev/null; dbg key 1 release > /dev/null   # Escape
    closed=0; for _ in $(seq 1 20); do [ "$(popups)" -le "$p0" ] && { closed=1; break; }; sleep 0.25; done
    [ $closed = 1 ] && echo "Escape: the window menu is closed" || fail "Escape did not close the window menu"
    for k in 30 48 46 28; do dbg key $k press > /dev/null; dbg key $k release > /dev/null; sleep 0.05; done   # a b c Enter
    got=; for _ in $(seq 1 20); do got=$(cat "$typed" 2>/dev/null); [ "$got" = abc ] && break; sleep 0.25; done
    [ "$got" = abc ] && echo "typed a b c Enter after the menu: the window got \"$got\"" \
        || fail "keys after the window menu did not reach the window (it got \"$got\")"
else
    fail "a right click on the title bar at $px,$py opened no window menu"; dbg state > "$out/state-menu.json" 2>/dev/null
fi
[ "$(metators)" = "$m0" ] && echo "metator was not started again" || fail "metator was started again during the window menu (see session.log)"
# A second right click on the title bar while the menu is open (a person does this): metator must keep
# its connection (0.2.2: limen ended it with "xdg_popup was not created on the topmost popup") and a
# window menu must be open afterwards (the second replaces the first).
m1=$(metators); e1=$(plain | grep -c "xdg_popup was not created on the topmost popup")
dbg pointer "$px" "$py" > /dev/null; sleep 0.3
dbg button 273 press > /dev/null; dbg button 273 release > /dev/null; sleep 1
dbg button 273 press > /dev/null; dbg button 273 release > /dev/null; sleep 2
e2=$(plain | grep -c "xdg_popup was not created on the topmost popup"); m2=$(metators); p2=$(popups)
if [ "$e2" = "$e1" ] && [ "$m2" = "$m1" ]; then echo "two right clicks on the title bar: metator kept its connection (no restart in the launcher's log)"
else fail "two right clicks on the title bar: limen ended metator's connection ($((e2 - e1)) \"xdg_popup was not created on the topmost popup\"), metator started again $((m2 - m1)) times"
fi
if [ "$p2" -gt "$p0" ]; then echo "after the second right click a window menu is open"; dbg screenshot "$out/window-menu-2.png" > /dev/null
else fail "after the second right click no window menu is open"; fi
dbg key 1 press > /dev/null; dbg key 1 release > /dev/null
for _ in $(seq 1 40); do mmsg state > /dev/null 2>&1 && break; sleep 0.5; done
mmsg action close-window > /dev/null 2>&1
mmsg action set-mode scrolling > /dev/null 2>&1
for _ in $(seq 1 40); do [ "$(mmsg state 2>/dev/null | python3 -I -c 'import json,sys; r=json.load(sys.stdin); print(r.get("state",r).get("mode"))')" = scrolling ] && break; sleep 0.25; done
# 2e. animations run their whole length (0.2.2's release builds ended a motion after its first frame:
# unchanged frames were not paced, so "30 unchanged frames end the motion" came at once). limen's
# debug state is sampled while metator moves windows on their springs: a column moved left (both
# columns swap places) and the overview opened and closed (windows fly to the grid and back); the
# motion must be seen for well over one frame, draw frames, and never be ended as unseen. A workspace
# switch and a new window are recorded too, but metator does not animate them (they show at once).
# How many frames a motion shows is the renderer's speed as much as limen's doing: a motion lasts
# its spring's time (under half a second), and lavapipe on a few busy cores takes 100 to 400 ms for
# one frame of the overview (its backdrop blurred behind every tile), so three frames are all there
# is. So the floor of five frames holds where limen had time left: when it spent at least 75 % of
# the time from the order to the motion's end making frames (its `wakes`' time in the stage
# `frame`; over 90 % on lavapipe with two or four cores, under 20 % on a graphics card, 2 % with an
# output of 6 Hz, where three frames fail as before), it showed what the renderer could, and that
# is said instead. The motion must be seen for 120 ms either way.
echo "--- animations (limen's motion)"
motion_probe() { # motion_probe required|info LABEL COMMAND...: sample limen's state while COMMAND's motion runs
    SMOKE_OUT="$out" REQUIRED="$1" python3 -I - "$2" "$root/usr/bin/limen" "$rt/run" "${@:3}" <<'PY'
import json, os, subprocess, sys, time
label, limen, run, cmd = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:]
env = {"PATH": "/usr/bin:/bin", "XDG_RUNTIME_DIR": run}
def state():
    out = subprocess.run([limen, "debug", "dbg", "state"], env=env, capture_output=True, text=True, timeout=10).stdout
    s = json.loads(out); m = s.get("motion") or {}
    wins = [(w.get("app_id"), [round(v) for v in w.get("rect", [])], w.get("moving"), w.get("visible")) for w in s.get("windows", [])]
    timeline.append((round(time.time() - t0, 3) if t0 else None, s.get("frames"), m.get("moving"), m.get("unchanged_frames"), s.get("settled"), wins))
    return s.get("frames"), m.get("moving"), m.get("ended_unseen"), m.get("unseen_frames")
def frame_ms():
    # The time limen's loop has spent making frames, since it started.
    out = subprocess.run([limen, "debug", "dbg", "wakes"], env=env, capture_output=True, text=True, timeout=10).stdout
    return float((json.loads(out).get("spent_ms") or {}).get("frame", 0.0))
timeline = []; t0 = None
# idle first: nothing moving
for _ in range(50):
    f0, mv, e0, _u = state()
    if not mv: break
    time.sleep(0.1)
spent0 = frame_ms()
t0 = time.time()
subprocess.run(cmd, env=dict(env, METATOR_SOCKET=os.path.join(run, "metator-smoke.sock")), capture_output=True, timeout=10)
samples = []
drawing = None   # (ms from the order to the first answer that nothing moves any more, ms of them making frames)
while time.time() - t0 < 3.0:
    f, mv, e, u = state(); samples.append((time.time() - t0, f, mv, e, u))
    if drawing is None and not mv and any(x[2] for x in samples):
        # The frames' time is read first: an answer that comes late (limen in a frame) lengthens
        # the time it is compared with, never the frames' share.
        spent = frame_ms() - spent0
        drawing = ((time.time() - t0) * 1000, spent)
    time.sleep(0.04)
moving = [x for x in samples if x[2]]
first = moving[0][0] if moving else None; last = moving[-1][0] if moving else None
f_end = samples[-1][1]; e_end = samples[-1][3]
span = (last - first) if moving else 0.0
frames_during = (moving[-1][1] - f0) if moving else 0
# Whether limen did little else than make frames until the motion ended (a slow renderer).
busy = drawing is not None and drawing[0] >= 120 and drawing[1] >= 0.75 * drawing[0]
print(f"{label}: moving for {span*1000:.0f} ms in {len(moving)} of {len(samples)} samples, "
      f"{frames_during} frames drawn while moving, {f_end - f0} in 3 s, ended as unseen {e_end - e0}"
      + (f"; until it ended limen made frames for {drawing[1]:.0f} of {drawing[0]:.0f} ms" if drawing else ""))
bad = []
if not moving: bad.append("no motion seen")
elif span < 0.12: bad.append(f"the motion lasted only {span*1000:.0f} ms")
if moving and frames_during < 5 and not busy:
    bad.append(f"only {frames_during} frames while moving" + (f", with limen making frames for only {drawing[1]:.0f} of {drawing[0]:.0f} ms" if drawing else ""))
elif not moving and frames_during < 5: bad.append(f"only {frames_during} frames while moving")
if busy and frames_during < 5:
    print(f"  ({label}: a slow renderer: limen made frames for {drawing[1]:.0f} of the {drawing[0]:.0f} ms to the motion's end, {frames_during} frames seen while moving)")
if e_end != e0: bad.append(f"{e_end - e0} motion(s) ended as unseen")
json.dump(timeline, open(os.path.join(os.environ.get("SMOKE_OUT", "/tmp"), "motion-" + label.split()[0] + "-" + str(len(timeline)) + ".json"), "w"))
if bad and os.environ.get("REQUIRED") == "required": print(f"FAIL: {label}: " + "; ".join(bad)); sys.exit(1)
if bad: print(f"  ({label}: no motion of limen's: {'; '.join(bad)}; not required)")
PY
}
mm=("$root/usr/bin/metator" msg)
motion_probe info "switch to workspace 2" "${mm[@]}" action focus-workspace 2
motion_probe info "back to workspace 1" "${mm[@]}" action focus-workspace 1
motion_probe info "a window opens (foot)" "${mm[@]}" action spawn foot
motion_probe required "the column moved left (two windows swap)" "${mm[@]}" action move-column-left || rc=1
motion_probe required "the overview opens" "${mm[@]}" action toggle-overview || rc=1
motion_probe required "the overview closes" "${mm[@]}" action toggle-overview || rc=1
sleep 1; mmsg action close-window > /dev/null 2>&1; sleep 1
# 2f. 0.2.4's own: metator takes focus-floating; limen --features lists what the launcher probes;
# Caps Lock pressed through limen's debug socket shows in metator's keyboard.caps_lock
echo "--- 0.2.4: focus-floating, --features, Caps Lock"
r=$(mmsg action focus-floating 2>&1); rr=$?
[ $rr = 0 ] && ! echo "$r" | grep -qi -E 'unknown|error' && echo "metator msg action focus-floating: accepted ($r)" || fail "focus-floating: exit $rr: $r"
f=$("${limen_env[@]}" "$root/usr/bin/limen" --features 2>&1)
echo "limen --features: $(echo "$f" | tr '\n' ' ')"
echo "$f" | grep -qx 'launcher-fd' && echo "  (the launcher probes launcher-fd: listed)" || fail "limen --features does not list launcher-fd"
caps() { mmsg state 2>/dev/null | python3 -I -c 'import json,sys; r=json.load(sys.stdin); print((r.get("state",r).get("keyboard") or {}).get("caps_lock"))'; }
c0=$(caps); dbg key 58 press > /dev/null; dbg key 58 release > /dev/null
c1=; for _ in $(seq 1 20); do c1=$(caps); [ "$c1" = True ] && break; sleep 0.25; done
dbg key 58 press > /dev/null; dbg key 58 release > /dev/null
c2=; for _ in $(seq 1 20); do c2=$(caps); [ "$c2" = False ] && break; sleep 0.25; done
[ "$c0" = False ] && [ "$c1" = True ] && [ "$c2" = False ] && echo "Caps Lock through limen's debug socket: metator's keyboard.caps_lock $c0 -> $c1 -> $c2" \
    || fail "Caps Lock: metator's keyboard.caps_lock $c0 -> $c1 -> $c2"
# 2g. a fullscreen window beside another (0.2.4 preview's live-session bug: the fullscreen one stayed
# above everything, focus moved to windows hidden under it): focus-right must show and focus the
# neighbour with the fullscreen one no longer over it; focus-left must make it cover the output again.
echo "--- fullscreen and its neighbour"
foots() { dbg state 2>/dev/null | python3 -I -c '
import json,sys
s=json.load(sys.stdin); o=(s.get("outputs") or [{}])[0].get("rect",[0,0,1280,720])
ws=sorted([w for w in s["windows"] if w.get("app_id")=="foot"], key=lambda w: w["id"])
print(json.dumps({"out": o, "w": [{"id": w["id"], "rect": [round(v) for v in w["rect"]], "visible": w.get("visible"), "focused": w.get("focused"), "stack": w.get("stack"), "settled": s.get("settled")} for w in ws]}))'; }
mmsg action spawn foot > /dev/null 2>&1
for _ in $(seq 1 60); do n=$(foots | python3 -I -c 'import json,sys; print(sum(1 for w in json.load(sys.stdin)["w"] if w["visible"]))'); [ "$n" = 2 ] && break; sleep 0.5; done
mmsg action focus-left > /dev/null 2>&1; sleep 1
mmsg action toggle-fullscreen > /dev/null 2>&1
fs_judge() { python3 -I -c '
import json,sys
want=sys.argv[1]; d=json.loads(sys.stdin.read()); o=d["out"]; w=d["w"]
if len(w) < 2: print("FAIL: fewer than two foot windows:", w); sys.exit(1)
a,b=w[0],w[1]
covers=lambda x: x["rect"][0] <= o[0]+1 and x["rect"][1] <= o[1]+1 and x["rect"][2] >= o[2]-2 and x["rect"][3] >= o[3]-2
def over(x,y):  # x drawn over y where they meet
    r1,r2=x["rect"],y["rect"]
    inter = min(r1[0]+r1[2], r2[0]+r2[2]) > max(r1[0],r2[0]) and min(r1[1]+r1[3], r2[1]+r2[3]) > max(r1[1],r2[1])
    return inter and x["visible"] and (x.get("stack") or 0) > (y.get("stack") or 0)
desc="fullscreen %s visible %s focused %s stack %s; neighbour %s visible %s focused %s stack %s" % (a["rect"], a["visible"], a["focused"], a.get("stack"), b["rect"], b["visible"], b["focused"], b.get("stack"))
if want=="covers": ok = a["focused"] and a["visible"] and covers(a)
else: ok = b["focused"] and b["visible"] and not over(a,b)
print(("ok: " if ok else "FAIL: ")+desc); sys.exit(0 if ok else 1)' "$1"; }
r=; for _ in $(seq 1 30); do r=$(foots | fs_judge covers) && break; sleep 0.25; done
echo "toggle-fullscreen on the left window: $r"; case "$r" in ok*) ;; *) rc=1 ;; esac
sleep 0.5; dbg screenshot "$out/fullscreen.png" > /dev/null
mmsg action focus-right > /dev/null 2>&1
r=; for _ in $(seq 1 30); do r=$(foots | fs_judge neighbour) && break; sleep 0.25; done
echo "focus-right: $r"; case "$r" in ok*) ;; *) rc=1 ;; esac
sleep 0.5; dbg screenshot "$out/fullscreen-neighbour.png" > /dev/null
mmsg action focus-left > /dev/null 2>&1
r=; for _ in $(seq 1 30); do r=$(foots | fs_judge covers) && break; sleep 0.25; done
echo "focus-left: $r"; case "$r" in ok*) ;; *) rc=1 ;; esac
mmsg action toggle-fullscreen > /dev/null 2>&1; sleep 0.5
mmsg action focus-right > /dev/null 2>&1; sleep 0.3; mmsg action close-window > /dev/null 2>&1; sleep 1
# 3. the launcher: opens on `msg launcher toggle`, closes on the next
echo "--- launcher"
if "${shell_env[@]}" "$root/usr/bin/victi-shell" msg launcher toggle > "$out/launcher-msg.log" 2>&1; then
    up=0; for _ in $(seq 1 60); do layer_mapped victi-launcher && { up=1; break; }; sleep 0.5; done
    if [ $up = 1 ]; then
        echo "launcher: open"
        sleep 1; dbg screenshot "$out/launcher.png" > /dev/null
        "${shell_env[@]}" "$root/usr/bin/victi-shell" msg launcher toggle >> "$out/launcher-msg.log" 2>&1
        down=0; for _ in $(seq 1 60); do layer_mapped victi-launcher || { down=1; break; }; sleep 0.5; done
        [ $down = 1 ] && echo "launcher: closed again" || fail "the launcher did not close"
    else
        fail "the launcher did not open"; dbg state > "$out/state-launcher.json" 2>/dev/null
    fi
else
    fail "victi-shell msg launcher toggle: $(cat "$out/launcher-msg.log")"
fi
# 4. the shell's screenshot tool, the whole output, into the scratch pictures folder
echo "--- screenshot"
if "${shell_env[@]}" "$root/usr/bin/victi-shell" msg screenshot output > "$out/screenshot-msg.log" 2>&1; then
    png=; for _ in $(seq 1 60); do png=$(find "$rt/pictures" -name '*.png' -size +0 2>/dev/null | head -1); [ -n "$png" ] && break; sleep 0.5; done
    if [ -n "$png" ] && python3 -I -c 'import sys; sys.exit(0 if open(sys.argv[1],"rb").read(8)==b"\x89PNG\r\n\x1a\n" else 1)' "$png"; then
        sleep 0.5; cp "$png" "$out/shell-screenshot.png"; echo "screenshot: ${png#$rt/} ($(stat -c %s "$png") bytes, a PNG)"
    else
        fail "no PNG in the pictures folder after msg screenshot output"; cat "$out/screenshot-msg.log"
    fi
else
    fail "victi-shell msg screenshot output: $(cat "$out/screenshot-msg.log")"
fi
# 5. victi-settings on its Appearance page maps a window
echo "--- victi-settings"
env -i PATH=/usr/bin:/bin HOME="$rt/home" XDG_RUNTIME_DIR="$rt/run" WAYLAND_DISPLAY=smoke \
    XDG_CONFIG_HOME="$rt/home/.config" XDG_DATA_DIRS="$root/usr/share:/usr/share" LANG=C.UTF-8 \
    DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent/bus VK_ICD_FILENAMES="$icd" \
    "$root/usr/bin/victi-settings" --page appearance --new-window > "$out/settings.log" 2>&1 < /dev/null &
spid=$!
ok_s=0
for _ in $(seq 1 120); do
    s=$(dbg state 2>/dev/null) && echo "$s" | python3 -I -c '
import json,sys
s=json.load(sys.stdin)
w=[w for w in s["windows"] if w.get("app_id")=="victi-settings" and w.get("visible")]
sys.exit(0 if w and s.get("settled") else 1)' && { ok_s=1; break; }
    kill -0 "$spid" 2>/dev/null || break
    sleep 0.5
done
if [ $ok_s = 1 ]; then
    sleep 2; dbg screenshot "$out/settings.png" > /dev/null
    echo "victi-settings: window mapped; its log: $(grep -E '^(ready|shown|page)' "$out/settings.log" | tr '\n' ' ')"
else
    fail "victi-settings mapped no window"; tail -20 "$out/settings.log"
fi
kill -TERM "$spid" 2>/dev/null; for _ in $(seq 1 30); do kill -0 "$spid" 2>/dev/null || break; sleep 0.2; done
kill -0 "$spid" 2>/dev/null && kill -KILL "$spid"; spid=
# 5b. the same window through the shell: `victi-shell msg settings PAGE` (the bar's and the session menu's way)
echo "--- victi-shell msg settings"
if "${shell_env[@]}" "$root/usr/bin/victi-shell" msg settings keyboard > "$out/settings-msg.log" 2>&1; then
    sw=
    for _ in $(seq 1 120); do
        sw=$(dbg state 2>/dev/null | python3 -I -c '
import json,sys
w=[w for w in json.load(sys.stdin)["windows"] if w.get("app_id")=="victi-settings" and w.get("visible")]
print(w[0].get("pid") or "?" if w else "")') && [ -n "$sw" ] && break
        sleep 0.5
    done
    if [ -n "$sw" ]; then
        echo "victi-shell msg settings keyboard: the settings window is mapped (pid $sw)"
        sleep 1; dbg screenshot "$out/settings-msg.png" > /dev/null
        # Closed as a person would (it has the focus): metator's close-window; by its pid only if that fails
        # and the pid is a victi-settings of this root.
        "${limen_env[@]}" METATOR_SOCKET="$rt/run/metator-smoke.sock" "$root/usr/bin/metator" msg action close-window > /dev/null 2>&1
        gone=0; for _ in $(seq 1 30); do dbg state 2>/dev/null | grep -q '"app_id": *"victi-settings"' || { gone=1; break; }; sleep 0.5; done
        if [ $gone = 0 ] && [ "$sw" != "?" ] && [ "$(readlink "/proc/$sw/exe")" = "$root/usr/bin/victi-settings" ]; then
            kill -TERM "$sw"; echo "(closed by its pid $sw)"
        fi
    else
        fail "victi-shell msg settings: no settings window"; cat "$out/settings-msg.log"
    fi
else
    fail "victi-shell msg settings: $(cat "$out/settings-msg.log")"
fi
# 6. metator's socket: state with the output (and whether it is the primary one), and set-layout
echo "--- metator msg"
if mmsg state > "$out/metator-state.json" 2>&1; then
    python3 -I - "$out/metator-state.json" <<'PY' || rc=1
import json,sys
s=json.load(open(sys.argv[1]))
s=s.get("state", s)  # the socket's replies are {"ok": true, "state": {...}}
outs=s.get("outputs") or []
print("metator state: outputs", [(o.get("name"), o.get("primary")) for o in outs], "layout", s.get("layout"), "layouts", s.get("layouts"))
if not outs: print("FAIL: metator lists no output"); sys.exit(1)
if not any(o.get("primary") is True for o in outs):
    print("FAIL: metator's state does not mark the output as primary (no 'primary' key: metator does not read limen's primary output)")
    sys.exit(1)
PY
dbg state 2>/dev/null | python3 -I -c '
import json,sys
s=json.load(sys.stdin)
print("limen state: outputs", [(o.get("name"), o.get("primary")) for o in s.get("outputs", [])])' 
else
    fail "metator msg state: $(cat "$out/metator-state.json")"
fi
if mmsg action set-layout grid > "$out/set-layout.log" 2>&1; then
    sleep 1
    l=$(mmsg state 2>/dev/null | python3 -I -c 'import json,sys; r=json.load(sys.stdin); s=r.get("state", r); print(s.get("mode"), s.get("layout"))')
    [ "$l" = "tiling grid" ] && echo "metator msg action set-layout grid: mode and layout are now $l" || fail "set-layout grid: mode and layout are $l (tiling grid expected)"
else
    fail "metator msg action set-layout grid: $(cat "$out/set-layout.log")"
fi
# 6b. the keyboard layouts: metator's state has the two of limen.toml (what the bar's layout module
# shows), and switch-layout makes the next one active
k0=$(mmsg state 2>/dev/null | python3 -I -c 'import json,sys; r=json.load(sys.stdin); k=r.get("state", r).get("keyboard") or {}; print(k.get("layout"), len(k.get("layouts") or []), "|".join(k.get("layouts") or []))')
echo "metator keyboard: active, count, layouts: $k0"
case "$k0" in "0 2 "*) ;; *) fail "metator's state does not have the two layouts of limen.toml with the first active: $k0" ;; esac
if mmsg action switch-layout > "$out/switch-layout.log" 2>&1; then
    k1=
    for _ in $(seq 1 20); do
        k1=$(mmsg state 2>/dev/null | python3 -I -c 'import json,sys; r=json.load(sys.stdin); k=r.get("state", r).get("keyboard") or {}; print(k.get("layout"), k.get("name"))')
        case "$k1" in "1 "*) break ;; esac; sleep 0.5
    done
    case "$k1" in "1 "*) echo "metator msg action switch-layout: keyboard.layout is now $k1" ;; *) fail "switch-layout: keyboard.layout is $k1" ;; esac
    sleep 1; dbg screenshot "$out/bar-layout.png" > /dev/null
else
    fail "metator msg action switch-layout: $(cat "$out/switch-layout.log")"
fi
# 6c. the scene host over output changes (0.2.4: every wl_data_offer kept for good, about 1.4 KB
# each, and malloc's arenas unbounded): 10 cycles of a second output plugged in and out, each with a
# copy on the clipboard and the launcher opened and closed (the host gets the keyboard, and with it
# the selection's offer). From the second cycle to the tenth, limen's count of wl_data_offer objects
# and the host's private memory must stay flat; the host's own `memory` order is printed before/after.
echo "--- the scene host over 10 output plug/unplug cycles"
hostline=$("${limen_env[@]}" WAYLAND_DISPLAY=smoke "$root/usr/bin/victi-shell" msg status 2>/dev/null | grep '^host:victi-host:' | head -1)
hpid=$(echo "$hostline" | sed -n 's/.*pid \([0-9]*\).*/\1/p'); hname=$(echo "$hostline" | sed -n 's/.*answers as \([^ ]*\).*/\1/p')
offers() { dbg state 2>/dev/null | python3 -I -c '
import json,sys
s=json.load(sys.stdin)
print(sum(i[1] for c in s.get("clients", []) for i in c.get("interfaces", []) if i[0] == "wl_data_offer"))'; }
private_mb() { awk '/^Private_(Clean|Dirty):/ { k += $2 } END { printf "%.1f", k / 1024 }' "/proc/$hpid/smaps_rollup" 2>/dev/null; }
bar2() { dbg state 2>/dev/null | python3 -I -c '
import json,sys
s=json.load(sys.stdin)
print(len(s.get("outputs") or []), 1 if any(l.get("namespace")=="victi-bar-HEADLESS-2" and l.get("mapped") for l in s["layers"]) else 0)'; }
if [ -z "$hpid" ] || [ ! -r "/proc/$hpid/smaps_rollup" ]; then
    fail "no scene host found in msg status ($hostline)"
else
    echo "host victi-host: pid $hpid, answers as $hname"
    say "$hname" memory > "$out/host-memory-before.txt"; echo "host memory before: $(grep -v '^ok' "$out/host-memory-before.txt" | tr '\n' ';' | cut -c1-300)"
    wlc_pid=
    for n in $(seq 1 10); do
        [ -n "$wlc_pid" ] && kill -TERM "$wlc_pid" 2>/dev/null
        env -i PATH=/usr/bin:/bin XDG_RUNTIME_DIR="$rt/run" WAYLAND_DISPLAY=smoke wl-copy --foreground "smoke cycle $n" > /dev/null 2>&1 < /dev/null &
        wlc_pid=$!
        dbg output-add "1024x768+1280+0:name=HEADLESS-2" > /dev/null
        for _ in $(seq 1 60); do [ "$(bar2)" = "2 1" ] && break; sleep 0.25; done
        "${limen_env[@]}" WAYLAND_DISPLAY=smoke "$root/usr/bin/victi-shell" msg launcher open > /dev/null 2>&1
        for _ in $(seq 1 40); do layer_mapped victi-launcher && break; sleep 0.25; done
        "${limen_env[@]}" WAYLAND_DISPLAY=smoke "$root/usr/bin/victi-shell" msg launcher close > /dev/null 2>&1
        for _ in $(seq 1 40); do layer_mapped victi-launcher || break; sleep 0.25; done
        dbg output-remove HEADLESS-2 > /dev/null
        for _ in $(seq 1 60); do [ "$(bar2)" = "1 0" ] && break; sleep 0.25; done
        sleep 1
        # Read once the host has given back what the stopped scenes freed: it trims two seconds
        # after the last of them stopped (its `memory` says "trim due", then "trim done"), and a
        # reading taken before counts malloc's free pages as held (40 MB more or less from one
        # cycle to the next, by which side of the trim the reading fell on).
        trim=due; for _ in $(seq 1 40); do say "$hname" memory | grep -q '^trim done' && { trim=done; break; }; sleep 0.5; done
        o=$(offers); m=$(private_mb)
        late=; [ $trim = done ] || late=" (its trim still due after 20 s)"
        echo "  cycle $n: wl_data_offer objects $o, host private $m MB$late"
        [ $n = 2 ] && { o2=$o; m2=$m; }
        [ $n = 10 ] && { o10=$o; m10=$m; }
    done
    [ -n "$wlc_pid" ] && kill -TERM "$wlc_pid" 2>/dev/null; wlc_pid=
    say "$hname" memory > "$out/host-memory-after.txt"; echo "host memory after:  $(grep -v '^ok' "$out/host-memory-after.txt" | tr '\n' ';' | cut -c1-300)"
    python3 -I - "$o2" "$o10" "$m2" "$m10" <<'PY' || rc=1
import sys
o2, o10, m2, m10 = int(sys.argv[1]), int(sys.argv[2]), float(sys.argv[3]), float(sys.argv[4])
bad = []
if o10 - o2 > 2: bad.append(f"wl_data_offer objects grew {o2} -> {o10} over 8 cycles")
if m10 - m2 > 16: bad.append(f"the host's private memory grew {m2} -> {m10} MB over 8 cycles")
print(("FAIL: " + "; ".join(bad)) if bad else f"flat: wl_data_offer {o2} -> {o10}, host private {m2} -> {m10} MB (cycles 2 to 10)")
sys.exit(1 if bad else 0)
PY
fi
# 6d. metator through a burst of output mode changes: 20 changes of HEADLESS-1's mode and scale in 2 s
# through limen's debug socket; metator must not be started again, must answer, and keep its windows.
echo "--- metator through a burst of output mode changes"
mb0=$(metators); wins0=$(mmsg state 2>/dev/null | python3 -I -c 'import json,sys; r=json.load(sys.stdin); print(len(r.get("state",r).get("windows") or []))')
for i in $(seq 1 20); do
    case $((i % 4)) in 0) spec=1280x720 ;; 1) spec=1024x768 ;; 2) spec=1920x1080 ;; 3) spec=1280x720@1.5 ;; esac
    dbg output-set HEADLESS-1 "$spec" > /dev/null; sleep 0.1
done
sleep 3
st=$(mmsg state 2>/dev/null | python3 -I -c '
import json,sys
r=json.load(sys.stdin); s=r.get("state",r)
print(len(s.get("windows") or []), [o.get("rect") for o in s.get("outputs") or []])' 2>&1)
mb1=$(metators)
if [ "$mb1" = "$mb0" ] && [ "${st%% *}" = "$wins0" ]; then echo "20 mode changes: metator kept running (no restart), answers, $wins0 window(s) kept; outputs now ${st#* }"
else fail "20 mode changes: metator started again $((mb1 - mb0)) time(s); windows $wins0 -> ${st%% *}; state: $st"; fi
dbg output-set HEADLESS-1 1280x720 > /dev/null; sleep 1
# 7. limen knows the launcher channel; victi-config accepts its own defaults
echo "--- limen --help, victi-config check"
"${limen_env[@]}" "$root/usr/bin/limen" --help 2>&1 | grep -q -- '--launcher-fd' && echo "limen --help mentions --launcher-fd" || fail "limen --help does not mention --launcher-fd"
if "${limen_env[@]}" "$root/usr/bin/victi-config" check "$root"/usr/share/victi/defaults/*.toml > "$out/config-check.log" 2>&1; then
    echo "victi-config check of the defaults: ok ($(tr '\n' ' ' < "$out/config-check.log"))"
else
    fail "victi-config check of the defaults: $(cat "$out/config-check.log")"
fi
# 7b. With SMOKE_TEST_LOCK (victi-lock built with test-auth, which takes the password "victi" instead
# of PAM): lock and unlock twice, a second output plugged in between; every output must be covered
# each time, and the lock daemon's memory is reported (it lets go of the card between locks).
if [ -n "${SMOKE_TEST_LOCK:-}" ]; then
    echo "--- lock twice (test lock: $SMOKE_TEST_LOCK)"
    lpid=$(plain | sed -n 's/.*started victi-lock (pid \([0-9]*\)).*/\1/p' | head -1)
    rss() { awk '/^VmRSS/ { printf "%.0f MB", $2 / 1024 }' "/proc/$lpid/status" 2>/dev/null; }
    lockstate() { dbg state 2>/dev/null | python3 -I -c '
import json,sys
s=json.load(sys.stdin); l=s.get("lock") or {}
print(1 if l.get("locked") else 0, len(l.get("surfaces") or []), len(s.get("outputs") or []))'; }
    # The password is typed as key codes: the first layout (us) must be the active one again (6b
    # switched to the second).
    mmsg action switch-layout 0 > /dev/null 2>&1
    for _ in $(seq 1 20); do [ "$(mmsg state 2>/dev/null | python3 -I -c 'import json,sys; r=json.load(sys.stdin); print((r.get("state",r).get("keyboard") or {}).get("layout"))')" = 0 ] && break; sleep 0.25; done
    typepw() { for k in 47 23 46 20 23 28; do dbg key $k press > /dev/null; dbg key $k release > /dev/null; sleep 0.05; done; }   # v i c t i Enter
    echo "victi-lock daemon pid $lpid: RSS at rest $(rss)"
    for n in 1 2; do
        if [ $n = 2 ]; then
            dbg output-add "1024x768+1280+0:name=HEADLESS-2" > /dev/null
            for _ in $(seq 1 40); do set -- $(lockstate); [ "${3:-0}" = 2 ] && break; sleep 0.25; done
            echo "a second output plugged in: $(lockstate | awk '{print $3}') outputs"; sleep 2
        fi
        "${shell_env[@]}" VICTI_SESSION_SOCKET="$rt/run/victi-session-smoke.sock" timeout 30 "$root/usr/bin/victi-lock" > "$out/lock-$n.log" 2>&1 < /dev/null
        ok_l=0; for _ in $(seq 1 60); do set -- $(lockstate); [ "$1" = 1 ] && [ "$2" -ge 1 ] && [ "$2" = "$3" ] && { ok_l=1; break; }; sleep 0.25; done
        set -- $(lockstate)
        [ $ok_l = 1 ] && echo "lock $n: locked, $2 lock surface(s) for $3 output(s); RSS while locked $(rss)" \
            || fail "lock $n: locked $1 with $2 lock surface(s) for $3 output(s)"
        sleep 1; dbg screenshot "$out/lock-$n.png" > /dev/null
        typepw
        un=0; for _ in $(seq 1 60); do set -- $(lockstate); [ "$1" = 0 ] && { un=1; break; }; sleep 0.25; done
        sleep 3
        [ $un = 1 ] && echo "unlock $n: unlocked with the test password; RSS 3 s after $(rss)" || fail "unlock $n: still locked"
    done
    dbg output-remove HEADLESS-2 > /dev/null; sleep 1
    [ "$(plain | grep -c 'started victi-lock')" = 1 ] && echo "the lock daemon was not started again" || echo "note: the launcher started victi-lock $(plain | grep -c 'started victi-lock') times"
fi
# 7c. Super+Return (0.3.0's default binding): `victi-shell terminal`, the default terminal of
# xdg-terminals.list, foot without one (the smoke has none)
echo "--- Super+Return"
nfoot() { dbg state 2>/dev/null | python3 -I -c 'import json,sys; print(sum(1 for w in json.load(sys.stdin)["windows"] if w.get("app_id")=="foot"))'; }
f0=$(nfoot)
dbg key 125 press > /dev/null; dbg key 28 press > /dev/null; dbg key 28 release > /dev/null; dbg key 125 release > /dev/null
f1=$f0; for _ in $(seq 1 60); do f1=$(nfoot); [ "${f1:-0}" -gt "${f0:-0}" ] && break; sleep 0.5; done
if [ "${f1:-0}" -gt "${f0:-0}" ]; then echo "Super+Return opened the default terminal (foot windows $f0 -> $f1)"; mmsg action close-window > /dev/null 2>&1
else fail "Super+Return opened no terminal (foot windows $f0 -> $f1)"; fi
# 8. the lock: a plain victi-lock (what Super+L runs) asks the lock daemon the launcher started
echo "--- lock"
"${shell_env[@]}" VICTI_SESSION_SOCKET="$rt/run/victi-session-smoke.sock" timeout 30 "$root/usr/bin/victi-lock" \
    > "$out/lock-msg.log" 2>&1 < /dev/null; lr=$?
echo "victi-lock: exit $lr, says: $(tr '\n' ' ' < "$out/lock-msg.log")"
locked=0
for _ in $(seq 1 60); do
    dbg state 2>/dev/null | python3 -I -c '
import json,sys
l=json.load(sys.stdin).get("lock") or {}
sys.exit(0 if l.get("locked") and l.get("surfaces") else 1)' && { locked=1; break; }
    sleep 0.5
done
if [ $locked = 1 ]; then
    sleep 1; dbg screenshot "$out/lock.png" > /dev/null
    dbg state 2>/dev/null | python3 -I -c '
import json,sys
l=json.load(sys.stdin)["lock"]
print("limen: locked", l.get("locked"), "confirmed", l.get("confirmed"), "lock surfaces", l.get("surfaces"))'
else
    fail "the session did not lock with a lock surface"; dbg state 2>/dev/null | python3 -I -c 'import json,sys; print(json.load(sys.stdin).get("lock"))'
fi
echo "--- revisions"
for f in "$root"/usr/share/doc/*/REVISION; do echo "  $(basename "$(dirname "$f")"): $(head -1 "$f")"; done
# 8. the greeter, only as far as it can go without greetd: usage, and a clean refusal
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
[ $ok = 1 ] && [ $rc = 0 ] && echo "smoke test: passed (screenshots in $out)" || { echo "smoke test: FAILED"; tail -40 "$rt/session.log"; exit 1; }
