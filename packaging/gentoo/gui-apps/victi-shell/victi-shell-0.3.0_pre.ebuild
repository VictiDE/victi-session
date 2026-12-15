# Copyright 2026 The VictiDE authors
# Distributed under the terms of the GNU General Public License v3

# Generated from victi-session's packaging/aur/victi/PKGBUILD by
# packaging/aur/generate.py (packaging/gentoo/gentoo.py): edit those, never this file.

EAPI=8

CRATES="
	accesskit@0.25.2
	accesskit_atspi_common@0.21.1
	accesskit_consumer@0.39.2
	accesskit_unix@0.24.1
	adler2@2.0.1
	aho-corasick@1.1.5
	alacritty_terminal@0.26.0
	allocator-api2@0.2.22
	android_system_properties@0.1.6
	arboard@3.7.0
	arrayref@0.3.9
	arrayvec@0.7.9
	ash@0.38.0+1.3.281
	async-broadcast@0.7.2
	async-channel@2.5.0
	async-executor@1.14.1
	async-io@2.6.0
	async-lock@3.5.0
	async-process@2.5.0
	async-recursion@1.2.0
	async-signal@0.2.14
	async-task@4.7.1
	async-trait@0.1.92
	atomic-waker@1.1.2
	atspi-common@0.13.0
	atspi-proxies@0.13.0
	atspi@0.29.0
	autocfg@1.5.1
	base64@0.22.1
	bit-set@0.10.0
	bit-vec@0.9.1
	bitflags@2.13.2
	block-buffer@0.10.4
	block2@0.6.2
	blocking@1.6.2
	bstr@1.14.0
	bumpalo@3.20.4
	bytemuck@1.25.2
	bytemuck_derive@1.12.1
	byteorder-lite@0.1.0
	byteorder@1.5.0
	byteorder@1.5.1
	calloop-wayland-source@0.4.1
	calloop@0.14.5
	cc@1.12.0
	cfg-if@1.0.5
	cfg_aliases@0.2.2
	chrono@0.4.45
	clipboard-win@5.4.3
	codespan-reporting@0.13.1
	color_quant@1.1.0
	concurrent-queue@2.5.0
	core-foundation-sys@0.8.7
	core_maths@0.1.1
	cosmic-text@0.19.0
	cpufeatures@0.2.17
	crc32fast@1.5.6
	crossbeam-utils@0.8.23
	crunchy@0.2.4
	crypto-common@0.1.7
	cursor-icon@1.2.0
	data-url@0.3.2
	digest@0.10.7
	dispatch2@0.3.1
	dlib@0.5.3
	document-features@0.2.12
	downcast-rs@1.2.1
	either@1.19.0
	endi@1.1.1
	enum-primitive-derive@0.3.0
	enumflags2@0.7.12
	enumflags2_derive@0.7.12
	equivalent@1.0.3
	errno@0.3.15
	error-code@3.4.0
	euclid@0.22.14
	event-listener-strategy@0.5.4
	event-listener@5.4.2
	fastrand@2.5.0
	fdeflate@0.3.7
	find-msvc-tools@0.1.16
	fixedbitset@0.5.9
	flate2@1.1.11
	float-cmp@0.9.0
	foldhash@0.1.5
	foldhash@0.2.0
	font-types@0.11.3
	font-types@0.12.7
	fontconfig-parser@0.5.8
	fontdb@0.23.0
	futures-channel@0.3.34
	futures-core@0.3.34
	futures-executor@0.3.34
	futures-io@0.3.34
	futures-lite@2.6.1
	futures-macro@0.3.34
	futures-sink@0.3.34
	futures-task@0.3.34
	futures-util@0.3.34
	futures@0.3.34
	generic-array@0.14.7
	gethostname@1.1.0
	getrandom@0.4.3
	gif@0.14.2
	gl_generator@0.14.0
	glow@0.17.0
	glutin_wgl_sys@0.6.1
	gpu-allocator@0.28.0
	half@2.7.1
	harfrust@0.5.2
	hashbrown@0.15.5
	hashbrown@0.16.1
	hashbrown@0.17.2
	hermit-abi@0.5.3
	hex@0.4.3
	home@0.5.12
	iana-time-zone-haiku@0.1.2
	iana-time-zone@0.1.65
	image-webp@0.2.4
	image@0.25.10
	imagesize@0.15.0
	indexmap@2.14.2
	inotify-sys@0.1.8
	inotify@0.11.5
	itoa@1.0.19
	jni-sys-macros@0.4.1
	jni-sys@0.3.1
	jni-sys@0.4.1
	jobserver@0.1.35
	jpeg-decoder@0.3.2
	js-sys@0.3.107
	khronos-egl@6.0.0
	khronos_api@3.1.0
	kqueue-sys@1.1.2
	kqueue@1.2.1
	kurbo@0.13.1
	lewton@0.10.2
	libc@0.2.191
	libloading@0.8.9
	libm@0.2.16
	linebender_resource_handle@0.1.1
	linux-raw-sys@0.12.1
	litrs@1.1.0
	lock_api@0.4.14
	log@0.4.35
	luau0-src@0.24.1+luau748
	maybe-dangling@0.1.2
	memchr@2.8.3
	memmap2@0.9.12
	memoffset@0.9.1
	miniz_oxide@0.8.9
	miniz_oxide@0.9.1
	mio@1.2.5
	miow@0.6.1
	mlua-sys@0.14.0
	mlua@0.12.3
	moxcms@0.8.1
	naga-types@30.0.2
	naga@30.0.2
	ndk-sys@0.6.0+11769913
	nom@8.0.0
	notify-types@2.3.1
	notify@8.2.2
	num-traits@0.2.19
	objc2-app-kit@0.3.2
	objc2-core-foundation@0.3.2
	objc2-core-graphics@0.3.2
	objc2-core-services@0.3.2
	objc2-encode@4.1.0
	objc2-foundation@0.3.2
	objc2-io-surface@0.3.2
	objc2-metal@0.3.2
	objc2-quartz-core@0.3.2
	objc2@0.6.5
	ogg@0.8.0
	once_cell@1.21.4
	ordered-float@5.5.1
	ordered-stream@0.2.0
	os_pipe@1.2.3
	parking@2.2.1
	parking_lot@0.12.5
	parking_lot_core@0.9.12
	percent-encoding@2.3.2
	petgraph@0.8.3
	phf@0.14.0
	phf_generator@0.14.0
	phf_macros@0.14.0
	phf_shared@0.14.0
	pico-args@0.5.0
	pin-project-lite@0.2.18
	piper@0.2.5
	pkg-config@0.3.34
	png@0.18.1
	polling@3.11.0
	pollster@1.0.3
	polycool@0.4.0
	portable-atomic-util@0.2.8
	portable-atomic@1.15.0
	presser@0.3.1
	proc-macro-crate@3.5.0
	proc-macro2@1.0.107
	profiling@1.0.18
	pulseaudio@0.3.2
	pxfm@0.1.30
	quick-error@2.0.1
	quick-xml@0.41.0
	quote@1.0.47
	r-efi@6.0.0
	range-alloc@0.1.5
	rangemap@1.9.0
	raw-window-handle@0.6.2
	raw-window-metal@1.1.0
	read-fonts@0.37.0
	read-fonts@0.41.0
	redox_syscall@0.5.18
	regex-automata@0.4.19
	regex-syntax@0.8.12
	renderdoc-sys@1.1.0
	resvg@0.48.1
	rgb@0.8.53
	roxmltree@0.20.0
	roxmltree@0.21.2
	rustc-hash@1.1.0
	rustc-hash@2.1.3
	rustix-openpty@0.2.0
	rustix@1.1.6
	rustversion@1.0.23
	same-file@1.0.6
	scoped-tls@1.0.1
	scopeguard@1.2.0
	self_cell@1.3.0
	serde@1.0.229
	serde_core@1.0.229
	serde_derive@1.0.229
	serde_json@1.0.154
	serde_repr@0.1.21
	serde_spanned@1.1.3
	sha2@0.10.9
	shlex@2.0.1
	signal-hook-registry@1.4.8
	signal-hook@0.3.18
	signal-hook@0.4.6
	simd-adler32@0.3.10
	simplecss@0.2.2
	siphasher@1.0.4
	skrifa@0.40.0
	skrifa@0.44.0
	slab@0.4.12
	slotmap@1.1.1
	smallvec@1.16.6
	smithay-client-toolkit@0.21.1
	smol_str@0.3.7
	spirv@0.4.0+sdk-1.4.341.0
	static_assertions@1.1.0
	strict-num@0.1.1
	svgtypes@0.16.2
	swash@0.2.10
	syn@2.0.119
	syn@3.0.10
	sys-locale@0.3.2
	tempfile@3.27.0
	termcolor@1.4.1
	thiserror-impl@1.0.69
	thiserror-impl@2.0.21
	thiserror@1.0.69
	thiserror@2.0.21
	tiny-skia-path@0.12.0
	tiny-skia@0.12.0
	tinyvec@1.13.3
	tokio@1.54.1
	toml@0.9.12+spec-1.1.0
	toml_datetime@0.7.5+spec-1.1.0
	toml_datetime@1.1.3+spec-1.1.0
	toml_edit@0.25.21+spec-1.1.0
	toml_parser@1.1.7+spec-1.1.0
	toml_writer@1.2.0+spec-1.1.0
	tracing-attributes@0.1.31
	tracing-core@0.1.36
	tracing@0.1.44
	tree_magic_mini@3.2.2
	ttf-parser@0.25.1
	typed-arena@2.0.2
	typenum@1.20.1
	uds_windows@1.2.1
	unicode-bidi@0.3.18
	unicode-ident@1.0.27
	unicode-linebreak@0.1.5
	unicode-script@0.5.9
	unicode-segmentation@1.13.3
	unicode-width@0.2.3
	usvg@0.48.1
	uuid@1.29.3
	version_check@0.9.5
	vte@0.15.0
	walkdir@2.5.1
	wasi@0.11.1+wasi-snapshot-preview1
	wasm-bindgen-futures@0.4.80
	wasm-bindgen-macro-support@0.2.130
	wasm-bindgen-macro@0.2.130
	wasm-bindgen-shared@0.2.130
	wasm-bindgen@0.2.130
	wayland-backend@0.3.17
	wayland-client@0.31.15
	wayland-csd-frame@0.3.0
	wayland-cursor@0.31.14
	wayland-protocols-experimental@20251230.0.3
	wayland-protocols-misc@0.3.12
	wayland-protocols-wlr@0.3.12
	wayland-protocols@0.32.13
	wayland-scanner@0.31.11
	wayland-server@0.31.14
	wayland-sys@0.31.11
	web-sys@0.3.107
	weezl@0.1.12
	wgpu-core-deps-apple@30.0.2
	wgpu-core-deps-emscripten@30.0.2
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
	windows-sys@0.59.0
	windows-sys@0.61.2
	windows-targets@0.52.6
	windows-threading@0.2.1
	windows@0.62.2
	windows_aarch64_gnullvm@0.52.6
	windows_aarch64_msvc@0.52.6
	windows_i686_gnu@0.52.6
	windows_i686_gnullvm@0.52.6
	windows_i686_msvc@0.52.6
	windows_x86_64_gnu@0.52.6
	windows_x86_64_gnullvm@0.52.6
	windows_x86_64_msvc@0.52.6
	winnow@0.7.15
	winnow@1.0.5
	wl-clipboard-rs@0.9.5
	x11rb-protocol@0.13.2
	x11rb@0.13.2
	xcursor@0.3.11
	xkbcommon@0.8.0
	xkeysym@0.2.1
	xml-rs@0.8.29
	yazi@0.2.2
	zbus-lockstep-macros@0.5.2
	zbus-lockstep@0.5.2
	zbus@5.19.0
	zbus_macros@5.19.0
	zbus_names@4.3.5
	zbus_xml@5.2.1
	zcheapstr@1.4.0
	zeno@0.3.3
	zerocopy-derive@0.8.66
	zerocopy@0.8.66
	zlib-rs@0.6.9
	zmij@1.0.23
	zune-core@0.5.3
	zune-jpeg@0.5.15
	zvariant@5.15.1
	zvariant_derive@5.15.1
	zvariant_utils@4.2.0
