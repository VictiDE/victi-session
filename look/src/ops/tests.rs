//! Install, update, approvals, remove and export, end to end on folders.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::Mutex;

use super::*;

static ENV: Mutex<()> = Mutex::new(());

fn with_env<T>(vars: &[(&str, &Path)], f: impl FnOnce() -> T) -> T {
    let _g = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let old: Vec<_> = vars
        .iter()
        .map(|(k, _)| (*k, std::env::var_os(k)))
        .collect();
    for (k, v) in vars {
        // SAFETY: tests that touch the environment hold ENV.
        unsafe { std::env::set_var(k, v) };
    }
    let r = f();
    for (k, v) in old {
        // SAFETY: as above.
        unsafe {
            match v {
                Some(v) => std::env::set_var(k, v),
                None => std::env::remove_var(k),
            }
        }
    }
    r
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

fn write(dir: &Path, rel: &str, bytes: &[u8]) {
    let p = dir.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, bytes).unwrap();
}

fn style_look(root: &Path, id: &str, version: &str) -> std::path::PathBuf {
    let d = root.join(id);
    let text = format!(
        "[look]\nid = \"{id}\"\nname = \"Aurora\"\nversion = \"{version}\"\nkind = \"style\"\npreviews = [\"previews/dark.png\"]\n[style.tokens]\nradius_island = 4\n[style.palette]\nborder_active = \"#7aa2f7\"\n[style.motion]\nopen = \"shaders/open.wgsl\"\n"
    );
    write(&d, "look.toml", text.as_bytes());
    write(&d, "previews/dark.png", PNG);
    write(
        &d,
        "shaders/open.wgsl",
        b"fn open_color(c: vec2<f32>, a: WindowAnim) -> vec4<f32> { return window_picture(c) * a.progress; }\n",
    );
    d
}

fn parts_look(root: &Path, version: &str, extra_service: &str) -> std::path::PathBuf {
    let d = root.join("aurora-bar");
    let services = if extra_service.is_empty() {
        "\"clock\"".to_owned()
    } else {
        format!("\"clock\", \"{extra_service}\"")
    };
    let text = format!(
        "[look]\nid = \"aurora-bar\"\nname = \"Aurora bar\"\nversion = \"{version}\"\nkind = \"parts\"\n[parts.bar]\nscene = \"bar/bar.scn\"\nservices = [{services}]\n"
    );
    write(&d, "look.toml", text.as_bytes());
    write(
        &d,
        "bar/bar.scn",
        format!("scene Bar {{ permissions {{ services: {services} }} }}\n").as_bytes(),
    );
    d
}

fn packed(dir: &Path, out: &Path) {
    crate::archive::pack(dir, out).unwrap();
}

