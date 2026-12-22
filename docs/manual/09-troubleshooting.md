# 9. Troubleshooting

## Where the logs are

Every part logs to its standard error, and `victi-session` passes that on, so everything ends up in one place: the launcher's standard error.

- **In a window** (`try.sh`): the script prints the path of `session.log`. Add `--keep` to keep it after the session ends. If the session fails, the last 30 lines are printed.
- **On a console**: your terminal. Keep it in a file:

```
victi-session --backend drm 2> ~/victi-session.log
```

- **From a display manager**: wherever it sends a session's output. SDDM writes it to `~/.local/share/sddm/wayland-session.log`. greetd connects a session's output to its VT, where nobody reads it; the login screen's configuration (`share/victi/greeter/greetd-config.toml`) hands it to the journal instead: `journalctl -b -t greetd-session`. The login screen's own lines (and its limen's) are in `journalctl -b -t victi-greeter`, greetd's in `journalctl -b -u greetd`.

The launcher writes one line per step: `victi-session: started metator (pid ...)`, `victi-lock exited ...`, `giving up on ...`. The parts' own lines follow. To log more, set the filters before you start the session:

```
RUST_LOG=info,limen=debug METATOR_LOG=debug victi-session --backend drm 2> ~/victi-session.log
```

`RUST_LOG` is limen's filter, `METATOR_LOG` metator's, `VICTI_PORTAL_LOG` the portal's.

| Part | Where its lines are | How to get more |
|---|---|---|
| `victi-session` (the launcher) | its standard error, as `victi-session: ...` lines | |
| limen | the launcher's output | `RUST_LOG=info,limen=debug` |
| metator | the same stream | `METATOR_LOG=debug` |
| `victi-shell` and the scenes it runs (bar, notifications, launcher, ...) | the same stream; it has no log filter of its own | |
| `victi-lock` | the same stream, each line prefixed `victi-lock: ` (it logs one line per step and never what you type) | |
| `victi-portal` | the same stream | `VICTI_PORTAL_LOG=debug` |
| `victi-settings` | its own standard output, one line per step | |
| `victi-greeter` (login screen) | the journal: `journalctl -b -t victi-greeter` (with the configuration `share/victi/greeter/greetd-config.toml`, which runs it under `systemd-cat`; greetd itself connects it to its VT) | |

Who writes what: limen's lines and the launcher's are in the launcher's output; metator's, the shell's, the lock's (each line prefixed `victi-lock: `) and the portal's follow in the same stream. An error in one of your Luau scripts is in metator's lines, as `script NAME: NAME.luau:LINE: ...`, and `metator msg script list` shows each script's last error (chapter 8). An error in a settings file is in the log of the part that reads the file, never on the screen (chapter 6.1); the one exception is a window animation shader limen cannot use, which the Settings app also shows on its Appearance page (recipe 18). The Settings app prints one line per step on its own standard output.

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
- **A key does nothing**: a typo in `metator.toml` makes metator refuse the file, and it keeps the last good bindings; run `victi-config check`. If you wrote any `[[bindings]]`, the default keys are gone (see "After an upgrade, or after writing your own bindings" below). A script's binding of a chord that `metator.toml` also binds is not registered; the metator log says so.

## I locked the screen and cannot unlock it

- Type your account password (the same as for login). With a wrong layout the field may be getting other letters; the screen names the active layout.
- On a console, `Ctrl+Alt+Backspace` does **not** work while locked. Use `Ctrl+Alt+F2`, log in, and `pkill -TERM -u "$USER" victi-session` (this also ends the session).
- In a window: close the window.
- If `Super+L` does nothing: `victi-lock` asks the session's lock daemon, then the launcher. Only a lock program the launcher started can lock, so a `victi-lock` started by hand in a session that has the launcher channel cannot lock by itself and says why on its standard error. For the same reason another locker such as `swaylock` cannot lock a VictiDE session at all; `loginctl lock-session` does work. Check that the daemon runs (look for `victi-lock --daemon` in the process list and `giving up on victi-lock` in the log).
- **The screen stayed black after locking, with a monitor unplugged.** That was a bug of 0.2.0 and 0.2.1, fixed in 0.2.2: after a monitor was unplugged while the lock daemon was waiting, a later lock could be left without a lock surface on some monitor. The daemon now lets go of an unplugged monitor and never leaves one uncovered. If it still happens, check the versions (below), then switch to a console and log in there, as above, and report it.
- Right after `Super+L` the screen goes black before the lock's picture appears, about a tenth of a second to a third of a second later (chapter 4). That is not a fault.
- If the keys type the wrong letters in the password box, look at the layout the screen names. Dead keys and the Compose key work in it, and each layout types its own letters.
- If PAM refuses a correct password: the PAM service is `victi-lock` (`/etc/pam.d/victi-lock`); where it is missing, `login` is used. Check the file exists and that your PAM setup allows it. `pam_service` in `shell.toml` names another one, but only `victi-lock`, `login`, `system-auth`, `system-local-login` and `common-auth` are taken; any other name is ignored with a line in the log.

## The bar, or something else, has disappeared

Look for `giving up on` in the log: a part that failed five times quickly stays down. Starting the session again starts it again. Check:

```
victi-shell msg status
```

If `victi-shell` is running and a scene is not, that scene is restarted by the supervisor. If `victi-shell` itself is not there, the log says why (often: the scenes were not found; the supervisor looks in `--scenes`, `$VICTI_SCENES`, `PREFIX/share/victi/scenes` next to its binary, and `/usr/share/victi/scenes`).

**The bar shows no workspaces, no mode switch and no window title**, though the rest of the bar works, and `metator msg state` shows the workspaces. The shell and metator probably disagree about what metator sends: the shell reads metator's state as a whole and, if a part of it has a shape it does not know, drops it without a word in the log, so the bar never learns about metator. This is what 0.2.0 did when limen had already told metator the keyboard layouts (the shell could not read the layout's number; fixed in 0.2.1), and a mix of shell and metator from different releases may do the same. Install all parts from one release (section "After an upgrade"), log out and in.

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

