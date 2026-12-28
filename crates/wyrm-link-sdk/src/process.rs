//! Process mode (feature `process`): one connector per OS process,
//! supervised by `wyrm-admin`.
//!
//! The supervisor passes:
//!
//! | env | meaning |
//! |---|---|
//! | `WYRM_SITE`, `WYRM_LINK_ID` | identity (link id = certificate CN) |
//! | `WYRM_ENDPOINT` | router endpoints, comma-separated, tried in that order, e.g. `tls/127.0.0.1:7447` or `tls/10.0.0.1:7448,tls/10.0.0.2:7448` (ADR 0036, option 2) |
//! | `WYRM_BROKER_WAIT_S` | with several endpoints: how long a router without the site's broker (no liveliness token `wy/<site>/sys/broker`) is kept before the next endpoint is tried (default 15) |
//! | `WYRM_CA`, `WYRM_CERT`, `WYRM_KEY` | mTLS files (required for `tls/` and `quic/`) |
//! | `WYRM_TOKEN_FILE` | link token (0600); deleted after reading if `WYRM_TOKEN_DELETE=1` |
//! | `WYRM_DATA_DIR` | optional private directory of the link ([`LinkConfig::data_dir`]) |
//!
//! Start-up: open the session to one endpoint → with several endpoints, wait
//! for the broker's liveliness token on that router, or go to the next one →
//! `hello` with the link token (retried with a backoff of 1 s ×2 up to 5 s
//! while the broker is away) → build `L::Config` from the returned params →
//! serve until SIGTERM/SIGINT. A link serves only a router where the
//! site's broker is: when the token is gone for `WYRM_BROKER_WAIT_S`, the
//! link leaves that router and tries the next endpoint (ADR 0036, option 2).

use crate::error::{LinkError, Result};
use crate::link::{kind, Conf, Fut, Kind, Link};
use crate::params::FromParams;
use crate::runtime::{spawn_kind, LinkConfig};
use crate::VerifyingKey;
use std::time::Duration;
use tracing::{info, warn};
use wyrm_core::codec::{from_slice, to_vec};
use wyrm_core::status::StatusCode;
use wyrm_core::{Attachment, Status, StatusGroup, Value};
use zenoh::qos::{CongestionControl, Priority};
use zenoh::query::ConsolidationMode;
use zenoh::Session;
use zeroize::Zeroizing;

mod decode;
use decode::parse_hello;

pub struct Env {
    pub site: String,
    pub link: String,
    /// Broker endpoints in the order to try (`WYRM_ENDPOINT`), at least one.
    pub endpoints: Vec<String>,
    pub tls: Option<(String, String, String)>,
    pub data_dir: Option<std::path::PathBuf>,
    /// With several endpoints: how long a router without the site's broker
    /// is kept before the next endpoint (`WYRM_BROKER_WAIT_S`).
    pub broker_wait: Duration,
    token: Zeroizing<Vec<u8>>,
}

/// `WYRM_BROKER_WAIT_S`: seconds a router without the site's broker is kept.
pub const BROKER_WAIT_ENV: &str = "WYRM_BROKER_WAIT_S";
/// Default of [`BROKER_WAIT_ENV`]: longer than a router rebuild (ADR 0006),
/// shorter than an operator's patience.
pub const DEFAULT_BROKER_WAIT: Duration = Duration::from_secs(15);

/// The endpoints of a `WYRM_ENDPOINT` value: comma-separated, in order,
/// blanks dropped; none, or one with a character that cannot go into the
/// Zenoh config, is an error.
pub fn split_endpoints(value: &str) -> Result<Vec<String>> {
    let list: Vec<String> = value
        .split(',')
        .map(str::trim)
        .filter(|e| !e.is_empty())
        .map(str::to_owned)
        .collect();
    if list.is_empty() {
        return Err(LinkError::invalid_parameter("WYRM_ENDPOINT: no endpoint"));
    }
    for e in &list {
        if e.chars().any(|c| c == '"' || c == '\\' || c.is_control()) {
            return Err(LinkError::invalid_parameter(format!(
                "endpoint {e}: illegal character"
            )));
        }
    }
    Ok(list)
}

fn var(name: &str) -> Result<String> {
    std::env::var(name).map_err(|_| LinkError::invalid_parameter(format!("env {name} is not set")))
}

