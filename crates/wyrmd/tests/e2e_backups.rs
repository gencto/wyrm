//! End-to-end tests: backups.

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
use std::time::Duration;
use wyrm_client::WyrmClient;
use wyrm_core::Value;
use wyrmd::Config;

/// ADR 0048 §3: a backup made while the broker writes holds every section
/// as of one moment, its secrets sealed, and is read back in parts.
#[tokio::test(flavor = "multi_thread")]
async fn backup_while_writing() {
    let dir = temp_dir("backup-live");
    // the host allows secrets to leave in a backup sealed with a passphrase
    let extra = format!("{MOCK} backups: {{ export_secrets: true }},");
    let env = Env::start_in(&dir, &extra).await;
    let c = env.client().await;
    let storage = format!("wy/{SITE}/storage");
    c.invoke_one(&storage, "add_node", args_map(&[("name", "plant".into())]))
        .await
        .unwrap();
    for i in 0..20u64 {
        let publish = args_map(&[
            ("path", format!("plant/v{i}").into()),
            ("value", Value::UInt(i)),
        ]);
        c.invoke_one(&storage, "publish", publish).await.unwrap();
    }
    // a writer that goes on while the backup is made
    let writer = {
        let c = env.client().await;
        let storage = storage.clone();
        tokio::spawn(async move {
            let mut n = 100u64;
            loop {
                let publish = args_map(&[("path", "plant/live".into()), ("value", Value::UInt(n))]);
                if c.invoke_one(&storage, "publish", publish).await.is_err() {
                    return;
                }
                n += 1;
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
    };
    eventually("the writer writes", 10, || async {
        last_val(&c, &format!("{storage}/plant/live")).await
    })
    .await;
    let backups = format!("wy/{SITE}/sys/backups");

    // refusals before any job: an unknown section, keys without a passphrase,
    // a short passphrase, an unknown link
    for (what, args) in [
        ("section", args_map(&[("sections", names(&["nope"]))])),
        ("keys", args_map(&[("sections", names(&["keys"]))])),
        (
            "short",
            args_map(&[
                ("sections", names(&["keys"])),
                ("passphrase", "short".into()),
            ]),
        ),
        (
            "link",
            args_map(&[
                ("sections", names(&["links"])),
                ("links", names(&["nolink"])),
            ]),
        ),
    ] {
        let e = c.invoke_one(&backups, "create", args).await.unwrap_err();
        assert!(e.is(wyrm_core::Status::InvalidParameter), "{what}: {e}");
    }
    assert!(env.ctl.backups().list().is_empty());

    // Review of PR 72, item 9: a check and a restore of a backup are long
    // actions from their first step: a broker that closes for a rebuild
    // refuses them (`busy`, try again), and one that runs them is waited for.
    env.ctl.quiesce(Duration::ZERO).await;
    for (action, args) in [
        ("restore_check", args_map(&[("upload", "none".into())])),
        (
            "restore_apply",
            args_map(&[
                ("upload", "none".into()),
                ("mode", "add".into()),
                ("sections", names(&["links"])),
            ]),
        ),
    ] {
        let e = c.invoke_one(&backups, action, args).await.unwrap_err();
        assert!(e.is(wyrm_core::Status::Busy), "{action}: {e}");
    }
    env.ctl.reopen();
    let e = c
        .invoke_one(
            &backups,
            "restore_check",
            args_map(&[("upload", "none".into())]),
        )
        .await
        .unwrap_err();
    assert!(e.is(wyrm_core::Status::NotFound), "{e}");

    let est = c
        .invoke_one(
            &backups,
            "estimate",
            args_map(&[("sections", names(&["keys", "storage", "history", "links"]))]),
        )
        .await
        .unwrap();
    let Some(Value::Map(est)) = est else {
        panic!("estimate: {est:?}")
    };
    let Some(Value::Map(by)) = est.get("sections") else {
        panic!("estimate sections")
    };
    assert!(by.contains_key("control") && by.contains_key("keys") && by.contains_key("links"));

    let sections = [
        "keys",
        "dataflows",
        "storage",
        "history",
        "links",
        "packages",
    ];
    let id = backup_id(
        c.invoke_one(
            &backups,
            "create",
            args_map(&[
                ("sections", names(&sections)),
                ("passphrase", BACKUP_PASS.into()),
            ]),
        )
        .await
        .unwrap(),
    );
    let job = backup_done(&env, &id).await;
    writer.abort();
    assert_eq!(job.progress, 100);
    assert_eq!(job.kind.name(), "full");
    assert!(
        job.sections
            .contains(&wyrm_admin::backup::SectionName::Control),
        "always made"
    );
    assert!(job.expires > job.created + 6 * 86_400);

    // The tree shows it. A job's values are published one after another
    // (`status` first, `size` last), so `done` alone does not say that the
    // others are there yet: wait for all three.
    let node = format!("{backups}/{id}");
    eventually("the finished job in the tree", 10, || async {
        let shown = [
            ("status", Value::from("done")),
            ("sha256", Value::from(job.sha256.clone())),
            ("size", Value::UInt(job.size)),
        ];
        for (name, want) in shown {
            if last_val(&c, &format!("{node}/{name}")).await != Some(want) {
                return None;
            }
        }
        Some(())
    })
    .await;

    // read back in small parts: the same bytes as the file, its SHA-256
    let bytes = download_backup(&c, &id, 4096).await;
    assert_eq!(bytes.len() as u64, job.size);
    assert_eq!(wyrm_core::hex::sha256_hex(&bytes), job.sha256);
    let too_long = args_map(&[
        ("offset", Value::UInt(0)),
        ("length", Value::UInt((16 << 20) + 1)),
    ]);
    assert!(c
        .invoke_one(&node, "download_part", too_long)
        .await
        .is_err());

    // the file: every section, checked; secrets sealed, opened by the passphrase
    let mut r =
        wyrm_admin::backup::Reader::new(std::io::Cursor::new(bytes.clone()), 1 << 30).unwrap();
    r.verify(|_, _| {}).unwrap();
    let m = r.manifest().clone();
    assert_eq!(m.site, SITE);
    assert_eq!(m.kind, wyrm_admin::backup::Kind::Broker);
    assert_eq!(m.sealed.how.name(), "passphrase");
    assert!(m.schemas.contains_key("registry") && m.schemas.contains_key("flows"));
    for s in [
        "control",
        "keys",
        "dataflows",
        "storage",
        "history",
        "links",
    ] {
        assert!(
            m.section(wyrm_admin::backup::SectionName::from_name(s).unwrap())
                .is_some(),
            "section {s}"
        );
    }
    assert!(m.section(wyrm_admin::backup::SectionName::Config).is_none());
    // the history store as it lies on disk, under `history/v2` (ADR 0053)
    let history = m.section(wyrm_admin::backup::SectionName::History).unwrap();
    let paths: Vec<&str> = history.files.iter().map(|f| f.path.as_str()).collect();
    assert!(paths.contains(&"history/v2/index.redb"), "{paths:?}");
    assert!(
        paths.iter().all(|p| p.starts_with("history/v2/")),
        "{paths:?}"
    );
    let keys = m.section(wyrm_admin::backup::SectionName::Keys).unwrap();
    assert!(keys.files.iter().all(|f| f.sealed));
    assert!(keys.files.iter().any(|f| f.path == "keys/pki/ca.key"));
    assert!(m.key(Some(b"another passphrase!"), None).is_err());
    let key = m.key(Some(BACKUP_PASS.as_bytes()), None).unwrap();
    let ca = r.read_plain("keys/pki/ca.key", Some(&key)).unwrap();
    assert_eq!(&*ca, &std::fs::read(dir.join("pki/ca.key")).unwrap());
    // nothing of the CA key or the passphrase is in the file in clear
    let needle = &ca[ca.len() / 2..ca.len() / 2 + 24];
    assert!(!bytes.windows(needle.len()).any(|w| w == needle));
    assert!(!bytes
        .windows(BACKUP_PASS.len())
        .any(|w| w == BACKUP_PASS.as_bytes()));

    // the registry WAL of the backup opens with the site's key at its LSN
    let out = temp_dir("backup-live-out");
    for f in &m
        .section(wyrm_admin::backup::SectionName::Control)
        .unwrap()
        .files
    {
        assert!(f.sealed, "{}", f.path);
        r.extract(&f.path, &out.join(&f.path), Some(&key)).unwrap();
    }
    let state_key = wyrm_admin::secret::load_or_create_key(&dir.join("state.key")).unwrap();
    let reg: wyrm_state::Store<wyrm_admin::registry::Registry> =
        wyrm_state::Store::open(out.join("control/state"), &state_key).unwrap();
    assert!(reg.state().links.contains_key("mock"));
    let lsn = m
        .section(wyrm_admin::backup::SectionName::Control)
        .unwrap()
        .info["state"]
        .as_u64()
        .unwrap();
    assert_eq!(reg.lsn(), lsn);

    // the storage tree at one revision: the 20 values, and `live` at one
    // value the writer gave it
    let tree = r.read("storage/tree.cbor").unwrap();
    let tree = wyrm_admin::control::replication::parse_changes(
        wyrm_core::codec::from_slice(&tree).unwrap(),
    )
    .unwrap();
    assert!(tree.full);
    assert_eq!(
        tree.put
            .iter()
            .filter(|(p, _)| p.starts_with("plant/v"))
            .count(),
        20
    );
    let live = tree.put.iter().find(|(p, _)| p == "plant/live").unwrap();
    assert!(matches!(live.1.value, Some(Value::UInt(n)) if n >= 100));

    // the link: its definition without a token hash, its secrets sealed
    let def: wyrm_admin::registry::LinkDef =
        minicbor::decode(&r.read("links/mock/link.cbor").unwrap()).unwrap();
    assert_eq!(def.driver, "mock");
    assert!(def.token_hash.is_empty());
    assert!(m
        .section(wyrm_admin::backup::SectionName::Links)
        .unwrap()
        .files
        .iter()
        .any(|f| f.path == "links/mock/secrets" && f.sealed));

    // the audit names the backup and the download, never the passphrase
    let audit = env.ctl.audit_tail(200);
    let created = audit
        .iter()
        .find(|r| r.op.name() == "backup_create")
        .unwrap();
    assert_eq!(created.key, id);
    assert!(created.detail.contains("sealed passphrase"));
    assert!(created.detail.contains("keys: true") && created.detail.contains("secrets: true"));
    assert!(audit
        .iter()
        .any(|r| r.op.name() == "backup_download" && r.key == id));
    assert!(audit.iter().all(|r| !r.detail.contains(BACKUP_PASS)));

    // without a passphrase: no secrets in it, links as their settings
    tokio::time::sleep(Duration::from_millis(1100)).await;
    let id2 = backup_id(
        c.invoke_one(
            &backups,
            "create",
            args_map(&[("sections", names(&["links", "storage"]))]),
        )
        .await
        .unwrap(),
    );
    let job2 = backup_done(&env, &id2).await;
    assert_ne!(id2, id);
    // without a passphrase: link secrets sealed for this site alone
    let m2 = wyrm_admin::backup::read_manifest(&dir.join("backups").join(&job2.file)).unwrap();
    assert_eq!(m2.sealed.how.name(), "broker");
    assert!(m2.section(wyrm_admin::backup::SectionName::Keys).is_none());
    assert!(m2
        .section(wyrm_admin::backup::SectionName::Links)
        .unwrap()
        .files
        .iter()
        .any(|f| f.path == "links/mock/secrets" && f.sealed));
    let created2 = env.ctl.audit_tail(200);
    let created2 = created2
        .iter()
        .find(|r| r.op.name() == "backup_create" && r.key == id2)
        .unwrap();
    assert!(created2.detail.contains("keys: false") && created2.detail.contains("secrets: false"));

    // kept across a restart, then removed
    drop(c);
    env.stop().await;
    // the host's switch is off again: keys and passphrases are refused,
    // everything else works
    let env = Env::start_in(&dir, MOCK).await;
    let c = env.client().await;
    for args in [
        args_map(&[
            ("sections", names(&["keys"])),
            ("passphrase", BACKUP_PASS.into()),
        ]),
        args_map(&[
            ("sections", names(&["links"])),
            ("passphrase", BACKUP_PASS.into()),
        ]),
    ] {
        let e = c.invoke_one(&backups, "create", args).await.unwrap_err();
        assert!(e.message.contains("export_secrets"), "{e}");
        // refused by rights, not by an argument (issue #195)
        assert!(e.is(wyrm_core::Status::PermissionDenied), "{e}");
    }
    let meta = c.meta(&backups).await.unwrap();
    assert_eq!(
        meta.attr.as_ref().and_then(|a| a.get("export_secrets")),
        Some(&Value::Bool(false)),
        "Studio reads why the checkboxes are off"
    );
    // the keys of this very broker (the same CA) do not come back either
    // while the host's switch is off: every restore of `keys` passes it
    {
        let upload = upload_backup(&c, &bytes, 1 << 20).await;
        let args = args_map(&[
            ("upload", upload.into()),
            ("passphrase", BACKUP_PASS.into()),
            ("sections", names(&["keys"])),
            ("mode", "replace".into()),
            ("replace_keys", Value::Bool(true)),
        ]);
        let e = c
            .invoke_one(&backups, "restore_apply", args)
            .await
            .unwrap_err();
        assert!(e.message.contains("export_secrets"), "{e}");
        assert!(e.is(wyrm_core::Status::PermissionDenied), "{e}");
        assert!(!dir.join("restore.pending").exists());
    }
    assert_eq!(env.ctl.backups().get(&id), Some(job.clone()));
    assert_eq!(download_backup(&c, &id, 16 << 20).await, bytes);
    c.invoke_one(&node, "remove", args_map(&[])).await.unwrap();
    assert!(env.ctl.backups().get(&id).is_none());
    assert!(!dir.join("backups").join(&job.file).exists());
    assert!(c.invoke_one(&node, "remove", args_map(&[])).await.is_err());
    env.stop().await;
}

/// ADR 0048 §3.5: a link backed up on one broker is installed on a second
/// broker under a new id with its settings, its sealed private data and
/// secrets, and its package; on its own broker it replaces the link after a
/// restore point.
#[tokio::test(flavor = "multi_thread")]
async fn link_backup_restores_on_a_second_broker() {
    let dir_a = temp_dir("linkbak-a");
    let a = Env::start_in(&dir_a, "backups: { export_secrets: true },").await;
    let ca = slow_client(&a).await;
    let links = format!("wy/{SITE}/sys/links");

    // a framework link with a runtime edit that holds a secret
    let install = args_map(&[
        ("id", "dev1".into()),
        ("driver", "mockdev".into()),
        ("mode", "embedded".into()),
        (
            "params",
            args_map(&[("connections", Value::Map(BTreeMap::new()))]),
        ),
    ]);
    ca.invoke_one(&links, "install", install).await.unwrap();
    let root = format!("wy/{SITE}/downstream/dev1");
    eventually("dev1 up", 15, || async { ca.meta(&root).await.ok() }).await;
    let conn = args_map(&[
        ("name", "c2".into()),
        ("need_token", Value::Bool(true)),
        ("token", "pw-123456".into()),
    ]);
    ca.invoke_one(&root, "add_connection", conn).await.unwrap();
    let connected = |c: WyrmClient, id: &'static str| async move {
        let status = format!("wy/{SITE}/downstream/{id}/c2/status");
        eventually("c2 connected", 20, || async {
            // `status` is an enum leaf; 2 = Connected
            let v = last_val(&c, &status).await;
            (v == Some(Value::UInt(2))).then_some(())
        })
        .await
    };
    connected(ca.clone(), "dev1").await;

    // refused: a package it does not run
    let link = format!("{links}/dev1");
    let e = ca
        .invoke_one(
            &link,
            "backup",
            args_map(&[("sections", names(&["package"]))]),
        )
        .await
        .unwrap_err();
    assert!(e.is(wyrm_core::Status::InvalidParameter), "{e}");
    // without a passphrase the private data is sealed for this site: the
    // file opens here, and a broker with other keys refuses it
    let site_only = backup_id(
        ca.invoke_one(&link, "backup", args_map(&[("sections", names(&["data"]))]))
            .await
            .unwrap(),
    );
    let site_job = backup_done(&a, &site_only).await;
    assert_eq!(site_job.sealed.map(|h| h.name()), Some("broker"));
    let site_bytes = download_backup(&ca, &site_only, 16 << 20).await;
    assert!(!site_bytes.windows(9).any(|w| w == b"pw-123456"));
    let id = backup_id(
        ca.invoke_one(
            &link,
            "backup",
            args_map(&[
                ("sections", names(&["data"])),
                ("passphrase", BACKUP_PASS.into()),
            ]),
        )
        .await
        .unwrap(),
    );
    let job = backup_done(&a, &id).await;
    assert_eq!((job.kind.name(), job.link.as_str()), ("link", "dev1"));
    assert!(job.file.ends_with(".wyrm-link"));
    assert_eq!(
        wyrm_admin::backup::section_names(&job.sections),
        "settings, data"
    );
    let bytes = download_backup(&ca, &id, 16 << 20).await;
    assert!(!bytes.windows(9).any(|w| w == b"pw-123456"));
    let m = wyrm_admin::backup::Reader::new(std::io::Cursor::new(bytes.clone()), 1 << 30)
        .unwrap()
        .manifest()
        .clone();
    assert_eq!(m.kind, wyrm_admin::backup::Kind::Link);
    assert_eq!(m.link.as_ref().unwrap().id, "dev1");
    assert!(m
        .section(wyrm_admin::backup::SectionName::Data)
        .unwrap()
        .files
        .iter()
        .all(|f| f.sealed));
    assert!(a
        .ctl
        .audit_tail(100)
        .iter()
        .any(|r| r.op.name() == "link_backup"
            && r.key == "dev1"
            && !r.detail.contains(BACKUP_PASS)));

    // the second broker: other keys, nothing of dev1
    let dir_b = temp_dir("linkbak-b");
    let b = Env::start_in(&dir_b, "").await;
    let cb = slow_client(&b).await;
    let upload = upload_backup(&cb, &bytes, 1000).await;
    let restore = |pass: &str, id: &str| {
        args_map(&[
            ("upload", upload.clone().into()),
            ("id", id.into()),
            ("passphrase", pass.into()),
            ("accept", Value::Bool(true)),
        ])
    };
    // the file sealed for site A's keys: nothing of it opens on B
    let foreign = args_map(&[
        ("file", Value::Bytes(site_bytes.clone())),
        ("id", "dev8".into()),
    ]);
    let (ok, msg) = install_outcome(
        cb.invoke_one(&links, "install_backup", foreign)
            .await
            .unwrap(),
    );
    assert!(!ok && msg.contains("another broker"), "{msg}");
    assert!(!b.ctl.registry().links.contains_key("dev8"));
    // B's host did not allow secrets out: a passphrase is refused there
    let e = cb
        .invoke_one(
            &format!("{links}/nolink"),
            "backup",
            args_map(&[("passphrase", BACKUP_PASS.into())]),
        )
        .await;
    assert!(e.is_err());
    // an id the broker keeps for itself is no id of a restored link
    let reserved = args_map(&[
        ("upload", upload.clone().into()),
        ("id", "scheduler".into()),
        ("passphrase", BACKUP_PASS.into()),
    ]);
    let (ok, msg) = install_outcome(
        cb.invoke_one(&links, "install_backup", reserved)
            .await
            .unwrap(),
    );
    assert!(!ok && msg.contains("reserved"), "{msg}");
    let (ok, msg) = install_outcome(
        cb.invoke_one(
            &links,
            "install_backup",
            restore("not the passphrase", "dev9"),
        )
        .await
        .unwrap(),
    );
    assert!(!ok && msg.contains("wrong passphrase"), "{msg}");
    assert!(!b.ctl.registry().links.contains_key("dev9"));
    let (ok, msg) = install_outcome(
        cb.invoke_one(&links, "install_backup", restore(BACKUP_PASS, "dev9"))
            .await
            .unwrap(),
    );
    assert!(ok, "{msg}");
    assert!(msg.contains("link dev9 installed"), "{msg}");
    // its connection is back and connects: the sealed tree opened with the
    // store key of the backup, the token came with it
    connected(cb.clone(), "dev9").await;
    let def = b.ctl.registry().links.get("dev9").cloned().unwrap();
    assert_eq!(def.driver, "mockdev");
    assert!(b
        .ctl
        .audit_tail(100)
        .iter()
        .any(|r| r.op.name() == "link_restore" && r.key == "dev9"));
    // the upload is used up
    let (ok, _) = install_outcome(
        cb.invoke_one(&links, "install_backup", restore(BACKUP_PASS, "dev10"))
            .await
            .unwrap(),
    );
    assert!(!ok);

    // on its own broker, under its own id: replaced in place, a restore
    // point of what it was is kept
    let conn = args_map(&[("name", "c3".into())]);
    ca.invoke_one(&root, "add_connection", conn).await.unwrap();
    eventually("c3 there", 10, || async {
        ca.meta(&format!("{root}/c3")).await.ok()
    })
    .await;
    let same = args_map(&[
        ("file", Value::Bytes(bytes.clone())),
        ("passphrase", BACKUP_PASS.into()),
        ("accept", Value::Bool(true)),
    ]);
    let (ok, msg) = install_outcome(ca.invoke_one(&links, "install_backup", same).await.unwrap());
    assert!(
        ok && msg.contains("link dev1 replaced") && msg.contains("restore point"),
        "{msg}"
    );
    connected(ca.clone(), "dev1").await;
    eventually("c3 gone: the state of the backup", 10, || async {
        ca.meta(&format!("{root}/c3")).await.is_err().then_some(())
    })
    .await;
    // one restore point, as a package update takes them: listed in the tree
    // (`at`, `version`, `size`) and pruned with them
    let points = wyrm_admin::restore_point::list(&dir_a.join("restore"), "dev1");
    assert_eq!(points.len(), 1);
    let point = dir_a
        .join("restore/dev1")
        .join(format!("{}.wyrm-link", points[0].id));
    assert_eq!(points[0].size, std::fs::metadata(&point).unwrap().len());
    assert!(!points[0].keys_known, "a restore has no health check");
    let rows = eventually("the restore point in the tree", 10, || async {
        match last_val(&ca, &format!("{links}/dev1/restore_points")).await {
            Some(Value::Array(rows)) if !rows.is_empty() => Some(rows),
            _ => None,
        }
    })
    .await;
    let Value::Map(row) = &rows[0] else {
        panic!("a row: {rows:?}")
    };
    assert_eq!(row.get("at"), Some(&Value::UInt(points[0].at)));
    assert_eq!(row.get("size"), Some(&Value::UInt(points[0].size)));
    assert_eq!(row.get("version"), Some(&Value::from("")), "a built-in");
    assert!(a
        .ctl
        .audit_tail(100)
        .iter()
        .any(|r| r.op.name() == "restore_point" && r.key == "dev1"));
    // the restore point is sealed for this broker: it opens here without a
    // passphrase and holds c3; the other broker cannot open it
    let pm = wyrm_admin::backup::read_manifest(&point).unwrap();
    assert_eq!(pm.sealed.how.name(), "broker");
    assert!(
        pm.section(wyrm_admin::backup::SectionName::Data).is_some()
            && pm
                .section(wyrm_admin::backup::SectionName::Package)
                .is_none()
    );
    let secrets_b = wyrm_admin::secret::load_or_create_key(&dir_b.join("secrets.key")).unwrap();
    assert!(pm.key(None, Some(&secrets_b)).is_err());
    let secrets_a = wyrm_admin::secret::load_or_create_key(&dir_a.join("secrets.key")).unwrap();
    pm.key(None, Some(&secrets_a)).unwrap();

    // a package link: the backup carries the package to a broker without it
    let (ok, msg) = install_zip(&ca, "m1", mock_package("1.0.0")).await;
    assert!(ok, "{msg}");
    let ca = eventually("a back after the rebuild", 20, || async {
        let c = client_now(&a).await?;
        c.meta(&format!("wy/{SITE}/downstream/m1")).await.ok()?;
        Some(c)
    })
    .await;
    let id = backup_id(
        ca.invoke_one(
            &format!("{links}/m1"),
            "backup",
            args_map(&[("sections", names(&["package"]))]),
        )
        .await
        .unwrap(),
    );
    let job = backup_done(&a, &id).await;
    let pkg = download_backup(&ca, &id, 16 << 20).await;
    assert_eq!(job.sealed.map(|h| h.name()), Some("none"));
    assert!(!b.ctl.registry().packages.contains_key("mockpkg"));
    // the package's manifest edited in the file (an entry outside the
    // package): the install validator refuses it, nothing is registered
    {
        use std::io::{Read, Write};
        let mut zin = zip::ZipArchive::new(std::io::Cursor::new(pkg.clone())).unwrap();
        let mut entries = Vec::new();
        for i in 0..zin.len() {
            let mut f = zin.by_index(i).unwrap();
            let mut data = Vec::new();
            f.read_to_end(&mut data).unwrap();
            entries.push((f.name().unwrap().into_owned(), data));
        }
        let evil = br#"{"name":"mockpkg","version":"1.0.0","description":"x","wyrm_link":1,"kind":"process","entries":{"any":"../../../../bin/sh"}}"#
            .to_vec();
        let mut m: wyrm_admin::backup::Manifest = serde_json::from_slice(&entries[0].1).unwrap();
        for s in &mut m.sections {
            for f in &mut s.files {
                if f.path == "package/files/wyrm-link.json" {
                    f.size = evil.len() as u64;
                    f.sha256 = hex::encode(<sha2::Sha256 as sha2::Digest>::digest(&evil));
                }
            }
        }
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let opt = zip::write::SimpleFileOptions::default();
        w.start_file("manifest.json", opt).unwrap();
        w.write_all(&serde_json::to_vec(&m).unwrap()).unwrap();
        for (name, data) in entries.iter().skip(1) {
            w.start_file(name.as_str(), opt).unwrap();
            let data = if name == "package/files/wyrm-link.json" {
                &evil
            } else {
                data
            };
            w.write_all(data).unwrap();
        }
        let forged = w.finish().unwrap().into_inner();
        let args = args_map(&[("file", Value::Bytes(forged)), ("id", "m3".into())]);
        let (ok, msg) =
            install_outcome(cb.invoke_one(&links, "install_backup", args).await.unwrap());
        assert!(!ok && msg.contains("the package of the backup"), "{msg}");
        assert!(!b.ctl.registry().packages.contains_key("mockpkg"));
        assert!(!b.ctl.registry().links.contains_key("m3"));
    }
    let from_file = args_map(&[
        ("file", Value::Bytes(pkg)),
        ("id", "m2".into()),
        ("accept", Value::Bool(true)),
    ]);
    let (ok, msg) = install_outcome(
        cb.invoke_one(&links, "install_backup", from_file)
            .await
            .unwrap(),
    );
    assert!(ok, "{msg}");
    assert!(
        msg.contains("package mockpkg 1.0.0 installed from the backup"),
        "{msg}"
    );
    let pdef = b.ctl.registry().packages.get("mockpkg").cloned().unwrap();
    assert_eq!(pdef.version, "1.0.0");
    // its record is the install validator's: built from the files (their
    // SHA-256 as a package again), never read from the backup
    assert!(pdef.source.starts_with("backup m1@"), "{}", pdef.source);
    let files = wyrm_admin::packages::repack(&dir_a.join("packages/mockpkg/1.0.0")).unwrap();
    assert_eq!(pdef.sha256, wyrm_core::hex::sha256_hex(&files));
    eventually("m2 runs on the second broker", 30, || async {
        let c = client_now(&b).await?;
        c.meta(&format!("wy/{SITE}/downstream/m2")).await.ok()
    })
    .await;

    a.stop().await;
    b.stop().await;
}

/// ADR 0048 §3.6: a backup made while the broker writes is restored into a
/// fresh `data_dir`: `add` live (storage nodes and links that are not
/// there), then `replace` with the site's keys, applied at the next start
/// before any store opens.
#[tokio::test(flavor = "multi_thread")]
async fn backup_restores_into_a_fresh_data_dir() {
    let secrets_on = "backups: { export_secrets: true },";
    let dir_a = temp_dir("restore-a");
    let a = Env::start_in(&dir_a, &format!("{MOCK} {secrets_on}")).await;
    let ca = a.client().await;
    let storage = format!("wy/{SITE}/storage");
    ca.invoke_one(&storage, "add_node", args_map(&[("name", "plant".into())]))
        .await
        .unwrap();
    for i in 0..5u64 {
        let publish = args_map(&[
            ("path", format!("plant/v{i}").into()),
            ("value", Value::UInt(i)),
        ]);
        ca.invoke_one(&storage, "publish", publish).await.unwrap();
    }
    // a link with an earlier revision of its params
    let links = format!("wy/{SITE}/sys/links");
    let connections = |all: &[(&str, Value)]| args_map(&[("connections", args_map(all))]);
    let install = args_map(&[
        ("id", "dev1".into()),
        ("driver", "mockdev".into()),
        ("mode", "embedded".into()),
        ("params", connections(&[])),
    ]);
    ca.invoke_one(&links, "install", install).await.unwrap();
    let dev1 = format!("{links}/dev1");
    let edit = args_map(&[("params", connections(&[("c1", args_map(&[]))]))]);
    ca.invoke_one(&dev1, "update", edit).await.unwrap();
    assert_eq!(a.ctl.registry().history["dev1"].len(), 1);
    let backups = format!("wy/{SITE}/sys/backups");
    let id = backup_id(
        ca.invoke_one(
            &backups,
            "create",
            args_map(&[
                (
                    "sections",
                    names(&["keys", "dataflows", "storage", "history", "links"]),
                ),
                ("passphrase", BACKUP_PASS.into()),
            ]),
        )
        .await
        .unwrap(),
    );
    backup_done(&a, &id).await;
    let bytes = download_backup(&ca, &id, 16 << 20).await;
    let ca_pem = std::fs::read(dir_a.join("pki/ca.pem")).unwrap();
    drop(ca);
    a.stop().await;

    // a fresh broker of the same site name: other keys, nothing in it
    let dir_b = temp_dir("restore-b");
    let b = Env::start_in(&dir_b, secrets_on).await;
    let cb = slow_client(&b).await;
    assert_ne!(std::fs::read(dir_b.join("pki/ca.pem")).unwrap(), ca_pem);
    let upload = upload_backup(&cb, &bytes, 64 << 10).await;
    let with = |extra: &[(&str, Value)]| {
        let mut v = vec![
            ("upload", Value::from(upload.clone())),
            ("passphrase", Value::from(BACKUP_PASS)),
        ];
        v.extend(extra.iter().cloned());
        args_map(&v)
    };
    let wrong = args_map(&[
        ("upload", upload.clone().into()),
        ("passphrase", "not the passphrase".into()),
    ]);
    assert!(cb
        .invoke_one(&backups, "restore_check", wrong)
        .await
        .is_err());
    let Some(Value::Map(check)) = cb
        .invoke_one(&backups, "restore_check", with(&[]))
        .await
        .unwrap()
    else {
        panic!("restore_check: a map");
    };
    assert_eq!(check.get("same_site"), Some(&Value::Bool(true)));
    assert_eq!(check.get("keys"), Some(&Value::from("other")));
    assert_eq!(check.get("control_opens_here"), Some(&Value::Bool(false)));
    assert_eq!(check.get("problems"), Some(&Value::Array(Vec::new())));
    let Some(Value::Map(links)) = check.get("links") else {
        panic!("links")
    };
    assert_eq!(links.get("mock"), Some(&Value::from("new")));

    // add: live, nothing replaced, no restart
    let Some(Value::Map(added)) = cb
        .invoke_one(
            &backups,
            "restore_apply",
            with(&[
                ("sections", names(&["storage", "links"])),
                ("mode", "add".into()),
                // the stored connections of its links come back unlisted
                ("accept", Value::Bool(true)),
            ]),
        )
        .await
        .unwrap()
    else {
        panic!("restore_apply add: a map");
    };
    assert_eq!(added.get("restart"), Some(&Value::Bool(false)), "{added:?}");
    assert!(b.ctl.registry().links.contains_key("mock"), "{added:?}");
    let v3 = format!("{storage}/plant/v3");
    let v = eventually("an added storage value", 20, || async {
        let c = client_now(&b).await?;
        last_val(&c, &v3).await
    })
    .await;
    assert_eq!(v, Value::UInt(3));
    // a second add changes nothing: everything exists (the storage add
    // rebuilt the router: a call is tried again on a new session)
    let again = with(&[("sections", names(&["links"])), ("mode", "add".into())]);
    let Some(Value::Map(again)) = invoke_retry(&b, &backups, "restore_apply", again).await else {
        panic!("restore_apply add: a map");
    };
    assert_eq!(again.get("done"), Some(&Value::Array(Vec::new())));

    let cb = slow_client(&b).await;
    // replace: refused without replace_keys, and for a section it has not
    // (`busy` while the router of the add is still being rebuilt)
    let sections = names(&["control", "keys", "storage", "links", "history"]);
    let e = eventually("a refusal, not busy", 40, || async {
        let args = with(&[("sections", sections.clone()), ("mode", "replace".into())]);
        let e = cb
            .invoke_one(&backups, "restore_apply", args)
            .await
            .unwrap_err();
        (!e.is(wyrm_core::Status::Busy)).then_some(e)
    })
    .await;
    assert!(e.message.contains("replace_keys"), "{e}");
    let e = cb
        .invoke_one(
            &backups,
            "restore_apply",
            with(&[
                ("sections", names(&["control"])),
                ("mode", "replace".into()),
            ]),
        )
        .await
        .unwrap_err();
    assert!(e.message.contains("keys"), "{e}");
    assert!(!dir_b.join("restore.pending").exists());

    let Some(Value::Map(done)) = cb
        .invoke_one(
            &backups,
            "restore_apply",
            with(&[
                ("sections", sections),
                ("mode", "replace".into()),
                ("accept", Value::Bool(true)),
                ("replace_keys", Value::Bool(true)),
            ]),
        )
        .await
        .unwrap()
    else {
        panic!("restore_apply replace: a map");
    };
    assert_eq!(done.get("restart"), Some(&Value::Bool(true)));
    // what it replaced is backed up first; then the broker stops by itself
    assert!(b
        .ctl
        .backups()
        .list()
        .iter()
        .any(|j| j.kind.name() == "pre-restore" && j.status.name() == "done"));
    drop(cb);
    eventually("the broker stops for the restore", 30, || async {
        b.task.is_finished().then_some(())
    })
    .await;
    assert!(dir_b.join("restore.pending/plan.json").is_file());
    b.stop().await;

    // the next start applies it before any store opens
    let b = Env::start_in(&dir_b, &format!("{MOCK} {secrets_on}")).await;
    assert!(!dir_b.join("restore.pending").exists());
    assert_eq!(std::fs::read(dir_b.join("pki/ca.pem")).unwrap(), ca_pem);
    assert_eq!(
        std::fs::read(dir_b.join("state.key")).unwrap(),
        std::fs::read(dir_a.join("state.key")).unwrap()
    );
    assert!(b.ctl.registry().links.contains_key("mock"));
    // `dev1` comes with the params it had, and with no earlier ones
    assert_eq!(b.ctl.registry().links["dev1"].rev, 2);
    assert!(b.ctl.registry().history.is_empty());
    let audit = b.ctl.audit_tail(50);
    assert!(
        audit.iter().any(|r| r.op.name() == "restore_applied"),
        "{audit:?}"
    );
    let cb = slow_client(&b).await;
    for i in 0..5u64 {
        let key = format!("{storage}/plant/v{i}");
        let v = eventually("a restored storage value", 20, || async {
            last_val(&cb, &key).await
        })
        .await;
        assert_eq!(v, Value::UInt(i));
    }
    let back = args_map(&[("rev", Value::UInt(1))]);
    let e = cb.invoke_one(&dev1, "rollback", back).await.unwrap_err();
    assert!(e.message.contains("dev1 rev 1"), "{e}");
    // the link of the backup runs again
    eventually("mock is up", 20, || async {
        cb.meta(&format!("wy/{SITE}/downstream/mock")).await.ok()
    })
    .await;
    b.stop().await;
}

/// ADR 0028 (amended 2026-11-15): uploads in parts through the user gateway,
/// as Studio and the Rust client (`wyrm-gateway-client`: `wyrm-agent`, the
/// MCP connector) send them. A part is larger than a WebSocket frame (64 KiB),
/// so it goes by `POST /api/invoke`, which takes only actions with an `editor:
/// file` parameter: a backup made here is read back through the gateway in
/// parts, sent to `restore_begin`/`restore_part` and checked; a file goes to
/// a file store by `upload_begin`/`upload_part`/`upload_commit`. The parts go
/// by the Rust client's `invoke`, a large text argument comes back as the
/// gateway's refusal.
#[tokio::test(flavor = "multi_thread")]
async fn uploads_in_parts_through_the_gateway() {
    let port = free_port();
    let dir = temp_dir("gw-parts");
    let store = temp_dir("gw-parts-store");
    std::fs::create_dir_all(&store).unwrap();
    let store = store.canonicalize().unwrap();
    let password = format!("gw-parts-{:x}", std::process::id());
    let env_lock = GATEWAY_ENV.lock().await;
    std::env::set_var(wyrmd::GATEWAY_ADMIN_PASSWORD_ENV, &password);
    let env = Env::start_in(
        &dir,
        &format!(
            r#"links: {{
                files: {{ driver: "localfs", params: {{ allowed_roots: "{root}",
                          connections: {{ c1: {{ root: "{root}" }} }} }} }} }},
            gateway: {{ listen: "127.0.0.1:{port}", admin_user: "root" }},"#,
            root = store.display()
        ),
    )
    .await;
    drop(env_lock);
    // the gateway listens
    env.gateway.clone().expect("gateway").local_addr().await;
    let gw =
        wyrm_gateway_client::Gateway::login(&format!("http://127.0.0.1:{port}"), "root", &password)
            .await
            .expect("login");
    let conn = gw.connect().await.expect("socket");

    // a backup larger than the broker's part size (4 MiB), as the owner's
    // 5.8 MB one: text that does not compress to nothing
    let c = slow_client(&env).await;
    let storage = format!("wy/{SITE}/storage");
    let mut seed = wyrm_core::hex::sha256(b"gw-parts").to_vec();
    for i in 0..320u64 {
        let mut text = String::with_capacity(30_000);
        while text.len() < 30_000 {
            seed = wyrm_core::hex::sha256(&seed).to_vec();
            text.push_str(&hex::encode(&seed));
        }
        let publish = args_map(&[("path", format!("v{i}").into()), ("value", text.into())]);
        // past the storage link's rate limit: a moment later
        loop {
            match c.invoke_one(&storage, "publish", publish.clone()).await {
                Err(e) if e.is(wyrm_core::Status::RateLimited) => {
                    tokio::time::sleep(Duration::from_millis(200)).await
                }
                r => break r.map(drop).unwrap(),
            }
        }
    }
    let backups = format!("wy/{SITE}/sys/backups");
    let id = backup_id(
        conn.invoke(
            &backups,
            "create",
            args_map(&[("sections", names(&["storage"]))]),
        )
        .await
        .unwrap(),
    );
    backup_done(&env, &id).await;
    // read back through the gateway: parts larger than a frame go out
    let node = format!("{backups}/{id}");
    let mut file = Vec::new();
    loop {
        let args = args_map(&[
            ("offset", Value::UInt(file.len() as u64)),
            ("length", Value::UInt(1 << 20)),
        ]);
        let Some(Value::Map(m)) = conn.invoke(&node, "download_part", args).await.unwrap() else {
            panic!("download_part: a map");
        };
        let Some(Value::Bytes(data)) = m.get("data") else {
            panic!("download_part: data");
        };
        file.extend_from_slice(data);
        if m.get("eof") == Some(&Value::Bool(true)) {
            break;
        }
    }

    // the restore of it, in the broker's own part size, as Studio sends it
    let begin = args_map(&[("size", Value::UInt(file.len() as u64))]);
    let Some(Value::Map(m)) = conn.invoke(&backups, "restore_begin", begin).await.unwrap() else {
        panic!("restore_begin: a map");
    };
    let Some(Value::Str(upload)) = m.get("upload").cloned() else {
        panic!("restore_begin: upload");
    };
    let part = match m.get("part_size") {
        Some(Value::UInt(n)) => *n as usize,
        other => panic!("restore_begin: part_size {other:?}"),
    };
    assert!(part > 64 << 10, "a part is larger than a frame: {part}");
    let full = file.len() > part + (200 << 10);
    assert!(full, "{} bytes: a full part of {part} is sent", file.len());
    // one part of 200 KiB first, then the rest in the broker's part size
    let first = 200 << 10;
    let mut offset = 0usize;
    for chunk in std::iter::once(&file[..first]).chain(file[first..].chunks(part)) {
        let args = args_map(&[
            ("upload", upload.clone().into()),
            ("offset", Value::UInt(offset as u64)),
            ("data", Value::Bytes(chunk.to_vec())),
        ]);
        conn.invoke(&backups, "restore_part", args)
            .await
            .unwrap_or_else(|e| panic!("restore_part at {offset}: {e}"));
        offset += chunk.len();
    }
    let check = args_map(&[("upload", upload.clone().into())]);
    let Some(Value::Map(check)) = conn.invoke(&backups, "restore_check", check).await.unwrap()
    else {
        panic!("restore_check: a map");
    };
    assert_eq!(
        check.get("same_site"),
        Some(&Value::Bool(true)),
        "{check:?}"
    );
    assert_eq!(
        check.get("problems"),
        Some(&Value::Array(Vec::new())),
        "{check:?}"
    );

    // a file store: parts are at least 64 KiB, always over a frame
    let folder = format!("wy/{SITE}/downstream/files/c1/files");
    eventually("the store's folder is in the tree", 30, || async {
        c.meta(&folder).await.ok()
    })
    .await;
    let mut data = Vec::new();
    while data.len() < 300 << 10 {
        seed = wyrm_core::hex::sha256(&seed).to_vec();
        data.extend_from_slice(&seed);
    }
    let begin = args_map(&[
        ("name", "big.bin".into()),
        ("size", Value::UInt(data.len() as u64)),
        ("part_size", Value::UInt(128 << 10)),
    ]);
    let Some(Value::Map(m)) = conn.invoke(&folder, "upload_begin", begin).await.unwrap() else {
        panic!("upload_begin: a map");
    };
    let Some(Value::Str(upload)) = m.get("upload").cloned() else {
        panic!("upload_begin: upload");
    };
    let connection = format!("wy/{SITE}/downstream/files/c1");
    for (i, chunk) in data.chunks(128 << 10).enumerate() {
        let args = args_map(&[
            ("upload", upload.clone().into()),
            ("index", Value::UInt(i as u64)),
            ("data", Value::Bytes(chunk.to_vec())),
        ]);
        conn.invoke(&connection, "upload_part", args)
            .await
            .unwrap_or_else(|e| panic!("upload_part {i}: {e}"));
    }
    conn.invoke(
        &connection,
        "upload_commit",
        args_map(&[("upload", upload.into())]),
    )
    .await
    .unwrap();
    let got = eventually("the file is in the store", 30, || async {
        std::fs::read(store.join("big.bin"))
            .ok()
            .filter(|b| b.len() == data.len())
    })
    .await;
    assert!(got == data, "the stored file is the one sent");

    // a text argument over a frame (a storage value) has no file route: the
    // gateway's refusal, with what to do, reaches the Rust client
    let big = args_map(&[
        ("path", "big".into()),
        ("value", "x".repeat(100 << 10).into()),
    ]);
    let e = conn.invoke(&storage, "publish", big).await.unwrap_err();
    assert!(
        matches!(&e, wyrm_gateway_client::Error::Refused { http: Some(400), message, .. }
            if message.contains("takes no file") && message.contains("editor: file")),
        "{e:?}"
    );
    assert!(!conn.is_closed(), "the socket outlives the refusal");
    env.stop().await;
}

