//! The session's trust, end to end, with the real parts and limen's
//! launcher channel (`--launcher-fd`, which the launcher uses whenever limen
//! takes it): only the launcher's metator and lock program are trusted.
//!
//! - `rogue_clients_get_nothing`: a program of the user, run inside the
//!   session (by the test, and by metator as a key binding would), sees no
//!   lock manager and no window manager global, finds no `-wm` socket, and
//!   binding the hidden globals by name locks nothing; meanwhile Super+L
//!   locks through the daemon, logind's `LockedHint` (a fake logind on a
//!   private bus) follows the lock, the portal refuses a screenshot while it
//!   is set, and the test password unlocks.
//! - `metator_restarts_through_fresh_connections`: metator SIGKILLed five
//!   times; each new one gets a new connection over the channel, binds as
//!   the window manager and keeps the windows framed.
//! - `super_l_with_the_daemon_stopped_locks_through_the_launcher`: the lock
//!   daemon hangs (SIGSTOP); Super+L's plain `victi-lock` gets no answer
//!   from it and asks the launcher, which stops the daemon and starts a
//!   trusted `victi-lock --lock-now`; only the password unlocks.
//! - `limen_gone_while_locked_ends_the_login_session`: limen SIGKILLed while
//!   locked, and stopped with SIGTERM while locked (its exit status 3): the
//!   launcher stops the parts and calls (the fake) `loginctl
//!   terminate-session`.
//!
//! The daemon killed while locked and the launcher's take-over through the
//! channel are `full.rs`'s `lock_take_over` and `full_session`.

#[path = "skip/mod.rs"]
mod skip;
use std::{path::PathBuf, time::Duration};

use serde_json::Value;
use victi_scenarios::{
    Options, SESSION_ID, Session, TEST_PASSWORD, decoration, key, output_dir, window,
};

fn skip(what: &str, why: &str) {
    crate::skip::skipped(format_args!("skipped: {what}: {why}"));
}

/// The trusted clients limen says it was handed, by role.
fn handed(log: &str, role: &str) -> usize {
    log.lines()
        .filter(|l| l.contains("a trusted client from the launcher") && l.contains(role))
        .count()
}

fn rogue() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_victi-rogue"))
}

