# VictiDE on Gentoo: the overlay `victide`

**State: new and little tested.** The ebuilds pass `pkgcheck`, and the live ones were built and installed in a Gentoo root file system (a stage3, entered without root); what was built, what was only checked and what was never run is under "What was tested". No VictiDE session has been started on a Gentoo installation with them yet. amd64 only.

| File | What it is |
|---|---|
| `CATEGORY/NAME/NAME-9999.ebuild` | the live ebuild of each package: `git-r3`, from the repositories of github.com/VictiDE |
| `CATEGORY/NAME/NAME-VERSION.ebuild` | the release ebuild: the tag tarballs the Arch recipe uses, and the crates as a `CRATES` list. VERSION is Portage's form of victi-session's `VERSION` (`dev/set-version --show --form gentoo`) |
| `CATEGORY/NAME/metadata.xml` | upstream's repository and where to report; no maintainer (`maintainer-needed`) |
| [eclass/victi.eclass](eclass/victi.eclass) | what every ebuild shares: the repositories side by side, the build, the staging, `victi_take` |
| [gentoo.py](gentoo.py) | how the ebuilds are made from the Arch recipe, the map of every Arch dependency to Gentoo's atoms (the table below is written from it), the `CRATES` lists, the check of the atoms against a tree |
| `gui-apps/victi-greeter/files/`, `gui-wm/victi/files/` | Gentoo's own: greetd's example configuration for OpenRC and for systemd, the login screen's tmpfiles.d lines, the notes installed as `README.gentoo` |
| `metadata/layout.conf`, `profiles/repo_name` | the overlay itself: `victide`, master `gentoo` |
| [rootfs.sh](rootfs.sh) | a Gentoo stage3 in a directory, verified and entered without root: Portage on a machine that does not run Gentoo |

**Every ebuild and metadata.xml is generated**: edit `../aur/victi/PKGBUILD`, `gentoo.py` or the eclass, then `python3 ../aur/generate.py`.

## Adding the overlay

The overlay is a folder of victi-session, not a repository of its own, so Portage is pointed at a clone:

```
git clone https://github.com/VictiDE/victi-session.git /var/db/repos/victi-session
```

`/etc/portage/repos.conf/victide.conf`:

```
[victide]
location = /var/db/repos/victi-session/packaging/gentoo
auto-sync = no
```

Update it with `git -C /var/db/repos/victi-session pull`. (`eselect repository add victide git URL` needs a repository whose top folder is the overlay; if this folder is ever published as one, that line replaces the two steps above.)

The ebuilds are `~amd64` (the live ones have no keywords), so accept them:

```
# /etc/portage/package.accept_keywords/victide
*/*::victide ~amd64          # releases;   */*::victide **   for the 9999 ebuilds
```

The login manager is a choice for the whole system, not for VictiDE alone (libseat, PAM and polkit are built for it too), so it belongs in `make.conf` or the profile: the desktop profiles (`default/linux/amd64/23.0/desktop`) set `USE=elogind`, the systemd profiles `USE=systemd`. On a plain profile:

```
# /etc/portage/make.conf
USE="elogind"

# /etc/portage/package.use/victide
media-libs/mesa vulkan
media-video/pipewire sound-server
```

```
emerge --ask gui-wm/victi                # the desktop: every part but the login screen
emerge --ask gui-apps/victi-greeter      # optional: VictiDE's login screen for greetd
```

## Eleven packages, one eclass

The same split and the same names as the Arch recipe and the Void template (`../README.md`):

