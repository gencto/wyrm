//! End-to-end tests: peers.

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
use tokio::sync::oneshot;
use wyrm_client::{ListEvent, SigningTokens, ValEvent, WyrmClient};
use wyrm_core::Value;
use wyrmd::Config;

#[tokio::test(flavor = "multi_thread")]
async fn two_brokers_over_quic() {
    // central's admin key signs the client's tokens; edge has its own
    let key = ed25519_dalek::SigningKey::from_bytes(&SEED);
    let admin = hex::encode(key.verifying_key().to_bytes());
    let edge_admin = hex::encode(
        ed25519_dalek::SigningKey::from_bytes(&[11; 32])
            .verifying_key()
            .to_bytes(),
    );
    let (c_dir, e_dir) = (temp_dir("central"), temp_dir("edge"));
    let (c_tcp, c_quic, e_tcp, c_gw, e_tls) = (
        free_port(),
        free_port(),
        free_port(),
        free_port(),
        free_port(),
    );
    let central = Config::from_json5(&format!(
        r#"{{
            site: "central",
            data_dir: "{}",
            listen: ["tcp/127.0.0.1:{c_tcp}"],
            admin_keys: ["{admin}"],
            peers: {{
                listen: "quic/127.0.0.1:{c_quic}",
                downstream: [{{ site: "edge" }}],
            }},
            gateway: {{ listen: "127.0.0.1:{c_gw}", admin_user: "root" }},
        }}"#,
        c_dir.display(),
    ))
    .unwrap();
    let up = upstream_entry("central", c_quic, &c_dir, "edge");
    let edge = Config::from_json5(&format!(
        r#"{{
            site: "edge",
            data_dir: "{}",
            listen: ["tcp/127.0.0.1:{e_tcp}", "tls/127.0.0.1:{e_tls}"],
            admin_keys: ["{edge_admin}"],
            peers: {{
                upstream: [{up}],
                upstream_val_hz: 5,
            }},
            links: {{
                mock: {{ driver: "mock", params: {{ points: 8, rate_hz: 20, depth: 1, fanout: 2 }} }},
                slow: {{ driver: "mock", params: {{ points: 1, rate_hz: 2, depth: 1, fanout: 1 }} }},
                pm: {{ driver: "mock", mode: "process", params: {{ points: 1, rate_hz: 1, depth: 1, fanout: 1 }} }},
            }},
        }}"#,
        e_dir.display(),
    ))
    .unwrap();
    // Central first: opening it issues the edge's certificate.
    let exe: PathBuf = env!("CARGO_BIN_EXE_wyrmd").into();
    let env_lock = GATEWAY_ENV.lock().await;
    std::env::set_var(wyrmd::GATEWAY_ADMIN_PASSWORD_ENV, "two-brokers-root");
    let central = open_daemon(central, exe.clone()).unwrap();
    drop(env_lock);
    let gw = central.gateway().expect("central gateway");
    let edge = open_daemon(edge, exe).unwrap();
    let e_ctl = edge.control();
    let (c_stop, c_rx) = oneshot::channel::<()>();
    let (e_stop, e_rx) = oneshot::channel::<()>();
    let c_task = tokio::spawn(central.run_until(async {
        let _ = c_rx.await;
    }));
    let e_task = tokio::spawn(edge.run_until(async {
        let _ = e_rx.await;
    }));

    // central starts in the background: the session waits for its listener
    let session = loopback_session(c_tcp).await;
    let c = WyrmClient::new(session.clone())
        .with_tokens(Arc::new(SigningTokens::new(key, "edge")))
        .with_timeout(Duration::from_secs(3));
    // Edge follows central's signing keys (ADR 0018); learning them rebuilds
    // edge once, so wait for that before timing anything.
    eventually("edge trusts central's keys", 30, || async {
        signer_sites(&c, "edge", "write")
            .await
            .contains(&"central".to_owned())
            .then_some(())
    })
    .await;
    // `sys/signing_keys` shows a key once edge has stored it, 300 ms before the rebuild
    // that puts it in force (`schedule_reload`). Edge's links take central's key at that
    // rebuild, so a write with it answers only on the rebuilt edge. Without this wait the
    // 4 s count of `slow` below ran across the rebuild (three runs of three).
    eventually("edge's rebuild for central's keys", 30, || async {
        c.set("wy/edge/downstream/mock/g0/p0", 0.0).await.ok()
    })
    .await;
    // edge does not allow central `config`: it passes central's keys on
    // for `write` only (ADR 0018)
    assert_eq!(signer_sites(&c, "edge", "config").await, ["edge"]);

    let names = eventually("edge links seen from central", 15, || {
        let c = &c;
        async move {
            let ch = c.children("wy/edge/downstream").await.ok()?;
            let mut names: Vec<String> = ch.into_iter().map(|c| c.name).collect();
            names.sort();
            (names.len() == 6).then_some(names)
        }
    })
    .await;
    // and edge's embedded links: alarm, DQL, scheduler (ADR 0034, 0025, 0022)
    assert_eq!(names, ["alarm", "dql", "mock", "pm", "scheduler", "slow"]);
    // Each broker shows its peer: the downstream edge beside central's
    // links (`downstream/edge`), the upstream central at `upstream/central`, both
    // connected (liveliness of `sys/broker`).
    let down = "wy/central/downstream/edge";
    let kids: Vec<String> = eventually("downstream/edge beside central's links", 10, || async {
        let ch = c.children("wy/central/downstream").await.ok()?;
        let names: Vec<String> = ch.into_iter().map(|c| c.name).collect();
        names.contains(&"edge".to_owned()).then_some(names)
    })
    .await;
    assert!(kids.contains(&"edge".to_owned()), "{kids:?}");
    let meta = c.meta(down).await.expect("downstream node");
    assert_eq!(
        meta.attr.as_ref().and_then(|a| a.get("root")),
        Some(&Value::from("wy/edge"))
    );
    eventually("central sees edge connected", 10, || async {
        (last_val(&c, &format!("{down}/connected")).await == Some(Value::Bool(true))).then_some(())
    })
    .await;
    let ec = WyrmClient::new(loopback_session(e_tcp).await).with_timeout(Duration::from_secs(3));
    eventually("edge sees central connected", 10, || async {
        (last_val(&ec, "wy/edge/upstream/central/connected").await == Some(Value::Bool(true)))
            .then_some(())
    })
    .await;
    let _ = ec.session().close().await;
    let mut vals = c.subscribe("wy/edge/downstream/mock/g0/p0").await.unwrap();
    let got = tokio::time::timeout(Duration::from_secs(5), async {
        while let Some(ev) = vals.next().await {
            if let ValEvent::Sample { .. } = ev {
                return true;
            }
        }
        false
    })
    .await;
    assert_eq!(got, Ok(true), "edge samples reach the central client");
    // One downsampling budget per link: the busy `mock` link (160 samples/s)
    // does not starve `slow` (2 samples/s) under upstream_val_hz: 5.
    let mut busy = c.subscribe("wy/edge/downstream/mock/**").await.unwrap();
    let drain = tokio::spawn(async move { while busy.next().await.is_some() {} });
    let mut slow = c.subscribe("wy/edge/downstream/slow/**").await.unwrap();
    let mut n = 0;
    let _ = tokio::time::timeout(Duration::from_secs(4), async {
        while let Some(ev) = slow.next().await {
            if let ValEvent::Sample { .. } = ev {
                n += 1;
            }
        }
    })
    .await;
    assert!(n >= 5, "slow link starved: {n} samples in 4 s");
    // Commands from above (ADR 0018): write on edge's devices with
    // central's key; sys only with allow_config (not set here); a key
    // neither site signs with is refused.
    eventually("central sets an edge point", 20, || async {
        c.set("wy/edge/downstream/mock/g0/p0", 1.0).await.ok()
    })
    .await;
    // a process link takes the keys from its hello after the rebuild
    eventually(
        "central sets a point of an edge process link",
        30,
        || async { c.set("wy/edge/downstream/pm/g0/p0", 1.0).await.ok() },
    )
    .await;
    assert!(c
        .invoke_one(
            "wy/edge/sys",
            "get_permissions",
            Value::Map(Default::default())
        )
        .await
        .is_err());
    let stranger = WyrmClient::new(session.clone())
        .with_tokens(Arc::new(SigningTokens::new(
            ed25519_dalek::SigningKey::from_bytes(&[13; 32]),
            "edge",
        )))
        .with_timeout(Duration::from_secs(3));
    let e = stranger
        .set("wy/edge/downstream/mock/g0/p0", 1.0)
        .await
        .expect_err("an unknown key");
    assert!(e.is(wyrm_core::Status::PermissionDenied), "{e}");
    // A user of central's gateway: the token for edge carries the role's
    // own-site grants rewritten to edge; edge trusts the gateway's key
    // through central and records where the user came from.
    let user = |role: &str| {
        let p = wyrm_gateway::Principal {
            name: format!("{role}1"),
            roles: vec![role.to_owned()],
            rights: wyrm_gateway::RoleTable::default()
                .grants("central", &[role.to_owned()])
                .into(),
            claims: wyrm_gateway::SessionClaims {
                sub: format!("{role}1"),
                roles: vec![role.to_owned()],
                exp: u64::MAX,
                iat: 0,
                jti: [0; 16],
                gen: 0,
                amr: wyrm_gateway::Amr::Password,
                auth_at: 0,
                dev: None,
            },
        };
        WyrmClient::new(session.clone())
            .with_tokens(Arc::new(gw.tokens_for(&p)))
            .with_timeout(Duration::from_secs(3))
    };
    eventually("an operator at central sets an edge point", 20, || async {
        user("operator")
            .set("wy/edge/downstream/mock/g0/p0", 2.0)
            .await
            .ok()
    })
    .await;
    let e = user("viewer")
        .set("wy/edge/downstream/mock/g0/p0", 3.0)
        .await
        .expect_err("a viewer");
    assert!(e.is(wyrm_core::Status::PermissionDenied), "{e}");
    eventually("edge's audit names the central user", 10, || async {
        e_ctl
            .audit_tail(200)
            .iter()
            .any(|r| r.sub == "claimed:user:operator1@central")
            .then_some(())
    })
    .await;

    // Quiet first: a live 160 samples/s stream slows the broker's close.
    drain.abort();
    drop(slow);
    let _ = c.session().close().await;
    let _ = c_stop.send(());
    let _ = e_stop.send(());
    e_task.await.unwrap().unwrap();
    c_task.await.unwrap().unwrap();
    drop(e_ctl);
}

