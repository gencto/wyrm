//! `testdev`: a driver whose points and actions do what a test needs. One source, compiled into
//! `tests/driver.rs` and built as a component.

#![allow(
    unexpected_cfgs,
    reason = "the features are those of the component; natively it is a module of a test"
)]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use wyrm_core::meta::{NodeMeta, ParamMeta, Writable};
use wyrm_core::{ActionMeta, TypeCode, Value};
use wyrm_driver_api::branch::Node;
use wyrm_driver_api::{
    branch, Arrival, Converted, Driver, DriverError, Level, LinkError, Outcome, Outcomes,
    ParamEnum, Params, PointId, Target,
};

#[derive(Debug, Clone, PartialEq, Params)]
pub struct Conn {
    /// Each poll takes so long.
    #[param(default = 0, max = 60000)]
    pub slow_ms: u32,
    /// The bound of a poll.
    #[param(default = 60000, min = 10, max = 60000)]
    pub poll_ms: u32,
    /// A task of the driver counts every 20 ms.
    #[param(default = false)]
    pub task: bool,
    /// A device `came` arrives after so long; 0: the connection does not listen.
    #[param(default = 0, max = 60000)]
    pub came_ms: u32,
    #[param(default = "", secret)]
    pub token: String,
    /// An address; only the action `say` sends, to where its caller wants.
    #[param(default = "", reach = "udp", default_port = 161)]
    pub host: String,
    /// Another one, with a default that a later version changes.
    #[cfg_attr(
        not(feature = "moved"),
        param(default = "192.0.2.7", reach = "udp", default_port = 9)
    )]
    #[cfg_attr(
        feature = "moved",
        param(default = "192.0.2.8", reach = "udp", default_port = 9)
    )]
    pub spare: String,
    /// An address only in the later version.
    #[cfg_attr(not(feature = "later"), param(default = "192.0.2.17"))]
    #[cfg_attr(
        feature = "later",
        param(default = "192.0.2.18", reach = "udp", default_port = 9)
    )]
    pub third: String,
    /// A choice whose names are the driver's, and a text in the later version.
    #[cfg(not(feature = "later"))]
    #[param(default = "192.0.2.27", enum)]
    pub mode: Mode,
    #[cfg(feature = "later")]
    #[param(default = "192.0.2.28", reach = "udp", default_port = 9)]
    pub mode: String,
    /// The serial port; the action `exchange` opens what its caller names.
    #[cfg(feature = "serial")]
    #[cfg_attr(
        not(feature = "serial_later"),
        param(default = "/dev/ttyS7", reach = "serial")
    )]
    #[cfg_attr(
        feature = "serial_later",
        param(default = "/dev/ttyS8", reach = "serial")
    )]
    pub port: String,
    #[cfg(feature = "kind")]
    #[param(default = "")]
    pub kind: String,
    /// An address to connect to; the action `dial` connects where its caller wants.
    #[cfg(feature = "tcp")]
    #[param(default = "192.0.2.37", reach = "tcp", port = "plc_port")]
    pub plc: String,
    #[cfg(feature = "tcp")]
    #[param(default = 102, min = 1, max = 65535)]
    pub plc_port: u16,
    /// What `open` does with a connection to `plc` that it never closes, or what the end of the
    /// transport does with one.
    #[cfg(feature = "tcp")]
    #[param(default = "")]
    pub leak: String,
}

/// Never closed by the driver: the host has to.
#[cfg(feature = "tcp")]
async fn leak(conn: &Conn) -> Result<Option<Bye>, DriverError> {
    if conn.leak.is_empty() {
        return Ok(None);
    }
    let told = |e: std::io::Error| DriverError::Transport(e.to_string());
    let at = format!("{}:{}", conn.plc, conn.plc_port);
    let s = wyrm_link_io::TcpStream::connect(&at).await.map_err(told)?;
    let does = conn.leak.as_str();
    if matches!(does, "bye" | "spin" | "calls" | "again" | "flood") {
        return Ok(Some(Bye(s, does.to_owned(), at)));
    }
    std::mem::forget(s);
    match does {
        "fail" => Err(DriverError::Transport("as it was told".into())),
        "panic" => panic!("as it was told"),
        _ => Ok(None),
    }
}

