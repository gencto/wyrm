//! History sync (ADR 0026): what every target shares. A target (InfluxDB,
//! PostgreSQL, …) implements [`Target`]: connect, write a batch, ping.
//! [`SyncApp`] runs it as a portable App (ADR 0023), the same code as a
//! WASM component or a process: it asks the history sink named in its
//! params for a batch (`next`), writes it with the target, and asks for the
//! next one with `after` = the batch's cursor, which confirms it (at least
//! once: the target replaces on `(key, t)`). It waits while there is
//! nothing new and backs off while the target is down.
//!
//! The link's params: `sink` (the sink's key, `wy/<site>/sys/history/sinks/<name>`, or a
//! link's own sink with the same feed, `wy/<site>/downstream/<link>/sinks/<name>`: the alarm
//! link's records, ADR 0034), `batch`
//! (rows per batch, default 500, at most 5 000), `idle_s` (wait when nothing is new, default 5),
//! `retry_s` (longest wait after an error, default 60); every other key is the target's. The
//! target's secret (a password or a token) is never a param: ▸ Set password keeps it in the
//! link's sealed store.

mod decode;
pub mod http;
pub mod params;
pub mod scram;
pub mod sigv4;
#[cfg(any(test, feature = "testkit"))]
pub mod testkit;

use std::collections::BTreeMap;
use wyrm_core::decode::DecodeError;
use wyrm_core::secret::Secret;
use wyrm_core::{ActionMeta, NodeMeta, Perm, Quality, Sample, Status, TypeCode, Value};
use wyrm_link_api::{App, AppError, Args, Host, Level, ReqId, TimerId, Who};

pub use params::{ParamError, Params};

pub type Map = BTreeMap<String, Value>;

/// One row of a batch.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// Journal number in the broker's historian.
    pub seq: u64,
    /// The site of the point (from its key).
    pub site: String,
    /// The point's full key, `wy/<site>/…`: `(key, t)` is unique across sites.
    pub key: String,
    /// Sample time, UTC µs.
    pub t: u64,
    pub v: Value,
    pub q: Quality,
}

/// What a target takes at once.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    /// Rows per write.
    pub rows: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self { rows: MAX_BATCH }
    }
}

/// How a target failed; the app acts on the class.
#[derive(Debug, Clone, PartialEq)]
pub enum TargetError {
    /// Network, throttling, a busy server: wait, send the same batch again.
    Retry(String),
    /// The connection is lost: connect again, then the same batch.
    Reconnect(String),
    /// Credentials, schema, permissions: stop with the error until the
    /// params, the password or Resume change something.
    Fatal(String),
    /// The target refused the data itself (a value too long, a type it
    /// cannot take): the app writes the batch again one row at a time and
    /// skips the rows refused alone (counted in `rows_refused`), so one bad
    /// row cannot stop the export (security review HS-1).
    Refused(String),
}

impl TargetError {
    pub fn message(&self) -> &str {
        match self {
            Self::Retry(m) | Self::Reconnect(m) | Self::Fatal(m) | Self::Refused(m) => m,
        }
    }
}

impl std::fmt::Display for TargetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}

wyrm_core::name_enum! {
    /// The counters of the link's root, since the link started.
    enum Counter as "counter" without codec {
        RowsSent => "rows_sent",
        RowsRefused => "rows_refused",
    }
}

/// A database the history goes to.
pub trait Target: Sized {
    /// The package and the link's root: `influxdb`, `postgres`, …
    const KIND: &'static str;
    const VERSION: &'static str;
    /// Check the target's params before anything connects; an unknown key
    /// is an error naming it.
    fn check(cfg: &Map) -> Result<(), ParamError>;
    /// Open and authenticate (TCP or TLS through `net`), with the secret
    /// from ▸ Set password.
    fn connect(net: &mut dyn Host, cfg: &Map, secret: Option<&str>) -> Result<Self, TargetError>;
    /// Create the table, index or bucket when the params allow; safe to repeat.
    fn prepare(&mut self, _net: &mut dyn Host) -> Result<(), TargetError> {
        Ok(())
    }
    /// Store one batch, replacing on `(key, t)`; `Ok` only when every row is stored.
    /// [`TargetError::Refused`] only for the data, never for the connection or
    /// the schema: the app then skips rows.
    fn write(&mut self, net: &mut dyn Host, rows: &[Row]) -> Result<(), TargetError>;
    /// A cheap check of the connection.
    fn ping(&mut self, net: &mut dyn Host) -> Result<(), TargetError>;
    fn limits(&self) -> Limits {
        Limits::default()
    }
    fn close(self, _net: &mut dyn Host) {}
}

