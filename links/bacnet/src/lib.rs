//! BACnet/IP client on the driver framework (ADR 0004).
//!
//! Tree: `<conn>/<device>/<point>`; [`Conn`] is a BACnet/IP port (one UDP
//! socket, optional foreign-device registration at a BBMD), [`Dev`] a
//! BACnet device (instance, and an address or Who-Is resolution), and
//! [`Point`] one property of one object. The framework owns the tree, the
//! generated actions, states, scheduling, read-back writes and the quality
//! ladder; this crate does the protocol ([`codec`]: BVLC, NPDU, APDU and
//! the application tags, written here: no maintained async BACnet crate).
//!
//! * Reads: ReadPropertyMultiple, batched so that the request and the
//!   estimated reply fit the device's max APDU (from I-Am, or the device
//!   param); no segmentation: a request whose reply would be segmented
//!   (Abort segmentation-not-supported, buffer-overflow, apdu-too-long) is
//!   split in two, and the device's limit on properties per request is
//!   remembered. A device that does not know RPM (Reject
//!   unrecognized-service, Error services) is read with ReadProperty per
//!   property from then on. An Error or Reject for a whole RPM of several
//!   properties is read again property by property, so one bad point does
//!   not fail the others.
//! * Writes: WriteProperty with the point's `priority` (1…16); the
//!   framework reads the point back. A point with `property = relinquish`
//!   writes NULL at its own priority to its object (level write); the
//!   device action `relinquish` (any object and priority) needs config.
//! * Invoke ids per remote peer; a reply is taken only from that peer with
//!   the request's invoke id, so a late reply after a timeout is dropped
//!   (counted as `late_replies`).
//! * Bindings: a device without an address is bound by its own Who-Is
//!   only (an I-Am counts only inside that window; exactly one address
//!   must answer, and confirm by its `object-identifier`), kept until it
//!   stops answering. A Forwarded-NPDU's origin is believed from the
//!   configured BBMD only.
//! * Ping: ReadProperty of the device object's `system-status`; any reply
//!   (an Error too) means the device is alive.
//! * Quality: with `check_status` the point's `status-flags` are read in
//!   the same request as `present-value`; a set `fault` flag makes the
//!   point `bad`. Out-of-service and overridden values are published as
//!   they are (the framework has no per-point `uncertain` from a driver).
//!
//! Actions: connection `who_is {low?, high?, wait_ms = 3000}` (level
//! config); device `list_objects {limit = 1000}` (level config),
//! `read_property {...}` (level read) and `relinquish {object_type,
//! instance, priority = 16}` (level config).
//!
//! Not supported: BACnet MS/TP (serial; a routed MS/TP device behind a
//! BACnet/IP router is), segmentation, COV subscriptions, alarms and
//! events, BACnet/SC, BACnet/IPv6. The link does not answer Who-Is itself.

#![forbid(unsafe_code)]

pub mod codec;
#[cfg(feature = "sim")]
pub mod sim;

use codec::{Apdu, AppValue, Bvlc, IAm, NetAddr, ObjectId, ObjectKind, PropRef};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;
use tracing::{debug, info, warn};
use wyrm_core::meta::{ActionResult, Writable};
use wyrm_core::{ActionMeta, NodeMeta, Perm, Status, TypeCode, Value};
use wyrm_driver_api::params::{field, ParamSpec};
// Traits (type namespace) beside the derive macros of the same name.
use wyrm_driver_api::{
    Args, Counters, Driver, DriverError, Level, LinkError, Outcome, Outcomes, ParamEnum, Params,
    PointId, Target,
};
use wyrm_link_io::{Instant, UdpSocket};

/// The `bacnet` link: the framework running [`BacnetDriver`].
#[cfg(feature = "native")]
pub type Bacnet = wyrm_link_sdk::driver::Framework<BacnetDriver>;

// Only on wasm32: natively the exports would be bare global `open`/`close`… symbols.
#[cfg(all(feature = "wasm", target_arch = "wasm32"))]
wyrm_link_guest::export_driver!(BacnetDriver, udp);

// ---------------------------------------------------------------- params

/// A BACnet/IP port.
#[derive(Debug, Clone, PartialEq, Params)]
pub struct Conn {
    /// Local IPv4 address the UDP socket binds to.
    #[param(default = "0.0.0.0", display = "Bind address", dest)]
    pub bind_host: String,
    #[param(default = 47808, display = "Bind port", dest)]
    pub bind_port: u16,
    /// Where Who-Is goes (IP:port), unless a BBMD is set.
    #[param(
        default = "255.255.255.255:47808",
        display = "Broadcast address",
        desc = "IP:port for Who-Is (the subnet's broadcast address)",
        reach = "udp",
        default_port = 47808
    )]
    pub broadcast: String,
    /// Register as a foreign device at this BBMD (IP:port); empty = none.
    #[param(
        default = "",
        display = "BBMD address",
        placeholder = "10.0.0.1:47808",
        desc = "foreign-device registration (empty = none)",
        reach = "udp",
        default_port = 47808
    )]
    pub bbmd: String,
    #[param(default = 300, min = 30, max = 65535, display = "BBMD TTL (s)")]
    pub bbmd_ttl_s: u16,
    /// Bound on each confirmed request.
    #[param(default = 3000, min = 100, max = 60000, display = "APDU timeout (ms)")]
    pub apdu_timeout_ms: u32,
    /// Repeats of a request after a timeout (not after an error reply).
    #[param(default = 1, min = 0, max = 5, display = "APDU retries")]
    pub apdu_retries: u8,
    /// The largest reply this link accepts.
    #[param(
        default = 1476,
        min = 50,
        max = 1476,
        display = "Max APDU length accepted"
    )]
    pub max_apdu: u16,
}

impl Conn {
    fn timeout(&self) -> Duration {
        Duration::from_millis(self.apdu_timeout_ms.into())
    }

    /// One request with its retries.
    fn per_request(&self) -> Duration {
        self.timeout() * (1 + u32::from(self.apdu_retries))
    }
}

/// A text that is no `a.b.c.d[:port]`, and why.
#[derive(Debug, Clone, PartialEq)]
pub struct AddrError {
    pub text: String,
    pub why: std::net::AddrParseError,
}

impl std::fmt::Display for AddrError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{:?} is not an IPv4 address (a.b.c.d[:port]): {}",
            self.text, self.why
        )
    }
}

impl std::error::Error for AddrError {}

/// `a.b.c.d` or `a.b.c.d:port` (default port 47808).
pub fn parse_addr(s: &str) -> Result<SocketAddrV4, AddrError> {
    let s = s.trim();
    if let Ok(a) = s.parse::<SocketAddrV4>() {
        return Ok(a);
    }
    s.parse::<Ipv4Addr>()
        .map(|ip| SocketAddrV4::new(ip, codec::DEFAULT_PORT))
        .map_err(|why| AddrError {
            text: s.to_owned(),
            why,
        })
}

fn parse_mac(s: &str) -> Result<Vec<u8>, String> {
    let h: String = s
        .chars()
        .filter(|c| !matches!(c, ':' | ' ' | '-'))
        .collect();
    if !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("mac: {s:?} is not hex"));
    }
    if h.is_empty() || !h.len().is_multiple_of(2) || h.len() > 14 {
        return Err(format!("mac: {s:?} is not 1…7 hex octets"));
    }
    wyrm_core::hex::decode(&h).ok_or_else(|| format!("mac: {s:?} is not hex"))
}

/// A BACnet device. Hand-written `Params`: the address, network and MAC
/// are checked together.
#[derive(Debug, Clone, PartialEq)]
pub struct Dev {
    pub instance: u32,
    /// Empty: found by Who-Is.
    pub address: String,
    /// DNET of a device behind a BACnet router; 0 = on this IP network.
    pub network: u16,
    /// DADR behind the router (hex), with `network`.
    pub mac: String,
    pub use_rpm: bool,
    /// 0 = from I-Am.
    pub max_apdu: u16,
    pub ping_s: f64,
    pub republish_s: f64,
}

impl Dev {
    fn key(&self) -> DevKey {
        DevKey {
            instance: self.instance,
            address: self.address.clone(),
            network: self.network,
            mac: self.mac.clone(),
        }
    }

    /// The address configured (`None`: by Who-Is).
    fn static_peer(&self) -> Result<Option<Peer>, String> {
        if self.address.trim().is_empty() {
            return Ok(None);
        }
        let addr = parse_addr(&self.address).map_err(|e| format!("address: {e}"))?;
        let net = if self.network == 0 {
            None
        } else {
            Some(NetAddr {
                net: self.network,
                mac: parse_mac(&self.mac)?,
            })
        };
        Ok(Some(Peer { addr, net }))
    }
}

impl Params for Dev {
    fn schema() -> Vec<ParamSpec> {
        vec![
            ParamSpec::new("instance", TypeCode::Number)
                .bounds(0.0, f64::from(codec::MAX_INSTANCE))
                .display("Device instance"),
            ParamSpec::new("address", TypeCode::String)
                .default("")
                .placeholder("192.168.1.20:47808")
                .desc("IP[:port]; empty = find the device by Who-Is")
                .display("Address"),
            ParamSpec::new("network", TypeCode::Number)
                .default(0u64)
                .bounds(0.0, 65534.0)
                .desc("network number of a device behind a BACnet router (0 = local)")
                .display("Network number"),
            ParamSpec::new("mac", TypeCode::String)
                .default("")
                .placeholder("0A")
                .desc("hex MAC behind the router (MS/TP: one octet)")
                .display("MAC address"),
            ParamSpec::new("use_rpm", TypeCode::Bool)
                .default(true)
                .display("Use ReadPropertyMultiple"),
            ParamSpec::new("max_apdu", TypeCode::Number)
                .default(0u64)
                .bounds(0.0, f64::from(codec::MAX_APDU))
                .desc("0 = from I-Am (480 if the device does not say); else 50…1476")
                .display("Max APDU"),
            ParamSpec::new("ping_s", TypeCode::Number)
                .default(10.0)
                .bounds(0.0, 3600.0)
                .desc("0 = no ping")
                .display("Ping rate (s)"),
            ParamSpec::new("republish_s", TypeCode::Number)
                .default(0.0)
                .bounds(0.0, 3600.0)
                .desc("publish unchanged values again after this long (0 = on change only)")
                .display("Republish unchanged values (s)"),
        ]
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_driver_api::LinkResult<Self> {
        let d = Dev {
            instance: field::int(m, "instance")?,
            address: field::string(m, "address")?,
            network: field::int(m, "network")?,
            mac: field::string(m, "mac")?,
            use_rpm: field::bool(m, "use_rpm")?,
            max_apdu: field::int(m, "max_apdu")?,
            ping_s: field::f64(m, "ping_s")?,
            republish_s: field::f64(m, "republish_s")?,
        };
        if d.max_apdu != 0 && d.max_apdu < 50 {
            return Err(LinkError::invalid_parameter(
                "max_apdu: 0 (from I-Am) or 50…1476",
            ));
        }
        if d.network != 0 && d.address.trim().is_empty() {
            return Err(LinkError::invalid_parameter(
                "network: a routed device needs the router's address",
            ));
        }
        if d.network != 0 && d.mac.trim().is_empty() {
            return Err(LinkError::invalid_parameter(
                "mac: a routed device needs its MAC address on that network",
            ));
        }
        if d.network == 0 && !d.mac.trim().is_empty() {
            return Err(LinkError::invalid_parameter(
                "mac: only for a device behind a router (set network)",
            ));
        }
        d.static_peer().map_err(LinkError::invalid_parameter)?;
        Ok(d)
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        BTreeMap::from([
            ("instance".into(), Value::UInt(self.instance.into())),
            ("address".into(), Value::Str(self.address.clone())),
            ("network".into(), Value::UInt(self.network.into())),
            ("mac".into(), Value::Str(self.mac.clone())),
            ("use_rpm".into(), Value::Bool(self.use_rpm)),
            ("max_apdu".into(), Value::UInt(self.max_apdu.into())),
            ("ping_s".into(), Value::Float(self.ping_s)),
            ("republish_s".into(), Value::Float(self.republish_s)),
        ])
    }
}

/// Object types a point can be on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, ParamEnum)]
pub enum ObjectType {
    AnalogInput,
    AnalogOutput,
    AnalogValue,
    BinaryInput,
    BinaryOutput,
    BinaryValue,
    Calendar,
    Command,
    Device,
    Loop,
    MultiStateInput,
    MultiStateOutput,
    Schedule,
    Averaging,
    MultiStateValue,
    Accumulator,
    PulseConverter,
    CharacterstringValue,
    IntegerValue,
    LargeAnalogValue,
    PositiveIntegerValue,
}

impl ObjectType {
    pub fn id(self) -> u16 {
        match self {
            ObjectType::AnalogInput => 0,
            ObjectType::AnalogOutput => 1,
            ObjectType::AnalogValue => 2,
            ObjectType::BinaryInput => 3,
            ObjectType::BinaryOutput => 4,
            ObjectType::BinaryValue => 5,
            ObjectType::Calendar => 6,
            ObjectType::Command => 7,
            ObjectType::Device => 8,
            ObjectType::Loop => 12,
            ObjectType::MultiStateInput => 13,
            ObjectType::MultiStateOutput => 14,
            ObjectType::Schedule => 17,
            ObjectType::Averaging => 18,
            ObjectType::MultiStateValue => 19,
            ObjectType::Accumulator => 23,
            ObjectType::PulseConverter => 24,
            ObjectType::CharacterstringValue => 40,
            ObjectType::IntegerValue => 45,
            ObjectType::LargeAnalogValue => 46,
            ObjectType::PositiveIntegerValue => 48,
        }
    }
}

/// Properties a point can read; `other` takes `property_id`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum Property {
    PresentValue,
    StatusFlags,
    Reliability,
    Units,
    OutOfService,
    EventState,
    ObjectName,
    Description,
    RelinquishDefault,
    PriorityArray,
    MinPresValue,
    MaxPresValue,
    HighLimit,
    LowLimit,
    CovIncrement,
    SystemStatus,
    /// Not a property: a `true` written to the point writes NULL to the
    /// object's `present-value` at the point's `priority`; it reads `true`
    /// while that slot of the priority array is empty.
    Relinquish,
    Other,
}

impl Property {
    /// The property id (`None` for `other`).
    pub fn id(self) -> Option<u32> {
        use codec::prop;
        Some(match self {
            Property::PresentValue => prop::PRESENT_VALUE,
            Property::StatusFlags => prop::STATUS_FLAGS,
            Property::Reliability => prop::RELIABILITY,
            Property::Units => prop::UNITS,
            Property::OutOfService => prop::OUT_OF_SERVICE,
            Property::EventState => prop::EVENT_STATE,
            Property::ObjectName => prop::OBJECT_NAME,
            Property::Description => prop::DESCRIPTION,
            Property::RelinquishDefault => prop::RELINQUISH_DEFAULT,
            Property::PriorityArray => prop::PRIORITY_ARRAY,
            Property::MinPresValue => prop::MIN_PRES_VALUE,
            Property::MaxPresValue => prop::MAX_PRES_VALUE,
            Property::HighLimit => prop::HIGH_LIMIT,
            Property::LowLimit => prop::LOW_LIMIT,
            Property::CovIncrement => prop::COV_INCREMENT,
            Property::SystemStatus => prop::SYSTEM_STATUS,
            Property::Relinquish | Property::Other => return None,
        })
    }
}

