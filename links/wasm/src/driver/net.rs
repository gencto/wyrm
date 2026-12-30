//! The datagrams of a connection (ADR 0086, "Grants"): its sockets, and the addresses that a
//! person typed in its params. The checks are those of an app's sockets ([`IoTable`]).

use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr};
use std::os::fd::BorrowedFd;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use wyrm_core::args::ArgValue;
use wyrm_core::Value;
use wyrm_link_api::io::{Datagram, Handle, SockId, UdpOptions};
use wyrm_link_api::AppError;
use wyrm_link_portable::io::{IoSetup, IoTable, Peer};
use wyrm_link_sdk::driver::framework::{conn_fields, params_in};
use wyrm_link_sdk::driver::params::{field, Kind, ParamSpec, ReachPort};
use wyrm_wasm_host::DriverIo;

use super::shim::normal_in;

/// The addresses that the params `m` of a connection grant: those of the params marked with
/// `reach`. One that is equal to its default is no grant, because nobody can tell it from one that
/// was filled in; a port counts with its default. `m` is the stored tree's, never the guest's.
pub fn peers(schema: &[ParamSpec], m: &BTreeMap<String, Value>) -> Vec<Peer> {
    let typed = schema.iter().filter_map(|s| Some((s, s.reach?)));
    typed
        .filter_map(|(s, reach)| {
            let text = &field::string(m, s.name).ok()?;
            if s.default.as_ref() == m.get(s.name) || text.is_empty() {
                return None;
            }
            match reach.port {
                ReachPort::Param(p) => Some(Peer::new(text, port(m.get(p)?)?)),
                ReachPort::Default(p) => match host_port(text) {
                    Some((host, p)) => Some(Peer::new(host, p)),
                    None => Some(Peer::new(text, p)),
                },
            }
        })
        .collect()
}

/// The connection kinds of the components that this process has loaded, by the hash of the
/// component.
static LOADED: Mutex<BTreeMap<String, Arc<[Kind]>>> = Mutex::new(BTreeMap::new());
/// Components remembered. Beyond it the ones before are forgotten, and are not known until they
/// are loaded again.
const MAX_LOADED: usize = 256;

pub(super) fn loaded(sha256: &str, conns: &[Kind]) {
    let mut all = LOADED.lock().unwrap_or_else(|p| p.into_inner());
    if all.len() >= MAX_LOADED && !all.contains_key(sha256) {
        all.clear();
    }
    all.insert(sha256.to_owned(), conns.into());
}

fn kinds_of(sha256: &str) -> Option<Arc<[Kind]>> {
    let all = LOADED.lock().unwrap_or_else(|p| p.into_inner());
    all.get(sha256).cloned()
}

/// The addresses that `connections`, those of a link's params, open to the driver component
/// `bytes`, as entries of a `net` list. `None`: this process has not loaded the component, so
/// nobody here knows which params are addresses.
pub fn typed(bytes: &[u8], connections: &Value) -> Option<Vec<String>> {
    let kinds = kinds_of(&wyrm_core::hex::sha256_hex(bytes))?;
    let all = BTreeMap::<String, Value>::from_value(&mut connections.clone()).unwrap_or_default();
    let opened = all.values().flat_map(|c| typed_by(&kinds, c));
    Some(opened.map(|p| p.to_string()).collect())
}

/// What one connection of a tree opens, read as the framework and the shim read it.
fn typed_by(kinds: &[Kind], raw: &Value) -> Vec<Peer> {
    // no param of a component has the name of the mark
    let c = conn_fields(raw, false);
    if c.imported {
        return Vec::new();
    }
    let (_, kind, params) = params_in(kinds.len() > 1, &Value::Map(c.params));
    match normal_in(kinds, &kind, &params) {
        Ok((k, params)) => {
            let mut p = peers(&k.schema, &params);
            p.retain(Peer::opens);
            p
        }
        // such a connection does not run
        Err(_) => Vec::new(),
    }
}

