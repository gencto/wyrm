//! Process links held to their own files (ADR 0085): what the admin does before each start
//! of one, how each is held now, and the restart when a file of the host was replaced.

use super::claims::{LinkClaim, PackageClaim};
use super::*;
use crate::isolation::{self, FileId, Isolation, Level, Policy, State};
use crate::supervisor::{Ending, Hold, NotReady};
use std::sync::atomic::{AtomicU64, Ordering};
use wyrm_core::named::Named;

/// How often the files of the host are looked at ([`isolation::watched`]).
const HOST_FILES: Duration = Duration::from_secs(30);

/// The last start of one process link.
#[derive(Default)]
struct Start {
    /// How it is held; `None`: not started yet.
    state: Option<State>,
    /// Why there was nothing to start, or it was refused.
    fault: Option<String>,
    /// The files of the host that its rules hold ([`isolation::watched`]).
    files: Vec<FileId>,
}

/// The process links' last starts, by link.
#[derive(Default)]
pub(super) struct Held {
    starts: Mutex<BTreeMap<String, Start>>,
    /// Counts the changes of `starts`.
    changes: AtomicU64,
    /// The links whose start is being prepared.
    preparing: Mutex<BTreeSet<String>>,
}

/// One preparation of a link; another begins when it is dropped.
struct Alone<'a>(&'a Held, &'a str);

impl Drop for Alone<'_> {
    fn drop(&mut self) {
        self.0.preparing().remove(self.1);
    }
}

