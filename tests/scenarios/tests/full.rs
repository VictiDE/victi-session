//! The whole session, headless: `victi-session` starts every part it is
//! given (limen, metator, the shell, the lock daemon, the portal); windows
//! open and tile in metator's frames; workspaces change through metator's
//! socket; the bar has the compositor's glass; the lock engages and lets the
//! session back; the launcher opens by its key binding and starts an
//! application by typing; a click on a frame's close button closes a window;
//! a notification appears, and again where it was after the bar is
//! restarted; Alt+Tab and the overview move the focus; metator and the
//! shell's supervisor are killed and come back with the windows where they
//! were; the Settings portal says dark and a GTK program comes up dark;
//! SIGTERM ends everything. With the parts' built-in settings (victi-config's
//! defaults), as a new user has them. Also: the lock on idle and its
//! take-over, and two outputs (a bar on each, a window moved over, an output
//! unplugged and plugged in again).
//!
//! What the parts on main cannot do yet is skipped with a line saying why
//! (`skipped: ...` on stderr), so the scenario runs today and checks more
//! as the parts grow.

#[path = "skip/mod.rs"]
mod skip;
use serde_json::Value;
use victi_scenarios::{
    Image, Options, Session, TEST_PASSWORD, close_button, decoration, focused, framed, key,
    layer_named, output_dir, rect, shells, titled, window,
};

// No settings files: the parts' built-in defaults (victi-config's
// defaults/*.toml) are the session's: the whole bar, frames, the launcher on
// Super+D, the lock on Super+L, columns of width 0.5 with gaps of 8, which
// [`tile`] follows.

/// The bar reserves 46 px (victi-shell/bar/bar.scn): its islands, 30 px
/// high (`[bar] height`), and a gap of 8 px above and below them. Its
/// surface is the whole output (`OUTPUT`): its sheets drop from the islands
/// on it, and the pointer goes through it everywhere else.
const BAR_HEIGHT: i32 = 46;
const OUTPUT: [i32; 4] = [0, 0, 1280, 720];
const ISLAND: f64 = 30.0;
const ISLAND_GAP: f64 = 8.0;
/// Half the islands' rim (`border_w`, a stroke on their edge): materials
/// version 6 hands the stroked box to limen as part of the glass's outline,
/// so an island's glass is the island and the rim's outer half, 32 px high.
const RIM_OUT: f64 = 1.0;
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
    crate::skip::skipped(format_args!("skipped: {what}: {why}"));
}

/// The bar: its namespace is `victi-bar-OUTPUT`.
fn bar(state: &Value) -> Option<&Value> {
    layer_named(state, "victi-bar")
}

/// The bar is there, over the whole output, reserves its height and has
/// compositor glass in its islands: one at each end and one round the
/// middle (the clock).
fn bar_ready(state: &Value) -> bool {
    bar(state).is_some_and(|b| {
        b["exclusive_zone"] == BAR_HEIGHT
            && rect(&b["rect"]) == OUTPUT
            && b["glass"].as_array().is_some_and(|g| islands(g).is_ok())
    }) && rect(&state["output"]["usable_area"]) == USABLE
}

/// The bar's islands among its glass regions (x, y, w, h): each `ISLAND`
/// high, `ISLAND_GAP` below the top; one starts at the left gap, one ends at
/// the right one and one holds the middle of the output.
fn islands(glass: &[Value]) -> Result<Vec<[f64; 4]>, String> {
    let all: Vec<[f64; 4]> = glass
        .iter()
        .map(|g| std::array::from_fn(|i| g["rect"][i].as_f64().unwrap_or(f64::NAN)))
        .filter(|r: &[f64; 4]| {
            (r[1] - ISLAND_GAP).abs() <= RIM_OUT + 1.0
                && r[3] >= ISLAND - 1.0
                && r[3] <= ISLAND + 2.0 * RIM_OUT + 1.0
        })
        .collect();
    let left = all.iter().any(|r| r[0] <= ISLAND_GAP + 1.0);
    let right = all.iter().any(|r| r[0] + r[2] >= 1280.0 - ISLAND_GAP - 1.0);
    let middle = all.iter().any(|r| r[0] <= 640.0 && r[0] + r[2] >= 640.0);
    if left && right && middle {
        Ok(all)
    } else {
        Err(format!("the bar's glass is not its islands: {glass:?}"))
    }
}

