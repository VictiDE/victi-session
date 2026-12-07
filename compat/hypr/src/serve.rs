//! `victi-hypr serve`: Hyprland's two sockets for one compat shell's session,
//! `$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/.socket.sock`
//! (requests, as `hyprctl` and scaena's Hyprland services send them) and
//! `.socket2.sock` (events), fed from metator's state and its event stream.

use crate::translate::{self, Desktop};
use crate::{events, metator, sockpath, system};
use serde_json::Value;
use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The instance's folder: `$XDG_RUNTIME_DIR/hypr/SIGNATURE`.
pub fn instance_dir() -> Result<PathBuf, String> {
    let sig = std::env::var("HYPRLAND_INSTANCE_SIGNATURE")
        .ok()
        .filter(|s| !s.is_empty())
        .ok_or("HYPRLAND_INSTANCE_SIGNATURE is not set (scaena compat-env sets it)")?;
    if sig.contains(['/', '\0']) || sig.starts_with('.') {
        return Err(format!("«{sig}» is not a signature"));
    }
    let run = std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|r| !r.is_empty())
        .ok_or("XDG_RUNTIME_DIR is not set")?;
    Ok(PathBuf::from(run).join("hypr").join(sig))
}

/// A folder of this user's alone (0700), not a link.
fn private_dir(dir: &Path) -> Result<(), String> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    let m = std::fs::symlink_metadata(dir).map_err(|e| e.to_string())?;
    // SAFETY: geteuid cannot fail.
    if m.file_type().is_symlink() || !m.is_dir() || m.uid() != unsafe { libc::geteuid() } {
        return Err(format!("{} is not a folder of this user's", dir.display()));
    }
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())
}

/// Binds a socket nobody answers at (a stale one is replaced), 0600.
fn bind(path: &Path) -> Result<UnixListener, String> {
    use std::os::unix::fs::PermissionsExt;
    if sockpath::connect(path).is_ok() {
        return Err(format!(
            "{} answers already: a Hyprland or another victi-hypr serves this instance",
            path.display()
        ));
    }
    let _ = std::fs::remove_file(path);
    let l = sockpath::bind(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    Ok(l)
}

/// Whether the peer is this user (the folder is ours alone already).
fn same_user(s: &UnixStream) -> bool {
    use std::os::fd::AsRawFd;
    let mut cred = libc::ucred {
        pid: 0,
        uid: u32::MAX,
        gid: 0,
    };
    let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: a getsockopt into a struct of ours of the size given.
    let r = unsafe {
        libc::getsockopt(
            s.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&mut cred as *mut libc::ucred).cast(),
            &mut len,
        )
    };
    // SAFETY: geteuid cannot fail.
    r == 0 && cred.uid == unsafe { libc::geteuid() }
}

#[derive(Default)]
struct Shared {
    state: Option<Value>,
    listeners: Vec<UnixStream>,
    /// The `gaps_out` the shell asked for (`translate::Gaps`).
    gaps: translate::Gaps,
}

fn broadcast(shared: &Mutex<Shared>, lines: &[String]) {
    if lines.is_empty() {
        return;
    }
    let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
    let mut s = shared.lock().unwrap_or_else(|p| p.into_inner());
    // A listener that does not read for a second, or has gone, is dropped.
    s.listeners
        .retain_mut(|l| l.write_all(text.as_bytes()).is_ok());
}

/// Answers a request from the state kept (a fresh one if none yet).
struct Kept<'a> {
    shared: &'a Mutex<Shared>,
    reloaded: bool,
}

impl Desktop for Kept<'_> {
    fn state(&mut self) -> Result<Value, String> {
        if let Some(s) = self
            .shared
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .state
            .clone()
        {
            return Ok(s);
        }
        metator::state()
    }
    fn action(&mut self, words: &[String]) -> Result<(), String> {
        system::action(words)
    }
    fn shell(&mut self, words: &[String]) -> Result<(), String> {
        system::shell(words)
    }
    fn config(&mut self, file: &str) -> Option<String> {
        system::config(file)
    }
    fn layout_seen(&mut self) -> Option<String> {
        system::layout_seen()
    }
    fn see_layout(&mut self, layout: &str) {
        system::see_layout(layout);
    }
    fn palette(&mut self, pairs: &[String]) -> Result<(), String> {
        system::palette(pairs)
    }
    fn exec_env(&self, cmd: &str) -> Vec<(String, String)> {
        system::exec_env(cmd)
    }
    fn reloaded(&mut self) {
        self.reloaded = true;
    }
    fn gaps_kept(&mut self) -> translate::Gaps {
        self.shared
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .gaps
            .clone()
    }
    fn keep_gaps(&mut self, gaps: translate::Gaps) {
        // Kept in the instance's folder too: a daemon started again (it
        // ended, the supervisor restarted it) holds them again.
        if let Ok(dir) = instance_dir() {
            let _ = std::fs::write(dir.join("victi-gaps.json"), gaps.to_json().to_string());
        }
        self.shared.lock().unwrap_or_else(|p| p.into_inner()).gaps = gaps;
    }
}

