//! The site's key bundle for a warm standby (ADR 0036, option 3): the files
//! of `data_dir` that cannot be regenerated and never cross the network in
//! WYRM's own protocol. An operator exports them on the active broker
//! (`wyrmd keys export`), carries the file, and imports it into the
//! standby's empty `data_dir` (`wyrmd keys import`).
//!
//! ```text
//! "WYKB1" | salt [16] | nonce [12] | ChaCha20-Poly1305(cbor {name: bytes}) | tag [16]
//! key = Argon2id(passphrase, salt)
//! ```

use crate::secret::private_dir;
use crate::secret::Error;
use argon2::Argon2;
use std::collections::BTreeMap;
use std::path::Path;
use wyrm_core::Value;
use zeroize::Zeroizing;

const MAGIC: &[u8; 5] = b"WYKB1";
const SALT_LEN: usize = 16;
/// Shortest passphrase taken: the bundle is the site.
pub const MIN_PASSPHRASE: usize = 12;

wyrm_core::name_enum! {
    /// What the bundle carries, by its path in `data_dir`: the CA and its key,
    /// the HMAC keys of the control-plane WALs, the secret store key, the flow
    /// and gateway signing keys. The gateway files exist only with a gateway.
    pub enum KeyFile as "key file" without codec {
        CaCert => "pki/ca.pem",
        CaKey => "pki/ca.key",
        State => "state.key",
        Secrets => "secrets.key",
        Flows => "flows.key",
        GatewayHmac => "gateway/hmac.key",
        Gateway => "gateway/gateway.key",
    }
}

/// Whether `passphrase` may seal something new: [`MIN_PASSPHRASE`] characters, not bytes
/// (one that is no text is counted in bytes). What was sealed before opens with the
/// passphrase it has.
pub fn long_enough(passphrase: &[u8]) -> bool {
    let n = std::str::from_utf8(passphrase).map_or(passphrase.len(), |s| s.chars().count());
    n >= MIN_PASSPHRASE
}

fn derive(passphrase: &[u8], salt: &[u8]) -> Result<Zeroizing<[u8; 32]>, Error> {
    if passphrase.len() < MIN_PASSPHRASE {
        return Err(format!("passphrase: at least {MIN_PASSPHRASE} characters").into());
    }
    let mut key = Zeroizing::new([0u8; 32]);
    Argon2::default()
        .hash_password_into(passphrase, salt, key.as_mut())
        .map_err(|e| format!("key derivation: {e}"))?;
    Ok(key)
}

/// Seal the key files found under `data_dir` with `passphrase`. The site
/// CA and `state.key` must exist (a broker that never ran has nothing to
/// hand over).
pub fn export(data_dir: &Path, passphrase: &[u8]) -> Result<Vec<u8>, Error> {
    if !long_enough(passphrase) {
        return Err(format!("passphrase: at least {MIN_PASSPHRASE} characters").into());
    }
    let mut files = BTreeMap::new();
    for name in KeyFile::NAMES.iter().copied() {
        let path = data_dir.join(name);
        match std::fs::read(&path) {
            Ok(bytes) => {
                files.insert(name.to_owned(), Value::Bytes(bytes));
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{}: {e}", path.display()).into()),
        }
    }
    for must in [KeyFile::CaKey, KeyFile::State] {
        if !files.contains_key(must.name()) {
            return Err(format!(
                "{}: not found; run the broker once before exporting its keys",
                data_dir.join(must.name()).display()
            )
            .into());
        }
    }
    let plain =
        Zeroizing::new(wyrm_core::codec::to_vec(&Value::Map(files)).map_err(|e| e.to_string())?);
    let mut salt = [0u8; SALT_LEN];
    wyrm_core::rand::fill(&mut salt).map_err(|e| e.to_string())?;
    let key = derive(passphrase, &salt)?;
    let mut out = Vec::with_capacity(MAGIC.len() + SALT_LEN + plain.len() + 28);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&salt);
    out.extend(wyrm_link_sdk::seal::seal(&key, &plain)?);
    Ok(out)
}

