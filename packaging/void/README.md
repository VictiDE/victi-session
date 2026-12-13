# VictiDE on Void Linux (xbps)

**State: experimental.** The packages are built with `xbps-src` and their contents checked (below, "What was tested"), but no VictiDE session has been started on a Void installation with them yet. Until that has happened, treat everything here as a starting point. glibc x86_64 only; musl is not attempted (its risks: "musl").

| File | What it is |
|---|---|
| [srcpkgs/victi/template](srcpkgs/victi/template) | the xbps-src template: one source package, eleven binary packages. **Generated**: edit `template.in` or `../aur/victi/PKGBUILD`, then `python3 ../aur/generate.py` |
| [template.in](template.in) | the template's own part: phases (`post_extract`, `do_configure`, `do_build`, `do_check`, `do_install`) and helpers |
| [xbps.py](xbps.py) | how the template is made from the Arch recipe, and the map of every Arch dependency to Void's (the table below is written from it) |
| `srcpkgs/victi/files/`, `*.INSTALL.msg` | Void's notes (`README.voidlinux`, installed as documentation), greetd's example configuration for Void, the messages XBPS prints after installing |
| `srcpkgs/{limen,metator,...}` | links to `victi`: xbps-src finds a subpackage's template by its name |
| [build-local.sh](build-local.sh) | builds the template from the local repositories instead of the release tags |
| [rootfs.sh](rootfs.sh) | a Void root file system in a directory, verified and entered without root: xbps-src on a machine that does not run Void |
| [repo-check.py](repo-check.py) | holds the dependency map to Void's current repository index (network) |

## One template, eleven packages

`srcpkgs/victi/template` is **one source package with ten subpackages**, the same split as the Arch recipe (`packaging/README.md`): `limen`, `limen-protocols`, `metator`, `scaena`, `victi-shell`, `victi-greeter`, `victi-portal`, `victi-config`, `victi-session`, `victi-settings`, and the main package `victi`, which depends on every part but the login screen and on what a session needs.

Why one template and not nine: the nine repositories build against each other by relative path (`../limen-protocols`) and are released as one (the same tag in all nine); separate templates would each need the other trees as sources, build shared crates several times, and could be updated one at a time into combinations that do not work together (limen and metator speak a protocol that changes between versions). Void's own multi-part projects do the same (one template, subpackages, a link per subpackage in `srcpkgs/`). Every VictiDE dependency between the packages is on the exact same build: `limen-${version}_${revision}`.

**One source of truth.** The package list, each package's files (`_take` lines), licences, documents and dependencies are those of `../aur/victi/PKGBUILD`; `../aur/generate.py` renders the template from it and `template.in`, translating the package functions (`$srcdir` is `$wrksrc`, `$pkgdir` `$PKGDESTDIR`, Arch's dependency names Void's through `xbps.py`) and writing the dependency table below. The version comes from victi-session's `VERSION` through `dev/set-version`, which writes and checks the template's `version=` and `_version=` lines like the recipes' (`dev/set-version --show --form void`). `generate.py --check` and `dev/set-version --check` fail when the template, its table or its version differ from what they make, so nothing is written twice. A file a branch adds to a package is added to the PKGBUILD, and the template follows with `generate.py`.

What is Void's own, and differs on purpose from the Arch packages:

