//! End-to-end tests: broker.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

mod e2e_support;
use e2e_support::*;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use wyrm_client::{ListEvent, SigningTokens, ValEvent, WyrmClient};
use wyrm_core::Value;
use wyrmd::Config;

/// Issue #207: what a real `wyrmd` prints when it does not start, for the
/// errors met most: a config it does not take, a `data_dir` it may not
/// make, a store another broker holds and a listener port in use. Each is
/// one line on stderr (`main` prints its error) and exit code 1; the log
/// goes to stdout.
#[tokio::test(flavor = "multi_thread")]
async fn a_start_that_fails_says_why_on_one_line() {
    let dir = temp_dir("starterr");
    std::fs::create_dir_all(&dir).unwrap();
    let run = |name: &str, cfg: String| {
        let path = dir.join(format!("{name}.json5"));
        std::fs::write(&path, cfg).unwrap();
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_wyrmd"))
            .arg("-c")
            .arg(&path)
            .env_clear()
            .env("RUST_LOG", "warn")
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        assert_eq!(out.status.code(), Some(1), "{name}: {err}");
        assert_eq!(err.lines().count(), 1, "{name}: {err}");
        err
    };

    // a field the config does not have
    let err = run(
        "field",
        format!(
            r#"{{ site: "s", data_dir: "{}", colour: "red" }}"#,
            dir.join("field").display()
        ),
    );
    assert!(
        err.starts_with("Error: \"wyrmd.json5: unknown field `colour`, expected one of `site`"),
        "{err}"
    );

    // a data_dir below a directory this user may not write
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let locked = dir.join("locked");
        std::fs::create_dir_all(&locked).unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o500)).unwrap();
        // root writes anyway: nothing to see then
        if std::fs::create_dir(locked.join("probe")).is_err() {
            let err = run(
                "locked",
                format!(
                    r#"{{ site: "s", data_dir: "{}" }}"#,
                    locked.join("data").display()
                ),
            );
            assert_eq!(
                err,
                "Error: \"data_dir: Permission denied (os error 13)\"\n"
            );
        }
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).unwrap();
    }

    // the stores of a broker that runs (here: held in this process)
    let data = dir.join("held");
    let cfg = |port: u16| {
        format!(
            r#"{{ site: "{SITE}", data_dir: "{}", listen: ["tcp/127.0.0.1:{port}"] }}"#,
            data.display()
        )
    };
    let daemon = open_daemon(
        Config::from_json5(&cfg(free_port())).unwrap(),
        env!("CARGO_BIN_EXE_wyrmd").into(),
    )
    .unwrap();
    let err = run("held", cfg(free_port()));
    let said = format!(
        "flows: {} is in use by another process",
        data.join("flows/state").display()
    );
    assert_eq!(err, format!("Error: {said:?}\n"));
    drop(daemon);

    // a listener port another process has
    let port = free_port();
    let _taken = std::net::TcpListener::bind(("127.0.0.1", port)).unwrap();
    let err = run(
        "port",
        format!(
            r#"{{ site: "s", data_dir: "{}", listen: ["tcp/127.0.0.1:{port}"] }}"#,
            dir.join("port").display()
        ),
    );
    assert!(
        err.starts_with(&format!(
            "Error: Can not create a new TCP listener bound to tcp/127.0.0.1:{port}: "
        )) && err.contains("Address already in use"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// What two tests on one port did on CI: the second broker cannot open its
/// listener, and the daemon ends with that error (Zenoh tries a listener
/// once and gives up).
#[tokio::test(flavor = "multi_thread")]
async fn a_listener_port_in_use_ends_the_daemon() {
    // the first port that this test really gets
    let (port, _held) = std::iter::repeat_with(free_port)
        .find_map(|p| Some((p, std::net::TcpListener::bind(("127.0.0.1", p)).ok()?)))
        .unwrap();
    let cfg = Config::from_json5(&format!(
        r#"{{ site: "busy", data_dir: "{}", listen: ["tcp/127.0.0.1:{port}"] }}"#,
        temp_dir("busy").display()
    ))
    .unwrap();
    let d = open_daemon(cfg, env!("CARGO_BIN_EXE_wyrmd").into()).unwrap();
    let r = tokio::time::timeout(Duration::from_secs(30), d.run_until(std::future::pending()))
        .await
        .expect("the daemon ends by itself");
    let e = r.expect_err("a port in use is an error").to_string();
    assert!(e.contains(&port.to_string()), "{e}");
}

#[test]
fn ports_are_unique_and_never_kernel_assigned() {
    let ports: Vec<u16> = (0..200).map(|_| free_port()).collect();
    let unique: std::collections::BTreeSet<_> = ports.iter().collect();
    assert_eq!(unique.len(), ports.len(), "a port handed out twice");
    // above a broker's own loopback listeners, below Linux's default ephemeral range (and
    // macOS's)
    assert!(
        ports.iter().all(|p| (27_447..32_000).contains(p)),
        "{ports:?}"
    );
    // and below this machine's, where it can be read
    if let Ok(range) = std::fs::read_to_string("/proc/sys/net/ipv4/ip_local_port_range") {
        let low: u32 = range.split_whitespace().next().unwrap().parse().unwrap();
        assert!(low >= 32_000, "ephemeral ports start at {low}: {range}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn list_resolve_set_invoke_over_router() {
    let env = Env::start("basic", MOCK).await;
    let c = env.client().await;
    let root = format!("wy/{SITE}/downstream/mock");

    let mut links = c.list(&format!("wy/{SITE}/downstream")).await.unwrap();
    let Some(ListEvent::Refreshed(snap)) = links.next().await else {
        panic!()
    };
    // and the embedded links: alarm, DQL, scheduler (ADR 0034, 0025, 0022)
    assert_eq!(
        snap.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(),
        ["alarm", "dql", "mock", "scheduler"]
    );
    assert_eq!(c.children(&format!("{root}/g1")).await.unwrap().len(), 4);
    // multi-term match: the raw selector survives the router hop
    let keys = c
        .resolve(&root, Some("type:1;unit:°C"), Some(2))
        .await
        .unwrap();
    assert_eq!(keys.len(), 8);

    c.set(&format!("{root}/g0/p0"), 33.0).await.unwrap();
    let mut args = BTreeMap::new();
    args.insert("n".to_owned(), Value::UInt(3));
    let mut s = c.invoke(&root, "count", Value::Map(args)).await.unwrap();
    let mut got = Vec::new();
    while let Some(v) = s.next().await {
        got.push(v.unwrap().unwrap());
    }
    assert_eq!(got.len(), 3);
    env.stop().await;
}

/// Broker storage (ADR 0017): nodes and values made over the router come
/// back after a restart of wyrmd.
#[tokio::test(flavor = "multi_thread")]
async fn storage_keeps_nodes_and_values_across_restarts() {
    let dir = temp_dir("data-storage");
    let env = Env::start_in(&dir, "").await;
    let c = env.client().await;
    let root = format!("wy/{SITE}/storage");
    let args = |kv: &[(&str, Value)]| {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    };
    c.invoke_one(&root, "add_node", args(&[("name", "plant".into())]))
        .await
        .unwrap();
    let number = args(&[("name", "temp".into()), ("type", Value::from("number"))]);
    c.invoke_one(&format!("{root}/plant"), "add_value", number)
        .await
        .unwrap();
    c.set(&format!("{root}/plant/temp"), 21.5).await.unwrap();
    let publish = args(&[("path", "plant/count".into()), ("value", Value::UInt(3))]);
    c.invoke_one(&root, "publish", publish).await.unwrap();
    assert_eq!(
        last_val(&c, &format!("{root}/plant/temp")).await,
        Some(Value::Float(21.5))
    );
    let wrong = c.set(&format!("{root}/plant/temp"), "warm").await;
    assert!(wrong.is_err(), "a number node refuses text");
    drop(c);
    env.stop().await;

    let env = Env::start_in(&dir, "").await;
    let c = env.client().await;
    let names: Vec<String> = c
        .children(&format!("{root}/plant"))
        .await
        .unwrap()
        .into_iter()
        .map(|n| n.name)
        .collect();
    assert_eq!(names, ["count", "temp"]);
    let temp = format!("{root}/plant/temp");
    let v = eventually("value after restart", 5, || async {
        last_val(&c, &temp).await
    })
    .await;
    assert_eq!(v, Value::Float(21.5));
    env.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn subscribe_reads_storage_first() {
    let env = Env::start("storage", MOCK).await;
    let c = env.client().await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let mut vals = c
        .subscribe(&format!("wy/{SITE}/downstream/mock/**"))
        .await
        .unwrap();
    let mut keys = std::collections::BTreeSet::new();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    while keys.len() < 8 && tokio::time::Instant::now() < deadline {
        if let Ok(Some(ValEvent::Sample { key, .. })) =
            tokio::time::timeout(Duration::from_secs(1), vals.next()).await
        {
            keys.insert(key);
        }
    }
    assert_eq!(keys.len(), 8);
    env.stop().await;
}

/// prod profile: a loopback session is a requester; it cannot publish into
/// a link's branch (that would let any local process pose as a link).
#[tokio::test(flavor = "multi_thread")]
async fn loopback_cannot_publish_into_down() {
    let env = Env::start("loopback", MOCK).await;
    let s = env.session().await;
    let key = format!("wy/{SITE}/downstream/fake/x/~val");
    s.put(&key, sample(1.0)).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let r = s.get(&key).await.unwrap();
    assert!(
        r.recv_async().await.is_err(),
        "storage must not have the forged value"
    );
    env.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn embedded_modbus_from_json5() {
    let (addr, dev, _task) = wyrm_link_modbus::sim::spawn("127.0.0.1:0").await.unwrap();
    dev.lock().unwrap().input[1] = 215;
    let env = Env::start(
        "modbus",
        &format!(
            r#"links: {{ plc1: {{ driver: "modbus", params: {{ connections: {{ c1: {{
                host: "127.0.0.1", port: {},
                devices: {{ ahu1: {{ unit: 1, points: {{
                  supply_temp: {{ table: "input", addr: 1, dtype: "i16", scale: 0.1, unit: "°C", poll_s: 0.05 }},
                }} }} }},
            }} }} }} }} }},"#,
            addr.port()
        ),
    )
    .await;
    let c = env.client().await;
    let node = format!("wy/{SITE}/downstream/plc1/c1/ahu1/supply_temp");
    let v = eventually("modbus value", 5, || async { last_val(&c, &node).await }).await;
    assert_eq!(v, Value::Float(21.5));
    env.stop().await;
}

