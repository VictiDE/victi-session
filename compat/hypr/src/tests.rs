//! Every translation, table by table: metator's state in, Hyprland's words
//! out, compared with samples written from Hyprland's documented output
//! (`hyprctl -j monitors`, `clients`, `workspaces`, `activewindow`,
//! `devices`; the wiki's "IPC" page for the events).

use crate::translate::{
    Desktop, Dispatch, Gaps, Reply, Request, answer, parse_cli, parse_dispatch, parse_wire,
};
use crate::{events, model};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// A metator state as `metator/docs/ipc.md` describes it: two outputs, the
/// second focused; three windows, one urgent; two keyboard layouts.
fn state() -> Value {
    json!({
        "version": 1, "mode": "scrolling", "layout": "columns",
        "outputs": [
            {"name": "DP-1", "focused": false, "primary": true, "pointer": false,
             "rect": [0, 0, 2560, 1440], "usable_area": [0, 48, 2560, 1392],
             "workspaces": [
                {"index": 1, "id": 0, "active": true, "occupied": true, "urgent": false, "focused": false,
                 "windows": 2, "name": null, "window_ids": ["limen-window-3", "limen-window-7"]},
                {"index": 2, "id": 4, "active": false, "occupied": false, "urgent": false, "focused": false,
                 "windows": 0, "name": null, "window_ids": []}]},
            {"name": "HDMI-A-1", "focused": true, "primary": false, "pointer": true,
             "rect": [2560, 0, 1920, 1080], "usable_area": [2560, 0, 1920, 1080],
             "workspaces": [
                {"index": 1, "id": 1, "active": false, "occupied": true, "urgent": true, "focused": false,
                 "windows": 1, "name": "web", "window_ids": ["limen-window-9"]},
                {"index": 2, "id": 2, "active": true, "occupied": false, "urgent": false, "focused": false,
                 "windows": 0, "name": null, "window_ids": []}]}
        ],
        "focus": {"window": "limen-window-7", "app_id": "foot", "title": "~", "output": "DP-1",
                  "workspace": 1, "floating": false, "maximized": false, "fullscreen": false},
        "attention": [{"window": "limen-window-9", "app_id": "firefox", "title": "Mail",
                       "output": "HDMI-A-1", "workspace": 1}],
        "windows": [
            {"id": "limen-window-3", "app_id": "org.gnome.Nautilus", "title": "Home", "output": "DP-1",
             "workspace": 1, "workspace_id": 0, "rect": [8, 56, 1264, 1328], "content": [9, 57, 1262, 1326],
             "visible": true, "focused": false, "tiled": true, "floating": false, "maximized": false,
             "fullscreen": false, "minimized": false, "urgent": false, "always_on_top": false,
             "all_workspaces": false, "snapped": null, "tabbed": false, "scratchpad": false,
             "pid": 400, "focused_at": 5},
            {"id": "limen-window-7", "app_id": "foot", "title": "~", "output": "DP-1",
             "workspace": 1, "workspace_id": 0, "rect": [1288, 56, 1264, 1328], "content": [1288, 56, 1264, 1328],
             "visible": true, "focused": true, "tiled": true, "floating": false, "maximized": false,
             "fullscreen": false, "minimized": false, "urgent": false, "always_on_top": false,
             "all_workspaces": false, "snapped": null, "tabbed": false, "scratchpad": false,
             "pid": 4711, "focused_at": 12},
            {"id": "limen-window-9", "app_id": "firefox", "title": "Mail", "output": "HDMI-A-1",
             "workspace": 1, "workspace_id": 1, "rect": [2568, 8, 1904, 1064], "content": [2568, 8, 1904, 1064],
             "visible": false, "focused": false, "tiled": false, "floating": true, "maximized": false,
             "fullscreen": false, "minimized": false, "urgent": true, "always_on_top": false,
             "all_workspaces": true, "snapped": null, "tabbed": false, "scratchpad": false,
             "pid": 900, "focused_at": 8}
        ],
        "keyboard": {"layouts": ["English (US)", "Russian"], "layout": 1, "name": "Russian",
                     "caps_lock": true, "num_lock": false}
    })
}

/// Hyprland's `monitors -j` for one monitor (0.45, documented fields).
fn hyprland_monitor() -> Value {
    json!({"id": 0, "name": "DP-1", "description": "Dell Inc. DELL U2720Q", "make": "Dell Inc.",
           "model": "DELL U2720Q", "serial": "", "width": 2560, "height": 1440, "refreshRate": 59.95100,
           "x": 0, "y": 0, "activeWorkspace": {"id": 1, "name": "1"},
           "specialWorkspace": {"id": 0, "name": ""}, "reserved": [0, 48, 0, 0], "scale": 1.00,
           "transform": 0, "focused": true, "dpmsStatus": true, "vrr": false, "solitary": "0",
           "activelyTearing": false, "directScanoutTo": "0", "disabled": false,
           "currentFormat": "XRGB8888", "mirrorOf": "none", "availableModes": ["2560x1440@59.95Hz"]})
}

/// Hyprland's `clients -j` entry.
fn hyprland_client() -> Value {
    json!({"address": "0x55d7a3c8e1f0", "mapped": true, "hidden": false, "at": [1288, 56],
           "size": [1264, 1328], "workspace": {"id": 1, "name": "1"}, "floating": false,
           "pseudo": false, "monitor": 0, "class": "foot", "title": "~", "initialClass": "foot",
           "initialTitle": "foot", "pid": 4711, "xwayland": false, "pinned": false,
           "fullscreen": 0, "fullscreenClient": 0, "grouped": [], "tags": [], "swallowing": "0x0",
           "focusHistoryID": 0, "inhibitingIdle": false, "xdgTag": "", "xdgDescription": ""})
}

/// Hyprland's `workspaces -j` entry.
fn hyprland_workspace() -> Value {
    json!({"id": 1, "name": "1", "monitor": "DP-1", "monitorID": 0, "windows": 2,
           "hasfullscreen": false, "lastwindow": "0x55d7a3c8e1f0", "lastwindowtitle": "~",
           "ispersistent": false})
}

fn keys(v: &Value) -> BTreeSet<String> {
    v.as_object().unwrap().keys().cloned().collect()
}

/// A desktop that records what it is asked to do.
#[derive(Default)]
struct Fake {
    state: Value,
    actions: Vec<String>,
    shell: Vec<String>,
    refuse: Option<&'static str>,
    reloaded: bool,
    env: Vec<(String, String)>,
    /// A shell look's programs (`$VICTI_LOOK_DIR/bin`): empty, no look.
    look_bin: Vec<String>,
    gaps: Gaps,
    seen: Option<String>,
    /// Settings files written (and then read in place of the fixed ones).
    files: std::collections::BTreeMap<String, String>,
    /// Where the asker says it was started from (`launched_from`).
    launched: Option<(String, String)>,
    /// The next `focus-workspace N OUTPUT` changes nothing (metator keeps
    /// the workspace an N showed while it is shown).
    stuck: bool,
}

impl Desktop for Fake {
    fn state(&mut self) -> Result<Value, String> {
        Ok(self.state.clone())
    }
    fn action(&mut self, words: &[String]) -> Result<(), String> {
        let line = words.join(" ");
        if let Some(r) = self.refuse
            && line.contains(r)
        {
            return Err(format!("unknown arguments: {line}"));
        }
        // metator showing a workspace by its place on an output (`stuck`:
        // once not, as its `focus-workspace N` keeps what an N showed).
        let w: Vec<&str> = line.split(' ').collect();
        if let ["focus-workspace", n, output] = w[..]
            && let Ok(n) = n.parse::<i64>()
        {
            if self.stuck {
                self.stuck = false;
            } else if let Some(list) = self.state["outputs"]
                .as_array_mut()
                .and_then(|o| o.iter_mut().find(|o| o["name"].as_str() == Some(output)))
                .and_then(|o| o["workspaces"].as_array_mut())
            {
                let to = n.clamp(1, list.len() as i64);
                for ws in list.iter_mut() {
                    ws["active"] = json!(ws["index"].as_i64() == Some(to));
                }
            }
        }
        self.actions.push(line);
        Ok(())
    }
    fn shell(&mut self, words: &[String]) -> Result<(), String> {
        self.shell.push(words.join(" "));
        Ok(())
    }
    fn gaps_kept(&mut self) -> Gaps {
        self.gaps.clone()
    }
    fn keep_gaps(&mut self, gaps: Gaps) {
        self.gaps = gaps;
    }
    fn layout_seen(&mut self) -> Option<String> {
        self.seen.clone()
    }
    fn see_layout(&mut self, layout: &str) {
        self.seen = Some(layout.to_owned());
    }
    fn palette(&mut self, pairs: &[String]) -> Result<(), String> {
        self.actions
            .push(format!("set-palette {}", pairs.join(" ")));
        Ok(())
    }
    fn write_config(&mut self, file: &str, text: &str) -> Result<(), String> {
        self.files.insert(file.to_owned(), text.to_owned());
        Ok(())
    }
    fn config(&mut self, file: &str) -> Option<String> {
        if let Some(t) = self.files.get(file) {
            return Some(t.clone());
        }
        match file {
            "metator.toml" => Some("[columns]\ngap = 10.0\nouter_gap = 6.0 # room\n".into()),
            "limen.toml" => Some("[input.keyboard]\nlayout = \"us,ru\"\n".into()),
            _ => None,
        }
    }
    fn reloaded(&mut self) {
        self.reloaded = true;
    }
    fn exec_env(&self, cmd: &str) -> Vec<(String, String)> {
        if self.look_bin.is_empty() || crate::system::is_look_own(cmd, &self.look_bin) {
            self.env.clone()
        } else {
            Vec::new()
        }
    }
    fn launched_from(&self) -> Option<(String, String)> {
        self.launched.clone()
    }
    fn now_ms(&self) -> u128 {
        1_700_000_000_000
    }
}

