//! End-to-end tests: packages.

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
use wyrm_client::{SigningTokens, WyrmClient};
use wyrm_core::Value;

#[path = "../../wyrm-wasm-host/tests/guests/mod.rs"]
mod guests;

/// DSA "Install Link ▸ from Zip": a package runs as a process link; a second
/// link reuses it; a new version replaces it and restarts its links; a bad
/// zip answers `success: false`.
#[tokio::test(flavor = "multi_thread")]
async fn install_link_from_zip() {
    let env = Env::start("pkgzip", "").await;
    let links = format!("wy/{SITE}/sys/links");
    let install = |name: &str, zip: Vec<u8>| {
        Value::Map(BTreeMap::from([
            ("name".to_owned(), Value::from(name)),
            ("zip".to_owned(), Value::Bytes(zip)),
        ]))
    };
    let outcome = |v: Option<Value>| -> (bool, String) {
        let Some(Value::Map(m)) = v else {
            panic!("result map: {v:?}")
        };
        let ok = m.get("success") == Some(&Value::Bool(true));
        let msg = match m.get("message") {
            Some(Value::Str(s)) => s.clone(),
            other => panic!("message: {other:?}"),
        };
        (ok, msg)
    };
    // Each process link install rebuilds the router: every call retries
    // until the broker answers (Ok, or an error from the admin itself).
    let call = |key: String, action: &'static str, args: Value| {
        let env = &env;
        async move {
            eventually(action, 20, || {
                let (key, args) = (key.clone(), args.clone());
                async move {
                    let s = env.try_session().await?;
                    let seed = ed25519_dalek::SigningKey::from_bytes(&SEED);
                    let c = WyrmClient::new(s)
                        .with_tokens(Arc::new(SigningTokens::new(seed, SITE)))
                        .with_timeout(Duration::from_secs(3));
                    match c.invoke_one(&key, action, args).await {
                        Ok(v) => Some(Ok(v)),
                        Err(e) if e.is(wyrm_core::Status::InvalidParameter) => Some(Err(e)),
                        Err(_) => None,
                    }
                }
            })
            .await
        }
    };
    let (ok, msg) = outcome(
        call(
            links.clone(),
            "install_zip",
            install("pk1", mock_package("1.0.0")),
        )
        .await
        .unwrap(),
    );
    assert!(ok, "{msg}");
    let pkg = env.ctl.registry().packages["mockpkg"].clone();
    assert_eq!(pkg.version, "1.0.0");
    assert_eq!(env.ctl.registry().links["pk1"].driver, "pkg:mockpkg");
    eventually("pk1 runs as a process", 20, || async {
        let c = WyrmClient::new(env.try_session().await?);
        let ch = c
            .children(&format!("wy/{SITE}/downstream/pk1"))
            .await
            .ok()?;
        (!ch.is_empty()).then_some(())
    })
    .await;

    // a second link of the same package bytes
    let (ok, msg) = outcome(
        call(
            links.clone(),
            "install_zip",
            install("pk2", mock_package("1.0.0")),
        )
        .await
        .unwrap(),
    );
    assert!(
        ok && msg.contains("is installed") && msg.contains("pk2"),
        "{msg}"
    );

    // a new version replaces the old one
    let (ok, msg) = outcome(
        call(
            links.clone(),
            "install_zip",
            install("pk1", mock_package("1.1.0")),
        )
        .await
        .unwrap(),
    );
    assert!(ok && msg.contains("1.0.0 → 1.1.0"), "{msg}");
    // the old version is kept for a rollback (ADR 0048)
    let root = env.ctl.packages_root();
    assert!(root.join("mockpkg/1.0.0").exists() && root.join("mockpkg/1.1.0/bin/run").exists());
    assert_eq!(
        env.ctl.registry().packages["mockpkg"]
            .previous
            .as_deref()
            .map(|p| p.def.version.clone()),
        Some("1.0.0".to_owned())
    );
    // The health check of the update: pk2 was installed a moment before and
    // says hello only to the rebuilt router, so the check steps aside for
    // that rebuild and ends on the new router with both links back.
    let report = eventually("the update's health check", 90, || async {
        let p = env.ctl.registry().packages["mockpkg"].clone();
        let r = p.last_update?;
        (r.result.name() != "checking" && !env.ctl.package_updating("mockpkg")).then_some(r)
    })
    .await;
    assert_eq!(report.result.name(), "ok", "{report:?}");
    assert_eq!(report.links, ["pk1", "pk2"]);
    assert_eq!(report.gone, 0, "{report:?}");

    // a bad zip is success: false, not an error
    let (ok, msg) = outcome(
        call(
            links.clone(),
            "install_zip",
            install("pk3", b"not a zip".to_vec()),
        )
        .await
        .unwrap(),
    );
    assert!(!ok && msg.contains("zip"), "{msg}");
    // the package cannot go while links run it
    let err = call(
        format!("wy/{SITE}/sys/packages/mockpkg"),
        "remove",
        Value::Map(Default::default()),
    )
    .await
    .expect_err("in use");
    assert!(err.is(wyrm_core::Status::InvalidParameter), "{err}");
    assert!(env
        .ctl
        .audit_tail(50)
        .iter()
        .any(|r| r.op.name() == "package_install"));
    env.stop().await;
}

/// A seed directory (ADR 0051 §1) at `dir`: `seed.json` listing `entries`
/// (`{link, file, accept}`) and the `files` beside it.
fn make_seed(dir: &std::path::Path, entries: serde_json::Value, files: &[(&str, Vec<u8>)]) {
    std::fs::create_dir_all(dir).unwrap();
    let seed = serde_json::json!({ "format": "wyrm-seed/1", "links": entries });
    std::fs::write(dir.join("seed.json"), seed.to_string()).unwrap();
    for (name, bytes) in files {
        std::fs::write(dir.join(name), bytes).unwrap();
    }
}