impl Held {
    fn lock(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Start>> {
        self.starts.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn preparing(&self) -> std::sync::MutexGuard<'_, BTreeSet<String>> {
        self.preparing.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// The start of link `id` is this thread's to prepare. A start that was given up may
    /// still be at work on the same files.
    fn alone<'a>(&'a self, id: &'a str) -> Result<Alone<'a>, NotReady> {
        match self.preparing().insert(id.to_owned()) {
            true => Ok(Alone(self, id)),
            false => Err(NotReady::Busy),
        }
    }

    fn change(&self, work: impl FnOnce(&mut BTreeMap<String, Start>)) {
        work(&mut self.lock());
        self.changes.fetch_add(1, Ordering::Release);
    }

    pub(super) fn forget(&self, id: &str) {
        self.change(|all| {
            all.remove(id);
        });
    }

    /// There was nothing to start for link `id`, or (`None`) there is.
    pub(super) fn fault(&self, id: &str, why: Option<String>) {
        self.change(|all| all.entry(id.to_owned()).or_default().fault = why);
    }

    fn set(&self, id: &str, state: State, files: Vec<FileId>) {
        self.change(|all| {
            let s = all.entry(id.to_owned()).or_default();
            (s.state, s.files) = (Some(state), files);
        });
    }

    /// The process of link `id` ended with [`isolation::REFUSED`].
    fn refused(&self, id: &str) {
        let why = format!(
            "it ended with code {}: its isolation was not put in place, or the link itself \
             ended so; its log says which",
            isolation::REFUSED
        );
        self.change(|all| {
            let s = all.entry(id.to_owned()).or_default();
            s.fault = Some(why.clone());
            let left_out = s.state.take().map(|s| s.left_out).unwrap_or_default();
            s.state = Some(State {
                level: Level::None,
                abi: 0,
                reason: why,
                left_out,
            });
        });
    }

    /// The rules of link `id` hold another file than `now` has. Between two names of one
    /// file nothing is there: the next look decides.
    fn stale(&self, id: &str, now: &[FileId]) -> bool {
        let all = self.lock();
        let of_rules = all.get(id).map_or(&[][..], |s| &s.files);
        !of_rules.is_empty() && now.len() >= of_rules.len() && now != of_rules
    }

    fn state(&self, id: &str) -> Option<State> {
        self.lock().get(id)?.state.clone()
    }
}

/// What one link process needs before each of its starts.
struct Ready {
    isolation: Isolation,
    host: Arc<dyn EmbeddedHost>,
    held: Arc<Held>,
    id: String,
    /// Resolved: rules and the link's settings name the same places.
    data_dir: PathBuf,
    /// The site's CA certificate, beside its key: the link gets a copy.
    ca: PathBuf,
    program: PathBuf,
    grants: HostGrants,
    roots: Vec<PathBuf>,
}

impl Ready {
    /// The link's directories as they must be, the copy of the CA certificate and the policy.
    fn prepare(&self) -> Result<Policy, NotReady> {
        let _alone = self.held.alone(&self.id)?;
        let files = |what| move |source| NotReady::Files { what, source };
        let rel = Path::new("links").join(&self.id);
        // the link decides what is in it: removed as what it is, never followed
        let tmp = self.data_dir.join(&rel).join(TMP);
        crate::nofollow::remove_any_within(&tmp, TMP_MAX).map_err(files(TMP))?;
        for d in [TMP, "data"] {
            secret::private_dir(&self.data_dir, &rel.join(d)).map_err(files("directory"))?;
        }
        let ca = std::fs::read(&self.ca).map_err(files("CA certificate"))?;
        secret::write_private_under(&self.data_dir, &rel.join(CA), &ca)
            .map_err(files("CA certificate"))?;
        // before the rules: a file replaced in between differs at the next look
        let holds = isolation::watched();
        let (policy, state) = self.isolation.policy(&isolation::Link {
            id: &self.id,
            data_dir: &self.data_dir,
            program: &self.program,
            grants: &self.grants,
            roots: &self.roots,
        });
        let refused = self.isolation.refuses(&state);
        info!(
            link = %self.id, isolation = state.level.name(), abi = state.abi,
            grants = self.grants.in_words().join(", "), "{}", state.reason
        );
        for left in &state.left_out {
            warn!(link = %self.id, "no access: {left}");
        }
        if refused.is_none() && state.level == Level::None {
            self.host
                .unheld_link(&self.id)
                .map_err(files("what only the broker may write is not removed"))?;
        }
        let holds = if policy.abi > 0 { holds } else { Vec::new() };
        self.held.set(&self.id, state, holds);
        match refused {
            Some(why) => Err(NotReady::Refused(why)),
            None => Ok(policy),
        }
    }
}

/// `links/<id>/tmp`, the link's `TMPDIR`: emptied before each start, in no backup.
pub(super) const TMP: &str = "tmp";
/// How long the removal of [`TMP`] may take; the next try goes on with what is left.
const TMP_MAX: Duration = Duration::from_secs(30);
/// `links/<id>/ca.pem`: the copy of the site's CA certificate the link reads.
pub(super) const CA: &str = "ca.pem";

impl Control {
    /// The directories the parameter `grants.paths_param` of `params` lists.
    pub(super) fn roots_of(grants: &HostGrants, params: &Value) -> Vec<PathBuf> {
        let Some(name) = &grants.paths_param else {
            return Vec::new();
        };
        // a text, or the link refuses its params
        wyrm_core::decode::Record::new(params.clone())
            .and_then(|mut r| r.opt::<String>(name))
            .ok()
            .flatten()
            .map(|text| isolation::listed_roots(&text))
            .unwrap_or_default()
    }

    /// `work` on a blocking thread: it looks at directories that a person named, and each may
    /// take as long as [`isolation`] waits for one.
    pub(super) async fn looks<T: Send + 'static>(
        self: &Arc<Self>,
        work: impl FnOnce(&Control) -> T + Send + 'static,
    ) -> Result<T, LinkError> {
        let ctl = self.clone();
        tokio::task::spawn_blocking(move || work(&ctl))
            .await
            .map_err(|e| LinkError::internal(format!("the look at the directories ended: {e}")))
    }

    /// `params` of a link with `grants` name no directory that only the broker reads.
    pub(super) fn check_roots(&self, grants: &HostGrants, params: &Value) -> Result<(), LinkError> {
        match Self::roots_of(grants, params)
            .iter()
            .find_map(|r| self.cfg.isolation.refused_root(r, &self.cfg.data_dir))
        {
            Some(why) => Err(LinkError::invalid_parameter(why)),
            None => Ok(()),
        }
    }

    /// What holds the process of `def`, whose program is `program` (its package's directory
    /// or the program file), in the resolved `data_dir`.
    pub(super) fn hold(&self, def: &LinkDef, data_dir: &Path, program: PathBuf) -> Hold {
        let grants = self.host_of(def);
        let ready = Ready {
            isolation: self.cfg.isolation.clone(),
            host: self.host.clone(),
            held: self.held.clone(),
            id: def.id.clone(),
            data_dir: data_dir.to_owned(),
            ca: self.pki.ca_path(),
            program,
            roots: Self::roots_of(&grants, &decode_params(&def.params)),
            grants,
        };
        let (held, id) = (self.held.clone(), def.id.clone());
        Hold {
            launcher: self.cfg.isolation.launcher.clone(),
            prepare: Arc::new(move || ready.prepare()),
            refused: Arc::new(move || held.refused(&id)),
        }
    }

    /// Link `id` to start again because its rules hold another file than `now` has, taken for
    /// it: no person and no update, rollback or restore stops or starts it meanwhile. `None`:
    /// it does not run, or one of them has it; the next look asks again.
    fn take_stale(
        self: &Arc<Self>,
        id: &str,
        now: &[FileId],
    ) -> Option<(LinkClaim, Option<PackageClaim>)> {
        if !self.held.stale(id, now) {
            return None;
        }
        let link = self.claim_link(id).ok()?;
        let reg = self.snapshot();
        let def = reg.links.get(id).filter(|d| d.mode == Mode::Process)?;
        let package = match def.driver.strip_prefix(packages::DRIVER_PREFIX) {
            Some(name) => Some(self.claim_package(name).ok()?),
            None => None,
        };
        let running = matches!(self.supervisor.state(id), Some(ProcState::Running(_)));
        // it may have started again before it was taken
        let again = running && !self.snapshot().stopped.contains(id) && self.held.stale(id, now);
        again.then_some((link, package))
    }

    /// Why the process link `id` does not run although nobody stopped it: there is nothing to
    /// start, or the switch of the isolation refuses its level.
    pub(super) fn process_fault(&self, id: &str) -> Option<String> {
        let held = self.held.lock();
        let last = held.get(id)?;
        let refused = || self.cfg.isolation.refuses(last.state.as_ref()?);
        last.fault.clone().or_else(refused)
    }

    /// Why the process link `def` does not serve although it is started: it ends soon after
    /// each start. The cause is in its own output; what its package asks of the host and the
    /// link does not have is named, as the first thing to look at.
    pub(super) fn keeps_ending(&self, def: &LinkDef) -> Option<String> {
        let ending = self.supervisor.ending(&def.id)?;
        Some(ending_words(ending, &self.waiting_words(def)))
    }

    /// How the process link `def` is held: at its last start, or as this host would hold it.
    fn isolation_of(&self, id: &str) -> State {
        self.held.state(id).unwrap_or_else(|| State {
            level: self.cfg.isolation.level(),
            abi: self.cfg.isolation.abi(),
            reason: match self.cfg.isolation.level() {
                Level::Confined => String::new(),
                Level::Files | Level::Partial | Level::None => self.cfg.isolation.reason(),
            },
            left_out: Vec::new(),
        })
    }
}

/// What `sys/not_running` says of a process link that keeps ending; `waiting` are the host
/// grants its package asks for and it does not have, in words.
fn ending_words(ending: Ending, waiting: &[String]) -> String {
    let what = match ending {
        Ending::Again => "its process ends soon after each start and is started again",
        Ending::GivenUp => {
            "its process ended soon after each start and is not started again (`start` tries \
             anew)"
        }
    };
    let grants = match waiting.is_empty() {
        true => String::new(),
        false => format!(
            "; it runs without host grants that its package asks for ({}): give them with \
             `accept_grants`",
            waiting.join(", ")
        ),
    };
    format!("{what}; its log says why (`get_log`){grants}")
}

#[cfg(test)]
mod ending_tests {
    use super::*;

