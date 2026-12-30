//! What a process link reaches on the host beyond its own directory (ADR 0085 §4): who
//! decided it. A grant belongs to a link and is kept with it ([`LinkDef::host`]).
//!
//! * A person installs: the package's asks are shown, and given with `accept`.
//! * No person is there (a link that moves onto its package, one of `wyrmd.json5`): what the
//!   list of official links of this broker names, for a package that came from the project
//!   ([`PackageDef::official`]), never for one that only has the name. The rest waits:
//!   `accept_grants` on the link gives it.
//! * A link from before: once, by the name of its package or driver.

use super::*;
use crate::official::{host_asked, host_of_driver, host_of_package, host_unasked};
use crate::registry::HostGrants;

/// Where the bytes of a package come from.
pub(super) struct PackageSource {
    /// `zip`, `url <url>`, … ([`PackageDef::source`]).
    pub text: String,
    pub trust: Trust,
}

/// Who answers for what a package asks of the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Trust {
    /// The person who installs it, each time.
    Person,
    /// The project: the official index names these bytes.
    Official,
    /// The person who made the image this broker started from.
    Image,
}

impl PackageSource {
    pub fn person(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            trust: Trust::Person,
        }
    }
}

/// What a new link gets of the host.
pub(super) enum HostAsk {
    /// A person installs it on what is here, with `accept` or without: asked again.
    Person { accept: bool },
    /// Shown and accepted before.
    Given(consent::GivenHost),
}

/// The words for a refused install or an audit record, `None` for nothing.
pub(super) fn words(host: &HostGrants) -> Option<String> {
    (!host.is_empty()).then(|| host.in_words().join("; "))
}

/// What the process of link `def` reaches on the host beyond its own directory: what its
/// policy is made of ([`Control::hold`]) and what a person is shown. For a package link that
/// is what the link was given, of what its `package` asks for; for a driver of the build the
/// list of this broker. So `host` of a definition gives nothing by itself: it may come from
/// a backup.
pub(super) fn enforced(def: &LinkDef, package: Option<&PackageDef>) -> HostGrants {
    match (def.mode, package, &def.host) {
        (Mode::Process, Some(p), Some(given)) => given.both(&host_asked(p)),
        _ if def.driver.starts_with(packages::DRIVER_PREFIX) => HostGrants::default(),
        (mode, ..) => of_build(&def.driver, mode),
    }
}

/// The package of link `def` in `reg`.
fn package_in<'a>(reg: &'a Registry, def: &LinkDef) -> Option<&'a PackageDef> {
    let name = def.driver.strip_prefix(packages::DRIVER_PREFIX)?;
    reg.packages.get(name)
}

/// What a link of package `p` that `had` this keeps of it: what `p` asks for, and the version
/// that a rollback goes back to. Nobody was shown the rest: `had` is from a backup, and a
/// later version could ask for it.
fn kept(had: &HostGrants, p: &PackageDef) -> HostGrants {
    let before = p.previous.as_ref().map(|b| host_asked(&b.def));
    let asked = host_asked(p);
    // one of the two parameter names is had: `with` alone would drop the older one
    had.both(&asked)
        .with(&had.both(&before.unwrap_or_default()))
}

/// What link `def` of `reg`, the registry of a backup, has in its record from now on: nothing
/// but what its package's versions ask for. A driver of the build and a package that is not
/// there have no use for a record.
fn host_restored(def: &LinkDef, reg: &Registry) -> HostGrants {
    match package_in(reg, def) {
        Some(p) => kept(&def.host.clone().unwrap_or_else(|| by_name(def)), p),
        None => HostGrants::default(),
    }
}

/// What takes the claims out of `reg`, the registry of a backup, before it is in place: no
/// package counts as the project's (its bytes were not checked here), each link has
/// [`host_restored`], and no link has earlier params: its revisions start with the restored one.
pub(super) fn without_claims(reg: &Registry) -> Vec<Op> {
    let claims = |p: &PackageDef| p.official || p.previous.as_ref().is_some_and(|b| b.def.official);
    let packages = reg.packages.values().filter(|p| claims(p)).map(|p| {
        let mut p = p.clone();
        p.official = false;
        if let Some(b) = &mut p.previous {
            b.def.official = false;
        }
        Op::PutPackage(p)
    });
    let links = reg.links.values().map(|d| Op::SetHostGrants {
        id: d.id.clone(),
        host: host_restored(d, reg),
    });
    let earlier = reg.history.keys().cloned().map(Op::ForgetParams);
    packages.chain(links).chain(earlier).collect()
}

