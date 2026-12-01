#!/bin/sh
# check.sh [--dry-run] [--trial-vt N]
#
# Says what this machine has for VictiDE's login screen on greetd, and what
# is missing. Changes nothing (--dry-run is accepted and changes nothing
# either). Run it as root for every fact (a process holding a VT, the
# greeter's directories); as another user it says what it could not see.
# Ends with READY (everything trial.sh and switch.sh need is there) or
# MISSING and the list. Exit status: 0 READY, 1 MISSING.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source-path=SCRIPTDIR source=lib.sh
. "$here/lib.sh"

trial_vt=
while [ $# -gt 0 ]; do
    case $1 in
        --dry-run) DRY=1; shift ;;
        --trial-vt) [ $# -ge 2 ] || die "--trial-vt needs a number"; trial_vt=$2; shift 2 ;;
        -h | --help) sed -n '2,10p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) die "unknown argument '$1' (see --help)" ;;
    esac
done

missing=
miss() { missing="$missing
  - $*"; say "MISSING: $*"; }
ok() { say "ok: $*"; }
section() { printf '\n== %s\n' "$*"; }

say "check.sh (VictiDE greetd kit $KIT_VERSION) on $(uname -n), $(date '+%F %T %z')"
is_root || say "(not root: processes holding VTs and root-only files are not looked at)"
[ "$DRY" = 1 ] && say "(--dry-run: check.sh changes nothing anyway)"

section "Kernel"
kernel=$(uname -r)
say "kernel $kernel"
km=$(printf '%s' "$kernel" | cut -d. -f1)
kn=$(printf '%s' "$kernel" | cut -d. -f2)
if [ "$km" -gt 6 ] || { [ "$km" -eq 6 ] && [ "$kn" -ge 9 ]; }; then
    ok "kernel >= 6.9: limen can leave its last frame at exit (DRM_IOCTL_MODE_CLOSEFB)"
else
    warn "kernel < 6.9: the monitors go dark between the login screen and the session (no CLOSEFB)"
fi

section "Graphics (NVIDIA)"
if [ -r /sys/module/nvidia_drm/parameters/modeset ]; then
    modeset=$(cat /sys/module/nvidia_drm/parameters/modeset)
    fbdev=$(cat /sys/module/nvidia_drm/parameters/fbdev 2>/dev/null || echo '?')
    say "nvidia_drm modeset=$modeset fbdev=$fbdev; driver: $(sed -n 1p /proc/driver/nvidia/version 2>/dev/null | sed 's/  */ /g')"
    if [ "$modeset" = Y ]; then ok "nvidia_drm.modeset=Y (atomic KMS for limen)"
    else miss "nvidia_drm.modeset is not Y: limen's DRM backend needs it (nvidia_drm.modeset=1)"; fi
    [ "$fbdev" = Y ] && say "note: nvidia_drm.fbdev=Y: a text console exists on the GPU; it may show for a moment when the VT goes back to text mode (between login screen and session, after a crash)"
    if [ -r /proc/driver/nvidia/params ]; then
        mode=$(sed -n 's/^DeviceFileMode: //p' /proc/driver/nvidia/params)
        say "NVIDIA device files: mode $(printf '%o' "${mode:-0}") ($(stat -c '%A %U:%G' /dev/nvidiactl 2>/dev/null))"
        if [ "${mode:-0}" = 438 ]; then ok "/dev/nvidia* are 0666: the greeter user needs no group for Vulkan"
        else warn "/dev/nvidia* are not 0666: Vulkan as the greeter user may fail"; fi
    fi
else
    say "no nvidia_drm module loaded"
fi
for c in /dev/dri/card*; do
    [ -e "$c" ] && say "$c: $(stat -c '%A %U:%G' "$c") (logind hands it to the session on the active VT; no group needed)"
done
for s in /sys/class/drm/card*-*/status; do
    [ -r "$s" ] || continue
    n=${s%/status}; n=${n##*/}
    say "connector ${n#card*-}: $(cat "$s")"
done

section "Display manager"
dm=$(readlink /etc/systemd/system/display-manager.service 2>/dev/null || true)
say "display-manager.service -> ${dm:-(none)}"
for u in sddm greetd; do
    say "$u.service: enabled=$(systemctl is-enabled "$u.service" 2>/dev/null || true) active=$(systemctl is-active "$u.service" 2>/dev/null || true)"
done
if systemctl is-active --quiet "$TRIAL_UNIT" 2>/dev/null; then warn "a trial is running ($TRIAL_UNIT): trial.sh --stop ends it"; fi
say "active VT: $(active_vt)"

section "Sessions (logind): ID USER CLASS TYPE STATE VT SERVICE"
sessions_table | sort -n
g=$(graphical_user_sessions)
if [ -n "$g" ]; then
    say "graphical user sessions now (switch.sh will not end them without --now-and-end-sessions):"
    printf '%s\n' "$g" | sed 's/^/  /'
fi

section "VTs"
nauto=$(n_auto_vts)
say "logind NAutoVTs=$nauto (VTs above it never get a getty by themselves)"
# Who holds which VT, read once (root only; vt_user runs in subshells).
if is_root; then TTY_HOLDERS=$(tty_holders); TTY_HOLDERS_READ=1; fi
free=
i=1
while [ $i -le 12 ]; do
    if why=$(vt_user $i); then
        say "tty$i: in use: $why"
    else
        say "tty$i: free"
        if [ $i -gt "$nauto" ] && [ -z "$free" ]; then free=$i; fi
    fi
    i=$((i + 1))
done
if [ -n "$trial_vt" ]; then
    if why=$(vt_user "$trial_vt"); then miss "tty$trial_vt is in use ($why): pick a free VT for trial.sh"
    elif [ "$trial_vt" -le "$nauto" ]; then warn "tty$trial_vt is <= NAutoVTs ($nauto): logind may start a getty there; a VT above $nauto is better"
    else ok "tty$trial_vt is free for trial.sh"; fi
elif [ -n "$free" ]; then
    ok "first free VT above NAutoVTs: $free (for trial.sh $free)"
else
    miss "no free VT above NAutoVTs ($nauto) for trial.sh"
fi

section "seatd"
seatd_state=$(systemctl is-active seatd.service 2>/dev/null || true)
say "seatd: installed=$(have seatd && echo yes || echo no) enabled=$(systemctl is-enabled seatd.service 2>/dev/null || true) active=$seatd_state"
if [ "$seatd_state" = active ]; then
    warn "seatd runs: limen must take the seat from logind (greetd registers a logind session); the configuration sets LIBSEAT_BACKEND=logind, so this does not matter as long as that stays"
else
    ok "seatd does not run: libseat uses logind"
fi
say "group seat: $(getent group seat 2>/dev/null || echo '(none)')"

section "greetd"
gv=$(pkg_version greetd)
if have greetd; then
    ok "greetd installed (${gv:-version unknown}) at $(command -v greetd)"
    case $gv in 0.10.*) ;; '') ;; *) warn "greetd $gv: this kit was checked against 0.10.3" ;; esac
