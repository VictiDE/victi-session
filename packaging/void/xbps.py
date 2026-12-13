"""The Void Linux template of VictiDE, made from the Arch recipe (packaging/aur/generate.py).

packaging/aur/victi/PKGBUILD is the one list of packages, their files, descriptions,
licences and dependencies. The Void template (srcpkgs/victi/template) is rendered from
packaging/void/template.in, which holds what is Void's own (the phases, the helpers), with
the lines below put in from the PKGBUILD:

  @@VERSION@@   version (XBPS's form of VERSION, dev/set-version)
  @@TAG@@       _version (VERSION as the tags have it)
  @@VITREUS@@   _vitreus_commit, _vitreus_version, _vitreus_recipe (as in the PKGBUILD)
  @@DEPENDS@@   hostmakedepends, makedepends, checkdepends (the PKGBUILD's makedepends and
                checkdepends through BUILD and CHECK), the main package's depends,
                short_desc and license
  @@SOURCES@@   _repos, distfiles (the nine tag tarballs and Vitreus at its commit),
                checksum (kept from the template: update-sums.sh writes it), skip_extraction
  @@CRATES@@    _crates, _check_crates, _user_docs
  @@PACKAGES@@  one NAME_package() per package_NAME() of the PKGBUILD but the meta package:
                short_desc (DESC), license, depends (through RUN), conf_files (backup),
                the extra lines of EXTRA, and the body, whose $srcdir and $pkgdir are
                Void's $wrksrc and $PKGDESTDIR (template.in has _take, _legal, _docs and
                _revision for Void). optdepends become comments: XBPS has none.

RUN, BUILD and CHECK say, for every name the PKGBUILD depends on, what it is on Void; the
dependency table of packaging/void/README.md is written from them too. repo-check.py holds
them to Void's repository index (network).
"""
import os
import re
import shlex

HERE = os.path.dirname(os.path.abspath(__file__))
TEMPLATE_IN = os.path.join(HERE, "template.in")
TEMPLATE = os.path.join(HERE, "srcpkgs", "victi", "template")
README = os.path.join(HERE, "README.md")
TABLE_BEGIN = "<!-- dependency table: written by packaging/aur/generate.py from packaging/void/xbps.py -->"
TABLE_END = "<!-- end of the dependency table -->"

