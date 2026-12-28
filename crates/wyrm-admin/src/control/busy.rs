//! The busy points of links in processes of their own (docs/backlog.md §14).
//!
//! Zenoh keeps the route of a key only when a session of the router declared it, and a link's
//! own declaration ends in the link's process. So the broker asks each such link for the points
//! it puts often (`~busy`, `wyrm_link_sdk`'s `keys.rs`) and declares them on a session that does
//! nothing else. The value then comes with its key as text and finds the kept route.
//!
//! A link built before the question refuses it and runs as before.

use super::*;
use wyrm_core::keyspace::SUFFIX_BUSY;
use wyrm_core::{Attachment, Sample};
use zenoh::key_expr::KeyExpr;

/// How often the links are asked.
const ASK_EVERY: Duration = Duration::from_secs(10);

/// How long an answer may take: it comes behind the values that are on the wire already, and a
/// broker without the kept routes may be seconds behind. The answers of the other links are
/// taken meanwhile; only the next round waits.
const ANSWER: Duration = Duration::from_secs(30);

/// The keys of a link that gave no answer so many times in a row are dropped: it is gone. One
/// that is busy, or starts again at once, keeps them.
const SILENT: u32 = 3;

/// Most points of one link; those of a folder over `WIDEST` are not declared at all.
const MOST: usize = 65_536;

/// After so many declarations the router has a pause: each takes its tables for itself.
const AT_ONCE: usize = 64;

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

/// The declared points of one link.
#[derive(Default)]
struct Declared {
    rev: u64,
    silent: u32,
    keys: HashMap<String, KeyExpr<'static>>,
}

/// Asks the links until the router goes.
pub(super) async fn follow(ctl: Arc<Control>, session: Session) {
    // the admin's session has subscribers of its own, and each declaration is checked
    // against all of them
    let own = match ctl.history.opener() {
        None => session.clone(),
        Some(open) => match open().await {
            Ok(s) => s,
            Err(e) => {
                warn!("the busy points of links are not declared: {e}");
                return;
            }
        },
    };
    let mut links: HashMap<String, Declared> = HashMap::new();
    let mut tick = tokio::time::interval(ASK_EVERY);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tick.tick().await;
        let ids: Vec<String> = ctl
            .registry()
            .links
            .values()
            .filter(|d| d.mode.is_remote())
            .map(|d| d.id.clone())
            .collect();
        links.retain(|id, _| ids.contains(id));
        let mut asked = tokio::task::JoinSet::new();
        for id in ids {
            let seen = links.get(&id).map_or(0, |d| d.rev);
            let root = format!("wy/{}/downstream/{id}", ctl.cfg.site);
            let session = session.clone();
            asked.spawn(async move { (ask(&session, &root, seen).await, root, id) });
        }
        while let Some(r) = asked.join_next().await {
            let Ok((answer, root, id)) = r else { continue };
            links.entry(id).or_default().take(&own, &root, answer).await;
        }
    }
}

