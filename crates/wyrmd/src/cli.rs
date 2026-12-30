//! The command line of `wyrmd` (`src/main.rs` calls [`main`]).

#![allow(
    clippy::print_stdout,
    reason = "the command line: what a subcommand prints is its result"
)]

mod link_exec;

use crate::{Config, Daemon, Error};
use clap::{Parser, Subcommand};
use std::process::ExitCode;
use wyrm_admin::audit::AuditOp;

#[derive(Parser, Debug)]
#[command(version, about = "WYRM broker")]
struct Args {
    /// Path to wyrmd.json5.
    #[arg(short, long, default_value = "wyrmd.json5", global = true)]
    config: std::path::PathBuf,
    #[command(subcommand)]
    cmd: Option<Cmd>,
}

#[derive(Subcommand, Debug)]
enum Cmd {
    /// Validate the config and exit: refused is what a start refuses; a link, or a node of a
    /// link, that would not run is a line `warning: …`. With `--state`, also open every
    /// control-plane store of that directory (a copy of a broker's state,
    /// laid out as a data_dir) with this binary: what a broker runs a newer
    /// version with before it updates to it (ADR 0048).
    Check {
        #[arg(long)]
        state: Option<std::path::PathBuf>,
    },
    /// Print what this binary is as JSON: version, target, the SCHEMA of
    /// each control-plane store, the replication protocol (no wyrmd.json5).
    ReleaseInfo,
    /// Make a one-time setup code for the first admin (ADR 0051 §3): print the code on
    /// the first line and its hash (64 hex digits) on the second, nothing else (no
    /// wyrmd.json5). The hash goes into the file `gateway.setup_file` names; the code is
    /// what the person types in Studio. Keep the code secret, and keep the hash like a
    /// secret of the image: whoever holds it can prove a CA to a client that has the
    /// code (`/api/info` `setup_proof`).
    SetupCode,
    /// Before every start of a broker that updates itself (the unit's
    /// ExecStartPre, run as <prefix>/bin/wyrmd-guard): take back an update
    /// whose trial failed (ADR 0048).
    UpdateGuard,
    /// For a unit that keeps <prefix>/bin away from the broker's user: run
    /// as root after update-guard (`ExecStartPre=+`), it makes the guard
    /// the verified binary of the current version.
    GuardRefresh,
    /// Make the install layout of a broker that updates itself in PREFIX
    /// from this binary and the app packages beside it (scheduler.zip,
    /// dql.zip, alarm.zip of the archive): versions/<version>/, current,
    /// bin/wyrmd-guard (no wyrmd.json5).
    InstallLayout { prefix: std::path::PathBuf },
    /// Release tooling: pack, describe, index and sign a wyrmd release
    /// (ADR 0048; `packaging/wyrmd`). No wyrmd.json5.
    #[command(subcommand)]
    Release(crate::update::ReleaseCmd),
    /// Create the site CA if it does not exist, issue the certificates of
    /// the sites in `peers.downstream` (`data_dir/peers/<site>/broker.{pem,key}`,
    /// ADR 0015) and print the path of the CA certificate: the files to
    /// give to those sites (`peers.upstream` `ca`, `cert`, `key`).
    /// `wyrmd ca fingerprint` prints the certificate code instead.
    Ca {
        #[command(subcommand)]
        cmd: Option<CaCmd>,
    },
    /// Write the WAL head anchors (state_anchor_dir) from the current
    /// stores, after moving or creating that directory. Run with wyrmd
    /// stopped, only on stores you trust.
    InitAnchors,
    /// Check every control-plane store offline (CRC, HMAC chain, anchors)
    /// without changing it; wyrmd must be stopped. Exit code 1 on a problem.
    Verify,
    /// Host one driver as a supervised link process (started by wyrmd).
    Link { driver: String },
    /// Gateway users (wyrmd stopped; passwords are read from stdin).
    #[command(subcommand)]
    User(UserCmd),
    /// The site's key bundle for a warm standby (ADR 0036): export it on
    /// the active broker, import it into the standby's empty data_dir. The
    /// passphrase comes from WYRM_KEYS_PASSPHRASE, else from stdin.
    #[command(subcommand)]
    Keys(KeysCmd),
    /// The lease arbiter of a standby pair (ADR 0036), on a third host:
    /// `issue` its files on a broker of the pair, `serve` them there.
    #[command(subcommand)]
    Arbiter(ArbiterCmd),
}

