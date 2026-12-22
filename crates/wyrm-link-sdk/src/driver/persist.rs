//! The framework tree of a link, kept in its private `data_dir` (principle
//! 3: the connector owns its configuration). Runtime edits (`add_*`,
//! `edit`, `remove`, `enable`) survive a restart.
//!
//! ```text
//! <data_dir>/framework.tree   "WYT1" | nonce [12] | ChaCha20-Poly1305(cbor {0: boot, 1: tree})
//! ```
//!
//! * The whole tree is sealed, secret fields included, with the link's
//!   store key: the secret [`STORE_KEY`] that the admin creates per link and
//!   delivers with the other link secrets. The file alone is useless.
//! * `boot` is SHA-256 of the bootstrap params (`~def.params`). When they
//!   change (a `wyrmd.json5` edit, admin `update` or `rollback`), the
//!   bootstrap wins and the stored tree is replaced on the next edit.
//! * Without a `data_dir` or a store key, the tree lives in memory only.

use crate::seal::{open_aad, seal_aad};
use std::io::Write;
use std::path::PathBuf;
use tracing::{info, warn};
use wyrm_core::decode::{self, DecodeError, Record};
use wyrm_core::Value;

/// Name of the link secret that seals the stored tree (not a valid name for
/// `set_secret`, so operators cannot overwrite it by accident).
pub const STORE_KEY: &str = ".store_key";
const MAGIC: &[u8; 4] = b"WYT1";
const FILE: &str = "framework.tree";
/// Name of the stored tree in a link's private directory.
pub const TREE_FILE: &str = FILE;

/// The stored tree `file` of the link `from`, sealed again for the link
/// `to` under the same store key: a tree is bound to its link's id, so a
/// link restored from a backup under another id (ADR 0048 §3.5) needs its
/// tree bound to the new one. `None` when `file` does not open with `key`
/// as the tree of `from`.
pub fn rebind(file: &[u8], key: &[u8; 32], from: &str, to: &str) -> Result<Vec<u8>, RebindError> {
    let plain = zeroize::Zeroizing::new(
        file.strip_prefix(MAGIC.as_slice())
            .and_then(|f| open_aad(key, format!("wyrm-tree:{from}").as_bytes(), f))
            .ok_or(RebindError::Open)?,
    );
    let mut out = MAGIC.to_vec();
    out.extend(seal_aad(key, format!("wyrm-tree:{to}").as_bytes(), &plain)?);
    Ok(out)
}

/// Why [`rebind`] failed.
#[derive(Debug, thiserror::Error)]
pub enum RebindError {
    /// The file is not the tree of `from` under `key`.
    #[error("does not open with its store key")]
    Open,
    /// Sealing for `to` failed.
    #[error(transparent)]
    Seal(#[from] crate::seal::SealError),
}

pub(crate) struct Persist {
    path: PathBuf,
    key: zeroize::Zeroizing<[u8; 32]>,
    aad: String,
    boot: [u8; 32],
}

impl Persist {
    /// `None` without a `data_dir` or a usable store key.
    pub(crate) fn open(ctx: &crate::LinkCtx, bootstrap: &Value) -> Option<Self> {
        let dir = ctx.data_dir()?;
        let Some(secret) = ctx.secrets().get(STORE_KEY) else {
            warn!(
                link = ctx.link(),
                "no store key: runtime edits are not kept"
            );
            return None;
        };
        let Some(key) = <[u8; 32]>::try_from(secret.expose())
            .ok()
            .map(zeroize::Zeroizing::new)
        else {
            warn!(
                link = ctx.link(),
                "store key is not 32 bytes: runtime edits are not kept"
            );
            return None;
        };
        let boot = wyrm_core::hex::sha256(wyrm_core::codec::value_to_vec(bootstrap));
        Some(Self {
            path: dir.join(FILE),
            key,
            aad: format!("wyrm-tree:{}", ctx.link()),
            boot,
        })
    }

    /// The stored tree, if it was saved for the same bootstrap params.
    pub(crate) fn load(&self) -> Option<Value> {
        let buf = match std::fs::read(&self.path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(e) => {
                warn!(file = %self.path.display(), "stored tree unreadable ({e}): bootstrap params used");
                return None;
            }
        };
        let opened = (|| {
            let plain = zeroize::Zeroizing::new(open_aad(
                &self.key,
                self.aad.as_bytes(),
                buf.strip_prefix(MAGIC.as_slice())?,
            )?);
            parse_stored(wyrm_core::codec::from_slice::<Value>(&plain).ok()?).ok()
        })();
        match opened {
            None => {
                warn!(file = %self.path.display(), "stored tree does not open (other key or tampered): bootstrap params used");
                None
            }
            Some((boot, tree)) if boot == self.boot => Some(tree),
            Some(_) => {
                info!(file = %self.path.display(), "bootstrap params changed: stored tree replaced");
                None
            }
        }
    }

    /// Seal and write `tree` (temp file, fsync, rename).
    pub(crate) fn save(&self, tree: &Value) -> Result<(), SaveError> {
        let mut m = std::collections::BTreeMap::new();
        m.insert("boot".to_owned(), Value::Bytes(self.boot.to_vec()));
        m.insert("tree".to_owned(), tree.clone());
        let plain = zeroize::Zeroizing::new(wyrm_core::codec::to_vec(&Value::Map(m))?);
        let sealed = seal_aad(&self.key, self.aad.as_bytes(), &plain)?;
        let tmp = self.path.with_extension("tmp");
        {
            let mut o = std::fs::OpenOptions::new();
            o.write(true).create(true).truncate(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
            let mut f = o.open(&tmp)?;
            f.write_all(MAGIC)?;
            f.write_all(&sealed)?;
            f.sync_all()?;
        }
        std::fs::rename(&tmp, &self.path)?;
        // the rename is durable only with its directory (a directory handle syncs on
        // unix; Windows opens none and needs none)
        #[cfg(unix)]
        if let Some(dir) = self.path.parent() {
            std::fs::File::open(dir)
                .and_then(|d| d.sync_all())
                .map_err(|error| SaveError::Dir {
                    dir: dir.to_owned(),
                    error,
                })?;
        }
        Ok(())
    }
}

/// The stored record `{boot, tree}`: the digest of the bootstrap params the
/// tree was saved under, and the tree.
fn parse_stored(v: Value) -> Result<([u8; 32], Value), DecodeError> {
    let mut r = Record::new(v)?;
    let boot = r.req_with("boot", decode::byte_array::<32>)?;
    let tree = r
        .present("tree")
        .ok_or_else(|| DecodeError::new("tree", decode::Fault::Missing))?;
    Ok((boot, tree))
}

/// Why the tree was not saved.
#[derive(Debug, thiserror::Error)]
pub(crate) enum SaveError {
    #[error("{0}")]
    Encode(#[from] wyrm_core::codec::CodecError),
    #[error("{0}")]
    Seal(#[from] crate::seal::SealError),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    /// The directory that holds the renamed file did not sync.
    #[error("{}: {error}", dir.display())]
    Dir {
        dir: PathBuf,
        #[source]
        error: std::io::Error,
    },
}