/// The `wyrmd.json5` fields that name the seed directory `dir`.
fn seed_extra(dir: &std::path::Path) -> String {
    format!(r#"packages: {{ seed_dir: "{}" }},"#, dir.display())
}

/// `data_dir/seed.done` once the seed wrote it: `links` maps each link to
/// `ok`, `skipped: the link exists` or the message of the failure.
async fn seed_done(data: &std::path::Path) -> serde_json::Value {
    eventually("seed.done", 90, || async {
        let b = std::fs::read(data.join("seed.done")).ok()?;
        serde_json::from_slice(&b).ok()
    })
    .await
}

/// Waits until link `id` answers with nodes of its own (across rebuilds).
async fn link_runs(env: &Env, id: &str) {
    eventually(&format!("{id} runs"), 60, || async {
        let c = WyrmClient::new(env.try_session().await?).with_timeout(Duration::from_secs(3));
        let ch = c
            .children(&format!("wy/{SITE}/downstream/{id}"))
            .await
            .ok()?;
        (!ch.is_empty()).then_some(())
    })
    .await;
}

/// The audit records the seed wrote (subject `broker:seed`).
fn seed_records(env: &Env) -> Vec<wyrm_admin::audit::AuditRecord> {
    env.ctl
        .audit_tail(500)
        .into_iter()
        .filter(|r| r.sub == "broker:seed")
        .collect()
}

/// Waits until the broker answers a client again (after a start or a rebuild).
async fn broker_answers(env: &Env) {
    eventually("the broker answers", 30, || async {
        let c = WyrmClient::new(env.try_session().await?).with_timeout(Duration::from_secs(3));
        c.children(&format!("wy/{SITE}/sys/links")).await.ok()
    })
    .await;
}

/// ADR 0051 §1: on its first start the broker installs each package of its
/// seed as `install_zip` does, as `broker:seed`, and writes `seed.done`; a
/// restart installs nothing again.
#[tokio::test(flavor = "multi_thread")]
async fn seed_installs_packages_once() {
    let base = temp_dir("seedonce");
    let (data, seed) = (base.join("data"), base.join("seed"));
    make_seed(
        &seed,
        serde_json::json!([
            { "link": "sa", "file": "a.zip", "accept": true },
            { "link": "sb", "file": "b.zip" },
        ]),
        &[
            ("a.zip", driver_package("seeda", "1.0.0", "seed a", "mock")),
            ("b.zip", driver_package("seedb", "1.0.0", "seed b", "mock")),
        ],
    );
    let env = Env::start_in(&data, &seed_extra(&seed)).await;
    let done = seed_done(&data).await;
    assert_eq!(done["links"]["sa"], "ok", "{done}");
    assert_eq!(done["links"]["sb"], "ok", "{done}");
    assert!(
        done["time"].as_str().is_some_and(|t| t.ends_with('Z')),
        "{done}"
    );
    link_runs(&env, "sa").await;
    link_runs(&env, "sb").await;
    let reg = env.ctl.registry();
    assert_eq!(reg.links["sa"].driver, "pkg:seeda");
    assert_eq!(reg.packages["seedb"].version, "1.0.0");
    assert_eq!(reg.packages["seeda"].source, "seed:a.zip");
    let records = seed_records(&env);
    assert!(
        records.iter().any(|r| r.op.name() == "package_install"),
        "{records:?}"
    );
    assert!(records
        .iter()
        .any(|r| r.op.name() == "install" && r.key == "sb"));
    let marker = std::fs::read(data.join("seed.done")).unwrap();
    // the marker says all of it: the progress file goes right after it
    eventually("the progress file removed", 5, || async {
        (!data.join("seed.progress.json").exists()).then_some(())
    })
    .await;
    env.stop().await;

    // a restart: the marker is there, nothing is installed again; a progress file that a
    // run left behind its marker goes
    let progress = data.join("seed.progress.json");
    std::fs::write(&progress, "{}").unwrap();
    let env = Env::start_in(&data, &seed_extra(&seed)).await;
    broker_answers(&env).await;
    eventually("the old progress file removed", 10, || async {
        (!progress.exists()).then_some(())
    })
    .await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(seed_records(&env).len() <= records.len());
    assert_eq!(std::fs::read(data.join("seed.done")).unwrap(), marker);
    env.stop().await;
}

/// Review focus 5: the seed runs once. A seeded link that was removed stays
/// gone after a restart, and an entry that failed is not tried again, even
/// when its file is in place by then.
#[tokio::test(flavor = "multi_thread")]
async fn seed_runs_once() {
    let base = temp_dir("seedrunsonce");
    let (data, seed) = (base.join("data"), base.join("seed"));
    make_seed(
        &seed,
        serde_json::json!([
            { "link": "ra", "file": "a.zip", "accept": true },
            { "link": "rb", "file": "b.zip", "accept": true },
        ]),
        &[("a.zip", driver_package("runa", "1.0.0", "run a", "mock"))],
    );
    let env = Env::start_in(&data, &seed_extra(&seed)).await;
    let done = seed_done(&data).await;
    assert_eq!(done["links"]["ra"], "ok", "{done}");
    assert_ne!(done["links"]["rb"], "ok", "{done}");
    link_runs(&env, "ra").await;
    invoke_retry(
        &env,
        &format!("wy/{SITE}/sys/links/ra"),
        "remove",
        Value::Map(BTreeMap::new()),
    )
    .await;
    eventually("ra removed", 30, || async {
        (!env.ctl.registry().links.contains_key("ra")).then_some(())
    })
    .await;
    env.stop().await;

    std::fs::write(
        seed.join("b.zip"),
        driver_package("runb", "1.0.0", "run b", "mock"),
    )
    .unwrap();
    let env = Env::start_in(&data, &seed_extra(&seed)).await;
    broker_answers(&env).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    let reg = env.ctl.registry();
    assert!(!reg.links.contains_key("ra"));
    assert!(!reg.links.contains_key("rb"));
    assert!(!reg.packages.contains_key("runb"));
    env.stop().await;
}

/// One entry that fails (its file is missing) does not stop the next one;
/// the marker records why it failed.
#[tokio::test(flavor = "multi_thread")]
async fn a_broken_seed_entry_does_not_stop_the_others() {
    let base = temp_dir("seedbroken");
    let (data, seed) = (base.join("data"), base.join("seed"));
    make_seed(
        &seed,
        serde_json::json!([
            { "link": "bm", "file": "missing.zip", "accept": true },
            { "link": "bz", "file": "bad.zip", "accept": true },
            { "link": "bn", "file": "net.zip" },
            { "link": "bg", "file": "good.zip", "accept": true },
        ]),
        &[
            ("bad.zip", b"not a zip".to_vec()),
            // asks for a network allowlist; the entry does not accept it
            (
                "net.zip",
                driver_package_with(
                    "brokennet",
                    "1.0.0",
                    "asks for net",
                    "mock",
                    Some(serde_json::json!({ "net": ["127.0.0.1:9"] })),
                ),
            ),
            (
                "good.zip",
                driver_package("brokengood", "1.0.0", "good", "mock"),
            ),
        ],
    );
    let env = Env::start_in(&data, &seed_extra(&seed)).await;
    let done = seed_done(&data).await;
    let msg = |l: &str| done["links"][l].as_str().unwrap_or_default().to_owned();
    assert!(msg("bm").contains("missing.zip"), "{done}");
    assert!(msg("bz").contains("zip"), "{done}");
    assert_ne!(msg("bz"), "ok", "{done}");
    assert!(
        msg("bn").contains("asks for: network 127.0.0.1:9"),
        "{done}"
    );
    assert_eq!(msg("bg"), "ok", "{done}");
    link_runs(&env, "bg").await;
    let reg = env.ctl.registry();
    assert!(!reg.links.contains_key("bm") && !reg.links.contains_key("bz"));
    assert!(!reg.links.contains_key("bn") && !reg.packages.contains_key("brokennet"));
    env.stop().await;
}

/// A run cut short during an install (a power cut) goes on at the next
/// start: an entry with an outcome keeps it, an entry that started and has
/// no outcome is reported as not finished and is not installed again, the
/// others are tried.
#[tokio::test(flavor = "multi_thread")]
async fn a_seed_cut_short_goes_on_and_reports_the_cut_entry() {
    let base = temp_dir("seedcut");
    let (data, seed) = (base.join("data"), base.join("seed"));
    make_seed(
        &seed,
        serde_json::json!([
            { "link": "ca", "file": "a.zip" },
            { "link": "cb", "file": "b.zip", "accept": true },
            { "link": "cc", "file": "c.zip", "accept": true },
        ]),
        &[
            ("a.zip", driver_package("cuta", "1.0.0", "cut a", "mock")),
            ("b.zip", driver_package("cutb", "1.0.0", "cut b", "mock")),
            ("c.zip", driver_package("cutc", "1.0.0", "cut c", "mock")),
        ],
    );
    // what the cut run left: `ca` ended (failed), `cb` started
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(
        data.join("seed.progress.json"),
        serde_json::json!({ "links": {
            "ca": { "started": "2026-11-25T00:00:00Z", "outcome": "an earlier outcome" },
            "cb": { "started": "2026-11-25T00:00:01Z" },
        }})
        .to_string(),
    )
    .unwrap();
    let env = Env::start_in(&data, &seed_extra(&seed)).await;
    let done = seed_done(&data).await;
    assert_eq!(done["links"]["ca"], "an earlier outcome", "{done}");
    let cb = done["links"]["cb"].as_str().unwrap_or_default();
    assert!(cb.starts_with("started and not finished"), "{done}");
    assert_eq!(done["links"]["cc"], "ok", "{done}");
    link_runs(&env, "cc").await;
    let reg = env.ctl.registry();
    assert!(!reg.links.contains_key("ca") && !reg.links.contains_key("cb"));
    assert!(!reg.packages.contains_key("cutb"));
    env.stop().await;
}

/// A seed link whose id exists (a restored backup) is skipped before its
/// zip is read: the package installed earlier is not updated by the seed.
/// One that exists and that a cut run had started (its install ended, the
/// outcome was not written) is reported as not finished, not as skipped
/// (issue #215.10a).
#[tokio::test(flavor = "multi_thread")]
async fn seed_skips_an_existing_link() {
    let base = temp_dir("seedskip");
    let (data, seed) = (base.join("data"), base.join("seed"));
    let env = Env::start_in(&data, "").await;
    for name in ["pk1", "pk2"] {
        let args = Value::Map(BTreeMap::from([
            ("name".to_owned(), Value::from(name)),
            ("zip".to_owned(), Value::Bytes(mock_package("1.0.0"))),
            ("accept".to_owned(), Value::Bool(true)),
        ]));
        invoke_retry(&env, &format!("wy/{SITE}/sys/links"), "install_zip", args).await;
        eventually("installed", 30, || async {
            env.ctl.registry().links.contains_key(name).then_some(())
        })
        .await;
    }
    env.stop().await;

    make_seed(
        &seed,
        serde_json::json!([
            { "link": "pk1", "file": "new.zip", "accept": true },
            { "link": "pk2", "file": "new.zip", "accept": true },
        ]),
        &[("new.zip", mock_package("1.1.0"))],
    );
    std::fs::write(
        data.join("seed.progress.json"),
        serde_json::json!({ "links": { "pk2": { "started": "2026-11-25T00:00:01Z" } } })
            .to_string(),
    )
    .unwrap();
    let env = Env::start_in(&data, &seed_extra(&seed)).await;
    let done = seed_done(&data).await;
    assert_eq!(done["links"]["pk1"], "skipped: the link exists", "{done}");
    let pk2 = done["links"]["pk2"].as_str().unwrap_or_default();
    assert!(pk2.starts_with("started and not finished"), "{done}");
    assert_eq!(env.ctl.registry().packages["mockpkg"].version, "1.0.0");
    env.stop().await;
}

/// A seed `file` is a plain name inside the seed directory: a path out of it,
/// a path into a subdirectory and a symlink are refused and nothing is read.
#[tokio::test(flavor = "multi_thread")]
async fn seed_file_names_stay_in_the_seed_dir() {
    let base = temp_dir("seednames");
    let (data, seed) = (base.join("data"), base.join("seed"));
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(
        base.join("x.zip"),
        driver_package("outside", "1.0.0", "outside", "mock"),
    )
    .unwrap();
    make_seed(
        &seed,
        serde_json::json!([
            { "link": "up", "file": "../x.zip", "accept": true },
            { "link": "sub", "file": "d/x.zip", "accept": true },
            { "link": "dot", "file": ".x.zip", "accept": true },
            { "link": "sym", "file": "link.zip", "accept": true },
        ]),
        &[],
    );
    std::fs::create_dir_all(seed.join("d")).unwrap();
    std::fs::write(
        seed.join("d/x.zip"),
        driver_package("outside", "1.0.0", "outside", "mock"),
    )
    .unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(base.join("x.zip"), seed.join("link.zip")).unwrap();
    let env = Env::start_in(&data, &seed_extra(&seed)).await;
    let done = seed_done(&data).await;
    for l in ["up", "sub", "dot"] {
        let m = done["links"][l].as_str().unwrap_or_default();
        assert!(m.contains("not a plain file name"), "{l}: {done}");
    }
    #[cfg(unix)]
    assert_ne!(done["links"]["sym"], "ok", "{done}");
    let reg = env.ctl.registry();
    assert!(
        !reg.packages.contains_key("outside"),
        "{:?}",
        reg.packages.keys()
    );
    for l in ["up", "sub", "dot", "sym"] {
        assert!(!reg.links.contains_key(l), "{l}");
    }
    env.stop().await;
}

/// "Install Link ▸ from Url | from Repository | from Git" (ADR 0011): the
/// same package checks as from Zip; Url follows a redirect; Repository
/// lists its index in the background and checks the SHA-256; Git clones
/// (file:// only in the dev profile) without `.git`.
#[tokio::test(flavor = "multi_thread")]
async fn install_link_from_url_repository_git() {
    let v1 = mock_package("1.0.0");
    let v2 = mock_package("2.0.0");
    let sha = |b: &[u8]| wyrm_core::hex::sha256_hex(b);
    // one server for the zips; the index (with their URLs) on a second one
    let mut files = std::collections::HashMap::new();
    files.insert("/v1.zip".to_owned(), (200, String::new(), v1.clone()));
    files.insert("/v2.zip".to_owned(), (200, String::new(), v2.clone()));
    files.insert(
        "/moved?token=t0k".to_owned(),
        (302, "Location: /v1.zip\r\n".to_owned(), Vec::new()),
    );
    let port = serve_files(files.clone()).await;
    let url = |p: &str| format!("http://127.0.0.1:{port}{p}");
    // ADR 0021: a file per host in `assets`, relative to the index
    let host = wyrm_admin::packages::platform();
    let other = if host == "linux-x86_64" {
        "macos-aarch64"
    } else {
        "linux-x86_64"
    };
    let index = serde_json::json!([
        { "name": "mockpkg", "version": "2.0.0", "url": url("/v2.zip"), "sha256": sha(&v2) },
        { "name": "tampered", "version": "1.0.0", "url": url("/v1.zip"), "sha256": sha(&v2) },
        // ADR 0043: the fields of an official index, and one a newer index may add
        { "name": "hosted", "version": "1.0.0", "title": "Hosted mock", "category": "Test",
          "link": "hosted", "kind": "process", "wyrm_link": 1, "min_broker": "0.1.0",
          "signed_by": "a future field",
          "assets": { host.clone(): { "url": "v1.zip", "sha256": sha(&v1) } } },
        { "name": "elsewhere", "version": "1.0.0",
          "assets": { other: { "url": "v1.zip", "sha256": sha(&v1) } } },
    ]);
    files.insert(
        "/index.json".to_owned(),
        (200, String::new(), index.to_string().into_bytes()),
    );
    let port = serve_files(files).await;
    let url = |p: &str| format!("http://127.0.0.1:{port}{p}");

    let env = Env::start(
        "pkgsrc",
        &format!(
            r#"profile: "dev", packages: {{ repository: "{}" }},"#,
            url("/index.json")
        ),
    )
    .await;
    let links = format!("wy/{SITE}/sys/links");
    let args = |pairs: &[(&str, &str)]| {
        Value::Map(
            pairs
                .iter()
                .map(|(k, v)| (k.to_string(), Value::from(*v)))
                .collect(),
        )
    };
    let call = |action: &'static str, a: Value| {
        let env = &env;
        let links = links.clone();
        async move {
            eventually(action, 30, || {
                let (links, a) = (links.clone(), a.clone());
                async move {
                    let s = env.try_session().await?;
                    let seed = ed25519_dalek::SigningKey::from_bytes(&SEED);
                    let c = WyrmClient::new(s)
                        .with_tokens(Arc::new(SigningTokens::new(seed, SITE)))
                        .with_timeout(Duration::from_secs(10));
                    let Some(Value::Map(m)) = c.invoke_one(&links, action, a).await.ok()? else {
                        return None;
                    };
                    let ok = m.get("success") == Some(&Value::Bool(true));
                    let Some(Value::Str(msg)) = m.get("message").cloned() else {
                        return None;
                    };
                    // the index loads in the background: wait for it; and an
                    // update of the same package is checked first (ADR 0048)
                    (!msg.contains("loading")
                        && !msg.contains("the update of mockpkg is being checked"))
                    .then_some((ok, msg))
                }
            })
            .await
        }
    };

    // from Url, through a redirect
    let (ok, msg) = call(
        "install_url",
        args(&[("name", "u1"), ("url", &url("/moved?token=t0k"))]),
    )
    .await;
    assert!(ok, "{msg}");
    assert_eq!(env.ctl.registry().packages["mockpkg"].version, "1.0.0");
    // stored without the query, here and in the audit
    assert_eq!(
        env.ctl.registry().packages["mockpkg"].source,
        format!("url {}", url("/moved"))
    );
    let audit = env.ctl.audit_tail(1000);
    assert!(!audit.iter().any(|r| r.detail.contains("t0k")));
    // plain http off loopback is refused
    let (ok, msg) = call(
        "install_url",
        args(&[("name", "u2"), ("url", "http://pkg.example/x.zip")]),
    )
    .await;
    assert!(!ok && msg.contains("loopback"), "{msg}");

    // from Repository: the index lists mockpkg 2.0.0 → an upgrade
    let (ok, msg) = call(
        "install_repo",
        args(&[("name", "r1"), ("package", "mockpkg")]),
    )
    .await;
    assert!(ok && msg.contains("1.0.0 → 2.0.0"), "{msg}");
    let (ok, msg) = call(
        "install_repo",
        args(&[("name", "r2"), ("package", "tampered")]),
    )
    .await;
    assert!(!ok && msg.contains("does not match"), "{msg}");
    // this host's asset at a url relative to the index: mockpkg 1.0.0
    // inside, so it takes the place of the 2.0.0 installed above
    let (ok, msg) = call(
        "install_repo",
        args(&[("name", "r3"), ("package", "hosted")]),
    )
    .await;
    assert!(ok, "{msg}");
    let (ok, msg) = call(
        "install_repo",
        args(&[("name", "r4"), ("package", "elsewhere")]),
    )
    .await;
    assert!(!ok && msg.contains("no build for this host"), "{msg}");

    // ADR 0043: `attr.catalog` of sys/links lists the drivers and this host's
    // packages, each with title and version (what Studio's cards show)
    let rows = eventually("sys/links catalog", 30, || {
        let links = links.clone();
        let env = &env;
        async move {
            let c = WyrmClient::new(env.try_session().await?);
            let meta = c.meta(&links).await.ok()?;
            let Some(Value::Array(rows)) = meta.attr.and_then(|a| a.get("catalog").cloned()) else {
                return None;
            };
            let has = |id: &str| {
                rows.iter().any(|r| {
                    matches!(r, Value::Map(m)
                    if m.get("id") == Some(&Value::from(id)))
                })
            };
            has("package:hosted").then_some(rows)
        }
    })
    .await;
    let row = |id: &str| {
        rows.iter()
            .find_map(|r| match r {
                Value::Map(m) if m.get("id") == Some(&Value::from(id)) => Some(m.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{id} in {rows:?}"))
    };
    let hosted = row("package:hosted");
    assert_eq!(hosted.get("title"), Some(&Value::from("Hosted mock")));
    assert_eq!(hosted.get("version"), Some(&Value::from("1.0.0")));
    assert_eq!(hosted.get("form"), Some(&Value::from("process")));
    // a local repository is not the official index
    assert_eq!(hosted.get("official"), Some(&Value::Bool(false)));
    let modbus = row("driver:modbus");
    assert_eq!(modbus.get("title"), Some(&Value::from("Modbus")));
    assert_eq!(modbus.get("form"), Some(&Value::from("builtin")));
    assert_eq!(
        modbus.get("version"),
        Some(&Value::from(env!("CARGO_PKG_VERSION")))
    );
    assert!(
        !rows.iter().any(|r| matches!(r, Value::Map(m)
            if m.get("id") == Some(&Value::from("package:elsewhere")))),
        "a package with no build for this host is not offered"
    );

    // from Git (file:// in dev): a checkout of a built package
    let repo = temp_dir("pkg-git");
    std::fs::create_dir_all(repo.join("bin")).unwrap();
    let manifest = serde_json::json!({
        "name": "gitpkg",
        "version": "3.0.0",
        "wyrm_link": wyrm_link_sdk::LINK_PROTOCOL,
        "kind": "process",
        "entries": { wyrm_admin::packages::platform(): "bin/run" },
    });
    std::fs::write(
        repo.join(wyrm_admin::packages::MANIFEST),
        manifest.to_string(),
    )
    .unwrap();
    std::fs::write(
        repo.join("bin/run"),
        format!(
            "#!/bin/sh\nexec \"{}\" link mock\n",
            env!("CARGO_BIN_EXE_wyrmd")
        ),
    )
    .unwrap();
    let git = |a: &[&str]| {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(&repo)
            .args(a)
            .output()
            .expect("git is installed");
        assert!(
            out.status.success(),
            "git {a:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["add", "."]);
    git(&[
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@t",
        "commit",
        "-q",
        "-m",
        "pkg",
    ]);
    let file_url = format!("file://{}", repo.display());
    let (ok, msg) = call(
        "install_git",
        args(&[("name", "g1"), ("url", &file_url), ("ref", "main")]),
    )
    .await;
    assert!(ok, "{msg}");
    let p = env.ctl.registry().packages["gitpkg"].clone();
    assert!(p.source.starts_with("git file://"), "{}", p.source);
    let (ok, msg) = call(
        "install_git",
        args(&[
            ("name", "g2"),
            ("url", &file_url),
            ("ref", "--upload-pack=x"),
        ]),
    )
    .await;
    assert!(!ok && msg.contains("ref"), "{msg}");
    env.stop().await;
}

/// "Install Link ▸ from WASM" (ADR 0011, 0012): a component runs as an
/// embedded `wasm` link; its connection's `net` lets it read a TCP device on
/// loopback; a new component for the same name replaces it and keeps the
/// link's devices and points.
#[tokio::test(flavor = "multi_thread")]
async fn wasm_link_reads_a_device_over_tcp() {
    use std::io::{Read, Write};
    // a device answering every request with CBOR uint 42
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            std::thread::spawn(move || {
                let mut s = s;
                let mut buf = [0u8; 64];
                while let Ok(n) = s.read(&mut buf) {
                    if n == 0 || s.write_all(&[0x18, 0x2a]).is_err() {
                        return;
                    }
                }
            });
        }
    });
    let env = Env::start("wasmlink", "").await;
    let c = env.client().await;
    let args = |pairs: Vec<(&str, Value)>| {
        Value::Map(pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
    };
    let ok = |r: Option<Value>| match r {
        Some(Value::Map(m)) => {
            assert_eq!(m.get("success"), Some(&Value::Bool(true)), "{m:?}");
            match m.get("message") {
                Some(Value::Str(s)) => s.clone(),
                _ => String::new(),
            }
        }
        other => panic!("{other:?}"),
    };
    let links = format!("wy/{SITE}/sys/links");
    let install = |wasm: Vec<u8>| {
        args(vec![
            ("name", Value::from("w1")),
            ("wasm", Value::Bytes(wasm)),
        ])
    };
    ok(
        c.invoke_one(&links, "install_wasm", install(guests::tcp_ping()))
            .await
            .unwrap(),
    );
    let reg = env.ctl.registry();
    assert_eq!(reg.packages["w1"].kind.name(), "wasm");
    assert_eq!(reg.links["w1"].driver, "pkg:w1");
    assert_eq!(reg.links["w1"].mode, wyrm_admin::Mode::Embedded);
    assert!(env.ctl.component_store().join("w1.wasm").is_file());

    let main = format!("wy/{SITE}/downstream/w1/main");
    eventually("main declared", 10, || async { c.meta(&main).await.ok() }).await;
    c.invoke_one(
        &main,
        "edit",
        args(vec![
            ("component", Value::from("w1")),
            ("net", Value::from(format!("127.0.0.1:{port}").as_str())),
            ("config", Value::from(port.to_string().as_str())),
        ]),
    )
    .await
    .expect("edit main");
    eventually("main reopened", 10, || async {
        c.invoke_one(&main, "add_device", args(vec![("name", Value::from("d1"))]))
            .await
            .ok()
    })
    .await;
    c.invoke_one(
        &format!("{main}/d1"),
        "add_point",
        args(vec![
            ("name", Value::from("p")),
            ("poll_s", Value::Float(0.1)),
        ]),
    )
    .await
    .expect("add point");
    let p = format!("{main}/d1/p");
    eventually("p = 42 from the device", 10, || async {
        (last_val(&c, &p).await == Some(Value::UInt(42))).then_some(())
    })
    .await;

    // another component for the same name: the link restarts on it and
    // keeps its device and point (`register` answers 7 without a network)
    let msg = ok(c
        .invoke_one(&links, "install_wasm", install(guests::register()))
        .await
        .unwrap());
    assert!(msg.contains("→"), "{msg}");
    eventually("p = 7 from the new component", 10, || async {
        let c = env.client().await;
        (last_val(&c, &p).await == Some(Value::UInt(7))).then_some(())
    })
    .await;
    // a number point (the default type): written, then read back
    let meta = c.meta(&p).await.unwrap();
    assert_eq!(meta.ty, Some(wyrm_core::TypeCode::Number));
    c.invoke_one(
        &format!("{main}/d1/p"),
        "edit",
        args(vec![("writable", Value::Bool(true))]),
    )
    .await
    .expect("make p writable");
    eventually("p = 9 after set", 10, || async {
        c.set(&p, Value::UInt(9)).await.ok()?;
        (last_val(&c, &p).await == Some(Value::UInt(9))).then_some(())
    })
    .await;
    env.stop().await;
}

/// The `Echo` app of `links/wasm/tests/app_fixture` built for wasm32 and made a component, as
/// `wyr link pack` does for `kind = "wasm"`; `None` without the wasm32 target.
fn echo_app_component() -> Option<Vec<u8>> {
    echo_app_component_with("")
}

/// The fixture app with cargo `features` (`v2`: the "new code", which also declares `v2`).
fn echo_app_component_with(features: &str) -> Option<Vec<u8>> {
    use std::process::Command;
    let libdir = Command::new("rustc")
        .args([
            "--print",
            "target-libdir",
            "--target",
            "wasm32-unknown-unknown",
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim()));
    if !libdir.is_some_and(|d| d.exists()) {
        return None;
    }
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture = repo.join("links/wasm/tests/app_fixture");
    // its own workspace: seed the lock file from the main one (same versions)
    std::fs::copy(repo.join("Cargo.lock"), fixture.join("Cargo.lock")).expect("copy Cargo.lock");
    let target = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!(
            "app-fixture{}",
            if features.is_empty() { "" } else { "-" }
        ))
        .join(features);
    let out = Command::new(env!("CARGO"))
        .args([
            "build",
            "--release",
            "--target",
            "wasm32-unknown-unknown",
            "--features",
            features,
            "--manifest-path",
        ])
        .arg(fixture.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(&target)
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .output()
        .expect("run cargo");
    assert!(
        out.status.success(),
        "fixture build failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let core = std::fs::read(
        target.join("wasm32-unknown-unknown/release/wyrm_link_wasm_app_fixture.wasm"),
    )
    .expect("fixture wasm");
    Some(
        wit_component::ComponentEncoder::default()
            .module(&core)
            .expect("component type")
            .validate(true)
            .encode()
            .expect("componentize"),
    )
}

/// A portable link packed as a WASM package (ADR 0023): installed from Zip it
/// runs as an app with its capabilities, answers its action, and an upgrade
/// (a new version) restarts it on the same store.
#[tokio::test(flavor = "multi_thread")]
async fn portable_app_installs_as_wasm() {
    use wyrm_link_sdk::package::{self, Capabilities, Manifest, PackFile};
    let Some(component) = echo_app_component() else {
        eprintln!(
            "SKIP portable_app_installs_as_wasm: target wasm32-unknown-unknown is not installed \
             (rustup target add wasm32-unknown-unknown)"
        );
        return;
    };
    let zip = |version: &str, world: &str| {
        let m = Manifest {
            host: None,
            state: None,
            reads_state: None,
            name: "echoapp".into(),
            version: version.into(),
            description: "the echo app".into(),
            wyrm_link: wyrm_link_sdk::LINK_PROTOCOL,
            kind: wyrm_link_sdk::package::PackageForm::Wasm,
            entries: Default::default(),
            args: Vec::new(),
            entry: Some("echoapp.wasm".into()),
            requester: Vec::new(),
            world: Some(world.parse().unwrap()),
            capabilities: (world == "app").then(|| Capabilities {
                serial: Some(1),
                store_mb: Some(2),
                ..Capabilities::default()
            }),
        };
        let files = [PackFile {
            path: "echoapp.wasm".into(),
            data: component.clone(),
            mode: 0o644,
        }];
        package::pack(&m, &files).unwrap()
    };
    let env = Env::start("appwasm", "").await;
    let c = env.client().await.with_timeout(Duration::from_secs(60));
    let links = format!("wy/{SITE}/sys/links");
    let install = |zip: Vec<u8>| {
        Value::Map(BTreeMap::from([
            ("name".to_owned(), Value::from("e1")),
            ("zip".to_owned(), Value::Bytes(zip)),
        ]))
    };
    let outcome = |v: Option<Value>| -> (bool, String) {
        let Some(Value::Map(m)) = v else {
            panic!("result map: {v:?}")
        };
        let msg = match m.get("message") {
            Some(Value::Str(s)) => s.clone(),
            other => panic!("message: {other:?}"),
        };
        (m.get("success") == Some(&Value::Bool(true)), msg)
    };

    // a manifest that says another world than the component's is refused
    let (ok, msg) = outcome(
        c.invoke_one(&links, "install_zip", install(zip("1.0.0", "driver")))
            .await
            .unwrap(),
    );
    assert!(
        !ok && msg.contains(r#""driver""#) && msg.contains(r#""app""#),
        "{msg}"
    );

    // ADR 0086: the serial port it asks for is shown, nothing installed until accepted
    let (ok, msg) = install_zip_with(&c, "e1", zip("1.0.0", "app"), false).await;
    assert!(!ok && msg.contains("asks for: 1 serial port"), "{msg}");
    assert!(!env.ctl.registry().packages.contains_key("echoapp"));

    let t = std::time::Instant::now();
    let (ok, msg) = install_zip_with(&c, "e1", zip("1.0.0", "app"), true).await;
    eprintln!("install_zip of the app took {:?}", t.elapsed());
    assert!(ok, "{msg}");
    assert!(
        msg.contains("capabilities net none, store 2 MiB, memory 64 MiB, call 2000 ms"),
        "{msg}"
    );
    let reg = env.ctl.registry();
    assert_eq!(reg.links["e1"].driver, "pkg:echoapp");
    assert_eq!(reg.links["e1"].mode, wyrm_admin::Mode::Embedded);
    assert_eq!(reg.packages["echoapp"].kind.name(), "wasm");

    let root = format!("wy/{SITE}/downstream/e1");
    let pong = eventually("ping answers pong", 20, || async {
        c.invoke_one(&root, "ping", Value::Map(BTreeMap::new()))
            .await
            .ok()
    })
    .await;
    assert_eq!(pong, Some(Value::Str("pong".into())));
    c.set(&format!("{root}/n"), Value::UInt(5)).await.unwrap();
    let starts = format!("{root}/starts");
    eventually("first start", 10, || async {
        (last_val(&c, &starts).await == Some(Value::Float(1.0))).then_some(())
    })
    .await;

    // an upgrade restarts the link on the new version; its store is kept: `n` comes back from
    // it, `starts` counts two starts and `stopped` the old instance's stop
    let (ok, msg) = outcome(
        c.invoke_one(&links, "install_zip", install(zip("1.0.1", "app")))
            .await
            .unwrap(),
    );
    assert!(ok && msg.contains("1.0.0 → 1.0.1"), "{msg}");
    eventually("second start on the kept store", 20, || async {
        (last_val(&c, &starts).await == Some(Value::Float(2.0))).then_some(())
    })
    .await;
    // `start` publishes `starts`, then `stopped`: read it once it is there
    eventually("the old instance's stop counted", 10, || async {
        (last_val(&c, &format!("{root}/stopped")).await == Some(Value::Float(1.0))).then_some(())
    })
    .await;
    assert_eq!(
        last_val(&c, &format!("{root}/n")).await,
        Some(Value::UInt(5))
    );
    let pong = c
        .invoke_one(&root, "ping", Value::Map(BTreeMap::new()))
        .await
        .unwrap();
    assert_eq!(pong, Some(Value::Str("pong".into())));
    env.stop().await;
}

/// A link of `wyrmd.json5` whose connection names a component that its driver does not run: the
/// broker starts, the other links run, and `wyrmd check` says it. An edit or an install of such a
/// link is refused.
#[tokio::test(flavor = "multi_thread")]
async fn a_component_on_another_driver_does_not_stop_the_broker() {
    let Some(component) = echo_app_component() else {
        eprintln!("SKIP a_component_on_another_driver_does_not_stop_the_broker: no wasm target");
        return;
    };
    let dir = temp_dir("misfit");
    let store = wyrm_admin::control::component_store(&dir);
    std::fs::create_dir_all(&store).unwrap();
    std::fs::write(store.join("echoapp.wasm"), component).unwrap();
    let links = r#"links: {
        w: { driver: "wasm", params: { connections: { a: { component: "echoapp" } } } },
        m: { driver: "mock", params: {} },
    },"#;
    let env = Env::start_in(&dir, links).await;
    link_runs(&env, "m").await;
    link_runs(&env, "w").await;
    let c = env.client().await.with_timeout(Duration::from_secs(60));
    let sys = format!("wy/{SITE}/sys/links");
    let runs = args_map(&[("component", "echoapp".into())]);
    let params = args_map(&[("connections", args_map(&[("a", runs)]))]);
    let new = args_map(&[
        ("id", "v".into()),
        ("driver", "wasm".into()),
        ("params", params),
    ]);
    let e = c.invoke_one(&sys, "install", new).await.unwrap_err();
    let why = "echoapp does not run on driver wasm; make a link on pkg:echoapp";
    assert!(e.to_string().contains(why), "{e}");
    env.stop().await;

    let file = dir.join("check.json5");
    let text = format!(
        r#"{{ site: "{SITE}", data_dir: "{}", listen: ["tcp/127.0.0.1:0"], {links} }}"#,
        dir.display()
    );
    std::fs::write(&file, text).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_wyrmd"))
        .arg("--config")
        .arg(&file)
        .arg("check")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{out:?}");
    assert!(
        said.contains("warning: links.w: ") && said.contains(why),
        "{said}"
    );
}

/// A `wasm` package `name` of the app fixture, world `app`, with `capabilities`.
fn echo_app_zip(
    name: &str,
    version: &str,
    component: &[u8],
    capabilities: wyrm_link_sdk::package::Capabilities,
) -> Vec<u8> {
    echo_app_zip_of_world(name, version, component, capabilities, "app")
}

/// [`echo_app_zip`] with the manifest's `world`.
fn echo_app_zip_of_world(
    name: &str,
    version: &str,
    component: &[u8],
    capabilities: wyrm_link_sdk::package::Capabilities,
    world: &str,
) -> Vec<u8> {
    use wyrm_link_sdk::package::{self, Manifest, PackFile};
    let entry = format!("{name}.wasm");
    let m = Manifest {
        host: None,
        state: None,
        reads_state: None,
        name: name.into(),
        version: version.into(),
        description: "the echo app".into(),
        wyrm_link: wyrm_link_sdk::LINK_PROTOCOL,
        kind: wyrm_link_sdk::package::PackageForm::Wasm,
        entries: Default::default(),
        args: Vec::new(),
        entry: Some(entry.clone()),
        requester: Vec::new(),
        world: Some(world.parse().unwrap()),
        capabilities: Some(capabilities),
    };
    let files = [PackFile {
        path: entry,
        data: component.to_vec(),
        mode: 0o644,
    }];
    package::pack(&m, &files).unwrap()
}

/// A TLS server on loopback with a certificate for the IP `127.0.0.1`: it answers each read in
/// capitals. Returns its port and CA.
fn tls_echo_server() -> (u16, String) {
    use std::io::{Read, Write};
    let ck = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into()]).unwrap();
    let ca = ck.cert.pem();
    let key = rustls_pki_types::PrivateKeyDer::Pkcs8(ck.signing_key.serialize_der().into());
    let cfg = std::sync::Arc::new(
        rustls::ServerConfig::builder_with_provider(std::sync::Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![ck.cert.der().clone()], key)
        .unwrap(),
    );
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for sock in l.incoming().flatten() {
            let cfg = cfg.clone();
            std::thread::spawn(move || {
                let conn = rustls::ServerConnection::new(cfg).unwrap();
                let mut t = rustls::StreamOwned::new(conn, sock);
                let mut b = [0u8; 64];
                while let Ok(n) = t.read(&mut b) {
                    if n == 0 || t.write_all(&b[..n].to_ascii_uppercase()).is_err() {
                        break;
                    }
                    let _ = t.flush();
                }
            });
        }
    });
    (port, ca)
}

