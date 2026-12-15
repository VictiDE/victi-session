# Copyright 2026 The VictiDE authors
# Distributed under the terms of the GNU General Public License v3

# Generated from victi-session's packaging/aur/victi/PKGBUILD by
# packaging/aur/generate.py (packaging/gentoo/gentoo.py): edit those, never this file.

EAPI=8

VICTI_REPOS="victi-shell limen-protocols scaena victi-config"
VICTI_CRATES="victi-shell/greeter"
VICTI_PARTS="greeter"
# The documents for users (the rest of docs/ are working papers).
VICTI_USER_DOCS="victi-shell/architecture.md victi-shell/bar-modules.md
	victi-shell/reference.md"

inherit tmpfiles victi

DESCRIPTION="VictiDE login screen for greetd (needs manual setup)"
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
	gui-libs/greetd
	|| ( media-libs/mesa[vulkan] x11-drivers/nvidia-drivers )
	media-libs/vulkan-loader
	~gui-wm/limen-9999
	~gui-apps/scaena-9999
	~gui-apps/victi-config-9999
	~gui-apps/victi-shell-9999
"
DEPEND="${COMMON_DEPEND}"

src_install() {
	victi_stage
	victi_take usr/bin/victi-greeter usr/bin/victi-greeter-session usr/share/victi/scenes/greeter \
		usr/share/victi/greeter usr/lib/sysusers.d/victi-greeter.conf \
			usr/lib/tmpfiles.d/victi-greeter.conf
	victi_legal victi-greeter victi-shell victi-shell-greeter
	install -Dm644 "${WORKDIR}/victi-shell/greeter/README.md" \
		"${ED}/usr/share/doc/victi-greeter/README.md" || die
	victi_revision victi-greeter victi-shell
	# The login screen's directories, for Gentoo's greetd user (tmpfiles.d works with
	# OpenRC too: sys-apps/systemd-utils), and greetd's configuration as an example for
	# this init system.
	newtmpfiles "${FILESDIR}/victi-greeter.tmpfiles.conf" victi-greeter.conf
	insinto /usr/share/victi/greeter
	newins "${FILESDIR}/greetd-config.$(usex systemd systemd openrc).toml" greetd-config.toml
	insinto /usr/share/doc/victi-greeter
	newins "${FILESDIR}/victi-greeter.README.gentoo" README.gentoo
}

pkg_postinst() {
	tmpfiles_process victi-greeter.conf
	elog "victi-greeter is installed but NOT enabled; nothing was configured."
	elog "To use it as the login screen, read /usr/share/doc/victi-greeter/README.gentoo:"
	elog "greetd's configuration from /usr/share/victi/greeter/greetd-config.toml,"
	if use systemd; then
		elog "then systemctl enable greetd.service in place of the display manager."
	else
		elog "then greetd as the display manager: DISPLAYMANAGER=\"greetd\" in"
		elog "/etc/conf.d/display-manager (gui-libs/display-manager-init)."
	fi
}