| Package | What |
|---|---|
| `gui-wm/limen` | the compositor |
| `dev-libs/limen-protocols` | the `limen_*` Wayland protocols (XML) |
| `gui-wm/metator` | the window manager |
| `gui-apps/scaena` | the scene runtime |
| `gui-apps/victi-shell` | supervisor, scenes, looks, plugins, wallpapers, `victi-lock` and `/etc/pam.d/victi-lock` |
| `gui-apps/victi-greeter` | the greetd login screen (optional, not a dependency of `victi`; enables and configures nothing) |
| `gui-libs/victi-portal` | the xdg-desktop-portal backend |
| `gui-apps/victi-config` | default settings and their checker |
| `gui-apps/victi-session` | the launcher, the session entry `victi.desktop`, `victi-look`, `victi-plugin`, the look `vitreus` |
| `gui-apps/victi-settings` | the settings window |
| `gui-wm/victi` | the meta package: every part at the same version, and what a session needs |

Portage has no split packages, so where Arch and Void build the nine repositories once and cut the result into packages, here **each package is built on its own**. The repositories build against each other by relative path (`../limen-protocols`), so an ebuild names the repositories its part needs (`VICTI_REPOS`: for metator, `metator limen-protocols scaena victi-config`), and the eclass puts them side by side under `${WORKDIR}`, with victi-session beside them for its install recipe. The price is build time: scaena is a library of six packages and is compiled in each of them.

**Files.** A package's files are still what `just install /usr` puts there, as on every distribution: the eclass runs victi-session's own recipe for the package's parts only (`just parts="shell lock" install /usr`, into a staging tree), and `src_install` takes the files with `victi_take`, in the lines of the Arch recipe's package function, translated (`$srcdir` is `${WORKDIR}`, `$pkgdir` `${ED}`). A file a branch adds to a package is added to the PKGBUILD and the justfile, and the ebuilds follow with `generate.py`. What differs from the Arch packages, on purpose:

- **systemd's user units** (`victi-session.target`, `victi-portal.service`) are installed only with `USE=systemd`. Without a user manager nothing reads them: victi-session supervises the session itself and D-Bus starts the portal from its service file.
- **No `sysusers.d` file**: Gentoo's greetd package makes its own user (`acct-user/greetd`). **The login screen's directories** come from a `tmpfiles.d` file of Gentoo's own (`files/victi-greeter.tmpfiles.conf`, for the user `greetd`; `tmpfiles.d` works with OpenRC too, through `sys-apps/systemd-utils`), processed at install. greetd's example configuration (`/usr/share/victi/greeter/greetd-config.toml`) is Gentoo's: the user `greetd`, VT 7, and for OpenRC no `systemd-cat`.
- **The meta package** has no sources, so it does not write `/usr/share/doc/victi/REVISIONS` (the commits of all nine repositories); each part's `/usr/share/doc/NAME/REVISION` says what it was built from, and `victi-session --version --all` reads the programs themselves.
- **Paths are the same as everywhere**, also where Gentoo would choose otherwise, because the programs and the D-Bus service file name them: the portal's backend is `/usr/lib/victi-portal`, the compat folder `/usr/lib/victi/compat/bin/`, the documents and the `REVISION` record `/usr/share/doc/NAME/` (not `${PF}`; kept uncompressed, the About page reads `REVISION`), licences and third-party notices `/usr/share/licenses/NAME/`.
- **Optional dependencies** are `optfeature` lines at install. Five packages the Arch recipe names are **not in Gentoo's tree but in GURU** (`eselect repository enable guru`): `gui-apps/xwayland-satellite` and `media-fonts/inter`, which Arch's packages depend on, and `app-misc/brightnessctl`, `app-misc/cliphist`, `gui-apps/awww`. An overlay whose master is `gentoo` cannot depend on them, so they are optional features here too: without xwayland-satellite X11 programs do not run, without Inter the shell's text is drawn in whatever fontconfig gives for it (a serif face on a bare system).
- **Tests are not run** (`RESTRICT="test"`; `mirror` too: Gentoo's mirrors do not hold these distfiles): the suites render with a software Vulkan driver, start private buses and take about forty minutes; they are the project's `just check`.

## USE flags

| Flag | Packages | What it does |
|---|---|---|
| `elogind` | limen, victi-shell, victi-greeter, victi-session, victi | OpenRC (or another init) with elogind as the login manager: `sys-auth/elogind`, and `sys-auth/seatd[elogind]` so that libseat can take limen's seat from it |
| `systemd` | the same, and victi-portal | systemd and its logind: `sys-apps/systemd`, `sys-auth/seatd[systemd]`, and the user units are installed |

`REQUIRED_USE="?? ( elogind systemd )"`: at most one. **Neither** is a supported, smaller system: seatd's own daemon gives limen its seat, and what needs a login manager is not available and says so where it is used (the session menu's power actions, lock before sleep, the lock hint the portal reads, the polkit agent): `../../docs/init-systems.md`, the backend `seatd`. The programs are the same whatever the flags: every part finds the init system and the login manager at run time (the crate `victi-init`), and no part links libsystemd. The flags choose dependencies and installed files only. `gui-wm/victi` passes its flags to the parts. Every package that compiles Rust also has cargo.eclass's `debug` flag (a debug build; off).

