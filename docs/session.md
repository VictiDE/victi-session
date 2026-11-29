# victi-session

## Role

Three jobs:

- start a session and keep its parts running (`launcher/`, the `victi-session` binary);
- build, check, try and install all parts together (`justfile`, `build/justfile`, `dev/`);
- record, as submodule revisions in `repos/`, a set of the other repositories that is known to work together ([working-set.md](working-set.md)).

## Layout

```
victi-session/
  repos/               git submodules, each at a known-good revision (the working set)
    limen/  limen-protocols/  metator/  scaena/
    victi-shell/  victi-portal/  victi-config/
  launcher/            the `victi-session` binary (Rust)
    src/               config.rs (arguments), find.rs (where programs are),
                       session.rs (start, supervise, stop), sys.rs
    tests/             process-management tests against fake programs
  data/
    victi.desktop      the entry display managers list (wayland-sessions)
    systemd/
      victi-session.target   the session for the systemd user manager
    defaults/          the settings a usable session needs on top of victi-config's:
                       shell.toml, metator.toml, metator-extra.toml (see "Settings")
  dev/
    remote             copies repositories to a Linux build host and runs a command there
    setup.sh           clones every repository side by side
    try.sh             the whole session as a window of the desktop one is in
  justfile             imports build/justfile, so `just` works at the top
  build/
    justfile           build, test, clippy, fmt-check, check, scenario, try, stage-try,
                       install, uninstall, run-headless
  tests/
    scenarios/         end-to-end runs of the real parts (a test crate; `just scenario`)
  docs/
    architecture.md    the whole-DE design
    session.md         this file
    trying.md          how to see the desktop
    working-set.md     how the submodules are moved
    the notes  what running the parts together showed about them
    milestones/        one plan per milestone
```

## The parts

| Part | Program | Started as | Ready when | Environment (besides the session's) | If it exits |
|---|---|---|---|---|---|
| compositor | `limen` | `limen --backend B --socket S --wm-socket S-wm [--size WxH] --xwayland [--config-dir D] [--limen-arg ...]` | both sockets accept a connection, then its start-up lines are read (below) | `WAYLAND_DISPLAY` of the host when nested, none otherwise | the session ends |
| window manager | `metator` | `metator [--config-dir D] [--scenes DIR]` (the scenes when `DIR/wm/frame/frame.scn` exists: frames, switcher, overview) | `METATOR_SOCKET` accepts a connection (5 s at most, then the start goes on) | `WAYLAND_SOCKET` = a connection to limen's WM socket the launcher opened, `WAYLAND_DISPLAY` = limen's client socket (for the programs metator's key bindings start), `LIMEN_WM_DISPLAY` = the WM socket's name; `METATOR_SOCKET` | restarted; the windows stay |
| shell | `victi-shell` (supervisor) | `victi-shell --scenes DIR --scaena PATH [--config-dir D]` | started (it runs the bar itself, as `scaena` processes) | `WAYLAND_DISPLAY`; `METATOR_SOCKET` | restarted with back-off; a new bar |
| lock | `victi-lock` | `victi-lock --daemon --idle-after N [--scene DIR/lock/lock.scn] [--config-dir D] [--lock-arg ...]` | started | `WAYLAND_DISPLAY` | see "The lock" |
| portal | `victi-portal` | `victi-portal`, only when a session bus answers | started (it takes its bus name itself) | `WAYLAND_DISPLAY`, the session bus | restarted with back-off |

Every part runs in its own process group with standard input closed; standard output and error are the launcher's (the journal, under a display manager). limen's and victi-lock's standard output pass through the launcher, which reads them (victi-lock's lines get a `victi-lock: ` prefix).

The session's environment, given to every part and imported into the user manager: `XDG_CURRENT_DESKTOP=victi` (victi-portal's `victi-portals.conf` is chosen by it, and systemd's autostart condition matches `OnlyShowIn=` against it), `XDG_SESSION_DESKTOP=victi`, `XDG_SESSION_TYPE=wayland`, `DESKTOP_SESSION=victi`, `WAYLAND_DISPLAY` (limen's client socket, except for metator), and `DISPLAY` once limen has printed one. `MOZ_ENABLE_WAYLAND=1` and `ELECTRON_OZONE_HINT=auto` are given to the parts but not imported. The launcher's own variables (`VICTI_LIMEN`, `VICTI_SHELL`, ... below) do not reach the parts; nor does a `DISPLAY`, `WAYLAND_SOCKET`, `LIMEN_WM_DISPLAY` or `METATOR_SOCKET` the launcher itself was started with. Two are set for the parts instead:

