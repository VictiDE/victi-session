//! Command line and environment: what to start, with which binaries, and how
//! hard to try restarting it.

use std::{path::PathBuf, time::Duration};

use crate::keyring::{self, Keyring};

pub const USAGE: &str = "\
usage: victi-session [options]
       victi-session --version [--all]

Starts the VictiDE session: limen, then metator, victi-shell, victi-lock --daemon
and victi-portal (screen casts, screenshots and the Settings portal), keeps them
running, and starts the session's services: victi-session.target in the
systemd user manager, or without one the XDG autostart entries itself. The
session ends when limen exits or when victi-session gets SIGTERM, SIGINT or
SIGHUP.

The shell is handed a descriptor of its own (victi-shell --lock-word-fd N), on
which the launcher says `locked` or `unlocked` as the compositor and the lock
program it started tell it; the shell takes an unlock from nothing else.

Programs. Each is found as: the option, else the environment variable in
brackets, else the program of that name next to this launcher, else its name
on PATH, else (victi-portal) PREFIX/lib/victi-portal, else, with --dev, the
release build in the source tree. A part that is not found is skipped (limen
is required). The parts get a PATH that starts with links to these programs
($XDG_RUNTIME_DIR/victi-session-SOCKET/bin), so key bindings that name them
run the session's own:
  --limen PATH                 [VICTI_LIMEN]
  --metator PATH               [VICTI_METATOR]
  --shell PATH                 [VICTI_SHELL]   the shell's supervisor, victi-shell
  --lock PATH                  [VICTI_LOCK]    the screen lock, victi-lock
  --portal PATH                [VICTI_PORTAL]  started only if a session bus exists
  --scaena PATH                [VICTI_SCAENA]  passed on to the shell
  --dev                        also look in a source tree: the repositories side by
                               side (limen/, metator/, ... with target/release), found
                               above this binary or named by VICTI_DEV_ROOT

Session:
  --backend headless|drm|nested  limen's backend (default: nested when WAYLAND_DISPLAY
                                 is set, else drm)                   [VICTI_BACKEND]
  --socket NAME                  limen's Wayland socket in $XDG_RUNTIME_DIR, or an
                                 absolute path (default: wayland-victi) [VICTI_SOCKET]
  --no-launcher-channel          start limen without the launcher channel even if it
                                 takes --launcher-fd (by default it is used whenever
                                 `limen --help` names it): then any program may lock the
                                 session and limen binds a window-manager socket
  --wm-socket NAME               without the channel: the window manager's socket
                                 (default: SOCKET-wm)
  --on-locked-exit auto|end-login-session|return
                                 when limen stops while the session is locked (its exit
                                 status 3, or a crash while the lock was held): end the
                                 login session ($XDG_SESSION_ID, or without it the
                                 session the login manager says the launcher is in,
                                 through logind or elogind) so that no logged-in console
                                 is left behind, or just return; auto ends it with the
                                 drm backend and returns otherwise (default: auto)
  --size WxH                     output size, passed to limen when given
  --limen-arg ARG                one more argument for limen (repeatable), for
                                 example --limen-arg --drm-connector --limen-arg DP-1
                                 (tests pass --debug-socket this way, in a private
                                 directory; the launcher itself never does)
  --scenes DIR                   the shell's scenes: bar/, lib/, wm/, lock/, ...: passed to
                                 the shell, and every part gets it as VICTI_SCENES
                                 (metator draws its frames with DIR/wm, the lock shows
                                 DIR/lock) (default: PREFIX/share/victi/scenes, else
                                 /usr/share/victi/scenes, else with --dev the
                                 victi-shell checkout)                 [VICTI_SCENES]
  --config-dir DIR               passed to limen, metator, the shell, the lock and the
                                 portal                              [VICTI_CONFIG_DIR]
  --lock-idle-after SECONDS      passed to the lock daemon as --idle-after (default:
                                 the lock's own, [lock] idle_after of shell.toml, else
                                 300)                          [VICTI_LOCK_IDLE_AFTER]
  --lock-arg ARG                 one more argument for victi-lock (repeatable), for
                                 example --lock-arg --pam-service --lock-arg login (the
                                 lock reads [lock] of shell.toml itself: pam_service,
                                 idle_after, lock_before_sleep; its options win)
  --only a,b,c                   start only these parts: limen, metator, shell, lock,
                                 portal
  --no-xwayland                  do not ask limen to serve X11 programs (by default limen
                                 gets --xwayland, starts xwayland-satellite unless its
                                 limen.toml says [xwayland] enabled = false, and prints
                                 DISPLAY=:N, which the parts and the user manager get)
  --no-env-import                do not touch the user manager or the D-Bus activation
                                 environment: no environment import, no
                                 victi-session.target or autostart, no session bus of
                                 its own and no keyring
  --init auto|systemd|elogind|seatd|fake
                                 how the system's init and login manager are reached,
                                 for every part of the session (default: auto: systemd
                                 when it is the init system, else the session's own
                                 supervision with elogind if it answers)  [VICTI_INIT]
  --keyring gnome|kwallet|none   the password store (Secret Service) the session starts
                                 once PAM has opened it with the login password: gnome
                                 runs gnome-keyring-daemon --start (the daemon PAM's
                                 pam_gnome_keyring started, its components and
                                 GNOME_KEYRING_CONTROL into the session); kwallet runs
                                 kwallet-pam's pam_kwallet_init; none leaves it to the
                                 programs (default: gnome)           [VICTI_KEYRING]
  --keyring-components LIST      GNOME Keyring's components, of secrets, pkcs11, ssh
                                 (ssh: SSH_AUTH_SOCK from the daemon, or gcr's agent
                                 socket) (default: secrets)  [VICTI_KEYRING_COMPONENTS]

