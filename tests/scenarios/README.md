# End-to-end scenarios

Runs that need several real parts. Each one starts the session with the real launcher on limen's headless backend (software Vulkan), drives it and looks at it through limen's debug socket (`limen --debug-socket`, see `limen/README.md`), and checks geometry (the scene limen reports) and the picture (pixels of the last frame).

```
just build        # the parts, once
just scenario     # cargo test --release here, with the binaries just built
```

`just scenario` builds nothing but this test crate and the test build of victi-lock (`--features test-auth`, which accepts `VICTI_LOCK_TEST_PASSWORD` instead of asking PAM; never installed): it takes the binaries from the side-by-side checkouts through environment variables (`VICTI_SESSION`, `VICTI_LIMEN`, `VICTI_STUB_CLIENT`, `VICTI_METATOR`, `VICTI_SHELL`, `VICTI_SCAENA`, `VICTI_SCENES`, and the optional `VICTI_LOCK` and `VICTI_PORTAL`; see `src/lib.rs`) and fails with a list of what is missing. Every session runs in a private runtime directory (`/tmp/victi-test-slice-*`, mode 700), never on the caller's display or bus, and the test fails if any process of the session is left behind (found by its environment, and by the pids the launcher logged, since victi-lock is not dumpable). Where a session needs a bus (the portal), the scenario starts its own `dbus-daemon` and `pipewire` in that directory and stops them afterwards.

Rendering uses lavapipe; `VICTI_SCENARIO_GPU=hardware just scenario` runs on the GPU.

Pictures and scene dumps (`NN-step.png`, `NN-step.json`) and the logs are written to `target/scenarios/<scenario>/` (or `$VICTI_SCENARIO_OUT`), for people to look at.

| Scenario | What it checks |
|---|---|
| `tests/slice.rs` | the first-milestone slice: the bar (a 40 px top layer, the usable area below it, its lit rim and the clock centred in it); one, two and three stub windows in scrolling columns with the gaps from `metator.toml`, each inside metator's frame (a 2 px border while tiled), the newest focused, the strip scrolled; Super+Space to stacking (a title bar on every window, inside the box it had) and back; Super+Q closing the focused window and the rest laid out again; a client going away |
| `tests/full.rs`, `full_session` | with the session's own settings (`data/defaults`): the launcher starts every part (limen with X11, metator with the shell's scenes, the shell, the lock daemon, the portal on a private bus) in order; the bar with compositor glass; two windows tiled, each in a frame (the decoration round the slot, the content inside it, the border drawn); workspace 2 and back through `metator msg`, a window there; `victi-lock --lock-now` hides the session, the test password unlocks it and the windows, focus and bar are back; Super+D opens the launcher (metator spawns `victi-shell msg launcher toggle` from the session's own programs), typing filters it to the scenario's one application, Enter starts it in a frame; in stacking mode a click on its frame's close button closes it; `notify-send` on the private bus shows a notification card; Alt+Tab shows the switcher and letting Alt go focuses the other window; Super+Tab shows the overview (the windows scaled, two shell surfaces) and a click picks a window; metator SIGKILLed and restarted by the launcher with the windows in their columns and frames, the focus kept and the window of workspace 2 back there; the shell's supervisor SIGKILLed and restarted with a new bar; a Screenshot through the session's victi-portal equal to what limen shows; an X11 program (`xmessage`) on the display limen printed; SIGTERM to the launcher leaves nothing |
| `tests/full.rs`, `lock_take_over` | the lock daemon locks after 2 s idle; killed holding the lock, the session stays locked and the launcher's `victi-lock --lock-now` takes the lock over (limen counts the take-over); a wrong password is refused, the right one unlocks; the daemon is started again |

A scenario session's `XDG_DATA_HOME` is in its runtime directory and holds one desktop entry of its own, `Stub Window`, which opens a stub window; whatever a scene saves (the launcher's history) stays there too.

What a machine or a build cannot do is skipped with a printed `skipped: WHAT: WHY` line: the portal without `VICTI_PORTAL` or without `dbus-daemon`/`pipewire`, the notification without them or without `notify-send`, X11 without `xwayland-satellite` or `xmessage`, the lock without `VICTI_LOCK`. `note:` lines say what was seen where a part is known to fall short : the closed launcher or a notification card keeping its surface, the overview's backdrop not showing.
