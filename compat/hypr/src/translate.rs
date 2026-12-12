//! A Hyprland request (`hyprctl monitors -j`, `dispatch …`, `keyword …`)
//! answered from metator: queries from its state, commands as its actions.
//!
//! What metator cannot do yet is answered "not yet: …" and fails, which is
//! what a shell asking `hyprctl` on another desktop has to be ready for.

use crate::model;
use serde_json::{Value, json};

/// One request: its words (the first is the command) and whether JSON was asked.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub json: bool,
    pub words: Vec<String>,
}

/// What a request comes to: the text printed and whether it succeeded.
#[derive(Debug, Clone, PartialEq)]
pub struct Reply {
    pub text: String,
    pub ok: bool,
}

impl Reply {
    fn ok(text: impl Into<String>) -> Reply {
        Reply {
            text: text.into(),
            ok: true,
        }
    }
    fn fail(text: impl Into<String>) -> Reply {
        Reply {
            text: text.into(),
            ok: false,
        }
    }
    fn not_yet(what: &str) -> Reply {
        Reply::fail(format!("not yet: {what}\n"))
    }
}

/// The desktop the requests are answered from.
pub trait Desktop {
    /// metator's state.
    fn state(&mut self) -> Result<Value, String>;
    /// A metator action (`focus-workspace 3`).
    fn action(&mut self, words: &[String]) -> Result<(), String>;
    /// `victi-shell msg …` (the session menu, night light).
    fn shell(&mut self, words: &[String]) -> Result<(), String>;
    /// A VictiDE settings file's text (`metator.toml`, `limen.toml`), if there is one.
    fn config(&mut self, file: &str) -> Option<String>;
    /// Writes a VictiDE settings file (the options that are the person's
    /// settings: `crate::wired`).
    fn write_config(&mut self, file: &str, text: &str) -> Result<(), String> {
        let _ = (file, text);
        Err("no settings files here".into())
    }
    /// Said once a reload was asked (the event socket says `configreloaded>>`).
    fn reloaded(&mut self) {}
    /// What a program started with `exec` keeps of the asker's environment
    /// (`cmd` is what it runs): the compat PATH and the Hyprland instance,
    /// so what the shell starts (its own helpers, which call `pleamar` and
    /// `hyprctl` again) finds them; nothing for anything else.
    fn exec_env(&self, cmd: &str) -> Vec<(String, String)> {
        let _ = cmd;
        Vec::new()
    }
    /// Where the asker was started from, if recently (`VICTI_LAUNCH_OUTPUT`
    /// and `VICTI_LAUNCH_TIME` in its environment, metator's `launch.rs`):
    /// the output and the time as given. A look's scene starts `hyprctl`
    /// with them: the output of its surface pressed or typed into.
    fn launched_from(&self) -> Option<(String, String)> {
        None
    }
    /// Now, in milliseconds since the Unix epoch.
    fn now_ms(&self) -> u128 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis())
    }
    /// The `gaps_out` asked for before (kept by the daemon, which lives as
    /// long as the look; a `hyprctl` alone knows none).
    fn gaps_kept(&mut self) -> Gaps {
        Gaps::default()
    }
    /// Keeps the `gaps_out` asked for so far.
    fn keep_gaps(&mut self, gaps: Gaps) {
        let _ = gaps;
    }
    /// The `general:layout` the shell was last told or last set (kept
    /// beside the sockets, as `hyprctl` alone remembers nothing).
    fn layout_seen(&mut self) -> Option<String> {
        None
    }
    fn see_layout(&mut self, layout: &str) {
        let _ = layout;
    }
    /// metator's `set-palette NAME=#rrggbb...` (the window frames' colours).
    fn palette(&mut self, pairs: &[String]) -> Result<(), String> {
        let _ = pairs;
        Err("no set-palette".into())
    }
}

/// Hyprland's `general:layout` as VictiDE has it: metator's mode
/// (`scrolling`, `tiling`, `stacking`), one for the whole system.
fn layout_now(d: &mut dyn Desktop) -> String {
    d.state()
        .ok()
        .and_then(|s| s["mode"].as_str().map(str::to_owned))
        .unwrap_or_else(|| "scrolling".into())
}

/// The metator actions for a `general:layout`: a mode, or one of
/// Hyprland's tiling layouts (tiling mode with that layout). `None`: no
/// VictiDE meaning.
pub fn layout_actions(layout: &str) -> Option<Vec<Vec<&'static str>>> {
    Some(match layout {
        "scrolling" => vec![vec!["set-mode", "scrolling"]],
        "tiling" => vec![vec!["set-mode", "tiling"]],
        "stacking" | "floating" => vec![vec!["set-mode", "stacking"]],
        "dwindle" => vec![vec!["set-mode", "tiling"], vec!["set-layout", "dwindle"]],
        "master" => vec![
            vec!["set-mode", "tiling"],
            vec!["set-layout", "master-stack"],
        ],
        "monocle" => vec![vec!["set-mode", "tiling"], vec!["set-layout", "monocle"]],
        _ => return None,
    })
}

/// A Hyprland colour (`rgba(RRGGBBAA)`, `rgb(RRGGBB)`, `0xAARRGGBB`) as
/// `#rrggbb`.
fn hypr_colour(c: &str) -> Option<String> {
    let c = c.trim().trim_matches('"');
    let hex = if let Some(v) = c.strip_prefix("rgba(").or_else(|| c.strip_prefix("rgb(")) {
        v.trim_end_matches(')').get(..6)?.to_owned()
    } else {
        c.strip_prefix("0x")?.get(2..8)?.to_owned()
    };
    hex.chars()
        .all(|x| x.is_ascii_hexdigit())
        .then(|| format!("#{}", hex.to_ascii_lowercase()))
}

/// The frames' palette for the border colours an `eval`/`keyword` sets:
/// `col.active_border` (its first colour; a gradient's others are not
/// drawn) as `border_active` and `accent`, `col.inactive_border` as
/// `border_inactive`.
pub fn border_colours(code: &str) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    let first = |v: &Lua| -> Option<String> {
        match v {
            Lua::Table(_) => v
                .get("colors")
                .and_then(|c| c.get("1"))
                .or_else(|| v.get("1"))
                .and_then(|c| hypr_colour(&c.text())),
            other => other.text().split_whitespace().find_map(hypr_colour),
        }
    };
    let t = code.trim();
    for (key, names) in [
        (
            "general:col.active_border",
            &["border_active", "accent"][..],
        ),
        ("general:col.inactive_border", &["border_inactive"][..]),
    ] {
        if let Some(v) = t.strip_prefix(key)
            && let Some(c) = v.split_whitespace().find_map(hypr_colour)
        {
            out.extend(names.iter().map(|n| (*n, c.clone())));
        }
    }
    let mut rest = t;
    while let Some(at) = rest.find("hl.config(") {
        rest = &rest[at + "hl.config(".len()..];
        let mut r = LuaReader {
            s: rest.as_bytes(),
            at: 0,
        };
        let Some(v) = r.value() else { continue };
        let Some(col) = v.get("general").and_then(|g| g.get("col")) else {
            continue;
        };
        if let Some(c) = col.get("active_border").and_then(first) {
            out.push(("border_active", c.clone()));
            out.push(("accent", c));
        }
        if let Some(c) = col.get("inactive_border").and_then(first) {
            out.push(("border_inactive", c));
        }
    }
    out
}

