#!/usr/bin/env bash
# Tests of install-victi.sh and release-assets.sh, without root, network or a real pacman.
#
#   bash packaging/arch/test-install-victi.sh      (also part of `just check`)
#
# The installer runs with a PATH of its own: the tools it says it needs (linked from this
# system) and stand-ins for pacman, sudo, curl, uname and id that record what they are asked
# and serve a fake release from a local directory. Its packages are a few bytes each, so
# nothing could be installed even if a real pacman were reached. The cases that need an
# Arch-family /etc/os-release are skipped elsewhere, and said so. shellcheck runs on both
# scripts where it is installed.

# The stand-ins' bodies are single-quoted on purpose.
# shellcheck disable=SC2016

set -uo pipefail
export LC_ALL=C

here=$(cd "$(dirname "$0")" && pwd)
top=$(cd "$here/../.." && pwd)
inst=$here/install-victi.sh
asm=$here/release-assets.sh

T=$(mktemp -d "${TMPDIR:-/tmp}/victi-install-test.XXXXXXXX")
trap 'rm -rf -- "$T"' EXIT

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

mkdir -p "$T/bin" "$T/stubs" "$T/nopacman" "$T/tmp" "$T/home" "$T/work"
for t in bash env sha256sum mktemp df cp rm mkdir cat; do
    p=$(command -v "$t") || { echo "needs $t" >&2; exit 1; }
    ln -s "$p" "$T/bin/$t"
done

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
    -U | -R) echo "pacman $*" >>"$STUB_LOG"; exit "${STUB_PACMAN_EXIT:-0}" ;;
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

