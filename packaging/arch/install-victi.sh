#!/usr/bin/env bash
# Install VictiDE on Arch Linux from the packages of a GitHub release of victi-session.
#
#   bash install-victi.sh [OPTIONS]        (bash install-victi.sh --help)
#
# Attached to every release (vX.Y.Z) of https://github.com/VictiDE/victi-session next to
# the packages, SHA256SUMS and its signature SHA256SUMS.sig; this copy installs the release
# named in `release_version` below and carries VictiDE's release key (`release_key` below).
# Run it as yourself, not as root: it checks the system, downloads SHA256SUMS and its
# signature over HTTPS into a private temporary directory, checks the signature with gpgv
# against the release key it carries (in a keyring of its own: never yours, never a key
# server), then downloads the packages, checks every one against SHA256SUMS and only then
# runs `sudo pacman -U` with all of them, one transaction. It changes nothing else: no
# display manager, no service, no settings of anyone's, no keyring (pacman's included).
#
# In victi-session: packaging/arch/install-victi.sh, where the release key is left empty:
# packaging/arch/release-assets.sh writes it into the copy it attaches to a release, from
# packaging/keys/. packaging/release.md says how a release's files are put together and
# signed, the manual's chapter 3 how to use this; packaging/arch/test-install-victi.sh
# tests it.

# Run by sh, not bash: say so before anything bash-only is read.
if [ -z "${BASH_VERSION:-}" ]; then
    echo "install-victi: run it with bash: bash install-victi.sh" >&2
    exit 2
fi
if ((BASH_VERSINFO[0] < 4)); then
    echo "install-victi: needs bash 4 or newer" >&2
    exit 2
fi
set -euo pipefail
umask 077
export LC_ALL=C

# The release this script installs by default; dev/set-version writes it.
release_version=0.3.0-dev

# The packages of a release, NAME:ARCH, as packaging/aur/victi/PKGBUILD makes them (its
# pkgname, in that order; victi-bin's _pkgs is the same list). release-assets.sh takes the
# list from here (--list-packages), so the release and this script agree on the names.
packages=(limen:x86_64 limen-protocols:any metator:x86_64 scaena:x86_64 victi-shell:x86_64
          victi-greeter:x86_64 victi-portal:x86_64 victi-config:x86_64 victi-session:x86_64
          victi-settings:x86_64 victi:any)
# The meta package's name up to 0.2.4: `victi` conflicts with it, provides and replaces it.
old_meta=victide
# Where a release's files are: RELEASES/vX.Y.Z/FILE.
releases=https://github.com/VictiDE/victi-session/releases/download
# A release's packages take about 120 MiB to download and 300 MiB installed. What this
# script asks for before it starts; pacman checks the exact need of its transaction itself.
need_download_mib=256
need_install_mib=512
# The most a downloaded file may be.
max_sums_bytes=65536
max_sig_bytes=16384
max_package_bytes=536870912

# VictiDE's release key, the OpenPGP key that signs every release's SHA256SUMS (and its
# packages, for pacman, and this installer): its fingerprint, and the key itself (the public
# part, base64 of its binary form). Both are empty in the repository; release-assets.sh fills
# them in the copy it attaches to a release, from packaging/keys/victide-release.asc, and a
# copy without them installs nothing unless told --no-verify-signature (--help).
release_key_fingerprint=
release_key='
'

me='install-victi'

usage() {
    local key="This copy carries no release key: it installs only with --dir PATH
--no-verify-signature (it is not the copy attached to a release)."
    [[ -n $release_key_fingerprint ]] &&
        key="This copy checks with VictiDE's release key, fingerprint
  $release_key_fingerprint"
    cat <<EOF
Install VictiDE $release_version on Arch Linux from its GitHub release.

  bash install-victi.sh [OPTIONS]

Run it as yourself, not as root. It checks the system, downloads the release's
SHA256SUMS and SHA256SUMS.sig from
  $releases/vVERSION/
over HTTPS into a private temporary directory, checks the signature against
VictiDE's release key, which this file carries (with gpgv, in a keyring of its
own), then downloads the packages, checks every one against SHA256SUMS, and
runs, through sudo, one command:
  sudo pacman -U -- PACKAGES...
All packages are installed in that one transaction; pacman fetches what they
depend on from your distribution's repositories and asks its own questions.
Nothing else is changed: no display manager, service, setting or keyring of
anyone's.