/// A connection, and what is done when the transport ends.
#[cfg(feature = "tcp")]
pub struct Bye(wyrm_link_io::TcpStream, String, String);

#[cfg(feature = "tcp")]
impl Drop for Bye {
    fn drop(&mut self) {
        use std::task::{Context, Waker};
        use tokio::io::AsyncWrite;
        let mut cx = Context::from_waker(Waker::noop());
        // one poll: nothing runs a future any more
        let mut send = |b: &[u8]| {
            let sent = std::pin::Pin::new(&mut self.0).poll_write(&mut cx, b);
            matches!(sent, std::task::Poll::Ready(Ok(_)))
        };
        if self.1 == "flood" {
            let much = vec![0; 1 << 16];
            while send(&much) {}
            return;
        }
        // `spin` calls the host not once
        if self.1 != "spin" {
            std::hint::black_box(send(b"bye"));
        }
        match self.1.as_str() {
            "again" => {
                let mut more = std::pin::pin!(wyrm_link_io::TcpStream::connect(&self.2));
                for _ in 0..8 {
                    let r = std::future::Future::poll(more.as_mut(), &mut cx);
                    if r.is_ready() {
                        break;
                    }
                }
            }
            // long work for little fuel, so that only the time ends it
            "spin" => {
                let mut x = self.1.len() as f64;
                while x > 0.0 {
                    // each root waits for the one before
                    x = (((x + 1.0).sqrt() + 1.0).sqrt() + 1.0).sqrt();
                }
                std::hint::black_box(x);
            }
            "calls" => loop {
                std::hint::black_box(wyrm_link_io::Instant::now());
            },
            _ => {}
        }
    }
}

#[cfg(not(feature = "later"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum Mode {
    #[param(name = "192.0.2.27")]
    One,
    Other,
}

#[derive(Debug, Clone, PartialEq, Params)]
pub struct Dev {
    #[param(default = 0, max = 100)]
    pub unit: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum Does {
    /// The number of polls since the connection opened.
    Count,
    /// As `Count`; the third poll panics.
    Panic,
    /// The poll never returns and never calls the host.
    Spin,
    /// The poll takes memory until there is none.
    Eat,
    /// A text of 8 MiB.
    Huge,
    /// What the task of the driver has counted.
    Task,
}

#[derive(Debug, Clone, PartialEq, Params)]
pub struct Point {
    #[param(enum, default = "count")]
    pub does: Does,
    #[param(default = 0.05, min = 0.01, max = 3600.0)]
    pub poll_s: f64,
    #[param(default = 0.0)]
    pub scale: f64,
}

pub struct Transport {
    #[cfg(feature = "tcp")]
    _bye: Option<Bye>,
    polls: u64,
    slow: Duration,
    ticks: Arc<AtomicU64>,
    task: Option<wyrm_link_io::JoinHandle<()>>,
    came: Option<wyrm_link_io::Instant>,
    outcomes: Outcomes,
    held: f64,
}

impl Drop for Transport {
    fn drop(&mut self) {
        if let Some(t) = &self.task {
            t.abort();
        }
    }
}

pub struct TestDev;

impl Driver for TestDev {
    const NAME: &'static str = "testdev";
    const VERSION: &'static str = "0.1.0";
    const DIAGNOSTICS: bool = true;
    type Conn = Conn;
    type Dev = Dev;
    type Point = Point;
    type Transport = Transport;
    type Plan = Vec<(PointId, Point)>;

    async fn open(conn: &Conn) -> Result<Transport, DriverError> {
        #[cfg(feature = "tcp")]
        let bye = leak(conn).await?;
        let ticks = Arc::new(AtomicU64::new(0));
        let task = conn.task.then(|| {
            let ticks = ticks.clone();
            wyrm_link_io::spawn(async move {
                loop {
                    wyrm_link_io::sleep(Duration::from_millis(20)).await;
                    ticks.fetch_add(1, Ordering::Relaxed);
                }
            })
        });
        Ok(Transport {
            #[cfg(feature = "tcp")]
            _bye: bye,
            polls: 0,
            slow: Duration::from_millis(conn.slow_ms.into()),
            ticks,
            task,
            came: (conn.came_ms > 0)
                .then(|| wyrm_link_io::Instant::now() + Duration::from_millis(conn.came_ms.into())),
            outcomes: Outcomes::default(),
            held: 0.0,
        })
    }

