//! Link packages: install from a driver, a zip, a URL, Git or the
//! repository, upgrades and removal.

use super::consent::LinkRights;
use super::params_reach::Marks;
use super::*;
use wyrm_core::named::OrUnknown;
use wyrm_link_sdk::official::Direction;
use wyrm_link_sdk::package::Capabilities;

/// Menu of the link install actions (DSA "Install Link ▸").
pub(super) const INSTALL_GROUP: &str = "Install Link";

/// Fetch, unpack and start of a package can take a while.
pub(super) const INSTALL_TIMEOUT_MS: u32 = 120_000;

/// Download of a package (Url, Repository).
pub(super) const FETCH_TIMEOUT: Duration = Duration::from_secs(90);

/// An "Install Link ▸" action: config level, `{success, message}`, time
/// for a fetch and unpack.
pub(super) fn install_meta<A: Args>(display: &str) -> ActionMeta {
    A::action()
        .display(display)
        .group(INSTALL_GROUP)
        .result(ActionResult::Type(TypeCode::Map))
        .timeout_ms(INSTALL_TIMEOUT_MS)
        .level(Perm::Config)
}

/// SHA-256 of the component `file` of a package; `None`: it is not there, or cannot be read.
async fn component_sha(file: PathBuf) -> Option<String> {
    let read = move || {
        let f = std::fs::File::open(&file).ok()?;
        let (sha, _) = wyrm_core::hex::sha256_reader(f).ok()?;
        Some(wyrm_core::hex::encode(sha))
    };
    tokio::task::spawn_blocking(read).await.ok().flatten()
}

/// "from Repository" (always in the menu, as in DSA): `package` lists the
/// index once it is fetched; until then, when it failed, or without
/// `packages.repository`, the field says why.
pub(super) async fn declare_repo_action(ctx: &LinkCtx, ctl: &Control) -> wyrm_link_sdk::Result<()> {
    let state = ctl.repo.lock().unwrap_or_else(|p| p.into_inner()).clone();
    let hosts = |list: &[packages::RepoEntry]| -> Vec<String> {
        list.iter()
            .filter(|e| e.asset(&packages::platform()).is_some())
            .map(|e| e.name.clone())
            .collect()
    };
    let meta = install_meta::<InstallRepo>("From repository").shown("package", |p| match state {
        _ if ctl.cfg.repository.is_none() => {
            p.placeholder("set packages.repository in wyrmd.json5")
        }
        // only what this host can install (a build for it, ADR 0021)
        Some(Ok(list)) if !hosts(&list).is_empty() => p.choices(hosts(&list)),
        Some(Ok(list)) if !list.is_empty() => p.placeholder(format!(
            "no package built for this host ({})",
            packages::platform()
        )),
        Some(Ok(_)) => p.placeholder("the repository is empty"),
        Some(Err(e)) => p.placeholder(format!("repository unreachable: {e}")),
        None => p.placeholder("loading the repository index"),
    });
    ctx.declare_action("links", "install_repo", meta).await
}

/// `sys/links` with `attr.catalog` (ADR 0043): the built-in drivers and,
/// once the index is fetched, the repository packages this host can install,
/// each with its title, category, version and form; and
/// `attr.updates_available` (ADR 0048): how many links run a package the
/// repository has a newer version of. Declared again when the index arrives
/// and when a package or a link of one changes; the node's actions stay.
pub(super) async fn declare_links_node(ctx: &LinkCtx, ctl: &Control) -> wyrm_link_sdk::Result<()> {
    let repo = ctl.repo_entries();
    // the outputs among the links follow every change of the links (ADR 0056)
    super::peers::declare_upstream_node(ctx, ctl).await?;
    let catalog = crate::official::catalog(
        &ctl.host.drivers(),
        &repo,
        crate::official::is_official_index(ctl.cfg.repository.as_deref()),
        env!("CARGO_PKG_VERSION"),
    );
    ctx.declare_node(
        "links",
        NodeMeta::folder()
            .attr("catalog", catalog)
            .attr("updates_available", updates::updates_available(ctl)),
    )
    .await
}

/// Fetch the repository index in the background, never on the start path;
/// then list its packages in "from Repository".
/// When the repository index is read again: after a failure 5 s, doubled up
/// to 5 min (a repository that was down at start, or a network that came up
/// later); after a success every hour (a new release shows without a restart).
pub(super) fn repository_retry(failures: u32) -> Duration {
    if failures == 0 {
        return REPO_REFRESH;
    }
    REPO_RETRY_FIRST
        .saturating_mul(1 << (failures - 1).min(16))
        .min(REPO_RETRY_MAX)
}

const REPO_RETRY_FIRST: Duration = Duration::from_secs(5);

const REPO_RETRY_MAX: Duration = Duration::from_secs(300);

const REPO_REFRESH: Duration = Duration::from_secs(3600);

