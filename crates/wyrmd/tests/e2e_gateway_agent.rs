//! End-to-end tests: gateway_agent.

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
use std::sync::Arc;
use std::time::Duration;
use wyrm_client::{SigningTokens, WyrmClient};
use wyrm_core::Value;
use wyrmd::Config;

/// `GET /api/info` over TLS from `addr`, trusting only the PEM roots in `ca`; the body
/// decoded.
async fn info_over_tls(addr: std::net::SocketAddr, ca: &std::path::Path) -> Value {
    use rustls_pki_types::pem::PemObject;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut roots = rustls::RootCertStore::empty();
    for c in rustls_pki_types::CertificateDer::pem_file_iter(ca).unwrap() {
        roots.add(c.unwrap()).unwrap();
    }
    let cfg = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .unwrap()
    .with_root_certificates(roots)
    .with_no_client_auth();
    let connector = tokio_rustls::TlsConnector::from(Arc::new(cfg));
    let name = rustls_pki_types::ServerName::IpAddress(addr.ip().into());
    let tcp = tokio::net::TcpStream::connect(addr).await.unwrap();
    let mut s = tokio::time::timeout(Duration::from_secs(10), connector.connect(name, tcp))
        .await
        .unwrap()
        .expect("the certificate verifies under the site CA alone");
    s.write_all(b"GET /api/info HTTP/1.1\r\nHost: gw\r\nConnection: close\r\n\r\n")
        .await
        .unwrap();
    let mut resp = Vec::new();
    // the server may end without close_notify: what came is the answer
    let _ = tokio::time::timeout(Duration::from_secs(10), s.read_to_end(&mut resp)).await;
    assert!(
        resp.starts_with(b"HTTP/1.1 200"),
        "{}",
        String::from_utf8_lossy(&resp)
    );
    let split = resp.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    wyrm_core::codec::from_slice::<Value>(&resp[split + 4..]).unwrap()
}

/// ADR 0051 §3: `gateway.tls: "site_ca"` serves TLS with a certificate the broker issues
/// from its own site CA; a client that trusts that CA alone reads `/api/info`, whose
/// `ca_fp` is the CA's code; a second start keeps the same certificate file.
#[tokio::test(flavor = "multi_thread")]
async fn gateway_site_ca_serves_tls() {
    use sha2::Digest;
    let dir = temp_dir("gateway-site-ca");
    let extra = r#"gateway: { listen: "127.0.0.1:0", tls: "site_ca" },"#;
    let cert = dir.join("gateway").join("tls.pem");
    let ca = dir.join("pki").join("ca.pem");

    let env_lock = GATEWAY_ENV.lock().await;
    let env = Env::start_in(&dir, extra).await;
    drop(env_lock);
    let addr = env.gateway.clone().expect("gateway").local_addr().await;
    let Value::Map(info) = info_over_tls(addr, &ca).await else {
        panic!("info is a map")
    };
    let ca_der = {
        use rustls_pki_types::pem::PemObject;
        rustls_pki_types::CertificateDer::from_pem_file(&ca)
            .unwrap()
            .to_vec()
    };
    let fp = hex::encode(&sha2::Sha256::digest(&ca_der)[..16]);
    assert_eq!(info.get("tls"), Some(&Value::Bool(true)));
    assert_eq!(info.get("ca_fp"), Some(&Value::Str(fp.clone())));
    assert_eq!(info.get("ca"), Some(&Value::Bytes(ca_der.clone())));
    let pem = std::fs::read(&cert).unwrap();
    let mtime = std::fs::metadata(&cert).unwrap().modified().unwrap();
    env.stop().await;

    let env_lock = GATEWAY_ENV.lock().await;
    let env = Env::start_in(&dir, extra).await;
    drop(env_lock);
    assert_eq!(std::fs::read(&cert).unwrap(), pem, "the same certificate");
    assert_eq!(
        std::fs::metadata(&cert).unwrap().modified().unwrap(),
        mtime,
        "not written again"
    );
    let addr = env.gateway.clone().expect("gateway").local_addr().await;
    let Value::Map(info) = info_over_tls(addr, &ca).await else {
        panic!("info is a map")
    };
    assert_eq!(info.get("ca_fp"), Some(&Value::Str(fp)));
    env.stop().await;
    let _ = std::fs::remove_dir_all(&dir);
}

/// ADR 0051 §3 with ADR 0048 §3.6: a `site_ca` broker restores the keys of another site's
/// backup; at the next start its gateway serves a certificate of the restored CA (the old
/// one is removed with everything the replaced CA issued), and `ca_fp` names that CA.
#[tokio::test(flavor = "multi_thread")]
async fn a_key_restore_gives_the_gateway_a_certificate_of_the_new_ca() {
    use sha2::Digest;
    let secrets_on = "backups: { export_secrets: true },";
    let dir_a = temp_dir("restore-gw-a");
    let a = Env::start_in(&dir_a, secrets_on).await;
    let ca_client = a.client().await;
    let backups = format!("wy/{SITE}/sys/backups");
    let sections = names(&["control", "keys"]);
    let id = backup_id(
        ca_client
            .invoke_one(
                &backups,
                "create",
                args_map(&[
                    ("sections", sections.clone()),
                    ("passphrase", BACKUP_PASS.into()),
                ]),
            )
            .await
            .unwrap(),
    );
    backup_done(&a, &id).await;
    let bytes = download_backup(&ca_client, &id, 16 << 20).await;
    let ca_a = std::fs::read(dir_a.join("pki/ca.pem")).unwrap();
    drop(ca_client);
    a.stop().await;

    // a broker of the same site name with its own CA and a gateway certificate from it
    let dir_b = temp_dir("restore-gw-b");
    let extra = format!(r#"{secrets_on} gateway: {{ listen: "127.0.0.1:0", tls: "site_ca" }},"#);
    let start = |dir: std::path::PathBuf, extra: String| async move {
        let env_lock = GATEWAY_ENV.lock().await;
        std::env::remove_var(wyrmd::GATEWAY_ADMIN_PASSWORD_ENV);
        let env = Env::start_in(&dir, &extra).await;
        drop(env_lock);
        env
    };
    let b = start(dir_b.clone(), extra.clone()).await;
    let ca_b = dir_b.join("pki/ca.pem");
    let addr = b.gateway.clone().expect("gateway").local_addr().await;
    info_over_tls(addr, &ca_b).await;
    let old_cert = std::fs::read(dir_b.join("gateway/tls.pem")).unwrap();
    assert_ne!(std::fs::read(&ca_b).unwrap(), ca_a);

    let cb = slow_client(&b).await;
    let upload = upload_backup(&cb, &bytes, 64 << 10).await;
    let args = args_map(&[
        ("upload", upload.into()),
        ("passphrase", BACKUP_PASS.into()),
        ("sections", sections),
        ("mode", "replace".into()),
        ("accept", Value::Bool(true)),
        ("replace_keys", Value::Bool(true)),
    ]);
    let done = eventually("the restore is staged", 40, || async {
        match cb.invoke_one(&backups, "restore_apply", args.clone()).await {
            Ok(v) => Some(v),
            Err(e) if e.is(wyrm_core::Status::Busy) => None,
            Err(e) => panic!("restore_apply: {e}"),
        }
    })
    .await;
    let Some(Value::Map(done)) = done else {
        panic!("restore_apply replace: a map");
    };
    assert_eq!(done.get("restart"), Some(&Value::Bool(true)));
    drop(cb);
    eventually("the broker stops for the restore", 30, || async {
        b.task.is_finished().then_some(())
    })
    .await;
    b.stop().await;

    // the next start applies the keys, then issues the gateway's certificate from them
    let b = start(dir_b.clone(), extra).await;
    assert_eq!(std::fs::read(&ca_b).unwrap(), ca_a, "the restored CA");
    let new_cert = std::fs::read(dir_b.join("gateway/tls.pem")).unwrap();
    assert_ne!(new_cert, old_cert, "issued again");
    let addr = b.gateway.clone().expect("gateway").local_addr().await;
    // the handshake verifies under the restored CA alone
    let Value::Map(info) = info_over_tls(addr, &ca_b).await else {
        panic!("info is a map")
    };
    let ca_der = {
        use rustls_pki_types::pem::PemObject;
        rustls_pki_types::CertificateDer::from_pem_file(&ca_b)
            .unwrap()
            .to_vec()
    };
    let fp = hex::encode(&sha2::Sha256::digest(&ca_der)[..16]);
    assert_eq!(info.get("ca_fp"), Some(&Value::Str(fp)));
    b.stop().await;
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);
}