#[test]
fn a_style_installs_without_a_question_and_updates_in_place() {
    let t = tempfile::tempdir().unwrap();
    let src = t.path().join("src");
    let target = t.path().join("looks");
    packed(
        &style_look(&src, "aurora", "1.0.0"),
        &t.path().join("a1.victilook"),
    );
    let asked = std::cell::Cell::new(false);
    let mut ask = |_: &Verified, _: &BTreeSet<String>| {
        asked.set(true);
        Consent::No
    };
    let approvals = t.path().join("approvals.toml");
    let r = install(
        &t.path().join("a1.victilook"),
        &target,
        false,
        Some(&approvals),
        &mut ask,
    )
    .unwrap();
    assert_eq!(r, ("aurora".to_owned(), Installed::New));
    assert!(!asked.get());
    assert!(target.join("aurora/shaders/open.wgsl").is_file());
    assert_eq!(
        fs::metadata(target.join("aurora/look.toml"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o644
    );
    // An update replaces the folder whole: a file the old one had is gone.
    write(&target.join("aurora"), "stale.txt", b"x");
    packed(
        &style_look(&src, "aurora", "1.1.0"),
        &t.path().join("a2.victilook"),
    );
    let r = install(
        &t.path().join("a2.victilook"),
        &target,
        false,
        Some(&approvals),
        &mut ask,
    )
    .unwrap();
    assert_eq!(
        r.1,
        Installed::Updated {
            from: "1.0.0".into()
        }
    );
    assert!(!target.join("aurora/stale.txt").exists());
    assert!(
        fs::read_dir(&target).unwrap().all(|e| !e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with('.'))
    );
}

#[test]
fn a_parts_look_asks_and_an_update_asking_more_asks_again() {
    let t = tempfile::tempdir().unwrap();
    let src = t.path().join("src");
    let target = t.path().join("looks");
    let approvals = t.path().join("approvals.toml");
    packed(
        &parts_look(&src, "1.0.0", ""),
        &t.path().join("p1.victilook"),
    );
    // Refused: nothing installed.
    let mut no = |_: &Verified, _: &BTreeSet<String>| Consent::No;
    assert!(
        install(
            &t.path().join("p1.victilook"),
            &target,
            false,
            Some(&approvals),
            &mut no
        )
        .is_err()
    );
    assert!(!target.join("aurora-bar").exists());
    // Approved.
    let seen: std::cell::RefCell<Vec<BTreeSet<String>>> = Default::default();
    let mut yes = |_: &Verified, new: &BTreeSet<String>| {
        seen.borrow_mut().push(new.clone());
        Consent::Yes
    };
    install(
        &t.path().join("p1.victilook"),
        &target,
        false,
        Some(&approvals),
        &mut yes,
    )
    .unwrap();
    assert_eq!(seen.borrow().len(), 1);
    assert!(seen.borrow()[0].contains("service bar clock"));
    // An update asking no more: carried over, not asked.
    fs::remove_dir_all(&src).unwrap();
    packed(
        &parts_look(&src, "1.1.0", ""),
        &t.path().join("p2.victilook"),
    );
    install(
        &t.path().join("p2.victilook"),
        &target,
        false,
        Some(&approvals),
        &mut yes,
    )
    .unwrap();
    assert_eq!(seen.borrow().len(), 1);
    let a = victi_config::look::approvals::Approvals::load(&approvals);
    assert_eq!(a.approval[0].carried_from.as_deref(), Some("1.0.0"));
    // One asking more: asked, with only the new ask.
    fs::remove_dir_all(&src).unwrap();
    packed(
        &parts_look(&src, "1.2.0", "audio"),
        &t.path().join("p3.victilook"),
    );
    install(
        &t.path().join("p3.victilook"),
        &target,
        false,
        Some(&approvals),
        &mut yes,
    )
    .unwrap();
    assert_eq!(seen.borrow().len(), 2);
    assert_eq!(
        seen.borrow()[1].iter().cloned().collect::<Vec<_>>(),
        vec!["service bar audio".to_owned()]
    );
}

#[test]
fn victis_own_ids_go_only_to_the_system() {
    let t = tempfile::tempdir().unwrap();
    let src = t.path().join("src");
    packed(
        &style_look(&src, "victi-fake", "1.0.0"),
        &t.path().join("f.victilook"),
    );
    let mut no = |_: &Verified, _: &BTreeSet<String>| Consent::No;
    let e = install(
        &t.path().join("f.victilook"),
        &t.path().join("looks"),
        false,
        None,
        &mut no,
    )
    .unwrap_err();
    assert!(e.contains("VictiDE's own id"), "{e}");
    install(
        &t.path().join("f.victilook"),
        &t.path().join("sys"),
        true,
        None,
        &mut no,
    )
    .unwrap();
}

#[test]
fn a_bad_shader_is_refused_before_anything_is_written() {
    let t = tempfile::tempdir().unwrap();
    let src = t.path().join("src");
    let d = style_look(&src, "aurora", "1.0.0");
    write(
        &d,
        "shaders/open.wgsl",
        b"fn open_color(c: vec2<f32>, a: WindowAnim) -> vec4<f32> { return oops; }\n",
    );
    assert!(check_folder(&d).unwrap_err().contains("style.motion.open"));
}

#[test]
fn remove_takes_only_the_persons_looks_and_never_the_active_one() {
    let t = tempfile::tempdir().unwrap();
    let data = t.path().join("data");
    let sys = t.path().join("sys");
    style_look(&data.join("victi/looks"), "aurora", "1.0.0");
    style_look(&sys, "victi-classic", "1.0.0");
    with_env(
        &[("XDG_DATA_HOME", &data), ("VICTI_LOOKS_SYSTEM", &sys)],
        || {
            assert!(remove("aurora", "aurora").unwrap_err().contains("in use"));
            assert!(
                remove("victi-classic", "victi")
                    .unwrap_err()
                    .contains("system's looks")
            );
            assert!(remove("nope", "victi").is_err());
            remove("aurora", "victi").unwrap();
            assert!(!data.join("victi/looks/aurora").exists());
        },
    );
}

#[test]
fn an_export_round_trips() {
    let t = tempfile::tempdir().unwrap();
    let data = t.path().join("data");
    let sys = t.path().join("sys");
    let conf = t.path().join("conf");
    style_look(&sys, "victi-classic", "1.0.0");
    fs::create_dir_all(&conf).unwrap();
    fs::write(
        conf.join("victi.toml"),
        "[appearance]\naccent = \"#ff8800\"\nscheme = \"light\"\n[theme.palette]\nurgent = \"#ff0000\"\n[look]\nid = \"victi-classic\"\n",
    )
    .unwrap();
    with_env(
        &[("XDG_DATA_HOME", &data), ("VICTI_LOOKS_SYSTEM", &sys)],
        || {
            let dir = t.path().join("out/mine");
            crate::export::export_to(&dir, "mine", "Mine", Some(&conf)).unwrap();
            let c = check_folder(&dir).unwrap();
            let m = &c.manifest;
            assert_eq!(m.look.kind, victi_config::look::Kind::Style);
            assert_eq!(
                m.style.tokens["radius_island"],
                toml::Value::Integer(4),
                "the active look's style"
            );
            assert_eq!(
                m.style.palette["urgent"].dark(),
                "#ff0000",
                "the person's frame colours"
            );
            assert_eq!(
                m.style.palette["border_active"].dark(),
                "#7aa2f7",
                "the look's own"
            );
            assert!(
                dir.join("shaders/open.wgsl").is_file(),
                "its files come along"
            );
            assert!(
                m.suggest
                    .iter()
                    .any(|s| s.key == "appearance.accent" && s.value.as_str() == Some("#ff8800"))
            );
            assert!(
                m.suggest
                    .iter()
                    .any(|s| s.key == "appearance.scheme" && s.value.as_str() == Some("light"))
            );
            // Packed, verified and installed elsewhere, it is the same look.
            let file = t.path().join("mine.victilook");
            crate::archive::pack(&dir, &file).unwrap();
            let mut no = |_: &Verified, _: &BTreeSet<String>| Consent::No;
            install(&file, &data.join("victi/looks"), false, None, &mut no).unwrap();
            let back = victi_config::look::find("mine").unwrap();
            assert_eq!(back.manifest.style, m.style);
            assert_eq!(back.manifest.suggest, m.suggest);
        },
    );
}
