use super::super::tests::control_tweaked;
use super::*;
use crate::isolation::tests::SILENT;
use crate::supervisor::ProcSpec;

fn control(name: &str) -> Arc<Control> {
    control_tweaked(name, |c| {
        c.link_endpoint = Some("tls/127.0.0.1:1".into());
    })
}

/// The process link `id` on `localfs`, which reads and writes `dirs`.
fn link(id: &str, dirs: &str) -> LinkDef {
    let params = [("allowed_roots".to_owned(), Value::Str(dirs.into()))];
    LinkDef {
        id: id.into(),
        driver: "localfs".into(),
        mode: Mode::Process,
        params: encode_params(&Value::Map(params.into())).unwrap(),
        token_hash: "h".into(),
        rev: 1,
        origin: Origin::Runtime,
        created: 1,
        display: None,
        granted: None,
        log_level: None,
        grants: Vec::new(),
        host: None,
    }
}

fn state() -> State {
    State {
        level: Level::Confined,
        abi: 6,
        reason: String::new(),
        left_out: Vec::new(),
    }
}

fn file(name: &str, inode: u64) -> FileId {
    (name.into(), 1, inode)
}

/// Each link is compared with the files of its own start, and one that another operation has
/// or that does not run is left alone.
#[tokio::test(flavor = "multi_thread")]
#[cfg(unix)]
async fn a_link_with_old_files_is_taken_once_nothing_holds_it() {
    let ctl = control("isolated-stale");
    for id in ["old", "new", "off"] {
        ctl.apply(Op::Install(link(id, "/nowhere"))).unwrap();
    }
    let (before, now) = (
        [file("/etc/hosts", 1), file("/etc/resolv.conf", 2)],
        [file("/etc/hosts", 1), file("/etc/resolv.conf", 3)],
    );
    ctl.held.set("old", state(), before.to_vec());
    ctl.held.set("new", state(), now.to_vec());
    ctl.held.set("off", state(), before.to_vec());
    for id in ["old", "new"] {
        ctl.supervisor.start(ProcSpec {
            id: id.into(),
            exe: "/bin/sleep".into(),
            args: vec!["60".into()],
            env: Vec::new(),
            max_restarts: 0,
            cwd: None,
            hold: None,
        });
    }
    let until = std::time::Instant::now() + Duration::from_secs(10);
    let runs = |id: &str| matches!(ctl.supervisor.state(id), Some(ProcState::Running(_)));
    while !(runs("old") && runs("new")) {
        assert!(std::time::Instant::now() < until);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    // between two names of one file
    assert!(ctl.take_stale("old", &now[..1]).is_none());
    // a restore has it
    let held = ctl.claim_link("old").unwrap();
    assert!(ctl.take_stale("old", &now).is_none());
    drop(held);
    // it is up to date, or it does not run
    assert!(ctl.take_stale("new", &now).is_none() && ctl.take_stale("off", &now).is_none());
    // no watcher ran when the file changed: the start says it
    let taken = ctl.take_stale("old", &now).unwrap();
    assert_eq!(ctl.link_busy("old").unwrap().status, Status::Busy);
    drop(taken);
    // stopped meanwhile
    ctl.supervisor.stop("old").await;
    assert!(ctl.take_stale("old", &now).is_none());
    assert!(ctl.link_busy("old").is_none());
    ctl.supervisor.stop_all().await;
}

/// The launcher refused: the node does not say what the broker had asked for, and
/// `sys/not_running` names the link until it is started again.
#[test]
fn a_refused_launcher_is_shown() {
    let ctl = control("isolated-refused");
    ctl.held.set("l", state(), Vec::new());
    ctl.held.refused("l");
    assert_eq!(ctl.isolation_of("l").level, Level::None);
    assert!(ctl.process_fault("l").unwrap().contains("code 78"));
    ctl.held.fault("l", None);
    assert_eq!(ctl.process_fault("l"), None);
}

/// A second preparation does not work on the files of one that goes on.
#[test]
fn one_preparation_at_a_time() {
    let held = Held::default();
    let first = held.alone("l").unwrap();
    assert!(matches!(held.alone("l"), Err(NotReady::Busy)));
    assert!(held.alone("other").is_ok());
    drop(first);
    assert!(held.alone("l").is_ok());
}

/// A directory that does not answer: the edit that names it passes, and what a person is
/// shown names it.
#[test]
fn a_silent_directory_refuses_no_edit() {
    let ctl = control("isolated-silent");
    let dead = Path::new("/nowhere").join(SILENT).display().to_string();
    let def = link("l", &dead);
    let grants = ctl.host_of(&def);
    ctl.check_roots(&grants, &decode_params(&def.params))
        .unwrap();
    let new = ctl.new_reach(&grants, &def.params, None);
    let said = format!("reading and writing {dead}, which does not answer now");
    assert!(new.iter().any(|a| a.words() == said), "{new:?}");
}

/// The copy of the registry is one until the next change.
#[test]
fn a_snapshot_lasts_until_a_change() {
    let ctl = control("isolated-snapshot");
    let first = ctl.snapshot();
    assert!(Arc::ptr_eq(&first, &ctl.snapshot()));
    ctl.apply(Op::Install(link("l", "/nowhere"))).unwrap();
    let next = ctl.snapshot();
    assert!(!Arc::ptr_eq(&first, &next));
    assert_eq!(*next, ctl.registry());
}