/// How a point's value is typed. `auto` follows the object type and the
/// property; the others name the application tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum DType {
    Auto,
    Real,
    Double,
    Unsigned,
    Signed,
    Enumerated,
    Boolean,
    CharacterString,
    BitString,
}

/// What a point's value is, resolved from `dtype`, the object type and
/// the property.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Real,
    Double,
    Unsigned,
    Signed,
    Enumerated,
    Boolean,
    /// ENUMERATED inactive/active shown as false/true.
    BinaryPv,
    CharString,
    BitString,
    /// `status-flags` as a map of the four flags.
    StatusFlags,
    /// A relinquish point: `true` while the slot at its priority is empty.
    Relinquished,
    /// Whatever the device sends (writes follow the value's type).
    Dynamic,
}

impl Kind {
    fn type_code(self) -> TypeCode {
        match self {
            Kind::Real | Kind::Double | Kind::Unsigned | Kind::Signed | Kind::Enumerated => {
                TypeCode::Number
            }
            Kind::Boolean | Kind::BinaryPv | Kind::Relinquished => TypeCode::Bool,
            Kind::CharString => TypeCode::String,
            Kind::BitString => TypeCode::Array,
            Kind::StatusFlags => TypeCode::Map,
            Kind::Dynamic => TypeCode::Dynamic,
        }
    }

    fn numeric(self) -> bool {
        matches!(
            self,
            Kind::Real | Kind::Double | Kind::Unsigned | Kind::Signed | Kind::Enumerated
        )
    }

    /// Octets a value takes in a reply (estimate for the batch plan).
    fn reply_octets(self) -> usize {
        match self {
            Kind::Real | Kind::Unsigned | Kind::Signed | Kind::Enumerated => 5,
            Kind::Double => 10,
            Kind::Boolean => 1,
            // an ENUMERATED 0/1
            Kind::BinaryPv => 2,
            Kind::Relinquished => 5,
            Kind::StatusFlags => 3,
            Kind::BitString => 8,
            Kind::CharString => 70,
            Kind::Dynamic => 40,
        }
    }
}

/// The kind of the value of `property` on an object of type `ty`.
fn value_kind(ty: ObjectType, property: Property) -> Kind {
    match property {
        Property::PresentValue | Property::RelinquishDefault => match ty {
            ObjectType::AnalogInput
            | ObjectType::AnalogOutput
            | ObjectType::AnalogValue
            | ObjectType::Loop
            | ObjectType::PulseConverter
            | ObjectType::Averaging => Kind::Real,
            ObjectType::LargeAnalogValue => Kind::Double,
            ObjectType::BinaryInput | ObjectType::BinaryOutput | ObjectType::BinaryValue => {
                Kind::BinaryPv
            }
            ObjectType::MultiStateInput
            | ObjectType::MultiStateOutput
            | ObjectType::MultiStateValue
            | ObjectType::Accumulator
            | ObjectType::Command
            | ObjectType::PositiveIntegerValue => Kind::Unsigned,
            ObjectType::IntegerValue => Kind::Signed,
            ObjectType::Calendar => Kind::Boolean,
            ObjectType::CharacterstringValue => Kind::CharString,
            ObjectType::Schedule | ObjectType::Device => Kind::Dynamic,
        },
        Property::MinPresValue
        | Property::MaxPresValue
        | Property::HighLimit
        | Property::LowLimit
        | Property::CovIncrement => {
            if ty == ObjectType::LargeAnalogValue {
                Kind::Double
            } else {
                Kind::Real
            }
        }
        Property::StatusFlags => Kind::StatusFlags,
        Property::Reliability | Property::Units | Property::EventState | Property::SystemStatus => {
            Kind::Enumerated
        }
        Property::OutOfService => Kind::Boolean,
        Property::ObjectName | Property::Description => Kind::CharString,
        Property::Relinquish => Kind::Relinquished,
        Property::PriorityArray | Property::Other => Kind::Dynamic,
    }
}

/// One point: a property of an object. Hand-written `Params` for the cross
/// rules (`property_id` with `other`, writable kinds, scale).
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    pub object_type: ObjectType,
    pub instance: u32,
    pub property: Property,
    pub property_id: u32,
    /// -1 = the whole property.
    pub array_index: i64,
    pub dtype: DType,
    pub check_status: bool,
    pub poll_s: f64,
    pub scale: f64,
    pub offset: f64,
    pub writable: bool,
    pub priority: u8,
    pub unit: String,
}

impl Point {
    pub fn object(&self) -> ObjectId {
        ObjectId::new(self.object_type.id(), self.instance)
    }

    /// What a poll reads.
    pub fn prop(&self) -> PropRef {
        if self.property == Property::Relinquish {
            return PropRef {
                id: codec::prop::PRIORITY_ARRAY,
                index: Some(self.priority.into()),
            };
        }
        PropRef {
            id: self.property.id().unwrap_or(self.property_id),
            index: u32::try_from(self.array_index).ok(),
        }
    }

    /// What a write writes.
    fn write_prop(&self) -> PropRef {
        if self.property == Property::Relinquish {
            return PropRef {
                id: codec::prop::PRESENT_VALUE,
                index: None,
            };
        }
        self.prop()
    }

    pub fn kind(&self) -> Kind {
        let auto = value_kind(self.object_type, self.property);
        if auto == Kind::Relinquished {
            return auto;
        }
        let k = match self.dtype {
            DType::Auto => return auto,
            DType::Real => Kind::Real,
            DType::Double => Kind::Double,
            DType::Unsigned => Kind::Unsigned,
            DType::Signed => Kind::Signed,
            DType::Enumerated => Kind::Enumerated,
            DType::Boolean => Kind::Boolean,
            DType::CharacterString => Kind::CharString,
            DType::BitString => Kind::BitString,
        };
        // status-flags stays a map when its own tag is named
        if k == Kind::BitString && auto == Kind::StatusFlags {
            auto
        } else {
            k
        }
    }

    /// Whether `status-flags` is read beside the value.
    fn reads_flags(&self) -> bool {
        self.check_status
            && self.property == Property::PresentValue
            && self.object_type != ObjectType::Device
    }

    fn scaled(&self) -> bool {
        self.scale != 1.0 || self.offset != 0.0
    }
}

impl Params for Point {
    fn schema() -> Vec<ParamSpec> {
        vec![
            ParamSpec::new("object_type", TypeCode::Enum)
                .one_of(ObjectType::NAMES)
                .display("Object type"),
            ParamSpec::new("instance", TypeCode::Number)
                .bounds(0.0, f64::from(codec::WILDCARD_INSTANCE))
                .display("Object instance"),
            ParamSpec::new("property", TypeCode::Enum)
                .one_of(Property::NAMES)
                .default("present_value")
                .display("Property"),
            ParamSpec::new("property_id", TypeCode::Number)
                .default(0u64)
                .bounds(0.0, 4_194_303.0)
                .desc("property identifier with property = other")
                .display("Property ID"),
            ParamSpec::new("array_index", TypeCode::Number)
                .default(-1i64)
                .bounds(-1.0, 4_294_967_294.0)
                .desc("-1 = the whole property")
                .display("Array index"),
            ParamSpec::new("dtype", TypeCode::Enum)
                .one_of(DType::NAMES)
                .default("auto")
                .desc("auto follows the object type and property")
                .display("Data type"),
            ParamSpec::new("check_status", TypeCode::Bool)
                .default(true)
                .desc("read status-flags with present-value; fault makes the value bad")
                .display("Check status flags"),
            ParamSpec::new("poll_s", TypeCode::Number)
                .default(5.0)
                .bounds(0.05, 86_400.0)
                .display("Poll rate (s)"),
            ParamSpec::new("scale", TypeCode::Number)
                .default(1.0)
                .display("Scaling"),
            ParamSpec::new("offset", TypeCode::Number)
                .default(0.0)
                .display("Scaling offset"),
            ParamSpec::new("writable", TypeCode::Bool)
                .default(false)
                .display("Writable"),
            ParamSpec::new("priority", TypeCode::Number)
                .default(16u64)
                .bounds(1.0, 16.0)
                .desc("write priority (1 highest … 16 lowest)")
                .display("Write priority"),
            ParamSpec::new("unit", TypeCode::String)
                .default("")
                .desc("shown as the point's unit (list_objects suggests one)")
                .display("Unit"),
        ]
    }

    fn from_map(m: &BTreeMap<String, Value>) -> wyrm_driver_api::LinkResult<Self> {
        let p = Point {
            object_type: field::enumv(m, "object_type")?,
            instance: field::int(m, "instance")?,
            property: field::enumv(m, "property")?,
            property_id: field::int(m, "property_id")?,
            array_index: field::int(m, "array_index")?,
            dtype: field::enumv(m, "dtype")?,
            check_status: field::bool(m, "check_status")?,
            poll_s: field::f64(m, "poll_s")?,
            scale: field::f64(m, "scale")?,
            offset: field::f64(m, "offset")?,
            writable: field::bool(m, "writable")?,
            priority: field::int(m, "priority")?,
            unit: field::string(m, "unit")?,
        };
        if p.property == Property::Relinquish && (p.dtype != DType::Auto || p.array_index != -1) {
            return Err(LinkError::invalid_parameter(
                "property: a relinquish point takes no dtype or array_index (it uses priority)",
            ));
        }
        if p.property != Property::Other && p.property_id != 0 {
            return Err(LinkError::invalid_parameter(
                "property_id: only with property = other",
            ));
        }
        if p.scale == 0.0 || !p.scale.is_finite() || !p.offset.is_finite() {
            return Err(LinkError::invalid_parameter(
                "scale: must be a finite number other than 0",
            ));
        }
        let k = p.kind();
        if p.scaled() && !k.numeric() {
            return Err(LinkError::invalid_parameter(
                "scale: only numeric values are scaled",
            ));
        }
        if p.writable && matches!(k, Kind::BitString | Kind::StatusFlags) {
            return Err(LinkError::invalid_parameter(
                "writable: bit strings (status-flags) are read only",
            ));
        }
        Ok(p)
    }

    fn to_map(&self) -> BTreeMap<String, Value> {
        BTreeMap::from([
            (
                "object_type".into(),
                Value::Str(self.object_type.name().into()),
            ),
            ("instance".into(), Value::UInt(self.instance.into())),
            ("property".into(), Value::Str(self.property.name().into())),
            ("property_id".into(), Value::UInt(self.property_id.into())),
            ("array_index".into(), Value::Int(self.array_index)),
            ("dtype".into(), Value::Str(self.dtype.name().into())),
            ("check_status".into(), Value::Bool(self.check_status)),
            ("poll_s".into(), Value::Float(self.poll_s)),
            ("scale".into(), Value::Float(self.scale)),
            ("offset".into(), Value::Float(self.offset)),
            ("writable".into(), Value::Bool(self.writable)),
            ("priority".into(), Value::UInt(self.priority.into())),
            ("unit".into(), Value::Str(self.unit.clone())),
        ])
    }
}

// ---------------------------------------------------------------- values

/// A REAL as the shortest decimal that reads back as the same `f32`
/// (`0.1`, not `0.10000000149011612`).
fn real(f: f32) -> f64 {
    f.to_string().parse().unwrap_or_else(|_| f64::from(f))
}

/// An application value as a WYRM value (no point semantics).
pub fn to_value(v: &AppValue) -> Value {
    let wild = |x: u8, w: usize| {
        if x == 0xFF {
            "*".repeat(w)
        } else {
            format!("{x:0w$}")
        }
    };
    match v {
        AppValue::Null => Value::Null,
        AppValue::Boolean(b) => Value::Bool(*b),
        AppValue::Unsigned(u) => Value::UInt(*u),
        AppValue::Signed(i) => Value::Int(*i),
        AppValue::Real(f) => Value::Float(real(*f)),
        AppValue::Double(f) => Value::Float(*f),
        AppValue::OctetString(b) => Value::Bytes(b.clone()),
        AppValue::CharString(s) => Value::Str(s.clone()),
        AppValue::BitString(bits) => Value::Array(bits.iter().map(|b| Value::Bool(*b)).collect()),
        AppValue::Enumerated(e) => Value::UInt((*e).into()),
        AppValue::Date(y, m, d, _) => {
            let year = if *y == 0xFF {
                "****".to_owned()
            } else {
                (1900 + u32::from(*y)).to_string()
            };
            Value::Str(format!("{year}-{}-{}", wild(*m, 2), wild(*d, 2)))
        }
        AppValue::Time(h, m, s, c) => Value::Str(format!(
            "{}:{}:{}.{}",
            wild(*h, 2),
            wild(*m, 2),
            wild(*s, 2),
            wild(*c, 2)
        )),
        AppValue::ObjectId(o) => Value::Str(o.to_string()),
        AppValue::Context(_, b) => Value::Bytes(b.clone()),
        AppValue::Constructed(_, items) => Value::Array(items.iter().map(to_value).collect()),
    }
}

wyrm_core::name_enum! {
    /// The four `status-flags`, bit 0 first.
    enum StatusFlag as "status flag" without codec {
        InAlarm => "in_alarm",
        Fault => "fault",
        Overridden => "overridden",
        OutOfService => "out_of_service",
    }
}

wyrm_core::name_enum! {
    /// BACnetSegmentation of an I-Am, in the order of its codes (0…3).
    enum Segmentation as "segmentation" without codec {
        Both => "both",
        Transmit => "transmit",
        Receive => "receive",
        None => "none",
    }
}

fn point_err(m: impl Into<String>) -> DriverError {
    DriverError::Point(m.into())
}

/// A point's value from the property's value(s).
fn decode_point(p: &Point, values: &[AppValue]) -> Result<Value, DriverError> {
    let k = p.kind();
    if k == Kind::Relinquished {
        return match values {
            [one] => Ok(Value::Bool(*one == AppValue::Null)),
            _ => Err(point_err("expected one slot of the priority array")),
        };
    }
    if k == Kind::Dynamic {
        return Ok(match values {
            [one] => to_value(one),
            many => Value::Array(many.iter().map(to_value).collect()),
        });
    }
    let v = match values {
        [one] => one,
        [] => return Err(point_err("the reply has no value")),
        many => {
            return Err(point_err(format!(
                "expected one value, got {} (set dtype auto or an array index)",
                many.len()
            )))
        }
    };
    let mismatch = || {
        point_err(format!(
            "the device sent {} for a {:?} point",
            v.tag_name(),
            p.dtype
        ))
    };
    let number = |x: f64| {
        if p.scaled() {
            Value::Float(x * p.scale + p.offset)
        } else {
            Value::Float(x)
        }
    };
    Ok(match (k, v) {
        (_, AppValue::Null) => return Err(point_err("the device sent NULL (no value)")),
        (Kind::Boolean | Kind::BinaryPv, AppValue::Boolean(b)) => Value::Bool(*b),
        (Kind::Boolean | Kind::BinaryPv, AppValue::Enumerated(e)) => Value::Bool(*e != 0),
        (Kind::CharString, AppValue::CharString(s)) => Value::Str(s.clone()),
        (Kind::StatusFlags, AppValue::BitString(bits)) => Value::Map(
            StatusFlag::ALL
                .iter()
                .enumerate()
                .map(|(i, f)| (f.name().to_owned(), Value::Bool(bits.get(i) == Some(&true))))
                .collect(),
        ),
        (Kind::BitString, AppValue::BitString(bits)) => {
            Value::Array(bits.iter().map(|b| Value::Bool(*b)).collect())
        }
        (k, AppValue::Real(f)) if k.numeric() => number(real(*f)),
        (k, AppValue::Double(f)) if k.numeric() => number(*f),
        (k, AppValue::Unsigned(u)) if k.numeric() => {
            if p.scaled() {
                number(*u as f64)
            } else {
                Value::UInt(*u)
            }
        }
        (k, AppValue::Enumerated(e)) if k.numeric() => {
            if p.scaled() {
                number(f64::from(*e))
            } else {
                Value::UInt((*e).into())
            }
        }
        (k, AppValue::Signed(i)) if k.numeric() => {
            if p.scaled() {
                number(*i as f64)
            } else {
                Value::Int(*i)
            }
        }
        _ => return Err(mismatch()),
    })
}

