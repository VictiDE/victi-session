#!/usr/bin/env python3
"""The Gentoo overlay of VictiDE, made from the Arch recipe (packaging/aur/generate.py).

packaging/aur/victi/PKGBUILD is the one list of packages, their files, licences and
dependencies. Gentoo has no split packages, so every package of the recipe is an ebuild
of its own here, in two versions: NAME-9999.ebuild (git) and NAME-VERSION.ebuild (the
tag tarballs; VERSION is Gentoo's form of victi-session's VERSION, dev/set-version).
Each names the repositories its part is built from; eclass/victi.eclass puts them side
by side and stages the part's files with victi-session's own install recipe. From the
PKGBUILD come, for every ebuild:

  DESCRIPTION   the short descriptions of ../void/xbps.py (DESC: at most 72 characters)
  LICENSE       the package's licences in Gentoo's names (LICENCE), and those of the
                crates its programs compile in (CRATE_LICENCES)
  RDEPEND ...   depends through RUN: what each Arch name is in Gentoo's tree. Libraries a
                program links are DEPEND too (Portage does not find them by itself)
  src_install   the package function's body: $srcdir is ${WORKDIR}, $pkgdir ${ED}, and
                _take, _legal, _docs, _revision are the eclass's victi_take ...
  pkg_postinst  optdepends as optfeature lines

and from this file what is Gentoo's own: the category (CATEGORY), the repositories and
cargo directories of each part (REPOS, CRATES_OF, PARTS), the USE flags `elogind` and
`systemd` (FLAGS, CONDITIONAL), extra lines (EXTRA_INSTALL, POSTINST), metadata.xml.

    gentoo.py crates [--root DIR] [--check]
        write (or compare) the CRATES list of every release ebuild from the Cargo.lock
        files of the repositories side by side in DIR (default: beside victi-session):
        the lock each program is built with (its own, or packaging/arch/locks/). Run it
        when a lock changes and before a release; generate.py keeps the lists as they are.
    gentoo.py licences NOTICES...
        the licences named in third-party notices (a package's installed
        /usr/share/licenses/NAME/THIRD-PARTY-*.txt), in Gentoo's names: what
        CRATE_LICENCES holds for the package.

    gentoo.py atoms TREE
        every atom of the map exists in TREE (a checkout of ::gentoo): the names can
        only be held to the tree where there is one.

Only the standard library is used.
"""
import os
import re
import shlex
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
README = os.path.join(HERE, "README.md")
TABLE_BEGIN = "<!-- dependency table: written by packaging/aur/generate.py from packaging/gentoo/gentoo.py -->"
TABLE_END = "<!-- end of the dependency table -->"
LIVE = "9999"
GENERATED = ("# Generated from victi-session's packaging/aur/victi/PKGBUILD by\n"
             "# packaging/aur/generate.py (packaging/gentoo/gentoo.py): edit those, never this file.\n")
HEADER = ("# Copyright 2026 The VictiDE authors\n"
          "# Distributed under the terms of the GNU General Public License v3\n")

# Where each package lives in the overlay.
CATEGORY = {
    "limen": "gui-wm",
    "limen-protocols": "dev-libs",
    "metator": "gui-wm",
    "scaena": "gui-apps",
    "victi-shell": "gui-apps",
    "victi-greeter": "gui-apps",
    "victi-portal": "gui-libs",
    "victi-config": "gui-apps",
    "victi-session": "gui-apps",
    "victi-settings": "gui-apps",
    "victi": "gui-wm",
}
META = "victi"
# The repositories a part is built from, its own first: its path dependencies
# (../limen-protocols, ../scaena, ../victi-config with victi-config/init) and where its
# files come from. victi-session (the install recipe) is added by the eclass.
REPOS = {
    "limen": ["limen", "limen-protocols", "victi-config"],
    "limen-protocols": ["limen-protocols"],
    "metator": ["metator", "limen-protocols", "scaena", "victi-config"],
    "scaena": ["scaena", "limen-protocols", "victi-config"],
    "victi-shell": ["victi-shell", "limen-protocols", "scaena", "victi-config"],
    "victi-greeter": ["victi-shell", "limen-protocols", "scaena", "victi-config"],
    "victi-portal": ["victi-portal", "limen-protocols", "scaena", "victi-config"],
    "victi-config": ["victi-config"],
    "victi-session": ["victi-session", "limen-protocols", "victi-config"],
    # victi-shell: the settings window compiles the shell's facts.rs (src/scene.rs).
    "victi-settings": ["victi-settings", "limen-protocols", "scaena", "victi-config", "victi-shell"],
}
# The cargo directories of each package's programs: together the PKGBUILD's _crates.
CRATES_OF = {
    "limen": ["limen"],
    "metator": ["metator"],
    "scaena": ["scaena"],
    "victi-shell": ["victi-shell/supervisor", "victi-shell/lock"],
    "victi-greeter": ["victi-shell/greeter"],
    "victi-portal": ["victi-portal"],
    "victi-config": ["victi-config"],
    "victi-session": ["victi-session/launcher", "victi-session/compat/hypr", "victi-session/look"],
    "victi-settings": ["victi-settings"],
}
# The parts of build/justfile whose programs and files `just install` stages for a package.
PARTS = {
    "limen": "limen",
    "metator": "metator",
    "scaena": "scaena",
    "victi-shell": "shell lock",
    "victi-greeter": "greeter",
    "victi-portal": "portal",
    "victi-config": "config",
    "victi-session": "launcher hypr look",
}
# Packages with a crate that generates bindings with libclang (PipeWire's).
BINDGEN = {"victi-portal"}
# The LLVM slots Gentoo's tree has (llvm-r1.eclass: 20 is its oldest).
LLVM_COMPAT = "( {20..23} )"
# The package that carries the look `vitreus`.
VITREUS = "victi-session"