/// ADR 0030, ADR 0086: an app package of world `wyrm:app@0.4.0`, built from source and installed from
/// Zip, runs through the broker with TLS and random bytes from the host: its tree appears, the
/// `random` action answers bytes, `tls` reaches a TLS server inside its `net` list (by
/// `tls_connect` and by `tls_upgrade`) and is refused outside it. A manifest that names another
/// app world version than the component's is refused.
#[tokio::test(flavor = "multi_thread")]
async fn wasm_app_world_0_4_0_has_tls_and_random() {
    use wyrm_link_sdk::package::Capabilities;
    let Some(component) = echo_app_component() else {
        eprintln!("SKIP wasm_app_world_0_4_0_has_tls_and_random: no wasm32-unknown-unknown target");
        return;
    };
    assert_eq!(wyrm_wasm_host::app_version(&component).unwrap(), "0.4.0");
    let (port, ca) = tls_echo_server();
    let env = Env::start("app040", "").await;
    let c = env.client().await.with_timeout(Duration::from_secs(60));
    let caps = || Capabilities {
        net: vec![format!("127.0.0.1:{port}")],
        serial: Some(1),
        ..Capabilities::default()
    };
    let (ok, msg) = install_zip(
        &c,
        "t1",
        echo_app_zip_of_world("echotls", "1.0.0", &component, caps(), "wyrm:app@0.2.0"),
    )
    .await;
    assert!(
        !ok && msg.contains(r#"the component is "wyrm:app@0.4.0""#),
        "{msg}"
    );
    // review WASM-1: the network it asks for is shown, nothing installed until accepted
    let (ok, msg) = install_zip_with(
        &c,
        "t1",
        echo_app_zip_of_world("echotls", "1.0.0", &component, caps(), "wyrm:app@0.4.0"),
        false,
    )
    .await;
    assert!(
        !ok && msg.contains(&format!("asks for: network 127.0.0.1:{port}")),
        "{msg}"
    );
    assert!(!env.ctl.registry().packages.contains_key("echotls"));
    let (ok, msg) = install_zip_with(
        &c,
        "t1",
        echo_app_zip_of_world("echotls", "1.0.0", &component, caps(), "wyrm:app@0.4.0"),
        true,
    )
    .await;
    assert!(ok, "{msg}");
    assert!(msg.contains(&format!("net 127.0.0.1:{port}")), "{msg}");
    let root = format!("wy/{SITE}/downstream/t1");
    let m = |pairs: &[(&str, Value)]| {
        Value::Map(
            pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    };
    // the tree: the app's own nodes under the link
    let children = eventually("the app's tree", 20, || async {
        let ch = c.meta(&root).await.ok()?.children.unwrap_or_default();
        ch.iter().any(|n| n == "starts").then_some(ch)
    })
    .await;
    assert!(children.iter().any(|n| n == "reply"), "{children:?}");
    let random = c
        .invoke_one(&root, "random", m(&[("n", Value::UInt(16))]))
        .await
        .unwrap();
    assert!(
        matches!(&random, Some(Value::Bytes(b)) if b.len() == 16),
        "{random:?}"
    );
    let e = c
        .invoke_one(&root, "random", m(&[("n", Value::UInt(1025))]))
        .await
        .expect_err("more than 1024 bytes");
    assert!(e.is(wyrm_core::Status::InvalidParameter), "{e}");
    let tls = |port: u16, upgrade: bool| {
        m(&[
            ("host", Value::from("127.0.0.1")),
            ("port", Value::UInt(port.into())),
            ("ca", Value::from(ca.as_str())),
            ("upgrade", Value::Bool(upgrade)),
        ])
    };
    for upgrade in [false, true] {
        let r = c
            .invoke_one(&root, "tls", tls(port, upgrade))
            .await
            .unwrap();
        assert_eq!(r, Some(Value::Str("HELLO".into())), "upgrade={upgrade}");
    }
    let e = c
        .invoke_one(&root, "tls", tls(port.wrapping_add(1), false))
        .await
        .expect_err("outside the net list");
    assert!(e.is(wyrm_core::Status::PermissionDenied), "{e}");
    env.stop().await;
}

/// I1: `update` and `rollback` of an app package link (`pkg:<name>`) are checked by the driver
/// it runs on (`app`) and take effect: `store_mb: 0` refuses the store write of `set n`, the
/// rollback gives the store back; params the `app` driver refuses are refused.
#[tokio::test(flavor = "multi_thread")]
async fn portable_app_update_and_rollback() {
    use wyrm_link_sdk::package::Capabilities;
    let Some(component) = echo_app_component() else {
        eprintln!("SKIP portable_app_update_and_rollback: no wasm32-unknown-unknown target");
        return;
    };
    let env = Env::start("appupd", "").await;
    let c = env.client().await.with_timeout(Duration::from_secs(60));
    let caps = Capabilities {
        store_mb: Some(1),
        serial: Some(1),
        ..Capabilities::default()
    };
    let (ok, msg) = install_zip(&c, "u1", echo_app_zip("echoupd", "1.0.0", &component, caps)).await;
    assert!(ok, "{msg}");
    let root = format!("wy/{SITE}/downstream/u1");
    let node = format!("wy/{SITE}/sys/links/u1");
    let set_n = |v: u64| {
        let c = &c;
        let key = format!("{root}/n");
        async move { c.set(&key, Value::UInt(v)).await }
    };
    eventually("set n on the first start", 20, || async {
        set_n(5).await.ok()
    })
    .await;
    let params = |store_mb: Value| {
        Value::Map(BTreeMap::from([(
            "params".to_owned(),
            Value::Map(BTreeMap::from([
                ("net".to_owned(), Value::from("")),
                ("store_mb".to_owned(), store_mb),
                ("call_ms".to_owned(), Value::UInt(2000)),
            ])),
        )]))
    };

    // the `app` driver checks the params: over the bound, or another package's component
    let err = c
        .invoke_one(&node, "update", params(Value::UInt(65)))
        .await
        .unwrap_err();
    assert_eq!(
        status_of(&err),
        Some(wyrm_core::Status::InvalidParameter),
        "{err}"
    );
    let mut other = params(Value::UInt(1));
    if let Value::Map(m) = &mut other {
        if let Some(Value::Map(p)) = m.get_mut("params") {
            p.insert("component".into(), Value::from("someone-else"));
        }
    }
    let err = c.invoke_one(&node, "update", other).await.unwrap_err();
    assert_eq!(
        status_of(&err),
        Some(wyrm_core::Status::InvalidParameter),
        "{err}"
    );

    // store_mb 0: the restarted link refuses the store write
    let rev = c
        .invoke_one(&node, "update", params(Value::UInt(0)))
        .await
        .unwrap();
    assert_eq!(rev, Some(Value::UInt(2)));
    let refused = eventually("set n refused by the empty store", 20, || async {
        match set_n(6).await {
            Err(e) if status_of(&e) == Some(wyrm_core::Status::ResourceExhausted) => Some(e),
            _ => None,
        }
    })
    .await;
    assert!(refused.to_string().contains("store"), "{refused}");

    // rollback to rev 1: the store takes writes again, and kept `n`
    let rev = c
        .invoke_one(
            &node,
            "rollback",
            Value::Map(BTreeMap::from([("rev".to_owned(), Value::UInt(1))])),
        )
        .await
        .unwrap();
    assert_eq!(rev, Some(Value::UInt(3)));
    eventually("n from the store after the rollback", 20, || async {
        (last_val(&c, &format!("{root}/n")).await == Some(Value::UInt(5))).then_some(())
    })
    .await;
    eventually("set n after the rollback", 20, || async {
        set_n(7).await.ok()
    })
    .await;
    env.stop().await;
}

/// M1: an upgrade of an app package is a hot start (ADR 0023): the link's code is swapped in
/// place, the link is never removed (its liveliness token stays), the old instance's `stop`
/// runs, the store carries over and the new code answers (it declares `v2`).
#[tokio::test(flavor = "multi_thread")]
async fn portable_app_upgrade_is_a_hot_start() {
    use wyrm_link_sdk::package::Capabilities;
    let (Some(v1), Some(v2)) = (echo_app_component(), echo_app_component_with("v2")) else {
        eprintln!("SKIP portable_app_upgrade_is_a_hot_start: no wasm32-unknown-unknown target");
        return;
    };
    let env = Env::start("apphot", "").await;
    let c = env.client().await.with_timeout(Duration::from_secs(10));
    let caps = || Capabilities {
        serial: Some(1),
        ..Capabilities::default()
    };
    let (ok, msg) = install_zip(&c, "h1", echo_app_zip("echohot", "1.0.0", &v1, caps())).await;
    assert!(ok, "{msg}");
    let root = format!("wy/{SITE}/downstream/h1");
    let ping = || {
        let c = &c;
        let root = root.clone();
        async move {
            c.invoke_one(&root, "ping", Value::Map(BTreeMap::new()))
                .await
                .ok()
                .flatten()
        }
    };
    assert_eq!(
        eventually("ping on v1", 20, || async { ping().await }).await,
        Value::Str("pong".into())
    );
    c.set(&format!("{root}/n"), Value::UInt(5)).await.unwrap();
    let starts = format!("{root}/starts");
    eventually("first start", 10, || async {
        (last_val(&c, &starts).await == Some(Value::Float(1.0))).then_some(())
    })
    .await;
    assert!(!c
        .children(&root)
        .await
        .unwrap()
        .iter()
        .any(|ch| ch.name == "v2"));

    // the link's presence, watched across the upgrade
    let s = env.session().await;
    let presence = s
        .liveliness()
        .declare_subscriber(root.as_str())
        .await
        .unwrap();
    let (ok, msg) = install_zip(&c, "h1", echo_app_zip("echohot", "1.0.1", &v2, caps())).await;
    assert!(ok && msg.contains("1.0.0 → 1.0.1"), "{msg}");
    assert!(!msg.contains("not restarted"), "{msg}");
    eventually("the new code declares v2", 20, || async {
        c.children(&root)
            .await
            .ok()?
            .iter()
            .any(|ch| ch.name == "v2")
            .then_some(())
    })
    .await;
    eventually("second start on the kept store", 20, || async {
        (last_val(&c, &starts).await == Some(Value::Float(2.0))).then_some(())
    })
    .await;
    // `start` publishes `starts`, then `stopped`: read it once it is there
    eventually("the old instance's stop counted", 10, || async {
        (last_val(&c, &format!("{root}/stopped")).await == Some(Value::Float(1.0))).then_some(())
    })
    .await;
    assert_eq!(
        last_val(&c, &format!("{root}/n")).await,
        Some(Value::UInt(5))
    );
    assert_eq!(ping().await, Some(Value::Str("pong".into())));
    // never removed: no liveliness delete for the link
    while let Ok(Some(sample)) = presence.try_recv() {
        assert_ne!(
            sample.kind(),
            zenoh::sample::SampleKind::Delete,
            "the link went away during the upgrade"
        );
    }
    let audit = env.ctl.audit_tail(50);
    assert!(
        audit
            .iter()
            .any(|r| r.op.name() == "hot_start" && r.key == "h1"),
        "{audit:?}"
    );
    assert!(
        !audit.iter().any(|r| r.op.name() == "stop" && r.key == "h1"),
        "{audit:?}"
    );
    // ADR 0048: the hot start is an update like any other: a restore point
    // of the app's store, the old version kept, and a health check that
    // waits out the sweep of the old code's nodes before it says `ok`
    let report = eventually("the hot start's health check", 60, || async {
        let p = env.ctl.registry().packages["echohot"].clone();
        let r = p.last_update?;
        (r.result.name() != "checking" && !env.ctl.package_updating("echohot")).then_some(r)
    })
    .await;
    assert_eq!(report.result.name(), "ok", "{report:?}");
    assert_eq!(
        (report.from.as_str(), report.to.as_str()),
        ("1.0.0", "1.0.1")
    );
    assert!(report.restore_point && report.gone == 0, "{report:?}");
    assert!(report.new_keys.contains(&"h1/v2".to_owned()), "{report:?}");
    let reg = env.ctl.registry();
    let prev = reg.packages["echohot"].previous.as_deref().unwrap();
    assert_eq!(prev.def.version, "1.0.0");
    assert!(env.ctl.packages_root().join("echohot/1.0.0").is_dir());
    assert!(env
        .ctl
        .audit_tail(100)
        .iter()
        .any(|r| r.op.name() == "restore_point" && r.key == "h1"));
    // back to 1.0.0 by hand: the link stops, its store is the restore
    // point's (n = 5, written before the update), and v2's node is gone
    let rb = c
        .invoke_one(
            &format!("wy/{SITE}/sys/packages/echohot"),
            "rollback",
            Value::Map(BTreeMap::new()),
        )
        .await
        .unwrap();
    let Some(Value::Map(m)) = rb else {
        panic!("rollback: {rb:?}")
    };
    assert_eq!(m.get("success"), Some(&Value::Bool(true)), "{m:?}");
    assert_eq!(env.ctl.registry().packages["echohot"].version, "1.0.0");
    eventually("1.0.0 runs again without v2", 30, || async {
        let ch = c.children(&root).await.ok()?;
        (!ch.is_empty() && !ch.iter().any(|ch| ch.name == "v2")).then_some(())
    })
    .await;
    eventually("the store of the restore point", 20, || async {
        (last_val(&c, &format!("{root}/n")).await == Some(Value::UInt(5))).then_some(())
    })
    .await;
    // the install record names what the links may use (M6)
    assert!(
        audit.iter().any(|r| r.op.name() == "package_install"
            && r.key == "echohot"
            && r.detail.contains("capabilities net none, store 1 MiB")),
        "{audit:?}"
    );
    env.stop().await;
}

/// I1 (round 2): a process package's capabilities reach its link: with `store_mb: 0` the
/// portable app's `set n` is refused (`resource_exhausted`); an `update` to `store_mb: 1` (not
/// checked by the broker: the binary parses it) lets it write, a `rollback` refuses it again.
#[tokio::test(flavor = "multi_thread")]
async fn process_app_capabilities_reach_the_link() {
    let env = Env::start("proccaps", "").await;
    let links = format!("wy/{SITE}/sys/links");
    let zip = driver_package_with(
        "portable-echo-caps",
        "1.0.0",
        "the portable example as a process, no store",
        "portable-echo",
        Some(serde_json::json!({ "store_mb": 0 })),
    );
    let r = invoke_retry(
        &env,
        &links,
        "install_zip",
        Value::Map(BTreeMap::from([
            ("name".to_owned(), Value::from("q0")),
            ("zip".to_owned(), Value::Bytes(zip)),
        ])),
    )
    .await;
    assert!(
        matches!(&r, Some(Value::Map(m)) if m.get("success") == Some(&Value::Bool(true))),
        "{r:?}"
    );
    let n = format!("wy/{SITE}/downstream/q0/n");
    // `Ok(status)` of one `set n`; `None` while the link or the router is not there
    let set = |v: u64| {
        let (env, n) = (&env, n.clone());
        async move {
            let c = client_now(env).await?;
            match c.set(&n, Value::UInt(v)).await {
                Ok(()) => Some(wyrm_core::Status::Ok),
                Err(e) => match status_of(&e) {
                    Some(s @ wyrm_core::Status::ResourceExhausted) => Some(s),
                    _ => None,
                },
            }
        }
    };
    let refused =
        || async { (set(5).await? == wyrm_core::Status::ResourceExhausted).then_some(()) };
    let taken = || async { (set(6).await? == wyrm_core::Status::Ok).then_some(()) };
    eventually("set n refused: store_mb 0 from the manifest", 30, refused).await;

    let node = format!("{links}/q0");
    let params = Value::Map(BTreeMap::from([(
        "params".to_owned(),
        Value::Map(BTreeMap::from([("store_mb".to_owned(), Value::UInt(1))])),
    )]));
    assert_eq!(
        invoke_retry(&env, &node, "update", params).await,
        Some(Value::UInt(2))
    );
    eventually("set n taken after update store_mb 1", 30, taken).await;
    let rollback = Value::Map(BTreeMap::from([("rev".to_owned(), Value::UInt(1))]));
    assert_eq!(
        invoke_retry(&env, &node, "rollback", rollback).await,
        Some(Value::UInt(3))
    );
    eventually("set n refused again after the rollback", 30, refused).await;
    env.stop().await;
}

/// What one mode of the portable example shows in the scenario of `one_app_three_modes`.
#[derive(Debug, PartialEq)]
struct EchoRun {
    pong: Option<Value>,
    echo: Option<Value>,
    n: Value,
    ticks: Value,
    /// `starts` after the link's restart minus before it: the store kept the count.
    starts_added: f64,
    /// `n` published again by the new instance (a good sample newer than the restart).
    n_after: Value,
}

/// `set n`, `invoke ping` and `echo`, `ticks` after the timer, then `sys/links/<id>` stop and
/// start and `n` from the store.
async fn echo_scenario(env: &Env, id: &str) -> EchoRun {
    let root = format!("wy/{SITE}/downstream/{id}");
    let pong = invoke_retry(env, &root, "ping", Value::Map(BTreeMap::new())).await;
    let echo = invoke_retry(
        env,
        &root,
        "echo",
        Value::Map(BTreeMap::from([("value".to_owned(), Value::UInt(7))])),
    )
    .await;
    let n_node = format!("{root}/n");
    eventually(&format!("set {n_node}"), 20, || async {
        client_now(env)
            .await?
            .set(&n_node, Value::UInt(5))
            .await
            .ok()
    })
    .await;
    let n = eventually(&format!("{id}: n"), 10, || async {
        last_sample(env, &n_node).await
    })
    .await;
    let ticks_node = format!("{root}/ticks");
    let ticks = eventually(&format!("{id}: ticks after the ping timer"), 10, || async {
        last_sample(env, &ticks_node).await
    })
    .await;
    let starts_node = format!("{root}/starts");
    let before = eventually(&format!("{id}: starts"), 10, || async {
        last_sample(env, &starts_node).await?.v.as_f64()
    })
    .await;

    let link = format!("wy/{SITE}/sys/links/{id}");
    let restarted = wyrm_link_sdk::now_us();
    invoke_retry(env, &link, "stop", Value::Map(BTreeMap::new())).await;
    invoke_retry(env, &link, "start", Value::Map(BTreeMap::new())).await;
    let after = eventually(&format!("{id} starts again"), 30, || async {
        let s = last_sample(env, &starts_node).await?;
        (s.t > restarted && s.q == wyrm_core::Quality::Good)
            .then(|| s.v.as_f64())
            .flatten()
    })
    .await;
    let n_after = eventually(&format!("{id}: n from the store"), 10, || async {
        let s = last_sample(env, &n_node).await?;
        (s.t > restarted && s.q == wyrm_core::Quality::Good).then_some(s.v)
    })
    .await;
    EchoRun {
        pong,
        echo,
        n: n.v,
        ticks: ticks.v,
        starts_added: after - before,
        n_after,
    }
}

/// ADR 0023: one app (`examples/links/portable`), three modes — embedded (driver
/// `portable-echo`), a process package (its entry runs `Portable<Echo>` as `wyrmd link
/// portable-echo`) and a WASM package (the crate built for wasm32) — answer the same scenario
/// with the same results.
#[tokio::test(flavor = "multi_thread")]
async fn one_app_three_modes() {
    use wyrm_link_sdk::package::{self, Capabilities, Manifest, PackFile};
    let env = Env::start(
        "threemodes",
        r#"links: { pe: { driver: "portable-echo" } },"#,
    )
    .await;
    let links = format!("wy/{SITE}/sys/links");
    let install = |name: &str, zip: Vec<u8>| {
        Value::Map(BTreeMap::from([
            ("name".to_owned(), Value::from(name)),
            ("zip".to_owned(), Value::Bytes(zip)),
        ]))
    };
    let ok = |v: Option<Value>| {
        let Some(Value::Map(m)) = &v else {
            panic!("result map: {v:?}")
        };
        assert_eq!(m.get("success"), Some(&Value::Bool(true)), "{v:?}");
    };

    // the WASM package: an embedded link, no router rebuild
    let mut ids = vec!["pe"];
    match portable_component("wyrm-example-portable") {
        Some(component) => {
            let m = Manifest {
                host: None,
                state: None,
                reads_state: None,
                name: "portable-echo".into(),
                version: "1.0.0".into(),
                description: "the portable example as a component".into(),
                wyrm_link: wyrm_link_sdk::LINK_PROTOCOL,
                kind: wyrm_link_sdk::package::PackageForm::Wasm,
                entries: Default::default(),
                args: Vec::new(),
                entry: Some("portable-echo.wasm".into()),
                requester: Vec::new(),
                world: Some(wyrm_link_sdk::package::PackageWorld::App),
                capabilities: Some(Capabilities {
                    store_mb: Some(1),
                    ..Capabilities::default()
                }),
            };
            let files = [PackFile {
                path: "portable-echo.wasm".into(),
                data: component,
                mode: 0o644,
            }];
            let zip = package::pack(&m, &files).unwrap();
            ok(invoke_retry(&env, &links, "install_zip", install("pw", zip)).await);
            ids.push("pw");
        }
        None => eprintln!(
            "SKIP one_app_three_modes (WASM mode): target wasm32-unknown-unknown is not \
             installed (rustup target add wasm32-unknown-unknown)"
        ),
    }
    // the process package last: its install rebuilds the router (which restarts the embedded
    // links); the process link answers only through the new router, so once it does, the
    // broker has settled
    // with the same capabilities as its WASM twin: they become its params (I1)
    let zip = driver_package_with(
        "portable-echo-process",
        "1.0.0",
        "the portable example as a process",
        "portable-echo",
        Some(serde_json::json!({ "store_mb": 1 })),
    );
    let r = invoke_retry(&env, &links, "install_zip", install("pp", zip)).await;
    assert!(
        matches!(&r, Some(Value::Map(m)) if matches!(m.get("message"),
            Some(Value::Str(s)) if s.contains("capabilities net none, store 1 MiB"))),
        "{r:?}"
    );
    ok(r);
    ids.push("pp");
    invoke_retry(
        &env,
        &format!("wy/{SITE}/downstream/pp"),
        "echo",
        Value::Map(BTreeMap::new()),
    )
    .await;
    let reg = env.ctl.registry();
    assert_eq!(reg.links["pe"].driver, "portable-echo");
    assert_eq!(reg.links["pp"].mode, wyrm_admin::Mode::Process);
    if ids.contains(&"pw") {
        assert_eq!(reg.links["pw"].driver, "pkg:portable-echo");
        assert_eq!(reg.links["pw"].mode, wyrm_admin::Mode::Embedded);
    }

    let want = EchoRun {
        pong: Some(Value::Str("pong".into())),
        echo: Some(Value::UInt(7)),
        n: Value::UInt(5),
        ticks: Value::UInt(1),
        starts_added: 1.0,
        n_after: Value::UInt(5),
    };
    for id in ids {
        assert_eq!(echo_scenario(&env, id).await, want, "mode of {id}");
    }
    env.stop().await;
}

// ---- Package updates with a way back (ADR 0048 §1) ----

/// A version of `updpkg` that loses what the link had: it deletes the saved
/// tree (the connection added at runtime is not declared again) and leaves
/// a file of its own in the link's private data.
fn upd_lossy(version: &str) -> Vec<u8> {
    let body = format!(
        "rm -f \"$WYRM_DATA_DIR/framework.tree\"\n\
         echo lossy > \"$WYRM_DATA_DIR/lossy-was-here\"\n\
         exec \"{}\" link mockdev",
        env!("CARGO_BIN_EXE_wyrmd")
    );
    script_package("updpkg", version, &body, serde_json::json!({}))
}

/// A version of `updpkg` whose link never says hello.
fn upd_dead(version: &str) -> Vec<u8> {
    script_package("updpkg", version, "exit 1", serde_json::json!({}))
}

/// `attr.updates_available` of `sys/links`.
async fn upd_available(env: &Env) -> Option<Value> {
    let c = client_now(env).await?;
    let meta = c.meta(&format!("wy/{SITE}/sys/links")).await.ok()?;
    meta.attr?.get("updates_available").cloned()
}

/// A value of `sys/packages/updpkg` (or of another node under `sys`).
async fn upd_sys(env: &Env, path: &str) -> Option<Value> {
    last_sample(env, &format!("wy/{SITE}/sys/{path}"))
        .await
        .map(|s| s.v)
}

fn upd_field(v: &Value, name: &str) -> Value {
    match v {
        Value::Map(m) => m.get(name).cloned().unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

/// `sys/packages/updpkg/last_update` once its `result` is no longer
/// `checking` and the check has let go of the package.
async fn upd_result(env: &Env, secs: u64) -> Value {
    eventually("the update's result", secs, || async {
        let v = upd_sys(env, "packages/updpkg/last_update").await?;
        match upd_field(&v, "result") {
            Value::Str(r) if r != "checking" && !env.ctl.package_updating("updpkg") => Some(v),
            _ => None,
        }
    })
    .await
}

fn upd_text(v: &Value, name: &str) -> String {
    match upd_field(v, name) {
        Value::Str(s) => s,
        other => panic!("{name}: {other:?} in {v:?}"),
    }
}

fn upd_count(v: &Value, name: &str) -> u64 {
    match upd_field(v, name) {
        Value::UInt(n) => n,
        other => panic!("{name}: {other:?} in {v:?}"),
    }
}

/// ADR 0048 §1.3–1.6: an update whose new version does not declare every
/// key again is rolled back by the broker itself: the old version runs
/// again and the link's private data is as it was before the update.
#[tokio::test(flavor = "multi_thread")]
async fn package_update_that_loses_keys_rolls_back() {
    let dir = temp_dir("upd-lossy");
    let env = Env::start_in(&dir, "").await;
    upd_setup(&env).await;
    let links = format!("wy/{SITE}/sys/links");
    assert_eq!(
        upd_sys(&env, "packages/updpkg/version").await,
        Some(Value::from("1.0.0"))
    );
    // a package the repository does not list: no `latest`
    assert_eq!(
        upd_sys(&env, "packages/updpkg/latest").await,
        Some(Value::from(""))
    );
    assert_eq!(
        upd_sys(&env, "packages/updpkg/update_available").await,
        Some(Value::Bool(false))
    );
    let tree = dir.join("links/u1/data/framework.tree");
    assert!(tree.is_file(), "the link saved its runtime edit");

    let (ok, msg) = upd_call(
        &env,
        &links,
        "install_zip",
        vec![
            ("name", Value::from("u1")),
            ("zip", Value::Bytes(upd_lossy("1.1.0"))),
            ("auto_rollback_s", Value::UInt(8)),
        ],
    )
    .await;
    assert!(ok && msg.contains("1.0.0 → 1.1.0"), "{msg}");
    assert!(msg.contains("restore points: u1"), "{msg}");
    // the old version is kept beside the new one
    let root = env.ctl.packages_root();
    assert!(root.join("updpkg/1.0.0/bin/run").exists() && root.join("updpkg/1.1.0").exists());

    let r = upd_result(&env, 90).await;
    assert_eq!(upd_text(&r, "result"), "rolled_back", "{r:?}");
    assert_eq!(
        (upd_text(&r, "from"), upd_text(&r, "to")),
        ("1.0.0".into(), "1.1.0".into())
    );
    assert!(upd_count(&r, "gone") >= 1, "{r:?}");
    let Value::Array(gone) = upd_field(&r, "gone_keys") else {
        panic!("{r:?}")
    };
    assert!(gone.contains(&Value::from("u1/c2")), "{gone:?}");
    let reason = upd_text(&r, "reason");
    assert!(
        reason.contains("u1 did not declare") && reason.contains("within 8 s"),
        "{reason}"
    );

    // the old version runs again, on its data as it was
    let reg = env.ctl.registry();
    let p = &reg.packages["updpkg"];
    assert_eq!(p.version, "1.0.0");
    assert!(p.previous.is_none(), "nothing is kept after a rollback");
    assert!(root.join("updpkg/1.0.0/bin/run").exists() && !root.join("updpkg/1.1.0").exists());
    assert!(!dir.join("links/u1/data/lossy-was-here").exists());
    // the new version deleted the saved tree: only the restore point has c2
    upd_c2(&env, "c2 is back after the rollback").await;
    assert!(tree.is_file(), "the private data is the restore point's");
    assert_eq!(
        upd_sys(&env, "packages/updpkg/version").await,
        Some(Value::from("1.0.0"))
    );
    // one restore point of the link, listed with its version and size
    let Some(Value::Array(points)) = upd_sys(&env, "links/u1/restore_points").await else {
        panic!("restore_points")
    };
    assert_eq!(points.len(), 1, "{points:?}");
    assert_eq!(upd_text(&points[0], "version"), "1.0.0");
    assert!(upd_count(&points[0], "size") > 0 && upd_count(&points[0], "at") > 0);
    // it is a link backup sealed for this broker (no passphrase, and the
    // host's `backups.export_secrets` is off): settings and private data,
    // every data file sealed, no package and no history in it
    let point_dir = dir.join("restore/u1");
    let sealed: Vec<_> = std::fs::read_dir(&point_dir)
        .unwrap()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "wyrm-link"))
        .collect();
    assert_eq!(sealed.len(), 1);
    let pm = wyrm_admin::backup::read_manifest(&sealed[0].path()).unwrap();
    assert_eq!(pm.kind, wyrm_admin::backup::Kind::Link);
    assert_eq!(pm.sealed.how.name(), "broker");
    let data = pm
        .section(wyrm_admin::backup::SectionName::Data)
        .expect("the private data");
    assert!(data.files.iter().all(|f| f.sealed));
    assert!(data
        .files
        .iter()
        .any(|f| f.path == "data/files/framework.tree"));
    assert!(
        pm.section(wyrm_admin::backup::SectionName::Package)
            .is_none()
            && pm
                .section(wyrm_admin::backup::SectionName::History)
                .is_none()
    );
    // the key list of the health check is kept beside it
    let kept = wyrm_admin::restore_point::list(&dir.join("restore"), "u1");
    assert_eq!(kept.len(), 1);
    assert!(kept[0].keys_known && kept[0].keys.iter().any(|k| k.contains("c2")));

    let audit = env.ctl.audit_tail(200);
    for op in ["restore_point", "package_update", "update_rollback"] {
        assert!(audit.iter().any(|r| r.op.name() == op), "{op}: {audit:?}");
    }
    let rb = audit
        .iter()
        .find(|r| r.op.name() == "update_rollback")
        .unwrap();
    assert!(
        rb.key == "updpkg" && rb.detail.contains("data restored: u1"),
        "{rb:?}"
    );

    // a version whose link never says hello goes the same way
    let (ok, msg) = upd_call(
        &env,
        &links,
        "install_zip",
        vec![
            ("name", Value::from("u1")),
            ("zip", Value::Bytes(upd_dead("1.2.0"))),
            ("auto_rollback_s", Value::UInt(6)),
        ],
    )
    .await;
    assert!(ok, "{msg}");
    let r = upd_result(&env, 90).await;
    assert_eq!(upd_text(&r, "result"), "rolled_back", "{r:?}");
    assert!(
        upd_text(&r, "reason").contains("u1 did not come back within 6 s"),
        "{r:?}"
    );
    assert_eq!(env.ctl.registry().packages["updpkg"].version, "1.0.0");
    upd_c2(&env, "c2 is back after the second rollback").await;
    env.stop().await;
}

/// ADR 0048 §1.5–1.6: with `auto_rollback_s: 0` the new version stays and
/// the report names what is gone; `rollback` then brings the old version
/// and the link's data back by hand.
#[tokio::test(flavor = "multi_thread")]
async fn package_update_reports_gone_and_rolls_back_by_hand() {
    let dir = temp_dir("upd-report");
    let env = Env::start_in(&dir, "").await;
    upd_setup(&env).await;
    let links = format!("wy/{SITE}/sys/links");
    let package = format!("wy/{SITE}/sys/packages/updpkg");
    // nothing to go back to yet
    let (ok, msg) = upd_call(&env, &package, "rollback", vec![]).await;
    assert!(!ok && msg.contains("no previous version"), "{msg}");

    let (ok, msg) = upd_call(
        &env,
        &links,
        "install_zip",
        vec![
            ("name", Value::from("u1")),
            ("zip", Value::Bytes(upd_lossy("1.1.0"))),
            ("auto_rollback_s", Value::UInt(0)),
        ],
    )
    .await;
    assert!(ok && msg.contains("1.0.0 → 1.1.0"), "{msg}");
    // while the links are being checked they are the check's: `busy`
    let c = env.client().await;
    let err = c
        .invoke_one(
            &format!("{links}/u1"),
            "stop",
            Value::Map(Default::default()),
        )
        .await
        .expect_err("busy during the check");
    assert!(err.is(wyrm_core::Status::Busy), "{err}");
    let (ok, msg) = upd_call(
        &env,
        &links,
        "install_zip",
        vec![
            ("name", Value::from("u1")),
            (
                "zip",
                Value::Bytes(upd_good("1.3.0", serde_json::json!({}))),
            ),
        ],
    )
    .await;
    assert!(!ok && msg.contains("being checked"), "{msg}");

    let r = upd_result(&env, 90).await;
    assert_eq!(upd_text(&r, "result"), "ok", "{r:?}");
    assert!(upd_count(&r, "gone") >= 1, "{r:?}");
    let Value::Array(gone) = upd_field(&r, "gone_keys") else {
        panic!("{r:?}")
    };
    assert!(gone.contains(&Value::from("u1/c2")), "{gone:?}");
    assert!(upd_text(&r, "reason").contains("not rolled back"), "{r:?}");
    // the new version stays, the old one is kept for a rollback
    let reg = env.ctl.registry();
    let p = &reg.packages["updpkg"];
    assert_eq!(p.version, "1.1.0");
    let prev = p.previous.as_deref().expect("the previous version is kept");
    assert_eq!(prev.def.version, "1.0.0");
    assert!(prev.keep_until > prev.replaced + 6 * 86_400);
    let shown = upd_sys(&env, "packages/updpkg/previous").await.unwrap();
    assert_eq!(upd_text(&shown, "version"), "1.0.0");
    assert_eq!(upd_count(&shown, "keep_until"), prev.keep_until);
    assert!(dir.join("links/u1/data/lossy-was-here").exists());

    // only the kept version can be named
    let (ok, msg) = upd_call(
        &env,
        &package,
        "rollback",
        vec![("to", Value::from("0.9.0"))],
    )
    .await;
    assert!(!ok && msg.contains("1.0.0"), "{msg}");
    let (ok, msg) = upd_call(
        &env,
        &package,
        "rollback",
        vec![("to", Value::from("1.0.0"))],
    )
    .await;
    assert!(ok && msg.contains("1.1.0 → 1.0.0"), "{msg}");
    assert!(msg.contains("data restored: u1"), "{msg}");
    let reg = env.ctl.registry();
    assert_eq!(reg.packages["updpkg"].version, "1.0.0");
    assert!(reg.packages["updpkg"].previous.is_none());
    let root = env.ctl.packages_root();
    assert!(root.join("updpkg/1.0.0/bin/run").exists() && !root.join("updpkg/1.1.0").exists());
    assert!(!dir.join("links/u1/data/lossy-was-here").exists());
    upd_c2(&env, "c2 is back after the rollback").await;
    let r = upd_sys(&env, "packages/updpkg/last_update").await.unwrap();
    assert_eq!(upd_text(&r, "result"), "rolled_back", "{r:?}");
    assert!(upd_text(&r, "reason").contains("rolled back by"), "{r:?}");
    // the counts of the update that was undone stay with it
    assert!(upd_count(&r, "gone") >= 1, "{r:?}");
    assert!(env
        .ctl
        .audit_tail(200)
        .iter()
        .any(|r| r.op.name() == "update_rollback" && r.detail.contains("rolled back by")));
    env.stop().await;
}

/// ADR 0048 §1.7: `state` and `reads_state`. A version that does not read
/// the installed store format is an update that changes it: refused without
/// a restore point, reported as such with one; a version that reads the
/// installed format is not.
#[tokio::test(flavor = "multi_thread")]
async fn package_update_that_changes_the_store_format() {
    let dir = temp_dir("upd-state");
    let env = Env::start_in(&dir, "").await;
    upd_setup(&env).await;
    let links = format!("wy/{SITE}/sys/links");
    assert_eq!(
        upd_sys(&env, "packages/updpkg/state").await,
        Some(Value::UInt(1))
    );
    let v2 = || upd_good("2.0.0", serde_json::json!({ "state": 2 }));
    let (ok, msg) = upd_call(
        &env,
        &links,
        "install_zip",
        vec![
            ("name", Value::from("u1")),
            ("zip", Value::Bytes(v2())),
            ("restore_point", Value::Bool(false)),
        ],
    )
    .await;
    assert!(
        !ok && msg.contains("changes the store format") && msg.contains("restore_point: true"),
        "{msg}"
    );
    // nothing was installed
    assert_eq!(env.ctl.registry().packages["updpkg"].version, "1.0.0");
    assert!(!env.ctl.packages_root().join("updpkg/2.0.0").exists());
    assert!(!dir.join("restore/u1").exists());

    let (ok, msg) = upd_call(
        &env,
        &links,
        "install_zip",
        vec![("name", Value::from("u1")), ("zip", Value::Bytes(v2()))],
    )
    .await;
    assert!(ok, "{msg}");
    let r = upd_result(&env, 90).await;
    assert_eq!(upd_text(&r, "result"), "ok", "{r:?}");
    assert_eq!(upd_field(&r, "changes_state"), Value::Bool(true));
    assert_eq!(upd_field(&r, "restore_point"), Value::Bool(true));
    assert_eq!(upd_count(&r, "gone"), 0, "{r:?}");
    assert_eq!(
        upd_sys(&env, "packages/updpkg/state").await,
        Some(Value::UInt(2))
    );
    let prev = upd_sys(&env, "packages/updpkg/previous").await.unwrap();
    assert_eq!(upd_field(&prev, "changes_state"), Value::Bool(true));
    assert!(dir.join("restore/u1").is_dir());

    // a version that reads the installed format changes nothing: it may
    // go without a restore point
    let v3 = upd_good(
        "3.0.0",
        serde_json::json!({ "state": 3, "reads_state": [2, 3] }),
    );
    let (ok, msg) = upd_call(
        &env,
        &links,
        "install_zip",
        vec![
            ("name", Value::from("u1")),
            ("zip", Value::Bytes(v3)),
            ("restore_point", Value::Bool(false)),
        ],
    )
    .await;
    assert!(ok, "{msg}");
    let r = upd_result(&env, 90).await;
    assert_eq!(upd_text(&r, "result"), "ok", "{r:?}");
    assert_eq!(upd_field(&r, "changes_state"), Value::Bool(false));
    assert_eq!(upd_field(&r, "restore_point"), Value::Bool(false));
    // a manifest that could not read its own store is no package
    let bad = upd_good(
        "4.0.0",
        serde_json::json!({ "state": 4, "reads_state": [3] }),
    );
    let (ok, msg) = upd_call(
        &env,
        &links,
        "install_zip",
        vec![("name", Value::from("u1")), ("zip", Value::Bytes(bad))],
    )
    .await;
    assert!(!ok && msg.contains("reads_state"), "{msg}");
    // an argument out of range is an error, not a result
    let c = env.client().await;
    let err = c
        .invoke_one(
            &links,
            "install_zip",
            Value::Map(BTreeMap::from([
                ("name".to_owned(), Value::from("u1")),
                ("zip".to_owned(), Value::Bytes(v2())),
                ("auto_rollback_s".to_owned(), Value::UInt(100_000)),
            ])),
        )
        .await
        .expect_err("out of range");
    assert!(err.is(wyrm_core::Status::InvalidParameter), "{err}");
    env.stop().await;
}

/// ADR 0048 §1.1–1.2: the repository's version shows as `latest` /
/// `update_available` (and in `sys/links/updates_available`), and
/// `sys/packages/<name>/~act/update` installs it by the index's SHA-256.
#[tokio::test(flavor = "multi_thread")]
async fn package_update_from_the_repository() {
    let v2 = upd_good(
        "2.0.0",
        serde_json::json!({ "state": 2, "reads_state": [1, 2] }),
    );
    let mut files = std::collections::HashMap::new();
    let index = serde_json::json!([
        { "name": "updpkg", "version": "2.0.0", "url": "v2.zip",
          "sha256": wyrm_core::hex::sha256_hex(&v2),
          "state": 2, "reads_state": [1, 2] },
    ]);
    files.insert("/v2.zip".to_owned(), (200, String::new(), v2));
    files.insert(
        "/index.json".to_owned(),
        (200, String::new(), index.to_string().into_bytes()),
    );
    let port = serve_files(files).await;
    let env = Env::start(
        "upd-repo",
        &format!(r#"packages: {{ repository: "http://127.0.0.1:{port}/index.json" }},"#),
    )
    .await;
    upd_setup(&env).await;
    let package = format!("wy/{SITE}/sys/packages/updpkg");
    eventually("the index names the update", 40, || async {
        (upd_sys(&env, "packages/updpkg/latest").await? == Value::from("2.0.0")).then_some(())
    })
    .await;
    assert_eq!(
        upd_sys(&env, "packages/updpkg/update_available").await,
        Some(Value::Bool(true))
    );
    // 2.0.0 reads state 1: the store format stays
    assert_eq!(
        upd_sys(&env, "packages/updpkg/changes_state").await,
        Some(Value::Bool(false))
    );
    assert_eq!(upd_available(&env).await, Some(Value::UInt(1)));

    let (ok, msg) = upd_call(
        &env,
        &package,
        "update",
        vec![("version", Value::from("9.9.9"))],
    )
    .await;
    assert!(!ok && msg.contains("2.0.0"), "{msg}");
    let (ok, msg) = upd_call(&env, &package, "update", vec![]).await;
    assert!(ok && msg.contains("1.0.0 → 2.0.0"), "{msg}");
    let r = upd_result(&env, 90).await;
    assert_eq!(upd_text(&r, "result"), "ok", "{r:?}");
    assert_eq!(upd_count(&r, "gone"), 0, "{r:?}");
    assert!(upd_count(&r, "kept") >= 2, "{r:?}");
    let Value::Array(of) = upd_field(&r, "links") else {
        panic!("{r:?}")
    };
    assert_eq!(of, [Value::from("u1")]);
    let reg = env.ctl.registry();
    let p = &reg.packages["updpkg"];
    assert_eq!((p.version.as_str(), p.state()), ("2.0.0", 2));
    assert!(p.source.starts_with("repository "), "{}", p.source);
    upd_c2(&env, "the link kept its connection").await;
    eventually("no update is left", 20, || async {
        (upd_sys(&env, "packages/updpkg/update_available").await? == Value::Bool(false)
            && upd_available(&env).await? == Value::UInt(0))
        .then_some(())
    })
    .await;
    let (ok, msg) = upd_call(&env, &package, "update", vec![]).await;
    assert!(!ok && msg.contains("installed already"), "{msg}");
    // an unknown package is an error of its own
    let c = env.client().await;
    let err = c
        .invoke_one(
            &format!("wy/{SITE}/sys/packages/nope"),
            "update",
            Value::Map(Default::default()),
        )
        .await
        .expect_err("no such package");
    assert!(!err.is(wyrm_core::Status::Ok), "{err}");
    let audit = env.ctl.audit_tail(200);
    assert!(
        audit
            .iter()
            .any(|r| r.op.name() == "package_update" && r.detail.contains("1.0.0 → 2.0.0 ok")),
        "{audit:?}"
    );
    env.stop().await;
}

/// ADR 0048 §1 (rights): an update whose new version asks for a grant its
/// links do not have installs nothing without `accept`; with it, each link
/// of the package gets the grant, and keeps it after a rollback.
#[tokio::test(flavor = "multi_thread")]
async fn package_update_with_new_grants_needs_accept() {
    let dir = temp_dir("upd-accept");
    let env = Env::start_in(&dir, MOCK).await;
    upd_setup(&env).await;
    let links = format!("wy/{SITE}/sys/links");
    let grant = "wy/{site}/downstream/mock";
    let asks = serde_json::json!({ "requester": [{ "path": grant, "level": "read" }] });
    let update = |accept: Option<bool>| {
        let mut args = vec![
            ("name", Value::from("u1")),
            ("zip", Value::Bytes(upd_good("2.0.0", asks.clone()))),
        ];
        args.extend(accept.map(|a| ("accept", Value::Bool(a))));
        args
    };
    assert!(env.ctl.registry().links["u1"].grants.is_empty());

    // without accept: the message names what is asked, nothing is installed
    for accept in [None, Some(false)] {
        let (ok, msg) = upd_call(&env, &links, "install_zip", update(accept)).await;
        assert!(!ok, "{msg}");
        assert!(msg.contains("asks for more than its links have"), "{msg}");
        assert!(
            msg.contains("read") && msg.contains("downstream/mock"),
            "{msg}"
        );
        assert!(msg.contains("Nothing is installed"), "{msg}");
    }
    let reg = env.ctl.registry();
    assert_eq!(reg.packages["updpkg"].version, "1.0.0");
    assert!(reg.packages["updpkg"].previous.is_none());
    assert!(reg.links["u1"].grants.is_empty());
    assert!(!dir.join("packages/updpkg/2.0.0").exists());
    assert!(!dir.join("restore/u1").exists(), "no restore point either");
    drop(reg);

    // with accept: installed, the link has the grant
    let (ok, msg) = upd_call(&env, &links, "install_zip", update(Some(true))).await;
    assert!(ok && msg.contains("1.0.0 → 2.0.0"), "{msg}");
    let r = upd_result(&env, 180).await;
    assert_eq!(upd_text(&r, "result"), "ok", "{r:?}");
    let reg = env.ctl.registry();
    assert_eq!(reg.packages["updpkg"].version, "2.0.0");
    let read = wyrm_admin::registry::LinkGrant::new(grant, wyrm_core::Perm::Read);
    assert_eq!(reg.links["u1"].grants, std::slice::from_ref(&read));
    drop(reg);
    upd_c2(&env, "c2 is still there on 2.0.0").await;

    // a rollback brings 1.0.0 back; the accepted grant stays with the link
    let package = format!("wy/{SITE}/sys/packages/updpkg");
    let (ok, msg) = upd_call(&env, &package, "rollback", vec![]).await;
    assert!(ok, "{msg}");
    let r = upd_result(&env, 90).await;
    assert_eq!(upd_text(&r, "result"), "rolled_back", "{r:?}");
    let reg = env.ctl.registry();
    assert_eq!(reg.packages["updpkg"].version, "1.0.0");
    assert_eq!(reg.links["u1"].grants, [read]);
    drop(reg);
    env.stop().await;
}

/// ADR 0086: a package whose component is a driver of the framework. The install makes a link
/// `pkg:<name>` with the host's params and an empty tree; its connections come from its own
/// actions, stay over an update (which restarts the link: the schema may be another), and the
/// host's params are checked at an `update` of them.
#[tokio::test(flavor = "multi_thread")]
async fn a_framework_driver_installs_runs_and_updates() {
    use wyrm_link_sdk::package::Capabilities;
    let Some(component) = component_with("wyrm-link-mock", &["--no-default-features"]) else {
        eprintln!("SKIP a_framework_driver_installs: no wasm32-unknown-unknown target");
        return;
    };
    let map = |kv: &[(&str, Value)]| {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    };
    let env = Env::start("fwdriver", "").await;
    let c = env.client().await.with_timeout(Duration::from_secs(60));
    let zip = |version: &str| {
        let caps = Capabilities {
            memory_mb: Some(16),
            ..Capabilities::default()
        };
        echo_app_zip_of_world("fwmock", version, &component, caps, "wyrm:driver@0.1.0")
    };
    let (ok, msg) = install_zip(&c, "f1", zip("1.0.0")).await;
    assert!(ok, "{msg}");
    let root = format!("wy/{SITE}/downstream/f1");
    let add = |path: String, action: &'static str, args: Value| {
        let c = &c;
        async move {
            eventually(action, 20, || {
                let args = args.clone();
                let path = path.clone();
                async move { c.invoke_one(&path, action, args).await.ok() }
            })
            .await
        }
    };
    add(
        root.clone(),
        "add_connection",
        map(&[("name", "c1".into())]),
    )
    .await;
    let conn = format!("{root}/c1");
    add(conn.clone(), "add_device", map(&[("name", "d1".into())])).await;
    let point = map(&[
        ("name", "n".into()),
        ("kind", "counter".into()),
        ("poll_s", Value::Float(0.05)),
    ]);
    add(format!("{conn}/d1"), "add_point", point).await;
    let n = format!("{conn}/d1/n");
    let polled = |what: &'static str| {
        let (c, n) = (&c, n.clone());
        async move {
            // a stored value may be of the instance before: the counter has to go on
            eventually(what, 30, || async {
                let (a, b) = (last_val(c, &n).await?, {
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    last_val(c, &n).await?
                });
                matches!((a, b), (Value::Float(a), Value::Float(b)) if b > a).then_some(())
            })
            .await
        }
    };
    polled("the component polls").await;

    // params that its driver refuses
    let node = format!("wy/{SITE}/sys/links/f1");
    let bad = map(&[("params", map(&[("memory_mb", Value::UInt(0))]))]);
    let e = c.invoke_one(&node, "update", bad).await.unwrap_err();
    assert_eq!(
        status_of(&e),
        Some(wyrm_core::Status::InvalidParameter),
        "{e}"
    );

    let (ok, msg) = install_zip(&c, "f1", zip("1.0.1")).await;
    assert!(ok && msg.contains("1.0.0 → 1.0.1"), "{msg}");
    let audit = env.ctl.audit_tail(50);
    assert!(
        !audit.iter().any(|r| r.op.name() == "hot_start"),
        "{audit:?}"
    );
    polled("the tree is there and polls after the update").await;
    env.stop().await;
}

/// ADR 0086: `use_package` puts a link on the other form of its driver and back. Its id, tree,
/// grants and sealed passwords stay; the component sends nowhere until its `net` lets it reach
/// loopback.
#[tokio::test(flavor = "multi_thread")]
async fn a_link_goes_from_process_to_component_and_back() {
    use wyrm_link_snmp::{ber, sim};
    let Some(component) = component_with("wyrm-link-snmp", &["--no-default-features"]) else {
        eprintln!("SKIP a_link_goes_from_process_to_component: no wasm32-unknown-unknown target");
        return;
    };
    let map = |kv: &[(&str, Value)]| {
        Value::Map(
            kv.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    };
    let (addr, agent, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let oid = ber::Oid(vec![1, 3, 6, 1, 4, 1, 64999, 9, 0]);
    let tell = |n: u32| {
        let object = sim::Object {
            value: ber::SnmpValue::Gauge32(n),
            writable: false,
        };
        agent.lock().unwrap().mib.insert(oid.clone(), object);
    };
    let env = Env::start("useform", "").await;
    let c = env.client().await.with_timeout(Duration::from_secs(60));
    let zip = driver_package_with("snmp", "1.0.0", "SNMP as a process", "snmp", None);
    // a new process link rebuilds the router, and an answer on its way then is lost
    let watch = BrokerWatch::new(&env).await;
    let (ok, msg) = install_zip(&c, "s1", zip).await;
    assert!(ok, "{msg}");
    watch.rebuilt("the rebuild after the install of s1").await;
    let root = format!("wy/{SITE}/downstream/s1");
    let call = |path: String, action: &'static str, args: Value| {
        let c = &c;
        async move {
            eventually(action, 30, || {
                let (args, path) = (args.clone(), path.clone());
                async move {
                    let r = c.invoke_one(&path, action, args).await;
                    r.inspect_err(|e| eprintln!("{path} {action}: {e}")).ok()
                }
            })
            .await
        }
    };
    let conn = map(&[
        ("name", "c1".into()),
        ("host", "127.0.0.1".into()),
        ("port", Value::UInt(addr.port().into())),
        ("user", "sha256user".into()),
        ("auth_protocol", "sha256".into()),
        ("auth_passphrase", "sha256user-pass".into()),
        ("priv_protocol", "aes128".into()),
        ("priv_passphrase", "sha256user-pass".into()),
    ]);
    call(root.clone(), "add_snmp_v3", conn).await;
    let dev = map(&[("name", "d1".into())]);
    call(format!("{root}/c1"), "add_device", dev).await;
    let point = map(&[
        ("name", "n".into()),
        ("oid", oid.to_string().into()),
        ("conv", "gauge".into()),
        ("poll_s", Value::Float(0.05)),
    ]);
    call(format!("{root}/c1/d1"), "add_point", point).await;
    let key = format!("{root}/c1/d1/n");
    let reads = |n: u32, what: &'static str| {
        tell(n);
        let (c, key) = (&c, key.clone());
        async move {
            eventually(what, 40, || async {
                let v = last_val(c, &key).await?.as_f64()?;
                (v == f64::from(n)).then_some(())
            })
            .await
        }
    };
    reads(1, "the process reads the agent").await;
    let node = format!("wy/{SITE}/sys/links/s1");
    let grant = map(&[
        ("path", "wy/{site}/storage/x".into()),
        ("level", "read".into()),
    ]);
    // a grant and a new form rebuild the router, and an answer on its way then is lost
    invoke_rebuilt(&env, &node, "grant", grant).await.unwrap();
    let was = env.ctl.registry().links["s1"].clone();
    assert_eq!(was.grants.len(), 1);

    let to = |p: &str| map(&[("package", p.into())]);
    // not installed, and a package of another driver; the client may still be on its way to the
    // new router, which answers `busy` until all of the broker is up
    let e = eventually("the new router answers", 40, || async {
        let r = c.invoke_one(&node, "use_package", to("snmp-wasm")).await;
        let e = r.unwrap_err();
        use wyrm_core::Status::{Busy, Disconnected, Timeout};
        let not_yet = [Timeout, Disconnected, Busy].into_iter().any(|s| e.is(s));
        (!not_yet).then_some(e)
    })
    .await;
    assert!(e.to_string().contains("not installed"), "{e}");
    let e = c.invoke_one(&node, "use_package", to("modbus")).await;
    assert!(e.unwrap_err().to_string().contains("no other form"));
    // the package comes with a link of its own, which goes
    let caps = wyrm_link_sdk::package::Capabilities::default();
    let zip = echo_app_zip_of_world("snmp-wasm", "1.0.0", &component, caps, "wyrm:driver@0.1.0");
    let (ok, msg) = install_zip(&c, "other", zip).await;
    assert!(ok, "{msg}");
    // who installs it reads where an address is a grant
    assert!(
        msg.contains("host of snmp_v3 (udp to the port in port, default 161)"),
        "{msg}"
    );
    let other = format!("wy/{SITE}/sys/links/other");
    c.invoke_one(&other, "remove", map(&[])).await.unwrap();
    assert!(!env.ctl.registry().links.contains_key("other"));

    let e = c.invoke_one(&node, "use_package", to("snmp-wasm")).await;
    let e = e.unwrap_err().to_string();
    assert!(
        e.contains("host of snmp_v3 (udp to the port in port"),
        "{e}"
    );
    let on = map(&[
        ("package", "snmp-wasm".into()),
        ("accept", Value::Bool(true)),
    ]);
    let r = invoke_rebuilt(&env, &node, "use_package", on).await;
    r.unwrap();
    let now = env.ctl.registry().links["s1"].clone();
    assert_eq!(
        (now.driver.as_str(), now.mode),
        ("pkg:snmp-wasm", wyrm_admin::Mode::Embedded)
    );
    assert_eq!(now.grants, was.grants);
    // The typed address is loopback, so nothing reaches the agent. The component runs and was
    // refused: that is said on the connection, and a value of before is not.
    let refused = format!("{root}/c1/error");
    eventually("the component is refused its send", 40, || async {
        let v = last_val(&c, &refused).await?;
        matches!(&v, Value::Str(s) if s.contains("net list")).then_some(())
    })
    .await;
    let asked = agent.lock().unwrap().requests;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(agent.lock().unwrap().requests, asked);
    let net = format!("udp:127.0.0.1:{}", addr.port());
    let params = map(&[("params", map(&[("net", net.as_str().into())]))]);
    call(node.clone(), "update", params).await;
    reads(2, "the component reads the agent with the sealed passwords").await;

    let e = refusal_of_the_new_router(&c, &node, "use_package", to("snmp")).await;
    assert!(e.contains("no net list"), "{e}");
    let back = map(&[("package", "snmp".into()), ("accept", Value::Bool(true))]);
    let r = invoke_rebuilt(&env, &node, "use_package", back).await;
    r.unwrap();
    let back = env.ctl.registry().links["s1"].clone();
    assert_eq!(
        (back.driver.as_str(), back.mode),
        ("pkg:snmp", wyrm_admin::Mode::Process)
    );
    assert_eq!(back.grants, was.grants);
    // nothing of the component is left in its params
    let params: Value = wyrm_core::codec::from_slice(&back.params).unwrap();
    assert_eq!(params, map(&[]));
    reads(3, "the process reads the agent again").await;
    env.stop().await;
}

/// The refusal of `action` on `node`, from the broker that is up. A rebuild of the router ends
/// with a short time in which the new router answers and the broker still says `busy: the broker
/// is restarting; try again`: the caller tries again, as the text says, and so does this.
async fn refusal_of_the_new_router(
    c: &WyrmClient,
    node: &str,
    action: &str,
    args: Value,
) -> String {
    eventually("the new router answers", 40, || async {
        let e = c.invoke_one(node, action, args.clone()).await.unwrap_err();
        use wyrm_core::Status::{Busy, Disconnected, Timeout};
        let not_yet = [Timeout, Disconnected, Busy].into_iter().any(|s| e.is(s));
        (!not_yet).then(|| e.to_string())
    })
    .await
}

/// ADR 0086, step 4: the same for a driver on a serial line. The port that a person entered goes with
/// the link, and the component opens that one alone. No such device is here: each form says so.
#[tokio::test(flavor = "multi_thread")]
async fn a_serial_link_goes_from_process_to_component_and_back() {
    let Some(component) = component_with("wyrm-link-mbus", &["--no-default-features"]) else {
        eprintln!("SKIP a_serial_link_goes_from_process: no wasm32-unknown-unknown target");
        return;
    };
    let map = |kv: &[(&str, Value)]| {
        let own = |(k, v): &(&str, Value)| ((*k).to_owned(), v.clone());
        Value::Map(kv.iter().map(own).collect())
    };
    let env = Env::start("useserial", "").await;
    let c = env.client().await.with_timeout(Duration::from_secs(60));
    // a component that imports serial ports must ask for them
    let wasm = |serial: Option<u32>| {
        let caps = wyrm_link_sdk::package::Capabilities {
            serial,
            ..Default::default()
        };
        echo_app_zip_of_world("mbus-wasm", "1.0.0", &component, caps, "wyrm:driver@0.1.0")
    };
    let (ok, msg) = install_zip(&c, "other", wasm(None)).await;
    assert!(!ok && msg.contains("serial"), "{msg}");
    let (ok, msg) = install_zip_with(&c, "other", wasm(Some(1)), false).await;
    let port = "may open the serial port that a person enters in port of rs485_connection";
    let asks = "asks for: 1 serial port; each connection ";
    assert!(!ok && msg.contains(asks) && msg.contains(port), "{msg}");
    let (ok, msg) = install_zip(&c, "other", wasm(Some(1))).await;
    assert!(ok, "{msg}");
    assert!(msg.contains(port), "{msg}");
    let other = format!("wy/{SITE}/sys/links/other");
    c.invoke_one(&other, "remove", map(&[])).await.unwrap();

    let zip = driver_package_with("mbus", "1.0.0", "M-Bus as a process", "mbus", None);
    let (ok, msg) = install_zip(&c, "m1", zip).await;
    assert!(ok, "{msg}");
    let root = format!("wy/{SITE}/downstream/m1");
    let conn = map(&[
        ("name", "c1".into()),
        ("port", "/dev/ttyUSB987".into()),
        ("timeout_ms", Value::UInt(777)),
    ]);
    eventually("add a connection", 40, || async {
        let r = c.invoke_one(&root, "add_serial_connection", conn.clone());
        r.await.inspect_err(|e| eprintln!("{e}")).ok()
    })
    .await;
    let error = format!("{root}/c1/error");
    let says = |what: &'static str| {
        let (c, error) = (&c, &error);
        async move {
            eventually(what, 40, || async {
                let v = last_val(c, error).await?;
                matches!(&v, Value::Str(s) if s.contains("ttyUSB987") && !s.contains("grant"))
                    .then_some(())
            })
            .await
        }
    };
    says("the process tries the port").await;
    let was = env.ctl.registry().links["m1"].clone();
    let node = format!("wy/{SITE}/sys/links/m1");
    let to = |p: &str, accept: bool| map(&[("package", p.into()), ("accept", Value::Bool(accept))]);
    let r = invoke_rebuilt(&env, &node, "use_package", to("mbus-wasm", true)).await;
    r.unwrap();
    let now = env.ctl.registry().links["m1"].clone();
    assert_eq!(
        (now.driver.as_str(), now.mode),
        ("pkg:mbus-wasm", wyrm_admin::Mode::Embedded)
    );
    assert_eq!(now.grants, was.grants);
    says("the component has the port of the person and tries it").await;

    let e = refusal_of_the_new_router(&c, &node, "use_package", to("mbus", false)).await;
    assert!(e.contains("asks for"), "{e}");
    let r = invoke_rebuilt(&env, &node, "use_package", to("mbus", true)).await;
    r.unwrap();
    let back = env.ctl.registry().links["m1"].clone();
    assert_eq!(back.driver, "pkg:mbus");
    let params: Value = wyrm_core::codec::from_slice(&back.params).unwrap();
    assert_eq!(params, map(&[]));
    says("the process tries the port again").await;
    env.stop().await;
}

