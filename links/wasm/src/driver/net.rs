//! What a connection reaches (ADR 0086, "Grants"): its sockets and its serial port, and the
//! addresses that a person typed in its params. The checks are those of an app's sockets
//! ([`IoTable`]) and ports.

use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr};
use std::os::fd::BorrowedFd;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use wyrm_core::args::ArgValue;
use wyrm_core::{Status, Value};
use wyrm_link_api::io::{Datagram, Handle, ModemLines, PortId, SerialSettings, SockId, UdpOptions};
use wyrm_link_api::serial::serial_path_ok;
use wyrm_link_api::{AppError, ConnId};
use wyrm_link_portable::io::direct::{refusal, DirectPort, Take};
use wyrm_link_portable::io::stream::DirectStream;
use wyrm_link_portable::io::{IoSetup, IoTable, Over, Peer, SerialOpener};
use wyrm_link_sdk::driver::framework::{conn_fields, params_in};
use wyrm_link_sdk::driver::params::{field, Kind, ParamSpec, Reach, ReachPort};
use wyrm_wasm_host::{DriverIo, Pause, SerialGot};

use super::shim::normal_in;

/// The hosts that the params `m` of a connection grant: those of the params marked with
/// `reach = "tcp"` or `"udp"`, each for its transport. One that is equal to its default is no grant, because nobody can tell it from one that
/// was filled in; a port counts with its default. `m` is the stored tree's, never the guest's.
pub fn peers(schema: &[ParamSpec], m: &BTreeMap<String, Value>) -> Vec<Peer> {
    let typed = schema.iter().filter_map(|s| match s.reach? {
        Reach::Tcp(port) => Some((s, Over::Tcp, port)),
        Reach::Udp(port) => Some((s, Over::Udp, port)),
        Reach::Serial => None,
    });
    typed
        .filter_map(|(s, over, at)| {
            let text = &field::string(m, s.name).ok()?;
            if s.default.as_ref() == m.get(s.name) || text.is_empty() {
                return None;
            }
            match at {
                ReachPort::Param(p) => Some(Peer::new(over, text, port(m.get(p)?)?)),
                ReachPort::Default(p) => match host_port(text) {
                    Some((host, p)) => Some(Peer::new(over, host, p)),
                    None => Some(Peer::new(over, text, p)),
                },
            }
        })
        .collect()
}

/// The serial port that the params of a connection name (`reach = "serial"`): its path as it is
/// stored, and whether a person entered it. One that is equal to its default is not entered, as
/// for [`peers`]. A kind has one such param at most.
pub fn port_of(schema: &[ParamSpec], m: &BTreeMap<String, Value>) -> Option<(String, bool)> {
    let s = schema.iter().find(|s| s.reach == Some(Reach::Serial))?;
    let path = field::string(m, s.name).ok().filter(|p| !p.is_empty())?;
    let entered = s.default.as_ref() != m.get(s.name);
    Some((path, entered))
}

/// What the connections of a link open by their addresses.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Opened {
    /// Entries as those of a `net` list.
    pub net: Vec<String>,
    /// Paths of serial ports.
    pub serial: Vec<String>,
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
/// `bytes`. `None`: this process has not loaded the component, so
/// nobody here knows which params are addresses.
pub fn typed(bytes: &[u8], connections: &Value) -> Option<Opened> {
    let kinds = kinds_of(&wyrm_core::hex::sha256_hex(bytes))?;
    let all = BTreeMap::<String, Value>::from_value(&mut connections.clone()).unwrap_or_default();
    let mut out = Opened::default();
    for (peers, port) in all.values().map(|c| typed_by(&kinds, c)) {
        out.net.extend(peers.iter().map(ToString::to_string));
        out.serial.extend(port);
    }
    Some(out)
}

/// What one connection of a tree opens, read as the framework and the shim read it.
fn typed_by(kinds: &[Kind], raw: &Value) -> (Vec<Peer>, Option<String>) {
    // no param of a component has the name of the mark
    let c = conn_fields(raw, false);
    if c.imported {
        return Default::default();
    }
    let (_, kind, params) = params_in(kinds.len() > 1, &Value::Map(c.params));
    match normal_in(kinds, &kind, &params) {
        Ok((k, params)) => {
            let mut p = peers(&k.schema, &params);
            p.retain(Peer::opens);
            let port = port_of(&k.schema, &params).filter(|(path, entered)| {
                // no other device is opened, whatever is typed
                *entered && serial_path_ok(path)
            });
            (p, port.map(|(path, _)| path))
        }
        // such a connection does not run
        Err(_) => Default::default(),
    }
}