/// `fault` set in `status-flags` (the second value of a point's read).
fn flags_fault(values: &[AppValue]) -> Option<String> {
    match values {
        [AppValue::BitString(bits)] if bits.get(1) == Some(&true) => {
            Some("status-flags: fault".to_owned())
        }
        _ => None,
    }
}

/// A point's result from the read of its value and (with `check_status`)
/// of its `status-flags`. Flags without an answer (their request timed
/// out) leave the fault check undone: no answer for the point either, so
/// the framework's ladder applies to it. Flags the device refuses (it has
/// none) do not hide the value.
fn point_result(
    p: &Point,
    value: &Result<Vec<AppValue>, DriverError>,
    flags: Option<&Result<Vec<AppValue>, DriverError>>,
) -> Result<Value, DriverError> {
    let values = value.as_ref().map_err(Clone::clone)?;
    match flags {
        Some(Err(e @ (DriverError::Device(_) | DriverError::Transport(_)))) => Err(e.clone()),
        Some(Ok(fl)) => match flags_fault(fl) {
            Some(fault) => Err(point_err(fault)),
            None => decode_point(p, values),
        },
        _ => decode_point(p, values),
    }
}

/// The application value written for `v` on point `p` (scale undone).
fn encode_point(p: &Point, v: &Value) -> Result<AppValue, DriverError> {
    let k = p.kind();
    let raw = |x: f64| (x - p.offset) / p.scale;
    let num = || -> Result<f64, DriverError> {
        match v {
            Value::UInt(u) => Ok(*u as f64),
            Value::Int(i) => Ok(*i as f64),
            Value::Float(f) => Ok(*f),
            _ => Err(point_err("expected a number")),
        }
        .map(raw)
    };
    // rounded, then in the range of `T` (`min…max` names it)
    fn whole<T: TryFrom<i64, Error = std::num::TryFromIntError>>(
        x: f64,
        (min, max): (i64, i64),
    ) -> Result<T, DriverError> {
        let out = |why: &dyn std::fmt::Display| {
            point_err(format!("{x} is out of range {min}…{max} ({why})"))
        };
        let r = wyrm_core::value::whole(x.round()).map_err(|e| out(&e))?;
        T::try_from(r).map_err(|e| out(&e))
    }
    let real = |x: f64| -> Result<AppValue, DriverError> {
        if !x.is_finite() || x.abs() > f64::from(f32::MAX) {
            return Err(point_err(format!("{x} does not fit a REAL")));
        }
        Ok(AppValue::Real(x as f32))
    };
    Ok(match k {
        Kind::Real => real(num()?)?,
        Kind::Double => {
            let x = num()?;
            if !x.is_finite() {
                return Err(point_err(format!("{x} does not fit a DOUBLE")));
            }
            AppValue::Double(x)
        }
        Kind::Unsigned => {
            AppValue::Unsigned(u64::from(whole::<u32>(num()?, (0, u32::MAX.into()))?))
        }
        Kind::Enumerated => AppValue::Enumerated(whole::<u32>(num()?, (0, u32::MAX.into()))?),
        Kind::Signed => AppValue::Signed(i64::from(whole::<i32>(
            num()?,
            (i32::MIN.into(), i32::MAX.into()),
        )?)),
        Kind::Boolean => match v {
            Value::Bool(b) => AppValue::Boolean(*b),
            _ => return Err(point_err("expected true or false")),
        },
        Kind::BinaryPv => match v {
            Value::Bool(b) => AppValue::Enumerated(u32::from(*b)),
            _ => return Err(point_err("expected true or false")),
        },
        Kind::CharString => match v {
            Value::Str(s) => AppValue::CharString(s.clone()),
            _ => return Err(point_err("expected a string")),
        },
        Kind::BitString | Kind::StatusFlags => return Err(point_err("bit strings are read only")),
        Kind::Relinquished => match v {
            Value::Bool(true) => AppValue::Null,
            _ => {
                return Err(point_err(
                    "write true to relinquish; command a value on the object's value point",
                ))
            }
        },
        Kind::Dynamic => match v {
            Value::Null => AppValue::Null,
            Value::Bool(b) => AppValue::Boolean(*b),
            Value::UInt(u) => AppValue::Unsigned(*u),
            Value::Int(i) => AppValue::Signed(*i),
            Value::Float(f) => real(*f)?,
            Value::Str(s) => AppValue::CharString(s.clone()),
            _ => return Err(point_err("this value type cannot be written")),
        },
    })
}

// ---------------------------------------------------------------- transport

/// Where a device is: its (or its router's) IP:port, and its network
/// address behind the router.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Peer {
    pub addr: SocketAddrV4,
    pub net: Option<NetAddr>,
}

impl Peer {
    fn describe(&self) -> String {
        match &self.net {
            None => self.addr.to_string(),
            Some(n) => format!(
                "{} net {} mac {}",
                self.addr,
                n.net,
                wyrm_core::hex::encode_upper(&n.mac)
            ),
        }
    }
}

/// A device as configured (its state is kept per configuration).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct DevKey {
    instance: u32,
    address: String,
    network: u16,
    mac: String,
}

/// What the transport knows about one device.
#[derive(Debug, Default)]
struct DevState {
    peer: Option<Peer>,
    /// Max APDU the device accepts (I-Am, the param, or the default).
    max_apdu: Option<u16>,
    /// RPM is not supported: ReadProperty only.
    rpm_off: bool,
    /// Properties per RPM the device took at most (learned from aborts).
    /// Per read list (a poll plan, an action's reads; by [`reads_key`]),
    /// so one group of long strings does not cap the others. Bounded by
    /// [`CAPS_MAX`].
    max_items: HashMap<u64, usize>,
    /// Unicast Who-Is for max APDU sent on this transport.
    asked: bool,
}

/// An I-Am heard on this connection.
#[derive(Debug, Clone)]
pub struct Heard {
    pub peer: Peer,
    pub iam: IAm,
}

/// Default max APDU of a device that does not tell (a common MS/TP size).
const DEFAULT_DEVICE_APDU: u16 = 480;

wyrm_core::name_enum! {
    /// Diagnostics counters beside the standard ones.
    enum Diag as "bacnet diagnostics counter" without codec {
        /// Late replies dropped.
        Late => "late_replies",
        /// ReadPropertyMultiple requests split after an abort.
        Splits => "rpm_splits",
        /// Who-Is requests sent.
        WhoIs => "who_is_sent",
    }
}

/// A reply to a confirmed request.
#[derive(Debug, Clone, PartialEq)]
enum Reply {
    Simple,
    Complex(Vec<u8>),
    /// A segmented ComplexACK (not accepted).
    Segmented,
    Error(u32, u32),
    Reject(u8),
    Abort(u8),
}

/// Why a read did not give values.
#[derive(Debug, Clone, PartialEq)]
enum Fail {
    /// The service is not supported (RPM: fall back to ReadProperty).
    NotSupported(String),
    /// The reply would not fit without segmentation.
    TooBig(String),
    /// Error, Reject or Abort for the request.
    Refused(String),
    /// No reply, or the socket broke.
    Io(DriverError),
}

impl Fail {
    fn into_driver(self) -> DriverError {
        match self {
            Fail::NotSupported(m) | Fail::TooBig(m) | Fail::Refused(m) => DriverError::Point(m),
            Fail::Io(e) => e,
        }
    }
}

fn classify(service: u8, r: Reply) -> Result<Vec<u8>, Fail> {
    use codec::{abort, error, reject};
    match r {
        Reply::Complex(d) => Ok(d),
        Reply::Simple => Ok(Vec::new()),
        Reply::Segmented => Err(Fail::TooBig("the device sent a segmented reply".into())),
        Reply::Reject(reason) => {
            let m = format!("reject: {}", codec::reject_text(reason));
            Err(match reason {
                reject::UNRECOGNIZED_SERVICE => Fail::NotSupported(m),
                reject::BUFFER_OVERFLOW => Fail::TooBig(m),
                _ => Fail::Refused(m),
            })
        }
        Reply::Abort(reason) => {
            let m = format!("abort: {}", codec::abort_text(reason));
            Err(match reason {
                abort::SEGMENTATION_NOT_SUPPORTED
                | abort::BUFFER_OVERFLOW
                | abort::APDU_TOO_LONG => Fail::TooBig(m),
                _ => Fail::Refused(m),
            })
        }
        Reply::Error(class, code) => {
            let m = codec::error_text(class, code);
            let unsupported = class == error::CLASS_SERVICES
                && matches!(
                    code,
                    error::CODE_SERVICE_REQUEST_DENIED
                        | error::CODE_OPTIONAL_FUNCTIONALITY_NOT_SUPPORTED
                )
                && service == codec::service::READ_PROPERTY_MULTIPLE;
            Err(if unsupported {
                Fail::NotSupported(m)
            } else {
                Fail::Refused(m)
            })
        }
    }
}

/// What came in on the socket.
enum Incoming {
    Reply {
        peer: Peer,
        invoke_id: u8,
        /// The service the reply is for (none in a Reject or Abort).
        service: Option<u8>,
        reply: Reply,
    },
    IAm(Heard),
    BvlcResult {
        from: SocketAddrV4,
        code: u16,
    },
    Other,
}

/// Decode one datagram from `from`. A Forwarded-NPDU names its original
/// source; that is believed only from the configured `bbmd` (anyone else
/// could name any address), so one from elsewhere is dropped.
fn incoming(buf: &[u8], from: SocketAddr, bbmd: Option<SocketAddrV4>) -> Incoming {
    let SocketAddr::V4(from) = from else {
        return Incoming::Other;
    };
    let (origin, npdu) = match codec::parse_bvlc(buf) {
        Ok(Bvlc::Result(code)) => return Incoming::BvlcResult { from, code },
        Ok(Bvlc::Npdu {
            origin: Some(o),
            npdu,
            ..
        }) => {
            if bbmd != Some(from) {
                return Incoming::Other;
            }
            (o, npdu)
        }
        Ok(Bvlc::Npdu {
            origin: None, npdu, ..
        }) => (from, npdu),
        _ => return Incoming::Other,
    };
    let Ok(n) = codec::parse_npdu(npdu) else {
        return Incoming::Other;
    };
    if n.network_message {
        return Incoming::Other;
    }
    let peer = Peer {
        addr: origin,
        net: n.source.clone(),
    };
    let Ok(apdu) = codec::parse_apdu(n.apdu) else {
        return Incoming::Other;
    };
    let reply = match apdu {
        Apdu::Unconfirmed {
            service: codec::service::I_AM,
            data,
        } => {
            return match codec::parse_i_am(data) {
                Ok(iam) => Incoming::IAm(Heard { peer, iam }),
                Err(_) => Incoming::Other,
            }
        }
        Apdu::SimpleAck { .. } => Reply::Simple,
        Apdu::ComplexAck {
            segmented: true, ..
        } => Reply::Segmented,
        Apdu::ComplexAck { data, .. } => Reply::Complex(data.to_vec()),
        Apdu::Error { class, code, .. } => Reply::Error(class, code),
        Apdu::Reject { reason, .. } => Reply::Reject(reason),
        Apdu::Abort {
            server: true,
            reason,
            ..
        } => Reply::Abort(reason),
        _ => return Incoming::Other,
    };
    let service = match apdu {
        Apdu::SimpleAck { service, .. }
        | Apdu::ComplexAck { service, .. }
        | Apdu::Error { service, .. } => Some(service),
        _ => None,
    };
    match apdu.reply_invoke_id() {
        Some(invoke_id) => Incoming::Reply {
            peer,
            invoke_id,
            service,
            reply,
        },
        None => Incoming::Other,
    }
}

/// One read of a property, for [`Transport::read_many`].
#[derive(Debug, Clone, Copy)]
struct ReadItem {
    obj: ObjectId,
    prop: PropRef,
    /// Estimated octets of its value in a reply.
    est: usize,
}

/// A device ready for requests.
struct DevTarget {
    key: DevKey,
    peer: Peer,
    /// Largest APDU both ends take.
    limit: u16,
    use_rpm: bool,
    /// Found by Who-Is: forgotten when it stops answering.
    discovered: bool,
}

/// The open connection: one UDP socket for every device on it.
pub struct Transport {
    sock: UdpSocket,
    conn: Conn,
    broadcast: SocketAddrV4,
    bbmd: Option<SocketAddrV4>,
    /// When the foreign-device registration is renewed.
    reregister_at: Option<Instant>,
    devs: HashMap<DevKey, DevState>,
    outcomes: Outcomes,
    buf: Vec<u8>,
}