/// A chain `plant → edge → central` (owner decision 2026-10-22): central
/// lists `via: ["plant"]` for edge, so it reads plant through edge; every
/// upstream reads `sys` and `upstream` of the sites below it, never commands them.
#[tokio::test(flavor = "multi_thread")]
async fn chain_of_three_brokers() {
    // one admin key per site: central's signs the client's tokens
    let key = ed25519_dalek::SigningKey::from_bytes(&SEED);
    let admin = hex::encode(key.verifying_key().to_bytes());
    let own = |seed: u8| {
        hex::encode(
            ed25519_dalek::SigningKey::from_bytes(&[seed; 32])
                .verifying_key()
                .to_bytes(),
        )
    };
    let (edge_admin, plant_admin) = (own(11), own(12));
    let (c_dir, e_dir, p_dir) = (
        temp_dir("ch-central"),
        temp_dir("ch-edge"),
        temp_dir("ch-plant"),
    );
    let (c_tcp, c_quic, e_tcp, e_quic, p_tcp) = (
        free_port(),
        free_port(),
        free_port(),
        free_port(),
        free_port(),
    );
    let c_gw = free_port();
    let cfg = |text: String| Config::from_json5(&text).unwrap();
    let central = cfg(format!(
        r#"{{ site: "central", data_dir: "{}", listen: ["tcp/127.0.0.1:{c_tcp}"],
              admin_keys: ["{admin}"],
              gateway: {{ listen: "127.0.0.1:{c_gw}", admin_user: "root" }},
              peers: {{ listen: "quic/127.0.0.1:{c_quic}",
                        downstream: [{{ site: "edge", via: ["plant"] }}] }} }}"#,
        c_dir.display(),
    ));
    // edge lets central run sys actions; plant does not let edge (ADR 0018)
    let up =
        upstream_entry("central", c_quic, &c_dir, "edge").replace(" }", ", allow_config: true }");
    let edge = cfg(format!(
        r#"{{ site: "edge", data_dir: "{}", listen: ["tcp/127.0.0.1:{e_tcp}"],
              admin_keys: ["{edge_admin}"],
              peers: {{ listen: "quic/127.0.0.1:{e_quic}",
                        upstream: [{up}],
                        downstream: [{{ site: "plant" }}] }},
              links: {{ mock: {{ driver: "mock", params: {{ points: 2, rate_hz: 5, depth: 1, fanout: 1 }} }},
                        md: {{ driver: "mockdev", params: {{ connections: {{}} }} }} }} }}"#,
        e_dir.display(),
    ));
    let up = upstream_entry("edge", e_quic, &e_dir, "plant");
    let plant = cfg(format!(
        r#"{{ site: "plant", data_dir: "{}", listen: ["tcp/127.0.0.1:{p_tcp}"],
              admin_keys: ["{plant_admin}"],
              peers: {{ upstream: [{up}] }},
              links: {{ pm: {{ driver: "mock", params: {{ points: 2, rate_hz: 5, depth: 1, fanout: 1 }} }},
                        md: {{ driver: "mockdev", params: {{ connections: {{}} }} }} }} }}"#,
        p_dir.display(),
    ));
    // Upstream sites first: opening one issues its downstream's certificate.
    let exe: PathBuf = env!("CARGO_BIN_EXE_wyrmd").into();
    let mut stops = Vec::new();
    let mut tasks = Vec::new();
    let env_lock = GATEWAY_ENV.lock().await;
    std::env::set_var(wyrmd::GATEWAY_ADMIN_PASSWORD_ENV, "chain-root-pw");
    for d in [central, edge, plant] {
        let d = open_daemon(d, exe.clone()).unwrap();
        stops.push(d);
    }
    drop(env_lock);
    let mut senders = Vec::new();
    for d in stops.drain(..) {
        let (tx, rx) = oneshot::channel::<()>();
        senders.push(tx);
        tasks.push(tokio::spawn(d.run_until(async {
            let _ = rx.await;
        })));
    }
    // central starts in the background: the session waits for its listener
    let session = loopback_session(c_tcp).await;
    let c = WyrmClient::new(session.clone())
        .with_tokens(Arc::new(SigningTokens::new(key.clone(), "plant")))
        .with_timeout(Duration::from_secs(3));
    // plant learns central's keys through edge (two rebuilds: edge, then
    // plant); wait before timing anything
    eventually("plant trusts central's keys", 40, || async {
        (signer_sites(&c, "plant", "write").await == ["central", "edge", "plant"]).then_some(())
    })
    .await;
    // The keys show in `sys/signing_keys` 300 ms before the rebuild that puts them in
    // force, and plant can learn them while edge still rebuilds for them. A write with
    // central's key answers only on the rebuilt broker: edge's rebuild, then plant's last.
    let ce = WyrmClient::new(session.clone())
        .with_tokens(Arc::new(SigningTokens::new(key.clone(), "edge")))
        .with_timeout(Duration::from_secs(3));
    eventually("edge's rebuild for central's keys", 30, || async {
        ce.set("wy/edge/downstream/mock/g0/p0", 0.0).await.ok()
    })
    .await;
    eventually("plant's rebuild for central's keys", 30, || async {
        c.set("wy/plant/downstream/pm/g0/p0", 0.0).await.ok()
    })
    .await;
    // edge allows central `config`, so it passes central's keys on for
    // `config` too; plant does not allow edge, which it decides itself
    assert_eq!(
        signer_sites(&c, "edge", "config").await,
        ["central", "edge"]
    );
    let names = |key: &'static str| {
        let c = &c;
        async move {
            let mut n: Vec<String> = c
                .children(key)
                .await
                .ok()?
                .into_iter()
                .map(|c| c.name)
                .collect();
            n.sort();
            Some(n)
        }
    };
    // two hops down: plant's links, through edge
    let pm = eventually("plant's links seen from central", 20, || async {
        names("wy/plant/downstream")
            .await
            .filter(|n| n.contains(&"pm".to_owned()))
    })
    .await;
    assert_eq!(pm, ["alarm", "dql", "md", "pm", "scheduler"]);
    // edge shows plant beside its links, connected
    eventually(
        "edge's downstream/plant connected, seen from central",
        10,
        || async {
            (last_val(&c, "wy/edge/downstream/plant/connected").await == Some(Value::Bool(true)))
                .then_some(())
        },
    )
    .await;
    // sys and up of the sites below, readable
    let sys = names("wy/edge/sys").await.expect("edge sys from central");
    // the folder `packages` and the count `packages_total`: two nodes
    for n in ["links", "packages", "packages_total"] {
        assert!(sys.contains(&n.to_owned()), "{n}: {sys:?}");
    }
    // a downstream broker is not a sys/links entry (as in DSA, ADR 0015)
    assert_eq!(names("wy/edge/sys/links").await.unwrap(), ["md", "mock"]);
    assert_eq!(names("wy/plant/sys/links").await.unwrap(), ["md", "pm"]);
    assert_eq!(names("wy/plant/upstream").await.unwrap(), ["edge"]);
    assert_eq!(
        names("wy/central/upstream").await.unwrap(),
        Vec::<String>::new(),
        "up always there"
    );
    // samples come up two hops
    let mut vals = c.subscribe("wy/plant/downstream/pm/g0/p0").await.unwrap();
    let got = tokio::time::timeout(Duration::from_secs(8), async {
        while let Some(ev) = vals.next().await {
            if let ValEvent::Sample { .. } = ev {
                return true;
            }
        }
        false
    })
    .await;
    assert_eq!(got, Ok(true), "plant samples reach central");
    // Commands two hops down (ADR 0018): plant's devices take central's
    // key; edge's sys too (edge allows central); plant's sys does not
    // (plant does not allow edge, through which central comes).
    eventually("central sets a plant point", 20, || async {
        c.set("wy/plant/downstream/pm/g0/p0", 1.0).await.ok()
    })
    .await;
    let none = || Value::Map(Default::default());
    eventually("central runs an edge sys action", 20, || async {
        ce.invoke_one("wy/edge/sys", "get_permissions", none())
            .await
            .ok()
    })
    .await;
    // ADR 0048 §3.6: a caller from above never replaces anything of the
    // site with a restore (its token is signed by a limited key: the admin
    // sees `Caller.signer`). The refusal comes before the file is read;
    // `mode: add` passes that gate and fails on the file.
    {
        let backups = "wy/edge/sys/backups";
        let junk = b"not a backup".to_vec();
        let begin = args_map(&[("size", Value::UInt(junk.len() as u64))]);
        // The edge may be closing for a rebuild here; an action that changes its state
        // then answers `busy: the broker is restarting; try again`, and the caller does.
        let again = |action: &'static str, args: Value| {
            let ce = &ce;
            async move {
                eventually(&format!("{action} from above"), 30, || async {
                    match ce.invoke_one(backups, action, args.clone()).await {
                        Err(e) if e.is(wyrm_core::Status::Busy) => None,
                        answer => Some(answer),
                    }
                })
                .await
            }
        };
        let begun = again("restore_begin", begin)
            .await
            .expect("restore_begin from above");
        let Some(Value::Map(m)) = begun else {
            panic!("restore_begin: a map");
        };
        let Some(Value::Str(upload)) = m.get("upload").cloned() else {
            panic!("restore_begin: upload");
        };
        let part = args_map(&[
            ("upload", upload.clone().into()),
            ("offset", Value::UInt(0)),
            ("data", Value::Bytes(junk)),
        ]);
        again("restore_part", part).await.unwrap();
        let apply = |mode: &str| {
            args_map(&[
                ("upload", upload.clone().into()),
                (
                    "sections",
                    Value::Array(vec![Value::from("storage"), Value::from("links")]),
                ),
                ("mode", mode.into()),
            ])
        };
        let e = again("restore_apply", apply("replace"))
            .await
            .expect_err("replace from above");
        // a refusal by rights, not a wrong argument (owner decision 2026-11-24)
        assert!(e.is(wyrm_core::Status::PermissionDenied), "{e}");
        assert!(e.message.contains("upstream"), "{e}");
        let e = again("restore_apply", apply("add"))
            .await
            .expect_err("add of a file that is no backup");
        assert!(!e.message.contains("upstream"), "{e}");
        assert!(!e_dir.join("restore.pending").exists());
    }
    // allow_config opens config on edge's links too (Export is config);
    // plant's links stay at write (plant does not allow edge)
    eventually("central exports an edge link", 20, || async {
        ce.invoke_one("wy/edge/downstream/md", "export", none())
            .await
            .ok()
    })
    .await;
    // a flow deployed from above with a command target: its proof is central's token, and
    // edge's engine takes it as edge's links take central's key (wyrm-agent run on the demo)
    let def = Value::Map(BTreeMap::from([
        ("id".to_owned(), Value::from("from_above")),
        ("version".to_owned(), Value::UInt(1)),
        (
            "nodes".to_owned(),
            Value::Map(BTreeMap::from([
                // a source too: the deployer's rights on it come with its token's `auth`
                (
                    "k".to_owned(),
                    Value::Map(BTreeMap::from([
                        ("type".to_owned(), Value::from("subscribe")),
                        ("key".to_owned(), Value::from("downstream/mock/g0/p0")),
                    ])),
                ),
                (
                    "w".to_owned(),
                    Value::Map(BTreeMap::from([
                        ("type".to_owned(), Value::from("set")),
                        ("path".to_owned(), Value::from("downstream/mock/g0/p1")),
                    ])),
                ),
            ])),
        ),
        (
            "edges".to_owned(),
            Value::Array(vec![Value::Array(vec![
                Value::from("k.out"),
                Value::from("w.in"),
            ])]),
        ),
        (
            "permissions".to_owned(),
            Value::Map(BTreeMap::from([(
                "maxperm".to_owned(),
                Value::from("write"),
            )])),
        ),
    ]));
    let target = wyrm_flow::command_targets(&def, "edge").unwrap();
    let proofs: BTreeMap<String, Value> = target
        .iter()
        .map(|t| (t.clone(), Value::Bytes(ce.proof(t).unwrap())))
        .collect();
    let args = Value::Map(BTreeMap::from([
        ("def".to_owned(), def),
        ("proofs".to_owned(), Value::Map(proofs)),
    ]));
    ce.invoke_one("wy/edge/dataflows", "deploy", args.clone())
        .await
        .expect("central deploys a flow with a command target on edge");
    // the same through central's gateway, as wyrm-agent does: the gateway signs the proofs
    // for edge's targets (it signed none for a site below before)
    let Value::Map(mut a) = args else { panic!() };
    a.remove("proofs");
    if let Some(Value::Map(d)) = a.get_mut("def") {
        d.insert("id".into(), Value::from("via_gateway"));
    }
    let gw = wyrm_gateway_client::Gateway::login(
        &format!("http://127.0.0.1:{c_gw}"),
        "root",
        "chain-root-pw",
    )
    .await
    .expect("gateway login");
    let conn = gw.connect().await.unwrap();
    eventually("deploy on edge through central's gateway", 20, || async {
        conn.invoke("wy/edge/dataflows", "deploy", Value::Map(a.clone()))
            .await
            .ok()
    })
    .await;
    let e = c
        .invoke_one("wy/plant/downstream/md", "export", none())
        .await
        .expect_err("config on plant's link from above");
    assert!(e.is(wyrm_core::Status::PermissionDenied), "{e}");
    // hello checks a link token, not a ptok: never from above, even with
    // allow_config (edge's ACL drops it, so no answer comes)
    let hello = Value::Map(BTreeMap::from([(
        "token".to_owned(),
        Value::Bytes(b"guess".to_vec()),
    )]));
    let e = ce
        .invoke_one("wy/edge/sys/links/mock", "hello", hello)
        .await
        .expect_err("hello from above");
    assert!(e.is(wyrm_core::Status::Timeout), "{e}");
    // a route copied from central's tree is plant's key (as DSA's Copy Path)
    let cc = WyrmClient::new(session.clone())
        .with_tokens(Arc::new(SigningTokens::new(
            ed25519_dalek::SigningKey::from_bytes(&SEED),
            "central",
        )))
        .with_timeout(Duration::from_secs(3));
    let arg = |k: &str, v: &str| Value::Map(BTreeMap::from([(k.to_owned(), Value::from(v))]));
    cc.invoke_one(
        "wy/central/sys/history",
        "add_watch_group",
        arg("name", "g"),
    )
    .await
    .unwrap();
    cc.invoke_one(
        "wy/central/sys/history/g",
        "add_watch_path",
        arg(
            "path",
            "wy/central/downstream/edge/downstream/plant/downstream/pm/g0/p0",
        ),
    )
    .await
    .unwrap();
    let w = cc.meta("wy/central/sys/history/g/w1").await.unwrap();
    assert_eq!(
        w.attr_value("path"),
        Some(&Value::from("wy/plant/downstream/pm/g0/p0"))
    );
    assert!(c
        .invoke_one("wy/plant/sys", "get_permissions", none())
        .await
        .is_err());
    drop(vals);
    let _ = c.session().close().await;
    for tx in senders.into_iter().rev() {
        let _ = tx.send(());
    }
    for t in tasks.into_iter().rev() {
        t.await.unwrap().unwrap();
    }
}