/// All that link `def` of `reg`, the registry of a backup, can reach with no person asked
/// again, on a broker with `drivers`: what it has, and what the list names for its package,
/// which the start may install or replace from a file of the project. More than one: they may
/// name different parameters.
fn may_reach(def: &LinkDef, reg: &Registry, drivers: &[&str]) -> Vec<HostGrants> {
    if def.mode == Mode::External {
        return Vec::new();
    }
    if let Some(package) = providers::package_of(drivers, &def.driver) {
        // the start moves it onto its package; `SetLinkPackage` drops what the record had
        return vec![host_of_package(package)];
    }
    match def.driver.strip_prefix(packages::DRIVER_PREFIX) {
        Some(name) => vec![host_restored(def, reg), host_of_package(name)],
        None => vec![enforced(def, None)],
    }
}

/// What a link from before ADR 0085 gets, by the name of its package or driver alone.
fn by_name(d: &LinkDef) -> HostGrants {
    match d.driver.strip_prefix(packages::DRIVER_PREFIX) {
        Some(name) if d.mode == Mode::Process => host_of_package(name),
        Some(_) => HostGrants::default(),
        None => of_build(&d.driver, d.mode),
    }
}

/// What a link on `driver` without a package gets as a process: a driver of the build is the
/// project's.
fn of_build(driver: &str, mode: Mode) -> HostGrants {
    match mode {
        Mode::Process => host_of_driver(driver),
        Mode::Embedded | Mode::External => HostGrants::default(),
    }
}

impl HostAsk {
    /// What a link on `driver` gets, `package` its package when it has one; the refusal lists
    /// what was not accepted.
    pub fn decide(
        self,
        driver: &str,
        mode: Mode,
        package: Option<&PackageDef>,
    ) -> Result<HostGrants, LinkError> {
        match (self, package) {
            (HostAsk::Given(h), _) => Ok(h.into_grants()),
            (HostAsk::Person { .. }, None) => Ok(of_build(driver, mode)),
            (HostAsk::Person { accept }, Some(p)) => {
                let asked = host_asked(p);
                let mut asks = Asks::default();
                let more = Ask::of_host(&asked.beyond(&host_unasked(p)));
                asks.each(&Owner::Package(p.name.clone()), more);
                match asks.answer(Owner::Package(p.name.clone()), accept) {
                    Ok(_) => Ok(asked),
                    Err(asks) => Err(LinkError::invalid_parameter(format!(
                        "package {} asks for: {}. Nothing is installed: read it, then \
                         install again with Accept Requested Rights",
                        p.name,
                        asks.words().join("; ")
                    ))),
                }
            }
        }
    }
}

impl Control {
    /// [`enforced`] of the link `def` of this broker.
    pub(super) fn host_of(&self, def: &LinkDef) -> HostGrants {
        enforced(def, package_in(&self.snapshot(), def))
    }

    /// What a link with `host` ([`enforced`]) and `params` reaches on the host that `old`, the
    /// link as it is here, does not: each grant, and each directory by its path.
    /// Someone else wrote the params (a backup): the name of a parameter does not say where
    /// it leads.
    pub(super) fn new_reach(
        &self,
        host: &HostGrants,
        params: &[u8],
        old: Option<&LinkDef>,
    ) -> Vec<Ask> {
        let had = old.map(|o| self.host_of(o)).unwrap_or_default();
        let mut out = Ask::of_host(&host.beyond(&had));
        let roots = |host: &HostGrants, params: &[u8]| {
            let listed = Control::roots_of(host, &decode_params(params));
            listed.into_iter().map(|r| {
                let at = self.cfg.isolation.leads_to(&r, &self.cfg.data_dir);
                (r, at)
            })
        };
        // one that the policy leaves out was never reached, nor what lies below it
        let before: Vec<PathBuf> = old
            .into_iter()
            .flat_map(|o| roots(&had, &o.params))
            .filter_map(|(_, at)| at.filter(|(_, given)| *given).map(|(at, _)| at))
            .collect();
        for (r, at) in roots(host, params) {
            match at {
                Some((at, _)) if before.iter().any(|b| at.starts_with(b)) => {}
                Some((at, _)) => out.push(Ask::Directory { at, answers: true }),
                None => out.push(Ask::Directory {
                    at: r,
                    answers: false,
                }),
            }
        }
        out
    }