# Run-time dependencies: Arch name -> (Void packages, what it is on Void). An empty list
# with "linked" is a library XBPS finds by itself (the ELF files' NEEDED, common/shlibs):
# Void's Manual forbids naming those in depends.
LINKED = "linked: XBPS adds it by itself"
RUN = {
    "gcc-libs": ([], LINKED + " (libgcc, libstdc++)"),
    "glibc": ([], LINKED + " (glibc)"),
    "libinput": ([], LINKED + " (libinput)"),
    "libxkbcommon": ([], LINKED + " (libxkbcommon)"),
    "libdrm": ([], LINKED + " (libdrm)"),
    "libpipewire": ([], LINKED + " (libpipewire)"),
    "pam": ([], LINKED + " (pam-libs); /etc/pam.d/login is base-system's"),
    "mesa": ([], LINKED + " (libgbm); Mesa's EGL is in mesa, its drivers in mesa-dri"),
    "seatd": ([], LINKED + " (libseat); the seat itself is elogind's or seatd's, enabled by hand"),
    "systemd-libs": ([], LINKED + " (eudev-libudev: libudev)"),
    "systemd": ([], "MISSING: Void has no systemd; systemctl --user and systemd-cat are the init layer's to replace"),
    "vulkan-driver": ([], "DIFFERS: no virtual package for it; a driver is chosen by hand: mesa-vulkan-radeon, -intel, -nouveau, or nvidia (nonfree)"),
    "vulkan-icd-loader": (["vulkan-loader"], "renamed"),
    "wayland": (["wayland"], "opened at run time by the clients, so named"),
    "fontconfig": (["fontconfig"], "same"),
    "libglvnd": (["libglvnd"], "same (EGL, opened at run time)"),
    "polkit": (["polkit"], "same; polkitd is a runit service (enable it)"),
    "dbus": (["dbus"], "same; the system bus is a runit service, the session bus comes with the session"),
    "util-linux": (["util-linux"], "same"),
    "xkeyboard-config": (["xkeyboard-config"], "same"),
    "hicolor-icon-theme": (["hicolor-icon-theme"], "same"),
    "greetd": (["greetd"], "same; its user is _greeter (Arch: greeter), its service /etc/sv/greetd"),
    "inter-font": (["font-inter"], "renamed"),
    "pipewire": (["pipewire"], "same; started by the user (Void's handbook, PipeWire)"),
    "pipewire-pulse": (["pipewire"], "part of pipewire (pipewire-pulse)"),
    "wireplumber": (["wireplumber"], "same"),
    "xdg-desktop-portal": (["xdg-desktop-portal"], "same"),
    "xdg-desktop-portal-gtk": (["xdg-desktop-portal-gtk"], "same"),
    "xdg-utils": (["xdg-utils"], "same"),
    "foot": (["foot"], "same"),
    "xwayland-satellite": (["xwayland-satellite"], "same"),
    "libpulse": (["pulseaudio-utils"], "renamed: pactl is in pulseaudio-utils"),
    "brightnessctl": (["brightnessctl"], "same"),
    "networkmanager": (["NetworkManager"], "renamed"),
    "upower": (["upower"], "same"),
    "power-profiles-daemon": (["power-profiles-daemon"], "same"),
    "awww": (["awww"], "same"),
    "wl-clipboard": (["wl-clipboard"], "same"),
    "cliphist": (["cliphist"], "same"),
    "python": (["python3"], "renamed"),
    "socat": (["socat"], "same"),
    "playerctl": (["playerctl"], "same"),
    "grim": (["grim"], "same"),
    "slurp": (["slurp"], "same"),
    "wf-recorder": (["wf-recorder"], "same"),
    "ffmpeg": (["ffmpeg6"], "renamed: Void's ffmpeg is 4.4, ffmpeg6 the current one"),
    "imagemagick": (["ImageMagick"], "renamed"),
    "cava": (["cava"], "same"),
    "tesseract": (["tesseract-ocr"], "renamed"),
    "yt-dlp": (["yt-dlp"], "same"),
    "udisks2": (["udisks2"], "same"),
    "hyprsunset": ([], "MISSING on Void: the look's Night mode switch does nothing"),
    "iris-colors": ([], "MISSING on Void (on Arch only in the AUR): the palette comes from VictiDE's generator"),
    "python-gobject": (["python3-gobject"], "renamed"),
    "python-numpy": (["python3-numpy"], "renamed"),
    "python-pillow": (["python3-Pillow"], "renamed"),
}
# Build dependencies: Arch name -> (host or target or None, Void packages, note).
BUILD = {
    "cargo": ("host", ["cargo"], "renamed: Rust 1.91 or newer"),
    "clang": ("host", ["clang"], "libclang for bindgen (PipeWire)"),
    "git": (None, [], "not needed: Vitreus's source is a tarball of its commit"),
    "just": ("host", ["just"], "same"),
    "python": ("host", ["python3"], "renamed"),
    "gcc-libs": (None, [], "in base-chroot"),
    "glibc": (None, [], "in base-chroot"),
    "fontconfig": ("target", ["fontconfig-devel"], "-devel"),
    "libdrm": ("target", ["libdrm-devel"], "-devel"),
    "libglvnd": ("target", ["libglvnd-devel"], "-devel"),
    "libinput": ("target", ["libinput-devel"], "-devel"),
    "libxkbcommon": ("target", ["libxkbcommon-devel"], "-devel"),
    "mesa": ("target", ["libgbm-devel"], "-devel: libgbm"),
    "pam": ("target", ["pam-devel"], "-devel"),
    "pipewire": ("target", ["pipewire-devel"], "-devel: libpipewire, libspa"),
    "seatd": ("target", ["libseat-devel"], "-devel: libseat"),
    "systemd-libs": ("target", ["eudev-libudev-devel"], "DIFFERS: libudev is eudev's"),
    "wayland": ("target", ["wayland-devel"], "-devel"),
}
# What Arch's base-devel gives every build and Void's base-chroot does not.
HOST_EXTRA = {
    "pkg-config": "the -sys crates find their libraries with it",
    "tar": "GNU tar: looks/vitreus/build.sh copies the look's tree with --exclude-from",
}
# Libraries that crates build from their own copy on Arch, and that Void's rust build
# helper makes them take from the system (common/build-helper/rust.sh exports
# ZSTD_SYS_USE_PKG_CONFIG=1): zstd-sys, for the .victilook archives of victi-session's look tool.
TARGET_EXTRA = {"libzstd-devel": "zstd-sys (look tool): Void's rust helper sets ZSTD_SYS_USE_PKG_CONFIG"}
CHECK = {
    "vulkan-swrast": (["mesa-vulkan-lavapipe"], "renamed: lavapipe"),
    "vulkan-icd-loader": (["vulkan-loader"], "renamed"),
}
# What the tests need that an Arch build host has anyway and Void's build chroot does not.
CHECK_EXTRA = {
    "dbus": "dbus-daemon: victi-portal's tests start a private bus",
    "procps-ng": "ps: a test of the shell's supervisor reads a program's session with it",
    "ttf-opensans": "Open Sans, pleamar's own sans: scaena's text tests are measured with it",
    "noto-fonts-ttf": "Noto Sans Mono, pleamar's own monospace",
    "dejavu-fonts-ttf": "DejaVu Sans Mono, which scaena's text tests also lay out with",
    "adwaita-icon-theme": "a cursor theme for limen's cursor tests (XCURSOR_THEME=Adwaita in do_check)",
}
# Void's short_desc: at most 72 characters, no article first, no full stop.
DESC = {
    "victi": "Wayland desktop environment: compositor, window manager, shell, session",
    "limen": "VictiDE compositor: Wayland, wgpu renderer, glass materials",
    "limen-protocols": "Limen_* Wayland protocols of VictiDE (XML)",
    "metator": "VictiDE window manager: scrolling, tiling and stacking",
    "scaena": "Scene runtime of VictiDE (fork of pleamar)",
    "victi-shell": "VictiDE shell: bar, dock, notifications, launcher, screen lock",
    "victi-greeter": "VictiDE login screen for greetd (needs manual setup)",
    "victi-portal": "VictiDE backend for xdg-desktop-portal",
    "victi-config": "VictiDE default settings and their checker",
    "victi-session": "VictiDE session launcher, and the Vitreus look",
    "victi-settings": "VictiDE settings window",
}
# Lines of Void's own in a package (template.in's _take leaves out what they replace).
EXTRA = {
    # tmpfiles.d's directories (victi-shell's greeter/data/victi-greeter.tmpfiles.conf),
    # for greetd's user on Void, which its package makes: _greeter.
    "victi-greeter": [
        'make_dirs="/var/lib/victi-greeter 0700 _greeter _greeter',
        ' /var/lib/victi-greeter/cache 0700 _greeter _greeter',
        ' /var/lib/victi-greeter-public 3733 root _greeter"',
    ],
}
# Lines of Void's own at the end of a package's pkg_install.
EXTRA_INSTALL = {
    "victi-greeter": ['vdoc "${FILESDIR}/victi-greeter.README.voidlinux" README.voidlinux'],
}
META = "victi"
OURS_RE = re.compile(r'^([a-z0-9-]+)=\$pkgver$')


