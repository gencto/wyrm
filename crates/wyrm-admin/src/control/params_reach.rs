//! What the params of a link open to the code that runs it: network entries (ADR 0012, ADR 0086)
//! and serial ports (ADR 0086). One reader for what `sys/links/<id>` shows and for what a person
//! must accept from a backup, so that no place where a runtime reads them is left out.

use wyrm_core::decode::{DecodeError, Record};

use super::*;

#[derive(Debug, Default, Clone, PartialEq)]
pub(super) struct ParamsReach {
    /// `net` of the link (a portable app) and of each connection of a WASM driver.
    pub net: Vec<String>,
    /// `<name>=<path>` pairs, and the paths entered in the connections of a driver component.
    pub serial: Vec<String>,
    /// `net` again, each entry with who gets it: `None` the link's own code, else the component of
    /// a connection.
    pub nets: BTreeSet<(Option<String>, String)>,
    /// `component` of the link, a package.
    pub own: Option<String>,
    /// `component` of each connection.
    pub code: BTreeSet<String>,
    /// The same by the name of the connection.
    pub on: BTreeMap<String, String>,
    /// The connections of a driver component whose addresses nobody here can tell
    /// ([`Typed::Unknown`]). Known ones are in `net` and `nets`: a typed address is a grant as an
    /// entry is.
    pub untold: BTreeMap<String, Value>,
    /// Those connections may name serial ports too: their package asks for some.
    pub untold_ports: bool,
}

/// The connection params of a driver component in which an address or a serial port is a grant.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct Marks {
    /// In words, each with its transport and port.
    hosts: BTreeSet<String>,
    ports: BTreeSet<String>,
    /// Why they are not known.
    unknown: Option<String>,
    /// The package asks for serial ports.
    serial: bool,
}

impl Marks {
    pub fn asks(&self) -> Vec<Ask> {
        if let Some(e) = &self.unknown {
            let ports = self.serial.then(|| Ask::PortMarksUnknown(e.clone()));
            return [Ask::MarksUnknown(e.clone())]
                .into_iter()
                .chain(ports)
                .collect();
        }
        let ask = |of: &BTreeSet<String>, ask: fn(Vec<String>) -> Ask| {
            (!of.is_empty()).then(|| ask(of.iter().cloned().collect()))
        };
        [
            ask(&self.hosts, Ask::MarkedParams),
            ask(&self.ports, Ask::MarkedPorts),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// What a person who installs the package reads.
    pub fn in_words(&self) -> Vec<String> {
        self.asks().iter().map(Ask::words).collect()
    }

    /// What is asked of the links on a version with the marks `had`.
    pub fn beyond(self, had: &Marks) -> Marks {
        // of a version that nobody can read nothing is known to be given
        let given = had.unknown.is_none();
        let new = |own: BTreeSet<String>, had: &BTreeSet<String>| {
            let mut own = own;
            own.retain(|n| !given || !had.contains(n));
            own
        };
        Marks {
            hosts: new(self.hosts, &had.hosts),
            ports: new(self.ports, &had.ports),
            ..self
        }
    }
}

impl Marks {
    /// `read`: what the component marks. `serial`: its package asks for serial ports.
    pub fn of(read: Result<Reach, LinkError>, serial: bool) -> Self {
        match read {
            Ok(all) => Marks {
                hosts: all.net.into_iter().collect(),
                ports: all.serial.into_iter().collect(),
                unknown: None,
                serial,
            },
            Err(e) => Marks {
                unknown: Some(e.message),
                serial,
                ..Marks::default()
            },
        }
    }

    /// Those of a package that is not in place, as `host` reads its component. It blocks:
    /// [`Control::marks_of`] is for a caller that must not.
    pub fn read(host: &dyn EmbeddedHost, unpacked: &packages::Unpacked) -> Self {
        let Some(bytes) = unpacked.framework_component() else {
            return Self::default();
        };
        let bytes = bytes.map_err(|e| LinkError::internal(e.to_string()));
        let read = bytes.and_then(|b| host.marked_params(&unpacked.def.name, &b));
        Self::of(read, asks_ports(unpacked))
    }
}

/// The package asks for serial ports in its manifest.
fn asks_ports(unpacked: &packages::Unpacked) -> bool {
    unpacked.app.as_ref().is_some_and(|c| c.serial() > 0)
}

impl Control {
    async fn marks(
        self: &Arc<Self>,
        name: String,
        bytes: std::io::Result<Vec<u8>>,
        serial: bool,
    ) -> Marks {
        let read = async {
            let bytes = bytes.map_err(|e| LinkError::internal(e.to_string()))?;
            self.looks(move |ctl| ctl.host.marked_params(&name, &bytes))
                .await?
        };
        Marks::of(read.await, serial)
    }

    pub(super) async fn marks_of(self: &Arc<Self>, unpacked: &packages::Unpacked) -> Marks {
        match unpacked.framework_component() {
            Some(bytes) => {
                let name = unpacked.def.name.clone();
                self.marks(name, bytes, asks_ports(unpacked)).await
            }
            None => Marks::default(),
        }
    }

    /// Those of the installed package `def`, or of a version of it that is kept.
    pub(super) async fn marks_here(self: &Arc<Self>, def: &PackageDef) -> Marks {
        if def.kind != PackageKind::Wasm {
            return Marks::default();
        }
        let dir = packages::dir(&self.packages_root(), def);
        let entry = def.entry.clone();
        let read = move |_: &Control| {
            let serial = may_ask_ports(&dir, PackageKind::Wasm);
            (packages::framework_component_in(&dir, &entry), serial)
        };
        match self.looks(read).await {
            Ok((Some(bytes), serial)) => self.marks(def.name.clone(), bytes, serial).await,
            Ok((None, _)) => Marks::default(),
            Err(e) => Marks {
                unknown: Some(e.message),
                serial: true,
                ..Marks::default()
            },
        }
    }

    /// What the links of a package are asked for when it goes from version `from` back to `to`: a
    /// text that was entered under `from` may be an address for `to`.
    pub(super) async fn marks_back(
        self: &Arc<Self>,
        from: &PackageDef,
        to: &PackageDef,
    ) -> Vec<Ask> {
        let marks = self.marks_here(to).await;
        if marks.asks().is_empty() {
            return Vec::new();
        }
        marks.beyond(&self.marks_here(from).await).asks()
    }
}

/// What a reader of params must know beside them.
#[derive(Clone, Copy)]
pub(super) struct Known<'a> {
    /// What this broker has built in.
    pub drivers: &'a [&'a str],
    /// [`EmbeddedHost::typed_addresses`] of a component in the registry that the link is from.
    pub typed: &'a dyn Fn(&str, &Value) -> Typed,
    /// Whether that component asks for serial ports; `true` when that is not known.
    pub ports: &'a dyn Fn(&str) -> bool,
}

