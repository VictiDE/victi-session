# Soak

The whole session for a long time under randomised use: leaks, slow degradation and rare failures. `victi-soak` starts every part of VictiDE headless (limen with X11, metator, the shell, the lock daemon, the portal, `xdg-desktop-portal` on a private bus with its own PipeWire) through the scenario harness (`tests/scenarios`, same private runtime directory, same cleanup), then walks: a seeded random sequence of realistic actions, each checked, with every process of the session sampled as it goes. At the end it writes a report.

```
just soak 120                       # 120 minutes, a random seed, lavapipe
seed=7 gpu=1 just soak 120          # seed 7 on the GPU
just soak 2 --steps 50              # a smoke run
```

or directly, with the environment `just scenario` sets (`VICTI_SESSION`, `VICTI_LIMEN`, `VICTI_STUB_CLIENT`, `VICTI_METATOR`, `VICTI_SHELL`, `VICTI_SCAENA`, `VICTI_SCENES`, `VICTI_LOCK` = victi-lock built with `test-auth`, `VICTI_PORTAL`, `VICTI_PORTAL_DATA`) and `VICTI_CONFIG` (victi-config, which checks every generated settings file before it is written):

```
victi-soak run --minutes 120 --seed 7 [--gpu] [--out DIR] [--steps N] [--outputs SPECS]
               [--sample-every SECONDS] [--warmup MINUTES] [--no-gdb] [--stall-dump SECONDS]
victi-soak loop CLASS COUNT --seed 7 [--minutes M] ...    # one class only, COUNT times
victi-soak report DIR [--warmup MINUTES]                   # the report again
victi-soak classes                                          # the classes and their weights
```

Rendering is lavapipe unless `--gpu` (or `VICTI_SCENARIO_GPU=hardware`). The soak never touches the caller's display, bus, PipeWire or systemd; the lock daemon gets `--no-lock-before-sleep` (no sleep inhibitor on the machine's logind) and only the test password (`victi`) is ever typed. The portal gets a `portal.toml` that asks nobody (`unattended`, `access = "grant"`, `source = "output,window"`), so screen casts and screenshots through the frontend need no dialog. Run it under `nice`; `just soak` does.

## The walk

Every step draws two numbers from the walk's generator (xoshiro256** seeded with `--seed`): which class, and the step's own seed, from which the class draws its parameters. The order of classes and their parameters follow from the seed alone, whatever the session answered, so a seed and a step number name the same action on every machine (`--steps N` stops right after step N, for a look at the state it left; what the session does in between can still differ with timing). In a loop the class is fixed and only the parameters come from the seed.

