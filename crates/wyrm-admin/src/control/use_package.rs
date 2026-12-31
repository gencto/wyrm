//! `sys/links/<id> ▸ use_package` (ADR 0086): a link goes from one form of its driver to the
//! other, the process package or the component, and back. Its id, tree, data, secrets and grants
//! stay. Only the forms that the official manifest names for one link are one driver.

use super::*;
use wyrm_core::decode::Record;
use wyrm_link_sdk::package::Capabilities;

wyrm_core::name_enum! {
    /// The params of a runtime beside the link's own: of a component, and but for `component` of
    /// the process of a portable app.
    enum OfComponent as "param of a component" without codec {
        Component => "component",
        Net => "net",
        MemoryMb => "memory_mb",
        CallMs => "call_ms",
        Serial => "serial",
    }
}

/// The packages that a link on `driver` can go onto; none when the driver has one form only.
pub(super) fn forms_of(driver: &str) -> Vec<String> {
    let all = crate::official::embedded();
    let link = match driver.strip_prefix(packages::DRIVER_PREFIX) {
        Some(p) => all.by_package(p).map(|(l, _)| l),
        None => all.by_driver(driver),
    };
    let Some(l) = link else {
        return Vec::new();
    };
    match (&l.forms.process, &l.forms.wasm) {
        (Some(p), Some(w)) => vec![p.clone(), w.clone()],
        _ => Vec::new(),
    }
}

impl Control {
    fn package_is_in_config(&self, id: &str) -> bool {
        let named = self.package_in_config.lock();
        named.unwrap_or_else(|p| p.into_inner()).contains(id)
    }
}

/// What the link gets with the package, beyond what it has.
pub(super) struct More {
    grants: Vec<crate::registry::LinkGrant>,
    net: Vec<String>,
    host: HostGrants,
    /// Its params on the package; `None`: they stay.
    params: Option<Value>,
}

/// The move of a link, with all it holds. It runs in a task of its own: who asked may stop waiting
/// while the link stops, which takes as long as a start that is under way.
struct Move {
    admin: Admin,
    def: LinkDef,
    package: PackageDef,
    more: More,
    accepted: Accepted,
    /// What the person has to know of the link on its new package.
    note: Option<String>,
    sub: String,
    _claims: Held,
}

/// The router stays, and nothing else stops, starts or edits the link, or updates one of its
/// packages.
struct Held {
    _router: claims::LongStep,
    _link: claims::LinkClaim,
    _packages: Vec<claims::PackageClaim>,
}

impl Held {
    /// For the move of link `id` to `package`.
    fn of(ctl: &Arc<Control>, id: &str, package: &str) -> Result<Self, LinkError> {
        let router = ctl.busy()?;
        let link = ctl.claim_link(id)?;
        // read after the claim: from here on nothing else changes it
        let def = ctl.registry().links.get(id).cloned();
        let mut packages = def.map_or_else(BTreeSet::new, |d| params_reach::packages_of(&d));
        packages.insert(package.to_owned());
        let packages = ctl.claim_packages(&packages)?;
        Ok(Self {
            _router: router,
            _link: link,
            _packages: packages,
        })
    }
}

impl Move {
    async fn run(self) -> wyrm_link_sdk::Result<Option<Value>> {
        let (admin, id, sub) = (&self.admin, self.def.id.as_str(), self.sub.as_str());
        // the other form opens the same data directory
        admin.stop_link(id, sub).await?;
        // an edit that was under way when the link was claimed is not lost
        let moved = match admin.def(id)? == self.def {
            true => admin.put_on(&self.def, &self.package, self.more, &self.accepted, sub),
            false => Err(LinkError::new(
                Status::Busy,
                format!("link {id} was changed meanwhile; try again"),
            )),
        };
        // the trust lists and the ACL know a process link by its certificate
        if moved.is_ok() {
            admin.ctl.schedule_reload(Rebuild::Links, id);
        }
        // On what it is on now, also after a refusal. It stops once more: a start that was under
        // way when the link was claimed may have brought up what it was on.
        let started = admin.restart_link(id, sub).await;
        moved?;
        let mut said = format!("link {id} runs from package {}", self.package.name);
        if let Some(n) = &self.note {
            said.push_str(&format!("; {n}"));
        }
        if let Err(e) = started {
            said.push_str(&format!("; it did not start: {}", e.message));
        }
        if let Err(e) = declare_link(&admin.ctx, &admin.def(id)?).await {
            // the rebuild shows it
            debug!(link = %id, "values after use_package: {e}");
        }
        Ok(Some(Value::Map(BTreeMap::from([
            ("success".to_owned(), Value::Bool(true)),
            ("message".to_owned(), Value::Str(said)),
        ]))))
    }
}

