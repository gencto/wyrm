//! Mock connector: `points` numeric points on a tree of `depth` folder levels
//! with `fanout` folders per level, each updated `rate_hz` times per second.
//!
//! Layout (`depth = 2`, `fanout = 2`): `g0/g0/p0`, `g0/g1/p1`, `g1/g0/p2`, …
//! Points go round-robin over the leaf folders. Paths are deterministic, see
//! [`point_paths`], so tests and `wyr bench` can address points directly.
//!
//! Writable points hold a written value until `reset`. Root actions:
//! `reset` (drop all written values) and `count` (stream `0..n`).

#![forbid(unsafe_code)]

pub mod df;

use std::collections::HashMap;
use std::f64::consts::TAU;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tracing::{debug, info};
use wyrm_core::meta::{ActionResult, ParamMeta, Writable};
use wyrm_core::{ActionMeta, NodeMeta, Perm, Quality, Status, TypeCode, Value};
use wyrm_link_sdk::params::narrow;
use wyrm_link_sdk::{
    now_us, Caller, Fields, FromParams, Link, LinkCtx, LinkError, PointPublisher, ReplySink, Result,
};

#[derive(Debug, Clone)]
pub struct MockConfig {
    pub points: usize,
    /// Updates per point per second; `0` publishes once and stays static.
    pub rate_hz: f64,
    pub depth: usize,
    pub fanout: usize,
    pub writable: bool,
}

impl Default for MockConfig {
    fn default() -> Self {
        Self {
            points: 10,
            rate_hz: 1.0,
            depth: 1,
            fanout: 4,
            writable: true,
        }
    }
}

impl FromParams for MockConfig {
    /// `{points, rate_hz, depth, fanout, writable}`, all optional.
    fn from_params(v: &Value) -> Result<Self> {
        let f = Fields::new(v)?;
        f.only(&["points", "rate_hz", "depth", "fanout", "writable"])?;
        let d = MockConfig::default();
        Ok(Self {
            points: narrow(f.u64_or("points", d.points as u64)?, "points")?,
            rate_hz: f.f64_or("rate_hz", d.rate_hz)?.max(0.0),
            depth: narrow(f.u64_or("depth", d.depth as u64)?, "depth")?,
            fanout: narrow(f.u64_or("fanout", d.fanout as u64)?, "fanout")?,
            writable: f.bool_or("writable", d.writable)?,
        })
    }
}

/// Folder paths, parents before children.
pub fn folder_paths(cfg: &MockConfig) -> Vec<String> {
    tree(cfg).0
}

/// Every folder path (parents before children) and the deepest level alone;
/// with `depth = 0` that level is the one empty path, the link root.
fn tree(cfg: &MockConfig) -> (Vec<String>, Vec<String>) {
    let mut out = Vec::new();
    let mut level = vec![String::new()];
    for _ in 0..cfg.depth {
        let mut next = Vec::new();
        for parent in &level {
            for i in 0..cfg.fanout.max(1) {
                let p = if parent.is_empty() {
                    format!("g{i}")
                } else {
                    format!("{parent}/g{i}")
                };
                out.push(p.clone());
                next.push(p);
            }
        }
        level = next;
    }
    (out, level)
}

/// Point paths, index = point number.
pub fn point_paths(cfg: &MockConfig) -> Vec<String> {
    let leaves = tree(cfg).1;
    (0..cfg.points)
        .map(|k| {
            let leaf = &leaves[k % leaves.len()];
            if leaf.is_empty() {
                format!("p{k}")
            } else {
                format!("{leaf}/p{k}")
            }
        })
        .collect()
}

/// Value of point `k` at time `t_us`: a slow sine around 20, phase per point.
pub fn wave(k: usize, t_us: u64) -> f64 {
    let t = t_us as f64 / 1e6;
    20.0 + 10.0 * (TAU * t / 60.0 + k as f64).sin()
}

type Held = Arc<Mutex<HashMap<String, f64>>>;

pub struct Mock {
    ctx: LinkCtx,
    held: Held,
    ticker: Option<tokio::task::JoinHandle<()>>,
}

impl Link for Mock {
    const NAME: &'static str = "mock";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    type Config = MockConfig;

    async fn start(cfg: MockConfig, ctx: LinkCtx) -> Result<Self> {
        for f in folder_paths(&cfg) {
            ctx.declare_node(&f, NodeMeta::folder()).await?;
        }
        let paths = point_paths(&cfg);
        let writable = if cfg.writable {
            Writable::Write
        } else {
            Writable::Never
        };
        for p in &paths {
            ctx.declare_node(p, NodeMeta::number().unit("°C").writable(writable))
                .await?;
        }
        ctx.declare_action("", "reset", ActionMeta::new().level(Perm::Write))
            .await?;
        ctx.declare_action(
            "",
            "count",
            ActionMeta::new()
                .param("n", ParamMeta::of(TypeCode::Number).required(true))
                .result(ActionResult::Stream)
                .stream(true)
                .level(Perm::Read),
        )
        .await?;

        let mut pubs = Vec::with_capacity(paths.len());
        for p in &paths {
            pubs.push(ctx.publisher(p).await?);
        }
        let held = Held::default();
        publish_all(&pubs, &paths, &held).await?;
        let ticker = (cfg.rate_hz > 0.0).then(|| {
            let held = held.clone();
            let period = Duration::from_secs_f64(1.0 / cfg.rate_hz);
            tokio::spawn(tick(pubs, paths, held, period))
        });
        Ok(Self { ctx, held, ticker })
    }

