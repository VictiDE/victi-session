# VictiDE changelog

What changed for people using the desktop, by part. The revisions of each release are in `repos/` (and `_rev_*` in `arch/PKGBUILD`).

## 0.2.0 (2026-11-29)

Revisions: limen a8daed1, limen-protocols 12a442d, metator 4dbf0cc, scaena fc7e06b, victi-shell 8f3c9b3, victi-portal 238572c, victi-config ac2d797, victi-settings 4e276c3 (new), victi-session 6539c45 (`/usr/share/doc/victi-session/REVISION`; the commits after it on the packaging branch change packaging files and documents, nothing installed but the dropped audit documents). Compared with 0.1.0: limen 3d84abd, limen-protocols e073160, metator 51995a8, scaena 5401f85, victi-shell 0bc30ef, victi-portal dc3f8db, victi-config 9a3ef9a.

**Upgrade all packages together and restart the session** (log out and in): the window-manager protocol between limen and metator changed incompatibly, and a new limen with an old metator (or the reverse) cannot talk to each other. The packages now depend on each other at the same version. If your `~/.config/victi/metator.toml` has a `[[bindings]]` list, it hides every new default key: see [UPGRADE-0.2.0.md](UPGRADE-0.2.0.md).

### New: Settings (victi-settings)

- A settings window: Appearance (light/dark, accent, wallpaper, font, text size, contrast, motion, cursor, animations), Displays (arrange monitors, mode, scale, rotation, VRR, the primary display; applied live, reverted after 15 s unless kept), Keyboard (layouts, the switch key, repeat), Mouse & touchpad, Windows, Shortcuts (record a chord), Window rules, Bar & notifications, Screenshots & clipboard, Lock & power, Privacy (what is sharing the screen, remembered sharing choices), Advanced, About.
- It edits `~/.config/victi/*.toml` in place, keeping comments and order, and checks every change with victi-config before writing. Search (Ctrl+F), undo (Ctrl+Z), reset to default (Ctrl+R).
- Start it from the launcher ("Settings") or `victi-settings --page NAME`. The bar has no button for it yet.

### victi-shell: the shell

- **Wallpaper** per monitor (`[wallpaper]` in shell.toml; `victi-shell msg wallpaper set PATH`, `... reset`).
- **On-screen display** for volume and brightness keys.
- **Session menu** (lock, log out, suspend, reboot, power off, with a countdown) from the bar's new power button or its key.
- **Screenshot tool**: a region, a window or the whole monitor (`victi-shell msg screenshot region|window|output`; Print, Shift+Print, Super+Shift+S by default); saved to `~/Pictures/Screenshots/`, copied, announced with "Open" and "Copy path".
- **Clipboard history** with a picker (Super+V), forgotten on lock if you want.
- Each of these has its own table in shell.toml (`enabled = false` turns it off). The old `[components]` stop-gap entries for them are now an error that says which table to use.
- The overview filters windows as you type, takes windows dropped on the workspace strip and shows workspace names; tabbed columns show their windows as tabs in the title bar; snapping shows the whole zone.
- The scenes now share two scaena processes instead of one each: much less memory.
- The lock tells the shell when the session is locked.

### metator: the window manager

- **Layouts per workspace**: scrolling columns, master-stack, monocle, grid, spiral, dwindle (`set-layout NAME`, a cycle key); a workspace remembers its earlier layouts.
- Columns: centring, preset widths, tabbed columns, moving whole columns between workspaces and monitors.
- Floating windows snap, stick to edges magnetically, are remembered and kept on screen; always on top; on all workspaces.
- Workspaces: named, moved to another monitor, back and forth; the overview drags, filters and closes windows.
- A scratchpad (move a window there, toggle it back).
- Window rules choose a layout, on top, all workspaces and a snap zone.
- **Scripting** in Luau: your own layouts, rules, hooks, key bindings and actions (sandboxed, with time budgets).
- Windows go back where they were when metator restarts; replugging a monitor keeps its workspaces.
- Fixes: dialogs centred over their parent with their own size; a maximized window keeps its title bar; a dragged tiled window lands where the pointer is; the pointer hits what is drawn; nothing is drawn across a monitor's edge.
- Robustness: metator never waits on a scene or a file inside an update (a watchdog says what took too long), and a client of its socket cannot make it hold unbounded data.

### limen: the compositor

