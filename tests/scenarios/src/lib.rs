//! The harness of the end-to-end scenarios: the real parts of VictiDE,
//! started by the real launcher on limen's headless backend, driven and
//! looked at through limen's debug socket.
//!
//! Nothing is built here. The binaries come from environment variables
//! (`just scenario` sets them from the side-by-side checkouts):
//!
//! | Variable | Binary |
//! |---|---|
//! | `VICTI_SESSION` | the launcher, `victi-session` |
//! | `VICTI_LIMEN` | `limen` |
//! | `VICTI_METATOR` | `metator` |
//! | `VICTI_SHELL` | the shell's supervisor, `victi-shell` |
//! | `VICTI_SCAENA` | `scaena` |
//! | `VICTI_SCENES` | the `victi-shell` checkout (its `bar/`, `lib/`, `wm/`, `launcher/`, ...) |
//! | `VICTI_STUB_CLIENT` | limen's `stub-client` |
//! | `VICTI_LOCK` | optional: `victi-lock` built with its `test-auth` feature |
//! | `VICTI_PORTAL` | optional: `victi-portal` |
//! | `VICTI_PORTAL_DATA` | optional: victi-portal's `data/` (`victi.portal`, `victi-portals.conf`), for `xdg-desktop-portal` |
//!
//! `VICTI_SCENARIO_OUT` is where pictures, scene dumps and logs go (default:
//! `target/scenarios/` of this crate). Rendering uses software Vulkan
//! (lavapipe) unless `VICTI_SCENARIO_GPU=hardware`.
//!
//! Each session gets a private runtime directory (`/tmp/victi-test-slice-*`,
//! made new with mode 700 and checked to be the caller's; limen's debug
//! socket is in it, the only place limen accepts it) and never sees the
//! caller's `WAYLAND_DISPLAY`, `DISPLAY` or session bus. Nor the machine's
//! system bus or logind: `DBUS_SYSTEM_BUS_ADDRESS` (and the portal's
//! `VICTI_PORTAL_LOGIND_BUS`) name a private bus in the runtime directory,
//! with `fake_logind.py` on it when python3's dbus module is there (the
//! lock sets its `LockedHint` there, the portal reads it), and nothing
//! otherwise; `XDG_SESSION_ID` is `victi-scenario`, and a fake `loginctl`
//! that only logs (`loginctl.log`) is first on `PATH`, so the launcher's
//! "end the login session" never reaches a real one. Its lock daemon is
//! told not to lock before sleep. Its `XDG_DATA_HOME` is in the runtime
//! directory and holds one desktop entry of the scenario's, `Stub Window`,
//! which opens a stub window ([`LAUNCHED`]).
//! Everything started is stopped when the [`Session`] is dropped, and
//! [`Session::stop`] checks that no process of the session is left.

use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::{
        fs::{DirBuilderExt, MetadataExt, PermissionsExt},
        net::UnixStream,
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use serde_json::Value;

/// How long any one wait may take. Software rendering and the first scaena
/// frame are slow, a hang is slower.
pub const TIMEOUT: Duration = Duration::from_secs(30);

pub const LAVAPIPE_ICD: &str = "/usr/share/vulkan/icd.d/lvp_icd.json";

/// Linux key codes the scenarios press.
pub mod key {
    pub const LEFTMETA: u32 = 125;
    pub const LEFTALT: u32 = 56;
    pub const SPACE: u32 = 57;
    pub const Q: u32 = 16;
    pub const D: u32 = 32;
    pub const TAB: u32 = 15;
    pub const ESC: u32 = 1;
    pub const ENTER: u32 = 28;
    pub const L: u32 = 38;

    /// The code of a lower-case letter on a US keyboard.
    pub fn letter(c: char) -> u32 {
        const ROWS: [(&str, u32); 3] = [("qwertyuiop", 16), ("asdfghjkl", 30), ("zxcvbnm", 44)];
        ROWS.iter()
            .find_map(|(row, first)| row.find(c).map(|i| first + i as u32))
            .unwrap_or_else(|| panic!("no key for {c:?}"))
    }
}

/// Linux button codes.
pub const BTN_LEFT: u32 = 0x110;

/// The binaries under test.
#[derive(Debug, Clone)]
pub struct Binaries {
    pub session: PathBuf,
    pub limen: PathBuf,
    pub metator: PathBuf,
    pub shell: PathBuf,
    pub scaena: PathBuf,
    pub scenes: PathBuf,
    pub stub_client: PathBuf,
    /// `victi-lock` with the `test-auth` feature, if given.
    pub lock: Option<PathBuf>,
    /// `victi-portal`, if given.
    pub portal: Option<PathBuf>,
    /// victi-portal's `data/`, if given.
    pub portal_data: Option<PathBuf>,
}

/// A path from the environment that may be left out, if it exists.
fn optional(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.exists())
}

impl Binaries {
    /// Reads every path from the environment; panics with the list of what
    /// is missing.
    pub fn from_env() -> Binaries {
        let mut missing = Vec::new();
        let mut get = |name: &str| -> PathBuf {
            match std::env::var_os(name).map(PathBuf::from) {
                Some(path) if path.exists() => path,
                Some(path) => {
                    missing.push(format!("{name}={} (does not exist)", path.display()));
                    PathBuf::new()
                }
                None => {
                    missing.push(format!("{name} (not set)"));
                    PathBuf::new()
                }
            }
        };
        let binaries = Binaries {
            session: get("VICTI_SESSION"),
            limen: get("VICTI_LIMEN"),
            metator: get("VICTI_METATOR"),
            shell: get("VICTI_SHELL"),
            scaena: get("VICTI_SCAENA"),
            scenes: get("VICTI_SCENES"),
            stub_client: get("VICTI_STUB_CLIENT"),
            lock: optional("VICTI_LOCK"),
            portal: optional("VICTI_PORTAL"),
            portal_data: optional("VICTI_PORTAL_DATA"),
        };
        assert!(
            missing.is_empty(),
            "the scenario needs built binaries (run `just build` and then `just scenario`):\n  {}",
            missing.join("\n  ")
        );
        binaries
    }
}

/// Where a scenario's pictures and logs go: `VICTI_SCENARIO_OUT/NAME`,
/// emptied first.
pub fn output_dir(name: &str) -> PathBuf {
    let base = std::env::var_os("VICTI_SCENARIO_OUT")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("target/scenarios"));
    let dir = base.join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("creating the output directory");
    dir
}

/// A private `XDG_RUNTIME_DIR`, removed when dropped.
#[derive(Debug)]
pub struct RuntimeDir(PathBuf);