/// The next invoke id per remote peer, kept for the whole process: a
/// connection reopened on the same port (47808) goes on from where the old
/// socket stopped, so a late reply to the old socket is not taken for a
/// new request. Per peer: two tree devices that reach one device (an
/// address and Who-Is) share its id space.
static INVOKE_IDS: LazyLock<Mutex<HashMap<Peer, u8>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Peers remembered at most in [`INVOKE_IDS`] (only peers that requests go
/// to, so a bound that a real port never reaches).
const INVOKE_PEERS_MAX: usize = 65_536;

/// The first id to a peer is a random one: the table is empty when the process starts, and in a
/// component also after a trap or an edit, while a reply to the last id may be on its way.
fn next_invoke_id(peer: &Peer) -> Result<u8, DriverError> {
    let mut ids = INVOKE_IDS.lock().unwrap_or_else(|e| e.into_inner());
    if ids.len() >= INVOKE_PEERS_MAX && !ids.contains_key(peer) {
        ids.clear();
    }
    if let Some(next) = ids.get_mut(peer) {
        let id = *next;
        *next = next.wrapping_add(1);
        return Ok(id);
    }
    let mut first = [0];
    wyrm_link_io::random(&mut first)
        .map_err(|e| DriverError::Transport(format!("invoke id: {e}")))?;
    let [id] = first;
    ids.insert(peer.clone(), id.wrapping_add(1));
    Ok(id)
}

/// The socket of a port.
#[cfg(not(target_family = "wasm"))]
async fn bind_port(at: SocketAddr) -> Result<UdpSocket, DriverError> {
    let sock = UdpSocket::bind(at)
        .await
        .map_err(|e| io_err(&format!("bind {at}"), e))?;
    sock.set_broadcast(true)
        .map_err(|e| io_err("enable broadcast", e))?;
    Ok(sock)
}

/// The socket of a port. Without a `udp:broadcast` entry in the link's `net` the host refuses one
/// for broadcasts: then one that sends to single addresses only, which is enough for a BBMD and
/// for devices with an address.
#[cfg(target_family = "wasm")]
async fn bind_port(at: SocketAddr) -> Result<UdpSocket, DriverError> {
    match wyrm_link_io::bind_broadcast(at).await {
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => UdpSocket::bind(at).await,
        r => r,
    }
    .map_err(|e| io_err(&format!("bind {at}"), e))
}

fn io_err(what: &str, e: std::io::Error) -> DriverError {
    DriverError::Transport(format!("{what}: {e}"))
}

/// Receive errors that come from ICMP for an earlier datagram, not from
/// this socket (Windows reports them on unconnected UDP sockets).
fn transient(e: &std::io::Error) -> bool {
    matches!(
        e.kind(),
        std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::ConnectionRefused
    )
}

/// A request this link cannot frame: nothing was sent.
fn not_sent(e: codec::CodecError) -> DriverError {
    DriverError::Point(format!("request not sent: {e}"))
}

impl Transport {
    async fn open(conn: &Conn) -> Result<Self, DriverError> {
        let ip: Ipv4Addr = conn.bind_host.trim().parse().map_err(|e| {
            DriverError::Transport(format!(
                "bind_host: {:?} is not an IPv4 address: {e}",
                conn.bind_host
            ))
        })?;
        let broadcast = parse_addr(&conn.broadcast)
            .map_err(|e| DriverError::Transport(format!("broadcast: {e}")))?;
        let bbmd = if conn.bbmd.trim().is_empty() {
            None
        } else {
            Some(parse_addr(&conn.bbmd).map_err(|e| DriverError::Transport(format!("bbmd: {e}")))?)
        };
        let bind = SocketAddrV4::new(ip, conn.bind_port);
        let sock = bind_port(bind.into()).await?;
        let mut t = Transport {
            sock,
            conn: conn.clone(),
            broadcast,
            bbmd,
            reregister_at: None,
            devs: HashMap::new(),
            outcomes: Outcomes::default(),
            buf: vec![0; 2048],
        };
        if t.bbmd.is_some() {
            t.register().await?;
        }
        Ok(t)
    }

    /// Foreign-device registration at the BBMD: renewed at half its TTL.
    async fn register(&mut self) -> Result<(), DriverError> {
        let Some(bbmd) = self.bbmd else {
            return Ok(());
        };
        let frame = codec::bvlc_register(self.conn.bbmd_ttl_s);
        for attempt in 0..=self.conn.apdu_retries {
            let sent = Instant::now();
            self.sock
                .send_to(&frame, SocketAddr::V4(bbmd))
                .await
                .map_err(|e| io_err(&format!("register at {bbmd}"), e))?;
            let deadline = sent + self.conn.timeout();
            while let Some(inc) = self.recv_until(deadline).await? {
                if let Incoming::BvlcResult { from, code } = inc {
                    if from != bbmd {
                        continue;
                    }
                    if code != 0 {
                        self.outcomes.push(Outcome::Exception(sent.elapsed()));
                        return Err(DriverError::Transport(format!(
                            "BBMD {bbmd} refused the foreign-device registration (result 0x{code:04X})"
                        )));
                    }
                    self.outcomes.push(Outcome::Reply(sent.elapsed()));
                    let half = Duration::from_secs(u64::from(self.conn.bbmd_ttl_s) / 2);
                    self.reregister_at = Some(Instant::now() + half);
                    debug!(%bbmd, "registered as a foreign device");
                    return Ok(());
                }
            }
            self.outcomes.push(Outcome::Timeout);
            debug!(attempt, %bbmd, "no reply to the foreign-device registration");
        }
        Err(DriverError::Transport(format!(
            "BBMD {bbmd} did not answer the foreign-device registration"
        )))
    }

    async fn renew(&mut self) -> Result<(), DriverError> {
        match self.reregister_at {
            Some(at) if Instant::now() >= at => self.register().await,
            _ => Ok(()),
        }
    }

    /// The next frame before `deadline` (`None` = the deadline passed).
    /// Nothing is remembered here: an I-Am counts only for the Who-Is that
    /// waits for it ([`Transport::collect_i_am`]). The callers drop what they do not wait for and
    /// ask again, so the clock is read each time: `timeout_at` takes a datagram that is there
    /// also after its deadline, and on a busy segment there is always one.
    async fn recv_until(&mut self, deadline: Instant) -> Result<Option<Incoming>, DriverError> {
        while Instant::now() < deadline {
            let r = wyrm_link_io::timeout_at(deadline, self.sock.recv_from(&mut self.buf)).await;
            let (n, from) = match r {
                Err(_) => return Ok(None),
                Ok(Err(e)) if transient(&e) => continue,
                Ok(Err(e)) => return Err(io_err("receive", e)),
                Ok(Ok(x)) => x,
            };
            return Ok(Some(incoming(&self.buf[..n], from, self.bbmd)));
        }
        Ok(None)
    }

    async fn send(&mut self, frame: &[u8], to: SocketAddrV4) -> Result<(), DriverError> {
        match self.sock.send_to(frame, SocketAddr::V4(to)).await {
            Ok(_) => Ok(()),
            // A route or host problem concerns that device, not the socket.
            Err(e) => {
                self.outcomes.push(Outcome::Error);
                Err(DriverError::Device(format!("send to {to}: {e}")))
            }
        }
    }

    /// One confirmed request to `peer`, sent again after a timeout up to
    /// `apdu_retries` times with the same invoke id. Only a reply from the
    /// peer with that invoke id counts; others are dropped.
    async fn confirmed(
        &mut self,
        peer: &Peer,
        service: u8,
        data: &[u8],
    ) -> Result<Reply, DriverError> {
        self.renew().await?;
        let invoke_id = next_invoke_id(peer)?;
        let apdu = codec::confirmed_request(invoke_id, service, self.conn.max_apdu, data);
        let mut npdu = Vec::with_capacity(apdu.len() + 8);
        codec::npdu_header(&mut npdu, peer.net.as_ref(), true);
        npdu.extend_from_slice(&apdu);
        let frame = codec::bvlc_wrap(codec::bvlc::ORIGINAL_UNICAST, &npdu).map_err(not_sent)?;
        for attempt in 0..=self.conn.apdu_retries {
            let sent = Instant::now();
            self.send(&frame, peer.addr).await?;
            let deadline = sent + self.conn.timeout();
            while let Some(inc) = self.recv_until(deadline).await? {
                let Incoming::Reply {
                    peer: from,
                    invoke_id: id,
                    service: of,
                    reply,
                } = inc
                else {
                    continue;
                };
                if from != *peer {
                    continue;
                }
                // Reject and Abort name no service: the id alone.
                if id != invoke_id || of.is_some_and(|s| s != service) {
                    // A reply to an earlier request that timed out.
                    self.outcomes.push(Outcome::count(Diag::Late));
                    debug!(peer = %peer.describe(), id, invoke_id, "late reply dropped");
                    continue;
                }
                self.outcomes.push(match reply {
                    Reply::Simple | Reply::Complex(_) => Outcome::Reply(sent.elapsed()),
                    _ => Outcome::Exception(sent.elapsed()),
                });
                return Ok(reply);
            }
            self.outcomes.push(Outcome::Timeout);
            debug!(peer = %peer.describe(), attempt, invoke_id, "request timed out");
        }
        Err(DriverError::Device(format!(
            "no reply from {} after {} tries",
            peer.describe(),
            1 + u32::from(self.conn.apdu_retries)
        )))
    }

    /// Who-Is to every device (through the BBMD when registered), or
    /// unicast to `to`.
    async fn send_who_is(
        &mut self,
        range: Option<(u32, u32)>,
        to: Option<&Peer>,
    ) -> Result<(), DriverError> {
        let apdu = codec::who_is(range);
        let mut npdu = Vec::new();
        let frame = match to {
            Some(p) => {
                codec::npdu_header(&mut npdu, p.net.as_ref(), false);
                npdu.extend_from_slice(&apdu);
                codec::bvlc_wrap(codec::bvlc::ORIGINAL_UNICAST, &npdu).map_err(not_sent)?
            }
            None => {
                let global = NetAddr {
                    net: codec::GLOBAL_NET,
                    mac: Vec::new(),
                };
                codec::npdu_header(&mut npdu, Some(&global), false);
                npdu.extend_from_slice(&apdu);
                let f = if self.bbmd.is_some() {
                    codec::bvlc::DISTRIBUTE_BROADCAST
                } else {
                    codec::bvlc::ORIGINAL_BROADCAST
                };
                codec::bvlc_wrap(f, &npdu).map_err(not_sent)?
            }
        };
        let dest = match (to, self.bbmd) {
            (Some(p), _) => p.addr,
            (None, Some(b)) => b,
            (None, None) => self.broadcast,
        };
        self.renew().await?;
        self.outcomes.push(Outcome::count(Diag::WhoIs));
        self.send(&frame, dest).await
    }

    /// The I-Ams in `range` until `deadline` (the window of the Who-Is
    /// just sent), every answer kept: one device may answer from several
    /// addresses, or something else may answer for it. With `until`, the
    /// first I-Am from that peer ends the wait (only its answer counts).
    /// At most 8 addresses per instance and `cap` answers in all (I-Ams
    /// are easy to forge); `true` beside the answers when some were not
    /// kept for the cap.
    async fn collect_i_am(
        &mut self,
        range: Option<(u32, u32)>,
        deadline: Instant,
        until: Option<&Peer>,
        cap: usize,
    ) -> Result<(BTreeMap<u32, Vec<Heard>>, bool), DriverError> {
        let mut found: BTreeMap<u32, Vec<Heard>> = BTreeMap::new();
        let (mut kept, mut cut) = (0usize, false);
        while let Some(inc) = self.recv_until(deadline).await? {
            let Incoming::IAm(h) = inc else { continue };
            let inst = h.iam.device.instance;
            if range.is_some_and(|(lo, hi)| inst < lo || inst > hi) {
                continue;
            }
            let done = until.is_some_and(|p| *p == h.peer);
            let known = found
                .get(&inst)
                .is_some_and(|seen| seen.iter().any(|s| s.peer == h.peer));
            if !known {
                if kept >= cap {
                    cut = true;
                } else {
                    let seen = found.entry(inst).or_default();
                    if seen.len() < 8 {
                        seen.push(h);
                        kept += 1;
                    }
                }
            }
            if done {
                break;
            }
        }
        Ok((found, cut))
    }

    /// The device's address and limits: the configured address or Who-Is,
    /// and its max APDU (param, I-Am, or [`DEFAULT_DEVICE_APDU`]).
    async fn target(&mut self, dev: &Dev) -> Result<DevTarget, DriverError> {
        let key = dev.key();
        let configured = dev.static_peer().map_err(DriverError::Point)?;
        let discovered = configured.is_none();
        let st = self.devs.entry(key.clone()).or_default();
        if st.peer.is_none() {
            st.peer = configured.clone();
        }
        let (peer, known_apdu, asked) = (st.peer.clone(), st.max_apdu, st.asked);
        let (peer, max) = match peer {
            Some(peer) => {
                let max = match (dev.max_apdu, known_apdu) {
                    (0, Some(m)) => m,
                    // the configured address answers its own Who-Is (only
                    // its answer counts: the binding is the address, and
                    // that answer ends the wait)
                    (0, None) if !asked => {
                        self.devs.entry(key.clone()).or_default().asked = true;
                        let range = Some((dev.instance, dev.instance));
                        self.send_who_is(range, Some(&peer)).await?;
                        let deadline = Instant::now() + self.conn.timeout();
                        self.collect_i_am(range, deadline, Some(&peer), ONE_DEVICE_ANSWERS)
                            .await?
                            .0
                            .remove(&dev.instance)
                            .and_then(|hs| hs.into_iter().find(|h| h.peer == peer))
                            .map_or(DEFAULT_DEVICE_APDU, |h| h.iam.max_apdu)
                    }
                    (0, None) => DEFAULT_DEVICE_APDU,
                    (m, _) => m,
                };
                (peer, max)
            }
            None => {
                let h = self.discover(dev.instance).await?;
                let max = if dev.max_apdu > 0 {
                    dev.max_apdu
                } else {
                    h.iam.max_apdu
                };
                debug!(device = dev.instance, peer = %h.peer.describe(), "found by Who-Is");
                (h.peer, max)
            }
        };
        let st = self.devs.entry(key.clone()).or_default();
        st.peer = Some(peer.clone());
        st.max_apdu = Some(max);
        let use_rpm = dev.use_rpm && !st.rpm_off;
        Ok(DevTarget {
            key,
            peer,
            limit: max.clamp(50, codec::MAX_APDU).min(self.conn.max_apdu),
            use_rpm,
            discovered,
        })
    }

    /// Bind a device without an address: Who-Is for its instance (with
    /// the connection's retries), waiting the whole window. Exactly one
    /// address must answer (two are refused: set the address), and it must
    /// then confirm the binding by a read of the device's
    /// `object-identifier`. A binding is kept until the device stops
    /// answering ([`Transport::forget`]); no I-Am replaces it.
    async fn discover(&mut self, instance: u32) -> Result<Heard, DriverError> {
        let range = Some((instance, instance));
        for _ in 0..=self.conn.apdu_retries {
            self.send_who_is(range, None).await?;
            let deadline = Instant::now() + self.conn.timeout();
            let mut answers = self
                .collect_i_am(range, deadline, None, ONE_DEVICE_ANSWERS)
                .await?
                .0
                .remove(&instance)
                .unwrap_or_default();
            match answers.len() {
                0 => continue,
                1 => {
                    let h = answers.remove(0);
                    self.confirm(instance, &h.peer).await?;
                    return Ok(h);
                }
                _ => {
                    let at: Vec<String> = answers.iter().map(|h| h.peer.describe()).collect();
                    return Err(DriverError::Device(format!(
                        "device {instance} answered Who-Is from {}; set its address",
                        at.join(", ")
                    )));
                }
            }
        }
        Err(DriverError::Device(format!(
            "device {instance} did not answer Who-Is"
        )))
    }

    /// A new binding answers a read of its device object's identifier with
    /// that identifier.
    async fn confirm(&mut self, instance: u32, peer: &Peer) -> Result<(), DriverError> {
        let obj = ObjectId::new(ObjectId::DEVICE, instance);
        let prop = PropRef {
            id: codec::prop::OBJECT_IDENTIFIER,
            index: None,
        };
        let data = codec::read_property(obj, prop);
        let r = self
            .confirmed(peer, codec::service::READ_PROPERTY, &data)
            .await?;
        let ok = classify(codec::service::READ_PROPERTY, r)
            .ok()
            .and_then(|d| codec::parse_read_property_ack(&d).ok())
            .is_some_and(|(o, _, v)| o == obj && v == [AppValue::ObjectId(obj)]);
        if !ok {
            return Err(DriverError::Device(format!(
                "{} answered Who-Is for device {instance} but does not confirm it",
                peer.describe()
            )));
        }
        Ok(())
    }

    /// A device found by Who-Is that stopped answering is looked for again.
    fn forget(&mut self, t: &DevTarget) {
        if t.discovered {
            if let Some(st) = self.devs.get_mut(&t.key) {
                st.peer = None;
                st.max_apdu = None;
            }
        }
    }

    async fn read_property(
        &mut self,
        t: &DevTarget,
        item: &ReadItem,
    ) -> Result<Vec<AppValue>, Fail> {
        let data = codec::read_property(item.obj, item.prop);
        let r = self
            .confirmed(&t.peer, codec::service::READ_PROPERTY, &data)
            .await
            .map_err(Fail::Io)?;
        let d = classify(codec::service::READ_PROPERTY, r)?;
        let (obj, prop, values) = codec::parse_read_property_ack(&d)
            .map_err(|e| Fail::Refused(format!("bad ReadProperty-ACK: {e}")))?;
        if obj != item.obj || prop != item.prop {
            return Err(Fail::Refused(format!(
                "the reply is for {obj} property {}, not the one asked",
                prop.id
            )));
        }
        Ok(values)
    }

    /// One RPM of `items` → a result per item.
    async fn rpm(
        &mut self,
        t: &DevTarget,
        items: &[ReadItem],
    ) -> Result<Vec<Result<Vec<AppValue>, DriverError>>, Fail> {
        let specs = rpm_specs(items);
        let data = codec::read_property_multiple(&specs);
        let r = self
            .confirmed(&t.peer, codec::service::READ_PROPERTY_MULTIPLE, &data)
            .await
            .map_err(Fail::Io)?;
        let d = classify(codec::service::READ_PROPERTY_MULTIPLE, r)?;
        let results = codec::parse_read_property_multiple_ack(&d)
            .map_err(|e| Fail::Refused(format!("bad ReadPropertyMultiple-ACK: {e}")))?;
        let mut by: HashMap<(ObjectId, PropRef), codec::PropResult> = HashMap::new();
        for (obj, prop, res) in results {
            by.entry((obj, prop)).or_insert(res);
        }
        Ok(items
            .iter()
            .map(|i| match by.get(&(i.obj, i.prop)) {
                Some(Ok(v)) => Ok(v.clone()),
                Some(Err((class, code))) => Err(point_err(codec::error_text(*class, *code))),
                None => Err(point_err("the device left the property out of its reply")),
            })
            .collect())
    }

    /// Read `items` (RPM batches, or ReadProperty each). Stops at the first
    /// timeout (every unread item fails with it) and at `deadline`.
    async fn read_many(
        &mut self,
        t: &mut DevTarget,
        items: &[ReadItem],
        deadline: Option<Instant>,
    ) -> Vec<Result<Vec<AppValue>, DriverError>> {
        let mut out: Vec<Option<Result<Vec<AppValue>, DriverError>>> = vec![None; items.len()];
        let mut single: VecDeque<usize> = VecDeque::new();
        let fill = |out: &mut Vec<Option<Result<Vec<AppValue>, DriverError>>>, e: &DriverError| {
            for o in out.iter_mut().filter(|o| o.is_none()) {
                *o = Some(Err(e.clone()));
            }
        };
        let late = |d: Option<Instant>| d.is_some_and(|d| Instant::now() >= d);
        let time_up = DriverError::Device("stopped at the action's time limit".into());
        if t.use_rpm {
            let key = reads_key(items);
            let cap = self
                .devs
                .get(&t.key)
                .and_then(|s| s.max_items.get(&key).copied());
            let mut queue: VecDeque<std::ops::Range<usize>> =
                chunks(items, t.limit, cap).into_iter().collect();
            while let Some(r) = queue.pop_front() {
                if late(deadline) {
                    fill(&mut out, &time_up);
                    break;
                }
                match self.rpm(t, &items[r.clone()]).await {
                    Ok(res) => {
                        for (i, v) in r.zip(res) {
                            out[i] = Some(v);
                        }
                    }
                    Err(Fail::NotSupported(m)) => {
                        info!(
                            device = t.key.instance,
                            "ReadPropertyMultiple not supported ({m}); ReadProperty from now on"
                        );
                        if let Some(st) = self.devs.get_mut(&t.key) {
                            st.rpm_off = true;
                        }
                        t.use_rpm = false;
                        single.extend(r);
                        for q in queue.drain(..) {
                            single.extend(q);
                        }
                    }
                    Err(Fail::TooBig(m)) if r.len() > 1 => {
                        let half = r.len() / 2;
                        debug!(device = t.key.instance, items = r.len(), "{m}; splitting");
                        self.outcomes.push(Outcome::count(Diag::Splits));
                        if let Some(st) = self.devs.get_mut(&t.key) {
                            if st.max_items.len() >= CAPS_MAX && !st.max_items.contains_key(&key) {
                                st.max_items.clear();
                            }
                            let c = st.max_items.entry(key).or_insert(half);
                            *c = (*c).min(half).max(1);
                        }
                        queue.push_front(r.start + half..r.end);
                        queue.push_front(r.start..r.start + half);
                    }
                    // The whole request refused: read each, so that one bad
                    // property does not fail the others.
                    Err(Fail::Refused(_)) if r.len() > 1 => single.extend(r),
                    Err(Fail::Io(e)) => {
                        if matches!(e, DriverError::Device(_)) {
                            self.forget(t);
                        }
                        fill(&mut out, &e);
                        return out.into_iter().flatten().collect();
                    }
                    Err(f) => {
                        let e = f.into_driver();
                        for i in r {
                            out[i] = Some(Err(e.clone()));
                        }
                    }
                }
            }
        } else {
            single.extend(0..items.len());
        }
        while let Some(i) = single.pop_front() {
            if out[i].is_some() {
                continue;
            }
            if late(deadline) {
                fill(&mut out, &time_up);
                break;
            }
            match self.read_property(t, &items[i]).await {
                Ok(v) => out[i] = Some(Ok(v)),
                Err(Fail::Io(e)) => {
                    if matches!(e, DriverError::Device(_)) {
                        self.forget(t);
                    }
                    fill(&mut out, &e);
                    break;
                }
                Err(f) => out[i] = Some(Err(f.into_driver())),
            }
        }
        out.into_iter()
            .map(|o| o.unwrap_or_else(|| Err(point_err("not read"))))
            .collect()
    }
}

/// Read lists per device whose learned RPM cap is kept.
const CAPS_MAX: usize = 64;

/// The identity of a read list (its objects and properties) for the
/// learned RPM cap.
fn reads_key(items: &[ReadItem]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for i in items {
        (i.obj, i.prop).hash(&mut h);
    }
    h.finish()
}

/// RPM read specs of `items`: adjacent items of one object share a spec.
fn rpm_specs(items: &[ReadItem]) -> Vec<(ObjectId, Vec<PropRef>)> {
    let mut specs: Vec<(ObjectId, Vec<PropRef>)> = Vec::new();
    for i in items {
        match specs.last_mut() {
            Some((o, props)) if *o == i.obj => props.push(i.prop),
            _ => specs.push((i.obj, vec![i.prop])),
        }
    }
    specs
}

/// Octets of a context-tagged unsigned.
fn ctx_len(v: u32) -> usize {
    1 + match v {
        0..=0xFF => 1,
        0x100..=0xFFFF => 2,
        0x1_0000..=0xFF_FFFF => 3,
        _ => 4,
    }
}

/// Split `items` into RPM requests whose request and estimated reply fit
/// `limit` octets, with at most `cap` properties each.
fn chunks(items: &[ReadItem], limit: u16, cap: Option<usize>) -> Vec<std::ops::Range<usize>> {
    // APDU header: request 4 octets, ComplexACK 3.
    let limit = usize::from(limit);
    let mut out = Vec::new();
    let (mut start, mut req, mut rep) = (0usize, 4usize, 3usize);
    let mut last: Option<ObjectId> = None;
    for (i, it) in items.iter().enumerate() {
        let new_obj = last != Some(it.obj);
        let obj_cost = if new_obj { 5 + 2 } else { 0 };
        let index = it.prop.index.map_or(0, ctx_len);
        let prop = ctx_len(it.prop.id);
        // the result: [4]{value} (2 + the value), or [5]{class, code} (6)
        let result = (2 + it.est).max(6);
        let item_req = obj_cost + prop + index;
        let item_rep = obj_cost + prop + index + result;
        let full = cap.is_some_and(|c| i - start >= c);
        if i > start && (full || req + item_req > limit || rep + item_rep > limit) {
            out.push(start..i);
            start = i;
            req = 4 + 7 + prop + index;
            rep = 3 + 7 + prop + index + result;
        } else {
            req += item_req;
            rep += item_rep;
        }
        last = Some(it.obj);
    }
    if start < items.len() {
        out.push(start..items.len());
    }
    out
}

// ---------------------------------------------------------------- plan

/// The reads of one `(device, poll period)` group: each point's value and,
/// with `check_status`, its `status-flags`; sorted by object so that RPM
/// specs share objects.
pub struct Plan {
    members: Vec<(PointId, Point)>,
    items: Vec<ReadItem>,
    /// Per member: its value item and its flags item.
    slots: Vec<(usize, Option<usize>)>,
}

impl Plan {
    pub fn reads(&self) -> usize {
        self.items.len()
    }
}

// ---------------------------------------------------------------- actions

/// Bound on `list_objects`: below the gateway's wait on an action.
const LIST_ACTION_MS: u32 = 170_000;
/// What `list_objects` may use from its own start.
const LIST_BUDGET_MS: u64 = 160_000;
/// Bound on `who_is`: its longest wait and a margin.
const WHO_IS_MAX_WAIT_MS: u64 = 30_000;
const WHO_IS_ACTION_MS: u32 = 35_000;
/// Answers `who_is` keeps at most (an I-Am is easy to forge; the action's
/// reply must stay bounded).
const WHO_IS_ANSWERS_MAX: usize = 10_000;
/// Answers kept when one instance is asked for (8 addresses at most).
const ONE_DEVICE_ANSWERS: usize = 8;
/// Bound on `read_property` and `relinquish`.
const READ_ACTION_MS: u32 = 60_000;

/// `who_is {low?, high?, wait_ms = 3000}`.
#[derive(Args)]
struct WhoIs {
    #[param(
        display = "Low instance",
        desc = "with high; empty = all",
        max = codec::MAX_INSTANCE
    )]
    low: Option<u32>,
    #[param(
        display = "High instance",
        desc = "with low",
        max = codec::MAX_INSTANCE
    )]
    high: Option<u32>,
    #[param(
        display = "Wait (ms)",
        desc = "how long to collect I-Am, 100…30000",
        default = 3000,
        min = 100,
        max = WHO_IS_MAX_WAIT_MS
    )]
    wait_ms: u64,
}

