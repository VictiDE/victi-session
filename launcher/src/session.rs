//! Starting the parts in order, keeping them alive, and stopping them.
//! The rules are in docs/session.md.

use std::{
    io::{BufRead, BufReader, Write},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, ChildStdout, Command, ExitStatus, Stdio},
    sync::{Arc, Mutex, mpsc},
    thread::sleep,
    time::{Duration, Instant},
};

use crate::{
    config::{Config, LAUNCHER_VARS, PartId},
    find::Finder,
    sys,
};

const TICK: Duration = Duration::from_millis(20);

/// The launcher's own process id, given to every part.
pub const SESSION_PID_VAR: &str = "VICTI_SESSION_PID";

/// The systemd user unit that stands for a running session.
pub const TARGET: &str = "victi-session.target";

/// The variables that describe the session to the user manager and D-Bus.
const SESSION_VARS: [&str; 5] = [
    "WAYLAND_DISPLAY",
    "XDG_CURRENT_DESKTOP",
    "XDG_SESSION_TYPE",
    "XDG_SESSION_DESKTOP",
    "DESKTOP_SESSION",
];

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
    /// Not installed, or not selected.
    Skipped,
    Stopped,
}

/// How the lock program is started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LockMode {
    /// `victi-lock --daemon --idle-after N`: locks when the seat is idle.
    Daemon,
    /// `victi-lock --lock-now`: takes over a lock whose program died.
    TakeOver,
}

/// What a part said on its standard output.
#[derive(Default)]
struct Heard {
    /// victi-lock: `locking` or `locked` came after the last `unlocked`.
    lock_held: bool,
    /// limen: the X display it announced (`DISPLAY=:N`).
    display: Option<String>,
    /// limen: it has said where its sockets are (`LIMEN_WM_DISPLAY=`),
    /// the last of its start-up lines but `DISPLAY=`.
    announced: bool,
}

/// The reader of a part's standard output.
struct Watch {
    heard: Arc<Mutex<Heard>>,
    /// Gets a message when the output has ended.
    done: mpsc::Receiver<()>,
}

struct Part {
    id: PartId,
    program: Option<PathBuf>,
    state: State,
    /// Quick failures in a row.
    failures: u32,
    lock_mode: LockMode,
    watch: Option<Watch>,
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
    /// Indices into `parts`, in the order they were first started.
    started: Vec<usize>,
    scaena: String,
    scenes: PathBuf,
    metator_socket: PathBuf,
    /// A directory of links to the session's own programs, first on the
    /// parts' `PATH` (see [`Session::link_programs`]); removed at the end.
    programs_dir: Option<PathBuf>,
    /// `victi-config`, if found, for that directory.
    victi_config: Option<PathBuf>,
    /// Variables imported into the user manager, to be unset at the end.
    imported: Vec<String>,
    target_started: bool,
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
    let finder = Finder::new(cfg);
    if cfg.dev {
        match finder.dev_root() {
            Some(root) => log!("--dev: also looking in {}", root.display()),
            None => log!("--dev: no source tree found above this binary (set VICTI_DEV_ROOT)"),
        }
    }
    let metator_socket = metator_socket(&cfg.socket, runtime_dir.as_deref());
    let mut s = Session {
        cfg,
        env: session_env(std::env::var_os("QT_QPA_PLATFORMTHEME").is_some_and(|v| !v.is_empty())),
        parts: PartId::ALL
            .iter()
            .map(|&id| Part {
                id,
                program: finder.program(cfg, id),
                state: State::Pending,
                failures: 0,
                lock_mode: LockMode::Daemon,
                watch: None,
            })
            .collect(),
        started: Vec::new(),
        scaena: finder.scaena(cfg),
        scenes: finder.scenes(cfg),
        metator_socket,
        programs_dir: None,
        victi_config: finder.tool("victi-config", "victi-config/target/release/victi-config"),
        imported: Vec::new(),
        target_started: false,
        runtime_dir,
    };
    // The parts end the session by signalling this process (victi-shell's
    // "Log out" sends SIGTERM): they are told which one it is, since a part
    // is not always a direct child of the launcher.
    s.set_env(SESSION_PID_VAR, &std::process::id().to_string());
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
    if let Some(dir) = s.programs_dir.as_ref().and_then(|d| d.parent()) {
        let _ = std::fs::remove_dir_all(dir);
    }
    code
}