Supervision:
  --restart-delay-ms N           first restart delay, doubled per quick failure (500)
  --restart-delay-max-ms N       longest restart delay (30000)
  --stable-ms N                  a part that ran this long starts counting again (10000)
  --max-quick-failures N         give up on a part after this many in a row (5)
  --grace-ms N                   SIGTERM to SIGKILL grace period (5000)
  --ready-timeout-ms N           how long limen may take to open its sockets (30000)
  --wm-ready-timeout-ms N        how long the shell waits for metator's socket (5000)

Versions:
  --version                      victi-session X.Y.Z (VictiDE X.Y.Z, REVISION)
  --version --all                every part: the build installed and the builds running,
                                 and whether the session must be restarted to run what
                                 is installed (for bug reports)";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartId {
    Limen,
    Metator,
    Shell,
    Lock,
    Portal,
}

impl PartId {
    /// In start-up order.
    pub const ALL: [PartId; 5] = [
        PartId::Limen,
        PartId::Metator,
        PartId::Shell,
        PartId::Lock,
        PartId::Portal,
    ];

    /// The program's name, which is also how the part is called in the log.
    pub fn name(self) -> &'static str {
        match self {
            PartId::Limen => "limen",
            PartId::Metator => "metator",
            PartId::Shell => "victi-shell",
            PartId::Lock => "victi-lock",
            PartId::Portal => "victi-portal",
        }
    }

    /// The variable that names the program.
    pub fn env_var(self) -> &'static str {
        match self {
            PartId::Limen => "VICTI_LIMEN",
            PartId::Metator => "VICTI_METATOR",
            PartId::Shell => "VICTI_SHELL",
            PartId::Lock => "VICTI_LOCK",
            PartId::Portal => "VICTI_PORTAL",
        }
    }

    /// Where `cargo build --release` puts the program, below the root of a
    /// source tree with the repositories side by side.
    pub fn dev_path(self) -> &'static str {
        match self {
            PartId::Limen => "limen/target/release/limen",
            PartId::Metator => "metator/target/release/metator",
            PartId::Shell => "victi-shell/supervisor/target/release/victi-shell",
            PartId::Lock => "victi-shell/lock/target/release/victi-lock",
            PartId::Portal => "victi-portal/target/release/victi-portal",
        }
    }

    fn parse(s: &str) -> Option<PartId> {
        Some(match s {
            "limen" => PartId::Limen,
            "metator" => PartId::Metator,
            "victi-shell" | "shell" => PartId::Shell,
            "victi-lock" | "lock" => PartId::Lock,
            "victi-portal" | "portal" => PartId::Portal,
            _ => return None,
        })
    }
}

