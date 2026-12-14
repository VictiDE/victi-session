# victi-session

## Role

Three jobs:

- start a session and keep its parts running (`launcher/`, the `victi-session` binary);
- build, check, try and install all parts together (`justfile`, `build/justfile`, `dev/`);
- record, as submodule revisions in `repos/`, a set of the other repositories that is known to work together ([working-set.md](working-set.md)); `packaging/` makes Arch packages of that set.

The parts, as the current mains have them (checked 2026-11-30): limen f4658b5, limen-protocols 12a442d, metator 4dcf12d, scaena 82168b6, victi-shell f81c0e6, victi-portal 0636230, victi-config ade5ec6, victi-settings e29c4e7. `repos/` records the 0.2.3 set, which has limen 32da904 and scaena 6407c2e instead; the others are the same (working-set.md).

## Layout

```
victi-session/
  repos/               git submodules, each at a known-good revision (the working set)
    limen/  limen-protocols/  metator/  scaena/
    victi-shell/  victi-portal/  victi-config/
  launcher/            the `victi-session` binary (Rust)
    src/               config.rs (arguments), find.rs (where programs are),
                       session.rs (start, supervise, stop, the launcher channel),
                       request.rs (the request socket), sys.rs
    tests/             process-management tests against fake programs
  data/
    victi.desktop      the entry display managers list (wayland-sessions)
    systemd/
      victi-session.target   the session for the systemd user manager
  dev/
    remote             copies repositories to a Linux build host and runs a command there
    setup.sh           clones every repository side by side
    try.sh             the whole session as a window of the desktop one is in
  packaging/           PKGBUILD and scripts (Arch), notes for Fedora/Debian/Nix, source tarball, release.md
  justfile             imports build/justfile, so `just` works at the top
  build/
    justfile           build, test, clippy, fmt-check, check, scenario, try, stage-try,
                       install, uninstall, package-arch, run-headless
  tests/
    scenarios/         end-to-end runs of the real parts (a test crate; `just scenario`)
    soak/              long randomised runs of the whole session (`just soak MINUTES`)
  docs/
    architecture.md    the whole-DE design
    session.md         this file
    trying.md          how to see the desktop
    working-set.md     how the submodules are moved
    manual/            the user manual (generated tables checked by manual/tools/check.sh)
```

## The parts

| Part | Program | Started as | Ready when | Environment (besides the session's) | If it exits |
|---|---|---|---|---|---|
| compositor | `limen` | `limen --backend B --socket S --launcher-fd N [--shell-fd M] [--size WxH] --xwayland [--config-dir D] [--limen-arg ...]`; without the launcher channel (below) `--wm-socket S-wm` instead of `--launcher-fd N` | its client socket accepts a connection (without the channel: and its WM socket exists), then its start-up lines are read (below) | `WAYLAND_DISPLAY` of the host when nested, none otherwise; descriptor N, its end of the channel; descriptor M, its end of the shell channel (below) | the session ends |
| window manager | `metator` | `metator [--config-dir D]` (it finds the scenes of its frames, switcher and overview itself: `VICTI_SCENES`, then where they are installed) | `METATOR_SOCKET` accepts a connection (5 s at most, then the start goes on) | `WAYLAND_SOCKET`: its connection to limen, handed in over the channel as the window manager's, a new one at every start; `WAYLAND_DISPLAY` = `METATOR_CLIENT_DISPLAY` = limen's client socket (the programs metator's key bindings start get it as their `WAYLAND_DISPLAY`); `METATOR_SOCKET`. Without the channel: `WAYLAND_DISPLAY` = `LIMEN_WM_DISPLAY` = limen's WM socket, no `WAYLAND_SOCKET` | restarted; the windows stay |
| shell | `victi-shell` (supervisor) | `victi-shell --scenes DIR --scaena PATH [--config-dir D] --lock-word-fd N [--shell-fd M]` | started (it runs the bar itself, as `scaena` processes) | `WAYLAND_DISPLAY`; `METATOR_SOCKET`; descriptor N: the lock's word (see "The lock"), a new one at every start; descriptor M: the shell's end of the shell channel (below), the same at every start | restarted with back-off; a new bar |
| lock | `victi-lock` | `victi-lock --daemon [--idle-after N] [--config-dir D] [--lock-arg ...]` (its scene: `VICTI_SCENES/lock/lock.scn`, found by itself) | started | `WAYLAND_DISPLAY`; `WAYLAND_SOCKET`: its connection to limen, handed in over the channel as the lock program's, a new one at every start; no `VICTI_SESSION_SOCKET` (it never asks the launcher) | see "The lock" |
| portal | `victi-portal` | `victi-portal [--config-dir D]`, only when a session bus answers: ScreenCast, Screenshot, Access, Inhibit, Wallpaper and Settings (the colour scheme, accent, contrast, motion, font and cursor of `victi.toml` and `limen.toml` in D) | started (it takes its bus name itself) | `WAYLAND_DISPLAY`, the session bus | restarted with back-off |

Every part runs in its own process group with standard input closed; standard output and error are the launcher's (the journal, under a display manager). limen's and victi-lock's standard output pass through the launcher, which reads them (victi-lock's lines get a `victi-lock: ` prefix).

Every part gets exactly the descriptors meant for it: standard input (`/dev/null`), output and error, and for limen, metator and the lock the one socket above. The launcher marks everything it was started with close-on-exec when it starts, and its own sockets (its end of the channel, the request socket, the pipes it reads) are close-on-exec; the one descriptor a part is to have is let through in that part's child only (`launcher/tests/session.rs` lists `/proc/PID/fd` of every part).

The session's environment, given to every part and imported into the user manager: `XDG_CURRENT_DESKTOP=victi:X-victi` (`victi` first: victi-portal's `victi-portals.conf` is chosen by it, and systemd's autostart condition matches `OnlyShowIn=` against each name; `X-victi` is the name a desktop entry can use and still pass `desktop-file-validate`), `XDG_SESSION_DESKTOP=victi`, `XDG_SESSION_TYPE=wayland`, `DESKTOP_SESSION=victi`, `WAYLAND_DISPLAY` (limen's client socket, except for metator), `VICTI_SESSION_PID` (below), and `DISPLAY` once limen has printed one. `MOZ_ENABLE_WAYLAND=1`, `ELECTRON_OZONE_HINT=auto` and, unless the launcher was started with one, `QT_QPA_PLATFORMTHEME=xdgdesktopportal` (Qt programs take the colour scheme from the Settings portal, as GTK programs do by themselves) are given to the parts but not imported. The launcher's own variables (`VICTI_LIMEN`, `VICTI_SHELL`, ... below) do not reach the parts; nor does a `DISPLAY`, `WAYLAND_SOCKET`, `LIMEN_WM_DISPLAY` or `METATOR_SOCKET` the launcher itself was started with. Three are set for the parts instead:

