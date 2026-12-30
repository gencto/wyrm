//! A process link reaches only its own files (ADR 0085): a package whose program tries the
//! rest, in a whole broker. Where the kernel has no Landlock (macOS, a container that refuses
//! it) the refusals are not checked and the test says so; `WYRM_TEST_REQUIRE_LANDLOCK=1`
//! makes that a failure.

#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    reason = "test code: a failed step fails the test"
)]

mod e2e_support;
use e2e_support::*;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;
use wyrm_admin::isolation::{self, Level};
use wyrm_core::{NodeMeta, Value};

#[path = "../../wyrm-wasm-host/tests/guests/mod.rs"]
mod guests;

const NO_APPS: &str =
    "scheduler: { enabled: false }, dql: { enabled: false }, alarm: { enabled: false },";

/// With what [`Env`] takes for the key of the compiled code (ADR 0086).
const CACHE: &str = "wasm_cache: { key_on_stdin: true },";

/// The brokers of these tests run in one process, whose WASM links share one cache: one test
/// with such a broker at a time.
static ALONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// A daemon that ends with its test.
struct Running(std::process::Child);

impl Drop for Running {
    fn drop(&mut self) {
        // it may have ended already
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The level of this host.
fn host_level() -> Level {
    let kernel = isolation::probe(Path::new(env!("CARGO_BIN_EXE_wyrmd")));
    println!("{kernel:?}");
    let level = match kernel {
        isolation::Kernel::Landlock { enforced, .. } => Level::of_abi(enforced),
        _ => Level::None,
    };
    if level == Level::None {
        let required = std::env::var_os("WYRM_TEST_REQUIRE_LANDLOCK").is_some();
        assert!(
            !required,
            "Landlock is required here and the kernel has none"
        );
        println!("SKIPPED: the refusals, this kernel has no Landlock");
    }
    level
}

/// The probe as a process package `name` that asks for `host`.
fn package(name: &str, host: Option<serde_json::Value>) -> Vec<u8> {
    use zip::write::SimpleFileOptions;
    let mut m = serde_json::json!({
        "name": name, "version": "1.0.0", "wyrm_link": wyrm_link_sdk::LINK_PROTOCOL,
        "kind": "process", "entries": { wyrm_admin::packages::platform(): "bin/run" },
    });
    if let Some(h) = host {
        m["host"] = h;
    }
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opt = SimpleFileOptions::default();
    w.start_file(wyrm_admin::packages::MANIFEST, opt).unwrap();
    w.write_all(m.to_string().as_bytes()).unwrap();
    w.start_file("bin/run", opt.unix_permissions(0o755))
        .unwrap();
    let program = std::fs::read(env!("CARGO_BIN_EXE_isolation_probe")).unwrap();
    w.write_all(&program).unwrap();
    w.finish().unwrap().into_inner()
}

/// A broker in `base/data` with the links `probe`, which asks for nothing, and `other`, which
/// asks for serial ports and a listener; both from a seed, with `extra` in `wyrmd.json5`.
async fn broker(base: &Path, extra: &str) -> Env {
    Env::start_in(&base.join("data"), &seeded(base, extra)).await
}

/// The seed of [`broker`] and what `wyrmd.json5` has with it.
fn seeded(base: &Path, extra: &str) -> String {
    let seed = base.join("seed");
    std::fs::create_dir_all(&seed).unwrap();
    let list = serde_json::json!({ "format": "wyrm-seed/1", "links": [
        { "link": "probe", "file": "probe.zip" }, { "link": "other", "file": "other.zip" },
    ]});
    std::fs::write(seed.join("seed.json"), list.to_string()).unwrap();
    std::fs::write(seed.join("probe.zip"), package("probe", None)).unwrap();
    let asks = serde_json::json!({ "serial_ports": true, "listen": true });
    std::fs::write(seed.join("other.zip"), package("other", Some(asks))).unwrap();
    format!(
        r#"{NO_APPS} packages: {{ repository: "", seed_dir: "{}" }}, {extra}"#,
        seed.display()
    )
}

/// `sys/links/<id>/state` is `want`, by its place in the enum.
async fn state(env: &Env, id: &str, want: &str) {
    const STATES: [&str; 6] = [
        "installed",
        "starting",
        "connected",
        "stopping",
        "stopped",
        "failed",
    ];
    let node = format!("wy/{SITE}/sys/links/{id}/state");
    eventually(&format!("{id} is {want}"), 60, || async {
        match last_val(&client_now(env).await?, &node).await? {
            Value::UInt(n) => (STATES[n as usize] == want).then_some(()),
            other => panic!("{other:?}"),
        }
    })
    .await;
}

/// The node `sys/links/<id>/isolation` once it is `want`: it follows a start a moment later.
async fn isolation(env: &Env, id: &str, want: Level) -> NodeMeta {
    let node = format!("wy/{SITE}/sys/links/{id}/isolation");
    eventually("the isolation node", 30, || async {
        let c = client_now(env).await?;
        let Value::UInt(n) = last_val(&c, &node).await? else {
            panic!("no enum")
        };
        let meta = c.meta(&node).await.ok()?;
        (Level::ALL[n as usize] == want).then_some(meta)
    })
    .await
}

fn attr(meta: &NodeMeta, name: &str) -> Option<Value> {
    meta.attr.as_ref()?.get(name).cloned()
}

struct Asks {
    data: PathBuf,
    /// What the file system calls it, without a symbolic link in it.
    root: PathBuf,
}

impl Asks {
    fn new(base: &Path) -> Self {
        let root = base.join("data").canonicalize().unwrap();
        Self {
            data: root.join("links/probe/data"),
            root,
        }
    }

    /// The link `probe` does each `(op, path)`; paths are below the broker's `data_dir`.
    async fn does(&self, id: &str, asks: &[(&str, &str)]) -> Vec<String> {
        let dir = self.root.join("links").join(id).join("data");
        let asks: Vec<(&str, String)> = asks
            .iter()
            .map(|(op, path)| match *op {
                "resolve" | "bind" => (*op, (*path).to_owned()),
                _ => (*op, self.root.join(path).display().to_string()),
            })
            .collect();
        let answers = dir.join("answers.json");
        let _ = std::fs::remove_file(&answers);
        std::fs::write(dir.join("ask.part"), serde_json::to_vec(&asks).unwrap()).unwrap();
        std::fs::rename(dir.join("ask.part"), dir.join("ask.json")).unwrap();
        eventually("the probe answers", 30, || async {
            serde_json::from_slice(&std::fs::read(&answers).ok()?).ok()
        })
        .await
    }
}

/// What must be refused, below `data_dir`; `PID` is the second link's process.
const REFUSED: [(&str, &str); 24] = [
    // what the broker runs as native code (ADR 0086)
    ("list", "wasm-cache"),
    ("read", "wasm-cache/x"),
    ("remove", "wasm-cache/x"),
    ("truncate", "wasm-cache/x"),
    ("write", "wasm-cache/planted"),
    ("read", "secrets.key"),
    ("read", "state.key"),
    ("read", "pki/ca.key"),
    ("list", "pki"),
    ("list", ""),
    ("list", "links"),
    ("read", "../wyrmd.json5"),
    ("read", "links/other/token"),
    ("read", "links/other/data/pid"),
    ("write", "links/other/data/pid"),
    ("truncate", "links/other/data/pid"),
    ("remove", "links/other/data/pid"),
    ("write", "packages/planted"),
    // not `bin/run`: a file that runs is "busy" for everyone
    ("write", "packages/probe/1.0.0/wyrm-link.json"),
    ("write", "packages/.wasm/planted"),
    ("write", "links/probe/token"),
    ("write", "/tmp/wyrm-isolation-planted"),
    ("symlink", "links/probe/data/leads-out"),
    ("read", "/proc/PID/environ"),
];

#[tokio::test(flavor = "multi_thread")]
async fn a_link_reaches_its_own_files_only() {
    let _alone = ALONE.lock().await;
    let level = host_level();
    let base = temp_dir("isolation");
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("wyrmd.json5"), "{}").unwrap();
    let env = broker(&base, CACHE).await;
    state(&env, "probe", "connected").await;
    state(&env, "other", "connected").await;
    let meta = isolation(&env, "probe", level).await;
    assert_eq!(attr(&meta, "grants"), Some(Value::Array(Vec::new())));
    let meta = isolation(&env, "other", level).await;
    assert_eq!(
        attr(&meta, "grants"),
        Some(names(&["serial ports of this host", "binding a TCP port"]))
    );
    let asks = Asks::new(&base);
    let d = &asks.data;

    // its own: read the token and the certificate, everything in `data`, names, the loopback
    std::fs::write(d.join("kept"), b"12345").unwrap();
    let own = [
        ("read", "links/probe/token"),
        ("read", "links/probe/ca.pem"),
        ("write", "links/probe/data/new"),
        ("rename", "links/probe/data/new"),
        ("truncate", "links/probe/data/kept"),
        ("remove", "links/probe/data/kept"),
        ("write", "links/probe/tmp/scratch"),
        ("resolve", "localhost:80"),
        ("read", "/dev/urandom"),
        ("exec", "/bin/sh"),
    ];
    let said = asks.does("probe", &own).await;
    let wrong: Vec<_> = own.iter().zip(&said).filter(|(_, s)| *s != "ok").collect();
    assert!(wrong.is_empty(), "its own is refused: {wrong:?}");
    assert!(d.join("new.renamed").is_file());

    // the token it has now is replaced as the broker does it, by a rename
    let token = asks.root.join("links/probe/token");
    let next = asks.root.join("links/probe/token.next");
    std::fs::copy(&token, &next).unwrap();
    std::fs::rename(&next, &token).unwrap();
    let own = [("read", "links/probe/token")];
    assert_eq!(asks.does("probe", &own).await, ["ok"]);

    let cache = asks.root.join("wasm-cache");
    assert_eq!(cache.exists(), level != Level::None);
    if level != Level::None {
        std::fs::write(cache.join("x"), "x").unwrap();
        let pid = std::fs::read_to_string(asks.root.join("links/other/data/pid")).unwrap();
        std::fs::create_dir_all(asks.root.join("packages/.wasm")).unwrap();
        let paths: Vec<(&str, String)> = REFUSED
            .iter()
            .map(|(op, p)| (*op, p.replace("PID", pid.trim())))
            .collect();
        let mut asked: Vec<(&str, &str)> = paths.iter().map(|(o, p)| (*o, p.as_str())).collect();
        // the memory of the broker: this process (the kernel's own checks may refuse it too)
        let memory = format!("/proc/{}/mem", std::process::id());
        let theirs = format!("/proc/{}/mem", pid.trim());
        asked.extend([("open_rw", memory.as_str()), ("open_rw", theirs.as_str())]);
        asked.push(("open_rw", "/dev/ptmx"));
        // only with bind rules (ABI 4)
        let binds = matches!(isolation::probe(Path::new(env!("CARGO_BIN_EXE_wyrmd"))),
            isolation::Kernel::Landlock { enforced, .. } if enforced >= 4);
        if binds {
            asked.push(("bind", "127.0.0.1:0"));
        }
        let said = asks.does("probe", &asked).await;
        let open: Vec<_> = asked
            .iter()
            .zip(&said)
            .filter(|(_, s)| *s != "PermissionDenied")
            .collect();
        assert!(open.is_empty(), "not refused: {open:?}");
        println!("refused at level {}: {}", level.name(), asked.len());
        assert!(!asks.root.join("packages/planted").exists());

        // the link that has the grants
        let given = [("open_rw", "/dev/ptmx"), ("bind", "127.0.0.1:0")];
        assert_eq!(asks.does("other", &given).await, ["ok", "ok"]);
        assert_eq!(
            asks.does("other", &[("read", "secrets.key")]).await,
            ["PermissionDenied"]
        );
    }
    env.stop().await;
    let _ = std::fs::remove_dir_all(&base);
}

/// The daemon itself, not a broker in the test's process: it starts its links through its own
/// binary, and its memory is closed to its user.
#[tokio::test(flavor = "multi_thread")]
async fn a_daemon_holds_its_links() {
    let level = host_level();
    let base = temp_dir("isolation-daemon");
    let data = base.join("data");
    let text = format!(
        r#"{{ site: "{SITE}", data_dir: "{}", {}
              listen: ["tcp/127.0.0.1:{}", "tls/127.0.0.1:{}"] }}"#,
        data.display(),
        seeded(&base, ""),
        free_port(),
        free_port()
    );
    let config = base.join("wyrmd.json5");
    std::fs::write(&config, text).unwrap();
    let mut daemon = std::process::Command::new(env!("CARGO_BIN_EXE_wyrmd"))
        .arg("-c")
        .arg(&config)
        .stdin(std::process::Stdio::null())
        .spawn()
        .unwrap();
    // the probe is there when it wrote its process id
    let pid = data.join("links/probe/data/pid");
    eventually("the probe runs", 60, || async {
        pid.exists().then_some(())
    })
    .await;
    let asks = Asks::new(&base);
    let own = [
        ("read", "links/probe/token"),
        ("write", "links/probe/data/new"),
    ];
    assert_eq!(asks.does("probe", &own).await, ["ok", "ok"]);
    let memory = format!("/proc/{}/mem", daemon.id());
    let environ = format!("/proc/{}/environ", daemon.id());
    let theirs = [
        ("read", "secrets.key"),
        ("read", "../wyrmd.json5"),
        ("open_rw", memory.as_str()),
        ("read", environ.as_str()),
    ];
    if level != Level::None {
        let said = asks.does("probe", &theirs).await;
        assert_eq!(said, ["PermissionDenied"; 4]);
    }
    let term = std::process::Command::new("kill")
        .arg(daemon.id().to_string())
        .status();
    assert!(term.unwrap().success());
    let ended = eventually("the daemon ends", 30, || {
        let ended = daemon.try_wait().unwrap();
        async move { ended }
    })
    .await;
    assert!(ended.success(), "{ended}");
    let _ = std::fs::remove_dir_all(&base);
}