# Licences: the PKGBUILD's SPDX names in Gentoo's.
LICENCE = {
    "GPL-3.0-only": "GPL-3",
    "MIT": "MIT",
    "BSD-3-Clause": "BSD",
    "MIT OR Apache-2.0": "|| ( Apache-2.0 MIT )",
    "OFL-1.1": "OFL-1.1",
    "Unicode-3.0": "Unicode-3.0",
}
# The licences of the crates of crates.io each package's programs compile in, in
# Gentoo's names: `packaging/third-party-notices.py --crate DIR --report` of each cargo
# directory, on the trees of 2026-12-13. Gentoo lists them in LICENSE; the texts are in
# the package's THIRD-PARTY-*.txt. A crate under `A OR B` lists both, as Gentoo's Rust
# ebuilds do (`gentoo.py licences` on a package's installed notices prints its line).
_SCENE = ["0BSD", "Apache-2.0", "Apache-2.0-with-LLVM-exceptions", "BSD", "BSD-2", "CC0-1.0",
          "GPL-2", "ISC", "MIT", "Unicode-3.0", "Unlicense", "ZLIB"]
CRATE_LICENCES = {
    "limen": ["0BSD", "Apache-2.0", "Apache-2.0-with-LLVM-exceptions", "BSD-2", "CC0-1.0", "ISC",
              "MIT", "Unicode-3.0", "Unlicense", "ZLIB"],
    "metator": _SCENE,
    "scaena": [l for l in _SCENE if l != "CC0-1.0"],
    "victi-shell": _SCENE,
    "victi-greeter": _SCENE,
    "victi-portal": _SCENE,
    "victi-settings": _SCENE,
    "victi-config": ["Apache-2.0", "CC0-1.0", "ISC", "MIT", "Unicode-3.0", "Unlicense"],
    "victi-session": ["Apache-2.0", "Apache-2.0-with-LLVM-exceptions", "BSD", "BSD-2", "CC0-1.0",
                      "ISC", "MIT", "Unicode-3.0", "Unlicense", "ZLIB"],
}

# The USE flags, and what the Arch names that depend on the init system become.
#   elogind   OpenRC's (or another init's) login manager: seat, sessions, power
#   systemd   systemd and its logind; the user units are installed
# Neither: seatd alone gives the seat (docs/init-systems.md, the backend `seatd`).
FLAGS = ("elogind", "systemd")
REQUIRED_USE = "?? ( elogind systemd )"
CONDITIONAL = {
    # libseat finds its seat through the login manager it was built for.
    "seatd": ("sys-auth/seatd:=[elogind?,systemd?]", "linked",
              "libseat; its logind backend is elogind's or systemd's by the flag, else seatd's own daemon"),
    # What Arch's `systemd` stands for at run time: the login manager.
    "systemd": ("elogind? ( sys-auth/elogind )\n\tsystemd? ( sys-apps/systemd )", "run",
                "the login manager: by USE flag, none without both (seatd alone)"),
}
# Packages whose only use of a flag is a file they install (the user unit).
UNIT_ONLY = {"victi-portal": ["systemd"]}

