#!/bin/sh
# trial.sh [--dry-run] [--real-sessions] [--force] [--out DIR] [--config FILE] VT [SECONDS]
# trial.sh [--dry-run] --stop
#
# A supervised trial of VictiDE's login screen next to the display manager
# that runs now (SDDM stays as it is): a second greetd, a transient systemd
# unit (victi-greetd-trial.service, restarted as greetd.service would be),
# with the configuration prepare.sh wrote but on VT (a free one, above
# logind's NAutoVTs: 8 is usual), switches there, and after
# SECONDS (default 120; 600 with --real-sessions) or when the unit stops for
# good, stops it, switches back to the VT shown before, and collects the
# journal of greetd, the login screen and limen, the sessions, logind and the
# kernel into DIR (default /var/log/victi-greetd-trial/DATE).
#
# A watchdog (victi-greetd-trial-watchdog.timer, a unit of its own) stops the
# trial and switches back SECONDS + 30 s after the start even if this script
# is gone (ssh dropped) or greetd hangs. `trial.sh --stop` does the same at
# once, from anywhere. Ctrl+Alt+F<the VT before> leaves at any time.
#
# Sessions: by default the login screen offers one session only, a stub that
# logs what it got (logind's view, the environment's names, nothing of the
# login screen) and ends after 5 s, so a login does not start a second
# desktop for a user whose desktop runs already. --real-sessions offers the
# real ones; it refuses while any user's graphical session is active (log
# out of it first; --force ignores that). The trial's login screen remembers
# into a directory of its own (/var/lib/victi-greeter/trial, kept from one
# trial to the next, apart from the real login screen's memory, which never
# learns the stub session) and shows no power buttons. --config takes the
# login screen's command from FILE instead of /etc/greetd/config.toml.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source-path=SCRIPTDIR source=lib.sh
. "$here/lib.sh"

vt='' secs='' real=0 force=0 out='' stop=0 config=/etc/greetd/config.toml
while [ $# -gt 0 ]; do
    case $1 in
        --dry-run) DRY=1; shift ;;
        --real-sessions) real=1; shift ;;
        --force) force=1; shift ;;
        --out) [ $# -ge 2 ] || die "--out needs a directory"; out=$2; shift 2 ;;
        --config) [ $# -ge 2 ] || die "--config needs a file"; config=$2; shift 2 ;;
        --stop) stop=1; shift ;;
        -h | --help) sed -n '2,29p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        -*) die "unknown argument '$1' (see --help)" ;;
        *) if [ -z "$vt" ]; then vt=$1; elif [ -z "$secs" ]; then secs=$1; else die "too many arguments"; fi; shift ;;
    esac
done
need_root

# ---------------------------------------------------------------- the end
collect() {
    from=$1 dir=$2
    run install -d -m 0700 "$dir"
    [ "$DRY" = 1 ] && { say "would collect the journal since @$from into $dir"; return 0; }
    j() { journalctl --no-pager -o short-precise --since "@$from" "$@" 2>&1; }
    j -u "$TRIAL_UNIT" > "$dir/greetd.log"
    j -t victi-greeter > "$dir/greeter.log"
    j -t greetd-session -t victi-greetd-trial-session > "$dir/sessions.log"
    j -u systemd-logind > "$dir/logind.log"
    j -k > "$dir/kernel.log"
    sessions_table > "$dir/sessions-after.txt"
    [ -f "$TRIAL_DIR/sessions-before.txt" ] && cp "$TRIAL_DIR/sessions-before.txt" "$dir/"
    [ -f "$TRIAL_DIR/config.toml" ] && cp "$TRIAL_DIR/config.toml" "$dir/"
    [ -f "$TRIAL_DIR/vt.txt" ] && cp "$TRIAL_DIR/vt.txt" "$dir/"
    {
        say "VictiDE greetd trial, collected $(date '+%F %T %z')"
        say "greetd starts of the login screen (kiosk lines): $(grep -c 'kiosk: limen runs victi-greeter' "$dir/greeter.log" || true)"
        say "restarts of greetd by systemd: $(systemctl show -p NRestarts --value "$TRIAL_UNIT" 2>/dev/null || echo '?')"
        say ""
        say "-- the login screen (victi-greeter, limen):"
        grep -E ': (users |ready$|shown$|phase |create_session$|answer$|acknowledge$|cancel_session$|start_session$|started$|layout |kiosk: |sockets closed|session next|victi-greeter-session: )' "$dir/greeter.log" || true
        grep -E 'CLOSEFB|last frame|monitor goes dark|taking the pipe over|NO INPUT DEVICE|TEST_ONLY modeset|output configured|keymap|session opened|session active|session paused|using GPU|GPU device opened| WARN | ERROR |panicked' "$dir/greeter.log" | cut -c1-300 || true
        say ""
        say "-- greetd:"
        grep -v -E '^-- ' "$dir/greetd.log" | cut -c1-300 || true
        say ""
        say "-- sessions started from the trial:"
        cut -c1-300 "$dir/sessions.log" || true
        say ""
        say "-- kernel (drm, nvidia):"
        grep -i -E 'drm|nvidia|NVRM|Xid' "$dir/kernel.log" | cut -c1-300 || true
    } > "$dir/summary.txt"
    say "collected into $dir:"
    ls -l "$dir"
    say ""
    say "---------- summary.txt"
    cat "$dir/summary.txt"
}

