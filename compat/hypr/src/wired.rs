//! Hyprland's options that are the person's VictiDE settings: what a
//! shell's settings page reads with `getoption` comes from metator.toml and
//! limen.toml, and what it sets (`keyword`, `eval hl.config({…})`) is
//! written there, one key at a time and only when it changed. A page that
//! sends every option with any change (Vitreus's Settings > Hyprland) so
//! writes only the one the person moved. The idle times (`victi-idle`) are
//! shell.toml's `[lock]`.
//!
//! What is written is held to the key's range in victi-config's schema;
//! the file keeps its comments and order (toml_edit), and one that does
//! not parse is left as it is.

use toml_edit::{DocumentMut, Item, Table, Value as TomlValue};

/// One Hyprland option and the VictiDE key it is.
pub struct Wired {
    /// Hyprland's name (`general:gaps_in`).
    pub hypr: &'static str,
    /// The anchor its value follows in `hl.config({…})` (the table it is
    /// in when the key's name is not enough: `enabled` is blur's too).
    anchor: Option<&'static str>,
    /// Its key in `hl.config({…})`.
    lua_key: &'static str,
    pub file: &'static str,
    /// The VictiDE keys (a table path and the key): more than one when one
    /// Hyprland option is several of VictiDE's (sensitivity: the mouse's
    /// and the touchpad's).
    keys: &'static [(&'static [&'static str], &'static str)],
    kind: Kind,
}

#[derive(Clone, Copy)]
enum Kind {
    /// Hyprland's number is VictiDE's times `scale`, held to `min..=max`.
    Number {
        default: f64,
        scale: f64,
        min: f64,
        max: f64,
    },
    Bool {
        default: bool,
    },
    /// Hyprland's `follow_mouse` (0 off, 1 to 3 on) as VictiDE's bool.
    Follow,
}

pub const WIRED: &[Wired] = &[
    Wired {
        hypr: "general:gaps_in",
        anchor: None,
        lua_key: "gaps_in",
        file: "metator.toml",
        keys: &[(&["columns"], "gap")],
        // Hyprland's gaps_in is half the gap between two windows.
        kind: Kind::Number {
            default: 8.0,
            scale: 0.5,
            min: 0.0,
            max: 512.0,
        },
    },
    Wired {
        hypr: "decoration:rounding",
        anchor: None,
        lua_key: "rounding",
        file: "metator.toml",
        keys: &[(&["effects"], "corner_radius")],
        kind: Kind::Number {
            default: 0.0,
            scale: 1.0,
            min: 0.0,
            max: 64.0,
        },
    },
    Wired {
        hypr: "animations:enabled",
        anchor: Some("animations"),
        lua_key: "enabled",
        file: "limen.toml",
        keys: &[(&["motion"], "enabled")],
        kind: Kind::Bool { default: true },
    },
    Wired {
        hypr: "input:sensitivity",
        anchor: None,
        lua_key: "sensitivity",
        file: "limen.toml",
        keys: &[
            (&["input", "pointer"], "accel_speed"),
            (&["input", "touchpad"], "accel_speed"),
        ],
        kind: Kind::Number {
            default: 0.0,
            scale: 1.0,
            min: -1.0,
            max: 1.0,
        },
    },
    Wired {
        hypr: "input:follow_mouse",
        anchor: None,
        lua_key: "follow_mouse",
        file: "metator.toml",
        keys: &[(&["focus"], "follows_mouse")],
        kind: Kind::Follow,
    },
    Wired {
        hypr: "input:touchpad:natural_scroll",
        anchor: Some("touchpad"),
        lua_key: "natural_scroll",
        file: "limen.toml",
        keys: &[(&["input", "touchpad"], "natural_scroll")],
        kind: Kind::Bool { default: true },
    },
];

/// Its value as Hyprland says it.
#[derive(Debug, Clone, PartialEq)]
pub enum HyprValue {
    Int(i64),
    Float(f64),
    Bool(bool),
}

