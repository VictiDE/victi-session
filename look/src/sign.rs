//! The optional signature: a minisign signature of `files.sha256`, against
//! the keys the person or the system trusts.

use std::path::{Path, PathBuf};

use minisign_verify::{PublicKey, Signature};

/// What the signature says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signed {
    None,
    /// By a trusted key, named by its file (`victide` for `victide.pub`).
    Trusted {
        key: String,
    },
    /// A good signature by a key nobody here trusts.
    Unknown {
        key_id: String,
    },
}

impl Signed {
    pub fn describe(&self) -> String {
        match self {
            Signed::None => "not signed".into(),
            Signed::Trusted { key } => format!("signed by {key} (a trusted key)"),
            Signed::Unknown { key_id } => format!("signed by an unknown key {key_id}"),
        }
    }
}

/// Folders of trusted keys (`*.pub`): the system's and the person's.
pub fn key_dirs() -> Vec<PathBuf> {
    if let Some(v) = std::env::var_os("VICTI_LOOK_KEYS").filter(|v| !v.is_empty()) {
        return std::env::split_paths(&v).collect();
    }
    let mut out = vec![PathBuf::from("/etc/victi/look-keys")];
    if let Some(c) = victi_config::config_dir() {
        out.push(c.join("look-keys"));
    }
    out
}

/// The key id a signature names (minisign's: 8 bytes, little-endian, as hex).
pub fn key_id_of(sig: &str) -> Option<String> {
    let line = sig.lines().nth(1)?;
    let bytes = base64(line.trim())?;
    if bytes.len() < 10 {
        return None;
    }
    let mut id = [0u8; 8];
    id.copy_from_slice(&bytes[2..10]);
    id.reverse();
    Some(id.iter().map(|b| format!("{b:02X}")).collect())
}

fn base64(s: &str) -> Option<Vec<u8>> {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::new();
    let mut acc = 0u32;
    let mut bits = 0;
    for c in s.bytes() {
        if c == b'=' {
            break;
        }
        let v = T.iter().position(|&t| t == c)? as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// Checks `sig` over `data` against the trusted keys in `dirs`. A
/// signature that does not verify under the key it names is an error; one
/// under a key not trusted here is said so (minisign checks it against
/// nothing then: only a trusted key can say it is good).
pub fn verify(data: &[u8], sig: Option<&str>, dirs: &[PathBuf]) -> Result<Signed, String> {
    let Some(sig) = sig else {
        return Ok(Signed::None);
    };
    let signature = Signature::decode(sig).map_err(|e| format!("files.sha256.minisig: {e}"))?;
    let key_id = key_id_of(sig).unwrap_or_else(|| "?".into());
    for dir in dirs {
        let Ok(rd) = std::fs::read_dir(dir) else {
            continue;
        };
        let mut keys: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "pub"))
            .collect();
        keys.sort();
        for k in keys {
            let Ok(text) = std::fs::read_to_string(&k) else {
                continue;
            };
            let Ok(pk) = PublicKey::decode(&text).or_else(|_| PublicKey::from_base64(text.trim()))
            else {
                continue;
            };
            if key_id_of_key(&text).as_deref() != Some(key_id.as_str()) {
                continue;
            }
            return match pk.verify(data, &signature, false) {
                Ok(()) => Ok(Signed::Trusted { key: name_of(&k) }),
                Err(e) => Err(format!(
                    "the signature does not match files.sha256 ({e}): the package was changed"
                )),
            };
        }
    }
    Ok(Signed::Unknown { key_id })
}

fn name_of(p: &Path) -> String {
    p.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("?")
        .to_owned()
}