#[derive(Subcommand, Debug)]
enum CaCmd {
    /// Print the certificate code of the CA the gateway's certificate chains to (ADR
    /// 0050): what Studio's Trust screen shows and the `fp` of the gateway's announce.
    /// Creates nothing.
    Fingerprint,
}

#[derive(Subcommand, Debug)]
enum ArbiterCmd {
    /// Write an arbiter's directory from this broker's site CA: ca.pem,
    /// arbiter.{pem,key} for HOST (the name or IPv4 address the brokers
    /// dial in standby.arbiter) and the site name.
    Issue {
        #[arg(long)]
        host: String,
        #[arg(long)]
        out: std::path::PathBuf,
    },
    /// Serve the lease of the site whose files are in DIR (no wyrmd.json5).
    Serve {
        #[arg(long)]
        dir: std::path::PathBuf,
        /// Address to listen on, e.g. 0.0.0.0:7450.
        #[arg(long)]
        listen: String,
    },
}

#[derive(Subcommand, Debug)]
enum KeysCmd {
    /// Write the sealed bundle of this broker's keys to a file.
    Export { out: std::path::PathBuf },
    /// Read a bundle into this broker's data_dir (none of its files may exist yet).
    Import { file: std::path::PathBuf },
}

#[derive(Subcommand, Debug)]
enum UserCmd {
    /// Users with roles and state.
    List,
    /// Add a user; the password is read from stdin.
    Add {
        name: String,
        /// Comma-separated roles (viewer, operator, engineer, admin, …).
        #[arg(long, value_delimiter = ',', required = true)]
        roles: Vec<String>,
    },
    /// Set a new password (from stdin); ends the user's sessions.
    Passwd {
        name: String,
    },
    /// Replace the roles.
    Roles {
        name: String,
        #[arg(value_delimiter = ',', required = true)]
        roles: Vec<String>,
    },
    /// Disable (ends sessions) or enable a user.
    Disable {
        name: String,
    },
    Enable {
        name: String,
    },
    Remove {
        name: String,
    },
}

/// One line from stdin, without the line end; never echoed or logged.
fn read_password() -> Result<zeroize::Zeroizing<String>, Error> {
    let mut pw = zeroize::Zeroizing::new(String::new());
    std::io::stdin().read_line(&mut pw)?;
    let trimmed = zeroize::Zeroizing::new(pw.trim_end_matches(['\r', '\n']).to_owned());
    if trimmed.is_empty() {
        return Err("empty password on stdin".into());
    }
    Ok(trimmed)
}

fn user_cmd(cfg: &Config, cmd: UserCmd) -> Result<(), Error> {
    let ua = crate::UserAdmin::open(cfg)?;
    let gw = ua.gateway();
    match cmd {
        UserCmd::List => {
            for (name, roles, disabled) in gw.list_users() {
                let state = if disabled { "disabled" } else { "active" };
                println!("{name:<24} {state:<9} {}", roles.join(","));
            }
            return Ok(());
        }
        UserCmd::Add { name, roles } => {
            let pw = read_password()?;
            gw.add_user(&name, &pw, roles.clone())?;
            ua.record(
                AuditOp::User,
                &name,
                &format!("add roles={}", roles.join(",")),
            )?;
        }
        UserCmd::Passwd { name } => {
            let pw = read_password()?;
            gw.set_password(&name, &pw)?;
            ua.record(AuditOp::User, &name, "password")?;
        }
        UserCmd::Roles { name, roles } => {
            gw.set_roles(&name, roles.clone())?;
            ua.record(AuditOp::User, &name, &format!("roles={}", roles.join(",")))?;
        }
        UserCmd::Disable { name } => {
            gw.set_disabled(&name, true)?;
            ua.record(AuditOp::User, &name, "disabled")?;
        }
        UserCmd::Enable { name } => {
            gw.set_disabled(&name, false)?;
            ua.record(AuditOp::User, &name, "enabled")?;
        }
        UserCmd::Remove { name } => {
            gw.remove_user(&name)?;
            ua.record(AuditOp::User, &name, "remove")?;
        }
    }
    println!("ok");
    Ok(())
}

