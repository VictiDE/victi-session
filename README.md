# victi-session

What turns the parts of VictiDE into one desktop: the session launcher, the build of everything together, packaging, and the record of which revisions of the other repositories work with each other.

- License: GPL-3.0
- Whole-DE design: [docs/architecture.md](docs/architecture.md)
- This repository: [docs/session.md](docs/session.md)
- Seeing the desktop: [docs/trying.md](docs/trying.md)
- User manual (installing, using and configuring VictiDE): [docs/manual/index.md](docs/manual/index.md)
- The recorded set of revisions: [docs/working-set.md](docs/working-set.md)
- Packages (Arch, notes for Fedora, Debian, NixOS), releases: [packaging/README.md](packaging/README.md)

## Try it

From a terminal inside the Wayland desktop you use (niri, KWin, ...), with everything built:

```
just try                 # or, from a tree staged by `just stage-try`: $XDG_RUNTIME_DIR/victi-try/try.sh
```

The whole session opens as one window: limen nested, metator with window frames, the switcher (Alt+Tab) and the overview (Super+Tab), the glass bar, notifications, the launcher (Super+D), the lock (Super+L and on idle), the Settings portal (GTK and Qt programs come up dark), X11, a terminal and a GTK program. It runs on a private runtime directory, settings, D-Bus bus and PipeWire of its own and leaves nothing behind; `--software` renders with lavapipe, `--size WxH` asks for a size, `--outputs N` opens N windows, one output each. Close the window or press Ctrl+C to leave. Details, keys and the console session: [docs/trying.md](docs/trying.md).

## Status of the parts

The working set in `repos/` (all on `main`, 2026-11-29, after several outputs, the Settings portal, the lock on request and the defaults of a usable session), and what the end-to-end scenarios here check of each:

| Part | Revision | What works | Checked here | Not yet |
|---|---|---|---|---|
| `limen` (compositor) | e394cd4 | headless (several outputs: `--outputs`, plugged in and out at run time), nested (`--nested-outputs N`: a host window per output) and DRM backends (every connected monitor); wgpu renderer in linear light; glass (`limen_materials_v1`, `ext-background-effect-v1`); `limen_window_management_v1` with motion, decorations, shell surfaces, popups, views, tags; the WM socket served to one process; layer surfaces arranged per output in passes (by layer and zone, not by age); `wlr-output-management`; session lock and idle; capture (`ext-image-copy-capture-v1`); the client protocols of foot, GTK 4, Qt 6, Firefox; X11 through `--xwayland`; `limen.toml`; the first DRM run on a real monitor (2026-11-29, `--drm-format xrgb8888`, see docs/trying.md) | every scenario; two headless outputs with a bar each, one unplugged and plugged in again; the notification's place after the bar restarted; nested inside a headless limen by `try.sh`, also with two outputs (GPU and lavapipe) | the 10-bit default path, the whole session, several monitors, VT switches and direct scan-out on DRM; libinput devices configured ~5 s after start; HDR |
| `limen-protocols` | e073160 | window management (decorations, shell surfaces, popups, views, tags) and materials | through limen and metator | `limen_capture_v1` (capture uses the standard protocols instead) |
| `metator` (window manager) | ded7276 | scrolling columns, workspaces per output, tiling/stacking, rules, bindings, pointer moves, maximize and fullscreen; frames, the window menu, the switcher (live miniatures, icons), the overview (hides the bar); new windows shown with their frame; stopped scenes started again; several outputs with monitor identity; finds the scenes itself (`VICTI_SCENES`, `PREFIX/share/victi/scenes`); restart that keeps workspaces and columns | frames, a close button, Alt+Tab, the overview with both its surfaces, workspaces through `metator msg`, a window moved to another output and back with its output, a restart | after a restart every framed tiled window is 2 px off its column (fixed on its branch of work, 51995a8; the notes) |
| `scaena` (scene runtime) | 5401f85 | scenes on limen with compositor glass; `pleamar::embed` (metator, victi-lock), its icon lookup; closed layer surfaces leave at once; a refused configure no longer stops a render; control sockets per display; AT-SPI for standalone scenes | the bar, the launcher, the notifications, the lock screen, metator's frames; the closed launcher's and notifications' surfaces gone (asserted) | AT-SPI for embedded scenes; GPU reset recovery |
| `victi-shell` | 2e0525c | supervisor; bar per output; notifications; the launcher; the `wm/` scenes (miniatures, icons, attention); `victi-lock`: `[lock]` of shell.toml, lock on request through the daemon's socket, lock before sleep | the bar on each output, the launcher by its key, a notification and its place after the bar restarted, a shell restart, Super+L through the daemon and the take-over of a daemon killed while locked, the take-over on idle | the supervisor's and the lock's sockets per display (on its branch of work; on main a second session in one runtime directory gets no shell) |
| `victi-portal` | b51ab77 | ScreenCast and Screenshot through PipeWire; the Settings portal from `victi.toml`/`limen.toml` (`--config-dir`) | a Screenshot and `color-scheme` through xdg-desktop-portal on a private bus; zenity (GTK 4) coming up dark | the scene-based picker, RemoteDesktop; it does not start without PipeWire, Settings included  |
| `victi-config` | ba279bc | `victi.toml`, `metator.toml`, `limen.toml`, `shell.toml`; defaults that make a usable session (the whole bar, frames, Super+D/L/N/B); watcher; CLI | the full session runs with no settings file at all | migration steps |
| `victi-session` | this | the launcher (start order, readiness, restarts, the lock rule, environment, the session's programs on the parts' `PATH`, metator's client display, the configuration directory for every part, the lock's settings left to the lock), build/check (fmt and clippy gates for every part but scaena)/try/install, the scenarios; Arch packages of the working set (`packaging/`) | its own tests (fake programs) and every scenario; the packages extracted into a scratch root run the session headless (`packaging/arch/smoke-test.sh`) | packages for other distributions (recipes only); parts as systemd units (open) |

