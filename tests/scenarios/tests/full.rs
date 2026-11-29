//! The whole session, headless: `victi-session` starts every part it is
//! given (limen, metator, the shell, the lock daemon, the portal); windows
//! open and tile; workspaces change through metator's socket; the bar has
//! the compositor's glass; the lock engages and lets the session back;
//! metator and the shell's supervisor are killed and come back with the
//! windows where they were; SIGTERM ends everything.
//!
//! What the parts on main cannot do yet is skipped with a line saying why
//! (`skipped: ...` on stderr), so the scenario runs today and checks more
//! as the parts grow.

use serde_json::Value;
use victi_scenarios::{Image, Options, Session, TEST_PASSWORD, focused, output_dir, rect, window};

const METATOR_TOML: &str = "\
version = 1
mode = \"tiling\"
[columns]
default_width = 0.5
gap = 8.0
outer_gap = 8.0
";

const BAR_HEIGHT: i32 = 40;
const USABLE: [i32; 4] = [0, BAR_HEIGHT, 1280, 720 - BAR_HEIGHT];

const RED: (&str, [u8; 3]) = ("c03030", [0xc0, 0x30, 0x30]);
const GREEN: (&str, [u8; 3]) = ("30c030", [0x30, 0xc0, 0x30]);
const BLUE: (&str, [u8; 3]) = ("3030c0", [0x30, 0x30, 0xc0]);

/// Column `column` of the scrolling layout (as in `slice.rs`).
fn tile(column: i32) -> [i32; 4] {
    let (gap, outer) = (8, 8);
    let inner_x = USABLE[0] + outer - gap / 2;
    let inner_w = USABLE[2] - 2 * (outer - gap / 2);
    let width = inner_w / 2;
    [
        inner_x + column * width + gap / 2,
        USABLE[1] + outer,
        width - gap,
        USABLE[3] - 2 * outer,
    ]
}

fn skip(what: &str, why: &str) {
    eprintln!("skipped: {what}: {why}");
}

fn bar(state: &Value) -> Option<&Value> {
    state["layers"]
        .as_array()?
        .iter()
        .find(|l| l["namespace"] == "victi-bar" && l["mapped"] == true)
}

/// The bar is there, reserves its height and has compositor glass across it.
fn bar_ready(state: &Value) -> bool {
    bar(state).is_some_and(|b| {
        b["exclusive_zone"] == BAR_HEIGHT
            && rect(&b["rect"]) == [0, 0, 1280, BAR_HEIGHT]
            && b["glass"].as_array().is_some_and(|g| {
                g.iter().any(|r| {
                    let x = r["rect"][0].as_f64().unwrap_or(f64::NAN);
                    let w = r["rect"][2].as_f64().unwrap_or(f64::NAN);
                    x <= 1.0 && x + w >= 1279.0
                })
            })
    }) && rect(&state["output"]["usable_area"]) == USABLE
}

/// In the picture: the glass's lit rim along the top of the bar.
fn assert_bar_picture(image: &Image) {
    for x in [20, 640, 1260] {
        let luma = image.luma(x, 0);
        assert!(
            luma > 100.0,
            "no lit rim at ({x}, 0): luma {luma:.0} ({})",
            image.path.display()
        );
    }
}

fn not_color(image: &Image, x: i32, y: i32, color: [u8; 3], what: &str) {
    let px = image.pixel(x, y);
    assert!(
        px.iter().zip(color).any(|(a, b)| a.abs_diff(b) > 40),
        "{what}: ({x}, {y}) of {} is {px:?}",
        image.path.display()
    );
}

fn at(state: &Value, app_id: &str, r: [i32; 4], visible: bool) -> bool {
    window(state, app_id).is_some_and(|w| rect(&w["rect"]) == r && w["visible"] == visible)
}

/// The index of the workspace metator shows on the (only) output.
fn active_workspace(reply: &Value) -> i64 {
    reply["state"]["outputs"][0]["workspaces"]
        .as_array()
        .and_then(|ws| ws.iter().find(|w| w["active"] == true))
        .and_then(|w| w["index"].as_i64())
        .unwrap_or(-1)
}

const PORTAL_NAME: &str = "org.freedesktop.impl.portal.desktop.victi";

