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

fn config_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("victi"))
}

/// `$XDG_CONFIG_HOME/victi/FILE` (`~/.config/victi/FILE`), if it is there.
pub fn config(file: &str) -> Option<String> {
    std::fs::read_to_string(config_dir()?.join(file)).ok()
}

/// Writes `$XDG_CONFIG_HOME/victi/FILE` whole (a file beside it, then
/// renamed: the programs that watch it never read half of it).
pub fn write_config(file: &str, text: &str) -> Result<(), String> {
    let dir = config_dir().ok_or("no HOME")?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = dir.join(file);
    let tmp = dir.join(format!(".{file}.victi-hypr.{}", std::process::id()));
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The compat environment a program started with `exec` keeps: `PATH`,
/// `HYPRLAND_INSTANCE_SIGNATURE` and a shell look's `VICTI_LOOK_DIR` and
/// `VICTI_LOOK_TOKEN`, as this process has them. Under a shell look (the
/// supervisor sets `VICTI_LOOK_DIR`) only for what is the look's own (a
/// program of its `bin/`, `pleamar`, `hyprctl`, its folder): an
/// application its launcher starts gets the desktop's environment, so the
/// look's programs and the stand-in `hyprctl` never reach other programs'
/// PATH, and it is not ended with the look.
pub fn exec_env(cmd: &str) -> Vec<(String, String)> {
    if let Some(dir) = std::env::var_os("VICTI_LOOK_DIR").filter(|v| !v.is_empty()) {
        let bin = look_programs(&PathBuf::from(dir));
        if !is_look_own(cmd, &bin) {
            return Vec::new();
        }
    }
    [
        "PATH",
        "HYPRLAND_INSTANCE_SIGNATURE",
        "VICTI_LOOK_DIR",
        "VICTI_LOOK_TOKEN",
    ]
    .into_iter()
    .filter_map(|k| {
        Some((
            k.to_owned(),
            std::env::var(k).ok().filter(|v| !v.is_empty())?,
        ))
    })
    .collect()
}

/// Where this process was started from, if within the last minute (or a
/// few seconds ahead of this clock): `VICTI_LAUNCH_OUTPUT` and
/// `VICTI_LAUNCH_TIME` (milliseconds since the Unix epoch) of its
/// environment, as metator's `launch.rs` takes them.
pub fn launched_from(now: std::time::SystemTime) -> Option<(String, String)> {
    let output = std::env::var("VICTI_LAUNCH_OUTPUT").ok()?;
    let time = std::env::var("VICTI_LAUNCH_TIME").ok()?;
    launch_fresh(&output, &time, now).then_some((output, time))
}

/// Whether a start from `output` at `time` (ms since the epoch) still says
/// where its windows open at `now`: within 60 s after, 5 s before.
pub fn launch_fresh(output: &str, time: &str, now: std::time::SystemTime) -> bool {
    use std::time::{Duration, UNIX_EPOCH};
    let Ok(ms) = time.trim().parse::<u64>() else {
        return false;
    };
    let at = UNIX_EPOCH + Duration::from_millis(ms);
    !output.trim().is_empty()
        && match now.duration_since(at) {
            Ok(age) => age < Duration::from_secs(60),
            Err(ahead) => ahead.duration() <= Duration::from_secs(5),
        }
}

/// The names a look's own commands start: its `bin/` programs, and the
/// compat folder's `pleamar` and `hyprctl`.
pub fn look_programs(dir: &std::path::Path) -> Vec<String> {
    let mut out: Vec<String> = ["pleamar", "hyprctl"].map(String::from).to_vec();
    if let Ok(rd) = std::fs::read_dir(dir.join("bin")) {
        out.extend(
            rd.flatten()
                .filter_map(|e| e.file_name().to_str().map(str::to_owned)),
        );
    }
    out
}

/// Whether a command is a shell look's own: a word of it (or a word's file
/// name) is one of `programs`, or it names the look's folder.
pub fn is_look_own(cmd: &str, programs: &[String]) -> bool {
    if cmd.contains("VICTI_LOOK_DIR") {
        return true;
    }
    cmd.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-' | '+' | '/')))
        .filter(|w| !w.is_empty())
        .map(|w| w.rsplit('/').next().unwrap_or(w))
        .any(|w| programs.iter().any(|p| p == w))
}

/// The `general:layout` the shell was last told or last set: a file beside
/// the Hyprland sockets (`victi-layout`), shared by `hyprctl` and the
/// daemon (`translate::Desktop::layout_seen`).
pub fn layout_seen() -> Option<String> {
    let dir = crate::serve::instance_dir().ok()?;
    std::fs::read_to_string(dir.join("victi-layout"))
        .ok()
        .map(|s| s.trim().to_owned())
}

pub fn see_layout(layout: &str) {
    if let Ok(dir) = crate::serve::instance_dir()
        && dir.is_dir()
    {
        let _ = std::fs::write(dir.join("victi-layout"), layout);
    }
}

/// metator's `set-palette NAME=#rrggbb...`.
pub fn palette(pairs: &[String]) -> Result<(), String> {
    let mut w = vec!["set-palette".to_owned()];
    w.extend_from_slice(pairs);
    crate::metator::ask(&w).map(|_| ())
}