/// Backlog item 6: the first queries of edge nodes from central, right
/// after the peer link comes up, all answer (no lost first query). The link
/// that counts is the one after edge's rebuild for central's signing keys,
/// and it is up once a query to edge answers, not when edge's token is back.
#[tokio::test(flavor = "multi_thread")]
async fn first_queries_across_peers_answer() {
    let key = ed25519_dalek::SigningKey::from_bytes(&SEED);
    let admin = hex::encode(key.verifying_key().to_bytes());
    let (c_dir, e_dir) = (temp_dir("fq-central"), temp_dir("fq-edge"));
    let (c_tcp, c_quic, e_tcp) = (free_port(), free_port(), free_port());
    let central = Config::from_json5(&format!(
        r#"{{ site: "central", data_dir: "{}", listen: ["tcp/127.0.0.1:{c_tcp}"],
              admin_keys: ["{admin}"],
              peers: {{ listen: "quic/127.0.0.1:{c_quic}", downstream: [{{ site: "edge" }}] }} }}"#,
        c_dir.display(),
    ))
    .unwrap();
    let up = upstream_entry("central", c_quic, &c_dir, "edge");
    let edge = Config::from_json5(&format!(
        r#"{{ site: "edge", data_dir: "{}", listen: ["tcp/127.0.0.1:{e_tcp}"],
              admin_keys: ["{admin}"],
              peers: {{ upstream: [{up}] }},
              links: {{ mock: {{ driver: "mock", params: {{ points: 2, rate_hz: 5, depth: 1, fanout: 1 }} }} }} }}"#,
        e_dir.display(),
    ))
    .unwrap();
    let exe: PathBuf = env!("CARGO_BIN_EXE_wyrmd").into();
    let central = open_daemon(central, exe.clone()).unwrap();
    let edge = open_daemon(edge, exe).unwrap();
    let edge_ctl = edge.control();
    let (c_stop, c_rx) = oneshot::channel::<()>();
    let (e_stop, e_rx) = oneshot::channel::<()>();
    let c_task = tokio::spawn(central.run_until(async {
        let _ = c_rx.await;
    }));
    let c = WyrmClient::new(loopback_session(c_tcp).await).with_timeout(Duration::from_secs(5));
    // Edge learns central's signing keys (ADR 0018) a poll after the peer link is up (≤ 10 s)
    // and rebuilds its router once for them (ADR 0006): the queries of that moment have no
    // answer. "First queries" are those after edge is back on its rebuilt router. Edge's
    // token is watched from central before edge runs, so no part of this is missed.
    let edge_token = c
        .session()
        .liveliness()
        .declare_subscriber("wy/edge/sys/broker")
        .history(true)
        .await
        .unwrap();
    let e_task = tokio::spawn(edge.run_until(async {
        let _ = e_rx.await;
    }));
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    let mut gone_with_keys = false;
    loop {
        let s = tokio::time::timeout_at(deadline, edge_token.recv_async())
            .await
            .expect("edge back after learning central's keys")
            .unwrap();
        let learned = edge_ctl.registry().signers.contains_key("central");
        match s.kind() {
            zenoh::sample::SampleKind::Delete if learned => gone_with_keys = true,
            zenoh::sample::SampleKind::Put if gone_with_keys => break,
            _ => {}
        }
    }
    drop(edge_token);
    // The token back is not yet a route to edge: central's router routes the tokens of a
    // router that has just connected about one tree computation (Zenoh's 100 ms debounce)
    // before it routes queries to it, and in that gap every query to edge ends at once with
    // no reply. Edge is reachable once a query to it answers: one outside the keys below,
    // so each of them still has its first query in the rounds.
    eventually("a query to edge answers from central", 15, || async {
        c.children("wy/edge/storage").await.ok()
    })
    .await;
    // every key once, in order, as an explorer opening the tree would
    let keys = [
        "wy/edge/sys",
        "wy/edge/sys/upstream",
        "wy/edge/sys/upstream/central",
        "wy/edge/sys/links",
        "wy/edge/sys/links/mock",
        "wy/edge/sys/history",
        "wy/edge/sys/packages",
        "wy/edge/sys/quarantine",
        "wy/edge/upstream",
        "wy/edge/upstream/central",
        "wy/edge/downstream/mock",
    ];
    let mut failed = Vec::new();
    for k in keys {
        let started = std::time::Instant::now();
        if let Err(e) = c.children(k).await {
            failed.push(format!("{k}: {e} after {:?}", started.elapsed()));
        }
    }
    let mut lists = Vec::new();
    for k in keys {
        match c.list(k).await {
            Ok(mut s) => lists.push(s.next().await.is_some()),
            Err(e) => failed.push(format!("list {k}: {e}")),
        }
    }
    assert!(failed.is_empty(), "first queries lost: {failed:#?}");
    assert!(lists.iter().all(|ok| *ok));
    let _ = c.session().close().await;
    let _ = c_stop.send(());
    let _ = e_stop.send(());
    e_task.await.unwrap().unwrap();
    c_task.await.unwrap().unwrap();
}

/// The route gap (backlog item 6, 2026-11-15) as a client above sees it.
/// Edge connects to central and reconnects once more after its rebuild for
/// central's signing keys; each time, central routes edge's tokens about one
/// tree computation before it routes queries to edge. A live list of
/// `wy/edge/downstream` open at central through all of it lists edge's link
/// only with the meta the link answered, never with an empty default; and
/// `downstream/edge/connected` turns true only when a query to edge answers
/// at once. The gap is not on every run (in a Linux container 13 of 66
/// reconnects showed it, on macOS none of 48): this test guards the rule,
/// the unit tests of `wyrm-client` and `wyrm-admin` prove it.
#[tokio::test(flavor = "multi_thread")]
async fn a_live_list_from_above_never_lists_an_empty_link() {
    use std::sync::Mutex;
    let key = ed25519_dalek::SigningKey::from_bytes(&SEED);
    let admin = hex::encode(key.verifying_key().to_bytes());
    let (c_dir, e_dir) = (temp_dir("gap-central"), temp_dir("gap-edge"));
    let (c_tcp, c_quic, e_tcp) = (free_port(), free_port(), free_port());
    let central = Config::from_json5(&format!(
        r#"{{ site: "central", data_dir: "{}", listen: ["tcp/127.0.0.1:{c_tcp}"],
              admin_keys: ["{admin}"],
              peers: {{ listen: "quic/127.0.0.1:{c_quic}", downstream: [{{ site: "edge" }}] }} }}"#,
        c_dir.display(),
    ))
    .unwrap();
    let up = upstream_entry("central", c_quic, &c_dir, "edge");
    let edge = Config::from_json5(&format!(
        r#"{{ site: "edge", data_dir: "{}", listen: ["tcp/127.0.0.1:{e_tcp}"],
              admin_keys: ["{admin}"],
              peers: {{ upstream: [{up}] }},
              links: {{ mock: {{ driver: "mock", params: {{ points: 2, rate_hz: 5, depth: 1, fanout: 1 }} }} }} }}"#,
        e_dir.display(),
    ))
    .unwrap();
    let exe: PathBuf = env!("CARGO_BIN_EXE_wyrmd").into();
    let central = open_daemon(central, exe.clone()).unwrap();
    let edge = open_daemon(edge, exe).unwrap();
    let edge_ctl = edge.control();
    let (c_stop, c_rx) = oneshot::channel::<()>();
    let (e_stop, e_rx) = oneshot::channel::<()>();
    let c_task = tokio::spawn(central.run_until(async {
        let _ = c_rx.await;
    }));
    let c = WyrmClient::new(loopback_session(c_tcp).await).with_timeout(Duration::from_secs(5));
    // central's own nodes answer once its admin runs
    eventually("central's peer node", 20, || async {
        c.meta("wy/central/downstream/edge").await.ok()
    })
    .await;

    // Everything is watched before edge runs, so no reconnect is missed.
    let mut list = c.list("wy/edge/downstream").await.unwrap();
    let events: Arc<Mutex<Vec<ListEvent>>> = Arc::default();
    let list_task = {
        let events = events.clone();
        tokio::spawn(async move {
            while let Some(ev) = list.next().await {
                events.lock().unwrap().push(ev);
            }
        })
    };
    let mut connected = c
        .subscribe("wy/central/downstream/edge/connected")
        .await
        .unwrap();
    // per `false → true`: did a query to edge sent at once answer?
    let probes: Arc<Mutex<Vec<Result<Duration, String>>>> = Arc::default();
    // every value of `connected` in the order central set it, each after its probe is done
    let values: Arc<Mutex<Vec<bool>>> = Arc::default();
    let probe_task = {
        let (probes, session) = (probes.clone(), c.session().clone());
        let values = values.clone();
        tokio::spawn(async move {
            let mut was = false;
            while let Some(ev) = connected.next().await {
                let ValEvent::Sample { sample, .. } = ev else {
                    continue;
                };
                let now = sample.v == Value::Bool(true);
                if now && !was {
                    let started = std::time::Instant::now();
                    let first = match session
                        .get("wy/edge/sys/~meta")
                        .consolidation(zenoh::query::ConsolidationMode::None)
                        .timeout(Duration::from_secs(3))
                        .await
                    {
                        Ok(r) => match r.recv_async().await {
                            Ok(reply) if reply.result().is_ok() => Ok(started.elapsed()),
                            Ok(_) => Err(format!("an error reply after {:?}", started.elapsed())),
                            Err(_) => Err(format!("no reply after {:?}", started.elapsed())),
                        },
                        Err(e) => Err(e.to_string()),
                    };
                    probes.lock().unwrap().push(first);
                }
                values.lock().unwrap().push(now);
                was = now;
            }
        })
    };

    let edge_token = c
        .session()
        .liveliness()
        .declare_subscriber("wy/edge/sys/broker")
        .history(true)
        .await
        .unwrap();
    // `connected` as it is before edge runs: the values after these are edge's
    let before = eventually("central's `connected` of edge", 20, || async {
        let n = values.lock().unwrap().len();
        (n > 0).then_some(n)
    })
    .await;
    let e_task = tokio::spawn(edge.run_until(async {
        let _ = e_rx.await;
    }));
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    let mut gone_with_keys = false;
    // Edge is there about 0.4 s before it rebuilds: on a loaded runner the first read of its
    // link, or the first probe behind `connected`, may have no answer by then. So the link
    // may not be listed, and `connected` may not be true, before the rebuild; both are a must
    // only after it, and each is judged in the order of its own stream, not by a clock.
    let mut gone = 0;
    loop {
        let s = tokio::time::timeout_at(deadline, edge_token.recv_async())
            .await
            .expect("edge back after learning central's keys")
            .unwrap();
        let learned = edge_ctl.registry().signers.contains_key("central");
        match s.kind() {
            zenoh::sample::SampleKind::Delete => {
                gone += 1;
                gone_with_keys |= learned;
            }
            zenoh::sample::SampleKind::Put if gone_with_keys => break,
            zenoh::sample::SampleKind::Put => {}
        }
    }
    drop(edge_token);
    // A mark in the list's own stream. Edge's new token came to this session after the old
    // tokens of its links went, and this `~meta` comes after it: when the list has added the
    // mark, it has taken the old tokens away, and with them every read from before the
    // rebuild (a read that ends later is not reported). So a link that is listed then, or
    // later, is listed by a read that edge answered after its rebuild.
    let mark = wyrm_core::NodeMeta {
        rev: Some(1),
        ..wyrm_core::NodeMeta::folder().display("mark")
    };
    c.session()
        .put(
            "wy/edge/downstream/mark/~meta",
            wyrm_core::codec::to_vec(&mark).unwrap(),
        )
        .await
        .unwrap();
    eventually("mock listed again after edge's rebuild", 30, || async {
        let evs = events.lock().unwrap();
        let marked = evs
            .iter()
            .any(|e| matches!(e, ListEvent::Added(ch) if ch.name == "mark"));
        let listed = evs.iter().rev().find_map(|e| match e {
            ListEvent::Added(ch) if ch.name == "mock" => Some(true),
            ListEvent::Removed(name) if name == "mock" => Some(false),
            _ => None,
        });
        (marked && listed == Some(true)).then_some(())
    })
    .await;
    // Central sets `connected` to false each time edge's token goes, also when it was false,
    // and to true only after a probe that started later. So a `true` after as many `false`
    // as edge went is of a probe that edge answered after its rebuild.
    eventually("connected after edge's rebuild", 30, || async {
        let values = values.lock().unwrap();
        let mut went = (before..values.len()).filter(|i| !values[*i]);
        went.nth(gone - 1)
            .is_some_and(|last| values[last..].contains(&true))
            .then_some(())
    })
    .await;

    let evs = events.lock().unwrap().clone();
    let listed: Vec<&wyrm_client::Child> = evs
        .iter()
        .flat_map(|e| match e {
            ListEvent::Refreshed(kids) => kids.iter().collect(),
            ListEvent::Added(ch) | ListEvent::Changed(ch) => vec![ch],
            _ => vec![],
        })
        .collect();
    assert!(!listed.is_empty(), "{evs:#?}");
    for ch in listed {
        assert_ne!(ch.meta, wyrm_core::NodeMeta::default(), "{evs:#?}");
        assert!(
            // a link's own meta has its `rev`; the empty default has none
            ch.meta.rev.is_some(),
            "a link listed without the meta it answered: {ch:?}"
        );
    }
    let probes = probes.lock().unwrap().clone();
    assert!(
        probes.iter().all(|p| p.is_ok()),
        "`connected` true before queries reach edge: {probes:?}"
    );

    list_task.abort();
    probe_task.abort();
    let _ = c.session().close().await;
    let _ = c_stop.send(());
    let _ = e_stop.send(());
    e_task.await.unwrap().unwrap();
    c_task.await.unwrap().unwrap();
}

