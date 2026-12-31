//! What a file of a broker backup is and where it goes, and the gates of `mode: replace`.

use super::*;

/// The file name of a history index, in both formats ([`place_of`]).
pub(super) const HISTORY_INDEX: &str = "index.redb";

/// A file of a broker backup that no section defines ([`place_of`]): the
/// whole backup is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "the backup lists {path:?}, a file no section defines: nothing of this backup is \
     restored"
)]
pub struct NoPlace {
    pub path: String,
}

/// A name that is no plain file name, or a path without one
/// ([`plain_segment`], [`plain_rel`]).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(super) enum NotPlain {
    #[error("{0:?} is no file name")]
    Segment(String),
    #[error("a path without a file name")]
    NoName,
}

/// A gate of `mode: replace` that is closed ([`replace_gates`]), in the order
/// they are judged. `KeysDiffer` names key files, never their content.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GateError {
    /// The caller's authority comes from an upstream.
    #[error(
        "mode replace is not run through an upstream: it replaces this site's state. Do it \
         on the broker's own gateway (mode add works from above)"
    )]
    Remote,
    /// `backups.export_secrets` is false and the `keys` section was chosen.
    #[error(
        "restoring the keys section needs backups.export_secrets: true in wyrmd.json5 (set \
         on the host)"
    )]
    ExportOff,
    /// The `keys` section without the passphrase.
    #[error("passphrase: required to restore the keys section")]
    NoPassphrase,
    /// Key files that are not byte for byte this broker's, without
    /// `replace_keys`.
    #[error(
        "the keys of the backup differ from this broker's ({}): they are put in place only \
         with replace_keys: true{}",
        .differ.join(", "),
        if .differ.iter().any(|f| f == CA_FILE) {
            " (another CA: links, operators and peer brokers enrol again)"
        } else {
            ""
        }
    )]
    KeysDiffer { differ: Vec<String> },
}

/// What one file of a broker backup is, and so where a restore may put it.
/// A restore never joins a path of the archive to a directory: every
/// destination is built here, from segments that were checked, and a path
/// no section defines refuses the whole backup ([`place_of`]).
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Place {
    /// A key file, `secrets.bin` or a link's token: its path under
    /// `data_dir`, one of a closed list.
    Key(String),
    /// A file of the WAL store `store`.
    Wal {
        store: ControlStore,
        file: String,
    },
    /// Under `flows/artifacts`.
    Artifact(PathBuf),
    StorageTree,
    /// For people; never restored.
    StorageExport,
    /// `history/v2/index.redb`.
    HistoryIndex,
    /// `<day>.redb` under `history/v2/days`.
    HistoryDay(String),
    /// A file of the old history format (`history/index.redb`,
    /// `history/days/<day>.redb`, before ADR 0053): this broker does not
    /// read it, so the `history` section is refused ([`HISTORY_FORMAT`]);
    /// the other sections restore.
    HistoryOld,
    LinkSettings(String),
    LinkSecrets(String),
    /// A file of the link's private data.
    LinkFile(String, PathBuf),
    /// A file of the package, before the install validator.
    PackageFile(String, PathBuf),
    /// Never restored.
    Config,
}

/// One segment of a destination: a plain file name.
fn plain_segment(s: &str) -> Result<&str, NotPlain> {
    let bad = s.is_empty()
        || s == "."
        || s == ".."
        || s.chars()
            .any(|c| matches!(c, '/' | '\\' | ':') || c.is_control());
    if bad {
        return Err(NotPlain::Segment(s.to_owned()));
    }
    Ok(s)
}

/// A relative path built from checked segments (at least one).
fn plain_rel(segs: &[&str]) -> Result<PathBuf, NotPlain> {
    if segs.is_empty() {
        return Err(NotPlain::NoName);
    }
    let mut out = PathBuf::new();
    for s in segs {
        out.push(plain_segment(s)?);
    }
    Ok(out)
}

