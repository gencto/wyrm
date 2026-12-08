//! The identity attributes of people, as read (ADR 0061 §2.4, §2.5): in memory only.
//!
//! * One table, keyed by `(method id, subject)`: a record that moves to another name keeps
//!   its entry. Each entry is tied to the record's generation and to the mapping it was
//!   read under; a read under another one is not given out and is dropped.
//! * Values are never written to the WAL, the snapshot, the audit, a log line, a session
//!   token, a `ptok`, a backup, the standby, an upstream or a token for a downstream site.
//! * They go at once when the person's sessions end ([`AuditEvent::SessionsEnded`]), when
//!   the user is removed, when the method is removed or its mapping changes; a sweep every
//!   minute drops what no longer matches a record.
//! * A refill reads them again on use: one per person at a time, at most
//!   [`REFILLS_PER_METHOD`] per method, [`RETRY_S`] after a failure.
//!
//! [`AuditEvent::SessionsEnded`]: crate::AuditEvent::SessionsEnded

use super::attrs::{self, AttrMapping, AttrSource, AttrValue, Problem, Read};
use super::store::{Method, Oidc};
use super::{ldap, oidc, web};
use crate::Gateway;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{watch, Semaphore};
use tracing::warn;
use wyrm_core::Value;

/// All values in memory, photos included; the entry read longest ago goes first.
pub const MAX_TOTAL: usize = 32 * 1024 * 1024;
/// After a failed read, the next refill waits this long.
pub const RETRY_S: u64 = 300;
/// LDAP values older than this are read again on the person's next `/api/me`.
pub const LDAP_AGE_S: u64 = 24 * 3600;
/// `/api/me` waits this long for a refill.
pub const WAIT: Duration = Duration::from_secs(2);
/// Refills that run at once for one method.
pub const REFILLS_PER_METHOD: usize = 4;
/// A refill that takes longer is a failed one.
const REFILL_LIMIT: Duration = Duration::from_secs(30);

wyrm_core::name_enum! {
    /// How the values of `/api/me` stand (ADR 0061 §2.5).
    pub enum AttrState as "attribute state" without codec {
        /// The account is local, or its method maps nothing.
        None => "none",
        /// From a read that answered at `attrs_at`.
        Fresh => "fresh",
        /// The last read failed; the values are from `attrs_at`.
        Stale => "stale",
        /// No values yet; a read runs.
        Loading => "loading",
        /// No values, and no way to read them now.
        Unavailable => "unavailable",
    }
}

type Key = (String, String);

struct Entry {
    /// The account name, for a drop by name.
    user: String,
    gen: u64,
    mark: [u8; 32],
    values: Vec<(String, AttrValue)>,
    read_at: Option<u64>,
    state: AttrState,
    /// Unix seconds before which no refill starts.
    next_try: u64,
    /// The table's counter at the last read: the smallest goes first.
    used: u64,
    size: usize,
}

#[derive(Default)]
struct Inner {
    map: HashMap<Key, Entry>,
    total: usize,
    tick: u64,
}

impl Inner {
    fn remove(&mut self, k: &Key) {
        if let Some(e) = self.map.remove(k) {
            self.total = self.total.saturating_sub(e.size);
        }
    }

    fn put(&mut self, k: Key, mut e: Entry) {
        self.remove(&k);
        self.tick += 1;
        e.used = self.tick;
        self.total += e.size;
        self.map.insert(k.clone(), e);
        while self.total > MAX_TOTAL {
            let Some(oldest) = self
                .map
                .iter()
                .filter(|(x, _)| **x != k)
                .min_by_key(|(_, e)| e.used)
                .map(|(x, _)| x.clone())
            else {
                break;
            };
            self.remove(&oldest);
        }
    }
}

/// What a person's entry holds now.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Snapshot {
    pub values: Vec<(String, AttrValue)>,
    pub read_at: Option<u64>,
    pub state: AttrState,
    next_try: u64,
}

