#!/usr/bin/env bash
# Tests of install-victi.sh and release-assets.sh, without root, network or a real pacman.
#
#   bash packaging/arch/test-install-victi.sh      (also part of `just check`)
#
# The installer runs with a PATH of its own: the tools it says it needs (linked from this
# system) and stand-ins for pacman, sudo, curl, uname and id that record what they are asked
# and serve a fake release from a local directory. Its packages are a few bytes each, so
# nothing could be installed even if a real pacman were reached. The cases that need an
# Arch-family /etc/os-release are skipped elsewhere, and said so.
#
# Signatures: the test makes throw-away OpenPGP keys of its own with gpg, in temporary
# GNUPGHOMEs under its temporary directory (never a keyring of yours), and puts them into
# copies of the two scripts in a tree of its own (TREE/packaging/keys/), the way the real
# key sits in the repository. No option of the scripts takes a test key. Without gpg and
# gpgv the cases that need a signature are skipped, and said so. Where pacman, bsdtar and
# zstd are installed, pacman itself (--print, in a database, root and keyring of the test's
# own) checks the packages' signatures as release-assets.sh makes them. shellcheck runs on
# both scripts where it is installed.

# The stand-ins' bodies are single-quoted on purpose.
# shellcheck disable=SC2016

set -uo pipefail
export LC_ALL=C

here=$(cd "$(dirname "$0")" && pwd)
top=$(cd "$here/../.." && pwd)
src_inst=$here/install-victi.sh
src_asm=$here/release-assets.sh

tmpdir=${TMPDIR:-/tmp}
T=$(mktemp -d "${tmpdir%/}/victi-install-test.XXXXXXXX")
# The GNUPGHOMEs: under /tmp, since gpg-agent's socket lives in them and a socket's path
# must be short (a long TMPDIR, as on macOS, is too long for it).
G=$(mktemp -d /tmp/victi-gpg.XXXXXXXX)
homes=()
cleanup() {
    local h
    for h in "${homes[@]}"; do gpgconf --homedir "$h" --kill gpg-agent >/dev/null 2>&1; done
    rm -rf -- "$T" "$G"
}
trap cleanup EXIT

passed=0
failed=0
skipped=0
ok() { passed=$((passed + 1)); echo "ok   $*"; }
bad() { failed=$((failed + 1)); echo "FAIL $*"; }
skip() { skipped=$((skipped + 1)); echo "skip $*"; }
# refused NAME COMMAND...: the command must fail.
refused() {
    local name=$1
    shift
    if "$@" >/dev/null 2>&1; then bad "$name"; else ok "$name"; fi
}

# ---- the installer's world ----

mkdir -p "$T/bin" "$T/stubs" "$T/nopacman" "$T/tmp" "$T/home" "$T/work" "$T/nogpgv"
for t in bash env sha256sum mktemp df cp rm mkdir cat base64; do
    p=$(command -v "$t") || { echo "needs $t" >&2; exit 1; }
    ln -s "$p" "$T/bin/$t"
    ln -s "$p" "$T/nogpgv/$t"
done
have_gpg=0
if command -v gpg >/dev/null 2>&1 && command -v gpgv >/dev/null 2>&1; then
    have_gpg=1
    ln -s "$(command -v gpgv)" "$T/bin/gpgv"
fi

stub() { # stub NAME BODY: a stand-in in $T/stubs (and $T/nopacman, but for pacman)
    printf '#!/usr/bin/env bash\n%s\n' "$2" >"$T/stubs/$1"
    chmod 755 "$T/stubs/$1"
    [[ $1 == pacman ]] || cp "$T/stubs/$1" "$T/nopacman/$1"
}
stub uname 'case $1 in -s) echo "${STUB_OS:-Linux}" ;; -m) echo "${STUB_ARCH:-x86_64}" ;; *) exit 1 ;; esac'
stub id '[[ $1 == -u ]] && echo "${STUB_UID:-1000}"'
stub sudo 'echo "sudo $*" >>"$STUB_LOG"; exec "$@"'
# pacman: -Q from $STUB_INSTALLED (NAME VERSION [PROVIDES...] lines; like pacman, a name only
# provided is answered with the package that provides it); -U and -R recorded, nothing done.
stub pacman '
case $1 in
    -Q)
        [[ -f ${STUB_INSTALLED:-} ]] || exit 1
        want=${*: -1}
        while read -r n v p; do [[ $n == "$want" ]] && { echo "$n $v"; exit 0; }; done <"$STUB_INSTALLED"
        while read -r n v p; do [[ " $p " == *" $want "* ]] && { echo "$n $v"; exit 0; }; done <"$STUB_INSTALLED"
        exit 1 ;;
    -U | -R)
        echo "pacman $*" >>"$STUB_LOG"
        # What pacman would find beside the packages (it reads FILE.sig when it is there).
        if [[ $1 == -U ]]; then for f in *; do echo "pacman sees $f" >>"$STUB_LOG"; done; fi
        exit "${STUB_PACMAN_EXIT:-0}" ;;
    *) echo "pacman stand-in: unexpected $*" >>"$STUB_LOG"; exit 3 ;;
esac'
# curl: only https, only to a file; serves $STUB_RELEASE/FILE for .../download/vVERSION/FILE.
stub curl '
out= url= https=0
while (($# > 0)); do
    case $1 in
        --output) out=$2; shift 2 ;;
        --proto) [[ $2 == =https ]] && https=1; shift 2 ;;
        --proto-redir | --tlsv1.2 | --retry | --connect-timeout | --max-filesize)
            [[ $1 == --tlsv1.2 ]] && shift || shift 2 ;;
        -*) shift ;;
        *) url=$1; shift ;;
    esac
