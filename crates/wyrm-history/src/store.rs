//! The sample store (ADR 0014): one redb file per UTC day under
//! `<dir>/v2/days/YYYY-MM-DD.redb`, rows keyed `(series, t µs)` with the value
//! as canonical CBOR `[v, q]`; `<dir>/v2/index.redb` maps point keys to series
//! numbers. A day is the unit of retention: deleting old data deletes whole
//! files, so the disk gets the space back at once (redb reuses freed pages
//! but does not shrink a file).
//!
//! Each day file also keeps a change journal (ADR 0026): `seq → (series,
//! t)` for every row written, in the same transaction as the row, so sinks
//! read what was written after their cursor, late rows and rows written
//! again included. `seq` is one counter for the store, reserved in blocks in
//! `index.redb` before use: a crash leaves gaps, never repeats. Writes are
//! serialised and take their numbers in day order, so a reader never sees a
//! number while a lower one is still to commit.
//!
//! Finished 15-minute spans are sealed from the tail into column blocks
//! (ADR 0053, [`Store::seal`]); reads merge blocks and tail. The same seal
//! packs the journal into journal blocks; the feed reads them and the
//! entries left in `changes` in `seq` order.
//!
//! All calls block (file I/O and fsync): run them off the async runtime.

mod blocks;
mod days;
mod fold;
mod journal;

pub use blocks::SEAL_GRACE_US;

use crate::block::BlockError;
use crate::time::{day_name, parse_day, US_PER_DAY};
use redb::{Builder, Database, ReadableDatabase, ReadableTable, TableDefinition, TableError};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tracing::warn;
use wyrm_core::{codec, Quality, Value};

/// Day file: the tail, rows not yet sealed into blocks, `(series, t µs)` →
/// CBOR `[v, q]` (the `rows` table of the old format, renamed).
const TAIL: TableDefinition<(u32, u64), &[u8]> = TableDefinition::new("tail");
const SERIES: TableDefinition<&str, u32> = TableDefinition::new("series");
/// Day file: change journal, `seq → (series, t)`.
const CHANGES: TableDefinition<u64, (u32, u64)> = TableDefinition::new("changes");
/// Index: `seq` numbers reserved so far (`"seq_end"`, exclusive), the
/// store's `"id"` and its disk `"format"`.
const META: TableDefinition<&str, u64> = TableDefinition::new("meta");
/// Index: the `seq` range of each day file, `day → (first, last)`.
const DAY_SEQ: TableDefinition<i64, (u64, u64)> = TableDefinition::new("day_seq");
/// Index: each sink's confirmed `seq` (ADR 0026).
const SINK_SEQ: TableDefinition<&str, u64> = TableDefinition::new("sink_seq");
/// Index: the days that may have seal or pack work, the set
/// [`Store::seal`] visits, kept so that an open reads no day file. A day is
/// put here in the index commit of each write into it, before the day
/// commits, and taken out only when a seal has found nothing left there or
/// the day is removed: a crash leaves a day here with nothing to do (the
/// next seal takes it out), never a day with work missing. A copy of the
/// index ([`Store::copy_index`]) records every day it has a range of. An
/// index without the table (written before it was kept) is completed from
/// the day files once at open.
const DUE: TableDefinition<i64, ()> = TableDefinition::new("due");
/// The disk format this code reads and writes (`meta/format`).
const FORMAT: u64 = 2;
/// The store's own directory under the history directory.
const V2: &str = "v2";
/// `seq` numbers reserved per index transaction.
const SEQ_BLOCK: u64 = 4096;
/// Page cache of each open file. redb's default (1 GiB) does not fit the
/// 2 GB reference board. Open files times cache stays at most 64 MiB
/// ([`MAX_OPEN`] 40 x 1.5 MiB = 60 MiB). Measured 2026-11-30 (ADR 0053,
/// `tests/read_cost.rs`): the sweep changed the cache and `MAX_OPEN` together
/// (8 MiB with 4 and 8 files, 4 with 16, 2 with 32, 1 with 64) and the read
/// times followed `MAX_OPEN`; the cache was not varied alone. A rollup over
/// whole blocks reads heads, and a raw read of a day touches about 1 MiB.
const CACHE_BYTES: usize = 3 << 19;
/// Day files kept open (the current one, plus recent reads). A file costs
/// about 17 ms to open and close again (measured 2026-11-30 on an Apple M4
/// Max, APFS): not a redb repair (none runs; a freshly compacted file and a
/// 1 GiB cache cost the same) but the syncs of a writable redb handle. Its
/// open writes the header and syncs it (4.2 ms, one `sync_data`, which is
/// F_FULLFSYNC on macOS), its drop commits the allocator state and closes
/// the file (12.5 ms, three syncs); the reads between cost 0.02 ms. A board
/// pays what a sync costs on its disk. A read-only handle opens in 0.03 ms,
/// but it holds a shared file lock that a write or a seal of that day
/// cannot open past, and it refuses a file not closed cleanly: not used.
/// So a read over more day files than this opens the rest again on every
/// query: with 4 files the avg/1 h query over 30 days took 510 ms, with 8
/// and 16 the same, with 32 or more 0.7 to 1.0 ms. A read of
/// 30 days meets up to 31 day files, so 40 holds it with the day being written
/// and a few late ones. A year (365 files) is not held: it takes about 6 s,
/// opened file by file; more open files would also press on the process's
/// file limit.
const MAX_OPEN: usize = 40;

