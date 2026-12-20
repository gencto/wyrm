//! The audit journal of the control plane: records, batches, the tail, the
//! per-link limiter and the watch of link audit records.

use super::*;

/// One record of the broker's own, stamped with the broker's clock.
pub(super) fn audit_record(
    sub: &str,
    op: AuditOp,
    key: &str,
    status: Status,
    detail: &str,
) -> AuditRecord {
    AuditRecord {
        t: now_us(),
        sub: sub.to_owned(),
        op: op.into(),
        key: key.to_owned(),
        status: status.code(),
        detail: detail.to_owned(),
    }
}

/// `set`/`invoke` records put by links on `wy/<site>/sys/audit/<link>`; the
/// ACL lets only CN `<link>` write that key, so the origin is the key.
/// A link's audit record larger than this is dropped unread (review ADM-3).
const AUDIT_MAX_RECORD: usize = 8 * 1024;

/// Bytes kept of a text field of a link's audit record (`sub`, `op`); a key keeps 1 KiB.
const AUDIT_MAX_TEXT: usize = 256;

const AUDIT_MAX_KEY: usize = 1024;

/// Records per second a link may add, and the burst it may send at once; past it records are
/// counted, and the next one taken says how many were dropped (review ADM-3).
const AUDIT_RATE: f64 = 50.0;

pub(super) const AUDIT_BURST: f64 = 200.0;

/// Links tracked by the audit limiter.
const AUDIT_LINKS: usize = 4096;

/// `s` cut to at most `max` bytes on a character boundary, `…` when cut.
pub(super) fn cut(mut s: String, max: usize) -> String {
    if s.len() > max {
        let mut i = max;
        while !s.is_char_boundary(i) {
            i -= 1;
        }
        s.truncate(i);
        s.push('…');
    }
    s
}

/// One token bucket per link for its audit records.
#[derive(Default)]
pub(super) struct AuditLimiter {
    pub(super) links: HashMap<String, (f64, std::time::Instant, u64)>,
    /// Records dropped because the table was full.
    pub(super) overflow: u64,
}

impl AuditLimiter {
    /// `Ok(dropped since the last record taken)`, or `Err(())` to drop this one.
    pub(super) fn take(&mut self, link: &str, now: std::time::Instant) -> Result<u64, ()> {
        if !self.links.contains_key(link) && self.links.len() >= AUDIT_LINKS {
            self.links
                .retain(|_, (_, t, d)| *d > 0 || now.duration_since(*t).as_secs() < 60);
            if self.links.len() >= AUDIT_LINKS {
                self.overflow += 1;
                return Err(());
            }
        }
        let (tokens, at, dropped) =
            self.links
                .entry(link.to_owned())
                .or_insert((AUDIT_BURST, now, 0));
        *tokens = (*tokens + now.duration_since(*at).as_secs_f64() * AUDIT_RATE).min(AUDIT_BURST);
        *at = now;
        if *tokens < 1.0 {
            *dropped += 1;
            return Err(());
        }
        *tokens -= 1.0;
        Ok(std::mem::take(dropped))
    }

    /// Links with dropped records not yet reported (and `*` for a full table), reset: the
    /// count goes to the journal on a timer, not only with the link's next record.
    pub(super) fn drain(&mut self) -> Vec<(String, u64)> {
        let mut out: Vec<(String, u64)> = self
            .links
            .iter_mut()
            .filter(|(_, (_, _, d))| *d > 0)
            .map(|(k, (_, _, d))| (k.clone(), std::mem::take(d)))
            .collect();
        if self.overflow > 0 {
            out.push(("*".into(), std::mem::take(&mut self.overflow)));
        }
        out
    }
}

/// How often records the audit limiter dropped are reported.
const AUDIT_DROP_REPORT: Duration = Duration::from_secs(10);

