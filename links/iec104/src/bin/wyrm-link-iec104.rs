//! The IEC 104 link as a package binary (ADR 0011, 0021).

fn main() -> std::process::ExitCode {
    wyrm_link_sdk::process::main::<wyrm_link_iec104::Iec104>()
}
