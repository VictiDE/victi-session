# Copyright 2026 The VictiDE authors
# Distributed under the terms of the GNU General Public License v3

# Generated from victi-session's packaging/aur/victi/PKGBUILD by
# packaging/aur/generate.py (packaging/gentoo/gentoo.py): edit those, never this file.

EAPI=8

VICTI_VERSION="0.3.0-dev"

inherit optfeature

DESCRIPTION="Wayland desktop environment: compositor, window manager, shell, session"
HOMEPAGE="https://github.com/VictiDE/victi-session"
S="${WORKDIR}"

LICENSE="GPL-3"
SLOT="0"
KEYWORDS="~amd64"
IUSE="elogind systemd"
REQUIRED_USE="?? ( elogind systemd )"

RDEPEND="
	sys-auth/seatd:=[elogind?,systemd?]
	~gui-wm/limen-0.3.0_pre[elogind?,systemd?]
	~dev-libs/limen-protocols-0.3.0_pre
	~gui-wm/metator-0.3.0_pre
	~gui-apps/scaena-0.3.0_pre
	~gui-apps/victi-config-0.3.0_pre
	~gui-libs/victi-portal-0.3.0_pre[systemd?]
	~gui-apps/victi-session-0.3.0_pre[elogind?,systemd?]
	~gui-apps/victi-settings-0.3.0_pre
	~gui-apps/victi-shell-0.3.0_pre[elogind?,systemd?]
	sys-apps/dbus
	gui-terms/foot
	media-video/pipewire
	media-video/pipewire[sound-server]
	sys-auth/polkit
	|| ( media-libs/mesa[vulkan] x11-drivers/nvidia-drivers )
	media-libs/vulkan-loader
	media-video/wireplumber
	sys-apps/xdg-desktop-portal
	sys-apps/xdg-desktop-portal-gtk
	x11-misc/xdg-utils
"

src_install() {
	insinto /usr/share/doc/victi
	doins "${FILESDIR}/README.gentoo"
	docompress -x /usr/share/doc/victi
}

pkg_postinst() {
	elog "A session needs, from the system (packaging/gentoo/README.md in victi-session,"
	elog "/usr/share/doc/victi/README.gentoo):"
	if use systemd; then
		elog "  - logind and the user manager, which systemd runs; polkit"
	else
		elog "  - the system bus:      rc-update add dbus default"
		if use elogind; then
			elog "  - elogind (seat, XDG_RUNTIME_DIR, power): rc-update add elogind boot"
		else
			elog "  - a seat without a login manager: rc-update add seatd default, your user"
			elog "    in the group seat, and XDG_RUNTIME_DIR from somewhere else (pam_rundir);"
			elog "    power actions, the lock hint and polkit need USE=elogind"
		fi
	fi
	elog "  - a Vulkan 1.3 driver with dma-buf: media-libs/mesa with USE=vulkan and your"
	elog "    VIDEO_CARDS, or x11-drivers/nvidia-drivers"
	elog "Start it from a display manager (the session VictiDE), from greetd, or from a"
	elog "text console with: victi-session"
	optfeature 'login screen (greetd; set up by hand)' gui-apps/victi-greeter
	optfeature 'network module of the bar' net-misc/networkmanager
	optfeature 'power profile' sys-power/power-profiles-daemon
	optfeature 'battery module of the bar' sys-power/upower
	elog 'In the GURU overlay: media-fonts/inter (the typeface the shell is drawn in)'
	elog 'In the GURU overlay: gui-apps/xwayland-satellite (X11 programs (limen --xwayland))'
	elog 'In the GURU overlay: app-misc/brightnessctl (brightness)'
}
