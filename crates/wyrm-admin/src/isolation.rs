//! What a process link may reach on this host (ADR 0085): the levels, the switch of
//! `wyrmd.json5` and the policy of each link. `wyrmd link-exec` (`wyrmd::link_exec`) puts a
//! [`Policy`] on itself with Landlock and then becomes the link's program; nothing here
//! makes a system call of Landlock.
//!
//! Rules only allow: what no rule names is refused. A rule holds the file, not its name,
//! so rules name directories wherever the broker replaces files.

use crate::registry::HostGrants;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

mod look;
use look::{look, Seen};

/// The policy of one start, as JSON, for the launcher only: paths and numbers, no secret.
pub const POLICY_ENV: &str = "WYRM_ISOLATION";
/// The subcommand of `wyrmd` that puts the policy on itself and becomes the link.
pub const LAUNCHER: &str = "link-exec";
/// `wyrmd link-exec --probe`: prints a [`Kernel`] as JSON.
pub const PROBE: &str = "--probe";
/// The launcher ends with it when the policy is not in place: the link does not start and
/// is not tried again (`EX_CONFIG`).
pub const REFUSED: i32 = 78;
/// The launcher ends with it when the link's program does not start; tried again as a crash.
pub const NOT_STARTED: i32 = 126;
/// The newest Landlock ABI whose rights the policy uses.
pub const NEWEST_ABI: u8 = 9;
/// The ABI from which binding a TCP port is refused without the grant `listen`.
const BIND_ABI: u8 = 4;

wyrm_core::name_enum! {
    /// How far a process link is held (`sys/links/<id>/isolation`, `sys/link_isolation`).
    pub enum Level as "isolation level" {
        /// Files, truncation, processes, signals (ABI 6 or later).
        Confined => "confined",
        /// Without signals and abstract sockets (ABI 3 to 5).
        Files => "files",
        /// Reads and writes, but a file can still be cut (ABI 1 and 2).
        Partial => "partial",
        /// Nothing, or a rule that opens a protected place.
        None => "none",
    }
}

wyrm_core::name_enum! {
    /// `link_isolation.mode` of `wyrmd.json5`.
    #[derive(Default)]
    pub enum Mode as "link isolation mode" {
        /// The link runs with what the kernel offers.
        #[default]
        BestEffort => "best_effort",
        /// A link that would run at `partial` or `none` does not start.
        Required => "required",
        /// Nothing is restricted.
        Off => "off",
    }
}

wyrm_core::name_enum! {
    /// What a rule allows on its path and all below it.
    pub enum Access as "path access" {
        Read => "read",
        /// Programs and their libraries.
        Execute => "execute",
        /// Files and directories: read, write, make, remove, rename. Nothing is executed, no
        /// symbolic link, FIFO, socket or device is made.
        Data => "data",
        /// `/dev/null`: read and write.
        Sink => "sink",
        /// `/dev`: read, write and `ioctl`; nothing is made or removed.
        Devices => "devices",
    }
}

impl Level {
    /// The level of the enforced ABI.
    pub fn of_abi(abi: u8) -> Level {
        match abi {
            0 => Level::None,
            1 | 2 => Level::Partial,
            3..=5 => Level::Files,
            _ => Level::Confined,
        }
    }

    /// Enough for `mode: "required"`.
    pub fn holds(self) -> bool {
        matches!(self, Level::Confined | Level::Files)
    }
}

/// What the kernel answered the probe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kernel {
    /// Landlock is there. `enforced`: the lowest of the kernel's ABI, the crate's and
    /// [`NEWEST_ABI`]; `has`: the kernel's.
    Landlock { enforced: u8, has: u32 },
    /// Built in, but not in the active list of the kernel.
    NotEnabled,
    /// Everything else: not built, or refused by a container's profile.
    NotImplemented,
    /// The probe gave no answer; why.
    NotAsked(String),
}

/// One rule: `access` on `path` and all below it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub path: PathBuf,
    pub access: Access,
    /// A path of the host that may be gone by the time the launcher opens it. One of
    /// `data_dir` that is gone refuses the start.
    pub host: bool,
}