# Run-time dependencies: Arch name -> (Gentoo atoms, "linked" | "run" | "guru", note).
# "linked": a library the programs link, needed to build too (DEPEND). "guru": not in
# Gentoo's own tree but in the GURU overlay, which an ebuild here cannot depend on (the
# overlay's only master is ::gentoo): named as an optional feature instead, also where
# Arch depends on it. An empty list: nothing to name.
GURU = "not in ::gentoo; in the GURU overlay"
# What Arch depends on and Gentoo can only recommend: what it is for.
SOFT_WHY = {
    "inter-font": "the typeface the shell is drawn in",
    "xwayland-satellite": "X11 programs (limen --xwayland)",
}
RUN = {
    "gcc-libs": ([], "linked", "in the system set (sys-devel/gcc)"),
    "glibc": ([], "linked", "in the system set (sys-libs/glibc; musl profiles are untested)"),
    "libinput": (["dev-libs/libinput:="], "linked", "same"),
    "libxkbcommon": (["x11-libs/libxkbcommon"], "linked", "same"),
    "libdrm": (["x11-libs/libdrm"], "linked", "same"),
    "libpipewire": (["media-video/pipewire:="], "linked", "part of pipewire"),
    "pam": (["sys-libs/pam"], "linked", "same; /etc/pam.d/login is pambase's"),
    "mesa": (["media-libs/mesa[opengl]"], "linked", "libgbm, which Mesa builds with USE=opengl"),
    "systemd-libs": (["virtual/libudev:="], "linked", "libudev: systemd's or systemd-utils'"),
    "vulkan-driver": (["|| ( media-libs/mesa[vulkan] x11-drivers/nvidia-drivers )"], "run",
                      "no virtual for it: Mesa with USE=vulkan (and VIDEO_CARDS), or NVIDIA's"),
    "vulkan-icd-loader": (["media-libs/vulkan-loader"], "run", "renamed; opened at run time"),
    "wayland": (["dev-libs/wayland"], "linked", "same"),
    "fontconfig": (["media-libs/fontconfig"], "linked", "same"),
    "libglvnd": (["media-libs/libglvnd"], "run", "same (EGL, opened at run time)"),
    "polkit": (["sys-auth/polkit"], "run", "same"),
    "dbus": (["sys-apps/dbus"], "run", "same; the system bus is an OpenRC service"),
    "util-linux": (["sys-apps/util-linux"], "run", "same"),
    "xkeyboard-config": (["x11-misc/xkeyboard-config"], "run", "same"),
    "hicolor-icon-theme": (["x11-themes/hicolor-icon-theme"], "run", "same"),
    "greetd": (["gui-libs/greetd"], "run", "same; its user is greetd (Arch: greeter)"),
    "inter-font": (["media-fonts/inter"], "guru", GURU + ": without it text is drawn in the face fontconfig chooses"),
    "pipewire": (["media-video/pipewire"], "run", "same"),
    "pipewire-pulse": (["media-video/pipewire[sound-server]"], "run", "pipewire with USE=sound-server"),
    "wireplumber": (["media-video/wireplumber"], "run", "same"),
    "xdg-desktop-portal": (["sys-apps/xdg-desktop-portal"], "run", "same"),
    "xdg-desktop-portal-gtk": (["sys-apps/xdg-desktop-portal-gtk"], "run", "same"),
    "xdg-utils": (["x11-misc/xdg-utils"], "run", "same"),
    "foot": (["gui-terms/foot"], "run", "same"),
    "xwayland-satellite": (["gui-apps/xwayland-satellite"], "guru", GURU + ": without it X11 programs do not run"),
    "libpulse": (["media-libs/libpulse"], "run", "same (pactl)"),
    "brightnessctl": (["app-misc/brightnessctl"], "guru", GURU),
    "networkmanager": (["net-misc/networkmanager"], "run", "same"),
    "upower": (["sys-power/upower"], "run", "same"),
    "power-profiles-daemon": (["sys-power/power-profiles-daemon"], "run", "same"),
    "awww": (["gui-apps/awww"], "guru", GURU),
    "wl-clipboard": (["gui-apps/wl-clipboard"], "run", "same"),
    "cliphist": (["app-misc/cliphist"], "guru", GURU),
    "python": (["dev-lang/python"], "run", "same"),
    "socat": (["net-misc/socat"], "run", "same"),
    "playerctl": (["media-sound/playerctl"], "run", "same"),
    "grim": (["gui-apps/grim"], "run", "same"),
    "slurp": (["gui-apps/slurp"], "run", "same"),
    "wf-recorder": (["gui-apps/wf-recorder"], "run", "same"),
    "ffmpeg": (["media-video/ffmpeg"], "run", "same"),
    "imagemagick": (["media-gfx/imagemagick"], "run", "same"),
    "cava": (["media-sound/cava"], "run", "same"),
    "tesseract": (["app-text/tesseract"], "run", "same"),
    "yt-dlp": (["net-misc/yt-dlp"], "run", "same"),
    "udisks2": (["sys-fs/udisks"], "run", "renamed"),
    "hyprsunset": ([], "run", "MISSING in ::gentoo and GURU: the look's Night mode switch does nothing"),
    "iris-colors": ([], "run", "MISSING in ::gentoo (on Arch only in the AUR): the palette comes from VictiDE's generator"),
    "python-gobject": (["dev-python/pygobject"], "run", "renamed"),
    "python-numpy": (["dev-python/numpy"], "run", "renamed"),
    "python-pillow": (["dev-python/pillow"], "run", "renamed"),
}
# Build dependencies: Arch name -> (Gentoo atoms, note). Libraries are DEPEND through
# RUN's "linked"; here is what only the build needs.
BUILD = {
    "cargo": ([], "cargo.eclass: dev-lang/rust or rust-bin, 1.91 or newer"),
    "clang": (["llvm-core/clang"], "libclang for bindgen (victi-portal: PipeWire), through llvm-r1.eclass"),
    "git": ([], "git-r3.eclass for 9999; a release needs none (Vitreus's source is a tarball of its commit)"),
    "just": (["dev-build/just"], "same"),
    "python": (["dev-lang/python"], "python-any-r1.eclass"),
    "gcc-libs": ([], "in the system set"),
    "glibc": ([], "in the system set"),
    "fontconfig": (["media-libs/fontconfig"], "DEPEND of the packages that link it"),
    "libdrm": (["x11-libs/libdrm"], "DEPEND of the packages that link it"),
    "libglvnd": (["media-libs/libglvnd"], "run time only: nothing is built against it"),
    "libinput": (["dev-libs/libinput"], "DEPEND of the packages that link it"),
    "libxkbcommon": (["x11-libs/libxkbcommon"], "DEPEND of the packages that link it"),
    "mesa": (["media-libs/mesa"], "DEPEND of the packages that link libgbm"),
    "pam": (["sys-libs/pam"], "DEPEND of the packages that link it"),
    "pipewire": (["media-video/pipewire"], "DEPEND of victi-portal"),
    "seatd": (["sys-auth/seatd"], "DEPEND of limen"),
    "systemd-libs": (["virtual/libudev"], "DEPEND of limen"),
    "wayland": (["dev-libs/wayland"], "DEPEND of the packages that link it"),
}
# What every ebuild that builds programs needs besides (the eclass names them).
BUILD_EXTRA = {
    "virtual/pkgconfig": "the -sys crates find their libraries with it",
}
CHECK = {
    "vulkan-swrast": (["media-libs/mesa[video_cards_lavapipe]"], "not used: the ebuilds do not run the tests (RESTRICT=test)"),
    "vulkan-icd-loader": (["media-libs/vulkan-loader"], "not used: the ebuilds do not run the tests"),
}

