//! `testdev`: a driver whose points and actions do what a test needs. One source, compiled into
//! `tests/driver.rs` and built as a component.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use wyrm_core::meta::{NodeMeta, Writable};
use wyrm_core::{ActionMeta, TypeCode, Value};
use wyrm_driver_api::{
    Arrival, Driver, DriverError, Level, LinkError, Outcome, ParamEnum, Params, PointId, Target,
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
    /// Half of the polls get no answer.
    Lossy,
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
    polls: u64,
    slow: Duration,
    ticks: Arc<AtomicU64>,
    task: Option<wyrm_link_io::JoinHandle<()>>,
    came: Option<wyrm_link_io::Instant>,
    outcomes: Vec<Outcome>,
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
            polls: 0,
            slow: Duration::from_millis(conn.slow_ms.into()),
            ticks,
            task,
            came: (conn.came_ms > 0)
                .then(|| wyrm_link_io::Instant::now() + Duration::from_millis(conn.came_ms.into())),
            outcomes: Vec::new(),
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
                    Does::Lossy if t.polls % 2 == 0 => {
                        return (id.clone(), Err(DriverError::Device("no answer".into())));
                    }
                    Does::Lossy => Value::UInt(t.polls),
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

    fn take_outcomes(t: &mut Transport) -> Vec<Outcome> {
        std::mem::take(&mut t.outcomes)
    }

    fn actions(level: Level, _kind: &str) -> Vec<(&'static str, ActionMeta)> {
        match level {
            Level::Connection => vec![
                ("sleep", ActionMeta::new().timeout_ms(60_000)),
                ("broken", ActionMeta::new()),
            ],
            Level::Device => Vec::new(),
        }
    }

    async fn invoke(
        t: &mut Transport,
        _conn: &Conn,
        _target: Target<'_, Self>,
        action: &str,
        _args: &Value,
    ) -> Result<Value, LinkError> {
        if action == "broken" {
            return Err(LinkError::invalid_parameter("broken"));
        }
        wyrm_link_io::sleep(Duration::from_secs(30)).await;
        Ok(Value::UInt(t.polls))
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
