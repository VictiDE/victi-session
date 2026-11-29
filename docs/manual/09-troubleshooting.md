# 9. Troubleshooting

## Where the logs are

Every part logs to its standard error, and `victi-session` passes that on, so everything ends up in one place: the launcher's standard error.

- **In a window** (`try.sh`): the script prints the path of `session.log`. Add `--keep` to keep it after the session ends. If the session fails, the last 30 lines are printed.
- **On a console**: your terminal. Keep it in a file:

```
victi-session --backend drm 2> ~/victi-session.log
```

- **From a display manager**: wherever it sends a session's output, usually the systemd journal (`journalctl -b`). Which unit depends on the display manager; the login screen's own lines are in `journalctl -u greetd -b`.

The launcher writes one line per step: `victi-session: started metator (pid ...)`, `victi-lock exited ...`, `giving up on ...`. The parts' own lines follow. To log more, set the filters before you start the session:

```
RUST_LOG=info,limen=debug METATOR_LOG=debug victi-session --backend drm 2> ~/victi-session.log
```

`RUST_LOG` is limen's filter, `METATOR_LOG` metator's, `VICTI_PORTAL_LOG` the portal's.

Parts that keep failing: a part that stops is started again after 0.5 s, doubling up to 30 s. After five quick failures in a row (it ran less than 10 s each time) the launcher gives it up and the session goes on without it; the log says `giving up on ...`. If **limen** stops, the session ends. If the lock program dies while the screen is locked, the launcher starts a new one at once, which takes over.

What each part is doing:

```
victi-shell msg status
metator msg state
```

## The screen is black (on a console)

First get out: switch to another console (`Ctrl+Alt+F2`), or `Ctrl+Alt+Backspace`, or `ssh` in and `pkill -TERM -u "$USER" victi-session` (chapter 2). Then:

1. Run the probe inside a working desktop and read it (chapter 2, step 1): `limen --drm-probe`.
2. Try limen alone for 30 seconds with limen's `tools/drm-first-run.sh` (chapter 2, step 2) with `--drm-format xrgb8888`. If that works and the full session does not, the problem is not the graphics.
3. Use the table, which is from limen's DRM notes, and matches what the one test machine showed. `RUST_LOG=info,limen=debug` gives the lines it mentions.

| What you see | What it probably is | What to try |
|---|---|---|
| Exits at once, "cannot open a seat session" | Not a console login, or the session already has a controller | Log in on a free console; no ssh |
| Exits: "the DRM driver does not offer atomic modesetting" | Kernel modesetting is off | On NVIDIA: `nvidia_drm.modeset=1` |
| "TEST_ONLY modeset refused", then "accepted" | A driver quirk; limen dropped a property | Fine. Report the request line if it ends in "refused every tested configuration" |
| "refused every tested configuration" | Format, modifier or plane setup not accepted | `--limen-arg --drm-allocator --limen-arg gbm`, `--limen-arg --drm-format --limen-arg xrgb8888` |
| Black screen, frames go on | KMS shows something other than what Vulkan drew | `--drm-allocator gbm`; `--drm-no-fence` |
| Garbage, tiles or stripes | The plane reads the buffer with another layout | `--drm-allocator gbm` |
| Red and blue swapped | Wrong channel order | `--drm-format xrgb8888`; report the format line |
| One frame, then frozen; "no page-flip event" | Flip events are not delivered | Report |
| Frozen, CPU at 100 % | A GPU hang, or a fence that never signals | `pkill -KILL limen`; `--drm-no-fence`; `journalctl -k` for Xid errors |
| One monitor dark | "no free CRTC can drive this connector" or "cannot drive it" | `--limen-arg --drm-connector --limen-arg NAME` to drive only the other; report the probe |
| After unplugging, the other monitor dark | "turning the pipe off" in the log | Report |
| Black screen after switching back | Another desktop did not set its mode again | Switch console once more |

The pass-through form is `--limen-arg FLAG --limen-arg VALUE`, each word separately: `victi-session --backend drm --limen-arg --drm-allocator --limen-arg gbm`.

If limen runs but the screen shows only the glass bar's background, or nothing but a colour, check that metator is running (`metator msg state`) and that frames were found (below).