/// Rows per batch: by default and at most (the sink's bound).
pub const DEFAULT_BATCH: usize = 500;
pub const MAX_BATCH: usize = 5_000;
/// Waits (s): while nothing is new, and the longest after an error.
const DEFAULT_IDLE_S: u64 = 5;
const DEFAULT_RETRY_S: u64 = 60;
const FIRST_RETRY_MS: u64 = 1_000;
/// Store keys.
const SECRET: &str = "secret";
const PAUSED: &str = "paused";

/// `set_password {password?}`: empty or absent removes it.
#[derive(Args)]
struct SetPassword {
    #[param(
        secret,
        display = "Password",
        desc = "The database's password or token, kept in the link's sealed store; empty removes it."
    )]
    password: Option<Secret>,
}

/// The app's own params, out of the link's params.
#[derive(Debug, Clone, PartialEq, Default)]
struct Own {
    sink: String,
    batch: usize,
    idle_ms: u64,
    retry_ms: u64,
}

fn bad(msg: impl Into<String>) -> AppError {
    AppError::new(Status::InvalidParameter, msg)
}

/// Seconds (1 to 3600, a fraction allowed) as whole milliseconds.
fn seconds(
    s: Result<Option<f64>, DecodeError>,
    key: &str,
    default_s: u64,
) -> Result<u64, AppError> {
    let refused = || bad(format!("params.{key}: 1 to 3600 seconds"));
    match s.map_err(|_e| refused())? {
        None => Ok(default_s * 1000),
        // seconds may have a fraction; the milliseconds are whole
        Some(s) => Some(s)
            .filter(|s| (1.0..=3600.0).contains(s))
            .and_then(|s| wyrm_core::value::whole((s * 1000.0).round()).ok())
            .and_then(|ms| u64::try_from(ms).ok())
            .ok_or_else(refused),
    }
}

/// Split the link's params into the app's and the target's.
fn split(config: Value) -> Result<(Own, Map), AppError> {
    let p = decode::own_params(config).ok_or_else(|| bad("params: a map with sink"))?;
    let sink = p.sink.filter(|s| sink_key(s)).ok_or_else(|| {
        bad(
            "params.sink: the sink's key, wy/<site>/sys/history/sinks/<name> or \
             wy/<site>/downstream/<link>/sinks/<name>",
        )
    })?;
    let batch_bad = || bad(format!("params.batch: 1 to {MAX_BATCH}"));
    let batch = match p.batch.map_err(|_e| batch_bad())? {
        None => DEFAULT_BATCH,
        Some(b) if (1..=MAX_BATCH).contains(&b) => b,
        Some(_) => return Err(batch_bad()),
    };
    Ok((
        Own {
            sink,
            batch,
            idle_ms: seconds(p.idle_s, "idle_s", DEFAULT_IDLE_S)?,
            retry_ms: seconds(p.retry_s, "retry_s", DEFAULT_RETRY_S)?,
        },
        p.target,
    ))
}

/// The historian's `wy/<site>/sys/history/sinks/<name>`, or a link's own sink with the same
/// `next` (the alarm link, ADR 0034): `wy/<site>/downstream/<link>/sinks/<name>`; plain
/// segments.
fn sink_key(s: &str) -> bool {
    let p: Vec<&str> = s.split('/').collect();
    let plain = |x: &&str| !x.is_empty() && !x.contains(['*', '$', '~']) && *x != "..";
    p.len() == 6
        && p[0] == "wy"
        && (p[2..5] == ["sys", "history", "sinks"]
            || (p[2] == "downstream" && p[4] == "sinks" && plain(&p[3])))
        && [p[1], p[5]].iter().all(plain)
}

/// A batch as the sink answers it: `{rows: [{seq, key, t, v, q}], next}`.
/// A sink's answer: its rows, `next`, and `last` (the journal's last entry when it
/// was read; a sink before ADR 0056 sends none).
fn parse_batch(v: Value) -> Result<(Vec<Row>, u64, Option<u64>), String> {
    let b = decode::batch(v).map_err(|e| e.to_string())?;
    Ok((b.rows, b.next, b.last))
}

/// What the app is doing, shown in `status`.
#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    Connecting,
    Reading,
    Idle,
    Waiting,
    Failed,
    Paused,
}

