#!/bin/bash
# Check built packages without installing anything (read-only on the system).
#
#   verify.sh DIR [ROOT]
#
# DIR holds the *.pkg.tar.zst of one build. Checks: no file in two packages; no build
# host or developer paths in any file; no working paper among the documents; the shipped looks
# in share/victi/looks once, the third-party look vitreus as its recipe pins it, with its licences; the desktop file, user units, D-Bus service and PAM file are
# valid and name files that exist; scenes are where the programs look, each scene
# directory in the package it belongs to; the three wallpapers in victi-shell's; every dependency between VictiDE packages is
# on the same version; every package records its revision; every program's --version says the packages'
# version and the revision its package records (victi-session's dev/README.md); namcap on the
# packages when it is installed (library dependencies are its job). ROOT (default DIR/root) is where the
# packages are extracted, for the smoke test (smoke-test.sh).
set -u
dir=$(cd "$1" && pwd)
root=${2:-$dir/root}
fail=0
bad() { echo "FAIL: $*"; fail=1; }
# A package's plain name: victi-git builds NAME-git, victi-bin NAME-bin, with NAME's files.
plain() { local x=${1%-git}; echo "${x%-bin}"; }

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
# No known leaks since 0.2.3 (the parts keep CARGO_MANIFEST_DIR to debug builds): any host path in an
# installed file fails. KNOWN_LEAKS (an extended regex) can still name one to list instead of failing.
known=${KNOWN_LEAKS:-}
# The placeholder home of the docs' examples (scaena: `/home/you/.local/share/...`) is no leak,
# nor the one in a test that comes with an add-on of the look vitreus (`/home/u`).
placeholder='/home/(you|user|USER)/|/home/u[/"]'
# A developer's machine: a home on Linux or macOS, macOS's temporary folders, a build directory.
devpaths='/home/[a-z]|/Users/|/private/(tmp|var)/|victi-pkg'
while IFS= read -r f; do
    if file -b "$f" | grep -q ELF; then
        m=$(strings -a "$f" | grep -E "$devpaths|/build/(src|pkg)|makepkg" | grep -v -E "$placeholder" | { if [ -n "$known" ]; then grep -v -E "$known"; else cat; fi; } | head -3)
    else
        m=$(grep -I -E "$devpaths" "$f" 2>/dev/null | grep -v -E "$placeholder" | head -3)
    fi
    [ -n "$m" ] && { echo "  ${f#$root}:"; echo "$m" | sed 's/^/      /'; leak=1; }
done < <(find "$root" -type f)
[ $leak = 0 ] && echo "  none" || bad "host paths in files"
for p in "${pkgs[@]}"; do
    bsdtar -xOf "$p" .BUILDINFO 2>/dev/null | grep -E '^(builddir|startdir)' | sed 's/^/  (BUILDINFO, normal) /'
done | head -2

echo "== documents: for users only"
# The recipe packages the documents it names (_user_docs); the repositories' working papers
# (check and soak reports, audits, inventories, needs-lists, drafts of upstream reports, incident
# notes, trial records) stay out. One by the names they have had:
papers=$(cd "$root/usr/share/doc" && find . -type f | sed 's|^\./||' | grep -E \
    '(^|/)([a-z0-9-]*-findings|[a-z-]*-inventory|[a-z-]*-audit-|[a-z-]*-needs-|working-set)[^/]*\.md$|/(milestones|upstream)/')
[ -z "$papers" ] && echo "  $(cd "$root/usr/share/doc" && find . -name '*.md' | wc -l) documents, no working paper" \
    || { echo "$papers" | sed 's/^/  /'; bad "working papers packaged as documentation"; }

echo "== looks (share/victi/looks: VictiDE's own in victi-shell, vitreus in victi-session; nowhere else)"
# Every look the packages install, where victi-config reads them ($XDG_DATA_DIRS/victi/looks),
# each in one package: VictiDE's own (the ids victi and victi-*, however many victi-shell's
# looks/ holds) in victi-shell, the third-party look vitreus in victi-session. Any other
# folder there is a look verify.sh does not know.
look_owner() { case "$1" in victi | victi-*) echo victi-shell ;; vitreus) echo victi-session ;; esac; }
for l in victi victi-classic victi-planum victi-vitrum vitreus; do
    [ -f "$root/usr/share/victi/looks/$l/look.toml" ] || bad "no usr/share/victi/looks/$l/look.toml"