/// What the launcher puts on itself.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    /// The Landlock ABI to enforce, exactly; 0: nothing is restricted.
    pub abi: u8,
    /// Binding a TCP port is allowed.
    pub listen: bool,
    pub rules: Vec<Rule>,
}

/// How one link is held: what `sys/links/<id>/isolation` shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    pub level: Level,
    /// The enforced ABI, 0 for none.
    pub abi: u8,
    /// Why the level is not `confined`; empty when it is.
    pub reason: String,
    /// Directories the link should reach and does not, each with why.
    pub left_out: Vec<String>,
}

/// A place no rule may open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Protected {
    pub path: PathBuf,
    /// All below it too: a rule inside it is refused as one above it.
    pub tree: bool,
}

/// The isolation of this host: `link_isolation` of `wyrmd.json5` and what the kernel has.
#[derive(Debug, Clone)]
pub struct Isolation {
    pub mode: Mode,
    /// More directories (read and write) by link.
    pub extra: BTreeMap<String, Vec<PathBuf>>,
    /// The program that becomes the link ([`LAUNCHER`]); `None`: links are started as they
    /// are (a test, a platform without `exec`).
    pub launcher: Option<PathBuf>,
    pub kernel: Kernel,
    /// Beside `data_dir`: the files and directories only the broker reads.
    pub protected: Vec<Protected>,
    /// The directory of `wyrmd.json5`: no directory a link is given lies in it or above it.
    pub config_dir: Option<PathBuf>,
}

impl Default for Isolation {
    /// No launcher: nothing is restricted, and the level says so.
    fn default() -> Self {
        Self {
            mode: Mode::default(),
            extra: BTreeMap::new(),
            launcher: None,
            kernel: Kernel::NotAsked("no launcher".into()),
            protected: Vec::new(),
            config_dir: None,
        }
    }
}

/// What the policy of one link is made of. Every path is absolute.
#[derive(Debug, Clone)]
pub struct Link<'a> {
    pub id: &'a str,
    pub data_dir: &'a Path,
    /// The directory of its package, or the program file of a driver of the build.
    pub program: &'a Path,
    pub grants: &'a HostGrants,
    /// The directories its parameter `grants.paths_param` names.
    pub roots: &'a [PathBuf],
}

wyrm_core::name_enum! {
    /// The places of the host in the policy of a link.
    enum HostPlace as "place of the host" {
        // programs: a package may be dynamically linked
        Usr => "/usr",
        Lib => "/lib",
        Lib64 => "/lib64",
        Bin => "/bin",
        // certificates, names, time zones, the kernel's own tables
        Ssl => "/etc/ssl",
        Pki => "/etc/pki",
        CaCertificates => "/etc/ca-certificates",
        Localtime => "/etc/localtime",
        Nsswitch => "/etc/nsswitch.conf",
        Gai => "/etc/gai.conf",
        Services => "/etc/services",
        Passwd => "/etc/passwd",
        Group => "/etc/group",
        LdCache => "/etc/ld.so.cache",
        /// Replaced while links run: [`watched`] looks at it.
        Hosts => "/etc/hosts",
        Proc => "/proc",
        Cpu => "/sys/devices/system/cpu",
        Cgroup => "/sys/fs/cgroup",
        Net => "/sys/class/net",
        Zero => "/dev/zero",
        Urandom => "/dev/urandom",
        Random => "/dev/random",
        Null => "/dev/null",
        // where a link lists the ports of the host and their adapters
        Tty => "/sys/class/tty",
        SysDevices => "/sys/devices",
        Dev => "/dev",
    }
}