/// A process link connects over TLS whatever names the site gives its broker: the certificate
/// always has the address the link dials, also one that was issued without it.
#[tokio::test(flavor = "multi_thread")]
async fn a_process_link_connects_to_a_broker_of_another_name() {
    let dir = temp_dir("tls-names");
    // a certificate of the site CA as an older version issued it
    let pki_dir = dir.join("pki");
    let pki = wyrm_admin::secret::Pki::open_or_create(&pki_dir).unwrap();
    let names = ["broker.plant".to_owned()];
    let cn = format!("broker:{SITE}");
    let old = pki
        .issue(&cn, &names, true, &pki_dir, "broker-server")
        .unwrap();
    let before = std::fs::read(&old.cert).unwrap();
    let env = Env::start_in(
        &dir,
        r#"tls_names: ["broker.plant"],
           links: { m: { driver: "mockdev", mode: "process" } },"#,
    )
    .await;
    let c = env.client().await;
    let state = format!("wy/{SITE}/sys/links/m/state");
    eventually("m connected", 20, || async {
        (last_val(&c, &state).await == Some(Value::UInt(2))).then_some(())
    })
    .await;
    assert_ne!(std::fs::read(&old.cert).unwrap(), before);
    env.stop().await;
}

/// The only `tls/` listener has a certificate of another CA, without the loopback address:
/// a process link connects all the same, to a listener the broker opens for it.
#[tokio::test(flavor = "multi_thread")]
async fn a_process_link_connects_beside_a_listener_with_its_own_certificate() {
    let dir = temp_dir("own-cert");
    let theirs = dir.join("theirs");
    let pki = wyrm_admin::secret::Pki::open_or_create(&theirs).unwrap();
    let names = ["broker.plant".to_owned()];
    let own = pki
        .issue("broker.plant", &names, true, &theirs, "own")
        .unwrap();
    let env = Env::start_with_tls(
        &dir.join("data"),
        r#"links: { m: { driver: "mockdev", mode: "process" } },"#,
        free_port(),
        free_port(),
        &format!(
            "#listen_certificate_file={};listen_private_key_file={}",
            own.cert.display(),
            own.key.display()
        ),
    )
    .await;
    let c = env.client().await;
    let state = format!("wy/{SITE}/sys/links/m/state");
    eventually("m connected", 20, || async {
        (last_val(&c, &state).await == Some(Value::UInt(2))).then_some(())
    })
    .await;
    env.stop().await;
}

/// Wiki iteration 2, criterion 1: the same modbus driver as a supervised process.
#[tokio::test(flavor = "multi_thread")]
async fn modbus_as_process() {
    let (addr, dev, _task) = wyrm_link_modbus::sim::spawn("127.0.0.1:0").await.unwrap();
    dev.lock().unwrap().input[1] = 215;
    let env = Env::start(
        "process",
        &format!(
            r#"links: {{ plc1: {{ driver: "modbus", mode: "process", params: {{ connections: {{ c1: {{
                host: "127.0.0.1", port: {},
                devices: {{ ahu1: {{ unit: 1, points: {{
                  supply_temp: {{ table: "input", addr: 1, dtype: "i16", scale: 0.1, poll_s: 0.05 }},
                  fan: {{ table: "coil", addr: 3, dtype: "binary", writable: true, poll_s: 0.05 }},
                }} }} }},
            }} }} }} }} }},"#,
            addr.port()
        ),
    )
    .await;
    let c = env.client().await;
    let state = format!("wy/{SITE}/sys/links/plc1/state");
    eventually("plc1 connected", 15, || async {
        (last_val(&c, &state).await == Some(Value::UInt(2))).then_some(())
    })
    .await;
    let node = format!("wy/{SITE}/downstream/plc1/c1/ahu1/supply_temp");
    let v = eventually("value from the process", 15, || async {
        last_val(&c, &node).await
    })
    .await;
    assert_eq!(v, Value::Float(21.5));
    // a write goes through the router into the process and the device
    c.set(&format!("wy/{SITE}/downstream/plc1/c1/ahu1/fan"), true)
        .await
        .unwrap();
    assert!(dev.lock().unwrap().coils[3]);
    env.stop().await;
}

/// Wiki iteration 2, criteria 2 and 3: an unknown CA-signed certificate is
/// quarantined, its attempts show in `acl_denied_total`; approve lets it in.
#[tokio::test(flavor = "multi_thread")]
async fn unknown_cert_quarantine_and_acl_denied() {
    let env = Env::start("quarantine", MOCK).await;
    let c = env.client().await;
    let mcu = env.tls_session("mcu-7").await;
    let qnode = format!("wy/{SITE}/sys/quarantine/mcu-7");
    eventually("quarantine entry", 5, || async {
        c.meta(&qnode).await.ok()
    })
    .await;

    // the unknown session cannot publish into downstream/**
    let key = format!("wy/{SITE}/downstream/mcu-7/t/~val");
    mcu.put(&key, sample(1.0)).await.unwrap();
    let total = format!("wy/{SITE}/sys/acl_denied");
    eventually("acl_denied_total > 0", 5, || async {
        match last_val(&c, &total).await {
            Some(Value::UInt(n)) if n > 0 => Some(()),
            _ => None,
        }
    })
    .await;
    assert!(last_val(&c, &format!("wy/{SITE}/downstream/mcu-7/t"))
        .await
        .is_none());

    // approve → ACL rebuilt → the same certificate may publish its branch
    let reply = c
        .invoke_one(&qnode, "approve", Value::Map(Default::default()))
        .await
        .unwrap();
    assert!(matches!(reply, Some(Value::Map(m)) if m.contains_key("token")));
    eventually("approved link may publish", 15, || async {
        let c2 = WyrmClient::new(env.try_session().await?);
        mcu.put(&key, sample(2.0)).await.ok()?;
        tokio::time::sleep(Duration::from_millis(100)).await;
        (last_val(&c2, &format!("wy/{SITE}/downstream/mcu-7/t")).await == Some(Value::Float(2.0)))
            .then_some(())
    })
    .await;
    let audit = env.ctl.audit_tail(50);
    for op in ["quarantine", "acl_denied", "approve"] {
        assert!(audit.iter().any(|r| r.op.name() == op), "audit has {op}");
    }
    env.stop().await;
}

