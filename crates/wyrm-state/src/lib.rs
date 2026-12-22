//! Control-plane state of the broker (ADR 0003): an append-only WAL of
//! operations plus a snapshot cache.
//!
//! ```text
//! <dir>/wal.<first_lsn>.wyw       records: len u32 | crc32c u32 | hmac [32] | cbor(op)
//! <dir>/snapshot.<lsn>.wys        "WYS1" | schema u32 | lsn u64 | chain [32] | len u64 | postcard(state) | crc32c u32 | hmac [32]
//! <dir>/CURRENT                   name of the newest valid snapshot
//! ```
//!
//! * `hmac_n = HMAC-SHA256(key, hmac_{n-1} || lsn_le || cbor(op))`, starting
//!   from 32 zero bytes: removing, reordering or editing a record breaks the chain.
//! * A record cut off at the end of the last segment (power loss) is dropped
//!   and the file truncated. A CRC-valid record with a wrong HMAC is tampering.
//! * Every append is `fsync`ed before it is answered: [`Store::apply`] one record per
//!   `fsync`, [`Store::apply_batch`] several records under one (group commit; the bytes
//!   on disk are the same). The WAL is the source of truth and is never
//!   deleted; the snapshot is only a cache. A snapshot with another
//!   [`State::SCHEMA`] is ignored and the state is rebuilt from the WAL.

#![forbid(unsafe_code)]

pub mod replicate;

use hmac::{Hmac, Mac};
use serde::{de::DeserializeOwned, Serialize};
use sha2::Sha256;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use tracing::{info, warn};

const MAGIC: &[u8; 4] = b"WYS1";
const HEADER: usize = 4 + 4 + 32; // len, crc, hmac
/// Snapshot after this many WAL records (wiki: N = 1000).
pub const SNAPSHOT_EVERY: usize = 1000;
/// Upper bound on one record; larger is corruption, not data.
const MAX_RECORD: usize = 16 << 20;
/// Most records [`Store::apply_batch`] writes under one `fsync`; a longer slice is
/// written as several batches. Also the most records an anchor may announce.
pub const MAX_BATCH: usize = 1024;

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, thiserror::Error)]
pub enum StateError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("WAL record {lsn} in {file}: HMAC chain broken (tampered or wrong key)")]
    Tampered { lsn: u64, file: String },
    #[error("WAL {file} corrupt at offset {offset}: {why}")]
    Corrupt {
        file: String,
        offset: u64,
        why: String,
    },
    #[error("operation rejected: {0}")]
    Rejected(String),
    #[error("codec: {0}")]
    Codec(String),
    #[error("{0} is in use by another process")]
    InUse(String),
    #[error("anchor {anchor}: {why} (WAL truncated or replaced?)")]
    Anchor { anchor: String, why: String },
    #[error("the store takes no more writes until it is opened again: {0}")]
    Broken(String),
}

pub type Result<T, E = StateError> = core::result::Result<T, E>;

/// A state machine whose operations go through the WAL.
pub trait State: Clone + Default + Serialize + DeserializeOwned {
    /// Snapshot layout version; a mismatch rebuilds the state from the WAL.
    const SCHEMA: u32;
    type Op: minicbor::Encode<()> + for<'b> minicbor::Decode<'b, ()>;
    /// Validate and apply. `Err` leaves `self` unchanged in the store (the
    /// store applies to a clone first).
    fn apply(&mut self, op: &Self::Op) -> Result<(), String>;
}

pub struct Store<S: State> {
    dir: PathBuf,
    key: Vec<u8>,
    state: S,
    lsn: u64,
    chain: [u8; 32],
    wal: File,
    /// Exclusive lock on `dir/LOCK` for the life of the store: one writer
    /// per WAL (a second process would interleave records).
    _lock: File,
    /// Head record (`<lsn> <hex mac>`) kept outside the store directory.
    anchor: Option<PathBuf>,
    /// The last anchor write failed: no new record until it succeeds.
    anchor_stale: bool,
    /// The anchor file is known to hold the plain head: the last write of it
    /// was one and it ended. Cleared when any write of it begins.
    anchor_plain: bool,
    since_snapshot: usize,
    snapshot_every: usize,
    /// A write to the WAL failed and what the file holds is not known to be what
    /// it held before: every later write is refused ([`StateError::Broken`]). A
    /// new open reads the file and drops what was torn.
    broken: Option<String>,
    /// Set by tests only (`with_probe`, feature `testkit`).
    probe: Option<Probe>,
}

