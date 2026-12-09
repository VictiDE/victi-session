//! The actions of the walk, by class. Each takes the session and a
//! generator of its own (seeded from the walk's, so the order of classes
//! and their parameters follow from the seed alone), does one realistic
//! thing a person or a program does to the desktop, and checks what must
//! follow from it.

use std::{
    fs,
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use victi_scenarios::{TEST_PASSWORD, layer_named, rect, shells};

use crate::{
    ctx::{Ctx, Fail, R, skip, violation},
    keys::*,
    monitor,
    rng::Rng,
};

/// The window of an app id: the focused one if several have it, else a
/// shown one, else the first (the harness's `window` takes the first, and
/// the launcher's windows all say `launched`).
fn window<'a>(st: &'a Value, app: &str) -> Option<&'a Value> {
    let all: Vec<&Value> = arr(&st["windows"])
        .iter()
        .filter(|w| w["app_id"] == app)
        .collect();
    all.iter()
        .find(|w| w["focused"] == true)
        .or_else(|| all.iter().find(|w| w["visible"] == true))
        .or_else(|| all.first())
        .copied()
}

/// That window's decoration on screen, `[x, y, w, h]`, with the frame's reach
/// (as the harness's `decoration`).
fn decoration(st: &Value, app: &str) -> Option<[i32; 4]> {
    let w = window(st, app)?;
    let d = w["decorations"].as_array()?.first()?;
    let [x, y, _, _] = rect(&w["rect"]);
    let n = |v: &Value| v.as_f64().map(|f| f.round() as i32);
    Some([
        x + n(&d["offset"][0])?,
        y + n(&d["offset"][1])?,
        n(&d["size"][0])?,
        n(&d["size"][1])?,
    ])
}

pub type Action = fn(&mut Ctx, &mut Rng) -> R<()>;

pub struct Class {
    pub name: &'static str,
    /// Weight in the mixed walk (0: only in a loop of its own).
    pub weight: u32,
    pub run: Action,
    pub what: &'static str,
}

pub const CLASSES: &[Class] = &[
    Class {
        name: "window-open",
        weight: 120,
        run: window_open,
        what: "a stub window: shm or dmabuf, a pattern, glass, a subsurface or a popup",
    },
    Class {
        name: "window-close",
        weight: 90,
        run: window_close,
        what: "a window closed: Super+Q, close-window, its close button, or its client killed",
    },
    Class {
        name: "window-fast",
        weight: 30,
        run: window_fast,
        what: "a stub killed 0 to 300 ms after it started (before or right after it maps)",
    },
    Class {
        name: "window-real",
        weight: 40,
        run: window_real,
        what: "a real program: foot scrolling output, zenity dialogs, Qt Designer, glxgears and xterm through X11, vkcube",
    },
    Class {
        name: "window-burst",
        weight: 3,
        run: window_burst,
        what: "50 windows at once, then all closed",
    },
    Class {
        name: "open-close",
        weight: 0,
        run: open_close,
        what: "one stub opened, waited for, closed (loop: open/close)",
    },
    Class {
        name: "focus-keys",
        weight: 90,
        run: focus_keys,
        what: "focus, move, swap, consume, expel, grow, shrink, column widths, by keys and by metator msg",
    },
    Class {
        name: "pointer",
        weight: 50,
        run: pointer,
        what: "drags of title bars and edges, Super+drag move and resize, motion, wheel, clicks",
    },
    Class {
        name: "layout",
        weight: 40,
        run: layout,
        what: "the three modes (scrolling, tiling, stacking) and tiling's layouts (master-stack, monocle, grid, spiral, dwindle; set-layout columns is scrolling)",
    },
    Class {
        name: "mode-burst",
        weight: 4,
        run: mode_burst,
        what: "51 mode toggles without waiting (three modes: round to where it was)",
    },
    Class {
        name: "workspace",
        weight: 60,
        run: workspace,
        what: "workspace switches by key and socket, windows and columns moved between workspaces",
    },
    Class {
        name: "window-state",
        weight: 50,
        run: window_state,
        what: "maximize, fullscreen, float, minimize button, snap, always on top, all workspaces, scratchpad",
    },
    Class {
        name: "overview",
        weight: 40,
        run: overview,
        what: "the overview: opened, navigated, left by Escape, Enter, a click or its key",
    },
    Class {
        name: "switcher",
        weight: 40,
        run: switcher,
        what: "Alt+Tab held, Tab and Shift+Tab, released or escaped",
    },
    Class {
        name: "launcher",
        weight: 35,
        run: launcher,
        what: "the launcher: opened, typed into, an entry started or escaped",
    },
    Class {
        name: "notify",
        weight: 50,
        run: notify,
        what: "notifications: plain, icons, images, long text, actions, critical, replaced, closed, cleared",
    },
    Class {
        name: "notify-burst",
        weight: 3,
        run: notify_burst,
        what: "a burst of 100 to 500 notifications",
    },
    Class {
        name: "bar-popups",
        weight: 25,
        run: bar_popups,
        what: "the calendar, the tray menu, the notification centre, the bar from the keyboard",
    },
    Class {
        name: "lock",
        weight: 15,
        run: lock,
        what: "Super+L, a wrong password, the right one; sometimes the daemon killed while locked",
    },
    Class {
        name: "screenshot",
        weight: 15,
        run: screenshot,
        what: "a Screenshot through the portal and limen's own",
    },
    Class {
        name: "screencast",
        weight: 10,
        run: screencast,
        what: "a ScreenCast session through the portal, consumed by GStreamer, then closed",
    },
    Class {
        name: "clipboard",
        weight: 20,
        run: clipboard,
        what: "wl-copy and wl-paste of 16 B to 8 MB, clipboard and primary selection",
    },
    Class {
        name: "output",
        weight: 15,
        run: output,
        what: "an output added, removed, resized, rescaled or rotated",
    },
    Class {
        name: "output-cycle",
        weight: 0,
        run: output_cycle,
        what: "an output added, then removed (loop)",
    },
    Class {
        name: "config",
        weight: 20,
        run: config,
        what: "victi.toml, metator.toml, shell.toml, limen.toml rewritten with valid random settings, or removed",
    },
    Class {
        name: "kill-part",
        weight: 10,
        run: kill_part,
        what: "metator, the supervisor, a scene or the portal killed (never limen)",
    },
    Class {
        name: "metator-restart",
        weight: 0,
        run: metator_restart,
        what: "metator killed and back, windows checked in place (loop)",
    },
    Class {
        name: "idle",
        weight: 15,
        run: idle,
        what: "nothing at all for 15 to 60 s: frames drawn and wake-ups counted",
    },
    Class {
        name: "close-button",
        weight: 0,
        run: close_button_loop,
        what: "a stub in stacking mode closed by its frame's close button, the press 0 to 200 ms after the pointer came (loop)",
    },
    Class {
        name: "x11-grow",
        weight: 0,
        run: x11_grow,
        what: "an X11 window (glxgears, xterm) through the layouts, maximize and fullscreen; its size watched for runaway growth (loop)",
    },
    Class {
        name: "settle",
        weight: 0,
        run: settle_loop,
        what: "a stub maximized, fullscreen, in monocle or a column, then limen must settle within 15 s (loop; with --outputs at a fractional scale)",
    },
    Class {
        name: "notify-output",
        weight: 0,
        run: notify_output,
        what: "an output added and focused, a notification there, the output removed, a notification again: it must show (loop)",
    },
    Class {
        name: "shell-notify",
        weight: 0,
        run: shell_notify,
        what: "the supervisor killed and back, then a notification: its card must show (loop)",
    },
    Class {
        name: "output-lock",
        weight: 0,
        run: output_lock,
        what: "an output change, then lock and unlock (loop)",
    },
    Class {
        name: "osd-pace",
        weight: 0,
        run: osd_pace,
        what: "the OSD shown (osd caps): frames per second while it fades in and out, its host's CPU",
    },
    Class {
        name: "close-transform",
        weight: 0,
        run: close_after_transform,
        what: "a window's close button clicked after its output got another transform and scale",
    },
    Class {
        name: "resize-wide",
        weight: 0,
        run: resize_wide,
        what: "a floating window resized with Super+right drag past its output's width and up: limen must settle and no motion stay",
    },
    Class {
        name: "bar-mixed",
        weight: 0,
        run: bar_mixed,
        what: "a click on the bar's clock, tray item or bell while windows open, notifications arrive and another output comes or goes, without waiting for any of it",
    },
    Class {
        name: "dock",
        weight: 30,
        run: dock,
        what: "the dock: summoned at the edge and let go, items pressed, menus (rows, Options submenu, Quit of a soak program), a hover sweep, a kept program carried, an overlay over it, outputs changing with programs running",
    },
    Class {
        name: "fullscreen",
        weight: 25,
        run: fullscreen,
        what: "fullscreen on a tiled or floating window, then focus keys, a swipe, Alt+Tab, a new window, workspaces, focus-window by id: the focused window always shows (I-F6), every window reachable (I-F7)",
    },
    Class {
        name: "launcher-burst",
        weight: 5,
        run: launcher_burst,
        what: "ten Down presses at once in the launcher (one press a round: the time to the last), a held Down while the launcher closes under it",
    },
    Class {
        name: "lock-keys",
        weight: 5,
        run: lock_keys,
        what: "Caps Lock or Num Lock pressed: metator's keyboard.caps_lock/num_lock and the bar's sign follow, and back",
    },
    Class {
        name: "quick-window",
        weight: 15,
        run: quick_window,
        what: "a window opened next to the focused column and closed at once: the view goes back exactly",
    },
    Class {
        name: "offer-probe",
        weight: 0,
        run: offer_probe,
        what: "a copy (sometimes), then the launcher opened and closed: counts wl_data_offer objects in limen (the scene host's growth in the walk)",
    },
    Class {
        name: "power",
        weight: 0,
        run: power,
        what: "idleness until the lock daemon powers the monitors off, then an input wakes them; with the lock, a gamma ramp or a ScreenSaver inhibit held (run with VICTI_SOAK_MONITORS_OFF=6)",
    },
    Class {
        name: "gamma",
        weight: 0,
        run: gamma,
        what: "a gamma ramp (stub-client --gamma): kept through power off and on and a mode change, screenshots untinted, gone with its client",
    },
    Class {
        name: "key-repeat",
        weight: 0,
        run: key_repeat,
        what: "Super+Right held over ten columns (repeat 300 ms, 5/s): repeats, stops on release and on the lock; focus changed by the socket midway does not stop it",
    },
    Class {
        name: "cast-pace",
        weight: 0,
        run: cast_pace,
        what: "a ScreenCast of an output with an animating window: buffers received against limen's frames (≥ 90 %)",
    },
    Class {
        name: "night-light",
        weight: 8,
        run: night_light,
        what: "the night light on, off or toggled around an output change, a power-off or an edit: the shell's word and limen's ramps agree",
    },
    Class {
        name: "scale-tiling",
        weight: 10,
        run: scale_tiling,
        what: "plain windows tiled on an output at 1.1, 1.25, 1.5 or 1.75: every tile edge on the grid of whole physical pixels (I-G14)",
    },
    Class {
        name: "dock-restart",
        weight: 4,
        run: dock_restart,
        what: "the dock's nested Options submenu open while the scene host, the supervisor, the dock's settings or its output change: the dock back, no grab left, the menu again",
    },
    Class {
        name: "clip-output",
        weight: 6,
        run: clip_output,
        what: "copies and pastes while outputs come and go and the launcher takes the keyboard: the bytes the same, the host's data offers counted",
    },
    Class {
        name: "no-output",
        weight: 0,
        run: no_output,
        what: "every output unplugged, then one plugged in again: metator has every window back, a new window shows",
    },
    Class {
        name: "shell-rewrite",
        weight: 0,
        run: shell_rewrite,
        what: "shell.toml rewritten with one of two texts in turn (bar height, dock icon size): the scene host's memory per restart of its scenes",
    },
    Class {
        name: "selftest-hang",
        weight: 0,
        run: selftest_hang,
        what: "the soak's own test of its watchdog: limen stopped (SIGSTOP), the debug socket times out, stacks are dumped",
    },
];

/// The close button after the window's output was given another
/// transform (or scale) while the window and its frame were there: the
/// walks' misses were all on outputs transformed during the walk, the
/// `close-button` loop's outputs are transformed from the start.
fn close_after_transform(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    if ctx.metator_state()?["mode"] != "stacking" {
        ctx.metator(&["action", "set-mode", "stacking"])?;
        ctx.settle(S(10))?;
    }
    let app = open_stub(ctx, rng, true)?;
    ctx.settle(S(10))?;
    let transform = *rng.pick(TRANSFORMS);
    let scale = *rng.pick(&["1", "1.25", "1.5"]);
    let spec = format!("1600x900@{scale}+0+0:transform={transform}");
    ctx.debug(&format!("output-set HEADLESS-1 {spec}"))?;
    ctx.did(format!("output-set HEADLESS-1 {spec}"));
    sleep(300);
    ctx.settle(S(10))?;
    let st = ctx.state()?;
    let Some(d) = decoration(&st, &app).filter(|_| is_titled(&st, &app)) else {
        return violation(format!("{app} has no title bar in stacking mode"));
    };
    let (x, y) = title_button(&st, &app, d, 0);
    ctx.pointer(x - 120.0, y + 200.0)?;
    sleep(50);
    ctx.click(x, y, BTN_LEFT)?;
    ctx.did(format!("close button of {app} at {x:.0},{y:.0}"));
    let closed = ctx.wait(
        &format!("{app} closed by its close button after output-set {spec}"),
        S(5),
        |s| window(s, &app).is_none(),
    );
    if closed.is_err() {
        let _ = fs::write(
            ctx.out
                .join("violations")
                .join(format!("step-{}-close-limen.json", ctx.step)),
            serde_json::to_string_pretty(&st).unwrap_or_default(),
        );
    }
    while !ctx.clients.is_empty() {
        ctx.end_client(0, libc::SIGTERM);
    }
    closed.map(|_| ())
}

fn close_button_loop(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    if ctx.metator_state()?["mode"] != "stacking" {
        ctx.metator(&["action", "set-mode", "stacking"])?;
        ctx.settle(S(10))?;
    }
    let app = open_stub(ctx, rng, true)?;
    ctx.settle(S(10))?;
    let st = ctx.state()?;
    let Some(d) = decoration(&st, &app).filter(|_| is_titled(&st, &app)) else {
        return violation(format!("{app} has no title bar in stacking mode"));
    };
    let (x, y) = title_button(&st, &app, d, 0);
    let delay = *rng.pick(&[0u64, 16, 60, 200]);
    // Come from elsewhere, as a hand does.
    ctx.pointer(x - 120.0, y + 200.0)?;
    sleep(50);
    ctx.pointer(x, y)?;
    sleep(delay);
    ctx.button(BTN_LEFT, true)?;
    sleep(30);
    ctx.button(BTN_LEFT, false)?;
    ctx.did(format!(
        "close button of {app} at {x:.0},{y:.0}, pressed {delay} ms after the pointer came"
    ));
    let closed = ctx.wait(
        &format!("{app} closed by its close button {delay} ms after the pointer came"),
        S(5),
        |s| window(s, &app).is_none(),
    );
    ctx.latency(
        &format!(
            "close-button-{delay}ms-{}",
            if closed.is_ok() { "closed" } else { "missed" }
        ),
        delay as f64,
    );
    if let Some(i) = ctx.client_of(&app) {
        ctx.end_client(i, libc::SIGTERM);
    }
    closed.map(|_| ())
}

fn x11_grow(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    let prog = if rng.chance(0.5) { "glxgears" } else { "xterm" };
    let Some(cmd) = ctx.env.x_command(prog) else {
        return skip("no X display");
    };
    let before: Vec<String> = mapped_windows(&ctx.state()?)
        .iter()
        .filter_map(|w| w["identifier"].as_str().map(String::from))
        .collect();
    let i = ctx.spawn(&format!("x11-{prog}"), cmd, None, Some(S(60)), true)?;
    let id = ctx.clients[i].id;
    let (st, _) = ctx.wait(&format!("{prog}'s window"), S(30), |s| {
        mapped_windows(s).iter().any(|w| {
            w["identifier"]
                .as_str()
                .is_some_and(|x| !before.iter().any(|b| b == x))
        })
    })?;
    let ident = mapped_windows(&st)
        .iter()
        .find_map(|w| {
            w["identifier"]
                .as_str()
                .filter(|x| !before.iter().any(|b| b == x))
                .map(String::from)
        })
        .unwrap_or_default();
    let largest = arr(&st["outputs"])
        .iter()
        .map(|o| rect(&o["rect"]))
        .fold(0, |m, r| m.max(r[2]).max(r[3]));
    let size = |st: &Value| -> [i64; 2] {
        arr(&st["windows"])
            .iter()
            .find(|w| w["identifier"] == ident.as_str())
            .map(|w| {
                [
                    w["content"][0].as_i64().unwrap_or(0),
                    w["content"][1].as_i64().unwrap_or(0),
                ]
            })
            .unwrap_or([0, 0])
    };
    let mut seen = vec![size(&st)];
    let mut result = Ok(());
    for _ in 0..rng.range(3, 8) {
        let a = *rng.pick(&[
            "set-layout monocle",
            "set-layout columns",
            "set-layout grid",
            "set-layout spiral",
            "toggle-maximize",
            "toggle-fullscreen",
            "toggle-floating",
            "toggle-mode",
        ]);
        let args: Vec<&str> = std::iter::once("action").chain(a.split(' ')).collect();
        ctx.metator(&args)?;
        sleep(1500);
        let st = ctx.state()?;
        let sz = size(&st);
        seen.push(sz);
        ctx.did(format!("{a}: {}x{}", sz[0], sz[1]));
        if sz[0] > 4 * largest as i64 || sz[1] > 4 * largest as i64 {
            let path = ctx
                .out
                .join("violations")
                .join(format!("step-{}-x11-limen.json", ctx.step));
            let _ = fs::write(&path, serde_json::to_string_pretty(&st).unwrap_or_default());
            if let Ok(met) = ctx.metator_state() {
                let path = ctx
                    .out
                    .join("violations")
                    .join(format!("step-{}-x11-metator.json", ctx.step));
                let _ = fs::write(
                    &path,
                    serde_json::to_string_pretty(&met).unwrap_or_default(),
                );
            }
            result = violation(format!(
                "{prog}'s X11 window ({ident}) grew to {}x{} after {a} (largest output {largest} logical px; sizes {seen:?})",
                sz[0], sz[1]
            ));
            break;
        }
    }
    if let Some(i) = ctx.clients.iter().position(|c| c.id == id) {
        ctx.end_client(i, libc::SIGTERM);
    }
    result
}

fn settle_loop(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    if stubs_alive(ctx) > 3 {
        close_some(ctx, rng)?;
    }
    let app = open_stub(ctx, rng, true)?;
    let a = *rng.pick(&[
        "toggle-maximize",
        "toggle-fullscreen",
        "set-layout monocle",
        "set-layout columns",
        "toggle-mode",
        "cycle-column-width",
    ]);
    let args: Vec<&str> = std::iter::once("action").chain(a.split(' ')).collect();
    ctx.metator(&args)?;
    ctx.did(format!("{app}: {a}"));
    let st0 = ctx.state()?;
    match ctx.wait(&format!("settled after {a}"), S(15), |s| {
        s["settled"] == true
    }) {
        Ok((_, ms)) => {
            ctx.latency("settle", ms);
            Ok(())
        }
        Err(Fail::Violation(m)) => {
            let st = ctx.state()?;
            let frames = st["frames"]
                .as_u64()
                .unwrap_or(0)
                .saturating_sub(st0["frames"].as_u64().unwrap_or(0));
            let moving: Vec<Value> = arr(&st["windows"])
                .iter()
                .filter(|w| w["moving"] == true)
                .map(|w| json!([w["app_id"], w["rect"], w["content"], w["proposed"]]))
                .collect();
            violation(format!(
                "{m}: {frames} frames drawn meanwhile, wm {}, moving {moving:?}",
                st["wm"]
            ))
        }
        Err(e) => Err(e),
    }
}

fn notify_output(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    if !ctx.caps.notify_send {
        return skip("no notify-send");
    }
    let card = |ctx: &mut Ctx, what: &str| -> R<()> {
        let r = ctx.run(
            "notify-send",
            &["-a", "Soak", what, "where does it go"],
            S(15),
        );
        if !r.ok {
            return violation(format!("notify-send: {}", r.text()));
        }
        ctx.wait(&format!("the card of {what:?}"), S(15), |s| {
            layer_named(s, "victi-notifications").is_some()
        })?;
        ctx.shell_msg(&["notifications", "clear"])?;
        ctx.wait("the cards cleared", S(15), |s| {
            layer_named(s, "victi-notifications").is_none()
        })
        .map(|_| ())
    };
    let st = ctx.state()?;
    ctx.outputs_added += 1;
    let name = format!("SOAK-{}", ctx.outputs_added);
    let spec = output_spec(ctx, rng, &name, Some(layout_right(&st)));
    ctx.debug(&format!("output-add {spec}"))?;
    wait_outputs_agree(ctx, "after output-add")?;
    ctx.metator(&["action", "focus-output", &name])?;
    ctx.did(format!("added and focused {name}"));
    sleep(500);
    card(ctx, "on the new output")?;
    ctx.debug(&format!("output-remove {name}"))?;
    wait_outputs_agree(ctx, "after output-remove")?;
    ctx.did(format!("removed {name}"));
    card(ctx, "after its output went")
}

fn shell_notify(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    if !ctx.caps.notify_send {
        return skip("no notify-send");
    }
    let age = part_age(ctx, "victi-shell");
    if age < 12.0 {
        sleep(((12.0 - age) * 1000.0) as u64 + 100);
    }
    let Some(pid) = ctx.part_pid("victi-shell") else {
        return violation("no victi-shell running");
    };
    let starts = ctx.log.start_count("victi-shell");
    crate::env::kill_pid(
        pid,
        if rng.chance(0.5) {
            libc::SIGKILL
        } else {
            libc::SIGTERM
        },
    );
    ctx.killed("victi-shell");
    wait_start(ctx, "victi-shell", starts, S(30))?;
    ctx.wait("a bar again", S(40), |s| {
        layer_named(s, "victi-bar").is_some()
    })?;
    shell_whole(ctx, "after the supervisor came back")?;
    sleep(rng.range(0, 3000) as u64);
    let r = ctx.run(
        "notify-send",
        &["-a", "Soak", "After the shell came back", "a card"],
        S(15),
    );
    if !r.ok {
        return violation(format!("notify-send: {}", r.text()));
    }
    ctx.did("supervisor restarted, notification sent");
    let (_, ms) = ctx.wait("the card after the supervisor came back", S(15), |s| {
        layer_named(s, "victi-notifications").is_some()
    })?;
    ctx.latency("card-after-shell-restart", ms);
    ctx.shell_msg(&["notifications", "clear"])?;
    ctx.wait("the card cleared", S(15), |s| {
        layer_named(s, "victi-notifications").is_none()
    })
    .map(|_| ())
}

fn output_lock(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    output(ctx, rng)?;
    lock(ctx, rng)
}

fn selftest_hang(ctx: &mut Ctx, _rng: &mut Rng) -> R<()> {
    let Some(pid) = ctx.part_pid("limen") else {
        return violation("no limen");
    };
    crate::env::kill_pid(pid, libc::SIGSTOP);
    ctx.did(format!("limen {pid} stopped"));
    ctx.state().map(|_| ())
}

pub fn class(name: &str) -> Option<&'static Class> {
    CLASSES.iter().find(|c| c.name == name)
}

const S: fn(u64) -> Duration = Duration::from_secs;
const MS: fn(u64) -> Duration = Duration::from_millis;

