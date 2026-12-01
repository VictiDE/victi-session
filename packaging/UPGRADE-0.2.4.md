# Upgrading to 0.2.4

What changed is in [CHANGELOG.md](CHANGELOG.md). This note is for a machine on **0.2.3**. From 0.1.0, do the steps of [UPGRADE-0.2.3.md](UPGRADE-0.2.3.md) (path A) with these packages instead; the settings steps below replace its metator.toml step.

The packages are `0.2.4-1`. A preview, `0.2.4-0.1`, came before them; a machine on the preview upgrades with the same `pacman -U` (section 3).

## 1. All packages at once, with the session ended

0.2.4 speaks the **fifth revision** of the window-manager protocol: limen 0.2.4 with metator 0.2.3, or the reverse, cannot work together. The packages require `=0.2.4` of each other, so pacman refuses a partial set; it is the switch itself that must not happen inside a running session.

1. Log out of VictiDE (session menu → Log out, or `loginctl terminate-session`).
2. From a console or over ssh:

   ```
   sudo pacman -U limen-0.2.4-1-x86_64.pkg.tar.zst limen-protocols-0.2.4-1-any.pkg.tar.zst \
       metator-0.2.4-1-x86_64.pkg.tar.zst scaena-0.2.4-1-x86_64.pkg.tar.zst \
       victi-shell-0.2.4-1-x86_64.pkg.tar.zst victi-portal-0.2.4-1-x86_64.pkg.tar.zst \
       victi-config-0.2.4-1-x86_64.pkg.tar.zst victi-session-0.2.4-1-x86_64.pkg.tar.zst \
       victi-settings-0.2.4-1-x86_64.pkg.tar.zst victide-0.2.4-1-any.pkg.tar.zst
   ```

   (`victi-greeter-0.2.4-1` only where victi-greeter is installed.)
3. The settings files (2. below), as the desktop's user.
4. Log in again. `systemctl --user status victi-portal.service` should show a start after the upgrade; if not, `systemctl --user restart victi-portal.service`.

## 2. The settings files in `~/.config/victi/`

### metator.toml: the new defaults

A metator.toml made on 0.2.3 may be a full copy of 0.2.3's defaults. A `[[bindings]]` list replaces every default binding, so that copy would hide what 0.2.4's defaults add or change. Replace it with 0.2.4's (keeping the old one):

```
cd ~/.config/victi
cp -p metator.toml metator.toml.0.2.3
victi-config defaults metator > metator.toml      # or copy a prepared metator.toml
victi-config check metator.toml
```

The 0.2.3 copy still loads (checked below); it only hides the new defaults.

### limen.toml: keep it

`layout = "us,ru"`, `options = "grp:alt_shift_toggle"` and the two `[[output]]` entries with HDMI-A-1 `primary = true` load as they are.

### shell.toml: only the monitors-off time

0.2.4 powers the monitors off after 10 minutes of idle time (`[lock] monitors_off_after = 600`). To keep them on, create `~/.config/victi/shell.toml` with only:

```toml
version = 1
[lock]
monitors_off_after = 0
```

Every other setting of shell.toml keeps its default (the bar, the dock, the default wallpaper picture, the lock after 5 minutes): a file names only what it changes.

### victi.toml

None is needed.

## 3. From the preview 0.2.4-0.1 instead of 0.2.3

- The same protocol revision as 0.2.4-1: nothing is incompatible, but install every package at once all the same (the packages require `=0.2.4` of each other) and log out and in, so that no 0.2.4-0.1 program keeps running beside 0.2.4-1 ones; the preview's scene host keeps every clipboard offer it was ever sent (above all over monitor changes), which only a new session lets go of.
- **Settings files: nothing to do.** victi-config is the same (74d8395): files made from the preview's steps stay as they are.

## What changes after the upgrade

- The dock at the bottom of each monitor: shown on an empty desktop, slid away under windows; the bottom edge brings it back.
- The wallpaper is VictiDE's picture (Tide) instead of the gradient, unless shell.toml says otherwise.
- Without `monitors_off_after = 0`, the monitors go off after 10 minutes idle; a key or the mouse wakes them to the lock screen.

