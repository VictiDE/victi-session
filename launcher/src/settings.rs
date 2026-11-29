//! The few settings of victi-config's files the launcher reads itself: the
//! `[lock]` table of shell.toml (the lock daemon is the launcher's to start).
//! The schema and its checks are victi-config's; a file that cannot be read
//! or parsed counts as absent here (the shell reports its errors).

use std::path::{Path, PathBuf};

/// The configuration directory: `--config-dir`, else `$XDG_CONFIG_HOME/victi`,
/// else `~/.config/victi`.
pub fn config_dir(option: Option<&Path>) -> PathBuf {
    if let Some(dir) = option {
        return dir.to_path_buf();
    }
    let var = |v: &str| {
        std::env::var_os(v)
            .filter(|x| !x.is_empty())
            .map(PathBuf::from)
    };
    var("XDG_CONFIG_HOME")
        .or_else(|| var("HOME").map(|h| h.join(".config")))
        .unwrap_or_else(|| PathBuf::from("/nonexistent"))
        .join("victi")
}

/// `[lock]` of shell.toml, as far as it is given.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Lock {
    pub idle_after: Option<u64>,
    pub pam_service: Option<String>,
}

pub fn lock(dir: &Path) -> Lock {
    std::fs::read_to_string(dir.join("shell.toml"))
        .map(|text| parse_lock(&text))
        .unwrap_or_default()
}

fn parse_lock(text: &str) -> Lock {
    let Ok(table) = text.parse::<toml::Table>() else {
        return Lock::default();
    };
    let Some(lock) = table.get("lock").and_then(toml::Value::as_table) else {
        return Lock::default();
    };
    Lock {
        idle_after: lock
            .get("idle_after")
            .and_then(toml::Value::as_integer)
            .and_then(|n| u64::try_from(n).ok()),
        pam_service: lock
            .get("pam_service")
            .and_then(toml::Value::as_str)
            .filter(|s| !s.is_empty())
            .map(String::from),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_lock_table() {
        let l = parse_lock("version = 1\n[lock]\nidle_after = 60\npam_service = \"login\"\n");
        assert_eq!(l.idle_after, Some(60));
        assert_eq!(l.pam_service.as_deref(), Some("login"));
        assert_eq!(
            parse_lock("version = 1\n[bar]\nheight = 40\n"),
            Lock::default()
        );
        assert_eq!(parse_lock("not toml ["), Lock::default());
        assert_eq!(parse_lock("[lock]\nidle_after = -1\n").idle_after, None);
    }

    #[test]
    fn the_directory_is_the_option_or_the_users() {
        assert_eq!(config_dir(Some(Path::new("/c"))), PathBuf::from("/c"));
    }
}