/// The `general:layout` an `eval`/`keyword` sets, if any.
pub fn layout_in(code: &str) -> Option<String> {
    let t = code.trim();
    if let Some(v) = t.strip_prefix("general:layout") {
        let v = v.trim().trim_matches('"');
        return (!v.is_empty()).then(|| v.to_owned());
    }
    let mut rest = t;
    while let Some(at) = rest.find("hl.config(") {
        rest = &rest[at + "hl.config(".len()..];
        let mut r = LuaReader {
            s: rest.as_bytes(),
            at: 0,
        };
        if let Some(v) = r.value()
            && let Some(l) = v.get("general").and_then(|g| g.get("layout"))
        {
            return Some(l.text());
        }
    }
    None
}

/// The room round the windows a shell asked for, as Hyprland keeps it: the
/// global `gaps_out` and each monitor's own (a workspace rule `m[NAME]`),
/// which wins over the global one there. Top, right, bottom, left.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Gaps {
    pub global: Option<[i64; 4]>,
    pub rules: std::collections::BTreeMap<String, [i64; 4]>,
}

/// A number of metator.toml (`key = N`, the first line that sets it), or
/// `default`.
fn metator_number(d: &mut dyn Desktop, key: &str, default: f64) -> f64 {
    d.config("metator.toml")
        .unwrap_or_default()
        .lines()
        .find_map(|l| {
            let l = l.trim();
            let v = l.strip_prefix(key)?.trim_start().strip_prefix('=')?;
            v.split('#').next()?.trim().parse::<f64>().ok()
        })
        .unwrap_or(default)
}

/// `hyprctl`'s command line: flags (`-j`, `--batch`, `-i`, `-q`, `-r`)
/// anywhere before the command, then the command and its words.
pub fn parse_cli(args: &[String]) -> Result<(Vec<Request>, bool), String> {
    let mut json = false;
    let mut quiet = false;
    let mut batch = None;
    let mut rest = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if !rest.is_empty() {
            // After the command, `-j` still counts (`hyprctl monitors -j`),
            // the rest are its words.
            if a == "-j" {
                json = true;
            } else {
                rest.push(a.clone());
            }
            continue;
        }
        match a.as_str() {
            "-j" => json = true,
            "-q" | "--quiet" => quiet = true,
            "-r" | "--refresh" => {}
            "-i" | "--instance" => {
                it.next();
            }
            "--batch" => batch = Some(it.next().cloned().ok_or("--batch wants its commands")?),
            _ => rest.push(a.clone()),
        }
    }
    let requests = match batch {
        Some(b) => split_batch(&b, json),
        None if rest.is_empty() => return Err("no command".into()),
        None => vec![Request { json, words: rest }],
    };
    Ok((requests, quiet))
}

fn split_batch(text: &str, json: bool) -> Vec<Request> {
    text.split(';')
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .map(|c| {
            let (json, c) = flags(c, json);
            Request {
                json,
                words: words_of(c),
            }
        })
        .collect()
}

/// `j/monitors`: the flags before a slash, as Hyprland's socket takes them.
fn flags(text: &str, json: bool) -> (bool, &str) {
    let head = text.split_whitespace().next().unwrap_or("");
    match head.split_once('/') {
        Some((f, _)) if f.chars().all(|c| "jarq*".contains(c)) => {
            (json || f.contains('j'), &text[f.len() + 1..])
        }
        _ => (json, text),
    }
}

/// Words split at spaces, but a dispatcher's or an `eval`'s argument kept
/// whole (it is code, with spaces of its own).
fn words_of(text: &str) -> Vec<String> {
    let text = text.trim();
    let (head, tail) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    match head {
        // A Lua dispatcher is one word, spaces and all.
        "dispatch" if tail.trim().starts_with("hl.") => {
            vec![head.to_owned(), tail.trim().to_owned()]
        }
        "dispatch" => {
            let tail = tail.trim();
            let (name, arg) = tail.split_once(char::is_whitespace).unwrap_or((tail, ""));
            let mut w = vec![head.to_owned(), name.to_owned()];
            if !arg.trim().is_empty() {
                w.push(arg.trim().to_owned());
            }
            w
        }
        "eval" | "keyword" if !tail.trim().is_empty() => {
            vec![head.to_owned(), tail.trim().to_owned()]
        }
        _ => text.split_whitespace().map(str::to_owned).collect(),
    }
}

/// A message on Hyprland's request socket: `j/monitors`, `dispatch …`,
/// `[[BATCH]]a;b`.
pub fn parse_wire(msg: &str) -> Vec<Request> {
    let msg = msg.trim_end_matches(['\0', '\n']);
    if let Some(b) = msg.strip_prefix("[[BATCH]]") {
        return split_batch(b, false);
    }
    let (json, rest) = flags(msg, false);
    vec![Request {
        json,
        words: words_of(rest),
    }]
}