/// Whether the package of `kind` in `dir` asks for serial ports; `true` when nobody can read it.
fn may_ask_ports(dir: &Path, kind: PackageKind) -> bool {
    packages::capabilities_in(dir, kind).map_or(true, |c| c.is_some_and(|c| c.serial() > 0))
}

/// [`Known::ports`] for the links of `reg`, whose packages are in `root`.
pub(super) fn ports_in<'a>(reg: &'a Registry, root: &'a Path) -> impl Fn(&str) -> bool + 'a {
    move |name| match reg.packages.get(name) {
        Some(p) => may_ask_ports(&packages::dir(root, p), p.kind),
        None => true,
    }
}

/// [`Known::typed`] for the links of `reg`, whose components `host` has.
pub(super) fn typed_in<'a>(
    reg: &'a Registry,
    host: &'a dyn EmbeddedHost,
) -> impl Fn(&str, &Value) -> Typed + 'a {
    move |name, connections| match reg.packages.get(name).map(|p| p.kind) {
        // its process opens what it wants
        Some(PackageKind::Process) => Typed::Nothing,
        _ => host.typed_addresses(name, connections),
    }
}

/// The driver that link `def` runs on from the next start: a link whose driver this broker
/// (`drivers`) does not have moves onto the package of that driver (ADR 0083).
fn runs_on(def: &LinkDef, drivers: &[&str]) -> String {
    match providers::package_of(drivers, &def.driver) {
        Some(p) if def.mode != Mode::External => format!("{}{p}", packages::DRIVER_PREFIX),
        _ => def.driver.clone(),
    }
}

wyrm_core::name_enum! {
    /// The drivers of the build that run components.
    enum OnComponent as "driver that runs components" {
        /// One, which the param `component` names.
        App => "app",
        /// One, as [`Self::App`].
        Driver => "driver",
        /// One in each connection.
        Wasm => "wasm",
    }
}

/// Has each connection of a link on `driver` a `net` of its own, and the link none?
pub(super) fn net_in_connections(driver: &str) -> bool {
    OnComponent::from_name(driver) == Some(OnComponent::Wasm)
}

/// The components that the `params` of a link in the broker on `driver` name.
pub fn components_in(driver: &str, params: &Value) -> BTreeSet<String> {
    let on = driver.strip_prefix(packages::DRIVER_PREFIX);
    let mut all = packages_in(driver, Mode::Embedded, params);
    all.retain(|name| on != Some(name.as_str()));
    all
}

/// Is the code of a link on `driver` the one that its param `component` names?
pub(super) fn is_one_component(driver: &str) -> bool {
    use OnComponent::{App, Driver};
    matches!(OnComponent::from_name(driver), Some(App | Driver))
}

