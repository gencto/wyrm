//! An in-process RouterOS API server for tests and demos (feature `sim`).
//!
//! It speaks the API's words and sentences over TCP (or TLS with a
//! certificate the caller gives) and models a small hAP: `/system/resource`,
//! `/system/identity`, `/system/routerboard`, `/interface` (five ethernet
//! ports and a wireless one, byte counters that grow while running),
//! `/ip/dhcp-server/lease` and `/interface/wireless/registration-table`.
//!
//! Commands: `/login`, `<menu>/print` (`.proplist`, queries `?name=value`,
//! `?name`, `?-name`, `?<name=value`, `?>name=value`), `<menu>/set`
//! (`.id` as `*N` or the item's name; a menu of one item without it),
//! `/interface/monitor-traffic` (one sample with `once`, else every 100 ms
//! until `/cancel`), `/cancel`, `/system/reboot`. Each command is answered
//! by a task of its own, so a slow answer does not hold back the next.
//!
//! Failure modes: [`Router::silent`] (reads, never answers),
//! [`Router::delay_ms`] (every answer that late), [`Router::trap_menus`]
//! (a print there is refused), [`Router::legacy_login`] (asks for the
//! challenge of RouterOS before 6.43), [`Router::flood`] (sentences without
//! end), [`Router::close_all`].

use crate::api::{encode_sentence, parse_sentence};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

/// Items of one menu.
#[derive(Debug, Clone, Default)]
pub struct Menu {
    /// A menu of one item without `.id` (`/system/resource`).
    pub single: bool,
    pub items: Vec<BTreeMap<String, String>>,
}

/// What a router sends without end, in place of its answer ([`Router::flood`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flood {
    /// The end of another command.
    OtherTag,
    /// Rows of the command asked.
    Rows,
    /// Sentences without a word.
    Empty,
}

/// The simulated router.
#[derive(Debug)]
pub struct Router {
    pub user: String,
    pub password: String,
    pub menus: BTreeMap<String, Menu>,
    pub uptime_ms: u64,
    pub silent: bool,
    pub delay_ms: u64,
    pub trap_menus: BTreeSet<String>,
    pub legacy_login: bool,
    /// Commands after the login are answered by this, until it is taken away.
    pub flood: Option<Flood>,
    /// Successful logins.
    pub logins: u32,
    /// Every command word received, in order.
    pub log: Vec<String>,
    /// Bumped by [`Router::close_all`]: connections of an older one close.
    generation: u64,
}

impl Router {
    /// Close every connection now.
    pub fn close_all(&mut self) {
        self.generation += 1;
    }

    /// The item of `menu` whose `name` is `name`.
    pub fn item_mut(&mut self, menu: &str, name: &str) -> Option<&mut BTreeMap<String, String>> {
        self.menus
            .get_mut(menu)?
            .items
            .iter_mut()
            .find(|i| prop(i, "name") == Some(name))
    }

    fn menu_mut(&mut self, path: &str) -> Option<&mut Menu> {
        self.menus.get_mut(path)
    }