def brace(word):
    """Bash's brace expansion of one word with at most one {a,b,...}."""
    m = re.match(r"^(.*?)\{([^{}]*)\}(.*)$", word)
    if not m:
        return [word]
    return [x for part in m.group(2).split(",") for x in brace(m.group(1) + part + m.group(3))]


def array(text, name):
    """The words of NAME=( ... ) in TEXT, brace-expanded."""
    m = re.search(r"^%s=\((.*?)\)" % name, text, re.M | re.S)
    if not m:
        raise SystemExit("PKGBUILD: no %s=( ... )" % name)
    return [w for word in shlex.split(m.group(1), comments=True) for w in brace(word)]


def scalar(text, name):
    m = re.search(r"^%s=(\S+)$" % name, text, re.M)
    if not m:
        raise SystemExit("PKGBUILD: no %s=" % name)
    return m.group(1)


def words(lines):
    """The words of a statement KEY=( ... ) or KEY='...' (a package function's metadata)."""
    text = "\n".join(lines).split("=", 1)[1].strip()
    if text.startswith("("):
        text = text[1:text.rindex(")")]
    return shlex.split(text, comments=True)


def spdx(licences):
    return " AND ".join("(%s)" % l if " OR " in l else l for l in licences)


def wrap(name, items, indent=" "):
    """NAME="a b c" over lines of at most 80 columns, continued with one space."""
    lines, line = [], '%s="' % name
    for i, item in enumerate(items):
        add = item if line.endswith('"') else " " + item
        if len(line) + len(add) > 79 and not line.endswith('"'):
            lines.append(line)
            line = indent + item
        else:
            line += add
    return "\n".join(lines + [line + '"'])


