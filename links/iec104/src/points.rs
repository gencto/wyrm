//! Point types of the link and the process values of the image.

use crate::asdu::{Double, Element, Quality, TypeId};
use wyrm_core::{TypeCode, Value};
use wyrm_link_sdk::ParamEnum;

/// The families of process values: every monitor ASDU type of a family
/// updates the same point (a station may send M_ME_NC_1 at an
/// interrogation and M_ME_TF_1 spontaneously).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Family {
    Single,
    Double,
    Step,
    Bits,
    Normalized,
    Scaled,
    Float,
    Total,
}

impl Family {
    pub const ALL: [Family; 8] = [
        Family::Single,
        Family::Double,
        Family::Step,
        Family::Bits,
        Family::Normalized,
        Family::Scaled,
        Family::Float,
        Family::Total,
    ];

    /// The point id prefix of a book row (`sp_1001`).
    pub fn prefix(self) -> &'static str {
        match self {
            Family::Single => "sp",
            Family::Double => "dp",
            Family::Step => "st",
            Family::Bits => "bo",
            Family::Normalized => "nva",
            Family::Scaled => "sva",
            Family::Float => "flt",
            Family::Total => "it",
        }
    }

    /// The point type that reads it.
    pub fn point_type(self) -> PointType {
        match self {
            Family::Single => PointType::Single,
            Family::Double => PointType::Double,
            Family::Step => PointType::Step,
            Family::Bits => PointType::Bitstring,
            Family::Normalized => PointType::Normalized,
            Family::Scaled => PointType::Scaled,
            Family::Float => PointType::Float,
            Family::Total => PointType::IntegratedTotal,
        }
    }
}

/// A raw process value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Raw {
    Bool(bool),
    Double(Double),
    Int(i64),
    Bits(u32),
    /// A normalized value, −1 … 1 − 2^−15.
    Normalized(f64),
    Float(f64),
}

impl Raw {
    /// As a number for `× scale + offset`.
    pub fn number(self) -> f64 {
        match self {
            Raw::Bool(b) => f64::from(u8::from(b)),
            Raw::Double(d) => f64::from(d.bits()),
            Raw::Int(i) => i as f64,
            Raw::Bits(b) => f64::from(b),
            Raw::Normalized(f) | Raw::Float(f) => f,
        }
    }

    /// As a book shows it, before `scale` and `offset`.
    pub fn value(self) -> Value {
        match self {
            Raw::Bool(b) => Value::Bool(b),
            Raw::Double(d) => Value::Str(d.name().to_owned()),
            Raw::Int(i) => Value::Int(i),
            Raw::Bits(b) => Value::UInt(u64::from(b)),
            Raw::Normalized(f) | Raw::Float(f) => Value::Float(f),
        }
    }
}

/// One value of the image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub family: Family,
    pub raw: Raw,
    pub q: Quality,
    /// The ASDU type it came in.
    pub ty: TypeId,
}

impl Sample {
    /// The process value of a monitor element; `None` for any other.
    pub fn of(ty: TypeId, e: &Element) -> Option<Sample> {
        let (family, raw, q) = match *e {
            Element::Single { on, q } => (Family::Single, Raw::Bool(on), q),
            Element::Double { state, q } => (Family::Double, Raw::Double(state), q),
            Element::Step { value, q, .. } => (Family::Step, Raw::Int(i64::from(value)), q),
            Element::Bits { bits, q } => (Family::Bits, Raw::Bits(bits), q),
            Element::Normalized { raw, q } => (
                Family::Normalized,
                Raw::Normalized(f64::from(raw) / 32768.0),
                q,
            ),
            Element::Scaled { raw, q } => (Family::Scaled, Raw::Int(i64::from(raw)), q),
            Element::Float { value, q } => (Family::Float, Raw::Float(f64::from(value)), q),
            Element::Total { count, q, .. } => (Family::Total, Raw::Int(i64::from(count)), q),
            _ => return None,
        };
        Some(Sample { family, raw, q, ty })
    }
}

/// The type of a point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum PointType {
    Single,
    Double,
    Step,
    Bitstring,
    Normalized,
    Scaled,
    Float,
    IntegratedTotal,
    SingleCommand,
    DoubleCommand,
    RegulatingStep,
    SetpointNormalized,
    SetpointScaled,
    SetpointFloat,
    BitstringCommand,
}

impl PointType {
    /// The family a monitor point reads; `None` for a command.
    pub fn family(self) -> Option<Family> {
        Some(match self {
            PointType::Single => Family::Single,
            PointType::Double => Family::Double,
            PointType::Step => Family::Step,
            PointType::Bitstring => Family::Bits,
            PointType::Normalized => Family::Normalized,
            PointType::Scaled => Family::Scaled,
            PointType::Float => Family::Float,
            PointType::IntegratedTotal => Family::Total,
            _ => return None,
        })
    }

    /// The families whose value of `feedback_ioa` a command point shows,
    /// in the order looked up.
    pub fn feedback(self) -> &'static [Family] {
        match self {
            PointType::SingleCommand => &[Family::Single],
            PointType::DoubleCommand => &[Family::Double],
            PointType::RegulatingStep => &[Family::Step],
            PointType::SetpointNormalized
            | PointType::SetpointScaled
            | PointType::SetpointFloat => &[Family::Float, Family::Scaled, Family::Normalized],
            PointType::BitstringCommand => &[Family::Bits],
            _ => &[],
        }
    }

    /// The command ASDU type (without a time tag).
    pub fn command(self) -> Option<TypeId> {
        Some(match self {
            PointType::SingleCommand => TypeId::CScNa1,
            PointType::DoubleCommand => TypeId::CDcNa1,
            PointType::RegulatingStep => TypeId::CRcNa1,
            PointType::SetpointNormalized => TypeId::CSeNa1,
            PointType::SetpointScaled => TypeId::CSeNb1,
            PointType::SetpointFloat => TypeId::CSeNc1,
            PointType::BitstringCommand => TypeId::CBoNa1,
            _ => return None,
        })
    }

    /// The type of the point's value in the tree.
    pub fn type_code(self) -> TypeCode {
        match self {
            PointType::Single
            | PointType::SingleCommand
            | PointType::DoubleCommand
            | PointType::RegulatingStep => TypeCode::Bool,
            PointType::Double => TypeCode::Enum,
            _ => TypeCode::Number,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_family_has_its_point_type() {
        for f in Family::ALL {
            assert_eq!(f.point_type().family(), Some(f));
        }
        assert_eq!(PointType::SetpointFloat.family(), None);
        assert_eq!(PointType::Float.command(), None);
        assert_eq!(PointType::SetpointFloat.command(), Some(TypeId::CSeNc1));
    }

    #[test]
    fn samples() {
        let s = Sample::of(
            TypeId::MMeNa1,
            &Element::Normalized {
                raw: -16384,
                q: Quality::GOOD,
            },
        )
        .unwrap();
        assert_eq!(s.raw, Raw::Normalized(-0.5));
        assert_eq!(s.family, Family::Normalized);
        assert!(Sample::of(TypeId::CIcNa1, &Element::Interrogation { qoi: 20 }).is_none());
    }
}