/// Run `wyrmd` with the arguments of this process. `test`: a build that
/// says it is another version (the update tests' second binary); `wyrmd`
/// passes `None`.
pub fn main(test: Option<crate::update::TestBuild>) -> Result<ExitCode, Error> {
    // before anything else: this process becomes a link (ADR 0085)
    if let Some(code) = link_exec::asked() {
        return Ok(code);
    }
    wyrm_admin::release::set_identity(crate::update::identity(test.as_ref()));
    #[cfg(feature = "test-next")]
    if let Some(s) = test.as_ref().and_then(|t| t.stall) {
        crate::selfcheck::STALL.get_or_init(|| s);
    }
    let mut args = Args::parse();
    if matches!(args.cmd, Some(Cmd::Release(_))) {
        let Some(Cmd::Release(cmd)) = args.cmd.take() else {
            return Ok(ExitCode::SUCCESS);
        };
        return crate::update::release_cmd(cmd).map(|()| ExitCode::SUCCESS);
    }
    match &args.cmd {
        Some(Cmd::ReleaseInfo) => {
            println!(
                "{}",
                serde_json::to_string(wyrm_admin::release::identity()).map_err(|e| e.to_string())?
            );
            return Ok(ExitCode::SUCCESS);
        }
        Some(Cmd::SetupCode) => {
            // before the log subscriber: nothing but the two lines on stdout
            let (code, hash) =
                wyrm_gateway::setup::new_code().map_err(|e| format!("setup code: {e}"))?;
            let code = zeroize::Zeroizing::new(code);
            println!("{}\n{}", code.as_str(), wyrm_core::hex::encode(hash));
            return Ok(ExitCode::SUCCESS);
        }
        Some(Cmd::InstallLayout { prefix }) => {
            let me = &wyrm_admin::release::identity().version;
            // as text: `main` prints the error with `Debug`
            let l = wyrm_admin::release::Layout::install(
                prefix,
                &std::env::current_exe()?,
                me,
                &Config::unbuilt_apps(),
            )
            .map_err(|e| e.to_string())?;
            println!(
                "ExecStartPre={} -c <wyrmd.json5> update-guard\nExecStart={} -c <wyrmd.json5>",
                l.guard().display(),
                l.current().join(wyrm_admin::release::BIN).display()
            );
            return Ok(ExitCode::SUCCESS);
        }
        _ => {}
    }
    // Text on stdout as before, plus the ring and level behind sys/get_log
    // and sys/log_level.
    wyrm_admin::logs::install();
    if !wyrm_malloc::return_large_buffers() {
        tracing::debug!("the allocator keeps large buffers");
    }
    if matches!(args.cmd, Some(Cmd::Link { .. })) {
        // Before the runtime: no_new_privs reaches only threads created
        // after it (wyrm_link_sdk::limits).
        wyrm_link_sdk::limits::apply_from_env()?;
    }
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    // A runtime whose workers are all blocked never ends `run`: the self-check then ends the
    // process from here, past it.
    let (ends, end) = std::sync::mpsc::channel();
    crate::selfcheck::END.set(ends.clone()).ok();
    std::thread::Builder::new().spawn(move || {
        // on a thread with known stack bounds (musl: see `run_on_big_stack`); a panic goes on
        // in `main`
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            wyrm_link_sdk::process::run_on_big_stack(move || rt.block_on(run(args)))
                .map_err(|e| format!("cannot start the runtime thread: {e}"))?
        }));
        ends.send(End::Returned(r)).ok();
    })?;
    match end.recv()? {
        End::Returned(Ok(r)) => r,
        End::Returned(Err(p)) => std::panic::resume_unwind(p),
        End::Dead => Ok(ExitCode::from(crate::selfcheck::EXIT)),
    }
}

/// How the command line ends.
pub(crate) enum End {
    /// `run` returned, or panicked.
    Returned(std::thread::Result<Result<ExitCode, Error>>),
    /// The self-check found the router dead.
    Dead,
}

