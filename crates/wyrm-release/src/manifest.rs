//! Release documents, the releases index and the channel file: versions,
//! signatures under the pinned keys, bounds and the index sequence.

use super::*;

/// Is `v` a version name that may be a directory: 1 to 64 of `0-9 A-Z a-z
/// . + -`, starting with a digit.
pub fn check_version(v: &str) -> Result<(), BadVersion> {
    let ok = !v.is_empty()
        && v.len() <= 64
        && v.as_bytes()[0].is_ascii_digit()
        && v.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'+' | b'-'))
        && !v.contains("..");
    if ok {
        Ok(())
    } else {
        Err(BadVersion(v.to_owned()))
    }
}

pub(super) fn core(v: &str) -> Option<Vec<u64>> {
    let v = v.split('+').next().unwrap_or(v);
    let core = v.split('-').next().unwrap_or(v);
    core.split('.').map(|s| s.parse::<u64>().ok()).collect()
}

/// Is `a` a newer version than `b`? Dotted numbers compare as numbers; with
/// the same numbers a release is newer than its pre-release; build metadata
/// does not count. Unlike a package's version, a broker's must be dotted
/// numbers: anything else is never newer.
pub fn newer(a: &str, b: &str) -> bool {
    let (Some(x), Some(y)) = (core(a), core(b)) else {
        return false;
    };
    if x != y {
        return x > y;
    }
    let pre = |v: &str| {
        let v = v.split('+').next().unwrap_or(v);
        v.split_once('-').map(|(_, p)| p.to_owned())
    };
    match (pre(a), pre(b)) {
        (None, Some(_)) => true,
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// One archive of a release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asset {
    /// `wyrmd-<version>-<target>.tar.gz`.
    pub file: String,
    /// Hex, lower case.
    pub sha256: String,
    pub size: u64,
    /// Where it is (`https://`); empty: beside the index.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub url: String,
    /// SHA-256 (hex) of the binary `wyrmd` in the archive: what a host runs
    /// is checked against it before every start, not only at the unpack.
    #[serde(default)]
    pub bin_sha256: String,
}

/// One release of `wyrmd`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    /// [`FORMAT`].
    pub wyrmd_release: u32,
    pub version: String,
    /// `YYYY-MM-DD`.
    #[serde(default)]
    pub date: String,
    /// URL of the release notes.
    #[serde(default)]
    pub notes: String,
    /// The oldest version that may update to this one; empty: any.
    #[serde(default)]
    pub min_from: String,
    /// `State::SCHEMA` of each control-plane store this version writes.
    pub schemas: BTreeMap<String, u32>,
    /// Its [`REPLICATION_PROTOCOL`].
    pub replication: u32,
    /// By target ([`target`]).
    pub targets: BTreeMap<String, Asset>,
}

/// One entry of `releases.json`: a release document exactly as it was
/// signed, and its own signature. Nothing of an entry is used but what
/// that signature covers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexEntry {
    /// The text of `wyrmd-<version>.release.json`.
    pub release: String,
    /// The text of its `.sig` file.
    pub signature: String,
}

/// `releases.json` as it is written: signed as a whole, and every entry
/// signed by itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexFile {
    /// [`FORMAT`].
    pub wyrmd_releases: u32,
    /// Goes up by one with every index that is published: a host refuses
    /// an index older than one it has read (an old, validly signed index
    /// put back would hide a newer release).
    pub sequence: u64,
    /// When it was made (`YYYY-MM-DD`), for people.
    #[serde(default)]
    pub created: String,
    pub releases: Vec<IndexEntry>,
}

/// What `updates.channel` serves: the index and its signature in one file,
/// so a reader never sees one without the other.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Channel {
    /// [`FORMAT`].
    pub wyrmd_channel: u32,
    /// The text of the index ([`IndexFile`]) exactly as it was signed.
    pub index: String,
    /// Its signature ([`sign_index`]).
    pub signature: String,
}

/// A release whose own signature was checked against the pinned keys, with
/// the signed bytes (they are what is passed on, to a standby for one).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signed {
    pub release: Release,
    pub document: Vec<u8>,
    pub signature: String,
}

/// A releases index that was checked ([`read_index`]): its own signature
/// and the signature of every entry.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Index {
    /// 0: an index that was never published (a new one).
    pub sequence: u64,
    pub created: String,
    pub releases: Vec<Signed>,
}

