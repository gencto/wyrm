//! The `enip` driver against its in-process Logix-like simulator, through
//! the real wire format (`TestHarness`: in-memory Zenoh session, TCP to
//! the simulator on loopback). Every test runs with the driver compiled in
//! and with the driver as a WebAssembly component (ADR 0086), from one
//! body. The component is built here; its tests skip when the target
//! wasm32-unknown-unknown is missing.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use std::time::Duration;
use wyrm_core::{Perm, Quality, Status, Value};
use wyrm_link_enip::cip::{CipType, Member, SymType};
use wyrm_link_enip::sim::{self, Device, SimType};
use wyrm_link_enip::Enip;
use wyrm_link_sdk::driver::{NodeState, Tree};
use wyrm_link_sdk::{Link, TestHarness};
use wyrm_link_wasm::driver::DriverConfig;
use wyrm_link_wasm::DriverLink;
use wyrm_wasm_host::NetPolicy;

#[path = "component/mod.rs"]
mod component;

/// The driver in one of its forms.
trait Form {
    type L: Link;
    /// The params of a link with this tree, whose targets are on `ports` of
    /// loopback; `None`: the form cannot run here.
    fn config(tree: Tree, ports: &[u16]) -> Option<<Self::L as Link>::Config>;
}

type H<F> = TestHarness<<F as Form>::L>;

/// The driver compiled in.
struct Native;

impl Form for Native {
    type L = Enip;
    fn config(tree: Tree, _ports: &[u16]) -> Option<Tree> {
        Some(tree)
    }
}

/// The driver as a component.
struct Component;

impl Form for Component {
    type L = DriverLink;
    fn config(tree: Tree, ports: &[u16]) -> Option<DriverConfig> {
        // loopback needs an entry of `net` beside the typed address
        let net: Vec<String> = ports.iter().map(|p| format!("127.0.0.1:{p}")).collect();
        component::package().map(|p| DriverConfig {
            component: p.into(),
            memory_mb: 16,
            call_ms: 2000,
            net: NetPolicy::parse(&net.join(",")).expect("net"),
            serial: Default::default(),
            opener: Default::default(),
            tree,
        })
    }
}

/// Each test in both forms.
macro_rules! both_forms {
    ($($test:ident,)*) => {
        mod native {
            $(#[tokio::test(flavor = "multi_thread")]
            async fn $test() {
                super::$test::<super::Native>().await;
            })*
        }
        mod wasm {
            $(#[tokio::test(flavor = "multi_thread")]
            async fn $test() {
                if super::component::package().is_none() {
                    eprintln!(
                        "SKIP {}: target wasm32-unknown-unknown is not installed \
                         (rustup target add wasm32-unknown-unknown)",
                        stringify!($test)
                    );
                    return;
                }
                super::$test::<super::Component>().await;
            })*
        }
    };
}

both_forms! {
    data_types_members_and_batching,
    a_bad_tag_fails_that_point_only,
    writes_and_read_back,
    fragments_and_forward_open_fallback,
    without_multiple_service_and_unconnected,
    a_bad_route_fails_the_device,
    a_silent_target_goes_stale_then_bad,
    a_target_that_never_stops_sending_is_a_timeout,
    the_bookkeeping_of_dropped_replies_is_bounded,
    a_lost_target_fails_the_connection_and_reconnects,
    a_late_reply_is_dropped,
    a_reply_of_another_connection_is_dropped,
    a_bit_the_tag_does_not_have_is_refused,
    the_book_is_bounded,
    register_book_creates_points,
    identity_and_read_tag,
    a_stopped_connection_closes_its_connections,
    whole_structures_read_and_write,
    structure_bits_of_a_dint_and_hidden_members,
    pccc_slc_reads_and_writes,
    pccc_plc5_and_the_wrong_protocol,
}

/// The ports of the connections in `tree`.
fn ports(tree: &Tree) -> Vec<u16> {
    let Value::Map(top) = &tree.0 else {
        return Vec::new();
    };
    let Some(Value::Map(conns)) = top.get("connections") else {
        return Vec::new();
    };
    let port = |c: &Value| match c {
        Value::Map(c) => u16::try_from(c.get("port")?.as_f64()? as u64).ok(),
        _ => None,
    };
    conns.values().filter_map(port).collect()
}

/// `links/official.json` names both packages, a new link gets the process, and the component has
/// every connection kind of the driver: there is one.
#[test]
fn the_manifest_names_both_forms() {
    use wyrm_link_sdk::package::PackageForm;
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../official.json");
    let all = wyrm_link_sdk::official::parse(&std::fs::read(file).unwrap()).unwrap();
    let own = all.links.iter().find(|l| l.id == "enip").unwrap();
    assert_eq!(own.forms.process.as_deref(), Some("enip"));
    assert_eq!(own.forms.wasm.as_deref(), Some("enip-wasm"));
    assert_eq!(own.prefer, Some(PackageForm::Process));
    assert_eq!(own.package(), Some("enip"));
    assert!(own.wasm_lacks.is_empty(), "{:?}", own.wasm_lacks);
}

/// The component opens TCP connections and nothing else: an install reads its imports.
#[test]
fn the_component_imports_tcp_alone() {
    use wyrm_wasm_host::{component_imports, Import};
    let Some(bytes) = component::bytes() else {
        eprintln!("SKIP: target wasm32-unknown-unknown is not installed");
        return;
    };
    let all = component_imports(bytes).unwrap();
    let has = [Import::IoTcp, Import::IoUdp, Import::IoSerial].map(|i| all.contains(&i));
    assert_eq!(has, [true, false, false], "{all:?}");
    wyrm_wasm_host::check_framework_imports(bytes).unwrap();
}

/// The component reaches the address that a person entered through the grants of the host: on
/// loopback, which no typed address opens, it sends nothing without an entry of `net`.
#[tokio::test(flavor = "multi_thread")]
async fn the_component_dials_only_what_was_granted() {
    if component::package().is_none() {
        eprintln!("SKIP: target wasm32-unknown-unknown is not installed");
        return;
    }
    let (addr, dev, _sim) = sim::spawn("127.0.0.1:0").await.unwrap();
    demo(&dev);
    let tree = tree(addr.port(), &[], map(&[("d", pt("D", &[]))]));
    // an entry for another port of loopback is none for this one
    let other = [addr.port().wrapping_add(1).max(1024)];
    let h = H::<Component>::start(Component::config(tree, &other).unwrap()).await;
    wait("refused", || {
        let e = h.ctx().last("c1/error").map(|s| s.v);
        matches!(&e, Some(Value::Str(e)) if e.contains("not in the link's net list"))
    })
    .await;
    assert_eq!(dev.lock().unwrap().c.sessions, 0);
    h.stop().await;
}

async fn start<F: Form>(tree: Tree) -> H<F> {
    let ports = ports(&tree);
    H::<F>::start(F::config(tree, &ports).expect("the form runs here")).await
}

fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

/// A point at `tag`, polled every 50 ms.
fn pt(tag: &str, extra: &[(&str, Value)]) -> Value {
    let mut kv = vec![("tag", Value::from(tag)), ("poll_s", Value::Float(0.05))];
    for (k, v) in extra {
        kv.retain(|(n, _)| n != k);
        kv.push((k, v.clone()));
    }
    map(&kv)
}

/// `c1/d1` on the simulator at `port`: a 500 ms timeout, ping every
/// 100 ms, `dev` params beside (or over) those.
fn tree(port: u16, dev: &[(&str, Value)], points: Value) -> Tree {
    tree_with(port, 500, dev, points)
}

fn tree_with(port: u16, timeout_ms: u64, dev: &[(&str, Value)], points: Value) -> Tree {
    let mut d: Vec<(&str, Value)> = vec![("ping_s", Value::Float(0.1))];
    for (k, v) in dev {
        d.retain(|(n, _)| n != k);
        d.push((k, v.clone()));
    }
    d.push(("points", points));
    let c: Vec<(&str, Value)> = vec![
        ("host", "127.0.0.1".into()),
        ("port", Value::UInt(port.into())),
        ("timeout_ms", Value::UInt(timeout_ms)),
        ("devices", map(&[("d1", map(&d))])),
    ];
    Tree(map(&[("connections", map(&[("c1", map(&c))]))]))
}

fn state<L: Link>(h: &TestHarness<L>, base: &str) -> Option<String> {
    match h.ctx().last(&format!("{base}/status"))?.v {
        Value::UInt(i) => NodeState::NAMES.get(i as usize).map(|s| (*s).to_owned()),
        _ => None,
    }
}

async fn wait(what: &str, f: impl FnMut() -> bool) {
    // Generous: the workspace suite runs many sessions in parallel.
    wait_for(what, Duration::from_secs(10), f).await;
}

