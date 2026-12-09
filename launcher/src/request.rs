//! The launcher's own socket, `$XDG_RUNTIME_DIR/victi-session-<socket>.sock`
//! (the parts get its path as `VICTI_SESSION_SOCKET`): how a program of the
//! session asks the launcher for what only the launcher can do.
//!
//! One request, `lock`: with the launcher channel, only a lock program the
//! launcher started may lock the session (limen hides the lock manager from
//! everybody else). A plain `victi-lock` (Super+L) asks the lock daemon
//! first; when no daemon answers it asks here, and the launcher starts a
//! trusted `victi-lock --lock-now`. The answer is one line: `locked` once
//! the lock program says so, or `error: ...`.
//!
//! The socket is mode 0600 in the runtime directory (0700), and a
//! connection from another user is closed unread. A request is one line of
//! at most 64 bytes, within 2 s of connecting; nothing else is read.

use std::{
    io::{self, Read, Write},
    os::{
        fd::{AsRawFd, RawFd},
        unix::{
            fs::{FileTypeExt, PermissionsExt},
            net::{UnixListener, UnixStream},
        },
    },
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use crate::sys;

/// How long a client may take to send its line.
const PATIENCE: Duration = Duration::from_secs(2);
/// Connections waiting for their line at once; more are closed.
const MAX_PENDING: usize = 16;
/// The longest request line.
const MAX_LINE: usize = 64;

struct Pending {
    stream: UnixStream,
    line: Vec<u8>,
    since: Instant,
}

pub struct Requests {
    listener: UnixListener,
    path: PathBuf,
    pending: Vec<Pending>,
}

impl Requests {
    /// Listens at `path`. A socket left by a launcher that died is
    /// replaced; one that answers, or anything that is not a socket, is an
    /// error.
    pub fn bind(path: &Path) -> io::Result<Requests> {
        if let Ok(meta) = path.symlink_metadata() {
            if !meta.file_type().is_socket() {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    format!("{} exists and is not a socket", path.display()),
                ));
            }
            if sys::socket_accepts(path) {
                return Err(io::Error::new(
                    io::ErrorKind::AddrInUse,
                    format!("another launcher listens at {}", path.display()),
                ));
            }
            std::fs::remove_file(path)?;
        }
        // However long the runtime directory (`sockpath`).
        let listener = crate::sockpath::bind(path)?;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
        listener.set_nonblocking(true)?;
        Ok(Requests {
            listener,
            path: path.to_path_buf(),
            pending: Vec::new(),
        })
    }

    /// Takes the connections and lines that came in; returns the clients
    /// that asked for the lock (to be answered with [`answer`]). Never
    /// blocks.
    pub fn poll(&mut self) -> Vec<UnixStream> {
        let me = sys::uid();
        while let Ok((stream, _)) = self.listener.accept() {
            match sys::peer_uid(&stream) {
                Ok(uid) if uid == me => {}
                Ok(uid) => {
                    log(&format!("a connection from user {uid} closed unread"));
                    continue;
                }
                Err(e) => {
                    log(&format!("a connection whose user is unknown ({e}) closed"));
                    continue;
                }
            }
            if stream.set_nonblocking(true).is_err() {
                continue;
            }
            if self.pending.len() >= MAX_PENDING {
                self.pending.remove(0);
            }
            self.pending.push(Pending {
                stream,
                line: Vec::new(),
                since: Instant::now(),
            });
        }
        let mut locks = Vec::new();
        let now = Instant::now();
        let mut kept = Vec::new();
        for mut p in std::mem::take(&mut self.pending) {
            let mut buf = [0u8; MAX_LINE];
            let ended = match p.stream.read(&mut buf) {
                Ok(0) => true,
                Ok(n) => {
                    p.line.extend_from_slice(&buf[..n]);
                    false
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => false,
                Err(_) => true,
            };
            if let Some(end) = p.line.iter().position(|b| *b == b'\n') {
                match std::str::from_utf8(&p.line[..end]).map(str::trim) {
                    Ok("lock") => locks.push(p.stream),
                    _ => answer(&p.stream, "error: unknown request (the only one is `lock`)"),
                }
            } else if p.line.len() >= MAX_LINE {
                answer(&p.stream, "error: request too long");
            } else if !ended && now.duration_since(p.since) < PATIENCE {
                kept.push(p);
            }
        }
        self.pending = kept;
        locks
    }
}

impl Requests {
    /// What a wait should wake for: the listening socket and every
    /// connection whose line has not all come.
    pub fn fds(&self) -> Vec<RawFd> {
        std::iter::once(self.listener.as_raw_fd())
            .chain(self.pending.iter().map(|p| p.stream.as_raw_fd()))
            .collect()
    }

    /// When the slowest-to-come line of a waiting connection is given up on.
    pub fn deadline(&self) -> Option<Instant> {
        self.pending.iter().map(|p| p.since + PATIENCE).min()
    }
}

