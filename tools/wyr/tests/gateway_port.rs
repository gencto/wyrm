//! The gateway's port of a board image (`wyrm_image::GATEWAY_LISTEN`, the `wyrmd.json5`
//! that `wyr image build --choices` writes) is the one the device's firewall opens
//! (`packaging/openwrt/.../90-wyrm-host`). Here, not in `wyrm-image`: that crate builds for
//! the page and reads no file of the repository (issue #232).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failed step fails the test"
)]

use std::path::PathBuf;

/// The script's path in the repository.
const SCRIPT: &str = "packaging/openwrt/wyrmd/files/etc/uci-defaults/90-wyrm-host";

#[test]
fn the_gateway_port_is_the_one_the_device_opens() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(SCRIPT);
    let script = std::fs::read_to_string(&path).unwrap();
    let ports: Vec<&str> = script
        .lines()
        .filter_map(|line| line.trim().strip_prefix("allow wyrm_gateway tcp "))
        .map(|rest| rest.split_whitespace().next().unwrap())
        .collect();
    assert_eq!(ports.len(), 1, "one `allow wyrm_gateway tcp` line");
    let (host, port) = wyrm_image::GATEWAY_LISTEN.rsplit_once(':').unwrap();
    assert_eq!(host, "0.0.0.0");
    assert_eq!(port, ports[0]);
}
