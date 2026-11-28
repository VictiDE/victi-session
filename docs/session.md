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
    src/main.rs
  data/
    victi.desktop      the entry display managers list
    systemd/           user units, for those who start parts through systemd
  dev/
    remote             copies repositories to a Linux build host and runs a command there
    setup.sh           clones every repository side by side
  build/
    justfile           build, test, install, for all parts
  packaging/
    arch/              PKGBUILDs
  tests/
    scenarios/         end-to-end runs that need several parts
  docs/
    architecture.md    the whole-DE design
    session.md         this file
    milestones/        one plan per milestone
```

## Start-up order

1. `victi-session` sets the session environment and starts `limen`.
2. When `limen` is ready, the environment (`WAYLAND_DISPLAY` and the rest) is imported into the D-Bus and systemd user sessions.
3. `metator` starts. Until it has bound the window-management protocol, `limen` shows no windows.
4. `xwayland-satellite`, then `victi-shell`, then `victi-portal`.
5. User autostart entries.

## Keeping parts alive

`victi-session` restarts `metator`, `victi-shell` and `victi-portal` if they exit, with a back-off, and stops retrying after repeated quick failures so a broken part cannot spin. If `limen` exits, the session ends.

The lock program is the exception: it is not restarted blindly. If it dies while the session is locked, the session stays locked and a fresh lock program is started to take over the existing lock.

## Working across repositories

On a development machine all repositories sit side by side:

```
VictiDE/
  limen/  limen-protocols/  metator/  scaena/
  victi-shell/  victi-portal/  victi-config/  victi-session/
```

Each repository depends on the others by path (`../limen-protocols`). The same relative paths hold inside `repos/`, so a checkout of this repository with its submodules builds the recorded set, and the side-by-side layout builds whatever is being worked on. A protocol change is built and tested in every part before anything is committed.

On a machine that cannot build a compositor (macOS), `dev/remote REPO COMMAND...` copies the repositories to a Linux host and runs the command there.

A change that crosses repositories lands in order: protocols or config first, then the parts that use them, then the submodule revisions here. The submodule update is the statement that the set works; the end-to-end tests run against it.

## Tests

`tests/scenarios/` holds runs that need more than one part: the first-milestone slice, locking and unlocking, a WM restart with windows open, a shell crash.

## First milestone

`dev/setup.sh`, `dev/remote`, a `justfile` that builds the four parts in the slice, a launcher that starts `limen`, `metator` and the bar, and the slice scenario as a test.

## Open

- Whether parts are started by `victi-session` directly or as systemd user units it controls.
- Which display manager is the reference until the own `greetd` screen exists.
- Packaging beyond Arch.
