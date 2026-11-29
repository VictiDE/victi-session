# victi-session

What turns the parts of VictiDE into one desktop: the session launcher, the build of everything together, packaging, and the record of which revisions of the other repositories work with each other.

- License: GPL-3.0
- Whole-DE design: [docs/architecture.md](docs/architecture.md)
- This repository: [docs/session.md](docs/session.md)
- Seeing the desktop: [docs/trying.md](docs/trying.md)
- The recorded set of revisions: [docs/working-set.md](docs/working-set.md)

## Try it

From a terminal inside the Wayland desktop you use (niri, KWin, ...), with everything built:

```
just try                 # or, on the test machine: /tmp/victi-try/try.sh
```

The whole session opens as one window: limen nested, metator with window frames, the switcher (Alt+Tab) and the overview (Super+Tab), the glass bar, notifications, the launcher (Super+D), the lock (Super+L and on idle), X11, a terminal and a GTK program. It runs on a private runtime directory, settings and D-Bus bus of its own and leaves nothing behind; `--software` renders with lavapipe, `--size WxH` asks for a size. Close the window or press Ctrl+C to leave. Details, keys and the console session: [docs/trying.md](docs/trying.md).

## Status of the parts

The working set in `repos/` (all on `main`, 2026-11-29, after the frames, thumbnails and WM-socket changes), and what the end-to-end scenarios here check of each:

| Part | Revision | What works | Checked here | Not yet |
|---|---|---|---|---|
| `limen` (compositor) | c2dad17 | headless, nested and DRM backends; wgpu renderer in linear light on one shared device; glass (`limen_materials_v1`, `ext-background-effect-v1`); `limen_window_management_v1` with motion, decorations, shell surfaces, popups with grabs, views (thumbnails), window tags; the WM socket served to one process; layer-shell with input regions; session lock and idle notification; screen capture (`ext-image-copy-capture-v1`); the client protocols real programs need (foot, GTK 4, Qt 6, Firefox); X11 through `--xwayland`; `limen.toml` | every scenario: the session's windows, frames, glass, lock, capture, X11; nested inside a headless limen by `try.sh` (GPU and lavapipe) | the first DRM run on a real display (binaries staged in `/tmp/limen-drm`) |
| `limen-protocols` | e073160 | window management (decorations, shell surfaces, popups, views, tags) and materials, third revision | through limen and metator | `limen_capture_v1` (capture uses the standard protocols instead) |
| `metator` (window manager) | bfa5ff3 | scrolling columns, workspaces, tiling/stacking, rules, bindings, pointer moves, maximize and fullscreen; window frames (`[frames]` in metator.toml), the window menu as a popup, the switcher with live thumbnails and the overview, drawn with victi-shell's `wm/` scenes; restart that keeps workspaces and columns; programs of key bindings on the client socket; its socket (`metator msg`) | tiling and stacking in frames, a frame's close button, Alt+Tab, the overview and a pick, workspaces through `metator msg`, a restart with every window in place | scenes looked for where nothing installs them (the launcher passes `--scenes`); a new window can show before its frame — the notes |
| `scaena` (scene runtime) | b408cec | scenes on limen with compositor glass; `pleamar::embed` for other programs' surfaces (metator, victi-lock) with one glyph atlas; closed layer surfaces unmapped; activation tokens for launches; AT-SPI for standalone scenes | the bar, the launcher, the notifications, the lock screen, metator's frames | a notification card can stay drawn after the scene dropped it; after Escape a closed launcher's surface can stay mapped; a failed surface configure stops a scene  |
| `victi-shell` | 3f2de70 | supervisor; bar (workspaces, mode, title, clock with calendar, tray, network, volume, battery, bell) per output; notifications with a centre; the launcher; the `wm/` scenes metator draws; `victi-lock` (session lock, PAM, idle daemon) | the bar and its glass, the launcher by its key binding, a notification, a shell restart, lock and unlock, the lock take-over | a lock on demand through the daemon (a key binding's lock is not taken over); control sockets per runtime directory (a second session in one gets no shell); `[lock]` of shell.toml in victi-lock itself |
| `victi-portal` | 8827fc3 | ScreenCast and Screenshot through PipeWire from limen's frames | a Screenshot through the session's portal on a private bus | the scene-based picker, Settings (GTK programs do not follow the dark scheme), RemoteDesktop |
| `victi-config` | 10aa186 | `victi.toml`, `metator.toml` (with rules, frames, switcher and overview actions), `limen.toml`, `shell.toml` (with `[lock]`); watcher; CLI | the settings files every scenario writes; the session's defaults (`data/defaults`) | the bar and the session's four bindings as its defaults (`data/defaults`); migrations CLI |
| `victi-session` | this | the launcher (start order, readiness, restarts, the lock rule, environment, the session's programs on the parts' `PATH`, metator's scenes and client display, the lock's `[lock]` settings, `victi-session.target`), the default desktop settings, build/check/try/install, the scenarios | its own tests (fake programs) and every scenario | packaging; parts as systemd units (open) |

## In this repository

- `launcher/`: the `victi-session` binary. Starts limen (with X11), metator, the shell, the lock daemon and the portal in order, waits for each to be ready, keeps them running, takes the lock over when its program dies, imports the environment and starts `victi-session.target`. `victi-session --help` lists the options.
- `data/`: `victi.desktop` (the entry for display managers), `systemd/victi-session.target`, and `defaults/`: the settings a usable session needs on top of victi-config's (the whole bar, the launcher and lock keys, frames).
- `dev/`: `setup.sh` clones the other repositories side by side; `remote` builds on a Linux host; `try.sh` runs the session as a window.
- `justfile` (imports `build/justfile`): `build`, `test`, `clippy`, `fmt-check`, `check`, `scenario`, `try`, `stage-try`, `install PREFIX`, `uninstall PREFIX`, `run-headless`.
- `tests/scenarios/`: the real parts end to end, headless, checked by geometry and by picture: the first-milestone slice, the full session (frames, launcher, notifications, switcher, overview, restarts, portal, X11), the lock take-over (see its README).
- the notes: what running the parts together showed about them, one note per problem, for their maintainers.

```
sh dev/setup.sh --dry-run     # what would be cloned
just build                    # needs the repositories side by side
just check                    # fmt, clippy, tests in every part, the scenes
just scenario                 # end-to-end; pictures in tests/scenarios/target/scenarios/
just try                      # the session as a window (from a terminal in your desktop)
DESTDIR=/tmp/pkg just install /usr
cd launcher && cargo test
```

A session started by a display manager needs only `victi-session`: it finds the parts next to itself or on `PATH` (the portal in `PREFIX/lib`), the scenes in `PREFIX/share/victi/scenes`, and runs limen on DRM. Copy `PREFIX/share/victi/defaults/*.toml` to `~/.config/victi/` for the full bar and the keys.
