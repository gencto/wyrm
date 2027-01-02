//! Process supervisor (wiki "Життєвий цикл конектора"). Lives outside the
//! rebuilt broker, so a reload never kills or duplicates children.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::process::Command;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tracing::{info, warn, Level};

use crate::isolation::{self, Policy};
use crate::logs::{strip_ansi, LogLine, Ring};
use wyrm_core::clock::now_ms;

const STOP_GRACE: Duration = Duration::from_secs(10);
/// How long a killed process may take to end: one that waits for a dead mount does not until
/// the mount answers.
const KILL_GRACE: Duration = Duration::from_secs(5);
/// How long the preparation of a start may take.
const PREPARE_MAX: Duration = Duration::from_secs(60);
const BACKOFF_MAX: Duration = Duration::from_secs(60);
/// A run longer than this resets the restart counter.
const HEALTHY_RUN: Duration = Duration::from_secs(60);

#[derive(Debug, Clone)]
pub struct ProcSpec {
    pub id: String,
    pub exe: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub max_restarts: u32,
    /// The working directory; `None`: the broker's.
    pub cwd: Option<PathBuf>,
    /// What holds the process (ADR 0085); `None`: it is started as it is.
    pub hold: Option<Hold>,
}

/// How a link process is held to its own files (ADR 0085).
#[derive(Clone)]
pub struct Hold {
    /// The program that puts the policy on itself and becomes the link
    /// ([`crate::isolation::LAUNCHER`]); `None`: only the preparation is done.
    pub launcher: Option<PathBuf>,
    /// Done before every start, a restart after a crash too: the link's directories made
    /// ready and its policy. It works on files, so it runs on a thread of its own.
    pub prepare: Arc<dyn Fn() -> Result<Policy, NotReady> + Send + Sync>,
    /// Told when the process ended with [`isolation::REFUSED`].
    pub refused: Arc<dyn Fn() + Send + Sync>,
}

impl std::fmt::Debug for Hold {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Hold")
            .field("launcher", &self.launcher)
            .finish_non_exhaustive()
    }
}

