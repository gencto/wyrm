use std::collections::HashSet;
use std::sync::Arc;

/// Every text of this file's errors, byte for byte as before they had a
/// type: the `message` of an install result, `sys/upstream/<site>/status`
/// and the answers of `sys/upstream ▸ add` and Authorize.
#[test]
fn errors_read_as_before() {
    use super::{CaPemError, ComponentError, EnrollError, InstallError, ViaError};
    use std::error::Error as _;
    use x509_parser::error::{PEMError, X509Error};
    use x509_parser::nom::Err as Nom;
    let said = |e: &dyn std::error::Error, text: &str| assert_eq!(e.to_string(), text);
    let io = || std::io::Error::other("no");
    let file = || super::backups::FileError::new(std::path::Path::new("/d/x"), io());
    let refused = || super::LinkError::new(super::Status::Busy, "said");
    let s = |t: &str| t.to_owned();
    let pem = || Nom::Error(PEMError::MissingHeader);
    let x509 = || Nom::Error(X509Error::InvalidVersion);

    said(&super::RoleGrantsError(Box::new(io())), "no");
    assert!(super::RoleGrantsError(Box::new(io())).source().is_some());
    said(&ComponentError::Read(file()), "/d/x: no");
    said(&ComponentError::Store(io()), "no");

    said(&CaPemError::TooLarge, "CA certificate: larger than 16 KiB");
    said(
        &CaPemError::Pem(pem()),
        &format!("CA certificate: {}", pem()),
    );
    said(
        &CaPemError::NotOne,
        "CA certificate: expected exactly one PEM CERTIFICATE",
    );
    said(
        &CaPemError::Parse(x509()),
        &format!("CA certificate: {}", x509()),
    );
    said(
        &CaPemError::NotCa,
        "not a CA certificate (no CA basic constraint)",
    );

    use EnrollError as E;
    said(&E::NoKey, "no key for this upstream site: add it again");
    said(&E::Csr("bad key".into()), "bad key");
    said(&E::CaFile(io()), "no");
    said(&E::Config("bad json5".into()), "bad json5");
    said(
        &E::Open {
            enroll: s("tls/hq:7448"),
            source: "refused".into(),
        },
        "unreachable: tls/hq:7448: refused",
    );
    said(&E::NoAnswer, "no answer");
    said(
        &E::Call(wyrm_client::ClientError::new(
            super::Status::Timeout,
            "no reply",
        )),
        "unreachable: timeout: no reply",
    );
    said(&E::NoCertificate, "bad answer: no certificate");
    said(
        &E::CertPem(pem()),
        &format!("bad answer: certificate: {}", pem()),
    );
    said(
        &E::CertParse(x509()),
        &format!("bad answer: certificate: {}", x509()),
    );
    said(&E::CertFor(s("?")), "bad answer: certificate for ?");
    said(&E::CertKey, "bad answer: certificate for another key");
    said(&E::NoPort, "bad answer: no port");
    said(
        &E::BadAnswer(wyrm_core::decode::DecodeError::new(
            "status",
            wyrm_core::decode::Fault::Missing,
        )),
        "bad answer: status: required",
    );

    let seg = wyrm_core::keyspace::validate_segment("").unwrap_err();
    let seg_text = seg.to_string();
    said(&ViaError::Segment(seg), &format!("via: {seg_text}"));
    said(
        &ViaError::Taken(s("edge")),
        "via edge: this broker, a peer or already relayed",
    );

    use InstallError as I;
    said(
        &I::LinkId(crate::registry::LinkIdError::Reserved(s("admin"))),
        "link id \"admin\" is reserved",
    );
    said(
        &I::NoListener,
        "process links need a tls/ listener on the broker",
    );
    said(&I::Claimed(refused()), "said");
    said(
        &I::OtherDriver {
            link: s("l1"),
            driver: s("modbus"),
        },
        "link l1 exists and runs modbus",
    );
    said(
        &I::Asks {
            name: s("pkg"),
            version: s("1.0.0"),
            asks: vec![s("network a:1"), s("write on wy/{site}/downstream/x")],
        },
        "pkg 1.0.0 asks for: network a:1; write on wy/{site}/downstream/x. Nothing is \
             installed: read them, then install again with Accept Requested Rights",
    );
    said(
        &I::OtherContent {
            name: s("pkg"),
            version: s("1.0.0"),
        },
        "pkg 1.0.0 is installed with other content",
    );
    said(&I::Component(ComponentError::Store(io())), "no");
    said(
        &I::Update(super::updates::UpdateError::OnDisk {
            name: s("pkg"),
            version: s("2.0.0"),
        }),
        "pkg 2.0.0 is on disk with other content",
    );
    said(&I::Left(file()), "/d/x: no");
    said(
        &I::Registry(wyrm_state::StateError::Rejected(s("r"))),
        "operation rejected: r",
    );
    said(&I::Declare(refused()), "Busy: said");
    said(&I::Link(refused()), "Busy: said");
    said(&I::Grant(refused()), "Busy: said");
    said(&I::Restart(refused()), "Busy: said");
    said(&I::NoRepository, "no packages.repository");
    said(
        &I::RepoUnreachable(s("no route")),
        "repository unreachable: no route",
    );
    said(&I::RepoLoading, "the repository index is still loading");
    said(&I::NotInRepo(s("pkg")), "no package pkg in the repository");
    said(
        &I::NoBuild {
            package: s("pkg"),
            host: s("aarch64-linux"),
        },
        "pkg: no build for this host (aarch64-linux)",
    );
    said(&I::AssetUrl(s("url: no")), "url: no");
    said(
        &I::Fetch(crate::fetch::FetchError::Scheme),
        "url: https:// only",
    );
    said(
        &I::Sha {
            package: s("pkg"),
            got: s("ab"),
        },
        "pkg: sha256 ab does not match the index",
    );
    said(
        &I::NoUpdate(super::updates::NoUpdate::NoLink(s("pkg"))),
        "no link runs pkg: install one with Install Link ▸ from Repository",
    );
}

#[test]
fn a_ca_pem_and_relayed_sites_are_refused_by_variant() {
    use super::{check_ca_pem, CaPemError};
    assert!(matches!(
        check_ca_pem(&"x".repeat(super::MAX_CA_PEM + 1)),
        Err(CaPemError::TooLarge)
    ));
    assert!(matches!(check_ca_pem("no pem"), Err(CaPemError::Pem(_))));
    let key = "-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----\n";
    assert!(matches!(check_ca_pem(key), Err(CaPemError::NotOne)));
    let junk = "-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n";
    assert!(matches!(check_ca_pem(junk), Err(CaPemError::Parse(_))));
}

#[test]
fn the_repository_is_read_again_after_a_failure_and_every_hour() {
    let secs = |n| repository_retry(n).as_secs();
    assert_eq!(secs(0), 3600);
    assert_eq!([secs(1), secs(2), secs(3), secs(4)], [5, 10, 20, 40]);
    assert_eq!(secs(7), 300);
    assert_eq!(secs(u32::MAX), 300);
}