/// ADR 0048 §3.4: `send` writes a kept backup into a file store through a
/// file-store link the host named in `backups.send_links`, in parts, with
/// the broker's backup sender key, into the folder the host named and
/// nowhere else. A link the host did not name, a path that climbs out of
/// the folder, a name that exists and a backup that holds the keys are
/// refused.
#[tokio::test(flavor = "multi_thread")]
async fn backup_is_sent_through_a_file_store_link() {
    let dir = temp_dir("backup-send");
    let store = temp_dir("backup-send-store");
    std::fs::create_dir_all(store.join("backups/2026")).unwrap();
    std::fs::create_dir_all(store.join("private")).unwrap();
    std::fs::write(store.join("private/report.txt"), b"not a backup").unwrap();
    let store = store.canonicalize().unwrap();
    let links = format!(
        r#"links: {{
            files: {{ driver: "localfs", params: {{ allowed_roots: "{root}",
                      connections: {{ c1: {{ root: "{root}" }} }} }} }},
            other: {{ driver: "localfs", params: {{ allowed_roots: "{root}",
                      connections: {{ c1: {{ root: "{root}" }} }} }} }},
            mock: {{ driver: "mock", params: {{ points: 8, rate_hz: 20, depth: 1, fanout: 2 }} }} }},"#,
        root = store.display()
    );
    // a link id alone: the folder `backups` of its connections
    let extra = format!(r#"{links} backups: {{ send_links: ["files"], export_secrets: true }},"#);
    let env = Env::start_in(&dir, &extra).await;
    let c = slow_client(&env).await;
    let backups = format!("wy/{SITE}/sys/backups");
    let folder = format!("wy/{SITE}/downstream/files/c1/files/backups");
    eventually("the store's folder is in the tree", 30, || async {
        c.meta(&folder).await.ok()
    })
    .await;
    let meta = c.meta(&backups).await.unwrap();
    assert_eq!(
        meta.attr.as_ref().and_then(|a| a.get("send_links")),
        Some(&Value::Array(vec![args_map(&[
            ("link", "files".into()),
            ("folder", "backups".into())
        ])])),
        "Studio reads which links to offer, and where the files go"
    );
    let storage = format!("wy/{SITE}/storage");
    // text that does not compress to nothing: the file is sent in several parts
    let mut seed = wyrm_core::hex::sha256(b"backup-send").to_vec();
    for i in 0..60u64 {
        let mut text = String::with_capacity(30_000);
        while text.len() < 30_000 {
            seed = wyrm_core::hex::sha256(&seed).to_vec();
            text.push_str(&hex::encode(&seed));
        }
        let publish = args_map(&[("path", format!("v{i}").into()), ("value", text.into())]);
        c.invoke_one(&storage, "publish", publish).await.unwrap();
    }
    let id = backup_id(
        c.invoke_one(
            &backups,
            "create",
            args_map(&[("sections", names(&["storage", "links"]))]),
        )
        .await
        .unwrap(),
    );
    let job = backup_done(&env, &id).await;
    let node = format!("{backups}/{id}");
    let send = |link: &str, conn: &str, path: Option<&str>| {
        let mut a = vec![
            ("link", Value::from(link)),
            ("connection", Value::from(conn)),
        ];
        a.extend(path.map(|p| ("path", Value::from(p))));
        args_map(&a)
    };

    // refused: a link the host did not name (it has the same store)
    let e = c
        .invoke_one(&node, "send", send("other", "c1", None))
        .await
        .unwrap_err();
    assert!(e.is(wyrm_core::Status::InvalidParameter), "{e}");
    assert!(e.message.contains("backups.send_links"), "{e}");
    // refused by the broker: a path that climbs out of the host's folder,
    // an absolute one, a connection that is a path
    for path in [
        "../private/report.txt",
        "2026/../../private/report.txt",
        "/private/report.txt",
        "..",
    ] {
        let e = c
            .invoke_one(&node, "send", send("files", "c1", Some(path)))
            .await
            .expect_err(path);
        assert!(e.is(wyrm_core::Status::InvalidParameter), "{path}: {e}");
        assert!(e.message.contains("path"), "{path}: {e}");
    }
    let e = c
        .invoke_one(&node, "send", send("files", "c1/files/private", None))
        .await
        .unwrap_err();
    assert!(e.message.contains("connection"), "{e}");
    // the link itself refuses a folder it does not have: nothing is sent
    let e = c
        .invoke_one(&node, "send", send("files", "c1", Some("nofolder/x")))
        .await
        .unwrap_err();
    assert!(e.message.contains("did not take the file"), "{e}");
    assert_eq!(
        std::fs::read(store.join("private/report.txt")).unwrap(),
        b"not a backup"
    );
    assert_eq!(std::fs::read_dir(store.join("private")).unwrap().count(), 1);

    let Some(Value::Map(sent)) = c
        .invoke_one(&node, "send", send("files", "c1", None))
        .await
        .unwrap()
    else {
        panic!("send: a map");
    };
    let to = format!("files/c1/files/backups/{}", job.file);
    assert_eq!(sent.get("to"), Some(&Value::from(to.clone())));
    assert!(
        matches!(sent.get("parts"), Some(Value::UInt(n)) if *n >= 2),
        "{sent:?}"
    );
    let done = eventually("the backup is sent", 60, || async {
        let j = env.ctl.backups().get(&id)?;
        assert_ne!(
            j.send_status.map(|s| s.name()),
            Some("failed"),
            "{}",
            j.send_error
        );
        (j.send_status.map(|s| s.name()) == Some("done")).then_some(j)
    })
    .await;
    assert_eq!(
        (done.send_progress, done.sent_to.as_str()),
        (100, to.as_str())
    );
    // the file in the store is the backup, byte for byte
    let stored = std::fs::read(store.join("backups").join(&job.file)).unwrap();
    assert_eq!(stored.len() as u64, job.size);
    assert_eq!(wyrm_core::hex::sha256_hex(&stored), job.sha256);
    assert_eq!(stored, download_backup(&c, &id, 16 << 20).await);
    // the tree shows it
    let shown = eventually("send_status in the tree", 10, || async {
        last_val(&c, &format!("{node}/send_status"))
            .await
            .filter(|v| *v == Value::from("done"))
    })
    .await;
    assert_eq!(shown, Value::from("done"));
    assert_eq!(
        last_val(&c, &format!("{node}/sent_to")).await,
        Some(Value::from(to.clone()))
    );
    // audited by the admin (start and end) and by the link, under the
    // sender's subject
    let audit = env.ctl.audit_tail(300);
    let sends: Vec<_> = audit
        .iter()
        .filter(|r| r.op.name() == "backup_send" && r.key == id)
        .collect();
    // who, the backup, the link, the path, the size, the SHA-256
    assert!(
        sends.iter().any(|r| r.sub == "svc:wyr"
            && r.detail.contains("started")
            && r.detail.contains("link files")
            && r.detail
                .contains(&format!("path c1/files/backups/{}", job.file))
            && r.detail.contains(&format!("{} bytes", job.size))
            && r.detail.contains(&job.sha256)),
        "{sends:?}"
    );
    assert!(
        sends
            .iter()
            .any(|r| r.sub == "svc:wyr" && r.detail.starts_with("sent;")),
        "{sends:?}"
    );
    eventually("the link's audit names the sender", 10, || async {
        let audit = env.ctl.audit_tail(1000);
        audit
            .iter()
            .any(|r| {
                r.sub == "claimed:broker:backup"
                    && r.key == format!("wy/{SITE}/downstream/files/c1/~act/upload_commit")
            })
            .then_some(())
    })
    .await;
    // an existing target is never replaced: the same name again, and a
    // file of the folder under another name
    let e = c
        .invoke_one(&node, "send", send("files", "c1", None))
        .await
        .unwrap_err();
    assert!(e.message.contains("exists"), "{e}");
    std::fs::write(store.join("backups/2026/kept.bin"), b"kept").unwrap();
    c.invoke_one(
        &format!("wy/{SITE}/downstream/files/c1/files/backups/2026"),
        "refresh",
        args_map(&[]),
    )
    .await
    .unwrap();
    let e = eventually("the link sees the file", 20, || async {
        c.invoke_one(&node, "send", send("files", "c1", Some("2026/kept.bin")))
            .await
            .err()
            .filter(|e| e.message.contains("exists"))
    })
    .await;
    assert!(e.is(wyrm_core::Status::InvalidParameter), "{e}");
    assert_eq!(
        std::fs::read(store.join("backups/2026/kept.bin")).unwrap(),
        b"kept"
    );
    // a sub-folder of the host's folder takes it under another name
    c.invoke_one(
        &node,
        "send",
        send("files", "c1", Some("2026/copy.wyrm-backup")),
    )
    .await
    .unwrap();
    eventually("the second copy is sent", 60, || async {
        let j = env.ctl.backups().get(&id)?;
        assert_ne!(
            j.send_status.map(|s| s.name()),
            Some("failed"),
            "{}",
            j.send_error
        );
        (j.send_status.map(|s| s.name()) == Some("done")
            && j.sent_to.ends_with("2026/copy.wyrm-backup"))
        .then_some(())
    })
    .await;
    assert_eq!(
        std::fs::read(store.join("backups/2026/copy.wyrm-backup")).unwrap(),
        stored
    );

    // a backup that holds the keys is never sent
    tokio::time::sleep(Duration::from_millis(1100)).await;
    let with_keys = backup_id(
        c.invoke_one(
            &backups,
            "create",
            args_map(&[
                ("sections", names(&["keys"])),
                ("passphrase", BACKUP_PASS.into()),
            ]),
        )
        .await
        .unwrap(),
    );
    backup_done(&env, &with_keys).await;
    let e = c
        .invoke_one(
            &format!("{backups}/{with_keys}"),
            "send",
            send("files", "c1", None),
        )
        .await
        .unwrap_err();
    assert!(e.is(wyrm_core::Status::InvalidParameter), "{e}");
    assert!(e.message.contains("keys"), "{e}");
    // the folder holds the one backup and the sub-folder, nothing else
    assert_eq!(std::fs::read_dir(store.join("backups")).unwrap().count(), 2);
    env.stop().await;
}