/// The memory table and its guards.
pub(crate) struct Table {
    inner: Mutex<Inner>,
    /// Bumped at every change: a waiting `/api/me` wakes on it.
    changed: watch::Sender<u64>,
    /// One refresh at a time for each person, the re-check timer included.
    guards: Mutex<HashMap<Key, Arc<tokio::sync::Mutex<()>>>>,
    slots: Mutex<HashMap<String, Arc<Semaphore>>>,
}

impl Default for Table {
    fn default() -> Self {
        Self {
            inner: Mutex::default(),
            changed: watch::channel(0).0,
            guards: Mutex::default(),
            slots: Mutex::default(),
        }
    }
}

/// Who an entry is for: the key, the record's generation and the mapping's mark.
#[derive(Debug, Clone)]
pub(crate) struct Whom {
    pub key: Key,
    pub user: String,
    pub gen: u64,
    pub mark: [u8; 32],
}

impl Table {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn bump(&self) {
        self.changed.send_modify(|n| *n = n.wrapping_add(1));
    }

    /// Fresh values from a read that answered.
    pub(crate) fn set(&self, w: &Whom, read: &Read, now: u64) {
        let values = read.values();
        let size = read.size() + 64;
        self.lock().put(
            w.key.clone(),
            Entry {
                user: w.user.clone(),
                gen: w.gen,
                mark: w.mark,
                values,
                read_at: Some(now),
                state: AttrState::Fresh,
                next_try: 0,
                used: 0,
                size,
            },
        );
        self.bump();
    }

    /// A read failed: the values stay, stale; with none, unavailable. No refill before
    /// [`RETRY_S`].
    pub(crate) fn failed(&self, w: &Whom, now: u64) {
        let mut t = self.lock();
        let keep = t
            .map
            .get(&w.key)
            .filter(|e| e.gen == w.gen && e.mark == w.mark && !e.values.is_empty());
        let (values, read_at, size) = keep.map_or((Vec::new(), None, 64), |e| {
            (e.values.clone(), e.read_at, e.size)
        });
        let state = if values.is_empty() {
            AttrState::Unavailable
        } else {
            AttrState::Stale
        };
        t.put(
            w.key.clone(),
            Entry {
                user: w.user.clone(),
                gen: w.gen,
                mark: w.mark,
                values,
                read_at,
                state,
                next_try: now + RETRY_S,
                used: 0,
                size,
            },
        );
        drop(t);
        self.bump();
    }

    /// No values and no way to read them now (gone from the directory with a DN subject,
    /// an OIDC person without a refresh token).
    pub(crate) fn unavailable(&self, w: &Whom, now: u64) {
        self.lock().put(
            w.key.clone(),
            Entry {
                user: w.user.clone(),
                gen: w.gen,
                mark: w.mark,
                values: Vec::new(),
                read_at: None,
                state: AttrState::Unavailable,
                next_try: now + RETRY_S,
                used: 0,
                size: 64,
            },
        );
        self.bump();
    }

    /// The entry of `w`, when it is for this record and mapping; another one is dropped.
    pub(crate) fn get(&self, w: &Whom) -> Option<Snapshot> {
        let mut t = self.lock();
        let ok = t
            .map
            .get(&w.key)
            .map(|e| e.gen == w.gen && e.mark == w.mark)?;
        if !ok {
            t.remove(&w.key);
            return None;
        }
        t.tick += 1;
        let tick = t.tick;
        let e = t.map.get_mut(&w.key)?;
        e.used = tick;
        e.user.clone_from(&w.user);
        Some(Snapshot {
            values: e.values.clone(),
            read_at: e.read_at,
            state: e.state,
            next_try: e.next_try,
        })
    }

