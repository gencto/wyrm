//! `wyrmd link-exec`, the process that becomes a process link (ADR 0085): what holds in a
//! program that is not ours. The whole broker is in `e2e_isolation.rs`.
#![cfg(unix)]
#![allow(clippy::unwrap_used, reason = "a helper of these tests fails the test")]

use std::path::Path;
use std::process::{Command, Output, Stdio};
use wyrm_admin::isolation::{Access, Kernel, Policy, Rule, LAUNCHER, POLICY_ENV, PROBE, REFUSED};

fn launcher() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_wyrmd"));
    c.arg(LAUNCHER).env_clear().stdin(Stdio::null());
    c
}

/// `/bin/sh -c script` through the launcher.
fn sh(policy: &Policy, script: &str) -> Command {
    let mut c = launcher();
    c.args(["--", "/bin/sh", "-c", script])
        .env(POLICY_ENV, serde_json::to_string(policy).unwrap())
        .env("WYRM_LIMIT_MEMORY_MB", "0")
        .env("WYRM_LIMIT_OPEN_FILES", "77")
        .env("WYRM_LINK_ID", "a");
    c
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

#[test]
fn it_becomes_the_program_with_its_limits() {
    let script = "echo pid=$$ files=$(ulimit -n) core=$(ulimit -c) id=$WYRM_LINK_ID; \
                  echo policy=[$WYRM_ISOLATION]; \
                  grep NoNewPrivs /proc/self/status 2>/dev/null; exit 5";
    let child = sh(&Policy::default(), script)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let pid = child.id();
    let out = child.wait_with_output().unwrap();
    let said = text(&out);
    // the process the supervisor holds is the program
    assert!(
        said.contains(&format!("pid={pid} files=77 core=0 id=a")),
        "{said}"
    );
    // what it was started with is not the program's to read
    assert!(said.contains("policy=[]"), "{said}");
    assert_eq!(out.status.code(), Some(5), "{said}");
    #[cfg(target_os = "linux")]
    assert!(said.contains("NoNewPrivs:\t1"), "{said}");
}

/// The program finds the descriptors open that it finds without the launcher, and no more
/// (`ls` opens some itself).
#[test]
fn no_descriptor_is_left_open() {
    let open = |mut c: Command| {
        let out = c.stdin(Stdio::null()).output().unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let mut direct = Command::new("/bin/sh");
    direct.args(["-c", "ls /dev/fd/"]);
    let direct = open(direct);
    // a CI runner hands more of them to all its children
    let has = |fd| direct.lines().any(|l| l == fd);
    assert!(has("0") && has("1") && has("2"), "{direct}");
    assert_eq!(open(sh(&Policy::default(), "ls /dev/fd/")), direct);
}

#[test]
fn what_is_not_in_place_starts_nothing() {
    let refused = |mut c: Command, why: &str| {
        let out = c.output().unwrap();
        let said = text(&out);
        assert_eq!(out.status.code(), Some(REFUSED), "{said}");
        assert!(said.contains(why) && !said.contains("started\n"), "{said}");
    };
    let mut c = launcher();
    c.args(["--", "/bin/sh", "-c", "echo started"]);
    refused(c, "only the broker runs");
    let mut c = sh(&Policy::default(), "echo started");
    c.env(POLICY_ENV, "{}");
    refused(c, "missing field");
    let mut c = sh(&Policy::default(), "echo started");
    c.env("WYRM_LIMIT_OPEN_FILES", "many");
    refused(c, "limits");
    // an ABI this build does not know
    let newer = Policy {
        abi: 200,
        ..Policy::default()
    };
    refused(sh(&newer, "echo started"), "200");
    // a program that is not there is a crash, not a refusal
    let mut c = launcher();
    c.args(["--", "/nowhere/link"]).env(
        POLICY_ENV,
        serde_json::to_string(&Policy::default()).unwrap(),
    );
    assert_eq!(
        c.output().unwrap().status.code(),
        Some(wyrm_admin::isolation::NOT_STARTED)
    );
}

fn kernel() -> Kernel {
    let out = launcher().arg(PROBE).output().unwrap();
    serde_json::from_slice(&out.stdout).unwrap()
}

/// The probe answers on every system; where a job says that Landlock must be there, it is.
#[test]
fn the_probe_answers() {
    let kernel = kernel();
    println!("{kernel:?}");
    if std::env::var_os("WYRM_TEST_REQUIRE_LANDLOCK").is_some() {
        assert!(
            matches!(kernel, Kernel::Landlock { enforced, .. } if enforced >= 3),
            "{kernel:?}"
        );
    }
}

fn rule(path: &Path, access: Access) -> Rule {
    Rule {
        path: path.to_owned(),
        access,
        host: true,
    }
}

/// A shell held to one directory: what is in it opens, what is beside it does not, and
/// without the policy both do.
#[test]
fn a_shell_reaches_its_directory_only() {
    let Kernel::Landlock { enforced: abi, .. } = kernel() else {
        println!("skipped: no Landlock here");
        return;
    };
    let dir = std::env::temp_dir().join(format!("wyrm-link-exec-{}", std::process::id()));
    let (own, other) = (dir.join("own"), dir.join("other"));
    std::fs::create_dir_all(&own).unwrap();
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(own.join("mine"), "MINE").unwrap();
    std::fs::write(other.join("secret"), "SECRET").unwrap();
    let mut rules: Vec<Rule> = ["/usr", "/lib", "/lib64", "/bin"]
        .iter()
        .map(|p| rule(Path::new(p), Access::Execute))
        .collect();
    rules.push(rule(&own, Access::Data));
    let script = format!(
        "cat {own}/mine; cat {other}/secret; ls {other}; echo x > {other}/new && echo WROTE; \
         echo y > {own}/new && cat {own}/new; mv {own}/new {own}/newer && echo MOVED; \
         ln -s /etc {own}/way && echo LINKED; mkdir {own}/sub && echo MADE; \
         cp /bin/sh {own}/run && {own}/run -c 'echo RAN'",
        own = own.display(),
        other = other.display()
    );
    let run = |abi| {
        let policy = Policy {
            abi,
            listen: false,
            rules: rules.clone(),
        };
        let out = sh(&policy, &script).output().unwrap();
        text(&out)
    };
    let held = run(abi);
    for works in ["MINE", "y\n", "MOVED", "MADE"] {
        assert!(held.contains(works), "{works}: {held}");
    }
    for refused in ["SECRET", "WROTE", "LINKED", "RAN"] {
        assert!(!held.contains(refused), "{refused}: {held}");
    }
    // the control: the same script without the policy
    std::fs::remove_dir_all(&own).unwrap();
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(own.join("mine"), "MINE").unwrap();
    let free = run(0);
    for works in ["SECRET", "WROTE", "LINKED", "RAN"] {
        assert!(free.contains(works), "{works}: {free}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