/// Reads `packages.repository` for as long as the router runs (the task ends
/// with the build): see [`repository_retry`]. A failure after a success keeps
/// the index read last, so the catalogue never empties on a short outage.
pub(super) async fn load_repository(ctl: Arc<Control>, ctx: LinkCtx) {
    let Some(url) = ctl.cfg.repository.clone() else {
        return;
    };
    let mut failures = 0u32;
    loop {
        let r = crate::fetch::get(&url, packages::MAX_INDEX, Duration::from_secs(15))
            .await
            .map_err(|e| e.to_string())
            .and_then(|b| packages::parse_index(&b).map_err(|e| e.to_string()));
        let changed = {
            let mut repo = ctl.repo.lock().unwrap_or_else(|p| p.into_inner());
            match (&r, repo.as_ref()) {
                (Err(e), Some(Ok(_))) => {
                    warn!(%url, "repository index: {e}; the one read last stays");
                    false
                }
                (r, old) if old == Some(r) => false,
                _ => {
                    *repo = Some(r.clone());
                    true
                }
            }
        };
        match &r {
            Ok(_) => failures = 0,
            Err(e) => {
                if failures == 0 {
                    warn!(%url, "repository index: {e}; trying again");
                }
                failures = failures.saturating_add(1);
            }
        }
        if changed {
            if let Err(e) = declare_repo_action(&ctx, &ctl).await {
                debug!("install_repo: {e}");
            }
            if let Err(e) = declare_links_node(&ctx, &ctl).await {
                debug!("sys/links catalog: {e}");
            }
            // `latest` and `update_available` follow the index
            updates::publish_all(&ctx, &ctl).await;
        }
        tokio::time::sleep(repository_retry(failures)).await;
    }
}

/// DSA-style install result: two output rows.
pub(super) fn outcome<E: std::fmt::Display>(r: Result<String, E>) -> Value {
    let (ok, message) = match r {
        Ok(m) => (true, m),
        Err(m) => (false, m.to_string()),
    };
    Value::Map(BTreeMap::from([
        ("success".to_owned(), Value::Bool(ok)),
        ("message".to_owned(), Value::Str(message)),
    ]))
}

/// `packages/<name>`: version, kind, source, SHA-256; `remove`.
/// The `package_install` audit detail (install and upgrade): version,
/// SHA-256 and source, then what the package's links may use: its
/// capabilities and the requester grants it asks for.
pub(super) fn install_detail(
    def: &PackageDef,
    caps: Option<&wyrm_link_sdk::package::Capabilities>,
) -> String {
    let mut d = format!("{} sha256:{} {}", def.version, def.sha256, def.source);
    if let Some(c) = caps {
        d.push_str(&format!("; capabilities {}", c.describe()));
    }
    for g in &def.requester {
        d.push_str(&format!("; requester {} {}", g.path, g.perm.name()));
    }
    if let Some(h) = super::host_grants::words(&crate::official::host_asked(def)) {
        d.push_str(&format!("; host {h}"));
    }
    d
}

/// What the package `def` with the capabilities `app` asks for beside what it asks of the host.
pub(super) fn rights_of(def: &PackageDef, app: Option<&Capabilities>) -> Asks {
    let of = Owner::Package(def.name.clone());
    let mut asks = Asks::default();
    let net = app.into_iter().flat_map(|c| &c.net);
    asks.together(&of, net.map(Ask::network));
    let ports = app.and_then(|c| c.serial_ask());
    asks.each(&of, ports.map(Ask::SerialPorts));
    asks.each(&of, def.requester.iter().cloned().map(Ask::Grant));
    asks
}

/// What a new link of the package `def` with the capabilities `app` and the marks `marks` is
/// asked for.
pub(super) fn asks_of_new_link(
    def: &PackageDef,
    app: Option<&Capabilities>,
    marks: &Marks,
    trust: Trust,
) -> Asks {
    let of = Owner::Package(def.name.clone());
    let mut asks = rights_of(def, app);
    let host = Ask::of_host(&crate::official::host_asked(def));
    let what = host.into_iter().chain(marks.asks());
    match trust {
        Trust::Image => asks.by_image(&of, what),
        Trust::Person | Trust::Official => asks.each(&of, what),
    }
    asks
}

/// With the answer `accepted` a new link of `def` gets its rights, and `host`.
fn given_to_new_link(
    accepted: &Accepted,
    def: &PackageDef,
    app: Option<&Capabilities>,
    host: &HostGrants,
) -> Result<consent::Given, LinkError> {
    let of = Owner::Package(def.name.clone());
    for r in rights_of(def, app).rows() {
        accepted.covers(&of, r.asks())?;
    }
    let rights = LinkRights {
        host: host.clone(),
        grants: def.requester.clone(),
    };
    accepted.gives(&of, rights)
}

/// The params of a new link that a person makes on the package `def` in `dir`, with `caps`: those
/// of a link that comes with an install of the package, and over them the person's `own`. With a
/// `net` among them the link has nothing of the package's.
fn params_on_package(
    dir: &Path,
    def: &PackageDef,
    mut own: BTreeMap<String, Value>,
    caps: &mut Capabilities,
) -> std::io::Result<BTreeMap<String, Value>> {
    let mut read = wyrm_core::decode::Record::of(own.clone());
    match read.opt::<String>(NET) {
        // `null` is none too
        Ok(None) => own = read.rest(),
        Ok(Some(_)) | Err(_) => caps.net.clear(),
    }
    let mut params = packages::link_params_in(dir, def, caps)?;
    params.extend(own);
    Ok(params)
}

impl Control {
    /// The capabilities in the manifest of the installed package `p`.
    pub(super) fn capabilities_here(
        &self,
        p: &PackageDef,
    ) -> Result<Option<Capabilities>, LinkError> {
        let dir = packages::dir(&self.packages_root(), p);
        packages::capabilities_in(&dir, p.kind).map_err(|e| unread(p, &e))
    }

