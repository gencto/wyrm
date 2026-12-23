//! Host limits, sandbox and hot reload on WAT test guests.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

mod guests;

use std::time::{Duration, Instant};
use wyrm_core::hex::sha256_hex;
use wyrm_wasm_host::{
    component_world, ComponentWorld, DriverWorld, Error, FlowNode, Host, Limits, LinkDriver,
    NetPolicy, NodeWorld, PointDriver, PointWorld, Slot, MAX_COMPONENT_HANDLES,
};

/// `~val` payload `{0: v, 1: good, 2: 1}` with a one-byte uint `v`.
fn sample(v: u8) -> Vec<u8> {
    assert!(v < 24);
    vec![0xa3, 0x00, v, 0x01, 0x00, 0x02, 0x01]
}

/// `[["out", sample(v)]]`.
fn emits(v: u8) -> Vec<u8> {
    let mut e = vec![0x81, 0x82, 0x63, b'o', b'u', b't'];
    e.extend(sample(v));
    e
}

fn node(host: &Host, bytes: &[u8], limits: Limits) -> FlowNode {
    let art = host.load::<NodeWorld>(bytes).expect("load");
    FlowNode::new(Slot::new(art), vec![0xf6], limits)
}

#[test]
fn node_computes_output_and_state() {
    let host = Host::new().unwrap();
    let bytes = guests::add(1);
    let art = host.load::<NodeWorld>(&bytes).unwrap();
    assert_eq!(art.sha256(), sha256_hex(&bytes));
    let mut n = FlowNode::new(Slot::new(art), vec![0xf6], Limits::default());
    n.start().unwrap();
    let (out, st) = n.process("in", &sample(5), &[]).unwrap();
    assert_eq!(out, emits(6));
    assert_eq!(st, vec![1]);
    let (out, st) = n.process("in", &sample(9), &st).unwrap();
    assert_eq!(out, emits(10));
    assert_eq!(st, vec![2]);
    assert!(n.fuel_used() > 0);
}

#[test]
fn fuel_limit_traps_and_instance_recovers() {
    let host = Host::new().unwrap();
    let limits = Limits {
        fuel: 100_000,
        time: Duration::from_secs(1),
        ..Limits::default()
    };
    let mut n = node(&host, &guests::spin(), limits);
    let t = Instant::now();
    assert_eq!(n.process("in", &sample(1), &[]), Err(Error::Fuel(100_000)));
    assert!(t.elapsed() < Duration::from_millis(900), "fuel, not time");
    // the next call runs on a fresh instance and traps the same way
    assert_eq!(n.process("in", &sample(1), &[]), Err(Error::Fuel(100_000)));

    // a well-behaved node stays usable after its own trap: swap in `add`
    // after a spin trap on the same runner
    n.slot()
        .swap(host.load::<NodeWorld>(&guests::add(2)).unwrap());
    assert_eq!(
        n.process("in", &sample(1), &[]).unwrap(),
        (emits(3), vec![1])
    );
}

#[test]
fn time_limit_interrupts() {
    let host = Host::new().unwrap();
    let limits = Limits {
        fuel: u64::MAX / 2,
        time: Duration::from_millis(50),
        ..Limits::default()
    };
    let mut n = node(&host, &guests::spin(), limits);
    let t = Instant::now();
    assert_eq!(
        n.process("in", &sample(1), &[]),
        Err(Error::Time(Duration::from_millis(50)))
    );
    assert!(t.elapsed() < Duration::from_secs(2));
}

#[test]
fn memory_limit_traps() {
    let host = Host::new().unwrap();
    let limits = Limits {
        memory_bytes: 1 << 20,
        ..Limits::default()
    };
    // 64 pages = 4 MiB above the 1 MiB limit
    let mut n = node(&host, &guests::grow(64), limits);
    assert_eq!(
        n.process("in", &sample(1), &[]),
        Err(Error::Memory(1 << 20))
    );
    // within the limit the guest runs and answers its own error
    let mut n = node(&host, &guests::grow(4), limits);
    assert_eq!(
        n.process("in", &sample(1), &[]),
        Err(Error::Guest("grown".into()))
    );
}

