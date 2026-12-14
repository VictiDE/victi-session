//! What `victi-plugin` does: check, verify, install (from a file or an
//! address), list, info, enable, disable, approve, remove (docs/plugins.md,
//! §9). The archive, the signature and the approvals are looks' code.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use victi_config::approvals::{Approvals, Standing};
use victi_config::look::Origin;
use victi_config::look::manifest::reserved_id;
use victi_config::look::version::Version;
use victi_config::plugin::scan::Findings;
use victi_config::plugin::{self, Manifest, Plugin, Readiness};

use crate::archive;
use crate::ops::{Consent, Installed};
use crate::sign::{self, Signed};

/// Everything checked of a plugin's folder.
#[derive(Debug)]
pub struct Checked {
    pub manifest: Manifest,
    pub findings: Findings,
}

/// The checks of a folder that need nothing running: the manifest, the
/// files, the Luau's rules (no colour, font or size; the kit's icons).
pub fn check_folder(dir: &Path) -> Result<Checked, String> {
    let text = fs::read_to_string(dir.join("plugin.toml"))
        .map_err(|_| format!("{}: no plugin.toml", dir.display()))?;
    let manifest = Manifest::parse(&text)?;
    let findings = plugin::scan::check_dir(dir, &manifest)?;
    crate::ops::check_effects(dir, &manifest.effects)?;
    Ok(Checked { manifest, findings })
}

/// Each Luau file compiled by the shell's plugin host (`victi-shell
/// plugin-host --check DIR`), when it is installed: `None` when it is not.
pub fn compile(dir: &Path) -> Option<Result<(), String>> {
    let prog = std::env::var_os("VICTI_SHELL").unwrap_or_else(|| "victi-shell".into());
    let out = std::process::Command::new(prog)
        .args(["plugin-host", "--check"])
        .arg(dir)
        .output()
        .ok()?;
    Some(if out.status.success() {
        Ok(())
    } else {
        let e = String::from_utf8_lossy(&out.stderr);
        Err(e.lines().last().unwrap_or("it does not compile").to_owned())
    })
}

/// A package unpacked into a temporary folder and every rule checked.
pub struct Verified {
    pub checked: Checked,
    pub signed: Signed,
    _tmp: Option<tempfile::TempDir>,
}

