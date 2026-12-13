# Copyright 2026 The VictiDE authors
# Distributed under the terms of the GNU General Public License v3

# Generated from victi-session's packaging/aur/victi/PKGBUILD by
# packaging/aur/generate.py (packaging/gentoo/gentoo.py): edit those, never this file.

EAPI=8

VICTI_REPOS="limen limen-protocols victi-config"
VICTI_CRATES="limen"
VICTI_PARTS="limen"
# The documents for users (the rest of docs/ are working papers).
VICTI_USER_DOCS="limen/animation-shaders.md limen/architecture.md
	limen/capture.md limen/color.md limen/drm.md limen/gpu-errors.md
	limen/limits.md limen/lock-security.md limen/material-shaders.md
	limen/memory.md limen/nested.md limen/performance.md limen/reference.md
	limen/window-effects.md"

inherit victi

DESCRIPTION="VictiDE compositor: Wayland, wgpu renderer, glass materials"
LICENSE="GPL-3 MIT"
# The crates its programs compile in.
LICENSE+=" 0BSD Apache-2.0 Apache-2.0-with-LLVM-exceptions BSD-2 CC0-1.0 ISC MIT
	Unicode-3.0 Unlicense ZLIB"
IUSE="elogind systemd"
REQUIRED_USE="?? ( elogind systemd )"

COMMON_DEPEND="
	dev-libs/libinput:=
	x11-libs/libxkbcommon
	media-libs/mesa[opengl]
	sys-auth/seatd:=[elogind?,systemd?]
	virtual/libudev:=
	dev-libs/wayland
"
RDEPEND="
	${COMMON_DEPEND}
	|| ( media-libs/mesa[vulkan] x11-drivers/nvidia-drivers )
	media-libs/vulkan-loader
"
DEPEND="${COMMON_DEPEND}"

src_install() {
	victi_stage
	victi_take usr/bin/limen
	victi_legal limen limen limen
	victi_docs limen limen
}

pkg_postinst() {
	elog 'In the GURU overlay: gui-apps/xwayland-satellite (X11 programs (limen --xwayland))'
}
