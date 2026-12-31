//! Diagnostics counters of connections and devices (ruling 12): value
//! leaves `requests`, `errors`, `timeouts`, `exceptions`, the driver's
//! [`Driver::DIAG_EXTRA`](super::Driver::DIAG_EXTRA), `last_rtt_ms` and
//! `avg_rtt_ms` (EWMA, α = 0.1).
//!
//! The owner task counts the [`Outcome`]s of each operation into a
//! [`Book`] shared with one flusher task per connection. The flusher
//! publishes a leaf only when its value changed, at most once every
//! [`PERIOD`], and at once when a requester reads the node (`~meta` of the
//! connection, the device or one of their leaves). A connection's book
//! starts empty whenever the connection (re)starts; a device's on its own
//! `restart` and `start`. A reconnect after a failure keeps the counts.

use super::{Outcome, Outcomes};
use crate::ctx::LinkCtx;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{broadcast, mpsc, watch};
use wyrm_core::clock::now_us;
use wyrm_core::meta::Profile;
use wyrm_core::{NodeMeta, Quality, TypeCode, Value};

/// Shortest time between two publishes of a changed leaf (reads aside).
pub(crate) const PERIOD: Duration = Duration::from_secs(10);

/// Profile of a diagnostics leaf.
pub(crate) const PROFILE: &str = "wy:df-diag";

wyrm_core::name_enum! {
    /// The framework's own counters, in leaf order.
    enum Count as "diagnostics counter" without codec {
        Requests => "requests",
        Errors => "errors",
        Timeouts => "timeouts",
        Exceptions => "exceptions",
    }
}

wyrm_core::name_enum! {
    /// The round-trip time leaves, in leaf order (after every counter).
    enum Rtt as "diagnostics time" without codec {
        Last => "last_rtt_ms",
        Avg => "avg_rtt_ms",
    }
}

impl Count {
    /// Where the counter is in [`Stats::counts`].
    fn slot(self) -> usize {
        Self::ALL.iter().position(|c| *c == self).unwrap_or(0)
    }
}

const ALPHA: f64 = 0.1;

/// The driver's own counters ([`Driver::DIAG_EXTRA`](super::Driver::DIAG_EXTRA)).
pub(crate) type Extra = &'static [&'static str];

/// Leaf names, in order, for a driver with the counters `extra`.
pub(crate) fn names(extra: Extra) -> Vec<&'static str> {
    Count::NAMES
        .iter()
        .chain(extra)
        .chain(Rtt::NAMES.iter())
        .copied()
        .collect()
}

/// The meta of a diagnostics leaf.
pub(crate) fn leaf_meta(name: &str) -> NodeMeta {
    let m = NodeMeta::leaf(TypeCode::Number).is(PROFILE);
    if name.ends_with("_ms") {
        m.unit("ms")
    } else {
        m
    }
}

/// The counters of one node.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Stats {
    /// [`Count`] then [`Driver::DIAG_EXTRA`](super::Driver::DIAG_EXTRA).
    counts: Vec<u64>,
    last_rtt_ms: Option<f64>,
    avg_rtt_ms: Option<f64>,
}

impl Stats {
    fn bump(&mut self, i: usize, n: u32) {
        if self.counts.len() <= i {
            self.counts.resize(i + 1, 0);
        }
        // `n` is what a component says
        self.counts[i] = self.counts[i].saturating_add(n.into());
    }

    fn rtt(&mut self, d: Duration) {
        let ms = d.as_secs_f64() * 1000.0;
        self.last_rtt_ms = Some(ms);
        self.avg_rtt_ms = Some(match self.avg_rtt_ms {
            None => ms,
            Some(a) => a + ALPHA * (ms - a),
        });
    }

