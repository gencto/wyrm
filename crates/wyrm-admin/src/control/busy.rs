//! The busy points of links in processes of their own (docs/backlog.md §14).
//!
//! Zenoh keeps the route of a key only when a session of the router declared it, and a link's
//! own declaration ends in the link's process. So the broker asks each such link for the points
//! it puts often (`~busy`, `wyrm_link_sdk`'s `keys.rs`) and declares them. The value then comes
//! with its key as text and finds the kept route.
//!
//! Each link has a task and a session of its own here, so none waits for another, and closing
//! the session frees all its keys at once. What a link tells is held to [`Limits`]: they decide
//! what is declared, never the link. A folder is declared whole or not at all, since a declared
//! key makes the puts of an undeclared one beside it dearer.
//!
//! A link built before the question refuses it and runs as before.

use super::*;
use std::time::Instant;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use wyrm_core::keyspace::{validate_segment, SUFFIX_BUSY};
use wyrm_core::{Attachment, Sample};
use wyrm_history::SessionOpener;
use zenoh::key_expr::KeyExpr;

/// How often a link is asked.
const ASK_EVERY: Duration = Duration::from_secs(10);

/// How long an answer may take: it comes behind the values that are on the wire already, and a
/// broker without the kept routes may be seconds behind.
const ANSWER: Duration = Duration::from_secs(30);

/// The keys of a link that gave no answer so many times in a row are dropped: it is gone. One
/// that is busy, or starts again at once, keeps them.
const SILENT: u32 = 3;

/// The longest list that is read, in bytes.
const LONGEST_LIST: usize = 2 * 1024 * 1024;

/// The longest path of a point, in bytes.
const LONGEST_PATH: usize = 512;

/// Declared points of all links together.
const ALL_LINKS: usize = 40_000;

/// After so many declarations the router has a pause: each takes its tables for itself.
const AT_ONCE: usize = 64;

/// The bounds of one link.
#[derive(Debug, Clone, Copy)]
struct Limits {
    /// Declared points.
    points: usize,
    /// Points of one folder; a wider one is not declared.
    folder: usize,
    /// Declarations at once; as many are given back as `per_second` says.
    burst: usize,
    per_second: f64,
    /// Declarations of one session. Its ids are 16 bits wide and Zenoh gives none a second
    /// time, also not after an undeclaration, so a new session takes over before they end.
    session: usize,
}

const LIMITS: Limits = Limits {
    // 6.3 s to declare on a development Mac, debug build, pauses included; 23 ms to close
    points: 10_000,
    folder: wyrm_link_sdk::WIDEST,
    burst: 10_000,
    per_second: 20.0,
    session: 50_000,
};

// the numbers of a session are enough for what one link may have, and any folder can be declared
const _: () = {
    assert!(LIMITS.points + LIMITS.folder <= LIMITS.session);
    assert!(LIMITS.session < u16::MAX as usize);
    assert!(LIMITS.folder <= LIMITS.burst && LIMITS.burst <= LIMITS.points);
};

/// What a link answered.
#[derive(Debug, PartialEq)]
enum Answer {
    /// These points, with the number of the list.
    Points(u64, Vec<String>),
    /// The list it told before.
    Same,
    /// Nothing for now.
    Silent,
    /// It does not know the question.
    Unknown,
}

/// Runs a task for each link that is in a process of its own, until the router goes.
pub(super) async fn follow(ctl: Arc<Control>, session: Session) {
    let Some(open) = ctl.history.opener() else {
        debug!("no sessions for the busy points of links");
        return;
    };
    let all = Arc::new(Semaphore::new(ALL_LINKS));
    // dropping the set ends every task
    let mut tasks = tokio::task::JoinSet::new();
    let mut links: HashMap<String, tokio::task::AbortHandle> = HashMap::new();
    let mut tick = tokio::time::interval(ASK_EVERY);
    loop {
        tick.tick().await;
        while tasks.try_join_next().is_some() {}
        let now: HashSet<String> = ctl
            .registry()
            .links
            .values()
            .filter(|d| d.mode.is_remote())
            .map(|d| d.id.clone())
            .collect();
        links.retain(|id, task| {
            let stays = now.contains(id);
            if !stays {
                task.abort();
            }
            stays && !task.is_finished()
        });
        for id in now {
            links.entry(id).or_insert_with_key(|id| {
                let root = format!("wy/{}/downstream/{id}", ctl.cfg.site);
                let keys = LinkKeys::new(root, open.clone(), all.clone(), LIMITS);
                tasks.spawn(follow_link(session.clone(), keys))
            });
        }
    }
}

