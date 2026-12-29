//! Process links held to their own files (ADR 0085): what the admin does before each start
//! of one, how each is held now, and the restart when a file of the host was replaced.

use super::*;
use crate::isolation::{self, Isolation, Level, Policy, State};
use crate::supervisor::{Hold, NotReady};
use wyrm_core::named::Named;

/// How often the files of the host are looked at ([`isolation::watched`]).
const HOST_FILES: Duration = Duration::from_secs(30);

/// The last start of one process link.
#[derive(Default)]
struct Start {
    /// How it is held; `None`: not started yet.
    state: Option<State>,
    /// Why there was nothing to start.
    fault: Option<String>,
}

/// The process links' last starts, by link.
#[derive(Default)]
pub(super) struct Held(Mutex<BTreeMap<String, Start>>);

impl Held {
    fn lock(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Start>> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub(super) fn forget(&self, id: &str) {
        self.lock().remove(id);
    }

    /// There was nothing to start for link `id`, or (`None`) there is.
    pub(super) fn fault(&self, id: &str, why: Option<String>) {
        self.lock().entry(id.to_owned()).or_default().fault = why;
    }

    fn set(&self, id: &str, state: State) {
        self.lock().entry(id.to_owned()).or_default().state = Some(state);
    }

    fn state(&self, id: &str) -> Option<State> {
        self.lock().get(id)?.state.clone()
    }
}

/// What one link process needs before each of its starts.
struct Ready {
    isolation: Isolation,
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
        let files = |what| move |source| NotReady::Files { what, source };
        let rel = Path::new("links").join(&self.id);
        // the link decides what is in it: removed as what it is, never followed
        crate::nofollow::remove_any(&self.data_dir.join(&rel).join(TMP)).map_err(files(TMP))?;
        for d in [TMP, "data"] {
            secret::private_dir(&self.data_dir, &rel.join(d)).map_err(files("directory"))?;
        }
        let ca = std::fs::read(&self.ca).map_err(files("CA certificate"))?;
        secret::write_private_under(&self.data_dir, &rel.join(CA), &ca)
            .map_err(files("CA certificate"))?;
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
        self.held.set(&self.id, state);
        match refused {
            Some(why) => Err(NotReady::Refused(why)),
            None => Ok(policy),
        }
    }
}

/// `links/<id>/tmp`, the link's `TMPDIR`: emptied before each start, in no backup.
pub(super) const TMP: &str = "tmp";
/// `links/<id>/ca.pem`: the copy of the site's CA certificate the link reads.
pub(super) const CA: &str = "ca.pem";

impl Control {
    /// What the link `def` reaches on the host beyond its own directory: a package link what
    /// the registry says, a driver of this build what the compiled list says.
    pub(super) fn host_grants(&self, def: &LinkDef) -> HostGrants {
        if def.mode != Mode::Process {
            return HostGrants::default();
        }
        if def.driver.starts_with(packages::DRIVER_PREFIX) {
            return def.host.clone().unwrap_or_default();
        }
        crate::official::host_of_driver(&def.driver)
    }

    /// The directories the parameter `grants.paths_param` of `params` lists.
    pub(super) fn roots_of(grants: &HostGrants, params: &Value) -> Vec<PathBuf> {
        let Some(name) = &grants.paths_param else {
            return Vec::new();
        };
        match params {
            Value::Map(m) => match m.get(name) {
                Some(Value::Str(text)) => isolation::listed_roots(text),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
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
        let grants = self.host_grants(def);
        let ready = Ready {
            isolation: self.cfg.isolation.clone(),
            held: self.held.clone(),
            id: def.id.clone(),
            data_dir: data_dir.to_owned(),
            ca: self.pki.ca_path(),
            program,
            roots: Self::roots_of(&grants, &decode_params(&def.params)),
            grants,
        };
        Hold {
            launcher: self.cfg.isolation.launcher.clone(),
            prepare: Arc::new(move || ready.prepare()),
        }
    }

    /// Why the process link `id` does not run although nobody stopped it: there is nothing to
    /// start, or the switch of the isolation refuses its level.
    pub(super) fn process_fault(&self, id: &str) -> Option<String> {
        let held = self.held.lock();
        let last = held.get(id)?;
        let refused = || self.cfg.isolation.refuses(last.state.as_ref()?);
        last.fault.clone().or_else(refused)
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
            .attr("grants", list(ctl.host_grants(def).in_words()));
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
        .display("Link isolation")
        .attr(
            "description",
            "What this host offers to hold process links to their own files (ADR 0085); the \
             network is not limited.",
        )
        .attr("mode", iso.mode.name())
        .attr("abi", u64::from(iso.abi()))
        .attr("reason", iso.reason())
}

/// Restarts the process links whose rules name a file of the host that was replaced (the
/// name resolver's, `/etc/hosts`): a rule holds the file, not its name.
pub(super) async fn watch_host_files(links: Lifecycle) {
    let ctl = &links.ctl;
    if ctl.cfg.isolation.abi() == 0 {
        return;
    }
    let look = || tokio::task::spawn_blocking(isolation::watched);
    let Ok(mut before) = look().await else {
        return;
    };
    loop {
        tokio::time::sleep(HOST_FILES).await;
        let Ok(now) = look().await else {
            return;
        };
        // between two names of one file nothing is there: the next look decides
        if now == before || now.len() < before.len() {
            continue;
        }
        before = now;
        let running: Vec<String> = ctl
            .registry()
            .links
            .values()
            .filter(|d| d.mode == Mode::Process && ctl.supervisor.state(&d.id).is_some())
            .map(|d| d.id.clone())
            .collect();
        info!(
            links = running.len(),
            "a file of the host was replaced: its readers start again"
        );
        for id in running {
            let again = async {
                links.stop(&id, "system").await?;
                links.resume(&id, "system").await
            };
            if let Err(e) = again.await {
                warn!(link = %id, "not started again: {}", e.message);
            }
        }
    }
}