/// The packages whose code a link on `driver` with `params` runs: the one that it is on, the one of
/// its `component`, and those of its connections. An external link's code runs elsewhere. A
/// process runs its package alone, or a driver of the build, which has no components there: only
/// the broker knows their store.
pub(super) fn packages_in(driver: &str, mode: Mode, params: &Value) -> BTreeSet<String> {
    let on = driver.strip_prefix(packages::DRIVER_PREFIX);
    let mut out: BTreeSet<String> = on.map(str::to_owned).into_iter().collect();
    match mode {
        Mode::Embedded => {}
        Mode::Process | Mode::External => return out,
    }
    // params that cannot be read start nothing
    let Ok(mut r) = Record::new(params.clone()) else {
        return out;
    };
    let mut named = |r: &mut Record| {
        let name = r.opt::<String>("component").ok().flatten();
        out.extend(name.filter(|n| !n.is_empty()));
    };
    if is_one_component(driver) {
        named(&mut r);
    } else if OnComponent::from_name(driver).is_some() || on.is_some() {
        let all = r.opt::<BTreeMap<String, Value>>("connections");
        for c in all.ok().flatten().unwrap_or_default().into_values() {
            if let Ok(mut c) = Record::new(c) {
                named(&mut c);
            }
        }
    }
    out
}

/// [`packages_in`] of the link `def`.
pub(super) fn packages_of(def: &LinkDef) -> BTreeSet<String> {
    packages_in(&def.driver, def.mode, &decode_params(&def.params))
}

impl ParamsReach {
    pub fn of(def: &LinkDef, known: Known<'_>) -> Result<Self, DecodeError> {
        let mut r = match decode_params(&def.params) {
            Value::Null => return Ok(Self::default()),
            v => Record::new(v)?,
        };
        let mut out = Self::default();
        out.add_net(None, r.opt::<String>("net")?);
        if let Some(text) = r.opt::<String>("serial")? {
            out.serial = wyrm_link_api::serial::pairs(&text)
                .map(str::to_owned)
                .collect();
        }
        out.own = r.opt::<String>("component")?;
        // the driver `wasm` (`links/wasm`), under its name or as a package
        let driver = runs_on(def, known.drivers);
        let package = driver.strip_prefix(packages::DRIVER_PREFIX);
        // a driver of the framework in a component, by its name or as a package
        let component = match driver.as_str() {
            "driver" => out.own.clone(),
            _ if def.mode == Mode::External => None,
            _ => package.map(str::to_owned),
        };
        if let Some(name) = component {
            if let Some(all) = r.present("connections") {
                match (known.typed)(&name, &all) {
                    Typed::Nothing => {}
                    Typed::Known(opened) => {
                        for e in opened.net {
                            out.add(None, &e);
                        }
                        out.serial.extend(opened.serial);
                        // what else its connections have is the driver's, not a runtime's
                        return Ok(out);
                    }
                    Typed::Unknown => {
                        let mut only = Record::of([("connections".to_owned(), all.clone())].into());
                        out.untold = only.opt("connections")?.unwrap_or_default();
                        out.untold_ports = (known.ports)(&name);
                    }
                }
                r = Record::of([("connections".to_owned(), all)].into());
            }
        }
        if driver == "wasm" || driver.starts_with(packages::DRIVER_PREFIX) {
            let all = r.opt::<BTreeMap<String, Value>>("connections")?;
            for (name, c) in all.unwrap_or_default() {
                // another driver has something else under these names
                let Ok(mut c) = Record::new(c) else {
                    continue;
                };
                let net = c.opt::<String>("net").unwrap_or_default();
                let code = c.opt::<String>("component").unwrap_or_default();
                let code = code.unwrap_or_default();
                out.add_net(Some(&code), net);
                out.on.insert(name, code.clone());
                out.code.insert(code);
            }
        }
        Ok(out)
    }

    fn add_net(&mut self, code: Option<&str>, text: Option<String>) {
        let text = text.unwrap_or_default();
        for e in wyrm_link_api::net::entries(&text) {
            self.add(code, e);
        }
    }

    fn add(&mut self, code: Option<&str>, e: &str) {
        self.nets.insert((code.map(str::to_owned), e.to_owned()));
        if !self.net.iter().any(|h| h == e) {
            self.net.push(e.to_owned());
        }
    }

    /// The components that the params name.
    pub fn components(&self) -> BTreeSet<&str> {
        let all = self.own.iter().chain(&self.code);
        all.map(String::as_str).filter(|c| !c.is_empty()).collect()
    }

    /// A component runs here that does not run in `old`; or the link's own code, or a connection
    /// that `old` has, runs a component that is not the one it runs there.
    pub fn runs_other_than(&self, old: &Self) -> bool {
        let some = |code: &&String| !code.is_empty();
        let own = self.own.as_ref().filter(some);
        let other = |(name, code): (&String, &String)| {
            !code.is_empty() && old.on.get(name).is_some_and(|o| o != code)
        };
        !self.components().is_subset(&old.components())
            || own.is_some_and(|c| old.own.as_ref() != Some(c))
            || self.on.iter().any(other)
    }

