# VictiDE in the Arch User Repository

Three AUR packages, each a split recipe that makes the same packages:

| AUR package (pkgbase) | Built from | Packages it makes | Directory here |
|---|---|---|---|
| `victi` | the tag `vX.Y.Z` of each of the nine repositories, as GitHub's tag tarballs | `limen` `limen-protocols` `metator` `scaena` `victi-shell` `victi-greeter` `victi-portal` `victi-config` `victi-session` `victi-settings` `victi` | [victi/](victi/) |
| `victi-git` | the tip of `main` of each repository (git) | the same, as `NAME-git` | [victi-git/](victi-git/) |
| `victi-bin` | the packages the release workflow built from the tags, attached to the GitHub release of victi-session | the same, as `NAME-bin` | [victi-bin/](victi-bin/) |

`victi` is the meta package: it depends on every part (but the optional login screen, `victi-greeter`) at the same version and on what a session needs, so `yay -S victi` installs the desktop. It replaces, provides and conflicts with `victide`, the name of the meta package up to 0.2.4 (release.md, "Upgrading from 0.2.4"). `victi-bin` and `victi-git` do the same with their own names: each `NAME-git` / `NAME-bin` provides `NAME=VERSION` and conflicts with `NAME`; the meta packages also provide and conflict with `victide`.

Each directory is what its AUR repository holds: `PKGBUILD`, `.SRCINFO` and `victi-greeter.install`. The release checklist (../release.md) says when and how they are pushed. Nothing here has been published.

| File | What it is |
|---|---|
| `victi/PKGBUILD` | **the recipe; edit this one** |
| `victi-git/PKGBUILD`, `victi-bin/PKGBUILD` | a header of their own (sources, sums, `pkgver()`, how a package is unpacked) and, below the line `---- generated from ../victi/PKGBUILD`, what `generate.py` makes from `victi/PKGBUILD` |
| `generate.py` | writes the generated parts (`--check`: are they current) |
| `update-sums.sh` | the sums: of the nine tag tarballs, made locally and compared with GitHub's (`--remote`); of the `-bin` packages from the release's `SHA256SUMS` (`--bin`); regenerates `.SRCINFO` |
| `check.sh` | before a push: generated parts and `.SRCINFO` current, pkgver = VERSION, sums filled (`--release`, `--bin`), namcap |
| `*/.SRCINFO` | `makepkg --printsrcinfo` of the PKGBUILD beside it |

## Names

Checked on 2026-12-06, read-only: the AUR's RPC (`/rpc/v5/info` for every name below with no suffix, `-git` and `-bin`, and `/rpc/v5/search?by=provides` for each) knows none of `victi victide limen limen-protocols metator scaena victi-shell victi-greeter victi-portal victi-config victi-session victi-settings`, and the official repositories (`pacman -Si`) have none of them. No clash. Look again just before the first push (release.md, step 12).

## Sources and their sums

**Chosen: GitHub's tag tarballs** (`https://github.com/VictiDE/REPO/archive/refs/tags/vX.Y.Z.tar.gz`, nine of them), checked by sha256.

- They are made by GitHub from the tags, not by the maintainer: anyone can see that the AUR builds exactly the tagged commits. This is what Arch's own packages and most AUR recipes do.
- The sums are known **before** anything is published: `update-sums.sh` makes each tarball the way GitHub does, `git archive --format=tar --prefix=REPO-X.Y.Z/ vX.Y.Z` (with `export-subst`, which fills `.git_archival.txt` with the commit and the tag, as GitHub does) compressed with `gzip -cn` (GNU gzip at level 6, no name, no time), and writes the nine sums into the recipe. That has to run on Linux: macOS's gzip writes other bytes.
- Once the repositories are public and tagged, `update-sums.sh --remote` downloads what GitHub serves and compares, before the recipe goes to the AUR: the same bytes, or the same tar with other compression (then `--accept-remote` writes GitHub's sums, the contents being proven equal), or other contents (stop). The release workflow does the same check on every release.

**The known caveats of GitHub's archives** (GitHub's documentation, "Downloading source code archives", read 2026-12-06):

