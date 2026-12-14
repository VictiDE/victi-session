//! A shell look is a program: `victi-look` installs and approves one only
//! when told so a second time, naming its author (`--program` where no one
//! can be asked); a parts look needs `--yes` alone.

use std::path::Path;
use std::process::{Command, Output};

fn look(home: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_victi-look"))
        .args(args)
        .env_clear()
        .env("HOME", home)
        .env("PATH", "/usr/bin:/bin")
        .env("VICTI_SCAENA", "/nonexistent")
        .output()
        .unwrap()
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

fn write(dir: &Path, rel: &str, bytes: &str) {
    let p = dir.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

#[test]
fn a_shell_look_is_installed_and_approved_only_as_a_program() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let dir = tmp.path().join("sample-shell");
    write(
        &dir,
        "look.toml",
        "[look]\nid = \"sample-shell\"\nname = \"Sample\"\nversion = \"1.0.0\"\nkind = \"shell\"\nauthor = \"Someone\"\n[shell]\nentry = \"sample.plm\"\n",
    );
    write(&dir, "sample.plm", "scene S { }\n");
    let file = tmp.path().join("sample-shell-1.0.0.victilook");
    let o = look(
        &home,
        &["pack", dir.to_str().unwrap(), "-o", file.to_str().unwrap()],
    );
    assert!(o.status.success(), "{}", text(&o));

    // `--yes` says yes to what it asks, not that it is a program.
    let o = look(&home, &["install", file.to_str().unwrap(), "--yes"]);
    assert!(!o.status.success(), "{}", text(&o));
    let said = text(&o);
    assert!(said.contains("THIS LOOK IS A PROGRAM"), "{said}");
    assert!(said.contains("Sample is a program by Someone"), "{said}");
    assert!(said.contains("--program"), "{said}");
    assert!(!home.join(".local/share/victi/looks/sample-shell").exists());

    let o = look(
        &home,
        &["install", file.to_str().unwrap(), "--yes", "--program"],
    );
    assert!(o.status.success(), "{}", text(&o));

    // Approving it again: the same second word.
    let o = look(&home, &["approve", "sample-shell"]);
    assert!(!o.status.success(), "{}", text(&o));
    assert!(text(&o).contains("is a program by Someone"), "{}", text(&o));
    let o = look(&home, &["approve", "sample-shell", "--program"]);
    assert!(o.status.success(), "{}", text(&o));
    assert!(text(&o).contains("THIS LOOK IS A PROGRAM"), "{}", text(&o));
}
