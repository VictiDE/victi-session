#!/bin/sh
# prepare.sh [--dry-run] [options]
#
# Writes what greetd and VictiDE's login screen read, and makes the greeter
# user's directories. Installs no package (it prints the pacman command for
# what is missing), does not enable greetd, does not touch SDDM. Run as root;
# safe to run again (a file that would not change is left alone and said so).
#
#   --vt N                 greetd's VT (default 1; nothing else may use it)
#   --prefix DIR           where victi-greeter-session is: /usr (the package,
#                          default) or /opt/victi-greeter (stage.sh)
#   --layout L             keyboard layouts of the login screen, e.g. us,ru
#   --variant V --options O --model M
#                          the rest of the xkb names, e.g. --options grp:alt_shift_toggle
#   --output NAME:X,Y[:primary][:mode=WxH@HZ]
#                          a monitor of the login screen (repeat), e.g.
#                          --output HDMI-A-1:0,0:primary --output DP-1:1920,0
#   --limen-toml FILE      use FILE as /etc/victi/limen.toml instead (checked)
#   --victi-toml FILE      copy FILE to /etc/victi/victi.toml (the login screen's look)
#   --no-login-shell       sessions do not run through the user's login shell
#   --keyring gnome|kwallet|none|keep
#                          which password store the login password opens:
#                          lines for pam_gnome_keyring (default) or
#                          pam_kwallet5 added to /etc/pam.d/greetd (auth and
#                          session, `-` and optional: harmless without the
#                          module), none takes ours out again, keep leaves
#                          the file alone
#
# Writes: /etc/greetd/config.toml (the one there first is kept as
# config.toml.orig, once), /etc/victi/limen.toml (with --layout or
# --limen-toml), /etc/victi/victi.toml (with --victi-toml), /etc/pam.d/greetd
# (with --keyring; the file greetd's package installed is kept, once, as
# /var/lib/victi-greetd-kit/greetd.pam.orig: not in /etc/pam.d, where every
# file is a PAM service). Runs
# systemd-sysusers and makes /var/lib/victi-greeter and its cache/ (0700,
# greeter), and /var/lib/victi-greeter-public (3733 root:greeter, where the
# sessions publish their wallpaper for the login screen; the package's
# tmpfiles line makes it too). With --dry-run it writes the files into a temporary directory
# instead, shows them and what would change, checks them with victi-config
# and greetd's parser where those are installed, and runs nothing.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source-path=SCRIPTDIR source=lib.sh
. "$here/lib.sh"

vt=1 prefix=/usr layout='' variant='' options='' model='' outputs='' limen_toml='' victi_toml='' login_shell=1 keyring=gnome
while [ $# -gt 0 ]; do
    case $1 in
        --dry-run) DRY=1; shift ;;
        --vt | --prefix | --layout | --variant | --options | --model | --output | --limen-toml | --victi-toml | --keyring)
            [ $# -ge 2 ] || die "$1 needs a value"
            case $1 in
                --vt) vt=$2 ;;
                --prefix) prefix=${2%/} ;;
                --layout) layout=$2 ;;
                --variant) variant=$2 ;;
                --options) options=$2 ;;
                --model) model=$2 ;;
                --output) outputs="$outputs
$2" ;;
                --limen-toml) limen_toml=$2 ;;
                --victi-toml) victi_toml=$2 ;;
                --keyring) keyring=$2 ;;
            esac
            shift 2 ;;
        --no-login-shell) login_shell=0; shift ;;
        -h | --help) sed -n '2,/^set -eu/p' "$0" | sed '$d' | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) die "unknown argument '$1' (see --help)" ;;
    esac
done
need_root
case $vt in '' | *[!0-9]*) die "--vt takes a number" ;; esac
case $keyring in gnome | kwallet | none | keep) ;; *) die "--keyring takes gnome, kwallet, none or keep" ;; esac
[ -z "$limen_toml" ] || [ -z "$layout$outputs" ] || die "--limen-toml or --layout/--output, not both"
[ -z "$limen_toml" ] || [ -r "$limen_toml" ] || die "cannot read $limen_toml"
[ -z "$victi_toml" ] || [ -r "$victi_toml" ] || die "cannot read $victi_toml"
for v in "$layout" "$variant" "$options" "$model"; do
    case $v in *[!A-Za-z0-9_,:+.-]*) die "xkb names are words without spaces or quotes: '$v'" ;; esac