| class | weight | what |
|---|---|---|
| `window-open` | 120 | a stub window (`stub-client`): shm, or dmabuf in a random format on the GPU; stripes or the showcase pattern; translucent with glass; a subsurface (offset); a popup; waited for until shown (`first-frame` latency) |
| `window-close` | 90 | Super+Q or `close-window` on the focused window, its frame's close button, or a stub killed (TERM or KILL); the window must go and a stub must exit |
| `window-fast` | 30 | stubs killed 0 to 300 ms after they started, before or right after they map |
| `window-real` | 40 | (`VICTI_SOAK_REAL=zenity` and the like keeps to one program, for a loop) foot printing thousands of lines, zenity (info, question, warning, entry, pulsing progress, calendar), Qt Designer (its main window and the transient "New Form" dialog), glxgears and xterm through X11, vkcube; each for 5 to 60 s, at most four at once and two drawing continuously |
| `window-burst` | 3 | 50 windows at once, all waited for, all closed |
| `focus-keys` | 90 | Super+arrows, Super+Shift+arrows, consume, expel, grow, shrink; swaps, column widths, tabbed columns, masters, rotation through `metator msg`; sometimes the key latency probe (below) |
| `pointer` | 50 | title bars dragged, frame corners dragged, Super+drag (move) and Super+right drag (resize), clicks and scrolls into windows, the wheel over the bar's workspaces, relative motion |
| `layout` | 40 | tiling and stacking (Super+Space, `toggle-mode`), `set-layout` (columns, master-stack, monocle, grid, spiral, dwindle), next and previous layout |
| `mode-burst` | 4 | 50 mode toggles without waiting; the mode must end where it started (a loop keeps ten windows) |
| `workspace` | 60 | Super+1..5, `focus-workspace`, Super+Page_Up/Down, windows and columns moved up and down, between outputs, the previous workspace |
| `window-state` | 50 | fullscreen, maximize (the flag must flip, and back), float, the minimize button, snaps, always on top, all workspaces, the scratchpad |
| `overview` | 40 | Super+Tab or `toggle-overview`; both surfaces must show; arrows; left by Escape, Enter, a click on a window or the key again; must go within 10 s |
| `switcher` | 40 | Alt held, Tab and Shift+Tab, Escape while held, Alt released; must go |
| `launcher` | 35 | Super+D or `victi-shell msg launcher`; typed into; Enter on "Stub Window" (a window must come) or Escape or `close`; its surface must go within 5 s |
| `notify` | 50 | `notify-send` with icons (names and files), an image hint, long marked-up text, low and critical urgency, timeouts, two actions (waiting `notify-send`, ended later), replaced (`-r`) and closed by id over the bus; do not disturb; cleared (the surface must go within 10 s) |
| `notify-burst` | 3 | 100 to 500 `Notify` calls over the bus (500 in a loop), then cleared |
| `bar-popups` | 25 | the clock's calendar, a tray item's menu (`victi-shell/tests/e2e/sni_item.py`), the notification centre (Super+N), the bar from the keyboard (Super+B) |
| `lock` | 15 | Super+L (the daemon locks), sometimes a wrong password, the test password; a quarter of the time the daemon is killed while locked and the take-over must come, draw and unlock, and the daemon must come back |
| `screenshot` | 15 | `Screenshot` through xdg-desktop-portal (`portal_call.py`: the frontend asks victi-portal's Access, which `portal.toml` grants, then its Screenshot; the file must be there; it is removed) and limen's `screenshot` and `screenshot-layout`; the layout picture is checked against limen's state: every shown bar and notification card is neither black nor one flat colour (else the picture and the state are kept in `violations/`) |
| `screencast` | 10 | a `ScreenCast` session through xdg-desktop-portal as an application makes one (`portal_call.py`: CreateSession, SelectSources for a monitor, a window or both with a hidden, embedded or metadata cursor, Start, OpenPipeWireRemote), its node read by `gst-launch-1.0 pipewiresrc fd=N` on the restricted connection for 1.5 to 6 s, `Session.Close`; limen must have had a capture session and must have none left |
| `clipboard` | 20 | `wl-copy --foreground` of 16 B to 8 MB, clipboard or primary, and `wl-paste`: the bytes must be the same |
| `output` | 15 | outputs added (800x600 to 1920x1080, scale 1, 1.1, 1.25, 1.5, 1.75 or 2, rotated, flipped; up to three), removed (HEADLESS-1 too), resized, rescaled, rotated; limen, metator and the bars must agree within 30 s and no window may be lost |
| `config` | 20 | `victi.toml`, `metator.toml`, `shell.toml`, `limen.toml` rewritten with random valid settings (scheme, accent, font, size, motion, contrast; mode, gaps, widths, focus follows mouse, frames; bar position, height, modules, clock, notifications; key repeat, cursor, springs), or removed; checked by `victi-config check` first; no part may restart |
| `kill-part` | 10 | SIGKILL or SIGTERM to metator (windows, focus and mode must be where they were, frames back), the supervisor (a new bar on every output), a scene host (`scaena:victi-host` with the bars, notifications, launcher and OSD, or `scaena:victi-host-private`: started again, a bar on every output again), the portal (its bus name back). Never limen; never a part younger than 12 s, which the launcher would count as a quick failure (a walk skips the step, a loop waits until the part is 12 s old) |
| `idle` | 15 | nothing for 15 to 60 s: limen's frames, and CPU time and context switches (wake-ups) of every process; frames while nothing animates are a failure above 6 a minute and above what the clock draws (ten frames for each minute the period may cross), and so is limen's `motion.moving` still true at the end |
| `open-close`, `output-cycle`, `metator-restart` | 0 | for loops: one window opened and closed, an output added and removed, metator restarted (waiting out the 12 s) |
| `output-lock` | 0 | an output change, then a lock and unlock: every output must have a lock surface |
| `x11-grow` | 0 | an X11 window (glxgears, xterm) through layouts, maximize, fullscreen, the mode; it must not grow past four times the largest output (run it with `--outputs` of mixed scales) |
| `settle` | 0 | a stub maximized, fullscreen, in monocle or a column; limen must settle within 15 s (run it with `--outputs` at a fractional scale) |
| `notify-output` | 0 | an output added and focused, a notification there, the output removed, a notification again: both cards must show |
| `shell-notify` | 0 | the supervisor killed and back, then a notification: its card must show |
| `close-button` | 0 | a stub closed by its frame's close button, pressed 0, 16, 60 or 200 ms after the pointer came; the latency names say which closed |
| `osd-pace` | 0 | the OSD shown (`victi-shell msg osd caps on\|off`): when it shows and goes, frames limen presented on its output while it faded in and out (`osd-in-fps`, `osd-out-fps`: frames per second, not ms, in the latency table) and its scene host's CPU (`osd-host-cpu`, ms) |
| `close-transform` | 0 | a stub in stacking mode, then its output (HEADLESS-1) given another transform and scale (`output-set`), then its close button clicked: it must close |
| `resize-wide` | 0 | a floating window (stacking mode) made wider than its output by a Super+right drag, and a little shorter: limen must settle within 10 s, nothing may stay moving (run it with `--outputs` at a fractional scale, rotated) |
| `bar-mixed` | 0 | a click on HEADLESS-1's bar (the clock: the calendar must open; the tray item, right click: its menu; the bell: the centre) at once after one to three things that keep the session busy and are not waited for (a window opening or closed, notifications, an output added or removed to the right, a workspace switched); closed again. A miss says the click's time (UTC), to find its traces in `session.log` (below) |
| `dock` | 30 | the dock (`victi-dock-OUTPUT`): brought up at the bottom edge and let go (it must go once the pointer has left, when a window covers it); an item pressed at the place it is drawn (the pointer is put on it and its place read again, magnification moves it): its window must get the focus, or the launcher's button must open the launcher on that output; the right-click menu: Escape, the Options submenu (a popup in a popup on a layer surface), a window row, Show All Windows, Minimize All Windows, and Quit of one of the soak's own dock programs (`soakdock-a`..`d`, stubs with desktop entries written into the run's `xdg-data/`; the first two are kept): its windows must close and its process end, and nothing else of the session or of the soak's clients may die (`QUIT OF … ENDED OTHER PROCESSES`); a hover sweep (no magnification left after the pointer goes); a kept program carried past its neighbour (`[dock] pinned` must change); the overview over it (it must go); an output added or removed with programs running: how long a dock shows a running program as not running (`dock-stale-feed`, the supervisor's feed `dock.wm`; `dock-stale-label`, HEADLESS-1's dock held up), and the whole shell on every output |
| `fullscreen` | 25 | fullscreen on a tiled or floating window, then focus keys, a three-finger swipe, Alt+Tab, a new window, Super+2 and back, `focus-window ID`: the focused window must show (for a plain stub, its colour at its middle in a layout screenshot, unless something other than a full-screen window is over it: I-F6), and a window picked by id must get the focus and show (I-F7) |
| `launcher-burst` | 5 | ten Down presses at once in the launcher (scaena takes one press a round): the time until the last took effect (`launcher-burst-10`, `get sel` against `rows`); a held Down while the launcher closes under it: no repeat stays stuck |
| `lock-keys` | 5 | Caps Lock or Num Lock: metator's `keyboard.caps_lock`/`num_lock` and the bars' `kbd.caps` follow, and back |
| `quick-window` | 15 | a window opened next to the focused column and closed at once: the column it came from has the focus again, at the same place |
| `power` | 0 | (with `VICTI_SOAK_MONITORS_OFF=6`) nothing until the lock daemon powers the monitors off (`power` in limen's state); then frames must stop; an input wakes them (motion, click, wheel, a key: the key reaches the focused window once); sometimes locked first (after the wake only lock frames: `record-frames`), a gamma ramp held through it, a mode change while dark, or a ScreenSaver inhibit held through victi-portal (`portal_call.py inhibit`: the monitors must stay on) |
| `gamma` | 0 | `stub-client --gamma R,G,B`: the ramp in limen's `gamma`, kept through `power off`/`on` and an `output-set`; a plain screenshot of a still picture untinted, `screenshot-displayed` tinted; gone with its client (limen needs `LIMEN_TEST_HOOKS=1` for ramps on headless outputs: the soak sets it) |
| `key-repeat` | 0 | with ten columns and limen.toml's repeat at 300 ms and 5/s: Super+Right held 0.7 to 1.8 s must repeat about as often and stop on release; held while the session is locked (by `victi-shell msg session lock`): no more moves after the lock; held while `focus-column-first` comes by the socket: the repeat goes on from the first column (a focus change by other means does not stop a repeat, metator's bindings docs) and stops on release |
| `cast-pace` | 0 | a ScreenCast of an output with an animating window (vkcube on a GPU, glxgears otherwise): buffers GStreamer received (`portal_call.py … PACE`) against limen's frames on that output over the same seconds; under 90 % is a failure |
| `offer-probe` | 0 | a copy (sometimes), then the launcher opened by Super+D and closed: limen's count of `wl_data_offer` objects as a latency (`wl_data_offer-objects`), for the scene host's offers |
| `night-light` | 8 | the night light (`victi-shell msg night-light on\|off\|toggle`) just before or after something not waited for: an output plugged in, removed, given another size, scale or turn, or powered off, or an edit of `[night_light]` in shell.toml; within 15 s the supervisor's `status` and limen's `gamma` agree (on: a ramp on every output; off: none held), the order did what it says (unless an edit came with it), the supervisor's `night-light` thread does not wake while it holds (`night-light-wakes-3s`), and now and then the first output's frame and what it shows (`screenshot-displayed`): tinted while on, the same while off |
| `scale-tiling` | 10 | tiles on whole physical pixels (metator's I-G14, protocol revision 6): the focused output given 1.1, 1.25, 1.5 or 1.75 (a loop always starts there), two to six plain stubs tiled, a layout and column or window sizes changed; once settled, every edge of a tiled window's box (metator's `rect`, frame included) that is not an edge of its output or usable area lies on the output's grid: `(x − output.x) × scale120 / 120` whole, the scale as limen keeps it. Only workspaces whose tiled windows are all plain stubs (no size hints: I-G13 wins over the grid) are judged, and not on an axis where a tile is shorter than three grid steps (metator rounds it as at an integer scale); metator's and limen's states are kept on a failure |
| `dock-restart` | 4 | the dock's menu and its Options submenu (a popup in a popup on a layer surface) open, then the scene host killed, the supervisor killed, the dock's `icon_size`/`magnification` rewritten (its scene starts again from a new copy) or its output rescaled: a dock on every output within 40 s, no popup grab left holding the keyboard (`keyboard.popup`, `grab_consistent`), the dock's scene answering again, and its menu and submenu open and close again |
| `clip-output` | 6 | an output added or removed (not waited for), sometimes the launcher opened by Super+D, a `clipboard` step (copy and paste), the output change undone; then the scene host's `wl_data_offer` objects in limen (`host-data-offers`) |
| `selftest-hang` | 0 | the soak's own test: limen stopped with SIGSTOP, so the watchdog fires |

Window counts are kept between a few and 24: the weights of opening and closing shift with how many stubs run.

The walk starts with `[lock] monitors_off_after = 40` (a loop with 600, or `VICTI_SOAK_MONITORS_OFF`), so its longer idle periods power the monitors off; the next step wakes them with a motion first (`wake`, and a locked session must show its lock). The run's shell.toml keeps `[dock] pinned` and that value through the `config` class's rewrites. At most three dmabuf stubs run at once: each takes some 200 MiB of the card (it opens limen's own GPU device).

## What is checked as it goes

- After every third step (every step in a loop), limen's debug `state` against `metator msg state`, when limen is settled, unlocked and no overview or switcher is up (retried four times over two seconds before it counts): every mapped window known to metator and no window of metator's unknown to limen, no window listed twice, each on exactly one workspace (or the scratchpad), one shown workspace per output, the empty one at the end and no other empty one left behind, `occupied` true exactly when a workspace has windows, metator's focus the focus limen was told, limen's keyboard on that window, shown or hidden the same on both sides, the same outputs; and every stub that has run 20 s has its window. Both states are kept in `violations/` when this fails.
- limen's own oracles: `keyboard.grab_consistent` (a popup grab that holds the keyboard has a live popup) must be true whenever the state is compared (its state is kept in `violations/` when not); `motion.moving` must be false after an idle period.
- Each action's own expectations (above), with time limits: a failed one is a *violation*; the step is logged, keys and buttons are let go, Escape, an unlock if needed, and the walk goes on.
- Restarts nobody asked for: metator, the supervisor or the portal started again more often than the soak killed them is a violation (`metator exited by itself and was started again`, with the launcher's line).
- metator's `settling`: no window at the limit when the states are compared.
- scaena's frame counters (`scaena --say NAME frames`) of every scene the shell shows, every third full sample: `stale` must stay 0 (`scene_frames` in the samples).
- After a supervisor kill (`kill-part`, `shell-notify`): the whole shell, a bar, a wallpaper and a dock on every output and `org.freedesktop.Notifications` on the bus, within 40 s.
- metator restarts: each window's output, workspace and states (floating, maximized, full screen, minimized), the focus, the mode, and each output's shown workspace and its layout.
- The launcher opened by Super+D is on the pointer's output; a click into a window is never in the bottom 140 px of an output (the dock's); a window closed under a still pointer: the stub now under it must have had the pointer enter last.
- The watchdog: limen's debug socket not answering for 30 s, `metator msg` not answering for 40 s (a metator being started again is waited for), `victi-shell msg` not answering, `notify-send`, `Screenshot`, `wl-paste` hanging, or eight failed steps in a row end the run. First `hang.txt` (the reason, the end of the log) and `threads.txt` (each thread's state, wait channel and system call from `/proc`), then stacks: the host's Yama `ptrace_scope` of 1 lets only an ancestor attach, so the soak forks, the child goes on to stop the session and write the report, and the soak itself (the session's ancestor) becomes `gdb`, which attaches to every process in turn (`stacks.txt`). victi-lock is not dumpable and has no stacks. `--no-gdb` leaves this out. `--stall-dump SECONDS` also counts the window manager staying inside one update (limen's `wm.in_update`) for that long as a hang, so its stacks are taken before limen's own 10 s limit disconnects it.

## Traces of a click

The soak runs the shell with `VICTI_SHELL_LOG=debug` and limen with `RUST_LOG=info,limen::protocol::popup=debug` (`VICTI_SCENARIO_LOG`), unless the caller sets either: for a click on the bar that does nothing, `session.log` then has, each with its time of day (UTC): scaena's word on the press (`pointer · Press … on surface …` and `zones  · under the pointer: […]`, `PLEAMAR_DEBUG_ZONES`, which the shell gives its hosts at debug), the bar's popups opening and closing as facts (`victi-shell: … debug · bar HEADLESS-1: fact cal_open true`, `menu_open`, `tip_open`), its requests (`asks "N notifications centre"`) and what became of them (`the centre's toggle queued …`, `victi-notifications: said to it: …`, `notifications: fact centre_open true`), and limen's refusal of a popup's grab (`popup grab without a press of its client: dismissed`, …). The soak also sets `PLEAMAR_DEBUG_ZONES=1` for the whole session, so metator's own scenes (frames, the window menu) say the same of each press. A close button is clicked only where a click can reach it: on an output, not under a notification card, the launcher or another window (an earlier soak's missed close buttons were all such clicks); otherwise the step is skipped with the reason. The switcher's step counts the windows its list has: not the scratchpad's hidden ones, not ones limen has already closed; a switcher that does not come also keeps metator's state (`step-N-metator.json`). Scene host names are `ROLE.PID.N` (a new name for each start); the process tables name them by their role (`scaena:victi-host`).

## What is sampled

After every step, cheaply: resident memory, open files and threads of every part (`q` in `steps.jsonl`). Every 10 s (`--sample-every`), every 25 steps and in a loop some 200 times over the loop (`samples.jsonl`): for every process of the session (found by the pids the launcher logs and by the runtime directory in their environment) RSS, PSS, anonymous PSS and swap (`smaps_rollup`), threads, open files, files open under `/tmp` and deleted ones, CPU time, voluntary and involuntary context switches, GPU memory (`nvidia-smi`, every 30 s, GPU runs); open dmabufs, DRM syncobjs and memfds per process; limen's windows, layer surfaces (mapped and not), shell surfaces, views, outputs, frames, capture sessions, lock take-overs, `motion` and `keyboard` (grabbed, popup, grab_consistent); Wayland objects per client (limen's `clients`: in all and the interfaces with the most, summed per process and named by the part); zombies whose parent is a process of the session; files, sockets and bytes in the runtime directory; the size of the output directory and of the log; the launcher's start count per part; the load average; limen's `power` and `gamma`; limen's own word on its memory (`limen_memory`: `state`'s `memory`, the bytes Rust holds apart from the Vulkan driver's and malloc's counts; `limen_gpu`: its GPU objects and bytes) and, every third full sample, every scene host's (`host_memory`: `scaena --say HOST memory`, the host's name from its `--answer-as`: malloc's counts, stages alive, each device's objects and bytes); limen's and metator's memory by kind of mapping (`limen_smaps`, `metator_smaps`: heap, anonymous, GPU device, dmabuf, memfds, files; PSS and swap). The log is read as it grows: every new kind of panic, protocol error, error and warning (numbers, ids and paths folded) with its first step, and the most frequent other lines.

