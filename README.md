<p align="center">
  <img src="docs/pictures/victide-logo.svg" alt="VictiDE logo" height="112">
</p>

<h1 align="center">victi-session</h1>

<p align="center">The VictiDE session launcher, the build of all nine parts, the packaging and the user manual.</p>

VictiDE is a desktop environment for Linux on Wayland, written in Rust and made of nine repositories. This one is the front door: it holds `victi-session`, the launcher that starts the other parts and keeps them running, the recipes that build and install all nine together, the packaging, the end-to-end tests and the user manual. If you want to try or install VictiDE, start here.

```mermaid
flowchart TD
    victi_session["victi-session<br/>launcher: starts the parts, keeps them running"]
    apps["applications<br/>X11 programs through xwayland-satellite"]
    limen["limen<br/>compositor"]
    limen_protocols["limen-protocols<br/>the limen_* protocol XML that limen and its clients share"]
    metator["metator<br/>window manager"]
    victi_shell["victi-shell<br/>bar, dock, lock, ..."]
    victi_portal["victi-portal<br/>screenshots, screen casts"]
    xdp["xdg-desktop-portal"]
    scaena["scaena<br/>scene runtime: draws their frames, panels and dialogs"]
    victi_settings["victi-settings<br/>the Settings window"]
    victi_config["victi-config<br/>settings schema and defaults"]
    files[("~/.config/victi/*.toml")]

    victi_session -->|"starts"| limen
    victi_session -.->|"starts"| metator
    victi_session -.->|"starts"| victi_shell
    victi_session -.->|"starts"| victi_portal
    apps -->|"Wayland"| limen
    metator -->|"window management, one client only"| limen
    victi_shell -->|"layer shell, glass"| limen
    victi_portal -->|"screen capture"| limen
    victi_portal <-->|"D-Bus"| xdp
    limen --- limen_protocols
    metator -->|"drawn with"| scaena
    victi_shell -->|"drawn with"| scaena
    victi_portal -->|"drawn with"| scaena
    victi_settings -->|"drawn with"| scaena
    victi_settings -->|"writes"| files
    files -->|"read by every part through"| victi_config

    classDef here stroke:#888,stroke-width:4px
    class victi_session here
```

You are here: **victi-session** (the node with the thick border). Solid arrows point from a client to what it uses; the launcher starts every part.

![The VictiDE desktop: the bar, two desktop widgets and the dock over the default wallpaper](docs/pictures/desktop.jpg)

![The Settings window on its Appearance page, beside a test window](docs/pictures/settings.jpg)

*Rendered by the end-to-end tests on software Vulkan; the dock entries and the window on the left are placeholders.*

## Status

