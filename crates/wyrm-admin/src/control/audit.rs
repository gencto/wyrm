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
        let Ok(Value::Map(m)) = wyrm_core::codec::from_slice::<Value>(&s.payload().to_bytes())
        else {
            continue;
        };
        let text = |k: &str| match m.get(k) {
            Some(Value::Str(v)) => cut(v.clone(), AUDIT_MAX_TEXT),
            _ => String::new(),
        };
        let status = match m.get("status") {
            Some(Value::UInt(u)) => u8::try_from(*u).unwrap_or(u8::MAX),
            _ => u8::MAX,
        };
        let hash = match m.get("args_hash") {
            Some(Value::Bytes(b)) => hex::encode(b),
            _ => String::new(),
        };
        // The link's own clock and `sub` are claims; the admin's clock is the
        // record time, and a key outside the link's subtree is flagged.
        let key = match m.get("key") {
            Some(Value::Str(v)) => cut(v.clone(), AUDIT_MAX_KEY),
            _ => String::new(),
        };
        let root = if link == FLOWS_LINK {
            format!("wy/{}/dataflows", ctl.cfg.site)
        } else if link == STORAGE_LINK {
            format!("wy/{}/storage", ctl.cfg.site)
        } else {
            format!("wy/{}/downstream/{link}", ctl.cfg.site)
        };
        let in_subtree = key == root || key.starts_with(&format!("{root}/"));
        let link_t = match m.get("t") {
            Some(Value::UInt(t)) => t.to_string(),
            _ => "-".into(),
        };
        let mut suppressed = match m.get("suppressed") {
            Some(Value::UInt(n)) => format!(" suppressed:{n}"),
            _ => String::new(),
        };
        if dropped > 0 {
            suppressed.push_str(&format!(" dropped_by_broker:{dropped}"));
        }
        let rec = AuditRecord {
            t: now_us(),
            sub: format!("claimed:{}", text("sub")),
            op: crate::audit::claimed_op(&text("op")),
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

    /// Tell the audit journal whether the previous version may be the next to
    /// open the files (`update.json`: an update in its trial, or a rollback asked),
    /// after that file changed. While it may, the journal writes record by
    /// record, in the form every earlier version opens (ADR 0048 §2.5). When this
    /// returns with that switched on, a batch that was in flight is on disk and
    /// the anchor is the plain head.
    pub(crate) fn audit_follows_update(&self) {
        let on = previous_version_may_start(&self.cfg.data_dir);
        if let Err(e) = self.audit.one_by_one(on) {
            warn!("the audit journal did not take the update state: {e}");
        }
    }

    /// Write `update.json` and make the audit journal follow it: the one way the
    /// state of an update changes while the broker runs.
    ///
    /// The journal follows after the file. That is the right order for a change
    /// that lets it write batches again (confirmed, rolled back). A change after
    /// which the previous version may start next goes the other way round: the
    /// journal first ([`Control::audit_one_by_one`]), the file second.
    pub(crate) fn save_update(&self, u: &crate::release::UpdateFile) -> Result<(), LinkError> {
        u.save(&self.cfg.data_dir)
            .map_err(|e| LinkError::internal(e.to_string()))?;
        #[cfg(test)]
        if let Some(seen) = self
            .update_saved
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .as_ref()
        {
            seen(self);
        }
        self.audit_follows_update();
        Ok(())
    }

    /// Switch the audit journal to record by record before `update.json` says that
    /// the previous version may start next. When this returns `Ok`, the writer has
    /// answered: a batch that was in flight is on disk, the anchor is the plain
    /// head, and every later record is written alone. A kill after the file is
    /// written then leaves nothing the previous version refuses. `Err`: the
    /// journal did not switch, and the caller must not write the file.
    pub(crate) fn audit_one_by_one(&self) -> Result<(), LinkError> {
        self.audit.one_by_one(true).map_err(|e| {
            LinkError::internal(format!(
                "the audit journal did not switch to the form the previous version opens: {e}"
            ))
        })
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
