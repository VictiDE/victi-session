//! Starting the parts in order, keeping them alive, and stopping them.

use std::{
    os::unix::process::CommandExt,
    path::PathBuf,
    process::{Child, Command, ExitStatus, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};

use crate::{
    config::{Config, PartId},
    sys,
};

const TICK: Duration = Duration::from_millis(20);

macro_rules! log {
    ($($arg:tt)*) => { eprintln!("victi-session: {}", format!($($arg)*)) };
}

enum State {
    /// Not started yet.
    Pending,
    Running {
        child: Child,
        since: Instant,
    },
    /// Exited; will be started again at `until`.
    Waiting {
        until: Instant,
    },
    GaveUp,
    /// Optional and not installed, or not selected.
    Skipped,
    Stopped,
}

struct Part {
    id: PartId,
    state: State,
    /// Quick failures in a row.
    failures: u32,
}

/// Why the supervision loop ended.
enum End {
    Signal,
    LimenExited(String, bool),
    NothingLeft,
}

struct Session<'a> {
    cfg: &'a Config,
    runtime_dir: Option<PathBuf>,
    /// Set for every child.
    env: Vec<(String, String)>,
    parts: Vec<Part>,
    /// Indices into `parts`, in the order they were started.
    started: Vec<usize>,
}

/// Returns the exit code of the launcher.
pub fn run(cfg: &Config) -> u8 {
    let runtime_dir = std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from);
    let uses_relative =
        !cfg.socket.contains('/') || cfg.wm_socket.as_ref().is_some_and(|w| !w.contains('/'));
    if uses_relative && runtime_dir.is_none() {
        log!("XDG_RUNTIME_DIR is not set; use absolute --socket and --wm-socket paths or set it");
        return 2;
    }
    let mut s = Session {
        cfg,
        runtime_dir,
        env: session_env(),
        parts: PartId::ALL
            .iter()
            .map(|&id| Part {
                id,
                state: State::Pending,
                failures: 0,
            })
            .collect(),
        started: Vec::new(),
    };
    let code = match s.start() {
        Err(code) => code,
        Ok(()) => match s.supervise() {
            End::Signal => {
                log!("stopping the session on request");
                0
            }
            End::LimenExited(how, ok) => {
                log!("limen exited ({how}); the session ends");
                u8::from(!ok)
            }
            End::NothingLeft => {
                log!("no part is left running; the session ends");
                1
            }
        },
    };
    s.shutdown();
    code
}