    /// Start a refill of `w` unless one runs or a failure is too recent: `true` = the
    /// caller runs it. An entry with values keeps them while it runs.
    pub(crate) fn begin(&self, w: &Whom, now: u64) -> bool {
        let mut t = self.lock();
        match t.map.get_mut(&w.key) {
            Some(e) if e.gen == w.gen && e.mark == w.mark => {
                if e.state == AttrState::Loading || now < e.next_try {
                    return false;
                }
                if e.values.is_empty() {
                    e.state = AttrState::Loading;
                }
                // one at a time: a second caller waits for this one's outcome
                e.next_try = now + RETRY_S;
                true
            }
            _ => {
                t.put(
                    w.key.clone(),
                    Entry {
                        user: w.user.clone(),
                        gen: w.gen,
                        mark: w.mark,
                        values: Vec::new(),
                        read_at: None,
                        state: AttrState::Loading,
                        next_try: now + RETRY_S,
                        used: 0,
                        size: 64,
                    },
                );
                true
            }
        }
    }

    /// A refill ended without a word about the values (a refresh answer with no ID
    /// token): an entry still loading has nothing to give.
    pub(crate) fn settle(&self, w: &Whom, now: u64) {
        let loading = self
            .lock()
            .map
            .get(&w.key)
            .is_some_and(|e| e.state == AttrState::Loading);
        if loading {
            self.unavailable(w, now);
        }
    }

    pub(crate) fn drop_user(&self, user: &str) {
        let mut t = self.lock();
        let keys: Vec<Key> = t
            .map
            .iter()
            .filter(|(_, e)| e.user == user)
            .map(|(k, _)| k.clone())
            .collect();
        for k in &keys {
            t.remove(k);
        }
        drop(t);
        if !keys.is_empty() {
            self.bump();
        }
    }

    pub(crate) fn drop_method(&self, method: &str) {
        let mut t = self.lock();
        let keys: Vec<Key> = t.map.keys().filter(|k| k.0 == method).cloned().collect();
        for k in &keys {
            t.remove(k);
        }
        drop(t);
        self.bump();
    }

    /// Keep only the entries `keep` says still match a record.
    fn retain(&self, keep: impl Fn(&Key, u64, &[u8; 32]) -> bool) {
        let mut t = self.lock();
        let gone: Vec<Key> = t
            .map
            .iter()
            .filter(|(k, e)| !keep(k, e.gen, &e.mark))
            .map(|(k, _)| k.clone())
            .collect();
        for k in &gone {
            t.remove(k);
        }
    }

    /// The guard of one person's refresh.
    pub(crate) fn guard(&self, key: &Key) -> Arc<tokio::sync::Mutex<()>> {
        let mut g = self.guards.lock().unwrap_or_else(|p| p.into_inner());
        if g.len() > 4096 {
            g.retain(|_, m| Arc::strong_count(m) > 1);
        }
        g.entry(key.clone()).or_default().clone()
    }

    fn slot(&self, method: &str) -> Arc<Semaphore> {
        let mut s = self.slots.lock().unwrap_or_else(|p| p.into_inner());
        s.entry(method.to_owned())
            .or_insert_with(|| Arc::new(Semaphore::new(REFILLS_PER_METHOD)))
            .clone()
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.lock().map.len()
    }
}

/// What `/api/me` and `/api/users/<name>` add about attributes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Answer {
    pub source: String,
    pub values: Vec<(String, AttrValue)>,
    pub at: Option<u64>,
    pub state: AttrState,
}

impl Answer {
    fn none(source: &str) -> Self {
        Self {
            source: source.to_owned(),
            values: Vec::new(),
            at: None,
            state: AttrState::None,
        }
    }

    fn of(source: &str, s: Snapshot) -> Self {
        Self {
            source: source.to_owned(),
            values: s.values,
            at: s.read_at,
            state: s.state,
        }
    }