/// Answers a request.
pub fn answer(req: &Request, d: &mut dyn Desktop) -> Reply {
    let Some(cmd) = req.words.first() else {
        return Reply::fail("no command\n");
    };
    let args = &req.words[1..];
    let state = |d: &mut dyn Desktop| d.state();
    let shown = |v: Value, text: fn(&Value) -> String| {
        if req.json {
            Reply::ok(format!("{v}\n"))
        } else {
            Reply::ok(text(&v))
        }
    };
    match cmd.as_str() {
        "monitors" | "workspaces" | "clients" | "activewindow" | "activeworkspace" | "devices"
        | "cursorpos" => {
            let s = match state(d) {
                Ok(s) => s,
                Err(e) => return Reply::fail(format!("{e}\n")),
            };
            match cmd.as_str() {
                "monitors" => shown(model::monitors(&s), model::monitors_text),
                "workspaces" => shown(model::workspaces(&s), model::workspaces_text),
                "clients" => shown(model::clients(&s), model::clients_text),
                "activewindow" if req.json => Reply::ok(format!("{}\n", model::active_window(&s))),
                "activewindow" => Reply::ok(model::active_window_text(&s)),
                "activeworkspace" if req.json => {
                    Reply::ok(format!("{}\n", model::active_workspace_json(&s)))
                }
                "activeworkspace" => Reply::ok(model::active_workspace_text(&s)),
                "devices" => {
                    let limen = d.config("limen.toml");
                    let v = model::devices(&s, limen.as_deref());
                    if req.json {
                        Reply::ok(format!("{v}\n"))
                    } else {
                        Reply::ok(model::devices_text(&v))
                    }
                }
                _ => match model::cursor(&s) {
                    Some((x, y)) if req.json => {
                        Reply::ok(format!("{}\n", json!({"x": x as i64, "y": y as i64})))
                    }
                    Some((x, y)) => Reply::ok(format!("{}, {}\n", x as i64, y as i64)),
                    None => Reply::not_yet("cursorpos: metator does not say where the pointer is"),
                },
            }
        }
        "layers" => Reply::ok(if req.json { "{}\n" } else { "" }),
        "version" => {
            if req.json {
                Reply::ok(format!(
                    "{}\n",
                    json!({"branch": "", "commit": "", "version": "0.0.0", "tag": "victi-hypr",
                           "flags": [], "note": "hyprctl stand-in answered from metator (VictiDE)"})
                ))
            } else {
                Reply::ok(
                    "victi-hypr: hyprctl stand-in answered from metator (VictiDE, pleamar compatibility mode)\n",
                )
            }
        }
        "getoption" => getoption(args.first().map_or("", String::as_str), req.json, d),
        "victi-idle" => idle(args, d),
        "dispatch" => dispatch(args, d),
        "switchxkblayout" => switch_layout(args, d),
        "keyword" => setting(&args.join(" "), d),
        "eval" => setting(&args.join(" "), d),
        "reload" => {
            d.reloaded();
            Reply::ok("ok\n")
        }
        "plugin" if args.first().is_some_and(|a| a == "list") => Reply::ok(if req.json {
            "[]\n"
        } else {
            "no plugins loaded\n"
        }),
        "plugin" => Reply::not_yet("plugins: VictiDE's compositor loads none"),
        "submap" => Reply::ok("default\n"),
        "hyprsunset" => hyprsunset(args, d),
        "binds" => Reply::ok(if req.json { "[]\n" } else { "" }),
        "notify" => Reply::not_yet("notify: send a notification (notify-send) instead"),
        other => Reply::fail(format!("unknown request: {other}\n")),
    }
}

/// `victi-idle [LOCK OFF]`, VictiDE's own request: the minutes without
/// input after which the screen locks and the monitors go off (shell.toml's
/// `[lock]`), read, or set (0 never). For a shell look's idle page
/// (Vitreus's Settings > Idle), which set hypridle's times.
fn idle(args: &[String], d: &mut dyn Desktop) -> Reply {
    let text = d.config("shell.toml");
    match args {
        [] => {
            let (l, o) = crate::wired::idle_minutes(text.as_deref());
            Reply::ok(format!("{l} {o}\n"))
        }
        [l, o] => {
            let (Ok(l), Ok(o)) = (l.parse::<u32>(), o.parse::<u32>()) else {
                return Reply::fail("victi-idle LOCK OFF: minutes, 0 for never\n");
            };
            if crate::wired::idle_minutes(text.as_deref()) == (l.min(1440), o.min(1440)) {
                return Reply::ok("ok\n");
            }
            match crate::wired::set_idle_minutes(text.as_deref(), l, o)
                .and_then(|new| d.write_config("shell.toml", &new))
            {
                Ok(()) => Reply::ok("ok\n"),
                Err(e) => Reply::fail(format!("{e}\n")),
            }
        }
        _ => Reply::fail("victi-idle [LOCK OFF]: minutes, 0 for never\n"),
    }
}

/// An option's value as `getoption` gives it.
enum V {
    Int(i64),
    Float(f64),
    Bool(bool),
    Css([i64; 4]),
    Str(String),
}

/// `getoption NAME`: the options with a VictiDE meaning, read from
/// metator.toml and limen.toml (`crate::wired`); the others are Hyprland's
/// defaults.
fn getoption(name: &str, json: bool, d: &mut dyn Desktop) -> Reply {
    if let Some(w) = crate::wired::WIRED.iter().find(|w| w.hypr == name) {
        let text = d.config(w.file);
        let v = match w.read(text.as_deref()) {
            // Hyprland says gaps_in as a CSS gap, one value a side.
            crate::wired::HyprValue::Int(n) if name == "general:gaps_in" => V::Css([n; 4]),
            crate::wired::HyprValue::Int(n) => V::Int(n),
            crate::wired::HyprValue::Float(f) => V::Float(f),
            crate::wired::HyprValue::Bool(b) => V::Bool(b),
        };
        return getoption_reply(name, json, v);
    }
    let mut number = |key: &str, default: f64| metator_number(d, key, default);
    let v = match name {
        "general:gaps_out" => {
            let g = number("outer_gap", 8.0) as i64;
            V::Css([g, g, g, g])
        }
        "general:border_size" => V::Int(1),
        "decoration:screen_shader" => V::Str(String::new()),
        // metator's mode, and what the shell was told, so that the same
        // value sent back later (a page that sends every option with any
        // change) does not turn a mode chosen since back.
        "general:layout" => {
            let mode = layout_now(d);
            d.see_layout(&mode);
            V::Str(mode)
        }
        // The keyboard's xkb rules, as a keyboard of `devices` says them.
        "input:kb_layout" | "input:kb_variant" | "input:kb_options" => {
            let limen = d.config("limen.toml");
            let k = match d.state() {
                Ok(s) => model::devices(&s, limen.as_deref())["keyboards"][0].take(),
                Err(e) => return Reply::fail(format!("{e}\n")),
            };
            let field = name.trim_start_matches("input:kb_");
            V::Str(k[field].as_str().unwrap_or("").to_owned())
        }
        "decoration:blur:enabled" | "general:resize_on_border" => V::Bool(true),
        "general:allow_tearing" => V::Bool(false),
        "decoration:blur:size" => V::Int(8),
        "decoration:blur:passes" => V::Int(1),
        _ => return Reply::fail(format!("no such option: {name}\n")),
    };
    getoption_reply(name, json, v)
}

fn getoption_reply(name: &str, json: bool, v: V) -> Reply {
    Reply::ok(match (v, json) {
        (V::Int(n), true) => format!("{}\n", json!({"option": name, "int": n, "set": false})),
        (V::Int(n), false) => format!("int: {n}\nset: false\n"),
        (V::Float(f), true) => format!("{}\n", json!({"option": name, "float": f, "set": false})),
        (V::Float(f), false) => format!("float: {f:.6}\nset: false\n"),
        (V::Bool(b), true) => format!("{}\n", json!({"option": name, "bool": b, "set": false})),
        (V::Bool(b), false) => format!("bool: {b}\nset: false\n"),
        (V::Css(c), true) => {
            let css = format!("{} {} {} {}", c[0], c[1], c[2], c[3]);
            format!(
                "{}\n",
                json!({"option": name, "custom": css, "css": css, "set": false})
            )
        }
        (V::Css(c), false) => format!(
            "css gap data: {} {} {} {}\nset: false\n",
            c[0], c[1], c[2], c[3]
        ),
        (V::Str(s), true) => format!("{}\n", json!({"option": name, "str": s, "set": false})),
        (V::Str(s), false) => format!("str: {s}\nset: false\n"),
    })
}

