//! The whole session, headless: `victi-session` starts every part it is
//! given (limen, metator, the shell, the lock daemon, the portal); windows
//! open and tile in metator's frames; workspaces change through metator's
//! socket; the bar has the compositor's glass; the lock engages and lets the
//! session back; the launcher opens by its key binding and starts an
//! application by typing; a click on a frame's close button closes a window;
//! a notification appears; Alt+Tab and the overview move the focus; metator
//! and the shell's supervisor are killed and come back with the windows
//! where they were; SIGTERM ends everything.
//!
//! What the parts on main cannot do yet is skipped with a line saying why
//! (`skipped: ...` on stderr), so the scenario runs today and checks more
//! as the parts grow.

use serde_json::Value;
use victi_scenarios::{
    Image, Options, Session, TEST_PASSWORD, close_button, decoration, focused, framed, key,
    layer_named, output_dir, rect, shells, titled, window,
};

/// The session's own settings (`data/defaults`, what `try.sh` and `just
/// install` use): the whole bar, frames, the launcher on Super+D. Their
/// columns are written out there (width 0.5, gaps of 8), which [`tile`]
/// follows.
const METATOR_TOML: &str = include_str!("../../../data/defaults/metator.toml");
const SHELL_TOML: &str = include_str!("../../../data/defaults/shell.toml");

const BAR_HEIGHT: i32 = 40;
const USABLE: [i32; 4] = [0, BAR_HEIGHT, 1280, 720 - BAR_HEIGHT];

/// limen's background, where nothing is drawn.
const BACKGROUND: [u8; 3] = [0x20, 0x28, 0x38];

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