pub(super) fn plain_name(s: &str, max: usize) -> bool {
    !s.is_empty()
        && s.len() <= max
        && !s.starts_with('.')
        && !s.starts_with('-')
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+'))
        && !s.contains("..")
}

/// The same Linux target with the other C library: `aarch64-unknown-linux-musl`
/// ↔ `aarch64-unknown-linux-gnu`, `armv7-unknown-linux-musleabihf` ↔
/// `armv7-unknown-linux-gnueabihf`. Every Linux build of a release is static,
/// so one runs wherever the other does (ADR 0055); `None` for any other target.
pub fn libc_twin(target: &str) -> Option<String> {
    let mut parts = target.split('-');
    let (arch, vendor, os, env) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    if os != "linux" || parts.next().is_some() {
        return None;
    }
    let other = if let Some(abi) = env.strip_prefix("musl") {
        format!("gnu{abi}")
    } else {
        format!("musl{}", env.strip_prefix("gnu")?)
    };
    Some(format!("{arch}-{vendor}-linux-{other}"))
}

/// May a binary built for `built` run as the broker of a host built for `host`:
/// the same target, or its [`libc_twin`].
pub fn same_host(built: &str, host: &str) -> bool {
    built == host || libc_twin(host).as_deref() == Some(built)
}

impl Release {
    /// The archive for a host built for `target`: the one of that target, else
    /// the one of its [`libc_twin`] (a host of a musl build takes the static glibc
    /// build of its architecture and back, ADR 0055).
    pub fn asset_for(&self, target: &str) -> Option<&Asset> {
        self.targets
            .get(target)
            .or_else(|| self.targets.get(&libc_twin(target)?))
    }

    /// The bounds of a release document.
    pub fn check(&self) -> Result<(), ReleaseError> {
        if self.wyrmd_release != FORMAT {
            return Err(ReleaseError::Format {
                what: Document::Release,
                found: self.wyrmd_release,
            });
        }
        check_version(&self.version)?;
        if core(&self.version).is_none() {
            return Err(ReleaseError::NotDotted(self.version.clone()));
        }
        if !self.min_from.is_empty() {
            check_version(&self.min_from)?;
        }
        if self.date.len() > 32 || self.notes.len() > 512 {
            return Err(ReleaseError::TextTooLong);
        }
        if !self.notes.is_empty() && !https_url(&self.notes) {
            return Err(ReleaseError::NotesUrl);
        }
        if self.schemas.len() > 16 || self.schemas.keys().any(|k| !plain_name(k, 32)) {
            return Err(ReleaseError::Schemas);
        }
        if self.targets.is_empty() || self.targets.len() > 64 {
            return Err(ReleaseError::Targets);
        }
        for (t, a) in &self.targets {
            if !plain_name(t, 64) {
                return Err(ReleaseError::TargetName(t.clone()));
            }
            let fault = if !plain_name(&a.file, 128) || !a.file.ends_with(".tar.gz") {
                AssetFault::File(a.file.clone())
            } else if !wyrm_core::hex::is_lower_hex(&a.sha256, 32) {
                AssetFault::Sha256
            } else if !wyrm_core::hex::is_lower_hex(&a.bin_sha256, 32) {
                AssetFault::BinSha256
            } else if a.size == 0 || a.size > MAX_ARCHIVE {
                AssetFault::Size(a.size)
            } else if !a.url.is_empty() && (!https_url(&a.url) || a.url.len() > 1024) {
                AssetFault::Url
            } else {
                continue;
            };
            return Err(ReleaseError::Asset {
                target: t.clone(),
                fault,
            });
        }
        Ok(())
    }