done
for d in "$root"/usr/share/victi/looks/*/; do
    l=$(basename "$d")
    f=usr/share/victi/looks/$l/look.toml
    want=$(look_owner "$l")
    [ -n "$want" ] || { bad "looks/$l: a look verify.sh does not know (look_owner)"; continue; }
    [ "$(sed -n 's/^id = "\(.*\)"$/\1/p' "$root/$f" | head -1)" = "$l" ] || bad "$f: its id is not its folder's name"
    has=
    for p in "${pkgs[@]}"; do
        bsdtar -tf "$p" | grep -q "^usr/share/victi/looks/$l/." && has="$has $(plain "$(bsdtar -xOf "$p" .PKGINFO | sed -n 's/^pkgname = //p')")"
    done
    echo "  looks/$l: $(find "$d" -type f | wc -l) files, $(du -sk "$d" | cut -f1) KiB, in:$has"
    [ "$has" = " $want" ] || bad "looks/$l should be in $want only, is in:$has"
done
# A look's manifest anywhere else is a second copy (0.3.0-rc.1 had both under scenes/looks too).
dups=$(cd "$root" && find . -name look.toml | sed 's|^\./||' | grep -v -E '^usr/share/victi/looks/[^/]+/look\.toml$')
[ -z "$dups" ] || { echo "$dups" | sed 's/^/  also: /'; bad "a look installed outside share/victi/looks"; }

echo "== the look vitreus (third-party: Vitreus, MIT), in victi-session"
# What the recipe pins (looks/vitreus beside this script: upstream.toml, look.toml) is what
# is installed; its licence and notice are in the package's licence folder; the package has
# nothing of it elsewhere; the installed tree packs and verifies as a look.
vit=$root/usr/share/victi/looks/vitreus
recipe=$(cd "$(dirname "$0")/../../looks/vitreus" && pwd)
vfield() { sed -n "s/^$1 = \"\(.*\)\"\$/\1/p" "$2" | head -n 1; }
pin=$(vfield commit "$recipe/upstream.toml")
if [ -f "$vit/look.toml" ]; then
    [ "$(vfield version "$vit/look.toml")" = "$(vfield version "$recipe/look.toml")" ] \
        && echo "  version $(vfield version "$vit/look.toml") (looks/vitreus/look.toml)" \
        || bad "vitreus: installed version $(vfield version "$vit/look.toml"), looks/vitreus/look.toml says $(vfield version "$recipe/look.toml")"
    [ -n "$pin" ] && grep -q -F "$pin" "$vit/NOTICE" && echo "  upstream commit $pin (upstream.toml, named in its NOTICE)" \
        || bad "vitreus: its NOTICE does not name upstream.toml's commit $pin"
    cmp -s "$vit/NOTICE" "$recipe/NOTICE" || bad "vitreus: NOTICE is not looks/vitreus/NOTICE"
    grep -q '^MIT License' "$vit/LICENSE" && grep -q -F "$(vfield copyright "$recipe/upstream.toml")" "$vit/LICENSE" \
        && echo "  LICENSE: MIT, $(vfield copyright "$recipe/upstream.toml")" \
        || bad "vitreus: LICENSE is not upstream's MIT text with its copyright line"
    lic=$(compgen -G "$root/usr/share/licenses/victi-session*/vitreus" | head -1)
    for f in LICENSE NOTICE OFL.txt; do
        src=$vit/$f; [ $f = OFL.txt ] && src=$vit/fonts/OFL.txt
        [ -n "$lic" ] && cmp -s "$lic/$f" "$src" || bad "usr/share/licenses/victi-session/vitreus/$f: missing or not the look's"
    done
    [ -n "$lic" ] && echo "  licences: $(ls "$lic" | tr '\n' ' ')in ${lic#"$root"/}"
    # Nothing of Vitreus outside its look folder and that licence folder.
    stray=$(cd "$root" && find . \( -iname '*vitreus*' -o -iname '*.plm' \) | sed 's|^\./||' \
        | grep -v -E '^usr/share/victi/looks/vitreus(/|$)|^usr/share/licenses/victi-session[^/]*/vitreus(/|$)|^usr/share/doc/victi-session/look-vitreus\.md$')
    [ -z "$stray" ] && echo "  nothing of it outside looks/vitreus and the licence folder" \
        || { echo "$stray" | sed 's/^/  stray: /'; bad "files of Vitreus outside its look folder"; }
    # Installed as a look is: programs only in bin/, no links, nothing writable by others.
    odd=$(find "$vit" \( -type l -o \( -type f -perm /111 ! -path "$vit/bin/*" \) -o -perm /022 \) | head -5)
    [ -z "$odd" ] && echo "  modes: programs only in bin/ ($(find "$vit/bin" -type f | wc -l)), no links" \
        || { echo "$odd" | sed 's/^/  /'; bad "vitreus: links, programs outside bin/ or writable files"; }
    # The installed tree is a look victi-look accepts: packed again and verified (pack runs
    # verify's rules on the folder; verify, the archive's), with the packages' own victi-look.
    vl=$root/usr/bin/victi-look
    if [ -x "$vl" ]; then
        vtmp=$(mktemp -d)
        cp -R "$vit" "$vtmp/vitreus"
        rm -f "$vtmp/vitreus/files.sha256"
        if "$vl" pack "$vtmp/vitreus" -o "$vtmp/vitreus.victilook" >/dev/null 2>"$vtmp/err" \
            && "$vl" verify "$vtmp/vitreus.victilook" >"$vtmp/out" 2>&1; then
            echo "  victi-look verify: $(tail -1 "$vtmp/out")"
        else
            cat "$vtmp/err" "$vtmp/out" 2>/dev/null | sed 's/^/  /'; bad "vitreus: victi-look does not accept the installed tree"
        fi
        # Listed among the system's looks, not approved for anyone, and what it lacks here is named.
        info=$(HOME=$vtmp XDG_STATE_HOME=$vtmp/state XDG_DATA_HOME=$vtmp/data XDG_CONFIG_HOME=$vtmp/config \
            VICTI_LOOKS_SYSTEM=$root/usr/share/victi/looks VICTI_SCAENA=$root/usr/bin/scaena "$vl" info vitreus --json 2>&1)
        echo "$info" | grep -q '"kind":"shell"' && echo "  victi-look info vitreus: a shell look; missing here: $(echo "$info" | python3 -c 'import json,sys; print(len(json.load(sys.stdin)["missing"]))' 2>/dev/null) programs" \
            || { echo "$info" | head -3 | sed 's/^/  /'; bad "vitreus: victi-look info does not describe it"; }
        [ -e "$vtmp/state/victi/look-approvals.toml" ] && bad "vitreus: an approval was recorded by looking at it"
        act=$(HOME=$vtmp XDG_STATE_HOME=$vtmp/state XDG_DATA_HOME=$vtmp/data XDG_CONFIG_HOME=$vtmp/config \
            VICTI_LOOKS_SYSTEM=$root/usr/share/victi/looks "$vl" list 2>/dev/null | sed -n 's/^\* \([^ ]*\) .*/\1/p')
        [ "$act" = victi ] && echo "  the look in use on a new account: victi" || bad "the look in use on a new account is '$act', not victi"
        rm -rf "$vtmp"
    fi