/// DSA-style `sys` values (broker info, traffic rates) and
/// the two options that decide what happens to an unknown certificate.
#[tokio::test(flavor = "multi_thread")]
async fn sys_values_and_admission_options() {
    let env = Env::start("sysvals", MOCK).await;
    let c = env.client().await;
    let sys = format!("wy/{SITE}/sys");
    let text = |v: Option<Value>| match v {
        Some(Value::Str(s)) => s,
        other => panic!("not a string: {other:?}"),
    };
    assert!(!text(last_val(&c, &format!("{sys}/version")).await).is_empty());
    assert!(text(last_val(&c, &format!("{sys}/zenoh_version")).await).starts_with("v1."));
    let started = text(last_val(&c, &format!("{sys}/start_time")).await);
    assert!(started.len() == 20 && started.ends_with('Z'), "{started}");
    assert_eq!(
        text(last_val(&c, &format!("{sys}/distribution")).await),
        "rust (prod)"
    );
    // A node's name is its key: no display names in sys (actions and their
    // parameters keep theirs; a link keeps the name given at Authorize).
    let mut todo = vec![sys.clone()];
    let mut walked = 0;
    let links = format!("{sys}/links/");
    while let Some(key) = todo.pop() {
        let meta = c.meta(&key).await.unwrap();
        let link = key.strip_prefix(&links).is_some_and(|id| !id.contains('/'));
        if !link {
            assert_eq!(meta.attr_value("display"), None, "{key}");
        }
        assert_eq!(key, key.to_lowercase());
        for name in meta.children.unwrap_or_default() {
            todo.push(format!("{key}/{name}"));
        }
        walked += 1;
    }
    assert!(walked > 40, "{walked} nodes");
    // sys itself carries the protocol version; no broker or metrics nodes,
    // but the broker's liveliness token is there
    let root = c.meta(&sys).await.unwrap();
    assert_eq!(
        root.attr_value("proto"),
        Some(&Value::UInt(wyrm_core::PROTO_VERSION.into()))
    );
    for gone in ["broker", "metrics", "downstream"] {
        assert!(c.meta(&format!("{sys}/{gone}")).await.is_err(), "{gone}");
    }
    let token = c
        .session()
        .liveliness()
        .get(format!("{sys}/broker"))
        .await
        .unwrap()
        .recv_async()
        .await;
    assert!(token.is_ok(), "broker liveliness token");
    eventually("status values", 5, || async {
        for key in [
            "uptime",
            "links_total",
            "links_connected",
            "sessions",
            "cpu",
            "memory",
            "disk_free",
            "data_size",
            "audit_records",
        ] {
            last_val(&c, &format!("{sys}/{key}")).await?;
        }
        Some(())
    })
    .await;
    assert_eq!(
        last_val(&c, &format!("{sys}/links_total")).await,
        Some(Value::UInt(1))
    );
    eventually("traffic rates", 5, || async {
        match last_val(&c, &format!("{sys}/data_in_per_second")).await {
            Some(Value::Float(r)) if r > 0.0 => Some(()),
            _ => None,
        }
    })
    .await;

    // Quarantine off: an unknown certificate is ignored.
    let quarantine = format!("{sys}/enable_quarantine");
    assert_eq!(last_val(&c, &quarantine).await, Some(Value::Bool(true)));
    c.set(&quarantine, false).await.unwrap();
    assert_eq!(last_val(&c, &quarantine).await, Some(Value::Bool(false)));
    let ghost = env.tls_session("ghost-1").await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(c.meta(&format!("{sys}/quarantine/ghost-1")).await.is_err());
    // closed first: once allow-all is on, its reconnect would be admitted
    ghost.close().await.unwrap();

    // Allow all links: the next unknown certificate becomes an external link.
    let allow = format!("{sys}/allow_all_links");
    assert_eq!(last_val(&c, &allow).await, Some(Value::Bool(false)));
    c.set(&allow, true).await.unwrap();
    let dev = env.tls_session("dev-1").await;
    let key = format!("wy/{SITE}/downstream/dev-1/t/~val");
    eventually("auto-installed link may publish", 15, || async {
        let c2 = WyrmClient::new(env.try_session().await?);
        dev.put(&key, sample(3.0)).await.ok()?;
        tokio::time::sleep(Duration::from_millis(100)).await;
        (last_val(&c2, &format!("wy/{SITE}/downstream/dev-1/t")).await == Some(Value::Float(3.0)))
            .then_some(())
    })
    .await;
    let reg = env.ctl.registry();
    assert!(reg.links.contains_key("dev-1"));
    assert!(
        !reg.links.contains_key("ghost-1"),
        "seen while quarantine was off"
    );
    assert!(reg.options.allow_all_links && !reg.options.enable_quarantine);
    let audit = env.ctl.audit_tail(50);
    for op in ["set_option", "auto_install"] {
        assert!(audit.iter().any(|r| r.op.name() == op), "audit has {op}");
    }

    // Clear Conns forgets the external link once it is gone (DSA clearConns).
    dev.close().await.unwrap();
    let cleared = eventually("clear conns removes dev-1", 15, || async {
        let c2 = env.try_session().await?;
        let key = ed25519_dalek::SigningKey::from_bytes(&SEED);
        let c2 = WyrmClient::new(c2)
            .with_tokens(Arc::new(SigningTokens::new(key, SITE)))
            .with_timeout(Duration::from_secs(3));
        match c2
            .invoke_one(&sys, "clear_conns", Value::Map(Default::default()))
            .await
        {
            Ok(Some(v)) => Some(v),
            _ => None,
        }
    })
    .await;
    assert_eq!(cleared, Value::Array(vec![Value::from("dev-1")]));
    let reg = env.ctl.registry();
    assert!(!reg.links.contains_key("dev-1") && reg.retired.contains("dev-1"));
    assert!(reg.links.contains_key("mock"), "embedded links stay");
    env.stop().await;
}