/// Downstream brokers come in as DSA links do (ADR 0015). No peers in
/// either `wyrmd.json5` (central has `peers.listen` and `peers.enroll`).
/// The edge adds central (Add Upstream Connection), asks for its
/// certificate and waits in central's quarantine with its key's SHA-256;
/// another key for that name only counts; Authorize lets it in. Deauthorize
/// holds it (its certificate still connects, gets nothing; the name never
/// becomes an upstream); Authorize again. A token admits at once (once);
/// `allow_all_links` admits a broker whose relayed sites are free.
#[tokio::test(flavor = "multi_thread")]
async fn runtime_peers_over_quic() {
    let key = ed25519_dalek::SigningKey::from_bytes(&SEED);
    let admin = hex::encode(key.verifying_key().to_bytes());
    // an admin key of central alone: the edge trusts it only as central's (step 9)
    let central_only = ed25519_dalek::SigningKey::from_bytes(&[77; 32]);
    let central_admin = hex::encode(central_only.verifying_key().to_bytes());
    let (c_dir, e_dir) = (temp_dir("rt-central"), temp_dir("rt-edge"));
    let (c_tcp, c_quic, c_enroll, e_tcp) = (free_port(), free_port(), free_port(), free_port());
    let central = Config::from_json5(&format!(
        r#"{{ site: "central", data_dir: "{}", listen: ["tcp/127.0.0.1:{c_tcp}"],
              admin_keys: ["{admin}", "{central_admin}"],
              peers: {{ listen: "quic/127.0.0.1:{c_quic}", enroll: "quic/127.0.0.1:{c_enroll}" }} }}"#,
        c_dir.display()
    ))
    .unwrap();
    let edge = Config::from_json5(&format!(
        r#"{{ site: "edge", data_dir: "{}", listen: ["tcp/127.0.0.1:{e_tcp}"],
              admin_keys: ["{admin}"], {MOCK} }}"#,
        e_dir.display()
    ))
    .unwrap();
    let exe: PathBuf = env!("CARGO_BIN_EXE_wyrmd").into();
    let central = open_daemon(central, exe.clone()).unwrap();
    let edge = open_daemon(edge, exe).unwrap();
    let (c_ctl, e_ctl) = (central.control(), edge.control());
    let (c_stop, c_rx) = oneshot::channel::<()>();
    let (e_stop, e_rx) = oneshot::channel::<()>();
    let c_task = tokio::spawn(central.run_until(async {
        let _ = c_rx.await;
    }));
    let e_task = tokio::spawn(edge.run_until(async {
        let _ = e_rx.await;
    }));
    // both start in the background: a loaded host takes more than a session's 5 s for that
    up_on(c_tcp, "central").await;
    up_on(e_tcp, "edge").await;
    // a fresh client per try: every peer change rebuilds that router
    let client = |port: u16, site: &'static str| {
        let key = key.clone();
        async move {
            WyrmClient::new(loopback_session(port).await)
                .with_tokens(Arc::new(SigningTokens::new(key, site)))
                .with_timeout(Duration::from_secs(3))
        }
    };
    let args = |pairs: &[(&str, Value)]| {
        Value::Map(
            pairs
                .iter()
                .map(|(k, v)| (k.to_string(), v.clone()))
                .collect(),
        )
    };
    let text = |v: Option<Value>| match v {
        Some(Value::Str(s)) => s,
        other => panic!("{other:?}"),
    };
    let edge_seen = |what: &'static str| {
        eventually(what, 20, move || async move {
            let c = client(c_tcp, "edge").await;
            let ch = c.children("wy/edge/downstream").await.ok()?;
            ch.iter().any(|c| c.name == "mock").then_some(())
        })
    };
    let edge_gone = |what: &'static str| {
        eventually(what, 20, move || async move {
            let c = client(c_tcp, "edge").await;
            match c.children("wy/edge/downstream").await {
                Ok(ch) if !ch.is_empty() => None,
                _ => Some(()),
            }
        })
    };
    // A broker admitted at once changes central's ACL: central rebuilds its router 300 ms
    // after the answer (ADR 0006), and a request that meets the rebuild ends with no reply,
    // `link stopped` or `driver stopped`. So the next request waits for the new router (its
    // token watched from before the admission) and for a read there to answer.
    let central_rebuilt = |watch: BrokerWatch, what: &'static str| async move {
        watch.rebuilt(what).await;
        eventually(what, 20, || async {
            let c = client(c_tcp, "central").await;
            c.meta("wy/central/sys").await.ok().map(|_| c)
        })
        .await
    };
    let ca = std::fs::read_to_string(c_dir.join("pki/ca.pem")).unwrap();
    let enroll_url = format!("quic/127.0.0.1:{c_enroll}");
    // A broker without a session of its own: one request on the enrollment
    // endpoint, as a downstream broker sends it.
    let ask_with = |site: &'static str,
                    key: Option<String>,
                    token: Option<String>,
                    via: &'static [&'static str]| {
        let (ca_file, url) = (c_dir.join("pki/ca.pem"), enroll_url.clone());
        async move {
            let key = match key {
                Some(k) => k,
                None => wyrm_admin::secret::new_broker_key().unwrap().0.to_string(),
            };
            let csr = wyrm_admin::secret::broker_csr(site, &key).unwrap();
            let mut zc = zenoh::Config::default();
            zc.insert_json5("mode", r#""client""#).unwrap();
            zc.insert_json5("connect/endpoints", &format!(r#"["{url}"]"#))
                .unwrap();
            zc.insert_json5("scouting/multicast/enabled", "false")
                .unwrap();
            zc.insert_json5(
                "transport/link/tls",
                &serde_json::json!({ "root_ca_certificate": ca_file, "enable_mtls": false })
                    .to_string(),
            )
            .unwrap();
            let s = zenoh::open(zc).await.unwrap();
            let mut a = vec![
                ("site".to_string(), Value::from(site)),
                ("csr".to_string(), Value::from(csr.as_str())),
                (
                    "via".to_string(),
                    Value::Array(via.iter().map(|v| Value::from(*v)).collect()),
                ),
            ];
            if let Some(t) = token {
                a.push(("token".to_string(), Value::from(t.as_str())));
            }
            let r = WyrmClient::new(s.clone())
                .with_timeout(Duration::from_secs(3))
                .invoke_one(
                    "wy/central/sys",
                    "enroll",
                    Value::Map(a.into_iter().collect()),
                )
                .await;
            let _ = s.close().await;
            r
        }
    };
    let ask = |site: &'static str, token: Option<String>, via: &'static [&'static str]| {
        ask_with(site, None, token, via)
    };
    let status = |r: &Result<Option<Value>, wyrm_client::ClientError>| match r {
        Ok(Some(Value::Map(m))) => match m.get("status") {
            Some(Value::Str(s)) => s.clone(),
            other => format!("{other:?}"),
        },
        other => format!("{other:?}"),
    };

    // 1. The edge adds central: wrong inputs are refused.
    let e = client(e_tcp, "edge").await;
    let up_add = |ca: &str, url: &str, token: Option<&str>| {
        let mut a = vec![
            ("name", Value::from("central")),
            ("url", Value::from(url)),
            ("ca", Value::from(ca)),
        ];
        if let Some(t) = token {
            a.push(("token", Value::from(t)));
        }
        args(&a)
    };
    for (ca, url, why) in [
        ("not a pem", enroll_url.as_str(), "CA"),
        (ca.as_str(), "tcp/127.0.0.1:1", "url"),
    ] {
        let err = e
            .invoke_one("wy/edge/sys/upstream", "add", up_add(ca, url, None))
            .await
            .expect_err(why);
        assert!(err.is(wyrm_core::Status::InvalidParameter), "{why}: {err}");
    }
    e.invoke_one(
        "wy/edge/sys/upstream",
        "add",
        up_add(&ca, &enroll_url, None),
    )
    .await
    .expect("add the upstream");

    // 2. It waits in central's quarantine, the same key on both sides.
    // The request is in the registry before `sys/quarantine/edge` is declared from it.
    let q = eventually("the edge waits in quarantine", 20, || async {
        c_ctl
            .registry()
            .enrollments
            .contains_key("edge")
            .then_some(())?;
        let c = client(c_tcp, "central").await;
        c.meta("wy/central/sys/quarantine/edge").await.ok()
    })
    .await;
    let e = client(e_tcp, "edge").await;
    let edge_key = text(last_val(&e, "wy/edge/sys/upstream/central/key").await);
    let c = client(c_tcp, "central").await;
    assert_eq!(q.attr_value("kind"), Some(&Value::Str("broker".into())));
    assert_eq!(q.attr_value("key"), Some(&Value::Str(edge_key.clone())));
    eventually("the edge shows it waits", 20, || async {
        let e = client(e_tcp, "edge").await;
        let s = text(last_val(&e, "wy/edge/sys/upstream/central/status").await);
        s.starts_with("pending").then_some(())
    })
    .await;
    // another key for a waiting name: refused, counted (in memory: shown,
    // not written), never swapped in
    for _ in 0..2 {
        assert_eq!(status(&ask("edge", None, &[]).await), "refused");
    }
    let waiting = c_ctl.registry().enrollments["edge"].clone();
    assert_eq!(
        (waiting.key_sha256.as_str(), waiting.conflicts),
        (edge_key.as_str(), 0)
    );
    let q = c.meta("wy/central/sys/quarantine/edge").await.unwrap();
    assert_eq!(q.attr_value("conflicts"), Some(&Value::UInt(2)));
    // polls of a waiting request write nothing after the first
    let (cell_key, _) = wyrm_admin::secret::new_broker_key().unwrap();
    for _ in 0..3 {
        let r = ask_with("cell5", Some(cell_key.to_string()), None, &[]).await;
        assert_eq!(status(&r), "pending");
    }
    assert_eq!(c_ctl.registry().quarantine["broker:cell5"].attempts, 1);

    // 3. Authorize, bound to the key the administrator compared: another
    // key is refused; with it the edge gets its certificate and connects.
    let wrong = c
        .invoke_one(
            "wy/central/sys/quarantine/edge",
            "approve",
            args(&[("key", Value::from("00"))]),
        )
        .await;
    assert!(wrong.is_err(), "authorize with another key");
    c.invoke_one(
        "wy/central/sys/quarantine/edge",
        "approve",
        args(&[("key", Value::from(edge_key.as_str()))]),
    )
    .await
    .expect("authorize");
    // The edge rebuilds its router twice: for the certificate, and once connected for
    // central's signing keys (ADR 0018), which it asks for until it has them. A request
    // to the edge that meets either rebuild has no answer. The second can follow the first
    // within a second, too close for a client of the edge to see two (its session comes
    // back after 1, 2, 4 s), so the wait is for what the second brings: a key of central
    // alone writes on the edge.
    let above = |key: ed25519_dalek::SigningKey| async move {
        WyrmClient::new(loopback_session(c_tcp).await)
            .with_tokens(Arc::new(SigningTokens::new(key, "edge")))
            .with_timeout(Duration::from_secs(3))
    };
    eventually("edge's rebuild for central's signing keys", 90, || async {
        e_ctl
            .registry()
            .signers
            .contains_key("central")
            .then_some(())?;
        above(central_only.clone())
            .await
            .set("wy/edge/downstream/mock/g0/p0", 0.0)
            .await
            .ok()
    })
    .await;
    let e_watch = BrokerWatch::at(loopback_session(e_tcp).await, "edge").await;
    edge_seen("edge links seen from central").await;
    let e = client(e_tcp, "edge").await;
    let mut shown: Vec<String> = e
        .children("wy/edge/sys/upstream/central")
        .await
        .unwrap()
        .into_iter()
        .map(|c| c.name)
        .collect();
    shown.sort();
    assert_eq!(
        shown,
        [
            "allow_config",
            "allow_flow_config",
            "ca",
            "certificate",
            "enabled",
            "key",
            "status",
            "url"
        ]
    );
    assert_eq!(
        text(last_val(&e, "wy/edge/sys/upstream/central/status").await),
        "issued"
    );
    let summary = text(last_val(&e, "wy/edge/sys/upstream/central/certificate").await);
    assert!(
        summary.starts_with("broker:edge, valid until "),
        "{summary}"
    );
    assert!(!format!("{:?}", e_ctl.registry()).contains("PRIVATE KEY"));
    assert_eq!(c_ctl.registry().peers["edge"].key_sha256, edge_key);

    // 4. Disabled: the edge drops the connection; enabled: back. Each rebuilds the edge.
    e.set("wy/edge/sys/upstream/central/enabled", false)
        .await
        .unwrap();
    e_watch.rebuilt("edge's rebuild after disable").await;
    edge_gone("edge gone from central").await;
    let e = client(e_tcp, "edge").await;
    e.set("wy/edge/sys/upstream/central/enabled", true)
        .await
        .unwrap();
    e_watch.rebuilt("edge's rebuild after enable").await;
    edge_seen("edge back after enable").await;

    // 5. Deauthorize (a downstream broker is in its list): held.
    let c = client(c_tcp, "central").await;
    c.invoke_one(
        "wy/central/sys/quarantine",
        "deauthorize",
        args(&[("link", Value::from("edge"))]),
    )
    .await
    .expect("deauthorize the edge");
    assert!(c_ctl.registry().held.contains("broker:edge"));
    edge_gone("deauthorized edge gone from central").await;
    eventually("the edge's sessions land in quarantine", 20, || async {
        let q = c_ctl.registry().quarantine.get("broker:edge").cloned()?;
        (q.attempts > 0).then_some(())
    })
    .await;
    let c = client(c_tcp, "central").await;
    let err = c
        .invoke_one(
            "wy/central/sys/upstream",
            "add",
            args(&[
                ("name", Value::from("edge")),
                ("url", Value::from(enroll_url.as_str())),
                ("ca", Value::from(ca.as_str())),
            ]),
        )
        .await
        .expect_err("an issued name is never an upstream");
    assert!(err.to_string().contains("downstream broker"), "{err}");
    c.invoke_one(
        "wy/central/sys/quarantine/edge",
        "approve",
        args(&[("key", Value::from(edge_key.as_str()))]),
    )
    .await
    .expect("authorize again");
    edge_seen("edge back after Authorize").await;

    // 6. A token admits at once, once.
    let c = client(c_tcp, "central").await;
    // `count` is whole: 0.5 was read as 0, which means no limit (review 2026-11-16)
    for bad in [0.5, 1.5, -1.0, f64::NAN] {
        assert!(
            c.invoke_one(
                "wy/central/sys/tokens",
                "add",
                args(&[("count", Value::Float(bad))]),
            )
            .await
            .is_err(),
            "count {bad}"
        );
    }
    assert!(c_ctl.registry().tokens.is_empty(), "no token made");
    let token = match c
        .invoke_one(
            "wy/central/sys/tokens",
            "add",
            args(&[("count", Value::UInt(1))]),
        )
        .await
        .unwrap()
    {
        Some(Value::Map(m)) => text(m.get("token").cloned()),
        other => panic!("{other:?}"),
    };
    assert!(!format!("{:?}", c_ctl.registry()).contains(&token));
    let watch = BrokerWatch::at(loopback_session(c_tcp).await, "central").await;
    let r = ask("plant", Some(token.clone()), &[]).await;
    assert_eq!(status(&r), "issued");
    assert!(c_ctl.registry().peers.contains_key("plant"));
    assert!(c_ctl.registry().tokens.is_empty(), "used up");
    let c = central_rebuilt(watch, "the rebuild after plant was admitted").await;
    assert_eq!(status(&ask("cell", Some(token), &[]).await), "pending");

    // 7. allow_all_links admits a broker by itself; one that names relayed sites waits for
    //    Authorize, where an administrator sees them (review ADM-2).
    c.set("wy/central/sys/allow_all_links", true).await.unwrap();
    let watch = BrokerWatch::at(loopback_session(c_tcp).await, "central").await;
    assert_eq!(status(&ask("cell2", None, &[]).await), "issued");
    assert!(c_ctl.registry().peers["cell2"].via.is_empty());
    let c = central_rebuilt(watch, "the rebuild after cell2 was admitted").await;
    assert_eq!(status(&ask("cell4", None, &["far"]).await), "pending");
    assert!(!c_ctl.registry().peers.contains_key("cell4"));
    assert_eq!(status(&ask("cell3", None, &["edge"]).await), "pending");
    let many: &'static [&'static str] = &[
        "v0", "v1", "v2", "v3", "v4", "v5", "v6", "v7", "v8", "v9", "v10", "v11", "v12", "v13",
        "v14", "v15", "v16",
    ];
    assert!(
        ask("cell6", None, many).await.is_err(),
        "at most 16 relayed sites"
    );
    c.set("wy/central/sys/allow_all_links", false)
        .await
        .unwrap();

    let e_audit = e_ctl.audit_tail(50);
    for op in ["peer_add", "peer_enable", "peer_cert"] {
        assert!(
            e_audit.iter().any(|r| r.op.name() == op),
            "edge audit has {op}"
        );
    }
    let c_audit = c_ctl.audit_tail(100);
    for op in [
        "quarantine",
        "approve",
        "deauthorize",
        "enroll_token",
        "auto_install",
    ] {
        assert!(
            c_audit.iter().any(|r| r.op.name() == op),
            "central audit has {op}"
        );
    }
    // 8. allow_config at runtime (ADR 0018): edge lets central run its sys
    //    actions once it rebuilds.
    let from_central = || async {
        client(c_tcp, "edge")
            .await
            .invoke_one("wy/edge/sys", "get_permissions", args(&[]))
            .await
    };
    assert!(from_central().await.is_err(), "not allowed yet");
    client(e_tcp, "edge")
        .await
        .set("wy/edge/sys/upstream/central/allow_config", true)
        .await
        .expect("allow_config");
    assert!(e_ctl.registry().peers["central"].allow_config);
    eventually("central runs an edge sys action", 30, || async {
        from_central().await.ok()
    })
    .await;

    // 9. allow_flow_config (ADR 0075) is set on the broker itself: a key of central that the
    //    edge trusts at config through allow_config (a LimitedKey, not one of the edge's own
    //    admin keys) runs a sys action there but cannot set it
    eventually("central's other admin key reaches the edge", 30, || async {
        above(central_only.clone())
            .await
            .invoke_one("wy/edge/sys", "get_permissions", args(&[]))
            .await
            .ok()
    })
    .await;
    let err = above(central_only.clone())
        .await
        .set("wy/edge/sys/upstream/central/allow_flow_config", true)
        .await
        .expect_err("allow_flow_config from above");
    assert!(err.is(wyrm_core::Status::PermissionDenied), "{err}");
    assert!(!e_ctl.registry().peers["central"].allow_flow_config);
    // the edge's own administrator sets it: stored, audited, the edge rebuilds
    let e_watch = BrokerWatch::at(loopback_session(e_tcp).await, "edge").await;
    client(e_tcp, "edge")
        .await
        .set("wy/edge/sys/upstream/central/allow_flow_config", true)
        .await
        .expect("allow_flow_config on the edge");
    assert!(e_ctl.registry().peers["central"].allow_flow_config);
    assert!(e_ctl
        .audit_tail(20)
        .iter()
        .any(|r| r.op.name() == "peer_allow_flow_config"));
    e_watch
        .rebuilt("edge's rebuild after allow_flow_config")
        .await;
    let e = eventually("the edge answers after its rebuild", 20, || async {
        let e = client(e_tcp, "edge").await;
        e.meta("wy/edge/sys").await.ok().map(|_| e)
    })
    .await;
    assert_eq!(
        last_val(&e, "wy/edge/sys/upstream/central/allow_flow_config").await,
        Some(Value::Bool(true))
    );

    e.invoke_one("wy/edge/sys/upstream/central", "remove", args(&[]))
        .await
        .expect("remove");
    assert!(e_ctl.registry().peers.is_empty());
    assert!(!e_dir.join("pki/peers/central.key").exists());

    let _ = c_stop.send(());
    let _ = e_stop.send(());
    c_task.await.unwrap().unwrap();
    e_task.await.unwrap().unwrap();
    drop((c_ctl, e_ctl));

    // The operator moves the runtime downstream into wyrmd.json5: the config
    // wins, the registry entry goes, and the router (no repeated ACL ids)
    // starts.
    let central = Config::from_json5(&format!(
        r#"{{ site: "central", data_dir: "{}", listen: ["tcp/127.0.0.1:{c_tcp}"],
              admin_keys: ["{admin}"], peers: {{ listen: "quic/127.0.0.1:{c_quic}",
              downstream: [{{ site: "edge" }}] }} }}"#,
        c_dir.display(),
    ))
    .unwrap();
    let central = open_daemon(central, env!("CARGO_BIN_EXE_wyrmd").into()).unwrap();
    let c_ctl = central.control();
    assert!(!c_ctl.registry().peers.contains_key("edge"), "json5 wins");
    assert_eq!(
        c_ctl.peers().downstream.first().map(String::as_str),
        Some("edge")
    );
    let (c_stop, c_rx) = oneshot::channel::<()>();
    let c_task = tokio::spawn(central.run_until(async {
        let _ = c_rx.await;
    }));
    eventually("central up with edge from json5", 10, || async {
        let c = client(c_tcp, "central").await;
        c.meta("wy/central/downstream/edge").await.ok()
    })
    .await;
    let _ = c_stop.send(());
    c_task.await.unwrap().unwrap();
}