    /// Each of `names` that a person wrote for a package is written as the package is: a disk that
    /// does not tell `A` from `a` has the file of both.
    pub(super) fn as_stored(&self, names: &BTreeSet<String>) -> Result<(), LinkError> {
        let reg = self.snapshot();
        for name in names.iter().filter(|n| !reg.packages.contains_key(*n)) {
            let mut all = reg.packages.keys();
            if let Some(p) = all.find(|p| p.eq_ignore_ascii_case(name)) {
                let named = wyrm_core::named::shown(name);
                let why = format!("no package {named}: the installed one is {p}");
                return Err(LinkError::invalid_parameter(why));
            }
        }
        Ok(())
    }
}

/// The manifest or the component of the installed package `p` is not read.
fn unread(p: &PackageDef, e: &dyn std::fmt::Display) -> LinkError {
    LinkError::internal(format!("package {}: {e}", p.name))
}

/// The param with the network list of a link.
const NET: &str = "net";

/// The grants of a new link, one per path, as [`Op::SetLinkGrant`] would leave them.
fn checked_grants(
    asked: Vec<crate::registry::LinkGrant>,
) -> Result<Vec<crate::registry::LinkGrant>, LinkError> {
    let mut by_path = BTreeMap::new();
    for g in asked {
        if g.perm != Perm::None {
            crate::registry::check_grant(&g.path, g.perm).map_err(LinkError::from)?;
        }
        by_path.insert(g.path.clone(), g);
    }
    let mut grants: Vec<_> = by_path.into_values().collect();
    grants.retain(|g| g.perm != Perm::None);
    grants.sort();
    Ok(grants)
}

/// What a new link runs.
struct RunsOn {
    driver: String,
    mode: Mode,
    /// `None`: a driver of the build, or code that runs elsewhere.
    package: Option<PackageDef>,
}

/// The asks of an install in words: those of the new link by themselves, those of a link that
/// goes onto the new version with its name.
fn in_words(asks: &Asks) -> Vec<String> {
    let row = |r: &consent::Row| match &r.of {
        Owner::Link(id) => format!("link {id}: {}", r.words()),
        Owner::Package(_) | Owner::Nobody => r.words(),
    };
    asks.rows().iter().map(row).collect()
}

pub(super) async fn declare_package(
    ctx: &LinkCtx,
    ctl: &Control,
    p: &PackageDef,
) -> wyrm_link_sdk::Result<()> {
    let path = format!("packages/{}", p.name);
    let mut node = NodeMeta::folder()
        .is("wy:package")
        .attr("version", p.version.as_str())
        .attr("kind", p.kind.name())
        .attr("source", p.source.as_str())
        .attr("sha256", p.sha256.as_str())
        .attr("installed", p.installed);
    if !p.description.is_empty() {
        node = node.attr("description", p.description.as_str());
    }
    ctx.declare_node(&path, node).await?;
    declare_remove(ctx, &path).await?;
    updates::declare_values(ctx, ctl, p).await
}

/// Unix milliseconds as ISO 8601 UTC with milliseconds.
pub(super) fn iso_utc_ms(ms: u64) -> String {
    let s = iso_utc(ms / 1000);
    format!("{}.{:03}Z", s.trim_end_matches('Z'), ms % 1000)
}

/// `secs` since the epoch as ISO 8601 UTC (`2026-10-22T03:43:00Z`).
pub(super) fn iso_utc(secs: u64) -> String {
    let (y, m, d) = wyrm_core::time::civil_from_days((secs / 86_400) as i64);
    let t = secs % 86_400;
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        t / 3600,
        t % 3600 / 60,
        t % 60
    )
}

impl Admin {
    /// `upstream ▸ add_output` (ADR 0056): `links ▸ install` of a built-in driver,
    /// or `install_repo` of a repository package, whose category's direction is
    /// `out` or `both`; anything else is refused before anything is installed.
    pub(super) async fn add_output(
        &self,
        a: AddOutput,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        let repo = self.ctl.repo_entries();
        let not_output = |what: &str, category: Option<&str>| {
            LinkError::invalid_parameter(format!(
                "{what} is not an output (category {}): install it in sys/links",
                category.unwrap_or("none")
            ))
        };
        match (a.driver, a.package) {
            (Some(driver), None) => {
                let category = crate::official::category_of(&driver, &repo);
                if !Direction::of(category.as_ref()).is_output() {
                    return Err(not_output(&driver, category.as_ref().map(OrUnknown::name)));
                }
                let params = a.params.unwrap_or_default();
                let accept = a.opts.accept;
                self.install_by_driver(a.link.name, driver, a.mode, params, accept, sub)
                    .await
            }
            (None, Some(package)) => {
                if a.mode.is_some() || a.params.is_some() {
                    return Err(LinkError::invalid_parameter(
                        "mode and params are a driver's: a package runs as its kind",
                    ));
                }
                let category = repo
                    .iter()
                    .find(|e| e.name == package)
                    .and_then(|e| e.category.clone());
                if !Direction::of(category.as_ref()).is_output() {
                    return Err(not_output(&package, category.as_ref().map(OrUnknown::name)));
                }
                let _busy = self.ctl.busy()?;
                Ok(Some(outcome(
                    self.install_from_repo(&a.link.name, &package, sub, a.opts)
                        .await,
                )))
            }
            _ => Err(LinkError::invalid_parameter(
                "driver or package: give one of them",
            )),
        }
    }