#[cfg(test)]
thread_local! {
    /// Day files opened on this thread (a new handle of [`Store::day`], or
    /// a look into a file while the store opens).
    pub(crate) static DAY_FILES_OPENED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// Makes [`Store::write`] fail after the index commits and before any
    /// day commits: what a crash in that moment leaves.
    pub(crate) static FAIL_AFTER_INDEX: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Run once by the next [`Store::write`] on this thread, after the index
    /// commits and before any day commits: what other threads do then.
    #[allow(clippy::type_complexity, reason = "a test hook")]
    pub(crate) static AFTER_INDEX: std::cell::RefCell<Option<Box<dyn FnOnce(&Store)>>> =
        const { std::cell::RefCell::new(None) };
    /// Run once by the next creation of series on this thread, right before
    /// its index commit: what other threads do meanwhile.
    #[allow(clippy::type_complexity, reason = "a test hook")]
    pub(crate) static BEFORE_SERIES_COMMIT: std::cell::RefCell<Option<Box<dyn FnOnce(&Store)>>> =
        const { std::cell::RefCell::new(None) };
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Another [`Store`] (this process or another one) has `index.redb`
    /// open: a broker that is closing holds it for a moment, so a caller
    /// may try again. The same words as `wyrm_state::StateError::InUse`.
    #[error("history store: {} is in use by another process", .0.display())]
    InUse(PathBuf),
    /// redb refused, for a reason that is not an I/O error: its words.
    #[error("history store: {0}")]
    Db(String),
    /// redb failed on an I/O error of the file (a full disk among them): its
    /// words, and the I/O error as the source.
    #[error("history store: {text}")]
    DbIo {
        text: String,
        #[source]
        source: std::io::Error,
    },
    #[error("history store: {0}")]
    Io(#[from] std::io::Error),
    /// The store is of another disk format (0: none recorded).
    #[error("history store: format {0}, this broker reads format 2")]
    Format(u64),
    /// A stored block does not decode, or rows do not make one.
    #[error("history store: {0}")]
    Block(#[from] BlockError),
}

/// A redb error as [`Error`]: its words, and its I/O error kept as the
/// source (redb's errors give no `source` of their own).
fn db<E: RedbError>(e: E) -> Error {
    let text = e.to_string();
    match e.into_io() {
        Some(source) => Error::DbIo { text, source },
        None => Error::Db(text),
    }
}

/// An error of redb, and the I/O error it holds, if any.
trait RedbError: std::fmt::Display {
    fn into_io(self) -> Option<std::io::Error>;
}

impl RedbError for redb::StorageError {
    fn into_io(self) -> Option<std::io::Error> {
        match self {
            redb::StorageError::Io(e) => Some(e),
            _ => None,
        }
    }
}

/// The redb errors whose only I/O error is that of their storage.
macro_rules! redb_storage_error {
    ($($t:ident),+) => {$(
        impl RedbError for redb::$t {
            fn into_io(self) -> Option<std::io::Error> {
                match self {
                    redb::$t::Storage(e) => e.into_io(),
                    _ => None,
                }
            }
        }
    )+};
}

redb_storage_error!(
    DatabaseError,
    TableError,
    TransactionError,
    CommitError,
    CompactionError,
    SavepointError
);

/// Whether an old-format store (`index.redb` or `days/` straight under
/// `dir`, before `v2`) is there.
pub fn old_format_present(dir: &Path) -> bool {
    dir.join("index.redb").exists() || dir.join("days").exists()
}

/// Remove the old-format store of `dir` (never `dir/v2`): `true` when
/// something was removed.
pub fn remove_old_format(dir: &Path) -> std::io::Result<bool> {
    let mut removed = false;
    match std::fs::remove_file(dir.join("index.redb")) {
        Ok(()) => removed = true,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    match std::fs::remove_dir_all(dir.join("days")) {
        Ok(()) => removed = true,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    Ok(removed)
}

/// One `u64` of the index's `meta` table.
fn meta_u64(t: &impl ReadableTable<&'static str, u64>, key: &str) -> Result<Option<u64>> {
    Ok(t.get(key).map_err(db)?.map(|v| v.value()))
}

pub type Result<T> = std::result::Result<T, Error>;

/// A row to store: `(series, t µs, encode_row(..))`.
pub type NewRow = (u32, u64, Vec<u8>);

/// One stored sample.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub t: u64,
    pub v: Value,
    pub q: Quality,
}

/// What one [`Store::seal`] did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SealReport {
    /// Spans sealed (each one block written).
    pub spans: u64,
    /// Tail rows sealed.
    pub rows: u64,
    /// Change journal entries packed into journal blocks.
    pub entries: u64,
    /// The budget stopped the call before work it can do now (a span to
    /// seal or journal entries to pack).
    pub more: bool,
}

/// One journal entry with its row, as a sink reads it (ADR 0026).
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub seq: u64,
    pub series: u32,
    pub row: Row,
}

/// One [`Store::changes`] read: the rows, and the cursor for the next read.
#[derive(Debug, Clone, PartialEq)]
pub struct ChangeBatch {
    pub rows: Vec<Change>,
    /// Every entry up to this one was looked at and is committed: the rows
    /// above are all of them a sink wants there. Ask again after it.
    pub next: u64,
}

/// Bounds of one [`Store::changes`] read.
#[derive(Debug, Clone, Copy)]
pub struct ChangeLimit {
    pub rows: usize,
    /// Stored bytes of the rows' values; at least one row is returned.
    pub bytes: usize,
}

/// The stored bytes of one sample: canonical CBOR `[v, q]`.
pub fn encode_row(v: &Value, q: Quality) -> Vec<u8> {
    codec::value_to_vec(&Value::Array(vec![v.clone(), Value::UInt(q.code().into())]))
}

fn decode_row(t: u64, bytes: &[u8]) -> Option<Row> {
    let Value::Array(mut a) = codec::from_slice::<Value>(bytes).ok()? else {
        return None;
    };
    if a.len() != 2 {
        return None;
    }
    let q = match a.pop()? {
        Value::UInt(q) => u8::try_from(q)
            .ok()
            .and_then(|q| Quality::try_from(q).ok())?,
        _ => return None,
    };
    Some(Row { t, v: a.pop()?, q })
}

pub struct Store {
    dir: PathBuf,
    index: Database,
    /// The days that may have seal or pack work ([`Store::seal`] visits
    /// these alone): loaded from the index's `due` table at open, filled by
    /// [`write`](Self::write) for each day it writes, and a day leaves it
    /// (and the table) when a seal finds nothing left there to seal or pack.
    /// Every day here is in the table; a change of both is made under the
    /// `journal` lock, which a write holds from its index commit to its
    /// last [`mark_due`](Self::mark_due).
    due: Mutex<BTreeMap<i64, Due>>,
    /// The number of the last write into any day ([`Due::writes`]), taken
    /// under the `due` lock: one counter for the store, so a day purged
    /// and written again has another number than any a seal saw before.
    write_stamp: std::sync::atomic::AtomicU64,
    /// Identity of this store, made once at creation (`meta/id`): a
    /// standby keys its cursor by it (ADR 0036, stage C), since the journal
    /// numbers of another store mean nothing here.
    id: u64,
    /// Point key to series number. Held only to read or extend the map,
    /// never across a commit: a history query on an async worker looks a
    /// series up here.
    series: Mutex<HashMap<String, u32>>,
    /// Held while series are created, from the choice of their numbers to
    /// the end of their index commit: only a creator adds to `series`, so
    /// the highest number does not move under it.
    creating: Mutex<()>,
    days: Mutex<OpenDays>,
    /// Held while a day file is opened or a handle the cache let go of is
    /// closed (see [`day`](Self::day)): two opens of one file never meet.
    opening: Mutex<()>,
    /// Held for a whole [`write`](Self::write): numbers become visible in order.
    journal: Mutex<Journal>,
}

/// What [`Store::seal`] knows of one day in the set of days with work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Due {
    /// Every tail row of the day that may still be sealed is at or after
    /// this time (a lower bound: a seal looks into the tail only when its
    /// cut is above it).
    from: u64,
    /// The store-wide number of the last write into the day (0: none
    /// since open): a seal takes the day out of the set only when no write
    /// came while it looked (the same number then).
    writes: u64,
}

/// The `seq` counter and the range of each day.
#[derive(Default)]
struct Journal {
    /// The next number to hand out.
    next: u64,
    /// Numbers below this are reserved in the index.
    end: u64,
    ranges: BTreeMap<i64, (u64, u64)>,
}

#[derive(Default)]
struct OpenDays {
    open: HashMap<i64, Arc<Database>>,
    /// Least recently used first.
    order: VecDeque<i64>,
}

impl OpenDays {
    /// Take out the least recently used handles that nobody else holds
    /// while more than [`MAX_OPEN`] are open; one still held stays (it may
    /// keep the count above the limit for a while).
    fn evict(&mut self) -> Vec<Arc<Database>> {
        let mut out = Vec::new();
        let mut i = 0;
        while self.order.len() > MAX_OPEN {
            let Some(&day) = self.order.get(i) else {
                break;
            };
            if self
                .open
                .get(&day)
                .is_some_and(|h| Arc::strong_count(h) > 1)
            {
                i += 1;
                continue;
            }
            self.order.remove(i);
            out.extend(self.open.remove(&day));
        }
        out
    }
}

fn builder() -> Builder {
    let mut b = Builder::new();
    b.set_cache_size(CACHE_BYTES);
    b
}

impl Store {
    /// Open or create the store in `dir/v2`.
    pub fn open(dir: &Path) -> Result<Self> {
        let root = dir;
        let dir = dir.join(V2);
        std::fs::create_dir_all(dir.join("days"))?;
        let index = builder()
            .create(dir.join("index.redb"))
            .map_err(|e| match e {
                redb::DatabaseError::DatabaseAlreadyOpen => Error::InUse(root.to_path_buf()),
                e => db(e),
            })?;
        Self::with_index(dir, index)
    }

    /// Open the store in `dir/v2` only if it is there with its format
    /// recorded: [`Error::Format`]`(0)` otherwise. Creates nothing.
    pub fn open_existing(dir: &Path) -> Result<Self> {
        let root = dir;
        let dir = dir.join(V2);
        let path = dir.join("index.redb");
        if !path.is_file() {
            return Err(Error::Format(0));
        }
        let index = builder().open(&path).map_err(|e| match e {
            redb::DatabaseError::DatabaseAlreadyOpen => Error::InUse(root.to_path_buf()),
            e => db(e),
        })?;
        let recorded = {
            let r = index.begin_read().map_err(db)?;
            match r.open_table(META) {
                Ok(t) => meta_u64(&t, "format")?,
                Err(TableError::TableDoesNotExist(_)) => None,
                Err(e) => return Err(db(e)),
            }
        };
        if recorded.is_none() {
            return Err(Error::Format(0));
        }
        Self::with_index(dir, index)
    }

    /// The store of `dir` (its own `v2` directory) on an open `index`:
    /// checks or records the format, loads the series and the journal.
    fn with_index(dir: PathBuf, index: Database) -> Result<Self> {
        let mut series = HashMap::new();
        let mut journal = Journal::default();
        let id;
        {
            let txn = index.begin_write().map_err(db)?;
            {
                let mut meta = txn.open_table(META).map_err(db)?;
                let end = meta_u64(&meta, "seq_end")?.unwrap_or(1);
                // unused numbers of the last block are skipped: gaps, no repeats
                journal.next = end;
                journal.end = end;
                let format = meta_u64(&meta, "format")?;
                match format {
                    Some(FORMAT) => {}
                    Some(other) => return Err(Error::Format(other)),
                    None => {
                        meta.insert("format", FORMAT).map_err(db)?;
                    }
                }
                let stored = meta_u64(&meta, "id")?;
                id = match stored {
                    Some(id) if id != 0 => id,
                    _ => {
                        // the store's identity, from the one random source: a store
                        // without one is not made (a standby keeps its cursor by this id)
                        let id = u64::from_le_bytes(
                            wyrm_core::rand::bytes().map_err(|e| Error::Db(e.to_string()))?,
                        )
                        .max(1);
                        meta.insert("id", id).map_err(db)?;
                        id
                    }
                };
                let ranges = txn.open_table(DAY_SEQ).map_err(db)?;
                for item in ranges.iter().map_err(db)? {
                    let (k, v) = item.map_err(db)?;
                    journal.ranges.insert(k.value(), v.value());
                }
            }
            {
                let mut t = txn.open_table(SERIES).map_err(db)?;
                for item in t.iter().map_err(db)? {
                    let (k, v) = item.map_err(db)?;
                    series.insert(k.value().to_owned(), v.value());
                }
                // Series recorded before spec 0.2.0 (`wy/<site>/down/…`) go on
                // under their new names, so watches renamed by the registry
                // find their rows.
                let old: Vec<(String, String, u32)> = series
                    .iter()
                    .filter_map(|(k, id)| {
                        let new = wyrm_core::keyspace::renamed(k);
                        (new != k.as_str() && !series.contains_key(new.as_ref()))
                            .then(|| (k.clone(), new.into_owned(), *id))
                    })
                    .collect();
                for (k, new, id) in old {
                    t.remove(k.as_str()).map_err(db)?;
                    t.insert(new.as_str(), id).map_err(db)?;
                    series.remove(&k);
                    series.insert(new, id);
                }
            }
            txn.commit().map_err(db)?;
        }
        let st = Self {
            dir,
            index,
            due: Mutex::default(),
            write_stamp: std::sync::atomic::AtomicU64::new(0),
            id,
            series: Mutex::new(series),
            creating: Mutex::default(),
            days: Mutex::default(),
            opening: Mutex::default(),
            journal: Mutex::new(journal),
        };
        st.load_due()?;
        Ok(st)
    }

