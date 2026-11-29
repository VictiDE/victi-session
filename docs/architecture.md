# VictiDE architecture

Decision record, 2026-11-29. This document states what was decided and why, and is the basis for planning the first milestone. Time figures in it are rough estimates, not calculations.

## 1. What VictiDE is

VictiDE is a new Linux desktop environment for Wayland, written from scratch. It is not a successor to an earlier desktop design of its author's (a niri and quickshell setup), which stays a separate thing. VictiDE takes ideas and taste from it, but does not have to repeat its features.

The project's priority is the quality and freedom of visual effects (glass, blur, refraction, motion). The date of the first version comes second to that.

## 2. Parts and boundaries

VictiDE is several processes. The compositor knows nothing about the interface, the window manager does not draw application windows, and the shell does not manage windows.

```
                    ┌───────────────────────────────────────────┐
                    │ limen — compositor                        │
                    │ protocols and input (smithay), DRM,       │
                    │ wgpu renderer, materials, window motion   │
                    └──┬──────────────┬──────────────┬──────────┘
   limen_window_       │              │ layer-shell, │ own capture
   management          │              │ limen_       │ protocol
                       │              │ materials    │
              ┌────────┴───────┐ ┌────┴─────────┐ ┌──┴───────────┐
              │ metator — WM   │ │ victi-shell  │ │ victi-portal │
              │ layouts,       │ │ bar,         │ │ screen to    │
              │ frames,        │ │ notifications│ │ PipeWire,    │
              │ overview       │ │ lock         │ │ theme        │
              │ (scaena scenes)│ │ (scaena      │ └──────────────┘
              └────────────────┘ │  scenes)     │
                                 └──────────────┘
   Wayland apps ── xdg-shell ──► limen
   X11 apps ── xwayland-satellite ──► limen (as ordinary windows)
```

| Part | Repository | Binary | What it does | License |
|---|---|---|---|---|
| Compositor | `limen` | `limen` | shows surfaces, moves them to their targets, applies effects, hands out frames | GPL-3.0-only |
| Protocols | `limen-protocols` | — | XML of the `limen_*` protocols and Rust bindings | MIT |
| Window manager | `metator` | `metator` | window policy, layouts, workspaces, key bindings; draws frames, the overview and the switcher | GPL-3.0-only |
| Scene runtime | `scaena` | `scaena` | runs interface scenes; a fork of pleamar | BSD-3-Clause |
| Shell | `victi-shell` | `victi-shell` | scenes for the bar, launcher, notifications, lock and the WM's interface | GPL-3.0 |
| Portal | `victi-portal` | `victi-portal` | screen sharing through PipeWire, the source picker, theme information | GPL-3.0 |
| Settings | `victi-config` | — | the shared settings schema; directory `~/.config/victi/` | GPL-3.0 |
| Session | `victi-session` | `victi-session` | session start, build, install, the record of which revisions work together | GPL-3.0 |

GitHub organization: `VictiDE`.

## 3. The compositor, `limen`

### 3.1. Base

- An own compositor in Rust from day one. River is a model for the architecture and the protocols; its code is not used.
- smithay provides the Wayland protocols, input (libinput), the session (libseat) and DRM/KMS. smithay's renderer is not used.
- The compositor knows nothing about how the interface looks: it holds no scenes, no scene language and no Luau.

Why an own compositor and not a fork: the goal is one language across the DE and full control of the renderer. A River fork would mean Zig, changing the wlroots renderer to get blur, and a private fork for ever.

### 3.2. Renderer

- An own renderer on wgpu (Vulkan).
- The frame is blended in linear light in a floating-point format. The renderer knows the colour space of each surface and of each monitor.
- The first version outputs SDR. The colour-management protocol and HDR output come later, without reworking the base.

What the renderer has to do itself, because nothing ready exists:

- import client buffers (dmabuf with several planes and modifiers, shared memory);
- track which areas changed;
- hand frames to DRM, sync with the display, VRR;
- direct scanout for fullscreen windows;
- screen capture;
- recovery after a GPU reset.