    /// `links ▸ install`.
    pub(super) async fn install(
        &self,
        a: Install,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        let params = a.params.unwrap_or_default();
        self.install_by_driver(a.id, a.driver, a.mode, params, a.accept, sub)
            .await
    }

    /// `links ▸ install`, and `upstream ▸ add_output` of a driver: a person makes the link `id` on
    /// `driver` (`mode` left out: what the driver runs as). The link has the asks of each package
    /// whose component it runs ([`params_reach::packages_in`]), and after the answer the rights of
    /// each. On a package it gets what a link gets that comes with an install of the package;
    /// params that the person gives are theirs. What the build has asks for nothing. A long step,
    /// as every install: a rebuild of the router waits for it. The packages are this install's
    /// from the versions that are read and asked for until the start of the link: an embedded
    /// link has started by then, the start of a process is asked for ([`Rebuild::Links`]).
    /// `busy` while another operation has one.
    pub(super) async fn install_by_driver(
        &self,
        id: String,
        driver: String,
        mode: Option<Mode>,
        params: BTreeMap<String, Value>,
        accept: bool,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        let _busy = self.ctl.busy()?;
        let new = self.ctl.new_link(&id)?;
        let mut all = Value::Map(params);
        let runs_on = || {
            let driver = self.ctl.of_component(&driver, mode, &all);
            self.runs_on(&id, driver, mode, &all)
        };
        let on = runs_on()?;
        let names = params_reach::packages_in(&on.driver, on.mode, &all);
        self.ctl.as_stored(&names)?;
        let _packages = self.ctl.claim_packages(&names)?;
        // the packages as they are under the claims
        let on = runs_on()?;
        let own = on.package.as_ref().map(|p| p.name.as_str());
        let mut rights = match own {
            Some(_) => LinkRights::default(),
            None => LinkRights {
                host: host_grants::of_build(&on.driver, on.mode),
                grants: Vec::new(),
            },
        };
        let reg = self.ctl.registry();
        let (mut asks, mut said, mut runs) = (Asks::default(), Vec::new(), Vec::new());
        for p in names.iter().filter_map(|name| reg.packages.get(name)) {
            let mut caps = self.ctl.capabilities_here(p)?;
            if let Some(c) = caps.take_if(|_| own == Some(p.name.as_str())) {
                let (with, c) = self.params_on(p, all, c).await?;
                (all, caps) = (with, Some(c));
            }
            let marks = self.ctl.marks_here(p).await;
            let of_package = asks_of_new_link(p, caps.as_ref(), &marks, Trust::Person);
            if !of_package.is_empty() {
                let words = in_words(&of_package).join("; ");
                said.push(format!("package {} asks for: {words}", p.name));
            }
            asks.append(of_package);
            runs.push((p, caps));
        }
        let accepted = asks
            .answer(Owner::Link(id.clone()), accept)
            .map_err(|_said| {
                LinkError::invalid_parameter(format!(
                    "{}. Nothing is installed: read it, then install again with Accept Requested \
                 Rights",
                    said.join(". ")
                ))
            })?;
        for (p, caps) in runs {
            let host = crate::official::host_asked(p);
            let given = given_to_new_link(&accepted, p, caps.as_ref(), &host)?;
            rights = rights.and(given.into_rights());
        }
        self.make_link(&new, on, all, rights, sub).await
    }

    /// [`params_on_package`] for a link on `p`, with what is left of `caps`.
    async fn params_on(
        &self,
        p: &PackageDef,
        own: Value,
        mut caps: Capabilities,
    ) -> Result<(Value, Capabilities), LinkError> {
        let dir = packages::dir(&self.ctl.packages_root(), p);
        let of = p.clone();
        let own = match own {
            Value::Map(m) => m,
            _ => BTreeMap::new(),
        };
        // it reads the component
        let read = move |_: &Control| {
            params_on_package(&dir, &of, own, &mut caps).map(|all| (Value::Map(all), caps))
        };
        self.ctl.looks(read).await?.map_err(|e| unread(p, &e))
    }

    /// A new link `id` on `driver` with what is `given`, for an operation that asked for it.
    pub(super) async fn install_link(
        &self,
        id: String,
        driver: String,
        mode: Mode,
        params: Value,
        given: consent::Given,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        let new = self.ctl.new_link(&id)?;
        let on = self.runs_on(&id, driver, Some(mode), &params)?;
        given.check(&id, &on.driver);
        self.make_link(&new, on, params, given.into_rights(), sub)
            .await
    }

