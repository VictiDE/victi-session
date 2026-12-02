//! The walk: steps chosen from the seed, each logged with what it did and
//! what the session's parts used afterwards; samples of everything every
//! few seconds; the consistency of limen and metator checked as it goes;
//! the watchdog when something stops answering.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    io::Write,
    path::PathBuf,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::{
    actions::{self, CLASSES, Class},
    check,
    ctx::{Ctx, Fail},
    monitor::{self, Proc},
    rng::Rng,
};

#[derive(Debug, Clone)]
pub struct Config {
    pub seed: u64,
    pub minutes: f64,
    pub max_steps: Option<u64>,
    pub gpu: bool,
    pub out: PathBuf,
    /// One class only, this many times (an isolation loop).
    pub only: Option<(String, u64)>,
    pub outputs: String,
    pub gdb: bool,
    /// Seconds between full samples.
    pub sample_every: f64,
    pub warmup_minutes: f64,
    pub stall_dump: Option<f64>,
}

struct Writer {
    steps: fs::File,
    samples: fs::File,
}

fn open(path: PathBuf) -> fs::File {
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The weights of the mixed walk, adjusted to keep the desktop between a
/// couple of windows and a crowd.
fn weights(stubs: usize) -> Vec<u32> {
    CLASSES
        .iter()
        .map(|c| match c.name {
            "window-open" if stubs >= 16 => 20,
            "window-open" if stubs < 3 => c.weight * 3,
            "window-close" if stubs >= 16 => 250,
            "window-close" if stubs < 2 => 10,
            _ => c.weight,
        })
        .collect()
}

static STOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

extern "C" fn on_signal(_: libc::c_int) {
    STOP.store(true, std::sync::atomic::Ordering::SeqCst);
}

pub fn run(cfg: Config) -> i32 {
    unsafe {
        libc::signal(libc::SIGTERM, on_signal as *const () as libc::sighandler_t);
        libc::signal(libc::SIGINT, on_signal as *const () as libc::sighandler_t);
        libc::signal(libc::SIGHUP, on_signal as *const () as libc::sighandler_t);
    }
    let _ = fs::create_dir_all(&cfg.out);
    let name = format!("soak-{}", cfg.seed);
    let config_json = json!({
        "seed": cfg.seed, "minutes": cfg.minutes, "max_steps": cfg.max_steps, "gpu": cfg.gpu,
        "only": cfg.only, "outputs": cfg.outputs, "started": now_text(),
        "host": fs::read_to_string("/etc/hostname").unwrap_or_default().trim(),
        "binaries": binaries_json(),
    });
    let _ = fs::write(
        cfg.out.join("config.json"),
        serde_json::to_string_pretty(&config_json).unwrap(),
    );
    eprintln!(
        "victi-soak: seed {} for {} min ({}), output in {}",
        cfg.seed,
        cfg.minutes,
        if cfg.gpu { "GPU" } else { "lavapipe" },
        cfg.out.display()
    );
    // The walk powers the monitors off in its longer idle periods; a loop
    // keeps the default unless it is about that (`power` sets its own).
    let monitors_off = std::env::var("VICTI_SOAK_MONITORS_OFF")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(if cfg.only.is_some() { 600 } else { 40 });
    let mut ctx = match Ctx::start(&name, &cfg.out, &cfg.outputs, cfg.gpu, monitors_off) {
        Ok(c) => c,
        Err(e) => {
            let _ = fs::write(cfg.out.join("start-failure.txt"), format!("{e:?}\n"));
            eprintln!("victi-soak: the session did not start: {e:?}");
            return 2;
        }
    };
    ctx.looping = cfg.only.is_some();
    ctx.stall_limit = cfg.stall_dump;
    ctx.note("caps", ctx.caps_json());
    let mut w = Writer {
        steps: open(cfg.out.join("steps.jsonl")),
        samples: open(cfg.out.join("samples.jsonl")),
    };
    let mut rng = Rng::new(cfg.seed);
    let deadline = ctx.t0 + Duration::from_secs_f64(cfg.minutes * 60.0);
    let mut sampler = Sampler::default();
    sampler.full(&mut ctx, &mut w);
    let mut ending: Option<String>;
    let mut soft_in_a_row = 0;
    let only_class: Option<&Class> = cfg.only.as_ref().and_then(|(c, _)| actions::class(c));
    if cfg.only.is_some() && only_class.is_none() {
        eprintln!("victi-soak: no class {:?}", cfg.only);
        return 2;
    }
    let max_steps = cfg.only.as_ref().map(|(_, n)| *n).or(cfg.max_steps);
    // Full samples every so many steps in a loop (some 200 over the loop).
    let loop_every = max_steps.map_or(25, |n| (n / 200).max(1));
    loop {
        if STOP.load(std::sync::atomic::Ordering::SeqCst) {
            ending = Some(format!("stopped by a signal after step {}", ctx.step));
            break;
        }
        if Instant::now() > deadline {
            ending = Some(format!("time is up ({} min)", cfg.minutes));
            break;
        }
        if max_steps.is_some_and(|n| ctx.step >= n) {
            ending = Some(format!("{} steps done", ctx.step));
            break;
        }
        // The class and the step's own seed come from the walk's generator
        // before anything about the session is looked at.
        let stubs = ctx.clients.iter().filter(|c| c.kind == "stub").count();
        let pick = rng.next_u64();
        let step_seed = rng.next_u64();
        let class = match only_class {
            Some(c) => c,
            None => {
                let mut r = Rng::new(pick);
                &CLASSES[r.weighted(&weights(stubs))]
            }
        };
        ctx.step += 1;
        ctx.detail.clear();
        ctx.latencies.clear();
        ctx.reap();
        let t = ctx.secs();
        let started = Instant::now();
        let mut result = actions::ensure_normal(&mut ctx);
        if result.is_ok() {
            result = (class.run)(&mut ctx, &mut Rng::new(step_seed));
        }
        let dur = started.elapsed().as_secs_f64() * 1000.0;
        let new_kinds = ctx.log.scan(ctx.step);
        for (part, line) in ctx.unexpected_restarts() {
            ctx.violations += 1;
            let message = format!("{part} exited by itself and was started again ({line})");
            eprintln!("[{:>6.0} s] step {:>5} {message}", ctx.secs(), ctx.step);
            ctx.note("violation", json!({"class": "restart", "after": class.name, "message": message, "did": ctx.detail}));
        }
        let (outcome, message) = match &result {
            Ok(()) => ("ok", String::new()),
            Err(Fail::Skip(m)) => ("skip", m.clone()),
            Err(Fail::Violation(m)) => ("violation", m.clone()),
            Err(Fail::Hang(m)) => ("hang", m.clone()),
            Err(Fail::Crash(m)) => ("crash", m.clone()),
        };
        let quick = sampler.quick(&ctx);
        let line = json!({
            "step": ctx.step, "t": t, "class": class.name, "seed": step_seed, "ms": dur,
            "outcome": outcome, "message": message, "did": ctx.detail,
            "lat": ctx.latencies.iter().map(|(n, ms)| json!([n, ms])).collect::<Vec<_>>(),
            "new_log_kinds": new_kinds, "q": quick,
        });
        let _ = writeln!(w.steps, "{line}");
        if ctx.step % 50 == 0 || outcome != "ok" && outcome != "skip" {
            eprintln!(
                "[{:>6.0} s] step {:>5} {:<14} {outcome} {}",
                t,
                ctx.step,
                class.name,
                message.chars().take(160).collect::<String>()
            );
        }
        match result {
            Err(Fail::Violation(m)) => {
                ctx.violations += 1;
                ctx.note(
                    "violation",
                    json!({"class": class.name, "message": m, "did": ctx.detail}),
                );
                soft_in_a_row += 1;
                if let Err(e) = actions::recover(&mut ctx) {
                    ending = Some(format!("recovery after step {} failed: {e:?}", ctx.step));
                    result_end(&mut ctx, &cfg, &e, &mut ending);
                    break;
                }
                if soft_in_a_row >= 8 {
                    ending = Some(format!("8 failed steps in a row up to step {}", ctx.step));
                    let reason = ending.clone().unwrap();
                    if crate::watchdog::dump(&mut ctx, &reason, cfg.gdb) {
                        return finish_after_watchdog(ctx, &cfg, &reason);
                    }
                    break;
                }
            }
            Err(e @ (Fail::Hang(_) | Fail::Crash(_))) => {
                let reason = format!("{e:?}");
                ending = Some(reason.clone());
                ctx.note("ending", json!({"why": reason, "class": class.name}));
                if crate::watchdog::dump(&mut ctx, &reason, cfg.gdb) {
                    return finish_after_watchdog(ctx, &cfg, &reason);
                }
                break;
            }
            _ => soft_in_a_row = 0,
        }
        // Consistency, every few steps, when it can be compared.
        if ctx.step % 3 == 0 || only_class.is_some() {
            match consistency(&mut ctx) {
                Ok(()) => {}
                Err(Fail::Violation(m)) => {
                    ctx.violations += 1;
                    ctx.note(
                        "violation",
                        json!({"class": "consistency", "after": class.name, "message": m}),
                    );
                    eprintln!(
                        "[{:>6.0} s] step {:>5} consistency: {}",
                        ctx.secs(),
                        ctx.step,
                        m.chars().take(200).collect::<String>()
                    );
                }
                Err(e @ (Fail::Hang(_) | Fail::Crash(_))) => {
                    let reason = format!("{e:?}");
                    ending = Some(reason.clone());
                    if crate::watchdog::dump(&mut ctx, &reason, cfg.gdb) {
                        return finish_after_watchdog(ctx, &cfg, &reason);
                    }
                    break;
                }
                Err(Fail::Skip(_)) => {}
            }
        }
        let due = ctx.secs() - sampler.last_full >= cfg.sample_every
            || (only_class.is_some() && ctx.step % loop_every == 0)
            || (only_class.is_none() && ctx.step % 25 == 0);
        if due {
            sampler.full(&mut ctx, &mut w);
        }
        if !ctx.limen_alive() {
            ending = Some(format!("limen is gone after step {}", ctx.step));
            let reason = ending.clone().unwrap();
            crate::watchdog::dump(&mut ctx, &reason, false);
            break;
        }
    }
    if only_class.is_some() {
        // A loop ends with its clients gone, so the last sample shows what
        // the parts kept of them.
        while !ctx.clients.is_empty() {
            ctx.end_client(0, libc::SIGTERM);
        }
        std::thread::sleep(Duration::from_secs(5));
    }
    sampler.full(&mut ctx, &mut w);
    write_fd_kinds(&ctx);
    let ending = ending.unwrap_or_default();
    eprintln!("victi-soak: ending: {ending}");
    // `VICTI_SOAK_HOLD=SECONDS`: the session left as the walk left it, for
    // a look from outside (stacks, traces) before it is stopped.
    if let Some(hold) = std::env::var("VICTI_SOAK_HOLD")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
    {
        eprintln!(
            "victi-soak: holding the session for {hold} s (runtime {})",
            ctx.runtime.display()
        );
        let _ = fs::write(
            ctx.out.join("holding"),
            format!("{}\n", ctx.runtime.display()),
        );
        std::thread::sleep(Duration::from_secs(hold));
    }
    let problems = ctx.stop();
    finish(&mut ctx, &cfg, &ending, &problems)
}

fn result_end(ctx: &mut Ctx, cfg: &Config, e: &Fail, ending: &mut Option<String>) {
    if matches!(e, Fail::Hang(_) | Fail::Crash(_)) {
        let reason = ending.clone().unwrap_or_default();
        crate::watchdog::dump(ctx, &reason, false);
        let _ = cfg;
    }
}

fn finish_after_watchdog(mut ctx: Ctx, cfg: &Config, reason: &str) -> i32 {
    ctx.abandon_clients();
    let problems = match ctx.forget_session() {
        Some(s) => {
            // Not the session's parent any more: the harness's drop kills by pid.
            drop(s);
            vec!["stopped by the watchdog's finisher (killed, not a clean stop)".to_string()]
        }
        None => Vec::new(),
    };
    finish(&mut ctx, cfg, reason, &problems)
}

fn finish(ctx: &mut Ctx, cfg: &Config, ending: &str, problems: &[String]) -> i32 {
    let _ = fs::write(
        ctx.out.join("logkinds.json"),
        serde_json::to_string_pretty(&ctx.log.to_json()).unwrap_or_default(),
    );
    let _ = fs::write(
        ctx.out.join("end.json"),
        serde_json::to_string_pretty(&json!({
            "ending": ending, "steps": ctx.step, "seconds": ctx.secs(), "violations": ctx.violations,
            "stop_problems": problems, "finished": now_text(),
        }))
        .unwrap_or_default(),
    );
    let _ = fs::remove_dir_all(ctx.out.join("scratch"));
    match crate::report::write(&ctx.out, cfg.warmup_minutes) {
        Ok(path) => eprintln!("victi-soak: report in {}", path.display()),
        Err(e) => eprintln!("victi-soak: no report: {e}"),
    }
    if ctx.violations > 0 || !problems.is_empty() {
        1
    } else {
        0
    }
}

/// limen against metator; retried a few times so a moment in between two
/// updates is not taken for a disagreement.
fn consistency(ctx: &mut Ctx) -> Result<(), Fail> {
    let mut last = Vec::new();
    for attempt in 0..4 {
        let limen = ctx.state()?;
        // limen's own oracle: a popup grab that holds the keyboard has a
        // live popup. Never false, whatever else is going on.
        if limen["keyboard"]["grab_consistent"] == false {
            let _ = fs::write(
                ctx.out
                    .join("violations")
                    .join(format!("step-{}-grab-limen.json", ctx.step)),
                serde_json::to_string_pretty(&limen).unwrap_or_default(),
            );
            return Err(Fail::Violation(format!(
                "limen: keyboard.grab_consistent is false (grabbed {}, popup {})",
                limen["keyboard"]["grabbed"], limen["keyboard"]["popup"]
            )));
        }
        if !check::comparable(&limen) {
            if attempt == 3 {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(400));
            continue;
        }
        let met = ctx.metator_state()?;
        let limen2 = ctx.state()?;
        // Something changed in between: look again.
        if limen2["frames"] != limen["frames"] && attempt < 3 {
            std::thread::sleep(Duration::from_millis(300));
            continue;
        }
        let mut bad = check::consistency(&limen2, &met);
        // The soak's own windows: a stub that runs has its window.
        for c in &ctx.clients {
            if c.kind == "stub"
                && c.started.elapsed() > Duration::from_secs(20)
                && let Some(app) = &c.app_id
                && victi_scenarios::window(&limen2, app).is_none()
            {
                bad.push(format!(
                    "stub {app} has run {:.0} s but limen has no window of it",
                    c.started.elapsed().as_secs_f64()
                ));
            }
        }
        if bad.is_empty() {
            return Ok(());
        }
        last = bad;
        if attempt == 3 {
            let dir = ctx.out.join("violations");
            let _ = fs::write(
                dir.join(format!("step-{}-consistency-limen.json", ctx.step)),
                serde_json::to_string_pretty(&limen2).unwrap_or_default(),
            );
            let _ = fs::write(
                dir.join(format!("step-{}-consistency-metator.json", ctx.step)),
                serde_json::to_string_pretty(&met).unwrap_or_default(),
            );
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    Err(Fail::Violation(last.join("; ")))
}

#[derive(Default)]
struct Sampler {
    /// Scenes whose `stale` counter was already reported (by name, the count).
    stale_seen: HashMap<String, u64>,
    fulls: u64,
    last_full: f64,
    procs: Vec<Proc>,
    gpu_last: f64,
    gpu: HashMap<i32, u64>,
}

impl Sampler {
    /// After every step: resident memory and open files of the core parts.
    fn quick(&mut self, ctx: &Ctx) -> Value {
        let mut m = BTreeMap::new();
        for p in self.procs.iter().filter(|p| p.core) {
            if let Some(u) = monitor::usage(p.pid, false, &ctx.runtime) {
                m.insert(
                    format!("{}#{}", p.role, p.pid),
                    json!([u.rss_kb, u.fds, u.threads]),
                );
            }
        }
        json!(m)
    }

    /// scaena's frame counters of every scene the shell shows (`scaena
    /// --say NAME frames`): `stale` must stay 0. Returns the scenes whose
    /// `stale` grew since they were last reported.
    fn scene_frames(&mut self, ctx: &Ctx, st: Option<&Value>) -> (Value, Vec<String>) {
        let mut names: Vec<String> = vec![
            "victi-launcher".into(),
            "victi-notifications".into(),
            "victi-osd".into(),
        ];
        if let Some(st) = st {
            for l in st["layers"].as_array().map_or(&[][..], Vec::as_slice) {
                if let Some(ns) = l["namespace"].as_str()
                    && ns.starts_with("victi-")
                    && !names.iter().any(|n| n == ns)
                {
                    names.push(ns.to_string());
                }
            }
        }
        let mut out = serde_json::Map::new();
        let mut grew = Vec::new();
        for n in names {
            let Some(line) = ctx.say(&n, &["frames"]) else {
                continue;
            };
            let words: Vec<&str> = line.split_whitespace().collect();
            let mut m = serde_json::Map::new();
            for pair in words.chunks(2) {
                if let [k, v] = pair {
                    m.insert(
                        k.to_string(),
                        v.parse::<u64>().map_or_else(|_| json!(v), |n| json!(n)),
                    );
                }
            }
            let stale = m.get("stale").and_then(Value::as_u64).unwrap_or(0);
            let seen = self.stale_seen.get(&n).copied().unwrap_or(0);
            if stale > seen {
                self.stale_seen.insert(n.clone(), stale);
                grew.push(format!("{n}: stale {stale} ({})", line.trim()));
            }
            out.insert(n, Value::Object(m));
        }
        (Value::Object(out), grew)
    }

    /// `scaena --say NAME memory` of every scene host (its name from
    /// `--answer-as` in its command line): malloc's counts, the stages
    /// alive, each device's objects and bytes, as numbers.
    fn host_memory(&self, ctx: &Ctx) -> Value {
        let mut out = Vec::new();
        for p in self.procs.iter().filter(|p| p.role.starts_with("scaena:")) {
            let cmd = fs::read(format!("/proc/{}/cmdline", p.pid)).unwrap_or_default();
            let args: Vec<String> = cmd
                .split(|b| *b == 0)
                .map(|a| String::from_utf8_lossy(a).into_owned())
                .collect();
            let Some(name) = args
                .windows(2)
                .find(|w| w[0] == "--answer-as")
                .map(|w| w[1].clone())
            else {
                continue;
            };
            let Some(text) = ctx.say(&name, &["memory"]) else {
                out.push(json!({"role": p.role, "pid": p.pid, "name": name, "answered": false}));
                continue;
            };
            let mut m = serde_json::Map::new();
            let mut devices = Vec::new();
            for line in text.lines() {
                let words: Vec<&str> = line.split_whitespace().collect();
                let Some((&kind, rest)) = words.split_first() else {
                    continue;
                };
                let mut d = serde_json::Map::new();
                if rest.len() == 1 {
                    m.insert(kind.to_string(), json!(rest[0].parse::<u64>().ok()));
                    continue;
                }
                for pair in rest.chunks(2) {
                    if let [k, v] = pair {
                        d.insert(k.to_string(), json!(v.parse::<u64>().ok()));
                    }
                }
                if kind == "device" {
                    devices.push(Value::Object(d));
                } else if !d.is_empty() {
                    m.insert(kind.to_string(), Value::Object(d));
                }
            }
            m.insert("devices".into(), json!(devices));
            m.insert("role".into(), json!(p.role));
            m.insert("pid".into(), json!(p.pid));
            m.insert("name".into(), json!(name));
            out.push(Value::Object(m));
        }
        json!(out)
    }

    fn full(&mut self, ctx: &mut Ctx, w: &mut Writer) {
        let t = ctx.secs();
        self.last_full = t;
        self.fulls += 1;
        self.procs = monitor::discover(&ctx.runtime, &ctx.started(), &[]);
        if ctx.gpu && t - self.gpu_last > 30.0 {
            self.gpu = monitor::gpu_memory();
            self.gpu_last = t;
        }
        let mut procs = Vec::new();
        let mut pids = HashSet::new();
        // For a cleanup by pid if the soak itself dies: every process with
        // the runtime directory it can be checked against.
        let _ = fs::write(
            ctx.out.join("pids.txt"),
            format!(
                "{}\n{}",
                ctx.runtime.display(),
                self.procs
                    .iter()
                    .map(|p| format!("{} {}", p.pid, p.role))
                    .collect::<Vec<_>>()
                    .join("\n")
            ),
        );
        for p in &self.procs {
            pids.insert(p.pid);
            if let Some(mut u) = monitor::usage(p.pid, true, &ctx.runtime) {
                u.gpu_mib = self.gpu.get(&p.pid).copied();
                procs.push(monitor::usage_json(p, &u));
            }
        }
        // The harness's own children (dbus-daemon, pipewire) are parents too.
        pids.insert(std::process::id() as i32);
        let zombies = monitor::zombies(&pids);
        let (files, sockets, bytes, top) = monitor::census(&ctx.runtime);
        let out_bytes = dir_bytes(&ctx.out);
        let st = ctx.state().ok();
        let limen = st.as_ref().map(|st| {
            let arr = |v: &Value| v.as_array().map_or(0, Vec::len);
            json!({
                "windows": arr(&st["windows"]),
                "mapped_windows": st["windows"].as_array().map_or(0, |a| a.iter().filter(|w| w["mapped"] == true).count()),
                "layers": arr(&st["layers"]),
                "mapped_layers": st["layers"].as_array().map_or(0, |a| a.iter().filter(|l| l["mapped"] == true).count()),
                "shells": arr(&st["shells"]), "views": arr(&st["views"]),
                "outputs": arr(&st["outputs"]), "frames": st["frames"], "capture": st["capture"],
                "takeovers": st["lock"]["takeovers"], "locked": st["lock"]["locked"],
                "settled": st["settled"], "bells": st["bells"], "motion": st["motion"],
                "keyboard": {"grabbed": st["keyboard"]["grabbed"], "popup": st["keyboard"]["popup"],
                             "grab_consistent": st["keyboard"]["grab_consistent"]},
            })
        });
        // Wayland objects per client (limen's `clients`), by the part that
        // is the client: summed over a process's connections, with the
        // interfaces of the most.
        let roles: HashMap<i32, &str> = self
            .procs
            .iter()
            .map(|p| (p.pid, p.role.as_str()))
            .collect();
        let mut objects: BTreeMap<String, Value> = BTreeMap::new();
        if let Some(st) = &st {
            for c in st["clients"].as_array().map_or(&[][..], Vec::as_slice) {
                let pid = c["pid"].as_i64().unwrap_or(0) as i32;
                // The window manager's and the lock's connections are made
                // by the launcher (a socket pair), so their peer is the
                // launcher's pid: limen's role names them.
                let role = match c["role"].as_str() {
                    Some("wm") => "metator".to_string(),
                    Some("lock") => "victi-lock".to_string(),
                    other => roles.get(&pid).map_or_else(
                        || format!("client:{}", other.unwrap_or("?")),
                        |r| r.to_string(),
                    ),
                };
                let key = format!("{role}#{pid}");
                let n = c["objects"].as_u64().unwrap_or(0);
                let e = objects.entry(key).or_insert_with(
                    || json!({"role": role, "pid": pid, "objects": 0, "connections": 0, "top": []}),
                );
                let total = e["objects"].as_u64().unwrap_or(0) + n;
                let conns = e["connections"].as_u64().unwrap_or(0) + 1;
                e["objects"] = json!(total);
                e["connections"] = json!(conns);
                let top: Vec<Value> = c["interfaces"]
                    .as_array()
                    .map(|a| a.iter().take(4).cloned().collect())
                    .unwrap_or_default();
                if e["top"].as_array().is_none_or(|t| t.is_empty())
                    || n > e["top_n"].as_u64().unwrap_or(0)
                {
                    e["top"] = json!(top);
                    e["top_n"] = json!(n);
                }
            }
        }
        let objects: Vec<Value> = objects.into_values().collect();
        let starts: BTreeMap<String, usize> = [
            "limen",
            "metator",
            "victi-shell",
            "victi-lock",
            "victi-lock --lock-now",
            "victi-portal",
        ]
        .iter()
        .map(|n| (n.to_string(), ctx.log.start_count(n)))
        .collect();
        // scaena's counters every third full sample (a `--say` per scene).
        let frames = if self.fulls % 3 == 1 {
            let (f, grew) = self.scene_frames(ctx, st.as_ref());
            for g in grew {
                ctx.violations += 1;
                eprintln!(
                    "[{:>6.0} s] step {:>5} scaena stale frames: {g}",
                    ctx.secs(),
                    ctx.step
                );
                ctx.note(
                    "violation",
                    json!({"class": "scene-frames", "message": format!("scaena: a scene went to rest with a stale frame: {g}")}),
                );
            }
            f
        } else {
            Value::Null
        };
        // The scene hosts' own word on their memory (`scaena --say HOST
        // memory`: malloc's counts, live stages, each device's objects and
        // bytes), with the frame counters.
        let host_memory = if self.fulls % 3 == 1 {
            self.host_memory(ctx)
        } else {
            Value::Null
        };
        let line = json!({
            "t": t, "step": ctx.step, "procs": procs, "limen": limen, "objects": objects,
            "limen_memory": st.as_ref().map(|s| s["memory"].clone()),
            "limen_gpu": st.as_ref().map(|s| s["gpu"]["objects"].clone()),
            "host_memory": host_memory,
            "limen_smaps": self.procs.iter().find(|p| p.role == "limen").map(|p| monitor::smaps_kinds(p.pid)),
            "metator_smaps": self.procs.iter().find(|p| p.role == "metator").map(|p| monitor::smaps_kinds(p.pid)),
            "scene_frames": frames, "power": st.as_ref().map(|s| s["power"].clone()),
            "gamma": st.as_ref().map(|s| s["gamma"].clone()),
            "zombies": zombies.iter().map(|(p, pp, c)| json!([p, pp, c])).collect::<Vec<_>>(),
            "runtime": {"files": files, "sockets": sockets, "bytes": bytes, "entries": top.len()},
            "out_bytes": out_bytes, "log_bytes": ctx.log.bytes, "clients": ctx.clients.len(),
            "starts": starts, "load": monitor::loadavg(),
        });
        let _ = writeln!(w.samples, "{line}");
    }
}

/// What the parts have open at the end, by kind (`memfd:NAME`, `/dmabuf:`,
/// sockets, devices), for telling a leak of fds apart: `fds-at-end.txt`.
fn write_fd_kinds(ctx: &Ctx) {
    let mut text = String::new();
    for p in monitor::discover(&ctx.runtime, &ctx.started(), &[]) {
        if !p.core {
            continue;
        }
        let Ok(entries) = fs::read_dir(format!("/proc/{}/fd", p.pid)) else {
            continue;
        };
        let mut kinds: BTreeMap<String, u64> = BTreeMap::new();
        for e in entries.flatten() {
            let target = fs::read_link(e.path())
                .map(|t| t.to_string_lossy().into_owned())
                .unwrap_or_default();
            let kind: String = target
                .chars()
                .map(|c| if c.is_ascii_digit() { 'N' } else { c })
                .collect();
            let kind = if kind.starts_with(&ctx.runtime.display().to_string()) {
                "<runtime dir>".to_string()
            } else {
                kind
            };
            *kinds.entry(kind).or_default() += 1;
        }
        let mut v: Vec<(String, u64)> = kinds.into_iter().collect();
        v.sort_by_key(|a| std::cmp::Reverse(a.1));
        text.push_str(&format!("== {} {}\n", p.role, p.pid));
        for (k, n) in v {
            text.push_str(&format!("{n:>6} {k}\n"));
        }
    }
    let _ = fs::write(ctx.out.join("fds-at-end.txt"), text);
}

fn dir_bytes(dir: &std::path::Path) -> u64 {
    let mut total = 0;
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            if let Ok(m) = e.metadata() {
                total += if m.is_dir() {
                    dir_bytes(&e.path())
                } else {
                    m.len()
                };
            }
        }
    }
    total
}

fn now_text() -> String {
    let out = std::process::Command::new("date").arg("-Is").output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// The binaries and the revision each came from, if it is a git checkout.
fn binaries_json() -> Value {
    let mut m = serde_json::Map::new();
    for var in [
        "VICTI_SESSION",
        "VICTI_LIMEN",
        "VICTI_METATOR",
        "VICTI_SHELL",
        "VICTI_SCAENA",
        "VICTI_LOCK",
        "VICTI_PORTAL",
        "VICTI_STUB_CLIENT",
        "VICTI_SCENES",
    ] {
        if let Ok(path) = std::env::var(var) {
            let meta = fs::metadata(&path).ok();
            m.insert(var.to_string(), json!({
                "path": path,
                "modified": meta.and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()),
            }));
        }
    }
    Value::Object(m)
}