/// The params of a connection in which an address is a grant, in words.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Marked {
    /// Of a host that the driver connects to or sends datagrams to, each with its transport and port.
    pub hosts: Vec<String>,
    /// Of a serial port.
    pub ports: Vec<String>,
}

pub(super) fn marks(kinds: &[Kind]) -> Marked {
    let mut out = Marked::default();
    for k in kinds {
        // the defaults too: other ones in a new version are asked for
        let default = |name: &str| {
            let s = k.schema.iter().find(|s| s.name == name)?;
            let d = s.default.as_ref()?;
            let text = d.as_f64().map(|n| n.to_string());
            text.or_else(|| field::string(&[(name.into(), d.clone())].into(), name).ok())
                .filter(|t| !t.is_empty())
        };
        let or = |name| default(name).map_or(String::new(), |d| format!(", default {d}"));
        let of = match k.id {
            "" => String::new(),
            id => format!(" of {id}"),
        };
        for (name, r) in k.schema.iter().filter_map(|s| Some((s.name, s.reach?))) {
            let port = match r.port() {
                Some(ReachPort::Param(p)) => format!("the port in {p}{}", or(p)),
                Some(ReachPort::Default(p)) => format!("its port or {p}"),
                None => {
                    let at =
                        default(name).map_or(String::new(), |d| format!(" (it is {d} at first)"));
                    out.ports.push(format!("{name}{of}{at}"));
                    continue;
                }
            };
            let at = default(name).map_or(String::new(), |d| format!("; {name} is {d} at first"));
            out.hosts
                .push(format!("{name}{of} ({} to {port}{at})", r.over().name()));
        }
    }
    out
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

/// What a connection may reach beside the link's `net` list.
#[derive(Debug, Clone, Default)]
pub struct Grants {
    pub peers: Vec<Peer>,
    /// The path of its serial port.
    pub port: Option<String>,
}

/// The sockets and the serial port of one open connection.
pub struct Sockets {
    io: IoTable,
    handles: Arc<AtomicU32>,
    /// The one device it may open, by its path.
    granted: Option<String>,
    opener: SerialOpener,
    port: Option<(PortId, DirectPort)>,
    /// Its TCP connections, by handle.
    streams: BTreeMap<u32, DirectStream>,
}

impl Sockets {
    pub fn new(
        setup: IoSetup,
        port: Option<String>,
        opener: SerialOpener,
        handles: Arc<AtomicU32>,
    ) -> Self {
        Self {
            io: IoTable::new(setup),
            handles,
            granted: port,
            opener,
            port: None,
            streams: BTreeMap::new(),
        }
    }

    /// Open handles beside the datagram sockets, which the table counts itself.
    fn others(&self) -> usize {
        self.streams.len() + usize::from(self.port.is_some())
    }

    /// The number of a handle that was opened. The next connection of this instance goes on
    /// from it.
    fn opened(&mut self) -> u32 {
        let id = self.io.next_id();
        self.handles.store(id, Ordering::Relaxed);
        id
    }

    fn stream(&mut self, c: ConnId) -> Answer<&mut DirectStream> {
        self.streams
            .get_mut(&c.0)
            .ok_or_else(|| AppError::new(Status::NotFound, "no such connection"))
    }

    fn port(&mut self, p: PortId) -> Answer<&mut DirectPort> {
        match &mut self.port {
            Some((id, port)) if *id == p => Ok(port),
            _ => Err(AppError::new(Status::NotFound, "no such serial port")),
        }
    }
}

type Answer<T> = Result<T, AppError>;

impl DriverIo for Sockets {
    fn tcp_connect(
        &mut self,
        host: &str,
        port: u16,
        end: Instant,
        pause: Pause<'_>,
    ) -> Answer<ConnId> {
        self.io.room(self.others())?;
        let all = self.io.tcp_addresses(host, port, end, &mut *pause)?;
        let s = DirectStream::connect(&all, end, pause)?;
        let id = self.opened();
        self.streams.insert(id, s);
        Ok(ConnId(id))
    }

    fn tcp_send(&mut self, c: ConnId, data: &[u8], end: Instant, pause: Pause<'_>) -> Answer<()> {
        self.stream(c)?.send(data, end, pause)
    }

    fn tcp_recv(&mut self, c: ConnId, max: u32) -> Answer<Option<Vec<u8>>> {
        self.stream(c)?.recv(max)
    }

    fn tcp_close(&mut self, c: ConnId) {
        self.streams.remove(&c.0);
    }

    fn udp_bind(&mut self, o: &UdpOptions) -> Answer<SockId> {
        let s = self.io.udp_bind(o, self.others());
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

    fn serial_names(&self) -> Vec<String> {
        self.granted.iter().cloned().collect()
    }

    fn serial_open(&mut self, name: &str, s: &SerialSettings, pause: Pause<'_>) -> Answer<PortId> {
        let Some(path) = self.granted.as_deref().filter(|p| *p == name) else {
            return Err(AppError::new(
                Status::PermissionDenied,
                "this connection has no grant for the serial port: enter its path with edit",
            ));
        };
        if self.port.is_some() {
            return Err(AppError::new(
                Status::ResourceExhausted,
                "a connection has one serial port",
            ));
        }
        self.io.room(self.others())?;
        let port = DirectPort::open(&self.opener, path, s, pause).map_err(|e| {
            tracing::warn!(port = path, error = %e, "serial port not opened");
            refusal(e.status)
        })?;
        let id = PortId(self.opened());
        self.port = Some((id, port));
        Ok(id)
    }

    fn serial_configure(&mut self, p: PortId, s: &SerialSettings) -> Answer<()> {
        self.port(p)?.configure(s)
    }

    fn serial_write(
        &mut self,
        p: PortId,
        data: &[u8],
        end: Instant,
        pause: Pause<'_>,
    ) -> Answer<()> {
        self.port(p)?.write(data, end, pause)
    }

    fn serial_take(&mut self, p: PortId, max: u32, gap_us: u32) -> Answer<SerialGot> {
        Ok(match self.port(p)?.take(max, gap_us)? {
            Take::Bytes(b) => SerialGot::Bytes(b),
            Take::Wait { begun, at_most } => SerialGot::Wait { begun, at_most },
        })
    }

    fn serial_clear(&mut self, p: PortId, input: bool, output: bool) -> Answer<()> {
        self.port(p)?.clear(input, output)
    }

    fn serial_set_lines(&mut self, p: PortId, rts: Option<bool>, dtr: Option<bool>) -> Answer<()> {
        self.port(p)?.set_lines(rts, dtr)
    }

    fn serial_lines(&mut self, p: PortId) -> Answer<ModemLines> {
        self.port(p)?.lines()
    }

    fn serial_break(&mut self, p: PortId, ms: u32, left: Duration, pause: Pause<'_>) -> Answer<()> {
        self.port(p)?.send_break(ms, left, pause)
    }

    fn serial_close(&mut self, p: PortId) {
        self.port.take_if(|(id, _)| *id == p);
    }

    fn fd(&self, handle: u32) -> Option<BorrowedFd<'_>> {
        match &self.port {
            Some((id, port)) if id.0 == handle => Some(port.fd()),
            _ => match self.streams.get(&handle) {
                Some(s) => Some(s.fd()),
                None => self.io.fd(Handle(handle)),
            },
        }
    }

    fn holds(&self, handle: u32) -> bool {
        self.port
            .as_ref()
            .is_some_and(|(id, port)| id.0 == handle && port.holds())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wyrm_core::TypeCode;
    use wyrm_link_portable::services::MAX_CONNS;

    fn kinds() -> [Kind; 1] {
        let port = ParamSpec {
            default: Some("/dev/ttyS7".into()),
            reach: Some(Reach::Serial),
            ..ParamSpec::new("port", TypeCode::String)
        };
        [Kind {
            id: "",
            display: "",
            schema: vec![port],
        }]
    }

    fn fields(of: &[(&str, Value)]) -> Value {
        Value::Map(
            of.iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect(),
        )
    }

    /// What a restore names is what a running link would open: no default, nothing that came with
    /// an import, and no path that is refused.
    #[test]
    fn the_ports_that_connections_open() {
        let port = |c: &[(&str, Value)]| typed_by(&kinds(), &fields(c)).1;
        let own = ("port", Value::from("/dev/ttyUSB0"));
        assert_eq!(
            port(std::slice::from_ref(&own)),
            Some("/dev/ttyUSB0".into())
        );
        assert_eq!(port(&[own, ("imported", true.into())]), None);
        assert_eq!(port(&[("port", "/dev/ttyS7".into())]), None);
        assert_eq!(port(&[]), None);
        assert_eq!(port(&[("port", "/etc/passwd".into())]), None);
    }

    /// Four handles in all, whatever they are, and no number twice.
    #[test]
    fn connections_count_with_the_other_handles() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        let net = wyrm_wasm_host::NetPolicy::parse(&at.to_string()).unwrap();
        let handles = Arc::new(AtomicU32::new(40));
        let opener = SerialOpener::new(|_, _| {
            let (_far, near) = serialport::TTYPort::pair().unwrap();
            Ok(near)
        });
        let setup = IoSetup {
            after: 40,
            ..IoSetup::of(net)
        };
        let mut s = Sockets::new(setup, Some("/dev/ttyUSB0".into()), opener, handles.clone());
        let end = Instant::now() + Duration::from_secs(20);
        let dial = |s: &mut Sockets| s.tcp_connect("127.0.0.1", at.port(), end, &mut |_| true);
        let first = dial(&mut s).unwrap();
        assert_eq!((first.0, handles.load(Ordering::Relaxed)), (41, 41));
        assert!(s.fd(41).is_some() && s.fd(42).is_none());
        let sock = s.udp_bind(&UdpOptions::default()).unwrap();
        s.serial_open("/dev/ttyUSB0", &SerialSettings::default(), &mut |_| true)
            .unwrap();
        let last = dial(&mut s).unwrap();
        assert_eq!(last.0, 44);
        let full = |e: AppError| assert_eq!(e.status, Status::ResourceExhausted);
        full(dial(&mut s).unwrap_err());
        full(s.udp_bind(&UdpOptions::default()).unwrap_err());
        s.udp_close(sock);
        s.tcp_close(first);
        assert!(s.tcp_recv(first, 1).is_err() && s.fd(41).is_none());
        // two are open, and two more have room
        let bound = std::iter::from_fn(|| s.udp_bind(&UdpOptions::default()).ok());
        assert_eq!(bound.take(100).count(), 2);
        s.tcp_close(last);
        assert!(dial(&mut s).unwrap().0 > 46);
        // a serial port counts the connections too
        s.port = None;
        dial(&mut s).unwrap();
        let again = s.serial_open("/dev/ttyUSB0", &SerialSettings::default(), &mut |_| true);
        full(again.unwrap_err());
    }

    #[test]
    fn a_connection_opens_one_port_at_a_time() {
        let opener = SerialOpener::new(|_, _| {
            let (_far, near) = serialport::TTYPort::pair().unwrap();
            Ok(near)
        });
        let granted = Some("/dev/ttyUSB0".to_owned());
        let mut s = Sockets::new(
            IoSetup::of(Default::default()),
            granted,
            opener,
            Default::default(),
        );
        let open = |s: &mut Sockets| {
            s.serial_open("/dev/ttyUSB0", &SerialSettings::default(), &mut |_| true)
        };
        let first = open(&mut s).unwrap();
        assert_eq!(open(&mut s).unwrap_err().status, Status::ResourceExhausted);
        s.serial_close(first);
        // a handle is never given again
        assert!(open(&mut s).unwrap().0 > first.0);
        assert!(s.serial_lines(first).is_err());
        // the port is one of the handles of the connection, whichever comes last
        let full = |s: &mut Sockets| {
            let bound = std::iter::from_fn(|| s.udp_bind(&UdpOptions::default()).ok());
            bound.take(100).count()
        };
        assert_eq!(full(&mut s), MAX_CONNS - 1);
        let p = s.port.take().unwrap();
        assert_eq!(full(&mut s), 1);
        assert_eq!(open(&mut s).unwrap_err().status, Status::ResourceExhausted);
        drop(p);
    }
}