    /// What a new link `id` with `params` runs on `driver`; refused before anything changes.
    fn runs_on(
        &self,
        id: &str,
        driver: String,
        mode: Option<Mode>,
        params: &Value,
    ) -> Result<RunsOn, LinkError> {
        let ctl = &self.ctl;
        let compiled = ctl.host.drivers().contains(&driver.as_str());
        // a driver this build does not have runs from its package (ADR 0083)
        let driver = match providers::package_of(&ctl.host.drivers(), &driver) {
            Some(p) if mode != Some(Mode::External) => {
                ctl.require_package(&driver)?;
                format!("{}{p}", packages::DRIVER_PREFIX)
            }
            _ => driver,
        };
        // `pkg:<name>`: an installed package (ADR 0011); process packages
        // run as process links, never embedded.
        let package = match driver.strip_prefix(packages::DRIVER_PREFIX) {
            Some(name) => Some(ctl.registry().packages.get(name).cloned().ok_or_else(|| {
                LinkError::invalid_parameter(format!(
                    "no package {}",
                    wyrm_core::named::shown(name)
                ))
            })?),
            None => None,
        };
        let mode = match mode {
            Some(m) => m,
            None => match &package {
                Some(p) => p.kind.mode(),
                None if compiled => Mode::Embedded,
                None => Mode::External,
            },
        };
        if let Some(p) = &package {
            if mode != p.kind.mode() {
                return Err(LinkError::invalid_parameter(format!(
                    "package {} runs as {} links",
                    p.name,
                    p.kind.name()
                )));
            }
        }
        crate::registry::validate_new_link_id(id).map_err(LinkError::from)?;
        if ctl.peers().downstream.iter().any(|d| d == id) {
            return Err(LinkError::invalid_parameter(format!(
                "link id {id:?} is a downstream site (downstream/{id} is its broker node)"
            )));
        }
        // Before any side effect (token, secret purge) on an existing id.
        if ctl.registry().links.contains_key(id) {
            return Err(LinkError::invalid_parameter(format!("link {id} exists")));
        }
        crate::secrets::lint_params(params, "params")
            .map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
        if mode != Mode::External && package.is_none() && !compiled {
            return Err(LinkError::invalid_parameter(format!(
                "driver {} is not compiled in",
                wyrm_core::named::shown(&driver)
            )));
        }
        if mode == Mode::Process && ctl.cfg.link_endpoint.is_none() {
            return Err(LinkError::not_supported(
                "process mode needs a tls/ listener",
            ));
        }
        if driver == AGENT_DRIVER && mode == Mode::External {
            return Err(LinkError::invalid_parameter(
                "an agent link runs embedded or as a supervised process: its key is trusted by every link",
            ));
        }
        if driver == AGENT_DRIVER {
            check_agent_refs(params)?;
        }
        if ctl.cfg.operators.iter().any(|o| o == id) {
            return Err(LinkError::invalid_parameter("id is an operator CN"));
        }
        Ok(RunsOn {
            driver,
            mode,
            package,
        })
    }

    /// The link that `new` holds the id of, on `on` with `rights`: its files, its record, its start.
    /// The record has all its rights from the first moment: a link that does not come up now has
    /// them when it does.
    async fn make_link(
        &self,
        new: &claims::NewLink,
        on: RunsOn,
        params: Value,
        rights: LinkRights,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        let ctl = &self.ctl;
        let id = new.id().to_owned();
        let (driver, mode) = (on.driver, on.mode);
        let LinkRights { host, grants } = rights;
        let grants = checked_grants(grants)?;
        let (of, new) = (host.clone(), params.clone());
        // as an edit checks them; a process parses its own
        let checks = match &on.package {
            Some(p) => p.kind == PackageKind::Wasm,
            None => mode != Mode::External,
        };
        let checks = checks.then(|| driver.clone());
        ctl.looks(move |ctl| {
            if let Some(driver) = checks {
                ctl.host.validate(&driver, &new)?;
                ctl.host.components_fit(&driver, &new)?;
            }
            ctl.check_roots(&of, &new)
        })
        .await??;
        ctl.clear_link_dir(&id, sub)?;
        let (token_hash, token) = ctl.new_token_for(&id, mode)?;
        let def = LinkDef {
            id: id.clone(),
            driver,
            mode,
            params: encode_params(&params)?,
            token_hash,
            rev: 1,
            origin: Origin::Runtime,
            created: now_s(),
            display: None,
            granted: None,
            log_level: None,
            grants,
            host: Some(host),
        };
        ctl.secrets
            .drop_link(&id)
            .map_err(|e| LinkError::internal(e.to_string()))?;
        ctl.apply(Op::Install(def.clone())).map_err(rejected)?;
        ctl.record(sub, AuditOp::Install, &id, Status::Ok, mode.name());
        if let Some(h) = def.host.as_ref().filter(|h| !h.is_empty()) {
            ctl.record_host(&id, h, sub);
        }
        for g in &def.grants {
            let shown = format!("{} {}", g.path, g.perm.name());
            ctl.record(sub, AuditOp::LinkGrant, &id, Status::Ok, &shown);
        }
        if !def.grants.is_empty() {
            // the router ACL and every link's trust list follow
            ctl.schedule_reload(Rebuild::Grants, &id);
        }
        ctl.ensure_requester_key(&def)
            .map_err(|e| LinkError::internal(e.to_string()))?;
        ctl.ensure_store_key(&id)
            .map_err(|e| LinkError::internal(e.to_string()))?;
        if def.driver == AGENT_DRIVER {
            // New trusted key: running links restart with the new trust list.
            ctl.ensure_agent_key(&def)
                .map_err(|e| LinkError::internal(e.to_string()))?;
            ctl.schedule_reload(Rebuild::AgentKey, &id);
        }
        declare_link(&self.ctx, &def).await?;
        updates::declare_restore_points(&self.ctx, ctl, &id).await?;
        updates::publish_count(&self.ctx, ctl).await;
        let mut reply = BTreeMap::new();
        if mode.is_remote() {
            // key generation and fsync under the process-wide issue lock: off the
            // runtime's threads
            let cert = {
                let (c, id) = (Arc::clone(ctl), id.clone());
                tokio::task::spawn_blocking(move || c.link_cert(&id))
                    .await
                    .map_err(|e| LinkError::internal(e.to_string()))?
                    .map_err(|e| LinkError::internal(e.to_string()))?
            };
            if let Some(t) = token {
                // External links: shown once; the files stay on the broker host.
                reply.insert("token".into(), Value::Str(t));
                reply.insert("cert".into(), Value::Str(cert.cert.display().to_string()));
                reply.insert("key".into(), Value::Str(cert.key.display().to_string()));
                reply.insert("ca".into(), Value::Str(ctl.ca_path().display().to_string()));
            }
            ctl.schedule_reload(Rebuild::Links, &id);
        } else {
            self.embedded.start(ctl, &self.ctx, &def).await?;
            if ctl.cfg.per_link_router_rules {
                ctl.schedule_reload(Rebuild::Links, &id);
            }
        }
        Ok(Some(Value::Map(reply)))
    }

