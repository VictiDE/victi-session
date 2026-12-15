# Copyright 2026 The VictiDE authors
# Distributed under the terms of the GNU General Public License v3

# Generated from victi-session's packaging/aur/victi/PKGBUILD by
# packaging/aur/generate.py (packaging/gentoo/gentoo.py): edit those, never this file.

EAPI=8

VICTI_REPOS="victi-session limen-protocols victi-config"
VICTI_CRATES="victi-session/launcher victi-session/compat/hypr
	victi-session/look"
VICTI_PARTS="launcher hypr look"
# The look `vitreus`: its pin is read from the checkout (looks/vitreus/upstream.toml).
VICTI_VITREUS_COMMIT="live"
# The documents for users (the rest of docs/ are working papers).
VICTI_USER_DOCS="victi-session/architecture.md victi-session/session.md
	victi-session/trying.md victi-session/looks.md
	victi-session/writing-a-look.md victi-session/look-vitreus.md
	victi-session/manual/index.md victi-session/manual/01-what-is-victide.md
	victi-session/manual/02-trying.md victi-session/manual/03-installing.md
	victi-session/manual/04-desktop.md victi-session/manual/05-shortcuts.md
	victi-session/manual/06-settings.md victi-session/manual/07-recipes.md
	victi-session/manual/08-scripting.md
	victi-session/manual/09-troubleshooting.md
	victi-session/manual/10-glossary.md"

inherit xdg victi optfeature

DESCRIPTION="VictiDE session launcher, and the Vitreus look"
LICENSE="GPL-3 MIT OFL-1.1 Unicode-3.0"
# The crates its programs compile in.
LICENSE+=" Apache-2.0 Apache-2.0-with-LLVM-exceptions BSD BSD-2 CC0-1.0 ISC MIT
	Unicode-3.0 Unlicense ZLIB"
IUSE="elogind systemd"
REQUIRED_USE="?? ( elogind systemd )"

RDEPEND="
	sys-apps/dbus
	elogind? ( sys-auth/elogind )
	systemd? ( sys-apps/systemd )
	~gui-wm/limen-9999
	~gui-wm/metator-9999
	~gui-apps/scaena-9999
	~gui-apps/victi-config-9999
	~gui-libs/victi-portal-9999
	~gui-apps/victi-shell-9999
"

src_install() {
	victi_stage
	# usr/lib/victi/compat/bin: victi-hypr, and the `hyprctl` and `pleamar` names that only a
	# compat shell's launcher puts on its PATH (scaena's victi/compat.md); never in usr/bin.
	victi_take usr/bin/victi-session usr/share/wayland-sessions/victi.desktop \
		usr/lib/systemd/user/victi-session.target usr/lib/victi/compat
	# victi-look and what opens a .victilook (its MIME type; the install dialog is Settings').
	victi_take usr/bin/victi-look usr/share/mime/packages/victi-look.xml \
		usr/share/applications/victi-look-install.desktop
	# The look `vitreus`: Vitreus (third-party, MIT) as build() made it. Listed in Settings,
	# never applied by the package: the default look stays VictiDE's.
	victi_take usr/share/victi/looks/vitreus
	# victi-plugin and what opens a .victiplugin (its MIME type; the install dialog is Settings').
	victi_take usr/bin/victi-plugin usr/share/mime/packages/victi-plugin.xml \
		usr/share/applications/victi-plugin-install.desktop
	victi_legal victi-session victi-session victi-session-launcher victi-session-compat-hypr \
		victi-session-look
	# Vitreus's licence and notice (the MIT text with upstream's copyright line; what
	# VictiDE changed and the third-party material inside), and the typeface's.
	local f
	for f in LICENSE NOTICE fonts/OFL.txt; do
		install -Dm644 "${WORKDIR}/stage/usr/share/victi/looks/vitreus/$f" \
			"${ED}/usr/share/licenses/${PN}/vitreus/$(basename "$f")" || die
	done
	victi_docs victi-session victi-session
}

pkg_postinst() {
	xdg_pkg_postinst
	optfeature 'for the Vitreus look: the clipboard history, copying from the shell' \
		gui-apps/wl-clipboard
	optfeature \
		'for the Vitreus look: most of its helpers (settings pages, weather, wallpapers, lyrics)' \
		dev-lang/python
	optfeature 'for the Vitreus look: live updates of windows and workspaces' net-misc/socat
	optfeature 'for the Vitreus look: the volume keys and slider (wpctl)' media-video/wireplumber
	optfeature 'for the Vitreus look: the player controls and what plays' media-sound/playerctl
	optfeature 'for the Vitreus look: screenshots' gui-apps/grim
	optfeature 'for the Vitreus look: screenshots of a region' gui-apps/slurp
	optfeature 'for the Vitreus look: screen recording' gui-apps/wf-recorder
	optfeature 'for the Vitreus look: screen recordings joined, stills of video wallpapers' \
		media-video/ffmpeg
	optfeature 'for the Vitreus look: pictures in the clipboard history, the lens (magick)' \
		media-gfx/imagemagick
	optfeature 'for the Vitreus look: the music visualiser' media-sound/cava
	optfeature 'for the Vitreus look: text from a screenshot' app-text/tesseract
	optfeature 'for the Vitreus look: web links in View' net-misc/yt-dlp
	optfeature 'for the Vitreus look: mounting drives from Files (udisksctl)' sys-fs/udisks
	optfeature \
		'for the Vitreus look: its helpers that speak D-Bus (vitreus-portal, vitreus-filemanager)' \
		dev-python/pygobject
	optfeature 'for the Vitreus look: the Equalizer add-on (vitreus-eq)' dev-python/numpy
	optfeature 'for the Vitreus look: its system summary picture (vitfetch)' dev-python/pillow
	elog 'In the GURU overlay: gui-apps/awww (for the Vitreus look: the wallpaper it draws,'
	elog '  choosing and changing it)'
	elog 'In the GURU overlay: app-misc/cliphist (for the Vitreus look: the clipboard history)'
	elog 'In the GURU overlay: app-misc/brightnessctl (for the Vitreus look: the brightness'
	elog '  keys and slider)'
	elog 'Not in the Gentoo tree: hyprsunset (for the Vitreus look: its Night mode switch'
	elog '  (turns the night light of VictiDE on and off))'
	elog 'Not in the Gentoo tree: iris-colors (for the Vitreus look: Iris for the palette from'
	elog '  the wallpaper (AUR; without it the generator of VictiDE))'
}

pkg_postrm() {
	xdg_pkg_postrm
}
