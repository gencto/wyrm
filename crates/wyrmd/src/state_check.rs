//! `wyrmd check`: the keys and the control-plane stores verified without
//! opening a router.

use super::*;

/// One store checked by [`verify_state`].
pub struct StoreCheck {
    pub name: String,
    pub result: Result<wyrm_state::Report, VerifyError>,
}

impl StoreCheck {
    /// A torn last record counts as a problem here: without an anchor a
    /// crash and an edited last record look the same (open drops it).
    pub fn ok(&self) -> bool {
        matches!(&self.result, Ok(r) if r.anchor_ok != Some(false) && !r.torn_tail)
    }
}

/// Existing hex key file; never creates one.
pub(super) fn read_key(
    path: &std::path::Path,
) -> Result<zeroize::Zeroizing<Vec<u8>>, KeyFileError> {
    let text = std::fs::read_to_string(path).map_err(|source| KeyFileError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    let k = zeroize::Zeroizing::new(
        hex::decode(text.trim()).map_err(|_| KeyFileError::NotHex(path.to_path_buf()))?,
    );
    if k.len() != 32 {
        return Err(KeyFileError::Length(path.to_path_buf()));
    }
    Ok(k)
}

/// A key file of a control-plane store that gives no key.
#[derive(thiserror::Error)]
pub enum KeyFileError {
    #[error("{}: {source}", .path.display())]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    /// The decoder's own error is not kept: it names a character of the
    /// file, and the file holds a key.
    #[error("{}: not hex", .0.display())]
    NotHex(PathBuf),
    #[error("{}: expected 32 bytes", .0.display())]
    Length(PathBuf),
}

/// Why a store did not pass [`verify_state`]: its text is the line `wyrmd
/// verify` prints after `FAILED: `.
#[derive(thiserror::Error)]
pub enum VerifyError {
    #[error(transparent)]
    Key(#[from] KeyFileError),
    #[error(transparent)]
    Store(#[from] wyrm_state::StateError),
}

debug_as_text!(KeyFileError, VerifyError);

/// `wyrmd verify`: every control-plane store (and each agent store) checked
/// offline — CRC, HMAC chain, anchor — without changing anything. wyrmd
/// must be stopped (the stores are locked while it runs).
pub fn verify_state(cfg: &Config) -> Vec<StoreCheck> {
    let d = &cfg.data_dir;
    let anchor = |n: &str| cfg.state_anchor_dir.as_ref().map(|a| a.join(n));
    let mut stores: Vec<(String, PathBuf, PathBuf, Option<PathBuf>)> = vec![
        (
            "registry".into(),
            d.join("state"),
            d.join("state.key"),
            anchor("state.head"),
        ),
        (
            "audit".into(),
            d.join("audit"),
            d.join("state.key"),
            anchor("audit.head"),
        ),
        (
            "flows".into(),
            d.join("flows/state"),
            d.join("flows.key"),
            anchor("flows.head"),
        ),
        (
            "gateway users".into(),
            d.join("gateway/users"),
            d.join("gateway/hmac.key"),
            anchor("users.head"),
        ),
    ];
    if let Ok(links) = std::fs::read_dir(d.join("links")) {
        for e in links.flatten() {
            let data = e.path().join("data");
            if data.join("agent").is_dir() {
                stores.push((
                    format!("agent {}", e.file_name().to_string_lossy()),
                    data.join("agent"),
                    data.join("agent.key"),
                    None,
                ));
            }
        }
    }
    stores
        .into_iter()
        .filter(|(_, dir, _, _)| dir.is_dir())
        .map(|(name, dir, key, anchor)| {
            let result = read_key(&key).map_err(VerifyError::Key).and_then(|k| {
                wyrm_state::verify(&dir, &k, anchor.as_deref()).map_err(VerifyError::Store)
            });
            StoreCheck { name, result }
        })
        .collect()
}
