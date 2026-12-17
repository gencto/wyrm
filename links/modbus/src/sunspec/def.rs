//! The shape of a SunSpec model definition, as `tool/sunspec/gen.py`
//! writes them into [`super::models`].

/// A SunSpec point type (`type` of a point in the model JSON).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Int16,
    Uint16,
    Acc16,
    Enum16,
    Bitfield16,
    Sunssf,
    Count,
    Pad,
    Int32,
    Uint32,
    Acc32,
    Enum32,
    Bitfield32,
    Ipaddr,
    Int64,
    Uint64,
    Acc64,
    Float32,
    Float64,
    String,
    Ipv6addr,
    Eui48,
}

/// The scale factor of a point: none, another point's value (a `sunssf`
/// in the same group or the model's top), or a fixed power of ten.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sf {
    None,
    Point(&'static str),
    Fixed(i8),
}

/// How often a group repeats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    /// A fixed number of times (1 = a plain group).
    Fixed(u16),
    /// As often as the model's length leaves room for.
    Fill,
    /// The value of a point at the model's top.
    Point(&'static str),
}

#[derive(Debug)]
pub struct Pt {
    /// The SunSpec name (`PhVphA`).
    pub name: &'static str,
    /// The name in the tree (`ph_vph_a`).
    pub id: &'static str,
    pub label: &'static str,
    pub kind: Kind,
    /// Registers.
    pub size: u16,
    pub sf: Sf,
    pub units: &'static str,
    /// `access: RW`.
    pub rw: bool,
}

#[derive(Debug)]
pub struct Group {
    pub name: &'static str,
    pub id: &'static str,
    pub count: Count,
    /// It has groups inside (curves, schedules): not laid out.
    pub nested: bool,
    pub points: &'static [Pt],
}

#[derive(Debug)]
pub struct Model {
    pub id: u16,
    pub name: &'static str,
    /// Prefix of its point ids in the tree (`inverter`).
    pub prefix: &'static str,
    pub label: &'static str,
    /// The top group's points, `ID` and `L` first.
    pub points: &'static [Pt],
    pub groups: &'static [Group],
}

impl Pt {
    /// Registers a group of these points takes.
    pub fn total(points: &[Pt]) -> u32 {
        points.iter().map(|p| u32::from(p.size)).sum()
    }
}