"

VICTI_VERSION="0.3.0-dev"
VICTI_REPOS="victi-shell limen-protocols scaena victi-config"
VICTI_CRATES="victi-shell/supervisor victi-shell/lock"
VICTI_PARTS="shell lock"
# The documents for users (the rest of docs/ are working papers).
VICTI_USER_DOCS="victi-shell/architecture.md victi-shell/bar-modules.md
	victi-shell/reference.md"

inherit xdg victi optfeature

DESCRIPTION="VictiDE shell: bar, dock, notifications, launcher, screen lock"
LICENSE="GPL-3 BSD MIT"
# The crates its programs compile in.
LICENSE+=" 0BSD Apache-2.0 Apache-2.0-with-LLVM-exceptions BSD BSD-2 CC0-1.0
	GPL-2 ISC MIT Unicode-3.0 Unlicense ZLIB"
KEYWORDS="~amd64"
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
	sys-apps/util-linux
	|| ( media-libs/mesa[vulkan] x11-drivers/nvidia-drivers )
	media-libs/vulkan-loader
	~gui-wm/limen-0.3.0_pre
	~gui-wm/metator-0.3.0_pre
	~gui-apps/scaena-0.3.0_pre
	~gui-apps/victi-config-0.3.0_pre
"
DEPEND="${COMMON_DEPEND}"

