//! A broker as it is released (ADR 0083): the core and `agent`, no links and no apps compiled
//! in. Run: `cargo test -p wyrmd --no-default-features --features release --test released`.
//! In any other build this file holds no test.

#![cfg(not(any(
    feature = "mock",
    feature = "modbus",
    feature = "scheduler",
    feature = "dql",
    feature = "alarm"
)))]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failed step fails the test"
)]

mod e2e_support;
use e2e_support::*;
use wyrm_core::Value;

const LINKS: &str = r#"
    packages: { repository: "" },
    dql: { enabled: false },
    links: { m: { driver: "mock" }, plc: { driver: "modbus" } }"#;

/// Without any package the broker runs, and names each link and app that does not, with what
/// to do.
#[tokio::test(flavor = "multi_thread")]
async fn a_released_broker_runs_without_its_packages() {
    let env = Env::start("released", LINKS).await;
    let c = env.client().await;
    let said = eventually("sys/not_running", 20, || async {
        match last_val(&c, &format!("wy/{SITE}/sys/not_running")).await {
            Some(Value::Str(s)) if !s.is_empty() => Some(s),
            _ => None,
        }
    })
    .await;
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines.len(), 4, "{said}");
    for (line, what) in [
        "alarm: driver alarm runs from the package alarm",
        "m: driver mock is not in this build",
        "plc: driver modbus runs from the package modbus",
        "scheduler: driver scheduler runs from the package scheduler",
    ]
    .iter()
    .enumerate()
    .map(|(i, w)| (lines[i], w))
    {
        assert!(line.starts_with(what), "{said}");
    }
    // `failed`, the last of the states of a link
    for id in ["m", "plc"] {
        eventually("the state failed", 20, || async {
            let v = last_val(&c, &format!("wy/{SITE}/sys/links/{id}/state")).await?;
            (v == Value::UInt(5)).then_some(())
        })
        .await;
    }
    env.stop().await;
}

/// The binary says in its text what build it is, for the check of the image build.
#[test]
fn the_binary_says_that_its_links_are_packages() {
    let bin = std::fs::read(env!("CARGO_BIN_EXE_wyrmd")).unwrap();
    let has = |text: &[u8]| bin.windows(text.len()).any(|w| w == text);
    assert!(has(b"wyrmd build: links from packages"));
    assert!(!has(b"wyrmd build: links built in"));
}

