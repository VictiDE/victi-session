# Packaging VictiDE

VictiDE is nine repositories (`limen`, `limen-protocols`, `metator`, `scaena`, `victi-shell`, `victi-portal`, `victi-config`, `victi-session`, `victi-settings`) that build against each other **by relative path** (`../limen-protocols`); a release is the same tag `vX.Y.Z` in all nine. So the unit of packaging is one source tree with all nine side by side, built once and split into packages. Everything here starts from that.

| What | Where |
|---|---|
| Arch Linux: the installer attached to every release, and the script that puts a release's files together and signs them | [arch/install-victi.sh](arch/install-victi.sh), [arch/release-assets.sh](arch/release-assets.sh) |
| The release key (public): where it lives, who reads it | [keys/](keys/README.md) |
| Arch Linux / AUR: the recipes `victi` (tag tarballs), `victi-git`, `victi-bin`, sums, checks | [aur/](aur/) |
| Arch Linux: local builds of the recipe, verification, smoke test, lock files | [arch/](arch/) |
| The release workflow (a file, not active): the packages and the release's files | [ci/release.yml](ci/release.yml) |
| Licences, third-party notices, assets' provenance | [licences/](licences/) |
| Void Linux: xbps-src template (experimental: built, not yet installed on Void), dependency map, rootless builds | [void/](void/README.md) |
| Gentoo: an overlay (new, little tested: built in a stage3, not yet installed on Gentoo), USE flags for elogind and systemd, dependency map, rootless builds | [gentoo/](gentoo/README.md) |
| Fedora: spec skeleton (not built) | [fedora/victide.spec](fedora/victide.spec) |
| Nix: flake skeleton (not tested) | [nix/flake.nix](nix/flake.nix) |
| One source tarball of the working set | [make-source-tarball.sh](make-source-tarball.sh) |
| Versions, the release procedure, yanking, upgrading from 0.2.4 | [release.md](release.md) |
| What changed in each release; upgrading from 0.1.0 | [CHANGELOG.md](CHANGELOG.md), [UPGRADE-0.2.0.md](UPGRADE-0.2.0.md) |
| Third-party notices and a GPL-3.0 compatibility report of the crates | [third-party-notices.py](third-party-notices.py) |

## Arch Linux

```
just package-arch                 # from victi-session, with the other repositories next to it
just layout=repos package-arch    # from the submodules in repos/ (git submodule update --init)
just package-arch -s              # makepkg's own options pass through: -s installs build dependencies (needs sudo)
```

`arch/build-local.sh` builds the AUR recipe `aur/victi/PKGBUILD` from the repositories on this machine: it makes each one's tarball with `git archive HEAD` (layout `side`: the checkouts next to victi-session; `repos`: the submodules, with victi-settings from next to it) under the name the recipe downloads from GitHub, fills a copy of the recipe's sums (`aur/update-sums.sh --into`) and runs `makepkg` there (`arch/build/pkg/`, packages in `arch/build/`). Nothing is tagged and the tracked recipe is not changed. The recipes, their sources and sums, `check()`, the dependency audit and namcap's verdicts: [aur/README.md](aur/README.md).

