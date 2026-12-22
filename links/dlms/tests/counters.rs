//! The client's invocation counters: each is given once with a key, over every association
//! and a restart, whatever a meter names. One test: the counters are the process's.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failed step fails the test"
)]

use std::time::Duration;
use wyrm_link_dlms::acse::{Auth, Counter, Hls};
use wyrm_link_dlms::cipher::{Keys, Protection};
use wyrm_link_dlms::counters;
use wyrm_link_dlms::obis::{ClassId, Obis};
use wyrm_link_dlms::session::{Framing, Key, Login, Session};
use wyrm_link_dlms::sim::{self, spawn, Meter, Sim};
use wyrm_link_dlms::xdlms::AttrRef;

fn clock() -> AttrRef {
    AttrRef::new(ClassId::CLOCK, Obis::CLOCK, 2)
}
const AK: [u8; 16] = [2; 16];

async fn meter(ek: [u8; 16]) -> Sim {
    let m = Meter::standard().with_hls(ek, AK);
    spawn("127.0.0.1:0", Framing::Wrapper, m).await.unwrap()
}

async fn session(sim: &Sim) -> Session {
    let io = tokio::net::TcpStream::connect(sim.addr()).await.unwrap();
    Session::new(Box::new(io), Framing::Wrapper, Duration::from_secs(2))
}

fn login(ek: [u8; 16]) -> Login {
    Login {
        key: Key {
            client: 1,
            server: 1,
            physical: 0,
        },
        auth: Auth::HlsGmac(std::sync::Arc::new(Hls {
            keys: Keys::new(ek, AK),
            title: [0x57, 0x59, 0x52, 0x4D, 0, 0, 0, 1],
            protection: Protection::AuthenticatedEncrypted,
            counter: Counter::Read(sim::INVOCATION_COUNTER),
        })),
        max_pdu: 1024,
    }
}

/// Two meters with one key, their associations open at the same time.
async fn two_meters_get_no_counter_twice(ek: [u8; 16]) {
    let (a, b) = (meter(ek).await, meter(ek).await);
    let (mut sa, mut sb) = (session(&a).await, session(&b).await);
    let (l, at) = (login(ek), clock());
    for _ in 0..5 {
        let (ra, rb) = tokio::join!(sa.get(&l, &at, None), sb.get(&l, &at, None));
        ra.unwrap().unwrap();
        rb.unwrap().unwrap();
    }
    let mut all = a.meter().client_ics.clone();
    all.extend(&b.meter().client_ics);
    let n = all.len();
    assert!(n >= 14, "{n}");
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), n, "each counter once");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_counter_is_given_once() {
    // in memory, then with a directory
    two_meters_get_no_counter_twice([1; 16]).await;
    let dir = std::env::temp_dir().join(format!("wyrm-dlms-floor-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    counters::keep_in(&dir);
    two_meters_get_no_counter_twice([1; 16]).await;
    two_meters_get_no_counter_twice([3; 16]).await;

    // a lower counter than was used is not taken
    let ek = [4; 16];
    let sim = meter(ek).await;
    sim.meter().client_ic = 1000;
    let mut last = 1000;
    for _ in 0..2 {
        let mut s = session(&sim).await;
        s.get(&login(ek), &clock(), None).await.unwrap().unwrap();
        let now = sim.meter().client_ic;
        assert!(now > last, "{now} after {last}");
        last = now;
        sim.meter().client_ic = 5;
    }

    // one far above is refused, nothing is written, and the next read goes on
    let file = || std::fs::read_to_string(dir.join("dlms.counters")).unwrap();
    let before = file();
    sim.meter().client_ic = u32::MAX - 10;
    let mut s = session(&sim).await;
    let err = s.get(&login(ek), &clock(), None).await.unwrap_err();
    assert!(err.to_string().contains("takes at most"), "{err}");
    assert_eq!(file(), before);
    sim.meter().client_ic = last;
    s.get(&login(ek), &clock(), None).await.unwrap().unwrap();
    assert!(sim.meter().client_ic < last + 100);
    std::fs::remove_dir_all(&dir).unwrap();
}
