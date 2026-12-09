//! `.victilook` and `.victiplugin`: a tar archive compressed with zstd
//! (docs/looks.md, §5; docs/plugins.md, §9). One format, two manifests.
//!
//! Reading never trusts the archive: entries are regular files and
//! folders only, names are plain relative paths, sizes are capped while the
//! stream is read, every file is in `files.sha256` with its hash and
//! nothing else is, and modes are ours (0644, 0755 for a shell's `bin/`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::Path;

use sha2::{Digest, Sha256};
use victi_config::look::manifest::{Kind, Manifest, valid_inner_path};
use victi_config::look::scan::{self, hex};
use victi_config::package::Caps;

/// What kind of package: its manifest's name and its caps.
#[derive(Debug, Clone, Copy)]
pub struct Format {
    pub manifest: &'static str,
    pub caps: Caps,
    pub extension: &'static str,
}

/// `.victilook`.
pub const LOOK: Format = Format {
    manifest: "look.toml",
    caps: scan::CAPS,
    extension: "victilook",
};

/// `.victiplugin`.
pub const PLUGIN: Format = Format {
    manifest: "plugin.toml",
    caps: victi_config::plugin::scan::CAPS,
    extension: "victiplugin",
};

/// The file of hashes, and its signature, at the root.
pub const SUMS: &str = "files.sha256";
pub const SIG: &str = "files.sha256.minisig";

/// A reader that stops past `left` bytes (a zstd bomb ends here).
struct Capped<R> {
    inner: R,
    left: u64,
}

impl<R: Read> Read for Capped<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.left == 0 {
            return Err(io::Error::other("the package unpacks to more than 64 MiB"));
        }
        let want = buf.len().min(self.left.min(usize::MAX as u64) as usize);
        let n = self.inner.read(&mut buf[..want])?;
        self.left -= n as u64;
        Ok(n)
    }
}

/// Whether a name of an archive entry is one a look may have.
pub fn plain_name(name: &str) -> bool {
    valid_inner_path(name) && name.split('/').count() <= 17 && !name.chars().any(char::is_control)
}

/// What unpacking found, before its manifest is read.
#[derive(Debug)]
pub struct Raw {
    /// The files with the executable bit.
    pub executables: BTreeSet<String>,
    /// `files.sha256` as it was (for the signature).
    pub sums: Vec<u8>,
    pub signature: Option<String>,
}

/// What unpacking a look found.
#[derive(Debug)]
pub struct Unpacked {
    pub manifest: Manifest,
    /// The files with the executable bit (only a shell's `bin/`).
    pub executables: BTreeSet<String>,
    /// `files.sha256` as it was (for the signature).
    pub sums: Vec<u8>,
    pub signature: Option<String>,
}

/// Unpacks a look's `file` into `dest` (a new, empty folder of the
/// caller's), with every rule of the format checked as it goes and after.
pub fn unpack(file: &Path, dest: &Path) -> Result<Unpacked, String> {
    let raw = unpack_with(file, dest, &LOOK)?;
    let manifest_text = fs::read_to_string(dest.join("look.toml"))
        .map_err(|_| "no look.toml at the archive's root".to_owned())?;
    let manifest = Manifest::parse(&manifest_text)?;
    for x in &raw.executables {
        if !(manifest.look.kind == Kind::Shell && x.starts_with("bin/")) {
            return Err(format!(
                "\"{x}\": an executable file (only a shell look may carry programs, in its bin/)"
            ));
        }
    }
    Ok(Unpacked {
        manifest,
        executables: raw.executables,
        sums: raw.sums,
        signature: raw.signature,
    })
}