# Gentoo's own lines at the end of a package's src_install.
EXTRA_INSTALL = {
    "victi-greeter": [
        "# The login screen's directories, for Gentoo's greetd user (tmpfiles.d works with",
        "# OpenRC too: sys-apps/systemd-utils), and greetd's configuration as an example for",
        "# this init system.",
        'newtmpfiles "${FILESDIR}/victi-greeter.tmpfiles.conf" victi-greeter.conf',
        "insinto /usr/share/victi/greeter",
        'newins "${FILESDIR}/greetd-config.$(usex systemd systemd openrc).toml" greetd-config.toml',
        "insinto /usr/share/doc/victi-greeter",
        'newins "${FILESDIR}/victi-greeter.README.gentoo" README.gentoo',
    ],
}
# Lines before the package function's body (after victi_stage).
PRE_INSTALL = {
    # victi-settings is not one of the justfile's parts: its own install.sh stages it,
    # and takes the binary from target/release.
    "victi-settings": [
        'install -Dm755 "${WORKDIR}/out/release/victi-settings" "${S}/target/release/victi-settings" || die',
        'sh "${S}/install.sh" --prefix /usr --destdir "${WORKDIR}/stage" || die',
    ],
}
EXTRA_INHERIT = {
    "victi-greeter": ["tmpfiles"],
    "victi-session": ["xdg"],
    "victi-settings": ["xdg"],
    "victi-shell": ["xdg"],
}
# Lines of pkg_postinst before the optional features.
POSTINST = {
    "victi-greeter": [
        "tmpfiles_process victi-greeter.conf",
        'elog "victi-greeter is installed but NOT enabled; nothing was configured."',
        'elog "To use it as the login screen, read /usr/share/doc/victi-greeter/README.gentoo:"',
        'elog "greetd\'s configuration from /usr/share/victi/greeter/greetd-config.toml,"',
        'if use systemd; then',
        '\telog "then systemctl enable greetd.service in place of the display manager."',
        'else',
        '\telog "then greetd as the display manager: DISPLAYMANAGER=\\"greetd\\" in"',
        '\telog "/etc/conf.d/display-manager (gui-libs/display-manager-init)."',
        'fi',
    ],
    "victi-session": ["xdg_pkg_postinst"],
    "victi-settings": ["xdg_pkg_postinst"],
    "victi-shell": ["xdg_pkg_postinst"],
}
POSTRM = {
    "victi-session": ["xdg_pkg_postrm"],
    "victi-settings": ["xdg_pkg_postrm"],
    "victi-shell": ["xdg_pkg_postrm"],
}
OURS_RE = re.compile(r'^([a-z0-9-]+)=\$pkgver$')


def atom(name, version):
    return "~%s/%s-%s" % (CATEGORY[name], name, version)


def words(lines):
    text = "\n".join(lines).split("=", 1)[1].strip()
    if text.startswith("("):
        text = text[1:text.rindex(")")]
    return shlex.split(text, comments=True)


def licences(spdx, name):
    out = []
    for l in spdx:
        if l not in LICENCE:
            raise SystemExit("packaging/gentoo/gentoo.py: no LICENCE for %s" % l)
        if LICENCE[l] not in out:
            out.append(LICENCE[l])
    return out


def depends(arch, name, version, problems, soft=None):
    """(linked atoms, run-only atoms, flags used) of an Arch depends list. What is only
    in GURU goes to SOFT, as (Arch name, why): an optional feature."""
    linked, run, flags = [], [], []
    for d in arch:
        if d in RUN and RUN[d][1] == "guru":
            if soft is not None:
                soft.append("%s: %s" % (d, SOFT_WHY[d]))
            continue
        m = OURS_RE.match(d)
        if m:
            run.append(atom(m.group(1), version))
        elif d in CONDITIONAL:
            text, kind, _ = CONDITIONAL[d]
            (linked if kind == "linked" else run).append(text)
            flags += [f for f in FLAGS if f not in flags]
        elif d in RUN:
            atoms, kind, _ = RUN[d]
            into = linked if kind == "linked" else run
            into += [a for a in atoms if a not in into]
        else:
            problems.append("%s: depends on %s, which packaging/gentoo/gentoo.py's RUN does not know" % (name, d))
    return linked, run, flags


def block(name, atoms):
    if not atoms:
        return []
    return ['%s="' % name] + ["\t" + a for a in atoms] + ['"']


def optfeatures(optdepends, problems, where):
    out, missing = [], []
    for o in optdepends:
        name, _, why = o.partition(": ")
        if name in CATEGORY:
            atoms = ["%s/%s" % (CATEGORY[name], name)]
        elif name in RUN:
            atoms = RUN[name][0]
        elif name in CONDITIONAL:
            continue
        else:
            problems.append("%s: optdepends %s, which packaging/gentoo/gentoo.py's RUN does not know" % (where, name))
            continue
        if not atoms:
            missing.append("Not in the Gentoo tree: %s (%s)" % (name, why))
            continue
        if name in RUN and RUN[name][1] == "guru":
            # optfeature looks an atom up in the repositories at hand; GURU may not be.
            missing.append("In the GURU overlay: %s (%s)" % (" ".join(atoms), why))
            continue
        out.append("optfeature %s %s" % (shlex.quote(why), " ".join(atoms)))
    return out, [l for m in missing for l in elog_lines(m)]


def elog_lines(text, width=84):
    """elog lines of a sentence, wrapped."""
    out, line = [], ""
    for w in text.split():
        if line and len(line) + 1 + len(w) > width:
            out.append(line)
            line = "  " + w
        else:
            line = (line + " " + w) if line else w
    out.append(line)
    return ["elog %s" % shlex.quote(l) for l in out]


