//! `victi-look export`: the person's own changes to the look in use, as a
//! derived look of it (victi-session's docs/looks.md, §11) — the options
//! they set, their arrangement of its places, victi.toml's frame palette and
//! the wallpaper they chose. `victi-look new --from ID`: an empty derived
//! look of an installed one, to start from.

use std::fs;
use std::path::Path;

use victi_config::look::{self, Kind, Look};
use victi_config::{Palette, SharedConfig, ShellConfig, WallpaperMode};

/// The versions of `base` a derived look made on it now is for: its own
/// and the later ones of the same major version.
pub fn range_for(base: &Look) -> String {
    let v = base.manifest.version();
    format!(">={}.{}.0, <{}.0.0", v.0, v.1, v.0 + 1)
}

/// The look a new derived look of `id` stands on: installed, not a chain
/// already at its end.
fn base_for(id: &str) -> Result<Look, String> {
    let base = look::find(id)?;
    if let Some(b) = &base.manifest.base
        && look::find(&b.id).is_ok_and(|bb| bb.manifest.base.is_some())
    {
        return Err(format!(
            "{} is made on a look made on another: a look made on it would stand on {} looks (at most {})",
            base.manifest.look.name,
            look::derived::MAX_DEPTH + 1,
            look::derived::MAX_DEPTH
        ));
    }
    Ok(base)
}

fn meta(id: &str, name: &str, description: String) -> Result<toml::Table, String> {
    if !look::manifest::valid_id(id) || look::manifest::reserved_id(id) {
        return Err(format!("\"{id}\" cannot be a new look's id"));
    }
    let mut m = toml::Table::new();
    m.insert("id".into(), id.into());
    m.insert("name".into(), name.into());
    m.insert("version".into(), "1.0.0".into());
    m.insert(
        "author".into(),
        std::env::var("USER").unwrap_or_default().into(),
    );
    m.insert("description".into(), description.into());
    m.insert("kind".into(), "derived".into());
    Ok(m)
}

fn write_checked(dir: &Path, head: &str, top: &toml::Table) -> Result<(), String> {
    let text = toml::to_string(top).map_err(|e| e.to_string())?;
    let text = format!("{head}{text}");
    look::Manifest::parse(&text)?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    fs::write(dir.join("look.toml"), text).map_err(|e| e.to_string())?;
    Ok(())
}

/// Writes the person's changes to the look in use into `dir` (a new folder
/// named after `id`), a derived look of it.
pub fn export_to(
    dir: &Path,
    id: &str,
    name: &str,
    config_dir: Option<&Path>,
) -> Result<(), String> {
    let shared: SharedConfig = config_dir
        .map(|d| victi_config::load_dir::<SharedConfig>(d).map_err(|e| e.to_string()))
        .transpose()?
        .unwrap_or_default();
    let shell: ShellConfig = config_dir
        .and_then(|d| victi_config::load_dir::<ShellConfig>(d).ok())
        .unwrap_or_default();
    let active_id = shared.look.id.clone();
    let active = base_for(&active_id)?;
    let shell_base = active.manifest.look.kind == Kind::Shell;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;

    let mut top = toml::Table::new();
    top.insert(
        "look".into(),
        toml::Value::Table(meta(
            id,
            name,
            format!(
                "{} as it was set up: its options, its arrangement and its colours.",
                active.manifest.look.name
            ),
        )?),
    );
    let mut base = toml::Table::new();
    base.insert("id".into(), active_id.clone().into());
    base.insert("version".into(), range_for(&active).into());
    // The options the person set, those the look in use has.
    let schema = look::derived::find_effective(&active_id)
        .map(|l| l.manifest.options)
        .unwrap_or_default();
    if let Some(given) = shared.look.options.get(&active_id) {
        let mut opts = toml::Table::new();
        for (k, v) in given {
            if schema.get(k).is_some_and(|s| s.check(v).is_ok()) {
                opts.insert(k.clone(), v.clone());
            }
        }
        if !opts.is_empty() {
            base.insert("options".into(), toml::Value::Table(opts));
        }
    }
    top.insert("base".into(), toml::Value::Table(base));

    let mut style = toml::Table::new();
    // The frame palette: the person's colours (a shell look's frames are
    // its own business: left out).
    if !shell_base {
        let mut palette = toml::Table::new();
        for n in Palette::NAMES {
            if let Some(c) = shared.theme.palette.get(n) {
                palette.insert(n.to_owned(), toml::Value::String(c.to_string()));
            }
        }
        if !palette.is_empty() {
            style.insert("palette".into(), toml::Value::Table(palette));
        }
    }
    // The person's wallpaper picture, when it is one.
    if shell.wallpaper.mode == WallpaperMode::Picture && !shell.wallpaper.path.is_empty() {
        let path = expand(shell.wallpaper.path.as_str());
        let ok = look::manifest::is_picture_name(&path)
            && fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= look::scan::MAX_FILE);
        if ok {
            let file = Path::new(&path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("wallpaper.png");
            let rel = format!("wallpapers/{file}");
            fs::create_dir_all(dir.join("wallpapers")).map_err(|e| e.to_string())?;
            fs::copy(&path, dir.join(&rel)).map_err(|e| e.to_string())?;
            style.insert("wallpaper".into(), toml::Value::String(rel));
        }
    }
    if !style.is_empty() {
        top.insert("style".into(), toml::Value::Table(style));
    }
    // Their arrangement of its places (none for a shell look's own shell).
    if !shell_base
        && let Some(a) = shared.look.arrangement.get(&active_id)
        && !a.is_empty()
    {
        let (arr, _) = victi_config::arrange::Arrangement::from_table(a);
        let t = arr.to_table();
        if !t.is_empty() {
            top.insert("arrangement".into(), toml::Value::Table(t));
        }
    }
    write_checked(
        dir,
        &format!(
            "# Exported by victi-look: the look \"{active_id}\" as it was set up, made on it\n# (docs/looks.md, §11). The accent, the scheme and the font are each person's own.\n"
        ),
        &top,
    )
}

