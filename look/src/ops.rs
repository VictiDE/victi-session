//! What `victi-look` does: check, verify, install, list, info, remove,
//! approve, export (docs/looks.md, §5).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use victi_config::look::approvals::{self, Approvals, Standing};
use victi_config::look::manifest::{Kind, Manifest, reserved_id};
use victi_config::look::scan::{self, Findings};
use victi_config::look::{self, Level, Look, Origin, Version};

use crate::archive::{self, Unpacked};
use crate::shader;
use crate::sign::{self, Signed};

/// Everything checked of a look's folder.
#[derive(Debug)]
pub struct Checked {
    pub manifest: Manifest,
    pub findings: Findings,
}

/// The checks that need no compositor and no scaena: the manifest, the
/// kind's rules, what it asks, the shaders.
pub fn check_folder(dir: &Path) -> Result<Checked, String> {
    let text = fs::read_to_string(dir.join("look.toml"))
        .map_err(|_| format!("{}: no look.toml", dir.display()))?;
    let manifest = Manifest::parse(&text)?;
    let findings = scan::check_dir(dir, &manifest)?;
    for (kind, p) in manifest.style.motion.shaders() {
        let src = fs::read_to_string(dir.join(p)).map_err(|e| format!("{p}: {e}"))?;
        shader::check_animation(kind, &src)
            .map_err(|e| format!("style.motion.{kind} ({p}): {e}"))?;
    }
    for p in &manifest.style.material_files {
        let src = fs::read_to_string(dir.join(p)).map_err(|e| format!("{p}: {e}"))?;
        shader::check_material(&src).map_err(|e| format!("{p}: {e}"))?;
    }
    check_effects(dir, &manifest.effects)?;
    Ok(Checked { manifest, findings })
}

/// The effect shaders of `[effects]` (a look's or a plugin's), checked as
/// limen checks them when it loads them (limen-protocols' `check`): the
/// interface, the limits, and for a deforming hook its deformation.
/// Built-in effects are limen's.
pub fn check_effects(
    dir: &Path,
    effects: &std::collections::BTreeMap<String, victi_config::fx::Declared>,
) -> Result<(), String> {
    use limen_protocols::{check, effects::Hook};
    for (hook, d) in effects {
        if d.shader.starts_with(victi_config::fx::BUILTIN_PREFIX) {
            continue;
        }
        let at = format!("effects.{hook} ({})", d.shader);
        let h = Hook::from_name(hook).ok_or_else(|| format!("{at}: no such hook"))?;
        let src = fs::read_to_string(dir.join(&d.shader)).map_err(|e| format!("{at}: {e}"))?;
        let cost = check::check_effect(h, &src).map_err(|e| format!("{at}: {e}"))?;
        if d.grid.is_some() && !cost.deform {
            return Err(format!(
                "{at}: a grid is given but there is no `fn {hook}_deform(`"
            ));
        }
    }
    Ok(())
}

/// A derived look against its installed base (docs/looks.md, §11): the
/// chain found and in range, its values over its base's accepted, each
/// component for one of the base's extension points at the version the base
/// has (`scenes`, VictiDE's own scenes, for the points of the parts the base
/// keeps). Its components' scenes are checked by scaena in the look's tree
/// when it is applied.
pub fn check_derived(dir: &Path, m: &Manifest, scenes: Option<&Path>) -> Result<(), String> {
    use victi_config::arrange::{Owner, Table};
    let own = Look {
        manifest: m.clone(),
        dir: Some(dir.to_owned()),
        origin: Origin::User,
        derived: None,
    };
    let (merged, d) = look::derived::resolve(&own, &look::find).map_err(|r| r.why)?;
    if d.components.is_empty() {
        return Ok(());
    }
    let eff = Manifest::parse(&merged)?;
    let replaced: Vec<String> = eff.parts.keys().cloned().collect();
    let shell = scenes
        .map(|s| Table::load(&s.join("lib"), &Owner::Shell))
        .transpose()?
        .unwrap_or_default();
    let root = d.chain.last().and_then(|c| c.2.clone());
    let own_table = match (root, eff.look.kind) {
        (Some(r), Kind::Parts) => Some(Table::load(&r, &Owner::Look { parts: &replaced })?),
        _ => None,
    };
    let table = Table::effective(&shell, own_table.as_ref(), &replaced);
    look::derived::check_components(&m.look.name, &d, &table)
}