else
    miss "greetd is not installed: pacman -S --needed greetd"
fi
[ -f /usr/lib/systemd/system/greetd.service ] && say "greetd.service: $(grep -E '^(Restart|RestartSec|StartLimitBurst|StartLimitInterval|Conflicts)=' /usr/lib/systemd/system/greetd.service | tr '\n' ' ')"
if [ -f /etc/pam.d/greetd ]; then
    ok "/etc/pam.d/greetd (users' logins): $(grep -v '^#' /etc/pam.d/greetd | grep -v '^$' | awk '{print $1 ":" $3}' | tr '\n' ' ')"
    if grep -q 'system-local-login\|system-login' /etc/pam.d/greetd && grep -q pam_systemd /etc/pam.d/system-login 2>/dev/null; then
        ok "pam_systemd is in its session stack (system-login): logind sessions with class, type, seat and VT"
    else
        warn "cannot see pam_systemd in greetd's PAM stack: logind would not know the sessions"
    fi
else
    miss "/etc/pam.d/greetd (greetd's package installs it)"
fi
if [ -f /etc/pam.d/greetd-greeter ]; then say "/etc/pam.d/greetd-greeter: the login screen's own session uses it"
else say "no /etc/pam.d/greetd-greeter: the login screen's session uses 'greetd' too (account and session stacks, no authentication)"; fi
deny=$(sed -n 's/^[[:space:]]*deny[[:space:]]*=[[:space:]]*\([0-9]*\).*/\1/p' /etc/security/faillock.conf 2>/dev/null | tail -1)
say "pam_faillock deny=${deny:-3 (default)}$([ "${deny:-3}" = 0 ] && echo ': accounts are never locked' || echo ': that many wrong passwords lock the account for unlock_time')"

section "Passwords: the keyring opened with the login password"
# Not required for the login screen: what is missing here is said, not counted.
gk=$(pkg_version gnome-keyring)
if have gnome-keyring-daemon; then ok "gnome-keyring ${gk:-(version unknown)}: $(command -v gnome-keyring-daemon)"
else warn "gnome-keyring is not installed: no Secret Service at login (pacman -S gnome-keyring libsecret)"; fi
for m in pam_gnome_keyring.so pam_kwallet5.so; do
    if p=$(pam_module "$m"); then say "PAM module $m: $p"; else say "PAM module $m: not installed"; fi
