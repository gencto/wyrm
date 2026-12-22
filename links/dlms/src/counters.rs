//! The invocation counters of this client, kept in the link's `data_dir`.
//!
//! The IV of AES-GCM is the client's system title and its counter, so a counter is used
//! once with a key, also after a restart, with a clock that was set back, and when a meter
//! names a lower one. For each key and title the
//! file holds a counter none was used at or above: a start goes on from there. It is
//! written before a counter reaches it, [`BLOCK`] ahead, so a restart passes over at most
//! that many.
//!
//! One book for the process hands them out, one at a time: the counters of a key are the
//! same whatever connection or link uses it. Without a `data_dir` they are kept in memory,
//! and after a restart start from the meter's or from the clock
//! ([`crate::cipher::kept_counter`]).
//!
//! A counter that a meter names ([`take_named`]) is held to a bound first: [`JUMP`] above
//! the last one an association was opened with, or [`FIRST`] while none was. One above it is
//! refused and changes nothing.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::cipher::CipherError;
use wyrm_core::hex;

/// Counters reserved by one write of the file.
const BLOCK: u32 = 4096;
/// Counters until a write that failed is tried again.
const RETRY: u32 = 64;
/// How far above the last proven counter a meter may name one: 2 years of one a second by
/// another client of the key.
pub const JUMP: u32 = 1 << 26;
/// How far above the last proven counter a named one is told in the log: 12 days of one a
/// second.
const FAR: u32 = 1 << 20;
/// The highest counter a meter may name while none is proven: a quarter of the range is
/// left, 34 years of one a second. Counters taken from the Unix time are below it.
pub const FIRST: u32 = 3 << 30;
/// The file, in the link's `data_dir`.
const FILE: &str = "dlms.counters";
/// Its first line.
const HEAD: &str = "wyrm-dlms-counters/1";
/// The largest file read (about 90 000 keys).
const MAX_FILE: u64 = 4 << 20;

/// A key and a system title: a hash of both, which tells nothing of the key.
pub type Id = [u8; 16];

/// The id of the counters of `title` under the encryption key `ek`.
pub fn id(ek: &[u8], title: &[u8]) -> Id {
    let digest = hex::sha256_parts(&[ek, title]);
    std::array::from_fn(|i| digest.get(i).copied().unwrap_or(0))
}

/// The counters of one key and title.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Row {
    /// The next free one.
    next: u32,
    /// As the file holds it: none was used at or above it.
    end: u32,
    /// The highest one an association was opened with; 0: none was.
    proven: u32,
    /// A write failed: the next one is due above this counter.
    wait: u32,
}

impl Row {
    /// Does `named` move the counters far above the last proven one? The same one named
    /// again does not.
    fn far(&self, named: u32) -> bool {
        self.proven != 0 && named >= self.next && named.saturating_sub(self.proven) > FAR
    }
}

#[derive(Debug, Default)]
struct Book {
    dirs: Vec<PathBuf>,
    rows: HashMap<Id, Row>,
}

static BOOK: Mutex<Option<Book>> = Mutex::new(None);

fn book() -> MutexGuard<'static, Option<Book>> {
    BOOK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Keep the counters in `dir` too, and go on from those it holds.
pub fn keep_in(dir: &Path) {
    book().get_or_insert_default().open(dir);
}

/// The next counter of `id`, `at_least` or above: given once. The file is written before a
/// counter reaches what it holds; a write that fails is logged and the counters go on.
pub fn take(id: &Id, at_least: u32) -> Result<u32, CipherError> {
    book().get_or_insert_default().take(id, at_least)
}

/// [`take`] at or above the counter a meter `named`, when that is within the bound.
pub fn take_named(id: &Id, named: u32) -> Result<u32, CipherError> {
    book().get_or_insert_default().take_named(id, named)
}

/// An association was opened with the counter `ic` of `id`.
pub fn proven(id: &Id, ic: u32) {
    book().get_or_insert_default().proven(id, ic);
}

impl Book {
    fn open(&mut self, dir: &Path) {
        let held = read(&dir.join(FILE)).unwrap_or_else(|e| {
            tracing::warn!(
                "dlms: {FILE} in {}: {e}; the counters start from the meter's or the clock",
                dir.display()
            );
            Vec::new()
        });
        for &(id, end, proven) in &held {
            let r = self.rows.entry(id).or_default();
            r.next = r.next.max(end);
            r.end = r.end.max(end);
            r.proven = r.proven.max(proven);
        }
        if !self.dirs.iter().any(|d| d == dir) {
            self.dirs.push(dir.to_owned());
        }
        // a file behind this process (counters used before it was named, another link's
        // keys, one put back) is brought up
        let held: HashMap<Id, u32> = held.into_iter().map(|(id, end, _)| (id, end)).collect();
        if self
            .rows
            .iter()
            .any(|(id, r)| r.next > r.end || held.get(id) != Some(&r.end))
        {
            self.reserve();
        }
    }