impl HostPlace {
    /// What a link with `grants` may do there.
    fn access(self, grants: &HostGrants) -> Option<Access> {
        match self {
            HostPlace::Usr | HostPlace::Lib | HostPlace::Lib64 | HostPlace::Bin => {
                Some(Access::Execute)
            }
            HostPlace::Null => Some(Access::Sink),
            HostPlace::Tty | HostPlace::SysDevices => grants.serial_ports.then_some(Access::Read),
            HostPlace::Dev => grants.serial_ports.then_some(Access::Devices),
            HostPlace::Ssl
            | HostPlace::Pki
            | HostPlace::CaCertificates
            | HostPlace::Localtime
            | HostPlace::Nsswitch
            | HostPlace::Gai
            | HostPlace::Services
            | HostPlace::Passwd
            | HostPlace::Group
            | HostPlace::LdCache
            | HostPlace::Hosts
            | HostPlace::Proc
            | HostPlace::Cpu
            | HostPlace::Cgroup
            | HostPlace::Net
            | HostPlace::Zero
            | HostPlace::Urandom
            | HostPlace::Random => Some(Access::Read),
        }
    }
}

wyrm_core::name_enum! {
    /// Directories too broad to stand for one file in them.
    enum Broad as "broad directory" {
        Root => "/",
        Etc => "/etc",
        Run => "/run",
        Tmp => "/tmp",
        Var => "/var",
        VarRun => "/var/run",
    }
}

/// The name resolver's file, replaced while links run.
const RESOLV: &str = "/etc/resolv.conf";

/// `path` with every symbolic link resolved; of one that is not there, the part that is.
pub fn resolved(path: &Path) -> PathBuf {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    path.ancestors()
        .find_map(|there| {
            let known = there.canonicalize().ok()?;
            let rest = path.strip_prefix(there).ok()?;
            // `join` of nothing would put a separator after a file
            Some(match rest.as_os_str().is_empty() {
                true => known,
                false => known.join(rest),
            })
        })
        .unwrap_or(path)
}

/// The path whose rule covers the name resolver's file: the directory a symbolic link leads
/// to (the file in it is replaced), else the file.
fn resolv_rule() -> Option<PathBuf> {
    let file = Path::new(RESOLV).canonicalize().ok()?;
    let dir = file.parent()?;
    let broad = Broad::ALL
        .iter()
        .any(|b| resolved(Path::new(b.name())) == dir);
    Some(if broad { file } else { dir.to_owned() })
}

/// A file as `(path, device, inode)`.
pub type FileId = (PathBuf, u64, u64);

/// The files of the host whose rules die when they are replaced: the policy of a running link
/// names the old ones.
pub fn watched() -> Vec<FileId> {
    [
        resolv_rule(),
        Path::new(HostPlace::Hosts.name()).canonicalize().ok(),
    ]
    .into_iter()
    .flatten()
    .filter_map(|p| {
        let (dev, ino) = file_id(&p)?;
        Some((p, dev, ino))
    })
    .collect()
}

#[cfg(unix)]
fn file_id(p: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::metadata(p).ok()?;
    Some((m.dev(), m.ino()))
}

#[cfg(not(unix))]
fn file_id(_: &Path) -> Option<(u64, u64)> {
    None
}

/// The directories a parameter of a link lists, one absolute path per line; other lines name
/// none (the link refuses them itself).
pub fn listed_roots(text: &str) -> Vec<PathBuf> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_absolute() && !p.components().any(|c| matches!(c, Component::ParentDir)))
        .collect()
}

impl Isolation {
    /// The ABI every link gets, 0 for none.
    pub fn abi(&self) -> u8 {
        match (&self.kernel, self.mode, &self.launcher) {
            (_, Mode::Off, _) | (_, _, None) => 0,
            (Kernel::Landlock { enforced, .. }, _, Some(_)) => *enforced,
            (_, _, Some(_)) => 0,
        }
    }

    /// The level of a link whose policy opens no protected place.
    pub fn level(&self) -> Level {
        Level::of_abi(self.abi())
    }

    /// Why the level of this host is what it is; for `confined` and `files` what is enforced.
    pub fn reason(&self) -> String {
        if self.mode == Mode::Off {
            return "link_isolation.mode is off; process links run as the broker's user".into();
        }
        match &self.kernel {
            Kernel::NotAsked(why) => {
                format!("the kernel gave no answer ({why}); process links run as the broker's user")
            }
            _ if self.launcher.is_none() => "process links are started without the launcher".into(),
            Kernel::Landlock { enforced, has } => {
                format!("Landlock ABI {enforced} enforced, the kernel has {has}")
            }
            Kernel::NotEnabled => "Landlock is built in but not active; add it to lsm= on the \
                                   kernel command line"
                .into(),
            Kernel::NotImplemented => "this kernel or container offers no Landlock; process \
                                       links run as the broker's user"
                .into(),
        }
    }

