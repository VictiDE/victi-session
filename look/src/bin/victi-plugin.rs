//! `victi-plugin`: plugins for VictiDE (docs/plugins.md). Packs, verifies,
//! installs (from a file or an address to one), lists, describes, enables,
//! disables, approves and removes plugins. Nothing here contacts the
//! network but `install https://…`, and nothing a package holds runs when it
//! is installed.

use std::collections::BTreeSet;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use victi_config::plugin::{self, Readiness};
use victi_look::ops::{Consent, Installed};
use victi_look::{archive, plugin as ops, victi_version};

const USAGE: &str = "usage:
  victi-plugin pack DIR [-o FILE] [--sign SECRET_KEY]  pack a plugin's folder into ID-VERSION.victiplugin
  victi-plugin verify FILE|DIR [--json]                check a package or a folder: every rule, its signature
  victi-plugin check DIR|ID [--json]                   the checks made before a plugin runs, its Luau compiled
  victi-plugin run DIR [--yes]                         run a plugin from its folder while this runs (development)
  victi-plugin install FILE|URL [--yes]                install (or update) a plugin; it stays off
  victi-plugin get URL -o FILE                         only fetch a package (https://), to look at before installing
  victi-plugin list [--json]                           the plugins installed, and which are on
  victi-plugin info ID|FILE [--json]                   what a plugin is, shows and asks
  victi-plugin enable ID [--yes]                       turn it on (asking to approve what it asks first)
  victi-plugin disable ID                              turn it off
  victi-plugin approve ID                              approve what an installed plugin asks
  victi-plugin remove ID [--data]                      remove a plugin of yours (and its data)
  victi-plugin --version";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("victi-plugin: {e}");
            ExitCode::FAILURE
        }
    }
}