src_install() {
	victi_stage
	# victi-shell's scene directories (every top-level directory of its tree with a .scn
	# file, as the justfile's install has it) but the greeter's, which is victi-greeter's;
	# portal/ is victi-portal's, settings/ victi-settings's.
	local d
	for d in "${WORKDIR}"/victi-shell/*/; do
		d=$(basename "$d")
		[[ $d == greeter || ! -d ${WORKDIR}/stage/usr/share/victi/scenes/$d ]] || victi_take "usr/share/victi/scenes/$d"
	done
	# The wallpapers it ships (victi-tide.png the default; GPL-3.0, wallpapers/LICENSE.md).
	victi_take usr/bin/victi-shell usr/bin/victi-lock etc/pam.d/victi-lock \
		usr/share/victi/wallpapers
	# The launcher's "Welcome tour" (victi-shell msg welcome open).
	victi_take usr/share/applications/victi-welcome.desktop
	# The looks it ships: every folder of victi-shell's looks/ (victi, victi-classic,
	# victi-planum, victi-vitrum: docs/looks.md in victi-session). A new one beside them needs no line here.
	for d in "${WORKDIR}"/victi-shell/looks/*/; do
		victi_take "usr/share/victi/looks/$(basename "$d")"
	done
	# The plugins it ships, all off until turned on (docs/plugins.md in victi-session).
	victi_take usr/share/victi/plugins
	victi_legal victi-shell victi-shell victi-shell-supervisor victi-shell-lock
	install -Dm644 "${WORKDIR}/victi-shell/wallpapers/LICENSE.md" \
		"${ED}/usr/share/licenses/${PN}/WALLPAPERS.md" || die
	# The shell's icons are the Phosphor Light font (MIT), installed with the scenes
	# (share/victi/scenes/lib/fonts/, its licence beside it); its notice with the others.
	install -Dm644 "${WORKDIR}/victi-shell/lib/fonts/Phosphor-Light.LICENSE.txt" \
		"${ED}/usr/share/licenses/${PN}/THIRD-PARTY-phosphor-icons.txt" || die
	# victi-shell palette is a translation of Iris's generator (MIT).
	install -Dm644 "${WORKDIR}/victi-shell/supervisor/src/palette.LICENSE-iris.txt" \
		"${ED}/usr/share/licenses/${PN}/THIRD-PARTY-iris.txt" || die
	install -Dm644 "${WORKDIR}/victi-shell/THIRD-PARTY.md" \
		"${ED}/usr/share/doc/victi-shell/THIRD-PARTY.md" || die
	victi_docs victi-shell victi-shell
}

pkg_postinst() {
	xdg_pkg_postinst
	optfeature 'network module of the bar' net-misc/networkmanager
	optfeature 'volume module of the bar' media-video/wireplumber
	optfeature 'the default terminal' gui-terms/foot
	elog 'In the GURU overlay: media-fonts/inter (the typeface the shell is drawn in)'
	elog 'In the GURU overlay: app-misc/brightnessctl (brightness)'
}

pkg_postrm() {
	xdg_pkg_postrm
}