    /// The set of days with work, from the index's `due` table. An index
    /// without the table gets it from the files once: each day whose tail
    /// or journal is not empty. A day file that does not open or read then
    /// is recorded as due with a warning (the store opens; each seal tries
    /// that day again and warns while its file does not open).
    fn load_due(&self) -> Result<()> {
        let stored: Option<Vec<i64>> = {
            let r = self.index.begin_read().map_err(db)?;
            match r.open_table(DUE) {
                Ok(t) => Some(
                    t.iter()
                        .map_err(db)?
                        .map(|item| item.map(|(k, _)| k.value()).map_err(db))
                        .collect::<Result<_>>()?,
                ),
                Err(TableError::TableDoesNotExist(_)) => None,
                Err(e) => return Err(db(e)),
            }
        };
        let days = match stored {
            Some(days) => days,
            None => {
                let mut days = Vec::new();
                for day in self.days() {
                    match day_has_work(&self.day_path(day)) {
                        Ok(true) => days.push(day),
                        Ok(false) => {}
                        Err(e) => {
                            // recorded as due: a seal tries the file again
                            warn!(
                                day = %day_name(day),
                                "history store: day file not read at open, recorded as due: {e}"
                            );
                            days.push(day);
                        }
                    }
                }
                let txn = self.index.begin_write().map_err(db)?;
                {
                    let mut t = txn.open_table(DUE).map_err(db)?;
                    for day in &days {
                        t.insert(*day, ()).map_err(db)?;
                    }
                }
                txn.commit().map_err(db)?;
                days
            }
        };
        *lock(&self.due) = days
            .into_iter()
            .map(|day| (day, Due { from: 0, writes: 0 }))
            .collect();
        Ok(())
    }

    /// `day` has new tail rows from `from` on, committed.
    fn mark_due(&self, day: i64, from: u64) {
        let mut due = lock(&self.due);
        let stamp = self
            .write_stamp
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            .wrapping_add(1);
        let d = due.entry(day).or_insert(Due { from, writes: 0 });
        d.from = d.from.min(from);
        d.writes = stamp;
    }

    /// Identity of this store (see the `id` field).
    pub fn id(&self) -> u64 {
        self.id
    }

    /// The point key of a series number.
    pub fn series_key(&self, id: u32) -> Option<String> {
        self.series
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .iter()
            .find(|(_, v)| **v == id)
            .map(|(k, _)| k.clone())
    }

    /// The highest `seq` handed out so far (0: none).
    pub fn last_seq(&self) -> u64 {
        lock(&self.journal).next - 1
    }

