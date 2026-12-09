//! metator's state in Hyprland's words: monitors, workspaces, clients, the
//! active window, devices, as `hyprctl -j` prints them (and as its text).
//!
//! Hyprland's workspace ids are global and stay while a workspace lives;
//! each workspace is on one monitor. metator has two models
//! (`fixed_workspaces` in its state), and each is said truthfully:
//!
//! - **Fixed** (`[fixed_workspaces] count = N`, Hyprland's own model): a
//!   workspace's id is its number, 1 to N across every output (metator's
//!   `index` is that number); Hyprland lists only the workspaces that exist,
//!   and an empty one exists only while it is shown, so empty ones not shown
//!   are left out.
//! - **Dynamic** (per output, as needed, one empty workspace at the end of
//!   each): a workspace's id is metator's workspace `id` + 1 (metator's ids
//!   start at 0, are never reused and stay while the workspace lives, so
//!   two outputs never share one); its name is its place on its output
//!   (`"1"`, `"2"`…; a named one keeps its name), which changes as
//!   workspaces before it come and go (Hyprland's `renameworkspace`). Every
//!   workspace of an output is listed, the empty one at its end too, as a
//!   normal empty workspace of that monitor: a bar shows it as the place to
//!   start something new (Hyprland has no such thing; it is what a new
//!   workspace on that monitor is here).
//!
//! A window's address is its metator id's number in hex (`limen-window-42`
//! → `0x2a`).

use serde_json::{Map, Value, json};

/// A window's Hyprland address (`0x…`) from metator's id.
pub fn address(id: &str) -> String {
    let digits: String = id
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    match digits.parse::<u64>() {
        Ok(n) if !digits.is_empty() => format!("0x{n:x}"),
        // Not numbered: a stable hash of the id (FNV-1a), never 0.
        _ => {
            let mut h: u64 = 0xcbf29ce484222325;
            for b in id.bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(0x100000001b3);
            }
            format!("0x{:x}", h | 1)
        }
    }
}

/// The same without `0x`, as Hyprland's events and text say it.
pub fn bare(address: &str) -> &str {
    address.strip_prefix("0x").unwrap_or(address)
}

pub fn outputs(state: &Value) -> &[Value] {
    state["outputs"].as_array().map_or(&[], Vec::as_slice)
}

pub fn windows(state: &Value) -> &[Value] {
    state["windows"].as_array().map_or(&[], Vec::as_slice)
}

fn rect(v: &Value) -> [i64; 4] {
    let a = v.as_array();
    let n = |i: usize| {
        a.and_then(|a| a.get(i))
            .and_then(Value::as_f64)
            .unwrap_or(0.0) as i64
    };
    [n(0), n(1), n(2), n(3)]
}

/// The monitor id (its place in metator's list) of an output by name.
pub fn monitor_id(state: &Value, name: &str) -> i64 {
    outputs(state)
        .iter()
        .position(|o| o["name"] == name)
        .map_or(-1, |i| i as i64)
}

/// The workspace of a window, by its output and index.
fn workspace_of<'a>(state: &'a Value, output: &str, index: i64) -> Option<&'a Value> {
    outputs(state).iter().find(|o| o["name"] == output)?["workspaces"]
        .as_array()?
        .iter()
        .find(|w| w["index"].as_i64() == Some(index))
}

/// Whether metator has fixed workspaces (numbered 1 to N across every
/// output, Hyprland's model) rather than dynamic ones per output.
pub fn fixed(state: &Value) -> bool {
    state["fixed_workspaces"].as_u64().unwrap_or(0) > 0
}

/// A workspace's Hyprland id (module head): its number with fixed
/// workspaces, else metator's id + 1.
pub fn hypr_id(state: &Value, w: &Value) -> i64 {
    let index = w["index"].as_i64().unwrap_or(0);
    if fixed(state) {
        return index;
    }
    w["id"].as_i64().map_or(index, |id| id + 1)
}

