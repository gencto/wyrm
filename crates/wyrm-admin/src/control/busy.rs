//! The busy points of links in processes of their own (docs/backlog.md §14).
//!
//! Zenoh keeps the route of a key only when a session of the router declared it, and a link's
//! own declaration ends in the link's process. So the broker asks each such link for the points
//! it puts often (`~busy`, `wyrm_link_sdk`'s `keys.rs`) and declares them. The value then comes
//! with its key as text and finds the kept route.
//!
//! Each link has a task and a session of its own here, so none waits for another. What a link
//! tells is held to [`Limits`]: they decide what is declared, never the link. A folder is
//! declared whole or not at all, since a declared key makes the puts of an undeclared one
//! beside it dearer. The places for all links together go to the links that ask first.
//!
//! Every declaration and undeclaration takes the router's tables for itself, and one that is
//! covered by wildcards (every key here is) looks at all they match. So keys come and go in
//! small lots with a pause, and a session is closed only when it has none left: closing takes
//! back what it has under one lock. The sessions that a router still has at its end are kept
//! until it is closed ([`Ended`]): without its wildcards they cost nothing.
//!
//! A link built before the question refuses it and runs as before.

use super::*;
use std::time::Instant;
use tokio::sync::{oneshot, OwnedSemaphorePermit, Semaphore};
use wyrm_core::keyspace::{validate_segment, SUFFIX_BUSY};
use wyrm_core::Attachment;
use wyrm_history::SessionOpener;
use wyrm_link_sdk::{LONGEST_LIST, LONGEST_PATH, MOST_FOLDERS, MOST_TOLD, WIDEST};
use zenoh::key_expr::KeyExpr;

/// How often a link is asked.
const ASK_EVERY: Duration = Duration::from_secs(10);

/// A link whose list finds no place is asked ever more seldom, up to this.
const ASK_SELDOM: Duration = Duration::from_secs(300);

/// How long an answer may take: it comes behind the values that are on the wire already, and a
/// broker without the kept routes may be a minute behind. One that comes later is lost, and the
/// next question waits as long again. The question of a link that goes ends with its connection.
const ANSWER: Duration = Duration::from_secs(120);

/// A key that the link names no more is kept so long, also when the link gives no answer. A
/// link that starts again names its points once they were put often enough, within a minute or
/// two: it finds its keys as they were.
const KEEP: Duration = Duration::from_secs(300);

/// Declared points of all links together.
const ALL_LINKS: usize = 40_000;

/// Keys are declared in a row for so long, then the router has a [`PAUSE`]. A folder that is
/// declared in part is the dearest, so there is little of it.
const DECLARE_LOT: Duration = Duration::from_millis(10);

/// Keys are taken back in a row for so long; then the router has a pause as long as that took,
/// [`PAUSE`] at least. By time, since one undeclaration costs microseconds or milliseconds: it
/// grows with the keys that the wildcards match.
const RELEASE_LOT: Duration = Duration::from_millis(1);

const PAUSE: Duration = Duration::from_millis(5);

/// The lots of one piece of work. Made when the work begins: the time before it counts for none.
struct Pace {
    since: Instant,
    lot: Duration,
}

impl Pace {
    fn of(lot: Duration) -> Self {
        Self {
            since: Instant::now(),
            lot,
        }
    }

    /// After each key.
    async fn step(&mut self) {
        let took = self.since.elapsed();
        if took >= self.lot {
            let pause = if self.lot == RELEASE_LOT { took } else { PAUSE };
            tokio::time::sleep(pause.max(PAUSE)).await;
            self.since = Instant::now();
        }
    }
}

/// The bounds of one link.
#[derive(Debug, Clone, Copy)]
struct Limits {
    /// Declared points.
    points: usize,
    /// Folders with declared points.
    folders: usize,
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
    points: MOST_TOLD,
    folders: MOST_FOLDERS,
    folder: WIDEST,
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
    /// A list the broker does not take.
    Refused(&'static str),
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
    // a task whose end is dropped takes its keys back, then ends
    let mut links: HashMap<String, oneshot::Sender<()>> = HashMap::new();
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
        links.retain(|id, end| now.contains(id) && !end.is_closed());
        for id in now {
            links.entry(id).or_insert_with_key(|id| {
                let root = format!("wy/{}/downstream/{id}", ctl.cfg.site);
                let keys = LinkKeys::new(
                    root,
                    open.clone(),
                    all.clone(),
                    LIMITS,
                    ctl.busy_ended.clone(),
                );
                let (end, ended) = oneshot::channel();
                tasks.spawn(follow_link(session.clone(), keys, ended));
                end
            });
        }
    }
}

