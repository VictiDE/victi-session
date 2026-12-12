#!/usr/bin/env bash
# The files of a GitHub release of victi-session, from a directory of built packages.
#
#   release-assets.sh [--version X.Y.Z] [--key KEYID | --unsigned] PKGDIR OUTDIR
#
# PKGDIR holds the packages of one build of the recipe (packaging/arch/build after
# `just package-arch`, the release workflow's output, ...); it may hold other files and
# other versions too. OUTDIR (new, or empty) receives exactly what the release carries for
# installing:
#
#   NAME-PKGVER-PKGREL-ARCH.pkg.tar.zst       every package of the release, one build of each
#   NAME-PKGVER-PKGREL-ARCH.pkg.tar.zst.sig   its detached signature (pacman's format: binary)
#   SHA256SUMS                                the packages' sha256, `sha256sum` format, nothing else
#   SHA256SUMS.sig                            its detached signature
#   install-victi.sh                          the installer, stamped with this version and
#                                             carrying the release key
#   install-victi.sh.sig                      its detached signature
#   victide-release.asc                       the release key (public), for gpg and pacman-key
#
# The release key is packaging/keys/victide-release.asc, its fingerprint
# packaging/keys/victide-release.fpr (packaging/keys/README.md). The signatures are made by
# `gpg --detach-sign` with the secret key KEYID from your own keyring (GNUPGHOME): --key
# KEYID, or VICTI_RELEASE_SIGNING_KEY, by default that fingerprint. gpg's agent asks for the
# key's passphrase; this script never takes one. The installer gets the fingerprint and the
# key from those files (the one source), and it is the installer's own check that ends this
# (install-victi.sh --verify OUTDIR: every signature by that key, names, sums, nothing missing
# or extra). On any failure OUTDIR is left empty.
#
# --unsigned: no signatures, for a trial on your own machine only (packaging/release.md,
# step 5). The installer refuses such a set unless it is run with --dir PATH and
# --no-verify-signature, so it is never something to publish. Without a release key in
# the tree, --unsigned is the only way.
#
# The list of packages is the installer's own (install-victi.sh --list-packages), so the
# release and the installer agree on every name. The version is the one the installer is
# stamped with (dev/set-version); --version X.Y.Z only makes sure it is that one.
# Nothing is uploaded: packaging/release.md has the commands that publish OUTDIR.
set -euo pipefail
umask 022
export LC_ALL=C

here=$(cd "$(dirname "$0")" && pwd)
installer=$here/install-victi.sh
keys=$(cd "$here/.." && pwd)/keys
key_file=$keys/victide-release.asc
fpr_file=$keys/victide-release.fpr
me=release-assets

die() {
    printf '%s: %s\n' "$me" "$*" >&2
    exit 1
}
note() { printf '%s: %s\n' "$me" "$*" >&2; }

want=
signer=${VICTI_RELEASE_SIGNING_KEY:-}
key_given=0
unsigned=0
while (($# > 0)); do
    case $1 in
        --version)
            (($# >= 2)) || die "--version needs X.Y.Z"
            want=$2
            shift 2
            ;;
        --key)
            (($# >= 2)) || die "--key needs a key id"
            signer=$2
            key_given=1
            shift 2
            ;;
        --unsigned) unsigned=1; shift ;;
        -h | --help)
            sed -n '2,/^set -euo/p' "$0" | sed -e '$d' -e 's/^# \{0,1\}//'
            exit 0
            ;;
        -*) die "unknown option $1" ;;
        *) break ;;
    esac