- **No systemd files.** `_take` in `template.in` leaves out `usr/lib/systemd/user/` (the session target and the portal's unit; Void runs no systemd user manager, and D-Bus starts the portal from its service file), `usr/lib/sysusers.d/` and `usr/lib/tmpfiles.d/`. It says so in the build's output for each.
- **The greeter's directories** come from `make_dirs` (XBPS's mkdirs trigger, at install), for greetd's user on Void, `_greeter` (Arch: `greeter`), instead of tmpfiles. Its greetd example (`/usr/share/victi/greeter/greetd-config.toml`) is Void's: `_greeter`, VT 7 (Void's agetty services take tty1 to tty6), no `systemd-cat` (no journal; the output goes to the VT), elogind's seat with a note for seatd.
- **Paths.** Programs in `/usr/bin`; the portal's backend stays `/usr/lib/victi-portal` and the compat folder `/usr/lib/victi/compat/bin/` (Void allows a package's own directory under `/usr/lib`; the D-Bus service file and the programs name these paths, so they are the same on every distribution). Licences in `/usr/share/licenses/PKG/` (Void's `vlicense` puts them there too), documents in `/usr/share/doc/PKG/`, `/etc/pam.d/victi-lock` a `conf_files` entry.
- **Not carried over**: the link `/usr/share/doc/victide/REVISIONS` and the `victide` replacement (history of the Arch packages: Void never had `victide`).
- **Optional dependencies** do not exist in XBPS: they are comments in the template (`# optional: VOID-PACKAGE (ARCH NAME): what for`) and rows of the table below.
- **Documentation for Void**: `/usr/share/doc/victi/README.voidlinux` (services, seat, `XDG_RUNTIME_DIR`, Vulkan driver, how a session starts) and `/usr/share/doc/victi-greeter/README.voidlinux`; `INSTALL.msg` and `victi-greeter.INSTALL.msg` print the essentials once, at install.

## Sources, sums, offline build

- **Sources**: the nine tag tarballs GitHub makes, `https://github.com/VictiDE/REPO/archive/refs/tags/vX.Y.Z.tar.gz`, saved as `REPO-X.Y.Z.tar.gz` (`distfiles="URL>NAME"`), and Vitreus (the third-party look `vitreus`, MIT) as the tarball GitHub makes of the commit `looks/vitreus/upstream.toml` pins: XBPS fetches no git sources. All ten are in `skip_extraction`; `post_extract` unpacks them side by side under `$wrksrc` (`vsrcextract`), as the parts expect.
- **Sums** (`checksum=`, in `distfiles` order): `../aur/update-sums.sh` writes them with the recipe's (the same nine tarballs, made from the tags with `git archive | gzip -n` on Linux, compared with GitHub's by `--remote`) and adds Vitreus's tarball's (downloaded, or `--vitreus FILE`). While nothing is tagged the template's sums are zeros: xbps-src refuses to build it as it is, which is right for a release that does not exist yet. `xgensum -i victi` (xtools) computes the same sums from what GitHub serves.
- **Vitreus**: `do_configure` checks that the template's `_vitreus_commit`, `_vitreus_version` and `_vitreus_recipe` are what `looks/vitreus/` says (generate.py writes them, like the recipe's); `looks/vitreus/build.sh --source` then checks the unpacked tree's sha256 against `upstream.toml` (`tree_sha256`), so the tarball must be exactly that commit's tree.
- **Crates, network.** void-packages builds Rust with the network available and without vendoring: its `cargo` build style runs `cargo build --locked` and lets cargo download into `CARGO_HOME=/host/cargo` (the host directory xbps-src shares between builds). This template is not of the `cargo` build style (nine workspaces, `just` drives them) but follows the same rule in two steps: `do_configure` puts `packaging/arch/locks/*.lock` in place for the parts without a lock of their own and runs `cargo fetch --locked` for every crate (a lock that does not hold stops the build there: `packaging/release.md`, step 2); `do_build`, `do_check` and `do_install` then run with `--frozen` (`VICTI_CARGO_FLAGS`), as the Arch recipe's `build()` and `check()` do. `cargo-auditable` (which Void's `cargo` build style adds to embed each binary's crate list) is not used yet.
- **Paths in the binaries**: `--remap-path-prefix` and `-ffile-prefix-map` turn `$wrksrc` into `/build` and the crate cache into `/cargo`, as on Arch.
- **Version**: XBPS's form of VERSION. XBPS compares versions as NetBSD's dewey does, where `alpha`, `beta`, `pre` and `rc` sort before a release and any other letters after it: pacman's `0.3.0dev` would be newer than `0.3.0` for XBPS. So `0.3.0-rc.1` is `0.3.0rc.1` and `0.3.0-dev` is `0.3.0pre.dev` (0.2.4 < 0.3.0pre.dev < 0.3.0alpha.1 < 0.3.0rc.1 < 0.3.0, checked with `xbps-uhelper cmpver`). `revision` is XBPS's `pkgrel`: 1 with every version.
- **Tests** (`do_check`): the Arch recipe's `check()` (every crate's tests with lavapipe in process, `scaena --check` of the scenes, `dev/set-version --check`), with `make_check=extended`: they take about 40 minutes on four cores (on Arch), so they run only with `./xbps-src -K pkg victi` (`XBPS_CHECK_PKGS=full`); a plain build and `-Q` skip them.
- **Not cross-compiled** (`nocross`): `build/justfile` takes the programs from `target/release`, which a cross build moves.

## Building

On Void, in a clone of [void-packages](https://github.com/void-linux/void-packages) (`./xbps-src binary-bootstrap` once):

```
cp -R packaging/void/srcpkgs/* ~/void-packages/srcpkgs/      # the template, its files and links
cd ~/void-packages && ./xbps-src pkg victi                    # packages in hostdir/binpkgs/
xlint srcpkgs/victi/template                                 # xtools
sudo xbps-install -R hostdir/binpkgs victi                   # a local repository needs no signature
```

That builds a release from its tags. **From the local repositories** (untagged work, any branch), like `../arch/build-local.sh` for Arch:

```
packaging/void/build-local.sh kit /tmp/victi-void-kit [--ref REF] [--layout repos]
packaging/void/build-local.sh install /tmp/victi-void-kit ~/void-packages
cd ~/void-packages && ./xbps-src pkg victi
```

`kit` makes the nine tarballs with `git archive REF` (default HEAD) under the names the template expects, downloads Vitreus's, and writes a copy of `srcpkgs/` with their sums; `install` puts that copy and the tarballs into a void-packages checkout (`srcpkgs/`, `hostdir/sources/victi-VERSION/`, where xbps-src finds a distfile before it downloads). Nothing is tagged and the tracked template is not changed. A kit can be made on any system with git and Python and built where xbps-src runs.

**Without Void**, `rootfs.sh` makes a Void root file system in a directory and enters it without root (bubblewrap in a user namespace; xbps-src then makes its own namespaces inside):

```
packaging/void/rootfs.sh fetch ~/void-root           # downloads Void's ROOTFS tarball, verifies, unpacks
packaging/void/rootfs.sh enter ~/void-root --root -- xbps-install -Syu xbps git bash xtools
packaging/void/rootfs.sh enter ~/void-root -- bash -c 'git clone --depth 1 https://github.com/void-linux/void-packages && cd void-packages && ./xbps-src binary-bootstrap'
packaging/void/build-local.sh install KIT ~/void-root/root/home/builder/void-packages
packaging/void/rootfs.sh enter ~/void-root -- bash -c 'cd void-packages && ./xbps-src pkg victi'
packaging/void/rootfs.sh remove ~/void-root          # everything is below that directory
```

`fetch` verifies before it unpacks: the minisign signature of the image's `sha256sum.txt` with the key of that image date (the 20250202 key is in the script, as Void publishes it in void-packages' `void-release-keys` and its handbook; another date needs `--key`), then the tarball's sha256 against that list. It uses `minisign` if installed, else Python's `cryptography`.

