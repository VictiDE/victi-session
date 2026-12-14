//! Install, update, approvals, remove and export, end to end on folders.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::Mutex;

use super::*;

static ENV: Mutex<()> = Mutex::new(());

pub(crate) fn with_env<T>(vars: &[(&str, &Path)], f: impl FnOnce() -> T) -> T {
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

/// `dir` packed, its `files.sha256` signed by `kit` (none: not signed).
fn signed(dir: &Path, out: &Path, kit: Option<&crate::sign::tests::Kit>) {
    let _ = fs::remove_file(dir.join(crate::archive::SIG));
    let entries = victi_config::look::scan::walk(dir).unwrap();
    let sums = crate::archive::sums_of(dir, &entries).unwrap();
    if let Some(k) = kit {
        fs::write(dir.join(crate::archive::SIG), k.sign(sums.as_bytes())).unwrap();
    }
    packed(dir, out);
}

/// An update asking no more, signed by another key than the copy
/// installed (or not signed where it was), is asked for again: it may come
/// from someone else. The same key carries over as before.
#[test]
fn an_update_by_another_signer_is_asked_again() {
    use crate::sign::tests::Kit;
    let t = tempfile::tempdir().unwrap();
    let src = t.path().join("src");
    let target = t.path().join("looks");
    let approvals = t.path().join("approvals.toml");
    let asked = std::cell::Cell::new(0);
    let mut yes = |_: &Verified, _: &BTreeSet<String>| {
        asked.set(asked.get() + 1);
        Consent::Yes
    };
    let mut no = |_: &Verified, _: &BTreeSet<String>| Consent::No;
    let (mine, theirs) = (Kit::new(7), Kit::new(9));
    let mut n = 0;
    let mut package = |version: &str, kit: Option<&Kit>| {
        n += 1;
        let _ = fs::remove_dir_all(&src);
        let out = t.path().join(format!("p{n}.victilook"));
        signed(&parts_look(&src, version, ""), &out, kit);
        out
    };
    let p1 = package("1.0.0", Some(&mine));
    install(&p1, &target, false, Some(&approvals), &mut yes).unwrap();
    assert_eq!(asked.get(), 1);
    // The same key: carried over.
    let p2 = package("1.1.0", Some(&mine));
    install(&p2, &target, false, Some(&approvals), &mut yes).unwrap();
    assert_eq!(asked.get(), 1);
    // Another key, and none: asked; a no installs nothing.
    let p3 = package("1.2.0", Some(&theirs));
    assert!(install(&p3, &target, false, Some(&approvals), &mut no).is_err());
    let installed =
        victi_config::look::Look::load(&target.join("aurora-bar"), Origin::User).unwrap();
    assert_eq!(installed.manifest.look.version, "1.1.0");
    let p4 = package("1.2.0", None);
    install(&p4, &target, false, Some(&approvals), &mut yes).unwrap();
    assert_eq!(asked.get(), 2);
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
fn effect_shaders_are_checked_as_limen_checks_them() {
    let t = tempfile::tempdir().unwrap();
    let d = style_look(t.path(), "aurora", "1.0.0");
    let look = fs::read_to_string(d.join("look.toml")).unwrap();
    let with = format!(
        "{look}[effects.close]\nshader = \"fx/close.wgsl\"\n[effects.workspace]\nshader = \"builtin:glide\"\n"
    );
    write(&d, "look.toml", with.as_bytes());
    write(
        &d,
        "fx/close.wgsl",
        b"fn close_color(coords: vec2<f32>, anim: WindowAnim) -> vec4<f32> {\n    return window_picture(coords) * (1.0 - anim.progress) * anim.palette.accent.a;\n}\n",
    );
    check_folder(&d).unwrap();
    for (bad, why) in [
        (
            "fn close_color(coords: vec2<f32>, anim: WindowAnim) -> vec4<f32> { return oops; }\n",
            "effects.close",
        ),
        (
            "fn open_color(coords: vec2<f32>, anim: WindowAnim) -> vec4<f32> { return vec4<f32>(0.0); }\n",
            "close_color",
        ),
        (
            "fn close_color(coords: vec2<f32>, anim: WindowAnim) -> vec4<f32> { loop { } }\n",
            "effects.close",
        ),
    ] {
        write(&d, "fx/close.wgsl", bad.as_bytes());
        let e = check_folder(&d).unwrap_err();
        assert!(e.contains(why), "{bad}: {e}");
    }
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
fn an_export_is_a_look_made_on_the_one_in_use() {
    let t = tempfile::tempdir().unwrap();
    let data = t.path().join("data");
    let sys = t.path().join("sys");
    let conf = t.path().join("conf");
    let run = t.path().join("run");
    let d = parts_look(&sys, "1.2.0", "");
    let mut text = fs::read_to_string(d.join("look.toml")).unwrap();
    text.push_str("[options.big]\nkind = \"toggle\"\nlabel = \"Big\"\ndefault = false\n");
    write(&d, "look.toml", text.as_bytes());
    write(
        &d,
        "places.toml",
        b"format = 1\n[[place]]\nid = \"bar_end\"\npart = \"bar\"\nlabel = \"End\"\ntakes = [\"block\"]\ndefault = [\"clock\", \"peek\"]\n[[item]]\nid = \"clock\"\npart = \"bar\"\nlabel = \"Clock\"\nkind = \"block\"\n[[item]]\nid = \"peek\"\npart = \"bar\"\nlabel = \"Peek\"\nkind = \"block\"\n[[extension]]\nid = \"clock\"\npart = \"bar\"\nlabel = \"Clock\"\nfile = \"bar/clock.scn\"\ncomponent = \"Clock\"\ninputs = [\"w: number\"]\nversion = 2\nwidth = 100\nheight = 40\n",
    );
    write(&d, "bar/clock.scn", b"library C { }\n");
    fs::create_dir_all(&conf).unwrap();
    fs::write(
        conf.join("victi.toml"),
        "[appearance]\naccent = \"#ff8800\"\n[theme.palette]\nurgent = \"#ff0000\"\n[look]\nid = \"aurora-bar\"\n[look.options.aurora-bar]\nbig = true\nnothing = 3\n[look.arrangement.aurora-bar]\nhidden = [\"peek\"]\n",
    )
    .unwrap();
    with_env(
        &[
            ("XDG_DATA_HOME", &data),
            ("VICTI_LOOKS_SYSTEM", &sys),
            ("VICTI_DERIVED_DIR", &run),
        ],
        || {
            let dir = t.path().join("out/mine");
            crate::export::export_to(&dir, "mine", "Mine", Some(&conf)).unwrap();
            let c = check_folder(&dir).unwrap();
            let m = &c.manifest;
            assert_eq!(m.look.kind, victi_config::look::Kind::Derived);
            let b = m.base.as_ref().unwrap();
            assert_eq!(
                (b.id.as_str(), b.version.as_str()),
                ("aurora-bar", ">=1.2.0, <2.0.0")
            );
            assert_eq!(
                b.options.get("big"),
                Some(&toml::Value::Boolean(true)),
                "the options the person set"
            );
            assert!(
                !b.options.contains_key("nothing"),
                "an option the look has not is left out"
            );
            assert_eq!(
                m.style.palette["urgent"].dark(),
                "#ff0000",
                "the person's frame colours"
            );
            assert!(m.arrangement.contains_key("hidden"), "their arrangement");
            assert!(m.suggest.is_empty(), "a derived look offers no settings");
            assert!(c.findings.asks.lines().is_empty(), "nothing to approve");
            // Its base's in effect, with its values over them.
            let own = victi_config::look::Look {
                manifest: m.clone(),
                dir: Some(dir.clone()),
                origin: victi_config::look::Origin::User,
                derived: None,
            };
            let (merged, _) =
                victi_config::look::derived::resolve(&own, &victi_config::look::find).unwrap();
            let eff = victi_config::look::Manifest::parse(&merged).unwrap();
            assert_eq!(eff.options["big"].default, toml::Value::Boolean(true));
            assert!(eff.parts.contains_key("bar"));
            check_derived(&dir, m, None).unwrap();
            // Packed, verified and installed elsewhere, it is the same look.
            let file = t.path().join("mine.victilook");
            crate::archive::pack(&dir, &file).unwrap();
            let mut no = |_: &Verified, _: &BTreeSet<String>| Consent::No;
            install(&file, &data.join("victi/looks"), false, None, &mut no).unwrap();
            let back = victi_config::look::find("mine").unwrap();
            assert_eq!(back.manifest.base, m.base);

            // `new --from`: an empty one, with what it may set said.
            let fresh = t.path().join("out/fresh");
            crate::export::new_from(&fresh, "aurora-bar", "fresh", "Fresh", None).unwrap();
            let text = fs::read_to_string(fresh.join("look.toml")).unwrap();
            assert!(
                text.contains("kind = \"derived\"") && text.contains("#   big = false"),
                "{text}"
            );
            assert!(
                text.contains("clock (version 2): Clock(w: number)"),
                "{text}"
            );
            check_folder(&fresh).unwrap();
            assert!(
                crate::export::new_from(&fresh, "aurora-bar", "fresh", "Fresh", None).is_err(),
                "not over a look"
            );
            // A component for another version of its point: said.
            let mut text = fs::read_to_string(fresh.join("look.toml")).unwrap();
            text.push_str("[components.clock]\nversion = 1\nfile = \"c/clock.scn\"\n");
            write(&fresh, "look.toml", text.as_bytes());
            write(&fresh, "c/clock.scn", b"library Mine { }\n");
            let c = check_folder(&fresh).unwrap();
            assert!(
                c.findings.asks.lines().contains("component clock"),
                "a component is approved"
            );
            let e = check_derived(&fresh, &c.manifest, None).unwrap_err();
            assert!(e.contains("version 1") && e.contains("version 2"), "{e}");
        },
    );
}

/// A look with a face for the lock: `face/lock.scn` is `scene`.
fn face_look(root: &Path, scene: &str) -> std::path::PathBuf {
    let d = root.join("night");
    let _ = fs::remove_dir_all(&d);
    write(
        &d,
        "look.toml",
        b"[look]\nid = \"night\"\nname = \"Night\"\nversion = \"1.0.0\"\nkind = \"style\"\n[lock]\nface = \"face/lock.scn\"\nanchor = \"left-third\"\n[greeter]\nface = \"face/greeter.scn\"\n",
    );
    write(&d, "face/lock.scn", scene.as_bytes());
    write(
        &d,
        "face/greeter.scn",
        b"language 0.9\nscene G {\n    fact ow = 0\n}\n",
    );
    d
}

/// `victi-look verify` refuses a face for each thing a face may not do
/// (victi-config's `look::face` holds the rules; the lock and the login
/// screen check them again when they load the face).
#[test]
fn verify_refuses_every_forbidden_construct_in_a_face() {
    let t = tempfile::tempdir().unwrap();
    let src = t.path().join("src");
    let pkg = t.path().join("night.victi-look");
    let good = "language 0.9\nimport \"../lib/tokens.scn\"\nscene F {\n    fact ow = 0\n    text clock_text = \"\"\n    image me = from user_face, 0, 0\n    text clock_text { at: 10, 10 }\n}\n";
    let d = face_look(&src, good);
    let _ = fs::remove_file(&pkg);
    packed(&d, &pkg);
    verify(&pkg, None).unwrap();
    let cases: &[(&str, &str)] = &[
        (
            "scene F { permissions { services: \"clock\" } }",
            "permissions",
        ),
        ("scene F { service clock as c { time: text } }", "service"),
        (
            "scene F { on change x { launch \"foot\" } }",
            "launching a program",
        ),
        ("scene F { let x = run }", "a program"),
        ("scene F { let x = spawn }", "a program"),
        ("scene F { let a = sys.ask }", "system's services"),
        ("scene F { let f = files.read }", "files"),
        ("scene F { let s = stream }", "stream"),
        ("scene F { let n = network.up }", "network"),
        ("scene F { input pw { at: 0, 0 } }", "text field"),
        ("scene F { surface { keyboard: exclusive } }", "keyboard"),
        (
            "scene F { on key Escape { x: 1 } }",
            "keys go to the program",
        ),
        ("scene F { let gx = cursor.x }", "pointer"),
        ("scene F { popup p { } }", "popup"),
        ("scene F { terminal t { } }", "terminal"),
        ("scene F { surface second { size: 1, 1 } }", "named surface"),
        (
            "scene F { on change x { emit unlock } }",
            "telling the program",
        ),
        ("import \"lib:tide/tokens\"\nscene F { }", "library by name"),
        (
            "import \"/usr/share/victi/scenes/lib/tokens.scn\"\nscene F { }",
            "absolute",
        ),
        ("import \"../../x.scn\"\nscene F { }", "outside"),
        (
            "scene F { image a = icon \"firefox\", 1, 1 }",
            "own folder only",
        ),
        (
            "scene F { image a = file \"/etc/x.png\", 1, 1 }",
            "absolute",
        ),
        ("scene F { figure f = file \"f.svg\" }", "figure"),
        ("scene F { material m = file \"m.wgsl\" { } }", "material"),
        ("scene F { repeat i in 0..50000 { box { } } }", "turns"),
        // Nothing that takes input or can be focused, nothing that
        // pretends to be the lock's field.
        (
            "scene F { zone box z { from: 0, 0; size: 9, 9 } }",
            "a zone",
        ),
        ("scene F { on press z { x: 1 } }", "no pointer"),
        (
            "scene F { box { from: 0, 0; size: 9, 9; active: true } }",
            "active:",
        ),
        (
            "scene F { text \"\u{2022}\u{2022}\u{2022}\u{2022}\" { at: 0, 0 } }",
            "password field",
        ),
        ("scene F { text \"Password\" { at: 0, 0 } }", "password"),
        ("scene F { text \"Unlocked\" { at: 0, 0 } }", "unlock"),
        // Moving without saying so.
        (
            "scene F { box { from: sin(time) * 9, 0; size: 9, 9 } }",
            "continuous",
        ),
    ];
    for (scene, why) in cases {
        let d = face_look(&src, scene);
        let _ = fs::remove_file(&pkg);
        packed(&d, &pkg);
        let e = verify(&pkg, None)
            .err()
            .unwrap_or_else(|| panic!("verified: {scene}"));
        assert!(e.contains(why), "{scene}: {e:?} does not say {why:?}");
    }
    // Logic beside a face, a program, and a shader outside the subset.
    let d = face_look(&src, good);
    write(&d, "face/lock.luau", b"print(1)\n");
    let _ = fs::remove_file(&pkg);
    packed(&d, &pkg);
    assert!(verify(&pkg, None).err().unwrap().contains("logic"));
    let d = face_look(
        &src,
        &good.replace(
            "    fact ow = 0\n",
            "    fact ow = 0\n    shader s = file \"s.wgsl\"\n",
        ),
    );
    write(
        &d,
        "face/s.wgsl",
        b"fn shade(s: Shader) -> vec4<f32> { loop { } }\n",
    );
    let _ = fs::remove_file(&pkg);
    packed(&d, &pkg);
    assert!(verify(&pkg, None).err().unwrap().contains("loop"));
    // More than a face may carry.
    let d = face_look(&src, good);
    let mut big = PNG.to_vec();
    big.resize(17 * 1024 * 1024, 0);
    write(&d, "face/big.png", &big);
    assert!(check_folder(&d).is_err());
}

/// A look with a face says so in `info` and in the install dialog, and
/// says that it never sees what is typed.
#[test]
fn a_look_with_a_face_says_so() {
    let base = "[look]\nid = \"v\"\nname = \"V\"\nversion = \"1.0.0\"\nkind = \"style\"\n";
    let plain = Manifest::parse(base).unwrap();
    assert!(!changes(&plain).iter().any(|l| l.contains("a face")));
    let lock = Manifest::parse(&format!("{base}[lock]\nface = \"face/lock.scn\"\n")).unwrap();
    let said: Vec<String> = changes(&lock)
        .into_iter()
        .filter(|l| l.contains("a face"))
        .collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("gives the lock screen a face"),
        "{}",
        said[0]
    );
    assert!(said[0].contains("never sees what you type"), "{}", said[0]);
}

/// A shell look that shows VictiDE's settings says so in `info` and in the
/// install dialog: one line, only when its manifest says it.
#[test]
fn a_look_that_changes_victide_s_settings_says_so() {
    let base = "[look]\nid = \"v\"\nname = \"V\"\nversion = \"1.0.0\"\nkind = \"shell\"\n[shell]\nentry = \"v.plm\"\n";
    let line = "shows VictiDE's settings in its own settings and can change every one of them";
    let quiet = Manifest::parse(base).unwrap();
    assert!(!changes(&quiet).iter().any(|l| l == line));
    let says = Manifest::parse(&base.replace(
        "entry = \"v.plm\"\n",
        "entry = \"v.plm\"\nsettings = true\n",
    ))
    .unwrap();
    assert_eq!(changes(&says).iter().filter(|l| *l == line).count(), 1);
}

#[test]
fn a_persons_copy_says_when_the_system_has_another_version() {
    let t = tempfile::tempdir().unwrap();
    let data = t.path().join("data");
    let user = data.join("victi/looks");
    let system = t.path().join("system");
    style_look(&user, "aurora", "1.0.0");
    style_look(&system, "aurora", "1.1.0");
    style_look(&user, "dawn", "1.0.0");
    style_look(&system, "dawn", "1.0.0");
    style_look(&system, "dusk", "1.0.0");
    with_env(
        &[("XDG_DATA_HOME", &data), ("VICTI_LOOKS_SYSTEM", &system)],
        || {
            // The person's copy is the one found; the system's newer one is named.
            let mine = look::find("aurora").unwrap();
            assert_eq!(mine.origin, Origin::User);
            assert_eq!(
                system_copy(&mine),
                Some(("1.1.0".to_owned(), system.join("aurora")))
            );
            // The same version in both, or only the system's: nothing to say.
            assert_eq!(system_copy(&look::find("dawn").unwrap()), None);
            assert_eq!(system_copy(&look::find("dusk").unwrap()), None);
        },
    );
}

/// A part's scenes are checked where they run: beside the shell's `lib/`,
/// so that `../lib/…` is found; without the shell's scenes, as they are.
#[test]
fn a_part_is_checked_beside_the_shell_s_lib() {
    let root = tempfile::tempdir().unwrap();
    let dir = parts_look(root.path(), "1.0.0", "");
    let m = check_folder(&dir).unwrap().manifest;
    let scenes = root.path().join("scenes");
    write(&scenes, "lib/tokens.scn", b"library T { }\n");
    // A scaena that accepts a scene only where its ../lib/tokens.scn is.
    let fake = root.path().join("scaena");
    fs::write(&fake, "#!/bin/sh\n[ -f \"$(dirname \"$2\")/../lib/tokens.scn\" ] || { echo \"no lib for $2\" >&2; exit 1; }\n").unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    check_scenes(&dir, &m, &fake, Some(&scenes)).unwrap();
    // Named from elsewhere (a relative path): the same lib.
    let here = std::env::current_dir().unwrap();
    let rel = std::iter::repeat_n("..", here.components().count())
        .collect::<std::path::PathBuf>()
        .join(scenes.strip_prefix("/").unwrap());
    check_scenes(&dir, &m, &fake, Some(&rel)).unwrap();
    let e = check_scenes(&dir, &m, &fake, None).unwrap_err();
    assert!(e.contains("no lib for"), "{e}");
    assert!(
        !dir.join("lib").exists(),
        "the look's folder is left as it was"
    );
}

/// A parts look's own library goes inside the shell's `lib/` where its
/// scenes are checked, and its gallery is checked there too, also while
/// the look has no part yet.
#[test]
fn a_looks_library_is_checked_inside_the_shell_s_lib() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("aurora");
    write(
        &dir,
        "look.toml",
        b"[look]\nid = \"aurora\"\nname = \"Aurora\"\nversion = \"1.0.0\"\nkind = \"parts\"\n",
    );
    write(&dir, "lib/look/tokens.scn", b"library AuroraTokens { }\n");
    write(&dir, "lib/look/gallery.scn", b"scene AuroraGallery { }\n");
    let m = check_folder(&dir).unwrap().manifest;
    let scenes = root.path().join("scenes");
    write(&scenes, "lib/tokens.scn", b"library T { }\n");
    // A scaena that accepts a scene only beside the shell's tokens and the
    // look's, and says which it checked.
    let seen = root.path().join("seen");
    let fake = root.path().join("scaena");
    fs::write(
        &fake,
        format!(
            "#!/bin/sh\nd=$(dirname \"$2\")\n[ -f \"$d/../tokens.scn\" ] && [ -f \"$d/tokens.scn\" ] || {{ echo \"no lib for $2\" >&2; exit 1; }}\necho \"$2\" >> {}\n",
            seen.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    check_scenes(&dir, &m, &fake, Some(&scenes)).unwrap();
    let checked = fs::read_to_string(&seen).unwrap();
    assert!(
        checked.trim_end().ends_with("lib/look/gallery.scn"),
        "{checked}"
    );
    assert!(
        !dir.join("lib/tokens.scn").exists(),
        "the look's folder is left as it was"
    );
}

#[test]
fn a_looks_places_are_checked_and_may_not_weaken_what_victide_protects() {
    let t = tempfile::tempdir().unwrap();
    let src = t.path().join("src");
    let d = parts_look(&src, "1.0.0", "");
    let table = "format = 1\n\
        [[place]]\nid = \"panel_end\"\npart = \"bar\"\nlabel = \"End\"\ntakes = [\"indicator\"]\ndefault = [\"capture\", \"clock\"]\n\
        [[item]]\nid = \"capture\"\npart = \"bar\"\nlabel = \"Screen sharing\"\nkind = \"indicator\"\n\
        [[item]]\nid = \"clock\"\npart = \"bar\"\nlabel = \"Clock\"\nkind = \"indicator\"\n";
    write(&d, "places.toml", table.as_bytes());
    check_folder(&d).expect("a parts look's places");
    let pkg = t.path().join("bar.victilook");
    packed(&d, &pkg);
    verify(&pkg, None).expect("its package verifies");
    // The recording indicator made hideable: refused.
    write(
        &d,
        "places.toml",
        table
            .replace(
                "kind = \"indicator\"\n[[item]]\nid = \"clock\"",
                "kind = \"indicator\"\nhideable = true\n[[item]]\nid = \"clock\"",
            )
            .as_bytes(),
    );
    let e = check_folder(&d).unwrap_err();
    assert!(e.contains("capture"), "{e}");
    // A place of a part the look does not replace: refused.
    write(
        &d,
        "places.toml",
        table
            .replace(
                "part = \"bar\"\nlabel = \"End\"",
                "part = \"dock\"\nlabel = \"End\"",
            )
            .as_bytes(),
    );
    assert!(check_folder(&d).is_err());
    // A style look carries none.
    let s = style_look(&src, "aurora", "1.0.0");
    write(&s, "places.toml", table.as_bytes());
    assert!(check_folder(&s).unwrap_err().contains("places.toml"));
}