fn run(fake: &mut Fake, args: &[&str]) -> Reply {
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let (reqs, _) = parse_cli(&args).unwrap();
    let mut last = Reply {
        text: String::new(),
        ok: true,
    };
    let mut text = String::new();
    for r in &reqs {
        last = answer(r, fake);
        text.push_str(&last.text);
    }
    Reply { text, ok: last.ok }
}

fn json_of(r: &Reply) -> Value {
    assert!(r.ok, "{}", r.text);
    serde_json::from_str(r.text.trim()).unwrap_or_else(|e| panic!("{e}: {}", r.text))
}

#[test]
fn addresses_are_the_ids_number_in_hex() {
    for (id, addr) in [
        ("limen-window-7", "0x7"),
        ("limen-window-42", "0x2a"),
        ("limen-window-0", "0x0"),
    ] {
        assert_eq!(model::address(id), addr);
    }
    let odd = model::address("no-number");
    assert!(odd.starts_with("0x") && odd.len() > 3, "{odd}");
    assert_eq!(odd, model::address("no-number"), "stable");
}

#[test]
fn monitors_have_hyprlands_shape_and_metators_values() {
    let mut f = Fake {
        state: state(),
        ..Default::default()
    };
    let m = json_of(&run(&mut f, &["monitors", "-j"]));
    let m = m.as_array().unwrap();
    assert_eq!(m.len(), 2);
    assert_eq!(keys(&m[0]), keys(&hyprland_monitor()));
    // Each field: (monitor, key, value).
    for (i, k, v) in [
        (0, "id", json!(0)),
        (0, "name", json!("DP-1")),
        (0, "width", json!(2560)),
        (0, "height", json!(1440)),
        (0, "x", json!(0)),
        (0, "reserved", json!([0, 48, 0, 0])),
        (0, "focused", json!(false)),
        (0, "activeWorkspace", json!({"id": 1, "name": "1"})),
        (0, "scale", json!(1.0)),
        (1, "id", json!(1)),
        (1, "x", json!(2560)),
        (1, "focused", json!(true)),
        // Dynamic workspaces: metator's id + 1 (HDMI-A-1's shown one is
        // metator's workspace 2), its place on the output as its name.
        (1, "activeWorkspace", json!({"id": 3, "name": "2"})),
        (1, "reserved", json!([0, 0, 0, 0])),
    ] {
        assert_eq!(m[i][k], v, "monitor {i} {k}");
    }
    // `-j` before the command is the same.
    let again = json_of(&run(&mut f, &["-j", "monitors"]));
    assert_eq!(again.as_array().unwrap().len(), 2);
}

#[test]
fn a_newer_metators_scale_and_modes_are_used() {
    let mut s = state();
    s["outputs"][0]["scale"] = json!(1.5);
    s["outputs"][0]["refresh"] = json!(143_912);
    s["outputs"][0]["transform"] = json!("90");
    s["outputs"][0]["modes"] = json!([{"width": 3840, "height": 2160, "refresh": 143912}]);
    let m = model::monitors(&s);
    // The logical 2560 x 1440, turned and scaled to pixels.
    assert_eq!(m[0]["width"], json!(2160));
    assert_eq!(m[0]["height"], json!(3840));
    assert_eq!(m[0]["transform"], json!(1));
    assert_eq!(m[0]["refreshRate"], json!(143.912));
    assert_eq!(m[0]["availableModes"], json!(["3840x2160@143.91Hz"]));
}

#[test]
fn monitors_as_text_as_vitreus_parses_it() {
    let mut f = Fake {
        state: state(),
        ..Default::default()
    };
    let t = run(&mut f, &["monitors"]).text;
    assert!(
        t.starts_with("Monitor DP-1 (ID 0):\n\t2560x1440@60.00000 at 0x0\n"),
        "{t}"
    );
    assert!(t.contains("Monitor HDMI-A-1 (ID 1):"), "{t}");
    assert!(t.contains("\tscale: 1.00\n"), "{t}");
    assert!(t.contains("\tfocused: yes\n"), "{t}");
}

#[test]
fn dynamic_workspaces_have_hyprlands_shape_and_the_trailing_empty_one() {
    let mut f = Fake {
        state: state(),
        ..Default::default()
    };
    let w = json_of(&run(&mut f, &["workspaces", "-j"]));
    let w = w.as_array().unwrap();
    // Every workspace of each output, the empty one at the end of DP-1 too:
    // DP-1 1 and 2 (empty); HDMI-A-1 web and 2 (shown, empty).
    assert_eq!(w.len(), 4, "{w:?}");
    let mut want = keys(&hyprland_workspace());
    want.extend(["active".to_owned(), "focused".to_owned()]);
    assert_eq!(keys(&w[0]), want);
    for (i, k, v) in [
        // Ids are metator's + 1: global, never two alike, kept while it lives.
        (0, "id", json!(1)),
        (0, "name", json!("1")),
        (0, "monitor", json!("DP-1")),
        (0, "monitorID", json!(0)),
        (0, "windows", json!(2)),
        (0, "lastwindow", json!("0x7")),
        (0, "lastwindowtitle", json!("~")),
        (1, "id", json!(5)),
        (1, "name", json!("2")),
        (1, "monitor", json!("DP-1")),
        (1, "windows", json!(0)),
        (1, "active", json!(false)),
        (2, "id", json!(2)),
        (2, "name", json!("web")),
        (2, "ispersistent", json!(true)),
        (3, "id", json!(3)),
        (3, "name", json!("2")),
        (3, "active", json!(true)),
        (3, "focused", json!(true)),
    ] {
        assert_eq!(w[i][k], v, "workspace {i} {k}");
    }
    let a = json_of(&run(&mut f, &["activeworkspace", "-j"]));
    assert_eq!(a["id"], json!(3));
    assert_eq!(a["monitor"], json!("HDMI-A-1"));
    let t = run(&mut f, &["workspaces"]).text;
    assert!(
        t.starts_with("workspace ID 1 (1) on monitor DP-1:\n\tmonitorID: 0\n\twindows: 2\n"),
        "{t}"
    );
    assert!(t.contains("workspace ID 5 (2) on monitor DP-1:\n"), "{t}");
}

/// The same desktop with ten fixed workspaces (`[fixed_workspaces] count =
/// 10`): metator's `index` is the number; DP-1 holds 1 (shown) and 4
/// (empty), HDMI-A-1 holds 2 (windows) and 3 (shown, empty).
fn fixed_state() -> Value {
    let mut s = state();
    s["fixed_workspaces"] = json!(10);
    s["outputs"][0]["workspaces"][1]["index"] = json!(4);
    s["outputs"][1]["workspaces"][0]["index"] = json!(2);
    s["outputs"][1]["workspaces"][0]["name"] = Value::Null;
    s["outputs"][1]["workspaces"][1]["index"] = json!(3);
    s["windows"][2]["workspace"] = json!(2);
    s
}

#[test]
fn fixed_workspaces_are_hyprlands_own_numbers() {
    let s = fixed_state();
    let w = model::workspaces(&s);
    let w = w.as_array().unwrap();
    // Hyprland's: an empty workspace exists only while it is shown (4 is not listed).
    let ids: Vec<i64> = w.iter().map(|x| x["id"].as_i64().unwrap()).collect();
    assert_eq!(ids, [1, 2, 3], "{w:?}");
    assert_eq!(w[1]["name"], json!("2"));
    assert_eq!(w[1]["monitor"], json!("HDMI-A-1"));
    let m = model::monitors(&s);
    assert_eq!(m[1]["activeWorkspace"], json!({"id": 3, "name": "3"}));
    let c = model::clients(&s);
    assert_eq!(c[2]["workspace"], json!({"id": 2, "name": "2"}));
    // A number is the workspace with that number, wherever it is.
    let mut f = Fake {
        state: fixed_state(),
        ..Default::default()
    };
    assert!(run(&mut f, &["dispatch", "workspace", "7"]).ok);
    assert!(run(&mut f, &["dispatch", "hl.dsp.focus({ workspace = 2 })"]).ok);
    // The second of the focused monitor's (HDMI-A-1: 2, 3): number 3.
    assert!(run(&mut f, &["dispatch", "workspace", "m~2"]).ok);
    // Past the last of fixed workspaces there is none.
    assert!(!run(&mut f, &["dispatch", "workspace", "r~3"]).ok);
    assert!(run(&mut f, &["dispatch", "movetoworkspace", "5"]).ok);
    assert_eq!(
        f.actions,
        [
            "focus-workspace 7",
            "focus-workspace 2",
            "focus-workspace 3",
            "move-window-to-workspace 5"
        ]
    );
}