async fn run(args: Args) -> Result<ExitCode, Error> {
    if let Some(Cmd::Link { driver }) = &args.cmd {
        return crate::run_link(driver).await.map(|()| ExitCode::SUCCESS);
    }
    if let Some(Cmd::Arbiter(ArbiterCmd::Serve { dir, listen })) = &args.cmd {
        return crate::arbiter::serve(dir, listen, async {
            stop_signal().await;
            tracing::info!("stopping");
        })
        .await
        .map(|()| ExitCode::SUCCESS);
    }
    if matches!(args.cmd, Some(Cmd::UpdateGuard | Cmd::GuardRefresh)) {
        // the unit gives it the standard input of the broker
        link_exec::keep_memory_private();
        crate::code_cache::let_go_of_stdin()?;
    }
    let text = std::fs::read_to_string(&args.config)
        .map_err(|e| format!("{}: {e}", args.config.display()))?;
    let mut cfg = Config::from_json5(&text)?;
    cfg.config_file = Some(args.config.clone());
    match args.cmd {
        Some(Cmd::Check { state }) => {
            for line in crate::isolation::check(&cfg, &own_exe()?, state.is_some())? {
                println!("{line}");
            }
            if let Some(dir) = state {
                let started = std::time::Instant::now();
                for line in crate::update::check_state(&dir)? {
                    println!("{line}");
                }
                crate::update::bring_packages(&cfg, &dir, started).await?;
            }
            let wrong = crate::embedded::check_links(&cfg)?;
            for w in &wrong {
                println!("warning: {w}");
            }
            match wrong.len() {
                0 => println!("ok"),
                n => println!("ok, {n} warning(s): the broker starts, these do not run"),
            }
            return Ok(ExitCode::SUCCESS);
        }
        Some(Cmd::UpdateGuard) => {
            return crate::update::run_guard(&cfg).map(|()| ExitCode::SUCCESS)
        }
        Some(Cmd::GuardRefresh) => {
            return crate::update::run_guard_refresh(&cfg).map(|()| ExitCode::SUCCESS)
        }
        Some(Cmd::Ca {
            cmd: Some(CaCmd::Fingerprint),
        }) => {
            let Some(der) = crate::gateway_ca(&cfg) else {
                return Err(
                    "no CA for the gateway: no gateway section, no TLS, or neither \
                    gateway.tls_ca, a chain in gateway.tls_cert nor the site CA issued it"
                        .into(),
                );
            };
            let fp = wyrm_gateway::devices::ca_fingerprint(&der);
            println!("{}", wyrm_gateway::devices::grouped(&fp));
            return Ok(ExitCode::SUCCESS);
        }
        Some(Cmd::Ca { cmd: None }) => {
            let pki = wyrm_admin::secret::Pki::open_or_create(&cfg.data_dir.join("pki"))?;
            for d in &cfg.peers.downstream {
                let f = wyrm_admin::control::broker_cert_in(&pki, &cfg.data_dir, &d.site)?;
                // the certificate's place; its private key is the file
                // `broker.key` in the same directory
                let dir = f.cert.parent().unwrap_or(&cfg.data_dir);
                eprintln!("{}: broker.pem and broker.key in {}", d.site, dir.display());
            }
            println!("{}", pki.ca_path().display());
            return Ok(ExitCode::SUCCESS);
        }
        Some(Cmd::User(cmd)) => return user_cmd(&cfg, cmd).map(|()| ExitCode::SUCCESS),
        Some(Cmd::Keys(cmd)) => return keys_cmd(&cfg, cmd).map(|()| ExitCode::SUCCESS),
        Some(Cmd::Arbiter(ArbiterCmd::Issue { host, out })) => {
            crate::arbiter::issue(&cfg, &host, &out)?;
            println!("{}", out.display());
            return Ok(ExitCode::SUCCESS);
        }
        Some(Cmd::Verify) => {
            let checks = crate::verify_state(&cfg);
            let mut bad = false;
            for c in &checks {
                match &c.result {
                    Ok(r) => {
                        let anchor = match r.anchor_ok {
                            None => "no anchor",
                            Some(true) => "anchor ok",
                            Some(false) => "ANCHOR MISMATCH",
                        };
                        let torn = if r.torn_tail {
                            ", TORN LAST RECORD (crash or tampering; open drops it)"
                        } else {
                            ""
                        };
                        println!(
                            "{:<20} ok: {} records, lsn {}, {anchor}{torn}",
                            c.name, r.records, r.last_lsn
                        );
                    }
                    Err(e) => println!("{:<20} FAILED: {e}", c.name),
                }
                bad |= !c.ok();
            }
            if bad {
                return Ok(ExitCode::FAILURE);
            }
            return Ok(ExitCode::SUCCESS);
        }
        Some(Cmd::InitAnchors) => {
            if cfg.state_anchor_dir.is_none() {
                return Err("state_anchor_dir is not set in the config".into());
            }
            let mut cfg = cfg;
            cfg.init_anchors = true;
            drop(Daemon::open(cfg, std::env::current_exe()?)?);
            println!("anchors written");
            return Ok(ExitCode::SUCCESS);
        }
        _ => {}
    }
    let mut cfg = cfg;
    let private = link_exec::keep_memory_private();
    cfg.wasm_cache.take_key(private)?;
    if cfg.admin_keys.is_empty() {
        tracing::warn!("no admin_keys: every set/invoke will be denied");
    }
    // the trial of a new version begins with its first start (ADR 0048 §2.5)
    crate::update::trial_start(&cfg.data_dir, cfg.updates.trial_s);
    // a broker that updates itself runs only a verified binary (ADR 0048 §2)
    crate::update::verify_self(&cfg, &own_exe()?)?;
    if cfg.standby.is_some() {
        return run_with_standby(cfg).await;
    }
    let announce = crate::announce::plan(&cfg, &upstream_sites(&cfg));
    let daemon = Daemon::open(cfg, own_exe()?)?;
    let ctl = daemon.control();
    // the gateway on the local network while this broker serves (ADR 0050 §2.1)
    let _announced = announce
        .as_ref()
        .and_then(crate::announce::Announcer::start);
    daemon
        .run_until(async {
            stop_signal().await;
            tracing::info!("stopping");
        })
        .await?;
    Ok(asked_exit(&ctl).unwrap_or(ExitCode::SUCCESS))
}