Options:
  --version X.Y.Z   install that release instead of $release_version
  --dir PATH        install from files already downloaded into PATH (the
                    packages, SHA256SUMS and SHA256SUMS.sig of the release; no
                    download); with --download-only, the directory to save them in
  --download-only   download and check the files, save them (into --dir PATH,
                    default ./victi-VERSION) and install nothing; works on any
                    system with bash, curl, sha256sum, base64 and gpgv
  --no-greeter      leave out victi-greeter, the login screen for greetd
                    (it is upgraded all the same when it is installed)
  --dry-run         do every check (and the download), show what would be
                    run, and change nothing; needs no root
  --yes             let pacman go on without asking (pacman --noconfirm)
  --uninstall       remove VictiDE's packages (pacman -R); your settings in
                    ~/.config/victi stay
  --list-packages   print the packages of the release (NAME PKGVER ARCH) and stop
  --verify DIR      check the release files in DIR as an install would (and the
                    signatures of the packages and of install-victi.sh beside
                    them), and stop (for the release procedure)
  --no-verify-signature
                    with --dir or --verify only: do NOT check SHA256SUMS.sig.
                    For packages you built and put together yourself
                    (release-assets.sh --unsigned); never for a download
  -h, --help        this text

$key

What the check proves: SHA256SUMS was signed with VictiDE's release key and
the packages are the files it lists, unchanged and complete. It finds a broken,
partial or mixed download, and files changed or replaced on their way or on a
mirror. It cannot find a release page whose installer was replaced too, since
this file brings the key: compare the fingerprint above with the one published
in victi-session's README, the manual (chapter 3) and the VictiDE organisation's
profile on GitHub.
EOF
}

say() { printf '%s\n' "$*"; }
note() { printf '%s: %s\n' "$me" "$*" >&2; }
die() {
    printf '%s: %s\n' "$me" "$*" >&2
    exit 1
}
usage_error() {
    printf '%s: %s (bash install-victi.sh --help)\n' "$me" "$*" >&2
    exit 2
}

# ---- options ----

version=$release_version
dir=
download_only=0
dry_run=0
yes=0
no_greeter=0
action=install
verify_dir=
version_given=0
no_verify=0

while (($# > 0)); do
    case $1 in
        --version)
            (($# >= 2)) || usage_error "--version needs X.Y.Z"
            version=$2
            version_given=1
            shift 2
            ;;
        --dir)
            (($# >= 2)) || usage_error "--dir needs a directory"
            dir=$2
            shift 2
            ;;
        --verify)
            (($# >= 2)) || usage_error "--verify needs a directory"
            verify_dir=$2
            action=verify
            shift 2
            ;;
        --download-only) download_only=1; shift ;;
        --no-greeter) no_greeter=1; shift ;;
        --dry-run) dry_run=1; shift ;;
        --yes) yes=1; shift ;;
        --uninstall) action=uninstall; shift ;;
        --no-verify-signature) no_verify=1; shift ;;
        --list-packages) action=list; shift ;;
        -h | --help)
            usage
            exit 0
            ;;
        *) usage_error "unknown argument: $1" ;;
    esac
done

if [[ $action == uninstall ]]; then
    if ((download_only || no_greeter || version_given || no_verify)) || [[ -n $dir ]]; then
        usage_error "--uninstall takes only --dry-run and --yes"
    fi
elif [[ $action == verify ]]; then
    if ((download_only || dry_run || yes || no_greeter)) || [[ -n $dir ]]; then
        usage_error "--verify takes only --version and --no-verify-signature"
    fi
elif [[ $action == install ]] && ((no_verify)) && [[ -z $dir || $download_only == 1 ]]; then
    # A download has nothing else that says whose files they are.
    usage_error "--no-verify-signature only with --dir PATH (files you made yourself), never for a download"
fi

# VictiDE's versions: X.Y.Z, or X.Y.Z-PRE (PRE lower-case letters, digits and dots,
# starting with a letter), as dev/set-version has them.
version_re='^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-[a-z][a-z0-9.]*)?$'
[[ $version =~ $version_re && $version != *..* && $version != *. ]] ||
    usage_error "not a version of VictiDE: '$version' (X.Y.Z)"