- `victi-portal` must run and `xdg-desktop-portal` must be installed. The portal connects to PipeWire only when a program first asks for a screen cast, so the colour scheme and screenshots work without PipeWire; screen sharing needs PipeWire (and WirePlumber) in your session.
- A mistake in `portal.toml` (an unknown key, a bad value) makes `victi-portal` exit; the launcher restarts it five times and gives up (`giving up on victi-portal`).
- `XDG_CURRENT_DESKTOP` must start with `victi` for `xdg-desktop-portal` to read `victi-portals.conf`. The session sets it; a program started from outside the session may not have it.
- **Qt 6** programs need `QT_QPA_PLATFORMTHEME=xdgdesktopportal`. The session sets it, unless you started the launcher with a Qt theme of your own.
- GTK 3 programs, and programs with their own theme, do not ask the portal.

## X11 programs do not open

X11 programs run through `xwayland-satellite`, which limen starts and which must be installed. Start them from the session (the launcher, `Super+Return`, a binding): they get `DISPLAY` there. The log has `DISPLAY=:N` once it is ready. `[xwayland] enabled = false` turns it off. Only simple programs have been checked by the project (`xterm`, `xmessage`, `glxgears`).

## Screenshots or screen sharing do not work

- **The key does nothing** (`Print`, `Super+Shift+S`): the shell's screenshot tool needs the shell running (`victi-shell msg status`). `victi-shell msg screenshot region` from a terminal says more. It is turned off by `[screenshot] enabled = false`. The tool also needs limen's capture protocols, which limen serves. The picture goes to `~/Pictures/Screenshots` (or the folder `[screenshot] folder` names); a failure is announced in a notification.
- **A program's screenshot or screen share** needs `xdg-desktop-portal` and `victi-portal` (see above). A screenshot that needs no choice shows an "Allow ... to take a screenshot?" dialog first, which comes from VictiDE's portal; if the permission store says no, the program is refused without a dialog. Screen sharing shows a picker and needs PipeWire.
- Nothing is captured while the screen is locked: the portal refuses at once.
- A program that asks for remote control (`RemoteDesktop`) gets nothing: it is not done.