/// `list_objects {limit = 1000}`.
#[derive(Args)]
struct ListObjects {
    #[param(
        display = "Limit",
        desc = "objects at most, 1…10000",
        default = 1000,
        min = 1,
        max = 10_000
    )]
    limit: u64,
}

/// `read_property {object_type, instance, property = present_value,
/// array_index?}`.
#[derive(Args)]
struct ReadProperty {
    #[param(choice, display = "Object type")]
    object_type: ObjectKind,
    #[param(display = "Object instance", desc = "", max = codec::WILDCARD_INSTANCE)]
    instance: u32,
    /// A point's property with an id, or one of [`ExtraProperty`].
    #[param(display = "Property", suggest = property_names())]
    property: Option<String>,
    #[param(
        display = "Array index",
        desc = "empty = the whole property",
        max = u32::MAX - 1
    )]
    array_index: Option<u32>,
}

/// `relinquish {object_type, instance, priority = 16}`.
#[derive(Args)]
struct Relinquish {
    #[param(choice, display = "Object type")]
    object_type: ObjectKind,
    #[param(display = "Object instance", desc = "", max = codec::MAX_INSTANCE)]
    instance: u32,
    #[param(
        display = "Priority",
        desc = "1…16; NULL is written there",
        default = 16,
        min = 1,
        max = 16
    )]
    priority: u64,
}

fn action_err(e: DriverError) -> LinkError {
    match e {
        DriverError::Transport(m) => LinkError::new(Status::Disconnected, m),
        DriverError::Device(m) => LinkError::timeout(m),
        DriverError::Point(m) => LinkError::invalid_parameter(m),
    }
}

fn fail_err(f: Fail) -> LinkError {
    match f {
        Fail::Io(e) => action_err(e),
        Fail::NotSupported(m) => LinkError::not_supported(m),
        Fail::TooBig(m) | Fail::Refused(m) => LinkError::new(Status::InvalidParameter, m),
    }
}

/// `who_is {low?, high?, wait_ms = 3000}` → the devices that answered.
async fn who_is_action(t: &mut Transport, args: Value) -> Result<Value, LinkError> {
    let WhoIs {
        low,
        high,
        wait_ms: wait,
    } = WhoIs::decode(args)?;
    let range = match (low, high) {
        (None, None) => None,
        (Some(l), Some(h)) if l <= h => Some((l, h)),
        (Some(l), Some(h)) => {
            return Err(LinkError::invalid_parameter(format!(
                "low: {l} is above high ({h})"
            )))
        }
        _ => {
            return Err(LinkError::invalid_parameter(
                "low and high: give both or neither",
            ))
        }
    };
    t.send_who_is(range, None).await.map_err(action_err)?;
    let deadline = Instant::now() + Duration::from_millis(wait);
    let (found, cut) = t
        .collect_i_am(range, deadline, None, WHO_IS_ANSWERS_MAX)
        .await
        .map_err(action_err)?;
    if cut {
        warn!(
            max = WHO_IS_ANSWERS_MAX,
            "who_is: more answers than the list keeps; narrow low…high"
        );
    }
    Ok(Value::Array(
        found
            .into_values()
            .flatten()
            .map(|h| {
                let mut m = BTreeMap::from([
                    (
                        "instance".to_owned(),
                        Value::UInt(h.iam.device.instance.into()),
                    ),
                    ("address".to_owned(), Value::Str(h.peer.addr.to_string())),
                    ("vendor_id".to_owned(), Value::UInt(h.iam.vendor_id.into())),
                    ("max_apdu".to_owned(), Value::UInt(h.iam.max_apdu.into())),
                    (
                        "segmentation".to_owned(),
                        Value::Str(
                            usize::try_from(h.iam.segmentation)
                                .ok()
                                .and_then(|code| Segmentation::ALL.get(code))
                                .map_or("unknown", |s| s.name())
                                .to_owned(),
                        ),
                    ),
                ]);
                if let Some(n) = &h.peer.net {
                    m.insert("network".into(), Value::UInt(n.net.into()));
                    m.insert(
                        "mac".into(),
                        Value::Str(wyrm_core::hex::encode_upper(&n.mac)),
                    );
                }
                Value::Map(m)
            })
            .collect(),
    ))
}

/// Object types whose objects have `units`.
fn has_units(ty: u16) -> bool {
    matches!(ty, 0 | 1 | 2 | 12 | 18 | 23 | 24 | 45 | 46 | 48)
}

