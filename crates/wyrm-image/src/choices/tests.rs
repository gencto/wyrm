#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test code: a failed step fails the test"
)]

use super::*;
use crate::{region, ImageEntry};

const HASH: [u8; 32] = [0xab; 32];

fn entry(lan: Option<Lan>) -> ImageEntry {
    ImageEntry {
        board: "bpi-r4".to_owned(),
        file: "wyrm-bpi-r4.img".to_owned(),
        size: 1 << 30,
        sha256: "cd".repeat(32),
        config_offset: 1 << 28,
        openwrt: "25.12.6".to_owned(),
        wyrmd: "0.9.0".to_owned(),
        wyrmd_sha256: None,
        manifest_sha256: None,
        download: None,
        title: None,
        notes: None,
        lan,
    }
}

fn bridge() -> Lan {
    Lan::Bridge {
        bridge: "br-lan".to_owned(),
        ports: ["lan1", "lan2", "lan3", "sfp-lan"]
            .map(str::to_owned)
            .to_vec(),
    }
}

fn link(id: &str, form: LinkForm, driver: Option<&str>, file: Option<&str>) -> CatalogLink {
    CatalogLink {
        id: id.to_owned(),
        form,
        driver: driver.map(str::to_owned),
        file: file.map(str::to_owned),
    }
}

fn catalog() -> Catalog {
    Catalog {
        links: vec![
            link("modbus", LinkForm::Builtin, Some("modbus"), None),
            link("opcua", LinkForm::Builtin, Some("opcua"), None),
            link("scheduler", LinkForm::Service, None, None),
            link("alarm", LinkForm::Service, None, None),
            link("dql", LinkForm::Service, None, None),
            link("uplink", LinkForm::Service, None, None),
            link("mqtt", LinkForm::Seed, None, Some("mqtt-0.1.0.zip")),
            link("telegram", LinkForm::Seed, None, Some("telegram-0.1.0.zip")),
        ],
    }
}

fn choices(links: &[&str]) -> Choices {
    Choices {
        site: "plant".to_owned(),
        network: Network::Dhcp {},
        links: links.iter().map(|l| (*l).to_owned()).collect(),
        timezone: Some("Europe/Kyiv".to_owned()),
        ntp: vec!["pool.ntp.org".to_owned(), "2001:db8::1".to_owned()],
        ssh_keys: None,
    }
}

fn files(choices: &Choices) -> Result<ConfigFiles, ChoicesError> {
    choices.files(&entry(Some(bridge())), &catalog(), &HASH)
}

fn static_net() -> Network {
    Network::Static {
        address: "192.168.10.5".to_owned(),
        prefix: 24,
        gateway: Some("192.168.10.1".to_owned()),
        dns: vec!["192.168.10.1".to_owned(), "9.9.9.9".to_owned()],
    }
}

#[test]
fn dhcp_writes_no_network_file() {
    let files = files(&choices(&[])).unwrap();
    assert_eq!(files.network, None);
    let config = &files.wyrmd_json5;
    assert_eq!(crate::site_of(config).as_deref(), Some("plant"));
    assert!(config.contains("data_dir: \"/srv/wyrm\""), "{config}");
    assert!(
        config.contains(&format!("listen: \"{GATEWAY_LISTEN}\"")),
        "{config}"
    );
    assert!(config.contains("tls: \"site_ca\""), "{config}");
    assert!(config.contains("updates: { mode: \"off\" }"), "{config}");
    assert!(config.contains("repository: \"official\""), "{config}");
    // no seed link chosen: no seed directory named, no seed file
    assert!(!config.contains("seed_dir"), "{config}");
    assert_eq!(files.seed_json, None);
    assert_eq!(files.timezone.as_deref(), Some("Europe/Kyiv\n"));
    assert_eq!(files.ntp.as_deref(), Some("pool.ntp.org\n2001:db8::1\n"));
    assert_eq!(files.authorized_keys, None);
}

