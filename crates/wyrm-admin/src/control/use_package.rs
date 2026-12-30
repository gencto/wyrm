//! `sys/links/<id> ▸ use_package` (ADR 0086): a link goes from one form of its driver to the
//! other, the process package or the component, and back. Its id, tree, data, secrets and grants
//! stay. Only the forms that the official manifest names for one link are one driver.

use super::*;
use wyrm_core::decode::Record;
use wyrm_link_sdk::package::Capabilities;

wyrm_core::name_enum! {
    /// The params that a component link has beside its tree.
    enum OfComponent as "param of a component" without codec {
        Component => "component",
        Net => "net",
        MemoryMb => "memory_mb",
        CallMs => "call_ms",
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
struct More {
    grants: Vec<crate::registry::LinkGrant>,
    host: HostGrants,
    /// Its params on the package; `None`: they stay.
    params: Option<Value>,
}

impl Admin {
    pub(super) async fn use_package(
        &self,
        id: &str,
        a: UsePackage,
        sub: &str,
    ) -> wyrm_link_sdk::Result<Option<Value>> {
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
        // no update of the package, and none of this link, while it moves
        let _claim = self.ctl.claim_package(&a.package)?;
        let package = self
            .ctl
            .registry()
            .packages
            .get(&a.package)
            .cloned()
            .ok_or_else(|| {
                LinkError::not_found(format!("package {} is not installed", a.package))
            })?;
        let (more, asks) = self.more_with(&def, &package)?;
        if !asks.is_empty() && !a.accept {
            return Err(refused(format!(
                "package {} asks for: {}. The link stays as it is: read it, then ask again with \
                 Accept Requested Rights",
                a.package,
                asks.join("; ")
            )));
        }
        if self.ctl.cfg.link_endpoint.is_none() && package.kind == PackageKind::Process {
            return Err(LinkError::not_supported(
                "process mode needs a tls/ listener",
            ));
        }
        // the other form opens the same data directory
        self.stop_link(id, sub).await?;
        let moved = self.put_on(&def, &package, more, sub);
        // on what it is on now, also after a refusal
        let started = self.resume_link(id, sub).await;
        moved?;
        let now = self.def(id)?;
        declare_link(&self.ctx, &now).await?;
        // the trust lists and the ACL know a process link by its certificate
        self.ctl.schedule_reload(Rebuild::Links, id);
        let mut said = format!("link {id} runs from package {}", a.package);
        if let Err(e) = started {
            said.push_str(&format!("; it did not start: {}", e.message));
        }
        Ok(Some(Value::Map(BTreeMap::from([
            ("success".to_owned(), Value::Bool(true)),
            ("message".to_owned(), Value::Str(said)),
        ]))))
    }

    /// What `def` gets with `package`, and the part that a person is asked, in words.
    fn more_with(
        &self,
        def: &LinkDef,
        package: &PackageDef,
    ) -> Result<(More, Vec<String>), LinkError> {
        let caps = match package.kind {
            PackageKind::Process => None,
            PackageKind::Wasm => {
                let dir = packages::dir(&self.ctl.packages_root(), package);
                let caps = packages::capabilities_in(&dir).ok_or_else(|| {
                    LinkError::internal(format!("package {}: no manifest", package.name))
                })?;
                Some(caps)
            }
        };
        let (grants, net) = updates::missing_rights(def, package, caps.as_ref());
        let host = self.ctl.host_missing(def, package);
        let mut asks: Vec<String> = grants
            .iter()
            .map(|g| format!("{} on {}", g.perm.name(), g.path))
            .collect();
        asks.extend(net.iter().map(|e| format!("network {e}")));
        let unasked = crate::official::host_unasked(package);
        let ask = host.beyond(&unasked);
        if !ask.is_empty() {
            asks.extend(self.ctl.with_more(def, &ask));
        }
        let params = match def.origin {
            // the file has them
            Origin::Config => None,
            Origin::Runtime => Some(params_on(&decode_params(&def.params), caps.as_ref(), &net)),
        };
        if def.origin == Origin::Config && !net.is_empty() {
            return Err(LinkError::not_supported(format!(
                "add net {} to the link in wyrmd.json5 first",
                net.join(",")
            )));
        }
        let more = More {
            grants,
            host,
            params,
        };
        Ok((more, asks))
    }

    fn put_on(
        &self,
        def: &LinkDef,
        package: &PackageDef,
        more: More,
        sub: &str,
    ) -> Result<(), LinkError> {
        let mode = package.kind.mode();
        let params = more.params.as_ref().map(encode_params).transpose()?;
        self.ctl
            .set_package(def, &package.name, mode, more.host, sub)?;
        if let Some(params) = params.filter(|p| *p != def.params) {
            let id = def.id.clone();
            self.ctl
                .apply(Op::Update { id, mode, params })
                .map_err(rejected)?;
        }
        let mut granted = false;
        for g in more.grants {
            granted |= self.set_grant(&def.id, &g.path, g.perm, sub)?;
        }
        if granted {
            self.ctl.schedule_reload(Rebuild::Grants, &def.id);
        }
        Ok(())
    }
}

/// The `params` of a link on a component with `caps` (`None`: on a process), which gets `net`
/// beside the entries it has.
fn params_on(params: &Value, caps: Option<&Capabilities>, net: &[String]) -> Value {
    let mut all = Record::of([("params".to_owned(), params.clone())].into());
    let read = all.opt::<BTreeMap<String, Value>>("params");
    let mut m = read.ok().flatten().unwrap_or_default();
    let had = Record::of(m.clone()).opt::<String>(OfComponent::Net.name());
    m.retain(|k, _| OfComponent::from_name(k).is_none());
    let Some(caps) = caps else {
        return Value::Map(m);
    };
    let mut all: Vec<String> = had
        .ok()
        .flatten()
        .filter(|s| !s.is_empty())
        .into_iter()
        .collect();
    all.extend(net.iter().cloned());
    for (k, v) in [
        (OfComponent::Net, Value::Str(all.join(","))),
        (OfComponent::MemoryMb, Value::UInt(caps.memory_mb().into())),
        (OfComponent::CallMs, Value::UInt(caps.call_ms().into())),
    ] {
        m.insert(k.name().to_owned(), v);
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
        // one form, and none
        for driver in ["modbus", "pkg:modbus", "pkg:mine", "mine"] {
            assert!(forms_of(driver).is_empty(), "{driver}");
        }
    }

    #[test]
    fn a_process_keeps_no_param_of_the_component() {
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
    }
}