    /// Install a package from `zip` and run it as the link `link`
    /// (ADR 0011). The same version with the same bytes is reused (another
    /// link of the package); a new version is an update (ADR 0048,
    /// [`Admin::update_package`]): the old one is kept for a rollback, every
    /// link that runs the package starts on the new one, and a health check
    /// follows in the background. `Err` is the message of `success: false`.
    pub(super) async fn install_package(
        &self,
        link: &str,
        zip: Vec<u8>,
        source: PackageSource,
        sub: &str,
        opts: updates::UpdateOpts,
    ) -> Result<String, InstallError> {
        let accept = opts.accept;
        let PackageSource {
            text: source,
            trust,
        } = source;
        crate::registry::validate_link_id(link)?;
        let root = self.ctl.packages_root();
        let now = now_s();
        let mut unpacked = {
            let root = root.clone();
            tokio::task::spawn_blocking(move || packages::unpack(&zip, &root, &source, now))
                .await
                .map_err(InstallError::Join)??
        };
        unpacked.def.official = trust == Trust::Official;
        let def = unpacked.def.clone();
        let app = unpacked.app.clone();
        let params = unpacked.link_params();
        let note = unpacked.note.clone();
        let marks = self.ctl.marks_of(&unpacked).await;
        let framework = unpacked.framework;
        if def.kind == PackageKind::Process && self.ctl.cfg.link_endpoint.is_none() {
            return Err(InstallError::NoListener);
        }
        // one operation on a package at a time, from here to the end of this
        // install or, for an update, of its health check (ADR 0048 §1.9)
        let claim = self
            .ctl
            .claim_package(&def.name)
            .map_err(InstallError::Claimed)?;
        let reg = self.ctl.registry();
        let driver = format!("{}{}", packages::DRIVER_PREFIX, def.name);
        let old = reg.packages.get(&def.name);
        if let Some(l) = reg.links.get(link) {
            // one that runs the installed version as a component is updated by its name too
            let runs = old.is_some() && params_reach::packages_of(l).contains(&def.name);
            if l.driver != driver && !runs {
                return Err(InstallError::OtherDriver {
                    link: link.to_owned(),
                    driver: l.driver.clone(),
                });
            }
        }
        // another version is installed, or none: the links that name the package go onto this
        // one (ADR 0048)
        let change = match old.is_some_and(|p| p.version == def.version) {
            true => None,
            false => Some(self.change_to(old, &unpacked, marks.clone(), None).await?),
        };
        let change = change.filter(|c| old.is_some() || !c.links.is_empty());
        let new_link = !reg.links.contains_key(link);
        // A new link gets the package's network allowlist and grants: only when the installer
        // saw them and said so (security review WASM-1: a compromised repository or URL could
        // ship egress and PLC writes that applied unasked). Nothing is installed without it.
        let accepted = match new_link || (old.is_none() && change.is_some()) {
            // an update asks for itself
            false => None,
            true => {
                let of = Owner::Package(def.name.clone());
                let mut asks = match new_link {
                    true => asks_of_new_link(&def, app.as_ref(), &marks, trust),
                    false => Asks::default(),
                };
                // one answer for the new link and for those that change with it
                if let Some(c) = &change {
                    asks.append(c.asks.clone());
                }
                let accepted = asks.answer(of, accept).map_err(|asks| InstallError::Asks {
                    name: def.name.clone(),
                    version: def.version.clone(),
                    asks: in_words(&asks),
                })?;
                Some(accepted)
            }
        };
        let mut message = match (old, change) {
            (Some(old), Some(change)) => {
                self.update_package(old, unpacked, change, opts, sub, claim)
                    .await?
            }
            (Some(old), None) => {
                if old.sha256 != def.sha256 {
                    return Err(InstallError::OtherContent {
                        name: def.name,
                        version: def.version,
                    });
                }
                if def.kind == PackageKind::Wasm {
                    self.ctl.publish_component(&def)?;
                }
                format!("package {} {} is installed", def.name, def.version)
            }
            (None, change) => {
                // no version is installed: a directory of this one is what
                // an install that ended before its registry record left
                let left = packages::dir(&root, &def);
                crate::nofollow::remove_any(&left)
                    .map_err(|e| InstallError::Left(backups::FileError::new(&left, e)))?;
                unpacked.commit(&root)?;
                if def.kind == PackageKind::Wasm {
                    self.ctl.publish_component(&def)?;
                }
                self.ctl
                    .apply(Op::PutPackage(def.clone()))
                    .map_err(InstallError::Registry)?;
                self.ctl.record(
                    sub,
                    AuditOp::PackageInstall,
                    &def.name,
                    Status::Ok,
                    &install_detail(&def, app.as_ref()),
                );
                declare_package(&self.ctx, &self.ctl, &def)
                    .await
                    .map_err(InstallError::Declare)?;
                let mut m = format!("package {} {} installed", def.name, def.version);
                if let (Some(c), Some(accepted)) = (&change, &accepted) {
                    let app = app.as_ref();
                    self.links_on_new_version(&c.links, &def, app, accepted, sub, &mut m)
                        .await;
                }
                m
            }
        };
        if let Some(accepted) = accepted.filter(|_| new_link) {
            let no_params = || Value::Map(Default::default());
            let (mode, params) = match def.kind {
                // a portable app as a process: its capabilities as params, as
                // for its WASM twin (ADR 0023)
                PackageKind::Process if app.is_some() => (Mode::Process, params),
                PackageKind::Process => (Mode::Process, no_params()),
                // Embedded: an app component (ADR 0023) runs as driver
                // `app` with its capabilities as params, a driver of the
                // framework as driver `driver` (ADR 0086); a driver or
                // point component gets one connection on it, devices and
                // points come from its own Add actions (ADR 0012).
                PackageKind::Wasm => (Mode::Embedded, params),
            };
            let host = crate::official::host_asked(&def);
            let given = given_to_new_link(&accepted, &def, app.as_ref(), &host)
                .map_err(InstallError::Link)?;
            self.install_link(link.to_owned(), driver, mode, params, given, sub)
                .await
                .map_err(InstallError::Link)?;
            message.push_str(&format!("; link {link} installed"));
            // what the app link may use, shown (ADR 0023)
            if let Some(c) = &app {
                message.push_str(&format!("; capabilities {}", c.describe()));
                // a driver of the framework has them in its connections
                if c.serial() > 0 && !framework {
                    message.push_str("; name its serial ports in the link's param serial");
                }
            }
            if let Some(n) = note {
                message.push_str(&format!("; {n}"));
            }
            for m in marks.in_words() {
                message.push_str(&format!("; {m}"));
            }
            if let Some(h) = super::host_grants::words(&host) {
                message.push_str(&format!("; host: {h}"));
            }
            for g in &def.requester {
                message.push_str(&format!("; grant {} {}", g.path, g.perm.name()));
            }
        }
        Ok(message)
    }

