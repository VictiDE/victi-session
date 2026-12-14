//! Starting the parts in order, keeping them alive, and stopping them.
//! The rules are in docs/session.md.
//!
//! The launcher channel: when limen takes `--launcher-fd`, the launcher
//! keeps one end of a socket pair and limen gets the other. For every start
//! of metator and of the lock program the launcher makes a new socket pair,
//! sends one end to limen over the channel with the program's role (`w`,
//! `l`) and gives the program the other as `WAYLAND_SOCKET`: only these
//! connections may be the window manager or lock the session.

use std::{
    cell::RefCell,
    collections::VecDeque,
    io::{BufRead, BufReader, Read, Write},
    os::{
        fd::{AsRawFd, FromRawFd, RawFd},
        unix::{
            net::UnixStream,
            process::{CommandExt, ExitStatusExt},
        },
    },
    path::{Path, PathBuf},
    process::{Child, ChildStdout, Command, ExitStatus, Stdio},
    sync::{Arc, Mutex, mpsc},
    thread::sleep,
    time::{Duration, Instant},
};

use victi_init::{
    INIT_VAR, System,
    services::SessionServices,
    session::{SessionOf, end_login_session, login_session_of},
};

use crate::{
    config::{Config, LAUNCHER_VARS, OWN_BUS_VAR, PartId},
    find::Finder,
    keyring::{self, Keyring},
    request::{self, Requests},
    sys,
};

/// The role bytes of limen's launcher channel (limen's `protocol::launcher`).
const ROLE_WM: u8 = b'w';
const ROLE_LOCK: u8 = b'l';
/// The launcher channel's role for the portal's process (a pidfd): limen
/// counts that process's connections as VictiDE's own and protects its
/// consent dialog.
const ROLE_PORTAL: u8 = b'p';

/// limen's exit status when it stopped while the session was locked.
const LIMEN_EXIT_WHILE_LOCKED: i32 = 3;
/// limen's exit status when it found the launcher channel closed.
const LIMEN_EXIT_LAUNCHER_GONE: i32 = 4;

/// The variable that tells the parts where the launcher's request socket is.
pub const SESSION_SOCKET_VAR: &str = "VICTI_SESSION_SOCKET";

/// How long a client that asked for the lock waits for an answer at most.
const LOCK_REQUEST_PATIENCE: Duration = Duration::from_secs(60);

/// How often the start-up waits look again (limen, metator coming up).
const TICK: Duration = Duration::from_millis(20);

/// How long limen is given to exit once its end of the launcher channel is
/// found closed (it closes with limen), before the broken channel itself is
/// taken for the end of the session: limen's exit, if it comes, says why
/// (status 3: it stopped while the session was locked).
const LIMEN_GOING: Duration = Duration::from_secs(2);

/// The launcher's own process id, given to every part.
pub const SESSION_PID_VAR: &str = "VICTI_SESSION_PID";

/// The variables that describe the session to the user manager and D-Bus
/// (`VICTI_SESSION_PID` too: a D-Bus-activated part, the portal, then
/// carries it, and `--version --all` counts it as this session's).
const SESSION_VARS: [&str; 6] = [
    "WAYLAND_DISPLAY",
    "XDG_CURRENT_DESKTOP",
    "XDG_SESSION_TYPE",
    "XDG_SESSION_DESKTOP",
    "DESKTOP_SESSION",
    SESSION_PID_VAR,
];

macro_rules! log {
    ($($arg:tt)*) => { say(&format!($($arg)*)) };
}