- `VICTI_SCENES`: the scene directory the session uses (below). metator draws its frames, switcher and overview with `VICTI_SCENES/wm`, victi-lock (the daemon and any other) shows `VICTI_SCENES/lock/lock.scn`; both look there themselves, so the launcher passes no scene paths to them.
- `VICTI_SESSION_SOCKET`: the launcher's request socket (below, "Asking the launcher to lock"), to every part but the lock programs the launcher starts.
- `VICTI_SESSION_PID`: the launcher's own process id (whatever the launcher was itself given is replaced). A part that ends the session sends SIGTERM to it (see "Ending"); victi-shell's session menu does for "Log out". A part is not always a direct child of the launcher, so its parent process is not a way to find it. It is also imported into the user manager and D-Bus (so a D-Bus-activated portal carries it), and it is what makes a process this session's for `victi-session --version --all` and Settings' About page: they count the running copies of a part whose environment names this launcher (and the launcher itself), not another session's of the same user (`victi_version::in_session`).
- `PATH`, with `$XDG_RUNTIME_DIR/victi-session-<socket>/bin` first: links to the programs the session runs (limen, metator, victi-shell, victi-lock, victi-portal, scaena, victi-config and victi-session, each where it was found). Key bindings in `metator.toml` name programs (`victi-shell msg launcher toggle`, `victi-lock`), and metator starts them with its `PATH`; this way they are the session's own whether it runs from an installed prefix, a staged tree, a source tree or options. The directory is removed when the session ends.

## The launcher channel: who is trusted

limen trusts two programs of the session more than any other client: the window manager (it sees `limen_window_manager_v1`, places every window, hears every key binding) and the lock program (it may lock the session, and take over a lock whose program died). Who they are is decided by the launcher, not by whoever connects first.

When limen takes `--launcher-fd` (the launcher asks `limen --features` once at start and looks for the line `launcher-fd`; a limen that has no `--features` (it fails) is asked for its `--help`, which names the option if it has it; `--no-launcher-channel` turns it off for a limen that misbehaves with it):

