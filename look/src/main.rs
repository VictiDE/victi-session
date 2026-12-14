//! `victi-look`: looks for VictiDE (docs/looks.md). Packs, verifies,
//! installs, lists, describes, removes, approves and exports looks.
//! Nothing here contacts the network, and nothing a package holds runs
//! when it is installed.

use victi_look::{archive, export, ops, victi_version};

use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use victi_config::look;

const USAGE: &str = "usage:
  victi-look pack DIR [-o FILE] [--sign SECRET_KEY]   pack a look's folder into ID-VERSION.victilook
  victi-look verify FILE [--json]                     check a package: every rule, its signature
  victi-look check DIR|ID [--scaena PROG [--scenes DIR]] [--json]
                                                      the checks made before a look is applied
                                                      (a part's scenes beside VictiDE's lib/ of DIR,
                                                      or of the installed scenes)
  victi-look install FILE [--system [--root DIR]] [--yes [--program]]
                                                      install (or update) a look (--program too
                                                      for a shell look: it is a program)
  victi-look list [--json]                            the looks installed
  victi-look info ID|FILE [--json]                    what a look is, changes and asks
  victi-look remove ID                                remove a look of yours
  victi-look approve ID [--program]                   approve what an installed look asks
                                                      (--program for a shell look)
  victi-look export [-o FILE] [--id ID] [--name NAME] your changes to the look in use, as a look made on it
  victi-look new --from ID DIR [--id NEW] [--name NAME] [--scenes DIR]
                                                      start a look made on the installed look ID
  victi-look --version";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("victi-look: {e}");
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

