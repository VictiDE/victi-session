//! The few Unix calls the launcher needs: signals, process groups, sockets,
//! descriptors.

use std::{
    io,
    os::{
        fd::{AsRawFd, RawFd},
        unix::net::UnixStream,
    },
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicI32, Ordering},
    time::Duration,
};

static STOP: AtomicBool = AtomicBool::new(false);
/// The two ends of the wake-up pipe ([`wake`], [`wait`]); -1 until
/// [`install_signal_handlers`] made it.
static WAKE_READ: AtomicI32 = AtomicI32::new(-1);
static WAKE_WRITE: AtomicI32 = AtomicI32::new(-1);
/// Whether SIGCHLD wakes [`wait`] (the handlers are installed).
static CHILD_WAKES: AtomicBool = AtomicBool::new(false);

/// The longest [`wait`] can sleep when nothing would wake it for a child
/// that exits (the handlers are not installed: unit tests).
const UNWATCHED: Duration = Duration::from_millis(20);

extern "C" fn on_signal(_: libc::c_int) {
    STOP.store(true, Ordering::SeqCst);
    wake();
}

extern "C" fn on_child(_: libc::c_int) {
    wake();
}

/// SIGTERM, SIGINT and SIGHUP ask the session to end; they and SIGCHLD (a
/// part exited) wake [`wait`].
pub fn install_signal_handlers() {
    let mut fds = [-1; 2];
    // SAFETY: pipe2 fills the two descriptors.
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } == 0 {
        WAKE_READ.store(fds[0], Ordering::SeqCst);
        WAKE_WRITE.store(fds[1], Ordering::SeqCst);
    }
    let handlers: [(libc::c_int, extern "C" fn(libc::c_int)); 4] = [
        (libc::SIGTERM, on_signal),
        (libc::SIGINT, on_signal),
        (libc::SIGHUP, on_signal),
        (libc::SIGCHLD, on_child),
    ];
    for (sig, handler) in handlers {
        // SAFETY: the handlers only store into an atomic and write(2) to a pipe.
        unsafe {
            let mut action: libc::sigaction = std::mem::zeroed();
            action.sa_sigaction = handler as usize;
            // SIGCHLD restarts what it interrupts; it only says "look again".
            action.sa_flags = if sig == libc::SIGCHLD {
                libc::SA_RESTART | libc::SA_NOCLDSTOP
            } else {
                0
            };
            libc::sigemptyset(&mut action.sa_mask);
            libc::sigaction(sig, &action, std::ptr::null_mut());
        }
    }
    CHILD_WAKES.store(WAKE_READ.load(Ordering::SeqCst) >= 0, Ordering::SeqCst);
}

pub fn stop_requested() -> bool {
    STOP.load(Ordering::SeqCst)
}

/// Wakes [`wait`]: a part said something that matters, a signal came.
/// Async-signal-safe (one write(2) to a non-blocking pipe; a full pipe
/// already wakes it).
pub fn wake() {
    let fd = WAKE_WRITE.load(Ordering::SeqCst);
    if fd >= 0 {
        let byte = 1u8;
        // SAFETY: writing one byte from a local to our own pipe.
        unsafe { libc::write(fd, (&byte as *const u8).cast(), 1) };
    }
}

/// Sleeps until [`wake`] (a signal, a child that exited, a part's line),
/// one of `fds` is readable, or `timeout` (`None`: no limit) has passed.
/// Without the handlers (unit tests) it sleeps a short while at most, so
/// that a child's exit is still seen.
pub fn wait(fds: &[RawFd], timeout: Option<Duration>) {
    let wake_fd = WAKE_READ.load(Ordering::SeqCst);
    let timeout = if CHILD_WAKES.load(Ordering::SeqCst) {
        timeout
    } else {
        Some(timeout.map_or(UNWATCHED, |t| t.min(UNWATCHED)))
    };
    let mut polled: Vec<libc::pollfd> = std::iter::once(wake_fd)
        .filter(|fd| *fd >= 0)
        .chain(fds.iter().copied())
        .map(|fd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        })
        .collect();
    // Rounded up: a deadline is never woken for a moment early, and looked
    // at again for nothing.
    let ms = timeout.map_or(-1, |t| {
        t.as_micros().div_ceil(1000).min(i32::MAX as u128) as libc::c_int
    });
    // SAFETY: an array of pollfds of the given length.
    unsafe { libc::poll(polled.as_mut_ptr(), polled.len() as libc::nfds_t, ms) };
    if wake_fd >= 0 {
        let mut buf = [0u8; 64];
        // SAFETY: reading into a local buffer from our own non-blocking pipe.
        while unsafe { libc::read(wake_fd, buf.as_mut_ptr().cast(), buf.len()) } > 0 {}
    }
}

/// Signals the whole process group led by `pid`.
pub fn signal_group(pid: u32, sig: libc::c_int) {
    // SAFETY: plain kill(2); an empty or missing group only gives ESRCH.
    unsafe {
        libc::kill(-(pid as libc::pid_t), sig);
    }
}