1. The launcher makes a Unix socket pair, keeps one end and starts limen with the other as an inherited descriptor (`--launcher-fd N`). limen then binds no window-manager socket and prints `LIMEN_WM_DISPLAY=` empty.
2. For **every** start of metator (the first and each restart) the launcher makes a new socket pair, sends one end to limen over the channel as one byte, `w`, with the descriptor attached (`SCM_RIGHTS`), closes its copy, and starts metator with the other end as `WAYLAND_SOCKET` (wayland-client takes it before `WAYLAND_DISPLAY`). The same with the byte `l` for every start of victi-lock: the daemon, a take-over `victi-lock --lock-now`, and a lock asked for through the request socket.
3. limen gives the window-manager global only to the `w` connection and the lock manager only to `l` connections; every other client, of the same user or sandboxed, sees neither (the `scenario` `rogue_clients_get_nothing` checks the registry, the old `-wm` path and binding the hidden globals by name).
4. If sending over the channel fails because limen's end is gone (`EPIPE`), the part is not started and the session ends as when limen exits: no lock program could lock again.
5. limen answers on the channel, one byte each (`launcher-replies` in its features; an older limen says nothing, and nothing is lost): the role byte (`w`, `l`) for each connection it took, `?` for one it refused, which the launcher logs with the part it was for (`limen refused the connection handed to it for metator: ...`); `L` when a lock begins and `U` at the unlock, which set and clear the lock note (below) as the lock program's own lines do. The launcher reads them without blocking whenever the channel is readable; it keeps its end open as long as the session runs: limen stops with status 4 when it finds the channel closed (`launcher-gone-exit`), which the launcher logs as such.

Trusted, then: limen; the launcher (it holds the channel); the metator and the victi-lock it started, through their connections. Not trusted: anything else, including programs metator starts (metator keeps its connection to itself and strips `WAYLAND_SOCKET` from their environment) and a `victi-lock` run by a key binding (it asks the daemon or the launcher, below). Same-user ptrace or `pidfd_getfd` on the launcher, limen or metator can still take one of these descriptors (limen's `docs/lock-security.md`, "Residual risks").

**The shell channel.** When limen also lists `shell-fd` among its features, the launcher makes a second socket pair: limen is started with one end (`--shell-fd M`), and every start of victi-shell with a copy of the other (`--shell-fd M`); both are let through to their part alone. Over it the shell hands limen a connection for each scene process and scene host it starts (role `o` for VictiDE's own scenes, `h` with a number for a look's), giving the scene the other end as `WAYLAND_SOCKET`, and says when the person summoned a look's part (`s` with its number). limen counts a client as VictiDE's own only by such a connection (or one handed in over the launcher channel), never by what a process is called, was started with or carries in its environment: so only these scenes' polkit and network dialogs are protected, and no keyboard band is drawn while they have the keys (limen's `docs/architecture.md`, "Who is VictiDE's own"). With a limen that does not take it the launcher says so in one line; then no scene is VictiDE's own to limen. The portal makes a connection for each picker it shows, so it is named by its process instead: when limen also lists `launcher-portal`, the launcher sends limen a pidfd of each portal it starts over the launcher channel (role `p`), and limen counts that process's connections, while it runs, as VictiDE's own and protects its consent dialog (`victi-portal`). A portal D-Bus starts by itself (none was running when a program asked) is any program to limen. Test: `the_shell_channel_joins_limen_and_the_shell_when_limen_takes_it`.

Without the channel (an older limen, or `--no-launcher-channel`) the launcher says so in one line and starts limen with `--wm-socket S-wm`, as before: then any unsandboxed program can lock the session, and the WM socket serves one process at a time, first come first served after a metator restart. Nothing but metator should connect there; the launcher only checks that the socket exists.