    /// What link `def` is asked that gets `more`, with the directories this opens.
    pub(super) fn with_more(&self, def: &LinkDef, more: &HostGrants) -> Vec<Ask> {
        self.new_reach(&self.host_of(def).with(more), &def.params, Some(def))
    }

    /// What the links of `restored`, a registry that a backup puts in place of this one, can
    /// reach and the links here do not: of the host (ADR 0085), and what their grants
    /// and params open ([`params_reach::Replaced::opened`], ADR 0086). `changed`: packages whose files
    /// the backup replaces; what a link has here was not given to that code.
    pub(super) fn new_reach_of(
        &self,
        restored: &Registry,
        changed: &BTreeSet<String>,
        with_ports: &BTreeMap<String, bool>,
    ) -> Asks {
        let (here, drivers) = (self.snapshot(), self.host.drivers());
        let root = self.packages_root();
        let replaced = params_reach::Replaced {
            restored,
            here: &here,
            changed,
            drivers: &drivers,
            host: &*self.host,
            root: &root,
            with_ports,
        };
        let mut asks = Asks::default();
        for d in replaced.links() {
            let mut more: Vec<Ask> = Vec::new();
            let old = replaced.held(d);
            for host in may_reach(d, restored, &drivers) {
                for ask in self.new_reach(&host, &d.params, old) {
                    // by what is shown: two spellings of a path are one `PathBuf`
                    if !more.iter().any(|m| m.words() == ask.words()) {
                        more.push(ask);
                    }
                }
            }
            asks.together(&Owner::Link(d.id.clone()), more);
        }
        asks.append(replaced.opened());
        asks
    }

    /// The configured repository is the official one, and it is `entry` that the list of this
    /// broker names (ADR 0043 §5).
    pub(super) fn is_official(&self, entry: &packages::RepoEntry) -> bool {
        crate::official::is_official_index(self.cfg.repository.as_deref())
            && crate::official::embedded()
                .by_package(&entry.name)
                .is_some_and(|(l, _)| l.version == entry.version)
    }

    /// What a link on `driver` gets with no person to ask.
    pub(super) fn unasked(&self, driver: &str, mode: Mode) -> HostGrants {
        match driver.strip_prefix(packages::DRIVER_PREFIX) {
            Some(name) => self
                .registry()
                .packages
                .get(name)
                .map(host_unasked)
                .unwrap_or_default(),
            None => of_build(driver, mode),
        }
    }

    /// At a start, before anything is installed or moved: a link from before ADR 0085 gets
    /// what the list of official links names for its package or its driver, by the name
    /// alone. It ran without a limit until now, and a serial port must not stop at the update.
    pub(super) fn decide_host_grants(&self) {
        for d in self.registry().links.values().filter(|d| d.host.is_none()) {
            if let Err(e) = self.set_host(&d.id, None, &by_name(d), "system") {
                error!(link = %d.id, "host grants: {}", e.message);
            }
        }
    }

    /// The process links of package `p` with what they get of it unasked, after a file
    /// replaced its version.
    pub(super) fn give_unasked(&self, p: &PackageDef) {
        let driver = format!("{}{}", packages::DRIVER_PREFIX, p.name);
        for d in self.registry().links.values() {
            if d.driver != driver || d.mode != Mode::Process {
                continue;
            }
            let have = d.host.clone().unwrap_or_default();
            let host = have.with(&host_unasked(p));
            if let Err(e) = self.set_host(&d.id, d.host.as_ref(), &host, "system") {
                error!(link = %d.id, "host grants: {}", e.message);
            }
        }
    }

    /// Link `id`, which has `before`, has `host` from now on; audited when that is more or
    /// less. `true`: it changed.
    pub(super) fn set_host(
        &self,
        id: &str,
        before: Option<&HostGrants>,
        host: &HostGrants,
        sub: &str,
    ) -> Result<bool, LinkError> {
        if before == Some(host) {
            return Ok(false);
        }
        self.apply(Op::SetHostGrants {
            id: id.to_owned(),
            host: host.clone(),
        })
        .map_err(rejected)?;
        let changed = before.cloned().unwrap_or_default() != *host;
        if changed {
            self.record_host(id, host, sub);
        }
        Ok(changed)
    }

    /// The audit record of what link `id` has of the host now.
    pub(super) fn record_host(&self, id: &str, host: &HostGrants, sub: &str) {
        let has = words(host).unwrap_or_else(|| "none".into());
        self.record(
            sub,
            AuditOp::LinkGrant,
            id,
            Status::Ok,
            &format!("host: {has}"),
        );
    }