// ---- dispatch --------------------------------------------------------

/// What a dispatcher asks for, from Hyprland's Lua form
/// (`hl.dsp.focus({ workspace = 3 })`) or its classic one (`workspace 3`).
#[derive(Debug, Clone, PartialEq)]
pub enum Dispatch {
    Exec(String),
    Workspace(String),
    FocusWindow(String),
    FocusMonitor(String),
    Close(Option<String>),
    Move {
        workspace: String,
        follow: bool,
        window: Option<String>,
    },
    /// 0 fullscreen, 1 maximized.
    Fullscreen(i64),
    ToggleFloating,
    Exit,
    Dpms(bool),
    /// An overview plugin's dispatcher (hyprexpo's `hyprexpo:expo`,
    /// Hyprspace's `overview:toggle`/`open`/`close`): metator's overview,
    /// toggled (`None`), opened or closed.
    Overview(Option<bool>),
    Unknown(String),
}

/// A Lua value as Hyprland's Lua dispatchers take them.
#[derive(Debug, Clone, PartialEq)]
enum Lua {
    Str(String),
    Num(f64),
    Bool(bool),
    Word(String),
    Table(Vec<(String, Lua)>),
}

impl Lua {
    fn text(&self) -> String {
        match self {
            Lua::Str(s) | Lua::Word(s) => s.clone(),
            Lua::Num(n) if n.fract() == 0.0 => format!("{}", *n as i64),
            Lua::Num(n) => n.to_string(),
            Lua::Bool(b) => b.to_string(),
            Lua::Table(_) => String::new(),
        }
    }
    fn get(&self, key: &str) -> Option<&Lua> {
        match self {
            Lua::Table(t) => t.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
}

struct LuaReader<'a> {
    s: &'a [u8],
    at: usize,
}

impl LuaReader<'_> {
    fn space(&mut self) {
        while self.at < self.s.len() && self.s[self.at].is_ascii_whitespace() {
            self.at += 1;
        }
    }
    fn eat(&mut self, c: u8) -> bool {
        self.space();
        if self.s.get(self.at) == Some(&c) {
            self.at += 1;
            true
        } else {
            false
        }
    }
    fn value(&mut self) -> Option<Lua> {
        self.space();
        match *self.s.get(self.at)? {
            b'"' | b'\'' => self.string().map(Lua::Str),
            b'{' => {
                self.at += 1;
                let mut t = Vec::new();
                let mut n = 0;
                loop {
                    if self.eat(b'}') {
                        return Some(Lua::Table(t));
                    }
                    self.space();
                    let start = self.at;
                    let key = self.word();
                    if !key.is_empty() && self.eat(b'=') {
                        t.push((key, self.value()?));
                    } else {
                        self.at = start;
                        n += 1;
                        t.push((n.to_string(), self.value()?));
                    }
                    if !self.eat(b',') && !self.eat(b';') {
                        return self.eat(b'}').then_some(Lua::Table(t));
                    }
                }
            }
            _ => {
                let w = self.word();
                if w.is_empty() {
                    return None;
                }
                Some(match w.as_str() {
                    "true" => Lua::Bool(true),
                    "false" => Lua::Bool(false),
                    _ => w.parse().map(Lua::Num).unwrap_or(Lua::Word(w)),
                })
            }
        }
    }
    fn word(&mut self) -> String {
        let start = self.at;
        while self.at < self.s.len()
            && (self.s[self.at].is_ascii_alphanumeric() || b"_.-+".contains(&self.s[self.at]))
        {
            self.at += 1;
        }
        String::from_utf8_lossy(&self.s[start..self.at]).into_owned()
    }
    /// A Lua string literal (`%q`'s: `\"`, `\\`, `\n`, a backslash-newline).
    fn string(&mut self) -> Option<String> {
        let q = self.s[self.at];
        self.at += 1;
        let mut out = Vec::new();
        while let Some(&c) = self.s.get(self.at) {
            self.at += 1;
            if c == q {
                return Some(String::from_utf8_lossy(&out).into_owned());
            }
            if c == b'\\' {
                let e = *self.s.get(self.at)?;
                self.at += 1;
                out.push(match e {
                    b'n' | b'\n' => b'\n',
                    b't' => b'\t',
                    b'r' => b'\r',
                    b'0' => 0,
                    o => o,
                });
            } else {
                out.push(c);
            }
        }
        None
    }
}

/// `hl.dsp.NAME(ARGS)`: its name after `hl.dsp.` and its first argument.
fn lua_call(text: &str) -> Option<(String, Option<Lua>)> {
    let t = text.trim().strip_prefix("hl.dsp.")?;
    let open = t.find('(')?;
    let name = t[..open].trim().to_owned();
    let mut r = LuaReader {
        s: &t.as_bytes()[open + 1..],
        at: 0,
    };
    if r.eat(b')') {
        return Some((name, None));
    }
    let v = r.value()?;
    Some((name, Some(v)))
}