/// Verifies a `.victiplugin`, unpacked into `into` (or a temporary folder).
pub fn verify(file: &Path, into: Option<&Path>) -> Result<Verified, String> {
    let (tmp, dest) = match into {
        Some(d) => (None, d.to_owned()),
        None => {
            let t = tempfile::Builder::new()
                .prefix("victi-plugin-")
                .tempdir()
                .map_err(|e| e.to_string())?;
            let p = t.path().join("plugin");
            (Some(t), p)
        }
    };
    fs::create_dir(&dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    let raw = archive::unpack_with(file, &dest, &archive::PLUGIN)?;
    if let Some(x) = raw.executables.iter().next() {
        return Err(format!(
            "\"{x}\": an executable file (a plugin holds no programs)"
        ));
    }
    let checked = check_folder(&dest)?;
    let signed = sign::verify(&raw.sums, raw.signature.as_deref(), &sign::key_dirs())?;
    Ok(Verified {
        checked,
        signed,
        _tmp: tmp,
    })
}

/// What `info` says of a plugin, also as JSON.
pub fn describe(
    m: &Manifest,
    f: Option<&Findings>,
    signed: Option<&Signed>,
    dir: Option<&Path>,
    state: Option<(&str, String)>,
) -> serde_json::Value {
    let unmet = m.unmet(Version::victide());
    let perms: Vec<serde_json::Value> = m
        .permissions
        .describe()
        .into_iter()
        .map(|(what, why)| serde_json::json!({ "what": what, "why": why }))
        .collect();
    // The plugin's own texts, cleaned where they leave for a person
    // (victi-config's `shown`; the permissions are cleaned as worded).
    use victi_config::shown;
    serde_json::json!({
        "id": m.plugin.id,
        "name": shown::name(&m.plugin.name),
        "version": shown::name(&m.plugin.version),
        "author": shown::name(&m.plugin.author),
        "licence": shown::name(&m.plugin.licence),
        // Its line breaks kept (each line cleaned): Settings shows them.
        "description": m.plugin.description.lines().map(|l| shown::clean_to(l, 1000)).collect::<Vec<_>>().join("\n"),
        "kind": m.plugin.kind.name(),
        "kind_label": m.plugin.kind.label(),
        "icon": m.plugin.icon,
        "api": m.requires.api,
        "provides": m.shell.as_ref().map(|s| s.provides.iter().map(|p| p.name()).collect::<Vec<_>>()).unwrap_or_default(),
        "layouts": m.metator.is_some(),
        "folder": dir.map(|d| d.display().to_string()),
        "permissions": perms,
        "asks": f.map(|f| f.asks.iter().cloned().collect::<Vec<_>>()).unwrap_or_default(),
        "clipboard_history": m.permissions.clipboard_history,
        "notes": f.map(|f| f.notes.iter().map(|n| shown::clean(n)).collect::<Vec<_>>()).unwrap_or_default(),
        "hash": f.map(|f| f.hash.clone()),
        "signature": signed.map(|s| shown::clean(&s.describe())),
        "options": m.options.keys().collect::<Vec<_>>(),
        "runnable": unmet.is_none(),
        "unmet": unmet.map(|u| shown::clean(&u)),
        "state": state.as_ref().map(|s| s.0),
        "why": state.map(|s| shown::clean(&s.1)),
    })
}

/// Fetches `url` (`https://` only) into a file of `dir`, through `curl`:
/// at most 32 MiB, 60 s, redirects only to `https://`, no configuration
/// file read. The file's path.
pub fn fetch(url: &str, dir: &Path) -> Result<PathBuf, String> {
    if !url.starts_with("https://") {
        return Err("only an https:// address is fetched".into());
    }
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("an address with spaces or control characters".into());
    }
    let out = dir.join("download.victiplugin");
    let st = std::process::Command::new("curl")
        .args([
            "-q",
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--max-redirs",
            "3",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-filesize",
            "33554432",
            "--max-time",
            "60",
            "--output",
        ])
        .arg(&out)
        .arg("--")
        .arg(url)
        .output()
        .map_err(|e| format!("cannot run curl: {e}"))?;
    if !st.status.success() {
        return Err(format!(
            "could not fetch {url}: {}",
            String::from_utf8_lossy(&st.stderr).trim()
        ));
    }
    Ok(out)
}