/// `%20` and the like in a file URI's path.
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(b) = s
                .get(i + 1..i + 3)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(b);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Whether a program is on PATH.
fn which(program: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|d| d.join(program).is_file()))
}

fn centre(r: [i32; 4]) -> (i32, i32) {
    (r[0] + r[2] / 2, r[1] + r[3] / 2)
}

#[test]
fn full_session() {
    let out = output_dir("full");
    let mut s = Session::start_with(
        "full",
        &out,
        Options {
            only: None,
            metator_toml: METATOR_TOML,
            lock_idle_after: 3600,
            xwayland: true,
            bus: true,
        },
    );

    // 1. The parts, in order.
    let have_lock = s.bin.lock.is_some();
    let portal = match (&s.bin.portal, s.bus_address()) {
        (None, _) => {
            skip("the portal", "VICTI_PORTAL is not set");
            false
        }
        (Some(_), None) => {
            skip(
                "the portal",
                "no dbus-daemon and pipewire to give it a private bus",
            );
            false
        }
        (Some(_), Some(_)) => true,
    };
    s.wait_log("the last part", |l| {
        (if portal {
            l.contains("started victi-portal")
        } else {
            l.contains("victi-portal")
        }) && (!have_lock || l.contains("started victi-lock"))
    });
    let names: Vec<String> = s.started().into_iter().map(|(n, _)| n).collect();
    let mut expected = vec!["limen", "metator", "victi-shell"];
    if have_lock {
        expected.push("victi-lock");
    } else {
        skip(
            "the lock daemon",
            "VICTI_LOCK is not set (victi-lock built with --features test-auth)",
        );
    }
    if portal {
        expected.push("victi-portal");
    }
    assert_eq!(names, expected, "start order");
    let log = s.log();
    assert!(
        log.contains("metator is ready"),
        "the shell waited for metator"
    );
    // limen serves X11 and the launcher took the display it printed.
    let x_display = log
        .lines()
        .find_map(|l| l.split("limen serves X clients on DISPLAY=").nth(1))
        .map(|d| d.trim().to_string());

    // 2. The bar, with the compositor's glass.
    let state = s.wait_for("the bar with compositor glass", bar_ready);
    let deadline = std::time::Instant::now() + victi_scenarios::TIMEOUT;
    loop {
        let image = s.snapshot("01-bar");
        if (0..3).all(|i| image.luma([20, 640, 1260][i], 0) > 100.0) {
            break;
        }
        if std::time::Instant::now() > deadline {
            assert_bar_picture(&image);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let bar_id = bar(&state).unwrap()["id"].clone();

    // 3. Windows open and tile.
    s.open_window("a", RED.0);
    s.open_window("b", GREEN.0);
    let state = s.wait_for("two columns", |st| {
        at(st, "a", tile(0), true)
            && at(st, "b", tile(1), true)
            && focused(st).as_deref() == Some("b")
    });
    let image = s.snapshot("02-two-windows");
    image.assert_filled(tile(0), RED.1, "window a");
    image.assert_filled(tile(1), GREEN.1, "window b");
    assert_bar_picture(&image);
    let frames = state["windows"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["decorations"].as_array().is_some_and(|d| !d.is_empty()));
    if !frames {
        skip(
            "window frames",
            "metator on main draws none (metator and victi-shell branch frames)",
        );
    }

    // 4. Another workspace through metator's socket, a window there, and back.
    assert_eq!(active_workspace(&s.metator(&["state"])), 1);
    s.metator(&["action", "focus-workspace", "2"]);
    s.wait_for("workspace 2 shown", |st| {
        at(st, "a", tile(0), false) && at(st, "b", tile(1), false)
    });
    assert_eq!(active_workspace(&s.metator(&["state"])), 2);
    s.open_window("c", BLUE.0);
    s.wait_for("c on workspace 2", |st| {
        at(st, "c", tile(0), true) && focused(st).as_deref() == Some("c")
    });
    let image = s.snapshot("03-workspace-2");
    image.assert_filled(tile(0), BLUE.1, "window c");
    let reply = s.metator(&["state"]);
    assert_eq!(reply["state"]["focus"]["app_id"], "c");
    assert_eq!(reply["state"]["focus"]["workspace"], 2);
    s.metator(&["action", "focus-workspace", "1"]);
    s.wait_for("workspace 1 again", |st| {
        at(st, "a", tile(0), true)
            && at(st, "b", tile(1), true)
            && window(st, "c").is_some_and(|w| w["visible"] == false)
    });
    let image = s.snapshot("04-workspace-1");
    image.assert_filled(tile(0), RED.1, "window a");
    image.assert_filled(tile(1), GREEN.1, "window b");
    assert_eq!(active_workspace(&s.metator(&["state"])), 1);

    // 5. The lock engages (as a key binding would start it) and lets the session back.
    let lock_state = s.state()["lock"].clone();
    match (&s.bin.lock, lock_state.is_object()) {
        (None, _) => skip("locking", "VICTI_LOCK is not set"),
        (Some(_), false) => skip(
            "locking",
            "this limen has no session lock (no `lock` in its state)",
        ),
        (Some(lock), true) => {
            let lock = lock.clone();
            let scene = s.bin.scenes.join("lock/lock.scn");
            let scene = scene.to_string_lossy().into_owned();
            let mut child =
                s.spawn_client(&lock, &["--lock-now", "--scene", &scene], "lock-now.log");
            // Keys reach a lock surface once it shows a buffer: wait for the
            // lock's first frame before typing.
            let lock_log = s.out.join("lock-now.log");
            let deadline = std::time::Instant::now() + victi_scenarios::TIMEOUT;
            while !std::fs::read_to_string(&lock_log)
                .unwrap_or_default()
                .contains("first frame")
            {
                assert!(
                    std::time::Instant::now() < deadline,
                    "the lock never drew a frame"
                );
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            // (The frame is committed a moment after scaena says it is drawn.)
            std::thread::sleep(std::time::Duration::from_millis(300));
            s.wait_for("the lock", |st| {
                st["lock"]["locked"] == true
                    && st["lock"]["confirmed"] == true
                    && st["lock"]["surfaces"]
                        .as_array()
                        .is_some_and(|a| !a.is_empty())
            });
            let image = s.snapshot("05-locked");
            for (id, r, color) in [("a", tile(0), RED.1), ("b", tile(1), GREEN.1)] {
                let (x, y) = centre(r);
                not_color(&image, x, y, color, &format!("window {id} under the lock"));
            }
            s.type_line(TEST_PASSWORD);
            s.wait_for("the unlock", |st| st["lock"]["locked"] == false);
            let status = child.wait().expect("waiting for victi-lock");
            assert!(
                status.success(),
                "victi-lock --lock-now ended with {status}"
            );
            let state = s.wait_for("the session back", |st| {
                at(st, "a", tile(0), true) && at(st, "b", tile(1), true) && bar_ready(st)
            });
            assert_eq!(
                focused(&state).as_deref(),
                Some("b"),
                "focus after the unlock"
            );
            let image = s.snapshot("06-unlocked");
            image.assert_filled(tile(0), RED.1, "window a after the unlock");
            image.assert_filled(tile(1), GREEN.1, "window b after the unlock");
            assert_bar_picture(&image);
        }
    }

    // 6. metator killed: the launcher starts it again, the session goes on,
    // the windows stay where they are.
    let old = s.kill_part("metator");
    s.wait_log("metator started again", |l| {
        l.contains("metator exited (signal 9)")
            && victi_scenarios::started_in(l)
                .iter()
                .filter(|(n, _)| n == "metator")
                .count()
                == 2
    });
    assert_ne!(s.pid_of("metator"), old);
    let state = s.wait_for("the new metator bound, windows in place", |st| {
        st["wm"]["bound"] == true && at(st, "a", tile(0), true) && at(st, "b", tile(1), true)
    });
    assert_eq!(focused(&state).as_deref(), Some("b"), "focus taken over");
    let image = s.snapshot("07-metator-restarted");
    image.assert_filled(tile(0), RED.1, "window a after the restart");
    image.assert_filled(tile(1), GREEN.1, "window b after the restart");
    // A restarted metator learns where windows are, not which workspace they
    // were on (metator's docs/architecture.md): c comes to the shown one.
    if let Some(c) = window(&state, "c") {
        eprintln!(
            "note: after the restart c is at {:?}, visible {} (it was on workspace 2)",
            rect(&c["rect"]),
            c["visible"]
        );
    } else {
        panic!("window c is gone after the metator restart");
    }
    // The new metator answers on the same socket.
    assert_eq!(active_workspace(&s.metator(&["state"])), 1);

    // 7. The shell's supervisor killed: it comes back with a new bar.
    let old = s.kill_part("victi-shell");
    s.wait_log("the shell started again", |l| {
        victi_scenarios::started_in(l)
            .iter()
            .filter(|(n, _)| n == "victi-shell")
            .count()
            == 2
    });
    assert_ne!(s.pid_of("victi-shell"), old);
    let state = s.wait_for("a new bar", |st| {
        bar_ready(st) && bar(st).is_some_and(|b| b["id"] != bar_id)
    });
    assert_eq!(
        state["layers"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| l["namespace"] == "victi-bar")
            .count(),
        1,
        "one bar, the old one gone"
    );
    let deadline = std::time::Instant::now() + victi_scenarios::TIMEOUT;
    let image = loop {
        let image = s.snapshot("08-shell-restarted");
        if image.luma(640, 0) > 100.0 || std::time::Instant::now() > deadline {
            break image;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    assert_bar_picture(&image);
    image.assert_filled(tile(0), RED.1, "window a after the shell restart");
    assert!(s.state()["wm"]["bound"] == true);

    // 8. The portal: a screenshot through the session's victi-portal (on
    // its private bus) is what limen shows.
    if portal {
        let address = s.bus_address().unwrap();
        let bus = format!("--address={address}");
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
                    PORTAL_NAME,
                ],
            );
            if String::from_utf8_lossy(&owner.stdout).trim() == "b true" {
                break;
            }
            if std::time::Instant::now() > deadline {
                s.fail("victi-portal never took its bus name");
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let reply = s.run(
            "busctl",
            &[
                &bus,
                "call",
                PORTAL_NAME,
                "/org/freedesktop/portal/desktop",
                "org.freedesktop.impl.portal.Screenshot",
                "Screenshot",
                "ossa{sv}",
                "/org/freedesktop/portal/desktop/request/1_1/scenario",
                "victi-scenario",
                "",
                "0",
            ],
        );
        let text = String::from_utf8_lossy(&reply.stdout).into_owned();
        assert!(
            reply.status.success(),
            "Screenshot failed: {text}{}",
            String::from_utf8_lossy(&reply.stderr)
        );
        // ua{sv} 0 1 "uri" s "file:///..."
        let uri = text
            .split('"')
            .nth(3)
            .unwrap_or_else(|| panic!("no uri in {text:?}"));
        assert!(
            text.starts_with("ua{sv} 0 "),
            "the portal answered {text:?}"
        );
        let path = percent_decode(uri.strip_prefix("file://").expect("a file URI"));
        let kept = s.out.join("09-portal-screenshot.png");
        std::fs::copy(&path, &kept).expect("the screenshot file");
        let shot = Image::load(&kept);
        assert_eq!(
            (shot.width, shot.height),
            (1280, 720),
            "the screenshot's size"
        );
        shot.assert_filled(tile(0), RED.1, "window a in the portal's screenshot");
        shot.assert_filled(tile(1), GREEN.1, "window b in the portal's screenshot");
        assert_bar_picture(&shot);
        assert!(
            !s.log().contains("victi-portal exited"),
            "the portal kept running"
        );
    }

    // 9. X11 through limen: an X program on the display the launcher was told.
    match (&x_display, which("xmessage")) {
        (None, _) => skip(
            "X11 clients",
            "limen printed no DISPLAY (is xwayland-satellite installed?)",
        ),
        (Some(_), false) => skip("X11 clients", "xmessage is not installed"),
        (Some(display), true) => {
            let display = display.clone();
            s.open_x_window(
                &display,
                "xmessage",
                "xmessage",
                &["-center", "X11 through limen"],
            );
            let state = s.wait_for("the X window", |st| {
                st["windows"].as_array().is_some_and(|ws| {
                    ws.iter().any(|w| {
                        let id = format!("{} {}", w["app_id"], w["title"]).to_lowercase();
                        id.contains("xmessage") && w["visible"] == true
                    })
                })
            });
            let w = state["windows"]
                .as_array()
                .unwrap()
                .iter()
                .find(|w| {
                    format!("{} {}", w["app_id"], w["title"])
                        .to_lowercase()
                        .contains("xmessage")
                })
                .unwrap();
            eprintln!(
                "note: the X window is {} at {:?}",
                w["app_id"],
                rect(&w["rect"])
            );
            assert_eq!(
                focused(&state).as_deref(),
                w["app_id"].as_str(),
                "the new X window has focus"
            );
            s.snapshot("10-x11");
        }
    }

    // 10. SIGTERM to the launcher: everything goes, nothing is left.
    s.stop();
}

/// The launcher's lock rule with the real victi-lock: the daemon locks on
/// idle, is killed holding the lock, the session stays locked, the launcher
/// starts `victi-lock --lock-now`, which takes the lock over; the password
/// unlocks and the daemon is started again.
#[test]
fn lock_take_over() {
    let probe = victi_scenarios::Binaries::from_env();
    if probe.lock.is_none() {
        skip(
            "lock take-over",
            "VICTI_LOCK is not set (victi-lock built with --features test-auth)",
        );
        return;
    }
    let out = output_dir("lock");
    let mut s = Session::start_with(
        "lock",
        &out,
        Options {
            only: Some("limen,metator,lock"),
            metator_toml: METATOR_TOML,
            lock_idle_after: 2,
            xwayland: false,
            bus: false,
        },
    );
    if !s.state()["lock"].is_object() {
        skip(
            "lock take-over",
            "this limen has no session lock (no `lock` in its state)",
        );
        s.stop();
        return;
    }
    // Without the bar the columns take the whole height.
    let full = [8, 8, 628, 704];
    s.open_window("a", RED.0);
    s.wait_for("a placed", |st| {
        window(st, "a").is_some_and(|w| rect(&w["rect"]) == full)
    });

    // Idle: the daemon locks.
    s.wait_for("the idle lock", |st| {
        st["lock"]["locked"] == true && st["lock"]["confirmed"] == true
    });
    s.wait_log("the daemon's word", |l| l.contains("victi-lock: locked"));
    let image = s.snapshot("01-idle-locked");
    not_color(&image, 320, 360, RED.1, "window a under the lock");

    // The daemon dies holding the lock: the session stays locked and a
    // new lock program takes it over.
    let daemon = s.kill_part("victi-lock");
    s.wait_log("the take-over", |l| {
        l.contains("died holding the lock") && l.contains("started victi-lock --lock-now")
    });
    let state = s.wait_for("the lock taken over", |st| {
        st["lock"]["locked"] == true
            && st["lock"]["client"] == true
            && st["lock"]["takeovers"].as_u64().unwrap_or(0) >= 1
            && st["lock"]["surfaces"]
                .as_array()
                .is_some_and(|a| !a.is_empty())
    });
    assert_ne!(s.pid_of("victi-lock --lock-now"), daemon);
    // Keys reach a lock surface once it shows a buffer: wait for the new
    // lock's first frame (the daemon drew one before) before typing.
    s.wait_log("the take-over's first frame", |l| {
        l.split("started victi-lock --lock-now")
            .nth(1)
            .is_some_and(|after| after.contains("first frame"))
    });
    std::thread::sleep(std::time::Duration::from_millis(300));
    let image = s.snapshot("02-taken-over");
    not_color(&image, 320, 360, RED.1, "window a after the take-over");
    assert_eq!(state["lock"]["confirmed"], true);

    // A wrong password is refused; the right one unlocks.
    s.type_line("wrong");
    s.wait_log("the refusal", |l| l.contains("victi-lock: failed 1"));
    assert_eq!(s.state()["lock"]["locked"], true);
    s.type_line(TEST_PASSWORD);
    s.wait_log("the daemon again", |l| {
        l.contains("taken over and released")
            && victi_scenarios::started_in(l)
                .iter()
                .filter(|(n, _)| n == "victi-lock")
                .count()
                == 2
    });
    // The new daemon may lock again after two idle seconds: look at once.
    let state = s.state();
    if state["lock"]["locked"] == false {
        let image = s.snapshot("03-unlocked");
        image.assert_filled(full, RED.1, "window a after the unlock");
    } else {
        eprintln!("note: the new daemon locked again before the picture (idle 2 s)");
    }
    s.stop();
}