use super::{repository_retry, Control, ControlConfig, ALARM_LINK, DQL_LINK, SCHEDULER_LINK};
use crate::audit::AuditOp;
use wyrm_core::Perm;

struct NoDrivers;

impl super::EmbeddedHost for NoDrivers {
    fn drivers(&self) -> Vec<&'static str> {
        Vec::new()
    }
    fn validate(&self, _: &str, _: &wyrm_core::Value) -> Result<(), wyrm_link_sdk::LinkError> {
        Ok(())
    }
    fn start(
        &self,
        _: zenoh::Session,
        _: wyrm_link_sdk::LinkConfig,
        _: String,
        _: wyrm_core::Value,
    ) -> super::BoxFut<'static, Result<Box<dyn super::RunningLink>, wyrm_link_sdk::LinkError>> {
        Box::pin(async { Err(wyrm_link_sdk::LinkError::internal("no drivers")) })
    }
}

/// A control plane in a fresh directory; `prep` runs on it before it opens.
pub(super) fn control(
    name: &str,
    scheduler: bool,
    prep: impl FnOnce(&std::path::Path),
) -> Arc<Control> {
    control_with(name, scheduler, prep, Vec::new(), Vec::new())
}

fn control_with(
    name: &str,
    scheduler: bool,
    prep: impl FnOnce(&std::path::Path),
    link_keys: Vec<wyrm_link_sdk::LimitedKey>,
    control_keys: Vec<ed25519_dalek::VerifyingKey>,
) -> Arc<Control> {
    control_full(name, scheduler, prep, link_keys, control_keys, |_| {})
}

/// [`control`] whose configuration `tweak` changes before it opens.
pub(super) fn control_tweaked(name: &str, tweak: impl FnOnce(&mut ControlConfig)) -> Arc<Control> {
    control_full(name, false, |_| {}, Vec::new(), Vec::new(), tweak)
}

fn control_full(
    name: &str,
    scheduler: bool,
    prep: impl FnOnce(&std::path::Path),
    link_keys: Vec<wyrm_link_sdk::LimitedKey>,
    control_keys: Vec<ed25519_dalek::VerifyingKey>,
    tweak: impl FnOnce(&mut ControlConfig),
) -> Arc<Control> {
    let host = Arc::new(NoDrivers);
    control_on(name, scheduler, prep, link_keys, control_keys, tweak, host)
}

/// [`control`] with the embedded drivers of `host`.
pub(super) fn control_hosted(name: &str, host: Arc<dyn super::EmbeddedHost>) -> Arc<Control> {
    control_on(name, false, |_| {}, Vec::new(), Vec::new(), |_| {}, host)
}

/// [`control_hosted`], and what asks for a rebuild of its router.
pub(super) fn control_asking(
    name: &str,
    host: Arc<dyn super::EmbeddedHost>,
) -> (
    Arc<Control>,
    tokio::sync::mpsc::UnboundedReceiver<super::RebuildAsk>,
) {
    let tls = |c: &mut ControlConfig| c.link_endpoint = Some("tls/127.0.0.1:1".into());
    Control::open(
        config_on(name, false, |_| {}, Vec::new(), Vec::new(), tls),
        host,
    )
    .unwrap()
}

pub(super) fn control_on(
    name: &str,
    scheduler: bool,
    prep: impl FnOnce(&std::path::Path),
    link_keys: Vec<wyrm_link_sdk::LimitedKey>,
    control_keys: Vec<ed25519_dalek::VerifyingKey>,
    tweak: impl FnOnce(&mut ControlConfig),
    host: Arc<dyn super::EmbeddedHost>,
) -> Arc<Control> {
    let cfg = config_on(name, scheduler, prep, link_keys, control_keys, tweak);
    Control::open(cfg, host).unwrap().0
}