## OpenRC with elogind

```
rc-update add dbus default        # the system bus
rc-update add elogind boot        # seat, sessions, XDG_RUNTIME_DIR, power
```

`sys-auth/pambase` with `USE=elogind` puts `pam_elogind` into the login stack; it makes `XDG_RUNTIME_DIR` (`/run/user/UID`) at login, without which the session cannot start. polkit is started over D-Bus when asked. Then log in on a text console and run `victi-session`, or choose the session **VictiDE** in a display manager (`/usr/share/wayland-sessions/victi.desktop`).

**No OpenRC service of VictiDE's is needed, and the packages ship none.** What systemd's user manager does for a session elsewhere, victi-session does itself when there is none:

| With systemd (user units) | With OpenRC |
|---|---|
| `victi-session.target` pulls in `graphical-session.target` | not installed; the launcher supervises its own parts on every system |
| XDG autostart by `systemd-xdg-autostart-generator` | the launcher runs `~/.config/autostart` and `/etc/xdg/autostart` itself (`OnlyShowIn`, `NotShowIn`, `Hidden`, `TryExec`), and stops what it started with the session |
| the user manager's session bus | the launcher starts one when none answers (it runs itself again under `dbus-run-session`) |
| `systemctl --user import-environment` | `dbus-update-activation-environment` only |
| `victi-portal.service` (`Type=dbus`) | D-Bus activation from `/usr/share/dbus-1/services/…victi.service` (`Exec=`; dbus-daemon ignores its `SystemdService=` line) |
| PipeWire as user units | PipeWire's own XDG autostart entry (`gentoo-pipewire-launcher`, which media-video/pipewire installs for systems without systemd), which the launcher runs |
| `loginctl`, logind's D-Bus API | elogind's `loginctl` and the same D-Bus API |

**The login screen** (`gui-apps/victi-greeter`): `/usr/share/doc/victi-greeter/README.gentoo` has the steps. On OpenRC greetd is started by the `display-manager` service (`gui-libs/display-manager-init`, `DISPLAYMANAGER="greetd"` in `/etc/conf.d/display-manager`).

**With seatd alone**: `rc-update add seatd default`, your user in the group `seat`, and `XDG_RUNTIME_DIR` from somewhere else (nothing in Gentoo's tree makes it without a login manager; a line in the shell's profile can). `victi-session --init seatd` shows on any system what such a session gets.

## systemd

Nothing to enable for the session: logind and the user manager are there. `USE=systemd` installs `victi-session.target` and `victi-portal.service` into `/usr/lib/systemd/user/`, and the launcher uses them as on Arch. The login screen: `systemctl enable greetd.service` in place of the display manager (`README.gentoo` of victi-greeter).

## Sources, crates, offline build

