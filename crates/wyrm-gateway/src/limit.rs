//! Failed-login limiter: at most `max` failures per `(user, ip)` and
//! `max * IP_FACTOR` per `ip` over all user names (password spraying) in a
//! sliding `window`; a success clears the `(user, ip)` record. A refusal is
//! audited once per `(user, ip)` and window, not per attempt (review GW-1).
//!
//! A request a viewer server passed on (ADR 0078) counts at the address it names and once
//! more at the server's record: a server that invents addresses gets no more than the
//! record's bound. The tunnel's listener (ADR 0080) is counted the same way: its addresses
//! are Cloudflare's word, which a process of this host could write too.

use crate::client::{ClientAddr, Via};
use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Records kept in memory; when full, expired records go first, then the
/// one with the oldest last failure.
const MAX_RECORDS: usize = 10_000;
/// Failures per address over all user names, as a multiple of `max`.
const IP_FACTOR: usize = 4;

/// A viewer server's or the tunnel's bound over all its browsers, as a multiple of `max`.
const VIEWER_FACTOR: u32 = 32;

/// What failures are counted at.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Key {
    User(String, IpAddr),
    /// The address over all user names.
    Address(IpAddr),
    /// The viewer server or the tunnel over all addresses it names.
    Via(Via),
}

/// The address a limit counts: an IPv6 address by its /64 (one host or link holds a whole
/// /64), an IPv4-mapped one as IPv4 (security review of PR 86, L1).
pub fn bucket(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V4(_) => ip,
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => IpAddr::V4(v4),
            None => {
                let s = v6.segments();
                IpAddr::V6(std::net::Ipv6Addr::new(s[0], s[1], s[2], s[3], 0, 0, 0, 0))
            }
        },
    }
}

pub struct LoginLimiter {
    max: usize,
    window: Duration,
    fails: Mutex<HashMap<Key, VecDeque<Instant>>>,
    /// When a refusal of `(user, ip)` was last audited.
    noted: Mutex<HashMap<Key, Instant>>,
}

