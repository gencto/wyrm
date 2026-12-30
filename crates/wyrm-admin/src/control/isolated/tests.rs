use super::super::tests::{control_on, control_tweaked};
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

/// Two spellings of a directory that does not answer are shown as they were entered.
#[test]
fn a_silent_directory_is_shown_in_each_spelling() {
    let ctl = control("isolated-spelled");
    let dead = Path::new("/nowhere").join(SILENT).display().to_string();
    let mut restored = ctl.registry();
    let dirs = format!("{dead}\n{dead}/\n{dead}");
    restored.links.insert("l".into(), link("l", &dirs));
    let asks = ctl.new_reach_of(&restored, &Default::default(), &Default::default());
    let said = |dir: &str| format!("reading and writing {dir}, which does not answer now");
    assert_eq!(
        crate::control::restore_broker::in_words(&asks),
        [format!(
            "link l: reading and writing the directories in allowed_roots; {}; {}",
            said(&dead),
            said(&format!("{dead}/"))
        )]
    );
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

/// Notes the links of [`EmbeddedHost::unheld_link`].
#[derive(Default)]
struct Notes {
    told: Mutex<Vec<String>>,
    /// It could not remove what the link must not reach.
    fails: bool,
}

impl EmbeddedHost for Notes {
    fn drivers(&self) -> Vec<&'static str> {
        Vec::new()
    }
    fn validate(&self, _: &str, _: &Value) -> Result<(), LinkError> {
        Ok(())
    }
    fn start(
        &self,
        _: zenoh::Session,
        _: wyrm_link_sdk::LinkConfig,
        _: String,
        _: Value,
    ) -> BoxFut<'static, Result<Box<dyn RunningLink>, LinkError>> {
        Box::pin(async { Err(LinkError::internal("no drivers")) })
    }
    fn unheld_link(&self, id: &str) -> std::io::Result<()> {
        self.told.lock().unwrap().push(id.to_owned());
        match self.fails {
            true => Err(std::io::ErrorKind::PermissionDenied.into()),
            false => Ok(()),
        }
    }
}

/// The host knows of a link that is not held before it has a policy to start with, and only of
/// one that does start.
#[test]
fn the_host_is_told_of_a_link_that_is_not_held() {
    let confined = isolation::tests::host(6, isolation::Mode::BestEffort);
    let mut open = confined.clone();
    // a directory of the broker's own for one link
    open.extra.insert(
        "l".into(),
        vec![std::env::temp_dir().canonicalize().unwrap()],
    );
    let mut required = open.clone();
    required.mode = isolation::Mode::Required;
    let none = isolation::tests::host(0, isolation::Mode::BestEffort);
    // the isolation, whether the host fails, whether the link starts, whether the host is told
    let cases = [
        (none.clone(), false, true, true),
        (confined.clone(), false, true, false),
        (open, false, true, true),
        (required, false, false, false),
        (none, true, false, true),
        (confined, true, true, false),
    ];
    for (i, (isolation, fails, starts, told)) in cases.into_iter().enumerate() {
        let notes = Arc::new(Notes {
            fails,
            ..Notes::default()
        });
        let name = format!("isolated-told-{i}");
        let tls = |c: &mut ControlConfig| {
            c.link_endpoint = Some("tls/127.0.0.1:1".into());
            c.isolation = isolation;
        };
        let host = notes.clone();
        let ctl = control_on(&name, false, |_| {}, Vec::new(), Vec::new(), tls, host);
        let data_dir = ctl.cfg.data_dir.canonicalize().unwrap();
        let hold = ctl.hold(&link("l", ""), &data_dir, "/bin/sh".into());
        assert!(notes.told.lock().unwrap().is_empty(), "before a start");
        assert_eq!((hold.prepare)().is_ok(), starts, "case {i}");
        assert_eq!(!notes.told.lock().unwrap().is_empty(), told, "case {i}");
    }
}