/// Links of one package start together: the component is compiled once.
#[test]
fn loads_of_one_component_at_a_time_compile_it_once() {
    let host = Host::new().unwrap();
    let bytes = guests::add(7);
    std::thread::scope(|s| {
        for _ in 0..6 {
            s.spawn(|| host.load::<NodeWorld>(&bytes).map(|_| ()).unwrap());
        }
    });
    assert_eq!(host.compiles(), 1);
    // another component has a turn of its own
    host.load::<NodeWorld>(&guests::add(8)).unwrap();
    assert_eq!(host.compiles(), 2);
}

#[test]
fn hot_reload_swaps_behavior_and_keeps_state() {
    let host = Host::new().unwrap();
    let mut n = node(&host, &guests::add(1), Limits::default());
    let (out, st) = n.process("in", &sample(5), &[]).unwrap();
    assert_eq!(out, emits(6));
    let old = n
        .slot()
        .swap(host.load::<NodeWorld>(&guests::add(10)).unwrap());
    assert_eq!(old.sha256(), sha256_hex(guests::add(1)));
    assert_eq!(n.slot().sha256(), sha256_hex(guests::add(10)));
    // same runner, same state blob, new code
    let (out, st) = n.process("in", &sample(5), &st).unwrap();
    assert_eq!(out, emits(15));
    assert_eq!(st, vec![2]);
}

#[test]
fn no_filesystem_or_network_imports() {
    let host = Host::new().unwrap();
    for import in [
        "wasi:filesystem/types@0.2.0",
        "wasi:filesystem/preopens@0.2.0",
        "wasi:sockets/tcp@0.2.0",
        "wasi:sockets/udp@0.2.0",
        "wasi:http/outgoing-handler@0.2.0",
        "wyrm:any/thing",
    ] {
        match host.load::<NodeWorld>(&guests::importing(import)) {
            Err(Error::Denied(name)) => assert_eq!(name, import),
            Err(e) => panic!("{import}: {e}"),
            Ok(_) => panic!("{import}: loaded"),
        }
    }
}

/// A trap that is no limit is `Error::Trap` with the engine's reason, and the next call runs
/// on a fresh instance.
#[test]
fn a_trap_is_reported_and_the_instance_recovers() {
    let host = Host::new().unwrap();
    let mut n = node(&host, &guests::trap(), Limits::default());
    for _ in 0..2 {
        match n.process("in", &sample(1), &[]) {
            Err(Error::Trap(m)) => assert!(m.contains("unreachable"), "{m}"),
            other => panic!("{other:?}"),
        }
    }
    n.slot()
        .swap(host.load::<NodeWorld>(&guests::add(2)).unwrap());
    assert_eq!(
        n.process("in", &sample(1), &[]).unwrap(),
        (emits(3), vec![1])
    );
}

/// The host turns on exactly `GUEST_FEATURES` and every other WebAssembly feature off, so
/// the engine's defaults decide nothing. Each feature outside the set is refused when a
/// component is loaded: no guest reaches the engine's code for it (RUSTSEC-2026-0567 atomics
/// without `threads`, -0570 GC instructions in a build without `gc`, -0573 GC heap).
#[test]
fn features_outside_the_set_are_refused_at_load() {
    let host = Host::new().unwrap();
    // the plain node loads: the refusals below are about the added declaration
    host.load::<NodeWorld>(&guests::with_core("")).unwrap();
    for (what, decls) in [
        ("gc: struct type", "(type $s (struct (field i32)))"),
        (
            "gc: function subtype and ref.test",
            "(type $t (sub (func))) (func $f (type $t)) (elem declare func $f)
             (func (result i32) (ref.test (ref $t) (ref.func $f)))",
        ),
        (
            "gc: ref.i31",
            "(func (result i32) (i31.get_s (ref.i31 (i32.const 1))))",
        ),
        (
            "function references: call_ref",
            "(type $ft (func)) (func $g (type $ft)) (elem declare func $g)
             (func (call_ref $ft (ref.func $g)))",
        ),
        ("gc types: externref", "(func (param externref))"),
        (
            "wide arithmetic: i64.add128",
            "(func (result i64 i64)
               (i64.add128 (i64.const 1) (i64.const 2) (i64.const 3) (i64.const 4)))",
        ),
        ("exceptions", "(tag $e (param i32))"),
        ("threads: shared memory", "(memory $shared 1 1 shared)"),
        (
            "threads: atomics",
            "(func (result i32) (i32.atomic.load (i32.const 0)))",
        ),
        ("custom page sizes", "(memory $small 1 (pagesize 1))"),
    ] {
        match host.load::<NodeWorld>(&guests::with_core(decls)) {
            Err(Error::Invalid(_)) => {}
            Err(e) => panic!("{what}: {e}"),
            Ok(_) => panic!("{what}: loaded"),
        }
    }
}