/// A dispatcher from `dispatch`'s words.
pub fn parse_dispatch(args: &[String]) -> Dispatch {
    let joined = args.join(" ");
    if let Some((name, arg)) = lua_call(&joined) {
        let field = |k: &str| arg.as_ref().and_then(|a| a.get(k)).map(Lua::text);
        return match name.as_str() {
            "exec_cmd" => Dispatch::Exec(arg.map(|a| a.text()).unwrap_or_default()),
            "focus" => {
                if let Some(w) = field("workspace") {
                    Dispatch::Workspace(w)
                } else if let Some(w) = field("window") {
                    Dispatch::FocusWindow(w)
                } else if let Some(m) = field("monitor") {
                    Dispatch::FocusMonitor(m)
                } else {
                    Dispatch::Unknown(joined)
                }
            }
            "window.close" | "window.kill" => Dispatch::Close(field("window")),
            "window.move" => match field("workspace") {
                Some(w) => Dispatch::Move {
                    workspace: w,
                    follow: arg.as_ref().and_then(|a| a.get("follow")) != Some(&Lua::Bool(false)),
                    window: field("window"),
                },
                None => Dispatch::Unknown(joined),
            },
            "window.fullscreen" => Dispatch::Fullscreen(match field("mode").as_deref() {
                Some("maximized") | Some("1") => 1,
                _ => 0,
            }),
            "window.float" | "window.toggle_floating" => Dispatch::ToggleFloating,
            "exit" => Dispatch::Exit,
            "dpms" => Dispatch::Dpms(!matches!(
                field("action").as_deref(),
                Some("disable") | Some("off")
            )),
            "overview" | "overview.toggle" | "expo" | "expo.toggle" => {
                Dispatch::Overview(overview_how(field("action").as_deref().unwrap_or("toggle")))
            }
            _ => Dispatch::Unknown(joined),
        };
    }
    let name = args.first().map_or("", String::as_str);
    let arg = args.get(1).map_or("", String::as_str).trim();
    let (first, second) = arg
        .split_once(',')
        .map_or((arg, None), |(a, b)| (a.trim(), Some(b.trim().to_owned())));
    match name {
        "exec" | "execr" => Dispatch::Exec(arg.to_owned()),
        "workspace" => Dispatch::Workspace(arg.to_owned()),
        "focuswindow" => Dispatch::FocusWindow(arg.to_owned()),
        "focusmonitor" => Dispatch::FocusMonitor(arg.to_owned()),
        "killactive" => Dispatch::Close(None),
        "closewindow" | "killwindow" => Dispatch::Close(Some(arg.to_owned())),
        "movetoworkspace" | "movetoworkspacesilent" => Dispatch::Move {
            workspace: first.to_owned(),
            follow: name == "movetoworkspace",
            window: second,
        },
        "fullscreen" => Dispatch::Fullscreen(arg.parse().unwrap_or(0)),
        "togglefloating" => Dispatch::ToggleFloating,
        "exit" => Dispatch::Exit,
        "dpms" => Dispatch::Dpms(!arg.starts_with("off")),
        // The overview plugins' own dispatchers: hyprexpo's (`hyprexpo:expo
        // toggle|on|off`, `enable`/`disable` in older ones) and Hyprspace's.
        "hyprexpo:expo" => {
            Dispatch::Overview(overview_how(if arg.is_empty() { "toggle" } else { arg }))
        }
        "overview:toggle" => Dispatch::Overview(None),
        "overview:open" => Dispatch::Overview(Some(true)),
        "overview:close" => Dispatch::Overview(Some(false)),
        _ => Dispatch::Unknown(args.join(" ")),
    }
}

/// An overview dispatcher's word: open (`on`, `enable`, `open`, `show`),
/// close (`off`, `disable`, `close`, `hide`), else toggle.
fn overview_how(word: &str) -> Option<bool> {
    match word.trim().trim_matches('"') {
        "on" | "enable" | "open" | "show" | "true" => Some(true),
        "off" | "disable" | "close" | "hide" | "false" => Some(false),
        _ => None,
    }
}

fn act(d: &mut dyn Desktop, words: &[&str]) -> Reply {
    let w: Vec<String> = words.iter().map(|s| s.to_string()).collect();
    match d.action(&w) {
        Ok(()) => Reply::ok("ok\n"),
        Err(e) => Reply::fail(format!("{e}\n")),
    }
}

fn window_id(d: &mut dyn Desktop, selector: &str) -> Result<String, Reply> {
    let s = d.state().map_err(|e| Reply::fail(format!("{e}\n")))?;
    model::find_window(&s, selector)
        .and_then(|w| w["id"].as_str().map(str::to_owned))
        .ok_or_else(|| Reply::fail(format!("no such window: {selector}\n")))
}

/// Where a dispatcher's workspace is, in metator's words.
#[derive(Debug, Clone, PartialEq)]
enum Target {
    /// The workspace at place `index` (from 1) of `output`; past the last,
    /// the empty one at its end.
    Place { output: String, index: i64 },
    /// A number for metator's `focus-workspace N` as it is: with fixed
    /// workspaces the workspace numbered N wherever it is; with dynamic ones
    /// the N-th of the focused output (past the last, the empty one).
    Number(i64),
}

/// A dispatcher's workspace (`workspace 7`, `m~2`, `r~2`), in metator's
/// words. A number is a workspace's Hyprland id (`model`'s head): with fixed
/// workspaces its number; with dynamic ones a workspace's id, shown where it
/// is; an id no workspace has is the workspace Hyprland would make for it,
/// on the focused monitor: its N-th, or past the last the empty one at its
/// end, which is the new workspace here. `m~N` and `r~N` are the N-th of
/// the focused monitor's workspaces (both the same here: every one of an
/// output is listed, the empty one at its end too, dynamic).
fn workspace_target(d: &mut dyn Desktop, w: &str) -> Option<Target> {
    let s = d.state().ok()?;
    if let Some(n) = w.strip_prefix("m~").or_else(|| w.strip_prefix("r~")) {
        let n: i64 = n.trim().parse().ok().filter(|n| *n > 0)?;
        let o = model::focused_output(&s)?;
        let output = o["name"].as_str().unwrap_or("").to_owned();
        let list = model::output_workspaces(&s, o);
        return Some(match list.get(n as usize - 1) {
            Some(ws) if model::fixed(&s) => Target::Number(ws["index"].as_i64().unwrap_or(n)),
            Some(ws) => Target::Place {
                output,
                index: ws["index"].as_i64().unwrap_or(n),
            },
            // Past the last: fixed workspaces have no more; dynamic, the empty one.
            None if model::fixed(&s) => return None,
            None => Target::Place {
                output,
                index: list.len() as i64 + 1,
            },
        });
    }
    let n: i64 = w.parse().ok().filter(|n| *n > 0)?;
    if model::fixed(&s) {
        return Some(Target::Number(n));
    }
    match model::workspace_by_id(&s, n) {
        Some((o, ws)) => Some(Target::Place {
            output: o["name"].as_str().unwrap_or("").to_owned(),
            index: ws["index"].as_i64().unwrap_or(1),
        }),
        None => Some(Target::Number(n)),
    }
}

/// Shows the workspace at `index` on `output` (and focuses that output).
/// metator's `focus-workspace N OUTPUT` keeps the workspace an N showed
/// while it is shown, also when places moved up since (the same key twice
/// lands where it landed once); a workspace named by its id or its place now
/// is that one: when it did not come, one step towards it and N again.
fn focus_place(d: &mut dyn Desktop, output: &str, index: i64) -> Reply {
    let reply = act(d, &["focus-workspace", &index.to_string(), output]);
    if !reply.ok {
        return reply;
    }
    // The place shown there now, and the last (a number past it is the last).
    let shown = |d: &mut dyn Desktop| {
        let s = d.state().ok()?;
        let o = model::outputs(&s)
            .iter()
            .find(|o| o["name"].as_str() == Some(output))?;
        let list = model::output_workspaces(&s, o);
        let now = list
            .iter()
            .find(|w| w["active"].as_bool() == Some(true))
            .and_then(|w| w["index"].as_i64())?;
        Some((now, list.len() as i64))
    };
    match shown(d) {
        Some((now, last)) if now != index.min(last) => {
            let step = if index > now {
                "switch-workspace-down"
            } else {
                "switch-workspace-up"
            };
            let r = act(d, &[step]);
            if !r.ok {
                return r;
            }
            act(d, &["focus-workspace", &index.to_string(), output])
        }
        _ => reply,
    }
}

