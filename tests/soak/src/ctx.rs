//! The running session as the soak drives it: started through the scenario
//! harness, talked to through limen's debug socket (a connection of the
//! soak's own, with a time limit), `metator msg`, `victi-shell msg`,
//! `scaena --say` and the private bus; the clients the soak started.

use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::{net::UnixStream, process::CommandExt},
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    process::{Child, Command},
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use victi_scenarios::{Binaries, DEBUG_SOCKET, Options, Session};

use crate::{
    env::{self, Env, Ran},
    logscan::LogScan,
};

/// How a step went wrong.
#[derive(Debug, Clone)]
pub enum Fail {
    /// Something stopped answering: the run ends with a dump.
    Hang(String),
    /// A part crashed or exited that should not (limen).
    Crash(String),
    /// Something that should have happened did not, or a check failed.
    Violation(String),
    /// The step could not be done here (a missing program, a guard).
    Skip(String),
}

pub type R<T> = Result<T, Fail>;

pub fn violation<T>(msg: impl Into<String>) -> R<T> {
    Err(Fail::Violation(msg.into()))
}

pub fn skip<T>(msg: impl Into<String>) -> R<T> {
    Err(Fail::Skip(msg.into()))
}

/// What the machine has, looked up once.
#[derive(Debug, Clone, Default)]
pub struct Caps {
    pub portal: bool,
    pub frontend: bool,
    pub notify_send: bool,
    pub busctl: bool,
    pub foot: bool,
    pub zenity: bool,
    pub designer: bool,
    pub glxgears: bool,
    pub vkcube: bool,
    pub xterm: bool,
    pub wl_clipboard: bool,
    pub gst: bool,
    pub sni: Option<PathBuf>,
    pub icons: Vec<PathBuf>,
    pub victi_config: Option<PathBuf>,
}

pub fn which(program: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|path| {
        std::env::split_paths(&path)
            .map(|d| d.join(program))
            .find(|p| p.is_file())
    })
}

/// A program the soak started as a client of the session.
#[derive(Debug)]
pub struct Client {
    pub id: u64,
    pub kind: String,
    pub app_id: Option<String>,
    pub child: Child,
    pub started: Instant,
    /// Killed at the first step after this.
    pub expires: Option<Instant>,
    pub log: PathBuf,
    /// Draws continuously (idle measurements wait for these to go).
    pub busy: bool,
}

impl Client {
    pub fn pid(&self) -> i32 {
        self.child.id() as i32
    }
}

pub struct Ctx {
    pub s: Option<Session>,
    pub bin: Binaries,
    pub env: Env,
    pub out: PathBuf,
    pub runtime: PathBuf,
    pub config_dir: PathBuf,
    dbg: Option<BufReader<UnixStream>>,
    pub clients: Vec<Client>,
    pub step: u64,
    pub t0: Instant,
    pub log: LogScan,
    events: fs::File,
    pub caps: Caps,
    pub next_id: u64,
    pub gpu: bool,
    pub outputs_added: u64,
    /// The launcher's line offset when the lock was asked for (for waits).
    pub violations: u64,
    pub latencies: Vec<(String, f64)>,
    /// What the current step did, in words.
    pub detail: Vec<String>,
    pub lock_password_typos: u64,
    pub notes_written: u64,
    /// In a loop of one class (bursts at full size).
    pub looping: bool,
    /// `--stall-dump SECONDS`.
    pub stall_limit: Option<f64>,
    /// Parts the soak killed on purpose, by the launcher's name for them;
    /// any other restart is the part's own doing.
    pub kills: std::collections::BTreeMap<String, usize>,
    pub unexpected_seen: std::collections::BTreeMap<String, usize>,
    /// Clicks on the bar made by `bar-mixed`.
    pub clicks_on_bar: usize,
    /// `[lock] monitors_off_after` the session started with (kept in every
    /// shell.toml the walk writes).
    pub monitors_off: u64,
    /// Stubs drawn in one plain colour (`rrggbb`), by app id.
    pub plain_colours: std::collections::HashMap<String, String>,
}

const DEBUG_LIMIT: Duration = Duration::from_secs(30);