# pacman's form drops the hyphen (0.3.0-rc.1: 0.3.0rc.1); the tag has a v.
pkgver=${version//-/}
tag=v$version

if [[ $action == list ]]; then
    for p in "${packages[@]}"; do say "${p%%:*} $pkgver ${p#*:}"; done
    exit 0
fi

# ---- the release's files: names, sums ----

# The file of package NAME:ARCH in a release with package release REL.
package_file() { # package_file NAME:ARCH REL
    say "${1%%:*}-$pkgver-$2-${1#*:}.pkg.tar.zst"
}

# Which of the release's packages FILE is, and its package release: sets match_pkg and
# match_rel, or returns 1 when FILE is no package of this release.
match_package() { # match_package FILE
    local p prefix suffix rel
    for p in "${packages[@]}"; do
        prefix="${p%%:*}-$pkgver-"
        suffix="-${p#*:}.pkg.tar.zst"
        [[ $1 == "$prefix"*"$suffix" ]] || continue
        rel=${1#"$prefix"}
        rel=${rel%"$suffix"}
        [[ $rel =~ ^[1-9][0-9]*(\.[0-9]+)?$ ]] || continue
        match_pkg=$p
        match_rel=$rel
        return 0
    done
    return 1
}

# A file that looks like a package of VictiDE (any version): NAME-VER-REL-ARCH.pkg.tar.zst.
looks_like_ours() { # looks_like_ours FILE
    local p
    for p in "${packages[@]}" "$old_meta:any"; do
        [[ $1 =~ ^${p%%:*}-[^-/]+-[^-/]+-(x86_64|any)\.pkg\.tar\.zst$ ]] && return 0
    done
    return 1
}

# The tools this script runs; pacman and sudo are checked where they are needed.
need_tools() {
    local t missing=() pkgs=()
    for t in "$@"; do
        command -v -- "$t" >/dev/null 2>&1 && continue
        missing+=("$t")
        case $t in
            gpgv) pkgs+=(gnupg) ;;
            sha256sum | base64 | mktemp | df | cp | mkdir | rm) pkgs+=(coreutils) ;;
            *) pkgs+=("$t") ;;
        esac
    done
    ((${#missing[@]} == 0)) || die "needs ${missing[*]}, which is not installed (sudo pacman -S --needed ${pkgs[*]})"
}

declare -A sum_of=()   # file name -> sha256, from SHA256SUMS
declare -A file_of=()  # NAME:ARCH -> file name
pkgrel=

# Read DIR/SHA256SUMS: one line per package of the release, `SHA256  FILE`, nothing else.
# Fills sum_of and file_of, or says everything wrong with it and fails.
read_sums() { # read_sums DIR
    local sums=$1/SHA256SUMS line n=0 bad=0 f p sum
    local line_re='^([0-9a-f]{64}) [ *]([A-Za-z0-9._+-]+)$'
    [[ -f $sums && ! -L $sums ]] || die "no SHA256SUMS in $1"
    sum_of=()
    file_of=()
    pkgrel=
    while IFS= read -r line || [[ -n $line ]]; do
        n=$((n + 1))
        [[ -z $line ]] && continue
        if [[ ! $line =~ $line_re ]]; then
            note "SHA256SUMS, line $n: not 'SHA256  FILE'"
            bad=1
            continue
        fi
        sum=${BASH_REMATCH[1]}
        f=${BASH_REMATCH[2]}
        if ! match_package "$f"; then
            note "SHA256SUMS lists $f, which is not a package of VictiDE $version"
            bad=1
            continue
        fi
        if [[ -n ${file_of[$match_pkg]:-} ]]; then
            note "SHA256SUMS lists ${match_pkg%%:*} twice: ${file_of[$match_pkg]} and $f"
            bad=1
            continue
        fi
        if [[ -n $pkgrel && $match_rel != "$pkgrel" ]]; then
            note "SHA256SUMS mixes builds: $f, and others of package release $pkgrel"
            bad=1
            continue
        fi
        pkgrel=$match_rel
        file_of[$match_pkg]=$f
        sum_of[$f]=$sum
    done <"$sums"
    for p in "${packages[@]}"; do
        if [[ -z ${file_of[$p]:-} ]]; then
            note "SHA256SUMS does not list ${p%%:*} $pkgver (${p#*:})"
            bad=1
        fi
    done
    ((bad == 0)) || die "SHA256SUMS is not that of VictiDE $version's release: nothing was installed"
}

# Every package in DIR is a regular file whose sha256 is the one SHA256SUMS gives.
check_sums() { # check_sums DIR
    local p f out bad=0
    for p in "${packages[@]}"; do
        f=${file_of[$p]}
        if [[ ! -f $1/$f || -L $1/$f ]]; then
            note "missing: $f"
            bad=1
            continue
        fi
        out=$(sha256sum -- "$1/$f") || die "sha256sum failed on $f"
        if [[ ${out%% *} != "${sum_of[$f]}" ]]; then
            note "$f: its sha256 is ${out%% *}, SHA256SUMS says ${sum_of[$f]}"
            bad=1
        fi
    done
    ((bad == 0)) || die "the packages do not match SHA256SUMS: nothing was installed"
}

# A directory of release files holds no package of VictiDE that SHA256SUMS does not list
# (another version or build beside it, a file left from before).
check_no_extra() { # check_no_extra DIR
    local path f bad=0
    for path in "$1"/*.pkg.tar.zst; do
        [[ -e $path || -L $path ]] || continue
        f=${path##*/}
        if looks_like_ours "$f" && [[ -z ${sum_of[$f]:-} ]]; then
            note "$1 also holds $f, which SHA256SUMS does not list"
            bad=1
        fi
    done
    ((bad == 0)) || die "$1 holds packages of VictiDE beside this release's: keep only one release's files there"
}

# ---- the signature ----

# Where the files go before they are checked and installed: a new directory of our own
# (mktemp -d: mode 0700, a name nobody could have prepared), removed on exit.
work=
make_work() {
    work=$(mktemp -d "${TMPDIR:-/tmp}/victi-install.XXXXXXXXXX") || die "cannot make a temporary directory"
    trap 'rm -rf -- "$work"' EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM
    [[ -d $work && ! -L $work && -O $work ]] || die "the temporary directory $work is not ours"
}

# Said whenever a signature is not checked, so that it is never missed.
warn_unverified() {
    note "******************************************************************************"
    note "--no-verify-signature: the signature of SHA256SUMS is NOT checked. Nothing shows"
    note "that these files are VictiDE's release; only that the packages match the"
    note "SHA256SUMS beside them. Right only for packages you built and put together"
    note "yourself (release-assets.sh --unsigned)."
    note "******************************************************************************"
}

# Without a release key there is nothing to check a signature with.
need_release_key() {
    [[ -n $release_key_fingerprint ]] && return 0
    die "this copy of install-victi.sh carries no release key, so it cannot check a release's signature: use the install-victi.sh attached to the release (manual, chapter 3). For packages you built yourself: --dir PATH --no-verify-signature"
}

# A keyring of the release key alone, for gpgv, in our temporary directory: never the
# user's keyrings or pacman's, nothing from a key server. gpgv reads binary keys only.
keyring=
release_keyring() {
    [[ -n $keyring ]] && return 0
    mkdir -m 700 -- "$work/gnupg"
    base64 -d <<<"$release_key" >"$work/gnupg/release-key.gpg" 2>/dev/null && [[ -s $work/gnupg/release-key.gpg ]] ||
        die "the release key in this installer is damaged: download install-victi.sh again"
    keyring=$work/gnupg/release-key.gpg
}

# FILE.sig is a good signature of FILE by the release key, or this fails with what is wrong.
# gpgv says what it found on its status lines (gnupg's doc/DETAILS); its exit code alone
# is not enough: it is 0 for a good signature by an expired key.
check_signature() { # check_signature FILE.sig FILE
    local sig=$1 file=$2 name=${2##*/} rc=0 f good=0 bad=0 expired=0 revoked=0 nodata=0
    local other='' errsig='' primary='' when='' why
    release_keyring
    gpgv --homedir "$work/gnupg" --keyring "$keyring" --status-fd 3 -- "$sig" "$file" \
        3>"$work/gpgv.status" >"$work/gpgv.log" 2>&1 || rc=$?
    while read -r -a f; do
        [[ ${f[0]:-} == '[GNUPG:]' ]] || continue
        case ${f[1]:-} in
            GOODSIG) good=$((good + 1)) ;;
            # VALIDSIG FPR DATE TIME EXPIRES VERSION 0 PKALGO HASHALGO CLASS PRIMARY-FPR
            VALIDSIG) primary=${f[11]:-${f[2]:-}} ;;
            BADSIG) bad=1 ;;
            EXPKEYSIG) expired=1 ;;
            KEYEXPIRED) when=${f[2]:-} ;;
            REVKEYSIG) revoked=1 ;;
            # ERRSIG KEYID PKALGO HASHALGO CLASS TIME RC FPR; RC 9: no such key in the keyring
            ERRSIG) if [[ ${f[7]:-} == 9 ]]; then other=${f[8]:-${f[2]:-}}; else errsig="code ${f[7]:-?}"; fi ;;
            NODATA) nodata=1 ;;
        esac
    done <"$work/gpgv.status"
    if ((bad)); then
        die "BAD signature of $name: it is not the file VictiDE's release key signed (changed, damaged or replaced): nothing was installed"
    elif ((nodata)); then
        die "${sig##*/} is no OpenPGP signature: nothing was installed"
    elif [[ -n $other ]]; then
        die "${sig##*/} is signed by another key ($other), not by VictiDE's release key $release_key_fingerprint: these are not the release's files, or this installer is not the one of this release: nothing was installed"
    elif ((revoked)); then
        die "${sig##*/} is signed by VictiDE's release key $release_key_fingerprint, which is revoked: do not install these files; the releases page and README say what replaced it: nothing was installed"
    elif ((expired)); then
        [[ $when =~ ^[0-9]+$ ]] && printf -v when ' on %(%Y-%m-%d)T' "$when"
        die "${sig##*/} is signed by VictiDE's release key $release_key_fingerprint, whose copy in this installer expired${when}: download the newest install-victi.sh (it carries the key renewed or the one that replaced it), compare its fingerprint (manual, chapter 3) and run that: nothing was installed"
    elif ((rc != 0 || good != 1)) || [[ -n $errsig || $primary != "$release_key_fingerprint" ]]; then
        why=
        while IFS= read -r f; do [[ -n $f ]] && why=$f; done <"$work/gpgv.log"
        die "the signature of $name could not be verified (gpgv exit $rc${errsig:+, $errsig}${why:+: $why}): nothing was installed"
    fi
}