Why an own renderer: it gives one graphics stack with the scene runtime, a natural path to HDR, and freedom to build effects as passes of the pipeline. The price is months of work and stabilization on things the smithay renderer already has debugged. The decision was made knowingly, in favour of quality.

### 3.3. Three outputs

- **DRM**: a real session on hardware.
- **Nested window**: running inside another compositor, for development.
- **Headless**: painting into memory, for automated tests (section 9).

### 3.4. Window motion

The compositor moves windows to their targets itself. The WM sets a target (geometry, scale, opacity) and the motion parameters; the compositor interpolates on every frame, knows the current velocity, and carries on without a jerk when the target changes mid-way.

Dragging and gestures use a direct mode: the WM receives a stream of events and sets the position itself. On release, control goes back to the compositor together with the velocity gained.

Why: animation must not depend on how busy the WM is, and at 240 Hz a frame lasts about 4 ms, which a per-frame exchange between processes does not reliably fit into.

### 3.5. Glass and materials

The compositor draws the glass. A surface declares regions and a material for each: the shape with its rounding, blur strength, refraction, frost, tint. The compositor draws the effect under the surface in the same frame.

- Own protocol: `limen_materials_v1`.
- Any surface can have a material: a bar, a window frame, an application window (assigned by the WM).
- The standard `ext-background-effect` is supported for third-party programs.
- A high-contrast mode, in which materials turn opaque, is part of the protocol from the start.

Why not in the shell: only the compositor has what is behind a surface in the current frame. Screen capture on the client side is a frame late, costs more, and breaks when the surface's position is not known exactly (section 12).

### 3.6. What else is in the core

- `xdg-shell`, `layer-shell`, fractional scale, input methods, tablets.
- `ext-session-lock` with all its edge cases (section 7).
- Screen capture that hands frames out without copying them through memory.

### 3.7. What is not in the core

- X11. X11 programs run through `xwayland-satellite`: the compositor sees them as ordinary Wayland windows. Built-in XWayland can be added later without changing the rest of the architecture.
- PAM, PipeWire and D-Bus. They live in separate processes.

## 4. The window-manager protocol

`limen_window_management_v1` is a Wayland extension. It starts from `river-window-management-v1` (MIT license), but it is an own protocol and promises no compatibility with River.

The WM is an ordinary Wayland client with special rights. Changes apply atomically with a frame: changing the geometry of ten windows is one transaction.

What River's protocol lacks and has to be added:

- targets for a window (geometry, scale, opacity) and the parameters of the motion towards them;
- the direct positioning mode for dragging and gestures;
- decoration surfaces attached to a window and moving with it;
- resizing a window and its frame in sync (they are different surfaces of different processes);
- clipping a window to a rounded shape;
- placing the shell's layer surfaces and reporting where they are.

One client has access to the protocol. The WM can be restarted or replaced on the fly, and the windows stay.

## 5. The window manager, `metator`

### 5.1. Structure

A separate process in Rust, written from scratch for the own protocol. orilla is a model for the structure (the layout trait, composable wrappers, the event loop); its code is GPL-3.0 and may be taken, but it is not the base.

### 5.2. Behaviour

- **Tiling and stacking.** One switch for the whole system. A single window can be raised above the tiled layout as floating; dialogs and windows matched by rules do that by themselves.
- **Two states per window.** Each window has a place in the tiled layout and a free geometry. When the mode switches, windows animate from one to the other, and the free geometry is remembered.
- **Layouts are replaceable modules.** The first and main one is scrolling columns on an endless strip, as in niri. Others are added when needed.
- **Workspaces.** Each monitor has its own, created as needed: there is always an empty one at the end, and spare ones go away. When a monitor is unplugged, its workspaces move to the remaining one and come back when it returns. There are no tags; "show on all workspaces" is a window flag.

### 5.3. What the WM draws

Frames, title bars, the window switcher and the workspace overview are drawn by the WM process with `scaena` scenes. They are surfaces that the compositor places as the WM says.