- `VICTI_SCENES`: the scene directory the session uses (below), so a `victi-lock` started by a key binding draws the same lock scene as the daemon.
- `PATH`, with `$XDG_RUNTIME_DIR/victi-session-<socket>/bin` first: links to the programs the session runs (limen, metator, victi-shell, victi-lock, victi-portal, scaena, victi-config and victi-session, each where it was found). Key bindings in `metator.toml` name programs (`victi-shell msg launcher toggle`, `victi-lock`), and metator starts them with its `PATH`; this way they are the session's own whether it runs from an installed prefix, a staged tree, a source tree or options. The directory is removed when the session ends.

metator gets its connection to limen's privileged socket as `WAYLAND_SOCKET` and the ordinary socket as `WAYLAND_DISPLAY`: the programs its key bindings start inherit its environment, and with the privileged socket there they would connect to it . If the WM socket does not answer when metator is started, it gets the socket's name in `WAYLAND_DISPLAY` as before.

`METATOR_SOCKET` is `$XDG_RUNTIME_DIR/metator-<socket>.sock`, the name metator and its clients work out by themselves (metator's `docs/ipc.md`); the launcher sets it so that both sides agree whatever the socket is called.

## Start-up order

1. limen. The launcher refuses to start if something already accepts connections on either socket, and fails if limen is not installed. It waits until both sockets accept a connection (30 s at most; if limen exits first, or the time runs out, the session fails and nothing else starts), then for limen's start-up lines on its standard output (`WAYLAND_DISPLAY=`, `LIMEN_WM_DISPLAY=`, and `DISPLAY=:N` when limen serves X11; 2 s at most).
2. The session's variables into the systemd user manager (`systemctl --user import-environment`) and the D-Bus activation environment (`dbus-update-activation-environment`). A missing tool is skipped with a line.
3. metator, and its socket answering.
4. victi-shell, then victi-lock, then victi-portal.
5. `systemctl --user start --no-block victi-session.target`: user services and autostart (below).

Steps 2 and 5 are left out with `--no-env-import` (nested trials and tests, which must not touch the user manager of the desktop they run in).

## X11

X11 is limen's: the launcher passes `--xwayland`, limen starts `xwayland-satellite` on the first free display (unless its `limen.toml` says `[xwayland] enabled = false`; limen reads that itself, from the `--config-dir` the launcher passes on) and prints `DISPLAY=:N`. The launcher gives that `DISPLAY` to the parts started after it and imports it; a `DISPLAY=` that comes later (a slow limen) is taken and imported when it comes, for the parts started after it. `--no-xwayland` leaves `--xwayland` out.

## Keeping parts alive

metator, victi-shell and victi-portal are restarted whenever they exit, with exponential back-off: 0.5 s after the first quick failure, doubled each time up to 30 s. A run of 10 s or more is not a quick failure and resets the count. After 5 quick failures in a row the part is given up, with a clear message, and stays down; the session goes on without it. A program that is installed but cannot be started counts as a quick failure. All numbers can be set by arguments (`victi-session --help`).

A restarted metator takes the windows over where limen has them, in their frames: the focused window keeps the focus and its place. It does not learn the previous arrangement (metator's `docs/architecture.md`): the tiled windows go into columns in stacking order and the windows of other workspaces come to the shown one, so other windows can move . A restarted victi-shell starts a new bar; the old one went with its process group.

If limen exits, the session ends: the other parts are stopped and the launcher exits (0 if limen exited cleanly, else 1).

### The lock

victi-lock is not restarted blindly. Its output says whether it holds the lock: `locking` and `locked` set the launcher's note, `unlocked` clears it (it prints `locking` before the request leaves for the compositor, so a lock the compositor knows of is never missed).

- The daemon exits abnormally (a signal or a non-zero status) while it holds the lock: limen keeps the session locked and shows nothing but black, and a lock program is the only way back in. The launcher starts `victi-lock --lock-now` at once; it takes the lock over (limen's `takeovers` count) and shows the password field again. A take-over that dies holding the lock is followed by another, with back-off once they fail quickly; take-overs are never given up.
- A take-over that ends in an unlock: the daemon is started again at once.
- Any other exit (the daemon failing while nothing is locked, or limen lacking `ext-session-lock-v1` or `ext-idle-notify-v1`): the ordinary back-off and give-up rules.

The idle time is `--lock-idle-after SECONDS` (default 300). The settings schema has no key for it yet; when `shell.toml` gets one (`[lock] idle_after`), the launcher should read it from there and keep the option as the override.

PAM: victi-lock checks passwords through the service `victi-lock` (`/etc/pam.d/victi-lock`, installed by `just install /usr`). Where that file is missing, PAM falls back to `other`, which refuses everything on most systems; `--lock-arg --pam-service --lock-arg login` uses the standard login service instead (`dev/try.sh` does that).

### Ending

On SIGTERM, SIGINT or SIGHUP the launcher stops `victi-session.target` (waiting at most the grace period), then the parts in the reverse of the start order: SIGTERM to the part's whole process group, SIGKILL after a grace period (5 s), so nothing is left behind. Then it unsets the imported variables in the user manager. Each part also gets `PR_SET_PDEATHSIG`, so it dies if the launcher is killed.

Exit status: 0 after a signal or when limen exited cleanly; 1 when limen failed or could not start, or (with `--only` and no limen) when every part was given up; 2 for a usage error.

## systemd

`data/systemd/victi-session.target` (installed into `PREFIX/lib/systemd/user/`):

- `BindsTo=graphical-session.target` and `Before=` it: user units that are `PartOf=`/`WantedBy=graphical-session.target` start with the session and stop with it (graphical-session.target has `StopWhenUnneeded=yes`, so it goes when the target stops). `victi-portal.service` from victi-portal is one; PipeWire's and polkit agents' are others.
- `Wants=xdg-desktop-autostart.target`: systemd's `systemd-xdg-autostart-generator` turns `~/.config/autostart/*.desktop` and `/etc/xdg/autostart/*.desktop` into units under that target; their `OnlyShowIn=`/`NotShowIn=` are checked against the imported `XDG_CURRENT_DESKTOP`. This is the XDG autostart of VictiDE; there is no other.
- `Wants=graphical-session-pre.target`, `After=` it.

The launcher runs the parts itself rather than as units: the lock rule needs the lock program's output, limen's `DISPLAY` has to reach the others before they start, and the same binary runs nested and in tests without a user manager. Turning parts into units under the target remains possible (open question below).

The portal is started by the launcher when a session bus answers (`DBUS_SESSION_BUS_ADDRESS`, else `$XDG_RUNTIME_DIR/bus`); it is also D-Bus activatable through its installed service file, which only matters when the launcher did not start it.

## Programs and backends

A program is, in this order: the option (`--limen PATH`, ...), the variable (`VICTI_LIMEN`, `VICTI_METATOR`, `VICTI_SHELL`, `VICTI_LOCK`, `VICTI_PORTAL`, `VICTI_SCAENA`), the program of that name next to the launcher (an installed prefix or the staged tree of `just stage-try` keeps its parts together, and they win over others on `PATH`), its name on `PATH`, for victi-portal `PREFIX/lib/victi-portal` and `/usr/lib/victi-portal` (`PREFIX` is where the launcher is installed), and with `--dev` the release build in a source tree (`limen/target/release/limen`, ...; the tree is the nearest directory above the launcher with a `limen/` checkout, or `VICTI_DEV_ROOT`). A part not found is skipped with one line; limen not found ends the session before it starts. The scenes: `--scenes`/`VICTI_SCENES`, else `PREFIX/share/victi/scenes`, `/usr/share/victi/scenes`, or with `--dev` the `victi-shell` checkout.

Backend: `--backend headless|nested|drm`, else `VICTI_BACKEND`, else like limen: `nested` when `WAYLAND_DISPLAY` is set (the launcher runs inside another Wayland session), `drm` otherwise (a display manager or a console). A nested limen is given the launcher's `WAYLAND_DISPLAY` as its host; the parts get limen's. DRM flags pass through: `--limen-arg --drm-connector --limen-arg DP-1`. `--size WxH` goes to limen.

`--only a,b` starts a subset (`limen`, `metator`, `shell`, `lock`, `portal`). Without limen in the list the sockets are assumed to exist, and the launcher ends when every selected part has been given up.

## Settings

The parts read their settings from `~/.config/victi/` (or `--config-dir`), and each has built-in defaults, which are victi-config's `defaults/*.toml`. Those make a thin session: a bar with the clock alone, no key for the launcher or the lock. `data/defaults/` holds what a usable session needs on top of them, and is what `try.sh` runs with and what `just install` puts in `PREFIX/share/victi/defaults` (over victi-config's files):

- `shell.toml`: the whole bar (`workspaces`, `title` left; `clock` with the date in the middle; `tray`, `network`, `volume`, `battery` right), notifications and the launcher on.
- `metator.toml`: victi-config's bindings plus Super+D (`victi-shell msg launcher toggle`), Super+L (`victi-lock`), Super+N (the notification centre) and Super+B (the bar from the keyboard).
- `metator-extra.toml`: frames on (tiled windows a border, free ones a title bar), Alt+Tab, Alt+Shift+Tab and Super+Tab written out; metator's built-in values, in the file metator reads until victi-config has a schema for them.

These are proposed as the defaults of victi-config (the bar and the bindings) and of metator (the frames); once they are, `data/defaults` shrinks to nothing.

## Working across repositories

On a development machine all repositories sit side by side:

```
VictiDE/
  limen/  limen-protocols/  metator/  scaena/
  victi-shell/  victi-portal/  victi-config/  victi-session/
```

Each repository depends on the others by path (`../limen-protocols`). The same relative paths hold inside `repos/`, so a checkout of this repository with its submodules builds the recorded set, and the side-by-side layout builds whatever is being worked on. `dev/setup.sh [--dry-run]` clones the missing repositories side by side. `just layout=repos build` uses the submodules instead; `just parts="launcher lock" test` restricts a recipe to some parts.

On a machine that cannot build a compositor (macOS), `dev/remote [--with REPO[:NAME]]... [--all] REPO COMMAND...` copies the repositories to a Linux host (over one ssh connection) and runs the command there; `--all` copies the whole working set, `--with victi-portal-capture:victi-portal` lets a worktree stand in for the plain-named checkout.

A change that crosses repositories lands in order: protocols or config first, then the parts that use them, then the submodule revisions here ([working-set.md](working-set.md)).

## Tests

`launcher/tests/` runs the launcher against fake programs (shell scripts standing in for limen and the rest): start order, environment (metator's connection as `WAYLAND_SOCKET`, `VICTI_SCENES`, the links on `PATH`), readiness, the lock rule, program discovery (next to the launcher first), metator's scenes, backends, `DISPLAY` from limen, the target and the environment import, restarts, giving up, session end, clean shutdown.

`tests/scenarios/` runs the real parts headless through limen's debug socket (see its README): the first-milestone slice (in frames), the full session (parts, tiling in frames, workspaces through `metator msg`, the bar's glass, lock and unlock, the launcher by its key binding starting an application, a frame's close button, a notification, Alt+Tab, the overview, metator and shell restarts, the portal's screenshot on a private bus, an X11 window, shutdown) and the lock take-over.

## Open

- Whether parts should become systemd user units under `victi-session.target` (the lock rule and limen's `DISPLAY` would then need limen or the lock to talk to the user manager).
- Which display manager is the reference until the own `greetd` screen exists.
- Lock before sleep (logind's `PrepareForSleep`) belongs to victi-lock; the launcher has nothing to add.
- Packaging (Arch first).
