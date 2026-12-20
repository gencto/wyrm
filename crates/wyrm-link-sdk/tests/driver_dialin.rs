//! ADR 0059 through a small test driver: devices that dial in to a
//! listening connection are added to the tree by themselves, and a device
//! action whose answer is a folder (`Driver::reads_folder`: points picked
//! from the device's register book) is imported live, polled at once.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failed step fails the test"
)]

use std::collections::{BTreeMap, HashMap};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;
use wyrm_core::meta::{ActionMeta, ParamMeta};
use wyrm_core::status::StatusCode;
use wyrm_core::{NodeMeta, Perm, Status, TypeCode, Value};
use wyrm_link_sdk::driver::branch::{Level as BLevel, Node};
use wyrm_link_sdk::driver::{
    Arrival, Driver, DriverError, FolderImport, Framework, Level, NodeState, PointId, Target, Tree,
};
use wyrm_link_sdk::{LinkError, Params, TestHarness};

/// The arrivals of each test's connection, by its `tag`.
type Door = (
    mpsc::Sender<Arrival<Dev>>,
    Option<mpsc::Receiver<Arrival<Dev>>>,
);

static DOORS: LazyLock<Mutex<HashMap<u32, Door>>> = LazyLock::new(Default::default);

fn door(tag: u32) -> mpsc::Sender<Arrival<Dev>> {
    let mut d = DOORS.lock().unwrap();
    d.entry(tag)
        .or_insert_with(|| {
            let (tx, rx) = mpsc::channel(64);
            (tx, Some(rx))
        })
        .0
        .clone()
}

#[derive(Debug, Clone, PartialEq, Params)]
struct Conn {
    #[param(default = 0)]
    tag: u32,
    #[param(default = true)]
    listen: bool,
    #[param(default = 3)]
    max: u32,
}

#[derive(Debug, Clone, PartialEq, Params)]
struct Dev {
    #[param(default = 1)]
    address: u32,
}

#[derive(Debug, Clone, PartialEq, Params)]
struct Point {
    #[param(default = 0)]
    index: u32,
    #[param(default = 0.02)]
    poll_s: f64,
}

struct Transport {
    arrivals: Option<mpsc::Receiver<Arrival<Dev>>>,
}

struct Dial;

impl Driver for Dial {
    const NAME: &'static str = "dial";
    const VERSION: &'static str = "0.1.0";
    type Conn = Conn;
    type Dev = Dev;
    type Point = Point;
    type Transport = Transport;
    type Plan = Vec<(PointId, u32)>;

    const FOLDERS: bool = true;

    async fn open(conn: &Conn) -> Result<Transport, DriverError> {
        door(conn.tag);
        let rx = DOORS
            .lock()
            .unwrap()
            .get_mut(&conn.tag)
            .and_then(|d| d.1.take());
        Ok(Transport { arrivals: rx })
    }

    async fn ping(_t: &mut Transport, _dev: &Dev) -> Result<(), DriverError> {
        Ok(())
    }

    fn plan(_dev: &Dev, points: &[(PointId, Point)]) -> Self::Plan {
        points.iter().map(|(id, p)| (id.clone(), p.index)).collect()
    }

    /// A point reads `address * 100 + index`.
    async fn poll(
        _t: &mut Transport,
        dev: &Dev,
        plan: &Self::Plan,
    ) -> Vec<(PointId, Result<Value, DriverError>)> {
        plan.iter()
            .map(|(id, i)| (id.clone(), Ok(Value::UInt((dev.address * 100 + i).into()))))
            .collect()
    }

    async fn write(
        _t: &mut Transport,
        _dev: &Dev,
        _id: &str,
        _p: &Point,
        _v: &Value,
    ) -> Result<(), DriverError> {
        Err(DriverError::Point("read only".into()))
    }

    fn point_meta(_p: &Point) -> NodeMeta {
        NodeMeta::number()
    }

    fn poll_period(p: &Point) -> Duration {
        Duration::from_secs_f64(p.poll_s)
    }

    fn ping_period(_dev: &Dev) -> Option<Duration> {
        None
    }

    fn listens(conn: &Conn) -> bool {
        conn.listen
    }

    async fn arrivals(t: &mut Transport) -> Result<Arrival<Dev>, DriverError> {
        match t.arrivals.as_mut() {
            Some(rx) => rx
                .recv()
                .await
                .ok_or_else(|| DriverError::Transport("closed".into())),
            None => std::future::pending().await,
        }
    }

    fn max_devices(conn: &Conn) -> usize {
        usize::try_from(conn.max).unwrap_or(0)
    }

    fn actions(level: Level, _kind: &str) -> Vec<(&'static str, ActionMeta)> {
        if level != Level::Device {
            return Vec::new();
        }
        vec![
            ("read_book", ActionMeta::new().level(Perm::Read)),
            (
                "create_from_book",
                ActionMeta::new()
                    .level(Perm::Config)
                    .param("count", ParamMeta::of(TypeCode::Number))
                    .param("merge", ParamMeta::of(TypeCode::Bool)),
            ),
        ]
    }