    /// May a broker that is `me` update to this release? Its archive for
    /// `me.target`, or why not: no build for the host, a version that is not
    /// newer (an update never goes down), a version too old to start from,
    /// or a release that writes an older SCHEMA than the stores have.
    pub fn compatible(&self, me: &Identity) -> Result<&Asset, Incompatible> {
        let version = || self.version.clone();
        let asset = self
            .asset_for(&me.target)
            .ok_or_else(|| Incompatible::NoBuild {
                version: version(),
                target: me.target.clone(),
                has: self.targets.keys().cloned().collect::<Vec<_>>().join(", "),
            })?;
        if !newer(&self.version, &me.version) {
            return Err(Incompatible::NotNewer {
                version: version(),
                running: me.version.clone(),
            });
        }
        // a store this version does not know could not be put back by its
        // guard: such a release is installed by hand
        if let Some(unknown) = self
            .schemas
            .keys()
            .chain(me.schemas.keys())
            .find(|k| ControlStore::from_name(k).is_none())
        {
            return Err(Incompatible::UnknownStore {
                version: version(),
                store: unknown.clone(),
            });
        }
        if !self.min_from.is_empty() && newer(&self.min_from, &me.version) {
            return Err(Incompatible::TooOld {
                version: version(),
                min_from: self.min_from.clone(),
                running: me.version.clone(),
            });
        }
        for (store, have) in &me.schemas {
            match self.schemas.get(store) {
                Some(n) if n >= have => {}
                Some(n) => {
                    return Err(Incompatible::OlderSchema {
                        version: version(),
                        store: store.clone(),
                        writes: *n,
                        have: *have,
                    })
                }
                None => {
                    return Err(Incompatible::SchemaNotNamed {
                        version: version(),
                        store: store.clone(),
                    })
                }
            }
        }
        Ok(asset)
    }

    /// The stores whose SCHEMA this release moves from `me`'s: a rollback
    /// then restores the control plane from the pre-update backup.
    pub fn moves(&self, me: &Identity) -> Vec<String> {
        moved(&me.schemas, &self.schemas)
    }
}

/// The stores whose SCHEMA differs between `from` and `to`.
pub fn moved(from: &BTreeMap<String, u32>, to: &BTreeMap<String, u32>) -> Vec<String> {
    let mut names: Vec<String> = from
        .iter()
        .filter(|(k, v)| to.get(*k) != Some(*v))
        .map(|(k, _)| k.clone())
        .collect();
    names.extend(to.keys().filter(|k| !from.contains_key(*k)).cloned());
    names
}

/// The keys a broker trusts for releases: the built-in ones and `extra`
/// (hex public keys of `updates.keys`).
pub fn pinned_keys(extra: &[String]) -> Result<Vec<VerifyingKey>, ReleaseError> {
    RELEASE_KEYS
        .iter()
        .map(|k| (*k).to_owned())
        .chain(extra.iter().cloned())
        .map(|k| {
            let raw = hex::decode(k.trim()).map_err(ReleaseError::KeyNotHex)?;
            let raw: [u8; 32] = raw
                .try_into()
                .map_err(|b: Vec<u8>| ReleaseError::KeyLength(b.len()))?;
            VerifyingKey::from_bytes(&raw).map_err(ReleaseError::KeyNotEd25519)
        })
        .collect()
}

fn signed_message(domain: &[u8], bytes: &[u8]) -> Vec<u8> {
    let mut m = Vec::with_capacity(domain.len() + bytes.len());
    m.extend_from_slice(domain);
    m.extend_from_slice(bytes);
    m
}

/// Does one line of `signature` (hex Ed25519 signatures, one a line) sign
/// `bytes` under `domain` with one of `keys`?
pub(super) fn verify(
    domain: &[u8],
    bytes: &[u8],
    signature: &str,
    keys: &[VerifyingKey],
) -> Result<(), ReleaseError> {
    if keys.is_empty() {
        return Err(ReleaseError::NoPinnedKey);
    }
    let msg = signed_message(domain, bytes);
    let sigs: Vec<Signature> = signature
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(8)
        .filter_map(|l| {
            let raw: [u8; 64] = hex::decode(l).ok()?.try_into().ok()?;
            Some(Signature::from_bytes(&raw))
        })
        .collect();
    if sigs.is_empty() {
        return Err(ReleaseError::NoSignature);
    }
    let good = sigs
        .iter()
        .any(|s| keys.iter().any(|k| k.verify_strict(&msg, s).is_ok()));
    if good {
        Ok(())
    } else {
        Err(ReleaseError::NotSigned)
    }
}

/// Sign a release document (hex, one line).
pub fn sign_release(bytes: &[u8], key: &SigningKey) -> String {
    hex::encode(key.sign(&signed_message(DOMAIN_RELEASE, bytes)).to_bytes())
}