/// Installs (or updates) a plugin of the person's from a package. `ask` is
/// called with what it asks, the new asks marked, unless an approval stands
/// or carries over. Installing does not enable it.
pub fn install(
    file: &Path,
    target: &Path,
    approvals_path: &Path,
    ask: &mut dyn FnMut(&Verified, &BTreeSet<String>) -> Consent,
) -> Result<(String, Installed), String> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o755)
        .create(target)
        .map_err(|e| format!("{}: {e}", target.display()))?;
    let staging = target.join(format!(".install-{}", std::process::id()));
    let _ = fs::remove_dir_all(&staging);
    let result = (|| {
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&staging)
            .map_err(|e| e.to_string())?;
        let v = verify(file, Some(&staging.join("plugin")))?;
        let m = &v.checked.manifest;
        let id = m.plugin.id.clone();
        if reserved_id(&id) {
            return Err(format!(
                "\"{id}\" is VictiDE's own id: only the system's plugins may have it"
            ));
        }
        let lines = v.checked.findings.asks.clone();
        let a = Approvals::load(approvals_path);
        let standing = a.standing(&id, &m.plugin.version, &v.checked.findings.hash, &lines);
        let carried = match &standing {
            Standing::Approved => None,
            Standing::CarriedOver { from, from_hash } => {
                Some(Some((from.clone(), from_hash.clone())))
            }
            _ => match ask(&v, standing.to_ask(&lines)) {
                Consent::Yes => Some(None),
                Consent::No => {
                    return Err("not installed: its permissions were not approved".into());
                }
            },
        };
        let final_dir = target.join(&id);
        let old_version = Plugin::load(&final_dir, Origin::User)
            .ok()
            .map(|p| p.manifest.plugin.version);
        let renamed = staging.join(&id);
        fs::rename(staging.join("plugin"), &renamed).map_err(|e| e.to_string())?;
        crate::ops::swap_into(&renamed, &final_dir)?;
        if let Some(carried) = carried {
            let mut a = Approvals::load(approvals_path);
            match carried {
                Some((from, from_hash)) => a.carry(
                    &id,
                    &m.plugin.version,
                    &v.checked.findings.hash,
                    lines,
                    &from,
                    &from_hash,
                ),
                None => a.record(
                    &id,
                    &m.plugin.version,
                    &v.checked.findings.hash,
                    lines,
                    None,
                ),
            }
            a.save(approvals_path)?;
        }
        Ok((
            id,
            match old_version {
                Some(from) => Installed::Updated { from },
                None => Installed::New,
            },
        ))
    })();
    let _ = fs::remove_dir_all(&staging);
    result
}

/// Removes a plugin of the person's (never the system's), disabling it
/// first; its data folder too when `data`.
pub fn remove(id: &str, config_dir: Option<&Path>, data: bool) -> Result<PathBuf, String> {
    let dir = plugin::user_dir().ok_or("no home folder")?.join(id);
    if !victi_config::look::manifest::valid_id(id) || !dir.join("plugin.toml").is_file() {
        let system = plugin::system_dirs()
            .iter()
            .any(|d| d.join(id).join("plugin.toml").is_file());
        return Err(if system {
            format!(
                "\"{id}\" is one of the system's plugins: it is removed with its package (disable it instead)"
            )
        } else {
            format!("no plugin \"{id}\" of yours is installed")
        });
    }
    if let Some(c) = config_dir {
        // A system plugin of the same id stays installed: then it stays on.
        let shadowed = plugin::system_dirs()
            .iter()
            .any(|d| d.join(id).join("plugin.toml").is_file());
        if !shadowed {
            plugin::set_enabled(c, id, false)?;
        }
    }
    fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    if data && let Some(d) = plugin::data_dir(id) {
        let _ = fs::remove_dir_all(d);
    }
    Ok(dir)
}

/// Each installed plugin with its state (`enabled` from victi.toml).
pub fn list(enabled: &[String]) -> (Vec<serde_json::Value>, Vec<(PathBuf, String)>) {
    let approvals = plugin::approvals();
    let (all, bad) = plugin::list();
    let out = all
        .iter()
        .map(|p| {
            let on = enabled.iter().any(|e| e == p.id());
            let r = plugin::readiness(p, &approvals);
            let state = match (&r, on) {
                (Readiness::Runs { .. }, true) => "enabled",
                (Readiness::Runs { .. }, false) | (Readiness::NeedsApproval { .. }, false) => {
                    "disabled"
                }
                (other, _) => other.state(),
            };
            let mut v = describe(
                &p.manifest,
                None,
                None,
                Some(&p.dir),
                Some((state, r.why())),
            );
            v["enabled"] = on.into();
            v["origin"] = p.origin.name().into();
            v
        })
        .collect();
    (out, bad)
}

/// The enabled plugins in `config_dir`'s victi.toml.
pub fn enabled(config_dir: Option<&Path>) -> Vec<String> {
    config_dir
        .and_then(|d| victi_config::load_dir::<victi_config::SharedConfig>(d).ok())
        .map(|c| c.plugins.enabled)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