teardown() {
    set +e
    [ "${torn:-0}" = 1 ] && return 0
    torn=1
    back=$(cat "$TRIAL_DIR/orig-vt" 2>/dev/null || true)
    [ -n "$back" ] || back=${orig:-}
    from=$(cat "$TRIAL_DIR/start-time" 2>/dev/null || true)
    [ -n "$from" ] || from=${start:-$(date +%s)}
    say ""
    say "stopping the trial"
    if systemctl is-active --quiet "$TRIAL_UNIT" || systemctl is-failed --quiet "$TRIAL_UNIT" ||
        [ "$(systemctl is-active "$TRIAL_UNIT" 2>/dev/null)" = activating ]; then
        run timeout 30 systemctl stop "$TRIAL_UNIT" || run systemctl kill -s KILL "$TRIAL_UNIT"
    fi
    if [ -n "$back" ]; then
        run chvt "$back"
        sleep 1
        [ "$DRY" = 1 ] || [ "$(active_vt)" = "$back" ] || run chvt "$back"
        say "active VT now: $(active_vt) (was $back before the trial)"
    else
        warn "the VT from before the trial is not known: switch back by hand (chvt N, or Ctrl+Alt+FN)"
    fi
    run systemctl stop "$TRIAL_WATCHDOG.timer" 2>/dev/null
    run systemctl reset-failed "$TRIAL_UNIT" "$TRIAL_WATCHDOG.service" "$TRIAL_WATCHDOG.timer" 2>/dev/null
    collect "$from" "${out:-/var/log/victi-greetd-trial/$(date -d "@$from" +%Y%m%d-%H%M%S 2>/dev/null || date +%Y%m%d-%H%M%S)}"
    run rm -rf "$TRIAL_DIR"
    return 0
}

if [ "$stop" = 1 ]; then
    [ -d "$TRIAL_DIR" ] || systemctl is-active --quiet "$TRIAL_UNIT" || { say "no trial is running"; exit 0; }
    teardown
    exit 0
fi

# ---------------------------------------------------------------- checks
[ -n "$vt" ] || die "VT is missing (see --help); check.sh names a free one"
case $vt in *[!0-9]* | '') die "VT is a number" ;; esac
[ "$vt" -ge 2 ] && [ "$vt" -le 63 ] || die "VT $vt: 2 to 63"
[ -n "$secs" ] || { [ "$real" = 1 ] && secs=600 || secs=120; }
case $secs in *[!0-9]* | '') die "SECONDS is a number" ;; esac
[ "$secs" -ge 20 ] || die "SECONDS: at least 20"
for p in greetd chvt systemd-run journalctl timeout; do
    if ! have "$p"; then
        if [ "$DRY" = 1 ]; then say "note: $p is not installed (the real run needs it)"; else die "$p is not installed"; fi
    fi
