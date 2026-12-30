//! What the component form of a driver costs (ADR 0086, step 2): the framework with `mockdev`
//! compiled in against the same framework with `mockdev` as a component. `mockdev` has no
//! protocol and no I/O, so what differs is the boundary.
//!
//! ```text
//! cargo build --release -p wyrm-link-mock --lib --no-default-features --features wasm \
//!     --target wasm32-unknown-unknown
//! cargo run --release -p wyrm-link-mock --example driver_boundary -- \
//!     --component target/wasm32-unknown-unknown/release/wyrm_link_mock.wasm
//! ```
//!
//! It needs the two files and nothing else, so for a board copy them there and run
//! `./driver_boundary --component wyrm_link_mock.wasm`. How to build it for a board is in
//! ADR 0086, "Step 2 as built".
//!
//! - `--secs <n>`: the length of a CPU window (10).
//! - `--runs <n>`: the runs of each case; the table has the median of each figure (3).
//! - `--only <word>`: only the cases whose name has the word.
//!
//! Each run is a process of its own and prints one `PERF` line; the table comes last.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "a bench: a failed step ends it"
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};
use wyrm_bench::{Lat, Perf, Usage};
use wyrm_core::{Perm, Value};
use wyrm_link_mock::df::MockDev;
use wyrm_link_sdk::driver::{Framework, Tree};
use wyrm_link_sdk::{Link, TestHarness};
use wyrm_link_wasm::driver::DriverConfig;
use wyrm_link_wasm::DriverLink;
use wyrm_wasm_cache::{CodeCache, Limits};

wyrm_core::name_enum! {
    /// Where the driver runs.
    enum Form as "form" without codec {
        Native => "native",
        Component => "component",
        /// The component, its compiled code kept on disk by an earlier start (ADR 0086). The
        /// start cases only.
        Cached => "cached",
    }
}

wyrm_core::name_enum! {
    /// What a case measures.
    enum What as "case" without codec {
        /// CPU of the link while it polls.
        Cpu => "cpu",
        /// A `~set` with its read-back beside the polls.
        Set => "set",
        /// Private memory at rest.
        Memory => "memory",
        /// The same, with one component for all links: the host compiles it once.
        Shared => "memory-shared",
        /// From the start of the link to its first value.
        Start => "start",
        /// The start with a tree of 10 000 points.
        Tree => "tree",
    }
}

/// Links, connections of each, devices of each, points of each, poll period.
#[derive(Clone, Copy)]
struct Shape {
    links: usize,
    conns: usize,
    devs: usize,
    points: usize,
    poll_ms: u32,
}

impl Shape {
    const fn new(links: usize, conns: usize, devs: usize, points: usize, poll_ms: u32) -> Self {
        Self {
            links,
            conns,
            devs,
            points,
            poll_ms,
        }
    }

    fn name(self) -> String {
        format!(
            "{}x{}x{}x{}@{}ms",
            self.links, self.conns, self.devs, self.points, self.poll_ms
        )
    }

    fn per_s(self) -> (f64, f64) {
        let polls = (self.conns * self.devs) as f64 * 1000.0 / f64::from(self.poll_ms);
        (polls, polls * self.points as f64)
    }

    fn tree(self) -> Tree {
        let map = |kv: Vec<(String, Value)>| Value::Map(kv.into_iter().collect());
        let point = |i: usize| {
            map(vec![
                ("kind".into(), "counter".into()),
                ("poll_s".into(), Value::Float(f64::from(self.poll_ms) / 1e3)),
                ("writable".into(), Value::Bool(true)),
                // configs that differ, as those of a real tree do
                ("initial".into(), Value::Float(i as f64)),
            ])
        };
        // `mockdev` keeps the values of a connection by point name, so names differ by device
        let dev = |d: usize| {
            let points = (0..self.points).map(|i| (format!("p{d}_{i}"), point(i)));
            map(vec![("points".into(), map(points.collect()))])
        };
        let devs = (0..self.devs).map(|i| (format!("d{i}"), dev(i)));
        let conn = map(vec![("devices".into(), map(devs.collect()))]);
        let conns = (0..self.conns).map(|i| (format!("c{i}"), conn.clone()));
        Tree(map(vec![("connections".into(), map(conns.collect()))]))
    }