    /// What the package of link `def` asks for and the link does not have, in words.
    pub(super) fn waiting_words(&self, def: &LinkDef) -> Vec<String> {
        let waiting = self.waiting_grants(def);
        match waiting.is_empty() {
            true => Vec::new(),
            false => self
                .with_more(def, &waiting)
                .iter()
                .map(Ask::words)
                .collect(),
        }
    }

    /// What the package of link `def` asks for and the link does not have.
    pub(super) fn waiting_grants(&self, def: &LinkDef) -> HostGrants {
        let reg = self.snapshot();
        match package_in(&reg, def) {
            Some(p) if def.mode == Mode::Process => host_asked(p).beyond(&enforced(def, Some(p))),
            _ => HostGrants::default(),
        }
    }

    /// What the version `new` of the package of link `def` asks for and the link does not
    /// have with the version it runs on.
    pub(super) fn host_missing(&self, def: &LinkDef, new: &PackageDef) -> HostGrants {
        host_asked(new).beyond(&self.host_of(def))
    }
}

impl Admin {
    /// `links/<id> ▸ accept_grants`: the link gets what its package asks of the host and
    /// waits for, and starts again with it. Replies what it got, in words.
    pub(super) async fn accept_grants(
        &self,
        id: &str,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        let def = self.def(id)?;
        let waiting = self.ctl.waiting_grants(&def);
        let of = def.clone();
        let got = self.ctl.looks(move |ctl| ctl.waiting_words(&of)).await?;
        if !waiting.is_empty() {
            let host = self.ctl.host_of(&def).with(&waiting);
            self.ctl.set_host(id, def.host.as_ref(), &host, sub)?;
            self.restart_for_grants(id, sub).await?;
        }
        let got = got.into_iter().map(Value::Str).collect();
        Ok(Some(Value::Array(got)))
    }
}

#[cfg(test)]
mod tests {
    use super::super::restore_broker::in_words;
    use super::super::tests::control_tweaked;
    use super::*;
    use crate::packages::testkit::zip_of;

    fn serial_and_listen() -> HostGrants {
        HostGrants {
            serial_ports: true,
            listen: true,
            paths_param: None,
        }
    }

    /// The zip of a process package, with `host` in its manifest or without.
    fn zip(name: &str, version: &str, host: Option<&HostGrants>) -> Vec<u8> {
        let mut m = serde_json::json!({
            "name": name, "version": version, "wyrm_link": wyrm_link_sdk::LINK_PROTOCOL,
            "kind": "process", "entries": { packages::platform(): "bin/run" },
        });
        if let Some(h) = host {
            m["host"] = serde_json::to_value(h).unwrap();
        }
        zip_of(&[
            (packages::MANIFEST, m.to_string().as_bytes(), 0o644),
            ("bin/run", version.as_bytes(), 0o755),
        ])
        .unwrap()
    }

    fn package(ctl: &Control, zip: &[u8], official: bool) -> PackageDef {
        let root = ctl.packages_root();
        let mut def = packages::unpack(zip, &root, "zip", 1).unwrap().def.clone();
        def.official = official;
        def
    }

    fn link(id: &str, driver: &str, mode: Mode) -> LinkDef {
        LinkDef {
            id: id.into(),
            driver: driver.into(),
            mode,
            params: encode_params(&Value::Map(Default::default())).unwrap(),
            token_hash: if mode.is_remote() { "h" } else { "" }.into(),
            rev: 1,
            origin: Origin::Runtime,
            created: 1,
            display: None,
            granted: None,
            log_level: None,
            grants: Vec::new(),
            host: None,
        }
    }

    fn control(name: &str) -> Arc<Control> {
        control_tweaked(name, |c| {
            c.link_endpoint = Some("tls/127.0.0.1:1".into());
            // no package files beside the binary: the test's directory
            c.link_exe = c.data_dir.join("bin/wyrmd");
        })
    }

    fn host(ctl: &Control, id: &str) -> Option<HostGrants> {
        ctl.registry().links[id].host.clone()
    }

