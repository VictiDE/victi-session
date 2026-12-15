# Copyright 2026 The VictiDE authors
# Distributed under the terms of the GNU General Public License v3

# Generated from victi-session's packaging/aur/victi/PKGBUILD by
# packaging/aur/generate.py (packaging/gentoo/gentoo.py): edit those, never this file.

EAPI=8

VICTI_REPOS="victi-shell limen-protocols scaena victi-config"
VICTI_CRATES="victi-shell/supervisor victi-shell/lock"
VICTI_PARTS="shell lock"
# The documents for users (the rest of docs/ are working papers).
VICTI_USER_DOCS="victi-shell/architecture.md victi-shell/bar-modules.md
	victi-shell/reference.md"

inherit xdg victi optfeature

DESCRIPTION="VictiDE shell: bar, dock, notifications, launcher, screen lock"
LICENSE="GPL-3 BSD MIT"
# The crates its programs compile in.
LICENSE+=" 0BSD Apache-2.0 Apache-2.0-with-LLVM-exceptions BSD BSD-2 CC0-1.0
	GPL-2 ISC MIT Unicode-3.0 Unlicense ZLIB"
IUSE="elogind systemd"
REQUIRED_USE="?? ( elogind systemd )"

COMMON_DEPEND="
	x11-libs/libxkbcommon
	sys-libs/pam
	dev-libs/wayland
"
RDEPEND="
	${COMMON_DEPEND}
	elogind? ( sys-auth/elogind )
	systemd? ( sys-apps/systemd )
	sys-apps/util-linux
	|| ( media-libs/mesa[vulkan] x11-drivers/nvidia-drivers )
	media-libs/vulkan-loader
	~gui-wm/limen-9999
	~gui-wm/metator-9999
	~gui-apps/scaena-9999
	~gui-apps/victi-config-9999
"
DEPEND="${COMMON_DEPEND}"

src_install() {
	victi_stage
	# victi-shell's scene directories (every top-level directory of its tree with a .scn
	# file, as the justfile's install has it) but the greeter's, which is victi-greeter's;
	# portal/ is victi-portal's, settings/ victi-settings's.
	local d
	for d in "${WORKDIR}"/victi-shell/*/; do
		d=$(basename "$d")
		[[ $d == greeter || ! -d ${WORKDIR}/stage/usr/share/victi/scenes/$d ]] || victi_take "usr/share/victi/scenes/$d"
	done
	# The wallpapers it ships (victi-tide.png the default; GPL-3.0, wallpapers/LICENSE.md).
	victi_take usr/bin/victi-shell usr/bin/victi-lock etc/pam.d/victi-lock \
		usr/share/victi/wallpapers
	# The launcher's "Welcome tour" (victi-shell msg welcome open).
	victi_take usr/share/applications/victi-welcome.desktop
	# The looks it ships: every folder of victi-shell's looks/ (victi, victi-classic,
	# victi-planum, victi-vitrum: docs/looks.md in victi-session). A new one beside them needs no line here.
	for d in "${WORKDIR}"/victi-shell/looks/*/; do
		victi_take "usr/share/victi/looks/$(basename "$d")"
	done
	# The plugins it ships, all off until turned on (docs/plugins.md in victi-session).
	victi_take usr/share/victi/plugins
	victi_legal victi-shell victi-shell victi-shell-supervisor victi-shell-lock
	install -Dm644 "${WORKDIR}/victi-shell/wallpapers/LICENSE.md" \
		"${ED}/usr/share/licenses/${PN}/WALLPAPERS.md" || die
	# The shell's icons are the Phosphor Light font (MIT), installed with the scenes
	# (share/victi/scenes/lib/fonts/, its licence beside it); its notice with the others.
	install -Dm644 "${WORKDIR}/victi-shell/lib/fonts/Phosphor-Light.LICENSE.txt" \
		"${ED}/usr/share/licenses/${PN}/THIRD-PARTY-phosphor-icons.txt" || die
	# victi-shell palette is a translation of Iris's generator (MIT).
	install -Dm644 "${WORKDIR}/victi-shell/supervisor/src/palette.LICENSE-iris.txt" \
		"${ED}/usr/share/licenses/${PN}/THIRD-PARTY-iris.txt" || die
	install -Dm644 "${WORKDIR}/victi-shell/THIRD-PARTY.md" \
		"${ED}/usr/share/doc/victi-shell/THIRD-PARTY.md" || die
	victi_docs victi-shell victi-shell
}

pkg_postinst() {
	xdg_pkg_postinst
	optfeature 'network module of the bar' net-misc/networkmanager
	optfeature 'volume module of the bar' media-video/wireplumber
	optfeature 'the default terminal' gui-terms/foot
	elog 'In the GURU overlay: media-fonts/inter (the typeface the shell is drawn in)'
	elog 'In the GURU overlay: app-misc/brightnessctl (brightness)'
}

pkg_postrm() {
	xdg_pkg_postrm
}
