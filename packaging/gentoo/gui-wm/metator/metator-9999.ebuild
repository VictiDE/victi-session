# Copyright 2026 The VictiDE authors
# Distributed under the terms of the GNU General Public License v3

# Generated from victi-session's packaging/aur/victi/PKGBUILD by
# packaging/aur/generate.py (packaging/gentoo/gentoo.py): edit those, never this file.

EAPI=8

VICTI_REPOS="metator limen-protocols scaena victi-config"
VICTI_CRATES="metator"
VICTI_PARTS="metator"
# The documents for users (the rest of docs/ are working papers).
VICTI_USER_DOCS="metator/architecture.md metator/invariants.md metator/ipc.md
	metator/layouts.md metator/reference.md metator/scripting.md"

inherit victi

DESCRIPTION="VictiDE window manager: scrolling, tiling and stacking"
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
	|| ( media-libs/mesa[vulkan] x11-drivers/nvidia-drivers )
	media-libs/vulkan-loader
	~gui-wm/limen-9999
	~gui-apps/victi-config-9999
	~gui-apps/victi-shell-9999
"
DEPEND="${COMMON_DEPEND}"

src_install() {
	victi_stage
	victi_take usr/bin/metator
	victi_legal metator metator metator
	victi_docs metator metator
}