The overview does not use window snapshots: the WM sets the scale and position of the real windows through the protocol, and draws the backdrop and the labels on a surface of its own. Entering the overview is an ordinary animation of targets.

## 6. The runtime, `scaena`, and the shell

### 6.1. Runtime

`scaena` is a fork of pleamar 0.7.31 (BSD-3-Clause; the copyright notice is kept).

- The scene language is frozen in the fork. Upstream changes are taken selectively.
- Renamed on the outside only: repository, binary, crate, directories, sockets. Internal names stay, so the author's fixes carry over without manual work.
- VictiDE scenes get their own file extension (`.scn` by default); `.plm` is still read.

What has to be added in the fork:

- lists with record identity and without the 1024 limit;
- deferred loading of parts of a scene;
- surfaces that grow with their content;
- nested popups, and popups from ordinary windows;
- glass by asking the compositor for a material; the lens stays as the fallback for other compositors;
- roles and labels for elements in the scene language;
- recovery after a GPU reset;
- multi-line input, input methods.

### 6.2. Shell

The bar, launcher, notifications and lock are separate processes on `scaena`, ordinary `layer-shell` clients. A shell crash does not touch the windows.

### 6.3. Own programs

The first version has no programs of its own: it is configured by editing files. Later, programs (settings, dialogs) are written on `scaena`; no second toolkit is brought in, so the look stays whole.

## 7. Session and system services

- **Lock.** A separate program on `scaena` using `ext-session-lock`; PAM checks the password. The compositor gives the guarantee: while locked it shows nothing and takes input for nothing but the lock surfaces, and if the lock program dies, the session stays locked.
- **Login.** First a session file for an existing display manager. An own login screen on `greetd` comes later.
- **Portals.** `victi-portal` is a separate process: it receives frames from the compositor, passes them to PipeWire, shows the source picker as a `scaena` scene, and tells programs the theme and accent colour. File choosing is served by `xdg-desktop-portal-gtk` for now.
- **X11.** `xwayland-satellite`.

## 8. Settings

- TOML files in `~/.config/victi/` with a shared schema from `victi-config`.
- The compositor, the WM and the shell each watch their own part and apply changes live.
- The future settings program writes the same files.
- Shared things (theme, font, accent colour) are kept in one place.
- Luau scripts for custom layouts and rules are an extension point that is planned for but not built in the first version.
- The schema has versions and migrations.

## 9. Verification

- **Headless, from the first milestone.** A test starts `limen` headless, `metator` and a stub client, runs a scenario, and compares the geometry (through the protocol) and the picture (against a reference, with a tolerance). It runs through software Vulkan on any machine, and in parallel.
- **Scenario tests double as an executable description of the protocols.**
- **The lock is covered separately:** the lock program dying, a monitor unplugged while locked, sleep and wake.
- **On hardware**, what cannot be checked without it: direct scanout, 240 Hz and VRR, sleep, monitor hot-plug, games.

Hardware: the first version must work on NVIDIA and on the open Mesa drivers. For now, hardware checks run on one test machine only (RTX 4060, proprietary driver, Arch); until a second machine exists, Mesa is covered by software Vulkan in the tests.

## 10. Accessibility

From the first version:

- everything is reachable from the keyboard, and focus is visible;
- a reduced-motion mode;
- a high-contrast mode (materials are opaque);
- the font size is a setting.

Optional roles and labels for elements go into the scene language. The bridge to screen readers (AT-SPI) comes later; until then VictiDE is not usable for those users, and the project description says so.

## 11. How the work is organized

### 11.1. Repositories

Each part has its own repository in the `VictiDE` organization (table in section 2).

- Repositories depend on each other by relative path. On a development machine they sit side by side, so a protocol change is checked in every part at once.
- `victi-session` holds the other repositories as submodules at specific revisions, laid out with the same relative paths. It is the only record of which revisions work together.

### 11.2. Order

The first milestone is a thin slice through every part, in a real session on the test machine:

- `limen` starts from a TTY on NVIDIA through DRM;
- one terminal window opens;
- `metator` puts it in a column and draws its frame;
- one glass bar with a clock sits at the top, its glass drawn by the compositor through `limen_materials_v1`;
- the same scenario passes headless as an automated test.

Each part in the slice is minimal, but every boundary between them already works. After the slice, the parts grow independently. Both protocols will most likely be reworked at least once, and that is expected.

## 12. What the trials showed

Trials on 2026-11-28 and 2026-11-29 on the test machine (RTX 4060, driver 620.73.04, niri 26.04 with patches).

- pleamar 0.7.31 builds from source in 2 minutes and runs under niri through Vulkan; first frame after 140–170 ms, about 180 MB per scene, about 0% CPU at rest.
- Compositor blur through `ext-background-effect` works under niri.
- pleamar's lens paints garbage under niri when a bar reserves space on the screen: the client works out its own position from the edge of the screen, while the compositor places the layer in the area that is left. Placed against the edge of the screen, the lens works (0% of pixels mismatched, against 6–33%). Hence the requirement that the compositor reports where layers are.
- River 0.5.2 has neither `ext-background-effect` nor any other blur; the shell's layers are placed by the WM through `river_layer_shell_v1`.
- River is 15,450 lines of Zig on top of wlroots 0.20.3; orilla is about 4,100 lines of Rust.

Not tested: a real wgpu session with DRM on NVIDIA, `pleamar-wm` live, and whether windows can be moved smoothly through River's protocol.

## 13. Risks

- **Time.** An own compositor, an own renderer, two own protocols and a runtime fork at once is the longest of the paths considered. Estimate until a version fit for daily use: from 8 months to over a year.
- **Direct wgpu output on NVIDIA.** The main unknown. wgpu's ordinary swapchain is meant for a window, not for DRM; an own path is needed. The first milestone tests it.
- **Hardware coverage.** One test machine; bugs tied to other drivers will come from users.
- **The runtime fork.** The more `scaena` changes, the harder it is to carry over changes from pleamar's author.
- **The lock.** In pleamar its author tested it only in a nested Hyprland; it needs tests of its own before anyone works on the system.
- **Two sources of glass.** Materials in the compositor and the lens in the runtime are two implementations; they have to look the same.

## 14. Not decided

- The scene file extension (`.scn` is the default taken).
- The name `limen` is taken on crates.io; a published crate will get another name. File conflicts in packages for `limen`, `metator` and `scaena` were not checked.
- A second test machine with AMD or Intel.
- The contents of `limen.toml` and `shell.toml` (`victi.toml` and `metator.toml` are defined in `victi-config`).
- Which display manager is used until the own `greetd` screen exists.

---

## Status (2026-11-29)

*Added after the code existed; the sections above are the decisions as they were taken and are not changed. Each line was checked against the parts' code and documentation at the revisions of the working set (limen e394cd4, limen-protocols e073160, metator ded7276, scaena 5401f85, victi-shell 2e0525c, victi-portal b51ab77, victi-config ba279bc), with the file it rests on.*

**2. Parts.** All eight repositories exist with the licenses of the table (limen-protocols MIT, scaena BSD-3-Clause with its notice kept, the rest GPL-3.0). Deviation: there are more binaries than the table lists: `victi-lock` (victi-shell `lock/`), the `victi-config` command (`src/bin/victi-config.rs`) and limen's test client `stub-client`. The diagram's "own capture protocol" was not written (3.6).

**3.1 Base.** As designed: smithay for the protocols, libinput, libseat and DRM/KMS, its renderer unused (limen `docs/architecture.md`).

**3.2 Renderer.** Implemented: an own wgpu renderer, blending in linear light in `Rgba16Float`, SDR output in 8-bit sRGB; dmabuf import with modifiers (and planes that share one dmabuf), shm; captures without copies. Deviations: the colour space of each surface is not tracked (client pixels are taken as sRGB, limen `docs/architecture.md`); damage is tracked all or nothing per output; VRR is switched on (`VRR_ENABLED`) but the frame clock does not schedule for it (`docs/drm.md`). Not started: HDR and the colour-management protocol (`render::Transfer` has sRGB only), YUV and multi-dmabuf planes, direct scan-out (`docs/drm.md`: "not used"), recovery after a GPU reset (only logged, `src/render/device.rs`).

