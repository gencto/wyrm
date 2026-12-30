//! Warm standby (ADR 0036, option 3): what the active broker hands its
//! standby over the peer link, from one queryable on
//! `wy/<site>/sys/replication/**` that the ACL opens to the CN
//! `standby:<site>` alone.
//!
//! Stage A:
//! * `wal/<store>/<after>/<max>`: the records of one control-plane WAL
//!   after LSN `after` (`state`: the registry, `flows`, `users`: the
//!   gateway's users), with the chain MAC at `after` and the last LSN:
//!   `{chain, last, records: [[lsn, mac, op], …]}`. The standby checks every
//!   record against its own chain with the shared key.
//!
//! Stage B, files and the broker storage:
//! * `files`: `[{name, len, mtime}]` of every replicated file (see
//!   [`files_of`]): `secrets.bin`, the seed's `seed.done` and
//!   `seed.progress.json`, `links/<id>/token`, the links' private
//!   data (`links/<id>/data/**`: portable stores, framework trees, the
//!   agent's store) and the installed packages (`packages/**`). The list is
//!   complete: a file not in it is gone.
//! * `file/<offset>/<len>/<name>`: one part of a file, `{name, offset,
//!   total, sha256?, sealed}`; `sha256` of the whole file comes with the
//!   first part. Every part is sealed with a key derived from
//!   `secrets.key` (both brokers hold it): the peer link is mTLS, and still
//!   no secret crosses it in clear.
//! * `storage/<epoch>/<since>/<max>`: the broker storage's changes after
//!   revision `since` of `epoch` (`wyrm_storage::Store::changes_since`):
//!   `{epoch, rev, full, put: [[path, rec]], delete: [path]}`.
//!
//! Stage C, the historian:
//! * `history/<after>/<max>`: the historian's change journal after `seq`
//!   `after` (`wyrm_history::Store::changes`, every series), as
//!   `{id, next, last, rows: [[seq, key, t, v, q], …]}`; `id` is the store's
//!   identity, so a standby keys its cursor by it; `sinks: {name: seq}`
//!   carries the confirmed cursor of every history sink, which the standby
//!   translates into its own journal numbers.
//!
//! A healed split: the former active, now following, moves aside what it
//! wrote while the other side was active too (a forked WAL, files the
//! active does not hold, a storage tree that differs) and reports each set
//! once with `forked/<t_ms>/<what>/<count>/<n>`: `what` = `state`,
//! `flows`, `users` (`count` WAL records, moved to `<dir>.stale.<n>`),
//! `files` or `storage` (`count` files or paths, moved to
//! `standby/stale/<t_ms>/`). The active writes one `standby_forked` audit
//! record per report and counts them in `sys/standby_forks`.
//!
//! Each `wal/state` query tells how far the standby is: `sys/standby_connected`
//! and `sys/standby_lag` show it.
//!
//! Terms (amendment 2026-12-16): every `wal/state` page carries the active's
//! `term`, the number of its promotion ([`TERM_FILE`]); the standby keeps the
//! highest it saw, and a promotion takes the next one. `term` answers
//! `{term}` alone: an active broker of a pair asks its peer for it, and the
//! one with the lower term (on a tie, the one that is not primary) steps
//! down. A process link refuses a broker whose term is lower than one it
//! has served (`hello` carries it).
//!
//! Every `wal/state` page also carries `update_seen`, the highest sequence of a
//! releases index the active has read (ADR 0048), and `links_seen`, that of a links index
//! (ADR 0083); the standby raises its own to them.

use super::seed::{SEED_DONE, SEED_PROGRESS};
use super::*;
use wyrm_core::decode::{self, ArgValue, DecodeError, Record};
use wyrm_state::replicate::records_after;
use zeroize::Zeroizing;

/// Most records in one answer.
pub const MAX_RECORDS: usize = 512;
/// Most storage paths in one answer.
pub const MAX_STORAGE_PATHS: usize = 500;
/// Most history rows in one answer, and their stored bytes.
pub const MAX_HISTORY_ROWS: usize = 2000;
pub const MAX_HISTORY_BYTES: usize = 4 << 20;
/// Longest part of a file in one answer.
pub const PART_LEN: u64 = 1 << 20;
/// Files larger than this are not replicated (a package asset, an upload
/// spool): they are listed with their size and skipped by the standby.
pub const MAX_FILE_LEN: u64 = 64 << 20;
/// Most files listed.
pub const MAX_FILES: usize = 50_000;

/// A standby counts as connected while its last query is younger than this.
pub const SEEN_FOR: Duration = Duration::from_secs(15);

/// The key of the registry page that carries the active's hold: until this
/// time (unix ms) the standby does not count it as away (it rebuilds its
/// router and its listeners are closed).
pub const HOLD_UNTIL: &str = "hold_until";

/// The key of the registry page, and of the `term` answer, that carries the
/// active's term (ADR 0036, amendment 2026-12-16).
pub const TERM: &str = "term";

/// Where a broker of a standby pair keeps its term: the number of the last
/// promotion it knows of, its own or one the active's pages carried. Not
/// replicated as a file (each host keeps its own), never a secret.
pub const TERM_FILE: &str = "standby/term";

