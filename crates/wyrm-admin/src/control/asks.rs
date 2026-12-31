//! What a person reads before a link or a package gets a right (ADR 0087, step 3): the exact text
//! by path, for the same packages and links. The words differ by path on purpose.

use super::tests::{component, control_asking};
use super::*;
use crate::backup::SectionName;
use crate::packages::testkit::zip_of;
use crate::registry::{LinkGrant, PreviousDef, UpdateReport, UpdateResult};
use serde_json::{json, Value as Json};
use tokio::sync::mpsc::UnboundedReceiver;
use wyrm_link_sdk::TestHarness;

/// It runs every component. `host` of a connection is an address and `port` a serial port, but for
/// the packages `cold` and `cold-ports`, whose component is not loaded. The marks of a component are
/// at its end, after `marks:`; those of a serial port begin with `/`. A space is between two, or a
/// `;` when a mark has spaces of its own.
struct Components;

struct Runs;

impl RunningLink for Runs {
    fn stop(self: Box<Self>) -> BoxFut<'static, ()> {
        Box::pin(async {})
    }
}

impl EmbeddedHost for Components {
    fn drivers(&self) -> Vec<&'static str> {
        vec!["app", "driver", "wasm"]
    }
    fn validate(&self, _: &str, params: &Value) -> Result<(), LinkError> {
        match params {
            Value::Map(p) if p.get("memory_mb") == Some(&Value::UInt(0)) => {
                Err(LinkError::invalid_parameter("params.memory_mb: 1 to 256"))
            }
            _ => Ok(()),
        }
    }
    /// A component `misfit` runs on none of these drivers.
    fn components_fit(&self, driver: &str, params: &Value) -> Result<(), LinkError> {
        match params_reach::components_in(driver, params).contains("misfit") {
            true => Err(LinkError::invalid_parameter("misfit does not run here")),
            false => Ok(()),
        }
    }
    fn start(
        &self,
        _: Session,
        _: LinkConfig,
        _: String,
        _: Value,
    ) -> BoxFut<'static, Result<Box<dyn RunningLink>, LinkError>> {
        Box::pin(async { Ok(Box::new(Runs) as Box<dyn RunningLink>) })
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
        let port = |c: &Value| match c {
            Value::Map(c) => match c.get("port") {
                Some(Value::Str(p)) => Some(p.clone()),
                _ => None,
            },
            _ => None,
        };
        match name {
            "cold" | "cold-ports" => Typed::Unknown,
            _ => Typed::Known(Reach {
                net: all.values().filter_map(host).collect(),
                serial: all.values().filter_map(port).collect(),
            }),
        }
    }
    fn marked_params(&self, _: &str, bytes: &[u8]) -> Result<Reach, LinkError> {
        let text = String::from_utf8_lossy(bytes);
        match text.rsplit_once("marks:").map(|(_, m)| m) {
            Some("unread") => Err(LinkError::internal("it does not describe itself")),
            Some(m) => {
                let by = if m.contains(';') { ';' } else { ' ' };
                let all = m.split(by).filter(|n| !n.is_empty());
                let (ports, hosts): (Vec<_>, _) = all.partition(|n| n.starts_with('/'));
                Ok(Reach {
                    net: hosts.into_iter().map(str::to_owned).collect(),
                    serial: ports.iter().map(|p| p[1..].to_owned()).collect(),
                })
            }
            None => Ok(Reach::default()),
        }
    }
}

/// The zip of package `name`: `more` is what its manifest has beside the names.
pub(super) fn zip(
    name: &str,
    version: &str,
    kind: PackageKind,
    more: Json,
    marks: &str,
) -> Vec<u8> {
    let mut m = json!({
        "name": name, "version": version, "wyrm_link": wyrm_link_sdk::LINK_PROTOCOL,
        "kind": kind.name(),
    });
    match kind {
        PackageKind::Process => m["entries"] = json!({ packages::platform(): "run" }),
        PackageKind::Wasm => m["entry"] = "run".into(),
    }
    let (Json::Object(m), Json::Object(more)) = (&mut m, more) else {
        panic!("a manifest is an object")
    };
    m.extend(more);
    let run = match kind {
        PackageKind::Process => version.into(),
        PackageKind::Wasm => component(FRAMEWORK, marks),
    };
    let m = serde_json::to_vec(m).unwrap();
    zip_of(&[(packages::MANIFEST, &m, 0o644), ("run", &run, 0o755)]).unwrap()
}

/// What a driver of the framework exports.
const FRAMEWORK: &[&str] = &[
    "describe",
    "check",
    "convert",
    "open",
    "set-plan",
    "drop-plan",
    "ping",
    "poll",
    "write",
    "invoke",
    "idle",
    "close",
];

/// `relay`, a portable app as a process: its first version asks for one address, the second for
/// all that such a package can ask for.
fn relay(version: u8) -> Vec<u8> {
    let more = match version {
        1 => json!({ "capabilities": { "net": ["api.example:443"] }, "host": {} }),
        _ => json!({
            "capabilities": {
                "net": ["api.example:443", "udp:bind:162", "udp:10.0.0.0/8:161"],
                "serial": 2,
            },
            "requester": [
                { "path": "wy/{site}/downstream/plc", "level": "write" },
                { "path": "wy/{site}/downstream/meter", "level": "read" },
            ],
            "host": { "serial_ports": true, "listen": true, "paths_param": "dirs" },
        }),
    };
    let version = format!("{version}.0.0");
    zip("relay", &version, PackageKind::Process, more, "")
}

/// `probe`, a driver component whose versions differ in their marks.
fn probe(version: &str, marks: &str) -> Vec<u8> {
    let marks = format!("marks:{marks}");
    zip("probe", version, PackageKind::Wasm, json!({}), &marks)
}

pub(super) fn map(pairs: &[(&str, Value)]) -> Value {
    let own = |(k, v): &(&str, Value)| ((*k).to_owned(), v.clone());
    Value::Map(pairs.iter().map(own).collect())
}

/// A control plane before its responder starts: what is put here is here with nobody asked.
pub(super) struct Here {
    pub(super) ctl: Arc<Control>,
    pub(super) rebuilds: UnboundedReceiver<RebuildAsk>,
}

impl Here {
    fn new(name: &str) -> Self {
        let (ctl, rebuilds) = control_asking(name, Arc::new(Components));
        Self { ctl, rebuilds }
    }

    pub(super) fn package(&self, zip: &[u8]) -> PackageDef {
        let root = self.ctl.packages_root();
        let unpacked = packages::unpack(zip, &root, "zip", 1).unwrap();
        let def = unpacked.def.clone();
        unpacked.commit(&root).unwrap();
        if def.kind == PackageKind::Wasm {
            self.ctl.publish_component(&def).unwrap();
        }
        self.ctl.apply(Op::PutPackage(def.clone())).unwrap();
        def
    }

    /// Link `id` on package `p`. It has `grants`, and of the host all that the package asks for.
    pub(super) fn link(&self, id: &str, p: &PackageDef, params: &Value, grants: Vec<LinkGrant>) {
        let mode = p.kind.mode();
        let def = LinkDef {
            id: id.into(),
            driver: format!("{}{}", packages::DRIVER_PREFIX, p.name),
            mode,
            params: encode_params(params).unwrap(),
            token_hash: if mode.is_remote() { "h" } else { "" }.into(),
            rev: 1,
            origin: Origin::Runtime,
            created: 1,
            display: None,
            granted: None,
            log_level: None,
            grants,
            host: Some(crate::official::host_asked(p)),
        };
        self.ctl.apply(Op::Install(def)).unwrap();
    }

    pub(super) async fn start(self) -> Broker {
        let start = AdminStart {
            ctl: self.ctl.clone(),
            embedded: Default::default(),
        };
        let h = TestHarness::<Admin>::start_with(start, |c| {
            c.root = Some("wy/s/sys".into());
            c.open_actions = vec!["hello".into(), "enroll".into()];
            c.overlays = false;
            c.audit = false;
        })
        .await;
        Broker {
            ctl: self.ctl,
            h,
            _rebuilds: self.rebuilds,
        }
    }
}

pub(super) struct Broker {
    pub(super) ctl: Arc<Control>,
    pub(super) h: TestHarness<Admin>,
    _rebuilds: UnboundedReceiver<RebuildAsk>,
}

impl Broker {
    /// The links and the packages.
    pub(super) fn state(&self) -> (BTreeMap<String, LinkDef>, BTreeMap<String, PackageDef>) {
        let r = self.ctl.registry();
        (
            r.links.into_iter().collect(),
            r.packages.into_iter().collect(),
        )
    }

    pub(super) async fn act(&self, path: &str, action: &str, args: Value) -> Result<Value, String> {
        let token = Some(self.h.ptok(Perm::Config));
        let r = self.h.invoke(path, action, args, token).await;
        let r = r.first().expect("an answer");
        if let Some(e) = &r.att.err {
            return Err(e.clone());
        }
        match r.value() {
            Some(Value::Map(m)) if m.get("success") == Some(&Value::Bool(false)) => {
                Err(text(&m["message"]))
            }
            Some(v) => Ok(v),
            None => panic!("no value: {r:?}"),
        }
    }

    /// What the refusal of an action says, which changes nothing.
    async fn asks(&self, path: &str, action: &str, args: Value) -> String {
        let before = self.state();
        let said = self.act(path, action, args).await.unwrap_err();
        assert!(self.state() == before, "changed: {said}");
        assert!(!self.ctl.cfg.data_dir.join("restore.pending").exists());
        said
    }

