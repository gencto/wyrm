//! The engine: flows as nodes under `wy/<site>/dataflows` (an SDK link rooted
//! there). Root actions `deploy {def}` / `validate {def}`; per flow
//! `start | stop | reload | remove`. `dataflows/<id>/~def` is read-only: a bare
//! `put` carries no verified caller, so deploying goes through the `deploy`
//! action only (ptok, `maxperm` cap, audit). A failed compile leaves the previous version
//! running and shows the error in `dataflows/<id>/~val` (spec 06).
//!
//! Hot swap: the old run stops (drains ≤ 1 s) and the new one starts with
//! the state of every node whose id and config hash did not change.
//! `invoke`/`set` sinks act with a token minted per flow, scoped by the
//! flow's `permissions.maxperm`. Links trust the flow key, so a deployer must
//! prove its own rights on every command target: `deploy {def, proofs}`
//! carries one token per target key, signed by a key the engine trusts
//! (admin or gateway), with the deployer's subject and at least
//! `max(maxperm, write)`; targets must be exact keys under `wy/<site>/downstream/`
//! or `wy/<site>/storage/` (ADR 0008, ADR 0017).
//!
//! Sites below (ADR 0075): a flow at `maxperm: config` may run actions of `sys` and
//! `downstream` of the sites below this broker ([`Below::sites`]), never on its own site. Its
//! token for such a target carries that site and `config`; the deployer's proof is a token of
//! that site at `config`, signed by a key of this site (admin or gateway), with the subject
//! `<sub>` or `<sub>@<this site>`. Before each such command the deployer must still hold
//! `config` there ([`Below::holds_config`]); a refusal is `permission_denied`, counted in
//! `~val.stats.commands.refused`, and the flow runs on. The broker below decides whether it
//! trusts the flow key at all (`allow_flow_config`).
//!
//! Live values (ADR 0038): `<id>/~act/watch` and `<id>/~act/ports` for a deployed flow;
//! `preview {def}` runs a draft in a sandbox whose sinks only report (`crate::preview`).
//!
//! Metrics (ADR 0045): `~val.stats` holds the counters of the current run
//! ([`runtime::FlowStats`]). A state change publishes `~val` at once, as before; between
//! state changes one engine-wide clock publishes a flow's `~val` again only when its
//! counters moved, at most once per [`FlowHost::set_stats_every`] (default 10 s).
//!
//! WASM nodes (iteration 8): `put_artifact {bytes}` stores a
//! `wyrm:flow/node` component under `<dir>/artifacts/<sha256>.wasm` and
//! returns `{artifact: <sha256>}`; a `~def` uses it as
//! `{type: "wasm", artifact: <sha256>}`. Deploy and validate load the
//! artifact and run its `init`, so a missing or broken component keeps the
//! running version. Hot load = `put_artifact` + `deploy`, no restart.

use crate::actions;
use crate::artifacts::Artifacts;
use crate::def::{self, FlowDef};
use crate::nodes::{Io, Ports};
use crate::progress::Progress;
use crate::runtime::{self, FlowStats, Running, StatsSnapshot};
use crate::store::{FlowStore, NodeStateRec, Op};
use crate::watch::{self as live, Probe, Watches};
use ed25519_dalek::SigningKey;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;
use tokio::sync::{mpsc, Mutex as AsyncMutex};
use tokio::task::JoinHandle;
use tracing::{info, warn};
use wyrm_client::{SigningTokens, WyrmClient};
use wyrm_core::meta::{ActionResult, Profile, TextOrCode};
use wyrm_core::ptok::Grant;
use wyrm_core::{ActionMeta, NodeMeta, Perm, Quality, Sample, Status, TypeCode, Value};
use wyrm_link_sdk::auth::Verifier;
use wyrm_link_sdk::{now_us, Args as _, Caller, Link, LinkCtx, LinkError, ReplySink, VerifyingKey};
use wyrm_state::Store;

/// State older than this is not restored (wiki: `state_ttl` 1 h).
const STATE_TTL_US: u64 = 3_600_000_000;
const STATE_RUNNING: u64 = 0;
const STATE_STOPPED: u64 = 1;
const STATE_ERROR: u64 = 2;
/// How often a flow's `~val` may carry new counters when the host sets nothing (ADR 0045):
/// `wyrmd` sets its `metrics_interval_ms`, whose default is the same 10 s.
const STATS_EVERY_MS: u64 = 10_000;