/// True if `path` is a Unix socket (without connecting to it).
pub fn is_socket(path: &Path) -> bool {
    use std::os::unix::fs::FileTypeExt;
    path.symlink_metadata()
        .is_ok_and(|m| m.file_type().is_socket())
}

/// True if something accepts connections on the socket at `path`.
pub fn socket_accepts(path: &Path) -> bool {
    crate::sockpath::connect(path).is_ok()
}

/// Marks every descriptor above standard error close-on-exec: whatever
/// the launcher was started with (a display manager's, a terminal's) goes
/// to none of the parts. The parts get exactly the descriptors the
/// launcher means them to have (see [`inherit`]).
pub fn close_inherited_on_exec() {
    let Ok(dir) = std::fs::read_dir("/proc/self/fd") else {
        return;
    };
    // Collected first: the directory's own descriptor is in the list.
    let fds: Vec<RawFd> = dir
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.parse().ok())
        .filter(|fd| *fd > 2)
        .collect();
    for fd in fds {
        // SAFETY: F_GETFD/F_SETFD on a number; a closed one gives EBADF.
        unsafe {
            let flags = libc::fcntl(fd, libc::F_GETFD);
            if flags >= 0 {
                libc::fcntl(fd, libc::F_SETFD, flags | libc::FD_CLOEXEC);
            }
        }
    }
}

/// For `pre_exec`: lets the child keep `fd` across exec. Every descriptor
/// of the launcher is close-on-exec; this clears it in the child only.
///
/// Only async-signal-safe calls (fcntl).
pub fn inherit(fd: RawFd) -> io::Result<()> {
    // SAFETY: fcntl on a descriptor that is open in the child.
    unsafe {
        let flags = libc::fcntl(fd, libc::F_GETFD);
        if flags < 0 || libc::fcntl(fd, libc::F_SETFD, flags & !libc::FD_CLOEXEC) < 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

/// Sends one role byte with one descriptor (`SCM_RIGHTS`) over a stream
/// socket: one message of limen's launcher channel (`--launcher-fd`,
/// limen's `protocol::launcher::send_client`). Never raises SIGPIPE: a
/// channel whose other end is gone gives `EPIPE`.
pub fn send_with_fd(channel: &UnixStream, role: u8, fd: RawFd) -> io::Result<()> {
    let byte = [role];
    let mut iov = libc::iovec {
        iov_base: byte.as_ptr() as *mut libc::c_void,
        iov_len: 1,
    };
    // SAFETY: CMSG_SPACE is a pure computation.
    let space = unsafe { libc::CMSG_SPACE(std::mem::size_of::<RawFd>() as u32) } as usize;
    // u64 words keep the buffer aligned for cmsghdr.
    let mut control = vec![0u64; space.div_ceil(8)];
    // SAFETY: an all-zero msghdr is valid; the pointers set below outlive the call.
    let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
    msg.msg_iov = &mut iov;
    msg.msg_iovlen = 1;
    msg.msg_control = control.as_mut_ptr().cast();
    msg.msg_controllen = space as _;
    // SAFETY: the control buffer holds one cmsghdr with one descriptor.
    unsafe {
        let cmsg = libc::CMSG_FIRSTHDR(&msg);
        (*cmsg).cmsg_level = libc::SOL_SOCKET;
        (*cmsg).cmsg_type = libc::SCM_RIGHTS;
        (*cmsg).cmsg_len = libc::CMSG_LEN(std::mem::size_of::<RawFd>() as u32) as _;
        std::ptr::write_unaligned(libc::CMSG_DATA(cmsg).cast::<RawFd>(), fd);
    }
    loop {
        // SAFETY: msg points to valid buffers for the duration of the call.
        let sent = unsafe { libc::sendmsg(channel.as_raw_fd(), &msg, libc::MSG_NOSIGNAL) };
        match sent {
            1 => return Ok(()),
            n if n < 0 => {
                let err = io::Error::last_os_error();
                if err.kind() != io::ErrorKind::Interrupted {
                    return Err(err);
                }
            }
            _ => return Err(io::Error::other("the role byte was not sent")),
        }
    }
}

/// The user id of the process at the other end of a Unix socket.
pub fn peer_uid(stream: &UnixStream) -> io::Result<u32> {
    // SAFETY: an all-zero ucred is valid; getsockopt fills it.
    let mut cred: libc::ucred = unsafe { std::mem::zeroed() };
    let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: cred and len are valid for getsockopt(SO_PEERCRED).
    let r = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&mut cred as *mut libc::ucred).cast(),
            &mut len,
        )
    };
    if r != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(cred.uid)
}

/// This process's user id.
pub fn uid() -> u32 {
    // SAFETY: getuid cannot fail.
    unsafe { libc::getuid() }
}

/// Finds `program` as an executable file: as given if it has a slash, else on PATH.
pub fn resolve(program: &str) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let executable = |p: &Path| {
        p.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if program.contains('/') {
        let p = PathBuf::from(program);
        return executable(&p).then_some(p);
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join(program))
        .find(|p| executable(p))
}