/// Writes an empty derived look of the installed look `from` into `dir`:
/// its base and range, and as comments what it may set (the base's options
/// and extension points).
pub fn new_from(
    dir: &Path,
    from: &str,
    id: &str,
    name: &str,
    shell_scenes: Option<&Path>,
) -> Result<(), String> {
    let base = base_for(from)?;
    if dir.join("look.toml").exists() {
        return Err(format!("{} holds a look already", dir.display()));
    }
    let mut top = toml::Table::new();
    top.insert(
        "look".into(),
        toml::Value::Table(meta(
            id,
            name,
            format!("Made on {}.", base.manifest.look.name),
        )?),
    );
    let mut b = toml::Table::new();
    b.insert("id".into(), from.into());
    b.insert("version".into(), range_for(&base).into());
    top.insert("base".into(), toml::Value::Table(b));
    let mut notes = String::new();
    let effective = look::derived::find_effective(from).unwrap_or(base.clone());
    if base.manifest.look.kind == Kind::Shell {
        notes.push_str(&format!(
            "\n# {} runs a shell of its own: a look made on it sets only its options\n# ([base.options]), its wallpaper ([style] wallpaper) and its faces ([lock], [greeter]).\n",
            base.manifest.look.name
        ));
    } else {
        notes.push_str("\n# [style.tokens], [style.colors], [style.palette]…: values over the base's (docs/looks.md, §1).\n");
    }
    if !effective.manifest.options.is_empty() {
        notes.push_str("\n# [base.options]: defaults for the base's options:\n");
        for (k, o) in &effective.manifest.options {
            notes.push_str(&format!(
                "#   {k} = {}   # {} ({})\n",
                o.default,
                o.label,
                o.kind.row_kind()
            ));
        }
    }
    // The extension points: the base's own table, and VictiDE's for the
    // parts it keeps.
    let mut points: Vec<victi_config::arrange::Extension> = Vec::new();
    if base.manifest.look.kind != Kind::Shell {
        let replaced: Vec<String> = effective.manifest.parts.keys().cloned().collect();
        let shell = shell_scenes
            .and_then(|s| {
                victi_config::arrange::Table::load(
                    &s.join("lib"),
                    &victi_config::arrange::Owner::Shell,
                )
                .ok()
            })
            .unwrap_or_default();
        let own = effective.dir.as_ref().and_then(|d| {
            victi_config::arrange::Table::load(
                d,
                &victi_config::arrange::Owner::Look { parts: &replaced },
            )
            .ok()
        });
        points =
            victi_config::arrange::Table::effective(&shell, own.as_ref(), &replaced).extensions;
    }
    if !points.is_empty() {
        notes.push_str("\n# [components.NAME] version = V, file = \"components/NAME.scn\": your drawing of\n# one of the base's extension points, a library with its component:\n");
        for x in &points {
            notes.push_str(&format!(
                "#   {} (version {}): {}({}), at most {} × {}\n",
                x.id,
                x.version,
                x.component,
                x.inputs.join(", "),
                x.width,
                x.height
            ));
        }
    }
    write_checked(
        dir,
        "# A look made on another (docs/looks.md, §11).\n",
        &top,
    )?;
    let mut text = fs::read_to_string(dir.join("look.toml")).map_err(|e| e.to_string())?;
    text.push_str(&notes);
    fs::write(dir.join("look.toml"), text).map_err(|e| e.to_string())
}

fn expand(p: &str) -> String {
    match (p.strip_prefix("~/"), std::env::var("HOME")) {
        (Some(rest), Ok(home)) => format!("{home}/{rest}"),
        _ => p.to_owned(),
    }
}