    /// The upload of a backup of `sections` made now.
    async fn backup(&self, sections: &[SectionName]) -> Value {
        let file = self.ctl.cfg.data_dir.join("test.wyrm-backup");
        let req = backups::BackupRequest {
            kind: crate::backup::Kind::Broker,
            sections: sections.to_vec(),
            links: None,
            link: None,
            history_days: None,
            seal: backups::SealWith::None,
            label: backups::JobKind::PreRestore,
            pinned: false,
            remote: false,
        };
        self.ctl.write_backup(&req, &file, &|_, _| {}).unwrap();
        let bytes = std::fs::read(file).unwrap();
        let size = map(&[("size", Value::UInt(bytes.len() as u64))]);
        let Value::Map(m) = self.act("backups", "restore_begin", size).await.unwrap() else {
            panic!("a map")
        };
        let upload = m["upload"].clone();
        let part = map(&[
            ("upload", upload.clone()),
            ("offset", Value::UInt(0)),
            ("data", Value::Bytes(bytes)),
        ]);
        self.act("backups", "restore_part", part).await.unwrap();
        upload
    }

    /// The version of package `name` and the report of its update, when its check ended.
    async fn checked(&self, name: &str) -> (String, UpdateReport) {
        for _ in 0..200 {
            let p = self.ctl.registry().packages[name].clone();
            match p.last_update {
                Some(r) if r.result != UpdateResult::Checking => return (p.version, r),
                _ => tokio::time::sleep(Duration::from_millis(100)).await,
            }
        }
        panic!("the check did not end")
    }

    pub(super) fn link_backup(&self, id: &str) -> Value {
        let file = self.ctl.cfg.data_dir.join("test.wyrm-link");
        self.ctl.link_backup_to(id, &file).unwrap();
        map(&[("file", Value::Bytes(std::fs::read(file).unwrap()))])
    }
}

fn text(v: &Value) -> String {
    match v {
        Value::Str(s) => s.clone(),
        other => panic!("{other:?}"),
    }
}

fn grant(path: &str, perm: Perm) -> LinkGrant {
    LinkGrant::new(format!("wy/{{site}}/downstream/{path}"), perm)
}

/// The arguments of `links ▸ install_zip`: `zip` as link `id`, not accepted.
pub(super) fn as_link(id: &str, zip: Vec<u8>) -> Value {
    map(&[("name", id.into()), ("zip", Value::Bytes(zip))])
}

/// The arguments of `backups ▸ restore_apply`, not accepted.
fn restore(upload: &Value, mode: &str, sections: &[SectionName]) -> Value {
    let names: Vec<Value> = sections.iter().map(|s| s.name().into()).collect();
    map(&[
        ("upload", upload.clone()),
        ("mode", mode.into()),
        ("sections", Value::Array(names)),
    ])
}

fn installs(package: &str, asks: &[&str]) -> String {
    format!(
        "{package} asks for: {}. Nothing is installed: read them, then install again with \
         Accept Requested Rights",
        asks.join("; ")
    )
}

fn installs_by_driver(package: &str, asks: &[&str]) -> String {
    format!(
        "package {package} asks for: {}. Nothing is installed: read it, then install again with \
         Accept Requested Rights",
        asks.join("; ")
    )
}

fn updates(package: &str, asks: &[&str]) -> String {
    format!(
        "{package} asks for more than its links have: {}. Nothing is installed: read them, then \
         update again with Accept Requested Rights",
        asks.join("; ")
    )
}

fn rolls_back(package: &str, asks: &str) -> String {
    format!(
        "{package} asks for: {asks}. What is entered there now counts too. Nothing is rolled \
         back: read it, then ask again with accept: true"
    )
}

fn restores_link(id: &str, asks: &[&str]) -> String {
    format!(
        "the link {id} of the backup asks for: {}. Nothing is installed: read them, then install \
         again with Accept Requested Rights",
        asks.join("; ")
    )
}

fn restores_broker(asks: &[&str]) -> String {
    format!(
        "the packages of the backup ask for: {}. Nothing is restored: read them, then restore \
         again with Accept Requested Rights",
        asks.join("; ")
    )
}

fn moves(package: &str, asks: &[&str]) -> String {
    format!(
        "package {package} asks for: {}. The link stays as it is: read it, then ask again with \
         Accept Requested Rights",
        asks.join("; ")
    )
}

/// `relay` with all that it can ask for, and a link `r` on it: network, serial ports, grants and
/// the host.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_package_and_its_link_installed_updated_and_restored() {
    // an install on a broker that has nothing of it
    let b = Here::new("asks-install").start().await;
    assert_eq!(
        b.asks("links", "install_zip", as_link("r", relay(2))).await,
        installs(
            "relay 2.0.0",
            &[
                "network api.example:443, udp:bind:162, udp:10.0.0.0/8:161",
                "2 serial ports",
                "write on wy/{site}/downstream/plc",
                "read on wy/{site}/downstream/meter",
                "serial ports of this host",
                "binding a TCP port",
                "reading and writing the directories in dirs",
            ],
        )
    );

    // an update from the version that asks for one address
    let here = Here::new("asks-update");
    let p = here.package(&relay(1));
    let params = map(&[
        ("net", "api.example:443".into()),
        ("dirs", "/nowhere/a".into()),
    ]);
    here.link("r", &p, &params, Vec::new());
    let b = here.start().await;
    assert_eq!(
        b.asks("links", "install_zip", as_link("r", relay(2))).await,
        updates(
            "relay 2.0.0",
            &[
                "2 serial ports",
                "binding a TCP port",
                "network udp:10.0.0.0/8:161",
                "network udp:bind:162",
                "read on wy/{site}/downstream/meter",
                "reading and writing /nowhere/a",
                "reading and writing the directories in dirs",
                "serial ports of this host",
                "write on wy/{site}/downstream/plc",
            ],
        )
    );

    // the backups are made here, then the link and its package go
    let here = Here::new("asks-restore");
    let p = here.package(&relay(2));
    let params = map(&[
        ("net", "api.example:443,udp:bind:162".into()),
        ("serial", "bus=/dev/ttyUSB0,meter=/dev/ttyUSB1".into()),
        ("dirs", "/nowhere/a".into()),
    ]);
    here.link("r", &p, &params, vec![grant("plc", Perm::Write)]);
    let data = here.ctl.cfg.data_dir.join("links/r/data");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("framework.tree"), "its connections").unwrap();
    let b = here.start().await;
    let link = b.link_backup("r");
    let all = [
        SectionName::Control,
        SectionName::Links,
        SectionName::Packages,
    ];
    let broker = b.backup(&all).await;
    b.ctl.apply(Op::Remove("r".into())).unwrap();
    b.ctl.apply(Op::RemovePackage("relay".into())).unwrap();
    std::fs::remove_dir_all(b.ctl.packages_root().join("relay")).unwrap();

    let of_link = restores_link(
        "r",
        &[
            "package relay: network api.example:443, udp:bind:162, udp:10.0.0.0/8:161",
            "package relay: 2 serial ports",
            "package relay: write on wy/{site}/downstream/plc",
            "package relay: read on wy/{site}/downstream/meter",
            "package relay: serial ports of this host",
            "binding a TCP port",
            "reading and writing the directories in dirs",
            "network api.example:443, udp:bind:162",
            "serial port bus=/dev/ttyUSB0, meter=/dev/ttyUSB1",
            "write on wy/{site}/downstream/plc",
            "its stored data comes back, with the connections kept in it, which are not listed \
             here",
            "serial ports of this host",
            "binding a TCP port",
            "reading and writing the directories in dirs",
            "reading and writing /nowhere/a",
        ],
    );
    assert_eq!(b.asks("links", "install_backup", link).await, of_link);

    let replace = restore(&broker, "replace", &all);
    assert_eq!(
        b.asks("backups", "restore_apply", replace).await,
        restores_broker(&[
            "link r: its stored data comes back, with the connections kept in it, which are not \
             listed here",
            "package relay: network api.example:443, udp:bind:162, udp:10.0.0.0/8:161",
            "package relay: 2 serial ports",
            "package relay: write on wy/{site}/downstream/plc",
            "package relay: read on wy/{site}/downstream/meter",
            "package relay: serial ports of this host",
            "binding a TCP port",
            "reading and writing the directories in dirs",
            "link r: serial ports of this host",
            "binding a TCP port",
            "reading and writing the directories in dirs",
            "reading and writing /nowhere/a",
            "link r: runs other code: package relay 2.0.0",
            "link r: write on wy/{site}/downstream/plc",
            "link r: network api.example:443",
            "link r: network udp:bind:162",
            "link r: serial port bus=/dev/ttyUSB0",
            "link r: serial port meter=/dev/ttyUSB1",
        ])
    );

    // `add` answers for each link by itself
    let before = b.state();
    let add = restore(&broker, "add", &[SectionName::Links]);
    let Value::Map(m) = b.act("backups", "restore_apply", add).await.unwrap() else {
        panic!("a map")
    };
    assert_eq!(m["done"], Value::Array(Vec::new()));
    assert_eq!(
        m["skipped"],
        Value::Array(vec![format!("link r: {of_link}").into()])
    );
    assert!(b.state() == before);
}