Packages (one `pkgbase=victi`): `limen`, `limen-protocols` (the protocol XML, MIT), `metator`, `scaena` (BSD-3-Clause), `victi-shell` (supervisor, scenes, the wallpapers in `/usr/share/victi/wallpapers`, `victi-lock`, `/etc/pam.d/victi-lock`), `victi-greeter` (the greetd login screen: `victi-greeter`, `victi-greeter-session`, its scene, sysusers/tmpfiles snippets, the greetd config as an example in `/usr/share/victi/greeter/`; optional, not in the meta package's dependencies, and it enables and configures nothing: its install message prints the steps), `victi-portal`, `victi-config` (`/usr/share/victi/defaults`), `victi-session` (launcher, `victi.desktop`, `victi-session.target`, the compat folder), `victi-settings` (the settings window: binary, `scenes/settings/`, desktop entry, icon) and the meta package `victi` (called `victide` up to 0.2.4; it replaces that one), which depends on all of them and on what a session needs (xwayland-satellite, foot, Inter, PipeWire, portals, polkit, a Vulkan driver). Files are exactly what `just install /usr` (and victi-settings's `install.sh`) put there, taken from a staging tree; victi-shell takes its own scene directories, victi-portal its dialogs' `scenes/portal/`, victi-settings `scenes/settings/`. The packages add licences and third-party notices (`/usr/share/licenses/PKG`), READMEs, docs and `/usr/share/doc/PKG/REVISION` (the commit built, from the tarball's `.git_archival.txt`; `victi` has `REVISIONS` of all in `/usr/share/doc/victi/`, and a link to it where 0.2.4 had it, `/usr/share/doc/victide/REVISIONS`). The version is victi-session's `VERSION` (`pkgver` its pacman form, `0.3.0dev` for `0.3.0-dev`; ../dev/README.md): `check()` runs `dev/set-version --check` and fails when a crate, a lock file or the recipe says another, and every program's `--version` names the commit of its package's `REVISION` (the build reads them from `$srcdir/REVISIONS`, `VICTI_REVISIONS`), which `verify.sh` checks. Every dependency between VictiDE packages is on the same version (`limen=$pkgver`): limen and metator speak a protocol that changes between versions, so they are installed and upgraded together. `victi-git` and `victi-bin` build the same packages as `NAME-git` and `NAME-bin`.