    fn new() -> Router {
        let mut menus = BTreeMap::new();
        let one = |kv: &[(&str, &str)]| Menu {
            single: true,
            items: vec![kv
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect()],
        };
        menus.insert(
            "/system/resource".to_owned(),
            one(&[
                ("cpu-load", "3"),
                ("free-memory", "54177792"),
                ("total-memory", "134217728"),
                ("free-hdd-space", "2449408"),
                ("version", "7.16.2 (stable)"),
                ("board-name", "hAP ac^2"),
                ("architecture-name", "arm"),
            ]),
        );
        menus.insert("/system/identity".to_owned(), one(&[("name", "MikroTik")]));
        menus.insert(
            "/system/routerboard".to_owned(),
            one(&[
                ("routerboard", "true"),
                ("model", "RBD52G-5HacD2HnD"),
                ("serial-number", "SIM000000001"),
                ("current-firmware", "7.16.2"),
            ]),
        );
        let mut ifaces = Vec::new();
        for (n, (name, kind, running)) in [
            ("ether1", "ether", "true"),
            ("ether2", "ether", "true"),
            ("ether3", "ether", "false"),
            ("ether4", "ether", "false"),
            ("ether5", "ether", "false"),
            ("wlan1", "wlan", "true"),
        ]
        .into_iter()
        .enumerate()
        {
            ifaces.push(BTreeMap::from([
                (".id".to_owned(), format!("*{}", n + 1)),
                ("name".to_owned(), name.to_owned()),
                ("type".to_owned(), kind.to_owned()),
                ("running".to_owned(), running.to_owned()),
                ("disabled".to_owned(), "false".to_owned()),
                ("rx-byte".to_owned(), "0".to_owned()),
                ("tx-byte".to_owned(), "0".to_owned()),
                ("link-downs".to_owned(), "0".to_owned()),
                ("comment".to_owned(), String::new()),
            ]));
        }
        menus.insert(
            "/interface".to_owned(),
            Menu {
                single: false,
                items: ifaces,
            },
        );
        let lease = |id: &str, addr: &str, status: &str| {
            BTreeMap::from([
                (".id".to_owned(), id.to_owned()),
                ("address".to_owned(), addr.to_owned()),
                ("status".to_owned(), status.to_owned()),
            ])
        };
        menus.insert(
            "/ip/dhcp-server/lease".to_owned(),
            Menu {
                single: false,
                items: vec![
                    lease("*1", "192.168.88.10", "bound"),
                    lease("*2", "192.168.88.11", "bound"),
                    lease("*3", "192.168.88.12", "waiting"),
                ],
            },
        );
        let station = |id: &str, mac: &str, signal: &str| {
            BTreeMap::from([
                (".id".to_owned(), id.to_owned()),
                ("mac-address".to_owned(), mac.to_owned()),
                ("interface".to_owned(), "wlan1".to_owned()),
                ("signal-strength".to_owned(), signal.to_owned()),
            ])
        };
        menus.insert(
            "/interface/wireless/registration-table".to_owned(),
            Menu {
                single: false,
                items: vec![
                    station("*1", "02:00:00:00:00:01", "-61"),
                    station("*2", "02:00:00:00:00:02", "-70"),
                ],
            },
        );
        Router {
            user: "wyrm".into(),
            password: "wyrm-pass".into(),
            menus,
            uptime_ms: 0,
            silent: false,
            delay_ms: 0,
            trap_menus: BTreeSet::new(),
            legacy_login: false,
            flood: None,
            logins: 0,
            log: Vec::new(),
            generation: 0,
        }
    }

    /// 100 ms of time: uptime, and the counters of running interfaces
    /// (10 Mbit/s in, 2 Mbit/s out).
    fn tick(&mut self) {
        self.uptime_ms += 100;
        if let Some(m) = self.menu_mut("/interface") {
            for i in &mut m.items {
                if prop(i, "running") != Some("true") {
                    continue;
                }
                for (k, by) in [("rx-byte", 125_000u64), ("tx-byte", 25_000)] {
                    let n: u64 = i.get(k).and_then(|v| v.parse().ok()).unwrap_or(0);
                    i.insert(k.to_owned(), (n + by).to_string());
                }
            }
        }
    }

    fn reboot(&mut self) {
        self.uptime_ms = 0;
        if let Some(m) = self.menu_mut("/interface") {
            for i in &mut m.items {
                i.insert("rx-byte".into(), "0".into());
                i.insert("tx-byte".into(), "0".into());
            }
        }
        self.close_all();
    }
}

/// `1w2d3h4m5s` as RouterOS 7 prints it.
pub fn format_duration(ms: u64) -> String {
    let mut s = ms / 1000;
    let mut out = String::new();
    for (unit, size) in [("w", 604_800), ("d", 86_400), ("h", 3_600), ("m", 60)] {
        if s >= size {
            out.push_str(&format!("{}{unit}", s / size));
            s %= size;
        }
    }
    out.push_str(&format!("{s}s"));
    out
}

/// A property of an item.
fn prop<'a>(item: &'a BTreeMap<String, String>, name: &str) -> Option<&'a str> {
    item.get(name).map(String::as_str)
}

pub type Shared = Arc<Mutex<Router>>;

/// A server on `addr` (plain API).
pub async fn spawn(addr: &str) -> std::io::Result<(SocketAddr, Shared, JoinHandle<()>)> {
    serve(addr, None).await
}

/// A server on `addr` (API-SSL with `tls`).
pub async fn spawn_tls(
    addr: &str,
    tls: Arc<rustls::ServerConfig>,
) -> std::io::Result<(SocketAddr, Shared, JoinHandle<()>)> {
    serve(addr, Some(tokio_rustls::TlsAcceptor::from(tls))).await
}