async fn follow_link(session: Session, mut keys: LinkKeys) {
    loop {
        let answer = ask(&session, &keys.root, keys.rev).await;
        keys.take(answer, Instant::now()).await;
        tokio::time::sleep(ASK_EVERY).await;
    }
}

async fn ask(session: &Session, root: &str, seen: u64) -> Answer {
    let Ok(key) = KeyExpr::try_from(format!("{root}/{SUFFIX_BUSY}")) else {
        return Answer::Unknown;
    };
    let mut params = zenoh::query::Parameters::empty();
    params.insert("rev", seen.to_string());
    // the answer has the priority of the question and overtakes the link's values: a broker
    // that is behind with them needs it most
    let Ok(replies) = session
        .get((key, params))
        .priority(zenoh::qos::Priority::InteractiveHigh)
        .congestion_control(zenoh::qos::CongestionControl::Block)
        .express(true)
        .timeout(ANSWER)
        .await
    else {
        return Answer::Silent;
    };
    // the first answer counts; what else comes is not waited for
    while let Ok(r) = replies.recv_async().await {
        let Ok(s) = r.result() else { continue };
        if s.payload().len() > LONGEST_LIST {
            return Answer::Unknown;
        }
        let att: Option<Attachment> = s
            .attachment()
            .and_then(|a| wyrm_core::codec::from_slice(&a.to_bytes()).ok());
        return read(&s.payload().to_bytes(), att.and_then(|a| a.status));
    }
    Answer::Silent
}

fn read(payload: &[u8], status: Option<wyrm_core::status::StatusCode>) -> Answer {
    if status == Some(Status::RateLimited.into()) {
        return Answer::Silent;
    }
    if status != Some(Status::Ok.into()) {
        return Answer::Unknown;
    }
    if payload.is_empty() {
        return Answer::Same;
    }
    match wyrm_core::codec::from_slice::<Sample>(payload) {
        Ok(Sample {
            v: Value::Array(paths),
            t,
            ..
        }) => Answer::Points(
            t,
            paths
                .into_iter()
                .filter_map(|p| match p {
                    Value::Str(p) => Some(p),
                    _ => None,
                })
                .collect(),
        ),
        _ => Answer::Unknown,
    }
}

/// Is `path` that of a node below the link: plain segments only, so that `<root>/<path>/~val`
/// is one key under the root?
fn is_node(path: &str) -> bool {
    path.len() <= LONGEST_PATH
        && path
            .split('/')
            .all(|s| validate_segment(s).is_ok() && s != "." && s != "..")
}

/// The points of `paths` by folder.
fn folders(paths: Vec<String>) -> BTreeMap<String, BTreeSet<String>> {
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for p in paths.into_iter().filter(|p| is_node(p)) {
        let folder = p.rsplit_once('/').map_or("", |(f, _)| f).to_owned();
        out.entry(folder).or_default().insert(p);
    }
    out
}