    /// Count `o`; `extra` = [`Driver::DIAG_EXTRA`](super::Driver::DIAG_EXTRA).
    fn apply(&mut self, o: Outcome, extra: &[&str]) {
        match o {
            Outcome::Reply(d) => {
                self.bump(Count::Requests.slot(), 1);
                self.rtt(d);
            }
            Outcome::Exception(d) => {
                self.bump(Count::Requests.slot(), 1);
                self.bump(Count::Exceptions.slot(), 1);
                self.rtt(d);
            }
            Outcome::Timeout => {
                self.bump(Count::Requests.slot(), 1);
                self.bump(Count::Timeouts.slot(), 1);
            }
            Outcome::Error => {
                self.bump(Count::Requests.slot(), 1);
                self.bump(Count::Errors.slot(), 1);
            }
            Outcome::Count(c, n) => match c.slot_in(extra) {
                Some(i) => self.bump(Count::ALL.len() + i, n),
                None => tracing::debug!("unknown diagnostics counter {}", c.name()),
            },
        }
    }

    /// Leaf values in the order of [`names`]; no RTT yet = 0.
    fn values(&self, extra: Extra) -> Vec<Value> {
        let n = Count::ALL.len() + extra.len();
        let rtt = |r: &Rtt| match r {
            Rtt::Last => self.last_rtt_ms,
            Rtt::Avg => self.avg_rtt_ms,
        };
        (0..n)
            .map(|i| Value::UInt(self.counts.get(i).copied().unwrap_or(0)))
            .chain(Rtt::ALL.iter().map(|r| Value::Float(rtt(r).unwrap_or(0.0))))
            .collect()
    }
}

/// The counters of one connection and its devices.
#[derive(Debug, Default)]
pub(crate) struct Book {
    conn: Stats,
    devs: BTreeMap<String, Stats>,
}

pub(crate) type SharedBook = Arc<Mutex<Book>>;

fn lock(b: &SharedBook) -> std::sync::MutexGuard<'_, Book> {
    b.lock().unwrap_or_else(|p| p.into_inner())
}

/// Count `outcomes` for the connection and, when given, the device.
pub(crate) fn record(book: &SharedBook, dev: Option<&str>, outcomes: &Outcomes, extra: Extra) {
    if outcomes.is_empty() {
        return;
    }
    if outcomes.lost() > 0 {
        tracing::debug!(
            device = dev,
            "{} requests are not in the diagnostics: too many between two operations",
            outcomes.lost()
        );
    }
    let mut b = lock(book);
    for o in outcomes.iter() {
        b.conn.apply(o, extra);
    }
    if let Some(d) = dev {
        let s = b.devs.entry(d.to_owned()).or_default();
        for o in outcomes.iter() {
            s.apply(o, extra);
        }
    }
}

/// A device's counters from zero (new device, `restart`, `start`).
pub(crate) fn reset_dev(book: &SharedBook, dev: &str) {
    lock(book).devs.insert(dev.to_owned(), Stats::default());
}

pub(crate) fn remove_dev(book: &SharedBook, dev: &str) {
    lock(book).devs.remove(dev);
}

/// A book with these devices at zero.
pub(crate) fn new_book<'a>(devs: impl IntoIterator<Item = &'a String>) -> SharedBook {
    let b = Book {
        conn: Stats::default(),
        devs: devs
            .into_iter()
            .map(|d| (d.clone(), Stats::default()))
            .collect(),
    };
    Arc::new(Mutex::new(b))
}

/// Publish the changed leaves of `node` (`conn` or `conn/dev`).
async fn flush_node(ctx: &LinkCtx, node: &str, stats: &Stats, extra: Extra) {
    for (name, v) in names(extra).into_iter().zip(stats.values(extra)) {
        let path = format!("{node}/{name}");
        // A stored child of the same name keeps its node: no leaf there.
        let is_leaf = ctx
            .meta(&path)
            .is_some_and(|m| m.is == Some(Profile::Name(PROFILE.into())));
        if !is_leaf || ctx.last(&path).is_some_and(|s| s.v == v) {
            continue;
        }
        let _ = ctx.update(&path, v, Quality::Good, now_us()).await;
    }
}

/// What to flush: the connection (`None`) or one device.
fn node_of(conn: &str, path: &str, leaves: &[&str]) -> Option<Option<String>> {
    let rest = path.strip_prefix(conn)?;
    if rest.is_empty() {
        return Some(None);
    }
    let parts: Vec<&str> = rest.strip_prefix('/')?.split('/').collect();
    match parts.as_slice() {
        [leaf] if leaves.contains(leaf) => Some(None),
        [dev] => Some(Some((*dev).to_owned())),
        [dev, leaf] if leaves.contains(leaf) => Some(Some((*dev).to_owned())),
        _ => None,
    }
}