# DIR/SHA256SUMS.sig is a good signature of DIR/SHA256SUMS by the release key; SHOWN names
# the directory in messages.
check_sums_signature() { # check_sums_signature DIR SHOWN
    local sig=$1/SHA256SUMS.sig
    [[ -f $1/SHA256SUMS && ! -L $1/SHA256SUMS ]] || die "no SHA256SUMS in $2"
    [[ -f $sig && ! -L $sig ]] ||
        die "no SHA256SUMS.sig in $2: SHA256SUMS is not signed, so nothing shows these are VictiDE's release files: nothing was installed (every release has it; a set put together with release-assets.sh --unsigned is for trials only)"
    check_signature "$sig" "$1/SHA256SUMS"
}

if [[ $action == verify ]]; then
    need_tools sha256sum mktemp rm
    ((no_verify)) || need_release_key
    ((no_verify)) || need_tools gpgv base64 mkdir
    [[ -d $verify_dir ]] || die "no directory $verify_dir"
    make_work
    if ((no_verify)); then
        warn_unverified
        read_sums "$verify_dir"
    else
        check_sums_signature "$verify_dir" "$verify_dir"
        read_sums "$verify_dir"
    fi
    check_no_extra "$verify_dir"
    check_sums "$verify_dir"
    if ((no_verify)); then
        say "$verify_dir: VictiDE $version, package release $pkgrel: all ${#packages[@]} packages match SHA256SUMS (signatures NOT checked)"
        exit 0
    fi
    # The other signatures a release carries, where they are: the packages' (for pacman) and
    # the installer's.
    signed=(SHA256SUMS)
    for f in "${file_of[@]}" install-victi.sh; do
        [[ -e $verify_dir/$f.sig ]] || continue
        [[ -f $verify_dir/$f ]] || die "$verify_dir has $f.sig but no $f"
        check_signature "$verify_dir/$f.sig" "$verify_dir/$f"
        signed+=("$f")
    done
    say "$verify_dir: VictiDE $version, package release $pkgrel: all ${#packages[@]} packages match SHA256SUMS; ${#signed[@]} signatures by the release key $release_key_fingerprint are good (SHA256SUMS and $((${#signed[@]} - 1)) more)"
    exit 0