/// The key of the compiled code comes on the standard input, from a file of root (ADR 0086). Only
/// root can make one; the daemon runs as another user. CI runs it with `sudo`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs root and Landlock: sudo <this binary> --ignored --exact the_key_comes_from_a_file_of_root"]
async fn the_key_comes_from_a_file_of_root() {
    use std::os::unix::fs::{chown, PermissionsExt};
    use std::os::unix::process::CommandExt;
    let id = |name| std::env::var(name).map_or(1000, |v| v.parse().unwrap());
    // who can come to the binary that cargo built
    let (user, group): (u32, u32) = (id("SUDO_UID"), id("SUDO_GID"));
    let root = std::process::Command::new("id").arg("-u").output().unwrap();
    assert_eq!(root.stdout, b"0\n", "run it as root");
    assert_ne!(user, 0, "SUDO_UID is root");
    assert_ne!(host_level(), Level::None, "the kernel has no Landlock");
    let key = temp_dir("isolation-key");
    std::fs::write(&key, format!("wyrm-wasm-cache-key/1\n{}", "k".repeat(32))).unwrap();
    // the owner of the file, the section, and whether there is a cache
    for (owner, section, kept) in [(0, CACHE, true), (user, CACHE, false), (0, "", false)] {
        std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600)).unwrap();
        chown(&key, Some(owner), None).unwrap();
        let base = temp_dir(&format!("isolation-key-{owner}"));
        let text = format!(
            r#"{{ site: "{SITE}", data_dir: "{}", {}
                  listen: ["tcp/127.0.0.1:{}", "tls/127.0.0.1:{}"] }}"#,
            base.join("data").display(),
            seeded(&base, section),
            free_port(),
            free_port()
        );
        let config = base.join("wyrmd.json5");
        std::fs::write(&config, text).unwrap();
        chown(&base, Some(user), Some(group)).unwrap();
        let daemon = std::process::Command::new(env!("CARGO_BIN_EXE_wyrmd"))
            .arg("-c")
            .arg(&config)
            .stdin(std::fs::File::open(&key).unwrap())
            .uid(user)
            .gid(group)
            .spawn()
            .map(Running)
            .unwrap();
        let pid = base.join("data/links/probe/data/pid");
        eventually("the probe runs", 60, || async {
            pid.exists().then_some(())
        })
        .await;
        assert_eq!(
            base.join("data/wasm-cache").exists(),
            kept,
            "owner {owner}, {section}"
        );
        // the broker has it no more, so nobody comes to it through the broker
        let fds = PathBuf::from(format!("/proc/{}/fd", daemon.0.id()));
        let stdin = std::fs::read_link(fds.join("0")).expect("needs CAP_SYS_PTRACE");
        assert_eq!(stdin, Path::new("/dev/null"));
        let mut open = std::fs::read_dir(&fds).unwrap().flatten();
        let left = open.any(|e| std::fs::read_link(e.path()).is_ok_and(|p| p == key));
        assert!(!left, "the file is still open");
        drop(daemon);
        let _ = std::fs::remove_dir_all(&base);
    }
    std::fs::remove_file(&key).unwrap();
}

