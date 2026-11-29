//! `victi-rogue REPORT`: a program of the session's user that tries to
//! become what only the launcher's programs may be, for the scenarios.
//! Every attempt and its outcome is written to REPORT, one line each:
//!
//! - `fd N TARGET`: a descriptor it was started with, above standard error
//!   (a program metator starts should have none of the session's);
//! - `wm-socket: absent|refused|CONNECTED`: limen's old window-manager
//!   socket, `$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY-wm`;
//! - `lock-manager: hidden|advertised`, `window-manager: hidden|advertised`:
//!   what limen's registry shows it on `WAYLAND_DISPLAY`;
//! - `lock: finished|LOCKED|no-answer`: a lock asked for with an advertised
//!   lock manager;
//! - `guess NAME: refused|finished|LOCKED|no-answer`: the lock manager bound
//!   by the name of each global limen does not show it (the gaps in the
//!   names), each on a connection of its own;
//! - `done`.
//!
//! It never unlocks anything it locked: a `LOCKED` line is a failure the
//! scenario sees (and limen's state shows).

use std::{
    io::Write,
    os::unix::net::UnixStream,
    path::PathBuf,
    time::{Duration, Instant},
};

use wayland_client::{
    Connection, Dispatch, QueueHandle,
    globals::{GlobalListContents, registry_queue_init},
    protocol::wl_registry::{self, WlRegistry},
};
use wayland_protocols::ext::session_lock::v1::client::{
    ext_session_lock_manager_v1::ExtSessionLockManagerV1,
    ext_session_lock_v1::{self, ExtSessionLockV1},
};

#[derive(Default)]
struct State {
    locked: bool,
    finished: bool,
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WlRegistry, ()> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ExtSessionLockManagerV1, ()> for State {
    fn event(
        _: &mut Self,
        _: &ExtSessionLockManagerV1,
        _: <ExtSessionLockManagerV1 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ExtSessionLockV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ExtSessionLockV1,
        event: ext_session_lock_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            ext_session_lock_v1::Event::Locked => state.locked = true,
            ext_session_lock_v1::Event::Finished => state.finished = true,
            _ => {}
        }
    }
}

/// Asks `manager` for the lock and waits for limen's answer.
fn try_lock(
    conn: &Connection,
    queue: &mut wayland_client::EventQueue<State>,
    manager: &ExtSessionLockManagerV1,
) -> &'static str {
    let mut state = State::default();
    let qh = queue.handle();
    let _lock = manager.lock(&qh, ());
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if queue.roundtrip(&mut state).is_err() {
            return "refused";
        }
        if state.locked {
            return "LOCKED";
        }
        if state.finished {
            return "finished";
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = conn;
    "no-answer"
}

fn main() {
    let report = PathBuf::from(std::env::args().nth(1).expect("usage: victi-rogue REPORT"));
    let mut lines = Vec::new();

    if let Ok(dir) = std::fs::read_dir("/proc/self/fd") {
        let fds: Vec<(i32, PathBuf)> = dir
            .flatten()
            .filter_map(|e| Some((e.file_name().to_str()?.parse().ok()?, e.path())))
            .collect();
        for (fd, path) in fds {
            if let (true, Ok(target)) = (fd > 2, std::fs::read_link(&path)) {
                let target = target.display().to_string();
                // The directory being read.
                if !target.ends_with("/fd") {
                    lines.push(format!("fd {fd} {target}"));
                }
            }
        }
    }

    let runtime = std::env::var("XDG_RUNTIME_DIR").unwrap_or_default();
    let display = std::env::var("WAYLAND_DISPLAY").unwrap_or_default();
    let wm = PathBuf::from(&runtime).join(format!("{display}-wm"));
    lines.push(format!(
        "wm-socket: {}",
        match UnixStream::connect(&wm) {
            Ok(_) => "CONNECTED",
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => "absent",
            Err(_) => "refused",
        }
    ));

    let conn = Connection::connect_to_env().expect("connecting to WAYLAND_DISPLAY");
    let (globals, mut queue) = registry_queue_init::<State>(&conn).expect("the registry");
    let list = globals.contents().clone_list();
    let has = |name: &str| list.iter().any(|g| g.interface == name);
    lines.push(format!(
        "lock-manager: {}",
        if has("ext_session_lock_manager_v1") {
            "advertised"
        } else {
            "hidden"
        }
    ));
    lines.push(format!(
        "window-manager: {}",
        if has("limen_window_manager_v1") {
            "advertised"
        } else {
            "hidden"
        }
    ));
    if has("ext_session_lock_manager_v1") {
        let qh = queue.handle();
        match globals.bind::<ExtSessionLockManagerV1, _, _>(&qh, 1..=1, ()) {
            Ok(manager) => {
                let outcome = try_lock(&conn, &mut queue, &manager);
                lines.push(format!("lock: {outcome}"));
            }
            Err(e) => lines.push(format!("lock: bind failed ({e})")),
        }
    }

    // The globals limen does not show: the gaps in the names.
    let names: Vec<u32> = list.iter().map(|g| g.name).collect();
    let top = names.iter().copied().max().unwrap_or(0);
    for name in (1..=top).filter(|n| !names.contains(n)) {
        let outcome = (|| {
            let conn = Connection::connect_to_env().ok()?;
            let display = conn.display();
            let mut queue = conn.new_event_queue::<State>();
            let qh = queue.handle();
            let registry = display.get_registry(&qh, ());
            let manager: ExtSessionLockManagerV1 = registry.bind(name, 1, &qh, ());
            Some(try_lock(&conn, &mut queue, &manager))
        })()
        .unwrap_or("no connection");
        lines.push(format!("guess {name}: {outcome}"));
    }
    lines.push("done".into());

    let mut f = std::fs::File::create(&report).expect("the report");
    for l in lines {
        writeln!(f, "{l}").unwrap();
    }
}
