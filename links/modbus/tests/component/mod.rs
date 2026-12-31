//! The Modbus driver as a component, built once per test binary.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use wyrm_core::Status;
use wyrm_link_api::serial::SerialPorts;
use wyrm_link_api::AppError;
use wyrm_link_portable::io::SerialOpener;
use wyrm_link_sdk::driver::Tree;
use wyrm_link_wasm::driver::DriverConfig;
use wyrm_wasm_host::NetPolicy;

/// The package name of the component in the store of this process.
const PACKAGE: &str = "modbus";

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
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("modbus-component");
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
    let core = std::fs::read(target.join("wasm32-unknown-unknown/release/wyrm_link_modbus.wasm"))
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
            let root = std::env::temp_dir().join(format!("wyrm-modbus-{}", std::process::id()));
            std::fs::create_dir_all(&root).unwrap();
            std::fs::write(root.join(format!("{PACKAGE}.wasm")), build()).unwrap();
            wyrm_link_wasm::set_component_root(root);
            true
        })
        .then_some(PACKAGE)
}

/// A link that has nothing but the ports entered in its tree.
pub fn config(tree: Tree) -> DriverConfig {
    DriverConfig {
        component: PACKAGE.into(),
        memory_mb: 16,
        call_ms: 2000,
        net: NetPolicy::default(),
        serial: SerialPorts::default(),
        opener: SerialOpener::default(),
        tree,
    }
}

/// The system's way to open a port, with a pseudo-terminal at `device`. The settings are checked
/// and made as for a device; only macOS gives a pseudo-terminal no baud rate.
#[allow(
    dead_code,
    reason = "a test binary without a serial line does not open one"
)]
pub fn opener(device: &str, pty: &str) -> SerialOpener {
    let (device, pty) = (device.to_owned(), pty.to_owned());
    SerialOpener::new(move |path, s| {
        assert_eq!(path, device, "the path that was entered");
        let b = wyrm_link_portable::io::builder(&pty, s);
        let b = match cfg!(target_os = "macos") {
            true => b.baud_rate(0),
            false => b,
        };
        // the connection of a test before may still close it
        serialport::TTYPort::open(&b).map_err(|e| AppError::new(Status::Busy, e.to_string()))
    })
}
