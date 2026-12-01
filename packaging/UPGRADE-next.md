# Upgrading to the next release (stub)

What changed is in [CHANGELOG.md](CHANGELOG.md), "Unreleased". This note is filled in when the release is made; for now it holds what a person upgrading must do by hand.

## Every package at once

limen-protocols is at the sixth revision of the window-manager protocol: limen and metator of the next release refuse those of 0.2.4. Install every VictiDE package in one transaction and start a new session (log out and in); never upgrade limen or metator alone under a running session.

## The settings files in `~/.config/victi/`

### shell.toml: `[bar] height` is the islands' height

The bar is floating islands now, and `[bar] height` is their height (default 30); the bar keeps that and 8 px either side (46 px at 30). There is no migration: a shell.toml that sets `height = 40` (a copy of the old defaults, or one Settings wrote) now gets 40 px islands and a 56 px bar. Set it to 30, or remove the line:

```
cd ~/.config/victi
grep -n '^height' shell.toml          # under [bar]
sed -i.bak '/^\[bar\]/,/^\[/ s/^height = 40$/height = 30/' shell.toml
victi-config check shell.toml
```

The same holds for `[dock] icon_size = 48` and `magnification = 1.6`, the old defaults written out: the new ones are 44 and 1.4.