/// The environment of the session, without `WAYLAND_DISPLAY`, which depends on the part.
/// Qt programs are told to take their colour scheme and fonts from the
/// Settings portal (victi-portal answers from victi.toml), unless the
/// launcher was given a Qt platform theme of the user's own.
fn session_env(qt_theme_given: bool) -> Vec<(String, String)> {
    let qt = (!qt_theme_given).then_some(("QT_QPA_PLATFORMTHEME", "xdgdesktopportal"));
    [
        // xdg-desktop-portal picks victi-portals.conf by this name, and
        // systemd's autostart condition matches OnlyShowIn= against it.
        ("XDG_CURRENT_DESKTOP", "victi"),
        ("XDG_SESSION_DESKTOP", "victi"),
        ("XDG_SESSION_TYPE", "wayland"),
        ("DESKTOP_SESSION", "victi"),
        ("MOZ_ENABLE_WAYLAND", "1"),
        ("ELECTRON_OZONE_HINT", "auto"),
    ]
    .into_iter()
    .chain(qt)
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect()
}

/// `$XDG_RUNTIME_DIR/metator-<display>.sock`, as metator and its clients
/// work it out (metator's docs/ipc.md); set explicitly so both agree.
fn metator_socket(socket: &str, runtime_dir: Option<&Path>) -> PathBuf {
    let path = Path::new(socket);
    let name = path
        .file_name()
        .map_or_else(|| socket.to_string(), |n| n.to_string_lossy().into_owned());
    let dir = match runtime_dir {
        Some(d) => d.to_path_buf(),
        None => path.parent().map(Path::to_path_buf).unwrap_or_default(),
    };
    dir.join(format!("metator-{name}.sock"))
}