/// The scenes of a look `scaena --check` must accept: (file, compat).
pub fn scenes_of(m: &Manifest) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = m.parts.values().map(|p| (p.scene.clone(), false)).collect();
    if let Some(sh) = &m.shell {
        out.push((sh.entry.clone(), true));
        out.extend(sh.satellites.iter().map(|s| (s.clone(), true)));
    }
    out
}

/// Where VictiDE's own scenes are installed, beside this program
/// (`PREFIX/bin/victi-look` → `PREFIX/share/victi/scenes`), if they are.
pub fn installed_scenes() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let d = exe.parent()?.parent()?.join("share/victi/scenes");
    d.join("lib").is_dir().then_some(d)
}

/// `scaena --check` of each scene of the look (compatibility mode for a
/// shell's). A part's scene is checked where it runs, in the look's tree:
/// its folder beside the shell's `lib/` (from `scenes`, VictiDE's own
/// scenes), so that its `../lib/…` imports are found; without `scenes`, in
/// the look's folder as it is.
pub fn check_scenes(
    dir: &Path,
    m: &Manifest,
    scaena: &Path,
    scenes: Option<&Path>,
) -> Result<(), String> {
    let library = library_scenes(dir);
    let tree = match scenes {
        Some(s) if !m.parts.is_empty() || dir.join(look::LIBRARY).is_dir() => {
            Some(part_tree(dir, m, s)?)
        }
        _ => None,
    };
    let mut all = scenes_of(m);
    all.extend(library.into_iter().map(|s| (s, false)));
    for (scene, compat) in all {
        let mut cmd = std::process::Command::new(scaena);
        if compat {
            cmd.args(["--compat", "pleamar"]);
        }
        let root = match &tree {
            Some(t) if !compat => t.path(),
            _ => dir,
        };
        let out = cmd
            .arg("--check")
            .arg(root.join(&scene))
            .output()
            .map_err(|e| format!("cannot run {}: {e}", scaena.display()))?;
        if !out.status.success() {
            let why = String::from_utf8_lossy(&out.stderr);
            let why = why
                .lines()
                .chain(String::from_utf8_lossy(&out.stdout).lines())
                .next()
                .unwrap_or("")
                .to_owned();
            return Err(format!("{scene}: {why}"));
        }
    }
    Ok(())
}

/// The scenes of a parts look's own library (`look::LIBRARY`, a gallery
/// of its pieces): checked in the look's tree like its parts.
fn library_scenes(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![dir.join(look::LIBRARY)];
    while let Some(d) = stack.pop() {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "scn" || x == "plm")
                && fs::read_to_string(&p).is_ok_and(|t| t.lines().any(|l| l.starts_with("scene ")))
                && let Ok(rel) = p.strip_prefix(dir)
            {
                out.push(rel.to_string_lossy().into_owned());
            }
        }
    }
    out.sort();
    out
}

/// A temporary tree as the shell runs a parts look: each part's top folder
/// copied, and `lib` the shell's own (a link; a folder of links to its
/// files when the look keeps a library of its own, copied into it at
/// `look::LIBRARY`, as the shell puts it).
fn part_tree(dir: &Path, m: &Manifest, scenes: &Path) -> Result<tempfile::TempDir, String> {
    let t = tempfile::Builder::new()
        .prefix("victi-look-tree-")
        .tempdir()
        .map_err(|e| e.to_string())?;
    let lib = scenes
        .join("lib")
        .canonicalize()
        .map_err(|e| format!("{}/lib: {e}", scenes.display()))?;
    let library = dir.join(look::LIBRARY);
    if library.is_dir() {
        let to = t.path().join("lib");
        fs::create_dir(&to).map_err(|e| e.to_string())?;
        for e in fs::read_dir(&lib).map_err(|e| format!("{}: {e}", lib.display()))? {
            let e = e.map_err(|e| e.to_string())?;
            std::os::unix::fs::symlink(e.path(), to.join(e.file_name()))
                .map_err(|e| e.to_string())?;
        }
        copy_tree(&library, &t.path().join(look::LIBRARY))?;
    } else {
        std::os::unix::fs::symlink(lib, t.path().join("lib")).map_err(|e| e.to_string())?;
    }
    let mut tops = BTreeSet::new();
    for p in m.parts.values() {
        if let Some(top) = Path::new(&p.scene).components().next() {
            tops.insert(PathBuf::from(top.as_os_str()));
        }
    }
    for top in tops {
        copy_tree(&dir.join(&top), &t.path().join(&top))?;
    }
    Ok(t)
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(from).map_err(|e| format!("{}: {e}", from.display()))?;
    if meta.is_dir() {
        fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
        for e in fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))? {
            let e = e.map_err(|e| e.to_string())?;
            copy_tree(&e.path(), &to.join(e.file_name()))?;
        }
    } else if meta.is_file() {
        fs::copy(from, to).map_err(|e| format!("{}: {e}", from.display()))?;
    }
    Ok(())
}