/// The enrollment listener (ADR 0015): server-auth TLS only. A session
/// there without a client certificate may ask `sys/~act/enroll` and get the
/// reply, nothing else: no other query, subscription or put.
#[tokio::test(flavor = "multi_thread")]
async fn enroll_listener_reaches_one_key() {
    let (c_dir, c_tcp, c_quic, c_enroll) =
        (temp_dir("enroll"), free_port(), free_port(), free_port());
    let central = Config::from_json5(&format!(
        r#"{{ site: "central", data_dir: "{}", listen: ["tcp/127.0.0.1:{c_tcp}"],
              peers: {{ listen: "quic/127.0.0.1:{c_quic}", enroll: "quic/127.0.0.1:{c_enroll}" }},
              {MOCK} }}"#,
        c_dir.display()
    ))
    .unwrap();
    let (c_stop, c_task) = spawn_daemon(central);
    let local = loopback_session(c_tcp).await;
    eventually("central up", 10, || async {
        (!replies(&local, "wy/central/sys/~meta").await.is_empty()).then_some(())
    })
    .await;

    let mut zc = zenoh::Config::default();
    zc.insert_json5("mode", r#""client""#).unwrap();
    zc.insert_json5(
        "connect/endpoints",
        &format!(r#"["quic/127.0.0.1:{c_enroll}"]"#),
    )
    .unwrap();
    zc.insert_json5("scouting/multicast/enabled", "false")
        .unwrap();
    zc.insert_json5(
        "transport/link/tls",
        &serde_json::json!({
            "root_ca_certificate": c_dir.join("pki/ca.pem"),
            "enable_mtls": false,
        })
        .to_string(),
    )
    .unwrap();
    let anon = zenoh::open(zc).await.unwrap();
    // the one key: the admin answers (here an error: no such action yet)
    assert!(
        !replies(&anon, "wy/central/sys/~act/enroll")
            .await
            .is_empty(),
        "enroll query answered"
    );
    for key in [
        "wy/central/sys/~meta",
        "wy/central/downstream/**",
        "wy/central/downstream/mock/~meta",
        "wy/central/sys/~act/hello",
    ] {
        assert_eq!(replies(&anon, key).await, Vec::<String>::new(), "{key}");
    }
    let (seen, control) = tokio::join!(
        samples(&anon, "wy/central/downstream/**", 2),
        samples(&local, "wy/central/downstream/**", 2)
    );
    assert!(!control.is_empty(), "control: the mock publishes");
    assert_eq!(
        seen,
        Vec::<String>::new(),
        "no samples without a certificate"
    );
    let watch = local
        .declare_subscriber("wy/central/downstream/mock/forged/**")
        .await
        .unwrap();
    anon.put("wy/central/downstream/mock/forged/~val", "x")
        .await
        .unwrap();
    let forged = tokio::time::timeout(Duration::from_secs(1), watch.recv_async()).await;
    assert!(forged.is_err(), "a put without a certificate arrived");

    let _ = anon.close().await;
    let _ = local.close().await;
    let _ = c_stop.send(());
    c_task.await.unwrap().unwrap();
}

/// Issue #162: an ACL rebuild that meets enrollments in flight. A broker admitted by a
/// token rebuilds central's router (ADR 0006) while other brokers keep asking on
/// `peers.enroll`; those may fail during the rebuild. The rebuild waits for the
/// enrollment port as for the peers' (#145), so the listener is back after it, and a
/// second broker admitted by a token is issued its certificate.
#[tokio::test(flavor = "multi_thread")]
async fn enroll_listener_is_back_after_a_rebuild_during_enrollments() {
    let key = ed25519_dalek::SigningKey::from_bytes(&SEED);
    let admin = hex::encode(key.verifying_key().to_bytes());
    let (c_dir, c_tcp, c_quic, c_enroll) = (
        temp_dir("enroll-rebuild"),
        free_port(),
        free_port(),
        free_port(),
    );
    let central = Config::from_json5(&format!(
        r#"{{ site: "central", data_dir: "{}", listen: ["tcp/127.0.0.1:{c_tcp}"],
              admin_keys: ["{admin}"],
              peers: {{ listen: "quic/127.0.0.1:{c_quic}", enroll: "quic/127.0.0.1:{c_enroll}" }} }}"#,
        c_dir.display()
    ))
    .unwrap();
    let (c_stop, c_task) = spawn_daemon(central);
    up_on(c_tcp, "central").await;
    let client = || {
        let key = key.clone();
        async move {
            WyrmClient::new(loopback_session(c_tcp).await)
                .with_tokens(Arc::new(SigningTokens::new(key, "central")))
                .with_timeout(Duration::from_secs(3))
        }
    };
    let new_token = || async {
        eventually("a token", 30, || async {
            let args = Value::Map(BTreeMap::from([("count".to_owned(), Value::UInt(1))]));
            match client()
                .await
                .invoke_one("wy/central/sys/tokens", "add", args)
                .await
            {
                Ok(Some(Value::Map(m))) => match m.get("token") {
                    Some(Value::Str(t)) => Some(t.clone()),
                    _ => None,
                },
                _ => None,
            }
        })
        .await
    };
    let ca_file = c_dir.join("pki/ca.pem");
    // a downstream broker: its site and a request for its own new key
    let broker = |site: &str| {
        let key = wyrm_admin::secret::new_broker_key().unwrap().0.to_string();
        (
            site.to_owned(),
            wyrm_admin::secret::broker_csr(site, &key).unwrap(),
        )
    };
    // one request on the enrollment endpoint, as a downstream broker sends it
    let ask = move |(site, csr): (String, String), token: Option<String>| {
        let ca_file = ca_file.clone();
        async move {
            let mut zc = zenoh::Config::default();
            zc.insert_json5("mode", r#""client""#).unwrap();
            zc.insert_json5(
                "connect/endpoints",
                &format!(r#"["quic/127.0.0.1:{c_enroll}"]"#),
            )
            .unwrap();
            zc.insert_json5("scouting/multicast/enabled", "false")
                .unwrap();
            zc.insert_json5(
                "transport/link/tls",
                &serde_json::json!({ "root_ca_certificate": ca_file, "enable_mtls": false })
                    .to_string(),
            )
            .unwrap();
            let s = zenoh::open(zc).await.ok()?;
            let mut a = BTreeMap::from([
                ("site".to_owned(), Value::from(site.as_str())),
                ("csr".to_owned(), Value::from(csr.as_str())),
                ("via".to_owned(), Value::Array(Vec::new())),
            ]);
            if let Some(t) = token {
                a.insert("token".to_owned(), Value::from(t.as_str()));
            }
            let r = WyrmClient::new(s.clone())
                .with_timeout(Duration::from_secs(3))
                .invoke_one("wy/central/sys", "enroll", Value::Map(a))
                .await;
            let _ = s.close().await;
            match r {
                Ok(Some(Value::Map(m))) => match m.get("status") {
                    Some(Value::Str(s)) => Some(s.clone()),
                    _ => None,
                },
                _ => None,
            }
        }
    };

    let token = new_token().await;
    let watch = BrokerWatch::at(loopback_session(c_tcp).await, "central").await;
    // enrollments in flight across the rebuild: four brokers, each with its own key, ask
    // in turn until it is over. A repeat with the same key is a poll, never a new row, so
    // the waiting brokers stay four (the registry holds at most `MAX_ENROLLMENTS`).
    let waiting: Vec<(String, String)> = (0..4).map(|i| broker(&format!("wait{i}"))).collect();
    let stop_asking = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let asking = {
        let (stop, ask, waiting) = (stop_asking.clone(), ask.clone(), waiting.clone());
        tokio::spawn(async move {
            let mut n = 0usize;
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                let _ = ask(waiting[n % waiting.len()].clone(), None).await;
                n += 1;
            }
            n
        })
    };
    assert_eq!(
        ask(broker("plant"), Some(token)).await.as_deref(),
        Some("issued")
    );
    watch.rebuilt("the rebuild after plant was admitted").await;
    stop_asking.store(true, std::sync::atomic::Ordering::Relaxed);
    let tries = asking.await.unwrap();
    assert!(tries > 0, "enrollments ran during the rebuild");

    // the listener is back: a waiting broker's poll answers, a second token admits
    eventually("enroll listener back", 30, || async {
        (ask(waiting[0].clone(), None).await.as_deref() == Some("pending")).then_some(())
    })
    .await;
    let token = new_token().await;
    assert_eq!(
        ask(broker("cell"), Some(token)).await.as_deref(),
        Some("issued")
    );
    let _ = c_stop.send(());
    c_task.await.unwrap().unwrap();
}