    /// `source` (when the map has none yet), `attrs`, `attrs_at`, `attrs_state`.
    pub(crate) fn insert_into(self, m: &mut BTreeMap<String, Value>) {
        m.entry("source".to_owned())
            .or_insert_with(|| Value::Str(self.source));
        let attrs = self
            .values
            .iter()
            .map(|(k, v)| (k.clone(), v.to_value()))
            .collect();
        m.insert("attrs".into(), Value::Map(attrs));
        m.insert("attrs_at".into(), self.at.map_or(Value::Null, Value::UInt));
        m.insert("attrs_state".into(), Value::from(self.state.name()));
    }
}

/// A company user's place in the table, with the method and the record as they are now.
struct Target {
    whom: Whom,
    method: Method,
    company: crate::users::Company,
}

/// The values of a picture row, fetched when its host is listed.
async fn fetch_picture(m: &Oidc, a: &AttrMapping, url: &str) -> Result<AttrValue, Problem> {
    if !attrs::picture_allowed(url, &a.picture_hosts) {
        return Err(Problem::HostNotListed);
    }
    match web::picture(url, m.ca_pem.as_deref(), attrs::MAX_IMAGE).await {
        Ok((200, bytes)) => attrs::image_of(bytes),
        Ok((status, _)) => {
            warn!(method = %m.id, status, "sign-in: a picture was not given");
            Err(Problem::Unreachable)
        }
        Err(web::Failed::TooLarge) => Err(Problem::TooLarge),
        Err(web::Failed::Unreachable(e)) => {
            warn!(method = %m.id, host = %e.host, "sign-in: a picture did not come");
            Err(Problem::Unreachable)
        }
    }
}

/// The claims of a UserInfo answer for `subject`, or why there are none.
async fn user_info(
    m: &Oidc,
    p: &oidc::Provider,
    subject: &str,
    access: Option<&str>,
) -> Result<serde_json::Map<String, serde_json::Value>, Problem> {
    let (Some(url), Some(token)) = (p.userinfo_endpoint.as_deref(), access) else {
        warn!(method = %m.id, "sign-in: no UserInfo endpoint or no access token");
        return Err(Problem::Unreachable);
    };
    let a = match web::call(url, m.ca_pem.as_deref(), web::Send::Bearer(token)).await {
        Ok(a) => a,
        Err(e) => {
            warn!(method = %m.id, host = %e.host, "sign-in: UserInfo did not answer");
            return Err(Problem::Unreachable);
        }
    };
    if a.status != 200 {
        warn!(method = %m.id, status = a.status, "sign-in: UserInfo refused");
        return Err(Problem::Unreachable);
    }
    if a.media.as_deref() != Some("application/json") {
        warn!(method = %m.id, reason = Problem::NotJson.name(), "sign-in: UserInfo not read");
        return Err(Problem::NotJson);
    }
    let serde_json::Value::Object(claims) = a.json else {
        return Err(Problem::NotJson);
    };
    // OpenID Connect Core §5.3.2: the answer is about the person of the ID token
    if super::decode::subject_claim(&claims) != Some(subject) {
        warn!(method = %m.id, reason = Problem::SubMismatch.name(), "sign-in: UserInfo not read");
        return Err(Problem::SubMismatch);
    }
    Ok(oidc::Mapped::of(m, &claims).0)
}

/// The attributes of an OIDC person (ADR 0061 §2.3): the mapped claims of the ID token, or
/// of UserInfo read with the access token (used once). `None` without a mapping; `Err`
/// when nothing could be read (the old values stay).
pub(crate) async fn read_oidc(
    m: &Oidc,
    p: &oidc::Provider,
    subject: &str,
    mapped: &oidc::Mapped,
    access: Option<&str>,
) -> Option<Result<Read, Problem>> {
    let a = m.attributes.as_ref()?;
    let claims = match a.from {
        AttrSource::IdToken => mapped.0.clone(),
        AttrSource::UserInfo => match user_info(m, p, subject, access).await {
            Ok(c) => c,
            Err(e) => return Some(Err(e)),
        },
    };
    let (read, ask) = attrs::read_claims(a, &claims);
    let picture = match ask {
        Some(ask) => Some((ask.row, fetch_picture(m, a, &ask.url).await)),
        None => None,
    };
    for r in &read.rows {
        if let Err(p) = &r.value {
            if *p != Problem::Missing {
                tracing::debug!(method = %m.id, attr = %r.name, reason = p.name(), "sign-in: attribute left out");
            }
        }
    }
    Some(Ok(read.with_picture(picture)))
}