fn config_on(
    name: &str,
    scheduler: bool,
    prep: impl FnOnce(&std::path::Path),
    link_keys: Vec<wyrm_link_sdk::LimitedKey>,
    control_keys: Vec<ed25519_dalek::VerifyingKey>,
    tweak: impl FnOnce(&mut ControlConfig),
) -> ControlConfig {
    let dir = std::env::temp_dir().join(format!("wyrm-ctl-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    prep(&dir);
    let mut cfg = ControlConfig {
        site: "s".into(),
        data_dir: dir,
        admin_keys: Vec::new(),
        control_keys,
        link_keys,
        operators: Vec::new(),
        dev: false,
        link_endpoint: None,
        tls_names: Vec::new(),
        metrics_interval: std::time::Duration::from_secs(1),
        link_exe: std::path::PathBuf::from("wyrmd"),
        max_restarts: 0,
        link_limits: Default::default(),
        isolation: Default::default(),
        per_link_router_rules: false,
        anchor_dir: None,
        anchor_init: false,
        repository: None,
        missing_from: None,
        package_apps: Vec::new(),
        scheduler,
        dql: scheduler,
        alarm: scheduler,
        backups: Default::default(),
        keep_previous_days: 7,
        updates: Default::default(),
        seed_dir: None,
    };
    tweak(&mut cfg);
    cfg
}

fn scheduler_subject(k: &wyrm_link_sdk::LimitedKey) -> bool {
    k.subject == wyrm_link_sdk::Subject::Is("link:scheduler".into())
}

/// Review AI-3 (and the automated review of d8ce568): the API key's secret is never the
/// agent's signing key.
#[test]
fn agent_api_key_ref_is_not_the_signing_key() {
    use wyrm_core::Value;
    let p = |a: &str, k: &str| {
        Value::Map(std::collections::BTreeMap::from([
            ("api_key_ref".to_owned(), Value::from(a)),
            ("agent_key_ref".to_owned(), Value::from(k)),
        ]))
    };
    assert!(super::check_agent_refs(&p("anthropic_api_key", "agent_key")).is_ok());
    assert!(super::check_agent_refs(&p("agent_key", "agent_key")).is_err());
    assert!(super::check_agent_refs(&p("k", "k")).is_err());
    // re-audit of #125: never a raw seed the broker made for the link
    for seed in [".requester_key", ".store_key", "."] {
        assert!(
            super::check_agent_refs(&p(seed, "agent_key")).is_err(),
            "{seed}"
        );
    }
    assert!(super::check_agent_refs(&Value::Map(std::collections::BTreeMap::new())).is_ok());
    // a name the broker does not read is left; a known one of the wrong type is refused
    let mut m = std::collections::BTreeMap::from([("model".to_owned(), Value::from("m"))]);
    assert!(super::check_agent_refs(&Value::Map(m.clone())).is_ok());
    m.insert("api_key_ref".to_owned(), Value::UInt(1));
    let e = super::check_agent_refs(&Value::Map(m.clone())).unwrap_err();
    assert!(e.message.contains("api_key_ref"), "{}", e.message);
    // params that do not read drop the key under the default name too (fails closed)
    assert_eq!(
        super::agent_keys_to_drop(&p("k", "agent_key"), &Value::Map(m)),
        ["k", "anthropic_api_key"]
    );
    assert!(super::agent_keys_to_drop(&p("k", "a"), &p("k", "b")).is_empty());
}

/// The token check of `hello` is not run on the worker of its caller: on a runtime of
/// one thread another task goes on while a token is checked. And what changed during
/// the check counts: a link removed meanwhile is refused.
#[tokio::test(flavor = "current_thread")]
async fn a_token_check_keeps_no_worker() {
    use crate::registry::{LinkDef, Mode, Op, Origin};
    use std::sync::atomic::{AtomicU64, Ordering};
    let ctl = control("hello-hash", false, |_| {});
    let link = |id: &str, mode: Mode| {
        Op::Install(LinkDef {
            id: id.into(),
            driver: "mockdev".into(),
            mode,
            params: Vec::new(),
            token_hash: crate::secret::hash_token("the token").unwrap(),
            rev: 1,
            origin: Origin::Runtime,
            created: 1,
            display: None,
            granted: None,
            log_level: None,
            grants: Vec::new(),
            host: None,
        })
    };
    ctl.apply(link("ext", Mode::External)).unwrap();
    ctl.apply(link("emb", Mode::Embedded)).unwrap();

    let turns = Arc::new(AtomicU64::new(0));
    let other = tokio::spawn({
        let turns = turns.clone();
        async move {
            loop {
                turns.fetch_add(1, Ordering::Relaxed);
                tokio::task::yield_now().await;
            }
        }
    });
    let def = ctl.link_of_token("ext", b"the token").await;
    assert_eq!(def.map(|d| d.id).as_deref(), Some("ext"));
    assert!(
        turns.load(Ordering::Relaxed) > 0,
        "the check held the only worker"
    );
    other.abort();
    assert!(ctl.link_of_token("ext", b"another").await.is_none());
    assert!(ctl.link_of_token("none", b"the token").await.is_none());
    assert!(
        ctl.link_of_token("emb", b"the token").await.is_none(),
        "an embedded link says no hello"
    );

    let check = tokio::spawn({
        let ctl = ctl.clone();
        async move { ctl.link_of_token("ext", b"the token").await }
    });
    // one turn: the check is on the blocking pool now
    tokio::task::yield_now().await;
    ctl.apply(Op::Remove("ext".into())).unwrap();
    assert!(check.await.unwrap().is_none(), "removed during the check");
}

/// Review ADM-3: a link's audit records are rate limited per link, and text is cut.
#[test]
fn audit_records_of_a_link_are_bounded() {
    let mut l = super::AuditLimiter::default();
    let t = std::time::Instant::now();
    for _ in 0..super::AUDIT_BURST as usize {
        assert_eq!(l.take("a", t), Ok(0));
    }
    assert_eq!(l.take("a", t), Err(()));
    assert_eq!(l.take("a", t), Err(()));
    assert_eq!(l.take("b", t), Ok(0), "per link");
    // a second later: room again, and the record says how many were dropped
    let later = t + std::time::Duration::from_secs(1);
    assert_eq!(l.take("a", later), Ok(2));
    assert_eq!(l.take("a", later), Ok(0));
    // drops are reported on a timer too, once
    for _ in 0..super::AUDIT_BURST as usize {
        let _ = l.take("b", t);
    }
    assert_eq!(l.take("b", t), Err(()));
    assert_eq!(
        l.drain(),
        vec![("b".to_owned(), 2)],
        "one in the loop, one after"
    );
    assert!(l.drain().is_empty());
    assert_eq!(super::cut("é".repeat(200), 5), "éé…");
    assert_eq!(super::cut("short".into(), 256), "short");
}

/// Review D-1: the broker's certificates are issued again within 30 days of their end, once.
#[test]
fn due_certificates_are_renewed() {
    let ctl = control("certdue", false, |_| {});
    let pki_dir = ctl.cfg.data_dir.join("pki");
    assert_eq!(ctl.due_certificate(), None, "nothing issued yet");
    ctl.pki
        .issue_lasting("broker:s", &[], false, &pki_dir, "broker-client", 5)
        .unwrap();
    assert_eq!(ctl.due_certificate().as_deref(), Some("broker-client"));
    assert_eq!(ctl.due_certificate(), None, "renewed: not due again");
    let pem = std::fs::read_to_string(pki_dir.join("broker-client.pem")).unwrap();
    assert!(!crate::secret::cert_due(&pem));
}

/// ADR 0053, "The old format": the history of the old disk format
/// (`history/index.redb`, `history/days/`) stays while an update is on
/// trial (a rollback finds it as it left it) and while a rollback is asked;
/// the first start with the update confirmed deletes it, with a record
/// `history_format_reset`. The new store in `history/v2` is never touched.
#[test]
fn old_history_is_kept_during_a_trial_and_removed_after() {
    use crate::release::{UpdateFile, UpdateState};
    let file = |state| UpdateFile {
        from: "0.1.0".into(),
        to: "0.2.0".into(),
        state,
        ..Default::default()
    };
    let old = |d: &std::path::Path| {
        std::fs::create_dir_all(d.join("history/days")).unwrap();
        std::fs::write(d.join("history/index.redb"), b"old index").unwrap();
        std::fs::write(d.join("history/days/2026-11-13.redb"), b"old day").unwrap();
    };
    let present = |d: &std::path::Path| {
        (
            d.join("history/index.redb").exists(),
            d.join("history/days").exists(),
            d.join("history/v2/index.redb").is_file(),
        )
    };
    let reset = |ctl: &Control| {
        ctl.audit_tail(100)
            .iter()
            .filter(|r| r.op == AuditOp::HistoryFormatReset.into())
            .count()
    };
    let mut asked = file(UpdateState::Confirmed);
    asked.rollback = "user:root".into();
    for (name, f) in [("trial", file(UpdateState::Trial)), ("asked", asked)] {
        let ctl = control(&format!("history-old-{name}"), false, |d| {
            old(d);
            f.save(d).unwrap();
        });
        let d = ctl.cfg.data_dir.clone();
        assert_eq!(present(&d), (true, true, true), "{name}: both kept");
        assert_eq!(reset(&ctl), 0, "{name}");
    }
    let ctl = control("history-old-confirmed", false, |d| {
        old(d);
        file(UpdateState::Confirmed).save(d).unwrap();
    });
    let d = ctl.cfg.data_dir.clone();
    assert_eq!(present(&d), (false, false, true), "the old files went");
    assert_eq!(reset(&ctl), 1);
    // and with no update at all
    let ctl = control("history-old-none", false, old);
    assert_eq!(present(&ctl.cfg.data_dir), (false, false, true));
    assert_eq!(reset(&ctl), 1);
    // nothing of the old format: no record
    let ctl = control("history-old-absent", false, |_| {});
    assert_eq!(reset(&ctl), 0);
}

/// Audit of #152 (ADR 0048 §2.5): while `update.json` says trial, the audit journal
/// writes record by record, so a kill is followed by a previous version that opens the
/// store; from the start of the broker, and until the update is confirmed.
#[test]
fn the_audit_journal_follows_the_update_state() {
    use crate::release::{UpdateFile, UpdateState};
    let file = |state| UpdateFile {
        from: "0.1.0".into(),
        to: "0.2.0".into(),
        state,
        ..Default::default()
    };
    let ctl = control("audit-trial", false, |d| {
        file(UpdateState::Trial).save(d).unwrap();
    });
    assert!(ctl.audit.is_one_by_one(), "a start in a trial");
    ctl.record(
        "user:a",
        AuditOp::Event,
        "k",
        wyrm_core::Status::Ok,
        "in the trial",
    );
    file(UpdateState::Confirmed)
        .save(&ctl.cfg.data_dir)
        .unwrap();
    ctl.audit_follows_update();
    assert!(!ctl.audit.is_one_by_one(), "confirmed");
    file(UpdateState::Trial).save(&ctl.cfg.data_dir).unwrap();
    ctl.audit_follows_update();
    assert!(ctl.audit.is_one_by_one(), "the next update is staged");
    for state in [UpdateState::RolledBack, UpdateState::Failed] {
        // #153: until the version a rollback left current came up, the guard
        // may switch again, to the older version too
        file(state).save(&ctl.cfg.data_dir).unwrap();
        ctl.audit_follows_update();
        assert!(ctl.audit.is_one_by_one(), "{state:?}, not settled");
        UpdateFile {
            settled: true,
            ..file(state)
        }
        .save(&ctl.cfg.data_dir)
        .unwrap();
        ctl.audit_follows_update();
        assert!(!ctl.audit.is_one_by_one(), "{state:?}, settled");
    }
    // a rollback of a confirmed update is asked: the guard goes back at the
    // next start, so the previous version opens what is written from now on
    let mut asked = file(UpdateState::Confirmed);
    asked.rollback = "user:root".into();
    ctl.save_update(&asked).unwrap();
    assert!(ctl.audit.is_one_by_one(), "a rollback is asked");
    // done by the guard: the old version runs, and who asked stays in the file
    asked.state = UpdateState::RolledBack;
    ctl.save_update(&asked).unwrap();
    assert!(ctl.audit.is_one_by_one(), "rolled back, not settled yet");
    asked.settled = true;
    ctl.save_update(&asked).unwrap();
    assert!(!ctl.audit.is_one_by_one(), "rolled back and settled");
    asked.settled = false;
    // a start with a rollback asked (the stop did not come: a kill)
    asked.state = UpdateState::Confirmed;
    let again = control("audit-rollback-asked", false, |d| {
        asked.save(d).unwrap();
    });
    assert!(again.audit.is_one_by_one(), "a start with a rollback asked");
    let plain = control("audit-no-update", false, |_| {});
    assert!(!plain.audit.is_one_by_one(), "no update at all");
}

/// #153: `Control::shutdown` returns once every audit record still queued is
/// on disk (the journal's own close, drop and flush are tested in
/// `journal`).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn shutdown_writes_the_queued_audit_records() {
    let ctl = control("audit-shutdown", false, |_| {});
    let before = ctl.audit.lsn();
    ctl.audit.hold(true);
    for n in 0..5 {
        let rec = super::audit_record(
            "user:a",
            AuditOp::Event,
            "k",
            wyrm_core::Status::Ok,
            &n.to_string(),
        );
        ctl.audit.push_record(rec).await.unwrap();
    }
    let stop = tokio::spawn({
        let ctl = ctl.clone();
        async move { ctl.shutdown().await }
    });
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    assert!(!stop.is_finished(), "the shutdown waits for the queue");
    assert_eq!(ctl.audit.lsn(), before, "held");
    ctl.audit.hold(false);
    stop.await.unwrap();
    assert_eq!(ctl.audit.lsn(), before + 5, "written when it returned");
    ctl.audit.close();
    let d = ctl.cfg.data_dir.clone();
    let key = crate::secret::load_or_create_key(&d.join("state.key")).unwrap();
    let v = wyrm_state::verify(&d.join("audit"), &key, None).unwrap();
    assert_eq!(v.records, before + 5, "on disk");
}

/// #153: `update.json` changes under one lock, and the journal follows each
/// change in its order. A change that read the file before another was
/// written never writes it over: the housekeeping's count and a rollback
/// asked meanwhile both stay. Before, the housekeeping and the trial loop
/// loaded, changed and saved the file past the lock, and could drop a
/// `rollback` written between their read and their write.
#[test]
fn changes_of_update_json_do_not_overwrite_each_other() {
    use crate::release::{UpdateFile, UpdateState};
    let ctl = control("update-file-lock", false, |d| {
        UpdateFile {
            from: "0.1.0".into(),
            to: "0.2.0".into(),
            state: UpdateState::Confirmed,
            ..Default::default()
        }
        .save(d)
        .unwrap();
    });
    assert!(!ctl.audit.is_one_by_one(), "confirmed");
    let (inside_tx, inside_rx) = std::sync::mpsc::channel();
    let (go_tx, go_rx) = std::sync::mpsc::channel::<()>();
    let slow = std::thread::spawn({
        let ctl = ctl.clone();
        move || {
            ctl.change_update(|u| {
                inside_tx.send(()).unwrap();
                go_rx.recv().unwrap();
                u.expired_starts += 1;
                true
            })
        }
    });
    inside_rx.recv().unwrap();
    let asked = std::thread::spawn({
        let ctl = ctl.clone();
        move || {
            ctl.change_update(|u| {
                u.rollback = "user:root".into();
                true
            })
        }
    });
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(
        !asked.is_finished(),
        "the second change waits for the first"
    );
    go_tx.send(()).unwrap();
    assert!(slow.join().unwrap().unwrap().1.is_ok());
    assert!(asked.join().unwrap().unwrap().1.is_ok());
    let u = UpdateFile::load(&ctl.cfg.data_dir).unwrap();
    assert_eq!((u.expired_starts, u.rollback.as_str()), (1, "user:root"));
    assert!(
        ctl.audit.is_one_by_one(),
        "the journal follows the last change"
    );
    // no file: nothing to change
    std::fs::remove_file(ctl.cfg.data_dir.join(crate::release::STATE_FILE)).unwrap();
    assert!(ctl.change_update(|_| true).is_none());
}

/// Review 2026-11-16: the files of a removed peer (its CA, our certificate and key for
/// it) and of a removed link or package were removed with `let _ =`. One that stays is
/// now in the log and in the audit, named, with the operation it belongs to.
#[test]
fn files_left_after_a_removal_are_audited() {
    let ctl = control("leftover", false, |_| {});
    let d = &ctl.cfg.data_dir;
    std::fs::write(d.join("gone.pem"), b"x").unwrap();
    ctl.remove_left("user:a", AuditOp::PeerRemove, "up1", &d.join("gone.pem"));
    assert!(!d.join("gone.pem").exists());
    ctl.remove_left("user:a", AuditOp::PeerRemove, "up1", &d.join("absent.pem"));
    assert!(
        ctl.audit_tail(10)
            .iter()
            .all(|r| r.op != AuditOp::PeerRemove.into()),
        "removed or absent: nothing to report"
    );
    // a path below a file cannot be removed (ENOTDIR) for any user
    std::fs::write(d.join("a-file"), b"x").unwrap();
    ctl.remove_left(
        "user:a",
        AuditOp::PeerRemove,
        "up1",
        &d.join("a-file").join("key"),
    );
    let r = ctl.audit_tail(10).into_iter().last().unwrap();
    assert_eq!((r.op.name(), r.key.as_str()), ("peer_remove", "up1"));
    assert_eq!(r.status, wyrm_core::Status::InternalError.code());
    assert!(r.detail.contains("stays"), "{}", r.detail);
}

/// T5: links trust the embedded scheduler's key at `write`, only on this site's
/// `downstream`, only with the subject `link:scheduler`; no key when it is off.
#[test]
fn the_scheduler_key_is_pinned() {
    let ctl = control("schedkey", true, |_| {});
    ctl.prepare_scheduler();
    assert!(ctl.scheduler_runs());
    let k = ctl.scheduler_limited_key().expect("a key");
    assert_eq!(k.cap, Perm::Write);
    assert_eq!(k.scopes, vec!["wy/s/downstream".to_owned()]);
    assert_eq!(
        k.subject,
        wyrm_link_sdk::Subject::Is("link:scheduler".into())
    );
    assert_eq!(Some(k.key), ctl.requester_key_of(SCHEDULER_LINK));
    let off = control("schedoff", false, |_| {});
    off.prepare_scheduler();
    assert!(!off.scheduler_runs());
    assert!(off.scheduler_limited_key().is_none());
    assert!(!off.link_trust().1.iter().any(scheduler_subject));
}

/// ADR 0025: the embedded DQL link's key as the scheduler's: `write`, this site's
/// `downstream`, subject `link:dql`; the link itself does not trust it.
#[test]
fn the_dql_key_is_pinned_and_not_trusted_by_itself() {
    let ctl = control("dql-key", true, |_| {});
    ctl.prepare_dql();
    assert!(ctl.dql_runs());
    let k = ctl.dql_limited_key().expect("a key");
    assert_eq!(k.cap, wyrm_core::Perm::Write);
    assert_eq!(k.scopes, vec!["wy/s/downstream".to_owned()]);
    assert_eq!(k.subject, wyrm_link_sdk::Subject::Is("link:dql".into()));
    let dql =
        |k: &wyrm_link_sdk::LimitedKey| k.subject == wyrm_link_sdk::Subject::Is("link:dql".into());
    let own = ctl.embedded_link_config(DQL_LINK, Vec::new()).unwrap();
    assert!(!own.limited_keys.iter().any(dql));
    let other = ctl.embedded_link_config("mock", Vec::new()).unwrap();
    assert!(other.limited_keys.iter().any(dql));
    assert!(crate::registry::validate_new_link_id(DQL_LINK).is_err());
}

/// ADR 0074: a platform link is an ordinary link, so it has no key of its own until an
/// operator grants it something (ADR 0013). The Home Assistant link's commands need `write`
/// where they should land; a link granted `read` is trusted at `read` only, and a link with no
/// grant has no key at all. The id `uplink` is no longer reserved.
#[test]
fn a_platform_link_writes_only_by_a_grant() {
    use crate::registry::{LinkDef, LinkGrant, Mode, Op, Origin};
    let ctl = control("uplink-grants", true, |_| {});
    let link = |id: &str, driver: &str, grants: Vec<LinkGrant>| LinkDef {
        id: id.into(),
        driver: driver.into(),
        mode: Mode::Embedded,
        params: Vec::new(),
        token_hash: crate::secret::hash_token("the token").unwrap(),
        rev: 1,
        origin: Origin::Runtime,
        created: 1,
        display: None,
        granted: None,
        log_level: None,
        grants,
        host: None,
    };
    let defs = [
        link(
            "ha",
            "uplink-homeassistant",
            vec![
                LinkGrant::new("wy/{site}/downstream", Perm::Read),
                LinkGrant::new("wy/{site}/downstream/plc", Perm::Write),
            ],
        ),
        link(
            "uns",
            "uplink-mqtt",
            vec![LinkGrant::new("wy/{site}/downstream", Perm::Read)],
        ),
        link("bare", "uplink-sparkplug", Vec::new()),
    ];
    for def in defs {
        ctl.ensure_requester_key(&def).unwrap();
        ctl.apply(Op::Install(def)).unwrap();
    }
    let trust = ctl.link_trust().1;
    let of = |id: &str| -> Vec<(Perm, String)> {
        let subject = format!("link:{id}");
        trust
            .iter()
            .filter(|k| k.subject == wyrm_link_sdk::Subject::Is(subject.clone()))
            .map(|k| (k.cap, k.scopes.join(",")))
            .collect()
    };
    assert_eq!(
        of("ha"),
        [
            (Perm::Read, "wy/s/downstream".to_owned()),
            (Perm::Write, "wy/s/downstream/plc".to_owned()),
        ]
    );
    assert_eq!(of("uns"), [(Perm::Read, "wy/s/downstream".to_owned())]);
    assert!(of("bare").is_empty());
    assert!(ctl.requester_key_of("bare").is_none());
    assert!(crate::registry::validate_new_link_id("uplink").is_ok());
}

/// ADR 0034: the embedded alarm link has its keys (its sealed store) but writes nothing, so
/// no link trusts its key; its id is reserved.
#[test]
fn the_alarm_link_has_keys_and_no_trust() {
    let ctl = control("alarm-key", true, |_| {});
    ctl.prepare_alarm();
    assert!(ctl.alarm_runs());
    assert!(ctl.requester_key_of(ALARM_LINK).is_some());
    let alarm = |k: &wyrm_link_sdk::LimitedKey| {
        k.subject == wyrm_link_sdk::Subject::Is("link:alarm".into())
    };
    let other = ctl.embedded_link_config("mock", Vec::new()).unwrap();
    assert!(!other.limited_keys.iter().any(alarm));
    let own = ctl.embedded_link_config(ALARM_LINK, Vec::new()).unwrap();
    assert!(own.data_dir.is_some());
    // a watch on `storage` or `dataflows` keeps its author's `auth` there: the keys of
    // people (the gateway's, bound to its users) cover those sections at the alarm link, not
    // at a device link
    let unbound = |c: &wyrm_link_sdk::LinkConfig, scope: &str| {
        c.limited_keys
            .iter()
            .filter(|k| k.subject == wyrm_link_sdk::Subject::users())
            .any(|k| k.scopes.iter().any(|s| s == scope))
    };
    let gw = ed25519_dalek::SigningKey::from_bytes(&[9; 32]).verifying_key();
    // a flow key: unbound, on `downstream`; never trusted on the other sections
    let flow = wyrm_link_sdk::LimitedKey {
        key: ed25519_dalek::SigningKey::from_bytes(&[8; 32]).verifying_key(),
        cap: Perm::Write,
        scopes: vec!["wy/s/downstream".into()],
        subject: wyrm_link_sdk::Subject::Any,
    };
    let ctl = control_with("alarm-scopes", true, |_| {}, vec![flow.clone()], vec![gw]);
    ctl.prepare_alarm();
    let own = ctl.embedded_link_config(ALARM_LINK, Vec::new()).unwrap();
    assert!(unbound(&own, "wy/s/storage") && unbound(&own, "wy/s/dataflows"));
    let gateway_scopes = |c: &wyrm_link_sdk::LinkConfig, k: &ed25519_dalek::VerifyingKey| {
        c.limited_keys
            .iter()
            .filter(|l| l.key == *k)
            .flat_map(|l| l.scopes.clone())
            .collect::<Vec<_>>()
    };
    assert!(gateway_scopes(&own, &gw).contains(&"wy/s/storage".to_owned()));
    assert_eq!(gateway_scopes(&own, &flow.key), ["wy/s/downstream"]);
    let other = ctl.embedded_link_config("mock", Vec::new()).unwrap();
    assert!(!unbound(&other, "wy/s/storage"));
    // a link with a grant there reads its callers' rights on that section only
    let grants = vec![("wy/s/dataflows/f1".to_owned(), Perm::Read)];
    let mirror = ctl.embedded_link_config("ua", grants).unwrap();
    assert!(unbound(&mirror, "wy/s/dataflows") && !unbound(&mirror, "wy/s/storage"));
    assert_eq!(gateway_scopes(&mirror, &flow.key), ["wy/s/downstream"]);
    assert!(crate::registry::validate_new_link_id(ALARM_LINK).is_err());
    let off = control("alarm-off", false, |_| {});
    off.prepare_alarm();
    assert!(!off.alarm_runs());
}

/// R21: the scheduler does not trust its own key (a schedule cannot write the scheduler's
/// own nodes); every other link does.
#[test]
fn the_scheduler_does_not_trust_itself() {
    let ctl = control("schedself", true, |_| {});
    ctl.prepare_scheduler();
    let own = ctl
        .embedded_link_config(SCHEDULER_LINK, Vec::new())
        .unwrap();
    assert!(!own.limited_keys.iter().any(scheduler_subject));
    let other = ctl.embedded_link_config("plc", Vec::new()).unwrap();
    assert!(other.limited_keys.iter().any(scheduler_subject));
}

/// R22: keys the admin cannot save do not fail the broker's start: it runs without the
/// scheduler, and no unsaved key is used later.
#[tokio::test(flavor = "multi_thread")]
async fn a_scheduler_key_failure_does_not_fail_attach() {
    // `secrets.tmp` is a directory: every save of the secret store fails
    // (a `secrets.bin` that cannot be read fails the start instead)
    let ctl = control("schedfail", true, |d| {
        crate::secrets::SecretStore::open(d).unwrap(); // makes `secrets.key`
        std::fs::create_dir_all(d.join("secrets.tmp").join("x")).unwrap();
    });
    let mut zc = zenoh::Config::default();
    for (k, v) in [
        ("mode", r#""peer""#),
        ("listen/endpoints", "[]"),
        ("connect/endpoints", "[]"),
        ("scouting/multicast/enabled", "false"),
        ("scouting/gossip/enabled", "false"),
    ] {
        zc.insert_json5(k, v).unwrap();
    }
    let session = zenoh::open(zc).await.unwrap();
    let attached = ctl.attach(session.clone()).await.expect("attach");
    assert!(!ctl.scheduler_runs());
    assert!(ctl.scheduler_limited_key().is_none());
    attached.stop().await;
    // a rebuild tries again, and still finds no saved key
    let attached = ctl.attach(session.clone()).await.expect("attach again");
    assert!(!ctl.scheduler_runs());
    attached.stop().await;
    session.close().await.unwrap();
}

#[test]
fn overlays_of_other_sites_go_to_sites() {
    use crate::registry::{Registry, WatchDef, WatchGroupDef};
    use wyrm_core::Value;
    let mut reg = Registry::default();
    let watch = |key: &str| WatchDef {
        key: key.into(),
        enabled: true,
    };
    reg.historian.groups.insert(
        "g".into(),
        WatchGroupDef {
            logging: 1,
            interval_ms: 1000,
            flush_ms: 1000,
            watches: [
                ("w1".into(), watch("wy/c/downstream/hq/p0")),
                ("w2".into(), watch("wy/edge/downstream/lab/wave")),
                ("w3".into(), watch("wy/c/sys/cpu")),
            ]
            .into(),
        },
    );
    let maps = super::overlay_maps(&reg, "c");
    let hist = |k: &str| {
        Value::Map(
            [(
                "history".to_owned(),
                Value::Array(vec![Value::from(format!("wy/c/sys/history/g/{k}"))]),
            )]
            .into(),
        )
    };
    assert_eq!(maps["hq"]["p0"], hist("w1"));
    // a downstream site's point: under its full key, in `.sites`
    assert_eq!(
        maps[super::SITES_OVERLAY]["wy/edge/downstream/lab/wave"],
        hist("w2")
    );
    // the own sys has no link to lay it on
    assert_eq!(maps.len(), 2, "{maps:?}");
}

#[test]
fn acl_metric_sum() {
    let m = r#"# HELP x
zenoh_rx_network_message_dropped_payload_bytes_count{local_id="a",message="put",reason="access-control"} 2
zenoh_rx_network_message_dropped_payload_bytes_count{local_id="a",message="declare",reason="access-control"} 3
zenoh_rx_network_message_dropped_payload_per_transport_bytes_count{reason="access-control"} 5
zenoh_tx_network_message_dropped_payload_bytes_count{reason="congestion"} 9
"#;
    assert_eq!(super::acl_denied(m), 5);
}

#[test]
fn counters_and_rates() {
    let m = r#"# TYPE zenoh_rx_bytes_total counter
zenoh_rx_bytes_total{protocol="tcp"} 100
zenoh_rx_bytes_total{protocol="tls"} 50
zenoh_rx_per_link_bytes_total{protocol="tcp"} 999
zenoh_rx_bytes_total_extra 7
"#;
    assert_eq!(super::counter(m, "zenoh_rx_bytes_total"), 150.0);
    assert_eq!(super::counter(m, "zenoh_tx_bytes_total"), 0.0);
    assert_eq!(super::rate(100.0, 150.0, 10.0), Some(5.0));
    assert_eq!(super::rate(100.0, 101.0, 3.0), Some(0.3));
    assert_eq!(super::rate(150.0, 20.0, 10.0), None, "reset");
}

/// Junk requests cannot hold the 64 places: a request not asked again
/// for 10 minutes goes, a held broker stays, a fresh one stays.
#[test]
fn stale_enrollment_requests() {
    use crate::registry::{Op, Registry};
    use wyrm_state::State;
    let mut reg = Registry::default();
    for site in ["old", "fresh", "unseen"] {
        reg.apply(&Op::EnrollRequest {
            site: site.into(),
            csr_pem: "csr".into(),
            key_sha256: "k".into(),
            via: Vec::new(),
            seen: 0,
        })
        .unwrap();
    }
    reg.held.insert("broker:old-held".into());
    reg.enrollments
        .insert("old-held".into(), Default::default());
    let seen_at = |last| super::EnrollSeen {
        last,
        ..Default::default()
    };
    let mut seen = std::collections::HashMap::from([
        ("old".to_owned(), seen_at(100)),
        ("fresh".to_owned(), seen_at(1000)),
        ("old-held".to_owned(), seen_at(0)),
    ]);
    // another key's polls do not keep a request alive
    super::touch_seen(&mut seen, "old", 1000, true);
    assert_eq!(seen["old"].conflicts, 1);
    let stale = super::stale_enrollments(&reg, &mut seen, 1000, 600);
    assert_eq!(stale, ["old"]);
    // an unseen one counts from now
    assert_eq!(seen["unseen"].last, 1000);
    reg.apply(&Op::DropEnrollment("old".into())).unwrap();
    assert!(!reg.quarantine.contains_key("broker:old"));
    assert!(reg.apply(&Op::DropEnrollment("old-held".into())).is_err());
}

#[test]
fn ports_of_link_addresses() {
    assert_eq!(super::port_of("127.0.0.1:7449"), Some(7449));
    assert_eq!(super::port_of("[::1]:7449"), Some(7449));
    assert_eq!(super::port_of("host"), None);
}

#[test]
fn admissible_cns() {
    use crate::registry::{LinkDef, Mode, Op, Origin, Registry};
    use wyrm_state::State;
    let mut reg = Registry::default();
    let def = |id: &str| LinkDef {
        id: id.into(),
        driver: "x".into(),
        mode: Mode::External,
        params: vec![0xa0],
        token_hash: "h".into(),
        rev: 1,
        origin: Origin::Runtime,
        created: 0,
        display: None,
        granted: None,
        log_level: None,
        grants: Vec::new(),
        host: None,
    };
    for op in [
        Op::Install(def("known")),
        Op::Install(def("gone")),
        Op::Remove("gone".into()),
        Op::Quarantine {
            cn: "bad".into(),
            seen: 0,
        },
        Op::Reject("bad".into()),
    ] {
        reg.apply(&op).unwrap();
    }
    let ops = vec!["tool".to_string()];
    let peers = crate::acl::Peers {
        upstream: vec!["cloud".into()],
        downstream: vec!["plant-b".into()],
        ..Default::default()
    };
    let ok = |cn| super::admissible(&reg, &ops, &peers, cn);
    assert!(ok("new-device"));
    for cn in [
        "known",
        "gone",
        "bad",
        "tool",
        "plant-b",
        "broker",
        "broker:cloud",
        "a/b",
        "",
    ] {
        assert!(!ok(cn), "{cn:?} is not admissible");
    }
}

#[test]
fn json5_peers_shadow_runtime_ones() {
    use crate::registry::{PeerDef, PeerDir};
    let def = |site: &str, dir| PeerDef {
        site: site.into(),
        dir,
        endpoint: if dir == PeerDir::Upstream {
            "quic/x:1".into()
        } else {
            String::new()
        },
        ca_pem: String::new(),
        enabled: true,
        created: 0,
        via: Vec::new(),
        cert_pem: String::new(),
        enroll: String::new(),
        key_sha256: String::new(),
        allow_config: false,
        allow_flow_config: false,
    };
    let config = crate::acl::Peers {
        upstream: vec!["cloud".into()],
        downstream: vec!["edge".into()],
        ..Default::default()
    };
    let runtime = vec![
        def("cloud", PeerDir::Upstream),
        def("edge", PeerDir::Upstream),
        def("plant", PeerDir::Downstream),
    ];
    let kept = super::unshadowed(&config, runtime.into_iter());
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].site, "plant");
    // the merged list then yields unique ACL ids (Zenoh refuses repeats)
    let merged = crate::acl::Peers {
        upstream: config.upstream.clone(),
        downstream: vec!["edge".into(), "plant".into()],
        ..Default::default()
    };
    let acl = crate::acl::access_control_with_peers(
        "central",
        &crate::registry::Registry::default(),
        &[],
        false,
        &merged,
    );
    for list in ["rules", "subjects", "policies"] {
        let ids: Vec<&str> = acl[list]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|x| x["id"].as_str())
            .collect();
        let unique: HashSet<&str> = ids.iter().copied().collect();
        assert_eq!(ids.len(), unique.len(), "{list} ids repeat");
    }
}