    /// The text of `sys/not_running` for a link that keeps ending: a person reads it.
    #[test]
    fn a_link_that_keeps_ending_says_where_to_look() {
        assert_eq!(
            ending_words(Ending::Again, &[]),
            "its process ends soon after each start and is started again; its log says why \
             (`get_log`)"
        );
        let waiting = ["serial ports of this host".to_owned()];
        assert_eq!(
            ending_words(Ending::GivenUp, &waiting),
            "its process ended soon after each start and is not started again (`start` tries \
             anew); its log says why (`get_log`); it runs without host grants that its package \
             asks for (serial ports of this host): give them with `accept_grants`"
        );
    }
}

/// What a process link of `wyrmd.json5` would come to on this host.
pub struct Checked {
    /// What it asks for and does not get, or why it is held less than the host allows.
    pub lines: Vec<String>,
    /// The switch of the isolation would refuse its start.
    pub refused: bool,
}

/// `wyrmd check`: the process links of `wyrmd.json5` with what they get unasked. It reads
/// paths only: the broker may run.
pub fn check_isolation(
    iso: &Isolation,
    data_dir: &Path,
    link_exe: &Path,
    links: &[ConfigLink],
) -> Vec<Checked> {
    let data_dir = isolation::resolved(data_dir);
    let of_link = |l: &ConfigLink| {
        let (grants, program) = match l.driver.strip_prefix(packages::DRIVER_PREFIX) {
            Some(name) => (
                crate::official::host_of_package(name),
                data_dir.join("packages").join(name),
            ),
            None => (
                crate::official::host_of_driver(&l.driver),
                isolation::resolved(link_exe),
            ),
        };
        let (_, state) = iso.policy(&isolation::Link {
            id: &l.id,
            data_dir: &data_dir,
            program: &program,
            grants: &grants,
            roots: &Control::roots_of(&grants, &l.params),
        });
        let refused = iso.refuses(&state).is_some();
        let mut lines = state.left_out;
        if state.level != iso.level() {
            lines.push(format!("{}: {}", state.level.name(), state.reason));
        }
        let lines = lines.into_iter().map(|w| format!("links.{}: {w}", l.id));
        Checked {
            lines: lines.collect(),
            refused,
        }
    };
    let process = links.iter().filter(|l| l.mode == Mode::Process);
    process.map(of_link).collect()
}

/// `sys/links/<id>/isolation` of a process link and its value now: the level, and as
/// attributes the enforced ABI, the reason of a lower level, the grants of the link, those
/// its package asks for and does not have, and the directories left out.
#[derive(Clone, PartialEq)]
pub(super) struct Shown {
    level: Level,
    meta: NodeMeta,
}

impl Shown {
    pub(super) fn of(ctl: &Control, def: &LinkDef) -> Self {
        let s = ctl.isolation_of(&def.id);
        let list = |v: Vec<String>| Value::Array(v.into_iter().map(Value::Str).collect());
        let mut meta = NodeMeta::leaf(TypeCode::Enum)
            .enum_values(Level::NAMES.iter().copied())
            .display("Isolation")
            .attr(
                "description",
                "What holds the link's process to its own files (ADR 0085); the network is \
                 not limited.",
            )
            .attr("abi", u64::from(s.abi))
            .attr("grants", list(ctl.host_of(def).in_words()));
        let waiting = ctl.waiting_words(def);
        if !waiting.is_empty() {
            meta = meta.attr("grants_waiting", list(waiting));
        }
        if !s.reason.is_empty() {
            meta = meta.attr("reason", s.reason.as_str());
        }
        if !s.left_out.is_empty() {
            meta = meta.attr("left_out", list(s.left_out));
        }
        Self {
            level: s.level,
            meta,
        }
    }