impl State {
    fn name(self) -> &'static str {
        match self {
            State::Connecting => "connecting",
            State::Reading => "reading",
            State::Idle => "idle",
            State::Waiting => "waiting",
            State::Failed => "failed",
            State::Paused => "paused",
        }
    }
}

/// A [`Target`] as a portable App.
pub struct SyncApp<T: Target> {
    own: Own,
    cfg: Map,
    /// Why the link's params do not do: it stays `failed` until they are changed (an edit
    /// starts the app again), and connects to nothing.
    invalid: Option<String>,
    conn: Option<T>,
    /// The cursor of the last batch written: the next `next` confirms it.
    after: Option<u64>,
    pending: Option<ReqId>,
    timer: Option<TimerId>,
    retry_ms: u64,
    state: State,
    rows_sent: u64,
    rows_refused: u64,
}

fn good(host: &dyn Host, v: Value) -> Sample {
    Sample {
        v,
        q: Quality::Good,
        t: host.now_us(),
    }
}

impl<T: Target> SyncApp<T> {
    fn show(&mut self, host: &mut dyn Host, state: State, error: Option<&str>) {
        self.state = state;
        let s = good(host, Value::from(state.name()));
        host.update("status", s);
        if let Some(e) = error {
            let s = good(host, Value::from(e));
            host.update("error", s);
        }
    }

    fn arm(&mut self, host: &mut dyn Host, ms: u64) {
        if let Some(t) = self.timer.take() {
            host.cancel_timer(t);
        }
        match host.set_timer(ms.max(1)) {
            Ok(t) => self.timer = Some(t),
            Err(e) => host.log(Level::Error, &format!("timer: {}", e.msg)),
        }
    }

    /// An error: wait longer each time, up to `retry_s`.
    fn back_off(&mut self, host: &mut dyn Host, why: &str) {
        self.show(host, State::Waiting, Some(why));
        let ms = self.retry_ms;
        self.retry_ms = (self.retry_ms * 2).min(self.own.retry_ms);
        self.arm(host, ms);
    }

    fn drop_conn(&mut self, host: &mut dyn Host) {
        if let Some(c) = self.conn.take() {
            c.close(host);
        }
    }

    fn secret(host: &dyn Host) -> Option<String> {
        host.store_get(SECRET)
            .and_then(|b| String::from_utf8(b).ok())
    }

    fn connect(&mut self, host: &mut dyn Host) -> Result<(), TargetError> {
        if let Some(why) = &self.invalid {
            return Err(TargetError::Fatal(why.clone()));
        }
        if self.conn.is_none() {
            self.show(host, State::Connecting, None);
            let secret = Self::secret(host);
            let mut c = T::connect(host, &self.cfg, secret.as_deref())?;
            c.prepare(host)?;
            self.conn = Some(c);
        }
        Ok(())
    }

    fn fail(&mut self, host: &mut dyn Host, e: TargetError) {
        match e {
            TargetError::Retry(m) => self.back_off(host, &m),
            TargetError::Reconnect(m) => {
                self.drop_conn(host);
                self.back_off(host, &m);
            }
            TargetError::Fatal(m) | TargetError::Refused(m) => {
                self.drop_conn(host);
                self.show(host, State::Failed, Some(&m));
                host.log(Level::Error, &format!("{}: {m}", T::KIND));
            }
        }
    }

    /// The target refused data in `rows`: write them one at a time and skip
    /// the ones refused alone. `Ok(stored)`, or the first other error. A batch
    /// refused row by row before anything was ever stored is a stop: the
    /// target refuses all our data, not one row.
    fn one_by_one(&mut self, host: &mut dyn Host, rows: &[Row]) -> Result<u64, TargetError> {
        let (mut stored, mut refused, mut last) = (0u64, 0u64, String::new());
        for r in rows {
            let Some(conn) = self.conn.as_mut() else {
                return Err(TargetError::Reconnect("connection closed".into()));
            };
            match conn.write(host, std::slice::from_ref(r)) {
                Ok(()) => stored += 1,
                Err(TargetError::Refused(m)) => {
                    refused += 1;
                    // the key and time only: never the value
                    host.log(
                        Level::Warn,
                        &format!("{}: row {} at {} refused: {m}", T::KIND, r.key, r.t),
                    );
                    last = m;
                }
                Err(e) => return Err(e),
            }
        }
        if stored == 0 && self.rows_sent == 0 {
            return Err(TargetError::Fatal(format!("every row refused: {last}")));
        }
        if refused > 0 {
            self.rows_refused += refused;
            let s = good(host, Value::UInt(self.rows_refused));
            host.update(Counter::RowsRefused.name(), s);
            let s = good(host, Value::from(format!("{refused} rows refused: {last}")));
            host.update("error", s);
        }
        Ok(stored)
    }