## In this repository

- `launcher/`: the `victi-session` binary. Starts limen (with X11), metator, the shell, the lock daemon and the portal in order, waits for each to be ready, keeps them running, takes the lock over when its program dies, imports the environment and starts `victi-session.target`. `victi-session --help` lists the options.
- `data/`: `victi.desktop` (the entry for display managers) and `systemd/victi-session.target`. The session has no settings of its own: victi-config's defaults are a usable session.
- `dev/`: `setup.sh` clones the other repositories side by side; `remote` builds on a Linux host; `try.sh` runs the session as a window.
- `packaging/`: the `PKGBUILD` (split packages, `-git`, tarball flavours), its scripts, notes for other distributions, the source tarball script and the release checklist; see [packaging/README.md](packaging/README.md).
- `justfile` (imports `build/justfile`): `build`, `test`, `clippy`, `fmt-check`, `check`, `scenario`, `try`, `stage-try`, `install PREFIX`, `uninstall PREFIX`, `package-arch`, `run-headless`.
- `tests/scenarios/`: the real parts end to end, headless, checked by geometry and by picture: the first-milestone slice, the full session with the built-in settings (frames, launcher, notifications, the lock through the daemon and its take-over, switcher, overview, restarts, the portal's Screenshot and Settings, a dark GTK program, X11), the lock take-over on idle, two outputs (see its README).
- the notes: what running the parts together showed about them, one note per problem, for their maintainers.

```
sh dev/setup.sh --dry-run     # what would be cloned
just build                    # needs the repositories side by side
just check                    # fmt and clippy in every part but scaena, tests in every part, the scenes
just scenario                 # end-to-end; pictures in tests/scenarios/target/scenarios/
just try                      # the session as a window (from a terminal in your desktop)
DESTDIR=/tmp/pkg just install /usr
just package-arch             # Arch packages of the recorded set (makepkg), see packaging/
cd launcher && cargo test
```

A session started by a display manager needs only `victi-session`: it finds the parts next to itself or on `PATH` (the portal in `PREFIX/lib`), the scenes in `PREFIX/share/victi/scenes`, and runs limen on DRM. Without settings files the parts use victi-config's defaults (the whole bar and the keys); `PREFIX/share/victi/defaults/*.toml` are those as files, to copy to `~/.config/victi/` and edit.