/// The variables through which the launcher is told where things are. They
/// are the launcher's: the parts do not get them as the launcher got them
/// (victi-lock, for one, reads `VICTI_SHELL` as the shell's directory, not as
/// a program). `VICTI_SCENES` is then set again for the parts, to the scene
/// directory the session uses.
pub const LAUNCHER_VARS: [&str; 15] = [
    "VICTI_LIMEN",
    "VICTI_METATOR",
    "VICTI_SHELL",
    "VICTI_LOCK",
    "VICTI_PORTAL",
    "VICTI_SCAENA",
    "VICTI_SCENES",
    "VICTI_BACKEND",
    "VICTI_SOCKET",
    "VICTI_CONFIG_DIR",
    "VICTI_LOCK_IDLE_AFTER",
    "VICTI_DEV_ROOT",
    "VICTI_KEYRING",
    "VICTI_KEYRING_COMPONENTS",
    OWN_BUS_VAR,
];

/// Set by the launcher when it runs itself again under `dbus-run-session`,
/// so that it does so once.
pub const OWN_BUS_VAR: &str = "VICTI_SESSION_OWN_BUS";

/// What happens when limen stops while the session is locked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnLockedExit {
    /// End the login session with the drm backend (a console or a display
    /// manager), return with the others (nested, headless).
    Auto,
    EndLoginSession,
    Return,
}

/// When and how often a part that exits is started again.
#[derive(Clone, Debug)]
pub struct Policy {
    pub base_delay: Duration,
    pub max_delay: Duration,
    /// A run at least this long is not a quick failure and resets the count.
    pub stable_after: Duration,
    /// Quick failures in a row after which the part is given up.
    pub max_quick_failures: u32,
}

impl Default for Policy {
    fn default() -> Self {
        Policy {
            base_delay: Duration::from_millis(500),
            max_delay: Duration::from_secs(30),
            stable_after: Duration::from_secs(10),
            max_quick_failures: 5,
        }
    }
}

impl Policy {
    /// The wait before the start that follows the `failures`-th quick failure in a row.
    pub fn delay_after(&self, failures: u32) -> Duration {
        let shift = failures.saturating_sub(1).min(20);
        self.base_delay
            .saturating_mul(1u32 << shift)
            .min(self.max_delay)
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    /// Programs named by an option or a variable, by part (`PartId::ALL` order).
    pub programs: [Option<String>; 5],
    pub scaena: Option<String>,
    pub dev: bool,
    /// The root of a source tree for `--dev` (`VICTI_DEV_ROOT`).
    pub dev_root: Option<PathBuf>,
    pub backend: String,
    pub socket: String,
    pub wm_socket: Option<String>,
    /// Hand metator and the lock to limen over `--launcher-fd` when limen
    /// takes it (`--no-launcher-channel` turns it off).
    pub launcher_channel: bool,
    pub on_locked_exit: OnLockedExit,
    /// `XDG_SESSION_ID` the launcher was started with: the login session
    /// ended when limen stops while locked.
    pub session_id: Option<String>,
    pub size: Option<String>,
    /// Extra arguments for limen, after the ones the launcher sets.
    pub limen_args: Vec<String>,
    pub scenes: Option<PathBuf>,
    pub config_dir: Option<PathBuf>,
    /// `--lock-idle-after`/`VICTI_LOCK_IDLE_AFTER`, passed on as the daemon's
    /// `--idle-after`; else the lock's own setting (`[lock] idle_after`).
    pub lock_idle_after: Option<u64>,
    /// Extra arguments for victi-lock, after the ones the launcher sets.
    pub lock_args: Vec<String>,
    pub only: Option<Vec<PartId>>,
    pub env_import: bool,
    /// `--init`/`VICTI_INIT`: the backend of victi-init, for every part.
    pub init: Option<String>,
    /// Ask limen for X11 (`--xwayland`).
    pub xwayland: bool,
    pub policy: Policy,
    pub grace: Duration,
    pub ready_timeout: Duration,
    pub wm_ready_timeout: Duration,
    /// `WAYLAND_DISPLAY` the launcher was started with: the host of a nested limen.
    pub host_display: Option<String>,
    /// The password store started with the session (crate::keyring).
    pub keyring: Keyring,
    /// GNOME Keyring's components (`--keyring-components`).
    pub keyring_components: Vec<String>,
}

pub enum Parsed {
    Run(Box<Config>),
    Help,
    /// `--version`; with `--all`, every part, installed and running.
    Version {
        all: bool,
    },
}

fn index(id: PartId) -> usize {
    PartId::ALL.iter().position(|&p| p == id).unwrap()
}

impl Config {
    pub fn selected(&self, id: PartId) -> bool {
        self.only.as_ref().is_none_or(|o| o.contains(&id))
    }