**3.3 Outputs.** Implemented: headless, nested and DRM; several outputs in one logical space on each (`--outputs` headless, `--nested-outputs N` nested, every connected monitor on DRM). The first run on a real display worked on 2026-11-29 (limen e394cd4, `--drm-format xrgb8888`, tty3 of the test machine, RTX 4060 with the open kernel module 620.73.04, a 1920x1080@60 monitor on HDMI-A-1, 30 s: modeset accepted at the first try, Vulkan scan-out images with in-fences, no flip warnings, pointer events reaching a client, a correct picture and a smooth cursor by eye, a clean return to niri). Not run yet: the 10-bit default path, the whole session on DRM, several real monitors (tested on made-up tables only), a VT switch away and back while running; libinput devices came up about 5 s after the start.

**3.4 Window motion.** As designed: limen moves nodes to their targets with springs that keep their velocity when a target changes; direct mode for drags hands the release velocity back to the spring (limen `docs/architecture.md`, limen-protocols `docs/window-management.md`).

**3.5 Glass.** Implemented: `limen_materials_v1` on any surface (windows, subsurfaces, popups, decorations, shell and layer surfaces), `ext-background-effect-v1`, high contrast as opaque fills told to clients. Deviation: the window manager cannot give an application window a material itself; it puts a decoration below the window instead (limen-protocols `docs/architecture.md`, Open).

**3.6 Core.** Implemented: xdg-shell, layer-shell, fractional scale, input methods (fcitx5), `ext-session-lock` with take-over, idle notification, zero-copy capture. Deviation: capture uses the standard `ext-image-copy-capture-v1`, `ext-image-capture-source-v1` and `wlr-screencopy` instead of an own protocol, because limen implements them anyway and other tools (grim, wf-recorder) already speak them (victi-portal `docs/architecture.md`); `limen_capture_v1` does not exist. Not started: the tablet protocol (absolute devices such as tablets in mouse mode drive the pointer).

**3.7 Not in the core.** As designed: X11 through `xwayland-satellite`, which limen starts with `--xwayland`; PAM, PipeWire and D-Bus are in other processes.

**4. The window-manager protocol.** Implemented: targets and motion, direct positioning, decoration surfaces, synced resize of a window and its frame (`sync_next_commit`), rounded clips, layer placement reported to the window manager, shell surfaces, popups, views (live miniatures for the switcher), window tags that a restarted window manager reads back; one atomic update per frame; a restart keeps the windows. Deviations: one update sequence instead of River's two (reason in `docs/window-management.md`); the window manager's socket serves one process at a time, by the peer's credentials, so nothing but metator may connect to it (limen `docs/architecture.md`; the launcher only checks that it exists). Not started: direct mode for scale and opacity, gestures and touch in direct mode, a "motion settled" event, open and close animations (protocol "Deferred").

**5.1 Structure.** A separate Rust process with a layout trait (metator `docs/architecture.md`). Whether code of orilla was taken is not recorded.

**5.2 Behaviour.** Implemented: one tiling/stacking switch for the system, two states per window with the free geometry kept, scrolling columns, workspaces per output with one empty at the end, an unplugged monitor's workspaces moving to the others and back (by connector name and by make/model/serial). Partial: layouts are a trait, but columns is the only one. Not started: the "show on all workspaces" flag (no such setting in metator or victi-config).

