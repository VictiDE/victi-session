# 3. Installing

On Arch Linux, a release is installed from its packages with the installer attached to it: the first section. The rest of this chapter describes what `victi-session`'s `just` recipes do on `main`: build, install, uninstall, from source. (`packaging/` in the repository has the recipe of the Arch packages and skeletons for other distributions; see its README and "Packages and upgrading" below.) Read chapter 2 first: do not install a desktop you have not seen run.

## From a release, on Arch Linux

Every release of VictiDE (`vX.Y.Z`, [the releases of victi-session](https://github.com/VictiDE/victi-session/releases)) carries the Arch Linux packages (x86_64), their `SHA256SUMS`, signatures by VictiDE's release key (`SHA256SUMS.sig`, one `.sig` for each package and one for the installer), the key itself (`victide-release.asc`), and `install-victi.sh`, which installs exactly that release. Download it and run it as yourself, not as root:

```
curl -fLO https://github.com/VictiDE/victi-session/releases/latest/download/install-victi.sh
bash install-victi.sh --dry-run
bash install-victi.sh
```

It is a file you can read before you run it, and it never pipes anything from the network into a shell. What it does, in order, stopping with a message and having changed nothing when a step fails:

1. Checks the system: Arch Linux or a distribution built on it (`ID` or `ID_LIKE` in `/etc/os-release`), x86_64, pacman, not run as root, the tools it uses (`curl`, `sha256sum`, `gpgv`, ...), free space.
2. Downloads `SHA256SUMS` and `SHA256SUMS.sig` over HTTPS from the release into a new private temporary directory (removed when it ends) and checks the signature with `gpgv` against the release key the installer carries, in a keyring it makes for that alone in its temporary directory: never your keyring or pacman's, and no key server. A missing signature, a bad one, one by another key, an expired or revoked key, or no `gpgv`: it stops there, before it reads a line of `SHA256SUMS`.
3. Downloads the eleven packages; `SHA256SUMS` must list exactly the release's packages, one build of each. Checks every package against `SHA256SUMS` and refuses a changed, missing or extra one.
4. Lists what it will install, what is installed now, and the questions pacman will ask, then says it is going to use sudo and runs one command as root: `sudo pacman -U -- PACKAGES...`. All packages are one transaction, so the parts are never of two versions; pacman takes what they depend on from your distribution's repositories and asks before it changes anything. It never forces (`--overwrite`, `--nodeps`).
5. Prints what is left to do: log out and in after an upgrade, how to start the session, the login screen.

It does not touch display managers, services or anyone's settings. Arch Linux is rolling and the packages are built against the libraries of the release's day: bring the system up to date (`sudo pacman -Syu`) first.

| Option | |
|---|---|
| `--dry-run` | every check and the download, then the command it would run; changes nothing, needs no root |
| `--version X.Y.Z` | another release |
| `--download-only [--dir PATH]` | download and check, save the files (in `./victi-X.Y.Z` by default), install nothing |
| `--dir PATH` | install from files downloaded before (no download of VictiDE's files; pacman may still fetch dependencies); `SHA256SUMS.sig` must be there too |
| `--no-verify-signature` | with `--dir` only: do not check `SHA256SUMS.sig`, and say so in large letters. For packages you built and put together yourself (`release-assets.sh --unsigned`), which nothing else could vouch for; a download is never installed without its signature |
| `--no-greeter` | leave out `victi-greeter`, the login screen (upgraded all the same when it is installed) |
| `--yes` | pacman does not ask (`--noconfirm`) |
| `--uninstall` | remove VictiDE's packages (`sudo pacman -R`); your settings in `~/.config/victi/` stay, and so do the packages pacman installed for them (`pacman -Qdt` lists those nothing needs any more) |

**Upgrades.** The same command installs a newer release over an older one. From 0.2.4 and older, whose meta package was `victide`: pacman asks `victi and victide are in conflict. Remove victide? [y/N]`, answer y; nothing else is removed. With packages of the `victi-git` or `victi-bin` recipes installed, it asks the same for each of them. `--yes` cannot answer those (pacman's `--noconfirm` takes "no"), so the installer refuses `--yes` while they are installed. With `--yes`, pacman also picks the first provider of a choice it would ask about, such as the Vulkan driver: install yours first.

**What the check proves, and what it does not.** That `SHA256SUMS` was signed with VictiDE's release key and that the packages are the files it lists, unchanged and complete. It finds a broken, partial or mixed download, and files changed or replaced anywhere between the signing and your machine: on a mirror or cache, on the way, or some of a release's files swapped on the release page. It is no proof against someone who can replace the release page's installer too: the installer brings the key that checks the files beside it. Two things close that gap:

- **Compare the fingerprint.** `bash install-victi.sh --help` prints the fingerprint of the key it carries. The same fingerprint is published in victi-session's README, in this chapter, and on the VictiDE organisation's profile on GitHub (github.com/VictiDE). They are all on GitHub, so someone who controls VictiDE's account there could change them all; what they do give is a second look from a different place, and a fingerprint you can keep and compare again later, from a copy of this manual, an installed package (`/usr/share/doc/victi-session/manual/`) or someone who checked before you.

  Release key fingerprint: `03CDAD9102B2D4D4F5C47D937DCFBB8B37631045`

- **Continuity.** Every release is signed with the same key, and so is its installer (`install-victi.sh.sig`). Once you have checked a release, you can check the next installer with the key you already have, before you run it:

  ```
  gpg --import victide-release.asc                   # once; the file you checked before
  curl -fLO https://github.com/VictiDE/victi-session/releases/latest/download/install-victi.sh
  curl -fLO https://github.com/VictiDE/victi-session/releases/latest/download/install-victi.sh.sig
  gpg --verify install-victi.sh.sig install-victi.sh  # "Good signature from VictiDE release ..."
  ```
  When the key is replaced (it expires, or is lost), the release that brings the new one says so in its notes, and the new key is signed with the old one: `gpg --check-signatures NEW-FINGERPRINT` shows that certification once both are imported.

**Checking by hand**, without the installer: download the files of a release into a directory, then

```
gpg --show-keys victide-release.asc       # the fingerprint: compare it, as above
gpg --import victide-release.asc
gpg --verify SHA256SUMS.sig SHA256SUMS    # "Good signature" from VictiDE's release key
sha256sum -c SHA256SUMS                   # every package: OK
```

**pacman can check the packages itself.** Each package has its own signature beside it (`PACKAGE.pkg.tar.zst.sig`, made the way `makepkg --sign` makes them). pacman checks a file's signature when `FILE.sig` lies beside it, against its own keyring, which holds only the keys you or your distribution put there. To have it check VictiDE's packages, add the release key to that keyring once, as root, after comparing its fingerprint:

```
sudo pacman-key --add victide-release.asc
sudo pacman-key --lsign-key FINGERPRINT   # the release key fingerprint above
sudo pacman -U ./*.pkg.tar.zst            # in the directory of the packages and their .sig files
```

Know what that means: pacman then accepts packages signed with this key from any repository or file, as it does for your distribution's packagers. `sudo pacman-key --delete FINGERPRINT` takes it away again. Without the key in pacman's keyring, a `.sig` beside a package makes pacman refuse it (or offer to look the key up on a key server), so `install-victi.sh` never puts them there: it checks the release with the signature of `SHA256SUMS`, and it never touches pacman's keyring.

The login screen, `victi-greeter`, is installed but not enabled: pacman prints its steps (greetd) when it is first installed, and "The login screen" below says more.

## What you need

- Linux, with logind (or seatd) for the console.
- A Vulkan driver for your GPU.
- A Rust toolchain. The code uses edition 2024 and let-chains, so Rust 1.88 or newer. The project does not state a minimum.
- [`just`](https://github.com/casey/just), `git`, `sh`.
- Development files for libwayland, libxkbcommon, libinput, libudev, libseat, libgbm, PAM and PipeWire. This is inferred from the `Cargo.toml` files and is not an official list.
- To run the full session: `xwayland-satellite` (X11 programs), a terminal (`foot`, or any other: section "Default applications" of chapter 4), `xdg-desktop-portal` and `xdg-desktop-portal-gtk` (the file chooser comes from it), PipeWire, and a D-Bus session bus. The session starts without them, and the matching function is missing: no X11 programs without `xwayland-satellite`, `Super+Return` does nothing without a terminal (any installed one is taken; recipe 4 chooses one), no dark GTK programs, screenshots or screen sharing without the portal and PipeWire.

## Build

The repositories must sit side by side, as in chapter 2:

```
git clone https://github.com/VictiDE/victi-session.git
cd victi-session
sh dev/setup.sh
just build
```

`just build` runs `cargo build --release` in limen, metator, scaena, victi-shell's supervisor (`victi-shell`), lock (`victi-lock`) and greeter (`victi-greeter`, `victi-greeter-session`), victi-portal, victi-config and the launcher (`victi-session`). It does not build victi-settings, the Settings app (chapter 6.12); `just install` does not install it either. Build it from its own checkout when you want it.

Two things to know:

- It builds what is in the sibling directories. They should all be on `main`. The submodules in `repos/` record an older set; `just layout=repos build` builds that, and this manual does not describe it.
- The login screen's files are installed, but nothing switches your display manager to it. See "The login screen" below.

`just check` runs formatting, lints and tests everywhere. You do not need it to install.

## Install

```
just install /usr
```

Run it as root, or collect the files in a directory for a package:

```
sudo just install /usr
DESTDIR=/tmp/pkg just install /usr
```

`just install PREFIX` needs the build to exist. It copies:

| What | Where (under `PREFIX`; `/etc` for `/usr`, `PREFIX/etc` otherwise) |
|---|---|
| `limen`, `metator`, `scaena`, `victi-shell`, `victi-lock`, `victi-greeter`, `victi-greeter-session`, `victi-config`, `victi-session`, `victi-look`, `victi-plugin` | `bin/` |
| `victi-hypr`, with the links `hyprctl` and `pleamar` (for looks that are shells written for pleamar; never on `PATH`) | `lib/victi/compat/bin/` |
| `victi-portal` | `lib/victi-portal` (it is started by D-Bus or by the session, not from `PATH`) |
| Every scene directory of victi-shell (bar, lib, wm, notifications, launcher, lock, wallpaper, osd, session, screenshot, clipboard, greeter: whatever has a scene in it) | `share/victi/scenes/` |
| The session entry for display managers | `share/wayland-sessions/victi.desktop` |
| The wallpapers that come with VictiDE (`victi-tide.png`, the default; `victi-blinds.png`, `victi-light.png`) | `share/victi/wallpapers/` |
| The looks that come with VictiDE (`victi`, the default, and `victi-classic`), and what opens a `.victilook` file | `share/victi/looks/`, `share/mime/packages/victi-look.xml`, `share/applications/victi-look-install.desktop` |
| The plugins that come with VictiDE (calculator, clipboard history, weather and the others; all off until you turn them on), and what opens a `.victiplugin` file | `share/victi/plugins/`, `share/mime/packages/victi-plugin.xml`, `share/applications/victi-plugin-install.desktop` |
| The look `vitreus` (a third-party shell; see below), only when `just look-vitreus` made its package first | `share/victi/looks/vitreus/` |
| The default settings as files | `share/victi/defaults/*.toml` |
| The greeter's system user and state directory (`victi-greeter.sysusers.conf`, `victi-greeter.tmpfiles.conf`) | `lib/sysusers.d/`, `lib/tmpfiles.d/` |
| An example `greetd` configuration, for you to read and copy; it is never put in `/etc/greetd` | `share/victi/greeter/greetd-config.toml` |
| The portal's files | `share/xdg-desktop-portal/portals/victi.portal`, `share/xdg-desktop-portal/victi-portals.conf`, `share/dbus-1/services/org.freedesktop.impl.portal.desktop.victi.service` |
| `victi-portal.service` and `victi-session.target` | `lib/systemd/user/` |
| The PAM service of the lock | `/etc/pam.d/victi-lock` |
| A list of everything installed, as the paths of the installed system (without `DESTDIR`) | `share/victi/install-manifest` |

`just uninstall PREFIX` removes exactly the files in that manifest.

The Arch packages also carry the look `vitreus` ([Vitreus](https://github.com/natepayn3/Vitreus) by natepayn3, patched to run on VictiDE). Its source is not in VictiDE's repositories, so making it is a step of its own, and the only one that uses the network after `dev/setup.sh`:

```
just look-vitreus                 # clones upstream's pinned commit, checks it, patches and packs it
just install /usr                 # now installs the look too
```

`just look-vitreus DIR` takes a checkout of that commit instead of cloning. Without the step, `just install` says that the look was left out and installs everything else; you can also install the package for yourself alone later (`victi-look install FILE`).

The installed session needs no settings files. Without any file in `~/.config/victi/`, every part uses victi-config's defaults, which make a usable session. The files in `share/victi/defaults/` are those defaults with comments. To change something, copy them:

```
mkdir -p ~/.config/victi
cp /usr/share/victi/defaults/*.toml ~/.config/victi/
victi-config check
```

You can also copy only the file you want to change, and delete everything in it but the keys you change. Chapter 6 explains the files.

## Logging in

### From a display manager

`just install` puts `victi.desktop` in `share/wayland-sessions/`. Any display manager that lists Wayland sessions will then offer "VictiDE". It runs `victi-session`, which starts limen on DRM, then metator, the shell, the lock daemon and the portal.

On the test machine, a login through SDDM worked. The project has not chosen a reference display manager, and has not tried others. If your display manager does not list the session, check that the file is where it looks (`/usr/share/wayland-sessions/`). The session needs a logind session with a seat, which a display manager gives it.

### From a console

Log in on a text console, then:

```
exec victi-session
```

`exec` replaces your login shell with the session, so that no logged-in shell is waiting on that console behind a locked screen (chapter 2).

With no Wayland display in the environment, the launcher uses the DRM backend. Chapter 2 explains the options and how to get out.

### Environment the session sets

The launcher gives every part `XDG_CURRENT_DESKTOP=victi:X-victi`, `XDG_SESSION_DESKTOP=victi`, `XDG_SESSION_TYPE=wayland`, `DESKTOP_SESSION=victi`, `MOZ_ENABLE_WAYLAND=1`, `ELECTRON_OZONE_HINT=auto`, and `QT_QPA_PLATFORMTHEME=xdgdesktopportal` (unless you set your own Qt theme), plus `WAYLAND_DISPLAY` and, when X11 is on, `DISPLAY`. It imports them into your systemd user manager and the D-Bus activation environment, and starts `victi-session.target`. That target pulls in `graphical-session.target` and XDG autostart (`~/.config/autostart/*.desktop` and `/etc/xdg/autostart/*.desktop`, with `OnlyShowIn=` checked against `victi` and `X-victi`).

So services and autostart entries that follow the usual graphical-session rules start with VictiDE. There is no VictiDE-specific autostart. To start a program with the session, give it an XDG autostart entry or a systemd user unit `WantedBy=graphical-session.target`.

## The login screen

VictiDE has its own login screen, `victi-greeter`, a greeter for [greetd](https://git.sr.ht/~kennylevinsen/greetd). State of it:

- It exists on victi-shell's `main`, with tests against a fake `greetd`.
- It has **not** been run with a real `greetd` on a real machine. It has run under greetd's own program without a VT (victi-shell's `greeter/tests/real-greetd/`: real PAM conversation, session start, restart). victi-shell's `greeter/README.md` ends with a checklist of what only a real machine can show; `packaging/greetd/` of this repository has the scripts and the supervised procedure for that first run (a check, the configuration, a trial on a spare VT next to the running display manager, the switch and the way back).
- `just install` installs its programs, its scene, and the sysusers and tmpfiles snippets (table above), but not `greetd` itself, its configuration, or the switch of your display manager. That is what is left to do by hand, as root: install `greetd`; run `systemd-sysusers` and `systemd-tmpfiles --create` for the two snippets, which make the `greeter` user and its state directory; put a `greetd` configuration in `/etc/greetd/config.toml` (the sample is `share/victi/greeter/greetd-config.toml`: it sends the login screen's output to the journal, `journalctl -b -t victi-greeter`, since greetd would connect it to the VT); then switch your display manager to `greetd`. Read the greeter's README in full before you do any of it: it is written for Arch Linux and its install section lists the same steps as copy commands. A wrong display manager switch can leave you at a text console; know how to switch back (`systemctl disable greetd; systemctl enable --force <your old display manager>`).

What the screen does, from its README: lists the users (picture or initials), asks the questions PAM asks, lists the Wayland and X sessions (VictiDE first), has suspend, restart and power off, an accessibility menu (high contrast, large text, reduced motion, light appearance), works on every monitor, and remembers the last user and session.

Its settings are the system's `/etc/victi/victi.toml` (the `[appearance]` table) and `/etc/victi/limen.toml` (keyboard layouts, outputs). The wrapper also takes the keyboard layouts that `localectl set-x11-keymap` keeps.

## Packages and upgrading

`packaging/aur/victi/PKGBUILD`, the recipe of the packages a release carries, makes one package for each part (`limen`, `limen-protocols`, `metator`, `scaena`, `victi-shell`, `victi-portal`, `victi-config`, `victi-session`, `victi-settings`, and `victi-greeter`, which is optional and needs greetd) and a `victi` package (called `victide` up to 0.2.4) that depends on all of them but the greeter. Unlike `just install`, the packages include the Settings app. To build them yourself from a release's tags, `git clone --branch vX.Y.Z https://github.com/VictiDE/victi-session.git`, then `makepkg -si` in `packaging/aur/victi` (it runs the tests too, which take long; `--nocheck` skips them); `just package-arch` builds them from the repositories on your machine; `packaging/README.md` says how, and what a Fedora or Nix package would need. For Gentoo there is an overlay with an ebuild for each of these packages (`packaging/gentoo/`, its README: how to add it, the USE flags `elogind` and `systemd`, what to enable with OpenRC); it is new and little tested: the ebuilds were built in a Gentoo root file system, and no session has yet run on a Gentoo installation. For Void Linux there is an experimental xbps-src template (`packaging/void/`, its README): it builds, but has not yet been tried on a Void installation, and a session there still lacks what systemd's user manager does elsewhere (autostart). It is also the recipe meant for the AUR, where VictiDE is not yet: once it is, `yay -S victi` (or `paru -S victi`) will build and install it, `victi-git` will follow `main` and `victi-bin` install the release's packages.

The packages depend on each other at the same version, so a partial upgrade is refused. The rule for upgrading, from packages or from source, is:

- **All parts together, from one set of revisions.** With packages: one `pacman -U` for every file (what `install-victi.sh` does).
- **Log out first.** End the VictiDE session (session menu, Log out), install from a console or over ssh, then log in again. A running session keeps its old programs in memory, but whatever it starts after the install (a restarted part, a scene, the lock's picture) comes from the new files.
- **Coming from 0.1.0:** limen 0.1.0 and metator 0.2.x cannot talk to each other at all, and a `metator.toml` that is a copy of 0.1.0's defaults hides every key added since. Make it again with `victi-config defaults metator > metator.toml` (keep the old file), and mark the primary monitor in `limen.toml`. Settings files from 0.2.0 on need nothing.

`packaging/UPGRADE-0.2.3.md` has the exact commands for 0.2.3, from 0.1.0 and from 0.2.2, and what was checked; `packaging/CHANGELOG.md` says what each release changed. Chapter 9 ("After an upgrade") says what you see when parts are mixed.

To update from source, pull the repositories, `just build`, and `just install` again, with the session ended. To remove: `sudo just uninstall /usr`.
