# Upgrading to 0.2.1

What changed is in [CHANGELOG.md](CHANGELOG.md). Two paths: **A** from 0.1.0 directly (skipping 0.2.0), **B** from 0.2.0. Find which one a machine is on with `pacman -Q victide` (or `cat /usr/share/doc/victide/REVISIONS`, which 0.1.0 does not have).

## Common to both: all packages at once, with the session ended

The 0.2.x packages depend on each other at the same version (`limen=0.2.1`, ...), so pacman refuses a partial set. Install all of them in one `pacman -U`, `victi-settings` included (the `victide` meta package depends on it), `victi-greeter` only if it is installed (optional, needs greetd):

```
cd DIR-WITH-THE-PACKAGES
sudo pacman -U limen-0.2.1-1-x86_64.pkg.tar.zst limen-protocols-0.2.1-1-any.pkg.tar.zst \
    metator-0.2.1-1-x86_64.pkg.tar.zst scaena-0.2.1-1-x86_64.pkg.tar.zst \
    victi-shell-0.2.1-1-x86_64.pkg.tar.zst victi-portal-0.2.1-1-x86_64.pkg.tar.zst \
    victi-config-0.2.1-1-x86_64.pkg.tar.zst victi-session-0.2.1-1-x86_64.pkg.tar.zst \
    victi-settings-0.2.1-1-x86_64.pkg.tar.zst victide-0.2.1-1-any.pkg.tar.zst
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

## B. From 0.2.0

- Install as above, with the session ended, and log in again. limen and the window-manager protocol are the same as in 0.2.0, but every part is reinstalled and the packages require 0.2.1 of each other.
- **Settings files: nothing to do.** 0.2.1's default files differ from 0.2.0's only in comments (the new `switch-layout` action is not bound by default), so a metator.toml made from 0.2.0's defaults (step A) stays as it is. To bind `switch-layout` (for example Super+Space) add a `[[bindings]]` entry with `action = "switch-layout"` to it, or use Settings → Shortcuts.
- If limen.toml was edited after 0.2.0 to say `primary = true`, it stays valid.

## What behaves differently (both paths)

- The launcher channel (from 0.2.0): only the session's own lock can lock the screen; Super+L and `loginctl lock-session` work, swaylock and the like do not. If limen stops while the screen is locked, the login session is ended and the display manager's login screen comes back (by design).
- The session is named `victi:X-victi` (`XDG_CURRENT_DESKTOP`).
- The lock's PAM service comes from a fixed list (above).

## What was checked

On the build host with the 0.2.1 build, without installing anything (2026-11-30):

- **Path A, a user's files**: 0.1.0's own default metator.toml and limen.toml (made with the installed 0.1.0 `victi-config`) with a user's changes (the `grim`/`slurp`/`wl-copy` binding on Super+Shift+S; `us,ru`, `grp:alt_shift_toggle`, `[[output]]` HDMI-A-1 and DP-1) load with 0.2.1's `victi-config check`; so do 0.1.0's default victi.toml and shell.toml. The files after the steps (metator.toml from 0.2.1's defaults, limen.toml with `primary = true` on HDMI-A-1): `ok`.
- **Path B**: the metator.toml and limen.toml made by 0.2.0's steps: `ok` with 0.2.1; 0.2.0's and 0.2.1's default metator.toml differ only in comments.
- **Files changing package**: none from 0.1.0 and none from 0.2.0 (no conflicts in `pacman -U`); 0.2.1 drops no file and adds one (`scenes/bar/modules/keyboard.scn`, victi-shell).
- **The session from the packages** (headless, software Vulkan, `smoke-test.sh`, with limen.toml `us,ru`): launcher channel (no window-manager socket, metator and the lock trusted), bar, tiled `foot` with a frame, launcher, screenshot tool, victi-settings directly and through `victi-shell msg settings keyboard`, metator's state with the primary output and both layouts, `switch-layout` making Russian active (the bar's layout module shows EN, then RU, and the on-screen display says so), `victi-lock` locking with its surface up. The password path was not tried (pam_faillock).
- `/etc/pam.d/victi-lock` (victi-shell package) is the lock's default service name, on its list.
