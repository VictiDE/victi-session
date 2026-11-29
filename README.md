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

The whole session opens as one window: limen nested, metator, the glass bar, the lock daemon, X11, a terminal. Close the window or press Ctrl+C to leave. Details, keys and the console session: [docs/trying.md](docs/trying.md).

## Status of the parts

The working set in `repos/` (all on `main`, 2026-11-29), and what the end-to-end scenarios here check of each:

| Part | Revision | What works | Checked here | Not yet |
|---|---|---|---|---|
| `limen` (compositor) | 00a251a | headless, nested and DRM backends; wgpu renderer in linear light; glass (`limen_materials_v1`, `ext-background-effect-v1`); `limen_window_management_v1` with motion; layer-shell; session lock and idle notification; screen capture (`ext-image-copy-capture-v1`); the client protocols real programs need (foot, GTK 4, Qt 6, Firefox); X11 through `--xwayland`; `limen.toml` | every scenario: the session's windows, glass, lock, capture, X11; nested inside a headless limen by `try.sh` | the first DRM run on a real display |
| `limen-protocols` | 17c9795 | window management and materials, second revision | through limen and metator | `limen_capture_v1` (capture uses the standard protocols instead) |
| `metator` (window manager) | 40bf2d0 | scrolling columns, workspaces, tiling/stacking, rules, bindings, pointer moves, restart with take-over, its socket (`metator msg`) | tiling, workspaces through `metator msg`, restart with the windows in place | window frames, overview, switcher; a restart does not keep which workspace a window was on |
| `scaena` (scene runtime) | 1d39726 | scenes on limen with compositor glass; `pleamar::embed` for other programs' surfaces | the bar, the lock screen | |
| `victi-shell` | b0a817e | supervisor and bar with clock; `victi-lock` (session lock, PAM, idle daemon) | the bar and its glass, a shell restart, lock and unlock, the lock take-over | frame and overview scenes are wired on branch of work; launcher, notifications |
| `victi-portal` | 8827fc3 | ScreenCast and Screenshot through PipeWire from limen's frames | a Screenshot through the session's portal on a private bus | the scene-based picker, Settings, RemoteDesktop |
| `victi-config` | 508c581 | `victi.toml`, `metator.toml` (with rules), `limen.toml`, `shell.toml`; watcher; CLI | the settings files every scenario writes | an idle-time key for the lock; migrations CLI |
| `victi-session` | this | the launcher (start order, readiness, restarts, the lock rule, environment, `victi-session.target`), build/check/try/install, the scenarios | its own tests (fake programs) and every scenario | packaging; parts as systemd units (open) |

## In this repository

- `launcher/`: the `victi-session` binary. Starts limen (with X11), metator, the shell, the lock daemon and the portal in order, waits for each to be ready, keeps them running, takes the lock over when its program dies, imports the environment and starts `victi-session.target`. `victi-session --help` lists the options.
- `data/`: `victi.desktop` (the entry for display managers) and `systemd/victi-session.target`.
- `dev/`: `setup.sh` clones the other repositories side by side; `remote` builds on a Linux host; `try.sh` runs the session as a window.
- `justfile` (imports `build/justfile`): `build`, `test`, `clippy`, `fmt-check`, `check`, `scenario`, `try`, `stage-try`, `install PREFIX`, `uninstall PREFIX`, `run-headless`.
- `tests/scenarios/`: the real parts end to end, headless, checked by geometry and by picture: the first-milestone slice, the full session, the lock take-over (see its README).
- the notes: what the first meeting of limen and metator showed about `limen_window_management_v1`.

```
sh dev/setup.sh --dry-run     # what would be cloned
just build                    # needs the repositories side by side
just check                    # fmt, clippy, tests in every part, the scenes
just scenario                 # end-to-end; pictures in tests/scenarios/target/scenarios/
just try                      # the session as a window (from a terminal in your desktop)
DESTDIR=/tmp/pkg just install /usr
cd launcher && cargo test
```

A session started by a display manager needs only `victi-session`: it finds the parts on `PATH` (the portal in `PREFIX/lib`), the scenes in `PREFIX/share/victi/scenes`, and runs limen on DRM.