    fn take(&mut self, id: &Id, at_least: u32) -> Result<u32, CipherError> {
        let r = self.rows.entry(*id).or_default();
        let ic = r.next.max(at_least);
        r.next = ic.checked_add(1).ok_or(CipherError::Exhausted)?;
        if r.next > r.end.max(r.wait) {
            self.reserve();
        }
        Ok(ic)
    }

    fn take_named(&mut self, id: &Id, named: u32) -> Result<u32, CipherError> {
        let r = self.rows.get(id).copied().unwrap_or_default();
        let limit = match r.proven {
            0 => FIRST,
            n => n.saturating_add(JUMP),
        };
        // one below what was used is not taken anyway
        if named > limit.max(r.next) {
            return Err(CipherError::Named { got: named, limit });
        }
        if r.far(named) {
            tracing::warn!(
                "dlms: a meter names invocation counter {named}, {} above the last one an \
                 association was opened with: does another client use its keys?",
                named.saturating_sub(r.proven)
            );
        }
        self.take(id, named)
    }

    fn proven(&mut self, id: &Id, ic: u32) {
        let r = self.rows.entry(*id).or_default();
        let first = r.proven == 0;
        r.proven = r.proven.max(ic);
        // the first is written now, a later one with the next block
        if first {
            self.write();
        }
    }

    /// Reserve [`BLOCK`] counters for every row that is at its end, and write them.
    fn reserve(&mut self) {
        self.dirs.retain(|d| d.is_dir());
        if self.dirs.is_empty() {
            return;
        }
        let before = self.rows.clone();
        for r in self.rows.values_mut().filter(|r| r.next > r.end) {
            r.end = r.next.saturating_add(BLOCK);
        }
        if !self.write() {
            self.rows = before;
            for r in self.rows.values_mut().filter(|r| r.next > r.end) {
                r.wait = r.next.saturating_add(RETRY);
            }
        }
    }

    /// Write every directory that is there (a removed link's is forgotten); are all written?
    fn write(&mut self) -> bool {
        self.dirs.retain(|d| d.is_dir());
        let mut all = true;
        for dir in &self.dirs {
            if let Err(e) = write(dir, &self.rows) {
                all = false;
                tracing::warn!(
                    "dlms: {FILE} in {} was not written: {e}; it is tried again",
                    dir.display()
                );
            }
        }
        all
    }
}