async fn serve(
    addr: &str,
    tls: Option<tokio_rustls::TlsAcceptor>,
) -> std::io::Result<(SocketAddr, Shared, JoinHandle<()>)> {
    let l = TcpListener::bind(addr).await?;
    let local = l.local_addr()?;
    let router: Shared = Arc::new(Mutex::new(Router::new()));
    let r = router.clone();
    let task = tokio::spawn(async move {
        let ticker = {
            let r = r.clone();
            tokio::spawn(async move {
                let mut every = tokio::time::interval(Duration::from_millis(100));
                loop {
                    every.tick().await;
                    lock(&r).tick();
                }
            })
        };
        while let Ok((s, _)) = l.accept().await {
            // each sentence is its own write: no Nagle delay behind a delayed ACK
            s.set_nodelay(true).unwrap_or_default();
            let r = r.clone();
            match &tls {
                None => {
                    tokio::spawn(connection(s, r));
                }
                Some(acc) => {
                    let acc = acc.clone();
                    tokio::spawn(async move {
                        if let Ok(s) = acc.accept(s).await {
                            connection(s, r).await;
                        }
                    });
                }
            }
        }
        ticker.abort();
    });
    Ok((local, router, task))
}

fn lock(r: &Shared) -> std::sync::MutexGuard<'_, Router> {
    r.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[derive(Clone)]
struct Out {
    sentences: mpsc::UnboundedSender<Vec<u8>>,
    /// Goes out as fast as the other end reads, and no faster.
    flood: mpsc::Sender<Vec<u8>>,
}

fn send(out: &Out, words: &[String]) {
    out.sentences
        .send(encode_sentence(words))
        .unwrap_or_default();
}

/// Answer `c` by the router's flood, if it has one, until it is taken away or the connection
/// ends; `false`: it has none.
async fn flood(c: &Cmd, r: &Shared, out: &Out) -> bool {
    let Some(what) = lock(r).flood else {
        return false;
    };
    let one = match what {
        Flood::OtherTag => {
            let other = Cmd::parse(vec![String::new(), ".tag=0".to_owned()]);
            encode_sentence(&other.reply("!done", &BTreeMap::new()))
        }
        Flood::Rows => {
            let row = BTreeMap::from([("name".to_owned(), "ether1".to_owned())]);
            encode_sentence(&c.reply("!re", &row))
        }
        Flood::Empty => vec![0],
    };
    let many = one.repeat(64 * 1024 / one.len());
    while lock(r).flood == Some(what) {
        if out.flood.send(many.clone()).await.is_err() {
            break;
        }
    }
    true
}

/// One connection: a reader that answers each command on a task of its
/// own, and a writer.
async fn connection<S: AsyncRead + AsyncWrite + Unpin + Send + 'static>(s: S, r: Shared) {
    let (mut rd, mut wr) = tokio::io::split(s);
    let (sentences, mut rx) = mpsc::unbounded_channel::<Vec<u8>>();
    let (flood, mut more) = mpsc::channel::<Vec<u8>>(1);
    let tx = Out { sentences, flood };
    let writer = tokio::spawn(async move {
        loop {
            let next = tokio::select! {
                b = rx.recv() => b,
                Some(b) = more.recv() => Some(b),
            };
            let Some(b) = next else { break };
            if wr.write_all(&b).await.is_err() {
                break;
            }
        }
        wr.shutdown().await.unwrap_or_default();
    });
    let generation = lock(&r).generation;
    let logged_in = Arc::new(Mutex::new(false));
    let streams: Arc<Mutex<HashMap<String, JoinHandle<()>>>> = Arc::default();
    let mut buf = Vec::new();
    let mut tick = tokio::time::interval(Duration::from_millis(20));
    'conn: loop {
        while let Ok(Some((words, used))) = parse_sentence(&buf) {
            buf.drain(..used);
            if words.is_empty() {
                continue;
            }
            let (r, tx, li, st) = (r.clone(), tx.clone(), logged_in.clone(), streams.clone());
            tokio::spawn(async move { command(words, r, tx, li, st).await });
        }
        tokio::select! {
            n = rd.read_buf(&mut buf) => match n {
                Ok(0) | Err(_) => break 'conn,
                Ok(_) => {}
            },
            _ = tick.tick() => {
                if lock(&r).generation != generation {
                    break 'conn;
                }
            }
        }
    }
    for (_, h) in lock_streams(&streams).drain() {
        h.abort();
    }
    drop(tx);
    writer.abort();
}

fn lock_streams(
    s: &Mutex<HashMap<String, JoinHandle<()>>>,
) -> std::sync::MutexGuard<'_, HashMap<String, JoinHandle<()>>> {
    s.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A parsed command.
