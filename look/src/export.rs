//! `victi-look export`: the current appearance as a new style look — the
//! active look's style, victi.toml's frame palette over it, and the
//! person's accent, scheme, font and size offered as suggestions.

use std::fs;
use std::path::Path;

use victi_config::look::{self, Look};
use victi_config::{Palette, SharedConfig, ShellConfig, WallpaperMode};

/// Writes the look into `dir` (a new folder named after `id`).
pub fn export_to(
    dir: &Path,
    id: &str,
    name: &str,
    config_dir: Option<&Path>,
) -> Result<(), String> {
    if !look::manifest::valid_id(id) || look::manifest::reserved_id(id) {
        return Err(format!("\"{id}\" cannot be a new look's id"));
    }
    let shared: SharedConfig = config_dir
        .map(|d| victi_config::load_dir::<SharedConfig>(d).map_err(|e| e.to_string()))
        .transpose()?
        .unwrap_or_default();
    let shell: ShellConfig = config_dir
        .and_then(|d| victi_config::load_dir::<ShellConfig>(d).ok())
        .unwrap_or_default();
    let active = look::find(&shared.look.id).unwrap_or_else(|_| Look::builtin_default());
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let src_text = active
        .dir
        .as_ref()
        .and_then(|d| fs::read_to_string(d.join("look.toml")).ok())
        .unwrap_or_default();
    let src: toml::Table = src_text.parse().unwrap_or_default();
    let mut style = src
        .get("style")
        .and_then(|s| s.as_table())
        .cloned()
        .unwrap_or_default();
    // Files the style names come along.
    let m = &active.manifest;
    let mut files: Vec<String> = m
        .style
        .motion
        .shaders()
        .into_iter()
        .map(|(_, p)| p.to_owned())
        .collect();
    files.extend(m.style.fonts.icons.iter().cloned());
    files.extend(m.style.material_files.iter().cloned());
    files.extend(m.style.wallpaper.iter().cloned());
    if let Some(from) = &active.dir {
        for f in &files {
            let to = dir.join(f);
            if let Some(p) = to.parent() {
                fs::create_dir_all(p).map_err(|e| e.to_string())?;
            }
            fs::copy(from.join(f), &to).map_err(|e| format!("{f}: {e}"))?;
        }
    }
    // The frame palette: the person's colours over the look's.
    let mut palette = style
        .get("palette")
        .and_then(|p| p.as_table())
        .cloned()
        .unwrap_or_default();
    for n in Palette::NAMES {
        if let Some(c) = shared.theme.palette.get(n) {
            palette.insert(n.to_owned(), toml::Value::String(c.to_string()));
        }
    }
    if palette.is_empty() {
        style.remove("palette");
    } else {
        style.insert("palette".into(), toml::Value::Table(palette));
    }
    // The person's wallpaper picture, when it is one, comes as the look's suggestion.
    let mut suggest: Vec<toml::Value> = Vec::new();
    if shell.wallpaper.mode == WallpaperMode::Picture && !shell.wallpaper.path.is_empty() {
        let path = shell.wallpaper.path.as_str();
        let path = expand(path);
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
    let a = &shared.appearance;
    let mut offer = |file: &str, key: &str, value: toml::Value, why: &str| {
        let mut t = toml::Table::new();
        t.insert("file".into(), file.into());
        t.insert("key".into(), key.into());
        t.insert("value".into(), value);
        t.insert("why".into(), why.into());
        suggest.push(toml::Value::Table(t));
    };
    offer(
        "victi.toml",
        "appearance.accent",
        a.accent.to_string().into(),
        "the accent colour it was exported with",
    );
    offer(
        "victi.toml",
        "appearance.scheme",
        if a.scheme == victi_config::Scheme::Light {
            "light"
        } else {
            "dark"
        }
        .into(),
        "the scheme it was exported with",
    );
    offer(
        "victi.toml",
        "appearance.font",
        a.font.clone().into(),
        "the font it was exported with",
    );
    offer(
        "victi.toml",
        "appearance.font_size",
        toml::Value::Float(a.font_size),
        "the text size it was exported with",
    );
    let mut meta = toml::Table::new();
    meta.insert("id".into(), id.into());
    meta.insert("name".into(), name.into());
    meta.insert("version".into(), "1.0.0".into());
    meta.insert(
        "author".into(),
        std::env::var("USER").unwrap_or_default().into(),
    );
    meta.insert(
        "description".into(),
        format!(
            "Exported from {} with its own settings.",
            active.manifest.look.name
        )
        .into(),
    );
    meta.insert("kind".into(), "style".into());
    let mut req = toml::Table::new();
    req.insert(
        "victide".into(),
        format!(">={}", look::Version::victide()).into(),
    );
    let mut top = toml::Table::new();
    top.insert("look".into(), toml::Value::Table(meta));
    top.insert("requires".into(), toml::Value::Table(req));
    if !style.is_empty() {
        top.insert("style".into(), toml::Value::Table(style));
    }
    if !suggest.is_empty() {
        top.insert("suggest".into(), toml::Value::Array(suggest));
    }
    let text = toml::to_string(&top).map_err(|e| e.to_string())?;
    let text = format!(
        "# Exported by victi-look from the look \"{}\" and its own settings.\n{text}",
        m.look.id
    );
    victi_config::look::Manifest::parse(&text)?;
    fs::write(dir.join("look.toml"), text).map_err(|e| e.to_string())?;
    Ok(())
}

fn expand(p: &str) -> String {
    match (p.strip_prefix("~/"), std::env::var("HOME")) {
        (Some(rest), Ok(home)) => format!("{home}/{rest}"),
        _ => p.to_owned(),
    }
}