    /// A registry of the version before: a serial link of an official package keeps its port,
    /// a package of someone else gets nothing, and it is decided once.
    #[test]
    fn links_from_before_are_decided_once_by_name() {
        let ctl = control("host-before");
        for (name, asks) in [("modbus", None), ("acme", Some(serial_and_listen()))] {
            let p = package(&ctl, &zip(name, "0.4.3", asks.as_ref()), false);
            ctl.apply(Op::PutPackage(p)).unwrap();
        }
        for (id, driver, mode) in [
            ("rtu", "pkg:modbus", Mode::Process),
            ("own", "modbus", Mode::Process),
            ("acme", "pkg:acme", Mode::Process),
            ("inside", "modbus", Mode::Embedded),
            ("far", "modbus", Mode::External),
        ] {
            ctl.apply(Op::Install(link(id, driver, mode))).unwrap();
        }
        ctl.decide_host_grants();
        assert_eq!(host(&ctl, "rtu"), Some(serial_and_listen()));
        assert_eq!(host(&ctl, "own"), Some(serial_and_listen()));
        for id in ["acme", "inside", "far"] {
            assert_eq!(host(&ctl, id), Some(HostGrants::default()), "{id}");
        }
        // what the package asks for and nobody gave waits
        let waits = |id: &str| ctl.waiting_grants(&ctl.registry().links[id]);
        assert_eq!(waits("acme"), serial_and_listen());
        assert!(waits("rtu").is_empty() && waits("inside").is_empty());
        // once: a later start does not give back what is not there
        ctl.apply(Op::SetHostGrants {
            id: "rtu".into(),
            host: HostGrants::default(),
        })
        .unwrap();
        ctl.decide_host_grants();
        assert_eq!(host(&ctl, "rtu"), Some(HostGrants::default()));
    }

    /// A stored link that moves onto its package: the package beside the binary or fetched
    /// from the official index gives what the list says; a file a person put there waits.
    #[test]
    fn a_moved_link_gets_what_the_project_vouches_for() {
        let zip = zip("modbus", "9.0.0", None);
        let sha = wyrm_core::hex::sha256_hex(&zip);
        for (case, dir, mark, given) in [
            ("beside", "bin", None, true),
            (
                "fetched",
                providers::PACKAGE_FILES,
                Some(sha.as_str()),
                true,
            ),
            ("by-hand", providers::PACKAGE_FILES, None, false),
            // the mark of other bytes
            ("swapped", providers::PACKAGE_FILES, Some("00"), false),
        ] {
            let ctl = control(&format!("host-{case}"));
            let dir = ctl.cfg.data_dir.join(dir);
            std::fs::create_dir_all(&dir).unwrap();
            let file = dir.join("modbus-9.0.0.zip");
            std::fs::write(&file, &zip).unwrap();
            if let Some(m) = mark {
                std::fs::write(file.with_added_extension("official"), m).unwrap();
            }
            ctl.apply(Op::Install(link("plc", "modbus", Mode::Embedded)))
                .unwrap();
            ctl.provide_packages(Vec::new());
            let def = ctl.registry().links["plc"].clone();
            assert_eq!(def.driver, "pkg:modbus", "{case}");
            assert_eq!(ctl.registry().packages["modbus"].official, given, "{case}");
            let (has, waits) = match given {
                true => (serial_and_listen(), HostGrants::default()),
                false => (HostGrants::default(), serial_and_listen()),
            };
            assert_eq!(def.host, Some(has), "{case}");
            assert_eq!(ctl.waiting_grants(&def), waits, "{case}");
            assert!(
                !std::fs::exists(file.with_added_extension("official")).unwrap(),
                "{case}: the mark goes with the file"
            );
        }
    }