/// `wyrmd check` names the same.
#[test]
fn a_check_of_a_released_broker_names_what_is_missing() {
    let dir = temp_dir("released-check");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("wyrmd.json5");
    let data = dir.join("data");
    let text = format!(
        r#"{{ site: "s", data_dir: "{}", listen: ["tcp/127.0.0.1:7447"], {LINKS} }}"#,
        data.display()
    );
    std::fs::write(&file, text).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_wyrmd"))
        .arg("-c")
        .arg(&file)
        .arg("check")
        .output()
        .unwrap();
    let said = String::from_utf8([out.stdout, out.stderr].concat()).unwrap();
    assert!(
        out.status.success() && said.contains("ok, 4 warning"),
        "{said}"
    );
    for what in [
        "links.m: ",
        "alarm not running",
        "plc not running",
        "scheduler not running",
    ] {
        assert!(said.contains(what), "{what}: {said}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The backup of a link with a driver that was built in is restored onto the package of that
/// driver, as a new link and over the link it was made of.
#[tokio::test(flavor = "multi_thread")]
async fn a_backup_with_a_built_in_driver_is_restored_onto_its_package() {
    let dir = temp_dir("released-restore");
    let fields = format!(
        r#"{NO_APPS} packages: {{ repository: "" }}, links: {{ plc: {{ driver: "modbus" }} }},"#
    );
    // no package yet: the stored driver is `modbus`, as an older broker wrote it
    let env = Env::start_in(&dir, &fields).await;
    let c = env.client().await;
    let links = format!("wy/{SITE}/sys/links");
    let made = c
        .invoke_one(&format!("{links}/plc"), "backup", args_map(&[]))
        .await
        .unwrap();
    let id = backup_id(made);
    backup_done(&env, &id).await;
    let file = download_backup(&c, &id, 16 << 20).await;
    let restore = async |c: &wyrm_client::WyrmClient, accept: bool| {
        let args = args_map(&[
            ("file", Value::Bytes(file.clone())),
            ("id", "copy".into()),
            ("accept", Value::Bool(accept)),
        ]);
        install_outcome(c.invoke_one(&links, "install_backup", args).await.unwrap())
    };
    let (ok, said) = restore(&c, true).await;
    assert!(
        !ok && said.contains("runs from the package modbus"),
        "{said}"
    );
    drop(c);
    env.stop().await;

    let least = &wyrm_admin::official::embedded()
        .by_driver("modbus")
        .unwrap()
        .version;
    let files = dir.join("package-files");
    std::fs::create_dir_all(&files).unwrap();
    std::fs::write(
        files.join("modbus.zip"),
        driver_package("modbus", least, "", "modbus"),
    )
    .unwrap();
    let env = Env::start_in(&dir, &fields).await;
    let c = slow_client(&env).await;
    // it was in the broker; as a process it needs ports, and that is shown (ADR 0085)
    let (ok, said) = restore(&c, false).await;
    assert!(
        !ok && said.contains("serial ports of this host; binding a TCP port"),
        "{said}"
    );
    // over the link it made there is nothing new to accept
    for (what, accept) in [("installed", true), ("replaced", false)] {
        let (ok, said) = restore(&c, accept).await;
        assert!(ok && said.contains(&format!("link copy {what}")), "{said}");
        let def = env.ctl.registry().links["copy"].clone();
        assert_eq!(
            (def.driver.as_str(), def.mode.name()),
            ("pkg:modbus", "process")
        );
    }
    env.stop().await;
}

/// Answers each GET of `files` (path, body) on loopback, 404 for the rest; its base URL.
fn served(files: Vec<(&'static str, Vec<u8>)>) -> String {
    use std::io::{BufRead as _, Write as _};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for c in l.incoming() {
            let mut c = c.unwrap();
            let head: Vec<String> = std::io::BufReader::new(c.try_clone().unwrap())
                .lines()
                .map(Result::unwrap)
                .take_while(|l| !l.is_empty())
                .collect();
            let path = head[0].split(' ').nth(1).unwrap();
            let (status, body) = files
                .iter()
                .find(|(p, _)| *p == path)
                .map_or(("404 Not Found", &[][..]), |(_, b)| ("200 OK", &b[..]));
            let n = body.len();
            let head =
                format!("HTTP/1.1 {status}\r\ncontent-length: {n}\r\nconnection: close\r\n\r\n");
            c.write_all(head.as_bytes()).unwrap();
            c.write_all(body).unwrap();
        }
    });
    base
}

/// The state of a broker that ran in `dir` with `fields`, copied as an update copies it.
async fn copied_state(dir: &std::path::Path, fields: &str) -> std::path::PathBuf {
    let data = dir.join("data");
    Env::start_in(&data, fields).await.stop().await;
    let copy = dir.join("copy");
    std::fs::create_dir_all(copy.join("state")).unwrap();
    std::fs::copy(data.join("state.key"), copy.join("state.key")).unwrap();
    for f in std::fs::read_dir(data.join("state")).unwrap() {
        let f = f.unwrap();
        std::fs::copy(f.path(), copy.join("state").join(f.file_name())).unwrap();
    }
    copy
}

/// `wyrmd check --state <dir>/copy` with `fields` in the config: whether it passed, and what
/// it said.
fn check_state(dir: &std::path::Path, fields: &str) -> (bool, String) {
    let file = dir.join("wyrmd.json5");
    let data = dir.join("data");
    let text = format!(
        r#"{{ site: "{SITE}", data_dir: "{}", listen: ["tcp/127.0.0.1:7447"], {fields} }}"#,
        data.display()
    );
    std::fs::write(&file, text).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_wyrmd"))
        .arg("-c")
        .arg(&file)
        .args(["check", "--state"])
        .arg(dir.join("copy"))
        .output()
        .unwrap();
    let said = String::from_utf8([out.stdout, out.stderr].concat()).unwrap();
    (out.status.success(), said)
}

const NO_APPS: &str =
    "scheduler: { enabled: false }, dql: { enabled: false }, alarm: { enabled: false },";

/// The check of an update refuses a state with a link whose driver is nowhere.
#[tokio::test(flavor = "multi_thread")]
async fn a_check_of_a_state_refuses_an_unknown_driver() {
    let dir = temp_dir("released-unknown");
    let fields = format!(
        r#"{NO_APPS} packages: {{ repository: "" }}, links: {{ m: {{ driver: "mock" }} }}"#
    );
    copied_state(&dir, &fields).await;
    let (ok, said) = check_state(&dir, &fields);
    assert!(!ok && said.contains("no driver for these links"), "{said}");
    assert!(said.contains("m (mock)"), "{said}");
}

/// The check of an update passes only when every package is here, whatever was fetched.
#[tokio::test(flavor = "multi_thread")]
async fn a_check_of_a_state_refuses_a_package_it_cannot_have() {
    let least = &wyrm_admin::official::embedded()
        .by_driver("modbus")
        .unwrap()
        .version;
    let zip = driver_package("modbus", least, "", "modbus");
    let key = ed25519_dalek::SigningKey::from_bytes(&[7; 32]);
    let index = |min_broker: &str| {
        let list = serde_json::json!([{
            "name": "modbus", "version": least, "description": "", "kind": "process",
            "wyrm_link": wyrm_link_sdk::LINK_PROTOCOL, "min_broker": min_broker,
            "assets": { wyrm_admin::packages::platform(): {
                "url": "m.zip", "sha256": wyrm_core::hex::sha256_hex(&zip) } },
        }])
        .to_string()
        .into_bytes();
        let sig = wyrm_admin::release::sign_links_index(&list, 1, "", "", &key).unwrap();
        (list, sig)
    };
    let ((new, new_sig), (good, good_sig)) = (index("99.0.0"), index("0.1.0"));
    let base = served(vec![
        ("/new.json", new),
        ("/new.json.sig", new_sig),
        ("/good.json", good),
        ("/good.json.sig", good_sig),
        ("/m.zip", zip.clone()),
    ]);
    let fields = |repository: &str| {
        format!(
            r#"{NO_APPS} packages: {{ repository: "{repository}" }},
               updates: {{ keys: ["{}"] }}, links: {{ plc: {{ driver: "modbus" }} }}"#,
            hex::encode(key.verifying_key().to_bytes())
        )
    };
    let dir = temp_dir("released-refused");
    copied_state(&dir, &fields("")).await;
    for (repository, why) in [
        (String::new(), "packages.repository is empty"),
        (format!("{base}/none.json"), "HTTP 404"),
        (format!("{base}/new.json"), "it needs wyrmd 99.0.0 or newer"),
    ] {
        let (ok, said) = check_state(&dir, &fields(&repository));
        assert!(!ok && said.contains(why), "{repository}: {said}");
        // an update shows the end of what is said, and the names are there
        let last = format!("Missing for {}: modbus", wyrm_admin::packages::platform());
        assert!(
            said.trim_end_matches(['"', '\n']).ends_with(&last),
            "{said}"
        );
    }
    let (ok, said) = check_state(&dir, &fields(&format!("{base}/good.json")));
    assert!(ok, "{said}");
}