/// DSA Authorize / Deauthorize on `sys/quarantine` (owner decisions
/// 2026-10-22): `dsid` lists the quarantined CNs, `name` is the display
/// name, `group` gives a gateway role write on the link; Deauthorize puts
/// the link back into quarantine (not retired), and allow-all does not
/// re-admit it.
#[tokio::test(flavor = "multi_thread")]
async fn authorize_and_deauthorize() {
    let gw_port = free_port();
    let env_lock = GATEWAY_ENV.lock().await;
    let env = Env::start(
        "authz",
        &format!(r#"{MOCK} gateway: {{ listen: "127.0.0.1:{gw_port}", admin_user: "nobody" }},"#),
    )
    .await;
    drop(env_lock);
    let gw = env.gateway.clone().expect("gateway");
    gw.add_user("boss", "boss-password-1", vec!["admin".into()])
        .unwrap();
    let c = env.client().await;
    let q = format!("wy/{SITE}/sys/quarantine");
    let _dev = env.tls_session("dev-7").await;
    let meta = eventually("dev-7 in the Authorize list", 5, || async {
        let m = c.meta(&q).await.ok()?;
        let a = m.actions.as_ref()?.get("authorize")?.clone();
        let cns = a.params.get("dsid")?.enum_values.clone()?;
        cns.contains(&"dev-7".to_owned()).then_some(a)
    })
    .await;
    let groups = meta.params["group"].enum_values.clone().unwrap();
    assert!(groups.contains(&"operator".to_owned()) && groups[0] == "-");
    // a first wait is not held (#165)
    let entry = eventually("dev-7 has its entry", 5, || async {
        c.meta(&format!("{q}/dev-7")).await.ok()
    })
    .await;
    assert_eq!(entry.attr_value("held"), Some(&Value::Bool(false)));

    let args = |pairs: &[(&str, &str)]| {
        Value::Map(
            pairs
                .iter()
                .map(|(k, v)| (k.to_string(), Value::from(*v)))
                .collect(),
        )
    };
    let reply = c
        .invoke_one(
            &q,
            "authorize",
            args(&[("dsid", "dev-7"), ("name", "Pump 7"), ("group", "viewer")]),
        )
        .await
        .unwrap();
    assert!(
        matches!(&reply, Some(Value::Map(m)) if m.contains_key("token") && !m.contains_key("warning")),
        "{reply:?}"
    );
    let def = env.ctl.registry().links["dev-7"].clone();
    assert_eq!(def.display.as_deref(), Some("Pump 7"));
    assert!(gw.role_table().get("viewer").unwrap().contains(&(
        "wy/{site}/downstream/dev-7/**".to_string(),
        wyrm_core::Perm::Write
    )));

    // a restrictive grant made by hand (operator: list only on this link)
    gw.set_grant(
        "operator",
        "wy/{site}/downstream/dev-7/**",
        wyrm_core::Perm::List,
    )
    .unwrap();

    // Deauthorize (after the ACL rebuild): back to quarantine, not retired
    eventually("deauthorize", 15, || async {
        let c = env.client().await;
        c.invoke_one(&q, "deauthorize", args(&[("link", "dev-7")]))
            .await
            .ok()
    })
    .await;
    let reg = env.ctl.registry();
    assert!(!reg.links.contains_key("dev-7") && !reg.retired.contains("dev-7"));
    assert!(
        !gw.role_table()
            .get("viewer")
            .unwrap()
            .iter()
            .any(|(k, _)| k.contains("dev-7")),
        "the widening group grant goes with the link"
    );
    assert!(
        gw.role_table().get("operator").unwrap().contains(&(
            "wy/{site}/downstream/dev-7/**".to_string(),
            wyrm_core::Perm::List
        )),
        "a restrictive grant made by hand stays"
    );
    assert!(reg.quarantine.contains_key("dev-7") && reg.held.contains("dev-7"));
    // its entry says so: Studio shows it as Deauthorized (#165)
    eventually("dev-7 held in its entry", 15, || async {
        let c = env.client().await;
        let m = c.meta(&format!("{q}/dev-7")).await.ok()?;
        (m.attr_value("held") == Some(&Value::Bool(true))).then_some(())
    })
    .await;

    // allow-all does not re-admit a deauthorized CN
    eventually("allow all on", 15, || async {
        let c = env.client().await;
        c.set(&format!("wy/{SITE}/sys/allow_all_links"), true)
            .await
            .ok()
    })
    .await;
    let _again = env.tls_session("dev-7").await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(!env.ctl.registry().links.contains_key("dev-7"));
    assert!(env
        .ctl
        .audit_tail(50)
        .iter()
        .any(|r| r.op.name() == "deauthorize"));
    env.stop().await;
}

/// Logs in sys (owner request 2026-10-22): the broker's ring and level, an
/// embedded link's lines by its span and its own level, a process link's
/// output and its RUST_LOG (applied by a restart).
#[tokio::test(flavor = "multi_thread")]
async fn logs_and_log_levels() {
    let lc = wyrm_admin::logs::install_quiet();
    let env = Env::start(
        "logs",
        r#"links: {
            logmock: { driver: "mock", params: { points: 2, rate_hz: 1, depth: 1, fanout: 1 } },
            pm: { driver: "mock", mode: "process", params: { points: 2, rate_hz: 1, depth: 1, fanout: 1 } },
        },"#,
    )
    .await;
    // The broker at debug makes every test in this process log more: give
    // its own requests room.
    let c = env.client().await.with_timeout(Duration::from_secs(10));
    let sys = format!("wy/{SITE}/sys");
    let args = |pairs: Vec<(&str, Value)>| {
        Value::Map(pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
    };
    let rows = |v: Option<Value>| -> Vec<BTreeMap<String, Value>> {
        match v {
            Some(Value::Array(a)) => a
                .into_iter()
                .filter_map(|r| match r {
                    Value::Map(m) => Some(m),
                    _ => None,
                })
                .collect(),
            other => panic!("rows: {other:?}"),
        }
    };
    let text = |m: &BTreeMap<String, Value>, k: &str| match m.get(k) {
        Some(Value::Str(s)) => s.clone(),
        _ => String::new(),
    };

    // the broker: level debug, saved; its log has the admin's lines
    c.set(&format!("{sys}/log_level"), Value::UInt(3))
        .await
        .unwrap();
    assert_eq!(lc.level().name(), "debug");
    assert_eq!(
        env.ctl.registry().log_level.map(|l| l.name()),
        Some("debug")
    );
    let all = rows(
        c.invoke_one(&sys, "get_log", args(vec![("lines", Value::UInt(2000))]))
            .await
            .unwrap(),
    );
    assert!(
        all.iter()
            .any(|r| text(r, "message").contains("admin attached")),
        "{all:?}"
    );
    assert!(all
        .iter()
        .all(|r| !text(r, "time").is_empty() && !text(r, "level").is_empty()));
    let warns = rows(
        c.invoke_one(&sys, "get_log", args(vec![("level", Value::from("warn"))]))
            .await
            .unwrap(),
    );
    assert!(warns
        .iter()
        .all(|r| ["warn", "error"].contains(&text(r, "level").as_str())));

    // an embedded link: back to info for the broker, debug for `logmock` alone;
    // a refused token (debug, inside the link's span) shows under its id. Link
    // levels are process-wide and keyed by link id, and every broker start in
    // this process sets the levels of its own embedded links: an id no other
    // test uses keeps this one from being reset by another test's `mock`.
    c.set(&format!("{sys}/log_level"), Value::UInt(2))
        .await
        .unwrap();
    // choices: default, error, warn, info, debug, trace (an enum takes its index)
    c.set(&format!("{sys}/links/logmock/log_level"), Value::UInt(4))
        .await
        .unwrap();
    assert_eq!(
        env.ctl.registry().links["logmock"]
            .log_level
            .map(|l| l.name()),
        Some("debug")
    );
    let stranger = WyrmClient::new(env.session().await)
        .with_tokens(Arc::new(SigningTokens::new(
            ed25519_dalek::SigningKey::from_bytes(&[7; 32]),
            SITE,
        )))
        .with_timeout(Duration::from_secs(3));
    // The log ring is shared by the whole test process and keeps the last
    // lines only: refuse one set per try, so the line is fresh when it is read.
    let mine = eventually("the link's debug line", 10, || async {
        let _ = stranger
            .set(&format!("wy/{SITE}/downstream/logmock/g0/p0"), 1.0)
            .await;
        let r = rows(
            c.invoke_one(&format!("{sys}/links/logmock"), "get_log", args(vec![]))
                .await
                .ok()?,
        );
        r.iter()
            .any(|r| text(r, "message").contains("ptok rejected"))
            .then_some(r)
    })
    .await;
    assert!(mine.iter().all(|r| text(r, "link") == "logmock"));

    // a process link: its output, and RUST_LOG from its level
    eventually("process output", 15, || async {
        let r = rows(
            c.invoke_one(&format!("{sys}/links/pm"), "get_log", args(vec![]))
                .await
                .ok()?,
        );
        r.iter()
            .any(|r| text(r, "message").contains("link process up"))
            .then_some(())
    })
    .await;
    c.set(&format!("{sys}/links/pm/log_level"), Value::UInt(2))
        .await
        .unwrap();
    assert_eq!(
        env.ctl.registry().links["pm"].log_level.map(|l| l.name()),
        Some("warn")
    );
    assert!(env
        .ctl
        .audit_tail(50)
        .iter()
        .any(|r| r.op.name() == "log_level" && r.key == "pm"));
    env.stop().await;
}

/// `hello` is reachable only by the link's own certificate.
#[tokio::test(flavor = "multi_thread")]
async fn hello_is_bound_to_the_cn() {
    use wyrm_core::status::StatusCode::Known;
    use wyrm_core::Status;
    let env = Env::start(
        "hello",
        r#"links: { a: { driver: "x", mode: "external" }, b: { driver: "x", mode: "external" } },"#,
    )
    .await;
    let dir = env.ctl.config().data_dir.join("links");
    let tok_a = std::fs::read_to_string(dir.join("a/token")).unwrap();
    let sb = env.tls_session("b").await;
    assert_eq!(
        hello(&sb, "a", &tok_a).await,
        None,
        "b cannot reach a's hello"
    );
    let sa = env.tls_session("a").await;
    assert_eq!(hello(&sa, "a", &tok_a).await, Some(Known(Status::Ok)));
    assert_eq!(
        hello(&sa, "a", "wrong").await,
        Some(Known(Status::PermissionDenied))
    );
    env.stop().await;
}

#[test]
fn upstream_downsampling_has_one_rule_per_link() {
    use wyrmd::upstream_downsampling as ds;
    assert!(ds("edge", &[], 5.0).is_none());
    let d = ds("edge", &["a".into(), "ab".into()], 5.0).unwrap();
    let keys: Vec<&str> = d[0]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["key_expr"].as_str().unwrap())
        .collect();
    // No overlap: `a` does not cover `ab`.
    assert_eq!(
        keys,
        [
            "wy/edge/downstream/a/**/~val",
            "wy/edge/downstream/ab/**/~val"
        ]
    );
    assert_eq!(d[0]["link_protocols"], serde_json::json!(["quic"]));
}

