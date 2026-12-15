# Copyright 2026 The VictiDE authors
# Distributed under the terms of the GNU General Public License v3

# @ECLASS: victi.eclass
# @MAINTAINER:
# The VictiDE authors (https://github.com/VictiDE/victi-session/issues)
# @SUPPORTED_EAPIS: 8
# @PROVIDES: cargo
# @BLURB: Build one part of VictiDE from its repositories, side by side.
# @DESCRIPTION:
# VictiDE is nine repositories that build against each other by relative
# path (../limen-protocols) and are released as one: the same tag in all of
# them.  An ebuild of this overlay names the repositories its part is built
# from; this eclass fetches them (the tag tarballs GitHub makes, or git for
# 9999), puts them side by side under ${WORKDIR}, builds the part's programs
# with cargo.eclass and stages its files with victi-session's own install
# recipe (`just parts="..." install /usr`), the one the packages of every
# distribution take their files from.  src_install then picks them with
# victi_take, as the Arch recipe's package functions do.

case ${EAPI} in
	8) ;;
	*) die "${ECLASS}: EAPI ${EAPI:-0} not supported" ;;
esac

if [[ -z ${_VICTI_ECLASS} ]]; then
_VICTI_ECLASS=1

# @ECLASS_VARIABLE: VICTI_REPOS
# @PRE_INHERIT
# @REQUIRED
# @DESCRIPTION:
# The repositories the part is built from, the part's own first.
# victi-session (the install recipe, the notices tool) is added by itself.

# @ECLASS_VARIABLE: VICTI_CRATES
# @PRE_INHERIT
# @DEFAULT_UNSET
# @DESCRIPTION:
# The cargo directories of the part's programs, relative to the
# side-by-side tree (victi-shell/supervisor).  Unset for a part without
# programs.

# @ECLASS_VARIABLE: VICTI_PARTS
# @DEFAULT_UNSET
# @DESCRIPTION:
# The part's names in victi-session's build/justfile (`shell lock`): what
# `just install` stages for it.

# @ECLASS_VARIABLE: VICTI_VERSION
# @PRE_INHERIT
# @DEFAULT_UNSET
# @DESCRIPTION:
# VictiDE's version as the tags have it (0.3.1, 0.3.1-rc.1); ${PV} is
# Gentoo's form of it.  Written by victi-session's dev/set-version.  Not
# used by 9999.

# @ECLASS_VARIABLE: VICTI_VITREUS_COMMIT
# @PRE_INHERIT
# @DEFAULT_UNSET
# @DESCRIPTION:
# Set by the part that carries the look `vitreus` (victi-session): the
# commit of upstream's repository its recipe pins.  With it go
# VICTI_VITREUS_VERSION and VICTI_VITREUS_RECIPE, the look's version and the
# sha256 of its recipe, which src_prepare holds the sources to.  9999 reads
# the pin from the checkout and needs only a non-empty value.

# @ECLASS_VARIABLE: VICTI_BINDGEN
# @PRE_INHERIT
# @DEFAULT_UNSET
# @DESCRIPTION:
# Non-empty when a crate of the part generates bindings with libclang
# (PipeWire's): LLVM_COMPAT must be set too.

_VICTI_GITHUB="https://github.com/VictiDE"
_VICTI_VITREUS_GITHUB="https://github.com/natepayn3/Vitreus"

# @FUNCTION: _victi_repos
# @INTERNAL
# @DESCRIPTION:
# The repositories the part is built from, each once.
_victi_repos() {
	local r seen=" " tools=
	# The install recipe and the notices tool are victi-session's.
	[[ -n ${VICTI_CRATES} ]] && tools=victi-session
	for r in ${VICTI_REPOS} ${tools}; do
		[[ ${seen} == *" ${r} "* ]] && continue
		seen+="${r} "
		echo "${r}"
	done
}

if [[ -n ${VICTI_CRATES} ]]; then
	RUST_MIN_VER="1.91.0"
	inherit cargo
	[[ -n ${VICTI_BINDGEN} ]] && inherit llvm-r1
	PYTHON_COMPAT=( python3_{11..15} )
	inherit python-any-r1