impl Env {
    pub fn from_env() -> Result<Self> {
        let site = var("WYRM_SITE")?;
        let link = var("WYRM_LINK_ID")?;
        wyrm_core::keyspace::validate_segment(&site)?;
        wyrm_core::keyspace::validate_segment(&link)?;
        let endpoints = split_endpoints(&var("WYRM_ENDPOINT")?)?;
        let secure = endpoints
            .iter()
            .any(|e| e.starts_with("tls/") || e.starts_with("quic/"));
        let tls = match (var("WYRM_CA"), var("WYRM_CERT"), var("WYRM_KEY")) {
            (Ok(ca), Ok(cert), Ok(key)) => Some((ca, cert, key)),
            _ if secure => {
                return Err(LinkError::invalid_parameter(
                    "WYRM_CA, WYRM_CERT and WYRM_KEY are required for tls/quic",
                ))
            }
            _ => None,
        };
        let broker_wait = match std::env::var(BROKER_WAIT_ENV) {
            Ok(v) => Duration::from_secs(v.trim().parse::<u64>().map_err(|_| {
                LinkError::invalid_parameter(format!("{BROKER_WAIT_ENV}: whole seconds"))
            })?)
            .max(Duration::from_secs(1)),
            Err(_) => DEFAULT_BROKER_WAIT,
        };
        let path = var("WYRM_TOKEN_FILE")?;
        let text = Zeroizing::new(
            std::fs::read_to_string(&path)
                .map_err(|e| LinkError::invalid_parameter(format!("token file {path}: {e}")))?,
        );
        let token = Zeroizing::new(text.trim().as_bytes().to_vec());
        if std::env::var("WYRM_TOKEN_DELETE").as_deref() == Ok("1") {
            // asked for: a token file that stays is a secret on disk, named in the log
            if let Err(e) = std::fs::remove_file(&path) {
                tracing::error!("token file {path} stays: {e}");
            }
        }
        let data_dir = std::env::var_os("WYRM_DATA_DIR")
            .filter(|v| !v.is_empty())
            .map(std::path::PathBuf::from);
        Ok(Self {
            site,
            link,
            endpoints,
            tls,
            data_dir,
            broker_wait,
            token,
        })
    }