    /// One point of every device: enough to see a poll that was missed.
    fn sample(self) -> Vec<String> {
        let mut v = Vec::new();
        for c in 0..self.conns {
            for d in 0..self.devs {
                if let Some(p) = self.points.checked_sub(1) {
                    v.push(format!("c{c}/d{d}/p{d}_{p}"));
                }
            }
        }
        v
    }
}

struct Case {
    what: What,
    shape: Shape,
}

fn cases() -> Vec<Case> {
    let of = |what, links, conns, devs, points, poll_ms| Case {
        what,
        shape: Shape::new(links, conns, devs, points, poll_ms),
    };
    vec![
        of(What::Cpu, 1, 1, 5, 100, 1000),
        of(What::Cpu, 1, 1, 10, 100, 1000),
        of(What::Cpu, 1, 1, 100, 100, 1000),
        // as many polls as values: what a poll costs
        of(What::Cpu, 1, 1, 100, 1, 100),
        of(What::Set, 1, 1, 10, 100, 1000),
        // no connection: what the process has without the driver at work
        of(What::Memory, 1, 0, 0, 0, 1000),
        of(What::Memory, 1, 1, 1, 50, 1000),
        of(What::Memory, 1, 4, 1, 50, 1000),
        of(What::Memory, 1, 10, 1, 50, 1000),
        // more links, each with a component of its own: what one more link adds
        of(What::Memory, 2, 1, 1, 50, 1000),
        of(What::Memory, 4, 1, 1, 50, 1000),
        of(What::Shared, 4, 1, 1, 50, 1000),
        of(What::Start, 1, 1, 1, 50, 1000),
        of(What::Tree, 1, 1, 10, 1000, 3_600_000),
    ]
}

// ---------- a case, in a process of its own ----------

/// The part of the private memory that no file backs, bytes (Linux only). The rest is pages of
/// the program that only this process has mapped, which the system may drop.
fn anonymous() -> Option<u64> {
    let s = std::fs::read_to_string("/proc/self/smaps_rollup").ok()?;
    let line = s.lines().find(|l| l.starts_with("Anonymous:"))?;
    Some(line.split_whitespace().nth(1)?.parse::<u64>().ok()? * 1024)
}

/// Private memory of this process, bytes.
fn private() -> Option<u64> {
    if let Ok(s) = std::fs::read_to_string("/proc/self/smaps_rollup") {
        let kib: u64 = s
            .lines()
            .filter(|l| l.starts_with("Private_Clean:") || l.starts_with("Private_Dirty:"))
            .filter_map(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())
            .sum();
        return Some(kib * 1024);
    }
    // macOS: `Physical footprint:         17.6M`
    let out = Command::new("vmmap")
        .args(["-summary", &std::process::id().to_string()])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let word = text
        .split("Physical footprint:")
        .nth(1)?
        .split_whitespace()
        .next()?;
    let unit = match word.chars().last()? {
        'K' => 1024.0,
        'M' => 1_048_576.0,
        'G' => 1_073_741_824.0,
        _ => 1.0,
    };
    let n: f64 = word.trim_end_matches(['K', 'M', 'G']).parse().ok()?;
    Some((n * unit) as u64)
}

fn value<L: Link>(h: &TestHarness<L>, path: &str) -> Option<f64> {
    h.ctx().last(path)?.v.as_f64()
}