/// The place of the file `path` of a broker backup: `Err` for a path that
/// no section defines (ADR 0048 §3.6, the allowlist of a restore).
pub(super) fn place_of(path: &str) -> Result<Place, NoPlace> {
    let refuse = || NoPlace {
        path: path.to_owned(),
    };
    let link = |id: &str| -> Result<String, NoPlace> {
        crate::registry::validate_link_id(id).map_err(|_| refuse())?;
        Ok(id.to_owned())
    };
    let segs: Vec<&str> = path.split('/').collect();
    let place = match segs.as_slice() {
        ["keys", "links", id, "token"] => Place::Key(format!("links/{}/token", link(id)?)),
        ["keys", rest @ ..] => {
            let rel = rest.join("/");
            if rel != "secrets.bin" && !key_files().contains(&rel.as_str()) {
                return Err(refuse());
            }
            Place::Key(rel)
        }
        ["control", store, file] => Place::Wal {
            store: ControlStore::from_wire(store).ok_or_else(refuse)?,
            file: plain_segment(file).map_err(|_| refuse())?.to_owned(),
        },
        ["dataflows", "artifacts", rest @ ..] => {
            Place::Artifact(plain_rel(rest).map_err(|_| refuse())?)
        }
        ["storage", "tree.cbor"] => Place::StorageTree,
        ["storage", "export.json"] => Place::StorageExport,
        ["history", "v2", HISTORY_INDEX] => Place::HistoryIndex,
        ["history", "v2", "days", day] if day.ends_with(".redb") => {
            Place::HistoryDay(plain_segment(day).map_err(|_| refuse())?.to_owned())
        }
        ["history", HISTORY_INDEX] => Place::HistoryOld,
        ["history", "days", day] if day.ends_with(".redb") && plain_segment(day).is_ok() => {
            Place::HistoryOld
        }
        ["links", id, "link.cbor"] => Place::LinkSettings(link(id)?),
        ["links", id, "secrets"] => Place::LinkSecrets(link(id)?),
        ["links", id, "files", rest @ ..] => {
            Place::LinkFile(link(id)?, plain_rel(rest).map_err(|_| refuse())?)
        }
        ["packages", name, "files", rest @ ..] => {
            wyrm_core::keyspace::validate_segment(name).map_err(|_| refuse())?;
            if name.starts_with('.') {
                return Err(refuse());
            }
            Place::PackageFile((*name).to_owned(), plain_rel(rest).map_err(|_| refuse())?)
        }
        ["config", "wyrmd.json"] => Place::Config,
        _ => return Err(refuse()),
    };
    Ok(place)
}

/// What decides whether `mode: replace` may go on (ADR 0048 §3.6).
pub(super) struct Gates<'a> {
    /// The caller's authority comes from an upstream site.
    pub(super) remote: bool,
    /// The `keys` section is among the chosen ones.
    pub(super) keys: bool,
    /// Key files of the backup that are not byte for byte this broker's.
    pub(super) differ: &'a [String],
    /// `backups.export_secrets` of the host.
    pub(super) export_secrets: bool,
    pub(super) passphrase: bool,
    pub(super) replace_keys: bool,
}

/// The gates of `mode: replace`. A caller from an upstream never replaces
/// anything of this site. Every restore of `keys` needs the host's
/// `backups.export_secrets` and the passphrase, whatever the keys are; keys
/// that differ from this broker's in any file also need `replace_keys`.
pub(super) fn replace_gates(g: &Gates) -> Result<(), GateError> {
    if g.remote {
        return Err(GateError::Remote);
    }
    if !g.keys {
        return Ok(());
    }
    if !g.export_secrets {
        return Err(GateError::ExportOff);
    }
    if !g.passphrase {
        return Err(GateError::NoPassphrase);
    }
    if !g.differ.is_empty() && !g.replace_keys {
        return Err(GateError::KeysDiffer {
            differ: g.differ.to_vec(),
        });
    }
    Ok(())
}

