use super::*;
use std::path::Path;
use wyrm_admin::secret::{CertFiles, Pki};
use zenoh::internal::runtime::RuntimeBuilder;

const T: Pace = Pace {
    wait: Duration::from_secs(5),
    closes: 2,
};

#[test]
fn a_starved_link_is_closed_a_few_times_and_then_left() {
    let mut w = Watch::default();
    let t0 = Instant::now();
    let at = |s| t0 + Duration::from_secs(s);
    assert_eq!(w.starved("hub", "a", at(0), T), Verdict::Leave);
    assert_eq!(w.starved("hub", "a", at(4), T), Verdict::Leave);
    let closed = |s, n| Verdict::Close(Duration::from_secs(s), n);
    assert_eq!(w.starved("hub", "a", at(5), T), closed(5, 1));
    // the next wait begins with the new link and is twice as long
    w.down("hub");
    assert_eq!(w.starved("hub", "a", at(20), T), Verdict::Leave);
    assert_eq!(w.starved("hub", "a", at(29), T), Verdict::Leave);
    assert_eq!(w.starved("hub", "a", at(30), T), closed(10, 2));
    assert_eq!(w.starved("hub", "a", at(31), T), Verdict::Leave);
    assert_eq!(w.starved("hub", "a", at(51), T), Verdict::GiveUp);
    // a peer that never has a token: no loop
    for s in 52..10_000 {
        assert_eq!(w.starved("hub", "a", at(s), T), Verdict::Leave);
    }
    // its next router starts over
    assert_eq!(w.starved("hub", "b", at(10_000), T), Verdict::Leave);
    assert_eq!(w.starved("hub", "b", at(10_005), T), closed(5, 1));
}

#[test]
fn a_token_or_a_link_that_is_down_starts_the_wait_over() {
    let mut w = Watch::default();
    let t0 = Instant::now();
    let at = |s| t0 + Duration::from_secs(s);
    assert_eq!(w.starved("hub", "a", at(0), T), Verdict::Leave);
    w.down("hub");
    assert_eq!(w.starved("hub", "a", at(6), T), Verdict::Leave);
    w.fed("hub");
    assert_eq!(w.starved("hub", "a", at(12), T), Verdict::Leave);
    assert_eq!(w.starved("hub", "a", at(16), T), Verdict::Leave);
    // an upstream that is down is never closed
    w.down("other");
    assert!(!w.0.contains_key("other"));
}

/// A router with a QUIC link by certificate, its token `wy/<site>/sys/broker` when it has a
/// site, and its transports noted.
struct Router {
    runtime: Runtime,
    session: Session,
    noted: Option<Noted>,
    _token: Option<zenoh::liveliness::LivelinessToken>,
}

/// `listen`: a hub; else it connects to that port.
async fn router(
    ca: &Path,
    cert: &CertFiles,
    site: Option<&str>,
    port: u16,
    listen: bool,
) -> Router {
    let mut c = zenoh::Config::default();
    let mut set = |k: &str, v: String| c.insert_json5(k, &v).unwrap();
    set("mode", "\"router\"".into());
    set("scouting/multicast/enabled", "false".into());
    let ep = format!("[\"quic/127.0.0.1:{port}?multistream=0\"]");
    set(
        "listen/endpoints",
        if listen { ep.clone() } else { "[]".into() },
    );
    if !listen {
        set("connect/endpoints", ep);
    }
    let path = |p: &Path| format!("{:?}", p.display().to_string());
    let tls = "transport/link/tls";
    set(&format!("{tls}/root_ca_certificate"), path(ca));
    set(&format!("{tls}/enable_mtls"), "true".into());
    for side in ["listen", "connect"] {
        set(&format!("{tls}/{side}_certificate"), path(&cert.cert));
        set(&format!("{tls}/{side}_private_key"), path(&cert.key));
    }
    let mut runtime = RuntimeBuilder::new(c).build().await.unwrap();
    let session = zenoh::session::init(runtime.clone().into()).await.unwrap();
    let noted = Some(note(&runtime));
    let _token = match site {
        Some(s) => {
            let key = format!("wy/{s}/sys/broker");
            Some(session.liveliness().declare_token(key).await.unwrap())
        }
        None => None,
    };
    runtime.start().await.unwrap();
    Router {
        runtime,
        session,
        noted,
        _token,
    }
}

