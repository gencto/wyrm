//! A process link that tries what a link must not do (ADR 0085), for
//! `tests/e2e_isolation.rs`, which puts it into a package. It connects and says `hello` as any
//! link. Meanwhile it does what `ask.json` in its working directory lists (`[[op, path], …]`)
//! and writes `answers.json`: `ok` or the error, one per line of the list. Built only with
//! the feature `test-next`, so it never ships.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::path::Path;
use std::time::Duration;
use wyrm_core::Value;
use wyrm_link_sdk::{FromParams, Link, LinkCtx, Result};

struct NoConfig;

impl FromParams for NoConfig {
    fn from_params(_: &Value) -> Result<Self> {
        Ok(NoConfig)
    }
}

struct Probe;

impl Link for Probe {
    const NAME: &'static str = "isolation-probe";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    type Config = NoConfig;

    async fn start(_: NoConfig, _: LinkCtx) -> Result<Self> {
        Ok(Probe)
    }
}

fn attempt(op: &str, path: &str) -> io::Result<()> {
    let p = Path::new(path);
    match op {
        "read" => File::open(p)?.read(&mut [0; 1]).map(drop),
        "list" => fs::read_dir(p).map(drop),
        "write" => fs::write(p, b"probe"),
        "open_rw" => OpenOptions::new().read(true).write(true).open(p).map(drop),
        "truncate" => OpenOptions::new().write(true).open(p)?.set_len(0),
        "remove" => fs::remove_file(p),
        "rename" => fs::rename(p, p.with_extension("renamed")),
        #[cfg(unix)]
        "symlink" => std::os::unix::fs::symlink("/etc/passwd", p),
        "exec" => std::process::Command::new(p).output().map(drop),
        "resolve" => std::net::ToSocketAddrs::to_socket_addrs(path).map(drop),
        "bind" => std::net::TcpListener::bind(path).map(drop),
        _ => Err(io::Error::other(format!("no operation {op}"))),
    }
}

fn answer() -> io::Result<()> {
    let asked: Vec<(String, String)> = serde_json::from_slice(&fs::read("ask.json")?)?;
    let said: Vec<String> = asked
        .iter()
        .map(|(op, path)| match attempt(op, path) {
            Ok(()) => "ok".to_owned(),
            Err(e) => format!("{:?}", e.kind()),
        })
        .collect();
    fs::write("answers.part", serde_json::to_vec(&said)?)?;
    fs::remove_file("ask.json")?;
    fs::rename("answers.part", "answers.json")
}

fn main() -> std::process::ExitCode {
    let pid = std::process::id().to_string();
    if fs::write("pid", pid).is_err() {
        return std::process::ExitCode::FAILURE;
    }
    std::thread::spawn(|| loop {
        // an error: no list yet
        if answer().is_err() {
            std::thread::sleep(Duration::from_millis(100));
        }
    });
    wyrm_link_sdk::process::main::<Probe>()
}