/// `list_objects {limit = 1000}`: the device's `object-list` (whole, or
/// index by index when the whole list does not fit one reply), then each
/// object's name (and units).
async fn list_objects(t: &mut Transport, dev: &Dev, args: Value) -> Result<Value, LinkError> {
    // within 1…10000 by the declared bounds
    let limit = usize::try_from(ListObjects::decode(args)?.limit)
        .map_err(|e| LinkError::invalid_parameter(format!("limit: {e}")))?;
    let deadline = Instant::now() + Duration::from_millis(LIST_BUDGET_MS);
    let mut tg = t.target(dev).await.map_err(action_err)?;
    let dev_obj = ObjectId::new(ObjectId::DEVICE, dev.instance);
    let whole = ReadItem {
        obj: dev_obj,
        prop: PropRef {
            id: codec::prop::OBJECT_LIST,
            index: None,
        },
        est: 0,
    };
    let ids = |values: &[AppValue]| -> Vec<ObjectId> {
        values
            .iter()
            .filter_map(|v| match v {
                AppValue::ObjectId(o) => Some(*o),
                _ => None,
            })
            .collect()
    };
    let (mut objects, total) = match t.read_property(&tg, &whole).await {
        Ok(values) => {
            let all = ids(&values);
            let n = all.len();
            (all, n)
        }
        Err(Fail::Io(e)) => return Err(action_err(e)),
        // Too long for one reply (no segmentation): read the length, then
        // the entries.
        Err(Fail::TooBig(_) | Fail::Refused(_)) => {
            let len_item = ReadItem {
                prop: PropRef {
                    id: codec::prop::OBJECT_LIST,
                    index: Some(0),
                },
                ..whole
            };
            let len = match t
                .read_property(&tg, &len_item)
                .await
                .map_err(fail_err)?
                .as_slice()
            {
                // a count above what this host can address is more than
                // `limit` anyway
                [AppValue::Unsigned(n)] => usize::try_from(*n).unwrap_or(usize::MAX),
                _ => {
                    return Err(LinkError::new(
                        Status::InvalidMessage,
                        "object-list[0] is not a length",
                    ))
                }
            };
            let entries: Vec<ReadItem> = (1u32..)
                .take(len.min(limit))
                .map(|i| ReadItem {
                    prop: PropRef {
                        id: codec::prop::OBJECT_LIST,
                        index: Some(i),
                    },
                    est: 5,
                    ..whole
                })
                .collect();
            let res = t.read_many(&mut tg, &entries, Some(deadline)).await;
            let mut objs = Vec::new();
            for r in res {
                match r {
                    Ok(v) => objs.extend(ids(&v)),
                    Err(DriverError::Point(_)) => {}
                    Err(e) => {
                        if objs.is_empty() {
                            return Err(action_err(e));
                        }
                        break;
                    }
                }
            }
            (objs, len)
        }
        Err(f) => return Err(fail_err(f)),
    };
    objects.truncate(limit);
    let mut reads = Vec::new();
    for o in &objects {
        reads.push(ReadItem {
            obj: *o,
            prop: PropRef {
                id: codec::prop::OBJECT_NAME,
                index: None,
            },
            est: Kind::CharString.reply_octets(),
        });
        if has_units(o.ty) {
            reads.push(ReadItem {
                obj: *o,
                prop: PropRef {
                    id: codec::prop::UNITS,
                    index: None,
                },
                est: 5,
            });
        }
    }
    let res = t.read_many(&mut tg, &reads, Some(deadline)).await;
    let mut got: HashMap<(ObjectId, u32), Value> = HashMap::new();
    let mut truncated = objects.len() < total;
    for (it, r) in reads.iter().zip(res) {
        match r {
            Ok(v) => {
                if let Some(first) = v.first() {
                    got.insert((it.obj, it.prop.id), to_value(first));
                }
            }
            Err(DriverError::Point(_)) => {}
            Err(_) => truncated = true,
        }
    }
    let list = objects
        .iter()
        .map(|o| {
            let mut m = BTreeMap::from([
                (
                    "object_type".to_owned(),
                    codec::object_type_name(o.ty)
                        .map_or_else(|| Value::UInt(o.ty.into()), |n| Value::Str(n.into())),
                ),
                ("instance".to_owned(), Value::UInt(o.instance.into())),
            ]);
            if let Some(n) = got.get(&(*o, codec::prop::OBJECT_NAME)) {
                m.insert("name".into(), n.clone());
            }
            // an ENUMERATED is at most 32 bits: a larger number names no unit
            let units = got.get(&(*o, codec::prop::UNITS));
            if let Some(u) = units.and_then(|v| v.to_int::<u32>().ok()) {
                let (name, sym) = codec::unit(u);
                m.insert("units".into(), Value::Str(name));
                m.insert("unit".into(), Value::Str(sym.into()));
            }
            Value::Map(m)
        })
        .collect();
    Ok(Value::Map(BTreeMap::from([
        ("objects".into(), Value::Array(list)),
        ("count".into(), Value::UInt(total as u64)),
        ("truncated".into(), Value::Bool(truncated)),
    ])))
}

wyrm_core::name_enum! {
    /// The properties `read_property` takes by name besides a point's.
    enum ExtraProperty as "property" without codec {
        ObjectList => "object_list",
        ObjectIdentifier => "object_identifier",
        ObjectType => "object_type",
        VendorIdentifier => "vendor_identifier",
        MaxApduLengthAccepted => "max_apdu_length_accepted",
        SegmentationSupported => "segmentation_supported",
        NumberOfStates => "number_of_states",
    }
}

impl ExtraProperty {
    fn id(self) -> u32 {
        match self {
            ExtraProperty::ObjectList => codec::prop::OBJECT_LIST,
            ExtraProperty::ObjectIdentifier => codec::prop::OBJECT_IDENTIFIER,
            ExtraProperty::ObjectType => codec::prop::OBJECT_TYPE,
            ExtraProperty::VendorIdentifier => codec::prop::VENDOR_IDENTIFIER,
            ExtraProperty::MaxApduLengthAccepted => codec::prop::MAX_APDU_LENGTH_ACCEPTED,
            ExtraProperty::SegmentationSupported => codec::prop::SEGMENTATION_SUPPORTED,
            ExtraProperty::NumberOfStates => codec::prop::NUMBER_OF_STATES,
        }
    }
}

/// The id of a property `read_property` takes by name: a point's property
/// that has an id (not `other`, not `relinquish`), or an [`ExtraProperty`].
fn named_property(name: &str) -> Option<u32> {
    ExtraProperty::from_name(name)
        .map(ExtraProperty::id)
        .or_else(|| Property::from_name(name).and_then(Property::id))
}

/// Every name [`named_property`] takes, the points' first (the form's list).
fn property_names() -> Vec<&'static str> {
    Property::NAMES
        .iter()
        .chain(ExtraProperty::NAMES)
        .copied()
        .filter(|n| named_property(n).is_some())
        .collect()
}

/// `read_property {object_type, instance, property = present_value,
/// array_index?}` → `{value}` (the values as they came, an array when
/// there are several).
async fn read_property_action(
    t: &mut Transport,
    dev: &Dev,
    args: Value,
) -> Result<Value, LinkError> {
    let a = ReadProperty::decode(args)?;
    let (ty, instance, index) = (a.object_type.code(), a.instance, a.array_index);
    let id = match a.property.as_deref() {
        None => codec::prop::PRESENT_VALUE,
        Some(name) => named_property(name)
            .ok_or_else(|| LinkError::invalid_parameter(format!("property: unknown {name}")))?,
    };
    let tg = t.target(dev).await.map_err(action_err)?;
    let item = ReadItem {
        obj: ObjectId::new(ty, instance),
        prop: PropRef { id, index },
        est: 0,
    };
    let values = t.read_property(&tg, &item).await.map_err(|f| {
        if let Fail::Io(DriverError::Device(_)) = &f {
            t.forget(&tg);
        }
        fail_err(f)
    })?;
    let value = match values.as_slice() {
        [one] => to_value(one),
        many => Value::Array(many.iter().map(to_value).collect()),
    };
    let mut m = BTreeMap::from([("value".to_owned(), value)]);
    if id == codec::prop::UNITS {
        if let [AppValue::Enumerated(u)] = values.as_slice() {
            let (name, sym) = codec::unit(*u);
            m.insert("units".into(), Value::Str(name));
            m.insert("unit".into(), Value::Str(sym.into()));
        }
    }
    Ok(Value::Map(m))
}

/// `relinquish {object_type, instance, priority = 16}`: write NULL to
/// `present-value` at that priority → `{}` (the next poll shows the value
/// the object falls back to).
async fn relinquish(t: &mut Transport, dev: &Dev, args: Value) -> Result<Value, LinkError> {
    let a = Relinquish::decode(args)?;
    let (ty, instance) = (a.object_type.code(), a.instance);
    // within 1…16 by the declared bounds
    let priority = u8::try_from(a.priority)
        .map_err(|e| LinkError::invalid_parameter(format!("priority: {e}")))?;
    let tg = t.target(dev).await.map_err(action_err)?;
    let data = codec::write_property(
        ObjectId::new(ty, instance),
        PropRef {
            id: codec::prop::PRESENT_VALUE,
            index: None,
        },
        &AppValue::Null,
        Some(priority),
    );
    let r = t
        .confirmed(&tg.peer, codec::service::WRITE_PROPERTY, &data)
        .await
        .map_err(action_err)?;
    classify(codec::service::WRITE_PROPERTY, r).map_err(fail_err)?;
    info!(device = dev.instance, object = %ObjectId::new(ty, instance), priority, "relinquished");
    Ok(Value::Map(BTreeMap::new()))
}

// ---------------------------------------------------------------- driver

pub struct BacnetDriver;

impl Driver for BacnetDriver {
    const NAME: &'static str = "bacnet";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");
    type Conn = Conn;
    type Dev = Dev;
    type Point = Point;
    type Transport = Transport;
    type Plan = Plan;

    async fn open(conn: &Conn) -> Result<Transport, DriverError> {
        Transport::open(conn).await
    }

    /// ReadProperty of the device object's `system-status`: any reply means
    /// the device is alive.
    async fn ping(t: &mut Transport, dev: &Dev) -> Result<(), DriverError> {
        let tg = t.target(dev).await?;
        let item = ReadItem {
            obj: ObjectId::new(ObjectId::DEVICE, dev.instance),
            prop: PropRef {
                id: codec::prop::SYSTEM_STATUS,
                index: None,
            },
            est: 5,
        };
        match t.read_property(&tg, &item).await {
            Ok(_) | Err(Fail::NotSupported(_) | Fail::TooBig(_) | Fail::Refused(_)) => Ok(()),
            Err(Fail::Io(e)) => {
                if matches!(e, DriverError::Device(_)) {
                    t.forget(&tg);
                }
                Err(e)
            }
        }
    }

    fn plan(_dev: &Dev, points: &[(PointId, Point)]) -> Plan {
        let members: Vec<(PointId, Point)> = points.to_vec();
        let mut items: Vec<(usize, bool, ReadItem)> = Vec::new();
        for (m, (_, p)) in members.iter().enumerate() {
            items.push((
                m,
                false,
                ReadItem {
                    obj: p.object(),
                    prop: p.prop(),
                    est: p.kind().reply_octets(),
                },
            ));
            if p.reads_flags() {
                items.push((
                    m,
                    true,
                    ReadItem {
                        obj: p.object(),
                        prop: PropRef {
                            id: codec::prop::STATUS_FLAGS,
                            index: None,
                        },
                        est: Kind::StatusFlags.reply_octets(),
                    },
                ));
            }
        }
        // one spec per object; a read shared by points is sent once
        items.sort_by_key(|(m, flags, it)| (it.obj, it.prop, *m, *flags));
        let mut plan = Plan {
            slots: vec![(0, None); members.len()],
            members,
            items: Vec::new(),
        };
        for (m, flags, it) in items {
            let idx = match plan.items.last() {
                Some(last) if last.obj == it.obj && last.prop == it.prop => plan.items.len() - 1,
                _ => {
                    plan.items.push(it);
                    plan.items.len() - 1
                }
            };
            if flags {
                plan.slots[m].1 = Some(idx);
            } else {
                plan.slots[m].0 = idx;
            }
        }
        plan
    }

    async fn poll(
        t: &mut Transport,
        dev: &Dev,
        plan: &Plan,
    ) -> Vec<(PointId, Result<Value, DriverError>)> {
        let mut tg = match t.target(dev).await {
            Ok(tg) => tg,
            Err(e) => {
                return plan
                    .members
                    .iter()
                    .map(|(id, _)| (id.clone(), Err(e.clone())))
                    .collect()
            }
        };
        let res = t.read_many(&mut tg, &plan.items, None).await;
        plan.members
            .iter()
            .zip(&plan.slots)
            .map(|((id, p), (v, flags))| {
                (
                    id.clone(),
                    point_result(p, &res[*v], flags.map(|f| &res[f])),
                )
            })
            .collect()
    }

    async fn write(
        t: &mut Transport,
        dev: &Dev,
        _id: &str,
        p: &Point,
        v: &Value,
    ) -> Result<(), DriverError> {
        if !p.writable {
            return Err(point_err("point is not writable"));
        }
        let value = encode_point(p, v)?;
        let tg = t.target(dev).await?;
        let data = codec::write_property(p.object(), p.write_prop(), &value, Some(p.priority));
        let r = t
            .confirmed(&tg.peer, codec::service::WRITE_PROPERTY, &data)
            .await
            .inspect_err(|e| {
                if matches!(e, DriverError::Device(_)) {
                    t.forget(&tg);
                }
            })?;
        classify(codec::service::WRITE_PROPERTY, r)
            .map(|_| ())
            .map_err(|f| match f {
                Fail::Io(e) => e,
                f => point_err(format!("write: {}", f.into_driver_text())),
            })
    }

    fn point_meta(p: &Point) -> NodeMeta {
        let mut m = NodeMeta::leaf(p.kind().type_code());
        if !p.unit.is_empty() {
            m = m.unit(p.unit.clone());
        }
        m.writable(if p.writable {
            Writable::Write
        } else {
            Writable::Never
        })
    }

    fn poll_period(p: &Point) -> Duration {
        Duration::from_secs_f64(p.poll_s)
    }

    fn ping_period(dev: &Dev) -> Option<Duration> {
        (dev.ping_s > 0.0).then(|| Duration::from_secs_f64(dev.ping_s))
    }

    /// A ping or a write, each step with its retries: the BBMD renewal
    /// (inside the first request, one per op at most), the Who-Is binding
    /// and its `object-identifier` confirmation (or, for a fixed address,
    /// one max-APDU Who-Is window), then the request. Opening: the BBMD
    /// registration alone.
    fn io_timeout(conn: &Conn) -> Duration {
        conn.per_request() * 4 + conn.timeout() + Duration::from_secs(1)
    }

    /// As [`Driver::io_timeout`], with one request per read at worst
    /// (ReadProperty after RPM was refused); a poll stops at its first
    /// timeout.
    fn poll_timeout(conn: &Conn, plan: &Plan) -> Duration {
        let n = u32::try_from(plan.reads())
            .unwrap_or(u32::MAX)
            .saturating_add(3);
        conn.per_request().saturating_mul(n) + conn.timeout() + Duration::from_secs(1)
    }

    fn write_timeout(conn: &Conn, _p: &Point) -> Duration {
        Self::io_timeout(conn)
    }

    fn republish(dev: &Dev) -> Option<Duration> {
        (dev.republish_s > 0.0).then(|| Duration::from_secs_f64(dev.republish_s))
    }

