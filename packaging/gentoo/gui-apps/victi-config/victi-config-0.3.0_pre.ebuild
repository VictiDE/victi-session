# Copyright 2026 The VictiDE authors
# Distributed under the terms of the GNU General Public License v3

# Generated from victi-session's packaging/aur/victi/PKGBUILD by
# packaging/aur/generate.py (packaging/gentoo/gentoo.py): edit those, never this file.

EAPI=8

CRATES="
	bitflags@2.13.2
	block-buffer@0.10.4
	cfg-if@1.0.5
	cpufeatures@0.2.17
	crypto-common@0.1.7
	digest@0.10.7
	equivalent@1.0.3
	errno@0.3.15
	fastrand@2.5.0
	generic-array@0.14.7
	getrandom@0.4.3
	hashbrown@0.17.2
	indexmap@2.14.2
	inotify-sys@0.1.8
	inotify@0.11.5
	kqueue-sys@1.1.2
	kqueue@1.2.1
	libc@0.2.191
	linux-raw-sys@0.12.1
	log@0.4.35
	memchr@2.8.3
	mio@1.2.5
	notify-types@2.1.0
	notify@8.2.1
	objc2-core-foundation@0.3.2
	objc2-core-services@0.3.2
	once_cell@1.21.4
	proc-macro2@1.0.107
	quote@1.0.47
	r-efi@6.0.0
	rustix@1.1.6
	same-file@1.0.6
	serde@1.0.229
	serde_core@1.0.229
	serde_derive@1.0.229
	serde_spanned@1.1.3
	sha2@0.10.9
	syn@3.0.10
	tempfile@3.27.0
	toml@0.9.12+spec-1.1.0
	toml_datetime@0.7.5+spec-1.1.0
	toml_datetime@1.1.3+spec-1.1.0
	toml_edit@0.25.21+spec-1.1.0
	toml_parser@1.1.7+spec-1.1.0
	toml_writer@1.2.0+spec-1.1.0
	typenum@1.20.1
	unicode-ident@1.0.27
	version_check@0.9.5
	walkdir@2.5.1
	wasi@0.11.1+wasi-snapshot-preview1
	winapi-util@0.1.11
	windows-link@0.2.1
	windows-sys@0.61.2
	winnow@0.7.15
	winnow@1.0.5
"

VICTI_VERSION="0.3.0-dev"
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
KEYWORDS="~amd64"

src_install() {
	victi_stage
	victi_take usr/bin/victi-config usr/share/victi/defaults
	victi_legal victi-config victi-config victi-config
	victi_docs victi-config victi-config
}