#[test]
fn iso_dates() {
    assert_eq!(super::iso_utc(0), "1970-01-01T00:00:00Z");
    assert_eq!(super::iso_utc(951_782_400), "2000-02-29T00:00:00Z");
    assert_eq!(super::iso_utc(1_792_640_580), "2026-10-22T03:43:00Z");
}

/// Issue #203: the wire status of each typed error of the control plane
/// (#201), variant by variant. An error that refuses an action becomes a
/// `LinkError` through its one `From` (the status of the answer); an error
/// of an install, update or rollback is no status at all: the action
/// answers `{success: false, message}` with the error's text.
#[test]
fn typed_errors_meet_their_status() {
    use super::updates::{NoUpdate, RollbackError, UpdateError};
    use super::{CaPemError, ComponentError, InstallError, LinkError, RoleGrantsError, ViaError};
    use crate::registry::{LinkIdError, WatchKeyError};
    use wyrm_core::{Status, Value};
    use x509_parser::error::{PEMError, X509Error};
    use x509_parser::nom::Err as Nom;
    let seg = || wyrm_core::keyspace::validate_segment("").unwrap_err();
    let s = |t: &str| t.to_owned();
    let refused: Vec<(String, LinkError)> = vec![
        (
            s("RoleGrantsError"),
            RoleGrantsError(Box::new(std::io::Error::other("no"))).into(),
        ),
        (s("CaPemError::TooLarge"), CaPemError::TooLarge.into()),
        (
            s("CaPemError::Pem"),
            CaPemError::Pem(Nom::Error(PEMError::MissingHeader)).into(),
        ),
        (s("CaPemError::NotOne"), CaPemError::NotOne.into()),
        (
            s("CaPemError::Parse"),
            CaPemError::Parse(Nom::Error(X509Error::InvalidVersion)).into(),
        ),
        (s("CaPemError::NotCa"), CaPemError::NotCa.into()),
        (s("ViaError::Segment"), ViaError::Segment(seg()).into()),
        (s("ViaError::Taken"), ViaError::Taken(s("edge")).into()),
        (
            s("LinkIdError::Segment"),
            LinkIdError::Segment(seg()).into(),
        ),
        (s("LinkIdError::Dot"), LinkIdError::Dot(s("..")).into()),
        (
            s("LinkIdError::Reserved"),
            LinkIdError::Reserved(s("admin")).into(),
        ),
        (
            s("WatchKeyError::Place"),
            WatchKeyError::Place(s("wy/s/sys/x")).into(),
        ),
        (
            s("WatchKeyError::Segment"),
            WatchKeyError::Segment {
                key: s("wy/s/downstream//x"),
                source: seg(),
            }
            .into(),
        ),
        (
            s("WatchKeyError::Suffix"),
            WatchKeyError::Suffix(s("wy/s/downstream/l/~val")).into(),
        ),
    ];
    for (what, e) in refused {
        assert_eq!(e.status, Status::InvalidParameter, "{what}");
        assert!(!e.is_quiet(), "{what}: the caller reads why");
    }

    // the other files of #201: the log level, grants, the broker's update
    // and `send`
    use super::broker_update::{layout_refusal, ChannelUrlError, IndexError};
    use super::send::{FolderError, SenderKeyError};
    use crate::logs::LogError;
    use crate::registry::GrantError;
    let directive = || {
        tracing_subscriber::EnvFilter::try_new("a=b=c")
            .map(|_| ())
            .unwrap_err()
    };
    let reload = || {
        use tracing_subscriber::{reload, EnvFilter, Registry};
        let (layer, handle) = reload::Layer::<EnvFilter, Registry>::new(EnvFilter::new("info"));
        drop(layer);
        handle.reload(EnvFilter::new("warn")).unwrap_err()
    };
    let url = || wyrm_core::weburl::Url::parse("x").unwrap_err();
    let other: Vec<(String, LinkError, Status)> = vec![
        (
            s("LogError::Directive"),
            LogError::Directive(directive()).into(),
            Status::InvalidParameter,
        ),
        (
            s("LogError::Reload"),
            LogError::Reload(reload()).into(),
            Status::InvalidParameter,
        ),
        (
            s("GrantError::Root"),
            GrantError::Root(s("x/y")).into(),
            Status::InvalidParameter,
        ),
        (
            s("GrantError::Section"),
            GrantError::Section(s("wy/{site}/sys")).into(),
            Status::InvalidParameter,
        ),
        (
            s("GrantError::Segment"),
            GrantError::Segment {
                path: s("wy/{site}/downstream/*"),
                source: seg(),
            }
            .into(),
            Status::InvalidParameter,
        ),
        (
            s("GrantError::Suffix"),
            GrantError::Suffix(s("wy/{site}/downstream/l/~val")).into(),
            Status::InvalidParameter,
        ),
        (
            s("GrantError::Level"),
            GrantError::Level(wyrm_core::Perm::Config).into(),
            Status::InvalidParameter,
        ),
        (
            s("ChannelUrlError::Url"),
            ChannelUrlError::Url(url()).into(),
            Status::InvalidParameter,
        ),
        (
            s("ChannelUrlError::NoFile"),
            ChannelUrlError::NoFile.into(),
            Status::InvalidParameter,
        ),
        (
            s("FolderError"),
            FolderError(s("../x")).into(),
            Status::InvalidParameter,
        ),
        (
            s("IndexError::NoChannel"),
            IndexError::NoChannel.into(),
            Status::InternalError,
        ),
        (
            s("IndexError::Fetch"),
            IndexError::Fetch(crate::fetch::FetchError::Scheme).into(),
            Status::InternalError,
        ),
        (
            s("IndexError::Release"),
            IndexError::Release(crate::release::ReleaseError::NoPinnedKey).into(),
            Status::InternalError,
        ),
        (
            s("SenderKeyError::Store"),
            SenderKeyError::Store(std::io::Error::other("no").into()).into(),
            Status::InternalError,
        ),
        (
            s("the update gate's LayoutError"),
            layout_refusal(&crate::release::LayoutError::Version(
                crate::release::BadVersion(s("x y")),
            )),
            Status::NotSupported,
        ),
    ];
    for (what, e, want) in other {
        assert_eq!(e.status, want, "{what}");
        assert!(!e.is_quiet(), "{what}: the caller reads why");
    }
    // the index's own text follows the prefix the answers had
    assert_eq!(
        LinkError::from(IndexError::NoChannel).message,
        "releases index: no updates.channel"
    );
    assert_eq!(
        LinkError::from(FolderError(s("../x"))).message,
        "backups.send_links: folder \"../x\": a relative path of plain names (no `..`, no \
         empty segment)"
    );

    // answered, not refused: the status of the answer is `Ok`
    let answered: Vec<(&str, Box<dyn std::fmt::Display>)> = vec![
        (
            "InstallError::NoListener",
            Box::new(InstallError::NoListener),
        ),
        (
            "InstallError::Component",
            Box::new(InstallError::Component(ComponentError::Store(
                std::io::Error::other("no"),
            ))),
        ),
        (
            "UpdateError::OnDisk",
            Box::new(UpdateError::OnDisk {
                name: s("pkg"),
                version: s("2.0.0"),
            }),
        ),
        ("NoUpdate::NoLink", Box::new(NoUpdate::NoLink(s("pkg")))),
        (
            "RollbackError::NoPrevious",
            Box::new(RollbackError::NoPrevious(s("pkg"))),
        ),
    ];
    for (what, e) in answered {
        let text = e.to_string();
        let v = super::outcome(Err::<String, _>(e));
        let Value::Map(m) = v else {
            panic!("{what}: an install result is a map")
        };
        assert_eq!(m.get("success"), Some(&Value::Bool(false)), "{what}");
        assert_eq!(m.get("message"), Some(&Value::Str(text)), "{what}");
    }
}