impl LoginLimiter {
    pub fn new(max: usize, window: Duration) -> Self {
        Self {
            max: max.max(1),
            window,
            fails: Mutex::new(HashMap::new()),
            noted: Mutex::new(HashMap::new()),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<Key, VecDeque<Instant>>> {
        self.fails.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn recent(&self, f: &mut HashMap<Key, VecDeque<Instant>>, k: &Key, now: Instant) -> usize {
        let Some(q) = f.get_mut(k) else {
            return 0;
        };
        while q
            .front()
            .is_some_and(|t| now.duration_since(*t) >= self.window)
        {
            q.pop_front();
        }
        q.len()
    }

    /// `false` = too many recent failures; do not even check the password.
    pub fn allowed(&self, user: &str, from: ClientAddr) -> bool {
        let now = Instant::now();
        let mut f = self.lock();
        self.keys(user, from)
            .iter()
            .all(|(k, max)| self.recent(&mut f, k, now) < *max)
    }

    /// The records a failure of `user` from `from` counts at, with their bounds.
    fn keys(&self, user: &str, from: ClientAddr) -> Vec<(Key, usize)> {
        let ip = bucket(from.ip());
        let mut keys = vec![
            (Key::User(user.to_owned(), ip), self.max),
            (Key::Address(ip), self.max * IP_FACTOR),
        ];
        if let Some(via) = from.via() {
            keys.push((Key::Via(via), self.max * VIEWER_FACTOR as usize));
        }
        keys
    }

    /// `true` for the first refusal of `(user, ip)` in a window: the one to
    /// audit. With the table full, nothing more is audited until records
    /// expire (the refusal itself still holds). An address at its own bound is one refusal,
    /// whatever user names it tries, and so is a viewer server, whatever addresses it names.
    pub fn note_refusal(&self, user: &str, from: ClientAddr) -> bool {
        let now = Instant::now();
        // the widest record at its bound: the last of them
        let k = {
            let mut f = self.lock();
            self.keys(user, from)
                .into_iter()
                .rev()
                .find(|(k, max)| self.recent(&mut f, k, now) >= *max)
                .map_or_else(|| Key::User(user.to_owned(), bucket(from.ip())), |(k, _)| k)
        };
        let mut n = self.noted.lock().unwrap_or_else(|p| p.into_inner());
        if n.get(&k)
            .is_some_and(|t| now.duration_since(*t) < self.window)
        {
            return false;
        }
        if !n.contains_key(&k) && n.len() >= MAX_RECORDS {
            let window = self.window;
            n.retain(|_, t| now.duration_since(*t) < window);
            if n.len() >= MAX_RECORDS {
                return false;
            }
        }
        n.insert(k, now);
        true
    }

    pub fn failed(&self, user: &str, from: ClientAddr) {
        let now = Instant::now();
        let mut f = self.lock();
        for (k, cap) in self.keys(user, from) {
            if !f.contains_key(&k) && f.len() >= MAX_RECORDS {
                let window = self.window;
                f.retain(|_, q| q.back().is_some_and(|t| now.duration_since(*t) < window));
                if f.len() >= MAX_RECORDS {
                    if let Some(oldest) = f
                        .iter()
                        .min_by_key(|(_, q)| q.back().copied())
                        .map(|(k, _)| k.clone())
                    {
                        f.remove(&oldest);
                    }
                }
            }
            let q = f.entry(k).or_default();
            q.push_back(now);
            if q.len() > cap {
                q.pop_front();
            }
        }
    }

    pub fn succeeded(&self, user: &str, from: ClientAddr) {
        self.lock()
            .remove(&Key::User(user.to_owned(), bucket(from.ip())));
    }
}

/// Requests per address in a fixed window, for the public routes that answer without a
/// password (`/api/info`, device challenges): what `LoginLimiter` is for failures.
pub struct RequestLimiter {
    max: u32,
    window: Duration,
    seen: Mutex<HashMap<IpAddr, (Instant, u32)>>,
    /// The viewer servers and the tunnel, each over all addresses it names; there are few
    /// of them.
    named: Mutex<HashMap<Via, (Instant, u32)>>,
    cap: usize,
}

impl RequestLimiter {
    pub fn new(max: u32, window: Duration) -> Self {
        Self {
            max: max.max(1),
            window,
            seen: Mutex::new(HashMap::new()),
            named: Mutex::new(HashMap::new()),
            cap: MAX_RECORDS,
        }
    }

    #[cfg(test)]
    fn with_cap(mut self, cap: usize) -> Self {
        self.cap = cap;
        self
    }

    /// Count one request from `from`; `false` past its bound. A request the address's bound
    /// refuses is not counted at the viewer server's record (one browser cannot use up the
    /// budget of the others), one the record's bound refuses not at the address (invented
    /// addresses do not fill the table).
    pub fn allowed(&self, from: ClientAddr) -> bool {
        let Some(via) = from.via() else {
            return self.address(from.ip());
        };
        let now = Instant::now();
        let mut m = self.named.lock().unwrap_or_else(|p| p.into_inner());
        let window = self.window;
        m.retain(|_, (t, _)| now.duration_since(*t) < window);
        let e = m.entry(via).or_insert((now, 0));
        if e.1 >= self.max.saturating_mul(VIEWER_FACTOR) || !self.address(from.ip()) {
            return false;
        }
        e.1 += 1;
        true
    }

    /// Count one request of `ip` (by [`bucket`]); `false` past `max` in its window. With
    /// the table full, expired records go first, then the one whose window began first: a
    /// crowd of addresses never locks a new one out.
    fn address(&self, ip: IpAddr) -> bool {
        let ip = bucket(ip);
        let now = Instant::now();
        let mut m = self.seen.lock().unwrap_or_else(|p| p.into_inner());
        if !m.contains_key(&ip) && m.len() >= self.cap {
            let window = self.window;
            m.retain(|_, (t, _)| now.duration_since(*t) < window);
            if m.len() >= self.cap {
                if let Some(oldest) = m.iter().min_by_key(|(_, (t, _))| *t).map(|(k, _)| *k) {
                    m.remove(&oldest);
                }
            }
        }
        let e = m.entry(ip).or_insert((now, 0));
        if now.duration_since(e.0) >= self.window {
            *e = (now, 0);
        }
        e.1 += 1;
        e.1 <= self.max
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addr(text: &str) -> ClientAddr {
        text.parse::<IpAddr>().unwrap().into()
    }

    /// A viewer server that invents an address for each request is held by its record; a
    /// browser past its own bound leaves the others of that server alone.
    #[test]
    fn a_viewer_server_is_counted_beside_the_addresses_it_names() {
        let id = [7; 16];
        let named =
            |i: u32| ClientAddr::through(IpAddr::from([10, 1, (i >> 8) as u8, i as u8]), id);
        let l = LoginLimiter::new(2, Duration::from_secs(60));
        for i in 0..64 {
            assert!(l.allowed("u", named(i)), "{i}");
            l.failed(&format!("u{i}"), named(i));
        }
        assert!(!l.allowed("u", named(1000)), "a new address, a new name");
        // and is audited as one refusal
        assert!(l.note_refusal("u", named(1000)));
        assert!(!l.note_refusal("w", named(1001)));
        assert!(l.note_refusal("w", addr("10.1.3.233")), "not its own");
        assert!(l.allowed("u", ClientAddr::through(addr("10.9.9.9").ip(), [8; 16])));
        assert!(l.allowed("u", addr("10.9.9.9")), "without the server");
        // the named address is the same address without it
        l.failed("v", named(1));
        l.failed("v", addr("10.1.0.1"));
        assert!(!l.allowed("v", addr("10.1.0.1")));

        let r = RequestLimiter::new(2, Duration::from_secs(60));
        for _ in 0..1000 {
            r.allowed(named(0));
        }
        assert!(!r.allowed(named(0)) && r.allowed(named(1)), "one browser");
        let passed = (2..1000).filter(|i| r.allowed(named(*i))).count();
        assert_eq!(passed, 64 - 3, "the record's bound");
        assert!(
            r.seen.lock().unwrap().len() < 70,
            "no invented address kept"
        );
        assert!(r.allowed(addr("10.1.3.200")));
    }

    #[test]
    fn requests_per_address() {
        let l = RequestLimiter::new(2, Duration::from_millis(50));
        let a = addr("10.0.0.1");
        assert!(l.allowed(a) && l.allowed(a));
        assert!(!l.allowed(a));
        assert!(l.allowed(addr("10.0.0.2")));
        std::thread::sleep(Duration::from_millis(60));
        assert!(l.allowed(a), "a new window");
    }

    #[test]
    fn a_full_table_never_locks_a_new_address_out() {
        let l = RequestLimiter::new(5, Duration::from_secs(60)).with_cap(3);
        for i in 1..=3 {
            assert!(l.allowed(addr(&format!("10.0.0.{i}"))));
        }
        assert!(l.allowed(addr("10.0.0.9")), "the oldest goes");
    }

    #[test]
    fn ipv6_counts_by_its_64() {
        let l = RequestLimiter::new(2, Duration::from_secs(60));
        assert!(l.allowed(addr("2001:db8:1:2::1")));
        assert!(l.allowed(addr("2001:db8:1:2::ffff")));
        assert!(!l.allowed(addr("2001:db8:1:2:abcd::7")), "same /64");
        assert!(l.allowed(addr("2001:db8:1:3::1")), "another /64");
        let f = LoginLimiter::new(1, Duration::from_secs(60));
        f.failed("u", addr("2001:db8::1"));
        assert!(!f.allowed("u", addr("2001:db8::2")));
        assert_eq!(
            bucket("::ffff:10.0.0.1".parse().unwrap()),
            "10.0.0.1".parse::<IpAddr>().unwrap()
        );
    }

    #[test]
    fn per_user_and_ip() {
        let l = LoginLimiter::new(2, Duration::from_secs(60));
        let a = addr("10.0.0.1");
        let b = addr("10.0.0.2");
        l.failed("u", a);
        assert!(l.allowed("u", a));
        l.failed("u", a);
        assert!(!l.allowed("u", a));
        assert!(l.allowed("u", b) && l.allowed("v", a));
        l.succeeded("u", a);
        assert!(l.allowed("u", a));
    }

    #[test]
    fn a_refusal_is_noted_once_per_window() {
        // A long window for "once": a loaded runner may pause longer than a
        // short window between two calls.
        let l = LoginLimiter::new(1, Duration::from_secs(60));
        let a = addr("10.0.0.1");
        assert!(l.note_refusal("u", a));
        assert!(!l.note_refusal("u", a));
        assert!(l.note_refusal("v", a), "per user");
        // A short window only for "again after it".
        let short = LoginLimiter::new(1, Duration::from_millis(50));
        assert!(short.note_refusal("u", a));
        std::thread::sleep(Duration::from_millis(60));
        assert!(short.note_refusal("u", a), "again after the window");
    }

    #[test]
    fn spraying_one_address_is_limited() {
        let l = LoginLimiter::new(2, Duration::from_secs(60));
        let a = addr("10.0.0.1");
        for i in 0..2 * IP_FACTOR {
            l.failed(&format!("user{i}"), a);
        }
        assert!(!l.allowed("someone-else", a), "address-wide limit");
        assert!(l.note_refusal("someone-else", a));
        assert!(!l.note_refusal("another", a), "one refusal for the address");
        assert!(l.allowed("someone-else", addr("10.0.0.9")));
    }
}
