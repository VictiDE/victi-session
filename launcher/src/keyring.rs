//! The password store of the session: the Secret Service
//! (`org.freedesktop.secrets`) that browsers, mail, git's credential helper
//! and NetworkManager's user secrets keep their passwords in. VictiDE writes
//! no store of its own: GNOME Keyring by default, KWallet if chosen.
//!
//! At login PAM opens it with the login password (`pam_gnome_keyring.so`:
//! the `auth` line keeps the password, the `session` line with `auto_start`
//! starts `gnome-keyring-daemon --daemonize --login` and hands it over, which
//! unlocks the `login` keyring). What the launcher adds, once the session's
//! variables are in the user manager and before the parts start:
//!
//! - `gnome`: `gnome-keyring-daemon --start --components=…` (secrets by
//!   default): it reaches the daemon PAM started (through
//!   `$XDG_RUNTIME_DIR/keyring/control`) and starts the components asked for
//!   there, so `org.freedesktop.secrets` is owned at once and unlocked; with
//!   no daemon yet it starts one (locked: the keyring asks for its password
//!   when first used). What it prints (`GNOME_KEYRING_CONTROL`, and
//!   `SSH_AUTH_SOCK` when the ssh component is asked for, as versions
//!   before 46 print them; 51 prints nothing, its clients finding
//!   `$XDG_RUNTIME_DIR/keyring` by themselves) is given to the parts and
//!   imported into the user manager and D-Bus activation. GNOME
//!   Keyring 46 and later has no ssh agent of its own (gcr's
//!   `gcr-ssh-agent.socket` is): with `ssh` asked for, its socket
//!   (`$XDG_RUNTIME_DIR/gcr/ssh`) is `SSH_AUTH_SOCK` when it is there.
//! - `kwallet`: kwallet-pam's `pam_kwallet_init`, which hands the password
//!   PAM kept (`pam_kwallet5.so`) to kwalletd; KDE's autostart entry for it
//!   is skipped by systemd's generator (`X-systemd-skip`), so nobody else
//!   would run it in VictiDE.
//! - `none`: nothing.
//!
//! Only with the environment import (not in nested trials and tests, whose
//! runtime directory and keyring are the desktop's around them).

use std::{
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

/// Which store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keyring {
    Gnome,
    Kwallet,
    None,
}

impl Keyring {
    pub fn parse(s: &str) -> Option<Keyring> {
        Some(match s {
            "gnome" | "gnome-keyring" => Keyring::Gnome,
            "kwallet" => Keyring::Kwallet,
            "none" | "off" => Keyring::None,
            _ => return None,
        })
    }
}

/// The components gnome-keyring may be asked for.
pub const COMPONENTS: [&str; 3] = ["secrets", "pkcs11", "ssh"];

/// `--keyring-components`: a comma list of [`COMPONENTS`], each once, in
/// the order given.
pub fn parse_components(s: &str) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    for c in s.split(',').map(str::trim).filter(|c| !c.is_empty()) {
        if !COMPONENTS.contains(&c) {
            return Err(format!(
                "--keyring-components: unknown component {c:?} (secrets, pkcs11, ssh)"
            ));
        }
        if !out.iter().any(|o| o == c) {
            out.push(c.to_string());
        }
    }
    if out.is_empty() {
        return Err("--keyring-components: name at least one (secrets, pkcs11, ssh)".into());
    }
    Ok(out)
}

/// The variables the session takes from `gnome-keyring-daemon --start`'s
/// output (`NAME=VALUE` lines): the control directory, and the ssh agent's
/// socket only when the ssh component was asked for. Anything else it says
/// is left out.
pub fn variables(output: &str, components: &[String]) -> Vec<(String, String)> {
    let ssh = components.iter().any(|c| c == "ssh");
    let mut out: Vec<(String, String)> = Vec::new();
    for line in output.lines() {
        let Some((name, value)) = line.trim().split_once('=') else {
            continue;
        };
        let wanted = match name {
            "GNOME_KEYRING_CONTROL" => true,
            "SSH_AUTH_SOCK" => ssh,
            _ => false,
        };
        if wanted && !value.is_empty() && !out.iter().any(|(n, _)| n == name) {
            out.push((name.to_string(), value.to_string()));
        }
    }
    out
}

/// `SSH_AUTH_SOCK` from gcr's agent, when ssh was asked for and the
/// daemon gave none (GNOME Keyring 46 and later): its socket, if there.
pub fn gcr_ssh_socket(runtime_dir: Option<&Path>, components: &[String]) -> Option<PathBuf> {
    if !components.iter().any(|c| c == "ssh") {
        return None;
    }
    let path = runtime_dir?.join("gcr/ssh");
    use std::os::unix::fs::FileTypeExt;
    path.metadata()
        .is_ok_and(|m| m.file_type().is_socket())
        .then_some(path)
}

