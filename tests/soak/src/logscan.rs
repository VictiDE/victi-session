//! Reading the session's log as it grows: new kinds of panics, errors,
//! warnings and protocol errors (numbers, ids and paths folded, so one kind
//! is one line however often it comes), the launcher's starts and exits,
//! and how fast the log grows.

use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::Instant,
};

use serde_json::{Value, json};

#[derive(Debug, Clone)]
pub struct Kind {
    pub level: &'static str,
    pub source: String,
    pub count: u64,
    pub first_step: u64,
    pub last_step: u64,
    pub first_t: f64,
    pub example: String,
}

#[derive(Debug)]
pub struct LogScan {
    path: PathBuf,
    offset: u64,
    partial: String,
    pub kinds: BTreeMap<String, Kind>,
    /// Lines by level (also `info` and others), for log noise.
    pub lines: BTreeMap<&'static str, u64>,
    pub bytes: u64,
    /// The most frequent info lines, folded (capped).
    pub chatter: BTreeMap<String, u64>,
    /// `victi-session: started NAME (pid N)`, in order, with the step and time.
    pub starts: Vec<(String, i32, u64, f64)>,
    /// Lines of the launcher about parts exiting, given up and the lock.
    pub launcher_events: Vec<(u64, f64, String)>,
    t0: Instant,
}

/// Removes ANSI colour sequences.
fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for d in chars.by_ref() {
                    if d.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// One kind of line: digits, hex and quoted or path-like words folded.
pub fn fold(line: &str) -> String {
    let line = strip_ansi(line);
    // Leading timestamps of tracing (`2026-11-29T17:00:00.123Z`).
    let mut rest = line.trim();
    if rest.len() > 20 && rest.as_bytes()[4] == b'-' && rest.as_bytes()[10] == b'T' {
        rest = rest
            .split_once(' ')
            .map(|(_, r)| r.trim_start())
            .unwrap_or(rest);
    }
    let mut out = String::new();
    let mut last_hash = false;
    for word in rest.split_whitespace() {
        let w = if word.starts_with('/') || word.contains("/tmp/") || word.contains("/home/") {
            "<path>".to_string()
        } else {
            let mut s = String::new();
            let mut in_num = false;
            let bytes: Vec<char> = word.chars().collect();
            let mut i = 0;
            while i < bytes.len() {
                let c = bytes[i];
                if c == '0' && i + 1 < bytes.len() && bytes[i + 1] == 'x' {
                    s.push('#');
                    i += 2;
                    while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
                        i += 1;
                    }
                    in_num = true;
                    continue;
                }
                if c.is_ascii_digit() {
                    if !in_num {
                        s.push('#');
                    }
                    in_num = true;
                } else {
                    in_num = false;
                    s.push(c);
                }
                i += 1;
            }
            s
        };
        if w == "#" && last_hash {
            continue;
        }
        last_hash = w == "#";
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&w);
        if out.len() > 180 {
            break;
        }
    }
    out
}

/// The level of a line, if it is one to keep apart.
pub fn level(line: &str) -> &'static str {
    let l = strip_ansi(line);
    let lower = l.to_lowercase();
    if lower.contains("panicked at") || lower.contains(" panic") || lower.starts_with("panic") {
        "panic"
    } else if lower.contains("protocol error") || lower.contains("wl_display#1: error") {
        "protocol"
    } else if l.contains(" ERROR ") || l.contains("ERROR ") || l.contains("[ERROR") {
        "error"
    } else if l.contains(" WARN ") || l.contains("WARN ") || l.contains("[WARN") {
        "warn"
    } else if l.contains(" INFO ") || l.contains("INFO ") {
        "info"
    } else if l.contains(" DEBUG ") || l.contains(" TRACE ") {
        "debug"
    } else {
        "other"
    }
}

/// Who wrote a line, as far as it says: a `victi-lock: ` prefix, the
/// tracing target before `:`, or the first word.
fn source_of(line: &str) -> String {
    let l = strip_ansi(line);
    let t = l.trim();
    for marker in [" ERROR ", " WARN ", " INFO ", " DEBUG "] {
        if let Some((_, after)) = t.split_once(marker) {
            let target = after.split([':', ' ']).next().unwrap_or("");
            return target.split("::").next().unwrap_or(target).to_string();
        }
    }
    t.split([':', ' ']).next().unwrap_or("").to_string()
}

impl LogScan {
    pub fn new(path: &Path) -> LogScan {
        LogScan {
            path: path.to_path_buf(),
            offset: 0,
            partial: String::new(),
            kinds: BTreeMap::new(),
            lines: BTreeMap::new(),
            bytes: 0,
            chatter: BTreeMap::new(),
            starts: Vec::new(),
            launcher_events: Vec::new(),
            t0: Instant::now(),
        }
    }

    pub fn offset(&self) -> u64 {
        self.offset
    }

    /// The log from `offset` on (for waits on a line).
    pub fn since(&self, offset: u64) -> String {
        let Ok(mut f) = fs::File::open(&self.path) else {
            return String::new();
        };
        let _ = f.seek(SeekFrom::Start(offset));
        let mut s = String::new();
        let _ = f.take(64 << 20).read_to_string(&mut s);
        s
    }