/// A package unpacked into a temporary folder and every rule checked.
pub struct Verified {
    pub checked: Checked,
    pub signed: Signed,
    _tmp: Option<tempfile::TempDir>,
}

/// Verifies a package: unpacked into `into` (or a temporary folder).
pub fn verify(file: &Path, into: Option<&Path>) -> Result<Verified, String> {
    let (tmp, dest) = match into {
        Some(d) => (None, d.to_owned()),
        None => {
            let t = tempfile::Builder::new()
                .prefix("victi-look-")
                .tempdir()
                .map_err(|e| e.to_string())?;
            let p = t.path().join("look");
            (Some(t), p)
        }
    };
    fs::create_dir(&dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    let unpacked: Unpacked = archive::unpack(file, &dest)?;
    let checked = check_folder(&dest)?;
    if unpacked.manifest != checked.manifest {
        return Err("look.toml changed while it was read".into());
    }
    if !unpacked.executables.is_subset(&checked.findings.asks.bin) {
        return Err("an executable outside the look's bin/".into());
    }
    let signed = sign::verify(
        &unpacked.sums,
        unpacked.signature.as_deref(),
        &sign::key_dirs(),
    )?;
    Ok(Verified {
        checked,
        signed,
        _tmp: tmp,
    })
}

/// What `info` says of a look, also as JSON.
pub fn describe(
    m: &Manifest,
    f: Option<&Findings>,
    signed: Option<&Signed>,
    dir: Option<&Path>,
) -> serde_json::Value {
    let unmet = m.unmet(Version::victide(), scaena_level());
    let asks = f.map(|f| f.asks.describe()).unwrap_or_default();
    // Every text of the look's own is cleaned here, where it leaves for a
    // person (this tool's lines, Settings' dialogs): victi-config's
    // `shown`. The asks are cleaned where they are worded.
    use victi_config::shown;
    let clean_all = |list: Vec<String>| list.iter().map(|t| shown::clean(t)).collect::<Vec<_>>();
    serde_json::json!({
        "id": m.look.id,
        "name": shown::name(&m.look.name),
        "version": shown::name(&m.look.version),
        "author": shown::name(&m.look.author),
        "licence": shown::name(&m.look.licence),
        "description": shown::clean_to(&m.look.description, 1000),
        "kind": m.look.kind.name(),
        // A shell look is a program: Settings and this tool ask for it a
        // second time, naming its author.
        "program": m.look.kind == look::Kind::Shell,
        "previews": m.look.previews,
        "folder": dir.map(|d| d.display().to_string()),
        "changes": clean_all(changes(m)),
        "asks": asks,
        "bin": f.map(|f| f.asks.bin.iter().cloned().collect::<Vec<_>>()).unwrap_or_default(),
        "network": f.map(|f| f.asks.network()).unwrap_or(false),
        "notes": clean_all(f.map(|f| f.notes.clone()).unwrap_or_default()),
        "hash": f.map(|f| f.hash.clone()),
        "signature": signed.map(|s| shown::clean(&s.describe())),
        "suggest": m.suggest.iter().map(|s| serde_json::json!({
            "file": shown::name(&s.file),
            "key": shown::name(&s.key),
            "value": shown::clean_to(&s.value.to_string(), 300),
            "why": shown::clean_to(&s.why, 300),
        })).collect::<Vec<_>>(),
        "applicable": unmet.is_none(),
        "unmet": unmet.map(|u| shown::clean(&u)),
        "missing": victi_config::look::missing_programs(m, dir, victi_config::look::compat_bin().as_deref())
            .into_iter()
            .map(|(p, what)| shown::clean(&format!("{p}: {what}")))
            .collect::<Vec<_>>(),
    })
}

/// What a look changes, in words.
pub fn changes(m: &Manifest) -> Vec<String> {
    // Each with its verb (victi-config's `look::changes`), as the install
    // dialog says them; the suggestions too, here.
    let mut out = look::changes(m);
    if !m.suggest.is_empty() {
        out.push(format!(
            "suggests {} settings (each only if you say yes)",
            m.suggest.len()
        ));
    }
    if out.is_empty() {
        out.push("changes nothing: it is VictiDE's own look".into());
    }
    out
}

/// The running scaena's language level (`scaena --version`), if it answers.
pub fn scaena_level() -> Option<Level> {
    let prog = std::env::var_os("VICTI_SCAENA").unwrap_or_else(|| "scaena".into());
    let out = std::process::Command::new(prog)
        .arg("--version")
        .output()
        .ok()?;
    Level::from_version_line(&String::from_utf8_lossy(&out.stdout))
}

/// Where a look goes.
pub fn target_dir(system: bool, root: Option<&Path>) -> Result<PathBuf, String> {
    if system {
        let base = PathBuf::from("/usr/share/victi/looks");
        Ok(match root {
            Some(r) => r.join(base.strip_prefix("/").unwrap_or(&base)),
            None => base,
        })
    } else {
        look::user_dir().ok_or_else(|| "no home folder ($HOME) to install into".into())
    }
}

/// How an install went.
#[derive(Debug, PartialEq, Eq)]
pub enum Installed {
    New,
    Updated { from: String },
}

/// What asking the person returned.
pub enum Consent {
    Yes,
    No,
}

/// Installs a package. `ask` is called (with what the look asks, the new
/// asks marked) for a parts or shell look that is not approved already.
pub fn install(
    file: &Path,
    target: &Path,
    system: bool,
    approvals_path: Option<&Path>,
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
        let v = verify(file, Some(&staging.join("look")))?;
        let m = &v.checked.manifest;
        let id = m.look.id.clone();
        if reserved_id(&id) && !system {
            return Err(format!(
                "\"{id}\" is VictiDE's own id: only the system's looks may have it"
            ));
        }
        let lines = v.checked.findings.asks.lines();
        // An update signed by another key than the copy installed here (or
        // not signed, where that one was) may come from someone else: its
        // approval is not carried over, it is asked again.
        let signer = |dir: &Path| {
            fs::read_to_string(dir.join(archive::SIG))
                .ok()
                .and_then(|s| sign::key_id_of(&s))
        };
        let old_signer = signer(&target.join(&id));
        let signer_changed = old_signer.is_some() && old_signer != signer(&staging.join("look"));
        // (None: nothing to record; Some(None): approved now; Some(Some(from,
        // from_hash)): carried over, asking no more: crate docs/looks.md §4)
        let mut approve: Option<Option<(String, String)>> = None;
        if m.needs_approval()
            && let Some(ap) = approvals_path
        {
            let a = Approvals::load(ap);
            let standing = a.standing(&id, &m.look.version, &v.checked.findings.hash, &lines);
            match &standing {
                Standing::Approved => {}
                Standing::CarriedOver { from, from_hash } if !signer_changed => {
                    approve = Some(Some((from.clone(), from_hash.clone())))
                }
                Standing::CarriedOver { from, .. } => {
                    eprintln!(
                        "victi-look: {} {} is signed by another key than {from}, installed here: it is asked for again",
                        victi_config::shown::name(&m.look.name),
                        victi_config::shown::name(&m.look.version)
                    );
                    match ask(&v, &lines) {
                        Consent::Yes => approve = Some(None),
                        Consent::No => {
                            return Err("not installed: the permissions were not approved".into());
                        }
                    }
                }
                Standing::Ask { .. } | Standing::More { .. } | Standing::Unknown { .. } => {
                    if let Some(why) =
                        look::approvals::refusal(&m.look.name, &m.look.version, &standing)
                    {
                        eprintln!("victi-look: {why}");
                    }
                    match ask(&v, standing.to_ask(&lines)) {
                        Consent::Yes => approve = Some(None),
                        Consent::No => {
                            return Err("not installed: the permissions were not approved".into());
                        }
                    }
                }
            }
        }
        let final_dir = target.join(&id);
        let old_version = Look::load(&final_dir, Origin::System)
            .ok()
            .map(|l| l.manifest.look.version);
        // The staging folder becomes the look: unpacked into `staging/look`.
        let new_dir = staging.join("look");
        let renamed = staging.join(&id);
        fs::rename(&new_dir, &renamed).map_err(|e| e.to_string())?;
        swap_into(&renamed, &final_dir)?;
        if let (Some(carried), Some(ap)) = (approve, approvals_path) {
            let mut a = Approvals::load(ap);
            match carried {
                Some((from, from_hash)) => a.carry(
                    &id,
                    &m.look.version,
                    &v.checked.findings.hash,
                    lines,
                    &from,
                    &from_hash,
                ),
                None => a.record(&id, &m.look.version, &v.checked.findings.hash, lines, None),
            }
            a.save(ap)?;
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

/// Puts `new` where `dest` is, atomically when there is one already
/// (`renameat2` exchange), the old one removed after.
pub(crate) fn swap_into(new: &Path, dest: &Path) -> Result<(), String> {
    if !dest.exists() {
        return fs::rename(new, dest).map_err(|e| format!("{}: {e}", dest.display()));
    }
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let a = CString::new(new.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
    let b = CString::new(dest.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
    // SAFETY: two NUL-terminated paths that live through the call.
    let r = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            a.as_ptr(),
            libc::AT_FDCWD,
            b.as_ptr(),
            libc::RENAME_EXCHANGE,
        )
    };
    if r != 0 {
        // A file system without the exchange: two renames.
        let old = dest.with_file_name(format!(".old-{}", std::process::id()));
        fs::rename(dest, &old).map_err(|e| e.to_string())?;
        fs::rename(new, dest).map_err(|e| e.to_string())?;
        let _ = fs::remove_dir_all(&old);
        return Ok(());
    }
    // `new` now holds the old look.
    fs::remove_dir_all(new).map_err(|e| e.to_string())
}

/// Removes a look of the person's (never the system's, never the active one).
pub fn remove(id: &str, active: &str) -> Result<PathBuf, String> {
    if id == active {
        return Err(format!("\"{id}\" is the look in use: apply another first"));
    }
    let dir = look::user_dir().ok_or("no home folder")?.join(id);
    if !look::manifest::valid_id(id) || !dir.join("look.toml").is_file() {
        let system = look::system_dirs()
            .iter()
            .any(|d| d.join(id).join("look.toml").is_file());
        return Err(if system {
            format!("\"{id}\" is one of the system's looks: it is removed with its package")
        } else {
            format!("no look \"{id}\" of yours is installed")
        });
    }
    fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// Records the approval of an installed look as it is now.
pub fn approve(id: &str, approvals_path: &Path) -> Result<Vec<String>, String> {
    let l = look::find(id)?;
    let dir = l.dir.ok_or("VictiDE's own look needs no approval")?;
    let c = check_folder(&dir)?;
    let mut a = Approvals::load(approvals_path);
    a.record(
        id,
        &c.manifest.look.version,
        &c.findings.hash,
        c.findings.asks.lines(),
        None,
    );
    a.save(approvals_path)?;
    Ok(c.findings.asks.describe())
}

/// The system's copy of a look the person also has in their own folder,
/// when its version is another: its version and folder. The person's copy
/// is the one used (docs/looks.md, §2), so an update that came with a
/// package stays unseen until they remove theirs: `list` says so.
pub fn system_copy(l: &Look) -> Option<(String, PathBuf)> {
    look::system_copy(l)
}

/// How an installed look that runs logic stands with the person's
/// approvals, by the rule the supervisor and Settings apply
/// ([`Approvals::standing`]): a word (`approved`, `carried`, `asks-more`,
/// `not-approved`) and what it means. None for a style, or a look that
/// cannot be read.
pub fn approval_state(l: &Look, approvals: &Approvals) -> Option<(&'static str, String)> {
    if !l.manifest.needs_approval() {
        return None;
    }
    let dir = l.dir.as_ref()?;
    let f = look::scan::check_dir(dir, &l.manifest).ok()?;
    let m = &l.manifest.look;
    let s = approvals.standing(l.id(), &m.version, &f.hash, &f.asks.lines());
    Some(match &s {
        Standing::Approved => ("approved", "approved as it is".to_owned()),
        Standing::CarriedOver { from, .. } => (
            "carried",
            format!(
                "asks no more than {from}, which you allowed: carried over when it is next applied"
            ),
        ),
        Standing::Ask { .. } => (
            "not-approved",
            "runs logic and is not approved yet".to_owned(),
        ),
        Standing::More { .. } | Standing::Unknown { .. } => (
            "asks-more",
            look::approvals::refusal(&m.name, &m.version, &s).unwrap_or_default(),
        ),
    })
}

/// The active look's id, from victi.toml.
pub fn active_id(config_dir: Option<&Path>) -> String {
    config_dir
        .and_then(|d| victi_config::load_dir::<victi_config::SharedConfig>(d).ok())
        .map(|c| c.look.id)
        .unwrap_or_else(|| look::DEFAULT_ID.to_owned())
}

pub fn approvals_path() -> Option<PathBuf> {
    approvals::default_path()
}

#[cfg(test)]
pub(crate) mod tests;