/// A new link by the name of its driver on a package that is here: the asks of a link that comes
/// with an install of the package, and with `accept` it has what they name.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_driver_by_the_name_of_its_package() {
    let here = Here::new("asks-driver");
    here.package(&relay(2));
    here.package(&probe("1.0.0", "host"));
    here.package(&meter("1.0.0", 1, "/port"));
    here.package(&zip(
        "cold-meter",
        "1.0.0",
        PackageKind::Wasm,
        json!({ "capabilities": { "serial": 1 } }),
        "marks:unread",
    ));
    let host = json!({ "host": { "serial_ports": true, "listen": true } });
    let mut project = here.package(&zip("modbus", "1.0.0", PackageKind::Process, host, ""));
    project.official = true;
    here.ctl.apply(Op::PutPackage(project)).unwrap();
    let b = here.start().await;
    let net = "network api.example:443, udp:bind:162, udp:10.0.0.0/8:161";
    let other = [
        "2 serial ports",
        "write on wy/{site}/downstream/plc",
        "read on wy/{site}/downstream/meter",
        "serial ports of this host",
        "binding a TCP port",
        "reading and writing the directories in dirs",
    ];
    let own = map(&[("net", "own.example:1".into()), ("dirs", "".into())]);
    for (id, driver, params, asks) in [
        ("r", "pkg:relay", map(&[]), [&[net][..], &other].concat()),
        // the addresses of the person, and none of the package
        ("o", "pkg:relay", own, other.to_vec()),
        (
            "p",
            "pkg:probe",
            map(&[]),
            vec!["it may send to the address that a person enters in host"],
        ),
        // a component with serial ports
        (
            "s",
            "pkg:meter",
            map(&[]),
            vec![
                "1 serial port",
                "each connection may open the serial port that a person enters in port",
            ],
        ),
        (
            "c",
            "pkg:cold-meter",
            map(&[]),
            vec!["1 serial port", UNREAD, PORT_UNREAD],
        ),
        // a driver that this build does not have, on its package from the project
        (
            "m",
            "modbus",
            map(&[]),
            vec!["serial ports of this host", "binding a TCP port"],
        ),
    ] {
        let args = |accept: bool| {
            map(&[
                ("id", id.into()),
                ("driver", driver.into()),
                ("params", params.clone()),
                ("accept", accept.into()),
            ])
        };
        let package = driver.trim_start_matches("pkg:");
        assert_eq!(
            b.asks("links", "install", args(false)).await,
            installs_by_driver(package, &asks)
        );
        b.act("links", "install", args(true)).await.unwrap();
    }
    let (links, packages) = b.state();
    for (id, net) in [
        ("r", "api.example:443,udp:bind:162,udp:10.0.0.0/8:161"),
        ("o", "own.example:1"),
    ] {
        let l = &links[id];
        let Value::Map(params) = decode_params(&l.params) else {
            panic!("a map")
        };
        assert_eq!(params["net"], Value::from(net), "{id}");
        let mut grants = l.grants.clone();
        grants.sort_by(|a, b| a.path.cmp(&b.path));
        let both = [grant("meter", Perm::Read), grant("plc", Perm::Write)];
        assert_eq!(grants, both, "{id}");
        let host = crate::official::host_asked(&packages["relay"]);
        assert_eq!(l.host, Some(host), "{id}");
    }
    // the limits of the package too, as with an install of it
    let zip = packages::unpack(&relay(2), &b.ctl.packages_root(), "zip", 1).unwrap();
    assert_eq!(decode_params(&links["r"].params), zip.link_params());
    let zip = packages::unpack(&probe("1.0.0", "host"), &b.ctl.packages_root(), "zip", 1).unwrap();
    assert_eq!(decode_params(&links["p"].params), zip.link_params());
    // a port is in the hands of a person: the list is there and empty
    let zip = meter("1.0.0", 1, "/port");
    let zip = packages::unpack(&zip, &b.ctl.packages_root(), "zip", 1).unwrap();
    let params = decode_params(&links["s"].params);
    assert_eq!(params, zip.link_params());
    assert!(matches!(&params, Value::Map(m) if m["serial"] == Value::from("")));
    let m = links["m"].host.clone().unwrap();
    assert!(m.serial_ports && m.listen);

    // a driver of the build
    let args = map(&[("id", "w".into()), ("driver", "wasm".into())]);
    b.act("links", "install", args).await.unwrap();
}

/// The params that a person gives for a component are checked before there is a link.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn params_that_a_component_does_not_take() {
    let here = Here::new("asks-driver-params");
    here.package(&probe("1.0.0", ""));
    let b = here.start().await;
    let args = map(&[
        ("id", "p".into()),
        ("driver", "pkg:probe".into()),
        ("params", map(&[("memory_mb", Value::UInt(0))])),
        ("accept", true.into()),
    ]);
    let e = b.act("links", "install", args).await.unwrap_err();
    assert!(e.contains("params.memory_mb"), "{e}");
    assert!(b.state().0.is_empty());
}

/// `eyes` and `ears`: two components that ask for a grant each.
fn sense(name: &str, path: &str, version: &str) -> Vec<u8> {
    let more = json!({
        "requester": [{ "path": format!("wy/{{site}}/downstream/{path}"), "level": "read" }],
    });
    zip(name, version, PackageKind::Wasm, more, "")
}

/// A link has the asks of each package whose component it runs, and is one of its links.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_link_has_the_asks_of_each_component() {
    let here = Here::new("asks-components");
    here.package(&sense("eyes", "plc", "1.0.0"));
    here.package(&sense("ears", "meter", "1.0.0"));
    let b = here.start().await;
    let runs = |code: &str| map(&[("component", code.into())]);
    let two = map(&[(
        "connections",
        map(&[("a", runs("eyes")), ("b", runs("ears")), ("c", runs("own"))]),
    )]);
    let eyes = "package eyes asks for: read on wy/{site}/downstream/plc";
    let ears = "package ears asks for: read on wy/{site}/downstream/meter";
    let both = [ears, eyes].join(". ");
    let grants = [grant("plc", Perm::Read), grant("meter", Perm::Read)];
    for (id, driver, params, asks, has, on) in [
        ("a", "app", runs("eyes"), eyes, &grants[..1], "pkg:eyes"),
        ("d", "driver", runs("eyes"), eyes, &grants[..1], "pkg:eyes"),
        ("w", "wasm", two, both.as_str(), &grants[..], "wasm"),
    ] {
        let args = |accept: bool| {
            map(&[
                ("id", id.into()),
                ("driver", driver.into()),
                ("params", params.clone()),
                ("accept", accept.into()),
            ])
        };
        let refused = format!(
            "{asks}. Nothing is installed: read it, then install again with Accept Requested \
             Rights"
        );
        assert_eq!(b.asks("links", "install", args(false)).await, refused);
        // another operation has one of them
        let held = b.ctl.claim_package("eyes").unwrap();
        let e = b.act("links", "install", args(true)).await.unwrap_err();
        assert!(e.contains("eyes"), "{e}");
        drop(held);
        b.act("links", "install", args(true)).await.unwrap();
        let l = b.state().0[id].clone();
        assert_eq!(l.driver, on);
        let mut has = has.to_vec();
        has.sort();
        assert_eq!(l.grants, has, "{id}");
    }
    let of = |name: &str| -> Vec<String> {
        let links = updates::links_of(&b.ctl, name).into_iter();
        links.map(|l| l.id).collect()
    };
    assert_eq!(of("eyes"), ["a", "d", "w"]);
    assert_eq!(of("ears"), ["w"]);
    // an operation on the package and one on its link look at each other
    let held = b.ctl.claim_package("ears").unwrap();
    assert!(b.ctl.claim_edit("w").is_err());
    drop(held);
    let held = b.ctl.claim_edit("w").unwrap();
    assert!(b.ctl.claim_package("ears").is_err());
    drop(held);
    let backup = b.link_backup("w");
    let held = b.ctl.claim_package("ears").unwrap();
    let e = b.act("links", "install_backup", backup).await.unwrap_err();
    assert!(e.contains("ears"), "{e}");
    drop(held);
    // a package that a link runs stays
    let e = b.act("packages/ears", "remove", map(&[])).await;
    assert_eq!(e.unwrap_err(), "link w runs package ears");
    // a component that no package has asks for nothing
    let args = map(&[
        ("id", "o".into()),
        ("driver", "app".into()),
        ("params", runs("own")),
    ]);
    b.act("links", "install", args).await.unwrap();
    assert_eq!(b.state().0["o"].driver, "app");
}

/// A link names a component before its package is here: the first install of the package asks for
/// the link too, whoever brings it, and the link gets what was asked.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_first_install_of_a_component_that_a_link_names() {
    let here = Here::new("asks-named-first");
    let p = here.package(&sense("eyes", "plc", "1.0.0"));
    here.link("e", &p, &map(&[]), Vec::new());
    let runs = |code: &str| map(&[("component", code.into())]);
    let b = here.start().await;
    let backup = b.link_backup("e");
    let gone = || {
        for id in ["e", "n", "w"] {
            if b.ctl.registry().links.contains_key(id) {
                b.ctl.apply(Op::Remove(id.into())).unwrap();
            }
        }
        b.ctl.apply(Op::RemovePackage("eyes".into())).unwrap();
        std::fs::remove_dir_all(b.ctl.packages_root().join("eyes")).unwrap();
    };
    let named = || async {
        let args = map(&[
            ("id", "w".into()),
            ("driver", "wasm".into()),
            (
                "params",
                map(&[("connections", map(&[("a", runs("eyes"))]))]),
            ),
        ]);
        b.act("links", "install", args).await.unwrap();
        assert_eq!(b.state().0["w"].grants, []);
    };
    let has = |path: &str, perm: Perm| {
        let (id, path) = ("w".into(), grant(path, perm).path);
        let level = perm.code();
        b.ctl.apply(Op::SetLinkGrant { id, path, level }).unwrap();
    };
    let accepted = |args: Value| {
        let Value::Map(mut args) = args else {
            panic!("a map")
        };
        args.insert("accept".into(), Value::Bool(true));
        Value::Map(args)
    };
    let reads = "read on wy/{site}/downstream/plc";
    let of_w = format!("link w: {reads}");
    let runs_w = "link w: runs other code: package eyes 1.0.0";

    gone();
    named().await;
    let args = as_link("n", sense("eyes", "plc", "1.0.0"));
    assert_eq!(
        b.asks("links", "install_zip", args.clone()).await,
        installs("eyes 1.0.0", &[reads, runs_w, &of_w])
    );
    let done = b.act("links", "install_zip", accepted(args)).await.unwrap();
    let Value::Map(done) = done else {
        panic!("a map")
    };
    let said = text(&done["message"]);
    assert!(said.contains("; links that name it: w"), "{said}");
    for id in ["n", "w"] {
        assert_eq!(b.state().0[id].grants, [grant("plc", Perm::Read)], "{id}");
    }

    // the link has all that the package asks for, or it asks for nothing: it is other code
    let silent = zip("eyes", "1.0.0", PackageKind::Wasm, json!({}), "");
    // a process under the name of the component is asked for in the same way
    let more = json!({
        "requester": [{ "path": "wy/{site}/downstream/plc", "level": "read" }],
        "host": {},
    });
    let process = zip("eyes", "1.0.0", PackageKind::Process, more, "");
    let component = sense("eyes", "plc", "1.0.0");
    for (zip, own) in [
        (component, Some(reads)),
        (silent, None),
        (process, Some(reads)),
    ] {
        gone();
        named().await;
        has("plc", Perm::Write);
        let rows: Vec<&str> = own.into_iter().chain([runs_w]).collect();
        let args = as_link("n", zip);
        assert_eq!(
            b.asks("links", "install_zip", args.clone()).await,
            installs("eyes 1.0.0", &rows)
        );
        b.act("links", "install_zip", accepted(args)).await.unwrap();
        assert_eq!(b.state().0["w"].grants, [grant("plc", Perm::Write)]);
    }

    gone();
    named().await;
    let of_package = format!("package eyes: {reads}");
    assert_eq!(
        b.asks("links", "install_backup", backup.clone()).await,
        restores_link("e", &[&of_package, runs_w, &of_w])
    );
    b.act("links", "install_backup", accepted(backup.clone()))
        .await
        .unwrap();
    assert_eq!(b.state().0["w"].grants, [grant("plc", Perm::Read)]);

    // as another link, with a link here that has the id in the backup
    gone();
    named().await;
    let mut e = b.state().0["w"].clone();
    e.id = "e".into();
    b.ctl.apply(Op::Remove("w".into())).unwrap();
    b.ctl.apply(Op::Install(e)).unwrap();
    let Value::Map(mut as_m) = backup else {
        panic!("a map")
    };
    // the id of a removed process is not used again
    as_m.insert("id".into(), "m".into());
    let (runs_e, of_e) = (
        runs_w.replace("link w", "link e"),
        of_w.replace("link w", "link e"),
    );
    assert_eq!(
        b.asks("links", "install_backup", Value::Map(as_m.clone()))
            .await,
        restores_link("e", &[&of_package, &runs_e, &of_e])
    );
    b.act("links", "install_backup", accepted(Value::Map(as_m)))
        .await
        .unwrap();
    assert_eq!(b.state().0["e"].grants, [grant("plc", Perm::Read)]);
}