## What was checked

**0.2.4-1** (2026-12-01), on the build host, lavapipe, nothing installed, against the files of the packages (extracted):

- `check()` in full, nothing packaged around: 88 test targets, 2620 tests passed, 0 failed, 19 ignored; limen skipped 28 by its own rules (dmabuf, GBM and DRM tests that need a GPU, no `wlr-randr`). scaena's `a_text_in_a_row_changes_in_one_frame` and `a_card_out_of_memory_keeps_the_last_frame_and_paints_again_by_itself` passed.
- `verify.sh` passes; no file changes package from the preview, one added (a soak report in `doc/victi-session/`); scaena's notices name both vendored crates.
- The smoke test passes twice (defaults; a user's shell.toml with the test lock): everything of the preview's list below, and **ten output plug/unplug cycles** with a copy and the launcher each: `wl_data_offer` objects 7 → 7 and the scene host's private memory 273.1 → 267.0 MB (268.4 → 271.4 MB in the second run) from the second cycle to the tenth (the preview: 13 → 37, +43 MB); **20 output mode changes** in 2 s: metator kept running with its windows. With a user's shell.toml the lock says "the monitors are never powered off when idle".
- A user's files: as for the preview (victi-config is the same).

For the preview 0.2.4-0.1 (2026-11-30):

On the build host with the preview build (no `check()`), without installing anything (2026-11-30), against the files of the packages (extracted):

- **A user's files**: a metator.toml that is 0.2.3's defaults (made with 0.2.3's own `victi-config defaults metator`), limen.toml with `us,ru`, `grp:alt_shift_toggle` and HDMI-A-1 primary, and the shell.toml above: all `ok` with 0.2.4's `victi-config check`. 0.2.4's default metator.toml has 104 bindings to 0.2.3's 77: 27 new (Super+Shift+1…9 and Super+Ctrl+1…9 to move a window or a column to a workspace, Super+Home/End and Super+Ctrl+Home/End, Super+Ctrl+C/F/R, Super+Shift+Escape for the shortcuts-inhibitor toggle, Super+Shift+V), none changed or removed; 22 bindings repeat while held, 6 work at the lock screen. The 0.2.3 copy would hide all of that.
- **The shell.toml with only `[lock] monitors_off_after = 0`**, in a whole session: the lock says "the monitors are never powered off when idle" (without the file: "after 600 s"); the dock is there on an empty desktop and slides away under a window; the wallpaper is the Tide picture; everything else below passes as without the file.
- **Packages**: `verify.sh` passes (no file in two packages, no host path, scene directories in their packages including `dock`, the three wallpapers in victi-shell's, `=0.2.4` dependencies, REVISION files, desktop entries valid). No file changes package from 0.2.3; new: the dock's scene, the wallpapers, `scenes/settings/victi.svg`, THIRD-PARTY.md of limen, metator and victi-portal.
- **The smoke test** (headless, lavapipe; twice: defaults, and a user's shell.toml with the test lock): the bar sees metator; the launcher channel; the window menu, Escape, keys reach the window; a second right click keeps metator connected and a menu open; animations run their length (a column moved: 429 ms, the overview: 328 and 382 ms; none ended as unseen); `victi-shell msg status`; Settings directly and through `msg settings`; `metator msg action focus-floating` accepted; `limen --features` lists `launcher-fd` (and 15 more); Caps Lock pressed through limen's debug socket: metator's `keyboard.caps_lock` false, true, false; **a fullscreen window beside another**: fullscreen covers the output while focused, `focus-right` focuses and shows the neighbour with the fullscreen one under it, `focus-left` covers the output again; lock twice with a second output plugged in between: both outputs covered each time, both unlocked.
- Not run for the preview: `check()`, the 8 scenarios, metator's end-to-end test, the soak (a soak runs separately; the final 0.2.4-1 gets all of them).
