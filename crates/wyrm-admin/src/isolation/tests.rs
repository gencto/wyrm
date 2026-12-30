use super::*;

/// A host with Landlock of `abi`, started in `mode`.
pub(crate) fn host(abi: u8, mode: Mode) -> Isolation {
    Isolation {
        mode,
        launcher: Some("/wyrmd".into()),
        kernel: Kernel::Landlock {
            enforced: abi,
            has: u32::from(abi),
        },
        ..Isolation::default()
    }
}

struct Place {
    root: PathBuf,
    data: PathBuf,
    program: PathBuf,
}

impl Drop for Place {
    fn drop(&mut self) {
        // a test's directory below the temporary one
        std::fs::remove_dir_all(&self.root).ok();
    }
}

/// A data directory with the link `a` and its package.
fn place(name: &str) -> Place {
    let dir = std::env::temp_dir().join(format!("wyrm-isolation-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let root = dir.canonicalize().unwrap();
    let data = root.join("data");
    let program = data.join("packages/p/1.0.0");
    for d in ["links/a/data", "links/a/tmp", "packages/p/1.0.0"] {
        std::fs::create_dir_all(data.join(d)).unwrap();
    }
    Place {
        root,
        data,
        program,
    }
}

fn policy(i: &Isolation, p: &Place, grants: &HostGrants, roots: &[PathBuf]) -> (Policy, State) {
    i.policy(&Link {
        id: "a",
        data_dir: &p.data,
        program: &p.program,
        grants,
        roots,
    })
}

fn access(p: &Policy, path: &Path) -> Option<Access> {
    p.rules.iter().find(|r| r.path == path).map(|r| r.access)
}

/// The table of ADR 0085 §3: what each mode makes of what the kernel has.
#[test]
fn the_modes() {
    let p = place("modes");
    for (abi, level) in [
        (0, Level::None),
        (1, Level::Partial),
        (2, Level::Partial),
        (3, Level::Files),
        (5, Level::Files),
        (6, Level::Confined),
        (9, Level::Confined),
    ] {
        for (mode, shown, starts) in [
            (Mode::BestEffort, level, true),
            (Mode::Required, level, abi >= 3),
            (Mode::Off, Level::None, true),
        ] {
            let i = host(abi, mode);
            let (policy, state) = policy(&i, &p, &HostGrants::default(), &[]);
            assert_eq!(state.level, shown, "{abi} {mode:?}");
            assert_eq!(i.refuses(&state).is_none(), starts, "{abi} {mode:?}");
            assert_eq!(state.reason.is_empty(), shown == Level::Confined);
            assert_eq!(policy.abi, if mode == Mode::Off { 0 } else { abi });
            assert_eq!(policy.rules.is_empty(), policy.abi == 0);
        }
    }
    let no = |kernel| Isolation {
        kernel,
        ..host(0, Mode::BestEffort)
    };
    assert!(no(Kernel::NotEnabled).line().contains("lsm="));
    assert!(no(Kernel::NotImplemented)
        .line()
        .starts_with("link isolation: none: this kernel or container offers no Landlock"));
    assert_eq!(
        Isolation {
            kernel: Kernel::Landlock {
                enforced: 9,
                has: 11
            },
            ..host(9, Mode::BestEffort)
        }
        .line(),
        "link isolation: confined (Landlock ABI 9 enforced, the kernel has 11)"
    );
}

#[test]
fn a_link_gets_its_own_directories() {
    let p = place("own");
    let i = host(6, Mode::BestEffort);
    let (policy, state) = policy(&i, &p, &HostGrants::default(), &[]);
    let dir = p.data.join("links/a");
    assert_eq!(access(&policy, &p.program), Some(Access::Execute));
    assert_eq!(access(&policy, &dir), Some(Access::Read));
    assert_eq!(access(&policy, &dir.join("data")), Some(Access::Data));
    assert_eq!(access(&policy, &dir.join("tmp")), Some(Access::Data));
    // nothing else of the data directory, and nothing above it
    for r in &policy.rules {
        assert!(!p.data.starts_with(&r.path), "{r:?}");
        assert!(
            !r.path.starts_with(&p.data) || r.path == p.program || r.path.starts_with(&dir),
            "{r:?}"
        );
    }
    assert!(!policy.listen && state.left_out.is_empty());
    assert_eq!(access(&policy, Path::new("/dev")), None);
    let (policy, _) = super::tests::policy(
        &i,
        &p,
        &HostGrants {
            serial_ports: true,
            listen: true,
            paths_param: None,
        },
        &[],
    );
    assert!(policy.listen);
    assert_eq!(access(&policy, Path::new("/dev")), Some(Access::Devices));
}

/// A rule that opens a protected place: the rules stay, the level says nothing holds, with
/// both paths.
#[test]
fn an_overlap_gives_none() {
    let p = place("overlap");
    let ssl = p.root.join("ssl");
    std::fs::create_dir(&ssl).unwrap();
    std::fs::write(ssl.join("gateway.key"), "k").unwrap();
    let with = |extra: &Path, protected: Vec<Protected>| Isolation {
        extra: BTreeMap::from([("a".to_owned(), vec![extra.to_owned()])]),
        protected,
        ..host(6, Mode::Required)
    };
    let key = Protected {
        path: ssl.join("gateway.key"),
        tree: false,
    };
    let (rules, state) = policy(
        &with(&ssl, vec![key.clone()]),
        &p,
        &HostGrants::default(),
        &[],
    );
    assert_eq!(state.level, Level::None);
    assert!(state.reason.contains("gateway.key") && state.reason.contains("/ssl"));
    assert_eq!(access(&rules, &ssl), Some(Access::Data));
    assert!(with(&ssl, vec![key]).refuses(&state).is_some());
    // above the data directory, and inside it
    for at in [
        &p.root,
        &p.data,
        &p.data.join("packages"),
        &p.data.join("links"),
    ] {
        let (_, state) = policy(&with(at, Vec::new()), &p, &HostGrants::default(), &[]);
        assert_eq!(state.level, Level::None, "{}", at.display());
    }
    // below a protected tree
    let anchors = p.root.join("anchors");
    std::fs::create_dir_all(anchors.join("in")).unwrap();
    let tree = Protected {
        path: anchors.clone(),
        tree: true,
    };
    let (_, state) = policy(
        &with(&anchors.join("in"), vec![tree]),
        &p,
        &HostGrants::default(),
        &[],
    );
    assert_eq!(state.level, Level::None);
}

/// The key of the gateway below a directory every link reads, as with
/// `/etc/ssl/private/gateway.key`.
#[test]
#[cfg(unix)]
fn a_key_below_a_directory_of_the_list_gives_none() {
    let p = place("list");
    let Some(ssl) = HostPlace::ALL
        .iter()
        .map(|p| Path::new(p.name()))
        .find(|d| d.starts_with("/etc") && d.is_dir())
    else {
        return;
    };
    let i = Isolation {
        protected: vec![Protected {
            path: ssl.join("private/gateway.key"),
            tree: false,
        }],
        ..host(6, Mode::BestEffort)
    };
    let (_, state) = policy(&i, &p, &HostGrants::default(), &[]);
    // the key is not there now; its path is compared as it is written
    if resolved(ssl) == ssl {
        assert_eq!(state.level, Level::None, "{state:?}");
    }
}

/// The directories of `paths_param`: those that only the broker reads and those that are not
/// there get no rule, and the node says so.
#[test]
fn listed_directories() {
    let p = place("listed");
    let (srv, etc) = (p.root.join("srv"), p.root.join("etc"));
    std::fs::create_dir(&srv).unwrap();
    std::fs::create_dir(&etc).unwrap();
    let i = Isolation {
        config_dir: Some(etc.clone()),
        ..host(6, Mode::BestEffort)
    };
    let text = format!(
        " {} \n\nrelative\n/a/../b\n{}\n{}\n{}",
        srv.display(),
        p.root.join("gone").display(),
        p.data.display(),
        etc.display()
    );
    let roots = listed_roots(&text);
    assert_eq!(roots.len(), 4);
    let (rules, state) = policy(&i, &p, &HostGrants::default(), &roots);
    assert_eq!(access(&rules, &srv), Some(Access::Data));
    assert_eq!(state.level, Level::Confined);
    assert_eq!(state.left_out.len(), 3, "{:?}", state.left_out);
    // in both directions
    for bad in [&p.root, &p.data, &p.data.join("links/a/data"), &etc] {
        assert!(i.refused_root(bad, &p.data).is_some(), "{}", bad.display());
    }
    assert_eq!(i.refused_root(&srv, &p.data), None);
    // a directory that is not there yet is compared by the part that is
    #[cfg(unix)]
    {
        let link = p.root.join("way");
        std::os::unix::fs::symlink(&p.data, &link).unwrap();
        assert!(i.refused_root(&link.join("new/dir"), &p.data).is_some());
    }
}

#[test]
fn a_policy_is_read_as_written() {
    let p = place("json");
    let (policy, _) = policy(&host(9, Mode::BestEffort), &p, &HostGrants::default(), &[]);
    let text = serde_json::to_string(&policy).unwrap();
    assert_eq!(serde_json::from_str::<Policy>(&text).unwrap(), policy);
    assert!(serde_json::from_str::<Policy>(r#"{"abi":1,"listen":true,"rules":[],"x":1}"#).is_err());
}

#[test]
fn a_launcher_that_is_not_there_gives_no_answer() {
    assert!(matches!(
        probe(Path::new("/nowhere/wyrmd")),
        Kernel::NotAsked(_)
    ));
}

/// A look at a path with this name does not end, as on a mount whose server is gone.
pub(crate) const SILENT: &str = "wyrm-does-not-answer";

pub(super) fn silent(path: &Path) {
    while path.ends_with(SILENT) {
        std::thread::park();
    }
}

/// A directory that does not answer is left out, by its name, and holds nothing up: neither
/// the policy nor the check of the parameters, however often they look.
#[test]
fn a_root_that_does_not_answer_is_left_out() {
    let p = place("silent");
    let mut i = host(6, Mode::BestEffort);
    let (srv, dead) = (p.root.join("srv"), p.root.join(SILENT));
    std::fs::create_dir_all(&srv).unwrap();
    i.extra.insert("a".into(), vec![dead.clone()]);
    let began = std::time::Instant::now();
    let (rules, state) = policy(&i, &p, &HostGrants::default(), &[dead.clone(), srv.clone()]);
    assert_eq!(
        access(&rules, &srv.canonicalize().unwrap()),
        Some(Access::Data)
    );
    assert_eq!(state.left_out.len(), 2, "{:?}", state.left_out);
    for left in &state.left_out {
        assert!(left.starts_with(&dead.display().to_string()), "{left}");
        assert!(left.contains("does not answer"), "{left}");
    }
    for _ in 0..100 {
        assert_eq!(i.refused_root(&dead, &p.data), None);
        assert_eq!(i.leads_to(&dead, &p.data), None);
    }
    // one look for all of them
    assert!(
        began.elapsed() < look::LOOK_MAX * 2,
        "{:?}",
        began.elapsed()
    );
}

/// Whether every process link would be held, by the host and by `extra`.
#[test]
fn whether_links_are_held() {
    let p = place("held");
    let all = |i: Isolation| i.unheld(&p.data);
    assert_eq!(all(host(6, Mode::BestEffort)), None);
    assert_eq!(
        all(host(1, Mode::BestEffort)),
        None,
        "partial: writes are refused"
    );
    assert!(all(host(0, Mode::BestEffort)).is_some());
    let why = all(host(6, Mode::Off)).unwrap();
    assert!(why.contains("off"), "{why}");
    let with = |dir: &Path| Isolation {
        extra: BTreeMap::from([("a".to_owned(), vec![dir.to_owned()])]),
        ..host(6, Mode::BestEffort)
    };
    let own = p.root.join("own");
    std::fs::create_dir(&own).unwrap();
    assert_eq!(all(with(&own)), None);
    for at in [&p.root, &p.data, &p.data.join("packages")] {
        assert!(all(with(at)).is_some(), "{}", at.display());
    }
}