/// The accepted set, one guest per feature of `GUEST_FEATURES`: what the host has always
/// run. A feature that stops loading here breaks packages in the field.
#[test]
fn features_of_the_set_load_and_run() {
    let host = Host::new().unwrap();
    for (what, decls) in [
        (
            "sign extension",
            "(func (result i32) (i32.extend8_s (i32.const 1)))",
        ),
        (
            "saturating conversions",
            "(func (result i32) (i32.trunc_sat_f32_s (f32.const 1)))",
        ),
        (
            "multi-value",
            "(func (result i32 i32) (i32.const 1) (i32.const 2))",
        ),
        (
            "bulk memory",
            "(func (memory.fill (i32.const 0) (i32.const 0) (i32.const 0)))",
        ),
        (
            "reference types: funcref",
            "(table $t 1 funcref) (func (result funcref) (table.get $t (i32.const 0)))",
        ),
        ("simd", "(func (result v128) (v128.const i64x2 0 0))"),
        (
            "relaxed simd",
            "(func (param v128 v128) (result v128)
               (i8x16.relaxed_swizzle (local.get 0) (local.get 1)))",
        ),
        (
            "tail calls",
            "(func $one (result i32) (i32.const 1)) (func (result i32) (return_call $one))",
        ),
        (
            "extended constants",
            "(global i32 (i32.add (i32.const 1) (i32.const 2)))",
        ),
        ("multi-memory", "(memory $second 1)"),
        ("memory64", "(memory $wide i64 1)"),
    ] {
        let art = match host.load::<NodeWorld>(&guests::with_core(decls)) {
            Ok(a) => a,
            Err(e) => panic!("{what}: {e}"),
        };
        let mut n = FlowNode::new(Slot::new(art), vec![0xf6], Limits::default());
        // the guest answers `err("")`: it was instantiated and it ran
        assert_eq!(
            n.process("in", &sample(1), &[]),
            Err(Error::Guest(String::new())),
            "{what}"
        );
    }
}