fn item_at<'a>(doc: &'a DocumentMut, path: &[&str], key: &str) -> Option<&'a Item> {
    let mut t: &dyn toml_edit::TableLike = doc.as_table();
    for p in path {
        t = t.get(p)?.as_table_like()?;
    }
    t.get(key)
}

fn number(item: Option<&Item>) -> Option<f64> {
    let v = item?.as_value()?;
    v.as_float().or_else(|| v.as_integer().map(|i| i as f64))
}

impl Wired {
    /// What the person's file says (its default when it says nothing).
    pub fn read(&self, text: Option<&str>) -> HyprValue {
        let doc = text.and_then(|t| t.parse::<DocumentMut>().ok());
        let (path, key) = self.keys[0];
        let item = doc.as_ref().and_then(|d| item_at(d, path, key));
        match self.kind {
            Kind::Number { default, scale, .. } => {
                let v = number(item).unwrap_or(default) * scale;
                if self.hypr == "input:sensitivity" {
                    HyprValue::Float(v)
                } else {
                    HyprValue::Int(v.round() as i64)
                }
            }
            Kind::Bool { default } => {
                HyprValue::Bool(item.and_then(Item::as_bool).unwrap_or(default))
            }
            Kind::Follow => {
                HyprValue::Int(i64::from(item.and_then(Item::as_bool).unwrap_or(false)))
            }
        }
    }

    /// The value `code` sets for it (`keyword` or `hl.config({…})`), if any.
    pub fn asked(&self, code: &str) -> Option<HyprValue> {
        let word = keyword_value(code, self.hypr)
            .or_else(|| lua_value(code, self.anchor, self.lua_key))?;
        match self.kind {
            Kind::Number { .. } => {
                let n: f64 = word.parse().ok()?;
                Some(if self.hypr == "input:sensitivity" {
                    HyprValue::Float(n)
                } else {
                    HyprValue::Int(n.round() as i64)
                })
            }
            Kind::Bool { .. } => match word.as_str() {
                "true" | "1" | "yes" | "on" => Some(HyprValue::Bool(true)),
                "false" | "0" | "no" | "off" => Some(HyprValue::Bool(false)),
                _ => None,
            },
            Kind::Follow => word
                .parse::<i64>()
                .ok()
                .map(|n| HyprValue::Int(n.clamp(0, 3))),
        }
    }

    /// `text` (the file, or none) with the value set, or why not.
    pub fn write(&self, text: Option<&str>, v: &HyprValue) -> Result<String, String> {
        let fresh = new_file(self.file);
        let mut doc: DocumentMut = text
            .unwrap_or(&fresh)
            .parse()
            .map_err(|e| format!("{} does not parse, left as it is: {e}", self.file))?;
        let new: TomlValue = match (self.kind, v) {
            (
                Kind::Number {
                    scale, min, max, ..
                },
                HyprValue::Int(n),
            ) => TomlValue::from((*n as f64 / scale).clamp(min, max)),
            (
                Kind::Number {
                    scale, min, max, ..
                },
                HyprValue::Float(n),
            ) => TomlValue::from(((n / scale).clamp(min, max) * 100.0).round() / 100.0),
            (Kind::Bool { .. }, HyprValue::Bool(b)) => TomlValue::from(*b),
            (Kind::Follow, HyprValue::Int(n)) => TomlValue::from(*n > 0),
            _ => return Err(format!("{}: not a value it takes", self.hypr)),
        };
        for (path, key) in self.keys {
            let mut t: &mut Table = doc.as_table_mut();
            for p in *path {
                let entry = t.entry(p).or_insert_with(|| {
                    let mut nt = Table::new();
                    nt.set_implicit(path.len() > 1 && *p == path[0]);
                    Item::Table(nt)
                });
                t = entry
                    .as_table_mut()
                    .ok_or_else(|| format!("{}: {p} is not a table, left as it is", self.file))?;
            }
            match t.get_mut(key).and_then(Item::as_value_mut) {
                Some(old) => {
                    let decor = old.decor().clone();
                    *old = new.clone();
                    *old.decor_mut() = decor;
                }
                None => {
                    t.insert(key, Item::Value(new.clone()));
                }
            }
        }
        Ok(doc.to_string())
    }
}

