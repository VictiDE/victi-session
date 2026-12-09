#!/bin/sh
# Makes the Vitreus look (vitreus-VERSION.victilook; the victi-session package ships it): the pinned upstream
# commit, files chosen (below, each with why), this folder's patches applied,
# the palettes made, VictiDE's manifest and notice added, packed with
# victi-look.
#
#   looks/vitreus/build.sh [--source DIR] [-o FILE] [--victi-look PROG] [--keep-tree DIR]
#
# --source DIR   a checkout of the pinned commit (else it is cloned: the one
#                network use, at build time only)
# -o FILE        where the package goes (default: ./vitreus-VERSION.victilook)
# --keep-tree D  also leave the patched folder there (for `victi-look check`)
#
# Nothing of upstream is run: no install.sh, no script of its own. Its files
# are copied, patched with patch(1) and packed.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
src=
out=
look=victi-look
keep=
while [ $# -gt 0 ]; do
    case "$1" in
        --source) src=$2; shift 2 ;;
        -o) out=$2; shift 2 ;;
        --victi-look) look=$2; shift 2 ;;
        --keep-tree) keep=$2; shift 2 ;;
        *) echo "build.sh: unknown option $1" >&2; exit 2 ;;
    esac
done

die() { echo "build.sh: $*" >&2; exit 1; }
field() { sed -n "s/^$1 = \"\(.*\)\"\$/\1/p" "$2" | head -n 1; }

repo=$(field repository "$here/upstream.toml")
commit=$(field commit "$here/upstream.toml")
want=$(field tree_sha256 "$here/upstream.toml")
version=$(field version "$here/look.toml")
[ -n "$commit" ] && [ -n "$version" ] || die "upstream.toml or look.toml is missing a field"

work=$(mktemp -d "${TMPDIR:-/tmp}/victi-look-vitreus.XXXXXX")
trap 'rm -rf "$work"' EXIT INT TERM

if [ -z "$src" ]; then
    src=$work/src
    git clone --quiet --filter=blob:none --no-checkout "$repo" "$src"
    git -C "$src" -c advice.detachedHead=false checkout --quiet "$commit"
fi
[ -d "$src" ] || die "no source folder $src"
if [ -e "$src/.git" ]; then
    head=$(git -C "$src" rev-parse HEAD)
    [ "$head" = "$commit" ] || die "the source is at $head, not the pinned $commit"
fi

# The tree's hash: every file but .git (a link as what it points to), sorted.
tree_hash() {
    (cd "$1" && find . -path ./.git -prune -o \( -type f -o -type l \) -print \
        | LC_ALL=C sort | xargs -d '\n' sha256sum | sha256sum | cut -d' ' -f1)
}
got=$(tree_hash "$src")
if [ "$want" != "$got" ]; then
    die "the source's tree hash is $got, upstream.toml pins $want"
fi

# ── what is left out, and why ───────────────────────────────────────────
# Each line: a path of upstream's tree (from its root).
cat > "$work/exclude" <<'EOF'
./.git
./.github
./.gitignore
./install.sh
./dev
./sddm
./pleamar-wm
./udev
./BUNDLING.md
./CLAUDE.md
./assets/screenshots
./assets/banner.jpeg
./assets/greeter.jpeg
./lockscreen/lockscreen.plm
./lockscreen/lockscreen.luau
./lockscreen/blob.wgsl
./lockscreen/glow.wgsl
./lockscreen/lockwave.wgsl
./lockscreen/README.md
./bin/vitreus-polkit-agent
./bin/vitreus-greeter
./bin/vitreus-mail
./bin/vitreus-inhibit.c
./bin/vitreus-watch.rs
./bin/vitreus-vpn-split-daemon
./bin/vitreus-sync-addons
./addons/pleamar-themes/install.sh
./files/integrate.sh
./view/integrate.sh
./peekrun
./vetris
./bin/vitreus-peekrun
./bin/vitreus-vetris
EOF
# install.sh, dev/, udev/, */integrate.sh: installers and
#   developer scripts, which write outside the look (the person's ~/.config,
#   ~/.local, /etc): a look has no install scripts.
# sddm/, bin/vitreus-greeter: the login screen is VictiDE's, never a look's.
# pleamar-wm/: upstream's own compositor session; on VictiDE it is metator.
# lockscreen/ (but shapes.svg, which the bar's settings draw): the lock is
#   VictiDE's (victi-lock); scaena refuses a compat lock anyway.
# bin/vitreus-polkit-agent: the polkit dialog is VictiDE's.
# bin/vitreus-mail (a Rust crate), vitreus-inhibit.c, vitreus-watch.rs:
#   sources upstream's installer compiles; not built here (Caffeine and the
#   mail card are degraded, the shell asks on its timers without the watch).
# bin/vitreus-vpn-split-daemon: a root daemon (installed with pkexec).
# bin/vitreus-sync-addons: updates the add-ons from the network into the
#   shell's folder: the look is updated as a package.
# peekrun/, vetris/ and their bin/ openers: upstream's two games ask for
#   pleamar's language 0.15, which scaena (0.9) cannot run yet; left out
#   rather than shipped dead (Peek Run's songs are 20 MB). View and the
#   Pleamar Themes add-on, which need newer words too, are small and stay:
#   they fail to open (docs/look-vitreus.md).
# assets/screenshots, banner.jpeg, greeter.jpeg, BUNDLING.md, CLAUDE.md:
#   upstream's README pictures and notes, not used by the shell.