/// An import is told by its own name. `(implements "…")` names an interface for an import
/// called something else. The engine has that proposal off (`Invalid`); were it on, the host
/// defines no import of that name (`Denied`). Either way the component does not load.
#[test]
fn an_import_that_only_implements_a_known_interface_is_refused() {
    let host = Host::new().unwrap();
    let bytes = guests::importing_as(r#""backdoor" (implements "wyrm:link/tcp@0.1.0")"#);
    match host.load::<DriverWorld>(&bytes) {
        Err(Error::Invalid(_)) => {}
        Err(Error::Denied(name)) => assert_eq!(name, "backdoor"),
        Err(e) => panic!("{e}"),
        Ok(_) => panic!("loaded"),
    }
    assert!(host.load::<NodeWorld>(&bytes).is_err());
}

/// A store holds at most `MAX_COMPONENT_HANDLES` handle slots (ADR 0010, note of
/// 2026-12-01). A guest that makes its own resource handles runs up to the bound; one more
/// traps.
#[test]
fn component_handles_are_bounded() {
    let host = Host::new().unwrap();
    let max = u32::try_from(MAX_COMPONENT_HANDLES).unwrap();
    let mut n = node(&host, &guests::handles(max), Limits::default());
    // it ran to its answer `err("")`
    assert_eq!(
        n.process("in", &sample(1), &[]),
        Err(Error::Guest(String::new()))
    );
    let mut n = node(&host, &guests::handles(max + 1), Limits::default());
    match n.process("in", &sample(1), &[]) {
        Err(Error::Trap(m)) => assert!(m.contains("handle"), "{m}"),
        other => panic!("{other:?}"),
    }
    // the guests of the other tests have no resource and run under the bound
    let mut n = node(&host, &guests::add(1), Limits::default());
    assert_eq!(n.process("in", &sample(5), &[]).unwrap().0, emits(6));
}

/// Hostcall fuel counts what the host allocates, not what the guest holds (ADR 0010, note
/// of 2026-12-01): a `list<string>` argument costs `size_of::<String>()` per element on the
/// host (24 bytes on a 64-bit host, 12 on a 32-bit one) where the guest holds 8 (pointer and
/// length). With the fuel at the default memory limit, a list of empty strings is refused
/// from `memory / 24 + 1` elements on a 64-bit host, a third of the guest bytes the limit
/// allows. The worlds of
/// this host pass only `string` and `list<u8>` (one unit per byte), so this does not reach
/// them; it measures the bound for a world with a list of small values.
#[test]
fn hostcall_fuel_counts_host_side_sizes() {
    use wasmtime::component::{Component, Linker};
    use wasmtime::{Config, Engine, Store};
    let fuel = Limits::default().memory_bytes;
    let mut cfg = Config::new();
    cfg.wasm_component_model(true);
    let engine = Engine::new(&cfg).unwrap();
    // room for the list at any host width: 8 guest bytes per element, at most fuel / 12
    // elements (a 32-bit host)
    let pages = fuel / 65536 + 1;
    let text = format!(
        r#"(component
      (import "f" (func $f (param "xs" (list string))))
      (core module $libc (memory (export "memory") {pages}))
      (core instance $libc (instantiate $libc))
      (core func $f (canon lower (func $f) (memory (core memory $libc "memory"))))
      (core module $m
        (import "host" "f" (func $f (param i32 i32)))
        (func (export "run") (param $n i32) (call $f (i32.const 0) (local.get $n))))
      (core instance $i (instantiate $m (with "host" (instance (export "f" (func $f))))))
      (func (export "run") (param "n" u32) (canon lift (core func $i "run"))))"#
    );
    let component = Component::new(&engine, wat::parse_str(&text).unwrap()).unwrap();
    let mut linker = Linker::<usize>::new(&engine);
    linker
        .root()
        .func_wrap("f", |mut c, (xs,): (Vec<String>,)| {
            *c.data_mut() = xs.len();
            Ok(())
        })
        .unwrap();
    let per = std::mem::size_of::<String>();
    let most = fuel / per;
    let call = |n: usize| {
        let mut store = Store::new(&engine, 0usize);
        store.set_hostcall_fuel(fuel);
        let inst = linker.instantiate(&mut store, &component).unwrap();
        let run = inst
            .get_typed_func::<(u32,), ()>(&mut store, "run")
            .unwrap();
        run.call(&mut store, (u32::try_from(n).unwrap(),))
            .map(|()| *store.data())
    };
    assert_eq!(call(most).unwrap(), most);
    let refused = call(most + 1).unwrap_err();
    assert_eq!(
        refused.downcast_ref::<wasmtime::Trap>(),
        Some(&wasmtime::Trap::HostcallFuelExhausted),
        "{refused:?}"
    );
    println!(
        "hostcall fuel {fuel}: {most} empty strings pass ({} guest bytes), {} are refused",
        most * 8,
        most + 1
    );
}

#[test]
fn rejects_non_components_and_wrong_worlds() {
    let host = Host::new().unwrap();
    // a core module, not a component
    let core = wat::parse_str("(module)").unwrap();
    assert!(matches!(
        host.load::<NodeWorld>(&core),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        host.load::<NodeWorld>(b"not wasm"),
        Err(Error::Invalid(_))
    ));
    // a point driver is not a flow node and vice versa
    assert!(matches!(
        host.load::<NodeWorld>(&guests::register()),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        host.load::<PointWorld>(&guests::add(1)),
        Err(Error::Invalid(_))
    ));
}

#[test]
fn point_driver_reads_and_writes() {
    let host = Host::new().unwrap();
    let art = host.load::<PointWorld>(&guests::register()).unwrap();
    let mut d = PointDriver::new(Slot::new(art), vec![0xa0], Limits::default());
    d.start().unwrap();
    let read = |v: u8| vec![0xa3, 0x00, v, 0x01, 0x00, 0x02, 0x00];
    assert_eq!(d.read(&[0xa0]).unwrap(), read(7));
    d.write(&[0xa0], &[12]).unwrap();
    assert_eq!(d.read(&[0xa0]).unwrap(), read(12));
    assert_eq!(
        d.write(&[0xa0], &[0x18, 100]),
        Err(Error::Guest("range".into()))
    );
    assert_eq!(d.read(&[0xa0]).unwrap(), read(12));
}

