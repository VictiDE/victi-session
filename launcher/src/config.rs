//! Command line and environment: what to start, with which binaries, and how
//! hard to try restarting it.

use std::{path::PathBuf, time::Duration};

pub const USAGE: &str = "\
usage: victi-session [options]

Starts the VictiDE session: limen, then metator, xwayland-satellite, victi-shell
and victi-portal, and keeps them running. The session ends when limen exits or
when victi-session gets SIGTERM or SIGINT.

Programs (default: the name, found on PATH; environment variable in brackets):
  --limen PATH                 [VICTI_LIMEN]
  --metator PATH               [VICTI_METATOR]
  --xwayland-satellite PATH    [VICTI_XWAYLAND_SATELLITE]  (skipped if not installed)
  --shell PATH                 [VICTI_SHELL]   the supervisor binary `victi-shell`
  --portal PATH                [VICTI_PORTAL]  (skipped if not installed)
  --scaena PATH                [VICTI_SCAENA]  passed on to the shell

Session:
  --backend headless|drm|nested  limen's backend (default: drm)       [VICTI_BACKEND]
  --socket NAME                  limen's Wayland socket in $XDG_RUNTIME_DIR, or an
                                 absolute path (default: wayland-victi) [VICTI_SOCKET]
  --wm-socket NAME               the window manager's socket (default: SOCKET-wm)
  --size WxH                     output size, passed to limen when given
  --limen-arg ARG                one more argument for limen (repeatable), for
                                 example --limen-arg --debug-socket --limen-arg NAME
  --scenes DIR                   the shell's scenes (default: /usr/share/victi/scenes)
                                                                       [VICTI_SCENES]
  --config-dir DIR               passed to metator and the shell       [VICTI_CONFIG_DIR]
  --x-display :N                 X display for xwayland-satellite (default: first free)
  --only a,b,c                   start only these parts: limen, metator,
                                 xwayland-satellite, shell, portal
  --no-env-import                do not import the environment into the systemd user
                                 manager and the D-Bus activation environment

Supervision:
  --restart-delay-ms N           first restart delay, doubled per quick failure (500)
  --restart-delay-max-ms N       longest restart delay (30000)
  --stable-ms N                  a part that ran this long starts counting again (10000)
  --max-quick-failures N         give up on a part after this many in a row (5)
  --grace-ms N                   SIGTERM to SIGKILL grace period (5000)
  --ready-timeout-ms N           how long limen may take to open its sockets (30000)";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartId {
    Limen,
    Metator,
    XwaylandSatellite,
    Shell,
    Portal,
}

impl PartId {
    /// In start-up order.
    pub const ALL: [PartId; 5] = [
        PartId::Limen,
        PartId::Metator,
        PartId::XwaylandSatellite,
        PartId::Shell,
        PartId::Portal,
    ];

    pub fn name(self) -> &'static str {
        match self {
            PartId::Limen => "limen",
            PartId::Metator => "metator",
            PartId::XwaylandSatellite => "xwayland-satellite",
            PartId::Shell => "victi-shell",
            PartId::Portal => "victi-portal",
        }
    }

    fn parse(s: &str) -> Option<PartId> {
        Some(match s {
            "limen" => PartId::Limen,
            "metator" => PartId::Metator,
            "xwayland-satellite" | "xwayland" | "satellite" => PartId::XwaylandSatellite,
            "victi-shell" | "shell" => PartId::Shell,
            "victi-portal" | "portal" => PartId::Portal,
            _ => return None,
        })
    }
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
    pub limen: String,
    pub metator: String,
    pub satellite: String,
    pub shell: String,
    pub portal: String,
    pub scaena: String,
    pub backend: String,
    pub socket: String,
    pub wm_socket: Option<String>,
    pub size: Option<String>,
    /// Extra arguments for limen, after the ones the launcher sets.
    pub limen_args: Vec<String>,
    pub scenes: PathBuf,
    pub config_dir: Option<PathBuf>,
    pub x_display: Option<String>,
    pub only: Option<Vec<PartId>>,
    pub env_import: bool,
    pub policy: Policy,
    pub grace: Duration,
    pub ready_timeout: Duration,
}

pub enum Parsed {
    Run(Box<Config>),
    Help,
}

impl Config {
    pub fn selected(&self, id: PartId) -> bool {
        self.only.as_ref().is_none_or(|o| o.contains(&id))
    }

    pub fn wm_socket_name(&self) -> String {
        self.wm_socket
            .clone()
            .unwrap_or_else(|| format!("{}-wm", self.socket))
    }