impl RuntimeDir {
    /// Made new, mode 0700: a directory of the same name left by an
    /// earlier run of this user is removed first; anything else there (a
    /// link, another user's) fails the scenario rather than be used.
    pub fn new(name: &str) -> RuntimeDir {
        let path = PathBuf::from(format!(
            "/tmp/victi-test-slice-{name}-{}",
            std::process::id()
        ));
        // SAFETY: getuid cannot fail.
        let me = unsafe { libc::getuid() };
        if let Ok(meta) = path.symlink_metadata() {
            assert!(
                meta.is_dir() && meta.uid() == me,
                "{} exists and is not a directory of this user's",
                path.display()
            );
            fs::remove_dir_all(&path).expect("removing an old runtime directory");
        }
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&path)
            .expect("creating the runtime directory");
        let meta = path.symlink_metadata().unwrap();
        assert!(meta.is_dir() && meta.uid() == me && meta.mode() & 0o077 == 0);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).expect("chmod 700");
        RuntimeDir(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

fn die_with_test(command: &mut Command) -> &mut Command {
    use std::os::unix::process::CommandExt;
    let test = std::process::id();
    // SAFETY: prctl, getppid and _exit are async-signal-safe; nothing is allocated.
    unsafe {
        command.pre_exec(move || {
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            // The test ended before the signal was asked for.
            if libc::getppid() as u32 != test {
                libc::_exit(1);
            }
            Ok(())
        })
    }
}

impl Drop for RuntimeDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The environment every process of a session gets. It dies with the test,
/// however the test ends: an abort or a SIGKILL runs no `Drop`, and a
/// limen, a private dbus-daemon or a fake left so ran on with parent 1.
/// (Strictly, the signal comes when the thread that started it ends: a
/// scenario starts its processes on its own thread.)
fn session_command(program: &Path, runtime: &Path) -> Command {
    let mut command = Command::new(program);
    die_with_test(&mut command);
    command
        .env("XDG_RUNTIME_DIR", runtime)
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_SOCKET")
        // No session bus: scaena would otherwise ask the desktop portal for
        // the colour scheme and wake the portal, PipeWire and their kin on
        // whatever bus the caller has.
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path={}/no-session-bus", runtime.display()),
        )
        // The scenario's application comes first (see `start_with`), and
        // what scenes save stays in the runtime directory. The system's data
        // directories stay: the Vulkan loader finds the GPU's driver there.
        .env("XDG_DATA_HOME", runtime.join("data"))
        .env("XDG_DATA_DIRS", "/usr/local/share:/usr/share")
        // Never the machine's system bus (logind): a session's own stand-in
        // is named where one is wanted.
        .env(
            "DBUS_SYSTEM_BUS_ADDRESS",
            format!("unix:path={}/no-system-bus", runtime.display()),
        )
        .env_remove("XDG_SESSION_ID")
        // scaena asks no portal for the colour scheme.
        .env("PLEAMAR_NO_PORTAL", "1")
        .env(
            "RUST_LOG",
            std::env::var("VICTI_SCENARIO_LOG").unwrap_or_else(|_| "info".into()),
        );
    if std::env::var("VICTI_SCENARIO_GPU").as_deref() != Ok("hardware") {
        command.env("VK_ICD_FILENAMES", LAVAPIPE_ICD);
    }
    command
}

fn log_file(dir: &Path, name: &str) -> (Stdio, Stdio) {
    let file = fs::File::create(dir.join(name)).expect("creating a log file");
    let err = file.try_clone().expect("cloning a log file");
    (Stdio::from(file), Stdio::from(err))
}

/// The tail of a log, for failure messages.
pub fn tail(path: &Path, lines: usize) -> String {
    let text = fs::read_to_string(path).unwrap_or_default();
    let all: Vec<&str> = text
        .lines()
        .filter(|l| !l.contains("frame rendered"))
        .collect();
    all[all.len().saturating_sub(lines)..].join("\n")
}

/// A window opened by a `stub-client` process.
#[derive(Debug)]
pub struct Stub {
    pub app_id: String,
    child: Child,
}

impl Stub {
    /// Whether the client has exited (it does when its window is closed).
    pub fn has_exited(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(Some(_)))
    }

    pub fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Stub {
    fn drop(&mut self) {
        self.kill();
    }
}