/// The params of a connection in which an address is a grant, in words.
pub(super) fn marks(kinds: &[Kind]) -> Vec<String> {
    let of = |k: &Kind| -> Vec<String> {
        let marked = k.schema.iter().filter_map(|s| Some((s.name, s.reach?)));
        marked
            .map(|(name, r)| {
                // the defaults too: other ones in a new version are asked for
                let default = |name: &str| {
                    let s = k.schema.iter().find(|s| s.name == name)?;
                    let d = s.default.as_ref()?;
                    let text = d.as_f64().map(|n| n.to_string());
                    text.or_else(|| field::string(&[(name.into(), d.clone())].into(), name).ok())
                        .filter(|t| !t.is_empty())
                };
                let or = |name| default(name).map_or(String::new(), |d| format!(", default {d}"));
                let port = match r.port {
                    ReachPort::Param(p) => format!("the port in {p}{}", or(p)),
                    ReachPort::Default(p) => format!("its port or {p}"),
                };
                let at = |name| {
                    default(name).map_or(String::new(), |d| format!("; {name} is {d} at first"))
                };
                let of = match k.id {
                    "" => String::new(),
                    id => format!(" of {id}"),
                };
                format!("{name}{of} ({} to {port}{})", r.over.name(), at(name))
            })
            .collect()
    };
    kinds.iter().flat_map(of).collect()
}

fn port(v: &Value) -> Option<u16> {
    let n = v.as_f64()?;
    let port = match v {
        Value::UInt(n) => u16::try_from(*n).ok(),
        Value::Int(n) => u16::try_from(*n).ok(),
        // a whole number that a form sent as a float
        _ => (0..=u16::MAX).find(|p| f64::from(*p) == n),
    };
    port.filter(|p| *p != 0)
}

/// `<ip>:<port>`, `[<ipv6>]:<port>` or `<name>:<port>`; `None`: no port is there.
fn host_port(text: &str) -> Option<(&str, u16)> {
    if text.parse::<IpAddr>().is_ok() {
        return None;
    }
    let (host, port) = text.rsplit_once(':')?;
    Some((host, port.parse().ok()?))
}

/// The sockets of one open connection.
pub struct Sockets {
    io: IoTable,
    handles: Arc<AtomicU32>,
}

impl Sockets {
    pub fn new(setup: IoSetup, handles: Arc<AtomicU32>) -> Self {
        Self {
            io: IoTable::new(setup),
            handles,
        }
    }
}

type Answer<T> = Result<T, AppError>;

impl DriverIo for Sockets {
    fn udp_bind(&mut self, o: &UdpOptions) -> Answer<SockId> {
        let s = self.io.udp_bind(o, 0);
        self.handles.store(self.io.last(), Ordering::Relaxed);
        s
    }

    fn udp_local_addr(&mut self, s: SockId) -> Answer<(IpAddr, u16)> {
        self.io.udp_local_addr(s)
    }

    fn udp_route(&mut self, addr: IpAddr) -> Answer<IpAddr> {
        self.io.udp_route(addr)
    }

    fn udp_resolve(&mut self, host: &str, wait: Duration) -> Answer<Vec<IpAddr>> {
        self.io.udp_resolve(host, u32::MAX, wait)
    }

    fn udp_send(&mut self, s: SockId, to: SocketAddr, data: &[u8], wait: Duration) -> Answer<()> {
        self.io.udp_send(s, to.ip(), to.port(), data, wait)
    }

    fn udp_recv(&mut self, s: SockId, max: u32) -> Answer<Option<Datagram>> {
        self.io.udp_recv(s, max, 0, Duration::ZERO)
    }

    fn udp_join(&mut self, s: SockId, group: IpAddr, local: Option<IpAddr>) -> Answer<()> {
        self.io.udp_join(s, group, local)
    }

    fn udp_leave(&mut self, s: SockId, group: IpAddr, local: Option<IpAddr>) -> Answer<()> {
        self.io.udp_leave(s, group, local)
    }

    fn udp_multicast(&mut self, s: SockId, ttl: u8, loopback: bool) -> Answer<()> {
        self.io.udp_multicast(s, ttl, loopback)
    }

    fn udp_close(&mut self, s: SockId) {
        self.io.udp_close(s);
    }

    fn fd(&self, handle: u32) -> Option<BorrowedFd<'_>> {
        self.io.fd(Handle(handle))
    }
}
