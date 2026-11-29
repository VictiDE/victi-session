# Releasing VictiDE

VictiDE is eight repositories that build against each other by relative path, so a release is one thing: a *set* of revisions. `repos/` of victi-session records the set; the tarball and the packages are made from it.

## Version scheme

- **VictiDE has one version, `MAJOR.MINOR.PATCH`**, carried by the tag `vX.Y.Z` of victi-session, the tarball `victide-X.Y.Z.tar.zst`, and the Arch/Fedora/Debian packages. `0.1.0` is the first milestone (the session of docs/milestones: bar, notifications, launcher, lock, portal on limen/metator). While MAJOR is 0, MINOR is bumped for a milestone or for a break of anything users keep (settings schema, socket protocols, `limen_*` protocols), PATCH for fixes.
- **Each part keeps its own crate version** (`limen 0.1.0`, `scaena 0.7.31` which follows upstream pleamar, ...). Nothing relates them; the set is what is versioned. `REVISIONS` in the tarball lists the commit of each part.
- Pre-releases are `X.Y.Z-rcN` (tarball) / `X.Y.Z.rcN` (package version). Packages of untagged state are `-git` packages: `0.1.0.rN.gHASH`, N the sum of the commit counts of the eight repositories.
- Package release number (`pkgrel`, Fedora `Release`, Debian `-1`) is for packaging changes only and resets with every version.

## Making a release

1. Move the working set forward as docs/working-set.md says; `just check` and `just scenario` pass on lavapipe and on a GPU. Every part is on a commit that is on its `main` (the packages fetch by commit hash).
2. `packaging/arch/update-revisions.sh` copies the recorded revisions into `PKGBUILD`; where a part's `Cargo.lock` does not hold for the set, `packaging/arch/update-locks.sh TREE` writes `packaging/arch/locks/*.lock` (and the parts should commit the lock instead, then the file goes away).
3. Set the version: `pkgver` in `PKGBUILD`, the spec's `Version`, `flake.nix` `version`. Commit, tag `vX.Y.Z` (signed) on victi-session. Tag every part `victide-X.Y.Z` on the recorded commit so the set can be found from each repository.
4. `packaging/make-source-tarball.sh --version X.Y.Z --out dist/` (GNU tar, zstd; git objects of the parts come from `repos/` or the side-by-side checkouts). It writes `victide-X.Y.Z.tar.zst` and `.sha256`: all eight trees side by side, `VERSION`, `REVISIONS`. Reproducible: the same commit gives the same bytes, so anyone can check the published file. Sign it (`gpg --detach-sign --armor`).
5. Build the packages from the tarball (`VICTIDE_FLAVOUR=tarball`, put its sum into `sha256sums`) in a clean chroot (`extra-x86_64-build` / `pkgctl build`), run `packaging/arch/verify.sh` on the result, and the headless smoke test (packaging/README.md).
6. Upload tarball, signature, sums to the GitHub release of victi-session; publish the packages (own repository or AUR; the AUR names are `victide`, `victide-git`).

An offline build needs the crates: `cargo vendor` per part is not in the tarball (it would triple its size); distributions that build offline vendor from the `Cargo.lock` files (`packaging/arch/locks/` where a part's own does not hold).

## What has to be true before the repositories go public

Findings of the first packaging pass, as a checklist:

- [ ] **Licence headers.** Only `limen-protocols` (the XML, SPDX) has them. No `.rs`, `.scn` or `.luau` file in the GPL repositories carries `SPDX-License-Identifier: GPL-3.0-only` and a copyright line. Add them (`reuse annotate`), and `REUSE.toml` per repository; check with `reuse lint`.
- [ ] **`LICENSE` and Cargo.toml agree** in every repository (they do now: GPL-3.0-only; scaena BSD-3-Clause; limen-protocols MIT). Decide "only" or "or later" and keep to it; the packages say `GPL-3.0-only`.
- [ ] **scaena / pleamar attribution.** scaena is a fork of pleamar (k4ditano), BSD-3-Clause, `Copyright (c) 2026, Abel`. The upstream notice must stay in `LICENSE` and travel with binaries (the packages install it as `/usr/share/licenses/scaena/LICENSE`). Add VictiDE's own copyright line for the changes below it (do not replace upstream's), keep README's statement of origin, keep upstream's `THIRD-PARTY.md` (the packages install it) and refresh it (it counts 300 crates for upstream; scaena links 271 today). `AI_POLICY.md` of upstream speaks of three upstream projects; either drop it from the fork or rewrite it for VictiDE. Scaena's `assets/` (screenshots, `*.webp` of upstream's gallery) are upstream's: check what may be redistributed, and do not ship them in the packages (they are not).
- [ ] **GPL scenes over a BSD runtime.** The scenes (`victi-shell/*/*.scn`, `.luau`) are GPL-3.0 and run on the BSD runtime: fine. The GPL binaries (`metator`, `victi-lock`) link scaena as a library: the combination is distributed as GPL-3.0, the BSD notice stays. Say so in the READMEs.
- [ ] **Third-party notices.** Binaries statically link 30-300 crates, MIT/Apache-2.0/BSD/ISC/Zlib/Unicode: their copyright notices must travel with them. The packages install `THIRD-PARTY-<program>.txt` per program, made by `packaging/third-party-notices.py` (crate, version, licence expression and the licence texts found in the sources). When the repositories are public, replace it by `cargo about generate` with a checked-in `about.toml`, per repository, and add `cargo deny check licenses` with a `deny.toml` to CI. Neither is installed on the build host; `third-party-notices.py --crate DIR --report` is the stand-in: on this working set it flags nothing (see below).
- [ ] **Compatibility with GPL-3.0 of the dependencies** (`--report`, working set of 2026-11-29): every linked crate offers a licence that can be distributed in a GPL-3.0 program: MIT, Apache-2.0 (compatible with GPL-3.0, not with GPL-2.0-only), BSD-2/3, ISC, Zlib, 0BSD, CC0, Unlicense, BSL-1.0, Unicode-3.0, `Apache-2.0 OR GPL-2.0-only` (Apache-2.0 taken). No GPL-2.0-only, LGPL static, SSPL, CDDL, EPL or "no licence" crate. Repeat it at every release: a new dependency can break this.
- [ ] **System libraries.** Linked dynamically: libwayland (MIT), libxkbcommon (MIT), libinput (MIT), libpam (BSD / GPL-compatible), libpipewire (MIT), libseat (MIT), Mesa (MIT), the Vulkan loader (Apache-2.0): all fine. `xwayland-satellite` (MPL-2.0) and `foot` (MIT) are programs started, not linked. The Inter font (OFL-1.1) is a dependency, not shipped.
- [ ] **Fonts, icons, sounds in the repositories**: none are bundled in the installed set today (the scenes draw their glyphs from `lib/icons.scn`). Keep it that way or add their licences.
- [ ] **The URLs.** `.gitmodules` use relative URLs (`../limen.git`): they work once all eight are public under one organisation. `PKGBUILD`'s `git+https://github.com/VictiDE/...` is the same assumption.
- [ ] **Contact and security policy** (`SECURITY.md`), `CONTRIBUTING.md`, a CI that runs `just check`, and a decision on the name of the PAM service file (`/etc/pam.d/victi-lock` includes `login`; document it).
- [ ] Remove or move to a private place: documents and scripts that name the developers' machines (the test machine in `README.md`, `docs/trying.md`, `docs/architecture.md`, `docs/milestones/`).