def folded(line, width=100):
    """A long command line of an ebuild, continued (tabs count as four)."""
    if len(line.expandtabs(4)) <= width or line.lstrip("\t").startswith(("#", "elog", "[[")) or line.endswith("\\"):
        return [line]
    indent = line[:len(line) - len(line.lstrip("\t"))]
    words_, out, cur = shlex.split(line.strip(), posix=False), [], ""
    for w in words_:
        if cur and len((indent + cur + " " + w).expandtabs(4)) > width - 2:
            out.append(indent + ("\t" if out else "") + cur + " \\")
            cur = w
        else:
            cur = (cur + " " + w) if cur else w
    out.append(indent + ("\t" if out else "") + cur)
    return out


def body_lines(rest):
    """A package function's body for Portage: Arch's variables and helpers become the
    eclass's; a plain `install` dies when it fails, as the helpers do."""
    out = []
    in_install = False
    for line in rest:
        stripped = line.lstrip(" ")
        depth = (len(line) - len(stripped)) // 4
        text = stripped
        for a, b in (("${srcdir}", "${WORKDIR}"), ("$srcdir", "${WORKDIR}"),
                     ("${pkgdir}", "${ED}"), ("$pkgdir", "${ED}"), ("$pkgname", "${PN}")):
            text = text.replace(a, b)
        text = re.sub(r"(^|(?<=[\s|&;]))_(take|legal|docs|revision)\b", r"victi_\2", text)
        if text.startswith("install ") or in_install:
            in_install = text.endswith("\\")
            if not in_install and not text.rstrip().endswith("|| die"):
                text += " || die"
        out.append("\t" * depth + text if text else "")
    return out


def install_lines(body, meta):
    """A package function's lines that are not metadata, without the comments among the
    metadata statements (they explain Arch's licence and dependency lists)."""
    taken = {id(l) for lines in meta.values() for l in lines}
    last = max((i for i, l in enumerate(body) if id(l) in taken), default=-1)
    return [l for i, l in enumerate(body)
            if id(l) not in taken and not (i < last and l.lstrip().startswith("#"))]


def user_docs(all_docs, repo):
    return [d for d in all_docs if d.startswith(repo + "/")]


def wrap(name, items):
    """NAME="a b c" over lines of at most 80 columns, continued with a tab."""
    lines, line = [], '%s="' % name
    for item in items:
        add = item if line.endswith('"') else " " + item
        if len(line.expandtabs(4)) + len(add) > 79 and not line.endswith('"'):
            lines.append(line)
            line = "\t" + item
        else:
            line += add
    return "\n".join(lines + [line + '"'])


def crates_block(crates):
    if crates is None:
        return []
    return ['CRATES="'] + ["\t" + c for c in crates] + ['"', ""]


def ebuild(name, meta, body, source, arrays, desc, version, tag, live, vitreus, crates, problems):
    """One ebuild's text."""
    pv = LIVE if live else version
    spdx = words(meta["license"]) if "license" in meta else ["GPL-3.0-only"]
    lic = licences(spdx, name)
    soft = []
    linked, run, flags = depends(words(meta.get("depends", ["d=()"])), name, pv, problems, soft)
    flags += [f for f in UNIT_ONLY.get(name, []) if f not in flags]
    opt, missing = optfeatures(soft + words(meta.get("optdepends", ["o=()"])), problems, name)
    out = [HEADER.rstrip("\n"), "", GENERATED.rstrip("\n"), "", "EAPI=8", ""]
    has_crates = name in CRATES_OF
    if has_crates and not live:
        out += crates_block(crates or [])
    if not live:
        out.append('VICTI_VERSION="%s"' % tag)
    out.append(wrap("VICTI_REPOS", REPOS[name]))
    if has_crates:
        out.append(wrap("VICTI_CRATES", CRATES_OF[name]))
    if name in PARTS:
        out.append('VICTI_PARTS="%s"' % PARTS[name])
    if name == VITREUS:
        if live:
            out += ["# The look `vitreus`: its pin is read from the checkout (looks/vitreus/upstream.toml).",
                    'VICTI_VITREUS_COMMIT="live"']
        else:
            out += ["# The look `vitreus`: upstream's commit, the look's version and the sha256 of its",
                    "# recipe, as looks/vitreus/ has them (generate.py writes the three lines)."]
            out += ['VICTI_%s="%s"' % (k.strip("_").upper(), v) for k, v in vitreus.items()]
    if name in BINDGEN:
        out += ["VICTI_BINDGEN=1", "LLVM_COMPAT=%s" % LLVM_COMPAT]
    docs = user_docs(arrays["_user_docs"], REPOS[name][0])
    if docs:
        out += ["# The documents for users (the rest of docs/ are working papers).",
                wrap("VICTI_USER_DOCS", docs)]
    # xdg.eclass first: its src_prepare must not replace the eclass's.
    inherits = EXTRA_INHERIT.get(name, []) + ["victi"] + (["optfeature"] if opt else [])
    out += ["", "inherit %s" % " ".join(inherits), ""]
    out.append('DESCRIPTION="%s"' % desc)
    out.append('LICENSE="%s"' % " ".join(lic))
    crate_lic = CRATE_LICENCES.get(name, [])
    if crate_lic:
        out += ["# The crates its programs compile in.",
                wrap("LICENSE+", crate_lic).replace('LICENSE+="', 'LICENSE+=" ', 1)]
    if not live:
        out.append('KEYWORDS="~amd64"')
    if flags:
        out.append('IUSE="%s"' % " ".join(flags))
        if len(flags) > 1:
            out.append('REQUIRED_USE="%s"' % REQUIRED_USE)
    if linked or run:
        out.append("")
    if linked:
        out += block("COMMON_DEPEND", linked)
        out += ['RDEPEND="', "\t${COMMON_DEPEND}"] + ["\t" + a for a in run] + ['"']
        out.append('DEPEND="${COMMON_DEPEND}"')
    else:
        out += block("RDEPEND", run)
    out.append("")
    out.append("src_install() {")
    out.append("\tvicti_stage")
    out += ["\t" + l for l in PRE_INSTALL.get(name, [])]
    out += body_lines(install_lines(body, meta))
    out += ["\t" + l for l in EXTRA_INSTALL.get(name, [])]
    out.append("}")
    post = list(POSTINST.get(name, []))
    post += opt + missing
    if post:
        out += ["", "pkg_postinst() {"] + ["\t" + l for l in post] + ["}"]
    if name in POSTRM:
        out += ["", "pkg_postrm() {"] + ["\t" + l for l in POSTRM[name]] + ["}"]
    start = out.index("src_install() {")
    out = out[:start] + [f for l in out[start:] for f in folded(l)]
    return "\n".join(out) + "\n"