else
    bad "no usr/share/victi/looks/vitreus/look.toml"
fi
# No approval file of anyone's in a package (approvals are each person's: ~/.local/state/victi).
[ -z "$(cd "$root" && find . -name 'look-approvals*')" ] || bad "a package carries look approvals"
echo "== plugins (share/victi/plugins, victi-shell's; each checked by victi-plugin)"
# The plugins VictiDE ships (all off), where victi-config reads them ($XDG_DATA_DIRS/victi/plugins).
for l in weather system-monitor calculator clipboard-history window-switcher centred-master monitor-rules; do
    f=usr/share/victi/plugins/$l/plugin.toml
    has=
    for p in "${pkgs[@]}"; do
        bsdtar -tf "$p" | grep -qx "$f" && has="$has $(plain "$(bsdtar -xOf "$p" .PKGINFO | sed -n 's/^pkgname = //p')")"
    done
    [ "$has" = " victi-shell" ] || bad "$f should be in victi-shell only, is in:$has"
    v=$(timeout 20 "$root/usr/bin/victi-plugin" verify "$root/usr/share/victi/plugins/$l" 2>&1 | tail -1)
    echo "  plugins/$l: $v"
    [ "$v" = "  ok: it would install" ] || bad "plugins/$l does not verify: $v"
