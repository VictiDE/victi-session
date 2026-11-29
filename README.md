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

The working set in `repos/` (all on `main`, 2026-11-29), and what the end-to-end scenarios here check of each:

| Part | Revision | What works | Checked here | Not yet |
|---|---|---|---|---|
| `limen` (compositor) | 00a251a | headless, nested and DRM backends; wgpu renderer in linear light; glass (`limen_materials_v1`, `ext-background-effect-v1`); `limen_window_management_v1` with motion, decorations, shell surfaces and their popups; layer-shell; session lock and idle notification; screen capture (`ext-image-copy-capture-v1`); the client protocols real programs need (foot, GTK 4, Qt 6, Firefox); X11 through `--xwayland`; `limen.toml` | every scenario: the session's windows, frames, glass, lock, capture, X11; nested inside a headless limen by `try.sh` (GPU and lavapipe) | the first DRM run on a real display; input regions |
| `limen-protocols` | 17c9795 | window management (decorations, shell surfaces, popups) and materials | through limen and metator | `limen_capture_v1` (capture uses the standard protocols instead) |
| `metator` (window manager) | f5488fa | scrolling columns, workspaces, tiling/stacking, rules, bindings, pointer moves, maximize and fullscreen; window frames, the window menu, the switcher and the overview drawn with victi-shell's `wm/` scenes; restart with take-over; its socket (`metator msg`) | tiling and stacking in frames, a frame's close button, Alt+Tab, the overview and a pick, workspaces through `metator msg`, restart with every window in a frame | a restart keeps neither columns nor workspaces; programs of key bindings get the WM socket (worked around); scenes looked for where nothing installs them (worked around) — the notes |
| `scaena` (scene runtime) | 1d39726 | scenes on limen with compositor glass; `pleamar::embed` for other programs' surfaces (metator, victi-lock) | the bar, the launcher, the notifications, the lock screen, metator's frames | a closed launcher's surface can stay until the next event; a failed surface configure stops a scene  |
| `victi-shell` | 3f2de70 | supervisor; bar (workspaces, mode, title, clock with calendar, tray, network, volume, battery, bell) per output; notifications with a centre; the launcher; the `wm/` scenes metator draws; `victi-lock` (session lock, PAM, idle daemon) | the bar and its glass, the launcher by its key binding, a notification, a shell restart, lock and unlock, the lock take-over | a lock on demand through the daemon (a key binding's lock is not taken over); control sockets per runtime directory |
| `victi-portal` | 8827fc3 | ScreenCast and Screenshot through PipeWire from limen's frames | a Screenshot through the session's portal on a private bus | the scene-based picker, Settings (GTK programs do not follow the dark scheme), RemoteDesktop |
| `victi-config` | 508c581 | `victi.toml`, `metator.toml` (with rules), `limen.toml`, `shell.toml`; watcher; CLI | the settings files every scenario writes | a schema for frames and the switcher/overview keys (metator-extra.toml); an idle-time key for the lock; the session's defaults (data/defaults) as its own |
| `victi-session` | this | the launcher (start order, readiness, restarts, the lock rule, environment, the session's programs on the parts' `PATH`, metator's scenes and connection, `victi-session.target`), the default desktop settings, build/check/try/install, the scenarios | its own tests (fake programs) and every scenario | packaging; parts as systemd units (open) |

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
