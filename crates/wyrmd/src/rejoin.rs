//! A peer broker that is connected but starved of its neighbour's declarations
//! (docs/backlog.md §6, ADR 0007).
//!
//! A Zenoh 1.10.2 router sends what its routers declared to the routers that are *new* in
//! its routing trees, told by their place in its graph, and a free place goes to the next
//! router that joins (eclipse-zenoh/zenoh#2874). A broker that joins in the same tree
//! computation another one left in is not new there: it gets none of the neighbour's
//! queryables, subscribers and liveliness tokens, for as long as it stays connected. The
//! pause of a rebuild keeps one broker clear of itself, not of two brokers that rebuild at
//! once, nor of a link that flaps.
//!
//! The starved side can tell: the link to the peer is up and the peer's presence token
//! `wy/<peer>/sys/broker` is not here. Either side may be the starved one, so each broker
//! looks at every peer, above and below. The cure is that one link: closed, it is dialled
//! again at once, and the neighbour takes the broker for a new one.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use zenoh::internal::runtime::{DynamicRuntime, Runtime};
use zenoh::Session;
use zenoh_transport::multicast::TransportMulticast;
use zenoh_transport::unicast::TransportUnicast;
use zenoh_transport::{
    TransportEventHandler, TransportMulticastEventHandler, TransportPeer, TransportPeerEventHandler,
};

/// How often the peers are looked at.
const EVERY: Duration = Duration::from_secs(1);

/// How long one look, and one close, may take.
const LIMIT: Duration = Duration::from_secs(5);

/// When a starved link is closed, and how often.
#[derive(Debug, Clone, Copy)]
pub struct Pace {
    /// How long a link is up without the peer's token before it is closed; doubled by
    /// every close that did not help. A healthy peer's token comes within one tree
    /// computation (100 ms).
    pub wait: Duration,
    /// Closes in a row against one router of a peer. Then the token is missing for
    /// another reason: the peer keeps it from us (we are in its quarantine), or it is of
    /// a version without one.
    pub closes: u32,
}

/// 5 s, 10 s … 160 s: a peer that never shows a token is left alone after 5 min.
pub const PACE: Pace = Pace {
    wait: Duration::from_secs(5),
    closes: 6,
};

/// The unicast transports of one router, as they open. Registered before its listeners do.
#[derive(Default)]
struct Transports(Mutex<Vec<TransportUnicast>>);

impl TransportEventHandler for Transports {
    fn new_unicast(
        &self,
        _peer: TransportPeer,
        transport: TransportUnicast,
    ) -> zenoh::Result<Arc<dyn TransportPeerEventHandler>> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        // the entries are weak: a closed transport has no zid
        all.retain(|t| t.get_zid().is_ok());
        all.push(transport);
        // no handler of its messages is wanted; Zenoh leaves out one that is an error
        Err("only the transport is noted".into())
    }

    fn new_multicast(
        &self,
        _transport: TransportMulticast,
    ) -> zenoh::Result<Arc<dyn TransportMulticastEventHandler>> {
        Err("no multicast".into())
    }
}

/// The link to one peer broker.
struct PeerLink {
    site: String,
    /// The peer's router; another one after each of its rebuilds.
    router: String,
    transport: TransportUnicast,
}

impl Transports {
    /// The open links whose certificate is a peer broker's (`broker:<site>`).
    fn peers(&self) -> Vec<PeerLink> {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.iter()
            .filter_map(|t| {
                let peer = t.get_peer().ok()?;
                let site = peer.links.iter().find_map(|l| {
                    let cn = l.auth_identifier.get_cert_common_name()?;
                    wyrm_admin::registry::broker_site(cn)
                })?;
                Some(PeerLink {
                    site: site.to_owned(),
                    router: peer.zid.to_string(),
                    transport: t.clone(),
                })
            })
            .collect()
    }
}

/// What a look at one peer calls for.
#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    /// Nothing.
    Leave,
    /// Close the link: the peer's token is missing for this long, closed this many times now.
    Close(Duration, u32),
    /// The closes did not help: said once, then left.
    GiveUp,
}

/// One peer without its token.
struct Starved {
    router: String,
    /// The link is up since then; `None` while it is down.
    since: Option<Instant>,
    closes: u32,
    given_up: bool,
}

