# greetd kit: the first run of VictiDE's login screen on a machine

Scripts and the supervised procedure for bringing `victi-greeter` (victi-shell `greeter/`) up with a real greetd on a real machine, written for and first used on an Arch-based desktop (systemd + logind, an NVIDIA card with the open kernel module, two monitors, SDDM as the display manager that stays the fallback). The scripts are run by an administrator as root, over ssh if there are two people; the person whose desktop it is sits at the machine, looks, and types their own password. Nobody else types it, and nothing here reads it. Where the text says "this machine" it means that first one; `check.sh` says what yours has.

| Script | What it does | Changes |
|---|---|---|
| `check.sh [--trial-vt N]` | the facts: kernel, NVIDIA `modeset`/`fbdev`, device files, display manager and its VT, logind sessions, VTs in use and free, seatd, greetd and its PAM files, the `greeter` user and its directories, `/etc/greetd/config.toml`, limen's features, victi-greeter (where, which build), the login screen's keyboard and monitors, the accounts it lists; ends with `READY` or `MISSING` and the list (exit 0 or 1) | nothing |
| `stage.sh FROM` | puts a build of victi-greeter (two programs, its scene, the scene library) in `/opt/victi-greeter`, without pacman; `--remove` takes it out again | `/opt/victi-greeter` only |
| `prepare.sh ...` | writes `/etc/greetd/config.toml` (keeps the old one as `config.toml.orig`), `/etc/victi/limen.toml` (layouts, options, monitors) and `/etc/victi/victi.toml` from arguments, checked with `victi-config check`; adds the keyring's lines to `/etc/pam.d/greetd` (`--keyring gnome`, the default; `kwallet`; `none` takes them out; `keep` leaves the file; greetd's own file kept as `/var/lib/victi-greetd-kit/greetd.pam.orig`); runs `systemd-sysusers`, makes `/var/lib/victi-greeter` and its `cache/`; prints the `pacman` command for what is missing; does not enable greetd, does not touch SDDM | those files |
| `trial.sh VT [SECONDS]` | a second greetd as a transient unit on a spare VT next to SDDM, the person tries it, then it stops, switches back and collects the logs; a watchdog unit guarantees the way back | `/run/victi-greetd-trial`, two transient units, `/var/log/victi-greetd-trial/` |
| `test-keyring.sh` | the keyring's PAM lines on copies of greetd's and SDDM's files (added, again unchanged, replaced, taken out byte for byte, someone else's left alone); no root, nothing in `/etc` | nothing |
| `switch.sh to-greetd\|to-sddm` | the real switch of display managers, refusing to end a running graphical session unless told; `to-sddm` always gets as far as it can | `systemctl enable/disable/start/stop` |

All are POSIX sh with `set -eu`, take `--dry-run` (says what it would do, changes nothing; `prepare.sh --dry-run` also shows the files it would write and checks them), are non-interactive and idempotent, and say each command they run (`run: ...`). `lib.sh` is shared by them. Copy the whole directory to the machine, e.g. `/root/victi-greetd-kit/` (so it is there without ssh too, for the way back).

## Before the next run (after the first trial, 2026-12-01)

The first trial (step 5, a staged build: victi-shell `greetd` 708d202, scaena 36342f6) came up, logged in and came back after kills. What it showed, and what changed since (victi-shell, scaena, victi-config, victi-settings and this kit, the greeter work):

- **Use a build of current main**, the packaged `victi-greeter` (victi-session's `just install`, or the Arch package), not `/home/build/victi-greetd-stage` (708d202): everything below is only in the new build. `stage.sh --remove` takes the staged one out; `prepare.sh` without `--prefix` points greetd at `/usr`.
- **The last login was not shown.** The login screen remembers the last user and their session only once greetd starts a session, and the trial's memory was a directory under `/run/victi-greetd-trial`, removed with each trial: every trial started at the list (and T3 had the maintainer choose from it anyway). The real login screen (`/var/lib/victi-greeter`) would have been empty at its first start too, after SDDM. Now: with nothing remembered, the greeter takes the last login at the screen from `/var/log/wtmp` (SDDM's, tty7); the trial keeps its memory in `/var/lib/victi-greeter/trial` from one trial to the next; the card has an "Other users" button besides Escape. A start after a login is straight at that person's password with their session on the bar.
- **The desktop's wallpaper on the login screen** (and the lock): each session publishes it in `/var/lib/victi-greeter-public/UID/` (tmpfiles, `prepare.sh`); `[wallpaper] login_screen = false` in shell.toml keeps it off. The maintainer's session publishes it only once it runs the new victi-shell, so the trial shows the gradient until they have logged into a new session once (a re-login after the upgrade).
- **NVIDIA Xid 13** (`Illegal Instruction Encoding`, `name=victi-greeter`, some 16 s after the first frame, with nothing wrong on the screen): the shaders were checked and fixed where software Vulkan forgives what a hardware compiler need not (victi-shell `greeter/README.md`, "A GPU fault"); unproven on the card. Rows G1 to G5 below find where it comes from if it comes again.

