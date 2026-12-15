# Copyright 2026 The VictiDE authors
# Distributed under the terms of the GNU General Public License v3

# Generated from victi-session's packaging/aur/victi/PKGBUILD by
# packaging/aur/generate.py (packaging/gentoo/gentoo.py): edit those, never this file.

EAPI=8

VICTI_REPOS="scaena limen-protocols victi-config"
VICTI_CRATES="scaena"
VICTI_PARTS="scaena"
# The documents for users (the rest of docs/ are working papers).
VICTI_USER_DOCS="scaena/00-index.md scaena/01-why.md scaena/02-how-it-works.md
	scaena/03-language-draft-0.md scaena/04-marea-test.md
	scaena/05-decisions.md scaena/06-sketches.md scaena/07-whats-missing.md
	scaena/08-limitations.md scaena/09-language-v0.md scaena/10-luau-logic.md
	scaena/11-language-reference.md scaena/12-agents.md
	scaena/design-deferred-include.md scaena/guide.md scaena/install-nix.md
	scaena/minify.md scaena/quick-tour.md scaena/recipes.md scaena/shells.md
	scaena/tools.md scaena/under-the-hood.md scaena/whats-new.md scaena/why.md"

inherit victi optfeature

DESCRIPTION="Scene runtime of VictiDE (fork of pleamar)"
LICENSE="BSD MIT || ( Apache-2.0 MIT )"
# The crates its programs compile in.
LICENSE+=" 0BSD Apache-2.0 Apache-2.0-with-LLVM-exceptions BSD BSD-2 GPL-2 ISC
	MIT Unicode-3.0 Unlicense ZLIB"

COMMON_DEPEND="
	media-libs/fontconfig
	x11-libs/libxkbcommon
	sys-libs/pam
	dev-libs/wayland
"
RDEPEND="
	${COMMON_DEPEND}
	media-libs/libglvnd
	sys-auth/polkit
	|| ( media-libs/mesa[vulkan] x11-drivers/nvidia-drivers )
	media-libs/vulkan-loader
"
DEPEND="${COMMON_DEPEND}"

src_install() {
	victi_stage
	victi_take usr/bin/scaena
	victi_legal scaena scaena scaena
	# Upstream's list of crates and licences, kept with the fork.
	victi_docs scaena scaena
}

pkg_postinst() {
	optfeature 'volume in the bar (wpctl)' media-video/wireplumber
	optfeature 'volume in the bar (pactl)' media-libs/libpulse
	optfeature 'links opened from terminals (xdg-open)' x11-misc/xdg-utils
	elog 'In the GURU overlay: app-misc/brightnessctl (brightness)'
}