Version 0.3.1 (all nine VictiDE repositories carry the same version and are released together). Linux on Wayland, x86_64. Tested by the project's own suites on software Vulkan (lavapipe) and on one desktop computer: an NVIDIA GeForce RTX 4060 with NVIDIA's proprietary driver, one monitor, an Arch-based system. **Not tested:** AMD and Intel graphics (Mesa's drivers), laptops, more than one real monitor, sleep and resume, and a real screen reader.

| Tried on the test machine | Not tried |
|---|---|
| A whole session on the console: one monitor, 8 and 10 bits, 60 and 240 Hz | Several real monitors, hot-plug |
| A login through SDDM | Other display managers; VictiDE's own login screen with a real greetd |
| Nested inside niri, KWin and limen itself | Nested inside GNOME |
| Software rendering (lavapipe) and one NVIDIA card | AMD, Intel; Mesa on NVIDIA |
| One switch to another console and back | Sleep and resume; variable refresh rate, HDR |

The whole list is in the manual: [docs/manual/01-what-is-victide.md](docs/manual/01-what-is-victide.md).

## What VictiDE does

- A compositor with a renderer of its own: glass (blur, refraction, tint) under any surface, fractional scale, several monitors, X11 programs through `xwayland-satellite`.
- A window manager with three modes (scrolling columns, tiling, stacking), workspaces per monitor, frames, a switcher, an overview, rules and Luau scripts.
- A shell: bar, dock, launcher, notifications, on-screen display, session menu, screenshots, clipboard history, player, desktop widgets, night light, screen lock.
- Screen sharing and screenshots for applications through xdg-desktop-portal, each asking you first.
- Four TOML files that reload live, and a Settings window that writes them; with no file at all the defaults are a usable session.
- Looks: whole setups of the desktop's appearance, chosen in Settings or with `victi-shell msg look`, and packaged as `.victilook` files with `victi-look`.

In this repository: `launcher/` (the `victi-session` program), `look/` (`victi-look`), `compat/hypr/` (`victi-hypr`, see "Looks" below), `build/justfile`, `dev/`, `packaging/`, `tests/` and `docs/`.

## Install

On Arch Linux (or a distribution built on it), x86_64, from the packages of the [latest release](https://github.com/VictiDE/victi-session/releases/latest), with its installer:

```
curl -fLO https://github.com/VictiDE/victi-session/releases/latest/download/install-victi.sh
bash install-victi.sh --dry-run   # checks, downloads, shows the one pacman command; installs nothing
bash install-victi.sh             # as yourself: it asks sudo for that one `pacman -U`
```

It checks the system, downloads the release's `SHA256SUMS` over HTTPS and checks its signature (`SHA256SUMS.sig`) with `gpgv` against VictiDE's release key, which it carries, then downloads the packages, checks every one against `SHA256SUMS` and installs them all in one `pacman -U` transaction (the parts must all be the same version); pacman brings what they depend on from your repositories and asks its own questions. It configures nothing: `victi-greeter` (the login screen for greetd) is installed but not enabled (`--no-greeter` leaves it out). Then choose "VictiDE" in your display manager, or run `exec victi-session` on a text console. `--help` has the rest: another release, files downloaded before (`--dir`), `--uninstall`. [Manual, chapter 3](docs/manual/03-installing.md).

Every release is signed with VictiDE's release key (OpenPGP): `SHA256SUMS`, each package (for pacman, once the key is in its keyring) and the installer. The signature finds files changed or replaced after they were signed, on a mirror or on the way; since the installer brings the key, compare the fingerprint it prints (`bash install-victi.sh --help`) with this one, and keep the key to check the next release's installer (the manual has the commands, and what this proves and what not).

Release key fingerprint: `03CDAD9102B2D4D4F5C47D937DCFBB8B37631045`

With the Arch recipe instead, built on your machine from the release tags:

```
git clone --branch vX.Y.Z https://github.com/VictiDE/victi-session.git
cd victi-session/packaging/aur/victi
makepkg -si                       # builds, checks and installs every package in one transaction
```

VictiDE is not in the AUR yet; once it is, `yay -S victi` (or `paru -S victi`) will do the same, and `victi-git` and `victi-bin` will follow `main` and the release's packages.

From source:

```
sudo pacman -S --needed base-devel git cargo clang just python fontconfig libdrm libglvnd libinput libxkbcommon mesa pam pipewire seatd systemd-libs wayland
git clone https://github.com/VictiDE/victi-session.git
cd victi-session
sh dev/setup.sh                   # clones the other eight repositories next to this one
just build                        # cargo build --release in every part but victi-settings
sudo just install /usr            # or: DESTDIR=/tmp/stage just install /usr
cd ../victi-settings && cargo build --release && sudo ./install.sh --prefix /usr
```

The build needs Rust 1.91 or newer and a C++ compiler; `just uninstall /usr` removes what `just install /usr` put there. To run a session you also need a Vulkan driver, PipeWire and WirePlumber, polkit, `xdg-desktop-portal` and `xdg-desktop-portal-gtk`, `xwayland-satellite`, `foot` and the Inter font; the meta package depends on all of them. Other distributions: [packaging/README.md](packaging/README.md) has what VictiDE needs in no distribution's terms, and skeletons for Fedora and Nix that have not been built.

## Use

Before installing, you can see the whole desktop as a window of the Wayland desktop you already use, from a built source tree. It touches nothing of your own session:

```
just try                          # add --software to render without the GPU
```

The keys you meet first:

| Key | |
|---|---|
| Super+D | the launcher |
| Super+Return | a terminal |
| Super+Q | close the window |
| Alt+Tab, Super+Tab | the switcher, the overview |
| Super+Space | next window mode: scrolling, tiling, stacking |
| Super+L | lock |

The commands you meet first:

```
victi-session --version --all       # every part's version, installed and running
victi-settings                      # the Settings window
victi-config check                  # validate the files in ~/.config/victi
victi-shell msg session             # the session menu
```

Settings are per user, in `~/.config/victi/`: `victi.toml`, `metator.toml`, `limen.toml` and `shell.toml`. None is needed; the defaults are installed as files to copy in `/usr/share/victi/defaults/`. For example, in `victi.toml`:

```toml
[appearance]
scheme = "light"
```

## Looks

A look is a whole setup of how the desktop looks. Four come with VictiDE: VictiDE (`victi`), Victi Classic (`victi-classic`), Planum (`victi-planum`), a desktop in the classic manner, and Vitrum (`victi-vitrum`), a glass desktop. Others are installed from `.victilook` files:

```
victi-look install FILE.victilook   # lists what the look asks for, then installs it
victi-shell msg look apply ID       # or Settings, Appearance, Look
```

Vitreus is third-party work: a shell written by natepayn3 for pleamar, under the MIT licence (<https://github.com/natepayn3/Vitreus>). VictiDE's repositories do not contain its code: what is here, in `looks/vitreus/`, is a pin of upstream's commit, VictiDE's patches, a few added files and a build recipe (`build.sh`) that makes the look from upstream's tree. The `victi-session` package ships the look so made (Vitreus by its author, with VictiDE's patches) in `/usr/share/victi/looks/vitreus/`, with Vitreus's licence and authorship kept apart from VictiDE's; installing the package only lists it: it is never applied by installation, and asks each person before it first runs (packaging/README.md, "Looks in the packages"). It runs under scaena's pleamar compatibility mode, with `victi-hypr` answering the `hyprctl` calls it makes. See [docs/look-vitreus.md](docs/look-vitreus.md).

## Documentation

| | |
|---|---|
| [docs/manual/index.md](docs/manual/index.md) | the user manual: what VictiDE is, trying, installing, the desktop, shortcuts, settings, recipes, scripting, troubleshooting |
| [docs/trying.md](docs/trying.md) | seeing the desktop: as a window, and on a console |
| [docs/architecture.md](docs/architecture.md) | the design of the whole desktop, as a decision record |
| [docs/session.md](docs/session.md) | this repository: the launcher, start order, restarts, the lock rule |
| [docs/init-systems.md](docs/init-systems.md) | systemd and other init systems: victi-init, what each supports, packaging without systemd |
| [docs/looks.md](docs/looks.md) | looks and the `.victilook` format |
| [docs/writing-a-look.md](docs/writing-a-look.md) | making a look |
| [docs/look-vitreus.md](docs/look-vitreus.md) | Vitreus as a look: what is packaged and how it compares with the original |
| [docs/working-set.md](docs/working-set.md) | the submodules in `repos/` and what they record |
| [packaging/README.md](packaging/README.md) | packaging: Arch, notes for other distributions, where files install |
| [packaging/aur/README.md](packaging/aur/README.md) | the three AUR recipes, their sources, checks and dependencies |
| [packaging/CHANGELOG.md](packaging/CHANGELOG.md) | what changed in each release |
| [packaging/release.md](packaging/release.md) | versions and the release procedure |
| [tests/scenarios/README.md](tests/scenarios/README.md) | the end-to-end scenarios |
| [dev/README.md](dev/README.md) | the one version of all nine repositories, `dev/set-version`, and `dev/e2e-all` |

## Tests

```
just check        # fmt and clippy in every part but scaena, the tests of every part, every scene, one version everywhere
just scenario     # the real parts end to end, headless, checked by geometry and by picture
dev/e2e-all       # every suite of the nine repositories (just check, the end-to-end suites, the shell's modes) with its variables set; a skip fails
just soak 10      # a seeded random walk of the whole session for ten minutes
```

All of them need the nine repositories side by side and `just build` first. Rendering uses software Vulkan unless told otherwise.

## Known limits

- One test machine: see "Status". Expect problems on hardware nobody has tried.
- Packages exist for Arch Linux only; the Fedora spec and the Nix flake are skeletons that were never built, and the Debian and Ubuntu releases that were checked ship a Rust too old to build VictiDE.
- No tablet support beyond a pointer; touchpad gestures are fixed; no automatic suspend when idle.
- Not tried with a real screen reader.
- limen and metator of different versions do not work together.
- More: the manual's [chapter 1](docs/manual/01-what-is-victide.md) and [chapter 9](docs/manual/09-troubleshooting.md).

## Contributing and security

Report a problem in the issue tracker of the repository it belongs to; when it is not clear which part is at fault, use [victi-session's](https://github.com/VictiDE/victi-session/issues) and attach the output of `victi-session --version --all`. Changes come as pull requests against `main`. `just check` should pass.

Do not open a public issue for a vulnerability. Use GitHub's private vulnerability reporting on this repository: the Security tab, "Report a vulnerability".

## Licence

GPL-3.0-only: [LICENSE](LICENSE) is the text of the GNU General Public License, version 3. The nine repositories do not all share it:

| Repository | Licence |
|---|---|
| limen, metator, victi-shell, victi-portal, victi-config, victi-settings, victi-session | GPL-3.0-only |
| limen-protocols | MIT |
| scaena | BSD-3-Clause, as pleamar, which it is a fork of |

Third-party notices and the provenance of fonts, icons and pictures: [packaging/licences/README.md](packaging/licences/README.md).

Logo: the VictiDE logo (`docs/pictures/victide-logo.svg`) is VictiDE's own artwork, Copyright (C) 2026 The VictiDE authors, under the GNU General Public License, version 3, as victi-settings (where it ships) records it.