/// The words that are not options (nor options' values).
fn plain(args: &[String]) -> Vec<String> {
    let with_value = [
        "-o", "--sign", "--scaena", "--scenes", "--root", "--id", "--name", "--from",
    ];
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

fn config_dir() -> Option<PathBuf> {
    victi_config::config_dir()
}

fn print_info(v: &serde_json::Value) {
    let s = |k: &str| v[k].as_str().unwrap_or("").to_owned();
    println!(
        "{} {} ({}), a {} look",
        s("name"),
        s("version"),
        s("id"),
        s("kind")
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
    for c in v["changes"].as_array().into_iter().flatten() {
        println!("  {}", c.as_str().unwrap_or(""));
    }
    let asks: Vec<&str> = v["asks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a.as_str())
        .collect();
    if asks.is_empty() {
        // Every way a look holds logic or reaches anything is a line of
        // its asks (Luau files, programs it runs, services, the keyboard,
        // its own programs): none.
        println!(
            "  asks for nothing: no logic (Luau), no programs, no services, never the keyboard"
        );
    } else {
        println!("  asks:");
        for a in asks {
            println!("    {a}");
        }
    }
    for n in v["notes"].as_array().into_iter().flatten() {
        println!("  note: {}", n.as_str().unwrap_or(""));
    }
    let missing: Vec<&str> = v["missing"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a.as_str())
        .collect();
    if !missing.is_empty() {
        println!("  not installed here (it comes up without them; what stops working):");
        for m in missing {
            println!("    {m}");
        }
    }
    if let Some(u) = v["unmet"].as_str() {
        println!("  cannot be applied here: {u}");
    }
}

/// The second question a shell look is installed or approved with: it is
/// a program, by its author. `--program` answers it where no one can be
/// asked; otherwise the person types the look's id.
fn program_confirmed(v: &serde_json::Value, given: bool) -> bool {
    if !v["program"].as_bool().unwrap_or(false) {
        return true;
    }
    let s = |k: &str| v[k].as_str().unwrap_or("").to_owned();
    let by = if s("author").is_empty() {
        "an author it does not name".to_owned()
    } else {
        s("author")
    };
    let said = format!(
        "{} is a program by {by}: it runs its own code with your rights and can do anything you can do",
        s("name")
    );
    if given {
        return true;
    }
    if !std::io::stdin().is_terminal() {
        eprintln!(
            "victi-look: {said}; say --program too to install or approve it as a program you trust"
        );
        return false;
    }
    print!(
        "{said}.\nType its id ({}) if you trust {by} as you would any program you install: ",
        s("id")
    );
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
    line.trim() == s("id")
}

fn run(args: &[String]) -> Result<(), String> {
    let cmd = args.first().map(String::as_str).unwrap_or("");
    let rest = &args[args.len().min(1)..];
    let words = plain(rest);
    let json = flag(rest, "--json");
    match cmd {
        "--version" => {
            println!("{}", victi_version::line("victi-look"));
            Ok(())
        }
        "" | "-h" | "--help" | "help" => {
            println!("{USAGE}");
            Ok(())
        }
        "pack" => {
            let dir = PathBuf::from(words.first().ok_or(USAGE)?);
            let c = ops::check_folder(&dir)?;
            let m = &c.manifest;
            let out = value(rest, "-o").map(PathBuf::from).unwrap_or_else(|| {
                PathBuf::from(format!("{}-{}.victilook", m.look.id, m.look.version))
            });
            let entries = look::scan::walk(&dir)?;
            std::fs::write(dir.join(archive::SUMS), archive::sums_of(&dir, &entries)?)
                .map_err(|e| e.to_string())?;
            let _ = std::fs::remove_file(dir.join(archive::SIG));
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
            archive::pack(&dir, &out)?;
            println!("{}", out.display());
            Ok(())
        }
        "verify" => {
            let file = PathBuf::from(words.first().ok_or(USAGE)?);
            let v = ops::verify(&file, None)?;
            let info = ops::describe(
                &v.checked.manifest,
                Some(&v.checked.findings),
                Some(&v.signed),
                None,
            );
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
            let dir = if Path::new(what).join("look.toml").is_file() {
                PathBuf::from(what)
            } else {
                look::find(what)?
                    .dir
                    .ok_or("VictiDE's own look: nothing to check")?
            };
            let c = ops::check_folder(&dir)?;
            if c.manifest.look.kind == look::Kind::Derived {
                let scenes = value(rest, "--scenes")
                    .map(PathBuf::from)
                    .or_else(ops::installed_scenes);
                ops::check_derived(&dir, &c.manifest, scenes.as_deref())?;
            }
            if let Some(s) = value(rest, "--scaena") {
                let scenes = value(rest, "--scenes")
                    .map(PathBuf::from)
                    .or_else(ops::installed_scenes);
                ops::check_scenes(&dir, &c.manifest, Path::new(&s), scenes.as_deref())?;
            }
            if json {
                println!(
                    "{}",
                    serde_json::json!({"ok": true, "hash": c.findings.hash, "asks": c.findings.asks.lines(), "notes": c.findings.notes})
                );
            } else {
                println!("ok: {} {}", c.manifest.look.id, c.manifest.look.version);
            }
            Ok(())
        }
        "install" => {
            let file = PathBuf::from(words.first().ok_or(USAGE)?);
            let system = flag(rest, "--system");
            let root = value(rest, "--root").map(PathBuf::from);
            let target = ops::target_dir(system, root.as_deref())?;
            let yes = flag(rest, "--yes");
            let approvals = if system { None } else { ops::approvals_path() };
            let mut ask = |v: &ops::Verified, new: &std::collections::BTreeSet<String>| {
                let info = ops::describe(
                    &v.checked.manifest,
                    Some(&v.checked.findings),
                    Some(&v.signed),
                    None,
                );
                print_info(&info);
                if !new.is_empty() {
                    println!(
                        "  asked now (new since the version you approved, if you approved one):"
                    );
                    for n in new {
                        println!("    {}", look::scan::describe_line(n));
                    }
                }
                let first = if yes {
                    true
                } else if !std::io::stdin().is_terminal() {
                    eprintln!(
                        "victi-look: this look runs logic; say --yes to approve what it asks"
                    );
                    false
                } else {
                    print!("Install it and allow what it asks? [y/N] ");
                    let _ = std::io::stdout().flush();
                    let mut line = String::new();
                    let _ = std::io::stdin().read_line(&mut line);
                    line.trim().eq_ignore_ascii_case("y") || line.trim().eq_ignore_ascii_case("yes")
                };
                if first && program_confirmed(&info, flag(rest, "--program")) {
                    ops::Consent::Yes
                } else {
                    ops::Consent::No
                }
            };
            let (id, how) = ops::install(&file, &target, system, approvals.as_deref(), &mut ask)?;
            match how {
                ops::Installed::New => println!("installed {id} in {}", target.join(&id).display()),
                ops::Installed::Updated { from } => {
                    println!(
                        "updated {id} (was {from}) in {}",
                        target.join(&id).display()
                    )
                }
            }
            Ok(())
        }
        "list" => {
            let active = ops::active_id(config_dir().as_deref());
            let (looks, bad) = look::list();
            let approvals = ops::approvals_path()
                .map(|p| look::approvals::Approvals::load(&p))
                .unwrap_or_default();
            if json {
                let v: Vec<serde_json::Value> = looks
                    .iter()
                    .map(|l| {
                        let mut d = ops::describe(&l.manifest, None, None, l.dir.as_deref());
                        d["origin"] = l.origin.name().into();
                        d["active"] = (l.id() == active).into();
                        d["system_copy"] = ops::system_copy(l).map(|(v, _)| v).into();
                        if let Some((word, said)) = ops::approval_state(l, &approvals) {
                            d["approval"] = word.into();
                            d["approval_said"] = said.into();
                        }
                        d
                    })
                    .collect();
                println!("{}", serde_json::Value::Array(v));
            } else {
                for l in &looks {
                    let m = &l.manifest.look;
                    println!(
                        "{} {:<24} {:<10} {:<6} {} ({})",
                        if l.id() == active { "*" } else { " " },
                        m.id,
                        m.version,
                        m.kind.name(),
                        m.name,
                        l.origin.name()
                    );
                    if let Some((word, said)) = ops::approval_state(l, &approvals)
                        && word != "approved"
                    {
                        println!("    {said}");
                    }
                    if let Some((version, dir)) = ops::system_copy(l) {
                        println!(
                            "    yours is the one used; the system has {} {version} ({}): victi-look remove {} to use that one",
                            m.id,
                            dir.display(),
                            m.id
                        );
                    }
                }
            }
            for (p, e) in bad {
                eprintln!("victi-look: {}: {e}", p.display());
            }
            Ok(())
        }
        "info" => {
            let what = words.first().ok_or(USAGE)?;
            let info = if what.ends_with(".victilook") || Path::new(what).is_file() {
                let v = ops::verify(Path::new(what), None)?;
                ops::describe(
                    &v.checked.manifest,
                    Some(&v.checked.findings),
                    Some(&v.signed),
                    None,
                )
            } else {
                let l = look::find(what)?;
                let findings = l.dir.as_deref().map(ops::check_folder).transpose();
                match findings {
                    Ok(c) => ops::describe(
                        &l.manifest,
                        c.as_ref().map(|c| &c.findings),
                        None,
                        l.dir.as_deref(),
                    ),
                    Err(e) => {
                        let mut d = ops::describe(&l.manifest, None, None, l.dir.as_deref());
                        d["problem"] = e.into();
                        d
                    }
                }
            };
            if json {
                println!("{info}");
            } else {
                print_info(&info);
            }
            Ok(())
        }
        "remove" => {
            let id = words.first().ok_or(USAGE)?;
            let dir = ops::remove(id, &ops::active_id(config_dir().as_deref()))?;
            println!("removed {}", dir.display());
            Ok(())
        }
        "approve" => {
            let id = words.first().ok_or(USAGE)?;
            let path = ops::approvals_path().ok_or("no state folder ($HOME)")?;
            let l = look::find(id)?;
            let info = ops::describe(&l.manifest, None, None, l.dir.as_deref());
            if !program_confirmed(&info, flag(rest, "--program")) {
                return Err(format!("{id} is not approved"));
            }
            let asks = ops::approve(id, &path)?;
            println!("approved {id}{}", if asks.is_empty() { "" } else { ":" });
            for a in asks {
                println!("  {a}");
            }
            Ok(())
        }
        "export" => {
            let id = value(rest, "--id").unwrap_or_else(|| "my-look".into());
            let name = value(rest, "--name").unwrap_or_else(|| "My look".into());
            let out = value(rest, "-o")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(format!("{id}.victilook")));
            let tmp = tempfile::Builder::new()
                .prefix("victi-look-export-")
                .tempdir()
                .map_err(|e| e.to_string())?;
            let dir = tmp.path().join(&id);
            export::export_to(&dir, &id, &name, config_dir().as_deref())?;
            ops::check_folder(&dir)?;
            archive::pack(&dir, &out)?;
            println!("{}", out.display());
            Ok(())
        }
        "new" => {
            let from = value(rest, "--from").ok_or_else(|| format!("new: --from ID\n{USAGE}"))?;
            let dir = words
                .first()
                .map(PathBuf::from)
                .ok_or_else(|| format!("new: the folder to write it in\n{USAGE}"))?;
            let id = value(rest, "--id").unwrap_or_else(|| {
                dir.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("my-look")
                    .to_owned()
            });
            let name = value(rest, "--name").unwrap_or_else(|| id.clone());
            let scenes = value(rest, "--scenes")
                .map(PathBuf::from)
                .or_else(ops::installed_scenes);
            export::new_from(&dir, &from, &id, &name, scenes.as_deref())?;
            println!("{}", dir.join("look.toml").display());
            Ok(())
        }
        other => Err(format!("unknown command {other:?}\n{USAGE}")),
    }
}
