#!/bin/sh
# shellcheck disable=SC2016  # the checks are evaluated later, on purpose
# test-keyring.sh: the keyring's PAM lines (lib.sh) on copies of the files
# they are for, without root and without touching /etc: greetd's PAM file as
# Arch's package ships it, gets GNOME Keyring's lines after its auth and
# session stacks (and the password stack it lacks, at the end); a second run
# changes nothing; kwallet replaces them; none gives back the file exactly;
# lines of the same modules that someone else wrote are left alone; the
# state check.sh reports. Exit status 0 when every check holds.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
# shellcheck source-path=SCRIPTDIR source=lib.sh
. "$here/lib.sh"

work=$(mktemp -d "${TMPDIR:-/tmp}/victi-keyring-test.XXXXXX")
trap 'rm -rf "$work"' EXIT
failed=0
check() {
    if eval "$2"; then say "ok    $1"; else say "FAIL  $1"; failed=1; fi
}

# /etc/pam.d/greetd of Arch's greetd 0.10.3.
cat > "$work/greetd" <<'EOF'
#%PAM-1.0

auth       required     pam_securetty.so
auth       requisite    pam_nologin.so
auth       include      system-local-login
account    include      system-local-login
session    include      system-local-login
EOF

pam_with_keyring "$work/greetd" gnome > "$work/gnome"
cat > "$work/want" <<EOF
#%PAM-1.0

auth       required     pam_securetty.so
auth       requisite    pam_nologin.so
auth       include      system-local-login
$KEYRING_MARK
-auth      optional     pam_gnome_keyring.so
account    include      system-local-login
session    include      system-local-login
$KEYRING_MARK
-session   optional     pam_gnome_keyring.so auto_start
$KEYRING_MARK
-password  optional     pam_gnome_keyring.so use_authtok
EOF
check "gnome: auth after the auth stack, session (auto_start) after the session stack, password at the end" \
    'cmp -s "$work/gnome" "$work/want" || { diff -u "$work/want" "$work/gnome"; false; }'
pam_with_keyring "$work/gnome" gnome > "$work/gnome2"
check "a second run changes nothing" 'cmp -s "$work/gnome" "$work/gnome2"'
pam_with_keyring "$work/gnome" kwallet > "$work/kwallet"
check "kwallet replaces gnome's lines" \
    '! grep -q pam_gnome_keyring "$work/kwallet" && [ "$(grep -c pam_kwallet5 "$work/kwallet")" = 2 ]'
check "kwallet's session line starts the daemon" 'grep -q "^-session   optional     pam_kwallet5.so auto_start$" "$work/kwallet"'
pam_with_keyring "$work/kwallet" none > "$work/none"
check "none gives back the file as it was, byte for byte" 'cmp -s "$work/none" "$work/greetd"'
check "the state of each" \
    '[ "$(pam_keyring_state "$work/greetd")" = none ] &&
     [ "$(pam_keyring_state "$work/gnome")" = "gnome (auth session password)" ] &&
     [ "$(pam_keyring_state "$work/kwallet")" = "kwallet (auth session)" ]'

# SDDM's own lines (someone else's) are not ours to take out.
cat > "$work/sddm" <<'EOF'
#%PAM-1.0
auth        include     system-login
-auth       optional    pam_gnome_keyring.so
-auth       optional    pam_kwallet5.so
session     include     system-login
-session    optional    pam_gnome_keyring.so    auto_start
-session    optional    pam_kwallet5.so         auto_start
EOF
pam_with_keyring "$work/sddm" none > "$work/sddm-none"
check "lines without the marker are left alone" 'cmp -s "$work/sddm" "$work/sddm-none"'
check "SDDM's state" '[ "$(pam_keyring_state "$work/sddm")" = "gnome (auth session), kwallet (auth session)" ]'

# A file with no session stack: the line goes at the end.
printf 'auth include login\n' > "$work/auth-only"
pam_with_keyring "$work/auth-only" gnome > "$work/auth-only-gnome"
check "a stack the file lacks: its line at the end" \
    '[ "$(sed -n 3p "$work/auth-only-gnome")" = "-auth      optional     pam_gnome_keyring.so" ] &&
     tail -1 "$work/auth-only-gnome" | grep -q "^-password"'

if [ "$failed" = 0 ]; then say "all checks passed"; else say "FAILED"; fi
exit "$failed"
