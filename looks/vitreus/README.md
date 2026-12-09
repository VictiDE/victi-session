# Vitreus as a VictiDE look (`victi-look-vitreus`)

The recipe of the look package `vitreus-2026.12.5-23.victilook`: Vitreus
(natepayn3, MIT, <https://github.com/natepayn3/Vitreus>) run whole as a
`shell` look in scaena's pleamar compatibility mode.

## Where it lives, and why

A separate, optional package (`victi-look-vitreus`), made from this
folder, not a look shipped inside VictiDE:

- It is third-party code that runs its own programs (`bin/`, 25 of them)
  with the person's rights and reaches the network. A shell look is asked
  for before it is installed and applied (`victi-look info`, Settings >
  Appearance > Look): that consent should be given by installing it, not
  inherited from installing VictiDE.
- It is large (about 3 MB packed, 10 MB unpacked) and follows upstream,
  which moves daily; VictiDE's own looks are small styles.
- Its licence (MIT) and authorship are not VictiDE's: the package keeps
  them apart (LICENSE, NOTICE).

So this folder holds only what VictiDE adds: the pin (`upstream.toml`:
the commit and the sha256 of its tree), the manifest (`look.toml`), the
patches (`patches/*.patch`, each with what it changes and why), the files
VictiDE adds (`files/`: the bar's glass material, and Space Grotesk,
the typeface every scene names, which upstream's installer downloads:
`files/fonts/`, SIL OFL 1.1, read by each scene with `font file` so that
nothing is installed), the NOTICE, the
previews, the words check (`check-words.py` and the strings it allows,
`check-words.allow`), and `build.sh`, which puts them together.

## Making the package

```sh
looks/vitreus/build.sh                       # clones the pinned commit (the one network use)
looks/vitreus/build.sh --source ~/src/Vitreus -o vitreus.victilook
victi-look verify vitreus-2026.12.5-23.victilook
victi-look install vitreus-2026.12.5-23.victilook   # lists what it asks, then installs
victi-shell msg look apply vitreus           # or Settings > Appearance > Look
```

`build.sh` refuses a source at another commit or with another tree hash.
It never runs a script of upstream's: it copies the files (leaving out
what its list says, with why: installers, the lock screen, the login
screen, pleamar-wm, the polkit agent, sources that need compiling),
turns links into copies, keeps programs to `bin/`, applies the patches
with patch(1), removes the pages whose settings VictiDE's settings
interface draws instead (patch 0012), makes the palettes as upstream's
installer does (`palette.plm` from `palette.default.plm`), adds VictiDE's
files, checks that no string a person reads names Hyprland or its tools
(`check-words.py`: a string that does fails the build unless
`check-words.allow` names it, with why: a command, a file written for
another program) and packs it with `victi-look pack`.

To follow upstream: change `commit` and `tree_sha256` in `upstream.toml`,
run `build.sh`; a patch that no longer applies stops it, and `victi-look
check` lists any service or program the new scenes ask for that
`look.toml` does not declare.

## Packages it needs

Needed: `awww` (the wallpaper; started with the look), `wl-clipboard`
(the clipboard history's watcher), `python3`, `socat`, `pipewire`
(`wpctl`, `pw-play`), `brightnessctl`, `playerctl`.
Optional: what the helpers table in docs/look-vitreus.md lists
(`cliphist`, `grim`, `slurp`, `wf-recorder`, `ffmpeg`, `imagemagick`,
`cava`, `iris`, `tesseract`, `yt-dlp`, `udisks2`, `python-gobject`,
`python-dbus`, ...).

The full account (what works, what differs, the glass, the helpers):
docs/look-vitreus.md.
