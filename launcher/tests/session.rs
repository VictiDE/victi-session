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
    os::unix::{fs::PermissionsExt, net::UnixListener},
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

    /// Installs an executable fake named `name` whose body is shell.
    fn fake(&self, name: &str, body: &str) {
        let script = format!(
            "#!/bin/sh\nLOG={}\nDIR={}\n{body}\n",
            self.log_path().display(),
            self.dir.display()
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

impl Drop for Harness {
    fn drop(&mut self) {
        if let Some(mut l) = self.launcher.take() {
            // The children follow through PR_SET_PDEATHSIG.
            let _ = l.kill();
            let _ = l.wait();
        }
        if let Some((stop, handle)) = self.sockets.take() {
            stop.store(true, Ordering::SeqCst);
            let _ = handle.join();
        }
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn service_body(name: &str, before_loop: &str) -> String {
    format!(
        r#"echo "start {name} $$ ARGS=$* WD=${{WAYLAND_DISPLAY-unset}} DESK=$XDG_CURRENT_DESKTOP TYPE=$XDG_SESSION_TYPE DISPLAY=${{DISPLAY-unset}} LWD=${{LIMEN_WM_DISPLAY-unset}} MS=${{METATOR_SOCKET-unset}} VS=${{VICTI_SHELL-unset}} SC=${{VICTI_SCENES-unset}} WS=${{WAYLAND_SOCKET-unset}} CD=${{METATOR_CLIENT_DISPLAY-unset}} SP=${{VICTI_SESSION_PID-unset}} BIN=$0 PATH=$PATH" >> "$LOG"
{before_loop}
trap 'echo "stop {name}" >> "$LOG"; exit 0' TERM
while :; do sleep 0.05; done"#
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
            l.contains("DESK=victi ") && l.contains("TYPE=wayland"),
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
         XDG_SESSION_TYPE XDG_SESSION_DESKTOP DESKTOP_SESSION"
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
    assert!(lines[unset].ends_with("unset-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP XDG_SESSION_TYPE XDG_SESSION_DESKTOP DESKTOP_SESSION"));
    h.assert_nothing_left();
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