    /// Client config for one of [`Env::endpoints`]: one endpoint per
    /// session, so the link, not Zenoh, chooses which router it serves.
    pub fn zenoh_config(&self, endpoint: &str) -> Result<zenoh::Config> {
        let mut c = zenoh::Config::default();
        let set = |c: &mut zenoh::Config, k: &str, v: &str| {
            c.insert_json5(k, v)
                .map_err(|e| LinkError::invalid_parameter(format!("zenoh config {k}: {e}")))
        };
        set(&mut c, "mode", r#""client""#)?;
        set(&mut c, "connect/endpoints", &format!("[{endpoint:?}]"))?;
        set(&mut c, "scouting/multicast/enabled", "false")?;
        // one interest in subscribers for all the link's publishers (one per
        // point), not one each: the router checks every new subscriber
        // against every interest of a face (Zenoh 1.10; docs/backlog.md §14)
        set(
            &mut c,
            "aggregation/publishers",
            &format!(
                "[{:?}]",
                format!("wy/{}/downstream/{}/**", self.site, self.link)
            ),
        )?;
        if let Some((ca, cert, key)) = &self.tls {
            set(
                &mut c,
                "transport/link/tls",
                &format!(
                    "{{ root_ca_certificate: {ca:?}, connect_certificate: {cert:?}, connect_private_key: {key:?}, enable_mtls: true }}"
                ),
            )?;
        }
        Ok(c)
    }
}

/// What the admin answers to `hello`.
pub struct Hello {
    pub params: Value,
    pub admin_keys: Vec<VerifyingKey>,
    /// `limited_keys` `[[key, perm code, [scope, ...]], ...]`, `bound_keys`
    /// (the same plus a subject) and `prefix_keys` (the same plus a subject
    /// prefix): keys trusted only up to a permission, only under their
    /// scopes, a bound one only for its subject or the subjects of its prefix.
    pub limited_keys: Vec<crate::auth::LimitedKey>,
    pub secrets: crate::SecretStore,
    /// `grants` `[[path, perm code], ...]`: the paths the link may reach as
    /// a requester, the site already expanded.
    pub grants: Vec<(String, wyrm_core::Perm)>,
    /// The broker's term (ADR 0036, amendment 2026-12-16): the number of
    /// the promotion that made it the active broker of a standby pair; 0
    /// without a standby, `None` from a broker built before terms.
    pub term: Option<u64>,
}

/// One `hello` round trip. `Err` with `permission_denied` is final.
pub async fn hello(session: &Session, env: &Env) -> Result<Hello> {
    let key = format!("wy/{}/sys/links/{}/~act/hello", env.site, env.link);
    let mut args = std::collections::BTreeMap::new();
    args.insert("token".to_owned(), Value::Bytes(env.token.to_vec()));
    let payload = to_vec(&Value::Map(args)).map_err(|e| LinkError::internal(e.to_string()))?;
    let replies = session
        .get(&key)
        .payload(payload)
        .consolidation(ConsolidationMode::None)
        .priority(Priority::InteractiveHigh)
        .congestion_control(CongestionControl::Block)
        .express(true)
        .timeout(Duration::from_secs(5))
        .await?;
    let reply = replies
        .recv_async()
        .await
        .map_err(|_| LinkError::new(Status::Timeout, "no hello reply"))?;
    let sample = reply
        .result()
        .map_err(|_| LinkError::new(Status::InternalError, "hello reply error"))?;
    let att: Attachment = sample
        .attachment()
        .map(|a| from_slice(&a.to_bytes()))
        .transpose()
        .map_err(|_| LinkError::new(Status::InvalidMessage, "bad hello attachment"))?
        .unwrap_or_default();
    match att.status {
        Some(s) if s.group() == StatusGroup::Error => {
            let status = match s {
                StatusCode::Known(k) => k,
                _ => Status::InternalError,
            };
            return Err(LinkError::new(status, att.err.unwrap_or_default()));
        }
        None => {
            return Err(LinkError::new(
                Status::InvalidMessage,
                "hello reply without status",
            ))
        }
        _ => {}
    }
    let v: Value = from_slice(&sample.payload().to_bytes())
        .map_err(|_| LinkError::new(Status::InvalidMessage, "bad hello payload"))?;
    parse_hello(v)
}

/// Supervised links get `WYRM_PARENT_PID` (the broker's pid): when the
/// broker process is gone (crash, kill -9), the link exits too, so a new
/// broker never runs a second copy next to an orphan.
pub const PARENT_PID_ENV: &str = "WYRM_PARENT_PID";

async fn parent_gone() {
    #[cfg(unix)]
    if let Some(pid) = std::env::var(PARENT_PID_ENV)
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
    {
        loop {
            if std::os::unix::process::parent_id() != pid {
                warn!("supervising broker (pid {pid}) is gone: exiting");
                return;
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }
    std::future::pending::<()>().await
}

async fn signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = term.recv() => {}
                _ = tokio::signal::ctrl_c() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}

/// The whole `main` of a link package binary: logs (`RUST_LOG`, default
/// `info,zenoh=warn`), the supervisor's limits before the runtime (some
/// reach only threads created later), then [`run`] on a multi-thread
/// runtime. Every package's `main.rs` is the same three lines:
///
/// ```ignore
/// fn main() -> std::process::ExitCode {
///     wyrm_link_sdk::process::main::<wyrm_link_modbus::Modbus>()
/// }
/// ```
pub fn main<L: Link>() -> std::process::ExitCode
where
    L::Config: FromParams,
{
    main_kind(kind::<L>(), conf::<L>)
}

/// How a link's config is made of the params a `hello` answers.
type Parse = fn(&Value) -> Result<Conf>;

/// `L::Config` of `params` ([`FromParams`]), its type erased.
fn conf<L: Link>(params: &Value) -> Result<Conf>
where
    L::Config: FromParams,
{
    let cfg: Conf = Box::new(L::Config::from_params(params)?);
    Ok(cfg)
}

/// [`main`] of a link type behind its [`Kind`].
fn main_kind(kind: &'static dyn Kind, parse: Parse) -> std::process::ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,zenoh=warn".into()),
        )
        .init();
    if let Err(e) = crate::limits::apply_from_env() {
        tracing::error!("link: {e}");
        return std::process::ExitCode::FAILURE;
    }
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            tracing::error!("link: runtime: {e}");
            return std::process::ExitCode::FAILURE;
        }
    };
    match run_on_big_stack(move || rt.block_on(run_kind(kind, parse))) {
        Ok(Ok(())) => std::process::ExitCode::SUCCESS,
        Ok(Err(e)) => {
            tracing::error!("link: {e}");
            std::process::ExitCode::FAILURE
        }
        Err(e) => {
            tracing::error!("link: cannot start the runtime thread: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}

/// Stack of the thread [`run_on_big_stack`] makes.
pub const MAIN_STACK_BYTES: usize = 8 << 20;

/// Runs `f` on a thread of its own with a stack of [`MAIN_STACK_BYTES`], and returns its result
/// (a panic goes on as one). A binary's runtime runs there, not on the main thread: with musl
/// (the static container builds, deploy/docker) `stacker` cannot tell the main thread's stack
/// bounds, and the JSON5 parser of the Zenoh config (pest) then refuses every input with "stack
/// limit reached". A thread the program made has known bounds on every libc.
/// `Err` when the thread cannot be started (the binary then ends with that error).
pub fn run_on_big_stack<T: Send + 'static>(
    f: impl FnOnce() -> T + Send + 'static,
) -> std::io::Result<T> {
    let h = std::thread::Builder::new()
        .name("main-rt".into())
        .stack_size(MAIN_STACK_BYTES)
        .spawn(f)?;
    match h.join() {
        Ok(t) => Ok(t),
        Err(p) => std::panic::resume_unwind(p),
    }
}

/// Run `L` as a supervised process until SIGTERM/SIGINT.
pub async fn run<L: Link>() -> Result<()>
where
    L::Config: FromParams,
{
    let run: Fut<'static, Result<()>> = Box::pin(run_kind(kind::<L>(), conf::<L>));
    run.await
}

/// [`run`] of a link type behind its [`Kind`].
async fn run_kind(kind: &'static dyn Kind, parse: Parse) -> Result<()> {
    // Before any network input: limits set by the supervisor (fail closed).
    // `main` applied them before the runtime (see `limits`); check here.
    if crate::limits::supervised() {
        crate::limits::Limits::from_env()?.apply_rlimits()?;
        #[cfg(target_os = "linux")]
        if !crate::limits::all_threads_no_new_privs().unwrap_or(false) {
            return Err(LinkError::internal(
                "no_new_privs is not set on every thread: call \
                 wyrm_link_sdk::limits::apply_from_env() in main before the runtime",
            ));
        }
    }
    // Also while waiting for the first `hello`: an orphan never lingers.
    tokio::select! {
        _ = parent_gone() => Ok(()),
        r = run_inner(kind, parse) => r,
    }
}

/// Longest wait between two `hello` attempts while the broker is away.
/// 5 s, not longer: after a broker restart the link's timer, not the
/// broker, would otherwise set the recovery time (ADR 0036, option 1).
pub const HELLO_BACKOFF_MAX: Duration = Duration::from_secs(5);

/// What ends one router's service.
enum Next {
    /// SIGTERM/SIGINT.
    Stop,
    /// The site's broker is not behind this router (any more): the next endpoint.
    Rotate,
}

async fn run_inner(kind: &'static dyn Kind, parse: Parse) -> Result<()> {
    let env = Env::from_env()?;
    let broker = format!("wy/{}/sys/broker", env.site);
    let several = env.endpoints.len() > 1;
    let mut turn = 0usize;
    let mut backoff = Duration::from_secs(1);
    let mut terms = Terms::default();
    loop {
        let endpoint = &env.endpoints[turn % env.endpoints.len()];
        let session = match zenoh::open(env.zenoh_config(endpoint)?).await {
            Ok(s) => s,
            Err(e) => {
                warn!("cannot connect to {endpoint}: {e}");
                turn += 1;
                if turn.is_multiple_of(env.endpoints.len()) {
                    // a whole round failed: wait before the next
                    tokio::time::sleep(backoff).await;
                    backoff = (backoff * 2).min(HELLO_BACKOFF_MAX);
                }
                continue;
            }
        };
        backoff = Duration::from_secs(1);
        // Watch before anything else, so no broker restart is missed.
        let watch = session.liveliness().declare_subscriber(&broker).await?;
        // Arbitration (ADR 0036, option 2): with several endpoints the link
        // serves only a router where the site's broker is. The token is one
        // key, so two brokers of one site are never both served.
        if several && !broker_present(&session, &broker, env.broker_wait).await {
            warn!(
                "no broker of site {} behind {endpoint} within {:?}: next endpoint",
                env.site, env.broker_wait
            );
            let _ = session.close().await;
            turn += 1;
            continue;
        }
        info!(endpoint, "connected");
        let next = serve(kind, parse, &env, &session, watch, &mut terms).await;
        let _ = session.close().await;
        match next? {
            Next::Stop => return Ok(()),
            Next::Rotate => turn += 1,
        }
    }
}

/// The terms this link has met (ADR 0036, amendment 2026-12-16): a broker
/// whose term is lower than one the link served is a former active of the
/// pair that has not stepped down yet (a split, or a host that hung and
/// resumed); with several endpoints the link tries the next one. At most
/// as many refusals in a row as there are endpoints: then the lower term
/// is served (a lone broker whose term went back, a restored `data_dir`,
/// must not leave the link without one). With one endpoint it is served
/// with a warning.
#[derive(Debug, Default)]
struct Terms {
    highest: u64,
    /// Endpoints refused in a row for their term.
    refused: usize,
}

impl Terms {
    /// `true` when a broker of `term` is served; `false`: try the next
    /// endpoint. `endpoints` is the length of the list.
    fn admit(&mut self, term: Option<u64>, endpoints: usize) -> bool {
        // a broker built before terms says nothing: served
        let Some(term) = term else { return true };
        if term < self.highest && endpoints > 1 && self.refused < endpoints {
            self.refused += 1;
            warn!(
                term,
                highest = self.highest,
                "the broker's term is lower than one this link served (a former active): next endpoint"
            );
            return false;
        }
        if term < self.highest {
            warn!(
                term,
                highest = self.highest,
                "serving a broker of a lower term: no other answered"
            );
        }
        self.refused = 0;
        self.highest = term;
        true
    }
}

/// `true` as soon as the liveliness token `key` answers a query on this
/// session, `false` when it has not within `wait`.
async fn broker_present(session: &Session, key: &str, wait: Duration) -> bool {
    let deadline = tokio::time::Instant::now() + wait;
    loop {
        if let Ok(replies) = session
            .liveliness()
            .get(key)
            .timeout(Duration::from_secs(2))
            .await
        {
            while let Ok(r) = replies.recv_async().await {
                if r.result().is_ok() {
                    return true;
                }
            }
        }
        if tokio::time::Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

/// `hello` until it succeeds (`Some`), with a backoff from `first` up to
/// [`HELLO_BACKOFF_MAX`]; `None` once `deadline` has passed. A refused
/// token is final.
async fn hello_until(
    session: &Session,
    env: &Env,
    first: Duration,
    deadline: Option<tokio::time::Instant>,
) -> Result<Option<Hello>> {
    let mut backoff = first;
    loop {
        match hello(session, env).await {
            Ok(h) => return Ok(Some(h)),
            Err(e) if e.status == Status::PermissionDenied => {
                return Err(LinkError::new(
                    Status::PermissionDenied,
                    "hello refused: bad link token",
                ))
            }
            Err(e) => {
                if deadline.is_some_and(|d| tokio::time::Instant::now() >= d) {
                    warn!("hello failed ({e}); giving this router up");
                    return Ok(None);
                }
                warn!("hello failed ({e}); retry in {backoff:?}");
                tokio::time::sleep(backoff).await;
                backoff = (backoff * 2).min(HELLO_BACKOFF_MAX);
            }
        }
    }
}

/// Serve the link on one session until a signal, or (with several
/// endpoints) until the broker has been away for `broker_wait`.
async fn serve(
    kind: &'static dyn Kind,
    parse: Parse,
    env: &Env,
    session: &Session,
    watch: zenoh::pubsub::Subscriber<zenoh::handlers::FifoChannelHandler<zenoh::sample::Sample>>,
    terms: &mut Terms,
) -> Result<Next> {
    let several = env.endpoints.len() > 1;
    let patience = || several.then(|| tokio::time::Instant::now() + env.broker_wait);
    let Some(hello) = hello_until(session, env, Duration::from_secs(1), patience()).await? else {
        return Ok(Next::Rotate);
    };
    if !terms.admit(hello.term, env.endpoints.len()) {
        return Ok(Next::Rotate);
    }
    let cfg = parse(&hello.params)?;
    let mut lcfg = LinkConfig::new(env.site.clone(), env.link.clone());
    lcfg.declare_busy = false;
    lcfg.admin_keys = hello.admin_keys;
    lcfg.limited_keys = hello.limited_keys;
    lcfg.grants = hello.grants;
    lcfg.secrets = hello.secrets;
    lcfg.data_dir = env.data_dir.clone();
    lcfg.republish_on = Some(format!("wy/{}/sys/broker", env.site));
    let handle = spawn_kind(session.clone(), lcfg, kind, cfg).await?;
    info!(link = %env.link, driver = kind.name(), "link process up");
    // A broker that comes back may hand out another trust list (ACL rebuild,
    // agent key rotation). Fail closed: while the broker is away the link
    // trusts no key and refuses a request with a token as `busy` (the token
    // is not judged: the caller tries again); when it is back, `hello` is
    // retried until it succeeds, and only then are the new keys used. Secrets and params still need a
    // restart of the link. With several endpoints a broker away for
    // `broker_wait` means this router is not the site's any more.
    let refresh = async {
        let mut gone_since: Option<tokio::time::Instant> = None;
        loop {
            let leave = async {
                match gone_since {
                    Some(t) if several => tokio::time::sleep_until(t + env.broker_wait).await,
                    _ => std::future::pending::<()>().await,
                }
            };
            tokio::select! {
                s = watch.recv_async() => {
                    let Ok(s) = s else { break };
                    match s.kind() {
                        zenoh::sample::SampleKind::Delete => {
                            gone_since = Some(tokio::time::Instant::now());
                            handle.withhold_trust();
                            info!("broker gone: trusting no key until a new hello");
                        }
                        zenoh::sample::SampleKind::Put => {
                            gone_since = None;
                            match hello_until(session, env, Duration::from_millis(500), patience()).await? {
                                Some(h) if !terms.admit(h.term, env.endpoints.len()) => return Ok(Next::Rotate),
                                Some(h) => {
                                    handle.set_trust(h.admin_keys, h.limited_keys);
                                    info!("broker back: trust list refreshed");
                                }
                                None => return Ok(Next::Rotate),
                            }
                        }
                    }
                }
                _ = leave => {
                    warn!("broker away for {:?}: next endpoint", env.broker_wait);
                    return Ok(Next::Rotate);
                }
            }
        }
        std::future::pending::<Result<Next>>().await
    };
    let r = tokio::select! {
        _ = signal() => Ok(Next::Stop),
        r = refresh => r,
    };
    info!("stopping");
    handle.stop().await;
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All the link's publishers share one interest in subscribers
    /// (`aggregation/publishers`, docs/backlog.md §14).
    #[test]
    fn the_links_publishers_share_one_interest() {
        let env = Env {
            site: "s".into(),
            link: "mock".into(),
            endpoints: vec!["tcp/127.0.0.1:7447".into()],
            tls: None,
            data_dir: None,
            broker_wait: DEFAULT_BROKER_WAIT,
            token: Zeroizing::new(Vec::new()),
        };
        let c = env.zenoh_config("tcp/127.0.0.1:7447").unwrap();
        assert_eq!(
            c.get_json("aggregation/publishers").unwrap(),
            r#"["wy/s/downstream/mock/**"]"#
        );
    }

    /// A broker of a lower term than one served is refused while other
    /// endpoints may answer, at most once per endpoint in a row; a broker
    /// without a term, or a link with one endpoint, is always served.
    #[test]
    fn a_lower_term_is_refused_for_a_while() {
        let mut t = Terms::default();
        assert!(t.admit(Some(3), 2));
        assert!(t.admit(Some(4), 2));
        assert!(!t.admit(Some(3), 2));
        assert!(!t.admit(Some(3), 2));
        // every endpoint refused in a row: the lower term is served
        assert!(t.admit(Some(3), 2));
        assert_eq!(t.highest, 3);
        assert!(t.admit(None, 2));
        let mut one = Terms::default();
        assert!(one.admit(Some(5), 1));
        assert!(one.admit(Some(1), 1));
    }

    /// `hello` carries the broker's term; an older broker's reply has none.
    #[test]
    fn hello_carries_the_term() {
        let reply = |term: Option<u64>| {
            let mut m = std::collections::BTreeMap::new();
            if let Some(t) = term {
                m.insert("term".to_owned(), Value::UInt(t));
            }
            Value::Map(m)
        };
        assert_eq!(parse_hello(reply(Some(7))).unwrap().term, Some(7));
        assert_eq!(parse_hello(reply(None)).unwrap().term, None);
    }

    /// Bound keys arrive in their own field with their subject; a bound
    /// entry without one, or a free entry with one, is refused.
    #[test]
    fn hello_keeps_key_subjects() {
        let key = Value::Bytes(
            ed25519_dalek::SigningKey::from_bytes(&[7; 32])
                .verifying_key()
                .to_bytes()
                .to_vec(),
        );
        let entry = |subject: Option<&str>| {
            let mut e = vec![
                key.clone(),
                Value::UInt(wyrm_core::Perm::Write.code().into()),
                Value::Array(vec![Value::from("wy/s/downstream/mock")]),
            ];
            e.extend(subject.map(Value::from));
            Value::Array(e)
        };
        let reply = |free: Value, bound: Value| {
            Value::Map(
                [
                    ("limited_keys".to_owned(), Value::Array(vec![free])),
                    ("bound_keys".to_owned(), Value::Array(vec![bound])),
                ]
                .into(),
            )
        };
        let h = parse_hello(reply(entry(None), entry(Some("link:rec")))).unwrap();
        let subjects: Vec<_> = h.limited_keys.iter().map(|k| k.subject.clone()).collect();
        assert_eq!(
            subjects,
            [
                crate::auth::Subject::Any,
                crate::auth::Subject::Is("link:rec".to_owned())
            ]
        );
        assert!(parse_hello(reply(entry(None), entry(None))).is_err());
        assert!(parse_hello(reply(entry(Some("link:rec")), entry(Some("link:rec")))).is_err());
    }

    /// Keys bound to a subject prefix arrive in `prefix_keys`, and once more in
    /// `limited_keys` without the prefix for a link that does not know the field: here each
    /// such copy goes, and a free entry that is no copy stays.
    #[test]
    fn hello_keeps_key_prefixes() {
        use crate::auth::Subject;
        let key = |seed: u8| {
            Value::Bytes(
                ed25519_dalek::SigningKey::from_bytes(&[seed; 32])
                    .verifying_key()
                    .to_bytes()
                    .to_vec(),
            )
        };
        let entry = |seed: u8, cap: wyrm_core::Perm, scope: &str, prefix: Option<&str>| {
            let mut e = vec![
                key(seed),
                Value::UInt(cap.code().into()),
                Value::Array(vec![Value::from(scope)]),
            ];
            e.extend(prefix.map(Value::from));
            Value::Array(e)
        };
        let reply = |free: Vec<Value>, prefix: Vec<Value>| {
            Value::Map(
                [
                    ("limited_keys".to_owned(), Value::Array(free)),
                    ("prefix_keys".to_owned(), Value::Array(prefix)),
                ]
                .into(),
            )
        };
        let (write, config) = (wyrm_core::Perm::Write, wyrm_core::Perm::Config);
        let down = "wy/s/downstream";
        let h = parse_hello(reply(
            vec![
                // the copy of the prefix entry, then the same key under another cap (no copy),
                // then another key
                entry(7, config, down, None),
                entry(7, write, down, None),
                entry(8, config, down, None),
            ],
            vec![entry(7, config, down, Some("flow:"))],
        ))
        .unwrap();
        let got: Vec<_> = h
            .limited_keys
            .iter()
            .map(|k| (k.key.to_bytes()[0], k.cap, k.subject.clone()))
            .collect();
        let (k7, k8) = (key(7), key(8));
        let (Value::Bytes(k7), Value::Bytes(k8)) = (&k7, &k8) else {
            panic!("bytes")
        };
        assert_eq!(
            got,
            [
                (k7[0], write, Subject::Any),
                (k8[0], config, Subject::Any),
                (k7[0], config, Subject::Prefix("flow:".to_owned())),
            ]
        );
        // a prefix entry without its copy is trusted all the same, bound
        let h = parse_hello(reply(vec![], vec![entry(7, config, down, Some("flow:"))])).unwrap();
        assert_eq!(h.limited_keys.len(), 1);
        assert_eq!(
            h.limited_keys[0].subject,
            Subject::Prefix("flow:".to_owned())
        );
        // no prefix, an empty one or one that is no text: refused
        for bad in [
            entry(7, config, down, None),
            entry(7, config, down, Some("")),
            Value::Array(vec![
                key(7),
                Value::UInt(config.code().into()),
                Value::Array(vec![Value::from(down)]),
                Value::UInt(1),
            ]),
        ] {
            assert!(parse_hello(reply(vec![], vec![bad])).is_err());
        }
    }

    /// `grants` `[[path, code], ...]` reach the link as typed grants; a bad
    /// code or shape is refused, a missing field means no grants.
    #[test]
    fn hello_carries_grants() {
        let grant = |p: &str, c: u64| Value::Array(vec![Value::from(p), Value::UInt(c)]);
        let reply = |g: Value| Value::Map([("grants".to_owned(), g)].into());
        let h = parse_hello(reply(Value::Array(vec![grant("wy/s/downstream/mock", 3)]))).unwrap();
        assert_eq!(
            h.grants,
            [("wy/s/downstream/mock".to_owned(), wyrm_core::Perm::Write)]
        );
        assert!(parse_hello(Value::Map(Default::default()))
            .unwrap()
            .grants
            .is_empty());
        assert!(parse_hello(reply(Value::Array(vec![grant("p", 200)]))).is_err());
        assert!(parse_hello(reply(Value::Array(vec![Value::from("p")]))).is_err());
        // a code is whole: `3.0` (a JSON writer's 3) is 3; `3.5`, `-1` and NaN
        // are no code, never a truncated or zero one
        let fgrant = |c: f64| Value::Array(vec![Value::from("p"), Value::Float(c)]);
        assert_eq!(
            parse_hello(reply(Value::Array(vec![fgrant(3.0)])))
                .unwrap()
                .grants,
            [("p".to_owned(), wyrm_core::Perm::Write)]
        );
        for c in [3.5, 2.9, -1.0, f64::NAN] {
            assert!(
                parse_hello(reply(Value::Array(vec![fgrant(c)]))).is_err(),
                "{c}"
            );
        }
    }

    /// A limited key's cap is a whole permission code: `2.5` was read as 2.
    #[test]
    fn hello_refuses_a_fractional_cap() {
        let key = Value::Bytes(
            ed25519_dalek::SigningKey::from_bytes(&[7; 32])
                .verifying_key()
                .to_bytes()
                .to_vec(),
        );
        let reply = |cap: Value| {
            Value::Map(
                [(
                    "limited_keys".to_owned(),
                    Value::Array(vec![Value::Array(vec![
                        key.clone(),
                        cap,
                        Value::Array(vec![Value::from("wy/s/downstream/mock")]),
                    ])]),
                )]
                .into(),
            )
        };
        let write = f64::from(wyrm_core::Perm::Write.code());
        assert!(parse_hello(reply(Value::Float(write))).is_ok());
        for cap in [write + 0.5, write - 0.5, -1.0, f64::NAN, f64::INFINITY] {
            assert!(parse_hello(reply(Value::Float(cap))).is_err(), "{cap}");
        }
    }
    #[test]
    fn endpoint_lists() {
        assert_eq!(
            split_endpoints(" tls/10.0.0.1:7448 ,tls/10.0.0.2:7448,").unwrap(),
            ["tls/10.0.0.1:7448", "tls/10.0.0.2:7448"]
        );
        assert_eq!(split_endpoints("tcp/127.0.0.1:7447").unwrap().len(), 1);
        assert!(split_endpoints(" , ").is_err());
        assert!(split_endpoints("tcp/a\"b:1").is_err());
    }
}