    /// Each entry of `net` in its order, with the component that gets it when that is not the
    /// link's own code.
    pub fn network_asks(&self) -> Vec<Ask> {
        let mut asks = Vec::new();
        for entry in &self.net {
            for (code, _) in self.nets.iter().filter(|(_, e)| e == entry) {
                let ask = Ask::Network {
                    entry: entry.clone(),
                    component: code.clone().filter(|c| !c.is_empty()),
                };
                if !asks.contains(&ask) {
                    asks.push(ask);
                }
            }
        }
        asks
    }

    /// What a link on `driver` runs, in words.
    pub fn code_words(&self, driver: &str) -> String {
        let parts: Vec<&str> = self.components().into_iter().collect();
        match parts.is_empty() {
            true => format!("driver {driver}"),
            false => format!("driver {driver} with {}", parts.join(", ")),
        }
    }

    /// The asks for the connections in `untold` that `had` does not hold as they are.
    pub fn untold_asks(&self, had: Option<&BTreeMap<String, Value>>) -> Vec<Ask> {
        let new = |(name, c): &(&String, &Value)| had.and_then(|h| h.get(*name)) != Some(*c);
        let new = self.untold.iter().filter(new);
        let names: Vec<String> = new.map(|(name, _)| name.clone()).collect();
        if names.is_empty() {
            return Vec::new();
        }
        let ports = self.untold_ports.then(|| Ask::UntoldPorts(names.clone()));
        [Ask::Untold(names)].into_iter().chain(ports).collect()
    }
}

/// A registry that a backup puts in place of the one here.
pub(super) struct Replaced<'a> {
    pub restored: &'a Registry,
    pub here: &'a Registry,
    /// Packages whose files the backup replaces.
    pub changed: &'a BTreeSet<String>,
    /// What this broker has built in.
    pub drivers: &'a [&'a str],
    pub host: &'a dyn EmbeddedHost,
    /// The packages here.
    pub root: &'a Path,
    /// Whether a package whose files the backup brings asks for serial ports.
    pub with_ports: &'a BTreeMap<String, bool>,
}

impl<'a> Replaced<'a> {
    /// What the params of link `def` of the backup open. The component here tells it of its own
    /// links only: one that the backup brings may mark other params.
    fn reach_there(&self, def: &LinkDef) -> Result<ParamsReach, DecodeError> {
        let typed = |name: &str, connections: &Value| {
            let kind = self.restored.packages.get(name).map(|p| p.kind);
            match kind != Some(PackageKind::Process) && !self.same_package(name) {
                true => Typed::Unknown,
                false => typed_in(self.restored, self.host)(name, connections),
            }
        };
        let ports = |name: &str| match self.same_package(name) {
            true => ports_in(self.here, self.root)(name),
            // unknown when its files are not in the backup
            false => self.with_ports.get(name).copied().unwrap_or(true),
        };
        let known = Known {
            drivers: self.drivers,
            typed: &typed,
            ports: &ports,
        };
        ParamsReach::of(def, known)
    }

    fn reach_here(&self, def: &LinkDef) -> Result<ParamsReach, DecodeError> {
        let known = Known {
            drivers: self.drivers,
            typed: &typed_in(self.here, self.host),
            ports: &ports_in(self.here, self.root),
        };
        ParamsReach::of(def, known)
    }

    /// The links after the restore: those of the backup, and those of `wyrmd.json5`, which stay
    /// when the backup does not have them and run its packages.
    pub fn links(&self) -> impl Iterator<Item = &'a LinkDef> + use<'a> {
        let (restored, here) = (self.restored, self.here);
        let kept = here
            .links
            .values()
            .filter(|d| d.origin == Origin::Config && !restored.links.contains_key(&d.id));
        restored.links.values().chain(kept)
    }

    /// Package `name` of the backup is the code that runs here: the same record and files.
    fn same_package(&self, name: &str) -> bool {
        let of = |r: &Registry| {
            r.packages
                .get(name)
                .map(|p| (p.version.clone(), p.kind, p.entry.clone(), p.args.clone()))
        };
        !self.changed.contains(name) && of(self.restored) == of(self.here)
    }

