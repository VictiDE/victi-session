# victi-session architecture

## Role

Three jobs:

- start a session and keep its parts running;
- build and install all parts together;
- record, as submodule revisions, a set of the other repositories that is known to work together.

## Layout

```
victi-session/
  repos/               git submodules, each at a known-good revision
    limen/  limen-protocols/  metator/  scaena/
    victi-shell/  victi-portal/  victi-config/
  launcher/            the `victi-session` binary (Rust)
    src/               config.rs (arguments), session.rs (start, supervise, stop), sys.rs
    tests/             process-management tests against fake programs
  data/
    victi.desktop      the entry display managers list
    (systemd/          user units, for those who start parts through systemd: not written yet)
  dev/
    remote             copies repositories to a Linux build host and runs a command there
    setup.sh           clones every repository side by side
  justfile             imports build/justfile, so `just` works at the top
  build/
    justfile           build, test, clippy, check-scenes, install, run-headless, scenario
  packaging/           (not written yet) PKGBUILDs for Arch
  tests/
    scenarios/         end-to-end runs that need several parts (a test crate; `just scenario`)
  docs/
    architecture.md    the whole-DE design
    session.md         this file
    milestones/        one plan per milestone
```

## Start-up order

1. `victi-session` sets the session environment (`XDG_CURRENT_DESKTOP=VictiDE`, `XDG_SESSION_TYPE=wayland`, `XDG_SESSION_DESKTOP`, `DESKTOP_SESSION`, and two toolkit hints) and starts `limen --backend B --socket S --wm-socket S-wm` (plus `--size` and any `--limen-arg` given). It refuses to start if something already accepts connections on either socket.
2. It waits until both sockets accept a connection (30 s at most; if `limen` exits first, or the time runs out, the session fails and nothing else starts). `WAYLAND_DISPLAY` is then exported to every child. Unless `--no-env-import` is given, the session variables are imported with `systemctl --user import-environment` and `dbus-update-activation-environment`; a missing tool is skipped.
3. `metator` starts with `WAYLAND_DISPLAY` set to limen's window-manager socket (and `LIMEN_WM_DISPLAY` with the same value), so it connects there as an ordinary Wayland client. Until it has bound the window-management protocol, `limen` shows no windows.
4. `xwayland-satellite` (only if installed; `DISPLAY` is a free `:N` and is exported to the parts after it and imported as in step 2), then `victi-shell --scenes DIR --scaena PATH [--config-dir DIR]`, then `victi-portal` (only if installed).
5. User autostart entries: not implemented yet.

## Keeping parts alive

`metator`, `victi-shell`, `victi-portal` and `xwayland-satellite` are restarted whenever they exit, with exponential back-off: 0.5 s after the first quick failure, doubled each time up to 30 s. A run of 10 s or more is not a quick failure and resets the count. After 5 quick failures in a row the part is given up, with a clear message, and stays down; the session goes on without it. A program that cannot be started counts as a quick failure. All numbers can be set by arguments (see `victi-session --help`).

If `limen` exits, the session ends: the other parts are stopped and the launcher exits (0 if `limen` exited cleanly, else 1). On SIGTERM or SIGINT (or SIGHUP) the launcher stops the parts in the reverse of the start order: SIGTERM to the part's whole process group, SIGKILL after a grace period (5 s), so nothing is left behind. Each part runs in its own process group and, on Linux, with `PR_SET_PDEATHSIG`, so it also dies if the launcher is killed.

`--only a,b` starts a subset. Without `limen` in the list the sockets are assumed to exist, and the launcher ends when every selected part has been given up.

The lock program is the exception: it is not restarted blindly. If it dies while the session is locked, the session stays locked and a fresh lock program is started to take over the existing lock. **Not implemented**: no lock program or lock state exists yet. The place is marked `TODO(lock)` in `launcher/src/session.rs`; it needs the lock state from `limen` (or the lock program) to be known to the launcher.

## Working across repositories

On a development machine all repositories sit side by side:

```
VictiDE/
  limen/  limen-protocols/  metator/  scaena/
  victi-shell/  victi-portal/  victi-config/  victi-session/
```

Each repository depends on the others by path (`../limen-protocols`). The same relative paths hold inside `repos/`, so a checkout of this repository with its submodules builds the recorded set, and the side-by-side layout builds whatever is being worked on. A protocol change is built and tested in every part before anything is committed.

`dev/setup.sh [--dry-run]` clones the missing repositories side by side. `just build`, `just test`, `just clippy`, `just check-scenes` work on that layout; `just layout=repos build` uses the submodules instead, and `just parts="launcher" test` restricts a recipe to some parts.

On a machine that cannot build a compositor (macOS), `dev/remote REPO COMMAND...` copies the repositories to a Linux host and runs the command there.

A change that crosses repositories lands in order: protocols or config first, then the parts that use them, then the submodule revisions here. The submodule update is the statement that the set works; the end-to-end tests run against it.

## Tests

`launcher/tests/` runs the launcher against fake programs (shell scripts standing in for `limen` and the rest): start order, environment, restarts, giving up, session end, clean shutdown.

`tests/scenarios/` holds runs that need more than one real part. It is a test crate that builds none of the parts: `just scenario` passes it the built binaries through environment variables. A scenario starts the real launcher with `--backend headless --only ... --no-env-import` and `--limen-arg --debug-socket --limen-arg NAME`, in a private runtime directory with no session bus, opens windows with limen's `stub-client`, presses keys and reads the scene and the last frame through limen's debug socket (`limen/README.md`), and checks both the geometry and the pixels. Pictures and scene dumps are kept for people to look at. Written: the first-milestone slice (`tests/slice.rs`). Planned: locking and unlocking, a WM restart with windows open, a shell crash.

## First milestone

`dev/setup.sh`, `dev/remote`, a `justfile` that builds the parts in the slice, a launcher that starts `limen`, `metator` and the bar, and the slice scenario as a test. All exist; the scenario runs headless with software Vulkan (`just scenario`).

## Open

- Whether parts are started by `victi-session` directly or as systemd user units it controls.
- Which display manager is the reference until the own `greetd` screen exists.
- Packaging beyond Arch.
