use super::*;

/// ADR 0051, review focus 3: the configuration a board image runs with while its
/// config region is empty (`packaging/openwrt`) is one this broker takes, and it
/// is safe by what it leaves out: nothing listens beyond loopback and no first
/// admin can be made from the network.
#[test]
fn the_openwrt_default_listens_on_loopback_and_has_no_setup() {
    let cfg = Config::from_json5(include_str!(
        "../../../packaging/openwrt/wyrmd/files/etc/wyrm/wyrmd.json5"
    ))
    .unwrap();
    assert_eq!(cfg.site, "unconfigured");
    assert_eq!(cfg.data_dir, PathBuf::from("/srv/wyrm"));
    assert_eq!(cfg.listen, ["tcp/127.0.0.1:7447"]);
    assert!(cfg.connect.is_empty() && cfg.rest.is_none() && !cfg.insecure_plaintext);
    assert!(cfg.peers.listen.is_none() && cfg.peers.enroll.is_none());
    let gateway = cfg.gateway.unwrap();
    assert!(gateway.listen.ip().is_loopback());
    assert!(gateway.setup_file.is_none() && gateway.mcp.is_none());
    assert_eq!(cfg.updates.mode, wyrm_admin::UpdateMode::Off);
}

/// What `main` prints for an error it returns: the runtime writes
/// `Error: {e:?}` to stderr.
fn start_line(e: &Error) -> String {
    format!("Error: {e:?}")
}