done

echo "== scenes where the programs look (PREFIX/share/victi/scenes, PREFIX = the binary's)"
# Every scene directory the packages must have (each with a line here; a new one too).
scene_dirs="wm bar dock lib notifications launcher lock greeter wallpaper osd session screenshot clipboard widgets polkit netagent player plugpop welcome privacy portal settings"
# Which package each scene directory must be in.
owner_of() { case "$1" in greeter) echo victi-greeter ;; portal) echo victi-portal ;; settings) echo victi-settings ;; *) echo victi-shell ;; esac; }
for s in $scene_dirs; do
    if [ -d "$root/usr/share/victi/scenes/$s" ]; then
        want=$(owner_of "$s"); has=
        for p in "${pkgs[@]}"; do
            bsdtar -tf "$p" | grep -q "^usr/share/victi/scenes/$s/" && has="$has $(plain "$(bsdtar -xOf "$p" .PKGINFO | sed -n 's/^pkgname = //p')")"
        done
        echo "  scenes/$s: $(find "$root/usr/share/victi/scenes/$s" -type f | wc -l) files, in:$has"
        [ "$has" = " $want" ] || bad "scenes/$s should be in $want only, is in:$has"
    else
        bad "no scenes/$s"
    fi
done
# Every scene directory in the packages is one of those above (a new one gets a line there).
for d in "$root"/usr/share/victi/scenes/*/; do
    case " $scene_dirs " in
        *" $(basename "$d") "*) ;; *) bad "scenes/$(basename "$d"): a scene directory verify.sh does not know" ;;
    esac
done
[ -f "$root/usr/share/victi/scenes/lock/lock.scn" ] || bad "lock.scn"
# The scenes a scene directory includes from folders of its own (widgets/data), the parts' scenes,
# and the icon font with its licence beside it (the licence also in the licences' folder).
for f in portal/picker.scn portal/access.scn settings/settings.scn settings/icons.scn lib/theme.scn \
         widgets/widgets.scn widgets/data/clock.scn widgets/lib/frame.scn polkit/polkit.scn netagent/netagent.scn privacy/privacy.scn \
         player/player.scn lib/fonts/Phosphor-Light.ttf lib/fonts/Phosphor-Light.LICENSE.txt; do
    [ -f "$root/usr/share/victi/scenes/$f" ] || bad "scenes/$f"
done
for f in limen metator scaena victi-shell victi-lock victi-greeter victi-greeter-session victi-config victi-session victi-settings; do [ -x "$root/usr/bin/$f" ] || bad "usr/bin/$f"; done
[ -x "$root/usr/lib/victi-portal" ] || bad "usr/lib/victi-portal"
for f in usr/lib/sysusers.d/victi-greeter.conf usr/lib/tmpfiles.d/victi-greeter.conf usr/share/victi/greeter/greetd-config.toml usr/share/victi/scenes/greeter/backdrop.wgsl; do
    [ -f "$root/$f" ] || bad "$f"
done
[ -e "$root/etc/greetd" ] && bad "/etc/greetd must not be installed"
# (victi-shell, victi-shell-git or victi-shell-bin: the licences go by the package's name)
compgen -G "$root/usr/share/licenses/victi-shell*/THIRD-PARTY-phosphor-icons.txt" >/dev/null ||
    bad "the Phosphor font's licence in usr/share/licenses/victi-shell"
compgen -G "$root/usr/share/licenses/victi-shell*/THIRD-PARTY-iris.txt" >/dev/null ||
    bad "Iris's licence (victi-shell palette) in usr/share/licenses/victi-shell"
