# Upgrading to 0.2.3

What changed is in [CHANGELOG.md](CHANGELOG.md). Two paths: **A** from 0.1.0 directly (skipping the 0.2.x releases), **B** from 0.2.2 (or an earlier 0.2.x). Find which one a machine is on with `pacman -Q victide` (or `cat /usr/share/doc/victide/REVISIONS`, which 0.1.0 does not have).

## Common to both: all packages at once, with the session ended

The 0.2.x packages depend on each other at the same version (`limen=0.2.3`, ...), so pacman refuses a partial set. Install all of them in one `pacman -U`, `victi-settings` included (the `victide` meta package depends on it), `victi-greeter` only if it is installed (optional, needs greetd):

```
cd DIR-WITH-THE-PACKAGES
sudo pacman -U limen-0.2.3-1-x86_64.pkg.tar.zst limen-protocols-0.2.3-1-any.pkg.tar.zst \
    metator-0.2.3-1-x86_64.pkg.tar.zst scaena-0.2.3-1-x86_64.pkg.tar.zst \
    victi-shell-0.2.3-1-x86_64.pkg.tar.zst victi-portal-0.2.3-1-x86_64.pkg.tar.zst \
    victi-config-0.2.3-1-x86_64.pkg.tar.zst victi-session-0.2.3-1-x86_64.pkg.tar.zst \
    victi-settings-0.2.3-1-x86_64.pkg.tar.zst victide-0.2.3-1-any.pkg.tar.zst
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

## B. From 0.2.2 (or an earlier 0.2.x)

- Install as above, with the session ended, and log in again. Only limen, metator, scaena and victi-shell changed from 0.2.2, but the packages require 0.2.3 of each other, so all are installed.
- **Settings files: nothing to do.** victi-config is the same as in 0.2.1 and 0.2.2 (ade5ec6): the files made by the 0.2.x steps (step A) stay as they are.
- From 0.2.2 this fixes animations that jumped after their first frame and the restart of metator on a second right click on a title bar.

## What behaves differently (both paths)

- The launcher channel (from 0.2.0): only the session's own lock can lock the screen; Super+L and `loginctl lock-session` work, swaylock and the like do not. If limen stops while the screen is locked, the login session is ended and the display manager's login screen comes back (by design).
- The session is named `victi:X-victi` (`XDG_CURRENT_DESKTOP`).
- The lock's PAM service comes from a fixed list (above).
- Since 0.2.2: unplugging a monitor while the lock daemon waits no longer leaves a later lock without a surface on some monitor (the lock-out of 0.2.0 and 0.2.1); the session is much quieter when idle (0.2.3: almost no wake-ups).

## What was checked

On the build host with the 0.2.3 build, without installing anything (2026-11-30). `check()` passed in full (every crate's tests, none packaged around); everything below ran against the files of the packages (extracted), with only the test-only programs (limen's `stub-client`, victi-lock built with `test-auth`, the scenario and soak crates) built from the same sources:

- **Path A, a user's files**: 0.1.0's own default metator.toml and limen.toml with a user's changes, and 0.1.0's default victi.toml and shell.toml, load with 0.2.3's `victi-config check`; the files after the steps: `ok`.
- **Path B**: the files made by the 0.2.2 steps: `ok`; 0.2.2's and 0.2.3's default metator.toml are identical.
- **Files changing package**: none from 0.1.0, none from 0.2.2; none dropped, none added. No host path in any installed file (a failure now).
- **The 8 session scenarios** (lavapipe): all pass, nothing skipped.
- **metator's end-to-end test**, its tests in parallel: 24 of 24 pass.
- **The lock and monitors** (`victi-soak loop output-lock 20 --seed 11`): no hang, crash or failed check; every output had a lock surface each time.
- **The smoke test**: the bar sees metator (`wm.present`, workspaces, foot's title); the launcher channel; the window menu by a right click, Escape, keys reach the window; **a second right click with the menu open: metator stays connected (no restart in the launcher's log) and a menu is open**; **animations**: a column moved left runs 441 ms (19 frames), the overview opening 357 ms (21 frames) and closing 352 ms (22 frames), none ended as unseen; launcher, screenshot tool, Settings, layouts, lock. With the test lock: locked, unlocked, a second output plugged in, locked again with a lock surface on both outputs, unlocked; the lock daemon's resident memory on lavapipe: 14 MB at rest, 91 MB locked, 82 MB after the first unlock, 113 MB locked on two outputs, 86 MB after the second unlock.
- The same smoke test on 0.2.2's packages fails the second right click (metator restarted), as expected. Its animations run their length too in this headless session: 0.2.2's cut motions showed with limen's nested backend (its test `frames_follow_each_host_window`, failing in 0.2.2 and passing in this `check()`) and, per limen, on real hardware.
