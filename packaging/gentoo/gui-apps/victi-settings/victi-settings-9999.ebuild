# Copyright 2026 The VictiDE authors
# Distributed under the terms of the GNU General Public License v3

# Generated from victi-session's packaging/aur/victi/PKGBUILD by
# packaging/aur/generate.py (packaging/gentoo/gentoo.py): edit those, never this file.

EAPI=8

VICTI_REPOS="victi-settings limen-protocols scaena victi-config victi-shell"
VICTI_CRATES="victi-settings"
# The documents for users (the rest of docs/ are working papers).
VICTI_USER_DOCS="victi-settings/architecture.md victi-settings/reference.md"

inherit xdg victi optfeature

DESCRIPTION="VictiDE settings window"
LICENSE="GPL-3 BSD MIT"
# The crates its programs compile in.
LICENSE+=" 0BSD Apache-2.0 Apache-2.0-with-LLVM-exceptions BSD BSD-2 CC0-1.0
	GPL-2 ISC MIT Unicode-3.0 Unlicense ZLIB"

COMMON_DEPEND="
	media-libs/fontconfig
	x11-libs/libxkbcommon
	sys-libs/pam
	dev-libs/wayland
"
RDEPEND="
	${COMMON_DEPEND}
	x11-themes/hicolor-icon-theme
	x11-misc/xkeyboard-config
	|| ( media-libs/mesa[vulkan] x11-drivers/nvidia-drivers )
	media-libs/vulkan-loader
	~gui-apps/scaena-9999
	~gui-apps/victi-config-9999
	~gui-apps/victi-shell-9999
"
DEPEND="${COMMON_DEPEND}"

src_install() {
	victi_stage
	install -Dm755 "${WORKDIR}/out/release/victi-settings" "${S}/target/release/victi-settings" || \
		die
	sh "${S}/install.sh" --prefix /usr --destdir "${WORKDIR}/stage" || die
	victi_take usr/bin/victi-settings usr/share/victi/scenes/settings usr/share/applications/victi-settings.desktop \
		usr/share/icons/hicolor/scalable/apps/victi-settings.svg
	victi_legal victi-settings victi-settings victi-settings
	victi_docs victi-settings victi-settings
}

pkg_postinst() {
	xdg_pkg_postinst
	optfeature 'open a settings file (else $VISUAL/$EDITOR in a terminal)' x11-misc/xdg-utils
	optfeature 'the Privacy page (screen sharing now and remembered)' gui-libs/victi-portal
}

pkg_postrm() {
	xdg_pkg_postrm
}