/// A link that names the component of a package has params that take no network entry: the install
/// and the restore that bring the package go on, and their results say what was not given.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_right_that_is_not_applied_is_in_the_result() {
    let here = Here::new("asks-not-given");
    let more = json!({ "capabilities": { "net": ["api.example:443"] }, "host": {} });
    let zip = zip("eyes", "1.0.0", PackageKind::Process, more, "");
    let p = here.package(&zip);
    here.link("e", &p, &map(&[]), Vec::new());
    let mut w = here.ctl.registry().links["e"].clone();
    (w.id, w.driver, w.mode) = ("w".into(), "app".into(), Mode::Embedded);
    w.token_hash = String::new();
    w.params = encode_params(&map(&[
        ("component", "eyes".into()),
        ("net", Value::UInt(5)),
    ]))
    .unwrap();
    let b = here.start().await;
    let Value::Map(mut backup) = b.link_backup("e") else {
        panic!("a map")
    };
    backup.insert("id".into(), "m".into());
    let Value::Map(install) = as_link("n", zip) else {
        panic!("a map")
    };
    for (action, mut args, id) in [
        ("install_zip", install, "n"),
        ("install_backup", backup, "m"),
    ] {
        for id in ["e", "n", "w"] {
            if b.ctl.registry().links.contains_key(id) {
                b.ctl.apply(Op::Remove(id.into())).unwrap();
            }
        }
        b.ctl.apply(Op::RemovePackage("eyes".into())).unwrap();
        std::fs::remove_dir_all(b.ctl.packages_root().join("eyes")).unwrap();
        b.ctl.apply(Op::Install(w.clone())).unwrap();
        args.insert("accept".into(), Value::Bool(true));
        let done = b.act("links", action, Value::Map(args)).await.unwrap();
        let Value::Map(done) = done else {
            panic!("a map")
        };
        let said = text(&done["message"]);
        let why = "links that name it: w; the accepted rights were not all applied: ";
        assert!(said.contains(why), "{action}: {said}");
        let (links, packages) = b.state();
        assert!(links.contains_key(id) && packages.contains_key("eyes"));
        assert_eq!(links["w"].params, w.params);
    }
}

/// The backup of a link names a component that the link here does not run: its package asks, as in
/// an edit.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_backup_over_a_link_that_adds_a_component() {
    let here = Here::new("asks-backup-adds");
    let p = here.package(&sense("eyes", "plc", "1.0.0"));
    here.package(&sense("ears", "meter", "1.0.0"));
    here.link("w", &p, &map(&[]), Vec::new());
    let runs = |codes: &[&str]| {
        let on = codes
            .iter()
            .map(|c| (*c, map(&[("component", (*c).into())])));
        map(&[("connections", map(&on.collect::<Vec<_>>()))])
    };
    let mut def = here.ctl.registry().links["w"].clone();
    (def.id, def.driver) = ("v".into(), "wasm".into());
    def.params = encode_params(&runs(&["eyes", "ears"])).unwrap();
    here.ctl.apply(Op::Install(def)).unwrap();
    let b = here.start().await;
    let Value::Map(mut backup) = b.link_backup("v") else {
        panic!("a map")
    };
    let to = |codes: &[&str]| {
        let (id, mode) = ("v".to_owned(), Mode::Embedded);
        let params = encode_params(&runs(codes)).unwrap();
        b.ctl.apply(Op::Update { id, mode, params }).unwrap();
    };
    to(&["eyes"]);
    assert_eq!(
        b.asks("links", "install_backup", Value::Map(backup.clone()))
            .await,
        restores_link(
            "v",
            &[
                "package ears: read on wy/{site}/downstream/meter",
                "runs other code: driver wasm with ears, eyes",
            ]
        )
    );
    backup.insert("accept".into(), Value::Bool(true));
    b.act("links", "install_backup", Value::Map(backup.clone()))
        .await
        .unwrap();
    // it gets what was asked, as from an edit, and a higher grant stays
    assert_eq!(b.state().0["v"].grants, [grant("meter", Perm::Read)]);
    to(&["eyes"]);
    let write = grant("meter", Perm::Write);
    let (id, path, level) = ("v".into(), write.path.clone(), write.perm.code());
    b.ctl.apply(Op::SetLinkGrant { id, path, level }).unwrap();
    b.act("links", "install_backup", Value::Map(backup.clone()))
        .await
        .unwrap();
    assert_eq!(b.state().0["v"].grants, [write]);
    // what it runs already is not asked for
    backup.insert("accept".into(), Value::Bool(false));
    b.act("links", "install_backup", Value::Map(backup))
        .await
        .unwrap();
}

/// An update of a package gives each link that runs its component what it asks for more, beside
/// what the link has from its other packages.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_update_of_one_of_two_components() {
    let here = Here::new("asks-one-of-two");
    let p = here.package(&sense("eyes", "plc", "1.0.0"));
    here.package(&sense("ears", "meter", "1.0.0"));
    let runs = |code: &str| map(&[("component", code.into())]);
    let two = map(&[("a", runs("eyes")), ("b", runs("ears"))]);
    let had = vec![grant("meter", Perm::Read), grant("plc", Perm::Read)];
    here.link("w", &p, &map(&[("connections", two)]), had);
    let b = here.start().await;
    // "v" is on a driver of the build: the update is asked for by its name, as `packages/ears ▸ update` names it
    let Value::Map(all) = decode_params(&b.state().0["w"].params) else {
        panic!("a map")
    };
    let args = map(&[
        ("id", "v".into()),
        ("driver", "wasm".into()),
        ("params", Value::Map(all)),
        ("accept", true.into()),
    ]);
    b.act("links", "install", args).await.unwrap();
    let new = |accept: bool| {
        let Value::Map(mut args) = as_link("v", sense("ears", "pump", "2.0.0")) else {
            panic!("a map")
        };
        args.insert("accept".into(), accept.into());
        Value::Map(args)
    };
    let said = b.asks("links", "install_zip", new(false)).await;
    let asked = "read on wy/{site}/downstream/pump";
    assert_eq!(said, updates("ears 2.0.0", &[asked]));
    b.act("links", "install_zip", new(true)).await.unwrap();
    let mut all = ["meter", "plc", "pump"].map(|p| grant(p, Perm::Read));
    all.sort();
    for id in ["v", "w"] {
        let mut grants = b.state().0[id].grants.clone();
        grants.sort();
        assert_eq!(grants, all, "{id}");
    }
    assert_eq!(b.state().1["ears"].version, "2.0.0");
    // a package that is not here comes with a link of its own, also when a link names it
    let args = map(&[
        ("id", "n".into()),
        ("driver", "wasm".into()),
        (
            "params",
            map(&[("connections", map(&[("a", runs("nose"))]))]),
        ),
    ]);
    b.act("links", "install", args).await.unwrap();
    let nose = as_link("n", sense("nose", "x", "1.0.0"));
    let said = b.asks("links", "install_zip", nose).await;
    assert!(said.contains("wasm"), "{said}");
}