impl Ctx {
    /// Starts the session (the harness: private runtime directory, private
    /// bus and PipeWire, every part, X11) and connects.
    pub fn start(name: &str, out: &Path, outputs: &str, gpu: bool, monitors_off: u64) -> R<Ctx> {
        // The traces that catch a click on the bar that does nothing:
        // the shell's at debug (scaena's word on each press, the
        // popups' facts, the requests), limen's popup grabs at debug.
        // Either can be set otherwise by the caller.
        if std::env::var_os("VICTI_SHELL_LOG").is_none() {
            unsafe { std::env::set_var("VICTI_SHELL_LOG", "debug") };
        }
        if std::env::var_os("VICTI_SCENARIO_LOG").is_none() {
            unsafe { std::env::set_var("VICTI_SCENARIO_LOG", "info,limen::protocol::popup=debug") };
        }
        // The same word on each press from metator's own scenes (frames,
        // menus): an earlier soak had it from the shell's host only, so its
        // missed close buttons had no trace on metator's side.
        if std::env::var_os("PLEAMAR_DEBUG_ZONES").is_none() {
            unsafe { std::env::set_var("PLEAMAR_DEBUG_ZONES", "1") };
        }
        if gpu {
            unsafe { std::env::set_var("VICTI_SCENARIO_GPU", "hardware") };
        } else {
            unsafe { std::env::remove_var("VICTI_SCENARIO_GPU") };
        }
        // The dock keeps two of the soak's programs (desktop entries written
        // below); the lock daemon powers the monitors off after
        // `monitors_off` seconds without input (the walk's idle periods
        // reach it).
        let shell_toml = format!(
            "version = 1\n[dock]\npinned = [\"soakdock-a\", \"soakdock-b\"]\n[lock]\nmonitors_off_after = {monitors_off}\n"
        );
        // Desktop entries of the soak's dock programs (stubs with their app
        // ids), in a data directory of the run's that every part reads
        // (before the system's), so the shell knows them from its start.
        let data = out.join("xdg-data");
        let apps = data.join("applications");
        let _ = fs::create_dir_all(&apps);
        let stub = std::env::var("VICTI_STUB_CLIENT").unwrap_or_default();
        for (i, app) in crate::actions::DOCK_APPS.iter().enumerate() {
            let _ = fs::write(
                apps.join(format!("{app}.desktop")),
                format!(
                    "[Desktop Entry]\nType=Application\nName={app}\nExec={stub} --window {app}={}\n",
                    ["3f6f9f", "9f6f3f", "6f9f3f", "8f3f8f"][i % 4]
                ),
            );
        }
        let data_dirs = format!("{}:/usr/local/share:/usr/share", data.display());
        let started = catch_unwind(AssertUnwindSafe(|| {
            Session::start_with(
                name,
                out,
                Options {
                    only: None,
                    metator_toml: None,
                    outputs: Some(outputs),
                    lock_idle_after: Some(36000),
                    xwayland: true,
                    bus: true,
                    // The portal asks nobody (a screen cast shares an output,
                    // or a window when asked for windows only) and grants
                    // the frontend's Access question before a screenshot.
                    files: &[
                        (
                            "portal.toml",
                            "source = \"output,window\"\naccess = \"grant\"\nunattended = true\n",
                        ),
                        ("shell.toml", &shell_toml),
                    ],
                    args: &[],
                    // LIMEN_TEST_HOOKS: gamma ramps on headless outputs (and
                    // the switch requests).
                    env: &[("XDG_DATA_DIRS", &data_dirs), ("LIMEN_TEST_HOOKS", "1")],
                    path_first: &[],
                    own_home: false,
                },
            )
        }));
        let s = match started {
            Ok(s) => s,
            Err(e) => {
                return Err(Fail::Crash(format!(
                    "the session did not start: {}",
                    panic_text(&e)
                )));
            }
        };
        let runtime = s.runtime_dir().to_path_buf();
        let scratch = out.join("scratch");
        let _ = fs::create_dir_all(&scratch);
        let _ = fs::create_dir_all(out.join("clients"));
        let _ = fs::create_dir_all(out.join("violations"));
        let env = Env {
            runtime: runtime.clone(),
            bus: s.bus_address(),
            gpu,
            x_display: None,
            scratch,
        };
        let events = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(out.join("events.jsonl"))
            .map_err(|e| Fail::Crash(format!("events.jsonl: {e}")))?;
        let mut ctx = Ctx {
            bin: s.bin.clone(),
            config_dir: runtime.join("config"),
            s: Some(s),
            env,
            out: out.to_path_buf(),
            runtime,
            dbg: None,
            clients: Vec::new(),
            step: 0,
            t0: Instant::now(),
            log: LogScan::new(&out.join("session.log")),
            events,
            caps: Caps::default(),
            next_id: 0,
            gpu,
            outputs_added: 0,
            violations: 0,
            latencies: Vec::new(),
            detail: Vec::new(),
            lock_password_typos: 0,
            notes_written: 0,
            looping: false,
            stall_limit: None,
            kills: Default::default(),
            unexpected_seen: Default::default(),
            clicks_on_bar: 0,
            monitors_off,
            plain_colours: Default::default(),
        };
        ctx.connect()?;
        // Every part up: the launcher's lines.
        let deadline = Instant::now() + Duration::from_secs(90);
        loop {
            ctx.log.scan(0);
            let have = |w: &str| ctx.log.start_count(w) > 0;
            if have("limen")
                && have("metator")
                && have("victi-shell")
                && have("victi-lock")
                && (ctx.bin.portal.is_none() || have("victi-portal"))
            {
                break;
            }
            if Instant::now() > deadline {
                return Err(Fail::Crash("not every part started within 90 s".into()));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let log = ctx.log.since(0);
        ctx.env.x_display = log
            .lines()
            .find_map(|l| l.split("limen serves X clients on DISPLAY=").nth(1))
            .map(|d| d.trim().to_string());
        ctx.caps = ctx.probe_caps();
        if ctx.caps.portal {
            let s = ctx.s.as_mut().unwrap();
            match catch_unwind(AssertUnwindSafe(|| s.start_portal_frontend())) {
                Ok(Ok(())) => ctx.caps.frontend = true,
                Ok(Err(why)) => ctx.note("cap", json!({"frontend": why})),
                Err(e) => ctx.note("cap", json!({"frontend": panic_text(&e)})),
            }
        }
        // The bar, before anything else.
        ctx.wait("the bar", Duration::from_secs(60), |st| {
            victi_scenarios::layer_named(st, "victi-bar").is_some()
        })?;
        Ok(ctx)
    }

    fn probe_caps(&self) -> Caps {
        let shell_root = self.bin.scenes.clone();
        let sni = shell_root.join("tests/e2e/sni_item.py");
        let python_ok = Command::new("python3")
            .args(["-c", "import dbus, gi"])
            .output()
            .is_ok_and(|o| o.status.success());
        let mut icons = Vec::new();
        for dir in [
            "/usr/share/icons/hicolor/48x48/apps",
            "/usr/share/icons/hicolor/64x64/apps",
        ] {
            if let Ok(entries) = fs::read_dir(dir) {
                let mut found: Vec<PathBuf> = entries
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.extension().is_some_and(|x| x == "png"))
                    .collect();
                found.sort();
                icons.extend(found.into_iter().take(12));
            }
        }
        let config = std::env::var_os("VICTI_CONFIG")
            .map(PathBuf::from)
            .filter(|p| p.exists());
        Caps {
            portal: self.bin.portal.is_some() && self.env.bus.is_some(),
            frontend: false,
            notify_send: which("notify-send").is_some() && self.env.bus.is_some(),
            busctl: which("busctl").is_some() && self.env.bus.is_some(),
            foot: which("foot").is_some(),
            zenity: which("zenity").is_some(),
            designer: which("designer6").is_some(),
            glxgears: which("glxgears").is_some() && self.env.x_display.is_some(),
            vkcube: which("vkcube").is_some(),
            xterm: which("xterm").is_some() && self.env.x_display.is_some(),
            wl_clipboard: which("wl-copy").is_some() && which("wl-paste").is_some(),
            gst: which("gst-launch-1.0").is_some() && self.env.bus.is_some(),
            sni: (sni.exists() && python_ok && self.env.bus.is_some()).then_some(sni),
            icons,
            victi_config: config,
        }
    }

    pub fn caps_json(&self) -> Value {
        let c = &self.caps;
        json!({
            "portal": c.portal, "xdg-desktop-portal": c.frontend, "notify-send": c.notify_send,
            "busctl": c.busctl, "foot": c.foot, "zenity": c.zenity, "designer6": c.designer,
            "glxgears": c.glxgears, "vkcube": c.vkcube, "xterm": c.xterm,
            "wl-clipboard": c.wl_clipboard, "gstreamer": c.gst, "tray item": c.sni.is_some(),
            "icons": c.icons.len(), "victi-config": c.victi_config.is_some(),
            "x_display": self.env.x_display, "gpu": self.gpu,
        })
    }

    fn connect(&mut self) -> R<()> {
        let path = self.runtime.join(DEBUG_SOCKET);
        let stream = UnixStream::connect(&path)
            .map_err(|e| Fail::Crash(format!("limen's debug socket: {e}")))?;
        stream.set_read_timeout(Some(DEBUG_LIMIT)).ok();
        stream.set_write_timeout(Some(DEBUG_LIMIT)).ok();
        self.dbg = Some(BufReader::new(stream));
        Ok(())
    }

    pub fn secs(&self) -> f64 {
        self.t0.elapsed().as_secs_f64()
    }

    /// Whether limen still runs (the launcher's latest limen).
    pub fn limen_alive(&self) -> bool {
        self.log
            .last_start("limen")
            .is_some_and(|(pid, _)| victi_scenarios::alive(pid))
    }

    /// One request to limen's debug socket. An error reply is `Violation`;
    /// no reply in 30 s is `Hang`; a closed socket is `Crash`.
    pub fn debug(&mut self, request: &str) -> R<Value> {
        let Some(stream) = self.dbg.as_mut() else {
            return Err(Fail::Crash("no debug connection".into()));
        };
        let sent = writeln!(stream.get_mut(), "{request}");
        let mut line = String::new();
        let read = stream.read_line(&mut line);
        match (sent, read) {
            (Ok(()), Ok(n)) if n > 0 => {}
            (_, Err(e))
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                return Err(Fail::Hang(format!(
                    "limen's debug socket did not answer {request:?} within 30 s"
                )));
            }
            _ => {
                self.dbg = None;
                return Err(Fail::Crash(format!(
                    "limen's debug socket closed on {request:?} (limen alive: {})",
                    self.limen_alive()
                )));
            }
        }
        let reply: Value = serde_json::from_str(&line)
            .map_err(|e| Fail::Violation(format!("debug reply is not JSON: {e}: {line}")))?;
        if reply["ok"] != true {
            return violation(format!("debug {request:?}: {}", reply["error"]));
        }
        Ok(reply)
    }