/// A workspace's Hyprland name: its own name if it has one, else its number
/// (fixed) or its place on its output (dynamic): metator's `index` either way.
pub fn workspace_name(w: &Value) -> String {
    w["name"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| w["index"].as_i64().unwrap_or(0).to_string())
}

/// Whether Hyprland would list this workspace: with fixed workspaces one
/// with windows, shown or named (an empty one exists only while shown);
/// with dynamic ones every workspace metator keeps, the empty one at the
/// end of each output too.
fn listed(state: &Value, w: &Value) -> bool {
    !fixed(state)
        || w["windows"].as_i64().unwrap_or(0) > 0
        || w["active"] == true
        || w["name"].is_string()
}

/// The workspaces Hyprland would list, output by output, each with its
/// monitor id and output: what `workspaces -j` and the events say.
pub fn listed_workspaces(state: &Value) -> Vec<(usize, &Value, &Value)> {
    let mut out = Vec::new();
    for (mid, o) in outputs(state).iter().enumerate() {
        for w in o["workspaces"].as_array().into_iter().flatten() {
            if listed(state, w) {
                out.push((mid, o, w));
            }
        }
    }
    out
}

/// A workspace by its Hyprland id: its output and itself.
pub fn workspace_by_id(state: &Value, id: i64) -> Option<(&Value, &Value)> {
    outputs(state).iter().find_map(|o| {
        o["workspaces"]
            .as_array()?
            .iter()
            .find(|w| hypr_id(state, w) == id)
            .map(|w| (o, w))
    })
}

/// The Hyprland id of a window's workspace: its number (fixed), else its
/// workspace's metator id + 1 (`workspace_id`; an older metator without it:
/// found by output and index).
pub fn window_workspace_id(state: &Value, w: &Value) -> i64 {
    let index = w["workspace"].as_i64().unwrap_or(0);
    if fixed(state) {
        return index;
    }
    if let Some(id) = w["workspace_id"].as_i64() {
        return id + 1;
    }
    workspace_of(state, w["output"].as_str().unwrap_or(""), index)
        .map_or(index, |ws| hypr_id(state, ws))
}

/// An output's workspaces as Hyprland would list them, in their order.
pub fn output_workspaces<'a>(state: &'a Value, o: &'a Value) -> Vec<&'a Value> {
    o["workspaces"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|w| listed(state, w))
        .collect()
}

/// The shown workspace of an output.
fn active_workspace(o: &Value) -> Option<&Value> {
    o["workspaces"]
        .as_array()?
        .iter()
        .find(|w| w["active"] == true)
}

/// Whether Hyprland would call output `o` focused: the one the pointer is
/// on (Hyprland's focused monitor follows the mouse: a shell opens a panel
/// a key summons there, and a program starts there), as metator last said
/// it (`outputs[].pointer`, said with every update, the one of a key
/// binding's press too); before metator has said where the pointer is, the
/// one with the keyboard focus (`focused`). metator's `focused` alone stays
/// where a window last took focus, so a launcher asked for on the other
/// monitor came up on that one, every time.
pub fn is_focused(state: &Value, o: &Value) -> bool {
    if outputs(state).iter().any(|x| x["pointer"] == true) {
        o["pointer"] == true
    } else {
        o["focused"] == true
    }
}

/// The focused output (`is_focused`), else the first.
pub fn focused_output(state: &Value) -> Option<&Value> {
    outputs(state)
        .iter()
        .find(|o| is_focused(state, o))
        .or_else(|| outputs(state).first())
}