/// An edit onto the component of a package asks what a link of that package asks, and has the
/// package while it is made.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_edit_onto_a_component() {
    let here = Here::new("asks-edit-onto");
    here.package(&sense("eyes", "plc", "1.0.0"));
    here.package(&sense("ears", "meter", "1.0.0"));
    let b = here.start().await;
    let runs = |code: &str| map(&[("component", code.into())]);
    let on = |code: &str| map(&[("connections", map(&[("a", runs(code))]))]);
    let install = map(&[
        ("id", "w".into()),
        ("driver", "wasm".into()),
        ("params", on("own")),
    ]);
    b.act("links", "install", install).await.unwrap();
    let to = |code: &str, accept: bool| map(&[("params", on(code)), ("accept", accept.into())]);
    assert_eq!(
        b.asks("links/w", "update", to("eyes", false)).await,
        "package eyes asks for: read on wy/{site}/downstream/plc. The link stays as it is: read \
         it, then ask again with Accept Requested Rights"
    );
    let held = b.ctl.claim_package("eyes").unwrap();
    held.checking();
    let said = b.asks("links/w", "update", to("eyes", true)).await;
    assert!(said.contains("the update of eyes"), "{said}");
    drop(held);
    let said = b.asks("links/w", "update", to("Eyes", true)).await;
    assert_eq!(said, "no package Eyes: the installed one is eyes");

    let w = || b.state().0["w"].clone();
    // what does not run there is refused; a new link too
    let said = b.asks("links/w", "update", to("misfit", true)).await;
    assert_eq!(said, "misfit does not run here");
    let install = map(&[
        ("id", "v".into()),
        ("driver", "wasm".into()),
        ("params", on("misfit")),
    ]);
    let said = b.asks("links", "install", install).await;
    assert_eq!(said, "misfit does not run here");
    // the params and the rights are one step
    let before = w();
    let refuse = |on| b.ctl.refuses.store(on, std::sync::atomic::Ordering::SeqCst);
    refuse(true);
    let said = b.asks("links/w", "update", to("eyes", true)).await;
    assert!(said.contains("refused by the test"), "{said}");
    refuse(false);
    assert_eq!(w(), before);

    b.act("links/w", "update", to("eyes", true)).await.unwrap();
    assert_eq!(w().grants, [grant("plc", Perm::Read)]);
    // what it runs already, and what it has already, is not asked for
    b.act("links/w", "update", to("eyes", false)).await.unwrap();
    b.act("links/w", "update", to("own", false)).await.unwrap();
    let back = |rev: u32| map(&[("rev", Value::UInt(rev.into()))]);
    b.act("links/w", "rollback", back(2)).await.unwrap();
    let eyes = encode_params(&on("eyes")).unwrap();
    assert_eq!(w().params, eyes);
    // nor is it there before the answer when an earlier revision names it
    let path = "wy/{site}/downstream/plc".to_owned();
    b.act("links/w", "update", to("own", false)).await.unwrap();
    let (id, level) = ("w".to_owned(), Perm::None.code());
    b.ctl.apply(Op::SetLinkGrant { id, path, level }).unwrap();
    let said = b.asks("links/w", "rollback", back(2)).await;
    assert!(said.starts_with("package eyes asks for"), "{said}");
}

/// Two operations on two packages that one link runs do not have it at once.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_operation_on_the_packages_of_a_link() {
    let here = Here::new("asks-one-at-a-time");
    let p = here.package(&sense("eyes", "plc", "1.0.0"));
    here.package(&sense("ears", "meter", "1.0.0"));
    here.package(&sense("nose", "x", "1.0.0"));
    let runs = |code: &str| map(&[("component", code.into())]);
    let two = map(&[("a", runs("eyes")), ("b", runs("ears"))]);
    let has = vec![grant("plc", Perm::Read), grant("meter", Perm::Read)];
    here.link("w", &p, &map(&[("connections", two)]), has);
    let b = here.start().await;
    for (held, other) in [("eyes", "ears"), ("ears", "eyes")] {
        let claim = b.ctl.claim_package(held).unwrap();
        claim.checking();
        let Err(e) = b.ctl.claim_package(other) else {
            panic!("{other} while {held} is checked")
        };
        assert!(e.message.contains(&format!("the update of {held}")), "{e}");
        // one that shares no link with it
        drop(b.ctl.claim_package("nose").unwrap());
        drop(claim);
        drop(b.ctl.claim_package(other).unwrap());
    }
    // one operation on both
    let both = ["eyes", "ears"].map(str::to_owned).into();
    drop(b.ctl.claim_packages(&both).unwrap());

    // the backup as a new link: what each package asks for beside its own is said by its name
    let Value::Map(mut file) = b.link_backup("w") else {
        panic!("a map")
    };
    file.insert("id".into(), "v".into());
    let said = b.asks("links", "install_backup", Value::Map(file)).await;
    let ears = "package ears: read on wy/{site}/downstream/meter";
    assert!(said.contains(ears), "{said}");

    // what a package asks for that cannot be read is not known, its serial ports neither
    let ears = b.ctl.registry().packages["ears"].clone();
    let dir = packages::dir(&b.ctl.packages_root(), &ears);
    std::fs::remove_file(dir.join(packages::MANIFEST)).unwrap();
    let Value::Map(mut file) = b.link_backup("w") else {
        panic!("a map")
    };
    file.insert("id".into(), "v".into());
    let said = b.asks("links", "install_backup", Value::Map(file)).await;
    let ports = "package ears: which params of a connection hold a serial port";
    assert!(said.contains(ports), "{said}");
}

/// `upstream ▸ add_output` of a driver on a package: the same asks, also when it is not known
/// which params hold an address.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_output_by_the_name_of_its_package() {
    let here = Here::new("asks-output");
    here.package(&zip(
        "uplink-mqtt",
        "1.0.0",
        PackageKind::Wasm,
        json!({ "capabilities": { "net": ["broker.example:8883"] } }),
        "marks:unread",
    ));
    let b = here.start().await;
    let args = |accept: bool| {
        map(&[
            ("name", "up".into()),
            ("driver", "pkg:uplink-mqtt".into()),
            ("accept", accept.into()),
        ])
    };
    assert_eq!(
        b.asks("upstream", "add_output", args(false)).await,
        installs_by_driver("uplink-mqtt", &["network broker.example:8883", UNREAD])
    );
    b.act("upstream", "add_output", args(true)).await.unwrap();
    assert!(b.state().0.contains_key("up"));
}

/// The manifest of a package cannot be read, so nobody knows what it asks for: no link is made.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_driver_whose_package_has_no_manifest() {
    let here = Here::new("asks-driver-manifest");
    let p = here.package(&relay(1));
    let dir = packages::dir(&here.ctl.packages_root(), &p);
    std::fs::remove_file(dir.join(packages::MANIFEST)).unwrap();
    let b = here.start().await;
    let args = map(&[
        ("id", "r".into()),
        ("driver", "pkg:relay".into()),
        ("accept", Value::Bool(true)),
    ]);
    let said = b.asks("links", "install", args).await;
    assert_eq!(said, "package relay: no manifest");
}

/// The addresses in the connections of a driver component: by themselves when the component here
/// tells them, else by the name of the connection.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_addresses_in_the_connections_of_a_backup() {
    let here = Here::new("asks-connections");
    let params = |host: &str| map(&[("connections", map(&[("a", map(&[("host", host.into())]))]))]);
    for name in ["probe", "cold"] {
        let p = here.package(&zip(name, "1.0.0", PackageKind::Wasm, json!({}), ""));
        here.link(name, &p, &params("10.0.0.9"), Vec::new());
    }
    let b = here.start().await;
    let links = ["probe", "cold"].map(|id| b.link_backup(id));
    let broker = b.backup(&[SectionName::Control]).await;
    for id in ["probe", "cold"] {
        let (id, mode) = (id.to_owned(), Mode::Embedded);
        let params = encode_params(&params("10.0.0.1")).unwrap();
        b.ctl.apply(Op::Update { id, mode, params }).unwrap();
    }
    let untold = "network: the addresses that its connections name, which are not listed here: a";
    let [probe, cold] = links;
    assert_eq!(
        b.asks("links", "install_backup", probe).await,
        restores_link("probe", &["network udp:10.0.0.9:161"])
    );
    assert_eq!(
        b.asks("links", "install_backup", cold).await,
        restores_link("cold", &[untold])
    );
    let replace = restore(&broker, "replace", &[SectionName::Control]);
    assert_eq!(
        b.asks("backups", "restore_apply", replace).await,
        restores_broker(&[
            &format!("link cold: {untold}"),
            "link probe: network udp:10.0.0.9:161",
        ])
    );
}

/// The backup of a link names another component than the link here, under its own id or another
/// one: the row says what runs.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn other_code_in_the_backup_of_a_link() {
    let here = Here::new("asks-other-code");
    let p = here.package(&probe("1.0.0", "host"));
    here.link("p", &p, &map(&[]), Vec::new());
    let of = here.ctl.registry().links["p"].clone();
    let runs = |code: &str| {
        let connection = map(&[("component", code.into())]);
        encode_params(&map(&[("connections", map(&[("a", connection)]))])).unwrap()
    };
    for (id, code) in [("w", "second"), ("x", "first"), ("y", "second")] {
        let def = LinkDef {
            id: id.into(),
            driver: "wasm".into(),
            params: runs(code),
            ..of.clone()
        };
        here.ctl.apply(Op::Install(def)).unwrap();
    }
    let b = here.start().await;
    let Value::Map(file) = b.link_backup("w") else {
        panic!("a map")
    };
    let to = |id: &str| {
        let mut args = file.clone();
        args.insert("id".into(), id.into());
        Value::Map(args)
    };
    let (id, mode, params) = ("w".into(), Mode::Embedded, runs("first"));
    b.ctl.apply(Op::Update { id, mode, params }).unwrap();
    let other = restores_link("w", &["runs other code: driver wasm with second"]);
    for id in ["w", "x"] {
        assert_eq!(b.asks("links", "install_backup", to(id)).await, other);
    }
    // the same component asks for nothing
    b.act("links", "install_backup", to("y")).await.unwrap();
}

