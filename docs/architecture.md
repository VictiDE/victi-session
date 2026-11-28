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

- Dependencies between repositories are by git with an exact revision.
- On a development machine the repositories sit side by side, and a shared override file points the dependencies at the neighbouring directories: a protocol change is checked in every part at once.
- `victi-session` holds the other repositories as submodules at specific revisions. It is the only record of which revisions work together.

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
- The format and contents of the first settings schema.
- The set of material parameters in `limen_materials_v1`.
- Which display manager is used until the own `greetd` screen exists.