/// Every point of `sample` has a value.
async fn first<L: Link>(h: &TestHarness<L>, sample: &[String]) {
    let end = Instant::now() + Duration::from_secs(600);
    for p in sample {
        while value(h, p).is_none() {
            assert!(Instant::now() < end, "no value of {p}");
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    }
}

async fn run<L: Link>(
    what: What,
    shape: Shape,
    secs: u64,
    cfg: impl Fn(usize) -> L::Config,
    name: &str,
) {
    let sample = shape.sample();
    let begun = Usage::read();
    let h = TestHarness::<L>::start(cfg(0)).await;
    let started = begun.at.elapsed();
    first(&h, &sample).await;
    let first_value = begun.at.elapsed();
    let mut more = Vec::new();
    for i in 1..shape.links {
        let h = TestHarness::<L>::start(cfg(i)).await;
        first(&h, &sample).await;
        more.push(h);
    }
    let perf = Perf::new(name);
    let perf = match what {
        What::Cpu => {
            tokio::time::sleep(Duration::from_secs(2)).await;
            let counts =
                |h: &TestHarness<L>| -> f64 { sample.iter().filter_map(|p| value(h, p)).sum() };
            let (a, was) = (Usage::read(), counts(&h));
            tokio::time::sleep(Duration::from_secs(secs)).await;
            let (b, now) = (Usage::read(), counts(&h));
            let wall = b.wall_since(&a).as_secs_f64();
            let (polls, values) = shape.per_s();
            let done = (now - was) / wall;
            // an edge of the window cuts one poll of a device
            let slack = sample.len() as f64 / wall;
            perf.n((now - was) as u64)
                .per_s(values)
                .cpu_pct(b.cpu_pct_since(&a))
                .field("cpu_ms_s", format!("{:.3}", b.cpu_pct_since(&a) * 10.0))
                .num("polls_s", done)
                .num("missed_s", (polls - done - slack).max(0.0))
        }
        What::Set => {
            let path = sample.first().cloned().expect("a point");
            let mut lat = Lat::new();
            for i in 0..300u32 {
                // the polls of ten devices at 1 s are met at every phase
                tokio::time::sleep(Duration::from_millis(17)).await;
                let ptok = h.ptok(Perm::Write);
                let t = Instant::now();
                let a = h.set(&path, f64::from(i) * 1e6, Some(ptok)).await;
                lat.push(t.elapsed());
                assert!(a.err.is_none(), "{a:?}");
            }
            perf.lat(&mut lat)
        }
        What::Memory | What::Shared => {
            tokio::time::sleep(Duration::from_secs(5)).await;
            let mib = |b: Option<u64>| b.map_or(f64::NAN, |b| b as f64 / 1_048_576.0);
            perf.rss(Usage::read().rss_bytes)
                .num("private_mib", mib(private()))
                .num("anon_mib", mib(anonymous()))
        }
        What::Start | What::Tree => {
            let used = Usage::read();
            let cpu = used.cpu_s.zip(begun.cpu_s).map_or(f64::NAN, |(b, a)| b - a);
            let peak = used
                .peak_rss_bytes
                .map_or(f64::NAN, |b| b as f64 / 1_048_576.0);
            perf.num("start_ms", started.as_secs_f64() * 1e3)
                .num("first_value_ms", first_value.as_secs_f64() * 1e3)
                .num("cpu_ms", cpu * 1e3)
                .num("peak_rss_mib", peak)
        }
    };
    println!("{perf}");
    h.stop().await;
    for h in more {
        h.stop().await;
    }
}

/// The most links of a case.
const LINKS: usize = 4;

fn package(i: usize) -> String {
    format!("mockdev{i}")
}

/// The component as [`LINKS`] packages in a store of this process. A custom section makes each
/// another component, which the host compiles by itself.
fn store(file: &str) -> PathBuf {
    let bytes = std::fs::read(file).unwrap_or_else(|e| panic!("{file}: {e}"));
    // a core module, as cargo makes it, or a component
    let component = match wyrm_wasm_host::component_world(&bytes) {
        Ok(_) => bytes,
        Err(_) => wit_component::ComponentEncoder::default()
            .module(&bytes)
            .expect("a module of `export_driver!`")
            .encode()
            .expect("componentize"),
    };
    let root = std::env::temp_dir().join(format!("wyrm-boundary-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    for i in 0..LINKS {
        let mut own = component.clone();
        // section 0, 2 bytes long: a name of one byte
        own.extend([0, 2, 1, b'0' + u8::try_from(i).unwrap()]);
        std::fs::write(root.join(format!("{}.wasm", package(i))), own).unwrap();
    }
    root
}

/// The compiled code of the components is kept below the store `root`, as the broker keeps it
/// in its `data_dir`.
fn cache(root: &str) -> Arc<CodeCache> {
    let data = Path::new(root).join("data");
    std::fs::create_dir_all(&data).unwrap();
    let cache = Arc::new(CodeCache::open(&data, Limits::default(), &[7; 32]).unwrap());
    wyrm_link_wasm::set_code_cache(Some(cache.clone()));
    cache
}

/// The forms of a case.
fn forms(c: &Case) -> impl Iterator<Item = Form> + '_ {
    let all = Form::ALL.iter().copied();
    all.filter(|f| *f != Form::Cached || matches!(c.what, What::Start | What::Tree))
}

fn child(args: &Args, form: Form, name: &str) {
    // as the broker does at its start
    wyrm_malloc::return_large_buffers();
    let all = cases();
    let case = all
        .iter()
        .find(|c| label(c) == name)
        .unwrap_or_else(|| panic!("no case {name}"));
    let line = format!("{name}/{}", form.name());
    let tree = || case.shape.tree();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        match form {
            Form::Native => {
                run::<Framework<MockDev>>(case.what, case.shape, args.secs, |_| tree(), &line)
                    .await;
            }
            Form::Component | Form::Cached => {
                let kept = (form == Form::Cached).then(|| cache(&args.component));
                wyrm_link_wasm::set_component_root(PathBuf::from(&args.component));
                let cfg = |i| DriverConfig {
                    component: package(if case.what == What::Shared { 0 } else { i }),
                    memory_mb: 64,
                    call_ms: 2000,
                    net: Default::default(),
                    serial: Default::default(),
                    opener: Default::default(),
                    tree: tree(),
                };
                run::<DriverLink>(case.what, case.shape, args.secs, cfg, &line).await;
                // the figures are out: the next start finds the file
                if let Some(c) = kept {
                    c.settle();
                }
            }
        }
    });
}