    /// The line of `wyrmd check` and of the log.
    pub fn line(&self) -> String {
        match self.level() {
            Level::None => format!("link isolation: none: {}", self.reason()),
            l => format!("link isolation: {} ({})", l.name(), self.reason()),
        }
    }

    /// Why a link in this state does not start: `mode: "required"` and too low a level.
    pub fn refuses(&self, s: &State) -> Option<String> {
        (self.mode == Mode::Required && !s.level.holds()).then(|| {
            format!(
                "link_isolation.mode is required and the level is {}: {}",
                s.level.name(),
                s.reason
            )
        })
    }

    /// The protected place that `rule` would open, but for the link's `own` paths.
    fn opens(&self, rule: &Path, data_dir: &Path, own: &[&Path]) -> Option<PathBuf> {
        if own.contains(&rule) {
            return None;
        }
        let whole = |p: &Path| p.starts_with(rule) || rule.starts_with(p);
        if whole(data_dir) {
            return Some(data_dir.to_owned());
        }
        self.protected
            .iter()
            .map(|p| (resolved(&p.path), p.tree))
            .find(|(p, tree)| p.starts_with(rule) || (*tree && rule.starts_with(p)))
            .map(|(p, _)| p)
    }

    /// Whether the directory `root` is given to a link.
    fn root(&self, root: &Path, data_dir: &Path) -> Root {
        let Some(seen) = look(root) else {
            return Root::Silent;
        };
        let data_dir = resolved(data_dir);
        let place = self.opens(&seen.at, &data_dir, &[]).or_else(|| {
            let c = resolved(self.config_dir.as_deref()?);
            (c.starts_with(&seen.at) || seen.at.starts_with(&c)).then_some(c)
        });
        match place {
            None => Root::Free(seen),
            Some(place) => Root::Refused {
                why: format!(
                    "{}: overlaps {}, which only the broker reads",
                    root.display(),
                    place.display()
                ),
                at: seen.at,
            },
        }
    }

    /// Why the directory `root` is not given to a link: it lies in, or holds, what only the
    /// broker reads. One that does not answer is not refused here: each start looks again
    /// and leaves it out.
    pub fn refused_root(&self, root: &Path, data_dir: &Path) -> Option<String> {
        match self.root(root, data_dir) {
            Root::Refused { why, .. } => Some(why),
            Root::Free(_) | Root::Silent => None,
        }
    }

    /// Where the directory `root` of a link leads: resolved, and whether the link gets it.
    /// `None`: it does not answer.
    pub fn leads_to(&self, root: &Path, data_dir: &Path) -> Option<(PathBuf, bool)> {
        match self.root(root, data_dir) {
            Root::Free(seen) => Some((seen.at, true)),
            Root::Refused { at, .. } => Some((at, false)),
            Root::Silent => None,
        }
    }

    /// Why a process link may start here without being held to its own files, if one may. The
    /// grants of a link are not looked at: a directory in its params opens no protected place,
    /// and a start that is not held is told by its [`State`].
    pub fn unheld(&self, data_dir: &Path) -> Option<String> {
        let data_dir = resolved(data_dir);
        // a link that has nothing more, and each that `extra` names; no id and no package is `-`
        let mut ids = std::iter::once("-").chain(self.extra.keys().map(String::as_str));
        ids.find_map(|id| {
            let (_, state) = self.policy(&Link {
                id,
                data_dir: &data_dir,
                program: &data_dir.join("packages/-/-"),
                grants: &HostGrants::default(),
                roots: &[],
            });
            (state.level == Level::None).then_some(state.reason)
        })
    }

