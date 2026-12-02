//! What the session's processes use, read from `/proc` (and `nvidia-smi` on
//! the GPU): resident and proportional memory, threads, open files, CPU
//! time and context switches per process; zombies; the runtime directory.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::Path,
};

use serde_json::{Value, json};

/// A process of the session, with what it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Proc {
    pub pid: i32,
    pub role: String,
    /// Part of the session (counted for leaks), or a client of it.
    pub core: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Usage {
    pub rss_kb: u64,
    pub pss_kb: Option<u64>,
    pub anon_kb: Option<u64>,
    pub swap_kb: Option<u64>,
    pub threads: u64,
    pub fds: Option<u64>,
    pub cpu_ticks: u64,
    pub vctx: u64,
    pub nvctx: u64,
    pub state: char,
    pub gpu_mib: Option<u64>,
    /// Open files under /tmp outside the runtime directory, and deleted files.
    pub tmp_files: Option<u64>,
    pub deleted_files: Option<u64>,
    /// Open dmabufs, DRM syncobj files and memfds (frames a process holds).
    pub dmabuf: Option<u64>,
    pub syncobj: Option<u64>,
    pub memfd: Option<u64>,
}

pub fn ticks_per_second() -> f64 {
    let t = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    if t > 0 { t as f64 } else { 100.0 }
}

fn read(path: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(path).ok()
}

fn cmdline(pid: i32) -> Vec<String> {
    fs::read(format!("/proc/{pid}/cmdline"))
        .map(|b| {
            b.split(|c| *c == 0)
                .filter(|a| !a.is_empty())
                .map(|a| String::from_utf8_lossy(a).into_owned())
                .collect()
        })
        .unwrap_or_default()
}

pub fn comm(pid: i32) -> String {
    read(format!("/proc/{pid}/comm"))
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// The parent and the state of a process, from `stat`.
pub fn ppid_state(pid: i32) -> Option<(i32, char)> {
    let stat = read(format!("/proc/{pid}/stat"))?;
    let (_, rest) = stat.rsplit_once(')')?;
    let mut f = rest.split_whitespace();
    let state = f.next()?.chars().next()?;
    let ppid = f.next()?.parse().ok()?;
    Some((ppid, state))
}

/// What a process of the session is, by its program and arguments.
pub fn role_of(pid: i32, launcher_named: Option<&str>) -> (String, bool) {
    if let Some(name) = launcher_named {
        return (name.to_string(), true);
    }
    let args = cmdline(pid);
    let c = comm(pid);
    let prog = args
        .first()
        .map(|a| a.rsplit('/').next().unwrap_or(a).to_string())
        .unwrap_or_else(|| c.clone());
    if prog == "scaena" || c == "scaena" {
        let scene = args
            .windows(2)
            .find(|w| w[0] == "--answer-as")
            .map(|w| w[1].clone())
            .or_else(|| {
                args.windows(2)
                    .find(|w| w[0] == "--scene")
                    .map(|w| w[1].rsplit('/').next().unwrap_or(&w[1]).to_string())
            })
            .unwrap_or_else(|| "?".into());
        return (format!("scaena:{}", host_role(&scene)), true);
    }
    let core = matches!(
        prog.as_str(),
        "limen"
            | "metator"
            | "victi-shell"
            | "victi-lock"
            | "victi-portal"
            | "victi-session"
            | "xwayland-satellite"
            | "Xwayland"
            | "dbus-daemon"
            | "pipewire"
            | "xdg-desktop-portal"
    );
    if prog == "victi-shell" && args.get(1).is_some_and(|a| a == "msg") {
        return ("client:victi-shell-msg".into(), false);
    }
    if prog == "victi-lock" && !args.iter().any(|a| a == "--daemon" || a == "--lock-now") {
        return ("client:victi-lock".into(), false);
    }
    if core {
        (prog, true)
    } else {
        (format!("client:{prog}"), false)
    }
}

/// A scene host's role from the name it answers to: each start of one has
/// a name of its own, `ROLE.SUPERVISOR-PID.N` (victi-shell's
/// `group::host_name`), so `victi-host.4242.3` is `victi-host`.
pub fn host_role(name: &str) -> &str {
    let mut parts = name.rsplitn(3, '.');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(n), Some(p), Some(role))
            if !role.is_empty()
                && [n, p]
                    .iter()
                    .all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())) =>
        {
            role
        }
        _ => name,
    }
}