// ---------- all cases ----------

struct Args {
    component: String,
    secs: u64,
    only: String,
    /// Runs of each case; the table has the median of each figure.
    runs: usize,
    /// `<case> <form>`: this process is one case.
    child: Option<(String, Form)>,
}

fn args() -> Args {
    let mut a = Args {
        component: String::new(),
        secs: 10,
        only: String::new(),
        runs: 3,
        child: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(k) = it.next() {
        let mut next = || it.next().unwrap_or_else(|| panic!("{k}: a value"));
        match k.as_str() {
            "--component" => a.component = next(),
            "--secs" => a.secs = next().parse().expect("--secs: a number"),
            "--only" => a.only = next(),
            "--runs" => a.runs = next().parse().expect("--runs: a number"),
            "--case" => {
                let name = next();
                a.child = Some((name, Form::from_name(&next()).expect("a form")));
            }
            _ => panic!("unknown argument {k}: --component <file> [--secs <n>] [--runs <n>] [--only <word>]"),
        }
    }
    assert!(!a.component.is_empty(), "--component <file>");
    a
}

fn label(c: &Case) -> String {
    format!("{}/{}", c.what.name(), c.shape.name())
}

/// The numbers of a `PERF` line by name.
fn numbers(line: &str) -> BTreeMap<String, f64> {
    line.split_whitespace()
        .filter_map(|w| w.split_once('='))
        .filter_map(|(k, v)| Some((k.to_owned(), v.parse().ok()?)))
        .collect()
}

fn main() {
    let a = args();
    if let Some((name, form)) = &a.child {
        return child(&a, *form, name);
    }
    let root = store(&a.component);
    let me = std::env::current_exe().unwrap();
    let mut got: BTreeMap<String, BTreeMap<String, f64>> = BTreeMap::new();
    let mut names = Vec::new();
    for c in cases() {
        let name = label(&c);
        if !name.contains(&a.only) {
            continue;
        }
        for form in forms(&c) {
            if form == Form::Cached {
                // the first start compiles and keeps the code; it is printed and not counted
                spawn(&me, &root, &a, &name, form);
            }
            let runs: Vec<BTreeMap<String, f64>> = (0..a.runs.max(1))
                .map(|_| spawn(&me, &root, &a, &name, form))
                .collect();
            got.insert(format!("{name}/{}", form.name()), median(&runs));
        }
        names.push((c, name));
    }
    if let Err(e) = std::fs::remove_dir_all(&root) {
        eprintln!("{}: {e}", root.display());
    }
    table(&names, &got);
}

/// One case in a process of its own: the numbers of its line, which is printed.
fn spawn(me: &Path, root: &Path, a: &Args, name: &str, form: Form) -> BTreeMap<String, f64> {
    let out = Command::new(me)
        .arg("--component")
        .arg(root)
        .args(["--secs", &a.secs.to_string()])
        .args(["--case", name, form.name()])
        .stderr(std::process::Stdio::inherit())
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{name} {}: {text}", form.name());
    let line = text.lines().find(|l| l.starts_with("PERF")).unwrap_or("");
    println!("{line}");
    numbers(line)
}

fn median(runs: &[BTreeMap<String, f64>]) -> BTreeMap<String, f64> {
    let keys = runs.first().into_iter().flat_map(|r| r.keys());
    keys.map(|k| {
        let mut v: Vec<f64> = runs.iter().filter_map(|r| r.get(k).copied()).collect();
        v.sort_by(f64::total_cmp);
        (k.clone(), v[v.len() / 2])
    })
    .collect()
}

fn table(names: &[(Case, String)], got: &BTreeMap<String, BTreeMap<String, f64>>) {
    let of = |name: &str, form: Form, col: &str| {
        got.get(&format!("{name}/{}", form.name()))
            .and_then(|m| m.get(col))
            .copied()
            .unwrap_or(f64::NAN)
    };
    let both =
        |name: &str, col: &str| (of(name, Form::Native, col), of(name, Form::Component, col));
    println!(
        "\n{:<44} {:>10} {:>10} {:>8} {:>10}",
        "figure", "native", "component", "ratio", "added"
    );
    let row = |what: &str, (n, c): (f64, f64)| {
        println!(
            "{what:<44} {n:>10.2} {c:>10.2} {:>8.2} {:>10.2}",
            c / n,
            c - n
        );
    };
    let mut cost: Vec<(f64, f64, f64)> = Vec::new();
    for (c, name) in names {
        match c.what {
            What::Cpu => {
                let cpu = both(name, "cpu_ms_s");
                row(&format!("{name} cpu ms/s"), cpu);
                row(&format!("{name} polls missed/s"), both(name, "missed_s"));
                let (polls, values) = c.shape.per_s();
                cost.push((polls, values, (cpu.1 - cpu.0) * 1e3));
            }
            What::Set => {
                row(&format!("{name} p50 us"), both(name, "p50_us"));
                row(&format!("{name} p99 us"), both(name, "p99_us"));
            }
            What::Memory | What::Shared => {
                row(&format!("{name} private MiB"), both(name, "private_mib"));
                row(&format!("{name} anonymous MiB"), both(name, "anon_mib"));
            }
            What::Start | What::Tree => {
                for col in ["start_ms", "first_value_ms", "cpu_ms", "peak_rss_mib"] {
                    row(&format!("{name} {col}"), both(name, col));
                    let kept = (of(name, Form::Native, col), of(name, Form::Cached, col));
                    row(&format!("  code kept: {col}"), kept);
                }
            }
        }
    }
    // the added CPU as a part of a second that is always there, one a poll and one a value
    if let [one, _, two, three] = cost.as_slice() {
        let row = |c: &(f64, f64, f64)| [1.0, c.0, c.1];
        let m = [row(one), row(two), row(three)];
        let y = [one.2, two.2, three.2];
        let det = |m: [[f64; 3]; 3]| {
            m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
                - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
                + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
        };
        // Cramer's rule: column `i` is the measured one
        let part = |i: usize| {
            let mut c = m;
            for (row, y) in c.iter_mut().zip(y) {
                row[i] = y;
            }
            det(c) / det(m)
        };
        println!(
            "\nadded by the component: {:.0} us a second, {:.1} us a poll, {:.2} us a value",
            part(0),
            part(1),
            part(2)
        );
    }
}
