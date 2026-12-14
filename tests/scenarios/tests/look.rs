//! A shell look's Log out ends the whole session, as a display manager
//! needs it to: the Vitreus look (the package `VICTI_LOOK_VITREUS` names,
//! made by `looks/vitreus/build.sh`) installed with `VICTI_LOOK` and
//! applied in a session the real launcher runs on two headless outputs;
//! its Power window opened by Super+Escape and its Log out tile held with
//! the pointer as a person holds it. The launcher then exits with status 0
//! (what a display manager waits for), and nothing of the session or of
//! the look is left running. Skipped without the package, `VICTI_LOOK` or
//! `VICTI_HYPR` (victi-hypr, the look's `hyprctl`).

#[path = "skip/mod.rs"]
mod skip;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use victi_scenarios::{BTN_LEFT, Options, Session, key, output_dir};

fn skip(what: &str, why: &str) {
    crate::skip::skipped(format_args!("skipped: {what}: {why}"));
}

/// Waits for `ready`, polling every half second.
fn until(s: &Session, what: &str, timeout: Duration, ready: impl Fn() -> bool) {
    let end = Instant::now() + timeout;
    while !ready() {
        if Instant::now() > end {
            s.fail(&format!("waited {} s for {what}", timeout.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// What a program the session runs says, its status and both outputs.
fn said(s: &Session, program: &Path, args: &[&str]) -> (bool, String) {
    let out = s.run(program.to_str().unwrap(), args);
    let text =
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    (out.status.success(), text)
}

/// A fact of Vitreus's scene (`scaena --say vitreus "get NAME"`), its value.
fn vget(s: &Session, name: &str) -> String {
    let (_, out) = said(
        s,
        &s.bin.scaena,
        &["--say", "vitreus", &format!("get {name}")],
    );
    out.split_whitespace().last().unwrap_or("").to_owned()
}

/// The centre of a zone of Vitreus's scene, by name, in its surface (the
/// first output's copy: that output starts at 0, 0).
fn zone(s: &Session, name: &str) -> Option<(f64, f64)> {
    let (_, out) = said(s, &s.bin.scaena, &["--say", "vitreus", "describe json"]);
    let parts: Value = serde_json::from_str(&out).ok()?;
    fn walk<'a>(nodes: &'a Value, name: &str) -> Option<&'a Value> {
        for n in nodes.as_array()? {
            if n["name"].as_str().and_then(|x| x.split('#').next()) == Some(name)
                && n["role"] != "text"
            {
                return Some(n);
            }
            if let Some(found) = walk(&n["children"], name) {
                return Some(found);
            }
        }
        None
    }
    let node = parts
        .as_array()?
        .iter()
        .find_map(|p| walk(&p["nodes"], name))?;
    let b: Vec<f64> = node["box"]
        .as_array()?
        .iter()
        .filter_map(Value::as_f64)
        .collect();
    (b.len() == 4).then(|| (b[0] + b[2] / 2.0, b[1] + b[3] / 2.0))
}

#[test]
fn vitreus_log_out_ends_the_session() {
    let Some(package) = std::env::var_os("VICTI_LOOK_VITREUS")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
    else {
        skip(
            "a shell look's log out",
            "VICTI_LOOK_VITREUS is not set to a look package",
        );
        return;
    };
    let (Some(look), Some(hypr)) = (
        std::env::var_os("VICTI_LOOK")
            .map(PathBuf::from)
            .filter(|p| p.is_file()),
        std::env::var_os("VICTI_HYPR")
            .map(PathBuf::from)
            .filter(|p| p.is_file()),
    ) else {
        skip(
            "a shell look's log out",
            "VICTI_LOOK (victi-look) or VICTI_HYPR (victi-hypr) is not set to a file",
        );
        return;
    };
    let bin = victi_scenarios::Binaries::from_env();
    let out = output_dir("look-log-out");
    // The compat folder (scaena's `pleamar` name, victi-hypr as `hyprctl`)
    // and victi-hypr itself on the session's PATH, as installed.
    let compat = out.join("compat-bin");
    let _ = std::fs::remove_dir_all(&compat);
    std::fs::create_dir_all(&compat).unwrap();
    std::os::unix::fs::symlink(&bin.scaena, compat.join("pleamar")).unwrap();
    std::os::unix::fs::symlink(&hypr, compat.join("hyprctl")).unwrap();
    let tools = out.join("tools-bin");
    let _ = std::fs::remove_dir_all(&tools);
    std::fs::create_dir_all(&tools).unwrap();
    std::os::unix::fs::symlink(&hypr, tools.join("victi-hypr")).unwrap();
    // The look's logic asks `victi-shell msg session …`: this build's.
    std::os::unix::fs::symlink(&bin.shell, tools.join("victi-shell")).unwrap();
    let compat_s = compat.to_str().unwrap().to_owned();
    let mut s = Session::start_with(
        "look-log-out",
        &out,
        Options {
            only: Some("limen,metator,shell"),
            metator_toml: None,
            outputs: Some(
                "1920x1080+0+0:name=HEADLESS-1:make=Victi:model=Scenario:serial=1,\
                 1920x1080+1920+0:name=HEADLESS-2:make=Victi:model=Scenario:serial=2",
            ),
            lock_idle_after: None,
            xwayland: false,
            bus: false,
            files: &[],
            args: &[],
            env: &[("VICTI_LOOK_TRIAL", "20"), ("SCAENA_COMPAT_BIN", &compat_s)],
            path_first: &[tools.as_path()],
            own_home: true,
        },
    );
    s.wait_for("VictiDE's bar", |st| {
        st["layers"].as_array().is_some_and(|l| {
            l.iter()
                .any(|l| l["namespace"] == "victi-bar-HEADLESS-1" && l["mapped"] == true)
        })
    });

    // Installed and applied, its trial over.
    // A shell look: a program, said so a second time (`--program`).
    let (ok, text) = said(
        &s,
        &look,
        &["install", package.to_str().unwrap(), "--yes", "--program"],
    );
    assert!(ok, "victi-look install: {text}");
    let (ok, text) = said(&s, &bin.shell, &["msg", "look", "apply", "vitreus"]);
    assert!(ok, "msg look apply vitreus: {text}");
    until(
        &s,
        "Vitreus applied after its trial",
        Duration::from_secs(300),
        || {
            let out = s.run(bin.shell.to_str().unwrap(), &["msg", "look", "status"]);
            serde_json::from_slice::<Value>(&out.stdout)
                .is_ok_and(|v| v["id"] == "vitreus" && v["state"] == "applied")
        },
    );
    let rt = format!("XDG_RUNTIME_DIR={}", s.runtime_dir().display());
    let token_procs = || -> usize {
        // The look's processes: they carry its token.
        std::fs::read_dir("/proc")
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| {
                std::fs::read(e.path().join("environ")).is_ok_and(|env| {
                    let mut ours = false;
                    let mut look = false;
                    for v in env.split(|b| *b == 0) {
                        ours |= v == rt.as_bytes();
                        look |= v.starts_with(b"VICTI_LOOK_TOKEN=");
                    }
                    ours && look
                })
            })
            .count()
    };
    assert!(token_procs() > 0, "the look's processes carry its token");
    std::thread::sleep(Duration::from_secs(3));
    s.snapshot("01-vitreus");

    // Its Power window, from VictiDE's Super+Escape, on the first output.
    s.debug("pointer 960 540");
    until(
        &s,
        "Vitreus's scene to answer",
        Duration::from_secs(60),
        || !vget(&s, "panel").is_empty(),
    );
    s.chord(&[key::LEFTMETA], key::ESC);
    until(
        &s,
        "Super+Escape to open Vitreus's Power window",
        Duration::from_secs(20),
        || vget(&s, "panel") == "controls" && vget(&s, "panel_sub") == "powview",
    );
    std::thread::sleep(Duration::from_millis(1600));
    s.snapshot("02-power-window");
    let Some((x, y)) = zone(&s, "pw_t2") else {
        s.fail("Vitreus's Log out tile is not drawn");
    };
    // On the output of the copy that shows the panel.
    let copy = vget(&s, "panel_scr");
    let on = vget(
        &s,
        &format!("screen.{}.name", copy.parse::<f64>().unwrap_or(0.0) as i64),
    );
    let x = if on == "HEADLESS-2" { x + 1920.0 } else { x };
    let under = s.debug(&format!("under {x} {y}"));
    assert!(
        under["under"]["layer"].is_number(),
        "the Log out tile is on a surface of the look's, nothing in front of it: {under}"
    );

    // Held for a second (it acts once held for 0.7 s).
    s.debug(&format!("pointer {x} {y}"));
    std::thread::sleep(Duration::from_millis(200));
    s.debug(&format!("button {BTN_LEFT} press"));
    std::thread::sleep(Duration::from_millis(500));
    s.snapshot("03-log-out-held");
    std::thread::sleep(Duration::from_millis(500));
    s.debug(&format!("button {BTN_LEFT} release"));

    // The session ends: every part stopped, the launcher's status 0.
    let status = s.wait_exit();
    let log = s.log();
    assert!(
        status.success(),
        "the launcher ends with status 0 after a log out ({status}); its log:\n{}",
        victi_scenarios::tail(&out.join("session.log"), 40)
    );
    assert!(
        log.contains("logout asked for (now)"),
        "the shell says it was asked to log out at once"
    );
    s.assert_nothing_left();
    assert_eq!(token_procs(), 0, "nothing of the look is left");
}