/// The term of a broker of a pair (0: none was ever promoted here, or a
/// broker without a standby). An unreadable file counts as 0: a promotion
/// then starts above what the active's pages bring.
pub fn read_term(data_dir: &Path) -> u64 {
    std::fs::read_to_string(data_dir.join(TERM_FILE))
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

/// Keep `term` (written to a new file, synced and renamed into place).
pub fn write_term(data_dir: &Path, term: u64) -> std::io::Result<()> {
    crate::secret::write_private(&data_dir.join(TERM_FILE), term.to_string().as_bytes())
}

/// The prefix of the cursor a standby keeps of an active's journal in its
/// own historian store (`standby-<id>`): not a sink of the site, never
/// carried over.
pub const STANDBY_SINK: &str = "standby-";

/// When the standby last asked for the registry WAL, and how far behind it was.
#[derive(Debug, Clone, Copy)]
pub struct StandbySeen {
    pub at: std::time::Instant,
    /// The standby's LSN of the registry WAL.
    pub lsn: u64,
    /// Records of the registry WAL it had not received.
    pub lag: u64,
}

/// `wy/<site>/sys/replication`.
pub fn replication_key(site: &str) -> String {
    format!("wy/{site}/sys/replication")
}

/// The key the files travel under: derived from `secrets.key`, which both
/// brokers hold from the key bundle.
pub fn file_key(secrets_key: &[u8]) -> Zeroizing<[u8; 32]> {
    Zeroizing::new(wyrm_core::hex::sha256_parts(&[
        b"wyrm-replication-files",
        secrets_key,
    ]))
}

/// One replicated file as listed: its name relative to `data_dir`, length
/// and modification time (ns since the epoch, 0 when unknown).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    pub name: String,
    pub len: u64,
    pub mtime: u64,
    /// The owner may execute it (a package's entry script or binary).
    pub exec: bool,
}

fn is_exec(m: &std::fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        m.permissions().mode() & 0o100 != 0
    }
    #[cfg(not(unix))]
    {
        let _ = m;
        false
    }
}

fn mtime_ns(m: &std::fs::Metadata) -> u64 {
    // nanoseconds until 2554 fit; a time before 1970 or past that reads as 0 (no mtime)
    m.modified()
        .ok()
        .and_then(wyrm_core::clock::unix)
        .and_then(|d| u64::try_from(d.as_nanos()).ok())
        .unwrap_or(0)
}

/// A directory entry name that is being written or is scratch: left out.
pub(super) fn skipped(name: &str) -> bool {
    name.ends_with(".tmp")
        || name.starts_with(".tmp")
        || name == "tmp"
        || name == "uploads"
        || name == "agent.next"
        || name == "LOCK"
}

pub(super) fn walk(root: &Path, rel: &str, out: &mut Vec<FileEntry>) {
    let Ok(dir) = std::fs::read_dir(root.join(rel)) else {
        return;
    };
    let mut entries: Vec<_> = dir.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        if out.len() >= MAX_FILES {
            return;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        if skipped(&name) {
            continue;
        }
        let Ok(meta) = e.metadata() else { continue };
        let path = if rel.is_empty() {
            name
        } else {
            format!("{rel}/{name}")
        };
        if meta.is_dir() {
            walk(root, &path, out);
        } else if meta.is_file() {
            out.push(FileEntry {
                name: path,
                len: meta.len(),
                mtime: mtime_ns(&meta),
                exec: is_exec(&meta),
            });
        }
    }
}

/// The file `name` of `data_dir` itself into `out`, when it is there.
fn top_file(data_dir: &Path, name: &str, out: &mut Vec<FileEntry>) {
    if let Ok(meta) = std::fs::metadata(data_dir.join(name)) {
        if meta.is_file() {
            out.push(FileEntry {
                name: name.to_owned(),
                len: meta.len(),
                mtime: mtime_ns(&meta),
                exec: false,
            });
        }
    }
}

/// The replicated files under `data_dir`, by name relative to it, sorted:
/// `secrets.bin`, the seed's `seed.done` and `seed.progress.json` (ADR 0051
/// §1: a promoted standby goes on with the seed where the active was, and
/// never runs a finished one again), every `links/<id>/token` and
/// `links/<id>/data/**`, and `packages/**`. Scratch names ([`skipped`])
/// are left out.
pub fn files_of(data_dir: &Path) -> Vec<FileEntry> {
    let mut out = Vec::new();
    top_file(data_dir, "secrets.bin", &mut out);
    top_file(data_dir, SEED_DONE, &mut out);
    top_file(data_dir, SEED_PROGRESS, &mut out);
    if let Ok(links) = std::fs::read_dir(data_dir.join("links")) {
        let mut ids: Vec<String> = links
            .flatten()
            .filter(|e| e.path().is_dir())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|id| wyrm_core::keyspace::validate_segment(id).is_ok())
            .collect();
        ids.sort();
        for id in ids {
            let token = format!("links/{id}/token");
            if let Ok(meta) = std::fs::metadata(data_dir.join(&token)) {
                if meta.is_file() {
                    out.push(FileEntry {
                        name: token,
                        len: meta.len(),
                        mtime: mtime_ns(&meta),
                        exec: false,
                    });
                }
            }
            walk(data_dir, &format!("links/{id}/data"), &mut out);
        }
    }
    walk(data_dir, "packages", &mut out);
    out
}

/// `true` for a name [`files_of`] may give: no other file is served or
/// written. Every segment is a plain name (no `.`, `..`, separators).
pub fn is_file_name(name: &str) -> bool {
    let segs: Vec<&str> = name.split('/').collect();
    if segs
        .iter()
        .any(|s| s.is_empty() || *s == "." || *s == ".." || s.contains('\\') || skipped(s))
    {
        return false;
    }
    match segs.as_slice() {
        ["secrets.bin" | SEED_DONE | SEED_PROGRESS] => true,
        ["links", id, "token"] => wyrm_core::keyspace::validate_segment(id).is_ok(),
        ["links", id, "data", _, ..] => wyrm_core::keyspace::validate_segment(id).is_ok(),
        ["packages", _, ..] => true,
        _ => false,
    }
}

/// A page of one WAL as a value: `{chain, last, records: [[lsn, mac, op], …]}`.
pub fn page_value(page: &wyrm_state::replicate::Page) -> Value {
    Value::Map(page_map(page))
}

/// The fields of [`page_value`], for the registry page to add the active's
/// hold and term to.
fn page_map(page: &wyrm_state::replicate::Page) -> BTreeMap<String, Value> {
    BTreeMap::from([
        ("chain".to_owned(), Value::Bytes(page.chain.to_vec())),
        ("last".to_owned(), Value::UInt(page.last)),
        (
            "records".to_owned(),
            Value::Array(
                page.records
                    .iter()
                    .map(|r| {
                        Value::Array(vec![
                            Value::UInt(r.lsn),
                            Value::Bytes(r.mac.to_vec()),
                            Value::Bytes(r.payload.clone()),
                        ])
                    })
                    .collect(),
            ),
        ),
    ])
}

