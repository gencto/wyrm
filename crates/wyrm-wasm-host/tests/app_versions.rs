//! ADR 0025, ADR 0030, ADR 0086: the host runs components of `wyrm:app@0.1.0` (frozen, e.g. installed
//! scheduler packages), of `wyrm:app@0.2.0` (with `list` / `on-list`, frozen), of `wyrm:app@0.3.0`
//! (with `tls-connect`, `tls-upgrade`, `random-bytes`, frozen) and of `wyrm:app@0.4.0` (with
//! `wyrm:io`, `watch`, `on-check`, `on-values`) side by side.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

use std::path::Path;

use wit_parser::{LiftLowerAbi, ManglingAndAbi, Resolve};
use wyrm_wasm_host::{
    app_version, component_imports, component_world, AppWorld, ComponentWorld, DriverWorld,
    FrameworkWorld, Host, Import,
};

/// A component of the world in `wit/<dir>` whose functions all trap: enough to load it.
fn dummy(dir: &str) -> Vec<u8> {
    dummy_at(&Path::new(env!("CARGO_MANIFEST_DIR")).join("wit").join(dir))
}

fn dummy_at(dir: &Path) -> Vec<u8> {
    let mut resolve = Resolve::default();
    let (pkg, _) = resolve.push_path(dir).expect("wit");
    let world = resolve.select_world(&[pkg], Some("app")).expect("world");
    let mangling = ManglingAndAbi::Legacy(LiftLowerAbi::Sync);
    let mut module = wit_component::dummy_module(&resolve, world, mangling);
    wit_component::embed_component_metadata(
        &mut module,
        &resolve,
        world,
        wit_component::StringEncoding::UTF8,
        // the names every released guest toolchain writes (no `cm_canon_names`)
        false,
    )
    .expect("metadata");
    wit_component::ComponentEncoder::default()
        .module(&module)
        .expect("module")
        .validate(true)
        .encode()
        .expect("component")
}

#[test]
fn every_app_world_version_loads() {
    let host = Host::new().unwrap();
    for (dir, version) in [
        ("app", "0.1.0"),
        ("app2", "0.2.0"),
        ("app3", "0.3.0"),
        ("app4", "0.4.0"),
    ] {
        let bytes = dummy(dir);
        assert_eq!(
            component_world(&bytes).unwrap(),
            ComponentWorld::App,
            "{dir}"
        );
        let art = host
            .load::<AppWorld>(&bytes)
            .unwrap_or_else(|e| panic!("{dir}: {e}"));
        assert_eq!(art.app_version(), version, "{dir}");
        assert_eq!(app_version(&bytes).unwrap(), version, "{dir}");
    }
}

/// What a component imports of `wyrm:io` can be told without compiling it, and an app gets only the
/// interfaces of its world.
#[test]
fn the_imports_say_what_an_app_uses() {
    let all = component_imports(&dummy("app4")).unwrap();
    for i in [
        Import::AppHost4,
        Import::IoClock,
        Import::IoUdp,
        Import::IoSerial,
    ] {
        assert!(all.contains(&i), "{i:?} in {all:?}");
    }
    assert_eq!(
        component_imports(&dummy("app3")).unwrap(),
        [Import::AppHost3]
    );
    let wit =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("wit/app4/app.wit"))
            .unwrap()
            .replace("import wyrm:io/clock@0.1.0;", "import wyrm:io/poll@0.1.0;");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wit-app-poll");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("app.wit"), wit).unwrap();
    std::fs::create_dir_all(dir.join("deps/io")).unwrap();
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("wit/app4/deps/io/io.wit"),
        dir.join("deps/io/io.wit"),
    )
    .unwrap();
    match Host::new().unwrap().load::<AppWorld>(&dummy_at(&dir)) {
        Err(wyrm_wasm_host::Error::Denied(name)) => assert_eq!(name, "wyrm:io/poll@0.1.0"),
        Err(e) => panic!("not denied: {e}"),
        Ok(_) => panic!("loaded"),
    }
}

/// A `wyrm:app` version the host does not run is refused, at load and when told by its imports.
#[test]
fn an_unknown_app_world_version_is_refused() {
    let wit =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("wit/app3/app.wit"))
            .unwrap()
            .replace("package wyrm:app@0.3.0;", "package wyrm:app@9.9.9;");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("wit-app-9.9.9");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("app.wit"), wit).unwrap();
    let bytes = dummy_at(&dir);
    assert_eq!(component_world(&bytes).unwrap(), ComponentWorld::App);
    let e = app_version(&bytes).unwrap_err().to_string();
    assert!(e.contains("9.9.9"), "{e}");
    match Host::new().unwrap().load::<AppWorld>(&bytes) {
        Err(wyrm_wasm_host::Error::Denied(name)) => assert_eq!(name, "wyrm:app/host@9.9.9"),
        Err(e) => panic!("not denied: {e}"),
        Ok(_) => panic!("loaded"),
    }
}

/// Every `.wasm` under `WYRM_WASM_PACKAGES` (unpacked packages of `wyr repo build --form wasm`
/// and `wyr link pack`) loads on this host as the world its exports tell. Run it by hand
/// after an engine upgrade or a change of `GUEST_FEATURES`: what the guest toolchain emits
/// must stay inside the set. Without the variable it does nothing.
#[test]
fn built_packages_load() {
    let Some(root) = std::env::var_os("WYRM_WASM_PACKAGES") else {
        println!("SKIP: WYRM_WASM_PACKAGES is not set");
        return;
    };
    let host = Host::new().unwrap();
    let mut dirs = vec![std::path::PathBuf::from(root)];
    let mut loaded = 0;
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            if path.extension().and_then(|e| e.to_str()) != Some("wasm") {
                continue;
            }
            let bytes = std::fs::read(&path).unwrap();
            let name = path.display();
            let world = component_world(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
            match world {
                ComponentWorld::App => {
                    let art = host
                        .load::<AppWorld>(&bytes)
                        .unwrap_or_else(|e| panic!("{name}: {e}"));
                    println!("{name}: wyrm:app@{}", art.app_version());
                }
                ComponentWorld::Driver | ComponentWorld::Point => {
                    host.load::<DriverWorld>(&bytes)
                        .unwrap_or_else(|e| panic!("{name}: {e}"));
                    println!("{name}: {world:?}");
                }
                ComponentWorld::FrameworkDriver => {
                    host.load::<FrameworkWorld>(&bytes)
                        .unwrap_or_else(|e| panic!("{name}: {e}"));
                    println!("{name}: {world:?}");
                }
            }
            loaded += 1;
        }
    }
    assert!(loaded > 0, "no .wasm file under WYRM_WASM_PACKAGES");
    println!("{loaded} components loaded");
}
