//! A [`Driver`] as a component of world `wyrm:driver/framework-driver@0.1.0` (ADR 0086): the
//! functions behind [`export_driver!`](crate::export_driver). The framework that polls, publishes
//! and keeps the tree is in the broker; what runs here is the driver's own code, one operation at
//! a time, on the executor of `wyrm-link-io`.

#[doc(hidden)]
pub use crate::bindings::driver as bindings;

/// Exports `$driver` (a type that implements `wyrm_driver_api::Driver`) as the component's world
/// `wyrm:driver/framework-driver`.
///
/// After it comes what the driver opens through `wyrm-link-io`, in any order: `tcp`, `udp`, `serial`
/// (`export_driver!($driver, tcp, serial)`). The component imports the interface of each word and of
/// no other one. The package of a driver with `serial` asks for it with `serial = 1`.
///
/// Use it once, in the driver crate built as a `cdylib` for `wasm32-unknown-unknown`. The driver's
/// transport and plans live in a thread-local cell: an instance runs one call at a time.
#[macro_export]
macro_rules! export_driver {
    ($driver:ty $(, $io:ident)* $(,)?) => {
        $crate::export_driver!(@world $driver, { $($crate::export_driver!(@install $io);)* });
    };
    (@install tcp) => {
        $crate::driver::install_tcp()
    };
    (@install udp) => {
        $crate::driver::install_udp()
    };
    (@install serial) => {
        $crate::driver::install_serial()
    };
    (@world $driver:ty, $io:expr) => {
        const _: () = {
            ::std::thread_local! {
                static __WYRM_DRIVER: $crate::driver::Cell<$driver> =
                    $crate::driver::cell::<$driver>();
            }

            struct __WyrmDriver;

            type __Bytes = ::std::vec::Vec<u8>;
            type __Answer = ::core::result::Result<__Bytes, __Bytes>;

            impl $crate::driver::bindings::Guest for __WyrmDriver {
                fn describe() -> __Bytes {
                    $crate::driver::describe::<$driver>()
                }
                fn check(level: u8, configs: __Bytes) -> __Answer {
                    $crate::driver::check::<$driver>(level, &configs)
                }
                fn convert(action: ::std::string::String, args: __Bytes, folder: bool) -> __Answer {
                    $crate::driver::convert::<$driver>(&action, &args, folder)
                }
                fn open(conn: __Bytes) -> __Answer {
                    $io;
                    $crate::driver::open::<$driver>(&__WYRM_DRIVER, &conn)
                }
                fn set_plan(
                    id: u32,
                    dev: __Bytes,
                    points: __Bytes,
                ) -> ::core::result::Result<(), __Bytes> {
                    $crate::driver::set_plan::<$driver>(&__WYRM_DRIVER, id, &dev, &points)
                }
                fn drop_plan(id: u32) {
                    $crate::driver::drop_plan::<$driver>(&__WYRM_DRIVER, id)
                }
                fn ping(dev: __Bytes) -> __Answer {
                    $crate::driver::ping::<$driver>(&__WYRM_DRIVER, &dev)
                }
                fn poll(plan: u32) -> __Answer {
                    $crate::driver::poll::<$driver>(&__WYRM_DRIVER, plan)
                }
                fn write(
                    dev: __Bytes,
                    id: ::std::string::String,
                    point: __Bytes,
                    value: __Bytes,
                ) -> __Answer {
                    $crate::driver::write::<$driver>(&__WYRM_DRIVER, &dev, &id, &point, &value)
                }
                fn invoke(
                    target: __Bytes,
                    action: ::std::string::String,
                    args: __Bytes,
                ) -> __Answer {
                    $crate::driver::invoke::<$driver>(&__WYRM_DRIVER, &target, &action, &args)
                }
                fn idle(timeout_ms: u32) -> __Answer {
                    $crate::driver::idle::<$driver>(&__WYRM_DRIVER, timeout_ms)
                }
                fn close() {
                    $crate::driver::close::<$driver>(&__WYRM_DRIVER)
                }
            }

            $crate::bindings::driver::export_framework_driver!(
                __WyrmDriver with_types_in $crate::driver::bindings
            );
        };
    };
}

#[cfg(target_family = "wasm")]
pub use guest::*;
#[cfg(target_family = "wasm")]
pub use system::{install_serial, install_tcp, install_udp};