/// Where kwallet-pam puts `pam_kwallet_init`, by distribution.
pub const KWALLET_INIT: [&str; 4] = [
    "/usr/lib/pam_kwallet_init",
    "/usr/libexec/pam_kwallet_init",
    "/usr/lib/x86_64-linux-gnu/libexec/pam_kwallet_init",
    "/usr/lib64/libexec/pam_kwallet_init",
];

/// Runs `program args` with `env` added and waits for it at most `timeout`;
/// its standard output. A program it starts in the background that keeps
/// the output open (a daemon gnome-keyring forks) does not hold this up:
/// what the program itself printed before it exited is taken, a moment
/// after it exits.
pub fn output_of(
    program: &Path,
    args: &[&str],
    env: &[(String, String)],
    timeout: Duration,
) -> Result<String, String> {
    let mut child = Command::new(program)
        .args(args)
        .envs(env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| format!("cannot run {}: {e}", program.display()))?;
    let mut stdout = child.stdout.take().ok_or("no output")?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        loop {
            match stdout.read(&mut buf) {
                Ok(0) | Err(_) => return,
                Ok(n) => {
                    if tx.send(buf[..n].to_vec()).is_err() {
                        return;
                    }
                }
            }
        }
    });
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "{} took longer than {timeout:?}",
                    program.display()
                ));
            }
            Err(e) => return Err(format!("waiting for {}: {e}", program.display())),
        }
    };
    let mut out = Vec::new();
    let settle = Instant::now() + Duration::from_millis(200);
    while let Ok(chunk) = rx.recv_timeout(settle.saturating_duration_since(Instant::now())) {
        out.extend(chunk);
    }
    if !status.success() {
        return Err(format!("{} failed ({status})", program.display()));
    }
    Ok(String::from_utf8_lossy(&out).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(c: &[&str]) -> Vec<String> {
        c.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn keyrings_by_name() {
        assert_eq!(Keyring::parse("gnome"), Some(Keyring::Gnome));
        assert_eq!(Keyring::parse("gnome-keyring"), Some(Keyring::Gnome));
        assert_eq!(Keyring::parse("kwallet"), Some(Keyring::Kwallet));
        assert_eq!(Keyring::parse("none"), Some(Keyring::None));
        assert_eq!(Keyring::parse("keepassxc"), None);
    }

    #[test]
    fn components_are_checked_and_kept_in_order() {
        assert_eq!(parse_components("secrets").unwrap(), ["secrets"]);
        assert_eq!(
            parse_components(" secrets, ssh ,secrets,pkcs11").unwrap(),
            ["secrets", "ssh", "pkcs11"]
        );
        assert!(parse_components("").is_err());
        assert!(parse_components("gpg").is_err());
    }

    /// What `gnome-keyring-daemon --start` prints, as 3.x printed it (with
    /// the ssh agent) and as 46 and later print it (the control directory).
    #[test]
    fn only_the_keyrings_variables_are_taken_and_ssh_only_when_asked() {
        let old = "GNOME_KEYRING_CONTROL=/run/user/1000/keyring\nSSH_AUTH_SOCK=/run/user/1000/keyring/ssh\n";
        assert_eq!(
            variables(old, &list(&["secrets"])),
            [(
                "GNOME_KEYRING_CONTROL".to_string(),
                "/run/user/1000/keyring".to_string()
            )]
        );
        assert_eq!(
            variables(old, &list(&["secrets", "ssh"])),
            [
                (
                    "GNOME_KEYRING_CONTROL".to_string(),
                    "/run/user/1000/keyring".to_string()
                ),
                (
                    "SSH_AUTH_SOCK".to_string(),
                    "/run/user/1000/keyring/ssh".to_string()
                )
            ]
        );
        // Anything else said is left out; an empty value is no value.
        assert!(
            variables(
                "PATH=/evil\nGNOME_KEYRING_CONTROL=\nnoise\n",
                &list(&["secrets"])
            )
            .is_empty()
        );
    }

    #[test]
    fn gcrs_ssh_agent_only_when_asked_and_there() {
        let dir = std::env::temp_dir().join(format!("victi-keyring-gcr-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("gcr")).unwrap();
        assert_eq!(gcr_ssh_socket(Some(&dir), &list(&["secrets", "ssh"])), None);
        let _l = std::os::unix::net::UnixListener::bind(dir.join("gcr/ssh")).unwrap();
        assert_eq!(
            gcr_ssh_socket(Some(&dir), &list(&["secrets", "ssh"])),
            Some(dir.join("gcr/ssh"))
        );
        assert_eq!(gcr_ssh_socket(Some(&dir), &list(&["secrets"])), None);
        assert_eq!(gcr_ssh_socket(None, &list(&["ssh"])), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_program_that_leaves_a_daemon_with_its_output_does_not_hold_it_up() {
        let started = Instant::now();
        let out = output_of(
            Path::new("/bin/sh"),
            &["-c", "echo A=1; (sleep 5 &) ; echo B=2"],
            &[],
            Duration::from_secs(4),
        )
        .unwrap();
        assert_eq!(out, "A=1\nB=2\n");
        assert!(started.elapsed() < Duration::from_secs(3));
        assert!(
            output_of(
                Path::new("/bin/sh"),
                &["-c", "exit 3"],
                &[],
                Duration::from_secs(2)
            )
            .is_err()
        );
    }

    /// What pam_gnome_keyring's `auth` step does with a running daemon
    /// (gnome-keyring's `pam/gkr-pam-client.c`): over the daemon's control
    /// socket, one byte for the credentials (the daemon reads the peer's
    /// with SO_PEERCRED), then a packet `[length, GKD_CONTROL_OP_UNLOCK (1),
    /// the password as length and bytes]`, every number a big-endian u32;
    /// the answer is `[length, result]`, 0 for done. (`gnome-keyring-daemon
    /// --unlock` does not reach a daemon that runs already.)
    fn unlock_through_control(control: &Path, password: &str) -> std::io::Result<u32> {
        use std::io::Write;
        let mut s = std::os::unix::net::UnixStream::connect(control)?;
        s.write_all(&[0])?;
        let mut packet = Vec::new();
        let len = 4 + 4 + 4 + password.len() as u32;
        packet.extend(len.to_be_bytes());
        packet.extend(1u32.to_be_bytes());
        packet.extend((password.len() as u32).to_be_bytes());
        packet.extend(password.as_bytes());
        s.write_all(&packet)?;
        let mut answer = [0u8; 8];
        s.read_exact(&mut answer)?;
        Ok(u32::from_be_bytes([
            answer[4], answer[5], answer[6], answer[7],
        ]))
    }

    /// The headless check: a private session bus and runtime directory, a
    /// keyring daemon started the way PAM's `auto_start` starts it (the
    /// password on its standard input) and then the way the session does
    /// (`--start --components=secrets`, this module's call), and libsecret's
    /// `secret-tool` storing and finding a password; then the login keyring
    /// locked and unlocked with the password as a screen unlock does (over the
    /// daemon's control socket, as pam_gnome_keyring's `auth` step does).
    /// The real keyring of whoever runs the tests is never touched (its own
    /// HOME, XDG_* and bus). Skipped, saying why, without gnome-keyring,
    /// libsecret's tool or dbus-daemon.
    #[test]
    fn secret_tool_round_trips_with_a_keyring_started_as_the_session_starts_it() {
        let Some(tools) = ["gnome-keyring-daemon", "secret-tool", "dbus-daemon"]
            .iter()
            .map(|t| crate::sys::resolve(t))
            .collect::<Option<Vec<_>>>()
        else {
            eprintln!("SKIPPED: gnome-keyring-daemon, secret-tool or dbus-daemon is not installed");
            return;
        };
        let (gkd, secret_tool, dbus) = (&tools[0], &tools[1], &tools[2]);
        let root = std::env::temp_dir().join(format!("victi-keyring-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in ["run", "home", "data", "config", "cache"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(root.join("run"), std::fs::Permissions::from_mode(0o700)).unwrap();
        let run = root.join("run");
        let bus = run.join("bus");
        let env: Vec<(String, String)> = [
            ("XDG_RUNTIME_DIR", run.clone()),
            ("HOME", root.join("home")),
            ("XDG_DATA_HOME", root.join("data")),
            ("XDG_CONFIG_HOME", root.join("config")),
            ("XDG_CACHE_HOME", root.join("cache")),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.display().to_string()))
        .chain([(
            "DBUS_SESSION_BUS_ADDRESS".to_string(),
            format!("unix:path={}", bus.display()),
        )])
        .collect();
        let cmd = |program: &Path| {
            let mut c = Command::new(program);
            // Nothing of a desktop around the test: no display to prompt on.
            for v in [
                "DISPLAY",
                "WAYLAND_DISPLAY",
                "GNOME_KEYRING_CONTROL",
                "SSH_AUTH_SOCK",
            ] {
                c.env_remove(v);
            }
            c.envs(env.iter().map(|(k, v)| (k, v)));
            c
        };
        let mut daemon_bus = cmd(dbus)
            .args([
                "--session",
                &format!("--address=unix:path={}", bus.display()),
                "--nofork",
                "--nopidfile",
            ])
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let ready = Instant::now() + Duration::from_secs(10);
        while !bus.exists() && Instant::now() < ready {
            std::thread::sleep(Duration::from_millis(20));
        }
        let password = format!("victi-test-{}", std::process::id());
        let fed = |program: &Path, args: &[&str], input: &str| {
            let mut child = cmd(program)
                .args(args)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            use std::io::Write;
            let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
            let out = child.wait_with_output().unwrap();
            let text = if out.status.success() {
                &out.stdout
            } else {
                &out.stderr
            };
            (
                out.status.success(),
                String::from_utf8_lossy(text).into_owned(),
            )
        };
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            // PAM's session step with auto_start.
            let (ok, _) = fed(gkd, &["--daemonize", "--login"], &password);
            assert!(ok, "gnome-keyring-daemon --daemonize --login");
            // The session's.
            let printed = output_of(
                gkd,
                &["--start", "--components=secrets"],
                &env,
                Duration::from_secs(10),
            )
            .unwrap();
            // GNOME Keyring 51 says nothing when it reaches a running
            // daemon (its clients find `$XDG_RUNTIME_DIR/keyring` by
            // themselves); earlier ones print the control directory.
            let vars = variables(&printed, &list(&["secrets"]));
            assert!(
                vars.is_empty()
                    || vars
                        == [(
                            "GNOME_KEYRING_CONTROL".to_string(),
                            run.join("keyring").display().to_string()
                        )],
                "{printed}"
            );
            // The Secret Service is owned now, before anything asked for it.
            if let Some(send) = crate::sys::resolve("dbus-send") {
                let out = cmd(&send)
                    .args([
                        "--session",
                        "--print-reply",
                        "--dest=org.freedesktop.DBus",
                        "/org/freedesktop/DBus",
                        "org.freedesktop.DBus.NameHasOwner",
                        "string:org.freedesktop.secrets",
                    ])
                    .output()
                    .unwrap();
                let said = String::from_utf8_lossy(&out.stdout);
                assert!(
                    said.contains("boolean true"),
                    "org.freedesktop.secrets has no owner: {said}"
                );
            }
            let (stored, _) = fed(
                secret_tool,
                &["store", "--label=VictiDE test", "victi-test", "round-trip"],
                "the secret",
            );
            assert!(stored, "secret-tool store");
            let (found, value) = fed(secret_tool, &["lookup", "victi-test", "round-trip"], "");
            assert!(
                found && value == "the secret",
                "secret-tool lookup gave {value:?}"
            );
            // Locked (as Seahorse or a timeout would) and unlocked with the
            // login password, as victi-lock's PAM line does.
            let (locked, said) = fed(
                secret_tool,
                &[
                    "lock",
                    "--collection=/org/freedesktop/secrets/collection/login",
                ],
                "",
            );
            assert!(locked, "secret-tool lock: {said}");
            let result = unlock_through_control(&run.join("keyring/control"), &password).unwrap();
            assert_eq!(result, 0, "the daemon's answer to the unlock (0: done)");
            let (found, value) = fed(secret_tool, &["lookup", "victi-test", "round-trip"], "");
            assert!(
                found && value == "the secret",
                "after the unlock: {value:?}"
            );
        }));
        // Whatever this test started, by its runtime directory, and the bus.
        let mine = format!("XDG_RUNTIME_DIR={}", run.display());
        if let Ok(dir) = std::fs::read_dir("/proc") {
            for e in dir.flatten() {
                let Ok(pid) = e.file_name().to_string_lossy().parse::<i32>() else {
                    continue;
                };
                if pid == std::process::id() as i32 || pid as u32 == daemon_bus.id() {
                    continue;
                }
                let env = std::fs::read(format!("/proc/{pid}/environ")).unwrap_or_default();
                if env.split(|b| *b == 0).any(|v| v == mine.as_bytes()) {
                    // SAFETY: a plain signal to a process this test started.
                    unsafe { libc::kill(pid, libc::SIGTERM) };
                }
            }
        }
        let _ = daemon_bus.kill();
        let _ = daemon_bus.wait();
        std::thread::sleep(Duration::from_millis(200));
        let _ = std::fs::remove_dir_all(&root);
        if let Err(e) = outcome {
            std::panic::resume_unwind(e);
        }
    }
}