impl Gateway {
    /// The table's view of company user `name`: `None` for a local account, one that is
    /// gone, or a method that maps nothing.
    fn attr_target(&self, name: &str) -> Option<Target> {
        let store = self.store();
        let db = store.state();
        let u = db.users.get(name)?;
        let c = u.company.as_ref()?;
        let method = db.sign_in.get(&c.source)?.clone();
        let mark = AttrMapping::mark(Some(method.attributes()?));
        Some(Target {
            whom: Whom {
                key: (c.source.clone(), c.subject.clone()),
                user: name.to_owned(),
                gen: u.gen,
                mark,
            },
            method,
            company: c.clone(),
        })
    }

    /// Keep what a sign-in or a re-check of `name` read.
    pub(crate) fn keep_attrs(&self, name: &str, read: &Result<Read, Problem>) {
        let Some(t) = self.attr_target(name) else {
            return;
        };
        let now = wyrm_core::clock::now_s();
        match read {
            Ok(r) => self.signin.people.set(&t.whom, r, now),
            Err(_) => self.signin.people.failed(&t.whom, now),
        }
    }

    /// A read of `name` failed with no answer: the values stay, stale.
    pub(crate) fn attrs_failed(&self, name: &str) {
        if let Some(t) = self.attr_target(name) {
            self.signin
                .people
                .failed(&t.whom, wyrm_core::clock::now_s());
        }
    }

    /// Drop the values of `name` (sessions ended, user removed).
    pub(crate) fn drop_attrs(&self, name: &str) {
        self.signin.people.drop_user(name);
    }

    /// Drop the values of every entry that no longer matches a record (every minute).
    pub(crate) fn sweep_attrs(&self) {
        let live: HashMap<Key, (u64, [u8; 32])> = {
            let store = self.store();
            let db = store.state();
            db.users
                .values()
                .filter_map(|u| {
                    let c = u.company.as_ref()?;
                    let m = db.sign_in.get(&c.source)?;
                    let mark = AttrMapping::mark(Some(m.attributes()?));
                    Some(((c.source.clone(), c.subject.clone()), (u.gen, mark)))
                })
                .collect()
        };
        self.signin
            .people
            .retain(|k, gen, mark| live.get(k) == Some(&(gen, *mark)));
    }

    /// `attrs`, `attrs_at`, `attrs_state` and `source` of an admin's user page: what the
    /// table holds; no refill starts.
    pub(crate) fn attrs_seen(&self, name: &str) -> Answer {
        let source = self
            .user(name)
            .and_then(|u| u.company)
            .map_or_else(|| super::store::LOCAL.to_owned(), |c| c.source);
        match self.attr_target(name) {
            None => Answer::none(&source),
            Some(t) => match self.signin.people.get(&t.whom) {
                Some(s) => Answer::of(&source, s),
                None => Answer {
                    state: AttrState::Unavailable,
                    ..Answer::none(&source)
                },
            },
        }
    }

