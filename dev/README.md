# dev/: tools for the people who write VictiDE

- `setup.sh`: clones the repositories side by side.
- `remote`: builds and tests on a Linux machine from one that cannot build Wayland code. A name given twice is copied once, from the last spec (so `--with victi-config-x:victi-config` replaces main's copy), and files are compared by content and written with a fresh time, so Cargo rebuilds what changed (`test_remote.py`).
- `try.sh`: the session as a window of the desktop you are in.
- `set-version`, `test_set_version.py`: VictiDE's one version (below).
- `e2e-all`: every suite (`just check`, the end-to-end suites, the shell's `run.py` in each mode) with the variables naming the binaries set (below).

## Every suite

The suites that run limen (metator's `e2e`, scaena's, victi-lock's and victi-greeter's `e2e`, Settings' `e2e`, victi-portal's, the scenarios) find the binaries through variables (`VICTI_LIMEN`, `LIMEN_BIN`, `VICTI_METATOR`, `VICTI_SCENES`, `VICTI_LOOK_BIN`, ...). Without them a test does not fail: it skips, says `SKIPPED <test>: <why>` on the terminal (past the harness's capture), and the test process ends with `SKIPPED: N test(s) of TARGET: <why>`. `dev/e2e-all` builds the release binaries, sets every variable, sets `VICTI_TEST_STRICT=1` (a skip for an unset variable then fails), runs `just check` (formatting, clippy, every part's tests, limen's whole suite), each end-to-end suite and victi-shell's `tests/e2e/run.py` in each of its modes (`shell`: one check is one test, a part a mode skips says `SKIPPED: WHAT: WHY`, two hours and more on software Vulkan), and prints `NAME ran N: passed P, failed F, skipped S` per suite:

```sh
dev/e2e-all                      # all of them; logs in $TMPDIR/victi-e2e-all.*
dev/e2e-all --only lock,settings # some
dev/e2e-all --only shell         # the shell's run.py, every mode
dev/e2e-all --no-build           # the binaries as they are
```

What each of victi-shell's modes covers: victi-shell's README; the scenes' check (`tests/check.sh`) runs within `just check`.

## One version

VictiDE has one version, `X.Y.Z`, and every crate of the nine repositories carries it. The source of truth is `VERSION` at the top of victi-session: `0.3.0-dev` while 0.3.0 is being made, `0.3.0` for the release, then `0.3.1-dev`. A pre-release (`-dev`, `-rc.1`: lower-case letters, digits and dots, starting with a letter) sorts before its release for Cargo, for pacman (`0.3.0dev`, the hyphen dropped: `vercmp` puts it after 0.2.4 and before 0.3.0) and for RPM (`0.3.0~dev`).

```sh
dev/set-version 0.3.0          # write it everywhere (and VERSION)
dev/set-version --check        # every place that disagrees with VERSION; status 1 if any
dev/set-version --check --release   # and every repository at the tag v0.3.0 (a release build)
dev/set-version --show --form arch  # 0.3.0dev (also rpm, void, gentoo, tag)
dev/set-version --tags         # the release's tag in each repository, and the command to make it
```

`set-version` works on the repositories side by side (`--root DIR`, default the directory above victi-session; `--repo NAME=PATH` for one elsewhere, such as a worktree). What it writes and checks:

- every crate's `Cargo.toml`: `[package] version` (or `[workspace.package]`), and a path dependency on one of our crates that also names a version;
- every `Cargo.lock` beside a crate and `packaging/arch/locks/*.lock`: the `[[package]]` entries of our own crates only (those without `source`, and not vendored ones), edited as text, so a merge with someone else's lock changes conflicts in a version line at most;
- `packaging/aur/victi/PKGBUILD` and `packaging/aur/victi-bin/PKGBUILD` (`_version`, `pkgver`; `victi-git` takes its pkgver from `VERSION` when it builds), `fedora/victide.spec` (`vd_version`, `rpm_version`), `nix/flake.nix`; their `.SRCINFO` follows with `packaging/aur/update-sums.sh` (packaging/release.md);
- `packaging/gentoo/CATEGORY/NAME/NAME-VERSION.ebuild`, the release ebuild of each package: its `VICTI_VERSION` line (the tag's form) and its file name, which is Portage's form of the version (`--show --form gentoo`: `0.3.1`, `0.3.1_rc1`, `0.3.0_pre` for `0.3.0-dev`); the file is renamed (add the old and the new name to the commit). The `-9999` ebuilds carry no version;
- `packaging/arch/install-victi.sh`: `release_version`, the release the installer attached to a GitHub release installs by default;
- `packaging/CHANGELOG.md`: its first `## ` heading is `## Unreleased` for a pre-release and `## X.Y.Z (DATE)` for a release; setting a release dates the Unreleased section, setting the next pre-release opens a new one.
- the release key's fingerprint, on the line `Release key fingerprint: `...`` of `README.md`, `docs/manual/03-installing.md`, `packaging/release.md` and `packaging/keys/README.md`: the one in `packaging/keys/victide-release.fpr`, or `none yet` while there is no key. It checks that `packaging/keys/victide-release.asc` is one public key (never anything secret) whose fingerprint, computed from the file without gpg, is that one, and that no other fingerprint appears in those documents; `--check` fails for a release version (no `-PRE`) while `packaging/keys/` holds no key (packaging/release.md, "The release key").

`--check` is part of `just check` and of the Arch package's `check()`, so nothing is built with mixed numbers. It also checks that every program crate has `src/victi_version.rs` and `build.rs` identical to victi-session's `launcher/src/victi_version.rs` and `launcher/build.rs`, that every crate with a binary is one it knows, and that every repository has `.git_archival.txt` with its `export-subst` line in `.gitattributes`. `make-source-tarball.sh` names the tarball after `VERSION`.

The protocol numbers (window management's revision, the materials version, metator's IPC version, the file and tag formats, the scene language) are not the product version and move on their own: the manual's chapter 9, "Versions".

## What the programs say

Every program prints `NAME X.Y.Z (VictiDE X.Y.Z, REVISION)` for `--version`: X.Y.Z its crate's version, which is VictiDE's, and REVISION the short commit (7 characters) of its repository at build time, with `-dirty` when the tree had uncommitted changes, or `unknown`. scaena adds its own two numbers: `scaena 0.3.0 (VictiDE 0.3.0, 1a2b3c4) · pleamar-compatible 0.8.0-exp.63 · language 0.15 + victi 3` (its `victi/architecture.md`, "Versions"); in pleamar compatibility mode it keeps upstream's `pleamar 0.8.0-exp.63 · language 0.14`.

It comes from one file, `src/victi_version.rs`, the same in every program crate (as `sockpath.rs` is), and `build.rs`, the same few lines in each, which calls its `build_script()`. The build script takes the revision from the first of: `VICTI_REVISION` (one revision, for a build of one repository); the file `VICTI_REVISIONS` names (`REPO COMMIT` lines; the PKGBUILD writes one and sets it, so the packages say the commit they were built from and not `-dirty` after `prepare()` copied lock files in); `.git_archival.txt` of the repository as `git archive` fills it in (a tag's tarball from GitHub, the source tarball); a `REVISIONS` file above the crate (the source tarball's); git; else `unknown`. **For the AUR and the `-bin` packages built from tag tarballs, nothing has to be passed**: each tarball's `.git_archival.txt` holds its commit (`node:`) and its tag (`describe-name:`), which `set-version --check --release` reads when there is no git.

The program also carries a stamp of its build in an ELF section of its own (`victi_stamp`), which `victi_version::read_stamps` reads without running the program, also through `/proc/PID/exe` of a running program whose file an upgrade replaced. `victi-session --version --all` prints every part's installed build and the builds running, and says to restart the session when they differ; Settings' About page shows the same. Attach its output to bug reports.

## Adding a crate

A new crate in any of the nine repositories:

1. Its `version` is VictiDE's: write any version and run `dev/set-version $(cat VERSION)`, or copy it from a neighbour.
2. If it builds a program: copy `launcher/src/victi_version.rs` to its `src/` and `launcher/build.rs` beside its `Cargo.toml`; declare the module as the others do (`#[rustfmt::skip] mod victi_version;`, `#[path = "../victi_version.rs"]` from `src/bin/`); answer `--version` with `victi_version::line("NAME")`; add a `tests/version.rs` like the others'; and add the crate to `PROGRAMS` in `dev/set-version` (a test tool that is no program of VictiDE's goes to `NOT_PROGRAMS`). If it is installed, add it to `PARTS` in `victi_version.rs` (in every copy) and to the list in `packaging/arch/verify.sh`.
3. Commit its `Cargo.lock`; `dev/set-version --check` then covers it.

Merging a branch that touches versions: take the version lines of the side that agrees with `VERSION` and run `dev/set-version --check`. Merging an upstream pleamar release into scaena: keep scaena's `Cargo.toml` version and set `compat::PLEAMAR_VERSION` to the release's (scaena's `victi/architecture.md`, "Versions"). Changing `victi_version.rs` or `build.rs`: change victi-session's copy and copy it to every program crate (`dev/set-version --check` lists the ones that differ).