    /// The `seq` range `(first, last)` of `day`, if it has a journal.
    pub fn day_seq(&self, day: i64) -> Option<(u64, u64)> {
        lock(&self.journal).ranges.get(&day).copied()
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The series number of a point key; `create` adds it when missing.
    pub fn series_id(&self, key: &str, create: bool) -> Result<Option<u32>> {
        if let Some(id) = lock(&self.series).get(key) {
            return Ok(Some(*id));
        }
        if !create {
            return Ok(None);
        }
        Ok(self.series_ids(&[key.to_owned()])?.first().copied())
    }

    /// The series of every key in `keys`, in order, the missing ones created
    /// in one write transaction (a group of 10 000 new watches is one commit,
    /// not 10 000). The commit runs under `creating` alone: lookups of the
    /// series go on meanwhile.
    pub fn series_ids(&self, keys: &[String]) -> Result<Vec<u32>> {
        let known = |map: &HashMap<String, u32>| {
            keys.iter()
                .map(|k| map.get(k).copied())
                .collect::<Option<Vec<u32>>>()
        };
        if let Some(ids) = known(&lock(&self.series)) {
            return Ok(ids);
        }
        let _creating = lock(&self.creating);
        // another creator may have added some while this one waited
        let (missing, mut next) = {
            let map = lock(&self.series);
            let mut seen = std::collections::HashSet::new();
            let missing: Vec<String> = keys
                .iter()
                .filter(|k| !map.contains_key(k.as_str()) && seen.insert(k.as_str()))
                .cloned()
                .collect();
            (missing, map.values().max().map_or(1, |m| m + 1))
        };
        if !missing.is_empty() {
            let mut new = Vec::with_capacity(missing.len());
            let txn = self.index.begin_write().map_err(db)?;
            {
                let mut t = txn.open_table(SERIES).map_err(db)?;
                for key in missing {
                    t.insert(key.as_str(), next).map_err(db)?;
                    new.push((key, next));
                    next += 1;
                }
            }
            #[cfg(test)]
            if let Some(f) = BEFORE_SERIES_COMMIT.with(std::cell::RefCell::take) {
                f(self);
            }
            txn.commit().map_err(db)?;
            lock(&self.series).extend(new);
        }
        let map = lock(&self.series);
        Ok(keys
            .iter()
            .map(|k| map.get(k).copied().unwrap_or_default())
            .collect())
    }

    /// The series whose point key starts with `prefix`, sorted by key.
    pub fn series_under(&self, prefix: &str) -> Vec<(String, u32)> {
        let mut out: Vec<(String, u32)> = self
            .series
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .iter()
            .filter(|(k, _)| k.starts_with(prefix))
            .map(|(k, v)| (k.clone(), *v))
            .collect();
        out.sort();
        out
    }

    pub fn series_count(&self) -> usize {
        self.series.lock().unwrap_or_else(|p| p.into_inner()).len()
    }

    fn day_path(&self, day: i64) -> PathBuf {
        self.dir
            .join("days")
            .join(format!("{}.redb", day_name(day)))
    }

    /// Day numbers that have a file, oldest first.
    pub fn days(&self) -> Vec<i64> {
        let mut out: Vec<i64> = std::fs::read_dir(self.dir.join("days"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().into_string().ok()?;
                parse_day(name.strip_suffix(".redb")?)
            })
            .collect();
        out.sort_unstable();
        out
    }

    /// The open file of `day`; `create` makes it when missing.
    ///
    /// A handle is kept open (up to [`MAX_OPEN`], least recently used out)
    /// and handed out as a clone. One that a caller still holds (a seal, a
    /// sink's read, a copy, a long scan) is never closed by the cache:
    /// redb locks its file, so a second open of it would be refused until
    /// the first handle is gone. Files are opened, and evicted handles
    /// closed, under `opening` and outside the `days` lock (an open costs
    /// about 4 ms of syncs, a close about 12 ms), so lookups of open days go
    /// on meanwhile.
    fn day(&self, day: i64, create: bool) -> Result<Option<Arc<Database>>> {
        if let Some(h) = self.open_day(day) {
            return Ok(Some(h));
        }
        let _opening = lock(&self.opening);
        // another opener may have opened it while this one waited
        if let Some(h) = self.open_day(day) {
            return Ok(Some(h));
        }
        let path = self.day_path(day);
        if !create && !path.exists() {
            return Ok(None);
        }
        let h = Arc::new(builder().create(&path).map_err(db)?);
        #[cfg(test)]
        DAY_FILES_OPENED.with(|n| n.set(n.get() + 1));
        let evicted = {
            let mut d = lock(&self.days);
            d.open.insert(day, h.clone());
            d.order.push_back(day);
            d.evict()
        };
        // closed here: under `opening` (no open of these days meanwhile),
        // outside the `days` lock
        drop(evicted);
        Ok(Some(h))
    }

    /// The handle of `day` if it is open, marked as the most recently used.
    fn open_day(&self, day: i64) -> Option<Arc<Database>> {
        let mut d = lock(&self.days);
        let h = d.open.get(&day)?.clone();
        d.order.retain(|x| *x != day);
        d.order.push_back(day);
        Some(h)
    }

    /// Store rows `(series, t, encode_row(..))`; one transaction per day,
    /// each row with its journal entry. A row with the same series and time
    /// replaces the stored one and gets a new `seq`.
    pub fn write(&self, rows: &[NewRow]) -> Result<usize> {
        let mut by_day: BTreeMap<i64, Vec<&NewRow>> = BTreeMap::new();
        for r in rows {
            by_day.entry((r.1 / US_PER_DAY) as i64).or_default().push(r);
        }
        let mut j = lock(&self.journal);
        // Number the rows in day order, then record the numbers, the ranges
        // and the days as due in the index before any day commits: a crash
        // after this leaves a range wider than its file and a day due with
        // nothing to do, never a row outside its range or a day with work
        // that is not due.
        let first = j.next;
        let mut next = first;
        let mut ranges = Vec::with_capacity(by_day.len());
        for (day, rows) in &by_day {
            let n = rows.len() as u64;
            let (lo, hi) = j.ranges.get(day).copied().unwrap_or((next, next));
            ranges.push((*day, (lo.min(next), hi.max(next + n - 1))));
            next += n;
        }
        if !by_day.is_empty() {
            let end = if next > j.end {
                next.div_ceil(SEQ_BLOCK) * SEQ_BLOCK
            } else {
                j.end
            };
            let txn = self.index.begin_write().map_err(db)?;
            {
                let mut meta = txn.open_table(META).map_err(db)?;
                meta.insert("seq_end", end).map_err(db)?;
                let mut t = txn.open_table(DAY_SEQ).map_err(db)?;
                let mut due = txn.open_table(DUE).map_err(db)?;
                for (day, r) in &ranges {
                    t.insert(*day, *r).map_err(db)?;
                    due.insert(*day, ()).map_err(db)?;
                }
            }
            txn.commit().map_err(db)?;
            j.end = end;
            j.next = next;
            j.ranges.extend(ranges);
        }
        #[cfg(test)]
        if FAIL_AFTER_INDEX.with(std::cell::Cell::get) {
            return Err(Error::Db("test: a crash after the index commit".into()));
        }
        #[cfg(test)]
        if let Some(f) = AFTER_INDEX.with(std::cell::RefCell::take) {
            f(self);
        }
        let mut seq = first;
        for (day, rows) in by_day {
            let Some(h) = self.day(day, true)? else {
                continue;
            };
            let from = rows.iter().map(|r| r.1).min().unwrap_or(0);
            let txn = h.begin_write().map_err(db)?;
            {
                let mut t = txn.open_table(TAIL).map_err(db)?;
                let mut c = txn.open_table(CHANGES).map_err(db)?;
                for (s, ts, v) in rows {
                    t.insert((*s, *ts), v.as_slice()).map_err(db)?;
                    c.insert(seq, (*s, *ts)).map_err(db)?;
                    seq += 1;
                }
            }
            txn.commit().map_err(db)?;
            // after the commit: a seal that looks before it sees no rows and
            // keeps the day, one that looks after it sees them
            self.mark_due(day, from);
        }
        Ok(rows.len())
    }

    /// Rows written after `after`, lowest `seq` first, of the series `want`
    /// accepts, within `limit`. An entry whose row is gone (purged) is
    /// skipped; a row written twice comes once per write. Only numbers
    /// committed when the read starts are read: a write holds the journal
    /// until its last day commits, so every number up to `next - 1` then is
    /// on disk, and a later write's numbers are all above it. A row's value
    /// comes from the tail, or from its block once its span is sealed; its
    /// size is its stored bytes, canonical CBOR `[v, q]`, in both.
    pub fn changes(
        &self,
        after: u64,
        limit: ChangeLimit,
        mut want: impl FnMut(u32) -> bool,
    ) -> Result<ChangeBatch> {
        let (days, upto) = {
            let j = lock(&self.journal);
            // by the first number they hold: once `limit.rows` are taken, a day whose first
            // number is above the last one kept cannot add a row (security review HS-2: every
            // day file above the cursor was read for every batch)
            let mut days: Vec<(i64, u64)> = j
                .ranges
                .iter()
                .filter(|(_, (_, hi))| *hi > after)
                .map(|(d, (lo, _))| (*d, *lo))
                .collect();
            days.sort_by_key(|(_, lo)| *lo);
            (days, j.next - 1)
        };
        if after >= upto {
            return Ok(ChangeBatch {
                rows: Vec::new(),
                next: after,
            });
        }
        // each day's first entries above `after`, merged by seq; `bound` is the highest number
        // that can still be in the batch
        let mut all: Vec<(Change, usize)> = Vec::new();
        let mut bound = upto;
        // a day read stopped before its end: rows above the batch's last one were not looked at
        let mut partial = false;
        // a decoded journal block, and the rows of the blocks values came from
        let mut entries = Vec::new();
        let mut cache = journal::BlockCache::default();
        for (day, lo) in days {
            if lo > bound {
                break;
            }
            let Some(h) = self.day(day, false)? else {
                continue;
            };
            let dj = journal::DayJournal::open(&h)?;
            let (mut taken, mut day_bytes) = (0, 0);
            dj.entries(after, bound, &mut entries, |seq, series, ts| {
                if !want(series) {
                    return Ok(true);
                }
                let Some((row, n)) = dj.row(series, ts, &mut cache)? else {
                    return Ok(true);
                };
                all.push((Change { seq, series, row }, n));
                taken += 1;
                day_bytes += n;
                // a later row of this day comes after these in the merge: past the byte
                // bound it cannot be sent either
                if taken >= limit.rows || day_bytes > limit.bytes {
                    partial = true;
                    return Ok(false);
                }
                Ok(true)
            })?;
            // keep what fits the batch so far; once it is full (rows or bytes), nothing above its
            // last row can join: later days and reads stop there
            all.sort_by_key(|(c, _)| c.seq);
            let (mut kept, mut b) = (0, 0);
            for (_, n) in &all {
                if kept >= limit.rows || (kept > 0 && b + n > limit.bytes) {
                    break;
                }
                b += n;
                kept += 1;
            }
            if kept < all.len() || kept >= limit.rows || b >= limit.bytes {
                all.truncate(kept);
                if let Some((c, _)) = all.last() {
                    bound = c.seq;
                    partial = true;
                }
            }
        }
        all.sort_by_key(|(c, _)| c.seq);
        let mut rows = Vec::new();
        let mut bytes = 0;
        let mut cut = false;
        for (c, n) in all {
            if rows.len() >= limit.rows || (!rows.is_empty() && bytes + n > limit.bytes) {
                cut = true;
                break;
            }
            bytes += n;
            rows.push(c);
        }
        // a cut batch goes on after its last row; a whole one after
        // everything that was looked at
        let next = match rows.last() {
            Some(last) if cut || partial || rows.len() >= limit.rows => last.seq,
            _ => upto,
        };
        Ok(ChangeBatch { rows, next })
    }

    /// Journal entries of `day` above `after` of the series `want` accepts
    /// (rows a sink at `after` has not confirmed), counted before the day
    /// is deleted.
    pub fn count_changes(
        &self,
        day: i64,
        after: u64,
        mut want: impl FnMut(u32) -> bool,
    ) -> Result<u64> {
        let Some(h) = self.day(day, false)? else {
            return Ok(0);
        };
        let mut n = 0;
        journal::DayJournal::open(&h)?.entries(after, u64::MAX, &mut Vec::new(), |_, s, _| {
            n += u64::from(want(s));
            Ok(true)
        })?;
        Ok(n)
    }

    /// The confirmed `seq` of sink `name` (0: nothing confirmed).
    pub fn sink_seq(&self, name: &str) -> Result<u64> {
        let r = self.index.begin_read().map_err(db)?;
        match r.open_table(SINK_SEQ) {
            Ok(t) => Ok(t.get(name).map_err(db)?.map_or(0, |v| v.value())),
            Err(TableError::TableDoesNotExist(_)) => Ok(0),
            Err(e) => Err(db(e)),
        }
    }

    /// Every sink's confirmed `seq`, by name.
    pub fn sink_seqs(&self) -> Result<Vec<(String, u64)>> {
        let r = self.index.begin_read().map_err(db)?;
        let t = match r.open_table(SINK_SEQ) {
            Ok(t) => t,
            Err(TableError::TableDoesNotExist(_)) => return Ok(Vec::new()),
            Err(e) => return Err(db(e)),
        };
        let mut out = Vec::new();
        for item in t.iter().map_err(db)? {
            let (k, v) = item.map_err(db)?;
            out.push((k.value().to_owned(), v.value()));
        }
        Ok(out)
    }

    /// Store the confirmed `seq` of sink `name`; `None` forgets the sink.
    pub fn set_sink_seq(&self, name: &str, seq: Option<u64>) -> Result<()> {
        let txn = self.index.begin_write().map_err(db)?;
        {
            let mut t = txn.open_table(SINK_SEQ).map_err(db)?;
            match seq {
                Some(s) => t.insert(name, s).map_err(db)?,
                None => t.remove(name).map_err(db)?,
            };
        }
        txn.commit().map_err(db)
    }

    /// Call `f` for each row of `series` in `[from, to]`, oldest first,
    /// until it returns `false`: the blocks that meet the range and the tail
    /// rows, merged in time order (a tail row wins on equal `t`). A block
    /// that does not decode is kept on disk and passed over (one warning per
    /// call): a newer broker's block, or a damaged one, never stops a read.
    pub fn scan(
        &self,
        series: u32,
        from: u64,
        to: u64,
        mut f: impl FnMut(Row) -> bool,
    ) -> Result<()> {
        // one decode buffer for every block of the scan
        let mut buf = Vec::new();
        let mut skipped = blocks::Skipped::default();
        for day in self.days_of(from, to) {
            let Some(h) = self.day(day, false)? else {
                continue;
            };
            if !blocks::scan_day(&h, series, (from, to), (&mut buf, &mut skipped), &mut f)? {
                return Ok(());
            }
        }
        Ok(())
    }

    /// The days with a file that `[from, to]` meets, oldest first.
    fn days_of(&self, from: u64, to: u64) -> Vec<i64> {
        let day = |t: u64| i64::try_from(t / US_PER_DAY).unwrap_or(i64::MAX);
        let (first, last) = (day(from), day(to));
        let mut days = self.days();
        days.retain(|d| (first..=last).contains(d));
        days
    }

    /// At most `limit` rows of `series` in `[from, to]`, oldest first.
    pub fn read(&self, series: u32, from: u64, to: u64, limit: usize) -> Result<Vec<Row>> {
        let mut out = Vec::new();
        self.scan(series, from, to, |r| {
            out.push(r);
            out.len() < limit
        })?;
        Ok(out)
    }

    /// The first (`newest: false`) or last stored row of `series`, in a
    /// block or in the tail (the tail's on equal `t`). A block that does not
    /// read is passed over as by [`scan`](Self::scan): the next block
    /// inward, the tail or the next day answers.
    pub fn edge(&self, series: u32, newest: bool) -> Result<Option<Row>> {
        let mut days = self.days();
        if newest {
            days.reverse();
        }
        let mut buf = Vec::new();
        let mut skipped = blocks::Skipped::default();
        for day in days {
            let Some(h) = self.day(day, false)? else {
                continue;
            };
            if let Some(row) = blocks::edge_day(&h, series, newest, (&mut buf, &mut skipped))? {
                return Ok(Some(row));
            }
        }
        Ok(None)
    }

    /// Delete the rows of `series` (or of every series) in `[from, to]`:
    /// tail rows, those that do not decode included, and block samples (see
    /// [`days::purge_day`]). A day the range covers whole goes as a file
    /// when every series is purged; a day left with no tail row and no block
    /// goes too, its journal with it (an entry whose row is gone is skipped
    /// by [`changes`](Self::changes)). Returns the rows deleted as reads saw
    /// them: a tail row that replaces a block row counts once.
    pub fn purge(&self, series: Option<u32>, from: u64, to: u64) -> Result<u64> {
        if from > to {
            return Ok(0);
        }
        let mut total = 0;
        for day in self.days() {
            let start = day as u64 * US_PER_DAY;
            let end = start + US_PER_DAY - 1;
            if end < from || start > to {
                continue;
            }
            let Some(h) = self.day(day, false)? else {
                continue;
            };
            if series.is_none() && from <= start && to >= end {
                total += days::visible_in(&h.begin_read().map_err(db)?)?;
                drop(h);
                self.remove_day(day)?;
                continue;
            }
            let txn = h.begin_write().map_err(db)?;
            let (n, left) = days::purge_day(&txn, series, (from, to))?;
            txn.commit().map_err(db)?;
            total += n;
            if left == 0 {
                drop(h);
                self.remove_day(day)?;
            }
        }
        Ok(total)
    }

    /// The samples of a day file: the `n` of each block head plus the tail
    /// rows.
    fn rows_in(h: &Database) -> Result<u64> {
        let r = h.begin_read().map_err(db)?;
        days::samples_in(&r)
    }

    /// Delete the oldest day file: `(day, samples)` (as [`copy_day`](Self::copy_day)
    /// counts them), or `None` if there is none.
    pub fn drop_oldest_day(&self) -> Result<Option<(i64, u64)>> {
        let Some(day) = self.days().first().copied() else {
            return Ok(None);
        };
        let rows = match self.day(day, false)? {
            Some(h) => Self::rows_in(&h)?,
            None => 0,
        };
        self.remove_day(day)?;
        Ok(Some((day, rows)))
    }

    /// Delete the file of `day` and its records in the index. Holds the
    /// journal for the whole call: no write is between its index commit and
    /// its day commits, so the day leaves the `due` table with its file.
    /// The file goes first: a crash before the index commit leaves the day
    /// due without a file, which the next seal takes out.
    fn remove_day(&self, day: i64) -> Result<()> {
        let mut j = lock(&self.journal);
        {
            // no open of the day while its handle closes and its file goes
            let _opening = lock(&self.opening);
            let old = {
                let mut d = lock(&self.days);
                d.order.retain(|x| *x != day);
                d.open.remove(&day)
            };
            // closed outside the `days` lock
            drop(old);
            match std::fs::remove_file(self.day_path(day)) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
                _ => {}
            }
        }
        let ranged = j.ranges.remove(&day).is_some();
        let txn = self.index.begin_write().map_err(db)?;
        {
            if ranged {
                txn.open_table(DAY_SEQ)
                    .map_err(db)?
                    .remove(day)
                    .map_err(db)?;
            }
            txn.open_table(DUE).map_err(db)?.remove(day).map_err(db)?;
        }
        txn.commit().map_err(db)?;
        // only now: a file or an index that is not removed keeps the day in
        // the set and in the table alike
        lock(&self.due).remove(&day);
        Ok(())
    }