- They are made on request and cached; *the exact compression settings may change over time*, with *at least six months' notice*. GitHub changed its compression once (January 2023, git's own gzip instead of `gzip -n`), broke many sums, and reverted. A change would break the recipe's sums but not its contents: `update-sums.sh --remote` tells the two apart.
- A tag that moves gives other contents. A second tag on the same commit can change `.git_archival.txt` (`describe-name`). A renamed repository changes the top folder. Hence the rules in release.md: published tags never move, no second tag on a released commit, fix forward.
- The repositories must be public (they are private now): until then nobody, the AUR and the workflow included, can download the tarballs.

**The alternative: one tarball attached to the release.** `../make-source-tarball.sh --out dist/` makes `victide-X.Y.Z.tar.zst`, all nine trees side by side, reproducibly (sorted, owner 0, the commit's time, fixed zstd settings), with its `.sha256`. Attached to the GitHub release of victi-session, its bytes never change (release assets are stored, not generated), its sum is known before the upload, and it is one download instead of nine. Its costs: it is made by the maintainer, not derived by GitHub from the tags (anyone can remake it with the script and compare, but few will), it needs the release to exist before the AUR recipe works, and its tree has no `.git_archival.txt` filled per part (the programs read `REVISIONS` instead). To switch: `source=("victide-$_version.tar.zst::https://github.com/VictiDE/victi-session/releases/download/v$_version/victide-$_version.tar.zst")`, no `noextract`, `_unpack` moving `victide-$_version/*` up into `$srcdir`, and its sum from the `.sha256`. Take it if `update-sums.sh --remote` ever finds GitHub's tarballs unstable.

## The build

- `prepare()` unpacks the nine tarballs side by side under `$srcdir` (the parts find each other at `../NAME`), records the commit of each (from `.git_archival.txt`) in `$srcdir/REVISIONS`, puts `victi-session/packaging/arch/locks/*.lock` in place for the parts without a lock of their own (victi-config, limen-protocols), and runs `cargo fetch --locked --target <host>` for every crate. A lock that does not hold stops the build there (release.md, step 2). victi-git fetches what a lock lacks, with a warning.
- `build()` runs offline: `--frozen` for every cargo command (`VICTI_CARGO_FLAGS`), one target directory, `just layout=side build` and `install` into a staging tree, victi-settings beside it, and the third-party notices (`../third-party-notices.py`, licences/README.md). The gate below ran it in a network namespace without network (`../arch/offline.sh`: loopback up, since scaena's cover test serves itself on 127.0.0.1).
- `check()` runs what needs no GPU, no compositor, no session bus and no network: `dev/set-version --check` (one version everywhere, and the recipe's), the unit and integration tests of every crate (`cargo test --release --frozen`, 4 threads; limen's and scaena's render with lavapipe in process, hence `checkdepends=(vulkan-swrast vulkan-icd-loader)`), and `scaena --check` of every scene. victi-lock's two tests of the system's real PAM are made to skip (`VICTI_LOCK_PAM_SERVICE` names no service): they type a wrong password for the user who builds, which is no business of a package build, and fail in containers and user namespaces. limen's two idle tests (wake-ups counted over ten seconds) are skipped too: on a loaded build host one failed (7 wake-ups at rest where it allows fewer) while it had passed in the run before; they are measures of the machine as much as of limen and stay in `just check`. It takes long: 43 minutes on the build host under a load of 30 with 4 jobs (the tests' own builds are most of it). **Not run, and said so in the recipe:** the end-to-end scenarios of victi-session (the whole session on limen's headless backend) and each repository's `tests/e2e`, which need a running session. `makepkg --nocheck`, or `!check` in makepkg.conf's `BUILDENV`, skips it all.
- `package_*()` take their files from the staging tree; the split follows packaging/README.md. Each package gets `/usr/share/licenses/NAME/` (LICENSE, `THIRD-PARTY-PROGRAM.txt` per program) and `/usr/share/doc/NAME/` (README, docs, `REVISION`).
- `options=(!lto !debug)`: `!lto` is kept from the first recipe: makepkg's `lto` adds `-flto=auto` to the C and C++ the crates compile (the Luau interpreter), whose static archives then hold GCC's LTO bytecode, which rustc's link of a Rust program does not reliably handle (the usual reason Rust packages with C parts turn it off; not re-tested with it on); debug packages of ten Rust programs would double the build and the download, and bug reports go by `victi-session --version --all`.
- **Scriptlets**: only `victi-greeter.install`, which prints the manual steps to set up greetd after install and, after an upgrade, a note when `/etc/greetd/config.toml` (read only) predates `systemd-cat`. No network, nothing written, nothing in a home directory. The rest is pacman's hooks: sysusers and tmpfiles (systemd), the desktop and MIME databases.
- **Reproducibility.** makepkg sets `SOURCE_DATE_EPOCH` (the release workflow sets it to the tag's commit time) and clamps the files' times to it; no program embeds a build time (their stamp is the version and the commit); `--remap-path-prefix` (Rust) and `-ffile-prefix-map` (C, C++) turn `$srcdir` into `/build` and the crate registry into `/cargo`; `verify.sh` fails on any `/home/`, `/Users/`, `/build/src`, `makepkg` or `victi-pkg` string in an installed file, and the gate below looked with `strings` for the build directories themselves.

## Dependencies

Audited on the packages of the gate (below): for every ELF file, `readelf -d` NEEDED, each library's owner on an up-to-date Arch (`pacman -Qqo`), against the package's `depends`; and the names of libraries in the binaries' strings, for what is opened at run time.

- Linked, and in `depends`: glibc; libgcc and libstdc++ through `gcc-libs` (Arch has split them out; `gcc-libs` depends on both and keeps the recipe valid on systems before the split); libinput, seatd (libseat), systemd-libs (libudev), mesa (libgbm), libxkbcommon, wayland (limen); libxkbcommon and pam (metator, scaena, victi-shell, victi-greeter, victi-settings: scaena's lock and polkit parts link libpam); libpipewire, mesa, libxkbcommon, pam (victi-portal). The audit found three missing and they were added: victi-portal's `libpipewire`, `libxkbcommon`, `pam`, and victi-settings' `pam`.
- Opened at run time, so in `depends` though no ELF names them: Vulkan through `vulkan-icd-loader` and a `vulkan-driver` (wgpu), fontconfig (scaena's text), libglvnd (scaena's EGL, `khronos-egl` loaded at run time), wayland's client library (the shell parts), xkeyboard-config (keymaps), polkit (the agent).
- Started as programs: dbus, systemd (`systemctl --user`, `systemd-cat`), util-linux, greetd (greeter), xdg-desktop-portal(-gtk), pipewire; `foot`, `xwayland-satellite`, wireplumber, pipewire-pulse, xdg-utils, inter-font in the meta package `victi` (the default session's terminal, X11, sound, links, font); the rest are optdepends with their reason.
- `libnvidia-ml.so.1` appears in the strings of the scaena-based programs: scaena's system statistics (`src/platform/sysstats.rs`) open NVIDIA's management library for the GPU figures only if it is installed; optional, not a dependency.
- `makedepends`: the toolchain (cargo, clang for bindgen, just, python for the notices) and the libraries the crates link or probe with pkg-config at build time. `checkdepends`: lavapipe (`vulkan-swrast`) and the loader.

## namcap

The verdict on every warning of `namcap` 3.6 on the three recipes and the eleven packages of the gate:

| Warning | Where | Verdict |
|---|---|---|
| `Split PKGBUILD needs additional makedepends [...]` (E) | all three recipes | false positive: namcap wants every split package's runtime depends in `makedepends`, which would install foot, greetd, xwayland-satellite and the rest to build; known namcap behaviour for split PKGBUILDs |
| `Reference to x86_64 should be changed to $CARCH` | victi-bin | intended: the `_pkgs` list names each package's own architecture (two are `any`) |
| `Unused shared library '/usr/lib64/ld-linux-x86-64.so.2'` | every program | false positive: Rust links the dynamic loader explicitly; normal for Rust packages |
| `Dependency libgcc/libstdc++ detected and implicitly satisfied` | every program | fine: satisfied through `gcc-libs` (above) |
| `Dependency libpipewire, pam, libxkbcommon detected and implicitly satisfied` | victi-portal, victi-settings (first run) | **fixed**: added to `depends` |
| `Dependency included, but may not be needed` for Vulkan, fontconfig, wayland, libglvnd, xkeyboard-config, polkit, inter-font | the programs | needed: opened or used at run time (above); namcap sees only NEEDED |
| `... may not be needed` for dbus, systemd, util-linux, greetd, pipewire, xdg-desktop-portal(-gtk) | victi-session, victi-shell, victi-greeter, victi-portal | needed: started or talked to as programs and services |
| `... may not be needed` for the other VictiDE packages | metator, victi-shell, victi-greeter, victi-portal, victi-session, victi-settings, victi | needed: scenes, settings and programs of each other, at the same version (packaging/README.md) |
| `Dependency hicolor-icon-theme detected and implicitly satisfied but optional` | victi-settings | fine: the icon theme's folders; every desktop has it |
| `.INSTALL file runs a command (systemd-sysusers / systemd-tmpfiles) provided by hooks` | victi-greeter | false positive: the scriptlet only prints these names in its instructions; it runs nothing |

## The gate (2026-12-06)

Built on the build host (Arch-based, x86_64) with `makepkg` from local tarballs of the nine mains (0.3.0-dev, the work branches on top; made as GitHub would, `git archive | gzip -n`, sums filled by `update-sums.sh --tarballs`), Arch's default makepkg.conf (not the host's `-march=native`), `CARGO_BUILD_JOBS=4`, `nice -n 19`: `makepkg --nobuild` (sums, `prepare()`, `cargo fetch --locked`) online, then build, check and package under `../arch/offline.sh` (no network). Nothing was installed.

- `build()`: 43 minutes. `check()`: 110 test suites, 3239 passed, 25 ignored (GPU-only and benchmarks, each says why), 23 scenes checked. Its first runs found what is now in the recipe: victi-lock's real-PAM test fails without a password database to ask (namespace), scaena's cover test needs loopback (hence `offline.sh` instead of a bare `unshare --net`), and limen's idle wake-up count failed once under load (now skipped); the last run's only failure was that one, before the skip.
- `package()`: eleven packages (limen 5.2M, limen-protocols 108K, metator 13M, scaena 11M, victi-shell 36M, victi-greeter 11M, victi-portal 12M, victi-config 868K, victi-session 872K, victi-settings 12M, victi 32K), every file owned by root.
- `../arch/verify.sh`: passes (no file in two packages, no host path in any file, every scene and import installed, versions, revisions, `--version` of the twelve programs, desktop files, units, PAM file).
- `strings` over every installed file for the build and home directories: nothing but random bytes inside a PNG.
- `check.sh`: ready (generated parts, `.SRCINFO`, pkgver, namcap as above). `dev/set-version --check`: 58 places in 35 files agree.

victi-git and victi-bin were not built: their recipes are generated from this one and were checked with `makepkg --printsrcinfo` and namcap; victi-bin needs the workflow's packages, which exist only after a release.

## When a branch adds files

The recipe lists what each package takes from the staging tree (`_take`), so a new installed file must be added to `victi/PKGBUILD`, then `python3 generate.py` (victi-git, victi-bin), and to `../arch/verify.sh` where it checks programs or scene folders; then `just package-arch` and `verify.sh`. The branch of work (victi-session, victi-shell, victi-config, victi-settings) does this for `packaging/arch/PKGBUILD`, which no longer exists: when it merges, take its hunks into `victi/PKGBUILD` instead (`victi-session/look` in `_crates` and `_check_crates`; `_take usr/share/victi/looks` in `package_victi-shell`; `_take usr/bin/victi-look usr/share/mime/packages/victi-look.xml usr/share/applications/victi-look-install.desktop` and the notice `victi-session-look` in `package_victi-session`), keep its `arch/locks/victi-session-look.lock` only if `look/Cargo.lock` does not hold, run `generate.py`, `update-sums.sh`/`.SRCINFO`, and rerun the gate. `shared-mime-info`'s and `desktop-file-utils`' pacman hooks update the databases; no scriptlet is needed.