#[cfg(target_family = "wasm")]
mod system {
    use super::bindings::wyrm::io::{clock, log, poll, random, serial, tcp, udp};
    use std::io::{Error, ErrorKind, Result};
    use std::net::{IpAddr, SocketAddr};
    use wyrm_core::Status;
    use wyrm_link_api::AppError;
    use wyrm_link_io::{Datagrams, Flags, Flow, Parity, Ports, SerialSettings, Streams, System};

    struct Wit;

    impl System for Wit {
        fn monotonic_us(&self) -> u64 {
            clock::monotonic_us()
        }
        fn random(&self, buf: &mut [u8]) -> Result<()> {
            for part in buf.chunks_mut(MAX_RANDOM) {
                let n = u32::try_from(part.len()).unwrap_or(0);
                let got = random::bytes(n).map_err(|e| error(&e))?;
                if got.len() != part.len() {
                    return Err(ErrorKind::UnexpectedEof.into());
                }
                part.copy_from_slice(&got);
            }
            Ok(())
        }
        fn wait(&self, handles: &[u32], timeout_ms: u32, ready: &mut Vec<u32>) -> Flags {
            let r = poll::wait(handles, timeout_ms);
            ready.extend(r.handles);
            Flags {
                asked: r.asked,
                cut: r.cut,
            }
        }
    }

    /// Bytes of one `random.bytes`.
    const MAX_RANDOM: usize = 1024;

    fn error(e: &[u8]) -> Error {
        let e = AppError::from_cbor(e);
        let kind = match e.status {
            Status::Timeout => ErrorKind::TimedOut,
            Status::PermissionDenied => ErrorKind::PermissionDenied,
            Status::InvalidParameter => ErrorKind::InvalidInput,
            Status::NotFound => ErrorKind::NotConnected,
            Status::Busy => ErrorKind::AddrInUse,
            _ => ErrorKind::Other,
        };
        Error::new(kind, e.msg)
    }

    fn address(ip: &str) -> Result<IpAddr> {
        ip.parse()
            .map_err(|_not_an_ip| Error::from(ErrorKind::InvalidData))
    }

    impl Datagrams for Wit {
        fn bind(&self, at: SocketAddr, broadcast: bool) -> Result<u32> {
            udp::bind(&udp::Options {
                port: at.port(),
                addr: (!at.ip().is_unspecified()).then(|| at.ip().to_string()),
                ipv6: at.is_ipv6(),
                broadcast,
                reuse: false,
            })
            .map_err(|e| error(&e))
        }
        fn local_addr(&self, sock: u32) -> Result<SocketAddr> {
            let (ip, port) = udp::local_addr(sock).map_err(|e| error(&e))?;
            Ok(SocketAddr::new(address(&ip)?, port))
        }
        fn send(&self, sock: u32, to: SocketAddr, data: &[u8]) -> Result<()> {
            udp::send(sock, &to.ip().to_string(), to.port(), data).map_err(|e| error(&e))
        }
        fn recv(&self, sock: u32, max: u32) -> Result<Option<(SocketAddr, Vec<u8>)>> {
            match udp::recv(sock, max, 0).map_err(|e| error(&e))? {
                Some(d) => Ok(Some((SocketAddr::new(address(&d.addr)?, d.port), d.data))),
                None => Ok(None),
            }
        }
        fn resolve(&self, host: &str, timeout_ms: u32) -> Result<Vec<IpAddr>> {
            let all = udp::resolve(host, timeout_ms).map_err(|e| error(&e))?;
            all.iter().map(|ip| address(ip)).collect()
        }
        fn close(&self, sock: u32) {
            udp::close(sock);
        }
    }

    /// The sockets of `wyrm-link-io` stand on `wyrm:io/udp` (`export_driver!(…, udp)`).
    pub fn install_udp() {
        wyrm_link_io::install_udp(&Wit);
    }

    impl Streams for Wit {
        fn connect(&self, host: &str, port: u16, timeout_ms: u32) -> Result<u32> {
            tcp::connect(host, port, timeout_ms).map_err(|e| error(&e))
        }
        fn send(&self, conn: u32, data: &[u8], timeout_ms: u32) -> Result<()> {
            tcp::send(conn, data, timeout_ms).map_err(|e| error(&e))
        }
        fn recv(&self, conn: u32, max: u32) -> Result<Option<Vec<u8>>> {
            match tcp::recv(conn, max, 0).map_err(|e| error(&e)) {
                Ok(b) => Ok(Some(b)),
                Err(e) if e.kind() == ErrorKind::TimedOut => Ok(None),
                Err(e) => Err(e),
            }
        }
        fn close(&self, conn: u32) {
            tcp::close(conn);
        }
    }