/// A backup puts a component that the link runs in another place too: into a connection that had
/// none, or as the link's own code. A connection that is new here is no other code.
#[test]
fn a_component_in_a_place_that_had_none_is_other_code() {
    let reach = |own: Option<&str>, connections: &[(&str, &str)]| {
        let of = |code: &str| match code {
            "" => map(&[("net", "one:1".into())]),
            c => map(&[("component", c.into())]),
        };
        let all: Vec<_> = connections.iter().map(|(n, c)| (*n, of(c))).collect();
        let mut params = vec![("connections", map(&all))];
        params.extend(own.map(|c| ("component", c.into())));
        let def = LinkDef {
            id: "w".into(),
            driver: "wasm".into(),
            mode: Mode::Embedded,
            params: encode_params(&map(&params)).unwrap(),
            token_hash: String::new(),
            rev: 1,
            origin: Origin::Runtime,
            created: 1,
            display: None,
            granted: None,
            log_level: None,
            grants: Vec::new(),
            host: None,
        };
        let known = params_reach::Known {
            drivers: &["wasm"],
            typed: &|_, _| Typed::Nothing,
            ports: &|_| false,
        };
        params_reach::ParamsReach::of(&def, known).unwrap()
    };
    let old = reach(Some("first"), &[("a", "second"), ("b", "")]);
    for (own, connections, other) in [
        (Some("first"), &[("a", "second"), ("b", "")][..], false),
        (Some("first"), &[("a", "second"), ("b", "first")], true),
        (Some("second"), &[("a", "second"), ("b", "")], true),
        (Some("first"), &[("a", "second"), ("c", "first")], false),
        // code that goes is none that comes
        (None, &[("a", "")], false),
    ] {
        let new = reach(own, connections);
        assert_eq!(new.runs_other_than(&old), other, "{own:?} {connections:?}");
    }
}

/// Two components that the link runs change places in a backup: the row says what runs, and each
/// network entry is named with the component that gets it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn components_that_change_places_in_the_backup_of_a_link() {
    let here = Here::new("asks-swapped");
    let p = here.package(&probe("1.0.0", "host"));
    here.link("p", &p, &map(&[]), Vec::new());
    let runs = |a: &str, b: &str| {
        let connection = |code: &str, net: &str| {
            let of = map(&[("component", code.into()), ("net", net.into())]);
            (net.replace(':', "-"), of)
        };
        let all = [connection(a, "one:1"), connection(b, "two:2")];
        let all = Value::Map(all.into());
        encode_params(&map(&[("connections", all)])).unwrap()
    };
    let def = LinkDef {
        id: "w".into(),
        driver: "wasm".into(),
        params: runs("second", "first"),
        ..here.ctl.registry().links["p"].clone()
    };
    here.ctl.apply(Op::Install(def)).unwrap();
    let b = here.start().await;
    let backup = b.link_backup("w");
    let networks = "network one:1 for component second; network two:2 for component first";
    assert_eq!(
        b.asks("links", "install_backup", backup.clone()).await,
        restores_link("w", &[networks])
    );
    let (id, mode, params) = ("w".into(), Mode::Embedded, runs("first", "second"));
    b.ctl.apply(Op::Update { id, mode, params }).unwrap();
    let other = "runs other code: driver wasm with first, second";
    assert_eq!(
        b.asks("links", "install_backup", backup).await,
        restores_link("w", &[other, networks])
    );
}

/// A new link of a driver component: the params that hold an address are in the refusal, also
/// when a version of the package is here.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_marks_of_a_new_link() {
    let host = "it may send to the address that a person enters in host";
    for (n, (marks, ask)) in [("host", host), ("unread", UNREAD)].into_iter().enumerate() {
        let b = Here::new(&format!("asks-new-marks-{n}")).start().await;
        let new = |id: &str| as_link(id, probe("1.0.0", marks));
        let refused = installs("probe 1.0.0", &[ask]);
        assert_eq!(b.asks("links", "install_zip", new("p")).await, refused);
        let Value::Map(mut args) = new("p") else {
            panic!("a map")
        };
        args.insert("accept".into(), Value::Bool(true));
        b.act("links", "install_zip", Value::Map(args))
            .await
            .unwrap();
        assert_eq!(b.asks("links", "install_zip", new("q")).await, refused);
    }
}

/// The marked params of a package that a backup brings, and that they are not known.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_marks_of_a_package_in_a_backup() {
    let host = "it may send to the address that a person enters in host";
    for (n, (marks, ask)) in [("host", host), ("unread", UNREAD)].into_iter().enumerate() {
        let here = Here::new(&format!("asks-backup-marks-{n}"));
        let p = here.package(&probe("1.0.0", marks));
        here.link("p", &p, &map(&[]), Vec::new());
        let b = here.start().await;
        let link = b.link_backup("p");
        let packages = [SectionName::Packages];
        let broker = b.backup(&packages).await;
        b.ctl.apply(Op::Remove("p".into())).unwrap();
        b.ctl.apply(Op::RemovePackage("probe".into())).unwrap();
        std::fs::remove_dir_all(b.ctl.packages_root().join("probe")).unwrap();
        let ask = format!("package probe: {ask}");
        assert_eq!(
            b.asks("links", "install_backup", link).await,
            restores_link("p", &[&ask])
        );
        let replace = restore(&broker, "replace", &packages);
        assert_eq!(
            b.asks("backups", "restore_apply", replace).await,
            restores_broker(&[&ask])
        );
    }
}

/// The params of a link cannot be read, so nobody knows what they open.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn params_that_cannot_be_read() {
    let here = Here::new("asks-unread");
    let p = here.package(&relay(1));
    here.link("r", &p, &map(&[("net", Value::UInt(5))]), Vec::new());
    let b = here.start().await;
    let next = json!({ "capabilities": { "net": ["api.example:443"] }, "host": {} });
    let next = zip("relay", "1.1.0", PackageKind::Process, next, "");
    assert_eq!(
        b.asks("links", "install_zip", as_link("r", next.clone()))
            .await,
        updates("relay 1.1.0", &["network api.example:443"])
    );
    let link = b.link_backup("r");
    let broker = b.backup(&[SectionName::Control]).await;

    // accepted: the entry has no place, and nothing of the update begins
    let Value::Map(mut args) = as_link("r", next) else {
        panic!("a map")
    };
    args.insert("accept".to_owned(), Value::Bool(true));
    let before = b.state();
    let said = b.act("links", "install_zip", Value::Map(args)).await;
    let why = "link r: params: net: expected text; correct them before the update";
    assert_eq!(said.unwrap_err(), why);
    assert_eq!(b.state(), before);

    b.ctl.apply(Op::Remove("r".into())).unwrap();
    assert_eq!(
        b.asks("links", "install_backup", link).await,
        restores_link(
            "r",
            &[
                "package relay: network api.example:443",
                "network: net: expected text",
            ],
        )
    );
    let replace = restore(&broker, "replace", &[SectionName::Control]);
    assert_eq!(
        b.asks("backups", "restore_apply", replace).await,
        restores_broker(&["link r: params: net: expected text"])
    );
}

const UNREAD: &str = "which params of a connection hold an address it may send to is not known: \
                      it does not describe itself";

/// Another version of a driver component marks other params: an update and the way back.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn other_marks_in_an_update_and_in_a_rollback() {
    // the marks of the version here, of the other one, and what is asked for the other one
    for (n, (here_marks, other, ask)) in [
        (
            "host gateway",
            "host proxy",
            "it may send to the address that a person enters in proxy",
        ),
        ("host", "unread", UNREAD),
    ]
    .into_iter()
    .enumerate()
    {
        let here = Here::new(&format!("asks-marks-{n}"));
        let p = here.package(&probe("1.0.0", here_marks));
        here.link("p", &p, &map(&[]), Vec::new());
        let b = here.start().await;
        let new = as_link("p", probe("2.0.0", other));
        assert_eq!(
            b.asks("links", "install_zip", new).await,
            updates("probe 2.0.0", &[ask])
        );

        let here = Here::new(&format!("asks-marks-back-{n}"));
        let kept = here.package(&probe("1.0.0", other));
        let mut p = here.package(&probe("2.0.0", here_marks));
        p.previous = Some(Box::new(PreviousDef {
            def: kept,
            keep_until: u64::MAX,
            replaced: 1,
            changes_state: false,
            points: Vec::new(),
        }));
        here.ctl.apply(Op::PutPackage(p.clone())).unwrap();
        here.link("p", &p, &map(&[]), Vec::new());
        let b = here.start().await;
        assert_eq!(
            b.asks("packages/probe", "rollback", map(&[])).await,
            rolls_back("probe 1.0.0", ask)
        );
    }
}

/// The rollback of the health check has nobody to ask: it goes on when the data of the links comes
/// back from their restore points, else the new version stays and the report says the ask.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_rollback_with_nobody_to_ask() {
    for point in [true, false] {
        let here = Here::new(&format!("asks-health-{point}"));
        let p = here.package(&probe("1.0.0", "gateway"));
        here.link("p", &p, &map(&[]), Vec::new());
        let b = here.start().await;
        let Value::Map(mut args) = as_link("p", probe("2.0.0", "proxy")) else {
            panic!("a map")
        };
        // no link answers in this test, so the check ends with a rollback
        args.extend([
            ("accept".to_owned(), Value::Bool(true)),
            ("restore_point".to_owned(), Value::Bool(point)),
            ("auto_rollback_s".to_owned(), Value::UInt(1)),
        ]);
        b.act("links", "install_zip", Value::Map(args))
            .await
            .unwrap();
        let (version, report) = b.checked("probe").await;
        match point {
            true => {
                assert_eq!(version, "1.0.0");
                assert_eq!(report.result, UpdateResult::RolledBack, "{}", report.reason);
            }
            false => {
                assert_eq!(version, "2.0.0");
                assert_eq!(report.result, UpdateResult::Failed, "{}", report.reason);
                let ask = "it may send to the address that a person enters in gateway";
                let asks = rolls_back("probe 1.0.0", ask);
                let end = format!("; the rollback failed: {asks}");
                assert!(report.reason.ends_with(&end), "{}", report.reason);
            }
        }
    }
}