tree=$work/vitreus
mkdir -p "$tree"
tar -C "$src" --anchored --exclude-from="$work/exclude" -cf - . | tar -C "$tree" -xf -

# A package holds no links: each becomes a copy of what it points to
# (desktopsun/ and desktopsysmon/ share desktopclock/widget_place.luau).
find "$tree" -type l | while read -r l; do
    t=$(readlink -f "$l")
    case "$t" in "$tree"/*) ;; *) die "a link out of the tree: $l" ;; esac
    cp --remove-destination "$t" "$l"
done

# Programs only in bin/.
find "$tree" -type d -exec chmod 0755 {} +
find "$tree" -type f -exec chmod 0644 {} +
find "$tree/bin" -maxdepth 1 -type f -exec chmod 0755 {} +

# The patches, in order (each says what it changes and why).
for p in "$here"/patches/*.patch; do
    (cd "$tree" && patch -p1 -s -f --no-backup-if-mismatch < "$p") || die "$(basename "$p") does not apply"
done

# The pages whose settings are VictiDE's, drawn under Settings > Desktop
# from VictiDE's settings interface instead (patch 0012): Hyprland (and its
# niri twin), Idle, Night mode, Lock screen, Greeter, Keybinds with the
# rules that recorded a key, and the Keybinds page's logic, which rewrote
# Hyprland's own bindings file.
for f in pages/hyprland.plm pages/niri.plm pages/idle.plm pages/nightmode.plm \
    pages/lockscreen.plm pages/greeter.plm pages/keybinds.plm \
    pages/keybinds_keys.plm logic/keybinds.luau; do
    [ -e "$tree/$f" ] || die "$f is not in the tree: patch 0012 and this list disagree"
    rm "$tree/$f"
done

# What upstream's installer makes before the first start: the palettes the
# shell rewrites from the wallpaper, from their stock copies.
for pal in palette wm-palette; do
    cp "$tree/$pal.default.plm" "$tree/$pal.plm"
done

# VictiDE's own files: the manifest, the notice, the glass material,
# its programs, the previews.
cp "$here/look.toml" "$here/NOTICE" "$tree/"
cp -R "$here"/files/* "$tree/"

# Its typeface, which every scene names ("Space Grotesk") and upstream's
# installer puts in ~/.local/share/fonts: brought by the package instead
# (files/fonts, SIL OFL 1.1), each scene that names it reading it from there
# (`font file`), so that nothing is installed and a machine without it does
# not draw the shell in another face (whose spacing and missing weights
# showed as wide gaps and faint digits).
find "$tree" -name '*.plm' | while read -r f; do
    grep -q '^scene [A-Za-z0-9_]* *{' "$f" || continue
    grep -q 'Space Grotesk' "$f" || continue
    rel=$(dirname "${f#"$tree"/}")
    [ "$rel" = . ] || rel=$(printf '%s' "$rel" | sed -e 's|[^/][^/]*|..|g')
    sed -i "/^scene [A-Za-z0-9_]* *{/a\    font file \"$rel/fonts/SpaceGrotesk.ttf\"" "$f"
done
# VictiDE's programs for the shell, beside its own: bin/iris (the
# wallpaper's colours without Iris installed, `victi-shell palette`).
cp "$here"/bin/* "$tree/bin/"
chmod 0755 "$tree"/bin/*
if [ -d "$here/previews" ]; then
    mkdir -p "$tree/previews"
    cp "$here"/previews/*.png "$tree/previews/"
else
    # (a first build, before any picture of it was taken)
    echo "build.sh: no previews/ yet: the package has none" >&2
    sed -i '/^previews = /d' "$tree/look.toml"
fi
find "$tree" -type f ! -path "$tree/bin/*" -exec chmod 0644 {} +

# Nothing a person reads names Hyprland or its tools (check-words.py,
# with the commands and file texts it allows in check-words.allow).
python3 "$here/check-words.py" "$tree" || die "a string names Hyprland or its tools (above)"

if [ -n "$keep" ]; then
    [ -e "$keep" ] && die "$keep is there already: name a new folder"
    mkdir -p "$keep"
    cp -a "$tree/." "$keep/"
fi
[ -n "$out" ] || out=$PWD/vitreus-$version.victilook
"$look" pack "$tree" -o "$out"
echo "$out"