/// ADR 0086, step 5: the same for BACnet/IP, whose package asks for the port of BACnet and for
/// broadcasts to it. The addresses of the devices are in the `net` list alone.
#[tokio::test(flavor = "multi_thread")]
async fn a_bacnet_link_goes_from_process_to_component_and_back() {
    use wyrm_link_bacnet::{codec::AppValue, sim};
    let Some(component) = component_with("wyrm-link-bacnet", &["--no-default-features"]) else {
        eprintln!("SKIP a_bacnet_link_goes_from_process: no wasm32-unknown-unknown target");
        return;
    };
    let map = |kv: &[(&str, Value)]| {
        let own = |(k, v): &(&str, Value)| ((*k).to_owned(), v.clone());
        Value::Map(kv.iter().map(own).collect())
    };
    let (addr, device, _task) = sim::spawn("127.0.0.1:0", 1234).await.unwrap();
    let env = Env::start("usebacnet", "").await;
    let c = env.client().await.with_timeout(Duration::from_secs(60));
    let zip = driver_package_with("bacnet", "1.0.0", "BACnet as a process", "bacnet", None);
    let watch = BrokerWatch::new(&env).await;
    let (ok, msg) = install_zip(&c, "b1", zip).await;
    assert!(ok, "{msg}");
    watch.rebuilt("the rebuild after the install of b1").await;
    let root = format!("wy/{SITE}/downstream/b1");
    let call = |path: String, action: &'static str, args: Value| {
        let c = &c;
        async move {
            eventually(action, 30, || {
                let (args, path) = (args.clone(), path.clone());
                async move {
                    let r = c.invoke_one(&path, action, args).await;
                    r.inspect_err(|e| eprintln!("{path} {action}: {e}")).ok()
                }
            })
            .await
        }
    };
    let conn = map(&[
        ("name", "c1".into()),
        ("bind_host", "127.0.0.1".into()),
        ("bind_port", Value::UInt(0)),
        ("broadcast", Value::Str(addr.to_string())),
        ("apdu_timeout_ms", Value::UInt(500)),
    ]);
    call(root.clone(), "add_connection", conn).await;
    let dev = map(&[
        ("name", "d1".into()),
        ("instance", Value::UInt(1234)),
        ("address", Value::Str(addr.to_string())),
    ]);
    call(format!("{root}/c1"), "add_device", dev).await;
    let point = map(&[
        ("name", "t".into()),
        ("object_type", "analog_input".into()),
        ("instance", Value::UInt(1)),
        ("poll_s", Value::Float(0.05)),
    ]);
    call(format!("{root}/c1/d1"), "add_point", point).await;
    let key = format!("{root}/c1/d1/t");
    let reads = |n: f32, what: &'static str| {
        let mut d = device.lock().unwrap();
        d.set_pv(sim::objects::AI1, AppValue::Real(n));
        drop(d);
        let (c, key) = (&c, key.clone());
        async move {
            eventually(what, 40, || async {
                let v = last_val(c, &key).await?.as_f64()?;
                (v == f64::from(n)).then_some(())
            })
            .await
        }
    };
    reads(1.0, "the process reads the device").await;
    let was = env.ctl.registry().links["b1"].clone();
    let node = format!("wy/{SITE}/sys/links/b1");

    let caps = wyrm_link_sdk::package::Capabilities {
        net: vec!["udp:bind:47808".into(), "udp:broadcast:47808".into()],
        ..Default::default()
    };
    let zip = echo_app_zip_of_world(
        "bacnet-wasm",
        "1.0.0",
        &component,
        caps,
        "wyrm:driver@0.1.0",
    );
    let (ok, msg) = install_zip_with(&c, "other", zip.clone(), false).await;
    assert!(!ok && !env.ctl.registry().links.contains_key("other"));
    for asks in ["udp:bind:47808", "udp:broadcast:47808"] {
        assert!(msg.contains(asks), "{asks}: {msg}");
    }
    let (ok, msg) = install_zip(&c, "other", zip).await;
    assert!(ok, "{msg}");
    let no_devices = "until you add their network, as udp:<network>:<port>";
    assert!(msg.contains(no_devices), "{msg}");
    let other = format!("wy/{SITE}/sys/links/other");
    c.invoke_one(&other, "remove", map(&[])).await.unwrap();
    let to = |p: &str, accept: bool| map(&[("package", p.into()), ("accept", Value::Bool(accept))]);
    let e = c.invoke_one(&node, "use_package", to("bacnet-wasm", false));
    let e = e.await.unwrap_err().to_string();
    for asks in [
        "udp:bind:47808",
        "udp:broadcast:47808",
        "broadcast (udp to its port or 47808; broadcast is 255.255.255.255:47808 at first)",
        "bbmd (udp to its port or 47808)",
    ] {
        assert!(e.contains(asks), "{asks}: {e}");
    }
    let r = invoke_rebuilt(&env, &node, "use_package", to("bacnet-wasm", true)).await;
    let said = format!("{:?}", r.unwrap());
    assert!(said.contains(no_devices), "{said}");
    let now = env.ctl.registry().links["b1"].clone();
    assert_eq!(
        (now.driver.as_str(), now.mode),
        ("pkg:bacnet-wasm", wyrm_admin::Mode::Embedded)
    );
    let params: Value = wyrm_core::codec::from_slice(&now.params).unwrap();
    let Value::Map(params) = params else { panic!() };
    let asked = "udp:bind:47808,udp:broadcast:47808";
    assert_eq!(params["net"], Value::from(asked));
    // the network of the devices is not in the list yet
    let refused = format!("{root}/c1/d1/error");
    eventually("the component is refused its send", 40, || async {
        let v = last_val(&c, &refused).await?;
        matches!(&v, Value::Str(s) if s.contains("net list")).then_some(())
    })
    .await;
    let net = format!("{asked},udp:{addr}");
    let params = map(&[("params", map(&[("net", net.as_str().into())]))]);
    call(node.clone(), "update", params).await;
    reads(2.0, "the component reads the device").await;

    let r = invoke_rebuilt(&env, &node, "use_package", to("bacnet", true)).await;
    r.unwrap();
    let back = env.ctl.registry().links["b1"].clone();
    assert_eq!(
        (back.driver.as_str(), back.mode),
        ("pkg:bacnet", wyrm_admin::Mode::Process)
    );
    assert_eq!((back.grants, back.params), (was.grants, was.params));
    reads(3.0, "the process reads the device again").await;
    env.stop().await;
}