impl Admin {
    pub(super) async fn use_package(
        &self,
        id: &str,
        a: UsePackage,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
        let claims = Held::of(&self.ctl, id, &a.package)?;
        let def = self.def(id)?;
        let refused = LinkError::invalid_parameter;
        if def.mode == Mode::External {
            return Err(refused("an external link runs on its own host".into()));
        }
        if !forms_of(&def.driver).contains(&a.package) {
            return Err(refused(format!(
                "package {} is no other form of {}",
                a.package, def.driver
            )));
        }
        let driver = format!("{}{}", packages::DRIVER_PREFIX, a.package);
        if def.driver == driver {
            return Err(refused(format!("the link is on package {}", a.package)));
        }
        // the file names the package, and a start would take it back
        if self.ctl.package_is_in_config(id) {
            return Err(LinkError::not_supported(
                "wyrmd.json5 names the package of this link; change it there",
            ));
        }
        let packages = self.ctl.registry().packages;
        let package = packages.get(&a.package).cloned().ok_or_else(|| {
            LinkError::not_found(format!("package {} is not installed", a.package))
        })?;
        let dir = packages::dir(&self.ctl.packages_root(), &package);
        let caps = packages::capabilities_in(&dir, package.kind)
            .map_err(|e| LinkError::internal(format!("package {}: {e}", package.name)))?;
        let keeps_net = caps.is_some();
        let more = self.more_with(&def, &package, caps.as_ref())?;
        let on = def.driver.strip_prefix(packages::DRIVER_PREFIX);
        let on = on.and_then(|p| packages.get(p));
        let marks = self.ctl.marks_here(&package).await;
        let links = std::slice::from_ref(&def);
        let mut asks = self
            .ctl
            .asks_of_change(links, on, &package, caps.as_ref(), marks)
            .await?;
        if on.is_some_and(|p| p.kind == PackageKind::Wasm) && package.kind == PackageKind::Process {
            let network = Ask::HostNetwork {
                net_list: keeps_net,
            };
            asks.each(&Owner::Link(def.id.clone()), [network]);
        }
        let accepted = asks
            .answer(Owner::Link(def.id.clone()), a.accept)
            .map_err(|asks| {
                refused(format!(
                "package {} asks for: {}. The link stays as it is: read it, then ask again with \
                 Accept Requested Rights",
                a.package,
                asks.words().join("; ")
            ))
            })?;
        if self.ctl.cfg.link_endpoint.is_none() && package.kind == PackageKind::Process {
            return Err(LinkError::not_supported(
                "process mode needs a tls/ listener",
            ));
        }
        let params = more.params.clone();
        let params = params.unwrap_or_else(|| decode_params(&def.params));
        let note = caps
            .as_ref()
            .and_then(|c| packages::peers_note(c, &net_of(&params)));
        let work = Move {
            admin: self.worker(),
            def,
            package,
            more,
            accepted,
            note,
            sub: sub.to_owned(),
            _claims: claims,
        };
        to_the_end(work.run()).await
    }

    /// What `def` gets with `package`, whose code reads the params of `caps`.
    pub(super) fn more_with(
        &self,
        def: &LinkDef,
        package: &PackageDef,
        caps: Option<&Capabilities>,
    ) -> Result<More, LinkError> {
        let (grants, net) = updates::missing_rights(def, package, caps);
        let host = self.ctl.host_missing(def, package);
        let params = match def.origin {
            // the file has them
            Origin::Config => None,
            Origin::Runtime => Some(params_on(&decode_params(&def.params), caps, &net)),
        };
        if def.origin == Origin::Config && !net.is_empty() {
            return Err(LinkError::not_supported(format!(
                "add net {} to the link in wyrmd.json5 first",
                net.join(",")
            )));
        }
        Ok(More {
            grants,
            net,
            host,
            params,
        })
    }

    /// The grants first: when the package is refused after them the link stays on what it is on, and
    /// the same request does the rest.
    pub(super) fn put_on(
        &self,
        def: &LinkDef,
        package: &PackageDef,
        more: More,
        accepted: &Accepted,
        sub: &str,
    ) -> Result<(), LinkError> {
        let of = Owner::Link(def.id.clone());
        accepted.check(&of);
        accepted.covers(&of, &updates::as_asks(&more.grants, &more.net, &more.host))?;
        let params = more.params.as_ref().map(encode_params).transpose()?;
        for g in more.grants {
            if self.set_grant(&def.id, &g.path, g.perm, sub)? {
                self.ctl.schedule_reload(Rebuild::Grants, &def.id);
            }
        }
        let mode = package.kind.mode();
        self.ctl
            .set_package(def, &package.name, mode, more.host, params, sub)
    }
}