    /// The connections of `wyrm-link-io` stand on `wyrm:io/tcp` (`export_driver!(…, tcp)`).
    pub fn install_tcp() {
        wyrm_link_io::install_tcp(&Wit);
    }

    fn settings(s: &SerialSettings) -> serial::Settings {
        serial::Settings {
            baud: s.baud,
            data_bits: s.data_bits,
            parity: match s.parity {
                Parity::None => serial::Parity::None,
                Parity::Even => serial::Parity::Even,
                Parity::Odd => serial::Parity::Odd,
            },
            stop_bits: s.stop_bits,
            flow: match s.flow {
                Flow::None => serial::Flow::None,
                Flow::Software => serial::Flow::Software,
                Flow::Hardware => serial::Flow::Hardware,
            },
            quiet_us: s.quiet_us,
            rs485: s.rs485.map(|r| serial::Rs485 {
                rts_when_sending: r.rts_when_sending,
                before_us: r.before_us,
                after_us: r.after_us,
                echo: r.echo,
            }),
        }
    }

    impl Ports for Wit {
        fn open(&self, name: &str, s: &SerialSettings) -> Result<u32> {
            serial::open(name, settings(s)).map_err(|e| error(&e))
        }
        fn write(&self, port: u32, data: &[u8], timeout_ms: u32) -> Result<()> {
            serial::write(port, data, timeout_ms).map_err(|e| error(&e))
        }
        fn recv(&self, port: u32, max: u32) -> Result<Vec<u8>> {
            serial::recv(port, max, 0, 0).map_err(|e| error(&e))
        }
        fn set_rts(&self, port: u32, level: bool) -> Result<()> {
            serial::set_lines(port, Some(level), None).map_err(|e| error(&e))
        }
        fn close(&self, port: u32) {
            serial::close(port);
        }
    }

    /// The serial port of `wyrm-link-io` stands on `wyrm:io/serial` (`export_driver!(…, serial)`).
    pub fn install_serial() {
        wyrm_link_io::install_serial(&Wit);
    }

    /// The level `error` of `wyrm:io/log` (`wyrm_link_api::Level`).
    const ERROR: u8 = 0;

    pub fn install() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            wyrm_link_io::install(&Wit);
            wyrm_core::clock::set_source(clock::now_us);
            // A panic traps and the host makes the instance again; its reason is in the log.
            std::panic::set_hook(Box::new(|p| log::write(ERROR, &p.to_string())));
        });
    }
}

#[cfg(target_family = "wasm")]
mod guest {
    use super::system::install;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::thread::LocalKey;
    use std::time::Duration;
    use wyrm_core::Value;
    use wyrm_driver_api::wire::{
        self, ActionTable, Aim, Answer, Built, Came, Checked, Config, ConnFacts, Describe,
        DevFacts, Done, PlanPoint, PointFacts, Readings, Reply, Tier, WireOutcome,
    };
    use wyrm_driver_api::{branch, Driver, DriverError, Level, LinkError, Params, PointId, Target};
    use wyrm_link_io::{run, tasks, End, Until};

    type Bytes = Result<Vec<u8>, Vec<u8>>;
    type Key<D> = &'static LocalKey<Cell<D>>;

    /// What one instance keeps of its connection.
    pub struct Conn<D: Driver> {
        conn: Option<D::Conn>,
        transport: Option<D::Transport>,
        plans: HashMap<u32, (D::Dev, D::Plan)>,
    }

    pub type Cell<D> = RefCell<Conn<D>>;

    pub fn cell<D: Driver>() -> Cell<D> {
        RefCell::new(Conn {
            conn: None,
            transport: None,
            plans: HashMap::new(),
        })
    }

    /// A call without a bound of the driver's own ends when the host cuts it.
    const NO_LIMIT: Until = Until {
        limit: Duration::from_secs(1 << 20),
        asked: false,
    };

    fn refused(e: LinkError) -> Vec<u8> {
        wire::encode(&wire::Fault::from(e))
    }

