#!/bin/sh
# tests/compat/vitreus-headless.sh BIN TREE OUT
#
# A pleamar shell (Vitreus), unmodified, started in pleamar compatibility mode
# under headless limen + metator + victi-hypr, and looked at: a screenshot,
# what it says in its log, and the compat layer's promises checked from
# outside (the `pleamar` name, upstream's socket and folders, `hyprctl` and
# the event socket, `--autostart`, a lock refused in one line, a secret field
# hidden).
#
#   BIN   a folder with limen, stub-client, metator, scaena and victi-hypr
#   TREE  the shell's checkout (Vitreus: vitreus.plm at its top)
#   OUT   where the logs, the screenshots and report.txt go (made, emptied)
#
# VITREUS_GALLERY=1: also a second 1920×1080 output, and a picture of every
# surface of vitreus-surfaces.txt opened and closed (gallery-NAME.png), as
# victi-shell's e2e --look-vitreus takes them of the look.
# VITREUS_BIN=1: the shell's own bin/ on its PATH (as its installer links
# it into ~/.local/bin), else the stubs below.
#
# The shell is third-party code: it runs with a private HOME and private
# XDG folders under OUT, no session or system bus, and NO NETWORK (the whole
# trial runs in `unshare -rn`: a user and network namespace of its own; the
# shell's weather, place and update look-ups fail there). Nothing of the
# shell's installer is run. Software rendering only (lavapipe).
set -eu
bin=$(cd "${1:?usage: vitreus-headless.sh BIN TREE OUT}" && pwd)
tree=$(cd "${2:?usage: vitreus-headless.sh BIN TREE OUT}" && pwd)
out=${3:?usage: vitreus-headless.sh BIN TREE OUT}
mkdir -p "$out"
out=$(cd "$out" && pwd)
rm -rf "${out:?}"/*

if [ -z "${VITREUS_IN_NS:-}" ]; then
    command -v unshare > /dev/null || { echo "no unshare: refusing to run the shell with the network" >&2; exit 2; }
    unshare -rn true 2> /dev/null || { echo "unshare -rn is not allowed here: refusing to run the shell with the network" >&2; exit 2; }
    VITREUS_IN_NS=1 exec unshare -rn sh "$0" "$bin" "$tree" "$out"
fi

# ---- inside the namespace ------------------------------------------------
# No network at all: only the loopback, and down.
if ip -o link 2> /dev/null | grep -v ' lo:' | grep -q .; then
    echo "a network interface is visible: not running the shell" >&2; exit 2
fi
report="$out/report.txt"
say() { echo "$*" | tee -a "$report"; }
pids=""
cleanup() { for p in $pids; do kill "$p" 2> /dev/null || true; done; sleep 1; for p in $pids; do kill -9 "$p" 2> /dev/null || true; done; }
trap cleanup EXIT INT TERM

root="$out/root"
export HOME="$root/home"
export XDG_RUNTIME_DIR="$root/run"
export XDG_CONFIG_HOME="$HOME/.config" XDG_DATA_HOME="$HOME/.local/share" XDG_CACHE_HOME="$HOME/.cache" XDG_STATE_HOME="$HOME/.local/state"
mkdir -p "$HOME" "$XDG_CONFIG_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME" "$XDG_STATE_HOME"
mkdir -m 0700 "$XDG_RUNTIME_DIR"
export DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent DBUS_SYSTEM_BUS_ADDRESS=unix:path=/nonexistent
unset DISPLAY WAYLAND_DISPLAY HYPRLAND_INSTANCE_SIGNATURE NIRI_SOCKET SWAYSOCK PLEAMAR_SOCKETS 2> /dev/null || true
export VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json
export LIBGL_ALWAYS_SOFTWARE=1

# The compat folder a launcher would put first on PATH: `pleamar` and `hyprctl`.
compat="$root/compat-bin"
mkdir -p "$compat"
ln -s "$bin/scaena" "$compat/pleamar"
ln -s "$bin/victi-hypr" "$compat/hyprctl"

# The programs the shell's scenes declare (`run:` in their permissions), and
# which of them this machine lacks.
grep -h 'run:' $(find "$tree" -name '*.plm' -not -path '*/.git/*') 2> /dev/null \
    | sed 's/.*run://' | grep -o '"[A-Za-z0-9._+-]*"' | tr -d '"' | sort -u > "$out/declared-programs.txt"
missing=""
for p in $(cat "$out/declared-programs.txt"); do
    PATH="$compat:$PATH" command -v "$p" > /dev/null 2>&1 || missing="$missing $p"
done
# The shell's own helpers (its bin/, which its installer links into
# ~/.local/bin) are never run here: with VITREUS_STUBS=1 each missing one is
# a stub of ours that notes its call and exits 0, so the logic gets past
# them and the trial sees further; without, the first one stops the logic.
stubs="$root/stubs"
mkdir -p "$stubs"
if [ -n "${VITREUS_STUBS:-}" ]; then
    for p in $missing; do
        case "$p" in vitreus-*|vitfetch)
            printf '#!/bin/sh\necho "$(basename "$0") $*" >> "%s/stub-calls.log"\nexit 0\n' "$out" > "$stubs/$p"
            chmod +x "$stubs/$p" ;;
        esac
    done
fi
export PATH="$stubs:$PATH"
[ -n "${VITREUS_BIN:-}" ] && export PATH="$tree/bin:$PATH"

# The shell where Vitreus's installer puts it.
mkdir -p "$XDG_CONFIG_HOME/pleamar/shells"
ln -s "$tree" "$XDG_CONFIG_HOME/pleamar/shells/vitreus"

display=w
"$bin/limen" --backend headless --socket "$XDG_RUNTIME_DIR/$display" --size 1920x1080 --scale 1 \
    --debug-socket "$XDG_RUNTIME_DIR/debug" > "$out/limen.log" 2>&1 &
pids="$pids $!"
i=0; while [ ! -S "$XDG_RUNTIME_DIR/debug" ] || [ ! -S "$XDG_RUNTIME_DIR/$display" ]; do
    i=$((i + 1)); [ $i -lt 200 ] || { say "limen did not start"; exit 1; }; sleep 0.1
done
debug() { echo "$*" | socat -t20 - "UNIX-CONNECT:$XDG_RUNTIME_DIR/debug"; }

WAYLAND_DISPLAY="$display-wm" "$bin/metator" --no-scenes > "$out/metator.log" 2>&1 &
pids="$pids $!"
i=0; while [ ! -S "$XDG_RUNTIME_DIR/metator-$display.sock" ]; do
    i=$((i + 1)); [ $i -lt 200 ] || { say "metator did not start"; exit 1; }; sleep 0.1
done
export WAYLAND_DISPLAY="$display"

# What a compat launcher gives the shell.
SCAENA_COMPAT_BIN="$compat" "$bin/scaena" compat-env > "$out/compat-env.sh" 2> "$out/compat-env.err"
. "$out/compat-env.sh"
export VICTI_HYPR_LOG="$out/hyprctl-calls.log"
say "compat-env: PATH starts with $(echo "$PATH" | cut -d: -f1); HYPRLAND_INSTANCE_SIGNATURE=$HYPRLAND_INSTANCE_SIGNATURE"

"$bin/victi-hypr" serve > "$out/victi-hypr.log" 2>&1 &
pids="$pids $!"
hypr="$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE"
i=0; while [ ! -S "$hypr/.socket2.sock" ]; do
    i=$((i + 1)); [ $i -lt 100 ] || { say "victi-hypr did not start"; exit 1; }; sleep 0.1
done
# Hyprland's events, as the shell's socat reads them.
socat -u "UNIX-CONNECT:$hypr/.socket2.sock" - > "$out/socket2.log" 2>&1 &
pids="$pids $!"

# A window, so the window and workspace lists have something.
"$bin/stub-client" --window red=c02020 > "$out/stub.log" 2>&1 &
pids="$pids $!"
sleep 2

say "== hyprctl (compat PATH: $(command -v hyprctl))"
for q in "monitors -j" "workspaces -j" "clients -j" "activewindow -j" "devices -j" "cursorpos" \
         "getoption general:gaps_out -j" "dispatch hl.dsp.focus({ workspace = 2 })" \
         "dispatch hl.dsp.focus({ workspace = 1 })"; do
    # shellcheck disable=SC2086
    if r=$(hyprctl $q 2>&1); then st=ok; else st=FAILED; fi
    say "hyprctl $q -> $st: $(echo "$r" | tr '\n' ' ' | cut -c1-300)"
done

say "== --autostart (compat)"
mkdir -p "$XDG_CONFIG_HOME/pleamar"
printf '# test\nwm: never this\ntouch "%s/autostarted"\n' "$out" > "$XDG_CONFIG_HOME/pleamar/autostart"
pleamar --autostart > "$out/autostart.log" 2>&1 || true
sleep 1
[ -e "$out/autostarted" ] && say "autostart: the line ran" || say "autostart: the line did NOT run"
"$bin/scaena" --autostart 2>&1 | head -1 | sed 's/^/outside compat mode: /' | tee -a "$report"
say "version: $(pleamar --version | head -1)"

say "== the shell"
start=$(date +%s)
pleamar --scene "$XDG_CONFIG_HOME/pleamar/shells/vitreus/vitreus.plm" --no-hud > "$out/vitreus.log" 2>&1 &
vit=$!; pids="$pids $vit"
pleamar --scene "$XDG_CONFIG_HOME/pleamar/shells/vitreus/lockscreen/lockscreen.plm" --no-hud > "$out/lockscreen.log" 2>&1 &
pids="$pids $!"
# Its first frame: limen says its layers (the shell's surface is a layer).
i=0
while :; do
    i=$((i + 1))
    if debug state | grep -q '"namespace":"vitreus'; then break; fi
    if [ $i -ge 120 ] || ! kill -0 "$vit" 2> /dev/null; then break; fi
    sleep 1
done
say "the shell's layer after $(( $(date +%s) - start )) s: $(debug state | grep -o '"namespace":"vitreus[^"]*"' | sort -u | tr '\n' ' ')"
sleep 15
debug "screenshot $out/vitreus-1.png" > /dev/null
say "screenshot: vitreus-1.png ($(kill -0 "$vit" 2> /dev/null && echo running || echo GONE))"

say "== workspaces followed (scaena's workspaces service on victi-hypr's sockets)"
hyprctl dispatch 'hl.dsp.focus({ workspace = 2 })' > /dev/null 2>&1 || true
sleep 1
say "after focus workspace 2: ws.active = $(pleamar --say vitreus 'get ws.active' 2>&1 | head -1)"
hyprctl dispatch 'hl.dsp.focus({ workspace = 1 })' > /dev/null 2>&1 || true
sleep 1
say "after focus workspace 1: ws.active = $(pleamar --say vitreus 'get ws.active' 2>&1 | head -1)"

say "== sockets and folders"
for d in "$XDG_RUNTIME_DIR/pleamar" "$XDG_RUNTIME_DIR/scaena/$display"; do
    say "$d: $(ls "$d" 2> /dev/null | tr '\n' ' ')"
done
say "upstream path answers: $(echo 'get ws.active' | socat -t2 - "UNIX-CONNECT:$XDG_RUNTIME_DIR/pleamar/vitreus.sock" 2>&1 | head -1)"
say "pleamar --say vitreus get ws.active: $(pleamar --say vitreus 'get ws.active' 2>&1 | head -1)"
say "secret field pk_pw: $(pleamar --say vitreus 'get pk_pw' 2>&1 | head -1)"
say "data folder: $(ls -d "$XDG_DATA_HOME"/*/ 2> /dev/null | tr '\n' ' ')"
say "files written by the shell: $(find "$XDG_DATA_HOME/pleamar" -type f 2> /dev/null | sed "s|$XDG_DATA_HOME/||" | head -20 | tr '\n' ' ')"
say "scaena's own data folder untouched: $([ -e "$XDG_DATA_HOME/scaena" ] && echo NO || echo yes)"