`METATOR_SOCKET` is `$XDG_RUNTIME_DIR/metator-<socket>.sock`, the name metator and its clients work out by themselves (metator's `docs/ipc.md`); the launcher sets it so that both sides agree whatever the socket is called.

## Start-up order

1. limen. The launcher refuses to start if something already accepts connections on its socket (and, without the channel, the WM socket), and fails if limen is not installed. It asks `limen --help` whether limen takes the launcher channel, makes the channel, and listens on its request socket. It waits until the client socket accepts a connection (without the channel: and the WM socket exists, without connecting to that one) (30 s at most; if limen exits first, or the time runs out, the session fails and nothing else starts), then for limen's start-up lines on its standard output (`WAYLAND_DISPLAY=`, `LIMEN_WM_DISPLAY=` (empty with the channel), and `DISPLAY=:N` when limen serves X11; 2 s at most).
2. The session's variables into the systemd user manager (`systemctl --user import-environment`) and the D-Bus activation environment (`dbus-update-activation-environment`); without systemd, into D-Bus activation only. A missing tool is skipped with a line. Every call to the init system or the login manager is victi-init's ([init-systems.md](init-systems.md)). Then the password store PAM opened at login (`--keyring`, below, "The keyring"), its variables given to the parts and imported the same way.
3. metator, and its socket answering.
4. victi-shell, then victi-lock, then victi-portal.
5. `systemctl --user start --no-block victi-session.target`: user services and autostart (below). Without systemd the launcher starts the XDG autostart entries itself (below, "Without systemd").

Before step 1, without systemd, when no session bus answers, the launcher runs itself again under `dbus-run-session` (once), so the parts have a bus. Steps 2 and 5, and that, are left out with `--no-env-import` (nested trials and tests, which must not touch the user manager, nor the keyring, of the desktop they run in).

### The keyring

Programs keep passwords in the Secret Service (`org.freedesktop.secrets`). VictiDE has no store of its own: GNOME Keyring (`--keyring gnome`, the default, or `VICTI_KEYRING`), KWallet (`kwallet`) or nothing (`none`) (`launcher/src/keyring.rs`). PAM opens it with the login password: `pam_gnome_keyring.so` in the display manager's `auth` and `session` stacks starts `gnome-keyring-daemon --daemonize --login` and unlocks the `login` keyring (SDDM's file on Arch has the lines; greetd's gets them from `packaging/greetd/prepare.sh`, see its README, "Passwords"). The launcher then runs `gnome-keyring-daemon --start --components=secrets` (`--keyring-components`, any of `secrets`, `pkcs11`, `ssh`): it reaches that daemon through `$XDG_RUNTIME_DIR/keyring/control` and starts the Secret Service in it, so the name is owned, unlocked, before any part runs (with no daemon yet it starts one, locked: the keyring asks for its password when first used). Of what it prints the launcher keeps `GNOME_KEYRING_CONTROL` (printed before version 46; 51 prints nothing, its clients find `$XDG_RUNTIME_DIR/keyring` themselves), and `SSH_AUTH_SOCK` only when `ssh` is asked for (GNOME Keyring 46 and later prints none: then gcr's agent socket, `$XDG_RUNTIME_DIR/gcr/ssh`, when `gcr-ssh-agent.socket` made it); the parts get them, and they are imported into the user manager and D-Bus activation, and unset at the end with the rest. With `kwallet` it runs kwallet-pam's `pam_kwallet_init` (which KDE's autostart entry would run, but systemd's generator skips it: `X-systemd-skip`). A store that is missing or fails is said in one line; the session goes on. Tests: `keyring::tests` (the variables taken, the components, a program leaving a daemon behind, and, where gnome-keyring, libsecret's `secret-tool` and dbus-daemon are installed, a daemon started as PAM and the launcher start it on a private bus and runtime directory, `secret-tool store` and `lookup`, the login keyring locked and unlocked with the password), `the_keyring_is_started_and_its_variables_reach_the_parts_and_the_user_manager`, `the_keyring_is_left_alone_when_told_or_without_the_environment_import`. What only a login shows (PAM itself): the kit README's checklist K1 to K8.

## X11

X11 is limen's: the launcher passes `--xwayland`, limen starts `xwayland-satellite` on the first free display (unless its `limen.toml` says `[xwayland] enabled = false`; limen reads that itself, from the `--config-dir` the launcher passes on) and prints `DISPLAY=:N`. The launcher gives that `DISPLAY` to the parts started after it and imports it; a `DISPLAY=` that comes later (a slow limen) is taken and imported when it comes, for the parts started after it. `--no-xwayland` leaves `--xwayland` out.

## Keeping parts alive

metator, victi-shell and victi-portal are restarted whenever they exit, with exponential back-off: 0.5 s after the first quick failure, doubled each time up to 30 s. A run of 10 s or more is not a quick failure and resets the count. After 5 quick failures in a row the part is given up, with a clear message, and stays down; the session goes on without it. A program that is installed but cannot be started counts as a quick failure. All numbers can be set by arguments (`victi-session --help`).

Between events the launcher sleeps in one `poll`: on a pipe that its signal handlers (SIGTERM, SIGINT, SIGHUP, and SIGCHLD for a part that exited) and the readers of limen's and the lock's output write to, its request socket and the launcher channel, with the next restart or request deadline as the timeout. An idle session does not wake it (it looked at every part every 20 ms before: 50 wake-ups a second, found in a soak run; `an_idle_session_leaves_the_launcher_asleep`).