    /// Whether a limen that stopped while locked ends the login session.
    pub fn ends_login_session(&self) -> bool {
        match self.on_locked_exit {
            OnLockedExit::Auto => self.backend == "drm",
            OnLockedExit::EndLoginSession => true,
            OnLockedExit::Return => false,
        }
    }

    pub fn wm_socket_name(&self) -> String {
        self.wm_socket
            .clone()
            .unwrap_or_else(|| format!("{}-wm", self.socket))
    }

    /// The program named for a part by an option or a variable, if any.
    pub fn program(&self, id: PartId) -> Option<&str> {
        self.programs[index(id)].as_deref()
    }

    pub fn parse(
        args: impl IntoIterator<Item = String>,
        env: &dyn Fn(&str) -> Option<String>,
    ) -> Result<Parsed, String> {
        let e = |name: &str| env(name).filter(|v| !v.is_empty());
        let host_display = e("WAYLAND_DISPLAY");
        let mut c = Config {
            programs: PartId::ALL.map(|id| e(id.env_var())),
            scaena: e("VICTI_SCAENA"),
            dev: false,
            dev_root: e("VICTI_DEV_ROOT").map(PathBuf::from),
            backend: String::new(),
            socket: e("VICTI_SOCKET").unwrap_or_else(|| "wayland-victi".into()),
            wm_socket: None,
            launcher_channel: true,
            on_locked_exit: OnLockedExit::Auto,
            session_id: e("XDG_SESSION_ID"),
            size: None,
            limen_args: Vec::new(),
            scenes: e("VICTI_SCENES").map(PathBuf::from),
            config_dir: e("VICTI_CONFIG_DIR").map(PathBuf::from),
            lock_idle_after: None,
            lock_args: Vec::new(),
            only: None,
            env_import: true,
            init: e("VICTI_INIT"),
            xwayland: true,
            policy: Policy::default(),
            grace: Duration::from_secs(5),
            ready_timeout: Duration::from_secs(30),
            wm_ready_timeout: Duration::from_secs(5),
            host_display: host_display.clone(),
            keyring: Keyring::Gnome,
            keyring_components: vec!["secrets".into()],
        };
        if let Some(v) = e("VICTI_KEYRING") {
            c.keyring = Keyring::parse(&v).ok_or(format!(
                "VICTI_KEYRING: unknown keyring {v:?} (gnome, kwallet, none)"
            ))?;
        }
        if let Some(v) = e("VICTI_KEYRING_COMPONENTS") {
            c.keyring_components = keyring::parse_components(&v)?;
        }
        let mut backend = e("VICTI_BACKEND");
        if let Some(v) = e("VICTI_LOCK_IDLE_AFTER") {
            c.lock_idle_after = Some(seconds(&v)?);
        }
        let args: Vec<String> = args.into_iter().collect();
        if args.iter().any(|a| a == "--version") {
            return match args.iter().find(|a| *a != "--version" && *a != "--all") {
                None => Ok(Parsed::Version {
                    all: args.iter().any(|a| a == "--all"),
                }),
                Some(other) => Err(format!("--version takes only --all, not {other}")),
            };
        }
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            let mut value = |name: &str| args.next().ok_or(format!("{name} needs a value"));
            let mut set = |id: PartId, v: String| c.programs[index(id)] = Some(v);
            match arg.as_str() {
                "-h" | "--help" => return Ok(Parsed::Help),
                "--limen" => set(PartId::Limen, value("--limen")?),
                "--metator" => set(PartId::Metator, value("--metator")?),
                "--shell" => set(PartId::Shell, value("--shell")?),
                "--lock" => set(PartId::Lock, value("--lock")?),
                "--portal" => set(PartId::Portal, value("--portal")?),
                "--scaena" => c.scaena = Some(value("--scaena")?),
                "--dev" => c.dev = true,
                "--backend" => backend = Some(value("--backend")?),
                "--socket" => c.socket = value("--socket")?,
                "--wm-socket" => c.wm_socket = Some(value("--wm-socket")?),
                "--no-launcher-channel" => c.launcher_channel = false,
                "--on-locked-exit" => {
                    c.on_locked_exit = match value("--on-locked-exit")?.as_str() {
                        "auto" => OnLockedExit::Auto,
                        "end-login-session" => OnLockedExit::EndLoginSession,
                        "return" => OnLockedExit::Return,
                        other => return Err(format!("--on-locked-exit: unknown {other:?}")),
                    }
                }
                "--size" => c.size = Some(value("--size")?),
                "--limen-arg" => c.limen_args.push(value("--limen-arg")?),
                "--lock-arg" => c.lock_args.push(value("--lock-arg")?),
                "--scenes" => c.scenes = Some(value("--scenes")?.into()),
                "--config-dir" => c.config_dir = Some(value("--config-dir")?.into()),
                "--lock-idle-after" => {
                    c.lock_idle_after = Some(seconds(&value("--lock-idle-after")?)?)
                }
                "--only" => {
                    let list = value("--only")?;
                    let mut ids = Vec::new();
                    for item in list.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                        ids.push(
                            PartId::parse(item).ok_or(format!("--only: unknown part {item:?}"))?,
                        );
                    }
                    c.only = Some(ids);
                }
                "--no-env-import" => c.env_import = false,
                "--init" => {
                    let v = value("--init")?;
                    if v != "auto" && victi_init::Backend::from_name(&v).is_none() {
                        return Err(format!(
                            "--init: unknown {v:?} (auto, systemd, elogind, seatd, fake)"
                        ));
                    }
                    c.init = Some(v);
                }
                "--keyring" => {
                    let v = value("--keyring")?;
                    c.keyring = Keyring::parse(&v).ok_or(format!(
                        "--keyring: unknown keyring {v:?} (gnome, kwallet, none)"
                    ))?
                }
                "--keyring-components" => {
                    c.keyring_components =
                        keyring::parse_components(&value("--keyring-components")?)?
                }
                "--no-xwayland" => c.xwayland = false,
                "--restart-delay-ms" => {
                    c.policy.base_delay = millis(&value("--restart-delay-ms")?)?
                }
                "--restart-delay-max-ms" => {
                    c.policy.max_delay = millis(&value("--restart-delay-max-ms")?)?
                }
                "--stable-ms" => c.policy.stable_after = millis(&value("--stable-ms")?)?,
                "--max-quick-failures" => {
                    c.policy.max_quick_failures = value("--max-quick-failures")?
                        .parse()
                        .map_err(|_| "--max-quick-failures needs a number".to_string())?
                }
                "--grace-ms" => c.grace = millis(&value("--grace-ms")?)?,
                "--ready-timeout-ms" => c.ready_timeout = millis(&value("--ready-timeout-ms")?)?,
                "--wm-ready-timeout-ms" => {
                    c.wm_ready_timeout = millis(&value("--wm-ready-timeout-ms")?)?
                }
                other => return Err(format!("unknown argument {other:?}")),
            }
        }
        // Like limen itself: inside a Wayland session, a window in it.
        let backend = backend.unwrap_or_else(|| {
            if host_display.is_some() {
                "nested".into()
            } else {
                "drm".into()
            }
        });
        if !["headless", "drm", "nested"].contains(&backend.as_str()) {
            return Err(format!("unknown backend {backend:?}"));
        }
        if backend == "nested" && c.selected(PartId::Limen) && host_display.is_none() {
            return Err(
                "--backend nested runs limen as a window of another Wayland compositor: \
                 WAYLAND_DISPLAY must name it"
                    .into(),
            );
        }
        c.backend = backend;
        Ok(Parsed::Run(Box::new(c)))
    }
}

