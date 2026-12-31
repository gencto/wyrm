//! `testdev` (`tests/driver_fixture`) as components, built once per test binary, and a link on it.

#![allow(dead_code, reason = "each test binary uses a part of it")]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use wyrm_core::Value;
use wyrm_link_sdk::driver::{Framework, Tree};
use wyrm_link_sdk::{Link, TestHarness};
use wyrm_link_wasm::driver::DriverConfig;
use wyrm_link_wasm::DriverLink;

#[path = "../driver_fixture/src/testdev.rs"]
pub mod testdev;

fn wasm32_installed() -> bool {
    Command::new("rustc")
        .args([
            "--print",
            "target-libdir",
            "--target",
            "wasm32-unknown-unknown",
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()))
        .is_some_and(|dir| dir.exists())
}

fn build(features: &str) -> Vec<u8> {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixture = crate_dir.join("tests/driver_fixture");
    // its own workspace: seed the lock file from the main one (same versions)
    std::fs::copy(
        crate_dir.join("../../Cargo.lock"),
        fixture.join("Cargo.lock"),
    )
    .expect("copy Cargo.lock");
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("driver-fixture");
    let out = Command::new(env!("CARGO"))
        .args([
            "build",
            "--release",
            "--target",
            "wasm32-unknown-unknown",
            "--manifest-path",
        ])
        .arg(fixture.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(&target)
        .args(["--features", features])
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .output()
        .expect("run cargo");
    assert!(
        out.status.success(),
        "fixture build failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let core = std::fs::read(
        target.join("wasm32-unknown-unknown/release/wyrm_link_wasm_driver_fixture.wasm"),
    )
    .expect("fixture wasm");
    wit_component::ComponentEncoder::default()
        .module(&core)
        .expect("component type")
        .validate(true)
        .encode()
        .expect("componentize")
}

/// The components of the list below are in the store of this process, and `other`, which needs an
/// interface that the host does not have. `false` (and a SKIP line) without the wasm32 target.
pub fn built(test: &str) -> bool {
    static BUILT: OnceLock<bool> = OnceLock::new();
    let ok = *BUILT.get_or_init(|| {
        if !wasm32_installed() {
            return false;
        }
        let root = std::env::temp_dir().join(format!("wyrm-testdev-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        for (name, features) in [
            ("testdev", ""),
            ("tcp", "tcp"),
            ("both", "both"),
            ("udp", "udp"),
            ("later", "later"),
            ("kind", "kind"),
            ("serial", "serial"),
            ("serial_later", "serial_later"),
            ("fickle", "fickle"),
            ("wild", "wild"),
            ("slow", "slow"),
        ] {
            std::fs::write(root.join(format!("{name}.wasm")), build(features)).unwrap();
        }
        let mut other = std::fs::read(root.join("tcp.wasm")).unwrap();
        let (had, now) = (b"wyrm:io/tcp@0.1.0", b"wyrm:io/raw@0.1.0");
        let at: Vec<usize> = (0..other.len() - had.len())
            .filter(|i| other[*i..].starts_with(had))
            .collect();
        for i in at {
            other[i..i + had.len()].copy_from_slice(now);
        }
        std::fs::write(root.join("other.wasm"), other).unwrap();
        wyrm_link_wasm::set_component_root(root);
        true
    });
    if !ok {
        eprintln!(
            "SKIP {test}: target wasm32-unknown-unknown is not installed \
             (rustup target add wasm32-unknown-unknown)"
        );
    }
    ok
}

/// The driver in one of its forms.
pub trait Form {
    type L: Link;
    fn config(tree: Tree) -> <Self::L as Link>::Config;
}

pub type H<F> = TestHarness<<F as Form>::L>;

/// The driver compiled in.
pub struct Native;

impl Form for Native {
    type L = Framework<testdev::TestDev>;
    fn config(tree: Tree) -> Tree {
        tree
    }
}

/// The driver as a component.
pub struct Component;

impl Form for Component {
    type L = DriverLink;
    fn config(tree: Tree) -> DriverConfig {
        config("testdev", tree)
    }
}

pub fn config(component: &str, tree: Tree) -> DriverConfig {
    DriverConfig {
        component: component.into(),
        memory_mb: 16,
        call_ms: 300,
        net: Default::default(),
        serial: Default::default(),
        opener: Default::default(),
        tree,
    }
}

pub async fn start<F: Form>(tree: Tree) -> H<F> {
    H::<F>::start(F::config(tree)).await
}

pub fn map(kv: &[(&str, Value)]) -> Value {
    Value::Map(
        kv.iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

pub fn tree(conns: &[(&str, Value)]) -> Tree {
    Tree(map(&[("connections", map(conns))]))
}

/// A connection with `params` and the device `d1` with `points`.
pub fn conn(params: &[(&str, Value)], points: &[(&str, Value)]) -> Value {
    let mut kv = params.to_vec();
    kv.push(("devices", map(&[("d1", map(&[("points", map(points))]))])));
    map(&kv)
}

/// A point that does `does` every `poll_s`.
pub fn point(does: &str, poll_s: f64) -> Value {
    map(&[("does", does.into()), ("poll_s", Value::Float(poll_s))])
}

pub fn value<L: Link>(h: &TestHarness<L>, path: &str) -> f64 {
    h.ctx()
        .last(path)
        .and_then(|s| s.v.as_f64())
        .unwrap_or(f64::NAN)
}

pub fn state<L: Link>(h: &TestHarness<L>, base: &str) -> Option<String> {
    match h.ctx().last(&format!("{base}/status"))?.v {
        Value::UInt(i) => wyrm_link_sdk::driver::NodeState::NAMES
            .get(i as usize)
            .map(|s| (*s).to_owned()),
        _ => None,
    }
}

pub async fn wait(what: &str, secs: u64, mut f: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(secs);
    while !f() {
        assert!(Instant::now() < end, "timeout: {what}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}