    /// Connect if needed, then ask the sink for the next batch.
    fn tick(&mut self, host: &mut dyn Host) {
        if matches!(self.state, State::Paused | State::Failed) || self.pending.is_some() {
            return;
        }
        if let Err(e) = self.connect(host) {
            return self.fail(host, e);
        }
        let mut args = Map::new();
        let max = self
            .own
            .batch
            .min(self.conn.as_ref().map_or(MAX_BATCH, |c| c.limits().rows))
            .max(1);
        args.insert("max".into(), Value::UInt(max as u64));
        if let Some(a) = self.after {
            args.insert("after".into(), Value::UInt(a));
        }
        match host.invoke(&self.own.sink, "next", Value::Map(args)) {
            Ok(id) => {
                self.pending = Some(id);
                self.show(host, State::Reading, None);
            }
            Err(e) => self.back_off(host, &format!("next: {}", e.msg)),
        }
    }

    fn batch(&mut self, host: &mut dyn Host, reply: Value) {
        let (rows, next, last) = match parse_batch(reply) {
            Ok(b) => b,
            Err(e) => return self.back_off(host, &e),
        };
        if let Some(last) = last {
            // journal entries after this batch: an upper bound of the rows that wait
            let s = good(host, Value::UInt(last.saturating_sub(next)));
            host.update("backlog", s);
        }
        if rows.is_empty() {
            self.after = Some(next);
            self.retry_ms = FIRST_RETRY_MS;
            self.show(host, State::Idle, None);
            return self.arm(host, self.own.idle_ms);
        }
        let Some(conn) = self.conn.as_mut() else {
            return self.arm(host, 1);
        };
        let r = match conn.write(host, &rows) {
            Ok(()) => Ok(rows.len() as u64),
            Err(TargetError::Refused(_)) => self.one_by_one(host, &rows),
            Err(e) => Err(e),
        };
        match r {
            Ok(stored) => {
                self.after = Some(next);
                self.retry_ms = FIRST_RETRY_MS;
                self.rows_sent += stored;
                let s = good(host, Value::UInt(self.rows_sent));
                host.update(Counter::RowsSent.name(), s);
                let s = good(host, Value::UInt(rows.len() as u64));
                host.update("last_batch", s);
                let s = good(host, Value::UInt(next));
                host.update("cursor", s);
                let s = good(host, Value::from(wyrm_core::time::iso_us(host.now_us())));
                host.update("last_sent", s);
                // the next batch at once: it also confirms this one
                self.arm(host, 1);
            }
            Err(e) => self.fail(host, e),
        }
    }

    /// Start again after a change (password, Resume): drop the connection
    /// and tick now.
    fn restart(&mut self, host: &mut dyn Host) {
        self.drop_conn(host);
        self.retry_ms = FIRST_RETRY_MS;
        self.show(host, State::Connecting, None);
        self.arm(host, 1);
    }
}

impl<T: Target> App for SyncApp<T> {
    const NAME: &'static str = T::KIND;
    const VERSION: &'static str = T::VERSION;