pub(super) async fn watch_audit(ctl: Arc<Control>, ctx: LinkCtx) {
    let key = format!("wy/{}/sys/audit/*", ctl.cfg.site);
    let Ok(sub) = ctx.client().declare_subscriber(&key).await else {
        return;
    };
    let mut limiter = AuditLimiter::default();
    // in-process links (flows, storage, the scheduler, DQL, embedded drivers) write only for
    // requests their SDK let through; only links over the network are limited
    let mut remote: HashMap<String, (bool, std::time::Instant)> = HashMap::new();
    let mut report = tokio::time::interval(AUDIT_DROP_REPORT);
    report.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        let s = tokio::select! {
            r = sub.recv_async() => match r {
                Ok(s) => s,
                Err(_) => return,
            },
            _ = report.tick() => {
                for (link, n) in limiter.drain() {
                    ctl.record_async(
                        "system",
                        AuditOp::AuditDropped,
                        &format!("wy/{}/sys/audit/{link}", ctl.cfg.site),
                        Status::RateLimited,
                        &format!("link:{link} dropped_by_broker:{n}"),
                    )
                    .await;
                }
                continue;
            }
        };
        let Some(link) = s.key_expr().as_str().rsplit('/').next().map(str::to_owned) else {
            continue;
        };
        // a raw Zenoh client with a link's certificate skips the SDK's own flood suppression:
        // bounded here, before anything is decoded or written (review ADM-3)
        if s.payload().len() > AUDIT_MAX_RECORD {
            continue;
        }
        let now = std::time::Instant::now();
        let limited = match remote.get(&link) {
            Some((r, at)) if now.duration_since(*at) < Duration::from_secs(60) => *r,
            _ => {
                let r = if link == FLOWS_LINK
                    || link == STORAGE_LINK
                    || BUILTIN_LINKS.contains(&link.as_str())
                {
                    false
                } else {
                    // unknown ids count as remote
                    ctl.registry()
                        .links
                        .get(&link)
                        .is_none_or(|l| l.mode.is_remote())
                };
                if remote.len() >= AUDIT_LINKS {
                    remote.clear();
                }
                remote.insert(link.clone(), (r, now));
                r
            }
        };
        let dropped = if limited {
            match limiter.take(&link, now) {
                Ok(d) => d,
                Err(()) => continue,
            }
        } else {
            0
        };
        let Some(ev) = wyrm_core::codec::from_slice::<Value>(&s.payload().to_bytes())
            .ok()
            .and_then(LinkEvent::read)
        else {
            continue;
        };
        let text = |v: Option<String>| v.map(|v| cut(v, AUDIT_MAX_TEXT)).unwrap_or_default();
        let status = ev.status.unwrap_or(u8::MAX);
        let hash = ev.args_hash.map(hex::encode).unwrap_or_default();
        // The link's own clock and `sub` are claims; the admin's clock is the
        // record time, and a key outside the link's subtree is flagged.
        let key = ev.key.map(|v| cut(v, AUDIT_MAX_KEY)).unwrap_or_default();
        let root = if link == FLOWS_LINK {
            format!("wy/{}/dataflows", ctl.cfg.site)
        } else if link == STORAGE_LINK {
            format!("wy/{}/storage", ctl.cfg.site)
        } else {
            format!("wy/{}/downstream/{link}", ctl.cfg.site)
        };
        let in_subtree = key == root || key.starts_with(&format!("{root}/"));
        let link_t = ev.t.map_or_else(|| "-".into(), |t| t.to_string());
        let mut suppressed = ev
            .suppressed
            .map(|n| format!(" suppressed:{n}"))
            .unwrap_or_default();
        if dropped > 0 {
            suppressed.push_str(&format!(" dropped_by_broker:{dropped}"));
        }
        let rec = AuditRecord {
            t: now_us(),
            sub: format!("claimed:{}", text(ev.sub)),
            op: crate::audit::claimed_op(&text(ev.op)),
            key,
            status,
            detail: format!(
                "link:{link} link_t:{link_t} args_sha256:{hash}{suppressed}{}",
                if in_subtree { "" } else { " key_outside_link" }
            ),
        };
        // The link did not wait for this record (ADR 0029, decision 7) and nobody else
        // does: it is queued in the order it came, and the journal's writer logs a failed
        // write. A full queue holds this task, so the subscriber, until there is room.
        if let Err(e) = ctl.audit.push_record(rec).await {
            warn!("audit write failed: {e}");
        }
    }
}