    /// What the host sends is its own: no bound but the memory of the instance.
    fn read<T: for<'b> minicbor::Decode<'b, ()>>(what: &str, b: &[u8]) -> Result<T, Vec<u8>> {
        wire::decode_own(what, b).map_err(refused)
    }

    fn params<P: Params>(what: &str, b: &[u8]) -> Result<P, Vec<u8>> {
        read::<Config>(what, b)?.read().map_err(refused)
    }

    pub fn describe<D: Driver>() -> Vec<u8> {
        install();
        let mut actions = Vec::new();
        let mut table = |device, level, kinds: &[wire::KindDef]| {
            for k in kinds {
                actions.push(ActionTable {
                    device,
                    kind: k.id.clone(),
                    actions: wire::actions(D::actions(level, &k.id)),
                });
            }
        };
        let (conn, dev) = (wire::kinds::<D::Conn>(), wire::kinds::<D::Dev>());
        table(false, Level::Connection, &conn);
        table(true, Level::Device, &dev);
        let mut reads_folder: Vec<String> = actions
            .iter()
            .filter(|t| t.device)
            .flat_map(|t| t.actions.iter().map(|a| a.name.clone()))
            .filter(|a| D::reads_folder(a))
            .collect();
        reads_folder.sort_unstable();
        reads_folder.dedup();
        wire::encode(&Describe {
            name: D::NAME.into(),
            version: D::VERSION.into(),
            rescan: D::RESCAN.map(Into::into),
            diagnostics: D::DIAGNOSTICS,
            diag_extra: D::DIAG_EXTRA
                .names()
                .iter()
                .map(|s| (*s).to_owned())
                .collect(),
            folders: D::FOLDERS,
            stale_while_waiting: D::STALE_WHILE_WAITING,
            stale_misses: D::stale_misses(),
            conn,
            dev,
            point: wire::kinds::<D::Point>(),
            actions,
            root_imports: wire::actions(D::root_imports()),
            device_imports: wire::actions(D::device_imports()),
            reads_folder,
        })
    }

    fn check_one<D: Driver>(tier: Tier, c: &Config) -> Result<Checked, LinkError> {
        let mut out = Checked::default();
        match tier {
            Tier::Conn => {
                let c: D::Conn = c.read()?;
                if D::is_server(&c) {
                    return Err(LinkError::not_supported(
                        "this kind of connection runs in the process package of the link only",
                    ));
                }
                out.conn = Some(ConnFacts::new(
                    D::io_timeout(&c),
                    D::listens(&c),
                    D::max_devices(&c),
                ));
            }
            Tier::Dev => {
                let c: D::Dev = c.read()?;
                out.dev = Some(DevFacts::new(
                    D::ping_period(&c),
                    D::read_back_on_error(&c),
                    D::republish(&c),
                ));
            }
            Tier::Point => {
                let c: D::Point = c.read()?;
                out.point = Some(PointFacts::new(
                    D::poll_period(&c),
                    &D::point_meta(&c),
                    D::point_actions(&c),
                ));
            }
        }
        Ok(out)
    }

    pub fn check<D: Driver>(level: u8, configs: &[u8]) -> Bytes {
        install();
        let tier = Tier::from_code(level)
            .ok_or_else(|| refused(LinkError::invalid_parameter("check: unknown level")))?;
        let answers: Vec<Checked> = read::<Vec<Config>>("configs", configs)?
            .iter()
            .map(|c| {
                check_one::<D>(tier, c).unwrap_or_else(|e| Checked {
                    refused: Some(e.into()),
                    ..Checked::default()
                })
            })
            .collect();
        Ok(wire::encode(&answers))
    }

    pub fn convert<D: Driver>(action: &str, args: &[u8], folder: bool) -> Bytes {
        install();
        let args: Value = read("args", args)?;
        let text = |n: &branch::Node| branch::to_text(D::NAME, n);
        let built = if folder {
            D::convert_folder(action, &args).and_then(|f| {
                Ok(Built {
                    branches: vec![text(&f.folder)?],
                    report: Value::Map(f.report),
                    overwrite: f.overwrite,
                    merge: f.merge,
                })
            })
        } else {
            D::convert(action, &args).and_then(|c| {
                Ok(Built {
                    branches: c.connections.iter().map(text).collect::<Result<_, _>>()?,
                    report: Value::Map(c.report),
                    overwrite: false,
                    merge: false,
                })
            })
        };
        built.map(|b| wire::encode(&b)).map_err(refused)
    }