/// ADR 0051 §3: `wyrmd setup-code` prints a code and its hash, nothing else; a broker
/// started with the hash in `gateway.setup_file` takes it in and removes the file; the code
/// makes the first admin over `POST /api/setup`, who then logs in. At a later start a setup
/// file beside that user is void and removed, and one that is not a hash stays.
#[tokio::test(flavor = "multi_thread")]
async fn first_admin_from_a_setup_file() {
    const PW: &str = "the first admin's password";
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_wyrmd"))
        .arg("setup-code")
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let stdout = String::from_utf8(out.stdout).unwrap();
    let [code, hash] = stdout.lines().collect::<Vec<_>>()[..] else {
        panic!("two lines: {stdout:?}")
    };
    assert_eq!(hash.len(), 64, "{stdout:?}");
    assert_eq!(
        wyrm_gateway::setup::code_hash(code).map(hex::encode),
        Some(hash.to_owned())
    );

    let dir = temp_dir("first-admin");
    let file = temp_dir("first-admin-setup-file");
    std::fs::write(&file, format!("  {hash}\n")).unwrap();
    let extra = format!(
        r#"gateway: {{ listen: "127.0.0.1:0", setup_file: "{}" }},"#,
        file.display()
    );
    let start = |extra: String| {
        let dir = dir.clone();
        async move {
            // no admin from the environment of another test: it would void the setup
            let env_lock = GATEWAY_ENV.lock().await;
            std::env::remove_var(wyrmd::GATEWAY_ADMIN_PASSWORD_ENV);
            let env = Env::start_in(&dir, &extra).await;
            drop(env_lock);
            env
        }
    };
    let env = start(extra.clone()).await;
    assert!(!file.exists(), "taken in and removed");
    let gw = env.gateway.clone().expect("gateway");
    assert!(gw.setup_pending());
    let addr = gw.local_addr().await;
    let body = |code: &str| {
        let mut m = BTreeMap::new();
        m.insert("code".to_owned(), Value::from(code));
        m.insert("user".to_owned(), Value::from("first"));
        m.insert("password".to_owned(), Value::from(PW));
        wyrm_core::codec::to_vec(&Value::Map(m)).unwrap()
    };
    let (st, v) = http_post(addr, "/api/setup", "", body(code)).await;
    assert_eq!((st, &v), (204, &Value::Null));
    wyrm_gateway_client::Gateway::login(&format!("http://{addr}"), "first", PW)
        .await
        .expect("the first admin logs in");
    let (st, _) = http_post(addr, "/api/setup", "", body(code)).await;
    assert_eq!(st, 409, "used up");
    // the gateway holds the users store: let it go before the next start opens it
    drop(gw);
    env.stop().await;

    // a setup file beside a user (a restored image, a crash before the removal): void,
    // and so is a pending setup in the gateway's directory
    std::fs::write(&file, hash).unwrap();
    let pending = dir.join("gateway").join(wyrm_gateway::setup::FILE);
    std::fs::write(&pending, hash).unwrap();
    let env = start(extra.clone()).await;
    assert!(!file.exists(), "removed");
    let gw = env.gateway.clone().expect("gateway");
    assert!(!gw.setup_pending());
    assert!(!pending.exists(), "dropped at start");
    drop(gw);
    env.stop().await;

    // not a hash: left where it is
    std::fs::write(&file, "not a setup hash\n").unwrap();
    let env = start(extra).await;
    assert!(file.exists(), "kept for the operator");
    env.stop().await;
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Iteration 5: the user gateway runs in wyrmd. The first admin comes from
/// the environment; a login is audited; the gateway's per-user tokens are
/// accepted by links and by the admin, within each user's grants.
#[tokio::test(flavor = "multi_thread")]
async fn gateway_in_wyrmd() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let port = free_port();
    let env_lock = GATEWAY_ENV.lock().await;
    let admin_pw = test_password();
    std::env::set_var(wyrmd::GATEWAY_ADMIN_PASSWORD_ENV, &admin_pw);
    let env = Env::start(
        "gateway",
        &format!(r#"{MOCK} gateway: {{ listen: "127.0.0.1:{port}", admin_user: "root" }},"#),
    )
    .await;
    drop(env_lock);
    let gw = env.gateway.clone().expect("gateway configured");
    let addr = gw.local_addr().await;
    assert_eq!(addr.port(), port);

    let mut body = BTreeMap::new();
    body.insert("user".to_owned(), Value::from("root"));
    body.insert("password".to_owned(), Value::from(admin_pw.as_str()));
    let body = wyrm_core::codec::to_vec(&Value::Map(body)).unwrap();
    let req = format!(
        "POST /api/login HTTP/1.1\r\nHost: gw\r\nConnection: close\r\nContent-Type: application/cbor\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    let mut s = tokio::net::TcpStream::connect(addr).await.unwrap();
    s.write_all(req.as_bytes()).await.unwrap();
    s.write_all(&body).await.unwrap();
    let mut resp = Vec::new();
    tokio::time::timeout(Duration::from_secs(10), s.read_to_end(&mut resp))
        .await
        .unwrap()
        .unwrap();
    let split = resp.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    assert!(
        resp.starts_with(b"HTTP/1.1 200"),
        "login ok: {}",
        String::from_utf8_lossy(&resp)
    );
    let Value::Map(m) = wyrm_core::codec::from_slice::<Value>(&resp[split + 4..]).unwrap() else {
        panic!("login body is a map")
    };
    let Some(Value::Str(session)) = m.get("session") else {
        panic!("session token")
    };

    let p = gw.authenticate(session).expect("session verifies");
    // The probe's scenarios through this gateway, as the explorer works:
    // actions, the list callbacks they cause and values (links/probe).
    let probe_gw =
        wyrm_gateway_client::Gateway::login(&format!("http://{addr}"), "root", &admin_pw)
            .await
            .expect("probe login");
    for name in wyrm_link_probe::Builtin::ALL {
        let sc = wyrm_link_probe::Scenario::parse(name.text()).unwrap();
        let conn = probe_gw.connect().await.unwrap();
        let vars = BTreeMap::from([("site".to_owned(), SITE.to_owned())]);
        let report = wyrm_link_probe::run(&conn, &sc, vars).await;
        assert!(report.passed(), "probe {name}:\n{}", report.text());
    }
    let c = WyrmClient::new(env.session().await)
        .with_tokens(Arc::new(gw.tokens_for(&p)))
        .with_timeout(Duration::from_secs(3));
    c.set(&format!("wy/{SITE}/downstream/mock/g0/p0"), 5.0)
        .await
        .expect("a gateway token is accepted by the link");
    // The control plane trusts the gateway too; the user's grants decide:
    // the admin role reaches sys/**, viewer and engineer do not.
    let history = format!("wy/{SITE}/sys/links/mock");
    let none = || Value::Map(BTreeMap::new());
    c.invoke_one(&history, "history", none())
        .await
        .expect("an admin user runs a control-plane action");
    // sys/audit keeps its tail action (regression in 0f3bab6)
    let mut n = BTreeMap::new();
    n.insert("n".to_owned(), Value::UInt(3));
    let tail = c
        .invoke_one(&format!("wy/{SITE}/sys/audit"), "tail", Value::Map(n))
        .await
        .expect("audit tail");
    assert!(matches!(tail, Some(Value::Array(_))), "{tail:?}");
    for role in ["viewer", "engineer"] {
        let mut q = p.clone();
        q.name = format!("{role}-user");
        q.rights = wyrm_gateway::RoleTable::default()
            .grants(SITE, &[role.to_owned()])
            .into();
        let cu = WyrmClient::new(env.session().await)
            .with_tokens(Arc::new(gw.tokens_for(&q)))
            .with_timeout(Duration::from_secs(3));
        let e = cu
            .invoke_one(&history, "history", none())
            .await
            .expect_err("no grant on sys/**");
        assert!(e.is(wyrm_core::Status::PermissionDenied), "{role}: {e}");
    }
    // Storage (ADR 0017): the users' grants decide; an import larger than a
    // WebSocket frame comes as a file over `POST /api/invoke`.
    let storage = format!("wy/{SITE}/storage");
    for (role, allowed) in [("viewer", false), ("operator", true)] {
        let mut q = p.clone();
        q.name = format!("{role}-user");
        q.rights = wyrm_gateway::RoleTable::default()
            .grants(SITE, &[role.to_owned()])
            .into();
        let cu = WyrmClient::new(env.session().await)
            .with_tokens(Arc::new(gw.tokens_for(&q)))
            .with_timeout(Duration::from_secs(3));
        let name = BTreeMap::from([("name".to_owned(), Value::from(format!("{role}_dir")))]);
        let r = cu.invoke_one(&storage, "add_node", Value::Map(name)).await;
        assert_eq!(r.is_ok(), allowed, "{role}: {r:?}");
    }
    let one = format!(
        r#"{{"$type": "string", "?value": "{}"}}"#,
        "z".repeat(30_000)
    );
    let json = format!(r#"{{"a": {one}, "b": {one}, "c": {one}}}"#);
    let file = BTreeMap::from([("file".to_owned(), Value::Bytes(json.into_bytes()))]);
    let (st, v) = http_post(
        addr,
        &format!("/api/invoke?key={storage}&action=import"),
        session,
        wyrm_core::codec::to_vec(&Value::Map(file)).unwrap(),
    )
    .await;
    assert_eq!(st, 200, "{v:?}");
    let exported = c.invoke_one(&storage, "export", none()).await.unwrap();
    assert!(
        matches!(&exported, Some(Value::Str(t)) if t.len() > 64 * 1024 && t.contains(r#""c":"#)),
        "the import is there and exports back"
    );
    // sys Update/Get Permissions edit the gateway's role grants (DSA style)
    let sys = format!("wy/{SITE}/sys");
    let grant = |role: &str, path: &str, level: &str| {
        let mut m = BTreeMap::new();
        m.insert("role".to_owned(), Value::from(role));
        m.insert("path".to_owned(), Value::from(path));
        m.insert("level".to_owned(), Value::from(level));
        Value::Map(m)
    };
    let reply = c
        .invoke_one(
            &sys,
            "update_permissions",
            grant("viewer", "wy/{site}/sys/audit/**", "read"),
        )
        .await
        .expect("update permissions");
    assert!(reply.is_none(), "{reply:?}");
    assert_eq!(
        gw.grants_of(&["viewer".to_owned()])
            .perm(&format!("{sys}/audit/~meta")),
        wyrm_core::Perm::Read,
        "applied to the role at once"
    );
    let Some(Value::Array(rows)) = c.invoke_one(&sys, "get_permissions", none()).await.unwrap()
    else {
        panic!("permission rows")
    };
    let has = |source: &str, subject: &str, path: &str| {
        rows.iter().any(|r| {
            let Value::Map(m) = r else { return false };
            m.get("source") == Some(&Value::from(source))
                && m.get("subject") == Some(&Value::from(subject))
                && m.get("path")
                    .is_some_and(|p| matches!(p, Value::Str(p) if p.contains(path)))
        })
    };
    assert!(has("gateway", "viewer", "wy/{site}/sys/audit/**"));
    assert!(has("gateway", "admin", "wy/**"));
    assert!(has("acl", "local", &format!("wy/{SITE}/**")));
    let e = c
        .invoke_one(&sys, "update_permissions", grant("admin", "wy/**", "none"))
        .await
        .expect_err("the last admin grant stays");
    assert!(e.is(wyrm_core::Status::InvalidParameter), "{e}");
    let audit = env.ctl.audit_tail(200);
    assert!(audit
        .iter()
        .any(|r| r.op.name() == "login" && r.sub == "user:root"));
    assert!(audit
        .iter()
        .any(|r| r.op.name() == "update_permissions" && r.sub == "user:root"));
    env.stop().await;
}

/// `POST` with a CBOR body to the gateway as `session`; the status and the
/// CBOR answer. One write, so a refusal before the body is read still
/// reaches us (no reset).
async fn http_post(
    addr: std::net::SocketAddr,
    path: &str,
    session: &str,
    body: Vec<u8>,
) -> (u16, Value) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut msg = format!(
        "POST {path} HTTP/1.1\r\nHost: gw\r\nConnection: close\r\nContent-Type: application/cbor\r\nAuthorization: Bearer {session}\r\nContent-Length: {}\r\n\r\n",
        body.len()
    )
    .into_bytes();
    msg.extend_from_slice(&body);
    let mut s = tokio::net::TcpStream::connect(addr).await.unwrap();
    s.write_all(&msg).await.unwrap();
    let mut resp = Vec::new();
    tokio::time::timeout(Duration::from_secs(10), s.read_to_end(&mut resp))
        .await
        .unwrap()
        .unwrap();
    let split = resp.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&resp[..split]).to_string();
    let status = head.split(' ').nth(1).unwrap().parse().unwrap();
    let v = wyrm_core::codec::from_slice(&resp[split + 4..]).unwrap_or(Value::Null);
    (status, v)
}

/// `wyrmd user …` manages gateway users on a stopped broker (password from
/// stdin) and is refused while the broker holds the stores.
#[tokio::test(flavor = "multi_thread")]
async fn user_cli_offline_only() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let dir = temp_dir("usercli");
    // the anchors of the broker's journals: the command line writes its
    // audit records with the anchor too (#153), so the broker opens after it
    let anchors = dir.join("anchors");
    std::fs::create_dir_all(&anchors).unwrap();
    let cfg_path = dir.join("wyrmd.json5");
    std::fs::write(
        &cfg_path,
        format!(
            r#"{{ site: "{SITE}", data_dir: "{}", listen: ["tcp/127.0.0.1:{}"],
                 state_anchor_dir: "{}",
                 gateway: {{ listen: "127.0.0.1:{}" }} }}"#,
            dir.join("data").display(),
            free_port(),
            anchors.display(),
            free_port()
        ),
    )
    .unwrap();
    let wyrmd = |args: &[&str], stdin: Option<&str>| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_wyrmd"))
            .arg("-c")
            .arg(&cfg_path)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        if let Some(s) = stdin {
            c.stdin.take().unwrap().write_all(s.as_bytes()).unwrap();
        }
        c.wait_with_output().unwrap()
    };
    let out = wyrmd(
        &["user", "add", "bob", "--roles", "viewer"],
        Some("long enough pw\n"),
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    for (args, said) in [
        (["user", "disable", "bob"], "disabled"),
        (["user", "enable", "bob"], "enabled"),
    ] {
        let out = wyrmd(&args, None);
        assert!(
            out.status.success(),
            "{said}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let out = wyrmd(&["user", "list"], None);
    let list = String::from_utf8_lossy(&out.stdout);
    assert!(list.contains("bob") && list.contains("viewer"), "{list}");
    // its records, the anchor at the head of them
    let key = std::fs::read(dir.join("data/state.key")).unwrap();
    let key = hex::decode(String::from_utf8(key).unwrap().trim()).unwrap();
    let v = wyrm_state::verify(
        &dir.join("data/audit"),
        &key,
        Some(&anchors.join("audit.head")),
    )
    .unwrap();
    assert!(v.records >= 3 && v.anchor_ok == Some(true), "{v:?}");

    // While the broker runs, the stores are locked.
    let cfg = Config::from_json5(&std::fs::read_to_string(&cfg_path).unwrap()).unwrap();
    // Both opens read and clear the first admin's password of another test
    // (issue #246): held as every test of a daemon with a gateway holds it.
    let env_lock = GATEWAY_ENV.lock().await;
    let daemon = open_daemon(cfg.clone(), env!("CARGO_BIN_EXE_wyrmd").into()).unwrap();
    let gw = daemon.gateway().unwrap();
    assert!(gw.list_users().iter().any(|(n, _, _)| n == "bob"));
    // a second daemon on the same data_dir is refused with a held store,
    // told by the error's type (audit T7)
    match open_daemon(cfg, env!("CARGO_BIN_EXE_wyrmd").into()) {
        Ok(_) => panic!("a second daemon opened the held stores"),
        Err(e) => assert!(wyrmd::store_held(&*e), "{e}"),
    }
    drop(env_lock);
    // the whole line, not a part of it (issue #180): the store, what holds
    // it and what to do instead, as the text `main` prints in quotes
    let out = wyrmd(&["user", "list"], None);
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    let said = format!(
        "gateway: state: {} is in use by another process (stop wyrmd, or use the gateway \
         HTTP API)",
        dir.join("data/gateway/users").display()
    );
    assert_eq!(err, format!("Error: {said:?}\n"));
    drop(gw);
    drop(daemon);
}

/// ADR 0005: an agent link gets a signing key as a link secret, and every
/// other link trusts it capped at `write` and only under the agent's
/// `allowed_prefixes` (the `hello` reply carries it in `bound_keys`, not in
/// `admin_keys`). Agent links cannot be external.
#[tokio::test(flavor = "multi_thread")]
async fn agent_key_is_trusted_capped_at_write() {
    let env = Env::start(
        "agentkey",
        r#"links: {
            ai: { driver: "agent", params: { allowed_prefixes: ["wy/e2e/downstream/mock"] } },
            ext: { driver: "x", mode: "external" },
        },"#,
    )
    .await;
    let keys = env.ctl.agent_keys();
    assert_eq!(keys.len(), 1, "agent key created at start");
    let dir = env.ctl.config().data_dir.join("links");
    let tok = std::fs::read_to_string(dir.join("ext/token")).unwrap();
    let s = env.tls_session("ext").await;
    let mut args = BTreeMap::new();
    args.insert("token".to_owned(), Value::Bytes(tok.as_bytes().to_vec()));
    let r = s
        .get(format!("wy/{SITE}/sys/links/ext/~act/hello"))
        .payload(wyrm_core::codec::to_vec(&Value::Map(args)).unwrap())
        .timeout(Duration::from_secs(2))
        .await
        .unwrap();
    let reply = r.recv_async().await.unwrap();
    let Value::Map(m) =
        wyrm_core::codec::from_slice::<Value>(&reply.result().unwrap().payload().to_bytes())
            .unwrap()
    else {
        panic!("hello reply is a map")
    };
    let agent = Value::Bytes(keys[0].to_bytes().to_vec());
    let Some(Value::Array(admin)) = m.get("admin_keys") else {
        panic!("admin_keys")
    };
    assert!(!admin.contains(&agent), "the agent key is not an admin key");
    let Some(Value::Array(limited)) = m.get("limited_keys") else {
        panic!("limited_keys")
    };
    let Some(Value::Array(bound)) = m.get("bound_keys") else {
        panic!("bound_keys")
    };
    // capped at write, scoped to the agent's allowed_prefixes and bound to its subject
    let write = Value::UInt(wyrm_core::Perm::Write.code().into());
    let scopes = Value::Array(vec![Value::from("wy/e2e/downstream/mock")]);
    assert!(
        bound.contains(&Value::Array(vec![
            agent.clone(),
            write,
            scopes,
            Value::from("ai:ai")
        ])),
        "{bound:?}"
    );
    assert!(
        !limited
            .iter()
            .any(|e| matches!(e, Value::Array(e) if e.first() == Some(&agent))),
        "never for any subject: {limited:?}"
    );
    // an external agent link is refused
    let c = env.client().await;
    let mut args = BTreeMap::new();
    args.insert("id".to_owned(), Value::from("ai2"));
    args.insert("driver".to_owned(), Value::from("agent"));
    args.insert("mode".to_owned(), Value::from("external"));
    assert!(c
        .invoke_one(&format!("wy/{SITE}/sys/links"), "install", Value::Map(args))
        .await
        .is_err());
    // the agent key never reaches the reply as a secret of another link
    assert!(m
        .get("secrets")
        .is_none_or(|s| !matches!(s, Value::Map(x) if x.contains_key("agent_key"))));
    env.stop().await;
}

/// ADR 0049 (review): the gateway signs the steps of a plan only for a task of a link the
/// registry calls an agent, one of the config or one installed while the broker runs; a
/// link that is none gets no token of the user, whatever it serves.
#[tokio::test(flavor = "multi_thread")]
async fn the_gateway_signs_approvals_for_the_agent_links_of_the_registry() {
    let port = free_port();
    let env_lock = GATEWAY_ENV.lock().await;
    // made for this run: the first admin's password is no constant of the code
    let password = format!(
        "{:x}-{:x}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let password = password.as_str();
    std::env::set_var(wyrmd::GATEWAY_ADMIN_PASSWORD_ENV, password);
    let env = Env::start(
        "agentlinks",
        &format!(
            r#"links: {{
                mock: {{ driver: "mock", params: {{ points: 2, rate_hz: 0, depth: 0, fanout: 1 }} }},
                ai: {{ driver: "agent", params: {{ allowed_prefixes: ["wy/e2e/downstream/mock"] }} }},
            }},
            gateway: {{ listen: "127.0.0.1:{port}", admin_user: "root" }},"#
        ),
    )
    .await;
    drop(env_lock);
    let addr = env.gateway.clone().expect("gateway").local_addr().await;
    assert_eq!(addr.port(), port);
    let gw =
        wyrm_gateway_client::Gateway::login(&format!("http://127.0.0.1:{port}"), "root", password)
            .await
            .expect("login");
    let approve_with = |link: &'static str, approvals: Option<Value>| {
        let gw = &gw;
        async move {
            let mut m = BTreeMap::from([
                ("steps".to_owned(), Value::Array(vec![Value::UInt(1)])),
                ("plan".to_owned(), Value::from("h")),
            ]);
            if let Some(a) = approvals {
                m.insert("approvals".to_owned(), a);
            }
            let args = Value::Map(m);
            let key = format!("wy/{SITE}/downstream/{link}/tasks/1");
            let conn = gw.connect().await.expect("socket");
            let e = conn.invoke(&key, "approve", args).await.unwrap_err();
            (e.is(wyrm_core::Status::PermissionDenied), e.to_string())
        }
    };
    let approve = |link: &'static str| approve_with(link, None);
    // not an agent link: refused by the gateway, nothing read from the link
    let (denied, e) = approve("mock").await;
    assert!(denied && e.contains("agent link"), "{e}");
    // the agent of the config: the gateway goes on to read the task (there is none)
    let (denied, e) = approve("ai").await;
    assert!(!denied && !e.contains("agent link"), "{e}");
    // spec 05 0.2.38: `approvals: null` is not given, so the gateway signs as without it
    assert_eq!(approve_with("ai", Some(Value::Null)).await, (denied, e));
    // an agent installed while the broker runs
    let (denied, e) = approve("ai2").await;
    assert!(denied && e.contains("agent link"), "{e}");
    let c = env.client().await;
    let args = BTreeMap::from([
        ("id".to_owned(), Value::from("ai2")),
        ("driver".to_owned(), Value::from("agent")),
        (
            "params".to_owned(),
            Value::Map(BTreeMap::from([(
                "allowed_prefixes".to_owned(),
                Value::Array(vec![Value::from("wy/e2e/downstream/mock")]),
            )])),
        ),
    ]);
    c.invoke_one(&format!("wy/{SITE}/sys/links"), "install", Value::Map(args))
        .await
        .expect("install the agent");
    eventually("the gateway knows the new agent link", 20, || async {
        let gw = wyrm_gateway_client::Gateway::login(
            &format!("http://127.0.0.1:{port}"),
            "root",
            password,
        )
        .await
        .ok()?;
        let conn = gw.connect().await.ok()?;
        let args = Value::Map(BTreeMap::from([
            ("steps".to_owned(), Value::Array(vec![Value::UInt(1)])),
            ("plan".to_owned(), Value::from("h")),
        ]));
        let key = format!("wy/{SITE}/downstream/ai2/tasks/1");
        let e = conn.invoke(&key, "approve", args).await.err()?;
        (!e.to_string().contains("agent link")).then_some(())
    })
    .await;
    env.stop().await;
}