/// The page a value of [`page_value`] holds; a field of the wrong type is
/// refused with its path. Names this build does not read are left (a newer
/// active may send more).
pub fn parse_page(v: Value) -> Result<wyrm_state::replicate::Page, DecodeError> {
    let mut r = Record::new(v)?;
    Ok(wyrm_state::replicate::Page {
        chain: r.req_with("chain", decode::byte_array::<32>)?,
        last: r.req("last")?,
        records: r.req_list("records", |path, e| {
            let [lsn, mac, payload] = decode::row(&path, e, "[lsn, mac, payload]")?;
            Ok(wyrm_state::replicate::RawRecord {
                lsn: decode::slot(&path, 0, lsn, u64::from_value)?,
                mac: decode::slot(&path, 1, mac, decode::byte_array::<32>)?,
                payload: decode::slot(&path, 2, payload, Vec::<u8>::from_value)?,
            })
        })?,
    })
}

/// The file list as a value: `[{name, len, mtime}]`.
pub fn files_value(files: &[FileEntry]) -> Value {
    Value::Array(
        files
            .iter()
            .map(|f| {
                Value::Map(BTreeMap::from([
                    ("name".to_owned(), Value::from(f.name.clone())),
                    ("len".to_owned(), Value::UInt(f.len)),
                    ("mtime".to_owned(), Value::UInt(f.mtime)),
                    ("exec".to_owned(), Value::Bool(f.exec)),
                ]))
            })
            .collect(),
    )
}

/// What [`files_value`] made; entries with a name this side would not
/// serve are dropped. `exec` is absent from an active before it was sent:
/// not executable.
pub fn parse_files(v: Value) -> Result<Vec<FileEntry>, DecodeError> {
    let all = decode::list("files", v, |path, e| {
        let mut m = Record::at(path, e)?;
        Ok(FileEntry {
            name: m.req("name")?,
            len: m.req("len")?,
            mtime: m.req("mtime")?,
            exec: m.or("exec", false)?,
        })
    })?;
    Ok(all.into_iter().filter(|f| is_file_name(&f.name)).collect())
}

/// One part of a file as a value.
pub struct FilePart {
    pub name: String,
    pub offset: u64,
    pub total: u64,
    /// SHA-256 of the whole file, with the first part.
    pub sha256: Option<Vec<u8>>,
    pub sealed: Vec<u8>,
}

pub fn parse_part(v: Value) -> Result<FilePart, DecodeError> {
    let mut r = Record::new(v)?;
    Ok(FilePart {
        name: r.req("name")?,
        offset: r.req("offset")?,
        total: r.req("total")?,
        sha256: r.opt("sha256")?,
        sealed: r.req("sealed")?,
    })
}

/// The storage changes as a value.
pub fn changes_value(c: &wyrm_storage::Changes) -> Value {
    Value::Map(BTreeMap::from([
        ("epoch".to_owned(), Value::UInt(c.epoch)),
        ("rev".to_owned(), Value::UInt(c.rev)),
        ("full".to_owned(), Value::Bool(c.full)),
        (
            "put".to_owned(),
            Value::Array(
                c.put
                    .iter()
                    .map(|(p, r)| {
                        Value::Array(vec![Value::from(p.clone()), Value::Bytes(r.to_bytes())])
                    })
                    .collect(),
            ),
        ),
        (
            "delete".to_owned(),
            Value::Array(c.delete.iter().map(|p| Value::from(p.clone())).collect()),
        ),
    ]))
}

/// What [`changes_value`] made (also the storage tree of a backup).
pub fn parse_changes(v: Value) -> Result<wyrm_storage::Changes, DecodeError> {
    let mut r = Record::new(v)?;
    Ok(wyrm_storage::Changes {
        epoch: r.req("epoch")?,
        rev: r.req("rev")?,
        full: r.req("full")?,
        put: r.req_list("put", |path, e| {
            let [node, rec] = decode::row(&path, e, "[path, record]")?;
            let node = decode::slot(&path, 0, node, String::from_value)?;
            let rec = decode::slot(&path, 1, rec, Vec::<u8>::from_value)?;
            let at = format!("{path}[1]");
            let rec = wyrm_storage::Rec::from_bytes(&rec).map_err(|e| match e {
                wyrm_storage::RecError::Field(e) => DecodeError::new(
                    match e.path.is_empty() {
                        true => at.clone(),
                        false => format!("{at}.{}", e.path),
                    },
                    e.fault,
                ),
                // the page names where; the log says why
                wyrm_storage::RecError::Cbor(cause) => {
                    tracing::warn!("storage changes: {at}: not CBOR: {cause}");
                    DecodeError::new(at.clone(), decode::Fault::Type("a storage record"))
                }
            })?;
            Ok((node, rec))
        })?,
        delete: r.req_list("delete", |path, e| decode::item(&path, e))?,
    })
}

/// One page of the historian's journal.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryPage {
    pub id: u64,
    pub next: u64,
    pub last: u64,
    /// `(seq, key, t, v, q)`.
    pub rows: Vec<(u64, String, u64, Value, Quality)>,
    /// The confirmed cursor of every history sink on the active (in its
    /// journal numbers; `standby-*` names left out), so the standby can
    /// carry them over; `None` from an active that does not send them.
    pub sinks: Option<Vec<(String, u64)>>,
}