    fn actions(level: Level, _kind: &str) -> Vec<(&'static str, ActionMeta)> {
        match level {
            Level::Connection => vec![(
                "who_is",
                WhoIs::action()
                    .level(Perm::Config)
                    .display("Who-Is")
                    .timeout_ms(WHO_IS_ACTION_MS)
                    .result(ActionResult::Type(TypeCode::Array)),
            )],
            Level::Device => vec![
                (
                    "list_objects",
                    // commissioning: it holds the connection's owner task
                    // for up to thousands of requests, so polling of every
                    // device on the port waits (config, as modbus
                    // scan_units); read_property is one request (read)
                    ListObjects::action()
                        .level(Perm::Config)
                        .display("List objects")
                        .timeout_ms(LIST_ACTION_MS)
                        .result(ActionResult::Type(TypeCode::Map)),
                ),
                (
                    "read_property",
                    ReadProperty::action()
                        .level(Perm::Read)
                        .display("Read property")
                        .timeout_ms(READ_ACTION_MS)
                        .result(ActionResult::Type(TypeCode::Map)),
                ),
                (
                    "relinquish",
                    // any object and priority (commissioning): config; a
                    // relinquish point gives write users their own priority
                    Relinquish::action()
                        .level(Perm::Config)
                        .display("Relinquish")
                        .timeout_ms(READ_ACTION_MS)
                        .result(ActionResult::Type(TypeCode::Map)),
                ),
            ],
        }
    }

    async fn invoke(
        t: &mut Transport,
        _conn: &Conn,
        target: Target<'_, Self>,
        action: &str,
        args: &Value,
    ) -> Result<Value, LinkError> {
        let args = args.clone();
        match (target, action) {
            (Target::Connection, "who_is") => who_is_action(t, args).await,
            (Target::Device { dev, .. }, "list_objects") => list_objects(t, dev, args).await,
            (Target::Device { dev, .. }, "read_property") => {
                read_property_action(t, dev, args).await
            }
            (Target::Device { dev, .. }, "relinquish") => relinquish(t, dev, args).await,
            _ => Err(LinkError::not_supported(format!("action {action}"))),
        }
    }

    const DIAGNOSTICS: bool = true;
    const DIAG_EXTRA: Counters = Counters::of::<Diag>();

    fn take_outcomes(t: &mut Transport) -> Outcomes {
        std::mem::take(&mut t.outcomes)
    }
}