#[test]
fn dynamic_workspaces_by_id_and_by_place() {
    // (arguments, the actions asked for)
    let table: Vec<(Vec<&str>, Vec<&str>)> = vec![
        // Id 5 is DP-1's empty one at the end: shown there, DP-1 focused.
        (
            vec!["dispatch", "workspace", "5"],
            vec!["focus-workspace 2 DP-1"],
        ),
        (
            vec!["dispatch", "hl.dsp.focus({ workspace = 2 })"],
            vec!["focus-workspace 1 HDMI-A-1"],
        ),
        // An id no workspace has: the one Hyprland would make on the focused
        // monitor, its N-th (past the last, the empty one at its end).
        (
            vec!["dispatch", "workspace", "9"],
            vec!["focus-workspace 9"],
        ),
        // The N-th of the focused monitor (HDMI-A-1); past the last, the empty one.
        (
            vec!["dispatch", "workspace", "m~1"],
            vec!["focus-workspace 1 HDMI-A-1"],
        ),
        (
            vec!["dispatch", "workspace", "r~2"],
            vec!["focus-workspace 2 HDMI-A-1"],
        ),
        (
            vec!["dispatch", "workspace", "r~7"],
            vec!["focus-workspace 3 HDMI-A-1"],
        ),
        (
            vec!["dispatch", "workspace", "previous_per_monitor"],
            vec!["focus-workspace-previous"],
        ),
        // A window to a workspace by its id: wherever it is.
        (
            vec!["dispatch", "movetoworkspace", "2"],
            vec!["move-window-to-workspace id:1 --window limen-window-7 --follow"],
        ),
        (
            vec![
                "dispatch",
                "hl.dsp.window.move({ workspace = 5, follow = false, window = \"address:0x9\" })",
            ],
            vec!["move-window-to-workspace id:4 --window limen-window-9 --no-follow"],
        ),
        // By place on the focused monitor, and an id no workspace has.
        (
            vec!["dispatch", "movetoworkspace", "r~2"],
            vec!["move-window-to-workspace 2"],
        ),
        (
            vec!["dispatch", "movetoworkspacesilent", "8"],
            vec!["move-window-to-workspace 8 --window limen-window-7 --no-follow"],
        ),
    ];
    for (args, actions) in table {
        let mut f = Fake {
            state: state(),
            ..Default::default()
        };
        let r = run(&mut f, &args);
        assert!(r.ok, "{args:?}: {}", r.text);
        assert_eq!(f.actions, actions, "{args:?}");
    }
}

/// A workspace named by its id is shown even where metator's
/// `focus-workspace N OUTPUT` keeps what an N showed before places moved
/// up: one step towards it, and N again.
#[test]
fn a_workspace_by_id_is_shown_even_where_a_number_was_kept() {
    let mut f = Fake {
        state: state(),
        ..Default::default()
    };
    assert!(run(&mut f, &["dispatch", "workspace", "5"]).ok);
    assert_eq!(f.actions, ["focus-workspace 2 DP-1"]);
    assert_eq!(
        f.state["outputs"][0]["workspaces"][1]["active"],
        json!(true)
    );
    let mut f = Fake {
        state: state(),
        stuck: true,
        ..Default::default()
    };
    assert!(run(&mut f, &["dispatch", "hl.dsp.focus({ workspace = 5 })"]).ok);
    assert_eq!(
        f.actions,
        [
            "focus-workspace 2 DP-1",
            "switch-workspace-down",
            "focus-workspace 2 DP-1"
        ]
    );
    // Past the last: the last, which is shown: nothing more.
    let mut f = Fake {
        state: state(),
        ..Default::default()
    };
    assert!(run(&mut f, &["dispatch", "workspace", "r~7"]).ok);
    assert_eq!(f.actions, ["focus-workspace 3 HDMI-A-1"]);
}

#[test]
fn dynamic_workspaces_said_as_they_come_go_and_move() {
    // A second window on DP-1's empty one: it is occupied now, and metator
    // makes a new empty one at the end (id 6: Hyprland id 7).
    let mut next = state();
    next["outputs"][0]["workspaces"][1]["windows"] = json!(1);
    next["outputs"][0]["workspaces"]
        .as_array_mut()
        .unwrap()
        .push(json!({"index": 3, "id": 6, "active": false, "windows": 0, "name": null}));
    next["windows"][0]["workspace"] = json!(2);
    next["windows"][0]["workspace_id"] = json!(4);
    assert_eq!(
        events::between(&state(), &next),
        [
            "createworkspace>>3",
            "createworkspacev2>>7,3",
            "movewindow>>3,2",
            "movewindowv2>>3,5,2"
        ]
    );
    // DP-1's first workspace emptied and left: it goes, the ones after it
    // move up a place (renamed), their ids stay.
    let mut gone = next.clone();
    gone["outputs"][0]["workspaces"]
        .as_array_mut()
        .unwrap()
        .remove(0);
    gone["outputs"][0]["workspaces"][0]["index"] = json!(1);
    gone["outputs"][0]["workspaces"][0]["active"] = json!(true);
    gone["outputs"][0]["workspaces"][1]["index"] = json!(2);
    assert_eq!(
        events::between(&next, &gone),
        [
            "destroyworkspace>>1",
            "destroyworkspacev2>>1,1",
            "renameworkspace>>5,1",
            "renameworkspace>>7,2"
        ]
    );
    // HDMI-A-1 unplugged: its workspaces go to DP-1 (metator keeps them
    // before its empty one), each said moved; DP-1 has the focus.
    let mut unplugged = state();
    let moved = unplugged["outputs"][1]["workspaces"].clone();
    unplugged["outputs"].as_array_mut().unwrap().remove(1);
    let o = &mut unplugged["outputs"][0];
    o["focused"] = json!(true);
    o["pointer"] = json!(true);
    let list = o["workspaces"].as_array_mut().unwrap();
    let mut web = moved[0].clone();
    web["index"] = json!(2);
    list.insert(1, web);
    list[2]["index"] = json!(3);
    let ev = events::between(&state(), &unplugged);
    assert_eq!(
        ev,
        [
            "monitorremoved>>HDMI-A-1",
            "monitorremovedv2>>1,HDMI-A-1,HDMI-A-1",
            "destroyworkspace>>2",
            "destroyworkspacev2>>3,2",
            "moveworkspace>>web,DP-1",
            "moveworkspacev2>>2,web,DP-1",
            "renameworkspace>>5,3",
            "workspace>>1",
            "workspacev2>>1,1",
            "focusedmon>>DP-1,1",
            "focusedmonv2>>DP-1,1"
        ]
    );
}

#[test]
fn switching_between_the_models_is_said_as_workspaces_gone_and_made() {
    // The same workspaces (metator's ids 10 to 14 in both) with ten fixed
    // ones and then dynamic: the numbers are taken away, the ids change
    // from the numbers to metator's ids + 1. (Each window keeps its
    // workspace: metator moves none.)
    let ids = |s: &mut Value| {
        for (o, i, id) in [(0, 0, 10), (0, 1, 14), (1, 0, 11), (1, 1, 12)] {
            s["outputs"][o]["workspaces"][i]["id"] = json!(id);
        }
        for (w, id) in [(0, 10), (1, 10), (2, 11)] {
            s["windows"][w]["workspace_id"] = json!(id);
        }
    };
    let mut fixed = fixed_state();
    ids(&mut fixed);
    let mut dynamic = state();
    ids(&mut dynamic);
    let ev = events::between(&fixed, &dynamic);
    assert_eq!(
        ev,
        [
            "destroyworkspace>>1",
            "destroyworkspacev2>>1,1",
            "destroyworkspace>>2",
            "destroyworkspacev2>>2,2",
            "destroyworkspace>>3",
            "destroyworkspacev2>>3,3",
            "createworkspace>>1",
            "createworkspacev2>>11,1",
            "createworkspace>>web",
            "createworkspacev2>>12,web",
            "createworkspace>>2",
            "createworkspacev2>>13,2",
            "createworkspace>>2",
            "createworkspacev2>>15,2",
            "workspace>>2",
            "workspacev2>>13,2",
            "movewindow>>3,1",
            "movewindowv2>>3,11,1",
            "movewindow>>7,1",
            "movewindowv2>>7,11,1",
            "movewindow>>9,web",
            "movewindowv2>>9,12,web"
        ]
    );
    let back = events::between(&dynamic, &fixed);
    assert!(
        back.iter().any(|x| x == "destroyworkspacev2>>15,2"),
        "{back:?}"
    );
    assert!(
        back.iter().any(|x| x == "createworkspacev2>>2,2"),
        "{back:?}"
    );
    assert!(back.iter().any(|x| x == "workspacev2>>3,3"), "{back:?}");
}

#[test]
fn clients_have_hyprlands_shape_and_metators_values() {
    let mut f = Fake {
        state: state(),
        ..Default::default()
    };
    let c = json_of(&run(&mut f, &["clients", "-j"]));
    let c = c.as_array().unwrap();
    assert_eq!(c.len(), 3);
    assert_eq!(keys(&c[1]), keys(&hyprland_client()));
    for (i, k, v) in [
        (1, "address", json!("0x7")),
        (1, "class", json!("foot")),
        (1, "at", json!([1288, 56])),
        (1, "size", json!([1264, 1328])),
        (1, "workspace", json!({"id": 1, "name": "1"})),
        (2, "workspace", json!({"id": 2, "name": "web"})),
        (1, "monitor", json!(0)),
        (1, "pid", json!(4711)),
        (1, "focusHistoryID", json!(0)),
        (1, "fullscreen", json!(0)),
        // Then by `focused_at`, latest first.
        (2, "focusHistoryID", json!(1)),
        (0, "focusHistoryID", json!(2)),
        (2, "hidden", json!(true)),
        (2, "floating", json!(true)),
        (2, "pinned", json!(true)),
        (2, "monitor", json!(1)),
    ] {
        assert_eq!(c[i][k], v, "client {i} {k}");
    }
}

#[test]
fn clients_as_text_as_vitreus_parses_it() {
    let mut f = Fake {
        state: state(),
        ..Default::default()
    };
    let t = run(&mut f, &["clients"]).text;
    // `^Window (%x+) %->`, then `^%s+([%w]+): ?(.*)$` lines.
    assert!(t.contains("Window 7 -> ~:\n\tmapped: 1\n\thidden: 0\n\tat: 1288,56\n\tsize: 1264,1328\n\tworkspace: 1 (1)\n"), "{t}");
    assert!(t.contains("\tfocusHistoryID: 0\n"), "{t}");
    assert!(t.contains("Window 9 -> Mail:"), "{t}");
}