/// A running session: the launcher with limen, metator and the shell.
pub struct Session {
    pub bin: Binaries,
    pub out: PathBuf,
    runtime: RuntimeDir,
    launcher: Option<Child>,
    debug: Option<BufReader<UnixStream>>,
    stubs: Vec<Stub>,
    services: Option<Services>,
    logind: Option<FakeLogind>,
    /// The variables of [`Options::own_home`], for [`Session::run`] too.
    home_env: Vec<(&'static str, PathBuf)>,
}

/// A private bus standing in for the system bus, with `fake_logind.py` on
/// it; what the fake said, line by line.
pub struct FakeLogind {
    pub address: String,
    children: Vec<Child>,
    lines: Arc<Mutex<Vec<String>>>,
}

impl FakeLogind {
    /// None (said once on stderr) if `dbus-daemon` or python3's dbus and gi
    /// modules are not there.
    fn start(runtime: &Path) -> Option<FakeLogind> {
        let python = Command::new("python3")
            .args(["-c", "import dbus, gi"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if !python {
            eprintln!(
                "note: no python3 with dbus and gi: no fake logind, LockedHint is not checked"
            );
            return None;
        }
        let address = format!("unix:path={}/system-bus", runtime.display());
        let mut bus = session_command(Path::new("dbus-daemon"), runtime);
        bus.args(["--session", "--nofork", "--nopidfile"])
            .arg(format!("--address={address}"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let bus = bus.spawn().ok()?;
        let mut logind = FakeLogind {
            address: address.clone(),
            children: vec![bus],
            lines: Arc::new(Mutex::new(Vec::new())),
        };
        let deadline = Instant::now() + TIMEOUT;
        while !runtime.join("system-bus").exists() {
            if Instant::now() > deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("fake_logind.py");
        let mut fake = session_command(Path::new("python3"), runtime);
        fake.arg("-I")
            .arg(&script)
            .arg(&address)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = fake.spawn().ok()?;
        let out = child.stdout.take().unwrap();
        logind.children.push(child);
        let sink = Arc::clone(&logind.lines);
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                sink.lock().unwrap().push(line);
            }
        });
        while !logind.lines().iter().any(|l| l == "ready") {
            if Instant::now() > deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Some(logind)
    }

    pub fn lines(&self) -> Vec<String> {
        self.lines.lock().unwrap().clone()
    }

    /// Sends an order to the fake (`lock-session`, `unlock-session`).
    pub fn order(&mut self, word: &str) {
        if let Some(stdin) = self.children.last_mut().and_then(|c| c.stdin.as_mut()) {
            let _ = writeln!(stdin, "{word}");
            let _ = stdin.flush();
        }
    }

    fn stop(&mut self) {
        for child in self.children.iter_mut().rev() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.children.clear();
    }
}

impl Drop for FakeLogind {
    fn drop(&mut self) {
        self.stop();
    }
}

/// limen's socket name inside the runtime directory.
pub const SOCKET: &str = "slice";
/// limen's debug socket: in the runtime directory (0700, the caller's),
/// where limen insists it be.
pub const DEBUG_SOCKET: &str = "slice-debug";

/// The login session a scenario claims to run in (`XDG_SESSION_ID`): what
/// the fake logind and the fake `loginctl` are asked about.
pub const SESSION_ID: &str = "victi-scenario";

/// The window the launcher's one application opens (`app_id=rrggbb`).
pub const LAUNCHED: &str = "launched=4a7fd0";

/// The password the test build of victi-lock accepts.
pub const TEST_PASSWORD: &str = "victi";

/// How a scenario starts the session.
pub struct Options<'a> {
    /// `--only`, or every part.
    pub only: Option<&'a str>,
    /// `metator.toml`; `None`: no file, metator's built-in defaults
    /// (victi-config's).
    pub metator_toml: Option<&'a str>,
    /// limen's headless outputs (`--outputs SPECS`); `None`: one of 1280x720.
    pub outputs: Option<&'a str>,
    /// `--lock-idle-after`; `None`: the lock's own setting.
    pub lock_idle_after: Option<u64>,
    /// X11 through limen (`--xwayland`); `--no-xwayland` otherwise.
    pub xwayland: bool,
    /// A private session bus and PipeWire, so the launcher starts the portal.
    pub bus: bool,
    /// More settings files for the configuration directory (`shell.toml`, ...).
    pub files: &'a [(&'a str, &'a str)],
    /// More arguments for the launcher.
    pub args: &'a [&'a str],
    /// More variables for the launcher (and so for every part).
    pub env: &'a [(&'a str, &'a str)],
    /// Folders put first on the launcher's PATH (after the fake `loginctl`).
    pub path_first: &'a [&'a Path],
    /// A home of the session's own in its runtime directory (`HOME`,
    /// `XDG_CONFIG_HOME`, `XDG_STATE_HOME`, `XDG_CACHE_HOME`), also for
    /// [`Session::run`]: for parts that write there (a look's run copy).
    pub own_home: bool,
}

/// The services a session's portal needs, started by the scenario: a
/// private `dbus-daemon` and `pipewire` in the runtime directory.
struct Services {
    address: String,
    children: Vec<Child>,
}

impl Services {
    /// None if `dbus-daemon` or `pipewire` cannot be run here.
    fn start(runtime: &Path, out: &Path) -> Option<Services> {
        let config = runtime.join("bus.conf");
        fs::write(
            &config,
            format!(
                r#"<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>unix:path={}/bus</listen>
  <auth>EXTERNAL</auth>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
"#,
                runtime.display()
            ),
        )
        .unwrap();
        let mut daemon = session_command(Path::new("dbus-daemon"), runtime)
            .arg(format!("--config-file={}", config.display()))
            .args(["--nofork", "--nopidfile", "--print-address=1"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .ok()?;
        let mut line = String::new();
        BufReader::new(daemon.stdout.take().unwrap())
            .read_line(&mut line)
            .ok()?;
        let mut services = Services {
            address: line.trim().to_string(),
            children: vec![daemon],
        };
        if !services.address.starts_with("unix:") {
            return None;
        }
        let mut pipewire = session_command(Path::new("pipewire"), runtime);
        services.private_env(&mut pipewire, runtime);
        let (stdout, stderr) = log_file(out, "pipewire.log");
        let child = pipewire
            .stdin(Stdio::null())
            .stdout(stdout)
            .stderr(stderr)
            .spawn()
            .ok()?;
        services.children.push(child);
        let deadline = Instant::now() + TIMEOUT;
        while !runtime.join("pipewire-0").exists() {
            if Instant::now() > deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Some(services)
    }

    /// What a process needs to use these services and nothing of the caller's.
    fn private_env(&self, command: &mut Command, runtime: &Path) {
        command
            .env("DBUS_SESSION_BUS_ADDRESS", &self.address)
            .env("PIPEWIRE_RUNTIME_DIR", runtime)
            .env_remove("PIPEWIRE_REMOTE")
            .env("XDG_CONFIG_HOME", runtime.join("xdg-config"))
            .env("XDG_STATE_HOME", runtime.join("xdg-state"))
            .env("GIO_USE_VFS", "local")
            .env("GVFS_DISABLE_FUSE", "1")
            .env("GSETTINGS_BACKEND", "memory");
    }

    fn stop(&mut self) {
        for child in self.children.iter_mut().rev() {
            unsafe {
                libc::kill(child.id() as i32, libc::SIGTERM);
            }
            let deadline = Instant::now() + Duration::from_secs(5);
            while !matches!(child.try_wait(), Ok(Some(_))) && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(20));
            }
            let _ = child.kill();
            let _ = child.wait();
        }
        self.children.clear();
    }
}

impl Session {
    /// Starts `victi-session --backend headless --only PARTS` with limen's
    /// debug socket, and waits until the socket answers and a window
    /// manager is bound.
    pub fn start(name: &str, parts: &str, out: &Path, metator_toml: &str) -> Session {
        Session::start_with(
            name,
            out,
            Options {
                only: Some(parts),
                metator_toml: Some(metator_toml),
                outputs: None,
                lock_idle_after: Some(3600),
                xwayland: false,
                bus: false,
                files: &[],
                args: &[],
                env: &[],
                path_first: &[],
                own_home: false,
            },
        )
    }

    /// [`Session::start`] with more settings files (`shell.toml`, ...).
    pub fn start_with_files(
        name: &str,
        parts: &str,
        out: &Path,
        metator_toml: &str,
        files: &[(&str, &str)],
    ) -> Session {
        Session::start_with(
            name,
            out,
            Options {
                only: Some(parts),
                metator_toml: Some(metator_toml),
                outputs: None,
                lock_idle_after: Some(3600),
                xwayland: false,
                bus: false,
                files,
                args: &[],
                env: &[],
                path_first: &[],
                own_home: false,
            },
        )
    }