/// The steps of an append, in their order. A test's probe (feature `testkit`) is
/// asked before each one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// The anchor announces a batch of two or more.
    Announce,
    /// The records go into the WAL.
    Write,
    /// The WAL is synced.
    Sync,
    /// After a failed write: the WAL is cut back to its length before it.
    Cut,
    /// The anchor moves to the new head.
    Anchor,
}

/// What a probe makes of a step.
#[derive(Debug)]
pub enum Fault {
    /// The step fails with this error and does nothing.
    Fail(std::io::Error),
    /// [`Step::Write`] only: half of the bytes are written, then this error.
    Torn(std::io::Error),
}

/// Asked before each [`Step`] of an append: `Err` makes the step fail. It may
/// also look at the files as they are at that moment (a kill there leaves them).
pub type Probe = Box<dyn FnMut(Step) -> core::result::Result<(), Fault> + Send>;

/// A new HMAC-SHA-256 with `key`.
fn hmac(key: &[u8]) -> HmacSha256 {
    wyrm_core::mac::hmac_sha256(key)
}

/// The `N` bytes at `at`, or `None` past the end of `b`.
fn bytes_at<const N: usize>(b: &[u8], at: usize) -> Option<[u8; N]> {
    b.get(at..at.checked_add(N)?)?.try_into().ok()
}

fn mac(key: &[u8], prev: &[u8; 32], lsn: u64, payload: &[u8]) -> [u8; 32] {
    let mut m = hmac(key);
    m.update(prev);
    m.update(&lsn.to_le_bytes());
    m.update(payload);
    m.finalize().into_bytes().into()
}

fn segment_name(first_lsn: u64) -> String {
    format!("wal.{first_lsn:020}.wyw")
}

fn snapshot_name(lsn: u64) -> String {
    format!("snapshot.{lsn:020}.wys")
}

/// `fsync` the directory so new or renamed entries survive power loss.
fn sync_dir(dir: &Path) -> Result<()> {
    #[cfg(unix)]
    File::open(dir)?.sync_all()?;
    let _ = dir;
    Ok(())
}

/// The first LSN in the name of a WAL segment (`wal.<first_lsn>.wyw`); `None`
/// for any other file name. A store reads the files this names and no other
/// for its records.
pub fn segment_first_lsn(name: &str) -> Option<u64> {
    name.strip_prefix("wal.")?
        .strip_suffix(".wyw")?
        .parse()
        .ok()
}

fn segments(dir: &Path) -> Result<Vec<(u64, PathBuf)>> {
    let mut out = Vec::new();
    for e in fs::read_dir(dir)? {
        let p = e?.path();
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        if let Some(first) = segment_first_lsn(name) {
            out.push((first, p));
        }
    }
    out.sort();
    Ok(out)
}

/// An anchor file: `<lsn> <hex mac>`, and ` +<n>` while a batch of `n` records is
/// being written after that head ([`Store::apply_batch`]).
struct Anchor<'a> {
    lsn: u64,
    mac_hex: &'a str,
    /// Records announced after `lsn`: 0 outside a batch.
    pending: u64,
}

impl<'a> Anchor<'a> {
    fn parse(text: &'a str) -> Option<Self> {
        let mut it = text.split_whitespace();
        let lsn = it.next()?.parse().ok()?;
        let mac_hex = it.next().unwrap_or_default();
        let pending = match it.next() {
            None => 0,
            Some(p) => p.strip_prefix('+')?.parse().ok()?,
        };
        Some(Self {
            lsn,
            mac_hex,
            pending,
        })
    }

    /// How many records the WAL may hold after the anchor's head: one (a crash
    /// between the WAL write and the anchor write), or the batch the anchor
    /// announced (a crash while that batch was written: any prefix of it may be
    /// on disk, and none of it was answered).
    fn may_follow(&self) -> u64 {
        self.pending.min(MAX_BATCH as u64).max(1)
    }
}

/// `e` again, for every caller of a batch that failed as a whole (an I/O error is
/// not `Clone`).
fn again(e: &StateError) -> StateError {
    match e {
        StateError::Io(io) => StateError::Io(std::io::Error::new(io.kind(), io.to_string())),
        StateError::Broken(why) => StateError::Broken(why.clone()),
        other => StateError::Io(std::io::Error::other(other.to_string())),
    }
}