/// `victi-session: TEXT` on stderr, the session's log, in one write: the
/// parts write to the same stderr, and `eprintln!` writes a line in pieces,
/// between which a line of theirs could land.
pub fn say(text: &str) {
    use std::io::Write;
    let line = format!("victi-session: {text}\n");
    let _ = std::io::stderr().lock().write_all(line.as_bytes());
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

/// What the lock programs said, over every start of them, and what limen
/// replied on the launcher channel (`L` a lock began, `U` unlocked):
/// whether the session is locked as far as the launcher knows. A lock
/// program that dies holding the lock leaves the session locked (limen
/// keeps it so), so this outlives the program that said it.
#[derive(Default, Clone, Copy)]
struct LockNote {
    /// `locking` or `locked` (or limen's `L`) came after the last
    /// `unlocked` (or limen's `U`).
    held: bool,
    /// `locked` came after the last `unlocked`: the compositor confirmed it.
    locked: bool,
}

/// The shell's end of the session's word on the lock: victi-shell is
/// handed the other end as `--lock-word-fd N` and believes the session
/// unlocked only from it (any program of the user can send it `session
/// unlocked`, or clear logind's `LockedHint`; none can reach this). Said
/// here: `locked` or `unlocked`, a line each time [`LockNote::held`]
/// changes, and what it is first, at every start of the shell.
#[derive(Default)]
struct ShellWord {
    out: Option<UnixStream>,
    /// What the shell was told last on `out`.
    said: Option<bool>,
}

impl ShellWord {
    /// A new start of the shell, with its end: told the lock state first.
    fn new_shell(&mut self, out: UnixStream, held: bool) {
        // A shell that stops reading never holds the launcher up for long.
        let _ = out.set_write_timeout(Some(Duration::from_secs(1)));
        self.out = Some(out);
        self.said = None;
        self.tell(held);
    }

    /// Tells the shell `held`, unless that is what it was told last.
    fn tell(&mut self, held: bool) {
        if self.said == Some(held) {
            return;
        }
        let Some(out) = &mut self.out else { return };
        let line: &[u8] = if held { b"locked\n" } else { b"unlocked\n" };
        match out.write_all(line) {
            Ok(()) => self.said = Some(held),
            Err(e) => {
                log!("cannot tell the shell the lock's state: {e}");
                // Gone (it is started again with a new one), or stuck.
                self.out = None;
            }
        }
    }
}

/// Tells the shell the lock state in `note`, as it is now.
fn tell_shell(note: &Mutex<LockNote>, word: &Mutex<ShellWord>) {
    let held = note.lock().map(|n| n.held).unwrap_or(true);
    if let Ok(mut w) = word.lock() {
        w.tell(held);
    }
}

/// What limen said on its standard output.
#[derive(Default)]
struct Heard {
    /// limen: the X display it announced (`DISPLAY=:N`).
    display: Option<String>,
    /// limen: it has said where its sockets are (`LIMEN_WM_DISPLAY=`),
    /// the last of its start-up lines but `DISPLAY=`.
    announced: bool,
    /// limen: where it writes the lock state (`LIMEN_STATE_FILE=`).
    state_file: Option<PathBuf>,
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
    LimenExited(String, ExitStatus),
    /// The launcher channel broke: limen is gone or no longer takes
    /// trusted clients, so nothing could lock the session again.
    ChannelLost,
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
    /// The init system and login manager, as victi-init found them.
    system: System,
    /// The session's services beside the parts, and its exported variables.
    services: RefCell<SessionServices>,
    /// The launcher's end of limen's launcher channel, when it is used.
    channel: Option<UnixStream>,
    /// The launcher's end of the lock word of the shell being started.
    word_end: Option<UnixStream>,
    /// limen's end, until limen is started with it.
    limen_end: Option<UnixStream>,
    /// The shell channel, when limen takes it (`shell-fd` among its
    /// features): limen's end until limen is started with it, and the
    /// shell's, a copy of which every start of the shell is handed
    /// (`--shell-fd N`): over it the shell hands limen its scenes'
    /// connections, by which limen knows VictiDE's own scenes and a look's.
    shell_channel: (Option<UnixStream>, Option<UnixStream>),
    /// Whether limen takes the portal's process on the launcher channel
    /// (`launcher-portal` among its features).
    portal_pidfd: bool,
    /// Set when sending over the channel found it broken.
    channel_lost: bool,
    /// The parts whose connections were handed to limen and not answered
    /// yet, oldest first: limen replies in order (`w`/`l` taken, `?` refused).
    handed: VecDeque<PartId>,
    /// limen closed its end of the channel (it is exiting): not read any more.
    channel_ended: bool,
    /// The launcher's request socket (`lock`), see `request.rs`.
    requests: Option<Requests>,
    /// Clients that asked for the lock, waiting for `locked`.
    lock_waiters: Vec<(UnixStream, Instant)>,
    lock_note: Arc<Mutex<LockNote>>,
    /// The shell's end of the lock word ([`ShellWord`]).
    shell_word: Arc<Mutex<ShellWord>>,
    /// How limen ended, when the launcher stopped it.
    limen_stopped: Option<ExitStatus>,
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
    let system = System::probe(
        cfg.init.as_deref(),
        Path::new("/run/systemd/system").is_dir(),
    );
    if let Some(note) = system.note() {
        log!("{note}");
    }
    // On systemd, as always: nothing to say.
    if system.forced() || !system.has_service_manager() {
        log!("init system: {}", system.describe());
    }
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
        services: RefCell::new(SessionServices::new(&system)),
        system,
        channel: None,
        word_end: None,
        limen_end: None,
        shell_channel: (None, None),
        portal_pidfd: false,
        channel_lost: false,
        handed: VecDeque::new(),
        channel_ended: false,
        requests: None,
        lock_waiters: Vec::new(),
        lock_note: Arc::new(Mutex::new(LockNote::default())),
        shell_word: Arc::new(Mutex::new(ShellWord::default())),
        limen_stopped: None,
        runtime_dir,
    };
    // The parts end the session by signalling this process (victi-shell's
    // "Log out" sends SIGTERM): they are told which one it is, since a part
    // is not always a direct child of the launcher.
    s.set_env(SESSION_PID_VAR, &std::process::id().to_string());
    // Every part asks victi-init the same way the launcher does.
    if let Some(init) = &cfg.init {
        s.set_env(INIT_VAR, init);
    }
    // No user manager to give a session bus: one of the session's own.
    if cfg.env_import && s.services.borrow().needs_own_bus() && !s.session_bus() {
        s.own_session_bus();
    }
    let (code, end) = match s.start() {
        Err(code) => (code, None),
        Ok(()) => {
            let end = s.supervise();
            let code = match &end {
                End::Signal => {
                    log!("stopping the session on request");
                    0
                }
                End::LimenExited(how, status) => {
                    if status.code() == Some(LIMEN_EXIT_LAUNCHER_GONE) {
                        log!(
                            "limen exited ({how}): it found the launcher channel closed; \
                             the session ends"
                        );
                    } else {
                        log!("limen exited ({how}); the session ends");
                    }
                    u8::from(!status.success())
                }
                End::ChannelLost => {
                    log!(
                        "the launcher channel to limen is broken: no lock program could \
                         lock the session again; the session ends"
                    );
                    1
                }
                End::NothingLeft => {
                    log!("no part is left running; the session ends");
                    1
                }
            };
            (code, Some(end))
        }
    };
    s.read_replies();
    let state_file = s.limen_state_file();
    let noted = s.note().held;
    s.shutdown();
    // What limen wrote down last (`locked` at a lock, `unlocked` at the
    // unlock), whichever way it ended: a crash or a signal says nothing
    // itself. The launcher's own note (the lock program's word, limen's
    // `L`/`U`) counts too: either saying locked is enough.
    let written = state_file.as_deref().and_then(state_file_says_locked);
    if written == Some(true) && !noted {
        log!("limen's state file says the session was locked");
    }
    let held = noted || written == Some(true);
    // limen stopped by the launcher: how it ended says why too (status 3).
    if let (Some(End::Signal | End::ChannelLost), Some(status)) = (&end, s.limen_stopped) {
        log!("limen ended ({})", describe(status));
    }
    let locked_end = end
        .as_ref()
        .is_some_and(|end| ended_while_locked(end, held, s.limen_stopped));
    for (waiter, _) in s.lock_waiters.drain(..) {
        request::answer(&waiter, "error: the session ended");
    }
    s.requests = None;
    if locked_end {
        s.end_login_session();
    }
    if let Some(dir) = s.programs_dir.as_ref().and_then(|d| d.parent()) {
        let _ = std::fs::remove_dir_all(dir);
    }
    code
}

/// Whether the session ended while it was locked, so that the login
/// session must end too: never an unlocked desktop, nor a console, after a
/// locked one. `held`: the session was known to be locked (the lock
/// program's word, limen's `L`, its state file); `limen_stopped`: how limen
/// ended when the launcher stopped it.
fn ended_while_locked(end: &End, held: bool, limen_stopped: Option<ExitStatus>) -> bool {
    match end {
        End::LimenExited(_, status) => stopped_while_locked(*status, held),
        // Stopped by the launcher (a signal, the channel lost): limen says
        // with its status whether it was locked; the notes too.
        End::Signal | End::ChannelLost => {
            held || limen_stopped.is_some_and(|st| stopped_while_locked(st, held))
        }
        End::NothingLeft => false,
    }
}