async fn ask(session: &Session, root: &str, seen: u64) -> Answer {
    let selector = format!("{root}/{SUFFIX_BUSY}?rev={seen}");
    // the answer has the priority of the question and overtakes the link's values: a broker
    // that is behind with them needs it most
    let Ok(replies) = session
        .get(&selector)
        .priority(zenoh::qos::Priority::InteractiveHigh)
        .congestion_control(zenoh::qos::CongestionControl::Block)
        .express(true)
        .timeout(ANSWER)
        .await
    else {
        return Answer::Silent;
    };
    while let Ok(r) = replies.recv_async().await {
        let Ok(s) = r.result() else { continue };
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

/// The points of `paths` that are declared: node paths, of folders that are not too wide.
fn wanted(paths: Vec<String>) -> HashSet<String> {
    let parent = |p: &str| p.rsplit_once('/').map_or("", |(f, _)| f).to_owned();
    let mut wide: HashMap<String, usize> = HashMap::new();
    let paths: HashSet<String> = paths
        .into_iter()
        .take(MOST)
        .filter(|p| {
            p.split('/')
                .all(|s| wyrm_core::keyspace::validate_segment(s).is_ok())
        })
        .collect();
    for p in &paths {
        *wide.entry(parent(p)).or_default() += 1;
    }
    paths
        .into_iter()
        .filter(|p| {
            wide.get(&parent(p))
                .is_none_or(|n| *n <= wyrm_link_sdk::WIDEST)
        })
        .collect()
}

impl Declared {
    async fn take(&mut self, session: &Session, root: &str, answer: Answer) {
        let paths = match answer {
            Answer::Same => {
                self.silent = 0;
                return;
            }
            Answer::Silent if self.silent + 1 < SILENT => {
                self.silent += 1;
                return;
            }
            Answer::Points(rev, paths) => {
                (self.rev, self.silent) = (rev, 0);
                wanted(paths)
            }
            Answer::Silent | Answer::Unknown => {
                self.rev = 0;
                HashSet::new()
            }
        };
        // a key that is dropped is undeclared
        self.keys.retain(|p, _| paths.contains(p));
        let mut new = 0usize;
        for p in paths {
            if self.keys.contains_key(&p) {
                continue;
            }
            match session.declare_keyexpr(format!("{root}/{p}/~val")).await {
                Ok(k) => {
                    self.keys.insert(p, k);
                }
                Err(e) => {
                    debug!("{root}/{p}: the key is not declared: {e}");
                    // the whole list is asked for again
                    self.rev = 0;
                    return;
                }
            }
            new += 1;
            if new.is_multiple_of(AT_ONCE) {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        }
        if new > 0 {
            debug!("{root}: {} busy points have a kept route", self.keys.len());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(rev: u64, paths: &[&str]) -> Answer {
        let v = Value::Array(paths.iter().map(|p| Value::Str((*p).to_owned())).collect());
        let (q, t) = (Quality::Good, rev);
        let sample = wyrm_core::codec::to_vec(&Sample { v, q, t }).unwrap();
        read(&sample, Some(Status::Ok.into()))
    }

    #[test]
    fn an_answer_is_read_by_its_status() {
        assert_eq!(told(7, &["f/a"]), Answer::Points(7, vec!["f/a".into()]));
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

    #[test]
    fn only_nodes_of_folders_that_are_not_too_wide_are_wanted() {
        let mut paths: Vec<String> = ["f/a", "top", "f/*", "f/~val", "", "f//b"]
            .map(String::from)
            .into();
        paths.extend((0..=wyrm_link_sdk::WIDEST).map(|i| format!("wide/p{i}")));
        let want: HashSet<String> = ["f/a", "top"].map(String::from).into();
        assert_eq!(wanted(paths), want);
    }

    /// The keys follow the list of the link, live through a pause of it and go when it stays
    /// away.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_keys_follow_what_the_link_tells() {
        let mut cfg = zenoh::Config::default();
        cfg.insert_json5("listen/endpoints", "[]").unwrap();
        cfg.insert_json5("scouting/multicast/enabled", "false")
            .unwrap();
        let session = zenoh::open(cfg).await.unwrap();
        let mut d = Declared::default();
        let held = |d: &Declared| {
            let mut k: Vec<String> = d.keys.keys().cloned().collect();
            k.sort();
            k.join(" ")
        };
        d.take(&session, "wy/s/downstream/l", told(1, &["f/a", "f/b"]))
            .await;
        assert_eq!((held(&d).as_str(), d.rev), ("f/a f/b", 1));
        d.take(&session, "wy/s/downstream/l", Answer::Same).await;
        d.take(&session, "wy/s/downstream/l", told(2, &["f/b", "f/c"]))
            .await;
        assert_eq!((held(&d).as_str(), d.rev), ("f/b f/c", 2));
        for _ in 1..SILENT {
            d.take(&session, "wy/s/downstream/l", Answer::Silent).await;
        }
        assert_eq!(held(&d), "f/b f/c");
        d.take(&session, "wy/s/downstream/l", Answer::Silent).await;
        assert_eq!((held(&d).as_str(), d.rev), ("", 0));
        d.take(&session, "wy/s/downstream/l", told(2, &["f/b"]))
            .await;
        d.take(&session, "wy/s/downstream/l", Answer::Unknown).await;
        assert_eq!(held(&d), "");
    }
}