    /// After an upgrade, `links`, those of package `def`, run the new version:
    /// an app component's running links swap code in place (hot start, ADR
    /// 0023: the tree stays, the store carries over); every other link of the
    /// package stops and starts from the new files. One link that fails does
    /// not stop the others; returns `<id> (<error>)` of each that failed, each
    /// also audited, and whether any link was hot started.
    pub(super) async fn upgrade_links(
        &self,
        links: &[LinkDef],
        def: &PackageDef,
        app: bool,
        sub: &str,
    ) -> (Vec<String>, bool) {
        let mut failed = Vec::new();
        let swapped = if def.kind == PackageKind::Wasm && app {
            match self.ctl.host.reload_package(&def.name).await {
                Ok(ids) => ids,
                Err(e) => {
                    warn!(package = %def.name, "hot start: {e}; the links restart instead");
                    Vec::new()
                }
            }
        } else {
            Vec::new()
        };
        for l in links {
            if swapped.contains(&l.id) {
                self.ctl
                    .record(sub, AuditOp::HotStart, &l.id, Status::Ok, &def.version);
                continue;
            }
            if let Err(e) = self.restart_link(&l.id, sub).await {
                self.ctl.record(
                    sub,
                    AuditOp::Start,
                    &l.id,
                    e.status,
                    &format!("after upgrade to {}: {}", def.version, e.message),
                );
                failed.push(format!("{} ({})", l.id, e.message));
            }
        }
        (failed, !swapped.is_empty())
    }

    /// "from Repository": the index entry's zip, which must match its
    /// SHA-256.
    pub(super) async fn install_from_repo(
        &self,
        link: &str,
        package: &str,
        sub: &str,
        opts: updates::UpdateOpts,
    ) -> Result<String, InstallError> {
        let index = self
            .ctl
            .cfg
            .repository
            .clone()
            .ok_or(InstallError::NoRepository)?;
        let state = self
            .ctl
            .repo
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        let list = match state {
            Some(Ok(list)) => list,
            Some(Err(e)) => return Err(InstallError::RepoUnreachable(e)),
            None => return Err(InstallError::RepoLoading),
        };
        let e = list
            .into_iter()
            .find(|e| e.name == package)
            .ok_or_else(|| InstallError::NotInRepo(package.to_owned()))?;
        // this host's file (ADR 0021); a relative url is in the repository
        let host = packages::platform();
        let a = e.asset(&host).ok_or_else(|| InstallError::NoBuild {
            package: package.to_owned(),
            host: host.clone(),
        })?;
        let url = wyrm_link_sdk::package::resolve(&index, &a.url)
            .map_err(|e| InstallError::AssetUrl(e.to_string()))?;
        let zip = crate::fetch::get(&url, packages::MAX_ZIP, FETCH_TIMEOUT).await?;
        let got = wyrm_core::hex::sha256_hex(&zip);
        if !got.eq_ignore_ascii_case(&a.sha256) {
            return Err(InstallError::Sha {
                package: package.to_owned(),
                got,
            });
        }
        let source = PackageSource {
            text: format!("repository {}", wyrm_core::weburl::shown(&index)),
            trust: match self.ctl.is_official(&e) {
                true => Trust::Official,
                false => Trust::Person,
            },
        };
        self.install_package(link, zip, source, sub, opts).await
    }

