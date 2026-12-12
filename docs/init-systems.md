# Init systems and login managers

VictiDE runs on systems with systemd and on systems without it: Void Linux
(runit, with elogind or seatd), and in the same way Artix, Gentoo, Alpine and
others with OpenRC, s6 or dinit. This document says how: one rule, one crate
that holds every call to the init system and the login manager, the backends
of that crate, and what a package for a system without systemd ships.

## The rule

**No part of VictiDE talks to the init system, the service manager or the
login manager directly.** Every such need goes through the crate
`victi-init`:

```
the part's code  →  victi-init (chooses the calls for this system)  →  the call
```

So no part runs `systemctl`, `loginctl`, `systemd-run` or `busctl`, names
`org.freedesktop.login1` or `org.freedesktop.systemd1`, or links
libsystemd. The crate is the one place that knows units, targets, D-Bus
names, the command lines of each system and what to do when something is
missing. That is better for systemd systems too: the knowledge is in one
place, the decisions are tested, and a part's tests can use the crate's
`fake` backend instead of a system's services.

`just check` in victi-session enforces the rule (`build/check-init-calls.sh`,
below).

## What the parts need: the inventory

Counted on the mains of 2026-12-12, code and data only (documentation that
describes systemd is not counted). "Absent" is what happened before this
work on a system without the service.

