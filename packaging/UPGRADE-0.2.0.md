# Upgrading from 0.1.0 to 0.2.0

What changed is in [CHANGELOG.md](CHANGELOG.md). This is what to do on a machine that runs the 0.1.0 packages.

## 1. Install every package at once, then restart the session

The window-manager protocol between limen and metator changed incompatibly (limen-protocols revision 4): a new limen with an old metator, or the reverse, cannot talk to each other, and the scenes, the settings schema and the sockets changed with them. So:

- **Install all the packages in one `pacman -U`**, the new `victi-settings` included (the 0.2.0 `victide` meta package depends on it). The 0.2.0 packages depend on each other at the same version (`limen=0.2.0`, ...), so pacman refuses a partial set; the 0.1.0 packages had no versioned dependencies, so it is the upgrade itself that must not be split. `victi-greeter` only if it is installed (it is optional and needs greetd).

  ```
  cd DIR-WITH-THE-PACKAGES
  sudo pacman -U limen-0.2.0-1-x86_64.pkg.tar.zst limen-protocols-0.2.0-1-any.pkg.tar.zst \
      metator-0.2.0-1-x86_64.pkg.tar.zst scaena-0.2.0-1-x86_64.pkg.tar.zst \
      victi-shell-0.2.0-1-x86_64.pkg.tar.zst victi-portal-0.2.0-1-x86_64.pkg.tar.zst \
      victi-config-0.2.0-1-x86_64.pkg.tar.zst victi-session-0.2.0-1-x86_64.pkg.tar.zst \
      victi-settings-0.2.0-1-x86_64.pkg.tar.zst victide-0.2.0-1-any.pkg.tar.zst
  ```

- **End the VictiDE session before installing, and start a new one after.** The running session keeps the old programs in memory, but whatever it starts after the install takes the new files: a part the launcher restarts would be a 0.2.0 binary against 0.1.0 ones (limen 0.1.0 and metator 0.2.0 cannot talk), the shell's supervisor would restart a scene from the new scene files with the old runtime, and the running 0.1.0 `victi-lock` may load its scene from the new files when it next locks. So the order is: log out of VictiDE (session menu, or `loginctl terminate-session`), install from a console or over ssh, adjust the settings files (below), log in again. If the install has to happen inside the running session, log out right after it and do not let the screen lock in between.
- After logging in again, check that the portal is the new one: `systemctl --user status victi-portal.service` should show a start time after the upgrade; if it is older (the user manager outlived the session), `systemctl --user restart victi-portal.service`.

## 2. The settings files in `~/.config/victi/`

Do this **after installing and before logging in again** (from a console or over ssh as the desktop's user), so that no running part reads a half-made file; every part reads its file when it starts anyway.

### metator.toml: make it again from the new defaults

A `[[bindings]]` list in metator.toml **replaces every default binding**. A metator.toml that is a full copy of 0.1.0's defaults therefore hides every binding 0.2.0 adds: the screenshot tool (Print, Shift+Print, Super+Shift+S), the session menu, the clipboard history (Super+V), the layouts, volume and brightness keys. Its one custom binding, Super+Shift+S running `grim`/`slurp`/`wl-copy`, is superseded: 0.2.0 binds Super+Shift+S to the built-in screenshot tool (`victi-shell msg screenshot region`: a region, saved to `~/Pictures/Screenshots/` and copied to the clipboard). So make the file again from the new defaults, keeping the old one:

```
cd ~/.config/victi
cp -p metator.toml metator.toml.0.1.0
victi-config defaults metator > metator.toml
victi-config check metator.toml
```

(Deleting the file has the same effect: the built-in defaults are the same. A file made from the defaults is easier to change later, and the Settings window edits it in place.)

Whether the old file would still load: yes (checked with 0.2.0's `victi-config check`, see below); it is not an error, it only hides the new keys.

### limen.toml: keep it, add the primary monitor

limen.toml is a copy of 0.1.0's defaults with the keyboard layouts (`layout = "us,ru"`, `options = "grp:alt_shift_toggle"`) and two `[[output]]` entries (HDMI-A-1 and DP-1, with their positions). It loads as it is in 0.2.0. Keep it, and mark HDMI-A-1 as the primary monitor by adding one line to **its** `[[output]]` entry (and changing nothing else):

```toml
[[output]]
name = "HDMI-A-1"
primary = true
position = { x = ..., y = ... }   # unchanged
```

then `victi-config check limen.toml`. At most one entry may say `primary = true`. What it does in 0.2.0: limen puts there what belongs to no monitor yet, metator starts the session there and its state names it.

With `us,ru`, key bindings now sit on the key of the first layout in both layouts (Super+Q is the same key with Russian active).

### The other files

victi.toml and shell.toml copies of 0.1.0's defaults load in 0.2.0 (checked). shell.toml gets the new features' tables (`[wallpaper]`, `[osd]`, `[session]`, `[screenshot]`, `[clipboard]`) only from the built-in defaults when it does not name them, which is what a 0.1.0 copy does: nothing to do. A shell.toml that used `[components]` to turn a built-in feature off or replace its scene is now an error naming the table to use instead.

## 3. What behaves differently after the upgrade

- **The launcher channel is on.** victi-session hands metator and the lock to limen itself; limen binds no window-manager socket and lets only the session's own lock program lock the screen. Super+L (`victi-lock`) asks the session's lock daemon, else the session launcher; `loginctl lock-session` locks too (the lock listens to logind and sets `LockedHint`). Another screen locker (swaylock and the like) can no longer lock a VictiDE session.
- **If limen stops while the screen is locked** (a crash under the lock), the session launcher ends the login session (`loginctl terminate-session`): the display manager shows its login screen again, instead of a session without a lock. Expected, not a fault of the upgrade.
- `victi-session --no-launcher-channel` starts the session the 0.1.0 way (for diagnosis only: then any program may lock and limen binds a window-manager socket).

## What was checked

On the build host, with the 0.2.0 build, without installing anything (2026-11-29):

- **The old files load in 0.2.0.** Made with 0.1.0's own `victi-config defaults metator|limen` (the installed `/usr/bin/victi-config`) plus the changes described above (the Super+Shift+S `grim`/`slurp`/`wl-copy` binding; `layout = "us,ru"`, `options = "grp:alt_shift_toggle"`, `[[output]]` HDMI-A-1 and DP-1 with positions), then checked with 0.2.0's `victi-config check`: `metator.toml: ok`, `limen.toml: ok`. 0.1.0's default `victi.toml` and `shell.toml`: ok as well. No upgrade blocker in the schema.
- **The files after the steps above are valid**: metator.toml from 0.2.0's `victi-config defaults metator` (it binds Super+Shift+S to `victi-shell msg screenshot region`) and limen.toml with `primary = true` added to HDMI-A-1: both `ok`.
- **Files changing package**: none between 0.1.0 and 0.2.0 (no file of a 0.1.0 package is in a different 0.2.0 package), so `pacman -U` meets no conflicts between them; no file is dropped.
- The packages require each other at 0.2.0 (`verify.sh`, "versions").
- The session from the packages (headless, software Vulkan; `smoke-test.sh`) runs with the launcher channel (no window-manager socket; limen got metator and the lock as trusted clients), and Super+L's `victi-lock` locks it through the lock daemon ("locked (by the daemon)", the lock surface up). The password path was not tried (a wrong password would count against the test account in pam_faillock); metator's state names the primary output.