/// Audit T7, review of PR #171: a store that does not open at start
/// prints the line it printed while these errors were strings (the
/// broker before the typed errors), byte for byte. Each case is a real
/// `Daemon::open` on a `data_dir` where the store's place is a file.
#[cfg(unix)]
#[tokio::test]
async fn a_store_that_does_not_open_prints_its_old_start_line() {
    let dir = std::env::temp_dir().join(format!("wyrmd-startline-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let open = |name: &str, block: &str, gateway: &str| {
        let data = dir.join(name);
        let block = data.join(block);
        if let Some(parent) = block.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&block, b"not a directory").unwrap();
        let cfg = Config::from_json5(&format!(
            r#"{{ site: "plant", data_dir: {data:?} {gateway} }}"#
        ))
        .unwrap();
        match Daemon::open(cfg, "wyrmd".into()) {
            Ok(_) => panic!("{name}: the daemon opened"),
            Err(e) => e,
        }
    };
    let e = open("storage", "storage", "");
    assert_eq!(
        start_line(&e),
        r#"Error: "storage: File exists (os error 17)""#
    );
    assert!(!store_held(&*e));
    let e = open(
        "gateway",
        "gateway/users",
        r#", gateway: { listen: "127.0.0.1:0" }"#,
    );
    assert_eq!(
        start_line(&e),
        r#"Error: "gateway: state: io: File exists (os error 17)""#
    );
    assert!(!store_held(&*e));
    let e = open("history", "history", "");
    assert_eq!(
        start_line(&e),
        r#"Error: "history store: Not a directory (os error 20)""#
    );
    assert!(!store_held(&*e));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Issue #180: a second `wyrmd` on a `data_dir` fails first on the flows
/// store. A real `Daemon::open` while another host holds that store: the
/// line is the text in quotes, as for every other store (it was the
/// cause's `Debug`, `Error: InUse("<data_dir>/flows/state")`), named
/// `flows:` like the gateway's (an I/O error of the store says no store by
/// itself), and the held store is told by its type.
#[cfg(unix)]
#[tokio::test]
async fn a_held_flows_store_prints_its_start_line() {
    let dir = std::env::temp_dir().join(format!("wyrmd-flowsline-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let open = |data: &std::path::Path| {
        let cfg =
            Config::from_json5(&format!(r#"{{ site: "plant", data_dir: {data:?} }}"#)).unwrap();
        match Daemon::open(cfg, "wyrmd".into()) {
            Ok(_) => panic!("the daemon opened in {}", data.display()),
            Err(e) => e,
        }
    };
    let data = dir.join("held");
    let holder = FlowHost::open(&data.join("flows"), b"another-process", "plant").unwrap();
    let e = open(&data);
    let text = format!(
        "flows: {} is in use by another process",
        data.join("flows/state").display()
    );
    assert_eq!(start_line(&e), format!("Error: {text:?}"));
    assert_eq!(e.to_string(), text);
    assert!(store_held(&*e));
    let cause = std::error::Error::source(&*e).and_then(|s| s.downcast_ref());
    assert!(
        matches!(cause, Some(wyrm_flow::HostError::InUse(_))),
        "{cause:?}"
    );
    drop(holder);
    // the store's place is a file: the store is named, and nothing is held
    let data = dir.join("file");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("flows"), b"not a directory").unwrap();
    let e = open(&data);
    assert_eq!(
        start_line(&e),
        r#"Error: "flows: File exists (os error 17)""#
    );
    assert!(!store_held(&*e));
    // a flow key that is no key
    let data = dir.join("key");
    std::fs::create_dir_all(data.join("flows")).unwrap();
    std::fs::write(data.join("flows/flow.key"), b"zz").unwrap();
    let e = open(&data);
    assert_eq!(
        start_line(&e),
        r#"Error: "flows: flow.key: expected 32 bytes hex""#
    );
    assert!(!store_held(&*e));
    let _ = std::fs::remove_dir_all(&dir);
}

/// `wyrmd user` on a `data_dir` it cannot open: every error on the way to
/// the gateway's stores prints as its text, not only the ones a store
/// returns (second review of PR #171).
#[cfg(unix)]
#[test]
fn user_admin_prints_its_old_line_for_an_error_before_the_stores() {
    let dir = std::env::temp_dir().join(format!("wyrmd-userline-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let open = |name: &str, prepare: &dyn Fn(&std::path::Path)| {
        let data = dir.join(name);
        std::fs::create_dir_all(&data).unwrap();
        prepare(&data);
        let cfg = Config::from_json5(&format!(
            r#"{{ site: "plant", data_dir: {data:?}, gateway: {{ listen: "127.0.0.1:0" }} }}"#
        ))
        .unwrap();
        match UserAdmin::open(&cfg) {
            Ok(_) => panic!("{name}: the user stores opened"),
            Err(e) => e,
        }
    };
    // the gateway's directory is a file
    let e = open("file", &|data| {
        std::fs::write(data.join("gateway"), b"not a directory").unwrap();
    });
    assert_eq!(start_line(&e), r#"Error: "File exists (os error 17)""#);
    // its HMAC key is not hex
    let e = open("key", &|data| {
        std::fs::create_dir_all(data.join("gateway")).unwrap();
        std::fs::write(data.join("gateway/hmac.key"), b"zz").unwrap();
    });
    assert_eq!(
        start_line(&e),
        r#"Error: "Invalid character 'z' at position 0""#
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The same for stores that are held, at every place `wyrmd` opens one:
/// the old line, and the held store is still found through the wrapper.
#[test]
fn a_held_store_prints_its_old_start_line() {
    let dir = std::env::temp_dir().join(format!("wyrmd-heldline-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // broker storage: `Daemon::open` and the standby
    let storage = wyrm_storage::Store::open(&dir.join("storage")).unwrap();
    let held = wyrm_storage::Store::open(&dir.join("storage"))
        .err()
        .unwrap();
    let held: Error = OpenError::named(held).into();
    assert_eq!(
        start_line(&held),
        r#"Error: "storage: Database already open. Cannot acquire lock.""#
    );
    assert_eq!(
        held.to_string(),
        "storage: Database already open. Cannot acquire lock."
    );
    assert!(store_held(&*held));
    // the historian, through `Control::open`
    let history_dir = dir.join("history");
    let history = wyrm_history::Store::open(&history_dir).unwrap();
    let held = |()| wyrm_history::Store::open(&history_dir).err().unwrap();
    let from_control = control_open_error(held(()).into());
    assert_eq!(
        start_line(&from_control),
        format!(
            "Error: {:?}",
            format!(
                "history store: {} is in use by another process",
                history_dir.display()
            )
        )
    );
    assert!(store_held(&*from_control));
    // the standby's history store
    let standby: Error = OpenError::new("history", held(())).into();
    assert_eq!(
        start_line(&standby),
        format!(
            "Error: {:?}",
            format!(
                "history: history store: {} is in use by another process",
                history_dir.display()
            )
        )
    );
    assert!(store_held(&*standby));
    // the gateway's user store, and the audit store of `wyrmd user`
    let state = || wyrm_state::StateError::InUse("/var/lib/wyrm/gateway/users".into());
    let gateway: Error = OpenError::new("gateway", wyrm_gateway::Error::State(state())).into();
    assert_eq!(
        start_line(&gateway),
        r#"Error: "gateway: state: /var/lib/wyrm/gateway/users is in use by another process""#
    );
    assert!(store_held(&*gateway));
    let audit: Error = OpenError::named(wyrm_state::StateError::Rejected("x".into())).into();
    assert_eq!(start_line(&audit), r#"Error: "operation rejected: x""#);
    assert!(!store_held(&*audit));
    // another error of `Control::open` is not touched
    let io: Error = std::io::Error::other("x").into();
    let io = control_open_error(io);
    assert!(io.downcast_ref::<std::io::Error>().is_some());
    // a text with a quote or a line break is escaped as a `String` is
    let odd: Error = OpenError::new("gateway", "a \"b\"\n").into();
    let text: Error = String::from("gateway: a \"b\"\n").into();
    assert_eq!(start_line(&odd), start_line(&text));
    drop((storage, history));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Audit T7: a store held by a closing daemon is told by its error's
/// type, through boxes and [`OpenError`], never by its text; the texts
/// stay as they were.
#[test]
fn a_held_store_is_told_by_its_type() {
    let dir = std::env::temp_dir().join(format!("wyrmd-held-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let storage = wyrm_storage::Store::open(&dir.join("storage")).unwrap();
    let held: Error = wyrm_storage::Store::open(&dir.join("storage"))
        .err()
        .unwrap()
        .into();
    assert!(store_held(&*held), "{held}");
    let history = wyrm_history::Store::open(&dir.join("history")).unwrap();
    let held = wyrm_history::Store::open(&dir.join("history"))
        .err()
        .unwrap();
    let held: Error = OpenError::new("history", held).into();
    assert!(store_held(&*held), "{held}");
    assert_eq!(
        held.to_string(),
        format!(
            "history: history store: {} is in use by another process",
            dir.join("history").display()
        )
    );
    // a state store behind the gateway's error, behind OpenError
    let state = wyrm_state::StateError::InUse("users".into());
    let held: Error = OpenError::new("gateway", wyrm_gateway::Error::State(state)).into();
    assert!(store_held(&*held), "{held}");
    assert_eq!(
        held.to_string(),
        "gateway: state: users is in use by another process"
    );
    // the words alone are no longer a held store
    let text: Error = "users is in use by another process".into();
    assert!(!store_held(&*text));
    let other: Error = OpenError::new("gateway", wyrm_gateway::Error::Config("x".into())).into();
    assert!(!store_held(&*other));
    drop((storage, history));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Review T5: `links.<id>.mode` was an `Option<String>` checked at load and parsed
/// again where it was used. It is read as a [`Mode`] now; another name, also in
/// another case, refuses the file, and a left-out mode is embedded.
#[test]
fn a_link_mode_is_one_of_three() {
    let parse = |mode: &str| {
        Config::from_json5(&format!(
            r#"{{ site: "s", links: {{ plc: {{ driver: "mock"{mode} }} }} }}"#
        ))
    };
    for (text, mode) in [
        ("", Mode::Embedded),
        (r#", mode: "embedded""#, Mode::Embedded),
        (r#", mode: "process""#, Mode::Process),
        (r#", mode: "external""#, Mode::External),
    ] {
        let cfg = parse(text).unwrap();
        assert_eq!(cfg.config_links()[0].mode, mode, "{text}");
    }
    for bad in [
        r#", mode: "Process""#,
        r#", mode: "remote""#,
        r#", mode: 1"#,
    ] {
        let e = parse(bad).err().map(|e| e.to_string()).unwrap_or_default();
        assert!(!e.is_empty(), "{bad}");
    }
    let e = parse(r#", mode: "remote""#).err().unwrap().to_string();
    assert!(e.contains("link mode: unknown name \"remote\""), "{e}");
}

/// Issue #145: the enrollment listener's port is waited for as the peer
/// listener's is, both under one deadline (`STANDBY_HOLD` counts on one
/// wait), each address once; a port let go meanwhile ends the wait.
#[tokio::test]
async fn quic_ports_wait_under_one_deadline() {
    let a = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let b = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let ea = format!("quic/{}", a.local_addr().unwrap());
    let eb = format!("quic/{}", b.local_addr().unwrap());
    let max = Duration::from_secs(2);
    let t0 = std::time::Instant::now();
    let busy = wait_udp_free(&[&ea, &eb, &ea, "tls/127.0.0.1:1"], max).await;
    let took = t0.elapsed();
    assert_eq!(busy, [ea.as_str(), eb.as_str(), ea.as_str()]);
    // a wait of `max` per address would take at least 2 × max
    assert!(took >= max && took < 2 * max, "{took:?}");

    let release = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(300)).await;
        drop((a, b));
    });
    let busy = wait_udp_free(&[&ea, &eb], Duration::from_secs(30)).await;
    assert!(busy.is_empty(), "{busy:?}");
    release.await.unwrap();
}

/// Issue #162: each socket address is tried once, whichever endpoints name it
/// (also with metadata or config after the address); a host name is waited
/// for on every address it resolves to; other protocols are not tried.
#[tokio::test]
async fn each_quic_address_is_tried_once() {
    use std::collections::BTreeMap;
    use std::net::SocketAddr;
    let tries = std::sync::Mutex::new(BTreeMap::<SocketAddr, usize>::new());
    let count = |a: SocketAddr| {
        *tries.lock().unwrap().entry(a).or_default() += 1;
        true
    };
    let busy = wait_udp_free_with(
        &[
            "quic/127.0.0.1:7448",
            "quic/127.0.0.1:7448?multistream=0",
            "quic/127.0.0.1:7448#root_ca_certificate_file=/a/ca.pem",
            "quic/127.0.0.1:7449",
            "tls/127.0.0.1:7447",
            "tcp/127.0.0.1:7446",
        ],
        Duration::from_secs(2),
        count,
    )
    .await;
    assert!(busy.is_empty(), "{busy:?}");
    let a: SocketAddr = "127.0.0.1:7448".parse().unwrap();
    let b: SocketAddr = "127.0.0.1:7449".parse().unwrap();
    assert_eq!(*tries.lock().unwrap(), BTreeMap::from([(a, 1), (b, 1)]));

    // `localhost` stands for every address it resolves to, each waited for
    let local: Vec<SocketAddr> = tokio::net::lookup_host("localhost:7450")
        .await
        .unwrap()
        .collect();
    tries.lock().unwrap().clear();
    let busy = wait_udp_free_with(
        &["quic/localhost:7450"],
        Duration::from_millis(300),
        |a: SocketAddr| {
            *tries.lock().unwrap().entry(a).or_default() += 1;
            // the first address is free, every other one stays busy
            a == local[0]
        },
    )
    .await;
    let tried = tries.lock().unwrap().clone();
    for a in &local {
        assert!(tried.contains_key(a), "{a} not waited for: {tried:?}");
    }
    if local.len() > 1 {
        assert_eq!(busy, ["quic/localhost:7450"]);
    } else {
        assert!(busy.is_empty(), "{busy:?}");
    }
}

/// Every QUIC endpoint of the router is one stream; its config stays after `#`.
#[test]
fn quic_endpoints_are_one_stream() {
    assert_eq!(
        single_stream("quic/0.0.0.0:7448"),
        "quic/0.0.0.0:7448?multistream=0"
    );
    assert_eq!(
        single_stream("quic/c.example:7448#root_ca_certificate_file=/a/ca.pem"),
        "quic/c.example:7448?multistream=0#root_ca_certificate_file=/a/ca.pem"
    );
    assert_eq!(
        single_stream("quic/h:1#a=b?c"),
        "quic/h:1?multistream=0#a=b?c"
    );
    for kept in [
        "tls/0.0.0.0:7447",
        "tcp/127.0.0.1:7447",
        "quic/h:1?multistream=1",
    ] {
        assert_eq!(single_stream(kept), kept);
    }
    let ep: zenoh::config::EndPoint = single_stream("quic/h:1#enable_mtls=false").parse().unwrap();
    assert_eq!(ep.metadata().get("multistream"), Some("0"));
    assert_eq!(ep.config().get("enable_mtls"), Some("false"));
}

/// One certificate code everywhere (ADR 0050): `/api/info` `ca_fp`, the `fp` TXT key and
/// `wyrmd ca fingerprint` all come from [`gateway_ca`]: the site CA that issued the
/// gateway's certificate, the last of a chain, or `tls_ca`.
#[test]
fn one_certificate_code_everywhere() {
    use rustls_pki_types::pem::PemObject;
    let dir = std::env::temp_dir().join(format!("wyrmd-cacode-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let data = dir.join("data");
    let pki = wyrm_admin::secret::Pki::open_or_create(&data.join("pki")).unwrap();
    let f = pki
        .issue(
            "gateway",
            &["127.0.0.1".into(), "gw.plant.example".into()],
            true,
            &dir,
            "gw",
        )
        .unwrap();
    let ca_der = rustls_pki_types::CertificateDer::from_pem_file(pki.ca_path())
        .unwrap()
        .to_vec();
    let cfg_of = |extra: &str| {
        Config::from_json5(&format!(
            r#"{{ site: "plant", data_dir: {:?}, gateway: {{ listen: "127.0.0.1:0",
                    tls_cert: {:?}, tls_key: {:?} {extra} }} }}"#,
            data, f.cert, f.key
        ))
        .unwrap()
    };
    let cfg = cfg_of("");
    let der = gateway_ca(&cfg).expect("the site CA issued it");
    assert_eq!(der, ca_der);
    let fp = wyrm_gateway::devices::ca_fingerprint(&der);
    let txt = announce::txt("plant", true, gateway_ca(&cfg).as_deref(), None, &[]);
    assert!(txt.contains(&("fp".to_owned(), fp.clone())));
    let gw = open_gateway(&cfg, cfg.gateway.as_ref().unwrap(), false).unwrap();
    let info = gw.info();
    let Value::Map(m) = &info else { panic!() };
    assert_eq!(m.get("ca_fp"), Some(&Value::Str(fp.clone())));
    assert_eq!(m.get("ca"), Some(&Value::Bytes(ca_der.clone())));
    assert_eq!(
        m.get("names"),
        Some(&Value::Array(vec![
            Value::from("127.0.0.1"),
            Value::from("gw.plant.example")
        ]))
    );
    drop(gw);
    // a chain in tls_cert: its last certificate
    let chain = dir.join("chain.pem");
    let mut pem = std::fs::read(&f.cert).unwrap();
    pem.extend(std::fs::read(pki.ca_path()).unwrap());
    std::fs::write(&chain, pem).unwrap();
    let mut c = cfg_of("");
    c.gateway.as_mut().unwrap().tls_cert = Some(chain);
    assert_eq!(gateway_ca(&c), Some(ca_der.clone()));
    // tls_ca names it; a leaf no CA known issued has no code
    let mut c = cfg_of("");
    c.gateway.as_mut().unwrap().tls_ca = Some(f.cert.clone());
    assert_ne!(gateway_ca(&c), Some(ca_der.clone()));
    let mut c = cfg_of("");
    c.data_dir = dir.join("elsewhere");
    assert_eq!(gateway_ca(&c), None);
    // another site CA of the same name (`CN=wyrm-ca`, a restore of other keys): the
    // leaf of the first does not chain to it, so it has no code
    let other = dir.join("other");
    let other_pki = wyrm_admin::secret::Pki::open_or_create(&other.join("pki")).unwrap();
    let other_der = rustls_pki_types::CertificateDer::from_pem_file(other_pki.ca_path())
        .unwrap()
        .to_vec();
    assert_ne!(other_der, ca_der);
    let mut c = cfg_of("");
    c.data_dir = other;
    assert_eq!(gateway_ca(&c), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn device_policy_is_checked() {
    let p = |d: &str| {
        Config::from_json5(&format!(
            r#"{{ site: "s", gateway: {{ listen: "127.0.0.1:8443", devices: {d} }} }}"#
        ))
    };
    let ok = p(r#"{ step_up: "config", max_per_user: 3, origins: ["https://gw.example:8443"] }"#)
        .unwrap();
    let pol = ok.gateway.unwrap().devices.unwrap().policy().unwrap();
    assert_eq!(pol.step_up, wyrm_gateway::StepUp::Config);
    assert_eq!((pol.max_per_user, pol.password_every_days), (3, 30));
    for bad in [
        r#"{ step_up: "always" }"#,
        r#"{ password_every_days: 0 }"#,
        r#"{ max_per_user: 50 }"#,
        r#"{ origins: ["gw.example"] }"#,
        r#"{ nonsense: 1 }"#,
    ] {
        assert!(p(bad).is_err(), "{bad}");
    }
}

#[test]
fn site_ca_is_accepted_off_loopback() {
    let cfg =
        Config::from_json5(r#"{ site: "s", gateway: { listen: "0.0.0.0:8445", tls: "site_ca" } }"#)
            .unwrap();
    assert_eq!(cfg.gateway.unwrap().tls, Some(GatewayTls::SiteCa));
}

#[test]
fn site_ca_excludes_tls_files() {
    for files in [
        r#"tls_cert: "/x.pem""#,
        r#"tls_key: "/x.key""#,
        r#"tls_cert: "/x.pem", tls_key: "/x.key""#,
    ] {
        let e = Config::from_json5(&format!(
            r#"{{ site: "s", gateway: {{ listen: "0.0.0.0:8445", tls: "site_ca", {files} }} }}"#
        ))
        .unwrap_err();
        assert!(
            e.to_string()
                .contains(r#"gateway: tls "site_ca" excludes tls_cert and tls_key"#),
            "{files}: {e}"
        );
    }
    assert!(Config::from_json5(
        r#"{ site: "s", gateway: { listen: "0.0.0.0:8445", tls: "acme" } }"#
    )
    .is_err());
}

#[test]
fn tls_files_of_site_ca() {
    let g = |gw: &str| {
        Config::from_json5(&format!(r#"{{ site: "s", gateway: {gw} }}"#))
            .unwrap()
            .gateway
            .unwrap()
    };
    let d = std::path::Path::new("/d");
    assert_eq!(
        g(r#"{ listen: "0.0.0.0:8445", tls: "site_ca" }"#).tls_files(d),
        Some((
            PathBuf::from("/d/gateway/tls.pem"),
            PathBuf::from("/d/gateway/tls.key")
        ))
    );
    assert_eq!(
        g(r#"{ listen: "0.0.0.0:8445", tls_cert: "/x.pem", tls_key: "/x.key" }"#).tls_files(d),
        Some((PathBuf::from("/x.pem"), PathBuf::from("/x.key")))
    );
    assert_eq!(g(r#"{ listen: "127.0.0.1:8445" }"#).tls_files(d), None);
}

/// The structs `wyrmd.json5` is read into, each with the key path of
/// its fields.
const CONFIG_STRUCTS: &[(&str, &str)] = &[
    ("Config", ""),
    ("LinkIsolationSection", "link_isolation"),
    ("WasmCacheSection", "wasm_cache"),
    ("BackupsSection", "backups"),
    ("AlarmSection", "alarm"),
    ("DqlSection", "dql"),
    ("SchedulerSection", "scheduler"),
    ("GatewaySection", "gateway"),
    ("GatewayArtifactsSection", "gateway.artifacts"),
    ("GatewayTunnelSection", "gateway.tunnel"),
    ("GatewayTunnelAccessSection", "gateway.tunnel.access"),
    ("GatewayMcpSection", "gateway.mcp"),
    ("GatewayDevicesSection", "gateway.devices"),
    ("GatewayAnnounceSection", "gateway.announce"),
    ("GatewaySignInSection", "gateway.sign_in"),
    ("SignInMethodSection", "gateway.sign_in.methods"),
    ("SignInRoleSection", "gateway.sign_in.methods.role_map"),
    ("SignInAttrSection", "gateway.sign_in.methods.attributes"),
    ("PeersSection", "peers"),
    ("PackagesSection", "packages"),
    ("UpstreamPeer", "peers.upstream"),
    ("DownstreamPeer", "peers.downstream"),
    ("LinkSection", "links.*"),
    ("LinkLimits", "link_limits"),
    ("StandbySection", "standby"),
    ("UpdatesSection", "updates"),
];

/// `(field, type)` of every `pub` field of `pub struct <name>` in `src`.
fn fields_of(src: &str, name: &str) -> Option<Vec<(String, String)>> {
    let start = src.find(&format!("pub struct {name} {{"))?;
    let body = &src[start..];
    let body = &body[..body.find("\n}")?];
    Some(
        body.lines()
            .filter_map(|l| {
                let l = l.trim().strip_prefix("pub ")?.strip_suffix(',')?;
                let (field, ty) = l.split_once(": ")?;
                Some((field.to_owned(), ty.to_owned()))
            })
            .collect(),
    )
}

/// The choice is made on purpose (ADR 0048 §3.2): every field of the
/// configuration that holds text is on the list of fields a backup
/// shows or on the list of fields it masks. A new field that is on
/// neither fails here (it would be masked: masked is the default, but
/// `updates.channel` is shown in the config copy of a backup. A channel
/// with a credential is refused when the configuration is read; a file
/// that has one all the same loses it in the copy (the second net of
/// `mask_config`: a shown text keeps no userinfo and nothing after `?`
/// or `#`).
#[test]
fn a_credential_in_the_update_channel_is_never_in_the_config_copy() {
    let dir = std::env::temp_dir().join(format!("wyrmd-channel-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("wyrmd.json5");
    let text = r#"{ site: "s", updates: { mode: "external",
            channel: "https://user:tok@host.example/x?sig=abc" } }"#;
    std::fs::write(&path, text).unwrap();
    let e = Config::from_json5(text).unwrap_err().to_string();
    assert!(e.contains("updates.channel"), "{e}");
    assert!(!e.contains("tok") && !e.contains("abc"), "{e}");
    let copy = masked_config(&path).unwrap();
    // no part of the credential is in the copy (the copy is not printed)
    let leaked = ["user", "tok", "sig", "abc"]
        .iter()
        .filter(|part| copy.contains(*part))
        .count();
    assert_eq!(
        leaked, 0,
        "parts of the URL's credential in the config copy"
    );
    assert!(copy.contains("host.example"), "the host is shown");
    assert!(copy.contains("external"), "the mode is shown");
    let _ = std::fs::remove_dir_all(&dir);
}

/// nobody chose). Read from the sources: the structs are `Deserialize`
/// only.
#[test]
fn every_text_field_of_the_config_is_shown_or_masked_on_purpose() {
    let sources = [
        include_str!("config.rs"),
        include_str!("isolation.rs"),
        include_str!("code_cache.rs"),
        include_str!("sections.rs"),
        include_str!("standby.rs"),
        include_str!("update.rs"),
    ];
    let listed = |path: &str| CONFIG_SHOWN.contains(&path) || CONFIG_MASKED.contains(&path);
    let mut found = std::collections::BTreeSet::new();
    for (name, prefix) in CONFIG_STRUCTS {
        let fields = sources
            .iter()
            .find_map(|s| fields_of(s, name))
            .unwrap_or_else(|| panic!("struct {name} is not in the sources"));
        assert!(!fields.is_empty(), "{name}: no fields read");
        for (field, ty) in fields {
            // not read from the file
            let given = [("Config", "config_file"), ("WasmCacheSection", "key")];
            if given.contains(&(*name, field.as_str())) {
                continue;
            }
            let path = match prefix {
                &"" => field.clone(),
                p => format!("{p}.{field}"),
            };
            // a struct of its own: its fields are checked under its name
            let idents: Vec<&str> = ty
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .filter(|w| !w.is_empty())
                .collect();
            let nested: Vec<&&str> = idents
                .iter()
                .filter(|w| w.ends_with("Section") || w.ends_with("Peer") || w.ends_with("Limits"))
                .collect();
            if !nested.is_empty() {
                for n in nested {
                    assert!(
                        CONFIG_STRUCTS.iter().any(|(s, _)| **s == **n),
                        "{path}: struct {n} is not in CONFIG_STRUCTS"
                    );
                }
                continue;
            }
            // numbers and flags are always shown
            let plain = idents
                .iter()
                .all(|w| matches!(*w, "Option" | "bool" | "u16" | "u32" | "u64" | "f64"));
            if plain {
                continue;
            }
            assert!(
                listed(&path),
                "{path} ({ty}) holds text: add it to CONFIG_SHOWN (it never holds a secret) \
                     or to CONFIG_MASKED"
            );
            // the texts under the names of a map
            let values = format!("{path}.*");
            if ty.contains("BTreeMap<String,") && listed(&values) {
                found.insert(values);
            }
            found.insert(path);
        }
    }
    // the one enum with fields: an entry of `backups.send_links`
    let sections = sources
        .iter()
        .find_map(|s| Some(&s[s.find("pub enum SendLinkEntry {")?..]));
    let entry = sections.unwrap();
    let entry = &entry[..entry.find("\n}").unwrap()];
    let inner: Vec<&str> = entry
        .lines()
        .filter_map(|l| l.trim().strip_suffix(": String,"))
        .collect();
    assert_eq!(inner, ["link", "folder"], "SendLinkEntry changed");
    for f in inner {
        let path = format!("backups.send_links.{f}");
        assert!(listed(&path), "{path}");
        found.insert(path);
    }
    // and no entry of the lists names a field that is gone
    for path in CONFIG_SHOWN.iter().chain(CONFIG_MASKED) {
        assert!(found.contains(*path), "{path}: no such field of the config");
    }
    assert!(
        !CONFIG_SHOWN.iter().any(|p| CONFIG_MASKED.contains(p)),
        "a field is on both lists"
    );
}

/// The `config` section of a backup, from a real file: what is on the
/// list is shown, every other text is the mask.
#[test]
fn the_config_copy_of_a_backup_is_masked_by_default() {
    let dir = std::env::temp_dir().join(format!("wyrmd-mask-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("wyrmd.json5");
    std::fs::write(
        &file,
        r#"{
                site: "plant", data_dir: "/var/lib/wyrm", profile: "prod",
                listen: ["tls/0.0.0.0:7447", "quic/0.0.0.0:7448#key=/etc/k.key;tok=hunter2x"],
                connect: ["tls/central.example:7447?token=hunter2y"],
                admin_keys: ["00ff00ff"],
                metrics_interval_ms: 5000,
                links: {
                    plc: { driver: "snmp", params: {
                        community: "hunter2a", conninfo: "host=h password=hunter2b",
                        note: "Password = hunter2c", privkey: "hunter2d", port: 161,
                        connections: { c1: { url: "http://u:hunter2e@h/x", poll_ms: 500 } },
                    } },
                    uns: { driver: "uplink-mqtt", params: {
                        net: "broker.example:8883",
                        upstreams: [{ name: "main", url: "mqtts://broker.example" }],
                    } },
                },
                gateway: { listen: "0.0.0.0:8445", tls_cert: "/etc/wyrm/gw.pem",
                           tls_key: "/etc/wyrm/gw.key",
                           mcp: { public_url: "https://broker.example:8445" } },
                packages: { repository: "https://ci:hunter2f@repo.example/index.json?sig=hunter2g" },
                peers: { upstream: [{ site: "central", endpoint: "quic/central.example:7448",
                                      ca: "/etc/wyrm/ca.pem", cert: "/etc/wyrm/b.pem",
                                      key: "/etc/wyrm/b.key" }] },
                backups: { export_secrets: false, send_links: ["s3", { link: "dav", folder: "wyrm" }] },
            }"#,
    )
    .unwrap();
    // the file is a configuration this broker reads
    Config::from_json5(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let text = masked_config(&file).unwrap();
    assert!(!text.contains("hunter2"), "{text}");
    assert!(
        !text.contains("gw.key") && !text.contains("b.key"),
        "{text}"
    );
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    let mask = wyrm_admin::secrets::MASK;
    assert_eq!(v["site"], "plant");
    assert_eq!(v["listen"][0], "tls/0.0.0.0:7447");
    assert_eq!(v["listen"][1], "quic/0.0.0.0:7448#***");
    assert_eq!(v["connect"][0], "tls/central.example:7447?***");
    assert_eq!(v["admin_keys"][0], "00ff00ff");
    assert_eq!(v["metrics_interval_ms"], 5000);
    assert_eq!(v["links"]["plc"]["driver"], "snmp");
    let params = &v["links"]["plc"]["params"];
    for name in ["community", "conninfo", "note", "privkey"] {
        assert_eq!(params[name], mask, "{name}");
    }
    assert_eq!(params["port"], 161);
    assert_eq!(params["connections"]["c1"]["url"], mask);
    assert_eq!(params["connections"]["c1"]["poll_ms"], 500);
    assert_eq!(v["gateway"]["tls_cert"], "/etc/wyrm/gw.pem");
    assert_eq!(v["gateway"]["tls_key"], mask);
    assert_eq!(
        v["gateway"]["mcp"]["public_url"],
        "https://broker.example:8445"
    );
    assert_eq!(
        v["packages"]["repository"],
        "https://***@repo.example/index.json?***"
    );
    // a platform link's upstreams are its params: masked as every link's (ADR 0074)
    assert_eq!(v["links"]["uns"]["params"]["net"], mask);
    assert_eq!(v["links"]["uns"]["params"]["upstreams"][0]["url"], mask);
    assert_eq!(
        v["peers"]["upstream"][0]["endpoint"],
        "quic/central.example:7448"
    );
    assert_eq!(v["peers"]["upstream"][0]["key"], mask);
    assert_eq!(v["backups"]["export_secrets"], false);
    assert_eq!(v["backups"]["send_links"][0], "s3");
    assert_eq!(v["backups"]["send_links"][1]["folder"], "wyrm");
    let _ = std::fs::remove_dir_all(&dir);
}

/// ADR 0048 §3.4: the host names where backups may be sent; a folder
/// that is no plain relative path is refused when the file is read.
#[test]
fn send_links_name_a_link_and_its_folder() {
    let cfg = |send: &str| {
        Config::from_json5(&format!(
            r#"{{ site: "s", data_dir: "/tmp/x", backups: {{ send_links: {send} }} }}"#
        ))
    };
    assert!(cfg("[]").unwrap().backups.send_links.is_empty());
    let links = cfg(r#"["files", { link: "s3", folder: "/site/backups/" }, { link: "dav" }]"#)
        .unwrap()
        .backups
        .checked_send_links()
        .unwrap();
    let got: Vec<(&str, &str)> = links
        .iter()
        .map(|l| (l.link.as_str(), l.folder.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("files", "backups"),
            ("s3", "site/backups"),
            ("dav", "backups")
        ]
    );
    for bad in [
        r#"[{ link: "files", folder: "../other" }]"#,
        r#"[{ link: "files", folder: "a/../../b" }]"#,
        r#"[{ link: "files", folder: "a//b" }]"#,
        r#"[{ link: "files", folder: "" }]"#,
        r#"[{ link: "a/b", folder: "x" }]"#,
        r#"["files", { link: "files", folder: "x" }]"#,
        r#"[{ folder: "x" }]"#,
    ] {
        assert!(cfg(bad).is_err(), "{bad}");
    }
}

/// ADR 0043: a `builtin` form of the official manifest is a driver this
/// binary hosts (`wyr repo check` cannot see this list).
#[test]
fn official_builtin_forms_are_drivers_of_wyrmd() {
    let drivers = Drivers::default().drivers();
    for l in &wyrm_admin::official::embedded().links {
        if let Some(d) = &l.forms.builtin {
            assert!(
                drivers.contains(&d.as_str()),
                "links/official.json: {} says builtin {d}, wyrmd hosts {drivers:?}",
                l.id
            );
        }
    }
    let cfg = Config::from_json5(r#"{ site: "s", packages: { repository: "official" } }"#).unwrap();
    assert_eq!(
        wyrm_admin::official::repository_url(cfg.packages.repository.as_deref()),
        Some(wyrm_admin::official::embedded().index_url())
    );
    // ADR 0048: how long an updated package's previous version is kept
    assert_eq!(cfg.packages.keep_previous_days, 7);
    assert_eq!(
        Config::from_json5(r#"{ site: "s" }"#)
            .unwrap()
            .packages
            .keep_previous_days,
        7
    );
    let cfg = Config::from_json5(r#"{ site: "s", packages: { keep_previous_days: 30 } }"#).unwrap();
    assert_eq!(cfg.packages.keep_previous_days, 30);
    // ADR 0051 §1: no seed unless a directory is named
    assert_eq!(cfg.packages.seed_dir, None);
    let cfg =
        Config::from_json5(r#"{ site: "s", packages: { seed_dir: "/usr/share/wyrm/seed" } }"#)
            .unwrap();
    assert_eq!(
        cfg.packages.seed_dir.as_deref(),
        Some(std::path::Path::new("/usr/share/wyrm/seed"))
    );
}

#[test]
fn scheduler_section_and_reserved_ids() {
    let parse = |extra: &str| Config::from_json5(&format!(r#"{{ site: "s", {extra} }}"#));
    let d = parse("").unwrap().scheduler;
    assert!(d.enabled);
    assert_eq!(d.store_mb, 64);
    let q = parse("").unwrap().dql;
    assert!(q.enabled);
    assert_eq!(q.store_mb, 16);
    assert!(!parse("dql: { enabled: false }").unwrap().dql.enabled);
    let a = parse("").unwrap().alarm;
    assert!(a.enabled);
    assert_eq!(
        (a.store_mb, a.retention_days, a.max_records),
        (64, 365, 100_000)
    );
    let a = parse("alarm: { enabled: false, retention_days: 30, max_records: 1000 }")
        .unwrap()
        .alarm;
    assert!(!a.enabled);
    assert_eq!((a.retention_days, a.max_records), (30, 1000));
    // ADR 0074: no `uplink` section; the platform links are links of `links`, and the id
    // `uplink` is free
    assert!(parse("uplink: { net: \"b.example:8883\" }").is_err());
    let l = parse(
        r#"links: { uplink: { driver: "uplink-mqtt", params: { net: "*.example:8883", upstreams: [{ name: "x", url: "mqtts://b.example" }] } } }"#,
    )
    .unwrap()
    .links;
    assert_eq!(l["uplink"].driver, "uplink-mqtt");
    let off = parse("scheduler: { enabled: false }").unwrap().scheduler;
    assert!(!off.enabled);
    assert_eq!(off.store_mb, 64);
    for bad in [
        "scheduler: { store_mb: 0 }",
        "scheduler: { store_mb: 65 }",
        "scheduler: { other: 1 }",
        r#"links: { scheduler: { driver: "mock" } }"#,
        r#"links: { dql: { driver: "mock" } }"#,
        "dql: { store_mb: 0 }",
        "dql: { nope: true }",
        "alarm: { store_mb: 65 }",
        "alarm: { other: 1 }",
        r#"links: { alarm: { driver: "mock" } }"#,
        r#"links: { storage: { driver: "mock" } }"#,
    ] {
        assert!(parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_pkg_app_runs_its_own_package() {
    let comp = |v: &Value| match v {
        Value::Map(m) => m.get("component").cloned(),
        _ => None,
    };
    let p = app_component("echo", Value::Null).unwrap();
    assert_eq!(comp(&p), Some(Value::Str("echo".into())));
    let mut m = std::collections::BTreeMap::new();
    m.insert("component".to_owned(), Value::Str("echo".into()));
    m.insert("rate".to_owned(), Value::UInt(1));
    assert!(app_component("echo", Value::Map(m.clone())).is_ok());
    m.insert("component".to_owned(), Value::Str("other".into()));
    assert!(app_component("echo", Value::Map(m)).is_err());
}

/// A component on a driver that does not run it is refused before the link is made or changed.
#[test]
fn a_component_fits_its_driver() {
    use wyrm_link_wasm::NoWorld;
    let world = |name: &str| match name {
        "app" => Ok(ComponentWorld::App),
        "framework" => Ok(ComponentWorld::FrameworkDriver),
        "point" => Ok(ComponentWorld::Point),
        "tcp" => Ok(ComponentWorld::Driver),
        "damaged" => Err(NoWorld::Unreadable {
            name: name.into(),
            path: "/store/damaged.wasm".into(),
            error: std::io::Error::other("bad block"),
        }),
        _ => Err(NoWorld::Absent {
            name: name.into(),
            path: None,
        }),
    };
    let map = |k: &str, v: Value| Value::Map([(k.to_owned(), v)].into());
    let own = |name: &str| map("component", name.into());
    let conn = |name: &str| map("connections", map("a", own(name)));
    for (driver, params, why) in [
        ("app", own("app"), None),
        ("driver", own("framework"), None),
        ("wasm", conn("point"), None),
        ("wasm", conn("tcp"), None),
        ("wasm", conn("none"), None),
        ("pkg:point", conn("tcp"), None),
        ("pkg:framework", conn("app"), None),
        ("wasm", conn("app"), Some("app does not run on driver wasm")),
        (
            "wasm",
            conn("framework"),
            Some("make a link on pkg:framework"),
        ),
        (
            "app",
            own("point"),
            Some("point does not run on driver app"),
        ),
        (
            "driver",
            own("app"),
            Some("app does not run on driver driver"),
        ),
        ("pkg:point", own("point"), Some("runs in a connection")),
        // a file that cannot be read was not checked: no "it fits"
        (
            "wasm",
            conn("damaged"),
            Some("package damaged: its component /store/damaged.wasm cannot be read: bad block"),
        ),
        (
            "pkg:damaged",
            Value::Null,
            Some("cannot be read: bad block"),
        ),
    ] {
        let r = components_fit(driver, &params, &world);
        match (r, why) {
            (Ok(()), None) => {}
            (Err(e), Some(why)) => assert!(e.message.contains(why), "{driver}: {}", e.message),
            (r, why) => panic!("{driver} {params:?}: {r:?}, not {why:?}"),
        }
    }
}

/// A link on a package whose component file is absent, is no file or is no component does not
/// start, and the refusal names the package, the file and the cause. It never starts on the
/// driver `wasm`, which read the params of another driver and said `params.net: unknown field`
/// (a board whose SD card had damaged the file).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_package_link_without_a_readable_component_is_refused() {
    use wyrm_core::Status;
    let dir = std::env::temp_dir().join(format!("wyrmd-noworld-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("nw-folder.wasm")).unwrap();
    std::fs::write(dir.join("nw-garbage.wasm"), b"\0not a component").unwrap();
    wyrm_link_wasm::set_component_root(dir.clone());
    let mut c = zenoh::Config::default();
    for (k, v) in [
        ("scouting/multicast/enabled", "false"),
        ("scouting/gossip/enabled", "false"),
        ("listen/endpoints", "[]"),
    ] {
        c.insert_json5(k, v).unwrap();
    }
    let session = zenoh::open(c).await.unwrap();
    // the params of a driver of the framework, which the driver `wasm` does not know
    let net = Value::Array(vec![Value::Str("10.0.0.7:502".into())]);
    let params = Value::Map([("net".to_owned(), net)].into());
    let host = Drivers::default();
    for (name, status, cause) in [
        (
            "nw-absent",
            Status::InvalidParameter,
            "no WASM component here",
        ),
        (
            "nw-folder",
            Status::InternalError,
            "cannot be read: not a file",
        ),
        (
            "nw-garbage",
            Status::InvalidParameter,
            "is not one this broker runs",
        ),
    ] {
        let driver = format!("pkg:{name}");
        assert!(host.slow_start(&driver));
        let cfg = LinkConfig::new("t", "l1");
        let Err(e) = host
            .start(session.clone(), cfg, driver.clone(), params.clone())
            .await
        else {
            panic!("{driver} started")
        };
        let file = dir.join(format!("{name}.wasm")).display().to_string();
        assert_eq!(e.status, status, "{}", e.message);
        for part in [format!("package {name}: ").as_str(), file.as_str(), cause] {
            assert!(e.message.contains(part), "{}: no {part:?}", e.message);
        }
        assert!(!e.message.contains("unknown field"), "{}", e.message);
        assert!(!e.message.contains("10.0.0.7"), "{}", e.message);
        // `validate` and the check of a config say the same text
        let v = host.validate(&driver, &params).unwrap_err();
        assert_eq!(v.message, e.message);
    }
    // the check of what the params name refuses a file it could not read, and no other
    let fit = |name: &str| host.components_fit(&format!("pkg:{name}"), &params);
    assert!(fit("nw-absent").is_ok() && fit("nw-garbage").is_ok());
    assert!(fit("nw-folder").unwrap_err().message.contains("not a file"));
    session.close().await.unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

/// Every refusal reads as it did when these errors were strings, and
/// `main` prints it as a text in quotes.
#[test]
fn errors_read_as_before() {
    let printed = |e: Error| format!("{e:?}");
    let id = || wyrm_admin::registry::validate_link_id("A B").unwrap_err();
    let folder = || wyrm_admin::control::send::check_folder("../x").unwrap_err();
    let io = || std::io::Error::other("cause");
    for (e, want) in [
        (
            SendLinksError::Link(id()).to_string(),
            "backups.send_links: link id: illegal character ' ' in segment A B",
        ),
        (
            SendLinksError::Folder {
                link: "s3".into(),
                source: folder(),
            }
            .to_string(),
            "backups.send_links: link s3: folder \"../x\": a relative path of plain names \
                 (no `..`, no empty segment)",
        ),
        (
            SendLinksError::Twice("s3".into()).to_string(),
            "backups.send_links: link s3 twice (one folder a link)",
        ),
        (
            KeyFileError::Read {
                path: "/d/state.key".into(),
                source: io(),
            }
            .to_string(),
            "/d/state.key: cause",
        ),
        (
            KeyFileError::NotHex("/d/state.key".into()).to_string(),
            "/d/state.key: not hex",
        ),
        (
            KeyFileError::Length("/d/state.key".into()).to_string(),
            "/d/state.key: expected 32 bytes",
        ),
        (
            VerifyError::Key(KeyFileError::Length("/d/state.key".into())).to_string(),
            "/d/state.key: expected 32 bytes",
        ),
        (
            VerifyError::Store(wyrm_state::StateError::InUse("/d/state".into())).to_string(),
            "/d/state is in use by another process",
        ),
    ] {
        assert_eq!(e, want);
    }
    assert_eq!(
        printed(SendLinksError::Twice("s3".into()).into()),
        "\"backups.send_links: link s3 twice (one folder a link)\""
    );
    assert_eq!(
        printed(KeyFileError::Length("/d/state.key".into()).into()),
        "\"/d/state.key: expected 32 bytes\""
    );
    assert_eq!(
        printed(VerifyError::Key(KeyFileError::Length("/d/state.key".into())).into()),
        "\"/d/state.key: expected 32 bytes\""
    );
    // the configuration is refused with the same line
    let e = Config::from_json5(
        r#"{ site: "s", data_dir: "/tmp/x", backups: { send_links: ["a", "a"] } }"#,
    )
    .unwrap_err();
    assert_eq!(
        format!("{e:?}"),
        "\"backups.send_links: link a twice (one folder a link)\""
    );
    assert!(matches!(
        e.downcast_ref::<SendLinksError>(),
        Some(SendLinksError::Twice(l)) if l == "a"
    ));
    let e = Config::from_json5(r#"{ site: "s", data_dir: "/tmp/x", updates: { trial_s: 5 } }"#)
        .unwrap_err();
    assert_eq!(format!("{e:?}"), "\"updates.trial_s 5: 10 to 3600\"");
    assert!(matches!(
        e.downcast_ref::<update::UpdatesError>(),
        Some(update::UpdatesError::TrialS(5))
    ));
}

/// A key file is refused by variant; a file that is not read keeps its
/// cause.
#[test]
fn key_files_are_refused_by_variant() {
    let d = std::env::temp_dir().join(format!("wyrmd-keyfile-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    assert!(matches!(
        read_key(&d.join("none")),
        Err(KeyFileError::Read { source, .. }) if source.kind() == std::io::ErrorKind::NotFound
    ));
    std::fs::write(d.join("k"), "zz").unwrap();
    assert!(matches!(
        read_key(&d.join("k")),
        Err(KeyFileError::NotHex(_))
    ));
    std::fs::write(d.join("k"), "abcd").unwrap();
    assert!(matches!(
        read_key(&d.join("k")),
        Err(KeyFileError::Length(_))
    ));
    std::fs::write(d.join("k"), format!("{}\n", "ab".repeat(32))).unwrap();
    assert_eq!(read_key(&d.join("k")).unwrap().len(), 32);
    let _ = std::fs::remove_dir_all(&d);
}

/// Issue #215.2: while a setup can still happen (a `setup_file` there and no user, or a
/// pending `setup.hash`), the broker does not start when the gateway's TLS names no CA a
/// setup client can pin (one operator leaf, no `tls_ca`): `/api/info` would give no
/// `setup_proof`. Once the setup is over, a `setup_file` left in the config is only a
/// warning: a board image keeps it after its first admin. A `tls_ca`, a chain in
/// `tls_cert` and plain HTTP on loopback are taken with a setup pending.
#[test]
fn a_pending_setup_needs_a_ca_the_client_can_pin() {
    use rcgen::{BasicConstraints, CertificateParams, IsCa, Issuer, KeyPair};
    let dir = std::env::temp_dir().join(format!("wyrmd-setup-ca-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let ca_key = KeyPair::generate().unwrap();
    let mut ca_p = CertificateParams::new(Vec::<String>::new()).unwrap();
    ca_p.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let ca = ca_p.self_signed(&ca_key).unwrap();
    let issuer = Issuer::new(ca_p, ca_key);
    let leaf_key = KeyPair::generate().unwrap();
    let leaf = CertificateParams::new(vec!["broker.example".to_owned()])
        .unwrap()
        .signed_by(&leaf_key, &issuer)
        .unwrap();
    let write = |name: &str, text: String| {
        let p = dir.join(name);
        std::fs::write(&p, text).unwrap();
        p
    };
    let ca_pem = write("ca.pem", ca.pem());
    let leaf_pem = write("leaf.pem", leaf.pem());
    let chain_pem = write("chain.pem", format!("{}{}", leaf.pem(), ca.pem()));
    let key_pem = write("leaf.key", leaf_key.serialize_pem());
    let hash = wyrm_core::hex::encode(wyrm_core::setup::code_of(&[7u8; 16]).1);
    let setup = dir.join("setup");
    // the broker's start of the gateway, in data directory `data`
    let open = |data: &str, gateway: String| {
        let cfg = Config::from_json5(&format!(
            r#"{{ site: "plant", data_dir: {:?}, gateway: {{ {gateway}, setup_file: {setup:?} }} }}"#,
            dir.join(data)
        ))
        .unwrap();
        let g = cfg.gateway.clone().unwrap();
        open_gateway(&cfg, &g, true)
    };
    let tls = |cert: &std::path::Path| {
        format!(r#"listen: "0.0.0.0:8445", tls_cert: {cert:?}, tls_key: {key_pem:?}"#)
    };
    let refused = |r: Result<Arc<wyrm_gateway::Gateway>, Error>| match r {
        Ok(_) => panic!("the gateway opened"),
        Err(e) => {
            let e = e.to_string();
            assert!(
                e.contains("tls_ca") && e.contains("remove setup_file"),
                "{e}"
            );
        }
    };

    // a setup file waits, no user: refused, and the file stays for the next start
    std::fs::write(&setup, &hash).unwrap();
    refused(open("file", tls(&leaf_pem)));
    assert!(setup.exists());
    // a pending hash in the gateway's directory: refused
    std::fs::remove_file(&setup).unwrap();
    let pending = dir.join("hash/gateway").join(wyrm_gateway::setup::FILE);
    std::fs::create_dir_all(pending.parent().unwrap()).unwrap();
    std::fs::write(&pending, &hash).unwrap();
    refused(open("hash", tls(&leaf_pem)));

    // the setup is over (no file, no hash): the broker starts; a user made, then a
    // setup file beside it is void, and the broker starts too
    let gw = open("done", tls(&leaf_pem)).unwrap();
    gw.add_user("first", "the first admin's password", vec!["admin".into()])
        .unwrap();
    drop(gw);
    std::fs::write(&setup, &hash).unwrap();
    let gw = open("done", tls(&leaf_pem)).unwrap();
    assert!(!gw.setup_pending());
    assert!(!setup.exists(), "the void file is removed");
    drop(gw);

    // with a CA the client can pin, or no TLS on loopback, a pending setup is taken
    for (data, gateway) in [
        ("ca", format!("{}, tls_ca: {ca_pem:?}", tls(&leaf_pem))),
        ("chain", tls(&chain_pem)),
        ("plain", r#"listen: "127.0.0.1:8445""#.to_owned()),
    ] {
        std::fs::write(&setup, &hash).unwrap();
        let gw = open(data, gateway).unwrap();
        assert!(gw.setup_pending(), "{data}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The router keeps `~val` storages only for raw puts (ADR 0054): the broker's `sys`, each
/// flow's own state (one level, not its nodes) and each external link; no storage takes the
/// values of the other links or of other sites.
#[test]
fn val_storages_keep_only_raw_puts() {
    let v: serde_json::Value =
        serde_json::from_str(&config::val_storages("s1", &["dev-1".into()])).unwrap();
    let mut keys: Vec<&str> = v["storages"]
        .as_object()
        .unwrap()
        .values()
        .map(|s| {
            assert_eq!(s["volume"], "memory");
            s["key_expr"].as_str().unwrap()
        })
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "wy/s1/dataflows/*/~val",
            "wy/s1/downstream/dev-1/**/~val",
            "wy/s1/sys/**/~val"
        ]
    );
}

/// A row of the table of built-in drivers answers to the name its link type declares, and
/// no name stands twice (ADR 0073).
#[test]
fn builtin_rows_carry_their_links_names() {
    let rows = embedded::builtin_rows();
    for (row, link) in &rows {
        assert_eq!(row, link, "the row of {link} is named {row}");
    }
    let mut names = Drivers::default().drivers();
    let n = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), n, "a driver name stands twice");
}

/// The `alarm` section's defaults are the alarm link's own, also in a build without it.
#[cfg(feature = "alarm")]
#[test]
fn alarm_defaults_are_the_links() {
    assert_eq!(
        sections::ALARM_RETENTION_DAYS,
        wyrm_link_alarm::limits::DEFAULT_RETENTION_DAYS
    );
    assert_eq!(
        sections::ALARM_MAX_RECORDS,
        wyrm_link_alarm::limits::DEFAULT_MAX_RECORDS
    );
}

/// A change stored before the router's build began is in it: its request, which comes 300 ms
/// after the change, rebuilds nothing. A later one does.
#[tokio::test]
async fn a_request_older_than_the_router_rebuilds_nothing() {
    use wyrm_admin::Rebuild;
    let (tx, mut asks) = tokio::sync::mpsc::unbounded_channel();
    tx.send(RebuildAsk::new(Rebuild::Links)).unwrap();
    tx.send(RebuildAsk::new(Rebuild::Grants)).unwrap();
    std::thread::sleep(Duration::from_millis(2));
    let built = std::time::Instant::now();
    tx.send(RebuildAsk::new(Rebuild::UpstreamKeys)).unwrap();
    let ask = rebuild_after(&mut asks, built, "s").await.unwrap();
    assert_eq!(ask.why, Rebuild::UpstreamKeys);
    tx.send(RebuildAsk {
        why: Rebuild::Links,
        at: built,
    })
    .unwrap();
    assert!(rebuild_after(&mut asks, built, "s").await.is_some());
    drop(tx);
    assert!(rebuild_after(&mut asks, built, "s").await.is_none());
}

/// A server answers a QUIC packet of a version it does not know with the versions it does
/// (RFC 9000 §6): `true` when one listens on `port`.
async fn quic_listens(port: u16) -> bool {
    let mut hello = vec![0u8; 1200];
    hello[..7].copy_from_slice(&[0xc0, 0x1a, 0x2a, 0x3a, 0x4a, 8, 1]);
    hello[14] = 8;
    let s = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    s.send_to(&hello, ("127.0.0.1", port)).await.unwrap();
    let mut buf = [0u8; 1500];
    let answer = tokio::time::timeout(Duration::from_millis(500), s.recv_from(&mut buf));
    matches!(answer.await, Ok(Ok((n, _))) if n > 5 && buf[1..5] == [0; 4])
}

/// The ports of `peers.listen` and `peers.enroll` are held past the wait: the broker serves
/// without them, and opens both by itself once they are free.
#[tokio::test(flavor = "multi_thread")]
async fn a_quic_listener_comes_up_when_its_port_is_free() {
    let held = ["127.0.0.1:0"; 2].map(|a| std::net::UdpSocket::bind(a).unwrap());
    let [listen, enroll] = [0, 1].map(|i| held[i].local_addr().unwrap().port());
    let tcp = std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .unwrap()
        .port();
    let dir = std::env::temp_dir().join(format!("wyrmd-quic-retry-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cfg = Config::from_json5(&format!(
        r#"{{ site: "s", data_dir: {dir:?}, listen: ["tcp/127.0.0.1:{tcp}"],
              scheduler: {{ enabled: false }}, dql: {{ enabled: false }},
              alarm: {{ enabled: false }},
              peers: {{ listen: "quic/127.0.0.1:{listen}", enroll: "quic/127.0.0.1:{enroll}" }} }}"#
    ))
    .unwrap();
    let mut d = Daemon::open(cfg, "wyrmd".into()).unwrap();
    d.quic_port_wait = Duration::from_millis(300);
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let mut run = tokio::spawn(d.run_until(async {
        let _ = stopped.await;
    }));
    let up = async {
        while tokio::net::TcpStream::connect(("127.0.0.1", tcp))
            .await
            .is_err()
        {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    tokio::select! {
        r = &mut run => panic!("the broker ended: {r:?}"),
        r = tokio::time::timeout(Duration::from_secs(60), up) => r.expect("serves without them"),
    }
    // long enough for a check that finds them held
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(!run.is_finished() && !quic_listens(listen).await && !quic_listens(enroll).await);
    drop(held);
    let back = async {
        while !(quic_listens(listen).await && quic_listens(enroll).await) {
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(60), back)
        .await
        .expect("both listeners are back");
    stop.send(()).unwrap();
    run.await.unwrap().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

/// ADR 0078 §2: the certificate of a viewer server opens no session on the broker's TLS
/// listener (it is for server auth only), while a link's certificate of the same CA does.
#[tokio::test(flavor = "multi_thread")]
async fn a_viewer_certificate_opens_no_session() {
    use wyrm_gateway::viewers::ViewerCa as _;
    let dir = std::env::temp_dir().join(format!("wyrmd-viewer-tls-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let pki = wyrm_admin::secret::Pki::open_or_create(&dir.join("pki")).unwrap();
    let server = pki
        .issue("broker", &["127.0.0.1".into()], true, &dir, "server")
        .unwrap();
    let link = pki.issue("plc1", &[], false, &dir, "plc1").unwrap();
    // as a viewer server: its own key, a request, the certificate of the site's CA
    let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
    let csr = rcgen::CertificateParams::default()
        .serialize_request(&key)
        .unwrap()
        .pem()
        .unwrap();
    let id = "0".repeat(32);
    let got = pki
        .sign_viewer_csr(&id, &["10.0.0.7".into()], &csr)
        .unwrap();
    let viewer = wyrm_admin::secret::CertFiles {
        cert: dir.join("viewer.pem"),
        key: dir.join("viewer.key"),
    };
    std::fs::write(&viewer.cert, got.pem).unwrap();
    std::fs::write(&viewer.key, key.serialize_pem()).unwrap();

    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let endpoint = format!(r#"["tls/127.0.0.1:{port}"]"#);
    let open = |listen: Option<&wyrm_admin::secret::CertFiles>,
                connect: Option<&wyrm_admin::secret::CertFiles>| {
        let mut c = zenoh::Config::default();
        let mut set = |k: &str, v: &str| c.insert_json5(k, v).unwrap();
        set("scouting/multicast/enabled", "false");
        set("connect/timeout_ms", "2000");
        let mut tls = serde_json::json!({
            "root_ca_certificate": pki.ca_path(), "enable_mtls": true
        });
        if let Some(f) = listen {
            set("mode", r#""router""#);
            set("listen/endpoints", &endpoint);
            tls["listen_certificate"] = serde_json::json!(f.cert);
            tls["listen_private_key"] = serde_json::json!(f.key);
        }
        if let Some(f) = connect {
            set("mode", r#""client""#);
            set("connect/endpoints", &endpoint);
            tls["connect_certificate"] = serde_json::json!(f.cert);
            tls["connect_private_key"] = serde_json::json!(f.key);
        }
        set("transport/link/tls", &tls.to_string());
        zenoh::open(c)
    };
    let router = open(Some(&server), None).await.unwrap();
    assert!(
        open(None, Some(&viewer)).await.is_err(),
        "server auth is no client"
    );
    let s = open(None, Some(&link)).await.expect("a link's certificate");
    s.close().await.unwrap();
    router.close().await.unwrap();

    // the broker's own names, which no viewer server gets
    let cfg = Config::from_json5(
        r#"{ site: "plant", listen: ["tls/10.0.0.1:7447"], tls_names: ["broker.example"],
             gateway: { listen: "127.0.0.1:8445" },
             peers: { listen: "quic/[2001:db8::1]:7448", enroll: "quic/enroll.example:7450" } }"#,
    )
    .unwrap();
    let ca = SiteViewerCa {
        ctl: std::sync::Weak::new(),
        cfg: Arc::new(cfg),
    };
    let own = ca.own_names().unwrap();
    for name in [
        "10.0.0.1",
        "broker.example",
        "2001:db8::1",
        "enroll.example",
        "wyrm-plant.local",
    ] {
        assert!(own.has(name), "{name}: {own:?}");
    }
    // a broker that stops signs nothing
    assert!(ca.issue(&id, &[], &csr).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

/// ADR 0078 §2: what the host tells of itself, an address the gateway's certificate leaves
/// out as well; a host that does not tell is an error, not a shorter list.
#[test]
fn own_names_of_the_host() {
    use wyrm_gateway::viewers::ViewerCaError;
    let cfg = Config::from_json5(r#"{ site: "plant" }"#).unwrap();
    let host = |name: Option<&str>, addrs: std::io::Result<Vec<&str>>| HostSelf {
        name: name.map(str::to_owned),
        addrs: addrs.map(|l| l.iter().map(|a| a.parse().unwrap()).collect()),
    };
    let own = own_names(
        &cfg,
        host(
            Some("Hall_PC.corp.example"),
            Ok(vec!["2001:db8::abcd", "10.0.0.5"]),
        ),
    )
    .unwrap();
    for name in [
        "2001:db8::abcd",
        "10.0.0.5",
        "hall-pc",
        "hall-pc.local",
        "hall-pc.other.example",
        "wyrm-plant.local",
    ] {
        assert!(own.has(name), "{name}: {own:?}");
    }
    assert!(!own.has("views.corp.example") && !own.has("10.0.0.6"));
    // every address of the interfaces, those `host_addrs` drops too
    let all = crate::gateway_tls::own_addrs().unwrap();
    assert!(all.iter().any(std::net::IpAddr::is_loopback), "{all:?}");
    for a in crate::gateway_tls::host_addrs() {
        assert!(all.contains(&a), "{a}");
    }
    let failed = || Err(std::io::Error::other("no interfaces"));
    for h in [
        host(Some("hall"), failed()),
        host(None, Ok(vec!["10.0.0.5"])),
        host(Some(" "), Ok(vec!["10.0.0.5"])),
    ] {
        assert!(matches!(
            own_names(&cfg, h),
            Err(ViewerCaError::OwnUnknown(_))
        ));
    }
}

/// The host of an endpoint, of `host:port` and of a bare host.
#[test]
fn endpoint_hosts() {
    for (ep, want) in [
        ("quic/plant.example:7448#x=1", "plant.example"),
        ("tls/[2001:db8::1]:7447?p=1", "2001:db8::1"),
        ("10.0.0.7:8445", "10.0.0.7"),
        ("plant", "plant"),
    ] {
        assert_eq!(endpoint_host(ep).as_deref(), Some(want));
    }
    assert_eq!(endpoint_host("tcp/:7447"), None);
}

/// ADR 0058, decision 7: `gateway.artifacts.writes` is on unless the file says `false`, and
/// a key it does not know is refused (a misspelt switch would leave the writes on).
#[test]
fn the_site_switch_of_artifact_writes() {
    let section = |s: &str| json5::from_str::<GatewaySection>(s);
    let on = |s: &str| section(s).unwrap().artifacts.writes;
    assert!(on(r#"{ listen: "127.0.0.1:0" }"#));
    assert!(on(r#"{ listen: "127.0.0.1:0", artifacts: {} }"#));
    assert!(!on(
        r#"{ listen: "127.0.0.1:0", artifacts: { writes: false } }"#
    ));
    assert!(section(r#"{ listen: "127.0.0.1:0", artifacts: { write: false } }"#).is_err());
}

#[test]
fn a_gateway_tunnel_names_its_access_or_says_that_it_has_none() {
    let parse = |t: &str| {
        Config::from_json5(&format!(
            r#"{{ site: "s", gateway: {{ listen: "127.0.0.1:8445", tunnel: {{ {t} }} }} }}"#
        ))
    };
    let access = r#"access: { team_url: "https://acme.cloudflareaccess.com", audiences: ["a"] }"#;
    let host = r#"hostname: "plant.example.com""#;
    let cfg = parse(&format!("{host}, {access}")).unwrap();
    let t = cfg.gateway.unwrap().tunnel.unwrap().config().unwrap();
    assert_eq!(t.listen.to_string(), "127.0.0.1:8446");
    assert!(t.access.is_some());
    assert!(parse(&format!("{host}, without_access: true")).is_ok());
    for bad in [
        host.to_owned(),
        format!("{host}, {access}, without_access: true"),
        format!(r#"{host}, {access}, listen: "0.0.0.0:8446""#),
        access.to_owned(),
        format!("{host}, {access}, acess: 1"),
    ] {
        assert!(parse(&bad).is_err(), "{bad}");
    }
    // Claude's connector past Access: only where there is one
    let open = access.replace(" }", ", mcp_without_access: true }");
    assert!(parse(&format!("{host}, {open}")).is_err(), "no gateway.mcp");
    let cfg = Config::from_json5(&format!(
        r#"{{ site: "s", gateway: {{ listen: "127.0.0.1:8445",
            mcp: {{ public_url: "https://plant.example.com" }}, tunnel: {{ {host}, {open} }} }} }}"#
    ))
    .unwrap();
    let t = cfg.gateway.unwrap().tunnel.unwrap().config().unwrap();
    assert!(t.access.unwrap().mcp_without_access);
}

/// ADR 0083: process links find a `tls/` listener without one in the config; one that is
/// there stays the only one.
#[test]
fn process_links_always_have_a_listener() {
    let of = |text: &str| {
        let mut c = Config::from_json5(text).unwrap();
        c.listen_for_links();
        c
    };
    let c = of(r#"{ site: "s" }"#);
    assert_eq!(c.listen.len(), 2);
    let ep = c.link_endpoint().unwrap();
    let port: u16 = ep.strip_prefix("tls/127.0.0.1:").unwrap().parse().unwrap();
    assert!((17447..27447).contains(&port), "{ep}");
    let c = of(r#"{ site: "s", listen: ["tls/0.0.0.0:7448"] }"#);
    assert_eq!(c.listen, ["tls/0.0.0.0:7448"]);
    // one with a certificate that is not the site CA's is not for them
    let own = "tls/0.0.0.0:7448#listen_certificate_file=/c.pem;listen_private_key_file=/k.pem";
    let c = of(&format!(r#"{{ site: "s", listen: ["{own}"] }}"#));
    assert_eq!(c.listen.len(), 2);
    let ep = c.link_endpoint().unwrap();
    assert!(
        ep.starts_with("tls/127.0.0.1:") && !ep.contains('#'),
        "{ep}"
    );
}

/// ADR 0083: which index brings packages, by what the setting says and what the build has.
#[test]
fn the_package_index_by_setting() {
    let of = |packages: &str| {
        let c =
            Config::from_json5(&format!("{{ site: \"s\", packages: {{ {packages} }} }}")).unwrap();
        (c.packages.index(), c.packages.missing_from())
    };
    let official = Some(wyrm_admin::official::embedded().index_url());
    let offered = official
        .clone()
        .filter(|_| !crate::embedded::carries_links());
    assert_eq!(of(""), (offered, official.clone()));
    assert_eq!(
        of(r#"repository: "official""#),
        (official.clone(), official)
    );
    assert_eq!(of(r#"repository: """#), (None, None));
    let own = Some("https://m.example/index.json".to_owned());
    assert_eq!(
        of(r#"repository: "https://m.example/index.json""#),
        (own.clone(), own)
    );
}

/// The admin, the flow engine and storage run on the broker's one session, and so on one
/// count of its declarations; the router after it has a new one.
#[tokio::test(flavor = "multi_thread")]
async fn the_services_of_a_broker_share_the_ids_of_their_session() {
    use wyrm_link_sdk::KeyIds;
    let dir = std::env::temp_dir().join(format!("wyrmd-key-ids-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let text = format!(
        r#"{{ site: "s", data_dir: "{}", listen: ["tcp/127.0.0.1:0"] }}"#,
        dir.display()
    );
    let d = Daemon::open(Config::from_json5(&text).unwrap(), "wyrmd".into()).unwrap();
    let mut before = None;
    for _ in 0..2 {
        let b = Broker::start(&d.cfg, &d.ctl, &d.flows, &d.storage, None, &[])
            .await
            .unwrap();
        let ids = KeyIds::of(b.session());
        for ctx in [
            b.admin.as_ref().unwrap().ctx().unwrap(),
            b.flows.as_ref().unwrap().ctx(),
            b.storage.as_ref().unwrap().ctx(),
        ] {
            assert!(ctx.key_ids() == ids, "{}", ctx.link());
        }
        assert!(before.replace(ids.clone()) != Some(ids));
        b.stop().await.unwrap();
    }
    d.ctl.shutdown().await;
}