struct Cmd {
    word: String,
    attrs: BTreeMap<String, String>,
    queries: Vec<String>,
    tag: Option<String>,
}

impl Cmd {
    /// An attribute's value.
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.get(name).map(String::as_str)
    }

    fn parse(words: Vec<String>) -> Cmd {
        let mut it = words.into_iter();
        let word = it.next().unwrap_or_default();
        let mut c = Cmd {
            word,
            attrs: BTreeMap::new(),
            queries: Vec::new(),
            tag: None,
        };
        for w in it {
            if let Some(t) = w.strip_prefix(".tag=") {
                c.tag = Some(t.to_owned());
            } else if let Some(a) = w.strip_prefix('=') {
                let (k, v) = a.split_once('=').unwrap_or((a, ""));
                c.attrs.insert(k.to_owned(), v.to_owned());
            } else if let Some(q) = w.strip_prefix('?') {
                c.queries.push(q.to_owned());
            }
        }
        c
    }

    /// A reply sentence with this command's tag.
    fn reply(&self, kind: &str, attrs: &BTreeMap<String, String>) -> Vec<String> {
        let mut w = vec![kind.to_owned()];
        w.extend(attrs.iter().map(|(k, v)| format!("={k}={v}")));
        if let Some(t) = &self.tag {
            w.push(format!(".tag={t}"));
        }
        w
    }

    fn done(&self, out: &Out) {
        send(out, &self.reply("!done", &BTreeMap::new()));
    }

    fn trap(&self, out: &Out, category: u8, message: &str) {
        let a = BTreeMap::from([
            ("category".to_owned(), category.to_string()),
            ("message".to_owned(), message.to_owned()),
        ]);
        send(out, &self.reply("!trap", &a));
        self.done(out);
    }
}

async fn command(
    words: Vec<String>,
    r: Shared,
    out: Out,
    logged_in: Arc<Mutex<bool>>,
    streams: Arc<Mutex<HashMap<String, JoinHandle<()>>>>,
) {
    let c = Cmd::parse(words);
    let (silent, delay) = {
        let mut g = lock(&r);
        g.log.push(c.word.clone());
        (g.silent, g.delay_ms)
    };
    if silent || (c.word != "/login" && flood(&c, &r, &out).await) {
        return;
    }
    if delay > 0 {
        tokio::time::sleep(Duration::from_millis(delay)).await;
    }
    let li = *logged_in
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if c.word == "/login" {
        let mut g = lock(&r);
        if g.legacy_login && !c.attr("response").is_some() {
            let a = BTreeMap::from([("ret".to_owned(), "0123456789abcdef".to_owned())]);
            send(&out, &c.reply("!done", &a));
            return;
        }
        let ok = c.attr("name") == Some(g.user.as_str())
            && c.attr("password") == Some(g.password.as_str());
        if ok {
            g.logins += 1;
            *logged_in
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = true;
            c.done(&out);
        } else {
            c.trap(&out, 5, "invalid user name or password (6)");
        }
        return;
    }
    if !li {
        send(&out, &["!fatal".to_owned(), "not logged in".to_owned()]);
        return;
    }
    if c.word == "/cancel" {
        if let Some(t) = c.attr("tag") {
            if let Some(h) = lock_streams(&streams).remove(t) {
                h.abort();
                let gone = Cmd {
                    word: String::new(),
                    attrs: BTreeMap::new(),
                    queries: Vec::new(),
                    tag: Some(t.to_owned()),
                };
                gone.trap(&out, 2, "interrupted");
            }
        }
        c.done(&out);
        return;
    }
    if c.word == "/system/reboot" {
        c.done(&out);
        lock(&r).reboot();
        return;
    }
    if c.word == "/interface/monitor-traffic" {
        monitor(c, r, out, streams);
        return;
    }
    let Some((menu, verb)) = c.word.rsplit_once('/') else {
        c.trap(&out, 0, "no such command");
        return;
    };
    let mut g = lock(&r);
    if !g.menus.contains_key(menu) {
        drop(g);
        c.trap(&out, 0, "no such command prefix");
        return;
    }
    match verb {
        "print" | "getall" => {
            if g.trap_menus.contains(menu) {
                drop(g);
                c.trap(&out, 4, "simulated failure");
                return;
            }
            let uptime = format_duration(g.uptime_ms);
            let Some(m) = g.menus.get(menu) else { return };
            let props: Option<Vec<&str>> = c.attr(".proplist").map(|p| p.split(',').collect());
            let mut rows = Vec::new();
            for item in &m.items {
                let mut item = item.clone();
                if menu == "/system/resource" {
                    item.insert("uptime".into(), uptime.clone());
                }
                if !c.queries.iter().all(|q| matches(&item, q)) {
                    continue;
                }
                let row: BTreeMap<String, String> = match &props {
                    Some(p) => item
                        .into_iter()
                        .filter(|(k, _)| p.contains(&k.as_str()))
                        .collect(),
                    None => item,
                };
                rows.push(row);
            }
            drop(g);
            for row in rows {
                send(&out, &c.reply("!re", &row));
            }
            c.done(&out);
        }
        "set" => {
            let single = g.menus.get(menu).is_some_and(|m| m.single);
            let id = c.attr(".id").map(str::to_owned);
            let Some(m) = g.menus.get_mut(menu) else {
                return;
            };
            let item = match (&id, single) {
                (None, true) => m.items.first_mut(),
                (Some(id), _) => m.items.iter_mut().find(|i| {
                    prop(i, ".id") == Some(id.as_str()) || prop(i, "name") == Some(id.as_str())
                }),
                (None, false) => {
                    drop(g);
                    c.trap(&out, 1, "missing =.id=");
                    return;
                }
            };
            let Some(item) = item else {
                drop(g);
                c.trap(&out, 1, "no such item");
                return;
            };
            for (k, v) in c.attrs.iter().filter(|(k, _)| k.as_str() != ".id") {
                if !item.contains_key(k) {
                    let msg = format!("unknown parameter {k}");
                    drop(g);
                    c.trap(&out, 1, &msg);
                    return;
                }
                item.insert(k.clone(), v.clone());
            }
            drop(g);
            c.done(&out);
        }
        _ => {
            drop(g);
            c.trap(&out, 0, "no such command");
        }
    }
}