/// An output's scale, refresh (Hz), transform and modes, when metator says
/// them (fields of a newer metator: `scale`, `refresh`, `transform`,
/// `modes`); else 1, 60, 0 and none.
fn output_extras(o: &Value) -> (f64, f64, i64, Vec<String>) {
    let scale = o["scale"].as_f64().filter(|s| *s > 0.0).unwrap_or(1.0);
    let refresh = o["refresh"]
        .as_f64()
        .or_else(|| o["refresh_rate"].as_f64())
        .map(|r| if r > 1000.0 { r / 1000.0 } else { r })
        .unwrap_or(60.0);
    let transform = match &o["transform"] {
        Value::Number(n) => n.as_i64().unwrap_or(0),
        Value::String(s) => match s.as_str() {
            "90" => 1,
            "180" => 2,
            "270" => 3,
            "flipped" => 4,
            "flipped-90" => 5,
            "flipped-180" => 6,
            "flipped-270" => 7,
            _ => 0,
        },
        _ => 0,
    };
    let modes = o["modes"]
        .as_array()
        .map(|m| {
            m.iter()
                .filter_map(|m| match m {
                    Value::String(s) => Some(s.clone()),
                    Value::Object(_) => {
                        let w = m["width"].as_i64()?;
                        let h = m["height"].as_i64()?;
                        let r = m["refresh"].as_f64().unwrap_or(60.0);
                        let r = if r > 1000.0 { r / 1000.0 } else { r };
                        Some(format!("{w}x{h}@{r:.2}Hz"))
                    }
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    (scale, refresh, transform, modes)
}

/// `hyprctl monitors -j`.
pub fn monitors(state: &Value) -> Value {
    Value::Array(
        outputs(state)
            .iter()
            .enumerate()
            .map(|(i, o)| {
                let [x, y, w, h] = rect(&o["rect"]);
                let [ux, uy, uw, uh] = rect(&o["usable_area"]);
                let (scale, refresh, transform, modes) = output_extras(o);
                let (pw, ph) = if transform % 2 == 1 { (h, w) } else { (w, h) };
                let ws = active_workspace(o);
                let ws_id = ws.map_or(0, |w| hypr_id(state, w));
                // Left, top, right, bottom: what the bar and other layers keep.
                let reserved = if uw > 0 && uh > 0 {
                    [ux - x, uy - y, (x + w) - (ux + uw), (y + h) - (uy + uh)]
                } else {
                    [0, 0, 0, 0]
                };
                json!({
                    "id": i,
                    "name": o["name"],
                    "description": o["name"],
                    "make": o["make"].as_str().unwrap_or(""),
                    "model": o["model"].as_str().unwrap_or(""),
                    "serial": o["serial"].as_str().unwrap_or(""),
                    "width": (pw as f64 * scale).round() as i64,
                    "height": (ph as f64 * scale).round() as i64,
                    "refreshRate": refresh,
                    "x": x,
                    "y": y,
                    "activeWorkspace": {"id": ws_id, "name": ws.map(workspace_name).unwrap_or_default()},
                    "specialWorkspace": {"id": 0, "name": ""},
                    "reserved": reserved,
                    "scale": scale,
                    "transform": transform,
                    "focused": is_focused(state, o),
                    "dpmsStatus": true,
                    "vrr": false,
                    "solitary": "0",
                    "activelyTearing": false,
                    "directScanoutTo": "0",
                    "disabled": false,
                    "currentFormat": "XRGB8888",
                    "mirrorOf": "none",
                    "availableModes": modes,
                })
            })
            .collect(),
    )
}

/// `hyprctl monitors` (text), from what `monitors` made.
pub fn monitors_text(list: &Value) -> String {
    let mut s = String::new();
    for m in list.as_array().into_iter().flatten() {
        s.push_str(&format!(
            "Monitor {} (ID {}):\n\t{}x{}@{:.5} at {}x{}\n\tdescription: {}\n\tmake: {}\n\tmodel: {}\n\tserial: {}\n\tactive workspace: {} ({})\n\tspecial workspace: 0 ()\n\treserved: {}\n\tscale: {:.2}\n\ttransform: {}\n\tfocused: {}\n\tdpmsStatus: 1\n\tvrr: false\n\tsolitary: 0\n\tactivelyTearing: false\n\tdirectScanoutTo: 0\n\tdisabled: false\n\tcurrentFormat: XRGB8888\n\tmirrorOf: none\n\tavailableModes: {}\n\n",
            m["name"].as_str().unwrap_or(""),
            m["id"],
            m["width"],
            m["height"],
            m["refreshRate"].as_f64().unwrap_or(60.0),
            m["x"],
            m["y"],
            m["description"].as_str().unwrap_or(""),
            m["make"].as_str().unwrap_or(""),
            m["model"].as_str().unwrap_or(""),
            m["serial"].as_str().unwrap_or(""),
            m["activeWorkspace"]["id"],
            m["activeWorkspace"]["name"].as_str().unwrap_or(""),
            m["reserved"]
                .as_array()
                .map(|r| r.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(" "))
                .unwrap_or_default(),
            m["scale"].as_f64().unwrap_or(1.0),
            m["transform"],
            if m["focused"] == true { "yes" } else { "no" },
            m["availableModes"]
                .as_array()
                .map(|r| r.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" "))
                .unwrap_or_default(),
        ));
    }
    s
}

/// The last focused window of a workspace (by `focused_at`).
fn last_window<'a>(state: &'a Value, output: &str, index: i64) -> Option<&'a Value> {
    windows(state)
        .iter()
        .filter(|w| w["output"] == output && w["workspace"].as_i64() == Some(index))
        .max_by_key(|w| w["focused_at"].as_i64().unwrap_or(0))
}

fn workspace_json(state: &Value, mid: usize, o: &Value, w: &Value) -> Value {
    let name = o["name"].as_str().unwrap_or("");
    let index = w["index"].as_i64().unwrap_or(0);
    let last = last_window(state, name, index);
    let fullscreen = windows(state).iter().any(|x| {
        x["output"] == name && x["workspace"].as_i64() == Some(index) && x["fullscreen"] == true
    });
    json!({
        "id": hypr_id(state, w),
        "name": workspace_name(w),
        "monitor": name,
        "monitorID": mid,
        "windows": w["windows"].as_i64().unwrap_or(0),
        "hasfullscreen": fullscreen,
        "lastwindow": last.map_or("0x0".to_owned(), |l| address(l["id"].as_str().unwrap_or(""))),
        "lastwindowtitle": last.and_then(|l| l["title"].as_str()).unwrap_or(""),
        "ispersistent": w["name"].is_string(),
        // Not Hyprland's: what niri's stand-in adds, and shells read there.
        "active": w["active"] == true,
        "focused": w["active"] == true && is_focused(state, o),
    })
}

/// `hyprctl workspaces -j`: the workspaces Hyprland would list (module
/// head): with fixed workspaces those that exist in its sense (windows,
/// shown or named); with dynamic ones every workspace of every output, the
/// empty one at the end of each too.
pub fn workspaces(state: &Value) -> Value {
    Value::Array(
        listed_workspaces(state)
            .into_iter()
            .map(|(mid, o, w)| workspace_json(state, mid, o, w))
            .collect(),
    )
}

pub fn workspaces_text(list: &Value) -> String {
    let mut s = String::new();
    for w in list.as_array().into_iter().flatten() {
        s.push_str(&workspace_text(w));
    }
    s
}

fn workspace_text(w: &Value) -> String {
    format!(
        "workspace ID {} ({}) on monitor {}:\n\tmonitorID: {}\n\twindows: {}\n\thasfullscreen: {}\n\tlastwindow: {}\n\tlastwindowtitle: {}\n\tispersistent: {}\n\n",
        w["id"],
        w["name"].as_str().unwrap_or(""),
        w["monitor"].as_str().unwrap_or(""),
        w["monitorID"],
        w["windows"],
        u8::from(w["hasfullscreen"] == true),
        w["lastwindow"].as_str().unwrap_or(""),
        w["lastwindowtitle"].as_str().unwrap_or(""),
        u8::from(w["ispersistent"] == true),
    )
}

/// `hyprctl activeworkspace -j`: the focused output's shown workspace.
pub fn active_workspace_json(state: &Value) -> Value {
    let Some(o) = focused_output(state) else {
        return json!({});
    };
    let mid = monitor_id(state, o["name"].as_str().unwrap_or("")).max(0) as usize;
    active_workspace(o).map_or(json!({}), |w| workspace_json(state, mid, o, w))
}

pub fn active_workspace_text(state: &Value) -> String {
    let w = active_workspace_json(state);
    if w.as_object().is_none_or(Map::is_empty) {
        return "Invalid\n".into();
    }
    workspace_text(&w)
}

/// The focus order: 0 the focused window, then by `focused_at`, latest first.
fn focus_history(state: &Value) -> Vec<String> {
    let mut ws: Vec<&Value> = windows(state).iter().collect();
    ws.sort_by_key(|w| {
        (
            w["focused"] != true,
            std::cmp::Reverse(w["focused_at"].as_i64().unwrap_or(0)),
        )
    });
    ws.iter()
        .map(|w| w["id"].as_str().unwrap_or("").to_owned())
        .collect()
}

fn client_json(state: &Value, w: &Value, history: &[String]) -> Value {
    let id = w["id"].as_str().unwrap_or("");
    let output = w["output"].as_str().unwrap_or("");
    let index = w["workspace"].as_i64().unwrap_or(0);
    let ws_name = workspace_of(state, output, index).map_or(index.to_string(), workspace_name);
    let ws_id = window_workspace_id(state, w);
    let r = if w["rect"].is_array() {
        rect(&w["rect"])
    } else {
        [0, 0, 0, 0]
    };
    let fullscreen = if w["fullscreen"] == true {
        2
    } else if w["maximized"] == true {
        1
    } else {
        0
    };
    json!({
        "address": address(id),
        "mapped": true,
        "hidden": w["visible"] == false,
        "at": [r[0], r[1]],
        "size": [r[2], r[3]],
        "workspace": {"id": ws_id, "name": ws_name},
        "floating": w["floating"] == true,
        "pseudo": false,
        "monitor": monitor_id(state, output),
        "class": w["app_id"].as_str().unwrap_or(""),
        "title": w["title"].as_str().unwrap_or(""),
        "initialClass": w["app_id"].as_str().unwrap_or(""),
        "initialTitle": w["title"].as_str().unwrap_or(""),
        "pid": w["pid"].as_i64().unwrap_or(-1),
        "xwayland": false,
        "pinned": w["all_workspaces"] == true,
        "fullscreen": fullscreen,
        "fullscreenClient": fullscreen,
        "grouped": [],
        "tags": [],
        "swallowing": "0x0",
        "focusHistoryID": history.iter().position(|h| h == id).map_or(-1, |p| p as i64),
        "inhibitingIdle": false,
        "xdgTag": "",
        "xdgDescription": "",
    })
}

/// `hyprctl clients -j`.
pub fn clients(state: &Value) -> Value {
    let history = focus_history(state);
    Value::Array(
        windows(state)
            .iter()
            .map(|w| client_json(state, w, &history))
            .collect(),
    )
}

pub fn client_text(c: &Value) -> String {
    let pair = |v: &Value| {
        v.as_array()
            .map(|a| {
                a.iter()
                    .map(|x| x.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .unwrap_or_default()
    };
    let b = |v: &Value| u8::from(v == true);
    format!(
        "Window {} -> {}:\n\tmapped: {}\n\thidden: {}\n\tat: {}\n\tsize: {}\n\tworkspace: {} ({})\n\tfloating: {}\n\tpseudo: 0\n\tmonitor: {}\n\tclass: {}\n\ttitle: {}\n\tinitialClass: {}\n\tinitialTitle: {}\n\tpid: {}\n\txwayland: 0\n\tpinned: {}\n\tfullscreen: {}\n\tfullscreenClient: {}\n\tgrouped: 0\n\ttags: \n\tswallowing: 0\n\tfocusHistoryID: {}\n\tinhibitingIdle: 0\n\txdgTag: \n\txdgDescription: \n\n",
        bare(c["address"].as_str().unwrap_or("")),
        c["title"].as_str().unwrap_or(""),
        b(&c["mapped"]),
        b(&c["hidden"]),
        pair(&c["at"]),
        pair(&c["size"]),
        c["workspace"]["id"],
        c["workspace"]["name"].as_str().unwrap_or(""),
        b(&c["floating"]),
        c["monitor"],
        c["class"].as_str().unwrap_or(""),
        c["title"].as_str().unwrap_or(""),
        c["initialClass"].as_str().unwrap_or(""),
        c["initialTitle"].as_str().unwrap_or(""),
        c["pid"],
        b(&c["pinned"]),
        c["fullscreen"],
        c["fullscreenClient"],
        c["focusHistoryID"],
    )
}

pub fn clients_text(list: &Value) -> String {
    list.as_array()
        .into_iter()
        .flatten()
        .map(client_text)
        .collect()
}

/// `hyprctl activewindow -j`: the focused window, `{}` without one.
pub fn active_window(state: &Value) -> Value {
    let Some(id) = state["focus"]["window"].as_str() else {
        return json!({});
    };
    let history = focus_history(state);
    windows(state)
        .iter()
        .find(|w| w["id"] == id)
        .map_or(json!({}), |w| client_json(state, w, &history))
}

pub fn active_window_text(state: &Value) -> String {
    let w = active_window(state);
    if w.as_object().is_none_or(Map::is_empty) {
        return "Invalid\n".into();
    }
    client_text(&w)
}

/// The keyboard's xkb rules as limen.toml has them (`[input.keyboard]`):
/// `layout`, `variant`, `options`. A file without a `layout` (or no file)
/// means limen's default, `us`: the answer is the same whether the key is
/// written or not.
pub fn keyboard_rules(limen_toml: Option<&str>) -> (String, String, String) {
    let doc = limen_toml.and_then(|t| t.parse::<toml_edit::DocumentMut>().ok());
    let key = |name: &str| {
        doc.as_ref()
            .and_then(|d| d.get("input")?.get("keyboard")?.get(name)?.as_str())
            .map(|v| v.trim().to_owned())
    };
    (
        key("layout")
            .filter(|l| !l.is_empty())
            .unwrap_or_else(|| "us".into()),
        key("variant").unwrap_or_default(),
        key("options").unwrap_or_default(),
    )
}

/// A code for a layout known only by its name (`English (US)` → `en`): the
/// first two letters, so the list still has one word a layout.
fn code_of(name: &str) -> String {
    let code: String = name
        .chars()
        .filter(|c| c.is_alphabetic())
        .take(2)
        .flat_map(char::to_lowercase)
        .collect();
    if code.is_empty() { "xx".into() } else { code }
}

/// The keyboard's layouts as Hyprland says them in a keyboard's `layout`:
/// the xkb codes of `input:kb_layout`, comma-separated, without spaces (`us`
/// for one layout, `us,ru` for two); a shell counts the layouts by them.
/// They are limen.toml's ([`keyboard_rules`]) while they are as many as the
/// layouts metator says (or metator says none); else (a file changed that
/// limen has not taken yet) a code made of each name, never the names
/// themselves, which hold spaces and commas of their own.
/// With them, whether they are limen.toml's.
pub fn layout_codes(state: &Value, limen_toml: Option<&str>) -> (String, bool) {
    let names: Vec<&str> = state["keyboard"]["layouts"]
        .as_array()
        .map(|l| l.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let (layout, _, _) = keyboard_rules(limen_toml);
    let codes: Vec<&str> = layout
        .split(',')
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .collect();
    if names.is_empty() || codes.len() == names.len() {
        (codes.join(","), true)
    } else {
        let made: Vec<String> = names.iter().map(|n| code_of(n)).collect();
        (made.join(","), false)
    }
}

/// `hyprctl devices -j`: one keyboard, metator's (layouts, Caps Lock, Num
/// Lock), with Hyprland's fields: `layout`, `variant` and `options` are
/// the xkb rules (codes), `active_keymap` the active layout's name and
/// `active_layout_index` its place.
pub fn devices(state: &Value, limen_toml: Option<&str>) -> Value {
    let k = &state["keyboard"];
    let active = k["name"].as_str().unwrap_or("");
    let (layout, written) = layout_codes(state, limen_toml);
    let (_, variant, options) = keyboard_rules(limen_toml);
    // The variants go with limen.toml's layouts, not with made-up codes.
    let variant = if written { variant } else { String::new() };
    json!({
        "mice": [],
        "keyboards": [{
            "address": "0x1",
            "name": "victi-keyboard",
            "rules": "",
            "model": "",
            "layout": layout,
            "variant": variant,
            "options": options,
            "active_layout_index": k["layout"].as_i64().unwrap_or(0),
            "active_keymap": active,
            "capsLock": k["caps_lock"] == true,
            "numLock": k["num_lock"] == true,
            "main": true,
        }],
        "tablets": [],
        "touch": [],
        "switches": [],
    })
}

pub fn devices_text(d: &Value) -> String {
    let mut s = String::from("mice:\n\nKeyboards:\n");
    for k in d["keyboards"].as_array().into_iter().flatten() {
        let text = |name: &str| k[name].as_str().unwrap_or("");
        s.push_str(&format!(
            "\tKeyboard at {}:\n\t\t{}\n\t\t\trules: r \"\", m \"\", l \"{}\", v \"{}\", o \"{}\"\n\t\t\tactive layout index: {}\n\t\t\tactive keymap: {}\n\t\t\tcapsLock: {}\n\t\t\tnumLock: {}\n\t\t\tmain: yes\n\n",
            text("address").trim_start_matches("0x"),
            text("name"),
            text("layout"),
            text("variant"),
            text("options"),
            k["active_layout_index"].as_i64().unwrap_or(0),
            text("active_keymap"),
            if k["capsLock"] == true { "yes" } else { "no" },
            if k["numLock"] == true { "yes" } else { "no" },
        ));
    }
    s.push_str("\nTablets:\n\nTouch:\n\nSwitches:\n\n");
    s
}

/// The pointer anywhere, when metator says it (`pointer` with `x` and `y`,
/// or `[x, y]`, in a newer metator's state).
pub fn cursor(state: &Value) -> Option<(f64, f64)> {
    let p = &state["pointer"];
    match (p["x"].as_f64(), p["y"].as_f64()) {
        (Some(x), Some(y)) => Some((x, y)),
        _ => Some((p[0].as_f64()?, p[1].as_f64()?)),
    }
}

/// A window by Hyprland's ways of naming one: `address:0x…`, `pid:N`,
/// `class:RE`, `title:RE` (the "regular expressions" taken as substrings),
/// or a bare address.
pub fn find_window<'a>(state: &'a Value, selector: &str) -> Option<&'a Value> {
    let selector = selector.trim().trim_matches('"');
    let all = windows(state);
    if let Some(a) = selector.strip_prefix("address:") {
        let a = a.trim().to_ascii_lowercase();
        let a = if a.starts_with("0x") {
            a
        } else {
            format!("0x{a}")
        };
        return all
            .iter()
            .find(|w| address(w["id"].as_str().unwrap_or("")) == a);
    }
    if let Some(p) = selector.strip_prefix("pid:") {
        let p: i64 = p.trim().parse().ok()?;
        return all.iter().find(|w| w["pid"].as_i64() == Some(p));
    }
    let pattern = |p: &str| {
        p.trim()
            .trim_start_matches('^')
            .trim_end_matches('$')
            .to_owned()
    };
    if let Some(c) = selector.strip_prefix("class:").map(pattern) {
        return all
            .iter()
            .find(|w| w["app_id"].as_str().is_some_and(|a| a.contains(c.as_str())));
    }
    if let Some(t) = selector.strip_prefix("title:").map(pattern) {
        return all
            .iter()
            .find(|w| w["title"].as_str().is_some_and(|a| a.contains(t.as_str())));
    }
    if selector.starts_with("0x") {
        return find_window(state, &format!("address:{selector}"));
    }
    None
}
