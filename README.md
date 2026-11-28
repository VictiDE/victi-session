# victi-session

What turns the parts of VictiDE into one desktop: the session launcher, the build of everything together, packaging, and the record of which revisions of the other repositories work with each other.

- License: GPL-3.0
- Whole-DE design: [docs/architecture.md](docs/architecture.md)
- This repository: [docs/session.md](docs/session.md)

## Status

First version.

- `launcher/`: the `victi-session` binary. Starts `limen`, `metator`, `xwayland-satellite`, `victi-shell`, `victi-portal` in order and keeps them running. Tested against fake programs.
- `data/victi.desktop`: the entry for display managers.
- `dev/setup.sh`: clones the other repositories side by side. `dev/remote`: builds on a Linux host.
- `justfile` (imports `build/justfile`): `build`, `test`, `clippy`, `check-scenes`, `install PREFIX`, `run-headless`.
- Not yet: the lock-screen rule, user autostart, systemd units, packaging, end-to-end scenarios (`tests/scenarios/`).

```
sh dev/setup.sh --dry-run     # what would be cloned
just build                    # needs the repositories side by side
just run-headless             # after `just build`; limen headless on a private socket
cd launcher && cargo test
```

`victi-session --help` lists the options. A session started by a display manager needs only `victi-session`; paths to the parts, the backend and the scenes directory default to names on `PATH`, `drm` and `/usr/share/victi/scenes`.