    /// The answer of an operation, with what the transport has to tell.
    fn reply<D: Driver, T: minicbor::Encode<()>>(
        t: Option<&mut D::Transport>,
        result: T,
        cut: bool,
    ) -> Vec<u8> {
        let outcomes = match t {
            Some(t) if D::DIAGNOSTICS => D::take_outcomes(t)
                .into_iter()
                .filter_map(|o| WireOutcome::of(o, D::DIAG_EXTRA.names()))
                .take(wire::MAX_OUTCOMES)
                .collect(),
            _ => Vec::new(),
        };
        wire::encode(&Reply {
            result,
            cut,
            outcomes,
            came: Vec::new(),
            note: None,
            tasks: tasks() > 0,
        })
    }

    pub fn open<D: Driver>(key: Key<D>, conn: &[u8]) -> Bytes {
        install();
        let conn: D::Conn = params("connection", conn)?;
        key.with_borrow_mut(|c| {
            c.transport = None;
            // the host sends the plans of a new connection anew
            c.plans.clear();
            let opened = run(D::open(&conn), NO_LIMIT);
            c.conn = Some(conn);
            let (done, cut) = match opened {
                Ok(Ok(t)) => {
                    c.transport = Some(t);
                    (Ok(()), false)
                }
                Ok(Err(e)) => (Err(e), false),
                Err(_) => (Err(DriverError::Transport("open cut".into())), true),
            };
            let note = c.transport.as_ref().and_then(D::status_note);
            let outcomes = match c.transport.as_mut() {
                Some(t) if D::DIAGNOSTICS => D::take_outcomes(t)
                    .into_iter()
                    .filter_map(|o| WireOutcome::of(o, D::DIAG_EXTRA.names()))
                    .take(wire::MAX_OUTCOMES)
                    .collect(),
                _ => Vec::new(),
            };
            Ok(wire::encode(&Reply {
                result: Done(done),
                cut,
                outcomes,
                came: Vec::new(),
                note,
                tasks: tasks() > 0,
            }))
        })
    }

    pub fn close<D: Driver>(key: Key<D>) {
        key.with_borrow_mut(|c| c.transport = None);
    }

    pub fn set_plan<D: Driver>(
        key: Key<D>,
        id: u32,
        dev: &[u8],
        points: &[u8],
    ) -> Result<(), Vec<u8>> {
        install();
        let dev: D::Dev = params("device", dev)?;
        let points = read::<Vec<PlanPoint>>("points", points)?
            .into_iter()
            .map(|p| Ok((p.id, p.config.read()?)))
            .collect::<Result<Vec<(PointId, D::Point)>, LinkError>>()
            .map_err(refused)?;
        let plan = D::plan(&dev, &points);
        key.with_borrow_mut(|c| c.plans.insert(id, (dev, plan)));
        Ok(())
    }

    pub fn drop_plan<D: Driver>(key: Key<D>, id: u32) {
        let _plan = key.with_borrow_mut(|c| c.plans.remove(&id));
    }

    fn not_open() -> DriverError {
        DriverError::Transport("not open".into())
    }

    /// One operation that ends with nothing but an error.
    fn done<D: Driver>(
        t: Option<&mut D::Transport>,
        r: Result<Result<(), DriverError>, End>,
    ) -> Bytes {
        let (r, cut) = match r {
            Ok(r) => (r, false),
            Err(_) => (Err(DriverError::Device("timed out".into())), true),
        };
        Ok(reply::<D, _>(t, Done(r), cut))
    }

    pub fn ping<D: Driver>(key: Key<D>, dev: &[u8]) -> Bytes {
        let dev: D::Dev = params("device", dev)?;
        key.with_borrow_mut(|c| match c.transport.as_mut() {
            Some(t) => {
                let r = run(D::ping(t, &dev), NO_LIMIT);
                done::<D>(Some(t), r)
            }
            None => done::<D>(None, Ok(Err(not_open()))),
        })
    }