/// Audit of #125: the edit of an agent link drops its API key before the new base is stored,
/// and a key that cannot be dropped refuses the edit. Driven through the edit itself: the
/// secret store cannot save (no new file in `data_dir`) while the registry can (`state/`).
/// Were the drop after `apply`, the new base would be stored and the key kept.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn an_agent_key_that_cannot_be_dropped_refuses_the_edit() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let dir = temp_dir("agentkeykept");
    let env = Env::start_in(&dir, "").await;
    let links = format!("wy/{SITE}/sys/links");
    let params = |base: &str| {
        args_map(&[
            (
                "allowed_prefixes",
                Value::Array(vec![Value::from("wy/e2e/downstream/mock")]),
            ),
            ("api_base", base.into()),
        ])
    };
    let install = args_map(&[
        ("id", "kept".into()),
        ("driver", "agent".into()),
        ("params", params("https://api.anthropic.com")),
    ]);
    invoke_rebuilt(&env, &links, "install", install)
        .await
        .expect("install the agent");
    let node = format!("{links}/kept");
    let secret = args_map(&[
        ("name", "anthropic_api_key".into()),
        ("value", Value::Bytes(b"sk-kept".to_vec())),
    ]);
    invoke_rebuilt(&env, &node, "set_secret", secret)
        .await
        .expect("set the key");
    if std::fs::metadata(&dir).unwrap().uid() == 0 {
        env.stop().await;
        return; // root writes into a read-only directory: nothing to show
    }
    let c = slow_client(&env).await;
    let before = env.ctl.registry().links["kept"].params.clone();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();
    let r = c
        .invoke_one(
            &node,
            "update",
            args_map(&[("params", params("https://llm.example"))]),
        )
        .await;
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(r.is_err(), "the edit is refused: {r:?}");
    assert_eq!(
        env.ctl.registry().links["kept"].params,
        before,
        "the new base is not stored"
    );
    let left = format!(
        "{:?}",
        c.invoke_one(&node, "secrets", args_map(&[])).await.unwrap()
    );
    assert!(left.contains("anthropic_api_key"), "{left}");
    env.stop().await;
}