impl Drop for Requests {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Says one line to a client; a client that went away does not matter.
pub fn answer(stream: &UnixStream, line: &str) {
    let _ = (&*stream).write_all(format!("{line}\n").as_bytes());
}

fn log(message: &str) {
    crate::session::say(&format!("request socket: {message}"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};

    /// A folder of the test's own, named by the test, removed when the
    /// test ends, passed or failed.
    struct TestDir(PathBuf);

    impl TestDir {
        fn new(test: &str) -> TestDir {
            let d = std::env::temp_dir()
                .join(format!("victi-request-test-{}-{test}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            TestDir(d)
        }
    }

    impl std::ops::Deref for TestDir {
        type Target = Path;
        fn deref(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A socket file nobody listens on, as a launcher that died leaves it:
    /// bound, never listening. (A listener bound and closed would do only
    /// while no other thread of the tests starts a program: a child holds
    /// every descriptor between its fork and its exec, the listening one
    /// too, and a connection to it is accepted meanwhile.)
    fn dead_socket(path: &Path) {
        use std::os::unix::ffi::OsStrExt;
        // SAFETY: a socket made, bound to a path that fits sun_path, closed.
        unsafe {
            let fd = libc::socket(libc::AF_UNIX, libc::SOCK_STREAM | libc::SOCK_CLOEXEC, 0);
            assert!(fd >= 0, "socket: {}", io::Error::last_os_error());
            let mut addr: libc::sockaddr_un = std::mem::zeroed();
            addr.sun_family = libc::AF_UNIX as libc::sa_family_t;
            let bytes = path.as_os_str().as_bytes();
            assert!(bytes.len() < addr.sun_path.len());
            for (d, s) in addr.sun_path.iter_mut().zip(bytes) {
                *d = *s as libc::c_char;
            }
            let len = std::mem::size_of::<libc::sa_family_t>() + bytes.len() + 1;
            let r = libc::bind(fd, (&raw const addr).cast(), len as libc::socklen_t);
            let e = io::Error::last_os_error();
            libc::close(fd);
            assert_eq!(r, 0, "bind: {e}");
        }
    }

    /// Polls until `want` requests came, or (expecting none) the patience
    /// of a client has passed.
    fn poll_until(r: &mut Requests, want: usize) -> Vec<UnixStream> {
        let mut got = Vec::new();
        let wait = if want == 0 {
            PATIENCE
        } else {
            Duration::from_secs(5)
        };
        let end = Instant::now() + wait + Duration::from_millis(100);
        while (want == 0 || got.len() < want) && Instant::now() < end {
            got.extend(r.poll());
            std::thread::sleep(Duration::from_millis(10));
        }
        got
    }

    #[test]
    fn a_lock_request_is_taken_and_others_are_answered() {
        let d = TestDir::new("lock-request");
        let path = d.join("s.sock");
        let mut r = Requests::bind(&path).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let mut c = UnixStream::connect(&path).unwrap();
        c.write_all(b"lock\n").unwrap();
        let got = poll_until(&mut r, 1);
        assert_eq!(got.len(), 1);
        answer(&got[0], "locked");
        let mut line = String::new();
        BufReader::new(&c).read_line(&mut line).unwrap();
        assert_eq!(line, "locked\n");

        let mut c = UnixStream::connect(&path).unwrap();
        c.write_all(b"unlock\n").unwrap();
        assert!(poll_until(&mut r, 0).is_empty());
        let mut line = String::new();
        BufReader::new(&c).read_line(&mut line).unwrap();
        assert!(line.starts_with("error:"), "{line}");

        // A line that never ends is not waited for forever.
        let mut c = UnixStream::connect(&path).unwrap();
        c.write_all(&[b'x'; 80]).unwrap();
        assert!(poll_until(&mut r, 0).is_empty());
        let mut line = String::new();
        BufReader::new(&c).read_line(&mut line).unwrap();
        assert!(line.contains("too long"), "{line}");

        // A client that says nothing is let go after its patience.
        let c = UnixStream::connect(&path).unwrap();
        assert!(poll_until(&mut r, 0).is_empty());
        let mut line = String::new();
        assert_eq!(BufReader::new(&c).read_line(&mut line).unwrap(), 0);
        drop(r);
        assert!(!path.exists(), "the socket goes with the launcher");
    }

    /// The socket in a runtime directory of 200 characters, past the 107
    /// bytes a socket address holds: listened on, a lock request taken, and
    /// a second launcher finds it in use (`sockpath`).
    #[test]
    fn the_socket_in_a_long_runtime_directory_takes_requests() {
        let d = TestDir::new("long-runtime-directory");
        let mut long = d.to_path_buf();
        while long.as_os_str().len() < 200 {
            long.push("a-rather-long-runtime-directory");
        }
        std::fs::create_dir_all(&long).unwrap();
        let path = long.join("victi-session-wayland-1.sock");
        assert!(path.as_os_str().len() > crate::sockpath::MAX_PATH);
        let mut r = Requests::bind(&path).unwrap();
        assert!(Requests::bind(&path).is_err(), "in use");
        let mut c = crate::sockpath::connect(&path).unwrap();
        c.write_all(b"lock\n").unwrap();
        let asked = poll_until(&mut r, 1);
        assert_eq!(asked.len(), 1);
        answer(&asked[0], "locked");
        let mut line = String::new();
        BufReader::new(&c).read_line(&mut line).unwrap();
        assert_eq!(line, "locked\n");
        drop(r);
    }

    #[test]
    fn a_live_socket_or_a_file_is_not_replaced() {
        let d = TestDir::new("live-socket-or-file");
        let path = d.join("s.sock");
        let first = Requests::bind(&path).unwrap();
        assert!(Requests::bind(&path).is_err());
        drop(first);
        // Left behind by a launcher that died: replaced.
        dead_socket(&path);
        assert!(path.exists());
        assert!(Requests::bind(&path).is_ok());
        let file = d.join("file");
        std::fs::write(&file, "").unwrap();
        assert!(Requests::bind(&file).is_err());
        assert!(file.exists());
    }
}