/// Sign an index (hex, one line).
pub fn sign_index(bytes: &[u8], key: &SigningKey) -> String {
    hex::encode(key.sign(&signed_message(DOMAIN_INDEX, bytes)).to_bytes())
}

/// What is signed of the index of a links release. The index itself is an array that brokers
/// of any version read, so its order and its date are here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinksStatement {
    /// [`FORMAT`].
    pub wyrm_links_index: u32,
    /// Higher with every index that is signed: a host takes none below one it has read.
    pub sequence: u64,
    /// When it was signed (`YYYY-MM-DD`), for people.
    #[serde(default)]
    pub created: String,
    /// SHA-256 (hex) of the bytes of the index.
    pub sha256: String,
    /// The tag of the links release it belongs to (`links-v…`); empty for an index of no
    /// release, as a mirror's.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tag: String,
}

/// The file beside the index (`links-index.json.sig`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinksSignature {
    /// The text of the [`LinksStatement`] exactly as it was signed.
    pub statement: String,
    /// Hex Ed25519 signatures of that text, one a line.
    pub signature: String,
}

/// Largest file with the signature of a links index.
pub const MAX_LINKS_SIGNATURE: usize = 4096;

/// The signature file of the links index `bytes` of release `tag`.
pub fn sign_links_index(
    bytes: &[u8],
    sequence: u64,
    created: &str,
    tag: &str,
    key: &SigningKey,
) -> Result<Vec<u8>, ReleaseError> {
    let statement = serde_json::to_string(&LinksStatement {
        wyrm_links_index: FORMAT,
        sequence,
        created: created.to_owned(),
        sha256: wyrm_core::hex::sha256_hex(bytes),
        tag: tag.to_owned(),
    })
    .map_err(ReleaseError::Encode)?;
    let signature = hex::encode(
        key.sign(&signed_message(DOMAIN_LINKS, statement.as_bytes()))
            .to_bytes(),
    );
    serde_json::to_vec(&LinksSignature {
        statement,
        signature,
    })
    .map_err(ReleaseError::Encode)
}

/// What one of `keys` signed of the links index `bytes`; `file` is the file beside it. The
/// caller parses these same bytes, and takes the sequence with [`note_links`].
pub fn check_links_index(
    bytes: &[u8],
    file: &[u8],
    keys: &[VerifyingKey],
) -> Result<LinksStatement, ReleaseError> {
    let what = Document::LinksSignature;
    let json = |source| ReleaseError::Json { what, source };
    if file.len() > MAX_LINKS_SIGNATURE {
        return Err(ReleaseError::TooLarge {
            what,
            max: MAX_LINKS_SIGNATURE,
        });
    }
    let file: LinksSignature = serde_json::from_slice(file).map_err(json)?;
    verify(
        DOMAIN_LINKS,
        file.statement.as_bytes(),
        &file.signature,
        keys,
    )?;
    let said: LinksStatement = serde_json::from_str(&file.statement).map_err(json)?;
    if said.wyrm_links_index != FORMAT {
        return Err(ReleaseError::Format {
            what,
            found: said.wyrm_links_index,
        });
    }
    if said.sequence == 0 || said.created.len() > 32 {
        return Err(ReleaseError::IndexHeader);
    }
    if said.sha256 != wyrm_core::hex::sha256_hex(bytes) {
        return Err(ReleaseError::OtherLinksIndex);
    }
    Ok(said)
}

/// A release document: the signature first, then its bounds.
pub fn read_release(
    bytes: &[u8],
    signature: &str,
    keys: &[VerifyingKey],
) -> Result<Release, ReleaseError> {
    if bytes.len() > MAX_RELEASE {
        return Err(ReleaseError::TooLarge {
            what: Document::Release,
            max: MAX_RELEASE,
        });
    }
    verify(DOMAIN_RELEASE, bytes, signature, keys)?;
    let r: Release = serde_json::from_slice(bytes).map_err(|source| ReleaseError::Json {
        what: Document::Release,
        source,
    })?;
    r.check()?;
    Ok(r)
}

/// Most releases in an index.
pub const MAX_RELEASES: usize = 256;