## Dependencies, Arch to Void

Every name the Arch recipe depends on (`makedepends`, `checkdepends`, each package's `depends` and `optdepends`) and what it is on Void. "linked" libraries are not named in the template: XBPS finds them in the programs (`common/shlibs`) and adds them itself, as Void's Manual requires. Written by `generate.py` from `xbps.py`; `repo-check.py` checked every Void name against Void's repository index on 2026-12-12 (x86_64 and x86_64-musl, `current`): all are there; the three marked MISSING are absent from both.

<!-- dependency table: written by packaging/aur/generate.py from packaging/void/xbps.py -->
| Arch | Kind | Used by | Void | On Void |
|---|---|---|---|---|
| `cargo` | build | makedepends | `cargo` | renamed: Rust 1.91 or newer |
| `clang` | build | makedepends | `clang` | libclang for bindgen (PipeWire) |
| `fontconfig` | build | makedepends | `fontconfig-devel` | -devel |
| `gcc-libs` | build | makedepends | - | in base-chroot |
| `git` | build | makedepends | - | not needed: Vitreus's source is a tarball of its commit |
| `glibc` | build | makedepends | - | in base-chroot |
| `just` | build | makedepends | `just` | same |
| `libdrm` | build | makedepends | `libdrm-devel` | -devel |
| `libglvnd` | build | makedepends | `libglvnd-devel` | -devel |
| `libinput` | build | makedepends | `libinput-devel` | -devel |
| `libxkbcommon` | build | makedepends | `libxkbcommon-devel` | -devel |
| `mesa` | build | makedepends | `libgbm-devel` | -devel: libgbm |
| `pam` | build | makedepends | `pam-devel` | -devel |
| `pipewire` | build | makedepends | `pipewire-devel` | -devel: libpipewire, libspa |
| `python` | build | makedepends | `python3` | renamed |
| `seatd` | build | makedepends | `libseat-devel` | -devel: libseat |
| `systemd-libs` | build | makedepends | `eudev-libudev-devel` | DIFFERS: libudev is eudev's |
| `wayland` | build | makedepends | `wayland-devel` | -devel |
| `vulkan-icd-loader` | check | checkdepends | `vulkan-loader` | renamed |
| `vulkan-swrast` | check | checkdepends | `mesa-vulkan-lavapipe` | renamed: lavapipe |
| `awww` | run | victi-session (optional) | `awww` | same |
| `brightnessctl` | run | scaena (optional), victi-shell (optional), victi-session (optional), victi (optional) | `brightnessctl` | same |
| `cava` | run | victi-session (optional) | `cava` | same |
| `cliphist` | run | victi-session (optional) | `cliphist` | same |
| `dbus` | run | victi-portal, victi-session, victi | `dbus` | same; the system bus is a runit service, the session bus comes with the session |
| `ffmpeg` | run | victi-session (optional) | `ffmpeg6` | renamed: Void's ffmpeg is 4.4, ffmpeg6 the current one |
| `fontconfig` | run | metator, scaena, victi-settings | `fontconfig` | same |
| `foot` | run | victi-shell (optional), victi | `foot` | same |
| `gcc-libs` | run | limen, metator, scaena, victi-shell, victi-greeter, victi-portal, victi-config, victi-session, victi-settings | - | linked: XBPS adds it by itself (libgcc, libstdc++) |
| `glibc` | run | limen, metator, scaena, victi-shell, victi-greeter, victi-portal, victi-config, victi-session, victi-settings | - | linked: XBPS adds it by itself (glibc) |
| `greetd` | run | victi-greeter | `greetd` | same; its user is _greeter (Arch: greeter), its service /etc/sv/greetd |
| `grim` | run | victi-session (optional) | `grim` | same |
| `hicolor-icon-theme` | run | victi-settings | `hicolor-icon-theme` | same |
| `hyprsunset` | run | victi-session (optional) | - | MISSING on Void: the look's Night mode switch does nothing |
| `imagemagick` | run | victi-session (optional) | `ImageMagick` | renamed |
| `inter-font` | run | victi-shell, victi | `font-inter` | renamed |
| `iris-colors` | run | victi-session (optional) | - | MISSING on Void (on Arch only in the AUR): the palette comes from VictiDE's generator |
| `libdrm` | run | victi-portal | - | linked: XBPS adds it by itself (libdrm) |
| `libglvnd` | run | scaena | `libglvnd` | same (EGL, opened at run time) |
| `libinput` | run | limen | - | linked: XBPS adds it by itself (libinput) |
| `libpipewire` | run | victi-portal | - | linked: XBPS adds it by itself (libpipewire) |
| `libpulse` | run | scaena (optional) | `pulseaudio-utils` | renamed: pactl is in pulseaudio-utils |
| `libxkbcommon` | run | limen, metator, scaena, victi-shell, victi-greeter, victi-portal, victi-settings | - | linked: XBPS adds it by itself (libxkbcommon) |
| `mesa` | run | limen, victi-portal | - | linked: XBPS adds it by itself (libgbm); Mesa's EGL is in mesa, its drivers in mesa-dri |
| `networkmanager` | run | victi-shell (optional), victi (optional) | `NetworkManager` | renamed |
| `pam` | run | metator, scaena, victi-shell, victi-greeter, victi-portal, victi-settings | - | linked: XBPS adds it by itself (pam-libs); /etc/pam.d/login is base-system's |
| `pipewire` | run | victi-portal, victi | `pipewire` | same; started by the user (Void's handbook, PipeWire) |
| `pipewire-pulse` | run | victi | `pipewire` | part of pipewire (pipewire-pulse) |
| `playerctl` | run | victi-session (optional) | `playerctl` | same |
| `polkit` | run | scaena, victi | `polkit` | same; polkitd is a runit service (enable it) |
| `power-profiles-daemon` | run | victi (optional) | `power-profiles-daemon` | same |
| `python` | run | victi-session (optional) | `python3` | renamed |
| `python-gobject` | run | victi-session (optional) | `python3-gobject` | renamed |
| `python-numpy` | run | victi-session (optional) | `python3-numpy` | renamed |
| `python-pillow` | run | victi-session (optional) | `python3-Pillow` | renamed |
| `seatd` | run | limen, victi | - | linked: XBPS adds it by itself (libseat); the seat itself is elogind's or seatd's, enabled by hand |
| `slurp` | run | victi-session (optional) | `slurp` | same |
| `socat` | run | victi-session (optional) | `socat` | same |
| `systemd` | run | victi-shell, victi-greeter, victi-session | - | MISSING: Void has no systemd; systemctl --user and systemd-cat are the init layer's to replace |
| `systemd-libs` | run | limen | - | linked: XBPS adds it by itself (eudev-libudev: libudev) |
| `tesseract` | run | victi-session (optional) | `tesseract-ocr` | renamed |
| `udisks2` | run | victi-session (optional) | `udisks2` | same |
| `upower` | run | victi (optional) | `upower` | same |
| `util-linux` | run | victi-shell | `util-linux` | same |
| `vulkan-driver` | run | limen, metator, scaena, victi-shell, victi-greeter, victi-portal, victi-settings, victi | - | DIFFERS: no virtual package for it; a driver is chosen by hand: mesa-vulkan-radeon, -intel, -nouveau, or nvidia (nonfree) |
| `vulkan-icd-loader` | run | limen, metator, scaena, victi-shell, victi-greeter, victi-portal, victi-settings, victi | `vulkan-loader` | renamed |
| `wayland` | run | limen, metator, scaena, victi-shell, victi-greeter, victi-settings | `wayland` | opened at run time by the clients, so named |
| `wf-recorder` | run | victi-session (optional) | `wf-recorder` | same |
| `wireplumber` | run | scaena (optional), victi-shell (optional), victi-portal (optional), victi-session (optional), victi | `wireplumber` | same |
| `wl-clipboard` | run | victi-session (optional) | `wl-clipboard` | same |
| `xdg-desktop-portal` | run | victi-portal, victi | `xdg-desktop-portal` | same |
| `xdg-desktop-portal-gtk` | run | victi-portal, victi | `xdg-desktop-portal-gtk` | same |
| `xdg-utils` | run | scaena (optional), victi-settings (optional), victi | `xdg-utils` | same |
| `xkeyboard-config` | run | victi-settings | `xkeyboard-config` | same |
| `xwayland-satellite` | run | limen (optional), victi | `xwayland-satellite` | same |
| `yt-dlp` | run | victi-session (optional) | `yt-dlp` | same |
| - | build | (Arch: base-devel, base) | `pkg-config` | not in Void's base-chroot: the -sys crates find their libraries with it |
| - | build | (Arch: base-devel, base) | `tar` | not in Void's base-chroot: GNU tar: looks/vitreus/build.sh copies the look's tree with --exclude-from |
| - | build | (bundled) | `libzstd-devel` | zstd-sys (look tool): Void's rust helper sets ZSTD_SYS_USE_PKG_CONFIG |
| - | check | (Arch: the build host's) | `dbus` | not in Void's base-chroot: dbus-daemon: victi-portal's tests start a private bus |
| - | check | (Arch: the build host's) | `procps-ng` | not in Void's base-chroot: ps: a test of the shell's supervisor reads a program's session with it |
| - | check | (Arch: the build host's) | `ttf-opensans` | not in Void's base-chroot: Open Sans, pleamar's own sans: scaena's text tests are measured with it |
| - | check | (Arch: the build host's) | `noto-fonts-ttf` | not in Void's base-chroot: Noto Sans Mono, pleamar's own monospace |
| - | check | (Arch: the build host's) | `dejavu-fonts-ttf` | not in Void's base-chroot: DejaVu Sans Mono, which scaena's text tests also lay out with |
| - | check | (Arch: the build host's) | `adwaita-icon-theme` | not in Void's base-chroot: a cursor theme for limen's cursor tests (XCURSOR_THEME=Adwaita in do_check) |
<!-- end of the dependency table -->

**The gaps**:

- **systemd** (victi-shell, victi-greeter, victi-session on Arch): Void has no systemd. What VictiDE uses of it: `systemctl --user` (the session target, the environment import) and `systemd-cat` (the greeter's logs in Arch's greetd example). See "Starting a session".
- **A Vulkan driver** has no virtual package on Void, so no package can depend on "some driver": `INSTALL.msg` and `README.voidlinux` say to install `mesa-vulkan-radeon`, `-intel` or `-nouveau`, or NVIDIA's from nonfree. `mesa-vulkan-lavapipe` is software rendering, for tests and limen's headless backend.
- **The seat**: Arch's meta package depends on `seatd`; on Void `libseat` comes by itself and the seat is elogind's or seatd's, a runit service the system's owner enables. Neither is a dependency (choosing for them would be wrong), and elogind is recommended (below).
- **hyprsunset**, **iris-colors**: optional programs of the look `vitreus`, missing on Void (iris-colors is AUR-only on Arch too). Its Night mode switch does nothing, and its palette comes from VictiDE's generator.
- **Renamed**: `vulkan-icd-loader` → `vulkan-loader`, `inter-font` → `font-inter`, `networkmanager` → `NetworkManager`, `python*` → `python3*`, `imagemagick` → `ImageMagick`, `tesseract` → `tesseract-ocr`, `libpulse` (for `pactl`) → `pulseaudio-utils`, `ffmpeg` → `ffmpeg6` (Void's `ffmpeg` is 4.4), `pipewire-pulse` → part of `pipewire`, `systemd-libs` (libudev) → `eudev-libudev`, `vulkan-swrast` → `mesa-vulkan-lavapipe`, `mesa` (libgbm, for building) → `libgbm-devel`. Void's `rust`/`cargo` is 1.99 (1.91 needed); `just`, `xwayland-satellite` and `greetd` (0.10.3) are packaged.

## Starting a session, services, runit

VictiDE supervises only its own session parts (limen, metator, the shell, the lock, the portal); everything system-wide is the distribution's, as runit services. **No runit service of VictiDE's is needed** and the packages ship none: there is no system daemon of VictiDE's, and a per-user supervision of the session parts is victi-session's own job, not runit's.

| Service (Void) | What for | |
|---|---|---|
| `dbus` | the system bus (polkit, elogind, NetworkManager, UPower) | needed |
| `elogind` | seat and session for limen (libseat's logind backend), `XDG_RUNTIME_DIR`, the logind API of the session menu (suspend, restart, power off), the lock's hint, the login screen's power buttons | recommended |
| `seatd` | the seat without elogind (the user in group `_seatd`); no `XDG_RUNTIME_DIR`, no logind API | the alternative |
| `polkitd` | polkit; scaena is the session's authentication agent | needed |
| `greetd` | VictiDE's login screen (victi-greeter), or any other display manager | optional |
| `NetworkManager`, `bluetoothd`, `upower` | the bar's network, Bluetooth and battery | optional |

Enabling a service on Void is a link: `ln -s /etc/sv/NAME /var/service/` (as root); disabling, removing the link. The package does neither: `INSTALL.msg` and `README.voidlinux` say what to enable.

**`XDG_RUNTIME_DIR`**: elogind makes `/run/user/UID` at login (`pam_elogind`, which Void's `system-login` PAM stack includes). With seatd alone nothing makes it, and the session cannot start without it (limen's socket, every part's socket and lock files live there): one of `dumb_runtime_dir` or `pam_rundir` (a PAM module, added to the login service's session stack) or `turnstile` must provide it. `README.voidlinux` says this; the main package's `INSTALL.msg` says it in one line.

**PipeWire** is started per user (Void's handbook, "PipeWire": `pipewire`, `wireplumber`, `pipewire-pulse`, from the session's autostart or the user's shell profile). VictiDE does not start it.

**The login screen** (`victi-greeter`): Arch's install note translated to Void's ways is `victi-greeter.INSTALL.msg` and `/usr/share/doc/victi-greeter/README.voidlinux`: copy the example configuration to `/etc/greetd/config.toml`, enable `dbus` and `elogind`, remove the old display manager's link from `/var/service/` and `ln -s /etc/sv/greetd /var/service/`; back by the reverse. Void's greetd runs as `_greeter` (in group `video`), and its runit service restarts it when the greeter exits. With seatd instead of elogind: `LIBSEAT_BACKEND=seatd` in the command and `_greeter` in `_seatd`; the power buttons are then not offered (they ask logind).

**Other display managers** find `/usr/share/wayland-sessions/victi.desktop` (`Exec=victi-session`). From a text console: `dbus-run-session victi-session`.

**What waits for the init layer.** Today victi-session starts the parts, then asks systemd's user manager to start `victi-session.target` (which pulls in `graphical-session.target` and XDG autostart) and imports the session's environment into it (`systemctl --user import-environment`, and `dbus-update-activation-environment`, which works on Void). On Void `systemctl` is not found: the launcher logs it and goes on, the session runs, the portal is started by D-Bus activation from its service file. What is missing without systemd: XDG autostart (`~/.config/autostart`, `/etc/xdg/autostart`), the session bus (no user manager makes one: start the session under `dbus-run-session`), ending the login session when limen stops while locked (`loginctl`), and Arch's `systemd-cat` logging. Power actions, the lock's hint and lock before sleep use logind's D-Bus API, which elogind provides.

Every use of systemd and logind is being moved behind one crate, `victi-init`, with a backend per system (systemd, elogind, seatd alone). With it the launcher runs XDG autostart itself, starts a session bus when none answers, and asks elogind's `loginctl` where Arch asks systemd's. The Void packages are prepared for it and change little once it lands:

- the systemd user units, sysusers and tmpfiles files are already left out, and the greeter's user and directories already come from Void's means (`_greeter`, `make_dirs`): what that layer asks of a package for a system without systemd;
- the D-Bus activation of the portal already works without systemd;
- `dbus-run-session` in front of `victi-session` (README.voidlinux) becomes unnecessary; the session entry `victi.desktop` stays as it is;
- PipeWire can then start with the session from an autostart entry (Void's handbook: link `/usr/share/applications/pipewire.desktop` into `/etc/xdg/autostart/`);
- the dependencies stay: `dbus` is one already; elogind stays a recommendation (`INSTALL.msg`), since seatd alone is a supported, smaller choice;
- the greeter's example already has no `systemd-cat`.

None of this has been run on Void: there was no Void session to run it in (below, "What was tested").

## Distribution

### The GitHub release, for Void

The release of victi-session would carry, next to the Arch packages, the eleven `NAME-VERSION_REVISION.x86_64.xbps` files (xbps-src's `hostdir/binpkgs/`), all listed in the same `SHA256SUMS` and so covered by the same `SHA256SUMS.sig` (the OpenPGP release key, `../keys/`).

**Signing.** XBPS does not read OpenPGP. A *remote* repository must be signed with `xbps-rindex --sign --privkey KEY.pem` (an RSA key in PEM form; each package then gets a `.sig2` by `xbps-rindex --sign-pkg`), and `xbps-install` asks the user to accept that key's fingerprint the first time it sees it (stored in `/var/db/xbps/keys/`). So a signed XBPS repository means a second key, of another kind, which the maintainer would have to make, keep, back up, renew and announce like the release key, and whose first use people accept on sight. A *local* repository (a directory, `-R /path`) needs no signature.

**Proposed, the simplest honest scheme**: no second key. The `.xbps` files are release assets covered by the OpenPGP-signed `SHA256SUMS`; people check that signature as for Arch (`gpgv` or `gpg --verify` with the release key, whose fingerprint is published) and the sums of the files, then make a local repository of them and install from it:

```
gpg --verify SHA256SUMS.sig SHA256SUMS && sha256sum --ignore-missing -c SHA256SUMS
xbps-rindex -a "$PWD"/*.xbps                    # the directory is now a local repository
sudo xbps-install -R "$PWD" victi               # one transaction, every part at the same version
```

What this proves is what the Arch route proves (`../release.md`, "What the check proves"): the files are the ones the release key signed. What it lacks: XBPS will not see later releases by itself (`xbps-install -Su` only updates from repositories it knows); updating is the same steps with the next release. A signed remote repository (the repodata and `.sig2` files as release assets, reached with `-R https://github.com/VictiDE/victi-session/releases/download/vX.Y.Z`) can come later, with its RSA key made and kept like the release key, its fingerprint published beside the release key's, and its repodata inside `SHA256SUMS` so that the OpenPGP signature vouches for it too. Untested: whether xbps follows GitHub's redirect for release assets.

**An installer for Void** would follow `../arch/install-victi.sh`'s design, which carries over almost unchanged (not written yet): check the system (Void, x86_64 glibc, `xbps-install` present, not root); check `SHA256SUMS.sig` with `gpgv` against the key the installer carries (Void's base system has no GnuPG: the installer would need `gnupg` installed first, or the release could sign `SHA256SUMS` with minisign too, which Void ships and uses for its own images); download the `.xbps` files into a private temporary directory and check each against `SHA256SUMS`; `xbps-rindex -a` there; one `sudo xbps-install -R DIR victi` (every part at once, as limen and metator of different versions refuse each other); `--dry-run` as `xbps-install -n`, `--uninstall` as `xbps-remove -R victi` and the parts. Its package list would come from the same place as the Arch installer's (the recipe's `pkgname`), and `release-assets.sh` would take the `.xbps` files into `SHA256SUMS` and check them the same way.

### Into void-packages

What void-packages asks of a new package (its `CONTRIBUTING.md` and Manual, read on 2026-12-12), and where VictiDE stands:

- **A release**, "announced by the authors as ready to use by the general public": betas, VCS snapshots and `-git` templates are refused, and so are "releases created by the package maintainer". VictiDE has no tagged release published yet (the repositories become public at the first release). **Blocks today.**
- **"An established and mature release history"**; "new projects or those with an excessively frequent release cadence are not good candidates". VictiDE would be new. **Blocks today**; it is a matter of time and of releases that last.
- **Submitted by someone other than the developer** (exceptions for established Void contributors), with a reachable maintainer address (not `users.noreply.github.com`). The template's `maintainer` is a placeholder (`packaging@victide.invalid`): whoever submits it puts their own. **Blocks** until a Void packager takes it up.
- **Runtime tested**: "new packages and updates will not be accepted unless they have been runtime tested by installing and running the package". Not yet (below).
- **System-wide and compiled**: yes (requirement 1 and 2 of three; one is enough).
- **Builds on x86_64 and ideally cross-builds** (armv6l is suggested): it builds natively on x86_64 glibc; `nocross` is set with its reason. Other architectures are not tried.
- **xlint clean**: yes (xtools 0.70, on the generated template).
- **One commit per package**, message `New package: victi-X.Y.Z` for the template with all its subpackages.

**The pull request checklist**, for when the above hold:

1. The template from a release: `version`/`_version` of the tag, the ten sums filled (`../aur/update-sums.sh` after the tag, `--remote` once public, or `xgensum -i victi`), `maintainer` the submitter's.
2. Only Void's own files in the PR: `srcpkgs/victi/` (template, `files/`, the two `INSTALL.msg`) and the ten links; the comments that point into victi-session's tree (generate.py, template.in) stay or are shortened, as Void's reviewers prefer.
3. `./xbps-src pkg victi` and `./xbps-src -K pkg victi` (with the tests), `xlint`, `./xbps-src show-files` of each package compared with the Arch packages (below).
4. Consider `cargo-auditable` (Void's cargo build style adds it) and whether reviewers want `make_check=extended` or a shorter `do_check`.
5. Installed and run on Void: a session started from greetd and from a display manager, with elogind; the portal (a screen share), the lock (`pam`), the login screen.
6. `New package: victi-X.Y.Z`, one commit; the PR text says the source is nine repositories released together, and why one template.

## musl (not attempted)

Void's musl repository has every package the template names (repo-check.py with `--arch x86_64-musl`), but building for musl was not tried. Risks, by what the parts use:

- **bindgen / libclang** (PipeWire's `-sys` crates): needs libclang to find musl's headers; Void's `clang` is packaged for musl and the same `-sys` crates are built there by other Rust packages, so a low risk.
- **wgpu, Vulkan, EGL**: the Vulkan loader and Mesa's drivers are dlopened by name (`libvulkan.so.1`, `libEGL.so.1`); on musl `dlopen` works, but Mesa's drivers and the loader are less tested there, and the NVIDIA driver does not exist for musl at all. dma-buf import and the DRM backend are the parts to test.
- **PAM** (victi-lock, the greeter, polkit's agent): Void's musl PAM is Linux-PAM as on glibc; `/etc/pam.d/login` the same. Low risk.
- **glibc-only functions**: `pidfd_open`, `pidfd_send_signal` and `close_range` are called as raw system calls (`libc::syscall`, `rustix`), which musl does not stand between, so they work. `mallinfo2`, `malloc_info` and `malloc_trim` are glibc's: limen's `heap.rs` uses them only under `cfg(target_env = "gnu")` (with another libc it reports no counts), but victi-lock's `memstats.rs` (built with the `test-auth` feature, for its tests) calls them without such a `cfg` and **would not compile on musl**: those tests need the same guard first. `getrandom` uses the system call on both.
- **Memory**: musl's malloc is slower for many small allocations (the Luau interpreter, the scene runtime): a performance risk, not a correctness one; the memory checks that read malloc's counters (limen's debug socket, the lock's tests) see nothing on musl and would need another measure (`/proc/PID/smaps` already is one).
- **Locale and fontconfig**: musl has no locale database; text shaping does not need one, but sorting and case folding in the scenes may differ.
- **Static C++ (Luau)**: built with the system C++ compiler against libstdc++ on both; no musl-specific code known.
- **Rust target**: `x86_64-unknown-linux-musl` links dynamically on Void (Void's rust is built that way); proc-macro crates and build scripts run on the host target, as on glibc.

## What was tested

On 2026-12-12 and 13, without a Void installation: a Void root file system (the 20250202 x86_64 glibc ROOTFS image, verified with `rootfs.sh fetch`, updated to the current repository) entered without root on another Linux, xbps-src from void-packages of that day, binary-bootstrap, the template built from the nine local repositories' `main` (`build-local.sh kit`).

- **Template**: `xlint` reports nothing (xtools 0.70). `generate.py --check` and `dev/set-version --check` hold it to the recipe and to VERSION.
- **Dependencies**: `repo-check.py` finds every Void name of the map in the index of `current` (x86_64 and x86_64-musl).
- **Build**: `./xbps-src pkg victi` builds all nine parts and the look and makes eleven packages. Two things the Arch recipe does not need, both found by this build and now in the template: `tar` (GNU tar, not in Void's build chroot; the look's build uses it) and `libzstd-devel` (Void's Rust helper sets `ZSTD_SYS_USE_PKG_CONFIG`, so victi-session's look tool links the system's libzstd instead of its own copy). xbps-src's warnings: only "removed empty dir: /usr/lib", which it says of every package whose files are not under `/usr/lib` (its own hook makes that directory for the `lib64` link).
- **Tests** (`./xbps-src -K check victi`, the template's `do_check`: every part's `cargo test`, the scenes' check, `set-version --check`): 129 test programs, 4118 tests pass, 43 are ignored as on Arch, 37 scenes check. 29 fail, all for reasons outside the packages:
  - 28 of limen's tests that start limen as a program of its own (`tests/scenarios/cli.rs`, `launcher.rs`, `tests/lock`, `tests/nested`) give it Arch's file name of lavapipe, `/usr/share/vulkan/icd.d/lvp_icd.json`, in place of the `VK_ICD_FILENAMES` the build sets; Void (like Debian and Fedora) names it `lvp_icd.x86_64.json`, so limen finds no Vulkan device. With a link of that name in the build chroot, as an experiment, all 4147 tests pass. The fix belongs in limen's test harness (`LAVAPIPE_ICD`): keep a `VK_ICD_FILENAMES` already set, as scaena's tests do, or take whichever of the two files exists. Until then `-K` fails on Void.
  - 1 of victi-portal's (`the_shell_sees_and_stops_captures`) saw the bar's two capture lines in the other order; it passed in the run before, on a machine with a load of 20.
  - Found and fixed in the template on the way, things an Arch build host has and Void's build chroot does not: `dbus-daemon` (the portal's tests), `ps` (procps-ng), the fonts scaena's text tests are measured with (Open Sans, Noto Sans Mono, DejaVu Sans Mono), a cursor theme (`XCURSOR_THEME=Adwaita`), and `/tmp/.X11-unix` (limen's Xwayland tests; Void makes it at boot).
- **Packages** (compressed / installed, version `0.3.0pre.dev_1`): limen 5.6 / 17 MB, limen-protocols 0.09 / 0.37, metator 14 / 42, scaena 12 / 33, victi-shell 42 / 80, victi-greeter 14 / 40, victi-portal 13 / 39, victi-config 0.9 / 3.1, victi-session 8.4 / 25, victi-settings 14 / 40, victi (meta) 3 KB. The libraries XBPS found in the programs (`shlib-requires`) are glibc's, libgcc, libstdc++, libxkbcommon, libinput, libseat, eudev's libudev, libwayland-client, libgbm, libpipewire, pam-libs and libzstd; none is systemd's.
- **Contents against Arch** (`compare-arch.sh`, the Arch recipe's package functions run on the same staging tree): every package has the same files, except exactly the intended differences: victi-greeter without `sysusers.d`/`tmpfiles.d` and with `README.voidlinux`, victi-portal without `victi-portal.service`, victi-session without `victi-session.target`, victi without the link `/usr/share/doc/victide/REVISIONS` and with `README.voidlinux`.
- **Resolving**: `xbps-install -n -R hostdir/binpkgs victi victi-greeter` resolves 241 packages from Void's repository and the local one (greetd 0.10.3 included); then installed for real in the root file system, with `mesa-vulkan-lavapipe` and `foot`. greetd's `_greeter` user is made; `make_dirs` did not get its owners and modes there (the root file system maps one user only, so the trigger's `chown` fails and it skips `chmod`), which a real installation does not have.
- **Headless session** (`../arch/smoke-test.sh` with `ROOT=/` inside the root file system, lavapipe `lvp_icd.x86_64.json`, no session bus, no logind): the session starts from the installed packages (limen headless, metator, the shell, the lock; the portal is not started without a session bus, as the launcher says), the bar and the dock show, foot is tiled, the window menu, the launcher, a screenshot, victi-settings, two keyboard layouts, Caps Lock, twenty output mode changes, victi-greeter's checks without greetd and the screen lock all pass. Failing were: foot's title as the bar's focus (the test expects the title the shell sets, `user@host:…`, which Arch's `bash.bashrc` asks foot for and Void's does not: a difference of the test's environment, not of the packages); animations seen with only 2 or 3 frames (software rendering, at the lowest priority, on a machine with a load of 25); and the scene host's private memory alternating between 284 and 317 MB over the output plug cycles instead of staying flat, which needs a run of the Arch packages of the same commits on the same machine to tell apart from the load. In a first run the welcome tour, new on `main`, opened Settings over foot and took the focus from it; the smoke test does not yet mark the tour as done.

**Not tested**: anything on a Void installation: a session on real hardware with the DRM backend and elogind or seatd, greetd with victi-greeter, the portal (D-Bus activation, screen sharing), the lock with PAM, polkit, PipeWire; musl; cross builds; a signed repository; the template built from release tags with GitHub's tarballs (there are none yet: the sums were those of `git archive` of the local repositories).

**The first real installation test** needs a Void machine or virtual machine (x86_64 glibc, a GPU with a Mesa Vulkan driver, or a virtual GPU with Vulkan, e.g. virtio-gpu with Venus, or lavapipe for a slow start): install `victi` and `victi-greeter` from the built packages as a local repository, enable `dbus`, `elogind`, `polkitd`, log in on a text console and run `dbus-run-session victi-session`; then greetd with victi-greeter (`victi-greeter.INSTALL.msg`); then the same with seatd instead of elogind; each time the session menu's power actions, the lock and its password, a screen share in a browser through the portal, sound, the bar's network and battery.