META_POSTINST = [
    'elog "A session needs, from the system (packaging/gentoo/README.md in victi-session,"',
    'elog "/usr/share/doc/victi/README.gentoo):"',
    'if use systemd; then',
    '\telog "  - logind and the user manager, which systemd runs; polkit"',
    'else',
    '\telog "  - the system bus:      rc-update add dbus default"',
    '\tif use elogind; then',
    '\t\telog "  - elogind (seat, XDG_RUNTIME_DIR, power): rc-update add elogind boot"',
    '\telse',
    '\t\telog "  - a seat without a login manager: rc-update add seatd default, your user"',
    '\t\telog "    in the group seat, and XDG_RUNTIME_DIR from somewhere else (pam_rundir);"',
    '\t\telog "    power actions, the lock hint and polkit need USE=elogind"',
    '\tfi',
    'fi',
    'elog "  - a Vulkan 1.3 driver with dma-buf: media-libs/mesa with USE=vulkan and your"',
    'elog "    VIDEO_CARDS, or x11-drivers/nvidia-drivers"',
    'elog "Start it from a display manager (the session VictiDE), from greetd, or from a"',
    'elog "text console with: victi-session"',
]


def meta_ebuild(meta, version, tag, live, problems):
    pv = LIVE if live else version
    soft = []
    linked, run, flags = depends(words(meta["depends"]), META, pv, problems, soft)
    opt, missing = optfeatures(soft + words(meta.get("optdepends", ["o=()"])), problems, META)
    # The parts that have the flags take them from here: one choice for the whole desktop.
    passed = []
    for a in linked + run:
        m = re.match(r"^~([a-z-]+/([a-z0-9-]+))-", a)
        if m and m.group(2) in FLAGGED:
            use = ",".join(f + "?" for f in FLAGGED[m.group(2)])
            a = "%s[%s]" % (a, use)
        passed.append(a)
    out = [HEADER.rstrip("\n"), "", GENERATED.rstrip("\n"), "", "EAPI=8", ""]
    if not live:
        out.append('VICTI_VERSION="%s"' % tag)
        out.append("")
    out += ["inherit optfeature", ""]
    out.append('DESCRIPTION="%s"' % DESC_META)
    out.append('HOMEPAGE="https://github.com/VictiDE/victi-session"')
    out.append('S="${WORKDIR}"')
    out.append("")
    out.append('LICENSE="GPL-3"')
    out.append('SLOT="0"')
    if not live:
        out.append('KEYWORDS="~amd64"')
    out.append('IUSE="%s"' % " ".join(FLAGS))
    out.append('REQUIRED_USE="%s"' % REQUIRED_USE)
    out.append("")
    out += block("RDEPEND", passed)
    out += ["", "src_install() {",
            "\tinsinto /usr/share/doc/victi",
            '\tdoins "${FILESDIR}/README.gentoo"',
            "\tdocompress -x /usr/share/doc/victi",
            "}"]
    post = META_POSTINST + opt + missing
    out += ["", "pkg_postinst() {"] + ["\t" + l for l in post] + ["}"]
    start = out.index("src_install() {")
    out = out[:start] + [f for l in out[start:] for f in folded(l)]
    return "\n".join(out) + "\n"


DESC_META = "Wayland desktop environment: compositor, window manager, shell, session"
# Which packages carry the USE flags (filled by render: the meta package passes them on).
FLAGGED = {}


def metadata(name, flags):
    repo = REPOS.get(name, ["victi-session"])[0]
    out = ['<?xml version="1.0" encoding="UTF-8"?>',
           '<!DOCTYPE pkgmetadata SYSTEM "https://www.gentoo.org/dtd/metadata.dtd">',
           "<pkgmetadata>",
           "\t<!-- maintainer-needed -->",
           "\t<upstream>",
           "\t\t<bugs-to>https://github.com/VictiDE/%s/issues</bugs-to>" % repo,
           '\t\t<remote-id type="github">VictiDE/%s</remote-id>' % repo,
           "\t</upstream>",
           "</pkgmetadata>"]
    return "\n".join(out) + "\n"


def current_crates(path):
    """The CRATES list an ebuild holds (gentoo.py crates writes it), or None."""
    if not os.path.exists(path):
        return None
    m = re.search(r'^CRATES="\n(.*?)^"$', open(path).read(), re.M | re.S)
    return m.group(1).split() if m else None