- **Keyboard layouts**: key bindings work in every layout, and sit on the key of the first layout (with `us,ru`, Super+Q is the same key in both). With no layout in limen.toml, the system's (systemd-localed) is used.
- **Primary monitor**: `primary = true` in an `[[output]]` entry of limen.toml.
- The cursor appears in screenshots and screen casts.
- Touchpad gestures for the window manager.
- On real hardware (DRM): switching between compositors without a blank screen, failed page flips retried, a lost GPU device recreated, several buffer and cursor-plane fixes; faster with fully covered windows (their frame callbacks are throttled) and less glass drawn under opaque windows.
- Security: the lock screen keeps the keyboard and gets no gestures, touches or input-method grabs from elsewhere; sandboxed clients do not see layer-shell and cannot inhibit shortcuts; the debug socket is private; screenshots and dumps are mode 0600; malformed buffers and descriptor exhaustion no longer crash limen.
- Kiosk mode (`limen --kiosk -- COMMAND`) and a launcher channel (`--launcher-fd`; not used by this release's session launcher yet).

### limen-protocols

- Revision 4 of the window-manager protocol: gestures, node groups, window pids, keyboard layouts, the primary output, nodes confined to an output. Incompatible with 0.1.0's.

### scaena: the scene runtime

- `scaena host`: several scenes in one process (what the shell's memory saving uses).
- Accessibility: embedded scenes (the lock, Settings) are announced to screen readers (AT-SPI) without revealing secrets; the keyboard focus is reported; composed characters (dead keys, Compose) work in embedded scenes.
- Launcher entries that need a terminal open in the configured terminal.

### victi-portal: screen sharing and screenshots for applications

- **You choose what to share**: a picker for screen casts and interactive screenshots (screens, windows with live miniatures, an area), a loupe for picking a colour, and an Access dialog before a non-interactive screenshot. Nothing is shared without asking; nothing while the session is locked; a dialog ignores confirmation in its first half second.
- Remembered choices can be taken back (Settings → Privacy).
- New portals: Inhibit (suspend and idle), Wallpaper (through the shell), and the cursor as metadata in casts.
- Survives limen and PipeWire restarting.

### victi-config: settings files

- shell.toml: `[wallpaper]`, `[osd]`, `[session]`, `[screenshot]`, `[clipboard]`, `[shell] host`.
- metator.toml: `[layout]`, `[stacking]`, `[[workspaces]]`, new rule keys, metator's own actions; media and system key names; **new default bindings** for the screenshot tool, the session menu, the clipboard history, volume and brightness keys, layouts.
- limen.toml: `[[output]] primary`.

### victi-session: the session launcher

- Every part gets `VICTI_SESSION_PID` (and can end the session with SIGTERM to it).
- Packaging: the victi-settings package, the portal's dialog scenes, same-version dependencies, `/usr/share/doc/PKG/REVISION`.

### Known issues

- **Restart required, all at once**: see the top. The 0.1.0 packages do not prevent a partial upgrade (they had no versioned dependencies); 0.2.0's do.
- **A `[[bindings]]` list in metator.toml replaces every default binding**, so a copy of 0.1.0's defaults hides the new keys (screenshots, session menu, clipboard, layouts). Regenerate it from the new defaults (UPGRADE-0.2.0.md).
- **metator does not know the primary monitor yet**: limen reads `primary = true` (new windows that belong to no monitor go there), but metator 4dbf0cc does not take limen's primary-output event, and its socket's state has no `primary` field.
- **The launcher channel is not used**: limen's hardening that only the session's lock program may lock and that no window-manager socket is bound needs `--launcher-fd`, which this release's victi-session does not pass yet (the work is on its a work branch). Behaviour is as in 0.1.0.
- The bar has no button for Settings yet (use the launcher, or bind `victi-settings`).
- victi-settings.desktop says `OnlyShowIn=victi;`, which matches the session's `DesktopNames=victi` but which `desktop-file-validate` rejects (unregistered names should be `X-...`).
- The victi-session package no longer ships the code and security audit documents (they are review records that name the developers' machines).
- Four programs keep the build directory as their last-resort scene path (`env!("CARGO_MANIFEST_DIR")`): victi-lock, victi-greeter, victi-settings, victi-portal. Harmless on an installed system (the installed scenes are found first), but the build host's path is in the binaries.
- Several parts' `Cargo.lock` do not hold for the working set (limen's misses `toml`, which limen added; metator's, victi-portal's, victi-shell lock's and greeter's miss scaena's new `xkbcommon`; victi-settings's is a renamed copy of the greeter's). The packages build with `packaging/arch/locks/`.