# Every file a scene includes is installed (an include of a missing file fails the scene at its start).
scenes_root=$root/usr/share/victi/scenes
missing=$(find "$scenes_root" -name '*.scn' | while read -r f; do
    sed -n 's/^[[:space:]]*\(import\|include\)[[:space:]]*"\([^"]*\)".*/\2/p' "$f" | while read -r inc; do
        case "$inc" in /*) continue ;; esac
        [ -f "$(dirname "$f")/$inc" ] || [ -f "$scenes_root/$inc" ] || [ -f "$scenes_root/lib/$inc" ] || echo "${f#"$scenes_root"/}: $inc"
    done
done | sort -u)
[ -z "$missing" ] && echo "  every included or imported scene file is installed" || { echo "$missing" | sed 's/^/  missing: /'; bad "scene files included but not installed"; }
[ -e "$scenes_root/tests" ] && bad "scenes/tests: the end-to-end test's scenes must not be installed"
# The wallpapers, beside the scenes where the shell and Settings look: victi-shell's alone.
for w in victi-tide victi-blinds victi-light; do
    f=usr/share/victi/wallpapers/$w.png
    if [ -f "$root/$f" ] && file -b "$root/$f" | grep -q '^PNG image data'; then
        has=
        for p in "${pkgs[@]}"; do
            bsdtar -tf "$p" | grep -qx "$f" && has="$has $(plain "$(bsdtar -xOf "$p" .PKGINFO | sed -n 's/^pkgname = //p')")"
        done
        echo "  wallpapers/$w.png: $(du -k "$root/$f" | cut -f1) KiB, in:$has"
        [ "$has" = " victi-shell" ] || bad "$f should be in victi-shell only, is in:$has"
    else
        bad "$f"
    fi
done
[ "$(ls "$root/usr/share/victi/wallpapers" | wc -l)" = 3 ] || bad "share/victi/wallpapers: other files than the three ($(ls "$root/usr/share/victi/wallpapers" | tr '\n' ' '))"
ls "$root/usr/share/victi/defaults" | sed 's/^/  defaults\//'

echo "== versions: every dependency between VictiDE packages on the same version"
# The packages of victi, victi-git (NAME-git) and victi-bin (NAME-bin): a -git package depends
# on its siblings without a version (they are built together, from one pkgbase).
ours=" limen limen-protocols metator scaena victi-shell victi-greeter victi-portal victi-config victi-session victi-settings victi victide "
vers=
for p in "${pkgs[@]}"; do
    info=$(bsdtar -xOf "$p" .PKGINFO)
    n=$(echo "$info" | sed -n 's/^pkgname = //p'); v=$(echo "$info" | sed -n 's/^pkgver = //p')
    vers="$vers ${v%-*}"
    deps=$(echo "$info" | sed -n 's/^depend = //p' | while read -r d; do case "$ours" in *" $(plain "${d%%[<>=]*}") "*) echo "$d" ;; esac; done | tr '\n' ' ')
    echo "  $n $v: $deps"
    for d in $deps; do
        case "$d" in
            *=*) [ "${d#*=}" = "${v%-*}" ] || bad "$n: $d is not its own version ${v%-*}" ;;
            *-git) case "$n" in *-git) ;; *) bad "$n: $d without a version" ;; esac ;;
            *) bad "$n: $d without a version" ;;
        esac
    done
done
[ "$(echo $vers | tr ' ' '\n' | sort -u | wc -l)" = 1 ] && echo "  all packages:$(echo $vers | tr ' ' '\n' | sort -u)" || bad "packages of different versions:$vers"

echo "== revisions (usr/share/doc/PKG/REVISION)"
for p in "${pkgs[@]}"; do
    n=$(plain "$(bsdtar -xOf "$p" .PKGINFO | sed -n 's/^pkgname = //p')")
    if [ "$n" = victi ]; then
        echo "  victi: REVISIONS $(bsdtar -xOf "$p" usr/share/doc/victi/REVISIONS 2>/dev/null | tr '\n' ' ')"
        [ "$(readlink "$root/usr/share/doc/victide/REVISIONS")" = ../victi/REVISIONS ] \
            || bad "usr/share/doc/victide/REVISIONS should lead to ../victi/REVISIONS (where 0.2.4 had it)"
        continue
    fi
    r=$(bsdtar -xOf "$p" "usr/share/doc/$n/REVISION" 2>/dev/null | head -1)
    [ -n "$r" ] && echo "  $n: $r" || bad "$n: no usr/share/doc/$n/REVISION"
done

echo "== the version every program says (NAME X.Y.Z (VictiDE X.Y.Z, REVISION))"
# pacman's pkgver is VictiDE's version without its hyphen (0.3.0dev for 0.3.0-dev); a -git build's
# .rN.gHASH is not part of it. REVISION is the commit the program's package records, cut to 7.
pkgv=$(echo $vers | tr ' ' '\n' | sort -u | head -1)
pkgv=${pkgv%%.r[0-9]*}
for spec in limen:limen:usr/bin metator:metator:usr/bin scaena:scaena:usr/bin victi-shell:victi-shell:usr/bin \
            victi-lock:victi-shell:usr/bin victi-greeter:victi-greeter:usr/bin victi-greeter-session:victi-greeter:usr/bin \
            victi-portal:victi-portal:usr/lib victi-config:victi-config:usr/bin victi-session:victi-session:usr/bin \
            victi-settings:victi-settings:usr/bin victi-hypr:victi-session:usr/lib/victi/compat/bin \
            victi-look:victi-session:usr/bin victi-plugin:victi-session:usr/bin; do
    prog=${spec%%:*}; rest=${spec#*:}; pkg=${rest%%:*}; dir=${rest#*:}
    bin=$root/$dir/$prog
    [ -x "$bin" ] || { bad "$dir/$prog: missing"; continue; }
    out=$(timeout 10 "$bin" --version 2>/dev/null | head -1)
    rev=$(head -1 "$root/usr/share/doc/$pkg/REVISION" 2>/dev/null | cut -d' ' -f2 | cut -c1-7)
    v=$(echo "$out" | sed -n "s/^$prog \([^ ]*\) (VictiDE \1, \([^)]*\)).*/\1/p")
    r=$(echo "$out" | sed -n "s/^$prog \([^ ]*\) (VictiDE \1, \([^)]*\)).*/\2/p")
    echo "  $out"
    if [ -z "$v" ]; then bad "$prog --version: not NAME X.Y.Z (VictiDE X.Y.Z, REVISION): $out"; continue; fi
    [ "$(echo "$v" | tr -d -)" = "$pkgv" ] || bad "$prog says $v, the packages are $pkgv"
    [ "$r" = "$rev" ] || bad "$prog was built from $r, its package $pkg records $rev"
done

echo "== desktop files"
a=$root/usr/share/applications/victi-settings.desktop
if [ -f "$a" ]; then
    if command -v desktop-file-validate >/dev/null; then
        v=$(desktop-file-validate "$a" 2>&1)
        [ -z "$v" ] && echo "  victi-settings.desktop: valid ($(grep '^OnlyShowIn=' "$a"))" || { echo "$v"; bad "victi-settings.desktop"; }
    fi
    e=$(sed -n 's/^Exec=//p' "$a" | head -1); i=$(sed -n 's/^Icon=//p' "$a")
    [ -x "$root/usr/bin/${e%% *}" ] && echo "  victi-settings.desktop Exec=$e: in usr/bin" || bad "victi-settings.desktop Exec $e"
    [ -f "$root/usr/share/icons/hicolor/scalable/apps/$i.svg" ] && echo "  Icon=$i: hicolor/scalable/apps/$i.svg" || bad "icon $i"
else
    bad "no usr/share/applications/victi-settings.desktop"
fi
# The launcher's "Welcome tour": in victi-shell, opening the tour again.
a=$root/usr/share/applications/victi-welcome.desktop
if [ -f "$a" ]; then
    if command -v desktop-file-validate >/dev/null; then
        v=$(desktop-file-validate "$a" 2>&1)
        [ -z "$v" ] && echo "  victi-welcome.desktop: valid" || { echo "$v"; bad "victi-welcome.desktop"; }
    fi
    grep -q '^Exec=victi-shell msg welcome open$' "$a" && echo "  victi-welcome.desktop Exec: victi-shell msg welcome open" || bad "victi-welcome.desktop Exec"
else
    bad "no usr/share/applications/victi-welcome.desktop"
fi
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
# A leading "-" (skip the line quietly when the module is missing) is PAM syntax.
awk '!/^#/ && NF { if ($1 !~ /^-?(auth|account|password|session)$/ || NF < 2) { print "  bad line: " $0; bad=1 } else print "  ok: " $0 } END { exit bad }' "$p" || bad "pam file"
[ -f /etc/pam.d/login ] && echo "  /etc/pam.d/login exists on this machine (included)"

if command -v namcap >/dev/null; then
    echo "== namcap"
    for p in "${pkgs[@]}"; do echo "-- $(basename "$p")"; namcap "$p" 2>&1 | sed 's/^/  /'; done
fi
echo
[ $fail = 0 ] && echo "verify: all checks passed" || { echo "verify: FAILED"; exit 1; }