/// ADR 0048 §3.5 for a process link: its backup holds the private data the
/// process wrote and the package it runs; installed under a new id on the
/// same broker, the copy comes up with the runtime edit of the first.
#[tokio::test(flavor = "multi_thread")]
async fn link_backup_of_a_process_link() {
    let dir = temp_dir("linkbak-proc");
    let env = Env::start_in(&dir, "").await;
    upd_setup(&env).await;
    let links = format!("wy/{SITE}/sys/links");
    let id = backup_id(
        invoke_retry(
            &env,
            &format!("{links}/u1"),
            "backup",
            args_map(&[("sections", names(&["data", "package"]))]),
        )
        .await,
    );
    let job = backup_done(&env, &id).await;
    assert_eq!((job.kind.name(), job.link.as_str()), ("link", "u1"));
    assert_eq!(
        wyrm_admin::backup::section_names(&job.sections),
        "settings, data, package"
    );
    // no passphrase: sealed for this site
    assert_eq!(job.sealed.map(|h| h.name()), Some("broker"));
    let m = wyrm_admin::backup::read_manifest(&dir.join("backups").join(&job.file)).unwrap();
    let link = m.link.as_ref().unwrap();
    assert_eq!(
        (link.id.as_str(), link.mode.name(), link.package.as_str()),
        ("u1", "process", "updpkg")
    );
    assert_eq!(link.version, "1.0.0");
    // what the process wrote in its private directory, sealed
    let data = m.section(wyrm_admin::backup::SectionName::Data).unwrap();
    assert!(data
        .files
        .iter()
        .any(|f| f.path == "data/files/framework.tree" && f.sealed));
    assert!(m
        .section(wyrm_admin::backup::SectionName::Package)
        .unwrap()
        .files
        .iter()
        .any(|f| f.path == "package/files/bin/run"));

    // a second link from it: same package, the data of the first
    let c = slow_client(&env).await;
    let bytes = download_backup(&c, &id, 16 << 20).await;
    let args = args_map(&[
        ("file", Value::Bytes(bytes)),
        ("id", "u2".into()),
        ("accept", Value::Bool(true)),
    ]);
    let (ok, msg) = install_outcome(invoke_retry(&env, &links, "install_backup", args).await);
    assert!(ok && msg.contains("link u2 installed"), "{msg}");
    let reg = env.ctl.registry();
    assert_eq!(reg.links["u2"].driver, reg.links["u1"].driver);
    assert_eq!(reg.links["u2"].mode, reg.links["u1"].mode);
    drop(reg);
    let c2 = format!("wy/{SITE}/downstream/u2/c2/status");
    eventually(
        "u2 has the connection u1 was given at runtime",
        60,
        || async {
            let c = client_now(&env).await?;
            c.meta(&c2).await.ok()
        },
    )
    .await;
    upd_c2(&env, "u1 still runs").await;
    env.stop().await;
}