/// The payload of the record of `op`. One over [`MAX_RECORD`] is refused: a store with such a
/// record does not open.
fn payload_of<Op: minicbor::Encode<()>>(op: &Op) -> Result<Vec<u8>> {
    let p = minicbor::to_vec(op).map_err(|e| StateError::Codec(e.to_string()))?;
    if p.len() > MAX_RECORD {
        return Err(StateError::Codec(format!(
            "a record of {} bytes is over the limit",
            p.len()
        )));
    }
    Ok(p)
}

/// One WAL record: `len | crc32c | hmac | payload`.
fn frame(out: &mut Vec<u8>, payload: &[u8], m: &[u8; 32]) {
    out.reserve(HEADER + payload.len());
    out.extend((payload.len() as u32).to_le_bytes());
    out.extend(crc32c::crc32c(payload).to_le_bytes());
    out.extend(m);
    out.extend(payload);
}

impl<S: State> Store<S> {
    /// Open (or create) the store in `dir` with the HMAC `key`.
    pub fn open(dir: impl AsRef<Path>, key: &[u8]) -> Result<Self> {
        let dir = dir.as_ref().to_path_buf();
        fs::create_dir_all(&dir)?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(dir.join("LOCK"))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => {
                return Err(StateError::InUse(dir.display().to_string()))
            }
            Err(std::fs::TryLockError::Error(e)) => return Err(e.into()),
        }
        let (mut state, mut lsn, mut chain) = Self::load_snapshot(&dir, key).unwrap_or_default();
        let snap_lsn = lsn;
        let segs = segments(&dir)?;
        let last_idx = segs.len().checked_sub(1);
        let mut replayed = 0usize;
        // All segments are read: the chain is verified from the first record.
        let mut prev = [0u8; 32];
        for (i, (_, path)) in segs.iter().enumerate() {
            let is_last = Some(i) == last_idx;
            Self::replay(
                path,
                key,
                is_last,
                &mut prev,
                &mut |rec_lsn, rec_mac, op| {
                    // Records up to the snapshot are only chain-checked.
                    if rec_lsn <= snap_lsn {
                        if rec_lsn == snap_lsn && rec_mac != chain {
                            return Err(format!("chain at snapshot lsn {snap_lsn} does not match"));
                        }
                        return Ok(());
                    }
                    if rec_lsn != lsn + 1 {
                        return Err(format!("expected lsn {}, found {rec_lsn}", lsn + 1));
                    }
                    state
                        .apply(&op)
                        .map_err(|e| format!("replay of lsn {rec_lsn} rejected: {e}"))?;
                    lsn = rec_lsn;
                    chain = rec_mac;
                    replayed += 1;
                    Ok(())
                },
            )?;
        }
        // Continue the last segment, or start the first one.
        let path = match segs.last() {
            Some((_, p)) => p.clone(),
            None => {
                let p = dir.join(segment_name(1));
                File::create(&p)?;
                sync_dir(&dir)?;
                p
            }
        };
        let wal = OpenOptions::new().append(true).open(&path)?;
        info!(dir = %dir.display(), lsn, replayed, "state opened");
        Ok(Self {
            dir,
            key: key.to_vec(),
            state,
            lsn,
            chain,
            wal,
            _lock: lock,
            anchor: None,
            anchor_stale: false,
            anchor_plain: false,
            since_snapshot: replayed,
            snapshot_every: SNAPSHOT_EVERY,
            broken: None,
            probe: None,
        })
    }

    /// Keep the head (LSN and chain MAC) in `path`, on another medium than
    /// the store. The HMAC chain finds edited records but not records cut
    /// from the end; the anchor does. On open: an anchor ahead of the WAL,
    /// or the same LSN with another MAC, is an error; an anchor one record
    /// behind (crash between the WAL write and the anchor write) is accepted,
    /// and so is an anchor that announced a batch (`+<n>`) with at most `n`
    /// records after it (crash while [`Store::apply_batch`] wrote them).
    pub fn with_anchor(mut self, path: impl Into<PathBuf>) -> Result<Self> {
        let path = path.into();
        let bad = |why: String| StateError::Anchor {
            anchor: path.display().to_string(),
            why,
        };
        match fs::read_to_string(&path) {
            // A store with records and no anchor: the anchor may have been
            // deleted together with a cut. Only `init_anchor` creates one.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && self.lsn > 0 => {
                return Err(bad(format!(
                    "missing, but the WAL has {} records (create it with init_anchor)",
                    self.lsn
                )));
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
            Ok(text) => {
                let a = Anchor::parse(&text).ok_or_else(|| bad("unreadable".into()))?;
                let lsn = a.lsn;
                if lsn > self.lsn {
                    return Err(bad(format!(
                        "anchor is at lsn {lsn}, the WAL ends at {}",
                        self.lsn
                    )));
                }
                if lsn == self.lsn && a.mac_hex != wyrm_core::hex::encode(self.chain) {
                    return Err(bad(format!("chain at lsn {lsn} differs")));
                }
                if self.lsn - lsn > a.may_follow() {
                    return Err(bad(format!(
                        "anchor is at lsn {lsn}, {} records behind the WAL",
                        self.lsn - lsn
                    )));
                }
            }
        }
        self.anchor = Some(path);
        self.write_anchor()?;
        Ok(self)
    }

    /// Create or replace the anchor with the current head: an explicit
    /// operator step for an existing store (e.g. `wyrmd init-anchors`).
    pub fn init_anchor(mut self, path: impl Into<PathBuf>) -> Result<Self> {
        self.anchor = Some(path.into());
        self.write_anchor()?;
        Ok(self)
    }

    fn write_anchor(&mut self) -> Result<()> {
        self.write_anchor_before(0)
    }

    /// Test hook: ask `probe` before every step of an append.
    #[cfg(feature = "testkit")]
    pub fn with_probe(mut self, probe: Probe) -> Self {
        self.probe = Some(probe);
        self
    }

    /// What the probe makes of `step` (no probe: nothing).
    fn fault(&mut self, step: Step) -> Option<Fault> {
        self.probe.as_mut().and_then(|p| p(step).err())
    }

    /// `Err` once a write left the WAL in a state this store does not know.
    fn usable(&self) -> Result<()> {
        match &self.broken {
            Some(why) => Err(StateError::Broken(why.clone())),
            None => Ok(()),
        }
    }

    /// Write `buf` to the WAL and sync it; `Err((error, the sync failed))`.
    fn write_synced(&mut self, buf: &[u8]) -> core::result::Result<(), (std::io::Error, bool)> {
        match self.fault(Step::Write) {
            Some(Fault::Fail(e)) => return Err((e, false)),
            Some(Fault::Torn(e)) => {
                let half = buf.get(..buf.len() / 2).unwrap_or(buf);
                if let Err(w) = self.wal.write_all(half) {
                    return Err((w, false));
                }
                return Err((e, false));
            }
            None => {}
        }
        self.wal.write_all(buf).map_err(|e| (e, false))?;
        if let Some(Fault::Fail(e) | Fault::Torn(e)) = self.fault(Step::Sync) {
            return Err((e, true));
        }
        self.wal.sync_data().map_err(|e| (e, true))
    }

    /// Append whole records to the WAL, durably. `Ok(())`: they are on disk.
    ///
    /// On a failure nothing of `buf` may stay behind where a later record would
    /// follow it (a start would read that as a broken chain): the file is cut
    /// back to the length it had. When the write failed and the cut is on disk,
    /// the store goes on. When the cut failed, or when it was the `fsync` that
    /// failed (what the disk holds is then not known), the store takes no more
    /// writes ([`StateError::Broken`]) until it is opened again.
    fn append(&mut self, buf: &[u8]) -> Result<()> {
        let before = self.wal.metadata()?.len();
        let Err((e, in_sync)) = self.write_synced(buf) else {
            return Ok(());
        };
        let cut = match self.fault(Step::Cut) {
            Some(Fault::Fail(c) | Fault::Torn(c)) => Err(c),
            None => self.wal.set_len(before).and_then(|()| self.wal.sync_data()),
        };
        match cut {
            Ok(()) if !in_sync => {}
            Ok(()) => {
                self.broken = Some(format!("an fsync of the WAL failed: {e}"));
            }
            Err(c) => {
                self.broken = Some(format!(
                    "a write to the WAL failed ({e}) and its bytes could not be cut back ({c})"
                ));
            }
        }
        if let Some(why) = &self.broken {
            tracing::error!(dir = %self.dir.display(), "{why}; the store takes no more writes");
        }
        Err(e.into())
    }

    /// The head as it is, and `pending` records announced after it (0 = none).
    fn write_anchor_before(&mut self, pending: usize) -> Result<()> {
        if self.anchor.is_none() {
            return Ok(());
        }
        let step = if pending > 0 {
            Step::Announce
        } else {
            Step::Anchor
        };
        if let Some(Fault::Fail(e) | Fault::Torn(e)) = self.fault(step) {
            return Err(e.into());
        }
        let Some(path) = &self.anchor else {
            return Ok(());
        };
        self.anchor_plain = false;
        let tmp = path.with_extension("tmp");
        let mut f = File::create(&tmp)?;
        let mut line = format!("{} {}", self.lsn, wyrm_core::hex::encode(self.chain));
        if pending > 0 {
            line.push_str(&format!(" +{pending}"));
        }
        line.push('\n');
        f.write_all(line.as_bytes())?;
        f.sync_all()?;
        fs::rename(&tmp, path)?;
        if let Some(dir) = path.parent() {
            sync_dir(dir)?;
        }
        self.anchor_plain = pending == 0;
        Ok(())
    }

    /// See that the anchor holds the plain head (`<lsn> <mac>`, no batch
    /// announced), when the store has one, and write it when that is not
    /// known (a write of it failed, or a batch announced in it was not
    /// followed by the plain head). `Ok`: every version, with or without
    /// batches, opens the store with it. `Err` when it must be written and the
    /// store takes no more writes ([`StateError::Broken`]), or the write fails;
    /// the anchor is then what the last write left.
    pub fn settle_anchor(&mut self) -> Result<()> {
        if self.anchor.is_none() || self.anchor_plain {
            return Ok(());
        }
        self.usable()?;
        self.write_anchor()?;
        self.anchor_stale = false;
        Ok(())
    }

    /// Test hook: snapshot more often.
    pub fn with_snapshot_every(mut self, n: usize) -> Self {
        self.snapshot_every = n.max(1);
        self
    }

    pub fn state(&self) -> &S {
        &self.state
    }

    /// LSN of the last applied operation (0 = empty).
    pub fn lsn(&self) -> u64 {
        self.lsn
    }

    /// Validate `op` on a copy, append it durably, then make it current.
    pub fn apply(&mut self, op: S::Op) -> Result<u64> {
        self.usable()?;
        if self.anchor_stale {
            // Catch up first; while the anchor cannot be written, refuse.
            self.write_anchor()?;
            self.anchor_stale = false;
        }
        let mut next = self.state.clone();
        next.apply(&op).map_err(StateError::Rejected)?;
        let payload = payload_of(&op)?;
        let lsn = self.lsn + 1;
        let m = mac(&self.key, &self.chain, lsn, &payload);
        let mut rec = Vec::new();
        frame(&mut rec, &payload, &m);
        self.append(&rec)?;
        self.state = next;
        self.lsn = lsn;
        self.chain = m;
        if let Err(e) = self.write_anchor() {
            // The record is durable (the anchor is one behind, which open
            // tolerates), but nothing more is written until it catches up.
            self.anchor_stale = true;
            return Err(e);
        }
        self.since_snapshot += 1;
        if self.since_snapshot >= self.snapshot_every {
            if let Err(e) = self.snapshot() {
                warn!("snapshot failed (WAL still holds the truth): {e}");
            }
        }
        Ok(lsn)
    }

    /// Group commit: validate every op of `ops` in order, append the accepted ones
    /// with one write and one `fsync`, then make them current. One answer per op,
    /// in the order of `ops`: its LSN, or why it was not written.
    ///
    /// * The records are those [`Store::apply`] would write one by one: the same
    ///   bytes, the same LSNs, the same chain.
    /// * An op the state rejects (or that cannot be encoded) is answered alone;
    ///   the others are written. An I/O failure fails every accepted op.
    /// * No answer is `Ok` before the records are on disk and the anchor is at
    ///   the last of them.
    /// * A failed write leaves nothing in the WAL, or the store takes no more
    ///   writes (`append`); the state and the head in memory do not move.
    /// * With an anchor, a batch of two or more first announces itself in the
    ///   anchor (`<lsn> <mac> +<n>`), so a crash while it is written leaves a WAL
    ///   that opens with any prefix of the batch, and the anchor still refuses
    ///   every other cut. A batch of one is written exactly as `apply` writes it.
    pub fn apply_batch(&mut self, ops: &[S::Op]) -> Vec<Result<u64>> {
        let mut out = Vec::with_capacity(ops.len());
        for part in ops.chunks(MAX_BATCH) {
            self.commit(part, &mut out);
        }
        out
    }

    /// One batch of at most [`MAX_BATCH`] ops; the answers are added to `out`.
    fn commit(&mut self, ops: &[S::Op], out: &mut Vec<Result<u64>>) {
        let base = out.len();
        let fail_all = |out: &mut Vec<Result<u64>>, e: &StateError| {
            out.truncate(base);
            out.extend(ops.iter().map(|_| Err(again(e))));
        };
        if let Err(e) = self.usable() {
            return fail_all(out, &e);
        }
        if self.anchor_stale {
            // Catch up first; while the anchor cannot be written, refuse.
            if let Err(e) = self.write_anchor() {
                return fail_all(out, &e);
            }
            self.anchor_stale = false;
        }
        let mut next = self.state.clone();
        let mut buf = Vec::new();
        let mut chain = self.chain;
        let mut lsn = self.lsn;
        // (index in `ops`, index in `out`) of the accepted ops
        let mut accepted: Vec<(usize, usize)> = Vec::with_capacity(ops.len());
        for (i, op) in ops.iter().enumerate() {
            let payload = match payload_of(op) {
                Ok(p) => p,
                Err(e) => {
                    out.push(Err(e));
                    continue;
                }
            };
            if let Err(why) = next.apply(op) {
                out.push(Err(StateError::Rejected(why)));
                // `next` may be half changed: make it again from the accepted ops
                next = self.state.clone();
                for (j, _) in &accepted {
                    let second = ops.get(*j).map(|op| next.apply(op));
                    if !matches!(second, Some(Ok(()))) {
                        let e = StateError::Rejected(
                            "an accepted operation was rejected the second time".into(),
                        );
                        return fail_all(out, &e);
                    }
                }
                continue;
            }
            lsn += 1;
            chain = mac(&self.key, &chain, lsn, &payload);
            frame(&mut buf, &payload, &chain);
            accepted.push((i, out.len()));
            out.push(Ok(lsn));
        }
        if accepted.is_empty() {
            return;
        }
        let fail_accepted = |out: &mut Vec<Result<u64>>, e: &StateError| {
            for (_, at) in &accepted {
                if let Some(slot) = out.get_mut(*at) {
                    *slot = Err(again(e));
                }
            }
        };
        if accepted.len() > 1 {
            if let Err(e) = self.write_anchor_before(accepted.len()) {
                // Nothing was written; the anchor is at the head or announces
                // records that never come, and the next write puts it right.
                return fail_accepted(out, &e);
            }
        }
        if let Err(e) = self.append(&buf) {
            // Cut back and usable: the announcement must not outlive the batch
            // (it would let that many records be cut later). Broken: bytes of the
            // batch may be in the file, and the announcement is what lets the
            // next open take them as the unanswered prefix they are.
            if self.broken.is_none() && accepted.len() > 1 && self.write_anchor().is_err() {
                self.anchor_stale = true;
            }
            return fail_accepted(out, &e);
        }
        self.state = next;
        self.lsn = lsn;
        self.chain = chain;
        if let Err(e) = self.write_anchor() {
            // The records are durable (the anchor announced them, which open
            // tolerates), but nothing more is written until it catches up.
            self.anchor_stale = true;
            return fail_accepted(out, &e);
        }
        self.since_snapshot += accepted.len();
        if self.since_snapshot >= self.snapshot_every {
            if let Err(e) = self.snapshot() {
                warn!("snapshot failed (WAL still holds the truth): {e}");
            }
        }
    }

    /// Write a snapshot at the current LSN and start a new WAL segment.
    pub fn snapshot(&mut self) -> Result<()> {
        let body =
            postcard::to_stdvec(&self.state).map_err(|e| StateError::Codec(e.to_string()))?;
        let mut buf = Vec::with_capacity(body.len() + 100);
        buf.extend(MAGIC);
        buf.extend(S::SCHEMA.to_le_bytes());
        buf.extend(self.lsn.to_le_bytes());
        buf.extend(self.chain);
        buf.extend((body.len() as u64).to_le_bytes());
        buf.extend(&body);
        let crc = crc32c::crc32c(&buf);
        buf.extend(crc.to_le_bytes());
        let mut m = hmac(&self.key);
        m.update(&buf);
        buf.extend(m.finalize().into_bytes());

        let name = snapshot_name(self.lsn);
        let tmp = self.dir.join(format!("{name}.tmp"));
        {
            let mut f = File::create(&tmp)?;
            f.write_all(&buf)?;
            f.sync_all()?;
        }
        fs::rename(&tmp, self.dir.join(&name))?;
        let cur_tmp = self.dir.join("CURRENT.tmp");
        {
            let mut f = File::create(&cur_tmp)?;
            f.write_all(name.as_bytes())?;
            f.sync_all()?;
        }
        fs::rename(&cur_tmp, self.dir.join("CURRENT"))?;
        // New segment: records after this snapshot.
        let seg = self.dir.join(segment_name(self.lsn + 1));
        self.wal = OpenOptions::new().create(true).append(true).open(&seg)?;
        sync_dir(&self.dir)?;
        self.since_snapshot = 0;
        Ok(())
    }

    fn load_snapshot(dir: &Path, key: &[u8]) -> Option<(S, u64, [u8; 32])> {
        let name = fs::read_to_string(dir.join("CURRENT")).ok()?;
        let buf = fs::read(dir.join(name.trim())).ok()?;
        let parsed = (|| {
            if buf.len() < 4 + 4 + 8 + 32 + 8 + 4 + 32 || &buf[..4] != MAGIC {
                return Err("bad header".to_owned());
            }
            let (signed, tag) = buf.split_at(buf.len() - 32);
            let mut m = hmac(key);
            m.update(signed);
            m.verify_slice(tag)
                .map_err(|_| "HMAC mismatch".to_owned())?;
            let (data, crc) = signed.split_at(signed.len() - 4);
            if crc32c::crc32c(data).to_le_bytes() != crc {
                return Err("CRC mismatch".to_owned());
            }
            let schema = u32::from_le_bytes(bytes_at(data, 4).ok_or("bad header")?);
            if schema != S::SCHEMA {
                return Err(format!("schema {schema} != {}", S::SCHEMA));
            }
            let lsn = u64::from_le_bytes(bytes_at(data, 8).ok_or("bad header")?);
            let chain: [u8; 32] = bytes_at(data, 16).ok_or("bad header")?;
            let len = u64::from_le_bytes(bytes_at(data, 48).ok_or("bad header")?) as usize;
            let body = data.get(56..56 + len).ok_or("short body")?;
            let state: S = postcard::from_bytes(body).map_err(|e| e.to_string())?;
            Ok((state, lsn, chain))
        })();
        match parsed {
            Ok(s) => Some(s),
            Err(why) => {
                warn!(
                    "snapshot {} ignored ({why}); rebuilding from WAL",
                    name.trim()
                );
                None
            }
        }
    }

    /// Read one segment, check CRC and the HMAC chain (`prev` carries it
    /// across segments), call `f` per record.
    fn replay(
        path: &Path,
        key: &[u8],
        is_last: bool,
        prev: &mut [u8; 32],
        f: &mut dyn FnMut(u64, [u8; 32], S::Op) -> Result<(), String>,
    ) -> Result<()> {
        let file = path.display().to_string();
        let first_lsn: u64 = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_prefix("wal.")?.strip_suffix(".wyw")?.parse().ok())
            .unwrap_or(1);
        let mut data = Vec::new();
        File::open(path)?.read_to_end(&mut data)?;
        let mut off = 0usize;
        let mut lsn = first_lsn;
        let corrupt = |offset: usize, why: &str| StateError::Corrupt {
            file: file.clone(),
            offset: offset as u64,
            why: why.to_owned(),
        };
        while off < data.len() {
            let tail_cut = |why: &str| -> Result<()> {
                if is_last {
                    warn!(file = %file, offset = off, "dropping incomplete WAL tail: {why}");
                    let f = OpenOptions::new().write(true).open(path)?;
                    f.set_len(off as u64)?;
                    f.sync_all()?;
                    Ok(())
                } else {
                    Err(corrupt(off, why))
                }
            };
            if data.len() - off < HEADER {
                return tail_cut("short header");
            }
            let Some(len) = bytes_at(&data, off).map(u32::from_le_bytes) else {
                return tail_cut("short header");
            };
            let len = len as usize;
            if len > MAX_RECORD {
                return tail_cut("record length out of range");
            }
            if data.len() - off - HEADER < len {
                return tail_cut("short record");
            }
            let (Some(crc), Some(stored)) = (
                bytes_at(&data, off + 4).map(u32::from_le_bytes),
                bytes_at::<32>(&data, off + 8),
            ) else {
                return tail_cut("short header");
            };
            let payload = &data[off + HEADER..off + HEADER + len];
            if crc32c::crc32c(payload) != crc {
                // A bad CRC on the very last record is a torn write.
                if off + HEADER + len == data.len() {
                    return tail_cut("CRC mismatch on last record");
                }
                return Err(corrupt(off, "CRC mismatch"));
            }
            if mac(key, prev, lsn, payload) != stored {
                return Err(StateError::Tampered { lsn, file });
            }
            let op: S::Op = minicbor::decode(payload).map_err(|e| corrupt(off, &e.to_string()))?;
            f(lsn, stored, op).map_err(|why| corrupt(off, &why))?;
            *prev = stored;
            off += HEADER + len;
            lsn += 1;
        }
        Ok(())
    }
}