/// ADR 0086, step 5: the same for a driver on a TCP connection. The address of the controller goes
/// with the link; the component dials it only when the link's `net` lets it reach loopback, and it
/// reads the tag that the process read.
#[tokio::test(flavor = "multi_thread")]
async fn a_tcp_link_goes_from_process_to_component_and_back() {
    use wyrm_link_enip::cip::CipType;
    use wyrm_link_enip::sim::{self, SimType};
    let Some(component) = component_with("wyrm-link-enip", &["--no-default-features"]) else {
        eprintln!("SKIP a_tcp_link_goes_from_process: no wasm32-unknown-unknown target");
        return;
    };
    let map = |kv: &[(&str, Value)]| {
        let own = |(k, v): &(&str, Value)| ((*k).to_owned(), v.clone());
        Value::Map(kv.iter().map(own).collect())
    };
    let (addr, plc, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let dint = SimType::Atomic(CipType::Dint);
    plc.lock().unwrap().add(None, "Count", dint, &[]);
    let tell = |n: i32| {
        let mut plc = plc.lock().unwrap();
        plc.tag_mut(None, "Count").unwrap().data = n.to_le_bytes().to_vec();
    };
    let env = Env::start("usetcp", "").await;
    let c = env.client().await.with_timeout(Duration::from_secs(60));
    let zip = driver_package_with("enip", "1.0.0", "EtherNet/IP as a process", "enip", None);
    // a new process link rebuilds the router, and an answer on its way then is lost
    let watch = BrokerWatch::new(&env).await;
    let (ok, msg) = install_zip(&c, "e1", zip).await;
    assert!(ok, "{msg}");
    watch.rebuilt("the rebuild after the install of e1").await;
    let root = format!("wy/{SITE}/downstream/e1");
    let call = |path: String, action: &'static str, args: Value| {
        let c = &c;
        async move {
            eventually(action, 30, || {
                let (args, path) = (args.clone(), path.clone());
                async move {
                    let r = c.invoke_one(&path, action, args).await;
                    r.inspect_err(|e| eprintln!("{path} {action}: {e}")).ok()
                }
            })
            .await
        }
    };
    let conn = map(&[
        ("name", "c1".into()),
        ("host", "127.0.0.1".into()),
        ("port", Value::UInt(addr.port().into())),
        ("timeout_ms", Value::UInt(777)),
    ]);
    call(root.clone(), "add_connection", conn).await;
    let dev = map(&[("name", "d1".into())]);
    call(format!("{root}/c1"), "add_device", dev).await;
    let point = map(&[
        ("name", "n".into()),
        ("tag", "Count".into()),
        ("poll_s", Value::Float(0.05)),
    ]);
    call(format!("{root}/c1/d1"), "add_point", point).await;
    let key = format!("{root}/c1/d1/n");
    let reads = |n: i32, what: &'static str| {
        tell(n);
        let (c, key) = (&c, key.clone());
        async move {
            eventually(what, 40, || async {
                let v = last_val(c, &key).await?.as_f64()?;
                (v == f64::from(n)).then_some(())
            })
            .await
        }
    };
    reads(1, "the process reads the controller").await;
    let was = env.ctl.registry().links["e1"].clone();
    let node = format!("wy/{SITE}/sys/links/e1");

    // the package comes with a link of its own, which goes; who installs it reads where an
    // address is a grant
    let caps = wyrm_link_sdk::package::Capabilities::default();
    let zip = echo_app_zip_of_world("enip-wasm", "1.0.0", &component, caps, "wyrm:driver@0.1.0");
    let (ok, msg) = install_zip(&c, "other", zip).await;
    assert!(ok, "{msg}");
    let host = "host (tcp to the port in port, default 44818)";
    assert!(msg.contains(host), "{msg}");
    let other = format!("wy/{SITE}/sys/links/other");
    c.invoke_one(&other, "remove", map(&[])).await.unwrap();

    let to = |p: &str, accept: bool| map(&[("package", p.into()), ("accept", Value::Bool(accept))]);
    let e = c.invoke_one(&node, "use_package", to("enip-wasm", false));
    let e = e.await.unwrap_err().to_string();
    assert!(e.contains(host), "{e}");
    let r = invoke_rebuilt(&env, &node, "use_package", to("enip-wasm", true)).await;
    r.unwrap();
    let now = env.ctl.registry().links["e1"].clone();
    assert_eq!(
        (now.driver.as_str(), now.mode),
        ("pkg:enip-wasm", wyrm_admin::Mode::Embedded)
    );
    assert_eq!(now.grants, was.grants);
    // The typed address is loopback, so the component may not dial it: that is said on the
    // connection, and the controller sees no new session.
    let refused = format!("{root}/c1/error");
    eventually("the component is refused its connection", 40, || async {
        let v = last_val(&c, &refused).await?;
        matches!(&v, Value::Str(s) if s.contains("net list")).then_some(())
    })
    .await;
    let sessions = plc.lock().unwrap().c.sessions;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(plc.lock().unwrap().c.sessions, sessions);
    let net = format!("127.0.0.1:{}", addr.port());
    let params = map(&[("params", map(&[("net", net.as_str().into())]))]);
    call(node.clone(), "update", params).await;
    reads(2, "the component reads the controller").await;
    assert!(plc.lock().unwrap().c.sessions > sessions);

    let e = refusal_of_the_new_router(&c, &node, "use_package", to("enip", false)).await;
    assert!(e.contains("no net list"), "{e}");
    let r = invoke_rebuilt(&env, &node, "use_package", to("enip", true)).await;
    r.unwrap();
    let back = env.ctl.registry().links["e1"].clone();
    assert_eq!(
        (back.driver.as_str(), back.mode),
        ("pkg:enip", wyrm_admin::Mode::Process)
    );
    assert_eq!(back.grants, was.grants);
    // nothing of the component is left in its params
    let params: Value = wyrm_core::codec::from_slice(&back.params).unwrap();
    assert_eq!(params, map(&[]));
    reads(3, "the process reads the controller again").await;
    env.stop().await;
}