/// `m~N`/`r~N` for a window's move: the place's number on the focused output.
fn place_word(s: &Value, w: &str) -> Option<String> {
    let n = w.strip_prefix("m~").or_else(|| w.strip_prefix("r~"))?;
    let n: usize = n.trim().parse().ok().filter(|n| *n > 0)?;
    let o = model::focused_output(s)?;
    let list = model::output_workspaces(s, o);
    Some(match list.get(n - 1) {
        Some(ws) => ws["index"].as_i64().unwrap_or(n as i64).to_string(),
        None => (list.len() + 1).to_string(),
    })
}

fn dispatch(args: &[String], d: &mut dyn Desktop) -> Reply {
    match parse_dispatch(args) {
        Dispatch::Exec(cmd) if cmd.trim().is_empty() => Reply::fail("exec: nothing to run\n"),
        // The ways a Hyprland shell locks, leaves or powers off
        // (`hyprlock`, `loginctl terminate-user`, `systemctl poweroff`…):
        // VictiDE's own (`crate::session`), never run as they are.
        Dispatch::Exec(cmd) if crate::session::orders(&cmd).is_some() => {
            for order in crate::session::orders(&cmd).unwrap_or_default() {
                if let Err(e) = d.shell(&order) {
                    return Reply::fail(format!(
                        "exec: {}: the session did not answer ({e})\n",
                        order.join(" ")
                    ));
                }
            }
            Reply::ok("ok\n")
        }
        // Started by metator, as Hyprland starts it: in the desktop's
        // environment, not as a child of the asking shell.
        Dispatch::Exec(cmd) => {
            // A program opens on the output it was started from: the one
            // of the look's surface pressed or typed into to start it (its
            // scene says so in the environment it runs `hyprctl` with), else
            // Hyprland's focused monitor, the pointer's. metator is told it
            // with the program (`VICTI_LAUNCH_OUTPUT`: its windows open
            // there even if the focus moves before they come), and that
            // output takes the focus first, as Hyprland's does, for a program
            // that hands its window to a copy of itself already running.
            let from = d.launched_from();
            let state = d.state().ok();
            let target = from.as_ref().map(|(o, _)| o.clone()).or_else(|| {
                state
                    .as_ref()
                    .and_then(model::focused_output)
                    .and_then(|o| o["name"].as_str().map(str::to_owned))
            });
            if let (Some(s), Some(name)) = (&state, &target) {
                let unfocused = s["outputs"].as_array().is_some_and(|a| {
                    a.iter()
                        .any(|o| o["name"] == name.as_str() && o["focused"] != true)
                });
                if unfocused {
                    let _ = d.action(&["focus-output".to_owned(), name.clone()]);
                }
            }
            let mut env: Vec<String> = d
                .exec_env(&cmd)
                .into_iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect();
            if let Some(name) = &target {
                // The press's time when the scene said it, else now.
                let time = from.map_or_else(|| d.now_ms().to_string(), |(_, t)| t);
                env.push(format!("VICTI_LAUNCH_OUTPUT={name}"));
                env.push(format!("VICTI_LAUNCH_TIME={time}"));
            }
            let mut words: Vec<&str> = vec!["spawn"];
            if !env.is_empty() {
                words.push("env");
                words.extend(env.iter().map(String::as_str));
            }
            words.extend(["sh", "-c", &cmd]);
            act(d, &words)
        }
        Dispatch::Workspace(w) => {
            let w = w.trim().trim_matches('"');
            match w {
                "+1" | "e+1" | "r+1" | "m+1" => act(d, &["switch-workspace-down"]),
                "-1" | "e-1" | "r-1" | "m-1" => act(d, &["switch-workspace-up"]),
                "previous" | "previous_per_monitor" => act(d, &["focus-workspace-previous"]),
                _ if w.starts_with("name:") => act(d, &["focus-workspace", &w[5..]]),
                _ => match workspace_target(d, w) {
                    Some(Target::Place { output, index }) => focus_place(d, &output, index),
                    Some(Target::Number(n)) => act(d, &["focus-workspace", &n.to_string()]),
                    None => Reply::not_yet(&format!(
                        "workspace «{w}»: a workspace's id, its place on the monitor (m~N, r~N) or its name"
                    )),
                },
            }
        }
        Dispatch::FocusWindow(sel) => match window_id(d, &sel) {
            Ok(id) => act(d, &["focus-window", &id]),
            Err(r) => r,
        },
        Dispatch::FocusMonitor(m) => act(d, &["focus-output", m.trim()]),
        Dispatch::Close(None) => act(d, &["close-window"]),
        Dispatch::Close(Some(sel)) => match window_id(d, &sel) {
            Ok(id) => act(d, &["close-window", &id]),
            Err(r) => r,
        },
        Dispatch::Move {
            workspace,
            follow,
            window,
        } => {
            let ws = workspace.trim().trim_matches('"').to_owned();
            // The workspace in metator's words: dynamic, a workspace's id
            // is `id:K` (on whatever output it is); `m~N`/`r~N` the N-th of
            // the focused monitor; a number no workspace has is the N-th of
            // the window's output (past the last, the empty one: a new
            // workspace); with fixed workspaces a number is that number.
            let ws = {
                let s = d.state().unwrap_or_default();
                if let Some(p) = place_word(&s, &ws) {
                    p
                } else if let Some(name) = ws.strip_prefix("name:") {
                    name.to_owned()
                } else {
                    match ws
                        .parse::<i64>()
                        .ok()
                        .and_then(|n| model::workspace_by_id(&s, n))
                    {
                        Some((_, w)) if !model::fixed(&s) => {
                            format!("id:{}", w["id"].as_i64().unwrap_or(0))
                        }
                        _ => ws,
                    }
                }
            };
            let focused = d
                .state()
                .ok()
                .and_then(|s| s["focus"]["window"].as_str().map(str::to_owned));
            let id = match window {
                None => None,
                Some(sel) => match window_id(d, &sel) {
                    Ok(id) => Some(id),
                    Err(r) => return r,
                },
            };
            let is_focused = id.is_none() || id == focused;
            // (`id:K` only in the by-id form: the focused window's action
            // takes a place or a name.)
            if is_focused && follow && !ws.starts_with("id:") {
                return act(d, &["move-window-to-workspace", &ws]);
            }
            // By id and without following: what metator's work branch
            // adds. Tried; an older metator refuses the words.
            let id = id.or(focused).unwrap_or_default();
            let mut words = vec![
                "move-window-to-workspace",
                ws.as_str(),
                "--window",
                id.as_str(),
            ];
            words.push(if follow { "--follow" } else { "--no-follow" });
            match act(d, &words) {
                r if r.ok => r,
                r => Reply::not_yet(&format!(
                    "moving a window by id or without following: metator refused it ({})",
                    r.text.trim()
                )),
            }
        }
        Dispatch::Fullscreen(1) => act(d, &["toggle-maximize"]),
        Dispatch::Fullscreen(_) => act(d, &["toggle-fullscreen"]),
        Dispatch::ToggleFloating => act(d, &["toggle-floating"]),
        // Hyprland leaves at once: the shell that asks has asked the person
        // already (Vitreus's Log out is held for a second). VictiDE's log
        // out without a second question, its session menu's or not (a
        // shell look replaces that menu): the session ends through its
        // launcher, as under a display manager it must.
        Dispatch::Exit => match d.shell(&["session".into(), "logout".into(), "now".into()]) {
            Ok(()) => Reply::ok("ok\n"),
            Err(e) => Reply::fail(format!("exit: the session did not end ({e})\n")),
        },
        Dispatch::Dpms(_) => Reply::not_yet(
            "dpms: monitors are turned off by VictiDE's lock ([lock] monitors_off_after in shell.toml)",
        ),
        // metator's overview: every workspace zoomed out. Open or closed as
        // asked: toggled only when it is not already so.
        Dispatch::Overview(how) => {
            let open = d
                .state()
                .ok()
                .and_then(|s| s["overlays"]["overview"]["open"].as_bool())
                .unwrap_or(false);
            match how {
                Some(want) if want == open => Reply::ok("ok\n"),
                _ => act(d, &["toggle-overview"]),
            }
        }
        Dispatch::Unknown(what) => Reply::not_yet(&format!("dispatch {what}")),
    }
}

