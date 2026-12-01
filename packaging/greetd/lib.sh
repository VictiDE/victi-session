# shellcheck shell=sh
# Shared by check.sh, prepare.sh, stage.sh, trial.sh and switch.sh (sourced,
# never run). POSIX sh.

# The names below are used by the scripts that source this file.
# shellcheck disable=SC2034
KIT_VERSION=2
DRY=0
# The trial's fixed names.
TRIAL_UNIT=victi-greetd-trial.service
TRIAL_WATCHDOG=victi-greetd-trial-watchdog
TRIAL_DIR=/run/victi-greetd-trial
# What the trial's login screen remembers, kept from one trial to the next
# (TRIAL_DIR goes with each trial).
TRIAL_STATE=/var/lib/victi-greeter/trial
KIT_STATE=/var/lib/victi-greetd-kit

say() { printf '%s\n' "$*"; }
warn() { printf 'WARN: %s\n' "$*"; }
die() { printf 'ERROR: %s\n' "$*" >&2; exit 1; }

# One word as the shell would read it back.
q() {
    case $1 in
        '' | *[!A-Za-z0-9_@%+=:,./-]*) printf "'%s'" "$(printf '%s' "$1" | sed "s/'/'\\\\''/g")" ;;
        *) printf '%s' "$1" ;;
    esac
}

# A command line, quoted.
quoted() {
    out=
    for a in "$@"; do out="$out${out:+ }$(q "$a")"; done
    printf '%s' "$out"
}

# run CMD ARG...: says it, and does it unless --dry-run.
run() {
    if [ "$DRY" = 1 ]; then
        say "would run: $(quoted "$@")"
    else
        say "run: $(quoted "$@")"
        "$@"
    fi
}

is_root() { [ "$(id -u)" = 0 ]; }

need_root() {
    [ "$DRY" = 1 ] || is_root || die "run this as root (or with --dry-run to see what it would do)"
}

have() { command -v "$1" >/dev/null 2>&1; }

# The VT shown now, as a number ("" if unknown).
active_vt() {
    v=$(cat /sys/class/tty/tty0/active 2>/dev/null || true)
    printf '%s' "${v#tty}"
}

# Sessions logind knows: "ID USER CLASS TYPE STATE VT SERVICE" per line.
sessions_table() {
    have loginctl || return 0
    loginctl list-sessions --no-legend 2>/dev/null | while read -r id _rest; do
        [ -n "$id" ] || continue
        loginctl show-session "$id" -p Id -p Name -p Class -p Type -p State -p VTNr -p Service 2>/dev/null |
            awk -F= '{v[$1]=$2} END {
                printf "%s %s %s %s %s %s %s\n", v["Id"], v["Name"], v["Class"], (v["Type"]==""?"-":v["Type"]),
                    v["State"], (v["VTNr"]==""?0:v["VTNr"]), (v["Service"]==""?"-":v["Service"]) }'
    done
}

# Graphical sessions of users that are not over (wayland, x11 or mir; class
# user; active or online): "ID USER TYPE VT SERVICE" per line.
graphical_user_sessions() {
    sessions_table | awk '($3=="user" || $3=="user-early") && ($4=="wayland" || $4=="x11" || $4=="mir") &&
        ($5=="active" || $5=="online") { print $1, $2, $4, $6, $7 }'
}

# Whether VT N is used: a logind session on it, a getty on it, or a process
# holding /dev/ttyN open (that needs root to see). Prints the reason.
vt_user() {
    n=$1
    s=$(sessions_table | awk -v n="$n" '$6==n && $5!="closing" { print "logind session " $1 " (" $2 ", " $3 ", " $7 ")"; exit }')
    if [ -n "$s" ]; then say "$s"; return 0; fi
    for u in "getty@tty$n.service" "autovt@tty$n.service"; do
        if systemctl is-active --quiet "$u" 2>/dev/null; then say "$u is running"; return 0; fi
    done
    if is_root; then
        [ -n "${TTY_HOLDERS_READ:-}" ] || { TTY_HOLDERS=$(tty_holders); TTY_HOLDERS_READ=1; }
        p=$(printf '%s\n' "$TTY_HOLDERS" | awk -v t="/dev/tty$n" '$2==t { print $1; exit }')
        if [ -n "$p" ]; then
            say "process $p ($(tr '\0' ' ' < "/proc/$p/cmdline" 2>/dev/null | cut -c1-60)) has /dev/tty$n open"
            return 0
        fi
    fi
    return 1
}

# "PID /dev/ttyN" for every open VT of every process (root only).
tty_holders() {
    for fd in /proc/[0-9]*/fd/*; do
        t=$(readlink "$fd" 2>/dev/null) || continue
        case $t in /dev/tty[0-9]*) p=${fd#/proc/}; printf '%s %s\n' "${p%%/*}" "$t" ;; esac
    done
}

# logind's NAutoVTs (6 unless configured otherwise).
n_auto_vts() {
    n=$(systemd-analyze cat-config systemd/logind.conf 2>/dev/null | sed -n 's/^NAutoVTs=\([0-9]*\).*/\1/p' | tail -1)
    printf '%s' "${n:-6}"
}

# The command line of /etc/greetd/config.toml's default_session (or of FILE).
greetd_command() {
    sed -n 's/^[[:space:]]*command[[:space:]]*=[[:space:]]*"\(.*\)"[[:space:]]*$/\1/p' "${1:-/etc/greetd/config.toml}" 2>/dev/null | head -1
}

# Where victi-greeter-session is according to the configuration ("" if not ours).
configured_wrapper() {
    for w in $(greetd_command "${1:-/etc/greetd/config.toml}"); do
        case $w in */victi-greeter-session) printf '%s' "$w"; return 0 ;; esac
    done
    return 0
}

# Version of an installed package ("" if not installed or no pacman).
pkg_version() {
    have pacman || return 0
    pacman -Q "$1" 2>/dev/null | awk '{print $2}'
}