fn flag(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

fn value(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn plain(args: &[String]) -> Vec<String> {
    let with_value = ["-o", "--sign"];
    let mut out = Vec::new();
    let mut skip = false;
    for a in args {
        if skip {
            skip = false;
            continue;
        }
        if with_value.contains(&a.as_str()) {
            skip = true;
        } else if !a.starts_with('-') {
            out.push(a.clone());
        }
    }
    out
}

fn print_info(v: &serde_json::Value) {
    let s = |k: &str| v[k].as_str().unwrap_or("").to_owned();
    println!(
        "{} {} ({}), {}",
        s("name"),
        s("version"),
        s("id"),
        s("kind_label").to_lowercase()
    );
    if !s("author").is_empty() {
        println!(
            "  by {}{}",
            s("author"),
            if s("licence").is_empty() {
                String::new()
            } else {
                format!(", {}", s("licence"))
            }
        );
    }
    // The author's words, each line marked as theirs: a line of the
    // description cannot pass for one of this tool's.
    for line in s("description").lines() {
        println!("  > {line}");
    }
    if let Some(sig) = v["signature"].as_str() {
        println!("  {sig}");
    }
    let shows: Vec<&str> = v["provides"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str())
        .collect();
    if !shows.is_empty() {
        println!("  shows: {}", shows.join(", "));
    }
    let perms = v["permissions"].as_array().cloned().unwrap_or_default();
    if perms.is_empty() {
        println!("  asks for nothing but its own data folder");
    } else {
        println!("  it:");
        for p in perms {
            let why = p["why"].as_str().unwrap_or("");
            if why.is_empty() {
                println!("    {}", p["what"].as_str().unwrap_or(""));
            } else {
                println!("    {} ({why})", p["what"].as_str().unwrap_or(""));
            }
        }
    }
    for n in v["notes"].as_array().into_iter().flatten() {
        println!("  note: {}", n.as_str().unwrap_or(""));
    }
    if let Some(u) = v["unmet"].as_str() {
        println!("  cannot run here: {u}");
    }
    if let (Some(state), Some(why)) = (v["state"].as_str(), v["why"].as_str())
        && !why.is_empty()
    {
        println!("  {state}: {why}");
    }
}

/// Asks the person on the terminal; `--yes` answers for them.
fn ask_yes(question: &str, yes: bool) -> Consent {
    if yes {
        return Consent::Yes;
    }
    if !std::io::stdin().is_terminal() {
        eprintln!("victi-plugin: say --yes to approve what it asks");
        return Consent::No;
    }
    print!("{question} [y/N] ");
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
    if line.trim().eq_ignore_ascii_case("y") || line.trim().eq_ignore_ascii_case("yes") {
        Consent::Yes
    } else {
        Consent::No
    }
}

fn print_new(new: &BTreeSet<String>) {
    if !new.is_empty() {
        println!("  new since the version you approved:");
        for n in new {
            println!("    {n}");
        }
    }
}

fn config_dir() -> Option<PathBuf> {
    victi_config::config_dir()
}

fn run(args: &[String]) -> Result<(), String> {
    let cmd = args.first().map(String::as_str).unwrap_or("");
    let rest = &args[args.len().min(1)..];
    let words = plain(rest);
    let json = flag(rest, "--json");
    let yes = flag(rest, "--yes");
    match cmd {
        "--version" => {
            println!("{}", victi_version::line("victi-plugin"));
            Ok(())
        }
        "" | "-h" | "--help" | "help" => {
            println!("{USAGE}");
            Ok(())
        }
        "pack" => {
            let dir = PathBuf::from(words.first().ok_or(USAGE)?);
            let c = ops::check_folder(&dir)?;
            if let Some(Err(e)) = ops::compile(&dir) {
                return Err(e);
            }
            let m = &c.manifest;
            let out = value(rest, "-o").map(PathBuf::from).unwrap_or_else(|| {
                PathBuf::from(format!("{}-{}.victiplugin", m.plugin.id, m.plugin.version))
            });
            let _ = std::fs::remove_file(dir.join(archive::SIG));
            let entries = victi_config::package::walk(&dir, &archive::PLUGIN.caps)?;
            std::fs::write(dir.join(archive::SUMS), archive::sums_of(&dir, &entries)?)
                .map_err(|e| e.to_string())?;
            if let Some(key) = value(rest, "--sign") {
                let st = std::process::Command::new("minisign")
                    .args(["-S", "-s", &key, "-m"])
                    .arg(dir.join(archive::SUMS))
                    .arg("-x")
                    .arg(dir.join(archive::SIG))
                    .status()
                    .map_err(|e| format!("cannot run minisign to sign: {e}"))?;
                if !st.success() {
                    return Err("minisign did not sign".into());
                }
            }
            archive::pack_with(&dir, &out, &archive::PLUGIN)?;
            println!("{}", out.display());
            Ok(())
        }
        "verify" => {
            let what = PathBuf::from(words.first().ok_or(USAGE)?);
            let info = if what.is_dir() {
                let c = ops::check_folder(&what)?;
                ops::describe(&c.manifest, Some(&c.findings), None, Some(&what), None)
            } else {
                let v = ops::verify(&what, None)?;
                ops::describe(
                    &v.checked.manifest,
                    Some(&v.checked.findings),
                    Some(&v.signed),
                    None,
                    None,
                )
            };
            if json {
                println!("{info}");
            } else {
                print_info(&info);
                println!("  ok: it would install");
            }
            Ok(())
        }
        "check" => {
            let what = words.first().ok_or(USAGE)?;
            let dir = if Path::new(what).is_dir() {
                PathBuf::from(what)
            } else {
                plugin::find(what)?.dir
            };
            let c = ops::check_folder(&dir)?;
            let compiled = ops::compile(&dir);
            if let Some(Err(e)) = &compiled {
                return Err(e.clone());
            }
            if json {
                println!(
                    "{}",
                    serde_json::json!({"ok": true, "hash": c.findings.hash, "asks": c.findings.asks, "notes": c.findings.notes, "compiled": compiled.is_some()})
                );
            } else {
                println!("ok: {} {}", c.manifest.plugin.id, c.manifest.plugin.version);
                if compiled.is_none() {
                    println!("  (its Luau was not compiled: victi-shell is not installed here)");
                }
            }
            Ok(())
        }
        // Development: the folder's plugin runs in the session's shell for as
        // long as this does, started again whenever a file of it changes;
        // nothing is installed or approved, and nothing stays.
        "run" => {
            let what = words.first().ok_or(USAGE)?;
            let dir = std::fs::canonicalize(what).map_err(|e| format!("{what}: {e}"))?;
            let c = ops::check_folder(&dir)?;
            if let Some(Err(e)) = ops::compile(&dir) {
                return Err(e);
            }
            print_info(&ops::describe(
                &c.manifest,
                Some(&c.findings),
                None,
                Some(&dir),
                None,
            ));
            match ask_yes("Run it here, allowing what it asks, while this runs?", yes) {
                Consent::Yes => {}
                Consent::No => return Err("not run: its permissions were not agreed to".into()),
            }
            println!(
                "running {} from {} (Ctrl+C ends it; a change of its files starts it again)",
                c.manifest.plugin.id,
                dir.display()
            );
            let status = std::process::Command::new("victi-shell")
                .args(["msg", "plugin", "dev"])
                .arg(&dir)
                .status()
                .map_err(|e| format!("victi-shell: {e}"))?;
            if status.success() {
                Ok(())
            } else {
                Err("the shell ended the run".into())
            }
        }
        "install" => {
            let what = words.first().ok_or(USAGE)?;
            let tmp = tempfile::Builder::new()
                .prefix("victi-plugin-get-")
                .tempdir()
                .map_err(|e| e.to_string())?;
            let file = if what.contains("://") {
                ops::fetch(what, tmp.path())?
            } else {
                PathBuf::from(what)
            };
            let target = plugin::user_dir().ok_or("no home folder ($HOME) to install into")?;
            let approvals = plugin::approvals_path().ok_or("no state folder ($HOME)")?;
            let mut ask = |v: &ops::Verified, new: &BTreeSet<String>| {
                let info = ops::describe(
                    &v.checked.manifest,
                    Some(&v.checked.findings),
                    Some(&v.signed),
                    None,
                    None,
                );
                print_info(&info);
                print_new(new);
                ask_yes("Install it and allow what it asks?", yes)
            };
            let (id, how) = ops::install(&file, &target, &approvals, &mut ask)?;
            match how {
                Installed::New => println!(
                    "installed {id} in {}; turn it on with victi-plugin enable {id}",
                    target.join(&id).display()
                ),
                Installed::Updated { from } => println!(
                    "updated {id} (was {from}) in {}",
                    target.join(&id).display()
                ),
            }
            Ok(())
        }
        "get" => {
            // Fetched once, then shown and installed from the same file:
            // what is approved is what was looked at.
            let url = words.first().ok_or(USAGE)?;
            let out = PathBuf::from(value(rest, "-o").ok_or(USAGE)?);
            let tmp = tempfile::Builder::new()
                .prefix("victi-plugin-get-")
                .tempdir()
                .map_err(|e| e.to_string())?;
            let file = ops::fetch(url, tmp.path())?;
            std::fs::copy(&file, &out).map_err(|e| format!("{}: {e}", out.display()))?;
            println!("{}", out.display());
            Ok(())
        }
        "list" => {
            let (list, bad) = ops::list(&ops::enabled(config_dir().as_deref()));
            if json {
                println!("{}", serde_json::Value::Array(list));
            } else {
                for v in &list {
                    let s = |k: &str| v[k].as_str().unwrap_or("").to_owned();
                    println!(
                        "{} {:<24} {:<10} {:<10} {} ({}){}",
                        if v["enabled"] == true { "*" } else { " " },
                        s("id"),
                        s("version"),
                        s("kind"),
                        s("name"),
                        s("origin"),
                        match s("why").as_str() {
                            "" => String::new(),
                            w => format!(": {} — {w}", s("state")),
                        }
                    );
                }
            }
            for (p, e) in bad {
                eprintln!("victi-plugin: {}: {e}", p.display());
            }
            Ok(())
        }
        "info" => {
            let what = words.first().ok_or(USAGE)?;
            let info = if what.ends_with(".victiplugin") || Path::new(what).is_file() {
                let v = ops::verify(Path::new(what), None)?;
                ops::describe(
                    &v.checked.manifest,
                    Some(&v.checked.findings),
                    Some(&v.signed),
                    None,
                    None,
                )
            } else {
                let p = plugin::find(what)?;
                let r = plugin::readiness(&p, &plugin::approvals());
                let on = ops::enabled(config_dir().as_deref())
                    .iter()
                    .any(|e| e == what);
                let state = match (&r, on) {
                    (Readiness::Runs { .. }, true) => "enabled",
                    (Readiness::Runs { .. } | Readiness::NeedsApproval { .. }, false) => "disabled",
                    (other, _) => other.state(),
                };
                let f = p.check().ok();
                let mut v = ops::describe(
                    &p.manifest,
                    f.as_ref(),
                    None,
                    Some(&p.dir),
                    Some((state, r.why())),
                );
                v["origin"] = p.origin.name().into();
                v
            };
            if json {
                println!("{info}");
            } else {
                print_info(&info);
            }
            Ok(())
        }
        "enable" => {
            let id = words.first().ok_or(USAGE)?;
            let p = plugin::find(id)?;
            match plugin::readiness(&p, &plugin::approvals()) {
                Readiness::Runs { .. } => {}
                Readiness::NeedsApproval { new, .. } => {
                    let f = p.check()?;
                    print_info(&ops::describe(
                        &p.manifest,
                        Some(&f),
                        None,
                        Some(&p.dir),
                        None,
                    ));
                    print_new(&new);
                    match ask_yes("Turn it on and allow what it asks?", yes) {
                        Consent::Yes => plugin::approve(&p)?,
                        Consent::No => {
                            return Err("not enabled: its permissions were not approved".into());
                        }
                    }
                }
                other => return Err(format!("{id} cannot run: {}", other.why())),
            }
            let dir = config_dir().ok_or("no configuration folder")?;
            if plugin::set_enabled(&dir, id, true)? {
                println!("enabled {id}");
            } else {
                println!("{id} was on already");
            }
            Ok(())
        }
        "disable" => {
            let id = words.first().ok_or(USAGE)?;
            let dir = config_dir().ok_or("no configuration folder")?;
            if plugin::set_enabled(&dir, id, false)? {
                println!("disabled {id}");
            } else {
                println!("{id} was off already");
            }
            Ok(())
        }
        "approve" => {
            let id = words.first().ok_or(USAGE)?;
            let p = plugin::find(id)?;
            plugin::approve(&p)?;
            println!("approved {id}");
            for (what, _) in p.manifest.permissions.describe() {
                println!("  {what}");
            }
            Ok(())
        }
        "remove" => {
            let id = words.first().ok_or(USAGE)?;
            let dir = ops::remove(id, config_dir().as_deref(), flag(rest, "--data"))?;
            println!("removed {}", dir.display());
            Ok(())
        }
        other => Err(format!("unknown command {other:?}\n{USAGE}")),
    }
}