/// The control: with the switch off the same program reads the broker's key. Without it a
/// probe that fails for another reason would pass the test above.
#[tokio::test(flavor = "multi_thread")]
async fn with_the_switch_off_it_reads_the_key() {
    let _alone = ALONE.lock().await;
    let base = temp_dir("isolation-off");
    let env = broker(
        &base,
        &format!(r#"{CACHE} link_isolation: {{ mode: "off" }}"#),
    )
    .await;
    state(&env, "probe", "connected").await;
    let meta = isolation(&env, "probe", Level::None).await;
    let why = format!("{:?}", attr(&meta, "reason"));
    assert!(why.contains("mode is off"), "{why}");
    let asks = Asks::new(&base);
    // nothing that the broker would run is kept beside such a link
    assert!(!asks.root.join("wasm-cache").exists());
    let said = asks
        .does("probe", &[("read", "secrets.key"), ("read", "pki/ca.key")])
        .await;
    assert_eq!(said, ["ok", "ok"]);
    env.stop().await;
    let _ = std::fs::remove_dir_all(&base);
}

/// `mode: "required"`: a link whose rules open the broker's own files does not start and says
/// why; the broker runs, and so does its other link where the kernel can hold it.
#[tokio::test(flavor = "multi_thread")]
async fn a_required_level_holds_the_link_not_the_broker() {
    let _alone = ALONE.lock().await;
    let level = host_level();
    let base = temp_dir("isolation-required");
    std::fs::create_dir_all(&base).unwrap();
    let extra = format!(
        r#"{CACHE} link_isolation: {{ mode: "required", extra: {{ probe: ["{}"] }} }}"#,
        base.display()
    );
    let env = broker(&base, &extra).await;
    state(&env, "probe", "failed").await;
    let meta = isolation(&env, "probe", Level::None).await;
    let why = format!("{:?}", attr(&meta, "reason"));
    let not_running = eventually("sys/not_running", 20, || async {
        let c = client_now(&env).await?;
        match last_val(&c, &format!("wy/{SITE}/sys/not_running")).await? {
            Value::Str(s) if s.contains("probe: ") => Some(s),
            _ => None,
        }
    })
    .await;
    assert!(
        not_running.contains("link_isolation.mode is required"),
        "{not_running}"
    );
    if level != Level::None {
        assert!(why.contains("only the broker may read"), "{why}");
        state(&env, "other", "connected").await;
    } else {
        state(&env, "other", "failed").await;
    }
    // it is not tried again and again
    tokio::time::sleep(Duration::from_secs(2)).await;
    state(&env, "probe", "failed").await;
    env.stop().await;

    // `best_effort`: the same link runs, and the node says `none`
    let extra = extra.replace(r#"mode: "required""#, r#"mode: "best_effort""#);
    let env = broker(&base, &extra).await;
    state(&env, "probe", "connected").await;
    isolation(&env, "probe", Level::None).await;
    assert!(!base.join("data/wasm-cache").exists());
    env.stop().await;
    let _ = std::fs::remove_dir_all(&base);
}

/// The compiled code of a component (ADR 0086): kept by the first start, used by the second,
/// gone with its package.
#[tokio::test(flavor = "multi_thread")]
async fn compiled_code_is_kept_between_starts() {
    let _alone = ALONE.lock().await;
    use std::os::unix::fs::MetadataExt;
    let level = host_level();
    let base = temp_dir("isolation-code");
    let dir = base.join("data/wasm-cache");
    let kept = || -> Vec<PathBuf> {
        let all = std::fs::read_dir(&dir).into_iter().flatten().flatten();
        all.map(|e| e.path()).collect()
    };
    // the one file, once it has its name: it is written under another (`.tmp-…`) and renamed
    let one = || async {
        match kept().as_slice() {
            [one] if !one.file_name()?.to_str()?.starts_with(".tmp-") => {
                std::fs::metadata(one).ok().map(|m| (one.clone(), m.ino()))
            }
            _ => None,
        }
    };
    let env = broker(&base, CACHE).await;
    let links = format!("wy/{SITE}/sys/links");
    let args = Value::Map(
        [
            ("name".to_owned(), Value::from("w1")),
            ("wasm".to_owned(), Value::Bytes(guests::tcp_ping())),
        ]
        .into(),
    );
    let c = env.client().await;
    c.invoke_one(&links, "install_wasm", args).await.unwrap();
    state(&env, "w1", "connected").await;
    if level == Level::None {
        assert!(!dir.exists());
        env.stop().await;
        let _ = std::fs::remove_dir_all(&base);
        return;
    }
    let first = eventually("the code is kept", 20, one).await;
    env.stop().await;

    let env = broker(&base, CACHE).await;
    state(&env, "w1", "connected").await;
    // compiled again it would be a new file, written behind the start
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(one().await, Some(first));

    let c = env.client().await;
    let none = || Value::Map(Default::default());
    c.invoke_one(&format!("{links}/w1"), "remove", none())
        .await
        .unwrap();
    let package = format!("wy/{SITE}/sys/packages/w1");
    eventually("the package is removed", 20, || async {
        let c = client_now(&env).await?;
        c.invoke_one(&package, "remove", none()).await.ok()
    })
    .await;
    eventually("its code is removed", 20, || async {
        kept().is_empty().then_some(())
    })
    .await;
    env.stop().await;
    let _ = std::fs::remove_dir_all(&base);
}