/// A link's own audit event (`sys/audit/<link>`): the claim of another process, maybe of
/// another version. Each field is read on its own, and one that is absent or of the wrong
/// type is left empty (`status` reads as 255), so a record is never lost for one field
/// (rule 10); what is no map is no event.
struct LinkEvent {
    sub: Option<String>,
    op: Option<String>,
    status: Option<u8>,
    args_hash: Option<Vec<u8>>,
    key: Option<String>,
    t: Option<u64>,
    suppressed: Option<u64>,
}

impl LinkEvent {
    fn read(v: Value) -> Option<Self> {
        fn field<T: wyrm_core::decode::ArgValue>(
            r: &mut wyrm_core::decode::Record,
            name: &str,
        ) -> Option<T> {
            r.opt(name).unwrap_or_default()
        }
        let mut r = wyrm_core::decode::Record::new(v).ok()?;
        Some(Self {
            sub: field(&mut r, "sub"),
            op: field(&mut r, "op"),
            status: field(&mut r, "status"),
            args_hash: field(&mut r, "args_hash"),
            key: field(&mut r, "key"),
            t: field(&mut r, "t"),
            suppressed: field(&mut r, "suppressed"),
        })
    }
}

impl Control {
    /// Records written to the audit journal so far (its LSN): the perf tests of `wyrmd` count
    /// audit records per second with it (feature `testkit`; never in a production build).
    #[cfg(feature = "testkit")]
    pub fn audit_lsn(&self) -> u64 {
        self.audit.lsn()
    }

    /// Batches the audit journal has written so far, one `fsync` of its WAL each (feature
    /// `testkit`; never in a production build).
    #[cfg(feature = "testkit")]
    pub fn audit_batches(&self) -> u64 {
        self.audit.batches()
    }

    /// [`Control::follow_update_file`] with the lock of `update.json` taken
    /// (tests: after they wrote the file themselves).
    #[cfg(test)]
    pub(crate) fn audit_follows_update(&self) {
        let _file = self.update_file_lock();
        self.follow_update_file();
    }

    /// Tell the audit journal whether the previous version may be the next to
    /// open the files ([`UpdateFile::previous_may_start`] of `update.json`), after
    /// that file changed; the caller holds the lock of the file. While it may,
    /// the journal writes record by record, in the form every earlier version
    /// opens (ADR 0048 §2.5). When this returns with that switched on, a batch
    /// that was in flight is on disk and the anchor is the plain head.
    ///
    /// [`UpdateFile::previous_may_start`]: crate::release::UpdateFile::previous_may_start
    fn follow_update_file(&self) {
        let on = previous_version_may_start(&self.cfg.data_dir);
        if let Err(e) = self.audit.one_by_one(on) {
            warn!("the audit journal did not take the update state: {e}");
        }
    }

    fn update_file_lock(&self) -> std::sync::MutexGuard<'_, ()> {
        self.update_file.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Run `f`, which writes `update.json` itself, with the lock of the file
    /// held, then make the journal follow the file as it is.
    pub(crate) fn with_update_file<T>(&self, f: impl FnOnce() -> T) -> T {
        let _file = self.update_file_lock();
        let t = f();
        self.follow_update_file();
        t
    }

    /// Write `update.json` as `u` and make the audit journal follow it (tests;
    /// the broker changes the file with [`Control::change_update`]).
    #[cfg(test)]
    pub(crate) fn save_update(&self, u: &crate::release::UpdateFile) -> Result<(), LinkError> {
        let _file = self.update_file_lock();
        self.save_update_locked(u)
    }