done
if [ -f /etc/pam.d/greetd ]; then
    st=$(pam_keyring_state /etc/pam.d/greetd)
    ours=$(grep -c -x -F "$KEYRING_MARK" /etc/pam.d/greetd 2>/dev/null || true)
    if [ "$st" = none ]; then
        warn "/etc/pam.d/greetd opens no keyring: programs ask for the keyring's password after a login through greetd (prepare.sh --keyring gnome)"
    else
        ok "/etc/pam.d/greetd opens: $st$([ "${ours:-0}" -gt 0 ] && echo " ($ours lines of prepare.sh's)")"
    fi
    [ -f "$KIT_STATE/greetd.pam.orig" ] && say "greetd's own PAM file is kept as $KIT_STATE/greetd.pam.orig"
fi
# SDDM's stack is SDDM's: read, never changed here.
[ -f /etc/pam.d/sddm ] && say "/etc/pam.d/sddm (SDDM, untouched) opens: $(pam_keyring_state /etc/pam.d/sddm)"
if [ -f /etc/pam.d/victi-lock ]; then
    lk=$(pam_keyring_state /etc/pam.d/victi-lock)
    if [ "$lk" = none ] && grep -q '^[[:space:]]*auth[[:space:]]*include[[:space:]]*login' /etc/pam.d/victi-lock; then
        lk="through login: $(pam_keyring_state /etc/pam.d/login)"
    fi
    say "/etc/pam.d/victi-lock (the screen lock) unlocks: $lk"
fi
for p in /usr/lib/gcr-prompter /usr/libexec/gcr-prompter /usr/lib/gcr4/gcr-prompter; do
    [ -x "$p" ] && { say "gcr's prompter (a keyring whose password differs asks through it): $p"; break; }
done
for p in /usr/lib/pam_kwallet_init /usr/libexec/pam_kwallet_init; do
    [ -x "$p" ] && { say "kwallet-pam's pam_kwallet_init (victi-session --keyring kwallet runs it): $p"; break; }
done

section "The greeter user"
if pw=$(getent passwd greeter); then
    ok "greeter: $pw"
    say "groups: $(id -nG greeter 2>/dev/null)"
    case " $(id -nG greeter 2>/dev/null) " in *" seat "*) warn "greeter is in group seat: if seatd ran, libseat could pick it (the configuration forces logind)" ;; esac
else
    miss "no user greeter: pacman -S greetd makes it (or systemd-sysusers)"
fi
for d in /var/lib/victi-greeter /var/lib/victi-greeter/cache; do
    if [ -d "$d" ]; then
        st=$(stat -c '%a %U:%G' "$d")
        if [ "$st" = "700 greeter:greeter" ]; then ok "$d ($st)"; else miss "$d is $st, not 700 greeter:greeter (prepare.sh)"; fi
    else
        miss "$d (prepare.sh makes it)"
    fi
done

pub=/var/lib/victi-greeter-public
if [ -d "$pub" ]; then
    st=$(stat -c '%a %U:%G' "$pub")
    if [ "$st" = "3733 root:greeter" ]; then ok "$pub ($st): sessions publish their wallpaper here"
    else warn "$pub is $st, not 3733 root:greeter: the login screen may not show people's wallpapers (prepare.sh)"; fi
else
    warn "no $pub: the login screen shows its own backdrop, not people's wallpapers (prepare.sh, or the package's tmpfiles line)"
fi

section "/etc/greetd/config.toml"
if [ -f /etc/greetd/config.toml ]; then
    grep -v '^[[:space:]]*#' /etc/greetd/config.toml | grep -v '^[[:space:]]*$' | sed 's/^/  /'
    wrapper=$(configured_wrapper)
    if [ -n "$wrapper" ]; then ok "it runs $wrapper"; else miss "it does not run victi-greeter-session (prepare.sh writes it)"; fi
    vt=$(sed -n 's/^[[:space:]]*vt[[:space:]]*=[[:space:]]*"\{0,1\}\([a-z0-9]*\)"\{0,1\}.*/\1/p' /etc/greetd/config.toml | head -1)
    say "its VT: ${vt:-?}"
else
    wrapper=
    miss "/etc/greetd/config.toml (prepare.sh writes it)"
fi