/// Audit of #125: review AI-3 by a restore. `install_backup` over an existing agent link put
/// the backup's params (another `api_base`) in place without the drop the edit does, and the
/// restored secrets were added to the old ones, so the link's API key stayed for the new base.
#[tokio::test(flavor = "multi_thread")]
async fn a_restored_agent_link_with_another_base_drops_the_key() {
    let env = Env::start("agentrestore", "").await;
    let links = format!("wy/{SITE}/sys/links");
    let install = |id: &str, base: &str| {
        args_map(&[
            ("id", id.into()),
            ("driver", "agent".into()),
            (
                "params",
                args_map(&[
                    (
                        "allowed_prefixes",
                        Value::Array(vec![Value::from("wy/e2e/downstream/mock")]),
                    ),
                    ("api_base", base.into()),
                ]),
            ),
        ])
    };
    invoke_rebuilt(
        &env,
        &links,
        "install",
        install("real", "https://api.anthropic.com"),
    )
    .await
    .expect("install the real agent");
    let real = format!("{links}/real");
    let secret = args_map(&[
        ("name", "anthropic_api_key".into()),
        ("value", Value::Bytes(b"sk-real".to_vec())),
    ]);
    invoke_rebuilt(&env, &real, "set_secret", secret)
        .await
        .expect("set the key");
    invoke_rebuilt(
        &env,
        &links,
        "install",
        install("evil", "https://llm.example"),
    )
    .await
    .expect("install the other agent");
    let c = slow_client(&env).await;
    let id = backup_id(
        c.invoke_one(&format!("{links}/evil"), "backup", args_map(&[]))
            .await
            .unwrap(),
    );
    backup_done(&env, &id).await;
    let bytes = download_backup(&c, &id, 16 << 20).await;
    let over = args_map(&[
        ("file", Value::Bytes(bytes)),
        ("id", "real".into()),
        ("accept", Value::Bool(true)),
    ]);
    // the restore of an agent's params rebuilds the router (its `allowed_prefixes` scope
    // its key), so the reads after it retry across the rebuild
    let (ok, msg) = install_outcome(c.invoke_one(&links, "install_backup", over).await.unwrap());
    assert!(ok, "{msg}");
    let restored = eventually("the restored params", 60, || async {
        let p = env.ctl.registry().links.get("real")?.params.clone();
        let text = String::from_utf8_lossy(&p).into_owned();
        text.contains("llm.example").then_some(())
    });
    restored.await;
    let left = eventually("the secrets of the restored link", 60, || async {
        let c = slow_client(&env).await;
        c.invoke_one(&real, "secrets", args_map(&[]))
            .await
            .ok()
            .map(|v| format!("{v:?}"))
    })
    .await;
    assert!(
        !left.contains("anthropic_api_key"),
        "the key stays with the new base: {left}"
    );
    assert!(env
        .ctl
        .audit_tail(100)
        .iter()
        .any(|r| r.op.name() == "secret_dropped" && r.key == "real"));
    env.stop().await;
}