/// Flush requests from the framework (`None` = the connection, or a device).
pub(crate) type Nudge = mpsc::Sender<Option<String>>;

/// One per running connection: publishes the book's changes every
/// [`PERIOD`], and at once on a read of a node or a nudge.
pub(crate) async fn flusher(
    ctx: LinkCtx,
    conn: String,
    extra: Extra,
    book: SharedBook,
    mut nudges: mpsc::Receiver<Option<String>>,
    mut stop: watch::Receiver<bool>,
) {
    let mut reads = ctx.reads();
    let leaves = names(extra);
    let mut iv = tokio::time::interval(PERIOD);
    iv.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        let only: Option<Option<String>> = tokio::select! {
            _ = iv.tick() => None,
            n = nudges.recv() => match n {
                Some(n) => Some(n),
                None => return,
            },
            r = reads.recv() => match r {
                Ok(p) => match node_of(&conn, &p, &leaves) {
                    Some(n) => Some(n),
                    None => continue,
                },
                Err(broadcast::error::RecvError::Lagged(_)) => None,
                Err(broadcast::error::RecvError::Closed) => return,
            },
            _ = stop.changed() => return,
        };
        // Copy out: no lock across a publish.
        let (conn_stats, devs) = {
            let b = lock(&book);
            (b.conn.clone(), b.devs.clone())
        };
        match only {
            None => {
                flush_node(&ctx, &conn, &conn_stats, extra).await;
                for (d, s) in &devs {
                    flush_node(&ctx, &format!("{conn}/{d}"), s, extra).await;
                }
            }
            Some(None) => flush_node(&ctx, &conn, &conn_stats, extra).await,
            Some(Some(d)) => {
                if let Some(s) = devs.get(&d) {
                    flush_node(&ctx, &format!("{conn}/{d}"), s, extra).await;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    wyrm_core::name_enum! {
        enum Mine as "test counter" without codec { Reopens => "reopens" }
    }

    wyrm_core::name_enum! {
        enum Other as "another driver's counter" without codec { Unknown => "unknown" }
    }

    #[test]
    fn ewma_and_disjoint_counts() {
        let mut s = Stats::default();
        let ms = Duration::from_millis;
        for o in [
            Outcome::Reply(ms(10)),
            Outcome::Reply(ms(20)),
            Outcome::Exception(ms(30)),
            Outcome::Timeout,
            Outcome::Error,
            Outcome::count(Mine::Reopens),
            Outcome::count(Other::Unknown),
        ] {
            s.apply(o, Mine::NAMES);
        }
        assert_eq!(s.counts, vec![5, 1, 1, 1, 1]);
        s.apply(Outcome::count_n(Mine::Reopens, 41), Mine::NAMES);
        assert_eq!(s.counts[4], 42);
        assert_eq!(s.last_rtt_ms, Some(30.0));
        // 10 → 10 + 0.1·10 = 11 → 11 + 0.1·19 = 12.9
        assert!((s.avg_rtt_ms.unwrap() - 12.9).abs() < 1e-9);
    }

    #[test]
    fn reads_map_to_nodes() {
        let leaves = ["requests", "avg_rtt_ms"];
        assert_eq!(node_of("c1", "c1", &leaves), Some(None));
        assert_eq!(node_of("c1", "c1/requests", &leaves), Some(None));
        assert_eq!(node_of("c1", "c1/d1", &leaves), Some(Some("d1".into())));
        assert_eq!(
            node_of("c1", "c1/d1/avg_rtt_ms", &leaves),
            Some(Some("d1".into()))
        );
        assert_eq!(node_of("c1", "c1/d1/p", &leaves), None);
        assert_eq!(node_of("c1", "c10", &leaves), None);
        assert_eq!(node_of("c1", "c2/d1", &leaves), None);
    }
}