## Passwords: the keyring at login

Programs keep their passwords in the Secret Service (`org.freedesktop.secrets`); VictiDE uses GNOME Keyring for it (victi-session's manual, chapter 4, "Passwords and the keyring"), opened with the login password so that nothing asks after a login. That needs PAM's help at login: the display manager's PAM file must hand the password to the keyring.

**greetd.** Arch's `/etc/pam.d/greetd` has no keyring lines (`auth`: `pam_securetty`, `pam_nologin`, `include system-local-login`; `account`, `session`: `include system-local-login`). `prepare.sh` (default `--keyring gnome`) adds, each under a marker comment (`# victi-keyring: …`) so that it can be found and taken out again:

```
auth       include      system-local-login
# victi-keyring: added by victi-session packaging/greetd/prepare.sh (prepare.sh --keyring none takes it out)
-auth      optional     pam_gnome_keyring.so
account    include      system-local-login
session    include      system-local-login
# victi-keyring: …
-session   optional     pam_gnome_keyring.so auto_start
# victi-keyring: …
-password  optional     pam_gnome_keyring.so use_authtok
```

These are gnome-keyring's own recommended lines (its `pam/README`, the ones Arch's SDDM file already carries): `auth` keeps the password once `system-local-login` has checked it (so it comes after), `session` with `auto_start` starts `gnome-keyring-daemon --daemonize --login` with it (after the include, so `pam_systemd` has made `XDG_RUNTIME_DIR`), which creates or unlocks the `login` keyring; `password` changes the keyring's password with the account's when PAM changes it through this service. The leading `-` makes PAM skip a module that is not installed without logging; `optional` keeps a failure of it from failing the login. So with gnome-keyring removed the lines do nothing, and they never decide a login. `--keyring kwallet` writes `pam_kwallet5.so` lines (auth, session with `auto_start`) instead; `--keyring none` takes ours out and gives back greetd's file byte for byte (`test-keyring.sh`). The file greetd's package installed is kept, once, as `/var/lib/victi-greetd-kit/greetd.pam.orig` (not beside it: every file in `/etc/pam.d` is a PAM service); `cp /var/lib/victi-greetd-kit/greetd.pam.orig /etc/pam.d/greetd` puts it back. On an upgrade of greetd pacman keeps the edited file if the package lists it in `backup=` (then a `.pacnew` comes beside it), else replaces it: `check.sh` says which lines are there after any upgrade.

**SDDM** (the display manager in use before the switch). Its file is SDDM's and is not edited here. `check.sh` reads it: on this machine `/etc/pam.d/sddm` has `-auth optional pam_gnome_keyring.so`, `-auth optional pam_kwallet5.so`, `-password optional pam_gnome_keyring.so use_authtok`, `-session optional pam_gnome_keyring.so auto_start` and `-session optional pam_kwallet5.so auto_start` (`gnome (auth password session), kwallet (auth session)`): everything needed, for both stores. A login through SDDM into VictiDE already opens GNOME Keyring; nothing else is needed there.

**The session** (victi-session, `--keyring gnome`, the default): before the parts start it runs `gnome-keyring-daemon --start --components=secrets`, which reaches the daemon PAM started (`$XDG_RUNTIME_DIR/keyring/control`) and starts the Secret Service there, and gives what it prints to the parts, the user manager and D-Bus activation (`GNOME_KEYRING_CONTROL` from versions before 46, nothing from 51, whose clients find `$XDG_RUNTIME_DIR/keyring` themselves; `SSH_AUTH_SOCK` only with `--keyring-components …,ssh`). On this machine (gnome-keyring 51.1) the launcher's keyring test saw `--start` print nothing and the name owned right after it. D-Bus activation would start it too (`org.freedesktop.secrets.service`), but only when a program first asks; starting it with the session makes the name owned at login. The systemd units of gnome-keyring 51 (`gnome-keyring-daemon.socket`) are not needed: with PAM's daemon running, `--start` uses it.

**The lock screen**: victi-shell's packaged `/etc/pam.d/victi-lock` ends with `-auth optional pam_gnome_keyring.so`: unlocking the screen also unlocks the login keyring if something locked it meanwhile (victi-shell `lock/README.md`, "The keyring"). On this machine the installed file is the older one (`auth include login`); it gets the line through `login`, which has it here; `check.sh` says what unlocks.