/// The session's processes: those the launcher started (by the pids it
/// logged), the launcher itself, and every process whose environment names
/// the runtime directory.
pub fn discover(runtime: &Path, started: &[(String, i32)], extra: &[(String, i32)]) -> Vec<Proc> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    // The latest start of each part.
    let mut latest: BTreeMap<&str, i32> = BTreeMap::new();
    for (what, pid) in started {
        latest.insert(what.as_str(), *pid);
    }
    let mut push = |pid: i32, role: String, core: bool, out: &mut Vec<Proc>| {
        if seen.insert(pid) {
            out.push(Proc { pid, role, core });
        }
    };
    for (what, pid) in &latest {
        if victi_scenarios::alive(*pid) {
            let role = if *what == "victi-lock --lock-now" {
                "victi-lock-takeover".to_string()
            } else {
                what.to_string()
            };
            push(*pid, role, true, &mut out);
        }
    }
    if let Some(limen) = latest.get("limen")
        && let Some((ppid, _)) = ppid_state(*limen)
        && ppid > 1
    {
        push(ppid, "victi-session".into(), true, &mut out);
    }
    for (role, pid) in extra {
        if victi_scenarios::alive(*pid) {
            push(*pid, role.clone(), true, &mut out);
        }
    }
    for (pid, _) in victi_scenarios::processes_with_runtime_dir(runtime) {
        let (role, core) = role_of(pid, None);
        push(pid, role, core, &mut out);
    }
    out
}

fn kb_field(text: &str, name: &str) -> Option<u64> {
    text.lines()
        .find(|l| l.starts_with(name))
        .and_then(|l| l[name.len()..].split_whitespace().next())
        .and_then(|v| v.parse().ok())
}

/// The cheap part: resident memory, threads, open files, CPU time.
pub fn usage(pid: i32, full: bool, runtime: &Path) -> Option<Usage> {
    let status = read(format!("/proc/{pid}/status"))?;
    let stat = read(format!("/proc/{pid}/stat"))?;
    let (_, rest) = stat.rsplit_once(')')?;
    let f: Vec<&str> = rest.split_whitespace().collect();
    let state = f.first()?.chars().next()?;
    let utime: u64 = f.get(11)?.parse().ok()?;
    let stime: u64 = f.get(12)?.parse().ok()?;
    // Context switches of every thread (the process's `status` has the
    // main thread's only): wake-ups of render and worker threads count.
    let (mut vctx, mut nvctx) = (0, 0);
    if let Ok(tasks) = fs::read_dir(format!("/proc/{pid}/task")) {
        for t in tasks.flatten() {
            if let Some(st) = read(t.path().join("status")) {
                vctx += kb_field(&st, "voluntary_ctxt_switches:").unwrap_or(0);
                nvctx += kb_field(&st, "nonvoluntary_ctxt_switches:").unwrap_or(0);
            }
        }
    }
    let mut u = Usage {
        rss_kb: kb_field(&status, "VmRSS:").unwrap_or(0),
        threads: kb_field(&status, "Threads:").unwrap_or(0),
        vctx,
        nvctx,
        cpu_ticks: utime + stime,
        state,
        ..Usage::default()
    };
    match fs::read_dir(format!("/proc/{pid}/fd")) {
        Ok(entries) => {
            let mut n = 0;
            let mut tmp = 0;
            let mut deleted = 0;
            let (mut dmabuf, mut syncobj, mut memfd) = (0, 0, 0);
            for e in entries.flatten() {
                n += 1;
                if full && let Ok(target) = fs::read_link(e.path()) {
                    let t = target.to_string_lossy();
                    if t.starts_with("/dmabuf:") {
                        dmabuf += 1;
                    } else if t.starts_with("anon_inode:syncobj") {
                        syncobj += 1;
                    } else if t.starts_with("/memfd:") || t.starts_with("memfd:") {
                        memfd += 1;
                    }
                    if t.ends_with("(deleted)") {
                        deleted += 1;
                    }
                    if t.starts_with("/tmp/") && !target.starts_with(runtime) {
                        tmp += 1;
                    }
                }
            }
            u.fds = Some(n);
            if full {
                u.tmp_files = Some(tmp);
                u.deleted_files = Some(deleted);
                u.dmabuf = Some(dmabuf);
                u.syncobj = Some(syncobj);
                u.memfd = Some(memfd);
            }
        }
        Err(_) => u.fds = None,
    }
    if full && let Some(smaps) = read(format!("/proc/{pid}/smaps_rollup")) {
        u.pss_kb = kb_field(&smaps, "Pss:");
        u.anon_kb = kb_field(&smaps, "Pss_Anon:");
        u.swap_kb = kb_field(&smaps, "Swap:");
        if let Some(rss) = kb_field(&smaps, "Rss:") {
            u.rss_kb = rss;
        }
    }
    Some(u)
}

