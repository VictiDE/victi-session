//! Programs run as clients of the session under test: the environment the
//! scenario harness gives its clients (`victi_scenarios::Session::run` and
//! `spawn_client_with`, mirrored here because the soak needs time limits,
//! process groups and captured output, which the harness's helpers do not
//! have), and running one with a time limit.

use std::{
    fs,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

use victi_scenarios::{LAVAPIPE_ICD, SOCKET, TEST_PASSWORD};

#[derive(Debug, Clone)]
pub struct Env {
    pub runtime: PathBuf,
    pub bus: Option<String>,
    pub gpu: bool,
    pub x_display: Option<String>,
    /// Where captured output goes for a moment.
    pub scratch: PathBuf,
}

impl Env {
    /// A command with the session's environment: its runtime directory, its
    /// Wayland display, its private bus and PipeWire, nothing of the caller's.
    pub fn command(&self, program: impl AsRef<Path>) -> Command {
        let runtime = &self.runtime;
        let mut c = Command::new(program.as_ref());
        c.env("XDG_RUNTIME_DIR", runtime)
            .env_remove("WAYLAND_SOCKET")
            .env_remove("DISPLAY")
            .env("WAYLAND_DISPLAY", SOCKET)
            .env("XDG_DATA_HOME", runtime.join("data"))
            .env("XDG_DATA_DIRS", "/usr/local/share:/usr/share")
            .env("PLEAMAR_NO_PORTAL", "1")
            .env("RUST_LOG", "info")
            .env("VICTI_LOCK_TEST_PASSWORD", TEST_PASSWORD)
            .env(
                "METATOR_SOCKET",
                runtime.join(format!("metator-{SOCKET}.sock")),
            )
            // Never a system bus of the machine's (RealtimeKit, geoclue, logind).
            .env(
                "DBUS_SYSTEM_BUS_ADDRESS",
                format!("unix:path={}/no-system-bus", runtime.display()),
            );
        match &self.bus {
            Some(address) => {
                c.env("DBUS_SESSION_BUS_ADDRESS", address)
                    .env("PIPEWIRE_RUNTIME_DIR", runtime)
                    .env_remove("PIPEWIRE_REMOTE")
                    .env("XDG_CONFIG_HOME", runtime.join("xdg-config"))
                    .env("XDG_STATE_HOME", runtime.join("xdg-state"))
                    .env("XDG_CACHE_HOME", runtime.join("xdg-cache"))
                    .env("GIO_USE_VFS", "local")
                    .env("GVFS_DISABLE_FUSE", "1")
                    .env("GSETTINGS_BACKEND", "memory");
            }
            None => {
                c.env(
                    "DBUS_SESSION_BUS_ADDRESS",
                    format!("unix:path={}/no-session-bus", runtime.display()),
                );
            }
        }
        if !self.gpu {
            c.env("VK_ICD_FILENAMES", LAVAPIPE_ICD)
                .env("LIBGL_ALWAYS_SOFTWARE", "1")
                .env("__GLX_VENDOR_LIBRARY_NAME", "mesa");
            for (k, v) in OFF_THE_CARD {
                c.env(k, v);
            }
        }
        c.stdin(Stdio::null());
        c
    }

    /// The same for an X11 program on limen's X display.
    pub fn x_command(&self, program: impl AsRef<Path>) -> Option<Command> {
        let display = self.x_display.clone()?;
        let mut c = self.command(program);
        c.env("DISPLAY", display).env_remove("WAYLAND_DISPLAY");
        Some(c)
    }
}

/// What a program run to its end said.
#[derive(Debug, Clone)]
pub struct Ran {
    pub ok: bool,
    #[allow(dead_code)]
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
    pub ms: u64,
}

impl Ran {
    pub fn text(&self) -> String {
        format!("{}{}", self.stdout.trim(), {
            let e = self.stderr.trim();
            if e.is_empty() {
                String::new()
            } else {
                format!(" [stderr: {}]", e.chars().take(400).collect::<String>())
            }
        })
    }
}

static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn next_tmp(scratch: &Path, what: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    scratch.join(format!("{what}-{n}"))
}

/// Runs a command to its end, at most `limit`; output through files, so
/// nothing blocks on a pipe and no thread is needed. A program that overstays
/// is killed with its process group.
pub fn run(env: &Env, mut c: Command, limit: Duration) -> Ran {
    let out = next_tmp(&env.scratch, "out");
    let err = next_tmp(&env.scratch, "err");
    let started = Instant::now();
    let spawned = (|| -> std::io::Result<Child> {
        c.stdout(fs::File::create(&out)?)
            .stderr(fs::File::create(&err)?)
            .process_group(0);
        c.spawn()
    })();
    let mut child = match spawned {
        Ok(c) => c,
        Err(e) => {
            let _ = fs::remove_file(&out);
            let _ = fs::remove_file(&err);
            return Ran {
                ok: false,
                code: None,
                stdout: String::new(),
                stderr: format!("cannot start: {e}"),
                timed_out: false,
                ms: 0,
            };
        }
    };
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {}
            Err(_) => break None,
        }
        if started.elapsed() > limit {
            timed_out = true;
            kill_group(child.id() as i32, libc::SIGKILL);
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let stdout = fs::read_to_string(&out).unwrap_or_default();
    let stderr = fs::read_to_string(&err).unwrap_or_default();
    let _ = fs::remove_file(&out);
    let _ = fs::remove_file(&err);
    Ran {
        ok: status.is_some_and(|s| s.success()),
        code: status.and_then(|s| s.code()),
        stdout,
        stderr,
        timed_out,
        ms: started.elapsed().as_millis() as u64,
    }
}

/// Signals a process group the soak made (its leader's pid is the group).
pub fn kill_group(pgid: i32, signal: i32) {
    if pgid > 1 {
        unsafe {
            libc::kill(-pgid, signal);
        }
    }
}

pub fn kill_pid(pid: i32, signal: i32) {
    if pid > 1 {
        unsafe {
            libc::kill(pid, signal);
        }
    }
}

/// What keeps CUDA, NVIDIA's EGL and GStreamer's plugin scan off the card
/// when the run is on lavapipe: a soak's guard caught
/// `gst-plugin-scanner` (started by `gst-launch-1.0` for a screen cast) on
/// the NVIDIA card, its nvcodec and GL plugins opening the card while the
/// registry was built.
pub const OFF_THE_CARD: [(&str, &str); 3] = [
    ("CUDA_VISIBLE_DEVICES", ""),
    (
        "__EGL_VENDOR_LIBRARY_FILENAMES",
        "/usr/share/glvnd/egl_vendor.d/50_mesa.json",
    ),
    (
        "GST_PLUGIN_FEATURE_RANK",
        "nvh264dec:NONE,nvh265dec:NONE,cudaupload:NONE",
    ),
];