#[test]
fn the_active_window_and_none() {
    let mut f = Fake {
        state: state(),
        ..Default::default()
    };
    let a = json_of(&run(&mut f, &["activewindow", "-j"]));
    assert_eq!(a["address"], json!("0x7"));
    assert_eq!(keys(&a), keys(&hyprland_client()));
    assert!(
        run(&mut f, &["activewindow"])
            .text
            .starts_with("Window 7 -> ~:")
    );
    f.state["focus"] = Value::Null;
    assert_eq!(json_of(&run(&mut f, &["activewindow", "-j"])), json!({}));
    assert_eq!(run(&mut f, &["activewindow"]).text, "Invalid\n");
}

#[test]
fn devices_say_the_keyboard_as_lockkeys_reads_it() {
    let mut f = Fake {
        state: state(),
        ..Default::default()
    };
    let d = json_of(&run(&mut f, &["devices", "-j"]));
    let k = &d["keyboards"][0];
    assert_eq!(k["main"], json!(true));
    assert_eq!(k["layout"], json!("us,ru"));
    assert_eq!(k["active_layout_index"], json!(1));
    assert_eq!(k["active_keymap"], json!("Russian"));
    assert_eq!(k["capsLock"], json!(true));
    assert_eq!(k["numLock"], json!(false));
    for list in ["mice", "keyboards", "tablets", "touch", "switches"] {
        assert!(d[list].is_array(), "{list}");
    }
    // Without limen.toml's codes for these two, a code made of each name:
    // one word a layout, never a name with its spaces.
    assert_eq!(
        model::layout_codes(&state(), None),
        ("en,ru".to_owned(), false)
    );
}

/// Hyprland's keyboard in `devices -j`, 0.53: `layout` is `input:kb_layout`
/// as written (`us`; `us,ru`), `active_keymap` the layout's name
/// (`English (US)`), `active_layout_index` its place. A shell counts the
/// layouts by the words of `layout` (Vitreus shows its layout chip for more
/// than one), so one layout is one word whether limen.toml says it or not.
#[test]
fn one_layout_is_one_code_whether_limen_toml_says_it_or_not() {
    let mut one = state();
    one["keyboard"] = json!({"layouts": ["English (US)"], "layout": 0, "name": "English (US)",
                             "caps_lock": false, "num_lock": false});
    let files = [
        None,
        Some(""),
        Some("[input.keyboard]\nrepeat_rate = 30\n"),
        Some("[input.keyboard]\nlayout = \"us\"\n"),
        Some("[input]\nkeyboard = { layout = \"us\" }\n"),
        // Another table's `layout` is not the keyboard's.
        Some("[output]\nlayout = \"de,fr\"\n"),
    ];
    let mut answers = Vec::new();
    for file in files {
        let mut f = Fake {
            state: one.clone(),
            ..Default::default()
        };
        f.files
            .insert("limen.toml".into(), file.unwrap_or("").into());
        let d = json_of(&run(&mut f, &["devices", "-j"]));
        let k = d["keyboards"][0].clone();
        assert_eq!(k["layout"], json!("us"), "{file:?}");
        assert_eq!(k["active_keymap"], json!("English (US)"), "{file:?}");
        assert_eq!(k["active_layout_index"], json!(0), "{file:?}");
        let text = run(&mut f, &["devices"]).text;
        assert!(
            text.contains("rules: r \"\", m \"\", l \"us\", v \"\", o \"\"\n\t\t\tactive layout index: 0\n\t\t\tactive keymap: English (US)\n"),
            "{text}"
        );
        let o = json_of(&run(&mut f, &["getoption", "input:kb_layout", "-j"]));
        assert_eq!(o["str"], json!("us"), "{file:?}");
        answers.push(k);
    }
    assert!(answers.windows(2).all(|w| w[0] == w[1]), "{answers:?}");
    assert_eq!(
        model::devices(&one, None)["keyboards"][0],
        answers[0],
        "no file at all"
    );

    // Two layouts, with a variant and the switch key: Hyprland's `us,ru`.
    let mut f = Fake {
        state: state(),
        ..Default::default()
    };
    f.files.insert(
        "limen.toml".into(),
        "[input.keyboard]\nlayout = \"us, ru\"\nvariant = \",phonetic\"\noptions = \"grp:alt_shift_toggle\"\n".into(),
    );
    let k = json_of(&run(&mut f, &["devices", "-j"]))["keyboards"][0].clone();
    assert_eq!(k["layout"], json!("us,ru"));
    assert_eq!(k["variant"], json!(",phonetic"));
    assert_eq!(k["options"], json!("grp:alt_shift_toggle"));
    assert_eq!(
        run(&mut f, &["getoption", "input:kb_layout"]).text,
        "str: us,ru\nset: false\n"
    );
    assert_eq!(
        run(&mut f, &["getoption", "input:kb_options"]).text,
        "str: grp:alt_shift_toggle\nset: false\n"
    );
    // limen.toml says one layout while metator still has two (a file limen
    // has not taken yet): two codes, from the names.
    f.files.insert(
        "limen.toml".into(),
        "[input.keyboard]\nlayout = \"de\"\n".into(),
    );
    let k = json_of(&run(&mut f, &["devices", "-j"]))["keyboards"][0].clone();
    assert_eq!(k["layout"], json!("en,ru"));
    assert_eq!(k["variant"], json!(""));
}

#[test]
fn the_pointer_is_not_yet_said_by_metator() {
    let mut f = Fake {
        state: state(),
        ..Default::default()
    };
    let r = run(&mut f, &["cursorpos"]);
    assert!(!r.ok && r.text.starts_with("not yet:"), "{}", r.text);
    // A metator that says it (the work branch) is answered.
    f.state["pointer"] = json!({"x": 2600.5, "y": 30.0, "output": "HDMI-A-1"});
    assert_eq!(run(&mut f, &["cursorpos"]).text, "2600, 30\n");
    assert_eq!(
        json_of(&run(&mut f, &["cursorpos", "-j"])),
        json!({"x": 2600, "y": 30})
    );
}

#[test]
fn options_from_metator_toml() {
    let mut f = Fake {
        state: state(),
        ..Default::default()
    };
    for (args, want) in [
        (
            &["getoption", "general:gaps_out", "-j"][..],
            json!({"option": "general:gaps_out", "custom": "6 6 6 6", "css": "6 6 6 6", "set": false}),
        ),
        (
            &["getoption", "general:gaps_in", "-j"][..],
            json!({"option": "general:gaps_in", "custom": "5 5 5 5", "css": "5 5 5 5", "set": false}),
        ),
        (
            &["getoption", "decoration:rounding", "-j"][..],
            json!({"option": "decoration:rounding", "int": 0, "set": false}),
        ),
        (
            &["getoption", "decoration:screen_shader", "-j"][..],
            json!({"option": "decoration:screen_shader", "str": "", "set": false}),
        ),
    ] {
        assert_eq!(json_of(&run(&mut f, args)), want, "{args:?}");
    }
    assert_eq!(
        run(&mut f, &["getoption", "general:gaps_out"]).text,
        "css gap data: 6 6 6 6\nset: false\n"
    );
    assert!(!run(&mut f, &["getoption", "misc:vfr"]).ok);
    // `--batch` of several, as Settings > Hyprland reads them.
    let r = run(
        &mut f,
        &[
            "--batch",
            "getoption decoration:rounding ; getoption general:border_size",
        ],
    );
    assert_eq!(r.text, "int: 0\nset: false\nint: 1\nset: false\n");
}

/// What Vitreus's Settings > Hyprland sends with any change: every option.
fn page_sends(gaps: i64, round: i64, anim: bool, sens: f64, follow: i64, nat: bool) -> String {
    format!(
        "hl.config({{ general = {{ gaps_in = {gaps}, border_size = 3, layout = \"tiling\", resize_on_border = false, allow_tearing = false }}, \
         decoration = {{ rounding = {round}, blur = {{ enabled = true, size = 3, passes = 1 }} }}, animations = {{ enabled = {anim} }}, \
         input = {{ sensitivity = {sens:.2}, follow_mouse = {follow}, touchpad = {{ natural_scroll = {nat} }} }} }})"
    )
}