/// Runs one daemon until the returned sender fires.
fn spawn_daemon(
    cfg: Config,
) -> (
    oneshot::Sender<()>,
    tokio::task::JoinHandle<Result<(), wyrmd::Error>>,
) {
    let d = open_daemon(cfg, env!("CARGO_BIN_EXE_wyrmd").into()).unwrap();
    let (tx, rx) = oneshot::channel::<()>();
    let task = tokio::spawn(async move {
        let r = d
            .run_until(async {
                let _ = rx.await;
            })
            .await;
        // A test that fails to connect shows why the broker is gone (for
        // example a listener port in use) next to its own panic.
        if let Err(e) = &r {
            eprintln!("wyrmd ended with an error: {e}");
        }
        r
    });
    (tx, task)
}

/// Ok replies to `get key` within 2 s.
/// Until the broker of `site` on loopback `port` answers a read of its `sys` (a daemon
/// spawned by the test starts in the background).
async fn up_on(port: u16, site: &str) {
    eventually(&format!("{site} up"), 60, || async {
        let mut zc = zenoh::Config::default();
        zc.insert_json5("mode", r#""client""#).unwrap();
        zc.insert_json5("connect/endpoints", &format!(r#"["tcp/127.0.0.1:{port}"]"#))
            .unwrap();
        zc.insert_json5("scouting/multicast/enabled", "false")
            .unwrap();
        let s = zenoh::open(zc).await.ok()?;
        let up = !replies(&s, &format!("wy/{site}/sys/~meta"))
            .await
            .is_empty();
        let _ = s.close().await;
        up.then_some(())
    })
    .await;
}

/// ADR 0007 boundaries between real brokers (T12):
/// 1. the upstream reads `downstream/**` and `sys/**` (`~meta`, `~val`) of the
///    downstream site, never a `sys` action (owner decision 2026-10-22);
/// 2. the upstream's commands reach the edge's devices (ADR 0018) with a
///    token the edge trusts, never its `sys` without `allow_config`;
/// 3. the downstream cannot write or query outside its own `wy/<edge>/**`;
/// 4. a broker with a certificate from an untrusted CA cannot join, even
///    with a configured site name (`broker:edge`);
/// 5. a certificate of central's own CA for a link name (not `broker:*`)
///    over QUIC gets nothing and is not quarantined (ADR 0015).
#[tokio::test(flavor = "multi_thread")]
async fn two_brokers_isolation() {
    let key = ed25519_dalek::SigningKey::from_bytes(&SEED);
    let admin = hex::encode(key.verifying_key().to_bytes());
    let (c_dir, e_dir, r_dir) = (
        temp_dir("iso-central"),
        temp_dir("iso-edge"),
        temp_dir("iso-rogue"),
    );
    let (c_tcp, c_quic, e_tcp, r_tcp) = (free_port(), free_port(), free_port(), free_port());
    let central = Config::from_json5(&format!(
        r#"{{
            site: "central",
            data_dir: "{}",
            listen: ["tcp/127.0.0.1:{c_tcp}"],
            admin_keys: ["{admin}"],
            peers: {{
                listen: "quic/127.0.0.1:{c_quic}",
                downstream: [{{ site: "edge" }}],
            }},
        }}"#,
        c_dir.display(),
    ))
    .unwrap();
    // The edge runs `dev` so a loopback client there may publish and query
    // anything: the only thing that stops it is the central broker's ACL.
    // `id`: the certificate it connects with, `<dir>/<id>.{pem,key}`.
    let edge_cfg = |dir: &std::path::Path, port: u16, link: &str, id: &std::path::Path| {
        Config::from_json5(&format!(
            r#"{{
                site: "edge",
                profile: "dev",
                data_dir: "{}",
                listen: ["tcp/127.0.0.1:{port}"],
                admin_keys: ["{admin}"],
                metrics_interval_ms: 200,
                peers: {{
                    upstream: [{{ site: "central", endpoint: "quic/127.0.0.1:{c_quic}", ca: "{}",
                                  cert: "{}.pem", key: "{}.key" }}],
                }},
                links: {{ {link}: {{ driver: "mock", params: {{ points: 2, rate_hz: 20, depth: 1, fanout: 2 }} }} }},
            }}"#,
            dir.display(),
            c_dir.join("pki/ca.pem").display(),
            id.display(),
            id.display(),
        ))
        .unwrap()
    };
    // Central first: opening it issues the edge's certificate.
    let exe: PathBuf = env!("CARGO_BIN_EXE_wyrmd").into();
    let central = open_daemon(central, exe.clone()).unwrap();
    let c_ctl = central.control();
    let issued = c_dir.join("peers/edge/broker");
    let edge = open_daemon(edge_cfg(&e_dir, e_tcp, "mock", &issued), exe).unwrap();
    let (c_stop, c_rx) = oneshot::channel::<()>();
    let (e_stop, e_rx) = oneshot::channel::<()>();
    let c_task = tokio::spawn(central.run_until(async {
        let _ = c_rx.await;
    }));
    let e_task = tokio::spawn(edge.run_until(async {
        let _ = e_rx.await;
    }));

    let cs = loopback_session(c_tcp).await;
    let c = WyrmClient::new(cs.clone())
        .with_tokens(Arc::new(SigningTokens::new(key.clone(), "edge")))
        .with_timeout(Duration::from_secs(3));
    eventually("edge links seen from central", 15, || {
        let c = &c;
        async move { (!c.children("wy/edge/downstream").await.ok()?.is_empty()).then_some(()) }
    })
    .await;

    // 1. downstream/** and sys/** are readable from central (~meta, ~val), sys
    //    actions and any other suffix are not.
    assert!(
        !replies(&cs, "wy/edge/downstream/mock/**/~meta")
            .await
            .is_empty(),
        "control: central reads the edge's downstream/**"
    );
    assert!(
        !replies(&cs, "wy/edge/sys/**/~meta").await.is_empty(),
        "central reads the edge's sys/** (DSA upstream)"
    );
    for k in [
        "wy/edge/sys/**",
        "wy/edge/sys/links/**",
        "wy/edge/sys/audit/**",
        "wy/edge/sys/~act/get_log",
        "wy/edge/sys/audit/~act/tail",
    ] {
        assert_eq!(replies(&cs, k).await, Vec::<String>::new(), "query {k}");
    }
    // The edge publishes its metrics every 200 ms: their values reach
    // central (as clients subscribe, `<pattern>/~val`); a subscription to
    // all of sys/** gets nothing else, so no other key under sys (audit
    // records, checked in 3.) goes up.
    let (down, sys, raw) = tokio::join!(
        samples(&cs, "wy/edge/downstream/**", 2),
        samples(&cs, "wy/edge/sys/**/~val", 2),
        samples(&cs, "wy/edge/sys/**", 2)
    );
    assert!(!down.is_empty(), "control: edge values reach central");
    assert!(!sys.is_empty(), "edge sys values reach central");
    assert!(
        raw.iter()
            .all(|k| k.ends_with("/~val") || k.ends_with("/~meta")),
        "only values and metadata of edge sys/** at central: {:?}",
        raw.iter().find(|k| !k.ends_with("/~val"))
    );

    // 2. Commands from above reach the edge's devices (ADR 0018); its sys
    //    actions stay closed (no allow_config, the queries in 1.).
    let args = Value::Map(BTreeMap::from([("n".to_owned(), Value::UInt(1))]));
    eventually("a command from above", 20, || async {
        c.invoke_one("wy/edge/downstream/mock", "count", args.clone())
            .await
            .ok()
    })
    .await;
    assert!(c
        .invoke_one(
            "wy/edge/sys",
            "get_permissions",
            Value::Map(BTreeMap::new())
        )
        .await
        .is_err());

    // 3. The edge's loopback client may do anything on the edge (dev), but
    //    central accepts from `broker:edge` only `wy/edge/**`.
    let es = loopback_session(e_tcp).await;
    assert!(
        !samples(&es, "wy/edge/sys/**", 1).await.is_empty(),
        "control: the edge does publish sys/**"
    );
    let watch_central = samples(&cs, "wy/central/**", 3);
    let watch_other = samples(&cs, "wy/other/**", 3);
    // audit records of the edge's links stay on the edge (only ~val and
    // ~meta of sys go up)
    let watch_audit = samples(&cs, "wy/edge/sys/audit/**", 3);
    let forge = async {
        tokio::time::sleep(Duration::from_millis(500)).await;
        for _ in 0..10 {
            es.put("wy/central/downstream/x/~val", sample(1.0))
                .await
                .unwrap();
            es.put("wy/other/downstream/x/~val", sample(1.0))
                .await
                .unwrap();
            es.put("wy/edge/sys/audit/mock", sample(1.0)).await.unwrap();
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    };
    let (central_seen, other_seen, audit_seen, ()) =
        tokio::join!(watch_central, watch_other, watch_audit, forge);
    assert_eq!(
        audit_seen,
        Vec::<String>::new(),
        "edge audit records at central"
    );
    assert_eq!(
        central_seen,
        Vec::<String>::new(),
        "edge wrote into wy/central"
    );
    assert_eq!(other_seen, Vec::<String>::new(), "edge wrote into wy/other");
    for k in ["wy/central/sys/**", "wy/central/downstream/**"] {
        assert_eq!(
            replies(&es, k).await,
            Vec::<String>::new(),
            "edge queried {k}"
        );
    }

    // 4. A rogue broker that calls itself `edge` (CN `broker:edge`), with a
    //    certificate from its own CA, does not get in.
    let own_ca = r_dir.join("pki/broker-client");
    let (r_stop, r_task) = spawn_daemon(edge_cfg(&r_dir, r_tcp, "evil", &own_ca));
    let rs = loopback_session(r_tcp).await;
    let (evil, own) = tokio::join!(
        samples(&cs, "wy/edge/downstream/evil/**", 4),
        samples(&rs, "wy/edge/downstream/evil/**", 4)
    );
    assert!(
        !own.is_empty(),
        "control: the rogue broker runs and publishes"
    );
    assert_eq!(evil, Vec::<String>::new(), "rogue samples reached central");
    let names: Vec<String> = c
        .children("wy/edge/downstream")
        .await
        .unwrap()
        .into_iter()
        .map(|c| c.name)
        .collect();
    assert_eq!(
        names,
        ["alarm", "dql", "mock", "scheduler"],
        "rogue link listed at central"
    );
    let _ = rs.close().await;
    let _ = r_stop.send(());
    r_task.await.unwrap().unwrap();

    // 5. The same rogue with a certificate of central's CA for a link name:
    //    TLS passes, but no QUIC subject matches it and it is no broker.
    let link = c_ctl.link_cert("plc9").unwrap();
    let id = link.cert.with_extension("");
    let (r_stop, r_task) = spawn_daemon(edge_cfg(&r_dir, r_tcp, "evil", &id));
    let rs = loopback_session(r_tcp).await;
    let (evil, own) = tokio::join!(
        samples(&cs, "wy/edge/downstream/evil/**", 4),
        samples(&rs, "wy/edge/downstream/evil/**", 4)
    );
    assert!(!own.is_empty(), "control: the second rogue runs");
    assert_eq!(evil, Vec::<String>::new(), "link certificate over QUIC");
    assert!(
        c_ctl.registry().quarantine.is_empty(),
        "nothing quarantined: {:?}",
        c_ctl.registry().quarantine
    );

    let _ = rs.close().await;
    let _ = es.close().await;
    let _ = cs.close().await;
    let _ = r_stop.send(());
    let _ = e_stop.send(());
    r_task.await.unwrap().unwrap();
    e_task.await.unwrap().unwrap();
    let _ = c_stop.send(());
    c_task.await.unwrap().unwrap();
}

/// A flow at `config` on `central` that adds watch group `group` at `target` every second.
fn config_flow(id: &str, target: &str, group: &str) -> Value {
    let args = BTreeMap::from([("name".to_owned(), Value::from(group))]);
    action_flow(id, target, "add_watch_group", Value::Map(args))
}

/// A flow at `config` on `central` that runs `action` of `target` every second.
fn action_flow(id: &str, target: &str, action: &str, args: Value) -> Value {
    let m = |kv: Vec<(&str, Value)>| {
        Value::Map(
            kv.into_iter()
                .map(|(k, v)| (k.to_owned(), v))
                .collect::<BTreeMap<_, _>>(),
        )
    };
    m(vec![
        ("id", Value::from(id)),
        ("version", Value::UInt(1)),
        (
            "nodes",
            m(vec![(
                "cmd",
                m(vec![
                    ("type", Value::from("invoke")),
                    ("path", Value::from(target)),
                    ("action", Value::from(action)),
                    ("args", args),
                    ("interval_ms", Value::UInt(1000)),
                ]),
            )]),
        ),
        ("permissions", m(vec![("maxperm", Value::from("config"))])),
    ])
}