/// The environment of the session, without `WAYLAND_DISPLAY`, which depends on the part.
fn session_env() -> Vec<(String, String)> {
    [
        ("XDG_CURRENT_DESKTOP", "VictiDE"),
        ("XDG_SESSION_DESKTOP", "VictiDE"),
        ("XDG_SESSION_TYPE", "wayland"),
        ("DESKTOP_SESSION", "victi"),
        ("MOZ_ENABLE_WAYLAND", "1"),
        ("ELECTRON_OZONE_HINT", "auto"),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect()
}

impl Session<'_> {
    fn socket_path(&self, name: &str) -> PathBuf {
        if name.contains('/') {
            PathBuf::from(name)
        } else {
            self.runtime_dir.clone().unwrap_or_default().join(name)
        }
    }

    fn part(&mut self, id: PartId) -> &mut Part {
        self.parts.iter_mut().find(|p| p.id == id).unwrap()
    }

    fn set_env(&mut self, key: &str, value: &str) {
        self.env.retain(|(k, _)| k != key);
        self.env.push((key.to_string(), value.to_string()));
    }

    // ---- start-up -------------------------------------------------------

    fn start(&mut self) -> Result<(), u8> {
        let cfg = self.cfg;
        let main_socket = self.socket_path(&cfg.socket);
        let wm_socket = self.socket_path(&cfg.wm_socket_name());
        self.set_env("WAYLAND_DISPLAY", &cfg.socket);

        // 1. limen, and wait until it serves.
        if cfg.selected(PartId::Limen) {
            for path in [&main_socket, &wm_socket] {
                if sys::socket_accepts(path) {
                    log!(
                        "{} is already served by another process; not starting",
                        path.display()
                    );
                    return Err(1);
                }
            }
            if !self.spawn(PartId::Limen) {
                log!("cannot start limen");
                return Err(1);
            }
            self.started.push(0);
            self.wait_ready(&[main_socket, wm_socket])?;
        } else {
            self.part(PartId::Limen).state = State::Skipped;
        }

        // 2. the session environment into systemd and D-Bus.
        if cfg.env_import {
            self.import_environment(&[
                "WAYLAND_DISPLAY",
                "XDG_CURRENT_DESKTOP",
                "XDG_SESSION_TYPE",
                "XDG_SESSION_DESKTOP",
                "DESKTOP_SESSION",
            ]);
        }

        // 3.-4. the rest, in order.
        for id in [
            PartId::Metator,
            PartId::XwaylandSatellite,
            PartId::Shell,
            PartId::Portal,
        ] {
            if sys::stop_requested() {
                return Ok(());
            }
            let optional = matches!(id, PartId::XwaylandSatellite | PartId::Portal);
            if !cfg.selected(id) || (optional && sys::resolve(cfg.program(id)).is_none()) {
                if cfg.selected(id) {
                    log!("{} is not installed; skipping it", id.name());
                }
                self.part(id).state = State::Skipped;
                continue;
            }
            if id == PartId::XwaylandSatellite {
                let display = cfg.x_display.clone().unwrap_or_else(free_x_display);
                self.set_env("DISPLAY", &display);
                if cfg.env_import {
                    self.import_environment(&["DISPLAY"]);
                }
            }
            let index = self.parts.iter().position(|p| p.id == id).unwrap();
            self.started.push(index);
            if !self.spawn(id) {
                self.record_failure(id, Instant::now());
            }
        }

        // 5. User autostart entries: not implemented yet.
        // TODO(lock): when the lock program exists (docs/session.md, "Keeping
        // parts alive"), it is supervised differently from the parts above: it
        // is not restarted blindly. If it dies while the session is locked, the
        // session stays locked and a fresh lock program is started to take over
        // the existing lock. That needs the lock state, which no part reports yet.
        Ok(())
    }

    fn wait_ready(&mut self, sockets: &[PathBuf]) -> Result<(), u8> {
        let deadline = Instant::now() + self.cfg.ready_timeout;
        loop {
            if sys::stop_requested() {
                return Err(0);
            }
            if let Some((how, _)) = self.poll_exit(PartId::Limen) {
                log!("limen exited before it was ready ({how})");
                return Err(1);
            }
            if sockets.iter().all(|p| sys::socket_accepts(p)) {
                log!("limen is ready");
                return Ok(());
            }
            if Instant::now() >= deadline {
                log!(
                    "limen did not open its sockets within {:?}",
                    self.cfg.ready_timeout
                );
                return Err(1);
            }
            sleep(TICK);
        }
    }

    fn import_environment(&self, names: &[&str]) {
        let tools: [(&str, Vec<&str>); 2] = [
            ("systemctl", vec!["--user", "import-environment"]),
            ("dbus-update-activation-environment", vec![]),
        ];
        for (tool, mut args) in tools {
            let Some(path) = sys::resolve(tool) else {
                log!("{tool} not found; not importing the environment there");
                continue;
            };
            args.extend_from_slice(names);
            let result = Command::new(path)
                .args(&args)
                .envs(self.env.iter().map(|(k, v)| (k, v)))
                .stdin(Stdio::null())
                .status();
            match result {
                Ok(s) if s.success() => log!("imported {} into {tool}", names.join(" ")),
                Ok(s) => log!("{tool} failed ({s})"),
                Err(e) => log!("cannot run {tool}: {e}"),
            }
        }
    }

    // ---- processes ------------------------------------------------------

    fn build(&self, id: PartId) -> Command {
        let cfg = self.cfg;
        let mut cmd = Command::new(cfg.program(id));
        cmd.envs(self.env.iter().map(|(k, v)| (k, v)));
        if !self.env.iter().any(|(k, _)| k == "DISPLAY") {
            // Not whatever X display the launcher was started under.
            cmd.env_remove("DISPLAY");
        }
        match id {
            PartId::Limen => {
                cmd.args(["--backend", &cfg.backend, "--socket", &cfg.socket])
                    .args(["--wm-socket", &cfg.wm_socket_name()]);
                if let Some(size) = &cfg.size {
                    cmd.args(["--size", size]);
                }
                cmd.args(&cfg.limen_args);
            }
            PartId::Metator => {
                if let Some(dir) = &cfg.config_dir {
                    cmd.arg("--config-dir").arg(dir);
                }
                // The window manager is a Wayland client of limen's privileged socket.
                cmd.env("WAYLAND_DISPLAY", cfg.wm_socket_name())
                    .env("LIMEN_WM_DISPLAY", cfg.wm_socket_name());
            }
            PartId::XwaylandSatellite => {
                if let Some((_, display)) = self.env.iter().find(|(k, _)| k == "DISPLAY") {
                    cmd.arg(display);
                }
            }
            PartId::Shell => {
                cmd.arg("--scenes")
                    .arg(&cfg.scenes)
                    .args(["--scaena", &cfg.scaena]);
                if let Some(dir) = &cfg.config_dir {
                    cmd.arg("--config-dir").arg(dir);
                }
            }
            PartId::Portal => {}
        }
        cmd
    }

    /// Starts the part; false if the program could not be run.
    fn spawn(&mut self, id: PartId) -> bool {
        let mut cmd = self.build(id);
        cmd.stdin(Stdio::null()).process_group(0);
        // SAFETY: only prctl, which is async-signal-safe, runs between fork and exec.
        #[cfg(target_os = "linux")]
        unsafe {
            cmd.pre_exec(|| {
                // If the launcher dies without cleaning up, no part outlives it.
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                Ok(())
            });
        }
        match cmd.spawn() {
            Ok(child) => {
                log!("started {} (pid {})", id.name(), child.id());
                self.part(id).state = State::Running {
                    child,
                    since: Instant::now(),
                };
                true
            }
            Err(e) => {
                log!("cannot start {} ({}): {e}", id.name(), self.cfg.program(id));
                false
            }
        }
    }

    /// If the part has exited, reaps it and describes how.
    fn poll_exit(&mut self, id: PartId) -> Option<(String, bool)> {
        let part = self.part(id);
        let State::Running { child, .. } = &mut part.state else {
            return None;
        };
        let status = match child.try_wait() {
            Ok(None) => return None,
            Ok(Some(status)) => status,
            Err(e) => {
                log!("waiting for {}: {e}", id.name());
                return Some((format!("wait failed: {e}"), false));
            }
        };
        let pid = child.id();
        // Whatever the part left behind goes with it.
        sys::signal_group(pid, libc::SIGTERM);
        Some((describe(status), status.success()))
    }

    /// A start of `id` failed or the run ended quickly: wait, or give up.
    fn record_failure(&mut self, id: PartId, now: Instant) {
        let policy = self.cfg.policy.clone();
        let part = self.part(id);
        part.failures += 1;
        if part.failures >= policy.max_quick_failures {
            log!(
                "giving up on {}: {} quick failures in a row; it stays down",
                id.name(),
                part.failures
            );
            part.state = State::GaveUp;
        } else {
            let delay = policy.delay_after(part.failures);
            log!("restarting {} in {:?}", id.name(), delay);
            part.state = State::Waiting { until: now + delay };
        }
    }

    // ---- supervision ----------------------------------------------------

    fn supervise(&mut self) -> End {
        let limen_runs = self.cfg.selected(PartId::Limen);
        loop {
            if sys::stop_requested() {
                return End::Signal;
            }
            let now = Instant::now();
            if limen_runs && let Some((how, ok)) = self.poll_exit(PartId::Limen) {
                self.part(PartId::Limen).state = State::Stopped;
                return End::LimenExited(how, ok);
            }
            for id in [
                PartId::Metator,
                PartId::XwaylandSatellite,
                PartId::Shell,
                PartId::Portal,
            ] {
                let since = match &self.part(id).state {
                    State::Running { since, .. } => Some(*since),
                    _ => None,
                };
                if let Some(since) = since
                    && let Some((how, _)) = self.poll_exit(id)
                {
                    let ran = now.saturating_duration_since(since);
                    log!("{} exited ({how}) after {ran:?}", id.name());
                    if ran >= self.cfg.policy.stable_after {
                        // It ran fine for a while: start over with the shortest delay.
                        let until = now + self.cfg.policy.base_delay;
                        let part = self.part(id);
                        part.failures = 0;
                        part.state = State::Waiting { until };
                    } else {
                        self.record_failure(id, now);
                    }
                } else if let State::Waiting { until } = self.part(id).state
                    && now >= until
                    && !self.spawn(id)
                {
                    self.record_failure(id, now);
                }
            }
            if !limen_runs
                && self
                    .parts
                    .iter()
                    .all(|p| matches!(p.state, State::GaveUp | State::Skipped | State::Pending))
            {
                return End::NothingLeft;
            }
            sleep(TICK);
        }
    }

    // ---- shutdown -------------------------------------------------------

    /// Stops every part in the reverse of the start order.
    fn shutdown(&mut self) {
        for index in self.started.clone().into_iter().rev() {
            let grace = self.cfg.grace;
            let part = &mut self.parts[index];
            let name = part.id.name();
            if let State::Running { mut child, .. } =
                std::mem::replace(&mut part.state, State::Stopped)
            {
                let pid = child.id();
                sys::signal_group(pid, libc::SIGTERM);
                let deadline = Instant::now() + grace;
                let exited = loop {
                    match child.try_wait() {
                        Ok(Some(_)) | Err(_) => break true,
                        Ok(None) if Instant::now() >= deadline => break false,
                        Ok(None) => sleep(Duration::from_millis(10)),
                    }
                };
                if !exited {
                    log!("{name} ignored SIGTERM for {grace:?}; killing it");
                }
                // Stragglers of the group, and a part that did not stop.
                sys::signal_group(pid, libc::SIGKILL);
                if !exited {
                    let _ = child.wait();
                }
                log!("stopped {name}");
            } else {
                part.state = State::Stopped;
            }
        }
    }
}

fn describe(status: ExitStatus) -> String {
    use std::os::unix::process::ExitStatusExt;
    match (status.code(), status.signal()) {
        (Some(code), _) => format!("exit code {code}"),
        (_, Some(sig)) => format!("signal {sig}"),
        _ => status.to_string(),
    }
}

/// The first X display number nobody uses, as `:N`.
fn free_x_display() -> String {
    let n = (0..64)
        .find(|n| {
            !std::path::Path::new(&format!("/tmp/.X11-unix/X{n}")).exists()
                && !std::path::Path::new(&format!("/tmp/.X{n}-lock")).exists()
        })
        .unwrap_or(0);
    format!(":{n}")
}