    pub fn state(&mut self) -> R<Value> {
        self.debug("state")
    }

    /// Polls limen's state until `ready`; returns it and the time it took.
    pub fn wait(
        &mut self,
        what: &str,
        limit: Duration,
        ready: impl Fn(&Value) -> bool,
    ) -> R<(Value, f64)> {
        let start = Instant::now();
        let mut in_update_since: Option<Instant> = None;
        loop {
            let st = self.state()?;
            if ready(&st) {
                return Ok((st, start.elapsed().as_secs_f64() * 1000.0));
            }
            // With --stall-dump: the window manager inside one update for too
            // long is a hang, dumped while it is still stuck (limen gives up
            // on it after 10 s and it is gone).
            if let Some(limit) = self.stall_limit {
                if st["wm"]["in_update"] == true {
                    let since = *in_update_since.get_or_insert_with(Instant::now);
                    if since.elapsed().as_secs_f64() > limit {
                        return Err(Fail::Hang(format!(
                            "the window manager has been inside one update for {limit:.0} s (waiting for {what}; limen held {})",
                            st["wm"]["held"]
                        )));
                    }
                } else {
                    in_update_since = None;
                }
            }
            if start.elapsed() > limit {
                let path = self
                    .out
                    .join("violations")
                    .join(format!("step-{}-limen.json", self.step));
                let _ = fs::write(&path, serde_json::to_string_pretty(&st).unwrap_or_default());
                return violation(format!(
                    "{what}: not within {:.0} s (state in {})",
                    limit.as_secs_f64(),
                    path.file_name().unwrap().to_string_lossy()
                ));
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    /// Waits until limen says `settled`, at most `limit`; false if it did not.
    pub fn settle(&mut self, limit: Duration) -> R<bool> {
        match self.wait("settled", limit, |st| st["settled"] == true) {
            Ok(_) => Ok(true),
            Err(Fail::Violation(_)) => Ok(false),
            Err(e) => Err(e),
        }
    }

    pub fn press(&mut self, code: u32) -> R<()> {
        self.debug(&format!("key {code} press")).map(|_| ())
    }

    pub fn release(&mut self, code: u32) -> R<()> {
        self.debug(&format!("key {code} release")).map(|_| ())
    }

    pub fn key(&mut self, code: u32) -> R<()> {
        self.press(code)?;
        self.release(code)
    }

    pub fn chord(&mut self, mods: &[u32], code: u32) -> R<()> {
        for m in mods {
            self.press(*m)?;
        }
        self.key(code)?;
        for m in mods.iter().rev() {
            self.release(*m)?;
        }
        Ok(())
    }

    pub fn pointer(&mut self, x: f64, y: f64) -> R<()> {
        self.debug(&format!("pointer {x:.1} {y:.1}")).map(|_| ())
    }

    pub fn button(&mut self, code: u32, press: bool) -> R<()> {
        self.debug(&format!(
            "button {code} {}",
            if press { "press" } else { "release" }
        ))
        .map(|_| ())
    }

    pub fn click(&mut self, x: f64, y: f64, code: u32) -> R<()> {
        self.pointer(x, y)?;
        std::thread::sleep(Duration::from_millis(60));
        self.button(code, true)?;
        std::thread::sleep(Duration::from_millis(30));
        self.button(code, false)
    }

    pub fn type_text(&mut self, text: &str) -> R<()> {
        for c in text.chars() {
            let code = crate::keys::char_code(c);
            match code {
                Some((code, shift)) => {
                    if shift {
                        self.press(crate::keys::LEFTSHIFT)?;
                    }
                    self.key(code)?;
                    if shift {
                        self.release(crate::keys::LEFTSHIFT)?;
                    }
                }
                None => continue,
            }
        }
        Ok(())
    }

    /// Runs a program with the session's environment, at most `limit`.
    pub fn run(&self, program: impl AsRef<Path>, args: &[&str], limit: Duration) -> Ran {
        let mut c = self.env.command(program);
        c.args(args);
        env::run(&self.env, c, limit)
    }

    /// `metator msg ...`: the reply, or `Violation` for an error reply,
    /// `Hang` when metator does not answer in 20 s (after a retry, since a
    /// restarting metator has no socket for a moment).
    pub fn metator(&mut self, args: &[&str]) -> R<Value> {
        let metator = self.bin.metator.clone();
        let mut full = vec!["msg"];
        full.extend_from_slice(args);
        // A metator that went away is started again by the launcher (with
        // back-off); its socket comes a moment after. Wait for it, 40 s.
        let deadline = std::time::Instant::now() + Duration::from_secs(40);
        let mut waited = false;
        loop {
            let ran = self.run(&metator, &full, Duration::from_secs(10));
            if ran.ok {
                if waited {
                    self.note("metator-socket-back", json!({"after": args}));
                }
                return serde_json::from_str(ran.stdout.trim()).map_err(|e| {
                    Fail::Violation(format!("metator's reply is not JSON: {e}: {}", ran.text()))
                });
            }
            let last = if ran.timed_out {
                format!("metator msg {args:?} did not answer in 10 s")
            } else if ran.stderr.contains("connect") || ran.stderr.contains("No such file") {
                format!("metator msg {args:?}: {}", ran.text())
            } else {
                return violation(format!("metator msg {args:?}: {}", ran.text()));
            };
            self.log.scan(self.step);
            if self
                .log
                .launcher_events
                .iter()
                .rev()
                .take(3)
                .any(|(_, _, l)| l.contains("metator") && l.contains("given up"))
            {
                return Err(Fail::Crash(format!("{last}; the launcher gave metator up")));
            }
            if std::time::Instant::now() > deadline {
                return Err(Fail::Hang(format!("{last} (for 40 s)")));
            }
            waited = true;
            std::thread::sleep(Duration::from_millis(250));
        }
    }

    pub fn metator_state(&mut self) -> R<Value> {
        Ok(self.metator(&["state"])?["state"].clone())
    }

    pub fn shell_msg(&mut self, words: &[&str]) -> R<String> {
        let shell = self.bin.shell.clone();
        let mut full = vec!["msg"];
        full.extend_from_slice(words);
        let ran = self.run(&shell, &full, Duration::from_secs(15));
        if ran.ok {
            Ok(ran.stdout)
        } else if ran.timed_out {
            Err(Fail::Hang(format!(
                "victi-shell msg {words:?} did not answer in 15 s"
            )))
        } else {
            violation(format!("victi-shell msg {words:?}: {}", ran.text()))
        }
    }

    /// `scaena --say SCENE LINE...`: what it printed, or None.
    pub fn say(&self, scene: &str, lines: &[&str]) -> Option<String> {
        let scaena = self.bin.scaena.clone();
        let mut args = vec!["--say", scene];
        args.extend_from_slice(lines);
        let ran = self.run(&scaena, &args, Duration::from_secs(10));
        ran.ok.then_some(ran.stdout)
    }

    /// `scaena --say SCENE 'get VAR'`, trimmed ("" when it did not answer).
    pub fn get(&self, scene: &str, var: &str) -> String {
        self.say(scene, &[&format!("get {var}")])
            .unwrap_or_default()
            .trim()
            .to_string()
    }

    /// `scaena --say SCENE 'describe json'`: the scene's surfaces (parts),
    /// each with its `name` and `nodes`.
    pub fn describe(&self, scene: &str) -> Vec<Value> {
        self.say(scene, &["describe json"])
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
    }

    pub fn busctl(&self, args: &[&str]) -> Ran {
        let address = format!("--address={}", self.env.bus.clone().unwrap_or_default());
        let mut full = vec![address.as_str()];
        full.extend_from_slice(args);
        self.run("busctl", &full, Duration::from_secs(20))
    }

    /// Starts a client; its output goes to `clients/KIND-ID.log`.
    pub fn spawn(
        &mut self,
        kind: &str,
        mut command: Command,
        app_id: Option<String>,
        lifetime: Option<Duration>,
        busy: bool,
    ) -> R<usize> {
        self.next_id += 1;
        let id = self.next_id;
        let log = self.out.join("clients").join(format!("{kind}-{id}.log"));
        let file = fs::File::create(&log).map_err(|e| Fail::Skip(format!("log: {e}")))?;
        let err = file
            .try_clone()
            .map_err(|e| Fail::Skip(format!("log: {e}")))?;
        command.stdout(file).stderr(err).process_group(0);
        let child = command
            .spawn()
            .map_err(|e| Fail::Skip(format!("starting {kind}: {e}")))?;
        self.clients.push(Client {
            id,
            kind: kind.to_string(),
            app_id,
            child,
            started: Instant::now(),
            expires: lifetime.map(|l| Instant::now() + l),
            log,
            busy,
        });
        Ok(self.clients.len() - 1)
    }

    /// Ends a client with its process group (SIGTERM, SIGKILL after 3 s).
    pub fn end_client(&mut self, index: usize, signal: i32) {
        let mut c = self.clients.remove(index);
        let pid = c.pid();
        env::kill_group(pid, signal);
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if let Ok(Some(_)) = c.child.try_wait() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        if !matches!(c.child.try_wait(), Ok(Some(_))) {
            env::kill_group(pid, libc::SIGKILL);
            let _ = c.child.wait();
        }
        // The rest of the group (a shell's children).
        env::kill_group(pid, libc::SIGKILL);
        self.finished(c);
    }

    /// Clients that exited by themselves, and those past their time.
    pub fn reap(&mut self) {
        let now = Instant::now();
        let mut i = 0;
        while i < self.clients.len() {
            let exited = matches!(self.clients[i].child.try_wait(), Ok(Some(_)));
            if exited {
                let c = self.clients.remove(i);
                env::kill_group(c.pid(), libc::SIGKILL);
                self.finished(c);
                continue;
            }
            if self.clients[i].expires.is_some_and(|e| e < now) {
                self.end_client(i, libc::SIGTERM);
                continue;
            }
            i += 1;
        }
    }

    /// A client's log, scanned for errors, kept only if it has some.
    fn finished(&mut self, c: Client) {
        let text = fs::read_to_string(&c.log).unwrap_or_default();
        let mut bad = Vec::new();
        for line in text.lines() {
            let l = line.to_lowercase();
            if l.contains("protocol error")
                || l.contains("panicked")
                || l.contains("error:")
                || l.contains("wl_display#1")
                || l.contains("segmentation")
                || l.contains("assert")
            {
                bad.push(line.chars().take(300).collect::<String>());
            }
        }
        if bad.is_empty() {
            let _ = fs::remove_file(&c.log);
        } else {
            let kinds: Vec<String> = bad
                .iter()
                .map(|l| crate::logscan::fold(l))
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .take(5)
                .collect();
            self.note(
                "client-errors",
                json!({"kind": c.kind, "app_id": c.app_id, "log": c.log.file_name().map(|f| f.to_string_lossy().into_owned()), "lines": kinds}),
            );
        }
    }

    pub fn client_of(&self, app_id: &str) -> Option<usize> {
        self.clients
            .iter()
            .position(|c| c.app_id.as_deref() == Some(app_id))
    }

    pub fn note(&mut self, what: &str, data: Value) {
        let line = json!({"t": self.secs(), "step": self.step, "event": what, "data": data});
        let _ = writeln!(self.events, "{line}");
        self.notes_written += 1;
    }

    /// A part killed on purpose (its restart is expected).
    pub fn killed(&mut self, what: &str) {
        *self.kills.entry(what.to_string()).or_default() += 1;
    }

    /// Restarts nobody asked for: (part, the launcher's last line about it).
    pub fn unexpected_restarts(&mut self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for part in ["metator", "victi-shell", "victi-portal"] {
            let starts = self.log.start_count(part);
            let expected = 1 + self.kills.get(part).copied().unwrap_or(0);
            let extra = starts.saturating_sub(expected);
            let seen = self.unexpected_seen.get(part).copied().unwrap_or(0);
            if extra > seen {
                self.unexpected_seen.insert(part.to_string(), extra);
                let line = self
                    .log
                    .launcher_events
                    .iter()
                    .rev()
                    .find(|(_, _, l)| {
                        l.starts_with(&format!("{part} exited"))
                            || l.starts_with(&format!("{part} "))
                    })
                    .map(|(_, _, l)| l.clone())
                    .unwrap_or_default();
                out.push((part.to_string(), line));
            }
        }
        out
    }

    pub fn latency(&mut self, name: &str, ms: f64) {
        self.latencies.push((name.to_string(), ms));
    }

    pub fn did(&mut self, what: impl Into<String>) {
        self.detail.push(what.into());
    }

    /// Writes a settings file atomically into the session's configuration directory.
    pub fn write_config(&self, name: &str, text: &str) -> std::io::Result<()> {
        let tmp = self.config_dir.join(format!(".{name}.soak-tmp"));
        fs::write(&tmp, text)?;
        fs::rename(&tmp, self.config_dir.join(name))
    }

    /// The pids the launcher logged, latest per part.
    pub fn started(&self) -> Vec<(String, i32)> {
        self.log
            .starts
            .iter()
            .map(|(w, p, ..)| (w.clone(), *p))
            .collect()
    }

    /// The pid of the latest start of `what`, if it runs.
    pub fn part_pid(&self, what: &str) -> Option<i32> {
        self.log
            .last_start(what)
            .map(|(p, _)| p)
            .filter(|p| victi_scenarios::alive(*p))
    }

    /// Ends every client, then the session (SIGTERM to the launcher; the
    /// harness checks that nothing is left). Returns what went wrong.
    pub fn stop(&mut self) -> Vec<String> {
        let mut problems = Vec::new();
        while !self.clients.is_empty() {
            self.end_client(0, libc::SIGTERM);
        }
        self.dbg = None;
        if let Some(s) = self.s.take() {
            let rt = self.runtime.clone();
            let (files, sockets, bytes, top) = crate::monitor::census(&rt);
            self.note(
                "runtime-at-stop",
                json!({"files": files, "sockets": sockets, "bytes": bytes, "entries": top}),
            );
            if let Err(e) = catch_unwind(AssertUnwindSafe(move || s.stop())) {
                problems.push(panic_text(&e));
            }
            if rt.exists() {
                let (_, _, _, top) = crate::monitor::census(&rt);
                problems.push(format!(
                    "the runtime directory {} is still there after the stop: {top:?}",
                    rt.display()
                ));
            }
        }
        problems
    }

    /// In the watchdog's finisher, which is not the clients' parent: their
    /// process groups killed, nothing waited for.
    pub fn abandon_clients(&mut self) {
        for c in self.clients.drain(..) {
            env::kill_group(c.child.id() as i32, libc::SIGKILL);
        }
    }

    /// For the watchdog: forgets the session without stopping it (the
    /// finisher kills it by pid).
    pub fn forget_session(&mut self) -> Option<Session> {
        self.dbg = None;
        self.s.take()
    }

    pub fn last_lines(&self, n: usize) -> String {
        victi_scenarios::tail(&self.out.join("session.log"), n)
    }
}

pub fn panic_text(e: &Box<dyn std::any::Any + Send>) -> String {
    let s = if let Some(s) = e.downcast_ref::<String>() {
        s.clone()
    } else if let Some(s) = e.downcast_ref::<&str>() {
        s.to_string()
    } else {
        "a panic".into()
    };
    s.chars().take(4000).collect()
}