#[test]
fn plaintext_off_loopback_is_refused() {
    use wyrmd::plaintext_off_loopback as off;
    assert!(!off("tcp/127.0.0.1:7447"));
    assert!(!off("tcp/[::1]:7447"));
    assert!(!off("tcp/localhost:7447"));
    assert!(!off("tls/0.0.0.0:7447"));
    assert!(!off("unixsock-stream//tmp/wyrm.sock"));
    assert!(off("tcp/0.0.0.0:7447"));
    assert!(off("tcp/192.168.1.10:7447#iface=eth0"));
    assert!(off("udp/[fe80::1]:7447"));

    let cfg = Config::from_json5(r#"{ site: "x" }"#).unwrap();
    assert_eq!(cfg.listen, ["tcp/127.0.0.1:7447"]);
    let e = Config::from_json5(r#"{ site: "x", listen: ["tcp/0.0.0.0:7447"] }"#).unwrap_err();
    assert!(e.to_string().contains("plaintext"), "{e}");
    assert!(Config::from_json5(r#"{ site: "x", connect: ["tcp/10.0.0.2:7447"] }"#).is_err());
    assert!(Config::from_json5(
        r#"{ site: "x", listen: ["tcp/0.0.0.0:7447"], insecure_plaintext: true }"#
    )
    .is_ok());
    assert!(Config::from_json5(r#"{ site: "x", rest: "0.0.0.0:8000" }"#).is_err());
    // REST bypasses the ACL: refused in prod even on loopback
    let e = Config::from_json5(r#"{ site: "x", rest: "127.0.0.1:8000" }"#).unwrap_err();
    assert!(e.to_string().contains("bypasses the ACL"), "{e}");
    assert!(Config::from_json5(r#"{ site: "x", profile: "dev", rest: "127.0.0.1:8000" }"#).is_ok());
    assert!(
        Config::from_json5(r#"{ site: "x", links: { a: { driver: "mock", bogus: 1 } } }"#).is_err()
    );
}

#[test]
fn example_config_parses() {
    let text = include_str!("../../../examples/wyrmd.json5");
    let cfg = Config::from_json5(text).unwrap();
    assert!(cfg.links.contains_key("plc1"));
}

/// The `tls/` listener needs a client certificate from our own CA: a client
/// without one, or with one from a foreign CA, does not get a session.
#[tokio::test(flavor = "multi_thread")]
async fn tls_listener_refuses_missing_and_foreign_certificates() {
    let env = Env::start("tlsneg", MOCK).await;
    let foreign_dir = temp_dir("foreign-ca");
    let foreign = wyrm_admin::secret::Pki::open_or_create(&foreign_dir).unwrap();
    let foreign_cert = foreign
        .issue("plc1", &[], false, &foreign_dir, "plc1")
        .unwrap();
    let open = |cert: Option<&wyrm_admin::secret::CertFiles>| {
        let mut zc = zenoh::Config::default();
        zc.insert_json5("mode", r#""client""#).unwrap();
        zc.insert_json5(
            "connect/endpoints",
            &format!(r#"["tls/127.0.0.1:{}"]"#, env.tls),
        )
        .unwrap();
        zc.insert_json5("scouting/multicast/enabled", "false")
            .unwrap();
        zc.insert_json5("connect/timeout_ms", "2000").unwrap();
        let mut tls = serde_json::json!({ "root_ca_certificate": env.ctl.ca_path() });
        if let Some(c) = cert {
            tls["connect_certificate"] = serde_json::json!(c.cert);
            tls["connect_private_key"] = serde_json::json!(c.key);
            tls["enable_mtls"] = serde_json::json!(true);
        }
        zc.insert_json5("transport/link/tls", &tls.to_string())
            .unwrap();
        zenoh::open(zc)
    };
    assert!(open(None).await.is_err(), "no client certificate");
    assert!(open(Some(&foreign_cert)).await.is_err(), "foreign CA");
    // control: a certificate from our CA connects
    let ours = env.ctl.link_cert("plc1").unwrap();
    let s = open(Some(&ours)).await.expect("own CA");
    s.close().await.unwrap();
    env.stop().await;
}

/// Profiles (spec 01/02): the admin stores and serves `pub/<name>/~meta`;
/// built-ins are fixed; `expand` folds `extends` in; links read profiles
/// through the ACL but cannot write them.
#[tokio::test(flavor = "multi_thread")]
async fn profiles_stored_served_and_inherited() {
    use wyrm_core::meta::{TextOrCode, TypeCode};
    use wyrm_core::profile::ProfileDef;
    let env = Env::start(
        "profiles",
        r#"links: { ext: { driver: "x", mode: "external" } },"#,
    )
    .await;
    let c = env.client().await;
    let sys = format!("wy/{SITE}/sys/profiles");
    let put = |name: &str, p: &ProfileDef| {
        let mut a = BTreeMap::new();
        a.insert("name".to_owned(), Value::from(name));
        a.insert(
            "profile".to_owned(),
            Value::Bytes(wyrm_core::codec::to_vec(p).unwrap()),
        );
        c.invoke_one(&sys, "put", Value::Map(a))
    };
    let temp = ProfileDef {
        meta: wyrm_core::NodeMeta {
            unit: Some(TextOrCode::Text("°C".into())),
            ..Default::default()
        },
        extends: Some("wy:number".into()),
    };
    put("acme:temp", &temp).await.unwrap();
    // built-ins are fixed; unknown parents and bad names are refused
    assert!(put("wy:number", &temp).await.is_err());
    let orphan = ProfileDef {
        extends: Some("acme:nothing".into()),
        ..temp.clone()
    };
    assert!(put("acme:orphan", &orphan).await.is_err());
    assert!(put("nocolon", &temp).await.is_err());

    assert_eq!(c.profile(SITE, "acme:temp", false).await.unwrap(), temp);
    let e = c.profile(SITE, "acme:temp", true).await.unwrap();
    assert_eq!(e.meta.ty, Some(TypeCode::Number), "from wy:number");
    assert_eq!(e.extends, None);
    assert!(c.profile(SITE, "acme:missing", false).await.is_err());
    // wildcard: built-ins and stored ones
    let r = c
        .session()
        .get(format!("wy/{SITE}/pub/*/~meta"))
        .await
        .unwrap();
    let mut n = 0;
    while let Ok(rep) = r.recv_async().await {
        if rep.result().is_ok() {
            n += 1;
        }
    }
    assert_eq!(n, 11, "10 built-ins + acme:temp");

    // a link reads profiles through the ACL, but cannot put into pub/**
    let s = env.tls_session("ext").await;
    let got = s
        .get(format!("wy/{SITE}/pub/acme:temp/~meta"))
        .await
        .unwrap()
        .recv_async()
        .await
        .ok()
        .and_then(|r| r.result().ok().map(|s| s.payload().to_bytes().to_vec()));
    assert_eq!(
        got.map(|b| wyrm_core::codec::from_slice::<ProfileDef>(&b).unwrap()),
        Some(temp.clone())
    );
    let sub = c
        .session()
        .declare_subscriber(format!("wy/{SITE}/pub/**"))
        .await
        .unwrap();
    s.put(format!("wy/{SITE}/pub/acme:temp/~meta"), vec![0u8])
        .await
        .unwrap();
    assert!(
        tokio::time::timeout(Duration::from_millis(500), sub.recv_async())
            .await
            .is_err(),
        "the ACL drops a link's put into pub/**"
    );

    let mut a = BTreeMap::new();
    a.insert("name".to_owned(), Value::from("acme:temp"));
    c.invoke_one(&sys, "remove", Value::Map(a)).await.unwrap();
    assert!(c.profile(SITE, "acme:temp", false).await.is_err());
    env.stop().await;
}

/// A supervised link process exits when its broker process is gone
/// (`WYRM_PARENT_PID`), so a crashed wyrmd leaves no orphan links.
#[tokio::test(flavor = "multi_thread")]
async fn link_process_exits_without_its_parent() {
    let env = Env::start(
        "orphan",
        r#"links: { pp: { driver: "mock", mode: "external" } },"#,
    )
    .await;
    let token = env.ctl.config().data_dir.join("links/pp/token");
    let spawn = |parent: u32| {
        std::process::Command::new(env!("CARGO_BIN_EXE_wyrmd"))
            .args(["link", "mock"])
            .env("WYRM_SITE", SITE)
            .env("WYRM_LINK_ID", "pp")
            .env("WYRM_ENDPOINT", format!("tcp/127.0.0.1:{}", env.port))
            .env("WYRM_TOKEN_FILE", &token)
            .env("WYRM_PARENT_PID", parent.to_string())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap()
    };
    // our own pid is its parent: it keeps running
    let mut alive = spawn(std::process::id());
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(
        alive.try_wait().unwrap().is_none(),
        "runs while the parent lives"
    );
    let _ = alive.kill();
    let _ = alive.wait();
    // a parent pid that is not its parent: it exits on its own
    let mut orphan = spawn(1);
    let mut exited = false;
    for _ in 0..50 {
        if orphan.try_wait().unwrap().is_some() {
            exited = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    if !exited {
        let _ = orphan.kill();
    }
    assert!(exited, "exits when its parent is gone");
    env.stop().await;
}

/// T11: with `state_anchor_dir` the control-plane WALs keep their head on
/// another medium; a WAL that is shorter than its anchor is refused.
#[test]
fn state_anchor_refuses_a_cut_wal() {
    let dir = temp_dir("anchor");
    let anchors = temp_dir("anchor-heads");
    let cfg = |anchor: &std::path::Path| {
        Config::from_json5(&format!(
            r#"{{ site: "{SITE}", data_dir: "{}", listen: ["tcp/127.0.0.1:{}"],
                 state_anchor_dir: "{}", {MOCK} }}"#,
            dir.display(),
            free_port(),
            anchor.display()
        ))
    };
    // an anchor inside data_dir protects nothing
    assert!(cfg(&dir.join("heads")).is_err());
    let exe: PathBuf = env!("CARGO_BIN_EXE_wyrmd").into();
    // the directory is the operator's (another medium): not created for them
    assert!(open_daemon(cfg(&anchors).unwrap(), exe.clone()).is_err());
    std::fs::create_dir_all(&anchors).unwrap();
    drop(open_daemon(cfg(&anchors).unwrap(), exe.clone()).unwrap());
    drop(open_daemon(cfg(&anchors).unwrap(), exe.clone()).unwrap());
    // the anchor says the registry WAL was longer than it is now
    std::fs::write(
        anchors.join("state.head"),
        format!("999 {}\n", "00".repeat(32)),
    )
    .unwrap();
    let e = open_daemon(cfg(&anchors).unwrap(), exe.clone())
        .err()
        .expect("refused");
    assert!(e.to_string().contains("anchor"), "{e}");
    // a deleted anchor is refused too, until `wyrmd init-anchors`
    std::fs::remove_file(anchors.join("state.head")).unwrap();
    assert!(open_daemon(cfg(&anchors).unwrap(), exe.clone()).is_err());
    let mut init = cfg(&anchors).unwrap();
    init.init_anchors = true;
    drop(open_daemon(init, exe.clone()).unwrap());
    drop(open_daemon(cfg(&anchors).unwrap(), exe).unwrap());
}

/// T11 / runtime edits: a runtime-installed link's params can be updated
/// (validated, linted, restarted), listed and rolled back; config links are
/// edited in wyrmd.json5.
#[tokio::test(flavor = "multi_thread")]
async fn link_params_update_history_rollback() {
    let env = Env::start("linkhist", MOCK).await;
    let c = env.client().await;
    let links = format!("wy/{SITE}/sys/links");
    let m = |kv: &[(&str, Value)]| {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    };
    let mock = |points: u64| {
        m(&[
            ("points", Value::UInt(points)),
            ("rate_hz", Value::Float(1.0)),
            ("depth", Value::UInt(0)),
            ("fanout", Value::UInt(1)),
        ])
    };
    let install = m(&[
        ("id", Value::from("m2")),
        ("driver", Value::from("mock")),
        ("params", mock(2)),
    ]);
    c.invoke_one(&links, "install", install).await.unwrap();
    let node = format!("{links}/m2");
    let count = |n: usize| {
        let c = &c;
        async move {
            eventually("children", 10, || async {
                let ch = c.children(&format!("wy/{SITE}/downstream/m2")).await.ok()?;
                (ch.len() == n).then_some(())
            })
            .await
        }
    };
    count(2).await;
    let rev = c
        .invoke_one(&node, "update", m(&[("params", mock(3))]))
        .await
        .unwrap();
    assert_eq!(rev, Some(Value::UInt(2)));
    count(3).await;
    // secret-like params are refused, nothing changes
    let bad = m(&[("params", m(&[("password", Value::from("x"))]))]);
    assert!(c.invoke_one(&node, "update", bad).await.is_err());
    let Some(Value::Array(h)) = c.invoke_one(&node, "history", m(&[])).await.unwrap() else {
        panic!("history")
    };
    assert_eq!(h.len(), 2, "rev 1 and current rev 2");
    // `rev` is a whole number: 1.7 was read as 1, -1 as 0, 5e9 as u32::MAX
    for bad in [1.7, -1.0, 5e9] {
        assert!(
            c.invoke_one(&node, "rollback", m(&[("rev", Value::Float(bad))]))
                .await
                .is_err(),
            "rev {bad}"
        );
    }
    let rev = c
        .invoke_one(&node, "rollback", m(&[("rev", Value::UInt(1))]))
        .await
        .unwrap();
    assert_eq!(rev, Some(Value::UInt(3)));
    count(2).await;
    // new params do not start a link an operator stopped; `start` runs it with them
    c.invoke_one(&node, "stop", m(&[])).await.unwrap();
    let edit = m(&[("params", mock(4))]);
    c.invoke_one(&node, "update", edit).await.unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;
    let state = last_val(&c, &format!("{node}/state")).await;
    assert_eq!(state, Some(Value::UInt(link_state("stopped"))));
    c.invoke_one(&node, "start", m(&[])).await.unwrap();
    count(4).await;
    // a link from wyrmd.json5 is edited there
    assert!(c
        .invoke_one(
            &format!("{links}/mock"),
            "update",
            m(&[("params", mock(1))])
        )
        .await
        .is_err());
    env.stop().await;
}

/// `wyrmd verify`: every store checks out after a normal run; one flipped
/// byte in the audit WAL is reported (T11, P29).
#[test]
fn verify_state_finds_a_tampered_wal() {
    let dir = temp_dir("verify");
    let cfg = || {
        Config::from_json5(&format!(
            r#"{{ site: "{SITE}", data_dir: "{}", listen: ["tcp/127.0.0.1:{}"], {MOCK} }}"#,
            dir.display(),
            free_port()
        ))
        .unwrap()
    };
    drop(open_daemon(cfg(), env!("CARGO_BIN_EXE_wyrmd").into()).unwrap());
    let checks = wyrmd::verify_state(&cfg());
    assert!(checks.iter().any(|c| c.name == "registry"));
    assert!(checks.iter().all(|c| c.ok()), "clean stores");
    // flip one byte of the first audit WAL record's payload
    let wal = std::fs::read_dir(dir.join("audit"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|x| x == "wyw"))
        .unwrap();
    let mut b = std::fs::read(&wal).unwrap();
    if b.len() > 50 {
        b[45] ^= 1;
        std::fs::write(&wal, b).unwrap();
        let checks = wyrmd::verify_state(&cfg());
        let audit = checks.iter().find(|c| c.name == "audit").unwrap();
        assert!(!audit.ok(), "tampering found");
    }
}

/// The subscriber gate of a process link: the `~val` storage subscribes to
/// `wy/**/~val`, which the link ACL (`wy/S/downstream/L/**`) does not pass on, so
/// with `poll_unsubscribed: false` the link polls only while a real
/// subscriber (one point, or a pattern under the link's own
/// `downstream/<link>/**`) exists. A wider pattern such as `downstream/**`
/// is not passed on either, like the storage's; the test once passed with it
/// only because a dropped client stream kept its subscriber declared (fixed
/// with the client's FIFO handlers, 2026-11-09). Embedded
/// links share the router with the storage, so for them the gate is
/// always open (the default is to poll all the time anyway).
#[tokio::test(flavor = "multi_thread")]
async fn process_link_polls_only_while_subscribed() {
    let (addr, dev, _task) = wyrm_link_modbus::sim::spawn("127.0.0.1:0").await.unwrap();
    let env = Env::start(
        "gate",
        &format!(
            r#"links: {{ plc1: {{ driver: "modbus", mode: "process", params: {{ poll_unsubscribed: false, connections: {{ c1: {{
                host: "127.0.0.1", port: {},
                devices: {{ ahu1: {{ unit: 1, points: {{
                  supply_temp: {{ table: "input", addr: 1, dtype: "i16", scale: 0.1, poll_s: 0.05 }},
                }} }} }},
            }} }} }} }} }},"#,
            addr.port()
        ),
    )
    .await;
    let c = env.client().await;
    let state = format!("wy/{SITE}/sys/links/plc1/state");
    eventually("plc1 connected", 15, || async {
        (last_val(&c, &state).await == Some(Value::UInt(2))).then_some(())
    })
    .await;
    let reqs = || dev.lock().unwrap().requests;
    tokio::time::sleep(Duration::from_secs(2)).await;
    let r0 = reqs();
    tokio::time::sleep(Duration::from_secs(1)).await;
    let idle = reqs() - r0;
    let node = format!("wy/{SITE}/downstream/plc1/c1/ahu1/supply_temp");
    let _s = c.subscribe(&node).await.unwrap();
    tokio::time::sleep(Duration::from_secs(2)).await;
    let r1 = reqs();
    tokio::time::sleep(Duration::from_secs(1)).await;
    let exact = reqs() - r1;
    let pat = format!("wy/{SITE}/downstream/plc1/**");
    drop(_s);
    let _p = c.subscribe(&pat).await.unwrap();
    tokio::time::sleep(Duration::from_secs(2)).await;
    let r2 = reqs();
    tokio::time::sleep(Duration::from_secs(1)).await;
    let pattern = reqs() - r2;
    // a dropped stream undeclares its subscriber at once
    drop(_p);
    tokio::time::sleep(Duration::from_secs(2)).await;
    let r3 = reqs();
    tokio::time::sleep(Duration::from_secs(1)).await;
    let after = reqs() - r3;
    assert_eq!(idle, 0, "no subscriber, no polling");
    assert_eq!(after, 0, "the stream is dropped, no polling");
    assert!(exact >= 5, "one point subscribed: {exact} requests/s");
    assert!(
        pattern >= 5,
        "downstream/plc1/** subscribed: {pattern} requests/s"
    );
    env.stop().await;
}

/// Principle 3: a framework link keeps its runtime edits (and the secrets
/// in them) in its own `data_dir`, sealed with the store key the admin
/// hands it; a broker restart brings them back.
#[tokio::test(flavor = "multi_thread")]
async fn process_link_keeps_runtime_edits() {
    let dir = temp_dir("keep-edits");
    let links =
        r#"links: { dev1: { driver: "mockdev", mode: "process", params: { connections: {} } } },"#;
    let env = Env::start_in(&dir, links).await;
    let c = env.client().await;
    let root = format!("wy/{SITE}/downstream/dev1");
    eventually("dev1 up", 15, || async { c.meta(&root).await.ok() }).await;
    let args = Value::Map(BTreeMap::from([
        ("name".to_owned(), Value::from("c2")),
        ("need_token".to_owned(), Value::Bool(true)),
        ("token".to_owned(), Value::from("pw-123456")),
    ]));
    c.invoke_one(&root, "add_connection", args).await.unwrap();
    env.stop().await;
    let sealed = std::fs::read(dir.join("links/dev1/data/framework.tree")).unwrap();
    assert!(!sealed.windows(9).any(|w| w == b"pw-123456"));

    let env = Env::start_in(&dir, links).await;
    let c = env.client().await;
    let status = format!("{root}/c2/status");
    eventually("c2 back and connected", 15, || async {
        match last_val(&c, &status).await {
            // `status` is an enum leaf; 2 = Connected
            Some(Value::UInt(2)) => Some(()),
            _ => None,
        }
    })
    .await;
    env.stop().await;
}

/// Names people read (ADR 0042): every action and parameter that a
/// built-in link, the admin's `sys` tree, storage, the historian and the
/// flow engine declare carries a `display` in the house style (sentence
/// case, no `_`, acronyms as `wyrm_core::display::WORDS` writes them). The
/// framework drivers start with one connection, device and point (invalid
/// params: kept as failed nodes, no I/O), so their per-node forms are
/// walked too. A new link or action that breaks the rule fails here.
#[tokio::test(flavor = "multi_thread")]
async fn every_action_has_a_name_people_read() {
    const TREE: &str = r#"{ connections: { c1: { devices: { d1: { points: { p1: {} } } } } } }"#;
    let framework = [
        "mockdev",
        "modbus",
        "mqtt",
        "http",
        "snmp",
        "s7",
        "enip",
        "lorawan",
        "bacnet",
        "knx",
        "opcua",
        "prometheus",
    ];
    let mut links: Vec<String> = framework
        .iter()
        .map(|d| format!(r#"l_{d}: {{ driver: "{d}", params: {TREE} }}"#))
        .collect();
    for d in ["s3", "gdrive", "webdav", "localfs"] {
        links.push(format!(r#"l_{d}: {{ driver: "{d}", params: {{}} }}"#));
    }
    links.push(
        r#"l_mock: { driver: "mock", params: { points: 2, rate_hz: 1, depth: 1, fanout: 1 } }"#
            .into(),
    );
    let extra = format!("links: {{ {} }},", links.join(", "));
    let env = Env::start("names", &extra).await;
    let c = env.client().await;
    let site = format!("wy/{SITE}");
    let mut roots: Vec<String> = ["sys", "storage", "dataflows"]
        .iter()
        .map(|r| format!("{site}/{r}"))
        .collect();
    let mut want: Vec<String> = links
        .iter()
        .map(|l| l.split(':').next().unwrap().to_owned())
        .collect();
    want.extend(["alarm", "dql", "scheduler"].map(String::from));
    for l in &want {
        roots.push(format!("{site}/downstream/{l}"));
    }
    // the links declare their trees as they start
    for l in &want {
        let root = format!("{site}/downstream/{l}");
        eventually(&format!("{l} up"), 20, || async {
            c.meta(&root).await.ok().map(|_| ())
        })
        .await;
    }
    eventually("framework nodes", 20, || async {
        for d in framework {
            let p = format!("{site}/downstream/l_{d}/c1/d1/p1");
            c.meta(&p).await.ok()?;
        }
        Some(())
    })
    .await;
    let mut found = Vec::new();
    let (mut actions, mut params) = (0usize, 0usize);
    for root in &roots {
        let mut keys = vec![root.clone()];
        keys.extend(
            c.resolve(root, None, None)
                .await
                .unwrap_or_else(|e| panic!("resolve {root}: {e}"))
                .into_iter()
                .map(|k| format!("{root}/{k}")),
        );
        for k in keys {
            let Ok(m) = c.meta(&k).await else { continue };
            for (name, a) in m.actions.iter().flatten() {
                actions += 1;
                params += a.params.len();
                for e in wyrm_core::display::lint(name, a) {
                    found.push(format!("{k}: {e}"));
                }
                // the SDK filled what the link left out
                assert!(a.display.is_some(), "{k}/~act/{name}: no display");
            }
        }
    }
    found.sort();
    found.dedup();
    assert!(
        found.is_empty(),
        "{} names break the rule:\n{}",
        found.len(),
        found.join("\n")
    );
    eprintln!("{actions} actions, {params} parameters checked");
    assert!(actions > 300, "only {actions} actions walked");
    env.stop().await;
}

/// docs/backlog.md §6: a router that does not answer any more ends the process, and with an
/// exit code, so the supervisor starts the broker again. A real process of the test build
/// (`wyrmd_next`), which blocks every worker of its runtime a while after the start: neither a
/// timer nor a signal handler of that runtime runs then.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_router_that_stops_answering_ends_the_process() {
    use std::os::unix::process::ExitStatusExt;
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("selfcheck-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let exe = root.join("wyrmd_next");
    std::fs::hard_link(env!("CARGO_BIN_EXE_wyrmd_next"), &exe).unwrap();
    std::fs::write(
        root.join("test-build.json"),
        format!(
            r#"{{"version": "{}", "stall": {{"after_ms": 6000, "every_ms": 200, "limit_ms": 1000}}}}"#,
            wyrmd::update::bump_minor(env!("CARGO_PKG_VERSION"), 1)
        ),
    )
    .unwrap();
    let port = free_port();
    let cfg = root.join("wyrmd.json5");
    std::fs::write(
        &cfg,
        format!(
            r#"{{ site: "{SITE}", data_dir: "{}", listen: ["tcp/127.0.0.1:{port}"] }}"#,
            root.join("data").display()
        ),
    )
    .unwrap();
    let log = std::fs::File::create(root.join("log")).unwrap();
    let mut child = tokio::process::Command::new(&exe)
        .arg("-c")
        .arg(&cfg)
        .env("RUST_LOG", "info")
        .stdout(log)
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let status = tokio::time::timeout(Duration::from_secs(90), child.wait()).await;
    let log = std::fs::read_to_string(root.join("log")).unwrap();
    let status = status
        .unwrap_or_else(|_| panic!("the process still runs:\n{log}"))
        .unwrap();
    assert_eq!(
        (status.code(), status.signal()),
        (Some(i32::from(wyrmd::selfcheck::EXIT)), None),
        "{log}"
    );
    assert!(log.contains("the router does not answer"), "{log}");
    let _ = std::fs::remove_dir_all(&root);
}

/// The value of `sys/links/<id>/state` for a state's name (docs/broker.md, in this order).
fn link_state(name: &str) -> u64 {
    let all = [
        "installed",
        "starting",
        "connected",
        "stopping",
        "stopped",
        "failed",
    ];
    all.iter().position(|n| *n == name).unwrap() as u64
}

/// `stop` of a link holds over a restart of the broker, for an embedded link and a process
/// one, both named in `wyrmd.json5`; `start` ends it, and that holds too.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_stopped_link_stays_stopped_over_a_restart() {
    let dir = temp_dir("stopped");
    let links = r#"links: {
        in_a: { driver: "mock" },
        in_b: { driver: "mock" },
        proc: { driver: "mock", mode: "process" },
    },"#;
    let ids = ["in_a", "in_b", "proc"];
    let state = |c: WyrmClient, id: &'static str, want: &'static str| async move {
        let node = format!("wy/{SITE}/sys/links/{id}/state");
        eventually(&format!("{id} {}", want), 30, || async {
            let v = last_val(&c, &node).await?;
            (v == Value::UInt(link_state(want))).then_some(())
        })
        .await;
    };
    let act = |c: WyrmClient, id: &'static str, action: &'static str| async move {
        let node = format!("wy/{SITE}/sys/links/{id}");
        c.invoke_one(&node, action, args_map(&[])).await.unwrap();
    };

    let env = Env::start_in(&dir, links).await;
    let c = env.client().await;
    for id in ids {
        state(c.clone(), id, "connected").await;
    }
    act(c.clone(), "in_a", "stop").await;
    act(c.clone(), "proc", "stop").await;
    drop(c);
    env.stop().await;

    let env = Env::start_in(&dir, links).await;
    let c = env.client().await;
    state(c.clone(), "in_b", "connected").await;
    state(c.clone(), "in_a", "stopped").await;
    state(c.clone(), "proc", "stopped").await;
    act(c.clone(), "in_a", "start").await;
    act(c.clone(), "proc", "start").await;
    drop(c);
    env.stop().await;

    let env = Env::start_in(&dir, links).await;
    let c = env.client().await;
    for id in ids {
        state(c.clone(), id, "connected").await;
    }
    drop(c);
    env.stop().await;
}

/// `wyrmd check` refuses what a start of the broker refuses, and warns of a link or a node
/// that would not run while the broker does.
#[test]
fn check_says_what_a_start_would() {
    let dir = temp_dir("check");
    std::fs::create_dir_all(&dir).unwrap();
    let check = |links: &str| {
        let file = dir.join("wyrmd.json5");
        let data = dir.join("data");
        let text = format!(
            r#"{{ site: "s", data_dir: "{}", listen: ["tcp/127.0.0.1:7447"], links: {{ {links} }} }}"#,
            data.display()
        );
        std::fs::write(&file, text).unwrap();
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_wyrmd"))
            .arg("-c")
            .arg(&file)
            .arg("check")
            .output()
            .unwrap();
        assert!(!data.exists(), "a check writes nothing");
        let text = [out.stdout, out.stderr].concat();
        (out.status.success(), String::from_utf8(text).unwrap())
    };
    let tree = |point: &str| {
        format!(
            r#"m: {{ driver: "mockdev", params: {{ connections: {{ c: {{ devices: {{ d: {{
                points: {{ good: {{}}, p: {{ {point} }} }} }} }} }} }} }} }}"#
        )
    };

    // the second: a secret by its name, which only the running link holds
    let by_ref = r#"m: { driver: "mqtt", params: { connections: { c: {
        host: "127.0.0.1", username: "u", auth_ref: "pw" } } } }"#;
    for links in [&tree(""), by_ref] {
        let (ok, said) = check(links);
        // the first line is how this host holds process links (ADR 0085)
        let lines: Vec<&str> = said.lines().collect();
        assert!(
            ok && matches!(lines[..], [first, "ok"] if first.starts_with("link isolation: ")),
            "{links}: {said}"
        );
    }

    // refused at a start, so here too
    for (links, why) in [
        (
            r#"m: { driver: "mock", params: { password: "x" } }"#,
            "password",
        ),
        (r#"m: { driver: "mock", params: { oops: 1 } }"#, "links.m"),
    ] {
        let (ok, said) = check(links);
        assert!(!ok && said.contains(why), "{links}: {said}");
    }

    // the broker starts: the node, or the link, does not run
    for (links, why) in [
        (
            by_ref.replace(r#""pw""#, r#""no such name""#),
            "links.m: c: ",
        ),
        (tree("oops: 1"), "links.m: c/d/p: oops"),
        (
            r#"m: { driver: "nothing" }"#.to_owned(),
            "links.m: driver nothing is not in this build",
        ),
        (tree(r#"function: "nonsense""#), "links.m: c/d/p: "),
        (
            r#"m: { driver: "mockdev", params: { conections: {} } }"#.to_owned(),
            "links.m: the link does not start: params.conections",
        ),
    ] {
        let (ok, said) = check(&links);
        assert!(
            ok && said.contains(why) && said.contains("ok, 1 warning"),
            "{links}: {said}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The points that a process link puts often have a kept route in its broker (docs/backlog.md
/// §14), though each value comes with its key as text. Beside 300 declared keys a put
/// without such a route costs many times one with it, so both are timed: the link's
/// own point, and one beside it that nobody declared.
#[tokio::test(flavor = "multi_thread")]
async fn a_busy_process_link_has_kept_routes_in_the_broker() {
    let env = Env::start(
        "busyproc",
        r#"profile: "dev", links: { pm: { driver: "mock", mode: "process",
            params: { points: 20, rate_hz: 10, depth: 1, fanout: 1 } } },"#,
    )
    .await;
    // a session checks what it receives against all its subscribers: the 300 have their own
    let (putter, reader, follower) = (
        env.session().await,
        env.session().await,
        env.session().await,
    );
    let folder = format!("wy/{SITE}/downstream/pm/g0");
    let mut beside = Vec::new();
    // enough for the difference, and few enough that a slow broker keeps up with the link
    for i in 0..300 {
        let key = format!("{folder}/followed{i}/~val");
        beside.push(
            follower
                .declare_subscriber(key)
                .callback(|_| {})
                .await
                .unwrap(),
        );
    }
    // 100 puts of the point through the router, until the last one is there
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    let (seen, ready) = std::sync::mpsc::channel::<()>();
    let _sub = reader
        .declare_subscriber(format!("{folder}/*/~val"))
        .callback(move |s| match s.payload().to_bytes().as_ref() {
            b"last" => drop(tx.send(())),
            b"ready" => drop(seen.send(())),
            _ => {}
        })
        .await
        .unwrap();
    // `declare_subscriber` returns before the router knows of it, and the 300 are in its way
    eventually("the reader's subscription in the router", 30, || async {
        let key = format!("{folder}/ready/~val");
        putter.put(key, "ready").await.unwrap();
        ready.try_recv().ok()
    })
    .await;
    let timed = |point: &'static str| {
        let (putter, key) = (putter.clone(), format!("{folder}/{point}/~val"));
        let rx = &rx;
        async move {
            let t = std::time::Instant::now();
            for i in 0..100 {
                let what = if i == 99 { "last" } else { "x" };
                putter
                    .put(&key, what)
                    .congestion_control(zenoh::qos::CongestionControl::Block)
                    .await
                    .unwrap();
            }
            rx.recv_timeout(Duration::from_secs(30)).unwrap();
            t.elapsed()
        }
    };
    let best = std::cell::Cell::new((Duration::MAX, Duration::MAX));
    eventually("a kept route of p0", 120, || async {
        let (point, other) = (timed("p0").await, timed("nobody").await);
        println!("100 puts: {point:?} of the link's point, {other:?} beside it");
        // the quickest rounds: what else runs here only makes one slower
        let (p, o) = best.get();
        best.set((p.min(point), o.min(other)));
        (best.get().0 * 4 < best.get().1).then_some(())
    })
    .await;
    env.stop().await;
}

/// A reader that comes late gets the values that do not change from every link, also with a
/// pattern above the links: those of a process link as those of an embedded one.
#[tokio::test(flavor = "multi_thread")]
async fn a_wide_pattern_reads_the_still_values_of_process_links() {
    let (addr, dev, _task) = wyrm_link_modbus::sim::spawn("127.0.0.1:0").await.unwrap();
    dev.lock().unwrap().input[1] = 215;
    let link = |id: &str, mode: &str| {
        format!(
            r#"{id}: {{ driver: "modbus", mode: "{mode}", params: {{ connections: {{ c: {{
                host: "127.0.0.1", port: {}, devices: {{ d: {{ unit: 1, points: {{
                    still: {{ table: "input", addr: 1, dtype: "u16", poll_s: 0.05 }},
                }} }} }} }} }} }} }},"#,
            addr.port()
        )
    };
    let (emb, proc) = (link("emb", "embedded"), link("proc", "process"));
    let env = Env::start("wide", &format!("links: {{ {emb} {proc} }},")).await;
    let c = env.client().await;
    let still = |id: &str| format!("wy/{SITE}/downstream/{id}/c/d/still");
    for id in ["emb", "proc"] {
        let v = eventually(id, 30, || async { last_val(&c, &still(id)).await }).await;
        assert_eq!(v, Value::UInt(215));
    }
    for pattern in ["downstream/**", "downstream/*/c/d/*", "**"] {
        let late = env.client().await;
        let mut values = late
            .subscribe(&format!("wy/{SITE}/{pattern}"))
            .await
            .unwrap();
        let mut left = std::collections::BTreeSet::from([still("emb"), still("proc")]);
        let read = async {
            while !left.is_empty() {
                if let ValEvent::Sample { key, .. } = values.next().await.unwrap() {
                    left.remove(&*key);
                }
            }
        };
        let done = tokio::time::timeout(Duration::from_secs(10), read).await;
        assert!(done.is_ok(), "{pattern}: no value of {left:?}");
    }
    env.stop().await;
}