/// An index: its own signature first, then the signature and the bounds of
/// every entry. An entry whose own signature does not verify refuses the
/// whole index: no release is trusted because the list around it is signed.
pub fn read_index(
    bytes: &[u8],
    signature: &str,
    keys: &[VerifyingKey],
) -> Result<Index, ReleaseError> {
    if bytes.len() > MAX_RELEASE * 4 {
        return Err(ReleaseError::TooLarge {
            what: Document::Index,
            max: MAX_RELEASE * 4,
        });
    }
    verify(DOMAIN_INDEX, bytes, signature, keys)?;
    let file: IndexFile = serde_json::from_slice(bytes).map_err(|source| ReleaseError::Json {
        what: Document::Index,
        source,
    })?;
    if file.wyrmd_releases != FORMAT {
        return Err(ReleaseError::Format {
            what: Document::Index,
            found: file.wyrmd_releases,
        });
    }
    if file.releases.len() > MAX_RELEASES {
        return Err(ReleaseError::TooManyReleases);
    }
    if file.sequence == 0 || file.created.len() > 32 {
        return Err(ReleaseError::IndexHeader);
    }
    let mut out = Index {
        sequence: file.sequence,
        created: file.created,
        releases: Vec::new(),
    };
    for e in file.releases {
        let release = read_release(e.release.as_bytes(), &e.signature, keys)
            .map_err(|why| ReleaseError::Entry(Box::new(why)))?;
        if out.get(&release.version).is_some() {
            return Err(ReleaseError::Twice(release.version));
        }
        out.releases.push(Signed {
            release,
            document: e.release.into_bytes(),
            signature: e.signature,
        });
    }
    Ok(out)
}

impl Index {
    /// The newest release with a build for `target`.
    pub fn latest(&self, target: &str) -> Option<&Signed> {
        self.releases
            .iter()
            .filter(|s| s.release.asset_for(target).is_some())
            .fold(None, |best: Option<&Signed>, s| match best {
                Some(b) if !newer(&s.release.version, &b.release.version) => Some(b),
                _ => Some(s),
            })
    }

    pub fn get(&self, version: &str) -> Option<&Signed> {
        self.releases.iter().find(|s| s.release.version == version)
    }

    /// The index with the release document `document` added (a release of
    /// the same version is replaced): the document must carry its own good
    /// signature. The sequence goes up by one. The result is to be signed
    /// as a whole ([`sign_index`]).
    pub fn with(
        mut self,
        document: &[u8],
        signature: &str,
        keys: &[VerifyingKey],
        created: &str,
    ) -> Result<Self, ReleaseError> {
        let release = read_release(document, signature, keys)?;
        self.sequence = self
            .sequence
            .checked_add(1)
            .ok_or(ReleaseError::SequenceUsedUp)?;
        created.clone_into(&mut self.created);
        self.releases
            .retain(|s| s.release.version != release.version);
        if self.releases.len() >= MAX_RELEASES {
            return Err(ReleaseError::TooManyReleases);
        }
        self.releases.push(Signed {
            release,
            document: document.to_vec(),
            signature: signature.trim().to_owned(),
        });
        Ok(self)
    }

    /// As it is written to `releases.json`.
    pub fn to_file(&self) -> Result<IndexFile, ReleaseError> {
        let releases = self
            .releases
            .iter()
            .map(|s| {
                Ok(IndexEntry {
                    release: String::from_utf8(s.document.clone())
                        .map_err(|e| ReleaseError::DocumentNotText(e.utf8_error()))?,
                    signature: s.signature.clone(),
                })
            })
            .collect::<Result<Vec<_>, ReleaseError>>()?;
        Ok(IndexFile {
            wyrmd_releases: FORMAT,
            sequence: self.sequence,
            created: self.created.clone(),
            releases,
        })
    }
}

/// The channel file of an index and its signature.
pub fn bundle(index: &[u8], signature: &str) -> Result<Vec<u8>, ReleaseError> {
    let c = Channel {
        wyrmd_channel: FORMAT,
        index: String::from_utf8(index.to_vec())
            .map_err(|e| ReleaseError::IndexNotText(e.utf8_error()))?,
        signature: signature.trim().to_owned(),
    };
    serde_json::to_vec(&c).map_err(ReleaseError::Encode)
}

/// Largest channel file (the index as a JSON string, and its signature).
pub const MAX_CHANNEL: usize = MAX_RELEASE * 10;