/// `general:gaps_in 5` (a `keyword`): the value after the option's name.
fn keyword_value(code: &str, name: &str) -> Option<String> {
    let rest = code.trim().strip_prefix(name)?;
    let rest = rest.trim_start_matches([' ', ',', '=']);
    let w: String = rest
        .chars()
        .take_while(|c| !c.is_whitespace() && *c != ',')
        .collect();
    (!w.is_empty()).then_some(w)
}

/// `key = value` in Hyprland's Lua table (after `anchor = {` when given),
/// the key a word of its own.
fn lua_value(code: &str, anchor: Option<&str>, key: &str) -> Option<String> {
    let mut from = 0;
    if let Some(a) = anchor {
        from = find_word(code, a, 0)?;
    }
    let at = find_word(code, key, from)?;
    let rest = code[at + key.len()..]
        .trim_start()
        .strip_prefix('=')?
        .trim_start();
    let w: String = rest
        .chars()
        .take_while(|c| !c.is_whitespace() && *c != ',' && *c != '}')
        .collect();
    (!w.is_empty()).then(|| w.trim_matches('"').to_owned())
}

fn find_word(code: &str, word: &str, from: usize) -> Option<usize> {
    let mut i = from;
    while let Some(p) = code.get(i..)?.find(word) {
        let at = i + p;
        let before = code[..at].chars().next_back();
        let after = code[at + word.len()..].chars().next();
        let part = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == ':');
        if !part(before) && !part(after) {
            return Some(at);
        }
        i = at + word.len();
    }
    None
}

/// `[lock]` of shell.toml in minutes: (lock after, screens off after).
pub fn idle_minutes(text: Option<&str>) -> (u32, u32) {
    let doc = text.and_then(|t| t.parse::<DocumentMut>().ok());
    let get = |key: &str, default: f64| {
        doc.as_ref()
            .and_then(|d| number(item_at(d, &["lock"], key)))
            .unwrap_or(default)
    };
    let m = |s: f64| (s.max(0.0) / 60.0).round() as u32;
    (
        m(get("idle_after", 300.0)),
        m(get("monitors_off_after", 600.0)),
    )
}

/// What a file that is not there yet starts as: a short header and its
/// `version` (victi-config's `new_file_text`), so that it holds only what
/// was changed and every other key keeps its default.
pub fn new_file(file: &str) -> String {
    let version = if file == "shell.toml" { 2 } else { 1 };
    let stem = file.trim_end_matches(".toml");
    format!(
        "# {file}: every key is optional; what is missing takes its default\n\
         # (`victi-config defaults {stem}` prints them all, with what each does).\n\
         # Unknown keys are an error, so a typo is noticed.\n\nversion = {version}\n"
    )
}

/// shell.toml with `[lock]` set to these minutes (0 never; at most a day).
pub fn set_idle_minutes(text: Option<&str>, lock: u32, off: u32) -> Result<String, String> {
    let fresh = new_file("shell.toml");
    let mut doc: DocumentMut = text
        .unwrap_or(&fresh)
        .parse()
        .map_err(|e| format!("shell.toml does not parse, left as it is: {e}"))?;
    let t = doc
        .as_table_mut()
        .entry("lock")
        .or_insert_with(|| Item::Table(Table::new()))
        .as_table_mut()
        .ok_or("shell.toml: lock is not a table, left as it is")?;
    for (key, min) in [("idle_after", lock), ("monitors_off_after", off)] {
        let v = TomlValue::from(i64::from(min.min(1440)) * 60);
        match t.get_mut(key).and_then(Item::as_value_mut) {
            Some(old) => {
                let decor = old.decor().clone();
                *old = v;
                *old.decor_mut() = decor;
            }
            None => {
                t.insert(key, Item::Value(v));
            }
        }
    }
    Ok(doc.to_string())
}