    /// The attributes of the person `name` for their own `/api/me`: a refill when there
    /// are none, waited for at most [`WAIT`]; LDAP values older than [`LDAP_AGE_S`] read
    /// again in the background.
    pub(crate) async fn my_attrs(self: &Arc<Self>, name: &str) -> Answer {
        let source = self
            .user(name)
            .and_then(|u| u.company)
            .map_or_else(|| super::store::LOCAL.to_owned(), |c| c.source);
        let Some(t) = self.attr_target(name) else {
            return Answer::none(&source);
        };
        let now = wyrm_core::clock::now_s();
        let snap = self.signin.people.get(&t.whom);
        let due = match &snap {
            None => true,
            Some(s) if s.state == AttrState::Unavailable => now >= s.next_try,
            Some(s) if s.state == AttrState::Loading => false,
            Some(s) => {
                // LDAP values of a day ago: read again, the old ones answer now
                let old = s
                    .read_at
                    .is_none_or(|at| now.saturating_sub(at) >= LDAP_AGE_S);
                if matches!(t.method, Method::Ldap(_)) && old && now >= s.next_try {
                    self.start_refill(&t, now);
                }
                return Answer::of(&source, s.clone());
            }
        };
        if due && !self.can_refill(&t) {
            self.signin.people.unavailable(&t.whom, now);
        } else if due {
            self.start_refill(&t, now);
        }
        let mut seen = self.signin.people.changed.subscribe();
        let until = tokio::time::Instant::now() + WAIT;
        loop {
            match self.signin.people.get(&t.whom) {
                Some(s) if s.state != AttrState::Loading => return Answer::of(&source, s),
                None => {
                    return Answer {
                        state: AttrState::Unavailable,
                        ..Answer::none(&source)
                    }
                }
                Some(s) if tokio::time::Instant::now() >= until => return Answer::of(&source, s),
                Some(_) => {}
            }
            if tokio::time::timeout_at(until, seen.changed())
                .await
                .is_err()
            {
                continue;
            }
        }
    }

    /// Is there a way to read the values without the person: LDAP always, OIDC with a
    /// refresh token; never for a method turned off.
    fn can_refill(&self, t: &Target) -> bool {
        match &t.method {
            m if m.off() => false,
            Method::Ldap(_) => true,
            Method::Oidc(_) => t.company.refresh.is_some(),
        }
    }

    fn start_refill(self: &Arc<Self>, t: &Target, now: u64) {
        if !self.signin.people.begin(&t.whom, now) {
            return;
        }
        let (gw, name, whom) = (self.clone(), t.whom.user.clone(), t.whom.clone());
        tokio::spawn(async move {
            if tokio::time::timeout(REFILL_LIMIT, gw.refill(&name))
                .await
                .is_err()
            {
                warn!(user = %name, "sign-in: a refill of attributes took too long");
                gw.signin.people.failed(&whom, wyrm_core::clock::now_s());
            }
            gw.signin.people.settle(&whom, wyrm_core::clock::now_s());
        });
    }

    /// Read the values of `name` again without the person (ADR 0061 §2.5).
    async fn refill(&self, name: &str) {
        let Some(t) = self.attr_target(name) else {
            return;
        };
        let slot = self.signin.people.slot(t.method.id());
        let Ok(_permit) = slot.acquire_owned().await else {
            return;
        };
        match &t.method {
            Method::Ldap(l) => self.refill_ldap(&t, l).await,
            Method::Oidc(o) => self.recheck_one(name, o, &t.company).await,
        }
    }