    async fn ping(_t: &mut Transport, _dev: &Dev) -> Result<(), DriverError> {
        Ok(())
    }

    fn plan(_dev: &Dev, points: &[(PointId, Point)]) -> Self::Plan {
        points.to_vec()
    }

    async fn poll(
        t: &mut Transport,
        _dev: &Dev,
        plan: &Self::Plan,
    ) -> Vec<(PointId, Result<Value, DriverError>)> {
        t.polls += 1;
        let begun = wyrm_link_io::Instant::now();
        if !t.slow.is_zero() {
            wyrm_link_io::sleep(t.slow).await;
        }
        t.outcomes.push(Outcome::Reply(begun.elapsed()));
        plan.iter()
            .map(|(id, p)| {
                let v = match p.does {
                    Does::Count => Value::Float(t.polls as f64 + t.held),
                    Does::Panic if t.polls >= 3 => panic!("the third poll"),
                    Does::Panic => Value::UInt(t.polls),
                    Does::Spin => loop {
                        std::hint::black_box(t.polls);
                    },
                    Does::Eat => {
                        let mut all: Vec<Vec<u8>> = Vec::new();
                        loop {
                            all.push(std::hint::black_box(vec![1; 1 << 20]));
                        }
                    }
                    Does::Huge => Value::Str("x".repeat(8 << 20)),
                    Does::Task => Value::UInt(t.ticks.load(Ordering::Relaxed)),
                };
                (id.clone(), Ok(v))
            })
            .collect()
    }

    async fn write(
        t: &mut Transport,
        _dev: &Dev,
        _id: &str,
        _point: &Point,
        v: &Value,
    ) -> Result<(), DriverError> {
        t.held = v
            .as_f64()
            .ok_or_else(|| DriverError::Point("a number".into()))?;
        Ok(())
    }

    fn point_meta(p: &Point) -> NodeMeta {
        NodeMeta::leaf(match p.does {
            Does::Huge => TypeCode::String,
            _ => TypeCode::Number,
        })
        .writable(match p.does {
            Does::Count => Writable::Write,
            _ => Writable::Never,
        })
    }

    fn poll_period(p: &Point) -> Duration {
        Duration::from_secs_f64(p.poll_s)
    }

    fn poll_timeout(conn: &Conn, _plan: &Self::Plan) -> Duration {
        Duration::from_millis(conn.poll_ms.into())
    }

    fn take_outcomes(t: &mut Transport) -> Outcomes {
        std::mem::take(&mut t.outcomes)
    }

    fn actions(level: Level, _kind: &str) -> Vec<(&'static str, ActionMeta)> {
        match level {
            Level::Connection => vec![
                ("sleep", ActionMeta::new().timeout_ms(60_000)),
                ("broken", ActionMeta::new()),
                (
                    "say",
                    ActionMeta::new().param("to", ParamMeta::of(TypeCode::String).required(true)),
                ),
                #[cfg(feature = "tcp")]
                (
                    "dial",
                    ActionMeta::new()
                        .param("to", ParamMeta::of(TypeCode::String).required(true))
                        .param("send", ParamMeta::of(TypeCode::Number))
                        .timeout_ms(60_000),
                ),
                #[cfg(feature = "serial")]
                (
                    "exchange",
                    ActionMeta::new()
                        .param("port", ParamMeta::of(TypeCode::String).required(true))
                        .timeout_ms(60_000),
                ),
            ],
            Level::Device => Vec::new(),
        }
    }

