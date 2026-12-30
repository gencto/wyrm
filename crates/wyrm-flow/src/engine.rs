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

mod reach;
mod rights;

use reach::{
    check_below, check_sources, deploys_from_above, placed, reach_of, site_of, target_level,
    targets,
};
pub use reach::{command_targets, own_target, reach, Reach};
use rights::{
    agent_may, auth_holds, caller_covers, deployer, flow_from_above, flow_from_above_may,
    holds_placed, proves_targets, reads_flow, reads_sources, trigger_rights, Deployer, FlowTokens,
    ProofTrust,
};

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

    /// The compiled code of the `wasm` nodes is kept in `cache` from now on (ADR 0086).
    pub fn set_code_cache(&self, cache: Option<Arc<wyrm_wasm_host::CodeCache>>) {
        self.artifacts.set_code_cache(cache);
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