fn read(path: &Path) -> std::io::Result<Vec<(Id, u32, u32)>> {
    let mut text = String::new();
    match std::fs::File::open(path) {
        Ok(f) => f.take(MAX_FILE).read_to_string(&mut text)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let bad = || std::io::Error::new(std::io::ErrorKind::InvalidData, "not a counters file");
    let mut lines = text.lines();
    if lines.next() != Some(HEAD) {
        return Err(bad());
    }
    lines
        .map(|l| {
            let (id, rest) = l.split_once(' ')?;
            let (end, proven) = rest.split_once(' ')?;
            Some((
                hex::decode_array(id)?,
                end.parse().ok()?,
                proven.parse().ok()?,
            ))
        })
        .collect::<Option<_>>()
        .ok_or_else(bad)
}

/// Temp file, `fsync`, rename: a cut write leaves the file of before.
fn write(dir: &Path, rows: &HashMap<Id, Row>) -> std::io::Result<()> {
    let mut text = format!("{HEAD}\n");
    for (id, Row { end, proven, .. }) in rows {
        text.push_str(&format!("{} {end} {proven}\n", hex::encode(id)));
    }
    let tmp = dir.join(format!("{FILE}.tmp"));
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    std::fs::rename(&tmp, dir.join(FILE))?;
    #[cfg(unix)]
    std::fs::File::open(dir)?.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wyrm-dlms-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn text(d: &Path) -> String {
        std::fs::read_to_string(d.join(FILE)).unwrap()
    }

    #[test]
    fn counters_go_on_after_a_restart() {
        let d = dir("counters");
        let (a, b) = (id(&[1; 16], b"WYRM0001"), id(&[1; 16], b"WYRM0002"));
        assert_ne!(a, b);
        let mut first = Book::default();
        // in memory before a directory is named, written when it is
        assert_eq!(first.take(&a, 5), Ok(5));
        assert_eq!(first.take(&a, 5), Ok(6));
        first.open(&d);
        assert_eq!(read(&d.join(FILE)).unwrap(), [(a, 7 + BLOCK, 0)]);
        assert_eq!(first.take(&b, 7), Ok(7));
        let before = text(&d);
        // within the block: no write
        assert_eq!(first.take(&a, 6 + BLOCK), Ok(6 + BLOCK));
        assert_eq!(text(&d), before);
        assert_eq!(first.take(&a, 0), Ok(7 + BLOCK));
        assert_ne!(text(&d), before);
        // a restart goes on after what was reserved
        let mut again = Book::default();
        again.open(&d);
        assert_eq!(again.take(&a, 0), Ok(8 + 2 * BLOCK));
        assert_eq!(again.take(&b, 0), Ok(8 + BLOCK));
        // the end of the range
        assert_eq!(again.take(&a, u32::MAX - 1), Ok(u32::MAX - 1));
        assert_eq!(again.take(&a, 0), Err(CipherError::Exhausted));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_write_that_failed_is_tried_again() {
        let d = dir("counters-write");
        let a = id(&[1; 16], b"WYRM0001");
        // a file that is none is told and written anew
        std::fs::write(d.join(FILE), "x\n").unwrap();
        assert!(read(&d.join(FILE)).is_err());
        let mut book = Book::default();
        book.open(&d);
        assert_eq!(book.take(&a, 1), Ok(1));
        assert_eq!(read(&d.join(FILE)).unwrap(), [(a, 2 + BLOCK, 0)]);
        // only what was written is reserved
        std::fs::remove_file(d.join(FILE)).unwrap();
        std::fs::create_dir(d.join(FILE)).unwrap();
        let from = 2 + BLOCK;
        assert_eq!(book.take(&a, from), Ok(from));
        assert_eq!(book.rows[&a].end, from);
        std::fs::remove_dir(d.join(FILE)).unwrap();
        for _ in 0..RETRY {
            book.take(&a, 0).unwrap();
        }
        assert!(!d.join(FILE).exists());
        let last = book.take(&a, 0).unwrap();
        let end = last + 1 + BLOCK;
        assert_eq!(read(&d.join(FILE)).unwrap(), [(a, end, 0)]);
        // a file put back from before is brought up when the link starts
        std::fs::write(d.join(FILE), format!("{HEAD}\n")).unwrap();
        book.open(&d);
        assert_eq!(read(&d.join(FILE)).unwrap(), [(a, end, 0)]);
        // the directory of a removed link is forgotten
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(book.take(&a, end), Ok(end));
        assert!(book.dirs.is_empty());
    }

    #[test]
    fn a_named_counter_is_held_to_a_bound() {
        let d = dir("counters-named");
        let a = id(&[1; 16], b"WYRM0001");
        let mut book = Book::default();
        book.open(&d);
        let refused = |r| matches!(r, Err(CipherError::Named { .. }));
        // none proven: a quarter of the range is left; a refusal writes nothing
        assert!(refused(book.take_named(&a, FIRST + 1)));
        assert!(!d.join(FILE).exists() && book.rows.is_empty());
        assert_eq!(book.take_named(&a, 1000), Ok(1000));
        // a counter used and not proven moves no bound
        assert!(refused(book.take_named(&a, FIRST + 1)));
        book.proven(&a, 1000);
        let before = text(&d);
        assert!(refused(book.take_named(&a, 1001 + JUMP)));
        assert_eq!(text(&d), before);
        assert_eq!(book.take_named(&a, 1001), Ok(1001), "the next honest one");
        // a step within the bound is told once
        let far = |b: &Book, n| b.rows[&a].far(n);
        assert!(!far(&book, 1000 + FAR) && far(&book, 1001 + FAR));
        assert_eq!(book.take_named(&a, 1001 + FAR), Ok(1001 + FAR));
        assert!(!far(&book, 1001 + FAR));
        // the bound stays where the proven one is, however often it is reached for
        assert_eq!(book.take_named(&a, 1000 + JUMP), Ok(1000 + JUMP));
        assert!(refused(book.take_named(&a, 1002 + JUMP)));
        assert_eq!(book.take_named(&a, 7), Ok(1001 + JUMP), "goes on");
        // and over a restart
        let mut again = Book::default();
        again.open(&d);
        assert!(refused(again.take_named(&a, FIRST)));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