fi

# ---- the system ----

# Arch Linux or a distribution built on it (ID or ID_LIKE `arch` in os-release), x86_64,
# with pacman. Read, never sourced.
check_arch_system() {
    local f line key value id='' like='' os
    os=$(uname -s)
    [[ $os == Linux ]] || die "this is $os: VictiDE's packages are for Arch Linux"
    for f in /etc/os-release /usr/lib/os-release; do
        [[ -r $f ]] || continue
        while IFS= read -r line || [[ -n $line ]]; do
            [[ $line == *=* ]] || continue
            key=${line%%=*}
            value=${line#*=}
            value=${value#[\"\']}
            value=${value%[\"\']}
            case $key in
                ID) id=$value ;;
                ID_LIKE) like=$value ;;
            esac
        done <"$f"
        break
    done
    [[ -n $id ]] || die "cannot tell which distribution this is (no /etc/os-release): the packages are for Arch Linux"
    [[ " $id $like " == *" arch "* ]] ||
        die "this is '$id', not Arch Linux or a distribution built on it: the packages are for Arch Linux (packaging/README.md in victi-session has what VictiDE needs elsewhere)"
    local m
    m=$(uname -m)
    [[ $m == x86_64 ]] || die "this machine is $m: VictiDE's packages are built for x86_64 only"
    command -v pacman >/dev/null 2>&1 || die "no pacman here: the packages are for Arch Linux"
}

check_not_root() {
    [[ $(id -u) != 0 ]] ||
        die "run it as yourself, not as root (it asks sudo for the one pacman step and says so first)"
}

# Free MiB on the filesystem of PATH (df's last line: FS BLOCKS USED AVAILABLE ...).
free_mib() { # free_mib PATH
    local out fields avail
    out=$(df -Pk -- "$1") || return 1
    read -r -a fields <<<"${out##*$'\n'}"
    avail=${fields[3]:-}
    [[ $avail =~ ^[0-9]+$ ]] || return 1
    say $((avail / 1024))
}

need_space() { # need_space PATH MIB WHAT
    local free
    free=$(free_mib "$1") || die "cannot tell the free space of $1"
    ((free >= $2)) || die "$3 needs about $2 MiB free on $1, it has $free MiB"
}

# Is the package NAME installed? Prints its version. (pacman -Q also answers for a package
# that only provides NAME, under that package's own name: victi for victide, limen-git for
# limen; those are not NAME.)
installed_version() { # installed_version NAME
    local out
    out=$(pacman -Q -- "$1" 2>/dev/null) || return 1
    [[ ${out%% *} == "$1" ]] || return 1
    say "${out#* }"
}

# ---- uninstall ----

if [[ $action == uninstall ]]; then
    check_not_root
    check_arch_system
    ((dry_run)) || need_tools sudo
    remove=()
    for p in "${packages[@]}" "$old_meta:any"; do
        n=${p%%:*}
        if v=$(installed_version "$n"); then
            remove+=("$n")
            say "  $n $v"
        fi
    done
    if ((${#remove[@]} == 0)); then
        say "No package of VictiDE is installed (${packages[*]%%:*}): nothing to remove."
        exit 0
    fi
    # The login screen in use: removing it would leave greetd with no greeter at the next boot.
    if [[ " ${remove[*]} " == *" victi-greeter "* ]] && command -v systemctl >/dev/null 2>&1 &&
        systemctl is-enabled --quiet greetd.service 2>/dev/null &&
        [[ -r /etc/greetd/config.toml && $(</etc/greetd/config.toml) == *victi-greeter* ]]; then
        die "greetd is enabled and runs victi-greeter (/etc/greetd/config.toml): switch back to your display manager first (systemctl disable greetd; systemctl enable --force YOUR-DISPLAY-MANAGER), then remove VictiDE"
    fi
    for p in "${packages[@]}"; do
        for suffix in git bin; do
            if v=$(installed_version "${p%%:*}-$suffix"); then
                note "${p%%:*}-$suffix $v is installed (the AUR recipe victi-$suffix): not removed by this; pacman -R it yourself"
            fi
        done
    done
    cmd=(pacman -R)
    ((yes)) && cmd+=(--noconfirm)
    cmd+=(-- "${remove[@]}")
    say "Removes exactly these packages; your settings in ~/.config/victi and what pacman installed"
    say "for them stay (pacman -Qdt lists packages nothing needs any more)."
    [[ ${XDG_CURRENT_DESKTOP:-} == *victi* ]] && note "a VictiDE session is running here: log out of it first, or it loses its files under it"
    if ((dry_run)); then
        say "Would run, as root through sudo:"
        say "  sudo ${cmd[*]}"
        say "(dry run: nothing was removed)"
        exit 0
    fi
    say "Now, as root through sudo:"
    say "  sudo ${cmd[*]}"
    sudo "${cmd[@]}" || die "pacman removed nothing (or stopped: see its message above)"
    say "VictiDE is removed. Log out of any VictiDE session that is still running."
    exit 0
fi

# ---- install, or download ----

check_not_root
if ((download_only)); then
    need_tools curl sha256sum mktemp df cp mkdir rm
else
    check_arch_system
    need_tools sha256sum mktemp df cp rm
    [[ -n $dir ]] || need_tools curl
    ((dry_run)) || need_tools sudo
fi
if [[ -z $dir || $download_only == 1 ]] && [[ $version == *-* ]]; then
    die "$version is a development version, which has no release to download: --version X.Y.Z for a release, or --dir with packages you built"
fi
((no_verify)) || need_release_key
((no_verify)) || need_tools gpgv base64 mkdir

make_work
need_space "$work" "$need_download_mib" "the download"

if [[ -n $dir && $download_only == 0 ]]; then
    # From files already downloaded: copies into our own directory, then checked there, so
    # what pacman installs is what was checked. The packages' own .sig files are not copied:
    # pacman would check them against its keyring (manual, chapter 3).
    [[ -d $dir ]] || die "no directory $dir"
    say "VictiDE $version from $dir"
    [[ -f $dir/SHA256SUMS && ! -L $dir/SHA256SUMS ]] || die "no SHA256SUMS in $dir"
    cp -- "$dir/SHA256SUMS" "$work/SHA256SUMS"
    if ((no_verify)); then
        warn_unverified
    else
        [[ -f $dir/SHA256SUMS.sig && ! -L $dir/SHA256SUMS.sig ]] && cp -- "$dir/SHA256SUMS.sig" "$work/SHA256SUMS.sig"
        check_sums_signature "$work" "$dir"
    fi
    read_sums "$work"
    check_no_extra "$dir"
    for p in "${packages[@]}"; do
        f=${file_of[$p]}
        [[ -f $dir/$f ]] || die "missing: $dir/$f (listed in SHA256SUMS)"
        cp -- "$dir/$f" "$work/$f"
    done
else
    base=$releases/$tag
    fetch() { # fetch FILE MAXBYTES [WHY]: WHY, what is said when it cannot be downloaded
        local progress=(--silent --show-error)
        [[ $1 == *.pkg.tar.zst && -t 2 ]] && progress=(--progress-bar)
        say "  $base/$1"
        curl --proto =https --proto-redir =https --tlsv1.2 --fail --location "${progress[@]}" \
            --retry 2 --connect-timeout 30 --max-filesize "$2" --output "$work/$1" "$base/$1" ||
            die "could not download $base/$1 (${3:-is there a release $tag? the network?}): nothing was installed"
    }
    say "VictiDE $version from $base/"
    fetch SHA256SUMS "$max_sums_bytes"
    fetch SHA256SUMS.sig "$max_sig_bytes" "every release has it; without it nothing shows the files are VictiDE's"
    check_sums_signature "$work" "$base"
    read_sums "$work"
    for p in "${packages[@]}"; do fetch "${file_of[$p]}" "$max_package_bytes"; done
fi
((no_verify)) || say "SHA256SUMS is signed by VictiDE's release key $release_key_fingerprint."
check_sums "$work"
say "All ${#packages[@]} packages match SHA256SUMS (package release $pkgrel)."

if ((download_only)); then
    dest=${dir:-victi-$version}
    if ((dry_run)); then
        say "Would save SHA256SUMS, SHA256SUMS.sig and the packages in $dest"
        say "(dry run: nothing was saved)"
        exit 0
    fi
    mkdir -p -- "$dest"
    files=(SHA256SUMS SHA256SUMS.sig)
    for p in "${packages[@]}"; do files+=("${file_of[$p]}"); done
    for f in "${files[@]}"; do
        [[ ! -e $dest/$f && ! -L $dest/$f ]] || die "$dest/$f exists already: nothing was saved (choose another --dir)"
    done
    for f in "${files[@]}"; do cp -- "$work/$f" "$dest/$f"; done
    say "Saved in $dest. To install from there later (no download):"
    say "  bash install-victi.sh --version $version --dir $dest"
    exit 0
fi

need_space /usr "$need_install_mib" "installing VictiDE"

# ---- what will happen ----

install=()
upgrade=0
for p in "${packages[@]}"; do
    n=${p%%:*}
    f=${file_of[$p]}
    if v=$(installed_version "$n"); then
        if [[ $v == "$pkgver-$pkgrel" ]]; then say "  $n $v (installed again)"; else say "  $n $v -> $pkgver-$pkgrel"; fi
        upgrade=1
    elif [[ $n == victi-greeter ]] && ((no_greeter)); then
        say "  $n: left out (--no-greeter)"
        continue
    else
        say "  $n $pkgver-$pkgrel (new)"
    fi
    install+=("./$f")
done
if ((no_greeter)) && installed_version victi-greeter >/dev/null; then
    note "victi-greeter is installed, so it is upgraded with the rest (every part at the same version)"
fi

# What pacman will ask about: packages of the same names from elsewhere.
asks=()
if v=$(installed_version "$old_meta"); then
    say "  $old_meta $v: VictiDE up to 0.2.4; replaced by victi"
    asks+=("'victi and $old_meta are in conflict. Remove $old_meta? [y/N]': answer y (nothing else is removed)")
    upgrade=1
fi
for p in "${packages[@]}"; do
    for suffix in git bin; do
        if v=$(installed_version "${p%%:*}-$suffix"); then
            say "  ${p%%:*}-$suffix $v: from the AUR recipe victi-$suffix; replaced by ${p%%:*}"
            asks+=("'${p%%:*} and ${p%%:*}-$suffix are in conflict. Remove ${p%%:*}-$suffix? [y/N]': answer y to switch the whole set")
            upgrade=1
        fi
    done
done
if ((${#asks[@]} > 0)); then
    # pacman --noconfirm takes the default answer to every question, and a conflict's is No.
    ((yes == 0)) || die "--yes cannot answer pacman's question to remove the packages above (its default is no): run it without --yes"
    say "pacman will ask:"
    for a in "${asks[@]}"; do say "  $a"; done
fi

cmd=(pacman -U)
((yes)) && cmd+=(--noconfirm)
cmd+=(-- "${install[@]}")

say "Arch Linux is rolling: the packages are built against the libraries of the release's day."
say "Bring the system up to date first (sudo pacman -Syu) if it is not."
[[ ${XDG_CURRENT_DESKTOP:-} == *victi* ]] &&
    note "a VictiDE session is running here: better log out and install from a text console; in any case log out and in afterwards"

if ((dry_run)); then
    say "Would run, as root through sudo, in $work:"
    say "  sudo ${cmd[*]}"
    say "(dry run: nothing was installed)"
    exit 0
fi

say "Now, as root through sudo (one transaction; pacman asks before it changes anything):"
say "  sudo ${cmd[*]}"
(cd -- "$work" && sudo "${cmd[@]}") || die "pacman did not install VictiDE (see its message above); run this again when that is solved"

# ---- what is left to do (manual, chapter 3; packaging/release.md; victi-greeter.install) ----

say ""
say "VictiDE $version is installed. Next:"
if ((upgrade)); then
    say "  - Log out of every VictiDE session that runs and log in again: a running session"
    say "    keeps the programs of before, and the parts must all be of one version."
    say "  - Then: victi-session --version --all names the version of every part, installed and"
    say "    running; victi-config check checks your settings files in ~/.config/victi/."
fi
say "  - To start it: choose \"VictiDE\" in your display manager, or log in on a text console"
say "    and run: exec victi-session"
if [[ " ${install[*]} " == *"/victi-greeter-"* ]]; then
    say "  - The login screen, victi-greeter, is installed but not enabled; nothing was configured."
    say "    Its steps (greetd) are in /usr/share/doc/victi-greeter/README.md: read it first."
fi
say "  - Optional programs (network, battery, brightness; the Vitreus look's):"
say "    pacman -Qi victi victi-session (Optional Deps)."
say "  - The manual: /usr/share/doc/victi-session/manual/index.md"
say "  - To remove VictiDE: bash install-victi.sh --uninstall"
