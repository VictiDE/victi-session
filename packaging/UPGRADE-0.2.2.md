# Upgrading to 0.2.2

What changed is in [CHANGELOG.md](CHANGELOG.md). Two paths: **A** from 0.1.0 directly (skipping the 0.2.0 and 0.2.1 releases), **B** from 0.2.1 (or 0.2.0). Find which one a machine is on with `pacman -Q victide` (or `cat /usr/share/doc/victide/REVISIONS`, which 0.1.0 does not have).

## Common to both: all packages at once, with the session ended

The 0.2.x packages depend on each other at the same version (`limen=0.2.2`, ...), so pacman refuses a partial set. Install all of them in one `pacman -U`, `victi-settings` included (the `victide` meta package depends on it), `victi-greeter` only if it is installed (optional, needs greetd):

```
cd DIR-WITH-THE-PACKAGES
sudo pacman -U limen-0.2.2-1-x86_64.pkg.tar.zst limen-protocols-0.2.2-1-any.pkg.tar.zst \
    metator-0.2.2-1-x86_64.pkg.tar.zst scaena-0.2.2-1-x86_64.pkg.tar.zst \
    victi-shell-0.2.2-1-x86_64.pkg.tar.zst victi-portal-0.2.2-1-x86_64.pkg.tar.zst \
    victi-config-0.2.2-1-x86_64.pkg.tar.zst victi-session-0.2.2-1-x86_64.pkg.tar.zst \
    victi-settings-0.2.2-1-x86_64.pkg.tar.zst victide-0.2.2-1-any.pkg.tar.zst
```

**End the VictiDE session first** (session menu → Log out, or `loginctl terminate-session`), install from a console or over ssh, do the settings steps below, then log in again. A running session keeps its old programs in memory, but whatever it starts after the install would be a new binary next to old ones (a restarted part, a scene the shell restarts, the lock loading its scene when it next locks). From 0.1.0 this matters most: limen 0.1.0 and metator 0.2.x cannot talk at all.

After logging in, `systemctl --user status victi-portal.service` should show a start time after the upgrade; if not (the user manager outlived the session), `systemctl --user restart victi-portal.service`.

## A. From 0.1.0

Everything of [UPGRADE-0.2.0.md](UPGRADE-0.2.0.md) applies; in short, as the desktop's user, after installing and before logging in:

### metator.toml: make it again from the new defaults

A `[[bindings]]` list replaces every default binding, so a metator.toml that is a full copy of 0.1.0's defaults hides every key added since: the screenshot tool (Print, Shift+Print, Super+Shift+S), the session menu, the clipboard history (Super+V), layouts, volume and brightness. Its one custom binding (Super+Shift+S running `grim`/`slurp`/`wl-copy`) is superseded by the built-in screenshot tool on the same keys (a region, saved to `~/Pictures/Screenshots/`, copied).

```
cd ~/.config/victi
cp -p metator.toml metator.toml.0.1.0
victi-config defaults metator > metator.toml
victi-config check metator.toml
```

The old file would still load (checked, below); it only hides the new keys.

### limen.toml: keep it, mark the primary monitor

Keep the file (its `layout = "us,ru"`, `options = "grp:alt_shift_toggle"` and the two `[[output]]` entries load as they are). Add one line to the HDMI-A-1 entry, changing nothing else:

```toml
[[output]]
name = "HDMI-A-1"
primary = true
position = { x = ..., y = ... }   # unchanged
```

then `victi-config check limen.toml`. limen puts there what belongs to no monitor yet, metator starts the session there, and the shell opens its one-monitor overlays (launcher, session menu, screenshot tool, clipboard) there. With two layouts the bar shows the active one (a click switches); Alt+Shift keeps switching as before. Key bindings sit on the keys of the first layout (`us`) in both.

### victi.toml, shell.toml

