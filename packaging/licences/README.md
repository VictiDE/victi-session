# Licences of VictiDE and of what it ships

Checked for the 0.3.0 packaging (2026-12-06), on the mains of that day with the work branches.

## The nine repositories

| Repository | Licence (`LICENSE`) | SPDX in every Cargo.toml | Notes |
|---|---|---|---|
| limen | GPL-3.0 | `GPL-3.0-only` | |
| limen-protocols | MIT, Copyright (c) 2026 The VictiDE authors | `MIT` | the XML carry SPDX headers |
| metator | GPL-3.0 | `GPL-3.0-only` | |
| scaena | BSD-3-Clause: pleamar's notice (Copyright (c) 2026, Abel) and, on branch of work, a line for VictiDE's changes below it | `BSD-3-Clause` | a fork of [pleamar](https://github.com/k4ditano/pleamar); README states the origin; upstream's `THIRD-PARTY.md` kept and installed. Vendored with changes (`vendor/`, README there): `smithay-client-toolkit` 0.21.1 (MIT, its `LICENSE.txt`), `accesskit_atspi_common` 0.21.1 (`MIT OR Apache-2.0`, partly derived from Chromium, BSD-3-Clause; the crate as published carries no licence file, so `LICENSE-MIT`, `LICENSE-APACHE` and `LICENSE.chromium` from AccessKit's tag were added beside it on `aur`) |
| victi-shell | GPL-3.0 | `GPL-3.0-only` (supervisor, lock, greeter) | wallpapers GPL-3.0 (`wallpapers/LICENSE.md`); the Phosphor Light font MIT, `victi-shell palette` translated from Iris, MIT (`THIRD-PARTY.md`) |
| victi-portal | GPL-3.0 | `GPL-3.0-only` | |
| victi-config | GPL-3.0 | `GPL-3.0-only` | |
| victi-session | GPL-3.0 | `GPL-3.0-only` (launcher, compat/hypr, tests) | |
| victi-settings | GPL-3.0 | `GPL-3.0-only` | the logo and the icon GPL-3.0 (README, on `aur`) |

**"Only" or "or later": what the files say today** (2026-12-06, mains with `aur`):

- `LICENSE` of the seven GPL repositories: the unmodified GNU GPL version 3 text. That text does not itself choose: "or any later version" appears only in its "How to Apply" appendix, as a model for headers.
- `license` of every Cargo.toml in them: `GPL-3.0-only` (limen, metator, victi-shell's supervisor, lock and greeter, victi-portal, victi-config, victi-session's launcher, look, compat/hypr and tests, victi-settings).
- Headers: no `.rs`, `.scn` or `.luau` file of VictiDE's carries a licence header; the only SPDX line is in victi-session (`GPL-3.0-only`, in an example of `docs/looks.md`). The files with code adapted from niri say so in a header, with niri's own licence: GPL-3.0-or-later (limen `src/backend/drm/gamma.rs`, `src/protocol/gamma.rs`; metator `src/layout/view.rs`; victi-portal `src/pacing.rs`, `src/dbus/screensaver.rs`; the lists in each `THIRD-PARTY.md`). Code under "or later" may be used in a GPL-3.0-only program, so this is consistent.
- READMEs: "GPL-3.0"; on `aur` now "GPL-3.0-only (as every Cargo.toml says)", matching the rest (limen, metator, victi-shell, victi-config, victi-session; victi-portal and victi-settings said `-only` already).
- Packages: `GPL-3.0-only`.

So the project says "only" everywhere it says anything. Changing to "or later" is the maintainer's decision: it would be the Cargo.toml fields, the READMEs, the PKGBUILD's `license` arrays and `licences/deny.toml`, nothing else; the niri parts allow either.

## What each package's licence field says, and why

A package's `license` lists its own licence and those of VictiDE's parts its programs compile in under another licence. The crates of crates.io are listed in the notices, not in the field (Arch's practice for Rust programs).

| Package | `license` | Because |
|---|---|---|
| limen | `GPL-3.0-only MIT` | limen-protocols (MIT) compiled in |
| limen-protocols | `MIT` | |
| metator | `GPL-3.0-only BSD-3-Clause MIT` | scaena (BSD-3-Clause) and limen-protocols compiled in |
| scaena | `BSD-3-Clause MIT 'MIT OR Apache-2.0'` | its own; limen-protocols and the vendored smithay-client-toolkit (MIT), accesskit_atspi_common (MIT OR Apache-2.0, with Chromium's BSD-3-Clause, covered by the first) |
| victi-shell | `GPL-3.0-only BSD-3-Clause MIT` | victi-lock compiles in scaena; the Phosphor font and the palette generator translated from Iris are MIT |
| victi-greeter, victi-portal, victi-settings | `GPL-3.0-only BSD-3-Clause MIT` | scaena compiled in (victi-portal: its dialogs, the default feature `picker`) |
| victi-config, victi-session, victi | `GPL-3.0-only` | |

GPL-3.0-only programs that compile in BSD-3-Clause and MIT code are distributed as GPL-3.0 as a whole; the BSD and MIT notices must travel with the binaries. They do: `third-party-notices.py` now lists the parts of VictiDE whose licence differs from the program's, with their licence texts (before, it left out every path crate, so metator's, victi-lock's, the greeter's, the portal's and victi-settings' packages carried no scaena notice, and limen's, metator's and scaena's none of limen-protocols).

## Third-party notices

Each package has `/usr/share/licenses/PKG/THIRD-PARTY-PROGRAM.txt` per program it ships, made at build time by `../third-party-notices.py --crate DIR` (standard library only, offline, from `cargo metadata --frozen --filter-platform x86_64-unknown-linux-gnu`): every crate the program compiles in (normal and build dependencies, transitively; no dev-dependencies), name, version, licence expression, then each distinct licence text found in the crates' sources with the crates it applies to. A crate that ships no licence file gets the generic text of each licence it names (`spdx/` here for MIT, which Arch's `licenses` package does not carry; `/usr/share/licenses/spdx/` for the others).

`cargo about` was considered (it is in Arch's `extra`): it needs `cargo metadata` of every platform, so `prepare()` would have to fetch the Windows and Android crates too, hundreds of MB the build never uses. The script stays; `cargo deny check licenses` with [deny.toml](deny.toml) is the independent check (below), and is what a CI should run.

## Findings (licence report of 2026-12-06)

Run on the tree of the gate build (the nine mains of 2026-12-06 with the work branches), for every program crate: `third-party-notices.py --crate DIR --report` and `cargo deny --config deny.toml check licenses` (cargo-deny 0.22.3, Arch's package, run from an unpacked copy without installing).

**Nothing blocks.** No crate under an incompatible or unknown licence:

- cargo-deny: `licenses ok` for all eleven program crates (limen, metator, scaena, victi-shell's supervisor, lock and greeter, victi-portal, victi-config, the launcher, compat/hypr, victi-settings). Its only warnings are licences in `deny.toml` that no crate uses (66 `license-not-encountered`, harmless: the list is shared by all programs).
- third-party-notices.py: every expression `ok` (no `REVIEW`, no `INCOMPATIBLE`). Crates per program: limen 172, metator 298, scaena 273, victi-shell 124 (supervisor), victi-lock and victi-greeter 288, victi-portal 321, victi-config 27, victi-session 1 (launcher) and 14 (victi-hypr: since 2026-12-07 with toml_edit and indexmap, equivalent, hashbrown, toml_datetime, toml_parser, toml_writer, winnow, each MIT, or MIT OR Apache-2.0; re-run through third-party-notices.py on 2026-12-07: 14 crates, every expression `ok`), victi-settings 288. The licences met: MIT, Apache-2.0 (and its LLVM exception), BSD-2/3-Clause, ISC, Zlib, 0BSD, CC0-1.0, Unlicense, Unicode-3.0, in `OR`/`AND` combinations.
- One dual licence to note: `self_cell` 1.3.0 is `Apache-2.0 OR GPL-2.0-only`; Apache-2.0 is taken (compatible with GPL-3.0; GPL-2.0-only is not). In metator, the lock, the greeter, the portal and Settings.
- **Crates without a licence file**, whose notice now carries the generic text: `accesskit` 0.25.2, `accesskit_atspi_common` 0.21.1 (as published; scaena's own build uses the vendored copy, which has its files now), `accesskit_consumer` 0.39.2, `accesskit_unix` 0.24.1, `harfrust` 0.5.2, `mlua-sys` 0.12.0 / 0.14.0, `profiling` 1.0.18, `spirv` 0.4.0, `drm-fourcc` 2.2.0, `gbm-sys` 0.4.0, `libseat` 0.2.4, `libseat-sys` 0.2.0, `cookie-factory` 0.3.3. Their licences are permissive (MIT and/or Apache-2.0); the copyright lines their authors would have put in a file are missing upstream, which is upstream's to fix.
- The parts of VictiDE under another licence now appear in the notices of the programs that compile them in (scaena's BSD-3-Clause in metator, victi-lock, victi-greeter, victi-portal, victi-settings; limen-protocols' MIT in limen, metator, scaena).

Linked dynamically, from Arch's packages (the dependency audit, aur/README.md): glibc, gcc-libs, libwayland, libxkbcommon, libinput, libseat, libudev, libgbm/Mesa, libdrm, libpam, libpipewire, fontconfig, libglvnd: all under licences that allow linking from a GPL-3.0 program (LGPL, MIT, BSD, GCC runtime exception). Started, not linked: xwayland-satellite (MPL-2.0), foot (MIT), greetd (GPL-3.0).

## Assets: fonts, icons, pictures

| What | Where (installed) | Licence | Provenance |
|---|---|---|---|
| Iris's colour scheme generator, translated to Rust: `victi-shell palette` | victi-shell `supervisor/src/palette.rs` (in the `victi-shell` binary; notice `/usr/share/licenses/victi-shell/THIRD-PARTY-iris.txt`) | MIT, Copyright (c) 2024 the Iris authors | [Harman1307/iris](https://github.com/Harman1307/iris), iris-colors 0.1.1, `iris/generator.py`, SHA-256 `b550efb9313499e20c1de1caa710efc9b250ef42fbd8753d1d522f64a342a449` |
| Phosphor Icons, Light (font): the shell's and Settings' icons | victi-shell `lib/fonts/Phosphor-Light.ttf` (`/usr/share/victi/scenes/lib/fonts/`, licence beside it and `/usr/share/licenses/victi-shell/THIRD-PARTY-phosphor-icons.txt`) | MIT, Copyright (c) 2020-2021 Phosphor Icons | [phosphor-icons/web](https://github.com/phosphor-icons/web) commit `70854726d7bd82ae21f0dc81b5b5c35240a77066`, `src/light/Phosphor-Light.ttf`; SHA-256 `a10ef7a0631da04626fca2eab921d14b391749fddfa3465749368f21b28fd46c` (checked: the file in the repository has it) |
| Wallpapers `victi-tide.png` (default), `victi-blinds.png`, `victi-light.png` | victi-shell `wallpapers/` (`/usr/share/victi/wallpapers/`; licence note `/usr/share/licenses/victi-shell/WALLPAPERS.md`) | GPL-3.0, Copyright (C) 2026 The VictiDE authors | VictiDE's own (project decision on record; `wallpapers/LICENSE.md`) |
| VictiDE logo `victi.svg` | victi-settings `scenes/settings/victi.svg` (`/usr/share/victi/scenes/settings/`), shown on Settings' About page only | GPL-3.0, The VictiDE authors | the project's own drawing, copied in 2026-11-30 |
| Settings icon `victi-settings.svg` | victi-settings `data/` (`/usr/share/icons/hicolor/scalable/apps/`) | GPL-3.0, The VictiDE authors | made for victi-settings (2026-11-29) |
| Inter (font), the default UI font | not shipped: the `inter-font` package (dependency) | OFL-1.1-RFN | Arch's package of rsms/inter |
| scaena's pictures (list below), limen's test references | **not installed**: no package ships an image of scaena's, and the scaena binary embeds none (its `include_str!`/`include_bytes!` are shaders, `lib/ui.plm` and its docs); only `*.md`/`*.txt` of `docs/` go into the packages | below | in the source tarball, so redistributed by GitHub's archive (the AUR's download) once public |

### The look vitreus (third-party, redistributed in `victi-session`)

Since the packages carry the look `vitreus`, they redistribute part of [Vitreus](https://github.com/natepayn3/Vitreus) (Copyright (c) 2026 natepayn3, MIT) at the commit `looks/vitreus/upstream.toml` pins, changed by the patches of `looks/vitreus/patches/`.

| What | Where (installed) | Licence |
|---|---|---|
| Vitreus's scenes, logic, shaders, helper programs (`bin/`), sounds and pictures: upstream's tree but what `looks/vitreus/build.sh` leaves out (its list, each with why: installers, the lock and login screens, pleamar-wm, the polkit agent, sources that need compiling, the two games, README pictures) and the nine pages patch 0012 replaces | `/usr/share/victi/looks/vitreus/` | MIT, upstream's `LICENSE` unchanged at `/usr/share/victi/looks/vitreus/LICENSE` and `/usr/share/licenses/victi-session/vitreus/LICENSE` |
| VictiDE's additions to it: `look.toml`, `NOTICE`, `waveglass.wgsl`, the previews (MIT, as NOTICE says) and `bin/iris` (a script of the recipe, `looks/vitreus/bin/`, which NOTICE does not name yet) | the same folder | MIT |
| The add-ons inside upstream's tree: `addons/homeassistant`, `addons/news-weather`, `addons/pleamar-themes` | the same folder, each with its `LICENSE` | MIT, their authors' (NOTICE) |
| `emoji.json` | the same folder | Unicode-3.0 (NOTICE) |
| Space Grotesk (`fonts/SpaceGrotesk.ttf`), added by VictiDE | the same folder, `fonts/OFL.txt` beside it and `/usr/share/licenses/victi-session/vitreus/OFL.txt` | OFL-1.1 |

MIT asks that the copyright notice and the permission notice be included in all copies or substantial portions: both are upstream's `LICENSE`, installed unchanged twice (above), and `NOTICE` (in both places too) says whose work it is, the commit, what VictiDE changed and that the package is not made or endorsed by Vitreus's author. The same files are in the `victi-session` package attached to a release and so in `victi-session-bin`. `verify.sh` fails a build without them.

### scaena's pictures from upstream (pleamar)

Every image, font or sound file in scaena outside `vendor/` (26 files), by who added it (`git log --diff-filter=A --follow`). The ones by k4ditano are pleamar's (upstream's author, before or alongside the fork); the twelve `tests/jpeg/` files are VictiDE's own, made for the JPEG decoder's tests.

| File | Added by | Licence statement in scaena | Installed |
|---|---|---|---|
| `assets/desktop.png`, `assets/effects.png`, `assets/glass.webp`, `assets/header.svg`, `assets/marea.webp`, `assets/papel.webp` (README pictures) | k4ditano (pleamar) | none of their own; only the repository's `LICENSE` (BSD-3-Clause, Copyright (c) 2026, Abel) | no |
| `examples/pieces/boat.svg`, `hat.svg`, `whale.svg`, `spin.gif` (example scenes) | k4ditano (pleamar) | same: the repository's `LICENSE` only | no |
| `tests/plugins/logo.png`, `tests/common/piece.svg` (test inputs) | k4ditano (pleamar) | same | no |
| `docs/shells/img/vitreus-2026-11-03_12-26-30.jpg` (by natepayn3), `docs/shells/img/beskar-home.jpg` (by neerajlovecyber) | committed by k4ditano | **none**: `docs/shells/img/CREDITS.md` says they are screenshots their authors posted in pleamar's Discord, "ask and we remove or change it"; no licence was given by their authors | no |
| `tests/jpeg/*` (12 files) | VictiDE | the repository's `LICENSE` | no |

Nothing without a clear licence is in a package, so nothing had to be excluded. What remains to decide: whether pleamar's own pictures may be taken as BSD-3-Clause with the repository (they are its author's, in his repository under that licence, without a separate statement), and whether the two community screenshots stay in the public source (their authors' permission is only implied by posting; removing them from `docs/shells/img/` and `CREDITS.md` is the cautious choice).

No sounds, no other fonts or icon sets are in the installed set. The scenes draw their other glyphs from `lib/icons.scn` (code points of the Phosphor font).