async fn fed(r: &Router, site: &str, within: Duration) -> bool {
    let end = Instant::now() + within;
    while Instant::now() < end {
        if token_here(&r.session, site).await == Some(true) {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    false
}

/// The link of `edge` to `hub` flaps while another router joins `hub`, `rounds` times.
/// Returns the rounds in which `edge` had no token of `hub` for 1.5 s, and those of them in
/// which it had none in the 10 s after that either.
async fn flaps(rounds: usize, watch: bool) -> (usize, usize) {
    let dir = std::env::temp_dir().join(format!("wyrmd-rejoin-{}-{watch}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let pki = Pki::open_or_create(&dir).unwrap();
    let names = ["127.0.0.1".to_owned()];
    let cert = |cn: &str, server| pki.issue(cn, &names, server, &dir, cn).unwrap();
    let hub_c = cert("broker:hub", true);
    let (edge_c, third_c) = (cert("broker:edge", false), cert("third", false));
    let ca = dir.join("ca.pem");
    let port = std::net::UdpSocket::bind("127.0.0.1:0")
        .and_then(|s| s.local_addr())
        .unwrap()
        .port();
    let hub = router(&ca, &hub_c, Some("hub"), port, true).await;
    let mut edge = router(&ca, &edge_c, Some("edge"), port, false).await;
    assert!(
        fed(&edge, "hub", Duration::from_secs(10)).await,
        "connected"
    );
    let noted = edge.noted.take().unwrap();
    let links = noted.0.clone();
    let hub_links = hub.noted.as_ref().unwrap().0.clone();
    let pace = Pace {
        wait: Duration::from_secs(2),
        closes: 6,
    };
    let _watch = watch.then(|| noted.watch(edge.session.clone(), || vec!["hub".into()], pace));
    let (mut starved, mut lost) = (0, 0);
    for round in 0..rounds {
        // the watch looks every second: it sees the token before the next flap
        tokio::time::sleep(EVERY + Duration::from_millis(400)).await;
        // the hub computes its trees for the third router, then waits 100 ms: the flap is
        // one step for it
        let joins = async { router(&ca, &third_c, None, port, false).await };
        let flap = async {
            let ready = Instant::now() + Duration::from_secs(5);
            while hub.session.info().routers_zid().await.count() < 2 && Instant::now() < ready {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
            // either side may close it; the edge dials again
            let of = if round % 2 == 0 { &links } else { &hub_links };
            for l in of.peers() {
                l.transport.close().await.unwrap();
            }
        };
        let (third, ()) = tokio::join!(joins, flap);
        tokio::time::sleep(Duration::from_millis(500)).await;
        if !fed(&edge, "hub", Duration::from_secs(1)).await {
            starved += 1;
            if !fed(&edge, "hub", Duration::from_secs(10)).await {
                lost += 1;
                // for the next round
                for l in links.peers() {
                    l.transport.close().await.unwrap();
                }
                assert!(fed(&edge, "hub", Duration::from_secs(10)).await);
            }
        }
        third.session.close().await.unwrap();
        third.runtime.close().await.unwrap();
    }
    for r in [edge, hub] {
        r.session.close().await.unwrap();
        r.runtime.close().await.unwrap();
    }
    let _ = std::fs::remove_dir_all(&dir);
    println!("watch {watch}: {starved} of {rounds} flaps starved, {lost} not healed in 10 s");
    (starved, lost)
}

/// Zenoh #2874 by a forced flap: without the watch a starved broker stays starved, with it
/// every one gets the declarations again. Whether a flap starves is a matter of
/// milliseconds, so only a run with `WYRM_FLAPS=<rounds>` asks for one that does. When that
/// run finds none, Zenoh has the fix and this module can go.
#[tokio::test(flavor = "multi_thread")]
async fn a_link_that_flaps_while_another_router_joins_is_reconnected() {
    let asked: Option<usize> = std::env::var("WYRM_FLAPS")
        .ok()
        .and_then(|v| v.parse().ok());
    let rounds = asked.unwrap_or(2);
    let (starved, lost) = flaps(rounds, false).await;
    assert!(asked.is_none() || starved > 0, "no flap starved the broker");
    assert_eq!(starved, lost, "healed without the watch");
    let (starved, lost) = flaps(rounds, true).await;
    assert!(asked.is_none() || starved > 0, "no flap starved the broker");
    assert_eq!(lost, 0, "not reconnected");
}