/// The list `net` in the params of a link; empty: it has none.
fn net_of(params: &Value) -> String {
    let mut all = Record::of([("params".to_owned(), params.clone())].into());
    let read = all.opt::<BTreeMap<String, Value>>("params");
    let m = read.ok().flatten().unwrap_or_default();
    let mut m = Record::of(m);
    let net = m.opt::<String>(OfComponent::Net.name());
    net.ok().flatten().unwrap_or_default()
}

/// The `params` of a link on a component or a portable app with `caps` (`None`: on the process of a
/// driver, which reads none of them). It gets `net` beside the entries it has, and of the bounds
/// those it does not have.
fn params_on(params: &Value, caps: Option<&Capabilities>, net: &[String]) -> Value {
    let mut all = Record::of([("params".to_owned(), params.clone())].into());
    let read = all.opt::<BTreeMap<String, Value>>("params");
    let mut m = read.ok().flatten().unwrap_or_default();
    let had = Record::of(m.clone()).opt::<String>(OfComponent::Net.name());
    let Some(caps) = caps else {
        m.retain(|k, _| OfComponent::from_name(k).is_none());
        return Value::Map(m);
    };
    // the package says it
    m.remove(OfComponent::Component.name());
    let mut all: Vec<String> = had
        .ok()
        .flatten()
        .filter(|s| !s.is_empty())
        .into_iter()
        .collect();
    all.extend(net.iter().cloned());
    m.insert(
        OfComponent::Net.name().to_owned(),
        Value::Str(all.join(",")),
    );
    for (k, v) in [
        (OfComponent::MemoryMb, Value::UInt(caps.memory_mb().into())),
        (OfComponent::CallMs, Value::UInt(caps.call_ms().into())),
    ] {
        m.entry(k.name().to_owned()).or_insert(v);
    }
    if caps.serial() > 0 {
        let serial = OfComponent::Serial.name().to_owned();
        m.entry(serial).or_insert_with(|| "".into());
    }
    Value::Map(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_forms_of_one_driver() {
        for driver in ["snmp", "pkg:snmp", "pkg:snmp-wasm"] {
            assert_eq!(forms_of(driver), ["snmp", "snmp-wasm"], "{driver}");
        }
        for driver in ["mbus", "pkg:mbus", "pkg:mbus-wasm"] {
            assert_eq!(forms_of(driver), ["mbus", "mbus-wasm"], "{driver}");
        }
        for driver in ["bacnet", "pkg:bacnet", "pkg:bacnet-wasm"] {
            assert_eq!(forms_of(driver), ["bacnet", "bacnet-wasm"], "{driver}");
        }
        for driver in ["s7", "pkg:s7", "pkg:s7-wasm"] {
            assert_eq!(forms_of(driver), ["s7", "s7-wasm"], "{driver}");
        }
        for driver in ["modbus", "pkg:modbus", "pkg:modbus-wasm"] {
            assert_eq!(forms_of(driver), ["modbus", "modbus-wasm"], "{driver}");
        }
        // one form, and none
        for driver in ["mqtt", "pkg:mqtt", "pkg:mine", "mine"] {
            assert!(forms_of(driver).is_empty(), "{driver}");
        }
    }

    #[test]
    fn the_process_of_a_driver_keeps_no_param_of_the_component() {
        let tree = Value::Map([("c".to_owned(), Value::Null)].into());
        let own = Value::Map([("connections".to_owned(), tree)].into());
        let caps = Capabilities::default();
        let on = params_on(&own, Some(&caps), &["udp:10.0.0.0/8:161".to_owned()]);
        let Value::Map(m) = &on else { panic!("{on:?}") };
        assert_eq!(m["net"], Value::from("udp:10.0.0.0/8:161"));
        assert_eq!(m["call_ms"], Value::UInt(caps.call_ms().into()));
        // what it had stays beside what it gets
        let more = params_on(&on, Some(&caps), &["udp:192.0.2.1:161".to_owned()]);
        let Value::Map(m) = &more else {
            panic!("{more:?}")
        };
        assert_eq!(
            m["net"],
            Value::from("udp:10.0.0.0/8:161,udp:192.0.2.1:161")
        );
        assert_eq!(params_on(&more, None, &[]), own);
        // the list of its serial ports is there to be filled, and stays when it is
        assert!(!m.contains_key("serial"));
        let caps = Capabilities {
            serial: Some(1),
            ..caps
        };
        let on = params_on(&own, Some(&caps), &[]);
        let Value::Map(mut m) = on.clone() else {
            panic!("{on:?}")
        };
        assert_eq!(m["serial"], Value::from(""));
        assert_eq!(params_on(&on, None, &[]), own);
        m.insert("serial".into(), "bus=/dev/ttyUSB0".into());
        let had = Value::Map(m);
        assert_eq!(params_on(&had, Some(&caps), &[]), had);
    }
}