/// A channel file: the index in it, checked as [`read_index`] checks it.
pub fn read_channel(bytes: &[u8], keys: &[VerifyingKey]) -> Result<Index, ReleaseError> {
    if bytes.len() > MAX_CHANNEL {
        return Err(ReleaseError::TooLarge {
            what: Document::Channel,
            max: MAX_CHANNEL,
        });
    }
    let c: Channel = serde_json::from_slice(bytes).map_err(|source| ReleaseError::Json {
        what: Document::Channel,
        source,
    })?;
    if c.wyrmd_channel != FORMAT {
        return Err(ReleaseError::Format {
            what: Document::Channel,
            found: c.wyrmd_channel,
        });
    }
    read_index(c.index.as_bytes(), &c.signature, keys)
}

/// The highest index sequence this host has read (`data_dir/update.seen`).
///
/// Only a host that has no such file starts at 0. A file that is there and
/// cannot be told (not readable, not a plain file, over [`MAX_SEEN`] bytes,
/// not a `u64`) is an error: taken for 0, it would let any old index in.
pub fn seen_sequence(data_dir: &Path) -> Result<u64, ReleaseError> {
    seen_in(data_dir.join(SEEN_FILE))
}

/// The sequence in the file at `path`, as [`seen_sequence`] says.
fn seen_in(path: PathBuf) -> Result<u64, ReleaseError> {
    match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        // anything else is said by the read below
        Err(_) | Ok(_) => {}
    }
    let bytes = read_plain_file(&path, MAX_SEEN).map_err(ReleaseError::SeenNotRead)?;
    let text = match std::str::from_utf8(&bytes) {
        Ok(t) => t,
        Err(source) => return Err(ReleaseError::SeenNotText { path, source }),
    };
    text.trim()
        .parse()
        .map_err(|source| ReleaseError::SeenNotNumber { path, source })
}

/// Largest `update.seen`: a `u64` in decimal has 20 digits.
const MAX_SEEN: u64 = 32;

/// The sequence another host of this site has read (the active's, on its standby; the one
/// a backup of the broker carries): this host's is raised to it, never lowered.
pub fn raise_seen(data_dir: &Path, sequence: u64) -> Result<(), ReleaseError> {
    if sequence > seen_sequence(data_dir)? {
        note_sequence(data_dir, sequence)?;
    }
    Ok(())
}

/// Take the index of sequence `sequence`: refused when this host has read
/// a later one, or when what it has read cannot be told
/// ([`seen_sequence`]); remembered when it is later than all before.
pub fn note_sequence(data_dir: &Path, sequence: u64) -> Result<(), ReleaseError> {
    let seen = seen_sequence(data_dir)?;
    if sequence < seen {
        return Err(ReleaseError::SequenceWentBack { sequence, seen });
    }
    if sequence > seen {
        write_seen(data_dir, SEEN_FILE, sequence)?;
    }
    Ok(())
}

fn write_seen(data_dir: &Path, file: &str, sequence: u64) -> Result<(), ReleaseError> {
    let path = data_dir.join(file);
    wyrm_secret::secret::write_private(&path, sequence.to_string().as_bytes())
        .map_err(|e| io(&path, e))?;
    // the rename is not on disk before its directory is: without this a
    // power loss brings the older number back
    sync_dir(data_dir)?;
    Ok(())
}

/// The highest sequence of a links index this host has read, as [`seen_sequence`] says that
/// of the releases index.
pub fn links_seen(data_dir: &Path) -> Result<u64, ReleaseError> {
    seen_in(data_dir.join(LINKS_SEEN_FILE))
}

/// [`raise_seen`] of the links index.
pub fn raise_links_seen(data_dir: &Path, sequence: u64) -> Result<(), ReleaseError> {
    if sequence > links_seen(data_dir)? {
        note_links(data_dir, sequence)?;
    }
    Ok(())
}

/// Take the links index of sequence `sequence`, as [`note_sequence`] takes a releases index:
/// the highest one read is in a file of its own ([`LINKS_SEEN_FILE`]).
pub fn note_links(data_dir: &Path, sequence: u64) -> Result<(), ReleaseError> {
    let seen = links_seen(data_dir)?;
    if sequence < seen {
        return Err(ReleaseError::LinksWentBack { sequence, seen });
    }
    if sequence > seen {
        write_seen(data_dir, LINKS_SEEN_FILE, sequence)?;
    }
    Ok(())
}