    fn reads_folder(action: &str) -> bool {
        action == "create_from_book"
    }

    async fn invoke(
        _t: &mut Transport,
        _conn: &Conn,
        target: Target<'_, Self>,
        action: &str,
        args: &Value,
    ) -> Result<Value, LinkError> {
        let Target::Device { dev, .. } = target else {
            return Err(LinkError::not_supported(action.to_owned()));
        };
        let count = match args {
            Value::Map(m) => match m.get("count") {
                Some(Value::UInt(n)) => u32::try_from(*n).unwrap_or(2),
                Some(Value::Int(n)) => u32::try_from(*n).unwrap_or(2),
                _ => 2,
            },
            _ => 2,
        };
        let rows: Vec<Value> = (0..count)
            .map(|i| Value::UInt((dev.address * 10 + i).into()))
            .collect();
        let merge = matches!(args, Value::Map(m) if m.get("merge") == Some(&Value::Bool(true)));
        Ok(Value::Map(BTreeMap::from([
            ("rows".into(), Value::Array(rows)),
            ("merge".into(), Value::Bool(merge)),
        ])))
    }

    fn convert_folder(action: &str, args: &Value) -> Result<FolderImport, LinkError> {
        if action != "create_from_book" {
            return Err(LinkError::not_supported(action.to_owned()));
        }
        let Value::Map(m) = args else {
            return Err(LinkError::invalid_parameter("rows"));
        };
        let Some(Value::Array(rows)) = m.get("rows") else {
            return Err(LinkError::invalid_parameter("rows"));
        };
        let children = rows
            .iter()
            .filter_map(|r| match r {
                Value::UInt(i) => Some(Node {
                    level: BLevel::Point,
                    name: format!("r{i}"),
                    params: BTreeMap::from([("index".into(), Value::UInt(*i))]),
                    enabled: true,
                    children: Vec::new(),
                }),
                _ => None,
            })
            .collect();
        let merge = m.get("merge") == Some(&Value::Bool(true));
        Ok(FolderImport {
            folder: Node {
                level: BLevel::Folder,
                name: "book".into(),
                params: BTreeMap::new(),
                enabled: true,
                children,
            },
            overwrite: !merge,
            merge,
            report: BTreeMap::new(),
        })
    }
}

type H = TestHarness<Framework<Dial>>;

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

fn tree(tag: u32) -> Tree {
    tree_max(tag, 3)
}

fn tree_max(tag: u32, max: u32) -> Tree {
    let c1 = map(&[
        ("tag", Value::UInt(tag.into())),
        ("max", Value::UInt(max.into())),
    ]);
    Tree(map(&[("connections", map(&[("c1", c1)]))]))
}