## No password dialog when joining a Wi-Fi network (or a VPN)

Settings' Network page (or the bar's network sheet) says "no password was given, or it was refused": NetworkManager asked the session's secret agent and none answered. The agent is the shell's network dialog, which the shell keeps running: `victi-shell msg status` says `network agent: …`. `off ([network] agent = false)`: turn it on (Settings, Network, "Ask for network passwords"). `passive: nm-applet holds it`: nm-applet answers instead (its own window); quit it, or keep it. `not registered`: NetworkManager is not on the system bus. Then join again. `nmcli agent secret` in a terminal is another agent, for a terminal. If the dialog shows and the password is right but it is asked again, the network refused it (a wrong password, or a WPA3-only network the card does not support): `journalctl -u NetworkManager` says why. "Not allowed" means polkit refused: the polkit dialog must be running to ask for the administrator's password.

## Slow, stuttering, or fans spinning

- `--software` (lavapipe) renders on the CPU. It is for testing, not for use.
- Glass blur costs GPU time. `max_blur_radius` in `limen.toml` caps it.
- To see where the time goes, `scaena --report` measures the shell's scenes while you use the desktop and writes a file you can send to the project:

```
scaena --report --seconds 30 --out ~/scaena-report.txt
```

Run it from a terminal of the session (it finds the scenes of that terminal's display).

## After an upgrade, or after writing your own bindings

**The rule, in short.** Upgrade all parts together, from one release or one set of revisions; end the session first and log in again afterwards; coming from 0.1.0, make `metator.toml` again from the new defaults (`victi-config defaults metator`, keeping the old file). `packaging/UPGRADE-0.2.3.md` in the repository gives the exact steps, from 0.1.0 and from 0.2.2; chapter 3 says the same in prose. The paragraphs below say why.

**Upgrade every part together.** limen, metator, victi-shell, scaena, victi-portal, victi-config and limen-protocols are built against each other. Until the first release, the protocol between limen and metator (and the settings schema) changes between revisions in ways the older side does not understand: each revision of the window-management protocol is incompatible with the one before ("Versions", below). A part built for a newer revision than the one it talks to can fail to start or end with a protocol error in the log (limen then has no window manager, or the session ends), and a settings file written for newer parts can be refused. So build all of them from one set of revisions (`just build` with the repositories side by side, or the recorded working set; chapter 3), install all of them, and do not mix.

**Log out and in after an upgrade.** A running session keeps the programs it started, but the launcher starts a part again from whatever is installed when that part exits. If you install new programs under a running session, the next restart of metator, the shell or the portal can bring a new part up against the old limen. End the session first, install, and start a new one. `victi-session --version --all` (and Settings, About) says whether the parts running are the ones installed, and names those that are not.

**A `[[bindings]]` list in `metator.toml` replaces all the default keys**, not only the ones you write. If you added one binding and lost `Super+Q`, `Super+D`, `Super+Return` and the rest, that is why. The same is true of `[[pointer_bindings]]`. Copy the default list into your file first (`victi-config defaults metator > ~/.config/victi/metator.toml`), or use the Settings app's Shortcuts page, and add yours at the end. For the same reason, a key that a new version adds to the defaults does not reach you while your file has its own list: compare with `victi-config defaults metator` after an upgrade and add what you want. The Settings app writes the whole list the first time you change a shortcut, and takes it out of the file again once it says the same as the defaults (the shortcut you added removed, a changed one reset).

**Your look is not in use after an upgrade.** A look that runs logic (Vitreus) is allowed by you for its files. When an upgrade brings other files of it that ask for no more than you allowed, it is carried over and applied. When they ask for more (another program, the network, changing VictiDE's settings), or when your approval was recorded by an older VictiDE that did not keep all of that, the session starts with VictiDE's own shell and a notification says so once: **Show in Settings** opens Appearance, where the look's card says what was added; allow it there to use it again. A look that is no longer installed is said the same way. `victi-shell msg look status` gives the reason (`added`, `allowed`); `victi-look list` says how each installed look stands. Your own copy of a look (`~/.local/share/victi/looks/ID`) is used instead of the system's: an upgrade of the package does not change it (the card says "Your copy; the system has VERSION"); `victi-look remove ID` takes yours away.

**A settings file a new version refuses.** An unknown key is an error in the whole file. After an upgrade, run `victi-config check`; a key renamed or removed by the new version is named, with its line.

## Known issues you can run into

From the project's READMEs and what running the parts together showed, checked against `main` on 2026-11-30. Problems that have since been fixed are not listed.

| Issue | What you see | What to do |
|---|---|---|
| `follows_mouse` is late | With `[focus] follows_mouse = true`, focus changes only when something else makes metator update | Leave it off |
| Errors in settings show only in the log | A file seems ignored | `victi-config check` |
| Libinput devices late on a console | Keyboard and mouse a few seconds late | Wait; report if they never come |
| Several real monitors not tried | A monitor dark, wrong order, or a flicker on hot-plug | The table under "The screen is black"; report |
| Variable refresh rate, direct scan-out, the hardware cursor plane | Not tried on a real monitor | Leave them off |
| Battery and Wi-Fi never tried with real data | A module blank or wrong | Report |
| Never tried with a screen reader | The parts describe themselves over AT-SPI (chapter 4, "Accessibility"), but no one has used them with Orca; none is started for you | Start one yourself, and report what it says |
| The login screen never ran with real `greetd` | | Chapter 3 |
| A restarted metator keeps each window's workspace, place in its layout, floating or tiled state and the mode, but not what a workspace remembered of its earlier layouts, a master area's size or count you changed by hand, the scroll a maximized column gives back, or which workspace a monitor showed before (`Super+grave`) | After a metator restart (it is restarted by itself if it crashes) those are back to their defaults | Set them again |
| `victi-shell` hosts scenes in two shared processes | A crash in one takes its scenes down for a second or so | `[shell] host = false` runs one process per scene |

### Fixed, but you may be running a release that has it

`victi-session --version` says the release you run (`pacman -Q victi`, or `pacman -Q victide` for 0.2.4 and older, the one installed); `packaging/CHANGELOG.md` lists everything each one changed.

| What you see | Where | Fixed in |
|---|---|---|
| A second right click on a title bar while the window menu is open makes the window manager restart (the menu does not open; the windows stay) | 0.2.1 and 0.2.2 | 0.2.3 |
| Animations jump after their first frame: window moves, workspace switches | 0.2.2 only | 0.2.3 |
| No lock picture on some monitor, the screen black, after a monitor was unplugged while the lock daemon waited | 0.2.0 and 0.2.1 | 0.2.2 |
| The bar shows no workspaces, no mode switch and no title (the shell could not read metator's state) | 0.2.0 | 0.2.1 |
| X11 windows grow without end on monitors of different scales (chapter 4) | 0.2.1 and earlier | 0.2.2 (limen; the changelog does not list it) |
| limen and metator cannot talk (no window manager, or a protocol error in the log and the session ends) | limen 0.1.0 with metator 0.2.x, or the reverse | not a bug: install every part from one release |

## Versions

VictiDE has one version, the release's, and every part says it with the commit it was built from. `limen --version` and `scaena --version` print, for example:

```text
limen 0.3.1 (VictiDE 0.3.1, 1a2b3c4)
scaena 0.3.1 (VictiDE 0.3.1, 5d6e7f8) · pleamar-compatible 0.8.0-exp.63 · language 0.15 + victi 3
```

A version with `-dev` (`0.3.2-dev`) is a build between releases, before 0.3.2; the Arch packages write it `0.3.2dev`. The commit ends in `-dirty` for a build from a modified checkout and is `unknown` when it could not be found. This lists every part, the build installed and each one running, and says whether the session must be restarted to run what is installed (Settings' About page shows the same):

```sh
victi-session --version --all
```

The parts also speak protocols and write files whose formats have numbers of their own. These are not the release's version: each moves when its own format changes, and most stay the same across releases. They are listed here so that a number in a log is not taken for a version of VictiDE.

| What | Number now | What it means |
|---|---|---|
| `limen_window_management_v1` (limen and metator) | revision 6 | the window manager's protocol; every revision is incompatible with the one before (limen refuses a window manager of another revision), so limen and metator are always upgraded together; what is added within a revision goes behind a capability (workspaces for bars, taskbars' requests, output details, window effects), so either side of revision 6 works with the other |
| `limen_materials_v1` (limen and the scenes' glass) | version 6 | Wayland's usual versioning: a newer limen still serves a client that binds an older version; each version adds requests (3: the backdrop's tone, 4: groups, 5: the scenes' own shaders, 6: paced shaders, `material_time()` and 256 parameters a region) |
| `limen_pointer_position_v1` (limen and the scenes' `cursor.x`) | version 1 | the pointer anywhere, for programs that are not sandboxed; Wayland's usual versioning |
| The launcher channel (`limen --launcher-fd`) | no number | one byte per message and per reply between victi-session and limen; `limen --features` lists what a limen understands (`launcher-fd`, `launcher-replies`, ...) |
| metator's IPC (`metator msg`) | version 1 | the `version` field of the socket's answers; fields are added without raising it (chapter 8) |
| The shell's control socket (`victi-shell msg`) | no number | one line each way; orders are added, an unknown one is answered with `error` |
| metator's window tags and state files | tag `v=2`; state file and resume file version 1 | what a restarted metator reads back; an older metator reads a newer tag's workspace and passes over the rest |
| Settings files (`victi.toml`, ...) | `version = 1` | the schema; an older file is read and its meaning noted by `victi-config check` |
| The portal's restore data | version 2 | what a screen share remembers between sessions |
| The scene language (scaena, also the looks) | 0.9 | what scenes may ask for (`language 0.9`); the first number changes when something written stops being valid |
| pleamar compatibility | 0.7.31 | the upstream pleamar release whose scenes and command line scaena's compatibility mode follows |

## How to report a problem

Open an issue in the repository of the part you think is at fault (`https://github.com/VictiDE/<name>`), or in `victi-session` when you cannot tell. Say what you did, what you expected, and what happened. Then attach, as far as they apply:

1. **The versions**: the output of `victi-session --version --all` (every part's version and the commit it was built from, installed and running). Built from source, say whether you used `just build` (the repositories side by side) or the submodules.
2. **The machine**: GPU and driver (`nvidia-smi`, or `vulkaninfo --summary`), kernel (`uname -r`), distribution, monitors and how they are connected, and whether you were nested or on a console.
3. **The log** of the session (see the start of this chapter), from the start until the problem, with `RUST_LOG=info,limen=debug` and `METATOR_LOG=debug` set.
4. **The kernel log** for graphics problems: `journalctl -k -b`.
5. **Your settings**: the four files, and the output of `victi-config check`.
6. **State**: `metator msg state` and `victi-shell msg status`.
7. **For a graphics problem on a console**: the output of `limen --drm-probe`, or the whole directory that limen's `drm-first-run.sh` writes (it contains the probe, the log, the last frame and a result file).
8. **A picture of the compositor's last frame and its state**, when you can run the debug socket (chapter 8): `limen debug NAME dump DIR`. It writes `state.json` and `frame.png`.
9. **For slowness**: the file `scaena --report` writes.

Do not attach anything you typed into the lock or the login screen: those parts never log it.