## The output

`tests/soak/target/soak/run-SEED/` (or `loop-CLASS-COUNT-SEED/`, or `--out`):

| file | what |
|---|---|
| `report.md` | the report, below |
| `summary.json` | the report's numbers |
| `steps.jsonl` | one line per step: class, step seed, outcome (`ok`, `skip`, `violation`, `hang`, `crash`), message, what it did, latencies, new log kinds, the cheap sample |
| `samples.jsonl` | the full samples |
| `events.jsonl` | violations with what the step did, idle measurements, clients that wrote errors, hangs, what the machine has (`caps`) |
| `logkinds.json` | every log kind with counts and first and last step; the launcher's starts and its lines about exits |
| `session.log` | the launcher's log: its lines and every part's |
| `clients/` | the output of clients that wrote errors (the rest are removed) |
| `violations/` | limen's and metator's states when a check failed |
| `hang.txt`, `threads.txt`, `stacks.txt` | after the watchdog |
| `fds-at-end.txt` | every part's open files by kind (`/dmabuf:`, `anon_inode:syncobj_file`, `memfd:NAME`, sockets) at the last sample; a loop ends its clients first, so what is left there is what the parts kept |
| `config.json`, `end.json`, `pids.txt` | the run's settings and binaries; how it ended; the pids of the session (for a cleanup by hand if the soak itself is killed: each is checked against the runtime directory in its environment first) |