    /// The policy of link `l` and what it comes to. The directories of the link are there
    /// already ([`crate::Control`] makes them).
    pub fn policy(&self, l: &Link<'_>) -> (Policy, State) {
        let abi = self.abi();
        let mut left_out = Vec::new();
        let mut rules = Vec::new();
        let dir = l.data_dir.join("links").join(l.id);
        let (data, tmp) = (dir.join("data"), dir.join("tmp"));
        let mut own = |path: &Path, access| {
            rules.push(Rule {
                path: path.to_owned(),
                access,
                host: false,
            });
        };
        own(l.program, Access::Execute);
        own(&dir, Access::Read);
        own(&data, Access::Data);
        own(&tmp, Access::Data);
        for place in HostPlace::ALL {
            // what is not on this host needs no rule
            let there = Path::new(place.name()).canonicalize().ok();
            if let (Some(path), Some(access)) = (there, place.access(l.grants)) {
                rules.push(Rule {
                    path,
                    access,
                    host: true,
                });
            }
        }
        if let Some(path) = resolv_rule() {
            rules.push(Rule {
                path,
                access: Access::Read,
                host: true,
            });
        }
        for root in l.roots {
            let rule = match self.root(root, l.data_dir) {
                Root::Free(seen) => directory(root, Some(seen)),
                Root::Refused { why, .. } => Err(why),
                Root::Silent => directory(root, None),
            };
            match rule {
                Ok(r) => rules.push(r),
                Err(why) => left_out.push(why),
            }
        }
        for more in self.extra.get(l.id).into_iter().flatten() {
            match directory(more, look(more)) {
                Ok(r) => rules.push(r),
                Err(why) => left_out.push(why),
            }
        }
        let mine = [l.program, &dir, &data, &tmp];
        let open = rules
            .iter()
            .find_map(|r| Some((r.path.clone(), self.opens(&r.path, l.data_dir, &mine)?)));
        let mut state = State {
            level: Level::of_abi(abi),
            abi,
            reason: String::new(),
            left_out,
        };
        if let Some((rule, place)) = open.filter(|_| abi > 0) {
            state.level = Level::None;
            state.reason = format!(
                "the rule on {} opens {}, which only the broker may read; move one of them",
                rule.display(),
                place.display()
            );
        } else if state.level != Level::Confined {
            state.reason = self.reason();
        }
        let policy = Policy {
            abi,
            listen: l.grants.listen || abi < BIND_ABI,
            rules: if abi == 0 { Vec::new() } else { rules },
        };
        (policy, state)
    }
}

/// What a directory that a parameter of a link names is.
enum Root {
    /// The link gets it when it is there.
    Free(Seen),
    /// It lies in, or holds, what only the broker reads.
    Refused { at: PathBuf, why: String },
    /// It does not answer: a mount without its server.
    Silent,
}

/// The rule of the directory `path` that a person gave and is `seen`, or why there is none.
fn directory(path: &Path, seen: Option<Seen>) -> Result<Rule, String> {
    let again = "restart the link when the directory is there";
    let why = match seen {
        Some(Seen { at, dir: Ok(true) }) => {
            return Ok(Rule {
                path: at,
                access: Access::Data,
                host: true,
            })
        }
        Some(Seen { dir: Ok(false), .. }) => "not a directory".to_owned(),
        Some(Seen { dir: Err(e), .. }) => format!("{e}; {again}"),
        None => format!("it does not answer; {again}"),
    };
    Err(format!("{}: {why}", path.display()))
}

/// Ask the kernel, through `<launcher> link-exec --probe`.
pub fn probe(launcher: &Path) -> Kernel {
    let run = std::process::Command::new(launcher)
        .args([LAUNCHER, PROBE])
        .env_clear()
        .stdin(std::process::Stdio::null())
        .output();
    match run {
        Err(e) => Kernel::NotAsked(format!("{}: {e}", launcher.display())),
        Ok(o) => serde_json::from_slice(&o.stdout)
            .unwrap_or_else(|_| Kernel::NotAsked(format!("the probe ended with {}", o.status))),
    }
}

#[cfg(test)]
pub(crate) mod tests;