# run [VAR=VALUE...] -- ARGS...: the installer in its world; output in $T/out, code in $code.
code=0
run() {
    local vars=()
    while [[ $1 != -- ]]; do vars+=("$1"); shift; done
    shift
    : >"$T/log"
    (cd "$T/work" && env -i HOME="$T/home" PATH="$T/stubs:$T/bin" TMPDIR="$T/tmp" STUB_LOG="$T/log" \
        STUB_RELEASE="$T/release" STUB_INSTALLED="$T/installed" "${vars[@]}" \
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

# ---- a fake release ----

V=9.8.7
mapfile -t list < <("$T/bin/bash" "$inst" --version "$V" --list-packages)
make_release() { # make_release DIR PKGVER REL: every package, a few bytes each, and SHA256SUMS
    local d=$1 line n a
    mkdir -p "$d"
    for line in "${list[@]}"; do
        read -r n _ a <<<"$line"
        printf 'not a package: %s %s\n' "$n" "$2-$3" >"$d/$n-$2-$3-$a.pkg.tar.zst"
    done
    (cd "$d" && sha256sum -- *.pkg.tar.zst >SHA256SUMS)
}
make_release "$T/release" "$V" 1
cmd_files=""
for line in "${list[@]}"; do
    read -r n _ a <<<"$line"
    cmd_files+=" ./$n-$V-1-$a.pkg.tar.zst"
done
want_u="sudo pacman -U --$cmd_files"
fresh() { rm -rf "$T/rel2"; cp -R "$T/release" "$T/rel2"; }

# ---- one list of packages: the installer's, the recipe's, victi-bin's ----

names=$(for line in "${list[@]}"; do read -r n _ a <<<"$line"; printf '%s:%s ' "$n" "$a"; done)
pkgname=$(sed -n '/^pkgname=(/,/)/p' "$top/packaging/aur/victi/PKGBUILD" | tr -d '()\n' | sed 's/pkgname=//' | tr -s ' ' | sed 's/^ //;s/ $//')
binpkgs=$(sed -n '/^_pkgs=(/,/)/p' "$top/packaging/aur/victi-bin/PKGBUILD" | tr -d '()\n' | sed 's/_pkgs=//' | tr -s ' ' | sed 's/^ //;s/ $//')
if [[ "$(printf '%s' "$names" | sed 's/:[a-z0-9_]*//g;s/ $//')" == "$pkgname" ]]; then ok "the installer's packages are the recipe's pkgname, in order"; else bad "installer: $names; recipe: $pkgname"; fi
if [[ "${names% }" == "$binpkgs" ]]; then ok "the installer's packages and architectures are victi-bin's _pkgs"; else bad "installer: $names; victi-bin: $binpkgs"; fi
if [[ ${list[0]} == "limen $V x86_64" ]]; then ok "--list-packages: NAME PKGVER ARCH"; else bad "--list-packages said ${list[0]}"; fi

# ---- options ----

run -- --version 0.3 --dry-run
expect 2 "not a version of VictiDE" "a malformed --version is refused"
run -- --frobnicate
expect 2 "unknown argument" "an unknown option is refused"
run -- --uninstall --version "$V"
expect 2 "--uninstall takes only" "--uninstall with --version is refused"
run -- --help
expect 0 "--download-only" "--help"

# ---- --verify (needs nothing of the system) ----

run -- --version "$V" --verify "$T/release"
expect 0 "all 11 packages match SHA256SUMS" "--verify: a good release"
fresh; printf 'x' >>"$T/rel2/metator-$V-1-x86_64.pkg.tar.zst"
run -- --version "$V" --verify "$T/rel2"
expect 1 "metator-$V-1-x86_64.pkg.tar.zst: its sha256 is" "--verify: a changed package"

# ---- install, on an Arch-family system ----

if ((arch_like)); then
    run -- --version "$V" --dir "$T/release" --dry-run
    expect 0 "$want_u" "--dir --dry-run: the one pacman command, every package"
    nothing_installed "--dir --dry-run"
    if has "(new)" && has "Would run, as root through sudo"; then ok "--dry-run says what it would do"; else bad "--dry-run plan"; show; fi

    run -- --version "$V" --dry-run
    expect 0 "$want_u" "download --dry-run: the same command"
    if [[ $(sed -n 1p "$T/log") == "curl https://github.com/VictiDE/victi-session/releases/download/v$V/SHA256SUMS" ]] &&
        [[ $(grep -c '^curl https://github.com/VictiDE/victi-session/releases/download/v9.8.7/' "$T/log") == 12 ]]; then
        ok "download: SHA256SUMS first, then the 11 packages, from the release's https address"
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

    # Corrupt, missing, extra.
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
    fresh; grep -v "/\?victi-$V-1-any" "$T/release/SHA256SUMS" | grep -v " victi-$V-1-any" >"$T/rel2/SHA256SUMS"
    run -- --version "$V" --dir "$T/rel2" --dry-run
    expect 1 "SHA256SUMS does not list victi $V (any)" "a package SHA256SUMS does not list is refused"
    fresh; rm "$T/rel2/SHA256SUMS"
    run -- --version "$V" --dir "$T/rel2" --dry-run
    expect 1 "no SHA256SUMS in" "no SHA256SUMS is refused"
    fresh; printf '%064d  evil-%s-1-x86_64.pkg.tar.zst\n' 0 "$V" >>"$T/rel2/SHA256SUMS"
    run -- --version "$V" --dir "$T/rel2" --dry-run
    expect 1 "SHA256SUMS lists evil-$V-1-x86_64.pkg.tar.zst, which is not a package" "an extra file in SHA256SUMS is refused"
    fresh; printf '%064d  ../limen-%s-1-x86_64.pkg.tar.zst\n' 0 "$V" >>"$T/rel2/SHA256SUMS"
    run -- --version "$V" --dir "$T/rel2" --dry-run
    expect 1 "SHA256SUMS, line 12: not" "a path in SHA256SUMS is refused"
    fresh; printf '%064d  limen-%s-2-x86_64.pkg.tar.zst\n' 0 "$V" >>"$T/rel2/SHA256SUMS"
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
    if [[ $code == 0 && -f $T/dl/SHA256SUMS && $(count "$T/dl") == 12 ]]; then ok "--download-only saves the release's 12 files"; else bad "--download-only"; show; fi
    nothing_installed "--download-only"
    run -- --version "$V" --dir "$T/dl" --dry-run
    expect 0 "$want_u" "then --dir installs from them"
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
else
    skip "install, download and uninstall cases: they need Linux with an Arch-family /etc/os-release"
fi

# Never a temporary directory left behind.
if [[ $(count "$T/tmp") == 0 ]]; then ok "no temporary directory left"; else bad "left in TMPDIR: $(cd "$T/tmp" && echo *)"; fi

# ---- release-assets.sh ----

stamped=$(sed -n 's/^release_version=\([^[:space:]]*\)$/\1/p' "$inst")
spv=${stamped//-/}
mkdir -p "$T/build"
for line in "${list[@]}"; do
    read -r n _ a <<<"$line"
    printf 'build of %s\n' "$n" >"$T/build/$n-$spv-1-$a.pkg.tar.zst"
done
printf 'old\n' >"$T/build/limen-0.0.1-1-x86_64.pkg.tar.zst"
printf 'debug\n' >"$T/build/limen-debug-$spv-1-x86_64.pkg.tar.zst"
printf 'log\n' >"$T/build/build.log"
if out=$(bash "$asm" "$T/build" "$T/assets" 2>&1) && [[ $(count "$T/assets") == 13 && -x $T/assets/install-victi.sh ]] &&
    cmp -s "$inst" "$T/assets/install-victi.sh" && [[ $(grep -c . "$T/assets/SHA256SUMS") == 11 ]] &&
    (cd "$T/assets" && sha256sum -c SHA256SUMS >/dev/null); then
    ok "release-assets: the 11 packages, SHA256SUMS and the installer, nothing else"
else
    bad "release-assets"; printf '       | %s\n' "$out"; printf '       | %s\n' "$T/assets"/*
fi
if ((arch_like)); then
    run -- --dir "$T/assets" --dry-run
    expect 0 "./victi-$spv-1-any.pkg.tar.zst" "the installer takes what release-assets made"
fi
refused "release-assets wants a new or empty directory" bash "$asm" "$T/build" "$T/assets"
refused "release-assets refuses a version the installer is not stamped with" bash "$asm" --version 0.0.1 "$T/build" "$T/a2"
printf 'again\n' >"$T/build/limen-$spv-2-x86_64.pkg.tar.zst"
refused "release-assets refuses two builds of one package" bash "$asm" "$T/build" "$T/a3"
rm "$T/build/limen-$spv-2-x86_64.pkg.tar.zst" "$T/build/victi-config-$spv-1-x86_64.pkg.tar.zst"
refused "release-assets refuses a missing package" bash "$asm" "$T/build" "$T/a4"

# ---- shellcheck ----

if command -v shellcheck >/dev/null 2>&1; then
    if shellcheck "$inst" "$asm" "$0"; then ok "shellcheck"; else bad "shellcheck"; fi
else
    skip "shellcheck is not installed"
fi

echo "install-victi tests: $passed passed, $failed failed, $skipped skipped"
((failed == 0))