A restarted metator takes the windows over where limen has them, in their frames, with the focus: metator keeps each window's state with the window in limen (its tag) and reads it back, so every window stays on its workspace, in its place in the layout, floating or tiled, minimized or not, in the mode (tiling or stacking) it was in, and each workspace keeps its layout and the strip's scroll (checked by the full-session scenario; what a tag cannot carry is listed in metator's `docs/architecture.md`, "Open"). A restarted victi-shell starts a new bar; the old one went with its process group.

If limen exits, the session ends: the other parts are stopped and the launcher exits (0 if limen exited cleanly, else 1).

### The lock

victi-lock is not restarted blindly. Its output says whether the session is locked: `locking` and `locked` set the launcher's note, `unlocked` clears it (it prints `locking` before the request leaves for the compositor, so a lock the compositor knows of is never missed). limen's `L` and `U` on the channel set and clear it too, so a lock program that dies before it says anything is still known to have locked. The note is the session's, not one program's: a lock program that dies leaves it set, since limen keeps the session locked.

- A lock program exits, however, while the note is set: limen keeps the session locked and shows nothing but black, and a lock program the launcher starts is the only way back in (with the channel, the only client that may take over). The launcher starts `victi-lock --lock-now` at once; it takes the lock over (limen's `takeovers` count) and shows the password field again. A take-over that dies before it unlocks is followed by another, with back-off once they fail quickly; take-overs are never given up.
- A take-over that ends in an unlock: the daemon is started again at once.
- Any other exit (the daemon failing while nothing is locked, or limen lacking `ext-session-lock-v1` or `ext-idle-notify-v1`): the ordinary back-off and give-up rules.

Every lock is a program the launcher started. A key binding (Super+L in victi-config's defaults) runs a plain `victi-lock`, which asks the running daemon over its socket in the runtime directory and exits once the daemon says `locked`. With the channel a `victi-lock` the launcher did not start cannot lock by itself (limen hides the lock manager from it), so when no daemon answers it asks the launcher (below); only with neither does it try to lock by itself, and with the channel it then fails and says why on its standard error. So the rule above covers a lock asked for by a key too (the full-session scenario checks it; `super_l_with_the_daemon_stopped_locks_through_the_launcher` the launcher's path).

The shell is told the note on a descriptor of its own: for every start of `victi-shell` the launcher makes a socket pair, hands one end to the shell (`--lock-word-fd N`) and writes on its own end `locked` or `unlocked` whenever the note changes, and the note as it is first. The shell lifts what it holds back while the session is locked (the polkit dialog's requests, what plugins see of the screen) only on that word: any program of the user can send it `session unlocked`, or clear logind's `LockedHint`, and neither is believed. If a word cannot be written within a second (a shell that stopped reading it), the launcher stops writing to that shell and says so in the log. The shell is never started without a word: if no socket pair can be made, that start fails as any other would. Test: `the_shell_is_told_the_lock_on_a_descriptor_of_its_own`.

### Asking the launcher to lock

The launcher listens on `$XDG_RUNTIME_DIR/victi-session-<socket>.sock` (`VICTI_SESSION_SOCKET`; mode 0600 in the 0700 runtime directory; a connection from another user is closed unread, by `SO_PEERCRED`). A request is one line of at most 64 bytes, sent within 2 s; the only one is `lock`. The answer is one line: `locked` once the lock program says so (at once if the session is locked already), or `error: ...` (no lock program in the session, it could not be started, it ended without locking, or 60 s passed).

On `lock`: a lock program that is locking already is waited for; a daemon that is running but did not lock (it hangs: the plain `victi-lock` waited 10 s for it) is stopped (SIGTERM, SIGKILL after the grace period); then `victi-lock --lock-now` is started through the channel, as for a take-over, and after its unlock the daemon is started again. A signal to `VICTI_SESSION_PID` would have been simpler but answers nothing and may reach a reused pid; the socket says whether the lock came.

### logind

victi-lock sets logind's `LockedHint` of its session after the compositor confirms the lock and clears it after the unlock (victi-lock's README); victi-portal reads it and refuses every capture while it is set. The daemon also locks on the session's `Lock` signal (`loginctl lock-session`); the `Unlock` signal is ignored.

The lock's settings are victi-lock's own: it reads `[lock]` of `shell.toml` in the configuration directory (`idle_after`, `pam_service`, `lock_before_sleep`). The launcher passes only `--config-dir`, and its options as overrides: `--lock-idle-after SECONDS` (or `VICTI_LOCK_IDLE_AFTER`) as the daemon's `--idle-after`, `--lock-arg ...` as they are (for example `--lock-arg --pam-service --lock-arg login`, or `--lock-arg --no-lock-before-sleep`). The daemon is started even with `idle_after = 0`: it still locks on request and before the system sleeps.

PAM: victi-lock checks passwords through the service `victi-lock` (`/etc/pam.d/victi-lock`, installed by `just install /usr`; the Arch package `victi-shell` lists it in `backup=`). Where that file is missing, victi-lock says so and uses the standard `login` service instead. The launcher passes `[lock] pam_service` of `shell.toml` on, but victi-lock takes only `victi-lock`, `login`, `system-auth`, `system-local-login` and `common-auth`, and only when PAM has a file for it; any other name is ignored with a line on its standard error.

A lock is asked of the compositor before victi-lock's scene starts, and the lock program lets go of the graphics device after each unlock, so the lock's picture follows the black screen by about 0.1 s (lavapipe) to 0.3 s (RTX 4060). Monitors unplugged or plugged in while the daemon waits or while locked are covered: it keys monitors by an id of its own and lets go of an unplugged one (victi-lock's README).

Lock before sleep is the daemon's (a delay inhibitor of logind on the system bus). `dev/try.sh` and the scenarios turn it off (`--no-lock-before-sleep`): a trial or a test must not hold the machine's sleep back.

### Ending

The session ends on SIGTERM, SIGINT or SIGHUP: from outside (the service manager, a terminal) or from a part, which sends SIGTERM to `$VICTI_SESSION_PID` (victi-shell's "Log out"; a test runs it, with the signal sent from a subprocess of a part). The launcher stops `victi-session.target` (waiting at most the grace period), then the parts in the reverse of the start order: SIGTERM to the part's whole process group, SIGKILL after a grace period (5 s), so nothing is left behind. Then it unsets the imported variables in the user manager. Each part also gets `PR_SET_PDEATHSIG`, so it dies if the launcher is killed.

Exit status: 0 after a signal or when limen exited cleanly; 1 when limen failed or could not start, the launcher channel broke, or (with `--only` and no limen) when every part was given up; 2 for a usage error.

### A locked session never falls back to an open console

limen cannot keep the VT once it has exited: logind gives it back to text mode, and a session started from a console login would show the shell that ran `victi-session`, logged in, although the screen was locked. So when limen stops **while the session is locked** — it says so with exit status 3, or it dies of a signal or fails while the launcher's lock note is set or limen's state file says `locked`, or the launcher stops it on a signal while any of these holds — the launcher stops every part as usual and then ends the login session: `loginctl terminate-session $XDG_SESSION_ID`. logind then ends every process of the session, the shell that started the launcher included, and the console shows a login prompt again.

It does not matter which death the launcher sees first. limen stopping drops its clients, so the lock program dies at about the same moment; when its death is seen first, the take-over started for it finds limen's end of the channel closed (limen closes it as it exits). The launcher then gives limen 2 s to exit before it takes the broken channel itself for the end; limen's exit, which says why (status 3), is what ends the session, and the log says `limen exited (exit code 3)` in either order (or `limen ended (...)` when the launcher had to stop it). Either way every part is stopped and the login session ends (`a_locked_session_ends_the_login_session_whichever_death_is_seen_first` in `launcher/tests`, both orders; the scenario `limen_gone_while_locked_ends_the_login_session` checks the outcome, not the order of the lines; found once under load on 2026-12-01, when the log lacked limen's exit).

limen's state file (`state-file` in its features; its path is the `LIMEN_STATE_FILE=` line limen prints at start) holds `locked` or `unlocked`, written at every lock and unlock and left in place when limen ends, however it ends: after a crash or a kill it is limen's own last word, which the launcher reads before it decides; either it or the note saying locked is enough (`limens_state_file_decides_a_locked_end`).

This is done with the DRM backend (a console, or a display manager, which then shows its greeter; nothing changes for `data/victi.desktop`). It is not done nested or headless, where `XDG_SESSION_ID` is that of the desktop around it, which must never be ended (`--on-locked-exit end-login-session|return|auto` overrides; the tests force it with a fake `loginctl` first on `PATH`). Without `XDG_SESSION_ID` the launcher asks the login manager which session its own process belongs to (`GetSessionByPID`, through `busctl`, or `dbus-send` where systemd's tools are missing); only if that finds none can it not end the session, and it says so. Without a login manager (seatd alone) the session cannot be ended either, and the log says why.

From a console, start the session with `exec`, so that no shell is left behind it at all, whatever happens to limen:

```
exec victi-session            # from a text console login; or a display manager
```

A display manager (`data/victi.desktop`) is better still: its session ends with the launcher.

## systemd

`data/systemd/victi-session.target` (installed into `PREFIX/lib/systemd/user/`):

- `BindsTo=graphical-session.target` and `Before=` it: user units that are `PartOf=`/`WantedBy=graphical-session.target` start with the session and stop with it (graphical-session.target has `StopWhenUnneeded=yes`, so it goes when the target stops). `victi-portal.service` from victi-portal is one; PipeWire's and polkit agents' are others.
- `Wants=xdg-desktop-autostart.target`: systemd's `systemd-xdg-autostart-generator` turns `~/.config/autostart/*.desktop` and `/etc/xdg/autostart/*.desktop` into units under that target; their `OnlyShowIn=`/`NotShowIn=` are checked against the imported `XDG_CURRENT_DESKTOP`. This is the XDG autostart of VictiDE; there is no other.
- `Wants=graphical-session-pre.target`, `After=` it.

### Without systemd

`victi-session` finds at start whether systemd is the init system (victi-init's detection; `--init`/`VICTI_INIT` overrides it and is passed to every part). When it is not (runit, OpenRC, s6, dinit, with elogind or seatd), the launcher is the session's only supervisor, as it always was for the parts: the variables go to D-Bus activation only, there is no target, and after the parts the launcher starts the XDG autostart entries itself (`$XDG_CONFIG_HOME/autostart`, then each `$XDG_CONFIG_DIRS/autostart`: a person's file hides the system's of the same name; `Hidden`, `OnlyShowIn`/`NotShowIn` against `XDG_CURRENT_DESKTOP`, `TryExec`, `X-GNOME-Autostart-enabled=false` are honoured), each once, in a process group of its own, and stops them before the parts. Its log says `init system: elogind (...)` and each entry it starts. What each system supports is in [init-systems.md](init-systems.md). Tests: `without_a_service_manager_the_launcher_runs_the_autostart_itself`, `without_a_service_manager_or_a_bus_the_launcher_starts_a_bus`, `without_a_login_manager_a_locked_end_says_why`.

The launcher runs the parts itself rather than as units: the lock rule needs the lock program's output, limen's `DISPLAY` has to reach the others before they start, and the same binary runs nested and in tests without a user manager. Turning parts into units under the target remains possible (open question below).

The portal is started by the launcher when a session bus answers (`DBUS_SESSION_BUS_ADDRESS`, else `$XDG_RUNTIME_DIR/bus`); it is also D-Bus activatable through its installed service file, which only matters when the launcher did not start it.

## Programs and backends

A program is, in this order: the option (`--limen PATH`, ...), the variable (`VICTI_LIMEN`, `VICTI_METATOR`, `VICTI_SHELL`, `VICTI_LOCK`, `VICTI_PORTAL`, `VICTI_SCAENA`), the program of that name next to the launcher (an installed prefix or the staged tree of `just stage-try` keeps its parts together, and they win over others on `PATH`), its name on `PATH`, for victi-portal `PREFIX/lib/victi-portal` and `/usr/lib/victi-portal` (`PREFIX` is where the launcher is installed), and with `--dev` the release build in a source tree (`limen/target/release/limen`, ...; the tree is the nearest directory above the launcher with a `limen/` checkout, or `VICTI_DEV_ROOT`). A part not found is skipped with one line; limen not found ends the session before it starts. The scenes: `--scenes`/`VICTI_SCENES`, else `PREFIX/share/victi/scenes`, `/usr/share/victi/scenes`, or with `--dev` the `victi-shell` checkout.

Backend: `--backend headless|nested|drm`, else `VICTI_BACKEND`, else like limen: `nested` when `WAYLAND_DISPLAY` is set (the launcher runs inside another Wayland session), `drm` otherwise (a display manager or a console). A nested limen is given the launcher's `WAYLAND_DISPLAY` as its host; the parts get limen's. DRM flags pass through: `--limen-arg --drm-connector --limen-arg DP-1`. `--size WxH` goes to limen.

`--only a,b` starts a subset (`limen`, `metator`, `shell`, `lock`, `portal`). Without limen in the list the sockets are assumed to exist, and the launcher ends when every selected part has been given up.

## Settings

The parts read their settings from `~/.config/victi/` (or `--config-dir`), and each has built-in defaults, which are victi-config's `defaults/*.toml` (`victi-config defaults NAME` prints them). They make a usable session without any file: the whole bar (`workspaces`, `title` left; `clock` with the date in the middle; `tray`, `network`, `volume`, `battery` right), notifications, the launcher, frames, the switcher and overview, the shell's wallpaper, on-screen display, session menu, screenshot tool and clipboard history, and every key of the session: the window keys, Super+D (`victi-shell msg launcher toggle`), Super+L (`victi-lock`), Super+N (the notification centre), Super+B (the bar from the keyboard), the volume and backlight keys, Print and Super+Shift+S (screenshots), Super+Escape (the session menu) and Super+V (the clipboard history). A `[[bindings]]` list in `metator.toml` replaces all of those keys. The full-session scenario runs with no settings file at all.

This repository has no settings of its own any more (`data/defaults` is gone: everything it added is victi-config's default now). `just install` puts victi-config's `defaults/*.toml` in `PREFIX/share/victi/defaults`, as files to copy to `~/.config/victi/` and edit; `try.sh` starts with a copy of them for the same reason.

## Working across repositories

On a development machine all repositories sit side by side:

```
VictiDE/
  limen/  limen-protocols/  metator/  scaena/
  victi-shell/  victi-portal/  victi-config/  victi-session/
  victi-settings/   (optional: the settings window; not in the working set, and unknown to `just build` and `dev/setup.sh`; the Arch packages build it from a tarball of the commit the PKGBUILD names)
```

Each repository depends on the others by path (`../limen-protocols`). The same relative paths hold inside `repos/`, so a checkout of this repository with its submodules builds the recorded set, and the side-by-side layout builds whatever is being worked on. `dev/setup.sh [--dry-run]` clones the missing repositories side by side. `just layout=repos build` uses the submodules instead; `just parts="launcher lock" test` restricts a recipe to some parts.

On a machine that cannot build a compositor (macOS), `dev/remote [--with REPO[:NAME]]... [--all] REPO COMMAND...` copies the repositories to a Linux host (over one ssh connection) and runs the command there; `--all` copies the whole working set, `--with victi-portal-capture:victi-portal` lets a worktree stand in for the plain-named checkout.

A change that crosses repositories lands in order: protocols or config first, then the parts that use them, then the submodule revisions here ([working-set.md](working-set.md)).

## Tests

`launcher/tests/` runs the launcher against fake programs (shell scripts standing in for limen and the rest; the test binary itself plays limen's side of the launcher channel): start order, environment (metator's `METATOR_CLIENT_DISPLAY`, `VICTI_SCENES`, `VICTI_SESSION_PID`, `VICTI_SESSION_SOCKET`, the links on `PATH`), the configuration directory for every part (the portal too), the lock's options as overrides of its own settings, readiness, the lock rule, program discovery (next to the launcher first), backends, `DISPLAY` from limen, the target and the environment import, restarts, giving up, session end (also asked for by a part through `VICTI_SESSION_PID`), clean shutdown; the launcher channel (the `--features` probe and the `--help` one for an older limen, limen's replies: a refused connection logged, `L` taken as the lock held, a new connection with its role for each start of metator and the lock, the descriptors of every part listed from `/proc`, no `--debug-socket` in a normal start, the old path for a limen without it and with `--no-launcher-channel`, a broken channel ending the session), the request socket (`lock` stopping a hung daemon and starting a trusted lock), and the locked exit (a fake `loginctl`).

`tests/soak/` (`just soak MINUTES`) runs the whole session headless for a long time under a seeded random walk of realistic use, samples every process and writes a report of growth, drift and failures ([tests/soak/README.md](../tests/soak/README.md)).

`tests/scenarios/` runs the real parts headless through limen's debug socket (see its README): the first-milestone slice (in frames), the full session with the built-in settings (parts, tiling in frames, workspaces through `metator msg`, the bar's glass, the lock on Super+L through the daemon and its take-over when the daemon is killed while locked, the launcher by its key binding starting an application, a frame's close button, a notification and its place after the bar restarted, Alt+Tab, the overview, metator and shell restarts, the portal's screenshot and Settings on a private bus, a GTK program coming up dark, an X11 window, shutdown), the lock take-over on idle (both lock programs through the channel, logind's `LockedHint` on a fake logind), and two outputs (a bar on each, a window moved over, an output unplugged and plugged in again). `tests/scenarios/tests/security.rs`: rogue clients inside the session get nothing, metator restarted five times through new connections, Super+L with a hung daemon locking through the launcher, limen killed or stopped while locked ending the login session.

## Open

- Whether parts should become systemd user units under `victi-session.target` (the lock rule and limen's `DISPLAY` would then need limen or the lock to talk to the user manager).
- Which display manager is the reference: a login through SDDM worked on the test machine, and the own `greetd` screen (`victi-greeter`, installed by `just install`) has not run with a real `greetd`.
- Packages beyond Arch (`packaging/` has Arch recipes and notes for Fedora, Debian and NixOS).
- Building and installing `victi-settings` (its own repository) from here: `dev/setup.sh`, `just build` and `just install` do not know it; only the Arch packages build it. The session menu and `victi-shell msg settings` start it when it is installed; the launcher does not.