/// Open `bundle` with `passphrase` and write its files under `data_dir`
/// (0600, directories created). Refused when any of them already exists:
/// the import is for an empty standby, never over a running site's keys.
/// Returns the names written.
pub fn import(data_dir: &Path, bundle: &[u8], passphrase: &[u8]) -> Result<Vec<String>, Error> {
    if bundle.len() < MAGIC.len() + SALT_LEN || &bundle[..MAGIC.len()] != MAGIC {
        return Err("not a WYRM key bundle".into());
    }
    let salt = &bundle[MAGIC.len()..MAGIC.len() + SALT_LEN];
    let key = derive(passphrase, salt)?;
    let plain = Zeroizing::new(
        wyrm_link_sdk::seal::open(&key, &bundle[MAGIC.len() + SALT_LEN..])
            .ok_or("wrong passphrase, or the bundle was changed")?,
    );
    // file name → its bytes; a name of no file the bundle carries is refused below
    let files = wyrm_core::decode::map_of::<Vec<u8>>(
        "bundle",
        wyrm_core::codec::from_slice::<Value>(&plain).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let files: Vec<(String, Zeroizing<Vec<u8>>)> = files
        .into_iter()
        .map(|(name, bytes)| (name, Zeroizing::new(bytes)))
        .collect();
    let mut names = Vec::new();
    for (name, _) in &files {
        if KeyFile::from_name(name).is_none() {
            return Err(format!("bundle: unexpected file {name}").into());
        }
        if data_dir.join(name).exists() {
            return Err(format!(
                "{}: exists; the bundle goes into an empty data_dir",
                data_dir.join(name).display()
            )
            .into());
        }
        names.push(name.clone());
    }
    for (name, bytes) in files {
        // `name` is a `KeyFile`: plain segments
        let rel = Path::new(&name);
        let (Some(dir), Some(file)) = (rel.parent(), rel.file_name().and_then(|f| f.to_str()))
        else {
            return Err(format!("bundle: {name}: not a file name").into());
        };
        private_dir(data_dir, dir)?.write_file(file, &bytes, false)?;
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("wyrm-keys-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn bundle_roundtrip_and_refusals() {
        let a = dir("a");
        std::fs::create_dir_all(a.join("pki")).unwrap();
        std::fs::write(a.join("pki/ca.pem"), b"cert").unwrap();
        std::fs::write(a.join("pki/ca.key"), b"ca key").unwrap();
        std::fs::write(a.join("state.key"), b"state key").unwrap();
        std::fs::write(a.join("secrets.key"), b"secrets key").unwrap();
        let pass = b"correct horse battery";
        assert!(export(&a, b"short").is_err(), "a short passphrase");
        // characters are counted, not bytes
        assert!(export(&a, "пароль".as_bytes()).is_err(), "6 characters");
        assert!(export(&a, "довгий пароль".as_bytes()).is_ok());
        let bundle = export(&a, pass).unwrap();
        assert!(import(&dir("b"), &bundle, b"wrong passphrase!").is_err());
        let mut bad = bundle.clone();
        let last = bad.len() - 1;
        bad[last] ^= 1;
        assert!(import(&dir("c"), &bad, pass).is_err(), "a changed byte");
        let b = dir("d");
        let mut names = import(&b, &bundle, pass).unwrap();
        names.sort();
        assert_eq!(
            names,
            ["pki/ca.key", "pki/ca.pem", "secrets.key", "state.key"]
        );
        assert_eq!(std::fs::read(b.join("pki/ca.key")).unwrap(), b"ca key");
        assert!(
            import(&b, &bundle, pass).is_err(),
            "never over existing keys"
        );
        // a broker that never ran
        assert!(export(&dir("e"), pass).is_err());
    }

    /// A key directory that is a symlink refuses the import before a key is
    /// written. Audit of #125: a symlink to a directory the broker's own user
    /// owns was followed, that directory was made 0700 and the CA key landed in
    /// it, outside `data_dir`.
    #[cfg(unix)]
    #[test]
    fn a_key_directory_that_is_a_symlink_refuses_the_import() {
        use std::os::unix::fs::PermissionsExt;
        let a = dir("perm-a");
        std::fs::create_dir_all(a.join("pki")).unwrap();
        std::fs::write(a.join("pki/ca.pem"), b"cert").unwrap();
        std::fs::write(a.join("pki/ca.key"), b"ca key").unwrap();
        std::fs::write(a.join("state.key"), b"state key").unwrap();
        let pass = b"correct horse battery";
        let bundle = export(&a, pass).unwrap();
        let elsewhere = dir("perm-elsewhere");
        std::fs::set_permissions(&elsewhere, std::fs::Permissions::from_mode(0o755)).unwrap();
        let b = dir("perm-b");
        std::os::unix::fs::symlink(&elsewhere, b.join("pki")).unwrap();
        let e = import(&b, &bundle, pass).expect_err("the import is refused");
        assert!(e.to_string().contains("symlink"), "{e}");
        assert!(
            !elsewhere.join("ca.key").exists(),
            "no key outside data_dir"
        );
        let mode = std::fs::metadata(&elsewhere).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o755, "the target is not touched");
        assert!(!b.join("state.key").exists());
    }
}