def path_of(name, pv):
    return os.path.join(CATEGORY[name], name, "%s-%s.ebuild" % (name, pv))


def render(source, funcs, split_body, xbps, version, tag, vitreus):
    """{path relative to the overlay: text} of every generated file, and [problems]."""
    problems = []
    arrays = {k: xbps.array(source, k) for k in ("_crates", "_user_docs", "_repos", "makedepends", "checkdepends")}
    mine = sorted(c for cs in CRATES_OF.values() for c in cs)
    if mine != sorted(arrays["_crates"]):
        problems.append("packaging/gentoo/gentoo.py: CRATES_OF is not the PKGBUILD's _crates (%s)"
                        % " ".join(sorted(set(mine) ^ set(arrays["_crates"]))))
    for d in arrays["makedepends"]:
        if d not in BUILD:
            problems.append("PKGBUILD makedepends %s: packaging/gentoo/gentoo.py's BUILD does not know it" % d)
    for d in arrays["checkdepends"]:
        if d not in CHECK:
            problems.append("PKGBUILD checkdepends %s: packaging/gentoo/gentoo.py's CHECK does not know it" % d)
    names = [n for n, *_ in funcs]
    for n in names:
        if n not in CATEGORY:
            problems.append("packaging/gentoo/gentoo.py: no CATEGORY for %s" % n)
    if problems:
        return {}, problems
    FLAGGED.clear()
    for name, body, _, _ in funcs:
        meta, _ = split_body(body)
        _, _, flags = depends(words(meta.get("depends", ["d=()"])), name, "0", [])
        flags += [f for f in UNIT_ONLY.get(name, []) if f not in flags]
        if flags and name != META:
            FLAGGED[name] = flags
    files = {}
    for name, body, _, _ in funcs:
        meta, _ = split_body(body)
        for live in (False, True):
            path = path_of(name, LIVE if live else version)
            if name == META:
                files[path] = meta_ebuild(meta, version, tag, live, problems)
                continue
            if name not in xbps.DESC:
                problems.append("packaging/void/xbps.py: no DESC for %s" % name)
            crates = None if live else current_crates(os.path.join(HERE, path))
            files[path] = ebuild(name, meta, body, source, arrays, xbps.DESC.get(name, name), version, tag,
                                 live, vitreus, crates, problems)
        files[os.path.join(CATEGORY[name], name, "metadata.xml")] = metadata(name, FLAGGED.get(name, []))
    return files, problems


def table(source, funcs, split_body, xbps):
    """The README's table: every dependency of the PKGBUILD and what it is in Gentoo."""
    uses = {}

    def add(key, where):
        uses.setdefault(key, [])
        if where not in uses[key]:
            uses[key].append(where)

    for d in xbps.array(source, "makedepends"):
        add(("build", d), "makedepends")
    for d in xbps.array(source, "checkdepends"):
        add(("check", d), "checkdepends")
    for name, body, _, _ in funcs:
        meta, _ = split_body(body)
        for d in words(meta.get("depends", ["d=()"])):
            if not OURS_RE.match(d):
                add(("run", d), name)
        for o in words(meta.get("optdepends", ["o=()"])):
            n = o.partition(": ")[0]
            if n in RUN:
                add(("run", n), name + " (optional)")
    rows = ["| Arch | Kind | Used by | Gentoo | In Gentoo |", "|---|---|---|---|---|"]
    for (kind, name) in sorted(uses, key=lambda k: ({"build": 0, "check": 1, "run": 2}[k[0]], k[1])):
        if kind == "build":
            atoms, note = BUILD.get(name, ([], "?"))
        elif kind == "check":
            atoms, note = CHECK.get(name, ([], "?"))
        elif name in CONDITIONAL:
            text, _, note = CONDITIONAL[name]
            atoms = [" ".join(text.split())]
        else:
            atoms, _, note = RUN.get(name, ([], "", "?"))
        shown = " ".join("`%s`" % a.replace("|", "\\|") for a in atoms) or "-"
        rows.append("| `%s` | %s | %s | %s | %s |" % (name, kind, ", ".join(uses[(kind, name)]), shown, note))
    for a, why in BUILD_EXTRA.items():
        rows.append("| - | build | (Arch: base-devel) | `%s` | %s |" % (a, why))
    return "\n".join(rows)


def readme_with_table(text, rows):
    if TABLE_BEGIN not in text or TABLE_END not in text:
        return None
    head, rest = text.split(TABLE_BEGIN, 1)
    _, tail = rest.split(TABLE_END, 1)
    return head + TABLE_BEGIN + "\n" + rows + "\n" + TABLE_END + tail


def generated_files():
    """The generated files the overlay holds now (relative paths): what a render that
    no longer makes one of them must remove."""
    out = []
    for name, cat in CATEGORY.items():
        d = os.path.join(HERE, cat, name)
        if not os.path.isdir(d):
            continue
        for f in sorted(os.listdir(d)):
            if f.endswith(".ebuild") or f == "metadata.xml":
                out.append(os.path.join(cat, name, f))
    return out


# ---- gentoo.py crates, gentoo.py atoms ----

def lock_crates(path):
    """name@version of every crates.io crate a Cargo.lock names."""
    out = []
    name = version = None
    for line in open(path).read().split("\n") + ["[[package]]"]:
        if line == "[[package]]":
            name = version = None
        elif line.startswith('name = "'):
            name = line.split('"')[1]
        elif line.startswith('version = "'):
            version = line.split('"')[1]
        elif line.startswith('source = "registry+https://github.com/rust-lang/crates.io-index"'):
            out.append("%s@%s" % (name, version))
        elif line.startswith('source = "'):
            raise SystemExit("%s: %s comes from %s: only crates.io crates can be listed" % (path, name, line))
    return out