## Reading the report

1. **Verdicts**: hangs and crashes, then failed checks grouped by their folded message, most frequent first, with the first step. Run the seed again with `--steps N` (N the first step) to stop there, or the class in a loop.
2. **Processes**: for every part (by role: `limen`, `metator`, `scaena:victi-bar-HEADLESS-1`, ...; `pids` counts restarts) RSS, PSS, open files and threads at the first sample, after the warm-up (`--warmup`, default 10 minutes, at most a quarter of the run) and at the end, and the slope after the warm-up with Kendall's τ. Memory is resident plus swapped out (`smaps_rollup`'s Swap): a loaded host swaps, and resident memory alone then falls while the process grows. A part is flagged when τ > 0.5 (it grows nearly monotonically) and it grew by more than noise: 4 MB and 5 % of memory, 5 files, 3 threads. A restarted part's longest stretch after the warm-up stands for it.
3. **What grows with what**: the mean change of each part's resident memory and open files across one step of each class (with a t value), largest first. A class that keeps adding memory is the one to loop: `victi-soak loop CLASS 2000`.
4. **Steps by class**, with skips and why.
5. **Latencies**: first frame of a new window, key to metator's state and to limen settled, overview, switcher, launcher, mode and flag toggles, lock, unlock, take-over, restarts, outputs, screencast, paste; median and p95 overall, the medians of the first and last quarter of the run and their ratio (drift; above 1.5 is marked).
6. **Idle**: frames per minute while nothing animated, CPU ms/s and wake-ups/s per part.
7. **The log**: its growth, every kind of panic, protocol error, error and warning, the chattiest lines, errors in clients' own output.
8. **Restarts, files, zombies**: starts per part (and give-ups), the runtime directory and limen's surface counts from start to end with slopes, zombies, files left open under `/tmp` or deleted.
9. **Wayland objects per client, frames held**: each part's objects in limen at the first sample, after the warm-up and at the end (with the most at once), the slope after the warm-up with τ, the interfaces with the most objects, and its open dmabufs, syncobjs and memfds; parts whose objects grow (τ > 0.5, more than 100 and 20 %) are named; how often `grab_consistent` was false and `motion.moving` true in the samples.

## Limits

- What a machine lacks is skipped and listed at the top of the report ("Not available here"): dmabuf on lavapipe, a portal without `dbus-daemon`/`pipewire`, programs that are not installed.
- The parts' log lines carry no name of the part that wrote them; a kind's source is the tracing target, which usually tells (`limen::`, `metator::`, `scaena::`, `calloop::` is anyone's event loop).