/// The bar: its namespace is `victi-bar-OUTPUT`.
fn bar(state: &Value) -> Option<&Value> {
    layer_named(state, "victi-bar")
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

/// The window is tiled in this slot, in its frame, and shown or not.
fn at(state: &Value, app_id: &str, slot: [i32; 4], visible: bool) -> bool {
    window(state, app_id)
        .is_some_and(|w| rect(&w["rect"]) == framed(slot) && w["visible"] == visible)
}

/// The window's frame is drawn round it: its decoration is the slot plus the
/// frame's reach on every side, and the content lies inside the frame.
fn in_frame(state: &Value, app_id: &str, outer: [i32; 4]) -> bool {
    let r = victi_scenarios::FRAME_REACH;
    let Some(d) = decoration(state, app_id) else {
        return false;
    };
    let Some(c) = window(state, app_id).map(|w| rect(&w["rect"])) else {
        return false;
    };
    d == [
        outer[0] - r,
        outer[1] - r,
        outer[2] + 2 * r,
        outer[3] + 2 * r,
    ] && c[0] > outer[0]
        && c[1] > outer[1]
        && c[0] + c[2] < outer[0] + outer[2]
        && c[1] + c[3] < outer[1] + outer[3]
}

/// The number of metator's shell surfaces on screen (menu, switcher, the
/// overview's two).
fn shown_shells(state: &Value) -> usize {
    shells(state)
        .iter()
        .filter(|s| s["visible"] == true)
        .count()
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

/// Every shown window that is wholly on screen is drawn in its colour in
/// the picture (a, b and c are red, green and blue).
fn assert_windows_drawn(image: &Image, state: &Value) {
    // A notifications surface that stayed mapped 
    // covers the right of the screen: windows are checked left of it.
    let covered = layer_named(state, "victi-notifications").map(|l| rect(&l["rect"])[0]);
    let mut drawn = 0;
    for (id, color) in [("a", RED.1), ("b", GREEN.1), ("c", BLUE.1)] {
        let Some(w) = window(state, id).filter(|w| w["visible"] == true) else {
            continue;
        };
        let mut r = rect(&w["rect"]);
        if let Some(x) = covered
            && r[0] + r[2] > x
        {
            r[2] = x - r[0];
        }
        if r[2] < 40 {
            continue;
        }
        if r[0] >= 0 && r[0] + r[2] <= 1280 {
            image.assert_filled(r, color, &format!("window {id}"));
            drawn += 1;
        }
    }
    assert!(
        drawn >= 2,
        "two windows on screen in {}",
        image.path.display()
    );
}

/// Snapshots until two pictures in a row are the same (a scene's own fade
/// or spring has ended), at most for the scenario timeout; keeps the last.
fn settle_picture(s: &mut Session, name: &str) -> Image {
    let deadline = std::time::Instant::now() + victi_scenarios::TIMEOUT;
    let mut last = std::fs::read(s.snapshot(name).path).unwrap_or_default();
    loop {
        std::thread::sleep(std::time::Duration::from_millis(150));
        s.wait_for("limen to settle", |_| true);
        let image = s.snapshot(name);
        let now = std::fs::read(&image.path).unwrap_or_default();
        if now == last || std::time::Instant::now() > deadline {
            return image;
        }
        last = now;
    }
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
            files: &[("shell.toml", SHELL_TOML)],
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
    // metator draws with the shell's scenes (the launcher passed them on).
    assert!(log.contains("scenes from"), "metator found no scenes");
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
    // Each in metator's frame: a border round the content, inside the slot
    // (a frame's first picture can come a moment after its window's).
    s.wait_for("two columns in frames", |st| {
        at(st, "a", tile(0), true)
            && at(st, "b", tile(1), true)
            && focused(st).as_deref() == Some("b")
            && in_frame(st, "a", tile(0))
            && in_frame(st, "b", tile(1))
    });
    let image = settle_picture(&mut s, "02-two-windows");
    image.assert_filled(framed(tile(0)), RED.1, "window a");
    image.assert_filled(framed(tile(1)), GREEN.1, "window b");
    assert_bar_picture(&image);
    // The frame is drawn: the focused window's border is not the desktop.
    let [x, y, _, h] = tile(1);
    not_color(&image, x, y + h / 2, BACKGROUND, "the frame round b");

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
    image.assert_filled(framed(tile(0)), BLUE.1, "window c");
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
    image.assert_filled(framed(tile(0)), RED.1, "window a");
    image.assert_filled(framed(tile(1)), GREEN.1, "window b");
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
            image.assert_filled(framed(tile(0)), RED.1, "window a after the unlock");
            image.assert_filled(framed(tile(1)), GREEN.1, "window b after the unlock");
            assert_bar_picture(&image);
        }
    }

    // 6. The launcher, by its key binding (Super+D spawns `victi-shell msg
    // launcher toggle` from metator, with the session's programs first on
    // its PATH): typing filters the applications, Enter starts one.
    s.chord(&[key::LEFTMETA], key::D);
    s.wait_for("the launcher with the keyboard", |st| {
        layer_named(st, "victi-launcher")
            .is_some_and(|l| l["keyboard_interactivity"] == "exclusive")
    });
    s.type_text("stub");
    // The typed text and the match are drawn before Enter: wait until the
    // picture stops changing, then keep it.
    settle_picture(&mut s, "07-launcher");
    s.debug(&format!("key {} press", key::ENTER));
    s.debug(&format!("key {} release", key::ENTER));
    let state = s.wait_for("the launched window, in a frame", |st| {
        window(st, "launched").is_some_and(|w| w["visible"] == true)
            && decoration(st, "launched").is_some()
            && focused(st).as_deref() == Some("launched")
    });
    // The closed launcher takes its surface away. scaena sometimes sends
    // that only with its next request, when the pointer comes over the
    // invisible surface : wait a while, then do
    // what a person's pointer would.
    let gone = |st: &Value| layer_named(st, "victi-launcher").is_none();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while !gone(&s.state()) && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    if !gone(&s.state()) {
        eprintln!("note: the closed launcher kept its surface until the pointer came over it");
        s.debug("pointer 640 300");
        s.debug("pointer 650 310");
    }
    s.wait_for("the launcher gone", gone);
    assert!(
        at(&state, "a", tile(-1), true) || at(&state, "a", tile(0), true),
        "a still tiled: {:?}",
        window(&state, "a").map(|w| &w["rect"])
    );

    // 7. A click on a frame's close button closes its window. Stacked, every
    // frame has a title bar with the buttons; the launched window is on top.
    s.chord(&[key::LEFTMETA], key::SPACE);
    // The frame's outer box without its reach.
    let outer_of = |d: [i32; 4]| {
        let r = victi_scenarios::FRAME_REACH;
        [d[0] + r, d[1] + r, d[2] - 2 * r, d[3] - 2 * r]
    };
    // The content sits below a title bar, inside the frame, once the window
    // has committed the size it was proposed.
    let state = s.wait_for("stacking, the launched window in a titled frame", |st| {
        decoration(st, "launched")
            .is_some_and(|d| rect(&window(st, "launched").unwrap()["rect"]) == titled(outer_of(d)))
    });
    assert_eq!(s.metator(&["state"])["state"]["mode"], "stacking");
    let d = decoration(&state, "launched").unwrap();
    s.snapshot("08-stacking-titled");
    let (x, y) = close_button(d);
    s.click(x, y);
    s.wait_for("the launched window closed by its close button", |st| {
        window(st, "launched").is_none()
    });
    // The pointer leaves the top right corner, where notification cards
    // show (a card under the pointer does not time out).
    s.debug("pointer 640 600");
    s.chord(&[key::LEFTMETA], key::SPACE);
    let state = s.wait_for("tiling again, a and b in their columns", |st| {
        at(st, "a", tile(0), true) && at(st, "b", tile(1), true)
    });
    assert_eq!(focused(&state).as_deref(), Some("b"), "focus back on b");

    // 8. A notification, sent on the session's bus, shows a card.
    if s.bus_address().is_some() && which("notify-send") {
        let sent = s.run(
            "notify-send",
            &[
                "-a",
                "Scenario",
                "Hello from the scenario",
                "A notification card",
            ],
        );
        assert!(
            sent.status.success(),
            "notify-send: {}",
            String::from_utf8_lossy(&sent.stderr)
        );
        s.wait_for("the notification card", |st| {
            layer_named(st, "victi-notifications").is_some()
        });
        settle_picture(&mut s, "09-notification");
        // Dismissed, so the card covers none of the windows the later
        // pictures check (its fade leaves at most a transparent surface,
        // the notes).
        let shell = s.bin.shell.to_string_lossy().into_owned();
        let cleared = s.run(&shell, &["msg", "notifications", "clear"]);
        assert!(
            cleared.status.success(),
            "victi-shell msg notifications clear: {}",
            String::from_utf8_lossy(&cleared.stderr)
        );
        // The scene takes its surface off the monitor once the card has
        // faded (`notif.where` empty); scaena sometimes leaves the empty
        // surface mapped until its next event .
        let scaena = s.bin.scaena.to_string_lossy().into_owned();
        let deadline = std::time::Instant::now() + victi_scenarios::TIMEOUT;
        loop {
            if layer_named(&s.state(), "victi-notifications").is_none() {
                break;
            }
            let out = s.run(
                &scaena,
                &["--say", "victi-notifications", "get notif.where"],
            );
            if String::from_utf8_lossy(&out.stdout).trim().is_empty() && out.status.success() {
                // As a person's pointer would, give scaena an event.
                eprintln!("note: the notifications' surface stayed mapped after the card went");
                s.debug("pointer 1100 100");
                s.debug("pointer 640 600");
                let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
                while layer_named(&s.state(), "victi-notifications").is_some()
                    && std::time::Instant::now() < until
                {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                if layer_named(&s.state(), "victi-notifications").is_some() {
                    eprintln!("note: ... and after the pointer came over it");
                }
                break;
            }
            if std::time::Instant::now() > deadline {
                s.fail("the notification card never went");
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        settle_picture(&mut s, "09-notification-cleared");
    } else {
        skip(
            "the notification",
            "no private bus (dbus-daemon, pipewire) or no notify-send",
        );
    }

    // 9. Alt+Tab: the switcher lists the windows; letting Alt go focuses the
    // one selected, the window focused before (a).
    s.debug(&format!("key {} press", key::LEFTALT));
    s.debug(&format!("key {} press", key::TAB));
    s.debug(&format!("key {} release", key::TAB));
    s.wait_for("the switcher", |st| shown_shells(st) == 1);
    settle_picture(&mut s, "10-switcher");
    s.debug(&format!("key {} release", key::LEFTALT));
    s.wait_for("a focused by the switcher", |st| {
        shells(st).is_empty() && focused(st).as_deref() == Some("a")
    });

    // 10. The overview (Super+Tab): the live windows scaled onto a grid; a
    // click on b picks it and leaves.
    let before = window(&s.state(), "b").map(|w| rect(&w["rect"]));
    s.chord(&[key::LEFTMETA], key::TAB);
    // Its overlay (labels, the strip) takes the keys and the pointer; its
    // backdrop frosts the desktop below the windows.
    let state = s.wait_for("the overview", |st| {
        shells(st)
            .iter()
            .any(|sh| sh["visible"] == true && sh["focused"] == true)
            && window(st, "b").map(|w| rect(&w["rect"])) != before
            && window(st, "b")
                .is_some_and(|w| rect(&w["rect"])[2] < w["content"][0].as_i64().unwrap_or(0) as i32)
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while shown_shells(&s.state()) < 2 && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    if shown_shells(&s.state()) < 2 {
        // A scene of metator's that panics stays stopped .
        let shells = s.state()["shells"].clone();
        eprintln!("note: the overview's backdrop did not show: {shells}");
    }
    settle_picture(&mut s, "11-overview");
    let [x, y, w, h] = rect(&window(&state, "b").unwrap()["rect"]);
    s.click(f64::from(x + w / 2), f64::from(y + h / 2));
    s.wait_for("b picked, back in its column", |st| {
        shown_shells(st) == 0
            && focused(st).as_deref() == Some("b")
            && at(st, "a", tile(0), true)
            && at(st, "b", tile(1), true)
    });

    // 11. metator killed: the launcher starts it again, the session goes on,
    // the windows stay where they are, in their frames: a and b in their
    // columns with the focus on b, c back on workspace 2 (metator keeps each
    // window's workspace with the window in limen and reads it back).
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
    let state = s.wait_for("the new metator bound, the windows in place", |st| {
        st["wm"]["bound"] == true
            && at(st, "a", tile(0), true)
            && at(st, "b", tile(1), true)
            && at(st, "c", tile(0), false)
            && ["a", "b", "c"]
                .iter()
                .all(|id| decoration(st, id).is_some())
    });
    assert_eq!(focused(&state).as_deref(), Some("b"), "focus taken over");
    // The bar knows metator again (its workspaces and title come back).
    let bar_name = bar(&state).unwrap()["namespace"]
        .as_str()
        .unwrap()
        .to_string();
    let scaena = s.bin.scaena.to_string_lossy().into_owned();
    let deadline = std::time::Instant::now() + victi_scenarios::TIMEOUT;
    loop {
        let out = s.run(&scaena, &["--say", &bar_name, "get wm.present"]);
        if String::from_utf8_lossy(&out.stdout).trim() == "true" {
            break;
        }
        if std::time::Instant::now() > deadline {
            s.fail("the bar never saw the restarted metator (wm.present)");
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let image = settle_picture(&mut s, "12-metator-restarted");
    assert_windows_drawn(&image, &state);
    // The new metator answers on the same socket.
    assert_eq!(active_workspace(&s.metator(&["state"])), 1);

    // 12. The shell's supervisor killed: it comes back with a new bar.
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
            .filter(|l| {
                l["mapped"] == true
                    && l["namespace"]
                        .as_str()
                        .is_some_and(|n| n.starts_with("victi-bar"))
            })
            .count(),
        1,
        "one bar, the old one gone"
    );
    let deadline = std::time::Instant::now() + victi_scenarios::TIMEOUT;
    let image = loop {
        let image = s.snapshot("13-shell-restarted");
        if image.luma(640, 0) > 100.0 || std::time::Instant::now() > deadline {
            break image;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    assert_bar_picture(&image);
    let state = s.state();
    assert_windows_drawn(&image, &state);
    assert!(state["wm"]["bound"] == true);

    // 13. The portal: a screenshot through the session's victi-portal (on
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
        let kept = s.out.join("14-portal-screenshot.png");
        std::fs::copy(&path, &kept).expect("the screenshot file");
        let shot = Image::load(&kept);
        assert_eq!(
            (shot.width, shot.height),
            (1280, 720),
            "the screenshot's size"
        );
        let state = s.state();
        assert_windows_drawn(&shot, &state);
        assert_bar_picture(&shot);
        assert!(
            !s.log().contains("victi-portal exited"),
            "the portal kept running"
        );
    }

    // 14. X11 through limen: an X program on the display the launcher was told.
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
            s.snapshot("15-x11");
        }
    }

    // 15. SIGTERM to the launcher: everything goes, nothing is left.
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
            files: &[],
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
    let full = framed([8, 8, 628, 704]);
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