pub fn history_value(p: &HistoryPage) -> Value {
    let mut m = BTreeMap::from([
        ("id".to_owned(), Value::UInt(p.id)),
        ("next".to_owned(), Value::UInt(p.next)),
        ("last".to_owned(), Value::UInt(p.last)),
        (
            "rows".to_owned(),
            Value::Array(
                p.rows
                    .iter()
                    .map(|(seq, key, t, v, q)| {
                        Value::Array(vec![
                            Value::UInt(*seq),
                            Value::from(key.clone()),
                            Value::UInt(*t),
                            v.clone(),
                            Value::UInt(q.code().into()),
                        ])
                    })
                    .collect(),
            ),
        ),
    ]);
    if let Some(sinks) = &p.sinks {
        m.insert(
            "sinks".to_owned(),
            Value::Map(
                sinks
                    .iter()
                    .map(|(n, s)| (n.clone(), Value::UInt(*s)))
                    .collect(),
            ),
        );
    }
    Value::Map(m)
}

/// What [`history_value`] made. `sinks` is absent from an active before
/// it sent them: `None`, which is not the empty list.
pub fn parse_history(v: Value) -> Result<HistoryPage, DecodeError> {
    let mut r = Record::new(v)?;
    let sinks = match r.has("sinks") {
        true => Some(r.req_entries::<u64>("sinks")?.into_iter().collect()),
        false => None,
    };
    Ok(HistoryPage {
        id: r.req("id")?,
        next: r.req("next")?,
        last: r.req("last")?,
        rows: r.req_list("rows", |path, e| {
            let [seq, key, t, v, q] = decode::row(&path, e, "[seq, key, t, v, q]")?;
            Ok((
                decode::slot(&path, 0, seq, u64::from_value)?,
                decode::slot(&path, 1, key, String::from_value)?,
                decode::slot(&path, 2, t, u64::from_value)?,
                v,
                decode::slot(&path, 4, q, decode::code::<Quality>)?,
            ))
        })?,
        sinks,
    })
}

/// One part of a file: its total length, the bytes `[offset, offset +
/// len)`, and with the first part the SHA-256 of the whole file (read
/// through once, in blocks). Later parts read only their own range.
/// A part as [`read_part`] gives it: the file's total length, the part's
/// bytes, and the whole file's SHA-256 with the first part.
type Part = (u64, Vec<u8>, Option<Vec<u8>>);

/// A part of the replicated file `name` under `data_dir`. A link owns its
/// `links/<id>/data` and may run: the file is opened through no symlink
/// (`nofollow::open_under`), so a name swapped for a link to another file
/// since the listing is refused, never sent to the standby as link data.
fn read_part(data_dir: &Path, name: &str, offset: u64, len: u64) -> Result<Part, String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = crate::nofollow::open_under(data_dir, name)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("{name}: not found"))?;
    let total = f.metadata().map_err(|e| e.to_string())?.len();
    if total > MAX_FILE_LEN {
        return Err("file too large to replicate".into());
    }
    let digest = if offset == 0 {
        let (sum, _) = wyrm_core::hex::sha256_reader(&mut f).map_err(|e| e.to_string())?;
        Some(sum.to_vec())
    } else {
        None
    };
    let start = offset.min(total);
    let want = len.min(total - start) as usize;
    f.seek(SeekFrom::Start(start)).map_err(|e| e.to_string())?;
    let mut part = vec![0u8; want];
    f.read_exact(&mut part).map_err(|e| e.to_string())?;
    Ok((total, part, digest))
}

/// The audit detail of a `forked` report, `None` for an unknown set.
pub fn fork_detail(what: &str, count: u64, n: u32, t_ms: u64) -> Option<String> {
    Some(match what {
        "files" | "storage" => {
            format!(
            "the standby, active before, moved aside {count} {} that differ from this broker's \
             to standby/stale/{t_ms}/ in its data_dir: its own writes from while it was active, \
             or older copies (ADR 0036)",
            if what == "files" { "files" } else { "storage paths" }
        )
        }
        _ => {
            let dir = ControlStore::followed(what)?.dir();
            format!(
                "the standby moved aside its {what} WAL ({count} records, forked from this \
                 broker's) to {dir}.stale.{n} in its data_dir: records it wrote while both brokers \
                 were active (a healed split, ADR 0036)"
            )
        }
    })
}

/// How many fork reports the active remembers to drop a repeated one.
const FORKS_REMEMBERED: usize = 64;

fn error_value(why: &str) -> Value {
    Value::Map(BTreeMap::from([("error".to_owned(), Value::from(why))]))
}

impl Control {
    /// This broker's term (ADR 0036, amendment 2026-12-16), read from
    /// [`TERM_FILE`] when it opened: 0 for a broker without a standby.
    pub fn broker_term(&self) -> u64 {
        self.term
    }

