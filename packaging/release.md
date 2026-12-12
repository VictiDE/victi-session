# Releasing VictiDE

VictiDE is nine repositories that build against each other by relative path, so a release is one thing: the same tag `vX.Y.Z` on one commit of each of the nine. People install it from the **GitHub release vX.Y.Z of victi-session**: the Arch packages, `SHA256SUMS` and the installer `install-victi.sh` (section D). The AUR recipes (`packaging/aur/`, its README) build from GitHub's tarballs of those tags; VictiDE is not in the AUR yet, and they stay ready for when it is (E, F). The release workflow (`packaging/ci/release.yml`) builds the packages and puts the release's files together.

## Version scheme

- **VictiDE has one version, `MAJOR.MINOR.PATCH`**, in victi-session's `VERSION`, and every crate of the nine repositories carries it (`dev/set-version` writes it, `--check` compares; ../dev/README.md). It is carried by the tag `vX.Y.Z` (the same tag in all nine repositories) and the packages. While MAJOR is 0, MINOR is bumped for a milestone or for a break of anything users keep (settings schema, socket protocols, `limen_*` protocols), PATCH for fixes.
- **Every program says it**: `NAME X.Y.Z (VictiDE X.Y.Z, REVISION)` for `--version`, REVISION the commit it was built from (from `.git_archival.txt` in a tag tarball); `victi-session --version --all` lists every part, installed and running. scaena also names the pleamar release it is compatible with and its language level, which are not VictiDE's version. Neither are the protocols' numbers (the manual's chapter 9, "Versions").
- **Between releases** the version is the next one with `-dev` (`0.3.0-dev`), so a build is never mistaken for the release before it. Pre-releases are `X.Y.Z-rc.N`. pacman's form drops the hyphen (`0.3.0dev`, `0.3.0rc.1`: `vercmp` sorts them after 0.2.4 and before 0.3.0), RPM's puts a tilde (`0.3.0~dev`). Packages of untagged state are the `-git` packages: `X.Y.Zdev.rN.gHASH`, N the sum of the commit counts of the nine repositories.
- `pkgrel` is for packaging changes only and goes back to 1 with every version.
- **A published tag never moves and never gets a second tag on its commit.** The AUR's sums are those of GitHub's tag tarballs; a moved tag changes their contents, and a second tag on the same commit can change `.git_archival.txt` (its `describe-name`) and with it the bytes. Fix forward with a new version.

## Making a release: the maintainer's steps, in order

Commands are run from `victi-session` with the other eight repositories next to it, on an Arch Linux machine where it says so (makepkg, GNU gzip). `X.Y.Z` is the release, `0.3.0` the first.

### A. Before tagging

1. **Every repository on the commit to release.** All nine on `main`, clean, with what goes in merged (packaging/aur/README.md, "When a branch adds files"). `just check` and `just scenario` pass on lavapipe, and on a GPU when you decide to run them there.
2. **Every lock file holds** (on Arch): `just package-arch` (packaging/arch/build-local.sh: the AUR recipe built from local tarballs of HEAD of each repository, `--frozen` after `prepare()`). If `prepare()` stops with `PART: Cargo.lock does not hold`, update that part's lock in its repository (`cd PART && cargo fetch`, review the diff: it should only add what a path dependency now needs), commit, and run it again. `packaging/arch/locks/` stays for the two parts without a lock of their own (victi-config, limen-protocols).
3. **Set the version**: `dev/set-version X.Y.Z` (every crate and lock entry, the AUR recipes `victi` and `victi-bin`, the Fedora spec, the Nix flake, the installer `arch/install-victi.sh`, and the changelog's Unreleased heading dated today), then `dev/set-version --check`. Fill in `packaging/UPGRADE-next.md` and rename it `UPGRADE-X.Y.Z.md`. Commit in every repository it changed (all nine: `git -C ../REPO commit -am "Version X.Y.Z"`).
4. **Build and check what will be tagged** (on Arch): `just package-arch` again, then `packaging/arch/verify.sh packaging/arch/build` (must end `verify: all checks passed`) and `packaging/arch/smoke-test.sh packaging/arch/build/root /tmp/victi-smoke` (headless session from the extracted packages). Read namcap's lines in verify's output against packaging/aur/README.md, "namcap".
5. **Test install on your machine** (the only step that needs root, and it changes your system), the way people will install it: `packaging/arch/release-assets.sh packaging/arch/build /tmp/victi-X.Y.Z` (the release's files, section D), then `bash /tmp/victi-X.Y.Z/install-victi.sh --dir /tmp/victi-X.Y.Z`; it runs `sudo pacman -U` with every package in ONE transaction (limen and metator of different versions refuse each other). From 0.2.4, pacman says `victi and victide are in conflict. Remove victide? [y/N]`: answer y (section "Upgrading from 0.2.4"). Log out and in; `victi-session --version --all` says X.Y.Z for every part; `victi-config check`.

### B. Tags and sums (nothing leaves the machine yet)

6. **Tag the nine repositories** on the commits of step 3: `dev/set-version --tags` prints, for each, `git -C ../REPO tag -s vX.Y.Z -m "VictiDE X.Y.Z"` (signed; `-a` if you do not sign). Then `dev/set-version --check --release` must say every repository is at the tag.
7. **The source sums** (on Linux, GNU gzip): `packaging/aur/update-sums.sh`. It makes each repository's tag tarball the way GitHub does (`git archive --prefix=REPO-X.Y.Z/ vX.Y.Z | gzip -cn`), writes the nine sums into `packaging/aur/victi/PKGBUILD` and regenerates its `.SRCINFO`. Then `packaging/aur/check.sh --release` (generated files current, `.SRCINFO` current, pkgver, sums filled, namcap). Commit in victi-session on `main` **after** the tag (`AUR: sums of vX.Y.Z`): the tag's own tree cannot hold the sum of itself.

### C. Going public (your decisions)

8. **The nine repositories are public** (organisation `VictiDE` on GitHub). All nine: the recipes, the `-git` recipe and the release workflow fetch them without a token, and `.gitmodules` uses relative URLs.
9. **Push** in each repository `git push origin main vX.Y.Z`, victi-session last (its tag starts the release workflow once it is active, and that workflow needs the other eight tags already there).
10. **GitHub serves what was summed**: `packaging/aur/update-sums.sh --remote` downloads the nine tag tarballs and compares them with `git archive` of the tags.
    - `GitHub serves the same bytes` for all nine: go on.
    - `same tar, other compression`: GitHub compresses differently from `gzip -cn` (its compression may change, with six months' notice); the contents are proven equal: `update-sums.sh --remote --accept-remote` writes GitHub's sums, `check.sh --release`, commit.
    - `OTHER CONTENTS`: stop. Something differs from the tag (a tag pushed from another commit, an `.gitattributes` change): do not publish; find out and, if a published tag is wrong, release X.Y.(Z+1) rather than moving it.
11. **Build from GitHub, as an AUR user would**, in a clean chroot: `cd packaging/aur/victi && extra-x86_64-build` (devtools), or `makepkg -s` in a fresh copy of the directory. Run `packaging/arch/verify.sh` on the packages.

### D. The GitHub release: what people install

VictiDE is installed from the release vX.Y.Z of victi-session with its installer (README, "Install"; the manual's chapter 3). The installer downloads the release's packages over HTTPS into a private temporary directory, checks every one against `SHA256SUMS` (refusing a changed, missing or extra file), and installs them all with one `sudo pacman -U`; it changes nothing else.

12. **The release's files**, exactly these, put together by `packaging/arch/release-assets.sh PKGDIR OUTDIR` from a directory of built packages:

    | File | What |
    |---|---|
    | `NAME-PKGVER-PKGREL-ARCH.pkg.tar.zst`, 11 of them | `limen`, `limen-protocols` (`any`), `metator`, `scaena`, `victi-shell`, `victi-greeter`, `victi-portal`, `victi-config`, `victi-session`, `victi-settings`, `victi` (`any`); one build of each, all of X.Y.Z (`PKGVER` its pacman form) and one `PKGREL` |
    | `SHA256SUMS` | the sha256 of those 11 (`sha256sum` format), nothing else |
    | `install-victi.sh` | the installer (`packaging/arch/install-victi.sh`), which installs X.Y.Z by default: step 3 stamped it |

    The workflow (step 18) adds `PROVENANCE.txt`, `source-sha256sums.txt`, `verify.txt` and `namcap.txt`; the installer needs none of them. The names cannot drift apart: release-assets.sh takes the list of packages from the installer (`install-victi.sh --list-packages`), refuses a version the installer is not stamped with, and ends with the installer's own check of the result (`install-victi.sh --verify OUTDIR`); `packaging/arch/test-install-victi.sh` (in `just check`) holds the installer's list to the recipe's `pkgname` and to victi-bin's.

13. **Made by the workflow** (step 18, once it is active): it attaches them to a draft release. **Or by hand**, from packages built from the published tags (step 11: `extra-x86_64-build` leaves them in `packaging/aur/victi/`) or, if you trust your own build, those of step 4 (`packaging/arch/build`), after `verify.sh` passed on them:

    ```
    packaging/arch/release-assets.sh --version X.Y.Z packaging/aur/victi /tmp/victi-release-X.Y.Z
    bash /tmp/victi-release-X.Y.Z/install-victi.sh --dir /tmp/victi-release-X.Y.Z --dry-run
    gh release create vX.Y.Z --repo VictiDE/victi-session --verify-tag --draft \
        --title "VictiDE X.Y.Z" --notes-file notes.md /tmp/victi-release-X.Y.Z/*
    ```

    (`gh release upload vX.Y.Z --repo VictiDE/victi-session --clobber FILE...` replaces files of the draft.) `notes.md`, the release's page:

    ```
    VictiDE X.Y.Z for Arch Linux and distributions built on it (x86_64).

    Install or upgrade, as yourself (it asks sudo for one pacman -U, and says so first):

        curl -fLO https://github.com/VictiDE/victi-session/releases/download/vX.Y.Z/install-victi.sh
        bash install-victi.sh --dry-run      # what it would do; installs nothing
        bash install-victi.sh

    What changed: packaging/CHANGELOG.md. Upgrading from 0.2.4: packaging/UPGRADE-X.Y.Z.md.
    The packages are checked against SHA256SUMS from this page; they are not signed.
    ```

14. **Publish**: `gh release edit vX.Y.Z --repo VictiDE/victi-session --draft=false --latest`. A draft's files cannot be downloaded without an account, so check the published release on an Arch machine as a user would: `curl -fLO https://github.com/VictiDE/victi-session/releases/latest/download/install-victi.sh && bash install-victi.sh --dry-run` downloads and checks every package and prints the `pacman -U` it would run. **Never replace a file of a published release**: people's downloads and copies of `SHA256SUMS` hold its old sum; a fix is a new release (below, "Yanking").

**What the check proves, and what not.** `SHA256SUMS` and the packages come from the same release page, over HTTPS from GitHub: the check finds a broken, partial or mixed download and files that are not this release's, not a release whose files were all replaced by someone with write access to the repository (or to GitHub). The packages and the installer are not signed: VictiDE has no signing key yet. When it has one, a detached signature of `SHA256SUMS` (or pacman's own package signatures, with the key for people to add to pacman's keyring) is the next step; the installer would check it before anything else.

### E. The AUR (not yet: VictiDE is not in the AUR)

The recipes in `packaging/aur/` are kept current (sums, `.SRCINFO`, checks) for when VictiDE goes to the AUR; until then these steps are not part of a release.

15. **An AUR account** (once): register at https://aur.archlinux.org/register, put an SSH public key in "My Account" (a key for the AUR alone: `ssh-keygen -t ed25519 -f ~/.ssh/aur`), and in `~/.ssh/config`:

    ```
    Host aur.archlinux.org
        IdentityFile ~/.ssh/aur
        User aur
    ```
    The names were free on 2026-12-06 (the AUR's RPC and the official repositories; packaging/aur/README.md, "Names"); look again just before: `curl -s "https://aur.archlinux.org/rpc/v5/info?arg[]=victi&arg[]=victi-git&arg[]=victi-bin"`.
16. **Push `victi`**. An AUR package is a git repository holding exactly the recipe's files, on `master`:

    ```
    git clone ssh://aur@aur.archlinux.org/victi.git ~/aur/victi      # empty the first time
    cp packaging/aur/victi/PKGBUILD packaging/aur/victi/.SRCINFO packaging/aur/victi/victi-greeter.install ~/aur/victi/
    cd ~/aur/victi && git add PKGBUILD .SRCINFO victi-greeter.install
    git commit -m "victi X.Y.Z-1" && git push origin master
    ```
    The split packages (`limen`, `metator`, ...) appear under the pkgbase `victi`. Check on a machine with an AUR helper: `yay -S victi` pulls every part by dependency.
17. **Push `victi-git`** the same way (`ssh://aur@aur.archlinux.org/victi-git.git`, files from `packaging/aur/victi-git/`), once; it follows `main` by itself. Its `.SRCINFO` is regenerated whenever you push it (`makepkg --printsrcinfo > .SRCINFO`).

### F. The release workflow, and victi-bin

18. **The workflow** (your decision to turn it on): `git mv packaging/ci/release.yml .github/workflows/release.yml` in victi-session, commit, push. It runs on the push of a tag `v*` (or by hand: Actions → release → Run workflow, with the tag). For a tag pushed before it was active, run it by hand.
19. It builds in an Arch container, checks GitHub's tarballs against `git archive`, builds, runs verify.sh and namcap, puts the release's files together (step 12) and attaches the packages, `SHA256SUMS`, `install-victi.sh`, `PROVENANCE.txt` (commits, toolchain, glibc baseline, the run), `source-sha256sums.txt` (must equal the sums of step 7/10), `verify.txt` and `namcap.txt` to a **draft** release vX.Y.Z of victi-session. Read `verify.txt` (`all checks passed`) and compare `source-sha256sums.txt`; then publish the draft release (step 14).
20. **Sums of victi-bin** (with the AUR, E): download `SHA256SUMS` from the release, `packaging/aur/update-sums.sh --bin SHA256SUMS` (regenerates its `.SRCINFO` on Arch), `packaging/aur/check.sh --bin`, commit, and push `packaging/aur/victi-bin/` to `ssh://aur@aur.archlinux.org/victi-bin.git` as in step 16.

### G. After

21. `dev/set-version X.Y.(Z+1)-dev` (or the next minor), commit in all nine: the next version is open. `packaging/aur/` keeps the released recipe's sums until the next release (the AUR repository is what users build; this directory is its source).

## Yanking a bad release

A published tag must not move and a published release's files are not replaced (nor does the AUR keep old versions), so a bad release is fixed forward:

1. **Stop new installs at once**: mark the GitHub release of victi-session as a pre-release and say what is wrong in its notes (do not delete the tag; its tarballs stay as they are); `releases/latest/download/install-victi.sh` then serves the release before it, and so does the installer it downloads. Once VictiDE is in the AUR: in the AUR, push `victi` (and `victi-bin`) with a `pkgrel` bump whose `prepare()` (and the `-bin` `package()` functions) begin with `echo "VictiDE X.Y.Z is withdrawn: see https://github.com/VictiDE/victi-session/releases" >&2; return 1`, and say why in the AUR package's comments.
2. **Fix and release `X.Y.(Z+1)`** with this whole procedure (pkgrel 1 again). Never re-tag `vX.Y.Z`.
3. **Users who installed it** go back to what they had: from the GitHub release, `bash install-victi.sh --version OLDVERSION` installs the release before (pacman says it downgrades each package; `pacman -U` of downloaded files leaves no copy in pacman's cache). Otherwise pacman's cache holds the old packages for repositories; for AUR builds, the helper's cache does (`~/.cache/yay/victi/*.pkg.tar.zst`). All parts in one transaction: `sudo pacman -U ~/.cache/yay/victi/*-OLDVERSION-*.pkg.tar.zst`, then log out and in.
4. If the AUR package itself must go (a licence problem, say): "Submit Request" → "Deletion" on its AUR page; the Trusted Users decide.

## Upgrading from 0.2.4 (`victide` → `victi`)

0.2.4 and older were installed from local builds whose meta package was `victide`; its parts already had the names they keep (`limen`, `metator`, ...). From 0.3.0:

- `victi` conflicts with `victide` and provides `victide=X.Y.Z`; it also says `replaces=(victide)`, which pacman acts on only for packages from a repository (not for `pacman -U` or AUR helpers). So installing `victi` (`install-victi.sh`, `pacman -U` of the whole set, or `yay -S victi` once it is in the AUR) shows `victi and victide are in conflict. Remove victide? [y/N]`: y. `pacman --noconfirm` answers no to it, so the installer says so beforehand and refuses `--yes` while `victide` is installed. The parts are upgraded in the same transaction; nothing else is removed.
- Install every part in one transaction and start a new session afterwards (`packaging/UPGRADE-next.md`, "Every package at once": limen-protocols' window-management protocol is at revision 6; limen and metator of 0.3.0 refuse those of 0.2.4).
- `/usr/share/doc/victide/REVISIONS` stays, as a link to `/usr/share/doc/victi/REVISIONS`.
- From the AUR's `victi` to `victi-git` or `victi-bin` and back: each conflicts with the others' packages of the same name; the helper asks to remove the installed ones. Switch the whole set at once.