/// `use_package`, both ways, for a driver of the framework and for a portable app.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_other_form_of_a_driver_and_of_an_app() {
    let here = Here::new("asks-forms");
    let on_plc = json!([{ "path": "wy/{site}/downstream/plc", "level": "write" }]);
    let on_meter = json!([{ "path": "wy/{site}/downstream/meter", "level": "read" }]);
    let driver_process = json!({ "requester": on_meter, "host": { "listen": true } });
    let driver_component = json!({
        "capabilities": { "net": ["udp:10.0.0.0/8:161"], "serial": 1 }, "requester": on_plc,
    });
    let app_process = json!({
        "capabilities": { "net": ["api.example:443", "udp:bind:162"], "serial": 2 }, "host": {},
    });
    let app_component = json!({
        "capabilities": { "net": ["api.example:443"] }, "requester": on_plc,
    });
    let component = PackageKind::Wasm;
    let process = PackageKind::Process;
    let [snmp, snmp_wasm, telegram_process, telegram] = [
        ("snmp", process, driver_process, ""),
        ("snmp-wasm", component, driver_component, "marks:host"),
        ("telegram-process", process, app_process, ""),
        ("telegram", component, app_component, ""),
    ]
    .map(|(name, kind, more, marks)| here.package(&zip(name, "1.0.0", kind, more, marks)));
    for (id, p) in [
        ("driver-process", &snmp),
        ("driver-component", &snmp_wasm),
        ("app-process", &telegram_process),
        ("app-component", &telegram),
    ] {
        let params = map(&[("dirs", "/nowhere/a".into())]);
        here.link(id, p, &params, Vec::new());
    }
    let b = here.start().await;
    for (id, to, asks) in [
        (
            "driver-process",
            "snmp-wasm",
            &[
                "write on wy/{site}/downstream/plc",
                "network udp:10.0.0.0/8:161",
                "1 serial port",
                "it may send to the address that a person enters in host",
            ][..],
        ),
        (
            "driver-component",
            "snmp",
            &[
                "read on wy/{site}/downstream/meter",
                "binding a TCP port",
                "the network of this host: as a process the link has no net list. It may send to \
                 any address, also to those that came with an import",
            ],
        ),
        (
            "app-process",
            "telegram",
            &[
                "write on wy/{site}/downstream/plc",
                "network api.example:443",
            ],
        ),
        (
            "app-component",
            "telegram-process",
            &[
                "network api.example:443",
                "network udp:bind:162",
                "2 serial ports",
                "the network of this host: as a process the link is not limited by the broker, \
                 only its own code keeps to its net list",
            ],
        ),
    ] {
        let path = format!("links/{id}");
        let args = map(&[("package", to.into())]);
        assert_eq!(b.asks(&path, "use_package", args).await, moves(to, asks));
    }
}

/// `meter`, a driver component that asks for `serial` ports.
fn meter(version: &str, serial: u32, marks: &str) -> Vec<u8> {
    let more = json!({ "capabilities": { "serial": serial } });
    let marks = format!("marks:{marks}");
    zip("meter", version, PackageKind::Wasm, more, &marks)
}

const PORT_UNREAD: &str = "which params of a connection hold a serial port it may open is not \
                           known: it does not describe itself";

/// The serial ports of a driver component (ADR 0086, step 4): how many, and the params that name
/// them. The same marks are no news, another one is, and so is a larger count.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_serial_ports_of_a_component_installed_updated_and_rolled_back() {
    let port = "each connection may open the serial port that a person enters in port";
    for (n, (marks, asks)) in [
        ("/port", &["1 serial port", port][..]),
        ("unread", &["1 serial port", UNREAD, PORT_UNREAD]),
    ]
    .into_iter()
    .enumerate()
    {
        let b = Here::new(&format!("asks-ports-new-{n}")).start().await;
        let new = as_link("m", meter("1.0.0", 1, marks));
        assert_eq!(
            b.asks("links", "install_zip", new).await,
            installs("meter 1.0.0", asks)
        );
    }
    let line = "each connection may open the serial port that a person enters in line";
    for (n, (serial, marks, asks)) in [
        (1, "/port /line", &[line][..]),
        (2, "/port", &["2 serial ports"]),
        (1, "unread", &[PORT_UNREAD, UNREAD]),
    ]
    .into_iter()
    .enumerate()
    {
        let here = Here::new(&format!("asks-ports-{n}"));
        let p = here.package(&meter("1.0.0", 1, "/port"));
        here.link("m", &p, &map(&[]), Vec::new());
        let b = here.start().await;
        let new = as_link("m", meter("2.0.0", serial, marks));
        assert_eq!(
            b.asks("links", "install_zip", new).await,
            updates("meter 2.0.0", asks)
        );
    }

    let here = Here::new("asks-ports-back");
    let kept = here.package(&meter("1.0.0", 1, "/line"));
    let mut p = here.package(&meter("2.0.0", 1, "/port"));
    p.previous = Some(Box::new(PreviousDef {
        def: kept,
        keep_until: u64::MAX,
        replaced: 1,
        changes_state: false,
        points: Vec::new(),
    }));
    here.ctl.apply(Op::PutPackage(p.clone())).unwrap();
    here.link("m", &p, &map(&[]), Vec::new());
    let b = here.start().await;
    assert_eq!(
        b.asks("packages/meter", "rollback", map(&[])).await,
        rolls_back("meter 1.0.0", line)
    );
}

/// The serial ports in the connections of a driver component: by themselves when the component here
/// tells them, else by the name of the connection.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_serial_ports_in_the_connections_of_a_backup() {
    let here = Here::new("asks-port-connections");
    let params = |port: &str| map(&[("connections", map(&[("a", map(&[("port", port.into())]))]))]);
    for name in ["meter", "cold-ports"] {
        let more = json!({ "capabilities": { "serial": 1 } });
        let p = here.package(&zip(name, "1.0.0", PackageKind::Wasm, more, ""));
        here.link(name, &p, &params("/dev/ttyUSB0"), Vec::new());
    }
    let b = here.start().await;
    let links = ["meter", "cold-ports"].map(|id| b.link_backup(id));
    let broker = b.backup(&[SectionName::Control]).await;
    for id in ["meter", "cold-ports"] {
        let (id, mode) = (id.to_owned(), Mode::Embedded);
        let params = encode_params(&params("/dev/ttyS1")).unwrap();
        b.ctl.apply(Op::Update { id, mode, params }).unwrap();
    }
    let untold = [
        "network: the addresses that its connections name, which are not listed here: a",
        "serial ports: those that its connections name, which are not listed here: a",
    ];
    let [meter, cold] = links;
    assert_eq!(
        b.asks("links", "install_backup", meter).await,
        restores_link("meter", &["serial port /dev/ttyUSB0"])
    );
    assert_eq!(
        b.asks("links", "install_backup", cold).await,
        restores_link("cold-ports", &untold)
    );
    let replace = restore(&broker, "replace", &[SectionName::Control]);
    assert_eq!(
        b.asks("backups", "restore_apply", replace).await,
        restores_broker(&[
            &format!("link cold-ports: {}", untold[0]),
            &format!("link cold-ports: {}", untold[1]),
            "link meter: serial port /dev/ttyUSB0",
        ])
    );
}

/// The package comes with the backup in other bytes: nobody here can tell what its connections
/// name. Of serial ports it is said for the package whose manifest asks for some.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_serial_ports_of_a_component_that_comes_with_a_backup() {
    let here = Here::new("asks-port-package");
    let p = here.package(&meter("1.0.0", 1, "/port"));
    let conn = map(&[("a", map(&[("port", "/dev/ttyUSB0".into())]))]);
    here.link("m", &p, &map(&[("connections", conn.clone())]), Vec::new());
    let p = here.package(&probe("1.0.0", "host"));
    here.link("p", &p, &map(&[("connections", conn)]), Vec::new());
    let b = here.start().await;
    let all = [SectionName::Control, SectionName::Packages];
    let [link, without] = ["m", "p"].map(|id| b.link_backup(id));
    let broker = b.backup(&all).await;
    for (id, package) in [("m", "meter"), ("p", "probe")] {
        b.ctl.apply(Op::Remove(id.into())).unwrap();
        b.ctl.apply(Op::RemovePackage(package.into())).unwrap();
        std::fs::remove_dir_all(b.ctl.packages_root().join(package)).unwrap();
    }
    let own =
        "package meter: 1 serial port; package meter: each connection may open the serial port \
               that a person enters in port; ";
    let ports = "serial ports: those that its connections name, which are not listed here: a";
    let said = b.asks("links", "install_backup", link).await;
    assert!(said.contains(own), "{said}");
    assert!(said.contains(ports), "{said}");
    let said = b.asks("links", "install_backup", without).await;
    assert!(said.contains("network: the addresses"), "{said}");
    assert!(!said.contains("serial"), "{said}");
    let replace = restore(&broker, "replace", &all);
    let said = b.asks("backups", "restore_apply", replace).await;
    assert!(said.contains(own), "{said}");
    assert!(said.contains(&format!("link m: {ports}")), "{said}");
    assert!(said.contains("link p: network: the addresses"), "{said}");
    assert!(!said.contains("link p: serial"), "{said}");
}

/// The same package, whose component does not describe itself.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_unknown_serial_ports_of_a_package_in_a_backup() {
    let here = Here::new("asks-port-unread");
    here.package(&meter("1.0.0", 1, "unread"));
    let b = here.start().await;
    let packages = [SectionName::Packages];
    let broker = b.backup(&packages).await;
    b.ctl.apply(Op::RemovePackage("meter".into())).unwrap();
    std::fs::remove_dir_all(b.ctl.packages_root().join("meter")).unwrap();
    let said = b
        .asks(
            "backups",
            "restore_apply",
            restore(&broker, "replace", &packages),
        )
        .await;
    let asks = ["1 serial port", UNREAD, PORT_UNREAD].map(|a| format!("package meter: {a}"));
    let asks: Vec<&str> = asks.iter().map(String::as_str).collect();
    assert_eq!(said, restores_broker(&asks));
}