/// Why a link process is not started now.
#[derive(Debug, thiserror::Error)]
pub enum NotReady {
    /// The switch of the isolation says no: it is not tried again.
    #[error("{0}")]
    Refused(String),
    /// Its files are not ready; tried again as after a crash.
    #[error("{what}: {source}")]
    Files {
        what: &'static str,
        source: std::io::Error,
    },
    #[error("policy: {0}")]
    Encode(#[from] serde_json::Error),
    #[error("no thread for the preparation: {0}")]
    Thread(std::io::Error),
    #[error("the preparation ended without an answer")]
    Ended(#[from] tokio::sync::oneshot::error::RecvError),
    /// The preparation of a start that was given up has not ended.
    #[error("the preparation before this one goes on")]
    Busy,
    /// It goes on: the next one is refused until it ends ([`NotReady::Busy`]).
    #[error("the preparation takes longer than {} s", PREPARE_MAX.as_secs())]
    Late,
}

impl Hold {
    /// Run [`Hold::prepare`]. Its thread is not one of the runtime, which would wait for it
    /// at the end of the broker.
    async fn prepared(&self) -> Result<Policy, NotReady> {
        let prepare = self.prepare.clone();
        let (done, answer) = tokio::sync::oneshot::channel();
        std::thread::Builder::new()
            .name("prepare".into())
            .spawn(move || {
                // nobody waits any more: the start was given up
                done.send(prepare()).ok();
            })
            .map_err(NotReady::Thread)?;
        match tokio::time::timeout(PREPARE_MAX, answer).await {
            Ok(answer) => answer?,
            Err(_) => Err(NotReady::Late),
        }
    }
}

impl ProcSpec {
    /// Started through the launcher.
    fn launched(&self) -> bool {
        self.hold.as_ref().is_some_and(|h| h.launcher.is_some())
    }

    /// The command of one start, prepared. A link sees only its own settings, never the
    /// broker's environment (bootstrap passwords and other secrets live there).
    async fn command(&self) -> Result<Command, NotReady> {
        let mut policy = None;
        if let Some(h) = &self.hold {
            let p = h.prepared().await?;
            policy = h.launcher.as_ref().map(|l| (l, p));
        }
        let mut cmd = match &policy {
            None => Command::new(&self.exe),
            Some((launcher, _)) => {
                let mut c = Command::new(launcher);
                c.args([isolation::LAUNCHER, "--"]).arg(&self.exe);
                c
            }
        };
        cmd.args(&self.args)
            .env_clear()
            .envs(
                INHERITED_ENV
                    .iter()
                    .filter_map(|k| std::env::var_os(k).map(|v| (k.to_string(), v))),
            )
            .envs(self.env.iter().cloned());
        if let Some((_, policy)) = &policy {
            cmd.env(isolation::POLICY_ENV, serde_json::to_string(policy)?);
        }
        if let Some(dir) = &self.cwd {
            cmd.current_dir(dir);
        }
        Ok(cmd)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcState {
    Starting,
    Running(u32),
    Backoff,
    Stopping,
    Stopped,
    Failed,
}

struct Proc {
    stop: watch::Sender<bool>,
    task: JoinHandle<()>,
    state: Arc<Mutex<ProcState>>,
    runs: Arc<Mutex<Runs>>,
}

/// The starts of one process that ended by themselves before [`HEALTHY_RUN`], one after the
/// other, and the begin of the start that runs.
#[derive(Default)]
struct Runs {
    short: u32,
    began: Option<Instant>,
}

/// A process that should run and keeps ending (`sys/not_running`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// It ended soon after each of its last starts, and is started again.
    Again,
    /// The same, so many times that it is not started again.
    GivenUp,
}

/// Short runs in a row before a process is said to keep ending: one end may be a fault of the
/// moment (the broker that was not up yet).
const SHORT_RUNS_TOLD: u32 = 2;

/// Last output lines of each link process (`sys/links/<id>/~act/get_log`).
type Logs = Arc<Mutex<HashMap<String, Arc<Mutex<Ring>>>>>;

#[derive(Default)]
pub struct Supervisor {
    procs: Mutex<HashMap<String, Proc>>,
    logs: Logs,
}

/// Lines and bytes kept per link process.
const LINK_LINES: usize = 2000;
const LINK_BYTES: usize = 1 << 20;

/// Longest line kept from a link's output; the rest of a longer line is
/// dropped as it arrives, so one line never holds more than this.
const MAX_OUT_LINE: usize = 4096;

/// One finished line of a link's output: to the broker's stderr (as before
/// the pipe) and into `ring`.
fn take_line(raw: &[u8], cut: bool, ring: &Mutex<Ring>, id: &str, err: bool) {
    let raw = String::from_utf8_lossy(raw);
    let raw = raw.trim_end_matches('\r');
    eprintln!("{raw}{}", if cut { "…" } else { "" });
    let text = strip_ansi(raw);
    // `<time> <LEVEL> <target>: <message>`, as tracing's text output
    let level = text
        .split_whitespace()
        .take(3)
        .find_map(|w| match w {
            "ERROR" => Some(Level::ERROR),
            "WARN" => Some(Level::WARN),
            "INFO" => Some(Level::INFO),
            "DEBUG" => Some(Level::DEBUG),
            "TRACE" => Some(Level::TRACE),
            _ => None,
        })
        .unwrap_or(if err { Level::WARN } else { Level::INFO });
    ring.lock()
        .unwrap_or_else(|p| p.into_inner())
        .push(LogLine {
            t: now_ms(),
            level,
            target: if err { "stderr" } else { "stdout" }.into(),
            link: Some(id.to_owned()),
            message: text,
        });
}

/// Read `out` until it closes, in chunks: each line (at most
/// [`MAX_OUT_LINE`] bytes) goes through [`take_line`]. Reading never stops
/// while the child runs, so a full pipe never blocks it.
async fn drain(
    mut out: impl tokio::io::AsyncRead + Unpin,
    ring: Arc<Mutex<Ring>>,
    id: String,
    err: bool,
) {
    use tokio::io::AsyncReadExt;
    let mut chunk = [0u8; 8192];
    let mut line: Vec<u8> = Vec::with_capacity(256);
    let mut cut = false;
    loop {
        let n = match out.read(&mut chunk).await {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        for &b in &chunk[..n] {
            if b == b'\n' {
                take_line(&line, cut, &ring, &id, err);
                line.clear();
                cut = false;
            } else if line.len() < MAX_OUT_LINE {
                line.push(b);
            } else {
                cut = true;
            }
        }
    }
    if !line.is_empty() {
        take_line(&line, cut, &ring, &id, err);
    }
}

fn set(state: &Mutex<ProcState>, s: ProcState) {
    *state.lock().unwrap_or_else(|p| p.into_inner()) = s;
}

#[cfg(unix)]
fn terminate(pid: u32) {
    use nix::sys::signal::{kill, Signal};
    use nix::unistd::Pid;
    if let Ok(pid) = i32::try_from(pid) {
        let _ = kill(Pid::from_raw(pid), Signal::SIGTERM);
    }
}

/// Kills what is left of the process group that `pid` led: a child that the link started ends
/// with it, also after a crash, and does not work on its files when the next one starts.
#[cfg(unix)]
fn end_group(pid: u32) {
    use nix::sys::signal::{killpg, Signal};
    use nix::unistd::Pid;
    // 0 and 1 are not a link's
    if let Some(pid) = i32::try_from(pid).ok().filter(|p| *p > 1) {
        match killpg(Pid::from_raw(pid), Signal::SIGKILL) {
            // no such group: nothing is left
            Ok(()) | Err(nix::errno::Errno::ESRCH) => {}
            Err(e) => warn!(pid, "what the link started may still run: {e}"),
        }
    }
}

impl Supervisor {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Start `spec` unless it is already supervised and alive.
    pub fn start(&self, spec: ProcSpec) {
        let mut procs = self.procs.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(p) = procs.get(&spec.id) {
            if !p.task.is_finished() {
                return;
            }
        }
        let (stop, rx) = watch::channel(false);
        let state = Arc::new(Mutex::new(ProcState::Starting));
        let id = spec.id.clone();
        let ring = self
            .logs
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .entry(id.clone())
            .or_insert_with(|| Arc::new(Mutex::new(Ring::new(LINK_LINES, LINK_BYTES))))
            .clone();
        let runs = Arc::new(Mutex::new(Runs::default()));
        let task = tokio::spawn(monitor(spec, rx, state.clone(), runs.clone(), ring));
        let proc = Proc {
            stop,
            task,
            state,
            runs,
        };
        procs.insert(id, proc);
    }

    /// The last output of link process `id` (see [`Ring::tail`]).
    pub fn log_tail(&self, id: &str, n: usize, min: Level, contains: &str) -> Vec<LogLine> {
        let ring = self
            .logs
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(id)
            .cloned();
        ring.map(|r| {
            r.lock()
                .unwrap_or_else(|p| p.into_inner())
                .tail(n, min, contains, None)
        })
        .unwrap_or_default()
    }

    /// Forget the output of a removed link.
    pub fn forget_log(&self, id: &str) {
        self.logs
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(id);
    }

    /// SIGTERM, wait up to 10 s, then kill. No-op if not supervised.
    pub async fn stop(&self, id: &str) {
        let p = self
            .procs
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(id);
        if let Some(p) = p {
            p.stop.send_replace(true);
            let _ = p.task.await;
        }
    }

    /// [`Self::stop`] of every process, at the same time: one that takes long holds no other.
    pub async fn stop_all(&self) {
        let all = std::mem::take(&mut *self.procs.lock().unwrap_or_else(|p| p.into_inner()));
        for p in all.values() {
            p.stop.send_replace(true);
        }
        for p in all.into_values() {
            let _ = p.task.await;
        }
    }

    /// Whether the process `id` keeps ending soon after its start, by itself: it polls nothing,
    /// and its state alone (`Starting`) does not say so. Not one that runs well again, and
    /// not one whose isolation was refused ([`ProcState::Failed`] without a short run).
    pub fn ending(&self, id: &str) -> Option<Ending> {
        let procs = self.procs.lock().unwrap_or_else(|p| p.into_inner());
        let p = procs.get(id)?;
        let state = *p.state.lock().unwrap_or_else(|p| p.into_inner());
        let runs = p.runs.lock().unwrap_or_else(|p| p.into_inner());
        let runs_well = runs.began.is_some_and(|b| b.elapsed() > HEALTHY_RUN);
        match state {
            ProcState::Failed if runs.short > 0 => Some(Ending::GivenUp),
            ProcState::Running(_) if runs_well => None,
            ProcState::Starting | ProcState::Running(_) | ProcState::Backoff
                if runs.short >= SHORT_RUNS_TOLD =>
            {
                Some(Ending::Again)
            }
            _ => None,
        }
    }

    pub fn state(&self, id: &str) -> Option<ProcState> {
        self.procs
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(id)
            .map(|p| *p.state.lock().unwrap_or_else(|p| p.into_inner()))
    }
}

/// Broker variables a link process may inherit (logging, locale, time zone).
const INHERITED_ENV: &[&str] = &["RUST_LOG", "RUST_BACKTRACE", "TZ", "LANG", "LC_ALL", "PATH"];

/// How one start of a link process ended.
enum Ended {
    /// It was told to stop, and did.
    Stopped,
    /// It did not start, or it ended by itself.
    Exited,
    /// Its isolation is not in place: another try says the same.
    Refused,
}

async fn monitor(
    spec: ProcSpec,
    mut stop: watch::Receiver<bool>,
    state: Arc<Mutex<ProcState>>,
    runs: Arc<Mutex<Runs>>,
    ring: Arc<Mutex<Ring>>,
) {
    let told = |short: u32, began: Option<Instant>| {
        *runs.lock().unwrap_or_else(|p| p.into_inner()) = Runs { short, began };
    };
    let mut restarts = 0u32;
    let mut backoff = Duration::from_secs(1);
    loop {
        set(&state, ProcState::Starting);
        let started = Instant::now();
        told(restarts, Some(started));
        match run_once(&spec, &mut stop, &state, &ring).await {
            Ended::Refused => {
                set(&state, ProcState::Failed);
                return;
            }
            Ended::Exited if !*stop.borrow() => {}
            Ended::Exited | Ended::Stopped => {
                set(&state, ProcState::Stopped);
                return;
            }
        }
        if started.elapsed() > HEALTHY_RUN {
            restarts = 0;
            backoff = Duration::from_secs(1);
        }
        restarts += 1;
        told(restarts, None);
        if restarts > spec.max_restarts {
            warn!(link = %spec.id, restarts, "giving up");
            set(&state, ProcState::Failed);
            return;
        }
        set(&state, ProcState::Backoff);
        tokio::select! {
            _ = tokio::time::sleep(backoff) => {}
            _ = stop.changed() => {
                set(&state, ProcState::Stopped);
                return;
            }
        }
        backoff = (backoff * 2).min(BACKOFF_MAX);
    }
}

/// Ends when the process is told to stop; what goes on then has [`STOP_GRACE`] more.
async fn stopped(stop: &mut watch::Receiver<bool>) {
    // without a sender it stops too, as while it runs
    let _ = stop.wait_for(|s| *s).await;
    tokio::time::sleep(STOP_GRACE).await;
}

/// One start of the process of `spec` to its end.
async fn run_once(
    spec: &ProcSpec,
    stop: &mut watch::Receiver<bool>,
    state: &Mutex<ProcState>,
    ring: &Arc<Mutex<Ring>>,
) -> Ended {
    let command = tokio::select! {
        c = spec.command() => c,
        // what is being prepared mostly ends at once, and then nothing works on the link's
        // files any more; one that does not end is left alone
        () = stopped(stop) => {
            set(state, ProcState::Stopping);
            return Ended::Stopped;
        }
    };
    let mut cmd = match command {
        Ok(c) => c,
        Err(e) => {
            warn!(link = %spec.id, "link process not started: {e}");
            return match e {
                NotReady::Refused(_) => Ended::Refused,
                NotReady::Files { .. }
                | NotReady::Encode(_)
                | NotReady::Thread(_)
                | NotReady::Ended(_)
                | NotReady::Busy
                | NotReady::Late => Ended::Exited,
            };
        }
    };
    if *stop.borrow() {
        return Ended::Stopped;
    }
    cmd.stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(false);
    #[cfg(unix)]
    cmd.process_group(0);
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            warn!(link = %spec.id, "spawn {}: {e}", spec.exe.display());
            return Ended::Exited;
        }
    };
    let pid = child.id().unwrap_or(0);
    if let Some(o) = child.stdout.take() {
        tokio::spawn(drain(o, ring.clone(), spec.id.clone(), false));
    }
    if let Some(e) = child.stderr.take() {
        tokio::spawn(drain(e, ring.clone(), spec.id.clone(), true));
    }
    info!(link = %spec.id, pid, "link process started");
    set(state, ProcState::Running(pid));
    let ended = ends(spec, stop, state, &mut child, pid).await;
    #[cfg(unix)]
    end_group(pid);
    ended
}

/// Waits for the end of `child`, by itself or because it was told to stop.
async fn ends(
    spec: &ProcSpec,
    stop: &mut watch::Receiver<bool>,
    state: &Mutex<ProcState>,
    child: &mut tokio::process::Child,
    pid: u32,
) -> Ended {
    tokio::select! {
        status = child.wait() => {
            warn!(link = %spec.id, ?status, "link process exited");
            let code = status.ok().and_then(|s| s.code());
            if spec.launched() && code == Some(isolation::REFUSED) {
                warn!(link = %spec.id, "its isolation is not in place (its log says what); not tried again");
                if let Some(h) = &spec.hold {
                    (h.refused)();
                }
                return Ended::Refused;
            }
            Ended::Exited
        }
        _ = stop.changed() => {
            set(state, ProcState::Stopping);
            #[cfg(unix)]
            terminate(pid);
            #[cfg(not(unix))]
            let _ = child.start_kill();
            if tokio::time::timeout(STOP_GRACE, child.wait()).await.is_err() {
                warn!(link = %spec.id, "no exit after SIGTERM; killing");
                let killed = tokio::time::timeout(KILL_GRACE, child.kill()).await;
                if killed.is_err() {
                    warn!(link = %spec.id, pid, "killed, and it has not ended yet");
                }
            }
            Ended::Stopped
        }
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn output_lines_are_bounded() {
        let ring = Arc::new(Mutex::new(Ring::new(100, 1 << 20)));
        let long = "x".repeat(100_000);
        let input = format!("2026 \u{1b}[33m WARN\u{1b}[0m a: first\n{long}\nlast");
        drain(input.as_bytes(), ring.clone(), "pm".into(), false).await;
        let lines = ring.lock().unwrap().tail(10, Level::TRACE, "", None);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].level, Level::WARN);
        assert_eq!(lines[0].message, "2026  WARN a: first");
        assert!(lines[1].message.len() <= MAX_OUT_LINE);
        assert_eq!(lines[2].message, "last");
    }

    fn spec(id: &str, script: &str, max: u32) -> ProcSpec {
        ProcSpec {
            id: id.into(),
            exe: "/bin/sh".into(),
            args: vec!["-c".into(), script.into()],
            env: vec![],
            max_restarts: max,
            cwd: None,
            hold: None,
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn stop_sends_sigterm() {
        let s = Supervisor::new();
        s.start(spec(
            "a",
            "trap 'exit 0' TERM; while true; do sleep 0.05; done",
            3,
        ));
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(matches!(s.state("a"), Some(ProcState::Running(_))));
        let t = Instant::now();
        s.stop("a").await;
        assert!(
            t.elapsed() < Duration::from_secs(5),
            "graceful, not the 10 s kill"
        );
        assert_eq!(s.state("a"), None);
    }

    /// A start the switch refuses, and a launcher that ends with [`isolation::REFUSED`], are
    /// not tried again; files that are not ready are, as a crash.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_refused_start_fails_at_once() {
        async fn failed(s: &Supervisor, id: &str, spec: ProcSpec) -> usize {
            let (tries, max) = (Arc::new(Mutex::new(0)), spec.max_restarts);
            let count = tries.clone();
            let hold = spec.hold.clone().unwrap();
            let prepare = move || {
                *count.lock().unwrap() += 1;
                (hold.prepare)()
            };
            s.start(ProcSpec {
                hold: Some(Hold {
                    launcher: spec.hold.as_ref().unwrap().launcher.clone(),
                    prepare: Arc::new(prepare),
                    refused: spec.hold.as_ref().unwrap().refused.clone(),
                }),
                ..spec
            });
            let deadline = Instant::now() + Duration::from_secs(5);
            while s.state(id) != Some(ProcState::Failed) {
                assert!(Instant::now() < deadline, "max {max}: {:?}", s.state(id));
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            let n = *tries.lock().unwrap();
            n
        }
        type Prepare = fn() -> Result<Policy, NotReady>;
        let refusals = Arc::new(Mutex::new(0));
        let count = refusals.clone();
        let told: Arc<dyn Fn() + Send + Sync> = Arc::new(move || *count.lock().unwrap() += 1);
        let held = |id: &str, launcher: Option<&str>, prepare: Prepare, max| ProcSpec {
            hold: Some(Hold {
                launcher: launcher.map(PathBuf::from),
                prepare: Arc::new(prepare),
                refused: told.clone(),
            }),
            ..spec(id, "exit 0", max)
        };
        let s = Supervisor::new();
        let no: Prepare = || Err(NotReady::Refused("required".into()));
        assert_eq!(failed(&s, "r", held("r", None, no, 5)).await, 1);
        let files: Prepare = || {
            Err(NotReady::Files {
                what: "tmp",
                source: std::io::ErrorKind::NotFound.into(),
            })
        };
        assert_eq!(failed(&s, "f", held("f", None, files, 1)).await, 2);
        // a launcher that finds its policy not in place
        let dir = std::env::temp_dir().join(format!("wyrm-launcher-{}", std::process::id()));
        std::fs::write(&dir, format!("#!/bin/sh\nexit {}\n", isolation::REFUSED)).unwrap();
        std::fs::set_permissions(&dir, std::os::unix::fs::PermissionsExt::from_mode(0o700))
            .unwrap();
        let yes: Prepare = || Ok(Policy::default());
        let l = dir.to_str().unwrap();
        assert_eq!(*refusals.lock().unwrap(), 0);
        assert_eq!(failed(&s, "l", held("l", Some(l), yes, 5)).await, 1);
        assert_eq!(
            *refusals.lock().unwrap(),
            1,
            "the launcher's refusal is told"
        );
        std::fs::remove_file(&dir).unwrap();
    }

    /// A preparation that does not end holds neither the stop of its link nor the end of the
    /// broker, which stops the other links meanwhile.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_start_that_hangs_stops() {
        let hangs = |id: &str| ProcSpec {
            hold: Some(Hold {
                launcher: None,
                prepare: Arc::new(|| loop {
                    std::thread::park();
                }),
                refused: Arc::new(|| {}),
            }),
            ..spec(id, "exit 0", 3)
        };
        let max = STOP_GRACE + Duration::from_secs(5);
        let s = Supervisor::new();
        s.start(hangs("one"));
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(s.state("one"), Some(ProcState::Starting));
        tokio::time::timeout(max, s.stop("one")).await.unwrap();
        for id in ["a", "b", "c"] {
            s.start(hangs(id));
        }
        let file = std::env::temp_dir().join(format!("wyrm-stopped-{}", std::process::id()));
        let script = format!(
            "trap 'echo x > {}; exit 0' TERM; while true; do sleep 0.05; done",
            file.display()
        );
        s.start(spec("runs", &script, 3));
        tokio::time::sleep(Duration::from_millis(300)).await;
        tokio::time::timeout(max, s.stop_all()).await.unwrap();
        assert!(file.exists() && s.state("a").is_none());
        std::fs::remove_file(&file).unwrap();
    }

    /// A child of the link ends with it, when it is stopped and when it ends by itself.
    #[tokio::test(flavor = "multi_thread")]
    async fn no_child_outlives_the_link() {
        use nix::{errno::Errno, sys::signal::kill, unistd::Pid};
        let file = std::env::temp_dir().join(format!("wyrm-child-{}", std::process::id()));
        for (id, then) in [("stopped", "exec sleep 60"), ("crashed", "exit 3")] {
            std::fs::remove_file(&file).ok();
            let s = Supervisor::new();
            let child = format!(
                "(trap '' TERM; exec sleep 61) & echo $! > {f}.p; mv {f}.p {f}; {then}",
                f = file.display()
            );
            s.start(spec(id, &child, 0));
            let until = Instant::now() + Duration::from_secs(10);
            let pid: i32 = loop {
                if let Ok(t) = std::fs::read_to_string(&file) {
                    break t.trim().parse().unwrap();
                }
                assert!(Instant::now() < until, "{id}: not started");
                tokio::time::sleep(Duration::from_millis(20)).await;
            };
            if id == "stopped" {
                s.stop(id).await;
            }
            while kill(Pid::from_raw(pid), None) != Err(Errno::ESRCH) {
                assert!(Instant::now() < until, "{id}: its child lives");
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        }
        std::fs::remove_file(&file).unwrap();
    }

    /// Told to stop while its start is prepared: the start that is ready then is not made.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_stop_during_the_preparation_starts_nothing() {
        let s = Supervisor::new();
        let file = std::env::temp_dir().join(format!("wyrm-started-{}", std::process::id()));
        s.start(ProcSpec {
            hold: Some(Hold {
                launcher: None,
                prepare: Arc::new(|| {
                    std::thread::sleep(Duration::from_millis(500));
                    Ok(Policy::default())
                }),
                refused: Arc::new(|| {}),
            }),
            ..spec("p", &format!("echo x > {}; sleep 30", file.display()), 3)
        });
        tokio::time::sleep(Duration::from_millis(100)).await;
        tokio::time::timeout(Duration::from_secs(5), s.stop("p"))
            .await
            .unwrap();
        assert!(!file.exists());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn crash_loop_gives_up() {
        let s = Supervisor::new();
        s.start(spec("b", "exit 3", 1));
        // first run, 1 s backoff, second run, then failed
        let deadline = Instant::now() + Duration::from_secs(5);
        while s.state("b") != Some(ProcState::Failed) {
            assert!(Instant::now() < deadline, "state {:?}", s.state("b"));
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert_eq!(s.ending("b"), Some(Ending::GivenUp));
    }

    /// A process that ends at each start is told while it is still started again: its state
    /// alone says `Starting` (#353). One end is not told, and a process that runs is not.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_process_that_keeps_ending_is_told() {
        let s = Supervisor::new();
        s.start(spec("ok", "sleep 30", 9));
        s.start(spec("b", "exit 3", 9));
        tokio::time::sleep(Duration::from_millis(300)).await;
        // one short run, in its first backoff
        assert_eq!(s.ending("b"), None);
        let deadline = Instant::now() + Duration::from_secs(5);
        while s.ending("b") != Some(Ending::Again) {
            assert!(Instant::now() < deadline, "state {:?}", s.state("b"));
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert_eq!(s.ending("ok"), None);
        assert_eq!(s.ending("nobody"), None);
        s.stop_all().await;
    }
}
