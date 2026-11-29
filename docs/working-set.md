# The working set

`repos/` holds every other repository of VictiDE as a git submodule. Their recorded revisions are the working set: a combination of the parts that has been built and tested together. Nothing else records which revisions work with each other, so the submodules move only when that has been checked.

| Submodule | What |
|---|---|
| `repos/limen` | the compositor |
| `repos/limen-protocols` | the `limen_*` protocols |
| `repos/metator` | the window manager |
| `repos/scaena` | the scene runtime |
| `repos/victi-shell` | the shell's scenes, its supervisor, victi-lock |
| `repos/victi-portal` | the portal backend |
| `repos/victi-config` | the settings schema |

The URLs are relative (`../limen.git`), so the submodules come from wherever this repository was cloned from.

## Building the recorded set

```
git clone --recurse-submodules <url>/victi-session.git
cd victi-session
just layout=repos build
just layout=repos scenario
```

Inside `repos/` the repositories sit side by side, as they do on a development machine, so their path dependencies (`../limen-protocols`, `../../scaena`) resolve the same way.

## Moving it forward

When parts have changed on their `main` branches (or a cross-repository change has landed everywhere):

1. Put the side-by-side checkouts on the revisions to record, usually each repository's `main`, with clean working trees:
   ```
   for r in limen limen-protocols metator scaena victi-shell victi-portal victi-config; do
       git -C ../$r status --short; git -C ../$r log -1 --format="$r %h %s"
   done
   ```
2. Build and check them together, on a Linux machine (or from macOS with `dev/remote --all victi-session just build`, and the same for the rest):
   ```
   just build
   just check            # fmt, clippy and tests in every part, and the scenes
   just scenario         # the end-to-end scenarios; also VICTI_SCENARIO_GPU=hardware
   ```
3. Look at what the scenarios skipped (`skipped: ...` lines): a skip that a newly merged part should have removed means the scenario has to be tightened in the same change.
4. Record the revisions without cloning anything, from this repository:
   ```
   for r in limen limen-protocols metator scaena victi-shell victi-portal victi-config; do
       git update-index --cacheinfo 160000,$(git -C ../$r rev-parse main),repos/$r
   done
   git diff --cached --submodule=short
   ```
   (or, in a checkout with initialised submodules, `git -C repos/$r checkout <rev>` and `git add repos/$r`).
5. Rewrite the pinned revisions of the Arch packages from the new gitlinks: `packaging/arch/update-revisions.sh` (and, if a part's `Cargo.lock` no longer holds for the set, `packaging/arch/update-locks.sh`; see packaging/release.md), then `just package-arch` builds the set as packages.
6. Commit with the revisions and what was run in the message, for example "limen 00a251a, metator 40bf2d0, ...: slice, full session and lock take-over pass on lavapipe and the RTX 4060".

A new repository joins with `git submodule add ../NAME.git repos/NAME`, a line in the table above, and its part in `build/justfile` (`crate_dir`, `bin_name`, `parts`).

## Order of landing

A change that crosses repositories lands in this order: `limen-protocols` and `victi-config` first, then the parts that use them, and the submodule revisions here last. Between the first and the last step the side-by-side checkouts may not build together; the recorded set always does.