done
[ -f "$config" ] || die "no $config: run prepare.sh first"
base=$(greetd_command "$config")
case $base in *victi-greeter-session*) ;; *) die "$config does not run victi-greeter-session: run prepare.sh first" ;; esac
case $base in *'"'* | *\\*) die "$config's command has quotes or backslashes this script does not rewrite" ;; esac
getent passwd greeter >/dev/null 2>&1 || [ "$DRY" = 1 ] || die "no user greeter: prepare.sh"
if systemctl is-active --quiet "$TRIAL_UNIT" 2>/dev/null; then die "a trial runs already: trial.sh --stop"; fi
if systemctl is-active --quiet greetd.service 2>/dev/null; then warn "greetd.service runs too (on its own VT); the trial is independent of it"; fi
orig=$(active_vt)
case $orig in '' | *[!0-9]*) die "cannot tell the active VT (/sys/class/tty/tty0/active)" ;; esac
[ "$orig" != "$vt" ] || die "VT $vt is the one shown now"
if why=$(vt_user "$vt"); then die "VT $vt is in use: $why"; fi
is_root || say "(dry run as a user: whether a process holds /dev/tty$vt was not looked at)"
nauto=$(n_auto_vts)
[ "$vt" -gt "$nauto" ] || warn "VT $vt is not above logind's NAutoVTs ($nauto): logind could start a getty on it; a VT above $nauto is safer"
if [ "$real" = 1 ]; then
    g=$(graphical_user_sessions)
    if [ -n "$g" ] && [ "$force" = 0 ]; then
        say "graphical sessions are active:"
        printf '%s\n' "$g" | sed 's/^/  /'
        die "--real-sessions would start a second desktop next to these: log out of them first (or --force)"
    fi
fi

# ---------------------------------------------------------------- set up
# The trial's own login screen: the same command, plus limen's DRM log, its
# own memory, no power buttons, and (without --real-sessions) the stub
# session only.
cmd=$(printf '%s' "$base" | sed 's|^/usr/bin/env |/usr/bin/env RUST_LOG=info,limen::backend::drm=debug |')
case " $cmd " in *" -- "*) ;; *) cmd="$cmd --" ;; esac
cmd="$cmd --state-dir $TRIAL_STATE --no-power"
[ "$real" = 1 ] || cmd="$cmd --sessions-dir $TRIAL_DIR/sessions"

say "trial.sh (VictiDE greetd kit $KIT_VERSION)$([ "$DRY" = 1 ] && echo ': dry run, nothing is changed')"
say "VT now: $orig; the trial's VT: $vt; $secs s; sessions: $([ "$real" = 1 ] && echo 'the real ones' || echo 'the stub only')"

work=$(mktemp -d "${TMPDIR:-/tmp}/victi-greetd-trial.XXXXXX")
# shellcheck disable=SC2329 # called from the traps
cleanup_work() { rm -rf "$work"; }
trap cleanup_work EXIT
cat > "$work/config.toml" <<EOF
# The trial's greetd (victi-session packaging/greetd/trial.sh); removed when it ends.
[terminal]
vt = $vt
# greetd waits for this VT to be shown instead of switching to it at every
# start of the login screen: trial.sh switches once; whoever switches away
# (Ctrl+Alt+F$orig) stays away, even when greetd starts the login screen again.
switch = false

[general]
runfile = "$TRIAL_DIR/greetd.run"

[default_session]
command = "$cmd"
user = "greeter"
EOF
cat > "$work/trial.desktop" <<EOF
[Desktop Entry]
Name=Trial session (logs what it got, then the login screen again)
Comment=VictiDE greetd trial
Exec=$TRIAL_DIR/trial-session.sh
Type=Application
DesktopNames=victi-trial
EOF
cat > "$work/trial-session.sh" <<'EOF'
#!/bin/sh
# The trial's only session, run as the user who logged in: what it got goes
# to its output (the journal: greetd-session), a line goes to the screen, and
# after 5 s it ends, so greetd shows the login screen again.
say() { printf 'trial session: %s\n' "$*"; }
say "uid $(id -u), VT ${XDG_VTNR:-?}"
for v in XDG_SESSION_ID XDG_SESSION_TYPE XDG_SESSION_CLASS XDG_SESSION_DESKTOP XDG_CURRENT_DESKTOP DESKTOP_SESSION XDG_SEAT XDG_VTNR XDG_RUNTIME_DIR SHELL PATH; do
    eval "val=\${$v-(unset)}"
    say "$v=$val"
done
leaks=$(env | grep -E '^(GREETD_SOCK|WAYLAND_DISPLAY|WAYLAND_SOCKET|DISPLAY|LIMEN_[A-Z_]*|LIBSEAT_BACKEND)=' | cut -d= -f1 | tr '\n' ' ')
say "from the login screen: ${leaks:-nothing}"
if [ -n "${XDG_SESSION_ID:-}" ]; then
    loginctl show-session "$XDG_SESSION_ID" -p Id -p Type -p Class -p Seat -p VTNr -p TTY -p Service -p Desktop -p Active -p State -p Remote |
        sed 's/^/trial session: logind /'