done
(($# == 2)) || die "usage: release-assets.sh [--version X.Y.Z] [--key KEYID | --unsigned] PKGDIR OUTDIR"
pkgdir=$1
out=$2
[[ -d $pkgdir ]] || die "no directory $pkgdir"
((unsigned && key_given)) && die "--key and --unsigned: one or the other"

# The version the installer installs by default: its `release_version=` line, the one
# dev/set-version writes.
stamped=$(sed -n 's/^release_version=\([^[:space:]]*\)$/\1/p' "$installer")
[[ -n $stamped ]] || die "$installer has no release_version= line"
if [[ -n $want && $want != "$stamped" ]]; then
    die "the installer is stamped $stamped, not $want: dev/set-version $want first (packaging/release.md)"
fi
[[ $stamped == *-* ]] && note "note: $stamped is a development version, not a release"

tmp=$(mktemp -d "${TMPDIR:-/tmp}/victi-release-assets.XXXXXXXX")
out_ours=0 # 1 once OUTDIR holds what this run wrote: emptied again on failure
out_new=0
finish() {
    local rc=$?
    rm -rf -- "$tmp"
    if ((rc != 0 && out_ours)); then
        if ((out_new)); then rm -rf -- "$out"; else find "$out" -mindepth 1 -delete; fi
        note "nothing was left in $out"
    fi
}
trap finish EXIT

# ---- the release key ----

have_key=0
if [[ -e $key_file || -e $fpr_file ]]; then
    [[ -f $key_file ]] || die "$fpr_file is there, $key_file is not: both or neither (packaging/keys/README.md)"
    [[ -f $fpr_file ]] || die "$key_file is there, $fpr_file is not: both or neither (packaging/keys/README.md)"
    have_key=1
elif ((!unsigned)); then
    die "no release key in the tree ($key_file): a release is signed with it, and its installer carries it. packaging/release.md, \"The release key\", says how it comes there; --unsigned makes a set for a trial on your own machine only"
fi

fpr=
key_base64=
if ((have_key)); then
    command -v gpg >/dev/null 2>&1 || die "needs gpg (gnupg) to read the release key and to sign"
    grep -q 'PRIVATE KEY' -- "$key_file" &&
        die "$key_file holds a PRIVATE key: take it out of the tree at once and never commit it; only the public part goes there (packaging/keys/README.md)"
    fpr=$(tr -d '[:space:]' <"$fpr_file")
    [[ $fpr =~ ^[0-9A-F]{40}$ ]] || die "$fpr_file: not a fingerprint (40 hexadecimal digits, upper case)"
    # What gpg makes of the key file, in a home of our own: nothing is imported anywhere.
    mkdir -m 700 "$tmp/gnupg"
    colons=$(gpg --homedir "$tmp/gnupg" --batch --with-colons --show-keys -- "$key_file" 2>"$tmp/gpg.err") ||
        die "gpg cannot read $key_file: $(tail -n 1 "$tmp/gpg.err")"
    n=$(grep -c '^pub:' <<<"$colons" || true)
    ((n == 1)) || die "$key_file holds $n keys, not the one release key"
    IFS=: read -r -a pub < <(grep '^pub:' <<<"$colons")
    key_fpr=$(awk -F: '/^fpr:/ { print $10; exit }' <<<"$colons")
    [[ $key_fpr == "$fpr" ]] || die "$key_file is the key $key_fpr, but $fpr_file says $fpr: they must name the same key"
    [[ ${pub[1]} != r ]] || die "the release key $fpr is revoked: packaging/release.md, \"When the release key is replaced, lost or compromised\""
    printf -v now '%(%s)T' -1
    expires=${pub[6]:-}
    if [[ ${pub[1]} == e ]] || { [[ -n $expires ]] && ((expires <= now)); }; then
        die "the release key $fpr has expired: extend it and put its public part in the tree again (packaging/release.md, \"When the release key expires\")"
    fi
    [[ ${pub[11]} == *S* ]] || die "the release key $fpr cannot sign (its capabilities: ${pub[11]})"
    if [[ -n $expires ]] && ((expires - now < 60 * 86400)); then
        note "the release key $fpr expires on $(printf '%(%Y-%m-%d)T' "$expires"): extend it soon (packaging/release.md, \"When the release key expires\")"
    fi
    # gpgv reads binary keys only: the installer carries it so, base64.
    gpg --homedir "$tmp/gnupg" --batch --output "$tmp/key.gpg" --dearmor -- "$key_file" ||
        die "gpg cannot convert $key_file"
    key_base64=$(base64 <"$tmp/key.gpg" | tr -d '\n' | fold -w 76)
    [[ -n $key_base64 ]] || die "$key_file is empty"
    signer=${signer:-$fpr}
fi

if ((!unsigned)); then
    # The secret key must be here (or on a card here) before anything is written.
    gpg --batch --list-secret-keys -- "$signer" >/dev/null 2>&1 ||
        die "no secret key $signer in your keyring (${GNUPGHOME:-the default}): sign where the release key is (packaging/release.md, \"Signing a release\")"
fi

# ---- the packages ----

# NAME PKGVER ARCH of every package, from the installer.
mapfile -t list < <(bash "$installer" --version "$stamped" --list-packages)
((${#list[@]} > 0)) || die "the installer lists no packages"

files=()
rel=
for line in "${list[@]}"; do
    read -r name pkgver arch <<<"$line"
    found=()
    for f in "$pkgdir/$name-$pkgver-"*"-$arch.pkg.tar.zst"; do
        [[ -f $f ]] || continue
        r=${f#"$pkgdir/$name-$pkgver-"}
        r=${r%"-$arch.pkg.tar.zst"}
        [[ $r =~ ^[1-9][0-9]*(\.[0-9]+)?$ ]] || continue
        found+=("$f")
    done
    ((${#found[@]} > 0)) || die "$pkgdir has no package $name $pkgver ($arch)"
    ((${#found[@]} == 1)) || die "$pkgdir has more than one build of $name $pkgver: ${found[*]##*/} (keep one)"
    r=${found[0]#"$pkgdir/$name-$pkgver-"}
    r=${r%"-$arch.pkg.tar.zst"}
    [[ -z $rel || $r == "$rel" ]] || die "$pkgdir mixes builds: ${found[0]##*/}, and others of package release $rel"
    rel=$r
    files+=("${found[0]}")
done

if [[ -e $out ]]; then
    [[ -d $out ]] || die "$out exists and is no directory"
    [[ -z $(ls -A -- "$out") ]] || die "$out is not empty"
else
    out_new=1
fi
mkdir -p -- "$out"
out_ours=1
for f in "${files[@]}"; do
    cp -- "$f" "$out/"
    chmod 644 "$out/${f##*/}"
done
names=("${files[@]##*/}")
(cd -- "$out" && sha256sum -- "${names[@]}") >"$out/SHA256SUMS"

# The installer, with the release key's fingerprint and the key written into its two empty
# places (the repository's copy keeps them empty).
RELEASE_KEY_BASE64=$key_base64 awk -v fpr="$fpr" '
    /^release_key_fingerprint=$/ { print "release_key_fingerprint=" fpr; n++; next }
    /^release_key='\''$/ { print; if (ENVIRON["RELEASE_KEY_BASE64"] != "") print ENVIRON["RELEASE_KEY_BASE64"]; n++; inside = 1; next }
    inside && /^'\''$/ { inside = 0; print; next }
    inside { bad = 1; next }
    { print }
    END { exit (n == 2 && !inside && !bad) ? 0 : 1 }' "$installer" >"$tmp/install-victi.sh" ||
    die "$installer has no empty release key (release_key_fingerprint= and release_key='...'): the repository's copy keeps both empty"
install -m 755 "$tmp/install-victi.sh" "$out/install-victi.sh"
((have_key)) && install -m 644 "$key_file" "$out/victide-release.asc"

# ---- the signatures ----

if ((unsigned)); then
    note "*************************************************************************"
    note "--unsigned: NOTHING in $out is signed. For a trial on this machine only:"
    note "the installer refuses this set unless run with --dir PATH --no-verify-signature."
    note "Never publish it (packaging/release.md, step 5)."
    note "*************************************************************************"
    bash "$out/install-victi.sh" --verify "$out" --no-verify-signature
else
    # Binary signatures (pacman reads FILE.sig beside FILE in that form, as makepkg --sign
    # makes them), whatever gpg.conf says; one passphrase question from gpg's agent.
    echo "Signing with $signer (gpg may ask for the key's passphrase)"
    for f in SHA256SUMS install-victi.sh "${names[@]}"; do
        gpg --local-user "$signer" --detach-sign --no-armor --digest-algo SHA512 \
            --output "$out/$f.sig" -- "$out/$f" || die "gpg did not sign $f"
        chmod 644 "$out/$f.sig"
    done
    # The installer's own check: SHA256SUMS.sig before anything else, then every other
    # signature, by the key it carries.
    bash "$out/install-victi.sh" --verify "$out"
    for f in SHA256SUMS install-victi.sh "${names[@]}"; do
        [[ -f $out/$f.sig ]] || die "no signature $f.sig"
    done
fi

echo "Assets of VictiDE $stamped (tag v$stamped) in $out:"
(cd -- "$out" && ls -l -- *)