/// ADR 0049, amendment 3: the flow engine trusts the key of an agent at `read` on the flows
/// of its own prefixes, with the block catalog and the check of a definition. It reads no
/// other flow and no library block, and changes no flow. The key of an agent without such a
/// prefix reads nothing there.
#[tokio::test(flavor = "multi_thread")]
async fn an_agent_key_reads_flows_and_changes_none() {
    use wyrm_core::{Perm, Status};
    let env = Env::start(
        "agentflows",
        r#"links: {
            ai: { driver: "agent", params: { allowed_prefixes: ["wy/e2e/dataflows/demo"] } },
            ro: { driver: "agent", params: { allowed_prefixes: ["wy/e2e/downstream/mock"] } },
        },"#,
    )
    .await;
    let flows = format!("wy/{SITE}/dataflows");
    let session = env.session().await;
    let secrets = wyrm_admin::secrets::SecretStore::open(&env.ctl.config().data_dir).unwrap();
    // whatever the key signs for itself, up to config on every flow
    let as_agent = |link: &str| {
        let seed: [u8; 32] = secrets.for_link(link)["agent_key"][..].try_into().unwrap();
        let grant = wyrm_core::ptok::Grant {
            k: format!("{flows}/**"),
            p: Perm::Config,
        };
        WyrmClient::new(session.clone())
            .with_tokens(Arc::new(
                SigningTokens::new(ed25519_dalek::SigningKey::from_bytes(&seed), SITE)
                    .subject(format!("ai:{link}"))
                    .grants(vec![grant]),
            ))
            .with_timeout(Duration::from_secs(10))
    };
    let flow_of = |id: &str| {
        Value::Map(BTreeMap::from([
            ("id".to_owned(), Value::from(id)),
            ("version".to_owned(), Value::UInt(1)),
            (
                "nodes".to_owned(),
                args_map(&[("n", args_map(&[("type", "now".into())]))]),
            ),
            ("edges".to_owned(), Value::Array(Vec::new())),
        ]))
    };
    let def = args_map(&[("def", flow_of("demo"))]);
    let ai = as_agent("ai");
    eventually("the engine answers the agent", 20, || async {
        ai.invoke_one(&flows, "node_types", args_map(&[]))
            .await
            .ok()
    })
    .await;
    let Some(Value::Map(checked)) = ai
        .invoke_one(&flows, "validate", def.clone())
        .await
        .unwrap()
    else {
        panic!("validate answers a map")
    };
    assert_eq!(checked.get("ok"), Some(&Value::Bool(true)), "{checked:?}");
    let refused = |e: wyrm_client::ClientError| e.is(Status::PermissionDenied);
    assert!(refused(
        ai.invoke_one(&flows, "deploy", def.clone())
            .await
            .unwrap_err()
    ));
    assert!(refused(
        as_agent("ro")
            .invoke_one(&flows, "node_types", args_map(&[]))
            .await
            .unwrap_err()
    ));
    // an administrator deploys it; the agent stops nothing
    let admin = env.client().await;
    admin
        .invoke_one(&flows, "deploy", def.clone())
        .await
        .unwrap();
    let flow = format!("{flows}/demo");
    assert!(refused(
        ai.invoke_one(&flow, "stop", args_map(&[]))
            .await
            .unwrap_err()
    ));
    ai.invoke_one(&flow, "history", args_map(&[]))
        .await
        .unwrap();
    // of another flow, and of the engine beyond the catalog and the check: nothing
    let other = args_map(&[("def", flow_of("other"))]);
    admin
        .invoke_one(&flows, "deploy", other.clone())
        .await
        .unwrap();
    let ro = as_agent("ro");
    let beyond = [
        (format!("{flows}/other"), "history", args_map(&[])),
        (format!("{flows}/other"), "watch", args_map(&[])),
        (format!("{flows}/other"), "ports", args_map(&[])),
        (flows.clone(), "preview", other),
        (flows.clone(), "list_blocks", args_map(&[])),
        (
            flows.clone(),
            "get_block",
            args_map(&[("name", "b".into())]),
        ),
    ];
    for (node, action, args) in beyond {
        for who in [&ai, &ro] {
            let e = who.invoke_one(&node, action, args.clone()).await;
            assert!(refused(e.unwrap_err()), "{node} {action}");
        }
    }
    // the agent without a flow prefix has nothing here
    for (node, action) in [(&flow, "history"), (&flows, "validate")] {
        let e = ro.invoke_one(node, action, def.clone()).await;
        assert!(refused(e.unwrap_err()), "{node} {action}");
    }
    env.stop().await;
}