    pub fn program(&self, id: PartId) -> &str {
        match id {
            PartId::Limen => &self.limen,
            PartId::Metator => &self.metator,
            PartId::XwaylandSatellite => &self.satellite,
            PartId::Shell => &self.shell,
            PartId::Portal => &self.portal,
        }
    }

    pub fn parse(
        args: impl IntoIterator<Item = String>,
        env: &dyn Fn(&str) -> Option<String>,
    ) -> Result<Parsed, String> {
        let e = |name: &str| env(name).filter(|v| !v.is_empty());
        let mut c = Config {
            limen: e("VICTI_LIMEN").unwrap_or_else(|| "limen".into()),
            metator: e("VICTI_METATOR").unwrap_or_else(|| "metator".into()),
            satellite: e("VICTI_XWAYLAND_SATELLITE").unwrap_or_else(|| "xwayland-satellite".into()),
            shell: e("VICTI_SHELL").unwrap_or_else(|| "victi-shell".into()),
            portal: e("VICTI_PORTAL").unwrap_or_else(|| "victi-portal".into()),
            scaena: e("VICTI_SCAENA").unwrap_or_else(|| "scaena".into()),
            backend: e("VICTI_BACKEND").unwrap_or_else(|| "drm".into()),
            socket: e("VICTI_SOCKET").unwrap_or_else(|| "wayland-victi".into()),
            wm_socket: None,
            size: None,
            limen_args: Vec::new(),
            scenes: e("VICTI_SCENES")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/usr/share/victi/scenes")),
            config_dir: e("VICTI_CONFIG_DIR").map(PathBuf::from),
            x_display: None,
            only: None,
            env_import: true,
            policy: Policy::default(),
            grace: Duration::from_secs(5),
            ready_timeout: Duration::from_secs(30),
        };
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            let mut value = |name: &str| args.next().ok_or(format!("{name} needs a value"));
            match arg.as_str() {
                "-h" | "--help" => return Ok(Parsed::Help),
                "--limen" => c.limen = value("--limen")?,
                "--metator" => c.metator = value("--metator")?,
                "--xwayland-satellite" => c.satellite = value("--xwayland-satellite")?,
                "--shell" => c.shell = value("--shell")?,
                "--portal" => c.portal = value("--portal")?,
                "--scaena" => c.scaena = value("--scaena")?,
                "--backend" => {
                    let b = value("--backend")?;
                    if !["headless", "drm", "nested"].contains(&b.as_str()) {
                        return Err(format!("unknown backend {b:?}"));
                    }
                    c.backend = b;
                }
                "--socket" => c.socket = value("--socket")?,
                "--wm-socket" => c.wm_socket = Some(value("--wm-socket")?),
                "--size" => c.size = Some(value("--size")?),
                "--limen-arg" => c.limen_args.push(value("--limen-arg")?),
                "--scenes" => c.scenes = value("--scenes")?.into(),
                "--config-dir" => c.config_dir = Some(value("--config-dir")?.into()),
                "--x-display" => c.x_display = Some(value("--x-display")?),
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
                other => return Err(format!("unknown argument {other:?}")),
            }
        }
        Ok(Parsed::Run(Box::new(c)))
    }
}

fn millis(s: &str) -> Result<Duration, String> {
    s.parse::<u64>()
        .map(Duration::from_millis)
        .map_err(|_| format!("{s:?} is not a number of milliseconds"))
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
        }
    }

    #[test]
    fn defaults() {
        let c = parse(&[], &[]).unwrap();
        assert_eq!(c.backend, "drm");
        assert_eq!(c.limen, "limen");
        assert_eq!(c.wm_socket_name(), "wayland-victi-wm");
        assert!(c.env_import);
        assert!(c.selected(PartId::Portal));
    }

    #[test]
    fn arguments_beat_environment() {
        let c = parse(
            &["--limen", "/x/limen"],
            &[("VICTI_LIMEN", "/y/limen"), ("VICTI_METATOR", "/y/m")],
        )
        .unwrap();
        assert_eq!(c.limen, "/x/limen");
        assert_eq!(c.metator, "/y/m");
    }

    #[test]
    fn only_takes_names_and_aliases() {
        let c = parse(&["--only", "limen,shell"], &[]).unwrap();
        assert!(c.selected(PartId::Limen) && c.selected(PartId::Shell));
        assert!(!c.selected(PartId::Metator));
        assert!(parse(&["--only", "nope"], &[]).is_err());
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