/// Reads a report of `victi-rogue`, waiting for its last line.
fn report(s: &mut Session, path: &std::path::Path) -> Vec<String> {
    let deadline = std::time::Instant::now() + victi_scenarios::TIMEOUT;
    loop {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        if text.lines().any(|l| l == "done") {
            return text.lines().map(str::to_string).collect();
        }
        if std::time::Instant::now() > deadline {
            s.fail(&format!(
                "victi-rogue wrote no report at {}",
                path.display()
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn assert_rogue_got_nothing(s: &mut Session, lines: &[String], who: &str) {
    for want in [
        "wm-socket: absent",
        "lock-manager: hidden",
        "window-manager: hidden",
    ] {
        assert!(
            lines.iter().any(|l| l == want),
            "{who}: no {want:?} in {lines:#?}"
        );
    }
    assert!(
        !lines
            .iter()
            .any(|l| l.contains("LOCKED") || l.contains("CONNECTED")),
        "{who}: {lines:#?}"
    );
    let guesses = lines.iter().filter(|l| l.starts_with("guess ")).count();
    assert!(
        guesses > 0,
        "{who}: no hidden global to guess at: {lines:#?}"
    );
    let state = s.state();
    assert!(state["lock"]["locked"] == false, "{who} locked the session");
}

fn lock_state(st: &Value) -> bool {
    st["lock"]["locked"] == true
        && st["lock"]["confirmed"] == true
        && st["lock"]["client"] == true
        && st["lock"]["surfaces"]
            .as_array()
            .is_some_and(|a| !a.is_empty())
}

fn wait_portal(s: &mut Session) {
    let bus = format!("--address={}", s.bus_address().unwrap());
    let deadline = std::time::Instant::now() + victi_scenarios::TIMEOUT;
    loop {
        let owner = s.run(
            "busctl",
            &[
                &bus,
                "call",
                "org.freedesktop.DBus",
                "/org/freedesktop/DBus",
                "org.freedesktop.DBus",
                "NameHasOwner",
                "s",
                "org.freedesktop.impl.portal.desktop.victi",
            ],
        );
        if String::from_utf8_lossy(&owner.stdout).trim() == "b true" {
            return;
        }
        if std::time::Instant::now() > deadline {
            s.fail("victi-portal never took its bus name");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn hints(s: &mut Session) -> Vec<String> {
    s.logind()
        .map(|l| {
            l.lines()
                .into_iter()
                .filter(|x| x.starts_with("hint "))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn rogue_clients_get_nothing() {
    let probe = victi_scenarios::Binaries::from_env();
    if probe.lock.is_none() {
        return skip("rogue clients", "VICTI_LOCK is not set");
    }
    let with_portal = probe.portal.is_some();
    let out = output_dir("rogue");
    let mut s = Session::start_with(
        "rogue",
        &out,
        Options {
            only: Some(if with_portal {
                "limen,metator,lock,portal"
            } else {
                "limen,metator,lock"
            }),
            metator_toml: None,
            outputs: None,
            lock_idle_after: Some(3600),
            xwayland: false,
            bus: with_portal,
            files: &[],
            args: &[],
            env: &[],
            path_first: &[],
            own_home: false,
        },
    );
    let log = s.log();
    assert!(
        log.contains("the launcher channel: only the session's metator and lock program"),
        "the launcher did not use the channel:\n{log}"
    );
    s.open_window("a", "d04a4a");

    // From the test: a program of the user, on the session's display.
    let first = s.runtime_dir().join("rogue-1.txt");
    let out1 = s.run(rogue().to_str().unwrap(), &[first.to_str().unwrap()]);
    assert!(
        out1.status.success(),
        "{}",
        String::from_utf8_lossy(&out1.stderr)
    );
    let lines = report(&mut s, &first);
    assert_rogue_got_nothing(&mut s, &lines, "a program of the user");

    // Started by metator, as a key binding would.
    let second = s.runtime_dir().join("rogue-2.txt");
    s.metator(&[
        "action",
        "spawn",
        rogue().to_str().unwrap(),
        second.to_str().unwrap(),
    ]);
    let lines = report(&mut s, &second);
    assert_rogue_got_nothing(&mut s, &lines, "a program metator started");
    // It inherited no socket of metator's (its connection to limen) or the
    // launcher's.
    let sockets: Vec<&String> = lines
        .iter()
        .filter(|l| l.starts_with("fd ") && l.contains("socket:"))
        .collect();
    assert!(
        sockets.is_empty(),
        "metator's program inherited {sockets:?}"
    );
    std::fs::copy(&second, out.join("rogue-from-metator.txt")).unwrap();

    // The real lock: Super+L, through the daemon.
    if with_portal {
        wait_portal(&mut s);
        match s.portal_screenshot("before") {
            Some((code, _)) => assert_eq!(code, 0, "a screenshot while unlocked"),
            None => skip("the portal's answers", "no python3 with dbus"),
        }
    }
    s.chord(&[key::LEFTMETA], key::L);
    s.wait_log("the daemon's lock", |l| l.contains("victi-lock: locked"));
    s.wait_for("the lock", lock_state);
    assert_eq!(s.state()["lock"]["takeovers"].as_u64().unwrap_or(0), 0);
    let logind = s.logind().is_some();
    if logind {
        let deadline = std::time::Instant::now() + victi_scenarios::TIMEOUT;
        while hints(&mut s) != ["hint true"] {
            if std::time::Instant::now() > deadline {
                let h = hints(&mut s);
                s.fail(&format!("logind's LockedHint not set: {h:?}"));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        if with_portal && let Some((code, uri)) = s.portal_screenshot("locked") {
            assert_eq!(code, 2, "a screenshot while locked: {uri}");
        }
        // logind asked to unlock: ignored.
        s.logind().unwrap().order("unlock-session");
        s.wait_log("the ignored unlock", |l| {
            l.contains("ignored, only the password unlocks")
        });
        std::thread::sleep(Duration::from_millis(500));
        assert!(
            s.state()["lock"]["locked"] == true,
            "an Unlock signal unlocked"
        );
    } else {
        skip(
            "LockedHint",
            "no python3 with dbus and gi for the fake logind",
        );
    }
    // A rogue while locked gets nothing either.
    let third = s.runtime_dir().join("rogue-3.txt");
    let _ = s.run(rogue().to_str().unwrap(), &[third.to_str().unwrap()]);
    let lines = report(&mut s, &third);
    assert!(
        !lines.iter().any(|l| l.contains("LOCKED"))
            && lines.iter().any(|l| l == "lock-manager: hidden"),
        "{lines:#?}"
    );
    assert_eq!(s.state()["lock"]["takeovers"].as_u64().unwrap_or(0), 0);

    // The daemon's scene draws its first frame after its first lock.
    s.wait_log("the lock's first frame", |l| {
        l.rsplit("victi-lock: locked")
            .next()
            .is_some_and(|after| after.contains("first frame"))
            || l.split("victi-lock: locked").count() > 2
    });
    std::thread::sleep(Duration::from_millis(300));
    s.type_line("wrong");
    s.wait_log("the refusal", |l| l.contains("victi-lock: failed 1"));
    assert!(s.state()["lock"]["locked"] == true);
    s.type_line(TEST_PASSWORD);
    s.wait_for("the unlock", |st| st["lock"]["locked"] == false);
    if logind {
        let deadline = std::time::Instant::now() + victi_scenarios::TIMEOUT;
        while hints(&mut s) != ["hint true", "hint false"] {
            if std::time::Instant::now() > deadline {
                let h = hints(&mut s);
                s.fail(&format!("logind's LockedHint not cleared: {h:?}"));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        if with_portal && let Some((code, _)) = s.portal_screenshot("after") {
            assert_eq!(code, 0, "a screenshot after the unlock");
        }
        // logind asks to lock: the daemon locks.
        s.logind().unwrap().order("lock-session");
        s.wait_for("the lock by logind", lock_state);
        s.wait_log("logind's lock", |l| l.contains("logind asked to lock"));
        // Keys typed before the lock surface shows are kept for it (limen).
        std::thread::sleep(Duration::from_millis(1000));
        s.type_line(TEST_PASSWORD);
        s.wait_for("the second unlock", |st| st["lock"]["locked"] == false);
    }
    // metator is the window manager throughout, and frames a new window.
    s.open_window("b", "4ad04a");
    let state = s.wait_for("b framed", |st| decoration(st, "b").is_some());
    assert!(window(&state, "b").is_some() && state["wm"]["bound"] == true);
    assert_eq!(handed(&s.log(), "window manager"), 1);
    s.stop();
}

#[test]
fn metator_restarts_through_fresh_connections() {
    let out = output_dir("metator-restarts");
    let mut s = Session::start_with(
        "restarts",
        &out,
        Options {
            only: Some("limen,metator"),
            metator_toml: None,
            outputs: None,
            lock_idle_after: None,
            xwayland: false,
            bus: false,
            files: &[],
            // Five quick deaths in a row are not five failures to give up on.
            args: &["--max-quick-failures", "20"],
            env: &[],
            path_first: &[],
            own_home: false,
        },
    );
    s.open_window("a", "d04a4a");
    s.open_window("b", "4ad04a");
    s.wait_for("both framed", |st| {
        decoration(st, "a").is_some() && decoration(st, "b").is_some()
    });
    assert_eq!(handed(&s.log(), "window manager"), 1);
    for n in 2..=6 {
        let old = s.kill_part("metator");
        s.wait_log("a new metator", |l| {
            victi_scenarios::started_in(l)
                .iter()
                .filter(|(w, _)| w == "metator")
                .count()
                == n
        });
        assert_ne!(s.pid_of("metator"), old);
        s.wait_log("its connection handed to limen", |l| {
            handed(l, "window manager") == n
        });
        s.wait_for("the new metator bound, the windows framed", |st| {
            st["wm"]["bound"] == true
                && ["a", "b"].iter().all(|id| {
                    window(st, id).is_some_and(|w| w["visible"] == true)
                        && decoration(st, id).is_some()
                })
        });
        // It answers on its socket.
        let reply = s.metator(&["state"]);
        assert!(reply.is_object(), "{reply}");
    }
    s.open_window("c", "4a4ad0");
    s.wait_for("c framed", |st| decoration(st, "c").is_some());
    s.snapshot("after-five-restarts");
    s.stop();
}

#[test]
fn super_l_with_the_daemon_stopped_locks_through_the_launcher() {
    let probe = victi_scenarios::Binaries::from_env();
    if probe.lock.is_none() {
        return skip("Super+L through the launcher", "VICTI_LOCK is not set");
    }
    let out = output_dir("lock-by-launcher");
    let mut s = Session::start_with(
        "bylauncher",
        &out,
        Options {
            only: Some("limen,metator,lock"),
            metator_toml: None,
            outputs: None,
            lock_idle_after: Some(3600),
            xwayland: false,
            bus: false,
            files: &[],
            args: &[],
            env: &[],
            path_first: &[],
            own_home: false,
        },
    );
    s.open_window("a", "d04a4a");
    s.wait_log("the daemon's socket", |l| l.contains("started victi-lock"));
    // The daemon hangs: its socket takes the connection, nobody answers.
    let daemon = s.pid_of("victi-lock");
    let socket = s
        .runtime_dir()
        .join(format!("victi-lock-{}.sock", victi_scenarios::SOCKET));
    let deadline = std::time::Instant::now() + victi_scenarios::TIMEOUT;
    while !socket.exists() {
        if std::time::Instant::now() > deadline {
            s.fail("the daemon never listened");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    unsafe {
        libc::kill(daemon, libc::SIGSTOP);
    }
    s.chord(&[key::LEFTMETA], key::L);
    // The plain victi-lock waits 10 s for the daemon, then asks the launcher.
    s.wait_log("the launcher asked", |l| {
        l.contains("asked to lock, and the lock daemon did not")
    });
    s.wait_log("the trusted lock", |l| {
        l.contains("started victi-lock --lock-now")
    });
    s.wait_for("the lock", lock_state);
    let state = s.state();
    // Not a take-over of a dead holder: a lock of its own, through the channel.
    assert_eq!(state["lock"]["takeovers"].as_u64().unwrap_or(0), 0);
    assert_eq!(
        handed(&s.log(), "\"lock\""),
        2,
        "the daemon and the --lock-now"
    );
    assert!(
        !victi_scenarios::alive(daemon),
        "the hung daemon was stopped"
    );
    s.wait_log("the plain victi-lock's answer", |l| {
        l.contains("locked (by the session)")
    });
    s.wait_log("the lock's first frame", |l| {
        l.split("started victi-lock --lock-now")
            .nth(1)
            .is_some_and(|after| after.contains("first frame"))
    });
    std::thread::sleep(Duration::from_millis(300));
    s.type_line("wrong");
    s.wait_log("the refusal", |l| l.contains("victi-lock: failed 1"));
    assert!(s.state()["lock"]["locked"] == true);
    s.type_line(TEST_PASSWORD);
    s.wait_for("the unlock", |st| st["lock"]["locked"] == false);
    s.wait_log("the daemon again", |l| {
        l.contains("taken over and released")
            && victi_scenarios::started_in(l)
                .iter()
                .filter(|(n, _)| n == "victi-lock")
                .count()
                == 2
    });
    s.stop();
}

/// Locks with Super+L (the daemon) and returns limen's pid.
fn locked_session(name: &str, out: &std::path::Path) -> (Session, i32) {
    let mut s = Session::start_with(
        name,
        out,
        Options {
            only: Some("limen,metator,lock"),
            metator_toml: None,
            outputs: None,
            lock_idle_after: Some(3600),
            xwayland: false,
            bus: false,
            files: &[],
            // headless is not a console of its own: asked for outright.
            args: &["--on-locked-exit", "end-login-session"],
            env: &[],
            path_first: &[],
            own_home: false,
        },
    );
    s.open_window("a", "d04a4a");
    s.chord(&[key::LEFTMETA], key::L);
    s.wait_log("the daemon's lock", |l| l.contains("victi-lock: locked"));
    s.wait_for("the lock", lock_state);
    let limen = s.pid_of("limen");
    (s, limen)
}

#[test]
fn limen_gone_while_locked_ends_the_login_session() {
    let probe = victi_scenarios::Binaries::from_env();
    if probe.lock.is_none() {
        return skip("the locked exit", "VICTI_LOCK is not set");
    }
    // Killed: the launcher knows the lock was held.
    let out = output_dir("locked-exit-kill");
    let (mut s, limen) = locked_session("lockedkill", &out);
    unsafe {
        libc::kill(limen, libc::SIGKILL);
    }
    let status = s.wait_exit();
    assert_eq!(status.code(), Some(1), "{}", s.log());
    assert_eq!(
        s.loginctl_calls(),
        [format!("terminate-session {SESSION_ID}")],
        "{}",
        s.log()
    );
    let log = s.log();
    let ended = log.find("ending login session").expect("the word");
    for part in ["stopped victi-lock", "stopped metator"] {
        assert!(
            log.find(part).is_some_and(|at| at < ended),
            "{part} after the end:\n{log}"
        );
    }
    s.assert_nothing_left();
    drop(s);

    // Stopped with SIGTERM: limen says itself (status 3) it was locked. The
    // lock program loses its compositor at the same moment, and the launcher
    // may see either death first (its take-over then finds limen's channel
    // closed): the outcome is the same either way.
    let out = output_dir("locked-exit-term");
    let (mut s, limen) = locked_session("lockedterm", &out);
    unsafe {
        libc::kill(limen, libc::SIGTERM);
    }
    let status = s.wait_exit();
    let log = s.log();
    // The property: the login session ends, after every part was stopped,
    // and nothing of the session is left (never an unlocked desktop).
    assert_eq!(status.code(), Some(1), "{log}");
    assert_eq!(
        s.loginctl_calls(),
        [format!("terminate-session {SESSION_ID}")],
        "{log}"
    );
    // Nothing was started once limen had gone (metator and victi-lock may
    // have died by themselves first, losing their compositor, and been due
    // for a restart): no part of the session came back.
    let gone = log
        .find("limen exited")
        .or_else(|| log.find("limen ended"))
        .or_else(|| log.find("the launcher channel is closed"))
        .expect("limen's end in the log");
    let ended = log.find("ending login session").expect("the word");
    assert!(gone < ended, "{log}");
    assert!(
        !log[gone..].contains("victi-session: started"),
        "a part was started after limen had gone:\n{log}"
    );
    s.assert_nothing_left();
    // And the cause is said, whichever death came first.
    assert!(
        log.contains("limen exited (exit code 3)") || log.contains("limen ended (exit code 3)"),
        "{log}"
    );
}