**5.3 What the WM draws.** As designed: frames, title bars, the window menu, the switcher, the overview and the drop hint are scaena scenes (victi-shell's `wm/`) that metator runs in its own process (`pleamar::embed`); the overview scales the real windows (`set_scale`) and draws its backdrop and labels on surfaces of its own. The switcher's miniatures are live views of the windows (`limen_view_v1`), not snapshots.

**6.1 Runtime.** Implemented: the fork of pleamar 0.7.31, renamed on the outside only (binary `scaena`, `.scn` with `.plm` still read), glass through limen's materials, control sockets per display, an icon lookup for embedders, roles and labels (from upstream's language) and an AT-SPI bridge for standalone scenes. Not started (scaena `victi/architecture.md` lists them, no commit does them): lists with record identity beyond 1024 entries, deferred loading, surfaces that grow with their content, nested popups and popups from ordinary windows, recovery after a GPU reset, multi-line input and input methods.

**6.2 Shell.** As designed: the bar (one per output), the launcher and the notifications are scaena processes and ordinary layer-shell clients, started and restarted by victi-shell's supervisor; a shell crash leaves the windows alone (checked by the full-session scenario). Deviation: the lock is not a scaena process but its own program that embeds its scene (7).

**6.3 Own programs.** Not started: no settings program and no dialogs of VictiDE's own; the session is configured by editing files.

**7. Session and services.** Implemented: the lock `victi-lock` (PAM on a thread of its own, the scene embedded, a daemon that locks on idle, on request from a plain `victi-lock` and before sleep), with the compositor's guarantees and the launcher's take-over when a lock program dies holding the lock; a session file for display managers (`data/victi.desktop`); victi-portal with ScreenCast, Screenshot and Settings (theme, accent, contrast, motion, font, cursor), the file chooser left to xdg-desktop-portal-gtk; X11 through xwayland-satellite. Deviation: the portal's source picker is a configured choice, not yet a scaena scene (victi-portal `README.md`). Not started: the own login screen on greetd; RemoteDesktop (needs input injection in limen first).

**8. Settings.** Implemented: TOML files in `~/.config/victi/` with victi-config's schema (`victi.toml`, `metator.toml`, `limen.toml`, `shell.toml`), shared appearance in `victi.toml`, live reload in limen, metator, the shell and the portal; defaults that make a usable session; `version = 1` in every file. Deviations: limen does not read `victi.toml`'s reduced motion and high contrast (`src/config.rs`: "not read yet"; its high contrast comes from `--high-contrast`); victi-lock reads its settings at each lock instead of watching them. Not started: migration steps (the mechanism exists with no steps), Luau scripting for layouts and rules, the settings program.

**9. Verification.** Implemented: headless tests on software Vulkan in every part, picture references in limen, the end-to-end scenarios here (the slice, the full session, the lock take-over, two outputs), all also run on the RTX 4060; the lock dying, an output unplugged while locked, and sleep against a fake logind are tested. Not done: hardware checks of scan-out, 240 Hz, VRR, sleep, hot-plug and games on DRM.

**10. Accessibility.** Implemented: keyboard reach of the shell (launcher, bar, notification centre) with visible focus, reduced motion, high contrast and the font size in `victi.toml`, followed by the shell, metator and the lock; roles and labels in the scenes; AT-SPI for standalone scenes (the bar, the launcher, the notifications). Not started: AT-SPI for embedded scenes (metator's frames, switcher and overview, and the lock), keyboard focus traversal inside the runtime (scaena `victi/focus.md`: a design), per-monitor settings and a settings UI for them. The project description does not yet say that VictiDE is unusable with a screen reader.

**11.1 Repositories.** As designed: every part has its repository; they depend on each other by relative path (`../limen-protocols`, `../../scaena`), and victi-session records the working set as submodules in `repos/` with relative URLs and the same layout.

**11.2 First milestone.** The slice passes headless and nested (`tests/scenarios/tests/slice.rs`, `try.sh`); limen alone ran on DRM on the test machine (3.3). Left: the slice itself (metator, the bar) on DRM.

**14. Not decided.** Decided since: `.scn` is the scene extension; `limen.toml` and `shell.toml` are defined in victi-config. Still open: the display manager until the own greeter exists, a second test machine (only the test machine), the crate name for `limen` and package file conflicts.