/// The key id of a public key file (its last line, base64: 2 bytes of
/// algorithm, 8 of id, 32 of key).
pub fn key_id_of_key(text: &str) -> Option<String> {
    let line = text.lines().rev().find(|l| !l.trim().is_empty())?;
    let bytes = base64(line.trim())?;
    if bytes.len() != 42 {
        return None;
    }
    let mut id = [0u8; 8];
    id.copy_from_slice(&bytes[2..10]);
    id.reverse();
    Some(id.iter().map(|b| format!("{b:02X}")).collect())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A throwaway key, and minisign's files made with it by hand (the
    /// format: minisign's SIGNATURE_FORMAT; prehashed `ED`).
    pub(crate) struct Kit {
        pub public: String,
        key: ed25519_dalek::SigningKey,
        keynum: [u8; 8],
    }

    impl Kit {
        pub fn new(seed: u8) -> Kit {
            let key = ed25519_dalek::SigningKey::from_bytes(&[seed; 32]);
            let keynum = [seed, 1, 2, 3, 4, 5, 6, 7];
            let mut raw = b"Ed".to_vec();
            raw.extend_from_slice(&keynum);
            raw.extend_from_slice(key.verifying_key().as_bytes());
            let public = format!("untrusted comment: minisign public key\n{}\n", b64(&raw));
            Kit {
                public,
                key,
                keynum,
            }
        }

        pub fn sign(&self, data: &[u8]) -> String {
            use blake2::Digest;
            use ed25519_dalek::Signer;
            let hash = blake2::Blake2b512::digest(data);
            let sig = self.key.sign(&hash).to_bytes();
            let mut raw = b"ED".to_vec();
            raw.extend_from_slice(&self.keynum);
            raw.extend_from_slice(&sig);
            let trusted = "timestamp:0\tfile:files.sha256";
            let mut global = sig.to_vec();
            global.extend_from_slice(trusted.as_bytes());
            let gsig = self.key.sign(&global).to_bytes();
            format!(
                "untrusted comment: signature\n{}\ntrusted comment: {trusted}\n{}\n",
                b64(&raw),
                b64(&gsig)
            )
        }
    }

    fn b64(bytes: &[u8]) -> String {
        const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let b = [
                chunk[0],
                *chunk.get(1).unwrap_or(&0),
                *chunk.get(2).unwrap_or(&0),
            ];
            let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
            for i in 0..4 {
                if i <= chunk.len() {
                    out.push(T[((n >> (18 - 6 * i)) & 63) as usize] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }

    const DATA: &[u8] =
        b"0000000000000000000000000000000000000000000000000000000000000000  look.toml\n";

    fn keys(text: &str) -> (tempfile::TempDir, Vec<PathBuf>) {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("victide-test.pub"), text).unwrap();
        let v = vec![d.path().to_owned()];
        (d, v)
    }

    #[test]
    fn a_good_signature_by_a_trusted_key() {
        let kit = Kit::new(7);
        let (_d, dirs) = keys(&kit.public);
        let sig = kit.sign(DATA);
        assert_eq!(
            verify(DATA, Some(&sig), &dirs).unwrap(),
            Signed::Trusted {
                key: "victide-test".into()
            }
        );
    }

    #[test]
    fn a_changed_package_is_refused() {
        let kit = Kit::new(7);
        let (_d, dirs) = keys(&kit.public);
        let sig = kit.sign(DATA);
        let mut data = DATA.to_vec();
        data.push(b'x');
        assert!(
            verify(&data, Some(&sig), &dirs)
                .unwrap_err()
                .contains("does not match")
        );
    }

    #[test]
    fn an_unknown_key_is_said_and_no_signature_is_said() {
        let kit = Kit::new(7);
        let other = Kit::new(9);
        let (_d, dirs) = keys(&other.public);
        let sig = kit.sign(DATA);
        let r = verify(DATA, Some(&sig), &dirs).unwrap();
        assert!(
            matches!(r, Signed::Unknown { ref key_id } if key_id.len() == 16),
            "{r:?}"
        );
        assert_eq!(key_id_of(&sig), key_id_of_key(&kit.public));
        assert_eq!(verify(DATA, None, &[]).unwrap(), Signed::None);
        assert!(verify(DATA, Some("garbage"), &[]).is_err());
    }
}