    async fn refill_ldap(&self, t: &Target, l: &super::store::Ldap) {
        let Some(secret) = self.method_secret(&t.method) else {
            self.signin
                .people
                .failed(&t.whom, wyrm_core::clock::now_s());
            return;
        };
        let Some(a) = &l.attributes else {
            return;
        };
        let subject = &t.company.subject;
        match ldap::look_up_subject(l, secret, subject).await {
            Ok(found) => {
                // the same person: a subject the directory gives another entry is no read
                if found.subject != *subject {
                    self.signin
                        .people
                        .failed(&t.whom, wyrm_core::clock::now_s());
                    return;
                }
                self.signin.people.set(
                    &t.whom,
                    &attrs::read_ldap(a, &found.attrs),
                    wyrm_core::clock::now_s(),
                );
            }
            Err(e @ (ldap::LdapFail::NotFound | ldap::LdapFail::Disabled)) => {
                // a stable id the directory no longer has is a person gone (owner decision
                // 2026-12-08); a DN only loses the values: a renamed entry looks gone
                if ldap::SubjectKind::of(subject).stable() {
                    let why = if e == ldap::LdapFail::Disabled {
                        "disabled_in_directory"
                    } else {
                        "not_in_directory"
                    };
                    self.end_company_sessions(&t.whom.user, why);
                }
                self.signin
                    .people
                    .unavailable(&t.whom, wyrm_core::clock::now_s());
            }
            Err(ldap::LdapFail::WrongPassword | ldap::LdapFail::Unreachable(_)) => {
                warn!(method = %l.id, "ldap: the attributes were not read again");
                self.signin
                    .people
                    .failed(&t.whom, wyrm_core::clock::now_s());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn whom(subject: &str, gen: u64) -> Whom {
        Whom {
            key: ("corp".into(), subject.into()),
            user: format!("u-{subject}"),
            gen,
            mark: [1; 32],
        }
    }

    fn read(v: &str) -> Read {
        Read {
            rows: vec![attrs::RowRead {
                name: "department".into(),
                from: "department".into(),
                value: Ok(AttrValue::Text(v.into())),
                cut: 0,
            }],
        }
    }

    #[test]
    fn an_entry_is_given_only_for_its_record_and_mapping() {
        let t = Table::default();
        let w = whom("s1", 1);
        t.set(&w, &read("Packaging"), 100);
        assert_eq!(t.get(&w).unwrap().state, AttrState::Fresh);
        // sessions ended: a new generation
        assert!(t.get(&whom("s1", 2)).is_none());
        assert_eq!(t.len(), 0, "dropped, not kept");
        t.set(&w, &read("Packaging"), 100);
        let mut other = w.clone();
        other.mark = [2; 32];
        assert!(t.get(&other).is_none(), "another mapping");
        t.set(&w, &read("Packaging"), 100);
        t.drop_user("u-s1");
        assert!(t.get(&w).is_none());
    }

    #[test]
    fn a_failure_keeps_the_values_stale_and_waits() {
        let t = Table::default();
        let w = whom("s1", 1);
        t.set(&w, &read("Packaging"), 100);
        t.failed(&w, 200);
        let s = t.get(&w).unwrap();
        assert_eq!(s.state, AttrState::Stale);
        assert_eq!(s.read_at, Some(100));
        assert_eq!(s.values.len(), 1);
        assert!(!t.begin(&w, 300), "within 5 min of the failure");
        assert!(t.begin(&w, 200 + RETRY_S));
        assert!(!t.begin(&w, 200 + RETRY_S), "one refill at a time");
        let w2 = whom("s2", 1);
        t.failed(&w2, 100);
        assert_eq!(t.get(&w2).unwrap().state, AttrState::Unavailable);
    }

    #[test]
    fn the_table_stays_within_its_bytes() {
        let t = Table::default();
        let big = Read {
            rows: vec![attrs::RowRead {
                name: "photo".into(),
                from: "jpegPhoto".into(),
                value: Ok(AttrValue::Image {
                    kind: attrs::ImageType::Jpeg,
                    data: vec![0; attrs::MAX_IMAGE],
                }),
                cut: 0,
            }],
        };
        let n = MAX_TOTAL / attrs::MAX_IMAGE + 10;
        for i in 0..n {
            t.set(&whom(&format!("s{i}"), 1), &big, 100);
        }
        assert!(t.lock().total <= MAX_TOTAL);
        assert!(t.len() < n);
        // the last one read is there, the first one went
        assert!(t.get(&whom(&format!("s{}", n - 1), 1)).is_some());
        assert!(t.get(&whom("s0", 1)).is_none());
    }
}
