//! victi-hypr: `hyprctl` and Hyprland's sockets answered from metator, for a
//! shell written for Hyprland that runs in pleamar compatibility mode (scaena's
//! `victi/compat.md`). Never on the PATH of a whole session: a compat
//! launcher puts its folder first for that shell alone (`scaena compat-env`).
//!
//!   hyprctl [-j] [--batch "a ; b"] COMMAND ...   (this program named `hyprctl`)
//!   victi-hypr ctl ...                            the same
//!   victi-hypr serve                              the two sockets of
//!                                                 $HYPRLAND_INSTANCE_SIGNATURE

mod events;
mod metator;
mod model;
mod serve;
mod session;
mod sockpath;
mod system;
#[cfg(test)]
mod tests;
mod translate;
mod wired;
// The same file in every VictiDE program: never reformatted here (see its head).
#[rustfmt::skip]
mod victi_version;

use translate::Desktop;

const HELP: &str = "victi-hypr: Hyprland's hyprctl and sockets, answered from metator (VictiDE)
  hyprctl [-j] [--batch \"CMD ; CMD\"] COMMAND...   as Hyprland's hyprctl (this program named hyprctl)
  victi-hypr ctl ...                               the same
  victi-hypr serve                                 .socket.sock and .socket2.sock in
                                                   $XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE
  victi-hypr --version                             VictiDE's version and this build's revision
Queries: monitors, workspaces, clients, activewindow, activeworkspace, devices, cursorpos,
getoption, layers, version. Commands: dispatch, switchxkblayout, keyword, eval, reload,
hyprsunset, plugin list, submap. `dispatch exit`, and an `exec` of the ways a shell locks,
leaves or powers off (hyprlock, loginctl, systemctl poweroff…), are VictiDE's session's own
(`victi-shell msg session …`). What metator cannot do yet says «not yet: …» and fails.";

/// The live desktop, for `hyprctl`.
struct Live;

impl Desktop for Live {
    fn state(&mut self) -> Result<serde_json::Value, String> {
        metator::state()
    }
    fn action(&mut self, words: &[String]) -> Result<(), String> {
        system::action(words)
    }
    fn shell(&mut self, words: &[String]) -> Result<(), String> {
        system::shell(words)
    }
    fn config(&mut self, file: &str) -> Option<String> {
        system::config(file)
    }
    fn write_config(&mut self, file: &str, text: &str) -> Result<(), String> {
        system::write_config(file, text)
    }
    fn layout_seen(&mut self) -> Option<String> {
        system::layout_seen()
    }
    fn see_layout(&mut self, layout: &str) {
        system::see_layout(layout);
    }
    fn palette(&mut self, pairs: &[String]) -> Result<(), String> {
        system::palette(pairs)
    }
    fn exec_env(&self, cmd: &str) -> Vec<(String, String)> {
        system::exec_env(cmd)
    }
    fn launched_from(&self) -> Option<(String, String)> {
        system::launched_from(std::time::SystemTime::now())
    }
    fn reloaded(&mut self) {
        // The daemon says `configreloaded>>` to the shell's listeners.
        if let Ok(dir) = serve::instance_dir()
            && let Ok(mut s) = sockpath::connect(&dir.join(".socket.sock"))
        {
            use std::io::{Read, Write};
            let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(2)));
            let _ = s.write_all(b"reload");
            let _ = s.read(&mut [0u8; 64]);
        }
    }
}

/// A request whose effect outlives the asking process, answered by the
/// daemon (`victi-hypr serve`, the look's) when it runs: the room round the
/// windows (`gaps_out`, metator's `set-struts`). metator keeps struts while
/// the process that asked for them runs, and `hyprctl` ends at once, so the
/// room it asked for went with it (the windows stood against the bar and
/// the frame); the daemon lives as long as the look. `None`: answer here.
fn held_by_daemon(req: &translate::Request) -> Option<translate::Reply> {
    use std::io::{Read, Write};
    let cmd = req.words.first()?;
    if !(cmd == "eval" || cmd == "keyword") {
        return None;
    }
    if translate::gaps_out(&req.words[1..].join(" ")).is_empty() {
        return None;
    }
    let dir = serve::instance_dir().ok()?;
    let mut s = sockpath::connect(&dir.join(".socket.sock")).ok()?;
    let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(3)));
    s.write_all(req.words.join(" ").as_bytes()).ok()?;
    let _ = s.shutdown(std::net::Shutdown::Write);
    let mut text = String::new();
    s.read_to_string(&mut text).ok()?;
    let ok = text.trim() == "ok";
    Some(translate::Reply { text, ok })
}

fn ctl(args: &[String]) -> i32 {
    let (requests, quiet) = match translate::parse_cli(args) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("hyprctl: {e}\n{HELP}");
            return 2;
        }
    };
    let mut code = 0;
    let mut desk = Live;
    // VICTI_HYPR_LOG: every request and how it went, a line each (for trials).
    let log = std::env::var_os("VICTI_HYPR_LOG").filter(|p| !p.is_empty());
    for req in &requests {
        let reply = held_by_daemon(req).unwrap_or_else(|| translate::answer(req, &mut desk));
        if let Some(path) = &log {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
            {
                let _ = writeln!(
                    f,
                    "{} {}{}\t{}",
                    if reply.ok { "ok  " } else { "FAIL" },
                    if req.json { "-j " } else { "" },
                    req.words.join(" "),
                    reply.text.lines().next().unwrap_or("")
                );
            }
        }
        if !reply.ok {
            code = 1;
            eprint!("{}", reply.text);
        } else if !quiet {
            print!("{}", reply.text);
        }
    }
    code
}

fn main() {
    let mut args = std::env::args();
    let program = args.next().unwrap_or_default();
    let args: Vec<String> = args.collect();
    let named = std::path::Path::new(&program)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");
    let code = if named == "hyprctl" {
        ctl(&args)
    } else {
        match args.first().map(String::as_str) {
            Some("ctl") => ctl(&args[1..]),
            Some("serve") => serve::run(),
            Some("--version") => {
                println!("{}", victi_version::line("victi-hypr"));
                0
            }
            Some("--help") | Some("-h") | Some("help") => {
                println!("{HELP}");
                0
            }
            _ => {
                eprintln!("{HELP}");
                2
            }
        }
    };
    std::process::exit(code);
}