fi
printf '\n\n   VictiDE login screen trial: the login worked.\n   The login screen comes back in 5 seconds.\n\n' > /dev/tty 2>/dev/null || true
sleep 5
say "done"
EOF

before=$(sessions_table)
if [ "$DRY" = 1 ]; then
    say "--- would write $TRIAL_DIR/config.toml:"
    cat "$work/config.toml"
    [ "$real" = 1 ] || { say "--- would write $TRIAL_DIR/sessions/trial.desktop and trial-session.sh:"; cat "$work/trial.desktop"; }
fi
run rm -rf "$TRIAL_DIR"
run install -d -m 0755 "$TRIAL_DIR" "$TRIAL_DIR/sessions"
# Kept between trials (a first trial's login is remembered by the next one).
if [ -d "$TRIAL_STATE" ]; then say "the trial's memory: $TRIAL_STATE (kept)"; else run install -d -o greeter -g greeter -m 0700 "$TRIAL_STATE"; fi
run install -m 0644 "$work/config.toml" "$TRIAL_DIR/config.toml"
if [ "$real" = 0 ]; then
    run install -m 0644 "$work/trial.desktop" "$TRIAL_DIR/sessions/trial.desktop"
    run install -m 0755 "$work/trial-session.sh" "$TRIAL_DIR/trial-session.sh"
fi
start=$(date +%s)
if [ "$DRY" = 0 ]; then
    printf '%s\n' "$orig" > "$TRIAL_DIR/orig-vt"
    printf '%s\n' "$start" > "$TRIAL_DIR/start-time"
    printf 'before %s trial %s seconds %s real-sessions %s\n' "$orig" "$vt" "$secs" "$real" > "$TRIAL_DIR/vt.txt"
    printf '%s\n' "$before" > "$TRIAL_DIR/sessions-before.txt"
fi

# The watchdog first: whatever happens next, the trial ends.
run systemd-run --unit="$TRIAL_WATCHDOG" --description="VictiDE greetd trial watchdog" \
    --on-active="$((secs + 30))" --timer-property=AccuracySec=1s \
    /bin/sh -c "timeout 40 systemctl stop $TRIAL_UNIT; systemctl kill -s KILL $TRIAL_UNIT; chvt $orig; sleep 2; chvt $orig; true"
trap 'cleanup_work; teardown' EXIT
trap 'exit 130' INT TERM HUP
run systemd-run --unit="${TRIAL_UNIT%.service}" --description="VictiDE greetd trial on VT $vt" \
    -p Restart=always -p RestartSec=1 -p StartLimitBurst=5 -p StartLimitIntervalSec=30 \
    -p TimeoutStopSec=15 -p KeyringMode=shared -p IgnoreSIGPIPE=no -p SendSIGHUP=yes \
    /usr/bin/greetd --config "$TRIAL_DIR/config.toml"
# greetd waits for its VT (switch = false): show it.
[ "$DRY" = 1 ] || sleep 1
run chvt "$vt"

say ""
say "The login screen should be on VT $vt now. The person at the machine looks and types; leave any time with Ctrl+Alt+F$orig."
say "Stop early from another shell: $here/trial.sh --stop"
if [ "$DRY" = 1 ]; then
    say "would wait up to $secs s, printing greetd's state and the active VT every 5 s"
    exit 0
fi
end=$((start + secs))
last=
while [ "$(date +%s)" -lt "$end" ]; do
    state=$(systemctl is-active "$TRIAL_UNIT" 2>/dev/null || true)
    restarts=$(systemctl show -p NRestarts --value "$TRIAL_UNIT" 2>/dev/null || echo '?')
    line="greetd=$state restarts=$restarts VT=$(active_vt)"
    now=$(date +%s)
    if [ "$line" != "$last" ] || [ $(((now - start) % 15)) -eq 0 ]; then
        say "t+$((now - start))s: $line"
        last=$line
    fi
    case $state in
        failed | inactive) say "the trial's greetd stopped for good ($state)"; break ;;
    esac
    sleep 1
done
exit 0