fn millis(s: &str) -> Result<Duration, String> {
    s.parse::<u64>()
        .map(Duration::from_millis)
        .map_err(|_| format!("{s:?} is not a number of milliseconds"))
}

fn seconds(s: &str) -> Result<u64, String> {
    match s.parse::<u64>() {
        Ok(n) if n > 0 => Ok(n),
        _ => Err(format!("{s:?} is not a number of seconds (at least 1)")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str], env: &[(&str, &str)]) -> Result<Config, String> {
        let env: Vec<(String, String)> = env
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        let lookup = move |k: &str| env.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        match Config::parse(args.iter().map(|s| s.to_string()), &lookup)? {
            Parsed::Run(c) => Ok(*c),
            Parsed::Help => Err("help".into()),
            Parsed::Version { all } => Err(format!("version all={all}")),
        }
    }

    #[test]
    fn version_alone_or_with_all() {
        assert_eq!(
            parse(&["--version"], &[]).err().unwrap(),
            "version all=false"
        );
        assert_eq!(
            parse(&["--version", "--all"], &[]).err().unwrap(),
            "version all=true"
        );
        assert_eq!(
            parse(&["--all", "--version"], &[]).err().unwrap(),
            "version all=true"
        );
        assert!(
            parse(&["--version", "--dev"], &[])
                .unwrap_err()
                .contains("only --all")
        );
        assert!(parse(&["--all"], &[]).unwrap_err().contains("--all"));
    }

    #[test]
    fn defaults() {
        let c = parse(&[], &[]).unwrap();
        assert_eq!(c.backend, "drm");
        assert_eq!(c.program(PartId::Limen), None);
        assert_eq!(c.wm_socket_name(), "wayland-victi-wm");
        assert_eq!(c.lock_idle_after, None);
        assert!(c.env_import && c.xwayland && !c.dev);
        assert!(!parse(&["--no-xwayland"], &[]).unwrap().xwayland);
        assert!(c.selected(PartId::Portal));
        assert!(c.launcher_channel);
        assert!(
            !parse(&["--no-launcher-channel"], &[])
                .unwrap()
                .launcher_channel
        );
        // Nothing for the debug socket unless asked through --limen-arg.
        assert!(c.limen_args.is_empty());
    }

    #[test]
    fn a_locked_exit_ends_the_login_session_only_on_a_console() {
        let c = parse(&[], &[("XDG_SESSION_ID", "c2")]).unwrap();
        assert_eq!(c.backend, "drm");
        assert!(c.ends_login_session());
        assert_eq!(c.session_id.as_deref(), Some("c2"));
        // A window of another desktop, or a test: its XDG_SESSION_ID is
        // that desktop's, never to be ended.
        let nested = parse(&[], &[("WAYLAND_DISPLAY", "w-1"), ("XDG_SESSION_ID", "3")]).unwrap();
        assert!(!nested.ends_login_session());
        assert!(
            !parse(&["--backend", "headless"], &[])
                .unwrap()
                .ends_login_session()
        );
        let forced = parse(
            &[
                "--backend",
                "headless",
                "--on-locked-exit",
                "end-login-session",
            ],
            &[],
        )
        .unwrap();
        assert!(forced.ends_login_session());
        let off = parse(&["--on-locked-exit", "return"], &[]).unwrap();
        assert!(!off.ends_login_session());
        assert!(parse(&["--on-locked-exit", "maybe"], &[]).is_err());
    }

    #[test]
    fn arguments_beat_environment() {
        let c = parse(
            &["--limen", "/x/limen"],
            &[("VICTI_LIMEN", "/y/limen"), ("VICTI_METATOR", "/y/m")],
        )
        .unwrap();
        assert_eq!(c.program(PartId::Limen), Some("/x/limen"));
        assert_eq!(c.program(PartId::Metator), Some("/y/m"));
        let c = parse(
            &["--lock-idle-after", "60"],
            &[("VICTI_LOCK_IDLE_AFTER", "120"), ("VICTI_LOCK", "/l")],
        )
        .unwrap();
        assert_eq!(c.lock_idle_after, Some(60));
        assert_eq!(c.program(PartId::Lock), Some("/l"));
    }

    #[test]
    fn the_backend_is_chosen_like_limen_does() {
        assert_eq!(
            parse(&[], &[("WAYLAND_DISPLAY", "wayland-1")])
                .unwrap()
                .backend,
            "nested"
        );
        assert_eq!(
            parse(&[], &[("WAYLAND_DISPLAY", "")]).unwrap().backend,
            "drm"
        );
        let c = parse(
            &["--backend", "headless"],
            &[("WAYLAND_DISPLAY", "wayland-1")],
        )
        .unwrap();
        assert_eq!(c.backend, "headless");
        assert_eq!(c.host_display.as_deref(), Some("wayland-1"));
        assert_eq!(
            parse(&[], &[("VICTI_BACKEND", "headless")])
                .unwrap()
                .backend,
            "headless"
        );
        // nested needs a host.
        assert!(parse(&["--backend", "nested"], &[]).is_err());
    }

    #[test]
    fn only_takes_names_and_aliases() {
        let c = parse(&["--only", "limen,shell,lock"], &[]).unwrap();
        assert!(c.selected(PartId::Limen) && c.selected(PartId::Shell) && c.selected(PartId::Lock));
        assert!(!c.selected(PartId::Metator));
        assert!(parse(&["--only", "nope"], &[]).is_err());
        assert!(parse(&["--only", "xwayland-satellite"], &[]).is_err());
    }

    #[test]
    fn collects_extra_limen_arguments() {
        let c = parse(
            &["--limen-arg", "--debug-socket", "--limen-arg", "dbg"],
            &[],
        )
        .unwrap();
        assert_eq!(c.limen_args, ["--debug-socket", "dbg"]);
        assert!(parse(&["--limen-arg"], &[]).is_err());
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse(&["--backend", "x11"], &[]).is_err());
        assert!(parse(&["--socket"], &[]).is_err());
        assert!(parse(&["--bogus"], &[]).is_err());
        assert!(parse(&["--lock-idle-after", "0"], &[]).is_err());
        assert!(parse(&["--lock-idle-after", "soon"], &[]).is_err());
    }

    #[test]
    fn the_keyring_is_gnome_with_secrets_unless_told() {
        let c = parse(&[], &[]).unwrap();
        assert_eq!(
            (c.keyring, c.keyring_components.clone()),
            (Keyring::Gnome, vec!["secrets".to_string()])
        );
        let c = parse(&["--keyring", "kwallet"], &[("VICTI_KEYRING", "none")]).unwrap();
        assert_eq!(c.keyring, Keyring::Kwallet);
        assert_eq!(
            parse(&[], &[("VICTI_KEYRING", "none")]).unwrap().keyring,
            Keyring::None
        );
        let c = parse(&["--keyring-components", "secrets,ssh"], &[]).unwrap();
        assert_eq!(c.keyring_components, ["secrets", "ssh"]);
        assert!(parse(&["--keyring", "pass"], &[]).is_err());
        assert!(parse(&["--keyring-components", "gpg"], &[]).is_err());
        assert!(
            parse(&[], &[("VICTI_KEYRING_COMPONENTS", "")]).is_ok(),
            "an empty variable is no variable"
        );
    }

    #[test]
    fn delay_doubles_and_is_capped() {
        let p = Policy::default();
        assert_eq!(p.delay_after(1), Duration::from_millis(500));
        assert_eq!(p.delay_after(2), Duration::from_millis(1000));
        assert_eq!(p.delay_after(4), Duration::from_millis(4000));
        assert_eq!(p.delay_after(30), Duration::from_secs(30));
    }
}