- **9999**: `git-r3` fetches each repository of `VICTI_REPOS` from `https://github.com/VictiDE/NAME.git` and checks them out side by side (victi-session's submodules, a working set of the same repositories, are not fetched); victi-session's ebuild also fetches Vitreus (the third-party look `vitreus`, MIT) at the commit `looks/vitreus/upstream.toml` pins. Then every crate the part's lock files name is vendored (`cargo vendor --locked`, one call for all the part's cargo directories) through the shared cargo cache in `DISTDIR`. Between releases a part's lock can lag behind the other repositories' heads; the live ebuild then warns and builds with the newest crates the lock lacks, as the `victi-git` recipe does. A release ebuild never does: its lock must hold. All of this is in `src_unpack`, the one phase with network; the rest runs offline (`cargo --frozen`, Portage's network sandbox).
- **Releases**: the tag tarballs GitHub makes, `https://github.com/VictiDE/REPO/archive/refs/tags/vX.Y.Z.tar.gz`, saved as `REPO-X.Y.Z.tar.gz` (the names and files the Arch recipe and the Void template use, so one set of distfiles serves all), Vitreus as the tarball of its pinned commit, and the crates from crates.io.
- **Why a `CRATES` list and not a tarball of vendored crates.** A vendor tarball is one more thing the project would have to build, publish and sign with every release, and one more thing to trust: its contents cannot be checked against anything but itself. With `CRATES` every crate comes from crates.io with its sum in the Manifest, the list is derived from the lock files the release was built with (`gentoo.py crates`, `--check` compares), and the release needs no file beyond the nine tag tarballs it has anyway. Nothing depends on a git repository of a crate (the lock files name crates.io only, which `gentoo.py crates` enforces), and the crates scaena keeps with changes are in its own tree (`vendor/`). The cost is the size of the lists (about 400 crates for the parts built on scaena) and of the Manifests.
- **Lock files.** Each program builds with its own `Cargo.lock`; a part without one (victi-config) takes victi-session's `packaging/arch/locks/NAME.lock`, as the Arch recipe does. A lock that does not hold for the trees stops `src_unpack`.
- **Version**: Portage's form of `VERSION`: `0.3.1` as it is, `0.3.1-rc.1` as `0.3.1_rc1`, and a pre-release that is none of `alpha`, `beta`, `pre`, `rc` as `_pre` (`0.3.0-dev` is `0.3.0_pre`). The version is the ebuild's file name, so `dev/set-version X.Y.Z` renames the release ebuilds and writes `VICTI_VERSION` (the tag's form) inside; `dev/set-version --check` and `generate.py --check` fail when they disagree with `VERSION`.
- **Manifests**: thin (distfiles only). There is none yet: a Manifest needs the tag tarballs, which exist once a release is tagged. Then, in a Gentoo system with the overlay: `python3 packaging/gentoo/gentoo.py crates`, `pkgdev manifest` (or `ebuild NAME-X.Y.Z.ebuild manifest` in each package), commit. The live ebuilds need none.
- **Licences**: each `LICENSE` is the package's own licences from the Arch recipe in Gentoo's names, and the licences of the crates its programs compile in (`CRATE_LICENCES` in `gentoo.py`, from `../third-party-notices.py --report`); the notices themselves are installed with every program.

## Dependencies, Arch to Gentoo

Every name the Arch recipe depends on and what it is in Gentoo's tree. Unlike XBPS, Portage does not find linked libraries by itself: the ones a part links are in its `DEPEND` and `RDEPEND`. Written by `generate.py` from `gentoo.py`; `gentoo.py atoms TREE` checks every atom against a checkout of `::gentoo`.

<!-- dependency table: written by packaging/aur/generate.py from packaging/gentoo/gentoo.py -->
| Arch | Kind | Used by | Gentoo | In Gentoo |
|---|---|---|---|---|
| `cargo` | build | makedepends | - | cargo.eclass: dev-lang/rust or rust-bin, 1.91 or newer |
| `clang` | build | makedepends | `llvm-core/clang` | libclang for bindgen (victi-portal: PipeWire), through llvm-r1.eclass |
| `fontconfig` | build | makedepends | `media-libs/fontconfig` | DEPEND of the packages that link it |
| `gcc-libs` | build | makedepends | - | in the system set |
| `git` | build | makedepends | - | git-r3.eclass for 9999; a release needs none (Vitreus's source is a tarball of its commit) |
| `glibc` | build | makedepends | - | in the system set |
| `just` | build | makedepends | `dev-build/just` | same |
| `libdrm` | build | makedepends | `x11-libs/libdrm` | DEPEND of the packages that link it |
| `libglvnd` | build | makedepends | `media-libs/libglvnd` | run time only: nothing is built against it |
| `libinput` | build | makedepends | `dev-libs/libinput` | DEPEND of the packages that link it |
| `libxkbcommon` | build | makedepends | `x11-libs/libxkbcommon` | DEPEND of the packages that link it |
| `mesa` | build | makedepends | `media-libs/mesa` | DEPEND of the packages that link libgbm |
| `pam` | build | makedepends | `sys-libs/pam` | DEPEND of the packages that link it |
| `pipewire` | build | makedepends | `media-video/pipewire` | DEPEND of victi-portal |
| `python` | build | makedepends | `dev-lang/python` | python-any-r1.eclass |
| `seatd` | build | makedepends | `sys-auth/seatd` | DEPEND of limen |
| `systemd-libs` | build | makedepends | `virtual/libudev` | DEPEND of limen |
| `wayland` | build | makedepends | `dev-libs/wayland` | DEPEND of the packages that link it |
| `vulkan-icd-loader` | check | checkdepends | `media-libs/vulkan-loader` | not used: the ebuilds do not run the tests |
| `vulkan-swrast` | check | checkdepends | `media-libs/mesa[video_cards_lavapipe]` | not used: the ebuilds do not run the tests (RESTRICT=test) |
| `awww` | run | victi-session (optional) | `gui-apps/awww` | not in ::gentoo; in the GURU overlay |
| `brightnessctl` | run | scaena (optional), victi-shell (optional), victi-session (optional), victi (optional) | `app-misc/brightnessctl` | not in ::gentoo; in the GURU overlay |
| `cava` | run | victi-session (optional) | `media-sound/cava` | same |
| `cliphist` | run | victi-session (optional) | `app-misc/cliphist` | not in ::gentoo; in the GURU overlay |
| `dbus` | run | victi-portal, victi-session, victi | `sys-apps/dbus` | same; the system bus is an OpenRC service |
| `ffmpeg` | run | victi-session (optional) | `media-video/ffmpeg` | same |
| `fontconfig` | run | metator, scaena, victi-settings | `media-libs/fontconfig` | same |
| `foot` | run | victi-shell (optional), victi | `gui-terms/foot` | same |
| `gcc-libs` | run | limen, metator, scaena, victi-shell, victi-greeter, victi-portal, victi-config, victi-session, victi-settings | - | in the system set (sys-devel/gcc) |
| `glibc` | run | limen, metator, scaena, victi-shell, victi-greeter, victi-portal, victi-config, victi-session, victi-settings | - | in the system set (sys-libs/glibc; musl profiles are untested) |
| `greetd` | run | victi-greeter | `gui-libs/greetd` | same; its user is greetd (Arch: greeter) |
| `grim` | run | victi-session (optional) | `gui-apps/grim` | same |
| `hicolor-icon-theme` | run | victi-settings | `x11-themes/hicolor-icon-theme` | same |
| `hyprsunset` | run | victi-session (optional) | - | MISSING in ::gentoo and GURU: the look's Night mode switch does nothing |
| `imagemagick` | run | victi-session (optional) | `media-gfx/imagemagick` | same |
| `inter-font` | run | victi-shell, victi | `media-fonts/inter` | not in ::gentoo; in the GURU overlay: without it text is drawn in the face fontconfig chooses |
| `iris-colors` | run | victi-session (optional) | - | MISSING in ::gentoo (on Arch only in the AUR): the palette comes from VictiDE's generator |
| `libdrm` | run | victi-portal | `x11-libs/libdrm` | same |
| `libglvnd` | run | scaena | `media-libs/libglvnd` | same (EGL, opened at run time) |
| `libinput` | run | limen | `dev-libs/libinput:=` | same |
| `libpipewire` | run | victi-portal | `media-video/pipewire:=` | part of pipewire |
| `libpulse` | run | scaena (optional) | `media-libs/libpulse` | same (pactl) |
| `libxkbcommon` | run | limen, metator, scaena, victi-shell, victi-greeter, victi-portal, victi-settings | `x11-libs/libxkbcommon` | same |
| `mesa` | run | limen, victi-portal | `media-libs/mesa[opengl]` | libgbm, which Mesa builds with USE=opengl |
| `networkmanager` | run | victi-shell (optional), victi (optional) | `net-misc/networkmanager` | same |
| `pam` | run | metator, scaena, victi-shell, victi-greeter, victi-portal, victi-settings | `sys-libs/pam` | same; /etc/pam.d/login is pambase's |
| `pipewire` | run | victi-portal, victi | `media-video/pipewire` | same |
| `pipewire-pulse` | run | victi | `media-video/pipewire[sound-server]` | pipewire with USE=sound-server |
| `playerctl` | run | victi-session (optional) | `media-sound/playerctl` | same |
| `polkit` | run | scaena, victi | `sys-auth/polkit` | same |
| `power-profiles-daemon` | run | victi (optional) | `sys-power/power-profiles-daemon` | same |
| `python` | run | victi-session (optional) | `dev-lang/python` | same |
| `python-gobject` | run | victi-session (optional) | `dev-python/pygobject` | renamed |
| `python-numpy` | run | victi-session (optional) | `dev-python/numpy` | renamed |
| `python-pillow` | run | victi-session (optional) | `dev-python/pillow` | renamed |
| `seatd` | run | limen, victi | `sys-auth/seatd:=[elogind?,systemd?]` | libseat; its logind backend is elogind's or systemd's by the flag, else seatd's own daemon |
| `slurp` | run | victi-session (optional) | `gui-apps/slurp` | same |
| `socat` | run | victi-session (optional) | `net-misc/socat` | same |
| `systemd` | run | victi-shell, victi-greeter, victi-session | `elogind? ( sys-auth/elogind ) systemd? ( sys-apps/systemd )` | the login manager: by USE flag, none without both (seatd alone) |
| `systemd-libs` | run | limen | `virtual/libudev:=` | libudev: systemd's or systemd-utils' |
| `tesseract` | run | victi-session (optional) | `app-text/tesseract` | same |
| `udisks2` | run | victi-session (optional) | `sys-fs/udisks` | renamed |
| `upower` | run | victi (optional) | `sys-power/upower` | same |
| `util-linux` | run | victi-shell | `sys-apps/util-linux` | same |
| `vulkan-driver` | run | limen, metator, scaena, victi-shell, victi-greeter, victi-portal, victi-settings, victi | `\|\| ( media-libs/mesa[vulkan] x11-drivers/nvidia-drivers )` | no virtual for it: Mesa with USE=vulkan (and VIDEO_CARDS), or NVIDIA's |
| `vulkan-icd-loader` | run | limen, metator, scaena, victi-shell, victi-greeter, victi-portal, victi-settings, victi | `media-libs/vulkan-loader` | renamed; opened at run time |
| `wayland` | run | limen, metator, scaena, victi-shell, victi-greeter, victi-settings | `dev-libs/wayland` | same |
| `wf-recorder` | run | victi-session (optional) | `gui-apps/wf-recorder` | same |
| `wireplumber` | run | scaena (optional), victi-shell (optional), victi-portal (optional), victi-session (optional), victi | `media-video/wireplumber` | same |
| `wl-clipboard` | run | victi-session (optional) | `gui-apps/wl-clipboard` | same |
| `xdg-desktop-portal` | run | victi-portal, victi | `sys-apps/xdg-desktop-portal` | same |
| `xdg-desktop-portal-gtk` | run | victi-portal, victi | `sys-apps/xdg-desktop-portal-gtk` | same |
| `xdg-utils` | run | scaena (optional), victi-settings (optional), victi | `x11-misc/xdg-utils` | same |
| `xkeyboard-config` | run | victi-settings | `x11-misc/xkeyboard-config` | same |
| `xwayland-satellite` | run | limen (optional), victi | `gui-apps/xwayland-satellite` | not in ::gentoo; in the GURU overlay: without it X11 programs do not run |
| `yt-dlp` | run | victi-session (optional) | `net-misc/yt-dlp` | same |
| - | build | (Arch: base-devel) | `virtual/pkgconfig` | the -sys crates find their libraries with it |
<!-- end of the dependency table -->

## Building without Gentoo

`rootfs.sh` makes a Gentoo root file system in a directory and enters it without root:

```
packaging/gentoo/rootfs.sh fetch ~/gentoo-root        # the current stage3 (amd64, OpenRC), verified, unpacked
packaging/gentoo/rootfs.sh enter ~/gentoo-root -- emerge-webrsync
packaging/gentoo/rootfs.sh enter ~/gentoo-root --bind "$PWD/packaging/gentoo:/var/db/repos/victide" -- bash
packaging/gentoo/rootfs.sh remove ~/gentoo-root       # everything is below that directory
```

`fetch` verifies before it unpacks: the stage3's detached signature and its signed list of digests with Gentoo's release key (taken from Gentoo's key bundle over https and accepted only with the fingerprint the script holds), then the tarball's SHA512 and BLAKE2B against that list. `enter` is a user namespace that maps the caller to root and the caller's subordinate ids (`/etc/subuid`) to the other users, with bubblewrap for the mounts: Portage changes owners and drops to its own user while it builds, which the one-user namespace of `../void/rootfs.sh` cannot do. Inside, Portage's own sandboxes work as on a real system (`sandbox`, `usersandbox`, `network-sandbox`). `remove` deletes from inside the namespace, since the files of other users in it are not the caller's to delete.

Inside, once (the test of "What was tested"; about 8 GB with the distfiles and the binary packages):

```
emerge-webrsync
eselect profile set default/linux/amd64/23.0/desktop
cat >> /etc/portage/make.conf <<'E'
FEATURES="getbinpkg binpkg-request-signature"
MAKEOPTS="-j4"
E
printf '[victide]\nlocation = /var/db/repos/victide\nauto-sync = no\n' > /etc/portage/repos.conf/victide.conf
echo '*/*::victide **' > /etc/portage/package.accept_keywords/victide
printf 'media-libs/mesa vulkan video_cards_lavapipe\nmedia-video/pipewire sound-server\n' > /etc/portage/package.use/victide
emerge --ask dev-util/pkgcheck dev-util/glib-utils
(cd /var/db/repos/victide && pkgcheck scan)       # pkgcheck wants [gentoo] in /etc/portage/repos.conf too
emerge --ask gui-wm/victi gui-apps/victi-greeter
```

## What was tested

On 2026-12-13, without a Gentoo installation: a stage3 (amd64, OpenRC, `20261206T170153Z`, verified by `rootfs.sh fetch`) entered without root on another Linux, the tree of that day (`emerge-webrsync`), the profile `default/linux/amd64/23.0/desktop` (so `USE=elogind`), `media-libs/mesa` with `vulkan` and `VIDEO_CARDS=lavapipe`, dependencies from Gentoo's binary packages where their USE flags fit (`--getbinpkg`; Rust is `dev-lang/rust-bin`). Portage ran with its own sandboxes on (`sandbox usersandbox userpriv network-sandbox ipc-sandbox pid-sandbox`). The nine repositories were local copies of their `main` (`EGIT_OVERRIDE_REPO_VICTIDE_NAME`), not GitHub's.

- **QA**: `pkgcheck scan` (0.10.50) on the overlay reports only `MissingManifest` for the release ebuilds (see "Manifests"). `gentoo.py atoms` finds every atom of the map in the tree.
- **The live ebuilds**: all eleven were built and merged with `emerge gui-wm/victi gui-apps/victi-greeter`: fetched and vendored in `src_unpack`, compiled with `--frozen` inside the network sandbox. 711 files, no file in two packages, no systemd unit, no program linked to libsystemd; every program answers `--version` with its repository's commit, and `victi-session --version --all` finds them all. `tmpfiles` made the login screen's directories for the user `greetd` with their modes. Portage's QA notice about an unexpected directory is meant: `/usr/share/doc/NAME` is not `/usr/share/doc/${PF}` ("Paths are the same as everywhere").
- **The release ebuilds**: two of them, the smallest and the compositor (`gui-apps/victi-config`, `gui-wm/limen`), through `ebuild ... manifest clean install` (every phase up to the image, not merged) with "tag tarballs" made by `git archive` from the local repositories, the crates of `CRATES` fetched from crates.io by Portage, then built offline: limen's image holds exactly the files of its live package, victi-config's the same eleven. The other nine release ebuilds were only checked by pkgcheck.
- **A headless session** from the installed packages (`../arch/smoke-test.sh /` inside the root file system as an ordinary user, lavapipe, no session bus, no login manager, the welcome tour switched off as the test expects a desktop without it): victi-session starts limen (headless), metator, the shell and the lock; the bar and the dock show, foot is tiled with a frame, the window menu, the launcher, a screenshot, victi-settings, two keyboard layouts, Caps Lock, fullscreen, ten output plug cycles, twenty mode changes, Super+Return, victi-greeter's checks without greetd and the lock all pass. One check failed, of timing: an animation (the overview closing) drew fewer frames than the test asks for, on a machine with a load of 30 and software rendering. The portal is not started without a session bus, as the launcher says.

**Found on the way**, outside the overlay:

- `sys-apps/xdg-desktop-portal-1.20.4-r1` did not configure in the bare stage3 until `dev-util/glib-utils` (`glib-mkenums`) was installed: a missing build dependency in Gentoo's ebuild, or in the binary package of glib.
- The headless test's default name for lavapipe's ICD file is Arch's (`lvp_icd.json`); Gentoo's is `lvp_icd.x86_64.json`, so `VK_ICD_FILENAMES` must be set. The same holds for the tests of limen that start it as a program of its own (`../void/README.md`, "What was tested"); they were not run here.
- That test also expects the test user's shell to set the terminal's title (`user@host`), which Gentoo's bash does and a plain `sh` does not, and a desktop without the first-login welcome tour, which holds the keyboard until it is closed.

**Not tested**: anything on a Gentoo installation: a session on real hardware with the DRM backend and elogind or seatd, greetd with victi-greeter through `display-manager-init`, PAM (the lock, `pam_elogind`), polkit, PipeWire, the portal (D-Bus activation, screen sharing), XDG autostart. `USE=systemd` and a systemd profile (the ebuilds were only built with `elogind`); `USE=-elogind -systemd`. The release ebuilds against GitHub's tarballs, and their Manifests (there is no tag yet). The test suites (`RESTRICT=test`). musl, hardened and LLVM profiles, other architectures, cross builds. The packages of GURU the notes name.

**The first real installation test** needs a Gentoo machine or virtual machine (amd64, OpenRC with elogind, a GPU with a Mesa Vulkan driver, or a virtual one with Vulkan, or lavapipe for a slow start): add the overlay, `emerge gui-wm/victi`, enable `dbus` and `elogind`, log in on a text console and run `victi-session`; then greetd with `gui-apps/victi-greeter`; then the same on a systemd profile with `USE=systemd`.