/// `switchxkblayout DEVICE next|prev|N`.
fn switch_layout(args: &[String], d: &mut dyn Desktop) -> Reply {
    let how = args.get(1).map_or("next", String::as_str);
    match how {
        "next" => act(d, &["switch-layout", "next"]),
        "prev" => {
            let s = match d.state() {
                Ok(s) => s,
                Err(e) => return Reply::fail(format!("{e}\n")),
            };
            let n = s["keyboard"]["layouts"].as_array().map_or(0, Vec::len) as i64;
            let at = s["keyboard"]["layout"].as_i64().unwrap_or(0);
            if n == 0 {
                return Reply::fail("no keyboard layouts\n");
            }
            act(d, &["switch-layout", &((at + n - 1) % n).to_string()])
        }
        n if n.parse::<u32>().is_ok() => act(d, &["switch-layout", n]),
        other => Reply::fail(format!(
            "switchxkblayout: «{other}» is not next, prev or a number\n"
        )),
    }
}

/// `hyprsunset temperature K | identity`: VictiDE's night light.
fn hyprsunset(args: &[String], d: &mut dyn Desktop) -> Reply {
    let on = match args.first().map(String::as_str) {
        Some("identity") => false,
        Some("temperature") => true,
        _ => return Reply::not_yet("hyprsunset: only temperature and identity"),
    };
    match d.shell(&["night-light".into(), if on { "on" } else { "off" }.into()]) {
        // The temperature is shell.toml's ([night_light]).
        Ok(()) => Reply::ok("ok\n"),
        Err(e) => Reply::fail(format!("night light: {e}\n")),
    }
}

/// `keyword` and `eval`: the settings with a VictiDE meaning (the room round
/// the windows, `gaps_out`) are passed on when metator can take them; the
/// looks that are limen's or the frames' (blur, rounding, shadows, borders,
/// animations) are taken and ignored, with a note.
fn setting(code: &str, d: &mut dyn Desktop) -> Reply {
    let mut notes = Vec::new();
    let mut failed = Vec::new();
    for (output, sides) in struts_for(code, d) {
        let [t, r, b, l] = sides;
        let mut words = vec![
            "set-struts".to_owned(),
            t.to_string(),
            r.to_string(),
            b.to_string(),
            l.to_string(),
        ];
        if let Some(o) = &output {
            words.push(o.clone());
        }
        if let Err(e) = d.action(&words) {
            failed.push(format!(
                "not yet: room round the windows (gaps_out {t} {r} {b} {l}{}): metator has no struts request ({e})",
                output.map(|o| format!(" on {o}")).unwrap_or_default()
            ));
        }
    }
    // The layout: metator's mode (and a tiling layout), only when it is not
    // what the shell was last told or last set (see `getoption`): a page
    // that sends every option with any change sends back an old layout
    // with a new gap.
    if let Some(layout) = layout_in(code) {
        let seen = d.layout_seen();
        if seen.as_deref() != Some(layout.as_str()) {
            match layout_actions(&layout) {
                Some(actions) => {
                    for a in actions {
                        let w: Vec<String> = a.iter().map(|x| x.to_string()).collect();
                        if let Err(e) = d.action(&w) {
                            failed.push(format!("layout {layout}: {e}"));
                        }
                    }
                    d.see_layout(&layout);
                }
                None => notes.push(format!(
                    "ignored: layout «{layout}» (metator's modes: scrolling, tiling, stacking; layouts: dwindle, master, monocle)"
                )),
            }
        }
    }
    // The border colours (a shell that themes itself from its wallpaper
    // sends them with every new palette): the frames' palette, so that the
    // window frames follow the shell's colours as Hyprland's borders do.
    let colours = border_colours(code);
    if !colours.is_empty() {
        let pairs: Vec<String> = colours.iter().map(|(k, v)| format!("{k}={v}")).collect();
        if let Err(e) = d.palette(&pairs) {
            notes.push(format!("border colours not passed on ({e})"));
        }
    }
    // The options that are the person's VictiDE settings: each one asked
    // for that is not what the file says now is written there (a page that
    // sends every option with any change writes only the one moved).
    for w in crate::wired::WIRED {
        let Some(v) = w.asked(code) else { continue };
        let text = d.config(w.file);
        if w.read(text.as_deref()) == v {
            continue;
        }
        match w.write(text.as_deref(), &v) {
            Ok(new) if Some(new.as_str()) == text.as_deref() => {}
            Ok(new) => {
                if let Err(e) = d.write_config(w.file, &new) {
                    failed.push(format!("{}: {} not written ({e})", w.hypr, w.file));
                }
            }
            Err(e) => notes.push(format!("{}: {e}", w.hypr)),
        }
    }
    for (word, why) in [
        ("blur", "blur is limen's material"),
        ("shadow", "shadows are the frames'"),
        ("border", "borders are the frames'"),
        ("screen_shader", "screen shaders are not offered"),
        ("hl.monitor", "displays are victi-settings' (limen.toml)"),
        ("hl.bind", "key bindings are metator.toml's"),
        ("submap", "key bindings are metator.toml's"),
        ("tearing", "tearing is each window's request"),
    ] {
        if code.contains(word) {
            notes.push(format!("ignored: {why}"));
        }
    }
    if !failed.is_empty() {
        return Reply::fail(format!("{}\n", failed.join("\n")));
    }
    if !notes.is_empty() {
        notes.dedup();
        eprintln!("victi-hypr · {}", notes.join("; "));
    }
    Reply::ok("ok\n")
}

