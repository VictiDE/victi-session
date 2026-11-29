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

static COUNTER: AtomicU32 = AtomicU32::new(0);

struct Harness {
    dir: PathBuf,
    launcher: Option<Child>,
    sockets: Option<(Arc<AtomicBool>, JoinHandle<()>)>,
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
        }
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

    /// A fake that logs its start, logs when stopped by SIGTERM, and runs until then.
    fn service(&self, name: &str) {
        self.fake(name, &service_body(name, ""));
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

    /// Binds limen's two sockets 200 ms after the fake limen has logged its start.
    fn serve_sockets(&mut self) {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let log = self.log_path();
        let run = self.dir.join("run");
        let handle = thread::spawn(move || {
            let started = || {
                fs::read_to_string(&log)
                    .unwrap_or_default()
                    .contains("start limen")
            };
            while !started() {
                if flag.load(Ordering::SeqCst) {
                    return;
                }
                sleep(Duration::from_millis(10));
            }
            sleep(Duration::from_millis(200));
            let listeners: Vec<UnixListener> = [SOCK, WM_SOCK]
                .iter()
                .map(|n| {
                    let l = UnixListener::bind(run.join(n)).unwrap();
                    l.set_nonblocking(true).unwrap();
                    l
                })
                .collect();
            use std::io::Write;
            let mut f = fs::OpenOptions::new().append(true).open(&log).unwrap();
            writeln!(f, "SOCKETS-BOUND").unwrap();
            drop(f);
            while !flag.load(Ordering::SeqCst) {
                for l in &listeners {
                    let _ = l.accept(); // connections are only the launcher's readiness probe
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
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_victi-session"));
        cmd.env_clear()
            .env("PATH", self.dir.join("bin"))
            .env("XDG_RUNTIME_DIR", self.dir.join("run"))
            .args(["--backend", "headless", "--socket", SOCK])
            .args(["--config-dir", "/cfg", "--scenes", "/scenes"])
            .args(["--x-display", ":77"])
            .args(["--grace-ms", "500", "--restart-delay-ms", "100"])
            .args(extra)
            .stdin(Stdio::null())
            .stderr(fs::File::create(self.dir.join("stderr")).unwrap());
        if no_env_import {
            cmd.arg("--no-env-import");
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
        r#"echo "start {name} $$ ARGS=$* WD=$WAYLAND_DISPLAY DESK=$XDG_CURRENT_DESKTOP TYPE=$XDG_SESSION_TYPE DISPLAY=${{DISPLAY-unset}} LWD=${{LIMEN_WM_DISPLAY-unset}}" >> "$LOG"
{before_loop}
trap 'echo "stop {name}" >> "$LOG"; exit 0' TERM
while :; do sleep 0.05; done"#
    )
}

const ALL: [&str; 5] = [
    "limen",
    "metator",
    "xwayland-satellite",
    "victi-shell",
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
    let mut h = Harness::new();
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
    let rest = [
        "metator",
        "xwayland-satellite",
        "victi-shell",
        "victi-portal",
    ];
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

    let line = |p: &str| lines[index_of(&lines, p)].clone();
    let limen = line("start limen");
    assert!(
        limen.contains(&format!(
            "ARGS=--backend headless --socket {SOCK} --wm-socket {WM_SOCK}"
        )),
        "{limen}"
    );
    let metator = line("start metator");
    assert!(metator.contains("ARGS=--config-dir /cfg"), "{metator}");
    assert!(metator.contains(&format!("WD={WM_SOCK} ")), "{metator}");
    assert!(metator.contains(&format!("LWD={WM_SOCK}")), "{metator}");
    assert!(metator.contains("DISPLAY=unset"), "{metator}");
    let satellite = line("start xwayland-satellite");
    assert!(satellite.contains("ARGS=:77"), "{satellite}");
    let shell = line("start victi-shell");
    assert!(
        shell.contains("ARGS=--scenes /scenes --scaena scaena --config-dir /cfg"),
        "{shell}"
    );
    assert!(shell.contains(&format!("WD={SOCK} ")), "{shell}");
    assert!(shell.contains("DISPLAY=:77"), "{shell}");
    for l in [&metator, &shell, &line("start victi-portal")] {
        assert!(
            l.contains("DESK=VictiDE") && l.contains("TYPE=wayland"),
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
            "stop victi-shell",
            "stop xwayland-satellite",
            "stop metator",
            "stop limen"
        ]
    );
    h.assert_nothing_left();
}

#[test]
fn imports_the_environment_after_limen_is_ready_unless_told_not_to() {
    let mut h = Harness::new();
    h.services(&["limen", "metator"]);
    h.fake("systemctl", r#"echo "systemctl $*" >> "$LOG""#);
    h.fake(
        "dbus-update-activation-environment",
        r#"echo "dbus $*" >> "$LOG""#,
    );
    h.serve_sockets();
    h.start_with(&["--only", "limen,metator"], false);
    h.wait_for("metator", |h| !h.lines_with("start metator").is_empty());
    let lines = h.lines();
    let bound = index_of(&lines, "SOCKETS-BOUND");
    let systemctl = index_of(&lines, "systemctl");
    let dbus = index_of(&lines, "dbus");
    assert!(bound < systemctl && systemctl < index_of(&lines, "start metator"));
    assert!(
        lines[systemctl]
            .starts_with("systemctl --user import-environment WAYLAND_DISPLAY XDG_CURRENT_DESKTOP")
    );
    assert!(lines[dbus].starts_with("dbus WAYLAND_DISPLAY XDG_CURRENT_DESKTOP"));
    h.terminate();
}

#[test]
fn only_starts_a_subset_and_missing_optional_parts_are_skipped() {
    let mut h = Harness::new();
    // No xwayland-satellite and no victi-portal installed.
    h.services(&["limen", "metator", "victi-shell"]);
    h.serve_sockets();
    h.start(&[]);
    h.wait_for("the shell", |h| {
        !h.lines_with("start victi-shell").is_empty()
    });
    let stderr = h.stderr();
    assert!(
        stderr.contains("xwayland-satellite is not installed"),
        "{stderr}"
    );
    assert!(!stderr.contains("giving up"), "{stderr}");
    assert!(h.running());
    let status = h.terminate();
    assert!(status.success());
    h.assert_nothing_left();

    let mut h = Harness::new();
    h.services(&ALL);
    h.serve_sockets();
    h.start(&["--only", "limen,metator"]);
    h.wait_for("metator", |h| !h.lines_with("start metator").is_empty());
    sleep(Duration::from_millis(300));
    assert_eq!(h.lines_with("start ").len(), 2);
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
fn the_session_ends_and_everything_stops_when_limen_exits() {
    let mut h = Harness::new();
    h.services(&[
        "metator",
        "xwayland-satellite",
        "victi-shell",
        "victi-portal",
    ]);
    h.fake(
        "limen",
        &format!(
            "{}\nsleep 1.2\necho 'limen-gone' >> \"$LOG\"\nexit 0",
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
            "stop victi-shell",
            "stop xwayland-satellite",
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