async fn wait(what: &str, mut f: impl AsyncFnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while !f().await {
        assert!(tokio::time::Instant::now() < deadline, "timeout: {what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

async fn exists(h: &H, path: &str) -> bool {
    h.meta(path).await.1.is_some()
}

/// The node at `path` is there with its action `action`: a node that
/// dialled in shows before its actions are declared.
async fn has_action(h: &H, path: &str, action: &str) -> bool {
    h.meta(path)
        .await
        .1
        .and_then(|m| m.actions)
        .is_some_and(|a| a.contains_key(action))
}

fn arrival(address: u32) -> Arrival<Dev> {
    Arrival {
        name: format!("dev_{address}"),
        dev: Dev { address },
        display: Some(format!("Device {address}")),
    }
}

fn status(r: &[wyrm_link_sdk::harness::Reply]) -> Option<Status> {
    match r.first()?.att.status? {
        StatusCode::Known(s) => Some(s),
        _ => None,
    }
}

/// A device that dials in appears once with its params and name, a second
/// session of it adds nothing, and the connection takes no more than
/// `max_devices`.
#[tokio::test(flavor = "multi_thread")]
async fn a_device_that_dials_in_appears() {
    let tag = 1;
    let tx = door(tag);
    let h = H::start(tree(tag)).await;
    tx.send(arrival(7)).await.unwrap();
    wait("dev_7 added", async || {
        has_action(&h, "c1/dev_7", "create_from_book").await
    })
    .await;
    tx.send(arrival(7)).await.unwrap();
    for a in [8, 9, 10] {
        tx.send(arrival(a)).await.unwrap();
    }
    wait("dev_9 added", async || exists(&h, "c1/dev_9").await).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!exists(&h, "c1/dev_10").await, "max_devices is 3");
    // An arrived device takes a point and is polled like any other.
    let r = h
        .invoke(
            "c1/dev_7",
            "create_from_book",
            map(&[("count", Value::UInt(3))]),
            Some(h.ptok(Perm::Config)),
        )
        .await;
    assert_eq!(status(&r), Some(Status::Ok), "{r:?}");
    wait("r72 polled", async || {
        h.ctx().last("c1/dev_7/book/r72").map(|s| s.v) == Some(Value::UInt(772))
    })
    .await;
}

/// `read_book` only answers; `create_from_book` imports the answer as a folder
/// and replies the framework's report.
#[tokio::test(flavor = "multi_thread")]
async fn a_book_read_becomes_a_folder() {
    let tag = 2;
    let tx = door(tag);
    let h = H::start(tree(tag)).await;
    tx.send(arrival(3)).await.unwrap();
    wait("dev_3 added", async || {
        has_action(&h, "c1/dev_3", "read_book").await
    })
    .await;
    let r = h
        .invoke("c1/dev_3", "read_book", map(&[]), Some(h.ptok(Perm::Read)))
        .await;
    assert!(!exists(&h, "c1/dev_3/book").await);
    let Some(Value::Map(book)) = r.first().and_then(|r| r.value()) else {
        panic!("{r:?}")
    };
    assert_eq!(
        book.get("rows"),
        Some(&Value::Array(vec![Value::UInt(30), Value::UInt(31)]))
    );
    let r = h
        .invoke(
            "c1/dev_3",
            "create_from_book",
            map(&[]),
            Some(h.ptok(Perm::Config)),
        )
        .await;
    let v = r.first().unwrap().value();
    let Some(Value::Map(m)) = v else {
        panic!("{v:?}")
    };
    assert_eq!(m.get("name"), Some(&Value::Str("book".into())));
    assert!(exists(&h, "c1/dev_3/book/r31").await);
    wait("r31 polled", async || {
        h.ctx().last("c1/dev_3/book/r31").map(|s| s.v) == Some(Value::UInt(331))
    })
    .await;
}

/// A merge fills the folder: the points the device has stay, the new ones
/// are added and polled, and the ids left out are replied as `skipped`.
#[tokio::test(flavor = "multi_thread")]
async fn a_merge_fills_the_folder() {
    let tag = 3;
    let tx = door(tag);
    let h = H::start(tree(tag)).await;
    tx.send(arrival(5)).await.unwrap();
    wait("dev_5 added", async || {
        has_action(&h, "c1/dev_5", "create_from_book").await
    })
    .await;
    let r = h
        .invoke(
            "c1/dev_5",
            "create_from_book",
            map(&[]),
            Some(h.ptok(Perm::Config)),
        )
        .await;
    assert_eq!(status(&r), Some(Status::Ok), "{r:?}");
    let r = h
        .invoke(
            "c1/dev_5",
            "create_from_book",
            map(&[("count", Value::UInt(4)), ("merge", Value::Bool(true))]),
            Some(h.ptok(Perm::Config)),
        )
        .await;
    let Some(Value::Map(m)) = r.first().and_then(|r| r.value()) else {
        panic!("{r:?}")
    };
    assert_eq!(
        m.get("skipped"),
        Some(&Value::Array(vec!["r50".into(), "r51".into()]))
    );
    assert_eq!(
        m.get("created"),
        Some(&Value::Array(vec![
            "c1/dev_5/book/r52".into(),
            "c1/dev_5/book/r53".into()
        ]))
    );
    wait("r53 polled", async || {
        h.ctx().last("c1/dev_5/book/r53").map(|s| s.v) == Some(Value::UInt(553))
    })
    .await;
    assert!(exists(&h, "c1/dev_5/book/r50").await);
}

/// A burst of devices that dial in at once (handled by the link task in
/// batches, re-planned once per batch) all appear, each polled, and an
/// arrival of a stopped device leaves it stopped.
#[tokio::test(flavor = "multi_thread")]
async fn a_burst_of_arrivals_all_appear() {
    let tag = 4;
    let n = 40;
    let tx = door(tag);
    let h = H::start(tree_max(tag, n)).await;
    for a in 0..n {
        tx.send(arrival(100 + a)).await.unwrap();
    }
    for a in 0..n {
        let path = format!("c1/dev_{}", 100 + a);
        wait(&path.clone(), async || exists(&h, &path).await).await;
    }
    let r = h
        .invoke(
            "c1/dev_139",
            "create_from_book",
            map(&[]),
            Some(h.ptok(Perm::Config)),
        )
        .await;
    assert_eq!(status(&r), Some(Status::Ok), "{r:?}");
    wait("r1391 polled", async || {
        h.ctx().last("c1/dev_139/book/r1391").map(|s| s.v) == Some(Value::UInt(15291))
    })
    .await;
    let r = h
        .invoke("c1/dev_100", "stop", map(&[]), Some(h.ptok(Perm::Config)))
        .await;
    assert_eq!(status(&r), Some(Status::Ok), "{r:?}");
    tx.send(arrival(100)).await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    let (_, meta) = h.meta("c1/dev_100").await;
    assert!(meta.is_some());
    assert_eq!(
        h.ctx().last("c1/dev_100/status").map(|s| s.v),
        Some(Value::UInt(NodeState::Stopped as u64))
    );
}