/// ADR 0086, step 5: the same for a driver over TCP. The address that a person entered goes with the
/// link, and it is loopback, so the component dials nothing until its `net` has it.
#[tokio::test(flavor = "multi_thread")]
async fn the_s7_link_goes_from_process_to_component_and_back() {
    use wyrm_link_s7::sim;
    let Some(component) = component_with("wyrm-link-s7", &["--no-default-features"]) else {
        eprintln!("SKIP the_s7_link_goes_from_process: no wasm32-unknown-unknown target");
        return;
    };
    let map = |kv: &[(&str, Value)]| {
        let own = |(k, v): &(&str, Value)| ((*k).to_owned(), v.clone());
        Value::Map(kv.iter().map(own).collect())
    };
    let (addr, plc, _sim) = sim::spawn("127.0.0.1:0").await.unwrap();
    let env = Env::start("uses7", "").await;
    let c = env.client().await.with_timeout(Duration::from_secs(60));
    let zip = driver_package_with("s7", "1.0.0", "S7 as a process", "s7", None);
    let watch = BrokerWatch::new(&env).await;
    let (ok, msg) = install_zip(&c, "p1", zip).await;
    assert!(ok, "{msg}");
    watch.rebuilt("the rebuild after the install of p1").await;
    let root = format!("wy/{SITE}/downstream/p1");
    let call = |path: String, action: &'static str, args: Value| {
        let c = &c;
        async move {
            eventually(action, 30, || {
                let (args, path) = (args.clone(), path.clone());
                async move {
                    let r = c.invoke_one(&path, action, args).await;
                    r.inspect_err(|e| eprintln!("{path} {action}: {e}")).ok()
                }
            })
            .await
        }
    };
    let conn = map(&[
        ("name", "c1".into()),
        ("host", "127.0.0.1".into()),
        ("port", Value::UInt(addr.port().into())),
    ]);
    call(root.clone(), "add_connection", conn).await;
    let dev = map(&[("name", "d1".into())]);
    call(format!("{root}/c1"), "add_device", dev).await;
    let point = map(&[
        ("name", "n".into()),
        ("address", "DB1.DBW0".into()),
        ("poll_s", Value::Float(0.05)),
    ]);
    call(format!("{root}/c1/d1"), "add_point", point).await;
    let key = format!("{root}/c1/d1/n");
    let reads = |n: u16, what: &'static str| {
        plc.lock().unwrap().db(1, 1000)[..2].copy_from_slice(&n.to_be_bytes());
        let (c, key) = (&c, key.clone());
        async move {
            eventually(what, 40, || async {
                let v = last_val(c, &key).await?.as_f64()?;
                (v == f64::from(n)).then_some(())
            })
            .await
        }
    };
    reads(1, "the process reads the PLC").await;

    let caps = wyrm_link_sdk::package::Capabilities::default();
    let zip = echo_app_zip_of_world("s7-wasm", "1.0.0", &component, caps, "wyrm:driver@0.1.0");
    let (ok, msg) = install_zip(&c, "other", zip).await;
    assert!(ok, "{msg}");
    let host = "host (tcp to the port in port, default 102)";
    assert!(msg.contains(host), "{msg}");
    let other = format!("wy/{SITE}/sys/links/other");
    c.invoke_one(&other, "remove", map(&[])).await.unwrap();

    let was = env.ctl.registry().links["p1"].clone();
    let node = format!("wy/{SITE}/sys/links/p1");
    let to = |p: &str, accept: bool| map(&[("package", p.into()), ("accept", Value::Bool(accept))]);
    let e = c
        .invoke_one(&node, "use_package", to("s7-wasm", false))
        .await;
    let e = e.unwrap_err().to_string();
    assert!(e.contains(host), "{e}");
    let r = invoke_rebuilt(&env, &node, "use_package", to("s7-wasm", true)).await;
    r.unwrap();
    let now = env.ctl.registry().links["p1"].clone();
    assert_eq!(
        (now.driver.as_str(), now.mode),
        ("pkg:s7-wasm", wyrm_admin::Mode::Embedded)
    );
    assert_eq!(now.grants, was.grants);
    let refused = format!("{root}/c1/error");
    eventually("the component is refused the connection", 40, || async {
        let v = last_val(&c, &refused).await?;
        matches!(&v, Value::Str(s) if s.contains("net list")).then_some(())
    })
    .await;
    let dialled = plc.lock().unwrap().connections;
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(plc.lock().unwrap().connections, dialled);
    let net = format!("127.0.0.1:{}", addr.port());
    let params = map(&[("params", map(&[("net", net.as_str().into())]))]);
    call(node.clone(), "update", params).await;
    reads(2, "the component reads the PLC").await;

    let e = refusal_of_the_new_router(&c, &node, "use_package", to("s7", false)).await;
    assert!(e.contains("no net list"), "{e}");
    let r = invoke_rebuilt(&env, &node, "use_package", to("s7", true)).await;
    r.unwrap();
    let back = env.ctl.registry().links["p1"].clone();
    assert_eq!(
        (back.driver.as_str(), back.mode),
        ("pkg:s7", wyrm_admin::Mode::Process)
    );
    let params: Value = wyrm_core::codec::from_slice(&back.params).unwrap();
    assert_eq!(params, map(&[]));
    reads(3, "the process reads the PLC again").await;
    env.stop().await;
}