## No keyboard or mouse

- **On a console**: limen logs `NO INPUT DEVICE` three seconds after the session becomes active, with the reason: which device could not be opened through logind, or that none exists. Look at `loginctl session-status`: the session must be active and on a seat. Input devices may come up a few seconds after the start (limen's notes saw 3 to 8 seconds, and say it was fixed; it has not been run again on hardware). `Ctrl+Alt+F2` and `Ctrl+Alt+Backspace` work without any window, but not without input devices.
- **In a window**: your desktop keeps the Super keys until you press **`Ctrl+Alt+G`**. The window's title says `[input grabbed: Ctrl+Alt+G releases]` when it has them.
- **A key does nothing**: a typo in `metator.toml` makes metator refuse the file, and it keeps the last good bindings; run `victi-config check`. A key you bound in a file that is also a built-in chord replaces the built-in one.

## I locked the screen and cannot unlock it

- Type your account password (the same as for login). With a wrong layout the field may be getting other letters; the screen names the active layout.
- On a console, `Ctrl+Alt+Backspace` does **not** work while locked. Use `Ctrl+Alt+F2`, log in, and `pkill -TERM -u "$USER" victi-session` (this also ends the session).
- In a window: close the window.
- If PAM refuses a correct password: the PAM service is `victi-lock` (`/etc/pam.d/victi-lock`); where it is missing, `login` is used. Check the file exists and that your PAM setup allows it. `pam_service` in `shell.toml` names another one.

## The bar, or something else, has disappeared

Look for `giving up on` in the log: a part that failed five times quickly stays down. Starting the session again starts it again. Check:

```
victi-shell msg status
```

If `victi-shell` is running and a scene is not, that scene is restarted by the supervisor. If `victi-shell` itself is not there, the log says why (often: the scenes were not found; the supervisor looks in `--scenes`, `$VICTI_SCENES`, `PREFIX/share/victi/scenes` next to its binary, and `/usr/share/victi/scenes`).

If the bar or the notifications are missing because of a setting, check `[bar] enabled`, `[notifications] enabled`, `[launcher] enabled` and `[bar] outputs`.

## Windows have no frames, no switcher, no overview

metator draws them with the shell's scenes (`wm/`). Its log says which folder it took (`scenes: DIR (from VICTI_SCENES)`), or every place it looked and that frames, the switcher and the overview are off. The folder must contain `wm/frame/frame.scn`. Fix it by installing the scenes (chapter 3), or `victi-session --scenes DIR`, or by `METATOR_SCENES`. `[frames] enabled = false` also removes frames.

## A change to a file does nothing

1. `victi-config check`. An error makes the part keep the last good settings, with the error in its log only (chapter 6.1).
2. Is it a regular expression metator cannot compile? `victi-config check` does not see that. Look for `invalid regular expression` in metator's log (`(?i)` alone is refused; use `(?i-u)`, section 6.4).
3. Does the key apply live? See the "Applies" column: `mode`, `numlock`, `xwayland`, `render.gpu`, `pam_service` and `lock_before_sleep` do not.
4. Rules apply when a window **opens**; close it and open it again.
5. Did you write `[[bindings]]`? Then the default bindings are gone (chapter 5, chapter 6.1).
6. A flag on the command line wins over the file (`--scale`, `--drm-mode`, ...).

## GTK and Qt programs look light (or ignore the accent)

They follow the **Settings portal**, which `victi-portal` serves.

- `victi-portal` must run and `xdg-desktop-portal` must be installed. **`victi-portal` does not start without a PipeWire** (it connects to PipeWire before it takes its name on the bus, so the Settings portal goes too). Without PipeWire the launcher restarts it five times and gives up. Start PipeWire (and WirePlumber) in your session. This is a known issue of the portal.
- A mistake in `portal.toml` (an unknown key, a bad value) makes `victi-portal` exit the same way.
- `XDG_CURRENT_DESKTOP` must be `victi` for `xdg-desktop-portal` to read `victi-portals.conf`. The session sets it; a program started from outside the session may not have it.
- **Qt 6** programs need `QT_QPA_PLATFORMTHEME=xdgdesktopportal`. The session sets it, unless you started the launcher with a Qt theme of your own.
- GTK 3 programs, and programs with their own theme, do not ask the portal.

## X11 programs do not open

X11 programs run through `xwayland-satellite`, which limen starts and which must be installed. Start them from the session (the launcher, `Super+Return`, a binding): they get `DISPLAY` there. The log has `DISPLAY=:N` once it is ready. `[xwayland] enabled = false` turns it off. Only simple programs have been checked by the project (`xterm`, `xmessage`, `glxgears`).

## Screenshots or screen sharing do not work

- Both need `xdg-desktop-portal` and `victi-portal` (see above).
- A screenshot asks `xdg-desktop-portal`, which may need `xdg-desktop-portal-gtk` for its confirmation dialog.
- Screen sharing needs PipeWire and shares what `source` of `portal.toml` names (chapter 4). There is no picker.

## Slow, stuttering, or fans spinning

- `--software` (lavapipe) renders on the CPU. It is for testing, not for use.
- Glass blur costs GPU time. `max_blur_radius` in `limen.toml` caps it.
- To see where the time goes, `scaena --report` measures the shell's scenes while you use the desktop and writes a file you can send to the project:

```
scaena --report --seconds 30 --out ~/scaena-report.txt
```

Run it from a terminal of the session (it finds the scenes of that terminal's display).

## Known issues you can run into

From the project's the integration tests and READMEs, checked against `main` on 2026-11-29. Several older notes in the notes describe problems that have since been fixed; they are not listed.

| Issue | What you see | What to do |
|---|---|---|
| `victi-portal` needs PipeWire | Settings portal missing; GTK and Qt programs light | Run PipeWire; see above |
| `follows_mouse` is late | With `[focus] follows_mouse = true`, focus changes only when something else makes metator update | Leave it off |
| The capture mark is never lit by a screen share | No mark on the bar | `victi-shell msg bar capture on` by hand |
| Errors in settings show only in the log | A file seems ignored | `victi-config check` |
| Libinput devices late on a console | Keyboard and mouse a few seconds late | Wait; report if they never come |
| Several real monitors not tried | A monitor dark, wrong order, or a flicker on hot-plug | The table under "The screen is black"; report |
| The default 10-bit path | Worked on one machine at 60 Hz and 240 Hz | `--drm-format xrgb8888` if it does not |
| Window rules cannot set layout, on top, all workspaces, snap | Keys are rejected as unknown | Use the keys of chapter 5 on the window |
| Battery and Wi-Fi never tried with real data | A module blank or wrong | Report |
| No screen-reader support for frames, switcher, overview, lock, login | | Not usable with a screen reader today |
| The login screen never ran with real `greetd` | | Chapter 3 |

## How to report a problem

Open an issue in the repository of the part you think is at fault (`https://github.com/VictiDE/<name>`), or in `victi-session` when you cannot tell. Say what you did, what you expected, and what happened. Then attach, as far as they apply:

1. **The revisions** you built: `git -C PATH rev-parse --short HEAD` for each of the eight repositories. Say whether you used `just build` (the repositories side by side) or the submodules.
2. **The machine**: GPU and driver (`nvidia-smi`, or `vulkaninfo --summary`), kernel (`uname -r`), distribution, monitors and how they are connected, and whether you were nested or on a console.
3. **The log** of the session (see the start of this chapter), from the start until the problem, with `RUST_LOG=info,limen=debug` and `METATOR_LOG=debug` set.
4. **The kernel log** for graphics problems: `journalctl -k -b`.
5. **Your settings**: the four files, and the output of `victi-config check`.
6. **State**: `metator msg state` and `victi-shell msg status`.
7. **For a graphics problem on a console**: the output of `limen --drm-probe`, or the whole directory that limen's `drm-first-run.sh` writes (it contains the probe, the log, the last frame and a result file).
8. **A picture of the compositor's last frame and its state**, when you can run the debug socket (chapter 8): `limen debug NAME dump DIR`. It writes `state.json` and `frame.png`.
9. **For slowness**: the file `scaena --report` writes.

Do not attach anything you typed into the lock or the login screen: those parts never log it.