/// The peers without their token, by site.
#[derive(Default)]
struct Watch(HashMap<String, Starved>);

impl Watch {
    /// The peer's token is here.
    fn fed(&mut self, site: &str) {
        self.0.remove(site);
    }

    /// No link to the peer: it is down, or being dialled. Its closes stay counted.
    fn down(&mut self, site: &str) {
        if let Some(s) = self.0.get_mut(site) {
            s.since = None;
        }
    }

    /// The link to the peer's router `router` is up at `now` and its token is not here.
    fn starved(&mut self, site: &str, router: &str, now: Instant, pace: Pace) -> Verdict {
        let s = self.0.entry(site.to_owned()).or_insert_with(|| Starved {
            router: router.to_owned(),
            since: None,
            closes: 0,
            given_up: false,
        });
        if s.router != router {
            // the peer was rebuilt: what kept its token away may be over
            *s = Starved {
                router: router.to_owned(),
                since: None,
                closes: 0,
                given_up: false,
            };
        }
        let up = now.duration_since(*s.since.get_or_insert(now));
        if s.given_up || up < pace.wait * 2u32.saturating_pow(s.closes) {
            return Verdict::Leave;
        }
        if s.closes >= pace.closes {
            s.given_up = true;
            return Verdict::GiveUp;
        }
        s.closes += 1;
        s.since = None;
        Verdict::Close(up, s.closes)
    }
}

/// `true` when the token of peer `site` is in the router's tables; `None` when they gave
/// no answer in time.
async fn token_here(session: &Session, site: &str) -> Option<bool> {
    let ask = async {
        let replies = session
            .liveliness()
            .get(format!("wy/{site}/sys/broker"))
            .timeout(LIMIT)
            .await
            .ok()?;
        Some(replies.recv_async().await.is_ok_and(|r| r.result().is_ok()))
    };
    tokio::time::timeout(LIMIT, ask).await.ok().flatten()
}

/// The watch of one router. Ends when dropped, before that router stops.
#[must_use = "the watch ends when this is dropped"]
pub struct Rejoin(tokio::task::JoinHandle<()>);

impl Drop for Rejoin {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// The transports of `runtime` from now on: made before its listeners open.
pub struct Noted(Arc<Transports>);

pub fn note(runtime: &Runtime) -> Noted {
    let all = Arc::new(Transports::default());
    DynamicRuntime::from(runtime.clone()).new_handler(all.clone());
    Noted(all)
}

impl Noted {
    /// Watch the peers `sites` names, on the router `session` is in.
    pub fn watch(
        self,
        session: Session,
        sites: impl Fn() -> Vec<String> + Send + 'static,
        pace: Pace,
    ) -> Rejoin {
        Rejoin(tokio::spawn(async move {
            let mut watch = Watch::default();
            loop {
                tokio::time::sleep(EVERY.min(pace.wait)).await;
                look(&self.0, &session, &sites(), &mut watch, pace).await;
            }
        }))
    }
}

async fn look(all: &Transports, session: &Session, sites: &[String], w: &mut Watch, pace: Pace) {
    let links = all.peers();
    for site in sites {
        // the newest: one just closed may still be in the list
        let Some(link) = links.iter().rev().find(|l| &l.site == site) else {
            w.down(site);
            continue;
        };
        match token_here(session, site).await {
            Some(true) => w.fed(site),
            None => {}
            Some(false) => match w.starved(site, &link.router, Instant::now(), pace) {
                Verdict::Leave => {}
                Verdict::Close(up, closes) => {
                    tracing::info!(
                        peer = %site,
                        up_s = up.as_secs(),
                        closes,
                        "connected to the peer broker, but nothing it declares arrives: \
                         reconnecting the link (eclipse-zenoh/zenoh#2874)"
                    );
                    if tokio::time::timeout(LIMIT, link.transport.close())
                        .await
                        .is_err()
                    {
                        tracing::warn!(peer = %site, "the link to the peer broker did not close in time");
                    }
                }
                Verdict::GiveUp => tracing::warn!(
                    peer = %site,
                    closes = pace.closes,
                    "connected to the peer broker, but nothing it declares arrives and \
                     reconnecting did not help: is this broker authorized there?"
                ),
            },
        }
    }
}

#[cfg(test)]
mod tests;
