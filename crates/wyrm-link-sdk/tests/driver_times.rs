//! The times of a driver's samples as a subscriber (`WyrmClient`) sees them:
//! readings with the device's own times reach it in order, whatever the
//! device's clock says, and so does every change of quality.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failed step fails the test"
)]

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::Duration;
use wyrm_client::{ValEvent, WyrmClient};
use wyrm_core::clock::now_us;
use wyrm_core::meta::Writable;
use wyrm_core::{NodeMeta, Quality, Sample, Value};
use wyrm_link_sdk::driver::{Driver, DriverError, Framework, PointId, Reading, Tree};
use wyrm_link_sdk::{Params, TestHarness};

/// One poll's answer: value and device time of each reading, or no answer.
type Answer = Option<Vec<(f64, Option<u64>)>>;

/// The answers of the next polls, by device; an empty queue repeats the
/// device's last answer.
#[derive(Default)]
struct Script {
    next: VecDeque<Answer>,
    last: Answer,
}

#[derive(Debug, Clone, PartialEq, Params)]
struct Conn {}

#[derive(Debug, Clone, PartialEq, Params)]
struct Dev {
    /// The script it polls.
    #[param(default = 0)]
    script: u32,
}

#[derive(Debug, Clone, PartialEq, Params)]
struct Point {}

static SCRIPTS: [Mutex<Script>; 3] = [const {
    Mutex::new(Script {
        next: VecDeque::new(),
        last: None,
    })
}; 3];

fn script(n: u32) -> std::sync::MutexGuard<'static, Script> {
    SCRIPTS[usize::try_from(n).unwrap()].lock().unwrap()
}

struct Timed;

impl Driver for Timed {
    const NAME: &'static str = "timed";
    const VERSION: &'static str = "0.1.0";
    type Conn = Conn;
    type Dev = Dev;
    type Point = Point;
    type Transport = ();
    type Plan = Vec<PointId>;

    async fn open(_conn: &Conn) -> Result<(), DriverError> {
        Ok(())
    }

    async fn ping(_t: &mut (), _dev: &Dev) -> Result<(), DriverError> {
        Ok(())
    }

    fn plan(_dev: &Dev, points: &[(PointId, Point)]) -> Self::Plan {
        points.iter().map(|(id, _)| id.clone()).collect()
    }

    async fn poll(
        _t: &mut (),
        _dev: &Dev,
        _plan: &Self::Plan,
    ) -> Vec<(PointId, Result<Value, DriverError>)> {
        Vec::new()
    }

    async fn poll_readings(_t: &mut (), dev: &Dev, plan: &Self::Plan) -> Vec<Reading> {
        let mut s = script(dev.script);
        if let Some(a) = s.next.pop_front() {
            s.last = a;
        }
        let Some(id) = plan.first() else {
            return Vec::new();
        };
        match &s.last {
            None => vec![Reading::untimed(
                id.clone(),
                Err(DriverError::Device("no answer".into())),
            )],
            Some(values) => values
                .iter()
                .map(|(v, at_us)| Reading {
                    point: id.clone(),
                    value: Ok(Value::Float(*v)),
                    at_us: *at_us,
                })
                .collect(),
        }
    }

    async fn write(
        _t: &mut (),
        _dev: &Dev,
        _id: &str,
        _p: &Point,
        _v: &Value,
    ) -> Result<(), DriverError> {
        Err(DriverError::Point("read only".into()))
    }

    fn point_meta(_p: &Point) -> NodeMeta {
        NodeMeta::number().writable(Writable::Never)
    }

    fn poll_period(_p: &Point) -> Duration {
        Duration::from_millis(50)
    }

    fn io_timeout(_conn: &Conn) -> Duration {
        Duration::from_millis(500)
    }
}

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

/// A subscriber of the one point of a device that polls script `n`, after
/// it took the first value (0, read without a device time).
struct Seen {
    h: TestHarness<Framework<Timed>>,
    events: wyrm_client::EventStream<ValEvent>,
    n: u32,
    first: Sample,
}

