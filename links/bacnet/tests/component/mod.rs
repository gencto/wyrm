//! The BACnet driver as a component, built once per test binary.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

/// The package name of the component in the store of this process.
const PACKAGE: &str = "bacnet";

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

fn build() -> Vec<u8> {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("bacnet-component");
    let out = Command::new(env!("CARGO"))
        .args([
            "build",
            "--release",
            "--lib",
            "--no-default-features",
            "--features",
            "wasm",
            "--target",
            "wasm32-unknown-unknown",
            "--manifest-path",
        ])
        .arg(crate_dir.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(&target)
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .output()
        .expect("run cargo");
    assert!(
        out.status.success(),
        "component build failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let core = std::fs::read(target.join("wasm32-unknown-unknown/release/wyrm_link_bacnet.wasm"))
        .expect("core module");
    wit_component::ComponentEncoder::default()
        .module(&core)
        .expect("component type")
        .validate(true)
        .encode()
        .expect("componentize")
}

/// The package in the component store. `None`: no wasm32 target here.
pub fn package() -> Option<&'static str> {
    static BUILT: OnceLock<bool> = OnceLock::new();
    BUILT
        .get_or_init(|| {
            if !wasm32_installed() {
                return false;
            }
            let root = std::env::temp_dir().join(format!("wyrm-bacnet-{}", std::process::id()));
            std::fs::create_dir_all(&root).unwrap();
            std::fs::write(root.join(format!("{PACKAGE}.wasm")), build()).unwrap();
            wyrm_link_wasm::set_component_root(root);
            true
        })
        .then_some(PACKAGE)
}