fi
if [[ ${PV} == 9999 ]]; then
	# victi-session records the other repositories as submodules (repos/,
	# a working set); a part is built from the ones fetched side by side.
	EGIT_SUBMODULES=()
	inherit git-r3
fi

HOMEPAGE="https://github.com/VictiDE/victi-session"
S="${WORKDIR}/${VICTI_REPOS%% *}"
SLOT="0"
# The suites render with a software Vulkan driver, start private buses and
# take about forty minutes; they are run upstream (`just check`).  Gentoo's
# mirrors do not hold this overlay's distfiles.
RESTRICT="test mirror"

if [[ ${PV} != 9999 ]]; then
	for _victi_r in $(_victi_repos); do
		SRC_URI+=" ${_VICTI_GITHUB}/${_victi_r}/archive/refs/tags/v${VICTI_VERSION}.tar.gz -> ${_victi_r}-${VICTI_VERSION}.tar.gz"
	done
	unset _victi_r
	if [[ -n ${VICTI_VITREUS_COMMIT} ]]; then
		SRC_URI+=" ${_VICTI_VITREUS_GITHUB}/archive/${VICTI_VITREUS_COMMIT}.tar.gz -> Vitreus-${VICTI_VITREUS_COMMIT}.tar.gz"
	fi
	[[ -n ${VICTI_CRATES} ]] && SRC_URI+=" ${CARGO_CRATE_URIS}"
fi

if [[ -n ${VICTI_CRATES} ]]; then
	BDEPEND+="
		${PYTHON_DEPS}
		dev-build/just
		virtual/pkgconfig
	"
	[[ -n ${VICTI_BINDGEN} ]] && BDEPEND+=" $(llvm_gen_dep 'llvm-core/clang:${LLVM_SLOT}')"
fi

# The programs are Rust: nothing here honours CFLAGS or LDFLAGS the way
# the QA checks look for.
[[ -n ${VICTI_CRATES} ]] && QA_FLAGS_IGNORED="usr/bin/.* usr/lib/victi.*"

# @FUNCTION: victi_pkg_setup
# @DESCRIPTION:
# The Rust toolchain (cargo.eclass), libclang where bindings are generated,
# and a Python for the build's tools.
victi_pkg_setup() {
	[[ -n ${VICTI_CRATES} ]] || return
	python-any-r1_pkg_setup
	[[ -n ${VICTI_BINDGEN} ]] && llvm-r1_pkg_setup
	rust_pkg_setup
}

# @FUNCTION: _victi_crate_dirs
# @INTERNAL
# @DESCRIPTION:
# The part's cargo directories, absolute.
_victi_crate_dirs() {
	local c
	for c in ${VICTI_CRATES}; do
		echo "${WORKDIR}/${c}"
	done
}