#[test]
fn the_person_s_settings_from_a_shell_s_page() {
    let mut f = Fake {
        state: state(),
        ..Default::default()
    };
    f.files.insert(
        "metator.toml".into(),
        "# mine\n[columns]\ngap = 10.0 # wide\nouter_gap = 6.0\n".into(),
    );
    f.files.insert(
        "limen.toml".into(),
        "[input.touchpad]\nnatural_scroll = false\n".into(),
    );
    // Read as the page reads them: VictiDE's values, in Hyprland's words.
    let r = run(
        &mut f,
        &[
            "--batch",
            "getoption general:gaps_in ; getoption decoration:rounding ; getoption animations:enabled ; \
             getoption input:sensitivity ; getoption input:follow_mouse ; getoption input:touchpad:natural_scroll",
        ],
    );
    assert_eq!(
        r.text,
        "css gap data: 5 5 5 5\nset: false\nint: 0\nset: false\nbool: true\nset: false\n\
         float: 0.000000\nset: false\nint: 0\nset: false\nbool: false\nset: false\n"
    );
    // Sent back as they are: nothing written.
    let files = f.files.clone();
    assert!(run(&mut f, &["eval", &page_sends(5, 0, true, 0.0, 0, false)]).ok);
    assert_eq!(f.files, files);
    // One moved: that one written, the file's comments kept.
    assert!(run(&mut f, &["eval", &page_sends(5, 14, true, 0.0, 0, false)]).ok);
    assert_eq!(f.files["limen.toml"], files["limen.toml"]);
    assert_eq!(
        f.files["metator.toml"],
        "# mine\n[columns]\ngap = 10.0 # wide\nouter_gap = 6.0\n\n[effects]\ncorner_radius = 14.0\n"
    );
    run(&mut f, &["eval", &page_sends(7, 14, false, 0.5, 2, true)]);
    let m = &f.files["metator.toml"];
    assert!(
        m.contains("gap = 14.0 # wide") && m.contains("follows_mouse = true"),
        "{m}"
    );
    let l = &f.files["limen.toml"];
    assert!(
        l.contains("[input.touchpad]\nnatural_scroll = true\naccel_speed = 0.5")
            && l.contains("[input.pointer]\naccel_speed = 0.5")
            && l.contains("[motion]\nenabled = false"),
        "{l}"
    );
    // Held to the schema's range; `keyword` too.
    run(&mut f, &["keyword", "decoration:rounding", "200"]);
    assert!(f.files["metator.toml"].contains("corner_radius = 64.0"));
    run(&mut f, &["keyword", "input:follow_mouse", "0"]);
    assert!(f.files["metator.toml"].contains("follows_mouse = false"));
    // A file that does not parse is left as it is.
    f.files.insert("metator.toml".into(), "[columns\n".into());
    run(&mut f, &["keyword", "general:gaps_in", "2"]);
    assert_eq!(f.files["metator.toml"], "[columns\n");
}

#[test]
fn the_idle_times_are_the_lock_s() {
    let mut f = Fake {
        state: state(),
        ..Default::default()
    };
    // shell.toml's defaults: lock after 5 minutes, monitors off after 10.
    assert_eq!(run(&mut f, &["victi-idle"]).text, "5 10\n");
    assert!(run(&mut f, &["victi-idle", "3", "0"]).ok);
    // A new file: its header, its version and the two keys, nothing else.
    let sh = &f.files["shell.toml"];
    assert!(
        sh.starts_with(&crate::wired::new_file("shell.toml")),
        "{sh}"
    );
    assert!(
        sh.ends_with("[lock]\nidle_after = 180\nmonitors_off_after = 0\n"),
        "{sh}"
    );
    assert!(
        sh.contains("\nversion = 2\n") && sh.lines().count() < 10,
        "{sh}"
    );
    assert_eq!(run(&mut f, &["victi-idle"]).text, "3 0\n");
    assert!(!run(&mut f, &["victi-idle", "x", "1"]).ok);
}