**When a prompt is needed** (the keyring's password is not the login's, or a program creates a new keyring): GNOME Keyring asks through gcr's prompter (`org.gnome.keyring.SystemPrompter`, `/usr/lib/gcr-prompter` of gcr 3.41, a GTK 3 program started by D-Bus on demand). It is a plain window, so it works under VictiDE (victi-shell's `tests/e2e/run.py --polkit` makes GNOME Keyring ask on a private bus and sees the prompter's window come and go with Escape). It is GTK's look, not the shell's. A prompter of the shell's own would need: a scene that owns `org.gnome.keyring.SystemPrompter` and implements gcr's prompter protocol (`org.gnome.keyring.internal.Prompter`: `BeginPrompting`, `PerformPrompt` with the properties gcr sends — title, message, description, warning, password-new, password-strength, choice-label, continue-label, cancel-label — and the secret exchange `org.gnome.keyring.internal.Prompter.Callback` with gcr's DH-encrypted secret, `GcrSecretExchange`); scaena has no such service today (it would be one like `polkit`, with the secret never in the scene's state); the system prompter's name must be free (gnome-shell takes it in GNOME only).

### Checklist on the machine (only the real PAM stack shows these)

| # | Do | Look | Passes when |
|---|---|---|---|
| K1 | (C) `check.sh`, section "Passwords" | the state of greetd's, SDDM's and victi-lock's files | greetd: `gnome (auth session password)` after `prepare.sh`; SDDM: gnome and kwallet |
| K2 | O logs into VictiDE (through SDDM before the switch, greetd after it) | in a terminal of the session: `busctl --user status org.freedesktop.secrets` | names `gnome-keyring-daemon`, no prompt came |
| K3 | O: `secret-tool store --label=victi-check victi check` (types a word), then `secret-tool lookup victi check` | | the word comes back, no prompt |
| K4 | O: `ls -l $XDG_RUNTIME_DIR/keyring/control`; the launcher's lines with `keyring:` in the session's log (under SDDM `~/.local/share/sddm/wayland-session.log`, under greetd `journalctl -b -t greetd-session`) | | the control socket is there; the log says `keyring: gnome-keyring-daemon --start --components=secrets` and no failure |
| K5 | O: `secret-tool lock --collection=/org/freedesktop/secrets/collection/login`; locks the screen (Super+L), unlocks it; `secret-tool lookup victi check` | | the word, no prompt (the lock's PAM unlocked the keyring) |
| K6 | O logs out and in again | `busctl --user status org.freedesktop.secrets`, K3's lookup | the same, no prompt |
| K7 | (only if O agrees) a new keyring: Seahorse ("Passwords and Keys"), +, Password keyring, a name | | gcr's prompter asks for the new keyring's password in a window of VictiDE's session, with the keyboard; Cancel closes it (nothing made) |
| K8 | O: `secret-tool clear victi check` | | the test entry gone |

## Why it is done this way (what was found before the run)

Read from greetd 0.10.3's sources (tag `0.10.3`, `git.sr.ht/~kennylevinsen/greetd`), its man pages, the CachyOS/Arch package (`greetd-0.10.3-2.1`), the machine's PAM and udev files, limen's `docs/drm.md`, and tested without root (below). By risk.

**Would have failed, fixed:**

1. **The login screen's log was not in the journal.** greetd connects the greeter's standard input, output and error to the VT (`greetd/src/session/worker.rs:194-196`, `term_connect_pipes`), and the same for the user's session; the greeter README said `journalctl -u greetd`. Nothing of the login screen or limen would have been readable, and the lines would have shown on the console whenever the VT goes back to text mode. Fixed in the configuration: the command runs under `systemd-cat --identifier=victi-greeter`, the sessions under `--session-wrapper '/usr/bin/systemd-cat --identifier=greetd-session'` (victi-shell `greeter/data/greetd-config.toml`, `prepare.sh`).
2. **One keyboard layout.** localed has only `us` on this machine (`localectl status`), and there is no `/etc/victi`. A password may need letters of another layout: `prepare.sh --layout us,de --options grp:alt_shift_toggle` writes `/etc/victi/limen.toml` (with the two monitors), which the wrapper hands to limen (`--config-dir /etc/victi`).
3. **A greeter older than the kit expects.** At the first run the packaged victi-greeter was 0.2.3: It was built from victi-shell `f81c0e6`, before the wrapper used limen's kiosk mode (`01b90d6`) and before the greeter bound scaena's globals through its own registry (`d937fdc`, which needs scaena `Host::with_globals`, after the 0.2.3 scaena). A build of victi-shell's work branch (with scaena and victi-config at `main`) is staged in `/opt/victi-greeter` instead (`stage.sh`); limen stays the installed 0.2.3 (it has `kiosk`, `drm-keep-frame`, `backend-drm`). The greeter talks to limen only through Wayland and its kiosk command line, so the versions need not match (`check.sh` says so).
4. **A crash is not handled by greetd.** greetd 0.10 does not start a greeter again: when the greeter exits without a login it returns an error and exits (`context.rs:372-375`, `server.rs:274`; `main.rs` then exits with status 0), and systemd starts greetd again (`greetd.service`: `Restart=always`, `RestartSec=1`, `StartLimitBurst=5`, `StartLimitInterval=30`). A greeter that fails at every start makes systemd give up after 5 starts in 30 s: greetd stays down, the VT shows an empty console (greetd's VT has no getty: `Conflicts=getty@tty1.service`). The greeter README said greetd starts it again; corrected. The way out is another VT (Ctrl+Alt+F2..F6 have gettys) and `switch.sh to-sddm`. greetd also leaves behind, when it exits, the (root) session worker of a conversation still open (the greeter opens one at once for the last user): it waits for an answer forever. Under systemd that worker is still in `greetd.service`'s cgroup, which systemd empties before the restart; the real-greetd test saw the leftovers without systemd.
5. **The `greeter` user.** greetd's package makes it (`/usr/lib/sysusers.d/greetd.conf`: `u greeter - "greetd greeter user" - /bin/bash`, `m greeter video`): home `/`, shell bash, in `video`. victi-greeter's own sysusers line differed (home `/var/lib/victi-greeter`, `nologin`), so `systemd-sysusers` warned `Conflict with earlier configuration for user 'greeter' ... ignoring line` at every run and the line never applied (tested with `systemd-sysusers --root --dry-run`). It is now greetd's line, word for word. The shell does not matter: greetd runs the greeter with `/bin/sh` (`worker.rs:267`).

**Might have failed, made safe:**

6. **Caches.** The greeter user's home is `/`; mesa and NVIDIA put their shader caches in `$XDG_CACHE_HOME` or `~/.cache` and say `Failed to create /.cache for shader cache` (seen with mesa in the test below), fontconfig likewise. The command sets `XDG_CACHE_HOME=/var/lib/victi-greeter/cache` (0700 greeter, made by tmpfiles and `prepare.sh`).
7. **seatd.** libseat tries seatd before logind; seatd is installed but not running here, and its socket is for group `seat` (`seatd -g seat`), which `greeter` is not in, so libseat falls back to logind. Should seatd ever run with `greeter` in `seat`, limen would take the seat from seatd while greetd registered a logind session. The command sets `LIBSEAT_BACKEND=logind`; `check.sh` warns about either.
8. **The session's environment.** SDDM starts Wayland sessions through `/usr/share/sddm/scripts/wayland-session`, which runs the user's shell as a login shell (fish, for one: `fish --login -c 'exec $argv'`), so `config.fish` sets `PATH` and the rest. greetd only sources `/etc/profile` and `~/.profile` with `/bin/sh` (`worker.rs:229-236`). victi-greeter has a new option `--login-shell` that does what SDDM's script does (bash and zsh `--login`, fish `--login`); `prepare.sh` turns it on (`--no-login-shell` turns it off). One difference stays: greetd's VT is 1, SDDM's sessions were on 7, so a profile that starts a desktop by itself on tty1 (`XDG_VTNR = 1`) would start it here. **Ask the person to check their shell's profile for that before the switch** (they look; nobody else reads their home).
9. **Two greetd instances.** greetd has no single-instance lock: its socket is `/run/greetd-PID.sock` (`server.rs:178`), the runfile matters only for `initial_session` (the trial gives it its own anyway). logind allows sessions on several VTs of `seat0`, one of them active. So a second greetd on a spare VT next to SDDM is sound: SDDM and the running session stay on their VT, logind gives DRM master and input to whatever session is on the VT shown (a running session survives VT switches). The trial's greetd has `switch = false`, so it never pulls the VT to itself when it starts the login screen again; `trial.sh` switches once.

**Fine, by reading or testing:**

10. **PAM.** Arch's greetd ships only `/etc/pam.d/greetd` (`auth: pam_securetty, pam_nologin, system-local-login`; `account`, `session`: `system-local-login`). There is no `greetd-greeter`, so the login screen's own session uses `greetd` too, without authentication (`server.rs:209-225`, `context.rs:84-126`: `authenticate: false`). `system-login` has `-session optional pam_systemd.so`. greetd puts `XDG_SEAT=seat0`, `XDG_SESSION_CLASS=greeter` (or `user`), `XDG_VTNR`, `PAM_TTY=ttyN` into PAM before `pam_open_session` (`worker.rs:171-219`), so logind records a greeter session on seat0 and the VT, and for users the type and desktop the greeter names (`XDG_SESSION_TYPE=wayland`, `XDG_SESSION_DESKTOP`, ...). `pam_systemd(8)`: class `greeter` is "similar to user": a runtime directory `/run/user/UID` and a user manager. greetd's PAM file does not unlock KWallet or GNOME Keyring as SDDM's does (`pam_kwallet5`): Plasma may ask for the wallet's password.
11. **Wrong passwords.** `pam_faillock` is in `system-auth`, but `/etc/security/faillock.conf` says `deny = 0` here: accounts are never locked. The greeter never answers by itself: after `auth_error` it cancels and begins a new conversation that only asks again; from the third failure each try waits 5 s, doubling to 60 s. PAM's own messages (info, error) are shown.
12. **greetd's protocol.** greetd 0.10.3's server (`server.rs`, `context.rs`, `session/conv.rs`) against victi-greeter's: framing (native-endian u32 + JSON), `create_session` while one is open is an error, a failed conversation stays until `cancel_session`, every PAM failure is `auth_error` (`error.rs`: `From<PamError>`), an info/error message must be answered with no text and a question with some (else PAM's conversation fails). One difference from the test double: greetd answers the `cancel_session` that follows a failure with `error` ("unable to send message", its worker has exited). victi-greeter ignores what a cancel is answered with; the fake greetd of the tests now answers the same way, and a unit test covers it.
13. **The hand-over.** No moment where two compositors hold the card: after `start_session` greetd starts the user's session only once the greeter's session worker has exited (`context.rs:356-371`: on its SIGCHLD), which closes the greeter's PAM session only after the greeter's process (the wrapper, which waits for limen) has exited (`worker.rs:292-310`); limen's exit ends its logind controller, and logind drops DRM master and revokes the input devices then. Visible effect to watch for: when the controller goes, logind puts the VT back into text mode, and greetd sets text mode itself before the user's session (`worker.rs:182`); with `nvidia_drm.fbdev=Y` (this machine) the empty console may show for a moment, which the kept frame (`CLOSEFB`, kernel 7.3.6 has it) cannot prevent.
14. **Devices.** limen opens the card and the input devices through logind (`TakeDevice`), so no group is needed: `/dev/dri/card0` is `root:video 0660` plus logind's ACL for the active session's user, `renderD128` is 0666, and the NVIDIA nodes are 0666 (`/proc/driver/nvidia/params`: `DeviceFileMode: 438`; `60-nvidia.rules` only runs `nvidia-modprobe`). greetd's sysusers line puts `greeter` in `video` anyway.
15. **victi-session under greetd.** It reads `XDG_SESSION_ID` (pam_systemd sets it) and its locked-exit rule terminates the login session through logind: under greetd that ends in the login screen (greetd starts it again when the session's process is gone), as wanted.

## Tested without root (2026-11-30, on the test machine as the test account)

- **The real greetd** (the CachyOS package's binary, 0.10.3) ran the login screen end to end: victi-shell `greeter/tests/real-greetd/run.sh` puts greetd in a user and mount namespace of its own (its `/etc/pam.d` and `/run` are the test's; PAM is `pam_echo`, `pam_exec` for the password and `pam_permit`), with no VT and limen headless (the installed `/usr/bin/limen` 0.2.3), and types through limen's debug socket. greetd started the greeter through PAM with `GREETD_SOCK`; PAM's info message was acknowledged; a wrong password was refused, the conversation cancelled and begun again; the right one started the session through the login shell with `XDG_SESSION_TYPE=wayland`, `XDG_SESSION_DESKTOP`, `XDG_CURRENT_DESKTOP`, `DESKTOP_SESSION`, `XDG_SEAT=seat0` and nothing of the login screen (no `GREETD_SOCK`, `WAYLAND_*`, `LIMEN_*`, no `XDG_SESSION_CLASS`); when it ended greetd started the login screen again; when the login screen was killed (SIGABRT) greetd exited with `check_children: greeter exited without creating a session`. What it cannot show: VTs, logind, DRM, the real PAM stack.
- greetd's own parser read the shipped configuration, `prepare.sh`'s and `trial.sh`'s (`greetd --config FILE` as a user prints the configuration and stops at the PAM check).
- victi-greeter's unit tests and end-to-end tests (fake greetd, headless limen at `main`, lavapipe), clippy, fmt. With the installed limen 0.2.3 instead, 10 of the 13 end-to-end tests pass; the three of the wrapper fail only because 0.2.3's debug state has no `clients` list yet (limen `1fd37d9`), which those tests read to prove that the greeter is limen's only client; the real-greetd test above passes with 0.2.3.
- Every script with `--dry-run` as the test account; `shellcheck -s sh` clean; `bash --posix -n`.
- `systemd-run` with every property the trial uses (`--user`, a sleep).

## The procedure

Roles: **C** is the administrator (root, over ssh; runs the scripts, reads logs). **O** is the person at the machine (looks at the monitors, types their password, says what they saw). One person can be both, with a second machine for the ssh shell. Expected output is abbreviated. Any step can be stopped; each says how to go back.

### 0. Build the greeter (C, as an ordinary user, no root)

Use the packaged victi-greeter (victi-session's `just install`, or the Arch package) where it is installed; `stage.sh` is for a build that is not packaged. To build one, in a checkout where `scaena`, `limen-protocols`, `victi-config` and `victi-shell` sit side by side:

```
cd victi-shell/greeter && cargo build --release
./target/release/victi-greeter --help | grep -- --login-shell     # must print the option
```

Back: nothing to undo.

### 1. check.sh (C)

```
/root/victi-greetd-kit/check.sh --trial-vt 8
```

Expected on the first machine: `nvidia_drm modeset=Y fbdev=Y`, `display-manager.service -> .../sddm.service`, the running session on tty7 (`NAME user wayland active 7 sddm`), gettys on tty2..5, tty8..12 free, `seatd ... active=inactive`, limen with `kiosk`, `backend-drm`, `drm-keep-frame`, and `MISSING:` greetd, its PAM file, the user `greeter`, `/var/lib/victi-greeter`, `/etc/greetd/config.toml`, victi-greeter-session, more than one layout. Note the VT the maintainer's session is on (7): that is the way back.

### 2. Install greetd (C)

```
pacman -S --needed greetd          # pulls greetd-agreety; makes the user greeter (sysusers hook)
```

Expected: two packages installed; `getent passwd greeter` → `greeter:x:NNN:NNN:greetd greeter user:/:/bin/bash`. greetd is not enabled by the package (`systemctl is-enabled greetd` → `disabled`). Back: `pacman -Rns greetd greetd-agreety` (the user stays; harmless).

### 3. stage.sh (C)

```
/root/victi-greetd-kit/stage.sh --dry-run /path/to/stage
/root/victi-greetd-kit/stage.sh /path/to/stage
```

(or a checkout: `stage.sh --revision "victi-shell ..." /path/to/victi-shell`). Expected: `install` lines into `/opt/victi-greeter`, `wrote /opt/victi-greeter/REVISION: victi-shell ...`, `victi-greeter 0.1.0`. Back: `stage.sh --remove`.

### 4. prepare.sh (C)

Take the keyboard and monitors from the person's `~/.config/victi/limen.toml` (in the example below: two layouts with `options = "grp:alt_shift_toggle"`, `HDMI-A-1` at 0,0 `primary = true`, `DP-1` at 1920,0; add `mode=...` where their file has one; if their file has more that matters for the screen, such as `[render] gpu`, give a trimmed copy with `--limen-toml` instead). Their `~/.config/victi/victi.toml` may be given with `--victi-toml` for the same look.

```
/root/victi-greetd-kit/prepare.sh --dry-run --prefix /opt/victi-greeter --layout us,de --options grp:alt_shift_toggle \
    --output HDMI-A-1:0,0:primary --output DP-1:1920,0      # read what it would write
/root/victi-greetd-kit/prepare.sh --prefix /opt/victi-greeter --layout us,de --options grp:alt_shift_toggle \
    --output HDMI-A-1:0,0:primary --output DP-1:1920,0
/root/victi-greetd-kit/check.sh --trial-vt 8                # READY
```

Expected: `ok: limen.toml passes victi-config check`, the diff of `/etc/greetd/config.toml` against greetd's own (agreety; kept as `config.toml.orig`), the new `/etc/victi/limen.toml`, `install -d -o greeter ... /var/lib/victi-greeter` and `.../cache`, `Not done here (on purpose): greetd is not enabled, SDDM is untouched`. Then `check.sh` says `READY`. Back: `mv /etc/greetd/config.toml.orig /etc/greetd/config.toml; rm -r /etc/victi /var/lib/victi-greeter`.

### 5. The trial with the stub session (C and O) — SDDM keeps running

Tell O first: the screen will switch to the login screen on VT 8; **Ctrl+Alt+F7 brings their desktop back at any time**; the only session offered is "Trial session", which logs what it got, shows "the login worked" for 5 s on the screen, and returns to the login screen; their desktop on VT 7 keeps running.

```
/root/victi-greetd-kit/trial.sh 8 240
```

Expected: `run: systemd-run --unit=victi-greetd-trial-watchdog ...`, `run: systemd-run --unit=victi-greetd-trial ...`, `run: chvt 8`, then a line every 15 s or when something changes: `t+Ns: greetd=active restarts=0 VT=8`. At the end (240 s, or `trial.sh --stop` from another ssh shell, or greetd failing for good): `run: chvt 7`, `active VT now: 7`, `collected into /var/log/victi-greetd-trial/DATE`, and `summary.txt` printed. If the script's ssh drops, the watchdog stops the trial and switches back 30 s after the end anyway; `trial.sh --stop` collects.

O does, while C reads `journalctl -f -t victi-greeter -t greetd-session -u victi-greetd-trial` in another shell: checklist items T1 to T10 below. Back: Ctrl+Alt+F7 (O), `trial.sh --stop` (C).

### 6. Optional: the trial with the real sessions (C and O)

Only if O agrees to log out of their desktop first (SDDM then shows its own login screen on its VT). Then:

```
/root/victi-greetd-kit/trial.sh --real-sessions 8 900
```

O logs into VictiDE on the trial's login screen, works a minute, logs out (the trial's login screen comes back), tries Plasma the same way. **O must log out before the time is up**: stopping the trial ends a session that still runs (greetd sends it SIGTERM). Checklist items S1 to S6 below. Back: Ctrl+Alt+F<SDDM's VT>, `trial.sh --stop`.

### 7. The switch (C and O)

O saves their work. Two ways:

- O logs out of their desktop, then `switch.sh to-greetd` (it refuses while a graphical session is active; exit 3 says so), or
- `switch.sh to-greetd --at-next-boot`, then O reboots.

Expected now-switch: `run: systemctl disable sddm.service`, `run: systemctl enable --force greetd.service`, `run: timeout 40 systemctl stop sddm.service`, `run: systemctl start greetd.service`, `greetd is active`, `the login screen is shown (victi-greeter said 'shown' after N s)`, and `after: display-manager.service -> .../greetd.service`. Then checklist items B1 to B14.

Back, at any moment: `switch.sh to-sddm` (over ssh; with a session running it switches at the next boot unless `--now-and-end-sessions`), or at the machine: Ctrl+Alt+F2, log in, `sudo /root/victi-greetd-kit/switch.sh to-sddm --now-and-end-sessions` (or by hand: `systemctl disable greetd; systemctl enable --force sddm; systemctl stop greetd; systemctl start sddm`). Everything off again: `switch.sh to-sddm`, `stage.sh --remove`, `pacman -Rns greetd greetd-agreety`, `rm -r /etc/victi /var/lib/victi-greeter /etc/greetd` (pacman leaves `config.toml.pacsave`).

## The live checklist

What only the machine can show. O does and looks; C reads (`J` = `journalctl -b -o short-precise`; in the trial add `-u victi-greetd-trial`, after the switch `-u greetd`). Items marked (README n) are the greeter README's checklist item n.

**In the trial (step 5):**

| # | O does / looks at | C reads | Passes when |
|---|---|---|---|
| T1 | the switch to VT 8: the login screen on both monitors, the card with the clock and bar on HDMI-A-1 (primary), no logo; nothing of a console in between? | `J -t victi-greeter`: `kiosk: limen runs victi-greeter`, `sockets closed: ...`, `shown`; limen: `session opened ... active=true`, `output configured` for HDMI-A-1 and DP-1, `keymap layout="us,ru" ... source="limen.toml"`, `NO INPUT DEVICE` absent (README 1) | both monitors drawn, `shown` |
| T2 | moves the pointer to DP-1 and back: the card follows | `focus`/`form` lines | the card moves (README 9) |
| T3 | keyboard only: the first trial with nothing remembered: their name picked from wtmp (`last login from /var/log/wtmp`), the password field at once; Escape: the list, their name selected; Down/Up, Enter on their name; the password field; Caps Lock on: it says so | `last login from`, `phase prompt` | no choosing to get to the password (README 2, 6) |
| T4 | "Other user…", types a few letters, Alt+Shift, a few letters of the second layout: they appear as typed (an open field); the layout button on the bar switches too; Escape back | `layout ...` lines | the second layout's letters appear; nothing typed in the log (README 2, 13) |
| T5 | a wrong password once | `phase failed`, `cancel_session`, `create_session` | "Wrong password", the field empty, the next try works (README 3) |
| T6 | their password (with a letter of the second layout if it has one) | `start_session`, `started`, `session next`; `J -t greetd-session`: `trial session: ... XDG_SESSION_TYPE=wayland`, `logind Class=user`, `Type=wayland`, `VTNr=8`, `Seat=seat0`, `Service=greetd`, `from the login screen: nothing`, `PATH=` with the person's own additions (login shell) | "the login worked" on the screen, then the login screen again within ~6 s; what was on the screen between the login screen and that text (README 4) |
| T7 | Ctrl+Alt+F7 to their desktop and Ctrl+Alt+F8 back, twice, also while typing | limen: `session paused`/`session active`, no `NO INPUT DEVICE`; their desktop survives | the login screen back with keys working, the typed field kept (README 8) |
| T8 | (C) `pkill -ABRT -u greeter -x victi-greeter` | `J -t victi-greeter`: `limen exited (exit status: 134)`; `J -u victi-greetd-trial`: `greeter exited without creating a session`, then a new start; `systemctl show -p NRestarts victi-greetd-trial` grows | the login screen comes back within a few seconds; O says what showed in between (README 12) |
| T9 | (C) `pkill -KILL -u greeter -x limen` | as T8 | the login screen comes back |
| T9b | after T6, and again after a second `trial.sh` | `J -t victi-greeter`: `create_session` before any key, `phase prompt` | the login screen comes back at their password, "Trial session" on the bar; "Other users" (the button) goes to the list |
| T9c | (only if O has logged into a new VictiDE session since the upgrade) the backdrop | `wallpaper picture` | their desktop's wallpaper behind the card, under a veil; the gradient for another person picked |
| T10 | (C) afterwards | `J -t victi-greeter -t greetd-session -u victi-greetd-trial`, saved to a file O searches for their password themselves; C looks for user names: none in the login screen's lines | (README 11) |

**With the real sessions (step 6) or after the switch (step 7):**

| # | O does / looks at | C reads | Passes when |
|---|---|---|---|
| S1 / B1 | logs into VictiDE | `J -t greetd-session`: victi-session's lines; the session's limen: `taking the pipe over without a modeset` (or a modeset), the greeter's limen: no `the monitor goes dark` | the desktop within a second or two; what showed in between: the login screen's last frame, the empty console, black, and for how long (README 4; limen docs/drm.md checklist 4) |
| S2 / B2 | in the session: `loginctl show-session $XDG_SESSION_ID -p Type -p Class -p Desktop -p VTNr -p Service` | | `Type=wayland`, `Class=user`, `Desktop=victi`, `Service=greetd` |
| S3 / B3 | in the session: `tr '\0' '\n' < /proc/$(pgrep -u "$USER" -x limen)/environ`, read for `GREETD`, `victi-greeter`, `LIBSEAT_BACKEND`, `XDG_CACHE_HOME=/var/lib/victi-greeter` | | none of them (README 4) |
| S4 / B4 | in the session: `echo $PATH`, a program from `~/.local/bin` from the launcher | | the same PATH as under SDDM (login shell) |
| S5 / B5 | logs out | `J -u greetd` | the login screen comes back (README 4) |
| S6 / B6 | logs into another installed desktop, logs out | | each starts; Plasma, for one, may ask for the KWallet password (greetd's PAM has no pam_kwallet5) (README 5) |
| B7 | locks VictiDE and unlocks it; then, only if O agrees and nothing is unsaved: locks again and C runs `pkill -TERM -u NAME -x limen` | victi-session: it ends the login session (locked exit) | the lock as under SDDM; after the kill the login screen, never an open desktop (docs/session.md) |
| B8 | reboot | `J -b -t victi-greeter`: `shown` | the login screen after boot with no console in between other than the boot's; their name picked and VictiDE chosen (remembered) (README 1, 6) |
| B9 | the accessibility menu: high contrast, large text; reboot | | remembered (README 6) |
| B10 | restart and power off buttons (each asks first); suspend, then wake | `J -u systemd-logind` | each works; the login screen after resume (README 7) |
| B11 | unplug DP-1 while the login screen is up, plug it back | limen: `monitor disconnected`/`connected` | HDMI-A-1 keeps its picture; DP-1 comes back (README 9) |
| B12 | (C) README 12 again with greetd.service: `pkill -ABRT -u greeter -x victi-greeter`; then `chmod -x /opt/victi-greeter/bin/victi-greeter` (**put it back**: `chmod +x`) | `systemctl status greetd`: after 5 starts in 30 s `start-limit-hit` | the empty console, never a shell; Ctrl+Alt+F2 has a login; `chmod +x`, `systemctl reset-failed greetd; systemctl start greetd` brings the login screen back |
| B13 | (C) `ls -la /run/user/$(id -u greeter)` while the login screen is up | | only `victi-greeter-session.*` (0700, no socket inside) and the user manager's own files (`bus`, `systemd/`) (README 1) |
| B14 | with fprintd or a second factor, if ever set up | | messages shown, questions answered (README 10) |
| B15 | their desktop's wallpaper on the login screen and the lock; `[wallpaper] login_screen = false` in Settings, log out | `ls -la /var/lib/victi-greeter-public/` (root): `drwx-wS--T root greeter`, their `UID/` `drwxr-s---`; after the switch off it is gone | the wallpaper behind the card; after the switch, the gradient (greeter README "Wallpapers") |

**If Xid 13 comes again** (C watches `journalctl -k -f | grep -E 'NVRM|Xid'` as root through every part; run `trial.sh` once for each row, the command changed with `--config FILE`, a copy of `/etc/greetd/config.toml` with the change, or with `prepare.sh` writing it):

| # | Change in the login screen's command | Passes when |
|---|---|---|
| G1 | none: two minutes; O moves the pointer to DP-1 and back, types, opens the session menu, waits | note whether Xid 13 comes and what was done just before it (`J -t victi-greeter -o short-precise` and `journalctl -k -o short-precise` side by side) |
| G2 | `--plain-backdrop` after `--` | no Xid: the backdrop's shader (`greeter/backdrop.wgsl`) |
| G3 | `--no-glass` | no Xid: the card's glass |
| G4 | `/usr/bin/env PLEAMAR_NO_DITHER=1 ...` (and then `PLEAMAR_NO_MATERIALS=1`, `PLEAMAR_NO_LENS=1`, one at a time) | no Xid: the dithering in every element / the glass drawn by limen / the bent glass |
| G5 | G2 and G3 together, with `PLEAMAR_NO_DITHER=1` | an Xid still: text, pictures or plain shapes, or the driver: collect `nvidia-bug-report.sh` |

What C collects after each part: the trial's directory (`/var/log/victi-greetd-trial/DATE`: `summary.txt` first, then `greeter.log`, `greetd.log`, `sessions.log`, `logind.log`, `kernel.log`); after the switch `J -t victi-greeter -t greetd-session -u greetd -u systemd-logind > ...` and `journalctl -k -b`. What O says: what each monitor showed at each hand-over (login screen → session, session → login screen, crash → login screen) and for how long, and anything that looked wrong.
