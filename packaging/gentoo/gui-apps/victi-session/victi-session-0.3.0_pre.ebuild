# Copyright 2026 The VictiDE authors
# Distributed under the terms of the GNU General Public License v3

# Generated from victi-session's packaging/aur/victi/PKGBUILD by
# packaging/aur/generate.py (packaging/gentoo/gentoo.py): edit those, never this file.

EAPI=8

CRATES="
	arrayvec@0.7.9
	autocfg@1.5.1
	base64ct@1.8.3
	bit-set@0.10.0
	bit-vec@0.9.1
	bitflags@2.13.2
	blake2@0.10.6
	block-buffer@0.10.4
	cc@1.12.0
	cfg-if@1.0.5
	cfg_aliases@0.2.2
	codespan-reporting@0.13.1
	const-oid@0.9.6
	cpufeatures@0.2.17
	crunchy@0.2.4
	crypto-common@0.1.7
	curve25519-dalek-derive@0.1.1
	curve25519-dalek@4.1.3
	der@0.7.10
	digest@0.10.7
	ed25519-dalek@2.2.0
	ed25519@2.2.3
	equivalent@1.0.3
	errno@0.3.15
	fastrand@2.5.0
	fiat-crypto@0.2.9
	filetime@0.2.30
	find-msvc-tools@0.1.16
	foldhash@0.2.0
	generic-array@0.14.7
	getrandom@0.2.17
	getrandom@0.4.3
	half@2.7.1
	hashbrown@0.17.2
	indexmap@2.14.2
	inotify-sys@0.1.8
	inotify@0.11.5
	itoa@1.0.19
	jobserver@0.1.35
	kqueue-sys@1.1.2
	kqueue@1.2.1
	libc@0.2.191
	libm@0.2.16
	linux-raw-sys@0.12.1
	log@0.4.35
	memchr@2.8.3
	minisign-verify@0.2.5
	mio@1.2.5
	naga-types@30.0.2
	naga@30.0.2
	notify-types@2.3.1
	notify@8.2.2
	num-traits@0.2.19
	objc2-core-foundation@0.3.2
	objc2-core-services@0.3.2
	once_cell@1.21.4
	pkcs8@0.10.2
	pkg-config@0.3.34
	proc-macro2@1.0.107
	quote@1.0.47
	r-efi@6.0.0
	rand_core@0.6.4
	rustc-hash@1.1.0
	rustc_version@0.4.1
	rustix@1.1.6
	same-file@1.0.6
	semver@1.0.28
	serde@1.0.229
	serde_core@1.0.229
	serde_derive@1.0.229
	serde_json@1.0.154
	serde_spanned@1.1.3
	sha2@0.10.9
	shlex@2.0.1
	signature@2.2.0
	spki@0.7.3
	subtle@2.6.1
	syn@2.0.119
	syn@3.0.10
	tar@0.4.46
	tempfile@3.27.0
	thiserror-impl@2.0.21
	thiserror@2.0.21
	toml@0.9.12+spec-1.1.0
	toml_datetime@0.7.5+spec-1.1.0
	toml_datetime@1.1.3+spec-1.1.0
	toml_edit@0.25.21+spec-1.1.0
	toml_parser@1.1.7+spec-1.1.0
	toml_writer@1.2.0+spec-1.1.0
	typenum@1.20.1
	unicode-ident@1.0.27
	unicode-width@0.2.3
	version_check@0.9.5
	walkdir@2.5.1
	wasi@0.11.1+wasi-snapshot-preview1
	winapi-util@0.1.11
	windows-link@0.2.1
	windows-sys@0.61.2
	winnow@0.7.15
	winnow@1.0.5
	zerocopy-derive@0.8.66
	zerocopy@0.8.66
	zeroize@1.9.2
	zmij@1.0.23
	zstd-safe@7.4.2
	zstd-sys@2.2.0+zstd.1.6.0
	zstd@0.13.6
"

VICTI_VERSION="0.3.0-dev"
VICTI_REPOS="victi-session limen-protocols victi-config"
VICTI_CRATES="victi-session/launcher victi-session/compat/hypr
	victi-session/look"
VICTI_PARTS="launcher hypr look"
# The look `vitreus`: upstream's commit, the look's version and the sha256 of its
# recipe, as looks/vitreus/ has them (generate.py writes the three lines).
VICTI_VITREUS_COMMIT="cd0eeef1453bc896bdfb653f576678c3d637435b"
VICTI_VITREUS_VERSION="2026.12.5-29"
VICTI_VITREUS_RECIPE="972aeefc49d99f4de81a74dfd27eec716daae0f94aab863c094ce984895fe063"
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
KEYWORDS="~amd64"
IUSE="elogind systemd"
REQUIRED_USE="?? ( elogind systemd )"

RDEPEND="
	sys-apps/dbus
	elogind? ( sys-auth/elogind )
	systemd? ( sys-apps/systemd )
	~gui-wm/limen-0.3.0_pre
	~gui-wm/metator-0.3.0_pre
	~gui-apps/scaena-0.3.0_pre
	~gui-apps/victi-config-0.3.0_pre
	~gui-libs/victi-portal-0.3.0_pre
	~gui-apps/victi-shell-0.3.0_pre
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