impl Fail {
    fn into_driver_text(self) -> String {
        match self {
            Fail::NotSupported(m) | Fail::TooBig(m) | Fail::Refused(m) => m,
            Fail::Io(e) => e.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(ty: u16, inst: u32, prop: u32, est: usize) -> ReadItem {
        ReadItem {
            obj: ObjectId::new(ty, inst),
            prop: PropRef {
                id: prop,
                index: None,
            },
            est,
        }
    }

    fn point(kv: &[(&str, Value)]) -> wyrm_driver_api::LinkResult<Point> {
        let m: BTreeMap<String, Value> = kv
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect();
        Point::from_value(&Value::Map(m))
    }

    fn ai(extra: &[(&str, Value)]) -> Point {
        let mut kv = vec![
            ("object_type", Value::from("analog_input")),
            ("instance", Value::UInt(1)),
        ];
        kv.extend_from_slice(extra);
        point(&kv).unwrap()
    }

    #[test]
    fn chunks_fit_the_limit() {
        // 100 REAL present-values of 100 objects: 7 + 2 + 2 + 5 = 16 octets
        // each in the reply.
        let items: Vec<ReadItem> = (0..100).map(|i| item(0, i, 85, 5)).collect();
        let c = chunks(&items, 480, None);
        assert!(c.len() > 1);
        for r in &c {
            let specs = rpm_specs(&items[r.clone()]);
            assert!(codec::rpm_request_size(&specs) + 4 <= 480);
            assert!(3 + r.len() * 16 <= 480, "{r:?}");
        }
        assert_eq!(c.iter().map(|r| r.len()).sum::<usize>(), 100);
        assert_eq!(c[0].start, 0);
        // one object, many properties: the object costs once
        let one: Vec<ReadItem> = (0..10).map(|p| item(2, 1, 80 + p, 5)).collect();
        assert_eq!(chunks(&one, 1476, None), vec![0..10]);
        // a cap on properties per request
        assert_eq!(chunks(&one, 1476, Some(4)), vec![0..4, 4..8, 8..10]);
        // a single item larger than the limit still goes alone
        let big = vec![item(2, 1, 77, 2000), item(2, 1, 85, 5)];
        assert_eq!(chunks(&big, 480, None), vec![0..1, 1..2]);
        assert!(chunks(&[], 480, None).is_empty());
    }

    /// The framework's bounds cover the longest path of a ping or write
    /// and of a poll, every step with all its retries: the BBMD renewal
    /// (inside the first request), the Who-Is binding and its confirmation
    /// (or the max-APDU Who-Is of a fixed address), then the requests.
    #[test]
    fn io_bounds_cover_the_worst_path() {
        for retries in 0..=5u8 {
            for ms in [100u32, 3000, 60_000] {
                let conn = Conn {
                    apdu_timeout_ms: ms,
                    apdu_retries: retries,
                    ..Conn::from_value(&Value::Map(BTreeMap::new())).unwrap()
                };
                let (t, pr) = (conn.timeout(), conn.per_request());
                let bind = (pr + pr).max(t); // discover + confirm, or max-APDU Who-Is
                let one = pr + bind + pr;
                assert!(BacnetDriver::io_timeout(&conn) > one, "{retries} {ms}");
                assert!(BacnetDriver::write_timeout(&conn, &ai(&[])) > one);
                let points: Vec<(PointId, Point)> = (0..7)
                    .map(|i| (format!("p{i}"), ai(&[("instance", Value::UInt(i))])))
                    .collect();
                let dev = Dev::from_value(&Value::Map(BTreeMap::from([(
                    "instance".to_owned(),
                    Value::UInt(1),
                )])))
                .unwrap();
                let plan = BacnetDriver::plan(&dev, &points);
                let reads = u32::try_from(plan.reads()).unwrap();
                let poll = pr + bind + pr * reads;
                assert!(
                    BacnetDriver::poll_timeout(&conn, &plan) > poll,
                    "{retries} {ms}"
                );
            }
        }
    }

    /// The reply estimate holds when every result is an error `[5]{class,
    /// code}` (6 octets), and a binary present-value is an ENUMERATED (2).
    #[test]
    fn chunks_fit_error_results_too() {
        assert_eq!(Kind::BinaryPv.reply_octets(), 2);
        // binary present-values of 200 objects; any of them may be an error
        let items: Vec<ReadItem> = (0..200)
            .map(|i| item(3, i, 85, Kind::BinaryPv.reply_octets()))
            .collect();
        for limit in [128u16, 206, 480] {
            for r in chunks(&items, limit, None) {
                let worst: usize = items[r.clone()]
                    .iter()
                    .map(|it| 7 + ctx_len(it.prop.id) + 6)
                    .sum();
                assert!(3 + worst <= usize::from(limit), "{limit} {r:?}");
            }
        }
    }

    /// A float written to a dynamic point is a REAL with REAL's range; a
    /// DOUBLE takes no NaN or infinity. Nothing out of range is sent.
    #[test]
    fn writes_refuse_values_out_of_range() {
        let sched = point(&[
            ("object_type", "schedule".into()),
            ("instance", Value::UInt(1)),
            ("writable", Value::Bool(true)),
        ])
        .unwrap();
        assert_eq!(sched.kind(), Kind::Dynamic);
        assert_eq!(
            encode_point(&sched, &Value::Float(1.5)),
            Ok(AppValue::Real(1.5))
        );
        for bad in [1e300, -1e39, f64::NAN, f64::INFINITY] {
            assert!(encode_point(&sched, &Value::Float(bad)).is_err(), "{bad}");
        }
        let lav = point(&[
            ("object_type", "large_analog_value".into()),
            ("instance", Value::UInt(1)),
            ("writable", Value::Bool(true)),
        ])
        .unwrap();
        assert_eq!(lav.kind(), Kind::Double);
        assert_eq!(
            encode_point(&lav, &Value::Float(1e300)),
            Ok(AppValue::Double(1e300))
        );
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(encode_point(&lav, &Value::Float(bad)).is_err(), "{bad}");
        }
    }

    /// The value answered but its `status-flags` (in a later request) did
    /// not: the fault check could not run, so no `good` value.
    #[test]
    fn point_without_its_flags_is_not_good() {
        let p = ai(&[]);
        let v = Ok(vec![AppValue::Real(1.0)]);
        let ok_flags = Ok(vec![AppValue::BitString(vec![false; 4])]);
        let fault = Ok(vec![AppValue::BitString(vec![false, true, false, false])]);
        let timeout = Err(DriverError::Device("no reply".into()));
        let refused = Err(point_err("property: unknown-property"));
        assert_eq!(point_result(&p, &v, Some(&ok_flags)), Ok(Value::Float(1.0)));
        assert_eq!(point_result(&p, &v, None), Ok(Value::Float(1.0)));
        assert!(matches!(
            point_result(&p, &v, Some(&fault)),
            Err(DriverError::Point(_))
        ));
        assert!(matches!(
            point_result(&p, &v, Some(&timeout)),
            Err(DriverError::Device(_))
        ));
        // a device without status-flags still gives the value
        assert_eq!(point_result(&p, &v, Some(&refused)), Ok(Value::Float(1.0)));
        assert!(matches!(
            point_result(&p, &timeout, Some(&ok_flags)),
            Err(DriverError::Device(_))
        ));
    }

    #[test]
    fn point_kinds_and_values() {
        let p = ai(&[]);
        assert_eq!(p.kind(), Kind::Real);
        assert_eq!(
            decode_point(&p, &[AppValue::Real(21.5)]).unwrap(),
            Value::Float(21.5)
        );
        assert_eq!(
            decode_point(&p, &[AppValue::Real(0.1)]).unwrap(),
            Value::Float(0.1)
        );
        let s = ai(&[("scale", Value::Float(10.0)), ("offset", Value::Float(1.0))]);
        assert_eq!(
            decode_point(&s, &[AppValue::Real(2.5)]).unwrap(),
            Value::Float(26.0)
        );
        assert_eq!(
            encode_point(&s, &Value::Float(26.0)).unwrap(),
            AppValue::Real(2.5)
        );
        let bi = point(&[
            ("object_type", "binary_input".into()),
            ("instance", Value::UInt(1)),
        ])
        .unwrap();
        assert_eq!(bi.kind(), Kind::BinaryPv);
        assert_eq!(
            decode_point(&bi, &[AppValue::Enumerated(1)]).unwrap(),
            Value::Bool(true)
        );
        assert_eq!(
            encode_point(&bi, &Value::Bool(true)).unwrap(),
            AppValue::Enumerated(1)
        );
        let msv = point(&[
            ("object_type", "multi_state_value".into()),
            ("instance", Value::UInt(1)),
        ])
        .unwrap();
        assert_eq!(
            decode_point(&msv, &[AppValue::Unsigned(3)]).unwrap(),
            Value::UInt(3)
        );
        assert_eq!(
            encode_point(&msv, &Value::UInt(2)).unwrap(),
            AppValue::Unsigned(2)
        );
        assert!(encode_point(&msv, &Value::Int(-1)).is_err());
        let iv = point(&[
            ("object_type", "integer_value".into()),
            ("instance", Value::UInt(1)),
        ])
        .unwrap();
        assert_eq!(
            decode_point(&iv, &[AppValue::Signed(-5)]).unwrap(),
            Value::Int(-5)
        );
        let lav = point(&[
            ("object_type", "large_analog_value".into()),
            ("instance", Value::UInt(1)),
        ])
        .unwrap();
        assert_eq!(
            decode_point(&lav, &[AppValue::Double(1e300)]).unwrap(),
            Value::Float(1e300)
        );
        assert_eq!(
            encode_point(&lav, &Value::Float(1.5)).unwrap(),
            AppValue::Double(1.5)
        );
        // REAL range
        assert!(encode_point(&p, &Value::Float(1e300)).is_err());
        let flags = ai(&[("property", "status_flags".into())]);
        assert_eq!(flags.kind(), Kind::StatusFlags);
        let v = decode_point(
            &flags,
            &[AppValue::BitString(vec![false, true, false, true])],
        )
        .unwrap();
        let Value::Map(m) = v else { panic!() };
        assert_eq!(m["fault"], Value::Bool(true));
        assert_eq!(m["out_of_service"], Value::Bool(true));
        assert_eq!(m["in_alarm"], Value::Bool(false));
        let rel = ai(&[("property", "reliability".into())]);
        assert_eq!(
            decode_point(&rel, &[AppValue::Enumerated(7)]).unwrap(),
            Value::UInt(7)
        );
        let name = ai(&[("property", "object_name".into())]);
        assert_eq!(
            decode_point(&name, &[AppValue::CharString("AHU-1".into())]).unwrap(),
            Value::from("AHU-1")
        );
        let bits = ai(&[
            ("property", "other".into()),
            ("property_id", Value::UInt(999)),
            ("dtype", "bit_string".into()),
        ]);
        assert_eq!(
            decode_point(&bits, &[AppValue::BitString(vec![true, false])]).unwrap(),
            Value::Array(vec![Value::Bool(true), Value::Bool(false)])
        );
        let dynamic = ai(&[("property", "priority_array".into())]);
        assert_eq!(
            decode_point(&dynamic, &[AppValue::Null, AppValue::Real(1.0)]).unwrap(),
            Value::Array(vec![Value::Null, Value::Float(1.0)])
        );
        // mismatches and NULL are point errors, never a made-up value
        assert!(decode_point(&p, &[AppValue::CharString("x".into())]).is_err());
        assert!(decode_point(&p, &[AppValue::Null]).is_err());
        assert!(decode_point(&p, &[]).is_err());
        assert!(decode_point(&p, &[AppValue::Real(1.0), AppValue::Real(2.0)]).is_err());
        assert!(encode_point(&p, &Value::from("x")).is_err());
        // an explicit tag
        let u = ai(&[("dtype", "unsigned".into())]);
        assert_eq!(
            encode_point(&u, &Value::Float(4.4)).unwrap(),
            AppValue::Unsigned(4)
        );
        assert_eq!(
            flags_fault(&[AppValue::BitString(vec![false, true, false, false])]).as_deref(),
            Some("status-flags: fault")
        );
        assert_eq!(
            flags_fault(&[AppValue::BitString(vec![true, false, true, true])]),
            None
        );
    }

    #[test]
    fn point_params_bounds_and_rules() {
        for bad in [
            vec![("instance", Value::UInt(4_194_304))],
            vec![("priority", Value::UInt(0))],
            vec![("priority", Value::UInt(17))],
            vec![("scale", Value::Float(0.0))],
            vec![("property_id", Value::UInt(5))],
            vec![
                ("property", "status_flags".into()),
                ("writable", Value::Bool(true)),
            ],
            vec![
                ("property", "object_name".into()),
                ("scale", Value::Float(2.0)),
            ],
            vec![("array_index", Value::Int(-2))],
            vec![("poll_s", Value::Float(0.0))],
            vec![("object_type", "bogus".into())],
            // a relinquish point uses its priority, nothing else
            vec![
                ("property", "relinquish".into()),
                ("array_index", Value::UInt(3)),
            ],
            vec![("property", "relinquish".into()), ("dtype", "real".into())],
        ] {
            let mut kv = vec![
                ("object_type", Value::from("analog_input")),
                ("instance", Value::UInt(1)),
            ];
            for (k, v) in &bad {
                kv.retain(|(n, _)| n != k);
                kv.push((k, v.clone()));
            }
            assert!(point(&kv).is_err(), "{bad:?}");
        }
        let p = ai(&[
            ("array_index", Value::UInt(3)),
            ("writable", Value::Bool(true)),
        ]);
        assert_eq!(
            p.prop(),
            PropRef {
                id: 85,
                index: Some(3)
            }
        );
        assert_eq!(p.priority, 16);
        assert_eq!(Point::from_value(&p.to_value()).unwrap(), p);
        let other = ai(&[
            ("property", "other".into()),
            ("property_id", Value::UInt(4000)),
        ]);
        assert_eq!(other.prop().id, 4000);
        assert_eq!(other.kind(), Kind::Dynamic);
        let meta = BacnetDriver::point_meta(&ai(&[("unit", "°C".into())]));
        assert_eq!(meta.ty, Some(TypeCode::Number));
    }

    /// Security: a MAC param is user input; anything but ASCII hex is an
    /// error, never a panic (a multi-byte character used to split a char
    /// boundary) and never a sign (`from_str_radix` takes `+`).
    #[test]
    fn mac_param_takes_ascii_hex_only() {
        assert_eq!(parse_mac("0A"), Ok(vec![0x0A]));
        assert_eq!(parse_mac("0a:1B-2c 3D"), Ok(vec![0x0A, 0x1B, 0x2C, 0x3D]));
        assert_eq!(parse_mac("0102030405060A").map(|m| m.len()), Ok(7));
        for bad in [
            "é0",
            "0é",
            "aé",
            "€",
            "ab€c",
            "😀😀",
            "+1",
            "+A",
            "0+",
            "-1-",
            "",
            "0",
            "0G",
            "0102030405060A0B",
        ] {
            assert!(parse_mac(bad).is_err(), "{bad:?}");
        }
        // through the device params too
        let m = BTreeMap::from([
            ("instance".to_owned(), Value::UInt(7)),
            ("address".to_owned(), Value::from("10.0.0.1")),
            ("network".to_owned(), Value::UInt(5)),
            ("mac".to_owned(), Value::from("aé")),
        ]);
        assert!(Dev::from_value(&Value::Map(m)).is_err());
    }

    #[test]
    fn device_params() {
        let d = |kv: &[(&str, Value)]| {
            let mut m: BTreeMap<String, Value> = kv
                .iter()
                .map(|(k, v)| ((*k).to_owned(), v.clone()))
                .collect();
            m.entry("instance".into()).or_insert(Value::UInt(7));
            Dev::from_value(&Value::Map(m))
        };
        let ok = d(&[]).unwrap();
        assert!(ok.use_rpm && ok.address.is_empty() && ok.max_apdu == 0);
        assert_eq!(ok.static_peer().unwrap(), None);
        let s = d(&[("address", "10.0.0.5".into())]).unwrap();
        assert_eq!(
            s.static_peer().unwrap().unwrap().addr,
            "10.0.0.5:47808".parse().unwrap()
        );
        let r = d(&[
            ("address", "10.0.0.1:47809".into()),
            ("network", Value::UInt(5)),
            ("mac", "0A".into()),
        ])
        .unwrap();
        assert_eq!(
            r.static_peer().unwrap().unwrap().net,
            Some(NetAddr {
                net: 5,
                mac: vec![0x0A]
            })
        );
        for bad in [
            vec![("instance", Value::UInt(4_194_303))],
            vec![("address", "plc.local".into())],
            vec![("network", Value::UInt(5))],
            vec![("address", "10.0.0.1".into()), ("network", Value::UInt(5))],
            vec![("mac", "0A".into())],
            vec![
                ("address", "10.0.0.1".into()),
                ("network", Value::UInt(5)),
                ("mac", "zz".into()),
            ],
            vec![("max_apdu", Value::UInt(20))],
            vec![("max_apdu", Value::UInt(2000))],
        ] {
            assert!(d(&bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn plan_shares_objects_and_reads() {
        let pv = ai(&[]);
        let flags = ai(&[("property", "status_flags".into())]);
        let other = point(&[
            ("object_type", "analog_value".into()),
            ("instance", Value::UInt(1)),
            ("check_status", Value::Bool(false)),
        ])
        .unwrap();
        let dev = Dev::from_value(&Value::Map(BTreeMap::from([(
            "instance".to_owned(),
            Value::UInt(1),
        )])))
        .unwrap();
        let plan = BacnetDriver::plan(
            &dev,
            &[
                ("pv".into(), pv),
                ("flags".into(), flags),
                ("av".into(), other),
            ],
        );
        // ai:1 present-value, ai:1 status-flags (shared by pv and flags),
        // av:1 present-value
        assert_eq!(plan.reads(), 3);
        assert_eq!(plan.slots[0].1, Some(plan.slots[1].0));
        assert_eq!(rpm_specs(&plan.items).len(), 2);
    }

    #[test]
    fn replies_classified() {
        use codec::service::{READ_PROPERTY, READ_PROPERTY_MULTIPLE};
        assert!(matches!(
            classify(READ_PROPERTY_MULTIPLE, Reply::Reject(9)),
            Err(Fail::NotSupported(_))
        ));
        assert!(matches!(
            classify(READ_PROPERTY_MULTIPLE, Reply::Error(5, 29)),
            Err(Fail::NotSupported(_))
        ));
        assert!(matches!(
            classify(READ_PROPERTY, Reply::Error(5, 29)),
            Err(Fail::Refused(_))
        ));
        assert!(matches!(
            classify(READ_PROPERTY, Reply::Abort(4)),
            Err(Fail::TooBig(_))
        ));
        assert_eq!(
            classify(READ_PROPERTY, Reply::Error(1, 31)),
            Err(Fail::Refused("object: unknown-object".into()))
        );
        assert_eq!(
            classify(READ_PROPERTY, Reply::Reject(4)),
            Err(Fail::Refused("reject: invalid-tag".into()))
        );
    }

    fn test_conn(port: u16, peer: SocketAddr) -> Conn {
        Conn {
            bind_host: "127.0.0.1".into(),
            bind_port: port,
            broadcast: peer.to_string(),
            bbmd: String::new(),
            bbmd_ttl_s: 300,
            apdu_timeout_ms: 100,
            apdu_retries: 0,
            max_apdu: 1476,
        }
    }

    /// The invoke id and service of a confirmed request in `frame`.
    fn request_of(frame: &[u8]) -> (u8, u8) {
        let Ok(Bvlc::Npdu { npdu, .. }) = codec::parse_bvlc(frame) else {
            panic!("not an NPDU")
        };
        let n = codec::parse_npdu(npdu).unwrap();
        match codec::parse_apdu(n.apdu).unwrap() {
            Apdu::ConfirmedRequest {
                invoke_id, service, ..
            } => (invoke_id, service),
            other => panic!("{other:?}"),
        }
    }

    fn reply_frame(apdu: &[u8]) -> Vec<u8> {
        let mut n = Vec::new();
        codec::npdu_header(&mut n, None, false);
        n.extend_from_slice(apdu);
        codec::bvlc_wrap(codec::bvlc::ORIGINAL_UNICAST, &n).unwrap()
    }

    fn dev_read() -> Vec<u8> {
        codec::read_property(
            ObjectId::new(ObjectId::DEVICE, 1),
            PropRef {
                id: codec::prop::SYSTEM_STATUS,
                index: None,
            },
        )
    }

    /// A reopened port (same local port) does not start its invoke ids
    /// again: a late reply to the old socket's request is never taken for
    /// the new socket's request.
    #[tokio::test]
    async fn invoke_ids_go_on_after_a_reopen() {
        let raw = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let SocketAddr::V4(raw_addr) = raw.local_addr().unwrap() else {
            panic!()
        };
        let port = std::net::UdpSocket::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let conn = test_conn(port, raw_addr.into());
        let peer = Peer {
            addr: raw_addr,
            net: None,
        };
        let mut ids = Vec::new();
        let mut buf = vec![0u8; 2048];
        for _ in 0..2 {
            let mut t = Transport::open(&conn).await.unwrap();
            let r = t
                .confirmed(&peer, codec::service::READ_PROPERTY, &dev_read())
                .await;
            assert!(matches!(r, Err(DriverError::Device(_))), "{r:?}");
            let (n, _) = raw.recv_from(&mut buf).await.unwrap();
            ids.push(request_of(&buf[..n]).0);
            drop(t);
        }
        assert_ne!(ids[0], ids[1], "{ids:?}");
    }

    /// The table is empty after a restart, so the first id to a peer is not a fixed one.
    #[test]
    fn the_first_invoke_id_is_a_random_one() {
        let id = |host: u8| {
            let addr = SocketAddrV4::new(Ipv4Addr::new(192, 0, 2, host), codec::DEFAULT_PORT);
            let peer = Peer { addr, net: None };
            let first = next_invoke_id(&peer).unwrap();
            assert_eq!(next_invoke_id(&peer).unwrap(), first.wrapping_add(1));
            first
        };
        let ids: std::collections::BTreeSet<u8> = (0..32).map(id).collect();
        assert!(ids.len() > 8, "{ids:?}");
    }

    /// What a person enters here is the grant of the component (ADR 0086).
    #[test]
    fn the_addresses_of_a_connection_are_marked() {
        use wyrm_driver_api::params::{Reach, ReachPort};
        let marks: Vec<(&str, Reach)> = Conn::schema()
            .iter()
            .filter_map(|s| Some((s.name, s.reach?)))
            .collect();
        let udp = Reach::Udp(ReachPort::Default(codec::DEFAULT_PORT));
        assert_eq!(marks, [("broadcast", udp), ("bbmd", udp)]);
    }

    #[tokio::test]
    async fn the_socket_of_a_port_sends_broadcasts() {
        let at = SocketAddr::from(([127, 0, 0, 1], 0));
        assert!(bind_port(at).await.unwrap().broadcast().unwrap());
    }

    /// A datagram that is there does not go before the end of the wait: on a busy segment there
    /// is always one, and the loops that drop what they do not wait for would never end.
    #[tokio::test]
    async fn a_waiting_datagram_does_not_move_the_deadline() {
        let raw = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let conn = test_conn(0, raw.local_addr().unwrap());
        let mut t = Transport::open(&conn).await.unwrap();
        let me = t.sock.local_addr().unwrap();
        for _ in 0..2 {
            raw.send_to(b"stray", me).await.unwrap();
        }
        t.sock.readable().await.unwrap();
        let later = Instant::now() + Duration::from_secs(5);
        assert!(t.recv_until(later).await.unwrap().is_some());
        assert!(t.recv_until(Instant::now()).await.unwrap().is_none());
    }

    /// A flood of I-Ams (any instance can be forged) is bounded: answers
    /// past the cap are not kept, and the cut is reported.
    #[tokio::test]
    async fn who_is_answers_are_bounded() {
        let raw = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let conn = test_conn(0, raw.local_addr().unwrap());
        let mut t = Transport::open(&conn).await.unwrap();
        let me = t.sock.local_addr().unwrap();
        for i in 0..20 {
            let mut n = Vec::new();
            codec::npdu_header(&mut n, None, false);
            n.extend(codec::i_am(&IAm {
                device: ObjectId::new(ObjectId::DEVICE, i),
                max_apdu: 1476,
                segmentation: 3,
                vendor_id: 7,
            }));
            let f = codec::bvlc_wrap(codec::bvlc::ORIGINAL_UNICAST, &n).unwrap();
            raw.send_to(&f, me).await.unwrap();
        }
        let deadline = Instant::now() + Duration::from_millis(300);
        let (found, cut) = t.collect_i_am(None, deadline, None, 5).await.unwrap();
        assert_eq!(found.values().map(Vec::len).sum::<usize>(), 5);
        assert!(cut);
    }

    /// A reply with the request's invoke id but another service is not
    /// the reply (it is dropped and counted late).
    #[tokio::test]
    async fn a_reply_of_another_service_is_not_taken() {
        let raw = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let SocketAddr::V4(raw_addr) = raw.local_addr().unwrap() else {
            panic!()
        };
        let conn = test_conn(0, raw_addr.into());
        let peer = Peer {
            addr: raw_addr,
            net: None,
        };
        let mut t = Transport::open(&conn).await.unwrap();
        let answer = tokio::spawn(async move {
            let mut buf = vec![0u8; 2048];
            let (n, from) = raw.recv_from(&mut buf).await.unwrap();
            let (id, service) = request_of(&buf[..n]);
            assert_eq!(service, codec::service::READ_PROPERTY);
            // a SimpleACK of a WriteProperty with this id
            let f = reply_frame(&codec::simple_ack(id, codec::service::WRITE_PROPERTY));
            raw.send_to(&f, from).await.unwrap();
            // an Error of a WriteProperty with this id
            let f = reply_frame(&codec::error_pdu(id, codec::service::WRITE_PROPERTY, 2, 40));
            raw.send_to(&f, from).await.unwrap();
        });
        let r = t
            .confirmed(&peer, codec::service::READ_PROPERTY, &dev_read())
            .await;
        answer.await.unwrap();
        assert!(matches!(r, Err(DriverError::Device(_))), "{r:?}");
        let late = BacnetDriver::take_outcomes(&mut t)
            .into_iter()
            .find(|o| o.counts(Diag::Late));
        assert!(matches!(late, Some(Outcome::Count(_, 2))), "{late:?}");
    }

    #[test]
    fn incoming_frames() {
        let from: SocketAddr = "10.0.0.9:47808".parse().unwrap();
        // a routed SimpleACK
        let mut n = Vec::new();
        codec::npdu_header_from(
            &mut n,
            &NetAddr {
                net: 5,
                mac: vec![7],
            },
        );
        n.extend(codec::simple_ack(3, 15));
        let f = codec::bvlc_wrap(codec::bvlc::ORIGINAL_UNICAST, &n).unwrap();
        let Incoming::Reply {
            peer,
            invoke_id: 3,
            service: Some(15),
            reply: Reply::Simple,
        } = incoming(&f, from, None)
        else {
            panic!()
        };
        assert_eq!(
            peer.net,
            Some(NetAddr {
                net: 5,
                mac: vec![7]
            })
        );
        // a forwarded I-Am: the original source counts, but only from the
        // configured BBMD (security: anyone else could name any origin)
        let mut n = Vec::new();
        codec::npdu_header(&mut n, None, false);
        n.extend(codec::i_am(&IAm {
            device: ObjectId::new(8, 42),
            max_apdu: 1476,
            segmentation: 3,
            vendor_id: 7,
        }));
        let origin: SocketAddrV4 = "10.0.1.20:47808".parse().unwrap();
        let f = codec::bvlc_forwarded(origin, &n).unwrap();
        let SocketAddr::V4(bbmd) = from else { panic!() };
        let Incoming::IAm(h) = incoming(&f, from, Some(bbmd)) else {
            panic!()
        };
        assert_eq!(h.peer.addr, origin);
        assert_eq!(h.iam.device.instance, 42);
        assert!(matches!(incoming(&f, from, None), Incoming::Other));
        let other_bbmd: SocketAddrV4 = "10.0.0.1:47808".parse().unwrap();
        assert!(matches!(
            incoming(&f, from, Some(other_bbmd)),
            Incoming::Other
        ));
        // junk
        assert!(matches!(incoming(&[1, 2, 3], from, None), Incoming::Other));
        assert!(matches!(
            incoming(&codec::bvlc_result(0x30), from, None),
            Incoming::BvlcResult { code: 0x30, .. }
        ));
    }
}