/// GPU memory per pid from nvidia-smi's process table (graphics processes
/// are not in `--query-compute-apps`).
pub fn gpu_memory() -> HashMap<i32, u64> {
    let mut map = HashMap::new();
    let Ok(out) = std::process::Command::new("nvidia-smi")
        .stdin(std::process::Stdio::null())
        .output()
    else {
        return map;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut in_procs = false;
    for line in text.lines() {
        if line.contains("Processes:") {
            in_procs = true;
            continue;
        }
        if !in_procs {
            continue;
        }
        // |    0   N/A  N/A   1321   G   /usr/local/bin/niri   205MiB |
        let cols: Vec<&str> = line
            .trim_matches(|c| c == '|' || c == ' ')
            .split_whitespace()
            .collect();
        if cols.len() < 6 {
            continue;
        }
        let Ok(pid) = cols[3].parse::<i32>() else {
            continue;
        };
        if let Some(mib) = cols
            .last()
            .and_then(|m| m.strip_suffix("MiB"))
            .and_then(|m| m.parse::<u64>().ok())
        {
            *map.entry(pid).or_default() += mib;
        }
    }
    map
}

/// Zombies whose parent is one of `parents`.
pub fn zombies(parents: &HashSet<i32>) -> Vec<(i32, i32, String)> {
    let mut found = Vec::new();
    let Ok(entries) = fs::read_dir("/proc") else {
        return found;
    };
    for e in entries.flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|s| s.parse::<i32>().ok()) else {
            continue;
        };
        if let Some((ppid, 'Z')) = ppid_state(pid)
            && parents.contains(&ppid)
        {
            found.push((pid, ppid, comm(pid)));
        }
    }
    found
}

/// Files, sockets and bytes in a directory tree.
pub fn census(dir: &Path) -> (u64, u64, u64, Vec<String>) {
    let (mut files, mut sockets, mut bytes) = (0, 0, 0);
    let mut top = Vec::new();
    fn walk(d: &Path, depth: u32, f: &mut u64, s: &mut u64, b: &mut u64) {
        let Ok(entries) = fs::read_dir(d) else { return };
        for e in entries.flatten() {
            let Ok(meta) = e.path().symlink_metadata() else {
                continue;
            };
            use std::os::unix::fs::FileTypeExt;
            let ft = meta.file_type();
            if ft.is_dir() {
                if depth < 12 {
                    walk(&e.path(), depth + 1, f, s, b);
                }
            } else if ft.is_socket() {
                *s += 1;
            } else {
                *f += 1;
                *b += meta.len();
            }
        }
    }
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            top.push(e.file_name().to_string_lossy().into_owned());
        }
    }
    top.sort();
    walk(dir, 0, &mut files, &mut sockets, &mut bytes);
    (files, sockets, bytes, top)
}

/// Where a process's memory is, by kind of mapping (`smaps`): the heap,
/// anonymous mappings, the GPU's device files and dmabufs, memfds, files;
/// PSS and swap in kB per kind, for finding what grows.
pub fn smaps_kinds(pid: i32) -> Value {
    let Some(text) = read(format!("/proc/{pid}/smaps")) else {
        return Value::Null;
    };
    let mut kinds: BTreeMap<String, (u64, u64, u64)> = BTreeMap::new();
    let mut kind = String::new();
    for line in text.lines() {
        let first = line.split_whitespace().next().unwrap_or("");
        if first.contains('-') && first.chars().next().is_some_and(|c| c.is_ascii_hexdigit()) {
            let name = line.split_whitespace().nth(5).unwrap_or("");
            kind = if name.is_empty() {
                "anon".into()
            } else if name == "[heap]" {
                "heap".into()
            } else if name.starts_with("/dev/dri") || name.starts_with("/dev/nvidia") {
                "gpu-device".into()
            } else if name.starts_with("/dmabuf") {
                "dmabuf".into()
            } else if name.starts_with("/memfd:") {
                format!(
                    "memfd:{}",
                    name.trim_start_matches("/memfd:")
                        .split(' ')
                        .next()
                        .unwrap_or("")
                )
            } else if name.starts_with('[') {
                name.to_string()
            } else if name.ends_with(".so") || name.contains(".so.") {
                "libs".into()
            } else {
                "files".into()
            };
            kinds.entry(kind.clone()).or_default().2 += 1;
        } else if let Some(v) = line.strip_prefix("Pss:") {
            kinds.entry(kind.clone()).or_default().0 += v
                .split_whitespace()
                .next()
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);
        } else if let Some(v) = line.strip_prefix("Swap:") {
            kinds.entry(kind.clone()).or_default().1 += v
                .split_whitespace()
                .next()
                .and_then(|n| n.parse().ok())
                .unwrap_or(0);
        }
    }
    json!(
        kinds
            .into_iter()
            .filter(|(_, v)| v.0 + v.1 >= 512)
            .map(|(k, v)| (k, json!({"pss": v.0, "swap": v.1, "maps": v.2})))
            .collect::<serde_json::Map<String, Value>>()
    )
}