/// Result of [`verify`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// Records with a valid CRC and HMAC chain.
    pub records: u64,
    /// LSN of the last valid record (0 = empty).
    pub last_lsn: u64,
    /// The last segment ends in an incomplete record (a torn write; `open`
    /// drops it). Not an attack sign by itself.
    pub torn_tail: bool,
    /// `Some(true)`: the anchor matches the head; `None`: no anchor given.
    pub anchor_ok: Option<bool>,
}

/// Check a store offline without changing it: every record's CRC and the
/// HMAC chain from the first record, and the anchor if given. Fails with
/// `InUse` while a process holds the store.
pub fn verify(dir: &Path, key: &[u8], anchor: Option<&Path>) -> Result<Report> {
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("LOCK"))?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(std::fs::TryLockError::WouldBlock) => {
            return Err(StateError::InUse(dir.display().to_string()))
        }
        Err(std::fs::TryLockError::Error(e)) => return Err(e.into()),
    }
    let segs = segments(dir)?;
    let mut prev = [0u8; 32];
    let mut lsn = 0u64;
    let mut records = 0u64;
    let mut torn_tail = false;
    for (i, (first, path)) in segs.iter().enumerate() {
        let file = path.display().to_string();
        let is_last = i + 1 == segs.len();
        let mut data = Vec::new();
        File::open(path)?.read_to_end(&mut data)?;
        let mut off = 0usize;
        let mut at = *first;
        while off < data.len() {
            let left = data.len() - off;
            let len = if left >= HEADER {
                u32::from_le_bytes(data[off..off + 4].try_into().unwrap_or_default()) as usize
            } else {
                usize::MAX
            };
            if left < HEADER || len > MAX_RECORD || left - HEADER < len {
                if is_last {
                    torn_tail = true;
                    break;
                }
                return Err(StateError::Corrupt {
                    file,
                    offset: off as u64,
                    why: "incomplete record inside the log".into(),
                });
            }
            let crc = u32::from_le_bytes(data[off + 4..off + 8].try_into().unwrap_or_default());
            let stored: [u8; 32] = data[off + 8..off + 40].try_into().unwrap_or([0; 32]);
            let payload = &data[off + HEADER..off + HEADER + len];
            if crc32c::crc32c(payload) != crc {
                if is_last && off + HEADER + len == data.len() {
                    torn_tail = true;
                    break;
                }
                return Err(StateError::Corrupt {
                    file,
                    offset: off as u64,
                    why: "CRC mismatch".into(),
                });
            }
            if mac(key, &prev, at, payload) != stored {
                return Err(StateError::Tampered { lsn: at, file });
            }
            prev = stored;
            lsn = at;
            records += 1;
            off += HEADER + len;
            at += 1;
        }
    }
    let anchor_ok = anchor.map(|a| match fs::read_to_string(a) {
        Ok(t) => match Anchor::parse(&t) {
            Some(a) if a.lsn == lsn => a.mac_hex == wyrm_core::hex::encode(prev),
            Some(a) => a.lsn < lsn && lsn - a.lsn <= a.may_follow(),
            None => false,
        },
        Err(_) => lsn == 0,
    });
    Ok(Report {
        records,
        last_lsn: lsn,
        torn_tail,
        anchor_ok,
    })
}
