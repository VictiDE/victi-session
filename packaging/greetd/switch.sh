#!/bin/sh
# switch.sh to-greetd|to-sddm [--dry-run] [--at-next-boot | --now-and-end-sessions]
#
# The real switch of display managers. It enables one (which points
# display-manager.service at it) and disables the other, and then, unless
# --at-next-boot, stops the old one and starts the new one now.
#
# Stopping a display manager ends the sessions it started. So while any
# user's graphical session is active (loginctl), switch.sh does not switch
# now unless --now-and-end-sessions says so:
# - to-greetd then changes nothing and exits with 3 (log out first, or use
#   --at-next-boot and reboot, or --now-and-end-sessions);
# - to-sddm still enables SDDM and disables greetd (from the next boot on)
#   and says so; it always gets as far as it can, whatever state a
#   half-finished switch left (a failed greetd, both enabled, the alias
#   pointing elsewhere, a trial still running).
# Exit status: 0 done (or nothing to do), 1 an error, 3 refused.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source-path=SCRIPTDIR source=lib.sh
. "$here/lib.sh"

dir='' when=auto
while [ $# -gt 0 ]; do
    case $1 in
        to-greetd | to-sddm) dir=$1; shift ;;
        --dry-run) DRY=1; shift ;;
        --at-next-boot) when=boot; shift ;;
        --now-and-end-sessions) when=now; shift ;;
        -h | --help) sed -n '2,19p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) die "unknown argument '$1' (see --help)" ;;
    esac
done
[ -n "$dir" ] || die "to-greetd or to-sddm (see --help)"
need_root
say "switch.sh $dir (VictiDE greetd kit $KIT_VERSION)$([ "$DRY" = 1 ] && echo ': dry run, nothing is changed')"
say "before: display-manager.service -> $(readlink /etc/systemd/system/display-manager.service 2>/dev/null || echo '(none)');" \
    "sddm enabled=$(systemctl is-enabled sddm.service 2>/dev/null || true) active=$(systemctl is-active sddm.service 2>/dev/null || true);" \
    "greetd enabled=$(systemctl is-enabled greetd.service 2>/dev/null || true) active=$(systemctl is-active greetd.service 2>/dev/null || true)"

g=$(graphical_user_sessions)
if [ -n "$g" ]; then
    say "graphical sessions active now:"
    printf '%s\n' "$g" | sed 's/^/  /'
fi
now=0
case $when in
    now) now=1 ;;
    boot) now=0 ;;
    auto) [ -z "$g" ] && now=1 ;;
esac

# Wait until UNIT is active, at most SECONDS; say how it went.
wait_active() {
    [ "$DRY" = 1 ] && return 0
    i=0
    while [ $i -lt "$2" ]; do
        systemctl is-active --quiet "$1" && return 0
        sleep 1; i=$((i + 1))
    done
    return 1
}

stop_unit() {
    systemctl is-active --quiet "$1" 2>/dev/null || [ "$(systemctl is-active "$1" 2>/dev/null)" = activating ] || return 0
    run timeout 40 systemctl stop "$1" || run systemctl kill -s KILL "$1" || true
}

if [ "$dir" = to-greetd ]; then
    if [ -n "$g" ] && [ "$when" = auto ]; then
        say "REFUSED: switching now would end these sessions. Log out first, or:"
        say "  $0 to-greetd --at-next-boot          (greetd from the next boot on; then reboot)"
        say "  $0 to-greetd --now-and-end-sessions  (ends them now)"
        exit 3
    fi
    have greetd || die "greetd is not installed"
    [ -n "$(configured_wrapper)" ] || die "/etc/greetd/config.toml does not run victi-greeter-session: prepare.sh first"
    w=$(configured_wrapper)
    [ -x "$w" ] || die "$w is not there: stage.sh or the victi-greeter package"
    getent passwd greeter >/dev/null 2>&1 || die "no user greeter: prepare.sh"
    if [ "$DRY" = 0 ]; then
        install -d -m 0755 "$KIT_STATE"
        printf 'sddm\n' > "$KIT_STATE/previous-display-manager"
    fi
    stop_unit "$TRIAL_UNIT"
    run systemctl disable sddm.service
    run systemctl enable --force greetd.service
    if [ "$now" = 1 ]; then
        stop_unit sddm.service
        run systemctl reset-failed greetd.service || true
        since=$(date +%s)
        run systemctl start greetd.service
        if wait_active greetd.service 10; then
            say "greetd is active; its log: journalctl -b -u greetd, the login screen: journalctl -b -t victi-greeter"
        else
            warn "greetd is not active after 10 s: $(systemctl is-active greetd.service 2>/dev/null || true); back: $0 to-sddm"
            exit 1
        fi
        if [ "$DRY" = 0 ]; then
            i=0
            while [ $i -lt 30 ] && ! journalctl -b -t victi-greeter --since "@$since" -o cat 2>/dev/null | grep -qx shown; do
                sleep 1; i=$((i + 1))
            done
            if [ $i -lt 30 ]; then
                say "the login screen is shown (victi-greeter said 'shown' after ${i} s)"
            else
                warn "victi-greeter did not say 'shown' within 30 s; its last lines:"
                journalctl -b -t victi-greeter -u greetd --since "@$since" -o short-precise --no-pager 2>/dev/null | tail -30
                say "back to SDDM: $0 to-sddm --now-and-end-sessions"
                exit 1
            fi
        fi
    else
        say "greetd is the display manager from the next boot on (SDDM keeps running until then)"
    fi
else
    # to-sddm: as far as it can get, whatever happens on the way.
    set +e
    fail=0
    stop_unit "$TRIAL_UNIT"
    run systemctl disable greetd.service || fail=1
    run systemctl enable --force sddm.service || fail=1
    if [ "$now" = 1 ]; then
        stop_unit greetd.service
        run systemctl reset-failed greetd.service sddm.service
        run systemctl start sddm.service || fail=1
        if wait_active sddm.service 10; then say "SDDM is active"; else warn "SDDM is not active after 10 s"; fail=1; fi
    elif systemctl is-active --quiet sddm.service 2>/dev/null; then
        say "SDDM runs now and is the display manager from the next boot on as well"
    else
        say "SDDM is the display manager from the next boot on; greetd keeps running until then (switch now: $0 to-sddm --now-and-end-sessions, or reboot)"
    fi
    [ "$DRY" = 1 ] || rm -f "$KIT_STATE/previous-display-manager"
    set -e
    [ "$fail" = 0 ] || { warn "something failed above; SDDM by hand: systemctl disable greetd; systemctl enable --force sddm; systemctl stop greetd; systemctl start sddm"; exit 1; }
fi
say "after: display-manager.service -> $(readlink /etc/systemd/system/display-manager.service 2>/dev/null || echo '(none)');" \
    "sddm enabled=$(systemctl is-enabled sddm.service 2>/dev/null || true) active=$(systemctl is-active sddm.service 2>/dev/null || true);" \
    "greetd enabled=$(systemctl is-enabled greetd.service 2>/dev/null || true) active=$(systemctl is-active greetd.service 2>/dev/null || true)"