// ---------- wyrm:link/driver: network (ADR 0012) ----------

/// An echo server on loopback; `None` replies (accepts and stays silent).
fn tcp_server(echo: bool) -> u16 {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            std::thread::spawn(move || {
                let mut s = s;
                let mut buf = [0u8; 64];
                while let Ok(n) = s.read(&mut buf) {
                    if n == 0 {
                        return;
                    }
                    if echo {
                        let _ = s.write_all(&buf[..n]);
                    }
                }
            });
        }
    });
    port
}

fn pinger(net: &str, port: u16, limits: Limits) -> LinkDriver {
    let host = Host::new().unwrap();
    let art = host.load::<DriverWorld>(&guests::tcp_ping()).unwrap();
    LinkDriver::new(
        Slot::new(art),
        port.to_be_bytes().to_vec(),
        limits,
        NetPolicy::parse(net).unwrap(),
    )
}

#[test]
fn driver_reaches_only_listed_addresses() {
    let port = tcp_server(true);
    let mut d = pinger(&format!("127.0.0.1/32:{port}"), port, Limits::LINK);
    assert_eq!(d.read(b"").unwrap(), b"ping");
    assert_eq!(d.read(b"").unwrap(), b"ping", "again on the same instance");
    for net in [
        format!("10.0.0.0/8:{port}"),         // not the address
        format!("127.0.0.1/32:{}", port ^ 1), // not the port
        format!("0.0.0.0/0:{port}"),          // loopback needs an explicit entry
        String::new(),                        // no network
    ] {
        let mut d = pinger(&net, port, Limits::LINK);
        match d.read(b"") {
            Err(Error::Guest(m)) => assert!(m.contains("not in the link's net list"), "{net}: {m}"),
            other => panic!("{net}: {other:?}"),
        }
    }
}

#[test]
fn driver_io_ends_with_the_call() {
    let port = tcp_server(false);
    let limits = Limits {
        time: Duration::from_millis(300),
        ..Limits::LINK
    };
    let mut d = pinger(&format!("127.0.0.1:{port}"), port, limits);
    for _ in 0..2 {
        let t = Instant::now();
        // the guest asks recv for 5 s; the host gives it what is left of 300 ms
        let r = d.read(b"");
        assert!(
            t.elapsed() < Duration::from_millis(1500),
            "{:?}",
            t.elapsed()
        );
        assert!(
            matches!(&r, Err(Error::Guest(m)) if m.contains("timeout") || m.contains("no time left"))
                || matches!(r, Err(Error::Time(_))),
            "{r:?}"
        );
    }
}

#[test]
fn driver_world_takes_point_components_and_refuses_other_imports() {
    let host = Host::new().unwrap();
    // a `point` component (no imports) runs as a driver too
    let art = host.load::<DriverWorld>(&guests::register()).unwrap();
    let mut d = LinkDriver::new(Slot::new(art), vec![], Limits::LINK, NetPolicy::default());
    assert_eq!(d.read(b"").unwrap(), vec![0xa3, 0, 7, 1, 0, 2, 0]);
    for import in [
        "wasi:sockets/tcp@0.2.0",
        "wyrm:link/tcp@9.9.9",
        "wyrm:any/thing",
    ] {
        match host.load::<DriverWorld>(&guests::importing(import)) {
            Err(Error::Denied(name)) => assert_eq!(name, import),
            Err(e) => panic!("{import}: {e}"),
            Ok(_) => panic!("{import}: loaded"),
        }
    }
    // and the flow and point worlds still refuse the tcp import
    assert!(matches!(
        host.load::<PointWorld>(&guests::tcp_ping()),
        Err(Error::Denied(_))
    ));
}

#[test]
fn component_world_is_told_by_exports_and_imports() {
    assert_eq!(
        component_world(&guests::register()).unwrap(),
        ComponentWorld::Point
    );
    assert_eq!(
        component_world(&guests::tcp_ping()).unwrap(),
        ComponentWorld::Driver
    );
    // a flow node is none of the link worlds
    assert!(matches!(
        component_world(&guests::add(1)),
        Err(Error::Invalid(_))
    ));
    // a core module is not a component
    let core = wat::parse_str("(module)").unwrap();
    assert!(matches!(component_world(&core), Err(Error::Invalid(_))));
    assert!(matches!(component_world(b"junk"), Err(Error::Invalid(_))));
}