/// A declared key and its place among those of all links.
type Held = (KeyExpr<'static>, OwnedSemaphorePermit);

/// The declared points of one link.
struct LinkKeys {
    root: String,
    limits: Limits,
    open: SessionOpener,
    /// Places for the points of all links.
    all: Arc<Semaphore>,
    /// Open while there are keys.
    session: Option<Session>,
    /// Declarations of `session`, those that were taken back too.
    declared: usize,
    keys: HashMap<String, Held>,
    /// Declarations the link may still have now, counted at `since`.
    left: f64,
    since: Option<Instant>,
    rev: u64,
    silent: u32,
}

impl LinkKeys {
    fn new(root: String, open: SessionOpener, all: Arc<Semaphore>, limits: Limits) -> Self {
        Self {
            root,
            limits,
            open,
            all,
            session: None,
            declared: 0,
            keys: HashMap::new(),
            left: limits.burst as f64,
            since: None,
            rev: 0,
            silent: 0,
        }
    }

    /// Drops every key with the session that declared them.
    async fn close(&mut self) {
        if let Some(s) = self.session.take() {
            if let Err(e) = s.close().await {
                debug!("{}: the session of its keys: {e}", self.root);
            }
        }
        // after the session: nothing is left to take back one by one
        self.keys.clear();
        self.declared = 0;
    }

    async fn take(&mut self, answer: Answer, now: Instant) {
        match answer {
            Answer::Same => self.silent = 0,
            Answer::Silent if self.silent + 1 < SILENT => self.silent += 1,
            Answer::Silent | Answer::Unknown => {
                self.rev = 0;
                self.close().await;
            }
            Answer::Points(rev, paths) => {
                self.silent = 0;
                // a list that is not declared whole is asked for again
                self.rev = match self.follow_list(paths, now).await {
                    true => rev,
                    false => 0,
                };
            }
        }
    }

    /// Makes the keys those of `paths`, as far as the limits go; `false`: more may be declared
    /// later.
    async fn follow_list(&mut self, paths: Vec<String>, now: Instant) -> bool {
        let mut folders = folders(paths);
        folders.retain(|_, points| points.len() <= self.limits.folder);
        self.keys.retain(|p, _| {
            let folder = p.rsplit_once('/').map_or("", |(f, _)| f);
            folders.get(folder).is_some_and(|f| f.contains(p))
        });
        if let Some(since) = self.since.replace(now) {
            let back = now.duration_since(since).as_secs_f64() * self.limits.per_second;
            self.left = (self.left + back).min(self.limits.burst as f64);
        }
        let mut whole = true;
        for points in folders.into_values() {
            let new: Vec<String> = points
                .into_iter()
                .filter(|p| !self.keys.contains_key(p))
                .collect();
            if new.is_empty() {
                continue;
            }
            if self.keys.len() + new.len() > self.limits.points {
                debug!("{}: over its {} points", self.root, self.limits.points);
                continue;
            }
            if new.len() as f64 > self.left {
                whole = false;
                continue;
            }
            if self.declared + new.len() > self.limits.session {
                // the keys come back with the whole list, on a session with ids of its own
                self.close().await;
                return false;
            }
            let places = u32::try_from(new.len())
                .ok()
                .and_then(|n| self.all.clone().try_acquire_many_owned(n).ok());
            let Some(places) = places else {
                whole = false;
                continue;
            };
            self.left -= new.len() as f64;
            if !self.declare(new, places).await {
                return false;
            }
        }
        if self.keys.is_empty() {
            self.close().await;
        }
        whole
    }

    async fn declare(&mut self, new: Vec<String>, mut places: OwnedSemaphorePermit) -> bool {
        if self.session.is_none() {
            match (self.open)().await {
                Ok(s) => self.session = Some(s),
                Err(e) => {
                    debug!("{}: no session for its keys: {e}", self.root);
                    return false;
                }
            }
        }
        let Some(session) = &self.session else {
            return false;
        };
        for p in new {
            self.declared += 1;
            let key = session
                .declare_keyexpr(format!("{}/{p}/~val", self.root))
                .await;
            match (key, places.split(1)) {
                (Ok(k), Some(place)) => {
                    self.keys.insert(p, (k, place));
                }
                (Err(e), _) => {
                    debug!("{}/{p}: the key is not declared: {e}", self.root);
                    return false;
                }
                (Ok(_), None) => return false,
            }
            if self.declared.is_multiple_of(AT_ONCE) {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const SMALL: Limits = Limits {
        points: 10,
        folder: 4,
        burst: 12,
        per_second: 1.0,
        session: 20,
    };

    fn answer(rev: u64, paths: &[&str]) -> Answer {
        let v = Value::Array(paths.iter().map(|p| Value::Str((*p).to_owned())).collect());
        let (q, t) = (Quality::Good, rev);
        let sample = wyrm_core::codec::to_vec(&Sample { v, q, t }).unwrap();
        read(&sample, Some(Status::Ok.into()))
    }

    /// `n` points of the folder `f`, from `first`.
    fn points(f: &str, first: usize, n: usize) -> Vec<String> {
        (first..first + n).map(|i| format!("{f}/p{i}")).collect()
    }

    /// The keys of a link with `limits`, on sessions that are counted, and `all` places.
    fn link(limits: Limits, all: &Arc<Semaphore>) -> (LinkKeys, Arc<AtomicUsize>) {
        let opened = Arc::new(AtomicUsize::new(0));
        let count = opened.clone();
        let open: SessionOpener = Arc::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
            Box::pin(async {
                let mut cfg = zenoh::Config::default();
                cfg.insert_json5("listen/endpoints", "[]").unwrap();
                cfg.insert_json5("scouting/multicast/enabled", "false")
                    .unwrap();
                zenoh::open(cfg).await
            })
        });
        let root = "wy/s/downstream/l".to_owned();
        (LinkKeys::new(root, open, all.clone(), limits), opened)
    }

    fn held(d: &LinkKeys) -> String {
        let mut k: Vec<&str> = d.keys.keys().map(String::as_str).collect();
        k.sort_unstable();
        k.join(" ")
    }

    #[test]
    fn an_answer_is_read_by_its_status() {
        assert_eq!(answer(7, &["f/a"]), Answer::Points(7, vec!["f/a".into()]));
        assert_eq!(read(b"", Some(Status::Ok.into())), Answer::Same);
        assert_eq!(read(b"", Some(Status::RateLimited.into())), Answer::Silent);
        // what a link says that was built before the question
        assert_eq!(
            read(b"", Some(Status::NotSupported.into())),
            Answer::Unknown
        );
        assert_eq!(read(b"x", Some(Status::Ok.into())), Answer::Unknown);
        assert_eq!(read(b"", None), Answer::Unknown);
    }

    /// Every path that is taken makes one key below the link's own root.
    #[test]
    fn only_plain_paths_below_the_link_are_taken() {
        let long = "x".repeat(LONGEST_PATH + 1);
        for p in [
            "",
            "/",
            "/f",
            "f/",
            "f//b",
            ".",
            "..",
            "../k/p",
            "f/../../k",
            "*",
            "**",
            "f/*",
            "f/$*",
            "f/a$*",
            "~val",
            "f/~val",
            "f/~act/x",
            "f/a?b",
            "f/a#b",
            "@/x",
            "f/a b",
            "f/a%2A",
            "f/\u{e9}",
            "f/a\0",
            long.as_str(),
        ] {
            assert!(!is_node(p), "{p:?}");
        }
        for p in ["top", "f/a", "f.1/a-b_c/..x"] {
            assert!(is_node(p), "{p:?}");
            let key = format!("wy/s/downstream/l/{p}/~val");
            assert!(KeyExpr::try_from(key).is_ok());
        }
    }

    /// The keys follow the list of the link, live through a pause of it and go when it stays
    /// away, with their places.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_keys_follow_what_the_link_tells() {
        let all = Arc::new(Semaphore::new(100));
        let (mut d, _) = link(SMALL, &all);
        let now = Instant::now();
        d.take(answer(1, &["f/a", "f/b", "f/*"]), now).await;
        assert_eq!((held(&d).as_str(), d.rev), ("f/a f/b", 1));
        d.take(Answer::Same, now).await;
        d.take(answer(2, &["f/b", "f/c"]), now).await;
        assert_eq!((held(&d).as_str(), d.rev), ("f/b f/c", 2));
        assert_eq!(all.available_permits(), 98);
        for _ in 1..SILENT {
            d.take(Answer::Silent, now).await;
        }
        assert_eq!(held(&d), "f/b f/c");
        d.take(Answer::Silent, now).await;
        assert_eq!((held(&d).as_str(), d.rev), ("", 0));
        assert!(d.session.is_none());
        assert_eq!(all.available_permits(), 100);
        d.take(answer(2, &["f/b"]), now).await;
        d.take(Answer::Unknown, now).await;
        assert_eq!((held(&d).as_str(), all.available_permits()), ("", 100));
        // a link that is removed ends its task
        d.take(answer(3, &["f/b"]), now).await;
        assert_eq!(all.available_permits(), 99);
        drop(d);
        assert_eq!(all.available_permits(), 100);
    }

    /// Whole folders up to the points of a link and the places of all links.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_points_of_a_link_and_of_all_links_are_bounded() {
        let all = Arc::new(Semaphore::new(12));
        let now = Instant::now();
        let list = |rev| {
            let mut l = points("0wide", 0, 5);
            for f in ["a", "b", "c"] {
                l.extend(points(f, 0, 4));
            }
            Answer::Points(rev, l)
        };
        let (mut one, _) = link(SMALL, &all);
        one.take(list(1), now).await;
        assert_eq!(one.keys.len(), 8, "{}", held(&one));
        assert!(!held(&one).contains("wide") && !held(&one).contains('c'));
        assert_eq!(one.rev, 1, "nothing more comes of this list");
        // 4 places are left
        let (mut two, _) = link(SMALL, &all);
        two.take(list(1), now).await;
        assert_eq!((two.keys.len(), two.rev), (4, 0));
        drop(one);
        two.take(list(1), now).await;
        assert_eq!((two.keys.len(), two.rev), (8, 1));
    }

    /// A list that is another each time: no more declarations than the rate, and a new session
    /// before one is out of ids.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_list_that_always_changes_is_held_to_the_rate() {
        let all = Arc::new(Semaphore::new(100));
        let (mut d, opened) = link(SMALL, &all);
        let t0 = Instant::now();
        let mut total = 0;
        let round = |i: usize| Answer::Points(i as u64 + 1, points("f", i * 4, 4));
        for i in 0..50 {
            let before = d.declared;
            d.take(round(i), t0).await;
            total += d.declared.saturating_sub(before);
            assert!(d.keys.len() <= 4);
        }
        assert_eq!(total, SMALL.burst, "the burst and no more");
        assert_eq!(d.rev, 0, "asked again");
        assert_eq!(opened.load(Ordering::SeqCst), 1);
        assert!(d.session.is_none(), "closed with the last key");
        // four seconds give four declarations back
        d.take(round(60), t0 + Duration::from_secs(3)).await;
        assert_eq!(d.keys.len(), 0);
        d.take(round(60), t0 + Duration::from_secs(4)).await;
        assert_eq!(held(&d), "f/p240 f/p241 f/p242 f/p243");

        // with a point that stays, the session stays, until its ids come to an end
        let quick = Limits {
            per_second: 1000.0,
            ..SMALL
        };
        let (mut d, opened) = link(quick, &all);
        let mut most = 0;
        for i in 0..30 {
            let mut l = points("f", i * 3 + 1, 3);
            l.push("f/p0".into());
            let now = t0 + Duration::from_secs(i as u64);
            d.take(Answer::Points(i as u64 + 1, l.clone()), now).await;
            if d.rev == 0 {
                d.take(Answer::Points(i as u64 + 1, l), now).await;
            }
            assert_eq!(d.keys.len(), 4, "round {i}");
            most = most.max(d.declared);
        }
        assert!(most <= quick.session, "{most}");
        assert!(opened.load(Ordering::SeqCst) > 1);
    }

    /// The router forgets a key that left the list, while the session stays: a put beside the
    /// declared keys of a folder looks at each of them, and is cheap again without them.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_dropped_key_leaves_the_router() {
        let all = Arc::new(Semaphore::new(ALL_LINKS));
        let (mut d, opened) = link(LIMITS, &all);
        let now = Instant::now();
        let mut list = points("f", 0, 1000);
        list.push("stays/p".into());
        d.take(Answer::Points(1, list), now).await;
        assert_eq!(d.keys.len(), 1001);
        let session = d.session.clone().unwrap();
        let puts = async || {
            let t = Instant::now();
            for _ in 0..50 {
                session
                    .put("wy/s/downstream/l/f/nobody/~val", "x")
                    .await
                    .unwrap();
            }
            t.elapsed()
        };
        let with = puts().await;
        d.take(answer(2, &["stays/p"]), now).await;
        assert_eq!(
            (held(&d).as_str(), all.available_permits()),
            ("stays/p", ALL_LINKS - 1)
        );
        let without = puts().await;
        assert!(without * 4 < with, "{without:?} against {with:?}");
        assert_eq!(opened.load(Ordering::SeqCst), 1, "the same session");
    }
}