#[test]
fn dispatchers_in_lua_and_classic_words() {
    let d = |s: &str| parse_dispatch(&[s.to_owned()]);
    let w = |v: &[&str]| parse_dispatch(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    for (got, want) in [
        (
            d("hl.dsp.focus({ workspace = 3 })"),
            Dispatch::Workspace("3".into()),
        ),
        (
            d(r#"hl.dsp.focus({ window = "address:0x2a" })"#),
            Dispatch::FocusWindow("address:0x2a".into()),
        ),
        (
            d(r#"hl.dsp.focus({ monitor = "DP-1" })"#),
            Dispatch::FocusMonitor("DP-1".into()),
        ),
        (d("hl.dsp.window.close()"), Dispatch::Close(None)),
        (
            d(r#"hl.dsp.window.move({ workspace = 4, follow = false, window = "address:0x7" })"#),
            Dispatch::Move {
                workspace: "4".into(),
                follow: false,
                window: Some("address:0x7".into()),
            },
        ),
        (
            d("hl.dsp.window.move({ workspace = 2 })"),
            Dispatch::Move {
                workspace: "2".into(),
                follow: true,
                window: None,
            },
        ),
        (d("hl.dsp.exit()"), Dispatch::Exit),
        (
            d(r#"hl.dsp.dpms({ action = "disable" })"#),
            Dispatch::Dpms(false),
        ),
        (
            d(r#"hl.dsp.exec_cmd("export PATH=\"$HOME/.local/bin:$PATH\"; foot -e \\\nhtop")"#),
            Dispatch::Exec("export PATH=\"$HOME/.local/bin:$PATH\"; foot -e \\\nhtop".into()),
        ),
        (w(&["workspace", "5"]), Dispatch::Workspace("5".into())),
        (
            w(&["focuswindow", "pid:4711"]),
            Dispatch::FocusWindow("pid:4711".into()),
        ),
        (w(&["killactive"]), Dispatch::Close(None)),
        (
            w(&["closewindow", "address:0x9"]),
            Dispatch::Close(Some("address:0x9".into())),
        ),
        (
            w(&["movetoworkspacesilent", "3,address:0x9"]),
            Dispatch::Move {
                workspace: "3".into(),
                follow: false,
                window: Some("address:0x9".into()),
            },
        ),
        (w(&["fullscreen", "0"]), Dispatch::Fullscreen(0)),
        (w(&["fullscreen", "1"]), Dispatch::Fullscreen(1)),
        (
            w(&["exec", "foot -e htop"]),
            Dispatch::Exec("foot -e htop".into()),
        ),
        (w(&["dpms", "off"]), Dispatch::Dpms(false)),
        (w(&["pin"]), Dispatch::Unknown("pin".into())),
    ] {
        assert_eq!(got, want);
    }
}

#[test]
fn dispatchers_become_metators_actions() {
    // (arguments, the actions asked for, success, text)
    let table: Vec<(Vec<&str>, Vec<&str>, bool, &str)> = vec![
        (
            vec!["dispatch", "hl.dsp.focus({ workspace = 3 })"],
            vec!["focus-workspace 2 HDMI-A-1"],
            true,
            "ok\n",
        ),
        (
            vec!["dispatch", "workspace", "e+1"],
            vec!["switch-workspace-down"],
            true,
            "ok\n",
        ),
        (
            vec!["dispatch", "workspace", "-1"],
            vec!["switch-workspace-up"],
            true,
            "ok\n",
        ),
        (
            vec!["dispatch", "workspace", "name:web"],
            vec!["focus-workspace web"],
            true,
            "ok\n",
        ),
        (
            vec!["dispatch", "hl.dsp.focus({ window = \"address:0x9\" })"],
            vec!["focus-window limen-window-9"],
            true,
            "ok\n",
        ),
        (
            vec!["dispatch", "focuswindow", "pid:400"],
            vec!["focus-window limen-window-3"],
            true,
            "ok\n",
        ),
        (
            vec!["dispatch", "focuswindow", "class:^firefox$"],
            vec!["focus-window limen-window-9"],
            true,
            "ok\n",
        ),
        (
            vec!["dispatch", "hl.dsp.focus({ monitor = \"DP-1\" })"],
            vec!["focus-output DP-1"],
            true,
            "ok\n",
        ),
        (
            vec!["dispatch", "hl.dsp.window.close()"],
            vec!["close-window"],
            true,
            "ok\n",
        ),
        (
            vec!["dispatch", "closewindow", "address:0x3"],
            vec!["close-window limen-window-3"],
            true,
            "ok\n",
        ),
        (
            vec!["dispatch", "fullscreen", "0"],
            vec!["toggle-fullscreen"],
            true,
            "ok\n",
        ),
        (
            vec!["dispatch", "fullscreen", "1"],
            vec!["toggle-maximize"],
            true,
            "ok\n",
        ),
        (
            vec!["dispatch", "togglefloating"],
            vec!["toggle-floating"],
            true,
            "ok\n",
        ),
        (
            vec!["dispatch", "hl.dsp.window.move({ workspace = 2 })"],
            vec!["move-window-to-workspace id:1 --window limen-window-7 --follow"],
            true,
            "ok\n",
        ),
        (
            vec![
                "dispatch",
                "hl.dsp.window.move({ workspace = 2, follow = false, window = \"address:0x3\" })",
            ],
            vec!["move-window-to-workspace id:1 --window limen-window-3 --no-follow"],
            true,
            "ok\n",
        ),
        (
            vec!["dispatch", "exec", "foot -e htop"],
            vec![
                "spawn env VICTI_LAUNCH_OUTPUT=HDMI-A-1 VICTI_LAUNCH_TIME=1700000000000 sh -c foot -e htop",
            ],
            true,
            "ok\n",
        ),
        (
            vec!["switchxkblayout", "victi-keyboard", "next"],
            vec!["switch-layout next"],
            true,
            "ok\n",
        ),
        (
            vec!["switchxkblayout", "victi-keyboard", "prev"],
            vec!["switch-layout 0"],
            true,
            "ok\n",
        ),
        (
            vec!["switchxkblayout", "victi-keyboard", "1"],
            vec!["switch-layout 1"],
            true,
            "ok\n",
        ),
        (
            vec!["dispatch", "hl.dsp.focus({ window = \"address:0xdead\" })"],
            vec![],
            false,
            "no such window: address:0xdead\n",
        ),
        (
            vec!["dispatch", "hl.dsp.dpms({ action = \"disable\" })"],
            vec![],
            false,
            "",
        ),
        (
            vec!["dispatch", "pin"],
            vec![],
            false,
            "not yet: dispatch pin\n",
        ),
        (vec!["switchxkblayout", "x", "sideways"], vec![], false, ""),
    ];
    for (args, actions, ok, text) in table {
        let mut f = Fake {
            state: state(),
            ..Default::default()
        };
        let r = run(&mut f, &args);
        assert_eq!(f.actions, actions, "{args:?}");
        assert_eq!(r.ok, ok, "{args:?}: {}", r.text);
        if !text.is_empty() {
            assert_eq!(r.text, text, "{args:?}");
        }
    }
}

#[test]
fn a_move_by_id_that_metator_refuses_is_not_yet() {
    let mut f = Fake {
        state: state(),
        refuse: Some("--window"),
        ..Default::default()
    };
    let r = run(
        &mut f,
        &[
            "dispatch",
            "hl.dsp.window.move({ workspace = 4, follow = false, window = \"address:0x3\" })",
        ],
    );
    assert!(!r.ok);
    assert!(
        r.text.starts_with("not yet: moving a window by id"),
        "{}",
        r.text
    );
}

#[test]
fn exit_and_night_light_go_to_the_shell() {
    let mut f = Fake {
        state: state(),
        ..Default::default()
    };
    assert!(run(&mut f, &["dispatch", "hl.dsp.exit()"]).ok);
    assert!(run(&mut f, &["hyprsunset", "temperature", "4500"]).ok);
    assert!(run(&mut f, &["hyprsunset", "identity"]).ok);
    assert_eq!(
        f.shell,
        ["session logout now", "night-light on", "night-light off"]
    );
}

#[test]
fn exit_in_both_forms_ends_the_session_without_a_second_question() {
    let mut f = Fake {
        state: state(),
        ..Default::default()
    };
    assert!(run(&mut f, &["dispatch", "exit"]).ok);
    assert!(run(&mut f, &["dispatch", "hl.dsp.exit()"]).ok);
    assert!(run(&mut f, &["--batch", "dispatch exit"]).ok);
    assert_eq!(f.shell, ["session logout now"; 3]);
    assert!(f.actions.is_empty(), "{:?}", f.actions);
}

#[test]
fn the_session_s_words_started_with_exec_are_victide_s_orders() {
    // (what the shell starts, what VictiDE is told): nothing is spawned.
    let table: &[(&str, &[&str])] = &[
        ("hyprlock", &["session lock"]),
        ("pidof hyprlock || hyprlock", &["session lock"]),
        ("loginctl lock-session", &["session lock"]),
        ("loginctl terminate-user \"\"", &["session logout now"]),
        (
            "loginctl terminate-session $XDG_SESSION_ID",
            &["session logout now"],
        ),
        ("systemctl poweroff", &["session poweroff now"]),
        ("systemctl reboot", &["session reboot now"]),
        ("systemctl suspend", &["session suspend now"]),
        ("systemctl hibernate", &["session hibernate now"]),
        ("hyprctl dispatch exit", &["session logout now"]),
        ("uwsm stop", &["session logout now"]),
        // Vitreus's way of starting things (`exec_on_desktop`).
        (
            "export PATH=\"$HOME/.local/bin:$PATH\"; systemctl poweroff",
            &["session poweroff now"],
        ),
    ];
    for (cmd, want) in table {
        for form in [
            vec!["dispatch".to_owned(), "exec".to_owned(), cmd.to_string()],
            vec![
                "dispatch".to_owned(),
                format!("hl.dsp.exec_cmd({})", lua_quoted(cmd)),
            ],
        ] {
            let mut f = Fake {
                state: state(),
                ..Default::default()
            };
            let args: Vec<&str> = form.iter().map(String::as_str).collect();
            let r = run(&mut f, &args);
            assert!(r.ok, "{cmd}: {}", r.text);
            assert_eq!(f.shell, *want, "{form:?}");
            assert!(
                !f.actions.iter().any(|a| a.starts_with("spawn")),
                "{cmd} was run as it is: {:?}",
                f.actions
            );
        }
    }
    // What is not one of them is started, as before.
    for cmd in [
        "systemctl --user restart pipewire",
        "foot",
        "systemctl status",
    ] {
        let mut f = Fake {
            state: state(),
            ..Default::default()
        };
        assert!(run(&mut f, &["dispatch", "exec", cmd]).ok);
        assert!(f.shell.is_empty(), "{cmd}: {:?}", f.shell);
        assert!(
            f.actions
                .iter()
                .any(|a| a.starts_with("spawn") && a.ends_with(cmd)),
            "{cmd}: {:?}",
            f.actions
        );
    }
}

#[test]
fn a_session_word_the_shell_refuses_fails_the_exec() {
    struct Refusing(Fake);
    impl Desktop for Refusing {
        fn state(&mut self) -> Result<Value, String> {
            self.0.state()
        }
        fn action(&mut self, words: &[String]) -> Result<(), String> {
            self.0.action(words)
        }
        fn shell(&mut self, words: &[String]) -> Result<(), String> {
            Err(format!(
                "{} is not among the actions of [session] in shell.toml",
                words[1]
            ))
        }
        fn config(&mut self, file: &str) -> Option<String> {
            self.0.config(file)
        }
    }
    let mut d = Refusing(Fake {
        state: state(),
        ..Default::default()
    });
    let r = answer(
        &Request {
            json: false,
            words: vec![
                "dispatch".into(),
                "exec".into(),
                "systemctl poweroff".into(),
            ],
        },
        &mut d,
    );
    assert!(
        !r.ok && r.text.contains("poweroff is not among"),
        "{}",
        r.text
    );
    assert!(d.0.actions.is_empty(), "{:?}", d.0.actions);
    let r = answer(
        &Request {
            json: false,
            words: vec!["dispatch".into(), "exit".into()],
        },
        &mut d,
    );
    assert!(
        !r.ok && r.text.contains("the session did not end"),
        "{}",
        r.text
    );
}

/// A string as Lua's `%q` writes it (Vitreus's `exec_on_desktop`).
fn lua_quoted(s: &str) -> String {
    let mut q = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => q.push_str("\\\""),
            '\\' => q.push_str("\\\\"),
            '\n' => q.push_str("\\n"),
            c => q.push(c),
        }
    }
    q.push('"');
    q
}

#[test]
fn settings_with_a_victide_meaning_and_the_rest_ignored() {
    // (code, struts asked for)
    let table: Vec<(&str, Vec<&str>)> = vec![
        (
            "hl.config({ general = { gaps_out = { top = 67, right = 24, bottom = 24, left = 24 } } })",
            // Wider than metator's outer_gap (6): room the shell asked for,
            // held whole; one set for each output, never `*` and an
            // output's adding up.
            vec![
                "set-struts 67 24 24 24 DP-1",
                "set-struts 67 24 24 24 HDMI-A-1",
            ],
        ),
        (
            "hl.config({ general = { gaps_out = { top = 20, right = 20, bottom = 20, left = 20 } } }) \
             hl.workspace_rule({ workspace = \"m[DP-1]\", gaps_out = { top = 20, right = 24, bottom = 24, left = 67 } })",
            vec![
                "set-struts 20 24 24 67 DP-1",
                "set-struts 20 20 20 20 HDMI-A-1",
            ],
        ),
        (
            // The person's own gap (outer_gap, 6) given back: no strut.
            "general:gaps_out 6,20",
            vec!["set-struts 0 20 0 20 DP-1", "set-struts 0 20 0 20 HDMI-A-1"],
        ),
        (
            "hl.config({ decoration = { rounding = 14, blur = { size = 8 } } })",
            vec![],
        ),
        ("hl.config({ animations = { enabled = false } })", vec![]),
    ];
    for (code, struts) in table {
        let mut f = Fake {
            state: state(),
            ..Default::default()
        };
        let r = answer(
            &Request {
                json: false,
                words: vec!["eval".into(), code.into()],
            },
            &mut f,
        );
        assert!(r.ok, "{code}: {}", r.text);
        assert_eq!(f.actions, struts, "{code}");
    }
    // What was asked before stays (the daemon keeps it): a monitor's rule
    // alone leaves the other monitor the global gaps.
    let mut f = Fake {
        state: state(),
        ..Default::default()
    };
    run(
        &mut f,
        &["eval", "hl.config({ general = { gaps_out = 20 } })"],
    );
    f.actions.clear();
    run(
        &mut f,
        &[
            "eval",
            "hl.workspace_rule({ workspace = \"m[HDMI-A-1]\", gaps_out = { top = 90, right = 20, bottom = 20, left = 20 } })",
        ],
    );
    assert_eq!(
        f.actions,
        [
            "set-struts 20 20 20 20 DP-1",
            "set-struts 90 20 20 20 HDMI-A-1"
        ]
    );
    // A metator without a struts request: not yet, said.
    let mut f = Fake {
        state: state(),
        refuse: Some("set-struts"),
        ..Default::default()
    };
    let r = run(&mut f, &["keyword", "general:gaps_out", "30"]);
    assert!(
        !r.ok && r.text.contains("not yet: room round the windows"),
        "{}",
        r.text
    );
}

#[test]
fn the_focused_monitor_is_the_pointer_s() {
    // The keyboard focus on HDMI-A-1, the pointer moved to DP-1 (a key
    // binding's press told metator).
    let mut f = Fake {
        state: state(),
        ..Default::default()
    };
    f.state["outputs"][0]["pointer"] = json!(true);
    f.state["outputs"][1]["pointer"] = json!(false);
    let r = run(&mut f, &["-j", "monitors"]);
    let list: Value = serde_json::from_str(&r.text).unwrap();
    let focused: Vec<&str> = list
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["focused"] == true)
        .map(|m| m["name"].as_str().unwrap())
        .collect();
    assert_eq!(focused, ["DP-1"]);
    let r = run(&mut f, &["-j", "activeworkspace"]);
    assert!(r.text.contains("\"monitor\":\"DP-1\""), "{}", r.text);
    // What it starts opens there.
    run(&mut f, &["dispatch", "hl.dsp.exec_cmd(\"foot\")"]);
    assert_eq!(
        f.actions,
        [
            "focus-output DP-1",
            "spawn env VICTI_LAUNCH_OUTPUT=DP-1 VICTI_LAUNCH_TIME=1700000000000 sh -c foot"
        ]
    );
    // Before metator has said where the pointer is: the keyboard's.
    for o in f.state["outputs"].as_array_mut().unwrap() {
        o["pointer"] = json!(false);
    }
    let r = run(&mut f, &["-j", "monitors"]);
    let list: Value = serde_json::from_str(&r.text).unwrap();
    assert_eq!(list[1]["focused"], true);
    assert_eq!(list[0]["focused"], false);
}

#[test]
fn border_colours_are_the_frames_palette() {
    let mut f = Fake {
        state: state(),
        ..Default::default()
    };
    // As Vitreus sends its palette (iris_fx.border_code).
    run(
        &mut f,
        &[
            "eval",
            "hl.config({ general = { col = { active_border = { colors = { \"rgba(9ED6BDff)\", \"rgba(c0f0dcff)\" }, angle = 45 }, inactive_border = \"rgba(3a3f44aa)\" } } })",
        ],
    );
    assert_eq!(
        f.actions,
        ["set-palette border_active=#9ed6bd accent=#9ed6bd border_inactive=#3a3f44"]
    );
    f.actions.clear();
    run(
        &mut f,
        &["keyword", "general:col.inactive_border", "0xaa112233"],
    );
    assert_eq!(f.actions, ["set-palette border_inactive=#112233"]);
}

#[test]
fn the_layout_is_metator_s_mode() {
    let mut f = Fake {
        state: state(),
        ..Default::default()
    };
    f.state["mode"] = json!("tiling");
    let r = run(&mut f, &["getoption", "general:layout"]);
    assert_eq!(r.text, "str: tiling\nset: false\n");
    // The same value sent back with every option: nothing changes.
    let all = "hl.config({ general = { gaps_in = 5, border_size = 3, layout = \"tiling\", resize_on_border = false } })";
    run(&mut f, &["eval", all]);
    assert!(f.actions.is_empty(), "{:?}", f.actions);
    // The page picks another: metator's mode.
    run(
        &mut f,
        &["eval", &all.replace("\"tiling\"", "\"scrolling\"")],
    );
    assert_eq!(f.actions, ["set-mode scrolling"]);
    // Sent again with a new gap, after the keyboard chose stacking: the
    // old value does not turn it back.
    f.actions.clear();
    f.state["mode"] = json!("stacking");
    run(
        &mut f,
        &[
            "eval",
            &all.replace("\"tiling\"", "\"scrolling\"")
                .replace("gaps_in = 5", "gaps_in = 9"),
        ],
    );
    assert!(f.actions.is_empty(), "{:?}", f.actions);
    // Hyprland's own layouts: tiling mode with that layout.
    run(&mut f, &["keyword", "general:layout", "master"]);
    assert_eq!(f.actions, ["set-mode tiling", "set-layout master-stack"]);
    assert_eq!(
        crate::translate::layout_in("general:layout dwindle").as_deref(),
        Some("dwindle")
    );
    assert_eq!(
        crate::translate::layout_in("hl.config({ decoration = { rounding = 3 } })"),
        None
    );
}

#[test]
fn small_answers() {
    let mut f = Fake {
        state: state(),
        ..Default::default()
    };
    for (args, ok, text) in [
        (&["plugin", "list"][..], true, "no plugins loaded\n"),
        (&["submap"][..], true, "default\n"),
        (&["layers", "-j"][..], true, "{}\n"),
        (&["binds", "-j"][..], true, "[]\n"),
        (&["frobnicate"][..], false, "unknown request: frobnicate\n"),
    ] {
        let r = run(&mut f, args);
        assert_eq!((r.ok, r.text.as_str()), (ok, text), "{args:?}");
    }
    assert!(run(&mut f, &["reload"]).ok);
    assert!(f.reloaded);
    assert!(run(&mut f, &["version"]).text.contains("metator"));
}

#[test]
fn the_command_line_and_the_socket_say_the_same() {
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let (r, quiet) = parse_cli(&s(&["-j", "monitors"])).unwrap();
    assert_eq!(
        r,
        vec![Request {
            json: true,
            words: s(&["monitors"])
        }]
    );
    assert!(!quiet);
    let (r, _) = parse_cli(&s(&["dispatch", "hl.dsp.focus({ workspace = 3 })"])).unwrap();
    assert_eq!(
        r[0].words,
        s(&["dispatch", "hl.dsp.focus({ workspace = 3 })"])
    );
    let (r, quiet) = parse_cli(&s(&[
        "-q",
        "-i",
        "0",
        "--batch",
        "j/monitors; dispatch workspace 2",
    ]))
    .unwrap();
    assert!(quiet);
    assert_eq!(
        r,
        vec![
            Request {
                json: true,
                words: s(&["monitors"])
            },
            Request {
                json: false,
                words: s(&["dispatch", "workspace", "2"])
            },
        ]
    );
    assert!(parse_cli(&[]).is_err());
    // On the socket: flags before a slash, and batches.
    assert_eq!(
        parse_wire("j/clients"),
        vec![Request {
            json: true,
            words: s(&["clients"])
        }]
    );
    assert_eq!(
        parse_wire("dispatch hl.dsp.focus({ workspace = 2 })"),
        vec![Request {
            json: false,
            words: s(&["dispatch", "hl.dsp.focus({ workspace = 2 })"])
        }]
    );
    assert_eq!(
        parse_wire("j/getoption general:gaps_out")[0].words,
        s(&["getoption", "general:gaps_out"])
    );
    assert_eq!(parse_wire("[[BATCH]]j/monitors;j/activeworkspace").len(), 2);
}

// ---- events ----------------------------------------------------------

fn after(f: impl FnOnce(&mut Value)) -> Vec<String> {
    let before = state();
    let mut next = state();
    f(&mut next);
    events::between(&before, &next)
}

#[test]
fn events_for_what_changed() {
    // (what changes, the events, in order)
    type Change = Box<dyn FnOnce(&mut Value)>;
    let table: Vec<(&str, Change, Vec<&str>)> = vec![
        ("nothing", Box::new(|_| {}), vec![]),
        (
            "workspace 1 shown on the focused output",
            Box::new(|s| {
                s["outputs"][1]["workspaces"][0]["active"] = json!(true);
                s["outputs"][1]["workspaces"][1]["active"] = json!(false);
            }),
            // Dynamic: the empty one at the end stays (metator keeps it).
            vec!["workspace>>web", "workspacev2>>2,web"],
        ),
        (
            // Hyprland's focused monitor is the pointer's: the keyboard's
            // focus and the pointer both go to the other output.
            "focus to the other output",
            Box::new(|s| {
                s["outputs"][0]["focused"] = json!(true);
                s["outputs"][1]["focused"] = json!(false);
                s["outputs"][0]["pointer"] = json!(true);
                s["outputs"][1]["pointer"] = json!(false);
            }),
            vec![
                "workspace>>1",
                "workspacev2>>1,1",
                "focusedmon>>DP-1,1",
                "focusedmonv2>>DP-1,1",
            ],
        ),
        (
            "another window focused",
            Box::new(|s| {
                s["focus"] = json!({"window": "limen-window-3", "app_id": "org.gnome.Nautilus", "title": "Home",
                                     "output": "DP-1", "workspace": 1, "fullscreen": false});
            }),
            vec!["activewindow>>org.gnome.Nautilus,Home", "activewindowv2>>3"],
        ),
        (
            "no window focused",
            Box::new(|s| s["focus"] = Value::Null),
            vec!["activewindow>>,", "activewindowv2>>"],
        ),
        (
            "the focused window goes fullscreen",
            Box::new(|s| {
                s["focus"]["fullscreen"] = json!(true);
                s["windows"][1]["fullscreen"] = json!(true);
            }),
            vec!["fullscreen>>1"],
        ),
        (
            "a window opens",
            Box::new(|s| {
                let mut w = s["windows"][0].clone();
                w["id"] = json!("limen-window-12");
                w["app_id"] = json!("mpv");
                w["title"] = json!("film.mkv");
                s["windows"].as_array_mut().unwrap().push(w);
            }),
            vec!["openwindow>>c,1,mpv,film.mkv"],
        ),
        (
            "a window closes",
            Box::new(|s| {
                s["windows"].as_array_mut().unwrap().remove(0);
            }),
            vec!["closewindow>>3"],
        ),
        (
            "a window moves to workspace 2",
            Box::new(|s| {
                s["windows"][0]["workspace"] = json!(2);
                s["windows"][0]["workspace_id"] = json!(4);
            }),
            vec!["movewindow>>3,2", "movewindowv2>>3,5,2"],
        ),
        (
            "a title changes",
            Box::new(|s| s["windows"][1]["title"] = json!("~/src")),
            vec!["windowtitle>>7", "windowtitlev2>>7,~/src"],
        ),
        (
            "a window asks for attention",
            Box::new(|s| s["windows"][0]["urgent"] = json!(true)),
            vec!["urgent>>3"],
        ),
        (
            "the layout changes",
            Box::new(|s| {
                s["keyboard"]["layout"] = json!(0);
                s["keyboard"]["name"] = json!("English (US)");
            }),
            vec!["activelayout>>victi-keyboard,English (US)"],
        ),
        (
            "the layouts are put in another order (the index stays, its layout changes)",
            Box::new(|s| {
                s["keyboard"]["layouts"] = json!(["Russian", "English (US)"]);
                s["keyboard"]["name"] = json!("English (US)");
            }),
            vec!["activelayout>>victi-keyboard,English (US)"],
        ),
        (
            "a layout is added after the active one",
            Box::new(|s| {
                s["keyboard"]["layouts"] = json!(["English (US)", "Russian", "German"]);
            }),
            vec!["activelayout>>victi-keyboard,Russian"],
        ),
        (
            "Caps Lock goes on: not a layout's change",
            Box::new(|s| s["keyboard"]["caps_lock"] = json!(true)),
            vec![],
        ),
        (
            "a monitor is plugged in",
            Box::new(|s| {
                let mut o = s["outputs"][0].clone();
                o["name"] = json!("DP-2");
                o["focused"] = json!(false);
                o["workspaces"] =
                    json!([{"index": 1, "id": 9, "active": true, "windows": 0, "name": null}]);
                s["outputs"].as_array_mut().unwrap().push(o);
            }),
            vec![
                "monitoradded>>DP-2",
                "monitoraddedv2>>2,DP-2,DP-2",
                "createworkspace>>1",
                "createworkspacev2>>10,1",
            ],
        ),
    ];
    for (what, change, want) in table {
        assert_eq!(after(change), want, "{what}");
    }
}

#[test]
fn metators_events_update_the_state_part_by_part() {
    let mut s = Value::Null;
    assert!(events::apply(
        &mut s,
        &json!({"event": "state", "state": state()})
    ));
    assert_eq!(s, state());
    let focus = json!({"window": "limen-window-3", "app_id": "x", "title": "y"});
    assert!(events::apply(
        &mut s,
        &json!({"event": "focus", "focus": focus})
    ));
    assert_eq!(s["focus"], focus);
    assert!(events::apply(
        &mut s,
        &json!({"event": "workspaces", "outputs": []})
    ));
    assert_eq!(s["outputs"], json!([]));
    assert!(!events::apply(
        &mut s,
        &json!({"event": "bell", "window": null})
    ));
    assert!(!events::apply(
        &mut s,
        &json!({"event": "script", "message": "m"})
    ));
}

#[test]
fn a_program_started_with_exec_keeps_the_compat_environment() {
    let mut f = Fake {
        state: state(),
        env: vec![
            ("PATH".into(), "/usr/lib/victi/compat/bin:/usr/bin".into()),
            (
                "HYPRLAND_INSTANCE_SIGNATURE".into(),
                "victi-compat-w".into(),
            ),
        ],
        ..Default::default()
    };
    let r = run(
        &mut f,
        &["dispatch", "hl.dsp.exec_cmd(\"vitreus-files ~\")"],
    );
    assert!(r.ok, "{}", r.text);
    assert_eq!(
        f.actions,
        [
            "spawn env PATH=/usr/lib/victi/compat/bin:/usr/bin HYPRLAND_INSTANCE_SIGNATURE=victi-compat-w VICTI_LAUNCH_OUTPUT=HDMI-A-1 VICTI_LAUNCH_TIME=1700000000000 sh -c vitreus-files ~"
        ]
    );
}

#[test]
fn only_a_look_s_own_programs_keep_its_environment_when_exec_starts_them() {
    let look_bin: Vec<String> = ["vitreus-keep", "vitreus-files", "pleamar", "hyprctl"]
        .map(String::from)
        .to_vec();
    let mut f = Fake {
        state: state(),
        env: vec![
            (
                "PATH".into(),
                "/look/bin:/usr/lib/victi/compat/bin:/usr/bin".into(),
            ),
            ("VICTI_LOOK_TOKEN".into(), "1-1".into()),
        ],
        look_bin,
        ..Default::default()
    };
    // The look's own: its keeper (Vitreus's line, PATH export and all), a
    // scene of its own through `pleamar`, its file manager.
    for cmd in [
        r#"export PATH=\"$HOME/.local/bin:$PATH\"; vitreus-keep \"${VICTI_LOOK_DIR:-x}/desktopnotes/desktopnotes.plm\""#,
        r#"pleamar --scene /x/tour/tour.plm --no-hud"#,
        r#"vitreus-files ~"#,
    ] {
        f.actions.clear();
        let r = run(
            &mut f,
            &["dispatch", &format!("hl.dsp.exec_cmd(\"{cmd}\")")],
        );
        assert!(r.ok, "{}", r.text);
        assert!(
            f.actions[0].starts_with("spawn env PATH=/look/bin:"),
            "{cmd}: {:?}",
            f.actions
        );
        assert!(
            f.actions[0].contains("VICTI_LOOK_TOKEN=1-1"),
            "{cmd}: {:?}",
            f.actions
        );
    }
    // An application the launcher starts gets the desktop's environment:
    // not the look's programs, not the stand-in hyprctl, no token.
    for cmd in [
        r#"export PATH=\"$HOME/.local/bin:$PATH\"; firefox"#,
        "foot -e htop",
        "vitreus-keeper-of-something-else",
    ] {
        f.actions.clear();
        let r = run(
            &mut f,
            &["dispatch", &format!("hl.dsp.exec_cmd(\"{cmd}\")")],
        );
        assert!(r.ok, "{}", r.text);
        assert!(
            f.actions[0].starts_with(
                "spawn env VICTI_LAUNCH_OUTPUT=HDMI-A-1 VICTI_LAUNCH_TIME=1700000000000 sh -c "
            ),
            "{cmd}: {:?}",
            f.actions
        );
    }
}

#[test]
fn a_look_s_own_program_is_named_by_a_word_of_the_command() {
    let bin: Vec<String> = ["vitreus-keep", "pleamar"].map(String::from).to_vec();
    assert!(crate::system::is_look_own("vitreus-keep a.plm", &bin));
    assert!(crate::system::is_look_own(
        "/home/u/look/bin/vitreus-keep a.plm",
        &bin
    ));
    assert!(crate::system::is_look_own(
        "x=1; [ -n \"$a\" ] || pleamar --say v 'emit go'",
        &bin
    ));
    assert!(crate::system::is_look_own(
        "sh \"$VICTI_LOOK_DIR/peekrun/music.sh\"",
        &bin
    ));
    assert!(!crate::system::is_look_own("firefox --new-window", &bin));
    assert!(!crate::system::is_look_own("vitreus-keepx", &bin));
    assert!(!crate::system::is_look_own("echo pleamarish", &bin));
}

#[test]
fn exec_opens_where_the_look_s_surface_was_pressed() {
    // The pointer and the keyboard focus on HDMI-A-1 (as metator last
    // heard); the look's launcher, typed into on DP-1, runs `hyprctl` with
    // where it was started from: that output takes the focus, and metator
    // is told it with the program, the time as given.
    let mut f = Fake {
        state: state(),
        launched: Some(("DP-1".into(), "1700000000123".into())),
        ..Default::default()
    };
    let r = run(&mut f, &["dispatch", "hl.dsp.exec_cmd(\"foot\")"]);
    assert!(r.ok, "{}", r.text);
    assert_eq!(
        f.actions,
        [
            "focus-output DP-1",
            "spawn env VICTI_LAUNCH_OUTPUT=DP-1 VICTI_LAUNCH_TIME=1700000000123 sh -c foot"
        ]
    );
    // Said for the output that has the focus already: no focus change.
    f.actions.clear();
    f.launched = Some(("HDMI-A-1".into(), "1700000000123".into()));
    run(&mut f, &["dispatch", "exec", "foot"]);
    assert_eq!(
        f.actions,
        ["spawn env VICTI_LAUNCH_OUTPUT=HDMI-A-1 VICTI_LAUNCH_TIME=1700000000123 sh -c foot"]
    );
}

#[test]
fn a_launch_says_where_only_for_a_minute() {
    use crate::system::launch_fresh;
    use std::time::{Duration, UNIX_EPOCH};
    let at = |ms: u64| UNIX_EPOCH + Duration::from_millis(ms);
    assert!(launch_fresh("DP-1", "100000", at(100_000 + 59_000)));
    assert!(!launch_fresh("DP-1", "100000", at(100_000 + 61_000)));
    assert!(launch_fresh("DP-1", "100000", at(100_000 - 4_000)));
    assert!(!launch_fresh("DP-1", "100000", at(100_000 - 6_000)));
    assert!(!launch_fresh("", "100000", at(100_000)));
    assert!(!launch_fresh("DP-1", "later", at(100_000)));
}

#[test]
fn overview_plugins_dispatchers_open_metator_s_overview() {
    let w = |v: &[&str]| parse_dispatch(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert_eq!(w(&["hyprexpo:expo", "toggle"]), Dispatch::Overview(None));
    assert_eq!(w(&["hyprexpo:expo"]), Dispatch::Overview(None));
    assert_eq!(w(&["hyprexpo:expo", "on"]), Dispatch::Overview(Some(true)));
    assert_eq!(
        w(&["hyprexpo:expo", "disable"]),
        Dispatch::Overview(Some(false))
    );
    assert_eq!(w(&["overview:toggle"]), Dispatch::Overview(None));
    assert_eq!(w(&["overview:open"]), Dispatch::Overview(Some(true)));
    assert_eq!(w(&["overview:close"]), Dispatch::Overview(Some(false)));
    assert_eq!(w(&["hl.dsp.overview()"]), Dispatch::Overview(None));
    assert_eq!(
        w(&[r#"hl.dsp.expo({ action = "off" })"#]),
        Dispatch::Overview(Some(false))
    );

    // Toggled; opened or closed only when it is not so already.
    let mut f = Fake {
        state: json!({ "overlays": { "overview": { "open": false } } }),
        ..Fake::default()
    };
    assert!(run(&mut f, &["dispatch", "hyprexpo:expo", "toggle"]).ok);
    assert!(run(&mut f, &["dispatch", "overview:close"]).ok);
    assert_eq!(f.actions, vec!["toggle-overview"]);
    f.state = json!({ "overlays": { "overview": { "open": true } } });
    assert!(run(&mut f, &["dispatch", "overview:open"]).ok);
    assert!(run(&mut f, &["dispatch", "overview:close"]).ok);
    assert_eq!(f.actions, vec!["toggle-overview", "toggle-overview"]);
}