/// metator's struts for the `gaps_out` that `code` sets, with what was set
/// before: Hyprland's `gaps_out` is how far the windows keep from the
/// edge of the area the panels leave, and a monitor's own rule takes the
/// place of the global one there; metator's struts add up per side, for
/// every output (`*`) and for one, and its `outer_gap` comes on top of
/// them in the tiling layouts. So each output gets one set of struts, its
/// own rule or the global gaps (`None`, every output, only while metator
/// names no output), each side as `room` makes it. Nothing if `code` sets
/// no `gaps_out`.
fn struts_for(code: &str, d: &mut dyn Desktop) -> Vec<(Option<String>, [i64; 4])> {
    let asked = gaps_out(code);
    if asked.is_empty() {
        return Vec::new();
    }
    let mut kept = d.gaps_kept();
    for (output, sides) in asked {
        match output {
            None => kept.global = Some(sides),
            Some(o) => {
                kept.rules.insert(o, sides);
            }
        }
    }
    d.keep_gaps(kept.clone());
    struts_of(&kept, d)
}

/// A side's strut for Hyprland's `gaps_out` `v`, metator's `outer_gap`
/// being `outer`. `hyprctl getoption general:gaps_out` answers `outer_gap`,
/// so a side no wider than it is the person's own gap given back, which
/// metator adds itself: no strut. A wider one is room the shell asked for
/// its own surfaces (Vitreus's frame: 11 px of glass and its 13 px gap),
/// which may take presses anywhere short of where Hyprland starts the
/// windows: held whole, or a window that metator puts against the usable
/// area's edge (stacking, maximized) lies under the shell's glass and its
/// edge cannot be pressed there (seen in use, 2026-12-07). The tiling layouts
/// then keep `outer_gap` more than Hyprland would.
pub fn room(v: i64, outer: i64) -> i64 {
    if v > outer { v } else { 0 }
}

/// The struts that `gaps_out` kept asks for, per output.
fn struts_of(kept: &Gaps, d: &mut dyn Desktop) -> Vec<(Option<String>, [i64; 4])> {
    if kept.global.is_none() && kept.rules.is_empty() {
        return Vec::new();
    }
    let outer = metator_number(d, "outer_gap", 8.0).round() as i64;
    let less = |g: [i64; 4]| g.map(|v| room(v, outer));
    let mut names: Vec<String> = d
        .state()
        .ok()
        .and_then(|s| {
            s["outputs"].as_array().map(|a| {
                a.iter()
                    .filter_map(|o| o["name"].as_str().map(str::to_owned))
                    .collect()
            })
        })
        .unwrap_or_default();
    if names.is_empty() {
        return kept
            .global
            .map(|g| vec![(None, less(g))])
            .unwrap_or_default();
    }
    for o in kept.rules.keys() {
        if !names.contains(o) {
            names.push(o.clone());
        }
    }
    names
        .into_iter()
        .filter_map(|n| {
            let g = kept.rules.get(&n).copied().or(kept.global)?;
            Some((Some(n), less(g)))
        })
        .collect()
}

/// The struts of the `gaps_out` kept, sent again: the daemon that held
/// them started again (metator drops a process's struts when it ends).
pub fn struts_again(d: &mut dyn Desktop) -> Vec<String> {
    let kept = d.gaps_kept();
    let mut failed = Vec::new();
    for (output, [t, r, b, l]) in struts_of(&kept, d) {
        let mut words = vec![
            "set-struts".to_owned(),
            t.to_string(),
            r.to_string(),
            b.to_string(),
            l.to_string(),
        ];
        words.extend(output);
        if let Err(e) = d.action(&words) {
            failed.push(e);
        }
    }
    failed
}

impl Gaps {
    /// As kept in the instance's folder (`victi-gaps.json`).
    pub fn to_json(&self) -> Value {
        serde_json::json!({ "global": self.global, "rules": self.rules })
    }

    pub fn from_json(v: &Value) -> Gaps {
        let sides = |v: &Value| -> Option<[i64; 4]> {
            let a = v.as_array()?;
            let n: Vec<i64> = a.iter().filter_map(Value::as_i64).collect();
            <[i64; 4]>::try_from(n).ok()
        };
        Gaps {
            global: sides(&v["global"]),
            rules: v["rules"]
                .as_object()
                .map(|m| {
                    m.iter()
                        .filter_map(|(k, v)| Some((k.clone(), sides(v)?)))
                        .collect()
                })
                .unwrap_or_default(),
        }
    }
}

/// The `gaps_out` an `eval`/`keyword` sets: for every output (`None`) or for
/// one (`hl.workspace_rule({ workspace = "m[DP-1]", … })`), top, right,
/// bottom, left.
pub fn gaps_out(code: &str) -> Vec<(Option<String>, [i64; 4])> {
    let mut out = Vec::new();
    // `keyword general:gaps_out 20` or `… 10,20,10,20` (CSS order).
    if let Some(v) = code.trim().strip_prefix("general:gaps_out") {
        let n: Vec<i64> = v
            .split([',', ' '])
            .filter_map(|x| x.trim().parse().ok())
            .collect();
        let sides = match n.as_slice() {
            [a] => Some([*a; 4]),
            [a, b] => Some([*a, *b, *a, *b]),
            [a, b, c] => Some([*a, *b, *c, *b]),
            [a, b, c, e] => Some([*a, *b, *c, *e]),
            _ => None,
        };
        if let Some(s) = sides {
            out.push((None, s));
        }
        return out;
    }
    let mut rest = code;
    while let Some(at) = rest.find("hl.") {
        rest = &rest[at..];
        let Some(open) = rest.find('(') else { break };
        let name = &rest[3..open];
        let mut r = LuaReader {
            s: &rest.as_bytes()[open + 1..],
            at: 0,
        };
        let value = r.value();
        let used = open + 1 + r.at.max(1);
        rest = &rest[used.min(rest.len())..];
        let Some(v) = value else { continue };
        let sides = |g: &Lua| -> Option<[i64; 4]> {
            let n = |k: &str| g.get(k).and_then(|x| x.text().parse::<f64>().ok());
            match g {
                Lua::Num(a) => Some([*a as i64; 4]),
                Lua::Table(_) => Some([
                    n("top")? as i64,
                    n("right")? as i64,
                    n("bottom")? as i64,
                    n("left")? as i64,
                ]),
                _ => None,
            }
        };
        match name {
            "config" => {
                if let Some(g) = v
                    .get("general")
                    .and_then(|g| g.get("gaps_out"))
                    .and_then(sides)
                {
                    out.push((None, g));
                }
            }
            "workspace_rule" => {
                let output = v.get("workspace").map(Lua::text).and_then(|w| {
                    w.strip_prefix("m[")
                        .and_then(|m| m.strip_suffix(']'))
                        .map(str::to_owned)
                });
                if let (Some(o), Some(g)) = (output, v.get("gaps_out").and_then(sides)) {
                    out.push((Some(o), g));
                }
            }
            _ => {}
        }
    }
    out
}