    async fn on_set(&mut self, path: &str, value: Value, _who: &Caller) -> Result<()> {
        // Type and range are already checked by the SDK.
        let v = value
            .as_f64()
            .ok_or_else(|| LinkError::internal("not a number"))?;
        self.held
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(path.to_owned(), v);
        self.ctx.update(path, v, Quality::Good, now_us()).await
    }

    async fn on_invoke(
        &mut self,
        _path: &str,
        action: &str,
        args: Value,
        _who: &Caller,
        out: ReplySink,
    ) -> Result<()> {
        match action {
            "reset" => {
                self.held.lock().unwrap_or_else(|p| p.into_inner()).clear();
                Ok(())
            }
            "count" => {
                let n = match &args {
                    Value::Map(m) => m.get("n").and_then(Value::as_f64).unwrap_or(0.0),
                    _ => 0.0,
                };
                let n = match wyrm_core::value::whole(n).map(u64::try_from) {
                    Ok(Ok(n)) if n <= 1_000_000 => n,
                    Ok(Ok(_) | Err(_)) | Err(_) => {
                        return Err(LinkError::new(
                            Status::OutOfRange,
                            "n must be a whole number 0..=1000000",
                        ))
                    }
                };
                tokio::spawn(async move {
                    for i in 0..n {
                        if out.reply(i).await.is_err() {
                            return;
                        }
                    }
                    if let Err(e) = out.done(None).await {
                        debug!("mock: count: the caller left before the end: {e}");
                    }
                });
                Ok(())
            }
            other => Err(LinkError::not_supported(other)),
        }
    }

    async fn stop(&mut self) {
        if let Some(t) = self.ticker.take() {
            t.abort();
        }
    }
}

/// One sample per point; `t` is taken per point (the moment it is "read").
async fn publish_all(pubs: &[PointPublisher], paths: &[String], held: &Held) -> Result<()> {
    for (k, (p, path)) in pubs.iter().zip(paths).enumerate() {
        let t = now_us();
        let v = held
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(path)
            .copied()
            .unwrap_or_else(|| wave(k, t));
        p.put(v, Quality::Good, t).await?;
    }
    Ok(())
}

/// What every mock ticker of this process did: ticks that fell due, ticks run, samples put.
/// A tick the ticker is late for is skipped (`MissedTickBehavior::Skip`), so
/// `due - made` is what the producer never made (under CPU load), apart from what a
/// subscriber lost on the way (#254).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TickCounts {
    pub due: u64,
    pub made: u64,
    pub samples: u64,
}

static TICKS_DUE: AtomicU64 = AtomicU64::new(0);
static TICKS_MADE: AtomicU64 = AtomicU64::new(0);
static SAMPLES_MADE: AtomicU64 = AtomicU64::new(0);

/// The ticker counts of every mock in this process (embedded links), since the start.
pub fn tick_counts() -> TickCounts {
    TickCounts {
        due: TICKS_DUE.load(Ordering::Relaxed),
        made: TICKS_MADE.load(Ordering::Relaxed),
        samples: SAMPLES_MADE.load(Ordering::Relaxed),
    }
}

/// How often a ticker that skipped ticks says so in the log.
const SKIP_REPORT: Duration = Duration::from_secs(10);

async fn tick(pubs: Vec<PointPublisher>, paths: Vec<String>, held: Held, period: Duration) {
    let mut iv = tokio::time::interval(period);
    iv.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let start = iv.tick().await;
    // ticks due so far (the first one, at `start`, is the publish of `start` itself)
    let mut due_seen = 0u64;
    let (mut made_rep, mut due_rep, mut rep_at) = (0u64, 0u64, Instant::now());
    loop {
        let at = iv.tick().await;
        let due = u64::try_from(at.duration_since(start).as_nanos() / period.as_nanos().max(1))
            .unwrap_or(u64::MAX);
        TICKS_DUE.fetch_add(due.saturating_sub(due_seen), Ordering::Relaxed);
        due_rep += due.saturating_sub(due_seen);
        due_seen = due_seen.max(due);
        if let Err(e) = publish_all(&pubs, &paths, &held).await {
            debug!("mock ticker stops: {e}");
            return;
        }
        TICKS_MADE.fetch_add(1, Ordering::Relaxed);
        SAMPLES_MADE.fetch_add(pubs.len() as u64, Ordering::Relaxed);
        made_rep += 1;
        if rep_at.elapsed() >= SKIP_REPORT {
            if due_rep > made_rep {
                info!(
                    "mock ticker skipped {} of {} ticks in {:.0} s ({} points each): it was late for them",
                    due_rep - made_rep,
                    due_rep,
                    rep_at.elapsed().as_secs_f64(),
                    pubs.len()
                );
            }
            (made_rep, due_rep, rep_at) = (0, 0, Instant::now());
        }
    }
}