    /// Starts the session as [`Session::start`] does, with every part the
    /// environment names (the lock and the portal when given).
    pub fn start_with(name: &str, out: &Path, options: Options) -> Session {
        let bin = Binaries::from_env();
        let runtime = RuntimeDir::new(name);
        let config = runtime.path().join("config");
        fs::create_dir_all(&config).unwrap();
        if let Some(text) = options.metator_toml {
            fs::write(config.join("metator.toml"), text).unwrap();
        }
        for (name, text) in options.files {
            fs::write(config.join(name), text).unwrap();
        }
        // The one application the launcher lists.
        let apps = runtime.path().join("data/applications");
        fs::create_dir_all(&apps).unwrap();
        fs::write(
            apps.join("victi-scenario-stub.desktop"),
            format!(
                "[Desktop Entry]\nType=Application\nName=Stub Window\n\
                 GenericName=A window for the scenario\nExec={} --window {LAUNCHED}\n",
                bin.stub_client.display()
            ),
        )
        .unwrap();

        // The system bus is a private one, with a fake logind if possible;
        // `loginctl` is a fake that logs.
        let logind = FakeLogind::start(runtime.path());
        let system_bus = logind.as_ref().map_or_else(
            || format!("unix:path={}/no-system-bus", runtime.path().display()),
            |l| l.address.clone(),
        );
        let fakes = runtime.path().join("fake-bin");
        fs::create_dir_all(&fakes).unwrap();
        let loginctl = fakes.join("loginctl");
        fs::write(
            &loginctl,
            format!(
                "#!/bin/sh\necho \"$*\" >> {}\n",
                runtime.path().join("loginctl.log").display()
            ),
        )
        .unwrap();
        fs::set_permissions(&loginctl, fs::Permissions::from_mode(0o755)).unwrap();
        let path = std::env::var_os("PATH").unwrap_or_default();
        let path = std::env::join_paths(
            std::iter::once(fakes.clone())
                .chain(options.path_first.iter().map(|p| p.to_path_buf()))
                .chain(std::env::split_paths(&path)),
        )
        .unwrap();
        let home_env: Vec<(&'static str, PathBuf)> = if options.own_home {
            let home = runtime.path().join("home");
            let all = [
                ("HOME", home.clone()),
                ("XDG_CONFIG_HOME", home.join(".config")),
                ("XDG_STATE_HOME", home.join(".local/state")),
                ("XDG_CACHE_HOME", home.join(".cache")),
            ];
            for (_, d) in &all {
                fs::create_dir_all(d).unwrap();
            }
            all.to_vec()
        } else {
            Vec::new()
        };

        let services = if options.bus {
            let s = Services::start(runtime.path(), out);
            if s.is_none() {
                eprintln!("note: no private dbus-daemon and pipewire here; the session has no bus");
            }
            s
        } else {
            None
        };
        let mut command = session_command(&bin.session, runtime.path());
        command
            .env("DBUS_SYSTEM_BUS_ADDRESS", &system_bus)
            .env("VICTI_PORTAL_LOGIND_BUS", &system_bus)
            .env("XDG_SESSION_ID", SESSION_ID)
            .env("PATH", &path)
            .args(["--backend", "headless", "--no-env-import"]);
        if let Some(parts) = options.only {
            command.args(["--only", parts]);
        }
        if !options.xwayland {
            command.arg("--no-xwayland");
        }
        if let Some(services) = &services {
            services.private_env(&mut command, runtime.path());
            command.env("VICTI_PORTAL_SCREENSHOT_DIR", runtime.path().join("shots"));
        }
        command.envs(home_env.iter().map(|(k, v)| (k, v)));
        // A scenario is not a first login: the welcome tour, which shows by
        // itself then and holds the keyboard until it is finished, is marked
        // as done (victi-shell's `welcome-done`). The session's state is in
        // a folder of its own for that, never in the caller's home.
        let state = home_env
            .iter()
            .find(|(k, _)| *k == "XDG_STATE_HOME")
            .map(|(_, d)| d.clone())
            .unwrap_or_else(|| runtime.path().join("xdg-state"));
        fs::create_dir_all(state.join("victi-shell")).unwrap();
        fs::write(state.join("victi-shell/welcome-done"), "scenario\n").unwrap();
        command.env("XDG_STATE_HOME", &state);
        // The launcher looks up what it is not told on PATH: tell it
        // everything, and name what is missing so it is skipped.
        let missing = runtime.path().join("not-installed");
        command
            .arg("--lock")
            .arg(bin.lock.as_deref().unwrap_or(&missing.join("victi-lock")))
            .arg("--portal")
            .arg(
                bin.portal
                    .as_deref()
                    .unwrap_or(&missing.join("victi-portal")),
            )
            // Never a sleep inhibitor on the machine's logind.
            .args(["--lock-arg", "--no-lock-before-sleep"])
            .env("VICTI_LOCK_TEST_PASSWORD", TEST_PASSWORD);
        if let Some(seconds) = options.lock_idle_after {
            command.args(["--lock-idle-after", &seconds.to_string()]);
        }
        match options.outputs {
            Some(specs) => command.args(["--limen-arg", "--outputs", "--limen-arg", specs]),
            None => command.args(["--size", "1280x720"]),
        };
        let debug_socket = runtime.path().join(DEBUG_SOCKET);
        command
            .args(["--socket", SOCKET])
            .arg("--limen-arg")
            .arg("--debug-socket")
            .arg("--limen-arg")
            .arg(&debug_socket)
            .args(options.args)
            .envs(options.env.iter().copied())
            .arg("--limen")
            .arg(&bin.limen)
            .arg("--metator")
            .arg(&bin.metator)
            .arg("--shell")
            .arg(&bin.shell)
            .arg("--scaena")
            .arg(&bin.scaena)
            .arg("--scenes")
            .arg(&bin.scenes)
            .arg("--config-dir")
            .arg(&config)
            .stdin(Stdio::null());
        let (stdout, stderr) = log_file(out, "session.log");
        command.stdout(stdout).stderr(stderr);
        let launcher = command.spawn().expect("starting victi-session");

        let mut session = Session {
            bin,
            out: out.to_path_buf(),
            runtime,
            launcher: Some(launcher),
            debug: None,
            stubs: Vec::new(),
            services,
            logind,
            home_env,
        };
        let socket = session.runtime.path().join(DEBUG_SOCKET);
        let deadline = Instant::now() + TIMEOUT;
        loop {
            if let Ok(stream) = UnixStream::connect(&socket) {
                stream.set_read_timeout(Some(TIMEOUT)).unwrap();
                session.debug = Some(BufReader::new(stream));
                break;
            }
            session.check_alive();
            if Instant::now() > deadline {
                session.fail("limen's debug socket never appeared");
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        session.wait_for("a window manager to bind", |s| s["wm"]["bound"] == true);
        session
    }

    pub fn runtime_dir(&self) -> &Path {
        self.runtime.path()
    }

    /// The fake logind of the session, if python3's dbus module is there.
    pub fn logind(&mut self) -> Option<&mut FakeLogind> {
        self.logind.as_mut()
    }

    /// What the fake `loginctl` was asked, a line per call.
    pub fn loginctl_calls(&self) -> Vec<String> {
        fs::read_to_string(self.runtime.path().join("loginctl.log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// Waits for the launcher to end by itself (limen gone); its status.
    pub fn wait_exit(&mut self) -> std::process::ExitStatus {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            if let Some(launcher) = &mut self.launcher
                && let Ok(Some(status)) = launcher.try_wait()
            {
                self.launcher = None;
                self.debug = None;
                return status;
            }
            if Instant::now() > deadline {
                self.fail("victi-session did not end");
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Checks that no process of the session is left (after
    /// [`Session::wait_exit`]); kills and fails on any.
    pub fn assert_nothing_left(&mut self) {
        for stub in &mut self.stubs {
            stub.kill();
        }
        if let Some(services) = &mut self.services {
            services.stop();
        }
        if let Some(logind) = &mut self.logind {
            logind.stop();
        }
        let pids: Vec<(String, i32)> = self.started();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let mut left = processes_with_runtime_dir(self.runtime.path());
            for (what, pid) in &pids {
                if alive(*pid) && !left.iter().any(|(p, _)| p == pid) {
                    left.push((*pid, what.clone()));
                }
            }
            if left.is_empty() {
                return;
            }
            if Instant::now() > deadline {
                for (pid, _) in &left {
                    unsafe {
                        libc::kill(*pid, libc::SIGKILL);
                    }
                }
                self.fail(&format!("processes left after the session ended: {left:?}"));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// The address of the session's private bus, if it has one.
    pub fn bus_address(&self) -> Option<String> {
        self.services.as_ref().map(|s| s.address.clone())
    }

    /// Starts a program with the session's environment (its runtime
    /// directory, its display and X display, its bus) and waits for it.
    pub fn run(&self, program: &str, args: &[&str]) -> std::process::Output {
        let mut command = session_command(Path::new(program), self.runtime.path());
        if let Some(services) = &self.services {
            services.private_env(&mut command, self.runtime.path());
        }
        command
            .envs(self.home_env.iter().map(|(k, v)| (k, v)))
            .env("WAYLAND_DISPLAY", SOCKET)
            .args(args)
            .stdin(Stdio::null())
            .output()
            .unwrap_or_else(|e| self.fail(&format!("running {program}: {e}")))
    }

    /// Starts an X11 program on limen's X display as a client of the
    /// session; it is stopped with the session.
    pub fn open_x_window(&mut self, display: &str, app_id: &str, program: &str, args: &[&str]) {
        let mut command = session_command(Path::new(program), self.runtime.path());
        command
            .env("DISPLAY", display)
            .args(args)
            .stdin(Stdio::null());
        let (stdout, stderr) = log_file(&self.out, &format!("x-{app_id}.log"));
        command.stdout(stdout).stderr(stderr);
        let child = command
            .spawn()
            .unwrap_or_else(|e| self.fail(&format!("starting {program}: {e}")));
        self.stubs.push(Stub {
            app_id: app_id.to_string(),
            child,
        });
    }

    /// The launcher's log (its own lines and those of every part).
    pub fn log(&self) -> String {
        fs::read_to_string(self.out.join("session.log")).unwrap_or_default()
    }

    /// Waits until the launcher's log satisfies `ready`.
    pub fn wait_log(&mut self, what: &str, ready: impl Fn(&str) -> bool) {
        let deadline = Instant::now() + TIMEOUT;
        while !ready(&self.log()) {
            self.check_alive();
            if Instant::now() > deadline {
                self.fail(&format!("timed out waiting for {what} in the log"));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// The processes the launcher says it started, as `(what, pid)`, in
    /// order; `what` is the program's name, with `--lock-now` for a lock
    /// take-over.
    pub fn started(&self) -> Vec<(String, i32)> {
        started_in(&self.log())
    }

    /// The pid of the latest start of `what` (see [`Session::started`]).
    pub fn pid_of(&self, what: &str) -> i32 {
        self.started()
            .into_iter()
            .rev()
            .find(|(w, _)| w == what)
            .map(|(_, pid)| pid)
            .unwrap_or_else(|| self.fail(&format!("the launcher never started {what}")))
    }

    /// SIGKILLs the latest `what` the launcher started; returns its pid.
    pub fn kill_part(&mut self, what: &str) -> i32 {
        let pid = self.pid_of(what);
        unsafe {
            libc::kill(pid, libc::SIGKILL);
        }
        pid
    }

    /// Sends one request to metator through `metator msg`; fails on an error.
    pub fn metator(&mut self, request: &[&str]) -> Value {
        let output = Command::new(&self.bin.metator)
            .arg("msg")
            .args(request)
            .env(
                "METATOR_SOCKET",
                self.runtime.path().join(format!("metator-{SOCKET}.sock")),
            )
            .stdin(Stdio::null())
            .output()
            .expect("running metator msg");
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        if !output.status.success() {
            self.fail(&format!(
                "metator msg {request:?} failed: {}{}",
                text,
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        serde_json::from_str(text.trim())
            .unwrap_or_else(|e| self.fail(&format!("metator's reply is not JSON: {e}: {text}")))
    }

    /// Types lower-case letters and Enter through limen's debug socket.
    pub fn type_line(&mut self, text: &str) {
        self.type_text(text);
        self.debug(&format!("key {} press", key::ENTER));
        self.debug(&format!("key {} release", key::ENTER));
    }

    /// Types lower-case letters through limen's debug socket.
    pub fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            let code = key::letter(c);
            self.debug(&format!("key {code} press"));
            self.debug(&format!("key {code} release"));
        }
    }

    /// Moves the pointer to a point, waits until limen has settled there,
    /// and clicks the left button.
    pub fn click(&mut self, x: f64, y: f64) {
        self.debug(&format!("pointer {x} {y}"));
        self.wait_for("the pointer to settle", |_| true);
        self.debug(&format!("button {BTN_LEFT} press"));
        self.debug(&format!("button {BTN_LEFT} release"));
    }

    /// Starts a program of the scenario's own as a client of the session
    /// (for example `victi-lock --lock-now`, as a key binding would).
    pub fn spawn_client(&mut self, program: &Path, args: &[&str], log: &str) -> Child {
        self.spawn_client_with(program, args, &[], log)
    }

    /// [`Session::spawn_client`] with more variables; the program also gets
    /// the session's bus, if it has one.
    pub fn spawn_client_with(
        &mut self,
        program: &Path,
        args: &[&str],
        env: &[(&str, &str)],
        log: &str,
    ) -> Child {
        let mut command = session_command(program, self.runtime.path());
        if let Some(services) = &self.services {
            services.private_env(&mut command, self.runtime.path());
        }
        command.envs(env.iter().copied());
        command
            .env("WAYLAND_DISPLAY", SOCKET)
            .env("DBUS_SYSTEM_BUS_ADDRESS", self.system_bus())
            .env("VICTI_LOCK_TEST_PASSWORD", TEST_PASSWORD)
            .args(args)
            .stdin(Stdio::null());
        let (stdout, stderr) = log_file(&self.out, log);
        command.stdout(stdout).stderr(stderr);
        command.spawn().expect("starting a client")
    }

    /// A non-interactive screenshot from the session's victi-portal, asked
    /// as xdg-desktop-portal asks it (`frontend_call.py` takes the
    /// frontend's name for the call: victi-portal answers nobody else).
    /// `Some((response, uri))`; `None` without a private bus or python3's
    /// dbus module.
    pub fn portal_screenshot(&self, token: &str) -> Option<(u32, String)> {
        let address = self.bus_address()?;
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("frontend_call.py");
        let out = self.run("python3", &["-I", script.to_str()?, &address, token]);
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let rest = text.trim().strip_prefix("response ")?;
        let (code, uri) = rest.split_once(' ').unwrap_or((rest, ""));
        Some((code.parse().ok()?, uri.to_string()))
    }

    /// The address of the session's stand-in for the system bus.
    pub fn system_bus(&self) -> String {
        self.logind.as_ref().map_or_else(
            || format!("unix:path={}/no-system-bus", self.runtime.path().display()),
            |l| l.address.clone(),
        )
    }

    /// Panics, with the logs, if the launcher has exited.
    fn check_alive(&mut self) {
        if let Some(launcher) = &mut self.launcher
            && let Ok(Some(status)) = launcher.try_wait()
        {
            self.fail(&format!("victi-session exited early ({status})"));
        }
    }

    /// Fails the scenario with the end of the session's log.
    pub fn fail(&self, message: &str) -> ! {
        panic!(
            "{message}\n--- session.log (end) ---\n{}\n--- (logs and pictures in {}) ---",
            tail(&self.out.join("session.log"), 60),
            self.out.display()
        );
    }

    /// Sends one request to limen's debug socket; fails on an error reply.
    pub fn debug(&mut self, request: &str) -> Value {
        let Some(stream) = &mut self.debug else {
            self.fail("no debug connection");
        };
        let sent = writeln!(stream.get_mut(), "{request}");
        let mut line = String::new();
        let read = stream.read_line(&mut line);
        if sent.is_err() || read.is_err() || line.is_empty() {
            self.check_alive();
            self.fail(&format!(
                "limen's debug socket stopped answering ({request:?})"
            ));
        }
        let reply: Value = serde_json::from_str(&line)
            .unwrap_or_else(|e| self.fail(&format!("debug reply is not JSON: {e}: {line}")));
        if reply["ok"] != true {
            self.fail(&format!(
                "debug request {request:?} failed: {}",
                reply["error"]
            ));
        }
        reply
    }

    pub fn state(&mut self) -> Value {
        self.debug("state")
    }

    /// Polls the scene until `ready` holds for a settled state; returns it.
    pub fn wait_for(&mut self, what: &str, ready: impl Fn(&Value) -> bool) -> Value {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let state = self.state();
            if state["settled"] == true && ready(&state) {
                return state;
            }
            self.check_alive();
            if Instant::now() > deadline {
                let pretty = serde_json::to_string_pretty(&state).unwrap_or_default();
                self.fail(&format!(
                    "timed out waiting for {what}; last state:\n{pretty}"
                ));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Writes `NAME.json` (the scene) and `NAME.png` (the last frame) into
    /// the output directory and returns the picture.
    pub fn snapshot(&mut self, name: &str) -> Image {
        let dir = self.out.join(format!("{name}.dump"));
        let dir_text = dir.to_string_lossy().into_owned();
        self.debug(&format!("dump {dir_text}"));
        fs::rename(
            dir.join("state.json"),
            self.out.join(format!("{name}.json")),
        )
        .unwrap();
        let png = self.out.join(format!("{name}.png"));
        fs::rename(dir.join("frame.png"), &png).unwrap();
        let _ = fs::remove_dir(&dir);
        Image::load(&png)
    }

    /// Writes `NAME.png`, every output's last frame at its place in the
    /// layout (`screenshot-layout`), and returns it.
    pub fn snapshot_layout(&mut self, name: &str) -> Image {
        let png = self.out.join(format!("{name}.png"));
        let path = png.to_string_lossy().into_owned();
        self.debug(&format!("screenshot-layout {path}"));
        Image::load(&png)
    }

    /// Starts `xdg-desktop-portal` (the frontend) on the session's private
    /// bus, with victi-portal as the backend of `XDG_CURRENT_DESKTOP=victi`
    /// (`victi.portal` and `victi-portals.conf` from `VICTI_PORTAL_DATA`),
    /// and waits for `org.freedesktop.portal.Desktop`. It is stopped with the
    /// session's other services. `Err` says why it cannot be done here.
    pub fn start_portal_frontend(&mut self) -> Result<(), String> {
        const FRONTEND: &str = "/usr/lib/xdg-desktop-portal";
        if !Path::new(FRONTEND).exists() {
            return Err(format!("{FRONTEND} is not installed"));
        }
        let data = self
            .bin
            .portal_data
            .clone()
            .ok_or("VICTI_PORTAL_DATA is not set (victi-portal's data/)")?;
        let runtime = self.runtime.path().to_path_buf();
        let Some(services) = &mut self.services else {
            return Err("the session has no private bus".into());
        };
        let portals = runtime.join("portals");
        let conf = runtime.join("xdg-config/xdg-desktop-portal");
        for dir in [&portals, &conf] {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        // The configuration goes next to the portal file too: with
        // XDG_DESKTOP_PORTAL_DIR set, xdg-desktop-portal reads it there.
        for (from, to) in [
            ("victi.portal", portals.join("victi.portal")),
            ("victi-portals.conf", portals.join("victi-portals.conf")),
            ("victi-portals.conf", conf.join("victi-portals.conf")),
        ] {
            fs::copy(data.join(from), &to).map_err(|e| format!("{from}: {e}"))?;
        }
        let mut command = session_command(Path::new(FRONTEND), &runtime);
        services.private_env(&mut command, &runtime);
        let (stdout, stderr) = log_file(&self.out, "xdg-desktop-portal.log");
        command
            .env("XDG_CURRENT_DESKTOP", "victi")
            .env("XDG_DESKTOP_PORTAL_DIR", &portals)
            // Nothing of the machine's system bus (RealtimeKit, geoclue).
            .env(
                "DBUS_SYSTEM_BUS_ADDRESS",
                format!("unix:path={}/no-system-bus", runtime.display()),
            )
            .stdin(Stdio::null())
            .stdout(stdout)
            .stderr(stderr);
        let child = command.spawn().map_err(|e| format!("{FRONTEND}: {e}"))?;
        services.children.push(child);
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let owner = self.run(
                "busctl",
                &[
                    &format!("--address={}", self.bus_address().unwrap_or_default()),
                    "call",
                    "org.freedesktop.DBus",
                    "/org/freedesktop/DBus",
                    "org.freedesktop.DBus",
                    "NameHasOwner",
                    "s",
                    "org.freedesktop.portal.Desktop",
                ],
            );
            if String::from_utf8_lossy(&owner.stdout).trim() == "b true" {
                return Ok(());
            }
            if Instant::now() > deadline {
                self.fail("xdg-desktop-portal never took org.freedesktop.portal.Desktop");
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// The processes of the session whose command line has `needle` as one
    /// of its arguments.
    pub fn processes_with_arg(&self, needle: &str) -> Vec<i32> {
        processes_with_runtime_dir(self.runtime.path())
            .into_iter()
            .map(|(pid, _)| pid)
            .filter(|pid| {
                fs::read(format!("/proc/{pid}/cmdline"))
                    .is_ok_and(|c| c.split(|b| *b == 0).any(|a| a == needle.as_bytes()))
            })
            .collect()
    }

    /// Opens a window of the given colour (`rrggbb`) through `stub-client`
    /// and waits until it is shown.
    pub fn open_window(&mut self, app_id: &str, color: &str) -> usize {
        let mut command = session_command(&self.bin.stub_client, self.runtime.path());
        command
            .env("WAYLAND_DISPLAY", SOCKET)
            .args(["--window", &format!("{app_id}={color}")])
            .stdin(Stdio::null());
        let (stdout, stderr) = log_file(&self.out, &format!("stub-{app_id}.log"));
        command.stdout(stdout).stderr(stderr);
        let child = command.spawn().expect("starting stub-client");
        self.stubs.push(Stub {
            app_id: app_id.to_string(),
            child,
        });
        let id = app_id.to_string();
        self.wait_for(&format!("window {app_id} to be shown"), move |s| {
            window(s, &id).is_some_and(|w| w["visible"] == true)
        });
        self.stubs.len() - 1
    }

    pub fn stub(&mut self, app_id: &str) -> &mut Stub {
        self.stubs
            .iter_mut()
            .find(|s| s.app_id == app_id)
            .expect("no such stub")
    }

    /// Presses a chord: modifiers down, the key down and up, modifiers up.
    pub fn chord(&mut self, modifiers: &[u32], key: u32) {
        for m in modifiers {
            self.debug(&format!("key {m} press"));
        }
        self.debug(&format!("key {key} press"));
        self.debug(&format!("key {key} release"));
        for m in modifiers.iter().rev() {
            self.debug(&format!("key {m} release"));
        }
    }

    /// Stops the session (SIGTERM to the launcher), checks that it exits
    /// cleanly and that no process of the session is left.
    pub fn stop(mut self) {
        for stub in &mut self.stubs {
            stub.kill();
        }
        self.debug = None;
        let mut launcher = self.launcher.take().expect("the session runs");
        unsafe {
            libc::kill(launcher.id() as i32, libc::SIGTERM);
        }
        let deadline = Instant::now() + TIMEOUT;
        let status = loop {
            if let Ok(Some(status)) = launcher.try_wait() {
                break status;
            }
            if Instant::now() > deadline {
                let _ = launcher.kill();
                self.fail("victi-session did not stop on SIGTERM");
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        if !status.success() {
            self.fail(&format!("victi-session exited with {status}"));
        }
        if let Some(services) = &mut self.services {
            services.stop();
        }
        if let Some(logind) = &mut self.logind {
            logind.stop();
        }
        // victi-lock is not dumpable, so its environment cannot be read:
        // every process the launcher started is checked by its pid too.
        let pids: Vec<(String, i32)> = self.started();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let mut left = processes_with_runtime_dir(self.runtime.path());
            for (what, pid) in &pids {
                if alive(*pid) && !left.iter().any(|(p, _)| p == pid) {
                    left.push((*pid, what.clone()));
                }
            }
            if left.is_empty() {
                break;
            }
            if Instant::now() > deadline {
                for (pid, _) in &left {
                    unsafe {
                        libc::kill(*pid, libc::SIGKILL);
                    }
                }
                self.fail(&format!(
                    "processes left after the session stopped: {left:?}"
                ));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // Only after a failure: stop everything, as hard as needed.
        for stub in &mut self.stubs {
            stub.kill();
        }
        if let Some(services) = &mut self.services {
            services.stop();
        }
        if let Some(logind) = &mut self.logind {
            logind.stop();
        }
        if let Some(mut launcher) = self.launcher.take() {
            unsafe {
                libc::kill(launcher.id() as i32, libc::SIGTERM);
            }
            let deadline = Instant::now() + Duration::from_secs(10);
            while Instant::now() < deadline {
                if let Ok(Some(_)) = launcher.try_wait() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            let _ = launcher.kill();
            let _ = launcher.wait();
        }
        let logged =
            started_in(&fs::read_to_string(self.out.join("session.log")).unwrap_or_default());
        let pids = processes_with_runtime_dir(self.runtime.path())
            .into_iter()
            .map(|(pid, _)| pid)
            .chain(logged.into_iter().map(|(_, pid)| pid).filter(|p| alive(*p)));
        for pid in pids {
            unsafe {
                libc::kill(pid, libc::SIGKILL);
            }
        }
    }
}

/// Parses the launcher's `started NAME (pid N)` lines.
pub fn started_in(log: &str) -> Vec<(String, i32)> {
    log.lines()
        .filter_map(|l| {
            let rest = l.strip_prefix("victi-session: started ")?;
            let (what, pid) = rest.split_once(" (pid ")?;
            Some((what.to_string(), pid.trim_end_matches(')').parse().ok()?))
        })
        .collect()
}

/// Whether a process runs (exists and is not a zombie).
pub fn alive(pid: i32) -> bool {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    // The state follows the command name in parentheses.
    match stat.rsplit_once(')') {
        Some((_, rest)) => rest.split_whitespace().next() != Some("Z"),
        None => false,
    }
}

/// Processes of this user whose environment names `runtime` as
/// `XDG_RUNTIME_DIR`: everything a session started, however deep.
pub fn processes_with_runtime_dir(runtime: &Path) -> Vec<(i32, String)> {
    let wanted = format!("XDG_RUNTIME_DIR={}", runtime.display());
    let mut found = Vec::new();
    let Ok(entries) = fs::read_dir("/proc") else {
        return found;
    };
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|s| s.parse::<i32>().ok())
        else {
            continue;
        };
        if pid == std::process::id() as i32 {
            continue;
        }
        let Ok(environ) = fs::read(entry.path().join("environ")) else {
            continue;
        };
        if environ
            .split(|b| *b == 0)
            .any(|var| var == wanted.as_bytes())
        {
            let comm = fs::read_to_string(entry.path().join("comm")).unwrap_or_default();
            // A zombie has not been reaped yet but runs nothing.
            let stat = fs::read_to_string(entry.path().join("stat")).unwrap_or_default();
            if stat.split_whitespace().nth(2) == Some("Z") {
                continue;
            }
            found.push((pid, comm.trim().to_string()));
        }
    }
    found
}

// Reading the scene.

/// The window with this app id, if limen has it.
pub fn window<'a>(state: &'a Value, app_id: &str) -> Option<&'a Value> {
    state["windows"]
        .as_array()?
        .iter()
        .find(|w| w["app_id"] == app_id)
}

/// The layer surface with this namespace, if limen has it.
pub fn layer<'a>(state: &'a Value, namespace: &str) -> Option<&'a Value> {
    state["layers"]
        .as_array()?
        .iter()
        .find(|l| l["namespace"] == namespace)
}

/// A rectangle `[x, y, w, h]` from the scene, in whole pixels.
pub fn rect(value: &Value) -> [i32; 4] {
    let a = value.as_array().expect("a rectangle is an array");
    let n = |i: usize| a[i].as_f64().expect("a number").round() as i32;
    [n(0), n(1), n(2), n(3)]
}

/// metator's frames are part of a window's box (its slot or its free
/// geometry), so the content is inset by them: a tiled window has a 2 px
/// border on every side (metator's `Look::Border`), a free one a 32 px title
/// bar and 2 px sides (`Look::Full` at the default font size). `framed` and
/// `titled` turn a box into its content.
pub fn framed(r: [i32; 4]) -> [i32; 4] {
    [r[0] + 2, r[1] + 2, r[2] - 4, r[3] - 4]
}

/// See [`framed`].
pub fn titled(r: [i32; 4]) -> [i32; 4] {
    [r[0] + 2, r[1] + 32, r[2] - 4, r[3] - 34]
}

/// How far a frame's decoration surface reaches past the visible frame on
/// every side (metator's resize edges).
pub const FRAME_REACH: i32 = 8;

/// The centre of the close button of a titled frame, on screen, from the
/// decoration's box (`decoration`): the rightmost button of the default
/// layout (`:minimize,maximize,close`), 24 px, 6 px from the frame's side,
/// 4 px below its top (metator's `chrome::geometry::buttons`).
pub fn close_button(decoration: [i32; 4]) -> (f64, f64) {
    let [x, y, w, _] = decoration;
    let right = x + w - FRAME_REACH;
    (
        f64::from(right - 6 - 12),
        f64::from(y + FRAME_REACH + 4 + 12),
    )
}

/// The first mapped layer surface whose namespace starts with `prefix`
/// (the bar is `victi-bar-OUTPUT`).
pub fn layer_named<'a>(state: &'a Value, prefix: &str) -> Option<&'a Value> {
    state["layers"].as_array()?.iter().find(|l| {
        l["mapped"] == true
            && l["namespace"]
                .as_str()
                .is_some_and(|n| n.starts_with(prefix))
    })
}

/// The shell surfaces of the window manager (menu, switcher, overview).
pub fn shells(state: &Value) -> &[Value] {
    state["shells"].as_array().map_or(&[], Vec::as_slice)
}

/// The window's decoration (its frame) on screen, `[x, y, w, h]`: the
/// decoration surface's box, which includes the frame's invisible reach.
pub fn decoration(state: &Value, app_id: &str) -> Option<[i32; 4]> {
    let w = window(state, app_id)?;
    let d = w["decorations"].as_array()?.first()?;
    let [x, y, _, _] = rect(&w["rect"]);
    let n = |v: &Value| v.as_f64().map(|f| f.round() as i32);
    Some([
        x + n(&d["offset"][0])?,
        y + n(&d["offset"][1])?,
        n(&d["size"][0])?,
        n(&d["size"][1])?,
    ])
}

/// The app id of the window with keyboard focus.
pub fn focused(state: &Value) -> Option<String> {
    state["windows"]
        .as_array()?
        .iter()
        .find(|w| w["focused"] == true)
        .and_then(|w| w["app_id"].as_str().map(String::from))
}

// Pictures.

/// A frame read back from a PNG: 8-bit sRGB RGBA.
pub struct Image {
    pub width: u32,
    pub height: u32,
    pixels: Vec<u8>,
    pub path: PathBuf,
}

impl Image {
    pub fn load(path: &Path) -> Image {
        let file =
            fs::File::open(path).unwrap_or_else(|e| panic!("opening {}: {e}", path.display()));
        let mut decoder = png::Decoder::new(BufReader::new(file));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().expect("reading the PNG header");
        let mut buf = vec![0; reader.output_buffer_size().expect("image size")];
        let info = reader.next_frame(&mut buf).expect("decoding the PNG");
        buf.truncate(info.buffer_size());
        assert_eq!(info.color_type, png::ColorType::Rgba, "limen writes RGBA");
        Image {
            width: info.width,
            height: info.height,
            pixels: buf,
            path: path.to_path_buf(),
        }
    }

    pub fn pixel(&self, x: i32, y: i32) -> [u8; 3] {
        assert!(
            x >= 0 && y >= 0 && (x as u32) < self.width && (y as u32) < self.height,
            "pixel ({x}, {y}) is outside {}",
            self.path.display()
        );
        let i = ((y as u32 * self.width + x as u32) * 4) as usize;
        [self.pixels[i], self.pixels[i + 1], self.pixels[i + 2]]
    }

    /// Rec. 709 luma of a pixel, 0 to 255.
    pub fn luma(&self, x: i32, y: i32) -> f64 {
        let [r, g, b] = self.pixel(x, y);
        0.2126 * f64::from(r) + 0.7152 * f64::from(g) + 0.0722 * f64::from(b)
    }

    /// Asserts a colour at a pixel, each channel within `tolerance`.
    pub fn assert_color(&self, x: i32, y: i32, expected: [u8; 3], tolerance: u8, what: &str) {
        let got = self.pixel(x, y);
        let close = got
            .iter()
            .zip(expected)
            .all(|(g, e)| g.abs_diff(e) <= tolerance);
        assert!(
            close,
            "{what}: pixel ({x}, {y}) of {} is {got:?}, expected {expected:?} ± {tolerance}",
            self.path.display()
        );
    }

    /// Asserts that a rectangle of the screen is filled with one colour:
    /// its centre and points 12 px inside each corner (the part of it that
    /// is on screen; metator clips a framed window's content with rounded
    /// corners of 10 px, whose edge is blended).
    pub fn assert_filled(&self, r: [i32; 4], expected: [u8; 3], what: &str) {
        for (px, py) in self.fill_points(r, what) {
            self.assert_color(px, py, expected, 3, what);
        }
    }

    /// Whether [`Self::assert_filled`] would pass.
    pub fn is_filled(&self, r: [i32; 4], expected: [u8; 3]) -> bool {
        self.fill_points(r, "a region").into_iter().all(|(px, py)| {
            self.pixel(px, py)
                .iter()
                .zip(expected)
                .all(|(g, e)| g.abs_diff(e) <= 3)
        })
    }

    /// The points [`Self::assert_filled`] looks at: the corners 12 pixels
    /// in, and the middle.
    fn fill_points(&self, r: [i32; 4], what: &str) -> [(i32, i32); 5] {
        let [x, y, w, h] = r;
        let x0 = x.max(0) + 12;
        let y0 = y.max(0) + 12;
        let x1 = (x + w).min(self.width as i32) - 13;
        let y1 = (y + h).min(self.height as i32) - 13;
        assert!(x0 < x1 && y0 < y1, "{what}: {r:?} is not on screen");
        [
            (x0, y0),
            (x1, y0),
            (x0, y1),
            (x1, y1),
            ((x0 + x1) / 2, (y0 + y1) / 2),
        ]
    }

    /// The bounding box `[x0, y0, x1, y1]` (inclusive) of the pixels in a
    /// region whose luma is above `threshold`.
    pub fn bright_box(&self, region: [i32; 4], threshold: f64) -> Option<[i32; 4]> {
        let [x, y, w, h] = region;
        let mut found: Option<[i32; 4]> = None;
        for py in y..y + h {
            for px in x..x + w {
                if self.luma(px, py) > threshold {
                    found = Some(match found {
                        None => [px, py, px, py],
                        Some([a, b, c, d]) => [a.min(px), b.min(py), c.max(px), d.max(py)],
                    });
                }
            }
        }
        found
    }
}