impl Seen {
    async fn start(n: u32) -> Seen {
        let points = map(&[("p", map(&[]))]);
        let dev = map(&[("script", Value::UInt(n.into())), ("points", points)]);
        let conn = map(&[("devices", map(&[("d", dev)]))]);
        let h = TestHarness::<Framework<Timed>>::start(Tree(map(&[(
            "connections",
            map(&[("c", conn)]),
        )])))
        .await;
        let client = WyrmClient::new(h.session().clone());
        let events = client.subscribe(&h.key("c/d/p", "")).await.unwrap();
        let first = Sample {
            v: Value::Null,
            q: Quality::Good,
            t: 0,
        };
        let mut s = Seen {
            h,
            events,
            n,
            first,
        };
        s.answer(Some(vec![(0.0, None)]));
        // the misses before the first answer are no samples
        s.first = s.take(1).await.remove(0);
        assert_eq!(s.first.v, Value::Float(0.0));
        s
    }

    fn answer(&self, a: Answer) {
        script(self.n).next.push_back(a);
    }

    /// The next `n` samples the subscriber takes.
    async fn take(&mut self, n: usize) -> Vec<Sample> {
        let mut out: Vec<Sample> = Vec::new();
        while out.len() < n {
            let ev = tokio::time::timeout(Duration::from_secs(5), self.events.next())
                .await
                .unwrap_or_else(|_| panic!("only {out:?} of {n} samples"))
                .expect("the stream goes on");
            if let ValEvent::Sample { sample, .. } = ev {
                out.push(sample);
            }
        }
        out
    }
}

fn values(s: &[Sample]) -> Vec<Value> {
    s.iter().map(|s| s.v.clone()).collect()
}

/// Events keep their device times; those of one millisecond follow each
/// other, in order.
#[tokio::test(flavor = "multi_thread")]
async fn events_keep_their_device_times_in_order() {
    let mut s = Seen::start(0).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    let at = now_us() - 20_000;
    assert!(at > s.first.t);
    s.answer(Some(vec![
        (1.0, Some(at)),
        (2.0, Some(at)),
        (3.0, Some(at)),
        (4.0, Some(at + 5_000)),
    ]));
    let got = s.take(4).await;
    assert_eq!(values(&got), [1.0, 2.0, 3.0, 4.0].map(Value::Float));
    assert_eq!(
        got.iter().map(|s| s.t).collect::<Vec<_>>(),
        [at, at + 1, at + 2, at + 5_000]
    );
    s.h.stop().await;
}

/// A device clock an hour behind or ahead hides no value.
#[tokio::test(flavor = "multi_thread")]
async fn values_of_a_wrong_device_clock_arrive_in_order() {
    const HOUR: u64 = 3_600_000_000;
    let mut s = Seen::start(1).await;
    let before = now_us();
    let (behind, ahead) = (before - HOUR, before + HOUR);
    s.answer(Some(vec![
        (1.0, Some(behind)),
        (2.0, Some(behind + 1_000_000)),
        (3.0, Some(ahead)),
    ]));
    // the device answers no more: the quality is news after a time ahead
    s.answer(None);
    let got = s.take(4).await;
    assert_eq!(values(&got), [1.0, 2.0, 3.0, 3.0].map(Value::Float));
    assert_eq!(got[2].q, Quality::Good);
    assert_eq!(got[3].q, Quality::Uncertain);
    let now = now_us();
    assert!(got.iter().all(|s| (before..=now).contains(&s.t)), "{got:?}");
    assert!(got.is_sorted_by(|a, b| a.t < b.t), "{got:?}");
    s.h.stop().await;
}

/// A device that answers again after a miss, with the event it had sent
/// before it: the point is good again for the subscriber.
#[tokio::test(flavor = "multi_thread")]
async fn a_point_is_good_again_after_a_miss() {
    let mut s = Seen::start(2).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    let at = now_us() - 20_000;
    let event = Some(vec![(1.0, Some(at))]);
    s.answer(event.clone());
    s.answer(None);
    s.answer(event);
    let got = s.take(3).await;
    assert_eq!(values(&got), [1.0, 1.0, 1.0].map(Value::Float));
    assert_eq!(
        got.iter().map(|s| s.q).collect::<Vec<_>>(),
        [Quality::Good, Quality::Uncertain, Quality::Good]
    );
    assert_eq!(got[0].t, at);
    assert!(got[2].t > got[1].t);
    s.h.stop().await;
}
