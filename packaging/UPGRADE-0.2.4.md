# Upgrading to 0.2.4 (preview 0.2.4-0.1)

What changed is in [CHANGELOG.md](CHANGELOG.md). This note is for a machine on **0.2.3**. From 0.1.0, do the steps of [UPGRADE-0.2.3.md](UPGRADE-0.2.3.md) (path A) with these packages instead; the settings steps below replace its metator.toml step.

The preview's packages are version `0.2.4-0.1`; the final `0.2.4-1` installs over them with a plain `pacman -U` later.

## 1. All packages at once, with the session ended

0.2.4 speaks the **fifth revision** of the window-manager protocol: limen 0.2.4 with metator 0.2.3, or the reverse, cannot work together. The packages require `=0.2.4` of each other, so pacman refuses a partial set; it is the switch itself that must not happen inside a running session.

1. Log out of VictiDE (session menu → Log out, or `loginctl terminate-session`).
2. From a console or over ssh:

   ```
   sudo pacman -U limen-0.2.4-0.1-x86_64.pkg.tar.zst limen-protocols-0.2.4-0.1-any.pkg.tar.zst \
       metator-0.2.4-0.1-x86_64.pkg.tar.zst scaena-0.2.4-0.1-x86_64.pkg.tar.zst \
       victi-shell-0.2.4-0.1-x86_64.pkg.tar.zst victi-portal-0.2.4-0.1-x86_64.pkg.tar.zst \
       victi-config-0.2.4-0.1-x86_64.pkg.tar.zst victi-session-0.2.4-0.1-x86_64.pkg.tar.zst \
       victi-settings-0.2.4-0.1-x86_64.pkg.tar.zst victide-0.2.4-0.1-any.pkg.tar.zst
   ```

   (`victi-greeter-0.2.4-0.1` only where victi-greeter is installed.)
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

## What changes after the upgrade

- The dock at the bottom of each monitor: shown on an empty desktop, slid away under windows; the bottom edge brings it back.
- The wallpaper is VictiDE's picture (Tide) instead of the gradient, unless shell.toml says otherwise.
- Without `monitors_off_after = 0`, the monitors go off after 10 minutes idle; a key or the mouse wakes them to the lock screen.

## What was checked

RESULTS