    /// Bytes of every store file.
    pub fn size_bytes(&self) -> u64 {
        let len = |p: PathBuf| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        len(self.dir.join("index.redb"))
            + self
                .days()
                .into_iter()
                .map(|d| len(self.day_path(d)))
                .sum::<u64>()
    }

    /// A copy of the file of `day` at `dest` (a new file), made inside one
    /// read transaction: the tail, the blocks with their heads and the
    /// journal (entries and journal blocks) as of one commit, while writes
    /// and seals go on (ADR 0048 §3.3). Returns the samples copied (the `n`
    /// of each head plus the tail rows), `None` when the day has no file.
    /// The copy is compact (no freed pages).
    pub fn copy_day(&self, day: i64, dest: &Path) -> Result<Option<u64>> {
        let Some(h) = self.day(day, false)? else {
            return Ok(None);
        };
        let r = h.begin_read().map_err(db)?;
        let out = builder().create(dest).map_err(db)?;
        let w = out.begin_write().map_err(db)?;
        days::copy_tables(&r, &w)?;
        w.commit().map_err(db)?;
        Ok(Some(days::samples_in(&r)?))
    }

    /// A copy of the index at `dest` (a new file), made inside one read
    /// transaction: series, the journal counter, the day ranges and the
    /// sink cursors. Copy the days first and the index last: the index then
    /// knows every series and every journal number those days hold (a range
    /// wider than its file is what a crash leaves too, see [`write`](Self::write)).
    /// The `due` table is not copied but written whole: every day the copy
    /// has a range of is due (a day sealed between its copy and this one may
    /// come back with tail rows; a day due with nothing to do is allowed,
    /// the first seal takes it out), so the restored store opens without
    /// reading its day files.
    pub fn copy_index(&self, dest: &Path) -> Result<()> {
        let r = self.index.begin_read().map_err(db)?;
        let out = builder().create(dest).map_err(db)?;
        let w = out.begin_write().map_err(db)?;
        {
            let mut t = w.open_table(SERIES).map_err(db)?;
            for item in r.open_table(SERIES).map_err(db)?.iter().map_err(db)? {
                let (k, v) = item.map_err(db)?;
                t.insert(k.value(), v.value()).map_err(db)?;
            }
            let mut t = w.open_table(META).map_err(db)?;
            for item in r.open_table(META).map_err(db)?.iter().map_err(db)? {
                let (k, v) = item.map_err(db)?;
                t.insert(k.value(), v.value()).map_err(db)?;
            }
            let mut t = w.open_table(DAY_SEQ).map_err(db)?;
            let mut due = w.open_table(DUE).map_err(db)?;
            for item in r.open_table(DAY_SEQ).map_err(db)?.iter().map_err(db)? {
                let (k, v) = item.map_err(db)?;
                t.insert(k.value(), v.value()).map_err(db)?;
                due.insert(k.value(), ()).map_err(db)?;
            }
            let mut t = w.open_table(SINK_SEQ).map_err(db)?;
            match r.open_table(SINK_SEQ) {
                Ok(src) => {
                    for item in src.iter().map_err(db)? {
                        let (k, v) = item.map_err(db)?;
                        t.insert(k.value(), v.value()).map_err(db)?;
                    }
                }
                Err(TableError::TableDoesNotExist(_)) => {}
                Err(e) => return Err(db(e)),
            }
        }
        w.commit().map_err(db)?;
        Ok(())
    }

    /// Bytes of the file of `day` (0 when it has none).
    pub fn day_bytes(&self, day: i64) -> u64 {
        std::fs::metadata(self.day_path(day)).map_or(0, |m| m.len())
    }

