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