| Need | Where | Absent |
|---|---|---|
| Session environment into the user manager (`systemctl --user import-environment`, `unset-environment`) | victi-session `launcher/src/session.rs` | "systemctl not found" line; nothing imported |
| Session environment into D-Bus activation (`dbus-update-activation-environment`) | victi-session `launcher/src/session.rs` | works (the tool is dbus's, not systemd's) |
| User services bound to the session, XDG autostart (`systemctl --user start/stop victi-session.target`; the target pulls `graphical-session.target` and `xdg-desktop-autostart.target`) | victi-session `launcher/src/session.rs`, `data/systemd/victi-session.target` | no autostart at all, no session-bound user services |
| The portal as a user unit (`victi-portal.service`, `Type=dbus`; D-Bus file with `SystemdService=`) | victi-portal `data/` | the launcher starts the portal; dbus-daemon activates it with `Exec=` |
| A session bus (the user manager's `$XDG_RUNTIME_DIR/bus`) | every part that uses D-Bus | none unless something starts one: the portal is not started, the tray, notifications and Settings' D-Bus pages are dead |
| Ending the login session when limen stops while locked (`loginctl terminate-session`), finding it without `XDG_SESSION_ID` (`busctl … GetSessionByPID`) | victi-session `launcher/src/session.rs` | "not found" lines; the console is left logged in |
| Power: `CanSuspend`, `CanHibernate`, `CanReboot`, `CanPowerOff`, `Suspend`, … (`interactive` true) and `ListInhibitors` | victi-shell `supervisor/src/power.rs` | the session menu says why and offers no power actions |
| Power at the login screen (`yes` only, `interactive` false) | victi-shell `greeter/src/power.rs` | no buttons, one line |
| Power and logout from scenes (`systemctl suspend/reboot/poweroff`, `loginctl lock-session/terminate-session/terminate-user`) | scaena `src/platform/system.rs` | the scene's call fails ("No such file") |
| `LockedHint`: set by the lock, read by the portal (every capture refused while locked) and by the polkit dialog | victi-shell `lock/src/logind.rs`, `supervisor/src/polkit.rs`; victi-portal `src/lock.rs` | one line each; the portal answers as if unlocked |
| The session's `Lock` and `Unlock` signals | victi-shell `lock/src/logind.rs` | one line; `loginctl lock-session` does not lock |
| Lock before sleep: a delay inhibitor on `sleep` and `PrepareForSleep` | victi-shell `lock/src/sleep.rs` | one line; the screen is not locked before the system sleeps |
| Inhibitors taken for applications (`sleep`, `idle`, mode `block`) | victi-portal `src/inhibit.rs` (Inhibit portal, `org.freedesktop.ScreenSaver`, `org.freedesktop.PowerManagement.Inhibit`) | one line; only the Wayland idle inhibitor is held |
| The polkit agent's subject (`unix-session` of `XDG_SESSION_ID`, else `GetSessionByPID`) | scaena `src/platform/polkit.rs` | the agent is not registered, one line |
| Applications launched in a scope of their own (`systemd-run --user --scope`) | scaena `src/platform/desktop.rs` | launched plainly (already checked at run time) |
| Hints that name a command to start a system service (`systemctl enable --now bluetooth`, `NetworkManager`) | victi-settings `src/bluetooth.rs`, `src/network.rs` | a command that does not exist |
| Seat and devices (libseat: logind, elogind or seatd, chosen by libseat at run time), `libudev` | limen `src/backend/drm/` | works: libseat and eudev's libudev serve every system |
| Login screen: `systemd-cat` for its log, `LIBSEAT_BACKEND=logind`, `sysusers.d` and `tmpfiles.d` files | victi-shell `greeter/data/` | the example greetd configuration does not start (`systemd-cat` missing); the user and directories are made by the distribution's own means |
| Packages: `systemd`, `systemd-libs` in `depends` | victi-session `packaging/aur/` | an Arch matter only (below) |

Not used anywhere: `sd_notify` and watchdogs, socket activation, timers,
the journal's API (the parts write to standard error, which the service
manager or display manager keeps), the idle hint and `IdleAction` (idleness
is the compositor's), lingering, udev rules.

Mentions that are not calls and stay (each listed in the check's exception
file with its reason): victi-session's `compat/hypr` reads Hyprland
configurations and recognises `systemctl poweroff` and the like as orders
for VictiDE's session (it never runs them); the patches of the Vitreus look
replace such calls of that shell; process names in victi-shell's
`supervisor/src/quit.rs` (`systemd` is never signalled; `systemd-run` is a
wrapper to look through); victi-config's list of wrappers a plugin may not
run; test fakes of logind (`fake_logind.py`, `fake_login1.py`,
`tests/common/logind.rs`) and fake `loginctl`/`systemctl` programs; limen's
diagnostic script `tools/drm-first-run.sh`; packaging for systemd
distributions (the Arch recipes and scripts, the Fedora and Nix notes, the
units themselves).

## Where the crate lives

`victi-init` is a crate of its own in the **victi-config** repository
(`victi-config/init/`). victi-config is the repository the parts already
share: limen, metator, victi-shell, victi-portal, victi-settings and
victi-session's `look` depend on it, and it depends on none of them, so no
dependency cycle can arise and no tenth repository is needed. It is a
separate crate, not a module of `victi-config`, because the settings crate
must stay free of D-Bus, and because two users that do not use the settings
crate need it: scaena and the session launcher.

Its licence is **MIT** (its own `LICENSE`), not the GPL of the rest of the
repository: scaena is BSD-3-Clause and compiles it in, as it compiles in
the MIT-licensed limen-protocols.

Features, so that each part pays only for what it uses:

- no features: the detection, the session services, environment export,
  ending a login session, the power commands for scenes, application
  scopes and service hints. Standard library and `libc` only. The session
  launcher, which depends on nothing else, uses only this.
- `login1`: the login manager over D-Bus, with `zbus` 5, the D-Bus crate
  every part already uses (the same version and default features, so
  nothing new is built). Blocking types for victi-shell and scaena, which
  use `zbus::blocking`, and async types for victi-portal, which uses
  `zbus` on `async-io`.

## Detection, at run time

One build serves every system: nothing is decided at build time.

1. `VICTI_INIT`, if set and not `auto`: `systemd`, `elogind`, `seatd` or
   `fake`. For debugging and tests; an unknown value is said in one line
   and ignored. `victi-session --init NAME` sets it for every part of the
   session.
2. The service manager: **systemd** when `/run/systemd/system` is a
   directory (systemd is running as the init system; the check
   `sd_booted(3)` makes). Otherwise the launcher is the session's only
   supervisor (**built-in**).
3. The login manager: **login1** unless the backend is `seatd`. systemd-logind
   and elogind serve the same D-Bus interface, so one implementation serves
   both; whether one answers is found out by asking it, the first time a
   part needs it. When none answers (no system bus, nobody owns
   `org.freedesktop.login1`), every capability that needs it is **not
   available**, with the reason, said once by the part.

So the backend is `systemd` (systemd as init: the user manager and logind),
`elogind` (another init: the built-in supervisor and elogind) or `seatd`
(another init, no login manager: forced with `VICTI_INIT=seatd`, and what
`elogind` becomes when nobody answers on the system bus). `fake` is for
tests.

## The API

Capabilities, not systemd's concepts. Errors say what is not available and
why, in a sentence a person can act on; a capability that is missing is
never a silent no-op.

```rust
// Detection
pub enum Backend { Systemd, Elogind, Seatd, Fake }
pub struct System { pub backend: Backend, /* why it was chosen */ }
impl System {
    pub fn detect() -> System;               // VICTI_INIT, then the probes
    pub fn has_service_manager(&self) -> bool;
    pub fn has_login_manager(&self) -> bool; // false: seatd
}

// How a command is run: the caller's way (its environment, timeout, log).
pub trait Run {
    fn run(&self, program: &str, args: &[&str]) -> bool;
    fn output(&self, program: &str, args: &[&str]) -> Option<String>;
}

// The services of the session beside VictiDE's own parts (victi-session).
pub struct SessionServices { /* backend */ }
impl SessionServices {
    pub fn new(system: &System) -> Self;
    /// The session's variables to the service manager and D-Bus activation.
    pub fn export_environment(&mut self, run: &dyn Run, names: &[&str]);
    /// Session-bound user services and XDG autostart.
    pub fn start(&mut self, run: &dyn Run, env: &[(String, String)]) -> bool;
    pub fn stop(&mut self, run: &dyn Run, grace: Duration);
    /// Takes the exported variables back out at the end.
    pub fn withdraw_environment(&mut self, run: &dyn Run);
    /// Whether the launcher has to provide a session bus itself.
    pub fn needs_own_bus(&self) -> bool;
}

// The login session (victi-session's locked exit).
pub fn end_login_session(system: &System, run: &dyn Run, id: &str) -> Result<(), Error>;
pub fn login_session_of_pid(system: &System, run: &dyn Run, pid: u32) -> Option<String>;

// Scenes' session commands (scaena): what to run for an action.
pub enum Action { Lock, Logout, Suspend, Hibernate, Reboot, PowerOff }
pub fn action_command(system: &System, action: Action, session: Option<&str>, user: &str)
    -> Result<Vec<String>, Error>;

// Application scopes (scaena): the words to put before a launch.
pub fn app_scope(system: &System, app_id: &str, name: &str) -> Vec<String>;

// A sentence telling how to start a system service on this system.
pub fn enable_service_hint(service: Service) -> String;

// With feature `login1`, blocking (zbus::blocking) ...
pub enum Bus { System, Address(String) }
pub struct Power;        // can(Action) -> Ability, request(Action, interactive), inhibitors()
pub struct Inhibitor;    // take(What, who, why, Mode) -> Inhibition (drop releases)
pub struct Sleep;        // subscribe() -> events of "going to sleep" and "back"
pub struct LoginSession; // find(Which), id(), locked_hint(), set_locked_hint(), lock_requests()
// ... and async (zbus on async-io) for victi-portal
pub mod nonblocking { pub struct LoginSession; pub async fn inhibit(...); }

pub enum Ability { Yes, Challenge, No, NotApplicable, Other(String) }
pub enum Error {
    NotAvailable(&'static str), // the backend has no such capability (seatd)
    NoBus(String),              // the system bus cannot be reached
    Call(CallError),            // the login manager answered with an error
}
```

Every `login1` type has a constructor for its fake, used by the parts' unit
tests (`Power::fake(...)`, `LoginSession::fake(...)`), and the D-Bus
implementations are tested against the fake logind services the parts'
end-to-end tests already run on private buses.

The blocking types run calls on the caller's thread, as the parts did; the
parts keep their own threads around them where a slow bus must not hold a
screen (the lock's hint thread, the greeter's power thread). The async
types are for an executor on `async-io`, as victi-portal's.

## The backends

| Capability | systemd | elogind | seatd | fake |
|---|---|---|---|---|
| VictiDE's own parts, started in order and kept alive (restart with back-off, the lock rule) | the launcher | the launcher | the launcher | the launcher (tests) |
| Session bus | the user manager's | the launcher starts one (`dbus-run-session`) when none answers | the same | — |
| Environment export | `systemctl --user import-environment`, `dbus-update-activation-environment` | `dbus-update-activation-environment` | the same | recorded |
| Session-bound user services | `victi-session.target` (`graphical-session.target`) | the launcher's XDG autostart | the same | recorded |
| XDG autostart | `systemd-xdg-autostart-generator` | the launcher: `~/.config/autostart`, `/etc/xdg/autostart` (`OnlyShowIn`, `NotShowIn`, `Hidden`, `TryExec`), started once, stopped with the session | the same | recorded |
| Application scopes | `systemd-run --user --scope` | none: `setsid` | none | none |
| Power (can, request, inhibitors) | logind | elogind | not available | scripted |
| Scenes' session commands | `systemctl suspend/reboot/poweroff`, `loginctl lock-session/terminate-…` | `loginctl suspend/hibernate/reboot/poweroff/lock-session/terminate-…` (elogind's `loginctl`) | lock and logout through VictiDE; power not available | recorded |
| Inhibitors | logind | elogind | not available | in memory |
| Lock before sleep | logind's delay inhibitor | elogind's | not available | scripted |
| `LockedHint`, `Lock` signal | logind | elogind | not available: the portal cannot tell a locked session | scripted |
| Ending the login session after a locked exit | `loginctl terminate-session` | the same (elogind's) | not available (start the session with `exec`) | recorded |
| Finding the login session without `XDG_SESSION_ID` | `busctl` | `busctl`, else `dbus-send` | not available | scripted |
| polkit agent | `unix-session` | `unix-session` | not registered: polkit has no session to tie it to | — |
| Hint to start a system service | `systemctl enable --now NAME` | runit `ln -s /etc/sv/NAME /var/service`; OpenRC `rc-update add NAME`; dinit `dinitctl enable NAME`; s6 `s6-rc -u change NAME`; else in words | the same | — |
| Seat and devices (limen) | libseat (logind) | libseat (elogind) | libseat (seatd) | — |

VictiDE supervises only its own session's parts (and, without a user
manager, the session's autostart). The system's services it needs are the
distribution's and are started by its init system: dbus, elogind or seatd,
polkitd, greetd (if used), NetworkManager, bluetoothd, PipeWire's session
(under runit typically through XDG autostart, which the launcher then
runs).

On a systemd system nothing changes: the launcher runs the same commands in
the same order with the same lines in its log, the parts make the same
D-Bus calls and say the same lines when something is missing, and the user
units stay.

## The check

`build/check-init-calls.sh`, run by `just check` (and on its own: `just
check-init-calls`), searches every repository of the working set for
`systemctl`, `loginctl`, `systemd-run`, `busctl`, `org.freedesktop.login1`,
`org.freedesktop.systemd1` in code, data and scripts, and for crates that
link libsystemd in every `Cargo.lock`. It fails on any hit outside
`victi-config/init/` and outside the exceptions in
`build/init-calls.allow`, each a path with the reason it is allowed (the
list above). Documentation (`*.md`) is not searched.

## Adding a backend

1. A variant of `Backend`, its name for `VICTI_INIT`, and where it fits in
   the probes (`detect.rs`), with a unit test of the probe.
2. For each capability (a `match` on the backend in each module of the
   crate): its calls, or `Error::NotAvailable` with the sentence saying
   what is missing. The compiler lists every place.
3. Its row in the table above, and its facts for packagers below.

## For packagers of systems without systemd

What a package for Void Linux (and alike) needs, from VictiDE's side:

- **Dependencies.** Instead of `systemd`/`systemd-libs`: `dbus` (the
  system bus and `dbus-run-session`, `dbus-update-activation-environment`),
  `elogind` (recommended; power, lock before sleep, the lock hint, polkit)
  or `seatd` (the seat only: the capabilities above that need a login
  manager are not available, and the parts say so), `libseat`, `eudev`'s
  `libudev`, `polkit`, `pam`. limen links `libudev` and `libseat` only; no
  part links libsystemd.
- **Session bus.** No `systemd --user` means no user bus. The launcher
  starts one when none answers (it runs itself again under
  `dbus-run-session`), so the plain session entry `victi.desktop`
  (`Exec=victi-session`) is the right one; nothing else is needed.
- **`XDG_RUNTIME_DIR`.** elogind's `pam_elogind` makes it. With seatd alone
  it must come from PAM (`pam_rundir`, or `dumb_runtime_dir`); the launcher
  needs it.
- **Do not ship** `/usr/lib/systemd/user/victi-session.target` and
  `victi-portal.service`: nothing reads them. Keep
  `/usr/share/dbus-1/services/org.freedesktop.impl.portal.desktop.victi.service`
  (dbus-daemon ignores its `SystemdService=` line and uses `Exec=`).
- **Login screen.** The example `greeter/data/greetd-config.toml` uses
  `systemd-cat`; on runit, drop it (greetd's service log, or `svlogd`,
  keeps the output) and keep `LIBSEAT_BACKEND=logind` with elogind, or use
  `LIBSEAT_BACKEND=seatd` with seatd alone. The greeter user and
  `/var/lib/victi-greeter{,/cache}` (0700 greeter), and
  `/var/lib/victi-greeter-public` (3733 root:greeter) are what the
  `sysusers.d` and `tmpfiles.d` files say; make them with the
  distribution's own means (xbps-src: `system_accounts`, `make_dirs`).
- **Autostart.** The launcher runs `~/.config/autostart` and
  `/etc/xdg/autostart` itself; a distribution's PipeWire autostart entry
  (`/etc/xdg/autostart/pipewire.desktop`) then starts with the session.
- **Debugging.** `victi-session --init seatd` (or `VICTI_INIT=seatd`)
  shows what a system without a login manager gets; every part's log says
  which backend it uses when it first needs one.