/// The upstream sites of the configuration (the `up` TXT key).
fn upstream_sites(cfg: &Config) -> Vec<String> {
    cfg.peers.upstream.iter().map(|u| u.site.clone()).collect()
}

/// This binary's own file, not a link to it: a broker started as
/// `<prefix>/current/wyrmd` hosts its process links with the version it is,
/// also after `current` moved to the next one (ADR 0048 §2).
fn own_exe() -> Result<std::path::PathBuf, Error> {
    let exe = std::env::current_exe()?;
    Ok(exe.canonicalize().unwrap_or(exe))
}

/// The exit code a new version that gave its trial up ends with, for the
/// guard and the supervisor to read (ADR 0048 §2.5); `None` when none is asked.
fn asked_exit(ctl: &wyrm_admin::Control) -> Option<ExitCode> {
    ctl.exit_code().map(exit_code)
}

/// `code` as the process exit code; one outside `0..=255` (none is defined)
/// is a plain failure.
fn exit_code(code: i32) -> ExitCode {
    u8::try_from(code).map_or(ExitCode::FAILURE, ExitCode::from)
}

/// A broker of a standby pair (ADR 0036): follow the other broker until it
/// is away, then run as the active one; an active that the other active
/// outranks (a newer term, or the primary on a tie) steps down and follows
/// again.
async fn run_with_standby(cfg: Config) -> Result<ExitCode, Error> {
    use crate::standby::{follow_with, isolated, lease_lost, outranked, Outcome};
    use std::sync::atomic::{AtomicBool, Ordering};
    let exe = own_exe()?;
    let arbiters = crate::arbiter::Arbiters::of(&cfg)?;
    if arbiters.is_none() {
        tracing::warn!("standby: unsafe_without_arbiter: a split where both hosts reach a witness but not each other makes both brokers active (ADR 0036)");
    }
    let peer = cfg
        .standby
        .as_ref()
        .map(|s| s.peer.clone())
        .unwrap_or_default();
    loop {
        let followed = tokio::select! {
            r = follow_with(&cfg, arbiters.clone(), stop_signal()) => r?,
            // a standby in its trial that never followed again gives up
            _ = crate::update::standby_trial(&cfg.data_dir, &exe) => {
                return Ok(exit_code(wyrm_admin::release::TRIAL_EXIT));
            }
        };
        match followed {
            // `Update`: the new version is current; the supervisor starts it
            Outcome::Stopped | Outcome::Update => return Ok(ExitCode::SUCCESS),
            Outcome::Takeover => {}
        }
        // `follow` took the lease (its send time is in the shared
        // arbiters): renewed from here on, before the daemon opens
        let held = std::sync::Arc::new(std::sync::Mutex::new(crate::arbiter::Held::default()));
        let keeper = arbiters
            .clone()
            .map(|a| AbortOnDrop(tokio::spawn(crate::arbiter::keep(a, held.clone()))));
        // the follower's own stores may still be closing (tasks that outlive
        // `follow`): opened again while a store is held, as `follow` opens its
        // own. A restore that could not be applied answers with a text, which
        // is no held store: it is not tried again.
        let daemon = crate::standby::retry_open(|| Daemon::open(cfg.clone(), exe.clone())).await?;
        crate::standby::mark_active(&cfg.data_dir);
        // only the active broker announces its gateway (ADR 0050 §2.1); a step down ends it
        let announced = crate::announce::plan(&cfg, &upstream_sites(&cfg))
            .as_ref()
            .and_then(crate::announce::Announcer::start);
        let ctl = daemon.control();
        let term = ctl.broker_term();
        ctl.record(
            "system",
            AuditOp::Promoted,
            &peer,
            wyrm_core::Status::Ok,
            &format!("the other broker was away; term {term}"),
        );
        tracing::warn!(term, "standby: promoted; this broker is the active one now");
        let demoted = std::sync::Arc::new(AtomicBool::new(false));
        let flag = demoted.clone();
        let (ctl2, cfg2, peer2) = (ctl.clone(), cfg.clone(), peer.clone());
        let (held2, leased) = (held.clone(), keeper.is_some());
        daemon
            .run_until(async move {
                tokio::select! {
                    why = async { if leased { lease_lost(held2, &ctl2).await } else { std::future::pending().await } } => {
                        flag.store(true, Ordering::SeqCst);
                        ctl2.record("system", AuditOp::Demoted, &peer2, wyrm_core::Status::Ok, why);
                        tracing::warn!("standby: {why}; stepping down");
                    }
                    _ = stop_signal() => tracing::info!("stopping"),
                    why = outranked(&cfg2) => {
                        flag.store(true, Ordering::SeqCst);
                        ctl2.record("system", AuditOp::Demoted, &peer2, wyrm_core::Status::Ok, why);
                        tracing::warn!("standby: {why}; stepping down to follow it");
                    }
                    _ = isolated(&cfg2, &ctl2) => {
                        flag.store(true, Ordering::SeqCst);
                        ctl2.record("system", AuditOp::Demoted, &peer2, wyrm_core::Status::Ok, "cut off: no witness and no standby");
                        tracing::warn!("standby: cut off (no witness answers, the standby is quiet); stepping down");
                    }
                }
            })
            .await?;
        drop(announced);
        if let Some(code) = asked_exit(&ctl) {
            return Ok(code);
        }
        drop(keeper);
        if let Some(a) = &arbiters {
            // stopped or stepped down: the lease is free for the other host
            // (it holds it already if it was taken away)
            a.release().await;
        }
        if !demoted.load(Ordering::SeqCst) {
            return Ok(ExitCode::SUCCESS);
        }
    }
}