async fn follow_link(session: Session, mut keys: LinkKeys, mut ended: oneshot::Receiver<()>) {
    loop {
        let answer = tokio::select! {
            a = ask(&session, &keys.root, keys.rev) => a,
            _ = &mut ended => break,
        };
        keys.take(answer, Instant::now()).await;
        tokio::select! {
            () = tokio::time::sleep(keys.wait) => {}
            _ = &mut ended => break,
        }
    }
    keys.close().await;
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
            return Answer::Refused("the list is too long");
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
    match read_list(payload) {
        Ok((_, paths)) if paths.is_none() => Answer::Refused("the list has too many points"),
        Ok((rev, paths)) => Answer::Points(rev, paths.unwrap_or_default()),
        Err(_) => Answer::Refused("the list is not one of paths"),
    }
}

/// The sample `[path]` with its time. Nothing but texts in one array is read, and no more than
/// [`MOST_TOLD`] of them (`None`: there are more), so what it takes follows from the bytes.
fn read_list(payload: &[u8]) -> Result<(u64, Option<Vec<String>>), minicbor::decode::Error> {
    let bad = minicbor::decode::Error::message;
    let mut d = minicbor::Decoder::new(payload);
    let (mut rev, mut paths) = (0, Some(Vec::new()));
    for _ in 0..d.map()?.filter(|n| *n <= 3).ok_or_else(|| bad("fields"))? {
        match d.u8()? {
            0 => {
                let n = d.array()?.ok_or_else(|| bad("an array without length"))?;
                if n > MOST_TOLD as u64 {
                    return Ok((rev, None));
                }
                let list: Result<Vec<String>, _> =
                    (0..n).map(|_| d.str().map(str::to_owned)).collect();
                paths = Some(list?);
            }
            1 => drop(d.u8()?),
            2 => rev = d.u64()?,
            _ => return Err(bad("an unknown field")),
        }
    }
    Ok((rev, paths))
}

/// Is `path` that of a node below the link: plain segments only, so that `<root>/<path>/~val`
/// is one key under the root?
fn is_node(path: &str) -> bool {
    path.len() <= LONGEST_PATH
        && path
            .split('/')
            .all(|s| validate_segment(s).is_ok() && s != "." && s != "..")
}

fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(f, _)| f)
}

/// The points of `paths` by folder.
fn folders(paths: Vec<String>) -> BTreeMap<String, BTreeSet<String>> {
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for p in paths.into_iter().filter(|p| is_node(p)) {
        out.entry(folder_of(&p).to_owned()).or_default().insert(p);
    }
    out
}

/// A declared key.
struct Held {
    /// Dropped first: the place is free once the router has let the key go.
    key: KeyExpr<'static>,
    _place: OwnedSemaphorePermit,
    /// Since when the link names it no more.
    unnamed: Option<Instant>,
}

/// What a link had when its router went: dropped once that is closed.
pub(super) struct Leftover {
    _keys: HashMap<String, Held>,
    _session: Session,
}

/// The [`Leftover`]s of the router before.
pub(super) type Ended = Arc<Mutex<Vec<Leftover>>>;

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
    /// Since when the link gives no answer.
    silent: Option<Instant>,
    /// Until the next question.
    wait: Duration,
    /// That something of its list is not declared was logged.
    logged: bool,
    ended: Ended,
}

impl Drop for LinkKeys {
    fn drop(&mut self) {
        if let Some(session) = self.session.take() {
            let left = Leftover {
                _keys: std::mem::take(&mut self.keys),
                _session: session,
            };
            let mut ended = self.ended.lock().unwrap_or_else(|p| p.into_inner());
            ended.push(left);
        }
    }
}