section "limen and victi-greeter"
if have limen; then
    feats=$(limen --features 2>/dev/null | tr '\n' ' ')
    say "limen $(pkg_version limen) at $(command -v limen): features $feats"
    for f in kiosk backend-drm drm-keep-frame; do
        case " $feats " in *" $f "*) ok "limen has $f" ;; *) miss "limen has no '$f' (limen --features)" ;; esac
    done
else
    miss "limen is not installed"
fi
[ -n "$wrapper" ] || wrapper=$(command -v victi-greeter-session 2>/dev/null || true)
if [ -n "$wrapper" ] && [ -x "$wrapper" ]; then
    greeter=$(dirname "$wrapper")/victi-greeter
    if [ -x "$greeter" ]; then
        ok "victi-greeter-session and victi-greeter in $(dirname "$wrapper")"
        prefix=$(dirname "$(dirname "$wrapper")")
        if [ -f "$prefix/share/victi/scenes/greeter/greeter.scn" ]; then ok "scene $prefix/share/victi/scenes/greeter/greeter.scn"
        elif [ -f /usr/share/victi/scenes/greeter/greeter.scn ]; then ok "scene /usr/share/victi/scenes/greeter/greeter.scn"
        else miss "the greeter's scene (greeter.scn)"; fi
        if "$greeter" --help 2>/dev/null | grep -q -- --login-shell; then
            ok "victi-greeter knows --login-shell (built from the greetd branch or later)"
        else
            miss "this victi-greeter is older than the greetd branch (no --login-shell): stage.sh a newer build"
        fi
        rev=
        for r in "$prefix/REVISION" "$prefix/share/doc/victi-greeter/REVISION"; do [ -f "$r" ] && rev=$(tr '\n' ' ' < "$r"); done
        say "victi-greeter build: ${rev:-(no REVISION file)}"
        lv=$(pkg_version limen); gv2=$(pkg_version victi-greeter)
        if [ -n "$gv2" ] && [ "$prefix" = /usr ]; then
            if [ "${gv2%-*}" = "${lv%-*}" ]; then ok "victi-greeter $gv2 and limen $lv are the same version"
            else warn "victi-greeter $gv2 and limen $lv differ: the greeter only needs limen's kiosk mode, but keep them together"; fi
        else
            say "victi-greeter is not the package (staged in $prefix); limen is ${lv:-?}"
        fi
    else
        miss "no victi-greeter next to $wrapper"
    fi
else
    miss "victi-greeter-session is not installed (stage.sh, or the victi-greeter package)"
fi
if have systemd-cat; then ok "systemd-cat (the login screen's output to the journal)"; else miss "systemd-cat"; fi

section "Keyboard and monitors of the login screen"
if [ -f /etc/victi/limen.toml ]; then
    ok "/etc/victi/limen.toml:"
    grep -v '^[[:space:]]*#' /etc/victi/limen.toml | grep -v '^[[:space:]]*$' | sed 's/^/  /'
    grep -q '^[[:space:]]*layout[[:space:]]*=' /etc/victi/limen.toml || warn "/etc/victi/limen.toml names no layout: limen takes localed's"
else
    say "no /etc/victi/limen.toml: the login screen takes localed's layouts"
fi
say "localed: $(localectl status 2>/dev/null | sed -n 's/^ *\(X11 Layout\|X11 Variant\|X11 Options\): */\1=/p' | tr '\n' ' ')"
if [ ! -f /etc/victi/limen.toml ] && ! localectl status 2>/dev/null | grep -q 'X11 Layout:.*,'; then
    miss "only one keyboard layout on the login screen: prepare.sh --layout us,ru --options grp:alt_shift_toggle (or localectl set-x11-keymap)"
fi
if [ -f /etc/victi/victi.toml ]; then ok "/etc/victi/victi.toml (the login screen's look)"; else say "no /etc/victi/victi.toml: the login screen's default look"; fi

section "Accounts the login screen lists"
min=$(awk '$1=="UID_MIN"{print $2}' /etc/login.defs 2>/dev/null); max=$(awk '$1=="UID_MAX"{print $2}' /etc/login.defs 2>/dev/null)
getent passwd | awk -F: -v min="${min:-1000}" -v max="${max:-60000}" '$3>=min && $3<=max { print "  " $1 " (uid " $3 ", " $7 ")" }'
[ -d /var/lib/AccountsService/icons ] && say "AccountsService icons: $(find /var/lib/AccountsService/icons -mindepth 1 -maxdepth 1 2>/dev/null | wc -l) (directory mode $(stat -c %a /var/lib/AccountsService/icons))"

printf '\n'
if [ -z "$missing" ]; then
    say "READY"
    exit 0
fi
say "MISSING:$missing"
exit 1
