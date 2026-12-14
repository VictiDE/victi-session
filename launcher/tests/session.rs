//! Process management of the launcher, against fake programs: small shell
//! scripts in a temporary directory that stand in for limen, metator and the
//! rest. Every fake appends lines to one log file, so the tests can check the
//! order, the arguments and the environment of each start.
//!
//! The fake limen does not open sockets itself (plain sh cannot); a thread of
//! the test binds them a moment after the fake limen has started, which also
//! checks that the launcher waits for them.

use std::{
    fs,
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
        unix::{
            fs::PermissionsExt,
            net::{UnixListener, UnixStream},
        },
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    thread::{self, JoinHandle, sleep},
    time::{Duration, Instant},
};

const SOCK: &str = "sock-test";
const WM_SOCK: &str = "sock-test-wm";
const METATOR_SOCK: &str = "metator-sock-test.sock";

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// How long a fake may live at most, in seconds: far past any test here.
const FAKE_LIFETIME_S: u32 = 300;

struct Harness {
    dir: PathBuf,
    launcher: Option<Child>,
    sockets: Option<(Arc<AtomicBool>, JoinHandle<()>)>,
    /// How long after metator's start the fake metator socket is bound.
    metator_delay: Duration,
    _bus: Option<UnixListener>,
}

impl Harness {
    fn new() -> Harness {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = PathBuf::from(format!(
            "/tmp/victi-test-session-{}-{n}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("bin")).unwrap();
        fs::create_dir_all(dir.join("run")).unwrap();
        // The only tools the fakes (and the launcher's PATH lookups) can see.
        for tool in ["sleep", "date"] {
            let real = ["/usr/bin", "/bin"]
                .iter()
                .map(|d| Path::new(d).join(tool))
                .find(|p| p.exists())
                .unwrap_or_else(|| panic!("no {tool} on this machine"));
            std::os::unix::fs::symlink(real, dir.join("bin").join(tool)).unwrap();
        }
        Harness {
            dir,
            launcher: None,
            sockets: None,
            metator_delay: Duration::ZERO,
            _bus: None,
        }
    }

    /// Something that accepts connections at `$XDG_RUNTIME_DIR/bus`: a
    /// session bus as far as the launcher can tell.
    fn with_bus(mut self) -> Harness {
        self._bus = Some(UnixListener::bind(self.dir.join("run/bus")).unwrap());
        self
    }

    /// Installs an executable file named `name` with exactly this content.
    fn raw_fake(&self, name: &str, content: &str) {
        let path = self.dir.join("bin").join(name);
        fs::write(&path, content).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn log_path(&self) -> PathBuf {
        self.dir.join("log")
    }

    /// Installs an executable fake named `name` whose body is shell. Its
    /// `sleep` is a function of its own (a function comes before PATH):
    /// the test folder's `sleep` by its full path, never past
    /// [`FAKE_LIFETIME_S`] from the fake's start; the fake exits once the
    /// folder is gone or that time is up. A fake that outlives its test (an
    /// autostarted program has a process group of its own and no
    /// parent-death signal) so ends, instead of waiting for good or looping
    /// on a `sleep` its PATH no longer has. Every fake answers `--help` (the
    /// launcher asks limen's whether it takes `--launcher-fd`: it does if
    /// the file `DIR/limen-channel` exists) and `--features` (the lines of
    /// `DIR/limen-features`, or an error as an older limen gives) without
    /// logging a start. `HELPER` runs this test binary as one of the
    /// helpers (see [`helper`]).
    fn fake(&self, name: &str, body: &str) {
        let script = format!(
            "#!/bin/sh\nLOG={}\nDIR={}\nHELPER={}\n\
             DEADLINE=$(( $(\"$DIR/bin/date\" +%s) + {FAKE_LIFETIME_S} ))\n\
             sleep() {{\n\
             [ -d \"$DIR\" ] || exit 0\n\
             now=$(\"$DIR/bin/date\" +%s); [ \"$now\" -lt \"$DEADLINE\" ] || exit 0\n\
             t=${{1-0}}\n\
             case $t in ''|*[!0-9]*) ;; *) [ \"$t\" -le $((DEADLINE - now)) ] || t=$((DEADLINE - now)) ;; esac\n\
             \"$DIR/bin/sleep\" \"$t\" || exit 0\n\
             }}\n\
             if [ \"${{1-}}\" = --help ]; then\n\
             [ -e \"$DIR/limen-channel\" ] && echo '  --launcher-fd N  the launcher channel' >&2\n\
             exit 2\nfi\n\
             if [ \"${{1-}}\" = --features ]; then\n\
             [ -e \"$DIR/limen-features\" ] && {{ while read -r l; do echo \"$l\"; done < \"$DIR/limen-features\"; exit 0; }}\n\
             echo 'unknown option --features' >&2; exit 2\nfi\n{body}\n",
            self.log_path().display(),
            self.dir.display(),
            std::env::current_exe().unwrap().display()
        );
        let path = self.dir.join("bin").join(name);
        fs::write(&path, script).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// A fake that logs its start, logs when stopped by SIGTERM, and runs
    /// until then. A fake limen also prints limen's start-up lines.
    fn service(&self, name: &str) {
        let lines = if name == "limen" {
            "echo WAYLAND_DISPLAY=sock-test; echo LIMEN_WM_DISPLAY=sock-test-wm"
        } else {
            ""
        };
        self.fake(name, &service_body(name, lines));
    }

    fn services(&self, names: &[&str]) {
        for n in names {
            self.service(n);
        }
    }

    fn lines(&self) -> Vec<String> {
        fs::read_to_string(self.log_path())
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    /// Log lines that start with `prefix`.
    fn lines_with(&self, prefix: &str) -> Vec<String> {
        self.lines()
            .into_iter()
            .filter(|l| l.starts_with(prefix))
            .collect()
    }

    fn stderr(&self) -> String {
        fs::read_to_string(self.dir.join("stderr")).unwrap_or_default()
    }

    fn stdout(&self) -> String {
        fs::read_to_string(self.dir.join("stdout")).unwrap_or_default()
    }

    /// Binds limen's two sockets 200 ms after the fake limen has logged its start.
    fn serve_sockets(&mut self) {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let log = self.log_path();
        let run = self.dir.join("run");
        let metator_delay = self.metator_delay;
        let handle = thread::spawn(move || {
            let logged = |what: &str| fs::read_to_string(&log).unwrap_or_default().contains(what);
            let started = || logged("start limen");
            while !started() {
                if flag.load(Ordering::SeqCst) {
                    return;
                }
                sleep(Duration::from_millis(10));
            }
            sleep(Duration::from_millis(200));
            let bind = |n: &str| {
                let l = UnixListener::bind(run.join(n)).unwrap();
                l.set_nonblocking(true).unwrap();
                l
            };
            let note = |what: &str| {
                use std::io::Write;
                let mut f = fs::OpenOptions::new().append(true).open(&log).unwrap();
                writeln!(f, "{what}").unwrap();
            };
            let mut listeners: Vec<UnixListener> =
                [SOCK, WM_SOCK].iter().map(|n| bind(n)).collect();
            note("SOCKETS-BOUND");
            // metator's socket, once a metator has started (and a while after).
            let mut metator_at: Option<Instant> = None;
            while !flag.load(Ordering::SeqCst) {
                for l in &listeners {
                    let _ = l.accept(); // connections are only the launcher's readiness probe
                }
                if listeners.len() == 2 {
                    if metator_at.is_none() && logged("start metator") {
                        metator_at = Some(Instant::now() + metator_delay);
                    }
                    if metator_at.is_some_and(|t| Instant::now() >= t) {
                        listeners.push(bind(METATOR_SOCK));
                        note("METATOR-BOUND");
                    }
                }
                sleep(Duration::from_millis(10));
            }
        });
        self.sockets = Some((stop, handle));
    }

    fn start(&mut self, extra: &[&str]) {
        self.start_with(extra, true);
    }

    fn start_with(&mut self, extra: &[&str], no_env_import: bool) {
        let mut args = vec!["--backend", "headless"];
        if no_env_import {
            args.push("--no-env-import");
        }
        args.extend_from_slice(extra);
        self.launch(&args, &[]);
    }

    /// Starts the launcher with only PATH and XDG_RUNTIME_DIR set (and
    /// `env`), the fakes' socket and directories, short delays, and `args`.
    fn launch(&mut self, args: &[&str], env: &[(&str, &str)]) {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_victi-session"));
        cmd.env_clear()
            .env("PATH", self.dir.join("bin"))
            .env("XDG_RUNTIME_DIR", self.dir.join("run"))
            .envs(env.iter().copied())
            .args(["--socket", SOCK])
            .args(["--config-dir", "/cfg", "--scenes", "/scenes"])
            .args(["--grace-ms", "500", "--restart-delay-ms", "100"])
            .args(["--wm-ready-timeout-ms", "3000"])
            .args(args)
            .stdin(Stdio::null())
            .stdout(fs::File::create(self.dir.join("stdout")).unwrap())
            .stderr(fs::File::create(self.dir.join("stderr")).unwrap());
        // Ended with the test process however it ends (an abort runs no
        // `Drop`); its parts follow it through their own parent-death signal.
        let test = std::process::id();
        // SAFETY: prctl, getppid and _exit are async-signal-safe.
        unsafe {
            std::os::unix::process::CommandExt::pre_exec(&mut cmd, move || {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                if libc::getppid() as u32 != test {
                    libc::_exit(1);
                }
                Ok(())
            });
        }
        self.launcher = Some(cmd.spawn().unwrap());
    }

    fn wait_for(&self, what: &str, cond: impl Fn(&Harness) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(15);
        while !cond(self) {
            assert!(
                Instant::now() < deadline,
                "timed out waiting for {what}\nlog:\n{}\nstderr:\n{}",
                self.lines().join("\n"),
                self.stderr()
            );
            sleep(Duration::from_millis(20));
        }
    }

    fn running(&mut self) -> bool {
        self.launcher
            .as_mut()
            .unwrap()
            .try_wait()
            .unwrap()
            .is_none()
    }

    /// Waits for the launcher to end by itself.
    fn wait_exit(&mut self) -> std::process::ExitStatus {
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(status) = self.launcher.as_mut().unwrap().try_wait().unwrap() {
                return status;
            }
            assert!(
                Instant::now() < deadline,
                "the launcher did not exit\n{}",
                self.stderr()
            );
            sleep(Duration::from_millis(20));
        }
    }

    /// SIGTERM, then wait for the launcher to end.
    fn terminate(&mut self) -> std::process::ExitStatus {
        let pid = self.launcher.as_ref().unwrap().id();
        unsafe { libc::kill(pid as i32, libc::SIGTERM) };
        self.wait_exit()
    }

    /// Process ids the fakes logged as `start NAME PID ...`.
    fn pids(&self) -> Vec<(String, u32)> {
        self.lines()
            .iter()
            .filter_map(|l| {
                let mut w = l.split_whitespace();
                (w.next()? == "start").then_some(())?;
                Some((w.next()?.to_string(), w.next()?.parse().ok()?))
            })
            .collect()
    }

    fn assert_nothing_left(&self) {
        let pids = self.pids();
        assert!(!pids.is_empty());
        for (name, pid) in pids {
            assert!(
                !Path::new(&format!("/proc/{pid}")).exists(),
                "{name} (pid {pid}) is still alive"
            );
        }
    }
}

impl Harness {
    /// Every process of this harness's session still running: whatever
    /// names its folder (a fake, a fake's `sleep`) or has its runtime
    /// directory in its environment (the launcher's children inherit it,
    /// autostarted programs too, which have a process group of their own
    /// and no parent-death signal). Only this user's processes can be read.
    fn leftovers(&self) -> Vec<(u32, String)> {
        let dir = self.dir.display().to_string();
        // With the slash: another test's folder may begin with this one's name.
        let inside = format!("{dir}/");
        let runtime = format!("XDG_RUNTIME_DIR={dir}/run");
        let me = std::process::id();
        let Ok(procs) = fs::read_dir("/proc") else {
            return Vec::new();
        };
        procs
            .filter_map(|e| e.ok()?.file_name().to_str()?.parse::<u32>().ok())
            .filter(|&pid| pid != me)
            .filter_map(|pid| {
                let cmdline = fs::read(format!("/proc/{pid}/cmdline")).ok()?;
                let environ = fs::read(format!("/proc/{pid}/environ")).unwrap_or_default();
                let named = String::from_utf8_lossy(&cmdline).contains(&inside);
                let inherited = environ.split(|b| *b == 0).any(|v| v == runtime.as_bytes());
                (named || inherited)
                    .then(|| (pid, String::from_utf8_lossy(&cmdline).replace('\0', " ")))
            })
            .collect()
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        if let Some(mut l) = self.launcher.take() {
            // Its parts follow through PR_SET_PDEATHSIG; what it started
            // on its own (autostart) is killed below.
            let _ = l.kill();
            let _ = l.wait();
        }
        if let Some((stop, handle)) = self.sockets.take() {
            stop.store(true, Ordering::SeqCst);
            let _ = handle.join();
        }
        // Whatever is left, also when the test panicked: killed by pid,
        // looked at again until gone (a fake's `sleep` may start meanwhile).
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut left = self.leftovers();
        while !left.is_empty() && Instant::now() < deadline {
            for (pid, _) in &left {
                // SAFETY: a plain signal to a process of this test's own.
                unsafe { libc::kill(*pid as i32, libc::SIGKILL) };
            }
            sleep(Duration::from_millis(50));
            left = self.leftovers();
        }
        let _ = fs::remove_dir_all(&self.dir);
        if !thread::panicking() {
            assert!(
                left.is_empty(),
                "processes of the test left running: {left:?}"
            );
        }
    }
}

/// The line a fake logs when it starts: its arguments and environment.
fn start_line(name: &str) -> String {
    format!(
        r#"echo "start {name} $$ ARGS=$* WD=${{WAYLAND_DISPLAY-unset}} DESK=$XDG_CURRENT_DESKTOP TYPE=$XDG_SESSION_TYPE DISPLAY=${{DISPLAY-unset}} LWD=${{LIMEN_WM_DISPLAY-unset}} MS=${{METATOR_SOCKET-unset}} VS=${{VICTI_SHELL-unset}} SC=${{VICTI_SCENES-unset}} WS=${{WAYLAND_SOCKET-unset}} CD=${{METATOR_CLIENT_DISPLAY-unset}} SP=${{VICTI_SESSION_PID-unset}} SS=${{VICTI_SESSION_SOCKET-unset}} BIN=$0 PATH=$PATH" >> "$LOG""#
    )
}

fn service_body(name: &str, before_loop: &str) -> String {
    format!(
        r#"{}
{before_loop}
trap 'echo "stop {name}" >> "$LOG"; exit 0' TERM
while :; do sleep 0.05; done"#,
        start_line(name)
    )
}

const ALL: [&str; 5] = [
    "limen",
    "metator",
    "victi-shell",
    "victi-lock",
    "victi-portal",
];

fn index_of(lines: &[String], prefix: &str) -> usize {
    lines
        .iter()
        .position(|l| l.starts_with(prefix))
        .unwrap_or_else(|| panic!("no line starting with {prefix:?} in {lines:#?}"))
}

#[test]
fn starts_in_order_with_the_right_environment_and_stops_in_reverse() {
    let mut h = Harness::new().with_bus();
    h.services(&ALL);
    // Never to be called with --no-env-import.
    h.fake("systemctl", r#"echo "systemctl $*" >> "$LOG""#);
    h.fake(
        "dbus-update-activation-environment",
        r#"echo "dbus $*" >> "$LOG""#,
    );
    h.serve_sockets();
    h.start(&[]);
    h.wait_for("all five parts", |h| h.lines_with("start ").len() == 5);

    let lines = h.lines();
    // limen first, and nothing else until its sockets are bound.
    let bound = index_of(&lines, "SOCKETS-BOUND");
    assert!(
        index_of(&lines, "start limen") < bound,
        "wrong order: {lines:#?}"
    );
    // The rest in start-up order. Each fake logs its own start, so two parts
    // started a moment apart may log in either order; the process ids show
    // the order they were started in.
    let pid = |part: &str| -> u32 {
        let line = &lines[index_of(&lines, &format!("start {part} "))];
        line.split_whitespace()
            .nth(2)
            .and_then(|p| p.parse().ok())
            .expect("a pid")
    };
    let rest = ["metator", "victi-shell", "victi-lock", "victi-portal"];
    assert!(
        rest.iter()
            .all(|p| index_of(&lines, &format!("start {p} ")) > bound),
        "a part started before limen was ready: {lines:#?}"
    );
    assert!(
        rest.windows(2).all(|w| pid(w[0]) < pid(w[1])),
        "wrong order: {lines:#?}"
    );
    assert!(h.lines_with("systemctl").is_empty() && h.lines_with("dbus").is_empty());

    let run = h.dir.join("run");
    let metator_sock = format!("MS={}", run.join(METATOR_SOCK).display());
    let line = |p: &str| lines[index_of(&lines, p)].clone();
    let limen = line("start limen");
    assert!(
        limen.contains(&format!(
            "ARGS=--backend headless --socket {SOCK} --wm-socket {WM_SOCK} \
             --xwayland --config-dir /cfg"
        )),
        "{limen}"
    );
    // A headless limen is nobody's client.
    assert!(
        limen.contains("WD=unset ") && limen.contains("MS=unset"),
        "{limen}"
    );
    let metator = line("start metator");
    assert!(metator.contains("ARGS=--config-dir /cfg"), "{metator}");
    // The privileged socket, and the ordinary one for the programs metator
    // starts.
    assert!(metator.contains(&format!("WD={WM_SOCK} ")), "{metator}");
    assert!(metator.contains(&format!("LWD={WM_SOCK}")), "{metator}");
    assert!(metator.contains(&format!("CD={SOCK} ")), "{metator}");
    assert!(metator.contains("WS=unset"), "{metator}");
    assert!(metator.contains(&metator_sock), "{metator}");
    assert!(metator.contains("DISPLAY=unset"), "{metator}");
    let shell = line("start victi-shell");
    assert!(
        shell.contains("ARGS=--scenes /scenes --scaena scaena --config-dir /cfg"),
        "{shell}"
    );
    assert!(shell.contains(&format!("WD={SOCK} ")), "{shell}");
    assert!(
        shell.contains("LWD=unset") && shell.contains(&metator_sock),
        "{shell}"
    );
    // The lock reads its own settings ([lock] of shell.toml): only the
    // directory is passed, no idle time of the launcher's.
    let lock = line("start victi-lock");
    assert!(
        lock.contains("ARGS=--daemon --config-dir /cfg WD="),
        "{lock}"
    );
    // The portal answers the Settings interface from the same directory.
    let portal = line("start victi-portal");
    assert!(portal.contains("ARGS=--config-dir /cfg WD="), "{portal}");
    assert!(shell.contains("WS=unset CD=unset"), "{shell}");
    for l in [&lock, &portal] {
        assert!(l.contains("WS=unset"), "{l}");
        assert!(l.contains(&format!("WD={SOCK} ")), "{l}");
        assert!(l.contains("LWD=unset") && l.contains("MS=unset"), "{l}");
    }
    for l in [&metator, &shell, &lock, &portal] {
        assert!(
            l.contains("DESK=victi:X-victi ") && l.contains("TYPE=wayland"),
            "{l}"
        );
    }

    let status = h.terminate();
    assert!(status.success(), "{status:?}\n{}", h.stderr());
    let stops: Vec<String> = h.lines_with("stop ");
    assert_eq!(
        stops,
        [
            "stop victi-portal",
            "stop victi-lock",
            "stop victi-shell",
            "stop metator",
            "stop limen"
        ]
    );
    h.assert_nothing_left();
}

#[test]
fn every_part_is_told_the_launchers_pid_whatever_the_launcher_was_given() {
    let mut h = Harness::new().with_bus();
    h.services(&ALL);
    h.serve_sockets();
    // A stale value in the launcher's own environment (a session started
    // from inside another one) is not what the parts get.
    h.launch(
        &["--backend", "headless", "--no-env-import"],
        &[("VICTI_SESSION_PID", "4242")],
    );
    h.wait_for("all five parts", |h| h.lines_with("start ").len() == 5);
    let me = h.launcher.as_ref().unwrap().id();
    let lines = h.lines_with("start ");
    assert_eq!(lines.len(), 5);
    for l in &lines {
        assert!(l.contains(&format!(" SP={me} ")), "{l}");
        assert!(!l.contains("SP=4242"), "{l}");
    }
    h.terminate();
    h.assert_nothing_left();
}

#[test]
fn a_part_ending_the_session_by_signalling_the_launcher_stops_everything_in_order() {
    // What victi-shell's "Log out" does: SIGTERM to $VICTI_SESSION_PID, from
    // a process that is not the launcher's direct child (a subshell of the
    // shell, which is itself a child of the launcher).
    let mut h = Harness::new().with_bus();
    h.services(&["limen", "metator", "victi-lock", "victi-portal"]);
    h.fake(
        "victi-shell",
        r#"echo "start victi-shell $$ SP=${VICTI_SESSION_PID-unset}" >> "$LOG"
trap 'echo "stop victi-shell" >> "$LOG"; exit 0' TERM
while :; do
    if [ -e "$DIR/logout" ]; then
        rm -f "$DIR/logout"
        echo "logging out" >> "$LOG"
        ( kill -TERM "$VICTI_SESSION_PID" )
    fi
    sleep 0.05
done"#,
    );
    h.serve_sockets();
    h.start(&[]);
    h.wait_for("all five parts", |h| h.lines_with("start ").len() == 5);
    fs::write(h.dir.join("logout"), "").unwrap();
    let status = h.wait_exit();
    assert!(status.success(), "{status:?}\n{}", h.stderr());
    assert!(
        h.stderr().contains("stopping the session on request"),
        "{}",
        h.stderr()
    );
    assert_eq!(
        h.lines_with("stop "),
        [
            "stop victi-portal",
            "stop victi-lock",
            "stop victi-shell",
            "stop metator",
            "stop limen"
        ]
    );
    h.assert_nothing_left();
}

#[test]
fn imports_the_environment_and_starts_the_target_unless_told_not_to() {
    let mut h = Harness::new();
    h.services(&["limen", "metator", "victi-shell"]);
    h.fake("systemctl", r#"echo "systemctl $*" >> "$LOG""#);
    h.fake(
        "dbus-update-activation-environment",
        r#"echo "dbus $*" >> "$LOG""#,
    );
    h.serve_sockets();
    h.start_with(&["--only", "limen,metator,shell"], false);
    h.wait_for("the target", |h| {
        h.stderr().contains("ran systemctl --user start")
    });
    let lines = h.lines();
    let bound = index_of(&lines, "SOCKETS-BOUND");
    let systemctl = index_of(&lines, "systemctl");
    let dbus = index_of(&lines, "dbus");
    assert!(bound < systemctl && systemctl < index_of(&lines, "start metator"));
    assert_eq!(
        lines[systemctl],
        "systemctl --user import-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP \
         XDG_SESSION_TYPE XDG_SESSION_DESKTOP DESKTOP_SESSION VICTI_SESSION_PID"
    );
    assert!(lines[dbus].starts_with("dbus WAYLAND_DISPLAY XDG_CURRENT_DESKTOP"));
    // The target comes after every part.
    let target = index_of(&lines, "systemctl --user start");
    assert_eq!(
        lines[target],
        "systemctl --user start --no-block victi-session.target"
    );
    // (The fakes log their own starts, a moment after exec: the launcher's
    // log has the order it started things in.)
    let stderr = h.stderr();
    let started_shell = stderr.find("started victi-shell").expect("shell started");
    let ran_target = stderr
        .find("ran systemctl --user start")
        .expect("target started");
    assert!(started_shell < ran_target, "{stderr}");

    assert!(h.terminate().success());
    let lines = h.lines();
    // On the way out: the target first, then the parts, then the variables.
    let stop_target = index_of(&lines, "systemctl --user stop victi-session.target");
    let unset = index_of(&lines, "systemctl --user unset-environment");
    assert!(
        stop_target < index_of(&lines, "stop victi-shell"),
        "{lines:#?}"
    );
    assert!(index_of(&lines, "stop limen") < unset, "{lines:#?}");
    assert!(lines[unset].ends_with("unset-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP XDG_SESSION_TYPE XDG_SESSION_DESKTOP DESKTOP_SESSION VICTI_SESSION_PID"));
    h.assert_nothing_left();
}

/// The password store PAM opened at login: `gnome-keyring-daemon --start`
/// before the parts (after the session's variables are imported), what it
/// prints given to the parts and imported, and only the keyring's own
/// variables; `SSH_AUTH_SOCK` only with the ssh component.
#[test]
fn the_keyring_is_started_and_its_variables_reach_the_parts_and_the_user_manager() {
    for (components, ssh) in [(None, false), (Some("secrets,ssh"), true)] {
        let mut h = Harness::new();
        h.services(&["limen", "metator"]);
        h.fake(
            "victi-shell",
            &format!(
                "echo \"shell GK=${{GNOME_KEYRING_CONTROL-unset}} SA=${{SSH_AUTH_SOCK-unset}} P=$PATH\" >> \"$LOG\"\n{}",
                service_body("victi-shell", "")
            ),
        );
        h.fake("systemctl", r#"echo "systemctl $*" >> "$LOG""#);
        h.fake(
            "dbus-update-activation-environment",
            r#"echo "dbus $*" >> "$LOG""#,
        );
        h.fake(
            "gnome-keyring-daemon",
            r#"echo "keyring $*" >> "$LOG"
echo GNOME_KEYRING_CONTROL=/run/test/keyring
echo SSH_AUTH_SOCK=/run/test/keyring/ssh
echo PATH=/not/this"#,
        );
        h.serve_sockets();
        let mut args = vec!["--only", "limen,metator,shell"];
        if let Some(c) = components {
            args.extend(["--keyring-components", c]);
        }
        h.start_with(&args, false);
        h.wait_for("the target", |h| {
            h.stderr().contains("ran systemctl --user start")
        });
        let lines = h.lines();
        let keyring = index_of(&lines, "keyring ");
        assert_eq!(
            lines[keyring],
            format!(
                "keyring --start --components={}",
                components.unwrap_or("secrets")
            )
        );
        // After the session's own variables, before any part but limen.
        assert!(
            index_of(
                &lines,
                "systemctl --user import-environment WAYLAND_DISPLAY"
            ) < keyring
        );
        assert!(keyring < index_of(&lines, "start metator"), "{lines:#?}");
        let import = index_of(
            &lines,
            "systemctl --user import-environment GNOME_KEYRING_CONTROL",
        );
        let want = if ssh {
            "systemctl --user import-environment GNOME_KEYRING_CONTROL SSH_AUTH_SOCK"
        } else {
            "systemctl --user import-environment GNOME_KEYRING_CONTROL"
        };
        assert_eq!(lines[import], want);
        assert!(
            lines
                .iter()
                .any(|l| l.starts_with("dbus GNOME_KEYRING_CONTROL"))
        );
        let shell = &lines[index_of(&lines, "shell GK=")];
        assert!(shell.contains("GK=/run/test/keyring "), "{shell}");
        assert_eq!(shell.contains("SA=/run/test/keyring/ssh "), ssh, "{shell}");
        assert!(!shell.contains("/not/this"), "{shell}");
        assert!(h.terminate().success());
        // Unset with the rest on the way out.
        let lines = h.lines();
        let unset = &lines[index_of(&lines, "systemctl --user unset-environment")];
        assert!(unset.contains(" GNOME_KEYRING_CONTROL"), "{unset}");
        h.assert_nothing_left();
    }
}

/// `--keyring none`, and a trial or a test (`--no-env-import`, whose runtime
/// directory is the desktop's around it): the keyring is left alone.
#[test]
fn the_keyring_is_left_alone_when_told_or_without_the_environment_import() {
    for (args, import) in [(vec!["--keyring", "none"], true), (vec![], false)] {
        let mut h = Harness::new();
        h.services(&["limen", "metator", "victi-shell"]);
        h.fake("systemctl", r#"echo "systemctl $*" >> "$LOG""#);
        h.fake("dbus-update-activation-environment", "true");
        h.fake("gnome-keyring-daemon", r#"echo "keyring $*" >> "$LOG""#);
        h.serve_sockets();
        let mut all = vec!["--only", "limen,metator,shell"];
        all.extend(args.iter().copied());
        h.start_with(&all, !import);
        h.wait_for("the shell", |h| {
            !h.lines_with("start victi-shell").is_empty()
        });
        sleep(Duration::from_millis(300));
        assert!(h.lines_with("keyring").is_empty(), "{:#?}", h.lines());
        if import {
            assert!(h.stderr().contains("keyring: none"), "{}", h.stderr());
        }
        assert!(h.terminate().success());
        h.assert_nothing_left();
    }
}

#[test]
fn only_starts_a_subset_and_missing_parts_are_skipped() {
    let mut h = Harness::new();
    // No victi-lock installed; victi-portal installed but no session bus.
    h.services(&["limen", "metator", "victi-shell", "victi-portal"]);
    h.serve_sockets();
    h.start(&[]);
    h.wait_for("the shell", |h| {
        !h.lines_with("start victi-shell").is_empty()
    });
    sleep(Duration::from_millis(300));
    let stderr = h.stderr();
    assert_eq!(
        stderr
            .matches("victi-lock is not installed; skipping it")
            .count(),
        1,
        "{stderr}"
    );
    assert!(
        stderr.contains("no session bus; not starting victi-portal"),
        "{stderr}"
    );
    assert!(h.lines_with("start victi-portal").is_empty());
    assert!(!stderr.contains("giving up"), "{stderr}");
    assert!(h.running());
    let status = h.terminate();
    assert!(status.success());
    h.assert_nothing_left();

    let mut h = Harness::new().with_bus();
    h.services(&ALL);
    h.serve_sockets();
    h.start(&["--only", "limen,metator"]);
    h.wait_for("metator", |h| !h.lines_with("start metator").is_empty());
    sleep(Duration::from_millis(300));
    assert_eq!(h.lines_with("start ").len(), 2);
    h.terminate();
}

/// Context switches of every thread of a process so far.
fn wakeups(pid: u32) -> u64 {
    fs::read_dir(format!("/proc/{pid}/task"))
        .unwrap()
        .flatten()
        .filter_map(|t| fs::read_to_string(t.path().join("status")).ok())
        .map(|s| {
            s.lines()
                .filter(|l| l.contains("ctxt_switches:"))
                .filter_map(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())
                .sum::<u64>()
        })
        .sum()
}

/// With every part running and nothing happening, the launcher sleeps: it
/// is woken by a part's exit, a signal or a request, never by a timer (found
/// in a soak run: it looked at its parts every 20 ms). A part that exits is
/// still seen at once.
#[test]
fn an_idle_session_leaves_the_launcher_asleep() {
    let mut h = Harness::new();
    h.services(&["limen", "metator", "victi-shell"]);
    h.serve_sockets();
    h.start(&[]);
    h.wait_for("the shell", |h| {
        !h.lines_with("start victi-shell").is_empty()
    });
    sleep(Duration::from_millis(500));
    let pid = h.launcher.as_ref().unwrap().id();
    let before = wakeups(pid);
    sleep(Duration::from_secs(2));
    let woke = wakeups(pid) - before;
    assert!(
        woke <= 6,
        "the launcher woke {woke} times in 2 s of nothing"
    );

    // A part that exits is restarted as before.
    let shell = h
        .pids()
        .into_iter()
        .find(|(n, _)| n == "victi-shell")
        .unwrap()
        .1;
    let exited = Instant::now();
    unsafe { libc::kill(shell as i32, libc::SIGKILL) };
    h.wait_for("the shell started again", |h| {
        h.lines_with("start victi-shell").len() == 2
    });
    assert!(
        exited.elapsed() < Duration::from_secs(2),
        "the exit was seen late"
    );
    h.terminate();
    h.assert_nothing_left();
}

#[test]
fn the_shell_waits_for_metators_socket() {
    let mut h = Harness::new();
    h.services(&["limen", "metator", "victi-shell"]);
    h.metator_delay = Duration::from_millis(400);
    h.serve_sockets();
    h.start(&[]);
    h.wait_for("the shell", |h| {
        !h.lines_with("start victi-shell").is_empty()
    });
    let lines = h.lines();
    assert!(
        index_of(&lines, "METATOR-BOUND") < index_of(&lines, "start victi-shell"),
        "{lines:#?}"
    );
    assert!(h.stderr().contains("metator is ready"));
    h.terminate();

    // A metator that never answers holds the shell up only so long.
    let mut h = Harness::new();
    h.services(&["limen", "metator", "victi-shell"]);
    h.metator_delay = Duration::from_secs(1000);
    h.serve_sockets();
    let begun = Instant::now();
    h.start(&["--wm-ready-timeout-ms", "300"]);
    h.wait_for("the shell", |h| {
        !h.lines_with("start victi-shell").is_empty()
    });
    assert!(begun.elapsed() < Duration::from_secs(5));
    assert!(
        h.stderr().contains("did not answer within"),
        "{}",
        h.stderr()
    );
    h.terminate();
}

#[test]
fn restarts_a_part_that_exits_with_growing_delays() {
    let mut h = Harness::new();
    h.services(&["limen", "victi-shell"]);
    h.fake(
        "metator",
        &service_body(
            "metator",
            r#"n=0; [ -f "$DIR/count" ] && read n < "$DIR/count"; n=$((n+1)); echo $n > "$DIR/count"
echo "ts $(date +%s%N)" >> "$LOG"
[ $n -lt 3 ] && exit 1"#,
        ),
    );
    h.serve_sockets();
    h.start(&["--restart-delay-ms", "200"]);
    // The fake logs its start, then its time stamp: wait for the third
    // time stamp, not only the third start.
    h.wait_for("the third start of metator", |h| {
        h.lines_with("start metator").len() == 3 && h.lines_with("ts ").len() == 3
    });
    let ts: Vec<u128> = h
        .lines_with("ts ")
        .iter()
        .map(|l| l[3..].parse::<u128>().unwrap() / 1_000_000)
        .collect();
    assert_eq!(ts.len(), 3);
    assert!(ts[1] - ts[0] >= 200, "first gap too short: {ts:?}");
    assert!(ts[2] - ts[1] >= 400, "second gap too short: {ts:?}");
    sleep(Duration::from_millis(300));
    assert_eq!(
        h.lines_with("start metator").len(),
        3,
        "it kept running, so no more starts"
    );
    assert!(h.stderr().contains("restarting metator in 200ms"));
    h.terminate();
    h.assert_nothing_left();
}

#[test]
fn gives_up_on_a_part_that_keeps_failing_but_the_session_goes_on() {
    let mut h = Harness::new();
    h.services(&["limen", "victi-shell"]);
    h.fake(
        "metator",
        &format!("{}\nexit 1", r#"echo "start metator $$" >> "$LOG""#),
    );
    h.serve_sockets();
    h.start(&["--max-quick-failures", "3", "--restart-delay-ms", "50"]);
    h.wait_for("giving up", |h| h.stderr().contains("giving up on metator"));
    sleep(Duration::from_millis(400));
    assert_eq!(h.lines_with("start metator").len(), 3);
    assert!(h.running(), "the session must go on without the part");
    assert!(!h.lines_with("start victi-shell").is_empty());
    let status = h.terminate();
    assert!(status.success());
    h.assert_nothing_left();
}

#[test]
fn a_long_enough_run_resets_the_failure_count() {
    let mut h = Harness::new();
    h.services(&["limen"]);
    h.fake(
        "metator",
        &format!(
            "{}\nsleep 0.4\nexit 1",
            r#"echo "start metator $$" >> "$LOG""#
        ),
    );
    h.serve_sockets();
    h.start(&[
        "--only",
        "limen,metator",
        "--max-quick-failures",
        "2",
        "--stable-ms",
        "200",
    ]);
    h.wait_for("four runs", |h| h.lines_with("start metator").len() >= 4);
    assert!(!h.stderr().contains("giving up"));
    h.terminate();
}

#[test]
fn a_program_that_cannot_be_started_is_retried_then_given_up() {
    let mut h = Harness::new();
    h.services(&["limen"]);
    // Installed, but exec fails: its interpreter does not exist.
    h.raw_fake("metator", "#!/nonexistent/interpreter\n");
    h.serve_sockets();
    h.start(&[
        "--only",
        "limen,metator",
        "--max-quick-failures",
        "3",
        "--restart-delay-ms",
        "20",
    ]);
    h.wait_for("giving up", |h| h.stderr().contains("giving up on metator"));
    assert!(h.stderr().contains("cannot start metator"));
    h.terminate();
}

#[test]
fn a_lock_that_dies_holding_the_lock_is_taken_over() {
    let mut h = Harness::new();
    h.services(&["limen", "metator"]);
    // The first daemon locks and is killed while locked; the take-over
    // unlocks after a moment and exits; the second daemon stays.
    h.fake(
        "victi-lock",
        r#"echo "start victi-lock $$ ARGS=$*" >> "$LOG"
case " $* " in
*" --lock-now "*)
    echo locking; echo locked; sleep 0.3; echo checking; echo unlocked
    echo "unlocked by $$" >> "$LOG"; exit 0 ;;
esac
n=0; [ -f "$DIR/daemons" ] && read n < "$DIR/daemons"; n=$((n+1)); echo $n > "$DIR/daemons"
trap 'echo "stop victi-lock" >> "$LOG"; exit 0' TERM
if [ $n -eq 1 ]; then echo locking; echo locked; sleep 0.2; kill -9 $$; fi
while :; do sleep 0.05; done"#,
    );
    h.serve_sockets();
    h.start(&["--only", "limen,metator,lock"]);
    h.wait_for("the second daemon", |h| {
        h.lines_with("start victi-lock").len() == 3
    });
    let starts: Vec<String> = h
        .lines_with("start victi-lock")
        .iter()
        .map(|l| l.split("ARGS=").nth(1).unwrap_or("").to_string())
        .collect();
    assert!(
        starts[0].starts_with("--daemon --config-dir /cfg"),
        "{starts:?}"
    );
    assert!(
        starts[1].starts_with("--lock-now --config-dir /cfg"),
        "{starts:?}"
    );
    assert!(starts[2].starts_with("--daemon"), "{starts:?}");
    assert_eq!(h.lines_with("unlocked by").len(), 1);
    let stderr = h.stderr();
    assert!(
        stderr.contains("victi-lock died holding the lock"),
        "{stderr}"
    );
    assert!(stderr.contains("taken over and released"), "{stderr}");
    // What the lock says reaches the launcher's output.
    assert!(h.stdout().contains("victi-lock: locked"), "{}", h.stdout());
    assert!(h.running());
    h.terminate();
    h.assert_nothing_left();
}

#[test]
fn a_lock_daemon_that_fails_unlocked_is_restarted_not_taken_over() {
    let mut h = Harness::new();
    h.services(&["limen"]);
    h.fake(
        "victi-lock",
        r#"echo "start victi-lock $$ ARGS=$*" >> "$LOG"
n=0; [ -f "$DIR/daemons" ] && read n < "$DIR/daemons"; n=$((n+1)); echo $n > "$DIR/daemons"
# The first one locks, unlocks, and only then fails.
if [ $n -eq 1 ]; then echo locking; echo locked; echo unlocked; exit 1; fi
trap 'echo "stop victi-lock" >> "$LOG"; exit 0' TERM
while :; do sleep 0.05; done"#,
    );
    h.serve_sockets();
    h.start(&["--only", "limen,lock", "--lock-idle-after", "42"]);
    h.wait_for("two daemons", |h| {
        h.lines_with("start victi-lock").len() == 2
    });
    sleep(Duration::from_millis(300));
    let starts = h.lines_with("start victi-lock");
    assert_eq!(starts.len(), 2, "{starts:?}");
    assert!(
        starts
            .iter()
            .all(|l| l.contains("ARGS=--daemon --idle-after 42")),
        "{starts:?}"
    );
    assert!(
        h.stderr().contains("restarting victi-lock in"),
        "{}",
        h.stderr()
    );
    h.terminate();
    h.assert_nothing_left();
}

#[test]
fn the_lock_finds_the_shells_scene_through_the_environment_and_gets_its_arguments() {
    let mut h = Harness::new();
    h.services(&["limen", "victi-lock"]);
    let scenes = h.dir.join("scenes");
    fs::create_dir_all(scenes.join("lock")).unwrap();
    fs::write(scenes.join("lock/lock.scn"), "").unwrap();
    h.serve_sockets();
    let scenes_arg = scenes.display().to_string();
    h.start(&[
        "--only",
        "limen,lock",
        "--scenes",
        &scenes_arg,
        "--lock-arg",
        "--pam-service",
        "--lock-arg",
        "login",
    ]);
    h.wait_for("the lock", |h| !h.lines_with("start victi-lock").is_empty());
    let line = &h.lines_with("start victi-lock")[0];
    // victi-lock looks for $VICTI_SCENES/lock/lock.scn itself.
    assert!(
        line.contains("ARGS=--daemon --config-dir /cfg --pam-service login WD="),
        "{line}"
    );
    assert!(line.contains(&format!("SC={scenes_arg} ")), "{line}");
    h.terminate();
}

#[test]
fn programs_are_found_by_variable_then_path_then_source_tree() {
    let mut h = Harness::new();
    h.services(&["limen"]);
    // metator named by its variable, outside PATH.
    let other = h.dir.join("other");
    fs::create_dir_all(&other).unwrap();
    h.service("metator-elsewhere");
    fs::rename(h.dir.join("bin/metator-elsewhere"), other.join("metator")).unwrap();
    // The shell only in a source tree.
    let tree = h.dir.join("tree");
    let shell = tree.join("victi-shell/supervisor/target/release");
    fs::create_dir_all(&shell).unwrap();
    h.service("victi-shell");
    fs::rename(h.dir.join("bin/victi-shell"), shell.join("victi-shell")).unwrap();
    h.serve_sockets();
    let metator = other.join("metator").display().to_string();
    let tree_s = tree.display().to_string();
    h.launch(
        &[
            "--backend",
            "headless",
            "--no-env-import",
            "--dev",
            "--only",
            "limen,metator,shell",
        ],
        &[
            ("VICTI_METATOR", &metator),
            ("VICTI_DEV_ROOT", &tree_s),
            ("VICTI_SHELL", ""),
        ],
    );
    h.wait_for("the shell", |h| {
        !h.lines_with("start victi-shell").is_empty()
    });
    let m = &h.lines_with("start metator-elsewhere")[0];
    assert!(m.contains(&format!("BIN={metator}")), "{m}");
    let s = &h.lines_with("start victi-shell")[0];
    assert!(s.contains(&format!("BIN={tree_s}/victi-shell")), "{s}");
    h.terminate();

    // Without --dev the source tree is not looked at; the launcher's own
    // variables do not reach the parts.
    let mut h = Harness::new();
    h.services(&["limen", "metator"]);
    h.serve_sockets();
    h.launch(
        &["--backend", "headless", "--no-env-import"],
        &[
            ("VICTI_DEV_ROOT", &tree_s),
            ("VICTI_LIMEN", "limen"),
            ("VICTI_SHELL", "/nonexistent/victi-shell"),
        ],
    );
    h.wait_for("metator", |h| !h.lines_with("start metator").is_empty());
    sleep(Duration::from_millis(200));
    assert!(
        h.stderr().contains("victi-shell is not installed"),
        "{}",
        h.stderr()
    );
    let m = &h.lines_with("start metator")[0];
    assert!(m.contains("VS=unset"), "{m}");
    h.terminate();
}

#[test]
fn a_nested_limen_is_a_client_of_the_launchers_display() {
    let mut h = Harness::new();
    h.services(&["limen", "metator"]);
    h.serve_sockets();
    // No --backend: inside a Wayland session that means nested.
    h.launch(&["--no-env-import"], &[("WAYLAND_DISPLAY", "host-0")]);
    h.wait_for("metator", |h| !h.lines_with("start metator").is_empty());
    let limen = &h.lines_with("start limen")[0];
    assert!(limen.contains("ARGS=--backend nested "), "{limen}");
    assert!(limen.contains("WD=host-0 "), "{limen}");
    let metator = &h.lines_with("start metator")[0];
    assert!(metator.contains(&format!("WD={WM_SOCK} ")), "{metator}");
    assert!(metator.contains(&format!("CD={SOCK} ")), "{metator}");
    h.terminate();

    // Outside one, drm; limen gets no WAYLAND_DISPLAY at all.
    let mut h = Harness::new();
    h.services(&["limen"]);
    h.serve_sockets();
    h.launch(
        &[
            "--no-env-import",
            "--only",
            "limen",
            "--limen-arg",
            "--drm-connector",
            "--limen-arg",
            "DP-1",
        ],
        &[],
    );
    h.wait_for("limen", |h| !h.lines_with("start limen").is_empty());
    let limen = &h.lines_with("start limen")[0];
    assert!(limen.contains("ARGS=--backend drm "), "{limen}");
    assert!(limen.contains(" --drm-connector DP-1 "), "{limen}");
    assert!(limen.contains("WD=unset "), "{limen}");
    h.terminate();
}

#[test]
fn an_x_display_announced_by_limen_reaches_the_parts() {
    let mut h = Harness::new();
    h.services(&["metator", "victi-shell"]);
    h.fake(
        "limen",
        &service_body("limen", "echo WAYLAND_DISPLAY=sock-test; echo DISPLAY=:5"),
    );
    h.fake("systemctl", r#"echo "systemctl $*" >> "$LOG""#);
    h.serve_sockets();
    h.start_with(&["--only", "limen,metator,shell"], false);
    h.wait_for("the shell", |h| {
        !h.lines_with("start victi-shell").is_empty()
    });
    for part in ["metator", "victi-shell"] {
        let l = &h.lines_with(&format!("start {part} "))[0];
        assert!(l.contains("DISPLAY=:5 "), "{l}");
    }
    let import = &h.lines_with("systemctl --user import-environment")[0];
    assert!(import.ends_with(" DISPLAY"), "{import}");
    // limen's own output is passed on.
    assert!(h.stdout().contains("WAYLAND_DISPLAY=sock-test"));
    h.terminate();
}

#[test]
fn an_x_display_printed_after_the_sockets_still_reaches_the_parts() {
    let mut h = Harness::new();
    h.services(&["metator"]);
    // The sockets are bound 200 ms after the start; the lines come later.
    h.fake(
        "limen",
        &service_body(
            "limen",
            "sleep 0.5; echo WAYLAND_DISPLAY=sock-test; echo LIMEN_WM_DISPLAY=sock-test-wm; \
             sleep 0.1; echo DISPLAY=:6",
        ),
    );
    h.serve_sockets();
    h.start(&["--only", "limen,metator"]);
    h.wait_for("metator", |h| !h.lines_with("start metator").is_empty());
    let l = &h.lines_with("start metator")[0];
    assert!(l.contains("DISPLAY=:6 "), "{l}");
    h.terminate();

    // Without X11, limen is not asked for it.
    let mut h = Harness::new();
    h.services(&["limen"]);
    h.serve_sockets();
    h.start(&["--only", "limen", "--no-xwayland"]);
    h.wait_for("limen", |h| !h.lines_with("start limen").is_empty());
    let l = &h.lines_with("start limen")[0];
    assert!(!l.contains("--xwayland"), "{l}");
    h.terminate();
}

#[test]
fn the_session_ends_and_everything_stops_when_limen_exits() {
    let mut h = Harness::new().with_bus();
    h.services(&["metator", "victi-shell", "victi-lock", "victi-portal"]);
    h.fake(
        "limen",
        &format!(
            "{}\necho LIMEN_WM_DISPLAY=x\nsleep 1.2\necho 'limen-gone' >> \"$LOG\"\nexit 0",
            r#"echo "start limen $$" >> "$LOG""#
        ),
    );
    h.serve_sockets();
    h.start(&[]);
    h.wait_for("all parts", |h| h.lines_with("start ").len() == 5);
    let status = h.wait_exit();
    assert!(status.success(), "{status:?}");
    assert!(h.stderr().contains("limen exited"));
    assert_eq!(
        h.lines_with("stop "),
        [
            "stop victi-portal",
            "stop victi-lock",
            "stop victi-shell",
            "stop metator"
        ]
    );
    h.assert_nothing_left();

    // A limen that fails makes the launcher fail.
    let mut h = Harness::new();
    h.services(&["metator"]);
    h.fake(
        "limen",
        &format!(
            "{}\nsleep 0.8\nexit 7",
            r#"echo "start limen $$" >> "$LOG""#
        ),
    );
    h.serve_sockets();
    h.start(&["--only", "limen,metator"]);
    assert_eq!(h.wait_exit().code(), Some(1));
}

#[test]
fn nothing_else_starts_if_limen_dies_before_it_is_ready() {
    let mut h = Harness::new();
    h.services(&["metator", "victi-shell"]);
    h.fake(
        "limen",
        &format!("{}\nexit 3", r#"echo "start limen $$" >> "$LOG""#),
    );
    h.start(&[]);
    assert_eq!(h.wait_exit().code(), Some(1));
    assert!(
        h.stderr().contains("limen exited before it was ready"),
        "{}",
        h.stderr()
    );
    assert!(
        h.lines_with("start metator").is_empty() && h.lines_with("start victi-shell").is_empty()
    );
}

#[test]
fn without_limen_there_is_no_session() {
    let mut h = Harness::new();
    h.services(&["metator"]);
    h.start(&[]);
    assert_eq!(h.wait_exit().code(), Some(1));
    assert!(
        h.stderr().contains("limen is not installed"),
        "{}",
        h.stderr()
    );
    assert!(h.lines_with("start ").is_empty());
}

#[test]
fn limen_that_never_opens_its_sockets_times_out_and_is_stopped() {
    let mut h = Harness::new();
    h.services(&["limen", "metator"]);
    h.start(&["--ready-timeout-ms", "400"]);
    assert_eq!(h.wait_exit().code(), Some(1));
    assert!(
        h.stderr().contains("did not open its sockets"),
        "{}",
        h.stderr()
    );
    assert!(h.lines_with("start metator").is_empty());
    assert_eq!(h.lines_with("stop "), ["stop limen"]);
    h.assert_nothing_left();
}

#[test]
fn refuses_to_start_over_a_socket_somebody_else_serves() {
    let mut h = Harness::new();
    h.services(&["limen"]);
    let _other = UnixListener::bind(h.dir.join("run").join(SOCK)).unwrap();
    h.start(&["--only", "limen"]);
    assert_eq!(h.wait_exit().code(), Some(1));
    assert!(h.lines_with("start limen").is_empty());
}

#[test]
fn kills_a_part_that_ignores_sigterm_and_its_children() {
    let mut h = Harness::new();
    h.services(&["limen"]);
    h.fake(
        "metator",
        &format!(
            "{}\ntrap '' TERM\nsleep 1000 &\nwhile :; do sleep 0.05; done",
            r#"echo "start metator $$" >> "$LOG""#
        ),
    );
    h.serve_sockets();
    h.start(&["--only", "limen,metator", "--grace-ms", "300"]);
    h.wait_for("metator", |h| !h.lines_with("start metator").is_empty());
    let begun = Instant::now();
    let status = h.terminate();
    assert!(status.success());
    assert!(begun.elapsed() < Duration::from_secs(5));
    assert!(h.stderr().contains("ignored SIGTERM"), "{}", h.stderr());
    h.assert_nothing_left();
    // The `sleep 1000` of the fake died with its process group.
    let leftover = fs::read_dir("/proc")
        .unwrap()
        .flatten()
        .filter_map(|e| fs::read(e.path().join("cmdline")).ok())
        .any(|c| c.starts_with(format!("{}/bin/sleep\0", h.dir.display()).as_bytes()));
    assert!(!leftover, "a sleep of the fake is still running");
}

#[test]
fn needs_a_runtime_directory_for_relative_socket_names() {
    let status = Command::new(env!("CARGO_BIN_EXE_victi-session"))
        .env_clear()
        .arg("--no-env-import")
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(2));
}

#[test]
fn metator_draws_with_the_shells_scenes_and_every_part_knows_them() {
    let mut h = Harness::new();
    h.services(&["limen", "metator", "victi-shell"]);
    let scenes = h.dir.join("scenes");
    fs::create_dir_all(scenes.join("wm/frame")).unwrap();
    fs::write(scenes.join("wm/frame/frame.scn"), "").unwrap();
    h.serve_sockets();
    let scenes_arg = scenes.display().to_string();
    h.start(&["--only", "limen,metator,shell", "--scenes", &scenes_arg]);
    h.wait_for("the shell", |h| {
        !h.lines_with("start victi-shell").is_empty()
    });
    // metator looks in VICTI_SCENES itself (and where scenes are installed):
    // it is not given --scenes.
    let m = &h.lines_with("start metator")[0];
    assert!(m.contains("ARGS=--config-dir /cfg WD="), "{m}");
    for part in ["metator", "victi-shell"] {
        let l = &h.lines_with(&format!("start {part} "))[0];
        assert!(l.contains(&format!("SC={scenes_arg} ")), "{l}");
    }
    h.terminate();
}

#[test]
fn programs_next_to_the_launcher_come_first_and_the_parts_path_leads_to_them() {
    let mut h = Harness::new();
    // A staged tree: the launcher and its parts in one bin/, which is not on PATH.
    let staged = h.dir.join("staged/bin");
    fs::create_dir_all(&staged).unwrap();
    fs::copy(
        env!("CARGO_BIN_EXE_victi-session"),
        staged.join("victi-session"),
    )
    .unwrap();
    for name in ["limen", "metator", "scaena"] {
        h.service(name);
        fs::rename(h.dir.join("bin").join(name), staged.join(name)).unwrap();
    }
    // Another metator on PATH, which must not be taken.
    h.service("metator");
    h.serve_sockets();
    let mut cmd = Command::new(staged.join("victi-session"));
    cmd.env_clear()
        .env("PATH", h.dir.join("bin"))
        .env("XDG_RUNTIME_DIR", h.dir.join("run"))
        .args(["--socket", SOCK, "--backend", "headless", "--no-env-import"])
        .args(["--only", "limen,metator", "--grace-ms", "500"])
        .stdin(Stdio::null())
        .stdout(fs::File::create(h.dir.join("stdout")).unwrap())
        .stderr(fs::File::create(h.dir.join("stderr")).unwrap());
    h.launcher = Some(cmd.spawn().unwrap());
    h.wait_for("metator", |h| !h.lines_with("start metator").is_empty());
    let m = &h.lines_with("start metator")[0];
    assert!(
        m.contains(&format!("BIN={}/metator ", staged.display())),
        "{m}"
    );
    // The parts' PATH starts with links to the session's programs.
    let links = h.dir.join(format!("run/victi-session-{SOCK}/bin"));
    assert!(
        m.contains(&format!(
            " PATH={}:{}",
            links.display(),
            h.dir.join("bin").display()
        )),
        "{m}"
    );
    for name in ["limen", "metator", "scaena", "victi-session"] {
        let target = fs::read_link(links.join(name)).unwrap();
        assert_eq!(
            target,
            fs::canonicalize(staged.join(name)).unwrap(),
            "{name}"
        );
    }
    assert!(!links.join("victi-shell").exists(), "no shell was found");
    h.terminate();
    assert!(
        !h.dir.join(format!("run/victi-session-{SOCK}")).exists(),
        "the links are removed with the session"
    );
}

#[test]
fn the_lock_reads_its_own_settings_and_the_options_override_them() {
    let cfg = |text: &str| {
        let h = Harness::new();
        let dir = h.dir.join("cfg");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("shell.toml"), text).unwrap();
        h.services(&["limen", "victi-lock"]);
        (h, dir.display().to_string())
    };
    let table = "version = 1\n[lock]\nidle_after = 42\npam_service = \"login\"\n";
    // The file is victi-lock's to read: the launcher passes the directory only.
    let (mut h, dir) = cfg(table);
    h.serve_sockets();
    h.start(&["--only", "limen,lock", "--config-dir", &dir]);
    h.wait_for("the lock", |h| !h.lines_with("start victi-lock").is_empty());
    let l = &h.lines_with("start victi-lock")[0];
    assert!(
        l.contains(&format!("ARGS=--daemon --config-dir {dir} WD=")),
        "{l}"
    );
    h.terminate();
    // The options are passed on and win in the lock.
    let (mut h, dir) = cfg(table);
    h.serve_sockets();
    h.start(&[
        "--only",
        "limen,lock",
        "--config-dir",
        &dir,
        "--lock-idle-after",
        "7",
        "--lock-arg",
        "--pam-service",
        "--lock-arg",
        "other",
    ]);
    h.wait_for("the lock", |h| !h.lines_with("start victi-lock").is_empty());
    let l = &h.lines_with("start victi-lock")[0];
    assert!(
        l.contains(&format!(
            "ARGS=--daemon --idle-after 7 --config-dir {dir} --pam-service other WD="
        )),
        "{l}"
    );
    h.terminate();
    // idle_after = 0 turns off the lock on idle only: the daemon still locks
    // on request (a plain victi-lock) and before sleep, so it is started.
    let (mut h, dir) = cfg("version = 1\n[lock]\nidle_after = 0\n");
    h.serve_sockets();
    h.start(&["--only", "limen,lock", "--config-dir", &dir]);
    h.wait_for("the lock", |h| !h.lines_with("start victi-lock").is_empty());
    let l = &h.lines_with("start victi-lock")[0];
    assert!(l.contains("ARGS=--daemon --config-dir "), "{l}");
    h.terminate();
}

// ---- the launcher channel ---------------------------------------------------

/// Not a test of its own: the fakes run this test binary as a helper, with
/// `VICTI_TEST_HELPER` naming the part it plays (unset, it does nothing).
///
/// - `limen`: limen's side of the launcher channel (`--launcher-fd`, in
///   `CHANNEL_FD`): each message is one role byte with one descriptor; it
///   logs `channel ROLE`, writes `hello ROLE` to the descriptor (the program
///   at the other end reads it from its `WAYLAND_SOCKET`) and keeps it.
///   With `CHANNEL_CLOSE_AFTER=N` it closes the channel after N messages
///   and goes on running. SIGTERM: logs `stop limen` and exits.
/// - `client`: reads one line from `WAYLAND_SOCKET` and logs
///   `greeting NAME LINE`.
#[test]
fn helper() {
    let Ok(mode) = std::env::var("VICTI_TEST_HELPER") else {
        return;
    };
    let log = PathBuf::from(std::env::var("LOG").expect("LOG"));
    match mode.as_str() {
        "limen" => helper_limen(&log),
        "client" => helper_client(&log),
        other => panic!("unknown helper {other}"),
    }
    std::process::exit(0);
}

fn note(log: &Path, line: &str) {
    use std::io::Write;
    let mut f = fs::OpenOptions::new().append(true).open(log).unwrap();
    writeln!(f, "{line}").unwrap();
}

static TERMINATED: AtomicBool = AtomicBool::new(false);

extern "C" fn on_term(_: libc::c_int) {
    TERMINATED.store(true, Ordering::SeqCst);
}

/// One message from the channel: the role and the descriptor; `None` at end of file.
fn receive(channel: RawFd) -> Option<(u8, Option<RawFd>)> {
    let mut role = [0u8; 1];
    let mut iov = libc::iovec {
        iov_base: role.as_mut_ptr().cast(),
        iov_len: 1,
    };
    let mut control = [0u64; 8];
    let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
    msg.msg_iov = &mut iov;
    msg.msg_iovlen = 1;
    msg.msg_control = control.as_mut_ptr().cast();
    msg.msg_controllen = std::mem::size_of_val(&control) as _;
    let n = unsafe { libc::recvmsg(channel, &mut msg, libc::MSG_CMSG_CLOEXEC) };
    if n <= 0 {
        return None;
    }
    let mut fd = None;
    unsafe {
        let cmsg = libc::CMSG_FIRSTHDR(&msg);
        if !cmsg.is_null()
            && (*cmsg).cmsg_level == libc::SOL_SOCKET
            && (*cmsg).cmsg_type == libc::SCM_RIGHTS
        {
            fd = Some(std::ptr::read_unaligned(
                libc::CMSG_DATA(cmsg).cast::<RawFd>(),
            ));
        }
    }
    Some((role[0], fd))
}

fn helper_limen(log: &Path) {
    unsafe {
        libc::signal(
            libc::SIGTERM,
            on_term as extern "C" fn(libc::c_int) as libc::sighandler_t,
        );
    }
    let mut channel: Option<RawFd> = std::env::var("CHANNEL_FD")
        .ok()
        .and_then(|f| f.parse().ok());
    let close_after: Option<usize> = std::env::var("CHANNEL_CLOSE_AFTER")
        .ok()
        .and_then(|n| n.parse().ok());
    // limen's replies: the role byte of a client taken, `?` for one refused
    // (`CHANNEL_REFUSE=ROLE`), `L` after a lock client (`CHANNEL_LOCK_REPLY`).
    let replies = std::env::var_os("CHANNEL_REPLIES").is_some();
    let refuse = std::env::var("CHANNEL_REFUSE").ok();
    let lock_reply = std::env::var_os("CHANNEL_LOCK_REPLY").is_some();
    // limen going (`LIMEN_EXIT_FILE` appears): its channel and its clients'
    // connections close at once, the process exits `LIMEN_EXIT_DELAY_MS`
    // later with `LIMEN_EXIT_CODE`, as a limen stopping does.
    let exit_file = std::env::var_os("LIMEN_EXIT_FILE").map(PathBuf::from);
    let exit_delay = Duration::from_millis(
        std::env::var("LIMEN_EXIT_DELAY_MS")
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or(0),
    );
    let exit_code: i32 = std::env::var("LIMEN_EXIT_CODE")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    let reply = |fd: RawFd, byte: u8| {
        unsafe {
            libc::send(
                fd,
                (&byte as *const u8).cast(),
                1,
                libc::MSG_DONTWAIT | libc::MSG_NOSIGNAL,
            )
        };
    };
    let mut kept: Vec<OwnedFd> = Vec::new();
    let mut messages = 0;
    loop {
        if TERMINATED.load(Ordering::SeqCst) {
            note(log, "stop limen");
            return;
        }
        if exit_file.as_ref().is_some_and(|f| f.exists()) {
            if let Some(fd) = channel.take() {
                unsafe { libc::close(fd) };
            }
            kept.clear();
            note(log, "limen going");
            sleep(exit_delay);
            note(log, "limen gone");
            std::process::exit(exit_code);
        }
        let Some(fd) = channel else {
            sleep(Duration::from_millis(50));
            continue;
        };
        let mut pfd = libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };
        if unsafe { libc::poll(&mut pfd, 1, 50) } <= 0 {
            continue;
        }
        match receive(fd) {
            None => {
                note(log, "channel closed");
                unsafe { libc::close(fd) };
                channel = None;
            }
            Some((role, client)) => {
                messages += 1;
                let role = role as char;
                match client {
                    Some(client) if refuse.as_deref() == Some(role.to_string().as_str()) => {
                        drop(unsafe { OwnedFd::from_raw_fd(client) });
                        note(log, &format!("channel {role} refused"));
                        if replies {
                            reply(fd, b'?');
                        }
                    }
                    // The portal's process: a pidfd, whose process is noted.
                    Some(client) if role == 'p' => {
                        let client = unsafe { OwnedFd::from_raw_fd(client) };
                        let info =
                            fs::read_to_string(format!("/proc/self/fdinfo/{}", client.as_raw_fd()))
                                .unwrap_or_default();
                        let pid = info
                            .lines()
                            .find_map(|l| l.strip_prefix("Pid:"))
                            .map_or("none", str::trim)
                            .to_string();
                        note(log, &format!("channel p pid {pid}"));
                        if replies {
                            reply(fd, b'p');
                        }
                        kept.push(client);
                    }
                    Some(client) => {
                        let client = unsafe { OwnedFd::from_raw_fd(client) };
                        note(log, &format!("channel {role}"));
                        if replies {
                            reply(fd, role as u8);
                        }
                        if lock_reply && role == 'l' {
                            reply(fd, b'L');
                        }
                        let mut stream = UnixStream::from(client.try_clone().unwrap());
                        use std::io::Write;
                        let _ = writeln!(stream, "hello {role}");
                        kept.push(client);
                    }
                    None => note(log, &format!("channel {role} without a descriptor")),
                }
                if close_after == Some(messages) {
                    note(log, "closing the channel");
                    unsafe { libc::close(fd) };
                    channel = None;
                }
            }
        }
    }
}

fn helper_client(log: &Path) {
    use std::io::BufRead;
    let name = std::env::var("HELPER_NAME").unwrap_or_default();
    let Some(fd) = std::env::var("WAYLAND_SOCKET")
        .ok()
        .and_then(|f| f.parse::<RawFd>().ok())
    else {
        note(log, &format!("greeting {name} no WAYLAND_SOCKET"));
        return;
    };
    let stream = unsafe { UnixStream::from_raw_fd(fd) };
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let mut line = String::new();
    let _ = std::io::BufReader::new(stream).read_line(&mut line);
    note(log, &format!("greeting {name} {}", line.trim()));
}

/// A fake limen that takes the channel: it logs its start, prints limen's
/// start-up lines (`LIMEN_WM_DISPLAY=` empty), then is [`helper`]'s limen.
fn channel_limen(h: &Harness, env: &str) {
    fs::write(h.dir.join("limen-channel"), "").unwrap();
    h.fake(
        "limen",
        &format!(
            r#"{}
fd=; prev=
for a in "$@"; do [ "$prev" = --launcher-fd ] && fd=$a; prev=$a; done
echo WAYLAND_DISPLAY=sock-test; echo LIMEN_WM_DISPLAY=
LOG=$LOG CHANNEL_FD=$fd VICTI_TEST_HELPER=limen {env} exec "$HELPER" --exact helper --nocapture -q"#,
            start_line("limen")
        ),
    );
}

/// A fake that reads its greeting from `WAYLAND_SOCKET` (in a helper of its
/// own) and runs until SIGTERM.
fn channel_client(h: &Harness, name: &str, before_loop: &str) {
    h.fake(
        name,
        &service_body(
            name,
            &format!(
                r#"LOG=$LOG VICTI_TEST_HELPER=client HELPER_NAME={name} "$HELPER" --exact helper --nocapture -q > /dev/null 2>&1 &
{before_loop}"#
            ),
        ),
    );
}

/// The descriptors above standard error of a process, as `readlink` shows
/// them, but for the script a shell keeps open.
fn open_fds(pid: u32) -> Vec<(RawFd, String)> {
    let mut fds: Vec<(RawFd, String)> = fs::read_dir(format!("/proc/{pid}/fd"))
        .unwrap()
        .flatten()
        .filter_map(|e| {
            let fd: RawFd = e.file_name().to_str()?.parse().ok()?;
            let target = fs::read_link(e.path()).ok()?.display().to_string();
            Some((fd, target))
        })
        .filter(|(fd, target)| *fd > 2 && !target.contains("/bin/"))
        .collect();
    fds.sort();
    fds
}

/// The value of `KEY=` in a fake's start line.
fn field(line: &str, key: &str) -> String {
    line.split_whitespace()
        .find_map(|w| w.strip_prefix(&format!("{key}=")))
        .unwrap_or_else(|| panic!("no {key}= in {line}"))
        .to_string()
}

#[test]
fn the_channel_hands_metator_and_the_lock_connections_of_their_own() {
    let mut h = Harness::new().with_bus();
    channel_limen(&h, "");
    channel_client(&h, "metator", "");
    channel_client(&h, "victi-lock", "");
    h.services(&["victi-shell", "victi-portal"]);
    h.serve_sockets();
    h.start(&["--max-quick-failures", "20"]);
    h.wait_for("all parts and both greetings", |h| {
        h.lines_with("start ").len() == 5 && h.lines_with("greeting ").len() == 2
    });
    let lines = h.lines();
    let line = |p: &str| lines[index_of(&lines, p)].clone();
    let limen = line("start limen");
    // The channel instead of a window-manager socket; never a debug socket.
    assert!(
        limen.contains("ARGS=--backend headless --socket sock-test --launcher-fd "),
        "{limen}"
    );
    assert!(!limen.contains("--wm-socket"), "{limen}");
    assert!(!limen.contains("--debug-socket"), "{limen}");
    assert!(limen.contains("WS=unset"), "{limen}");
    // Each trusted program got a connection whose other end limen was
    // handed with its role.
    assert_eq!(h.lines_with("channel "), ["channel w", "channel l"]);
    let mut greetings = h.lines_with("greeting ");
    greetings.sort();
    assert_eq!(
        greetings,
        ["greeting metator hello w", "greeting victi-lock hello l"]
    );
    let metator = line("start metator");
    // metator connects with WAYLAND_SOCKET; anything else of it, and the
    // programs it starts, use the ordinary socket.
    assert_ne!(field(&metator, "WS"), "unset", "{metator}");
    assert!(metator.contains(&format!("WD={SOCK} ")), "{metator}");
    assert!(metator.contains(&format!("CD={SOCK} ")), "{metator}");
    assert!(metator.contains("LWD=unset"), "{metator}");
    assert!(
        metator.contains(&format!(
            "MS={}",
            h.dir.join("run").join(METATOR_SOCK).display()
        )),
        "{metator}"
    );
    let lock = line("start victi-lock");
    assert_ne!(field(&lock, "WS"), "unset", "{lock}");
    for p in ["victi-shell", "victi-portal"] {
        let l = line(&format!("start {p} "));
        assert!(l.contains("WS=unset") && l.contains("LWD=unset"), "{l}");
    }
    // Every part is told where the launcher's request socket is.
    let socket = h.dir.join(format!("run/victi-session-{SOCK}.sock"));
    for l in h.lines_with("start ") {
        assert!(l.contains(&format!("SS={} ", socket.display())), "{l}");
    }

    // Descriptors: each part has exactly what it was meant to have.
    let pids: Vec<(String, u32)> = h.pids();
    let pid_of = |p: &str| pids.iter().find(|(n, _)| n == p).unwrap().1;
    for (part, wanted) in [("metator", &metator), ("victi-lock", &lock)] {
        let fds = open_fds(pid_of(part));
        let ws: RawFd = field(wanted, "WS").parse().unwrap();
        assert_eq!(fds.len(), 1, "{part}: {fds:?}");
        assert_eq!(fds[0].0, ws, "{part}: {fds:?}");
        assert!(fds[0].1.starts_with("socket:"), "{part}: {fds:?}");
    }
    // The shell: the session's word on the lock, and nothing else.
    let shell = line("start victi-shell ");
    let word: RawFd = shell
        .split("--lock-word-fd ")
        .nth(1)
        .and_then(|r| r.split_whitespace().next())
        .unwrap()
        .parse()
        .unwrap();
    let fds = open_fds(pid_of("victi-shell"));
    assert_eq!(fds.len(), 1, "victi-shell: {fds:?}");
    assert_eq!(fds[0].0, word, "victi-shell: {fds:?}");
    assert!(fds[0].1.starts_with("socket:"), "victi-shell: {fds:?}");
    let fds = open_fds(pid_of("victi-portal"));
    assert!(fds.is_empty(), "victi-portal has {fds:?}");
    let channel_fd: RawFd = limen
        .split("--launcher-fd ")
        .nth(1)
        .and_then(|r| r.split_whitespace().next())
        .unwrap()
        .parse()
        .unwrap();
    let limen_fds = open_fds(pid_of("limen"));
    assert!(
        limen_fds
            .iter()
            .any(|(fd, t)| *fd == channel_fd && t.starts_with("socket:")),
        "{limen_fds:?}"
    );

    // metator restarted, five times: a new connection each time.
    for n in 2..=6 {
        let old = h
            .pids()
            .into_iter()
            .rev()
            .find(|(p, _)| p == "metator")
            .unwrap()
            .1;
        unsafe { libc::kill(old as i32, libc::SIGKILL) };
        h.wait_for("metator again", |h| {
            h.lines_with("start metator").len() == n && h.lines_with("greeting metator").len() == n
        });
    }
    assert_eq!(h.lines_with("channel w").len(), 6);
    assert!(
        h.lines_with("greeting metator")
            .iter()
            .all(|l| l == "greeting metator hello w")
    );
    let ws: Vec<String> = h
        .lines_with("start metator")
        .iter()
        .map(|l| field(l, "WS"))
        .collect();
    assert!(ws.iter().all(|w| w != "unset"), "{ws:?}");

    let status = h.terminate();
    assert!(status.success(), "{status:?}\n{}", h.stderr());
    assert!(h.lines_with("stop limen").len() == 1);
    h.assert_nothing_left();
    assert!(!socket.exists(), "the request socket goes with the session");
}

#[test]
fn without_the_channel_the_window_manager_has_its_socket() {
    // An old limen: no --launcher-fd in its --help.
    let mut h = Harness::new();
    h.services(&["limen", "metator"]);
    h.serve_sockets();
    h.start(&["--only", "limen,metator"]);
    h.wait_for("metator", |h| !h.lines_with("start metator").is_empty());
    let limen = &h.lines_with("start limen")[0];
    assert!(limen.contains(&format!("--wm-socket {WM_SOCK}")), "{limen}");
    assert!(!limen.contains("--launcher-fd"), "{limen}");
    assert!(
        h.stderr().contains("does not take --launcher-fd"),
        "{}",
        h.stderr()
    );
    let m = &h.lines_with("start metator")[0];
    assert!(
        m.contains(&format!("WD={WM_SOCK} ")) && m.contains("WS=unset"),
        "{m}"
    );
    h.terminate();

    // A limen that takes it, turned off.
    let mut h = Harness::new();
    channel_limen(&h, "");
    h.services(&["metator"]);
    h.serve_sockets();
    h.start(&["--only", "limen,metator", "--no-launcher-channel"]);
    h.wait_for("metator", |h| !h.lines_with("start metator").is_empty());
    let limen = &h.lines_with("start limen")[0];
    assert!(
        limen.contains("--wm-socket") && !limen.contains("--launcher-fd"),
        "{limen}"
    );
    assert!(
        h.stderr().contains("--no-launcher-channel"),
        "{}",
        h.stderr()
    );
    assert!(h.lines_with("channel ").is_empty());
    h.terminate();
}

/// limen's `--features` decides whether the channel is used; a limen
/// without it (an error) is asked for its `--help` as before.
#[test]
fn the_channel_is_probed_with_features_and_help_for_older_limens() {
    // `--features` lists launcher-fd; `--help` does not name the option.
    let mut h = Harness::new();
    channel_limen(&h, "");
    fs::remove_file(h.dir.join("limen-channel")).unwrap();
    fs::write(
        h.dir.join("limen-features"),
        "launcher-fd\nlauncher-replies\n",
    )
    .unwrap();
    channel_client(&h, "metator", "");
    h.serve_sockets();
    h.start(&["--only", "limen,metator"]);
    h.wait_for("metator's connection", |h| {
        !h.lines_with("channel w").is_empty()
    });
    let limen = &h.lines_with("start limen")[0];
    assert!(limen.contains("--launcher-fd"), "{limen}");
    h.terminate();

    // `--features` without launcher-fd: no channel, whatever `--help` says.
    let mut h = Harness::new();
    channel_limen(&h, "");
    fs::write(h.dir.join("limen-features"), "xwayland\n").unwrap();
    h.services(&["metator"]);
    h.serve_sockets();
    h.start(&["--only", "limen,metator"]);
    h.wait_for("metator", |h| !h.lines_with("start metator").is_empty());
    let limen = &h.lines_with("start limen")[0];
    assert!(!limen.contains("--launcher-fd"), "{limen}");
    assert!(
        h.stderr().contains("does not take --launcher-fd"),
        "{}",
        h.stderr()
    );
    h.terminate();
}

/// When limen lists `shell-fd` among its features, the launcher makes the
/// shell channel: limen is started with one end (`--shell-fd N`), the
/// shell with the other, and each has it as a socket of its own; a limen
/// that does not list it gets none, nor does the shell.
#[test]
fn the_shell_channel_joins_limen_and_the_shell_when_limen_takes_it() {
    for takes in [true, false] {
        let mut h = Harness::new();
        channel_limen(&h, "");
        let features = if takes {
            "launcher-fd\nlauncher-replies\nshell-fd\n"
        } else {
            "launcher-fd\nlauncher-replies\n"
        };
        fs::write(h.dir.join("limen-features"), features).unwrap();
        h.services(&["metator", "victi-shell"]);
        h.serve_sockets();
        h.start(&["--only", "limen,metator,shell"]);
        h.wait_for("limen and the shell", |h| {
            !h.lines_with("start limen").is_empty() && !h.lines_with("start victi-shell").is_empty()
        });
        let given = |line: &str| -> Option<(u32, RawFd)> {
            let words: Vec<&str> = line.split_whitespace().collect();
            let pid = words[2].parse().ok()?;
            let at = words.iter().position(|w| *w == "--shell-fd")?;
            Some((pid, words[at + 1].parse().ok()?))
        };
        let limen = given(&h.lines_with("start limen")[0]);
        let shell = given(&h.lines_with("start victi-shell")[0]);
        if !takes {
            assert_eq!((limen, shell), (None, None));
            h.terminate();
            continue;
        }
        for (who, given) in [("limen", limen), ("the shell", shell)] {
            let (pid, fd) = given.unwrap_or_else(|| panic!("{who} has no --shell-fd"));
            let fds = open_fds(pid);
            assert!(
                fds.iter()
                    .any(|(n, t)| *n == fd && t.starts_with("socket:")),
                "{who}: descriptor {fd} is not a socket: {fds:?}"
            );
        }
        h.terminate();
    }
}

/// The portal's process is named to limen by a pidfd over the launcher
/// channel (role `p`) when limen takes it (`launcher-portal`), so that limen
/// protects the consent dialog of that process alone; with a limen that
/// does not, nothing is sent.
#[test]
fn the_portals_process_is_named_to_limen_when_limen_takes_it() {
    for takes in [true, false] {
        let mut h = Harness::new().with_bus();
        channel_limen(&h, "CHANNEL_REPLIES=1");
        let features = if takes {
            "launcher-fd\nlauncher-replies\nlauncher-portal\n"
        } else {
            "launcher-fd\nlauncher-replies\n"
        };
        fs::write(h.dir.join("limen-features"), features).unwrap();
        h.services(&["metator", "victi-portal"]);
        h.serve_sockets();
        h.start(&["--only", "limen,metator,portal"]);
        h.wait_for("limen and the portal", |h| {
            !h.lines_with("start limen").is_empty()
                && !h.lines_with("start victi-portal").is_empty()
        });
        let portal: u32 = h.lines_with("start victi-portal")[0]
            .split_whitespace()
            .nth(2)
            .unwrap()
            .parse()
            .unwrap();
        if takes {
            h.wait_for("the portal named to limen", |h| {
                !h.lines_with("channel p").is_empty()
            });
            assert_eq!(
                h.lines_with("channel p"),
                [format!("channel p pid {portal}")]
            );
        } else {
            sleep(Duration::from_millis(500));
            assert!(h.lines_with("channel p").is_empty());
        }
        h.terminate();
    }
}

/// limen's replies on the channel: a refused connection is said in the log;
/// `L` (a lock began) counts as the lock being held, so a lock program that
/// dies before saying anything itself is still taken over.
#[test]
fn limens_replies_are_read() {
    let mut h = Harness::new();
    channel_limen(&h, "CHANNEL_REPLIES=1 CHANNEL_REFUSE=w");
    h.services(&["metator"]);
    h.serve_sockets();
    h.start(&["--only", "limen,metator"]);
    h.wait_for("the refusal said", |h| {
        h.stderr()
            .contains("limen refused the connection handed to it for metator")
    });
    h.terminate();

    let mut h = Harness::new();
    channel_limen(&h, "CHANNEL_REPLIES=1 CHANNEL_LOCK_REPLY=1");
    h.services(&["metator"]);
    // The daemon dies without a word of its own; the take-over unlocks.
    h.fake(
        "victi-lock",
        r#"echo "start victi-lock $$ ARGS=$*" >> "$LOG"
case " $* " in
*" --lock-now "*)
    echo locking; echo locked; sleep 0.3; echo unlocked
    echo "unlocked by $$" >> "$LOG"; exit 0 ;;
esac
n=0; [ -f "$DIR/daemons" ] && read n < "$DIR/daemons"; n=$((n+1)); echo $n > "$DIR/daemons"
trap 'echo "stop victi-lock" >> "$LOG"; exit 0' TERM
if [ $n -eq 1 ]; then sleep 0.5; kill -9 $$; fi
while :; do sleep 0.05; done"#,
    );
    h.serve_sockets();
    h.start(&["--only", "limen,metator,lock"]);
    h.wait_for("the take-over and the daemon again", |h| {
        h.lines_with("start victi-lock").len() == 3
    });
    let second = &h.lines_with("start victi-lock")[1];
    assert!(second.contains("--lock-now"), "{second}");
    assert!(
        h.stderr().contains("victi-lock died holding the lock"),
        "{}",
        h.stderr()
    );
    h.terminate();
    h.assert_nothing_left();
}

/// A limen that ended abnormally while its state file says `locked` ends
/// the login session even when nothing else said the session was locked;
/// one that says `unlocked` does not. Status 4 (the channel closed) is said.
#[test]
fn limens_state_file_decides_a_locked_end() {
    let limen = |h: &Harness, state: &str, end: &str| {
        h.fake(
            "limen",
            &format!(
                r#"{}
echo WAYLAND_DISPLAY=sock-test; echo LIMEN_WM_DISPLAY=sock-test-wm
echo LIMEN_STATE_FILE=$DIR/limen.state
echo {state} > "$DIR/limen.state"
trap 'echo "stop limen" >> "$LOG"; exit 0' TERM
while [ ! -e "$DIR/limen-exit" ]; do sleep 0.05; done
{end}"#,
                start_line("limen")
            ),
        );
        h.fake("loginctl", r#"echo "loginctl $*" >> "$LOG""#);
    };
    let args = [
        "--backend",
        "headless",
        "--no-env-import",
        "--only",
        "limen,metator",
        "--on-locked-exit",
        "end-login-session",
    ];
    let mut h = Harness::new();
    limen(&h, "locked", "kill -9 $$");
    h.services(&["metator"]);
    h.serve_sockets();
    h.launch(&args, &[("XDG_SESSION_ID", "c9")]);
    h.wait_for("metator", |h| !h.lines_with("start metator").is_empty());
    fs::write(h.dir.join("limen-exit"), "").unwrap();
    assert_eq!(h.wait_exit().code(), Some(1));
    assert_eq!(h.lines_with("loginctl"), ["loginctl terminate-session c9"]);
    assert!(h.stderr().contains("state file says"), "{}", h.stderr());

    let mut h = Harness::new();
    limen(&h, "unlocked", "exit 4");
    h.services(&["metator"]);
    h.serve_sockets();
    h.launch(&args, &[("XDG_SESSION_ID", "c10")]);
    h.wait_for("metator", |h| !h.lines_with("start metator").is_empty());
    fs::write(h.dir.join("limen-exit"), "").unwrap();
    assert_eq!(h.wait_exit().code(), Some(1));
    assert!(h.lines_with("loginctl").is_empty(), "{:?}", h.lines());
    assert!(
        h.stderr().contains("found the launcher channel closed"),
        "{}",
        h.stderr()
    );
}

#[test]
fn a_broken_channel_ends_the_session() {
    let mut h = Harness::new();
    // limen stops taking trusted clients after metator's first connection.
    channel_limen(&h, "CHANNEL_CLOSE_AFTER=1");
    channel_client(&h, "metator", "");
    h.services(&["victi-shell"]);
    h.serve_sockets();
    h.start(&["--only", "limen,metator,shell"]);
    h.wait_for("metator's greeting", |h| {
        h.lines_with("greeting metator").len() == 1
            && h.lines().iter().any(|l| l == "closing the channel")
    });
    let metator = h
        .pids()
        .into_iter()
        .find(|(p, _)| p == "metator")
        .unwrap()
        .1;
    unsafe { libc::kill(metator as i32, libc::SIGKILL) };
    let status = h.wait_exit();
    assert_eq!(status.code(), Some(1), "{}", h.stderr());
    let stderr = h.stderr();
    assert!(
        stderr.contains("the launcher channel is closed"),
        "{stderr}"
    );
    assert!(stderr.contains("the session ends"), "{stderr}");
    // No metator was started without its connection.
    assert_eq!(h.lines_with("start metator").len(), 1);
    assert!(h.lines_with("stop limen").len() == 1, "{:?}", h.lines());
    h.assert_nothing_left();
}

/// Connects to the launcher's request socket and asks for `line`; the
/// answer.
fn ask(h: &Harness, line: &str) -> String {
    use std::io::{BufRead, Write};
    let path = h.dir.join(format!("run/victi-session-{SOCK}.sock"));
    let mut s = UnixStream::connect(&path).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    writeln!(s, "{line}").unwrap();
    let mut answer = String::new();
    let _ = std::io::BufReader::new(s).read_line(&mut answer);
    answer.trim().to_string()
}

/// The shell is handed the session's word on the lock (`--lock-word-fd`):
/// what the lock program says, told on a descriptor only the launcher and
/// that start of the shell hold, the state first at every start. The
/// shell believes an unlock from it alone (victi-shell's
/// supervisor/src/lockword.rs).
#[test]
fn the_shell_is_told_the_lock_on_a_descriptor_of_its_own() {
    let mut h = Harness::new();
    h.services(&["limen", "metator"]);
    // The shell's fake writes down every word it reads.
    h.fake(
        "victi-shell",
        &format!(
            r#"{}
fd=""; prev=""
for a in "$@"; do [ "$prev" = "--lock-word-fd" ] && fd=$a; prev=$a; done
eval "exec 3<&$fd"
(while read -r w <&3; do echo "word $$ $w" >> "$LOG"; done) &
reader=$!
trap 'kill $reader; echo "stop victi-shell" >> "$LOG"; exit 0' TERM
while :; do sleep 0.05; done"#,
            start_line("victi-shell")
        ),
    );
    h.fake(
        "victi-lock",
        &format!(
            r#"{}
trap 'echo "stop victi-lock" >> "$LOG"; exit 0' TERM
while [ ! -e "$DIR/lock" ]; do sleep 0.05; done
echo locking; echo locked
while [ ! -e "$DIR/unlock" ]; do sleep 0.05; done
echo checking; echo unlocked
while :; do sleep 0.05; done"#,
            start_line("victi-lock")
        ),
    );
    h.serve_sockets();
    h.start(&["--only", "limen,metator,shell,lock"]);
    let words = |h: &Harness| -> Vec<String> {
        h.lines_with("word ")
            .iter()
            .map(|l| l.rsplit(' ').next().unwrap_or("").to_string())
            .collect()
    };
    h.wait_for("the first word", |h| words(h) == ["unlocked"]);
    let start = h.lines_with("start victi-shell")[0].clone();
    assert!(start.contains("--lock-word-fd "), "{start}");
    // The lock: told once (`locking` and `locked` are one state).
    fs::write(h.dir.join("lock"), "").unwrap();
    h.wait_for("locked", |h| words(h) == ["unlocked", "locked"]);
    // A new start of the shell is told the state at once.
    let shell = h
        .pids()
        .into_iter()
        .find(|(n, _)| n == "victi-shell")
        .unwrap()
        .1;
    unsafe { libc::kill(shell as i32, libc::SIGKILL) };
    h.wait_for("the shell again, told it is locked", |h| {
        h.lines_with("start victi-shell").len() == 2 && words(h) == ["unlocked", "locked", "locked"]
    });
    fs::write(h.dir.join("unlock"), "").unwrap();
    h.wait_for("unlocked", |h| {
        words(h) == ["unlocked", "locked", "locked", "unlocked"]
    });
    h.terminate();
}

#[test]
fn a_lock_asked_of_the_launcher_is_a_trusted_lock_program() {
    let mut h = Harness::new();
    channel_limen(&h, "");
    h.services(&["metator"]);
    // A daemon that never locks (as one that hangs); a --lock-now that
    // locks, and unlocks when told.
    h.fake(
        "victi-lock",
        &format!(
            r#"{}
case " $* " in
*" --lock-now "*)
    echo locking; echo locked
    while [ ! -e "$DIR/unlock" ]; do sleep 0.05; done
    echo unlocked; echo "unlocked by $$" >> "$LOG"; exit 0 ;;
esac
trap 'echo "stop victi-lock" >> "$LOG"; exit 0' TERM
while :; do sleep 0.05; done"#,
            start_line("victi-lock")
        ),
    );
    h.serve_sockets();
    h.start(&["--only", "limen,metator,lock"]);
    // Its connection handed in and its own start logged (a stop before
    // that would leave no line of it).
    h.wait_for("the daemon", |h| {
        h.lines_with("channel l").len() == 1 && h.lines_with("start victi-lock").len() == 1
    });
    let path = h.dir.join(format!("run/victi-session-{SOCK}.sock"));
    let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    assert!(ask(&h, "unlock").starts_with("error:"));

    assert_eq!(ask(&h, "lock"), "locked");
    let starts = h.lines_with("start victi-lock");
    assert_eq!(starts.len(), 2, "{starts:?}");
    assert!(starts[1].contains("ARGS=--lock-now "), "{starts:?}");
    assert_ne!(field(&starts[1], "WS"), "unset");
    // The daemon that did not lock was stopped; the lock came through the
    // channel as the lock program's.
    assert_eq!(h.lines_with("stop victi-lock").len(), 1);
    assert_eq!(h.lines_with("channel l").len(), 2);
    assert!(
        h.stderr().contains("the lock daemon did not"),
        "{}",
        h.stderr()
    );
    // Asked again while locked: answered at once, no third program.
    assert_eq!(ask(&h, "lock"), "locked");
    assert_eq!(h.lines_with("start victi-lock").len(), 2);

    // Unlocked: the daemon is started again.
    fs::write(h.dir.join("unlock"), "").unwrap();
    h.wait_for("the daemon again", |h| {
        h.lines_with("start victi-lock").len() == 3
    });
    assert!(h.lines_with("start victi-lock")[2].contains("ARGS=--daemon"));
    h.terminate();
    h.assert_nothing_left();

    // No lock program in the session: said so.
    let mut h = Harness::new();
    channel_limen(&h, "");
    h.services(&["metator"]);
    h.serve_sockets();
    h.start(&["--only", "limen,metator"]);
    h.wait_for("metator", |h| !h.lines_with("start metator").is_empty());
    let answer = ask(&h, "lock");
    assert!(answer.contains("no lock program"), "{answer}");
    h.terminate();
}

/// A session with the launcher channel, locked by its lock daemon; limen
/// goes once `DIR/limen-exit` exists (its channel and connections close at
/// once, it exits with status 3 `delay_ms` later), and the lock program
/// dies once `DIR/lock-die` exists.
fn locked_channel_session(h: &mut Harness, delay_ms: u64, session_id: &str) {
    channel_limen(
        h,
        &format!(
            "LIMEN_EXIT_FILE=$DIR/limen-exit LIMEN_EXIT_DELAY_MS={delay_ms} LIMEN_EXIT_CODE=3"
        ),
    );
    h.services(&["metator"]);
    h.fake(
        "victi-lock",
        &format!(
            r#"{}
LOG=$LOG VICTI_TEST_HELPER=client HELPER_NAME=victi-lock "$HELPER" --exact helper --nocapture -q > /dev/null 2>&1 &
echo locking; echo locked
trap 'echo "stop victi-lock" >> "$LOG"; exit 0' TERM
while [ ! -e "$DIR/lock-die" ]; do sleep 0.05; done
echo "victi-lock died" >> "$LOG"
exit 1"#,
            start_line("victi-lock")
        ),
    );
    h.fake("loginctl", r#"echo "loginctl $*" >> "$LOG""#);
    h.serve_sockets();
    h.launch(
        &[
            "--backend",
            "headless",
            "--no-env-import",
            "--only",
            "limen,metator,lock",
            "--on-locked-exit",
            "end-login-session",
        ],
        &[("XDG_SESSION_ID", session_id)],
    );
    h.wait_for("the lock", |h| h.stdout().contains("victi-lock: locked"));
}

/// The security property of a locked session's end, whichever of limen's
/// exit and the lock program's death the launcher sees first: the login
/// session ends once every part is stopped, and the launcher says limen's
/// exit was the cause. Before, a lock program that died first (it lost its
/// compositor) was taken over; the take-over found limen's channel closed,
/// and the session ended as for a broken channel, without limen's exit in
/// the log (the scenario `limen_gone_while_locked_ends_the_login_session`,
/// once under load).
#[test]
fn a_locked_session_ends_the_login_session_whichever_death_is_seen_first() {
    let assert_locked_end = |h: &mut Harness, id: &str| {
        assert_eq!(h.wait_exit().code(), Some(1), "{}", h.stderr());
        let lines = h.lines();
        let ended = index_of(&lines, &format!("loginctl terminate-session {id}"));
        assert!(index_of(&lines, "stop metator") < ended, "{lines:#?}");
        assert_eq!(h.lines_with("loginctl").len(), 1, "{lines:#?}");
        let stderr = h.stderr();
        assert!(stderr.contains("limen exited (exit code 3)"), "{stderr}");
        assert!(
            stderr.contains(&format!("ending login session {id}")),
            "{stderr}"
        );
        h.assert_nothing_left();
    };

    // The lock program dies first: limen has closed its channel and its
    // clients' connections, and exits 0.8 s later.
    let mut h = Harness::new();
    locked_channel_session(&mut h, 800, "c21");
    fs::write(h.dir.join("limen-exit"), "").unwrap();
    h.wait_for("limen going", |h| !h.lines_with("limen going").is_empty());
    fs::write(h.dir.join("lock-die"), "").unwrap();
    h.wait_for("the lock's death", |h| {
        !h.lines_with("victi-lock died").is_empty()
    });
    assert_locked_end(&mut h, "c21");
    let lines = h.lines();
    assert!(
        index_of(&lines, "victi-lock died") < index_of(&lines, "limen gone"),
        "{lines:#?}"
    );

    // limen exits first; the lock program would die after it.
    let mut h = Harness::new();
    locked_channel_session(&mut h, 0, "c22");
    fs::write(h.dir.join("limen-exit"), "").unwrap();
    h.wait_for("limen gone", |h| !h.lines_with("limen gone").is_empty());
    sleep(Duration::from_millis(300));
    fs::write(h.dir.join("lock-die"), "").unwrap();
    assert_locked_end(&mut h, "c22");
}

/// A fake lock daemon that locks at once, and a limen that exits with
/// `code` (or waits to be killed, with `None`) once `DIR/limen-exit` exists.
fn locked_session(h: &mut Harness, code: Option<i32>, args: &[&str], env: &[(&str, &str)]) {
    let exit = match code {
        Some(c) => format!("exit {c}"),
        None => "sleep 1000".into(),
    };
    h.fake(
        "limen",
        &format!(
            r#"{}
echo WAYLAND_DISPLAY=sock-test; echo LIMEN_WM_DISPLAY=sock-test-wm
trap 'echo "stop limen" >> "$LOG"; exit 0' TERM
while [ ! -e "$DIR/limen-exit" ]; do sleep 0.05; done
echo "limen-gone" >> "$LOG"
{exit}"#,
            start_line("limen")
        ),
    );
    h.services(&["metator"]);
    h.fake(
        "victi-lock",
        &service_body("victi-lock", "echo locking; echo locked"),
    );
    h.fake("loginctl", r#"echo "loginctl $*" >> "$LOG""#);
    h.serve_sockets();
    let mut all = vec!["--only", "limen,metator,lock"];
    all.extend_from_slice(args);
    let mut launch = vec!["--backend", "headless", "--no-env-import"];
    launch.extend(all);
    h.launch(&launch, env);
    h.wait_for("the lock", |h| h.stdout().contains("victi-lock: locked"));
}

#[test]
fn limen_stopping_while_locked_ends_the_login_session() {
    // limen says it stopped while locked (status 3).
    let mut h = Harness::new();
    locked_session(
        &mut h,
        Some(3),
        &["--on-locked-exit", "end-login-session"],
        &[("XDG_SESSION_ID", "c7")],
    );
    fs::write(h.dir.join("limen-exit"), "").unwrap();
    assert_eq!(h.wait_exit().code(), Some(1));
    let lines = h.lines();
    let ended = index_of(&lines, "loginctl terminate-session c7");
    // After every part was stopped.
    assert!(index_of(&lines, "stop victi-lock") < ended, "{lines:#?}");
    assert!(index_of(&lines, "stop metator") < ended, "{lines:#?}");
    assert_eq!(h.lines_with("loginctl").len(), 1);
    assert!(
        h.stderr().contains("ending login session c7"),
        "{}",
        h.stderr()
    );
    h.assert_nothing_left();

    // limen killed by a signal while the lock was held: the same.
    let mut h = Harness::new();
    locked_session(
        &mut h,
        None,
        &["--on-locked-exit", "end-login-session"],
        &[("XDG_SESSION_ID", "c8")],
    );
    let limen = h.pids().into_iter().find(|(p, _)| p == "limen").unwrap().1;
    unsafe { libc::kill(limen as i32, libc::SIGKILL) };
    assert_eq!(h.wait_exit().code(), Some(1));
    assert_eq!(h.lines_with("loginctl"), ["loginctl terminate-session c8"]);

    // Exit 3 without XDG_SESSION_ID: nothing to end, and said so.
    let mut h = Harness::new();
    locked_session(
        &mut h,
        Some(3),
        &["--on-locked-exit", "end-login-session"],
        &[],
    );
    fs::write(h.dir.join("limen-exit"), "").unwrap();
    h.wait_exit();
    assert!(h.lines_with("loginctl").is_empty());
    assert!(
        h.stderr().contains("XDG_SESSION_ID is not set"),
        "{}",
        h.stderr()
    );

    // Without XDG_SESSION_ID, the session logind names for the launcher's
    // pid (GetSessionByPID through busctl) is ended.
    let mut h = Harness::new();
    locked_session(
        &mut h,
        Some(3),
        &["--on-locked-exit", "end-login-session"],
        &[],
    );
    h.fake(
        "busctl",
        r#"echo "busctl $*" >> "$LOG"; echo 'o "/org/freedesktop/login1/session/_37"'"#,
    );
    let launcher = h.launcher.as_ref().unwrap().id();
    fs::write(h.dir.join("limen-exit"), "").unwrap();
    assert_eq!(h.wait_exit().code(), Some(1));
    assert_eq!(
        h.lines_with("busctl"),
        [format!(
            "busctl --system call org.freedesktop.login1 /org/freedesktop/login1 \
             org.freedesktop.login1.Manager GetSessionByPID u {launcher}"
        )]
    );
    assert_eq!(h.lines_with("loginctl"), ["loginctl terminate-session 7"]);
    assert!(
        h.stderr()
            .contains("logind says this process is in session 7"),
        "{}",
        h.stderr()
    );

    // logind knows no session for it: nothing to end, and said so.
    let mut h = Harness::new();
    locked_session(
        &mut h,
        Some(3),
        &["--on-locked-exit", "end-login-session"],
        &[],
    );
    h.fake(
        "busctl",
        r#"echo "busctl $*" >> "$LOG"; echo "Call failed: no session" >&2; exit 1"#,
    );
    fs::write(h.dir.join("limen-exit"), "").unwrap();
    h.wait_exit();
    assert_eq!(h.lines_with("busctl").len(), 1);
    assert!(h.lines_with("loginctl").is_empty());
    assert!(
        h.stderr().contains("logind names no session"),
        "{}",
        h.stderr()
    );

    // headless (as nested): never, whatever XDG_SESSION_ID names.
    let mut h = Harness::new();
    locked_session(&mut h, Some(3), &[], &[("XDG_SESSION_ID", "c9")]);
    fs::write(h.dir.join("limen-exit"), "").unwrap();
    h.wait_exit();
    assert!(h.lines_with("loginctl").is_empty());
    assert!(
        h.stderr().contains("not a console of its own"),
        "{}",
        h.stderr()
    );

    // A clean exit is limen saying it was not locked: the session just ends.
    let mut h = Harness::new();
    locked_session(
        &mut h,
        Some(0),
        &["--on-locked-exit", "end-login-session"],
        &[("XDG_SESSION_ID", "c10")],
    );
    fs::write(h.dir.join("limen-exit"), "").unwrap();
    assert_eq!(h.wait_exit().code(), Some(0));
    assert!(h.lines_with("loginctl").is_empty());

    // Unlocked, limen failing: no reason to end the login session.
    let mut h = Harness::new();
    h.fake(
        "limen",
        &format!(
            "{}\necho LIMEN_WM_DISPLAY=x\nsleep 0.8\nexit 1",
            start_line("limen")
        ),
    );
    h.services(&["metator"]);
    h.fake("loginctl", r#"echo "loginctl $*" >> "$LOG""#);
    h.serve_sockets();
    h.launch(
        &[
            "--backend",
            "headless",
            "--no-env-import",
            "--only",
            "limen,metator",
            "--on-locked-exit",
            "end-login-session",
        ],
        &[("XDG_SESSION_ID", "c11")],
    );
    assert_eq!(h.wait_exit().code(), Some(1));
    assert!(h.lines_with("loginctl").is_empty());
}

/// Without systemd (`--init elogind`, as on a system with another init): no
/// user manager is asked anything, D-Bus activation still gets the
/// session's variables, the launcher starts the XDG autostart entries
/// itself after the parts (one turned off by the person's own copy, one for
/// another desktop) and stops them before the parts.
#[test]
fn without_a_service_manager_the_launcher_runs_the_autostart_itself() {
    let mut h = Harness::new().with_bus();
    h.services(&["limen", "metator", "victi-shell", "autostarted"]);
    h.fake("systemctl", r#"echo "systemctl $*" >> "$LOG""#);
    h.fake(
        "dbus-update-activation-environment",
        r#"echo "dbus $*" >> "$LOG""#,
    );
    let user = h.dir.join("config/autostart");
    let system = h.dir.join("xdg/autostart");
    fs::create_dir_all(&user).unwrap();
    fs::create_dir_all(&system).unwrap();
    let entry = |dir: &Path, name: &str, body: &str| {
        fs::write(
            dir.join(name),
            format!("[Desktop Entry]\nType=Application\nName={name}\n{body}\n"),
        )
        .unwrap();
    };
    entry(&system, "a.desktop", "Exec=autostarted %U");
    entry(&system, "off.desktop", "Exec=autostarted off");
    entry(&user, "off.desktop", "Exec=autostarted off\nHidden=true");
    entry(
        &system,
        "kde.desktop",
        "Exec=autostarted kde\nOnlyShowIn=KDE;",
    );
    h.serve_sockets();
    let config = h.dir.join("config");
    let xdg = h.dir.join("xdg");
    h.launch(
        &[
            "--backend",
            "headless",
            "--only",
            "limen,metator,shell",
            "--init",
            "elogind",
            "--keyring",
            "none",
        ],
        &[
            ("XDG_CONFIG_HOME", config.to_str().unwrap()),
            ("XDG_CONFIG_DIRS", xdg.to_str().unwrap()),
        ],
    );
    h.wait_for("the autostart", |h| {
        !h.lines_with("start autostarted").is_empty()
    });
    let lines = h.lines();
    assert!(h.lines_with("systemctl").is_empty(), "{lines:#?}");
    assert_eq!(h.lines_with("start autostarted").len(), 1, "{lines:#?}");
    assert!(
        lines[index_of(&lines, "dbus")].starts_with("dbus WAYLAND_DISPLAY XDG_CURRENT_DESKTOP")
    );
    let stderr = h.stderr();
    // After the parts, in the launcher's own order (the fakes' lines are
    // written when each process gets to run, in any order).
    let shell = stderr
        .find("started victi-shell (pid")
        .expect("the shell started");
    let autostart = stderr
        .find("autostart: started autostarted (")
        .expect("the autostart");
    assert!(shell < autostart, "{stderr}");
    assert!(
        stderr.contains("init system: elogind (set by VICTI_INIT)"),
        "{stderr}"
    );
    assert!(
        stderr.contains("autostart: started autostarted ("),
        "{stderr}"
    );

    assert!(h.terminate().success());
    let lines = h.lines();
    assert!(
        index_of(&lines, "stop autostarted") < index_of(&lines, "stop victi-shell"),
        "{lines:#?}"
    );
    assert!(h.lines_with("systemctl").is_empty(), "{lines:#?}");
    h.assert_nothing_left();
}

/// Without systemd and without a session bus, the launcher runs itself
/// again under `dbus-run-session`, once; the parts never see the marker.
#[test]
fn without_a_service_manager_or_a_bus_the_launcher_starts_a_bus() {
    let mut h = Harness::new();
    h.services(&["limen", "metator"]);
    h.fake(
        "dbus-run-session",
        r#"echo "dbus-run-session $*" >> "$LOG"; shift; exec "$@""#,
    );
    h.fake("dbus-update-activation-environment", "true");
    h.serve_sockets();
    h.launch(
        &[
            "--backend",
            "headless",
            "--only",
            "limen,metator",
            "--init",
            "seatd",
            "--keyring",
            "none",
        ],
        &[],
    );
    h.wait_for("metator", |h| !h.lines_with("start metator").is_empty());
    let runs = h.lines_with("dbus-run-session");
    assert_eq!(runs.len(), 1, "{:?}", h.lines());
    assert!(runs[0].contains("victi-session --socket"), "{runs:?}");
    let stderr = h.stderr();
    assert!(
        stderr.contains("starting one (dbus-run-session)"),
        "{stderr}"
    );
    assert!(stderr.contains("going on without one"), "{stderr}");
    assert!(h.terminate().success());
    h.assert_nothing_left();
}

/// With no login manager (`--init seatd`) a locked end cannot end the login
/// session, and says why; nothing is run for it.
#[test]
fn without_a_login_manager_a_locked_end_says_why() {
    let mut h = Harness::new();
    h.fake(
        "limen",
        &format!(
            r#"{}
echo WAYLAND_DISPLAY=sock-test; echo LIMEN_WM_DISPLAY=sock-test-wm
trap 'echo "stop limen" >> "$LOG"; exit 0' TERM
while [ ! -e "$DIR/limen-exit" ]; do sleep 0.05; done
exit 3"#,
            start_line("limen")
        ),
    );
    h.fake("loginctl", r#"echo "loginctl $*" >> "$LOG""#);
    h.services(&["metator"]);
    h.serve_sockets();
    h.launch(
        &[
            "--backend",
            "headless",
            "--no-env-import",
            "--only",
            "limen,metator",
            "--on-locked-exit",
            "end-login-session",
            "--init",
            "seatd",
        ],
        &[("XDG_SESSION_ID", "c11")],
    );
    h.wait_for("metator", |h| !h.lines_with("start metator").is_empty());
    fs::write(h.dir.join("limen-exit"), "").unwrap();
    h.wait_exit();
    assert!(h.lines_with("loginctl").is_empty(), "{:?}", h.lines());
    assert!(
        h.stderr()
            .contains("could not end login session c11 (Ending the login session is not available"),
        "{}",
        h.stderr()
    );
}