    /// A newer version of an official package from a file, while nobody is there: its links
    /// get what this broker's list names, not what the package says beyond it.
    #[test]
    fn a_file_that_asks_for_more_than_the_list_waits() {
        let ctl = control("host-more");
        let asks = HostGrants {
            serial_ports: true,
            listen: true,
            paths_param: Some("dirs".into()),
        };
        let bin = ctl.cfg.data_dir.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("modbus.zip"), zip("modbus", "9.0.0", Some(&asks))).unwrap();
        ctl.apply(Op::Install(link("plc", "modbus", Mode::Embedded)))
            .unwrap();
        ctl.provide_packages(Vec::new());
        let def = ctl.registry().links["plc"].clone();
        assert_eq!(def.host, Some(serial_and_listen()));
        assert_eq!(
            ctl.waiting_grants(&def).in_words(),
            ["reading and writing the directories in dirs"]
        );
    }

    /// `install {driver}` on a package that is here: a package that is only called `modbus`
    /// asks, the project's does not, and nothing beyond the list is given unseen.
    #[test]
    fn a_name_alone_gives_nothing() {
        let ctl = control("host-name");
        let named = package(&ctl, &zip("modbus", "1.0.0", None), false);
        let official = package(&ctl, &zip("modbus", "1.0.0", None), true);
        let asks = HostGrants {
            paths_param: Some("dirs".into()),
            ..serial_and_listen()
        };
        let more = package(&ctl, &zip("modbus", "1.0.0", Some(&asks)), true);
        let plain = package(&ctl, &zip("acme", "1.0.0", None), false);
        let decide = |p: &PackageDef, accept| {
            HostAsk::Person { accept }
                .decide("pkg:x", Mode::Process, Some(p))
                .map_err(|e| e.message)
        };
        let refused = decide(&named, false).unwrap_err();
        assert!(
            refused.contains("serial ports of this host; binding a TCP port"),
            "{refused}"
        );
        assert_eq!(decide(&named, true), Ok(serial_and_listen()));
        assert_eq!(decide(&official, false), Ok(serial_and_listen()));
        let refused = decide(&more, false).unwrap_err();
        assert!(refused.contains("dirs") && !refused.contains("serial"));
        assert_eq!(decide(&more, true), Ok(asks));
        assert_eq!(decide(&plain, false), Ok(HostGrants::default()));
        // a driver of the build is the project's
        let own = |mode| {
            HostAsk::Person { accept: false }
                .decide("modbus", mode, None)
                .map_err(|e| e.message)
        };
        assert_eq!(own(Mode::Process), Ok(serial_and_listen()));
        assert_eq!(own(Mode::Embedded), Ok(HostGrants::default()));
    }

    /// A link of `wyrmd.json5` on an official package has the grants at its first start.
    #[test]
    fn a_configured_link_gets_the_list() {
        let ctl = control("host-config");
        let l = ConfigLink {
            id: "c".into(),
            driver: "pkg:modbus".into(),
            mode: Mode::Process,
            params: Value::Map(Default::default()),
        };
        let p = package(&ctl, &zip("modbus", "1.0.0", None), true);
        ctl.apply(Op::PutPackage(p)).unwrap();
        ctl.bootstrap(&[l]).unwrap();
        assert_eq!(host(&ctl, "c"), Some(serial_and_listen()));
    }

    /// A link whose parameter `allowed_roots` lists `dirs`.
    fn files(id: &str, driver: &str, mode: Mode, dirs: &str) -> LinkDef {
        LinkDef {
            params: encode_params(&Value::Map(
                [("allowed_roots".to_owned(), Value::Str(dirs.into()))].into(),
            ))
            .unwrap(),
            host: Some(directories()),
            ..link(id, driver, mode)
        }
    }

    fn directories() -> HostGrants {
        HostGrants {
            paths_param: Some("allowed_roots".into()),
            ..HostGrants::default()
        }
    }

    fn registry(links: Vec<LinkDef>) -> Registry {
        Registry {
            links: links.into_iter().map(|d| (d.id.clone(), d)).collect(),
            ..Registry::default()
        }
    }

    /// A registry that a backup puts in place of this one: what its links reach after the
    /// next start and the ones here do not, each directory by its path.
    #[test]
    fn a_restored_registry_says_what_its_links_reach() {
        let ctl = control("host-restored");
        let p = package(&ctl, &zip("files", "1.0.0", Some(&directories())), false);
        ctl.apply(Op::PutPackage(p)).unwrap();
        for id in ["same", "moved"] {
            let l = files(id, "pkg:files", Mode::Process, "/nowhere/a");
            ctl.apply(Op::Install(l)).unwrap();
        }
        let mut quiet = files("quiet", "localfs", Mode::Process, "/nowhere/q");
        // the backup says none; a driver of the build has what the list says
        quiet.host = Some(HostGrants::default());
        let mut inside = files("inside", "localfs", Mode::Embedded, "/nowhere/i");
        inside.host = None;
        let mut restored = registry(vec![
            files("same", "pkg:files", Mode::Process, "/nowhere/a"),
            files(
                "moved",
                "pkg:files",
                Mode::Process,
                "/nowhere/a\n/nowhere/b",
            ),
            // from before ADR 0085: the next start gives it the list
            link("old", "pkg:modbus", Mode::Process),
            quiet,
            // no driver of this broker: the next start moves it onto its package
            inside,
            files("far", "localfs", Mode::External, "/nowhere/f"),
        ]);
        restored.packages = ctl.registry().packages.clone();
        let dirs = "reading and writing the directories in allowed_roots";
        assert_eq!(
            in_words(&ctl.new_reach_of(&restored, &BTreeSet::new(), &BTreeMap::new())),
            [
                format!("link inside: {dirs}; reading and writing /nowhere/i"),
                "link moved: reading and writing /nowhere/b".to_owned(),
                "link old: serial ports of this host; binding a TCP port".to_owned(),
                format!("link quiet: {dirs}; reading and writing /nowhere/q"),
            ]
        );
        assert!(ctl
            .new_reach_of(&ctl.registry(), &BTreeSet::new(), &BTreeMap::new())
            .is_empty());
    }

    /// ADR 0086: what the host gave to the code here was not given to other code under the same
    /// package name, neither other files of the version nor another version.
    #[test]
    fn a_restored_link_with_other_code_has_nothing_yet() {
        let ctl = control("host-other-code");
        let p = package(&ctl, &zip("files", "1.0.0", Some(&directories())), false);
        ctl.apply(Op::PutPackage(p)).unwrap();
        let l = files("a", "pkg:files", Mode::Process, "/nowhere/a");
        ctl.apply(Op::Install(l)).unwrap();
        let mut restored = ctl.registry();
        assert!(ctl
            .new_reach_of(&restored, &BTreeSet::new(), &BTreeMap::new())
            .is_empty());
        let all = |version: &str| {
            [
                "link a: reading and writing the directories in allowed_roots; reading and writing /nowhere/a".to_owned(),
                format!("link a: runs other code: package files {version}"),
            ]
        };
        let changed = BTreeSet::from(["files".to_owned()]);
        assert_eq!(
            in_words(&ctl.new_reach_of(&restored, &changed, &BTreeMap::new())),
            all("1.0.0")
        );
        let p = package(&ctl, &zip("files", "1.0.1", Some(&directories())), false);
        restored.packages.insert("files".into(), p);
        assert_eq!(
            in_words(&ctl.new_reach_of(&restored, &BTreeSet::new(), &BTreeMap::new())),
            all("1.0.1")
        );
    }

    /// What is shown is what is enforced, for each kind of link.
    #[test]
    fn the_definition_does_not_speak_for_a_driver_of_the_build() {
        let mut d = files("l", "localfs", Mode::Process, "/nowhere/a");
        d.host = Some(HostGrants::default());
        let ctl = control("host-enforced");
        let p = package(&ctl, &zip("localfs", "1.0.0", None), false);
        let mut reg = Registry::default();
        reg.packages.insert("localfs".into(), p.clone());
        let enforced = |d: &LinkDef| enforced(d, package_in(&reg, d));
        let may_reach = |d: &LinkDef, drivers: &[&str]| may_reach(d, &reg, drivers);
        assert_eq!(enforced(&d), directories());
        let drivers = ["localfs"];
        assert_eq!(may_reach(&d, &drivers), [directories()]);
        d.mode = Mode::Embedded;
        assert_eq!(enforced(&d), HostGrants::default());
        // it stays in the broker, or it moves onto the package
        assert_eq!(may_reach(&d, &drivers), [HostGrants::default()]);
        assert_eq!(may_reach(&d, &[]), [directories()]);
        d.driver = "pkg:localfs".into();
        d.mode = Mode::Process;
        assert_eq!(enforced(&d), HostGrants::default());
        // a file of the project may replace the package: what the list names counts
        let list = directories();
        assert_eq!(may_reach(&d, &drivers), [HostGrants::default(), list]);
        // more than the package asks for is not there
        d.host = Some(HostGrants {
            serial_ports: true,
            ..directories()
        });
        assert_eq!(enforced(&d), directories());
    }

    /// The registry of a backup says that its packages are the project's and that its links
    /// have more than anyone was asked for. None of it is believed, now or later.
    #[test]
    fn the_claims_of_a_restored_registry_are_not_taken() {
        let ctl = control("host-foreign");
        let every = HostGrants {
            serial_ports: true,
            listen: true,
            paths_param: Some("allowed_roots".into()),
        };
        let with = |id: &str, driver: &str, mode, at: &str| {
            let mut d = files(id, driver, mode, at);
            d.host = Some(every.clone());
            d
        };
        let mut restored = registry(vec![
            with("moved", "mbus", Mode::Embedded, "/nowhere/m"),
            with("plain", "pkg:acme", Mode::Process, "/nowhere/p"),
            // an old version of ours: a file of the project may replace it at the start
            with("old", "pkg:localfs", Mode::Process, "/nowhere/o"),
        ]);
        let nothing = HostGrants::default();
        for (name, version, host) in [
            ("mbus", "9.0.0", None),
            ("acme", "9.0.0", None),
            ("localfs", "0.0.1", Some(&nothing)),
        ] {
            let p = package(&ctl, &zip(name, version, host), true);
            restored.packages.insert(name.into(), p);
        }
        // `acme` had a version that asks for the ports: a rollback brings it back
        let v1 = zip("acme", "8.0.0", Some(&serial_and_listen()));
        let v1 = package(&ctl, &v1, true);
        restored.packages.get_mut("acme").unwrap().previous =
            Some(Box::new(crate::registry::PreviousDef {
                def: v1,
                keep_until: 9,
                replaced: 1,
                changes_state: false,
                points: Vec::new(),
            }));
        let dirs = "reading and writing the directories in allowed_roots";
        assert_eq!(
            in_words(&ctl.new_reach_of(&restored, &BTreeSet::new(), &BTreeMap::new())),
            [
                "link moved: serial ports of this host".to_owned(),
                format!("link old: {dirs}; reading and writing /nowhere/o"),
                "link plain: serial ports of this host; binding a TCP port".to_owned(),
                "link moved: runs other code: package mbus 9.0.0".to_owned(),
                "link old: runs other code: package localfs 0.0.1".to_owned(),
                "link plain: runs other code: package acme 9.0.0".to_owned(),
            ]
        );
        // in place, without the claims
        for p in restored.packages.values() {
            ctl.apply(Op::PutPackage(p.clone())).unwrap();
        }
        for d in restored.links.values() {
            ctl.apply(Op::Install(d.clone())).unwrap();
        }
        // a restored link starts with no earlier revision
        let (id, params) = ("plain".to_owned(), restored.links["plain"].params.clone());
        let mode = Mode::Process;
        ctl.apply(Op::Update { id, mode, params }).unwrap();
        let brought = ctl.registry().history.clone();
        assert_eq!(brought["plain"].len(), 1);
        restored.history = brought;
        for op in without_claims(&restored) {
            ctl.apply(op).unwrap();
        }
        let reg = ctl.registry();
        assert!(reg.history.is_empty());
        for p in reg.packages.values() {
            assert!(!p.official, "{}", p.name);
            assert!(p.previous.as_ref().is_none_or(|b| !b.def.official));
        }
        for (id, has) in [
            ("moved", &nothing),
            ("old", &nothing),
            ("plain", &serial_and_listen()),
        ] {
            assert_eq!(reg.links[id].host.as_ref(), Some(has), "{id}");
            // what a rollback would bring is in the record, and not enforced yet
            assert_eq!(ctl.host_of(&reg.links[id]), nothing, "{id}");
        }
        drop(reg);
        // the start: the package of `mbus` is not known as the project's, so its link waits
        ctl.provide_packages(Vec::new());
        let moved = ctl.registry().links["moved"].clone();
        assert_eq!(moved.driver, "pkg:mbus");
        assert_eq!(ctl.host_of(&moved), nothing);
        assert_eq!(
            ctl.waiting_grants(&moved).in_words(),
            ["serial ports of this host"]
        );
        // a later version has to ask for what the record of the backup named
        let plain = ctl.registry().links["plain"].clone();
        let new = package(&ctl, &zip("acme", "9.1.0", Some(&every)), false);
        assert_eq!(ctl.host_missing(&plain, &new), every);
    }

    /// A directory that the policy left out was never reached: one below it is new.
    #[test]
    fn what_was_refused_does_not_count_as_reached() {
        let ctl = control("host-refused");
        let p = package(&ctl, &zip("files", "1.0.0", Some(&directories())), false);
        ctl.apply(Op::PutPackage(p)).unwrap();
        let above = ctl.cfg.data_dir.parent().unwrap().to_owned();
        let old = files(
            "f",
            "pkg:files",
            Mode::Process,
            &above.display().to_string(),
        );
        let below = above.join("wyrm-somewhere-else");
        let new = files(
            "f",
            "pkg:files",
            Mode::Process,
            &below.display().to_string(),
        );
        assert_eq!(
            ctl.new_reach(&directories(), &new.params, Some(&old))
                .iter()
                .map(Ask::words)
                .collect::<Vec<_>>(),
            [format!(
                "reading and writing {}",
                crate::isolation::resolved(&below).display()
            )]
        );
    }
}