impl LinkKeys {
    fn new(
        root: String,
        open: SessionOpener,
        all: Arc<Semaphore>,
        limits: Limits,
        ended: Ended,
    ) -> Self {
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
            silent: None,
            wait: ASK_EVERY,
            logged: false,
            ended,
        }
    }

    fn log_once(&mut self, why: &str) {
        if !std::mem::replace(&mut self.logged, true) {
            info!(link = %self.root, "not every busy point has a kept route: {why}");
        }
    }

    /// Takes back the keys for which `goes` says so, in small lots.
    async fn release(&mut self, mut goes: impl FnMut(&str, &Held) -> bool) {
        let mut pace = Pace::of(RELEASE_LOT);
        let gone: Vec<Held> = self
            .keys
            .extract_if(|p, h| goes(p, h))
            .map(|(_, h)| h)
            .collect();
        for h in gone {
            drop(h);
            pace.step().await;
        }
    }

    /// Takes back every key, then ends the session.
    async fn close(&mut self) {
        self.release(|_, _| true).await;
        self.declared = 0;
        if let Some(s) = self.session.take() {
            if let Err(e) = s.close().await {
                debug!("{}: the session of its keys: {e}", self.root);
            }
        }
    }

    async fn take(&mut self, answer: Answer, now: Instant) {
        match answer {
            Answer::Silent => {
                let since = *self.silent.get_or_insert(now);
                if now.duration_since(since) >= KEEP {
                    self.rev = 0;
                    self.close().await;
                }
                return;
            }
            Answer::Same => (self.silent, self.wait) = (None, ASK_EVERY),
            Answer::Unknown => {
                self.rev = 0;
                self.close().await;
            }
            Answer::Refused(why) => {
                self.log_once(why);
                self.rev = 0;
                self.wait = self.longer();
                self.close().await;
            }
            Answer::Points(rev, paths) => {
                self.silent = None;
                let before = self.declared;
                let whole = self.follow_list(paths, now).await;
                // a list that is not declared whole is asked for again
                self.rev = if whole { rev } else { 0 };
                self.wait = match whole || self.declared != before {
                    true => ASK_EVERY,
                    false => self.longer(),
                };
            }
        }
        self.release(|_, h| h.unnamed.is_some_and(|t| now.duration_since(t) >= KEEP))
            .await;
        if self.keys.is_empty() {
            self.close().await;
        }
    }

    fn longer(&self) -> Duration {
        (self.wait * 2).min(ASK_SELDOM)
    }

    /// The folders of a list that fit in the limits: those that have keys come first, then by
    /// name.
    fn fitting(&self, paths: Vec<String>) -> (Vec<(String, BTreeSet<String>)>, bool) {
        let held: HashSet<&str> = self.keys.keys().map(|p| folder_of(p)).collect();
        let mut all: Vec<_> = folders(paths).into_iter().collect();
        all.sort_by_key(|(f, _)| !held.contains(f.as_str()));
        let listed = all.len();
        let mut points = 0;
        let mut out = Vec::new();
        for (folder, of) in all {
            if of.len() <= self.limits.folder
                && points + of.len() <= self.limits.points
                && out.len() < self.limits.folders
            {
                points += of.len();
                out.push((folder, of));
            }
        }
        let cut = out.len() < listed;
        (out, cut)
    }

    /// Makes the keys those of `paths`, as far as the limits go; `false`: more may be declared
    /// later.
    async fn follow_list(&mut self, paths: Vec<String>, now: Instant) -> bool {
        let listed: HashSet<String> = paths.iter().map(|p| folder_of(p).to_owned()).collect();
        let (fits, cut) = self.fitting(paths);
        if cut {
            self.log_once("the link has more of them, or wider folders, than the broker takes");
        }
        let mut unnamed: HashSet<String> = HashSet::new();
        {
            let named: HashSet<&String> = fits.iter().flat_map(|(_, of)| of).collect();
            for (p, h) in &mut self.keys {
                if named.contains(p) {
                    h.unnamed = None;
                } else {
                    h.unnamed.get_or_insert(now);
                    unnamed.insert(folder_of(p).to_owned());
                }
            }
        }
        // a folder that does not fit has no keys, and points the link names no more make room
        // for those it names
        let points: usize = fits.iter().map(|(_, of)| of.len()).sum();
        let kept = self.keys.values().filter(|h| h.unnamed.is_some()).count();
        let accepted: HashSet<&str> = fits.iter().map(|(f, _)| f.as_str()).collect();
        let more = unnamed
            .iter()
            .filter(|f| !accepted.contains(f.as_str()))
            .count();
        let full = points + kept > self.limits.points || fits.len() + more > self.limits.folders;
        self.release(|p, h| {
            let f = folder_of(p);
            h.unnamed.is_some() && (full || (listed.contains(f) && !accepted.contains(f)))
        })
        .await;
        if let Some(since) = self.since.replace(now) {
            let back = now.duration_since(since).as_secs_f64() * self.limits.per_second;
            self.left = (self.left + back).min(self.limits.burst as f64);
        }
        let mut whole = true;
        for (folder, of) in fits {
            let new: Vec<String> = of
                .into_iter()
                .filter(|p| !self.keys.contains_key(p))
                .collect();
            if new.is_empty() {
                continue;
            }
            let places = u32::try_from(new.len())
                .ok()
                .and_then(|n| self.all.clone().try_acquire_many_owned(n).ok());
            let Some(places) = places else {
                self.log_once("the places for all links are taken");
                self.release(|p, _| folder_of(p) == folder).await;
                whole = false;
                continue;
            };
            if new.len() as f64 > self.left {
                whole = false;
                continue;
            }
            if self.declared + new.len() > self.limits.session && !self.renew().await {
                return false;
            }
            self.left -= new.len() as f64;
            if !self.declare(new, places).await {
                return false;
            }
        }
        whole
    }

    /// Moves the keys to a new session, whose ids start anew.
    async fn renew(&mut self) -> bool {
        let Some(new) = self.opened().await else {
            return false;
        };
        let old = self.session.replace(new);
        self.declared = 0;
        let paths: Vec<String> = self.keys.keys().cloned().collect();
        let mut pace = Pace::of(DECLARE_LOT);
        for p in paths {
            let Some(key) = self.key(&p, &mut pace).await else {
                // the old session ends below, and this key with it
                self.keys.remove(&p);
                continue;
            };
            if let Some(h) = self.keys.get_mut(&p) {
                h.key = key;
            }
        }
        if let Some(s) = old {
            if let Err(e) = s.close().await {
                debug!("{}: the session of its keys: {e}", self.root);
            }
        }
        true
    }

    async fn opened(&self) -> Option<Session> {
        (self.open)()
            .await
            .inspect_err(|e| debug!("{}: no session for its keys: {e}", self.root))
            .ok()
    }

    /// Declares the key of the point `p`.
    async fn key(&mut self, p: &str, pace: &mut Pace) -> Option<KeyExpr<'static>> {
        let session = self.session.as_ref()?;
        let key = session
            .declare_keyexpr(format!("{}/{p}/~val", self.root))
            .await
            .inspect_err(|e| debug!("{}/{p}: the key is not declared: {e}", self.root))
            .ok();
        self.declared += 1;
        pace.step().await;
        key
    }

    async fn declare(&mut self, new: Vec<String>, mut places: OwnedSemaphorePermit) -> bool {
        if self.session.is_none() {
            self.session = self.opened().await;
        }
        let mut pace = Pace::of(DECLARE_LOT);
        for p in new {
            let (Some(key), Some(place)) = (self.key(&p, &mut pace).await, places.split(1)) else {
                return false;
            };
            let held = Held {
                key,
                _place: place,
                unnamed: None,
            };
            self.keys.insert(p, held);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use zenoh::internal::runtime::{Runtime, RuntimeBuilder};

    const SMALL: Limits = Limits {
        points: 10,
        folders: 4,
        folder: 4,
        burst: 12,
        per_second: 1.0,
        session: 20,
    };

    fn sample(rev: u64, items: Vec<Value>) -> Vec<u8> {
        let (v, q, t) = (Value::Array(items), Quality::Good, rev);
        wyrm_core::codec::to_vec(&wyrm_core::Sample { v, q, t }).unwrap()
    }

    fn answer(rev: u64, paths: &[&str]) -> Answer {
        let items = paths.iter().map(|p| Value::Str((*p).to_owned())).collect();
        read(&sample(rev, items), Some(Status::Ok.into()))
    }

    /// `n` points of the folder `f`, from `first`.
    fn points(f: &str, first: usize, n: usize) -> Vec<String> {
        (first..first + n).map(|i| format!("{f}/p{i}")).collect()
    }

    async fn router() -> Runtime {
        let mut cfg = zenoh::Config::default();
        cfg.insert_json5("mode", "\"router\"").unwrap();
        cfg.insert_json5("listen/endpoints", "[]").unwrap();
        cfg.insert_json5("scouting/multicast/enabled", "false")
            .unwrap();
        let mut rt = RuntimeBuilder::new(cfg).build().await.unwrap();
        rt.start().await.unwrap();
        rt
    }

    async fn session(rt: &Runtime) -> Session {
        zenoh::session::init(rt.clone().into()).await.unwrap()
    }

    /// The keys of the link `id` on sessions of the router `rt`, which are counted.
    fn link_on(
        rt: &Runtime,
        id: &str,
        limits: Limits,
        all: &Arc<Semaphore>,
    ) -> (LinkKeys, Arc<AtomicUsize>) {
        let opened = Arc::new(AtomicUsize::new(0));
        let (count, rt) = (opened.clone(), rt.clone());
        let open: SessionOpener = Arc::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
            let rt = rt.clone();
            Box::pin(async move { zenoh::session::init(rt.into()).await })
        });
        let root = format!("wy/s/downstream/{id}");
        let keys = LinkKeys::new(root, open, all.clone(), limits, Ended::default());
        (keys, opened)
    }

    async fn link(limits: Limits, all: &Arc<Semaphore>) -> (LinkKeys, Arc<AtomicUsize>) {
        link_on(&router().await, "l", limits, all)
    }

    fn held(d: &LinkKeys) -> String {
        let mut k: Vec<&str> = d.keys.keys().map(String::as_str).collect();
        k.sort_unstable();
        k.join(" ")
    }

    #[test]
    fn an_answer_is_read_by_its_status() {
        assert_eq!(answer(7, &["f/a"]), Answer::Points(7, vec!["f/a".into()]));
        assert_eq!(answer(0, &[]), Answer::Points(0, Vec::new()));
        assert_eq!(read(b"", Some(Status::Ok.into())), Answer::Same);
        assert_eq!(read(b"", Some(Status::RateLimited.into())), Answer::Silent);
        // what a link says that was built before the question
        assert_eq!(
            read(b"", Some(Status::NotSupported.into())),
            Answer::Unknown
        );
        assert_eq!(read(b"", None), Answer::Unknown);
    }

    /// Texts in one array and nothing else, up to their number.
    #[test]
    fn a_list_is_read_as_far_as_the_limit() {
        let ok = Some(Status::Ok.into());
        let refused = |items: Vec<Value>| matches!(read(&sample(1, items), ok), Answer::Refused(_));
        let text = |i: usize| Value::Str(format!("f/{i}"));
        assert!(!refused((0..MOST_TOLD).map(text).collect()));
        assert!(refused((0..=MOST_TOLD).map(text).collect()));
        assert!(refused(vec![Value::Null; 3]));
        assert!(refused(vec![Value::Array(vec![text(1)])]));
        assert!(matches!(read(b"x", ok), Answer::Refused(_)));
        // an array that says it is longer than its bytes
        assert!(matches!(
            read(&[0xa1, 0, 0x99, 0x20, 0], ok),
            Answer::Refused(_)
        ));
        // a field of a later version could hold anything
        assert!(matches!(
            read(&[0xa1, 9, 0x81, 0x81, 0], ok),
            Answer::Refused(_)
        ));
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

    /// The keys follow the list of the link; one that is named no more goes after a while, with
    /// its place.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_keys_follow_what_the_link_tells() {
        let all = Arc::new(Semaphore::new(100));
        let (mut d, _) = link(SMALL, &all).await;
        let t0 = Instant::now();
        d.take(answer(1, &["f/a", "f/b", "f/*"]), t0).await;
        assert_eq!((held(&d).as_str(), d.rev), ("f/a f/b", 1));
        d.take(Answer::Same, t0).await;
        d.take(answer(2, &["f/b", "f/c"]), t0).await;
        assert_eq!((held(&d).as_str(), d.rev), ("f/a f/b f/c", 2));
        d.take(Answer::Same, t0 + KEEP).await;
        assert_eq!(held(&d), "f/b f/c");
        assert_eq!(all.available_permits(), 98);
        // refused, or a link built before the question
        for last in [Answer::Unknown, Answer::Refused("x")] {
            d.take(last, t0 + KEEP).await;
            assert_eq!((held(&d).as_str(), d.rev), ("", 0));
            assert!(d.session.is_none());
            assert_eq!(all.available_permits(), 100);
            d.take(answer(2, &["f/b"]), t0 + KEEP).await;
        }
        assert_eq!(held(&d), "f/b");
    }

    /// A link that starts again is silent, then has nothing to tell, then names its folders one
    /// by one: its keys are as they were, and none is declared a second time.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_link_that_starts_again_finds_its_keys() {
        let all = Arc::new(Semaphore::new(100));
        let (mut d, opened) = link(SMALL, &all).await;
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        d.take(answer(1, &["f/a", "f/b", "g/a"]), at(0)).await;
        for s in [10, 20, 60] {
            d.take(Answer::Silent, at(s)).await;
        }
        for s in [70, 80] {
            d.take(answer(0, &[]), at(s)).await;
        }
        d.take(answer(5, &["f/a", "f/b"]), at(130)).await;
        assert_eq!(held(&d), "f/a f/b g/a");
        d.take(answer(6, &["f/a", "f/b", "g/a"]), at(190)).await;
        d.take(Answer::Same, at(190) + KEEP).await;
        assert_eq!(held(&d), "f/a f/b g/a");
        assert_eq!((d.declared, opened.load(Ordering::SeqCst)), (3, 1));
        // one that stays away loses them
        d.take(Answer::Silent, at(500)).await;
        d.take(Answer::Silent, at(499) + KEEP).await;
        assert_eq!(d.keys.len(), 3);
        d.take(Answer::Silent, at(500) + KEEP).await;
        assert_eq!((d.keys.len(), all.available_permits()), (0, 100));
    }

    /// Whole folders up to the points and folders of a link; one that grows past them has no
    /// keys at all.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_folder_has_every_key_or_none() {
        let all = Arc::new(Semaphore::new(100));
        let quick = Limits {
            burst: 100,
            session: 100,
            ..SMALL
        };
        let now = Instant::now();
        let list = |folders: &[(&str, usize)]| {
            let paths = folders.iter().flat_map(|(f, n)| points(f, 0, *n));
            Answer::Points(1, paths.collect())
        };
        let (mut d, _) = link(quick, &all).await;
        let count = |d: &LinkKeys, f: &str| d.keys.keys().filter(|p| folder_of(p) == f).count();
        d.take(list(&[("0wide", 5), ("a", 4), ("b", 4), ("c", 4)]), now)
            .await;
        assert_eq!(held(&d).matches('/').count(), 8);
        assert_eq!((count(&d, "a"), count(&d, "b"), d.rev), (4, 4, 1));
        assert!(d.logged);
        // folders that have keys come before a new one, whatever its name
        d.take(list(&[("0", 3), ("a", 4), ("b", 4)]), now).await;
        assert_eq!((count(&d, "0"), count(&d, "a"), count(&d, "b")), (0, 4, 4));
        // wider than a folder may be
        d.take(list(&[("a", 5), ("b", 4)]), now).await;
        assert_eq!((count(&d, "a"), count(&d, "b")), (0, 4));
        // past the points of the link
        d.take(list(&[("a", 3), ("b", 2), ("c", 4)]), now).await;
        assert_eq!(d.keys.len(), 9);
        d.take(list(&[("a", 3), ("b", 4), ("c", 4)]), now).await;
        assert_eq!((count(&d, "a"), count(&d, "b"), count(&d, "c")), (3, 4, 0));
        // folders of one point
        let (mut d, _) = link(quick, &all).await;
        let one: Vec<_> = (0..9).map(|i| (format!("f{i}"), 1)).collect();
        let one: Vec<_> = one.iter().map(|(f, n)| (f.as_str(), *n)).collect();
        d.take(list(&one), now).await;
        assert_eq!(held(&d), "f0/p0 f1/p0 f2/p0 f3/p0");
        // what is named no more makes room at once
        d.take(list(&[("g", 4), ("h", 4)]), now).await;
        assert_eq!((count(&d, "g"), count(&d, "h"), d.keys.len()), (4, 4, 8));
    }

    /// Without a place for all of it a folder has no key, and the link is asked more seldom
    /// until there is one.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_places_of_all_links_are_bounded() {
        let all = Arc::new(Semaphore::new(5));
        let now = Instant::now();
        let list = |n| Answer::Points(1, points("f", 0, n));
        let rt = router().await;
        let (mut one, _) = link_on(&rt, "one", SMALL, &all);
        one.take(list(3), now).await;
        let (mut two, _) = link_on(&rt, "two", SMALL, &all);
        two.take(list(2), now).await;
        assert_eq!((one.keys.len(), two.keys.len()), (3, 2));
        two.take(list(3), now).await;
        assert_eq!((two.keys.len(), two.rev), (0, 0), "not two of three");
        assert_eq!(two.wait, ASK_EVERY * 2);
        two.take(list(3), now).await;
        assert_eq!(two.wait, ASK_EVERY * 4);
        for _ in 0..9 {
            two.take(list(3), now).await;
        }
        assert_eq!(two.wait, ASK_SELDOM);
        one.close().await;
        two.take(list(3), now).await;
        assert_eq!((two.keys.len(), two.rev, two.wait), (3, 1, ASK_EVERY));
    }

    /// A list that is another each time: no more declarations than the rate, and a new session
    /// before one is out of ids.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_list_that_always_changes_is_held_to_the_rate() {
        let all = Arc::new(Semaphore::new(100));
        let (mut d, opened) = link(SMALL, &all).await;
        let t0 = Instant::now();
        let round = |i: usize| Answer::Points(i as u64 + 1, points("f", i * 4, 4));
        for i in 0..50 {
            d.take(round(i), t0).await;
            assert!(d.keys.len() <= SMALL.points);
        }
        assert_eq!(d.left, 0.0, "the burst and no more");
        assert!(d.declared <= SMALL.burst);
        assert_eq!(d.rev, 0, "asked again");
        // four seconds give four declarations back
        d.take(round(60), t0 + Duration::from_secs(3)).await;
        assert!(!held(&d).contains("p240"));
        d.take(round(60), t0 + Duration::from_secs(4)).await;
        assert!(held(&d).contains("f/p240 f/p241 f/p242 f/p243"));
        assert!(opened.load(Ordering::SeqCst) <= 2);

        // the ids of a session come to an end: the keys move to the next one, none is missing
        let quick = Limits {
            per_second: 1000.0,
            ..SMALL
        };
        let (mut d, opened) = link(quick, &all).await;
        for i in 0..30 {
            let mut l = points("f", i * 3 + 1, 3);
            l.push("f/p0".into());
            let now = t0 + Duration::from_secs(i as u64);
            d.take(Answer::Points(i as u64 + 1, l), now).await;
            assert_eq!(d.rev, i as u64 + 1, "declared whole");
            assert!(d.declared <= quick.session, "{}", d.declared);
        }
        assert!(opened.load(Ordering::SeqCst) > 2);
    }

    /// The router forgets a key that went, while the session stays: a put beside the declared
    /// keys of a folder looks at each of them, and is cheap again without them.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_dropped_key_leaves_the_router() {
        let all = Arc::new(Semaphore::new(ALL_LINKS));
        let rt = router().await;
        let (mut d, opened) = link_on(&rt, "l", LIMITS, &all);
        let now = Instant::now();
        let mut list = points("f", 0, 1000);
        list.push("stays/p".into());
        d.take(Answer::Points(1, list), now).await;
        assert_eq!(d.keys.len(), 1001);
        let putter = session(&rt).await;
        // the quickest of several rounds: what else runs here only makes one slower
        let puts = async || {
            let mut best = Duration::MAX;
            for _ in 0..10 {
                let t = Instant::now();
                for _ in 0..50 {
                    let key = "wy/s/downstream/l/f/nobody/~val";
                    putter.put(key, "x").await.unwrap();
                }
                best = best.min(t.elapsed());
            }
            best
        };
        let with = puts().await;
        d.take(answer(2, &["stays/p"]), now).await;
        d.take(Answer::Same, now + KEEP).await;
        assert_eq!(
            (held(&d).as_str(), all.available_permits()),
            ("stays/p", ALL_LINKS - 1)
        );
        let without = puts().await;
        assert!(without * 4 < with, "{without:?} against {with:?}");
        assert_eq!(opened.load(Ordering::SeqCst), 1, "the same session");
    }

    /// While the keys of a removed link go, what else runs here has its turn between the lots.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_keys_of_a_removed_link_go_in_lots() {
        const N: usize = 1_000;
        let all = Arc::new(Semaphore::new(ALL_LINKS));
        let rt = router().await;
        let ui = session(&rt).await;
        let _sub = ui.declare_subscriber("wy/s/**").callback(|_| {}).await;
        let (mut d, _) = link_on(&rt, "l", LIMITS, &all);
        d.take(Answer::Points(1, points("f", 0, N)), Instant::now())
            .await;
        assert_eq!(d.keys.len(), N);
        // one task: the turns are those that the release gives
        let mut turns = 0;
        let mut release = std::pin::pin!(d.release(|_, _| true));
        loop {
            tokio::select! {
                biased;
                () = &mut release => break,
                () = tokio::time::sleep(Duration::from_millis(1)) => turns += 1,
            }
        }
        assert!(turns >= 10, "{turns}");
        // and a link that is removed goes that way
        let (end, ended) = oneshot::channel();
        drop(end);
        let (mut d, _) = link_on(&rt, "m", LIMITS, &all);
        d.take(Answer::Points(1, points("f", 0, 9)), Instant::now())
            .await;
        follow_link(ui.clone(), d, ended).await;
        assert_eq!(all.available_permits(), ALL_LINKS);
    }

    /// The time since the last list is no work: points that come later are declared at once.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_later_list_does_not_wait() {
        let all = Arc::new(Semaphore::new(ALL_LINKS));
        let (mut d, _) = link(LIMITS, &all).await;
        for n in [1, 100] {
            tokio::time::sleep(Duration::from_secs(3)).await;
            let t = Instant::now();
            d.take(Answer::Points(n as u64, points("f", 0, n)), t).await;
            assert_eq!(d.keys.len(), n);
            assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
        }
    }

    /// A lot ends by its time, and its pause is no shorter than the lot was.
    #[tokio::test]
    async fn a_lot_has_a_pause_as_long_as_itself() {
        let mut pace = Pace::of(RELEASE_LOT);
        std::thread::sleep(PAUSE * 3);
        let t = Instant::now();
        pace.step().await;
        assert!(t.elapsed() >= PAUSE * 3);
    }

    /// A router that goes takes its tasks with it: their keys stay until it is closed.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_keys_of_a_router_that_goes_stay_until_its_end() {
        let all = Arc::new(Semaphore::new(100));
        let rt = router().await;
        let (mut d, _) = link_on(&rt, "l", SMALL, &all);
        d.take(answer(1, &["f/a", "f/b"]), Instant::now()).await;
        let ended = d.ended.clone();
        let (_end, over) = oneshot::channel();
        let task = tokio::spawn(follow_link(session(&rt).await, d, over));
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        assert_eq!(
            (ended.lock().unwrap().len(), all.available_permits()),
            (1, 98)
        );
        rt.close().await.unwrap();
        ended.lock().unwrap().clear();
        assert_eq!(all.available_permits(), 100);
    }

    /// The worst put of another session while `work` runs.
    async fn worst_put<T>(rt: &Runtime, work: impl Future<Output = T>) -> (Duration, Duration, T) {
        let (s, stop) = (session(rt).await, Arc::new(AtomicUsize::new(0)));
        let stopped = stop.clone();
        let puts = std::thread::spawn(move || {
            use zenoh::Wait;
            let mut worst = Duration::ZERO;
            while stopped.load(Ordering::SeqCst) == 0 {
                let t = Instant::now();
                s.put("wy/s/pub/other/~meta", "x").wait().unwrap();
                worst = worst.max(t.elapsed());
                std::thread::sleep(Duration::from_micros(200));
            }
            worst
        });
        let t = Instant::now();
        let out = work.await;
        let took = t.elapsed();
        stop.store(1, Ordering::SeqCst);
        (puts.join().unwrap(), took, out)
    }

    /// What the declared keys of four links cost a router that has wildcards
    /// (docs/backlog.md §14).
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "a measurement: some minutes"]
    async fn measure_forty_thousand_keys() {
        let all = Arc::new(Semaphore::new(ALL_LINKS));
        let rt = router().await;
        let ui = session(&rt).await;
        let mut held = Vec::new();
        for k in [
            "wy/s/**",
            "wy/s/downstream/**/~val",
            "wy/s/downstream/*/**",
            "wy/**/~val",
        ] {
            held.push(ui.declare_subscriber(k).callback(|_| {}).await.unwrap());
        }
        let mut answers = Vec::new();
        for k in ["wy/s/downstream/**/~val", "wy/s/**"] {
            answers.push(ui.declare_queryable(k).callback(drop).await.unwrap());
        }
        let walk = async |keys: usize| {
            let (mut get, mut sub) = (Duration::MAX, Duration::MAX);
            for i in 0..5 {
                let t = Instant::now();
                let r = ui.get("wy/s/downstream/**/~val").await.unwrap();
                while r.recv_async().await.is_ok() {}
                get = get.min(t.elapsed());
                let k = format!("wy/s/downstream/**/p{i}/~val");
                let (worst, took, _) = worst_put(&rt, async {
                    ui.declare_subscriber(k).callback(|_| {}).await
                })
                .await;
                sub = sub.min(took);
                println!("  {keys}: subscriber {took:?}, worst put meanwhile {worst:?}");
            }
            println!("{keys} keys: wildcard get {get:?}, wildcard subscriber {sub:?}");
        };
        walk(0).await;
        let mut links = Vec::new();
        for l in 0..4 {
            let (mut d, _) = link_on(&rt, &format!("l{l}"), LIMITS, &all);
            let list = (0..5).flat_map(|f| points(&format!("f{f}"), 0, 2_000));
            let list = Answer::Points(1, list.collect());
            let (worst, took, ()) = worst_put(&rt, d.take(list, Instant::now())).await;
            println!("link {l}: 10 000 declared in {took:?}, worst put {worst:?}");
            links.push(d);
            walk((l + 1) * 10_000).await;
        }
        let (mut a, mut b) = (links.remove(0), links.remove(0));
        let (worst, took, ()) = worst_put(&rt, a.close()).await;
        println!("in lots: gone in {took:?}, worst put {worst:?}");
        let s = b.session.take().unwrap();
        let (worst, took, _) = worst_put(&rt, async { s.close().await }).await;
        println!("at once: gone in {took:?}, worst put {worst:?}");
        // the router ends with 20 000 keys, then their sessions
        let t = Instant::now();
        ui.close().await.unwrap();
        println!("the session of the wildcards closed in {:?}", t.elapsed());
        let t = Instant::now();
        rt.close().await.unwrap();
        println!("the router closed in {:?}", t.elapsed());
        let t = Instant::now();
        drop(links);
        println!("the sessions of 20 000 keys after it: {:?}", t.elapsed());
    }
}
