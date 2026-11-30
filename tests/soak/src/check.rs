//! Invariants between limen's scene (debug `state`) and metator's
//! (`metator msg state`): every window in exactly one place, the focus the
//! same on both sides, the same outputs, workspaces as metator documents
//! them (one shown per output, one empty at the end).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

fn arr(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

/// Whether the two can be compared now: limen settled, not locked, no
/// overview or switcher (their windows are drawn elsewhere).
pub fn comparable(limen: &Value) -> bool {
    limen["settled"] == true
        && limen["lock"]["locked"] != true
        && !arr(&limen["shells"]).iter().any(|s| s["visible"] == true)
        && limen["wm"]["bound"] == true
}

/// Every disagreement found, in words.
pub fn consistency(limen: &Value, met: &Value) -> Vec<String> {
    let mut bad = Vec::new();
    // metator's settling oracle: with limen settled, no window is at the
    // limit of proposals metator sends without an outside change.
    let limit = met["settling"]["limit"].as_u64().unwrap_or(u64::MAX);
    if let Some(m) = met["settling"]["windows"].as_object() {
        for (id, n) in m {
            if n.as_u64().is_some_and(|n| n >= limit) {
                bad.push(format!(
                    "metator's settling: {id} is at the limit ({n} proposals without an outside change)"
                ));
            }
        }
    }
    // limen's windows that the window manager places, by identifier.
    let lw: BTreeMap<String, &Value> = arr(&limen["windows"])
        .iter()
        .filter(|w| w["mapped"] == true)
        .filter_map(|w| Some((w["identifier"].as_str()?.to_string(), w)))
        .collect();
    let all_limen: BTreeSet<String> = arr(&limen["windows"])
        .iter()
        .filter_map(|w| w["identifier"].as_str().map(String::from))
        .collect();
    let mw = arr(&met["windows"]);
    let mut seen = BTreeSet::new();
    for w in mw {
        let Some(id) = w["id"].as_str() else {
            bad.push(format!("a metator window without an id: {w}"));
            continue;
        };
        if !seen.insert(id.to_string()) {
            bad.push(format!("{id} is listed twice in metator's windows"));
        }
        if !all_limen.contains(id) {
            bad.push(format!(
                "metator lists {id} ({}) that limen does not have",
                w["app_id"]
            ));
        }
    }
    for (id, w) in &lw {
        if !seen.contains(id) {
            bad.push(format!(
                "limen's mapped window {id} ({}) is unknown to metator",
                w["app_id"]
            ));
        }
    }
    // Each window on exactly one workspace.
    let mut places: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for o in arr(&met["outputs"]) {
        let name = o["name"].as_str().unwrap_or("?");
        let ws = arr(&o["workspaces"]);
        let active = ws.iter().filter(|w| w["active"] == true).count();
        if active != 1 {
            bad.push(format!("output {name} shows {active} workspaces"));
        }
        if let Some(last) = ws.last()
            && last["occupied"] == true
        {
            bad.push(format!("output {name} has no empty workspace at the end"));
        }
        let n = ws.len();
        for (i, w) in ws.iter().enumerate() {
            if i + 1 < n && w["occupied"] != true && w["active"] != true && w["name"].is_null() {
                bad.push(format!(
                    "output {name}: workspace {} is empty, not shown and not the last",
                    w["index"]
                ));
            }
            let ids = arr(&w["window_ids"]);
            if (w["occupied"] == true) != !ids.is_empty() {
                bad.push(format!(
                    "output {name}: workspace {} says occupied={} with {} windows",
                    w["index"],
                    w["occupied"],
                    ids.len()
                ));
            }
            for id in ids {
                if let Some(id) = id.as_str() {
                    places
                        .entry(id.to_string())
                        .or_default()
                        .push(format!("{name}/{}", w["index"]));
                }
            }
        }
    }
    for w in mw {
        let Some(id) = w["id"].as_str() else { continue };
        let at = places.get(id).map_or(0, Vec::len);
        let everywhere = w["all_workspaces"] == true;
        let scratch = w["scratchpad"] == true;
        if at == 0 && !scratch && !everywhere {
            bad.push(format!("{id} ({}) is on no workspace", w["app_id"]));
        }
        if at > 1 && !everywhere {
            bad.push(format!("{id} ({}) is on {:?}", w["app_id"], places[id]));
        }
    }
    // Focus: what metator says against the focus limen was given.
    let met_focus = met["focus"]["window"].as_str().map(String::from);
    let wm_focus_node = limen["wm"]["focus"]["window"].as_u64();
    let limen_wm_focus = wm_focus_node.and_then(|node| {
        arr(&limen["windows"])
            .iter()
            .find(|w| w["id"].as_u64() == Some(node))
            .and_then(|w| w["identifier"].as_str().map(String::from))
    });
    let focus_elsewhere =
        limen["wm"]["focus"]["layer"].is_number() || limen["wm"]["focus"]["shell"].is_number();
    if !focus_elsewhere && met_focus != limen_wm_focus {
        bad.push(format!(
            "focus: metator says {met_focus:?}, limen was told {limen_wm_focus:?}"
        ));
    }
    // limen's keyboard focus follows its WM focus for a mapped window, unless
    // a layer surface (launcher, bar) has the keyboard.
    let kb: Vec<&Value> = arr(&limen["windows"])
        .iter()
        .filter(|w| w["focused"] == true)
        .collect();
    if kb.len() > 1 {
        bad.push(format!("{} windows have the keyboard", kb.len()));
    }
    let layer_kb = arr(&limen["layers"]).iter().any(|l| l["focused"] == true);
    if let Some(id) = &limen_wm_focus
        && !layer_kb
        && !focus_elsewhere
        && lw.contains_key(id)
        && kb.first().and_then(|w| w["identifier"].as_str()) != Some(id.as_str())
    {
        bad.push(format!(
            "limen's keyboard is on {:?}, its window-manager focus on {id}",
            kb.first().map(|w| w["identifier"].clone())
        ));
    }
    // Shown or not: the same on both sides.
    for w in mw {
        let Some(id) = w["id"].as_str() else { continue };
        if let Some(l) = lw.get(id) {
            let lv = l["visible"] == true;
            let mv = w["visible"] == true;
            if lv != mv {
                bad.push(format!(
                    "{id} ({}): metator visible={mv}, limen visible={lv}",
                    w["app_id"]
                ));
            }
        }
    }
    // The same outputs.
    let lo: BTreeSet<String> = arr(&limen["outputs"])
        .iter()
        .filter_map(|o| o["name"].as_str().map(String::from))
        .collect();
    let mo: BTreeSet<String> = arr(&met["outputs"])
        .iter()
        .filter_map(|o| o["name"].as_str().map(String::from))
        .collect();
    if lo != mo {
        bad.push(format!("outputs: limen {lo:?}, metator {mo:?}"));
    }
    bad
}

/// The windows with a decoration (frames on) that have none, while frames are expected.
pub fn frameless(limen: &Value) -> Vec<String> {
    arr(&limen["windows"])
        .iter()
        .filter(|w| w["mapped"] == true && w["visible"] == true)
        .filter(|w| arr(&w["decorations"]).is_empty())
        .filter_map(|w| w["app_id"].as_str().map(String::from))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn agreeing_states_pass() {
        let limen = json!({
            "settled": true, "lock": {"locked": false}, "shells": [], "wm": {"bound": true, "focus": {"window": 3}},
            "windows": [{"id": 3, "identifier": "limen-window-1", "app_id": "a", "mapped": true, "visible": true, "focused": true}],
            "layers": [], "outputs": [{"name": "HEADLESS-1"}]
        });
        let met = json!({
            "focus": {"window": "limen-window-1"},
            "windows": [{"id": "limen-window-1", "app_id": "a", "visible": true}],
            "outputs": [{"name": "HEADLESS-1", "workspaces": [
                {"index": 1, "active": true, "occupied": true, "name": null, "window_ids": ["limen-window-1"]},
                {"index": 2, "active": false, "occupied": false, "name": null, "window_ids": []}
            ]}]
        });
        assert!(
            consistency(&limen, &met).is_empty(),
            "{:?}",
            consistency(&limen, &met)
        );
        let mut m2 = met.clone();
        m2["focus"]["window"] = json!("limen-window-9");
        assert_eq!(consistency(&limen, &m2).len(), 1);
    }
}