# @FUNCTION: _victi_locks
# @INTERNAL
# @DESCRIPTION:
# A crate without a Cargo.lock of its own (victi-config) builds with the one
# victi-session keeps for it (packaging/arch/locks); a release takes that
# one wherever there is one, as the Arch recipe does.
_victi_locks() {
	local c n locks="${WORKDIR}/victi-session/packaging/arch/locks"
	for c in ${VICTI_CRATES}; do
		n=${c//\//-}
		if [[ -f ${locks}/${n}.lock ]] && { [[ ${PV} != 9999 ]] || [[ ! -f ${WORKDIR}/${c}/Cargo.lock ]]; }; then
			cp "${locks}/${n}.lock" "${WORKDIR}/${c}/Cargo.lock" || die
		fi
		[[ -f ${WORKDIR}/${c}/Cargo.lock ]] || die "${c} has no Cargo.lock"
	done
}

# @FUNCTION: _victi_live_vendor
# @INTERNAL
# @DESCRIPTION:
# 9999: every crate the part's lock files name, fetched into the shared
# cargo cache below DISTDIR and copied to ${ECARGO_VENDOR}, so that the
# later phases need no network.  cargo_live_src_unpack does this for one
# workspace in ${S}; a part here may be several (victi-shell's supervisor
# and lock), each with its own lock.
_victi_live_vendor() {
	local distdir=${PORTAGE_ACTUAL_DISTDIR:-${DISTDIR}}
	# cargo_live_src_unpack's own place.
	local home="${ECARGO_REGISTRY_DIR:-${distdir}/cargo-registry}"
	local dirs=( $(_victi_crate_dirs) ) d sync=()
	for d in "${dirs[@]:1}"; do
		sync+=( --sync "${d}/Cargo.toml" )
	done
	addwrite "${home}"
	mkdir -p "${home}" "${ECARGO_VENDOR}" "${ECARGO_HOME}" || die
	pushd "${dirs[0]}" >/dev/null || die
	einfo "cargo vendor --locked (${VICTI_CRATES})"
	if ! CARGO_HOME="${home}" "${CARGO}" vendor --locked "${sync[@]}" "${ECARGO_VENDOR}" >/dev/null; then
		# Between releases a part's lock may lag behind the others' heads
		# (a release's must hold: the release ebuild builds with it as it is).
		ewarn "a Cargo.lock of ${VICTI_CRATES} needs updating for the repositories as they are:"
		ewarn "building with the newest crates it lacks"
		rm -rf "${ECARGO_VENDOR}" || die
		CARGO_HOME="${home}" "${CARGO}" vendor "${sync[@]}" "${ECARGO_VENDOR}" >/dev/null ||
			die "cargo vendor (${VICTI_CRATES})"
	fi
	popd >/dev/null || die
	cargo_gen_config
}

# @FUNCTION: victi_src_unpack
# @DESCRIPTION:
# The repositories side by side under ${WORKDIR}, Vitreus's source beside
# them for the part that carries the look, and the crates.
victi_src_unpack() {
	local r
	if [[ ${PV} == 9999 ]]; then
		for r in $(_victi_repos); do
			git-r3_fetch "${_VICTI_GITHUB}/${r}.git"
			git-r3_checkout "${_VICTI_GITHUB}/${r}.git" "${WORKDIR}/${r}"
		done
		if [[ -n ${VICTI_VITREUS_COMMIT} ]]; then
			local pin
			pin=$(_victi_look_field commit upstream.toml)
			[[ -n ${pin} ]] || die "looks/vitreus/upstream.toml names no commit"
			git-r3_fetch "${_VICTI_VITREUS_GITHUB}.git" "${pin}"
			git-r3_checkout "${_VICTI_VITREUS_GITHUB}.git" "${WORKDIR}/Vitreus"
		fi
		if [[ -n ${VICTI_CRATES} ]]; then
			_victi_locks
			_victi_live_vendor
		fi
		return
	fi
	if [[ -n ${VICTI_CRATES} ]]; then
		cargo_src_unpack
	else
		default
	fi
	for r in $(_victi_repos); do
		# cargo_src_unpack makes ${S}, empty, before the tarball has it.
		if [[ -d ${WORKDIR}/${r} ]]; then
			rmdir "${WORKDIR}/${r}" || die
		fi
		mv "${WORKDIR}/${r}-${VICTI_VERSION}" "${WORKDIR}/${r}" || die
	done
	if [[ -n ${VICTI_VITREUS_COMMIT} ]]; then
		mv "${WORKDIR}/Vitreus-${VICTI_VITREUS_COMMIT}" "${WORKDIR}/Vitreus" || die
	fi
}

# @FUNCTION: _victi_look_field
# @INTERNAL
# @USAGE: <key> <file>
# @DESCRIPTION:
# One value of a TOML file of the look's recipe.
_victi_look_field() {
	sed -n "s/^$1 = \"\(.*\)\"\$/\1/p" "${WORKDIR}/victi-session/looks/vitreus/$2" | head -n 1
}

# @FUNCTION: _victi_look_recipe
# @INTERNAL
# @DESCRIPTION:
# The sha256 of the look's recipe (packaging/aur/generate.py's
# look_recipe_digest).
_victi_look_recipe() {
	(cd "${WORKDIR}/victi-session/looks/vitreus" && find . -type f ! -path ./README.md -print |
		LC_ALL=C sort | xargs -d '\n' sha256sum | sha256sum | cut -d' ' -f1)
}

# @FUNCTION: _victi_rev_of
# @INTERNAL
# @USAGE: <repository>
# @DESCRIPTION:
# The commit a repository is built from: its checkout's, or the one `git
# archive` wrote into the tag tarball.
_victi_rev_of() {
	local d="${WORKDIR}/$1" v
	if [[ -e ${d}/.git ]]; then
		git -C "${d}" rev-parse HEAD || die
		return
	fi
	v=$(sed -n 's/^node: \([0-9a-f]\{40\}\)$/\1/p' "${d}/.git_archival.txt" 2>/dev/null)
	echo "${v:-unknown}"
}

# @FUNCTION: victi_src_prepare
# @DESCRIPTION:
# The lock files in place, the record of what the part is built from
# (REVISIONS: what every program's --version reports), and the look's pin
# held to the ebuild's.
victi_src_prepare() {
	local r
	default
	for r in $(_victi_repos); do
		echo "${r} $(_victi_rev_of "${r}")"
	done > "${WORKDIR}/REVISIONS" || die
	if [[ ${PV} != 9999 ]]; then
		[[ -n ${VICTI_CRATES} ]] && _victi_locks
		if [[ -n ${VICTI_VITREUS_COMMIT} ]]; then
			local pin version
			pin=$(_victi_look_field commit upstream.toml)
			version=$(_victi_look_field version look.toml)
			[[ ${pin} == "${VICTI_VITREUS_COMMIT}" && ${version} == "${VICTI_VITREUS_VERSION}" ]] ||
				die "Vitreus: the ebuild has ${VICTI_VITREUS_COMMIT}, look ${VICTI_VITREUS_VERSION}; looks/vitreus pins ${pin}, look ${version}"
			[[ $(_victi_look_recipe) == "${VICTI_VITREUS_RECIPE}" ]] ||
				die "Vitreus: looks/vitreus is not the recipe of look ${VICTI_VITREUS_VERSION} the ebuild records"
		fi
	fi
}

# @FUNCTION: victi_src_configure
# @DESCRIPTION:
# cargo.eclass's configuration; every crate is in ${ECARGO_VENDOR}, so the
# build runs with --frozen.
victi_src_configure() {
	[[ -n ${VICTI_CRATES} ]] || return
	# One target directory for every program of the part.
	export CARGO_TARGET_DIR="${WORKDIR}/target"
	# The commit each program reports in --version.
	export VICTI_REVISIONS="${WORKDIR}/REVISIONS"
	cargo_src_configure --frozen
}

# @FUNCTION: _victi_just
# @INTERNAL
# @USAGE: <argument>...
# @DESCRIPTION:
# just, with its temporary files in the build's own directory.
_victi_just() {
	just --tempdir "${T}" --justfile "${WORKDIR}/victi-session/justfile" layout=side "$@"
}

# @FUNCTION: victi_src_compile
# @DESCRIPTION:
# The part's programs, the third-party notices of each (every crate it
# compiles in, with the licence texts found in their sources), and the look
# `vitreus` for the part that carries it: made offline by victi-session's
# looks/vitreus/build.sh from the fetched source, whose tree it holds to
# upstream.toml's sha256, and verified.
victi_src_compile() {
	[[ -n ${VICTI_CRATES} ]] || return
	local c f out="${WORKDIR}/out/release"
	mkdir -p "${out}" "${WORKDIR}/notices" || die
	for c in ${VICTI_CRATES}; do
		pushd "${WORKDIR}/${c}" >/dev/null || die
		cargo_src_compile
		CARGO_HOME="${ECARGO_HOME}" "${EPYTHON}" "${WORKDIR}/victi-session/packaging/third-party-notices.py" \
			--crate . > "${WORKDIR}/notices/${c//\//-}.txt" || die "third-party notices of ${c}"
		popd >/dev/null || die
	done
	# Where victi-session's install recipe looks for the programs:
	# ${CARGO_TARGET_DIR}/release.
	while IFS= read -r -d '' f; do
		cp -p "${f}" "${out}/" || die
	done < <(find "$(cargo_target_dir)" -maxdepth 1 -type f -perm -u+x ! -name '*.so' ! -name '*.d' -print0)
	if [[ -n ${VICTI_VITREUS_COMMIT} ]]; then
		mkdir -p "${T}/look" || die
		TMPDIR="${T}/look" CARGO_TARGET_DIR="${WORKDIR}/out" \
			_victi_just look-vitreus "${WORKDIR}/Vitreus" || die "the look vitreus"
	fi
}

# @FUNCTION: victi_stage
# @DESCRIPTION:
# The staging tree ${WORKDIR}/stage: what `just install /usr` puts where for
# this part.  To be called first in src_install.
victi_stage() {
	# The programs read /usr/share/doc/NAME/REVISION as it is written.
	docompress -x "/usr/share/doc/${PN}"
	[[ -n ${VICTI_PARTS} ]] || return
	mkdir -p "${T}/look" || die
	TMPDIR="${T}/look" CARGO_TARGET_DIR="${WORKDIR}/out" DESTDIR="${WORKDIR}/stage" \
		_victi_just parts="${VICTI_PARTS}" install /usr >/dev/null || die "just install"
	# The manifest lists the installed system's paths (for `just uninstall`);
	# Portage keeps its own.
	rm "${WORKDIR}/stage/usr/share/victi/install-manifest" || die
}

# @FUNCTION: victi_take
# @USAGE: <path>...
# @DESCRIPTION:
# Take files out of the staging tree (paths relative to it) into the image.
# Left out: systemd's user units unless USE=systemd (without a user manager
# victi-session supervises the session itself and D-Bus starts the portal),
# and the sysusers.d and tmpfiles.d lines written for other distributions
# (Gentoo's greetd package makes its own user; the ebuild installs its own
# tmpfiles.d file).
victi_take() {
	local f
	for f in "$@"; do
		[[ -e ${WORKDIR}/stage/${f} || -L ${WORKDIR}/stage/${f} ]] || die "missing in staging: ${f}"
		case ${f} in
			usr/lib/systemd/*)
				if ! in_iuse systemd || ! use systemd; then
					einfo "left out without USE=systemd: /${f}"
					continue
				fi
				;;
			usr/lib/sysusers.d/*|usr/lib/tmpfiles.d/*)
				einfo "left out on Gentoo: /${f}"
				continue
				;;
		esac
		dodir "/$(dirname "${f}")"
		cp -dR --preserve=mode,timestamps,links "${WORKDIR}/stage/${f}" "${ED}/${f}" || die
	done
}

# @FUNCTION: victi_legal
# @USAGE: <package> <repository> [program...]
# @DESCRIPTION:
# The licence of a part and the third-party notices of its programs, into
# /usr/share/licenses/${PN}: the notices must travel with the programs.
victi_legal() {
	local repo=$2 n
	shift 2
	insinto "/usr/share/licenses/${PN}"
	doins "${WORKDIR}/${repo}/LICENSE"
	if [[ -f ${WORKDIR}/${repo}/THIRD-PARTY.md ]]; then
		doins "${WORKDIR}/${repo}/THIRD-PARTY.md"
	fi
	for n in "$@"; do
		newins "${WORKDIR}/notices/${n}.txt" "THIRD-PARTY-${n}.txt"
	done
}

# @FUNCTION: victi_docs
# @USAGE: <package> <repository>
# @DESCRIPTION:
# README, the documents for users (VICTI_USER_DOCS: REPO/FILE, FILE in
# REPO's docs/) and the REVISION record.
victi_docs() {
	local d
	insinto "/usr/share/doc/$1"
	doins "${WORKDIR}/$2/README.md"
	for d in ${VICTI_USER_DOCS}; do
		[[ ${d} == "$2"/* ]] || continue
		d=${d#"$2"/}
		insinto "/usr/share/doc/$1/$(dirname "${d}")"
		doins "${WORKDIR}/$2/docs/${d}"
	done
	victi_revision "$1" "$2"
}

# @FUNCTION: victi_revision
# @USAGE: <package> <repository>
# @DESCRIPTION:
# /usr/share/doc/PACKAGE/REVISION: which commit of which repository the
# package was built from.
victi_revision() {
	dodir "/usr/share/doc/$1"
	printf '%s %s\nvicti %s\n' "$2" "$(awk -v r="$2" '$1 == r { print $2 }' "${WORKDIR}/REVISIONS")" \
		"${PVR}" > "${ED}/usr/share/doc/$1/REVISION" || die
}

fi

EXPORT_FUNCTIONS pkg_setup src_unpack src_prepare src_configure src_compile