say "== the lock"
set +e
r=$(pleamar --say lockscreen "fact locked true" 2>&1); code=$?
set -e
say "pleamar --say lockscreen \"fact locked true\" -> exit $code: $r"
sleep 2
say "limen locked: $(debug state | grep -o '"locked":[a-z]*' | sort -u | tr '\n' ' ')"
say "lock.held: $(pleamar --say lockscreen 'get lock.held' 2>&1 | head -1)"
pleamar --say lockscreen "fact locked false" > /dev/null 2>&1 || true

say "== events seen on .socket2.sock"
"$bin/stub-client" --window blue=2020c0 > "$out/stub2.log" 2>&1 &
pids="$pids $!"
sleep 3
sort "$out/socket2.log" | cut -d'>' -f1 | uniq -c | sed 's/^/  /' | tee -a "$report"

sleep 10
debug "screenshot $out/vitreus-2.png" > /dev/null
say "screenshot: vitreus-2.png ($(kill -0 "$vit" 2> /dev/null && echo running || echo GONE))"
if [ -n "${VITREUS_GALLERY:-}" ]; then
    say "== gallery"
    set +e
    say "second output: $(debug "output-add 1920x1080+1920+0" < /dev/null 2>&1 | head -1)"
    # The pointer on the first output: a summoned surface opens on the
    # monitor the pointer is on, the one photographed.
    debug "pointer 960 540" < /dev/null > /dev/null
    sleep 8
    here=$(cd "$(dirname "$0")" && pwd)
    grep -v '^#' "$here/vitreus-surfaces.txt" | while IFS='|' read -r name open close; do
        name=$(echo "$name" | tr -d ' ')
        [ -n "$name" ] || continue
        echo "$open" | tr ';' '\n' | while read -r l; do [ -n "$l" ] && pleamar --say vitreus "$l" < /dev/null > /dev/null 2>&1; done
        sleep 4
        debug "screenshot $out/gallery-$name.png" < /dev/null > /dev/null
        say "gallery $name: panel=$(pleamar --say vitreus 'get panel' < /dev/null 2>&1 | head -1)"
        echo "$close" | tr ';' '\n' | while read -r l; do [ -n "$l" ] && pleamar --say vitreus "$l" < /dev/null > /dev/null 2>&1; done
        sleep 2
    done
    set -e
fi
say "== what the shell's logs say is missing"
grep -hE "not available here|runtime error|cannot run|I don't know|error" "$out/vitreus.log" "$out/lockscreen.log" \
    | sort | uniq -c | sed 's/^/  /' | tee -a "$report"
[ -f "$out/stub-calls.log" ] && { say "helpers the logic called (stubs):"; cut -d' ' -f1 "$out/stub-calls.log" | sort | uniq -c | sed 's/^/  /' | tee -a "$report"; }
say "hyprctl calls (the trial's own included), by result:"
cut -f1 "$out/hyprctl-calls.log" 2> /dev/null | sed 's/ [0-9][0-9]*\b/ N/g; s/0x[0-9a-f]*/ADDR/g' | sort | uniq -c | sort -rn | sed 's/^/  /' | tee -a "$report"
say "programs declared by the scenes and missing here ($(echo $missing | wc -w) of $(wc -l < "$out/declared-programs.txt")):$missing"
say "== done"
