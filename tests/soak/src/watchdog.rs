//! When the session stops answering: what every process is doing.
//!
//! First what `/proc` says of each thread (state, wait channel, system
//! call), which needs no ptrace. Then stacks through gdb. The machine's Yama
//! setting (`ptrace_scope` 1) lets a process trace only its descendants, and
//! a gdb started by the soak would be a sibling of the session, not its
//! ancestor. So the soak forks: the child carries on as the finisher (stops
//! the session, writes the report), and the original process, the
//! session's ancestor, becomes gdb (`exec`), attaches to each process in
//! turn and exits. victi-lock is not dumpable; its stacks stay out of reach.

use std::{
    fmt::Write as _,
    fs,
    os::unix::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use crate::{ctx::Ctx, monitor};

/// Thread states and wait channels of every process, from /proc.
pub fn proc_threads(pids: &[(i32, String)]) -> String {
    let mut out = String::new();
    for (pid, role) in pids {
        let _ = writeln!(out, "== {pid} {role}");
        let Ok(tasks) = fs::read_dir(format!("/proc/{pid}/task")) else {
            let _ = writeln!(out, "   (gone)");
            continue;
        };
        let mut tids: Vec<i32> = tasks
            .flatten()
            .filter_map(|e| e.file_name().to_str().and_then(|s| s.parse().ok()))
            .collect();
        tids.sort();
        for tid in tids {
            let base = format!("/proc/{pid}/task/{tid}");
            let comm = fs::read_to_string(format!("{base}/comm")).unwrap_or_default();
            let stat = fs::read_to_string(format!("{base}/stat")).unwrap_or_default();
            let state = stat
                .rsplit_once(')')
                .and_then(|(_, r)| r.split_whitespace().next().map(String::from))
                .unwrap_or_default();
            let wchan = fs::read_to_string(format!("{base}/wchan")).unwrap_or_default();
            let syscall =
                fs::read_to_string(format!("{base}/syscall")).unwrap_or_else(|e| format!("({e})"));
            let _ = writeln!(
                out,
                "   {tid:>8} {:<16} {state} wchan={} syscall={}",
                comm.trim(),
                wchan.trim(),
                syscall.split_whitespace().next().unwrap_or("")
            );
        }
    }
    out
}

/// Writes `hang.txt` and `threads.txt`; then, if gdb is there, forks: the
/// returned value is true in the finisher (the child), and the parent never
/// returns (it becomes gdb, writing `stacks.txt`).
pub fn dump(ctx: &mut Ctx, reason: &str, use_gdb: bool) -> bool {
    let out = ctx.out.clone();
    let procs = monitor::discover(&ctx.runtime, &ctx.started(), &[]);
    let pids: Vec<(i32, String)> = procs.iter().map(|p| (p.pid, p.role.clone())).collect();
    let _ = fs::write(
        out.join("hang.txt"),
        format!(
            "{reason}\nstep {} at {:.0} s\nprocesses: {pids:?}\n\nsession.log (end):\n{}\n",
            ctx.step,
            ctx.secs(),
            ctx.last_lines(80)
        ),
    );
    let _ = fs::write(out.join("threads.txt"), proc_threads(&pids));
    ctx.note("hang", serde_json::json!({"reason": reason, "pids": pids}));
    if !use_gdb || crate::ctx::which("gdb").is_none() {
        return false;
    }
    let me = std::process::id() as i32;
    let child = unsafe { libc::fork() };
    if child < 0 {
        return false;
    }
    if child == 0 {
        // The finisher: wait for gdb (our former self) to be done.
        let deadline = Instant::now() + Duration::from_secs(240);
        while victi_scenarios::alive(me) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(200));
        }
        if victi_scenarios::alive(me) {
            unsafe { libc::kill(me, libc::SIGKILL) };
            let _ = fs::write(
                out.join("stacks-timeout.txt"),
                "gdb took over 240 s and was killed\n",
            );
        }
        return true;
    }
    exec_gdb(&out, &pids);
}

fn exec_gdb(out: &Path, pids: &[(i32, String)]) -> ! {
    let mut args: Vec<String> = vec![
        "-nx".into(),
        "-batch".into(),
        "-iex".into(),
        "set debuginfod enabled off".into(),
        "-iex".into(),
        "set pagination off".into(),
        "-iex".into(),
        "set print thread-events off".into(),
    ];
    for (pid, role) in pids {
        if role.starts_with("client:") {
            continue;
        }
        args.extend([
            "-ex".into(),
            format!("echo \\n===== {pid} {role}\\n"),
            "-ex".into(),
            format!("attach {pid}"),
            "-ex".into(),
            "info threads".into(),
            "-ex".into(),
            "thread apply all bt 30".into(),
            "-ex".into(),
            "detach".into(),
        ]);
    }
    let file = fs::File::create(out.join("stacks.txt"));
    let mut c = Command::new("gdb");
    c.args(&args).stdin(Stdio::null());
    if let Ok(f) = file {
        if let Ok(e) = f.try_clone() {
            c.stderr(e);
        }
        c.stdout(f);
    }
    let err = c.exec();
    let _ = fs::write(out.join("stacks.txt"), format!("exec gdb: {err}\n"));
    std::process::exit(3);
}
