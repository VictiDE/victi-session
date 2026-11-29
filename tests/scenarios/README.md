# End-to-end scenarios

Runs that need several real parts. Each one starts the session with the real launcher on limen's headless backend (software Vulkan), drives it and looks at it through limen's debug socket (`limen --debug-socket`, see `limen/README.md`), and checks geometry (the scene limen reports) and the picture (pixels of the last frame).

```
just build        # the parts, once
just scenario     # cargo test --release here, with the binaries just built
```

`just scenario` builds nothing but this test crate: it takes the binaries from the side-by-side checkouts through environment variables (`VICTI_SESSION`, `VICTI_LIMEN`, `VICTI_STUB_CLIENT`, `VICTI_METATOR`, `VICTI_SHELL`, `VICTI_SCAENA`, `VICTI_SCENES`; see `src/lib.rs`) and fails with a list of what is missing. Every session runs in a private runtime directory (`/tmp/victi-test-slice-*`, mode 700), never on the caller's display, and the test fails if any process of the session is left behind.

Pictures and scene dumps (`NN-step.png`, `NN-step.json`) and the logs are written to `target/scenarios/<scenario>/` (or `$VICTI_SCENARIO_OUT`), for people to look at.

| Scenario | What it checks |
|---|---|
| `tests/slice.rs` | the first-milestone slice: the bar (a 40 px top layer, the usable area below it, its lit rim and the clock centred in it); one, two and three stub windows in scrolling columns with the gaps from `metator.toml`, the newest focused, the strip scrolled; Super+Space to stacking and back; Super+Q closing the focused window and the rest laid out again; a client going away |

Planned: locking and unlocking, a window-manager restart with windows open, a shell crash.