/// The broker's certificate names what its process links connect to, whatever `tls_names` says.
#[test]
fn the_broker_certificate_names_the_link_endpoint() {
    let names = |endpoint: Option<&str>, tls_names: &[&str]| {
        let ctl = control_tweaked("server-names", |c| {
            c.link_endpoint = endpoint.map(str::to_owned);
            c.tls_names = tls_names.iter().map(|n| (*n).to_owned()).collect();
        });
        ctl.cfg.server_names()
    };
    assert_eq!(
        names(None, &["broker.plant"]),
        ["broker.plant", "127.0.0.1"]
    );
    assert_eq!(
        names(Some("tls/127.0.0.1:7447"), &["127.0.0.1", "localhost"]),
        ["127.0.0.1", "localhost"]
    );
    assert_eq!(
        names(Some("tls/10.0.0.1:7447#iface=eth0"), &[]),
        ["127.0.0.1", "10.0.0.1"]
    );
    assert_eq!(
        names(Some("tls/[2001:db8::1]:7447"), &[]),
        ["127.0.0.1", "2001:db8::1"]
    );
}

/// The smallest driver component: an empty instance under each name a driver exports, and the
/// version `v` at its end.
pub(super) fn driver_component(v: &str) -> Vec<u8> {
    component(&["init", "read", "write"], v)
}

/// The smallest component with an empty instance under each of `exports`, and `last` at its end.
pub(super) fn component(exports: &[&str], last: &str) -> Vec<u8> {
    let text = |t: &str| [&[u8::try_from(t.len()).unwrap()], t.as_bytes()].concat();
    let section = |id: u8, of: Vec<u8>| {
        // LEB128 in two bytes
        let (low, high) = (of.len() % 128, of.len() / 128);
        let size = [
            u8::try_from(low + 128).unwrap(),
            u8::try_from(high).unwrap(),
        ];
        [vec![id], size.to_vec(), of].concat()
    };
    let count = u8::try_from(exports.len()).unwrap();
    let exports: Vec<_> = exports
        .iter()
        .map(|e| [vec![0], text(e), vec![5, 0, 0]].concat())
        .collect();
    [
        b"\0asm\x0d\0\x01\0".to_vec(),
        section(5, vec![1, 1, 0]),
        section(11, [vec![count], exports.concat()].concat()),
        section(0, [text("v"), last.into()].concat()),
    ]
    .concat()
}
