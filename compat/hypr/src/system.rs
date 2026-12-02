//! The desktop as `hyprctl` and the daemon reach it: metator's actions,
//! `victi-shell msg`, VictiDE's settings files.

use crate::metator;
use std::path::PathBuf;

/// A metator action.
pub fn action(words: &[String]) -> Result<(), String> {
    let mut w = vec!["action".to_owned()];
    w.extend_from_slice(words);
    metator::ask(&w).map(|_| ())
}

/// `victi-shell msg WORDS`: the supervisor's control (session menu, night light).
pub fn shell(words: &[String]) -> Result<(), String> {
    let out = std::process::Command::new("victi-shell")
        .arg("msg")
        .args(words)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("victi-shell: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

/// `$XDG_CONFIG_HOME/victi/FILE` (`~/.config/victi/FILE`), if it is there.
pub fn config(file: &str) -> Option<String> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    std::fs::read_to_string(base.join("victi").join(file)).ok()
}
