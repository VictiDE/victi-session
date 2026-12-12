# VictiDE's release key

Every release of VictiDE is signed with one OpenPGP key, the **release key**: the release's `SHA256SUMS` (`SHA256SUMS.sig`), each package (`PACKAGE.pkg.tar.zst.sig`, in the form pacman reads) and the installer (`install-victi.sh.sig`). Its public part lives here, and nowhere else in the tree:

| File | What |
|---|---|
| `victide-release.asc` | the public key, exactly as `gpg --armor --export --export-options export-minimal FINGERPRINT` writes it: one key, its user id and self-signatures, nothing secret |
| `victide-release.fpr` | its fingerprint: 40 hexadecimal digits, upper case, on one line |

Release key fingerprint: `03CDAD9102B2D4D4F5C47D937DCFBB8B37631045`

**Nothing here is secret, and nothing secret ever goes here.** The private key stays with the maintainer, offline when it is not signing (`packaging/release.md`, "The release key").

**Until the key is here** (while this directory holds only this file): `packaging/arch/release-assets.sh` refuses to put a release together ("no release key in the tree"; `--unsigned` makes a set for a trial on one's own machine, which the installer refuses unless told `--dir PATH --no-verify-signature`), and `dev/set-version --check` fails for a release version (no `-PRE`).

**Who reads these two files:**

- `release-assets.sh` checks that the key file holds one public key whose fingerprint is the one in `victide-release.fpr`, not expired, not revoked, able to sign, and writes both into the copy of `install-victi.sh` it attaches to a release (the repository's copy keeps them empty). The installer checks `SHA256SUMS.sig` with `gpgv` against a keyring made only of that key, in its own temporary directory, before it reads a line of `SHA256SUMS`. It also attaches the key file to the release as `victide-release.asc`, for `gpg` and `pacman-key`.
- `dev/set-version --check` computes the key file's fingerprint itself (OpenPGP version 4: SHA-1 of the key packet), compares it with `victide-release.fpr` and with every document that prints it: the line "Release key fingerprint" in this file, in victi-session's `README.md`, in the manual's chapter 3 and in `packaging/release.md`. `dev/set-version VERSION` (the current version again) writes the fingerprint into them.

The fingerprint is also published outside this repository, on the VictiDE organisation's profile on GitHub; `packaging/release.md` says when to update it.