impl Session<'_> {
    fn socket_path(&self, name: &str) -> PathBuf {
        if name.contains('/') {
            PathBuf::from(name)
        } else {
            self.runtime_dir.clone().unwrap_or_default().join(name)
        }
    }

    fn index(&self, id: PartId) -> usize {
        self.parts.iter().position(|p| p.id == id).unwrap()
    }

    fn part(&mut self, id: PartId) -> &mut Part {
        let i = self.index(id);
        &mut self.parts[i]
    }

    fn set_env(&mut self, key: &str, value: &str) {
        self.env.retain(|(k, _)| k != key);
        self.env.push((key.to_string(), value.to_string()));
    }

    fn env_value(&self, key: &str) -> Option<&str> {
        self.env
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Makes `$XDG_RUNTIME_DIR/victi-session-SOCKET/bin` with a link to
    /// every program the session runs (and `scaena`, `victi-config` and this
    /// launcher), and puts it first on the parts' `PATH`. Key bindings in
    /// `metator.toml` name programs (`victi-shell msg launcher toggle`,
    /// `victi-lock`), and metator starts them with its own `PATH`: this way
    /// they are the session's programs wherever those were found (a staged
    /// tree, a source tree, options), not whatever `PATH` holds. The scenes
    /// directory the session uses goes to the parts as `VICTI_SCENES` for
    /// the same reason (a `victi-lock` started by a key binding finds its
    /// scene there).
    fn link_programs(&mut self) {
        let scenes = self.scenes.to_string_lossy().into_owned();
        self.set_env("VICTI_SCENES", &scenes);
        let Some(runtime) = &self.runtime_dir else {
            return;
        };
        let name = Path::new(&self.cfg.socket)
            .file_name()
            .map_or_else(|| "session".into(), |n| n.to_string_lossy().into_owned());
        let dir = runtime.join(format!("victi-session-{name}")).join("bin");
        let _ = std::fs::remove_dir_all(&dir);
        if let Err(e) = std::fs::create_dir_all(&dir) {
            log!(
                "cannot make {}: {e}; key bindings use PATH as it is",
                dir.display()
            );
            return;
        }
        let mut links: Vec<(String, PathBuf)> = self
            .parts
            .iter()
            .filter_map(|p| Some((p.id.name().to_string(), p.program.clone()?)))
            .collect();
        if let Some(scaena) = sys::resolve(&self.scaena) {
            links.push(("scaena".into(), scaena));
        }
        if let Some(config) = &self.victi_config {
            links.push(("victi-config".into(), config.clone()));
        }
        if let Ok(me) = std::env::current_exe() {
            links.push(("victi-session".into(), me));
        }
        for (name, target) in links {
            let target = std::fs::canonicalize(&target).unwrap_or(target);
            if let Err(e) = std::os::unix::fs::symlink(&target, dir.join(&name)) {
                log!("cannot link {name} in {}: {e}", dir.display());
            }
        }
        let path = std::env::var_os("PATH").unwrap_or_default();
        let joined =
            std::env::join_paths(std::iter::once(dir.clone()).chain(std::env::split_paths(&path)))
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|_| path.to_string_lossy().into_owned());
        self.set_env("PATH", &joined);
        self.programs_dir = Some(dir);
    }

    // ---- start-up -------------------------------------------------------

    fn start(&mut self) -> Result<(), u8> {
        let cfg = self.cfg;
        let main_socket = self.socket_path(&cfg.socket);
        let wm_socket = self.socket_path(&cfg.wm_socket_name());
        self.set_env("WAYLAND_DISPLAY", &cfg.socket);

        // 1. limen, and wait until it serves.
        if cfg.selected(PartId::Limen) {
            if self.part(PartId::Limen).program.is_none() {
                log!(
                    "limen is not installed ({}); there is no session without it",
                    cfg.program(PartId::Limen).unwrap_or("not on PATH")
                );
                return Err(1);
            }
            for path in [&main_socket, &wm_socket] {
                if sys::socket_accepts(path) {
                    log!(
                        "{} is already served by another process; not starting",
                        path.display()
                    );
                    return Err(1);
                }
            }
            self.link_programs();
            log!("backend {}, socket {}", cfg.backend, cfg.socket);
            self.started.push(self.index(PartId::Limen));
            if !self.spawn(PartId::Limen) {
                log!("cannot start limen");
                return Err(1);
            }
            self.wait_ready(&main_socket, &wm_socket)?;
            self.wait_announced()?;
            self.take_display();
        } else {
            self.link_programs();
            self.part(PartId::Limen).state = State::Skipped;
        }

        // 2. The session environment into systemd and D-Bus.
        if cfg.env_import {
            let mut names: Vec<&str> = SESSION_VARS.to_vec();
            if self.env_value("DISPLAY").is_some() {
                names.push("DISPLAY");
            }
            self.import_environment(&names);
        }

        // 3. metator, and wait until its socket answers, so the shell finds it.
        if self.begin(PartId::Metator) {
            self.wait_wm_ready();
        }

        // 4. The shell, the lock daemon, the portal.
        for id in [PartId::Shell, PartId::Lock, PartId::Portal] {
            if sys::stop_requested() {
                return Ok(());
            }
            self.begin(id);
        }

        // 5. User services and autostart, through the user manager.
        if cfg.env_import && !sys::stop_requested() {
            self.target_started = self.run_tool(
                "systemctl",
                &["--user", "start", "--no-block", TARGET],
                self.cfg.grace,
            );
        }
        Ok(())
    }

    /// Starts a part for the first time, unless it is not selected, not
    /// installed, or (the portal) has no session bus. True if it runs.
    fn begin(&mut self, id: PartId) -> bool {
        let cfg = self.cfg;
        if !cfg.selected(id) {
            self.part(id).state = State::Skipped;
            return false;
        }
        if self.part(id).program.is_none() {
            match cfg.program(id) {
                Some(named) => log!(
                    "{} is not installed ({named} not found); skipping it",
                    id.name()
                ),
                None => log!("{} is not installed; skipping it", id.name()),
            }
            self.part(id).state = State::Skipped;
            return false;
        }
        if id == PartId::Portal && !self.session_bus() {
            log!("no session bus; not starting victi-portal");
            self.part(id).state = State::Skipped;
            return false;
        }
        let index = self.index(id);
        self.started.push(index);
        if self.spawn(id) {
            true
        } else {
            self.record_failure(id, Instant::now());
            false
        }
    }

    /// Waits until limen serves: its client socket accepts a connection and
    /// its window-manager socket exists. That one is not connected to:
    /// limen serves one process at a time there, and a probe would make
    /// metator wait until limen has seen it go.
    fn wait_ready(&mut self, main_socket: &Path, wm_socket: &Path) -> Result<(), u8> {
        let deadline = Instant::now() + self.cfg.ready_timeout;
        loop {
            if sys::stop_requested() {
                return Err(0);
            }
            if let Some((how, _)) = self.poll_exit(PartId::Limen) {
                log!("limen exited before it was ready ({how})");
                return Err(1);
            }
            if sys::is_socket(wm_socket) && sys::socket_accepts(main_socket) {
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

    /// Waits a moment for limen's start-up lines, so that the X display it
    /// prints is known before the parts that need it start.
    fn wait_announced(&mut self) -> Result<(), u8> {
        let heard = |s: &Self| {
            let part = &s.parts[s.index(PartId::Limen)];
            part.watch
                .as_ref()
                .and_then(|w| {
                    w.heard
                        .lock()
                        .ok()
                        .map(|h| (h.announced, h.display.is_some()))
                })
                .unwrap_or((false, false))
        };
        let begun = Instant::now();
        let mut announced_at = None;
        loop {
            let (announced, display) = heard(self);
            if display || (!self.cfg.xwayland && announced) {
                return Ok(());
            }
            if let Some((how, _)) = self.poll_exit(PartId::Limen) {
                log!("limen exited while starting ({how})");
                return Err(1);
            }
            let now = Instant::now();
            if announced {
                // DISPLAY= follows at once if limen serves X11 at all.
                let at = *announced_at.get_or_insert(now);
                if now.duration_since(at) >= Duration::from_millis(300) {
                    return Ok(());
                }
            } else if now.duration_since(begun) >= Duration::from_secs(2) {
                log!("limen did not print its start-up lines; going on without them");
                return Ok(());
            }
            if sys::stop_requested() {
                return Err(0);
            }
            sleep(TICK);
        }
    }

    /// Waits for metator's socket; a metator that exits first is restarted
    /// later, one that is slow is not waited for longer than the timeout.
    fn wait_wm_ready(&mut self) {
        let deadline = Instant::now() + self.cfg.wm_ready_timeout;
        loop {
            if sys::stop_requested() {
                return;
            }
            if sys::socket_accepts(&self.metator_socket) {
                log!("metator is ready");
                return;
            }
            if let Some((how, _)) = self.poll_exit(PartId::Metator) {
                log!("metator exited before it was ready ({how})");
                self.record_failure(PartId::Metator, Instant::now());
                return;
            }
            if Instant::now() >= deadline {
                log!(
                    "metator's socket {} did not answer within {:?}; going on",
                    self.metator_socket.display(),
                    self.cfg.wm_ready_timeout
                );
                return;
            }
            sleep(TICK);
        }
    }

    /// Whether the portal has a session bus to serve on.
    fn session_bus(&self) -> bool {
        match std::env::var("DBUS_SESSION_BUS_ADDRESS") {
            Ok(address) if !address.is_empty() => address.split(';').any(|a| {
                let Some(rest) = a.strip_prefix("unix:") else {
                    return true; // tcp and the like: trust it
                };
                match rest.split(',').find_map(|kv| kv.strip_prefix("path=")) {
                    Some(path) => sys::socket_accepts(Path::new(path)),
                    None => true, // abstract sockets cannot be probed without connecting
                }
            }),
            _ => self
                .runtime_dir
                .as_ref()
                .is_some_and(|d| sys::socket_accepts(&d.join("bus"))),
        }
    }

    /// Runs a tool of the user manager or D-Bus; false if it is missing,
    /// fails, or takes longer than `timeout`.
    fn run_tool(&self, tool: &str, args: &[&str], timeout: Duration) -> bool {
        let Some(path) = sys::resolve(tool) else {
            log!("{tool} not found; not running {tool} {}", args.join(" "));
            return false;
        };
        let spawned = Command::new(path)
            .args(args)
            .envs(self.env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::null())
            .spawn();
        let mut child = match spawned {
            Ok(c) => c,
            Err(e) => {
                log!("cannot run {tool}: {e}");
                return false;
            }
        };
        let deadline = Instant::now() + timeout;
        let what = format!("{tool} {}", args.join(" "));
        loop {
            match child.try_wait() {
                Ok(Some(s)) if s.success() => {
                    log!("ran {what}");
                    return true;
                }
                Ok(Some(s)) => {
                    log!("{what} failed ({})", describe(s));
                    return false;
                }
                Ok(None) if Instant::now() < deadline => sleep(Duration::from_millis(10)),
                Ok(None) => {
                    log!("{what} took longer than {timeout:?}; leaving it");
                    let _ = child.kill();
                    let _ = child.wait();
                    return false;
                }
                Err(e) => {
                    log!("waiting for {tool}: {e}");
                    return false;
                }
            }
        }
    }

    fn import_environment(&mut self, names: &[&str]) {
        let mut systemctl = vec!["--user", "import-environment"];
        systemctl.extend_from_slice(names);
        if self.run_tool("systemctl", &systemctl, self.cfg.grace) {
            for n in names {
                if !self.imported.iter().any(|i| i == n) {
                    self.imported.push(n.to_string());
                }
            }
        }
        self.run_tool("dbus-update-activation-environment", names, self.cfg.grace);
    }

    /// Takes an X display limen announced on its output for the parts
    /// started from now on, and imports it.
    fn take_display(&mut self) {
        let heard = self.parts[self.index(PartId::Limen)]
            .watch
            .as_ref()
            .and_then(|w| w.heard.lock().ok()?.display.clone());
        if let Some(display) = heard
            && self.env_value("DISPLAY") != Some(display.as_str())
        {
            log!("limen serves X clients on DISPLAY={display}");
            self.set_env("DISPLAY", &display);
            if self.cfg.env_import && self.started.len() > 1 {
                self.import_environment(&["DISPLAY"]);
            }
        }
    }

    // ---- processes ------------------------------------------------------

    fn build(&self, id: PartId) -> Command {
        let cfg = self.cfg;
        let part = &self.parts[self.index(id)];
        let mut cmd = Command::new(part.program.as_deref().expect("a found program"));
        for var in LAUNCHER_VARS {
            cmd.env_remove(var);
        }
        cmd.envs(self.env.iter().map(|(k, v)| (k, v)));
        if self.env_value("DISPLAY").is_none() {
            // Not whatever X display the launcher was started under.
            cmd.env_remove("DISPLAY");
        }
        for var in ["LIMEN_WM_DISPLAY", "METATOR_SOCKET", "WAYLAND_SOCKET"] {
            cmd.env_remove(var);
        }
        let config_dir = |cmd: &mut Command| {
            if let Some(dir) = &cfg.config_dir {
                cmd.arg("--config-dir").arg(dir);
            }
        };
        match id {
            PartId::Limen => {
                cmd.args(["--backend", &cfg.backend, "--socket", &cfg.socket])
                    .args(["--wm-socket", &cfg.wm_socket_name()]);
                if let Some(size) = &cfg.size {
                    cmd.args(["--size", size]);
                }
                if cfg.xwayland {
                    // limen starts xwayland-satellite itself (unless its
                    // limen.toml turns it off) and prints DISPLAY=:N.
                    cmd.arg("--xwayland");
                }
                if let Some(dir) = &cfg.config_dir {
                    cmd.arg("--config-dir").arg(dir);
                }
                cmd.args(&cfg.limen_args);
                // A nested limen is a client of the compositor the launcher runs in.
                match (&cfg.host_display, cfg.backend.as_str()) {
                    (Some(host), "nested") => cmd.env("WAYLAND_DISPLAY", host),
                    _ => cmd.env_remove("WAYLAND_DISPLAY"),
                };
            }
            PartId::Metator => {
                // Frames, the switcher and the overview are the shell's
                // scenes (wm/): metator finds them through VICTI_SCENES, as
                // every part does, or where they are installed.
                config_dir(&mut cmd);
                // The window manager is a Wayland client of limen's privileged
                // socket; the programs its key bindings start get the
                // ordinary one, which it is told rather than left to guess.
                cmd.env("WAYLAND_DISPLAY", cfg.wm_socket_name())
                    .env("LIMEN_WM_DISPLAY", cfg.wm_socket_name())
                    .env("METATOR_CLIENT_DISPLAY", &cfg.socket)
                    .env("METATOR_SOCKET", &self.metator_socket);
            }
            PartId::Shell => {
                cmd.arg("--scenes")
                    .arg(&self.scenes)
                    .args(["--scaena", &self.scaena]);
                config_dir(&mut cmd);
                cmd.env("METATOR_SOCKET", &self.metator_socket);
            }
            PartId::Lock => {
                // victi-lock reads [lock] of shell.toml itself (idle_after,
                // pam_service, lock_before_sleep) and finds its scene through
                // VICTI_SCENES; the launcher's options only override.
                match part.lock_mode {
                    LockMode::Daemon => {
                        cmd.arg("--daemon");
                        if let Some(seconds) = cfg.lock_idle_after {
                            cmd.args(["--idle-after", &seconds.to_string()]);
                        }
                    }
                    LockMode::TakeOver => {
                        cmd.arg("--lock-now");
                    }
                }
                config_dir(&mut cmd);
                cmd.args(&cfg.lock_args);
            }
            PartId::Portal => {
                // The Settings portal answers from victi.toml and limen.toml there.
                config_dir(&mut cmd);
            }
        }
        cmd
    }

    /// Starts the part; false if the program could not be run.
    fn spawn(&mut self, id: PartId) -> bool {
        let mut cmd = self.build(id);
        let watched = matches!(id, PartId::Limen | PartId::Lock);
        cmd.stdin(Stdio::null()).process_group(0);
        if watched {
            cmd.stdout(Stdio::piped());
        }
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
            Ok(mut child) => {
                let mode = self.part(id).lock_mode;
                let what = match (id, mode) {
                    (PartId::Lock, LockMode::TakeOver) => "victi-lock --lock-now".to_string(),
                    _ => id.name().to_string(),
                };
                log!("started {what} (pid {})", child.id());
                let watch = child.stdout.take().map(|out| watch_output(id, out));
                let part = self.part(id);
                part.watch = watch;
                part.state = State::Running {
                    child,
                    since: Instant::now(),
                };
                true
            }
            Err(e) => {
                let program = self.part(id).program.clone().unwrap_or_default();
                log!("cannot start {} ({}): {e}", id.name(), program.display());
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

    /// A part other than limen exited after running for `ran`.
    fn exited(&mut self, id: PartId, how: &str, ok: bool, ran: Duration, now: Instant) {
        log!("{} exited ({how}) after {ran:?}", id.name());
        if id == PartId::Lock {
            self.lock_exited(ok, ran, now);
        } else if ran >= self.cfg.policy.stable_after {
            // It ran fine for a while: start over with the shortest delay.
            let until = now + self.cfg.policy.base_delay;
            let part = self.part(id);
            part.failures = 0;
            part.state = State::Waiting { until };
        } else {
            self.record_failure(id, now);
        }
    }

    /// The lock is not restarted blindly. If its program dies while it holds
    /// the lock, the compositor keeps the session locked, and a new
    /// `victi-lock --lock-now` is started at once to take the lock over (it
    /// is the only way back in). After a take-over ends in an unlock, the
    /// daemon is started again.
    fn lock_exited(&mut self, ok: bool, ran: Duration, now: Instant) {
        let policy = self.cfg.policy.clone();
        let part = self.part(PartId::Lock);
        // The program has gone, so its output ends: read what it said last.
        let held = part.watch.take().is_some_and(|w| {
            let _ = w.done.recv_timeout(Duration::from_millis(500));
            w.heard.lock().is_ok_and(|h| h.lock_held)
        });
        let previous = part.lock_mode;
        if !ok && held {
            let quick = previous == LockMode::TakeOver && ran < policy.stable_after;
            part.failures = if quick { part.failures + 1 } else { 0 };
            // Never given up: without a lock program the session cannot be unlocked.
            let delay = if quick {
                policy.delay_after(part.failures)
            } else {
                Duration::ZERO
            };
            log!(
                "victi-lock died holding the lock; the session stays locked; \
                 starting victi-lock --lock-now to take it over{}",
                if delay.is_zero() {
                    String::new()
                } else {
                    format!(" in {delay:?}")
                }
            );
            part.lock_mode = LockMode::TakeOver;
            part.state = State::Waiting { until: now + delay };
            return;
        }
        part.lock_mode = LockMode::Daemon;
        if previous == LockMode::TakeOver && ok {
            log!("the lock was taken over and released; starting the lock daemon again");
            part.failures = 0;
            part.state = State::Waiting { until: now };
        } else if ran >= policy.stable_after {
            part.failures = 0;
            part.state = State::Waiting {
                until: now + policy.base_delay,
            };
        } else {
            self.record_failure(PartId::Lock, now);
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
            if limen_runs {
                self.take_display();
            }
            for id in [PartId::Metator, PartId::Shell, PartId::Lock, PartId::Portal] {
                let since = match &self.part(id).state {
                    State::Running { since, .. } => Some(*since),
                    _ => None,
                };
                if let Some(since) = since
                    && let Some((how, ok)) = self.poll_exit(id)
                {
                    let ran = now.saturating_duration_since(since);
                    self.exited(id, &how, ok, ran, now);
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

    /// Stops the user services, then every part in the reverse of the start
    /// order, then takes the session's variables out of the user manager.
    fn shutdown(&mut self) {
        if self.target_started {
            self.run_tool("systemctl", &["--user", "stop", TARGET], self.cfg.grace);
        }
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
        if !self.imported.is_empty() {
            let mut args = vec!["--user", "unset-environment"];
            let names = self.imported.clone();
            args.extend(names.iter().map(String::as_str));
            self.run_tool("systemctl", &args, self.cfg.grace);
        }
    }
}

/// Forwards a part's standard output to the launcher's and notes what
/// matters to the session in it.
fn watch_output(id: PartId, out: ChildStdout) -> Watch {
    let heard = Arc::new(Mutex::new(Heard::default()));
    let (tx, done) = mpsc::channel();
    let shared = heard.clone();
    let prefix = if id == PartId::Lock {
        "victi-lock: "
    } else {
        ""
    };
    std::thread::spawn(move || {
        for line in BufReader::new(out).lines() {
            let Ok(line) = line else { break };
            // A launcher whose own output is gone keeps reading, so the part never blocks.
            let _ = writeln!(std::io::stdout(), "{prefix}{line}");
            let Ok(mut h) = shared.lock() else { break };
            match (id, line.trim()) {
                (PartId::Lock, "locking" | "locked") => h.lock_held = true,
                (PartId::Lock, "unlocked") => h.lock_held = false,
                (PartId::Limen, l) => {
                    if let Some(d) = l.strip_prefix("DISPLAY=").filter(|d| !d.is_empty()) {
                        h.display = Some(d.to_string());
                    } else if l.starts_with("LIMEN_WM_DISPLAY=") {
                        h.announced = true;
                    }
                }
                _ => {}
            }
        }
        let _ = tx.send(());
    });
    Watch { heard, done }
}

fn describe(status: ExitStatus) -> String {
    use std::os::unix::process::ExitStatusExt;
    match (status.code(), status.signal()) {
        (Some(code), _) => format!("exit code {code}"),
        (_, Some(sig)) => format!("signal {sig}"),
        _ => status.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qt_follows_the_portal_unless_told_otherwise() {
        let qt = |env: Vec<(String, String)>| {
            env.into_iter()
                .find(|(k, _)| k == "QT_QPA_PLATFORMTHEME")
                .map(|(_, v)| v)
        };
        assert_eq!(qt(session_env(false)).as_deref(), Some("xdgdesktopportal"));
        assert_eq!(qt(session_env(true)), None);
    }

    #[test]
    fn metator_socket_follows_the_display_name() {
        let run = Path::new("/run/user/1000");
        assert_eq!(
            metator_socket("wayland-victi", Some(run)),
            Path::new("/run/user/1000/metator-wayland-victi.sock")
        );
        assert_eq!(
            metator_socket("/tmp/x/limen-0", Some(run)),
            Path::new("/run/user/1000/metator-limen-0.sock")
        );
        assert_eq!(
            metator_socket("/tmp/x/limen-0", None),
            Path::new("/tmp/x/metator-limen-0.sock")
        );
    }
}