    /// The link here whose rights link `def` of the backup may count as accepted: the same id,
    /// driver and code. What another code was given, this one was not.
    pub fn held(&self, def: &LinkDef) -> Option<&'a LinkDef> {
        let old = self.here.links.get(&def.id)?;
        let driver = runs_on(def, self.drivers);
        let same = driver
            .strip_prefix(packages::DRIVER_PREFIX)
            .is_none_or(|p| self.same_package(p));
        (runs_on(old, self.drivers) == driver && same).then_some(old)
    }

    /// `package <name> <version>` as the backup has it.
    fn package_words(&self, name: &str) -> String {
        match self.restored.packages.get(name) {
            Some(p) => format!("package {name} {}", p.version),
            None => format!("package {name}, which the backup does not have"),
        }
    }

    /// The code that link `def` with `reach` runs and the link here does not, in words. Its
    /// packages go into `named`.
    fn other_code(
        &self,
        def: &LinkDef,
        reach: &ParamsReach,
        named: &mut BTreeSet<String>,
    ) -> Option<String> {
        // its code runs elsewhere
        if def.mode == Mode::External {
            return None;
        }
        let driver = runs_on(def, self.drivers);
        let package = driver.strip_prefix(packages::DRIVER_PREFIX);
        let all: BTreeSet<&str> = package
            .into_iter()
            .chain(reach.own.as_deref())
            .chain(reach.code.iter().map(String::as_str))
            .collect();
        let other: Vec<&str> = all.into_iter().filter(|p| !self.same_package(p)).collect();
        if !other.is_empty() {
            named.extend(other.iter().map(|p| (*p).to_owned()));
            let words: Vec<String> = other.iter().map(|p| self.package_words(p)).collect();
            return Some(words.join(", "));
        }
        let old = self.here.links.get(&def.id)?;
        let same = old.mode != Mode::External
            && runs_on(old, self.drivers) == driver
            && self
                .reach_here(old)
                .is_ok_and(|o| o.own == reach.own && o.code == reach.code);
        (!same).then(|| reach.code_words(&driver))
    }

    /// What the links of the backup may do that the links here with the same id may not:
    /// other code, grants, network entries, serial ports. The backup says it itself, so a
    /// person must see it. What a link has here was given to the code it runs here: another
    /// package, or one with other files, has none of it. A network entry was given to one
    /// component, a grant and a serial port to all code of the link.
    ///
    /// It reads the params in the registry. The connections that a driver keeps in the link's
    /// own directory are not seen ([`DATA_ASK`]).
    pub fn opened(&self) -> Asks {
        let mut asks = Asks::default();
        let mut named = BTreeSet::new();
        for def in self.links() {
            self.opened_by(def, &mut named, &mut asks);
        }
        // code that only a stored connection may run
        for name in self.here.packages.keys() {
            let comes = self.restored.packages.contains_key(name);
            if comes && !named.contains(name) && !self.same_package(name) {
                asks.each(&Owner::Nobody, [Ask::OtherCode(self.package_words(name))]);
            }
        }
        asks
    }

    fn opened_by(&self, def: &LinkDef, named: &mut BTreeSet<String>, asks: &mut Asks) {
        let of = Owner::Link(def.id.clone());
        let new = self.reach_there(def);
        let old = self.held(def);
        let old_reach = old.and_then(|l| self.reach_here(l).ok());
        let known = new.as_ref().ok().cloned().unwrap_or_default();
        if let Some(what) = self.other_code(def, &known, named) {
            asks.each(&of, [Ask::OtherCode(what)]);
        }
        // params that cannot be read do not say whose code it is
        let same_code = match (&new, &old_reach) {
            (Ok(n), Some(o)) => {
                n.own == o.own
                    && n.code == o.code
                    && n.own.iter().chain(&n.code).all(|c| self.same_package(c))
            }
            _ => false,
        };
        let had = |g: &crate::registry::LinkGrant| {
            same_code
                && old.is_some_and(|l| {
                    l.grants
                        .iter()
                        .any(|h| h.path == g.path && h.perm >= g.perm)
                })
        };
        let more = def.grants.iter().filter(|g| !had(g));
        asks.each(&of, more.cloned().map(Ask::Grant));
        let new = match new {
            Ok(r) => r,
            Err(e) => {
                asks.each(&of, [Ask::Unreadable(e)]);
                return;
            }
        };
        let had = old_reach.unwrap_or_default();
        for (code, e) in &new.nets {
            let own = new.own.as_deref();
            let same = match code {
                Some(c) => self.same_package(c),
                None => new.own == had.own && own.is_none_or(|c| self.same_package(c)),
            };
            if same && had.nets.contains(&(code.clone(), e.clone())) {
                continue;
            }
            let ask = Ask::Network {
                entry: e.clone(),
                component: code.clone(),
            };
            asks.each(&of, [ask]);
        }
        // the same connections of the same code open what they opened
        let held = same_code.then_some(&had.untold);
        asks.each(&of, new.untold_asks(held));
        let ports = new.serial.iter();
        let more = ports.filter(|e| !(same_code && had.serial.contains(e)));
        asks.each(&of, more.cloned().map(Ask::Serial));
    }
}

/// The ask for the files of a link that a restore brings: a driver keeps its connections there,
/// sealed, with their addresses, and loads them in place of those in the params.
pub(super) const DATA_ASK: &str =
    "its stored data comes back, with the connections kept in it, which are not listed here";

#[cfg(test)]
mod tests {
    use super::*;

    fn opened_by(restored: &Registry, here: &Registry, changed: &BTreeSet<String>) -> Vec<String> {
        let all = Replaced {
            restored,
            here,
            changed,
            drivers: &["app", "wasm"],
            host: &Snmp,
            root: Path::new("/none"),
            with_ports: &BTreeMap::new(),
        };
        restore_broker::in_words(&all.opened())
    }

    /// Its component `snmp` is loaded, and `host` and `port` of a connection are an address; it has
    /// a component `cold`, which is not loaded.
    struct Snmp;