Copies of 0.1.0's defaults load (checked). 0.1.0's default `[lock] pam_service = "victi-lock"` is on the lock's list of accepted services, and the package installs `/etc/pam.d/victi-lock`: nothing to do. A shell.toml that names another PAM service than `victi-lock`, `login`, `system-auth`, `system-local-login` or `common-auth` is ignored for it (the lock says so and uses `victi-lock`).

## B. From 0.2.1 (or 0.2.0)

- Install as above, with the session ended, and log in again. limen-protocols and the window-manager protocol are the same as in 0.2.x, but every part is reinstalled and the packages require 0.2.2 of each other.
- **Settings files: nothing to do.** victi-config is the same as in 0.2.1 (ade5ec6): the default files and the schema have not changed, so the files made by the 0.2.0 or 0.2.1 steps (step A) stay as they are.
- From 0.2.0: 0.2.0's shell could refuse metator's state (a bar without workspaces or title); 0.2.2 is checked against that (below).

## What behaves differently (both paths)

- The launcher channel (from 0.2.0): only the session's own lock can lock the screen; Super+L and `loginctl lock-session` work, swaylock and the like do not. If limen stops while the screen is locked, the login session is ended and the display manager's login screen comes back (by design).
- The session is named `victi:X-victi` (`XDG_CURRENT_DESKTOP`).
- The lock's PAM service comes from a fixed list (above).
- New in 0.2.2: unplugging a monitor while the screen is unlocked and the lock daemon waits no longer leaves a later lock without a surface on some monitor (the lock-out of 0.2.0 and 0.2.1); the session is much quieter when idle.

## What was checked

On the build host with the 0.2.2 build, without installing anything (2026-11-30). Everything below ran against the files of the packages themselves (extracted), except the test-only programs (limen's `stub-client`, victi-lock built with `test-auth`, the scenario and soak crates), built from the same sources:

- **Path A, a user's files**: 0.1.0's own default metator.toml and limen.toml with a user's changes load with 0.2.2's `victi-config check`, as do 0.1.0's default victi.toml and shell.toml; the files after the steps (metator.toml from 0.2.2's defaults, limen.toml with `primary = true` on HDMI-A-1): `ok`.
- **Path B**: the files made by the 0.2.1 steps: `ok`; 0.2.1's and 0.2.2's default metator.toml are identical.
- **Files changing package**: none from 0.1.0, none from 0.2.1; 0.2.2 drops nothing and adds a soak report in `doc/victi-session/` and `scenes/portal/focusable.scn`.
- **The session scenarios** (`tests/scenarios`, lavapipe): all 8 pass (`thin_slice`, `full_session`, `lock_take_over`, `two_outputs`, `rogue_clients_get_nothing`, `metator_restarts_through_fresh_connections`, `super_l_with_the_daemon_stopped_locks_through_the_launcher`, `limen_gone_while_locked_ends_the_login_session`), nothing skipped (the portal, zenity, X11 ran).
- **metator's end-to-end test** (lavapipe): 23 of 23 pass run one at a time; run in parallel two of them (`gestures_under_limen`, `metator_under_limen`) fail because one test's session sees another's window (a test-isolation problem of the harness; both pass alone, 3 of 3).
- **The lock and monitors** (`victi-soak loop output-lock 20 --seed 11`): 20 output changes each followed by a lock: every output had a lock surface each time; no hang, no crash, no failed check.
- **The smoke test** (`smoke-test.sh`): the bar sees metator (its `wm.present` true; its `wm.state` with workspace 1 shown and occupied, the mode, foot's title), launcher channel, launcher, screenshot tool, Settings, layouts, lock; metator's window menu opened by a right click on a title bar, closed with Escape, and typed keys reach the window after it (0.2.1 lost the first key there). **Fails**: a second right click on a title bar while the window menu is open makes limen end metator's connection ("xdg_popup was not created on the topmost popup"); metator is started again at once and keeps the windows. 0.2.1 does the same.