def crates_of(root, name):
    """The crates of every lock a package's programs build with, sorted."""
    locks = os.path.join(HERE, "..", "arch", "locks")
    out = set()
    for c in CRATES_OF[name]:
        own = os.path.join(root, c, "Cargo.lock")
        kept = os.path.join(locks, c.replace("/", "-") + ".lock")
        # A release builds with packaging/arch/locks/ where there is one (the eclass).
        lock = kept if os.path.exists(kept) else own
        if not os.path.exists(lock):
            raise SystemExit("%s: no Cargo.lock (and none in packaging/arch/locks)" % os.path.join(root, c))
        out.update(lock_crates(lock))
    return sorted(out)


def crates_main(argv):
    root = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
    if "--root" in argv:
        root = os.path.abspath(argv[argv.index("--root") + 1])
    check = "--check" in argv
    stale = 0
    for name in CRATES_OF:
        d = os.path.join(HERE, CATEGORY[name], name)
        for f in sorted(os.listdir(d)):
            if not f.endswith(".ebuild") or f.endswith("-%s.ebuild" % LIVE):
                continue
            path = os.path.join(d, f)
            text = open(path).read()
            want = "\n".join(crates_block(crates_of(root, name))[:-1])
            new, n = re.subn(r'^CRATES="\n.*?^"$', lambda m: want, text, count=1, flags=re.M | re.S)
            if n != 1:
                raise SystemExit("%s: no CRATES=\"...\" (generate.py writes the ebuild)" % path)
            if new != text:
                stale += 1
                if check:
                    print("%s: CRATES is not what the lock files name (gentoo.py crates)" % path, file=sys.stderr)
                else:
                    open(path, "w").write(new)
                    print("wrote", path)
    return 1 if check and stale else 0


def all_atoms():
    """Every package of ::gentoo the map names (what is only in GURU is not checked)."""
    out = set()
    tables = [v[0] for v in RUN.values() if v[1] != "guru"]
    tables += [v[0] for v in BUILD.values()] + [v[0] for v in CHECK.values()]
    tables += [[v[0]] for v in CONDITIONAL.values()] + [list(BUILD_EXTRA)]
    for atoms in tables:
        for a in atoms:
            out.update(re.findall(r"[a-z0-9-]+/[A-Za-z0-9+_-]+", a))
    return sorted(out)


def atoms_main(argv):
    if not argv or not os.path.isdir(os.path.join(argv[0], "profiles")):
        raise SystemExit("gentoo.py atoms TREE: TREE is a checkout of ::gentoo")
    missing = [a for a in all_atoms() if not os.path.isdir(os.path.join(argv[0], a))]
    for a in missing:
        print("not in %s: %s" % (argv[0], a))
    print("%d atoms, %d missing" % (len(all_atoms()), len(missing)))
    return 1 if missing else 0


# SPDX identifiers of crates in Gentoo's names (licenses/ of ::gentoo).
SPDX = {
    "MIT": "MIT", "MIT-0": "MIT-0", "Apache-2.0": "Apache-2.0", "BSD-3-Clause": "BSD",
    "BSD-2-Clause": "BSD-2", "ISC": "ISC", "Zlib": "ZLIB", "Unicode-3.0": "Unicode-3.0",
    "Unicode-DFS-2016": "Unicode-DFS-2016", "MPL-2.0": "MPL-2.0", "CC0-1.0": "CC0-1.0",
    "Unlicense": "Unlicense", "BSL-1.0": "Boost-1.0", "0BSD": "0BSD", "OFL-1.1": "OFL-1.1",
    "LLVM-exception": "Apache-2.0-with-LLVM-exceptions", "NCSA": "UoI-NCSA",
    "GPL-3.0-only": "GPL-3", "GPL-2.0-only": "GPL-2", "LGPL-2.1-or-later": "LGPL-2.1+", "CDLA-Permissive-2.0": "CDLA-Permissive-2.0",
    "Ubuntu-font-1.0": "UbuntuFontLicense-1.0", "BSD-1-Clause": "BSD-1",
}


def licences_main(argv):
    """Gentoo's names of every licence the notices' crate lines name. A crate under
    `A OR B` lists both, as Gentoo's Rust ebuilds do."""
    found, unknown = set(), set()
    for path in argv:
        for line in open(path, errors="replace"):
            m = re.match(r"^\S+ \d\S*: (.+?)(?: \((?:vendored|a part of VictiDE).*\))?$", line.rstrip("\n"))
            if line.startswith("-" * 20):
                break
            if not m:
                continue
            for t in re.split(r"[\s()/]+", m.group(1)):
                t = t.rstrip("+")
                if not t or t.upper() in ("AND", "OR", "WITH"):
                    continue
                (found if t in SPDX else unknown).add(SPDX.get(t, t))
    for u in sorted(unknown):
        print("not in SPDX of gentoo.py: %s" % u, file=sys.stderr)
    print(" ".join(sorted(found)))
    return 1 if unknown else 0


if __name__ == "__main__":
    if sys.argv[1:2] == ["licences"]:
        sys.exit(licences_main(sys.argv[2:]))
    if sys.argv[1:2] == ["crates"]:
        sys.exit(crates_main(sys.argv[2:]))
    if sys.argv[1:2] == ["atoms"]:
        sys.exit(atoms_main(sys.argv[2:]))
    print(__doc__, file=sys.stderr)
    sys.exit(2)