    /// Show it, the node again only when it differs from `before`.
    pub(super) async fn show(
        &self,
        ctx: &LinkCtx,
        id: &str,
        before: Option<&Shown>,
    ) -> wyrm_link_sdk::Result<()> {
        let path = format!("links/{id}/isolation");
        if before.map(|b| &b.meta) != Some(&self.meta) {
            ctx.declare_node(&path, self.meta.clone()).await?;
        }
        let value = Value::UInt(self.level.index() as u64);
        ctx.update(&path, value, Quality::Good, now_us()).await
    }
}

/// The node `sys/link_isolation`: the level of a link whose rules open no protected place.
pub(super) fn host_node(iso: &Isolation) -> NodeMeta {
    NodeMeta::leaf(TypeCode::Enum)
        .enum_values(Level::NAMES.iter().copied())
        .attr(
            "description",
            "What this host offers to hold process links to their own files (ADR 0085); the \
             network is not limited.",
        )
        .attr("mode", iso.mode.name())
        .attr("abi", u64::from(iso.abi()))
        .attr("reason", iso.reason())
}

/// How often the isolation nodes are compared with what is so now.
const SHOW: Duration = Duration::from_millis(250);

/// Keeps `sys/links/<id>/isolation` of the process links. They are made again only when the
/// registry or a start changed: the directories that a node names are looked at for it.
pub(super) async fn show_isolation(ctl: Arc<Control>, ctx: LinkCtx) {
    let mut shown: BTreeMap<String, Shown> = BTreeMap::new();
    let mut last: Option<(Arc<Registry>, u64)> = None;
    let mut tick = tokio::time::interval(SHOW);
    while !ctx.is_closed() {
        tick.tick().await;
        let now = (ctl.snapshot(), ctl.held.changes.load(Ordering::Acquire));
        if last
            .as_ref()
            .is_some_and(|l| Arc::ptr_eq(&l.0, &now.0) && l.1 == now.1)
        {
            continue;
        }
        let reg = now.0.clone();
        let of_all = move |ctl: &Control| -> BTreeMap<String, Shown> {
            let process = reg.links.values().filter(|d| d.mode == Mode::Process);
            process.map(|d| (d.id.clone(), Shown::of(ctl, d))).collect()
        };
        let Ok(all) = ctl.looks(of_all).await else {
            continue;
        };
        shown.retain(|id, _| all.contains_key(id));
        let mut whole = true;
        for (id, new) in all {
            let before = shown.get(&id);
            if before == Some(&new) {
                continue;
            }
            match new.show(&ctx, &id, before).await {
                Ok(()) => {
                    shown.insert(id, new);
                }
                // the next tick tries it again
                Err(_) => whole = false,
            }
        }
        if whole {
            last = Some(now);
        }
    }
}

/// Restarts the process links whose rules hold a file of the host that was replaced (the
/// name resolver's, `/etc/hosts`): a rule holds the file, not its name. Each link is compared
/// with the files of its own start, so nothing is missed while no watcher runs.
pub(super) async fn watch_host_files(links: Lifecycle) {
    let ctl = &links.ctl;
    if ctl.cfg.isolation.abi() == 0 {
        return;
    }
    loop {
        let Ok(now) = tokio::task::spawn_blocking(isolation::watched).await else {
            return;
        };
        let ids: Vec<String> = ctl.snapshot().links.keys().cloned().collect();
        for id in ids {
            let Some(_taken) = ctl.take_stale(&id, &now) else {
                continue;
            };
            info!(link = %id, "a file of the host was replaced: the link starts again");
            let again = async {
                links.stop(&id, "system").await?;
                links.resume(&id, "system").await
            };
            if let Err(e) = again.await {
                warn!(link = %id, "not started again: {}", e.message);
            }
        }
        tokio::time::sleep(HOST_FILES).await;
    }
}

#[cfg(test)]
mod tests;
