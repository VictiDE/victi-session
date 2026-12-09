//! Hyprland's event socket (`.socket2.sock`) made from metator's events:
//! the state before and after an update, compared, as `EVENT>>DATA` lines.

use crate::model::{address, bare, windows};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// metator's state after one of its events (`ipc.md`, "Events"): each event
/// carries its part whole. `false` for an event that changes nothing here.
pub fn apply(state: &mut Value, event: &Value) -> bool {
    let part = |name: &str| (name.to_owned(), event[name].clone());
    let parts: Vec<(String, Value)> = match event["event"].as_str().unwrap_or("") {
        "state" => {
            *state = event["state"].clone();
            return true;
        }
        "workspaces" => vec![part("outputs")],
        "focus" => vec![part("focus")],
        "mode" => vec![part("mode"), part("layout")],
        "attention" => vec![part("attention")],
        "windows" => vec![part("windows")],
        "keyboard" => vec![part("keyboard")],
        "switches" => vec![part("switches")],
        "overlays" => vec![part("overlays")],
        _ => return false,
    };
    if !state.is_object() {
        *state = Value::Object(Default::default());
    }
    for (k, v) in parts {
        state[k] = v;
    }
    true
}

fn outputs(s: &Value) -> Vec<&Value> {
    s["outputs"]
        .as_array()
        .map(|a| a.iter().collect())
        .unwrap_or_default()
}

/// The workspaces Hyprland would say exist (as `model::workspaces` lists
/// them), by their Hyprland id: (output, name).
fn existing(s: &Value) -> BTreeMap<i64, (String, String)> {
    crate::model::listed_workspaces(s)
        .into_iter()
        .map(|(_, o, w)| {
            (
                crate::model::hypr_id(s, w),
                (
                    o["name"].as_str().unwrap_or("").to_owned(),
                    crate::model::workspace_name(w),
                ),
            )
        })
        .collect()
}

/// The focused output's name and its shown workspace (Hyprland id, name).
fn focused(s: &Value) -> Option<(String, i64, String)> {
    let o = outputs(s)
        .into_iter()
        .find(|o| crate::model::is_focused(s, o))?;
    let w = o["workspaces"]
        .as_array()?
        .iter()
        .find(|w| w["active"] == true)?;
    Some((
        o["name"].as_str().unwrap_or("").to_owned(),
        crate::model::hypr_id(s, w),
        crate::model::workspace_name(w),
    ))
}

fn by_id(s: &Value) -> BTreeMap<String, &Value> {
    windows(s)
        .iter()
        .filter_map(|w| Some((w["id"].as_str()?.to_owned(), w)))
        .collect()
}

fn urgent(s: &Value) -> BTreeSet<String> {
    let mut u: BTreeSet<String> = windows(s)
        .iter()
        .filter(|w| w["urgent"] == true)
        .filter_map(|w| w["id"].as_str().map(str::to_owned))
        .collect();
    for a in s["attention"].as_array().into_iter().flatten() {
        if let Some(id) = a["window"].as_str() {
            u.insert(id.to_owned());
        }
    }
    u
}

fn ws_name(s: &Value, w: &Value) -> String {
    let index = w["workspace"].as_i64().unwrap_or(0);
    outputs(s)
        .into_iter()
        .find(|o| o["name"] == w["output"])
        .and_then(|o| {
            o["workspaces"]
                .as_array()?
                .iter()
                .find(|x| x["index"].as_i64() == Some(index))?["name"]
                .as_str()
                .map(str::to_owned)
        })
        .unwrap_or_else(|| index.to_string())
}

