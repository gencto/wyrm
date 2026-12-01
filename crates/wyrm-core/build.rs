//! The Rust target triple this crate is built for, as `WYRM_BUILD_TARGET`
//! ([`BUILD_TARGET`](crate::BUILD_TARGET)): `std::env::consts::ARCH` is `arm`
//! for ARMv6 and ARMv7 alike, so it cannot name a release target or a
//! package host. Cargo sets `TARGET` for every build script; without it the
//! build fails instead of naming no target.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    match std::env::var("TARGET") {
        Ok(target) => println!("cargo::rustc-env=WYRM_BUILD_TARGET={target}"),
        Err(e) => println!("cargo::error=TARGET is not set ({e}): run the build through cargo"),
    }
}