    pub fn poll<D: Driver>(key: Key<D>, plan: u32) -> Bytes {
        key.with_borrow_mut(|c| {
            let Conn {
                conn,
                transport,
                plans,
            } = c;
            let (dev, plan) = plans
                .get(&plan)
                .ok_or_else(|| refused(LinkError::not_found("plan")))?;
            let (Some(conn), Some(t)) = (conn.as_ref(), transport.as_mut()) else {
                return Err(refused(LinkError::new(
                    wyrm_core::Status::Disconnected,
                    "not open",
                )));
            };
            let until = Until {
                limit: D::poll_timeout(conn, plan),
                asked: false,
            };
            let (readings, cut) = match run(D::poll_readings(t, dev, plan), until) {
                Ok(r) => (r, false),
                Err(_) => (Vec::new(), true),
            };
            Ok(reply::<D, _>(Some(t), Readings(readings), cut))
        })
    }

    pub fn write<D: Driver>(
        key: Key<D>,
        dev: &[u8],
        id: &str,
        point: &[u8],
        value: &[u8],
    ) -> Bytes {
        let dev: D::Dev = params("device", dev)?;
        let point: D::Point = params("point", point)?;
        let value: Value = read("value", value)?;
        key.with_borrow_mut(|c| match (c.conn.as_ref(), c.transport.as_mut()) {
            (Some(conn), Some(t)) => {
                let until = Until {
                    limit: D::write_timeout(conn, &point),
                    asked: false,
                };
                let r = run(D::write(t, &dev, id, &point, &value), until);
                done::<D>(Some(t), r)
            }
            _ => done::<D>(None, Ok(Err(not_open()))),
        })
    }

    pub fn invoke<D: Driver>(key: Key<D>, target: &[u8], action: &str, args: &[u8]) -> Bytes {
        let aim: Aim = read("target", target)?;
        let args: Value = read("args", args)?;
        let dev = match &aim.dev {
            Some(d) => Some((d.id.as_str(), d.config.read::<D::Dev>().map_err(refused)?)),
            None => None,
        };
        let point = match &aim.point {
            Some(p) => Some((p.id.as_str(), p.config.read::<D::Point>().map_err(refused)?)),
            None => None,
        };
        let target: Target<'_, D> = match (&dev, &point) {
            (None, _) => Target::Connection,
            (Some((id, dev)), None) => Target::Device { id, dev },
            (Some((device, dev)), Some((id, point))) => Target::Point {
                device,
                dev,
                id,
                point,
            },
        };
        key.with_borrow_mut(|c| {
            let (Some(conn), Some(t)) = (c.conn.as_ref(), c.transport.as_mut()) else {
                return Err(refused(LinkError::new(
                    wyrm_core::Status::Disconnected,
                    "not open",
                )));
            };
            // an answer that comes later is waited for here: the action runs in turn
            let r = match D::invoke_later(t, conn, target, action, &args) {
                Some(later) => run(later, NO_LIMIT),
                None => run(D::invoke(t, conn, target, action, &args), NO_LIMIT),
            };
            let (r, cut) = match r {
                Ok(r) => (r, false),
                Err(_) => (Err(LinkError::timeout(format!("action {action}"))), true),
            };
            let answer = Answer(r.map_err(Into::into));
            Ok(reply::<D, _>(Some(t), answer, cut))
        })
    }

    /// A future that never ends beside the arrivals of a connection that listens.
    async fn arrival<D: Driver>(
        listens: bool,
        t: &mut D::Transport,
    ) -> Result<wyrm_driver_api::Arrival<D::Dev>, DriverError> {
        if listens {
            D::arrivals(t).await
        } else {
            std::future::pending().await
        }
    }

    pub fn idle<D: Driver>(key: Key<D>, timeout_ms: u32) -> Bytes {
        let until = Until {
            limit: Duration::from_millis(timeout_ms.into()),
            asked: true,
        };
        key.with_borrow_mut(|c| {
            let (Some(conn), Some(t)) = (c.conn.as_ref(), c.transport.as_mut()) else {
                return done::<D>(None, Ok(Err(not_open())));
            };
            let (result, came, cut) = match run(arrival::<D>(D::listens(conn), t), until) {
                Ok(Ok(a)) => {
                    let came = Came {
                        name: a.name,
                        config: Config::of(&a.dev),
                        display: a.display,
                    };
                    (Ok(()), vec![came], false)
                }
                Ok(Err(e)) => (Err(e), Vec::new(), false),
                Err(end) => (Ok(()), Vec::new(), end == End::Cut),
            };
            let outcomes = Vec::new();
            Ok(wire::encode(&Reply {
                result: Done(result),
                cut,
                outcomes,
                came,
                note: None,
                tasks: tasks() > 0,
            }))
        })
    }
}