done
echo "curl $url" >>"$STUB_LOG"
((https)) && [[ $url == https://* && -n $out ]] || { echo "curl stand-in: not https or no --output" >&2; exit 2; }
f=${url##*/}
[[ -f $STUB_RELEASE/$f ]] || exit 22
cp -- "$STUB_RELEASE/$f" "$out"'

# Arch Linux or a distribution built on it, as the installer asks.
arch_like=0
while IFS= read -r l; do
    [[ $l =~ ^(ID|ID_LIKE)=\"?([^\"]*) ]] && [[ " ${BASH_REMATCH[2]} " == *" arch "* ]] && arch_like=1
done < <(cat /etc/os-release 2>/dev/null)
[[ $(uname -s) == Linux ]] || arch_like=0

# run [VAR=VALUE...] -- ARGS...: the installer $inst in its world; output in $T/out, code in
# $code. RUN_BIN names another directory of tools (one without gpgv).
inst=$src_inst
code=0
run() {
    local vars=()
    while [[ $1 != -- ]]; do vars+=("$1"); shift; done
    shift
    : >"$T/log"
    (cd "$T/work" && env -i HOME="$T/home" PATH="$T/stubs:${RUN_BIN:-$T/bin}" TMPDIR="$T/tmp" STUB_LOG="$T/log" \
        STUB_RELEASE="${STUB_RELEASE:-$T/release}" STUB_INSTALLED="$T/installed" "${vars[@]}" \
        "$T/bin/bash" "$inst" "$@") >"$T/out" 2>&1
    code=$?
}
has() { grep -qF -- "$1" "$T/out"; }
logged() { grep -qF -- "$1" "$T/log"; }
count() { (shopt -s nullglob dotglob; a=("$1"/*); echo "${#a[@]}"); }  # files in a directory
show() { sed 's/^/       | /' "$T/out"; }
expect() { # expect CODE TEXT NAME: exit code and a line of output
    if [[ $code == "$1" ]] && has "$2"; then ok "$3"; else bad "$3 (exit $code, wanted $1 and '$2')"; show; fi
}
nothing_installed() { # nothing reached sudo or pacman -U/-R
    if logged sudo || logged "pacman -U" || logged "pacman -R"; then bad "$1: something was run"; sed 's/^/       | /' "$T/log"; else ok "$1: nothing run"; fi
}

# ---- throw-away keys, and trees of our own that hold one ----

# newkey NAME UID [FAKED-TIME]: a new GNUPGHOME $T/NAME with one ed25519 signing key, no
# passphrase, valid a year from FAKED-TIME (gpg's --faked-system-time) or from now.
newkey() {
    mkdir -m 700 "$G/$1"
    homes+=("$G/$1")
    gpg --homedir "$G/$1" --batch --passphrase '' ${3:+--faked-system-time "$3"} \
        --quick-gen-key "$2" ed25519 sign 1y >/dev/null 2>&1
}
fpr_of() { gpg --homedir "$G/$1" --batch --with-colons --list-keys 2>/dev/null | awk -F: '/^fpr:/ { print $10; exit }'; }
sign_with() { # sign_with NAME FILE [FAKED-TIME]: FILE.sig, as release-assets.sh makes it
    gpg --homedir "$G/$1" --batch --yes ${3:+--faked-system-time "$3"} --detach-sign --no-armor \
        --output "$2.sig" -- "$2" >/dev/null 2>&1
}
# make_tree DIR VERSION [NAME]: the two scripts (the installer stamped VERSION) in
# DIR/packaging/arch, and the public key of $T/NAME in DIR/packaging/keys.
make_tree() {
    mkdir -p "$1/packaging/arch"
    sed "s/^release_version=.*/release_version=$2/" "$src_inst" >"$1/packaging/arch/install-victi.sh"
    cp "$src_asm" "$1/packaging/arch/release-assets.sh"
    if [[ -n ${3:-} ]]; then
        mkdir -p "$1/packaging/keys"
        gpg --homedir "$G/$3" --batch --armor --export >"$1/packaging/keys/victide-release.asc"
        fpr_of "$3" >"$1/packaging/keys/victide-release.fpr"
    fi
}
# The installer without its release key's two lines, to compare copies.
keyless() { sed -e '/^release_key_fingerprint=/d' -e "/^release_key='\$/,/^'\$/d" "$1"; }

if ((have_gpg)); then
    newkey key-a 'VictiDE test key A'
    newkey key-b 'VictiDE test key B'
    newkey key-c 'VictiDE test key C, expired' 20200101T000000
    FA=$(fpr_of key-a)
    FB=$(fpr_of key-b)
    FC=$(fpr_of key-c)
    [[ $FA =~ ^[0-9A-F]{40}$ && $FB =~ ^[0-9A-F]{40}$ && $FC =~ ^[0-9A-F]{40}$ ]] ||
        { echo "gpg made no test keys" >&2; exit 1; }
    # A home with both secret keys, to sign with the wrong one.
    mkdir -m 700 "$G/key-ab"
    homes+=("$G/key-ab")
    for k in key-a key-b; do
        gpg --homedir "$G/$k" --batch --export-secret-keys | gpg --homedir "$G/key-ab" --batch --import >/dev/null 2>&1
    done
fi

# ---- a fake release ----

V=9.8.7
mapfile -t list < <("$T/bin/bash" "$src_inst" --version "$V" --list-packages)
make_packages() { # make_packages DIR PKGVER REL: every package, a few bytes each
    local d=$1 line n a
    mkdir -p "$d"
    for line in "${list[@]}"; do
        read -r n _ a <<<"$line"
        printf 'not a package: %s %s\n' "$n" "$2-$3" >"$d/$n-$2-$3-$a.pkg.tar.zst"
    done
}
make_packages "$T/pkgs" "$V" 1
cmd_files=""
for line in "${list[@]}"; do
    read -r n _ a <<<"$line"
    cmd_files+=" ./$n-$V-1-$a.pkg.tar.zst"
done
want_u="sudo pacman -U --$cmd_files"

# The release: made by release-assets.sh from a tree with key A, signed with key A; without
# gpg, an unsigned set from a tree with no key.
make_tree "$T/tree-$V" "$V" "$( ((have_gpg)) && echo key-a)"
if ((have_gpg)); then
    GNUPGHOME=$G/key-a bash "$T/tree-$V/packaging/arch/release-assets.sh" "$T/pkgs" "$T/release" >"$T/asm.out" 2>&1
else
    bash "$T/tree-$V/packaging/arch/release-assets.sh" --unsigned "$T/pkgs" "$T/release" >"$T/asm.out" 2>&1
fi || { echo "release-assets.sh failed on the fake release:" >&2; cat "$T/asm.out" >&2; exit 1; }
inst=$T/release/install-victi.sh
nv=()
((have_gpg)) || nv=(--no-verify-signature)
fresh() { rm -rf "$T/rel2"; cp -R "$T/release" "$T/rel2"; }
resign() { ((have_gpg)) && sign_with key-a "$T/rel2/SHA256SUMS"; }  # after a change of SHA256SUMS

# ---- one list of packages: the installer's, the recipe's, victi-bin's ----

names=$(for line in "${list[@]}"; do read -r n _ a <<<"$line"; printf '%s:%s ' "$n" "$a"; done)
pkgname=$(sed -n '/^pkgname=(/,/)/p' "$top/packaging/aur/victi/PKGBUILD" | tr -d '()\n' | sed 's/pkgname=//' | tr -s ' ' | sed 's/^ //;s/ $//')
binpkgs=$(sed -n '/^_pkgs=(/,/)/p' "$top/packaging/aur/victi-bin/PKGBUILD" | tr -d '()\n' | sed 's/_pkgs=//' | tr -s ' ' | sed 's/^ //;s/ $//')
if [[ "$(printf '%s' "$names" | sed 's/:[a-z0-9_]*//g;s/ $//')" == "$pkgname" ]]; then ok "the installer's packages are the recipe's pkgname, in order"; else bad "installer: $names; recipe: $pkgname"; fi
if [[ "${names% }" == "$binpkgs" ]]; then ok "the installer's packages and architectures are victi-bin's _pkgs"; else bad "installer: $names; victi-bin: $binpkgs"; fi
if [[ ${list[0]} == "limen $V x86_64" ]]; then ok "--list-packages: NAME PKGVER ARCH"; else bad "--list-packages said ${list[0]}"; fi
if grep -qx 'release_key_fingerprint=' "$src_inst" && [[ $(sed -n "/^release_key='\$/,/^'\$/p" "$src_inst" | grep -c .) == 2 ]]; then
    ok "the repository's installer carries no release key"
else bad "the repository's installer carries a release key"; fi

# ---- options ----

run -- --version 0.3 --dry-run
expect 2 "not a version of VictiDE" "a malformed --version is refused"
run -- --frobnicate
expect 2 "unknown argument" "an unknown option is refused"
run -- --uninstall --version "$V"
expect 2 "--uninstall takes only" "--uninstall with --version is refused"
run -- --help
expect 0 "--download-only" "--help"
run -- --version "$V" --no-verify-signature --dry-run
expect 2 "never for a download" "--no-verify-signature for a download is refused"
run -- --version "$V" --download-only --dir "$T/dl0" --no-verify-signature
expect 2 "never for a download" "--no-verify-signature with --download-only is refused"
run -- --uninstall --no-verify-signature
expect 2 "--uninstall takes only" "--uninstall with --no-verify-signature is refused"

# ---- --verify (needs nothing of the system) ----

run -- "${nv[@]}" --verify "$T/release"
expect 0 "all 11 packages match SHA256SUMS" "--verify: a good release"
fresh; printf 'x' >>"$T/rel2/metator-$V-1-x86_64.pkg.tar.zst"
run -- "${nv[@]}" --verify "$T/rel2"
expect 1 "metator-$V-1-x86_64.pkg.tar.zst: its sha256 is" "--verify: a changed package"
run -- --verify "$T/release" --no-verify-signature
if [[ $code == 0 ]] && has "signatures NOT checked" && has "******" && has "is NOT checked"; then ok "--verify --no-verify-signature says loudly that nothing was checked"; else bad "--verify --no-verify-signature"; show; fi
inst=$src_inst
run -- --version "$V" --verify "$T/release"
expect 1 "carries no release key" "the repository's installer (no key) checks nothing without --no-verify-signature"
inst=$T/release/install-victi.sh

# ---- signatures ----

if ((have_gpg)); then
    if has_line=$(grep -x "release_key_fingerprint=$FA" "$inst") && [[ -n $has_line ]] && [[ "$(keyless "$inst")" == "$(sed "s/^release_version=.*/release_version=$V/" "$src_inst" | keyless /dev/stdin)" ]]; then
        ok "the attached installer is the repository's, with the release key's fingerprint and key written in"
    else bad "the attached installer differs from the repository's in more than the key"; fi
    run -- --help
    expect 0 "$FA" "--help names the fingerprint of the key it carries"
    run -- --verify "$T/release"
    expect 0 "13 signatures by the release key $FA are good" "--verify: SHA256SUMS, the installer and the 11 packages are signed by the release key"
    if gpg --homedir "$G/key-a" --batch --verify "$T/release/SHA256SUMS.sig" "$T/release/SHA256SUMS" >/dev/null 2>&1 &&
        (cd "$T/release" && sha256sum -c SHA256SUMS >/dev/null 2>&1); then
        ok "the manual's commands: gpg --verify SHA256SUMS.sig SHA256SUMS, sha256sum -c SHA256SUMS"
    else bad "gpg --verify / sha256sum -c of the release"; fi
    sigs_binary=1
    for f in "$T/release"/*.sig; do grep -qa -- '-----BEGIN' "$f" && sigs_binary=0; done
    if ((sigs_binary)) && [[ $(count "$T/release") == 27 ]]; then ok "binary signatures (pacman's form): 13, for SHA256SUMS, the installer and every package; 27 files with the key"; else bad "signatures: $(cd "$T/release" && echo *)"; fi

    # Refused: no signature, a changed SHA256SUMS, another key, an expired key, no gpgv, no signature at all.
    fresh; rm "$T/rel2/SHA256SUMS.sig"
    run -- --verify "$T/rel2"
    expect 1 "no SHA256SUMS.sig in $T/rel2: SHA256SUMS is not signed" "--verify: an unsigned SHA256SUMS is refused"
    fresh; sed -i.orig '1s/^./0/' "$T/rel2/SHA256SUMS"; rm "$T/rel2/SHA256SUMS.orig"
    if [[ $(sed -n 1p "$T/rel2/SHA256SUMS") == "$(sed -n 1p "$T/release/SHA256SUMS")" ]]; then sed -i.orig '1s/^./1/' "$T/rel2/SHA256SUMS"; rm "$T/rel2/SHA256SUMS.orig"; fi
    run -- --verify "$T/rel2"
    expect 1 "BAD signature of SHA256SUMS" "--verify: a changed SHA256SUMS is refused (bad signature)"
    fresh; sign_with key-b "$T/rel2/SHA256SUMS"
    run -- --verify "$T/rel2"
    expect 1 "is signed by another key ($FB), not by VictiDE's release key $FA" "--verify: SHA256SUMS signed by another key is refused"
    fresh; printf 'not a signature\n' >"$T/rel2/SHA256SUMS.sig"
    run -- --verify "$T/rel2"
    expect 1 "SHA256SUMS.sig is no OpenPGP signature" "--verify: a SHA256SUMS.sig that is no signature is refused"
    fresh; cp "$T/release/limen-$V-1-x86_64.pkg.tar.zst.sig" "$T/rel2/metator-$V-1-x86_64.pkg.tar.zst.sig"
    run -- --verify "$T/rel2"
    expect 1 "BAD signature of metator-$V-1-x86_64.pkg.tar.zst" "--verify: a package signature that is not the package's is refused"
    RUN_BIN=$T/nogpgv run -- --verify "$T/release"
    expect 1 "needs gpgv, which is not installed (sudo pacman -S --needed gnupg)" "no gpgv: refused, and said what to install"
    # An installer carrying key C, which expired at the end of 2020, and a set it signed in 2020.
    b64=$(gpg --homedir "$G/key-c" --batch --export | base64 | tr -d '\n' | fold -w 76)
    RELEASE_KEY_BASE64=$b64 awk -v fpr="$FC" '
        /^release_key_fingerprint=/ { print "release_key_fingerprint=" fpr; next }
        /^release_key='\''$/ { print; print ENVIRON["RELEASE_KEY_BASE64"]; inside = 1; next }
        inside && /^'\''$/ { inside = 0; print; next }
        inside { next }
        { print }' "$T/release/install-victi.sh" >"$T/inst-expired.sh"
    fresh; rm "$T/rel2"/*.sig; sign_with key-c "$T/rel2/SHA256SUMS" 20200601T000000
    inst=$T/inst-expired.sh
    run -- --verify "$T/rel2"
    expect 1 "signed by VictiDE's release key $FC, whose copy in this installer expired on 2020-12-31" "--verify: a signature by an expired key is refused"
    inst=$T/release/install-victi.sh
else
    skip "signature cases (good, unsigned, changed, another key, expired key, no gpgv): they need gpg and gpgv"
fi

# ---- install, on an Arch-family system ----

if ((arch_like && have_gpg)); then
    run -- --version "$V" --dir "$T/release" --dry-run
    expect 0 "$want_u" "--dir --dry-run: the one pacman command, every package"
    nothing_installed "--dir --dry-run"
    if has "(new)" && has "Would run, as root through sudo" && has "SHA256SUMS is signed by VictiDE's release key $FA."; then ok "--dry-run says what it would do, and whose signature it checked"; else bad "--dry-run plan"; show; fi

    run -- --version "$V" --dry-run
    expect 0 "$want_u" "download --dry-run: the same command"
    if [[ $(sed -n 1p "$T/log") == "curl https://github.com/VictiDE/victi-session/releases/download/v$V/SHA256SUMS" ]] &&
        [[ $(sed -n 2p "$T/log") == "curl https://github.com/VictiDE/victi-session/releases/download/v$V/SHA256SUMS.sig" ]] &&
        [[ $(grep -c '^curl https://github.com/VictiDE/victi-session/releases/download/v9.8.7/' "$T/log") == 13 ]]; then
        ok "download: SHA256SUMS and its signature first, then the 11 packages, from the release's https address"
    else bad "download addresses"; sed 's/^/       | /' "$T/log"; fi
    nothing_installed "download --dry-run"

    run -- --version "$V" --dir "$T/release" --yes
    expect 0 "VictiDE $V is installed" "--yes: installed"
    if logged "sudo pacman -U --noconfirm --$cmd_files" && logged "pacman -U --noconfirm --$cmd_files"; then ok "--yes: sudo pacman -U --noconfirm, once"; else bad "--yes command"; sed 's/^/       | /' "$T/log"; fi
    if [[ $(grep -c '^sudo' "$T/log") == 1 ]]; then ok "sudo is asked once"; else bad "sudo asked $(grep -c '^sudo' "$T/log") times"; fi
    if has "exec victi-session" && has "/usr/share/doc/victi-greeter/README.md" && ! has "Log out of every"; then ok "next steps after a first install"; else bad "next steps"; show; fi

    run -- --version "$V" --dir "$T/release"
    if logged "sudo pacman -U --$cmd_files"; then ok "without --yes pacman asks its own questions (no --noconfirm)"; else bad "command without --yes"; sed 's/^/       | /' "$T/log"; fi

    run STUB_PACMAN_EXIT=1 -- --version "$V" --dir "$T/release"
    expect 1 "pacman did not install VictiDE" "pacman's refusal is reported"

    run -- --version "$V" --dir "$T/release" --no-greeter --dry-run
    if [[ $code == 0 ]] && has "victi-greeter: left out" && ! has "./victi-greeter-$V" && has "./victi-$V-1-any"; then ok "--no-greeter leaves the greeter out"; else bad "--no-greeter"; show; fi

    # Upgrades.
    printf 'limen 9.8.6-1\nvicti-greeter 9.8.6-1\nvicti 9.8.6-1 victide\nfirefox 1-1\n' >"$T/installed"
    run -- --version "$V" --dir "$T/release" --no-greeter --dry-run
    if [[ $code == 0 ]] && has "limen 9.8.6-1 -> $V-1" && has "./victi-greeter-$V-1-x86_64" && has "victi-greeter is installed, so it is upgraded"; then ok "an upgrade: installed versions shown; an installed greeter is upgraded too"; else bad "upgrade plan"; show; fi
    if ! has "victide" && ! has "pacman will ask"; then ok "victi, which provides victide, is not taken for victide"; else bad "victi taken for victide"; show; fi
    run -- --version "$V" --dir "$T/release" --yes
    if has "Log out of every VictiDE session" && has "victi-session --version --all"; then ok "next steps after an upgrade"; else bad "upgrade next steps"; show; fi

    printf 'victide 0.2.4-1\nlimen 0.2.4-1\nmetator 0.2.4-1\n' >"$T/installed"
    run -- --version "$V" --dir "$T/release" --dry-run
    expect 0 "Remove victide? [y/N]': answer y" "from 0.2.4: pacman's question about victide is announced"
    if has "$want_u"; then ok "from 0.2.4: the same one command"; else bad "from 0.2.4 command"; show; fi
    run -- --version "$V" --dir "$T/release" --yes
    expect 1 "--yes cannot answer pacman's question" "from 0.2.4 with --yes: refused before anything"
    nothing_installed "from 0.2.4 with --yes"
    printf 'limen-git 9.8.6.r1-1 limen\n' >"$T/installed"
    run -- --version "$V" --dir "$T/release" --dry-run
    if [[ $code == 0 ]] && has "limen $V-1 (new)" && has "limen-git 9.8.6.r1-1: from the AUR recipe victi-git"; then ok "victi-git's limen-git is not taken for limen, and pacman's question is announced"; else bad "limen-git"; show; fi
    run -- --version "$V" --dir "$T/release" --yes
    expect 1 "--yes cannot answer" "victi-git's packages with --yes: refused"
    rm -f "$T/installed"

    # Signatures, at install time.
    fresh; rm "$T/rel2/SHA256SUMS.sig"
    run -- --version "$V" --dir "$T/rel2" --dry-run
    expect 1 "no SHA256SUMS.sig in $T/rel2" "an unsigned set is refused"
    nothing_installed "an unsigned set"
    run STUB_RELEASE="$T/rel2" -- --version "$V" --dry-run
    expect 1 "could not download https://github.com/VictiDE/victi-session/releases/download/v$V/SHA256SUMS.sig (every release has it" "a release without SHA256SUMS.sig is refused"
    if ! logged "$V-1-x86_64.pkg.tar.zst"; then ok "no package is downloaded before the signature is checked"; else bad "packages downloaded before the signature"; sed 's/^/       | /' "$T/log"; fi
    run -- --version "$V" --dir "$T/rel2" --dry-run --no-verify-signature
    if [[ $code == 0 ]] && has "$want_u" && has "the signature of SHA256SUMS is NOT checked"; then ok "--dir --no-verify-signature installs an unsigned set, saying so loudly"; else bad "--dir --no-verify-signature"; show; fi
    fresh; printf '%064d  evil-%s-1-x86_64.pkg.tar.zst\n' 0 "$V" >>"$T/rel2/SHA256SUMS"
    run STUB_RELEASE="$T/rel2" -- --version "$V" --dry-run
    expect 1 "BAD signature of SHA256SUMS" "a changed SHA256SUMS is refused before it is read"
    nothing_installed "a changed SHA256SUMS"
    if ! logged "$V-1-x86_64.pkg.tar.zst"; then ok "nothing more is downloaded after a bad signature"; else bad "downloads after a bad signature"; fi
    fresh; sign_with key-b "$T/rel2/SHA256SUMS"
    run -- --version "$V" --dir "$T/rel2" --dry-run
    expect 1 "is signed by another key ($FB)" "a set signed by another key is refused"
    RUN_BIN=$T/nogpgv run -- --version "$V" --dir "$T/release" --dry-run
    expect 1 "needs gpgv" "no gpgv: refused before anything"
    inst=$src_inst
    run -- --version "$V" --dir "$T/release" --dry-run
    expect 1 "carries no release key" "the repository's installer refuses to install without --no-verify-signature"
    inst=$T/release/install-victi.sh
    run -- --version "$V" --dir "$T/release" --yes
    if logged "pacman sees limen-$V-1-x86_64.pkg.tar.zst" && ! logged ".pkg.tar.zst.sig"; then ok "the packages' .sig files are not handed to pacman"; else bad "package signatures handed to pacman"; sed 's/^/       | /' "$T/log"; fi

    # Corrupt, missing, extra (SHA256SUMS signed again after each change: what is tested is
    # what the installer makes of a signed list).
    fresh; printf 'x' >>"$T/rel2/scaena-$V-1-x86_64.pkg.tar.zst"
    run -- --version "$V" --dir "$T/rel2" --dry-run
    expect 1 "scaena-$V-1-x86_64.pkg.tar.zst: its sha256 is" "a corrupted package is refused"
    nothing_installed "a corrupted package"
    fresh; : >"$T/rel2/victi-shell-$V-1-x86_64.pkg.tar.zst"
    run STUB_RELEASE="$T/rel2" -- --version "$V" --dry-run
    expect 1 "victi-shell-$V-1-x86_64.pkg.tar.zst: its sha256 is" "a corrupted download is refused"
    fresh; rm "$T/rel2/victi-settings-$V-1-x86_64.pkg.tar.zst"
    run -- --version "$V" --dir "$T/rel2" --dry-run
    expect 1 "missing: $T/rel2/victi-settings-$V-1-x86_64.pkg.tar.zst" "a missing package is refused"
    run STUB_RELEASE="$T/rel2" -- --version "$V" --dry-run
    expect 1 "could not download" "a package missing from the release is refused"
    nothing_installed "a missing package"
    fresh; grep -v " victi-$V-1-any" "$T/release/SHA256SUMS" >"$T/rel2/SHA256SUMS"; resign
    run -- --version "$V" --dir "$T/rel2" --dry-run
    expect 1 "SHA256SUMS does not list victi $V (any)" "a package SHA256SUMS does not list is refused"
    fresh; rm "$T/rel2/SHA256SUMS"
    run -- --version "$V" --dir "$T/rel2" --dry-run
    expect 1 "no SHA256SUMS in" "no SHA256SUMS is refused"
    fresh; printf '%064d  evil-%s-1-x86_64.pkg.tar.zst\n' 0 "$V" >>"$T/rel2/SHA256SUMS"; resign
    run -- --version "$V" --dir "$T/rel2" --dry-run
    expect 1 "SHA256SUMS lists evil-$V-1-x86_64.pkg.tar.zst, which is not a package" "an extra file in SHA256SUMS is refused"
    fresh; printf '%064d  ../limen-%s-1-x86_64.pkg.tar.zst\n' 0 "$V" >>"$T/rel2/SHA256SUMS"; resign
    run -- --version "$V" --dir "$T/rel2" --dry-run
    expect 1 "SHA256SUMS, line 12: not" "a path in SHA256SUMS is refused"
    fresh; printf '%064d  limen-%s-2-x86_64.pkg.tar.zst\n' 0 "$V" >>"$T/rel2/SHA256SUMS"; resign
    run -- --version "$V" --dir "$T/rel2" --dry-run
    expect 1 "SHA256SUMS lists limen twice" "two builds of one package are refused"
    fresh; printf 'old\n' >"$T/rel2/limen-9.8.6-1-x86_64.pkg.tar.zst"; printf 'readme\n' >"$T/rel2/README.txt"
    run -- --version "$V" --dir "$T/rel2" --dry-run
    expect 1 "also holds limen-9.8.6-1-x86_64.pkg.tar.zst" "another version's package beside the release is refused"
    fresh; printf 'readme\n' >"$T/rel2/README.txt"; printf 'other\n' >"$T/rel2/firefox-1-1-x86_64.pkg.tar.zst"
    run -- --version "$V" --dir "$T/rel2" --dry-run
    expect 0 "$want_u" "files of no concern beside the release are ignored"
    run -- --version 9.8.8 --dir "$T/release" --dry-run
    expect 1 "is not a package of VictiDE 9.8.8" "packages of another version are refused"
    run -- --version 9.8.8-dev --dry-run
    expect 1 "is a development version" "a development version is not downloaded"

    # The system.
    run STUB_ARCH=aarch64 -- --version "$V" --dir "$T/release" --dry-run
    expect 1 "built for x86_64 only" "another architecture is refused"
    run STUB_UID=0 -- --version "$V" --dir "$T/release" --dry-run
    expect 1 "not as root" "root is refused"
    run STUB_OS=Darwin -- --version "$V" --dir "$T/release" --dry-run
    expect 1 "this is Darwin" "another system is refused"
    (cd "$T/work" && env -i HOME="$T/home" PATH="$T/nopacman:$T/bin" TMPDIR="$T/tmp" STUB_LOG="$T/log" \
        "$T/bin/bash" "$inst" --version "$V" --dir "$T/release" --dry-run) >"$T/out" 2>&1
    code=$?
    expect 1 "no pacman here" "no pacman is refused"

    # Download only, then install from there.
    run -- --version "$V" --download-only --dir "$T/dl"
    if [[ $code == 0 && -f $T/dl/SHA256SUMS && -f $T/dl/SHA256SUMS.sig && $(count "$T/dl") == 13 ]]; then ok "--download-only saves the release's 13 files (SHA256SUMS, its signature, the packages)"; else bad "--download-only"; show; fi
    nothing_installed "--download-only"
    run -- --version "$V" --dir "$T/dl" --dry-run
    expect 0 "$want_u" "then --dir installs from them, the signature checked again"
    run -- --version "$V" --download-only --dir "$T/dl"
    expect 1 "exists already" "--download-only never overwrites"

    # Uninstall.
    { for line in "${list[@]}"; do read -r n _ _ <<<"$line"; echo "$n 9.8.6-1"; done; echo "victide 0.2.4-1"; echo "firefox 1-1"; } >"$T/installed"
    want_r="sudo pacman -R --$(for line in "${list[@]}"; do read -r n _ _ <<<"$line"; printf ' %s' "$n"; done) victide"
    run -- --uninstall --dry-run
    expect 0 "$want_r" "--uninstall --dry-run: exactly VictiDE's packages"
    nothing_installed "--uninstall --dry-run"
    if has firefox; then bad "--uninstall names another package"; else ok "--uninstall leaves other packages alone"; fi
    printf 'limen 9.8.6-1\nvicti 9.8.6-1 victide\nmetator-git 1-1 metator\n' >"$T/installed"
    run -- --uninstall --yes
    if [[ $code == 0 ]] && logged "sudo pacman -R --noconfirm -- limen victi" && has "metator-git 1-1 is installed"; then ok "--uninstall --yes: those installed, once"; else bad "--uninstall --yes"; show; sed 's/^/       | /' "$T/log"; fi
    rm -f "$T/installed"
    run -- --uninstall --dry-run
    expect 0 "nothing to remove" "--uninstall with nothing installed"
elif ((arch_like)); then
    skip "install, download and uninstall cases: they need gpg and gpgv (a signed test release)"
else
    skip "install, download and uninstall cases: they need Linux with an Arch-family /etc/os-release"
fi

# Never a temporary directory left behind.
if [[ $(count "$T/tmp") == 0 ]]; then ok "no temporary directory left"; else bad "left in TMPDIR: $(cd "$T/tmp" && echo *)"; fi

# ---- release-assets.sh ----

# asm TREE [ARGS...]: the assembler of TREE; output in $T/out, code in $code.
asm() {
    local tree=$1
    shift
    bash "$tree/packaging/arch/release-assets.sh" "$@" >"$T/out" 2>&1
    code=$?
}
mkdir -p "$T/build"
make_packages "$T/build" "$V" 1
printf 'old\n' >"$T/build/limen-0.0.1-1-x86_64.pkg.tar.zst"
printf 'debug\n' >"$T/build/limen-debug-$V-1-x86_64.pkg.tar.zst"
printf 'log\n' >"$T/build/build.log"

make_tree "$T/nokey" "$V"
asm "$T/nokey" "$T/build" "$T/a1"
if [[ $code == 1 ]] && has "no release key in the tree" && [[ ! -e $T/a1 ]]; then ok "release-assets: no release key in the tree, no release (and nothing written)"; else bad "release-assets without a key"; show; fi
make_tree "$T/nokey-dev" 9.8.8-dev
asm "$T/nokey-dev" "$T/build" "$T/a1"
expect 1 "no release key in the tree" "release-assets: nor a development build without --unsigned"
asm "$T/nokey" --unsigned "$T/build" "$T/a2"
if [[ $code == 0 && $(count "$T/a2") == 13 && -x $T/a2/install-victi.sh ]] && has "NOTHING in $T/a2 is signed" &&
    [[ $(grep -c . "$T/a2/SHA256SUMS") == 11 ]] && (cd "$T/a2" && sha256sum -c SHA256SUMS >/dev/null) &&
    [[ "$(keyless "$T/a2/install-victi.sh")" == "$(keyless "$T/nokey/packaging/arch/install-victi.sh")" ]] &&
    grep -qx 'release_key_fingerprint=' "$T/a2/install-victi.sh"; then
    ok "release-assets --unsigned: the 11 packages, SHA256SUMS and the installer (no key), nothing else, said loudly"
else
    bad "release-assets --unsigned"; show; printf '       | %s\n' "$T/a2"/*
fi
inst=$T/a2/install-victi.sh
run -- --verify "$T/a2"
expect 1 "carries no release key" "an installer put together without a key checks nothing without --no-verify-signature"
inst=$T/release/install-victi.sh
refused "release-assets wants a new or empty directory" bash "$T/nokey/packaging/arch/release-assets.sh" --unsigned "$T/build" "$T/a2"
refused "release-assets refuses a version the installer is not stamped with" bash "$T/nokey/packaging/arch/release-assets.sh" --unsigned --version 0.0.1 "$T/build" "$T/a3"
asm "$T/nokey" --unsigned --key 0123 "$T/build" "$T/a3"
expect 1 "--key and --unsigned" "release-assets: --key with --unsigned is refused"

if ((have_gpg)); then
    asm_a() { GNUPGHOME=$G/${GH:-key-a} asm "$@"; }  # the assembler, signing from a home of ours
    make_tree "$T/ok" "$V" key-a
    GH=key-a asm_a "$T/ok" --unsigned "$T/build" "$T/a4"
    if [[ $code == 0 && $(count "$T/a4") == 14 && -f $T/a4/victide-release.asc ]] && grep -qx "release_key_fingerprint=$FA" "$T/a4/install-victi.sh" && ! ls "$T/a4"/*.sig >/dev/null 2>&1; then
        ok "release-assets --unsigned with a key in the tree: no signature, the installer carries the key"
    else bad "release-assets --unsigned with a key"; show; fi
    inst=$T/a4/install-victi.sh
    run -- --verify "$T/a4"
    expect 1 "no SHA256SUMS.sig in $T/a4" "the installer refuses a set made with --unsigned"
    inst=$T/release/install-victi.sh

    # The key in the tree, wrong in every way it can be.
    make_tree "$T/k1" "$V" key-a; fpr_of key-b >"$T/k1/packaging/keys/victide-release.fpr"
    GH=key-a asm_a "$T/k1" "$T/build" "$T/a5"
    expect 1 "but $T/k1/packaging/keys/victide-release.fpr says $FB: they must name the same key" "release-assets: a fingerprint that is not the key's is refused"
    make_tree "$T/k2" "$V" key-a; rm "$T/k2/packaging/keys/victide-release.fpr"
    GH=key-a asm_a "$T/k2" "$T/build" "$T/a5"
    expect 1 "both or neither" "release-assets: a key without its fingerprint file is refused"
    make_tree "$T/k3" "$V" key-a; gpg --homedir "$G/key-b" --batch --armor --export >>"$T/k3/packaging/keys/victide-release.asc"
    GH=key-a asm_a "$T/k3" "$T/build" "$T/a5"
    expect 1 "holds 2 keys, not the one release key" "release-assets: two keys in the key file are refused"
    make_tree "$T/k4" "$V" key-a; gpg --homedir "$G/key-a" --batch --pinentry-mode loopback --passphrase '' --armor --export-secret-keys >"$T/k4/packaging/keys/victide-release.asc" 2>/dev/null
    GH=key-a asm_a "$T/k4" "$T/build" "$T/a5"
    expect 1 "holds a PRIVATE key" "release-assets: a private key in the tree is refused"
    make_tree "$T/k5" "$V" key-c
    GH=key-c asm_a "$T/k5" "$T/build" "$T/a5"
    expect 1 "has expired" "release-assets: an expired release key is refused"
    make_tree "$T/k6" "$V" key-a; printf 'not a fingerprint\n' >"$T/k6/packaging/keys/victide-release.fpr"
    GH=key-a asm_a "$T/k6" "$T/build" "$T/a5"
    expect 1 "not a fingerprint" "release-assets: a malformed fingerprint file is refused"
    if [[ ! -e $T/a5 ]]; then ok "release-assets: nothing written for a wrong key"; else bad "release-assets wrote $T/a5"; fi

    # Signing: without the secret key, with another key.
    GH=key-b asm_a "$T/ok" "$T/build" "$T/a6"
    expect 1 "no secret key $FA in your keyring" "release-assets: no secret release key here, no release"
    GH=key-ab asm_a "$T/ok" --key "$FB" "$T/build" "$T/a6"
    if [[ $code == 1 ]] && has "is signed by another key ($FB)" && has "nothing was left in $T/a6" && [[ ! -e $T/a6 ]]; then
        ok "release-assets: signed with another key, refused by the installer's check, nothing left"
    else bad "release-assets with another key"; show; fi
    mkdir "$T/a7"
    GH=key-ab VICTI_RELEASE_SIGNING_KEY=$FB asm_a "$T/ok" "$T/build" "$T/a7"
    if [[ $code == 1 ]] && has "is signed by another key ($FB)" && [[ -d $T/a7 && $(count "$T/a7") == 0 ]]; then
        ok "release-assets: VICTI_RELEASE_SIGNING_KEY is used; a directory that was empty is emptied again"
    else bad "VICTI_RELEASE_SIGNING_KEY"; show; fi
    GH=key-ab asm_a "$T/ok" --key "$FA" "$T/build" "$T/a8"
    expect 0 "13 signatures by the release key $FA are good" "release-assets --key FINGERPRINT signs with that key"
    # The installer in the tree must keep its key empty.
    make_tree "$T/k7" "$V" key-a; cp "$T/release/install-victi.sh" "$T/k7/packaging/arch/install-victi.sh"
    GH=key-a asm_a "$T/k7" "$T/build" "$T/a9"
    expect 1 "has no empty release key" "release-assets: an installer that already carries a key is refused"
else
    skip "release-assets with a key (mismatches, private key, expired key, another key): they need gpg and gpgv"
fi
printf 'again\n' >"$T/build/limen-$V-2-x86_64.pkg.tar.zst"
refused "release-assets refuses two builds of one package" bash "$T/nokey/packaging/arch/release-assets.sh" --unsigned "$T/build" "$T/b3"
rm "$T/build/limen-$V-2-x86_64.pkg.tar.zst" "$T/build/victi-config-$V-1-x86_64.pkg.tar.zst"
refused "release-assets refuses a missing package" bash "$T/nokey/packaging/arch/release-assets.sh" --unsigned "$T/build" "$T/b4"

# ---- pacman checks the packages' signatures itself ----

# Tiny real packages, put together and signed by release-assets.sh, then given to pacman
# with --print (nothing installed; no root) in a database, root and keyring of our own that
# trusts key A, as `pacman-key --add` and `--lsign-key` would make it.
if ((have_gpg && arch_like)) && command -v pacman >/dev/null 2>&1 && command -v bsdtar >/dev/null 2>&1 && command -v zstd >/dev/null 2>&1; then
    mkdir -p "$T/real" "$T/pac/db/local" "$T/pac/root" "$T/pac/cache" "$T/pac/hooks"
    for line in "${list[@]}"; do
        read -r n _ a <<<"$line"
        mkdir -p "$T/real/$n"
        printf 'pkgname = %s\npkgbase = victi\npkgver = %s-1\npkgdesc = test\nurl = https://example.org\nbuilddate = 1700000000\npackager = Test\nsize = 0\narch = %s\nlicense = MIT\n' "$n" "$V" "$a" >"$T/real/$n/.PKGINFO"
        (cd "$T/real/$n" && bsdtar -cf - .PKGINFO | zstd -q -o "$T/real/$n-$V-1-$a.pkg.tar.zst")
    done
    GH=key-a asm_a "$T/ok" "$T/real" "$T/realrel"
    expect 0 "13 signatures by the release key $FA are good" "release-assets puts real packages together and signs them"
    pacgpg() { # pacgpg TRUSTED(0/1): pacman's keyring, of our own
        rm -rf "$G/pac"; mkdir -m 700 "$G/pac"; homes+=("$G/pac")
        if (($1)); then
            gpg --homedir "$G/key-a" --batch --export | gpg --homedir "$G/pac" --batch --import >/dev/null 2>&1
            echo "$FA:6:" | gpg --homedir "$G/pac" --batch --import-ownertrust >/dev/null 2>&1
        fi
        printf '[options]\nDBPath = %s\nRootDir = %s\nCacheDir = %s\nGPGDir = %s\nLogFile = %s\nHookDir = %s\nSigLevel = Required DatabaseOptional\nLocalFileSigLevel = Required\n' \
            "$T/pac/db" "$T/pac/root" "$T/pac/cache" "$G/pac" "$T/pac/log" "$T/pac/hooks" >"$T/pac/pacman.conf"
    }
    pac() { (cd "$T/realrel" && pacman --config "$T/pac/pacman.conf" --dbpath "$T/pac/db" --root "$T/pac/root" --gpgdir "$G/pac" --noconfirm -U --print -- "$@") >"$T/out" 2>&1 </dev/null; code=$?; }
    pacgpg 1
    realpkgs=()
    for f in "$T/realrel"/*.pkg.tar.zst; do realpkgs+=("./${f##*/}"); done
    pac "${realpkgs[@]}"
    if [[ $code == 0 && ${#realpkgs[@]} == 11 ]] && ! has error; then ok "pacman verifies the 11 packages' signatures (key A in its keyring)"; else bad "pacman and the signatures"; show; fi
    cp "$T/realrel/limen-$V-1-x86_64.pkg.tar.zst.sig" "$T/limen.sig"
    cp "$T/realrel/metator-$V-1-x86_64.pkg.tar.zst.sig" "$T/realrel/limen-$V-1-x86_64.pkg.tar.zst.sig"
    pac "./limen-$V-1-x86_64.pkg.tar.zst"
    if [[ $code != 0 ]]; then ok "pacman refuses a package whose signature is another file's"; else bad "pacman took a wrong signature"; show; fi
    cp "$T/limen.sig" "$T/realrel/limen-$V-1-x86_64.pkg.tar.zst.sig"
    pacgpg 0
    pac "./limen-$V-1-x86_64.pkg.tar.zst"
    if [[ $code != 0 ]]; then ok "pacman refuses a signed package whose key it lacks (why the installer leaves the .sig files out)"; else bad "pacman without the key"; show; fi
else
    skip "pacman's own check of the signatures: needs gpg, pacman, bsdtar and zstd on an Arch-family system"
fi

# ---- shellcheck ----

if command -v shellcheck >/dev/null 2>&1; then
    if shellcheck "$src_inst" "$src_asm" "$0"; then ok "shellcheck"; else bad "shellcheck"; fi
else
    skip "shellcheck is not installed"
fi

echo "install-victi tests: $passed passed, $failed failed, $skipped skipped"
((failed == 0))
