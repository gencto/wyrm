//! `wyrmd link-exec`: the process that becomes a process link (ADR 0085). The supervisor
//! starts it instead of the link's program: it sets the resource limits and `no_new_privs`,
//! puts the policy of the link on itself and calls `exec`. The process id, the parent and
//! the pipes stay, and nothing the link starts can lift the restriction.
//!
//! It runs before logs, the runtime and any thread, and says what is wrong on stderr, which
//! is the link's log.

#![allow(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "before the log subscriber: stderr is the link's log, stdout the answer of the probe"
)]

use std::ffi::OsString;
use std::process::{Command, ExitCode};
use wyrm_admin::isolation::{Policy, LAUNCHER, NOT_STARTED, POLICY_ENV, PROBE, REFUSED};

/// Why the link does not start.
#[derive(Debug, thiserror::Error)]
enum LaunchError {
    #[error("{POLICY_ENV} is not set: only the broker runs {LAUNCHER}")]
    NoPolicy,
    #[error("{POLICY_ENV}: {0}")]
    Policy(#[source] serde_json::Error),
    #[error("limits: {0}")]
    Limits(#[source] wyrm_link_sdk::LinkError),
    #[cfg(target_os = "linux")]
    #[error(transparent)]
    Landlock(#[from] landlocked::RestrictError),
    #[cfg(not(target_os = "linux"))]
    #[error("Landlock ABI {0} asked for, and this system has none")]
    NoLandlock(u8),
    #[error("no program named")]
    NoProgram,
}

/// `link-exec` when it is the first argument of this process: the exit code of a launcher
/// that did not become the link, or of the probe.
pub(crate) fn asked() -> Option<ExitCode> {
    let mut args = std::env::args_os().skip(1);
    if args.next()? != LAUNCHER {
        return None;
    }
    let args: Vec<OsString> = args.collect();
    if args.first().is_some_and(|a| a == PROBE) {
        return Some(print_kernel());
    }
    Some(match launch(args) {
        Ok(e) => {
            eprintln!("ERROR {LAUNCHER}: {e}");
            code(NOT_STARTED)
        }
        Err(e) => {
            eprintln!("ERROR {LAUNCHER}: the link is not started: {e}");
            code(REFUSED)
        }
    })
}

/// The broker's memory holds the site's keys: no other process of its user reads it, nor
/// what it has open (`/proc/<pid>/mem`, `fd`, `environ`), and it writes no core dump. Its
/// children are not affected: `exec` lifts it.
pub(crate) fn keep_memory_private() {
    #[cfg(target_os = "linux")]
    if let Err(e) =
        rustix::process::set_dumpable_behavior(rustix::process::DumpableBehavior::NotDumpable)
    {
        tracing::warn!("other processes of this user may read the broker's memory: {e}");
    }
}

fn code(c: i32) -> ExitCode {
    u8::try_from(c).map_or(ExitCode::FAILURE, ExitCode::from)
}

/// The probe: what the kernel has, as JSON on stdout.
fn print_kernel() -> ExitCode {
    #[cfg(target_os = "linux")]
    let kernel = landlocked::kernel();
    #[cfg(not(target_os = "linux"))]
    let kernel = wyrm_admin::isolation::Kernel::NotImplemented;
    match serde_json::to_string(&kernel) {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(_) => ExitCode::FAILURE,
    }
}

/// Become the link `-- <program> <args>…`. Returns only when that did not happen: `Ok` with
/// why the program did not start, `Err` with what of the policy is not in place.
fn launch(args: Vec<OsString>) -> Result<std::io::Error, LaunchError> {
    let text = std::env::var(POLICY_ENV).map_err(|_| LaunchError::NoPolicy)?;
    let policy: Policy = serde_json::from_str(&text).map_err(LaunchError::Policy)?;
    let mut args = args.into_iter().skip_while(|a| a == "--");
    let program = args.next().ok_or(LaunchError::NoProgram)?;
    wyrm_link_sdk::limits::Limits::from_env()
        .and_then(wyrm_link_sdk::limits::Limits::apply)
        .map_err(LaunchError::Limits)?;
    #[cfg(target_os = "linux")]
    landlocked::restrict(&policy)?;
    #[cfg(not(target_os = "linux"))]
    if policy.abi > 0 {
        return Err(LaunchError::NoLandlock(policy.abi));
    }
    let mut link = Command::new(program);
    link.args(args).env_remove(POLICY_ENV);
    Ok(become_link(&mut link))
}

#[cfg(unix)]
fn become_link(link: &mut Command) -> std::io::Error {
    std::os::unix::process::CommandExt::exec(link)
}

#[cfg(not(unix))]
fn become_link(_: &mut Command) -> std::io::Error {
    std::io::ErrorKind::Unsupported.into()
}

/// The one place that knows Landlock.
#[cfg(target_os = "linux")]
mod landlocked {
    use landlock::{
        Access as _, AccessFs, AccessNet, BitFlags, CompatLevel, Compatible, LandlockStatus,
        PathBeneath, PathFd, PathFdError, Ruleset, RulesetAttr, RulesetCreatedAttr, RulesetError,
        RulesetStatus, Scope, ABI,
    };
    use std::path::PathBuf;
    use wyrm_admin::isolation::{Access, Kernel, Policy, NEWEST_ABI};

    /// A rule of the policy is not in place.
    #[derive(Debug, thiserror::Error)]
    pub(super) enum RestrictError {
        #[error("Landlock ABI {0}: not one this build knows")]
        Abi(u8),
        #[error("Landlock: {0}")]
        Ruleset(#[from] RulesetError),
        #[error("Landlock: {0}")]
        Open(#[source] PathFdError),
        #[error("Landlock: {}: {source}", .path.display())]
        Look {
            path: PathBuf,
            source: std::io::Error,
        },
        #[error("Landlock: the kernel took a part of the rules only")]
        NotWhole,
    }

    /// The ABI as the crate names it. Written out: the numbers of the policy are the ones
    /// this code was checked with.
    fn abi_of(n: u8) -> Option<ABI> {
        Some(match n {
            1 => ABI::V1,
            2 => ABI::V2,
            3 => ABI::V3,
            4 => ABI::V4,
            5 => ABI::V5,
            6 => ABI::V6,
            7 => ABI::V7,
            8 => ABI::V8,
            9 => ABI::V9,
            _ => return None,
        })
    }

    /// Restrict this process (it does nothing else) and read what the kernel said.
    pub(super) fn kernel() -> Kernel {
        let status = Ruleset::default()
            .handle_access(AccessFs::ReadFile)
            .and_then(Ruleset::create)
            .and_then(landlock::RulesetCreated::restrict_self);
        match status.map(|s| s.landlock) {
            Err(e) => Kernel::NotAsked(e.to_string()),
            Ok(LandlockStatus::NotEnabled) => Kernel::NotEnabled,
            Ok(LandlockStatus::NotImplemented) => Kernel::NotImplemented,
            Ok(LandlockStatus::Available {
                effective_abi,
                kernel_abi,
            }) => {
                let known = effective_abi as u32;
                Kernel::Landlock {
                    enforced: u8::try_from(known).unwrap_or(NEWEST_ABI).min(NEWEST_ABI),
                    has: kernel_abi
                        .and_then(|k| u32::try_from(k).ok())
                        .unwrap_or(known),
                }
            }
        }
    }

    /// The rights of `access`; the caller leaves out what the ABI or a plain file has not.
    fn rights(access: Access) -> BitFlags<AccessFs> {
        let read = AccessFs::ReadFile | AccessFs::ReadDir;
        match access {
            Access::Read => read,
            Access::Execute => read | AccessFs::Execute,
            Access::Data => {
                read | AccessFs::WriteFile
                    | AccessFs::Truncate
                    | AccessFs::MakeReg
                    | AccessFs::MakeDir
                    | AccessFs::RemoveFile
                    | AccessFs::RemoveDir
                    | AccessFs::Refer
            }
            Access::Sink => AccessFs::ReadFile | AccessFs::WriteFile | AccessFs::Truncate,
            Access::Devices => read | AccessFs::WriteFile | AccessFs::Truncate | AccessFs::IoctlDev,
        }
    }

    /// Put `policy` on this process: exactly its ABI, every rule, or an error.
    pub(super) fn restrict(policy: &Policy) -> Result<(), RestrictError> {
        if policy.abi == 0 {
            return Ok(());
        }
        let abi = abi_of(policy.abi).ok_or(RestrictError::Abi(policy.abi))?;
        let mut rules = Ruleset::default()
            .set_compatibility(CompatLevel::HardRequirement)
            .handle_access(AccessFs::from_all(abi))?;
        if !policy.listen {
            // `connect` stays free: a link reaches its devices at any port
            rules = rules.handle_access(AccessNet::BindTcp)?;
        }
        let scopes = Scope::from_all(abi);
        if !scopes.is_empty() {
            rules = rules.scope(scopes)?;
        }
        let mut rules = rules.create()?;
        for r in &policy.rules {
            let fd = match PathFd::new(&r.path) {
                Ok(fd) => fd,
                // gone since the broker looked, or in a directory this user cannot enter:
                // the link could not open it either
                Err(PathFdError::OpenCall { source, .. })
                    if r.host
                        && matches!(
                            source.kind(),
                            std::io::ErrorKind::NotFound | std::io::ErrorKind::PermissionDenied
                        ) =>
                {
                    continue
                }
                Err(e) => return Err(RestrictError::Open(e)),
            };
            let stat = rustix::fs::fstat(&fd).map_err(|e| RestrictError::Look {
                path: r.path.clone(),
                source: e.into(),
            })?;
            let dir = rustix::fs::FileType::from_raw_mode(stat.st_mode).is_dir();
            let known = if dir {
                AccessFs::from_all(abi)
            } else {
                AccessFs::from_file(abi)
            };
            rules = rules.add_rule(PathBeneath::new(fd, rights(r.access) & known))?;
        }
        match rules.restrict_self()?.ruleset {
            RulesetStatus::FullyEnforced => Ok(()),
            RulesetStatus::PartiallyEnforced | RulesetStatus::NotEnforced => {
                Err(RestrictError::NotWhole)
            }
        }
    }
}