pub fn usage_json(p: &Proc, u: &Usage) -> Value {
    json!({
        "role": p.role, "pid": p.pid, "core": p.core,
        "rss": u.rss_kb, "pss": u.pss_kb, "anon": u.anon_kb, "swap": u.swap_kb,
        "threads": u.threads, "fds": u.fds, "cpu": u.cpu_ticks,
        "vctx": u.vctx, "nvctx": u.nvctx, "state": u.state.to_string(),
        "gpu": u.gpu_mib, "tmp_files": u.tmp_files, "deleted": u.deleted_files,
        "dmabuf": u.dmabuf, "syncobj": u.syncobj, "memfd": u.memfd,
    })
}

/// One thread of a process and what it has done so far: its name,
/// voluntary context switches (each one a sleep it woke from: a wake-up),
/// involuntary ones (preemptions: a loaded host's, not the thread's), and
/// the CPU time it ran (`schedstat`, nanoseconds).
#[derive(Debug, Clone)]
pub struct ThreadUse {
    pub tid: i32,
    pub comm: String,
    pub vctx: u64,
    pub nvctx: u64,
    pub cpu_ns: u64,
}

/// Every thread of `pid`, now.
pub fn threads(pid: i32) -> Vec<ThreadUse> {
    let Ok(tasks) = fs::read_dir(format!("/proc/{pid}/task")) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for t in tasks.flatten() {
        let Some(tid) = t.file_name().to_str().and_then(|s| s.parse().ok()) else {
            continue;
        };
        let Some(status) = read(t.path().join("status")) else {
            continue;
        };
        let cpu_ns = read(t.path().join("schedstat"))
            .and_then(|s| s.split_whitespace().next().and_then(|v| v.parse().ok()))
            .unwrap_or(0);
        out.push(ThreadUse {
            tid,
            comm: read(t.path().join("comm"))
                .unwrap_or_default()
                .trim()
                .to_string(),
            vctx: kb_field(&status, "voluntary_ctxt_switches:").unwrap_or(0),
            nvctx: kb_field(&status, "nonvoluntary_ctxt_switches:").unwrap_or(0),
            cpu_ns,
        });
    }
    out.sort_by_key(|t| t.tid);
    out
}

/// What one thread did between two looks: wake-ups and preemptions a
/// second, CPU milliseconds a second. Threads that started meanwhile count
/// from zero; threads that ended are left out.
#[derive(Debug, Clone)]
pub struct ThreadRate {
    pub role: String,
    pub pid: i32,
    pub tid: i32,
    pub comm: String,
    pub wakes: f64,
    pub preempted: f64,
    pub cpu_ms: f64,
}

pub fn thread_rates(
    before: &[(String, i32, Vec<ThreadUse>)],
    after: &[(String, i32, Vec<ThreadUse>)],
    seconds: f64,
) -> Vec<ThreadRate> {
    let mut out = Vec::new();
    for (role, pid, now) in after {
        let was = before
            .iter()
            .find(|(_, p, _)| p == pid)
            .map_or(&[][..], |(_, _, t)| t.as_slice());
        for t in now {
            let (v0, n0, c0) = was
                .iter()
                .find(|w| w.tid == t.tid)
                .map_or((0, 0, 0), |w| (w.vctx, w.nvctx, w.cpu_ns));
            out.push(ThreadRate {
                role: role.clone(),
                pid: *pid,
                tid: t.tid,
                comm: t.comm.clone(),
                wakes: t.vctx.saturating_sub(v0) as f64 / seconds,
                preempted: t.nvctx.saturating_sub(n0) as f64 / seconds,
                cpu_ms: t.cpu_ns.saturating_sub(c0) as f64 / 1e6 / seconds,
            });
        }
    }
    out.sort_by(|a, b| b.wakes.total_cmp(&a.wakes));
    out
}

pub fn thread_rate_json(t: &ThreadRate) -> Value {
    json!({
        "role": t.role, "pid": t.pid, "tid": t.tid, "comm": t.comm,
        "wakes": (t.wakes * 10.0).round() / 10.0,
        "preempted": (t.preempted * 10.0).round() / 10.0,
        "cpu_ms": (t.cpu_ms * 1000.0).round() / 1000.0,
    })
}

pub fn loadavg() -> f64 {
    read("/proc/loadavg")
        .and_then(|s| s.split_whitespace().next().and_then(|v| v.parse().ok()))
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_hosts_role_is_its_name_without_the_start() {
        assert_eq!(super::host_role("victi-host.4242.3"), "victi-host");
        assert_eq!(
            super::host_role("victi-host-private.17.1"),
            "victi-host-private"
        );
        assert_eq!(super::host_role("victi-host"), "victi-host");
        assert_eq!(
            super::host_role("victi-bar-HEADLESS-1"),
            "victi-bar-HEADLESS-1"
        );
        assert_eq!(super::host_role("a.b.1"), "a.b.1");
    }
}
