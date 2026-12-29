//! What the params of a link open to the code that runs it: network entries (ADR 0012, ADR 0086)
//! and serial ports (ADR 0086). One reader for what `sys/links/<id>` shows and for what a person
//! must accept from a backup, so that no place where a runtime reads them is left out.

use wyrm_core::decode::{DecodeError, Record};

use super::*;

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct ParamsReach {
    /// `net` of the link (a portable app) and of each connection of a WASM driver.
    pub net: Vec<String>,
    /// `<name>=<path>` pairs.
    pub serial: Vec<String>,
    /// The packages whose code gets this: `component` of the link and of each connection.
    pub code: BTreeSet<String>,
}

impl ParamsReach {
    pub fn of(def: &LinkDef) -> Result<Self, DecodeError> {
        let mut r = match decode_params(&def.params) {
            Value::Null => return Ok(Self::default()),
            v => Record::new(v)?,
        };
        let mut out = Self::default();
        out.add_net(r.opt::<String>("net")?);
        if let Some(text) = r.opt::<String>("serial")? {
            out.serial = wyrm_link_api::serial::pairs(&text)
                .map(str::to_owned)
                .collect();
        }
        out.code.extend(r.opt::<String>("component")?);
        // the driver `wasm` (`links/wasm`), under its name or as a package
        if def.driver == "wasm" || def.driver.starts_with(packages::DRIVER_PREFIX) {
            let all = r.opt::<BTreeMap<String, Value>>("connections")?;
            for (_, c) in all.unwrap_or_default() {
                // another driver has something else under these names
                let Ok(mut c) = Record::new(c) else {
                    continue;
                };
                out.add_net(c.opt::<String>("net").unwrap_or_default());
                out.code
                    .extend(c.opt::<String>("component").unwrap_or_default());
            }
        }
        Ok(out)
    }

    fn add_net(&mut self, text: Option<String>) {
        let text = text.unwrap_or_default();
        for e in wyrm_link_api::net::entries(&text) {
            if !self.net.iter().any(|h| h == e) {
                self.net.push(e.to_owned());
            }
        }
    }
}

/// What the links of `restored`, the registry of a broker backup, may do that the links here
/// (`here`) with the same id and driver may not, in words: grants, network entries, serial ports.
/// The backup says it itself, so a person must see it. What a link has here was given to the code
/// it runs here: with other code (another package, or one of `changed`, whose files the backup
/// replaces) all of it is shown.
pub(super) fn opened_by(
    restored: &Registry,
    here: &Registry,
    changed: &BTreeSet<String>,
) -> Vec<String> {
    let same_package = |name: &str| {
        let of = |r: &Registry| {
            r.packages
                .get(name)
                .map(|p| (p.version.clone(), p.kind, p.entry.clone(), p.args.clone()))
        };
        !changed.contains(name) && of(restored) == of(here)
    };
    let mut asks = Vec::new();
    for (id, def) in &restored.links {
        let new = ParamsReach::of(def);
        let mut code = new.as_ref().map(|r| r.code.clone()).unwrap_or_default();
        code.extend(
            def.driver
                .strip_prefix(packages::DRIVER_PREFIX)
                .map(str::to_owned),
        );
        let old = here.links.get(id).filter(|l| {
            l.driver == def.driver
                && code.iter().all(|c| same_package(c))
                && match (&new, ParamsReach::of(l)) {
                    (Ok(new), Ok(old)) => new.code == old.code,
                    // shown as unreadable, or nothing to compare with
                    _ => true,
                }
        });
        let had = |g: &crate::registry::LinkGrant| {
            old.is_some_and(|l| {
                l.grants
                    .iter()
                    .any(|h| h.path == g.path && h.perm >= g.perm)
            })
        };
        for g in def.grants.iter().filter(|g| !had(g)) {
            asks.push(format!("link {id}: {} on {}", g.perm.name(), g.path));
        }
        let new = match new {
            Ok(r) => r,
            Err(e) => {
                asks.push(format!("link {id}: params: {e}"));
                continue;
            }
        };
        let had = old
            .and_then(|l| ParamsReach::of(l).ok())
            .unwrap_or_default();
        for e in new.net.iter().filter(|e| !had.net.contains(e)) {
            asks.push(format!("link {id}: network {e}"));
        }
        for e in new.serial.iter().filter(|e| !had.serial.contains(e)) {
            asks.push(format!("link {id}: serial port {e}"));
        }
    }
    asks
}

#[cfg(test)]
mod tests {
    use super::*;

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
            let r = ParamsReach::of(&def(driver, params.clone())).unwrap();
            // as the runtime splits it: spaces and commas
            assert_eq!(
                r.net,
                ["10.0.0.1:1", "10.0.0.2:2", "10.0.0.3:3", "[fd00::]/64:4"]
            );
            assert_eq!(r.serial, ["bus=/dev/ttyUSB0", "m=/dev/ttyUSB1"]);
            assert_eq!(r.code, BTreeSet::from(["c".to_owned()]));
        }
        let none = ParamsReach::of(&def("wasm", Value::Null)).unwrap();
        assert_eq!(none, ParamsReach::default());
        for bad in [
            map(&[("net", Value::UInt(1))]),
            map(&[("serial", Value::UInt(1))]),
            Value::UInt(1),
        ] {
            assert!(ParamsReach::of(&def("wasm", bad)).is_err());
        }
    }

    /// Review of PR 301: what a link has here was given to the code it runs here.
    #[test]
    fn other_code_under_the_same_id_shows_all() {
        let package = |version: &str| PackageDef {
            name: "p".into(),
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
        };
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
            r.packages.insert("p".into(), package(version));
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
            assert_eq!(opened_by(&here, &here, &files), all, "{driver}");
            for other in [
                reg(driver, "q", "1.0.0"),
                reg(driver, "p", "2.0.0"),
                reg("pkg:q", "p", "1.0.0"),
            ] {
                assert_eq!(opened_by(&other, &here, &none), all, "{driver}");
            }
        }
    }
}