    impl EmbeddedHost for Snmp {
        fn drivers(&self) -> Vec<&'static str> {
            vec!["driver"]
        }
        fn validate(&self, _: &str, _: &Value) -> Result<(), LinkError> {
            Ok(())
        }
        fn start(
            &self,
            _: Session,
            _: LinkConfig,
            _: String,
            _: Value,
        ) -> BoxFut<'static, Result<Box<dyn RunningLink>, LinkError>> {
            Box::pin(async { Err(LinkError::internal("not here")) })
        }
        fn typed_addresses(&self, name: &str, connections: &Value) -> Typed {
            let Value::Map(all) = connections else {
                return Typed::Nothing;
            };
            let host = |c: &Value| match c {
                Value::Map(c) => match c.get("host") {
                    Some(Value::Str(h)) => Some(format!("udp:{h}:161")),
                    _ => None,
                },
                _ => None,
            };
            match name {
                "snmp" => Typed::Known(Reach {
                    net: all.values().filter_map(host).collect(),
                    ..Reach::default()
                }),
                "cold" => Typed::Unknown,
                _ => Typed::Nothing,
            }
        }
    }

    fn of(def: &LinkDef, drivers: &[&str]) -> Result<ParamsReach, DecodeError> {
        let typed = |name: &str, c: &Value| Snmp.typed_addresses(name, c);
        let known = Known {
            drivers,
            typed: &typed,
            ports: &|_| false,
        };
        ParamsReach::of(def, known)
    }

    fn def(driver: &str, params: Value) -> LinkDef {
        LinkDef {
            id: "a".into(),
            driver: driver.into(),
            mode: Mode::Embedded,
            params: encode_params(&params).unwrap(),
            token_hash: String::new(),
            rev: 1,
            origin: Origin::Runtime,
            created: 0,
            display: None,
            granted: None,
            log_level: None,
            host: None,
            grants: Vec::new(),
        }
    }

    fn map(pairs: &[(&str, Value)]) -> Value {
        Value::Map(
            pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    }

    /// Security review of PR 301: a network list is read wherever a runtime reads one.
    #[test]
    fn every_network_list_is_read() {
        let conn = |net: &str| map(&[("component", "c".into()), ("net", net.into())]);
        let params = map(&[
            ("net", "10.0.0.1:1, 10.0.0.2:2".into()),
            ("serial", "bus=/dev/ttyUSB0, m=/dev/ttyUSB1".into()),
            (
                "connections",
                map(&[
                    ("x", conn("10.0.0.3:3 10.0.0.1:1")),
                    ("y", conn("[fd00::]/64:4")),
                    ("z", map(&[("net", Value::UInt(5))])),
                ]),
            ),
        ]);
        for driver in ["wasm", "pkg:demo"] {
            let r = of(&def(driver, params.clone()), &[]).unwrap();
            // as the runtime splits it: spaces and commas
            assert_eq!(
                r.net,
                ["10.0.0.1:1", "10.0.0.2:2", "10.0.0.3:3", "[fd00::]/64:4"]
            );
            assert_eq!(r.serial, ["bus=/dev/ttyUSB0", "m=/dev/ttyUSB1"]);
            // a connection that names none has none
            assert_eq!(r.code, BTreeSet::from([String::new(), "c".to_owned()]));
        }
        let none = of(&def("wasm", Value::Null), &[]).unwrap();
        assert_eq!(none, ParamsReach::default());
        for bad in [
            map(&[("net", Value::UInt(1))]),
            map(&[("serial", Value::UInt(1))]),
            Value::UInt(1),
        ] {
            assert!(of(&def("wasm", bad), &[]).is_err());
        }
    }

    /// ADR 0086: a driver of the framework has the lists of an app, and its code is the
    /// component it names; what its connections have is not a runtime's.
    #[test]
    fn a_framework_driver_opens_what_its_link_says() {
        let conn = map(&[("host", "10.0.0.9".into()), ("devices", map(&[]))]);
        let params = map(&[
            ("component", "snmp".into()),
            ("net", "udp:10.0.0.0/8:161".into()),
            ("serial", "bus=/dev/ttyUSB0".into()),
            ("connections", map(&[("c", conn)])),
        ]);
        // under its name, and as the package that an install makes the link on
        for driver in ["driver", "pkg:snmp"] {
            let r = of(&def(driver, params.clone()), &["driver"]).unwrap();
            assert_eq!(
                r.net,
                ["udp:10.0.0.0/8:161", "udp:10.0.0.9:161"],
                "{driver}"
            );
            assert_eq!(r.serial, ["bus=/dev/ttyUSB0"], "{driver}");
            assert_eq!(r.own.as_deref(), Some("snmp"), "{driver}");
            // no connection of it runs code of its own
            assert!(r.code.iter().all(String::is_empty), "{driver}");
        }
    }

    /// Security: an address that a person typed into a connection is a grant, so a restore that
    /// changes nothing but it asks, with the address where the component is loaded, and with the
    /// name of the connection where nobody can tell which param is one.
    #[test]
    fn a_restore_that_changes_only_a_host_asks() {
        let none = BTreeSet::new();
        for (driver, own) in [("driver", true), ("pkg:", false)] {
            let reg = |package_: &str, host: &str| {
                let conn = |h: &str| map(&[("host", h.into())]);
                let conns = map(&[("a", conn("10.0.0.1")), ("b", conn(host))]);
                let mut params = vec![("connections", conns)];
                let mut name = format!("{driver}{package_}");
                if own {
                    params.push(("component", package_.into()));
                    name = driver.into();
                }
                let mut r = Registry::default();
                r.links.insert("a".into(), def(&name, map(&params)));
                r.packages
                    .insert(package_.into(), package(package_, "1.0.0"));
                r
            };
            for (name, asks) in [
                ("snmp", &["link a: network udp:10.0.0.3:161"][..]),
                (
                    "cold",
                    &[
                        "link a: network: the addresses that its connections name, which are not \
                         listed here: b",
                        // its manifest is not here to say that it has no serial port
                        "link a: serial ports: those that its connections name, which are not \
                         listed here: b",
                    ],
                ),
            ] {
                let here = reg(name, "10.0.0.2");
                assert!(opened_by(&here, &here, &none).is_empty(), "{driver}{name}");
                let there = reg(name, "10.0.0.3");
                assert_eq!(opened_by(&there, &here, &none), asks, "{driver}{name}");
            }
            // other code: it may mark another param, so all are named
            let here = reg("snmp", "10.0.0.2");
            let asks = opened_by(&here, &here, &BTreeSet::from(["snmp".to_owned()]));
            assert!(asks[0].contains("runs other code"), "{asks:?}");
            assert!(asks[1].ends_with("not listed here: a, b"), "{asks:?}");
        }
    }

    fn package(name: &str, version: &str) -> PackageDef {
        PackageDef {
            name: name.into(),
            version: version.into(),
            kind: PackageKind::Wasm,
            entry: "p.wasm".into(),
            args: Vec::new(),
            sha256: String::new(),
            source: "zip".into(),
            description: String::new(),
            installed: 1,
            requester: Vec::new(),
            state: 1,
            previous: None,
            last_update: None,
            host: Default::default(),
            official: false,
        }
    }

    /// Review of PR 301: other code is shown also for a link without any right, for a link of
    /// `wyrmd.json5` that the backup does not have, and for a package that no params name.
    #[test]
    fn other_code_is_shown_without_any_right() {
        let none = BTreeSet::new();
        let reg = |driver: &str, version: &str| {
            let mut r = Registry::default();
            r.links.insert("a".into(), def(driver, Value::Null));
            r.packages.insert("p".into(), package("p", version));
            r
        };
        let here = reg("pkg:p", "1.0.0");
        assert!(opened_by(&here, &here, &none).is_empty());
        let mut there = reg("pkg:p", "2.0.0");
        let said = ["link a: runs other code: package p 2.0.0"];
        assert_eq!(opened_by(&there, &here, &none), said);
        assert_eq!(
            opened_by(&reg("app", "1.0.0"), &here, &none),
            ["link a: runs other code: driver app"]
        );
        // the backup does not have the link: one of the configuration stays
        there.links.clear();
        let mut config = here.clone();
        config.links.get_mut("a").unwrap().origin = Origin::Config;
        assert_eq!(opened_by(&there, &config, &none), said);
        // nothing in the registry says who runs it
        assert_eq!(
            opened_by(&there, &here, &none),
            ["other code: package p 2.0.0"]
        );
    }

    /// An update asks for the marks that the old version had not, and for all when nobody can
    /// read the old one.
    #[test]
    fn new_marks_are_asked() {
        let marks = |names: &[&str]| Marks {
            hosts: names.iter().map(|n| (*n).to_owned()).collect(),
            ..Marks::default()
        };
        let unread = || Marks {
            unknown: Some("no file".into()),
            ..Marks::default()
        };
        let old = marks(&["host"]);
        assert_eq!(marks(&["host"]).beyond(&old).asks(), []);
        let asked = marks(&["host", "proxy"]).beyond(&old).in_words().concat();
        assert!(
            asked.contains("proxy") && !asked.contains("host"),
            "{asked}"
        );
        assert!(marks(&["host"]).beyond(&unread()).in_words().len() == 1);
        // a new version that cannot be read is said so
        assert!(unread()
            .beyond(&old)
            .in_words()
            .concat()
            .contains("no file"));
        // a serial port is asked for by itself, also under the name of an address
        let ports = |names: &[&str]| Marks {
            ports: names.iter().map(|n| (*n).to_owned()).collect(),
            serial: true,
            ..Marks::default()
        };
        assert_eq!(ports(&["port"]).beyond(&ports(&["port"])).asks(), []);
        assert_eq!(
            ports(&["host"]).beyond(&old).asks(),
            [Ask::MarkedPorts(vec!["host".into()])]
        );
    }

    /// Review of PR 301: a link that waits for the package of its driver runs that package from
    /// the next start, and is judged by it.
    #[test]
    fn a_link_that_moves_onto_its_package_is_judged_by_it() {
        let reg = |version: &str| {
            let conn = map(&[
                ("component", "modbus".into()),
                ("net", "10.0.0.1:502".into()),
            ]);
            let mut d = def(
                "modbus",
                map(&[
                    ("serial", "bus=/dev/ttyUSB0".into()),
                    ("connections", map(&[("x", conn)])),
                ]),
            );
            d.grants = vec![crate::registry::LinkGrant::new(
                "wy/{site}/downstream/plc",
                Perm::Write,
            )];
            let mut r = Registry::default();
            r.links.insert("a".into(), d);
            r.packages
                .insert("modbus".into(), package("modbus", version));
            r
        };
        let (here, there) = (reg("1.0.0"), reg("2.0.0"));
        let opened = |restored, drivers| {
            let all = Replaced {
                restored,
                here: &here,
                changed: &BTreeSet::new(),
                drivers,
                host: &Snmp,
                root: Path::new("/none"),
                with_ports: &BTreeMap::new(),
            };
            restore_broker::in_words(&all.opened())
        };
        assert!(opened(&here, &[]).is_empty());
        assert_eq!(
            opened(&there, &[]),
            [
                "link a: runs other code: package modbus 2.0.0",
                "link a: write on wy/{site}/downstream/plc",
                "link a: network 10.0.0.1:502 for component modbus",
                // another component than the one here: nobody knows what its params mean
                "link a: network: the addresses that its connections name, which are not listed \
                 here: x",
                "link a: serial ports: those that its connections name, which are not listed \
                 here: x",
                "link a: serial port bus=/dev/ttyUSB0",
            ]
        );
        // built in here: no link runs that package
        assert_eq!(
            opened(&there, &["modbus"]),
            ["other code: package modbus 2.0.0"]
        );
    }

    /// Review of PR 301: what a link has here was given to the code it runs here.
    #[test]
    fn other_code_under_the_same_id_shows_all() {
        let reg = |driver: &str, component: &str, version: &str| {
            let mut d = def(
                driver,
                map(&[
                    ("component", component.into()),
                    ("net", "udp:bind:47808".into()),
                    ("serial", "bus=/dev/ttyUSB0".into()),
                ]),
            );
            d.grants = vec![crate::registry::LinkGrant::new(
                "wy/{site}/downstream/plc",
                Perm::Write,
            )];
            let mut r = Registry::default();
            r.links.insert("a".into(), d);
            r.packages.insert("p".into(), package("p", version));
            r
        };
        let all = [
            "link a: write on wy/{site}/downstream/plc",
            "link a: network udp:bind:47808",
            "link a: serial port bus=/dev/ttyUSB0",
        ];
        let none = BTreeSet::new();
        for driver in ["pkg:p", "app"] {
            let here = reg(driver, "p", "1.0.0");
            assert!(opened_by(&here, &here, &none).is_empty(), "{driver}");
            // the files of the package are others, though the registry of the backup says the same
            let files = BTreeSet::from(["p".to_owned()]);
            let shown = |restored: &Registry, changed| {
                let mut asks = opened_by(restored, &here, changed);
                let first = asks.remove(0);
                assert!(first.starts_with("link a: runs other code: "), "{first}");
                asks
            };
            assert_eq!(shown(&here, &files), all, "{driver}");
            for other in [
                reg(driver, "q", "1.0.0"),
                reg(driver, "p", "2.0.0"),
                reg("pkg:q", "p", "1.0.0"),
            ] {
                assert_eq!(shown(&other, &none), all, "{driver}");
            }
        }
    }

    /// Security review of PR 301: a network entry belongs to the component of its connection.
    #[test]
    fn a_network_moved_to_another_component_is_shown() {
        let reg = |x: &str, y: &str| {
            let conn = |c: &str, net: &str| map(&[("component", c.into()), ("net", net.into())]);
            let conns = map(&[("x", conn("p", x)), ("y", conn("q", y))]);
            let mut r = Registry::default();
            r.links
                .insert("a".into(), def("wasm", map(&[("connections", conns)])));
            r
        };
        let here = reg("10.0.0.1:1", "10.0.0.2:2");
        let none = BTreeSet::new();
        assert!(opened_by(&here, &here, &none).is_empty());
        assert_eq!(
            opened_by(&reg("10.0.0.2:2", "10.0.0.1:1"), &here, &none),
            [
                "link a: network 10.0.0.2:2 for component p",
                "link a: network 10.0.0.1:1 for component q",
            ]
        );
        // other files of one component: its entry only
        assert_eq!(
            opened_by(&here, &here, &BTreeSet::from(["q".to_owned()])),
            [
                "link a: runs other code: package q, which the backup does not have",
                "link a: network 10.0.0.2:2 for component q",
            ]
        );
    }
}