/// Whether limen, ended with `status`, stopped while the session was
/// locked: it says so itself (exit status 3), or it crashed (a signal, any
/// failure) while the session was known to be locked (`held`: the lock
/// program's word, limen's `L` on the channel, or its state file). A clean
/// exit is limen's word that it was not locked.
fn stopped_while_locked(status: ExitStatus, held: bool) -> bool {
    status.code() == Some(LIMEN_EXIT_WHILE_LOCKED) || (held && !status.success())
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
        // X-victi is the name desktop entries can use and still pass
        // desktop-file-validate (victi is not a registered name).
        ("XDG_CURRENT_DESKTOP", "victi:X-victi"),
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

/// Runs `program ARG` (limen's capability probes) for at most 5 s; its exit
/// status, standard output and standard error. `None` if it could not run.
fn probe(program: &Path, arg: &str) -> Option<(ExitStatus, String, String)> {
    let spawned = Command::new(program)
        .arg(arg)
        .env_remove("WAYLAND_SOCKET")
        .env_remove("WAYLAND_DISPLAY")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn();
    let mut child = match spawned {
        Ok(c) => c,
        Err(e) => {
            log!("cannot run {} {arg}: {e}", program.display());
            return None;
        }
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => sleep(Duration::from_millis(10)),
            _ => {
                log!("{} {arg} did not end within 5 s", program.display());
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    let (mut out, mut err) = (String::new(), String::new());
    if let Some(mut o) = child.stdout.take() {
        let _ = o.read_to_string(&mut out);
    }
    if let Some(mut e) = child.stderr.take() {
        let _ = e.read_to_string(&mut err);
    }
    Some((status, out, err))
}

/// The optional features the limen at `program` lists (`limen --features`:
/// status 0, one name per line), or `None` for a limen that has no such
/// probe (older ones).
fn limen_features(program: &Path) -> Option<Vec<String>> {
    match probe(program, "--features")? {
        (status, out, _) if status.success() => Some(
            out.lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect(),
        ),
        _ => None,
    }
}

/// Whether the limen at `program` takes the launcher channel
/// (`--launcher-fd`): `--features` lists `launcher-fd`; a limen without
/// `--features` is asked for its `--help`, which names the option if it has
/// it. Older limens do not.
fn limen_takes_channel(program: &Path) -> bool {
    if let Some(features) = limen_features(program) {
        return features.iter().any(|f| f == "launcher-fd");
    }
    probe(program, "--help")
        .is_some_and(|(_, out, err)| out.contains("--launcher-fd") || err.contains("--launcher-fd"))
}

/// What limen's state file says (`LIMEN_STATE_FILE=`, `locked` or
/// `unlocked`): `Some(true)` for `locked`, `None` if it cannot be read or
/// says something else.
fn state_file_says_locked(path: &Path) -> Option<bool> {
    match std::fs::read_to_string(path).ok()?.trim() {
        "locked" => Some(true),
        "unlocked" => Some(false),
        _ => None,
    }
}

impl Session<'_> {
    fn note(&self) -> LockNote {
        self.lock_note.lock().map(|n| *n).unwrap_or_default()
    }

    /// Where limen said it writes the lock state (`LIMEN_STATE_FILE=`).
    fn limen_state_file(&self) -> Option<PathBuf> {
        self.parts[self.index(PartId::Limen)]
            .watch
            .as_ref()
            .and_then(|w| w.heard.lock().ok()?.state_file.clone())
    }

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

    /// Listens on `$XDG_RUNTIME_DIR/victi-session-<socket>.sock` for the
    /// parts' requests (`request.rs`) and tells them where
    /// (`VICTI_SESSION_SOCKET`).
    fn listen_requests(&mut self) {
        let Some(runtime) = &self.runtime_dir else {
            log!(
                "no XDG_RUNTIME_DIR: no request socket; a plain victi-lock can only ask the lock daemon"
            );
            return;
        };
        let name = Path::new(&self.cfg.socket)
            .file_name()
            .map_or_else(|| "session".into(), |n| n.to_string_lossy().into_owned());
        let path = runtime.join(format!("victi-session-{name}.sock"));
        match Requests::bind(&path) {
            Ok(r) => {
                self.set_env(SESSION_SOCKET_VAR, &path.to_string_lossy());
                self.requests = Some(r);
            }
            Err(e) => log!(
                "cannot listen at {}: {e}; a plain victi-lock can only ask the lock daemon",
                path.display()
            ),
        }
    }

    // ---- start-up -------------------------------------------------------

    fn start(&mut self) -> Result<(), u8> {
        let cfg = self.cfg;
        let main_socket = self.socket_path(&cfg.socket);
        let wm_socket = self.socket_path(&cfg.wm_socket_name());
        self.set_env("WAYLAND_DISPLAY", &cfg.socket);

        // 1. limen, and wait until it serves.
        if cfg.selected(PartId::Limen) {
            let Some(program) = self.part(PartId::Limen).program.clone() else {
                log!(
                    "limen is not installed ({}); there is no session without it",
                    cfg.program(PartId::Limen).unwrap_or("not on PATH")
                );
                return Err(1);
            };
            let channel = if !cfg.launcher_channel {
                log!(
                    "--no-launcher-channel: any program of the user may lock the session \
                     and become the window manager (limen's -wm socket)"
                );
                false
            } else if limen_takes_channel(&program) {
                true
            } else {
                log!(
                    "{} does not take --launcher-fd: started without the launcher \
                     channel; any program of the user may lock the session and become the \
                     window manager (limen's -wm socket)",
                    program.display()
                );
                false
            };
            let sockets: Vec<&PathBuf> = if channel {
                vec![&main_socket]
            } else {
                vec![&main_socket, &wm_socket]
            };
            for path in sockets {
                if sys::socket_accepts(path) {
                    log!(
                        "{} is already served by another process; not starting",
                        path.display()
                    );
                    return Err(1);
                }
            }
            if channel {
                // Both ends close-on-exec: limen's is let through to limen
                // alone (`spawn`).
                match UnixStream::pair() {
                    Ok((ours, limens)) => {
                        let _ = ours.set_write_timeout(Some(Duration::from_secs(2)));
                        self.channel = Some(ours);
                        self.limen_end = Some(limens);
                    }
                    Err(e) => {
                        log!("cannot make the launcher channel: {e}");
                        return Err(1);
                    }
                }
            }
            // The shell channel, both ends close-on-exec: each let through
            // to its part alone (`spawn`).
            self.portal_pidfd = self.channel.is_some()
                && limen_features(&program)
                    .is_some_and(|f| f.iter().any(|f| f == "launcher-portal"));
            if limen_features(&program).is_some_and(|f| f.iter().any(|f| f == "shell-fd")) {
                match UnixStream::pair() {
                    Ok((limens, shells)) => self.shell_channel = (Some(limens), Some(shells)),
                    Err(e) => log!(
                        "cannot make the shell channel: {e}; limen counts none of the shell's \
                         scenes as VictiDE's own"
                    ),
                }
            } else {
                log!(
                    "{} does not take --shell-fd: limen counts none of the shell's scenes as \
                     VictiDE's own (no dialog of theirs is protected)",
                    program.display()
                );
            }
            self.link_programs();
            self.listen_requests();
            log!(
                "backend {}, socket {}{}",
                cfg.backend,
                cfg.socket,
                if channel {
                    ", the launcher channel: only the session's metator and lock \
                     program are trusted"
                } else {
                    ""
                }
            );
            self.started.push(self.index(PartId::Limen));
            if !self.spawn(PartId::Limen) {
                log!("cannot start limen");
                return Err(1);
            }
            let wm = (!channel).then_some(wm_socket.as_path());
            self.wait_ready(&main_socket, wm)?;
            self.wait_announced()?;
            self.take_display();
        } else {
            self.link_programs();
            self.listen_requests();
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

        // 2b. The password store PAM opened at login (crate::keyring).
        if cfg.env_import && !sys::stop_requested() {
            self.start_keyring();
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

        // 5. User services and autostart: the user manager's, or the launcher's.
        if cfg.env_import && !sys::stop_requested() {
            let desktops = self
                .env_value("XDG_CURRENT_DESKTOP")
                .unwrap_or_default()
                .to_string();
            let (_, lines) = self.services.borrow_mut().start(&Tools(self), &desktops);
            for line in lines {
                log!("{line}");
            }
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

    /// Waits until limen serves: its client socket accepts a connection and,
    /// without the launcher channel, its window-manager socket exists. That
    /// one is not connected to: limen serves one process at a time there,
    /// and a probe would make metator wait until limen has seen it go.
    fn wait_ready(&mut self, main_socket: &Path, wm_socket: Option<&Path>) -> Result<(), u8> {
        let deadline = Instant::now() + self.cfg.ready_timeout;
        loop {
            if sys::stop_requested() {
                return Err(0);
            }
            if let Some((how, _)) = self.poll_exit(PartId::Limen) {
                log!("limen exited before it was ready ({how})");
                return Err(1);
            }
            if wm_socket.is_none_or(sys::is_socket) && sys::socket_accepts(main_socket) {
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
        self.services
            .borrow_mut()
            .export_environment(&Tools(self), names);
    }

    /// Runs the launcher again under `dbus-run-session`, for a session bus
    /// where no user manager gives one. Returns only if that cannot be
    /// done, and says why; the session then goes on without a bus.
    fn own_session_bus(&self) {
        if std::env::var_os(OWN_BUS_VAR).is_some() {
            log!("no session bus answers even under dbus-run-session; going on without one");
            return;
        }
        let Some(tool) = sys::resolve("dbus-run-session") else {
            log!(
                "no session bus answers and dbus-run-session is not installed: the portal, \
                 the tray and notifications will not work"
            );
            return;
        };
        let me = match std::env::current_exe() {
            Ok(me) => me,
            Err(e) => {
                log!("no session bus answers, and this program cannot find itself ({e})");
                return;
            }
        };
        log!(
            "no session bus answers and no user manager gives one: starting one (dbus-run-session)"
        );
        let e = Command::new(tool)
            .arg("--")
            .arg(me)
            .args(std::env::args_os().skip(1))
            .env(OWN_BUS_VAR, "1")
            .exec();
        log!("cannot run dbus-run-session: {e}; going on without a session bus");
    }

    /// Starts an autostart entry in the session's environment, as a part
    /// but in a process group of its own, with standard input closed.
    fn spawn_autostart(&self, argv: &[String]) -> std::io::Result<Child> {
        let (program, args) = argv
            .split_first()
            .ok_or_else(|| std::io::Error::other("nothing to run"))?;
        let mut cmd = Command::new(program);
        cmd.args(args);
        for var in LAUNCHER_VARS {
            cmd.env_remove(var);
        }
        cmd.env_remove(SESSION_SOCKET_VAR);
        cmd.envs(self.env.iter().map(|(k, v)| (k, v)));
        if self.env_value("DISPLAY").is_none() {
            cmd.env_remove("DISPLAY");
        }
        for var in ["LIMEN_WM_DISPLAY", "METATOR_SOCKET", "WAYLAND_SOCKET"] {
            cmd.env_remove(var);
        }
        cmd.stdin(Stdio::null()).process_group(0).spawn()
    }

    /// The session's password store (crate::keyring): its components
    /// started and its variables given to the parts and imported. Never
    /// fails the session: a store that is missing or does not answer is
    /// said in one line, and programs then start their own or ask.
    fn start_keyring(&mut self) {
        let cfg = self.cfg;
        match cfg.keyring {
            Keyring::None => {
                log!("keyring: none (--keyring none): programs that keep passwords start their own")
            }
            Keyring::Kwallet => {
                let Some(init) = keyring::KWALLET_INIT
                    .iter()
                    .map(Path::new)
                    .find(|p| p.exists())
                else {
                    log!(
                        "keyring: kwallet: pam_kwallet_init (kwallet-pam) is not installed; the wallet asks for its password"
                    );
                    return;
                };
                let init = init.to_string_lossy().into_owned();
                self.run_tool(&init, &[], cfg.grace);
            }
            Keyring::Gnome => {
                let Some(daemon) = sys::resolve("gnome-keyring-daemon") else {
                    log!(
                        "keyring: gnome-keyring-daemon is not installed: no Secret Service unless a program brings one"
                    );
                    return;
                };
                let components = format!("--components={}", cfg.keyring_components.join(","));
                let mut vars = match keyring::output_of(
                    &daemon,
                    &["--start", &components],
                    &self.env,
                    cfg.grace,
                ) {
                    Ok(out) => keyring::variables(&out, &cfg.keyring_components),
                    Err(e) => {
                        log!("keyring: {e}");
                        return;
                    }
                };
                if !vars.iter().any(|(n, _)| n == "SSH_AUTH_SOCK")
                    && let Some(sock) = keyring::gcr_ssh_socket(
                        self.runtime_dir.as_deref(),
                        &cfg.keyring_components,
                    )
                {
                    vars.push(("SSH_AUTH_SOCK".into(), sock.to_string_lossy().into_owned()));
                }
                log!(
                    "keyring: gnome-keyring-daemon --start {components}{}",
                    vars.iter()
                        .map(|(n, v)| format!(", {n}={v}"))
                        .collect::<String>()
                );
                for (n, v) in &vars {
                    self.set_env(n, v);
                }
                let names: Vec<String> = vars.into_iter().map(|(n, _)| n).collect();
                if !names.is_empty() {
                    let names: Vec<&str> = names.iter().map(String::as_str).collect();
                    self.import_environment(&names);
                }
            }
        }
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

    /// The command of a part. `fd`: the descriptor the part is handed (limen:
    /// its end of the launcher channel; metator and the lock: their
    /// connection to limen).
    fn build(&self, id: PartId, fd: Option<RawFd>, shell_fd: Option<RawFd>) -> Command {
        let cfg = self.cfg;
        let part = &self.parts[self.index(id)];
        let mut cmd = Command::new(part.program.as_deref().expect("a found program"));
        for var in LAUNCHER_VARS {
            cmd.env_remove(var);
        }
        // Set again below when the launcher listens.
        cmd.env_remove(SESSION_SOCKET_VAR);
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
                cmd.args(["--backend", &cfg.backend, "--socket", &cfg.socket]);
                match fd {
                    // The window manager and the lock come over the channel;
                    // limen binds no window-manager socket.
                    Some(fd) => cmd.args(["--launcher-fd", &fd.to_string()]),
                    None => cmd.args(["--wm-socket", &cfg.wm_socket_name()]),
                };
                // The shell's scenes come over the shell channel.
                if let Some(fd) = shell_fd {
                    cmd.args(["--shell-fd", &fd.to_string()]);
                }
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
                match fd {
                    // Its connection is the one handed to limen as the
                    // window manager's (WAYLAND_SOCKET, which wayland-client
                    // takes first); WAYLAND_DISPLAY is the ordinary socket,
                    // for anything else in metator that connects.
                    Some(fd) => cmd.env("WAYLAND_SOCKET", fd.to_string()),
                    // Without the channel: limen's window-manager socket.
                    None => cmd
                        .env("WAYLAND_DISPLAY", cfg.wm_socket_name())
                        .env("LIMEN_WM_DISPLAY", cfg.wm_socket_name()),
                };
                // The programs its key bindings start get the ordinary
                // socket, which it is told rather than left to guess.
                cmd.env("METATOR_CLIENT_DISPLAY", &cfg.socket)
                    .env("METATOR_SOCKET", &self.metator_socket);
            }
            PartId::Shell => {
                cmd.arg("--scenes")
                    .arg(&self.scenes)
                    .args(["--scaena", &self.scaena]);
                config_dir(&mut cmd);
                cmd.env("METATOR_SOCKET", &self.metator_socket);
                // The session's word on the lock ([`ShellWord`]).
                if let Some(fd) = fd {
                    cmd.args(["--lock-word-fd", &fd.to_string()]);
                }
                // Its end of the shell channel.
                if let Some(fd) = shell_fd {
                    cmd.args(["--shell-fd", &fd.to_string()]);
                }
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
                // The connection limen was handed as the lock program's.
                if let Some(fd) = fd {
                    cmd.env("WAYLAND_SOCKET", fd.to_string());
                }
            }
            PartId::Portal => {
                // The Settings portal answers from victi.toml and limen.toml there.
                config_dir(&mut cmd);
            }
        }
        cmd
    }

    /// The descriptor a part is to be handed: limen its end of the channel;
    /// metator and the lock, when the channel is used, a fresh connection
    /// whose other end was just sent to limen with their role. `Err(())`:
    /// the part cannot be started now.
    fn handed(&mut self, id: PartId) -> Result<Option<UnixStream>, ()> {
        let role = match id {
            PartId::Limen => return Ok(self.limen_end.take()),
            // The shell's end of the lock word; the launcher's is kept
            // aside until the shell has started ([`Session::spawn`]).
            PartId::Shell => {
                return match UnixStream::pair() {
                    Ok((ours, theirs)) => {
                        self.word_end = Some(ours);
                        Ok(Some(theirs))
                    }
                    // Never a shell without it: it would believe an unlock
                    // from the lock program's own message.
                    Err(e) => {
                        log!("cannot make the shell's lock word: {e}");
                        Err(())
                    }
                };
            }
            PartId::Metator => ROLE_WM,
            PartId::Lock => ROLE_LOCK,
            _ => return Ok(None),
        };
        let Some(channel) = &self.channel else {
            return Ok(None);
        };
        let (limens, theirs) = match UnixStream::pair() {
            Ok(pair) => pair,
            Err(e) => {
                log!("cannot make a connection for {}: {e}", id.name());
                return Err(());
            }
        };
        match sys::send_with_fd(channel, role, limens.as_raw_fd()) {
            // limen has its own copy now; this one closes here.
            Ok(()) => {
                self.handed.push_back(id);
                Ok(Some(theirs))
            }
            Err(e) => {
                use std::io::ErrorKind::{BrokenPipe, ConnectionReset, NotConnected};
                if matches!(e.kind(), BrokenPipe | ConnectionReset | NotConnected) {
                    log!("the launcher channel is closed ({e}): limen is gone");
                    self.channel_lost = true;
                } else {
                    log!("cannot hand {}'s connection to limen: {e}", id.name());
                }
                Err(())
            }
        }
    }

    /// Hands limen the portal's process (a pidfd of it) on the launcher
    /// channel, when limen takes it: limen then counts that process's
    /// connections as VictiDE's own and protects its consent dialog. The
    /// portal makes a connection per picker it shows, so it is known by its
    /// process; a pidfd names that process, never a later one with its
    /// number.
    fn hand_portal(&mut self, pid: u32) {
        if !self.portal_pidfd {
            return;
        }
        let Some(channel) = &self.channel else {
            return;
        };
        // SAFETY: pidfd_open of a child of ours, not reaped yet.
        let raw = unsafe { libc::syscall(libc::SYS_pidfd_open, pid as libc::pid_t, 0) };
        if raw < 0 {
            log!(
                "cannot name the portal's process to limen: {}",
                std::io::Error::last_os_error()
            );
            return;
        }
        // SAFETY: a new descriptor of ours.
        let pidfd = unsafe { std::os::fd::OwnedFd::from_raw_fd(raw as RawFd) };
        match sys::send_with_fd(channel, ROLE_PORTAL, pidfd.as_raw_fd()) {
            Ok(()) => self.handed.push_back(PartId::Portal),
            Err(e) => log!("cannot name the portal's process to limen: {e}"),
        }
    }

    /// Starts the part; false if the program could not be run.
    fn spawn(&mut self, id: PartId) -> bool {
        let Ok(handed) = self.handed(id) else {
            return false;
        };
        let fd = handed.as_ref().map(AsRawFd::as_raw_fd);
        // The shell channel: limen's end once, a copy of the shell's end
        // for each start of the shell.
        let shell_end: Option<UnixStream> = match id {
            PartId::Limen => self.shell_channel.0.take(),
            PartId::Shell => self
                .shell_channel
                .1
                .as_ref()
                .and_then(|end| end.try_clone().ok()),
            _ => None,
        };
        let shell_fd = shell_end.as_ref().map(AsRawFd::as_raw_fd);
        let mut cmd = self.build(id, fd, shell_fd);
        let watched = matches!(id, PartId::Limen | PartId::Lock);
        cmd.stdin(Stdio::null()).process_group(0);
        if watched {
            cmd.stdout(Stdio::piped());
        }
        // SAFETY: only prctl and fcntl, which are async-signal-safe, run
        // between fork and exec.
        #[cfg(target_os = "linux")]
        unsafe {
            cmd.pre_exec(move || {
                // If the launcher dies without cleaning up, no part outlives it.
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                // The descriptors this part is meant to have; every other of
                // the launcher's is close-on-exec.
                if let Some(fd) = fd {
                    sys::inherit(fd)?;
                }
                if let Some(fd) = shell_fd {
                    sys::inherit(fd)?;
                }
                Ok(())
            });
        }
        let spawned = cmd.spawn();
        // The child has its copy (or failed): the launcher keeps none.
        drop(handed);
        drop(shell_end);
        let word_end = self.word_end.take();
        if let (Ok(_), Some(end)) = (&spawned, word_end) {
            let held = self.note().held;
            if let Ok(mut w) = self.shell_word.lock() {
                w.new_shell(end, held);
            }
        }
        match spawned {
            Ok(mut child) => {
                let mode = self.part(id).lock_mode;
                let what = match (id, mode) {
                    (PartId::Lock, LockMode::TakeOver) => "victi-lock --lock-now".to_string(),
                    _ => id.name().to_string(),
                };
                log!("started {what} (pid {})", child.id());
                if id == PartId::Portal {
                    self.hand_portal(child.id());
                }
                let note = Arc::clone(&self.lock_note);
                let word = Arc::clone(&self.shell_word);
                let watch = child
                    .stdout
                    .take()
                    .map(|out| watch_output(id, out, note, word));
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
        if let Some(w) = part.watch.take() {
            let _ = w.done.recv_timeout(Duration::from_millis(500));
        }
        // Whatever the exit: if the session is still locked, only a lock
        // program the launcher starts can take it over.
        let held = self.note().held;
        if !held {
            for (waiter, _) in self.lock_waiters.drain(..) {
                request::answer(&waiter, "error: the lock program ended without locking");
            }
        }
        let part = self.part(PartId::Lock);
        let previous = part.lock_mode;
        if held {
            let quick = previous == LockMode::TakeOver && ran < policy.stable_after;
            part.failures = if quick { part.failures + 1 } else { 0 };
            // Never given up: without a lock program the session cannot be unlocked.
            let delay = if quick {
                policy.delay_after(part.failures)
            } else {
                Duration::ZERO
            };
            log!(
                "victi-lock {} holding the lock; the session stays locked; \
                 starting victi-lock --lock-now to take it over{}",
                if ok { "exited" } else { "died" },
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

    /// limen's exit, if it has exited: how, and its status.
    fn poll_limen_exit(&mut self) -> Option<(String, ExitStatus)> {
        let part = self.part(PartId::Limen);
        let State::Running { child, .. } = &mut part.state else {
            return None;
        };
        let status = match child.try_wait() {
            Ok(None) => return None,
            Ok(Some(status)) => status,
            Err(e) => {
                log!("waiting for limen: {e}");
                // Not known to have stopped cleanly.
                return Some((format!("wait failed: {e}"), ExitStatus::from_raw(1 << 8)));
            }
        };
        sys::signal_group(child.id(), libc::SIGTERM);
        Some((describe(status), status))
    }

    // ---- requests -------------------------------------------------------

    /// Takes the requests on the launcher's socket and answers the clients
    /// waiting for the lock.
    fn serve_requests(&mut self, now: Instant) {
        let asked = self
            .requests
            .as_mut()
            .map(Requests::poll)
            .unwrap_or_default();
        for stream in asked {
            self.lock_requested(stream, now);
        }
        if self.lock_waiters.is_empty() {
            return;
        }
        let locked = self.note().locked;
        let mut kept = Vec::new();
        for (waiter, since) in self.lock_waiters.drain(..) {
            if locked {
                request::answer(&waiter, "locked");
            } else if now.duration_since(since) >= LOCK_REQUEST_PATIENCE {
                request::answer(&waiter, "error: the lock did not come in time");
            } else {
                kept.push((waiter, since));
            }
        }
        self.lock_waiters = kept;
    }

    /// A part asked for the lock (a plain `victi-lock` that no daemon
    /// answered). With the launcher channel only a lock program the launcher
    /// starts may lock, so: one that is locking already is waited for; a
    /// lock daemon that did not lock on its socket is stopped; then
    /// `victi-lock --lock-now` is started, as for a take-over (after its
    /// unlock the daemon is started again).
    fn lock_requested(&mut self, stream: UnixStream, now: Instant) {
        let note = self.note();
        if note.locked {
            request::answer(&stream, "locked");
            return;
        }
        let selected = self.cfg.selected(PartId::Lock);
        let part = self.part(PartId::Lock);
        if !selected || part.program.is_none() {
            request::answer(&stream, "error: this session has no lock program");
            return;
        }
        let mode = part.lock_mode;
        let running = matches!(part.state, State::Running { .. });
        let coming = matches!(part.state, State::Waiting { .. }) && mode == LockMode::TakeOver;
        if (running && (mode == LockMode::TakeOver || note.held)) || coming {
            log!("asked to lock: the lock is on its way");
            self.lock_waiters.push((stream, now));
            return;
        }
        if running {
            log!(
                "asked to lock, and the lock daemon did not: stopping it and starting \
                 victi-lock --lock-now"
            );
            self.stop_part(PartId::Lock);
        } else {
            log!("asked to lock: starting victi-lock --lock-now");
        }
        let part = self.part(PartId::Lock);
        part.lock_mode = LockMode::TakeOver;
        if !self.started.contains(&self.index(PartId::Lock)) {
            let index = self.index(PartId::Lock);
            self.started.push(index);
        }
        if self.spawn(PartId::Lock) {
            self.lock_waiters.push((stream, now));
        } else {
            request::answer(&stream, "error: the lock program cannot be started");
            self.part(PartId::Lock).lock_mode = LockMode::Daemon;
            self.record_failure(PartId::Lock, now);
        }
    }

    /// Stops one running part (SIGTERM to its group, SIGKILL after the
    /// grace period) and waits for it.
    fn stop_part(&mut self, id: PartId) -> Option<ExitStatus> {
        let grace = self.cfg.grace;
        let part = self.part(id);
        let State::Running { child, .. } = std::mem::replace(&mut part.state, State::Stopped)
        else {
            return None;
        };
        let watch = part.watch.take();
        let status = stop_child(id.name(), child, grace);
        if let Some(w) = watch {
            let _ = w.done.recv_timeout(Duration::from_millis(500));
        }
        status
    }

    /// Ends the login session the launcher runs in, after limen stopped
    /// while the session was locked: otherwise a session started from a
    /// text console would leave that console's shell, logged in, on the VT.
    fn end_login_session(&self) {
        if !self.cfg.ends_login_session() {
            log!(
                "limen stopped while the session was locked; the {} backend is not a \
                 console of its own, so the login session is left as it is",
                self.cfg.backend
            );
            return;
        }
        let Some(id) = self.login_session() else {
            log!(
                "limen stopped while the session was locked, XDG_SESSION_ID is not set and \
                 logind names no session for this process: the login session cannot be \
                 ended; whatever started victi-session is back on this VT (start it with \
                 `exec victi-session` or from a display manager)"
            );
            return;
        };
        let id = id.as_str();
        log!("limen stopped while the session was locked: ending login session {id}");
        match end_login_session(&self.system, &Tools(self), id) {
            Ok(()) => {}
            Err(e) if e.is_not_available() => log!(
                "could not end login session {id} ({e}): whatever started victi-session is \
                 back on this VT"
            ),
            Err(_) => log!(
                "could not end login session {id}: whatever started victi-session is back \
                 on this VT"
            ),
        }
    }

    /// The login session the launcher runs in: `XDG_SESSION_ID`, else the
    /// one logind says this process belongs to (`GetSessionByPID`, through
    /// victi-init), for a launcher started without the variable (`env -i`, a
    /// wrapper that clears the environment, `su`).
    fn login_session(&self) -> Option<String> {
        if let Some(id) = &self.cfg.session_id {
            return Some(id.clone());
        }
        match login_session_of(&self.system, &Tools(self), std::process::id()) {
            Ok(SessionOf::Found(id)) => {
                log!("XDG_SESSION_ID is not set; logind says this process is in session {id}");
                Some(id)
            }
            Ok(SessionOf::Unnamed(reply)) => {
                log!("logind's answer names no session: {}", reply.trim());
                None
            }
            Ok(SessionOf::NoAnswer) => None,
            Err(e) => {
                log!("{e}");
                None
            }
        }
    }

    /// Runs a tool, as `run_tool`, and gives what it wrote on standard
    /// output if it succeeded.
    fn tool_output(&self, tool: &str, args: &[&str], timeout: Duration) -> Option<String> {
        let Some(path) = sys::resolve(tool) else {
            log!("{tool} not found; not running {tool} {}", args.join(" "));
            return None;
        };
        let spawned = Command::new(path)
            .args(args)
            .envs(self.env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn();
        let mut child = match spawned {
            Ok(c) => c,
            Err(e) => {
                log!("cannot run {tool}: {e}");
                return None;
            }
        };
        // What it says is a line: read until it closes its end, then wait.
        let reader = child.stdout.take().map(|mut o| {
            std::thread::spawn(move || {
                let mut text = String::new();
                let _ = o.read_to_string(&mut text);
                text
            })
        });
        let deadline = Instant::now() + timeout;
        let what = format!("{tool} {}", args.join(" "));
        let ok = loop {
            match child.try_wait() {
                Ok(Some(s)) if s.success() => break true,
                Ok(Some(s)) => {
                    log!("{what} failed ({})", describe(s));
                    break false;
                }
                Ok(None) if Instant::now() < deadline => sleep(Duration::from_millis(10)),
                Ok(None) => {
                    log!("{what} took longer than {timeout:?}; leaving it");
                    let _ = child.kill();
                    let _ = child.wait();
                    break false;
                }
                Err(e) => {
                    log!("waiting for {tool}: {e}");
                    break false;
                }
            }
        };
        let out = reader.and_then(|r| r.join().ok()).unwrap_or_default();
        ok.then_some(out)
    }

    // ---- supervision ----------------------------------------------------

    fn supervise(&mut self) -> End {
        let limen_runs = self.cfg.selected(PartId::Limen);
        loop {
            if sys::stop_requested() {
                return End::Signal;
            }
            let now = Instant::now();
            self.read_replies();
            if limen_runs && let Some((how, status)) = self.poll_limen_exit() {
                self.part(PartId::Limen).state = State::Stopped;
                return End::LimenExited(how, status);
            }
            if self.channel_lost {
                return self.channel_lost_end();
            }
            self.serve_requests(now);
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
            if self.channel_lost {
                return self.channel_lost_end();
            }
            if !limen_runs
                && self
                    .parts
                    .iter()
                    .all(|p| matches!(p.state, State::GaveUp | State::Skipped | State::Pending))
            {
                return End::NothingLeft;
            }
            self.idle();
        }
    }

    /// The launcher channel was found broken (sending a connection failed:
    /// limen's end is closed). limen closes it as it exits, so this is most
    /// often limen going, seen before its exit: a lock program that lost its
    /// compositor died first, and the take-over started for it found the
    /// channel closed. limen's exit, if it comes within [`LIMEN_GOING`], is
    /// the end of the session and its cause, whichever of the two the
    /// launcher saw first; else the broken channel is.
    fn channel_lost_end(&mut self) -> End {
        if self.cfg.selected(PartId::Limen) {
            let deadline = Instant::now() + LIMEN_GOING;
            loop {
                if let Some((how, status)) = self.poll_limen_exit() {
                    self.part(PartId::Limen).state = State::Stopped;
                    return End::LimenExited(how, status);
                }
                if Instant::now() >= deadline {
                    break;
                }
                sleep(TICK);
            }
        }
        End::ChannelLost
    }

    /// Reads what limen replied on the launcher channel, without waiting:
    /// for each handed-in connection its role byte (taken) or `?` (refused),
    /// and `L` / `U` when a lock begins and at the unlock, which go into the
    /// lock note as the lock program's own `locking` / `unlocked` do. An
    /// older limen never replies; nothing is lost then.
    fn read_replies(&mut self) {
        let Some(channel) = self.channel.as_ref().filter(|_| !self.channel_ended) else {
            return;
        };
        let mut replies = Vec::new();
        let mut ended = false;
        loop {
            let mut buf = [0u8; 64];
            // SAFETY: recv into a local buffer, never blocking.
            let n = unsafe {
                libc::recv(
                    channel.as_raw_fd(),
                    buf.as_mut_ptr().cast(),
                    buf.len(),
                    libc::MSG_DONTWAIT,
                )
            };
            match n {
                0 => {
                    ended = true;
                    break;
                }
                n if n > 0 => replies.extend_from_slice(&buf[..n as usize]),
                _ => {
                    let e = std::io::Error::last_os_error();
                    match e.kind() {
                        std::io::ErrorKind::Interrupted => continue,
                        std::io::ErrorKind::WouldBlock => {}
                        _ => ended = true,
                    }
                    break;
                }
            }
        }
        if ended {
            // limen is on its way out (its exit says how); a closed
            // channel would be readable for ever.
            self.channel_ended = true;
        }
        for reply in replies {
            match reply {
                b'L' | b'U' => {
                    if let Ok(mut n) = self.lock_note.lock() {
                        if reply == b'L' {
                            n.held = true;
                        } else {
                            *n = LockNote::default();
                        }
                    }
                    tell_shell(&self.lock_note, &self.shell_word);
                }
                b'?' => match self.handed.pop_front() {
                    Some(id) => log!(
                        "limen refused the connection handed to it for {}: {} cannot {}",
                        id.name(),
                        id.name(),
                        match id {
                            PartId::Lock => "lock the session",
                            PartId::Portal => "show the portal's protected dialogs",
                            _ => "be the window manager",
                        }
                    ),
                    None => log!("limen refused a message on the launcher channel"),
                },
                ROLE_WM | ROLE_LOCK | ROLE_PORTAL => {
                    self.handed.pop_front();
                }
                other => log!(
                    "limen replied {:?} on the launcher channel, which the launcher does not know",
                    other as char
                ),
            }
        }
    }

    /// Sleeps until something needs the launcher: a signal, a part that
    /// exited (SIGCHLD), a line of limen or the lock that matters (the
    /// watchers wake it), a request on the socket, or the next deadline (a
    /// restart, a lock request given up on). Nothing is looked at on a
    /// timer: an idle session leaves the launcher asleep.
    fn idle(&self) {
        let restarts = self.parts.iter().filter_map(|p| match p.state {
            State::Waiting { until } => Some(until),
            _ => None,
        });
        let waiters = self
            .lock_waiters
            .iter()
            .map(|(_, since)| *since + LOCK_REQUEST_PATIENCE);
        let requests = self.requests.as_ref().and_then(Requests::deadline);
        let deadline = restarts.chain(waiters).chain(requests).min();
        let mut fds = self
            .requests
            .as_ref()
            .map(Requests::fds)
            .unwrap_or_default();
        if let Some(channel) = self.channel.as_ref().filter(|_| !self.channel_ended) {
            fds.push(channel.as_raw_fd());
        }
        sys::wait(
            &fds,
            deadline.map(|d| d.saturating_duration_since(Instant::now())),
        );
    }

    // ---- shutdown -------------------------------------------------------

    /// Stops the user services, then every part in the reverse of the start
    /// order, then takes the session's variables out of the user manager.
    fn shutdown(&mut self) {
        let lines = self
            .services
            .borrow_mut()
            .stop(&Tools(self), self.cfg.grace);
        for line in lines {
            log!("{line}");
        }
        for index in self.started.clone().into_iter().rev() {
            let id = self.parts[index].id;
            if matches!(self.parts[index].state, State::Running { .. }) {
                let status = self.stop_part(id);
                if id == PartId::Limen {
                    self.limen_stopped = status;
                }
            } else {
                self.parts[index].state = State::Stopped;
            }
        }
        // limen's end of the channel closes with it; the launcher's here.
        self.channel = None;
        self.services
            .borrow_mut()
            .withdraw_environment(&Tools(self));
    }
}

/// How victi-init's commands run: as the launcher runs its tools (the
/// session's environment, the grace period at most, each said in the log).
struct Tools<'s, 'a>(&'s Session<'a>);

impl victi_init::Run for Tools<'_, '_> {
    fn run(&self, program: &str, args: &[&str]) -> bool {
        self.0.run_tool(program, args, self.0.cfg.grace)
    }

    fn output(&self, program: &str, args: &[&str]) -> Option<String> {
        self.0.tool_output(program, args, self.0.cfg.grace)
    }

    fn spawn(&self, argv: &[String]) -> std::io::Result<Child> {
        self.0.spawn_autostart(argv)
    }
}

/// Stops a child: SIGTERM to its process group, SIGKILL after `grace` (and
/// to whatever of its group is left); waits for it. Its exit status, if it
/// had one.
fn stop_child(name: &str, mut child: Child, grace: Duration) -> Option<ExitStatus> {
    let pid = child.id();
    sys::signal_group(pid, libc::SIGTERM);
    let deadline = Instant::now() + grace;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Err(_) => break None,
            Ok(None) if Instant::now() >= deadline => break None,
            Ok(None) => sleep(Duration::from_millis(10)),
        }
    };
    if status.is_none() {
        log!("{name} ignored SIGTERM for {grace:?}; killing it");
    }
    // Stragglers of the group, and a part that did not stop.
    sys::signal_group(pid, libc::SIGKILL);
    let status = status.or_else(|| child.wait().ok());
    log!("stopped {name}");
    status
}

/// Forwards a part's standard output to the launcher's and notes what
/// matters to the session in it.
fn watch_output(
    id: PartId,
    out: ChildStdout,
    note: Arc<Mutex<LockNote>>,
    word: Arc<Mutex<ShellWord>>,
) -> Watch {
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
            if id == PartId::Lock
                && let Ok(mut n) = note.lock()
            {
                match line.trim() {
                    "locking" => n.held = true,
                    "locked" => {
                        n.held = true;
                        n.locked = true;
                    }
                    "unlocked" => *n = LockNote::default(),
                    _ => {}
                }
                drop(n);
                tell_shell(&note, &word);
            }
            let Ok(mut h) = shared.lock() else { break };
            if id == PartId::Limen {
                let l = line.trim();
                if let Some(d) = l.strip_prefix("DISPLAY=").filter(|d| !d.is_empty()) {
                    h.display = Some(d.to_string());
                } else if l.starts_with("LIMEN_WM_DISPLAY=") {
                    h.announced = true;
                } else if let Some(f) = l
                    .strip_prefix("LIMEN_STATE_FILE=")
                    .filter(|f| !f.is_empty())
                {
                    h.state_file = Some(PathBuf::from(f));
                }
            }
            drop(h);
            // The launcher sleeps until something happens: this may be it
            // (the lock taken, an X display).
            sys::wake();
        }
        let _ = tx.send(());
    });
    Watch { heard, done }
}

fn describe(status: ExitStatus) -> String {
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
    fn limen_stopped_while_locked_by_its_word_or_a_crash_while_held() {
        let code = |c: i32| ExitStatus::from_raw(c << 8);
        let signal = |s: i32| ExitStatus::from_raw(s);
        // limen's own word.
        assert!(stopped_while_locked(code(3), false));
        assert!(stopped_while_locked(code(3), true));
        // A crash while the lock program had said locked.
        assert!(stopped_while_locked(signal(libc::SIGKILL), true));
        assert!(stopped_while_locked(signal(libc::SIGSEGV), true));
        assert!(stopped_while_locked(code(101), true));
        assert!(!stopped_while_locked(signal(libc::SIGKILL), false));
        // A clean exit is limen saying it was not locked.
        assert!(!stopped_while_locked(code(0), true));
        assert!(!stopped_while_locked(code(1), false));
    }

    /// The end of a locked session does not depend on which death the
    /// launcher saw first: limen's exit (its status says it was locked), or
    /// the lock program's, whose take-over found the channel closed (the
    /// notes say it was locked, and limen's status when it was stopped).
    #[test]
    fn a_locked_end_whichever_death_was_seen_first() {
        let code = |c: i32| ExitStatus::from_raw(c << 8);
        let limen_first = End::LimenExited("exit code 3".into(), code(3));
        assert!(ended_while_locked(&limen_first, true, None));
        assert!(ended_while_locked(&limen_first, false, None));
        // The lock program's death first, the channel then found closed.
        assert!(ended_while_locked(&End::ChannelLost, true, None));
        assert!(ended_while_locked(&End::ChannelLost, true, Some(code(3))));
        assert!(ended_while_locked(&End::ChannelLost, false, Some(code(3))));
        // Unlocked: a broken channel or limen's clean exit end only the
        // desktop.
        assert!(!ended_while_locked(&End::ChannelLost, false, Some(code(0))));
        assert!(!ended_while_locked(&End::ChannelLost, false, None));
        let clean = End::LimenExited("exit code 0".into(), code(0));
        assert!(!ended_while_locked(&clean, true, None));
        assert!(!ended_while_locked(&End::NothingLeft, true, None));
    }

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