#[test]
fn static_on_a_bridge_board_writes_the_bridge() {
    let mut c = choices(&[]);
    c.network = static_net();
    let network = files(&c).unwrap().network.unwrap();
    assert!(
        network.starts_with("config interface 'loopback'\n"),
        "{network}"
    );
    assert!(network.contains("\toption device 'lo'\n"), "{network}");
    assert!(network.contains("config device\n"), "{network}");
    assert!(network.contains("\toption name 'br-lan'\n"), "{network}");
    assert!(network.contains("\toption type 'bridge'\n"), "{network}");
    for port in ["lan1", "lan2", "lan3", "sfp-lan"] {
        assert!(
            network.contains(&format!("\tlist ports '{port}'\n")),
            "{network}"
        );
    }
    assert!(network.contains("config interface 'lan'\n"), "{network}");
    assert!(network.contains("\toption device 'br-lan'\n"), "{network}");
    assert!(network.contains("\toption proto 'static'\n"), "{network}");
    assert!(
        network.contains("\toption ipaddr '192.168.10.5'\n"),
        "{network}"
    );
    assert!(
        network.contains("\toption netmask '255.255.255.0'\n"),
        "{network}"
    );
    assert!(
        network.contains("\toption gateway '192.168.10.1'\n"),
        "{network}"
    );
    assert!(network.contains("\tlist dns '192.168.10.1'\n"), "{network}");
    assert!(network.contains("\tlist dns '9.9.9.9'\n"), "{network}");

    // one port without a bridge: the interface names the port itself
    let device = Lan::Device {
        device: "eth0".to_owned(),
    };
    let network = c
        .files(&entry(Some(device)), &catalog(), &HASH)
        .unwrap()
        .network
        .unwrap();
    assert!(!network.contains("config device"), "{network}");
    assert!(network.contains("\toption device 'eth0'\n"), "{network}");
}

#[test]
fn the_netmask_follows_the_prefix() {
    for (prefix, mask) in [
        (8, "255.0.0.0"),
        (16, "255.255.0.0"),
        (23, "255.255.254.0"),
        (30, "255.255.255.252"),
        (32, "255.255.255.255"),
    ] {
        let mut c = choices(&[]);
        c.network = Network::Static {
            address: "10.1.2.5".to_owned(),
            prefix,
            gateway: None,
            dns: Vec::new(),
        };
        let network = files(&c).unwrap().network.unwrap();
        assert!(
            network.contains(&format!("\toption netmask '{mask}'\n")),
            "{prefix}"
        );
        assert!(!network.contains("gateway"), "{network}");
        assert!(!network.contains("dns"), "{network}");
    }
}

#[test]
fn static_without_lan_is_refused() {
    let mut c = choices(&[]);
    c.network = static_net();
    let e = c.files(&entry(None), &catalog(), &HASH).unwrap_err();
    assert!(matches!(e, ChoicesError::NoLan), "{e}");
    // DHCP needs no ports
    assert!(choices(&[]).files(&entry(None), &catalog(), &HASH).is_ok());
}

#[test]
fn a_bad_address_or_prefix_is_refused() {
    let with = |address: &str, prefix: u8, gateway: Option<&str>, dns: &[&str]| {
        let mut c = choices(&[]);
        c.network = Network::Static {
            address: address.to_owned(),
            prefix,
            gateway: gateway.map(str::to_owned),
            dns: dns.iter().map(|d| (*d).to_owned()).collect(),
        };
        files(&c)
    };
    for (address, gateway, dns) in [
        ("192.168.10", None, &[][..]),
        ("192.168.10.256", None, &[]),
        ("192.168.10.5 ", None, &[]),
        ("fe80::1", None, &[]),
        ("0.0.0.0", None, &[]),
        ("127.0.0.1", None, &[]),
        ("224.0.0.1", None, &[]),
        ("169.254.10.5", None, &[]),
        ("240.0.0.5", None, &[]),
        ("250.1.2.3", None, &[]),
        // the network and the broadcast address of the /24
        ("192.168.10.0", None, &[]),
        ("192.168.10.255", None, &[]),
        ("192.168.10.5", Some("192.168.11.1"), &[]),
        ("192.168.10.5", Some("192.168.10.5"), &[]),
        ("192.168.10.5", Some("x"), &[]),
        ("192.168.10.5", None, &["9.9.9"]),
        ("192.168.10.5", None, &["9.9.9.9'"]),
    ] {
        let e = with(address, 24, gateway, dns).unwrap_err();
        assert!(
            matches!(e, ChoicesError::BadAddress(_)),
            "{address} {gateway:?} {dns:?}: {e}"
        );
    }
    for prefix in [0, 33, 255] {
        let e = with("192.168.10.5", prefix, None, &[]).unwrap_err();
        assert!(
            matches!(e, ChoicesError::BadPrefix(p) if p == prefix),
            "{e}"
        );
    }
}

#[test]
fn a_site_the_device_refuses_is_refused() {
    for site in [".plant", "", "pla nt", "a/b", &"s".repeat(65)] {
        let mut c = choices(&[]);
        c.site = site.to_owned();
        let e = files(&c).unwrap_err();
        assert!(
            matches!(e, ChoicesError::Device(ImageError::Site)),
            "{site:?}: {e}"
        );
    }
}