/// `deploy {def}` on central through a gateway connection: the gateway adds the proofs.
async fn deploy(
    conn: &wyrm_gateway_client::Conn,
    def: Value,
) -> Result<Option<Value>, wyrm_gateway_client::Error> {
    let args = Value::Map(BTreeMap::from([("def".to_owned(), def)]));
    conn.invoke("wy/central/dataflows", "deploy", args).await
}

/// `stats.commands.<what>` of flow `id` on central.
async fn flow_commands(c: &WyrmClient, id: &str, what: &str) -> u64 {
    let Some(Value::Map(v)) = last_val(c, &format!("wy/central/dataflows/{id}")).await else {
        return 0;
    };
    match v.get("stats") {
        Some(Value::Map(s)) => match s.get("commands") {
            Some(Value::Map(n)) => match n.get(what) {
                Some(Value::UInt(x)) => *x,
                _ => 0,
            },
            _ => 0,
        },
        _ => 0,
    }
}

/// ADR 0075: a dataflow on `central` runs config actions on the brokers below it, where each
/// allows it. `central → edge → plant` with both switches on every hop; `central → side →
/// farm` where `side` allows `config` but not its flows (and `farm` allows everything). A
/// target refused below shows on central as `commands.error`; only the deployer's re-check
/// counts in `commands.refused`. Amendment 2026-12-23: a flow also reads a site below, sets a
/// value there and deploys a flow there.
#[tokio::test(flavor = "multi_thread")]
async fn flows_configure_brokers_below() {
    let key = ed25519_dalek::SigningKey::from_bytes(&SEED);
    let admin = hex::encode(key.verifying_key().to_bytes());
    let own = |seed: u8| {
        hex::encode(
            ed25519_dalek::SigningKey::from_bytes(&[seed; 32])
                .verifying_key()
                .to_bytes(),
        )
    };
    let dirs: BTreeMap<&str, PathBuf> = ["central", "edge", "plant", "side", "farm"]
        .into_iter()
        .map(|s| (s, temp_dir(&format!("fc-{s}"))))
        .collect();
    let tcp: BTreeMap<&str, u16> = dirs.keys().map(|s| (*s, free_port())).collect();
    let quic: BTreeMap<&str, u16> = ["central", "edge", "side"]
        .into_iter()
        .map(|s| (s, free_port()))
        .collect();
    let c_gw = free_port();
    let cfg = |text: String| Config::from_json5(&text).unwrap();
    let both = |e: String| e.replace(" }", ", allow_config: true, allow_flow_config: true }");
    let central = cfg(format!(
        r#"{{ site: "central", data_dir: "{}", listen: ["tcp/127.0.0.1:{}"],
              admin_keys: ["{admin}"], metrics_interval_ms: 1000,
              gateway: {{ listen: "127.0.0.1:{c_gw}", admin_user: "root" }},
              peers: {{ listen: "quic/127.0.0.1:{}",
                        downstream: [{{ site: "edge", via: ["plant"] }},
                                     {{ site: "side", via: ["farm"] }}] }} }}"#,
        dirs["central"].display(),
        tcp["central"],
        quic["central"],
    ));
    let middle = |site: &str, seed: u8, up: String, below: &str| {
        cfg(format!(
            r#"{{ site: "{site}", data_dir: "{}", listen: ["tcp/127.0.0.1:{}"],
                  admin_keys: ["{}"],
                  links: {{ md: {{ driver: "mockdev", params: {{ connections: {{}} }} }} }},
                  peers: {{ listen: "quic/127.0.0.1:{}", upstream: [{up}],
                            downstream: [{{ site: "{below}" }}] }} }}"#,
            dirs[site].display(),
            tcp[site],
            own(seed),
            quic[site],
        ))
    };
    let leaf = |site: &str, seed: u8, up: String| {
        cfg(format!(
            r#"{{ site: "{site}", data_dir: "{}", listen: ["tcp/127.0.0.1:{}"],
                  admin_keys: ["{}"], peers: {{ upstream: [{up}] }} }}"#,
            dirs[site].display(),
            tcp[site],
            own(seed),
        ))
    };
    let exe: PathBuf = env!("CARGO_BIN_EXE_wyrmd").into();
    // upstream sites first: opening one issues the certificates of the sites below it
    let env_lock = GATEWAY_ENV.lock().await;
    std::env::set_var(wyrmd::GATEWAY_ADMIN_PASSWORD_ENV, "below-root-pw");
    let central = open_daemon(central, exe.clone()).unwrap();
    drop(env_lock);
    let gw = central.gateway().unwrap();
    gw.add_user("ops", "ops-password-2026", vec!["admin".into()])
        .unwrap();
    let up = |to: &str, me: &str| upstream_entry(to, quic[to], &dirs[to], me);
    let edge = open_daemon(
        middle("edge", 21, both(up("central", "edge")), "plant"),
        exe.clone(),
    )
    .unwrap();
    // side lets central run sys actions, not central's flows
    let side_up = up("central", "side").replace(" }", ", allow_config: true }");
    let side = open_daemon(middle("side", 22, side_up, "farm"), exe.clone()).unwrap();
    let side_ctl = side.control();
    let plant = open_daemon(leaf("plant", 23, both(up("edge", "plant"))), exe.clone()).unwrap();
    let farm = open_daemon(leaf("farm", 24, both(up("side", "farm"))), exe).unwrap();
    let mut senders = Vec::new();
    let mut tasks = Vec::new();
    for d in [central, edge, side, plant, farm] {
        let (tx, rx) = oneshot::channel::<()>();
        senders.push(tx);
        tasks.push(tokio::spawn(d.run_until(async {
            let _ = rx.await;
        })));
    }
    let c = WyrmClient::new(loopback_session(tcp["central"]).await)
        .with_timeout(Duration::from_secs(3));
    // the gateway listens once central's broker is built
    let login = |user: &'static str, pw: &'static str| async move {
        let url = format!("http://127.0.0.1:{c_gw}");
        let gw = eventually("gateway login", 30, || async {
            wyrm_gateway_client::Gateway::login(&url, user, pw)
                .await
                .ok()
        })
        .await;
        gw.connect().await.unwrap()
    };
    let root = login("root", "below-root-pw").await;
    // why a read failed, each time it changes: a closed connection, or no answer of the site
    let why = std::cell::RefCell::new(String::new());
    let groups = |site: &'static str| {
        let (root, why) = (&root, &why);
        async move {
            match root.children(&format!("wy/{site}/sys/history")).await {
                Ok(v) => Some(v.into_iter().map(|(n, _)| n).collect::<Vec<_>>()),
                Err(e) => {
                    let e = format!("{site}: {e} (closed: {})", root.is_closed());
                    if *why.borrow() != e {
                        eprintln!("{e}");
                        why.replace(e);
                    }
                    None
                }
            }
        }
    };
    // every site below is up and reachable through central
    for site in ["edge", "plant", "side", "farm"] {
        eventually(&format!("{site}'s first read from central"), 40, || async {
            groups(site).await
        })
        .await;
    }
    // A read answers on a broker that has yet to rebuild for the keys from above (ADR 0018:
    // central's keys on edge and side, then theirs and central's on plant and farm). Every
    // site allows `config`, so a sys action of central's admin answers there only once the
    // last of those rebuilds is done: nothing below runs across one.
    for site in ["edge", "side", "plant", "farm"] {
        eventually(&format!("{site} takes central's keys"), 60, || async {
            root.invoke(
                &format!("wy/{site}/sys"),
                "get_permissions",
                Value::Map(BTreeMap::new()),
            )
            .await
            .ok()
        })
        .await;
    }
    // side takes no flow key from central: it stores what central publishes and does not
    // rebuild for it. Its token is watched from here to the end of the config flows.
    let side_token = c
        .session()
        .liveliness()
        .declare_subscriber("wy/side/sys/broker")
        .await
        .unwrap();

    // the flow's own site: never config there (no sys target, no device at config)
    let e = deploy(&root, config_flow("own", "wy/central/sys/history", "g_own"))
        .await
        .expect_err("a config flow on its own site");
    assert!(e.is(wyrm_core::Status::InvalidParameter), "{e}");
    let e = deploy(&root, config_flow("own2", "downstream/x", "g_own"))
        .await
        .expect_err("a config flow on its own devices");
    assert!(e.to_string().contains("sites below"), "{e}");
    // a site that is not below: refused at deploy
    let e = deploy(&root, config_flow("far", "wy/nowhere/sys/history", "g_far"))
        .await
        .expect_err("a site not below");
    assert!(e.to_string().contains("not a site below"), "{e}");

    // one flow per site below; central publishes its flow key from the first one on
    for (id, site) in [
        ("fe", "edge"),
        ("fp", "plant"),
        ("fs", "side"),
        ("ff", "farm"),
    ] {
        let target = format!("wy/{site}/sys/history");
        deploy(&root, config_flow(id, &target, &format!("g_{site}")))
            .await
            .unwrap_or_else(|e| panic!("deploy {id}: {e}"));
    }
    // the key travels where every hop allows it, and only there
    eventually(
        "plant learns central's flow key through edge",
        60,
        || async {
            signer_sites(&c, "plant", "flow_config")
                .await
                .contains(&"central".to_owned())
                .then_some(())
        },
    )
    .await;
    // with both switches on every hop: edge directly, plant through edge. Each takes the
    // flow's token only after its rebuild for the flow key, so both are settled after this.
    for site in ["edge", "plant"] {
        let g = format!("g_{site}");
        eventually(&format!("central's flow configures {site}"), 30, || async {
            groups(site).await.filter(|n| n.contains(&g))
        })
        .await;
    }
    assert!(signer_sites(&c, "edge", "flow_config")
        .await
        .contains(&"central".to_owned()));
    // side does not allow central's flows: it trusts and passes on no flow key; farm allows
    // side, but no hop above it passed central's key on (every hop decides)
    assert!(signer_sites(&c, "side", "flow_config").await.is_empty());
    assert!(signer_sites(&c, "farm", "flow_config").await.is_empty());
    for (id, site) in [("fs", "side"), ("ff", "farm")] {
        // a read through central may miss once while a hop rebuilds: read until it answers
        let names = eventually(
            &format!("{site}'s watch groups from central"),
            20,
            || async { groups(site).await },
        )
        .await;
        assert!(
            !names.contains(&format!("g_{site}")),
            "{site} took a command of central's flow"
        );
        // refused below: an error of the command on central, not the deployer's re-check
        eventually(&format!("{id}'s commands refused below"), 20, || async {
            (flow_commands(&c, id, "error").await > 0).then_some(())
        })
        .await;
        assert_eq!(flow_commands(&c, id, "refused").await, 0);
    }
    // a link of the site below takes the flow's token as well (Export is config): edge's,
    // not side's
    for (id, site) in [("le", "edge"), ("ls", "side")] {
        let def = action_flow(
            id,
            &format!("wy/{site}/downstream/md"),
            "export",
            Value::Map(BTreeMap::new()),
        );
        deploy(&root, def)
            .await
            .unwrap_or_else(|e| panic!("deploy {id}: {e}"));
    }
    eventually("edge's link runs the flow's config action", 30, || async {
        (flow_commands(&c, "le", "ok").await > 0).then_some(())
    })
    .await;
    eventually("side's link refuses it", 20, || async {
        (flow_commands(&c, "ls", "error").await > 0).then_some(())
    })
    .await;
    assert_eq!(flow_commands(&c, "ls", "ok").await, 0);
    // each broker shows its switch under sys/upstream/<u>
    for (site, on) in [("edge", true), ("side", false)] {
        assert_eq!(
            last_val(
                &c,
                &format!("wy/{site}/sys/upstream/central/allow_flow_config")
            )
            .await,
            Some(Value::Bool(on)),
            "{site}"
        );
    }
    // side has stored central's flow key (its next round after the first deploy) and has
    // not rebuilt for it: a rebuild starts 300 ms after the keys are stored
    eventually("side stores central's flow key", 30, || async {
        let stored = side_ctl.registry().flow_config_signers;
        stored
            .get("central")
            .is_some_and(|m| !m.is_empty())
            .then_some(())
    })
    .await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(
        side_token.try_recv().unwrap().is_none(),
        "side rebuilt for a flow key it does not take"
    );
    drop(side_token);
    // but side lets central's users run sys actions (allow_config): only flows are held back
    root.invoke(
        "wy/side/sys",
        "get_permissions",
        Value::Map(BTreeMap::new()),
    )
    .await
    .expect("side's sys from central's admin");

    // amendment 2026-12-21: with both switches the flow also runs actions of the storage and
    // starts, stops, reloads or removes flows of the site below; side (allow_config only)
    // refuses both. A flow of each site below to stop, deployed by central's admin.
    let local = Value::Map(BTreeMap::from([
        ("id".to_owned(), Value::from("local")),
        ("version".to_owned(), Value::UInt(1)),
        (
            "nodes".to_owned(),
            Value::Map(BTreeMap::from([(
                "t".to_owned(),
                Value::Map(BTreeMap::from([("type".to_owned(), Value::from("now"))])),
            )])),
        ),
    ]));
    let flow_state = |site: &'static str| {
        let c = &c;
        async move {
            match last_val(c, &format!("wy/{site}/dataflows/local")).await {
                Some(Value::Map(v)) => v.get("state").cloned(),
                _ => None,
            }
        }
    };
    for site in ["edge", "side"] {
        let args = Value::Map(BTreeMap::from([("def".to_owned(), local.clone())]));
        root.invoke(&format!("wy/{site}/dataflows"), "deploy", args)
            .await
            .unwrap_or_else(|e| panic!("deploy local on {site}: {e}"));
        eventually(&format!("{site}'s local flow runs"), 20, || async {
            (flow_state(site).await == Some(Value::UInt(0))).then_some(())
        })
        .await;
    }
    let publish = |v: u64| {
        Value::Map(BTreeMap::from([
            ("path".to_owned(), Value::from("fleet/limit")),
            ("value".to_owned(), Value::UInt(v)),
        ]))
    };
    for (id, site, v) in [("se", "edge", 7), ("ss", "side", 8)] {
        let def = action_flow(id, &format!("wy/{site}/storage"), "publish", publish(v));
        deploy(&root, def)
            .await
            .unwrap_or_else(|e| panic!("deploy {id}: {e}"));
        let df = format!("d{id}");
        let def = action_flow(
            &df,
            &format!("wy/{site}/dataflows/local"),
            "stop",
            Value::Map(BTreeMap::new()),
        );
        deploy(&root, def)
            .await
            .unwrap_or_else(|e| panic!("deploy {df}: {e}"));
    }
    eventually("central's flow publishes in edge's storage", 30, || async {
        (last_val(&c, "wy/edge/storage/fleet/limit").await == Some(Value::UInt(7))).then_some(())
    })
    .await;
    eventually("central's flow stops edge's local flow", 30, || async {
        (flow_state("edge").await == Some(Value::UInt(1))).then_some(())
    })
    .await;
    // ADR 0046, amendment 2026-12-21: edge trusts central's flow key for the subjects of
    // flows alone. The same key under a person's subject gets nothing in any section of edge.
    let flow_seed = std::fs::read_to_string(dirs["central"].join("flows/flow.key")).unwrap();
    let flow_seed: [u8; 32] = hex::decode(flow_seed.trim()).unwrap().try_into().unwrap();
    let on_edge = loopback_session(tcp["edge"]).await;
    let as_subject = |sub: &str| {
        let key = ed25519_dalek::SigningKey::from_bytes(&flow_seed);
        WyrmClient::new(on_edge.clone())
            .with_tokens(Arc::new(SigningTokens::new(key, "edge").subject(sub)))
            .with_timeout(Duration::from_secs(3))
    };
    let none = || Value::Map(BTreeMap::new());
    // a path of its own: the flow `se` writes `fleet/limit` every second
    let probe = |v: u64| {
        Value::Map(BTreeMap::from([
            ("path".to_owned(), Value::from("fleet/probe")),
            ("value".to_owned(), Value::UInt(v)),
        ]))
    };
    as_subject("flow:probe@central")
        .invoke_one("wy/edge/storage", "publish", probe(8))
        .await
        .expect("the flow key signs for a flow");
    for sub in ["user:root@central", "user:x", "link:probe"] {
        let person = as_subject(sub);
        for (key, action, args) in [
            ("wy/edge/storage", "publish", probe(9)),
            ("wy/edge/dataflows", "list_blocks", none()),
            ("wy/edge/dataflows/local", "start", none()),
            ("wy/edge/sys", "get_permissions", none()),
        ] {
            let e = person
                .invoke_one(key, action, args)
                .await
                .expect_err("a flow key under another subject");
            assert!(
                e.is(wyrm_core::Status::PermissionDenied),
                "{sub} {key} {action}: {e}"
            );
        }
    }
    assert_eq!(
        last_val(&c, "wy/edge/storage/fleet/probe").await,
        Some(Value::UInt(8))
    );
    for id in ["se", "dse"] {
        eventually(&format!("{id}'s commands answered"), 20, || async {
            (flow_commands(&c, id, "ok").await > 0).then_some(())
        })
        .await;
    }
    for id in ["ss", "dss"] {
        eventually(&format!("side refuses {id}"), 20, || async {
            (flow_commands(&c, id, "error").await > 0).then_some(())
        })
        .await;
        assert_eq!(flow_commands(&c, id, "ok").await, 0, "{id}");
        assert_eq!(flow_commands(&c, id, "refused").await, 0, "{id}");
    }
    assert_eq!(last_val(&c, "wy/side/storage/fleet/limit").await, None);
    assert_eq!(flow_state("side").await, Some(Value::UInt(0)));
    // amendment 2026-12-23: a flow of central reads a site below and sets a value there.
    // `rw` copies edge's `fleet/src` into edge's `fleet/copy`; side lets central read, and
    // refuses the set of central's flow.
    let stored = |path: &'static str, v: u64| {
        Value::Map(BTreeMap::from([
            ("path".to_owned(), Value::from(path)),
            ("value".to_owned(), Value::UInt(v)),
        ]))
    };
    let m = |kv: Vec<(&str, Value)>| {
        Value::Map(
            kv.into_iter()
                .map(|(k, v)| (k.to_owned(), v))
                .collect::<BTreeMap<_, _>>(),
        )
    };
    for site in ["edge", "side"] {
        for path in ["fleet/src", "fleet/copy"] {
            root.invoke(&format!("wy/{site}/storage"), "publish", stored(path, 0))
                .await
                .unwrap_or_else(|e| panic!("{site} {path}: {e}"));
        }
    }
    for (id, site) in [("rw", "edge"), ("rws", "side")] {
        let def = m(vec![
            ("id", Value::from(id)),
            ("version", Value::UInt(1)),
            (
                "nodes",
                m(vec![
                    (
                        "src",
                        m(vec![
                            ("type", Value::from("subscribe")),
                            ("key", Value::from(format!("wy/{site}/storage/fleet/src"))),
                        ]),
                    ),
                    (
                        "copy",
                        m(vec![
                            ("type", Value::from("set")),
                            ("path", Value::from(format!("wy/{site}/storage/fleet/copy"))),
                        ]),
                    ),
                ]),
            ),
            (
                "edges",
                Value::Array(vec![Value::Array(vec![
                    Value::from("src.out"),
                    Value::from("copy.in"),
                ])]),
            ),
            ("permissions", m(vec![("maxperm", Value::from("config"))])),
        ]);
        deploy(&root, def)
            .await
            .unwrap_or_else(|e| panic!("deploy {id}: {e}"));
    }
    // a new value each round: the flow writes the one it read last
    let round = std::cell::Cell::new(1u64);
    eventually("central's flow copies a value on edge", 40, || async {
        let n = round.get();
        round.set(n + 1);
        for site in ["edge", "side"] {
            let _ = root
                .invoke(
                    &format!("wy/{site}/storage"),
                    "publish",
                    stored("fleet/src", n),
                )
                .await;
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        matches!(
            last_val(&c, "wy/edge/storage/fleet/copy").await,
            Some(Value::UInt(v)) if v > 0
        )
        .then_some(())
    })
    .await;
    eventually("side refuses the set of central's flow", 20, || async {
        (flow_commands(&c, "rws", "error").await > 0).then_some(())
    })
    .await;
    assert_eq!(flow_commands(&c, "rws", "ok").await, 0);
    assert_eq!(
        last_val(&c, "wy/side/storage/fleet/copy").await,
        Some(Value::UInt(0))
    );
    // a source on a site that is not below, and `sys` below for an administrator
    let reads = |id: &str, key: &str| {
        m(vec![
            ("id", Value::from(id)),
            ("version", Value::UInt(1)),
            (
                "nodes",
                m(vec![(
                    "src",
                    m(vec![
                        ("type", Value::from("subscribe")),
                        ("key", Value::from(key)),
                    ]),
                )]),
            ),
        ])
    };
    let e = deploy(&root, reads("rx", "wy/nowhere/storage/a"))
        .await
        .expect_err("a source on a site that is not below");
    assert!(e.to_string().contains("a site below this broker"), "{e}");
    deploy(&root, reads("rsys", "wy/edge/sys/links_total"))
        .await
        .expect("an administrator's flow reads sys below");

    // amendment 2026-12-23: a flow of central deploys a flow on a site below. The flow it
    // places stays at write on that site: here it publishes in edge's storage.
    let mut placed = action_flow("placed", "storage", "publish", stored("fleet/placed", 11));
    if let Value::Map(d) = &mut placed {
        d.insert(
            "permissions".into(),
            m(vec![("maxperm", Value::from("write"))]),
        );
    }
    for (id, site) in [("dp", "edge"), ("dps", "side")] {
        let args = m(vec![("def", placed.clone())]);
        let def = action_flow(id, &format!("wy/{site}/dataflows"), "deploy", args);
        deploy(&root, def)
            .await
            .unwrap_or_else(|e| panic!("deploy {id}: {e}"));
    }
    eventually("the flow placed on edge publishes there", 40, || async {
        (last_val(&c, "wy/edge/storage/fleet/placed").await == Some(Value::UInt(11))).then_some(())
    })
    .await;
    let Some(Value::Map(v)) = last_val(&c, "wy/edge/dataflows/placed").await else {
        panic!("placed's ~val");
    };
    assert_eq!(
        v.get("deployed_by"),
        Some(&Value::from("flow:dp@central")),
        "{v:?}"
    );
    eventually("side refuses the deploy of central's flow", 20, || async {
        (flow_commands(&c, "dps", "error").await > 0).then_some(())
    })
    .await;
    assert_eq!(flow_commands(&c, "dps", "ok").await, 0);
    assert_eq!(last_val(&c, "wy/side/dataflows/placed").await, None);

    // never a trigger, a rollback or the library below, nor another section of it; and still
    // no config on the own site, in the storage and the flows too
    for (id, target, action, why) in [
        (
            "x1",
            "wy/edge/dataflows",
            "put_block",
            "only deploys a flow",
        ),
        (
            "x2",
            "wy/edge/dataflows/local",
            "trigger",
            "only deploys a flow",
        ),
        (
            "x3",
            "wy/edge/dataflows/local",
            "rollback",
            "only deploys a flow",
        ),
        (
            "x4",
            "wy/edge/upstream/central",
            "remove",
            "only an action or a set of sys",
        ),
        (
            "x5",
            "wy/edge/pub/m",
            "edit",
            "only an action or a set of sys",
        ),
        ("x6", "wy/central/storage", "publish", "sites below"),
        ("x7", "wy/central/dataflows/fe", "stop", "sites below"),
    ] {
        let e = deploy(&root, action_flow(id, target, action, publish(1)))
            .await
            .expect_err(id);
        assert!(e.to_string().contains(why), "{id}: {e}");
    }

    // the deployer's re-check: a user deploys, then loses config on edge
    let ops = login("ops", "ops-password-2026").await;
    deploy(&ops, config_flow("fr", "wy/edge/sys/history", "g_ops"))
        .await
        .expect("ops deploys");
    eventually("ops's flow configures edge", 30, || async {
        groups("edge")
            .await
            .filter(|n| n.contains(&"g_ops".to_owned()))
    })
    .await;
    assert_eq!(flow_commands(&c, "fr", "refused").await, 0);
    gw.set_roles("ops", vec!["viewer".into()]).unwrap();
    eventually("ops's flow refused after the role change", 30, || async {
        (flow_commands(&c, "fr", "refused").await > 0).then_some(())
    })
    .await;
    // the flow runs on (state 0 = running, spec 06); a refused command is also the block's
    // `error` (its event fires), so `error` counts it too
    let Some(Value::Map(v)) = last_val(&c, "wy/central/dataflows/fr").await else {
        panic!("fr's ~val");
    };
    assert_eq!(v.get("state"), Some(&Value::UInt(0)), "{v:?}");
    // root's flow on edge is not touched by that
    let before = flow_commands(&c, "fe", "refused").await;
    assert_eq!(before, 0);

    // central shows its own flow key while a flow has config targets
    eventually("central shows its flow key", 20, || async {
        signer_sites(&c, "central", "flow_config")
            .await
            .contains(&"central".to_owned())
            .then_some(())
    })
    .await;
    // the key leaves `flow_config` with the last such flow: the others removed, `fe`
    // redeployed without config targets
    for id in [
        "fp", "fs", "ff", "le", "ls", "fr", "se", "ss", "dse", "dss", "rw", "rws", "rsys", "dp",
        "dps",
    ] {
        root.invoke(
            &format!("wy/central/dataflows/{id}"),
            "remove",
            Value::Map(BTreeMap::new()),
        )
        .await
        .unwrap_or_else(|e| panic!("remove {id}: {e}"));
    }
    let plain = Value::Map(BTreeMap::from([
        ("id".to_owned(), Value::from("fe")),
        ("version".to_owned(), Value::UInt(2)),
        (
            "nodes".to_owned(),
            Value::Map(BTreeMap::from([(
                "t".to_owned(),
                Value::Map(BTreeMap::from([("type".to_owned(), Value::from("now"))])),
            )])),
        ),
        (
            "permissions".to_owned(),
            Value::Map(BTreeMap::from([(
                "maxperm".to_owned(),
                Value::from("read"),
            )])),
        ),
    ]));
    deploy(&root, plain)
        .await
        .expect("fe without config targets");
    // central first, then every hop below as it reads its upstream's keys again
    for site in ["central", "edge", "plant"] {
        eventually(&format!("{site} drops central's flow key"), 60, || async {
            // an answer without the key: no answer (a hop rebuilds) says nothing
            let key = format!("wy/{site}/sys/signing_keys");
            let Some(Value::Map(sets)) = last_val(&c, &key).await else {
                return None;
            };
            let has =
                matches!(sets.get("flow_config"), Some(Value::Map(f)) if f.contains_key("central"));
            (!has).then_some(())
        })
        .await;
    }

    drop(ops);
    drop(root);
    let _ = c.session().close().await;
    for tx in senders.into_iter().rev() {
        let _ = tx.send(());
    }
    for t in tasks.into_iter().rev() {
        t.await.unwrap().unwrap();
    }
}