    /// Change `update.json` with `change` and write it when `change` says
    /// `true`, all under the lock of the file: a change made meanwhile by
    /// another task is never written over with what this one read before it.
    /// With [`Control::with_update_file`], the one way the state of an update
    /// changes while the broker runs.
    /// The file as it is after `change`, and whether it was written (`Ok` also
    /// when `change` left it); `None` when there is no file.
    pub(crate) fn change_update(
        &self,
        change: impl FnOnce(&mut crate::release::UpdateFile) -> bool,
    ) -> Option<(crate::release::UpdateFile, Result<(), LinkError>)> {
        let _file = self.update_file_lock();
        let mut u = crate::release::UpdateFile::load(&self.cfg.data_dir)?;
        let saved = if change(&mut u) {
            self.save_update_locked(&u)
        } else {
            Ok(())
        };
        Some((u, saved))
    }

    /// The write itself, with the lock held, and the journal in the order that
    /// keeps every kill safe. A file after which the previous version may start
    /// next: the journal switches first, and the file is written only after its
    /// writer answered (a batch in flight is on disk, the anchor is the plain
    /// head, every later record is written alone); `Err` and no file when it did
    /// not switch. Any other file (confirmed, rolled back and settled): the file
    /// first, then the journal writes batches again.
    fn save_update_locked(&self, u: &crate::release::UpdateFile) -> Result<(), LinkError> {
        if u.previous_may_start() {
            if let Err(e) = self.audit.one_by_one(true) {
                // not written: back to what the file on disk says
                self.follow_update_file();
                return Err(LinkError::internal(format!(
                    "the audit journal did not switch to the form the previous version opens: {e}"
                )));
            }
        }
        let saved = u
            .save(&self.cfg.data_dir)
            .map_err(|e| LinkError::internal(e.to_string()));
        #[cfg(test)]
        if saved.is_ok() {
            if let Some(seen) = self
                .update_saved
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .as_ref()
            {
                seen(self);
            }
        }
        self.follow_update_file();
        saved
    }

    /// Run `seen` each time [`Control::save_update`] has written `update.json`,
    /// before the journal is told.
    #[cfg(test)]
    pub(crate) fn on_update_saved(&self, seen: impl Fn(&Control) + Send + Sync + 'static) {
        *self.update_saved.lock().unwrap_or_else(|p| p.into_inner()) = Some(Box::new(seen));
    }

    pub fn audit_tail(&self, n: usize) -> Vec<AuditRecord> {
        self.audit.tail(n)
    }

    /// One record in the admin's audit journal (also for in-process
    /// components such as the user gateway). Never pass secret values.
    ///
    /// The record is on disk when this returns (a failed write is logged). The
    /// journal's writer thread does the write and the `fsync`, one for all the
    /// records that wait; this thread only waits for it, and a runtime worker is
    /// handed back to the runtime meanwhile.
    pub fn record(&self, sub: &str, op: AuditOp, key: &str, status: Status, detail: &str) {
        let rec = audit_record(sub, op, key, status, detail);
        if let Err(e) = self.audit.write_blocking(rec) {
            warn!("audit write failed: {e}");
        }
    }

    /// [`Control::record`] for `async` code: the task waits for the write, its
    /// worker runs other tasks.
    pub async fn record_async(
        &self,
        sub: &str,
        op: AuditOp,
        key: &str,
        status: Status,
        detail: &str,
    ) {
        let rec = audit_record(sub, op, key, status, detail);
        if let Err(e) = self.audit.write_record(rec).await {
            warn!("audit write failed: {e}");
        }
    }
}

impl Admin {
    /// `audit ▸ tail`: the last `n` audit records (at most 1000) as rows.
    pub(super) fn audit_rows(&self, n: usize) -> Value {
        Value::Array(
            self.ctl
                .audit_tail(n.min(1000))
                .into_iter()
                .map(|r| {
                    let mut m = BTreeMap::new();
                    m.insert("t".into(), Value::UInt(r.t));
                    m.insert("sub".into(), Value::Str(r.sub));
                    m.insert("op".into(), Value::Str(r.op.name().to_owned()));
                    m.insert("key".into(), Value::Str(r.key));
                    m.insert("status".into(), Value::UInt(r.status.into()));
                    m.insert("detail".into(), Value::Str(r.detail));
                    Value::Map(m)
                })
                .collect(),
        )
    }
}