/// The CA certificate among the key files: another one is another identity.
pub(super) const CA_FILE: &str = "pki/ca.pem";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_defined_paths_have_a_place() {
        for ok in [
            "keys/pki/ca.pem",
            "keys/pki/ca.key",
            "keys/state.key",
            "keys/secrets.key",
            "keys/gateway/gateway.key",
            "keys/flows/flow.key",
            "keys/secrets.bin",
            "keys/links/plc1/token",
            "control/state/wal.00000000000000000001.wyw",
            "control/audit/snapshot",
            "dataflows/artifacts/ab/cdef.wasm",
            "storage/tree.cbor",
            "storage/export.json",
            "history/v2/index.redb",
            "history/v2/days/2026-11-13.redb",
            "history/index.redb",
            "history/days/2026-11-13.redb",
            "links/plc1/link.cbor",
            "links/plc1/secrets",
            "links/plc1/files/framework.tree",
            "links/plc1/files/a/b/c",
            "packages/mockpkg/files/wyrm-link.json",
            "packages/mockpkg/files/bin/run",
            "config/wyrmd.json",
        ] {
            assert!(place_of(ok).is_ok(), "{ok}");
        }
        assert_eq!(
            place_of("keys/links/plc1/token"),
            Ok(Place::Key("links/plc1/token".into()))
        );
        // ADR 0053: the store's files under `history/v2`; the old format's
        // have a place too, which no restore fills (`history_format`)
        assert_eq!(place_of("history/v2/index.redb"), Ok(Place::HistoryIndex));
        assert_eq!(
            place_of("history/v2/days/2026-11-13.redb"),
            Ok(Place::HistoryDay("2026-11-13.redb".into()))
        );
        assert_eq!(place_of("history/index.redb"), Ok(Place::HistoryOld));
        assert_eq!(
            place_of("history/days/2026-11-13.redb"),
            Ok(Place::HistoryOld)
        );
        for bad in [
            // anything under keys/ that is no key file
            "keys/wyrmd.json5",
            // compiled code is the broker's own (ADR 0086)
            "keys/wasm-cache/key",
            "wasm-cache/key",
            "keys/restore.pending/plan.json",
            "keys/packages/mockpkg/1.0.0/bin/run",
            "keys/links/plc1/data/framework.tree",
            "keys/links/plc1/token/x",
            "keys/links/../token",
            "keys/links/.hidden/token",
            "keys/links/admin/token",
            "keys/pki/broker.key",
            "keys/pki/ca.pem/x",
            // other sections: only what they define
            "control/state/sub/wal",
            "control/nostore/wal",
            "control/../state.key",
            "dataflows/flow.key",
            "dataflows/artifacts",
            "dataflows/artifacts/../../state.key",
            "storage/storage.redb",
            "history/days/../../state.key",
            "history/days/2026-11-13.txt",
            "history/days/a/b.redb",
            "history/v2/days/../../state.key",
            "history/v2/days/2026-11-13.txt",
            "history/v2/x.redb",
            "history/v2/days/a/b.redb",
            "links/plc1/token",
            "links/plc1/data/x",
            "links/../files/x",
            "links/plc1/files",
            "links/plc1/files/a/../../../x",
            "packages/.wasm/files/x.wasm",
            "packages/mockpkg/1.0.0/bin/run",
            "config/wyrmd.json5",
            "other/x",
        ] {
            let e = place_of(bad).expect_err(bad);
            assert_eq!(e.path, bad);
            assert!(e.to_string().contains("no section defines"), "{bad}: {e}");
        }
    }

    /// Findings 1 and 4: the gates of `mode: replace`.
    #[test]
    fn replace_gates_hold_for_every_keys_restore() {
        let differ = vec!["secrets.bin".to_owned()];
        let ca = vec![CA_FILE.to_owned(), "state.key".to_owned()];
        let g = |remote, keys, differ: &[String], export_secrets, passphrase, replace_keys| {
            replace_gates(&Gates {
                remote,
                keys,
                differ,
                export_secrets,
                passphrase,
                replace_keys,
            })
        };
        // a caller from an upstream: never, with or without keys
        let e = g(true, false, &[], true, true, true).unwrap_err();
        assert_eq!(e, GateError::Remote);
        assert!(e.to_string().contains("upstream"), "{e}");
        assert_eq!(g(true, true, &[], true, true, true), Err(GateError::Remote));
        // without keys: no gate for a caller of this site
        assert!(g(false, false, &[], false, false, false).is_ok());
        // keys byte for byte this broker's: still the host's switch and the
        // passphrase, no replace_keys
        let e = g(false, true, &[], false, true, true).unwrap_err();
        assert_eq!(e, GateError::ExportOff);
        assert!(e.to_string().contains("export_secrets"), "{e}");
        let e = g(false, true, &[], true, false, true).unwrap_err();
        assert_eq!(e, GateError::NoPassphrase);
        assert!(e.to_string().contains("passphrase"), "{e}");
        assert!(g(false, true, &[], true, true, false).is_ok());
        // the same CA, another key file: replace_keys, and it is named
        let e = g(false, true, &differ, true, true, false).unwrap_err();
        assert!(matches!(&e, GateError::KeysDiffer { differ: d } if *d == differ));
        let e = e.to_string();
        assert!(
            e.contains("replace_keys") && e.contains("secrets.bin"),
            "{e}"
        );
        assert!(g(false, true, &differ, false, true, true).is_err());
        assert!(g(false, true, &differ, true, false, true).is_err());
        assert!(g(false, true, &differ, true, true, true).is_ok());
        // another CA
        let e = g(false, true, &ca, true, true, false)
            .unwrap_err()
            .to_string();
        assert!(e.contains("another CA"), "{e}");
        assert!(g(false, true, &ca, true, true, true).is_ok());
    }
}