    /// Reads what was added; returns the kinds seen for the first time.
    pub fn scan(&mut self, step: u64) -> Vec<String> {
        let mut new = Vec::new();
        let Ok(mut f) = fs::File::open(&self.path) else {
            return new;
        };
        let Ok(len) = f.metadata().map(|m| m.len()) else {
            return new;
        };
        if len < self.offset {
            self.offset = 0;
        }
        if f.seek(SeekFrom::Start(self.offset)).is_err() {
            return new;
        }
        let mut buf = Vec::new();
        let _ = f.take(64 << 20).read_to_end(&mut buf);
        self.offset += buf.len() as u64;
        self.bytes = self.offset;
        let text = String::from_utf8_lossy(&buf);
        let mut all = std::mem::take(&mut self.partial);
        all.push_str(&text);
        let complete = all.ends_with('\n');
        let mut lines: Vec<&str> = all.split('\n').collect();
        if !complete {
            self.partial = lines.pop().unwrap_or("").to_string();
        }
        let t = self.t0.elapsed().as_secs_f64();
        for line in lines {
            if line.trim().is_empty() {
                continue;
            }
            self.line(line, step, t, &mut new);
        }
        new
    }

    fn line(&mut self, line: &str, step: u64, t: f64, new: &mut Vec<String>) {
        let lvl = level(line);
        *self.lines.entry(lvl).or_default() += 1;
        if let Some(rest) = line.strip_prefix("victi-session: ") {
            if let Some(started) = rest.strip_prefix("started ")
                && let Some((what, pid)) = started.split_once(" (pid ")
                && let Ok(pid) = pid.trim_end_matches(')').parse()
            {
                self.starts.push((what.to_string(), pid, step, t));
            } else if (rest.contains("exited")
                || rest.contains("given up")
                || rest.contains("giving up")
                || rest.contains("lock")
                || rest.contains("restart"))
                && self.launcher_events.len() < 20000
            {
                self.launcher_events.push((step, t, rest.to_string()));
            }
        }
        match lvl {
            "panic" | "error" | "warn" | "protocol" => {
                let key = format!("{lvl}: {}", fold(line));
                match self.kinds.get_mut(&key) {
                    Some(k) => {
                        k.count += 1;
                        k.last_step = step;
                    }
                    None => {
                        if self.kinds.len() < 20000 {
                            self.kinds.insert(
                                key.clone(),
                                Kind {
                                    level: lvl,
                                    source: source_of(line),
                                    count: 1,
                                    first_step: step,
                                    last_step: step,
                                    first_t: t,
                                    example: strip_ansi(line).chars().take(600).collect(),
                                },
                            );
                            new.push(key);
                        }
                    }
                }
            }
            _ => {
                let key = fold(line);
                let key: String = key.chars().take(120).collect();
                if let Some(n) = self.chatter.get_mut(&key) {
                    *n += 1;
                } else if self.chatter.len() < 5000 {
                    self.chatter.insert(key, 1);
                } else {
                    *self.chatter.entry("(other lines)".into()).or_default() += 1;
                }
            }
        }
    }

    /// When `what` was last started (seconds since the scan began), if it was.
    pub fn last_start(&self, what: &str) -> Option<(i32, f64)> {
        self.starts
            .iter()
            .rev()
            .find(|(w, ..)| w == what)
            .map(|(_, pid, _, t)| (*pid, *t))
    }

    pub fn start_count(&self, what: &str) -> usize {
        self.starts.iter().filter(|(w, ..)| w == what).count()
    }

    pub fn now(&self) -> f64 {
        self.t0.elapsed().as_secs_f64()
    }

    pub fn to_json(&self) -> Value {
        let kinds: Vec<Value> = self
            .kinds
            .iter()
            .map(|(key, k)| {
                json!({
                    "kind": key, "level": k.level, "source": k.source, "count": k.count,
                    "first_step": k.first_step, "last_step": k.last_step,
                    "first_t": k.first_t, "example": k.example,
                })
            })
            .collect();
        let mut chatter: Vec<(&String, &u64)> = self.chatter.iter().collect();
        chatter.sort_by(|a, b| b.1.cmp(a.1));
        json!({
            "bytes": self.bytes,
            "lines": self.lines,
            "kinds": kinds,
            "chatter": chatter.iter().take(40).map(|(l, n)| json!([l, n])).collect::<Vec<_>>(),
            "starts": self.starts.iter().map(|(w, p, s, t)| json!([w, p, s, t])).collect::<Vec<_>>(),
            "launcher_events": self.launcher_events.iter().map(|(s, t, l)| json!([s, t, l])).collect::<Vec<_>>(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_numbers_and_paths() {
        assert_eq!(
            fold("2026-11-29T17:00:00.123Z  WARN limen::x: surface 42 at 0x7f3a gone /tmp/a/b"),
            "WARN limen::x: surface # at # gone <path>"
        );
        assert_eq!(level("thread 'main' panicked at src/x.rs:3:4"), "panic");
        assert_eq!(level("2026 ERROR scaena: boom"), "error");
        assert_eq!(level("  WARN limen: hm"), "warn");
    }
}
