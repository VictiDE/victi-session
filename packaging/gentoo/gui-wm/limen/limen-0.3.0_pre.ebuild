# Copyright 2026 The VictiDE authors
# Distributed under the terms of the GNU General Public License v3

# Generated from victi-session's packaging/aur/victi/PKGBUILD by
# packaging/aur/generate.py (packaging/gentoo/gentoo.py): edit those, never this file.

EAPI=8

CRATES="
	adler2@2.0.1
	aho-corasick@1.1.5
	allocator-api2@0.2.22
	android_system_properties@0.1.6
	anyhow@1.0.105
	appendlist@1.4.0
	approx@0.4.0
	arrayvec@0.7.9
	ash@0.38.0+1.3.281
	atomic_float@1.1.0
	autocfg@1.5.1
	bit-set@0.10.0
	bit-vec@0.9.1
	bitflags@2.13.2
	block-buffer@0.10.4
	bumpalo@3.20.4
	bytemuck@1.25.2
	bytemuck_derive@1.12.1
	calloop@0.14.5
	cc@1.12.0
	cfg-if@1.0.5
	cfg_aliases@0.2.2
	cgmath@0.18.0
	codespan-reporting@0.13.1
	concurrent-queue@2.5.0
	cpufeatures@0.2.17
	crc32fast@1.5.6
	crossbeam-utils@0.8.23
	crunchy@0.2.4
	crypto-common@0.1.7
	cursor-icon@1.2.0
	digest@0.10.7
	dispatch2@0.3.1
	dlib@0.5.3
	document-features@0.2.12
	downcast-rs@1.2.1
	drm-ffi@0.9.1
	drm-fourcc@2.2.0
	drm-sys@0.8.1
	drm@0.14.1
	equivalent@1.0.3
	errno@0.3.15
	fastrand@2.5.0
	fdeflate@0.3.7
	find-msvc-tools@0.1.16
	flate2@1.1.11
	foldhash@0.2.0
	futures-core@0.3.34
	futures-task@0.3.34
	futures-util@0.3.34
	gbm-sys@0.4.0
	gbm@0.18.0
	generic-array@0.14.7
	getrandom@0.3.4
	getrandom@0.4.3
	gpu-allocator@0.28.0
	half@2.7.1
	hashbrown@0.16.1
	hashbrown@0.17.2
	hermit-abi@0.3.9
	hermit-abi@0.5.3
	indexmap@2.14.2
	inotify-sys@0.1.8
	inotify@0.11.5
	input-sys@1.19.0
	input@0.9.1
	io-lifetimes@1.0.11
	itoa@1.0.19
	js-sys@0.3.107
	kqueue-sys@1.1.2
	kqueue@1.2.1
	lazy_static@1.5.1
	libc@0.2.191
	libloading@0.8.9
	libm@0.2.16
	libseat-sys@0.2.0
	libseat@0.2.4
	libudev-sys@0.1.4
	linux-raw-sys@0.12.1
	linux-raw-sys@0.4.15
	linux-raw-sys@0.9.4
	litrs@1.1.0
	lock_api@0.4.14
	log@0.4.35
	matchers@0.2.0
	memchr@2.8.3
	memmap2@0.9.12
	miniz_oxide@0.8.9
	miniz_oxide@0.9.1
	mio@1.2.5
	naga-types@30.0.2
	naga@30.0.2
	nix@0.31.4
	notify-types@2.3.1
	notify@8.2.2
	nu-ansi-term@0.50.3
	num-traits@0.2.19
	objc2-core-foundation@0.3.2
	objc2-core-services@0.3.2
	objc2-encode@4.1.0
	objc2-foundation@0.3.2
	objc2-metal@0.3.2
	objc2-quartz-core@0.3.2
	objc2@0.6.5
	once_cell@1.21.4
	ordered-float@5.5.1
	parking_lot@0.12.5
	parking_lot_core@0.9.12
	pin-project-lite@0.2.18
	pkg-config@0.3.34
	png@0.18.1
	polling@3.11.0
	pollster@0.4.0
	portable-atomic-util@0.2.8
	portable-atomic@1.15.0
	ppv-lite86@0.2.21
	presser@0.3.1
	proc-macro2@1.0.107
	profiling-procmacros@1.0.18
	profiling@1.0.18
	quick-xml@0.41.0
	quote@1.0.47
	r-efi@5.3.0
	r-efi@6.0.0
	rand@0.9.5
	rand_chacha@0.9.0
	rand_core@0.9.5
	raw-window-handle@0.6.2
	raw-window-metal@1.1.0
	redox_syscall@0.5.18
	regex-automata@0.4.19
	regex-syntax@0.8.12
	renderdoc-sys@1.1.0
	rustc-hash@1.1.0
	rustix@0.38.44
	rustix@1.1.6
	rustversion@1.0.23
	same-file@1.0.6
	scoped-tls@1.0.1
	scopeguard@1.2.0
	serde@1.0.229
	serde_core@1.0.229
	serde_derive@1.0.229
	serde_json@1.0.154
	serde_spanned@1.1.3
	sha2@0.10.9
	sharded-slab@0.1.7
	shlex@2.0.1
	signal-hook-registry@1.4.8
	signal-hook@0.3.18
	simd-adler32@0.3.10
	slab@0.4.12
	smallvec@1.16.6
	smithay@0.7.0
	spirv@0.4.0+sdk-1.4.341.0
	static_assertions@1.1.0
	syn@2.0.119
	syn@3.0.10
	tempfile@3.27.0
	thiserror-impl@2.0.21
	thiserror@2.0.21
	thread_local@1.1.10
	tokio@1.54.1
	toml@0.9.12+spec-1.1.0
	toml_datetime@0.7.5+spec-1.1.0
	toml_datetime@1.1.3+spec-1.1.0
	toml_edit@0.25.21+spec-1.1.0
	toml_parser@1.1.7+spec-1.1.0
	toml_writer@1.2.0+spec-1.1.0
	tracing-attributes@0.1.31
	tracing-core@0.1.36
	tracing-log@0.2.0
	tracing-subscriber@0.3.23
	tracing@0.1.44
	typenum@1.20.1
	udev@0.9.3
	unicode-ident@1.0.27
	unicode-width@0.2.3
	valuable@0.1.1
	version_check@0.9.5
	walkdir@2.5.1
	wasi@0.11.1+wasi-snapshot-preview1
	wasip2@1.0.4+wasi-0.2.12
	wasm-bindgen-futures@0.4.80
	wasm-bindgen-macro-support@0.2.130
	wasm-bindgen-macro@0.2.130
	wasm-bindgen-shared@0.2.130
	wasm-bindgen@0.2.130
	wayland-backend@0.3.17
	wayland-client@0.31.15
	wayland-protocols-misc@0.3.12
	wayland-protocols-wlr@0.3.12
	wayland-protocols@0.32.13
	wayland-scanner@0.31.11
	wayland-server@0.31.14
	wayland-sys@0.31.11
	web-sys@0.3.107
	wgpu-core-deps-windows-linux-android@30.0.2
	wgpu-core@30.0.2
	wgpu-hal@30.0.2
	wgpu-naga-bridge@30.0.2
	wgpu-types@30.0.2
	wgpu@30.0.2
	winapi-util@0.1.11
	windows-collections@0.3.2
	windows-core@0.62.2
	windows-future@0.3.2
	windows-implement@0.60.2
	windows-interface@0.59.3
	windows-link@0.2.1
	windows-numerics@0.3.1
	windows-result@0.4.1
	windows-strings@0.5.1
	windows-sys@0.48.0
	windows-sys@0.59.0
	windows-sys@0.61.2
	windows-targets@0.48.5
	windows-targets@0.52.6
	windows-threading@0.2.1
	windows@0.62.2
	windows_aarch64_gnullvm@0.48.5
	windows_aarch64_gnullvm@0.52.6
	windows_aarch64_msvc@0.48.5
	windows_aarch64_msvc@0.52.6
	windows_i686_gnu@0.48.5
	windows_i686_gnu@0.52.6
	windows_i686_gnullvm@0.52.6
	windows_i686_msvc@0.48.5
	windows_i686_msvc@0.52.6
	windows_x86_64_gnu@0.48.5
	windows_x86_64_gnu@0.52.6
	windows_x86_64_gnullvm@0.48.5
	windows_x86_64_gnullvm@0.52.6
	windows_x86_64_msvc@0.48.5
	windows_x86_64_msvc@0.52.6
	winnow@0.7.15
	winnow@1.0.5
	wit-bindgen@0.57.1
	xcursor@0.3.11
	xkbcommon@0.8.0
	xkeysym@0.2.1
	zerocopy-derive@0.8.66
	zerocopy@0.8.66
	zlib-rs@0.6.9
	zmij@1.0.23
"

VICTI_VERSION="0.3.0-dev"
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
KEYWORDS="~amd64"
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