/// Aborts the task when dropped.
struct AbortOnDrop(tokio::task::JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

fn passphrase() -> Result<zeroize::Zeroizing<Vec<u8>>, Error> {
    if let Ok(p) = std::env::var("WYRM_KEYS_PASSPHRASE") {
        return Ok(zeroize::Zeroizing::new(p.into_bytes()));
    }
    eprintln!("passphrase (WYRM_KEYS_PASSPHRASE not set; read from stdin):");
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;
    Ok(zeroize::Zeroizing::new(
        line.trim_end_matches(['\r', '\n']).as_bytes().to_vec(),
    ))
}

fn keys_cmd(cfg: &Config, cmd: KeysCmd) -> Result<(), Error> {
    match cmd {
        KeysCmd::Export { out } => {
            let bundle = wyrm_admin::keys::export(&cfg.data_dir, &passphrase()?)?;
            wyrm_admin::secret::write_private(&out, &bundle)?;
            println!(
                "{}: {} bytes (keep it as the site itself)",
                out.display(),
                bundle.len()
            );
        }
        KeysCmd::Import { file } => {
            let bundle = std::fs::read(&file)?;
            std::fs::create_dir_all(&cfg.data_dir)?;
            let names = wyrm_admin::keys::import(&cfg.data_dir, &bundle, &passphrase()?)?;
            println!(
                "imported into {}: {}",
                cfg.data_dir.display(),
                names.join(", ")
            );
        }
    }
    Ok(())
}

/// SIGINT (Ctrl-C) or SIGTERM (systemd, docker, `kill`): a clean stop that
/// flushes the historian and ends the link processes (ADR 0036, option 1).
async fn stop_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let mut term = match signal(SignalKind::terminate()) {
            Ok(t) => t,
            Err(_) => {
                let _ = tokio::signal::ctrl_c().await;
                return;
            }
        };
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = term.recv() => {}
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}
