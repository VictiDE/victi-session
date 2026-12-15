# Copyright 2026 The VictiDE authors
# Distributed under the terms of the GNU General Public License v3

# Generated from victi-session's packaging/aur/victi/PKGBUILD by
# packaging/aur/generate.py (packaging/gentoo/gentoo.py): edit those, never this file.

EAPI=8

VICTI_VERSION="0.3.0-dev"
VICTI_REPOS="limen-protocols"
# The documents for users (the rest of docs/ are working papers).
VICTI_USER_DOCS="limen-protocols/architecture.md
	limen-protocols/material-shaders.md limen-protocols/materials.md
	limen-protocols/window-management.md"

inherit victi

DESCRIPTION="Limen_* Wayland protocols of VictiDE (XML)"
LICENSE="MIT"
KEYWORDS="~amd64"

src_install() {
	victi_stage
	install -d "${ED}/usr/share/limen/protocols" || die
	install -m644 "${WORKDIR}"/limen-protocols/xml/*.xml "${ED}/usr/share/limen/protocols/" || die
	victi_legal limen-protocols limen-protocols
	victi_docs limen-protocols limen-protocols
}
