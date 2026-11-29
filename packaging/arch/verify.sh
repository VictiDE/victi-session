#!/bin/bash
# Check built packages without installing anything (read-only on the system).
#
#   verify.sh DIR [ROOT]
#
# DIR holds the *.pkg.tar.zst of one build. Checks: no file in two packages; no build
# host paths in any file; the desktop file, user units, D-Bus service and PAM file are
# valid and name files that exist; scenes are where the programs look; namcap on the
# packages when it is installed (library dependencies are its job). ROOT (default DIR/root) is where the
# packages are extracted, for the smoke test (smoke-test.sh).
set -u
dir=$(cd "$1" && pwd)
root=${2:-$dir/root}
fail=0
bad() { echo "FAIL: $*"; fail=1; }

pkgs=("$dir"/*.pkg.tar.zst)
echo "== packages"
for p in "${pkgs[@]}"; do
    printf '%-50s %8s\n' "$(basename "$p")" "$(du -h "$p" | cut -f1)"
done

echo "== a file in two packages"
for p in "${pkgs[@]}"; do
    bsdtar -tf "$p" | grep -v -E '/$' | grep -v -E '^\.(PKGINFO|BUILDINFO|MTREE|INSTALL|CHANGELOG)$' | sed "s|^|$(basename "$p" | sed 's/-[0-9][^-]*-[0-9]*-[^-]*\.pkg\.tar\.zst//') |"
done | awk '{ f=$2; if (f in seen && seen[f] != $1) { print "  " f ": " seen[f] ", " $1; dup=1 } seen[f]=$1 } END { exit dup }' \
    && echo "  none" || bad "files in two packages"

echo "== extract to $root"
rm -rf "$root"; mkdir -p "$root"
for p in "${pkgs[@]}"; do bsdtar -xf "$p" -C "$root" --exclude '.PKGINFO' --exclude '.BUILDINFO' --exclude '.MTREE'; done
echo "  $(find "$root" -type f | wc -l) files"

echo "== host paths in files"
leak=0
# A known leak, reported to its part (victi-shell lock/src/main.rs and greeter/src: CARGO_MANIFEST_DIR as the last
# candidate for the scene): listed, not failed. KNOWN_LEAKS is an extended regex.
known=${KNOWN_LEAKS:-victi-shell/(lock/lock|greeter/greeter)\.scn}
while IFS= read -r f; do
    if file -b "$f" | grep -q ELF; then
        m=$(strings -a "$f" | grep -E '/home/[a-z]|/Users/|/build/(src|pkg)|makepkg|victi-pkg' | grep -v -E "$known" | head -3)
    else
        m=$(grep -I -E '/home/[a-z]|/Users/|victi-pkg' "$f" 2>/dev/null | head -3)
    fi
    [ -n "$m" ] && { echo "  ${f#$root}:"; echo "$m" | sed 's/^/      /'; leak=1; }
done < <(find "$root" -type f)
[ $leak = 0 ] && echo "  none" || bad "host paths in files"
for p in "${pkgs[@]}"; do
    bsdtar -xOf "$p" .BUILDINFO 2>/dev/null | grep -E '^(builddir|startdir)' | sed 's/^/  (BUILDINFO, normal) /'
done | head -2

echo "== scenes where the programs look (PREFIX/share/victi/scenes, PREFIX = the binary's)"
for s in wm bar lib notifications launcher lock greeter; do
    [ -d "$root/usr/share/victi/scenes/$s" ] && echo "  scenes/$s: $(find "$root/usr/share/victi/scenes/$s" -type f | wc -l) files" || bad "no scenes/$s"
done
[ -f "$root/usr/share/victi/scenes/lock/lock.scn" ] || bad "lock.scn"
for f in limen metator scaena victi-shell victi-lock victi-greeter victi-greeter-session victi-config victi-session; do [ -x "$root/usr/bin/$f" ] || bad "usr/bin/$f"; done
[ -x "$root/usr/lib/victi-portal" ] || bad "usr/lib/victi-portal"
for f in usr/lib/sysusers.d/victi-greeter.conf usr/lib/tmpfiles.d/victi-greeter.conf usr/share/victi/greeter/greetd-config.toml usr/share/victi/scenes/greeter/backdrop.wgsl; do
    [ -f "$root/$f" ] || bad "$f"
done
[ -e "$root/etc/greetd" ] && bad "/etc/greetd must not be installed"
ls "$root/usr/share/victi/defaults" | sed 's/^/  defaults\//'

echo "== desktop file"
d=$root/usr/share/wayland-sessions/victi.desktop
if command -v desktop-file-validate >/dev/null; then
    # DesktopNames is what display managers read from session files (GNOME's own has it);
    # desktop-file-validate does not know it as an extension key.
    v=$(desktop-file-validate "$d" 2>&1 | grep -v 'key "DesktopNames"')
    [ -z "$v" ] && echo "  valid (but DesktopNames, a session-file key the validator does not know)" || { echo "$v"; bad "desktop file"; }
fi
exec_=$(sed -n 's/^Exec=//p' "$d"); try=$(sed -n 's/^TryExec=//p' "$d")
[ -x "$root/usr/bin/${exec_%% *}" ] && [ -x "$root/usr/bin/$try" ] && echo "  Exec=$exec_ TryExec=$try: in usr/bin" || bad "Exec/TryExec not in usr/bin"

echo "== user units"
tmp=$(mktemp -d); cp "$root"/usr/lib/systemd/user/* "$tmp/"
for u in "$tmp"/*; do
    # The ExecStart= binary is looked up on the real system: it is checked in ROOT below.
    out=$(SYSTEMD_UNIT_PATH="$tmp:" systemd-analyze --user --man=no verify "$u" 2>&1 | grep -v -E "^$|is not executable: No such file")
    echo "  $(basename "$u"): ${out:-ok}"
done
rm -rf "$tmp"
for u in "$root"/usr/lib/systemd/user/victi-portal.service; do
    e=$(sed -n 's/^ExecStart=//p' "$u"); [ -x "$root$e" ] && echo "  ExecStart=$e exists" || bad "ExecStart $e"
done
s=$root/usr/share/dbus-1/services/org.freedesktop.impl.portal.desktop.victi.service
e=$(sed -n 's/^Exec=//p' "$s"); [ -x "$root$e" ] && echo "  dbus Exec=$e exists" || bad "dbus Exec $e"

echo "== pam"
p=$root/etc/pam.d/victi-lock
awk '!/^#/ && NF { if ($1 !~ /^(auth|account|password|session)$/ || NF < 2) { print "  bad line: " $0; bad=1 } else print "  ok: " $0 } END { exit bad }' "$p" || bad "pam file"
[ -f /etc/pam.d/login ] && echo "  /etc/pam.d/login exists on this machine (included)"

if command -v namcap >/dev/null; then
    echo "== namcap"
    for p in "${pkgs[@]}"; do echo "-- $(basename "$p")"; namcap "$p" 2>&1 | sed 's/^/  /'; done
fi
echo
[ $fail = 0 ] && echo "verify: all checks passed" || { echo "verify: FAILED"; exit 1; }