    /// Day files open now.
    pub fn open_files(&self) -> usize {
        self.days
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .open
            .len()
            + 1
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// Whether the day file at `path` has a tail row or a journal entry, read
/// from a handle of its own (at open, before any other).
fn day_has_work(path: &Path) -> Result<bool> {
    let h = builder().open(path).map_err(db)?;
    #[cfg(test)]
    DAY_FILES_OPENED.with(|n| n.set(n.get() + 1));
    has_any_row_or_entry(&h)
}

/// Whether a day file has a tail row (one that does not decode too) or a
/// journal entry.
fn has_any_row_or_entry(h: &Database) -> Result<bool> {
    use redb::ReadableTableMetadata;
    let r = h.begin_read().map_err(db)?;
    let not_empty = |n: Option<u64>| n.is_some_and(|n| n > 0);
    let tail = match r.open_table(TAIL) {
        Ok(t) => Some(t.len().map_err(db)?),
        Err(TableError::TableDoesNotExist(_)) => None,
        Err(e) => return Err(db(e)),
    };
    let changes = match r.open_table(CHANGES) {
        Ok(t) => Some(t.len().map_err(db)?),
        Err(TableError::TableDoesNotExist(_)) => None,
        Err(e) => return Err(db(e)),
    };
    Ok(not_empty(tail) || not_empty(changes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::parse_iso;

    /// A redb error says what it said, and its I/O error (a full disk while a
    /// page is written) is kept as the source, also through the error of the
    /// transaction or the table that holds it.
    #[test]
    fn a_redb_io_error_keeps_its_cause() {
        use std::error::Error as _;
        use std::io::ErrorKind as K;
        let full = || redb::StorageError::Io(std::io::Error::new(K::StorageFull, "no space"));
        let text = format!("history store: {}", full());
        for e in [
            db(full()),
            db(redb::CommitError::Storage(full())),
            db(redb::TableError::Storage(full())),
            db(redb::DatabaseError::Storage(full())),
            db(redb::TransactionError::Storage(full())),
        ] {
            assert_eq!(e.to_string(), text);
            assert!(matches!(e, Error::DbIo { .. }), "{e:?}");
            let kind = e
                .source()
                .and_then(|s| s.downcast_ref::<std::io::Error>())
                .map(std::io::Error::kind);
            assert_eq!(kind, Some(K::StorageFull));
        }
        let e = db(redb::StorageError::Corrupted("bad page".into()));
        assert_eq!(
            e.to_string(),
            format!(
                "history store: {}",
                redb::StorageError::Corrupted("bad page".into())
            )
        );
        assert!(matches!(e, Error::Db(_)) && e.source().is_none(), "{e:?}");
        assert!(matches!(
            db(redb::DatabaseError::DatabaseAlreadyOpen),
            Error::Db(_)
        ));
    }

    pub(crate) fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wyrm-hist-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn row(s: u32, t: u64, v: f64) -> NewRow {
        (s, t, encode_row(&Value::Float(v), Quality::Good))
    }

    /// Audit T7: a store held by another `Store` is `InUse` (it was a `Db`
    /// text that callers searched for "in use"), with the same text as before.
    #[test]
    fn a_held_store_is_in_use_with_the_old_text() {
        let dir = temp("held");
        let first = Store::open(&dir).unwrap();
        let Err(e) = Store::open(&dir) else {
            panic!("a second open of a held store succeeded");
        };
        assert!(matches!(&e, Error::InUse(d) if d == &dir), "{e:?}");
        assert_eq!(
            e.to_string(),
            format!(
                "history store: {} is in use by another process",
                dir.display()
            )
        );
        drop(first);
        Store::open(&dir).unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn opens_in_v2_and_records_the_format() {
        let dir = temp("v2");
        let st = Store::open(&dir).unwrap();
        assert_eq!(st.dir(), dir.join("v2"));
        drop(st);
        assert!(dir.join("v2/index.redb").is_file());
        assert!(dir.join("v2/days").is_dir());
        assert!(!dir.join("index.redb").exists() && !dir.join("days").exists());
        let idx = Builder::new().open(dir.join("v2/index.redb")).unwrap();
        let r = idx.begin_read().unwrap();
        let meta = r.open_table(META).unwrap();
        assert_eq!(meta.get("format").unwrap().map(|v| v.value()), Some(2));
        drop(meta);
        drop(r);
        drop(idx);
        Store::open(&dir).unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn refuses_another_format() {
        let dir = temp("format");
        drop(Store::open(&dir).unwrap());
        {
            let idx = Builder::new().open(dir.join("v2/index.redb")).unwrap();
            let txn = idx.begin_write().unwrap();
            txn.open_table(META).unwrap().insert("format", 3).unwrap();
            txn.commit().unwrap();
        }
        let e = Store::open(&dir).err().unwrap();
        assert!(matches!(e, Error::Format(3)), "{e:?}");
        assert_eq!(
            e.to_string(),
            "history store: format 3, this broker reads format 2"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    /// An old store: `index.redb` and `days/` straight under the directory,
    /// with the table named `rows`.
    fn make_old_store(dir: &Path) {
        const OLD_ROWS: TableDefinition<(u32, u64), &[u8]> = TableDefinition::new("rows");
        std::fs::create_dir_all(dir.join("days")).unwrap();
        let idx = Builder::new().create(dir.join("index.redb")).unwrap();
        let txn = idx.begin_write().unwrap();
        txn.open_table(SERIES).unwrap().insert("wy/s/a", 1).unwrap();
        txn.commit().unwrap();
        let day = Builder::new()
            .create(dir.join("days/2026-11-10.redb"))
            .unwrap();
        let txn = day.begin_write().unwrap();
        txn.open_table(OLD_ROWS)
            .unwrap()
            .insert((1, 5), &b"x"[..])
            .unwrap();
        txn.commit().unwrap();
    }

    #[test]
    fn open_existing_refuses_an_empty_dir_and_an_old_store() {
        let dir = temp("existing");
        std::fs::create_dir_all(&dir).unwrap();
        assert!(matches!(Store::open_existing(&dir), Err(Error::Format(0))));
        assert!(
            std::fs::read_dir(&dir).unwrap().next().is_none(),
            "nothing is created"
        );
        make_old_store(&dir);
        assert!(matches!(Store::open_existing(&dir), Err(Error::Format(0))));
        assert!(!dir.join("v2").exists());
        // a v2 index without a format is refused too, and stays as it is
        std::fs::create_dir_all(dir.join("v2")).unwrap();
        drop(Builder::new().create(dir.join("v2/index.redb")).unwrap());
        assert!(matches!(Store::open_existing(&dir), Err(Error::Format(0))));
        std::fs::remove_dir_all(dir.join("v2")).unwrap();
        drop(Store::open(&dir).unwrap());
        assert!(Store::open_existing(&dir).is_ok());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn old_format_is_found_and_removed_without_touching_v2() {
        let dir = temp("old-format");
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!old_format_present(&dir));
        assert!(!remove_old_format(&dir).unwrap());
        make_old_store(&dir);
        let st = Store::open(&dir).unwrap();
        let a = st.series_id("wy/s/new", true).unwrap().unwrap();
        st.write(&[row(a, 1_000, 1.0)]).unwrap();
        drop(st);
        assert!(old_format_present(&dir));
        assert!(remove_old_format(&dir).unwrap());
        assert!(!dir.join("index.redb").exists() && !dir.join("days").exists());
        assert!(!old_format_present(&dir));
        assert!(!remove_old_format(&dir).unwrap());
        let st = Store::open_existing(&dir).unwrap();
        assert_eq!(st.read(a, 0, u64::MAX, 10).unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn copies_made_while_writing_open_as_a_store() {
        let dir = temp("copy");
        let st = Store::open(&dir).unwrap();
        let a = st.series_id("wy/s/downstream/m/a", true).unwrap().unwrap();
        let t0 = parse_iso("2026-11-10T10:00:00Z").unwrap();
        st.write(&[row(a, t0, 1.0), row(a, t0 + US_PER_DAY, 2.0)])
            .unwrap();
        st.set_sink_seq("pg", Some(1)).unwrap();
        let root = temp("copy-out");
        let out = root.join("v2");
        std::fs::create_dir_all(out.join("days")).unwrap();
        // days first, the index last; a write in between is not in the days
        // copied and does no harm in the index
        for day in st.days() {
            let dest = out.join("days").join(format!("{}.redb", day_name(day)));
            assert_eq!(st.copy_day(day, &dest).unwrap(), Some(1));
        }
        let b = st.series_id("wy/s/downstream/m/b", true).unwrap().unwrap();
        st.write(&[row(b, t0 + 5, 9.0)]).unwrap();
        st.copy_index(&out.join("index.redb")).unwrap();
        assert_eq!(st.copy_day(1, &out.join("none.redb")).unwrap(), None);
        let id = st.id();
        let last = st.last_seq();
        drop(st);
        let copy = Store::open(&root).unwrap();
        assert_eq!(copy.id(), id);
        assert_eq!(copy.read(a, 0, u64::MAX, 10).unwrap().len(), 2);
        assert_eq!(copy.read(b, 0, u64::MAX, 10).unwrap().len(), 0);
        assert_eq!(copy.sink_seq("pg").unwrap(), 1);
        // numbers go on above every one the original handed out
        copy.write(&[row(b, t0 + 6, 1.0)]).unwrap();
        assert!(copy.last_seq() > last);
    }

    #[test]
    fn series_before_spec_0_2_are_renamed() {
        let dir = temp("renamed");
        let id = {
            let st = Store::open(&dir).unwrap();
            let id = st.series_id("wy/s/down/m/p0", true).unwrap().unwrap();
            st.series_id("wy/s/sys/x", true).unwrap();
            id
        };
        let st = Store::open(&dir).unwrap();
        assert_eq!(
            st.series_id("wy/s/downstream/m/p0", false).unwrap(),
            Some(id)
        );
        assert_eq!(st.series_id("wy/s/down/m/p0", false).unwrap(), None);
        assert!(st.series_id("wy/s/sys/x", false).unwrap().is_some());
    }

    #[test]
    fn series_of_many_keys_in_one_commit() {
        let dir = temp("many");
        let old = {
            let st = Store::open(&dir).unwrap();
            st.series_id("wy/s/downstream/m/b", true).unwrap().unwrap()
        };
        let st = Store::open(&dir).unwrap();
        let keys: Vec<String> = ["a", "b", "c", "a"]
            .iter()
            .map(|k| format!("wy/s/downstream/m/{k}"))
            .collect();
        let ids = st.series_ids(&keys).unwrap();
        assert_eq!(ids[1], old, "a known key keeps its series");
        assert_eq!(ids[0], ids[3], "a key twice is one series");
        assert!(ids[0] != old && ids[2] != old && ids[0] != ids[2]);
        assert_eq!(st.series_count(), 3);
        drop(st);
        let st = Store::open(&dir).unwrap();
        assert_eq!(st.series_ids(&keys).unwrap(), ids, "kept across a reopen");
    }

    /// #148: a lookup of a known series (a history query on an async
    /// worker) does not wait for the commit of new series. Before, the
    /// creation held the map's lock across its commit.
    #[test]
    fn a_lookup_does_not_wait_for_a_creation() {
        let dir = temp("lookup");
        let st = Arc::new(Store::open(&dir).unwrap());
        let known = st.series_id("wy/s/downstream/m/a", true).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let other = st.clone();
        BEFORE_SERIES_COMMIT.with(|h| {
            *h.borrow_mut() = Some(Box::new(move |_: &Store| {
                std::thread::spawn(move || {
                    let _ = tx.send(other.series_id("wy/s/downstream/m/a", false));
                });
                let found = rx.recv_timeout(std::time::Duration::from_secs(5));
                assert_eq!(
                    found.ok().and_then(|r| r.ok()),
                    Some(known),
                    "a lookup during the commit"
                );
            }));
        });
        let keys: Vec<String> = (0..100)
            .map(|i| format!("wy/s/downstream/m/n{i}"))
            .collect();
        let ids = st.series_ids(&keys).unwrap();
        assert!(
            BEFORE_SERIES_COMMIT.with(|h| h.borrow().is_none()),
            "it ran"
        );
        assert_eq!(ids.len(), 100);
        assert!(ids.iter().all(|i| Some(*i) != known && *i > 0));
        assert_eq!(st.series_count(), 101);
        // two creators at once: one number per key
        let st2 = st.clone();
        let more: Vec<String> = (0..50).map(|i| format!("wy/s/downstream/m/x{i}")).collect();
        let other: Vec<String> = (0..50).map(|i| format!("wy/s/downstream/m/y{i}")).collect();
        let t = std::thread::spawn(move || st2.series_ids(&other).unwrap());
        let a = st.series_ids(&more).unwrap();
        let b = t.join().unwrap();
        let all: std::collections::HashSet<u32> = a.iter().chain(&b).copied().collect();
        assert_eq!(all.len(), 100, "no number given twice");
        assert_eq!(st.series_count(), 201);
    }

    #[test]
    fn rows_by_series_and_day() {
        let dir = temp("rows");
        let st = Store::open(&dir).unwrap();
        let a = st
            .series_id("wy/s/downstream/mock/a", true)
            .unwrap()
            .unwrap();
        let b = st
            .series_id("wy/s/downstream/mock/b", true)
            .unwrap()
            .unwrap();
        assert_ne!(a, b);
        assert_eq!(
            st.series_id("wy/s/downstream/mock/a", false).unwrap(),
            Some(a)
        );
        assert_eq!(st.series_id("wy/s/downstream/mock/c", false).unwrap(), None);
        let d1 = parse_iso("2026-10-21T23:59:59Z").unwrap();
        let d2 = parse_iso("2026-10-22T00:00:01Z").unwrap();
        st.write(&[row(a, d1, 1.0), row(a, d2, 2.0), row(b, d2, 9.0)])
            .unwrap();
        assert_eq!(st.days().len(), 2);
        let rows = st.read(a, 0, u64::MAX, 100).unwrap();
        assert_eq!(
            rows.iter().map(|r| (r.t, r.v.clone())).collect::<Vec<_>>(),
            [(d1, Value::Float(1.0)), (d2, Value::Float(2.0))]
        );
        assert_eq!(st.read(a, 0, u64::MAX, 1).unwrap().len(), 1);
        assert_eq!(st.read(a, d2, d2, 10).unwrap()[0].v, Value::Float(2.0));
        assert_eq!(st.edge(a, true).unwrap().unwrap().t, d2);
        assert_eq!(st.edge(a, false).unwrap().unwrap().t, d1);
        assert_eq!(st.edge(99, true).unwrap(), None);
        // same time replaces
        st.write(&[row(a, d2, 3.0)]).unwrap();
        assert_eq!(st.edge(a, true).unwrap().unwrap().v, Value::Float(3.0));
        // reopen: series and rows stay
        drop(st);
        let st = Store::open(&dir).unwrap();
        assert_eq!(
            st.series_id("wy/s/downstream/mock/b", false).unwrap(),
            Some(b)
        );
        assert_eq!(st.read(b, 0, u64::MAX, 10).unwrap().len(), 1);
        assert!(st.size_bytes() > 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    fn seqs(st: &Store, after: u64) -> Vec<(u64, u32, u64)> {
        let all = ChangeLimit {
            rows: 1000,
            bytes: usize::MAX,
        };
        st.changes(after, all, |_| true)
            .unwrap()
            .rows
            .into_iter()
            .map(|c| (c.seq, c.series, c.row.t))
            .collect()
    }

    /// Final review M4: a copy of the index records every day it has a
    /// range of as due, so a store restored from it opens without reading
    /// a day file, and its first seal finds the work.
    #[test]
    fn a_copied_index_records_its_days_due() {
        let dir = temp("copy-index-due");
        let st = Store::open(&dir).unwrap();
        let base = 20_400 * US_PER_DAY;
        let row = |day: u64, i: u64| {
            (
                1,
                base + day * US_PER_DAY + i,
                encode_row(&Value::Int(1), Quality::Good),
            )
        };
        for day in 0..3 {
            st.write(&[row(day, 1)]).unwrap();
        }
        // the first day sealed and packed whole: no longer due here
        st.seal(base + US_PER_DAY, usize::MAX).unwrap();
        let out = temp("copy-index-due-out");
        let v2 = out.join("v2");
        std::fs::create_dir_all(v2.join("days")).unwrap();
        for day in st.days() {
            let name = format!("{}.redb", crate::time::day_name(day));
            st.copy_day(day, &v2.join("days").join(name)).unwrap();
        }
        st.copy_index(&v2.join("index.redb")).unwrap();
        let n = DAY_FILES_OPENED.with(std::cell::Cell::get);
        let copy = Store::open(&out).unwrap();
        assert_eq!(
            DAY_FILES_OPENED.with(std::cell::Cell::get) - n,
            0,
            "open reads no day file"
        );
        assert_eq!(copy.due_days(), [20_400, 20_401, 20_402]);
        let rep = copy.seal(u64::MAX, usize::MAX).unwrap();
        assert_eq!(rep.spans, 2, "the two days with tail rows");
        assert!(copy.due_days().is_empty());
        let _ = std::fs::remove_dir_all(dir);
        let _ = std::fs::remove_dir_all(out);
    }

    /// Final review I1: a day file still in use elsewhere (a seal, a sink's
    /// read, a copy) is not closed by the cache: once more than `MAX_OPEN`
    /// other days were opened, the next write into it reuses the live
    /// handle (a second open of the file would be refused by redb's lock).
    #[test]
    fn a_day_in_use_is_not_evicted() {
        let dir = temp("day-in-use");
        let st = Store::open(&dir).unwrap();
        let base = 20_400 * US_PER_DAY;
        let row = |day: u64, i: u64| {
            (
                1,
                base + day * US_PER_DAY + i,
                encode_row(&Value::Int(1), Quality::Good),
            )
        };
        st.write(&[row(0, 1)]).unwrap();
        let held = st.day(20_400, false).unwrap().unwrap();
        for day in 1..=(MAX_OPEN as u64 + 5) {
            st.write(&[row(day, 1)]).unwrap();
        }
        assert!(st.open_files() > MAX_OPEN, "the held day stays open");
        st.write(&[row(0, 2)]).unwrap();
        assert_eq!(
            st.read(1, base, base + US_PER_DAY - 1, 10).unwrap().len(),
            2
        );
        drop(held);
        // once nobody holds it, it is evicted like any other
        for day in 100..(100 + MAX_OPEN as u64 + 1) {
            st.write(&[row(day, 1)]).unwrap();
        }
        assert_eq!(st.open_files(), MAX_OPEN + 1, "the index and MAX_OPEN days");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Review HS-2: many day files, small batches: the merge with early stops gives the same
    /// rows as reading every day whole, batch after batch.
    #[test]
    fn changes_over_many_days_stop_early_and_stay_in_order() {
        let dir = temp("manydays");
        let st = Store::open(&dir).unwrap();
        let day0 = parse_iso("2026-09-01T10:00:00Z").unwrap();
        // 12 days, 5 rows each, written day by day, then a late row into every day
        for d in 0..12u64 {
            let rows: Vec<_> = (0..5)
                .map(|i| {
                    row(
                        1,
                        day0 + d * US_PER_DAY + i * 1_000_000,
                        (d * 10 + i) as f64,
                    )
                })
                .collect();
            st.write(&rows).unwrap();
        }
        let late: Vec<_> = (0..12u64)
            .map(|d| row(2, day0 + d * US_PER_DAY, 0.0))
            .collect();
        st.write(&late).unwrap();
        let want = seqs(&st, 0);
        assert_eq!(want.len(), 72);
        assert!(want.windows(2).all(|w| w[0].0 < w[1].0));
        let mut got = Vec::new();
        let mut after = 0;
        loop {
            let b = st
                .changes(
                    after,
                    ChangeLimit {
                        rows: 7,
                        bytes: usize::MAX,
                    },
                    |_| true,
                )
                .unwrap();
            if b.rows.is_empty() {
                break;
            }
            assert!(b.rows.len() <= 7);
            got.extend(b.rows.into_iter().map(|c| (c.seq, c.series, c.row.t)));
            after = b.next;
        }
        assert_eq!(got, want);
        let _ = std::fs::remove_dir_all(&dir);
        // one row larger than the byte bound, more rows after it on the same day (automated
        // review of 0427ce5): the cursor stops after the big row, never skips the rest
        let dir = temp("bigrow");
        let st = Store::open(&dir).unwrap();
        for d in 0..3u64 {
            let rows: Vec<_> = (0..3)
                .map(|i| row(1, day0 + d * US_PER_DAY + i * 1_000_000, i as f64))
                .collect();
            st.write(&rows).unwrap();
        }
        st.write(&[row(2, day0, 0.0)]).unwrap();
        let want = seqs(&st, 0);
        assert_eq!(want.len(), 10);
        let mut got = Vec::new();
        let mut after = 0;
        loop {
            let b = st
                .changes(after, ChangeLimit { rows: 50, bytes: 1 }, |_| true)
                .unwrap();
            if b.rows.is_empty() {
                break;
            }
            assert_eq!(b.rows.len(), 1, "one row past the byte bound");
            got.extend(b.rows.into_iter().map(|c| (c.seq, c.series, c.row.t)));
            after = b.next;
        }
        assert_eq!(got, want);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn journal_numbers_every_write_in_order() {
        let dir = temp("journal");
        let st = Store::open(&dir).unwrap();
        assert_eq!(st.last_seq(), 0);
        let (a, b) = (1, 2);
        let d1 = parse_iso("2026-10-21T10:00:00Z").unwrap();
        let d2 = parse_iso("2026-10-22T10:00:00Z").unwrap();
        st.write(&[row(a, d2, 1.0), row(a, d1, 2.0), row(b, d2, 3.0)])
            .unwrap();
        // day order first: the earlier day's row has the lower number
        assert_eq!(seqs(&st, 0), [(1, a, d1), (2, a, d2), (3, b, d2)]);
        assert_eq!(st.last_seq(), 3);
        let day1 = (d1 / US_PER_DAY) as i64;
        assert_eq!(st.day_seq(day1), Some((1, 1)));
        // a cursor at the end sees nothing
        assert!(seqs(&st, 3).is_empty());
        // a late row into the earlier day, and a row written again: both
        // come after the cursor
        st.write(&[row(b, d1, 4.0)]).unwrap();
        st.write(&[row(a, d2, 5.0)]).unwrap();
        assert_eq!(seqs(&st, 3), [(4, b, d1), (5, a, d2)]);
        assert_eq!(st.day_seq(day1), Some((1, 4)));
        // the row written again carries its new value under both numbers
        let v = |after| {
            st.changes(
                after,
                ChangeLimit {
                    rows: 10,
                    bytes: usize::MAX,
                },
                |s| s == a,
            )
            .unwrap()
            .rows
            .into_iter()
            .map(|c| (c.seq, c.row.v))
            .collect::<Vec<_>>()
        };
        assert_eq!(
            v(0),
            [
                (1, Value::Float(2.0)),
                (2, Value::Float(5.0)),
                (5, Value::Float(5.0))
            ]
        );
        // bounds: rows, and bytes (at least one row)
        let one = ChangeLimit {
            rows: 2,
            bytes: usize::MAX,
        };
        let cut = st.changes(0, one, |_| true).unwrap();
        assert_eq!(
            (cut.rows.len(), cut.next),
            (2, 2),
            "a cut batch goes on after its last row"
        );
        let tiny = ChangeLimit { rows: 10, bytes: 1 };
        let small = st.changes(0, tiny, |_| true).unwrap();
        assert_eq!((small.rows.len(), small.next), (1, 1));
        // a whole batch, and one with nothing wanted: on after everything
        let all = ChangeLimit {
            rows: 10,
            bytes: usize::MAX,
        };
        assert_eq!(st.changes(0, all, |_| true).unwrap().next, 5);
        let none = st.changes(0, all, |_| false).unwrap();
        assert_eq!((none.rows.len(), none.next), (0, 5));
        assert_eq!(st.changes(5, all, |_| true).unwrap().next, 5);
        assert_eq!(st.count_changes(day1, 0, |_| true).unwrap(), 2);
        assert_eq!(st.count_changes(day1, 0, |s| s == a).unwrap(), 1);
        assert_eq!(st.count_changes(day1, 1, |_| true).unwrap(), 1);
        // sink cursors
        assert_eq!(st.sink_seq("s").unwrap(), 0);
        st.set_sink_seq("s", Some(4)).unwrap();
        assert_eq!(st.sink_seq("s").unwrap(), 4);
        st.set_sink_seq("t", Some(2)).unwrap();
        assert_eq!(
            st.sink_seqs().unwrap(),
            vec![("s".to_owned(), 4), ("t".to_owned(), 2)]
        );
        st.set_sink_seq("t", None).unwrap();
        // reopen: numbers go on above the last one, ranges stay
        drop(st);
        let st = Store::open(&dir).unwrap();
        assert!(st.last_seq() >= 5);
        assert_eq!(st.day_seq(day1), Some((1, 4)));
        assert_eq!(st.sink_seq("s").unwrap(), 4);
        st.set_sink_seq("s", None).unwrap();
        assert_eq!(st.sink_seq("s").unwrap(), 0);
        st.write(&[row(b, d2, 6.0)]).unwrap();
        let after = seqs(&st, 5);
        assert_eq!(after.len(), 1);
        assert!(after[0].0 > 5, "{after:?}");
        // a purged row is skipped; a removed day loses its range
        st.purge(Some(b), d1, d1).unwrap();
        assert_eq!(seqs(&st, 3), [(5, a, d2), (after[0].0, b, d2)]);
        st.purge(
            None,
            day1 as u64 * US_PER_DAY,
            (day1 as u64 + 1) * US_PER_DAY - 1,
        )
        .unwrap();
        assert_eq!(st.day_seq(day1), None);
        assert_eq!(seqs(&st, 0).first().map(|c| c.0), Some(2));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn purge_deletes_rows_and_whole_days() {
        let dir = temp("purge");
        let st = Store::open(&dir).unwrap();
        let a = st.series_id("a", true).unwrap().unwrap();
        let b = st.series_id("b", true).unwrap().unwrap();
        let day0 = parse_iso("2026-10-20").unwrap();
        let mut rows = Vec::new();
        for d in 0..3 {
            for h in 0..4 {
                let t = day0 + d * US_PER_DAY + h * 3_600_000_000;
                rows.push(row(a, t, h as f64));
                rows.push(row(b, t, h as f64));
            }
        }
        st.write(&rows).unwrap();
        assert_eq!(st.days().len(), 3);
        // one series, one hour
        assert_eq!(st.purge(Some(a), day0, day0 + 1).unwrap(), 1);
        assert_eq!(st.read(a, 0, u64::MAX, 100).unwrap().len(), 11);
        assert_eq!(st.read(b, 0, u64::MAX, 100).unwrap().len(), 12);
        // every series, the whole first day: the file goes
        assert_eq!(st.purge(None, day0, day0 + US_PER_DAY - 1).unwrap(), 7);
        assert_eq!(st.days().len(), 2);
        // the oldest day
        let (day, n) = st.drop_oldest_day().unwrap().unwrap();
        assert_eq!((day, n), ((day0 / US_PER_DAY) as i64 + 1, 8));
        // a day left empty goes as a file
        let last = day0 + 2 * US_PER_DAY;
        st.purge(Some(a), last, last + US_PER_DAY).unwrap();
        st.purge(Some(b), last, last + US_PER_DAY).unwrap();
        assert!(st.days().is_empty());
        assert_eq!(st.drop_oldest_day().unwrap(), None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
