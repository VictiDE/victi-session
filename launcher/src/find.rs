//! Where the parts' programs and the shell's scenes are.
//!
//! A program is, in this order: the one an option or a `VICTI_<PART>`
//! variable names (a path, or a name looked up on `PATH`); the program of
//! that name next to this launcher (an installed prefix or a staged tree
//! keeps its parts together); the part's own name on `PATH`; for
//! `victi-portal`, which is installed outside `PATH`, `PREFIX/lib/victi-portal`
//! and `/usr/lib/victi-portal`; and with `--dev`, the release build in a
//! source tree whose repositories sit side by side. `PREFIX` is where this
//! launcher is installed (`PREFIX/bin/victi-session`).

use std::path::{Path, PathBuf};

use crate::{
    config::{Config, PartId},
    sys,
};

pub struct Finder {
    /// The directory this launcher's binary is in.
    exe_dir: Option<PathBuf>,
    /// The installation prefix of this launcher, if it is installed in a `bin/`.
    prefix: Option<PathBuf>,
    /// The source tree, with `--dev`.
    dev_root: Option<PathBuf>,
}

impl Finder {
    pub fn new(cfg: &Config) -> Finder {
        let exe = std::env::current_exe().ok();
        let exe_dir = exe.as_deref().and_then(Path::parent).map(Path::to_path_buf);
        let prefix = exe_dir
            .as_deref()
            .filter(|bin| bin.file_name().is_some_and(|n| n == "bin"))
            .and_then(Path::parent)
            .map(Path::to_path_buf);
        let dev_root = if cfg.dev {
            cfg.dev_root
                .clone()
                .or_else(|| exe.as_deref().and_then(source_tree_above))
        } else {
            None
        };
        Finder {
            exe_dir,
            prefix,
            dev_root,
        }
    }

    /// `name` next to this launcher, if it is an executable there.
    fn beside(&self, name: &str) -> Option<PathBuf> {
        let dir = self.exe_dir.as_ref()?;
        sys::resolve(&dir.join(name).to_string_lossy())
    }

    /// A program of the session that is not a part (`scaena`, `victi-config`):
    /// next to this launcher, on `PATH`, or with `--dev` at `dev_path` in the
    /// source tree.
    pub fn tool(&self, name: &str, dev_path: &str) -> Option<PathBuf> {
        let dev = self.dev_root.as_ref().map(|r| r.join(dev_path));
        self.beside(name)
            .or_else(|| sys::resolve(name))
            .or_else(|| dev.and_then(|d| sys::resolve(&d.to_string_lossy())))
    }

    pub fn dev_root(&self) -> Option<&Path> {
        self.dev_root.as_deref()
    }

    /// The program of a part, or `None` if it is not installed.
    pub fn program(&self, cfg: &Config, id: PartId) -> Option<PathBuf> {
        if let Some(named) = cfg.program(id) {
            return sys::resolve(named);
        }
        let mut candidates: Vec<PathBuf> = Vec::new();
        if id == PartId::Portal {
            if let Some(prefix) = &self.prefix {
                candidates.push(prefix.join("lib/victi-portal"));
            }
            candidates.push("/usr/lib/victi-portal".into());
        }
        if let Some(root) = &self.dev_root {
            candidates.push(root.join(id.dev_path()));
        }
        self.beside(id.name())
            .or_else(|| sys::resolve(id.name()))
            .or_else(|| {
                candidates
                    .into_iter()
                    .find_map(|c| sys::resolve(&c.to_string_lossy()))
            })
    }

    /// The scaena binary the shell is told about; its plain name if none is found.
    pub fn scaena(&self, cfg: &Config) -> String {
        if let Some(named) = &cfg.scaena {
            return named.clone();
        }
        self.tool("scaena", "scaena/target/release/scaena")
            .map_or_else(|| "scaena".into(), |p| p.to_string_lossy().into_owned())
    }

    /// The directory with the shell's scenes (`bar/bar.scn`, `lock/lock.scn`, ...).
    pub fn scenes(&self, cfg: &Config) -> PathBuf {
        if let Some(dir) = &cfg.scenes {
            return dir.clone();
        }
        let system = PathBuf::from("/usr/share/victi/scenes");
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Some(prefix) = &self.prefix {
            candidates.push(prefix.join("share/victi/scenes"));
        }
        candidates.push(system.clone());
        if let Some(root) = &self.dev_root {
            candidates.push(root.join("victi-shell"));
        }
        candidates
            .into_iter()
            .find(|d| d.join("bar/bar.scn").is_file())
            .unwrap_or(system)
    }
}

/// The nearest directory above `exe` that holds a `limen` checkout next to
/// the others.
fn source_tree_above(exe: &Path) -> Option<PathBuf> {
    exe.ancestors()
        .skip(1)
        .find(|dir| dir.join("limen/Cargo.toml").is_file())
        .map(Path::to_path_buf)
}
