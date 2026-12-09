//! Plugins' packages: the format's rules for a plugin, install with
//! consent, updates carried over or asked again, remove, fetching.

use std::fs;
use std::path::Path;

use super::*;
use crate::ops::tests::with_env;

const MANIFEST: &str = r#"[plugin]
id = "tea"
name = "Tea"
version = "VERSION"
kind = "shell"
icon = "coffee"
[requires]
api = 1
[shell]
main = "main.luau"
provides = ["indicator"]
[permissions]
NOTIFY
"#;

fn plugin_dir(root: &Path, version: &str, notify: bool, main: &str) -> std::path::PathBuf {
    let d = root.join("tea");
    fs::create_dir_all(&d).unwrap();
    let m = MANIFEST
        .replace("VERSION", version)
        .replace("NOTIFY", if notify { "notify = true" } else { "" });
    fs::write(d.join("plugin.toml"), m).unwrap();
    fs::write(d.join("main.luau"), main).unwrap();
    d
}

fn packed(dir: &Path, out: &Path) {
    crate::archive::pack_with(dir, out, &crate::archive::PLUGIN).unwrap();
}

#[test]
fn a_packed_plugin_verifies_and_one_with_a_program_or_a_scene_does_not() {
    let t = tempfile::tempdir().unwrap();
    let d = plugin_dir(&t.path().join("src"), "1.0.0", false, "victi.log('hi')");
    let file = t.path().join("tea.victiplugin");
    packed(&d, &file);
    let v = verify(&file, None).unwrap();
    assert_eq!(v.checked.manifest.plugin.id, "tea");
    assert_eq!(v.signed, crate::sign::Signed::None);
    // A scene packed in: refused at verify.
    fs::write(d.join("bar.scn"), "scene X {}").unwrap();
    packed(&d, &file);
    assert!(verify(&file, None).err().unwrap().contains("a scene"));
    fs::remove_file(d.join("bar.scn")).unwrap();
    // A colour in its Luau: refused.
    fs::write(
        d.join("main.luau"),
        "victi.indicator({ text = 'x', tone = '#ff0000' })",
    )
    .unwrap();
    packed(&d, &file);
    assert!(
        verify(&file, None)
            .err()
            .unwrap()
            .contains("writes the colour")
    );
    // An executable: refused (packed by hand, as pack refuses it).
    fs::write(d.join("main.luau"), "victi.log('hi')").unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::write(d.join("run.sh"), "#!/bin/sh\n").unwrap();
    fs::set_permissions(d.join("run.sh"), fs::Permissions::from_mode(0o755)).unwrap();
    packed(&d, &file);
    assert!(verify(&file, None).err().unwrap().contains("executable"));
}

#[test]
fn install_asks_and_records_and_an_update_asking_more_asks_again() {
    let t = tempfile::tempdir().unwrap();
    let target = t.path().join("plugins");
    let approvals = t.path().join("state/plugin-approvals.toml");
    let file = t.path().join("tea.victiplugin");
    packed(
        &plugin_dir(&t.path().join("a"), "1.0.0", false, "victi.log(1)"),
        &file,
    );
    // Refused: nothing installed.
    let r = install(&file, &target, &approvals, &mut |_, _| Consent::No);
    assert!(r.unwrap_err().contains("not approved"));
    assert!(!target.join("tea").exists());
    let mut asked = 0;
    let (id, how) = install(&file, &target, &approvals, &mut |_, _| {
        asked += 1;
        Consent::Yes
    })
    .unwrap();
    assert_eq!((id.as_str(), how, asked), ("tea", Installed::New, 1));
    let p =
        victi_config::plugin::Plugin::load(&target.join("tea"), victi_config::look::Origin::User)
            .unwrap();
    let a = victi_config::approvals::Approvals::load(&approvals);
    assert!(matches!(
        victi_config::plugin::readiness(&p, &a),
        Readiness::Runs { .. }
    ));
    // 1.1.0 asks no more: carried over without a question, and recorded.
    packed(
        &plugin_dir(&t.path().join("b"), "1.1.0", false, "victi.log(2)"),
        &file,
    );
    let (_, how) = install(&file, &target, &approvals, &mut |_, _| panic!("asked")).unwrap();
    assert_eq!(
        how,
        Installed::Updated {
            from: "1.0.0".into()
        }
    );
    let a = victi_config::approvals::Approvals::load(&approvals);
    assert_eq!(a.approval[0].carried_from.as_deref(), Some("1.0.0"));
    // 1.2.0 asks for notifications: asked, with what is new.
    packed(
        &plugin_dir(&t.path().join("c"), "1.2.0", true, "victi.log(3)"),
        &file,
    );
    let mut new_seen = BTreeSet::new();
    install(&file, &target, &approvals, &mut |_, new| {
        new_seen = new.clone();
        Consent::Yes
    })
    .unwrap();
    assert_eq!(new_seen, ["notify".to_owned()].into());
}

#[test]
fn a_reserved_id_is_not_installed_for_a_person() {
    let t = tempfile::tempdir().unwrap();
    let d = plugin_dir(&t.path().join("src"), "1.0.0", false, "");
    let m = fs::read_to_string(d.join("plugin.toml"))
        .unwrap()
        .replace("id = \"tea\"", "id = \"victi-tea\"");
    let d2 = t.path().join("src2/victi-tea");
    fs::create_dir_all(&d2).unwrap();
    fs::write(d2.join("plugin.toml"), m).unwrap();
    fs::write(d2.join("main.luau"), "").unwrap();
    let file = t.path().join("x.victiplugin");
    packed(&d2, &file);
    let e = install(
        &file,
        &t.path().join("p"),
        &t.path().join("a.toml"),
        &mut |_, _| Consent::Yes,
    )
    .unwrap_err();
    assert!(e.contains("VictiDE's own id"), "{e}");
}

#[test]
fn only_https_addresses_are_fetched() {
    let t = tempfile::tempdir().unwrap();
    for url in [
        "http://example.org/x.victiplugin",
        "file:///etc/passwd",
        "ftp://x/y",
        "https://a b",
    ] {
        assert!(fetch(url, t.path()).is_err(), "{url}");
    }
}

#[test]
fn remove_takes_the_persons_plugin_and_turns_it_off() {
    let t = tempfile::tempdir().unwrap();
    let data = t.path().join("data");
    let conf = t.path().join("conf");
    fs::create_dir_all(&conf).unwrap();
    fs::write(
        conf.join("victi.toml"),
        "version = 1\n[plugins]\nenabled = [\"tea\"]\n",
    )
    .unwrap();
    plugin_dir(&data.join("victi/plugins"), "1.0.0", false, "");
    fs::create_dir_all(data.join("victi/plugin-data/tea")).unwrap();
    let nothing = t.path().join("none");
    with_env(
        &[("XDG_DATA_HOME", &data), ("VICTI_PLUGINS_SYSTEM", &nothing)],
        || {
            remove("tea", Some(&conf), true).unwrap();
            assert!(!data.join("victi/plugins/tea").exists());
            assert!(!data.join("victi/plugin-data/tea").exists());
            assert!(
                remove("tea", Some(&conf), false)
                    .unwrap_err()
                    .contains("no plugin")
            );
        },
    );
    let text = fs::read_to_string(conf.join("victi.toml")).unwrap();
    let c: victi_config::SharedConfig =
        victi_config::load_str(Path::new("victi.toml"), &text).unwrap();
    assert!(c.plugins.enabled.is_empty(), "{text}");
}