def run_deps(depends, problems, where):
    """Void's depends of an Arch depends list, our own at the same version."""
    out = []
    for d in depends:
        m = OURS_RE.match(d)
        if m:
            out.append("%s-${version}_${revision}" % m.group(1))
        elif d in RUN:
            out += [v for v in RUN[d][0] if v not in out]
        else:
            problems.append("%s: depends on %s, which packaging/void/xbps.py's RUN does not know" % (where, d))
    return out


def opt_comments(optdepends, problems, where):
    out = []
    for o in optdepends:
        name, _, why = o.partition(": ")
        if name in RUN:
            void, note = RUN[name]
            say = " ".join(void) if void else "none on Void"
        elif name.startswith("victi-") or name in ("limen", "metator", "scaena"):
            say = name
        else:
            problems.append("%s: optdepends %s, which packaging/void/xbps.py's RUN does not know" % (where, name))
            say = "?"
        out.append("\t# optional: %s (%s): %s" % (say, name, why))
    return out


def body_lines(rest):
    """A package function's body for Void: Arch's helpers become template.in's."""
    out = []
    for line in rest:
        line = line.replace("$srcdir", "$wrksrc").replace("${srcdir}", "$wrksrc")
        line = line.replace("$pkgdir", "$PKGDESTDIR").replace("${pkgdir}", "$PKGDESTDIR")
        # Four spaces of Arch's indent are a tab of Void's, inside pkg_install.
        stripped = line.lstrip(" ")
        depth = (len(line) - len(stripped)) // 4
        out.append("\t" * depth + stripped if stripped else "")
    return out


def packages(funcs, split_body, problems):
    out = []
    for name, body, _, _ in funcs:
        if name == META:
            continue
        meta, rest = split_body(body)
        lines = ["%s_package() {" % name]
        if name not in DESC:
            problems.append("packaging/void/xbps.py: no DESC for %s" % name)
        lines.append('\tshort_desc="%s"' % DESC.get(name, name))
        licences = words(meta["license"]) if "license" in meta else ["GPL-3.0-only"]
        lines.append('\tlicense="%s"' % spdx(licences))
        deps = run_deps(words(meta.get("depends", ["depends=()"])), problems, name)
        if deps:
            lines.append(wrap("\tdepends", deps).replace("\n ", "\n\t "))
        if "backup" in meta:
            lines.append('\tconf_files="%s"' % " ".join("/" + b for b in words(meta["backup"])))
        lines += ["\t" + l for l in EXTRA.get(name, [])]
        if "optdepends" in meta:
            lines += opt_comments(words(meta["optdepends"]), problems, name)
        lines.append("\tpkg_install() {")
        lines += ["\t" + l if l else l for l in body_lines(rest)]
        lines += ["\t\t" + l for l in EXTRA_INSTALL.get(name, [])]
        lines.append("\t}")
        lines.append("}")
        out.append("\n".join(lines))
    return "\n\n".join(out)