/// Two tests with one directory fail with both their names, and a test may take its own again.
#[test]
fn a_directory_belongs_to_one_test() {
    let as_test = |test: &str| {
        let t = std::thread::Builder::new().name(test.into());
        t.spawn(|| temp_dir("one-owner")).unwrap().join()
    };
    let first = as_test("one").unwrap();
    assert_eq!(as_test("one").unwrap(), first);
    let refused = as_test("two").unwrap_err();
    let said = refused.downcast_ref::<String>().unwrap();
    assert!(said.contains("of the test one: two needs"), "{said}");
}

/// ADR 0086, step 5: the same for a driver over TCP, with Modbus. The address that a person
/// entered goes with the link, and the component dials that one alone; a slave of the link stays
/// in the tree and says that it needs the process package.
#[tokio::test(flavor = "multi_thread")]
async fn a_modbus_link_goes_from_process_to_component_and_back() {
    use wyrm_link_modbus::sim;
    let Some(component) = component_with("wyrm-link-modbus", &["--no-default-features"]) else {
        eprintln!("SKIP a_modbus_link_goes_from_process: no wasm32-unknown-unknown target");
        return;
    };
    let map = |kv: &[(&str, Value)]| {
        let own = |(k, v): &(&str, Value)| ((*k).to_owned(), v.clone());
        Value::Map(kv.iter().map(own).collect())
    };
    let (addr, device, _task) = sim::spawn("127.0.0.1:0").await.unwrap();
    let env = Env::start("usemodbus", "").await;
    let c = env.client().await.with_timeout(Duration::from_secs(60));
    // who installs the component reads where an address is a grant, and that it opens a port
    let wasm = |serial: Option<u32>| {
        let caps = wyrm_link_sdk::package::Capabilities {
            serial,
            ..Default::default()
        };
        let world = "wyrm:driver@0.1.0";
        echo_app_zip_of_world("modbus-wasm", "1.0.0", &component, caps, world)
    };
    let (ok, msg) = install_zip(&c, "other", wasm(None)).await;
    assert!(!ok && msg.contains("serial"), "{msg}");
    let host = "host of ip_connection (tcp to the port in port, default 502)";
    // the slave has the mark too: the form of each kind lists the ports of the host
    let port = "each connection may open the serial port that a person enters in serial_port of \
                serial_connection, serial_port of serial_slave";
    let (ok, msg) = install_zip_with(&c, "other", wasm(Some(1)), false).await;
    assert!(!ok && msg.contains(host) && msg.contains(port), "{msg}");
    let (ok, msg) = install_zip(&c, "other", wasm(Some(1))).await;
    assert!(ok, "{msg}");
    assert!(msg.contains(host) && msg.contains(port), "{msg}");
    let other = format!("wy/{SITE}/sys/links/other");
    c.invoke_one(&other, "remove", map(&[])).await.unwrap();

    let zip = driver_package_with("modbus", "1.0.0", "Modbus as a process", "modbus", None);
    // a new process link rebuilds the router, and an answer on its way then is lost
    let watch = BrokerWatch::new(&env).await;
    let (ok, msg) = install_zip(&c, "m1", zip).await;
    assert!(ok, "{msg}");
    watch.rebuilt("the rebuild after the install of m1").await;
    let root = format!("wy/{SITE}/downstream/m1");
    let call = |path: String, action: &'static str, args: Value| {
        let c = &c;
        async move {
            eventually(action, 30, || {
                let (args, path) = (args.clone(), path.clone());
                async move {
                    let r = c.invoke_one(&path, action, args).await;
                    r.inspect_err(|e| eprintln!("{path} {action}: {e}")).ok()
                }
            })
            .await
        }
    };
    let conn = map(&[
        ("name", "c1".into()),
        ("host", "127.0.0.1".into()),
        ("port", Value::UInt(addr.port().into())),
        ("timeout_ms", Value::UInt(500)),
    ]);
    call(root.clone(), "add_ip_connection", conn).await;
    let dev = map(&[("name", "d1".into()), ("ping", "none".into())]);
    call(format!("{root}/c1"), "add_device", dev).await;
    let point = map(&[
        ("name", "n".into()),
        ("table", "holding".into()),
        ("addr", Value::UInt(10)),
        ("dtype", "u16".into()),
        ("poll_s", Value::Float(0.05)),
    ]);
    call(format!("{root}/c1/d1"), "add_point", point).await;
    let listen = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let slave_port = listen.local_addr().unwrap().port();
    drop(listen);
    let slave = map(&[
        ("name", "s1".into()),
        ("listen_port", Value::UInt(slave_port.into())),
    ]);
    call(root.clone(), "add_ip_slave", slave).await;
    let key = format!("{root}/c1/d1/n");
    let reads = |n: u16, what: &'static str| {
        device.lock().unwrap().holding[10] = n;
        let (c, key) = (&c, key.clone());
        async move {
            eventually(what, 40, || async {
                let v = last_val(c, &key).await?.as_f64()?;
                (v == f64::from(n)).then_some(())
            })
            .await
        }
    };
    let says = |leaf: &'static str, part: &'static str| {
        let (c, key) = (&c, format!("{root}/{leaf}/error"));
        async move {
            eventually(part, 40, || async {
                let v = last_val(c, &key).await?;
                matches!(&v, Value::Str(s) if s.contains(part)).then_some(())
            })
            .await
        }
    };
    reads(1, "the process reads the device").await;
    let listens = || std::net::TcpStream::connect(("127.0.0.1", slave_port)).is_ok();
    eventually("the slave of the process listens", 40, || async {
        listens().then_some(())
    })
    .await;
    let was = env.ctl.registry().links["m1"].clone();
    let node = format!("wy/{SITE}/sys/links/m1");
    let to = |p: &str, accept: bool| map(&[("package", p.into()), ("accept", Value::Bool(accept))]);
    // the move names the address that the component gets, and the client may still be on its way
    // to the new router, which answers `busy` until all of the broker is up
    let e = eventually("the new router answers", 40, || async {
        let r = c.invoke_one(&node, "use_package", to("modbus-wasm", false));
        let e = r.await.unwrap_err();
        use wyrm_core::Status::{Busy, Disconnected, Timeout};
        let not_yet = [Timeout, Disconnected, Busy].into_iter().any(|s| e.is(s));
        (!not_yet).then_some(e)
    })
    .await;
    let e = e.to_string();
    assert!(e.contains(host) && e.contains(port), "{e}");
    let r = invoke_rebuilt(&env, &node, "use_package", to("modbus-wasm", true)).await;
    r.unwrap();
    let now = env.ctl.registry().links["m1"].clone();
    assert_eq!(
        (now.driver.as_str(), now.mode),
        ("pkg:modbus-wasm", wyrm_admin::Mode::Embedded)
    );
    assert_eq!(now.grants, was.grants);
    // The typed address is loopback, so the component is refused until `net` lets it. The slave
    // is kept and says where it runs.
    says("c1", "net list").await;
    says("s1", "process package modbus").await;
    assert!(!listens(), "no slave listens in the component");
    let before = device.lock().unwrap().connections;
    let net = format!("127.0.0.1:{}", addr.port());
    let params = map(&[("params", map(&[("net", net.as_str().into())]))]);
    call(node.clone(), "update", params).await;
    reads(2, "the component reads the device").await;
    assert!(device.lock().unwrap().connections > before);

    let e = refusal_of_the_new_router(&c, &node, "use_package", to("modbus", false)).await;
    assert!(e.contains("asks for") || e.contains("no net list"), "{e}");
    let r = invoke_rebuilt(&env, &node, "use_package", to("modbus", true)).await;
    r.unwrap();
    let back = env.ctl.registry().links["m1"].clone();
    assert_eq!(
        (back.driver.as_str(), back.mode),
        ("pkg:modbus", wyrm_admin::Mode::Process)
    );
    assert_eq!(back.grants, was.grants);
    // nothing of the component is left in its params
    let params: Value = wyrm_core::codec::from_slice(&back.params).unwrap();
    assert_eq!(params, map(&[]));
    reads(3, "the process reads the device again").await;
    eventually("the slave of the process listens again", 40, || async {
        listens().then_some(())
    })
    .await;
    env.stop().await;
}