    fn start(host: &mut dyn Host, config: Value) -> Result<Self, AppError> {
        // Params that do not do are told in `status` and `error`: a refused start would be
        // tried again without end, with the same params.
        let checked = split(config).and_then(|(own, cfg)| {
            T::check(&cfg).map_err(|e| bad(e.to_string()))?;
            Ok((own, cfg))
        });
        let (own, cfg, invalid) = match checked {
            Ok((own, cfg)) => (own, cfg, None),
            Err(e) => (Own::default(), Map::new(), Some(e.msg)),
        };
        for (path, about, ty) in [
            (
                "status",
                "connecting, reading, idle, waiting (after an error), failed (see error), paused",
                TypeCode::String,
            ),
            ("error", "The last error.", TypeCode::String),
            (
                Counter::RowsSent.name(),
                "Rows written since the link started.",
                TypeCode::Number,
            ),
            (
                Counter::RowsRefused.name(),
                "Rows the target refused alone (a value it cannot take), skipped since the link started.",
                TypeCode::Number,
            ),
            (
                "last_batch",
                "Rows of the last batch written, at its time.",
                TypeCode::Number,
            ),
            (
                "cursor",
                "The sink's journal entry after the last batch written.",
                TypeCode::Number,
            ),
            (
                "last_sent",
                "UTC time of the last batch written (ADR 0056).",
                TypeCode::String,
            ),
            (
                "backlog",
                "Journal entries the sink holds after the last batch read: at most the rows that wait (ADR 0056).",
                TypeCode::Number,
            ),
        ] {
            host.declare_node(path, NodeMeta::leaf(ty).attr("description", about));
        }
        host.declare_action(
            "",
            "set_password",
            SetPassword::action()
                .display("Set password")
                .level(Perm::Config),
        );
        host.declare_action(
            "",
            "test_connection",
            ActionMeta::new()
                .display("Test connection")
                .level(Perm::Config)
                .result(wyrm_core::meta::ActionResult::Type(TypeCode::Map)),
        );
        host.declare_action(
            "",
            "pause",
            ActionMeta::new().display("Pause").level(Perm::Write),
        );
        host.declare_action(
            "",
            "resume",
            ActionMeta::new().display("Resume").level(Perm::Write),
        );
        let paused = host.store_get(PAUSED).is_some();
        let mut app = SyncApp {
            own,
            cfg,
            invalid,
            conn: None,
            after: None,
            pending: None,
            timer: None,
            retry_ms: FIRST_RETRY_MS,
            state: State::Connecting,
            rows_sent: 0,
            rows_refused: 0,
        };
        for counter in Counter::ALL {
            let s = good(host, Value::UInt(0));
            host.update(counter.name(), s);
        }
        if paused {
            app.show(host, State::Paused, None);
        } else {
            app.show(host, State::Connecting, None);
            app.arm(host, 1);
        }
        Ok(app)
    }

    fn on_set(
        &mut self,
        _host: &mut dyn Host,
        path: &str,
        _value: Value,
        _who: &Who,
    ) -> Result<(), AppError> {
        Err(AppError::new(Status::NotSupported, path))
    }

    fn on_invoke(
        &mut self,
        host: &mut dyn Host,
        path: &str,
        action: &str,
        args: Value,
        _who: &Who,
    ) -> Result<Value, AppError> {
        match (path, action) {
            ("", "set_password") => {
                match SetPassword::decode(args)?.password {
                    Some(pw) if !pw.expose().is_empty() => host.store_put(SECRET, pw.expose())?,
                    _ => host.store_delete(SECRET),
                }
                if self.state != State::Paused {
                    self.restart(host);
                }
                Ok(Value::Null)
            }
            ("", "test_connection") => {
                self.drop_conn(host);
                let r = self
                    .connect(host)
                    .and_then(|_| self.conn.as_mut().map_or(Ok(()), |c| c.ping(host)));
                let (ok, message) = match r {
                    Ok(()) => (true, "connected".to_owned()),
                    Err(e) => {
                        self.drop_conn(host);
                        (false, e.message().to_owned())
                    }
                };
                Ok(Value::Map(BTreeMap::from([
                    ("success".to_owned(), Value::Bool(ok)),
                    ("message".to_owned(), Value::Str(message)),
                ])))
            }
            ("", "pause") => {
                host.store_put(PAUSED, b"1")?;
                if let Some(t) = self.timer.take() {
                    host.cancel_timer(t);
                }
                self.drop_conn(host);
                self.show(host, State::Paused, None);
                Ok(Value::Null)
            }
            ("", "resume") => {
                host.store_delete(PAUSED);
                self.restart(host);
                Ok(Value::Null)
            }
            _ => Err(AppError::new(Status::NotSupported, action)),
        }
    }

    fn on_timer(&mut self, host: &mut dyn Host, timer: TimerId) {
        if self.timer == Some(timer) {
            self.timer = None;
            self.tick(host);
        }
    }

    fn on_reply(&mut self, host: &mut dyn Host, req: ReqId, result: Result<Value, AppError>) {
        if self.pending != Some(req) {
            return;
        }
        self.pending = None;
        match result {
            Ok(v) => self.batch(host, v),
            // e.g. before the broker trusts this link's key: try again later
            Err(e) => self.back_off(host, &format!("next: {}", e.msg)),
        }
    }

    fn stop(&mut self, host: &mut dyn Host) {
        self.drop_conn(host);
    }
}

#[cfg(test)]
mod tests;