/// Unpacks a package of `fmt` into `dest`: the archive's rules, its caps,
/// `files.sha256`; its manifest is the caller's to read.
pub fn unpack_with(file: &Path, dest: &Path, fmt: &Format) -> Result<Raw, String> {
    let (max_file, max_total, max_entries) = (fmt.caps.file, fmt.caps.total, fmt.caps.entries);
    let f = fs::File::open(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let z = zstd::stream::read::Decoder::new(f)
        .map_err(|e| format!("{}: not a zstd stream: {e}", file.display()))?;
    // The tar framing adds 512 bytes a header and pads each file to 512.
    let cap = max_total + (max_entries as u64 + 2) * 1024 + 1024 * 1024;
    let mut ar = tar::Archive::new(Capped {
        inner: z,
        left: cap,
    });
    ar.set_ignore_zeros(false);
    let mut hashes = BTreeMap::new();
    let mut executables = BTreeSet::new();
    let mut seen_fold: BTreeSet<String> = BTreeSet::new();
    let mut total = 0u64;
    let mut count = 0usize;
    let entries = ar
        .entries()
        .map_err(|e| format!("not a tar archive: {e}"))?;
    for entry in entries {
        let mut entry = entry.map_err(|e| format!("a broken archive: {e}"))?;
        count += 1;
        if count > max_entries {
            return Err(format!("more than {max_entries} entries"));
        }
        let raw = entry.path_bytes().into_owned();
        let name = String::from_utf8(raw).map_err(|_| "a name that is not UTF-8".to_owned())?;
        let name = name
            .trim_end_matches('/')
            .strip_prefix("./")
            .unwrap_or(name.trim_end_matches('/'))
            .to_owned();
        if !plain_name(&name) {
            return Err(format!(
                "\"{name}\": not a plain relative name (no '/', '..', '.', '\\' or control characters)"
            ));
        }
        if !seen_fold.insert(name.to_lowercase()) {
            return Err(format!(
                "\"{name}\": twice in the archive (or twice but for case)"
            ));
        }
        let kind = entry.header().entry_type();
        let mode = entry.header().mode().unwrap_or(0o644);
        let target = dest.join(&name);
        match kind {
            tar::EntryType::Directory => {
                fs::DirBuilder::new()
                    .recursive(true)
                    .mode(0o755)
                    .create(&target)
                    .map_err(|e| e.to_string())?;
            }
            tar::EntryType::Regular | tar::EntryType::Continuous => {
                let size = entry.header().size().map_err(|e| e.to_string())?;
                if size > max_file {
                    return Err(format!("\"{name}\": larger than {} MiB", max_file >> 20));
                }
                total += size;
                if total > max_total {
                    return Err(format!(
                        "the {} is larger than {} MiB",
                        fmt.caps.what,
                        max_total >> 20
                    ));
                }
                let exec = mode & 0o111 != 0;
                if let Some(parent) = target.parent() {
                    fs::DirBuilder::new()
                        .recursive(true)
                        .mode(0o755)
                        .create(parent)
                        .map_err(|e| e.to_string())?;
                }
                let mut out = fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(if exec { 0o755 } else { 0o644 })
                    .custom_flags(libc::O_NOFOLLOW)
                    .open(&target)
                    .map_err(|e| format!("\"{name}\": {e}"))?;
                let mut h = Sha256::new();
                let mut buf = [0u8; 65536];
                let mut got = 0u64;
                loop {
                    let n = entry
                        .read(&mut buf)
                        .map_err(|e| format!("\"{name}\": {e}"))?;
                    if n == 0 {
                        break;
                    }
                    got += n as u64;
                    if got > size {
                        return Err(format!("\"{name}\": longer than its header says"));
                    }
                    h.update(&buf[..n]);
                    out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
                }
                hashes.insert(name.clone(), hex(&h.finalize()));
                if exec {
                    executables.insert(name);
                }
            }
            other => {
                let what = match other {
                    tar::EntryType::Symlink => "a symbolic link",
                    tar::EntryType::Link => "a hard link",
                    tar::EntryType::Char | tar::EntryType::Block => "a device",
                    tar::EntryType::Fifo => "a FIFO",
                    tar::EntryType::GNUSparse => "a sparse file",
                    _ => "an entry of another kind",
                };
                return Err(format!(
                    "\"{name}\": {what} (a {} holds only files and folders)",
                    fmt.caps.what
                ));
            }
        }
    }
    if !dest.join(fmt.manifest).is_file() {
        return Err(format!("no {} at the archive's root", fmt.manifest));
    }
    let sums = fs::read(dest.join(SUMS)).map_err(|_| format!("no {SUMS} at the archive's root"))?;
    check_sums(&sums, &hashes)?;
    let signature = fs::read_to_string(dest.join(SIG)).ok();
    Ok(Raw {
        executables,
        sums,
        signature,
    })
}

/// `files.sha256` must list every file but itself and its signature, each
/// with its hash, and nothing else, sorted.
pub fn check_sums(sums: &[u8], hashes: &BTreeMap<String, String>) -> Result<(), String> {
    let text = std::str::from_utf8(sums).map_err(|_| format!("{SUMS} is not UTF-8"))?;
    let mut listed: BTreeMap<String, String> = BTreeMap::new();
    let mut last: Option<String> = None;
    for (i, line) in text.lines().enumerate() {
        let (h, p) = line
            .split_once("  ")
            .ok_or_else(|| format!("{SUMS}:{}: not \"HASH  PATH\"", i + 1))?;
        if h.len() != 64
            || !h
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        {
            return Err(format!("{SUMS}:{}: not a SHA-256", i + 1));
        }
        if last.as_deref().is_some_and(|l| l >= p) {
            return Err(format!("{SUMS}:{}: not sorted, or a path twice", i + 1));
        }
        last = Some(p.to_owned());
        listed.insert(p.to_owned(), h.to_owned());
    }
    for (p, h) in hashes {
        if scan::is_package_file(p) {
            continue;
        }
        match listed.remove(p) {
            None => return Err(format!("\"{p}\" is not in {SUMS}")),
            Some(want) if want != *h => {
                return Err(format!("\"{p}\" does not match its hash in {SUMS}"));
            }
            Some(_) => {}
        }
    }
    if let Some(p) = listed.keys().next() {
        return Err(format!(
            "{SUMS} lists \"{p}\", which the archive does not have"
        ));
    }
    Ok(())
}

/// The text of `files.sha256` for a folder's files.
pub fn sums_of(dir: &Path, entries: &[scan::Entry]) -> Result<String, String> {
    let mut out = String::new();
    for e in entries.iter().filter(|e| !scan::is_package_file(&e.path)) {
        out.push_str(&scan::sha256_file(&dir.join(&e.path))?);
        out.push_str("  ");
        out.push_str(&e.path);
        out.push('\n');
    }
    Ok(out)
}

/// Packs a checked folder into `out`: `files.sha256` written first, then
/// every file in path order, owner and times left out, modes 0644 (0755
/// for an executable: only a shell's `bin/` gets here).
pub fn pack(dir: &Path, out: &Path) -> Result<(), String> {
    pack_with(dir, out, &LOOK)
}

/// Packs a checked folder of a package of `fmt`.
pub fn pack_with(dir: &Path, out: &Path, fmt: &Format) -> Result<(), String> {
    let entries = victi_config::package::walk(dir, &fmt.caps)?;
    let sums = sums_of(dir, &entries)?;
    fs::write(dir.join(SUMS), &sums).map_err(|e| e.to_string())?;
    let entries = victi_config::package::walk(dir, &fmt.caps)?;
    let tmp = out.with_extension(format!("{}.part", fmt.extension));
    let f = fs::File::create(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
    let z = zstd::stream::write::Encoder::new(f, 19).map_err(|e| e.to_string())?;
    let mut b = tar::Builder::new(z);
    b.mode(tar::HeaderMode::Deterministic);
    let mut dirs = BTreeSet::new();
    for e in &entries {
        let mut prefix = String::new();
        for comp in e
            .path
            .split('/')
            .collect::<Vec<_>>()
            .split_last()
            .map(|(_, h)| h.to_vec())
            .unwrap_or_default()
        {
            prefix.push_str(comp);
            prefix.push('/');
            if dirs.insert(prefix.clone()) {
                let mut h = tar::Header::new_ustar();
                h.set_entry_type(tar::EntryType::Directory);
                h.set_mode(0o755);
                h.set_size(0);
                h.set_mtime(0);
                b.append_data(&mut h, &prefix, io::empty())
                    .map_err(|e| e.to_string())?;
            }
        }
        let mut h = tar::Header::new_ustar();
        h.set_entry_type(tar::EntryType::Regular);
        h.set_mode(if e.executable { 0o755 } else { 0o644 });
        h.set_size(e.size);
        h.set_mtime(0);
        let file = fs::File::open(dir.join(&e.path)).map_err(|err| err.to_string())?;
        b.append_data(&mut h, &e.path, file)
            .map_err(|err| format!("{}: {err}", e.path))?;
    }
    let z = b.into_inner().map_err(|e| e.to_string())?;
    let f = z.finish().map_err(|e| e.to_string())?;
    f.sync_all().map_err(|e| e.to_string())?;
    fs::rename(&tmp, out).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A raw archive of entries (name, type, mode, data), as a hostile
    /// packer could write it.
    pub(crate) fn raw(
        entries: &[(&str, tar::EntryType, u32, &[u8])],
        link: Option<&str>,
    ) -> Vec<u8> {
        let mut b = tar::Builder::new(Vec::new());
        for (name, kind, mode, data) in entries {
            let mut h = tar::Header::new_gnu();
            h.set_entry_type(*kind);
            h.set_mode(*mode);
            h.set_size(data.len() as u64);
            if let Some(l) = link {
                let _ = h.set_link_name(l);
            }
            // Written by hand so `..` and `/` reach the header as they are.
            {
                let gnu = h.as_gnu_mut().unwrap();
                gnu.name = [0; 100];
                gnu.name[..name.len()].copy_from_slice(name.as_bytes());
            }
            h.set_cksum();
            b.append(&h, *data).unwrap();
        }
        zstd::encode_all(&b.into_inner().unwrap()[..], 3).unwrap()
    }

    pub(crate) const LOOK: &str = "[look]\nid = \"aurora\"\nname = \"Aurora\"\nversion = \"1.0.0\"\nkind = \"style\"\n[style.tokens]\nradius_island = 4\n";

    fn sums_for(files: &[(&str, &[u8])]) -> String {
        let mut v: Vec<(String, String)> = files
            .iter()
            .map(|(p, d)| (p.to_string(), hex(&Sha256::digest(d))))
            .collect();
        v.sort();
        v.into_iter().map(|(p, h)| format!("{h}  {p}\n")).collect()
    }

    fn try_unpack(bytes: Vec<u8>) -> Result<Unpacked, String> {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("x.victilook");
        fs::write(&file, bytes).unwrap();
        let dest = dir.path().join("out");
        fs::create_dir(&dest).unwrap();
        let r = unpack(&file, &dest);
        std::mem::forget(dir);
        r
    }

    fn good(extra: &[(&str, tar::EntryType, u32, &[u8])]) -> Vec<u8> {
        let readme: &[u8] = b"hello\n";
        let mut files: Vec<(&str, &[u8])> =
            vec![("look.toml", LOOK.as_bytes()), ("README.md", readme)];
        for (n, k, _, d) in extra {
            if *k == tar::EntryType::Regular {
                files.push((n, d));
            }
        }
        let sums = sums_for(&files);
        let mut all: Vec<(&str, tar::EntryType, u32, &[u8])> = vec![
            ("look.toml", tar::EntryType::Regular, 0o644, LOOK.as_bytes()),
            ("README.md", tar::EntryType::Regular, 0o644, readme),
            (
                "files.sha256",
                tar::EntryType::Regular,
                0o644,
                sums.as_bytes(),
            ),
        ];
        all.extend_from_slice(extra);
        raw(&all, None)
    }

    #[test]
    fn a_good_package_unpacks() {
        let u = try_unpack(good(&[])).unwrap();
        assert_eq!(u.manifest.look.id, "aurora");
        assert!(u.executables.is_empty());
    }

    #[test]
    fn names_that_climb_out_are_refused() {
        for bad in [
            "../evil",
            "/etc/evil",
            "a/../../evil",
            "./a/./b",
            "a\\b",
            "a//b",
        ] {
            let e = try_unpack(good(&[(bad, tar::EntryType::Regular, 0o644, b"x")])).unwrap_err();
            assert!(
                e.contains("not a plain relative name")
                    || e.contains("broken")
                    || e.contains("plain"),
                "{bad}: {e}"
            );
        }
    }

    #[test]
    fn links_devices_and_fifos_are_refused() {
        for (kind, word) in [
            (tar::EntryType::Symlink, "symbolic link"),
            (tar::EntryType::Link, "hard link"),
            (tar::EntryType::Char, "device"),
            (tar::EntryType::Block, "device"),
            (tar::EntryType::Fifo, "FIFO"),
        ] {
            let bytes = raw(
                &[
                    ("look.toml", tar::EntryType::Regular, 0o644, LOOK.as_bytes()),
                    ("x", kind, 0o644, b""),
                ],
                Some("/etc/passwd"),
            );
            let e = try_unpack(bytes).unwrap_err();
            assert!(e.contains(word), "{kind:?}: {e}");
        }
    }

    #[test]
    fn executables_are_refused_outside_a_shells_bin() {
        let e = try_unpack(good(&[(
            "tool",
            tar::EntryType::Regular,
            0o755,
            b"#!/bin/sh\n",
        )]))
        .unwrap_err();
        assert!(e.contains("executable"), "{e}");
    }

    #[test]
    fn hashes_must_match_and_cover_every_file() {
        let readme: &[u8] = b"hello\n";
        let sums = sums_for(&[("look.toml", LOOK.as_bytes()), ("README.md", b"other\n")]);
        let bytes = raw(
            &[
                ("look.toml", tar::EntryType::Regular, 0o644, LOOK.as_bytes()),
                ("README.md", tar::EntryType::Regular, 0o644, readme),
                (
                    "files.sha256",
                    tar::EntryType::Regular,
                    0o644,
                    sums.as_bytes(),
                ),
            ],
            None,
        );
        assert!(try_unpack(bytes).unwrap_err().contains("does not match"));
        // A file not listed.
        let sums = sums_for(&[("look.toml", LOOK.as_bytes())]);
        let bytes = raw(
            &[
                ("look.toml", tar::EntryType::Regular, 0o644, LOOK.as_bytes()),
                ("README.md", tar::EntryType::Regular, 0o644, readme),
                (
                    "files.sha256",
                    tar::EntryType::Regular,
                    0o644,
                    sums.as_bytes(),
                ),
            ],
            None,
        );
        assert!(
            try_unpack(bytes)
                .unwrap_err()
                .contains("is not in files.sha256")
        );
        // A file listed that is not there.
        let sums = sums_for(&[
            ("look.toml", LOOK.as_bytes()),
            ("README.md", readme),
            ("ghost", b""),
        ]);
        let bytes = raw(
            &[
                ("look.toml", tar::EntryType::Regular, 0o644, LOOK.as_bytes()),
                ("README.md", tar::EntryType::Regular, 0o644, readme),
                (
                    "files.sha256",
                    tar::EntryType::Regular,
                    0o644,
                    sums.as_bytes(),
                ),
            ],
            None,
        );
        assert!(try_unpack(bytes).unwrap_err().contains("does not have"));
        // No sums at all.
        let bytes = raw(
            &[("look.toml", tar::EntryType::Regular, 0o644, LOOK.as_bytes())],
            None,
        );
        assert!(try_unpack(bytes).unwrap_err().contains("no files.sha256"));
    }

    #[test]
    fn duplicates_are_refused() {
        let e = try_unpack(good(&[(
            "README.md",
            tar::EntryType::Regular,
            0o644,
            b"hello\n",
        )]))
        .unwrap_err();
        assert!(e.contains("twice"), "{e}");
        let e = try_unpack(good(&[(
            "readme.md",
            tar::EntryType::Regular,
            0o644,
            b"hello\n",
        )]))
        .unwrap_err();
        assert!(e.contains("twice"), "{e}");
    }

    #[test]
    fn oversized_files_and_bombs_are_refused() {
        let big = vec![0u8; (super::LOOK.caps.file + 1) as usize];
        let e = try_unpack(good(&[("big.txt", tar::EntryType::Regular, 0o644, &big)])).unwrap_err();
        assert!(e.contains("16 MiB"), "{e}");
        // Five files of 15 MiB of zeros: tiny compressed, 75 MiB unpacked.
        let chunk = vec![0u8; 15 * 1024 * 1024];
        let names = ["a.txt", "b.txt", "c.txt", "d.txt", "e.txt"];
        let extra: Vec<(&str, tar::EntryType, u32, &[u8])> = names
            .iter()
            .map(|n| (*n, tar::EntryType::Regular, 0o644, &chunk[..]))
            .collect();
        let e = try_unpack(good(&extra)).unwrap_err();
        assert!(e.contains("64 MiB"), "{e}");
    }

    #[test]
    fn not_a_package_at_all() {
        assert!(try_unpack(b"PK\x03\x04 a zip".to_vec()).is_err());
        assert!(try_unpack(zstd::encode_all(&b"just text"[..], 3).unwrap()).is_err());
    }

    #[test]
    fn a_packed_folder_unpacks_to_the_same_files() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("aurora");
        fs::create_dir_all(src.join("previews")).unwrap();
        fs::write(src.join("look.toml"), LOOK).unwrap();
        fs::write(src.join("previews/dark.png"), b"\x89PNG\r\n\x1a\n").unwrap();
        let out = dir.path().join("aurora.victilook");
        pack(&src, &out).unwrap();
        let dest = dir.path().join("out");
        fs::create_dir(&dest).unwrap();
        let u = unpack(&out, &dest).unwrap();
        assert_eq!(
            fs::read(dest.join("previews/dark.png")).unwrap(),
            b"\x89PNG\r\n\x1a\n"
        );
        assert!(u.executables.is_empty());
    }
}
