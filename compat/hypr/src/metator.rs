//! metator's socket (`metator/docs/ipc.md`): the state, actions, and the
//! event stream, one JSON line per reply.

use crate::sockpath;
use serde_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

/// Where metator listens: `METATOR_SOCKET`, else
/// `$XDG_RUNTIME_DIR/metator-<display>.sock`, the display being
/// `WAYLAND_DISPLAY`'s last part without a trailing `-wm` (as metator names it).
pub fn socket_path() -> Result<PathBuf, String> {
    if let Some(p) = std::env::var_os("METATOR_SOCKET").filter(|p| !p.is_empty()) {
        return Ok(p.into());
    }
    let run = std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|p| !p.is_empty())
        .ok_or("XDG_RUNTIME_DIR is not set: no metator to ask")?;
    let display = std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".into());
    Ok(PathBuf::from(run).join(format!("metator-{}.sock", display_name(&display))))
}

/// A Wayland display as metator names its socket after it.
pub fn display_name(display: &str) -> String {
    let d = display.trim_end_matches('/');
    let d = d.rsplit('/').next().unwrap_or(d);
    d.strip_suffix("-wm").unwrap_or(d).to_owned()
}

/// One word of a request: quoted when it holds a space, a quote or a
/// backslash (metator's request syntax: `"…"` with `\"` and `\\`).
pub fn quote(word: &str) -> String {
    if !word.is_empty() && !word.contains([' ', '\t', '"', '\\']) {
        return word.to_owned();
    }
    let mut q = String::from("\"");
    for c in word.chars() {
        if c == '"' || c == '\\' {
            q.push('\\');
        }
        q.push(c);
    }
    q.push('"');
    q
}

/// A request line from words.
pub fn request_line(words: &[String]) -> String {
    words.iter().map(|w| quote(w)).collect::<Vec<_>>().join(" ")
}

fn connect() -> Result<UnixStream, String> {
    let path = socket_path()?;
    let s = sockpath::connect(&path)
        .map_err(|e| format!("metator does not answer at {}: {e}", path.display()))?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(5)));
    Ok(s)
}

/// One request and its reply, which must say `"ok": true`.
pub fn ask(words: &[String]) -> Result<Value, String> {
    let mut s = connect()?;
    writeln!(s, "{}", request_line(words)).map_err(|e| e.to_string())?;
    let mut line = String::new();
    BufReader::new(s)
        .read_line(&mut line)
        .map_err(|e| format!("metator's reply: {e}"))?;
    let v: Value =
        serde_json::from_str(line.trim()).map_err(|e| format!("metator's reply: {e}"))?;
    if v["ok"] == true {
        Ok(v)
    } else {
        Err(v["error"]
            .as_str()
            .unwrap_or("metator refused it")
            .to_owned())
    }
}

/// The whole state.
pub fn state() -> Result<Value, String> {
    Ok(ask(&["state".to_owned()])?["state"].take())
}

/// The event stream: the first event is the whole state.
pub fn subscribe() -> Result<impl Iterator<Item = Value>, String> {
    let mut s = connect()?;
    let _ = s.set_read_timeout(None);
    writeln!(s, "subscribe").map_err(|e| e.to_string())?;
    let mut lines = BufReader::new(s).lines();
    let first = lines
        .next()
        .ok_or("metator closed the stream")?
        .map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&first).map_err(|e| e.to_string())?;
    if v["ok"] != true {
        return Err(v["error"].as_str().unwrap_or("refused").to_owned());
    }
    Ok(lines
        .map_while(Result::ok)
        .filter_map(|l| serde_json::from_str(&l).ok()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_quoted_as_metator_reads_them() {
        assert_eq!(quote("focus-workspace"), "focus-workspace");
        assert_eq!(quote("a b"), "\"a b\"");
        assert_eq!(quote(r#"say "hi" \o/"#), r#""say \"hi\" \\o/""#);
        assert_eq!(quote(""), "\"\"");
        assert_eq!(
            request_line(&[
                "action".into(),
                "spawn".into(),
                "sh".into(),
                "-c".into(),
                "echo 'a b'".into()
            ]),
            "action spawn sh -c \"echo 'a b'\""
        );
    }

    #[test]
    fn the_display_is_named_as_metator_names_it() {
        assert_eq!(display_name("limen-0-wm"), "limen-0");
        assert_eq!(
            display_name("/run/user/1000/wayland-victi"),
            "wayland-victi"
        );
        assert_eq!(display_name("wayland-1"), "wayland-1");
    }
}