/// `use_package` for a driver with serial ports: the component has those that a person entered, the
/// process has all of the host.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_other_form_of_a_driver_with_serial_ports() {
    let here = Here::new("asks-port-forms");
    let process = json!({ "host": { "serial_ports": true } });
    let component = json!({ "capabilities": { "serial": 1 } });
    let mut process = here.package(&zip("mbus", "1.0.0", PackageKind::Process, process, ""));
    let component = here.package(&zip(
        "mbus-wasm",
        "1.0.0",
        PackageKind::Wasm,
        component,
        "marks:/port",
    ));
    // also from the project, whose packages get their host with nobody asked elsewhere
    process.official = true;
    here.ctl.apply(Op::PutPackage(process.clone())).unwrap();
    let params = map(&[("serial", "bus=/dev/ttyUSB0".into())]);
    here.link("component", &component, &params, Vec::new());
    here.link("process", &process, &map(&[]), Vec::new());
    let b = here.start().await;
    let to = |p: &str| map(&[("package", p.into())]);
    assert_eq!(
        b.asks("links/component", "use_package", to("mbus")).await,
        moves(
            "mbus",
            &[
                "serial ports of this host",
                "the network of this host: as a process the link has no net list. It may send to \
                 any address, also to those that came with an import",
            ]
        )
    );
    let port = "each connection may open the serial port that a person enters in port";
    assert_eq!(
        b.asks("links/process", "use_package", to("mbus-wasm"))
            .await,
        moves("mbus-wasm", &["1 serial port", port])
    );
}

/// The mark of an address for TCP, as a component gives it.
const TCP_HOST: &str = "it may send to the address that a person enters in host (tcp to the port \
                        in port, default 102)";

/// A driver component that opens TCP connections names the param of the address and the port. An
/// update that makes a TCP address of one for datagrams asks again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_tcp_address_of_a_component_installed_and_updated() {
    let tcp = "host (tcp to the port in port, default 102);";
    let b = Here::new("asks-tcp").start().await;
    assert_eq!(
        b.asks("links", "install_zip", as_link("p", probe("1.0.0", tcp)))
            .await,
        installs("probe 1.0.0", &[TCP_HOST])
    );
    let here = Here::new("asks-tcp-update");
    let udp = "host (udp to the port in port, default 102);";
    let p = here.package(&probe("1.0.0", udp));
    here.link("p", &p, &map(&[]), Vec::new());
    let b = here.start().await;
    let said = b
        .asks("links", "install_zip", as_link("p", probe("2.0.0", tcp)))
        .await;
    assert!(said.contains(TCP_HOST), "{said}");
}

/// Who accepts what a move names gets the link on the other form; marks that nobody can read are
/// named too.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_move_goes_on_when_it_is_accepted() {
    let (component, process) = (PackageKind::Wasm, PackageKind::Process);
    let caps = json!({ "capabilities": { "serial": 1 } });
    let host = "it may send to the address that a person enters in host";
    for (n, (marks, asks)) in [
        ("marks:host", &["1 serial port", host][..]),
        (
            "marks:host (tcp to the port in port, default 102);",
            &["1 serial port", TCP_HOST],
        ),
        ("marks:unread", &["1 serial port", UNREAD, PORT_UNREAD]),
    ]
    .into_iter()
    .enumerate()
    {
        let here = Here::new(&format!("asks-move-{n}"));
        let p = here.package(&zip("snmp", "1.0.0", process, json!({ "host": {} }), ""));
        here.package(&zip("snmp-wasm", "1.0.0", component, caps.clone(), marks));
        here.link("s", &p, &map(&[]), Vec::new());
        let b = here.start().await;
        let to = |accept: bool| map(&[("package", "snmp-wasm".into()), ("accept", accept.into())]);
        assert_eq!(
            b.asks("links/s", "use_package", to(false)).await,
            moves("snmp-wasm", asks)
        );
        b.act("links/s", "use_package", to(true)).await.unwrap();
        assert_eq!(b.ctl.registry().links["s"].driver, "pkg:snmp-wasm");
    }
}

/// A package of the project asks for all that a link gets with it, also for what the list of this
/// broker names.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_package_of_the_project_names_what_it_reaches_on_the_host() {
    let here = Here::new("asks-official");
    let process = |v, host| {
        zip(
            "modbus",
            v,
            PackageKind::Process,
            json!({ "host": host }),
            "",
        )
    };
    let p = here.package(&process("1.0.0", json!({})));
    here.link("m", &p, &map(&[]), Vec::new());
    let mut new = here.package(&process("2.0.0", json!({ "listen": true })));
    new.official = true;
    assert!(crate::official::host_unasked(&new).listen);
    let links = [here.ctl.registry().links["m"].clone()];
    let marks = params_reach::Marks::default();
    let asks = here
        .ctl
        .asks_of_change(&links, Some(&p), &new, None, marks)
        .await;
    assert_eq!(asks.unwrap().words(), ["binding a TCP port"]);
}

/// The same through the action: a form of the project's names what it reaches on the host.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_move_to_a_package_of_the_project_names_what_it_reaches_on_the_host() {
    let here = Here::new("asks-move-official");
    let (component, process) = (PackageKind::Wasm, PackageKind::Process);
    let on = here.package(&zip("snmp-wasm", "1.0.0", component, json!({}), ""));
    let host = json!({ "host": { "listen": true } });
    let mut to = here.package(&zip("snmp", "1.0.0", process, host, ""));
    to.official = true;
    here.ctl.apply(Op::PutPackage(to)).unwrap();
    here.link("s", &on, &map(&[]), Vec::new());
    let b = here.start().await;
    let network = Ask::HostNetwork { net_list: false }.words();
    assert_eq!(
        b.asks("links/s", "use_package", map(&[("package", "snmp".into())]))
            .await,
        moves("snmp", &["binding a TCP port", &network])
    );
}

/// A new link on another version of a package that links run: one refusal names what the new link
/// gets and what each of them gets with it, and one `accept` is for all of it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_link_that_brings_another_version_for_the_others() {
    let here = Here::new("asks-over");
    let p = here.package(&relay(1));
    let on = |dirs: &str| map(&[("net", "api.example:443".into()), ("dirs", dirs.into())]);
    here.link("a", &p, &on("/nowhere/a"), Vec::new());
    here.link("b", &p, &on("/nowhere/b"), vec![grant("plc", Perm::Write)]);
    let b = here.start().await;
    let of_a = [
        "link a: write on wy/{site}/downstream/plc",
        "link a: read on wy/{site}/downstream/meter",
        "link a: network udp:bind:162",
        "link a: network udp:10.0.0.0/8:161",
        "link a: serial ports of this host",
        "link a: binding a TCP port",
        "link a: reading and writing the directories in dirs",
        "link a: reading and writing /nowhere/a",
    ];
    let of_b = [
        "link b: read on wy/{site}/downstream/meter",
        "link b: network udp:bind:162",
        "link b: network udp:10.0.0.0/8:161",
        "link b: serial ports of this host",
        "link b: binding a TCP port",
        "link b: reading and writing the directories in dirs",
        "link b: reading and writing /nowhere/b",
    ];
    let own = [
        "network api.example:443, udp:bind:162, udp:10.0.0.0/8:161",
        "2 serial ports",
        "write on wy/{site}/downstream/plc",
        "read on wy/{site}/downstream/meter",
        "serial ports of this host",
        "binding a TCP port",
        "reading and writing the directories in dirs",
    ];
    let ports = ["link a: 2 serial ports", "link b: 2 serial ports"];
    let all = [&own[..], &of_a, &of_b, &ports].concat();
    assert_eq!(
        b.asks("links", "install_zip", as_link("new", relay(2)))
            .await,
        installs("relay 2.0.0", &all)
    );
    // with `accept` each link has what its rows name, beside what it had
    let Value::Map(mut args) = as_link("new", relay(2)) else {
        panic!("a map")
    };
    args.insert("accept".into(), Value::Bool(true));
    b.act("links", "install_zip", Value::Map(args))
        .await
        .unwrap();
    let (links, packages) = b.state();
    let host = crate::official::host_asked(&packages["relay"]);
    for id in ["a", "b", "new"] {
        let l = &links[id];
        let mut grants = l.grants.clone();
        grants.sort_by(|a, b| a.path.cmp(&b.path));
        let both = [grant("meter", Perm::Read), grant("plc", Perm::Write)];
        assert_eq!(grants, both, "{id}");
        assert_eq!(l.host.as_ref(), Some(&host), "{id}");
        let Value::Map(params) = decode_params(&l.params) else {
            panic!("a map")
        };
        let net = "api.example:443,udp:bind:162,udp:10.0.0.0/8:161";
        assert_eq!(params["net"], Value::from(net), "{id}");
    }

    // the marks of the new version, for a link that runs and has nothing else to be asked
    let here = Here::new("asks-over-marks");
    let p = here.package(&probe("1.0.0", "host"));
    here.link("p", &p, &map(&[]), Vec::new());
    let b = here.start().await;
    let new = || as_link("new", probe("2.0.0", "host proxy"));
    assert_eq!(
        b.asks("links", "install_zip", new()).await,
        installs(
            "probe 2.0.0",
            &[
                "it may send to the address that a person enters in host, proxy",
                "link p: it may send to the address that a person enters in proxy",
            ]
        )
    );
    let Value::Map(mut args) = new() else {
        panic!("a map")
    };
    args.insert("accept".into(), Value::Bool(true));
    b.act("links", "install_zip", Value::Map(args))
        .await
        .unwrap();
    let (links, packages) = b.state();
    assert!(links.contains_key("new"));
    assert_eq!(packages["probe"].version, "2.0.0");
}
