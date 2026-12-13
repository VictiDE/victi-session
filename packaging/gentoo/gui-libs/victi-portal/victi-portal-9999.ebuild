# Copyright 2026 The VictiDE authors
# Distributed under the terms of the GNU General Public License v3

# Generated from victi-session's packaging/aur/victi/PKGBUILD by
# packaging/aur/generate.py (packaging/gentoo/gentoo.py): edit those, never this file.

EAPI=8

VICTI_REPOS="victi-portal limen-protocols scaena victi-config"
VICTI_CRATES="victi-portal"
VICTI_PARTS="portal"
VICTI_BINDGEN=1
LLVM_COMPAT=( {20..23} )
# The documents for users (the rest of docs/ are working papers).
VICTI_USER_DOCS="victi-portal/architecture.md victi-portal/reference.md"

inherit victi optfeature

DESCRIPTION="VictiDE backend for xdg-desktop-portal"
LICENSE="GPL-3 BSD MIT"
# The crates its programs compile in.
LICENSE+=" 0BSD Apache-2.0 Apache-2.0-with-LLVM-exceptions BSD BSD-2 CC0-1.0
	GPL-2 ISC MIT Unicode-3.0 Unlicense ZLIB"
IUSE="systemd"

COMMON_DEPEND="
	x11-libs/libdrm
	media-video/pipewire:=
	x11-libs/libxkbcommon
	media-libs/mesa[opengl]
	sys-libs/pam
"
RDEPEND="
	${COMMON_DEPEND}
	sys-apps/dbus
	media-video/pipewire
	|| ( media-libs/mesa[vulkan] x11-drivers/nvidia-drivers )
	media-libs/vulkan-loader
	sys-apps/xdg-desktop-portal
	sys-apps/xdg-desktop-portal-gtk
	~gui-wm/limen-9999
	~gui-apps/victi-config-9999
	~gui-apps/victi-shell-9999
"
DEPEND="${COMMON_DEPEND}"

src_install() {
	victi_stage
	victi_take usr/lib/victi-portal usr/share/xdg-desktop-portal usr/share/dbus-1/services \
		usr/lib/systemd/user/victi-portal.service usr/share/victi/scenes/portal
	victi_legal victi-portal victi-portal victi-portal
	victi_docs victi-portal victi-portal
}

pkg_postinst() {
	optfeature 'PipeWire session manager (screen sharing)' media-video/wireplumber
}