/// ADR 0086: an update that changes nothing but the default of an address asks.
#[tokio::test(flavor = "multi_thread")]
async fn an_update_with_other_default_addresses_asks() {
    let built = |args: &[&str]| component_with(DRIVER_FIXTURE, args);
    let (Some(old), Some(new)) = (built(&[]), built(&["--features", "moved"])) else {
        eprintln!("SKIP an_update_with_other_default_addresses: no wasm32-unknown-unknown target");
        return;
    };
    let env = Env::start("defaults", "").await;
    let c = env.client().await.with_timeout(Duration::from_secs(60));
    let zip = |version: &str, component: &[u8]| {
        let caps = wyrm_link_sdk::package::Capabilities::default();
        echo_app_zip_of_world("fwdef", version, component, caps, "wyrm:driver@0.1.0")
    };
    let (ok, installed) = install_zip(&c, "f1", zip("1.0.0", &old)).await;
    assert!(ok, "{installed}");
    let (ok, msg) = install_zip_with(&c, "f1", zip("1.1.0", &new), false).await;
    assert!(!ok, "{msg}");
    assert!(msg.contains("spare is 192.0.2.8 at first"), "{msg}");
    assert_eq!(env.ctl.registry().packages["fwdef"].version, "1.0.0");
    assert!(
        installed.contains("spare is 192.0.2.7 at first"),
        "{installed}"
    );
    // the same component again asks for nothing
    let (ok, msg) = install_zip_with(&c, "f1", zip("1.0.1", &old), false).await;
    assert!(ok, "{msg}");
    env.stop().await;
}

/// ADR 0086: a rollback to a version that takes a param for an address, which the present one does
/// not, asks: a text may be there that nobody entered as an address.
#[tokio::test(flavor = "multi_thread")]
async fn a_rollback_to_other_addresses_asks() {
    let built = |feature: &str| component_with(DRIVER_FIXTURE, &["--features", feature]);
    let (Some(old), Some(new)) = (built("later"), built("moved")) else {
        eprintln!("SKIP a_rollback_to_other_addresses_asks: no wasm32-unknown-unknown target");
        return;
    };
    let env = Env::start("backmarks", "").await;
    let c = env.client().await.with_timeout(Duration::from_secs(60));
    let zip = |version: &str, component: &[u8]| {
        let caps = wyrm_link_sdk::package::Capabilities::default();
        echo_app_zip_of_world("fwback", version, component, caps, "wyrm:driver@0.1.0")
    };
    let (ok, msg) = install_zip(&c, "f1", zip("1.0.0", &old)).await;
    assert!(ok, "{msg}");
    let (ok, msg) = install_zip(&c, "f1", zip("1.1.0", &new)).await;
    assert!(ok, "{msg}");
    eventually("the update ended well", 60, || async {
        let p = env.ctl.registry().packages["fwback"].clone();
        (p.last_update?.result.name() == "ok").then_some(())
    })
    .await;
    let node = format!("wy/{SITE}/sys/packages/fwback");
    let back = |accept: bool| {
        let args = Value::Map([("accept".to_owned(), Value::Bool(accept))].into());
        let (c, node) = (&c, &node);
        // busy until the check of the update has let the package go
        eventually("rollback", 40, move || {
            let args = args.clone();
            async move {
                match c.invoke_one(node, "rollback", args).await {
                    Err(e) if e.is(wyrm_core::Status::Busy) => None,
                    r => Some(format!("{:?}", r.unwrap())),
                }
            }
        })
    };
    let said = back(false).await;
    assert!(
        said.contains("third") && said.contains("accept: true"),
        "{said}"
    );
    assert_eq!(env.ctl.registry().packages["fwback"].version, "1.1.0");
    let said = back(true).await;
    assert_eq!(
        env.ctl.registry().packages["fwback"].version,
        "1.0.0",
        "{said}"
    );
    env.stop().await;
}