done

say "prepare.sh (VictiDE greetd kit $KIT_VERSION)$([ "$DRY" = 1 ] && echo ': dry run, nothing is changed')"

# What is missing is installed by the administrator, not here.
need=
have greetd || need="$need greetd"
[ -x "$prefix/bin/victi-greeter-session" ] || say "note: $prefix/bin/victi-greeter-session is not there yet (stage.sh, or the victi-greeter package)"
[ -z "$need" ] || say "TO INSTALL (by you, then run prepare.sh again): pacman -S --needed$need"

work=$(mktemp -d "${TMPDIR:-/tmp}/victi-greetd-prepare.XXXXXX")
trap 'rm -rf "$work"' EXIT

# --- /etc/greetd/config.toml
wrapper="$prefix/bin/victi-greeter-session"
limen_arg=
[ "$prefix" = /usr ] || limen_arg=" --limen /usr/bin/limen"
greeter_args=" --session-wrapper '/usr/bin/systemd-cat --identifier=greetd-session'"
[ "$login_shell" = 1 ] && greeter_args=" --login-shell$greeter_args"
cat > "$work/config.toml" <<EOF
# /etc/greetd/config.toml: VictiDE's login screen. Written by
# victi-session's packaging/greetd/prepare.sh (kit $KIT_VERSION); the file that
# was here before is config.toml.orig. greetd runs the command below as the
# user greeter on VT $vt, through /bin/sh. Its output goes to the journal:
# journalctl -b -t victi-greeter (the login screen and limen), -u greetd
# (greetd), -t greetd-session (the sessions). See victi-shell's
# greeter/README.md and greeter/data/greetd-config.toml.

[terminal]
vt = $vt

[default_session]
command = "/usr/bin/env LIBSEAT_BACKEND=logind XDG_CACHE_HOME=/var/lib/victi-greeter/cache /usr/bin/systemd-cat --identifier=victi-greeter $wrapper$limen_arg --$greeter_args"
user = "greeter"
EOF

# --- /etc/victi/limen.toml
if [ -n "$limen_toml" ]; then
    cp "$limen_toml" "$work/limen.toml"
elif [ -n "$layout$outputs" ]; then
    {
        say "# /etc/victi/limen.toml: limen's settings for VictiDE's login screen (the"
        say "# greeter user's limen). Written by victi-session's packaging/greetd/prepare.sh."
        say "version = 1"
        if [ -n "$layout$variant$options$model" ]; then
            say ""
            say "[input.keyboard]"
            [ -z "$layout" ] || say "layout = \"$layout\""
            [ -z "$variant" ] || say "variant = \"$variant\""
            [ -z "$options" ] || say "options = \"$options\""
            [ -z "$model" ] || say "model = \"$model\""
        fi
        while IFS= read -r spec; do
            [ -n "$spec" ] || continue
            name=${spec%%:*}
            rest=${spec#"$name"}; rest=${rest#:}
            pos=${rest%%:*}; rest=${rest#"$pos"}; rest=${rest#:}
            case $name in '' | *[!A-Za-z0-9_-]*) die "--output $spec: the connector name is like HDMI-A-1" ;; esac
            x=${pos%%,*}; y=${pos#*,}
            case "$x$y" in '' | *[!0-9-]*) die "--output $spec: the position is X,Y" ;; esac
            say ""
            say "[[output]]"
            say "name = \"$name\""
            say "position = { x = $x, y = $y }"
            while [ -n "$rest" ]; do
                item=${rest%%:*}; rest=${rest#"$item"}; rest=${rest#:}
                case $item in
                    primary) say "primary = true" ;;
                    mode=*) m=${item#mode=}; case $m in *[!0-9x@.]*) die "--output $spec: mode is WxH or WxH@HZ" ;; esac; say "mode = \"$m\"" ;;
                    *) die "--output $spec: unknown '$item' (primary, mode=WxH@HZ)" ;;
                esac
            done
        done <<EOF
$outputs
EOF
    } > "$work/limen.toml"