/// Where the islands' rims are looked at: the left island, the clock's in
/// the middle, the right one.
const RIM: [i32; 3] = [20, 640, 1240];

/// In the picture: the glass's lit rim along the top of the islands.
fn assert_bar_picture(image: &Image) {
    let y = ISLAND_GAP as i32;
    for x in RIM {
        let luma = image.luma(x, y);
        assert!(
            luma > 100.0,
            "no lit rim at ({x}, {y}): luma {luma:.0} ({})",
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

/// The id of the first layer surface whose namespace starts with `prefix`,
/// mapped or not (a closed scene's surface stays, unmapped).
fn surface_id(state: &Value, prefix: &str) -> Option<Value> {
    state["layers"]
        .as_array()?
        .iter()
        .find(|l| {
            l["namespace"]
                .as_str()
                .is_some_and(|n| n.starts_with(prefix))
        })
        .map(|l| l["id"].clone())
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
    let mut drawn = 0;
    for (id, color) in [("a", RED.1), ("b", GREEN.1), ("c", BLUE.1)] {
        let Some(w) = window(state, id).filter(|w| w["visible"] == true) else {
            continue;
        };
        let r = rect(&w["rect"]);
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
/// [`settle_picture`] until each region is filled with its colour (or the
/// time is up: the caller's assertions then say what is wrong). The dock
/// slides away once the shell is told a window covers it: on a loaded
/// machine that can come after two pictures alike, the dock still up over
/// the windows' corners.
fn settle_filled(s: &mut Session, name: &str, regions: &[([i32; 4], [u8; 3])]) -> Image {
    let deadline = std::time::Instant::now() + victi_scenarios::TIMEOUT;
    loop {
        let image = settle_picture(s, name);
        if regions.iter().all(|(r, c)| image.is_filled(*r, *c))
            || std::time::Instant::now() > deadline
        {
            return image;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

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

/// Sends a notification on the session's bus, waits for its card, keeps a
/// picture (`NAME.png`), clears it and waits until the card has gone; the
/// card's surface while it showed.
fn notify(s: &mut Session, summary: &str, name: &str) -> [i32; 4] {
    let sent = s.run(
        "notify-send",
        &["-a", "Scenario", summary, "A notification card"],
    );
    assert!(
        sent.status.success(),
        "notify-send: {}",
        String::from_utf8_lossy(&sent.stderr)
    );
    let state = s.wait_for("the notification card", |st| {
        layer_named(st, "victi-notifications").is_some()
    });
    let card = rect(&layer_named(&state, "victi-notifications").unwrap()["rect"]);
    settle_picture(s, name);
    // Dismissed, so the card covers none of the windows the later pictures
    // check.
    let shell = s.bin.shell.to_string_lossy().into_owned();
    let cleared = s.run(&shell, &["msg", "notifications", "clear"]);
    assert!(
        cleared.status.success(),
        "victi-shell msg notifications clear: {}",
        String::from_utf8_lossy(&cleared.stderr)
    );
    // The scene closes its surface once the card has faded (`open:` false),
    // and it goes at once (it used to stay mapped with the card's last
    // picture).
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while layer_named(&s.state(), "victi-notifications").is_some()
        && std::time::Instant::now() < deadline
    {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(
        layer_named(&s.state(), "victi-notifications").is_none(),
        "the notifications' surface is still mapped 10 s after the cards were cleared"
    );
    settle_picture(s, &format!("{name}-cleared"));
    card
}

/// The mean of the red, green and blue channels inside a rectangle, 8 px in
/// from its edges (0 to 255).
fn brightness(image: &Image, r: [i32; 4]) -> f64 {
    let (mut sum, mut n) = (0.0, 0.0);
    for y in (r[1] + 8..r[1] + r[3] - 8).step_by(2) {
        for x in (r[0] + 8..r[0] + r[2] - 8).step_by(2) {
            let [pr, pg, pb] = image.pixel(x, y);
            sum += f64::from(pr) + f64::from(pg) + f64::from(pb);
            n += 3.0;
        }
    }
    sum / n
}

#[test]
fn full_session() {
    let out = output_dir("full");
    let mut s = Session::start_with(
        "full",
        &out,
        Options {
            only: None,
            metator_toml: None,
            outputs: None,
            lock_idle_after: Some(3600),
            xwayland: true,
            bus: true,
            files: &[],
            args: &[],
            // The shell's scenes in its two scaena hosts, as a session has
            // them. Step 8 makes the bar's render fail on purpose (`fault
            // render`, which a host takes only with PLEAMAR_HOST_FAULTS) so
            // that the host starts the bar again alone.
            env: &[("PLEAMAR_HOST_FAULTS", "1")],
            path_first: &[],
            own_home: false,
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
    // metator is not told where the scenes are: it finds them itself (the
    // VICTI_SCENES every part gets), which the frames below show.
    assert!(
        !log.contains("--scenes"),
        "the launcher gave metator --scenes"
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
        if RIM
            .iter()
            .all(|&x| image.luma(x, ISLAND_GAP as i32) > 100.0)
        {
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
    let image = settle_filled(
        &mut s,
        "02-two-windows",
        &[(framed(tile(0)), RED.1), (framed(tile(1)), GREEN.1)],
    );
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
    // The dock came up on the empty workspace and slides away under c: the
    // picture once it has gone.
    let image = settle_filled(&mut s, "03-workspace-2", &[(framed(tile(0)), BLUE.1)]);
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
    let image = settle_filled(
        &mut s,
        "04-workspace-1",
        &[(framed(tile(0)), RED.1), (framed(tile(1)), GREEN.1)],
    );
    image.assert_filled(framed(tile(0)), RED.1, "window a");
    image.assert_filled(framed(tile(1)), GREEN.1, "window b");
    assert_eq!(active_workspace(&s.metator(&["state"])), 1);

    // 5. The lock on request: Super+L runs a plain `victi-lock` (the session's
    // own, first on metator's PATH), which asks the daemon over its socket;
    // the daemon locks. Killed while locked, the daemon is replaced by the
    // launcher's `victi-lock --lock-now`, which takes the lock over; the
    // password unlocks and the daemon is started again.
    let lock_state = s.state()["lock"].clone();
    match (have_lock, lock_state.is_object()) {
        (false, _) => skip("locking", "VICTI_LOCK is not set"),
        (true, false) => skip(
            "locking",
            "this limen has no session lock (no `lock` in its state)",
        ),
        (true, true) => {
            let daemon = s.pid_of("victi-lock");
            s.chord(&[key::LEFTMETA], key::L);
            s.wait_log("the daemon's lock", |l| l.contains("victi-lock: locked"));
            s.wait_for("the lock", |st| {
                st["lock"]["locked"] == true
                    && st["lock"]["confirmed"] == true
                    && st["lock"]["surfaces"]
                        .as_array()
                        .is_some_and(|a| !a.is_empty())
            });
            // The daemon locked: no second lock program, nothing taken over.
            assert_eq!(s.state()["lock"]["takeovers"].as_u64().unwrap_or(0), 0);
            assert_eq!(s.pid_of("victi-lock"), daemon, "the daemon holds the lock");
            std::thread::sleep(std::time::Duration::from_millis(300));
            let image = s.snapshot("05-locked");
            for (id, r, color) in [("a", tile(0), RED.1), ("b", tile(1), GREEN.1)] {
                let (x, y) = centre(r);
                not_color(&image, x, y, color, &format!("window {id} under the lock"));
            }

            // The daemon dies holding the lock.
            s.kill_part("victi-lock");
            s.wait_log("the take-over", |l| {
                l.contains("died holding the lock") && l.contains("started victi-lock --lock-now")
            });
            s.wait_for("the lock taken over", |st| {
                st["lock"]["locked"] == true
                    && st["lock"]["client"] == true
                    && st["lock"]["takeovers"].as_u64().unwrap_or(0) >= 1
                    && st["lock"]["surfaces"]
                        .as_array()
                        .is_some_and(|a| !a.is_empty())
            });
            // Keys reach a lock surface once it shows a buffer.
            s.wait_log("the take-over's first frame", |l| {
                l.split("started victi-lock --lock-now")
                    .nth(1)
                    .is_some_and(|after| after.contains("first frame"))
            });
            std::thread::sleep(std::time::Duration::from_millis(300));
            let image = s.snapshot("05-taken-over");
            for (id, r, color) in [("a", tile(0), RED.1), ("b", tile(1), GREEN.1)] {
                let (x, y) = centre(r);
                not_color(
                    &image,
                    x,
                    y,
                    color,
                    &format!("window {id} after the take-over"),
                );
            }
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
    // The closed launcher takes its surface away at once (it used to stay
    // mapped until the pointer came over it).
    let gone = |st: &Value| layer_named(st, "victi-launcher").is_none();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while !gone(&s.state()) && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(
        gone(&s.state()),
        "the closed launcher's surface is still mapped 3 s after Enter"
    );
    assert!(
        at(&state, "a", tile(-1), true) || at(&state, "a", tile(0), true),
        "a still tiled: {:?}",
        window(&state, "a").map(|w| &w["rect"])
    );

    // 7. A click on a frame's close button closes its window. Stacked, every
    // frame has a title bar with the buttons; the launched window is on top.
    // (Stacking through the socket: Super+Space goes to tiling first.)
    s.metator(&["action", "set-mode", "stacking"]);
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
    // Super+Space from stacking: scrolling.
    s.chord(&[key::LEFTMETA], key::SPACE);
    let state = s.wait_for("scrolling again, a and b in their columns", |st| {
        at(st, "a", tile(0), true) && at(st, "b", tile(1), true)
    });
    assert_eq!(focused(&state).as_deref(), Some("b"), "focus back on b");

    // 8. A notification, sent on the session's bus, shows a card. Then the
    // bar is restarted (its render made to fail; its host starts it again
    // alone, with a new surface, now younger than the notifications' in the
    // same host): it is placed at the top again, and the next card where the
    // first one was, below it (limen arranges layer surfaces by layer and
    // zone, not by age).
    if s.bus_address().is_some() && which("notify-send") {
        let card = notify(&mut s, "Hello from the scenario", "09-notification");
        assert!(
            card[1] >= BAR_HEIGHT && card[0] + card[2] <= 1280,
            "the card {card:?} is below the bar, on screen"
        );
        let state = s.state();
        let bar_name = bar(&state).unwrap()["namespace"]
            .as_str()
            .unwrap()
            .to_string();
        let old_bar = bar(&state).unwrap()["id"].clone();
        let old_card = surface_id(&state, "victi-notifications");
        assert!(
            old_card.is_some(),
            "the notifications' surface is kept while closed"
        );
        // The bar runs inside the shell's host, not as a process of its own.
        assert!(
            s.processes_with_arg(&bar_name).is_empty(),
            "a scaena process of the bar's own: is the shell running its scenes in hosts?"
        );
        let scaena = s.bin.scaena.to_string_lossy().into_owned();
        let fault = s.run(&scaena, &["--say", &bar_name, "fault render"]);
        let said = String::from_utf8_lossy(&fault.stdout).trim().to_string();
        assert!(
            said.starts_with("ok render"),
            "a deliberate failure of the bar's render: {said:?} {}",
            String::from_utf8_lossy(&fault.stderr)
        );
        s.wait_for("the bar again, at the top", |st| {
            bar_ready(st) && bar(st).is_some_and(|b| b["id"] != old_bar)
        });
        // Only the bar was made again: the notifications' surface (closed,
        // unmapped, not destroyed) is the one it was.
        assert_eq!(
            surface_id(&s.state(), "victi-notifications"),
            old_card,
            "the notifications kept their surface"
        );
        let again = notify(&mut s, "Again after the bar", "09-notification-after-bar");
        assert_eq!(again, card, "the card's place after the bar's restart");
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
    // Its two surfaces over the whole output: the overlay, which has the
    // keyboard, and the backdrop (whose render could stop for good). Each
    // workspace has a surface of its own between them.
    let both = |st: &Value| {
        let whole = |focused: bool| {
            shells(st).iter().any(|sh| {
                sh["visible"] == true && sh["focused"] == focused && rect(&sh["rect"]) == OUTPUT
            })
        };
        whole(true) && whole(false)
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !both(&s.state()) && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(
        both(&s.state()),
        "the overview's backdrop and overlay: {}",
        s.state()["shells"]
    );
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
        if image.luma(640, ISLAND_GAP as i32) > 100.0 || std::time::Instant::now() > deadline {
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
        // Asked as xdg-desktop-portal asks it: victi-portal answers only
        // the frontend's name.
        let Some((code, uri)) = s.portal_screenshot("scenario") else {
            s.fail("no answer from victi-portal (python3 with dbus is needed)");
        };
        assert_eq!(code, 0, "the portal answered {code} {uri:?}");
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

    // 13b. The Settings portal: xdg-desktop-portal on the session's bus, with
    // victi-portal as the backend for `victi`, says dark (victi.toml's
    // default), and a GTK 4 program (zenity, libadwaita) comes up dark.
    if portal {
        match s.start_portal_frontend() {
            Err(why) => skip("the Settings portal through xdg-desktop-portal", &why),
            Ok(()) => {
                let bus = format!("--address={}", s.bus_address().unwrap());
                let read = s.run(
                    "busctl",
                    &[
                        &bus,
                        "call",
                        "org.freedesktop.portal.Desktop",
                        "/org/freedesktop/portal/desktop",
                        "org.freedesktop.portal.Settings",
                        "ReadOne",
                        "ss",
                        "org.freedesktop.appearance",
                        "color-scheme",
                    ],
                );
                let answer = String::from_utf8_lossy(&read.stdout).trim().to_string();
                assert_eq!(
                    answer,
                    "v u 1",
                    "color-scheme through the portal: {}",
                    String::from_utf8_lossy(&read.stderr)
                );
                if which("zenity") {
                    s.metator(&["action", "focus-workspace", "3"]);
                    s.wait_for("an empty workspace", |st| {
                        ["a", "b", "c"]
                            .iter()
                            .all(|id| window(st, id).is_none_or(|w| w["visible"] == false))
                    });
                    let mut zenity = s.spawn_client_with(
                        std::path::Path::new("zenity"),
                        &["--info", "--text=A light or a dark window?"],
                        &[("XDG_CURRENT_DESKTOP", "victi"), ("GTK_A11Y", "none")],
                        "zenity.log",
                    );
                    let state = s.wait_for("zenity's window", |st| {
                        window(st, "zenity").is_some_and(|w| w["visible"] == true)
                    });
                    // The toolkit draws its first frames a moment after mapping.
                    std::thread::sleep(std::time::Duration::from_millis(1500));
                    let image = settle_picture(&mut s, "16-gtk-dark");
                    let r = rect(&window(&state, "zenity").unwrap()["rect"]);
                    let b = brightness(&image, r);
                    eprintln!("note: zenity's window is {b:.0} of 255");
                    assert!(b < 100.0, "zenity came up light ({b:.0} of 255), not dark");
                    let _ = zenity.kill();
                    let _ = zenity.wait();
                    s.wait_for("zenity gone", |st| window(st, "zenity").is_none());
                    s.metator(&["action", "focus-workspace", "1"]);
                } else {
                    skip(
                        "a GTK program following the portal",
                        "zenity is not installed",
                    );
                }
            }
        }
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
            metator_toml: None,
            outputs: None,
            lock_idle_after: Some(2),
            xwayland: false,
            bus: false,
            files: &[],
            args: &[],
            env: &[],
            path_first: &[],
            own_home: false,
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
    // Both lock programs were handed to limen over the launcher channel:
    // nothing else may lock, or take over.
    let log = s.log();
    assert!(
        log.contains("the launcher channel: only the session's metator and lock program"),
        "the launcher did not use the channel"
    );
    let handed = log
        .lines()
        .filter(|l| l.contains("a trusted client from the launcher") && l.contains("\"lock\""))
        .count();
    assert_eq!(handed, 2, "the daemon and the take-over, over the channel");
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
    // logind's LockedHint (the fake logind): set by the daemon, set again by
    // the take-over, cleared after the unlock.
    if let Some(logind) = s.logind() {
        let deadline = std::time::Instant::now() + victi_scenarios::TIMEOUT;
        let hints = || -> Vec<String> {
            logind
                .lines()
                .into_iter()
                .filter(|l| l.starts_with("hint "))
                .collect()
        };
        while hints().iter().take(3).cloned().collect::<Vec<_>>()
            != ["hint true", "hint true", "hint false"]
        {
            assert!(
                std::time::Instant::now() < deadline,
                "LockedHint: {:?}",
                hints()
            );
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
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

/// The bars of the session, mapped, by namespace (`victi-bar-OUTPUT`), with
/// their rectangles.
fn bars(state: &Value) -> Vec<(String, [i32; 4])> {
    let mut found: Vec<(String, [i32; 4])> = state["layers"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[])
        .iter()
        .filter(|l| {
            l["mapped"] == true
                && l["namespace"]
                    .as_str()
                    .is_some_and(|n| n.starts_with("victi-bar"))
        })
        .map(|l| {
            (
                l["namespace"].as_str().unwrap().to_string(),
                rect(&l["rect"]),
            )
        })
        .collect();
    found.sort();
    found
}

/// The window is shown, wholly inside `[x0, x1)` horizontally.
fn shown_within(state: &Value, app_id: &str, x0: i32, x1: i32) -> bool {
    window(state, app_id).is_some_and(|w| {
        let r = rect(&w["rect"]);
        w["visible"] == true && r[0] >= x0 && r[0] + r[2] <= x1
    })
}

/// The output of the focused window, as metator says.
fn focused_output(reply: &Value) -> Option<String> {
    reply["state"]["focus"]["output"].as_str().map(String::from)
}

/// Two headless outputs side by side (the second at scale 1.5, also 1280 x
/// 720 logical): a bar on each; a window moved to the second through
/// `metator msg`; the second unplugged (its window comes to the first, its
/// bar goes) and plugged in again (the window goes back, the bar comes back).
#[test]
fn two_outputs() {
    const SECOND: &str = "1920x1080@1.5+1280+0:name=HEADLESS-2:make=Victi:model=Scenario:serial=2";
    let out = output_dir("outputs");
    let mut s = Session::start_with(
        "outputs",
        &out,
        Options {
            only: Some("limen,metator,shell"),
            metator_toml: None,
            outputs: Some(&format!(
                "1280x720+0+0:name=HEADLESS-1:make=Victi:model=Scenario:serial=1,{SECOND}"
            )),
            lock_idle_after: None,
            xwayland: false,
            bus: false,
            files: &[],
            args: &[],
            env: &[],
            path_first: &[],
            own_home: false,
        },
    );
    let two_bars = |st: &Value| {
        bars(st).iter().map(|(_, r)| *r).collect::<Vec<_>>()
            == [[0, 0, 1280, 720], [1280, 0, 1280, 720]]
    };
    let state = s.wait_for("a bar on each output", two_bars);
    assert_eq!(
        state["outputs"].as_array().map(Vec::len),
        Some(2),
        "two outputs"
    );
    let names: Vec<String> = bars(&state).into_iter().map(|(n, _)| n).collect();
    assert_eq!(names, ["victi-bar-HEADLESS-1", "victi-bar-HEADLESS-2"]);
    let image = s.snapshot_layout("01-two-bars");
    // The layout picture is at some scale of the logical layout (2560 wide).
    let k = f64::from(image.width) / 2560.0;
    // The rims along the top of the islands on each (as `RIM`).
    let y = (ISLAND_GAP * k) as i32;
    for x in [20, 640, 1240, 1300, 1920, 2520] {
        let px = (f64::from(x) * k) as i32;
        let luma = image.luma(px, y);
        assert!(
            luma > 100.0,
            "no lit bar rim at x = {x}: luma {luma:.0} ({})",
            image.path.display()
        );
    }

    // Two windows on the first output, then the focused one to the second.
    s.open_window("a", RED.0);
    s.open_window("b", GREEN.0);
    s.wait_for("a and b on the first output", |st| {
        shown_within(st, "a", 0, 1280)
            && shown_within(st, "b", 0, 1280)
            && focused(st).as_deref() == Some("b")
    });
    s.metator(&["action", "move-window-to-output-right"]);
    let state = s.wait_for("b on the second output", |st| {
        shown_within(st, "a", 0, 1280)
            && shown_within(st, "b", 1280, 2560)
            && focused(st).as_deref() == Some("b")
    });
    assert_eq!(
        focused_output(&s.metator(&["state"])).as_deref(),
        Some("HEADLESS-2")
    );
    let image = s.snapshot_layout("02-moved");
    let b = rect(&window(&state, "b").unwrap()["rect"]);
    let scaled = |r: [i32; 4]| {
        let f = |v: i32| (f64::from(v) * k) as i32;
        [f(r[0]), f(r[1]), f(r[2]), f(r[3])]
    };
    image.assert_filled(scaled(b), GREEN.1, "window b on the second output");

    // Unplugged: its workspace (with b) moves to the first output, where a
    // stays shown; the second bar goes.
    s.debug("output-remove HEADLESS-2");
    let state = s.wait_for("one output, b moved to it", |st| {
        st["outputs"].as_array().map(Vec::len) == Some(1)
            && shown_within(st, "a", 0, 1280)
            && window(st, "b").is_some_and(|w| {
                let r = rect(&w["rect"]);
                r[0] >= 0 && r[0] + r[2] <= 1280
            })
    });
    let reply = s.metator(&["state"]);
    let outputs = reply["state"]["outputs"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!(outputs.len(), 1, "metator has one output: {reply}");
    let occupied = outputs[0]["workspaces"]
        .as_array()
        .map_or(0, |ws| ws.iter().filter(|w| w["occupied"] == true).count());
    assert_eq!(
        occupied, 2,
        "a's workspace and the one that came with b: {reply}"
    );
    assert_eq!(
        bars(&state),
        [("victi-bar-HEADLESS-1".to_string(), OUTPUT)],
        "the second bar went with its output"
    );
    s.snapshot("03-unplugged");

    // Plugged in again: b goes back to it, and its bar comes back.
    s.debug(&format!("output-add {SECOND}"));
    s.wait_for("b back on the second output, two bars", |st| {
        st["outputs"].as_array().map(Vec::len) == Some(2)
            && shown_within(st, "a", 0, 1280)
            && shown_within(st, "b", 1280, 2560)
            && two_bars(st)
    });
    s.snapshot_layout("04-plugged-in");
    s.stop();
}