**How people install them**: from the GitHub release of victi-session, which carries the packages, `SHA256SUMS`, their signatures by the release key ([keys/](keys/README.md)) and `arch/install-victi.sh` stamped with the release's version and carrying that key. The installer checks the system (Arch-family, x86_64, pacman, not root), checks `SHA256SUMS.sig` with `gpgv` against the key it carries, downloads the packages into a private temporary directory, checks every one against `SHA256SUMS` and installs them all with one `sudo pacman -U` (the manual's chapter 3; `--dry-run`, `--dir`, `--download-only`, `--uninstall`). `arch/release-assets.sh PKGDIR OUTDIR` puts exactly those files together from a build and signs them (`gpg --detach-sign`, the maintainer's key), with the installer's own list of packages and its own check (release.md, section D); `arch/test-install-victi.sh` tests both without root or network, with throw-away keys of its own (in `just check`). VictiDE is not in the AUR yet: the recipes in `aur/` stay ready for it.

Checking a build, without installing anything: `arch/verify.sh DIR` (no file in two packages, no host paths in files, desktop files, units, D-Bus service and PAM file valid, scenes where the programs look and in the right package, same-version dependencies, REVISION files, `namcap`), and the smoke test `arch/smoke-test.sh ROOT`, which runs the whole session from the extracted packages on limen's headless backend: the bar, a tiled `foot` with a frame, the launcher, the screenshot tool, victi-settings, metator's socket, `victi-config check` of the defaults.

Lock files: `prepare()` fetches every crate with `--locked` so that `build()` and `check()` run offline (`--frozen`). `arch/locks/` holds a `Cargo.lock` for each program whose own is missing (`victi-config`, `limen-protocols`), written by `arch/update-locks.sh`; a part whose own lock no longer holds for the others' mains is fixed in that part's repository (release.md, step 2).

### Looks in the packages

The packages (`install-victi.sh`; `yay -S victi`, `victi-git` or `victi-bin` once VictiDE is in the AUR) install every look they carry into `/usr/share/victi/looks/ID/`, where Settings > Appearance > Look and `victi-look list` find them:

| Look | Package | What it is |
|---|---|---|
| `victi` (the default), `victi-classic`, and any other folder of victi-shell's `looks/` | `victi-shell` | VictiDE's own styles: no logic, applied without a question |
| `vitreus` | `victi-session` | [Vitreus](https://github.com/natepayn3/Vitreus) by natepayn3 (MIT), a third-party shell run in scaena's pleamar compatibility mode, with VictiDE's patches (`looks/vitreus/`, [../docs/look-vitreus.md](../docs/look-vitreus.md)) |

- **Nothing is applied by installing.** The look in use stays `victi` until a person chooses another. Vitreus runs its own programs with that person's rights and reaches the network, so applying it shows what it asks and needs their consent, once per person: the package records no approval for anyone (`victi-look install --system` never does; approvals are each person's, `~/.local/state/victi/look-approvals.toml`).
- **Upgrades (and downgrades) of the package.** A build of Vitreus that asks for no more than the one a person allowed (no program, service, own program or optional program added, no network or settings access newly asked) is carried over: their next session applies it and records the carry in their own approvals file. One that asks for more is not run: that session starts with VictiDE's own shell and tells them once, with a notification whose button opens Settings, Appearance, where Vitreus's card says what was added; allowing it there (or `victi-look approve vitreus`) applies it again. An approval recorded before 0.3.0 (by a VictiDE that did not keep settings access and optional programs) cannot be compared with a build that asks for them: allowed again once, the same way (docs/looks.md, §4). A package that removes the look: the next session uses VictiDE's own shell and says so once.
- **What Vitreus uses is optional.** None of its programs is a dependency of VictiDE: they are `optdepends` of `victi-session`, each marked "for the Vitreus look"; `victi-look info vitreus` names the ones missing on a machine and what stops working without each.
- **A copy of your own wins.** A look installed earlier from a `.victilook` file (`~/.local/share/victi/looks/vitreus/`) is used instead of the system's of the same id, also after the package brought a newer one. `victi-look list` says so under that look ("yours is the one used; the system has vitreus VERSION"); `victi-look remove vitreus` (with another look applied) takes yours away and the system's is then the one listed.
- **How it is built.** The recipe fetches upstream's repository as a declared source at the commit `looks/vitreus/upstream.toml` pins; `build()` makes the look offline with `looks/vitreus/build.sh --source` (which checks the tree's sha256 against the pin and runs nothing of upstream's), verifies it and unpacks it into the staging tree with the `victi-look` just built. Its licence and notice are in `/usr/share/licenses/victi-session/vitreus/`. `aur/generate.py` writes the pin, the look's version and the sum of its recipe into the recipe and refuses a recipe that changed under the same version: [aur/README.md](aur/README.md), "The look vitreus".

## What VictiDE needs, in no distribution's terms

**To build**

- Rust >= 1.91 with cargo (edition 2024; the newest MSRV among the dependencies is 1.91). The build needs the network once to fetch crates, or a vendor directory.
- A C and a C++ compiler (the Luau interpreter is built from source), `clang`/libclang (bindgen for PipeWire), `pkg-config`, `python3` (the notice script and `dev/set-version`), `just` (how `build` and `install` are written; plain `cargo build --release` in each part and `install` do the same).
- Development files of: libwayland-client, libxkbcommon, libinput, libdrm, libgbm (Mesa), libseat, libudev, libpipewire-0.3 (and libspa), libpam.

**To run a session**

- Linux with systemd, or another init system (runit, OpenRC, s6, dinit) with elogind or seatd. With systemd, its user manager gives the session target, the portal unit and autostart; without it the launcher starts a session bus when none answers and runs the XDG autostart entries itself, and what needs a login manager (power, lock before sleep, the lock hint) needs elogind. One build serves all: every part finds the system at run time, through victi-init. What a package for such a system ships: [docs/init-systems.md](../docs/init-systems.md), "For packagers of systems without systemd".
- A Vulkan 1.3 driver with dma-buf and DRM-format-modifier support and the Vulkan loader (Mesa radv/anv/nvk, or NVIDIA proprietary; lavapipe for headless runs and tests); Mesa EGL/GLES (scaena's fall-back for cards whose Vulkan driver names no modifiers); libgbm.
- libwayland, libxkbcommon, libinput, libseat; PAM (`pam_unix` through the `login` service for the lock).
- PipeWire (screen sharing in the portal), WirePlumber and a PulseAudio-compatible server with `wpctl` and `pactl` (the bar's volume).
- `xdg-desktop-portal`, `xdg-desktop-portal-gtk` (file chooser and the rest, in `victi-portals.conf`).
- polkit (scaena is an authentication agent: `polkit-agent-helper-1`).
- `xwayland-satellite` and Xwayland (X11 programs; limen starts it on `--xwayland`).
- `foot` (the default terminal of `metator.toml` and `shell.toml`) and the Inter font (`victi.toml`, `font = "Inter"`).
- For the login screen only: greetd (and a VT it may use). `packaging/greetd/` has the scripts and the supervised procedure for its first run on a machine (check, configure, a trial on a spare VT next to the running display manager, the switch and the way back), and what was found about greetd 0.10 before it.
- Optional: NetworkManager (network module), UPower (battery), brightnessctl, xdg-utils (links in terminals).

**Where it installs** (`just install PREFIX`, `DESTDIR` honoured): `PREFIX/bin/{limen,metator,scaena,victi-shell,victi-lock,victi-greeter,victi-greeter-session,victi-config,victi-session,victi-look,victi-plugin}`, `PREFIX/lib/victi-portal`, `PREFIX/lib/victi/compat/bin/` (below), `PREFIX/share/victi/{scenes,wallpapers,defaults}` (`wallpapers/`: the three pictures victi-shell ships, `victi-tide.png` the default), `PREFIX/share/victi/looks/` (victi-shell's `looks/`: `victi`, `victi-classic`; and `vitreus` when its package was made first, below), `PREFIX/share/victi/plugins/` (victi-shell's `plugins/`, without their READMEs), the MIME types and desktop files that open a `.victilook` and a `.victiplugin` (`PREFIX/share/mime/packages/`, `PREFIX/share/applications/`), `PREFIX/share/wayland-sessions/victi.desktop`, `PREFIX/share/xdg-desktop-portal/`, `PREFIX/share/dbus-1/services/`, `PREFIX/lib/systemd/user/{victi-session.target,victi-portal.service}`, `PREFIX/lib/{sysusers.d,tmpfiles.d}/victi-greeter.conf`, `PREFIX/share/victi/greeter/greetd-config.toml` (an example; nothing goes to `/etc/greetd`), and `/etc/pam.d/victi-lock` (`PREFIX/etc/pam.d` for a prefix other than `/usr`). The programs find the scenes at `PREFIX/share/victi/scenes` relative to their own binary, then `/usr/share/victi/scenes`, so a relocated prefix works; the scenes are looked up through `VICTI_SCENES` first. Settings are per user, in `~/.config/victi/`; the defaults are built into the programs and installed under `share/victi/defaults` as files to copy.

## Generic: `just install`

```
cd victi-session            # with the other eight repositories next to it (dev/setup.sh clones them)
just build                  # cargo build --release in every part but victi-settings
sudo just install /usr      # or: DESTDIR=/tmp/stage just install /usr  (then package /tmp/stage)
```

**The look `vitreus`** is made from upstream's source, which no repository of VictiDE holds: `just look-vitreus` (after `just build`) clones the pinned commit, or takes a checkout of it (`just look-vitreus DIR`, no network), checks its tree's sha256, patches and packs it beside victi-look's binary; `just install` then unpacks that package into `PREFIX/share/victi/looks/vitreus/` as a system look (`VICTI_LOOK_VITREUS=FILE` names another package). Without it `just install` says the look was left out. The Arch recipes do exactly this with the source makepkg fetched. victi-settings is not one of the parts `just` builds: its own `install.sh` installs it.

`just uninstall /usr` removes what the manifest `PREFIX/share/victi/install-manifest` lists. Packagers: delete the manifest from the staging tree (its names are those of the installed system, `DESTDIR` is left out of them, but a package has its own list of files), add the licences and notices (`third-party-notices.py --crate DIR` for each program), and split by the table above. Set `CARGO_TARGET_DIR` to share one target directory between the parts (install follows it) and `VICTI_CARGO_FLAGS=--frozen` for offline builds.

### The compat folder (pleamar shells)

`just install` also puts `PREFIX/lib/victi/compat/bin/` in place: `victi-hypr` (victi-session's `compat/hypr`: `hyprctl` and Hyprland's two sockets answered from metator), a link `hyprctl` to it, and a link `pleamar` to `PREFIX/bin/scaena` (scaena turns on its pleamar compatibility mode when started by that name: scaena's `victi/compat.md`). **None of it is on PATH by default, and it must not be**: a person who also runs Hyprland, or upstream pleamar, must keep getting the real `hyprctl` and `pleamar`. A shell package for a pleamar shell (a "Look"; not built yet) puts the folder first on PATH for its own processes only, with what `scaena compat-env` prints (`PATH` and `HYPRLAND_INSTANCE_SIGNATURE`), starts `victi-hypr serve`, then the shell (`pleamar --autostart`). The Arch packages ship the folder in `victi-session`; the Fedora spec and the Nix flake do not build `compat/hypr` yet.

## Void Linux

[void/srcpkgs/victi/template](void/srcpkgs/victi/template) is an xbps-src template with the same eleven packages, generated from the Arch recipe by `aur/generate.py` (and its version by `dev/set-version`), so the two cannot drift apart. **Experimental**: it builds and its packages were checked against the Arch packages' contents, but no session has run on a Void installation yet. Void has no systemd: the packages leave out the systemd user units, the greeter's directories come from `make_dirs`, and a session's start still asks for `systemctl --user`, which is missing there (the launcher goes on without it). [void/README.md](void/README.md) has the dependency map Arch to Void, how to build (on Void, or without root on any Linux with `void/rootfs.sh`), the runit services a session needs, the release route and what void-packages requires.

## Gentoo

[gentoo/](gentoo/README.md) is an overlay (`victide`) with an ebuild for each of the same eleven packages, twice: `NAME-9999.ebuild` builds from git, `NAME-VERSION.ebuild` from the release's tag tarballs with the crates as a `CRATES` list. They are generated from the Arch recipe by `aur/generate.py` (`gentoo/gentoo.py` maps the dependencies; `dev/set-version` renames the release ebuilds with the version), so the three distributions stay in step. Portage has no split packages, so each part is built on its own, from the repositories it needs side by side, and takes its files from `just parts="..." install /usr`. The USE flags `elogind` (OpenRC's usual login manager) and `systemd` choose the dependencies and whether the systemd user units are installed; with OpenRC none is, and no OpenRC service of VictiDE's is needed. **New and little tested**: [gentoo/README.md](gentoo/README.md) says what was built and run in a Gentoo root file system, and what never was.

## Fedora

[fedora/victide.spec](fedora/victide.spec) is a skeleton: one source package with sub-packages (`victide-limen`, ...), built from the tarball with a vendor directory per program. Not built. Notes:

- **Behind the Arch recipe.** Its `%files` lists were written before looks and plugins and name none of what `just install` has added since: the built-in looks (`%{_datadir}/victi/looks/`), the plugins (`%{_datadir}/victi/plugins/`), `victi-look` and `victi-plugin` with their MIME types and desktop files, the compat folder (`%{_prefix}/lib/victi/compat/`), the greeter's programs and files, and the defaults of the files added since. It has no sub-package for victi-settings, does not build `compat/hypr` or `look` in its vendoring list, and does not make the look `vitreus` (`just look-vitreus DIR` with upstream's source as a second `Source`). The staging tree holds all but the last two; the lists and the split of `aur/victi/PKGBUILD` are the ones to copy.
- Rust >= 1.91 is needed; Fedora 44 and rawhide have it, earlier releases do not (use a COPR or `rustup`).
- `mesa-vulkan-drivers` instead of `vulkan-driver`; `foot`, `rsms-inter-fonts` and `xdg-desktop-portal-gtk` are in Fedora; check `xwayland-satellite` (build it if absent).
- No LTO or `-Cdebuginfo` needs; `%cargo_*` macros do not fit a tree of eight workspaces: call `cargo`/`just` directly with `--frozen`.
- `/etc/pam.d/victi-lock` is `%config(noreplace)`; the PAM `login` service is `/etc/pam.d/login` from util-linux as on Arch.
- The licence tag is a long `AND` list: take it from `cargo about` rather than by hand.

## Debian / Ubuntu

Not buildable from the distribution's archive today, for these reasons:

- **Rust too old.** The programs need Rust >= 1.91 (wgpu 30, notify-types, edition 2024). Debian 13 "trixie" has 1.85 and Ubuntu 24.04 LTS 1.75 (the `rustc-1.8x` packages go a little higher; check what is current); Debian packages Rust crates as `librust-*-dev` at older versions than the lock files pin, so the usual route (build against packaged crates) does not exist either: vendor the crates and build with `rustup` or a backport toolchain.
- **Mesa and Vulkan.** limen needs Vulkan 1.3 with `VK_EXT_image_drm_format_modifier`, `VK_EXT_external_memory_dma_buf`, `VK_EXT_queue_family_foreign` and (DRM) `VK_EXT_physical_device_drm`; the docs were written against Mesa 26.3. Ubuntu 24.04 ships Mesa 24.x, Debian 13 Mesa 25.0 (versions as of the time of writing, check): dma-buf import and the DRM backend will not work or are untested there; the headless backend on lavapipe should.
- **Build dependencies exist.** `libseat-dev`, `libinput-dev`, `libgbm-dev`, `libpipewire-0.3-dev`, `libspa-0.2-dev`, `libxkbcommon-dev`, `libwayland-dev`, `libdrm-dev`, `libudev-dev`, `libpam0g-dev`, `libclang-dev`, `g++`, `pkg-config`, `python3`, `just` (trixie and later) are available.
- `xwayland-satellite` is, as far as known, not in Debian 13 or Ubuntu 24.04 (build it); `foot` and `fonts-inter` are.
- A `debian/` directory would follow the split of the PKGBUILD: `limen`, `metator`, `scaena`, `victi-shell`, `victi-portal`, `victi-config`, `victi-session`, `victi` (meta), built by `dh_auto_build` calling `just`, `dh_auto_install` calling `just install /usr` with `DESTDIR=debian/tmp`, and `dh_install` lists copied from the `_take` lines of the PKGBUILD.

## NixOS

[nix/flake.nix](nix/flake.nix) assembles the side-by-side tree from the eight repositories as flake inputs and builds each program with `rustPlatform.buildRustPackage`, then `victi` with what `just install` adds, a NixOS module (`programs.victide.enable`) and a dev shell. **Untested**: there is no Nix on the build host. **Behind the Arch recipe**: it installs the built-in looks (`share/victi/looks`), but not the plugins (`share/victi/plugins`), `victi-look` and `victi-plugin` (the crate `victi-session/look`) with their MIME types and desktop files, the compat folder and `victi-hypr`, the greeter, victi-settings, or the look `vitreus`; and its scene files are chosen by extension, where `just install` takes everything a scene folder holds. The lock files of `metator`, `victi-shell/supervisor` and `victi-config` need the files of `arch/locks/` (the flake says where).

## Releases

[release.md](release.md): the version scheme, the release procedure (version, tags, sums, the GitHub release and its installer, the AUR later, victi-bin), yanking a release, upgrading from 0.2.4. `make-source-tarball.sh` still makes one tarball of all nine trees (`victide-X.Y.Z.tar.zst`), the alternative source for the recipe (aur/README.md, "Sources").