    async fn invoke(
        t: &mut Transport,
        _conn: &Conn,
        _target: Target<'_, Self>,
        action: &str,
        args: &Value,
    ) -> Result<Value, LinkError> {
        if action == "say" {
            let Value::Map(m) = args else {
                return Err(LinkError::invalid_parameter("a map"));
            };
            let Some(Value::Str(to)) = m.get("to") else {
                return Err(LinkError::invalid_parameter("to"));
            };
            let told = |e: std::io::Error| LinkError::internal(e.to_string());
            let any = std::net::SocketAddr::from(([0, 0, 0, 0], 0));
            let s = wyrm_link_io::UdpSocket::bind(any).await.map_err(told)?;
            let to: std::net::SocketAddr =
                to.parse().map_err(|_| LinkError::invalid_parameter("to"))?;
            s.send_to(b"hello", to).await.map_err(told)?;
            // an answer, from whoever it comes, within a moment
            let mut buf = [0; 64];
            let got = wyrm_link_io::timeout(Duration::from_millis(300), s.recv_from(&mut buf));
            return Ok(match got.await {
                Ok(Ok((n, _))) => Value::Bytes(buf[..n].to_vec()),
                Ok(Err(e)) => return Err(told(e)),
                Err(_) => Value::Null,
            });
        }
        // `send` bytes, and what comes back
        #[cfg(feature = "tcp")]
        if action == "dial" {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let Value::Map(m) = args else {
                return Err(LinkError::invalid_parameter("a map"));
            };
            let Some(Value::Str(to)) = m.get("to") else {
                return Err(LinkError::invalid_parameter("to"));
            };
            let n = m.get("send").and_then(Value::as_f64).unwrap_or(5.0);
            let told = |e: std::io::Error| LinkError::internal(e.to_string());
            let mut s = wyrm_link_io::TcpStream::connect(to).await.map_err(told)?;
            s.write_all(&vec![7; n as usize]).await.map_err(told)?;
            let mut buf = [0; 64];
            let n = s.read(&mut buf).await.map_err(told)?;
            return Ok(Value::Bytes(buf[..n].to_vec()));
        }
        #[cfg(feature = "serial")]
        if action == "exchange" {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let Value::Map(m) = args else {
                return Err(LinkError::invalid_parameter("a map"));
            };
            let Some(Value::Str(path)) = m.get("port") else {
                return Err(LinkError::invalid_parameter("port"));
            };
            let told = |e: std::io::Error| LinkError::internal(e.to_string());
            let mut p = wyrm_link_io::SerialPort::open(path, &Default::default()).map_err(told)?;
            p.write_all(b"hello").await.map_err(told)?;
            // whoever answers, or nobody until the call is cut
            let mut buf = [0; 64];
            let n = p.read(&mut buf).await.map_err(told)?;
            return Ok(Value::Bytes(buf[..n].to_vec()));
        }
        if action == "broken" {
            return Err(LinkError::invalid_parameter("broken"));
        }
        wyrm_link_io::sleep(Duration::from_secs(30)).await;
        Ok(Value::UInt(t.polls))
    }

    /// `bring {host}`: a connection `brought` with that address (or `port`), which the driver made up.
    fn root_imports() -> Vec<(&'static str, ActionMeta)> {
        let host = wyrm_core::meta::ParamMeta::of(TypeCode::String);
        let bring = ActionMeta::new().param("host", host);
        #[cfg(feature = "tcp")]
        let bring = bring.param("plc", ParamMeta::of(TypeCode::String));
        #[cfg(feature = "serial")]
        let bring = bring.param("port", ParamMeta::of(TypeCode::String));
        vec![("bring", bring)]
    }

    fn convert(_action: &str, args: &Value) -> Result<Converted, LinkError> {
        let Value::Map(params) = args.clone() else {
            return Err(LinkError::invalid_parameter("a map"));
        };
        Ok(Converted {
            connections: vec![Node {
                level: branch::Level::Connection,
                name: "brought".into(),
                params,
                enabled: true,
                children: Vec::new(),
            }],
            report: Default::default(),
        })
    }

    fn listens(conn: &Conn) -> bool {
        conn.came_ms > 0
    }

    async fn arrivals(t: &mut Transport) -> Result<Arrival<Dev>, DriverError> {
        match t.came {
            Some(at) => wyrm_link_io::sleep_until(at).await,
            None => std::future::pending().await,
        }
        t.came = None;
        Ok(Arrival {
            name: "came".into(),
            dev: Dev { unit: 7 },
            display: Some("It came".into()),
        })
    }
}