fn serve_request(mut c: UnixStream, shared: &Mutex<Shared>) {
    let _ = c.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = c.set_write_timeout(Some(Duration::from_secs(2)));
    // One message, as Hyprland reads it: what the first read brings.
    let mut buf = vec![0u8; 64 * 1024];
    let n = match c.read(&mut buf) {
        Ok(n) if n > 0 => n,
        _ => return,
    };
    let msg = String::from_utf8_lossy(&buf[..n]).into_owned();
    let mut desk = Kept {
        shared,
        reloaded: false,
    };
    let mut out = String::new();
    for req in translate::parse_wire(&msg) {
        // The pointer, asked 30 times a second by scaena while a scene wants
        // it: answered from the state, never a question to metator.
        out.push_str(&translate::answer(&req, &mut desk).text);
    }
    let _ = c.write_all(out.as_bytes());
    if desk.reloaded {
        broadcast(shared, &["configreloaded>>".to_owned()]);
    }
}

/// Follows metator's events for ever (again after it goes, every 2 s).
fn follow(shared: Arc<Mutex<Shared>>) {
    let mut said_gone = false;
    loop {
        match metator::subscribe() {
            Ok(stream) => {
                said_gone = false;
                eprintln!("victi-hypr · following metator");
                for event in stream {
                    let mut s = shared.lock().unwrap_or_else(|p| p.into_inner());
                    let before = s.state.clone().unwrap_or(Value::Null);
                    let mut after = before.clone();
                    if !events::apply(&mut after, &event) {
                        continue;
                    }
                    let lines = events::between(&before, &after);
                    s.state = Some(after);
                    drop(s);
                    broadcast(&shared, &lines);
                }
                eprintln!("victi-hypr · metator's stream ended");
            }
            Err(e) if !said_gone => {
                eprintln!("victi-hypr · {e}: trying again every 2 s");
                said_gone = true;
            }
            Err(_) => {}
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

/// The two sockets' paths, for the signal handler to take away.
static PATHS: std::sync::OnceLock<[std::ffi::CString; 2]> = std::sync::OnceLock::new();

extern "C" fn on_signal(_: libc::c_int) {
    if let Some(p) = PATHS.get() {
        // SAFETY: unlink and _exit are async-signal-safe; the paths live for ever.
        unsafe {
            libc::unlink(p[0].as_ptr());
            libc::unlink(p[1].as_ptr());
        }
    }
    // SAFETY: as above.
    unsafe { libc::_exit(0) };
}

/// SIGTERM, SIGINT and SIGHUP take the sockets away and end the process,
/// so a session that ended leaves no socket that looks like Hyprland's.
fn clean_on_signals(a: &Path, b: &Path) {
    use std::os::unix::ffi::OsStrExt;
    let c = |p: &Path| std::ffi::CString::new(p.as_os_str().as_bytes()).ok();
    if let (Some(a), Some(b)) = (c(a), c(b)) {
        let _ = PATHS.set([a, b]);
        for sig in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
            // SAFETY: installing a handler that only unlinks and exits.
            unsafe { libc::signal(sig, on_signal as *const () as libc::sighandler_t) };
        }
    }
}

pub fn run() -> i32 {
    let dir = match instance_dir().and_then(|d| private_dir(&d).map(|_| d)) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("victi-hypr serve: {e}");
            return 1;
        }
    };
    let (requests, events_at) = (dir.join(".socket.sock"), dir.join(".socket2.sock"));
    let (req_l, ev_l) = match (bind(&requests), bind(&events_at)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("victi-hypr serve: {e}");
            return 1;
        }
    };
    clean_on_signals(&requests, &events_at);
    eprintln!(
        "victi-hypr · serving {} and {}",
        requests.display(),
        events_at.display()
    );
    let shared = Arc::new(Mutex::new(Shared::default()));
    {
        let shared = shared.clone();
        std::thread::spawn(move || follow(shared));
    }
    // The room a daemon before this one held for the shell (it ended, and
    // metator let its struts go): held again, by this process.
    if let Some(gaps) = std::fs::read_to_string(dir.join("victi-gaps.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .map(|v| translate::Gaps::from_json(&v))
        .filter(|g| g.global.is_some() || !g.rules.is_empty())
    {
        shared.lock().unwrap_or_else(|p| p.into_inner()).gaps = gaps;
        let shared = shared.clone();
        std::thread::spawn(move || {
            let mut desk = Kept {
                shared: &shared,
                reloaded: false,
            };
            for e in translate::struts_again(&mut desk) {
                eprintln!("victi-hypr serve: the room kept before: {e}");
            }
        });
    }
    {
        let shared = shared.clone();
        std::thread::spawn(move || {
            for c in ev_l.incoming().map_while(Result::ok) {
                if !same_user(&c) {
                    continue;
                }
                let _ = c.set_write_timeout(Some(Duration::from_secs(1)));
                let _ = c.shutdown(std::net::Shutdown::Read);
                shared
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .listeners
                    .push(c);
            }
        });
    }
    // Ended by a signal: the sockets go with the process's files.
    for c in req_l.incoming().map_while(Result::ok) {
        if !same_user(&c) {
            continue;
        }
        let shared = shared.clone();
        std::thread::spawn(move || serve_request(c, &shared));
    }
    let _ = std::fs::remove_file(&requests);
    let _ = std::fs::remove_file(&events_at);
    0
}