    /// The standby's last registry query, if any.
    pub fn standby_seen(&self) -> Option<StandbySeen> {
        *self.standby_seen.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn note_standby(&self, lsn: u64, last: u64) {
        *self.standby_seen.lock().unwrap_or_else(|p| p.into_inner()) = Some(StandbySeen {
            at: std::time::Instant::now(),
            lsn,
            lag: last.saturating_sub(lsn),
        });
    }

    /// Until when this broker holds the arbiters' lease (ADR 0036), as its
    /// daemon's owner keeps it; `None`: no arbiters, or not held.
    pub fn set_arbiter_lease(&self, until: Option<std::time::Instant>) {
        *self.arbiter_lease.lock().unwrap_or_else(|p| p.into_inner()) = until;
    }

    /// Seconds left of the arbiters' lease (`sys/arbiter_lease_s`).
    pub fn arbiter_lease_s(&self) -> f64 {
        self.arbiter_lease
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .map_or(0.0, |u| {
                u.saturating_duration_since(std::time::Instant::now())
                    .as_secs_f64()
            })
    }

    /// Sets of records the standby moved aside after a healed split and
    /// reported to this broker (`sys/standby_forks`).
    pub fn standby_forks(&self) -> u64 {
        self.standby_forks
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .0
    }

    /// One `forked` report: an audit record, once per `(t, what)` (the
    /// standby sends a report again until it has an answer).
    fn note_fork(&self, t: u64, what: &str, detail: &str) {
        {
            let mut f = self.standby_forks.lock().unwrap_or_else(|p| p.into_inner());
            let id = (t, what.to_owned());
            if f.1.contains(&id) {
                return;
            }
            if f.1.len() >= FORKS_REMEMBERED {
                f.1.pop_front();
            }
            f.1.push_back(id);
            f.0 += 1;
        }
        warn!(set = what, "{detail}");
        self.record("system", AuditOp::StandbyForked, what, Status::Ok, detail);
    }

    /// Ask the standby to wait for `d` (the router is about to be rebuilt).
    pub fn hold_standby(&self, d: Duration) {
        let until =
            u64::try_from((wyrm_core::clock::since_epoch() + d).as_millis()).unwrap_or(u64::MAX);
        self.standby_hold
            .store(until, std::sync::atomic::Ordering::SeqCst);
    }

    /// The router is up again: no hold.
    pub fn release_standby(&self) {
        self.standby_hold
            .store(0, std::sync::atomic::Ordering::SeqCst);
    }

    /// A standby asked within the last `d`.
    pub fn standby_recent(&self, d: Duration) -> bool {
        self.standby_seen().is_some_and(|s| s.at.elapsed() < d)
    }

    /// The broker storage, for the standby to follow (set by the daemon).
    pub fn set_storage(&self, storage: &Arc<wyrm_storage::Store>) {
        *self.storage.lock().unwrap_or_else(|p| p.into_inner()) = Arc::downgrade(storage);
    }

    pub(super) fn storage(&self) -> Option<Arc<wyrm_storage::Store>> {
        self.storage
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .upgrade()
    }

    /// Answer one replication query by its suffix under `sys/replication/`.
    fn replication_answer(&self, suffix: &str, file_key: &[u8; 32]) -> Value {
        let d = &self.cfg.data_dir;
        let parts: Vec<&str> = suffix.split('/').collect();
        match parts.as_slice() {
            ["wal", store, after, max] => {
                let Some(store) = ControlStore::followed(store) else {
                    return error_value("unknown store");
                };
                let dir = store.dir();
                let (Ok(after), Ok(max)) = (after.parse::<u64>(), max.parse::<usize>()) else {
                    return error_value("after and max: numbers");
                };
                match records_after(&d.join(dir), after, max.clamp(1, MAX_RECORDS)) {
                    Ok(page) => {
                        let mut m = page_map(&page);
                        if store == ControlStore::Registry {
                            self.note_standby(after, page.last);
                            let hold = self.standby_hold.load(std::sync::atomic::Ordering::SeqCst);
                            if hold != 0 {
                                m.insert(HOLD_UNTIL.to_owned(), Value::UInt(hold));
                            }
                            m.insert(TERM.to_owned(), Value::UInt(self.broker_term()));
                            // one that cannot be told is this host's to put right
                            if let Ok(seen) = crate::release::seen_sequence(d) {
                                m.insert(crate::release::SEEN_NAME.to_owned(), Value::UInt(seen));
                            }
                            if let Ok(seen) = crate::release::links_seen(d) {
                                let name = crate::release::LINKS_SEEN_NAME;
                                m.insert(name.to_owned(), Value::UInt(seen));
                            }
                        }
                        Value::Map(m)
                    }
                    Err(e) => error_value(&e.to_string()),
                }
            }
            ["term"] => Value::Map(BTreeMap::from([(
                TERM.to_owned(),
                Value::UInt(self.broker_term()),
            )])),
            ["forked", t, what, count, n] => {
                let (Ok(t), Ok(count), Ok(n)) =
                    (t.parse::<u64>(), count.parse::<u64>(), n.parse::<u32>())
                else {
                    return error_value("t, count and n: numbers");
                };
                let Some(detail) = fork_detail(what, count, n, t) else {
                    return error_value("unknown set");
                };
                self.note_fork(t, what, &detail);
                Value::Map(BTreeMap::from([("ok".to_owned(), Value::Bool(true))]))
            }
            // the broker's own update (ADR 0048 §2.8): the standby says what
            // it runs and gets the release staged for it
            ["update", version, state, to] => self.standby_update_report(version, state, to),
            ["update_part", offset, len] => {
                let (Ok(offset), Ok(len)) = (offset.parse::<u64>(), len.parse::<u64>()) else {
                    return error_value("offset and len: numbers");
                };
                match self.standby_update_part(offset, len) {
                    Ok(part) => Value::Map(BTreeMap::from([
                        ("offset".to_owned(), Value::UInt(offset)),
                        ("data".to_owned(), Value::Bytes(part)),
                    ])),
                    Err(e) => error_value(&e.to_string()),
                }
            }
            ["files"] => files_value(&files_of(d)),
            ["file", offset, len, rest @ ..] => {
                let name = rest.join("/");
                if !is_file_name(&name) {
                    return error_value("not a replicated file");
                }
                let (Ok(offset), Ok(len)) = (offset.parse::<u64>(), len.parse::<u64>()) else {
                    return error_value("offset and len: numbers");
                };
                let len = len.clamp(1, PART_LEN);
                match read_part(d, &name, offset, len) {
                    Ok((total, part, digest)) => {
                        let sealed = match wyrm_link_sdk::seal::seal(file_key, &part) {
                            Ok(s) => s,
                            Err(e) => return error_value(&e.to_string()),
                        };
                        let mut m = BTreeMap::from([
                            ("name".to_owned(), Value::from(name)),
                            ("offset".to_owned(), Value::UInt(offset)),
                            ("total".to_owned(), Value::UInt(total)),
                            ("sealed".to_owned(), Value::Bytes(sealed)),
                        ]);
                        if let Some(d) = digest {
                            m.insert("sha256".to_owned(), Value::Bytes(d));
                        }
                        Value::Map(m)
                    }
                    Err(e) => error_value(&e),
                }
            }
            ["history", after, max] => {
                let (Ok(after), Ok(max)) = (after.parse::<u64>(), max.parse::<usize>()) else {
                    return error_value("after and max: numbers");
                };
                let store = self.history.store();
                let limit = wyrm_history::ChangeLimit {
                    rows: max.clamp(1, MAX_HISTORY_ROWS),
                    bytes: MAX_HISTORY_BYTES,
                };
                let sinks = match store.sink_seqs() {
                    Ok(s) => s
                        .into_iter()
                        .filter(|(n, _)| !n.starts_with(STANDBY_SINK))
                        .collect(),
                    Err(e) => return error_value(&e.to_string()),
                };
                match store.changes(after, limit, |_| true) {
                    Ok(batch) => history_value(&HistoryPage {
                        sinks: Some(sinks),
                        id: store.id(),
                        next: batch.next,
                        last: store.last_seq(),
                        rows: batch
                            .rows
                            .into_iter()
                            .filter_map(|c| {
                                let key = store.series_key(c.series)?;
                                Some((c.seq, key, c.row.t, c.row.v, c.row.q))
                            })
                            .collect(),
                    }),
                    Err(e) => error_value(&e.to_string()),
                }
            }
            ["storage", epoch, since, max] => {
                let (Ok(epoch), Ok(since), Ok(max)) = (
                    epoch.parse::<u64>(),
                    since.parse::<u64>(),
                    max.parse::<usize>(),
                ) else {
                    return error_value("epoch, since and max: numbers");
                };
                match self.storage() {
                    Some(s) => changes_value(&s.changes_since(
                        epoch,
                        since,
                        max.clamp(1, MAX_STORAGE_PATHS),
                    )),
                    None => error_value("no storage"),
                }
            }
            _ => error_value("unknown replication key"),
        }
    }
}

/// Replication queries waiting for their `busy` answer once the queue is
/// full; one more is dropped (no answer).
pub const BUSY_QUEUE: usize = 64;

/// The attachment of the answer to a query that found the queue full: no
/// payload, status `busy`. The standby does not count it as an absence of
/// the active (it answered).
pub fn busy_attachment() -> Vec<u8> {
    wyrm_core::codec::encode_to_vec(&wyrm_core::Attachment::with_status(Status::Busy))
}

/// Is this the attachment of a `busy` answer ([`busy_attachment`])?
pub fn is_busy(attachment: &[u8]) -> bool {
    wyrm_core::codec::from_slice::<wyrm_core::Attachment>(attachment)
        .is_ok_and(|a| a.status == Some(Status::Busy.into()))
}

/// A full queue is answered `busy` only while the serve loop took a query
/// within this time: twice the standby's wait for one answer (3 s).
pub const BUSY_WHILE_SERVED_WITHIN: Duration = Duration::from_secs(6);

/// When the serve loop last took a query from its queue. A `busy` answer
/// says "the active serves, it is only full"; a loop that stands still
/// does not serve, and its queries get no answer at all, so the standby
/// counts the active as away as it would without the queue.
pub struct Serving {
    since: std::time::Instant,
    /// Milliseconds after `since`.
    last_ms: std::sync::atomic::AtomicU64,
    within: Duration,
}

impl Serving {
    /// Served now; `busy` is answered while the loop took a query within
    /// `within`.
    pub fn new(within: Duration) -> Self {
        Self {
            since: std::time::Instant::now(),
            last_ms: std::sync::atomic::AtomicU64::new(0),
            within,
        }
    }