/// Review of PR 72, item 6: a staged restore whose stores do not open does
/// not keep the broker from starting. The start that applied it puts the
/// state before it back and ends; the next one runs on that state and
/// audits the failure.
#[tokio::test(flavor = "multi_thread")]
async fn a_restore_that_does_not_open_is_undone() {
    let dir = temp_dir("restore-undone");
    let env = Env::start_in(&dir, MOCK).await;
    env.stop().await;
    let files = |d: &std::path::Path| -> BTreeMap<String, Vec<u8>> {
        std::fs::read_dir(d)
            .unwrap()
            .flatten()
            .filter(|e| e.path().is_file())
            .map(|e| {
                (
                    e.file_name().to_string_lossy().into_owned(),
                    std::fs::read(e.path()).unwrap(),
                )
            })
            .collect()
    };
    let state = files(&dir.join("history/v2"));
    assert!(state.contains_key("index.redb"));

    // a history index that is no database, staged as a restore of `history`
    let pending = dir.join("restore.pending");
    std::fs::create_dir_all(pending.join("data/history/v2/days")).unwrap();
    std::fs::write(
        pending.join("data/history/v2/index.redb"),
        vec![0xA5u8; 4096],
    )
    .unwrap();
    std::fs::write(
        pending.join("plan.json"),
        br#"{"by":"user:eve","backup":"e2e 2026-11-13T10:00:00Z","sections":["history"],"dirs":["history"]}"#,
    )
    .unwrap();

    let key = ed25519_dalek::SigningKey::from_bytes(&SEED);
    let text = format!(
        r#"{{ site: "{SITE}", data_dir: "{}",
             listen: ["tcp/127.0.0.1:{}", "tls/127.0.0.1:{}"],
             admin_keys: ["{}"], {MOCK} }}"#,
        dir.display(),
        free_port(),
        free_port(),
        hex::encode(key.verifying_key().to_bytes())
    );
    let cfg = Config::from_json5(&text).unwrap();
    let e = match open_daemon(cfg, env!("CARGO_BIN_EXE_wyrmd").into()) {
        Ok(_) => panic!("a history index of garbage opened"),
        Err(e) => e.to_string(),
    };
    assert!(
        e.contains("the restore was not applied") && e.contains("back in place"),
        "{e}"
    );
    // everything is as it was, and the folder is set aside with the reason
    assert_eq!(files(&dir.join("history/v2")), state);
    assert!(!pending.exists());
    assert!(dir.join("restore.failed/plan.json").is_file());
    assert!(!dir.join("restore.failed/data").exists());

    // the supervisor's next start: the broker runs on the state before
    let env = Env::start_in(&dir, MOCK).await;
    assert!(env.ctl.registry().links.contains_key("mock"));
    let audit = env.ctl.audit_tail(50);
    let failed: Vec<_> = audit
        .iter()
        .filter(|r| r.op.name() == "restore_failed")
        .collect();
    assert_eq!(failed.len(), 1, "{audit:?}");
    assert_eq!(failed[0].sub, "user:eve");
    assert!(
        failed[0].detail.contains("not applied"),
        "{}",
        failed[0].detail
    );
    assert!(!audit.iter().any(|r| r.op.name() == "restore_applied"));
    env.stop().await;
    // said once
    let env = Env::start_in(&dir, MOCK).await;
    let again = env.ctl.audit_tail(100);
    assert_eq!(
        again
            .iter()
            .filter(|r| r.op.name() == "restore_failed")
            .count(),
        1
    );
    env.stop().await;
}