/// A query word without `?`: `name=value`, `name`, `-name`, `<name=v`,
/// `>name=v`.
fn matches(item: &BTreeMap<String, String>, q: &str) -> bool {
    let num = |s: &str| s.parse::<f64>().ok();
    if let Some(n) = q.strip_prefix('-') {
        return !item.contains_key(n);
    }
    for (op, cmp) in [
        ('<', std::cmp::Ordering::Less),
        ('>', std::cmp::Ordering::Greater),
    ] {
        if let Some(rest) = q.strip_prefix(op) {
            let Some((k, v)) = rest.split_once('=') else {
                return false;
            };
            return match (item.get(k).and_then(|x| num(x)), num(v)) {
                (Some(a), Some(b)) => a.partial_cmp(&b) == Some(cmp),
                _ => false,
            };
        }
    }
    match q.split_once('=') {
        Some((k, v)) => item.get(k).map(String::as_str) == Some(v),
        None => item.contains_key(q),
    }
}

/// `/interface/monitor-traffic =interface=<name> [=once=]`.
fn monitor(c: Cmd, r: Shared, out: Out, streams: Arc<Mutex<HashMap<String, JoinHandle<()>>>>) {
    let name = c.attr("interface").map(str::to_owned).unwrap_or_default();
    if lock(&r).item_mut("/interface", &name).is_none() {
        c.trap(&out, 1, "no such interface");
        return;
    }
    let sample = move |g: &mut Router| {
        let running = g
            .item_mut("/interface", &name)
            .is_some_and(|i| prop(i, "running") == Some("true"));
        let (rx, tx) = if running {
            ("10000000", "2000000")
        } else {
            ("0", "0")
        };
        BTreeMap::from([
            ("name".to_owned(), name.clone()),
            ("rx-bits-per-second".to_owned(), rx.to_owned()),
            ("tx-bits-per-second".to_owned(), tx.to_owned()),
        ])
    };
    if c.attr("once").is_some() {
        let row = sample(&mut lock(&r));
        send(&out, &c.reply("!re", &row));
        c.done(&out);
        return;
    }
    let Some(tag) = c.tag.clone() else {
        c.trap(&out, 5, "a stream needs a .tag");
        return;
    };
    let h = tokio::spawn(async move {
        let mut every = tokio::time::interval(Duration::from_millis(100));
        loop {
            every.tick().await;
            let row = sample(&mut lock(&r));
            send(&out, &c.reply("!re", &row));
        }
    });
    lock_streams(&streams).insert(tag, h);
}