    fn now_ms(&self) -> u64 {
        u64::try_from(self.since.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// The loop took a query.
    pub fn took(&self) {
        self.last_ms
            .store(self.now_ms(), std::sync::atomic::Ordering::Relaxed);
    }

    /// The loop took a query within `within`.
    pub fn moving(&self) -> bool {
        let last = self.last_ms.load(std::sync::atomic::Ordering::Relaxed);
        let within = u64::try_from(self.within.as_millis()).unwrap_or(u64::MAX);
        self.now_ms().saturating_sub(last) <= within
    }
}

/// The replication queryable on `key` with a queue of `depth` queries: a
/// query that finds it full is answered `busy` by a task of its own
/// ([`BUSY_QUEUE`], never on the querier's thread) while `serving` says the
/// loop moves, and dropped (no answer) otherwise. The caller takes the
/// queries from the receiver and calls [`Serving::took`] for each.
pub async fn declare_serving(
    session: &Session,
    key: String,
    depth: usize,
    serving: Arc<Serving>,
) -> zenoh::Result<(
    zenoh::query::Queryable<()>,
    tokio::sync::mpsc::Receiver<zenoh::query::Query>,
)> {
    let (busy_tx, mut busy_rx) = tokio::sync::mpsc::channel::<zenoh::query::Query>(BUSY_QUEUE);
    let answering = serving.clone();
    // ends with the queryable: its handler holds the only sender
    tokio::spawn(async move {
        while let Some(q) = busy_rx.recv().await {
            // the loop may have stopped while this one waited
            if !answering.moving() {
                continue;
            }
            if let Err(e) = q
                .reply(q.key_expr(), Vec::<u8>::new())
                .attachment(busy_attachment())
                .await
            {
                debug!("replication busy reply: {e}");
            }
        }
    });
    wyrm_client::queryable::bounded(key, depth)
        .complete(true)
        .on_full(move |q| {
            if !serving.moving() {
                debug!(key = %q.key_expr(), "replication: the queue is full and does not move: query dropped");
                return;
            }
            if let Err(e) = busy_tx.try_send(q) {
                let q = e.into_inner();
                debug!(key = %q.key_expr(), "replication: too many queries: one dropped");
            }
        })
        .declare(session)
        .await
}

/// Serve `wy/<site>/sys/replication/**` for the standby (one complete
/// queryable; the admin's own `sys/**` queryable is not complete, so the
/// standby asks this one alone), through [`declare_serving`].
pub(super) async fn serve_replication(ctl: Arc<Control>, session: Session) {
    let prefix = replication_key(&ctl.cfg.site);
    let file_key = match secret::load_or_create_key(&ctl.cfg.data_dir.join("secrets.key")) {
        Ok(k) => Arc::new(file_key(&k)),
        Err(e) => {
            warn!("replication: secrets.key: {e}");
            return;
        }
    };
    let serving = Arc::new(Serving::new(BUSY_WHILE_SERVED_WITHIN));
    let declared = declare_serving(
        &session,
        format!("{prefix}/**"),
        super::ADMIN_QUERY_QUEUE,
        serving.clone(),
    )
    .await;
    let (_q, mut rx) = match declared {
        Ok(d) => d,
        Err(e) => {
            warn!("replication queryable: {e}");
            return;
        }
    };
    while let Some(query) = rx.recv().await {
        serving.took();
        let key = query.key_expr().to_string();
        let Some(suffix) = key.strip_prefix(&prefix).and_then(|s| s.strip_prefix('/')) else {
            continue;
        };
        let ctl = ctl.clone();
        let suffix = suffix.to_owned();
        let file_key = file_key.clone();
        // Reading a WAL or a file is I/O: off the session's thread.
        let value = tokio::task::spawn_blocking(move || ctl.replication_answer(&suffix, &file_key))
            .await
            .unwrap_or_else(|e| error_value(&e.to_string()));
        match wyrm_core::codec::to_vec(&value) {
            Ok(bytes) => {
                if let Err(e) = query.reply(&key, bytes).await {
                    debug!("replication reply: {e}");
                }
            }
            Err(e) => warn!("replication: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_roundtrip_and_file_names() {
        let page = wyrm_state::replicate::Page {
            chain: [7; 32],
            last: 9,
            records: vec![wyrm_state::replicate::RawRecord {
                lsn: 9,
                mac: [1; 32],
                payload: vec![1, 2, 3],
            }],
        };
        let v = page_value(&page);
        let bytes = wyrm_core::codec::to_vec(&v).unwrap();
        let back = parse_page(wyrm_core::codec::from_slice(&bytes).unwrap()).unwrap();
        assert_eq!(back, page);
        assert!(parse_page(error_value("x")).is_err());
        assert!(is_file_name("secrets.bin"));
        assert!(is_file_name("seed.done"));
        assert!(is_file_name("seed.progress.json"));
        assert!(!is_file_name("seed.tmp"));
        assert!(!is_file_name("seed.json"));
        assert!(is_file_name("links/plc1/token"));
        assert!(is_file_name("links/plc1/data/framework.tree"));
        assert!(is_file_name("links/alarm/data/store/0a1b"));
        assert!(is_file_name("packages/demo/1.0.0/bin/run"));
        assert!(is_file_name("packages/.wasm/demo.wasm"));
        assert!(!is_file_name("links/../token"));
        assert!(!is_file_name("links/plc1/data"));
        assert!(!is_file_name("links/plc1/data/uploads/x"));
        assert!(!is_file_name("links/plc1/data/store/0a1b.tmp"));
        assert!(!is_file_name("packages/.tmp-abc/x"));
        assert!(!is_file_name("state.key"));
        assert!(!is_file_name("wasm-cache/key"));
        assert!(!is_file_name("links/plc1/key"));
        assert_ne!(file_key(b"a"), file_key(b"b"));
    }

    /// The registry page carries what the active has read of the links index.
    #[test]
    fn the_registry_page_carries_the_links_sequence() {
        let ctl = crate::control::tests::control("repl-links-seen", false, |_| {});
        let seen = |ctl: &Control| match ctl.replication_answer("wal/state/0/1", &[0; 32]) {
            Value::Map(m) => m.get(crate::release::LINKS_SEEN_NAME).cloned(),
            other => panic!("{other:?}"),
        };
        assert_eq!(seen(&ctl), Some(Value::UInt(0)));
        crate::release::note_links(&ctl.cfg.data_dir, 7).unwrap();
        assert_eq!(seen(&ctl), Some(Value::UInt(7)));
        std::fs::write(ctl.cfg.data_dir.join(crate::release::LINKS_SEEN_FILE), "x").unwrap();
        assert_eq!(seen(&ctl), None);
    }

    /// The registry page carries what the active has read of the releases index.
    #[test]
    fn the_registry_page_carries_the_index_sequence() {
        let ctl = crate::control::tests::control("repl-update-seen", false, |_| {});
        let seen = |ctl: &Control| match ctl.replication_answer("wal/state/0/1", &[0; 32]) {
            Value::Map(m) => m.get(crate::release::SEEN_NAME).cloned(),
            other => panic!("{other:?}"),
        };
        assert_eq!(seen(&ctl), Some(Value::UInt(0)));
        crate::release::note_sequence(&ctl.cfg.data_dir, 7).unwrap();
        assert_eq!(seen(&ctl), Some(Value::UInt(7)));
        // one that cannot be told is not said to be 0
        std::fs::write(ctl.cfg.data_dir.join(crate::release::SEEN_FILE), "x").unwrap();
        assert_eq!(seen(&ctl), None);
    }

    #[test]
    fn file_lists_walk_the_replicated_roots_only() {
        let d = std::env::temp_dir().join(format!("wyrm-repl-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for p in [
            "secrets.bin",
            "seed.done",
            "seed.progress.json",
            "seed.tmp",
            "state.key",
            "links/a/token",
            "links/a/cert.pem",
            "links/a/data/framework.tree",
            "links/a/data/framework.tmp",
            "links/a/data/store/00ff",
            "links/a/data/uploads/c-x/spool",
            "links/b/data/agent/wal.00000000000000000001.wyw",
            "links/b/data/agent.next/x",
            "packages/demo/1.0.0/bin/run",
            "packages/.wasm/demo.wasm",
            "packages/.tmp-123/x",
            "history/days/2026-11-05.redb",
        ] {
            let path = d.join(p);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, p.as_bytes()).unwrap();
        }
        let names: Vec<String> = files_of(&d).into_iter().map(|f| f.name).collect();
        assert_eq!(
            names,
            [
                "secrets.bin",
                "seed.done",
                "seed.progress.json",
                "links/a/token",
                "links/a/data/framework.tree",
                "links/a/data/store/00ff",
                "links/b/data/agent/wal.00000000000000000001.wyw",
                "packages/.wasm/demo.wasm",
                "packages/demo/1.0.0/bin/run",
            ]
        );
        assert!(names.iter().all(|n| is_file_name(n)));
        let v = files_value(&files_of(&d));
        let back = parse_files(v).unwrap();
        assert_eq!(back.len(), 9);
        assert_eq!(back[0].len, "secrets.bin".len() as u64);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(
                d.join("packages/demo/1.0.0/bin/run"),
                std::fs::Permissions::from_mode(0o755),
            )
            .unwrap();
            let again = files_of(&d);
            assert!(
                again
                    .iter()
                    .find(|f| f.name.ends_with("bin/run"))
                    .unwrap()
                    .exec
            );
            assert!(!again[0].exec);
        }
    }

    #[test]
    fn history_pages_roundtrip() {
        let p = HistoryPage {
            id: 9,
            next: 12,
            last: 11,
            rows: vec![(
                11,
                "wy/s/downstream/m/p".into(),
                5,
                Value::Float(1.5),
                Quality::Good,
            )],
            sinks: Some(vec![("pg".into(), 7)]),
        };
        let round = |p: &HistoryPage| {
            let bytes = wyrm_core::codec::to_vec(&history_value(p)).unwrap();
            parse_history(wyrm_core::codec::from_slice(&bytes).unwrap()).unwrap()
        };
        assert_eq!(round(&p), p);
        // an older active sends no cursors
        let old = HistoryPage { sinks: None, ..p };
        assert_eq!(round(&old), old);
    }

    #[test]
    fn storage_changes_roundtrip() {
        let c = wyrm_storage::Changes {
            epoch: 5,
            rev: 7,
            full: false,
            put: vec![(
                "plant/temp".into(),
                wyrm_storage::Rec {
                    ty: Some(wyrm_core::TypeCode::Number),
                    editor: None,
                    value: Some(Value::Float(21.5)),
                    t: Some(3),
                },
            )],
            delete: vec!["plant/old".into()],
        };
        let bytes = wyrm_core::codec::to_vec(&changes_value(&c)).unwrap();
        let back = parse_changes(wyrm_core::codec::from_slice(&bytes).unwrap()).unwrap();
        assert_eq!(back, c);
    }

    /// Brokers of two versions: a name the reader does not know is left, an
    /// optional field an older active does not send reads as before, and a
    /// known field of the wrong type is refused with its path.
    #[test]
    fn answers_of_another_version() {
        let with = |v: Value, k: &str, x: Value| {
            let Value::Map(mut m) = v else {
                panic!("a map")
            };
            m.insert(k.to_owned(), x);
            Value::Map(m)
        };
        let without = |v: Value, k: &str| {
            let Value::Map(mut m) = v else {
                panic!("a map")
            };
            m.remove(k);
            Value::Map(m)
        };
        // a page with a field of a newer active
        let page = wyrm_state::replicate::Page {
            chain: [1; 32],
            last: 4,
            records: vec![wyrm_state::replicate::RawRecord {
                lsn: 4,
                mac: [2; 32],
                payload: vec![3],
            }],
        };
        let v = with(page_value(&page), "newer", Value::Bool(true));
        assert_eq!(parse_page(v).unwrap(), page);
        let e = parse_page(with(page_value(&page), "last", Value::from("4"))).unwrap_err();
        assert_eq!(e.to_string(), "last: expected a number");
        let bad_row = Value::Array(vec![Value::Array(vec![
            Value::UInt(4),
            Value::Bytes(vec![2; 31]),
            Value::Bytes(vec![]),
        ])]);
        let e = parse_page(with(page_value(&page), "records", bad_row)).unwrap_err();
        assert_eq!(e.to_string(), "records[0][1]: expected bytes of its length");
        // a file list of an active before `exec`; `exec` of the wrong type
        let file = |exec: Option<Value>| {
            let mut m = BTreeMap::from([
                ("name".to_owned(), Value::from("secrets.bin")),
                ("len".to_owned(), Value::UInt(3)),
                ("mtime".to_owned(), Value::UInt(9)),
                ("later".to_owned(), Value::UInt(1)),
            ]);
            if let Some(x) = exec {
                m.insert("exec".to_owned(), x);
            }
            Value::Array(vec![Value::Map(m)])
        };
        assert!(!parse_files(file(None)).unwrap()[0].exec);
        let e = parse_files(file(Some(Value::from("yes")))).unwrap_err();
        assert_eq!(e.to_string(), "files[0].exec: expected true or false");
        // a part: no digest after the first; a digest of the wrong type
        let part = |sha: Option<Value>| {
            let mut m = BTreeMap::from([
                ("name".to_owned(), Value::from("secrets.bin")),
                ("offset".to_owned(), Value::UInt(0)),
                ("total".to_owned(), Value::UInt(3)),
                ("sealed".to_owned(), Value::Bytes(vec![1, 2])),
            ]);
            if let Some(x) = sha {
                m.insert("sha256".to_owned(), x);
            }
            Value::Map(m)
        };
        assert_eq!(parse_part(part(None)).unwrap().sha256, None);
        let e = parse_part(part(Some(Value::from("ab"))))
            .map(|_| ())
            .unwrap_err();
        assert_eq!(e.to_string(), "sha256: expected bytes");
        // history: a quality this build does not know, sinks not a map
        let p = HistoryPage {
            id: 1,
            next: 2,
            last: 1,
            rows: vec![(1, "k".into(), 5, Value::Null, Quality::Good)],
            sinks: None,
        };
        let v = with(history_value(&p), "sinks", Value::UInt(1));
        let e = parse_history(v).unwrap_err();
        assert_eq!(e.to_string(), "sinks: expected a map");
        let e = parse_history(without(history_value(&p), "rows")).unwrap_err();
        assert_eq!(e.to_string(), "rows: required");
    }
}