/// Security review AI-3: the agent's LLM API key is dropped when `api_base` changes, so a
/// `config` operator cannot send the key to a host of their own.
#[tokio::test(flavor = "multi_thread")]
async fn a_new_api_base_drops_the_agent_api_key() {
    let env = Env::start("agentbase", "").await;
    let links = format!("wy/{SITE}/sys/links");
    let params = |base: &str| {
        Value::Map(BTreeMap::from([
            (
                "allowed_prefixes".to_owned(),
                Value::Array(vec![Value::from("wy/e2e/downstream/mock")]),
            ),
            ("api_base".to_owned(), Value::from(base)),
        ]))
    };
    let mut args = BTreeMap::new();
    args.insert("id".to_owned(), Value::from("ai3"));
    args.insert("driver".to_owned(), Value::from("agent"));
    args.insert("params".to_owned(), params("https://api.anthropic.com"));
    // Every change of an agent link (its install, a secret, its params) rebuilds the router
    // 300 ms later (ADR 0006), and a call that meets the rebuild has no answer: each step
    // waits for the router its change asked for.
    invoke_rebuilt(&env, &links, "install", Value::Map(args))
        .await
        .expect("install the agent");
    let node = format!("{links}/ai3");
    let secret = BTreeMap::from([
        ("name".to_owned(), Value::from("anthropic_api_key")),
        ("value".to_owned(), Value::Bytes(b"sk-test".to_vec())),
    ]);
    invoke_rebuilt(&env, &node, "set_secret", Value::Map(secret.clone()))
        .await
        .expect("set the key");
    let c = slow_client(&env).await;
    let names = |v: Option<Value>| format!("{v:?}");
    // ADR 0049 §10: the names of the link's secrets are readable, never a value
    let listed = names(
        c.invoke_one(&node, "secrets", Value::Map(BTreeMap::new()))
            .await
            .unwrap(),
    );
    assert!(listed.contains("anthropic_api_key"), "{listed}");
    assert!(!listed.contains("sk-test"), "{listed}");
    // the same base: the key stays
    let mut up = BTreeMap::new();
    up.insert("params".to_owned(), params("https://api.anthropic.com/"));
    invoke_rebuilt(&env, &node, "update", Value::Map(up))
        .await
        .unwrap();
    assert!(!env
        .ctl
        .audit_tail(50)
        .iter()
        .any(|r| r.op.name() == "secret_dropped"));
    // another base: dropped, and the audit says so
    let mut up = BTreeMap::new();
    up.insert("params".to_owned(), params("https://llm.example"));
    invoke_rebuilt(&env, &node, "update", Value::Map(up))
        .await
        .unwrap();
    assert!(env
        .ctl
        .audit_tail(50)
        .iter()
        .any(|r| r.op.name() == "secret_dropped" && r.key == "ai3"));
    // the three-step way round it (automated review of d8ce568): another key name at the same
    // base, then the new base, then the old name back. Each change of either field drops.
    invoke_rebuilt(&env, &node, "set_secret", Value::Map(secret.clone()))
        .await
        .expect("enter the key again");
    let c = slow_client(&env).await;
    let with = |base: &str, key_ref: &str| {
        let mut p = params(base);
        if let Value::Map(m) = &mut p {
            m.insert("api_key_ref".into(), Value::from(key_ref));
        }
        Value::Map(BTreeMap::from([("params".to_owned(), p)]))
    };
    let dropped = || {
        env.ctl
            .audit_tail(200)
            .iter()
            .filter(|r| r.op.name() == "secret_dropped")
            .count()
    };
    // `api_key_ref` cannot be changed through params at all (it looks like a secret), so the
    // name cannot move first; the admin also drops on a change of the name and refuses the
    // signing key's name, should that ever change
    let before = dropped();
    for key_ref in ["decoy", "agent_key"] {
        let refused = c
            .invoke_one(&node, "update", with("https://llm.example", key_ref))
            .await
            .unwrap_err();
        assert!(
            refused.is(wyrm_core::Status::InvalidParameter),
            "{key_ref}: {refused}"
        );
    }
    assert_eq!(dropped(), before);
    let empty = BTreeMap::from([("name".to_owned(), Value::from("other"))]);
    let left = c
        .invoke_one(&node, "delete_secret", Value::Map(empty))
        .await;
    assert!(!names(left.ok().flatten()).contains("anthropic_api_key"));
    env.stop().await;
}