fn arr(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn sleep(ms: u64) {
    std::thread::sleep(MS(ms));
}

fn visible_shells(st: &Value) -> usize {
    shells(st).iter().filter(|s| s["visible"] == true).count()
}

fn bar_names(st: &Value) -> Vec<String> {
    arr(&st["layers"])
        .iter()
        .filter(|l| l["mapped"] == true)
        .filter_map(|l| l["namespace"].as_str())
        .filter(|n| n.starts_with("victi-bar"))
        .map(String::from)
        .collect()
}

fn output_names(st: &Value) -> Vec<String> {
    arr(&st["outputs"])
        .iter()
        .filter_map(|o| o["name"].as_str().map(String::from))
        .collect()
}

fn mapped_windows(st: &Value) -> Vec<&Value> {
    arr(&st["windows"])
        .iter()
        .filter(|w| w["mapped"] == true)
        .collect()
}

fn focused_window(st: &Value) -> Option<&Value> {
    arr(&st["windows"]).iter().find(|w| w["focused"] == true)
}

fn capture_sessions(st: &Value) -> u64 {
    fn sum(v: &Value) -> u64 {
        match v {
            Value::Number(n) => n.as_u64().unwrap_or(0),
            Value::Object(m) => m.values().map(sum).sum(),
            Value::Array(a) => a.iter().map(sum).sum(),
            _ => 0,
        }
    }
    sum(&st["capture"]["outputs"]) + sum(&st["capture"]["windows"])
}

/// Before every step: nothing modal left over from the step before (it is
/// that step's failure if it is), modifiers up.
pub fn ensure_normal(ctx: &mut Ctx) -> R<()> {
    // Monitors the lock daemon powered off in an idle period: woken first.
    wake_if_dark(ctx)?;
    let st = ctx.state()?;
    if st["lock"]["locked"] == true {
        ctx.did("still locked: unlocking first");
        unlock(ctx, &mut Rng::new(ctx.step))?;
    }
    let st = ctx.state()?;
    if visible_shells(&st) > 0 {
        ctx.key(ESC)?;
        let gone = |ctx: &mut Ctx, what: &str| -> R<bool> {
            match ctx.wait(what, S(5), |s| visible_shells(s) == 0) {
                Ok(_) => Ok(true),
                Err(Fail::Violation(_)) => Ok(false),
                Err(e) => Err(e),
            }
        };
        if !gone(ctx, "the overview or switcher gone after Escape")? {
            // The switcher's own way out (Escape while Alt is held), then
            // the overview's key twice.
            ctx.press(LEFTALT)?;
            ctx.key(TAB)?;
            sleep(300);
            ctx.key(ESC)?;
            ctx.release(LEFTALT)?;
            if !gone(ctx, "the switcher gone after Alt+Tab, Escape")? {
                ctx.metator(&["action", "toggle-overview"])?;
                sleep(1000);
                ctx.metator(&["action", "toggle-overview"])?;
                if !gone(
                    ctx,
                    "the shell surfaces gone after the overview's key twice",
                )? {
                    let st = ctx.state()?;
                    let stuck: Vec<Value> = shells(&st)
                        .iter()
                        .filter(|s| s["visible"] == true)
                        .cloned()
                        .collect();
                    let first = ctx
                        .unexpected_seen
                        .insert("stuck-shell".into(), 1)
                        .is_none();
                    ctx.did(format!("a shell surface stays on screen: {stuck:?}"));
                    if first {
                        let path = ctx
                            .out
                            .join("violations")
                            .join(format!("step-{}-stuck-shell.json", ctx.step));
                        let _ =
                            fs::write(&path, serde_json::to_string_pretty(&st).unwrap_or_default());
                        return violation(format!(
                            "a shell surface of metator's stays on screen ({stuck:?}): Escape, Alt+Tab Escape and the overview's key twice do not take it away"
                        ));
                    }
                }
            }
        }
    }
    if layer_named(&st, "victi-launcher").is_some() {
        ctx.key(ESC)?;
        let _ = ctx.wait("the launcher gone after Escape", S(5), |s| {
            layer_named(s, "victi-launcher").is_none()
        });
    }
    Ok(())
}

/// After a failed step: every key and button up, Escape.
pub fn recover(ctx: &mut Ctx) -> R<()> {
    for m in MODIFIERS {
        ctx.release(m)?;
    }
    ctx.button(BTN_LEFT, false)?;
    ctx.button(BTN_RIGHT, false)?;
    ctx.key(ESC)?;
    sleep(200);
    match ensure_normal(ctx) {
        Err(Fail::Violation(_)) | Err(Fail::Skip(_)) | Ok(()) => Ok(()),
        Err(e) => Err(e),
    }
}

// ---------------------------------------------------------------- windows

fn stub_args(ctx: &Ctx, rng: &mut Rng, app_id: &str) -> Vec<String> {
    let mut args = vec!["--window".to_string(), format!("{app_id}={}", rng.color())];
    match rng.below(10) {
        0 | 1 => args.extend(["--pattern".into(), "stripes".into()]),
        2 => args.extend(["--pattern".into(), "showcase".into()]),
        3 => {
            // Translucent with glass.
            args[1] = format!("{app_id}=80{}", rng.color());
            args.extend([
                "--material".into(),
                format!(
                    "inset=0;radius={};blur={};frost=0.{}",
                    rng.range(0, 16),
                    rng.range(2, 24),
                    rng.range(1, 9)
                ),
            ]);
        }
        _ => {}
    }
    if rng.chance(0.15) {
        args.extend(["--subsurface".into(), rng.color()]);
        if rng.chance(0.5) {
            args.extend([
                "--subsurface-offset".into(),
                format!("{},{}", rng.range(-8, 8), rng.range(-8, 8)),
            ]);
        }
    }
    // VICTI_SOAK_POPUP=1: every stub with its popup (a loop that isolates
    // a close button pressed on a window with one open).
    if rng.chance(0.1) || std::env::var_os("VICTI_SOAK_POPUP").is_some() {
        args.extend(["--popup".into(), rng.color()]);
    }
    // Size hints: columns honour them (and settle).
    match rng.below(20) {
        0 => args.extend([
            "--min-size".into(),
            format!("{}x{}", rng.range(300, 900), rng.range(0, 500)),
        ]),
        1 => args.extend([
            "--max-size".into(),
            format!("{}x{}", rng.range(200, 600), rng.range(150, 500)),
        ]),
        2 => args.extend([
            "--min-size-after".into(),
            format!("{},{}x0", rng.range(1, 4), rng.range(500, 1100)),
        ]),
        _ => {}
    }
    // dmabuf stubs take ~200 MiB of the card each (a Vulkan device of
    // their own); the card may be shared with a running desktop: at most
    // three at once.
    let dmabufs = ctx
        .clients
        .iter()
        .filter(|c| c.kind == "stub")
        .filter(|c| {
            fs::read(format!("/proc/{}/cmdline", c.pid()))
                .is_ok_and(|b| b.windows(8).any(|w| w == b"--dmabuf"))
        })
        .count();
    if ctx.gpu && dmabufs < 3 && rng.chance(0.3) {
        args.push("--dmabuf".into());
        if rng.chance(0.4) {
            args.extend([
                "--dmabuf-format".into(),
                rng.pick(&["AR24", "XR24", "AB24", "XB24", "AB30", "XB30"])
                    .to_string(),
            ]);
        }
    }
    args
}

/// Starts a stub window; with `wait`, waits until limen shows it and
/// records the time to its first frame on screen.
fn open_stub(ctx: &mut Ctx, rng: &mut Rng, wait: bool) -> R<String> {
    ctx.next_id += 1;
    let app_id = format!("s{}", ctx.next_id);
    let args = stub_args(ctx, rng, &app_id);
    if args.len() == 2 && args[1].len() == app_id.len() + 7 {
        // One plain colour, nothing over it: its colour tells it on screen.
        ctx.plain_colours
            .insert(app_id.clone(), args[1][app_id.len() + 1..].to_string());
    }
    let stub = ctx.bin.stub_client.clone();
    let mut c = ctx.env.command(&stub);
    c.args(&args);
    let started = Instant::now();
    ctx.spawn("stub", c, Some(app_id.clone()), None, false)?;
    ctx.did(format!("open {app_id} {}", args[2..].join(" ")));
    if wait {
        let id = app_id.clone();
        match ctx.wait(&format!("window {app_id} shown"), S(30), move |st| {
            window(st, &id).is_some_and(|w| w["visible"] == true && w["mapped"] == true)
        }) {
            Ok(_) => {
                let ms = started.elapsed().as_secs_f64() * 1000.0;
                ctx.latency("first-frame", ms);
            }
            Err(Fail::Violation(m)) => {
                // Did the client die?
                if let Some(i) = ctx.client_of(&app_id)
                    && let Ok(Some(status)) = ctx.clients[i].child.try_wait()
                {
                    let log = fs::read_to_string(&ctx.clients[i].log).unwrap_or_default();
                    return violation(format!(
                        "{m}; stub-client exited {status}: {}",
                        log.lines().rev().take(3).collect::<Vec<_>>().join(" | ")
                    ));
                }
                return violation(m);
            }
            Err(e) => return Err(e),
        }
    }
    Ok(app_id)
}

fn stubs_alive(ctx: &mut Ctx) -> usize {
    ctx.reap();
    ctx.clients.iter().filter(|c| c.kind == "stub").count()
}

fn window_open(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    if stubs_alive(ctx) >= 24 {
        return close_some(ctx, rng);
    }
    open_stub(ctx, rng, true).map(|_| ())
}

/// Closes a window of the soak's: one of the ways a person does it.
fn close_some(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    let st = ctx.state()?;
    let focused = focused_window(&st).and_then(|w| w["app_id"].as_str().map(String::from));
    let way = rng.below(10);
    match (way, focused) {
        (0..=2, Some(app)) => {
            ctx.did(format!("Super+Q on {app}"));
            ctx.chord(&[LEFTMETA], Q)?;
            wait_window_gone(ctx, &app, &st)
        }
        (3..=4, Some(app)) => {
            ctx.did(format!("close-window on {app}"));
            ctx.metator(&["action", "close-window"])?;
            wait_window_gone(ctx, &app, &st)
        }
        (5, Some(app)) if decoration(&st, &app).is_some() && is_titled(&st, &app) => {
            // Where the button is once nothing moves: a window still on
            // its way (a layout change a step ago) is not where its frame
            // was a moment before.
            ctx.settle(S(5))?;
            let st = ctx.state()?;
            let Some(d) = decoration(&st, &app).filter(|_| is_titled(&st, &app)) else {
                return skip(format!("{app} has no title bar any more"));
            };
            let (x, y) = title_button(&st, &app, d, 0);
            if let Some(why) = click_blocked(&st, &app, x, y) {
                return skip(format!(
                    "{app}'s close button at {x:.0},{y:.0} cannot be clicked: {why}"
                ));
            }
            ctx.did(format!(
                "close button of {app} at {x:.0},{y:.0} (settled {}, window moving {})",
                st["settled"],
                window(&st, &app).map_or(Value::Null, |w| w["moving"].clone())
            ));
            ctx.click(x, y, BTN_LEFT)?;
            ctx.pointer(10.0, 300.0)?;
            wait_window_gone(ctx, &app, &st)
        }
        _ => {
            let stubs: Vec<usize> = (0..ctx.clients.len())
                .filter(|i| ctx.clients[*i].kind == "stub")
                .collect();
            if stubs.is_empty() {
                return skip("no stub window to close");
            }
            let i = *rng.pick(&stubs);
            let app = ctx.clients[i].app_id.clone().unwrap_or_default();
            let sig = if rng.chance(0.3) {
                libc::SIGKILL
            } else {
                libc::SIGTERM
            };
            ctx.did(format!(
                "kill {app} ({})",
                if sig == libc::SIGKILL { "KILL" } else { "TERM" }
            ));
            ctx.end_client(i, sig);
            ctx.wait(
                &format!("{app} gone after its client was killed"),
                S(10),
                |s| window(s, &app).is_none(),
            )
            .map(|_| ())
        }
    }
}

fn is_titled(st: &Value, app: &str) -> bool {
    let (Some(w), Some(d)) = (window(st, app), decoration(st, app)) else {
        return false;
    };
    let c = rect(&w["rect"]);
    c[1] - (d[1] + victi_scenarios::FRAME_REACH) > 16
}

/// The centre of a title bar button: `index` 0 is the outermost on the
/// right (close in the default layout), 1 maximize, 2 minimize.
fn title_button(st: &Value, app: &str, d: [i32; 4], index: i32) -> (f64, f64) {
    let reach = victi_scenarios::FRAME_REACH;
    let c = window(st, app)
        .map(|w| rect(&w["rect"]))
        .unwrap_or([0, 0, 0, 0]);
    let title = (c[1] - (d[1] + reach)).max(16);
    let button = (title - 8).max(12);
    let outer_w = d[2] - 2 * reach;
    let x = d[0] + reach + outer_w - 6 - button - index * (button + 4);
    let y = d[1] + reach + (title - button) / 2;
    (f64::from(x + button / 2), f64::from(y + button / 2))
}

/// Why a click at `x`,`y` cannot reach `app`'s frame there, if it cannot:
/// the point is on no output (limen keeps the pointer on its outputs, so
/// the press lands elsewhere), a notification card or the launcher is over
/// it, or another window is drawn above it. Five missed close buttons
/// in one soak's walks were all of these, none metator's.
fn click_blocked(st: &Value, app: &str, x: f64, y: f64) -> Option<String> {
    let inside = |q: [i32; 4]| {
        x >= f64::from(q[0])
            && x < f64::from(q[0] + q[2])
            && y >= f64::from(q[1])
            && y < f64::from(q[1] + q[3])
    };
    if !arr(&st["outputs"]).iter().any(|o| inside(rect(&o["rect"]))) {
        return Some("the point is on no output".into());
    }
    for l in arr(&st["layers"]) {
        if l["mapped"] != true || l["hidden"] == true {
            continue;
        }
        let name = l["namespace"].as_str().unwrap_or("");
        let [lx, ly, _, _] = rect(&l["rect"]);
        let covered = if name == "victi-notifications" {
            arr(&l["glass"]).iter().any(|g| {
                let r = &g["rect"];
                let n = |i: usize| r[i].as_f64().unwrap_or(0.0).round() as i32;
                inside([lx + n(0), ly + n(1), n(2), n(3)])
            })
        } else {
            name.starts_with("victi-launcher") && inside(rect(&l["rect"]))
        };
        if covered {
            return Some(format!("{name} is over it"));
        }
    }
    let me = window(st, app)?;
    let my_stack = me["stack"].as_i64().unwrap_or(-1);
    arr(&st["windows"])
        .iter()
        .filter(|w| w["visible"] == true && w["stack"].as_i64().unwrap_or(-1) > my_stack)
        .find(|w| {
            let [wx, wy, ww, wh] = rect(&w["rect"]);
            let framed = arr(&w["decorations"])
                .first()
                .map_or([wx, wy, ww, wh], |d| {
                    let n = |v: &Value| v.as_f64().unwrap_or(0.0).round() as i32;
                    [
                        wx + n(&d["offset"][0]),
                        wy + n(&d["offset"][1]),
                        n(&d["size"][0]),
                        n(&d["size"][1]),
                    ]
                });
            inside([wx, wy, ww, wh]) || inside(framed)
        })
        .map(|w| format!("{} is drawn over it", w["app_id"].as_str().unwrap_or("?")))
}

/// Waits until the window is gone, if it is one that goes when asked.
fn wait_window_gone(ctx: &mut Ctx, app: &str, before: &Value) -> R<()> {
    let ours = ctx
        .client_of(app)
        .is_some_and(|i| ctx.clients[i].kind == "stub");
    let launched = app == "launched";
    // The focused one of that app id (there can be several "launched").
    let id = arr(&before["windows"])
        .iter()
        .find(|w| w["focused"] == true && w["app_id"] == app)
        .or_else(|| window(before, app))
        .and_then(|w| w["identifier"].as_str().map(String::from));
    let Some(id) = id else { return Ok(()) };
    let res = ctx.wait(&format!("{app} ({id}) closed"), S(10), |s| {
        !arr(&s["windows"])
            .iter()
            .any(|w| w["identifier"] == id.as_str())
    });
    match res {
        Ok(_) => {
            if ours {
                // The stub exits once its window is closed.
                let deadline = Instant::now() + S(5);
                loop {
                    ctx.reap();
                    if ctx.client_of(app).is_none() {
                        break;
                    }
                    if Instant::now() > deadline {
                        return violation(format!(
                            "{app}'s window closed but stub-client did not exit within 5 s"
                        ));
                    }
                    sleep(50);
                }
            }
            Ok(())
        }
        Err(Fail::Violation(m)) if ours || launched => violation(m),
        // A real program may ask before it closes (or not close at all).
        Err(Fail::Violation(m)) => {
            ctx.did(format!("not closed (a real program): {m}"));
            Ok(())
        }
        Err(e) => Err(e),
    }
}

fn window_close(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    if stubs_alive(ctx) == 0 && mapped_windows(&ctx.state()?).is_empty() {
        return skip("no window to close");
    }
    close_some(ctx, rng)?;
    if ctx.settle(S(5))? {
        pointer_focus_check(ctx)?;
    }
    Ok(())
}

fn window_fast(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    let n = rng.range(1, 4);
    let mut gone = Vec::new();
    for _ in 0..n {
        ctx.next_id += 1;
        let app_id = format!("f{}", ctx.next_id);
        let args = stub_args(ctx, rng, &app_id);
        let stub = ctx.bin.stub_client.clone();
        let mut c = ctx.env.command(&stub);
        c.args(&args);
        let i = ctx.spawn("stub", c, Some(app_id.clone()), None, false)?;
        let wait = rng.range(0, 300) as u64;
        sleep(wait);
        let sig = if rng.chance(0.5) {
            libc::SIGKILL
        } else {
            libc::SIGTERM
        };
        ctx.did(format!("{app_id} killed after {wait} ms"));
        ctx.end_client(i, sig);
        gone.push(app_id);
    }
    ctx.wait("the fast windows gone", S(10), move |s| {
        gone.iter().all(|a| window(s, a).is_none())
    })
    .map(|_| ())
}

fn open_close(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    let app = open_stub(ctx, rng, true)?;
    if rng.chance(0.5) {
        ctx.settle(S(5))?;
    }
    let st = ctx.state()?;
    let focused = focused_window(&st).and_then(|w| w["app_id"].as_str()) == Some(app.as_str());
    match rng.below(3) {
        0 if focused => {
            ctx.chord(&[LEFTMETA], Q)?;
            ctx.did("Super+Q");
            wait_window_gone(ctx, &app, &st)
        }
        1 if focused => {
            ctx.metator(&["action", "close-window"])?;
            ctx.did("close-window");
            wait_window_gone(ctx, &app, &st)
        }
        _ => {
            let i = ctx.client_of(&app).unwrap();
            ctx.end_client(i, libc::SIGTERM);
            ctx.did("SIGTERM");
            ctx.wait(&format!("{app} gone"), S(10), |s| window(s, &app).is_none())
                .map(|_| ())
        }
    }
}

fn window_burst(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    let n = 50;
    let mut ids = Vec::new();
    for _ in 0..n {
        ids.push(open_stub(ctx, rng, false)?);
    }
    ctx.detail.clear();
    ctx.did(format!("{n} stubs started"));
    let want = ids.clone();
    let (_, ms) = ctx.wait("50 windows mapped", S(120), move |s| {
        want.iter()
            .all(|a| window(s, a).is_some_and(|w| w["mapped"] == true))
    })?;
    ctx.latency("burst-50-mapped", ms);
    ctx.settle(S(30))?;
    for a in &ids {
        if let Some(i) = ctx.client_of(a) {
            let pid = ctx.clients[i].pid();
            crate::env::kill_group(pid, libc::SIGTERM);
        }
    }
    let want = ids.clone();
    let (_, ms) = ctx.wait("50 windows gone", S(60), move |s| {
        want.iter().all(|a| window(s, a).is_none())
    })?;
    ctx.latency("burst-50-gone", ms);
    ctx.reap();
    Ok(())
}

/// What the real programs are and how they run.
fn window_real(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    ctx.reap();
    let real = ctx
        .clients
        .iter()
        .filter(|c| c.kind.starts_with("real-"))
        .count();
    let busy = ctx.clients.iter().filter(|c| c.busy).count();
    if real >= 4 {
        // End the oldest instead.
        let i = ctx
            .clients
            .iter()
            .position(|c| c.kind.starts_with("real-"))
            .unwrap();
        ctx.did(format!("ended {}", ctx.clients[i].kind));
        ctx.end_client(i, libc::SIGTERM);
        return Ok(());
    }
    let caps = ctx.caps.clone();
    let mut options: Vec<&str> = Vec::new();
    if caps.foot {
        options.extend(["foot", "foot"]);
    }
    if caps.zenity {
        options.extend(["zenity", "zenity"]);
    }
    if caps.designer {
        options.push("designer");
    }
    if busy < 2 {
        if caps.glxgears {
            options.push("glxgears");
        }
        if caps.vkcube {
            options.push("vkcube");
        }
    }
    if caps.xterm {
        options.push("xterm");
    }
    // VICTI_SOAK_REAL=zenity (foot, designer, glxgears, vkcube, xterm): only that one.
    if let Ok(only) = std::env::var("VICTI_SOAK_REAL") {
        options.retain(|o| *o == only.as_str());
    }
    if options.is_empty() {
        return skip("no real programs installed");
    }
    let which = *rng.pick(&options);
    let before = mapped_windows(&ctx.state()?).len();
    ctx.next_id += 1;
    let n = ctx.next_id;
    let (cmd, life, busy, kind) = match which {
        "foot" => {
            let lines = rng.range(2000, 40000);
            let mut c = ctx.env.command("foot");
            c.args([
                "--app-id",
                &format!("soak-foot-{n}"),
                "sh",
                "-c",
                &format!(
                    "i=0; while [ $i -lt {lines} ]; do echo \"line $i $(date +%s%N) the quick brown fox\"; i=$((i+1)); done; sleep 600"
                ),
            ]);
            (c, rng.range(10, 60), true, "real-foot")
        }
        "zenity" => {
            let mut c = ctx.env.command("zenity");
            let kind = *rng.pick(&[
                "--info",
                "--question",
                "--warning",
                "--entry",
                "--progress",
                "--calendar",
            ]);
            c.arg(kind);
            match kind {
                "--progress" => {
                    c.arg("--pulsate");
                }
                "--entry" => {
                    c.arg("--entry-text=soak");
                }
                _ => {}
            }
            c.arg(format!(
                "--text=Soak dialog {n}: {}",
                "lorem ipsum ".repeat(rng.range(1, 20) as usize)
            ));
            if !ctx.gpu {
                c.env("GSK_RENDERER", "cairo");
            }
            c.env("GTK_A11Y", "none")
                .env("XDG_CURRENT_DESKTOP", "victi");
            (c, rng.range(5, 30), kind == "--progress", "real-zenity")
        }
        "designer" => {
            let mut c = ctx.env.command("designer6");
            c.env("QT_QPA_PLATFORM", "wayland")
                .env("QT_QPA_PLATFORMTHEME", "xdgdesktopportal")
                .env("XDG_CURRENT_DESKTOP", "victi");
            (c, rng.range(15, 45), false, "real-designer")
        }
        "glxgears" => {
            let Some(c) = ctx.env.x_command("glxgears") else {
                return skip("no X display");
            };
            (c, rng.range(8, 25), true, "real-glxgears")
        }
        "vkcube" => {
            let mut c = ctx.env.command("vkcube");
            c.args(["--wsi", "wayland"]);
            (c, rng.range(5, 15), true, "real-vkcube")
        }
        _ => {
            let Some(mut c) = ctx.env.x_command("xterm") else {
                return skip("no X display");
            };
            c.args(["-e", "sh", "-c", "seq 1 20000; sleep 600"]);
            (c, rng.range(8, 30), true, "real-xterm")
        }
    };
    let started = Instant::now();
    let i = ctx.spawn(kind, cmd, None, Some(S(life as u64)), busy)?;
    ctx.did(format!("{kind} for {life} s"));
    let res = ctx.wait(&format!("{kind}'s window"), S(45), |s| {
        mapped_windows(s).len() > before
    });
    match res {
        Ok(_) => {
            ctx.latency(
                &format!("first-frame-{}", &kind[5..]),
                started.elapsed().as_secs_f64() * 1000.0,
            );
            Ok(())
        }
        Err(Fail::Violation(m)) => {
            let exited = ctx.clients.get(i).map(|c| {
                let log = fs::read_to_string(&c.log).unwrap_or_default();
                log.lines().rev().take(4).collect::<Vec<_>>().join(" | ")
            });
            violation(format!("{m} (log: {})", exited.unwrap_or_default()))
        }
        Err(e) => Err(e),
    }
}

// ---------------------------------------------------------------- input

const FOCUS_CHORDS: &[(&[u32], u32, &str)] = &[
    (&[LEFTMETA], LEFT, "Super+Left"),
    (&[LEFTMETA], RIGHT, "Super+Right"),
    (&[LEFTMETA], UP, "Super+Up"),
    (&[LEFTMETA], DOWN, "Super+Down"),
    (&[LEFTMETA, LEFTSHIFT], LEFT, "Super+Shift+Left"),
    (&[LEFTMETA, LEFTSHIFT], RIGHT, "Super+Shift+Right"),
    (&[LEFTMETA], LEFTBRACE, "Super+["),
    (&[LEFTMETA], RIGHTBRACE, "Super+]"),
    (&[LEFTMETA], DOT, "Super+."),
    (&[LEFTMETA], EQUAL, "Super+="),
    (&[LEFTMETA], MINUS, "Super+-"),
];

const FOCUS_ACTIONS: &[&str] = &[
    // metator's strip verbs and the rest.
    "focus-column-first",
    "focus-column-last",
    "focus-column-right-or-first",
    "focus-column-left-or-last",
    "focus-left-or-output",
    "focus-right-or-output",
    "focus-up-or-workspace",
    "focus-down-or-workspace",
    "focus-down-or-left",
    "focus-up-or-right",
    "focus-window-top",
    "focus-window-bottom",
    "focus-window-previous",
    "focus-floating",
    "focus-tiling",
    "switch-focus-floating-tiling",
    "move-window-to-floating",
    "move-window-to-tiling",
    "move-column-to-first",
    "move-column-to-last",
    "move-window-up-or-to-workspace-up",
    "move-window-down-or-to-workspace-down",
    "move-column-left-or-to-output-left",
    "move-column-right-or-to-output-right",
    "consume-or-expel-left",
    "consume-or-expel-right",
    "centre-visible-columns",
    "expand-column-to-available-width",
    "reset-window-height",
    "move-workspace-up",
    "move-workspace-down",
    "focus-output-next",
    "focus-output-previous",
    "move-window-to-output-next",
    "move-column-to-output-previous",
    "move-workspace-to-output-next",
    "set-column-width +10%",
    "set-column-width -10%",
    "set-column-width 50%",
    "set-window-height -10%",
    "set-window-height +10%",
    "move-window-to-workspace 2",
    "move-column-to-workspace 3",
    "focus-column 2",
    "move-column-to-index 1",
    "move-workspace-to-index 1",
    "swap-left",
    "swap-right",
    "swap-up",
    "swap-down",
    "cycle-column-width",
    "cycle-column-width-back",
    "centre-column",
    "toggle-tabbed-column",
    "increase-masters",
    "decrease-masters",
    "rotate-layout",
    "focus-left",
    "focus-right",
    "consume-into-column-left",
    "expel-from-column",
];

fn focus_keys(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    let n = rng.range(1, 6);
    for _ in 0..n {
        if rng.chance(0.6) {
            let (mods, key, name) = *rng.pick(FOCUS_CHORDS);
            ctx.chord(mods, key)?;
            ctx.did(name);
        } else {
            let a = *rng.pick(FOCUS_ACTIONS);
            let args: Vec<&str> = std::iter::once("action").chain(a.split(' ')).collect();
            ctx.metator(&args)?;
            ctx.did(a);
        }
        if rng.chance(0.5) {
            sleep(rng.range(0, 150) as u64);
        }
    }
    // A key to a state change: Super+Left/Right and the focus moving.
    if rng.chance(0.3) {
        key_latency(ctx)?;
    }
    if !ctx.settle(S(10))? {
        ctx.did("not settled 10 s after");
    }
    Ok(())
}

/// The time from an injected key to metator's state saying it happened:
/// Super+2 then Super+1 (or back), each waited for in metator's state.
fn key_latency(ctx: &mut Ctx) -> R<()> {
    let st = ctx.metator_state()?;
    let active = |st: &Value| -> Option<i64> {
        let focused = arr(&st["outputs"])
            .iter()
            .find(|o| o["focused"] == true)
            .or_else(|| arr(&st["outputs"]).first())?;
        arr(&focused["workspaces"])
            .iter()
            .find(|w| w["active"] == true)
            .and_then(|w| w["index"].as_i64())
    };
    let count = arr(&st["outputs"])
        .iter()
        .find(|o| o["focused"] == true)
        .or_else(|| arr(&st["outputs"]).first())
        .map_or(0, |o| arr(&o["workspaces"]).len());
    if count < 2 {
        // One (empty) workspace: Super+2 rightly stays on it.
        return Ok(());
    }
    let from = active(&st).unwrap_or(1);
    let to = if from == 1 { 2 } else { 1 };
    let start = Instant::now();
    ctx.chord(&[LEFTMETA], digit(to as u32))?;
    loop {
        let now = ctx.metator_state()?;
        if active(&now) == Some(to) {
            break;
        }
        if start.elapsed() > S(10) {
            return violation(format!(
                "Super+{to}: metator still shows workspace {:?} after 10 s",
                active(&now)
            ));
        }
        sleep(5);
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    ctx.latency("key-to-wm-state", ms);
    // And until limen has drawn it.
    let (_, settle_ms) = ctx.wait("settled after the workspace key", S(15), |s| {
        s["settled"] == true
    })?;
    ctx.latency("key-to-settled", ms + settle_ms);
    ctx.chord(&[LEFTMETA], digit(from as u32))?;
    ctx.did(format!("key latency {ms:.0} ms"));
    Ok(())
}

fn pointer(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    let st = ctx.state()?;
    let out = rect(&st["output"]["rect"]);
    let (ox, oy, ow, oh) = (out[0] as f64, out[1] as f64, out[2] as f64, out[3] as f64);
    let wins: Vec<String> = mapped_windows(&st)
        .iter()
        .filter(|w| w["visible"] == true)
        .filter_map(|w| w["app_id"].as_str().map(String::from))
        .collect();
    match rng.below(6) {
        0 | 1 if !wins.is_empty() => {
            // A title bar dragged (or the content with Super held).
            let app = rng.pick(&wins).clone();
            let Some(d) = decoration(&st, &app) else {
                return skip("no frame to drag");
            };
            let reach = f64::from(victi_scenarios::FRAME_REACH);
            let titled = is_titled(&st, &app);
            let with_super = !titled || rng.chance(0.3);
            let (x, y) = if with_super {
                let c = rect(&window(&st, &app).unwrap()["rect"]);
                (f64::from(c[0] + c[2] / 2), f64::from(c[1] + c[3] / 2))
            } else {
                (
                    f64::from(d[0]) + reach + f64::from(d[2]) * 0.3,
                    f64::from(d[1]) + reach + 10.0,
                )
            };
            let (dx, dy) = (rng.range(-300, 300) as f64, rng.range(-200, 200) as f64);
            ctx.did(format!(
                "drag {app} by {dx},{dy}{}",
                if with_super { " with Super" } else { "" }
            ));
            drag(ctx, x, y, dx, dy, with_super, BTN_LEFT, rng.range(3, 12))?;
        }
        2 if !wins.is_empty() => {
            // Resize: a frame's corner, or Super+right drag.
            let app = rng.pick(&wins).clone();
            let Some(d) = decoration(&st, &app) else {
                return skip("no frame to resize");
            };
            let (dx, dy) = (rng.range(-150, 200) as f64, rng.range(-150, 200) as f64);
            if rng.chance(0.5) {
                let x = f64::from(d[0] + d[2]) - 4.0;
                let y = f64::from(d[1] + d[3]) - 4.0;
                ctx.did(format!("corner of {app} by {dx},{dy}"));
                drag(ctx, x, y, dx, dy, false, BTN_LEFT, rng.range(3, 10))?;
            } else {
                let c = rect(&window(&st, &app).unwrap()["rect"]);
                let (x, y) = (
                    f64::from(c[0] + c[2] * 3 / 4),
                    f64::from(c[1] + c[3] * 3 / 4),
                );
                ctx.did(format!("Super+right drag {app} by {dx},{dy}"));
                drag(ctx, x, y, dx, dy, true, BTN_RIGHT, rng.range(3, 10))?;
            }
        }
        3 => {
            // Wander, and the wheel over the bar's workspaces.
            for _ in 0..rng.range(3, 20) {
                ctx.pointer(ox + rng.float() * ow, oy + rng.float() * oh)?;
            }
            if let Some(bar) = layer_named(&st, "victi-bar") {
                let r = rect(&bar["rect"]);
                ctx.pointer(f64::from(r[0] + 30), f64::from(r[1] + r[3] / 2))?;
                sleep(100);
                let v = if rng.chance(0.5) { 15 } else { -15 };
                ctx.debug(&format!("axis vertical {v}"))?;
                ctx.did(format!("wheel {v} over the workspaces"));
            }
        }
        4 if !wins.is_empty() => {
            // Clicks into windows (focus by click), scrolls in them.
            for _ in 0..rng.range(1, 4) {
                let app = rng.pick(&wins).clone();
                if let Some(w) = window(&st, &app) {
                    let c = rect(&w["rect"]);
                    let x = f64::from(c[0]) + rng.float() * f64::from(c[2].max(1));
                    let mut y = f64::from(c[1]) + rng.float() * f64::from(c[3].max(1));
                    // Not where the dock comes up (the bottom of an output):
                    // a click there is the dock's, not the window's.
                    if let Some(o) =
                        arr(&st["outputs"])
                            .iter()
                            .map(|o| rect(&o["rect"]))
                            .find(|o| {
                                x >= f64::from(o[0])
                                    && x < f64::from(o[0] + o[2])
                                    && y >= f64::from(o[1])
                                    && y < f64::from(o[1] + o[3])
                            })
                    {
                        y = y.min(f64::from(o[1] + o[3] - 140)).max(f64::from(c[1]));
                    }
                    ctx.click(x, y, BTN_LEFT)?;
                    ctx.debug(&format!("scroll 0 {}", rng.range(-40, 40)))?;
                    ctx.did(format!("click in {app}"));
                }
            }
        }
        _ => {
            ctx.pointer(ox + rng.float() * ow, oy + oh * 0.6)?;
            ctx.debug(&format!(
                "motion {} {}",
                rng.range(-50, 50),
                rng.range(-50, 50)
            ))?;
            ctx.did("motion");
        }
    }
    ctx.settle(S(10))?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn drag(
    ctx: &mut Ctx,
    x: f64,
    y: f64,
    dx: f64,
    dy: f64,
    with_super: bool,
    button: u32,
    steps: i64,
) -> R<()> {
    ctx.pointer(x, y)?;
    sleep(50);
    if with_super {
        ctx.press(LEFTMETA)?;
    }
    ctx.button(button, true)?;
    for i in 1..=steps {
        let f = i as f64 / steps as f64;
        ctx.pointer(x + dx * f, y + dy * f)?;
        sleep(16);
    }
    ctx.button(button, false)?;
    if with_super {
        ctx.release(LEFTMETA)?;
    }
    Ok(())
}

const LAYOUTS: &[&str] = &[
    "columns",
    "master-stack",
    "monocle",
    "grid",
    "spiral",
    "dwindle",
];

fn layout(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    match rng.below(5) {
        0 | 1 => {
            let before = ctx.metator_state()?["mode"].clone();
            if rng.chance(0.4) {
                ctx.chord(&[LEFTMETA], SPACE)?;
                ctx.did("Super+Space");
            } else if rng.chance(0.5) {
                ctx.metator(&["action", "toggle-mode"])?;
                ctx.did("toggle-mode");
            } else {
                let to = *rng.pick(&["scrolling", "tiling", "stacking"]);
                if before == to {
                    return Ok(());
                }
                ctx.metator(&["action", "set-mode", to])?;
                ctx.did(format!("set-mode {to}"));
            }
            let start = Instant::now();
            loop {
                let now = ctx.metator_state()?["mode"].clone();
                if now != before {
                    ctx.did(format!("mode {before} -> {now}"));
                    break;
                }
                if start.elapsed() > S(10) {
                    return violation(format!("the mode is still {before} 10 s after toggling it"));
                }
                sleep(10);
            }
            ctx.latency("mode-toggle", start.elapsed().as_secs_f64() * 1000.0);
        }
        2 | 3 => {
            let l = *rng.pick(LAYOUTS);
            ctx.metator(&["action", "set-layout", l])?;
            ctx.did(format!("set-layout {l}"));
            // A tiling layout is tiling mode; columns are scrolling mode.
            let mode = if l == "columns" {
                "scrolling"
            } else {
                "tiling"
            };
            let start = Instant::now();
            loop {
                let st = ctx.metator_state()?;
                if st["layout"] == l && st["mode"] == mode {
                    break;
                }
                if start.elapsed() > S(10) {
                    return violation(format!(
                        "layout is {} (mode {}) 10 s after set-layout {l}",
                        st["layout"], st["mode"]
                    ));
                }
                sleep(10);
            }
        }
        _ => {
            let a = if rng.chance(0.5) {
                "next-layout"
            } else {
                "previous-layout"
            };
            // A cycle key never leaves the mode it is pressed in.
            let before = ctx.metator_state()?["mode"].clone();
            ctx.metator(&["action", a])?;
            ctx.did(a);
            if !ctx.settle(S(15))? {
                ctx.did("not settled 15 s after");
            }
            let after = ctx.metator_state()?["mode"].clone();
            if after != before {
                return violation(format!("{a} changed the mode from {before} to {after}"));
            }
            return Ok(());
        }
    }
    if !ctx.settle(S(15))? {
        ctx.did("not settled 15 s after");
    }
    Ok(())
}

fn mode_burst(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    // A loop of bursts keeps windows (with frames) to toggle between modes.
    while ctx.looping && stubs_alive(ctx) < 10 {
        open_stub(ctx, rng, true)?;
    }
    let before = ctx.metator_state()?["mode"].clone();
    // A multiple of three: scrolling, tiling, stacking, and round again.
    let n = 51;
    let by_key = rng.chance(0.5);
    for _ in 0..n {
        if by_key {
            ctx.chord(&[LEFTMETA], SPACE)?;
        } else {
            ctx.metator(&["action", "toggle-mode"])?;
        }
    }
    ctx.did(format!(
        "{n} toggles by {}",
        if by_key { "key" } else { "socket" }
    ));
    let (_, ms) = ctx.wait("settled after 51 mode toggles", S(60), |s| {
        s["settled"] == true
    })?;
    ctx.latency("mode-burst-settled", ms);
    let after = ctx.metator_state()?["mode"].clone();
    if after != before {
        return violation(format!(
            "after {n} toggles the mode is {after}, was {before}"
        ));
    }
    Ok(())
}

fn workspace(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    match rng.below(8) {
        0 | 1 => {
            let n = rng.range(1, 5) as u32;
            ctx.chord(&[LEFTMETA], digit(n))?;
            ctx.did(format!("Super+{n}"));
        }
        2 => {
            let n = rng.range(1, 5);
            ctx.metator(&["action", "focus-workspace", &n.to_string()])?;
            ctx.did(format!("focus-workspace {n}"));
        }
        3 => {
            let up = rng.chance(0.5);
            ctx.chord(&[LEFTMETA], if up { PAGEUP } else { PAGEDOWN })?;
            ctx.did(if up {
                "Super+Page_Up"
            } else {
                "Super+Page_Down"
            });
        }
        4 => {
            let up = rng.chance(0.5);
            ctx.chord(&[LEFTMETA, LEFTSHIFT], if up { PAGEUP } else { PAGEDOWN })?;
            ctx.did(if up {
                "move window up"
            } else {
                "move window down"
            });
        }
        5 => {
            let a = *rng.pick(&[
                "move-column-to-workspace-up",
                "move-column-to-workspace-down",
                "focus-workspace-previous",
            ]);
            ctx.metator(&["action", a])?;
            ctx.did(a);
        }
        6 => {
            let a = *rng.pick(&[
                "focus-output-left",
                "focus-output-right",
                "move-window-to-output-left",
                "move-window-to-output-right",
                "move-column-to-output-left",
                "move-workspace-to-output-right",
            ]);
            ctx.metator(&["action", a])?;
            ctx.did(a);
        }
        _ => key_latency(ctx)?,
    }
    if !ctx.settle(S(15))? {
        ctx.did("not settled 15 s after");
    }
    Ok(())
}

fn window_state(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    let st = ctx.metator_state()?;
    if st["focus"].is_null() {
        return skip("no focused window");
    }
    let flag = |st: &Value, f: &str| st["focus"][f] == true;
    match rng.below(9) {
        0 | 1 => {
            let before = flag(&st, "fullscreen");
            if rng.chance(0.5) {
                ctx.chord(&[LEFTMETA, LEFTSHIFT], F)?;
            } else {
                ctx.metator(&["action", "toggle-fullscreen"])?;
            }
            ctx.did(format!("fullscreen {before} -> {}", !before));
            wait_flag(ctx, "fullscreen", !before)?;
            if rng.chance(0.7) {
                ctx.settle(S(10))?;
                ctx.metator(&["action", "toggle-fullscreen"])?;
                wait_flag(ctx, "fullscreen", before)?;
                ctx.did("and back");
            }
        }
        2 | 3 => {
            let before = flag(&st, "maximized");
            if rng.chance(0.5) {
                ctx.chord(&[LEFTMETA], M)?;
            } else {
                ctx.metator(&["action", "toggle-maximize"])?;
            }
            ctx.did(format!("maximize {before} -> {}", !before));
            wait_flag(ctx, "maximized", !before)?;
            if rng.chance(0.6) {
                ctx.settle(S(10))?;
                ctx.metator(&["action", "toggle-maximize"])?;
                wait_flag(ctx, "maximized", before)?;
                ctx.did("and back");
            }
        }
        4 => {
            ctx.chord(&[LEFTMETA], F)?;
            ctx.did("Super+F (float)");
        }
        5 => {
            // The minimize button of a titled frame.
            let lst = ctx.state()?;
            let Some(app) =
                focused_window(&lst).and_then(|w| w["app_id"].as_str().map(String::from))
            else {
                return skip("no keyboard focus");
            };
            let Some(d) = decoration(&lst, &app).filter(|_| is_titled(&lst, &app)) else {
                return skip("the focused window has no title bar");
            };
            let (x, y) = title_button(&lst, &app, d, 2);
            ctx.click(x, y, BTN_LEFT)?;
            ctx.pointer(10.0, 300.0)?;
            ctx.did(format!("minimize button of {app}"));
            sleep(500);
            let after = ctx.metator_state()?;
            let minimized = arr(&after["windows"])
                .iter()
                .any(|w| w["app_id"] == app.as_str() && w["minimized"] == true);
            ctx.did(format!("minimized: {minimized}"));
        }
        6 => {
            let a = *rng.pick(&["snap-left", "snap-right", "snap-up", "snap-down"]);
            ctx.metator(&["action", a])?;
            ctx.did(a);
        }
        7 => {
            let a = *rng.pick(&["toggle-always-on-top", "toggle-on-all-workspaces"]);
            ctx.metator(&["action", a])?;
            ctx.did(a);
            if rng.chance(0.7) {
                ctx.settle(S(5))?;
                ctx.metator(&["action", a])?;
                ctx.did("and back");
            }
        }
        _ => {
            ctx.metator(&["action", "move-to-scratchpad"])?;
            ctx.did("move-to-scratchpad");
            ctx.settle(S(5))?;
            ctx.metator(&["action", "toggle-scratchpad"])?;
            ctx.did("toggle-scratchpad");
        }
    }
    if !ctx.settle(S(15))? {
        ctx.did("not settled 15 s after");
    }
    Ok(())
}

fn wait_flag(ctx: &mut Ctx, f: &str, want: bool) -> R<()> {
    let start = Instant::now();
    loop {
        let st = ctx.metator_state()?;
        if st["focus"].is_null() {
            return Ok(());
        }
        if (st["focus"][f] == true) == want {
            ctx.latency(
                &format!("{f}-toggle"),
                start.elapsed().as_secs_f64() * 1000.0,
            );
            return Ok(());
        }
        if start.elapsed() > S(10) {
            return violation(format!("focus.{f} is not {want} 10 s after toggling it"));
        }
        sleep(10);
    }
}

// ---------------------------------------------------------------- shell surfaces of metator

fn overview(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    let start = Instant::now();
    if rng.chance(0.6) {
        ctx.chord(&[LEFTMETA], TAB)?;
        ctx.did("Super+Tab");
    } else {
        ctx.metator(&["action", "toggle-overview"])?;
        ctx.did("toggle-overview");
    }
    let (st, ms) = ctx.wait("the overview shown", S(15), |s| {
        shells(s)
            .iter()
            .any(|sh| sh["visible"] == true && sh["focused"] == true)
    })?;
    ctx.latency("overview-open", ms);
    let (_, both) = ctx
        .wait("both of the overview's surfaces", S(5), |s| {
            visible_shells(s) >= 2
        })
        .map_err(|e| match e {
            Fail::Violation(m) => Fail::Violation(format!("{m}: the backdrop did not show")),
            e => e,
        })?;
    let _ = both;
    for _ in 0..rng.range(0, 6) {
        let k = *rng.pick(&[LEFT, RIGHT, UP, DOWN, TAB]);
        ctx.key(k)?;
        sleep(rng.range(20, 200) as u64);
    }
    let _ = st;
    // Where the windows are drawn now, on the overview's grid.
    ctx.settle(S(5))?;
    let st = ctx.state()?;
    let area = shells(&st)
        .iter()
        .find(|sh| sh["visible"] == true && sh["focused"] == true)
        .map(|sh| rect(&sh["rect"]))
        .unwrap_or([0, 0, 0, 0]);
    let inside = |r: &[i32; 4]| {
        r[2] > 8
            && r[3] > 8
            && r[0] >= area[0]
            && r[1] >= area[1]
            && r[0] + r[2] <= area[0] + area[2]
            && r[1] + r[3] <= area[1] + area[3]
    };
    let wins: Vec<(String, [i32; 4])> = mapped_windows(&st)
        .iter()
        .filter(|w| w["visible"] == true)
        .map(|w| {
            (
                w["app_id"].as_str().unwrap_or("").to_string(),
                rect(&w["rect"]),
            )
        })
        .filter(|(_, r)| inside(r))
        .collect();
    match rng.below(5) {
        0 | 1 => {
            ctx.key(ESC)?;
            ctx.did("Escape");
        }
        2 => {
            ctx.key(ENTER)?;
            ctx.did("Enter");
        }
        3 if !wins.is_empty() => {
            let (app, r) = rng.pick(&wins).clone();
            let (x, y) = (f64::from(r[0] + r[2] / 2), f64::from(r[1] + r[3] / 2));
            ctx.click(x, y, BTN_LEFT)?;
            ctx.did(format!(
                "click on {app} at {x:.0},{y:.0} (drawn at {r:?} in the overview's {area:?})"
            ));
            if ctx
                .wait("the overview gone after a click on a window", S(4), |s| {
                    visible_shells(s) == 0
                })
                .is_err()
            {
                ctx.note(
                    "overview-click-missed",
                    json!({"app": app, "rect": r, "area": area, "at": [x, y]}),
                );
                ctx.key(ESC)?;
                ctx.did("the click did not pick: Escape");
            }
        }
        _ => {
            ctx.chord(&[LEFTMETA], TAB)?;
            ctx.did("Super+Tab again");
        }
    }
    let (_, ms) = ctx.wait("the overview gone", S(10), |s| visible_shells(s) == 0)?;
    ctx.latency("overview-close", ms);
    let _ = start;
    ctx.settle(S(10))?;
    Ok(())
}

/// The windows of the focused output's shown workspace, by metator, that
/// its switcher lists: not the scratchpad's hidden ones (minimized
/// scratchpad windows are the scratchpad's own; `toggle-scratchpad` hides
/// a scratchpad window shown on the focused output). An earlier
/// walk counted two such windows on a workspace that showed
/// none.
/// With limen's state, only windows limen still has (metator applies closes
/// a moment after limen reports them; walk 931 step 620 read metator's
/// state 50 ms after a burst of 50 had closed and counted all 50).
fn on_shown_workspace(met: &Value, limen: Option<&Value>) -> usize {
    let left_out = |id: &Value| {
        arr(&met["windows"])
            .iter()
            .any(|w| &w["id"] == id && w["scratchpad"] == true && w["minimized"] == true)
            || limen.is_some_and(|st| !arr(&st["windows"]).iter().any(|w| w["identifier"] == *id))
    };
    arr(&met["outputs"])
        .iter()
        .find(|o| o["focused"] == true)
        .and_then(|o| arr(&o["workspaces"]).iter().find(|w| w["active"] == true))
        .map_or(0, |w| {
            arr(&w["window_ids"])
                .iter()
                .filter(|id| !left_out(id))
                .count()
        })
}

fn switcher(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    let mut met = ctx.metator_state()?;
    if ctx.looping && on_shown_workspace(&met, None) < 2 {
        // A loop of switchers keeps a few windows to switch between.
        for _ in 0..3 {
            open_stub(ctx, rng, true)?;
        }
        met = ctx.metator_state()?;
    }
    let st = ctx.state()?;
    let n = on_shown_workspace(&met, Some(&st));
    if n < 2 {
        // The switcher lists the shown workspace's windows (metator's
        // architecture.md); with fewer than two there is nothing to switch.
        return skip("fewer than two windows on the shown workspace");
    }
    ctx.did(format!("{n} windows on the shown workspace"));
    ctx.press(LEFTALT)?;
    let r = (|| -> R<()> {
        ctx.key(TAB)?;
        ctx.did("Alt+Tab");
        let shown = ctx.wait("the switcher shown", S(10), |s| visible_shells(s) == 1);
        if shown.is_err() {
            // metator's side of it, beside limen's state the wait kept.
            let met = ctx.metator_state().unwrap_or(Value::Null);
            let _ = fs::write(
                ctx.out
                    .join("violations")
                    .join(format!("step-{}-metator.json", ctx.step)),
                serde_json::to_string_pretty(&met).unwrap_or_default(),
            );
        }
        shown.map(|(_, ms)| ctx.latency("switcher-open", ms))?;
        for _ in 0..rng.range(0, 5) {
            if rng.chance(0.3) {
                ctx.press(LEFTSHIFT)?;
                ctx.key(TAB)?;
                ctx.release(LEFTSHIFT)?;
                ctx.did("Shift+Tab");
            } else {
                ctx.key(TAB)?;
                ctx.did("Tab");
            }
            sleep(rng.range(10, 150) as u64);
        }
        if rng.chance(0.2) {
            ctx.key(ESC)?;
            ctx.did("Escape while held");
        }
        Ok(())
    })();
    ctx.release(LEFTALT)?;
    ctx.did("Alt released");
    r?;
    ctx.wait("the switcher gone after Alt", S(10), |s| {
        visible_shells(s) == 0
    })?;
    ctx.settle(S(10))?;
    Ok(())
}

// ---------------------------------------------------------------- the shell

fn launcher(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    match rng.below(3) {
        0 => {
            ctx.chord(&[LEFTMETA], D)?;
            ctx.did("Super+D");
        }
        1 => {
            ctx.shell_msg(&["launcher", "toggle"])?;
            ctx.did("msg launcher toggle");
        }
        _ => {
            ctx.shell_msg(&["launcher", "open"])?;
            ctx.did("msg launcher open");
        }
    }
    let (lst, ms) = ctx.wait("the launcher with the keyboard", S(15), |s| {
        layer_named(s, "victi-launcher").is_some_and(|l| l["keyboard_interactivity"] == "exclusive")
    })?;
    ctx.latency("launcher-open", ms);
    // Summoned by a key, it opens on the pointer's output (metator's word on
    // where the pointer is), not the focused one.
    let pointer_out = {
        let p = &lst["pointer"];
        let (px, py) = (p[0].as_f64().unwrap_or(-1.0), p[1].as_f64().unwrap_or(-1.0));
        arr(&lst["outputs"])
            .iter()
            .find(|o| {
                let r = rect(&o["rect"]);
                px >= f64::from(r[0])
                    && px < f64::from(r[0] + r[2])
                    && py >= f64::from(r[1])
                    && py < f64::from(r[1] + r[3])
            })
            .and_then(|o| o["name"].as_str().map(String::from))
    };
    let on =
        layer_named(&lst, "victi-launcher").and_then(|l| l["output"].as_str().map(String::from));
    ctx.did(format!("launcher on {on:?}, pointer on {pointer_out:?}"));
    let by_key = ctx.detail.iter().any(|d| d == "Super+D");
    if by_key && pointer_out.is_some() && on.is_some() && on != pointer_out {
        let _ = ctx.key(ESC);
        return violation(format!(
            "Super+D opened the launcher on {on:?}, the pointer is on {pointer_out:?}"
        ));
    }
    let query = match rng.below(5) {
        0 | 1 => "stub".to_string(),
        2 => "st".to_string(),
        3 => "foot".to_string(),
        _ => (0..rng.range(1, 8))
            .map(|_| (b'a' + rng.below(26) as u8) as char)
            .collect(),
    };
    ctx.type_text(&query)?;
    if rng.chance(0.3) {
        ctx.key(BACKSPACE)?;
    }
    sleep(rng.range(100, 600) as u64);
    let launch = query == "stub" && rng.chance(0.4);
    let before = ctx.state()?;
    let launched_before = arr(&before["windows"])
        .iter()
        .filter(|w| w["app_id"] == "launched")
        .count();
    if launch {
        ctx.key(ENTER)?;
        ctx.did(format!("typed {query:?}, Enter"));
        let (_, ms) = ctx.wait("the launched window", S(20), move |s| {
            arr(&s["windows"])
                .iter()
                .filter(|w| w["app_id"] == "launched" && w["mapped"] == true)
                .count()
                > launched_before
        })?;
        ctx.latency("launch-to-window", ms);
    } else if rng.chance(0.85) {
        ctx.key(ESC)?;
        ctx.did(format!("typed {query:?}, Escape"));
    } else {
        ctx.shell_msg(&["launcher", "close"])?;
        ctx.did(format!("typed {query:?}, msg launcher close"));
    }
    let (_, ms) = ctx.wait("the launcher's surface gone", S(5), |s| {
        layer_named(s, "victi-launcher").is_none()
    })?;
    ctx.latency("launcher-close", ms);
    // Windows the launcher started belong to the session: close the oldest
    // ones beyond three (by pid, they carry this session's runtime directory).
    let launched: Vec<i32> = victi_scenarios::processes_with_runtime_dir(&ctx.runtime)
        .into_iter()
        .map(|(p, _)| p)
        .filter(|p| {
            fs::read(format!("/proc/{p}/cmdline"))
                .is_ok_and(|c| c.split(|b| *b == 0).any(|a| a.starts_with(b"launched=")))
        })
        .collect();
    if launched.len() > 3 {
        for p in &launched[..launched.len() - 3] {
            crate::env::kill_pid(*p, libc::SIGTERM);
        }
        ctx.did(format!("ended {} launched stubs", launched.len() - 3));
    }
    Ok(())
}

fn notify_args(ctx: &Ctx, rng: &mut Rng) -> Vec<String> {
    let mut a = vec![
        "-a".to_string(),
        rng.pick(&["Mail", "Builds", "Calendar", "Chat", "Soak"])
            .to_string(),
    ];
    if rng.chance(0.3) && !ctx.caps.icons.is_empty() {
        a.extend(["-i".into(), rng.pick(&ctx.caps.icons).display().to_string()]);
    } else if rng.chance(0.3) {
        a.extend([
            "-i".into(),
            rng.pick(&[
                "dialog-information",
                "mail-unread",
                "x-office-calendar",
                "nonexistent-icon",
            ])
            .to_string(),
        ]);
    }
    if rng.chance(0.15) && !ctx.caps.icons.is_empty() {
        a.extend([
            "-h".into(),
            format!("string:image-path:{}", rng.pick(&ctx.caps.icons).display()),
        ]);
    }
    if rng.chance(0.1) {
        a.extend(["-u".into(), "critical".into()]);
    } else if rng.chance(0.2) {
        a.extend(["-u".into(), "low".into()]);
    }
    if rng.chance(0.2) {
        a.extend(["-t".into(), rng.range(500, 8000).to_string()]);
    }
    let summary = format!(
        "Soak {} {}",
        ctx.step,
        "summary ".repeat(rng.range(0, 6) as usize)
    );
    let body = if rng.chance(0.2) {
        format!(
            "<b>long</b> {}",
            "A rather long body of text that wraps over several lines. "
                .repeat(rng.range(5, 60) as usize)
        )
    } else {
        format!("body {} – ünïcödé ✓", rng.next_u64())
    };
    a.push(summary);
    a.push(body);
    a
}

fn notify(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    if !ctx.caps.notify_send {
        return skip("no notify-send or no bus");
    }
    let st = ctx.state()?;
    let shown_before = layer_named(&st, "victi-notifications").is_some();
    match rng.below(10) {
        0 | 1 => {
            // With actions: notify-send waits for one; it is ended later.
            let mut c = ctx.env.command("notify-send");
            c.args(["--action=default=Open", "--action=retry=Retry"]);
            c.args(notify_args(ctx, rng));
            ctx.spawn(
                "notify-action",
                c,
                None,
                Some(S(rng.range(2, 10) as u64)),
                false,
            )?;
            ctx.did("with actions");
        }
        2 => {
            // Replaced, then closed by id over the bus.
            let mut args = vec!["-p".to_string()];
            args.extend(notify_args(ctx, rng));
            let a: Vec<&str> = args.iter().map(String::as_str).collect();
            let ran = ctx.run("notify-send", &a, S(15));
            if !ran.ok {
                return violation(format!("notify-send -p: {}", ran.text()));
            }
            let id = ran.stdout.trim().to_string();
            for _ in 0..rng.range(1, 5) {
                let mut args = vec!["-r".to_string(), id.clone()];
                args.extend(notify_args(ctx, rng));
                let a: Vec<&str> = args.iter().map(String::as_str).collect();
                let r = ctx.run("notify-send", &a, S(15));
                if !r.ok {
                    return violation(format!("notify-send -r: {}", r.text()));
                }
            }
            if rng.chance(0.6) && ctx.caps.busctl {
                let r = ctx.busctl(&[
                    "call",
                    "org.freedesktop.Notifications",
                    "/org/freedesktop/Notifications",
                    "org.freedesktop.Notifications",
                    "CloseNotification",
                    "u",
                    &id,
                ]);
                if !r.ok {
                    return violation(format!("CloseNotification {id}: {}", r.text()));
                }
            }
            ctx.did(format!("replaced {id}"));
        }
        _ => {
            let args = notify_args(ctx, rng);
            let a: Vec<&str> = args.iter().map(String::as_str).collect();
            let ran = ctx.run("notify-send", &a, S(15));
            if !ran.ok {
                return if ran.timed_out {
                    Err(Fail::Hang(format!(
                        "notify-send did not return in 15 s: {}",
                        ran.text()
                    )))
                } else {
                    violation(format!("notify-send: {}", ran.text()))
                };
            }
            ctx.did(format!("plain ({} ms)", ran.ms));
            ctx.latency("notify-send", ran.ms as f64);
        }
    }
    if !shown_before {
        let dnd = ctx
            .say("victi-notifications", &["get notif.dnd"])
            .unwrap_or_default();
        if dnd.trim() != "true" {
            let (_, ms) = ctx.wait("a notification card", S(15), |s| {
                layer_named(s, "victi-notifications").is_some()
            })?;
            ctx.latency("notify-to-card", ms);
        }
    }
    match rng.below(6) {
        0 => {
            ctx.shell_msg(&["notifications", "clear"])?;
            ctx.did("cleared");
            ctx.pointer(20.0, 600.0)?;
            ctx.wait("the cards gone after clear", S(10), |s| {
                layer_named(s, "victi-notifications").is_none()
            })?;
        }
        1 => {
            let on = rng.chance(0.5);
            ctx.shell_msg(&["notifications", "dnd", if on { "on" } else { "off" }])?;
            ctx.did(format!("dnd {on}"));
            if on {
                // Not left on for long.
                ctx.shell_msg(&["notifications", "dnd", "off"])?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn notify_burst(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    if !ctx.caps.busctl {
        return skip("no busctl or no bus");
    }
    let n = if ctx.looping {
        500
    } else {
        rng.range(100, 500)
    };
    let start = Instant::now();
    let mut failed = 0;
    for i in 0..n {
        let summary = format!("Burst {i} of {n}");
        let r = ctx.busctl(&[
            "call",
            "org.freedesktop.Notifications",
            "/org/freedesktop/Notifications",
            "org.freedesktop.Notifications",
            "Notify",
            "susssasa{sv}i",
            "Soak",
            "0",
            "",
            &summary,
            "a burst",
            "0",
            "0",
            "5000",
        ]);
        if !r.ok {
            failed += 1;
            if r.timed_out {
                return Err(Fail::Hang(format!(
                    "Notify {i} of the burst did not return in 20 s"
                )));
            }
        }
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    ctx.latency("notify-burst-per-call", ms / n as f64);
    ctx.did(format!("{n} notifications in {ms:.0} ms, {failed} refused"));
    if failed > 0 {
        return violation(format!("{failed} of {n} Notify calls failed"));
    }
    ctx.shell_msg(&["notifications", "clear"])?;
    ctx.pointer(20.0, 600.0)?;
    let (_, ms) = ctx.wait("the cards gone after the burst was cleared", S(30), |s| {
        layer_named(s, "victi-notifications").is_none()
    })?;
    ctx.latency("notify-burst-clear", ms);
    Ok(())
}

/// A zone of a scene by name prefix or label (`scaena --say SCENE describe json`),
/// in the surface's coordinates.
fn zone(ctx: &Ctx, scene: &str, name: Option<&str>, label: Option<&str>) -> Option<[f64; 4]> {
    let text = ctx.say(scene, &["describe json"])?;
    let v: Value = serde_json::from_str(&text).ok()?;
    fn walk(nodes: &[Value], name: Option<&str>, label: Option<&str>) -> Option<[f64; 4]> {
        for n in nodes {
            let ok_name = name.is_none_or(|p| n["name"].as_str().is_some_and(|s| s.starts_with(p)));
            let ok_label = label.is_none_or(|l| n["label"] == l);
            if ok_name && ok_label && n["role"] != "text" {
                let b = n["box"].as_array()?;
                return Some([
                    b[0].as_f64()?,
                    b[1].as_f64()?,
                    b[2].as_f64()?,
                    b[3].as_f64()?,
                ]);
            }
            if let Some(found) = walk(arr(&n["children"]), name, label) {
                return Some(found);
            }
        }
        None
    }
    for surface in arr(&v) {
        if let Some(z) = walk(arr(&surface["nodes"]), name, label) {
            return Some(z);
        }
    }
    None
}

fn bar_popups(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    // The bar where it stays: one still sliding in (after an output
    // change) is not where its zones say.
    ctx.settle(S(5))?;
    let st = ctx.state()?;
    let Some(bar) = layer_named(&st, "victi-bar").cloned() else {
        return violation("no bar");
    };
    let bar_ns = bar["namespace"].as_str().unwrap_or("").to_string();
    let origin = rect(&bar["rect"]);
    let get = |ctx: &Ctx, var: &str| {
        ctx.say(&bar_ns, &[&format!("get {var}")])
            .unwrap_or_default()
            .trim()
            .to_string()
    };
    match rng.below(4) {
        0 => {
            let Some(z) = zone(ctx, &bar_ns, Some("clock_hit"), None) else {
                return skip("no clock in the bar");
            };
            let (x, y) = (
                f64::from(origin[0]) + z[0] + z[2] / 2.0,
                f64::from(origin[1]) + z[1] + z[3] / 2.0,
            );
            ctx.click(x, y, BTN_LEFT)?;
            if let Err(e) = wait_say(ctx, &bar_ns, "cal_open", "true", S(10)) {
                // What was under the click: kept for the diagnosis.
                if let Ok(st) = ctx.state() {
                    let _ = fs::write(
                        ctx.out
                            .join("violations")
                            .join(format!("step-{}-calendar-limen.json", ctx.step)),
                        serde_json::to_string_pretty(
                            &json!({"click": [x, y], "zone": z, "state": st}),
                        )
                        .unwrap_or_default(),
                    );
                }
                return Err(e);
            }
            sleep(rng.range(100, 800) as u64);
            if rng.chance(0.5) {
                ctx.click(x, y, BTN_LEFT)?;
            } else {
                ctx.key(ESC)?;
            }
            ctx.did("calendar");
            if wait_say(ctx, &bar_ns, "cal_open", "false", S(10)).is_err() {
                ctx.click(x, y, BTN_LEFT)?;
                wait_say(ctx, &bar_ns, "cal_open", "false", S(10))
                    .map_err(|_| Fail::Violation("the calendar did not close".into()))?;
                ctx.did("closed only by a second click");
            }
            let _ = get;
        }
        1 => {
            let Some(script) = ctx.caps.sni.clone() else {
                return skip("no tray item (python3 dbus/gi)");
            };
            let shell_toml =
                fs::read_to_string(ctx.config_dir.join("shell.toml")).unwrap_or_default();
            if shell_toml.contains("modules_right") && !shell_toml.contains("\"tray\"") {
                return skip("the tray is not in the bar (shell.toml)");
            }
            if !ctx.clients.iter().any(|c| c.kind == "tray-item") {
                let mut c = ctx.env.command("python3");
                c.arg(&script).args(["applications-games", "Soak item"]);
                ctx.spawn("tray-item", c, None, None, false)?;
            }
            let deadline = Instant::now() + S(20);
            let z = loop {
                if let Some(z) = zone(ctx, &bar_ns, None, Some("Soak item")) {
                    break z;
                }
                if Instant::now() > deadline {
                    return violation("the tray item never showed in the bar");
                }
                sleep(200);
            };
            let (x, y) = (
                f64::from(origin[0]) + z[0] + z[2] / 2.0,
                f64::from(origin[1]) + z[1] + z[3] / 2.0,
            );
            ctx.click(x, y, BTN_RIGHT)?;
            wait_say(ctx, &bar_ns, "menu_open", "true", S(10))?;
            sleep(rng.range(100, 600) as u64);
            ctx.key(ESC)?;
            if wait_say(ctx, &bar_ns, "menu_open", "false", S(5)).is_err() {
                ctx.click(x, y, BTN_RIGHT)?;
                wait_say(ctx, &bar_ns, "menu_open", "false", S(10)).map_err(|_| {
                    Fail::Violation("the tray menu did not close (Escape, a second click)".into())
                })?;
                ctx.did("Escape did not close the tray menu; a second click did");
            }
            ctx.did("tray menu");
        }
        2 => {
            if rng.chance(0.5) {
                ctx.chord(&[LEFTMETA], N)?;
            } else {
                ctx.shell_msg(&["notifications", "centre"])?;
            }
            wait_say(ctx, "victi-notifications", "centre_open", "true", S(10))?;
            sleep(rng.range(100, 800) as u64);
            ctx.shell_msg(&["notifications", "centre"])?;
            wait_say(ctx, "victi-notifications", "centre_open", "false", S(10))?;
            ctx.did("notification centre");
        }
        _ => {
            if rng.chance(0.5) {
                ctx.chord(&[LEFTMETA], B)?;
            } else {
                ctx.shell_msg(&["bar", "focus"])?;
            }
            // The focused output's bar takes the keyboard.
            let bars = bar_names(&st);
            let start = Instant::now();
            let taken = loop {
                if let Some(b) = bars
                    .iter()
                    .find(|b| ctx.say(b, &["get kb"]).unwrap_or_default().trim() == "true")
                {
                    break b.clone();
                }
                if start.elapsed() > S(10) {
                    let lst = ctx.state()?;
                    return violation(format!(
                        "no bar of {bars:?} took the keyboard within 10 s (limen's keyboard on layer {:?})",
                        arr(&lst["layers"])
                            .iter()
                            .find(|l| l["focused"] == true)
                            .map(|l| l["namespace"].clone())
                    ));
                }
                sleep(100);
            };
            ctx.did(format!("{taken} has the keyboard"));
            // `kb` is the bar's own fact, true at once; the keyboard comes
            // with the bar's next commit (`keyboard: exclusive while kb`).
            // A key pressed before limen gives it the focus goes to the
            // window that had it, and the Escape with it: the bar kept `kb`.
            // A person presses once the ring shows.
            let start = Instant::now();
            loop {
                let lst = ctx.state()?;
                let focused = arr(&lst["layers"])
                    .iter()
                    .find(|l| l["focused"] == true)
                    .and_then(|l| l["namespace"].as_str())
                    .map(String::from);
                if focused.as_deref() == Some(taken.as_str()) {
                    break;
                }
                if start.elapsed() > S(10) {
                    return violation(format!(
                        "{taken} has kb but not limen's keyboard within 10 s (on layer {focused:?})"
                    ));
                }
                sleep(50);
            }
            for _ in 0..rng.range(0, 6) {
                ctx.key(*rng.pick(&[LEFT, RIGHT]))?;
            }
            ctx.key(ESC)?;
            wait_say(ctx, &taken, "kb", "false", S(10))?;
            ctx.did("bar from the keyboard");
        }
    }
    ctx.settle(S(10))?;
    Ok(())
}

/// The time of day, UTC, to the millisecond: what the shell's and limen's
/// debug lines carry, to find a click's traces in `session.log`.
fn utc_now() -> String {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis())
        % 86_400_000;
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

/// The clicks on the bar that did nothing came in the walks, never in
/// a loop of clicks alone. Here each click comes while the session is busy
/// as in a walk: one to three of a window opening (not waited for),
/// notifications arriving, another output added or removed (to the right
/// of HEADLESS-1, whose bar does not move), a workspace switched; then at
/// once a click on HEADLESS-1's bar: the clock (its calendar must open), the
/// tray item (a right click: its menu must open) or the bell (the centre
/// must open), and it is closed again. A miss is a violation whose message
/// has the click's time (UTC), to read the shell's traces
/// (`VICTI_SHELL_LOG=debug`: the press as scaena saw it, the popup's fact,
/// the request) and limen's popup grab beside it in `session.log`.
fn bar_mixed(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    let st = ctx.state()?;
    let bar_ns = "victi-bar-HEADLESS-1";
    let Some(bar) = arr(&st["layers"])
        .iter()
        .find(|l| l["namespace"] == bar_ns && l["mapped"] == true)
        .cloned()
    else {
        return violation("no bar on HEADLESS-1");
    };
    let origin = rect(&bar["rect"]);
    // The busy part, none of it waited for.
    let mut busy = Vec::new();
    for _ in 0..rng.range(1, 4) {
        match rng.below(5) {
            0 | 1 => {
                if stubs_alive(ctx) >= 10 {
                    if let Some(i) = ctx.clients.iter().position(|c| c.kind == "stub") {
                        ctx.end_client(i, libc::SIGTERM);
                        busy.push("a window closed".to_string());
                    }
                } else {
                    let id = open_stub(ctx, rng, false)?;
                    busy.push(format!("{id} opening"));
                }
            }
            2 if ctx.caps.notify_send => {
                for _ in 0..rng.range(1, 6) {
                    let mut c = ctx.env.command("notify-send");
                    c.args(notify_args(ctx, rng));
                    ctx.spawn("notify", c, None, Some(S(10)), false)?;
                }
                busy.push("notifications".into());
            }
            3 => {
                let now = ctx.state()?;
                let names = output_names(&now);
                if let Some(extra) = names.iter().find(|n| n.starts_with("SOAK-")) {
                    // Gone meanwhile (limen took the removal while this
                    // looked): nothing to do.
                    let _ = ctx.debug(&format!("output-remove {extra}"));
                    busy.push(format!("{extra} removed"));
                } else {
                    ctx.outputs_added += 1;
                    let name = format!("SOAK-{}", ctx.outputs_added);
                    let spec = output_spec(ctx, rng, &name, Some(layout_right(&st)));
                    ctx.debug(&format!("output-add {spec}"))?;
                    busy.push(format!("{name} added"));
                }
            }
            _ => {
                let n = rng.range(1, 4).to_string();
                ctx.metator(&["action", "focus-workspace", &n])?;
                busy.push(format!("workspace {n}"));
            }
        }
    }
    let center = |z: [f64; 4]| {
        (
            f64::from(origin[0]) + z[0] + z[2] / 2.0,
            f64::from(origin[1]) + z[1] + z[3] / 2.0,
        )
    };
    let what = rng.below(3);
    let (target, var, scene) = match what {
        0 => ("clock", "cal_open", bar_ns),
        1 => ("tray item", "menu_open", bar_ns),
        _ => ("bell", "centre_open", "victi-notifications"),
    };
    let z = match what {
        0 => zone(ctx, bar_ns, Some("clock_hit"), None),
        1 => {
            if ctx.caps.sni.is_none() {
                return skip("no tray item (python3 dbus/gi)");
            }
            if !ctx.clients.iter().any(|c| c.kind == "tray-item") {
                let mut c = ctx.env.command("python3");
                c.arg(ctx.caps.sni.clone().unwrap())
                    .args(["applications-games", "Soak item"]);
                ctx.spawn("tray-item", c, None, None, false)?;
                sleep(1500);
            }
            zone(ctx, bar_ns, None, Some("Soak item"))
        }
        _ => zone(ctx, bar_ns, Some("bell_hit"), None),
    };
    let Some(z) = z else {
        return skip(format!("no {target} in the bar"));
    };
    let (x, y) = center(z);
    let at = utc_now();
    ctx.click(x, y, if what == 1 { BTN_RIGHT } else { BTN_LEFT })?;
    ctx.did(format!(
        "{target} clicked at {at} UTC ({x:.0},{y:.0}) with {}",
        busy.join(", ")
    ));
    ctx.clicks_on_bar += 1;
    if let Err(Fail::Violation(m)) = wait_say(ctx, scene, var, "true", S(5)) {
        if let Ok(st) = ctx.state() {
            let _ = fs::write(
                ctx.out
                    .join("violations")
                    .join(format!("step-{}-bar-mixed-limen.json", ctx.step)),
                serde_json::to_string_pretty(
                    &json!({"click": [x, y], "zone": z, "at": at, "state": st}),
                )
                .unwrap_or_default(),
            );
        }
        return violation(format!(
            "the {target} clicked at {at} UTC did nothing ({m}); busy with {}",
            busy.join(", ")
        ));
    }
    sleep(rng.range(50, 400) as u64);
    ctx.key(ESC)?;
    if wait_say(ctx, scene, var, "false", S(5)).is_err() {
        // The bell's centre closes on a second press, as the calendar does.
        ctx.click(x, y, BTN_LEFT)?;
        wait_say(ctx, scene, var, "false", S(10))
            .map_err(|_| Fail::Violation(format!("the {target}'s popup did not close")))?;
    }
    if ctx.clicks_on_bar.is_multiple_of(20) {
        let _ = ctx.shell_msg(&["notifications", "clear"]);
    }
    Ok(())
}

fn wait_say(ctx: &mut Ctx, scene: &str, var: &str, want: &str, limit: Duration) -> R<()> {
    let start = Instant::now();
    loop {
        let got = ctx.say(scene, &[&format!("get {var}")]).unwrap_or_default();
        if got.trim() == want {
            return Ok(());
        }
        if start.elapsed() > limit {
            return violation(format!(
                "{scene}: {var} is {:?}, not {want}, after {} s",
                got.trim(),
                limit.as_secs()
            ));
        }
        sleep(100);
    }
}

// ---------------------------------------------------------------- the lock

fn unlock(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    let st = ctx.state()?;
    if st["lock"]["locked"] == true && arr(&st["lock"]["surfaces"]).is_empty() {
        sleep(2000);
        let st = ctx.state()?;
        if st["lock"]["locked"] == true && arr(&st["lock"]["surfaces"]).is_empty() {
            return lockout(ctx, &st);
        }
    }
    for attempt in 0..4 {
        if rng.chance(0.15) && attempt == 0 {
            ctx.type_text("wrongpass")?;
            ctx.key(ENTER)?;
            ctx.did("a wrong password");
            ctx.lock_password_typos += 1;
            sleep(1500);
        }
        ctx.type_text(TEST_PASSWORD)?;
        ctx.key(ENTER)?;
        match ctx.wait("the unlock", S(10), |s| s["lock"]["locked"] == false) {
            Ok((_, ms)) => {
                ctx.latency("unlock", ms);
                if attempt > 0 {
                    return violation(format!(
                        "the password unlocked only at the {}th try",
                        attempt + 1
                    ));
                }
                return Ok(());
            }
            Err(Fail::Violation(_)) => {
                ctx.did(format!("not unlocked at try {}", attempt + 1));
                // Clear whatever is in the field.
                for _ in 0..16 {
                    ctx.key(BACKSPACE)?;
                }
                sleep(1000);
            }
            Err(e) => return Err(e),
        }
    }
    violation("the test password never unlocked the session (4 tries)")
}

fn lock(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    if ctx.bin.lock.is_none() {
        return skip("no victi-lock (test-auth)");
    }
    let daemon = ctx.part_pid("victi-lock");
    let offset = ctx.log.offset();
    let start = Instant::now();
    ctx.chord(&[LEFTMETA], L)?;
    let (_, ms) = match ctx.wait("the lock", S(30), |s| {
        s["lock"]["locked"] == true
            && s["lock"]["confirmed"] == true
            && !arr(&s["lock"]["surfaces"]).is_empty()
    }) {
        Ok(r) => r,
        Err(Fail::Violation(m)) => {
            let st = ctx.state()?;
            if st["lock"]["locked"] == true && arr(&st["lock"]["surfaces"]).is_empty() {
                return lockout(ctx, &st);
            }
            return violation(m);
        }
        Err(e) => return Err(e),
    };
    // Every output has a lock surface.
    let st = ctx.state()?;
    let outs = output_names(&st);
    let covered: Vec<String> = arr(&st["lock"]["surfaces"])
        .iter()
        .filter_map(|s| s["output"].as_str().map(String::from))
        .collect();
    let bare: Vec<&String> = outs.iter().filter(|o| !covered.contains(o)).collect();
    let mut uncovered = None;
    if !bare.is_empty() {
        ctx.note(
            "lock-bare-outputs",
            json!({"outputs": outs, "surfaces": st["lock"]["surfaces"]}),
        );
        ctx.did(format!(
            "no lock surface on {bare:?} (surfaces on {covered:?})"
        ));
        uncovered = Some(format!(
            "locked with no lock surface on {bare:?} (surfaces on {covered:?} only)"
        ));
    }
    ctx.latency("lock", ms);
    ctx.did(format!("locked in {ms:.0} ms"));
    let deadline = Instant::now() + S(10);
    while !ctx.log.since(offset).contains("victi-lock: locked") {
        if Instant::now() > deadline {
            return violation("limen is locked but the daemon never said `locked`");
        }
        sleep(50);
    }
    // Things happen meanwhile: notifications, a window (hidden by the lock).
    if rng.chance(0.3) && ctx.caps.notify_send {
        let _ = ctx.run(
            "notify-send",
            &["-a", "Soak", "While locked", "hidden"],
            S(10),
        );
    }
    sleep(rng.range(200, 2000) as u64);
    if let Some(pid) = daemon.filter(|_| rng.chance(0.25) && part_age(ctx, "victi-lock") > 12.0) {
        // The daemon dies holding the lock.
        let takeovers = ctx.state()?["lock"]["takeovers"].as_u64().unwrap_or(0);
        let starts = ctx.log.start_count("victi-lock --lock-now");
        let off = ctx.log.offset();
        crate::env::kill_pid(pid, libc::SIGKILL);
        ctx.did("daemon killed while locked");
        let t = Instant::now();
        loop {
            ctx.log.scan(ctx.step);
            if ctx.log.start_count("victi-lock --lock-now") > starts {
                break;
            }
            if t.elapsed() > S(20) {
                return violation(
                    "no take-over (victi-lock --lock-now) within 20 s of the daemon's death",
                );
            }
            sleep(50);
        }
        ctx.wait("the lock taken over", S(30), move |s| {
            s["lock"]["locked"] == true
                && s["lock"]["client"] == true
                && s["lock"]["takeovers"].as_u64().unwrap_or(0) > takeovers
                && !arr(&s["lock"]["surfaces"]).is_empty()
        })?;
        let t = Instant::now();
        loop {
            let text = ctx.log.since(off);
            if text
                .split("started victi-lock --lock-now")
                .nth(1)
                .is_some_and(|a| a.contains("first frame"))
            {
                break;
            }
            if t.elapsed() > S(20) {
                return violation("the take-over drew no first frame within 20 s");
            }
            sleep(50);
        }
        ctx.latency("lock-takeover", t.elapsed().as_secs_f64() * 1000.0);
        sleep(300);
        unlock(ctx, rng)?;
        // The daemon again.
        let t = Instant::now();
        let daemons = ctx.log.start_count("victi-lock");
        loop {
            ctx.log.scan(ctx.step);
            if ctx.log.start_count("victi-lock") > daemons
                || ctx.log.since(off).contains("taken over and released")
                    && ctx
                        .part_pid("victi-lock")
                        .is_some_and(|p| Some(p) != daemon)
            {
                break;
            }
            if t.elapsed() > S(20) {
                return violation(
                    "the daemon was not started again within 20 s of the take-over's unlock",
                );
            }
            sleep(100);
        }
    } else {
        sleep(300);
        unlock(ctx, rng)?;
    }
    ctx.wait("the bar back after the unlock", S(15), |s| {
        layer_named(s, "victi-bar").is_some()
    })?;
    ctx.latency("lock-cycle", start.elapsed().as_secs_f64() * 1000.0);
    match uncovered {
        Some(m) => violation(m),
        None => Ok(()),
    }
}

/// Locked with no lock surface on any output: nothing can take the
/// password, the session cannot be unlocked by a person. Recorded; then, so
/// the walk can go on, the lock program holding the lock is killed, and the
/// launcher's take-over (a new lock program) is unlocked.
fn lockout(ctx: &mut Ctx, st: &Value) -> R<()> {
    let outs = output_names(st);
    let msg = format!(
        "LOCKED OUT: limen is locked (confirmed {}, lock client {}, take-overs {}) with no lock surface on any of {outs:?}: no password can be typed",
        st["lock"]["confirmed"], st["lock"]["client"], st["lock"]["takeovers"]
    );
    let path = ctx
        .out
        .join("violations")
        .join(format!("step-{}-lockout.json", ctx.step));
    let _ = fs::write(&path, serde_json::to_string_pretty(st).unwrap_or_default());
    ctx.note("lockout", json!({"message": msg, "outputs": outs}));
    // Who holds it: the take-over if one runs, else the daemon.
    let holder = ctx
        .part_pid("victi-lock --lock-now")
        .or_else(|| ctx.part_pid("victi-lock"));
    if let Some(pid) = holder {
        let off = ctx.log.offset();
        crate::env::kill_pid(pid, libc::SIGKILL);
        let t = Instant::now();
        loop {
            ctx.log.scan(ctx.step);
            let text = ctx.log.since(off);
            if text
                .split("started victi-lock --lock-now")
                .nth(1)
                .is_some_and(|a| a.contains("first frame"))
            {
                break;
            }
            if t.elapsed() > S(30) {
                return violation(format!(
                    "{msg}; and no take-over drew within 30 s of killing the lock program"
                ));
            }
            sleep(100);
        }
        sleep(300);
        let _ = unlock(ctx, &mut Rng::new(ctx.step));
    }
    violation(msg)
}

fn part_age(ctx: &Ctx, what: &str) -> f64 {
    ctx.log
        .last_start(what)
        .map_or(f64::MAX, |(_, t)| ctx.log.now() - t)
}

// ---------------------------------------------------------------- portal, capture, clipboard

/// victi-portal's bus name.
const PORTAL: &str = "org.freedesktop.impl.portal.desktop.victi";

/// An application's calls on xdg-desktop-portal (the frontend):
/// victi-portal answers its impl interfaces only to the frontend.
fn portal_script() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("portal_call.py")
}

fn screenshot(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    if rng.chance(0.4) || !ctx.caps.portal || !ctx.caps.frontend {
        let path = ctx.env.scratch.join(format!("shot-{}.png", ctx.step));
        let p = path.display().to_string();
        let start = Instant::now();
        let layout = !rng.chance(0.5);
        if layout {
            ctx.debug(&format!("screenshot-layout {p} 1"))?;
        } else {
            ctx.debug(&format!("screenshot {p}"))?;
        }
        ctx.latency("limen-screenshot", start.elapsed().as_secs_f64() * 1000.0);
        let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        ctx.did(format!("limen screenshot {size} B"));
        if size == 0 {
            let _ = fs::remove_file(&path);
            return violation("limen's screenshot is empty");
        }
        // The pixels: what the shell's scenes painted is there, not black,
        // not one flat colour (a frame that never came, or a stale empty one).
        let bad = if layout {
            pixel_check(ctx, &path)?
        } else {
            Vec::new()
        };
        if !bad.is_empty() {
            let keep = ctx
                .out
                .join("violations")
                .join(format!("step-{}-shot.png", ctx.step));
            let _ = fs::rename(&path, &keep);
            if let Ok(st) = ctx.state() {
                let _ = fs::write(
                    ctx.out
                        .join("violations")
                        .join(format!("step-{}-shot.json", ctx.step)),
                    serde_json::to_string_pretty(&st).unwrap_or_default(),
                );
            }
            return violation(format!("screenshot pixels: {}", bad.join("; ")));
        }
        let _ = fs::remove_file(&path);
        return Ok(());
    }
    let address = ctx.env.bus.clone().unwrap_or_default();
    let token = format!("soak{}", ctx.step);
    let script = portal_script();
    let start = Instant::now();
    let reply = ctx.run(
        "python3",
        &[
            "-I",
            &script.display().to_string(),
            "screenshot",
            &address,
            &token,
        ],
        S(30),
    );
    ctx.latency("portal-screenshot", start.elapsed().as_secs_f64() * 1000.0);
    if reply.timed_out {
        return Err(Fail::Hang(
            "the portal's Screenshot (through xdg-desktop-portal) did not answer in 30 s".into(),
        ));
    }
    let text = reply.stdout.trim().to_string();
    let Some(rest) = text
        .lines()
        .last()
        .and_then(|l| l.strip_prefix("response "))
    else {
        return violation(format!("Screenshot through the frontend: {}", reply.text()));
    };
    let (code, uri) = rest.split_once(' ').unwrap_or((rest, ""));
    if code != "0" {
        return violation(format!(
            "Screenshot through the frontend answered {code} ({})",
            reply.text()
        ));
    }
    let path = uri
        .strip_prefix("file://")
        .unwrap_or(uri)
        .replace("%20", " ");
    let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let _ = fs::remove_file(&path);
    ctx.did(format!("portal screenshot {size} B"));
    if size == 0 {
        return violation(format!(
            "the portal's screenshot {path} is missing or empty"
        ));
    }
    Ok(())
}

/// A layout screenshot (`screenshot-layout PATH 1`, global logical pixels
/// from the layout's corner) against limen's state: each shown bar, and
/// each shown notification card, is neither black nor one flat colour.
fn pixel_check(ctx: &mut Ctx, path: &std::path::Path) -> R<Vec<String>> {
    let st = ctx.state()?;
    if st["settled"] != true || st["lock"]["locked"] == true {
        ctx.did("pixels not checked: not settled or locked");
        return Ok(Vec::new());
    }
    let image = match std::panic::catch_unwind(|| victi_scenarios::Image::load(path)) {
        Ok(i) => i,
        Err(_) => return Ok(vec!["the screenshot is not a PNG limen writes".into()]),
    };
    let origin = rect(&st["layout"]);
    let mut bad = Vec::new();
    let mut checked = Vec::new();
    for l in arr(&st["layers"]) {
        let ns = l["namespace"].as_str().unwrap_or("");
        if l["mapped"] != true || l["hidden"] == true {
            continue;
        }
        if !(ns.starts_with("victi-bar") || ns.starts_with("victi-notifications")) {
            continue;
        }
        let [x, y, w, h] = rect(&l["rect"]);
        let (x0, y0) = (x - origin[0], y - origin[1]);
        let (x1, y1) = (
            (x0 + w).min(image.width as i32),
            (y0 + h).min(image.height as i32),
        );
        let (x0, y0) = (x0.max(0), y0.max(0));
        if x1 - x0 < 8 || y1 - y0 < 8 {
            continue;
        }
        checked.push(ns.to_string());
        let mut black = 0u64;
        let mut n = 0u64;
        let mut colours = std::collections::BTreeSet::new();
        let step = ((x1 - x0) * (y1 - y0) / 20000).max(1) as usize;
        for (i, (px, py)) in (y0..y1)
            .flat_map(|py| (x0..x1).map(move |px| (px, py)))
            .enumerate()
        {
            if i % step != 0 {
                continue;
            }
            let p = image.pixel(px, py);
            n += 1;
            if p.iter().all(|c| *c <= 2) {
                black += 1;
            }
            if colours.len() < 64 {
                colours.insert([p[0] >> 3, p[1] >> 3, p[2] >> 3]);
            }
        }
        if n > 0 && black * 100 / n >= 97 {
            bad.push(format!(
                "{ns} on {} is black ({black} of {n} pixels) at {:?}",
                l["output"],
                [x, y, w, h]
            ));
        } else if colours.len() <= 1 {
            bad.push(format!(
                "{ns} on {} is one flat colour at {:?}",
                l["output"],
                [x, y, w, h]
            ));
        }
    }
    ctx.did(format!("pixels checked: {}", checked.join(", ")));
    Ok(bad)
}

fn screencast(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    if !ctx.caps.portal || !ctx.caps.frontend {
        return skip("no portal or no xdg-desktop-portal");
    }
    let base = ctx.state()?;
    let sessions_before = capture_sessions(&base);
    let types = rng.pick(&["1", "1", "2", "3"]).to_string();
    let cursor = rng.pick(&["1", "2", "4"]).to_string();
    let watch = rng.range(1500, 6000) as u64;
    let address = ctx.env.bus.clone().unwrap_or_default();
    let token = format!("soak{}", ctx.step);
    let out_path = ctx.env.scratch.join(format!("cast-{}.out", ctx.step));
    let out_file = fs::File::create(&out_path).map_err(|e| Fail::Skip(format!("{e}")))?;
    let err_file = out_file
        .try_clone()
        .map_err(|e| Fail::Skip(format!("{e}")))?;
    let mut c = ctx.env.command("python3");
    c.args([
        "-I",
        &portal_script().display().to_string(),
        "screencast",
        &address,
        &token,
        &types,
        &cursor,
        &watch.to_string(),
        if ctx.caps.gst { "1" } else { "0" },
    ])
    .stdin(std::process::Stdio::null())
    .stdout(out_file)
    .stderr(err_file);
    use std::os::unix::process::CommandExt;
    c.process_group(0);
    let start = Instant::now();
    let mut child = c.spawn().map_err(|e| Fail::Skip(format!("python3: {e}")))?;
    let pid = child.id() as i32;
    let read_out = || fs::read_to_string(&out_path).unwrap_or_default();
    let end_child = |child: &mut std::process::Child| {
        crate::env::kill_group(pid, libc::SIGKILL);
        let _ = child.wait();
    };
    // Start's answer.
    let started = loop {
        let text = read_out();
        if let Some(l) = text
            .lines()
            .find(|l| l.starts_with("start ") || l.starts_with("error "))
        {
            break l.to_string();
        }
        if matches!(child.try_wait(), Ok(Some(_))) {
            let text = read_out();
            break text
                .lines()
                .find(|l| l.starts_with("start ") || l.starts_with("error "))
                .map(String::from)
                .unwrap_or_else(|| format!("error exit {}", text.trim()));
        }
        if start.elapsed() > S(30) {
            end_child(&mut child);
            let _ = fs::remove_file(&out_path);
            return Err(Fail::Hang(
                "ScreenCast through xdg-desktop-portal: no answer to Start in 30 s".into(),
            ));
        }
        sleep(20);
    };
    ctx.latency("screencast-start", start.elapsed().as_secs_f64() * 1000.0);
    let words: Vec<&str> = started.split_whitespace().collect();
    if words.first() == Some(&"error") {
        end_child(&mut child);
        let text = read_out();
        let _ = fs::remove_file(&out_path);
        return violation(format!("ScreenCast through the frontend: {}", text.trim()));
    }
    let code = words
        .get(1)
        .and_then(|w| w.parse::<i64>().ok())
        .unwrap_or(99);
    let node = words
        .get(2)
        .and_then(|w| w.parse::<i64>().ok())
        .unwrap_or(-1);
    ctx.did(format!(
        "Start types={types} cursor={cursor}: code {code}, node {node}"
    ));
    if code != 0 || node < 0 {
        let _ = child.wait();
        let _ = fs::remove_file(&out_path);
        // Cursor mode 4 (metadata) is refused by design when unsupported; a
        // window cast with no window to share is refused too.
        if code == 2 && (cursor == "4" || types == "2") {
            return Ok(());
        }
        return violation(format!("ScreenCast Start answered {started}"));
    }
    let t = Instant::now();
    let mut seen = 0;
    while t.elapsed() < MS(watch) {
        let st = ctx.state()?;
        seen = seen.max(capture_sessions(&st));
        // Something to send: the screen changes.
        ctx.pointer(rng.float() * 800.0, 100.0 + rng.float() * 500.0)?;
        sleep(150);
    }
    // The script ends the consumer and closes the session.
    let done = loop {
        if let Ok(Some(status)) = child.try_wait() {
            break Some(status);
        }
        if t.elapsed() > MS(watch) + S(25) {
            end_child(&mut child);
            break None;
        }
        sleep(20);
    };
    let text = read_out();
    let _ = fs::remove_file(&out_path);
    ctx.did(format!(
        "streamed {watch} ms, limen counted {seen} capture sessions (before {sessions_before}); {}",
        text.lines()
            .filter(|l| l.starts_with("gst") || l.starts_with("closed"))
            .collect::<Vec<_>>()
            .join(", ")
    ));
    if done.is_none() {
        return Err(Fail::Hang(format!(
            "ScreenCast through xdg-desktop-portal: the session was not closed 25 s after the stream ({})",
            text.trim()
        )));
    }
    if !text.lines().any(|l| l == "closed") {
        return violation(format!(
            "Session.Close through the frontend: {}",
            text.trim()
        ));
    }
    let (_, ms) = ctx.wait(
        "limen's capture sessions back to where they were",
        S(15),
        move |s| capture_sessions(s) <= sessions_before,
    )?;
    ctx.latency("screencast-stop", ms);
    if ctx.caps.gst && seen <= sessions_before {
        return violation(format!(
            "a ScreenCast stream consumed for {watch} ms, but limen never had a capture session"
        ));
    }
    Ok(())
}

fn clipboard(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    if !ctx.caps.wl_clipboard {
        return skip("no wl-clipboard");
    }
    let size = *rng.pick(&[16usize, 4096, 65536, 1 << 20, 4 << 20, 8 << 20]);
    let primary = rng.chance(0.3);
    let mut payload = String::with_capacity(size);
    let alphabet = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 ";
    let mut r = Rng::new(rng.next_u64());
    while payload.len() < size {
        if payload.len() % 80 == 79 {
            payload.push('\n');
        } else {
            payload.push(alphabet[r.below(alphabet.len() as u64) as usize] as char);
        }
    }
    let file = ctx.env.scratch.join(format!("clip-{}", ctx.step));
    fs::write(&file, &payload).map_err(|e| Fail::Skip(format!("payload: {e}")))?;
    let mut c = ctx.env.command("wl-copy");
    c.arg("--foreground");
    if primary {
        c.arg("--primary");
    }
    c.args(["--type", "text/plain"]);
    c.stdin(fs::File::open(&file).map_err(|e| Fail::Skip(e.to_string()))?);
    let i = ctx.spawn("wl-copy", c, None, Some(S(60)), false)?;
    let id = ctx.clients[i].id;
    sleep(300);
    let start = Instant::now();
    let mut args = vec!["--no-newline", "--type", "text/plain"];
    if primary {
        args.push("--primary");
    }
    let mut got = String::new();
    let mut ok = false;
    for _ in 0..3 {
        let r = ctx.run("wl-paste", &args, S(20));
        if r.timed_out {
            return Err(Fail::Hang(format!(
                "wl-paste of {size} B did not return in 20 s"
            )));
        }
        if r.ok && r.stdout == payload {
            ok = true;
            got = r.stdout;
            break;
        }
        got = if r.ok { r.stdout } else { r.text() };
        // What a paste that was not the copy gave (slow pastes).
        ctx.did(format!(
            "paste {} B at {:.0} ms, not the copy: {:?}",
            got.len(),
            start.elapsed().as_secs_f64() * 1000.0,
            got.chars().take(24).collect::<String>()
        ));
        sleep(300);
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    ctx.latency(
        &format!("paste-{}", if size >= 1 << 20 { "MB" } else { "small" }),
        ms,
    );
    let _ = fs::remove_file(&file);
    if let Some(i) = ctx.clients.iter().position(|c| c.id == id) {
        ctx.end_client(i, libc::SIGTERM);
    }
    ctx.did(format!(
        "{size} B {} in {ms:.0} ms",
        if primary { "primary" } else { "clipboard" }
    ));
    if !ok {
        return violation(format!(
            "wl-paste{} gave {} B, not the {size} B wl-copy offered{}",
            if primary { " --primary" } else { "" },
            got.len(),
            if got.len() < 200 {
                format!(": {got:?}")
            } else {
                String::new()
            }
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------- outputs

const TRANSFORMS: &[&str] = &[
    "normal",
    "normal",
    "normal",
    "90",
    "180",
    "270",
    "flipped",
    "flipped-90",
];

fn output_spec(ctx: &mut Ctx, rng: &mut Rng, name: &str, x: Option<i64>) -> String {
    let size = *rng.pick(&[
        "800x600",
        "1024x768",
        "1280x720",
        "1280x720",
        "1600x900",
        "1920x1080",
    ]);
    // Revision 6 keeps scales on 120ths and tiles on whole physical pixels:
    // 1.1 and 1.75 are the scales whose grid is coarsest (10 and 4 px).
    let scale = *rng.pick(&["1", "1", "1.1", "1.25", "1.5", "1.75", "2"]);
    let t = *rng.pick(TRANSFORMS);
    let pos = x.map(|x| format!("+{x}+0")).unwrap_or_default();
    let _ = ctx;
    format!("{size}@{scale}{pos}:name={name}:transform={t}:make=Soak:model=Out:serial={name}")
}

fn layout_right(st: &Value) -> i64 {
    let l = &st["layout"];
    let x = l[0].as_f64().unwrap_or(0.0) + l[2].as_f64().unwrap_or(1280.0);
    x.round() as i64
}

fn wait_outputs_agree(ctx: &mut Ctx, what: &str) -> R<Value> {
    let start = Instant::now();
    loop {
        let st = ctx.state()?;
        let names = output_names(&st);
        let met = ctx.metator_state()?;
        let mnames: Vec<String> = arr(&met["outputs"])
            .iter()
            .filter_map(|o| o["name"].as_str().map(String::from))
            .collect();
        let mut a = names.clone();
        a.sort();
        let mut b = mnames.clone();
        b.sort();
        let bars = bar_names(&st);
        let all_bars = names
            .iter()
            .all(|n| bars.iter().any(|b| b == &format!("victi-bar-{n}")));
        let no_extra = bars.len() == names.len();
        if a == b && all_bars && no_extra {
            ctx.latency("output-settled", start.elapsed().as_secs_f64() * 1000.0);
            return Ok(st);
        }
        if start.elapsed() > S(30) {
            return violation(format!(
                "{what}: after 30 s limen has {names:?}, metator {mnames:?}, bars {bars:?}"
            ));
        }
        sleep(100);
    }
}

fn output(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    let st = ctx.state()?;
    let names = output_names(&st);
    let windows_before: Vec<String> = arr(&ctx.metator_state()?["windows"])
        .iter()
        .filter_map(|w| w["id"].as_str().map(String::from))
        .collect();
    let choice = rng.below(10);
    if (choice < 4 && names.len() < 3) || names.len() == 1 && choice < 7 {
        ctx.outputs_added += 1;
        let name = if !names.iter().any(|n| n == "HEADLESS-1") && rng.chance(0.5) {
            "HEADLESS-1".to_string()
        } else {
            format!("SOAK-{}", ctx.outputs_added)
        };
        let x = if rng.chance(0.8) {
            Some(layout_right(&st))
        } else {
            None
        };
        let spec = output_spec(ctx, rng, &name, x);
        ctx.debug(&format!("output-add {spec}"))?;
        ctx.did(format!("output-add {spec}"));
    } else if choice < 7 && names.len() > 1 {
        let name = rng.pick(&names).clone();
        ctx.debug(&format!("output-remove {name}"))?;
        ctx.did(format!("output-remove {name}"));
    } else {
        let name = rng.pick(&names).clone();
        let x = st["outputs"]
            .as_array()
            .and_then(|o| o.iter().find(|o| o["name"] == name.as_str()))
            .map(|o| o["rect"][0].as_i64().unwrap_or(0));
        let spec = output_spec(ctx, rng, &name, x);
        let spec = spec.split(':').next().unwrap_or("1280x720").to_string()
            + &format!(":transform={}", rng.pick(TRANSFORMS));
        ctx.debug(&format!("output-set {name} {spec}"))?;
        ctx.did(format!("output-set {name} {spec}"));
    }
    let st = wait_outputs_agree(ctx, "after the output change")?;
    // No window lost.
    let after: Vec<String> = arr(&ctx.metator_state()?["windows"])
        .iter()
        .filter_map(|w| w["id"].as_str().map(String::from))
        .collect();
    let lost: Vec<&String> = windows_before
        .iter()
        .filter(|w| !after.contains(w))
        .collect();
    let limen_ids: Vec<String> = arr(&st["windows"])
        .iter()
        .filter_map(|w| w["identifier"].as_str().map(String::from))
        .collect();
    let really_lost: Vec<&&String> = lost.iter().filter(|w| limen_ids.contains(w)).collect();
    if !really_lost.is_empty() {
        return violation(format!(
            "windows lost by metator after the output change: {really_lost:?}"
        ));
    }
    // Every window metator places is on an output that exists.
    let met = ctx.metator_state()?;
    let names = output_names(&st);
    for w in arr(&met["windows"]) {
        if let Some(o) = w["output"].as_str()
            && !names.iter().any(|n| n == o)
        {
            return violation(format!("{} is on output {o}, which is gone", w["id"]));
        }
    }
    ctx.settle(S(15))?;
    Ok(())
}

fn output_cycle(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    let st = ctx.state()?;
    ctx.outputs_added += 1;
    let name = format!("SOAK-{}", ctx.outputs_added);
    // VICTI_SOAK_FIXED_OUTPUT=WxH[@S]: the same mode every cycle, to tell a
    // cache per size from a leak per output.
    let spec = match std::env::var("VICTI_SOAK_FIXED_OUTPUT") {
        Ok(m) if !m.is_empty() => format!("{m}+{}+0:name={name}", layout_right(&st)),
        _ => output_spec(ctx, rng, &name, Some(layout_right(&st))),
    };
    ctx.debug(&format!("output-add {spec}"))?;
    ctx.did(format!("output-add {spec}"));
    wait_outputs_agree(ctx, "after output-add")?;
    if rng.chance(0.5) {
        let _ = ctx.metator(&["action", "move-window-to-output-right"]);
        ctx.did("a window moved to it");
        ctx.settle(S(10))?;
    }
    ctx.debug(&format!("output-remove {name}"))?;
    ctx.did("removed");
    wait_outputs_agree(ctx, "after output-remove")?;
    ctx.settle(S(10))?;
    Ok(())
}

// ---------------------------------------------------------------- settings

fn modules(rng: &mut Rng, pool: &[&str]) -> String {
    let mut chosen: Vec<&str> = pool.iter().copied().filter(|_| rng.chance(0.6)).collect();
    // A shuffle.
    for i in (1..chosen.len()).rev() {
        let j = rng.below(i as u64 + 1) as usize;
        chosen.swap(i, j);
    }
    format!(
        "[{}]",
        chosen
            .iter()
            .map(|m| format!("\"{m}\""))
            .collect::<Vec<_>>()
            .join(", ")
    )
}

fn config(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    let which = rng.below(5);
    let (name, text) = match which {
        0 => {
            let scheme = if rng.chance(0.5) { "dark" } else { "light" };
            (
                "victi.toml",
                format!(
                    "version = 1\n[appearance]\nscheme = \"{scheme}\"\naccent = \"#{}\"\nfont = \"{}\"\nfont_size = {}.0\nreduced_motion = {}\nhigh_contrast = {}\n",
                    rng.color(),
                    rng.pick(&["Inter", "Sans", "DejaVu Sans", "Noto Sans"]),
                    rng.range(8, 16),
                    rng.chance(0.2),
                    rng.chance(0.1)
                ),
            )
        }
        1 => (
            "metator.toml",
            format!(
                "version = 1\nmode = \"{}\"\n[columns]\ndefault_width = {:.2}\ngap = {}.0\nouter_gap = {}.0\n[focus]\nfollows_mouse = {}\n[frames]\nenabled = {}\ntiled = \"{}\"\n",
                rng.pick(&["scrolling", "scrolling", "scrolling", "tiling", "stacking"]),
                0.3 + rng.float() * 0.4,
                rng.range(0, 16),
                rng.range(0, 16),
                rng.chance(0.2),
                rng.chance(0.92),
                rng.pick(&["border", "border", "title", "none"])
            ),
        ),
        2 => {
            // The clock stays (the calendar is exercised through it).
            let left = modules(rng, &["workspaces", "title"]);
            let right = modules(rng, &["tray", "network", "volume", "battery"]);
            (
                "shell.toml",
                format!(
                    "version = 2\n[bar]\nenabled = true\nposition = \"{}\"\nheight = {}\nmodules_left = {left}\nmodules_center = [\"clock\"]\nmodules_right = {right}\n[bar.clock]\nformat = \"{}\"\nshow_date = {}\n[notifications]\nposition = \"{}\"\ntimeout_ms = {}\nmax_visible = {}\n",
                    if rng.chance(0.75) { "top" } else { "bottom" },
                    rng.range(28, 56),
                    rng.pick(&["%H:%M", "%H:%M", "%a %d %b %H:%M", "%I:%M %p"]),
                    rng.chance(0.6),
                    rng.pick(&[
                        "top-right",
                        "top-right",
                        "top-left",
                        "bottom-right",
                        "bottom-left"
                    ]),
                    rng.range(1500, 10000),
                    rng.range(1, 8)
                ) + &format!(
                    "[dock]\npinned = {}\nhide = \"{}\"\nicon_size = {}\nmagnification = {:.1}\n[lock]\nmonitors_off_after = {}\n",
                    rng.pick(&[
                        "[\"soakdock-a\", \"soakdock-b\"]",
                        "[\"soakdock-b\", \"soakdock-a\", \"soakdock-c\"]",
                        "[\"soakdock-c\"]",
                        "[]"
                    ]),
                    rng.pick(&[
                        "under-windows",
                        "under-windows",
                        "under-windows",
                        "never",
                        "always"
                    ]),
                    rng.pick(&["48", "48", "32", "64"]),
                    rng.pick(&[1.6, 1.6, 1.0, 2.0]),
                    ctx.monitors_off
                ),
            )
        }
        3 => (
            "limen.toml",
            format!(
                "version = 1\n[input.keyboard]\nrepeat_delay = {}\nrepeat_rate = {}\n[cursor]\nsize = {}\n[motion]\nenabled = {}\nspring_stiffness = {}.0\ndamping_ratio = {:.2}\n",
                rng.range(300, 900),
                rng.range(15, 40),
                rng.pick(&["16", "24", "24", "32", "48"]),
                rng.chance(0.85),
                rng.range(300, 1500),
                0.6 + rng.float() * 0.6
            ),
        ),
        _ => {
            let n = *rng.pick(&["victi.toml", "metator.toml", "shell.toml", "limen.toml"]);
            let _ = fs::remove_file(ctx.config_dir.join(n));
            ctx.did(format!("removed {n} (the defaults again)"));
            ("", String::new())
        }
    };
    if !name.is_empty() {
        if let Some(checker) = ctx.caps.victi_config.clone() {
            let tmp = ctx.env.scratch.join(name);
            let _ = fs::write(&tmp, &text);
            let ran = ctx.run(&checker, &["check", &tmp.display().to_string()], S(10));
            let _ = fs::remove_file(&tmp);
            if !ran.ok {
                // The soak's own mistake: a setting the schema refuses.
                ctx.note(
                    "config-refused",
                    json!({"file": name, "text": text, "why": ran.text()}),
                );
                return skip(format!("victi-config refused the generated {name}"));
            }
        }
        ctx.write_config(name, &text)
            .map_err(|e| Fail::Skip(format!("writing {name}: {e}")))?;
        ctx.did(format!("wrote {name}: {}", text.replace('\n', " ")));
    }
    let starts_before: usize = ["metator", "victi-shell", "victi-portal"]
        .iter()
        .map(|p| ctx.log.start_count(p))
        .sum();
    sleep(1500);
    ctx.settle(S(20))?;
    ctx.log.scan(ctx.step);
    let starts_after: usize = ["metator", "victi-shell", "victi-portal"]
        .iter()
        .map(|p| ctx.log.start_count(p))
        .sum();
    if starts_after != starts_before {
        return violation(format!("a part restarted after {name} was rewritten"));
    }
    let st = ctx.state()?;
    if layer_named(&st, "victi-bar").is_none() {
        // The bar may be on its way back after a change of its settings.
        ctx.wait("the bar after a settings change", S(20), |s| {
            layer_named(s, "victi-bar").is_some()
        })?;
    }
    Ok(())
}

// ---------------------------------------------------------------- restarts

fn kill_part(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    match rng.below(10) {
        0..=3 => restart_metator(ctx, rng),
        4 | 5 => {
            let Some(pid) = ctx.part_pid("victi-shell") else {
                return violation("no victi-shell running");
            };
            old_enough(ctx, part_age(ctx, "victi-shell"), "the supervisor")?;
            let st = ctx.state()?;
            let old: Vec<String> = arr(&st["layers"])
                .iter()
                .filter(|l| {
                    l["mapped"] == true
                        && l["namespace"]
                            .as_str()
                            .is_some_and(|n| n.starts_with("victi-bar"))
                })
                .map(|l| l["id"].to_string())
                .collect();
            let starts = ctx.log.start_count("victi-shell");
            ctx.killed("victi-shell");
            crate::env::kill_pid(
                pid,
                if rng.chance(0.7) {
                    libc::SIGKILL
                } else {
                    libc::SIGTERM
                },
            );
            ctx.did(format!("victi-shell {pid} killed"));
            let t = Instant::now();
            wait_start(ctx, "victi-shell", starts, S(30))?;
            let n_out = output_names(&st).len();
            let (_, _) = ctx.wait("a new bar on every output", S(40), move |s| {
                let bars: Vec<&Value> = arr(&s["layers"])
                    .iter()
                    .filter(|l| {
                        l["mapped"] == true
                            && l["namespace"]
                                .as_str()
                                .is_some_and(|n| n.starts_with("victi-bar"))
                    })
                    .collect();
                bars.len() == n_out && bars.iter().all(|b| !old.contains(&b["id"].to_string()))
            })?;
            ctx.latency("shell-restart", t.elapsed().as_secs_f64() * 1000.0);
            shell_whole(ctx, "after the supervisor was killed")?;
            ctx.shell_msg(&["status"]).map(|_| ())
        }
        6 | 7 => {
            // Scenes share hosts (`scaena host`: the bars, notifications,
            // launcher, OSD in one; the private ones in another): a host
            // killed takes all its scenes, and the supervisor starts it again.
            let procs = crate::monitor::discover(&ctx.runtime, &[], &[]);
            let hosts: Vec<&crate::monitor::Proc> = procs
                .iter()
                .filter(|p| p.role.starts_with("scaena:"))
                .collect();
            if hosts.is_empty() {
                return skip("no scene host running");
            }
            let p = hosts[rng.range(0, hosts.len() as i64 - 1) as usize];
            let scene = p.role.clone();
            old_enough(ctx, proc_age(p.pid), &scene)?;
            let (pid, role) = (p.pid, p.role.clone());
            crate::env::kill_pid(pid, libc::SIGKILL);
            ctx.did(format!("scene {role} ({pid}) killed"));
            let t = Instant::now();
            loop {
                let procs = crate::monitor::discover(&ctx.runtime, &[], &[]);
                if procs.iter().any(|q| q.role == role && q.pid != pid) {
                    break;
                }
                if t.elapsed() > S(30) {
                    return violation(format!(
                        "the scene {role} was not started again within 30 s"
                    ));
                }
                sleep(100);
            }
            ctx.latency("scene-restart", t.elapsed().as_secs_f64() * 1000.0);
            let n_out = arr(&ctx.state()?["outputs"]).len();
            ctx.wait("a bar on every output again", S(30), move |s| {
                arr(&s["layers"])
                    .iter()
                    .filter(|l| {
                        l["mapped"] == true
                            && l["namespace"]
                                .as_str()
                                .is_some_and(|n| n.starts_with("victi-bar"))
                    })
                    .count()
                    >= n_out
            })?;
            let _ = scene;
            Ok(())
        }
        _ => {
            if !ctx.caps.portal {
                return skip("no portal");
            }
            let Some(pid) = ctx.part_pid("victi-portal") else {
                return violation("no victi-portal running");
            };
            old_enough(ctx, part_age(ctx, "victi-portal"), "the portal")?;
            let starts = ctx.log.start_count("victi-portal");
            ctx.killed("victi-portal");
            crate::env::kill_pid(
                pid,
                if rng.chance(0.7) {
                    libc::SIGKILL
                } else {
                    libc::SIGTERM
                },
            );
            ctx.did(format!("victi-portal {pid} killed"));
            let t = Instant::now();
            wait_start(ctx, "victi-portal", starts, S(30))?;
            loop {
                let r = ctx.busctl(&[
                    "call",
                    "org.freedesktop.DBus",
                    "/org/freedesktop/DBus",
                    "org.freedesktop.DBus",
                    "NameHasOwner",
                    "s",
                    PORTAL,
                ]);
                if r.stdout.trim() == "b true" {
                    break;
                }
                if t.elapsed() > S(30) {
                    return violation("the restarted portal did not take its bus name within 30 s");
                }
                sleep(100);
            }
            ctx.latency("portal-restart", t.elapsed().as_secs_f64() * 1000.0);
            Ok(())
        }
    }
}

/// A part younger than 12 s is not killed (the launcher would count a
/// quick failure): a walk skips it, a loop waits it out.
fn old_enough(ctx: &Ctx, age: f64, what: &str) -> R<()> {
    if age >= 12.0 {
        return Ok(());
    }
    if ctx.looping {
        sleep(((12.0 - age) * 1000.0) as u64 + 200);
        return Ok(());
    }
    skip(format!(
        "{what} started {age:.0} s ago (the launcher would count a quick failure)"
    ))
}

fn proc_age(pid: i32) -> f64 {
    // Field 22 of stat: start time in ticks since boot.
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    let start: f64 = stat
        .rsplit_once(')')
        .and_then(|(_, r)| r.split_whitespace().nth(19))
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0);
    let uptime: f64 = fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|u| u.split_whitespace().next().and_then(|v| v.parse().ok()))
        .unwrap_or(0.0);
    uptime - start / monitor::ticks_per_second()
}

fn wait_start(ctx: &mut Ctx, what: &str, before: usize, limit: Duration) -> R<()> {
    let t = Instant::now();
    loop {
        ctx.log.scan(ctx.step);
        if ctx.log.start_count(what) > before {
            return Ok(());
        }
        if t.elapsed() > limit {
            return violation(format!(
                "{what} was not started again within {} s",
                limit.as_secs()
            ));
        }
        sleep(50);
    }
}

fn metator_restart(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    // Something to keep in place: windows on two workspaces, sometimes one
    // floating, sometimes stacking mode, sometimes the second workspace shown.
    while stubs_alive(ctx) < 3 {
        open_stub(ctx, rng, true)?;
    }
    if rng.chance(0.5) {
        ctx.metator(&["action", "move-window-to-workspace-down"])?;
        ctx.did("a window to the workspace below");
    }
    if rng.chance(0.3) {
        ctx.metator(&["action", "toggle-floating"])?;
        ctx.did("one floating");
    }
    if rng.chance(0.3) {
        ctx.metator(&["action", "toggle-mode"])?;
        ctx.did("mode toggled");
    }
    let ws = rng.range(1, 2).to_string();
    ctx.metator(&["action", "focus-workspace", &ws])?;
    ctx.did(format!("workspace {ws} shown"));
    ctx.settle(S(10))?;
    // In a loop: wait out the launcher's quick-failure window instead of skipping.
    let age = part_age(ctx, "metator");
    if age < 12.0 {
        sleep(((12.0 - age) * 1000.0) as u64 + 100);
    }
    restart_metator(ctx, rng)
}

fn restart_metator(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    let Some(pid) = ctx.part_pid("metator") else {
        return violation("no metator running");
    };
    old_enough(ctx, part_age(ctx, "metator"), "metator")?;
    ctx.settle(S(10))?;
    let before = ctx.metator_state()?;
    // Where each window is and its states (floating, maximized, full
    // screen, minimized: what the tags keep).
    let place = |st: &Value| -> Vec<(String, String, i64, String)> {
        let mut v: Vec<(String, String, i64, String)> = arr(&st["windows"])
            .iter()
            .map(|w| {
                let flags: Vec<&str> = ["floating", "maximized", "fullscreen", "minimized"]
                    .into_iter()
                    .filter(|f| w[*f] == true)
                    .collect();
                (
                    w["id"].as_str().unwrap_or("").to_string(),
                    w["output"].as_str().unwrap_or("").to_string(),
                    w["workspace"].as_i64().unwrap_or(-1),
                    flags.join(" "),
                )
            })
            .collect();
        v.sort();
        v
    };
    // Each output's shown workspace and its layout.
    let shown = |st: &Value| -> Vec<(String, i64, String)> {
        arr(&st["outputs"])
            .iter()
            .filter_map(|o| {
                let w = arr(&o["workspaces"]).iter().find(|w| w["active"] == true)?;
                Some((
                    o["name"].as_str().unwrap_or("").to_string(),
                    w["index"].as_i64().unwrap_or(-1),
                    w["layout"].as_str().unwrap_or("").to_string(),
                ))
            })
            .collect()
    };
    let shown_before = shown(&before);
    let was = place(&before);
    let bare_before = crate::check::frameless(&ctx.state()?);
    let focus = before["focus"]["window"].clone();
    let mode = before["mode"].clone();
    let starts = ctx.log.start_count("metator");
    let sig = if rng.chance(0.75) {
        libc::SIGKILL
    } else {
        libc::SIGTERM
    };
    crate::env::kill_pid(pid, sig);
    ctx.killed("metator");
    ctx.did(format!(
        "metator {pid} killed ({})",
        if sig == libc::SIGKILL { "KILL" } else { "TERM" }
    ));
    let t = Instant::now();
    wait_start(ctx, "metator", starts, S(30))?;
    let (_, _) = ctx.wait("the new metator bound", S(30), |s| s["wm"]["bound"] == true)?;
    ctx.latency("metator-restart-bound", t.elapsed().as_secs_f64() * 1000.0);
    ctx.wait("settled after the restart", S(30), |s| s["settled"] == true)?;
    ctx.latency(
        "metator-restart-settled",
        t.elapsed().as_secs_f64() * 1000.0,
    );
    // Windows that closed meanwhile (clients that exited) are not compared.
    let mut now = place(&ctx.metator_state()?);
    let mut tries = 0;
    while now.len() != was.len() && tries < 20 {
        sleep(250);
        now = place(&ctx.metator_state()?);
        tries += 1;
    }
    let after = ctx.metator_state()?;
    let moved: Vec<String> = was
        .iter()
        .filter(|w| !now.contains(w))
        .map(|w| {
            let n = now.iter().find(|x| x.0 == w.0);
            format!(
                "{} was {}/{} {} now {:?}",
                w.0,
                w.1,
                w.2,
                w.3,
                n.map(|n| format!("{}/{} {}", n.1, n.2, n.3))
            )
        })
        .collect();
    let mut problems = Vec::new();
    if !moved.is_empty() {
        problems.push(format!("windows not where they were: {}", moved.join("; ")));
    }
    if after["focus"]["window"] != focus {
        problems.push(format!(
            "focus was {focus}, is {}",
            after["focus"]["window"]
        ));
    }
    if after["mode"] != mode {
        problems.push(format!("mode was {mode}, is {}", after["mode"]));
    }
    let shown_after = shown(&after);
    if shown_after != shown_before {
        problems.push(format!(
            "shown workspaces (output, index, layout) were {shown_before:?}, are {shown_after:?}"
        ));
    }
    // Frames back on every shown window (if frames are on).
    let st = ctx.state()?;
    let newly = |st: &Value| -> Vec<String> {
        crate::check::frameless(st)
            .into_iter()
            .filter(|a| !bare_before.contains(a))
            .collect()
    };
    let bare = newly(&st);
    if !bare.is_empty() {
        sleep(1500);
        let st = ctx.state()?;
        let bare = newly(&st);
        if !bare.is_empty() {
            problems.push(format!(
                "shown windows without a frame after the restart: {bare:?}"
            ));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        violation(format!("after a metator restart: {}", problems.join(" | ")))
    }
}

// ---------------------------------------------------------------- idle

fn idle(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    ctx.reap();
    let busy: Vec<String> = ctx
        .clients
        .iter()
        .filter(|c| c.busy)
        .map(|c| c.kind.clone())
        .collect();
    let secs = rng.range(15, 60) as u64;
    // The session's own start is not rest: the wallpaper fades its picture
    // in, the launcher reads the applications. A walk's first steps wait
    // for it to be over (a minute after the start).
    let since_start = ctx.secs();
    if since_start < START_UP {
        std::thread::sleep(Duration::from_secs_f64(START_UP - since_start));
        ctx.did(format!(
            "waited for the start to be over ({since_start:.0} s in)"
        ));
    }
    ctx.pointer(5.0, 400.0)?;
    ctx.settle(S(20))?;
    // Popups time out (5 s by default): let them go first.
    let _ = ctx.wait("no notification cards before idling", S(15), |s| {
        layer_named(s, "victi-notifications").is_none()
    });
    // What the steps before started (a scene on an output just added, a
    // host started again) is not rest either: every scene of every host is
    // waited for until it rests, up to 30 s.
    let st = ctx.state()?;
    let scenes = idle_scene_names(ctx, &st);
    let t = Instant::now();
    let mut restless: Vec<String> = Vec::new();
    while t.elapsed() < S(30) {
        let counts = scene_counts(ctx, &scenes);
        restless = counts
            .as_object()
            .map(|m| {
                m.iter()
                    .filter(|(_, c)| c["resting"] == false)
                    .map(|(n, _)| n.clone())
                    .collect()
            })
            .unwrap_or_default();
        if restless.is_empty() {
            break;
        }
        sleep(500);
    }
    if !restless.is_empty() {
        ctx.did(format!("scenes not resting after 30 s: {restless:?}"));
    }
    let st0 = ctx.state()?;
    // Everything asked of the session is asked before and after the period,
    // never during it: a `--say` or a debug request is itself a wake-up.
    let frames0 = scene_counts(ctx, &scenes);
    // What each scene says keeps it awake and wakes it, so far (counters:
    // the period's are what grew).
    let awake0: Vec<(String, String)> = scenes
        .iter()
        .map(|n| (n.clone(), ctx.say(n, &["awake"]).unwrap_or_default()))
        .collect();
    let wakes0 = ctx.debug("wakes").ok();
    let procs = crate::monitor::discover(&ctx.runtime, &ctx.started(), &[]);
    let threads0: Vec<(String, i32, Vec<crate::monitor::ThreadUse>)> = procs
        .iter()
        .filter(|p| p.core)
        .map(|p| (p.role.clone(), p.pid, crate::monitor::threads(p.pid)))
        .collect();
    let t = Instant::now();
    std::thread::sleep(S(secs));
    let dt = t.elapsed().as_secs_f64();
    let threads1: Vec<(String, i32, Vec<crate::monitor::ThreadUse>)> = procs
        .iter()
        .filter(|p| p.core)
        .map(|p| (p.role.clone(), p.pid, crate::monitor::threads(p.pid)))
        .collect();
    let rates = crate::monitor::thread_rates(&threads0, &threads1, dt);
    let wakes1 = ctx.debug("wakes").ok();
    let st1 = ctx.state()?;
    let frames1 = scene_counts(ctx, &scenes);
    let frames = st1["frames"]
        .as_u64()
        .unwrap_or(0)
        .saturating_sub(st0["frames"].as_u64().unwrap_or(0));
    // Per process, from its threads (the requests above came after the
    // second look): voluntary switches (wake-ups), CPU.
    let mut cpu = serde_json::Map::new();
    let mut wake = serde_json::Map::new();
    let mut preempted = serde_json::Map::new();
    for (role, pid, _) in &threads1 {
        let mine = rates.iter().filter(|r| r.pid == *pid);
        let (w, c, n) = mine.fold((0.0, 0.0, 0.0), |a, r| {
            (a.0 + r.wakes, a.1 + r.cpu_ms, a.2 + r.preempted)
        });
        let key = if wake.contains_key(role) {
            format!("{role}#{pid}")
        } else {
            role.clone()
        };
        cpu.insert(key.clone(), json!((c * 1000.0).round() / 1000.0));
        wake.insert(key.clone(), json!((w * 10.0).round() / 10.0));
        preempted.insert(key, json!((n * 10.0).round() / 10.0));
    }
    let top_threads: Vec<Value> = rates
        .iter()
        .filter(|r| r.wakes >= 0.5 || r.cpu_ms >= 1.0)
        .take(16)
        .map(crate::monitor::thread_rate_json)
        .collect();
    let scene_frames = count_diff(&frames0, &frames1);
    // The scenes that went round: what they say now, beside what they said.
    let mut awake = serde_json::Map::new();
    for (n, before) in &awake0 {
        if scene_frames[n.as_str()]["rounds"].as_f64().unwrap_or(0.0) > 0.0 {
            let now = ctx.say(n, &["awake"]).unwrap_or_default();
            awake.insert(
                n.clone(),
                json!({"before": before.trim(), "after": now.trim()}),
            );
        }
    }
    let limen_wakes = match (&wakes0, &wakes1) {
        (Some(a), Some(b)) => count_diff(a, b),
        _ => Value::Null,
    };
    let per_min = frames as f64 / dt * 60.0;
    let out_frames: serde_json::Map<String, Value> = arr(&st1["outputs"])
        .iter()
        .map(|o| {
            let name = o["name"].as_str().unwrap_or("?").to_string();
            let before = arr(&st0["outputs"])
                .iter()
                .find(|p| p["name"] == o["name"])
                .and_then(|p| p["frames"].as_u64())
                .unwrap_or(0);
            (
                name,
                json!(o["frames"].as_u64().unwrap_or(0).saturating_sub(before)),
            )
        })
        .collect();
    let dark = power_of(&st1).iter().any(|(_, p)| p == "off");
    ctx.note(
        "idle",
        json!({"seconds": dt, "frames": frames, "frames_per_min": per_min, "busy_clients": busy, "per_output": out_frames,
               "visible_windows": mapped_windows(&st1).iter().filter(|w| w["visible"] == true).map(|w| w["app_id"].clone()).collect::<Vec<_>>(),
               "mapped_layers": arr(&st1["layers"]).iter().filter(|l| l["mapped"] == true).map(|l| l["namespace"].clone()).collect::<Vec<_>>(),
               "cpu_ms_per_s": cpu, "wakeups_per_s": wake, "preempted_per_s": preempted,
               "threads": top_threads, "scene_frames": scene_frames, "limen_wakes": limen_wakes, "awake": awake,
               "power": st1["power"], "dark": dark,
               "windows": mapped_windows(&st1).len()}),
    );
    ctx.did(format!(
        "{dt:.0} s idle: {frames} frames, busy clients {busy:?}"
    ));
    let mut problems: Vec<String> = Vec::new();
    // The clock animates its digits at each minute (up to about ten
    // frames on each output, a bar on each): an idle period crosses at most
    // one or two minutes.
    let clock_allowance = 10 * ((dt / 60.0).ceil() as u64 + 1);
    let outputs = arr(&st1["outputs"]).len().max(1) as u64;
    if busy.is_empty() && per_min > 6.0 * outputs as f64 && frames > clock_allowance * outputs {
        problems.push(format!(
            "{frames} frames drawn in {dt:.0} s of idling with nothing animating ({per_min:.1}/min)"
        ));
    }
    // Wake-ups: a process of the session at rest sleeps. limen and the X11
    // side serve busy clients; the rest has no reason to wake either way.
    // The software renderer's threads (lavapipe's queue and its llvmpipe
    // rasterizers, named after the thread that opened the device) wake a few
    // hundred times for each frame drawn: they are judged by the frames
    // (above, and the scenes' below), and must sleep when nothing is drawn.
    let any_painted = scene_frames.as_object().is_some_and(|m| {
        m.values()
            .any(|d| d["painted"].as_f64().unwrap_or(0.0) > 0.0)
    });
    let scene_work: f64 = scene_frames.as_object().map_or(0.0, |m| {
        m.values()
            .map(|d| {
                let painted = d["painted"].as_f64().unwrap_or(0.0);
                let rounds = d["rounds"].as_f64().unwrap_or(0.0);
                12.0 * painted + if rounds > 0.0 { 3.0 } else { 0.0 }
            })
            .sum()
    });
    for (role, pid, _) in &threads1 {
        let limit = idle_wake_limit(role);
        if !busy.is_empty() && matches!(role.as_str(), "limen" | "Xwayland" | "xwayland-satellite")
        {
            continue;
        }
        let drew = if role.starts_with("limen") {
            frames > 0
        } else {
            any_painted
        };
        let mine = |r: &&crate::monitor::ThreadRate| r.pid == *pid;
        let own: f64 = rates
            .iter()
            .filter(mine)
            .filter(|r| !driver_thread(&r.comm))
            .map(|r| r.wakes)
            .sum();
        let driver: f64 = rates
            .iter()
            .filter(mine)
            .filter(|r| driver_thread(&r.comm))
            .map(|r| r.wakes)
            .sum();
        let worst = |of_driver: bool| -> String {
            rates
                .iter()
                .filter(mine)
                .filter(|r| driver_thread(&r.comm) == of_driver && r.wakes >= 0.5)
                .take(3)
                .map(|r| {
                    format!(
                        "{} ({}) {:.1}/s {:.2} ms/s",
                        r.comm, r.tid, r.wakes, r.cpu_ms
                    )
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        // A scene host's threads do a dozen wake-ups for each frame a scene
        // paints (its render, the thread that hands frames over, its
        // Wayland queue, accessibility, the glyph workshop) and a few for
        // each scene told something once (its render and its logic): the
        // clock's minute and what it says, the current output. Those are
        // not continuing; what is left is.
        let allowance = if role.starts_with("scaena:") {
            scene_work
        } else {
            0.0
        };
        let own_left = (own * dt - allowance).max(0.0) / dt;
        if own_left > limit {
            problems.push(format!(
                "{role} woke {own:.1} times a second at rest ({own_left:.1} beyond what its scenes' frames and news cost; limit {limit}): {}",
                worst(false)
            ));
        }
        if !drew && driver > limit {
            problems.push(format!(
                "{role}'s renderer threads woke {driver:.1} times a second with nothing drawn: {}",
                worst(true)
            ));
        }
    }
    // Scenes that painted while nothing happened.
    let painted: Vec<String> = scene_frames
        .as_object()
        .map(|m| {
            m.iter()
                .filter_map(|(n, d)| {
                    let p = d["painted"].as_f64().unwrap_or(0.0) as u64;
                    // The clock's minute (one round of its digits).
                    (p as f64 > 2.0 + clock_allowance as f64).then(|| format!("{n} painted {p}"))
                })
                .collect()
        })
        .unwrap_or_default();
    if !painted.is_empty() {
        problems.push(format!("scenes drew at rest: {}", painted.join(", ")));
    }
    // limen's oracle: no motion left running at rest.
    if busy.is_empty() && st1["motion"]["moving"] == true {
        problems.push(format!(
            "motion still running after {dt:.0} s at rest: {}",
            st1["motion"]
        ));
    }
    if problems.is_empty() {
        return Ok(());
    }
    let awake = idle_dump(ctx, &st1, &scenes, &rates);
    violation(format!(
        "at rest{}: {}{}",
        if dark { " (monitors off)" } else { "" },
        problems.join(" | "),
        if awake.is_empty() {
            String::new()
        } else {
            format!(" || scenes awake: {awake}")
        }
    ))
}

/// Seconds after the session's start before an idle period may begin.
const START_UP: f64 = 60.0;

/// The software renderer's threads: llvmpipe's rasterizers, and lavapipe's
/// queue thread, which takes the name of the thread that opened the device
/// (limen's `gpu device creation`, the scene host's `card`).
fn driver_thread(comm: &str) -> bool {
    comm.starts_with("llvmpipe-") || comm.starts_with("gpu device crea") || comm == "card"
}

/// Wake-ups a second a part of the session may have at rest. A fresh
/// session measures limen 0, the scene hosts 0 (their clock's minute
/// aside), everything else 0; these leave room for a timer of a part's own
/// (the lock daemon's idle notices, the bus, the minute).
fn idle_wake_limit(role: &str) -> f64 {
    let env = std::env::var("VICTI_SOAK_IDLE_WAKES")
        .ok()
        .and_then(|v| v.parse::<f64>().ok());
    if let Some(v) = env {
        return v;
    }
    match role {
        "limen" => 5.0,
        r if r.starts_with("scaena:") => 3.0,
        _ => 3.0,
    }
}

/// The scenes whose counters an idle period reads: the shell's that are
/// always there, and every `victi-` layer limen has.
fn idle_scene_names(ctx: &Ctx, st: &Value) -> Vec<String> {
    let mut names: Vec<String> = vec![
        "victi-launcher".into(),
        "victi-notifications".into(),
        "victi-osd".into(),
    ];
    let mut add = |ns: &str| {
        if ns.starts_with("victi-") && !names.iter().any(|n| n == ns) {
            names.push(ns.to_string());
        }
    };
    for l in arr(&st["layers"]) {
        if let Some(ns) = l["namespace"].as_str() {
            add(ns);
        }
    }
    // And every scene each host runs (`list`: `NAME running …`), the
    // private host's closed ones too.
    for (_, _, host) in host_names(ctx) {
        for line in ctx.say(&host, &["list"]).unwrap_or_default().lines() {
            if let Some(name) = line.split_whitespace().next()
                && line.contains(" running ")
            {
                add(name);
            }
        }
    }
    names
}

/// Every scene host of the session: its role, pid and the name it answers
/// to (`--answer-as`).
fn host_names(ctx: &Ctx) -> Vec<(String, i32, String)> {
    let mut out = Vec::new();
    for p in crate::monitor::discover(&ctx.runtime, &ctx.started(), &[]) {
        if !p.role.starts_with("scaena:") {
            continue;
        }
        let cmd = fs::read(format!("/proc/{}/cmdline", p.pid)).unwrap_or_default();
        let args: Vec<String> = cmd
            .split(|b| *b == 0)
            .map(|a| String::from_utf8_lossy(a).into_owned())
            .collect();
        if let Some(name) = args
            .windows(2)
            .find(|w| w[0] == "--answer-as")
            .map(|w| w[1].clone())
        {
            out.push((p.role, p.pid, name));
        }
    }
    out
}

/// `frames` of each scene, as numbers by name.
fn scene_counts(ctx: &Ctx, names: &[String]) -> Value {
    let mut out = serde_json::Map::new();
    for n in names {
        let Some(line) = ctx.say(n, &["frames"]) else {
            continue;
        };
        let words: Vec<&str> = line.split_whitespace().collect();
        let mut m = serde_json::Map::new();
        for pair in words.chunks(2) {
            match pair {
                [k, v] if *k == "resting" => {
                    m.insert((*k).to_string(), json!(*v == "yes"));
                }
                [k, v] => {
                    if let Ok(v) = v.parse::<u64>() {
                        m.insert((*k).to_string(), json!(v));
                    }
                }
                _ => {}
            }
        }
        out.insert(n.clone(), Value::Object(m));
    }
    Value::Object(out)
}

/// What grew between two readings of the same counters (objects of numbers,
/// at any depth; arrays of objects with a `pid` or `name` are matched by
/// it): only what changed is kept.
fn count_diff(a: &Value, b: &Value) -> Value {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            let mut out = serde_json::Map::new();
            for (k, vb) in y {
                let va = x.get(k).unwrap_or(&Value::Null);
                let d = count_diff(va, vb);
                let keep = match &d {
                    Value::Null => false,
                    Value::Number(n) => n.as_f64() != Some(0.0),
                    Value::Object(m) => !m.is_empty(),
                    Value::Array(v) => !v.is_empty(),
                    _ => true,
                };
                if keep {
                    out.insert(k.clone(), d);
                }
            }
            Value::Object(out)
        }
        (Value::Array(x), Value::Array(y)) => {
            let key = |v: &Value| {
                v.get("id")
                    .or_else(|| v.get("name"))
                    .or_else(|| v.get("pid"))
                    .cloned()
            };
            let mut out = Vec::new();
            for vb in y {
                let Some(k) = key(vb) else { continue };
                let va = x
                    .iter()
                    .find(|v| key(v).as_ref() == Some(&k))
                    .unwrap_or(&Value::Null);
                let d = count_diff(va, vb);
                if d.as_object().is_some_and(|m| !m.is_empty()) {
                    let mut d = d;
                    d["key"] = k;
                    if let Some(pid) = vb.get("pid") {
                        d["pid"] = pid.clone();
                    }
                    out.push(d);
                }
            }
            Value::Array(out)
        }
        (Value::Number(_) | Value::Null, Value::Number(n)) => {
            let was = a.as_f64().unwrap_or(0.0);
            let d = n.as_f64().unwrap_or(0.0) - was;
            if d == 0.0 { Value::Null } else { json!(d) }
        }
        _ => Value::Null,
    }
}

/// After a failed idle period: what each part says keeps it going, into
/// `violations/step-N-idle/`. limen's counters over 2 s more (who commits,
/// who asks for frames, which of its own timers fire), each scene's reason
/// to stay awake, each scene host's services, metator's state, the threads.
fn idle_dump(
    ctx: &mut Ctx,
    st: &Value,
    scenes: &[String],
    rates: &[crate::monitor::ThreadRate],
) -> String {
    let dir = ctx
        .out
        .join("violations")
        .join(format!("step-{}-idle", ctx.step));
    let _ = fs::create_dir_all(&dir);
    let put = |name: &str, v: &Value| {
        let _ = fs::write(
            dir.join(name),
            serde_json::to_string_pretty(v).unwrap_or_default(),
        );
    };
    put("limen-state.json", st);
    let a = ctx.debug("wakes").ok();
    let t = Instant::now();
    sleep(2000);
    let b = ctx.debug("wakes").ok();
    let dt = t.elapsed().as_secs_f64();
    if let (Some(a), Some(b)) = (&a, &b) {
        put(
            "limen-wakes-2s.json",
            &json!({"seconds": dt, "grew": count_diff(a, b), "now": b}),
        );
    }
    // `awake` asks a scene's render to say why it does not rest from its
    // next round on: asked, a second's rounds, asked again for the answer.
    for n in scenes {
        let _ = ctx.say(n, &["awake"]);
    }
    let frames_a = scene_counts(ctx, scenes);
    sleep(1000);
    let frames_b = scene_counts(ctx, scenes);
    let mut awake = serde_json::Map::new();
    for n in scenes {
        if let Some(text) = ctx.say(n, &["awake"]) {
            awake.insert(n.clone(), json!(text.trim()));
        }
    }
    let grew = count_diff(&frames_a, &frames_b);
    // The scenes that went round in that second, and what they said.
    let summary: Vec<String> = awake
        .iter()
        .filter(|(n, _)| grew[n.as_str()]["rounds"].as_f64().unwrap_or(0.0) > 0.0)
        .map(|(n, w)| format!("{n}: {}", w.as_str().unwrap_or("")))
        .collect();
    put(
        "scenes.json",
        &json!({"awake": awake, "frames_1s": grew, "frames": frames_b}),
    );
    let mut hosts = serde_json::Map::new();
    for (role, pid, name) in host_names(ctx) {
        let services = ctx.say(&name, &["services"]).unwrap_or_default();
        let list = ctx.say(&name, &["list"]).unwrap_or_default();
        hosts.insert(
            name,
            json!({"pid": pid, "role": role, "services": services, "list": list}),
        );
    }
    put("hosts.json", &Value::Object(hosts));
    // The session bus for 2 s: who talks, and what (`dbus-monitor --profile`:
    // type, time, serial, sender, destination, path, interface, member).
    if let Some(bus) = ctx.env.bus.clone() {
        let ran = ctx.run(
            "timeout",
            &[
                "-s",
                "INT",
                "2",
                "dbus-monitor",
                "--address",
                &bus,
                "--profile",
            ],
            S(6),
        );
        let mut counts: std::collections::BTreeMap<String, u64> = Default::default();
        for line in ran.stdout.lines() {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() >= 8 && f[0] != "#type" {
                *counts
                    .entry(format!("{} {} {}.{}", f[0], f[3], f[6], f[7]))
                    .or_default() += 1;
            }
        }
        put("bus-2s.json", &json!(counts));
    }
    if let Ok(m) = ctx.metator(&["state"]) {
        put("metator-state.json", &m);
    }
    let table: Vec<Value> = rates
        .iter()
        .take(60)
        .map(crate::monitor::thread_rate_json)
        .collect();
    put("threads.json", &json!(table));
    ctx.did(format!("idle dump in {}", dir.display()));
    summary.join("; ")
}

/// A floating window made wider than its output by a Super+right drag
/// (and a little shorter, as in the walk that found it), then left alone:
/// limen must settle within 10 s and nothing may stay moving.
fn resize_wide(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    if ctx.metator_state()?["mode"] != "stacking" {
        ctx.metator(&["action", "toggle-mode"])?;
        ctx.settle(S(10))?;
    }
    while !ctx.clients.is_empty() {
        ctx.end_client(0, libc::SIGTERM);
    }
    let app = open_stub(ctx, rng, true)?;
    ctx.settle(S(10))?;
    let st = ctx.state()?;
    let Some(w) = window(&st, &app) else {
        return violation(format!("{app} has no window"));
    };
    let c = rect(&w["rect"]);
    let out = arr(&st["outputs"])
        .iter()
        .map(|o| rect(&o["rect"]))
        .find(|o| c[0] >= o[0] && c[0] < o[0] + o[2])
        .unwrap_or([0, 0, 1280, 720]);
    let (x, y) = (
        f64::from(c[0] + c[2] * 3 / 4),
        f64::from(c[1] + c[3] * 3 / 4),
    );
    // Wider than the output whatever the window's size, and shorter.
    let dx = f64::from(out[2] - c[2]) + rng.range(40, 160) as f64;
    let dy = -(rng.range(20, 120) as f64);
    ctx.did(format!(
        "Super+right drag {app} ({}x{}) by {dx},{dy} on an output {}x{}",
        c[2], c[3], out[2], out[3]
    ));
    drag(ctx, x, y, dx, dy, true, BTN_RIGHT, rng.range(4, 10))?;
    let start = Instant::now();
    let settled = ctx.settle(S(10))?;
    ctx.latency(
        "resize-wide-settled",
        start.elapsed().as_secs_f64() * 1000.0,
    );
    let st = ctx.state()?;
    let size = window(&st, &app).map(|w| w["content"].clone());
    let configures = ctx
        .client_of(&app)
        .and_then(|i| fs::read_to_string(&ctx.clients[i].log).ok())
        .map_or(0, |t| {
            t.lines().filter(|l| l.starts_with("configure ")).count()
        });
    ctx.did(format!("now {size:?}, {configures} configures in all"));
    if !settled || st["motion"]["moving"] == true {
        let _ = fs::write(
            ctx.out
                .join("violations")
                .join(format!("step-{}-resize-limen.json", ctx.step)),
            serde_json::to_string_pretty(&st).unwrap_or_default(),
        );
        return violation(format!(
            "not settled 10 s after a resize past the output's width: {app} at {size:?}, {configures} configures, motion {}",
            st["motion"]
        ));
    }
    Ok(())
}

/// The OSD (`victi-shell msg osd caps on|off`): its fade in and out, and
/// how many frames limen presented on its output while it animated: the
/// pacing of a scene that animates. Latencies `osd-in-fps` and
/// `osd-out-fps` (frames per second, not ms), `osd-shown` and `osd-gone`
/// (ms), `osd-host-cpu` (ms of CPU of the OSD's scene host over the whole
/// show).
fn osd_pace(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    ctx.settle(S(20))?;
    let on = if rng.chance(0.5) { "on" } else { "off" };
    let st0 = ctx.state()?;
    let host = crate::monitor::discover(&ctx.runtime, &ctx.started(), &[])
        .into_iter()
        .find(|p| p.role.contains("osd"))
        .or_else(|| {
            // Scenes share hosts: the OSD is in the shell's main host.
            crate::monitor::discover(&ctx.runtime, &ctx.started(), &[])
                .into_iter()
                .find(|p| p.role == "scaena:victi-host")
        });
    let cpu0 = host
        .as_ref()
        .and_then(|p| crate::monitor::usage(p.pid, false, &ctx.runtime));
    let frames_of = |st: &Value, output: &str| -> u64 {
        arr(&st["outputs"])
            .iter()
            .find(|o| o["name"] == output)
            .and_then(|o| o["frames"].as_u64())
            .unwrap_or(0)
    };
    let start = Instant::now();
    ctx.shell_msg(&["osd", "caps", on])?;
    // (ms since the order, frames on the OSD's output, mapped)
    let mut samples: Vec<(f64, u64, bool)> = Vec::new();
    let mut output: Option<String> = None;
    let mut shown_ms = None;
    let mut gone_ms = None;
    while start.elapsed() < S(8) {
        let st = ctx.state()?;
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        let osd = layer_named(&st, "victi-osd").filter(|l| l["mapped"] == true);
        if output.is_none()
            && let Some(l) = osd
        {
            output = l["output"].as_str().map(String::from);
            shown_ms = Some(ms);
        }
        let Some(out) = output.clone() else {
            if start.elapsed() > S(5) {
                break;
            }
            sleep(10);
            continue;
        };
        samples.push((ms, frames_of(&st, &out), osd.is_some()));
        if osd.is_none() {
            gone_ms = Some(ms);
            break;
        }
        sleep(10);
    }
    let Some(out) = output else {
        return violation(format!("the OSD never showed after `osd caps {on}` (5 s)"));
    };
    let Some(gone) = gone_ms else {
        return violation("the OSD was still shown 8 s after `osd caps`");
    };
    let shown = shown_ms.unwrap_or(0.0);
    ctx.latency("osd-shown", shown);
    ctx.latency("osd-gone", gone);
    // Phases: frames come while it fades in, none while it holds (1.6 s),
    // frames again while it fades out. A phase ends at the first 120 ms
    // without a new frame.
    let f0 = frames_of(&st0, &out);
    let mut phases: Vec<(f64, f64, u64)> = Vec::new(); // (from, to, frames)
    let mut last = (shown, samples.first().map_or(f0, |s| s.1));
    let mut cur: Option<(f64, f64, u64)> = None;
    let mut prev_ms = shown;
    for &(ms, f, _) in &samples {
        if f > last.1 {
            // A phase starts at the look before its first new frame.
            let c = cur.get_or_insert((prev_ms, ms, 0));
            c.1 = ms;
            c.2 += f - last.1;
            last = (ms, f);
        } else if ms - last.0 > 120.0
            && let Some(c) = cur.take()
        {
            phases.push(c);
        }
        prev_ms = ms;
    }
    if let Some(c) = cur.take() {
        phases.push(c);
    }
    let fps = |p: &(f64, f64, u64)| -> f64 {
        let dt = (p.1 - p.0).max(16.0) / 1000.0;
        p.2 as f64 / dt
    };
    let host_ms = match (&host, cpu0) {
        (Some(p), Some(u0)) => crate::monitor::usage(p.pid, false, &ctx.runtime).map(|u1| {
            u1.cpu_ticks.saturating_sub(u0.cpu_ticks) as f64 / monitor::ticks_per_second() * 1000.0
        }),
        _ => None,
    };
    if let Some(ms) = host_ms {
        ctx.latency("osd-host-cpu", ms);
    }
    if let Some(p) = phases.first() {
        ctx.latency("osd-in-fps", fps(p));
        ctx.latency("osd-in-frames", p.2 as f64);
    }
    if phases.len() >= 2 {
        let p = phases.last().unwrap();
        ctx.latency("osd-out-fps", fps(p));
        ctx.latency("osd-out-frames", p.2 as f64);
    }
    ctx.note(
        "osd",
        json!({"output": out, "shown_ms": shown, "gone_ms": gone,
               "phases": phases.iter().map(|p| json!({"from": p.0, "to": p.1, "frames": p.2, "fps": fps(p)})).collect::<Vec<_>>(),
               "host": host.as_ref().map(|p| p.role.clone()), "host_cpu_ms": host_ms}),
    );
    ctx.did(format!(
        "osd caps {on} on {out}: shown {shown:.0} ms, gone {gone:.0} ms, phases {:?}",
        phases
            .iter()
            .map(|p| format!("{} frames in {:.0} ms", p.2, p.1 - p.0))
            .collect::<Vec<_>>()
    ));
    if phases.is_empty() {
        return violation(format!("the OSD showed and went on {out} without a frame"));
    }
    Ok(())
}

// ---------------------------------------------------------------- the dock

/// The programs of the soak's own that have desktop entries (written into
/// the session's `XDG_DATA_HOME` at start), so the dock can keep, carry and
/// start them: `soakdock-a` .. `soakdock-d`. The first two are kept
/// (`[dock] pinned` of the first shell.toml).
pub const DOCK_APPS: &[&str] = &["soakdock-a", "soakdock-b", "soakdock-c", "soakdock-d"];

fn dock_scene(output: &str) -> String {
    format!("victi-dock-{output}")
}

/// The docks limen shows: (output, namespace, surface rect).
fn docks(st: &Value) -> Vec<(String, String, [i32; 4])> {
    arr(&st["layers"])
        .iter()
        .filter(|l| l["mapped"] == true)
        .filter_map(|l| {
            let ns = l["namespace"].as_str()?;
            let out = ns.strip_prefix("victi-dock-")?;
            Some((out.to_string(), ns.to_string(), rect(&l["rect"])))
        })
        .collect()
}

fn walk_nodes(nodes: &[Value], f: &mut dyn FnMut(&Value)) {
    for n in nodes {
        f(n);
        walk_nodes(arr(&n["children"]), f);
    }
}

/// The dock's items as it says them: (label, box in its surface), left to right.
fn dock_items(ctx: &Ctx, scene: &str) -> Vec<(String, [f64; 4])> {
    let mut out = Vec::new();
    for p in ctx.describe(scene) {
        if p["name"] == "menu" || p["name"].as_str().is_some_and(|n| n.contains("options")) {
            continue;
        }
        walk_nodes(arr(&p["nodes"]), &mut |n| {
            if n["role"] == "button"
                && n["name"].as_str().is_some_and(|s| s.starts_with("ihit"))
                && let Some(b) = boxf(&n["box"])
            {
                out.push((n["label"].as_str().unwrap_or("").to_string(), b));
            }
        });
    }
    out.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
    out
}

fn boxf(v: &Value) -> Option<[f64; 4]> {
    let b = v.as_array()?;
    Some([
        b[0].as_f64()?,
        b[1].as_f64()?,
        b[2].as_f64()?,
        b[3].as_f64()?,
    ])
}

/// A zone of any part of a scene by its label (first found), with the part's name.
fn zone_labelled(ctx: &Ctx, scene: &str, label: &str) -> Option<([f64; 4], String)> {
    for p in ctx.describe(scene) {
        let mut found = None;
        walk_nodes(arr(&p["nodes"]), &mut |n| {
            if found.is_none() && n["label"] == label && n["role"] != "text" {
                found = boxf(&n["box"]);
            }
        });
        if let Some(b) = found {
            return Some((b, p["name"].as_str().unwrap_or("").to_string()));
        }
    }
    None
}

/// The rows of the dock's menu and of its Options submenu: (label, box, part).
fn dock_menu_rows(ctx: &Ctx, scene: &str) -> Vec<(String, [f64; 4], String)> {
    let mut rows = Vec::new();
    for p in ctx.describe(scene) {
        let name = p["name"].as_str().unwrap_or("").to_string();
        if name != "menu" && !name.contains("options") {
            continue;
        }
        walk_nodes(arr(&p["nodes"]), &mut |n| {
            let role = n["role"].as_str().unwrap_or("");
            if matches!(role, "item" | "menu item" | "menuitem" | "check menu item")
                && let Some(b) = boxf(&n["box"])
            {
                rows.push((
                    n["label"].as_str().unwrap_or("").to_string(),
                    b,
                    name.clone(),
                ));
            }
        });
    }
    rows
}

fn centre_of(b: [f64; 4], origin: (f64, f64)) -> (f64, f64) {
    (origin.0 + b[0] + b[2] / 2.0, origin.1 + b[1] + b[3] / 2.0)
}

/// Where the dock's menu popup (or its submenu) is on the screen: the
/// dock's surface plus where the scene puts it.
fn dock_menu_origin(ctx: &Ctx, scene: &str, dock: [i32; 4], part: &str) -> (f64, f64) {
    let g = |v: &str| ctx.get(scene, v).parse::<f64>().unwrap_or(0.0);
    let (mut x, mut y) = (
        f64::from(dock[0]) + g("menu_px"),
        f64::from(dock[1]) + g("menu_py"),
    );
    if part != "menu" {
        x += g("sub_ax");
        y += g("sub_ay");
    }
    (x, y)
}

/// The dock up: its strip takes the pointer (the zone labelled "Dock").
fn dock_up(ctx: &Ctx, scene: &str) -> bool {
    zone_labelled(ctx, scene, "Dock").is_some()
}

/// Brings the dock up by holding the pointer at the bottom edge under it.
fn dock_summon(ctx: &mut Ctx, scene: &str, dock: [i32; 4]) -> R<()> {
    if let Some((b, _)) = zone_labelled(ctx, scene, "Dock") {
        // Up: the pointer onto its strip's lower edge holds it there.
        ctx.pointer(
            f64::from(dock[0]) + b[0] + b[2] / 2.0,
            f64::from(dock[1]) + b[1] + b[3] - 3.0,
        )?;
        sleep(150);
        return Ok(());
    }
    // Under a full-screen window the edge is the window's: the dock does
    // not come (by design).
    if ctx.get(scene, "dock.fullscreen") == "true" {
        return skip(format!(
            "{scene} is down under a full-screen window, whose edge it is"
        ));
    }
    let Some((edge, _)) = zone_labelled(ctx, scene, "Show the dock") else {
        return violation(format!("{scene} is down and has no edge to bring it up"));
    };
    let x = f64::from(dock[0]) + edge[0] + edge[2] / 2.0;
    let y = f64::from(dock[1] + dock[3]) - 1.0;
    let start = Instant::now();
    ctx.pointer(x - 20.0, y)?;
    sleep(30);
    ctx.pointer(x, y)?;
    loop {
        if dock_up(ctx, scene) {
            ctx.latency("dock-summon", start.elapsed().as_secs_f64() * 1000.0);
            ctx.did(format!("{scene} summoned at the edge"));
            return Ok(());
        }
        if start.elapsed() > S(4) {
            return violation(format!(
                "{scene}: the pointer held at the bottom edge ({x:.0},{y:.0}) did not bring the dock up in 4 s (summoned {:?}, covered {:?}, overlay {:?}, fullscreen {:?}, hide {:?})",
                ctx.get(scene, "summoned"),
                ctx.get(scene, "dock.covered"),
                ctx.get(scene, "dock.overlay"),
                ctx.get(scene, "dock.fullscreen"),
                ctx.get(scene, "dock.hide")
            ));
        }
        sleep(100);
    }
}

/// Where the pointer was put on a dock item: x, y, its label, its box.
type Aimed = (f64, f64, String, [f64; 4]);

/// Puts the pointer on an item of the dock (by its name, the label's
/// first part), brought up first: the item under the pointer is the one
/// magnified most and stays under it, so its place is read again once the
/// pointer is there, until the pointer is well inside the item's box as
/// the dock draws it then. Its neighbours move while the magnification
/// follows the pointer: a press made when the item's centre had stopped
/// moving by 2 px between two readings, but before the pointer was inside
/// its box, went to the next item (a soak run, step 477: the
/// zones under the pointer went it10, it9 and it10, it10 and it11, then
/// the press was on it9, another program's). Returns where, its label and
/// its box.
fn dock_aim(ctx: &mut Ctx, scene: &str, dock: [i32; 4], name: &str) -> R<Option<Aimed>> {
    dock_summon(ctx, scene, dock)?;
    let origin = (f64::from(dock[0]), f64::from(dock[1]));
    let find = |ctx: &Ctx| {
        dock_items(ctx, scene).into_iter().find(|(l, _)| {
            l.split(',')
                .next()
                .unwrap_or("")
                .trim()
                .eq_ignore_ascii_case(name)
        })
    };
    // Well inside: 4 px from each edge of the box.
    let inside = |b: [f64; 4], (x, y): (f64, f64)| {
        let (l, t) = (origin.0 + b[0], origin.1 + b[1]);
        x >= l + 4.0 && x <= l + b[2] - 4.0 && y >= t + 4.0 && y <= t + b[3] - 4.0
    };
    let mut at: Option<(f64, f64)> = None;
    for _ in 0..12 {
        let Some((label, b)) = find(ctx) else {
            return Ok(None);
        };
        if let Some(p) = at
            && inside(b, p)
        {
            return Ok(Some((p.0, p.1, label, b)));
        }
        let c = centre_of(b, origin);
        ctx.pointer(c.0, c.1)?;
        sleep(250);
        at = Some(c);
    }
    Ok(find(ctx).map(|(l, b)| {
        let (x, y) = centre_of(b, origin);
        (x, y, l, b)
    }))
}

/// Every process of the session and of the soak's clients, alive now:
/// (pid, what), for the check that a Quit ended only its own program.
fn living(ctx: &Ctx) -> Vec<(i32, String)> {
    let mut v: Vec<(i32, String)> = ctx
        .clients
        .iter()
        .map(|c| {
            (
                c.pid(),
                format!("client {} {}", c.kind, c.app_id.clone().unwrap_or_default()),
            )
        })
        .collect();
    for p in crate::monitor::discover(&ctx.runtime, &ctx.started(), &[]) {
        if !v.iter().any(|(q, _)| *q == p.pid) {
            v.push((p.pid, p.role));
        }
    }
    v
}

/// Opens one of the soak's dock programs as a client of the soak.
fn open_dock_app(ctx: &mut Ctx, rng: &mut Rng, app: &str) -> R<()> {
    let stub = ctx.bin.stub_client.clone();
    let mut c = ctx.env.command(&stub);
    c.args(["--window", &format!("{app}={}", rng.color())]);
    ctx.spawn("stub", c, Some(app.to_string()), None, false)?;
    ctx.did(format!("open {app}"));
    let a = app.to_string();
    ctx.wait(&format!("{app} shown"), S(30), move |st| {
        window(st, &a).is_some_and(|w| w["mapped"] == true)
    })
    .map(|_| ())
}

/// The dock: summoned at the edge and let go, items clicked, menus (rows,
/// the Options submenu, Quit), a hover sweep (magnification), a kept
/// program carried along it, overlays hiding it, outputs coming and going
/// with programs running.
fn dock(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    ctx.settle(S(10))?;
    let st = ctx.state()?;
    let all = docks(&st);
    if all.is_empty() {
        let outs = output_names(&st);
        return violation(format!("no dock on any output ({outs:?})"));
    }
    let (output, scene, rect0) = rng.pick(&all).clone();
    let what = rng.below(12);
    ctx.did(format!("dock on {output}"));
    match what {
        0 => {
            // Up at the edge, down again once the pointer has left (if a
            // window covers it).
            dock_summon(ctx, &scene, rect0)?;
            let o = arr(&st["outputs"])
                .iter()
                .find(|o| o["name"] == output.as_str())
                .map(|o| rect(&o["rect"]))
                .unwrap_or([0, 0, 1280, 720]);
            ctx.pointer(f64::from(o[0] + o[2] / 2), f64::from(o[1] + o[3] / 3))?;
            let t = Instant::now();
            let covered = ctx.get(&scene, "dock.covered") == "true"
                || ctx.get(&scene, "dock.hide") == "always";
            loop {
                let summoned = ctx.get(&scene, "summoned");
                if summoned == "false" && (!covered || !dock_up(ctx, &scene)) {
                    ctx.latency("dock-hide", t.elapsed().as_secs_f64() * 1000.0);
                    break;
                }
                if t.elapsed() > S(5) {
                    return violation(format!(
                        "{scene}: still up 5 s after the pointer left it (summoned {summoned:?}, covered {covered}, menu_open {:?}, kb {:?}, over {:?})",
                        ctx.get(&scene, "menu_open"),
                        ctx.get(&scene, "kb"),
                        ctx.get(&scene, "over")
                    ));
                }
                sleep(100);
            }
            ctx.did(format!("summoned and let go (covered {covered})"));
        }
        1 | 2 => {
            // A press on a running program's item: its window gets the focus.
            dock_summon(ctx, &scene, rect0)?;
            let items = dock_items(ctx, &scene);
            let running: Vec<(String, [f64; 4])> = items
                .iter()
                .filter(|(l, _)| l.contains("running"))
                .cloned()
                .collect();
            if running.is_empty() {
                // The launcher's button then.
                let Some((x, y, _, _)) = dock_aim(ctx, &scene, rect0, "Applications")? else {
                    return skip("no running program and no launcher button in the dock");
                };
                ctx.click(x, y, BTN_LEFT)?;
                ctx.did("the launcher's button");
                let o = output.clone();
                let (_, ms) = ctx.wait("the launcher from the dock's button", S(10), move |s| {
                    layer_named(s, "victi-launcher").is_some_and(|l| l["output"] == o.as_str())
                })?;
                ctx.latency("dock-launcher", ms);
                ctx.key(ESC)?;
                ctx.wait("the launcher gone", S(5), |s| {
                    layer_named(s, "victi-launcher").is_none()
                })?;
                return Ok(());
            }
            let (label, _) = rng.pick(&running).clone();
            let name = label.split(',').next().unwrap_or("").trim().to_string();
            let Some((_, _, label, _)) = dock_aim(ctx, &scene, rect0, &name)? else {
                return skip(format!("{name} left the dock meanwhile"));
            };
            let t = Instant::now();
            ctx.button(BTN_LEFT, true)?;
            sleep(30);
            ctx.button(BTN_LEFT, false)?;
            ctx.did(format!("pressed {label:?}"));
            // The focus on a window of that program (its app id is the item's name for the soak's stubs).
            loop {
                let met = ctx.metator_state()?;
                if met["focus"]["app_id"]
                    .as_str()
                    .is_some_and(|a| a.eq_ignore_ascii_case(&name))
                {
                    ctx.latency("dock-press-focus", t.elapsed().as_secs_f64() * 1000.0);
                    break;
                }
                if t.elapsed() > S(8) {
                    return violation(format!(
                        "a press on {label:?} in {scene} did not focus its window in 8 s (focus {})",
                        met["focus"]["app_id"]
                    ));
                }
                sleep(50);
            }
        }
        3..=5 => dock_menu(ctx, rng, &output, &scene, rect0, what == 5)?,
        6 => {
            // A hover sweep along the strip: magnified, then back at rest.
            dock_summon(ctx, &scene, rect0)?;
            let items = dock_items(ctx, &scene);
            if items.len() < 2 {
                return skip("fewer than two items to sweep over");
            }
            let y = f64::from(rect0[1]) + items[0].1[1] + items[0].1[3] / 2.0;
            let x0 = f64::from(rect0[0]) + items[0].1[0];
            let last = items.last().unwrap().1;
            let x1 = f64::from(rect0[0]) + last[0] + last[2];
            let steps = rng.range(8, 30);
            for i in 0..=steps {
                let f = i as f64 / steps as f64;
                let f = if rng.chance(0.2) { 1.0 - f } else { f };
                ctx.pointer(x0 + (x1 - x0) * f, y)?;
                sleep(rng.range(8, 60) as u64);
            }
            let over = ctx.get(&scene, "over");
            ctx.pointer(
                f64::from(rect0[0] + rect0[2] / 2),
                f64::from(rect0[1]) - 250.0,
            )?;
            sleep(700);
            let after = ctx.get(&scene, "over");
            let widths: Vec<f64> = dock_items(ctx, &scene).iter().map(|(_, b)| b[2]).collect();
            let (lo, hi) = widths
                .iter()
                .fold((f64::MAX, 0.0f64), |(l, h), w| (l.min(*w), h.max(*w)));
            ctx.did(if widths.is_empty() {
                format!("swept {steps} steps: over {over}, after {after}, the dock down again")
            } else {
                format!("swept {steps} steps: over {over}, after {after}, widths {lo:.0}..{hi:.0}")
            });
            if after == "true" {
                return violation(format!(
                    "{scene}: `over` still true 700 ms after the pointer left the dock"
                ));
            }
            if !widths.is_empty() && hi > lo * 1.08 + 1.0 && dock_up(ctx, &scene) {
                return violation(format!(
                    "{scene}: icons still magnified 700 ms after the pointer left ({lo:.0} to {hi:.0} px)"
                ));
            }
        }
        7 => {
            // A kept program carried past its neighbour: [dock] pinned follows.
            dock_summon(ctx, &scene, rect0)?;
            // Its places at rest: the pointer on the strip's lower edge, off the icons.
            let items = dock_items(ctx, &scene);
            let kept: Vec<(String, [f64; 4])> = items
                .iter()
                .filter(|(l, _)| l.contains("pinned"))
                .cloned()
                .collect();
            if kept.len() < 2 {
                return skip("fewer than two kept programs to reorder");
            }
            let i = rng.below(kept.len() as u64) as usize;
            // The slot's width at rest (the pointer away from the strip).
            let slot = kept[1].1[0] - kept[0].1[0];
            let dir = if i == 0 {
                1.0
            } else if i == kept.len() - 1 {
                -1.0
            } else if rng.chance(0.5) {
                1.0
            } else {
                -1.0
            };
            let name = kept[i].0.split(',').next().unwrap_or("").trim().to_string();
            let before = fs::read_to_string(ctx.config_dir.join("shell.toml")).unwrap_or_default();
            let Some((x0, y0, label, _)) = dock_aim(ctx, &scene, rect0, &name)? else {
                return skip(format!("{name} left the dock meanwhile"));
            };
            let (x1, y1) = (x0 + dir * slot * 1.3, y0 - 8.0);
            ctx.button(BTN_LEFT, true)?;
            sleep(100);
            let steps = 14;
            for s in 1..=steps {
                ctx.pointer(
                    x0 + (x1 - x0) * s as f64 / steps as f64,
                    y0 + (y1 - y0) * s as f64 / steps as f64,
                )?;
                sleep(30);
            }
            sleep(250);
            let lifted = ctx.get(&scene, "lifted");
            ctx.button(BTN_LEFT, false)?;
            ctx.did(format!(
                "carried {label:?} by {:.0} px (lifted {lifted})",
                dir * slot * 1.3
            ));
            let t = Instant::now();
            loop {
                let now = fs::read_to_string(ctx.config_dir.join("shell.toml")).unwrap_or_default();
                if now != before {
                    ctx.latency("dock-reorder-saved", t.elapsed().as_secs_f64() * 1000.0);
                    break;
                }
                if t.elapsed() > S(5) {
                    return violation(format!(
                        "{label:?} carried past its neighbour in {scene} (lifted {lifted}): shell.toml unchanged after 5 s"
                    ));
                }
                sleep(100);
            }
            let t = Instant::now();
            while ctx.get(&scene, "landing") == "true" {
                if t.elapsed() > S(5) {
                    return violation(format!(
                        "{scene}: the carried item still landing 5 s after it was let go"
                    ));
                }
                sleep(100);
            }
        }
        8 => {
            // An overlay of metator's: the dock goes while it is open.
            dock_summon(ctx, &scene, rect0)?;
            ctx.metator(&["action", "toggle-overview"])?;
            ctx.did("overview opened over it");
            let t = Instant::now();
            let mut gone = false;
            while t.elapsed() < S(4) {
                if ctx.get(&scene, "dock.overlay") == "true" && !dock_up(ctx, &scene) {
                    gone = true;
                    ctx.latency("dock-overlay-hide", t.elapsed().as_secs_f64() * 1000.0);
                    break;
                }
                sleep(100);
            }
            let overlay = ctx.get(&scene, "dock.overlay");
            // Escape once the overview is on screen: metator used to
            // let an Escape typed before its overlay held the
            // keyboard go to the focused window, leaving the overview open
            // (found in a soak run; it now takes that Escape itself, but
            // this step measures the dock, not that).
            let _ = ctx.wait("the overview shown", S(5), |s| visible_shells(s) > 0);
            ctx.key(ESC)?;
            let _ = ctx.wait("the overview gone", S(10), |s| visible_shells(s) == 0);
            if !gone {
                // The overview opens on the focused output, maybe not this one.
                let met = ctx.metator_state()?;
                let focused_out = arr(&met["outputs"])
                    .iter()
                    .find(|o| o["focused"] == true)
                    .and_then(|o| o["name"].as_str())
                    .unwrap_or("")
                    .to_string();
                if focused_out == output {
                    return violation(format!(
                        "{scene}: still up 4 s after the overview opened on its output (dock.overlay {overlay:?})"
                    ));
                }
                ctx.did(format!("the overview was on {focused_out}, not here"));
            }
            let t = Instant::now();
            while ctx.get(&scene, "dock.overlay") == "true" {
                if t.elapsed() > S(5) {
                    return violation(format!(
                        "{scene}: dock.overlay still true 5 s after the overview closed"
                    ));
                }
                sleep(100);
            }
        }
        9 => {
            // A program of the soak's with a desktop entry, started or ended.
            let app = *rng.pick(DOCK_APPS);
            if let Some(i) = ctx.client_of(app) {
                ctx.end_client(i, libc::SIGTERM);
                ctx.did(format!("{app} ended"));
            } else {
                open_dock_app(ctx, rng, app)?;
                dock_running_check(ctx, app, S(10))?;
            }
        }
        _ => dock_outputs(ctx, rng)?,
    }
    // Whatever was opened is closed.
    if ctx.get(&scene, "menu_open") == "true" {
        ctx.key(ESC)?;
        sleep(200);
        if ctx.get(&scene, "menu_open") == "true" {
            ctx.key(ESC)?;
        }
    }
    ctx.settle(S(10))?;
    Ok(())
}

/// Whether the supervisor's feed to a dock (`dock.wm`: the programs on its
/// output) lists `app` with a window; None when the dock does not answer.
fn dock_feed_has(ctx: &Ctx, scene: &str, app: &str) -> Option<bool> {
    let text = ctx.get(scene, "dock.wm");
    let v: Value = serde_json::from_str(&text).ok()?;
    Some(arr(&v["programs"]).iter().any(|p| {
        p["app_id"]
            .as_str()
            .is_some_and(|a| a.eq_ignore_ascii_case(app))
            && p["n"].as_u64().unwrap_or(1) > 0
    }))
}

/// Whether a dock (brought up first) labels `app` as running.
fn dock_label_running(ctx: &mut Ctx, output: &str, app: &str) -> R<Option<bool>> {
    let scene = dock_scene(output);
    let st = ctx.state()?;
    let Some((_, _, r)) = docks(&st).into_iter().find(|d| d.0 == output) else {
        return Ok(None);
    };
    if dock_summon(ctx, &scene, r).is_err() {
        return Ok(None);
    }
    let items = dock_items(ctx, &scene);
    if items.is_empty() {
        return Ok(None);
    }
    Ok(Some(items.iter().any(|(l, _)| {
        l.split(',')
            .next()
            .is_some_and(|n| n.trim().eq_ignore_ascii_case(app))
            && l.contains("running")
    })))
}

/// The outputs `app` has windows on (not minimized), by metator.
fn app_outputs(met: &Value, app: &str) -> std::collections::BTreeSet<String> {
    arr(&met["windows"])
        .iter()
        .filter(|w| {
            w["app_id"]
                .as_str()
                .is_some_and(|a| a.eq_ignore_ascii_case(app))
                && w["minimized"] != true
        })
        .filter_map(|w| w["output"].as_str().map(String::from))
        .collect()
}

/// Every dock shows `app` as running on the output its windows are on,
/// within `limit`: the supervisor's feed to each, and the label of one
/// brought up; how long it took is the latency `dock-running`.
fn dock_running_check(ctx: &mut Ctx, app: &str, limit: Duration) -> R<f64> {
    let t = Instant::now();
    loop {
        let met = ctx.metator_state()?;
        let outs = app_outputs(&met, app);
        let mut missing = Vec::new();
        for o in &outs {
            if dock_feed_has(ctx, &dock_scene(o), app) != Some(true) {
                missing.push(format!("{o} (feed)"));
            }
        }
        if missing.is_empty()
            && let Some(o) = outs.iter().next()
            && dock_label_running(ctx, o, app)? != Some(true)
        {
            missing.push(format!("{o} (label)"));
        }
        if missing.is_empty() {
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            ctx.latency("dock-running", ms);
            return Ok(ms);
        }
        if t.elapsed() > limit {
            return violation(format!(
                "{app} runs on {outs:?} but the dock of {missing:?} does not show it running after {} s",
                limit.as_secs()
            ));
        }
        sleep(200);
    }
}

/// The menu of an item: rows, the Options submenu (a popup in a popup on a
/// layer surface), a window row, Quit of one of the soak's dock programs.
fn dock_menu(
    ctx: &mut Ctx,
    rng: &mut Rng,
    output: &str,
    scene: &str,
    rect0: [i32; 4],
    quit: bool,
) -> R<()> {
    // Quit only ever on a soak dock program on this output (started for it if none).
    let target: Option<String> = if quit {
        let met = ctx.metator_state()?;
        let here: Vec<String> = DOCK_APPS
            .iter()
            .filter(|a| {
                arr(&met["windows"])
                    .iter()
                    .any(|w| w["app_id"] == **a && w["output"] == output)
            })
            .map(|a| a.to_string())
            .collect();
        match here.first() {
            Some(a) => Some(a.clone()),
            None => {
                let app = *rng.pick(DOCK_APPS);
                if ctx.client_of(app).is_some() {
                    return skip(format!("{app} runs on another output"));
                }
                ctx.metator(&["action", "focus-output", output])?;
                open_dock_app(ctx, rng, app)?;
                Some(app.to_string())
            }
        }
    } else {
        None
    };
    // The item: the target's (it may take a moment to show after its
    // window came), or any program's.
    let t = Instant::now();
    let name = loop {
        dock_summon(ctx, scene, rect0)?;
        let items = dock_items(ctx, scene);
        let pick: Vec<String> = items
            .iter()
            .filter(|(l, _)| l != "Applications" && !l.is_empty())
            .map(|(l, _)| l.split(',').next().unwrap_or("").trim().to_string())
            .filter(|n| target.as_ref().is_none_or(|t| n.eq_ignore_ascii_case(t)))
            .collect();
        if !pick.is_empty() {
            break rng.pick(&pick).clone();
        }
        if target.is_none() {
            return skip("no program in the dock");
        }
        if t.elapsed() > S(10) {
            return violation(format!(
                "{} runs on {output} but its dock has no item for it after 10 s ({:?})",
                target.unwrap_or_default(),
                items.iter().map(|i| &i.0).collect::<Vec<_>>()
            ));
        }
        sleep(300);
    };
    let Some((_, _, label, _)) = dock_aim(ctx, scene, rect0, &name)? else {
        return skip(format!("{name} left the dock meanwhile"));
    };
    let t = Instant::now();
    ctx.button(BTN_RIGHT, true)?;
    sleep(30);
    ctx.button(BTN_RIGHT, false)?;
    ctx.did(format!("right press on {label:?}"));
    loop {
        if ctx.get(scene, "menu_open") == "true"
            && dock_menu_rows(ctx, scene)
                .iter()
                .any(|(l, _, _)| l == "Options")
        {
            ctx.latency("dock-menu-open", t.elapsed().as_secs_f64() * 1000.0);
            break;
        }
        if t.elapsed() > S(5) {
            return violation(format!(
                "a right press on {label:?} in {scene} opened no menu in 5 s (menu_open {:?})",
                ctx.get(scene, "menu_open")
            ));
        }
        sleep(100);
    }
    sleep(400);
    let rows = dock_menu_rows(ctx, scene);
    let names: Vec<String> = rows.iter().map(|r| r.0.clone()).collect();
    ctx.did(format!("rows {names:?}"));
    let row = |name: &str| rows.iter().find(|r| r.0 == name).cloned();
    if let Some(t) = target {
        let Some((_, rb, part)) = row("Quit") else {
            return violation(format!("the menu of running {t} has no Quit ({names:?})"));
        };
        return dock_quit(ctx, scene, rect0, &t, rb, &part);
    }
    match rng.below(4) {
        0 => {
            ctx.key(ESC)?;
            ctx.did("Escape");
        }
        1 => {
            // The Options submenu: a popup inside the menu's popup.
            let Some((_, rb, part)) = row("Options") else {
                return Ok(());
            };
            let (x, y) = centre_of(rb, dock_menu_origin(ctx, scene, rect0, &part));
            ctx.pointer(x, y)?;
            let t = Instant::now();
            loop {
                if ctx.get(scene, "sub_shown") == "true" {
                    ctx.latency("dock-submenu", t.elapsed().as_secs_f64() * 1000.0);
                    break;
                }
                if t.elapsed() > S(3) {
                    return violation(format!(
                        "{scene}: the Options submenu did not open with the pointer on its row"
                    ));
                }
                sleep(50);
            }
            ctx.did("Options submenu");
            ctx.key(ESC)?;
            sleep(200);
            ctx.key(ESC)?;
        }
        2 => {
            // A window row (rows before the first separator that are windows).
            let opts = rows.iter().position(|r| r.0 == "Options").unwrap_or(0);
            let wins: Vec<&(String, [f64; 4], String)> = rows[..opts]
                .iter()
                .filter(|r| r.2 == "menu" && r.0 != "Open" && !r.0.is_empty())
                .collect();
            if let Some((name, rb, part)) = wins.first().map(|r| (*r).clone()) {
                let (x, y) = centre_of(rb, dock_menu_origin(ctx, scene, rect0, &part));
                ctx.click(x, y, BTN_LEFT)?;
                ctx.did(format!("window row {name:?}"));
            } else {
                ctx.key(ESC)?;
            }
        }
        _ => {
            for want in ["Show All Windows", "Minimize All Windows"] {
                if let Some((_, rb, part)) = row(want) {
                    let (x, y) = centre_of(rb, dock_menu_origin(ctx, scene, rect0, &part));
                    ctx.click(x, y, BTN_LEFT)?;
                    ctx.did(want);
                    sleep(800);
                    if want == "Show All Windows" {
                        let _ = ctx.wait("the overview of its windows", S(5), |s| {
                            visible_shells(s) > 0
                        });
                        ctx.key(ESC)?;
                        let _ = ctx.wait("the overview gone", S(10), |s| visible_shells(s) == 0);
                    }
                    break;
                }
            }
            if ctx.get(scene, "menu_open") == "true" {
                ctx.key(ESC)?;
            }
        }
    }
    let t = Instant::now();
    while ctx.get(scene, "menu_open") == "true" {
        if t.elapsed() > S(5) {
            return violation(format!(
                "{scene}: the menu still open 5 s after it was used or escaped"
            ));
        }
        sleep(100);
    }
    Ok(())
}

/// Quit from the dock's menu: the program's windows close and its process
/// ends; nothing else of the session or of the soak's clients dies, and no
/// part is started again.
fn dock_quit(
    ctx: &mut Ctx,
    scene: &str,
    rect0: [i32; 4],
    app: &str,
    rb: [f64; 4],
    part: &str,
) -> R<()> {
    let target = ctx.client_of(app).map(|i| ctx.clients[i].pid());
    // Every window of that app id is the program's (the shell's rule), so
    // every process behind one may go: by metator's pids.
    let met = ctx.metator_state()?;
    let program: Vec<i32> = arr(&met["windows"])
        .iter()
        .filter(|w| w["app_id"] == app)
        .filter_map(|w| w["pid"].as_i64().map(|p| p as i32))
        .collect();
    let before: Vec<(i32, String)> = living(ctx)
        .into_iter()
        .filter(|(p, _)| !program.contains(p))
        .collect();
    let starts: Vec<(String, usize)> = [
        "limen",
        "metator",
        "victi-shell",
        "victi-lock",
        "victi-portal",
    ]
    .iter()
    .map(|p| (p.to_string(), ctx.log.start_count(p)))
    .collect();
    let (x, y) = centre_of(rb, dock_menu_origin(ctx, scene, rect0, part));
    let t = Instant::now();
    ctx.click(x, y, BTN_LEFT)?;
    ctx.did(format!("Quit {app} (pid {target:?})"));
    let a = app.to_string();
    ctx.wait(
        &format!("{app}'s windows closed by Quit"),
        S(20),
        move |s| window(s, &a).is_none(),
    )?;
    ctx.latency("dock-quit-windows", t.elapsed().as_secs_f64() * 1000.0);
    // The stub exits when its window closes (or is ended by the shell).
    let deadline = Instant::now() + S(20);
    if let Some(pid) = target {
        while victi_scenarios::alive(pid) {
            if Instant::now() > deadline {
                return violation(format!(
                    "Quit of {app}: its windows closed but its process {pid} still runs 20 s later"
                ));
            }
            sleep(100);
        }
    }
    sleep(1500);
    ctx.log.scan(ctx.step);
    let dead: Vec<String> = before
        .iter()
        .filter(|(p, _)| Some(*p) != target && !victi_scenarios::alive(*p))
        .filter(|(_, what)| {
            // Clients that end by themselves (notify-send, wl-copy, expired ones) are no concern.
            !(what.starts_with("client notify")
                || what.starts_with("client wl-copy")
                || what.starts_with("client:"))
        })
        .map(|(p, w)| format!("{w} ({p})"))
        .collect();
    let restarted: Vec<String> = starts
        .iter()
        .filter(|(p, n)| ctx.log.start_count(p) > *n)
        .map(|(p, _)| p.clone())
        .collect();
    ctx.latency("dock-quit", t.elapsed().as_secs_f64() * 1000.0);
    // The quit program's client is reaped now (after the look at the others).
    ctx.reap();
    if !dead.is_empty() || !restarted.is_empty() {
        let msg = format!(
            "QUIT OF {app} ENDED OTHER PROCESSES: died {dead:?}, parts started again {restarted:?}"
        );
        ctx.note(
            "quit-collateral",
            json!({"app": app, "dead": dead, "restarted": restarted}),
        );
        return violation(msg);
    }
    Ok(())
}

/// Outputs come and go while programs run: every output has its dock (and
/// bar and wallpaper), and each dock shows the programs running on its
/// output as running. How long a dock shows a running program as not
/// running after an output change: `dock-stale-feed` (the supervisor's
/// feed to the dock, `dock.wm`) and `dock-stale-label` (HEADLESS-1's dock,
/// held up at the edge, its item's label).
fn dock_outputs(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    for app in &DOCK_APPS[..2] {
        if ctx.client_of(app).is_none() {
            open_dock_app(ctx, rng, app)?;
        }
    }
    dock_running_check(ctx, DOCK_APPS[0], S(10))?;
    let st = ctx.state()?;
    let names = output_names(&st);
    let what = if rng.chance(0.35) {
        // HEADLESS-1 given another size and scale (the walks' dock and
        // close-button misses were on an output changed this way); in a
        // walk that removed it, the first output there is
        // (`no output named HEADLESS-1` was the class's own error).
        let spec = format!(
            "{}@{}:transform=normal",
            rng.pick(&["1024x768", "1280x720", "1600x900", "1920x1080"]),
            rng.pick(&["1", "1.25", "1.5", "2"])
        );
        let name = if names.iter().any(|n| n == "HEADLESS-1") {
            "HEADLESS-1".to_string()
        } else if let Some(first) = names.first() {
            first.clone()
        } else {
            return skip("no output");
        };
        ctx.debug(&format!("output-set {name} {spec}"))?;
        format!("output-set {name} {spec}")
    } else if names.len() >= 3 {
        let name = names
            .iter()
            .rev()
            .find(|n| *n != "HEADLESS-1")
            .cloned()
            .unwrap_or(names[names.len() - 1].clone());
        ctx.debug(&format!("output-remove {name}"))?;
        format!("output-remove {name}")
    } else {
        ctx.outputs_added += 1;
        let name = format!("SOAK-{}", ctx.outputs_added);
        let spec = output_spec(ctx, rng, &name, Some(layout_right(&st)));
        ctx.debug(&format!("output-add {spec}"))?;
        format!("output-add {spec}")
    };
    ctx.did(what.clone());
    let t = Instant::now();
    let (mut feed_until, mut label_until) = (0.0f64, 0.0f64);
    let mut seen: Vec<String> = Vec::new();
    let mut clean_since: Option<f64> = None;
    while t.elapsed() < S(30) {
        let met = ctx.metator_state()?;
        let mut stale = Vec::new();
        for app in &DOCK_APPS[..2] {
            for o in app_outputs(&met, app) {
                match dock_feed_has(ctx, &dock_scene(&o), app) {
                    Some(false) => {
                        feed_until = t.elapsed().as_secs_f64();
                        stale.push(format!("{app} on {o}: feed"));
                    }
                    Some(true)
                        if o == "HEADLESS-1"
                            && dock_label_running(ctx, &o, app)? == Some(false) =>
                    {
                        label_until = t.elapsed().as_secs_f64();
                        stale.push(format!("{app} on {o}: label"));
                    }
                    Some(true) => {}
                    None => {} // that dock is (re)starting
                }
            }
        }
        let now = t.elapsed().as_secs_f64();
        if stale.is_empty() {
            let since = *clean_since.get_or_insert(now);
            if now - since > 2.0 {
                break;
            }
        } else {
            clean_since = None;
            for s in stale {
                if !seen.contains(&s) {
                    seen.push(s);
                }
            }
        }
        sleep(150);
    }
    ctx.pointer(400.0, 200.0)?;
    if !seen.is_empty() {
        ctx.latency("dock-stale-feed", feed_until * 1000.0);
        ctx.latency("dock-stale-label", label_until * 1000.0);
        ctx.note(
            "dock-stale",
            json!({"after": what, "feed_s": feed_until, "label_s": label_until, "what": seen}),
        );
        ctx.did(format!(
            "running programs shown as not running: feed for {feed_until:.1} s, label for {label_until:.1} s: {seen:?}"
        ));
    }
    wait_outputs_agree(ctx, "after the dock's output change")?;
    shell_whole(ctx, "after the dock's output change")?;
    if feed_until >= 28.0 || label_until >= 28.0 {
        return violation(format!(
            "a dock still shows a running program as not running 30 s after {what}: {seen:?}"
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------- power, gamma, inhibit

fn power_of(st: &Value) -> Vec<(String, String)> {
    st["power"]["outputs"]
        .as_object()
        .map(|m| {
            m.iter()
                .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("?").to_string()))
                .collect()
        })
        .unwrap_or_default()
}

fn all_off(st: &Value) -> bool {
    let p = power_of(st);
    !p.is_empty() && p.iter().all(|(_, v)| v == "off")
}

fn all_on(st: &Value) -> bool {
    power_of(st).iter().all(|(_, v)| v == "on")
}

/// Before a step: monitors the lock daemon powered off (the walk's idle
/// periods) are woken by a pointer motion, as a person would; they must
/// come back on at once, and a locked session shows its lock first.
pub fn wake_if_dark(ctx: &mut Ctx) -> R<()> {
    let st = ctx.state()?;
    if all_on(&st) {
        return Ok(());
    }
    let dark: Vec<String> = power_of(&st)
        .into_iter()
        .filter(|(_, v)| v != "on")
        .map(|(k, _)| k)
        .collect();
    let p = &st["pointer"];
    let (x, y) = (
        p[0].as_f64().unwrap_or(10.0),
        p[1].as_f64().unwrap_or(300.0),
    );
    let t = Instant::now();
    ctx.pointer(x + 3.0, y + 3.0)?;
    let (st, ms) = ctx.wait("the monitors back on after a pointer motion", S(5), all_on)?;
    ctx.latency("wake", ms.max(t.elapsed().as_secs_f64() * 1000.0 - ms));
    ctx.did(format!("woke {dark:?} by a motion"));
    ctx.note("wake", json!({"dark": dark, "ms": ms, "locked": st["lock"]["locked"], "offs": st["power"]["offs"], "wakes": st["power"]["wakes"]}));
    if st["lock"]["locked"] == true && arr(&st["lock"]["surfaces"]).is_empty() {
        return lockout(ctx, &st);
    }
    Ok(())
}

/// A ScreenSaver inhibit held through the portal (a child of the soak's
/// running portal_call.py); returns its client index once the cookie came.
fn hold_inhibit(ctx: &mut Ctx, seconds: u64) -> R<usize> {
    let address = ctx.env.bus.clone().unwrap_or_default();
    let mut c = ctx.env.command("python3");
    c.args([
        "-I",
        &portal_script().display().to_string(),
        "inhibit",
        &address,
        &seconds.to_string(),
    ]);
    let i = ctx.spawn("inhibit", c, None, Some(S(seconds + 30)), false)?;
    let log = ctx.clients[i].log.clone();
    let t = Instant::now();
    loop {
        let text = fs::read_to_string(&log).unwrap_or_default();
        if text.contains("cookie ") {
            return Ok(i);
        }
        if text.contains("error") || t.elapsed() > S(15) {
            return violation(format!(
                "ScreenSaver.Inhibit through victi-portal: {}",
                text.trim()
            ));
        }
        sleep(100);
    }
}

/// The monitors go dark after `[lock] monitors_off_after` without input
/// (run with VICTI_SOAK_MONITORS_OFF small, e.g. 6), and an input wakes
/// them: sometimes locked first (the lock must be what shows), sometimes
/// with a gamma ramp held (kept through it), sometimes with a ScreenSaver
/// inhibit held (they must stay on).
fn power(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    let off_after = ctx.monitors_off;
    if off_after > 120 {
        return skip("monitors_off_after is long; run this loop with VICTI_SOAK_MONITORS_OFF=6");
    }
    if stubs_alive(ctx) < 1 {
        open_stub(ctx, rng, true)?;
    }
    let st = ctx.state()?;
    let first_out = output_names(&st).first().cloned().unwrap_or_default();
    let lock = rng.chance(0.3) && ctx.bin.lock.is_some();
    let gamma = rng.chance(0.3) && arr(&st["gamma"]).is_empty();
    let inhibit = !lock && rng.chance(0.25) && ctx.caps.portal;
    let mut gamma_client = None;
    if gamma {
        let stub = ctx.bin.stub_client.clone();
        let mut c = ctx.env.command(&stub);
        c.args(["--gamma", "0.6,0.8,1.0", "--gamma-output", &first_out]);
        gamma_client = Some(ctx.spawn("gamma", c, None, None, false)?);
        let o = first_out.clone();
        ctx.wait("a gamma ramp on the output", S(10), move |s| {
            arr(&s["gamma"])
                .iter()
                .any(|g| g["output"] == o.as_str() && g["ramp"] == true)
        })?;
        ctx.did(format!("gamma ramp on {first_out}"));
    }
    if lock {
        ctx.chord(&[LEFTMETA], L)?;
        ctx.wait("the lock", S(30), |s| {
            s["lock"]["locked"] == true
                && s["lock"]["confirmed"] == true
                && !arr(&s["lock"]["surfaces"]).is_empty()
        })?;
        ctx.did("locked");
    }
    let mut inhibit_client = None;
    if inhibit {
        inhibit_client = Some(hold_inhibit(ctx, off_after + 12)?);
        ctx.did("ScreenSaver inhibit held");
    }
    // Nothing now: the daemon's idle notification after `off_after` s.
    ctx.pointer(4.0, 300.0)?;
    let t = Instant::now();
    let limit = S(off_after + 15);
    let mut dark_at = None;
    while t.elapsed() < limit {
        let st = ctx.state()?;
        if all_off(&st) {
            dark_at = Some(t.elapsed().as_secs_f64());
            break;
        }
        std::thread::sleep(MS(250));
    }
    let mut result: R<()> = Ok(());
    match (inhibit, dark_at) {
        (true, Some(s)) => {
            result = violation(format!(
                "the monitors went dark {s:.1} s into idleness while a ScreenSaver inhibit was held (monitors_off_after {off_after})"
            ))
        }
        (true, None) => ctx.did(format!(
            "still on after {:.0} s with the inhibit held",
            t.elapsed().as_secs_f64()
        )),
        (false, None) => {
            let st = ctx.state()?;
            result = violation(format!(
                "the monitors were not powered off {} s into idleness (monitors_off_after {off_after}; power {})",
                limit.as_secs(),
                st["power"]
            ))
        }
        (false, Some(s)) => {
            ctx.latency("monitors-off-after-idle", s * 1000.0);
            ctx.did(format!("dark after {s:.1} s"));
            // Dark: frames stop.
            let f0 = ctx.state()?["frames"].as_u64().unwrap_or(0);
            sleep(2000);
            let st = ctx.state()?;
            let f1 = st["frames"].as_u64().unwrap_or(0);
            if f1 > f0 + 2 {
                result = violation(format!(
                    "{} frames drawn in 2 s with every monitor off",
                    f1 - f0
                ));
            }
            if gamma && !arr(&st["gamma"]).iter().any(|g| g["ramp"] == true) {
                result = violation("the gamma ramp was dropped when the monitors went off");
            }
        }
    }
    if let Some(i) = inhibit_client {
        ctx.end_client(i, libc::SIGTERM);
    }
    if result.is_ok() && dark_at.is_some() {
        // A mode change while dark, sometimes (the ramp and the power state stay).
        if rng.chance(0.3) {
            let spec = format!(
                "{}:transform=normal",
                rng.pick(&["1280x720", "1600x900", "1024x768"])
            );
            ctx.debug(&format!("output-set {first_out} {spec}"))?;
            ctx.did(format!("output-set {first_out} {spec} while dark"));
            sleep(500);
            let st = ctx.state()?;
            if power_of(&st)
                .iter()
                .any(|(k, v)| *k == first_out && v != "off")
            {
                ctx.did("the output came on with the mode change");
            }
        }
        // Wake with one input of a person's.
        let lock_frames = lock && rng.chance(0.5);
        if lock_frames {
            // Anything kept before now is taken and dropped first; recording
            // is turned off again after the check (limen reads back and keeps
            // every frame while it is on).
            ctx.debug("record-frames")?;
            let old = ctx.env.scratch.join(format!("frames-old-{}", ctx.step));
            let _ = fs::create_dir_all(&old);
            ctx.debug(&format!("recorded-frames {}", old.display()))?;
            let _ = fs::remove_dir_all(&old);
        }
        let stub_log = ctx
            .clients
            .iter()
            .find(|c| c.kind == "stub")
            .map(|c| (c.log.clone(), c.app_id.clone().unwrap_or_default()));
        let keys_before = stub_log.as_ref().map_or(0, |(l, a)| {
            fs::read_to_string(l)
                .unwrap_or_default()
                .matches(&format!("key {a} 30 pressed"))
                .count()
        });
        let how = rng.below(4);
        let start = Instant::now();
        match how {
            0 => {
                ctx.pointer(400.0, 300.0)?;
                ctx.did("woken by motion");
            }
            1 => {
                ctx.click(400.0, 300.0, BTN_LEFT)?;
                ctx.did("woken by a click");
            }
            2 => {
                ctx.debug("axis vertical 15")?;
                ctx.did("woken by the wheel");
            }
            _ => {
                ctx.key(30)?; // a
                ctx.did("woken by a key (a)");
            }
        }
        let (st, ms) = ctx.wait("the monitors on after the waking input", S(5), all_on)?;
        ctx.latency("wake", ms + start.elapsed().as_secs_f64() * 0.0);
        if lock {
            if st["lock"]["locked"] != true || arr(&st["lock"]["surfaces"]).is_empty() {
                result = violation(format!(
                    "woken while locked: locked {}, lock surfaces {}",
                    st["lock"]["locked"], st["lock"]["surfaces"]
                ));
            }
            if lock_frames {
                let dir = ctx.env.scratch.join(format!("frames-{}", ctx.step));
                let _ = fs::create_dir_all(&dir);
                sleep(800);
                let rec = ctx.debug(&format!("recorded-frames {}", dir.display()))?;
                let frames = arr(&rec["frames"]).to_vec();
                let unlocked: Vec<&Value> = frames.iter().filter(|f| f["locked"] != true).collect();
                ctx.did(format!(
                    "{} frames recorded after the wake, {} not of the lock",
                    frames.len(),
                    unlocked.len()
                ));
                if !unlocked.is_empty() {
                    result = violation(format!(
                        "a frame without the lock was shown after waking a locked session: {:?}",
                        unlocked.first()
                    ));
                }
                let _ = fs::remove_dir_all(&dir);
                ctx.debug("record-frames off")?;
            }
            if how == 3 {
                // The 'a' went into the password field: clear it.
                ctx.key(BACKSPACE)?;
            }
            unlock(ctx, rng)?;
        } else if how == 3
            && let Some((l, a)) = &stub_log
        {
            // A key that wakes is delivered once, as typed: not lost, not twice.
            sleep(300);
            let after = fs::read_to_string(l)
                .unwrap_or_default()
                .matches(&format!("key {a} 30 pressed"))
                .count();
            let focused_is_stub = focused_window(&st).is_some_and(|w| w["app_id"] == a.as_str());
            ctx.did(format!(
                "the waking key reached {a} {} time(s) (focused: {focused_is_stub})",
                after - keys_before
            ));
            if focused_is_stub && after - keys_before > 1 {
                result = violation(format!(
                    "the key that woke the monitors reached {a} {} times",
                    after - keys_before
                ));
            }
        }
        if gamma
            && !arr(&ctx.state()?["gamma"])
                .iter()
                .any(|g| g["ramp"] == true)
        {
            result = violation("the gamma ramp was not there after the monitors woke");
        }
    } else if lock {
        unlock(ctx, rng)?;
    }
    if let Some(i) = gamma_client {
        let pid = ctx.clients[i].pid();
        if let Some(i) = ctx.clients.iter().position(|c| c.pid() == pid) {
            ctx.end_client(i, libc::SIGTERM);
        }
        ctx.wait("the gamma ramp gone with its client", S(10), |s| {
            !arr(&s["gamma"]).iter().any(|g| g["ramp"] == true)
        })?;
    }
    result
}

/// Mean colour of a screenshot (sampled), for telling a tinted picture.
fn mean_rgb(path: &std::path::Path) -> Option<[f64; 3]> {
    let image = std::panic::catch_unwind(|| victi_scenarios::Image::load(path)).ok()?;
    let mut sum = [0f64; 3];
    let mut n = 0f64;
    let step = ((image.width * image.height) / 20000).max(1) as usize;
    for (i, (x, y)) in (0..image.height as i32)
        .flat_map(|y| (0..image.width as i32).map(move |x| (x, y)))
        .enumerate()
    {
        if i % step != 0 {
            continue;
        }
        let p = image.pixel(x, y);
        for k in 0..3 {
            sum[k] += f64::from(p[k]);
        }
        n += 1.0;
    }
    (n > 0.0).then(|| [sum[0] / n, sum[1] / n, sum[2] / n])
}

/// A gamma ramp (`stub-client --gamma`): limen keeps it through power off
/// and on and through a mode change; screenshots stay untinted (only
/// `screenshot-displayed` shows it); it goes with its client.
fn gamma(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    while !ctx.clients.is_empty() {
        ctx.end_client(0, libc::SIGTERM);
    }
    ctx.settle(S(10))?;
    let st = ctx.state()?;
    let out = output_names(&st).first().cloned().unwrap_or_default();
    let shot = |ctx: &mut Ctx, what: &str, displayed: bool| -> R<Option<[f64; 3]>> {
        let path = ctx.env.scratch.join(format!("g-{}-{what}.png", ctx.step));
        let req = if displayed {
            "screenshot-displayed"
        } else {
            "screenshot"
        };
        ctx.debug(&format!("{req} {} {out}", path.display()))?;
        let m = mean_rgb(&path);
        let _ = fs::remove_file(&path);
        Ok(m)
    };
    // The picture must be still to compare (the wallpaper fades in after a
    // mode change): two plain screenshots half a second apart.
    sleep(1500);
    let p_a = shot(ctx, "plain0a", false)?;
    sleep(500);
    let plain0 = shot(ctx, "plain0", false)?;
    let still = match (p_a, plain0) {
        (Some(a), Some(b)) => (0..3).all(|k| (a[k] - b[k]).abs() < 3.0),
        _ => false,
    };
    let plain0 = if still { plain0 } else { None };
    let (r, g, b) = (
        rng.range(3, 9) as f64 / 10.0,
        rng.range(3, 10) as f64 / 10.0,
        rng.range(5, 10) as f64 / 10.0,
    );
    let stub = ctx.bin.stub_client.clone();
    let mut c = ctx.env.command(&stub);
    c.args(["--gamma", &format!("{r},{g},{b}"), "--gamma-output", &out]);
    let i = ctx.spawn("gamma", c, None, None, false)?;
    let pid = ctx.clients[i].pid();
    let o = out.clone();
    let ramp = move |s: &Value| {
        arr(&s["gamma"])
            .iter()
            .any(|g| g["output"] == o.as_str() && g["ramp"] == true)
    };
    let (_, ms) = ctx.wait("the gamma ramp set", S(10), ramp.clone())?;
    ctx.latency("gamma-set", ms);
    ctx.did(format!("ramp {r},{g},{b} on {out}"));
    let mut problems = Vec::new();
    sleep(300);
    let plain1 = shot(ctx, "plain1", false)?;
    let shown = shot(ctx, "shown", true)?;
    if let (Some(a), Some(b2)) = (plain0, plain1) {
        let d: f64 = (0..3).map(|k| (a[k] - b2[k]).abs()).fold(0.0, f64::max);
        ctx.did(format!(
            "plain screenshots {a:.0?} / {b2:.0?}, displayed {shown:.0?}"
        ));
        if d > 12.0 {
            problems.push(format!(
                "a plain screenshot is tinted with the ramp held ({a:.0?} → {b2:.0?})"
            ));
        }
        if let Some(sv) = shown {
            let dd: f64 = (0..3).map(|k| (sv[k] - b2[k]).abs()).fold(0.0, f64::max);
            if dd < 2.0 && (r < 0.9 || g < 0.9 || b < 0.9) && b2.iter().any(|v| *v > 30.0) {
                problems.push(format!(
                    "screenshot-displayed shows no ramp ({sv:.0?} vs {b2:.0?})"
                ));
            }
        }
    }
    // Power off and on.
    ctx.debug(&format!("power off {out}"))?;
    sleep(rng.range(200, 1500) as u64);
    let st = ctx.state()?;
    if !ramp(&st) {
        problems.push("the ramp was dropped when the output was powered off".into());
    }
    ctx.debug(&format!("power on {out}"))?;
    sleep(300);
    if !ramp(&ctx.state()?) {
        problems.push("the ramp was not there after power on".into());
    }
    // A mode change.
    let spec = format!(
        "{}:transform={}",
        rng.pick(&["1280x720", "1600x900", "1024x768@1.25", "1920x1080@1.5"]),
        rng.pick(TRANSFORMS)
    );
    ctx.debug(&format!("output-set {out} {spec}"))?;
    ctx.did(format!("output-set {out} {spec}"));
    sleep(600);
    let _ = ctx.settle(S(10));
    let st = ctx.state()?;
    if !ramp(&st) {
        problems.push(format!(
            "the ramp was dropped by output-set {spec} ({})",
            st["gamma"]
        ));
    }
    let log = fs::read_to_string(&ctx.clients[i].log).unwrap_or_default();
    if log.contains("gamma-failed") {
        problems.push(format!(
            "the gamma client was told failed: {}",
            log.lines()
                .filter(|l| l.contains("gamma"))
                .collect::<Vec<_>>()
                .join(" | ")
        ));
    }
    if let Some(i) = ctx.clients.iter().position(|c| c.pid() == pid) {
        ctx.end_client(i, libc::SIGTERM);
    }
    let o = out.clone();
    ctx.wait("the ramp gone with its client", S(10), move |s| {
        !arr(&s["gamma"])
            .iter()
            .any(|g| g["output"] == o.as_str() && g["ramp"] == true)
    })?;
    // Back to the start's mode.
    ctx.debug(&format!("output-set {out} 1280x720:transform=normal"))?;
    let _ = ctx.settle(S(10));
    if problems.is_empty() {
        Ok(())
    } else {
        violation(problems.join("; "))
    }
}

// ---------------------------------------------------------------- held keys, bursts

/// The active column's index on the focused output's shown workspace, and
/// how many columns it has (metator's `layout_state`).
fn column_index(met: &Value) -> Option<(i64, i64)> {
    let o = arr(&met["outputs"]).iter().find(|o| o["focused"] == true)?;
    let w = arr(&o["workspaces"]).iter().find(|w| w["active"] == true)?;
    Some((
        w["layout_state"]["index"].as_i64()?,
        w["layout_state"]["count"].as_i64()?,
    ))
}

/// A held binding repeats (metator's timer, at limen.toml's delay and
/// rate) and stops: on release, on the lock. Run as a loop: it sets the
/// repeat to 300 ms and 5 a second and keeps ten windows in columns.
fn key_repeat(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    if ctx.step == 1
        || !fs::read_to_string(ctx.config_dir.join("limen.toml"))
            .unwrap_or_default()
            .contains("repeat_rate = 5\n")
    {
        ctx.write_config(
            "limen.toml",
            "version = 1\n[input.keyboard]\nrepeat_delay = 300\nrepeat_rate = 5\n",
        )
        .map_err(|e| Fail::Skip(e.to_string()))?;
        ctx.metator(&["action", "set-mode", "scrolling"])?;
        sleep(1500);
    }
    while stubs_alive(ctx) < 10 {
        open_stub(ctx, rng, true)?;
    }
    ctx.metator(&["action", "focus-column-first"])?;
    ctx.settle(S(10))?;
    let Some((i0, count)) = column_index(&ctx.metator_state()?) else {
        return skip("no columns on the shown workspace");
    };
    let hold = rng.range(700, 1800) as u64;
    let variant = rng.below(3);
    let expected = 1 + (hold.saturating_sub(300) * 5 / 1000) as i64;
    ctx.press(LEFTMETA)?;
    ctx.press(RIGHT)?;
    let t = Instant::now();
    let mut locked_at = None;
    if variant == 1 {
        // Locked midway (by the socket: no other binding's press).
        sleep(hold / 2);
        let r = ctx.shell_msg(&["session", "lock"]);
        if r.is_err() {
            ctx.release(RIGHT)?;
            ctx.release(LEFTMETA)?;
            return r.map(|_| ());
        }
        let (_, _) = ctx.wait("locked while a key is held", S(15), |s| {
            s["lock"]["locked"] == true
        })?;
        locked_at = Some((
            t.elapsed().as_millis() as u64,
            column_index(&ctx.metator_state()?).map(|c| c.0),
        ));
        sleep(1500);
    } else if variant == 2 {
        // The focus changed by another way midway (the socket).
        sleep(hold / 2);
        ctx.metator(&["action", "focus-column-first"])?;
        sleep(hold / 2);
    } else {
        sleep(hold);
    }
    ctx.release(RIGHT)?;
    ctx.release(LEFTMETA)?;
    let held = t.elapsed().as_millis() as u64;
    // Where the focus is once the release is in (a repeat queued just
    // before it may still be applied: that one is the hold's).
    sleep(250);
    let at_release = column_index(&ctx.metator_state()?).map(|c| c.0);
    sleep(1200);
    let after = column_index(&ctx.metator_state()?).map(|c| c.0);
    let mut problems = Vec::new();
    match variant {
        1 => {
            let (ms, idx) = locked_at.unwrap();
            ctx.did(format!("Super+Right held {held} ms, locked at {ms} ms (column {idx:?}), column {at_release:?} at release, {after:?} after"));
            if idx != at_release || at_release != after {
                problems.push(format!("the held Super+Right kept moving the focus after the lock (column {idx:?} when locked, {at_release:?} at release, {after:?} after)"));
            }
            unlock(ctx, rng)?;
        }
        2 => {
            ctx.did(format!("Super+Right held {held} ms with focus-column-first midway: column {at_release:?} at release, {after:?} after"));
            ctx.note(
                "repeat-focus-change",
                json!({"held": held, "at_release": at_release, "after": after, "count": count}),
            );
            if at_release != after {
                problems.push(format!(
                    "the focus moved after Super+Right was released ({at_release:?} → {after:?})"
                ));
            }
            // A focus change by other means does not stop a repeat
            // (metator's bindings docs, as niri): with at least 500 ms held
            // after it, the repeat goes on from the first column.
            if hold / 2 >= 500 && at_release == Some(0) && count > 1 {
                problems.push(format!(
                    "the repeat stopped at the focus change: column 0 at release after {} ms held from it",
                    hold / 2
                ));
            }
        }
        _ => {
            let moved = at_release.unwrap_or(i0) - i0;
            ctx.latency("repeat-moves", moved as f64);
            ctx.did(format!("Super+Right held {held} ms: {moved} moves (expected about {expected}, {count} columns), {after:?} after"));
            if at_release != after {
                problems.push(format!("the focus kept moving after Super+Right was released ({at_release:?} → {after:?} in 1.2 s)"));
            }
            let cap = count - i0;
            if moved < expected.min(cap) - 2 {
                problems.push(format!("Super+Right held {held} ms moved {moved} columns, expected about {expected} (delay 300 ms, 5/s)"));
            }
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        violation(problems.join("; "))
    }
}

/// Ten presses of Down at once in the launcher: scaena takes one press a
/// round, so they take ten frames; the time to the last one taking effect
/// (`launcher-burst-10`). Then a held Down while the launcher is closed
/// under it: no repeat may stay stuck.
fn launcher_burst(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    let st = ctx.state()?;
    let _ = st;
    ctx.chord(&[LEFTMETA], D)?;
    ctx.wait("the launcher with the keyboard", S(15), |s| {
        layer_named(s, "victi-launcher").is_some_and(|l| l["keyboard_interactivity"] == "exclusive")
    })?;
    let t = Instant::now();
    while ctx.get("victi-launcher", "shown") != "true" {
        if t.elapsed() > S(5) {
            return violation("the launcher's `shown` not true 5 s after it took the keyboard");
        }
        sleep(50);
    }
    sleep(300);
    let total: i64 = ctx.get("victi-launcher", "matched").parse().unwrap_or(0);
    // The selection goes down the rows shown (`rows`), not every entry.
    let rows: i64 = ctx
        .get("victi-launcher", "rows")
        .parse::<f64>()
        .map_or(total, |r| r as i64);
    let sel0: i64 = ctx.get("victi-launcher", "sel").parse().unwrap_or(-1);
    let n = 10i64;
    let want = (sel0 + n).min((rows.min(total) - 1).max(0));
    let start = Instant::now();
    for _ in 0..n {
        ctx.key(DOWN)?;
    }
    let sent = start.elapsed().as_secs_f64() * 1000.0;
    let reached = loop {
        let s: i64 = ctx.get("victi-launcher", "sel").parse().unwrap_or(-1);
        if s >= want {
            break s;
        }
        if start.elapsed() > S(5) {
            ctx.key(ESC)?;
            return violation(format!(
                "10 presses of Down in the launcher: sel {s} (from {sel0}, want {want}, {total} entries, {rows} rows) 5 s later"
            ));
        }
        sleep(5);
    };
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    ctx.latency("launcher-burst-10", ms);
    ctx.did(format!(
        "10 Downs sent in {sent:.0} ms, sel {sel0} → {reached} after {ms:.0} ms ({total} entries)"
    ));
    sleep(300);
    let settled_sel: i64 = ctx.get("victi-launcher", "sel").parse().unwrap_or(-1);
    let mut problems = Vec::new();
    if settled_sel != want {
        problems.push(format!(
            "sel went on to {settled_sel} after the burst (want {want})"
        ));
    }
    // A held Down while the launcher closes under it.
    if rng.chance(0.5) {
        ctx.press(DOWN)?;
        sleep(rng.range(700, 1200) as u64);
        ctx.shell_msg(&["launcher", "close"])?;
        sleep(200);
        ctx.release(DOWN)?;
        ctx.wait("the launcher gone", S(5), |s| {
            layer_named(s, "victi-launcher").is_none()
        })?;
        ctx.shell_msg(&["launcher", "open"])?;
        ctx.wait("the launcher again", S(10), |s| {
            layer_named(s, "victi-launcher").is_some()
        })?;
        sleep(1000);
        let a: i64 = ctx.get("victi-launcher", "sel").parse().unwrap_or(-1);
        sleep(800);
        let b: i64 = ctx.get("victi-launcher", "sel").parse().unwrap_or(-1);
        ctx.did(format!(
            "held Down closed under it; reopened: sel {a} then {b}"
        ));
        if b != a {
            problems.push(format!("the launcher's selection moves by itself after a held key's popup closed ({a} → {b})"));
        }
    }
    ctx.key(ESC)?;
    ctx.wait("the launcher gone", S(5), |s| {
        layer_named(s, "victi-launcher").is_none()
    })?;
    if problems.is_empty() {
        Ok(())
    } else {
        violation(problems.join("; "))
    }
}

// ---------------------------------------------------------------- screencast pacing

/// A cast of an output with an animating window (vkcube on the GPU,
/// glxgears otherwise): the buffers GStreamer receives against the frames
/// limen presented on that output over the same seconds (≥ 90 %).
fn cast_pace(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    if !ctx.caps.portal || !ctx.caps.frontend || !ctx.caps.gst {
        return skip("no portal, frontend or GStreamer");
    }
    if !ctx.clients.iter().any(|c| c.kind.starts_with("anim")) {
        let cmd = if ctx.caps.vkcube && ctx.gpu {
            let mut c = ctx.env.command("vkcube");
            c.args(["--wsi", "wayland"]);
            Some(c)
        } else {
            ctx.env.x_command("glxgears")
        };
        let Some(cmd) = cmd else {
            return skip("nothing that animates");
        };
        let before = mapped_windows(&ctx.state()?).len();
        ctx.spawn("anim", cmd, None, None, true)?;
        ctx.wait("the animating window", S(30), move |s| {
            mapped_windows(s).len() > before
        })?;
        ctx.metator(&["action", "toggle-maximize"])?;
        sleep(1500);
    }
    let st = ctx.state()?;
    let out = output_names(&st).first().cloned().unwrap_or_default();
    let address = ctx.env.bus.clone().unwrap_or_default();
    let token = format!("pace{}", ctx.step);
    let watch = rng.range(3000, 5000) as u64;
    let out_path = ctx.env.scratch.join(format!("pace-{}.out", ctx.step));
    let f = fs::File::create(&out_path).map_err(|e| Fail::Skip(e.to_string()))?;
    let f2 = f.try_clone().map_err(|e| Fail::Skip(e.to_string()))?;
    let mut c = ctx.env.command("python3");
    c.args([
        "-I",
        &portal_script().display().to_string(),
        "screencast",
        &address,
        &token,
        "1",
        "2",
        &watch.to_string(),
        "1",
        "1",
    ])
    .stdin(std::process::Stdio::null())
    .stdout(f)
    .stderr(f2);
    use std::os::unix::process::CommandExt;
    c.process_group(0);
    let mut child = c.spawn().map_err(|e| Fail::Skip(format!("python3: {e}")))?;
    let pid = child.id() as i32;
    // limen's frames on the output, with the wall clock, while it streams.
    let frames_of = |st: &Value| {
        arr(&st["outputs"])
            .iter()
            .find(|o| o["name"] == out.as_str())
            .and_then(|o| o["frames"].as_u64())
            .unwrap_or(0)
    };
    let now = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64())
    };
    let t = Instant::now();
    let mut marks: Vec<(f64, u64)> = Vec::new();
    while t.elapsed() < MS(watch + 2500) {
        if matches!(child.try_wait(), Ok(Some(_))) {
            break;
        }
        let st = ctx.state()?;
        marks.push((now(), frames_of(&st)));
        sleep(100);
    }
    let deadline = Instant::now() + S(25);
    while !matches!(child.try_wait(), Ok(Some(_))) {
        if Instant::now() > deadline {
            crate::env::kill_group(pid, libc::SIGKILL);
            let _ = child.wait();
            break;
        }
        sleep(50);
    }
    let text = fs::read_to_string(&out_path).unwrap_or_default();
    let _ = fs::remove_file(&out_path);
    let bufs: Vec<f64> = text
        .lines()
        .filter_map(|l| l.strip_prefix("buf "))
        .filter_map(|v| v.parse().ok())
        .collect();
    if bufs.len() < 10 {
        return violation(format!(
            "a cast of {out} with an animating window carried {} buffers ({})",
            bufs.len(),
            text.lines()
                .filter(|l| !l.starts_with("buf"))
                .take(6)
                .collect::<Vec<_>>()
                .join(" | ")
        ));
    }
    // The middle: from 1 s after the first buffer to 0.5 s before the last.
    let (a, b) = (bufs[0] + 1.0, bufs[bufs.len() - 1] - 0.5);
    let in_window = bufs.iter().filter(|x| **x >= a && **x <= b).count() as f64;
    let at = |when: f64| -> Option<u64> {
        marks
            .iter()
            .min_by(|p, q| (p.0 - when).abs().total_cmp(&(q.0 - when).abs()))
            .map(|m| m.1)
    };
    let (Some(f0), Some(f1)) = (at(a), at(b)) else {
        return violation("no limen frames sampled while casting");
    };
    let lf = f1.saturating_sub(f0) as f64;
    let secs = b - a;
    let ratio = if lf > 0.0 { in_window / lf } else { 0.0 };
    ctx.latency("cast-ratio-pct", ratio * 100.0);
    ctx.latency("cast-fps", in_window / secs.max(0.1));
    ctx.latency("limen-fps-during-cast", lf / secs.max(0.1));
    ctx.did(format!(
        "{in_window} buffers vs {lf} limen frames over {secs:.1} s ({:.0} %)",
        ratio * 100.0
    ));
    ctx.note("cast-pace", json!({"buffers": in_window, "limen_frames": lf, "seconds": secs, "ratio": ratio, "gpu": ctx.gpu}));
    if lf >= 30.0 * secs && ratio < 0.9 {
        return violation(format!(
            "a cast carried {in_window} buffers while limen presented {lf} frames on {out} ({:.0} %, under 90 %)",
            ratio * 100.0
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------- fullscreen

/// The focused window (limen's keyboard focus) is shown: visible, and, for
/// a plain stub of the soak's (one colour, nothing over it), its colour is
/// what a layout screenshot has at its middle; for others, no window that
/// metator says is full screen is drawn above its middle (limen's stack).
fn focused_shown(ctx: &mut Ctx) -> R<Result<(), String>> {
    let st = ctx.state()?;
    let Some(f) = focused_window(&st).cloned() else {
        return Ok(Ok(()));
    };
    if st["lock"]["locked"] == true || visible_shells(&st) > 0 || st["settled"] != true {
        return Ok(Ok(()));
    }
    let id = f["identifier"].as_str().unwrap_or("").to_string();
    let app = f["app_id"].as_str().unwrap_or("").to_string();
    if f["visible"] != true {
        return Ok(Err(format!(
            "the focused window {id} ({app}) is not visible"
        )));
    }
    let r = rect(&f["rect"]);
    let (cx, cy) = (r[0] + r[2] / 2, r[1] + r[3] / 2);
    if let Some(colour) = ctx.plain_colours.get(&app).cloned() {
        let path = ctx.env.scratch.join(format!("fs-{}.png", ctx.step));
        ctx.debug(&format!("screenshot-layout {} 1", path.display()))?;
        let origin = rect(&st["layout"]);
        let got = std::panic::catch_unwind(|| {
            let img = victi_scenarios::Image::load(&path);
            img.pixel(cx - origin[0], cy - origin[1])
        })
        .ok();
        let want: Vec<u8> = (0..3)
            .map(|k| u8::from_str_radix(&colour[k * 2..k * 2 + 2], 16).unwrap_or(0))
            .collect();
        // What is over its middle, if not itself: only a window metator
        // calls full screen counts (floating windows rightly sit above
        // tiled ones, cards and the shell's surfaces above everything).
        let my_stack = f["stack"].as_i64().unwrap_or(-1);
        let met = ctx.metator_state()?;
        let over_full = arr(&st["windows"])
            .iter()
            .filter(|w| w["visible"] == true && w["stack"].as_i64().unwrap_or(-1) > my_stack)
            .filter(|w| {
                let q = rect(&w["rect"]);
                cx >= q[0] && cx < q[0] + q[2] && cy >= q[1] && cy < q[1] + q[3]
            })
            .find(|w| {
                arr(&met["windows"])
                    .iter()
                    .any(|m| m["id"] == w["identifier"] && m["fullscreen"] == true)
            })
            .map(|w| w["identifier"].as_str().unwrap_or("").to_string());
        let hidden_by_unknown = arr(&st["windows"]).iter().all(|w| {
            let q = rect(&w["rect"]);
            !(w["visible"] == true
                && w["stack"].as_i64().unwrap_or(-1) > my_stack
                && cx >= q[0]
                && cx < q[0] + q[2]
                && cy >= q[1]
                && cy < q[1] + q[3])
        });
        // The shell's surfaces (cards, the bar, the dock, the launcher) are
        // above every window.
        let under_layer = arr(&st["layers"]).iter().any(|l| {
            let q = rect(&l["rect"]);
            l["mapped"] == true
                && l["namespace"]
                    .as_str()
                    .is_some_and(|n| !n.starts_with("victi-wallpaper"))
                && cx >= q[0]
                && cx < q[0] + q[2]
                && cy >= q[1]
                && cy < q[1] + q[3]
        });
        if let Some(p) = got
            && (0..3).any(|k| (i32::from(p[k]) - i32::from(want[k])).abs() > 24)
            && (over_full.is_some() || (hidden_by_unknown && !under_layer))
        {
            let keep = ctx
                .out
                .join("violations")
                .join(format!("step-{}-fullscreen.png", ctx.step));
            let _ = fs::rename(&path, &keep);
            return Ok(Err(format!(
                "the focused window {id} ({app}, #{colour}) is not what shows at its middle ({cx},{cy}): the screen has {:?} (full-screen window over it: {over_full:?})",
                &p[..3]
            )));
        }
        let _ = fs::remove_file(&path);
        return Ok(Ok(()));
    }
    let met = ctx.metator_state()?;
    let full: Vec<String> = arr(&met["windows"])
        .iter()
        .filter(|w| w["fullscreen"] == true && w["focused"] != true)
        .filter_map(|w| w["id"].as_str().map(String::from))
        .collect();
    let my_stack = f["stack"].as_i64().unwrap_or(-1);
    for w in arr(&st["windows"]) {
        let wid = w["identifier"].as_str().unwrap_or("");
        if !full.iter().any(|x| x == wid)
            || w["visible"] != true
            || w["stack"].as_i64().unwrap_or(-1) <= my_stack
        {
            continue;
        }
        let q = rect(&w["rect"]);
        if cx >= q[0] && cx < q[0] + q[2] && cy >= q[1] && cy < q[1] + q[3] {
            return Ok(Err(format!(
                "the focused window {id} ({app}) is under the full-screen {wid} ({}) at its middle",
                w["app_id"]
            )));
        }
    }
    Ok(Ok(()))
}

/// Fullscreen on tiled and floating windows, then what people do from
/// there: focus keys, a swipe, Alt+Tab, a new window, a workspace and back;
/// the focused window must always be visible, and a window picked by id
/// must be reachable.
fn fullscreen(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    if ctx.looping {
        while stubs_alive(ctx) < 4 {
            open_stub(ctx, rng, true)?;
        }
    }
    let met = ctx.metator_state()?;
    if met["focus"].is_null() {
        return skip("no focused window");
    }
    if rng.chance(0.3) && met["focus"]["floating"] != true {
        ctx.metator(&["action", "toggle-floating"])?;
        ctx.did("floating first");
    }
    let was = ctx.metator_state()?["focus"]["fullscreen"] == true;
    ctx.metator(&["action", "toggle-fullscreen"])?;
    ctx.did(format!(
        "fullscreen {} on {}",
        if was { "off" } else { "on" },
        met["focus"]["app_id"]
    ));
    wait_flag(ctx, "fullscreen", !was)?;
    ctx.settle(S(10))?;
    let mut problems = Vec::new();
    for _ in 0..rng.range(2, 6) {
        let what = match rng.below(8) {
            0 | 1 => {
                let (mods, key, name) = *rng.pick(&[
                    (&[LEFTMETA][..], LEFT, "Super+Left"),
                    (&[LEFTMETA][..], RIGHT, "Super+Right"),
                    (&[LEFTMETA][..], UP, "Super+Up"),
                    (&[LEFTMETA][..], DOWN, "Super+Down"),
                ]);
                ctx.chord(mods, key)?;
                name.to_string()
            }
            2 => {
                let dx = if rng.chance(0.5) { 60.0 } else { -60.0 };
                ctx.debug("gesture swipe begin 3")?;
                for _ in 0..rng.range(3, 8) {
                    ctx.debug(&format!("gesture swipe update {dx} 0"))?;
                    sleep(16);
                }
                ctx.debug("gesture swipe end")?;
                format!("swipe {dx}")
            }
            3 => {
                ctx.press(LEFTALT)?;
                ctx.key(TAB)?;
                sleep(rng.range(100, 400) as u64);
                ctx.release(LEFTALT)?;
                "Alt+Tab".into()
            }
            4 => {
                let a = open_stub(ctx, rng, true)?;
                format!("new window {a}")
            }
            5 => {
                ctx.chord(&[LEFTMETA], digit(2))?;
                sleep(300);
                ctx.chord(&[LEFTMETA], digit(1))?;
                "Super+2, Super+1".into()
            }
            6 => {
                // A window picked by id: it must be reachable (focused, shown).
                let met = ctx.metator_state()?;
                let ids: Vec<String> = arr(&met["windows"])
                    .iter()
                    .filter(|w| w["minimized"] != true && w["scratchpad"] != true)
                    .filter_map(|w| w["id"].as_str().map(String::from))
                    .collect();
                if ids.is_empty() {
                    continue;
                }
                let id = rng.pick(&ids).clone();
                ctx.metator(&["action", "focus-window", &id])?;
                let i2 = id.clone();
                if ctx
                    .wait(
                        &format!("{id} focused and shown after focus-window"),
                        S(5),
                        move |s| {
                            arr(&s["windows"]).iter().any(|w| {
                                w["identifier"] == i2.as_str()
                                    && w["focused"] == true
                                    && w["visible"] == true
                            })
                        },
                    )
                    .is_err()
                {
                    problems.push(format!("{id} could not be reached by focus-window (I-F7)"));
                }
                format!("focus-window {id}")
            }
            _ => {
                ctx.metator(&["action", "toggle-fullscreen"])?;
                "toggle-fullscreen".into()
            }
        };
        ctx.did(what.clone());
        let _ = ctx.settle(S(10));
        // The oracle, after a moment for the update.
        let mut last = Ok(());
        for _ in 0..6 {
            last = focused_shown(ctx)?;
            if last.is_ok() {
                break;
            }
            sleep(300);
        }
        if let Err(m) = last {
            let st = ctx.state()?;
            let path = ctx
                .out
                .join("violations")
                .join(format!("step-{}-fullscreen-limen.json", ctx.step));
            let _ = fs::write(&path, serde_json::to_string_pretty(&st).unwrap_or_default());
            problems.push(format!("after {what}: {m} (I-F6)"));
            break;
        }
    }
    // Out of fullscreen again, mostly.
    let met = ctx.metator_state()?;
    if met["focus"]["fullscreen"] == true && rng.chance(0.7) {
        ctx.metator(&["action", "toggle-fullscreen"])?;
    }
    let _ = ctx.settle(S(10));
    if problems.is_empty() {
        Ok(())
    } else {
        violation(problems.join("; "))
    }
}

/// The whole shell is there: a bar, a dock (if `[dock]` is on) and a
/// wallpaper on every output, and the notification service on the bus;
/// waited for 40 s.
fn shell_whole(ctx: &mut Ctx, when: &str) -> R<()> {
    let shell_toml = fs::read_to_string(ctx.config_dir.join("shell.toml")).unwrap_or_default();
    let dock_on = !shell_toml.contains("[dock]\nenabled = false");
    let t = Instant::now();
    loop {
        let st = ctx.state()?;
        let mapped: Vec<String> = arr(&st["layers"])
            .iter()
            .filter(|l| l["mapped"] == true)
            .filter_map(|l| l["namespace"].as_str().map(String::from))
            .collect();
        let mut missing = Vec::new();
        for o in output_names(&st) {
            let mut kinds = vec!["victi-bar", "victi-wallpaper"];
            if dock_on {
                kinds.push("victi-dock");
            }
            for k in kinds {
                let ns = format!("{k}-{o}");
                if !mapped.contains(&ns) {
                    missing.push(ns);
                }
            }
        }
        let bus_ok = !ctx.caps.busctl || {
            let r = ctx.busctl(&[
                "call",
                "org.freedesktop.DBus",
                "/org/freedesktop/DBus",
                "org.freedesktop.DBus",
                "NameHasOwner",
                "s",
                "org.freedesktop.Notifications",
            ]);
            r.stdout.trim() == "b true"
        };
        if !bus_ok {
            missing.push("org.freedesktop.Notifications".into());
        }
        if missing.is_empty() {
            ctx.latency("shell-whole", t.elapsed().as_secs_f64() * 1000.0);
            return Ok(());
        }
        if t.elapsed() > S(40) {
            return violation(format!(
                "the shell is not whole 40 s {when}: missing {missing:?}"
            ));
        }
        sleep(250);
    }
}

// ---------------------------------------------------------------- lock keys, quick windows, the pointer

/// Caps Lock (and Num Lock) pressed: metator's `keyboard.caps_lock` follows,
/// and so does the sign in the bar (`kbd.caps`); pressed again, both go.
fn lock_keys(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    let (code, field) = if rng.chance(0.7) {
        (58, "caps_lock")
    } else {
        (69, "num_lock")
    };
    let met = ctx.metator_state()?;
    let before = met["keyboard"][field] == true;
    let t = Instant::now();
    ctx.key(code)?;
    loop {
        let met = ctx.metator_state()?;
        if (met["keyboard"][field] == true) != before {
            ctx.latency("lock-key-to-wm", t.elapsed().as_secs_f64() * 1000.0);
            break;
        }
        if t.elapsed() > S(5) {
            return violation(format!(
                "metator's keyboard.{field} is still {before} 5 s after the key"
            ));
        }
        sleep(20);
    }
    let mut problem = None;
    if field == "caps_lock" {
        let st = ctx.state()?;
        let bars = bar_names(&st);
        let want = if before { "false" } else { "true" };
        let t = Instant::now();
        loop {
            let off: Vec<&String> = bars
                .iter()
                .filter(|b| ctx.get(b, "kbd.caps") != want)
                .collect();
            if off.is_empty() {
                ctx.latency("caps-sign", t.elapsed().as_secs_f64() * 1000.0);
                break;
            }
            if t.elapsed() > S(5) {
                problem = Some(format!(
                    "the bars {off:?} do not show Caps Lock {want} 5 s after it changed"
                ));
                break;
            }
            sleep(100);
        }
    }
    // Back as it was (a Caps Lock left on would type capitals into the lock).
    ctx.key(code)?;
    let t = Instant::now();
    while (ctx.metator_state()?["keyboard"][field] == true) != before {
        if t.elapsed() > S(5) {
            return violation(format!("keyboard.{field} did not come back to {before}"));
        }
        sleep(20);
    }
    ctx.did(format!("{field} toggled and back"));
    match problem {
        Some(p) => violation(p),
        None => Ok(()),
    }
}

/// A quick window in the strip: opened next to the focused column and
/// closed again with nothing else done; the view goes back exactly (the
/// column it came from focused, at the same place).
fn quick_window(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    let met = ctx.metator_state()?;
    if met["mode"] != "scrolling" {
        if ctx.looping {
            ctx.metator(&["action", "set-mode", "scrolling"])?;
            sleep(800);
        } else {
            return skip("not scrolling mode");
        }
    }
    if ctx.looping {
        while stubs_alive(ctx) < 4 {
            open_stub(ctx, rng, true)?;
        }
        if rng.chance(0.5) {
            ctx.metator(&["action", "focus-column-first"])?;
        }
    }
    let _ = ctx.settle(S(10));
    let met = ctx.metator_state()?;
    if met["focus"].is_null()
        || met["focus"]["floating"] == true
        || met["focus"]["fullscreen"] == true
    {
        return skip("no tiled focused window");
    }
    let fid = met["focus"]["window"].as_str().unwrap_or("").to_string();
    let st = ctx.state()?;
    let r0 = arr(&st["windows"])
        .iter()
        .find(|w| w["identifier"] == fid.as_str())
        .map(|w| rect(&w["rect"]));
    // A plain stub: a new column next to the focused one.
    ctx.next_id += 1;
    let app = format!("q{}", ctx.next_id);
    let stub = ctx.bin.stub_client.clone();
    let mut c = ctx.env.command(&stub);
    c.args(["--window", &format!("{app}={}", rng.color())]);
    ctx.spawn("stub", c, Some(app.clone()), None, false)?;
    let a = app.clone();
    ctx.wait(&format!("{app} shown"), S(20), move |s| {
        window(s, &a).is_some_and(|w| w["mapped"] == true && w["focused"] == true)
    })?;
    if rng.chance(0.5) {
        let _ = ctx.settle(S(5));
    }
    let before = ctx.state()?;
    ctx.chord(&[LEFTMETA], Q)?;
    wait_window_gone(ctx, &app, &before)?;
    let _ = ctx.settle(S(10));
    let met = ctx.metator_state()?;
    let st = ctx.state()?;
    let r1 = arr(&st["windows"])
        .iter()
        .find(|w| w["identifier"] == fid.as_str())
        .map(|w| rect(&w["rect"]));
    ctx.did(format!(
        "{app} opened and closed; {fid} at {r0:?} then {r1:?}, focus {}",
        met["focus"]["window"]
    ));
    if met["focus"]["window"] != fid.as_str() {
        return violation(format!(
            "after a quick window, the focus is {} not {fid}, the window it came from",
            met["focus"]["window"]
        ));
    }
    if let (Some(a), Some(b)) = (r0, r1)
        && ((a[0] - b[0]).abs() > 2 || (a[1] - b[1]).abs() > 2)
    {
        return violation(format!(
            "after a quick window, {fid} is at {b:?}, was at {a:?} (the view did not go back)"
        ));
    }
    Ok(())
}

/// The pointer still: the soak's stub under it (nothing of the shell over
/// it) must have had the pointer enter last, without any motion, after
/// windows came and went (limen re-picks the pointer's focus).
pub fn pointer_focus_check(ctx: &mut Ctx) -> R<()> {
    let st = ctx.state()?;
    if st["settled"] != true || st["lock"]["locked"] == true || visible_shells(&st) > 0 {
        return Ok(());
    }
    let p = &st["pointer"];
    let (px, py) = (p[0].as_f64().unwrap_or(-1.0), p[1].as_f64().unwrap_or(-1.0));
    let inside = |r: [i32; 4], m: f64| {
        px >= f64::from(r[0]) + m
            && px < f64::from(r[0] + r[2]) - m
            && py >= f64::from(r[1]) + m
            && py < f64::from(r[1] + r[3]) - m
    };
    let over_shell = arr(&st["layers"]).iter().any(|l| {
        l["mapped"] == true
            && l["namespace"]
                .as_str()
                .is_some_and(|n| !n.starts_with("victi-wallpaper"))
            && inside(rect(&l["rect"]), -1.0)
    });
    if over_shell {
        return Ok(());
    }
    let under = arr(&st["windows"])
        .iter()
        .filter(|w| w["mapped"] == true && w["visible"] == true)
        .filter(|w| {
            let r = rect(&w["rect"]);
            inside(r, -30.0)
        })
        .max_by_key(|w| w["stack"].as_i64().unwrap_or(-1));
    let Some(w) = under else { return Ok(()) };
    let r = rect(&w["rect"]);
    if !inside(r, 6.0) {
        return Ok(()); // near an edge: the frame's, not the window's
    }
    let app = w["app_id"].as_str().unwrap_or("").to_string();
    // Only a plain stub of the soak's (no popup, no subsurface).
    if !ctx.plain_colours.contains_key(&app) {
        return Ok(());
    }
    let Some(i) = ctx.client_of(&app) else {
        return Ok(());
    };
    let log = ctx.clients[i].log.clone();
    sleep(300);
    let text = fs::read_to_string(&log).unwrap_or_default();
    let last = text
        .lines()
        .rev()
        .find(|l| l.starts_with("pointer-enter ") || l.starts_with("pointer-leave "))
        .unwrap_or("")
        .to_string();
    if !last.starts_with("pointer-enter") {
        return violation(format!(
            "the pointer rests on {app} at {px:.0},{py:.0} (its window {r:?}) but its last pointer event is {last:?}: the pointer's focus was not picked again without motion"
        ));
    }
    Ok(())
}

/// A selection there (a copy, its program gone: the shell keeps it), then
/// the launcher opened by Super+D and closed: the scene host gets the
/// keyboard and with it the selection's offer each time (for counting the
/// host's `wl_data_offer` objects over a loop).
fn offer_probe(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    if !ctx.caps.wl_clipboard {
        return skip("no wl-clipboard");
    }
    if rng.chance(0.5) || ctx.step == 1 {
        let mut c = ctx.env.command("wl-copy");
        c.arg(format!("probe {}", ctx.step));
        let r = crate::env::run(&ctx.env, c, S(10));
        ctx.did(format!("wl-copy: {}", if r.ok { "ok" } else { "failed" }));
    }
    ctx.chord(&[LEFTMETA], D)?;
    ctx.wait("the launcher with the keyboard", S(15), |s| {
        layer_named(s, "victi-launcher").is_some_and(|l| l["keyboard_interactivity"] == "exclusive")
    })?;
    sleep(200);
    ctx.key(ESC)?;
    ctx.wait("the launcher gone", S(5), |s| {
        layer_named(s, "victi-launcher").is_none()
    })?;
    let st = ctx.state()?;
    let offers: u64 = arr(&st["clients"])
        .iter()
        .flat_map(|c| arr(&c["interfaces"]).iter())
        .filter(|i| i[0] == "wl_data_offer")
        .filter_map(|i| i[1].as_u64())
        .sum();
    ctx.latency("wl_data_offer-objects", offers as f64);
    ctx.did(format!("{offers} wl_data_offer objects in limen"));
    Ok(())
}

// ---------------------------------------------------------------- night light, pixel grid, restarts under menus, copies under outputs

/// The night light as the supervisor says it: on or off.
fn night_on(ctx: &mut Ctx) -> R<(bool, String)> {
    let s = ctx.shell_msg(&["night-light", "status"])?;
    Ok((s.contains("night light: on"), s.trim().replace('\n', " | ")))
}

/// limen's gamma controls: (output, holds a ramp).
fn ramps(st: &Value) -> Vec<(String, bool)> {
    arr(&st["gamma"])
        .iter()
        .filter_map(|g| Some((g["output"].as_str()?.to_string(), g["ramp"] == true)))
        .collect()
}

/// How often the supervisor's night-light thread was switched to so far
/// (voluntary and involuntary), or None without one.
fn night_thread_switches(ctx: &Ctx) -> Option<u64> {
    let pid = ctx.part_pid("victi-shell")?;
    let tasks = fs::read_dir(format!("/proc/{pid}/task")).ok()?;
    for t in tasks.flatten() {
        let comm = fs::read_to_string(t.path().join("comm")).unwrap_or_default();
        if comm.trim() != "night-light" {
            continue;
        }
        let status = fs::read_to_string(t.path().join("status")).ok()?;
        let n: u64 = status
            .lines()
            .filter(|l| l.contains("ctxt_switches"))
            .filter_map(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())
            .sum();
        return Some(n);
    }
    None
}

/// One thing done to the outputs (or the shell) around a night-light
/// order, not waited for: what it was.
fn night_disturb(ctx: &mut Ctx, rng: &mut Rng) -> R<String> {
    let st = ctx.state()?;
    let names = output_names(&st);
    let soak: Vec<String> = names
        .iter()
        .filter(|n| n.starts_with("SOAK-"))
        .cloned()
        .collect();
    Ok(match rng.below(8) {
        0 | 1 if names.len() < 3 => {
            ctx.outputs_added += 1;
            let name = format!("SOAK-{}", ctx.outputs_added);
            let spec = output_spec(ctx, rng, &name, Some(layout_right(&st)));
            ctx.debug(&format!("output-add {spec}"))?;
            format!("output-add {spec}")
        }
        0..=2 if !soak.is_empty() && names.len() > 1 => {
            let name = rng.pick(&soak).clone();
            ctx.debug(&format!("output-remove {name}"))?;
            format!("output-remove {name}")
        }
        3 => {
            let name = rng.pick(&names).clone();
            let x = arr(&st["outputs"])
                .iter()
                .find(|o| o["name"] == name.as_str())
                .map(|o| o["rect"][0].as_i64().unwrap_or(0));
            let spec = output_spec(ctx, rng, &name, x);
            let spec = spec.split(':').next().unwrap_or("1280x720").to_string()
                + &format!(":transform={}", rng.pick(TRANSFORMS));
            ctx.debug(&format!("output-set {name} {spec}"))?;
            format!("output-set {name} {spec}")
        }
        4 => {
            let name = rng.pick(&names).clone();
            ctx.debug(&format!("power off {name}"))?;
            format!("power off {name}")
        }
        5 => {
            // An edit of shell.toml hands the night light back to the file.
            let on = rng.chance(0.5);
            let k = rng.range(25, 55) * 100;
            let text = format!(
                "version = 1\n[dock]\npinned = [\"soakdock-a\", \"soakdock-b\"]\n[lock]\nmonitors_off_after = {}\n[night_light]\nenabled = {on}\nschedule = \"manual\"\ntemperature = {k}\n",
                ctx.monitors_off
            );
            ctx.write_config("shell.toml", &text)
                .map_err(|e| Fail::Skip(format!("writing shell.toml: {e}")))?;
            format!("shell.toml [night_light] enabled = {on}, {k} K")
        }
        _ => "nothing".to_string(),
    })
}

/// The night light (the supervisor's gamma thread, `msg night-light`):
/// on, off or toggled by hand, just before or just after something done to
/// the outputs (one plugged in or removed, another size, scale or turn,
/// one powered off) or an edit of `[night_light]`, not waited for. Within
/// 15 s the supervisor's word and limen's controls must agree: on, a ramp
/// on every output; off, none held. Toggle and on/off must have done what
/// they say (unless an edit came after them); a light that holds must not
/// wake its thread; what an output shows (`screenshot-displayed`) is its
/// frame through the ramp, and plain screenshots are not tinted.
fn night_light(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    let _ = wake_if_dark(ctx);
    let (was_on, _) = night_on(ctx)?;
    let order = *rng.pick(&["on", "off", "toggle", "toggle"]);
    let first = rng.chance(0.5);
    let mut done = Vec::new();
    let mut edited = false;
    if first {
        let d = night_disturb(ctx, rng)?;
        edited |= d.starts_with("shell.toml");
        done.push(d);
    }
    let t = Instant::now();
    let reply = ctx.shell_msg(&["night-light", order])?;
    ctx.latency("night-light-order", t.elapsed().as_secs_f64() * 1000.0);
    done.push(format!(
        "night-light {order}: {}",
        reply.trim().replace('\n', " | ")
    ));
    if !first {
        if rng.chance(0.3) {
            sleep(rng.range(0, 400) as u64);
        }
        let d = night_disturb(ctx, rng)?;
        edited |= d.starts_with("shell.toml");
        done.push(d);
    }
    ctx.did(done.join("; "));
    // Wake what was powered off, after a moment dark.
    sleep(rng.range(100, 1200) as u64);
    let st = ctx.state()?;
    if !all_on(&st) {
        for n in output_names(&st) {
            let _ = ctx.debug(&format!("power on {n}"));
        }
    }
    let _ = wait_outputs_agree(ctx, "around a night-light order");
    // The supervisor's word and limen's controls agree.
    let t = Instant::now();
    let (on, status, st) = loop {
        let (on, status) = night_on(ctx)?;
        let st = ctx.state()?;
        let outs = output_names(&st);
        let r = ramps(&st);
        let agree = if on {
            outs.iter()
                .all(|o| r.iter().any(|(n, ramp)| n == o && *ramp))
        } else {
            r.iter().all(|(_, ramp)| !ramp)
        };
        if agree {
            ctx.latency("night-light-agree", t.elapsed().as_secs_f64() * 1000.0);
            break (on, status, st);
        }
        if t.elapsed() > S(15) {
            return violation(format!(
                "night light: 15 s after {:?} the supervisor says {status:?} but limen holds {r:?} on outputs {outs:?}",
                done
            ));
        }
        sleep(200);
    };
    if !edited {
        let want = match order {
            "on" => Some(true),
            "off" => Some(false),
            _ => Some(!was_on),
        };
        // An edit before the order hands back to the file, then the order wins.
        if let Some(w) = want
            && w != on
        {
            return violation(format!(
                "night light: `{order}` (it was {}) left it {} ({status})",
                if was_on { "on" } else { "off" },
                if on { "on" } else { "off" }
            ));
        }
    }
    // Holding: the thread sleeps.
    if let Some(a) = night_thread_switches(ctx) {
        sleep(3000);
        if let Some(b) = night_thread_switches(ctx) {
            let woke = b.saturating_sub(a);
            ctx.latency("night-light-wakes-3s", woke as f64);
            if woke > 3 && !status.contains("fading") {
                return violation(format!(
                    "night light: its thread woke {woke} times in 3 s while holding ({status})"
                ));
            }
        }
    } else {
        return violation("the supervisor has no night-light thread");
    }
    // What the first output shows, now and then.
    if rng.chance(0.3) {
        let _ = ctx.settle(S(10));
        let out = output_names(&st).first().cloned().unwrap_or_default();
        let shot = |ctx: &mut Ctx, displayed: bool| -> R<Option<[f64; 3]>> {
            let path = ctx.env.scratch.join(format!(
                "n-{}-{}.png",
                ctx.step,
                if displayed { "shown" } else { "frame" }
            ));
            let req = if displayed {
                "screenshot-displayed"
            } else {
                "screenshot"
            };
            ctx.debug(&format!("{req} {} {out}", path.display()))?;
            let m = mean_rgb(&path);
            let _ = fs::remove_file(&path);
            Ok(m)
        };
        let frame = shot(ctx, false)?;
        let shown = shot(ctx, true)?;
        if let (Some(f), Some(s)) = (frame, shown) {
            ctx.did(format!("{out}: frame {f:.0?}, shown {s:.0?}"));
            let dmax: f64 = (0..3).map(|k| (f[k] - s[k]).abs()).fold(0.0, f64::max);
            if !on && dmax > 2.0 {
                return violation(format!(
                    "night light off but {out} shows {s:.0?} for its frame {f:.0?}"
                ));
            }
            if on && f[2] > 40.0 && s[2] > f[2] - 2.0 {
                return violation(format!(
                    "night light on but {out} shows its frame untinted ({f:.0?} → {s:.0?}, {status})"
                ));
            }
        }
    }
    Ok(())
}

/// Tiles on whole physical pixels (metator, protocol revision 6, I-G14):
/// the focused output given a fractional scale (1.1, 1.25, 1.5, 1.75)
/// sometimes, two to six plain stub windows tiled, a layout and some
/// column and window sizes changed; once settled, every edge of a tiled
/// window's box (frame included) that is not an edge of its output or of
/// the output's usable area lies on the output's grid of whole physical
/// pixels: `(x - output.x) × scale` is whole, the scale as limen keeps it;
/// not on an axis where a tile is shorter than three grid steps (metator
/// rounds that axis as at an integer scale, I-G14's exception).
fn scale_tiling(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    let met = ctx.metator_state()?;
    if met["mode"] == "stacking" {
        // Tiled: scrolling or tiling, either lays tiles on the grid.
        ctx.metator(&[
            "action",
            "set-mode",
            if rng.chance(0.5) {
                "scrolling"
            } else {
                "tiling"
            },
        ])?;
        ctx.did("a tiled mode");
    }
    let st = ctx.state()?;
    let focused = arr(&met["outputs"])
        .iter()
        .find(|o| o["focused"] == true)
        .and_then(|o| o["name"].as_str())
        .unwrap_or("HEADLESS-1")
        .to_string();
    let scale_of = |st: &Value, name: &str| {
        arr(&st["outputs"])
            .iter()
            .find(|o| o["name"] == name)
            .and_then(|o| o["scale"].as_f64())
            .unwrap_or(1.0)
    };
    let s = scale_of(&st, &focused);
    if (s.fract() == 0.0 && ctx.looping) || rng.chance(0.3) {
        let x = arr(&st["outputs"])
            .iter()
            .find(|o| o["name"] == focused.as_str())
            .map(|o| o["rect"][0].as_i64().unwrap_or(0))
            .unwrap_or(0);
        let spec = format!(
            "{}@{}+{x}+0:transform={}",
            rng.pick(&["1280x720", "1600x900", "1920x1080", "1366x768", "1024x768"]),
            rng.pick(&["1.1", "1.25", "1.5", "1.75", "1.1", "1.25"]),
            rng.pick(&["normal", "normal", "normal", "90"])
        );
        ctx.debug(&format!("output-set {focused} {spec}"))?;
        ctx.did(format!("output-set {focused} {spec}"));
        wait_outputs_agree(ctx, "after a new scale")?;
    }
    // Plain windows on the focused output's shown workspace.
    let want = rng.range(2, 6) as usize;
    let shown_here = |met: &Value| {
        arr(&met["windows"])
            .iter()
            .filter(|w| w["visible"] == true && w["output"] == focused.as_str())
            .count()
    };
    let mut opened = 0;
    while shown_here(&ctx.metator_state()?) < want && opened < 6 && stubs_alive(ctx) < 20 {
        ctx.next_id += 1;
        let app_id = format!("s{}", ctx.next_id);
        let colour = rng.color();
        ctx.plain_colours.insert(app_id.clone(), colour.clone());
        let stub = ctx.bin.stub_client.clone();
        let mut c = ctx.env.command(&stub);
        c.args(["--window", &format!("{app_id}={colour}")]);
        ctx.spawn("stub", c, Some(app_id.clone()), None, false)?;
        let a = app_id.clone();
        ctx.wait(&format!("{app_id} shown"), S(30), move |st| {
            window(st, &a).is_some_and(|w| w["mapped"] == true)
        })?;
        opened += 1;
    }
    let mut acts = Vec::new();
    if rng.chance(0.6) {
        let l = *rng.pick(&[
            "columns",
            "master-stack",
            "grid",
            "spiral",
            "dwindle",
            "columns",
        ]);
        ctx.metator(&["action", "set-layout", l])?;
        acts.push(format!("set-layout {l}"));
    }
    for _ in 0..rng.range(0, 4) {
        let a = *rng.pick(&[
            "set-column-width +10%",
            "set-column-width -10%",
            "set-column-width 50%",
            "set-window-height +10%",
            "set-window-height -10%",
            "cycle-column-width",
            "consume-into-column-left",
            "expel-from-column",
            "swap-left",
            "swap-right",
            "focus-left",
            "focus-right",
            "increase-masters",
            "rotate-layout",
            "centre-column",
        ]);
        let args: Vec<&str> = std::iter::once("action").chain(a.split(' ')).collect();
        ctx.metator(&args)?;
        acts.push(a.to_string());
    }
    ctx.did(format!("{opened} opened; {}", acts.join(", ")));
    if !ctx.settle(S(20))? {
        return violation("not settled 20 s after the tiling changes");
    }
    sleep(300);
    let st = ctx.state()?;
    let met = ctx.metator_state()?;
    let mut bad = Vec::new();
    let mut checked = 0;
    for o in arr(&met["outputs"]) {
        let name = o["name"].as_str().unwrap_or("");
        let s120 = (scale_of(&st, name) * 120.0).round() as i64;
        if s120 % 120 == 0 {
            continue;
        }
        let r = rect(&o["rect"]);
        let u = rect(&o["usable_area"]);
        let tiled: Vec<&Value> = arr(&met["windows"])
            .iter()
            .filter(|w| {
                w["output"] == name
                    && w["visible"] == true
                    && w["tiled"] == true
                    && w["maximized"] != true
                    && w["fullscreen"] != true
                    && w["rect"].is_array()
            })
            .collect();
        // A maximized or full-screen window of a layout fills the area as
        // limen gives it, and in scrolling columns its whole strip is left
        // off the grid (I-G14's exception): such a workspace is not judged.
        if arr(&met["windows"]).iter().any(|w| {
            w["output"] == name
                && w["visible"] == true
                && w["tiled"] == true
                && (w["maximized"] == true || w["fullscreen"] == true)
        }) {
            continue;
        }
        // Only plain stubs: no size of their own, no minimum (I-G13 wins).
        if tiled.iter().any(|w| {
            !w["app_id"]
                .as_str()
                .is_some_and(|a| ctx.plain_colours.contains_key(a))
        }) {
            continue;
        }
        // metator's own exception (`grid::TINY_STEPS`): an axis where a
        // tile is shorter than three grid steps is rounded as at an integer
        // scale for the whole layout.
        let step = 120 / gcd(s120, 120);
        let tiny = |i: usize| {
            tiled
                .iter()
                .any(|w| i64::from(rect(&w["rect"])[i]) < 3 * step)
        };
        let (tiny_x, tiny_y) = (tiny(2), tiny(3));
        for w in tiled {
            checked += 1;
            let [x, y, ww, hh] = rect(&w["rect"]);
            let xs: &[(i32, &str)] = if tiny_x {
                &[]
            } else {
                &[(x, "left"), (x + ww, "right")]
            };
            let ys: &[(i32, &str)] = if tiny_y {
                &[]
            } else {
                &[(y, "top"), (y + hh, "bottom")]
            };
            for &(v, side) in xs {
                if [r[0], r[0] + r[2], u[0], u[0] + u[2]].contains(&v) {
                    continue;
                }
                if (i64::from(v - r[0]) * s120) % 120 != 0 {
                    bad.push(format!(
                        "{} {side} edge at x {v} on {name} (x {}, scale {}/120)",
                        w["app_id"].as_str().unwrap_or("?"),
                        r[0],
                        s120
                    ));
                }
            }
            for &(v, side) in ys {
                if [r[1], r[1] + r[3], u[1], u[1] + u[3]].contains(&v) {
                    continue;
                }
                if (i64::from(v - r[1]) * s120) % 120 != 0 {
                    bad.push(format!(
                        "{} {side} edge at y {v} on {name} (y {}, scale {}/120)",
                        w["app_id"].as_str().unwrap_or("?"),
                        r[1],
                        s120
                    ));
                }
            }
        }
    }
    ctx.latency("grid-windows-checked", checked as f64);
    if !bad.is_empty() {
        let path = ctx
            .out
            .join("violations")
            .join(format!("step-{}-grid-metator.json", ctx.step));
        let _ = fs::create_dir_all(path.parent().unwrap_or(ctx.out.as_path()));
        let _ = fs::write(
            &path,
            serde_json::to_string_pretty(&met).unwrap_or_default(),
        );
        let lpath = ctx
            .out
            .join("violations")
            .join(format!("step-{}-grid-limen.json", ctx.step));
        let _ = fs::write(
            &lpath,
            serde_json::to_string_pretty(&st).unwrap_or_default(),
        );
        return violation(format!(
            "tiles off the pixel grid (I-G14) after {:?}: {}",
            acts,
            bad.join("; ")
        ));
    }
    if checked == 0 {
        return skip("no tiled plain window on a fractional output to check");
    }
    Ok(())
}

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 {
        a.abs().max(1)
    } else {
        gcd(b, a % b)
    }
}

/// The dock's Options submenu (a popup in a popup on a layer surface;
/// nested popups are on by default since revision 6) held open while the
/// scenes restart under it: the scene host killed, the supervisor killed,
/// the dock's size changed in shell.toml (its scene starts again from a new
/// copy), or its output given another scale. Afterwards a dock on every
/// output within 40 s, no popup grab without a popup and none holding the
/// keyboard, and the new dock's menu and submenu open and close again.
fn dock_restart(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    ctx.settle(S(10))?;
    let st = ctx.state()?;
    let Some((output, scene, rect0)) = docks(&st).into_iter().next() else {
        return skip("no dock shown");
    };
    open_submenu(ctx, &scene, rect0, "before")?;
    // VICTI_SOAK_DOCK_RESTART=0..3 keeps to one kind (a loop that isolates it).
    let how = std::env::var("VICTI_SOAK_DOCK_RESTART")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|v| *v < 4)
        .unwrap_or_else(|| rng.below(4));
    let what = match how {
        0 => {
            let procs = crate::monitor::discover(&ctx.runtime, &[], &[]);
            let Some(p) = procs.iter().find(|p| p.role == "scaena:victi-host") else {
                return violation("no scene host scaena:victi-host");
            };
            let pid = p.pid;
            old_enough(ctx, proc_age(pid), "scaena:victi-host")?;
            crate::env::kill_pid(pid, libc::SIGKILL);
            format!("scaena:victi-host {pid} killed")
        }
        1 => {
            let Some(pid) = ctx.part_pid("victi-shell") else {
                return violation("no victi-shell running");
            };
            old_enough(ctx, part_age(ctx, "victi-shell"), "the supervisor")?;
            ctx.killed("victi-shell");
            let sig = if rng.chance(0.6) {
                libc::SIGKILL
            } else {
                libc::SIGTERM
            };
            crate::env::kill_pid(pid, sig);
            format!("victi-shell {pid} killed ({sig})")
        }
        2 => {
            let text = format!(
                "version = 2\n[dock]\npinned = [\"soakdock-a\", \"soakdock-b\"]\nicon_size = {}\nmagnification = {:.1}\n[lock]\nmonitors_off_after = {}\n",
                rng.pick(&["32", "40", "48", "56", "64"]),
                rng.pick(&[1.0, 1.2, 1.4, 1.6, 2.0]),
                ctx.monitors_off
            );
            ctx.write_config("shell.toml", &text)
                .map_err(|e| Fail::Skip(format!("writing shell.toml: {e}")))?;
            format!("shell.toml rewritten: {}", text.replace('\n', " "))
        }
        _ => {
            let x = arr(&st["outputs"])
                .iter()
                .find(|o| o["name"] == output.as_str())
                .map(|o| o["rect"][0].as_i64().unwrap_or(0))
                .unwrap_or(0);
            let spec = format!(
                "{}@{}+{x}+0",
                rng.pick(&["1280x720", "1600x900", "1024x768"]),
                rng.pick(&["1", "1.1", "1.25", "1.5", "1.75", "2"])
            );
            ctx.debug(&format!("output-set {output} {spec}"))?;
            format!("output-set {output} {spec}")
        }
    };
    ctx.did(format!("with the submenu open: {what}"));
    let t = Instant::now();
    if how == 1 {
        // The supervisor's successor first.
        sleep(500);
    }
    // A dock on every output again (a new one where its scene restarted).
    let (_, ms) = ctx.wait("a dock on every output again", S(40), |s| {
        let outs = output_names(s);
        let d = docks(s);
        outs.iter().all(|o| d.iter().any(|(n, _, _)| n == o))
    })?;
    ctx.latency("dock-back-after-restart", ms);
    // The menus may go with what restarted, or be kept (an output's new
    // scale keeps the scene): no grab left, or the menu still open with a
    // grab that has its popup. Kept menus must close with Escape.
    let sc = scene.clone();
    let waited = ctx.wait("no popup grab left, or the menu kept", S(10), |s| {
        s["keyboard"]["grab_consistent"] != false && s["keyboard"]["popup"] != true
    });
    let kept = match waited {
        Ok((_, ms)) => {
            ctx.latency("grab-gone-after-restart", ms);
            false
        }
        Err(Fail::Violation(m)) => {
            if ctx.get(&sc, "menu_open") != "true" {
                return dock_grab_violation(ctx, &sc, &format!("{m} after {what}"));
            }
            true
        }
        Err(e) => return Err(e),
    };
    if kept {
        ctx.did(format!(
            "the menu kept after {what} (sub_shown {:?}); Escape twice",
            ctx.get(&sc, "sub_shown")
        ));
        ctx.key(ESC)?;
        sleep(300);
        ctx.key(ESC)?;
        let t = Instant::now();
        loop {
            let st = ctx.state()?;
            if ctx.get(&sc, "menu_open") != "true" && st["keyboard"]["popup"] != true {
                ctx.latency("kept-menu-closed", t.elapsed().as_secs_f64() * 1000.0);
                break;
            }
            if t.elapsed() > S(5) {
                return dock_grab_violation(
                    ctx,
                    &sc,
                    &format!(
                        "the dock's menu, kept open after {what}, did not close with two Escapes in 5 s (limen keyboard {})",
                        st["keyboard"]
                    ),
                );
            }
            sleep(150);
        }
    }
    if how == 1 {
        shell_whole(
            ctx,
            "after the supervisor was killed under the dock's submenu",
        )?;
    }
    sleep(1000);
    let st = ctx.state()?;
    let Some((_, scene, rect0)) = docks(&st).into_iter().find(|(o, _, _)| *o == output) else {
        return Ok(()); // its output went (a rescale keeps it; nothing else removes it)
    };
    // Its scene answering again, up or down at the edge.
    loop {
        if zone_labelled(ctx, &scene, "Dock").is_some()
            || zone_labelled(ctx, &scene, "Show the dock").is_some()
        {
            ctx.latency(
                "dock-answers-after-restart",
                t.elapsed().as_secs_f64() * 1000.0,
            );
            break;
        }
        if t.elapsed() > S(40) {
            return violation(format!(
                "{scene}: its scene did not answer with a dock or its edge 40 s after {what}"
            ));
        }
        sleep(250);
    }
    let st = ctx.state()?;
    let rect0 = docks(&st)
        .into_iter()
        .find(|(o, _, _)| *o == output)
        .map_or(rect0, |d| d.2);
    if let Err(e) = open_submenu(ctx, &scene, rect0, "after") {
        let _ = ctx.key(ESC);
        let _ = ctx.key(ESC);
        return Err(e);
    }
    ctx.key(ESC)?;
    sleep(200);
    ctx.key(ESC)?;
    let t = Instant::now();
    while ctx.get(&scene, "menu_open") == "true" {
        if t.elapsed() > S(5) {
            return violation(format!(
                "{scene}: the menu still open 5 s after two Escapes (after {what})"
            ));
        }
        sleep(100);
    }
    let st = ctx.state()?;
    if st["keyboard"]["grab_consistent"] == false {
        return violation(format!(
            "a popup grab without its popup after the dock's menu closed (after {what})"
        ));
    }
    Ok(())
}

/// A popup grab that stays: what the dock thinks, its parts and a picture.
fn dock_grab_violation(ctx: &mut Ctx, scene: &str, m: &str) -> R<()> {
    let facts: Vec<String> = ["menu_open", "sub_shown", "summoned", "dock.overlay"]
        .iter()
        .map(|v| format!("{v} {:?}", ctx.get(scene, v)))
        .collect();
    let shot = ctx
        .out
        .join("violations")
        .join(format!("step-{}-dock-grab.png", ctx.step));
    let _ = ctx.debug(&format!("screenshot-layout {}", shot.display()));
    let parts: Vec<String> = ctx
        .describe(scene)
        .iter()
        .map(|p| p["name"].as_str().unwrap_or("?").to_string())
        .collect();
    violation(format!(
        "{m}: the dock says {}; its parts {parts:?}",
        facts.join(", ")
    ))
}

/// The dock's menu of its first program item, and the Options submenu in it.
fn open_submenu(ctx: &mut Ctx, scene: &str, rect0: [i32; 4], when: &str) -> R<()> {
    let t = Instant::now();
    let name = loop {
        dock_summon(ctx, scene, rect0)?;
        let items = dock_items(ctx, scene);
        if let Some((l, _)) = items
            .iter()
            .find(|(l, _)| l != "Applications" && !l.is_empty())
        {
            break l.split(',').next().unwrap_or("").trim().to_string();
        }
        if t.elapsed() > S(10) {
            // The walk's settings can keep nothing in the dock, and no
            // program may run on this output.
            if when == "before" {
                return skip(format!("{scene}: no program item in 10 s"));
            }
            return violation(format!("{scene} ({when}): no program item in 10 s"));
        }
        sleep(300);
    };
    let Some((_, _, label, _)) = dock_aim(ctx, scene, rect0, &name)? else {
        return skip(format!("{name} left the dock meanwhile"));
    };
    let t = Instant::now();
    ctx.button(BTN_RIGHT, true)?;
    sleep(30);
    ctx.button(BTN_RIGHT, false)?;
    let rows = loop {
        let rows = dock_menu_rows(ctx, scene);
        if ctx.get(scene, "menu_open") == "true" && rows.iter().any(|(l, _, _)| l == "Options") {
            ctx.latency("dock-menu-open", t.elapsed().as_secs_f64() * 1000.0);
            break rows;
        }
        if t.elapsed() > S(5) {
            return violation(format!(
                "{scene} ({when}): a right press on {label:?} opened no menu in 5 s"
            ));
        }
        sleep(100);
    };
    sleep(300);
    let rows = {
        let again = dock_menu_rows(ctx, scene);
        if again.is_empty() { rows } else { again }
    };
    if when == "before" && std::env::var_os("VICTI_SOAK_DOCK_NO_SUBMENU").is_some() {
        ctx.did(format!("{scene}: {label:?} menu open, no submenu ({when})"));
        return Ok(());
    }
    let Some((_, rb, part)) = rows.iter().find(|r| r.0 == "Options").cloned() else {
        return violation(format!("{scene} ({when}): the menu has no Options row"));
    };
    let (x, y) = centre_of(rb, dock_menu_origin(ctx, scene, rect0, &part));
    ctx.pointer(x, y)?;
    let t = Instant::now();
    loop {
        if ctx.get(scene, "sub_shown") == "true" {
            ctx.latency("dock-submenu", t.elapsed().as_secs_f64() * 1000.0);
            break;
        }
        if t.elapsed() > S(3) {
            let _ = ctx.key(ESC);
            return violation(format!(
                "{scene} ({when}): the Options submenu did not open with the pointer on its row"
            ));
        }
        sleep(50);
    }
    ctx.did(format!(
        "{scene}: {label:?} menu and its Options submenu open ({when})"
    ));
    Ok(())
}

/// Copies while outputs come and go: an output added or removed (not
/// waited for), sometimes the launcher opened (a scene of the host takes
/// the keyboard, and with it the selection), a copy and its pastes
/// (`clipboard`), the output change undone; the scene host's
/// `wl_data_offer` objects in limen afterwards (`host-data-offers`).
fn clip_output(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    if !ctx.caps.wl_clipboard {
        return skip("no wl-clipboard");
    }
    let st = ctx.state()?;
    let names = output_names(&st);
    let soak: Vec<String> = names
        .iter()
        .filter(|n| n.starts_with("SOAK-"))
        .cloned()
        .collect();
    let mut undo = None;
    // Never the last output: with none, nothing is shown (the walk's
    // `output` class keeps one too).
    if soak.is_empty() || names.len() < 2 || (names.len() < 3 && rng.chance(0.6)) {
        ctx.outputs_added += 1;
        let name = format!("SOAK-{}", ctx.outputs_added);
        let spec = output_spec(ctx, rng, &name, Some(layout_right(&st)));
        ctx.debug(&format!("output-add {spec}"))?;
        ctx.did(format!("output-add {spec}"));
        if rng.chance(0.5) {
            undo = Some(name);
        }
    } else {
        let name = rng.pick(&soak).clone();
        ctx.debug(&format!("output-remove {name}"))?;
        ctx.did(format!("output-remove {name}"));
    }
    let launcher = rng.chance(0.4);
    if launcher {
        ctx.chord(&[LEFTMETA], D)?;
        ctx.did("Super+D");
    }
    let r = clipboard(ctx, rng);
    if launcher {
        let _ = ctx.wait("the launcher up", S(10), |s| {
            layer_named(s, "victi-launcher").is_some()
        });
        ctx.key(ESC)?;
        ctx.wait("the launcher gone", S(10), |s| {
            layer_named(s, "victi-launcher").is_none()
        })?;
    }
    if let Some(name) = undo {
        ctx.debug(&format!("output-remove {name}"))?;
        ctx.did(format!("output-remove {name}"));
    }
    wait_outputs_agree(ctx, "after the copies under output changes")?;
    let st = ctx.state()?;
    let host_pids: Vec<i64> = crate::monitor::discover(&ctx.runtime, &[], &[])
        .iter()
        .filter(|p| p.role == "scaena:victi-host")
        .map(|p| i64::from(p.pid))
        .collect();
    let offers: u64 = arr(&st["clients"])
        .iter()
        .filter(|c| c["pid"].as_i64().is_some_and(|p| host_pids.contains(&p)))
        .flat_map(|c| arr(&c["interfaces"]).iter())
        .filter(|i| i[0] == "wl_data_offer")
        .filter_map(|i| i[1].as_u64())
        .sum();
    ctx.latency("host-data-offers", offers as f64);
    r
}

/// Every output unplugged, then one plugged in again (a laptop's lid closed
/// with no monitor on, a dock's cable pulled and put back): the windows
/// open before must be metator's again and every mapped window of limen's
/// known to it within 30 s; a new window must show.
fn no_output(ctx: &mut Ctx, rng: &mut Rng) -> R<()> {
    while stubs_alive(ctx) < 3 {
        open_stub(ctx, rng, true)?;
    }
    ctx.settle(S(10))?;
    let ids = |met: &Value| -> Vec<String> {
        arr(&met["windows"])
            .iter()
            .filter_map(|w| w["id"].as_str().map(String::from))
            .collect()
    };
    let before = ids(&ctx.metator_state()?);
    let st = ctx.state()?;
    for n in output_names(&st) {
        ctx.debug(&format!("output-remove {n}"))?;
    }
    let dark = rng.range(300, 4000) as u64;
    sleep(dark);
    let during = ids(&ctx.metator_state()?).len();
    let spec = output_spec(ctx, rng, "HEADLESS-1", Some(0));
    ctx.debug(&format!("output-add {spec}"))?;
    ctx.did(format!(
        "every output removed; {during} of {} windows known to metator after {dark} ms without one; output-add {spec}",
        before.len()
    ));
    let t = Instant::now();
    loop {
        let met = ctx.metator_state()?;
        let st = ctx.state()?;
        let now = ids(&met);
        let lost: Vec<&String> = before.iter().filter(|w| !now.contains(w)).collect();
        let limen_ids: Vec<String> = arr(&st["windows"])
            .iter()
            .filter(|w| w["mapped"] == true)
            .filter_map(|w| w["identifier"].as_str().map(String::from))
            .collect();
        let unknown: Vec<&String> = limen_ids.iter().filter(|w| !now.contains(w)).collect();
        let homeless = arr(&met["windows"])
            .iter()
            .filter(|w| w["output"].is_null())
            .count();
        if lost.is_empty() && unknown.is_empty() && homeless == 0 && !output_names(&st).is_empty() {
            ctx.latency(
                "windows-back-after-no-output",
                t.elapsed().as_secs_f64() * 1000.0,
            );
            break;
        }
        if t.elapsed() > S(30) {
            return violation(format!(
                "30 s after an output came back from none: metator lost {lost:?}, does not know limen's {unknown:?}, {homeless} without an output"
            ));
        }
        sleep(200);
    }
    wait_outputs_agree(ctx, "after an output came back from none")?;
    open_stub(ctx, rng, true).map(|_| ())
}

/// shell.toml rewritten with one of two fixed texts in turn (the bar's
/// height and the dock's icon size differ, so the bar and the dock start
/// again from new copies each time): the scene host's memory over many
/// rewrites that come back to the same two settings, to tell a cache per
/// setting from a leak per restart.
fn shell_rewrite(ctx: &mut Ctx, _rng: &mut Rng) -> R<()> {
    let (h, icon) = if ctx.step.is_multiple_of(2) {
        (40, 48)
    } else {
        (48, 32)
    };
    let text = format!(
        "version = 2\n[bar]\nheight = {h}\n[dock]\npinned = [\"soakdock-a\", \"soakdock-b\"]\nicon_size = {icon}\n[lock]\nmonitors_off_after = {}\n",
        ctx.monitors_off
    );
    ctx.write_config("shell.toml", &text)
        .map_err(|e| Fail::Skip(format!("writing shell.toml: {e}")))?;
    ctx.did(format!("shell.toml: bar height {h}, dock icons {icon}"));
    sleep(1500);
    ctx.settle(S(20))?;
    // The bar is one surface over its whole output; what it keeps for
    // windows is its islands' height and 8 px either side.
    ctx.wait("the bar at its new height", S(20), move |s| {
        arr(&s["layers"]).iter().any(|l| {
            l["mapped"] == true
                && l["namespace"]
                    .as_str()
                    .is_some_and(|n| n.starts_with("victi-bar"))
                && l["exclusive_zone"] == h + 16
        })
    })
    .map(|_| ())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    /// Two clients of one process (the launcher hands metator and the lock
    /// daemon in, both with its pid) are told apart by their ids.
    #[test]
    fn counters_are_compared_client_by_client() {
        let a = json!({"woke": {"loop": 10, "clients": 4}, "clients": [
            {"id": "c1", "pid": 7, "commits": 100},
            {"id": "c2", "pid": 7, "commits": 5}]});
        let b = json!({"woke": {"loop": 12, "clients": 4, "debug": 1}, "clients": [
            {"id": "c1", "pid": 7, "commits": 100},
            {"id": "c2", "pid": 7, "commits": 9}]});
        let d = super::count_diff(&a, &b);
        assert_eq!(d["woke"], json!({"loop": 2.0, "debug": 1.0}));
        assert_eq!(
            d["clients"],
            json!([{"commits": 4.0, "key": "c2", "pid": 7}])
        );
    }

    #[test]
    fn the_software_renderers_threads_are_known_by_name() {
        for t in ["llvmpipe-3", "gpu device crea", "card"] {
            assert!(super::driver_thread(t), "{t}");
        }
        for t in ["limen", "reload-logic", "logic·victi-no", "render·victi-b"] {
            assert!(!super::driver_thread(t), "{t}");
        }
    }
}