#[test]
fn a_quote_in_the_site_cannot_break_the_config() {
    let mut c = choices(&[]);
    c.site = "pla\"nt".to_owned();
    let e = files(&c).unwrap_err();
    assert!(matches!(e, ChoicesError::Device(ImageError::Site)), "{e}");

    // every string of the config is a JSON string literal: what a person typed never
    // closes a string or adds a member, and the files of its own carry the rest
    let mut c = choices(&["modbus"]);
    c.timezone = Some("Europe/Kyiv\", data_dir: \"/tmp".to_owned());
    assert!(matches!(
        files(&c).unwrap_err(),
        ChoicesError::Device(ImageError::Timezone)
    ));
    let mut c = choices(&[]);
    c.ntp = vec!["pool.ntp.org\" }, x: { y: \"".to_owned()];
    assert!(matches!(
        files(&c).unwrap_err(),
        ChoicesError::Device(ImageError::Ntp)
    ));
    let config = files(&choices(&["modbus"])).unwrap().wyrmd_json5;
    assert!(!config.contains("Europe/Kyiv"), "{config}");
    assert!(!config.contains("pool.ntp.org"), "{config}");

    // a catalog's names reach the config as escaped literals only
    let mut odd = catalog();
    odd.links
        .push(link("odd", LinkForm::Builtin, Some("a\"b\\c\n"), None));
    let config = choices(&["odd"])
        .files(&entry(None), &odd, &HASH)
        .unwrap()
        .wyrmd_json5;
    assert!(
        config.contains(r#""odd": { driver: "a\"b\\c\n" }"#),
        "{config}"
    );
}

#[test]
fn seed_lists_only_seed_links() {
    let files = files(&choices(&[
        "telegram",
        "modbus",
        "scheduler",
        "mqtt",
        "mqtt",
    ]))
    .unwrap();
    let seed: serde_json::Value =
        serde_json::from_str(files.seed_json.as_deref().unwrap()).unwrap();
    // catalog order, each once, never accepted on the person's behalf
    assert_eq!(
        seed,
        serde_json::json!({
            "format": "wyrm-seed/1",
            "links": [
                {"link": "mqtt", "file": "mqtt-0.1.0.zip", "accept": false},
                {"link": "telegram", "file": "telegram-0.1.0.zip", "accept": false},
            ]
        })
    );
    assert!(files
        .wyrmd_json5
        .contains(&format!("seed_dir: \"{SEED_DIR}\"")));
    // the built-in link goes into `links`, the seed links do not
    assert!(files
        .wyrmd_json5
        .contains(r#""modbus": { driver: "modbus" }"#));
    assert!(!files.wyrmd_json5.contains("\"mqtt\""));
}

#[test]
fn service_links_are_switched() {
    let config = files(&choices(&["dql", "scheduler"])).unwrap().wyrmd_json5;
    for (id, on) in [
        ("scheduler", true),
        ("alarm", false),
        ("dql", true),
        ("uplink", false),
    ] {
        assert!(
            config.contains(&format!("\n  {id}: {{ enabled: {on} }},\n")),
            "{id}: {config}"
        );
    }
    assert!(config.contains("links: {},"), "{config}");
}

#[test]
fn unknown_link_is_refused() {
    let e = files(&choices(&["modbus", "nope"])).unwrap_err();
    assert!(
        matches!(&e, ChoicesError::UnknownLink(id) if id == "nope"),
        "{e}"
    );
    // a catalog entry the broker would refuse is no link the image offers
    let mut bad = catalog();
    bad.links.extend([
        link("cron", LinkForm::Service, None, None),
        link("storage", LinkForm::Builtin, Some("storage"), None),
        link("x y", LinkForm::Builtin, Some("x"), None),
        link("nodriver", LinkForm::Builtin, None, None),
        link("nofile", LinkForm::Seed, None, None),
        link("dots", LinkForm::Seed, None, Some("../x.zip")),
    ]);
    for id in ["cron", "storage", "x y", "nodriver", "nofile", "dots"] {
        let e = choices(&[id]).files(&entry(None), &bad, &HASH).unwrap_err();
        assert!(
            matches!(&e, ChoicesError::UnknownLink(i) if i == id),
            "{id}: {e}"
        );
    }
    // an entry of the catalog that is not chosen is not read
    assert!(choices(&["modbus"])
        .files(&entry(None), &bad, &HASH)
        .is_ok());
}

#[test]
fn the_setup_file_is_the_hash() {
    let hash: [u8; 32] = std::array::from_fn(|i| u8::try_from(i * 7).unwrap());
    let files = choices(&[]).files(&entry(None), &catalog(), &hash).unwrap();
    assert_eq!(
        files.setup.as_deref(),
        Some(wyrm_core::hex::encode(hash).as_str())
    );
    assert!(files
        .wyrmd_json5
        .contains(&format!("setup_file: \"{SETUP_FILE}\"")));
}

#[test]
fn ssh_keys_become_authorized_keys() {
    let mut c = choices(&[]);
    c.ssh_keys = Some("ssh-ed25519 AAAA person@host".to_owned());
    assert_eq!(
        files(&c).unwrap().authorized_keys.as_deref(),
        Some("ssh-ed25519 AAAA person@host\n")
    );
    c.ssh_keys = Some(" \n".to_owned());
    assert_eq!(files(&c).unwrap().authorized_keys, None);
    c.timezone = Some(String::new());
    c.ntp = vec![String::new()];
    let f = files(&c).unwrap();
    assert_eq!((f.timezone, f.ntp), (None, None));
}

#[test]
fn the_same_choices_give_the_same_region() {
    let mut c = choices(&["mqtt", "modbus", "alarm"]);
    c.network = static_net();
    let a = region(&files(&c).unwrap()).unwrap();
    let b = region(&files(&c).unwrap()).unwrap();
    assert_eq!(a, b);
    // the order a person clicked in changes nothing
    c.links.reverse();
    assert_eq!(region(&files(&c).unwrap()).unwrap(), a);
}

#[test]
fn choices_are_read_from_their_json() {
    let text = r#"{"format": "wyrm-choices/1", "site": "plant",
        "network": {"mode": "static", "address": "10.0.0.5", "prefix": 24,
                    "gateway": "10.0.0.1", "dns": ["10.0.0.1"]},
        "links": ["modbus"], "timezone": "UTC", "ntp": [], "ssh_keys": null}"#;
    let c = Choices::parse(text).unwrap();
    assert_eq!(c.site, "plant");
    assert!(matches!(&c.network, Network::Static { prefix: 24, .. }));
    // and written back the same way
    let back = serde_json::to_string(&c).unwrap();
    assert_eq!(Choices::parse(&back).unwrap(), c);
    assert!(back.contains("\"format\":\"wyrm-choices/1\""), "{back}");
    let dhcp =
        Choices::parse(r#"{"format": "wyrm-choices/1", "site": "p", "network": {"mode": "dhcp"}}"#)
            .unwrap();
    assert_eq!(dhcp.network, Network::Dhcp {});
    assert_eq!(
        serde_json::to_string(&dhcp.network).unwrap(),
        r#"{"mode":"dhcp"}"#
    );
    assert!(dhcp.links.is_empty() && dhcp.ntp.is_empty());
    // the cause once, after one prefix
    let e =
        Choices::parse(r#"{"format": "wyrm-choices/9", "site": "p", "network": {"mode": "dhcp"}}"#)
            .unwrap_err()
            .to_string();
    assert_eq!(e.matches("cannot be read").count(), 1, "{e}");
    assert!(
        e.contains("the format is `wyrm-choices/9`, this build reads `wyrm-choices/1`"),
        "{e}"
    );
    for bad in [
        r#"{"format": "wyrm-choices/2", "site": "p", "network": {"mode": "dhcp"}}"#,
        r#"{"site": "p", "network": {"mode": "dhcp"}}"#,
        r#"{"format": "wyrm-choices/1", "site": "p", "network": {"mode": "dhcp"}, "x": 1}"#,
        r#"{"format": "wyrm-choices/1", "site": "p", "network": {"mode": "dhcp", "address": "10.0.0.5"}}"#,
        r#"{"format": "wyrm-choices/1", "site": "p", "network": {"mode": "wifi"}}"#,
        r#"{"format": "wyrm-choices/1", "site": "p", "network": {"mode": "static", "address": "1.2.3.4", "prefix": 24, "x": 1}}"#,
        "not json",
    ] {
        assert!(
            matches!(Choices::parse(bad), Err(ChoicesError::Format(_))),
            "{bad}"
        );
    }
}

#[test]
fn a_catalog_takes_fields_it_does_not_know() {
    let c: Catalog = serde_json::from_str(
        r#"{"links": [{"id": "modbus", "form": "builtin", "driver": "modbus",
            "title": "Modbus", "category": "Equipment"},
            {"id": "mqtt", "form": "seed", "file": "mqtt.zip"},
            {"id": "dql", "form": "service"}], "more": 1}"#,
    )
    .unwrap();
    assert_eq!(c.links.len(), 3);
    assert_eq!(c.links[2].form, LinkForm::Service);
}