    pub(super) async fn remove_package(
        &self,
        name: &str,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        let def = self
            .ctl
            .registry()
            .packages
            .get(name)
            .cloned()
            .ok_or_else(|| LinkError::not_found(name.to_owned()))?;
        if let Some(l) = updates::links_of(&self.ctl, name).first() {
            let why = format!("link {} runs package {name}", l.id);
            return Err(LinkError::invalid_parameter(why));
        }
        let files = [
            self.ctl.packages_root().join(name),
            self.ctl.component_store().join(format!("{name}.wasm")),
        ];
        // a component is known by its bytes, so they are read before they go
        let component = match def.kind {
            PackageKind::Wasm => component_sha(files[1].clone()).await,
            _ => None,
        };
        let trash = self
            .ctl
            .apply_and_set_aside(Op::RemovePackage(name.to_owned()), files)
            .map_err(rejected)?;
        self.ctl
            .record(sub, AuditOp::PackageRemove, name, Status::Ok, &def.version);
        self.ctl.empty(trash, sub, AuditOp::PackageRemove, name);
        if let Some(sha) = component {
            let host = self.ctl.host.clone();
            tokio::task::spawn_blocking(move || host.forget_component(&sha));
        }
        self.ctx.remove_node(&format!("packages/{name}")).await?;
        Ok(None)
    }

    /// The installed package `name`, or `not_found`.
    pub(super) fn package(&self, name: &str) -> wyrm_link_sdk::Result<PackageDef> {
        self.ctl
            .registry()
            .packages
            .get(name)
            .cloned()
            .ok_or_else(|| LinkError::not_found(name.to_owned()))
    }
}

/// `sys/links ▸ install…`: the actions of the links root, each from its own
/// source of a link (a driver, a package from a zip, a component, a URL, a
/// Git repository, the package repository, a backup).
pub(super) mod links_actions {
    use super::*;

    pub(crate) async fn invoke(
        admin: &Admin,
        path: &str,
        action: &str,
        args: Value,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        match action {
            "install" => admin.install(Install::decode(args)?, sub).await,
            "install_zip" => {
                let _busy = admin.ctl.busy()?;
                let a = InstallZip::decode(args)?;
                let r = admin
                    .install_package(
                        &a.link.name,
                        a.zip,
                        PackageSource::person("zip"),
                        sub,
                        a.opts,
                    )
                    .await;
                Ok(Some(outcome(r)))
            }
            "install_wasm" => {
                let _busy = admin.ctl.busy()?;
                let a = InstallWasm::decode(args)?;
                let r = match packages::wrap_component(&a.link.name, &a.wasm) {
                    Ok(zip) => {
                        admin
                            .install_package(
                                &a.link.name,
                                zip,
                                PackageSource::person("wasm"),
                                sub,
                                a.opts,
                            )
                            .await
                    }
                    Err(e) => Err(e.into()),
                };
                Ok(Some(outcome(r)))
            }
            "install_url" => {
                let _busy = admin.ctl.busy()?;
                let a = InstallUrl::decode(args)?;
                let r = match crate::fetch::get(&a.url, packages::MAX_ZIP, FETCH_TIMEOUT).await {
                    Ok(zip) => {
                        let source = format!("url {}", wyrm_core::weburl::shown(a.url.trim()));
                        admin
                            .install_package(
                                &a.link.name,
                                zip,
                                PackageSource::person(source),
                                sub,
                                a.opts,
                            )
                            .await
                    }
                    Err(e) => Err(e.into()),
                };
                Ok(Some(outcome(r)))
            }
            "install_git" => {
                let _busy = admin.ctl.busy()?;
                let a = InstallGit::decode(args)?;
                let (url, git_ref) = (&a.url, &a.git_ref);
                let root = admin.ctl.packages_root();
                // file:// only in the dev profile (tests, a local checkout)
                let r = match crate::git::clone_zip(url, git_ref, admin.ctl.cfg.dev, &root).await {
                    Ok((zip, commit)) => {
                        let url = wyrm_core::weburl::shown(url);
                        let source = format!("git {url} {git_ref} {commit}");
                        admin
                            .install_package(
                                &a.link.name,
                                zip,
                                PackageSource::person(source),
                                sub,
                                a.opts,
                            )
                            .await
                    }
                    Err(e) => Err(e.into()),
                };
                Ok(Some(outcome(r)))
            }
            "install_repo" => {
                let _busy = admin.ctl.busy()?;
                let a = InstallRepo::decode(args)?;
                Ok(Some(outcome(
                    admin
                        .install_from_repo(&a.link.name, &a.package, sub, a.opts)
                        .await,
                )))
            }
            "install_backup" => {
                let _busy = admin.ctl.busy()?;
                let a = restore::InstallBackup::decode(args)?;
                let done = admin.install_backup(a, sub).await;
                Ok(Some(outcome(done)))
            }
            _ => Err(LinkError::not_supported(format!("{path}/~act/{action}"))),
        }
    }
}