def render(source, funcs, split_body, version_plain, version_void, vitreus, checksum):
    """The template, and [problems]."""
    problems = []
    meta_body = next(b for n, b, _, _ in funcs if n == META)
    meta, _ = split_body(meta_body)
    host, target, notes = [], [], []
    for d in array(source, "makedepends"):
        if d not in BUILD:
            problems.append("PKGBUILD makedepends %s: packaging/void/xbps.py's BUILD does not know it" % d)
            continue
        role, void, _ = BUILD[d]
        (host if role == "host" else target if role == "target" else notes).extend(void)
    host += [h for h in HOST_EXTRA if h not in host]
    target += [t for t in TARGET_EXTRA if t not in target]
    check = []
    for d in array(source, "checkdepends"):
        if d not in CHECK:
            problems.append("PKGBUILD checkdepends %s: packaging/void/xbps.py's CHECK does not know it" % d)
            continue
        check += CHECK[d][0]
    check += [c for c in CHECK_EXTRA if c not in check]
    depends = run_deps(words(meta["depends"]), problems, META)
    dep_lines = [
        wrap("hostmakedepends", sorted(set(host))),
        wrap("makedepends", sorted(set(target))),
        wrap("depends", depends),
        wrap("checkdepends", check),
        'short_desc="%s"' % DESC[META],
        'maintainer="VictiDE packaging <packaging@victide.invalid>"',
        'license="%s"' % spdx(words(meta["license"])),
    ]
    dep_lines += [l.lstrip("\t") for l in opt_comments(words(meta.get("optdepends", ["o=()"])), problems, META)]
    repos = array(source, "_repos")
    urls = ["https://github.com/VictiDE/%s/archive/refs/tags/v${_version}.tar.gz>%s-${_version}.tar.gz" % (r, r)
            for r in repos]
    urls.append("https://github.com/natepayn3/Vitreus/archive/${_vitreus_commit}.tar.gz>Vitreus-${_vitreus_commit}.tar.gz")
    names = ["%s-${_version}.tar.gz" % r for r in repos] + ["Vitreus-${_vitreus_commit}.tar.gz"]
    if len(checksum) != len(urls):
        checksum = ["0" * 64] * len(urls)
    sources = "\n".join([
        '_repos="%s"' % " ".join(repos),
        "# The nine tag tarballs GitHub makes (the same tag in all nine), and Vitreus at the",
        "# commit looks/vitreus/upstream.toml pins. The sums: packaging/aur/update-sums.sh --void.",
        'distfiles="' + "\n ".join(urls) + '"',
        'checksum="' + "\n ".join(checksum) + '"',
        wrap("skip_extraction", names),
    ])
    crates = "\n".join([
        wrap("_crates", array(source, "_crates")),
        wrap("_check_crates", array(source, "_check_crates")),
        "# The documents for users each package carries (the rest of docs/ are working papers).",
        wrap("_user_docs", array(source, "_user_docs")),
    ])
    text = open(TEMPLATE_IN).read()
    for key, value in (
        ("VERSION", "version=%s" % version_void),
        ("TAG", "_version=%s" % version_plain),
        ("VITREUS", "\n".join("%s=%s" % kv for kv in vitreus.items())),
        ("DEPENDS", "\n".join(dep_lines)),
        ("SOURCES", sources),
        ("CRATES", crates),
        ("PACKAGES", packages(funcs, split_body, problems)),
    ):
        if "@@%s@@" % key not in text:
            problems.append("template.in: no @@%s@@" % key)
        text = text.replace("@@%s@@" % key, value)
    return text, problems


def current_checksum():
    """The sums in the template as it is (update-sums.sh writes them)."""
    if not os.path.exists(TEMPLATE):
        return []
    m = re.search(r'^checksum="([^"]*)"', open(TEMPLATE).read(), re.M)
    return m.group(1).split() if m else []


def table(source, funcs, split_body):
    """The README's table: every dependency of the PKGBUILD and what it is on Void."""
    uses = {}

    def add(name, where):
        uses.setdefault(name, [])
        if where not in uses[name]:
            uses[name].append(where)

    for d in array(source, "makedepends"):
        add(("build", d), "makedepends")
    for d in array(source, "checkdepends"):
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
    rows = ["| Arch | Kind | Used by | Void | On Void |", "|---|---|---|---|---|"]
    for (kind, name) in sorted(uses, key=lambda k: ({"build": 0, "check": 1, "run": 2}[k[0]], k[1])):
        if kind == "build":
            _, void, note = BUILD.get(name, (None, [], "?"))
        elif kind == "check":
            void, note = CHECK.get(name, ([], "?"))
        else:
            void, note = RUN.get(name, ([], "?"))
        rows.append("| `%s` | %s | %s | %s | %s |" % (
            name, kind, ", ".join(uses[(kind, name)]), " ".join("`%s`" % v for v in void) or "-", note))
    for h, why in HOST_EXTRA.items():
        rows.append("| - | build | (Arch: base-devel, base) | `%s` | not in Void's base-chroot: %s |" % (h, why))
    for t, why in TARGET_EXTRA.items():
        rows.append("| - | build | (bundled) | `%s` | %s |" % (t, why))
    for c, why in CHECK_EXTRA.items():
        rows.append("| - | check | (Arch: the build host's) | `%s` | not in Void's base-chroot: %s |" % (c, why))
    return "\n".join(rows)


def readme_with_table(text, rows):
    if TABLE_BEGIN not in text or TABLE_END not in text:
        return None
    head, rest = text.split(TABLE_BEGIN, 1)
    _, tail = rest.split(TABLE_END, 1)
    return head + TABLE_BEGIN + "\n" + rows + "\n" + TABLE_END + tail