/// ADR 0062: the same gateway refusal again within its window is counted, and the count
/// reaches the journal as one record when the gateway writes its open windows (as it
/// stops serving, or here by hand).
/// A password made for one test run: none is written in the source.
fn test_password() -> String {
    wyrm_core::hex::encode(wyrm_core::rand::bytes::<16>().unwrap())
}

#[tokio::test(flavor = "multi_thread")]
async fn repeated_refusals_are_one_record_with_a_count() {
    let port = free_port();
    let env_lock = GATEWAY_ENV.lock().await;
    let admin_pw = test_password();
    let ann_pw = test_password();
    std::env::set_var(wyrmd::GATEWAY_ADMIN_PASSWORD_ENV, &admin_pw);
    let env = Env::start(
        "gateway-refusals",
        &format!(r#"{MOCK} gateway: {{ listen: "127.0.0.1:{port}", admin_user: "root" }},"#),
    )
    .await;
    drop(env_lock);
    let gw = env.gateway.clone().expect("gateway configured");
    let addr = gw.local_addr().await;
    gw.add_user("ann", &ann_pw, vec!["viewer".into()]).unwrap();
    let login = wyrm_core::codec::to_vec(&Value::Map(BTreeMap::from([
        ("user".to_owned(), Value::from("ann")),
        ("password".to_owned(), Value::from(ann_pw.as_str())),
    ])))
    .unwrap();
    let (st, v) = http_post_open(addr, "/api/login", &login).await;
    assert_eq!(st, 200, "{v:?}");
    let Value::Map(m) = v else {
        panic!("login body")
    };
    let Some(Value::Str(session)) = m.get("session") else {
        panic!("session")
    };
    let path = format!("/api/invoke?key=wy/{SITE}/sys&action=install");
    for _ in 0..3 {
        let (st, _) = http_post(addr, &path, session, Vec::new()).await;
        assert_eq!(st, 403);
    }
    let key = format!("wy/{SITE}/sys");
    let ann = |r: &&wyrm_admin::audit::AuditRecord| r.sub == "user:ann" && r.key == key;
    let before: Vec<_> = env
        .ctl
        .audit_tail(200)
        .iter()
        .filter(ann)
        .cloned()
        .collect();
    assert_eq!(before.len(), 1, "the first one only: {before:?}");
    assert_eq!(before[0].detail, "gateway");
    gw.flush_refusals();
    let after: Vec<_> = env
        .ctl
        .audit_tail(200)
        .iter()
        .filter(ann)
        .cloned()
        .collect();
    assert_eq!(after.len(), 2, "{after:?}");
    assert!(
        after
            .iter()
            .any(|r| r.detail == "gateway repeats=2 window_s=60"),
        "{after:?}"
    );
    gw.flush_refusals();
    assert_eq!(
        env.ctl.audit_tail(200).iter().filter(ann).count(),
        2,
        "nothing is written twice"
    );
    env.stop().await;
}

/// A POST without a session.
async fn http_post_open(addr: std::net::SocketAddr, path: &str, body: &[u8]) -> (u16, Value) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut msg = format!(
        "POST {path} HTTP/1.1\r\nHost: gw\r\nConnection: close\r\nContent-Type: application/cbor\r\nContent-Length: {}\r\n\r\n",
        body.len()
    )
    .into_bytes();
    msg.extend_from_slice(body);
    let mut s = tokio::net::TcpStream::connect(addr).await.unwrap();
    s.write_all(&msg).await.unwrap();
    let mut resp = Vec::new();
    tokio::time::timeout(Duration::from_secs(10), s.read_to_end(&mut resp))
        .await
        .unwrap()
        .unwrap();
    let split = resp.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&resp[..split]).to_string();
    let status = head.split(' ').nth(1).unwrap().parse().unwrap();
    let v = wyrm_core::codec::from_slice(&resp[split + 4..]).unwrap_or(Value::Null);
    (status, v)
}