/// Hyprland's events for what changed from `prev` to `next`, in the order
/// Hyprland says them (monitors, workspaces, focus, windows, keyboard).
pub fn between(prev: &Value, next: &Value) -> Vec<String> {
    let mut ev = Vec::new();
    let names = |s: &Value| -> Vec<String> {
        outputs(s)
            .iter()
            .filter_map(|o| o["name"].as_str().map(str::to_owned))
            .collect()
    };
    let (before, after) = (names(prev), names(next));
    for (i, n) in after.iter().enumerate() {
        if !before.contains(n) {
            ev.push(format!("monitoradded>>{n}"));
            ev.push(format!("monitoraddedv2>>{i},{n},{n}"));
        }
    }
    for (i, n) in before.iter().enumerate() {
        if !after.contains(n) {
            ev.push(format!("monitorremoved>>{n}"));
            ev.push(format!("monitorremovedv2>>{i},{n},{n}"));
        }
    }
    // Workspaces by their Hyprland id: made, gone, moved to another
    // monitor (its own went), renamed (dynamic: its place on its output
    // changed as one before it came or went). An id that changes (fixed
    // workspaces turned dynamic, or back) is one workspace gone and another
    // made, as Hyprland would say it.
    let (wb, wa) = (existing(prev), existing(next));
    for (id, (_, name)) in &wb {
        if !wa.contains_key(id) {
            ev.push(format!("destroyworkspace>>{name}"));
            ev.push(format!("destroyworkspacev2>>{id},{name}"));
        }
    }
    for (id, (out, name)) in &wa {
        match wb.get(id) {
            None => {
                ev.push(format!("createworkspace>>{name}"));
                ev.push(format!("createworkspacev2>>{id},{name}"));
            }
            Some((old_out, old_name)) => {
                if old_name != name {
                    ev.push(format!("renameworkspace>>{id},{name}"));
                }
                if old_out != out {
                    ev.push(format!("moveworkspace>>{name},{out}"));
                    ev.push(format!("moveworkspacev2>>{id},{name},{out}"));
                }
            }
        }
    }
    let (fb, fa) = (focused(prev), focused(next));
    if let Some((out, id, name)) = &fa {
        let moved_monitor = fb.as_ref().is_none_or(|b| &b.0 != out);
        let moved_workspace = fb.as_ref().is_none_or(|b| b.1 != *id || b.2 != *name);
        if moved_workspace {
            ev.push(format!("workspace>>{name}"));
            ev.push(format!("workspacev2>>{id},{name}"));
        }
        if moved_monitor {
            ev.push(format!("focusedmon>>{out},{name}"));
            ev.push(format!("focusedmonv2>>{out},{id}"));
        }
    }
    let (b, a) = (by_id(prev), by_id(next));
    let focus = |s: &Value| s["focus"]["window"].as_str().map(str::to_owned);
    let (fwb, fwa) = (focus(prev), focus(next));
    if fwb != fwa {
        match fwa
            .as_ref()
            .and_then(|id| a.get(id).copied().or(Some(&next["focus"])))
        {
            Some(w) => {
                let id = fwa.as_deref().unwrap_or("");
                let class = w["app_id"].as_str().unwrap_or("");
                let title = w["title"].as_str().unwrap_or("");
                ev.push(format!("activewindow>>{class},{title}"));
                ev.push(format!("activewindowv2>>{}", bare(&address(id))));
            }
            None => {
                ev.push("activewindow>>,".into());
                ev.push("activewindowv2>>".into());
            }
        }
    }
    let full = |s: &Value| s["focus"]["fullscreen"] == true;
    if full(prev) != full(next) {
        ev.push(format!("fullscreen>>{}", u8::from(full(next))));
    }
    for (id, w) in &a {
        let addr = address(id);
        let addr = bare(&addr);
        let class = w["app_id"].as_str().unwrap_or("");
        let title = w["title"].as_str().unwrap_or("");
        match b.get(id) {
            None => ev.push(format!(
                "openwindow>>{addr},{},{class},{title}",
                ws_name(next, w)
            )),
            Some(old) => {
                let ws_id = crate::model::window_workspace_id(next, w);
                if ws_id != crate::model::window_workspace_id(prev, old)
                    || old["output"] != w["output"]
                {
                    let name = ws_name(next, w);
                    ev.push(format!("movewindow>>{addr},{name}"));
                    ev.push(format!("movewindowv2>>{addr},{ws_id},{name}"));
                }
                if old["title"] != w["title"] {
                    ev.push(format!("windowtitle>>{addr}"));
                    ev.push(format!("windowtitlev2>>{addr},{title}"));
                }
                if old["floating"] != w["floating"] {
                    ev.push(format!(
                        "changefloatingmode>>{addr},{}",
                        u8::from(w["floating"] == true)
                    ));
                }
                if old["minimized"] != w["minimized"] {
                    ev.push(format!(
                        "minimized>>{addr},{}",
                        u8::from(w["minimized"] == true)
                    ));
                }
            }
        }
    }
    for id in b.keys() {
        if !a.contains_key(id) {
            ev.push(format!("closewindow>>{}", bare(&address(id))));
        }
    }
    let (ub, ua) = (urgent(prev), urgent(next));
    for id in ua.difference(&ub) {
        ev.push(format!("urgent>>{}", bare(&address(id))));
    }
    // Not Hyprland's: metator's mode or the tiling layout changed (Super+Space,
    // the layout keys). Hyprland has no such event; a VictiDE look's page
    // that shows `general:layout` reads it again on it.
    let mode = |s: &Value| (s["mode"].clone(), s["layout"].clone());
    if !prev["mode"].is_null() && mode(prev) != mode(next) && !next["mode"].is_null() {
        ev.push(format!(
            "victimode>>{},{}",
            next["mode"].as_str().unwrap_or(""),
            next["layout"].as_str().unwrap_or("")
        ));
    }
    // The active layout, by its index and by its name, and the list it is
    // one of: a layout added, taken out or moved changes what the index
    // means (`us` → `de,us` keeps index 0 and types German now), and a
    // look's indicator reads the keyboard again on this event only.
    let layout = |s: &Value| {
        let k = &s["keyboard"];
        (k["layout"].clone(), k["name"].clone(), k["layouts"].clone())
    };
    if layout(prev) != layout(next) && !next["keyboard"].is_null() {
        ev.push(format!(
            "activelayout>>victi-keyboard,{}",
            next["keyboard"]["name"].as_str().unwrap_or("")
        ));
    }
    ev
}