/// [`wait`] with its own bound (a diagnostics leaf is published at most
/// every 10 s).
async fn wait_for(what: &str, bound: Duration, mut f: impl FnMut() -> bool) {
    let deadline = tokio::time::Instant::now() + bound;
    while !f() {
        assert!(tokio::time::Instant::now() < deadline, "timeout: {what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// An integer as it is on the wire: one that is not negative is unsigned.
/// The driver compiled in may hold it as `Int` in memory; what a component
/// answered has crossed CBOR already.
fn int(i: i64) -> Value {
    Value::from(i)
}

fn on_wire(v: Value) -> Value {
    match v {
        Value::Int(i) => int(i),
        Value::Array(a) => Value::Array(a.into_iter().map(on_wire).collect()),
        Value::Map(m) => Value::Map(m.into_iter().map(|(k, v)| (k, on_wire(v))).collect()),
        other => other,
    }
}

fn val<L: Link>(h: &TestHarness<L>, p: &str) -> Option<Value> {
    h.ctx().last(&format!("c1/d1/{p}")).map(|s| on_wire(s.v))
}

fn q<L: Link>(h: &TestHarness<L>, p: &str) -> Option<Quality> {
    h.ctx().last(&format!("c1/d1/{p}")).map(|s| s.q)
}

fn status(a: &wyrm_core::Attachment) -> Option<Status> {
    match a.status? {
        wyrm_core::status::StatusCode::Known(s) => Some(s),
        _ => None,
    }
}

fn err_text(a: &wyrm_core::Attachment) -> String {
    a.err.as_ref().map(|e| format!("{e:?}")).unwrap_or_default()
}

async fn act<L: Link>(
    h: &TestHarness<L>,
    path: &str,
    action: &str,
    args: Value,
    perm: Perm,
) -> (Option<Status>, Option<Value>, String) {
    let mut r = h.invoke(path, action, args, Some(h.ptok(perm))).await;
    assert_eq!(r.len(), 1, "{path} {action}: one reply");
    let r = r.remove(0);
    let msg = err_text(&r.att);
    (status(&r.att), r.value(), msg)
}

fn field<'a>(v: &'a Value, k: &str) -> &'a Value {
    match v {
        Value::Map(m) => m.get(k).unwrap_or_else(|| panic!("no {k} in {m:?}")),
        other => panic!("not a map: {other:?}"),
    }
}

fn rows(v: &Value) -> Vec<Value> {
    match field(v, "rows") {
        Value::Array(a) => a.clone(),
        other => panic!("rows: {other:?}"),
    }
}

/// The motor UDT: `Speed` REAL, `Run` BOOL (bit 0 of a hidden SINT),
/// `Faults` DINT[4], `Label` STRING.
const MOTOR: u16 = 0x0101;

fn motor_template(p: &mut sim::Plc) {
    p.add_template(
        MOTOR,
        "MotorType",
        vec![
            Member {
                name: "Speed".into(),
                info: 0,
                ty: SymType::of(CipType::Real, 0),
                offset: 0,
            },
            Member {
                name: "ZZZZZZZZZZMotorType4".into(),
                info: 0,
                ty: SymType::of(CipType::Sint, 0),
                offset: 4,
            },
            Member {
                name: "Run".into(),
                info: 0,
                ty: SymType(u16::from(CipType::Bool.code())),
                offset: 4,
            },
            Member {
                name: "Faults".into(),
                info: 4,
                ty: SymType::of(CipType::Dint, 1),
                offset: 8,
            },
            Member {
                name: "Label".into(),
                info: 0,
                ty: SymType::of_template(sim::STRING_TEMPLATE, 0),
                offset: 24,
            },
        ],
        112,
    );
}

fn set(dev: &Device, program: Option<&str>, name: &str, at: usize, bytes: &[u8]) {
    let mut p = dev.lock().unwrap();
    let t = p.tag_mut(program, name).unwrap();
    t.data[at..at + bytes.len()].copy_from_slice(bytes);
}

/// A controller with a tag of every type, a UDT, arrays and a program.
fn demo(dev: &Device) {
    {
        let mut p = dev.lock().unwrap();
        motor_template(&mut p);
        for (name, t) in [
            ("B", CipType::Bool),
            ("S", CipType::Sint),
            ("I", CipType::Int),
            ("D", CipType::Dint),
            ("L", CipType::Lint),
            ("US", CipType::Usint),
            ("UI", CipType::Uint),
            ("UD", CipType::Udint),
            ("UL", CipType::Ulint),
            ("R", CipType::Real),
            ("LR", CipType::Lreal),
        ] {
            p.add(None, name, SimType::Atomic(t), &[]);
        }
        p.add(None, "Levels", SimType::Atomic(CipType::Real), &[10]);
        p.add(None, "Grid", SimType::Atomic(CipType::Dint), &[2, 3]);
        p.add(None, "Bits", SimType::Atomic(CipType::Dword), &[2]);
        p.add(None, "Big", SimType::Atomic(CipType::Dint), &[1000]);
        p.add_string(None, "Name", "WYRM");
        // STRING20: LEN + DATA[20], no pad
        p.add_template(
            0x0202,
            "STRING20",
            vec![
                Member {
                    name: "LEN".into(),
                    info: 0,
                    ty: SymType::of(CipType::Dint, 0),
                    offset: 0,
                },
                Member {
                    name: "DATA".into(),
                    info: 21,
                    ty: SymType::of(CipType::Sint, 1),
                    offset: 4,
                },
            ],
            28,
        );
        p.add(None, "Short", SimType::Struct(0x0202), &[]);
        p.add(None, "Motor", SimType::Struct(MOTOR), &[]);
        p.add(None, "Motors", SimType::Struct(MOTOR), &[3]);
        p.add(None, "__Hidden", SimType::Atomic(CipType::Dint), &[]);
        p.add_program("MainProgram");
        p.add(
            Some("MainProgram"),
            "Count",
            SimType::Atomic(CipType::Dint),
            &[],
        );
        p.attrs.insert((0x64, 1, 3), (vec![7, 0], true));
    }
    set(dev, None, "B", 0, &[0xFF]);
    set(dev, None, "S", 0, &(-5i8).to_le_bytes());
    set(dev, None, "I", 0, &(-300i16).to_le_bytes());
    set(dev, None, "D", 0, &0x0000_0108i32.to_le_bytes());
    set(dev, None, "L", 0, &(-(1i64 << 40)).to_le_bytes());
    set(dev, None, "US", 0, &[200]);
    set(dev, None, "UI", 0, &60_000u16.to_le_bytes());
    set(dev, None, "UD", 0, &4_000_000_000u32.to_le_bytes());
    set(dev, None, "UL", 0, &u64::MAX.to_le_bytes());
    set(dev, None, "R", 0, &21.5f32.to_le_bytes());
    set(dev, None, "LR", 0, &(-1.25e10f64).to_le_bytes());
    for i in 0..10u8 {
        set(
            dev,
            None,
            "Levels",
            usize::from(i) * 4,
            &f32::from(i).to_le_bytes(),
        );
    }
    for i in 0..6i32 {
        set(
            dev,
            None,
            "Grid",
            usize::try_from(i).unwrap() * 4,
            &(i * 10).to_le_bytes(),
        );
    }
    set(dev, None, "Bits", 4, &(1u32 << 5).to_le_bytes()); // Bits[37]
    for i in 0..1000i32 {
        set(
            dev,
            None,
            "Big",
            usize::try_from(i).unwrap() * 4,
            &i.to_le_bytes(),
        );
    }
    set(dev, None, "Motor", 0, &1450.5f32.to_le_bytes());
    set(dev, None, "Motor", 4, &[0b1]);
    set(dev, None, "Motor", 8 + 2 * 4, &42i32.to_le_bytes());
    {
        let mut p = dev.lock().unwrap();
        let t = p.tag_mut(None, "Motor").unwrap();
        sim::put_string(&mut t.data[24..112], "pump");
        let t = p.tag_mut(None, "Motors").unwrap();
        t.data[112..116].copy_from_slice(&(-3.25f32).to_le_bytes());
        t.data[116] = 0b1;
        sim::put_string(&mut t.data[224 + 24..224 + 112], "fan");
    }
    set(dev, Some("MainProgram"), "Count", 0, &77i32.to_le_bytes());
}

/// Every data type, members, elements, bits, programs and attributes,
/// read in Multiple Service Packets.
async fn data_types_members_and_batching<F: Form>() {
    let (addr, dev, _sim) = sim::spawn("127.0.0.1:0").await.unwrap();
    demo(&dev);
    let points = map(&[
        ("b", pt("B", &[])),
        ("s", pt("S", &[])),
        ("i", pt("I", &[])),
        ("d", pt("D", &[])),
        ("l", pt("L", &[])),
        ("us", pt("US", &[])),
        ("ui", pt("UI", &[])),
        ("ud", pt("UD", &[])),
        ("ul", pt("UL", &[])),
        ("r", pt("R", &[("dtype", "real".into())])),
        ("lr", pt("LR", &[])),
        ("name", pt("Name", &[])),
        ("levels", pt("Levels", &[("count", Value::UInt(10))])),
        ("level3", pt("Levels[3]", &[])),
        ("grid12", pt("Grid[1,2]", &[])),
        ("bit3", pt("D.3", &[])),
        ("bit4", pt("D.4", &[])),
        ("bits37", pt("Bits[37]", &[("dtype", "bool".into())])),
        ("bits36", pt("Bits[36]", &[("dtype", "bool".into())])),
        ("speed", pt("Motor.Speed", &[])),
        ("run", pt("Motor.Run", &[])),
        ("fault2", pt("Motor.Faults[2]", &[])),
        ("label", pt("Motor.Label", &[])),
        ("count", pt("Program:MainProgram.Count", &[])),
        ("product", pt("@1/1/7", &[("dtype", "short_string".into())])),
        ("vendor", pt("@1/1/1", &[("dtype", "uint".into())])),
        (
            "scaled",
            pt(
                "I",
                &[("scale", Value::Float(0.1)), ("offset", Value::Float(10.0))],
            ),
        ),
    ]);
    let h = start::<F>(tree(addr.port(), &[], points)).await;
    wait("all polled", || {
        val(&h, "scaled").is_some() && val(&h, "product").is_some() && val(&h, "b").is_some()
    })
    .await;
    for (p, want) in [
        ("b", Value::Bool(true)),
        ("s", int(-5)),
        ("i", int(-300)),
        ("d", int(0x108)),
        ("l", int(-(1 << 40))),
        ("us", Value::UInt(200)),
        ("ui", Value::UInt(60_000)),
        ("ud", Value::UInt(4_000_000_000)),
        ("ul", Value::UInt(u64::MAX)),
        ("r", Value::Float(21.5)),
        ("lr", Value::Float(-1.25e10)),
        ("name", Value::from("WYRM")),
        (
            "levels",
            Value::Array((0..10u8).map(|i| Value::Float(f64::from(i))).collect()),
        ),
        ("level3", Value::Float(3.0)),
        ("grid12", int(50)),
        ("bit3", Value::Bool(true)),
        ("bit4", Value::Bool(false)),
        ("bits37", Value::Bool(true)),
        ("bits36", Value::Bool(false)),
        ("speed", Value::Float(1450.5)),
        ("run", Value::Bool(true)),
        ("fault2", int(42)),
        ("label", Value::from("pump")),
        ("count", int(77)),
        ("product", Value::from("1756-L83E/B WYRM sim")),
        ("vendor", Value::UInt(1)),
        ("scaled", Value::Float(-20.0)),
    ] {
        assert_eq!(val(&h, p), Some(want), "{p}");
        assert_eq!(q(&h, p), Some(Quality::Good), "{p}");
    }
    let c = dev.lock().unwrap().c.clone();
    assert!(c.multiple > 0, "read in multiple service packets: {c:?}");
    assert!(c.forward_opens >= 1 && c.large_refused == 0, "{c:?}");
    h.stop().await;
}

/// A point whose tag is not there fails alone; a type mismatch and a
/// structure read whole say why.
async fn a_bad_tag_fails_that_point_only<F: Form>() {
    let (addr, dev, _sim) = sim::spawn("127.0.0.1:0").await.unwrap();
    demo(&dev);
    let points = map(&[
        ("ok", pt("D", &[])),
        ("gone", pt("NoSuchTag", &[])),
        ("member", pt("Motor.NoSuch", &[])),
        ("wrong", pt("D", &[("dtype", "real".into())])),
        ("whole", pt("Motor", &[])),
        ("past", pt("Levels[9]", &[("count", Value::UInt(2))])),
        ("bools", pt("Bits[1]", &[])),
        ("ok2", pt("R", &[])),
    ]);
    let h = start::<F>(tree(addr.port(), &[("ping", "none".into())], points)).await;
    wait("bad ones bad", || {
        ["gone", "member", "wrong", "whole", "past", "bools"]
            .iter()
            .all(|p| q(&h, p) == Some(Quality::Bad))
    })
    .await;
    assert_eq!(q(&h, "ok"), Some(Quality::Good));
    assert_eq!(q(&h, "ok2"), Some(Quality::Good));
    // the same reads by `read_tag` say why
    for (args, want) in [
        (map(&[("tag", "NoSuchTag".into())]), "0x04"),
        (
            map(&[("tag", "D".into()), ("dtype", "real".into())]),
            "DINT",
        ),
        (map(&[("tag", "Motor".into())]), "structure"),
        (
            map(&[("tag", "Levels[9]".into()), ("count", Value::UInt(2))]),
            "0x2105",
        ),
        (map(&[("tag", "Bits[1]".into())]), "BOOL array"),
    ] {
        let (st, _, msg) = act(&h, "c1/d1", "read_tag", args, Perm::Config).await;
        assert_eq!(st, Some(Status::InvalidParameter), "{msg}");
        assert!(msg.contains(want), "{want}: {msg}");
    }
    h.stop().await;
}

/// Writes of every kind and their read-back; bits by Read-Modify-Write.
async fn writes_and_read_back<F: Form>() {
    let (addr, dev, _sim) = sim::spawn("127.0.0.1:0").await.unwrap();
    demo(&dev);
    let w = [("writable", Value::Bool(true))];
    let points = map(&[
        ("d", pt("D", &w)),
        ("r", pt("R", &w)),
        ("lr", pt("LR", &w)),
        ("name", pt("Name", &w)),
        ("bit", pt("UD.31", &w)),
        (
            "bits36",
            pt(
                "Bits[36]",
                &[("dtype", "bool".into()), ("writable", Value::Bool(true))],
            ),
        ),
        ("run", pt("Motor.Run", &w)),
        ("speed", pt("Motor.Speed", &w)),
        ("label", pt("Motor.Label", &w)),
        (
            "grid",
            pt(
                "Grid[0,0]",
                &[("count", Value::UInt(3)), ("writable", Value::Bool(true))],
            ),
        ),
        ("count", pt("Program:MainProgram.Count", &w)),
        (
            "attr",
            pt(
                "@0x64/1/3",
                &[("dtype", "uint".into()), ("writable", Value::Bool(true))],
            ),
        ),
        (
            "short",
            pt(
                "Short",
                &[("dtype", "string".into()), ("writable", Value::Bool(true))],
            ),
        ),
        ("ro", pt("I", &[])),
    ]);
    let h = start::<F>(tree(addr.port(), &[], points)).await;
    wait("polled", || {
        val(&h, "ro").is_some() && val(&h, "attr").is_some()
    })
    .await;
    let tok = || Some(h.ptok(Perm::Write));
    for (p, v) in [
        ("d", int(-123_456)),
        ("r", Value::Float(3.25)),
        ("lr", Value::Float(0.1)),
        ("name", Value::from("hello plant")),
        ("bit", Value::Bool(false)),
        ("bits36", Value::Bool(true)),
        ("run", Value::Bool(false)),
        ("speed", Value::Float(-12.5)),
        ("label", Value::from("fan")),
        ("grid", Value::Array(vec![int(7), int(8), int(9)])),
        ("count", int(1)),
        ("attr", Value::UInt(300)),
        ("short", Value::from("x".repeat(21))),
    ] {
        let att = h.set(&format!("c1/d1/{p}"), v.clone(), tok()).await;
        assert_eq!(status(&att), Some(Status::Ok), "{p}: {}", err_text(&att));
        assert_eq!(val(&h, p), Some(v), "{p} read back");
    }
    {
        let p = dev.lock().unwrap();
        let ud = &p.tag(None, "UD").unwrap().data;
        assert_eq!(
            u32::from_le_bytes(ud[..4].try_into().unwrap()),
            4_000_000_000 - (1 << 31)
        );
        let bits = &p.tag(None, "Bits").unwrap().data;
        assert_eq!(
            u32::from_le_bytes(bits[4..8].try_into().unwrap()),
            0b11 << 4,
            "bit 37 kept"
        );
        let motor = &p.tag(None, "Motor").unwrap().data;
        assert_eq!(motor[4], 0, "run cleared");
        assert!(p.c.rmw >= 2, "{:?}", p.c);
        let name = &p.tag(None, "Name").unwrap().data;
        assert_eq!(name.len(), 88);
        assert_eq!(&name[..6], &[11, 0, 0, 0, b'h', b'e']);
    }
    // read only, wrong type, a text too long for the STRING
    let att = h.set("c1/d1/ro", int(1), tok()).await;
    assert_ne!(status(&att), Some(Status::Ok), "read only");
    let att = h.set("c1/d1/d", Value::from("x"), tok()).await;
    assert_ne!(status(&att), Some(Status::Ok), "a text for a DINT");
    let att = h
        .set("c1/d1/name", Value::from("x".repeat(83)), tok())
        .await;
    assert_ne!(status(&att), Some(Status::Ok));
    assert!(
        err_text(&att).contains("does not fit"),
        "{}",
        err_text(&att)
    );
    // 21 characters in DATA[21]: 22 do not fit, though the structure has
    // 24 bytes after LEN
    let att = h
        .set("c1/d1/short", Value::from("y".repeat(22)), tok())
        .await;
    assert!(
        err_text(&att).contains("does not fit the STRING's 21"),
        "{}",
        err_text(&att)
    );
    h.stop().await;
}

/// A tag longer than a packet is read and written in fragments; a target
/// that refuses Large Forward Open gets a Forward Open of 504 bytes.
async fn fragments_and_forward_open_fallback<F: Form>() {
    let (addr, dev, _sim) = sim::spawn("127.0.0.1:0").await.unwrap();
    demo(&dev);
    dev.lock().unwrap().large_forward_open = false;
    let points = map(&[
        (
            "big",
            pt(
                "Big",
                &[
                    ("count", Value::UInt(1000)),
                    ("writable", Value::Bool(true)),
                ],
            ),
        ),
        ("d", pt("D", &[])),
    ]);
    let h = start::<F>(tree(addr.port(), &[], points)).await;
    wait("big", || val(&h, "big").is_some()).await;
    let Some(Value::Array(a)) = val(&h, "big") else {
        panic!("big: {:?}", val(&h, "big"))
    };
    assert_eq!(a.len(), 1000);
    assert_eq!(a[999], int(999));
    let c = dev.lock().unwrap().c.clone();
    assert!(c.large_refused >= 1 && c.fragmented_reads >= 8, "{c:?}");
    let (st, info, msg) = act(&h, "c1", "connection_info", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let info = info.unwrap();
    let Value::Array(routes) = field(&info, "routes") else {
        panic!("{info:?}")
    };
    assert_eq!(field(&routes[0], "connection_size"), &Value::UInt(504));
    assert_eq!(field(&routes[0], "large_forward_open"), &Value::Bool(false));

    let v = Value::Array((0..1000).map(|i| int(-i)).collect());
    let att = h
        .set("c1/d1/big", v.clone(), Some(h.ptok(Perm::Write)))
        .await;
    assert_eq!(status(&att), Some(Status::Ok), "{}", err_text(&att));
    assert_eq!(val(&h, "big"), Some(v));
    assert!(dev.lock().unwrap().c.fragmented_writes >= 8);
    h.stop().await;
}

/// A target without the Multiple Service Packet is read service by
/// service; unconnected messaging, with a route and without.
async fn without_multiple_service_and_unconnected<F: Form>() {
    let (addr, dev, _sim) = sim::spawn("127.0.0.1:0").await.unwrap();
    demo(&dev);
    dev.lock().unwrap().multiple_service = false;
    let points = || {
        map(&[
            ("d", pt("D", &[])),
            ("r", pt("R", &[])),
            ("big", pt("Big", &[("count", Value::UInt(200))])),
        ])
    };
    let h = start::<F>(tree(addr.port(), &[], points())).await;
    wait("read", || {
        val(&h, "d").is_some() && val(&h, "r").is_some() && val(&h, "big").is_some()
    })
    .await;
    assert_eq!(val(&h, "r"), Some(Value::Float(21.5)));
    h.stop().await;

    for route in ["1,0", ""] {
        let h = start::<F>(tree(
            addr.port(),
            &[("messaging", "unconnected".into()), ("route", route.into())],
            points(),
        ))
        .await;
        wait("read unconnected", || {
            val(&h, "d") == Some(int(0x108)) && val(&h, "big").is_some()
        })
        .await;
        h.stop().await;
    }
    let c = dev.lock().unwrap().c.clone();
    assert!(c.unconnected_sends > 0, "{c:?}");
}

/// A route to an empty slot: the device fails with the target's reason,
/// connected or not.
async fn a_bad_route_fails_the_device<F: Form>() {
    let (addr, dev, _sim) = sim::spawn("127.0.0.1:0").await.unwrap();
    demo(&dev);
    for messaging in ["connected", "unconnected"] {
        let points = map(&[("d", pt("D", &[]))]);
        let h = start::<F>(tree(
            addr.port(),
            &[("route", "1,5".into()), ("messaging", messaging.into())],
            points,
        ))
        .await;
        wait("device failed", || {
            state(&h, "c1/d1").as_deref() == Some("failed") && h.ctx().last("c1/d1/error").is_some()
        })
        .await;
        let e = format!("{:?}", h.ctx().last("c1/d1/error").map(|s| s.v));
        assert!(e.contains("link address"), "{messaging}: {e}");
        assert_eq!(state(&h, "c1").as_deref(), Some("connected"));
        h.stop().await;
    }
}

/// A silent target: `uncertain/stale` first, then `bad/comm_fail`.
async fn a_silent_target_goes_stale_then_bad<F: Form>() {
    let (addr, dev, _sim) = sim::spawn("127.0.0.1:0").await.unwrap();
    demo(&dev);
    let points = map(&[("v", pt("D", &[("poll_s", Value::Float(0.1))]))]);
    let h = start::<F>(tree(addr.port(), &[], points)).await;
    wait("good", || q(&h, "v") == Some(Quality::Good)).await;
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let s = seen.clone();
    h.session()
        .declare_subscriber(h.key("c1/d1/v", "~val"))
        .callback(move |sample| {
            if let Ok(v) =
                wyrm_core::codec::from_slice::<wyrm_core::Sample>(&sample.payload().to_bytes())
            {
                s.lock().unwrap().push(v.q);
            }
        })
        .background()
        .await
        .unwrap();
    dev.lock().unwrap().silent = true;
    wait("bad", || q(&h, "v") == Some(Quality::Bad)).await;
    let qs = seen.lock().unwrap().clone();
    let first_bad = qs.iter().position(|x| *x == Quality::Bad).unwrap();
    assert!(
        qs[..first_bad].contains(&Quality::Uncertain),
        "uncertain before bad: {qs:?}"
    );
    assert_eq!(val(&h, "v"), Some(int(0x108)), "the last value is kept");
    dev.lock().unwrap().silent = false;
    wait("good again", || q(&h, "v") == Some(Quality::Good)).await;
    h.stop().await;
}

/// The target answers a request with replies to an earlier one, without
/// end: a packet is always ready, and the request still ends at its own
/// time, as with a silent target. The session is not opened again.
async fn a_target_that_never_stops_sending_is_a_timeout<F: Form>() {
    let (addr, dev, _sim) = sim::spawn("127.0.0.1:0").await.unwrap();
    demo(&dev);
    let points = map(&[("v", pt("D", &[]))]);
    let h = start::<F>(tree(addr.port(), &[], points)).await;
    wait("good", || val(&h, "v") == Some(int(0x108))).await;
    let sessions = dev.lock().unwrap().c.sessions;
    dev.lock().unwrap().flood = true;
    wait("bad", || q(&h, "v") == Some(Quality::Bad)).await;
    // long enough for a host that cuts the call to open the session again
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(
        dev.lock().unwrap().c.sessions,
        sessions,
        "the requests ended by their own timeout"
    );
    assert_eq!(val(&h, "v"), Some(int(0x108)), "the last value is kept");
    dev.lock().unwrap().flood = false;
    wait("good again", || q(&h, "v") == Some(Quality::Good)).await;
    h.stop().await;
}

/// The number in the diagnostics leaf `name` of the connection.
fn count<L: Link>(h: &TestHarness<L>, name: &str) -> u64 {
    match h.ctx().last(&format!("c1/{name}")).map(|s| s.v) {
        Some(Value::UInt(n)) => n,
        _ => 0,
    }
}

/// The diagnostics have a timeout and, in `name`, every message that was dropped for it: more
/// than one operation of a component may tell one by one.
async fn all_drops_are_counted<L: Link>(h: &TestHarness<L>, name: &str) {
    // the leaves are published every 10 s, one after another
    let t0 = std::time::Instant::now();
    while (count(h, "timeouts") == 0 || count(h, name) == 0)
        && t0.elapsed() < Duration::from_secs(15)
    {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let (timeouts, dropped) = (count(h, "timeouts"), count(h, name));
    assert!(
        timeouts > 0,
        "the timeout is counted beside {dropped} {name}"
    );
    let one_by_one = wyrm_driver_api::wire::MAX_OUTCOMES as u64;
    assert!(
        dropped > one_by_one * (timeouts + 1),
        "{dropped} {name}, {timeouts} timeouts"
    );
}

/// Dropped replies are counted, not kept, for a timeout of seconds: the session stays, and the
/// diagnostics have them all.
async fn the_bookkeeping_of_dropped_replies_is_bounded<F: Form>() {
    let (addr, dev, _sim) = sim::spawn("127.0.0.1:0").await.unwrap();
    demo(&dev);
    let points = map(&[("v", pt("D", &[]))]);
    let h = start::<F>(tree_with(addr.port(), 3000, &[], points)).await;
    wait("good", || q(&h, "v") == Some(Quality::Good)).await;
    let sessions = dev.lock().unwrap().c.sessions;
    dev.lock().unwrap().flood = true;
    wait("a request timed out", || {
        q(&h, "v").is_some_and(|q| q != Quality::Good)
    })
    .await;
    dev.lock().unwrap().flood = false;
    wait("good again", || q(&h, "v") == Some(Quality::Good)).await;
    assert_eq!(dev.lock().unwrap().c.sessions, sessions, "one session");
    all_drops_are_counted(&h, "late_replies").await;
    h.stop().await;
}

/// What one operation tells of thousands of dropped replies is a few entries, not one for each.
#[tokio::test(flavor = "multi_thread")]
async fn an_operation_tells_few_outcomes() {
    use wyrm_driver_api::{Driver, DriverError, Outcome, Params};
    use wyrm_link_enip::EnipDriver;
    let (addr, dev, _sim) = sim::spawn("127.0.0.1:0").await.unwrap();
    let conn = Params::from_value(&map(&[
        ("host", "127.0.0.1".into()),
        ("port", Value::UInt(addr.port().into())),
        ("timeout_ms", Value::UInt(2000)),
    ]))
    .unwrap();
    let mut t = EnipDriver::open(&conn).await.unwrap();
    EnipDriver::take_outcomes(&mut t);
    dev.lock().unwrap().flood = true;
    let d1 = Params::from_value(&map(&[])).unwrap();
    let r = EnipDriver::ping(&mut t, &d1).await;
    assert!(matches!(r, Err(DriverError::Device(_))), "{r:?}");
    let all: Vec<Outcome> = EnipDriver::take_outcomes(&mut t).into_iter().collect();
    let [Outcome::Count(_, dropped), Outcome::Timeout] = all[..] else {
        panic!("{} outcomes", all.len());
    };
    assert!(dropped > 4096, "{dropped}");
}

/// The driver compiled in holds a tag's integer as it decoded it, signed;
/// `val` hides that, because a component's value has crossed CBOR.
#[tokio::test(flavor = "multi_thread")]
async fn the_driver_compiled_in_keeps_an_integer_signed() {
    let (addr, dev, _sim) = sim::spawn("127.0.0.1:0").await.unwrap();
    demo(&dev);
    let h = start::<Native>(tree(addr.port(), &[], map(&[("v", pt("D", &[]))]))).await;
    wait("good", || val(&h, "v") == Some(int(0x108))).await;
    assert_eq!(
        h.ctx().last("c1/d1/v").map(|s| s.v),
        Some(Value::Int(0x108))
    );
    h.stop().await;
}

/// The target goes away: the connection fails with an `error` leaf, its
/// device is stopped by its parent; it comes back and the link reconnects.
async fn a_lost_target_fails_the_connection_and_reconnects<F: Form>() {
    let (addr, dev, sim) = sim::spawn("127.0.0.1:0").await.unwrap();
    demo(&dev);
    let points = map(&[("v", pt("D", &[]))]);
    let h = start::<F>(tree(addr.port(), &[], points)).await;
    wait("good", || val(&h, "v") == Some(int(0x108))).await;
    sim.stop();
    drop(sim);
    wait("connection failed, device stopped by parent", || {
        state(&h, "c1").as_deref() == Some("failed")
            && state(&h, "c1/d1").as_deref() == Some("stopped_by_parent")
            && h.ctx().last("c1/error").is_some()
    })
    .await;
    wait("point bad", || q(&h, "v") == Some(Quality::Bad)).await;
    set(&dev, None, "D", 0, &5i32.to_le_bytes());
    let (_, _sim) = sim::spawn_with(&addr.to_string(), dev.clone())
        .await
        .unwrap();
    wait("reconnected", || {
        state(&h, "c1").as_deref() == Some("connected") && val(&h, "v") == Some(int(5))
    })
    .await;
    assert!(dev.lock().unwrap().c.sessions >= 2);
    h.stop().await;
}

/// A reply to an earlier request is dropped and counted, never taken for
/// the current one; connected and unconnected.
async fn a_late_reply_is_dropped<F: Form>() {
    let (addr, dev, _sim) = sim::spawn("127.0.0.1:0").await.unwrap();
    demo(&dev);
    for messaging in ["connected", "unconnected"] {
        let points = map(&[
            ("a", pt("D", &[])),
            ("b", pt("R", &[("poll_s", Value::Float(0.07))])),
        ]);
        let h = start::<F>(tree(
            addr.port(),
            &[("messaging", messaging.into())],
            points,
        ))
        .await;
        wait("good", || {
            q(&h, "a") == Some(Quality::Good) && q(&h, "b") == Some(Quality::Good)
        })
        .await;
        for _ in 0..3 {
            dev.lock().unwrap().late_next = true;
            wait("late sent", || !dev.lock().unwrap().late_next).await;
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(val(&h, "a"), Some(int(0x108)), "{messaging}");
        assert_eq!(val(&h, "b"), Some(Value::Float(21.5)), "{messaging}");
        wait("late replies counted", || {
            matches!(h.ctx().last("c1/late_replies").map(|s| s.v), Some(Value::UInt(n)) if n >= 3)
        })
        .await;
        h.stop().await;
    }
}

/// A reply on the id of another connection, or of another service, with
/// the current sequence count: a connection opened again counts from one
/// again, so the count alone tells nothing.
async fn a_reply_of_another_connection_is_dropped<F: Form>() {
    use wyrm_link_enip::sim::Stray;
    let (addr, dev, _sim) = sim::spawn("127.0.0.1:0").await.unwrap();
    demo(&dev);
    let points = map(&[("d", pt("D", &[("poll_s", Value::Float(0.4))]))]);
    // no ping in between: every request is the read of `D`
    let h = start::<F>(tree(addr.port(), &[("ping_s", Value::Float(60.0))], points)).await;
    wait("good", || val(&h, "d") == Some(int(0x108))).await;
    for (n, stray) in [(1, Stray::Connection), (2, Stray::Service)] {
        dev.lock().unwrap().stray_next = Some(stray);
        // the counter is a diagnostics leaf: published at most every 10 s
        wait_for("counted", Duration::from_secs(30), || {
            assert_eq!(val(&h, "d"), Some(int(0x108)), "{stray:?}");
            matches!(h.ctx().last("c1/late_replies").map(|s| s.v), Some(Value::UInt(k)) if k >= n)
        })
        .await;
        assert_eq!(q(&h, "d"), Some(Quality::Good), "{stray:?}");
    }
    h.stop().await;
}

/// `dtype: bool` on an element of an array that is no BOOL array, and a
/// bit beyond the integer, are point errors, read and written; a BOOL
/// array's element is not written as a number.
async fn a_bit_the_tag_does_not_have_is_refused<F: Form>() {
    let (addr, dev, _sim) = sim::spawn("127.0.0.1:0").await.unwrap();
    demo(&dev);
    let b = [
        ("dtype", Value::from("bool")),
        ("writable", Value::Bool(true)),
    ];
    let w = [("writable", Value::Bool(true))];
    let points = map(&[
        ("elem", pt("Big[37]", &b)),
        ("far", pt("I.20", &w)),
        ("word", pt("Bits[1]", &w)),
        ("ok", pt("Bits[37]", &b)),
        ("bit", pt("I.15", &w)),
    ]);
    let h = start::<F>(tree(addr.port(), &[], points)).await;
    wait("polled", || {
        ["elem", "far", "word"]
            .iter()
            .all(|p| q(&h, p) == Some(Quality::Bad))
            && val(&h, "ok") == Some(Value::Bool(true))
            && val(&h, "bit") == Some(Value::Bool(true))
    })
    .await;
    let writes = dev.lock().unwrap().c.writes;
    let data = |name: &str| dev.lock().unwrap().tag(None, name).unwrap().data.clone();
    let before = (data("Big"), data("I"), data("Bits"));
    for (p, v, text) in [
        ("elem", Value::Bool(true), "array of DINT"),
        ("far", Value::Bool(true), "INT of 16"),
        ("word", Value::UInt(7), "BOOL array"),
    ] {
        let att = h
            .set(&format!("c1/d1/{p}"), v, Some(h.ptok(Perm::Write)))
            .await;
        assert_ne!(status(&att), Some(Status::Ok), "{p}");
        assert!(err_text(&att).contains(text), "{p}: {}", err_text(&att));
    }
    assert_eq!((data("Big"), data("I"), data("Bits")), before);
    assert_eq!(dev.lock().unwrap().c.writes, writes, "nothing sent");
    h.stop().await;
}

/// What a target claims about its templates is bounded: a definition of
/// 16 GB is not read, hidden members count towards the work of a book.
async fn the_book_is_bounded<F: Form>() {
    let (addr, dev, _sim) = sim::spawn("127.0.0.1:0").await.unwrap();
    demo(&dev);
    {
        let mut p = dev.lock().unwrap();
        let hidden = (0..3000u32)
            .map(|k| Member {
                name: "__h".into(),
                info: 0,
                ty: SymType::of(CipType::Sint, 0),
                offset: k,
            })
            .collect();
        p.add_template(0x0303, "Opaque", hidden, 3000);
        p.add(None, "Many", SimType::Struct(0x0303), &[100]);
    }
    let h = start::<F>(tree(addr.port(), &[], map(&[]))).await;
    wait("connected", || {
        state(&h, "c1/d1").as_deref() == Some("connected")
    })
    .await;
    let (st, v, msg) = act(&h, "c1/d1", "read_register_book", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert_eq!(field(&v.unwrap(), "truncated"), &Value::Bool(true));

    dev.lock().unwrap().claimed_words = Some(u32::MAX);
    let (st, v, msg) = act(&h, "c1/d1", "read_register_book", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let rows = rows(&v.unwrap());
    let motor = rows
        .iter()
        .find(|r| field(r, "address") == &Value::from("Motor"))
        .expect("Motor has one row, without its members");
    assert_eq!(field(motor, "point"), &Value::Bool(false));
    h.stop().await;
}

/// The tag list as a register book, then points made of it live; a second
/// `create_from_book` with merge adds only new ids.
async fn register_book_creates_points<F: Form>() {
    let (addr, dev, _sim) = sim::spawn("127.0.0.1:0").await.unwrap();
    demo(&dev);
    dev.lock().unwrap().page = 4; // the list comes in pages
    let h = start::<F>(tree(addr.port(), &[], map(&[("d", pt("D", &[]))]))).await;
    wait("d", || val(&h, "d").is_some()).await;
    let args = map(&[("program", "*".into())]);
    let (st, v, msg) = act(&h, "c1/d1", "read_register_book", args, Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let book = v.unwrap();
    let rows = rows(&book);
    let ids: Vec<String> = rows
        .iter()
        .map(|r| match field(r, "id") {
            Value::Str(s) => s.clone(),
            other => panic!("{other:?}"),
        })
        .collect();
    for id in [
        "b",
        "d",
        "levels",
        "name",
        "motor_speed",
        "motor_run",
        "motor_faults",
        "motor_label",
        "program_mainprogram_count",
        "motors_0_speed",
        "motors_2_faults",
        "motors_1_label",
        "bits_0",
        "bits_37",
        "bits_63",
    ] {
        assert!(ids.contains(&id.to_owned()), "{id} in {ids:?}");
    }
    assert!(
        !ids.iter()
            .any(|i| i.contains("hidden") || i.contains("zzzz")),
        "{ids:?}"
    );
    let row = |id: &str| {
        rows.iter()
            .find(|r| field(r, "id") == &Value::from(id))
            .unwrap()
            .clone()
    };
    assert!(!ids.contains(&"motors".to_owned()), "{ids:?}");
    assert!(!ids.contains(&"bits_64".to_owned()), "{ids:?}");
    assert_eq!(field(&row("bits_37"), "dtype"), &Value::from("bool"));
    assert_eq!(field(&row("bits_37"), "address"), &Value::from("Bits[37]"));
    assert_eq!(
        field(&row("motors_2_speed"), "address"),
        &Value::from("Motors[2].Speed")
    );
    assert_eq!(field(&row("motors_1_run"), "dtype"), &Value::from("bool"));
    assert_eq!(field(&row("motor_label"), "dtype"), &Value::from("string"));
    assert_eq!(field(&row("levels"), "count"), &Value::UInt(10));

    let args = map(&[
        (
            "select",
            "motor_*, levels, program_*, motors_*, bits_*".into(),
        ),
        ("poll_s", Value::Float(0.1)),
    ]);
    let (st, v, msg) = act(&h, "c1/d1", "create_from_book", args, Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    println!("create_from_book: {v:?}");
    wait("motor points polled", || {
        val(&h, "tags/motor_speed") == Some(Value::Float(1450.5))
            && val(&h, "tags/motor_label") == Some(Value::from("pump"))
            && val(&h, "tags/program_mainprogram_count") == Some(int(77))
            && matches!(val(&h, "tags/motor_faults"), Some(Value::Array(a)) if a.len() == 4)
            && val(&h, "tags/motors_1_speed") == Some(Value::Float(-3.25))
            && val(&h, "tags/motors_1_run") == Some(Value::Bool(true))
            && val(&h, "tags/motors_0_run") == Some(Value::Bool(false))
            && val(&h, "tags/motors_2_label") == Some(Value::from("fan"))
            && val(&h, "tags/bits_37") == Some(Value::Bool(true))
            && val(&h, "tags/bits_36") == Some(Value::Bool(false))
            && val(&h, "tags/bits_5") == Some(Value::Bool(false))
    })
    .await;
    // the 64 bits of `Bits` are two reads of its words per poll, not 64
    let reads = || {
        dev.lock()
            .unwrap()
            .c
            .reads
            .get("bits")
            .copied()
            .unwrap_or(0)
    };
    let motors = || {
        dev.lock()
            .unwrap()
            .c
            .reads
            .get("motors")
            .copied()
            .unwrap_or(0)
    };
    let (b0, m0) = (reads(), motors());
    tokio::time::sleep(Duration::from_millis(500)).await;
    let (b, m) = (reads() - b0, motors() - m0);
    // ~5 polls of 2 words; the motors' rows each read once a poll
    // (64 reads a poll without sharing, 5 times the motors' 12)
    assert!(b > 0 && b * 3 < m, "bits {b}, motors {m}");
    // merge: only what is new
    let args = map(&[("select", "*".into())]);
    let (st, v, msg) = act(&h, "c1/d1", "create_from_book", args, Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    assert!(
        matches!(field(&v, "skipped"), Value::Array(a) if !a.is_empty()),
        "{v:?}"
    );
    wait("r polled", || val(&h, "tags/r") == Some(Value::Float(21.5))).await;
    h.stop().await;
}

/// `identity`, `read_tag` and the levels they need.
async fn identity_and_read_tag<F: Form>() {
    let (addr, dev, _sim) = sim::spawn("127.0.0.1:0").await.unwrap();
    demo(&dev);
    let h = start::<F>(tree(addr.port(), &[], map(&[]))).await;
    wait("connected", || {
        state(&h, "c1/d1").as_deref() == Some("connected")
    })
    .await;
    let (st, v, msg) = act(&h, "c1/d1", "identity", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    assert_eq!(
        field(&v, "product_name"),
        &Value::from("1756-L83E/B WYRM sim")
    );
    assert_eq!(field(&v, "revision"), &Value::from("33.011"));
    assert_eq!(field(&v, "serial"), &Value::from("C0FFEE01"));

    let (st, _, _) = act(
        &h,
        "c1/d1",
        "read_tag",
        map(&[("tag", "D".into())]),
        Perm::Read,
    )
    .await;
    assert_eq!(st, Some(Status::PermissionDenied));
    let (st, v, msg) = act(
        &h,
        "c1/d1",
        "read_tag",
        map(&[("tag", "Big".into()), ("count", Value::UInt(1000))]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    let v = v.unwrap();
    assert_eq!(field(&v, "type"), &Value::from("dint"));
    assert_eq!(field(&v, "bytes"), &Value::UInt(4000));
    let (st, v, msg) = act(
        &h,
        "c1/d1",
        "read_tag",
        map(&[("tag", "Motor".into()), ("dtype", "string".into())]),
        Perm::Config,
    )
    .await;
    assert_ne!(st, Some(Status::Ok), "{v:?}");
    assert!(msg.contains("not a STRING"), "{msg}");
    let (st, _, msg) = act(
        &h,
        "c1/d1",
        "read_tag",
        map(&[("tag", "Nope".into())]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::InvalidParameter), "{msg}");
    h.stop().await;
}

/// Stopping the connection closes the controller's connection (Forward
/// Close) instead of leaving it to time out.
async fn a_stopped_connection_closes_its_connections<F: Form>() {
    let (addr, dev, _sim) = sim::spawn("127.0.0.1:0").await.unwrap();
    demo(&dev);
    let h = start::<F>(tree(addr.port(), &[], map(&[("d", pt("D", &[]))]))).await;
    wait("open", || {
        val(&h, "d").is_some() && dev.lock().unwrap().connections() == 1
    })
    .await;
    let (st, _, msg) = act(&h, "c1", "stop", map(&[]), Perm::Config).await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    wait("closed", || dev.lock().unwrap().connections() == 0).await;
    assert!(dev.lock().unwrap().c.forward_closes >= 1);
    h.stop().await;
}

fn motor_value(speed: f64, run: bool, faults: [i64; 4], label: &str) -> Value {
    map(&[
        ("Speed", Value::Float(speed)),
        ("Run", Value::Bool(run)),
        (
            "Faults",
            Value::Array(faults.iter().map(|f| int(*f)).collect()),
        ),
        ("Label", Value::from(label)),
    ])
}

/// A whole structure read as a map by its template and written whole
/// with its structure handle; a map that misses a member or names an
/// unknown one is refused before anything is sent.
async fn whole_structures_read_and_write<F: Form>() {
    let (addr, dev, _sim) = sim::spawn("127.0.0.1:0").await.unwrap();
    demo(&dev);
    let st = [
        ("dtype", Value::from("struct")),
        ("writable", Value::Bool(true)),
    ];
    let points = map(&[
        ("motor", pt("Motor", &st)),
        ("m1", pt("Motors[1]", &st)),
        ("auto", pt("Motor", &[])),
        ("not_struct", pt("D", &[("dtype", "struct".into())])),
    ]);
    let h = start::<F>(tree(addr.port(), &[], points)).await;
    wait("motor", || val(&h, "motor").is_some()).await;
    assert_eq!(
        val(&h, "motor"),
        Some(motor_value(1450.5, true, [0, 0, 42, 0], "pump"))
    );
    wait("auto refused", || q(&h, "auto") == Some(Quality::Bad)).await;
    wait("a DINT is no struct", || {
        q(&h, "not_struct") == Some(Quality::Bad)
    })
    .await;

    let tok = || Some(h.ptok(Perm::Write));
    let v = motor_value(-7.25, true, [1, 2, 3, 4], "conveyor");
    let att = h.set("c1/d1/m1", v.clone(), tok()).await;
    assert_eq!(status(&att), Some(Status::Ok), "{}", err_text(&att));
    assert_eq!(val(&h, "m1"), Some(v));
    {
        let p = dev.lock().unwrap();
        let d = &p.tag(None, "Motors").unwrap().data;
        assert_eq!(&d[112..116], &(-7.25f32).to_le_bytes());
        assert_eq!(d[116], 1, "Run in its host byte");
        assert_eq!(&d[112 + 8..112 + 12], &1i32.to_le_bytes());
        assert_eq!(&d[112 + 24..112 + 28], &8i32.to_le_bytes(), "LEN");
        assert!(d[..112].iter().all(|b| *b == 0), "element 0 untouched");
        assert!(p.c.writes >= 1);
    }
    let writes = dev.lock().unwrap().c.writes;
    // missing and unknown members, a text too long, not a map
    let Value::Map(mut m) = motor_value(1.0, false, [0; 4], "x") else {
        unreachable!()
    };
    m.remove("Faults");
    let att = h.set("c1/d1/motor", Value::Map(m.clone()), tok()).await;
    assert!(
        err_text(&att).contains("members missing: Faults"),
        "{}",
        err_text(&att)
    );
    m.insert("Faults".into(), Value::Array(vec![int(0); 4]));
    m.insert("Torque".into(), Value::Float(1.0));
    let att = h.set("c1/d1/motor", Value::Map(m.clone()), tok()).await;
    assert!(err_text(&att).contains("Torque"), "{}", err_text(&att));
    m.remove("Torque");
    m.insert("Label".into(), Value::from("y".repeat(83)));
    let att = h.set("c1/d1/motor", Value::Map(m), tok()).await;
    assert!(err_text(&att).contains("Label"), "{}", err_text(&att));
    let att = h.set("c1/d1/motor", Value::Float(1.0), tok()).await;
    assert_ne!(status(&att), Some(Status::Ok));
    assert_eq!(dev.lock().unwrap().c.writes, writes, "nothing sent");
    assert_eq!(
        val(&h, "motor"),
        Some(motor_value(1450.5, true, [0, 0, 42, 0], "pump"))
    );
    h.stop().await;
}

/// The status bits of a built-in type are bits 29 to 31 of a DINT; a
/// structure with a hidden member that hosts no BOOL is read, not written.
async fn structure_bits_of_a_dint_and_hidden_members<F: Form>() {
    let (addr, dev, _sim) = sim::spawn("127.0.0.1:0").await.unwrap();
    let member = |name: &str, info: u16, ty: SymType, offset: u32| Member {
        name: name.into(),
        info,
        ty,
        offset,
    };
    let dint = SymType::of(CipType::Dint, 0);
    let bool_ = SymType(u16::from(CipType::Bool.code()));
    {
        let mut p = dev.lock().unwrap();
        p.add_template(
            0x0F83,
            "TIMER",
            vec![
                member("__ctl", 0, dint, 0),
                member("PRE", 0, dint, 4),
                member("ACC", 0, dint, 8),
                member("EN", 31, bool_, 0),
                member("DN", 29, bool_, 0),
            ],
            12,
        );
        p.add(None, "T", SimType::Struct(0x0F83), &[]);
        p.add_template(
            0x0404,
            "Block",
            vec![member("Out", 0, dint, 0), member("__state", 0, dint, 4)],
            8,
        );
        p.add(None, "Fb", SimType::Struct(0x0404), &[]);
    }
    set(&dev, None, "T", 0, &(1u32 << 29).to_le_bytes());
    set(&dev, None, "Fb", 4, &[9]);
    let st = [
        ("dtype", Value::from("struct")),
        ("writable", Value::Bool(true)),
    ];
    let h = start::<F>(tree(
        addr.port(),
        &[],
        map(&[("t", pt("T", &st)), ("fb", pt("Fb", &st))]),
    ))
    .await;
    let timer = |en: bool, dn: bool| {
        map(&[
            ("PRE", int(0)),
            ("ACC", int(0)),
            ("EN", Value::Bool(en)),
            ("DN", Value::Bool(dn)),
        ])
    };
    let fb = map(&[("Out", int(0))]);
    wait("read", || {
        val(&h, "t") == Some(timer(false, true)) && val(&h, "fb") == Some(fb.clone())
    })
    .await;
    let tok = || Some(h.ptok(Perm::Write));
    let att = h.set("c1/d1/t", timer(true, false), tok()).await;
    assert_eq!(status(&att), Some(Status::Ok), "{}", err_text(&att));
    let att = h.set("c1/d1/fb", fb, tok()).await;
    assert!(err_text(&att).contains("__state"), "{}", err_text(&att));
    {
        let p = dev.lock().unwrap();
        assert_eq!(
            p.tag(None, "T").unwrap().data[..4],
            (1u32 << 31).to_le_bytes()
        );
        assert_eq!(p.tag(None, "Fb").unwrap().data[4], 9, "hidden state kept");
    }
    h.stop().await;
}

/// An SLC-like data table: I1, N7, F8, B3, T4, C5, L10, ST9.
fn pccc_files(dev: &Device) {
    use wyrm_link_enip::pccc::FileType;
    let mut p = dev.lock().unwrap();
    p.add_file(1, FileType::Input, 4);
    p.add_file(3, FileType::Bit, 4);
    p.add_file(4, FileType::Timer, 2);
    p.add_file(5, FileType::Counter, 2);
    p.add_file(7, FileType::Integer, 256);
    p.add_file(8, FileType::Float, 4);
    p.add_file(9, FileType::String, 1);
    p.add_file(10, FileType::Long, 2);
    let put = |p: &mut sim::Plc, f: u16, at: usize, b: &[u8]| {
        p.file_mut(f).unwrap()[at..at + b.len()].copy_from_slice(b);
    };
    put(&mut p, 7, 0, &(-12i16).to_le_bytes());
    for k in 0..3i16 {
        put(&mut p, 7, 4 + 2 * k as usize, &(100 + k).to_le_bytes());
    }
    put(&mut p, 7, 400, &777i16.to_le_bytes());
    put(&mut p, 8, 4, &2.5f32.to_le_bytes());
    put(&mut p, 3, 0, &(1u16 << 5).to_le_bytes());
    put(&mut p, 3, 4, &(1u16 << 4).to_le_bytes()); // B3/36
    put(&mut p, 4, 0, &(1u16 << 13).to_le_bytes()); // T4:0/DN
    put(&mut p, 4, 2, &5000i16.to_le_bytes()); // .PRE
    put(&mut p, 4, 4, &1234i16.to_le_bytes()); // .ACC
    put(&mut p, 5, 2, &10i16.to_le_bytes()); // C5:0.PRE
    put(&mut p, 10, 4, &(-70_000i32).to_le_bytes());
    // ST9:0 "SLC": LEN 3, characters in swapped pairs
    put(&mut p, 9, 0, &[3, 0, b'L', b'S', 0, b'C']);
}

fn pccc_points() -> Value {
    let w = [("writable", Value::Bool(true))];
    map(&[
        ("n0", pt("N7:0", &w)),
        (
            "arr",
            pt(
                "N7:2",
                &[("count", Value::UInt(3)), ("writable", Value::Bool(true))],
            ),
        ),
        ("far", pt("N7:200", &[])),
        ("slot1", pt("I:1/3", &[])),
        ("slot2", pt("I:2", &[])),
        ("f1", pt("F8:1", &w)),
        ("b5", pt("B3:0/5", &w)),
        ("b37", pt("B3/37", &w)),
        ("b36", pt("B3/36", &[])),
        ("acc", pt("T4:0.ACC", &w)),
        ("pre", pt("T4:0.PRE", &[])),
        ("dn", pt("T4:0/DN", &[])),
        ("cpre", pt("C5:0.PRE", &[("scale", Value::Float(0.5))])),
        ("l1", pt("L10:1", &w)),
        ("st", pt("ST9:0", &w)),
        ("id", pt("@1/1/1", &[("dtype", "uint".into())])),
    ])
}

/// SLC 500 commands: data table addresses read in runs of a file, writes
/// typed, bits by masked write.
async fn pccc_slc_reads_and_writes<F: Form>() {
    let (addr, dev, _sim) = sim::spawn("127.0.0.1:0").await.unwrap();
    pccc_files(&dev);
    let devp = [
        ("protocol", Value::from("pccc")),
        ("route", Value::from("")),
        ("messaging", Value::from("unconnected")),
    ];
    let h = start::<F>(tree(addr.port(), &devp, pccc_points())).await;
    wait("pccc polled", || {
        val(&h, "n0") == Some(int(-12))
            && val(&h, "id") == Some(Value::UInt(1))
            && val(&h, "st").is_some()
    })
    .await;
    for (p, v) in [
        ("n0", int(-12)),
        ("arr", Value::Array(vec![int(100), int(101), int(102)])),
        ("far", int(777)),
        ("f1", Value::Float(2.5)),
        ("b5", Value::Bool(true)),
        ("b37", Value::Bool(false)),
        ("b36", Value::Bool(true)),
        ("acc", int(1234)),
        ("pre", int(5000)),
        ("dn", Value::Bool(true)),
        ("cpre", Value::Float(5.0)),
        ("l1", int(-70_000)),
        ("st", Value::from("SLC")),
    ] {
        assert_eq!(val(&h, p), Some(v), "{p}");
        assert_eq!(q(&h, p), Some(Quality::Good), "{p}");
    }
    // the points of a file come in runs: N7 in two (0..8, 200), one each
    // for F8, B3, T4, C5, L10, ST9, and one for each input slot: 10
    // reads a poll for 15 points
    let reads = || {
        dev.lock()
            .unwrap()
            .c
            .pccc
            .get(&wyrm_link_enip::pccc::SLC_READ)
            .copied()
            .unwrap_or(0)
    };
    let r0 = reads();
    wait("polls", || reads() >= r0 + 10 * 4).await;
    let r = reads() - r0;
    assert_eq!(r % 10, 0, "{r} reads are not whole polls of 10");

    let tok = || Some(h.ptok(Perm::Write));
    for (p, v) in [
        ("n0", int(-300)),
        ("arr", Value::Array(vec![int(7), int(8), int(9)])),
        ("f1", Value::Float(-0.75)),
        ("b37", Value::Bool(true)),
        ("b5", Value::Bool(false)),
        ("acc", int(42)),
        ("l1", int(123_456)),
        ("st", Value::from("hello SLC")),
    ] {
        let att = h.set(&format!("c1/d1/{p}"), v.clone(), tok()).await;
        assert_eq!(status(&att), Some(Status::Ok), "{p}: {}", err_text(&att));
        assert_eq!(val(&h, p), Some(v), "{p} read back");
    }
    {
        let mut p = dev.lock().unwrap();
        let b3 = p.file_mut(3).unwrap();
        assert_eq!(u16::from_le_bytes([b3[4], b3[5]]), 0b11 << 4, "B3/36 kept");
        assert_eq!(u16::from_le_bytes([b3[0], b3[1]]), 0, "B3:0/5 cleared");
        let st = p.file_mut(9).unwrap();
        assert_eq!(&st[..6], &[9, 0, b'e', b'h', b'l', b'l']);
        assert!(
            p.c.pccc
                .get(&wyrm_link_enip::pccc::SLC_MASKED_WRITE)
                .copied()
                >= Some(2)
        );
    }
    // refused before anything is sent: out of range, a text too long,
    // a read-only point
    let att = h.set("c1/d1/n0", int(40_000), tok()).await;
    assert_ne!(status(&att), Some(Status::Ok));
    let att = h.set("c1/d1/st", Value::from("x".repeat(83)), tok()).await;
    assert!(
        err_text(&att).contains("does not fit"),
        "{}",
        err_text(&att)
    );
    let att = h.set("c1/d1/far", int(1), tok()).await;
    assert_ne!(status(&att), Some(Status::Ok));

    // the processor in program mode: every PCCC point bad with the text,
    // the attribute goes on
    dev.lock().unwrap().pccc_status = Some(0x70);
    wait("program mode", || q(&h, "n0") == Some(Quality::Bad)).await;
    assert_eq!(q(&h, "id"), Some(Quality::Good));
    let (st, _, msg) = act(
        &h,
        "c1/d1",
        "read_tag",
        map(&[("tag", "N7:0".into())]),
        Perm::Config,
    )
    .await;
    assert_ne!(st, Some(Status::Ok));
    assert!(msg.contains("program mode"), "{msg}");
    dev.lock().unwrap().pccc_status = None;
    let (st, v, msg) = act(
        &h,
        "c1/d1",
        "read_tag",
        map(&[("tag", "T4:0.ACC".into())]),
        Perm::Config,
    )
    .await;
    assert_eq!(st, Some(Status::Ok), "{msg}");
    assert_eq!(field(&v.unwrap(), "value").as_f64(), Some(42.0));
    let (st, _, _) = act(&h, "c1/d1", "read_register_book", map(&[]), Perm::Read).await;
    assert_eq!(st, Some(Status::NotSupported));
    h.stop().await;
}

/// PLC-5 commands (word range read/write, read-modify-write) over a
/// connected session; addresses and tags on the wrong kind of device fail
/// their point only.
async fn pccc_plc5_and_the_wrong_protocol<F: Form>() {
    let (addr, dev, _sim) = sim::spawn("127.0.0.1:0").await.unwrap();
    pccc_files(&dev);
    demo(&dev);
    // 2.5 = 0x4020_0000, its high word first
    dev.lock().unwrap().file_mut(8).unwrap()[4..8].copy_from_slice(&[0x20, 0x40, 0, 0]);
    let devp = [
        ("protocol", Value::from("pccc")),
        ("pccc_commands", Value::from("plc5")),
    ];
    let w = [("writable", Value::Bool(true))];
    let points = map(&[
        ("n0", pt("N7:0", &w)),
        ("acc", pt("T4:0.ACC", &w)),
        ("b37", pt("B3/37", &w)),
        ("f1", pt("F8:1", &w)),
        ("input", pt("I:1", &w)),
        ("tag", pt("D", &[])),
    ]);
    let h = start::<F>(tree(addr.port(), &devp, points)).await;
    wait("plc5 polled", || {
        val(&h, "acc") == Some(int(1234)) && q(&h, "tag") == Some(Quality::Bad)
    })
    .await;
    assert_eq!(val(&h, "f1"), Some(Value::Float(2.5)));
    assert_eq!(q(&h, "input"), Some(Quality::Bad), "octal I/O is not read");
    let tok = || Some(h.ptok(Perm::Write));
    for (p, v) in [
        ("n0", int(5)),
        ("acc", int(-1)),
        ("b37", Value::Bool(true)),
        ("f1", Value::Float(-1.0)),
    ] {
        let att = h.set(&format!("c1/d1/{p}"), v.clone(), tok()).await;
        assert_eq!(status(&att), Some(Status::Ok), "{p}: {}", err_text(&att));
        assert_eq!(val(&h, p), Some(v), "{p} read back");
    }
    let att = h.set("c1/d1/input", int(1), tok()).await;
    assert!(err_text(&att).contains("octal"), "{}", err_text(&att));
    {
        let mut p = dev.lock().unwrap();
        assert_eq!(p.file_mut(8).unwrap()[4..8], [0x80, 0xBF, 0, 0]);
        let c = &p.c.pccc;
        assert!(c.get(&wyrm_link_enip::pccc::PLC5_READ).is_some(), "{c:?}");
        assert!(c.get(&wyrm_link_enip::pccc::PLC5_RMW).is_some(), "{c:?}");
        assert!(c.get(&wyrm_link_enip::pccc::SLC_READ).is_none(), "{c:?}");
    }
    h.stop().await;

    // a PCCC address on a Logix device
    let h = start::<F>(tree(
        addr.port(),
        &[],
        map(&[("n0", pt("N7:0", &[])), ("d", pt("D", &[]))]),
    ))
    .await;
    wait("logix", || {
        val(&h, "d") == Some(int(0x108)) && q(&h, "n0") == Some(Quality::Bad)
    })
    .await;
    h.stop().await;
}
