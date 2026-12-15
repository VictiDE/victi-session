# Copyright 2026 The VictiDE authors
# Distributed under the terms of the GNU General Public License v3

# Generated from victi-session's packaging/aur/victi/PKGBUILD by
# packaging/aur/generate.py (packaging/gentoo/gentoo.py): edit those, never this file.

EAPI=8

VICTI_REPOS="victi-config"
VICTI_CRATES="victi-config"
VICTI_PARTS="config"
# The documents for users (the rest of docs/ are working papers).
VICTI_USER_DOCS="victi-config/architecture.md victi-config/reference.md"

inherit victi

DESCRIPTION="VictiDE default settings and their checker"
LICENSE="GPL-3"
# The crates its programs compile in.
LICENSE+=" Apache-2.0 CC0-1.0 ISC MIT Unicode-3.0 Unlicense"

src_install() {
	victi_stage
	victi_take usr/bin/victi-config usr/share/victi/defaults
	victi_legal victi-config victi-config victi-config
	victi_docs victi-config victi-config
}