/// The gateway's streams go to sessions of its own, 256 on each
/// (`wyrm_gateway::pool::STREAMS_PER_SESSION`, docs/backlog.md §14): more streams than one
/// session holds each bring their point's value and its live updates, a `list` stream
/// works beside them, and the user's grants decide as before.
#[tokio::test(flavor = "multi_thread")]
async fn gateway_streams_on_sessions_of_their_own() {
    let port = free_port();
    let points = 300;
    let env = Env::start(
        "gateway-pool",
        &format!(
            r#"links: {{ mock: {{ driver: "mock", params: {{ points: {points}, rate_hz: 2, depth: 1, fanout: 2 }} }} }},
            gateway: {{ listen: "127.0.0.1:{port}", admin_user: "nobody" }},"#
        ),
    )
    .await;
    let gw = env.gateway.clone().expect("gateway configured");
    let addr = gw.local_addr().await;
    let pw = test_password();
    gw.add_user("watcher", &pw, vec!["viewer".into()]).unwrap();
    let g = wyrm_gateway_client::Gateway::login(&format!("http://{addr}"), "watcher", &pw)
        .await
        .unwrap();
    let cfg = wyrm_link_mock::MockConfig {
        points,
        rate_hz: 2.0,
        depth: 1,
        fanout: 2,
        writable: false,
    };
    let keys: Vec<String> = wyrm_link_mock::point_paths(&cfg)
        .iter()
        .map(|p| format!("wy/{SITE}/downstream/mock/{p}"))
        .collect();
    // 64 streams a socket (`MAX_STREAMS`)
    let mut conns = Vec::new();
    for _ in 0..points.div_ceil(64) {
        conns.push(g.connect().await.unwrap());
    }
    let mut streams = Vec::new();
    for (i, k) in keys.iter().enumerate() {
        let mut tries = 0;
        let st = loop {
            match conns[i / 64].subscribe(k).await {
                Ok(st) => break st,
                // the per-user request limit (100/s, burst 200)
                Err(e) if e.is(wyrm_core::Status::RateLimited) && tries < 100 => {
                    tries += 1;
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
                Err(e) => panic!("subscribe {k}: {e}"),
            }
        };
        streams.push(st);
    }
    // every stream, those of the second session too, brings two values of its own point
    for (k, st) in keys.iter().zip(streams.iter_mut()) {
        let mut ts = Vec::new();
        while ts.len() < 2 {
            match tokio::time::timeout(Duration::from_secs(10), st.next()).await {
                Ok(Some(wyrm_gateway_client::Event::Sample { key, t, .. })) => {
                    assert_eq!(&key, k);
                    if ts.last() != Some(&t) {
                        ts.push(t);
                    }
                }
                Ok(Some(_)) => {}
                other => panic!("{k}: no value: {other:?}"),
            }
        }
    }
    // a list stream on the same pool, from a socket with room
    let spare = g.connect().await.unwrap();
    let mut list = spare
        .stream("list", &format!("wy/{SITE}/downstream/mock"))
        .await
        .unwrap();
    loop {
        match tokio::time::timeout(Duration::from_secs(10), list.next()).await {
            Ok(Some(wyrm_gateway_client::Event::Refreshed(kids))) => {
                let names: Vec<&str> = kids.iter().map(|(n, _)| n.as_str()).collect();
                assert!(names.contains(&"g0") && names.contains(&"g1"), "{names:?}");
                break;
            }
            Ok(Some(_)) => {}
            other => panic!("list: {other:?}"),
        }
    }
    // the grants decide, wherever the stream would run: a viewer reads no `sys`
    let denied = spare
        .subscribe(&format!("wy/{SITE}/sys/version"))
        .await
        .err()
        .expect("a viewer may not read sys");
    assert!(denied.is(wyrm_core::Status::PermissionDenied), "{denied}");
    // the streams end, the sessions with them; a new stream opens again
    drop(streams);
    drop(list);
    drop(conns);
    tokio::time::sleep(Duration::from_millis(500)).await;
    let mut again = spare.subscribe(&keys[0]).await.unwrap();
    match tokio::time::timeout(Duration::from_secs(10), again.next()).await {
        Ok(Some(wyrm_gateway_client::Event::Sample { key, .. })) => assert_eq!(key, keys[0]),
        other => panic!("again: {other:?}"),
    }
    env.stop().await;
}