/// Why a [`FlowHost`] did not open. Every text is the text of the cause, as
/// it was while `open` returned a boxed error: `wyrmd` prints it at start.
#[derive(Debug, thiserror::Error)]
pub enum HostError {
    /// Another process (or a host of this one that is still closing) holds
    /// the store's `LOCK`: opening again a moment later may succeed. The
    /// source is `wyrm_state::StateError::InUse`.
    #[error("{0}")]
    InUse(#[source] wyrm_state::StateError),
    /// The store or its anchor: WAL tampered or corrupt, snapshot codec,
    /// anchor mismatch, I/O inside the store.
    #[error("{0}")]
    State(#[source] wyrm_state::StateError),
    /// The host's directory was not made, or `flow.key` was not written.
    #[error("{0}")]
    Io(#[from] std::io::Error),
    /// `flow.key` is there and is not 32 bytes of hex.
    #[error("flow.key: expected 32 bytes hex")]
    Key,
    /// No randomness for a new `flow.key`.
    #[error("{0}")]
    Random(#[from] wyrm_core::rand::NoRandomness),
}

impl From<wyrm_state::StateError> for HostError {
    fn from(e: wyrm_state::StateError) -> Self {
        match e {
            wyrm_state::StateError::InUse(_) => Self::InUse(e),
            e => Self::State(e),
        }
    }
}

/// What the broker that runs the engine says about the sites below it (ADR 0075): a flow may
/// run `config` actions there, and each one asks first whether its deployer still may.
pub trait Below: Send + Sync {
    /// The sites below this broker (its downstream sites and those they relay).
    fn sites(&self) -> Vec<String>;
    /// Whether `subject`, who deployed a flow with proofs that `signer` (a key of this site:
    /// an admin key or the gateway's) signed, still exists and still holds `config` on `key`
    /// (a full key of a site below). Asked before each config command the flow sends.
    fn holds_config(&self, subject: &str, signer: &VerifyingKey, key: &str) -> bool;
    /// The grants `subject` holds now, as keys of this site (what the gateway writes into a
    /// token's `auth`); `None` when the subject is gone. Asked before each deploy on a site
    /// below: the deployer still holds what the placed flow reads and commands ([`placed`]),
    /// by the rule of the deploy ([`auth_holds`]: a key or a pattern is covered as a whole).
    fn auth_now(&self, subject: &str, signer: &VerifyingKey) -> Option<Vec<Grant>>;
}

/// What survives broker reloads: the store and the flow signing key.
pub struct FlowHost {
    site: String,
    store: Mutex<Store<FlowStore>>,
    signer: SigningKey,
    artifacts: Artifacts,
    /// The period of the counters' publication in `~val.stats`, in ms (ADR 0045).
    stats_every_ms: AtomicU64,
    /// The broker's answers about the sites below ([`FlowHost::set_below`]); none: no flow
    /// reaches below this site.
    below: std::sync::RwLock<Option<Arc<dyn Below>>>,
    /// The deployed flows with config targets on sites below (ADR 0075): while there is one,
    /// the broker publishes the flow key for the sites below ([`FlowHost::config_key`]).
    config_flows: Mutex<std::collections::BTreeSet<String>>,
}

impl FlowHost {
    /// Store under `dir/state`, signing key in `dir/flow.key` (0600), WASM
    /// artifacts under `dir/artifacts`.
    pub fn open(dir: &Path, hmac_key: &[u8], site: &str) -> Result<Arc<Self>, HostError> {
        Self::open_anchored(dir, hmac_key, site, None)
    }

    /// [`open`](Self::open) with the store's WAL head kept in `anchor`
    /// (another medium; see `wyrm_state::Store::with_anchor`); `init`
    /// creates the anchor from the current head.
    pub fn open_anchored(
        dir: &Path,
        hmac_key: &[u8],
        site: &str,
        anchor: Option<(&Path, bool)>,
    ) -> Result<Arc<Self>, HostError> {
        std::fs::create_dir_all(dir)?;
        let mut store = Store::<FlowStore>::open(dir.join("state"), hmac_key)?;
        match anchor {
            Some((a, true)) => store = store.init_anchor(a)?,
            Some((a, false)) => store = store.with_anchor(a)?,
            None => {}
        }
        let key_path = dir.join("flow.key");
        let seed: [u8; 32] = match std::fs::read_to_string(&key_path) {
            Ok(t) => wyrm_core::hex::decode_array::<32>(t.trim()).ok_or(HostError::Key)?,
            Err(_) => {
                let mut s = [0u8; 32];
                wyrm_core::rand::fill(&mut s)?;
                write_private(&key_path, &wyrm_core::hex::encode(s))?;
                s
            }
        };
        Ok(Arc::new(Self {
            site: site.to_owned(),
            store: Mutex::new(store),
            signer: SigningKey::from_bytes(&seed),
            artifacts: Artifacts::new(dir.join("artifacts")),
            stats_every_ms: AtomicU64::new(STATS_EVERY_MS),
            below: std::sync::RwLock::new(None),
            config_flows: Mutex::new(std::collections::BTreeSet::new()),
        }))
    }

    /// Tell the engine about the sites below this broker (ADR 0075). Set before the engine
    /// starts: a stored flow with config targets compiles against these sites.
    pub fn set_below(&self, below: Arc<dyn Below>) {
        *self.below.write().unwrap_or_else(|p| p.into_inner()) = Some(below);
    }

    fn below(&self) -> Option<Arc<dyn Below>> {
        self.below.read().unwrap_or_else(|p| p.into_inner()).clone()
    }

    /// The sites below this broker, as [`Below::sites`] says; none without it.
    fn below_sites(&self) -> Vec<String> {
        self.below().map(|b| b.sites()).unwrap_or_default()
    }

    /// The flow key while a deployed flow has config targets on sites below (ADR 0075 §2):
    /// the key the broker publishes for them in `sys/signing_keys` (`flow_config`). `None`
    /// when no flow uses it, so no key is published that nothing uses.
    pub fn config_key(&self) -> Option<VerifyingKey> {
        let any = !self
            .config_flows
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .is_empty();
        any.then(|| self.verifying_key())
    }

    /// Whether flow `id` has config targets on sites below: kept for [`Self::config_key`].
    fn mark_config_flow(&self, id: &str, on: bool) {
        let mut set = self.config_flows.lock().unwrap_or_else(|p| p.into_inner());
        if on {
            set.insert(id.to_owned());
        } else {
            set.remove(id);
        }
    }

    /// A flow's `~val` carries new counters at most once per `every` (ADR 0045; default
    /// 10 s, at least 10 ms). Read when an engine starts: `wyrmd` sets its metrics interval
    /// (not below 5 s) before the first one; a state change is published at once anyway.
    pub fn set_stats_every(&self, every: Duration) {
        let ms = u64::try_from(every.as_millis()).unwrap_or(u64::MAX).max(10);
        self.stats_every_ms.store(ms, Ordering::Relaxed);
    }

    fn stats_every(&self) -> Duration {
        Duration::from_millis(self.stats_every_ms.load(Ordering::Relaxed))
    }

    /// Links must trust this key so flow commands pass their `ptok` check.
    pub fn verifying_key(&self) -> VerifyingKey {
        self.signer.verifying_key()
    }

    /// WASM flow-node components by SHA-256.
    pub fn artifacts(&self) -> &Artifacts {
        &self.artifacts
    }

    fn store(&self) -> std::sync::MutexGuard<'_, Store<FlowStore>> {
        self.store.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn apply(&self, op: Op) -> Result<(), LinkError> {
        self.store()
            .apply(op)
            .map(|_| ())
            .map_err(|e| LinkError::internal(e.to_string()))
    }
}

fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(path)?.write_all(text.as_bytes())
}

struct FlowRt {
    def: FlowDef,
    ports: BTreeMap<String, Ports>,
    run: Option<Running>,
    error: Option<String>,
    stopped: bool,
    since: u64,
    supervisor: Option<JoinHandle<()>>,
    /// Live values for `watch`/`ports` (ADR 0038): one per deployed version, kept across runs.
    probe: Arc<Probe>,
    /// The counters of `~val.stats` (ADR 0045): new at each deploy, `start` and `reload`,
    /// kept across a restart after a panic.
    stats: Arc<FlowStats>,
    /// The counters the last `~val` carried: the clock publishes only when they moved.
    shown: Mutex<Option<StatsSnapshot>>,
    /// The error of a draft that did not compile while this version runs: shown in `~val`
    /// (state `error`) until the next state change (deploy, start, stop, reload, restart).
    refused: Option<String>,
    /// The steps of each pipeline's last run (ADR 0076): new at each deploy, `start` and
    /// `reload`, kept across a stop and a restart after a panic.
    progress: Arc<Progress>,
    /// The task that publishes `progress` at `<id>/progress/<pipeline>`.
    publisher: Option<JoinHandle<()>>,
}

impl FlowRt {
    /// The counters moved since the last `~val` carried them.
    fn stats_moved(&self) -> bool {
        let now = self.stats.snapshot();
        *self.shown.lock().unwrap_or_else(|p| p.into_inner()) != Some(now)
    }
}

/// `~val.stats` (spec 06 0.2.31): the counters of the current run and the size of the
/// compiled flow (custom blocks expanded).
fn stats_value(def: &FlowDef, s: &StatsSnapshot) -> Value {
    let u = Value::UInt;
    let mut m = BTreeMap::from([
        ("nodes".to_owned(), u(def.nodes.len() as u64)),
        ("edges".to_owned(), u(def.edges.len() as u64)),
        ("samples_in".to_owned(), u(s.samples_in)),
        ("samples_out".to_owned(), u(s.samples_out)),
        ("dropped".to_owned(), u(s.dropped)),
        ("restarts".to_owned(), u(s.restarts)),
        (
            "commands".to_owned(),
            Value::Map(BTreeMap::from([
                ("sent".to_owned(), u(s.commands_sent)),
                ("ok".to_owned(), u(s.commands_ok)),
                ("error".to_owned(), u(s.commands_error)),
                ("refused".to_owned(), u(s.commands_refused)),
            ])),
        ),
        ("rows_refused".to_owned(), u(s.rows_refused)),
    ]);
    if s.last_sample_t > 0 {
        m.insert("last_sample_t".into(), u(s.last_sample_t));
    }
    Value::Map(m)
}

struct State {
    ctx: LinkCtx,
    host: Arc<FlowHost>,
    flows: BTreeMap<String, FlowRt>,
    /// The open watches of the site, for their caps.
    watches: Arc<Watches>,
    /// The running previews of drafts (ADR 0038 §5), for their caps.
    previews: Arc<Watches>,
    /// The tasks of previews, watches and `ports` answers: a stop ends and awaits them.
    streams: Vec<JoinHandle<()>>,
    /// The clock that publishes moved counters (ADR 0045): a stop cuts it first.
    stats_clock: Option<JoinHandle<()>>,
}

type Shared = Arc<AsyncMutex<State>>;

fn type_code(name: &str) -> TypeCode {
    TypeCode::from_name(name).unwrap_or(TypeCode::Dynamic)
}

/// `publish.meta` → node meta (`is`, `type`, `unit`, `attr`).
fn publish_meta(meta: crate::nodes::PublishMeta) -> NodeMeta {
    // the leaf's own `type` and `is` stay unless the meta names its own
    let mut m = NodeMeta::leaf(TypeCode::Dynamic);
    if let Some(t) = meta.ty {
        m.ty = Some(type_code(&t));
    }
    if let Some(is) = meta.is {
        m.is = Some(Profile::Name(is));
    }
    if let Some(u) = meta.unit {
        m.unit = Some(TextOrCode::Text(u));
    }
    if let Some(attr) = meta.attr {
        m.attr = Some(attr);
    }
    m
}

impl State {
    /// Tokens of a flow cover only the keys its command sinks declare, each at its own level
    /// ([`target_level`]): `write` on the flow's own site, `config` on a site below (ADR 0075).
    /// A token for a site below carries that site (claim `site`) and the subject
    /// `flow:<id>@<site of the flow>`.
    fn client_for(&self, def: &FlowDef) -> WyrmClient {
        let site = &self.host.site;
        let mut by_site: BTreeMap<String, Vec<Grant>> = BTreeMap::new();
        for k in targets(def, site) {
            let p = target_level(&k, site).min(def.maxperm);
            let on = site_of(&k).unwrap_or(site).to_owned();
            by_site.entry(on).or_default().push(Grant { k, p });
        }
        let mut sites = BTreeMap::new();
        for (on, grants) in by_site {
            let (sub, max) = if on == *site {
                (format!("flow:{}", def.id), def.maxperm.min(Perm::Write))
            } else {
                (format!("flow:{}@{site}", def.id), def.maxperm)
            };
            let tokens = SigningTokens::new(self.host.signer.clone(), on.clone())
                .subject(sub)
                .max(max)
                .grants(grants);
            sites.insert(on, tokens);
        }
        WyrmClient::new(self.ctx.client().clone()).with_tokens(Arc::new(FlowTokens(sites)))
    }

    /// The [`CommandGuard`](crate::nodes::CommandGuard) of a flow with config targets on sites
    /// below (ADR 0075 §5): before each command there, its deployer (subject and the key that
    /// signed its proofs, as kept with the definition) must still exist and hold `config` on
    /// the target, by the broker's answer ([`Below::holds_config`]), and the site must still be
    /// below this broker. A refusal is counted in `stats.commands.refused`; the flow runs on.
    /// Commands on the flow's own site pass (the 2026-10-21 rule: no re-check for `write`).
    fn guard_for(
        &self,
        def: &FlowDef,
        stats: &Arc<FlowStats>,
    ) -> Option<crate::nodes::CommandGuard> {
        if def.maxperm < Perm::Config {
            return None;
        }
        let (by, key) = {
            let store = self.host.store();
            let state = store.state();
            (
                state.deployers.get(&def.id).cloned(),
                state.deployer_keys.get(&def.id).cloned(),
            )
        };
        let key = key
            .and_then(|h| wyrm_core::hex::decode_array::<32>(&h))
            .and_then(|b| VerifyingKey::from_bytes(&b).ok());
        let (host, site, stats) = (self.host.clone(), self.host.site.clone(), stats.clone());
        // what the flows it places below read and command, by the deploy target: its deployer
        // must still hold that as well
        let mut inside: BTreeMap<String, Vec<(String, Perm)>> = BTreeMap::new();
        for p in placed(def, &site).unwrap_or_default() {
            inside
                .entry(p.target.clone())
                .or_default()
                .extend(p.needs());
        }
        Some(Arc::new(move |target: &str| {
            let Some(d) = site_of(target) else {
                return true;
            };
            if d == site {
                return true;
            }
            let ok = match (host.below(), &by, &key) {
                (Some(below), Some(by), Some(key)) => {
                    below.sites().iter().any(|s| s == d)
                        && below.holds_config(by, key, target)
                        && inside.get(target).is_none_or(|needs| {
                            below.auth_now(by, key).is_some_and(|auth| {
                                needs
                                    .iter()
                                    .all(|(k, level)| auth_holds(&auth, k, *level, &site))
                            })
                        })
                }
                _ => false,
            };
            if !ok {
                stats.commands_refused.fetch_add(1, Ordering::Relaxed);
                tracing::debug!(%target, "flow config command refused: its deployer no longer holds config there");
            }
            ok
        }))
    }

    async fn publish_val(&self, id: &str) {
        let Some(f) = self.flows.get(id) else { return };
        let error = f.error.as_ref().or(f.refused.as_ref());
        let state = if error.is_some() {
            STATE_ERROR
        } else if f.stopped || !f.def.enabled {
            STATE_STOPPED
        } else {
            STATE_RUNNING
        };
        let mut m = BTreeMap::new();
        m.insert("state".into(), Value::UInt(state));
        if let Some(e) = error {
            m.insert("error".into(), Value::Str(e.clone()));
        }
        m.insert("version".into(), Value::UInt(f.def.version));
        m.insert("since".into(), Value::UInt(f.since));
        if let Some(by) = self.host.store().state().deployers.get(id) {
            m.insert("deployed_by".into(), Value::Str(by.clone()));
        }
        let stats = f.stats.snapshot();
        m.insert("stats".into(), stats_value(&f.def, &stats));
        *f.shown.lock().unwrap_or_else(|p| p.into_inner()) = Some(stats);
        let s = Sample {
            v: Value::Map(m),
            q: Quality::Good,
            t: now_us(),
        };
        if let Ok(p) = wyrm_core::codec::to_vec(&s) {
            let _ = self.ctx.client().put(self.ctx.key(id, "~val"), p).await;
        }
    }

    async fn declare(&self, id: &str) -> Result<(), LinkError> {
        let f = &self.flows[id];
        let mut meta = NodeMeta::folder()
            .is("wy:flow")
            .attr("version", f.def.version);
        if let Some(d) = &f.def.description {
            meta = meta.display(d.clone());
        }
        self.ctx.declare_node(id, meta).await?;
        for a in RunAction::NAMES {
            self.ctx
                .declare_action(id, a, ActionMeta::new().level(Perm::Config))
                .await?;
        }
        self.ctx
            .declare_action(
                id,
                "history",
                ActionMeta::new()
                    .result(ActionResult::Type(TypeCode::Array))
                    .level(Perm::Read),
            )
            .await?;
        self.ctx
            .declare_action(
                id,
                "rollback",
                actions::Rollback::action().level(Perm::Config),
            )
            .await?;
        // live values of the deployed version (ADR 0038 §3, §4)
        self.ctx
            .declare_action(
                id,
                "watch",
                actions::Live::action()
                    .display("Watch")
                    .result(ActionResult::Stream)
                    .stream(true)
                    .timeout_ms(live::TIMEOUT_MS)
                    .level(Perm::Read),
            )
            .await?;
        self.ctx
            .declare_action(
                id,
                "ports",
                actions::Ports::action()
                    .display("Ports")
                    .result(ActionResult::Type(TypeCode::Map))
                    .level(Perm::Read),
            )
            .await?;
        // a run of one command block, asked for by a person or a tool (ADR 0040 §2)
        self.ctx
            .declare_action(
                id,
                "trigger",
                actions::Trigger::action()
                    .display("Trigger")
                    .level(Perm::Write),
            )
            .await?;
        let nodes = format!("{id}/nodes");
        if self.ctx.meta(&nodes).is_none() {
            self.ctx.declare_node(&nodes, NodeMeta::folder()).await?;
        }
        // Publish nodes: keep the ones still defined, remove the others.
        let wanted: BTreeMap<String, crate::nodes::PublishMeta> =
            f.def.publishes().map(|(_, p)| (p.node, p.meta)).collect();
        let existing = self
            .ctx
            .meta(&nodes)
            .and_then(|m| m.children)
            .unwrap_or_default();
        for name in existing {
            if !wanted.contains_key(&name) {
                self.ctx.remove_node(&format!("{nodes}/{name}")).await?;
            }
        }
        for (name, meta) in wanted {
            self.ctx
                .declare_node(&format!("{nodes}/{name}"), publish_meta(meta))
                .await?;
        }
        self.declare_progress(id).await?;
        let raw = wyrm_core::codec::value_to_vec(&f.def.raw);
        self.ctx.set_doc(id, "~def", Some(raw))?;
        Ok(())
    }

    /// The nodes `<id>/progress/<pipeline>` (ADR 0076): one per pipeline of the definition, the
    /// others removed; no `progress` folder when it has none.
    async fn declare_progress(&self, id: &str) -> Result<(), LinkError> {
        let f = &self.flows[id];
        let pipelines = Progress::pipelines(&f.def);
        let folder = format!("{id}/progress");
        let existing = self.ctx.meta(&folder);
        if pipelines.is_empty() {
            if existing.is_some() {
                self.ctx.remove_node(&folder).await?;
            }
            return Ok(());
        }
        let existing = match existing {
            Some(m) => m.children.unwrap_or_default(),
            None => {
                self.ctx.declare_node(&folder, NodeMeta::folder()).await?;
                Vec::new()
            }
        };
        for name in existing {
            if !pipelines.contains(&name) {
                self.ctx.remove_node(&format!("{folder}/{name}")).await?;
            }
        }
        for p in pipelines {
            let meta = NodeMeta::leaf(TypeCode::Map).display(format!("Progress {p}"));
            self.ctx
                .declare_node(&format!("{folder}/{p}"), meta)
                .await?;
        }
        Ok(())
    }

    /// The states of `id` in the store that a start may still use: none older than
    /// [`STATE_TTL_US`], but the table a `table` variable of `def` owns, which has no age
    /// (ADR 0077 §1: it is data, not a run's memory).
    fn restored(&self, id: &str, def: &FlowDef) -> BTreeMap<String, (u32, Value)> {
        let now = now_us();
        let owned = |node: &str| {
            def.nodes
                .get(node)
                .is_some_and(|n| n.ty == crate::edits::TABLE)
        };
        self.host
            .store()
            .state()
            .states
            .get(id)
            .map(|recs| {
                recs.iter()
                    .filter(|r| owned(&r.node) || now.saturating_sub(r.t) < STATE_TTL_US)
                    .filter_map(|r| {
                        wyrm_core::codec::from_slice::<Value>(&r.cbor)
                            .ok()
                            .map(|v| (r.node.clone(), (r.hash, v)))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Write the states of `id` that differ from what the store holds, each node alone
    /// (ADR 0077 amendment 2026-12-21). `states` is the run's whole map: it started with
    /// what the run restored, so a node it lacks has no state any more and its record goes.
    /// A record is written again when its state or config changed, or when it is older
    /// than a quarter of the age limit; the table of a `table` variable has no age limit
    /// and is written only when it changed. Nothing differs: nothing is written.
    fn persist_states(&self, id: &str, states: &BTreeMap<String, (u32, Value)>) {
        let t = now_us();
        let ageless = |node: &str| {
            self.flows.get(id).is_some_and(|f| {
                f.def
                    .nodes
                    .get(node)
                    .is_some_and(|n| n.ty == crate::edits::TABLE)
            })
        };
        let (put, gone) = {
            let store = self.host.store();
            let st = store.state();
            let held = st.states.get(id).map(Vec::as_slice).unwrap_or_default();
            let put: Vec<NodeStateRec> = states
                .iter()
                .filter_map(|(node, (hash, v))| {
                    let cbor = wyrm_core::codec::value_to_vec(v);
                    let same = held.iter().any(|h| {
                        h.node == *node
                            && h.hash == *hash
                            && h.cbor == cbor
                            && (ageless(node) || t.saturating_sub(h.t) < STATE_TTL_US / 4)
                    });
                    (!same).then(|| NodeStateRec {
                        node: node.clone(),
                        hash: *hash,
                        t,
                        cbor,
                    })
                })
                .collect();
            let gone: Vec<String> = held
                .iter()
                .filter(|h| !states.contains_key(&h.node))
                .map(|h| h.node.clone())
                .collect();
            (put, gone)
        };
        if put.is_empty() && gone.is_empty() {
            return;
        }
        if let Err(e) = self.host.apply(Op::PutNodeStates {
            id: id.to_owned(),
            put,
            gone,
        }) {
            warn!(flow = %id, "state flush: {e}");
        }
    }

    /// Start the task that publishes the progress of `id` (its nodes declared), in place of none.
    fn publish_progress(&mut self, id: &str) {
        let Some(f) = self.flows.get_mut(id) else {
            return;
        };
        let (ctx, flow) = (self.ctx.clone(), id.to_owned());
        f.publisher = Some(tokio::spawn(crate::progress::publish(
            f.progress.clone(),
            move |pipeline, v| {
                let (ctx, path) = (ctx.clone(), format!("{flow}/progress/{pipeline}"));
                async move {
                    if let Err(e) = ctx.update(&path, v, Quality::Good, now_us()).await {
                        tracing::debug!(%path, "progress: {e}");
                    }
                }
            },
        )));
    }

    /// End the task that publishes the progress of `id`: when it returns, it puts nothing more.
    async fn end_publisher(&mut self, id: &str) {
        let Some(t) = self.flows.get_mut(id).and_then(|f| f.publisher.take()) else {
            return;
        };
        t.abort();
        if let Err(e) = t.await {
            if e.is_panic() {
                warn!(flow = %id, "progress publisher panicked");
            }
        }
    }

    /// A new progress of `id` (a `start`, a `reload`): every step pending, published at once.
    async fn renew_progress(&mut self, id: &str) {
        self.end_publisher(id).await;
        let Some(f) = self.flows.get_mut(id) else {
            return;
        };
        f.progress = Progress::new(&f.def);
        self.publish_progress(id);
    }

    /// Stop the current run (state saved), if any.
    async fn halt(&mut self, id: &str) -> BTreeMap<String, (u32, Value)> {
        let Some(f) = self.flows.get_mut(id) else {
            return BTreeMap::new();
        };
        if let Some(s) = f.supervisor.take() {
            // An aborted task is dropped later by the runtime, and the supervisor holds the
            // engine's state (its store): wait until it is gone. Safe under the state lock:
            // the supervisor waits only on that lock, its clock or its back-off.
            s.abort();
            let _ = s.await;
        }
        let Some(run) = f.run.take() else {
            return BTreeMap::new();
        };
        let states = run.stop().await;
        tokio::time::sleep(Duration::from_millis(20)).await;
        let states = states.lock().unwrap_or_else(|p| p.into_inner()).clone();
        self.persist_states(id, &states);
        states
    }

    /// Start `id` with `restored` states (if enabled and not stopped).
    fn launch(&mut self, id: &str, restored: BTreeMap<String, (u32, Value)>, shared: &Shared) {
        let Some(f) = self.flows.get(id) else { return };
        if f.stopped || !f.def.enabled || f.error.is_some() {
            return;
        }
        let client = self.client_for(&f.def);
        let guard = self.guard_for(&f.def, &f.stats);
        let (ctx, site, flow) = (self.ctx.clone(), self.host.site.clone(), id.to_owned());
        let (ptx, prx) = mpsc::unbounded_channel();
        let run = runtime::start(
            &f.def,
            &f.ports,
            &restored,
            Arc::new(move |_node, inject| Io {
                client: client.clone(),
                ctx: ctx.clone(),
                site: site.clone(),
                flow: flow.clone(),
                guard: guard.clone(),
                inject,
            }),
            ptx,
            Some(&self.host.artifacts),
            f.probe.clone(),
            &crate::nodes::Mode::Live,
            f.stats.clone(),
            f.progress.clone(),
        );
        let flush = f.def.policy.state_flush;
        let backoff = f.def.policy.backoff_max.min(Duration::from_secs(5));
        // `id` was found at the start, and `&mut self` keeps anyone from removing it
        let Some(f) = self.flows.get_mut(id) else {
            // dropping `run` aborts its node tasks (`impl Drop for Running`)
            tracing::error!(flow = id, "removed while it started: its run is stopped");
            return;
        };
        match run {
            Ok(r) => {
                f.run = Some(r);
                f.supervisor = Some(tokio::spawn(supervise(
                    shared.clone(),
                    id.to_owned(),
                    prx,
                    flush,
                    backoff,
                )));
            }
            Err(e) => f.error = Some(e.to_string()),
        }
    }

    /// Compile and (re)deploy. A compile error keeps the running version.
    /// `persist`: the deployer, kept with the definition; `None` for a stored flow started
    /// again.
    async fn deploy(
        &mut self,
        raw: Value,
        persist: Option<Deployer>,
        shared: &Shared,
    ) -> Result<(), LinkError> {
        let (by, key) = match &persist {
            Some(d) => (
                d.by.clone(),
                d.key.map(|k| wyrm_core::hex::encode(k.to_bytes())),
            ),
            None => (None, None),
        };
        let persist = persist.is_some();
        let (def, ports) = match compile(
            &raw,
            &self.host.artifacts,
            &self.host.site,
            &self.host.below_sites(),
        ) {
            Ok(x) => x,
            Err(e) => {
                // Show the error on the flow if it exists; old version keeps running.
                if let Some(id) = def::Head::of(&raw).id {
                    if let Some(f) = self.flows.get_mut(&id) {
                        // still running: keep `run`; the error describes the draft and stays
                        // in every `~val` (the counters' too) until the next state change
                        f.refused = Some(e.to_string());
                        self.publish_val(&id).await;
                    }
                }
                return Err(LinkError::invalid_parameter(e.to_string()));
            }
        };
        let id = def.id.clone();
        if let Some(old) = self.flows.get(&id) {
            if def.version <= old.def.version && persist {
                return Err(LinkError::invalid_parameter(format!(
                    "version: {} ≤ current {}",
                    def.version, old.def.version
                )));
            }
        }
        if persist {
            let cbor = wyrm_core::codec::to_vec(&def.raw)
                .map_err(|e| LinkError::internal(e.to_string()))?;
            self.host.apply(Op::PutDef {
                id: id.clone(),
                cbor,
                by,
                key,
            })?;
        }
        self.host.mark_config_flow(&id, def.maxperm >= Perm::Config);
        // Hot swap: keep state of unchanged nodes (same id and config hash).
        let mut states = self.halt(&id).await;
        if states.is_empty() {
            states = self.restored(&id, &def);
        }
        states.retain(|node, (hash, _)| def.nodes.get(node).is_some_and(|n| n.hash == *hash));
        let stopped = self
            .host
            .store()
            .state()
            .stopped
            .get(&id)
            .copied()
            .unwrap_or(false);
        // the watches of the old version end: their nodes and ports may be other ones now
        if let Some(old) = self.flows.get(&id) {
            old.probe.end(live::End::Redeployed(def.version));
        }
        // the old version's progress is no more published: the new one starts idle (ADR 0076)
        self.end_publisher(&id).await;
        let progress = Progress::new(&def);
        let probe = Probe::new(&def);
        self.flows.insert(
            id.clone(),
            FlowRt {
                def,
                ports,
                run: None,
                error: None,
                stopped,
                since: now_us(),
                supervisor: None,
                probe,
                stats: Arc::new(FlowStats::default()),
                shown: Mutex::new(None),
                refused: None,
                progress,
                publisher: None,
            },
        );
        self.declare(&id).await?;
        self.publish_progress(&id);
        self.launch(&id, states, shared);
        self.publish_val(&id).await;
        info!(flow = %id, version = self.flows[&id].def.version, "flow deployed");
        Ok(())
    }
}

/// [`def::compile`] plus the checks that need the host: every `wasm` node's
/// artifact loads and its `init` succeeds, every source reads this site's
/// `downstream`, `dataflows` or `storage`, or those or `sys` of a site `below` this broker, and
/// every target on another site is an action or a set on a site `below` (ADR 0075).
fn compile(
    raw: &Value,
    artifacts: &Artifacts,
    site: &str,
    below: &[String],
) -> def::Result<(FlowDef, BTreeMap<String, Ports>)> {
    let (d, p) = def::compile(raw)?;
    check_sources(&d, site, below)?;
    check_below(&d, site, below)?;
    for (id, n) in d.nodes.iter().filter(|(_, n)| n.ty == "wasm") {
        crate::nodes::WasmCfg::parse(&n.cfg)
            .and_then(|w| w.check(artifacts))
            .map_err(|error| def::DefError::Wasm {
                node: id.clone(),
                error,
            })?;
    }
    Ok((d, p))
}

/// Per run: periodic state flush; on a node panic mark the flow `error`,
/// wait, then restart from the saved state.
async fn supervise(
    shared: Shared,
    id: String,
    mut panics: mpsc::UnboundedReceiver<String>,
    flush: Duration,
    backoff: Duration,
) {
    let mut iv = tokio::time::interval(flush);
    iv.tick().await;
    loop {
        tokio::select! {
            _ = iv.tick() => {
                let st = shared.lock().await;
                if let Some(run) = st.flows.get(&id).and_then(|f| f.run.as_ref()) {
                    run.flush();
                    let states = run.states.clone();
                    drop(st);
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    let snapshot = states.lock().unwrap_or_else(|p| p.into_inner()).clone();
                    shared.lock().await.persist_states(&id, &snapshot);
                }
            }
            why = panics.recv() => {
                let Some(why) = why else { return };
                warn!(flow = %id, "flow error: {why}");
                {
                    let mut st = shared.lock().await;
                    if let Some(f) = st.flows.get_mut(&id) {
                        // This task stays the flow's supervisor through its back-off: a stop,
                        // start or deploy meanwhile ends it (`halt`), so it never outlives the
                        // engine (holding its store) nor starts a second run. `launch` below
                        // puts the next run's supervisor in its place.
                        if let Some(run) = f.run.take() {
                            let states = run.stop().await;
                            let snap = states.lock().unwrap_or_else(|p| p.into_inner()).clone();
                            st.persist_states(&id, &snap);
                        }
                    }
                    if let Some(f) = st.flows.get_mut(&id) {
                        f.error = Some(why);
                    }
                    st.publish_val(&id).await;
                }
                tokio::time::sleep(backoff).await;
                let mut st = shared.lock().await;
                let restored = match st.flows.get(&id) {
                    Some(f) => st.restored(&id, &f.def),
                    None => BTreeMap::new(),
                };
                if let Some(f) = st.flows.get_mut(&id) {
                    f.error = None;
                    f.since = now_us();
                    f.refused = None;
                    // the same counters go on: this run is a restart, not a start
                    f.stats.restarts.fetch_add(1, Ordering::Relaxed);
                }
                st.launch(&id, restored, &shared);
                st.publish_val(&id).await;
                return;
            }
        }
    }
}

/// Publish the `~val` of every flow whose counters moved since its last `~val`, once per
/// `every` (ADR 0045). An idle or stopped flow publishes nothing; a state change has
/// already published at once (and so set what was shown).
async fn stats_clock(shared: Weak<AsyncMutex<State>>, every: Duration) {
    let mut iv = tokio::time::interval(every);
    iv.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    iv.tick().await;
    loop {
        iv.tick().await;
        let Some(shared) = shared.upgrade() else {
            return;
        };
        let st = shared.lock().await;
        let moved: Vec<String> = st
            .flows
            .iter()
            .filter(|(_, f)| f.stats_moved())
            .map(|(id, _)| id.clone())
            .collect();
        for id in moved {
            st.publish_val(&id).await;
        }
    }
}

/// Full keys of every `invoke`/`set` target of `def`.
/// Full keys of a definition's command targets (`…/~act/<a>`, `…/~set`),
/// for which a deployer sends `proofs`.
pub fn command_targets(raw: &Value, site: &str) -> Result<Vec<String>, def::DefError> {
    let def = def::parse(raw)?;
    Ok(targets(&def, site))
}

/// What a definition is and reaches, counted from the definition as it runs: custom blocks,
/// repeats and `each` copies inlined. One reading for everyone who decides by it: `validate`,
/// and the gateway that signs a deploy (ADR 0049, amendment 2026-12-23).
#[derive(Debug, Clone, PartialEq)]
pub struct Reach {
    pub id: String,
    pub version: u64,
    /// The blocks the author placed (an instance is one).
    pub blocks: u64,
    /// Each command target once, with the level its deployer proves ([`target_level`]).
    pub targets: BTreeMap<String, Perm>,
    /// Every key expression it reads: static keys, the scopes of keys that come from a port,
    /// and `<key>/*` where a node lists children.
    pub sources: std::collections::BTreeSet<String>,
}

/// The [`Reach`] of `raw` on `site`.
pub fn reach(raw: &Value, site: &str) -> Result<Reach, def::DefError> {
    Ok(reach_of(&def::parse(raw)?, site))
}

fn reach_of(def: &FlowDef, site: &str) -> Reach {
    let mut sources = std::collections::BTreeSet::new();
    for r in crate::scope::reads(def) {
        let full = crate::scope::full_key(site, &r.key);
        if r.children {
            let below = crate::scope::children_of(&full).unwrap_or_else(|| format!("{full}/*"));
            sources.insert(below);
        }
        sources.insert(full);
    }
    Reach {
        id: def.id.clone(),
        version: def.version,
        blocks: crate::decode::blocks_of(&def.raw),
        targets: targets(def, site)
            .into_iter()
            .map(|t| {
                let level = target_level(&t, site);
                (t, level)
            })
            .collect(),
        sources,
    }
}

/// The engine reads through the broker's own session, which no ACL sees: a `subscribe` or
/// `liveliness` source may name only keys under this site's `downstream/`, `dataflows/` or
/// `storage/`, never `sys/`, `pub/`, `upstream/` or another site (security review FLOW-1: a
/// `config` user on `dataflows/**` read the audit stream and `sys/**` through a flow). On a
/// site in `below` it may name those three sections and `sys` (ADR 0075, amendment 2026-12-23:
/// the broker reads them by its peer rules, and the deployer proves that it may,
/// [`reads_sources_of`]). Checked at deploy, at validate and when a stored flow starts again.
fn check_sources(def: &FlowDef, site: &str, below: &[String]) -> def::Result<()> {
    for r in crate::scope::reads(def) {
        let full = crate::scope::full_key(site, &r.key);
        if let Some((d, _)) = crate::scope::place(&full) {
            if d != site && crate::scope::readable(site, &full) && !below.iter().any(|b| b == d) {
                return Err(def::DefError::SourceNotBelow {
                    node: r.node,
                    param: r.param,
                    full,
                });
            }
        }
        if r.scope {
            // a scope is a key expression inside the same sections (ADR 0040 §1)
            if let Err(error) = crate::scope::Scope::new(site, &r.key) {
                return Err(def::DefError::Scope {
                    node: r.node,
                    param: r.param,
                    error,
                });
            }
            continue;
        }
        if !crate::scope::readable(site, &full) {
            return Err(def::DefError::SourceOutside {
                node: r.node,
                param: r.param,
                site: site.to_owned(),
                full,
            });
        }
    }
    Ok(())
}

/// The site of a full key `wy/<site>/…`.
fn site_of(full: &str) -> Option<&str> {
    full.strip_prefix("wy/")?.split('/').next()
}

/// The level a flow's token carries for a command target, and so the level its deployer
/// proves and a trigger's caller holds (ADR 0075): `config` for a command on a site below,
/// `write` on the flow's own site, whatever the flow's `maxperm`.
fn target_level(full: &str, site: &str) -> Perm {
    if site_of(full) == Some(site) {
        Perm::Write
    } else {
        Perm::Config
    }
}

wyrm_core::name_enum! {
    /// The sections of a site below where a flow may run actions (ADR 0075; `storage` and
    /// `dataflows` since the amendment of 2026-12-21).
    enum SectionBelow as "section below" without codec {
        Sys => "sys",
        Downstream => "downstream",
        Storage => "storage",
        Dataflows => "dataflows",
    }
}

wyrm_core::name_enum! {
    /// The actions every deployed flow has that run or end it as it is. Not the set a flow
    /// from above may run ([`FlowActionBelow`], a rule of ADR 0075): the two only happen to
    /// hold the same names today.
    enum RunAction as "flow action" without codec {
        Start => "start",
        Stop => "stop",
        Reload => "reload",
        Remove => "remove",
    }
}

wyrm_core::name_enum! {
    /// The actions of a flow of a site below that a flow from above may run (ADR 0075,
    /// amendment 2026-12-21): never `rollback`, `trigger` or the library's. A trigger needs
    /// the caller's own `auth`, which a flow has not. The one root action is `deploy`
    /// ([`DEPLOY`], amendment 2026-12-23).
    enum FlowActionBelow as "flow action below" without codec {
        Start => "start",
        Stop => "stop",
        Reload => "reload",
        Remove => "remove",
    }
}

/// The root action of `dataflows` that a flow from above may run on a site below (ADR 0075,
/// amendment 2026-12-23).
const DEPLOY: &str = "deploy";

/// `t` is an exact command of the site below `d` that a config flow may run (ADR 0075,
/// amendments 2026-12-21 and 2026-12-23): `wy/<d>/{sys,downstream,storage}/…/~act/<a>` or
/// `wy/<d>/{sys,downstream,storage}/<node>/~set`, `wy/<d>/dataflows/~act/deploy`, or
/// `wy/<d>/dataflows/<id>/~act/<a>` with `<a>` one of [`FlowActionBelow`]. No pattern.
fn action_below(t: &str, d: &str) -> Result<(), def::BelowError> {
    use def::BelowError::{NotAFlowAction, NotAnAction};
    if t.contains(['*', '$']) || zenoh::key_expr::keyexpr::new(t).is_err() {
        return Err(NotAnAction);
    }
    let rest = t
        .strip_prefix("wy/")
        .and_then(|r| r.strip_prefix(d))
        .and_then(|r| r.strip_prefix('/'))
        .ok_or(NotAnAction)?;
    // a set of one node inside a section; `dataflows` has no value to set
    if let Some(node) = rest.strip_suffix("/~set") {
        let (section, inside) = node.split_once('/').ok_or(NotAnAction)?;
        return match SectionBelow::from_name(section).ok_or(NotAnAction)? {
            _ if node.contains('~') || inside.is_empty() => Err(NotAnAction),
            SectionBelow::Dataflows => Err(NotAFlowAction),
            _ => Ok(()),
        };
    }
    let (node, action) = rest.rsplit_once("/~act/").ok_or(NotAnAction)?;
    let (section, inside) = node.split_once('/').unwrap_or((node, ""));
    let section = SectionBelow::from_name(section).ok_or(NotAnAction)?;
    if node.contains('~') || action.is_empty() || action.contains(['/', '~']) {
        return Err(NotAnAction);
    }
    match section {
        SectionBelow::Dataflows if inside.is_empty() && action == DEPLOY => Ok(()),
        SectionBelow::Dataflows
            if inside.is_empty()
                || inside.contains('/')
                || FlowActionBelow::from_name(action).is_none() =>
        {
            Err(NotAFlowAction)
        }
        _ => Ok(()),
    }
}

/// Whether the caller is a flow of an upstream site (ADR 0075): by the key that signed its
/// token, not by what the token says. That is a key this engine trusts only within its limits
/// and only for the subjects of flows ([`wyrm_link_sdk::Subject::flows`], as
/// `Control::upstream_flow_trust` gives the flow keys from above; the SDK refuses a token of
/// such a key with another `sub` before this runs). And a limited signer that names a flow is
/// taken at its word: the name only ever narrows.
fn flow_from_above(who: &Caller) -> bool {
    use wyrm_link_sdk::auth::FLOW_PREFIX;
    who.signer.as_ref().is_some_and(|signer| {
        signer.bound_to(FLOW_PREFIX)
            || who
                .claims
                .as_ref()
                .is_some_and(|c| c.sub.starts_with(FLOW_PREFIX))
    })
}

/// Whether a caller of this engine may run `action` on `path` (ADR 0075, amendments
/// 2026-12-21 and 2026-12-23): a flow of an upstream site deploys a flow
/// ([`deploys_from_above`] says which) and starts, stops, reloads or removes one; every other
/// caller as its level says. A flow token never carries a person's `auth`, so a rollback or a
/// trigger from it would be refused further on all the same; this says so first, and keeps it
/// from the library and the artifacts as well.
fn flow_from_above_may(path: &str, action: &str, who: &Caller) -> Result<(), LinkError> {
    let may = if path.is_empty() {
        action == DEPLOY
    } else {
        FlowActionBelow::from_name(action).is_some()
    };
    if !flow_from_above(who) || may {
        return Ok(());
    }
    Err(LinkError::new(
        Status::PermissionDenied,
        format!(
            "{path}/~act/{action}: a flow of an upstream site only deploys, starts, stops, \
             reloads or removes a flow here (ADR 0075)"
        ),
    ))
}

/// The key of an agent link reads the flows of its prefixes (ADR 0049, amendment 3). On the
/// engine itself it runs the two actions a proposal needs and no other: a prefix that holds
/// the whole section would else reach the library (`get_block`, `list_blocks`) and `preview`,
/// which runs a draft in this engine. The signer says who calls, as for a flow from above.
fn agent_may(path: &str, action: &str, who: &Caller) -> Result<(), LinkError> {
    use wyrm_link_sdk::agent::{EngineAction, SUBJECT_PREFIX};
    let agent = who
        .signer
        .as_ref()
        .is_some_and(|signer| signer.bound_to(SUBJECT_PREFIX));
    if !agent || !path.is_empty() || EngineAction::from_name(action).is_some() {
        return Ok(());
    }
    Err(LinkError::new(
        Status::PermissionDenied,
        format!("~act/{action}: an agent link checks a definition and reads the block types here"),
    ))
}

/// The deploy of a flow by a flow of an upstream site (ADR 0075, amendment 2026-12-23). Such a
/// caller has no `auth` and no proofs: what it may deploy is bounded by what its key is trusted
/// for here, `config` on this site's `sys`, `downstream`, `storage` and `dataflows`, and only
/// while this broker allows that upstream (`allow_flow_config`). So the flow it deploys
///
/// - stays at `write` (`maxperm` never `config`: it reaches no site below this one),
/// - reads this site's `downstream`, `dataflows` and `storage` only,
/// - commands exact keys of this site's `downstream` and `storage` only.
///
/// The flow above could run each of those commands itself, so the deployed flow gives it
/// nothing more; it runs on after the switch goes off, as every flow outlives its deployer's
/// rights (ADR 0008), with `deployed_by` naming the flow above.
fn deploys_from_above(raw: &Value, site: &str) -> Result<(), LinkError> {
    let Ok(def) = def::parse(raw) else {
        return Ok(()); // the compiler reports it
    };
    stays_on_its_site(&def, site).map_err(|m| LinkError::new(Status::PermissionDenied, m))
}

/// The bounds of [`deploys_from_above`] on a parsed definition of `site`; the refusal's text.
fn stays_on_its_site(def: &FlowDef, site: &str) -> Result<(), String> {
    let refused = |m: String| m;
    if def.maxperm > Perm::Write {
        return Err(refused(
            "permissions.maxperm: a flow deployed by a flow of an upstream site stays at write \
             (ADR 0075)"
                .into(),
        ));
    }
    for r in crate::scope::reads(def) {
        let full = crate::scope::full_key(site, &r.key);
        if !crate::scope::in_sections(site, &full) {
            return Err(refused(format!(
                "{full}: a flow deployed by a flow of an upstream site reads this site's \
                 downstream, dataflows and storage only (ADR 0075)"
            )));
        }
    }
    let sections = [
        format!("wy/{site}/downstream/"),
        format!("wy/{site}/storage/"),
    ];
    for t in targets(def, site) {
        if !own_target(&t, site) {
            return Err(refused(format!(
                "{t}: a flow deployed by a flow of an upstream site commands exact keys under \
                 {} or {} only (ADR 0075)",
                sections[0], sections[1]
            )));
        }
    }
    Ok(())
}

/// A flow that a block of a flow places on a site below (`wy/<d>/dataflows/~act/deploy`, ADR
/// 0075, amendment 2026-12-23).
struct Placed {
    /// The deploy target, a full key.
    target: String,
    /// The site below.
    on: String,
    def: FlowDef,
}

impl Placed {
    /// What the placed flow reads and commands on its site, with the level each asks: who
    /// places it holds all of it, or the flow would do there what they may not do themselves.
    fn needs(&self) -> Vec<(String, Perm)> {
        let mut out = Vec::new();
        for r in crate::scope::reads(&self.def) {
            let full = crate::scope::full_key(&self.on, &r.key);
            if r.children {
                if let Some(below) = crate::scope::children_of(&full) {
                    out.push((below, Perm::Read));
                }
            }
            out.push((full, Perm::Read));
        }
        out.extend(
            targets(&self.def, &self.on)
                .into_iter()
                .map(|t| (t, Perm::Write)),
        );
        out
    }
}

/// The flows that the blocks of `def` place on sites below. The `def` argument of such a
/// block is a constant map of its config: no edge goes into `arg.def` and it is not `"$in"`,
/// so what is placed is known when the flow above is deployed, and it is checked then. It
/// parses, and it keeps the bounds the engine below asks ([`stays_on_its_site`]).
fn placed(def: &FlowDef, site: &str) -> def::Result<Vec<Placed>> {
    let mut out = Vec::new();
    for (id, n) in &def.nodes {
        let refused = |why: String| def::DefError::Placed {
            node: id.clone(),
            why,
        };
        // an edge, or an input of a repeat's block (a column or a shared input feeds it)
        let fed = |r: &str, to: &def::Endpoint| {
            to.port == "arg.def" && (to.node == *id || format!("{r}/{}", to.node) == *id)
        };
        let wired = def.edges.iter().any(|e| fed("", &e.to))
            || def
                .repeats
                .iter()
                .any(|(r, model)| model.inputs.values().flatten().any(|to| fed(r, to)));
        match placed_by(n, site) {
            None => {}
            Some(_) if wired => {
                return Err(refused(
                    "the flow to deploy below is a constant of the block: no edge and no input \
                     of a repeat goes into arg.def"
                        .into(),
                ));
            }
            Some(p) => out.push(p.map_err(refused)?),
        }
    }
    Ok(out)
}

/// The flow that the block `n` places on a site below, when its target is a deploy there;
/// the text of a refusal of its `def`.
fn placed_by(n: &def::NodeDef, site: &str) -> Option<Result<Placed, String>> {
    let t = crate::nodes::command_target(&n.ty, &n.cfg)?;
    let target = crate::scope::full_key(site, &t);
    let d = site_of(&target).filter(|d| *d != site)?.to_owned();
    if target != format!("wy/{d}/dataflows/~act/{DEPLOY}") {
        return None;
    }
    let Some(inner) = crate::commands::arg_map(&n.cfg, "def") else {
        return Some(Err(
            "the flow to deploy below is a constant map of the block (not a value from a port)"
                .into(),
        ));
    };
    let inner = match def::parse(&Value::Map(inner)) {
        Ok(inner) => inner,
        Err(e) => return Some(Err(e.to_string())),
    };
    if let Err(why) = stays_on_its_site(&inner, &d) {
        return Some(Err(why));
    }
    Some(Ok(Placed {
        on: d,
        target,
        def: inner,
    }))
}

/// Whoever deploys or triggers a flow that places flows below (`role`) holds what each placed
/// flow reads and commands there ([`Placed::needs`]), by its `auth` read for that site
/// ([`auth_holds`]). Without it a right to deploy flows below would become a right to write
/// every device there: the engine below asks no proofs of a flow from above.
fn holds_placed(def: &FlowDef, who: &Caller, site: &str, role: &str) -> Result<(), LinkError> {
    let all = placed(def, site).map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
    all.iter().try_for_each(|p| holds_one(p, who, site, role))
}

/// [`holds_placed`] for one placed flow.
fn holds_one(p: &Placed, who: &Caller, site: &str, role: &str) -> Result<(), LinkError> {
    let denied = |m: String| LinkError::new(Status::PermissionDenied, m);
    let Some(auth) = who.claims.as_ref().and_then(|c| c.auth.as_ref()) else {
        return Err(denied(format!(
            "a flow that deploys a flow below needs the rights of {role}: a token with `auth` \
             (spec 04)"
        )));
    };
    for (key, level) in p.needs() {
        if zenoh::key_expr::keyexpr::new(&key).is_err() {
            continue; // the compiler of the placed flow reports it
        }
        if !auth_holds(auth, &key, level, site) {
            return Err(denied(format!(
                "{key}: {role} does not hold {} on it, and the flow placed on {} would",
                level.name(),
                p.on
            )));
        }
    }
    Ok(())
}

/// Spec 06 step 7 with the sites this broker reaches (ADR 0075): a command target on another
/// site needs `maxperm` `config`, a site in `below` and an exact action or set of its `sys`,
/// `downstream` or `storage`, a deploy there, or a start, stop, reload or remove of one of its
/// flows ([`action_below`]); a flow at `config` has at least one such target (on its own site a flow
/// never does config). Checked at deploy, at validate and when a stored flow starts again.
fn check_below(def: &FlowDef, site: &str, below: &[String]) -> def::Result<()> {
    let mut reaches = false;
    for t in targets(def, site) {
        let Some(d) = site_of(&t) else { continue };
        if d == site {
            continue;
        }
        let error = if def.maxperm < Perm::Config {
            Some(def::BelowError::NeedsConfig)
        } else if !below.iter().any(|b| b == d) {
            Some(def::BelowError::NotBelow)
        } else {
            action_below(&t, d).err()
        };
        if let Some(error) = error {
            return Err(def::DefError::Below { target: t, error });
        }
        reaches = true;
    }
    if def.maxperm >= Perm::Config && !reaches {
        return Err(def::DefError::MaxPermConfig);
    }
    placed(def, site).map(|_| ())
}

/// A flow's tokens, one source per site its targets are on ([`State::client_for`]): a key of
/// another site gets none.
struct FlowTokens(BTreeMap<String, SigningTokens>);

impl wyrm_client::TokenSource for FlowTokens {
    fn token(&self, key: &str) -> Option<Vec<u8>> {
        self.0.get(site_of(key)?)?.token(key)
    }
}

/// Whether `t` is a command target a flow may have on its own site: `<node>/~set` or
/// `<node>/~act/<action>` of an exact node key under `downstream` or `storage`, or of the
/// storage's own root. One rule for
/// the engine's proofs and for whoever signs them (the gateway, ADR 0049 amendment 3): a proof
/// is a token whose grant is its target, so a target with a wildcard would be a grant on every
/// key it matches.
pub fn own_target(t: &str, site: &str) -> bool {
    let Some((node, suffix)) = wyrm_core::keyspace::split_suffix(t) else {
        return false;
    };
    let action = match suffix.strip_prefix("~act/") {
        Some(a) => wyrm_core::keyspace::validate_segment(a).is_ok(),
        None => suffix == wyrm_core::keyspace::SUFFIX_SET,
    };
    let below = |section: &str| {
        node.strip_prefix(&format!("wy/{site}/{section}/"))
            .is_some_and(|path| wyrm_core::keyspace::validate_path(path).is_ok())
    };
    // the storage is one link whose root is the section itself (`storage/~act/publish`)
    let storage = node == format!("wy/{site}/storage");
    action && (below("downstream") || below("storage") || storage)
}

fn targets(def: &FlowDef, site: &str) -> Vec<String> {
    def.nodes
        .values()
        .filter_map(|n| crate::nodes::command_target(&n.ty, &n.cfg))
        .map(|k| {
            if k.starts_with("wy/") {
                k
            } else {
                format!("wy/{site}/{}", k.trim_start_matches('/'))
            }
        })
        .collect()
}

/// A deploying caller may not give a flow more than it holds: `maxperm` is
/// capped by the caller's effective permission. (Requester tokens are scoped
/// to the request key, so they cannot prove rights on the flow's targets;
/// the flow token itself covers only the declared targets.)
fn caller_covers(raw: &Value, who: &Caller) -> Result<(), LinkError> {
    let Ok(def) = def::parse(raw) else {
        return Ok(()); // the compiler reports it
    };
    if def.maxperm > who.perm {
        return Err(LinkError::new(
            Status::PermissionDenied,
            format!(
                "permissions.maxperm {} exceeds the deployer's {}",
                def.maxperm.name(),
                who.perm.name()
            ),
        ));
    }
    Ok(())
}

/// The deployer may read every source of the flow: the engine reads through the broker's own
/// session, so a source is checked against the deployer's rights (the token's `auth`, spec 04)
/// when it is deployed. The first grant that touches the key decides, and it must cover all of
/// a pattern: a deny grant on a part is never skipped (security review FLOW-1). A flow keeps
/// running after its deployer loses rights (ADR 0008).
fn reads_sources(raw: &Value, who: &Caller, site: &str) -> Result<(), LinkError> {
    let Ok(def) = def::parse(raw) else {
        return Ok(()); // the compiler reports it
    };
    reads_sources_of(&def, who, site, "the deployer")
}

/// [`reads_sources`] on a parsed definition, for `role` (`the deployer`, `the caller`): the
/// error names the first source `role` may not read. `watch` and `ports` check it too: the
/// values of a flow come from its sources (ADR 0038 §3).
fn reads_sources_of(def: &FlowDef, who: &Caller, site: &str, role: &str) -> Result<(), LinkError> {
    use zenoh::key_expr::keyexpr;
    let denied = |m: String| LinkError::new(Status::PermissionDenied, m);
    for r in crate::scope::reads(def) {
        // a scope is read as a whole: a key from the port may be any key inside it
        let full = crate::scope::full_key(site, &r.key);
        // a key outside what a flow reads is refused by the compiler, with its reason
        if !crate::scope::readable(site, &full) {
            continue;
        }
        let Some(auth) = who.claims.as_ref().and_then(|c| c.auth.as_ref()) else {
            return Err(denied(format!(
                "a flow with sources needs the rights of {role}: a token with `auth` (spec 04)"
            )));
        };
        if keyexpr::new(&full).is_err() {
            continue; // the compiler reports it
        }
        from_this_site(who, &full, site)?;
        if !reads_at(auth, &full, site) {
            return Err(denied(format!("{full}: {role} may not read it")));
        }
        // `list_children` shows a row for every child (its name, type, unit, …): the children
        // are read as a whole, so a child that is denied refuses it (security review
        // 2026-11-10). A reader of the node alone learns nothing about what is below it.
        if r.children {
            let below = crate::scope::children_of(&full);
            if !below.as_deref().is_some_and(|b| reads_at(auth, b, site)) {
                return Err(denied(format!(
                    "{full}/*: {role} may not read the children it lists"
                )));
            }
        }
    }
    Ok(())
}

/// Whether `auth` gives read on all of `full` (a key, or a scope's key expression). The
/// grants are taken in order, as a responder takes them (the first that matches a key decides
/// for that key): a grant below `read` that touches `full` refuses it, a read grant that
/// covers all of it accepts it, and a read grant that covers a part leaves the rest to the
/// grants after it. So a deny grant on a part is never skipped (security review FLOW-1), and
/// every key inside `full` is one the caller reads. For one concrete key this is the first
/// grant that matches it.
#[cfg(test)]
fn reads_key(auth: &[Grant], full: &str) -> bool {
    holds_key(auth, full, Perm::Read)
}

/// Whether `auth` lets its holder read all of `full`, a key or a scope of this site or of a
/// site below ([`auth_holds`]): at `read`, and at `config` on `sys` of a site below
/// ([`crate::scope::read_level`]).
fn reads_at(auth: &[Grant], full: &str, site: &str) -> bool {
    auth_holds(auth, full, crate::scope::read_level(full), site)
}

/// A key of a site below is reached through a flow only by a caller of this site (its admin
/// key or its gateway): the grants of a caller from an upstream site (a limited key signed its
/// token) name this site, and they are not read for the sites below it. The proofs of a
/// deploy follow the same rule ([`proves_targets`]).
fn from_this_site(who: &Caller, full: &str, site: &str) -> Result<(), LinkError> {
    if who.signer.is_some() && site_of(full).is_some_and(|d| d != site) {
        return Err(LinkError::new(
            Status::PermissionDenied,
            format!(
                "{full}: a site below is reached only by a caller of this site, by its admin \
                 key or its gateway (ADR 0075)"
            ),
        ));
    }
    Ok(())
}

/// [`holds_key`] for a key of this site or of a site below: a caller's `auth` names this
/// site's keys (`wy/<site>/…`), and on a site below they read as the gateway mints a user's
/// tokens there ([`wyrm_core::ptok::grant_for_site`], ADR 0018): `wy/<site>/…` becomes
/// `wy/<d>/…`, `wy/**` stays (ADR 0075).
fn auth_holds(auth: &[Grant], full: &str, need: Perm, site: &str) -> bool {
    match site_of(full) {
        Some(d) if d != site => {
            let there: Vec<Grant> = auth
                .iter()
                .map(|g| Grant {
                    k: wyrm_core::ptok::grant_for_site(&g.k, site, d),
                    p: g.p,
                })
                .collect();
            holds_key(&there, full, need)
        }
        _ => holds_key(auth, full, need),
    }
}

/// [`reads_key`] for any level: `auth` gives `need` on all of `full`.
fn holds_key(auth: &[Grant], full: &str, need: Perm) -> bool {
    use zenoh::key_expr::keyexpr;
    let Ok(target) = keyexpr::new(full) else {
        return false;
    };
    for g in auth {
        let Ok(k) = keyexpr::new(&g.k) else {
            continue;
        };
        if !k.intersects(target) {
            continue;
        }
        if g.p < need {
            return false;
        }
        if k.includes(target) {
            return true;
        }
    }
    false
}

/// `watch` and `ports` (ADR 0038 §3): the caller reads every source and every command target
/// of the flow. A flow's values come from its sources, and an `invoke` node's output carries
/// its target's answer, a `set` node's input what it writes there. The error names the first
/// key the caller may not read (a target as its node key, without `~act/<a>` or `~set`).
fn reads_flow(def: &FlowDef, who: &Caller, site: &str) -> Result<(), LinkError> {
    reads_sources_of(def, who, site, "the caller")?;
    for t in targets(def, site) {
        let node = t
            .rsplit_once("/~act/")
            .map(|(n, _)| n)
            .or_else(|| t.strip_suffix("/~set"))
            .unwrap_or(&t);
        let Some(auth) = who.claims.as_ref().and_then(|c| c.auth.as_ref()) else {
            return Err(LinkError::new(
                Status::PermissionDenied,
                "a flow with command targets needs the rights of the caller: a token with \
                 `auth` (spec 04)",
            ));
        };
        // at the level a source there asks (`config` on `sys` of a site below), and a site
        // below only for a caller of this site, as its sources
        from_this_site(who, node, site)?;
        if !reads_at(auth, node, site) {
            return Err(LinkError::new(
                Status::PermissionDenied,
                format!("{node}: the caller may not read it"),
            ));
        }
    }
    Ok(())
}

/// `trigger` (ADR 0040 §2): the caller itself may do what the block does, on the block's
/// target (`…/~act/<a>`, `…/~set`), by its `auth` (spec 04). The level is the one the deploy
/// asked of the deployer's proof ([`proves_targets`], [`target_level`]): `write` on this
/// site, `config` on a site below, where the caller's grants read as [`auth_holds`] says. A
/// caller with less could otherwise run through the flow what it may not run itself. The
/// flow's own token only says that its deployer could.
fn triggers(n: &def::NodeDef, who: &Caller, site: &str) -> Result<(), LinkError> {
    let denied = |m: String| LinkError::new(Status::PermissionDenied, m);
    // a reader (ADR 0044 §4): the caller reads what it reads, its key and its scope as a
    // whole (and the children `list_children` lists), as a watcher of the flow must
    if crate::nodes::is_reader(&n.ty) {
        let Some(auth) = who.claims.as_ref().and_then(|c| c.auth.as_ref()) else {
            return Err(denied(
                "trigger needs the rights of the caller: a token with `auth` (spec 04)".into(),
            ));
        };
        for (field, scope) in crate::nodes::read_fields(&n.ty) {
            for param in [*field, *scope] {
                let Some(k) = crate::nodes::text_field(&n.cfg, param) else {
                    continue;
                };
                let full = crate::scope::full_key(site, &k);
                from_this_site(who, &full, site)?;
                if !reads_at(auth, &full, site) {
                    return Err(denied(format!("{full}: the caller may not read it")));
                }
                if n.ty == "list_children" {
                    let below = crate::scope::children_of(&full);
                    if !below.as_deref().is_some_and(|b| reads_at(auth, b, site)) {
                        return Err(denied(format!(
                            "{full}/*: the caller may not read the children it lists"
                        )));
                    }
                }
            }
        }
        return Ok(());
    }
    let Some(target) = crate::nodes::command_target(&n.ty, &n.cfg) else {
        return Ok(());
    };
    let full = crate::scope::full_key(site, &target);
    let Some(auth) = who.claims.as_ref().and_then(|c| c.auth.as_ref()) else {
        return Err(denied(
            "trigger needs the rights of the caller: a token with `auth` (spec 04)".into(),
        ));
    };
    from_this_site(who, &full, site)?;
    let needed = target_level(&full, site);
    if !auth_holds(auth, &full, needed, site) {
        return Err(denied(format!(
            "{full}: the caller does not hold {} on it",
            needed.name()
        )));
    }
    // a deploy below: the caller holds what the placed flow does there, as its deployer did
    if let Some(Ok(p)) = placed_by(n, site) {
        holds_one(&p, who, site, "the caller")?;
    }
    Ok(())
}

/// `trigger` of the node `id` of `def`: the caller may do what the node does ([`triggers`]),
/// and what every command block downstream of it does. A trigger starts a run that flows on
/// along the edges: a reader's value (or a command's answer) can reach a `set` or an `invoke`
/// and run it, so the caller needs that block's own level on its target too (security review
/// 2026-11-11). The walk follows every edge, transitively; the instances of custom blocks are
/// already inlined in `def` (`<instance>/<inner>`). With no command downstream, a reader needs
/// read alone. A reference is an edge too (ADR 0077 §2): a block that reports into a step
/// reaches what the step's and its run's outputs feed, a table editor what its table feeds.
fn trigger_rights(def: &FlowDef, id: &str, who: &Caller, site: &str) -> Result<(), LinkError> {
    let n = def
        .nodes
        .get(id)
        .ok_or_else(|| LinkError::invalid_parameter(format!("node: {id} is not a node")))?;
    triggers(n, who, site)?;
    // the links of the cycle check: the edges and what the references add, by node
    let links: Vec<(String, String)> = crate::progress::cycle_links(def)
        .into_iter()
        .map(|(from, to)| {
            (
                crate::progress::shown(&from).to_owned(),
                crate::progress::shown(&to).to_owned(),
            )
        })
        .collect();
    let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::from([id]);
    let mut todo: Vec<&str> = vec![id];
    while let Some(at) = todo.pop() {
        // a repeat runs its block's nodes for every row (ADR 0076 §1): its model is downstream
        let model = def
            .repeats
            .get(at)
            .into_iter()
            .flat_map(|r| r.nodes.iter())
            .filter_map(|n| def.nodes.get_key_value(&format!("{at}/{n}")))
            .map(|(k, _)| k.as_str());
        let wired = links
            .iter()
            .filter(|(from, _)| from == at)
            .map(|(_, to)| to.as_str());
        for next in wired.chain(model).collect::<Vec<_>>() {
            if !seen.insert(next) {
                continue;
            }
            if let Some(d) = def.nodes.get(next) {
                if crate::nodes::command_target(&d.ty, &d.cfg).is_some() {
                    triggers(d, who, site).map_err(|err| {
                        LinkError::new(
                            err.status,
                            format!("{next} (downstream of {id}): {}", err.message),
                        )
                    })?;
                }
            }
            todo.push(next);
        }
    }
    Ok(())
}

/// A library block's definition is at most this large (CBOR).
const MAX_BLOCK_BYTES: usize = 256 * 1024;

/// A block of the library: its version and its definition.
fn library_block(host: &FlowHost, name: &str) -> Option<(u64, Value)> {
    let store = host.store();
    let rec = store.state().blocks.get(name)?;
    let v = wyrm_core::codec::from_slice::<Value>(&rec.cbor).ok()?;
    Some((rec.version, v))
}

/// The library blocks that `block` (named `name`) uses, and the ones those use: name →
/// definition. A block it names that the library does not hold is `invalid_parameter`.
fn library_with(
    host: &FlowHost,
    name: &str,
    block: &Value,
) -> Result<BTreeMap<String, Value>, LinkError> {
    let bad = |e: def::DefError| LinkError::invalid_parameter(e.to_string());
    let mut found: BTreeMap<String, Value> = BTreeMap::new();
    let mut todo: Vec<String> = def::parse_block(name, block)
        .map_err(bad)?
        .uses()
        .into_iter()
        .collect();
    while let Some(dep) = todo.pop() {
        if dep == name || found.contains_key(&dep) {
            continue;
        }
        let (_, v) = library_block(host, &dep).ok_or_else(|| {
            LinkError::invalid_parameter(format!(
                "blocks.{name}: it uses the block {dep}, which the library does not hold"
            ))
        })?;
        todo.extend(def::parse_block(&dep, &v).map_err(bad)?.uses());
        found.insert(dep, v);
    }
    Ok(found)
}

/// Who deploys a definition, as it is kept with it: the subject ([`deployer`]) and, for a flow
/// with config targets on sites below, the key of this site that signed its proofs there.
struct Deployer {
    by: Option<String>,
    key: Option<VerifyingKey>,
}

/// The deployer's subject: the token-bound `origin`, else the token subject.
fn deployer(who: &Caller) -> Option<String> {
    who.origin
        .clone()
        .or_else(|| who.claims.as_ref().map(|c| c.sub.clone()))
}

/// The deployer proves rights on every command target: the flow key is
/// trusted by links, so without this a `config` right on `dataflows/**` would
/// become a `write` right on every device.
///
/// A target on this site: an exact key under `downstream/` or `storage/`, a proof of this
/// site with the deployer's subject at `write`. A target on a site below (ADR 0075): a proof
/// for that site (claim `site`) at `config`, signed by a key of this site (an admin key or
/// the gateway's), whose subject is the deployer's (`sub`) or the one this site's gateway gives
/// the deployer there (`<sub>@<this site>`); a deployer whose own token came from above (a
/// limited key) proves nothing below. Returns the key that signed the proofs below, which the
/// re-check of each config command names ([`Below::holds_config`]); all of them must be signed
/// by one key.
fn proves_targets(
    raw: &Value,
    proofs: Option<&actions::Proofs>,
    who: &Caller,
    site: &str,
    trust: &ProofTrust<'_>,
) -> Result<Option<VerifyingKey>, LinkError> {
    let Ok(def) = def::parse(raw) else {
        return Ok(None); // the compiler reports it
    };
    // the rules of the targets below first: their refusal says why, not "no proof"
    check_below(&def, site, trust.below)
        .map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
    let sections = [
        format!("wy/{site}/downstream/"),
        format!("wy/{site}/storage/"),
    ];
    let sub = who.claims.as_ref().map(|c| c.sub.as_str());
    let mut signer: Option<VerifyingKey> = None;
    let bound = wyrm_client::proof_binding(raw);
    // one proof per target key: two blocks with one target share it (a token is taken once)
    let unique: std::collections::BTreeSet<String> = targets(&def, site).into_iter().collect();
    for t in unique {
        let below = site_of(&t).filter(|d| *d != site);
        if below.is_none() && !own_target(&t, site) {
            return Err(LinkError::invalid_parameter(format!(
                "{t}: command targets must be exact keys under {} or {}",
                sections[0], sections[1]
            )));
        }
        let denied = |why: &str| LinkError::new(Status::PermissionDenied, format!("{t}: {why}"));
        let Some(tok) = proofs.and_then(|p| p.get(&t)) else {
            return Err(denied("no proof of the deployer's rights"));
        };
        let ke = zenoh::key_expr::keyexpr::new(&t).map_err(|_| denied("bad key"))?;
        let now = now_us() / 1_000_000;
        let needed = target_level(&t, site);
        let Some(d) = below else {
            let (claims, perm) = trust
                .verifier
                .verify(tok, ke, None, now)
                .map_err(|_| denied("proof rejected"))?;
            for_this_def(&claims, &bound).map_err(denied)?;
            if sub != Some(claims.sub.as_str()) || perm < needed {
                return Err(denied(&format!(
                    "proof does not give the deployer {}",
                    needed.name()
                )));
            }
            continue;
        };
        if who.signer.is_some() {
            return Err(denied(
                "config on a site below: only a deployer of this site, by its admin key or its \
                 gateway (ADR 0075)",
            ));
        }
        let (claims, perm, scopes) = trust
            .verifier
            .verify_on_site(tok, ke, d, now)
            .map_err(|e| denied(&format!("proof rejected: {}", e.reason())))?;
        for_this_def(&claims, &bound).map_err(denied)?;
        let same = sub.is_some_and(|s| claims.sub == s || claims.sub == format!("{s}@{site}"));
        if scopes.is_some() || !same || perm < needed {
            return Err(denied(&format!(
                "proof does not give the deployer {}",
                needed.name()
            )));
        }
        let key = signed_by(tok, trust.own_keys)
            .ok_or_else(|| denied("proof not signed by a key of this site"))?;
        match signer {
            Some(k) if k != key => {
                return Err(denied("proofs for sites below signed by different keys"))
            }
            _ => signer = Some(key),
        }
    }
    Ok(signer)
}

/// What [`proves_targets`] checks proofs with: the engine's verifier, the keys of this site
/// that may sign a proof for a site below (its admin keys and the gateway's) and the sites
/// below this broker.
struct ProofTrust<'a> {
    verifier: &'a Verifier,
    own_keys: &'a [VerifyingKey],
    below: &'a [String],
}

/// A proof bound to arguments (claim `args`) proves this definition only ([`wyrm_client::proof_binding`]):
/// one bound to another definition, or to a command, is no proof here.
fn for_this_def(
    claims: &wyrm_core::ptok::PtokClaims,
    bound: &[u8; 32],
) -> Result<(), &'static str> {
    match &claims.args {
        Some(h) if h[..] != bound[..] => Err("the proof is bound to another definition"),
        _ => Ok(()),
    }
}

/// The key of `keys` whose signature `tok` carries.
fn signed_by(tok: &[u8], keys: &[VerifyingKey]) -> Option<VerifyingKey> {
    let parts = wyrm_core::ptok::split(tok)?;
    let sig = ed25519_dalek::Signature::from_bytes(parts.sig);
    keys.iter()
        .find(|k| k.verify_strict(parts.signed, &sig).is_ok())
        .copied()
}

pub struct EngineStart {
    pub host: Arc<FlowHost>,
    /// Keys that sign deployers' proofs (the admin keys).
    pub admin_keys: Vec<VerifyingKey>,
    /// Upstream sites' keys, as the links they command trust them (ADR 0018): a deployer at
    /// an upstream site proves its rights on a target here with a token its own site signed.
    pub proof_keys: Vec<wyrm_link_sdk::LimitedKey>,
}

/// The `wy/<site>/dataflows/**` responder.
pub struct Engine {
    shared: Shared,
    verifier: Verifier,
    /// The keys of this site that sign deployers' proofs ([`EngineStart::admin_keys`]).
    own_keys: Vec<VerifyingKey>,
    site: String,
}

impl Engine {
    /// What a deploy and a rollback ask of the deployer, in one place: it reads the flow's
    /// sources ([`reads_sources`]), proves every command target ([`proves_targets`]) and holds
    /// what the flows it places below do ([`holds_placed`]). Gives the deployer to keep.
    fn deployer_of(
        &self,
        host: &FlowHost,
        raw: &Value,
        proofs: Option<&actions::Proofs>,
        who: &Caller,
    ) -> Result<Deployer, LinkError> {
        reads_sources(raw, who, &self.site)?;
        let below = host.below_sites();
        let trust = ProofTrust {
            verifier: &self.verifier,
            own_keys: &self.own_keys,
            below: &below,
        };
        let key = proves_targets(raw, proofs, who, &self.site, &trust)?;
        if let Ok(def) = def::parse(raw) {
            holds_placed(&def, who, &self.site, "the deployer")?;
        }
        Ok(Deployer {
            by: deployer(who),
            key,
        })
    }
}

/// The caller of an action of the engine and the engine's site.
struct Call<'a> {
    who: &'a Caller,
    site: &'a str,
}

/// `put_block`: a block checked to work alone in a flow, with the library blocks it uses,
/// and stored in the library. Its name and its new version.
fn put_block(host: &FlowHost, args: actions::PutBlock) -> Result<(String, u64), LinkError> {
    let actions::PutBlock { name, def } = args;
    let block = Value::Map(def);
    let cbor = wyrm_core::codec::to_vec(&block)
        .map_err(|e| LinkError::invalid_parameter(format!("def: {e}")))?;
    if cbor.len() > MAX_BLOCK_BYTES {
        return Err(LinkError::invalid_parameter(format!(
            "def: larger than {MAX_BLOCK_BYTES} bytes"
        )));
    }
    // it must work as a block: alone in a flow, with the library blocks it uses
    let mut blocks = library_with(host, &name, &block)?;
    blocks.insert(name.clone(), block);
    let probe = Value::Map(BTreeMap::from([
        ("id".to_owned(), Value::from("block")),
        ("blocks".to_owned(), Value::Map(blocks)),
        (
            "nodes".to_owned(),
            Value::Map(BTreeMap::from([(
                "b".to_owned(),
                Value::Map(BTreeMap::from([(
                    "type".to_owned(),
                    Value::Str(format!("{}{name}", def::BLOCK_PREFIX)),
                )])),
            )])),
        ),
    ]));
    compile(&probe, &host.artifacts, &host.site, &host.below_sites())
        .map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
    host.apply(Op::PutBlock {
        name: name.clone(),
        cbor,
    })?;
    let version = host
        .store()
        .state()
        .blocks
        .get(&name)
        .map_or(0, |b| b.version);
    Ok((name, version))
}

/// `list_blocks`: one row per block of the library, with its inputs, outputs, read-only inputs
/// and description.
fn block_rows(host: &FlowHost) -> Vec<Value> {
    let names: Vec<String> = host.store().state().blocks.keys().cloned().collect();
    let mut rows = Vec::new();
    for name in names {
        let Some((version, block)) = library_block(host, &name) else {
            continue;
        };
        let mut row = BTreeMap::from([
            ("name".to_owned(), Value::Str(name.clone())),
            ("version".to_owned(), Value::UInt(version)),
        ]);
        if let Ok(b) = def::parse_block(&name, &block) {
            let names = |n: Vec<String>| Value::Array(n.into_iter().map(Value::Str).collect());
            row.insert(
                "inputs".into(),
                names(b.inputs.iter().map(|i| i.name.clone()).collect()),
            );
            row.insert(
                "outputs".into(),
                names(b.outputs.iter().map(|o| o.name.clone()).collect()),
            );
            // inputs only the block itself gives (ADR 0076 §1): not bindable from outside
            let read_only: Vec<String> = b
                .inputs
                .iter()
                .filter(|i| i.read_only)
                .map(|i| i.name.clone())
                .collect();
            if !read_only.is_empty() {
                row.insert("read_only".into(), names(read_only));
            }
            if let Some(d) = b.description {
                row.insert("description".into(), Value::Str(d));
            }
        }
        rows.push(Value::Map(row));
    }
    rows
}

/// The [`Reach`] of a definition in the answer of `validate` (spec 06 0.2.52): `blocks`,
/// `targets` `[{key, level}]`, `sources` `[<key expression>]`.
fn reach_value(def: &FlowDef, site: &str) -> [(String, Value); 3] {
    let reach = reach_of(def, site);
    let targets = reach
        .targets
        .into_iter()
        .map(|(key, level)| {
            Value::Map(BTreeMap::from([
                ("key".to_owned(), Value::Str(key)),
                ("level".to_owned(), Value::from(level.name())),
            ]))
        })
        .collect();
    let sources = reach.sources.into_iter().map(Value::Str).collect();
    [
        ("blocks".to_owned(), Value::UInt(reach.blocks)),
        ("targets".to_owned(), Value::Array(targets)),
        ("sources".to_owned(), Value::Array(sources)),
    ]
}

/// `validate`: whether `def` compiles, and why not; what it commands and reads when it does.
fn validate(host: &FlowHost, args: actions::Validate) -> BTreeMap<String, Value> {
    let mut m = BTreeMap::new();
    match compile(
        &Value::Map(args.def),
        &host.artifacts,
        &host.site,
        &host.below_sites(),
    ) {
        Ok((def, _)) => {
            m.insert("ok".into(), Value::Bool(true));
            m.extend(reach_value(&def, &host.site));
        }
        Err(e) => {
            m.insert("ok".into(), Value::Bool(false));
            m.insert("error".into(), Value::Str(e.to_string()));
        }
    }
    m
}

/// `history`: the previous definitions of flow `id` (oldest first) and the current one.
fn definitions(host: &FlowHost, id: &str) -> Vec<Value> {
    let mut defs: Vec<Value> = {
        let store = host.store();
        let state = store.state();
        state
            .history
            .get(id)
            .into_iter()
            .flatten()
            .chain(state.defs.get(id))
            .filter_map(|b| wyrm_core::codec::from_slice::<Value>(b).ok())
            .collect()
    };
    defs.dedup();
    defs
}

/// The actions of the engine that run under its lock.
impl State {
    /// `preview`: a draft compiled as for deploy and run with the caller's rights to read.
    fn preview(
        &mut self,
        args: actions::Preview,
        call: &Call<'_>,
        out: ReplySink,
    ) -> Result<(), LinkError> {
        // a draft: compiled as for deploy, run with the caller's rights to read, never
        // stored; no `maxperm` or proofs, as nothing is written
        let (def, ports) = compile(
            &Value::Map(args.def),
            &self.host.artifacts,
            &self.host.site,
            &self.host.below_sites(),
        )
        .map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
        reads_flow(&def, call.who, call.site)?;
        let only = live::only(args.live.nodes.as_deref(), &def)?;
        let period = live::period(args.live.max_hz)?;
        let subject = deployer(call.who).unwrap_or_default();
        let ticket = self.previews.open(&subject, &subject)?;
        let p = crate::preview::start(
            &def,
            &ports,
            &self.ctx,
            &self.host.site,
            &self.host.artifacts,
        )?;
        let task = p.spawn(only, period, ticket, out);
        self.streams.retain(|t| !t.is_finished());
        self.streams.push(task);
        Ok(())
    }

    /// `start`, `stop`: the flow switched on (counted from zero) or off.
    async fn start_stop(&mut self, id: &str, on: bool, shared: &Shared) -> Result<(), LinkError> {
        self.host.apply(Op::SetEnabled {
            id: id.to_owned(),
            on,
        })?;
        let mut states = self.halt(id).await;
        // a start after a stop: the run's memory is gone with the run, but a table variable
        // still owns the table its editors made (ADR 0077 §1)
        if on && states.is_empty() {
            if let Some(f) = self.flows.get(id) {
                states = self.restored(id, &f.def);
                states.retain(|node, (hash, _)| {
                    f.def
                        .nodes
                        .get(node)
                        .is_some_and(|n| n.ty == crate::edits::TABLE && n.hash == *hash)
                });
            }
        }
        if let Some(f) = self.flows.get_mut(id) {
            f.stopped = !on;
            f.since = now_us();
            f.refused = None;
            // a start counts from zero; a stopped flow keeps the totals of its run
            if on {
                f.stats = Arc::new(FlowStats::default());
            }
        }
        if on {
            // and its progress starts idle; a stopped flow keeps its last run (ADR 0076)
            self.renew_progress(id).await;
            self.launch(id, states, shared);
        }
        self.publish_val(id).await;
        Ok(())
    }

    /// `rollback`: the stored definition of `version` of flow `id`, as its next version.
    fn rollback_def(&self, id: &str, want: u64) -> Result<Value, LinkError> {
        let current = self
            .flows
            .get(id)
            .map(|f| f.def.version)
            .ok_or_else(|| LinkError::not_found(id.to_owned()))?;
        let old = {
            let store = self.host.store();
            store
                .state()
                .history
                .get(id)
                .into_iter()
                .flatten()
                .filter_map(|b| wyrm_core::codec::from_slice::<Value>(b).ok())
                .find(|v| def::Head::of(v).version == Some(want))
        }
        .ok_or_else(|| LinkError::not_found(format!("{id} version {want}")))?;
        def::with_version(old, current + 1)
            .ok_or_else(|| LinkError::internal("stored definition is not a map"))
    }

    /// `watch`, `ports`: the live values of flow `id`, a stream of rows or one row.
    fn live(
        &mut self,
        id: &str,
        action: &str,
        args: Value,
        call: &Call<'_>,
        out: ReplySink,
    ) -> Result<(), LinkError> {
        let f = self
            .flows
            .get(id)
            .ok_or_else(|| LinkError::not_found(id.to_owned()))?;
        // the values of a flow come from its sources and its command targets
        reads_flow(&f.def, call.who, call.site)?;
        let (nodes, max_hz) = match action {
            "ports" => (actions::Ports::decode(args)?.nodes, None),
            _ => {
                let a = actions::Live::decode(args)?;
                (a.nodes, a.max_hz)
            }
        };
        let only = live::only(nodes.as_deref(), &f.def)?;
        let probe = f.probe.clone();
        self.streams.retain(|t| !t.is_finished());
        if action == "ports" {
            self.streams.push(tokio::spawn(async move {
                let row = live::ports(&probe, only.as_ref()).await;
                let _ = out.reply(row).await;
            }));
            return Ok(());
        }
        let period = live::period(max_hz)?;
        let ticket = self
            .watches
            .open(id, &deployer(call.who).unwrap_or_default())?;
        self.streams.push(tokio::spawn(async move {
            let rows = out.clone();
            let cancel = ticket.cancelled();
            let last = live::run(probe, only, period, live::TTL, cancel, move |v| {
                let rows = rows.clone();
                async move { rows.reply(v).await.is_ok() }
            })
            .await;
            let _ = out.done(last).await;
            drop(ticket);
        }));
        Ok(())
    }

    /// `trigger`: one run of a command block of flow `id`, which must be running.
    fn trigger(&self, id: &str, args: Value, call: &Call<'_>) -> Result<(), LinkError> {
        // ADR 0040 §2: one run of a command block of a deployed, running flow, with
        // the rights the block's target asks of the caller itself
        let f = self
            .flows
            .get(id)
            .ok_or_else(|| LinkError::not_found(id.to_owned()))?;
        let actions::Trigger { node, port } = actions::Trigger::decode(args)?;
        if let Some(r) = f.def.repeat_of(&node) {
            return Err(LinkError::invalid_parameter(format!(
                "node: {node} is inside the block that {r} repeats (each row runs its own copy)"
            )));
        }
        let n =
            f.def.nodes.get(&node).ok_or_else(|| {
                LinkError::invalid_parameter(format!("node: {node} is not a node"))
            })?;
        // ADR 0077 §2: `port` names one of the node's trigger ports; none is the node's run
        match &port {
            Some(p) if !crate::trigger::inputs(&n.ty).contains(&p.as_str()) => {
                return Err(LinkError::invalid_parameter(format!(
                    "port: {p} is not a trigger port of {node} ({}: {:?})",
                    n.ty,
                    crate::trigger::inputs(&n.ty)
                )));
            }
            None if !crate::nodes::triggerable(&n.ty) => {
                return Err(LinkError::invalid_parameter(format!(
                    "node: {node} is not a block that trigger runs (invoke, set, a reader, a \
                     table editor); name a trigger port for another block"
                )));
            }
            _ => {}
        }
        trigger_rights(&f.def, &node, call.who, call.site)?;
        let inbox = f
            .run
            .as_ref()
            .and_then(|r| r.inboxes.get(&node))
            .ok_or_else(|| LinkError::not_supported("the flow is not running"))?;
        let now = now_us();
        match port {
            // a block that runs: its internal port, whatever its `trigger` port holds
            None => inbox.push_now(
                "__trigger",
                crate::nodes::Msg::new(Value::Null, Quality::Good, now),
            ),
            // any trigger port: an event on it, which fires by the one rule
            Some(p) => inbox.push_now(
                &p,
                crate::nodes::Msg::new(crate::trigger::event(now), Quality::Good, now),
            ),
        }
        Ok(())
    }
}

impl Link for Engine {
    const NAME: &'static str = "flow";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    type Config = EngineStart;

    async fn start(cfg: EngineStart, ctx: LinkCtx) -> wyrm_link_sdk::Result<Self> {
        ctx.declare_action("", "deploy", actions::Deploy::action().level(Perm::Config))
            .await?;
        ctx.declare_action(
            "",
            "put_artifact",
            actions::PutArtifact::action()
                .result(ActionResult::Type(TypeCode::Map))
                .level(Perm::Config),
        )
        .await?;
        ctx.declare_action(
            "",
            "validate",
            actions::Validate::action()
                .result(ActionResult::Type(TypeCode::Map))
                .level(Perm::Read),
        )
        .await?;
        // live values of a draft in a sandbox whose sinks only report (ADR 0038 §5)
        ctx.declare_action(
            "",
            "preview",
            actions::Preview::action()
                .display("Preview")
                .result(ActionResult::Stream)
                .stream(true)
                .timeout_ms(live::TIMEOUT_MS)
                .level(Perm::Read),
        )
        .await?;
        // the site's library of custom blocks (ADR 0040 §3): an editor copies a block from
        // here into the definition it deploys
        ctx.declare_action(
            "",
            "put_block",
            actions::PutBlock::action()
                .display("Put block")
                .result(ActionResult::Type(TypeCode::Map))
                .level(Perm::Config),
        )
        .await?;
        ctx.declare_action(
            "",
            "remove_block",
            actions::BlockName::action()
                .display("Remove block")
                .level(Perm::Config),
        )
        .await?;
        ctx.declare_action(
            "",
            "get_block",
            actions::BlockName::action()
                .display("Get block")
                .result(ActionResult::Type(TypeCode::Map))
                .level(Perm::Read),
        )
        .await?;
        ctx.declare_action(
            "",
            "list_blocks",
            ActionMeta::new()
                .display("List blocks")
                .result(ActionResult::Type(TypeCode::Array))
                .level(Perm::Read),
        )
        .await?;
        // the palette of an editor: types, ports, params (crate::catalog)
        ctx.declare_action(
            "",
            "node_types",
            ActionMeta::new()
                .display("Node types")
                .result(ActionResult::Type(TypeCode::Array))
                .level(Perm::Read),
        )
        .await?;
        let shared: Shared = Arc::new(AsyncMutex::new(State {
            ctx: ctx.clone(),
            host: cfg.host.clone(),
            flows: BTreeMap::new(),
            watches: Arc::new(Watches::default()),
            previews: Arc::new(crate::preview::registry()),
            streams: Vec::new(),
            stats_clock: None,
        }));
        let stored: Vec<Vec<u8>> = cfg.host.store().state().defs.values().cloned().collect();
        {
            let mut st = shared.lock().await;
            for cbor in stored {
                match wyrm_core::codec::from_slice::<Value>(&cbor) {
                    Ok(v) => {
                        if let Err(e) = st.deploy(v, None, &shared).await {
                            warn!("stored flow does not compile: {e}");
                        }
                    }
                    Err(e) => warn!("stored flow unreadable: {e}"),
                }
            }
            let every = cfg.host.stats_every();
            st.stats_clock = Some(tokio::spawn(stats_clock(Arc::downgrade(&shared), every)));
        }
        Ok(Engine {
            shared,
            verifier: Verifier::new(cfg.admin_keys.clone(), ctx.site())
                .with_limited(cfg.proof_keys),
            own_keys: cfg.admin_keys,
            site: ctx.site().to_owned(),
        })
    }

    async fn on_invoke(
        &mut self,
        path: &str,
        action: &str,
        args: Value,
        who: &Caller,
        out: ReplySink,
    ) -> wyrm_link_sdk::Result<()> {
        flow_from_above_may(path, action, who)?;
        agent_may(path, action, who)?;
        let call = Call {
            who,
            site: &self.site,
        };
        let shared = self.shared.clone();
        let mut st = self.shared.lock().await;
        match (path, action) {
            ("", "deploy") => {
                let a = actions::Deploy::decode(args)?;
                let raw = Value::Map(a.def);
                caller_covers(&raw, who)?;
                let by = if flow_from_above(who) {
                    deploys_from_above(&raw, &self.site)?;
                    Deployer {
                        by: deployer(who),
                        key: None,
                    }
                } else {
                    self.deployer_of(&st.host, &raw, a.proofs.as_ref(), who)?
                };
                st.deploy(raw, Some(by), &shared).await?
            }
            ("", "put_artifact") => {
                let b = actions::PutArtifact::decode(args)?.bytes;
                let host = st.host.clone();
                drop(st);
                // Compiling a component takes milliseconds to seconds.
                let sha = tokio::task::spawn_blocking(move || host.artifacts.put(&b))
                    .await
                    .map_err(|e| LinkError::internal(e.to_string()))?
                    .map_err(|e| LinkError::invalid_parameter(format!("bytes: {e}")))?;
                info!(artifact = %sha, "wasm artifact stored");
                let mut r = BTreeMap::new();
                r.insert("artifact".into(), Value::Str(sha));
                return out.reply(Value::Map(r)).await;
            }
            ("", "preview") => return st.preview(actions::Preview::decode(args)?, &call, out),
            ("", "node_types") => {
                drop(st);
                return out.reply(crate::catalog::value()).await;
            }
            ("", "put_block") => {
                let (name, version) = put_block(&st.host, actions::PutBlock::decode(args)?)?;
                drop(st);
                info!(block = %name, version, "custom block stored");
                return out
                    .reply(Value::Map(BTreeMap::from([
                        ("name".to_owned(), Value::Str(name)),
                        ("version".to_owned(), Value::UInt(version)),
                    ])))
                    .await;
            }
            ("", "remove_block") => {
                let name = actions::BlockName::decode(args)?.name;
                if !st.host.store().state().blocks.contains_key(&name) {
                    return Err(LinkError::not_found(format!("block {name}")));
                }
                st.host.apply(Op::RemoveBlock(name))?;
            }
            ("", "get_block") => {
                let name = actions::BlockName::decode(args)?.name;
                let (version, block) = library_block(&st.host, &name)
                    .ok_or_else(|| LinkError::not_found(format!("block {name}")))?;
                // with every library block it uses, so the editor copies all of them
                let requires = library_with(&st.host, &name, &block)?;
                drop(st);
                return out
                    .reply(Value::Map(BTreeMap::from([
                        ("name".to_owned(), Value::Str(name)),
                        ("version".to_owned(), Value::UInt(version)),
                        ("def".to_owned(), block),
                        ("requires".to_owned(), Value::Map(requires)),
                    ])))
                    .await;
            }
            ("", "list_blocks") => {
                let rows = block_rows(&st.host);
                drop(st);
                return out.reply(Value::Array(rows)).await;
            }
            ("", "validate") => {
                let m = validate(&st.host, actions::Validate::decode(args)?);
                drop(st);
                return out.reply(Value::Map(m)).await;
            }
            (id, "start" | "stop") => st.start_stop(id, action == "start", &shared).await?,
            (id, "reload") => {
                let states = st.halt(id).await;
                if let Some(f) = st.flows.get_mut(id) {
                    f.stats = Arc::new(FlowStats::default());
                    f.refused = None;
                }
                st.renew_progress(id).await;
                st.launch(id, states, &shared);
                st.publish_val(id).await;
            }
            (id, "history") => {
                let defs = definitions(&st.host, id);
                drop(st);
                return out.reply(Value::Array(defs)).await;
            }
            (id, "rollback") => {
                // Deploy an earlier definition as a new version, with the
                // same checks as `deploy` (ADR 0008).
                // what does not exist is `not_found`, whatever the arguments are
                if !st.flows.contains_key(id) {
                    return Err(LinkError::not_found(id.to_owned()));
                }
                let a = actions::Rollback::decode(args)?;
                let raw = st.rollback_def(id, a.version)?;
                caller_covers(&raw, who)?;
                let by = self.deployer_of(&st.host, &raw, a.proofs.as_ref(), who)?;
                st.deploy(raw, Some(by), &shared).await?
            }
            (id, "watch" | "ports") => return st.live(id, action, args, &call, out),
            (id, "trigger") => st.trigger(id, args, &call)?,
            (id, "remove") => {
                if let Some(f) = st.flows.get(id) {
                    f.probe.end(live::End::Gone);
                }
                st.halt(id).await;
                // no late put of its progress brings a removed node back
                st.end_publisher(id).await;
                st.host.apply(Op::RemoveDef(id.to_owned()))?;
                st.host.mark_config_flow(id, false);
                st.flows.remove(id);
                st.ctx.remove_node(id).await?;
                let _ = st.ctx.client().delete(st.ctx.key(id, "~val")).await;
            }
            _ => {
                return Err(LinkError::new(
                    Status::NotSupported,
                    format!("{path}/~act/{action}"),
                ))
            }
        }
        Ok(())
    }

    /// When it returns, nothing the engine started runs any more: previews, watches and
    /// `ports` answers have ended, every flow is halted (its supervisor and node tasks
    /// awaited). The SDK then drops the engine before `LinkHandle::stop` returns, so the
    /// store and its lock are free for the next instance at once (ADR 0038 §6).
    async fn stop(&mut self) {
        let mut st = self.shared.lock().await;
        // the counters' clock waits only on its period or this lock: cut, it is gone at once
        if let Some(t) = st.stats_clock.take() {
            t.abort();
            let _ = t.await;
        }
        // streams end first: a preview stops its sandbox, a watch ends without a row
        st.previews.cancel_all();
        for f in st.flows.values() {
            f.probe.end(live::End::Gone);
        }
        let deadline = tokio::time::Instant::now() + Duration::from_secs(2);
        for mut t in std::mem::take(&mut st.streams) {
            // one that does not end in time is cut (a preview's runtime goes with its task)
            // and awaited: an aborted task is dropped only later by the runtime
            if tokio::time::timeout_at(deadline, &mut t).await.is_err() {
                t.abort();
                let _ = t.await;
            }
        }
        let ids: Vec<String> = st.flows.keys().cloned().collect();
        for id in ids {
            st.halt(&id).await;
            st.end_publisher(&id).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wyrm_core::ptok::PtokClaims;

    fn caller(auth: Option<Vec<Grant>>) -> Caller {
        Caller {
            origin: None,
            perm: Perm::Read,
            claims: Some(PtokClaims {
                sub: "user:v".into(),
                roles: Vec::new(),
                grants: Vec::new(),
                max: Perm::Read,
                iat: 0,
                exp: 0,
                jti: [0; 16],
                site: "s".into(),
                auth,
                args: None,
            }),
            signer: None,
        }
    }

    fn below_def(targets: &[(&str, &str)], maxperm: &str) -> Value {
        let nodes: BTreeMap<String, Value> = targets
            .iter()
            .enumerate()
            .map(|(i, (path, action))| {
                let mut n = BTreeMap::from([
                    ("path".to_owned(), Value::from(*path)),
                    ("type".to_owned(), Value::from("invoke")),
                    ("action".to_owned(), Value::from(*action)),
                ]);
                if action.is_empty() {
                    n.insert("type".into(), Value::from("set"));
                    n.remove("action");
                }
                (format!("n{i}"), Value::Map(n))
            })
            .collect();
        Value::Map(BTreeMap::from([
            ("id".to_owned(), Value::from("fleet")),
            ("nodes".to_owned(), Value::Map(nodes)),
            (
                "permissions".to_owned(),
                Value::Map(BTreeMap::from([(
                    "maxperm".to_owned(),
                    Value::from(maxperm),
                )])),
            ),
        ]))
    }

    /// ADR 0075 (spec 06 step 7): a target on another site is an exact action of `sys`,
    /// `downstream` or `storage`, or a start, stop, reload or remove of one flow, of a site
    /// below, in a flow at `config`; a flow at `config` reaches below.
    #[test]
    fn targets_below_follow_adr_0075() {
        let below = ["d".to_owned(), "p".to_owned()];
        let check = |targets: &[(&str, &str)], maxperm: &str| {
            let def = def::parse(&below_def(targets, maxperm)).unwrap();
            check_below(&def, "s", &below)
        };
        // accepted: actions of sys and downstream of sites below, with own-site targets beside
        check(&[("wy/d/sys/links", "install")], "config").unwrap();
        check(&[("wy/d/sys", "get_permissions")], "config").unwrap();
        check(&[("wy/p/downstream/modbus/plc1", "edit")], "config").unwrap();
        check(
            &[("wy/d/sys/links", "install"), ("downstream/mock/p0", "")],
            "config",
        )
        .unwrap();
        // a write flow on its own site, as before
        check(&[("downstream/mock/p0", "")], "write").unwrap();
        let said = |targets: &[(&str, &str)], maxperm: &str| {
            check(targets, maxperm).unwrap_err().to_string()
        };
        // a target below needs a config flow
        assert!(said(&[("wy/d/sys/links", "install")], "write")
            .contains("needs permissions.maxperm config"));
        // only a site below; never the own site at config
        assert!(said(&[("wy/x/sys/links", "install")], "config").contains("not a site below"));
        assert!(said(&[("wy/s/sys/links", "install")], "config")
            .contains("config only for actions on sites below"));
        assert!(said(&[("downstream/mock/p0", "")], "config")
            .contains("config only for actions on sites below"));
        // amendment 2026-12-23: a set of one node of sys, downstream or storage below
        for path in [
            "wy/d/downstream/mock/p0",
            "wy/d/storage/x",
            "wy/p/sys/allow_all_links",
        ] {
            check(&[(path, "")], "config").unwrap();
        }
        assert!(said(&[("wy/d/downstream/mock/p0", "")], "write")
            .contains("needs permissions.maxperm config"));
        assert!(said(&[("wy/d/dataflows/f", "")], "config").contains("only deploys a flow"));
        // only an exact action or set of sys, downstream or storage: no other section, no
        // pattern, no set of a section itself
        for t in [
            ("wy/d/downstream", ""),
            ("wy/d/upstream/s", ""),
            ("wy/d/downstream/*", ""),
            ("wy/d/upstream/s", "remove"),
            ("wy/d/pub/m", "edit"),
            ("wy/d/sys/*", "install"),
            ("wy/d/sys/**", "install"),
            ("wy/d/storage/**", "publish"),
        ] {
            assert!(
                said(&[t], "config").contains("only an action or a set of sys, downstream"),
                "{t:?}"
            );
        }
        // amendment 2026-12-21: any action of storage below, and start, stop, reload or remove
        // of one flow below
        check(&[("wy/d/storage", "publish")], "config").unwrap();
        check(&[("wy/p/storage/plant/limits", "delete")], "config").unwrap();
        for a in ["start", "stop", "reload", "remove"] {
            check(&[("wy/d/dataflows/f", a)], "config").unwrap();
        }
        // amendment 2026-12-23: a deploy below; nothing else of the root, no rollback, no
        // trigger, no library
        // (the flow it carries is checked by `who_places_a_flow_below_holds_what_it_does`)
        action_below("wy/d/dataflows/~act/deploy", "d").unwrap();
        for (path, action) in [
            ("wy/d/dataflows/f", "deploy"),
            ("wy/d/dataflows", "put_artifact"),
            ("wy/d/dataflows", "put_block"),
            ("wy/d/dataflows", "remove_block"),
            ("wy/d/dataflows", "start"),
            ("wy/d/dataflows/f", "rollback"),
            ("wy/d/dataflows/f", "trigger"),
            ("wy/d/dataflows/f", "watch"),
            ("wy/d/dataflows/f/nodes/n", "start"),
        ] {
            assert!(
                said(&[(path, action)], "config").contains("only deploys a flow"),
                "{path} {action}"
            );
        }
        // the own site stays out of config in every section
        for path in ["wy/s/storage", "wy/s/dataflows/f"] {
            assert!(said(&[(path, "remove")], "config")
                .contains("config only for actions on sites below"));
        }
        // and a target below in the new sections still needs a config flow on a site below
        assert!(said(&[("wy/d/storage", "publish")], "write")
            .contains("needs permissions.maxperm config"));
        assert!(said(&[("wy/x/dataflows/f", "stop")], "config").contains("not a site below"));
    }

    /// ADR 0075, amendments 2026-12-21 and 2026-12-23: a flow of an upstream site (a `flow:`
    /// subject whose token a limited key signed) runs only `deploy` and `start`, `stop`,
    /// `reload` and `remove` of a flow here; a person, the gateway or an admin key as their
    /// level says.
    #[test]
    fn flows_from_above_only_start_stop_reload_remove() {
        let flow = deployer_caller("flow:fleet@top", true);
        for a in ["start", "stop", "reload", "remove"] {
            flow_from_above_may("f", a, &flow).unwrap();
        }
        flow_from_above_may("", "deploy", &flow).unwrap();
        assert!(flow_from_above(&flow));
        for (path, a) in [
            ("f", "deploy"),
            ("", "put_artifact"),
            ("", "put_block"),
            ("", "remove_block"),
            ("", "validate"),
            ("", "start"),
            ("f", "rollback"),
            ("f", "trigger"),
            ("f", "watch"),
            ("f", "history"),
        ] {
            let e = flow_from_above_may(path, a, &flow).unwrap_err();
            assert_eq!(e.status, Status::PermissionDenied, "{path} {a}");
        }
        // a person from above, and anyone of this site, are not held back here
        for who in [
            deployer_caller("user:u@top", true),
            deployer_caller("flow:x", false),
            deployer_caller("user:u", false),
        ] {
            flow_from_above_may("", "deploy", &who).unwrap();
            flow_from_above_may("f", "trigger", &who).unwrap();
        }
        // the signer decides, not the name: a caller whose token a flow key signed is a flow
        // whatever its subject says (the SDK refuses such a token; this holds without it)
        let mut named = deployer_caller("user:u@top", true);
        if let Some(signer) = named.signer.as_mut() {
            signer.subjects = vec![wyrm_link_sdk::Subject::flows()];
        }
        assert!(flow_from_above(&named));
        for (path, a) in [("", "rollback"), ("", "put_block"), ("f", "trigger")] {
            let e = flow_from_above_may(path, a, &named).unwrap_err();
            assert_eq!(e.status, Status::PermissionDenied, "{path} {a}");
        }
        flow_from_above_may("f", "stop", &named).unwrap();
        // a key bound to other subjects (the gateway's users) is no flow
        if let Some(signer) = named.signer.as_mut() {
            signer.subjects = vec![wyrm_link_sdk::Subject::users()];
        }
        assert!(!flow_from_above(&named));
        flow_from_above_may("", "put_block", &named).unwrap();
    }

    /// ADR 0075, amendment 2026-12-21: what keeps a flow from above from giving a flow here
    /// rights its own proofs would not: a caller whose token a limited key signed (as a flow
    /// key from above is trusted on `dataflows`) and that carries no `auth` proves no command
    /// target here with its own token and reads no source; and its key is no proof key, so a
    /// proof it signs is rejected.
    #[test]
    fn a_limited_caller_without_auth_proves_no_target_here() {
        use wyrm_client::TokenSource as _;
        let flow_key = SigningKey::from_bytes(&[41; 32]);
        let admin = SigningKey::from_bytes(&[42; 32]);
        // the engine checks proofs with its admin keys and its proof keys (`upstream_trust`);
        // a flow key from above is in neither: the SDK trusts it on requests only
        let verifier = Verifier::new(vec![admin.verifying_key()], "s");
        let trust = ProofTrust {
            verifier: &verifier,
            own_keys: &[admin.verifying_key()],
            below: &[],
        };
        let target = "wy/s/downstream/mock/p0/~act/edit";
        let def = below_def(&[("downstream/mock/p0", "edit")], "write");
        let who = deployer_caller("flow:fleet@top", true);
        // no proofs at all
        let e = proves_targets(&def, None, &who, "s", &trust).unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        // a proof the flow key signs for the target: not a key the proofs are checked with
        let tok = SigningTokens::new(flow_key, "s")
            .subject("flow:fleet@top")
            .max(Perm::Config)
            .grants(vec![Grant {
                k: target.into(),
                p: Perm::Config,
            }])
            .token(target)
            .unwrap();
        let proofs = proof_args(&[(target, tok)]);
        let e = proves_targets(&def, Some(&proofs), &who, "s", &trust).unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        // and a flow with a source needs the caller's `auth`, which a flow token never has
        let Value::Map(mut m) = below_def(&[], "read") else {
            panic!("a map")
        };
        let src = Value::Map(BTreeMap::from([
            ("type".to_owned(), Value::from("subscribe")),
            ("key".to_owned(), Value::from("downstream/mock/p0")),
        ]));
        m.insert(
            "nodes".into(),
            Value::Map(BTreeMap::from([("src".to_owned(), src)])),
        );
        let e = reads_sources(&Value::Map(m), &who, "s").unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
    }

    fn proof_args(proofs: &[(&str, Vec<u8>)]) -> actions::Proofs {
        actions::Proofs(
            proofs
                .iter()
                .map(|(k, t)| ((*k).to_owned(), t.clone()))
                .collect(),
        )
    }

    /// An agent's key that holds the whole section still reaches no library and no preview.
    #[test]
    fn an_agent_key_runs_two_actions_of_the_engine() {
        let key = SigningKey::from_bytes(&[9; 32]).verifying_key();
        let trusted = wyrm_link_sdk::agent::flow_key(key, "s", "agent", &["dataflows".to_owned()]);
        let mut agent = caller(None);
        agent.perm = Perm::Read;
        agent.signer = trusted.map(|k| wyrm_link_sdk::auth::Signer {
            scopes: k.scopes.into_iter().map(|s| (s, k.cap)).collect(),
            subjects: vec![k.subject],
        });
        assert!(agent.signer.is_some());
        for a in ["validate", "node_types"] {
            agent_may("", a, &agent).unwrap();
        }
        for a in [
            "preview",
            "get_block",
            "list_blocks",
            "put_block",
            "deploy",
            "put_artifact",
        ] {
            let e = agent_may("", a, &agent).unwrap_err();
            assert_eq!(e.status, Status::PermissionDenied, "{a}");
        }
        // a flow of its prefixes is read as its level says
        agent_may("f", "ports", &agent).unwrap();
        // and nobody else is held back here
        agent_may("", "preview", &deployer_caller("user:u", false)).unwrap();
        agent_may("", "preview", &deployer_caller("user:u@top", true)).unwrap();
    }

    fn deployer_caller(sub: &str, from_above: bool) -> Caller {
        let mut c = caller(None);
        if let Some(claims) = c.claims.as_mut() {
            claims.sub = sub.into();
        }
        c.perm = Perm::Config;
        if from_above {
            c.signer = Some(vec![("wy/s/dataflows".into(), Perm::Config)].into());
        }
        c
    }

    /// ADR 0075 §4: a proof for a target below is a token of that site, at config, signed by a
    /// key of this site, with the deployer's subject or the one this site's gateway gives it
    /// there (`<sub>@<site>`); the key that signed it is kept for the re-check.
    #[test]
    fn proofs_for_sites_below() {
        use wyrm_client::TokenSource as _;
        let admin = SigningKey::from_bytes(&[3; 32]);
        let gateway = SigningKey::from_bytes(&[4; 32]);
        let above = SigningKey::from_bytes(&[5; 32]);
        let own = vec![admin.verifying_key(), gateway.verifying_key()];
        // as the engine is started: this site's keys are its admin keys, an upstream's key is
        // a limited key scoped to this site's sections
        let verifier =
            Verifier::new(own.clone(), "s").with_limited(vec![wyrm_link_sdk::LimitedKey {
                key: above.verifying_key(),
                cap: Perm::Config,
                scopes: vec!["wy/s/downstream".into()],
                subject: wyrm_link_sdk::Subject::Any,
            }]);
        let below = vec!["d".to_owned()];
        let trust = ProofTrust {
            verifier: &verifier,
            own_keys: &own,
            below: &below,
        };
        let t = "wy/d/sys/links/~act/install";
        let def = below_def(&[("wy/d/sys/links", "install")], "config");
        let tok = |key: &SigningKey, site: &str, sub: &str, max: Perm| {
            SigningTokens::new(key.clone(), site)
                .subject(sub)
                .max(max)
                .grants(vec![Grant {
                    k: "wy/**".into(),
                    p: Perm::Config,
                }])
                .token(t)
                .unwrap()
        };
        // the gateway's proof for a user of this site: `user:u@s` on site d
        let user = deployer_caller("user:u", false);
        let args = proof_args(&[(t, tok(&gateway, "d", "user:u@s", Perm::Config))]);
        let key = proves_targets(&def, Some(&args), &user, "s", &trust).unwrap();
        assert_eq!(key, Some(gateway.verifying_key()));
        // an admin key's proof with the same subject
        let svc = deployer_caller("svc:wyr", false);
        let args = proof_args(&[(t, tok(&admin, "d", "svc:wyr", Perm::Config))]);
        assert_eq!(
            proves_targets(&def, Some(&args), &svc, "s", &trust).unwrap(),
            Some(admin.verifying_key())
        );
        let refused = |who: &Caller, proof: Vec<u8>| {
            let args = proof_args(&[(t, proof)]);
            proves_targets(&def, Some(&args), who, "s", &trust).unwrap_err()
        };
        // capped at write (a session the step-up did not confirm): not config
        let e = refused(&user, tok(&gateway, "d", "user:u@s", Perm::Write));
        assert_eq!(e.status, Status::PermissionDenied);
        assert!(
            e.message.contains("does not give the deployer config"),
            "{e}"
        );
        // another subject, a token of this site, a key from above
        assert!(refused(&user, tok(&gateway, "d", "user:x@s", Perm::Config))
            .message
            .contains("does not give the deployer config"));
        assert!(refused(&user, tok(&gateway, "s", "user:u", Perm::Config))
            .message
            .contains("proof rejected"));
        assert!(refused(&user, tok(&above, "d", "user:u@s", Perm::Config))
            .message
            .contains("proof rejected"));
        // a deployer whose own token came from above proves nothing below
        let up = deployer_caller("user:u@top", true);
        assert!(refused(&up, tok(&gateway, "d", "user:u@top", Perm::Config))
            .message
            .contains("only a deployer of this site"));
        // a proof bound to a definition (claim `args`) proves that one only
        let bound = |def: &Value| {
            SigningTokens::new(gateway.clone(), "d")
                .subject("user:u@s")
                .grants(vec![Grant {
                    k: "wy/**".into(),
                    p: Perm::Config,
                }])
                .max(Perm::Config)
                .bound_to(wyrm_client::proof_binding(def))
                .token(t)
                .unwrap()
        };
        let args = proof_args(&[(t, bound(&def))]);
        assert!(proves_targets(&def, Some(&args), &user, "s", &trust).is_ok());
        assert!(refused(&user, bound(&Value::Null))
            .message
            .contains("another definition"));
        // no proof at all
        let e = proves_targets(&def, Some(&proof_args(&[])), &user, "s", &trust).unwrap_err();
        assert!(e.message.contains("no proof"), "{e}");
        // a site not below: refused for that before any proof is read
        let elsewhere = below_def(&[("wy/x/sys/links", "install")], "config");
        let e = proves_targets(&elsewhere, Some(&proof_args(&[])), &user, "s", &trust).unwrap_err();
        assert_eq!(e.status, Status::InvalidParameter);
        assert!(e.message.contains("not a site below"), "{e}");
    }

    /// A fleet job: an instance of `job` (an action on `wy/{item}/sys/links`) once per item.
    fn fleet_def(items: &[&str]) -> Value {
        let m = |kv: &[(&str, Value)]| {
            Value::Map(
                kv.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        let job = m(&[(
            "nodes",
            m(&[(
                "go",
                m(&[
                    ("type", Value::from("invoke")),
                    ("path", Value::from("wy/{item}/sys/links")),
                    ("action", Value::from("install")),
                ]),
            )]),
        )]);
        let list = Value::Array(items.iter().map(|i| Value::from(*i)).collect());
        m(&[
            ("id", Value::from("fleet")),
            ("blocks", m(&[("job", job)])),
            (
                "nodes",
                m(&[(
                    "j",
                    m(&[
                        ("type", Value::from("block:job")),
                        ("each", m(&[("items", list)])),
                    ]),
                )]),
            ),
            ("permissions", m(&[("maxperm", Value::from("config"))])),
        ])
    }

    /// ADR 0076 amendment 2026-12-21: each copy of a list expansion has its own target, its
    /// own step 7b check and its own proof; an item never reaches a target no proof covers.
    #[test]
    fn each_copy_is_proved_and_checked_on_its_own() {
        use wyrm_client::TokenSource as _;
        let gateway = SigningKey::from_bytes(&[4; 32]);
        let own = vec![gateway.verifying_key()];
        let verifier = Verifier::new(own.clone(), "s");
        let below = vec!["d".to_owned(), "p".to_owned()];
        let trust = ProofTrust {
            verifier: &verifier,
            own_keys: &own,
            below: &below,
        };
        let tok = |site: &str, t: &str| {
            SigningTokens::new(gateway.clone(), site)
                .subject("user:u@s")
                .max(Perm::Config)
                .grants(vec![Grant {
                    k: "wy/**".into(),
                    p: Perm::Config,
                }])
                .token(t)
                .unwrap()
        };
        let user = deployer_caller("user:u", false);
        let (td, tp) = ("wy/d/sys/links/~act/install", "wy/p/sys/links/~act/install");
        let def = fleet_def(&["d", "p"]);
        assert_eq!(command_targets(&def, "s").unwrap(), [td, tp]);
        // a proof per copy: accepted
        let args = proof_args(&[(td, tok("d", td)), (tp, tok("p", tp))]);
        assert_eq!(
            proves_targets(&def, Some(&args), &user, "s", &trust).unwrap(),
            Some(gateway.verifying_key())
        );
        // the proof of one copy is missing: refused, naming that copy's target
        let args = proof_args(&[(td, tok("d", td))]);
        let e = proves_targets(&def, Some(&args), &user, "s", &trust).unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        assert!(
            e.message.starts_with(tp) && e.message.contains("no proof"),
            "{e}"
        );
        // one copy's proof given for the other copy's key proves nothing there
        let args = proof_args(&[(td, tok("d", td)), (tp, tok("d", td))]);
        assert!(proves_targets(&def, Some(&args), &user, "s", &trust).is_err());
        // an item that is not a site below: step 7b refuses that copy's target
        let elsewhere = fleet_def(&["d", "x"]);
        let e = proves_targets(&elsewhere, Some(&proof_args(&[])), &user, "s", &trust).unwrap_err();
        assert_eq!(e.status, Status::InvalidParameter);
        assert!(
            e.message.contains("wy/x/sys/links/~act/install")
                && e.message.contains("not a site below"),
            "{e}"
        );
        // an item that is the own site: no config on the broker that runs the flow
        let own_site = fleet_def(&["s"]);
        let parsed = def::parse(&own_site).unwrap();
        assert!(matches!(
            check_below(&parsed, "s", &below),
            Err(def::DefError::MaxPermConfig)
        ));
        let args = proof_args(&[(
            "wy/s/sys/links/~act/install",
            tok("s", "wy/s/sys/links/~act/install"),
        )]);
        let e = proves_targets(&own_site, Some(&args), &user, "s", &trust).unwrap_err();
        assert_eq!(e.status, Status::InvalidParameter);
    }

    /// A flow's tokens carry, per target, the target's site and level (ADR 0075): `write` on
    /// its own site as `flow:<id>`, `config` below as `flow:<id>@<site>`.
    #[test]
    fn flow_tokens_name_the_site_of_each_target() {
        use wyrm_client::TokenSource as _;
        let key = SigningKey::from_bytes(&[6; 32]);
        let mut sites = BTreeMap::new();
        sites.insert(
            "s".to_owned(),
            SigningTokens::new(key.clone(), "s")
                .subject("flow:f")
                .max(Perm::Write)
                .grants(vec![Grant {
                    k: "wy/s/downstream/m/p/~set".into(),
                    p: Perm::Write,
                }]),
        );
        sites.insert(
            "d".to_owned(),
            SigningTokens::new(key, "d")
                .subject("flow:f@s")
                .max(Perm::Config)
                .grants(vec![Grant {
                    k: "wy/d/sys/links/~act/install".into(),
                    p: Perm::Config,
                }]),
        );
        let tokens = FlowTokens(sites);
        let claims = |t: Vec<u8>| -> PtokClaims {
            wyrm_core::codec::from_slice(wyrm_core::ptok::split(&t).unwrap().claims).unwrap()
        };
        let c = claims(tokens.token("wy/d/sys/links/~act/install").unwrap());
        assert_eq!((c.site.as_str(), c.sub.as_str()), ("d", "flow:f@s"));
        assert_eq!(c.grants[0].p, Perm::Config);
        let c = claims(tokens.token("wy/s/downstream/m/p/~set").unwrap());
        assert_eq!(
            (c.site.as_str(), c.sub.as_str(), c.max),
            ("s", "flow:f", Perm::Write)
        );
        assert!(tokens.token("wy/x/sys/links/~act/install").is_none());
        assert_eq!(target_level("wy/s/downstream/m/p/~set", "s"), Perm::Write);
        assert_eq!(
            target_level("wy/d/sys/links/~act/install", "s"),
            Perm::Config
        );
    }

    /// Issue #205: the host's own check of a `wasm` node in [`compile`] (its artifact is in
    /// the store), with the text it refuses with. Its `WasmCfg::parse` cannot refuse there:
    /// `def::compile` parsed the same config already (`nodes::ports`), so only the artifact
    /// check is reached.
    #[test]
    fn a_wasm_node_without_its_artifact_is_refused_with_its_place() {
        let dir = std::env::temp_dir().join(format!("wyrm-engine-wasm-{}", std::process::id()));
        let artifacts = Artifacts::new(&dir);
        let hash = "0".repeat(64);
        let def = Value::Map(
            [
                ("id".to_owned(), Value::from("f")),
                (
                    "nodes".to_owned(),
                    Value::Map(
                        [(
                            "w".to_owned(),
                            Value::Map(
                                [
                                    ("type".to_owned(), Value::from("wasm")),
                                    ("artifact".to_owned(), Value::from(hash.as_str())),
                                ]
                                .into(),
                            ),
                        )]
                        .into(),
                    ),
                ),
            ]
            .into(),
        );
        let e = compile(&def, &artifacts, "s", &[]).unwrap_err();
        assert!(matches!(e, def::DefError::Wasm { .. }), "{e:?}");
        assert_eq!(
            e.to_string(),
            format!("nodes.w.artifact: no artifact {hash}")
        );
    }

    /// ADR 0038 §3: `watch` and `ports` name the first source the caller may not read.
    #[test]
    fn a_watcher_reads_every_source() {
        let m = |kv: &[(&str, Value)]| {
            Value::Map(
                kv.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        let src = |k: &str| m(&[("type", Value::from("subscribe")), ("key", Value::from(k))]);
        let def = def::parse(&m(&[
            ("id", Value::from("f")),
            (
                "nodes",
                m(&[("a", src("downstream/l/p")), ("b", src("storage/x"))]),
            ),
        ]))
        .unwrap();
        let g = |k: &str| Grant {
            k: k.into(),
            p: Perm::Read,
        };
        let e = reads_sources_of(&def, &caller(None), "s", "the caller").unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        let one = caller(Some(vec![g("wy/s/downstream/**")]));
        let e = reads_sources_of(&def, &one, "s", "the caller").unwrap_err();
        assert!(
            e.message
                .contains("wy/s/storage/x: the caller may not read it"),
            "{e}"
        );
        let both = caller(Some(vec![g("wy/s/downstream/**"), g("wy/s/storage/**")]));
        reads_sources_of(&def, &both, "s", "the caller").unwrap();
        reads_flow(&def, &both, "s").unwrap();
    }

    /// Security review of ADR 0038: an `invoke` node's output carries its target's answer, so
    /// a watcher reads every command target too.
    #[test]
    fn a_watcher_reads_every_command_target() {
        let m = |kv: &[(&str, Value)]| {
            Value::Map(
                kv.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        let s = |x: &str| Value::from(x);
        let def = def::parse(&m(&[
            ("id", s("f")),
            (
                "nodes",
                m(&[
                    (
                        "a",
                        m(&[("type", s("subscribe")), ("key", s("downstream/l/p"))]),
                    ),
                    (
                        "cmd",
                        m(&[
                            ("type", s("invoke")),
                            ("path", s("downstream/secret/dev")),
                            ("action", s("read_all")),
                        ]),
                    ),
                    ("w", m(&[("type", s("set")), ("path", s("storage/out"))])),
                ]),
            ),
            ("permissions", m(&[("maxperm", s("write"))])),
        ]))
        .unwrap();
        let g = |k: &str| Grant {
            k: k.into(),
            p: Perm::Read,
        };
        let sources = caller(Some(vec![g("wy/s/downstream/l/**")]));
        let e = reads_flow(&def, &sources, "s").unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        assert!(
            e.message
                .contains("wy/s/downstream/secret/dev: the caller may not read it"),
            "{e}"
        );
        let no_set = caller(Some(vec![
            g("wy/s/downstream/l/**"),
            g("wy/s/downstream/secret/**"),
        ]));
        let e = reads_flow(&def, &no_set, "s").unwrap_err();
        assert!(e.message.contains("wy/s/storage/out:"), "{e}");
        // a deny grant on the target comes first and decides
        let denied = caller(Some(vec![
            Grant {
                k: "wy/s/downstream/secret/**".into(),
                p: Perm::None,
            },
            g("wy/s/**"),
        ]));
        assert!(reads_flow(&def, &denied, "s").is_err());
        let all = caller(Some(vec![g("wy/s/**")]));
        reads_flow(&def, &all, "s").unwrap();
        // no `auth` at all
        assert!(reads_flow(&def, &caller(None), "s").is_err());
    }

    /// ADR 0040 §1: a scope is read whole. A deny grant on a part refuses it wherever it
    /// stands before the grant that covers it; a read grant on a part leaves the rest to the
    /// grants after it.
    #[test]
    fn a_scope_is_read_whole() {
        let g = |k: &str, p: Perm| Grant { k: k.into(), p };
        let scope = "wy/s/downstream/modbus/line1/**";
        assert!(reads_key(&[g("wy/s/downstream/**", Perm::Read)], scope));
        assert!(reads_key(&[g(scope, Perm::Read)], scope));
        // a part only
        assert!(!reads_key(
            &[g("wy/s/downstream/modbus/line1/t1", Perm::Read)],
            scope
        ));
        // a part, then the whole
        assert!(reads_key(
            &[
                g("wy/s/downstream/modbus/line1/t1", Perm::Write),
                g("wy/s/downstream/**", Perm::Read)
            ],
            scope
        ));
        // a deny on a part, before or after another part
        assert!(!reads_key(
            &[
                g("wy/s/downstream/modbus/line1/secret/**", Perm::None),
                g("wy/s/**", Perm::Read)
            ],
            scope
        ));
        assert!(!reads_key(
            &[
                g("wy/s/downstream/modbus/line1/t1", Perm::Read),
                g("wy/s/downstream/modbus/line1/secret", Perm::None),
                g("wy/s/**", Perm::Read)
            ],
            scope
        ));
        // a deny after the grant that covers it never applies
        assert!(reads_key(
            &[
                g("wy/s/**", Perm::Read),
                g("wy/s/downstream/modbus/line1/secret", Perm::None)
            ],
            scope
        ));
        assert!(!reads_key(&[], scope));
        // the deploy check names the scope
        let m = |kv: &[(&str, Value)]| {
            Value::Map(
                kv.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        let def = def::parse(&m(&[
            ("id", Value::from("f")),
            (
                "nodes",
                m(&[(
                    "a",
                    m(&[
                        ("type", Value::from("subscribe")),
                        ("key", Value::from("downstream/modbus/line1/t1")),
                        ("key_scope", Value::from("downstream/modbus/line1/**")),
                    ]),
                )]),
            ),
        ]))
        .unwrap();
        let one = caller(Some(vec![g("wy/s/downstream/modbus/line1/t1", Perm::Read)]));
        let e = reads_sources_of(&def, &one, "s", "the deployer").unwrap_err();
        assert!(
            e.message
                .contains("wy/s/downstream/modbus/line1/**: the deployer may not read it"),
            "{e}"
        );
        assert!(reads_flow(&def, &one, "s").is_err());
        let all = caller(Some(vec![g("wy/s/downstream/modbus/**", Perm::Read)]));
        reads_sources_of(&def, &all, "s", "the deployer").unwrap();
        reads_flow(&def, &all, "s").unwrap();
        // the compiler's site check covers a scope
        let bad = def::parse(&m(&[
            ("id", Value::from("f")),
            (
                "nodes",
                m(&[(
                    "a",
                    m(&[
                        ("type", Value::from("subscribe")),
                        ("key_scope", Value::from("wy/*/downstream/**")),
                    ]),
                )]),
            ),
        ]))
        .unwrap();
        let e = check_sources(&bad, "s", &[]).unwrap_err();
        assert!(e.to_string().contains("nodes.a.key_scope"), "{e}");
    }

    /// ADR 0075, amendment 2026-12-23: a flow reads `downstream`, `dataflows`, `storage` and
    /// `sys` of a site below its broker, by a key or a scope; its deployer and every watcher
    /// hold read there as the gateway writes their grants for that site, and `config` on `sys`.
    #[test]
    fn sources_below_follow_adr_0075() {
        let m = |e: &[(&str, Value)]| {
            Value::Map(
                e.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        let flow = |ty: &str, field: &str, key: &str| {
            def::parse(&m(&[
                ("id", Value::from("f")),
                (
                    "nodes",
                    m(&[(
                        "a",
                        m(&[("type", Value::from(ty)), (field, Value::from(key))]),
                    )]),
                ),
            ]))
            .unwrap()
        };
        let below = ["d".to_owned()];
        for (ty, field, key) in [
            ("subscribe", "key", "wy/d/downstream/mock/p0"),
            ("subscribe", "key_scope", "wy/d/downstream/mock/**"),
            ("load_value", "key", "wy/d/storage/limits/high"),
            ("get_node", "key", "wy/d/sys/links/mock"),
            ("list_children", "path", "wy/d/sys/links"),
            ("load_history", "key", "wy/d/dataflows/f/nodes/n"),
        ] {
            check_sources(&flow(ty, field, key), "s", &below).unwrap();
        }
        // a scope in `sys` of a site below passes the node's own check too (the compiler),
        // and one in the flow's own `sys` is still refused for the site it runs on
        let scoped = |scope: &str| {
            m(&[
                ("id", Value::from("f")),
                (
                    "nodes",
                    m(&[(
                        "a",
                        m(&[
                            ("type", Value::from("subscribe")),
                            ("key_scope", Value::from(scope)),
                        ]),
                    )]),
                ),
            ])
        };
        let (def, _) = def::compile(&scoped("wy/d/sys/links/*")).unwrap();
        check_sources(&def, "s", &below).unwrap();
        let own = match def::compile(&scoped("wy/s/sys/links/*")) {
            Ok((def, _)) => check_sources(&def, "s", &below).unwrap_err().to_string(),
            Err(e) => e.to_string(),
        };
        assert!(own.contains("wy/s/sys/links/*"), "{own}");
        // a watcher of a flow that commands `sys` below reads it as a source there: config
        let cmd = def::parse(&below_def(&[("wy/d/sys", "get_permissions")], "config")).unwrap();
        let g = |k: &str, p: Perm| Grant { k: k.into(), p };
        let e = reads_flow(&cmd, &caller(Some(vec![g("wy/**", Perm::Read)])), "s").unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        let mut admin = caller(Some(vec![g("wy/**", Perm::Config)]));
        reads_flow(&cmd, &admin, "s").unwrap();
        admin.signer = Some(vec![("wy/s".into(), Perm::Config)].into());
        assert!(reads_flow(&cmd, &admin, "s").is_err());
        let said = |ty: &str, field: &str, key: &str| {
            check_sources(&flow(ty, field, key), "s", &below)
                .unwrap_err()
                .to_string()
        };
        // a site that is not below, and what no flow reads on any site
        assert!(said("subscribe", "key", "wy/x/downstream/mock/p0").contains("a site below"));
        assert!(said("subscribe", "key_scope", "wy/x/sys/**").contains("a site below"));
        for key in [
            "wy/d/upstream/s",
            "wy/d/pub/m",
            "wy/s/sys/links",
            "sys/audit/x",
        ] {
            assert!(said("subscribe", "key", key).contains(", not wy/"), "{key}");
        }
        assert!(said("subscribe", "key_scope", "wy/*/downstream/**").contains("key_scope"));

        // the deployer's rights: its grants name this site, and read there as for `d`
        let g = |k: &str, p: Perm| Grant { k: k.into(), p };
        let low = flow("subscribe", "key_scope", "wy/d/downstream/mock/**");
        let reads = caller(Some(vec![g("wy/s/downstream/**", Perm::Read)]));
        reads_sources_of(&low, &reads, "s", "the deployer").unwrap();
        reads_flow(&low, &reads, "s").unwrap();
        let other = caller(Some(vec![g("wy/s/storage/**", Perm::Read)]));
        assert!(reads_sources_of(&low, &other, "s", "the deployer").is_err());
        assert!(reads_sources_of(&low, &caller(None), "s", "the deployer").is_err());
        // `sys` below: `config`, not read
        let sys = flow("list_children", "path", "wy/d/sys/links");
        let reader = caller(Some(vec![g("wy/**", Perm::Read)]));
        let e = reads_sources_of(&sys, &reader, "s", "the deployer").unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        let admin = caller(Some(vec![g("wy/**", Perm::Config)]));
        reads_sources_of(&sys, &admin, "s", "the deployer").unwrap();
        // a trigger of a reader asks the same of its caller
        let n = &sys.nodes["a"];
        assert!(triggers(n, &reader, "s").is_err());
        triggers(n, &admin, "s").unwrap();
    }

    /// ADR 0075, amendment 2026-12-23: a block that deploys a flow below carries that flow as
    /// a constant, and whoever deploys or triggers it holds what the placed flow reads and
    /// commands there. A right to deploy flows below is not a right to write its devices.
    #[test]
    fn who_places_a_flow_below_holds_what_it_does() {
        let m = |e: &[(&str, Value)]| {
            Value::Map(
                e.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        let inner = |maxperm: &str| {
            m(&[
                ("id", Value::from("placed")),
                ("permissions", m(&[("maxperm", Value::from(maxperm))])),
                (
                    "nodes",
                    m(&[
                        (
                            "a",
                            m(&[
                                ("type", Value::from("subscribe")),
                                ("key", Value::from("storage/src")),
                            ]),
                        ),
                        (
                            "b",
                            m(&[
                                ("type", Value::from("set")),
                                ("path", Value::from("downstream/mock/p1")),
                            ]),
                        ),
                    ]),
                ),
                (
                    "edges",
                    Value::Array(vec![Value::Array(vec![
                        Value::from("a.out"),
                        Value::from("b.in"),
                    ])]),
                ),
            ])
        };
        let outer = |args: Value, wired: bool| {
            let mut nodes = vec![(
                "dep",
                m(&[
                    ("type", Value::from("invoke")),
                    ("path", Value::from("wy/d/dataflows")),
                    ("action", Value::from("deploy")),
                    ("args", args),
                ]),
            )];
            let mut edges = Vec::new();
            if wired {
                nodes.push((
                    "c",
                    m(&[
                        ("type", Value::from("subscribe")),
                        ("key", Value::from("storage/def")),
                    ]),
                ));
                edges.push(Value::Array(vec![
                    Value::from("c.out"),
                    Value::from("dep.arg.def"),
                ]));
            }
            m(&[
                ("id", Value::from("fleet")),
                ("permissions", m(&[("maxperm", Value::from("config"))])),
                ("nodes", m(&nodes)),
                ("edges", Value::Array(edges)),
            ])
        };
        let g = |k: &str, p: Perm| Grant { k: k.into(), p };
        let below = ["d".to_owned()];
        let good = def::parse(&outer(m(&[("def", inner("write"))]), false)).unwrap();
        check_below(&good, "s", &below).unwrap();
        // the placed flow is a constant of the block, it parses, it keeps the bounds below
        for (args, wired, why) in [
            (m(&[("def", Value::from("$in"))]), false, "constant map"),
            (m(&[]), false, "constant map"),
            (m(&[("def", m(&[("nodes", Value::UInt(1))]))]), false, ""),
            (m(&[("def", inner("config"))]), false, "stays at write"),
        ] {
            let def = def::parse(&outer(args, wired)).unwrap();
            let e = match check_below(&def, "s", &below) {
                Err(e) => e.to_string(),
                Ok(()) => panic!("accepted: {why}"),
            };
            assert!(e.starts_with("nodes.dep.args.def: "), "{e}");
            assert!(e.contains(why), "{why}: {e}");
        }
        // nothing binds `def` after the deploy: the block has no port `arg.def`, so an edge,
        // a constant of the node and a repeat's column to it do not compile, and a constant
        // that an instance of a custom block gives is checked as the block's own
        let dep = |extra: &[(&str, Value)]| {
            let mut n = vec![
                ("type", Value::from("invoke")),
                ("path", Value::from("wy/d/dataflows")),
                ("action", Value::from("deploy")),
                ("args", m(&[("def", inner("write"))])),
            ];
            n.extend(extra.iter().cloned());
            m(&n)
        };
        let config = ("permissions", m(&[("maxperm", Value::from("config"))]));
        let job = m(&[
            ("nodes", m(&[("dep", dep(&[]))])),
            (
                "inputs",
                Value::Array(vec![m(&[
                    ("name", Value::from("d")),
                    ("to", Value::from("dep.arg.def")),
                ])]),
            ),
        ]);
        let bound = [
            // an edge
            outer(m(&[("def", inner("write"))]), true),
            // a constant of the node's ports
            m(&[
                ("id", Value::from("fleet")),
                config.clone(),
                (
                    "nodes",
                    m(&[(
                        "dep",
                        dep(&[("values", m(&[("arg.def", inner("config"))]))]),
                    )]),
                ),
            ]),
            // a block input, given by the instance
            m(&[
                ("id", Value::from("fleet")),
                config.clone(),
                ("blocks", m(&[("job", job.clone())])),
                (
                    "nodes",
                    m(&[(
                        "j",
                        m(&[
                            ("type", Value::from("block:job")),
                            ("values", m(&[("d", inner("config"))])),
                        ]),
                    )]),
                ),
            ]),
            // a block input, given by a column of a repeat
            m(&[
                ("id", Value::from("fleet")),
                config.clone(),
                ("blocks", m(&[("job", job)])),
                (
                    "nodes",
                    m(&[(
                        "r",
                        m(&[
                            ("type", Value::from("repeat")),
                            ("block", Value::from("job")),
                            ("columns", m(&[("d", Value::from("d"))])),
                        ]),
                    )]),
                ),
            ]),
        ];
        for (i, raw) in bound.iter().enumerate() {
            let e = match def::compile(raw) {
                Err(e) => e.to_string(),
                Ok((def, _)) => match check_below(&def, "s", &below) {
                    Err(e) => e.to_string(),
                    Ok(()) => panic!("case {i}: a binding of arg.def compiled"),
                },
            };
            // an action block takes no `values` at all; a constant an instance gives is
            // written into the block's config, so it is the flow that is checked
            let said = ["arg.def", "values", "stays at write", "arg.def"][i];
            assert!(e.contains(said), "case {i}: {e}");
        }
        // the same block with its `def` as a constant compiles
        def::compile(&outer(m(&[("def", inner("write"))]), false)).unwrap();
        // a caller from an upstream site (a limited key signed its token) reaches no site
        // below through a flow: not a source there, not a trigger of a command there
        let reads_below = def::parse(&m(&[
            ("id", Value::from("f")),
            (
                "nodes",
                m(&[(
                    "a",
                    m(&[
                        ("type", Value::from("subscribe")),
                        ("key", Value::from("wy/d/storage/x")),
                    ]),
                )]),
            ),
        ]))
        .unwrap();
        let mut above = caller(Some(vec![g("wy/**", Perm::Config)]));
        reads_sources_of(&reads_below, &above, "s", "the deployer").unwrap();
        triggers(&good.nodes["dep"], &above, "s").unwrap();
        above.signer = Some(vec![("wy/s".into(), Perm::Config)].into());
        let e = reads_sources_of(&reads_below, &above, "s", "the deployer").unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        assert!(e.message.contains("only by a caller of this site"), "{e}");
        let e = triggers(&good.nodes["dep"], &above, "s").unwrap_err();
        assert!(e.message.contains("only by a caller of this site"), "{e}");
        // its own site as before
        let own = def::parse(&m(&[
            ("id", Value::from("f")),
            (
                "nodes",
                m(&[(
                    "a",
                    m(&[
                        ("type", Value::from("subscribe")),
                        ("key", Value::from("storage/x")),
                    ]),
                )]),
            ),
        ]))
        .unwrap();
        reads_sources_of(&own, &above, "s", "the deployer").unwrap();

        // config on the flows of every site, read elsewhere: places nothing that writes
        let flows_only = caller(Some(vec![
            g("wy/s/dataflows/**", Perm::Config),
            g("wy/s/**", Perm::Read),
        ]));
        let e = holds_placed(&good, &flows_only, "s", "the deployer").unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        assert!(
            e.message
                .contains("wy/d/downstream/mock/p1/~set: the deployer does not hold write"),
            "{e}"
        );
        // write on the device, no read of the source
        let blind = caller(Some(vec![
            g("wy/s/storage/**", Perm::None),
            g("wy/s/**", Perm::Write),
        ]));
        let e = holds_placed(&good, &blind, "s", "the deployer").unwrap_err();
        assert!(
            e.message
                .contains("wy/d/storage/src: the deployer does not hold read"),
            "{e}"
        );
        // no `auth`: nothing is known of the deployer
        let e = holds_placed(&good, &caller(None), "s", "the deployer").unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        let writer = caller(Some(vec![g("wy/s/**", Perm::Write)]));
        holds_placed(&good, &writer, "s", "the deployer").unwrap();
        // a trigger of the block asks its caller the same, beside config on the deploy
        let n = &good.nodes["dep"];
        let e = triggers(n, &flows_only, "s").unwrap_err();
        assert!(e.message.contains("the caller does not hold write"), "{e}");
        triggers(n, &caller(Some(vec![g("wy/s/**", Perm::Config)])), "s").unwrap();
        // the re-check before each deploy command names the same keys
        let needs = placed(&good, "s").unwrap().remove(0).needs();
        assert_eq!(
            needs,
            [
                ("wy/d/storage/src".to_owned(), Perm::Read),
                ("wy/d/downstream/mock/p1/~set".to_owned(), Perm::Write),
            ]
        );
    }

    /// ADR 0075, amendment 2026-12-23: what a flow of an upstream site may deploy here.
    #[test]
    fn a_flow_from_above_deploys_a_flow_of_this_site_only() {
        let m = |e: &[(&str, Value)]| {
            Value::Map(
                e.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        let with = |source: &str, target: &str, maxperm: &str| {
            m(&[
                ("id", Value::from("f")),
                ("permissions", m(&[("maxperm", Value::from(maxperm))])),
                (
                    "nodes",
                    m(&[
                        (
                            "a",
                            m(&[
                                ("type", Value::from("subscribe")),
                                ("key", Value::from(source)),
                            ]),
                        ),
                        (
                            "b",
                            m(&[("type", Value::from("set")), ("path", Value::from(target))]),
                        ),
                    ]),
                ),
            ])
        };
        deploys_from_above(
            &with("downstream/mock/p0", "downstream/mock/p1", "write"),
            "s",
        )
        .unwrap();
        deploys_from_above(&with("wy/s/storage/a", "wy/s/storage/b", "write"), "s").unwrap();
        for (source, target, maxperm, why) in [
            (
                "downstream/mock/p0",
                "wy/d/downstream/mock/p1",
                "config",
                "stays at write",
            ),
            (
                "downstream/mock/p0",
                "wy/d/downstream/mock/p1",
                "write",
                "commands exact keys",
            ),
            (
                "downstream/mock/p0",
                "sys/links/mock",
                "write",
                "commands exact keys",
            ),
            (
                "downstream/mock/p0",
                "dataflows/g",
                "write",
                "commands exact keys",
            ),
            (
                "downstream/mock/p0",
                "downstream/mock/*",
                "write",
                "commands exact keys",
            ),
            (
                "wy/d/downstream/mock/p0",
                "downstream/mock/p1",
                "write",
                "reads this site",
            ),
            (
                "sys/audit/x",
                "downstream/mock/p1",
                "write",
                "reads this site",
            ),
        ] {
            let e = deploys_from_above(&with(source, target, maxperm), "s").unwrap_err();
            assert_eq!(e.status, Status::PermissionDenied, "{source} {target}");
            assert!(e.message.contains(why), "{source} {target}: {}", e.message);
        }
    }

    /// ADR 0040 §2 (security review): `trigger` asks of the caller what the deploy asked of
    /// the deployer's proof, `max(maxperm, write)` on the block's target. A flow whose token
    /// carried `config` must not be run by a caller that holds only `write` there.
    #[test]
    fn a_trigger_needs_the_rights_of_every_command_downstream() {
        let m = |kv: &[(&str, Value)]| {
            Value::Map(
                kv.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        let s = |x: &str| Value::from(x);
        let e = |a: &str, b: &str| Value::Array(vec![s(a), s(b)]);
        // r → set directly; r2 → not → hub → a custom block holding a set; lone stands alone
        let raw = m(&[
            ("id", s("f")),
            (
                "blocks",
                m(&[(
                    "writer",
                    m(&[
                        (
                            "inputs",
                            Value::Array(vec![m(&[("name", s("v")), ("to", s("w.in"))])]),
                        ),
                        ("outputs", Value::Array(vec![])),
                        (
                            "nodes",
                            m(&[(
                                "w",
                                m(&[("type", s("set")), ("path", s("downstream/l/sp"))]),
                            )]),
                        ),
                        ("edges", Value::Array(vec![])),
                    ]),
                )]),
            ),
            (
                "nodes",
                m(&[
                    (
                        "r",
                        m(&[("type", s("load_value")), ("key", s("downstream/l/t"))]),
                    ),
                    (
                        "w",
                        m(&[("type", s("set")), ("path", s("downstream/l/sp"))]),
                    ),
                    (
                        "r2",
                        m(&[("type", s("load_value")), ("key", s("downstream/l/t"))]),
                    ),
                    ("n", m(&[("type", s("not"))])),
                    ("h", m(&[("type", s("hub"))])),
                    ("b", m(&[("type", s("block:writer"))])),
                    (
                        "lone",
                        m(&[("type", s("load_value")), ("key", s("downstream/l/t"))]),
                    ),
                    ("show", m(&[("type", s("publish")), ("node", s("x"))])),
                ]),
            ),
            (
                "edges",
                Value::Array(vec![
                    e("r.out", "w.in"),
                    e("r2.out", "n.in"),
                    e("n.out", "h.in.0"),
                    e("h.out", "b.v"),
                    e("lone.out", "show.in"),
                ]),
            ),
            ("permissions", m(&[("maxperm", s("write"))])),
        ]);
        let (def, _) = def::compile(&raw).unwrap();
        let g = |k: &str, p: Perm| Grant { k: k.into(), p };
        let reader = caller(Some(vec![g("wy/s/**", Perm::Read)]));
        let writer = caller(Some(vec![g("wy/s/**", Perm::Write)]));
        // an isolated reader (into a publish only): read is enough
        trigger_rights(&def, "lone", &reader, "s").unwrap();
        // a reader that feeds a set, directly or through blocks and a custom block: write
        for id in ["r", "r2"] {
            let err = trigger_rights(&def, id, &reader, "s").unwrap_err();
            assert_eq!(err.status, Status::PermissionDenied, "{id}");
            assert!(err.message.contains("downstream of"), "{id}: {err}");
            trigger_rights(&def, id, &writer, "s").unwrap();
        }
        // write elsewhere is not write on the target downstream
        let elsewhere = caller(Some(vec![
            g("wy/s/downstream/l/sp/**", Perm::Read),
            g("wy/s/**", Perm::Write),
        ]));
        assert!(trigger_rights(&def, "r", &elsewhere, "s").is_err());
        assert!(trigger_rights(&def, "nope", &writer, "s").is_err());
    }

    #[test]
    fn a_reader_runs_on_trigger_for_a_caller_who_reads_it() {
        let m = |kv: &[(&str, Value)]| {
            Value::Map(
                kv.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        let s = |x: &str| Value::from(x);
        let def = def::parse(&m(&[
            ("id", s("f")),
            (
                "nodes",
                m(&[
                    (
                        "h",
                        m(&[
                            ("type", s("load_history")),
                            ("key", s("downstream/l/t1")),
                            ("key_scope", s("downstream/l/*")),
                        ]),
                    ),
                    (
                        "c",
                        m(&[("type", s("list_children")), ("path", s("downstream/l"))]),
                    ),
                ]),
            ),
        ]))
        .unwrap();
        let g = |k: &str, p: Perm| Grant { k: k.into(), p };
        let (h, c) = (def.nodes["h"].clone(), def.nodes["c"].clone());
        // read is enough for a reader: it runs no command
        let reader = caller(Some(vec![g("wy/s/**", Perm::Read)]));
        triggers(&h, &reader, "s").unwrap();
        triggers(&c, &reader, "s").unwrap();
        // the scope is read as a whole: one denied key inside refuses it
        let holed = caller(Some(vec![
            g("wy/s/downstream/l/secret", Perm::None),
            g("wy/s/**", Perm::Read),
        ]));
        let e = triggers(&h, &holed, "s").unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        assert!(e.message.contains("downstream/l/*"), "{e}");
        // list_children: the children too
        let e = triggers(&c, &holed, "s").unwrap_err();
        assert!(e.message.contains("children"), "{e}");
        assert!(triggers(&h, &caller(None), "s").is_err());
        let other = caller(Some(vec![g("wy/s/storage/**", Perm::Config)]));
        assert!(triggers(&h, &other, "s").is_err());
    }

    #[test]
    fn trigger_needs_the_level_of_the_flows_token() {
        let m = |kv: &[(&str, Value)]| {
            Value::Map(
                kv.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        let s = |x: &str| Value::from(x);
        let def = def::parse(&m(&[
            ("id", s("f")),
            (
                "nodes",
                m(&[
                    (
                        "cmd",
                        m(&[
                            ("type", s("invoke")),
                            ("path", s("downstream/l/dev")),
                            ("action", s("edit")),
                        ]),
                    ),
                    ("w", m(&[("type", s("set")), ("path", s("storage/out"))])),
                    (
                        "up",
                        m(&[
                            ("type", s("invoke")),
                            ("path", s("wy/d/sys/links")),
                            ("action", s("install")),
                        ]),
                    ),
                ]),
            ),
            ("permissions", m(&[("maxperm", s("config"))])),
        ]))
        .unwrap();
        let g = |k: &str, p: Perm| Grant { k: k.into(), p };
        let cmd = def.nodes["cmd"].clone();
        let set = def.nodes["w"].clone();
        let up = def.nodes["up"].clone();
        let writer = caller(Some(vec![g("wy/s/**", Perm::Write)]));
        let reader = caller(Some(vec![g("wy/s/**", Perm::Read)]));
        let admin = caller(Some(vec![g("wy/s/**", Perm::Config)]));
        // a target on the flow's own site: write is enough whatever `maxperm` says (ADR
        // 0075: a flow never does config on its own site), read is not, no `auth` neither
        triggers(&cmd, &writer, "s").unwrap();
        triggers(&set, &writer, "s").unwrap();
        let e = triggers(&cmd, &reader, "s").unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        assert!(triggers(&cmd, &caller(None), "s").is_err());
        // write elsewhere is not write on the target; a deny on the target comes first
        let elsewhere = caller(Some(vec![g("wy/s/storage/**", Perm::Write)]));
        assert!(triggers(&cmd, &elsewhere, "s").is_err());
        let holed = caller(Some(vec![
            g("wy/s/downstream/l/dev/**", Perm::Read),
            g("wy/s/**", Perm::Config),
        ]));
        assert!(triggers(&cmd, &holed, "s").is_err());
        // a target on a site below needs config, by the caller's grants of this site read
        // there as the gateway mints them (`wy/s/…` → `wy/d/…`)
        let e = triggers(&up, &writer, "s").unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        assert!(
            e.message
                .contains("wy/d/sys/links/~act/install: the caller does not hold config"),
            "{e}"
        );
        triggers(&up, &admin, "s").unwrap();
        let everywhere = caller(Some(vec![g("wy/**", Perm::Config)]));
        triggers(&up, &everywhere, "s").unwrap();
        let only_here = caller(Some(vec![
            g("wy/s/sys/**", Perm::Read),
            g("wy/s/**", Perm::Config),
        ]));
        assert!(triggers(&up, &only_here, "s").is_err());
    }

    /// Security review 2026-11-10: `list_children` shows a row per child, so the deployer and
    /// every watcher read the children as a whole, for the static path and for the scope.
    #[test]
    fn list_children_needs_the_children() {
        let m = |kv: &[(&str, Value)]| {
            Value::Map(
                kv.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        let s = |x: &str| Value::from(x);
        let g = |k: &str, p: Perm| Grant { k: k.into(), p };
        let flow = |cfg: &[(&str, Value)]| {
            let mut n = vec![("type", s("list_children"))];
            n.extend(cfg.iter().cloned());
            def::parse(&m(&[("id", s("f")), ("nodes", m(&[("l", m(&n))]))])).unwrap()
        };
        let fixed = flow(&[("path", s("downstream/l/room"))]);
        // the folder alone is not enough
        let folder = caller(Some(vec![g("wy/s/downstream/l/room", Perm::Read)]));
        let e = reads_sources_of(&fixed, &folder, "s", "the deployer").unwrap_err();
        assert_eq!(e.status, Status::PermissionDenied);
        assert!(
            e.message
                .contains("wy/s/downstream/l/room/*: the deployer may not read the children"),
            "{e}"
        );
        assert!(reads_flow(&fixed, &folder, "s").is_err(), "a watcher too");
        // one child denied: its row would show, so it is refused whole
        let holed = caller(Some(vec![
            g("wy/s/downstream/l/room/secret", Perm::None),
            g("wy/s/downstream/**", Perm::Read),
        ]));
        assert!(reads_sources_of(&fixed, &holed, "s", "the deployer").is_err());
        assert!(reads_flow(&fixed, &holed, "s").is_err());
        // a deny deeper than the children does not matter: rows are one level
        let deep = caller(Some(vec![
            g("wy/s/downstream/l/room/a/secret", Perm::None),
            g("wy/s/downstream/**", Perm::Read),
        ]));
        reads_sources_of(&fixed, &deep, "s", "the deployer").unwrap();
        let all = caller(Some(vec![g("wy/s/downstream/l/**", Perm::Read)]));
        reads_sources_of(&fixed, &all, "s", "the deployer").unwrap();
        reads_flow(&fixed, &all, "s").unwrap();
        // a scope: the children of every node it admits
        let scoped = flow(&[("path_scope", s("downstream/l/*"))]);
        let level = caller(Some(vec![g("wy/s/downstream/l/*", Perm::Read)]));
        assert!(reads_sources_of(&scoped, &level, "s", "the deployer").is_err());
        let two = caller(Some(vec![
            g("wy/s/downstream/l/*", Perm::Read),
            g("wy/s/downstream/l/*/*", Perm::Read),
        ]));
        reads_sources_of(&scoped, &two, "s", "the deployer").unwrap();
        // `**` as a scope has its children in canonical form
        assert_eq!(
            crate::scope::children_of("wy/s/downstream/l/**").as_deref(),
            Some("wy/s/downstream/l/*/**")
        );
        let wide = flow(&[("path_scope", s("downstream/l/**"))]);
        reads_sources_of(&wide, &all, "s", "the deployer").unwrap();
        assert!(reads_sources_of(&wide, &holed, "s", "the deployer").is_err());
        // a subscribe of the same key asks for no children
        let sub = def::parse(&m(&[
            ("id", s("f")),
            (
                "nodes",
                m(&[(
                    "a",
                    m(&[("type", s("subscribe")), ("key", s("downstream/l/room"))]),
                )]),
            ),
        ]))
        .unwrap();
        reads_sources_of(&sub, &folder, "s", "the deployer").unwrap();
    }

    /// The refusals of the host's own checks in [`compile`] (sources outside the site's
    /// sections, a scope that is none, a `wasm` node whose artifact does not load), which the
    /// public API reaches only through a running engine. Audit T7: the texts they had as a
    /// `String`.
    #[test]
    fn the_host_checks_keep_their_texts() {
        let m = |kv: &[(&str, Value)]| {
            Value::Map(
                kv.iter()
                    .map(|(k, v)| ((*k).to_owned(), v.clone()))
                    .collect(),
            )
        };
        let s = |x: &str| Value::from(x);
        let flow =
            |nodes: Value, edges: Value| m(&[("id", s("f")), ("nodes", nodes), ("edges", edges)]);
        let artifacts = Artifacts::new(std::env::temp_dir().join("wyrm-flow-no-artifacts"));
        let said = |raw: &Value| match compile(raw, &artifacts, "s", &[]) {
            Err(e) => e.to_string(),
            Ok(_) => panic!("not refused: {raw:?}"),
        };
        let one = |n: Value| flow(m(&[("a", n)]), Value::Array(Vec::new()));
        let sub = |kv: &[(&str, Value)]| {
            let mut all = vec![("type", s("subscribe"))];
            all.extend(kv.iter().cloned());
            m(&all)
        };
        assert_eq!(
            said(&one(sub(&[("key", s("sys/audit"))]))),
            "nodes.a.key: a source reads this site's downstream, dataflows or storage \
             (wy/s/downstream/…), or those or sys of a site below, not wy/s/sys/audit"
        );
        assert_eq!(
            said(&one(sub(&[("key", s("wy/other/downstream/l/p"))]))),
            "nodes.a.key: wy/other/downstream/l/p is not on this site or a site below this broker"
        );
        let wired = |scope: &str| {
            flow(
                m(&[
                    ("k", m(&[("type", s("string"))])),
                    ("a", sub(&[("key_scope", s(scope))])),
                ]),
                Value::Array(vec![Value::Array(vec![s("k.out"), s("a.in.key")])]),
            )
        };
        assert_eq!(
            said(&wired("sys/**")),
            "nodes.a: key_scope: a scope lies in this site's downstream, dataflows or storage \
             (wy/<site>/downstream/…), or in those or sys of a site below, not \
             wy/<site>/sys/**"
        );
        // another site: a scope for a node, none for this site's flow
        assert_eq!(
            said(&wired("wy/other/downstream/**")),
            "nodes.a.key_scope: wy/other/downstream/** is not on this site or a site below this \
             broker"
        );
        assert_eq!(
            said(&wired("downstream/l//p")),
            "nodes.a: key_scope: not a key expression: Invalid Key Expr \
             `wy/<site>/downstream/l//p`: empty chunks are forbidden, as well as leading and \
             trailing slashes"
        );
        let wasm = m(&[("type", s("wasm")), ("artifact", s(&"0".repeat(64)))]);
        assert_eq!(
            said(&one(wasm)),
            format!("nodes.a.artifact: no artifact {}", "0".repeat(64))
        );
    }
}