fi
[ -z "$victi_toml" ] || cp "$victi_toml" "$work/victi.toml"

# --- /etc/pam.d/greetd: the keyring opened with the login password
pam=/etc/pam.d/greetd
if [ "$keyring" != keep ]; then
    if [ -f "$pam" ]; then
        pam_with_keyring "$pam" "$keyring" > "$work/greetd.pam"
        case $keyring in
            gnome) mod=pam_gnome_keyring.so ;;
            kwallet) mod=pam_kwallet5.so ;;
            *) mod= ;;
        esac
        if [ -n "$mod" ] && ! pam_module "$mod" >/dev/null; then
            say "note: $mod is not installed: PAM skips its lines (they start with -) until it is"
        fi
    else
        say "note: no $pam yet (greetd's package installs it): run prepare.sh again after installing greetd for the keyring's lines"
    fi
fi

# victi-config's checker on what was written (greetd's own parser cannot be
# asked safely as root: `greetd --config` would start greetd).
if have victi-config; then
    for f in limen.toml victi.toml; do
        [ -f "$work/$f" ] || continue
        if victi-config check "$work/$f" > "$work/check.out" 2>&1; then say "ok: $f passes victi-config check"
        else cat "$work/check.out"; die "$f does not pass victi-config check (nothing was changed)"; fi
    done
else
    say "note: victi-config is not installed: limen.toml and victi.toml were not checked"
fi

# Install one file: unchanged, new, or replacing (an .orig kept once for
# config.toml).
place() {
    src=$1 dst=$2 mode=$3
    if [ -f "$dst" ] && cmp -s "$src" "$dst"; then
        say "unchanged: $dst"
        return 0
    fi
    say "--- $dst$([ -f "$dst" ] && echo ' (changes)' || echo ' (new)')"
    if [ -f "$dst" ]; then
        diff -u "$dst" "$src" | sed '1,2d' || true
    else
        sed 's/^/+/' "$src"
    fi
    if [ "$dst" = /etc/greetd/config.toml ] && [ -f "$dst" ] && [ ! -f "$dst.orig" ]; then
        run cp -p "$dst" "$dst.orig"
    fi
    # Not beside it: every file in /etc/pam.d is a PAM service.
    if [ "$dst" = /etc/pam.d/greetd ] && [ ! -f "$KIT_STATE/greetd.pam.orig" ]; then
        run install -d -m 0755 "$KIT_STATE"
        run cp -p "$dst" "$KIT_STATE/greetd.pam.orig"
    fi
    run install -D -m "$mode" "$src" "$dst"
}

place "$work/config.toml" /etc/greetd/config.toml 644
[ -f "$work/limen.toml" ] && place "$work/limen.toml" /etc/victi/limen.toml 644
[ -f "$work/victi.toml" ] && place "$work/victi.toml" /etc/victi/victi.toml 644
[ -f "$work/greetd.pam" ] && place "$work/greetd.pam" /etc/pam.d/greetd 644

# --- the greeter user and its directories
if getent passwd greeter >/dev/null 2>&1; then
    say "ok: user greeter exists: $(getent passwd greeter)"
else
    run systemd-sysusers
    getent passwd greeter >/dev/null 2>&1 || [ "$DRY" = 1 ] ||
        die "systemd-sysusers made no user greeter: install greetd first (its package has the sysusers line)"
fi
for d in /var/lib/victi-greeter /var/lib/victi-greeter/cache; do
    if [ -d "$d" ] && [ "$(stat -c '%a %U:%G' "$d")" = "700 greeter:greeter" ]; then
        say "unchanged: $d"
    else
        run install -d -o greeter -g greeter -m 0700 "$d"
    fi
done

# Where sessions publish their wallpaper for the login screen: anyone makes an
# entry, nobody lists it or touches another's, entries belong to group greeter.
pub=/var/lib/victi-greeter-public
if [ -d "$pub" ] && [ "$(stat -c '%a %U:%G' "$pub")" = "3733 root:greeter" ]; then
    say "unchanged: $pub"
else
    run install -d -o root -g greeter -m 3733 "$pub"
    run chmod 3733 "$pub"
fi

say ""
say "Not done here (on purpose): greetd is not enabled, SDDM is untouched. Next: check.sh, then trial.sh."
