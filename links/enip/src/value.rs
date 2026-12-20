//! Values: the data types a point names, and the conversion between a
//! tag's bytes (little endian, as CIP carries them) and a WYRM value.
//! Pure: no I/O.

use crate::cip::{CipType, TagType};
use wyrm_core::{TypeCode, Value};
use wyrm_link_sdk::driver::ParamEnum as _;
use wyrm_link_sdk::ParamEnum;

/// A point's data type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum DType {
    /// The type the controller answers with (tags only).
    Auto,
    Bool,
    Sint,
    Int,
    Dint,
    Lint,
    Usint,
    Uint,
    Udint,
    Ulint,
    Real,
    Lreal,
    /// A Logix STRING-like structure: `LEN` DINT + `DATA` SINT[n].
    String,
    /// CIP SHORT_STRING: a length byte and the characters.
    ShortString,
    /// A whole structure (UDT or built-in) as a map of its members, by
    /// its template.
    Struct,
}

impl DType {
    /// The elementary type it reads, when it is one.
    pub fn cip(self) -> Option<CipType> {
        Some(match self {
            DType::Bool => CipType::Bool,
            DType::Sint => CipType::Sint,
            DType::Int => CipType::Int,
            DType::Dint => CipType::Dint,
            DType::Lint => CipType::Lint,
            DType::Usint => CipType::Usint,
            DType::Uint => CipType::Uint,
            DType::Udint => CipType::Udint,
            DType::Ulint => CipType::Ulint,
            DType::Real => CipType::Real,
            DType::Lreal => CipType::Lreal,
            DType::ShortString => CipType::ShortString,
            DType::Auto | DType::String | DType::Struct => return None,
        })
    }

    /// The data type of an elementary type.
    pub fn of(t: CipType) -> DType {
        match t {
            CipType::Bool => DType::Bool,
            CipType::Sint => DType::Sint,
            CipType::Int => DType::Int,
            CipType::Dint => DType::Dint,
            CipType::Lint => DType::Lint,
            CipType::Usint | CipType::Byte => DType::Usint,
            CipType::Uint | CipType::Word => DType::Uint,
            CipType::Udint | CipType::Dword => DType::Udint,
            CipType::Ulint | CipType::Lword => DType::Ulint,
            CipType::Real => DType::Real,
            CipType::Lreal => DType::Lreal,
            CipType::ShortString => DType::ShortString,
        }
    }

    pub fn is_number(self) -> bool {
        !matches!(
            self,
            DType::Bool | DType::String | DType::ShortString | DType::Struct
        )
    }
}

/// The Logix STRING structure's handle.
pub const STRING_HANDLE: u16 = 0x0FCE;
/// The bytes a STRING's `LEN` takes.
pub const STRING_LEN: usize = 4;

/// Scaling of a number.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Conv {
    pub scale: f64,
    pub offset: f64,
}

impl Conv {
    pub const RAW: Conv = Conv {
        scale: 1.0,
        offset: 0.0,
    };

    fn is_raw(&self) -> bool {
        self.scale == 1.0 && self.offset == 0.0
    }
}

/// A value that does not convert.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ConvError {
    #[error("{got} bytes for {count} value(s) of {ty}")]
    Short {
        got: usize,
        count: usize,
        ty: &'static str,
    },
    #[error("the tag is {got}; the data type says {want}")]
    Mismatch { got: String, want: &'static str },
    #[error("expected {0}")]
    Expected(&'static str),
    #[error("{0} is out of range for {1}")]
    Range(String, &'static str),
    #[error("{0}")]
    Other(String),
}

fn le<const N: usize>(b: &[u8]) -> Option<[u8; N]> {
    b.get(..N)?.try_into().ok()
}

/// One elementary value at the start of `b`.
fn atomic(t: CipType, b: &[u8]) -> Option<Value> {
    Some(match t {
        CipType::Bool => Value::Bool(*b.first()? != 0),
        CipType::Sint => Value::Int(i8::from_le_bytes(le(b)?).into()),
        CipType::Int => Value::Int(i16::from_le_bytes(le(b)?).into()),
        CipType::Dint => Value::Int(i32::from_le_bytes(le(b)?).into()),
        CipType::Lint => Value::Int(i64::from_le_bytes(le(b)?)),
        CipType::Usint | CipType::Byte => Value::UInt((*b.first()?).into()),
        CipType::Uint | CipType::Word => Value::UInt(u16::from_le_bytes(le(b)?).into()),
        CipType::Udint | CipType::Dword => Value::UInt(u32::from_le_bytes(le(b)?).into()),
        CipType::Ulint | CipType::Lword => Value::UInt(u64::from_le_bytes(le(b)?)),
        CipType::Real => Value::Float(f32::from_le_bytes(le(b)?).into()),
        CipType::Lreal => Value::Float(f64::from_le_bytes(le(b)?)),
        CipType::ShortString => {
            let n = usize::from(*b.first()?);
            Value::Str(b.get(1..1 + n)?.iter().copied().map(char::from).collect())
        }
    })
}

/// The integer of an elementary value, for a bit.
fn as_bits(t: CipType, b: &[u8]) -> Option<u64> {
    Some(match t {
        CipType::Bool | CipType::Sint | CipType::Usint | CipType::Byte => (*b.first()?).into(),
        CipType::Int | CipType::Uint | CipType::Word => u16::from_le_bytes(le(b)?).into(),
        CipType::Dint | CipType::Udint | CipType::Dword => u32::from_le_bytes(le(b)?).into(),
        CipType::Lint | CipType::Ulint | CipType::Lword => u64::from_le_bytes(le(b)?),
        CipType::Real | CipType::Lreal | CipType::ShortString => return None,
    })
}

/// The bits of `t` a point may name: those of the integer, or (`element`)
/// of the DWORD a BOOL array's element is in. An element of an array of
/// another type is no bit of it.
pub fn check_bit(t: CipType, bit: u8, element: bool) -> Result<(), ConvError> {
    if element && t != CipType::Dword {
        return Err(ConvError::Mismatch {
            got: format!("an array of {}", t.name().to_uppercase()),
            want: "bool (an element of a BOOL array)",
        });
    }
    let bits = match t {
        CipType::Bool => 1,
        CipType::Real | CipType::Lreal | CipType::ShortString => 0,
        t => t.size().unwrap_or(0) * 8,
    };
    if bits == 0 {
        return Err(ConvError::Mismatch {
            got: t.name().to_uppercase(),
            want: "an integer (for a bit)",
        });
    }
    if usize::from(bit) >= bits {
        return Err(ConvError::Other(format!(
            "bit {bit}: the tag is {} of {bits} bit(s)",
            t.name().to_uppercase()
        )));
    }
    Ok(())
}

fn scaled(v: Value, c: &Conv) -> Value {
    if c.is_raw() {
        return v;
    }
    match v.as_f64() {
        Some(f) if !matches!(v, Value::Bool(_)) => Value::Float(f * c.scale + c.offset),
        _ => v,
    }
}

/// The text of a STRING structure's bytes (`LEN` then the characters).
pub fn string_of(b: &[u8]) -> Result<String, ConvError> {
    let len = le::<4>(b).map(i32::from_le_bytes).ok_or(ConvError::Short {
        got: b.len(),
        count: 1,
        ty: "string",
    })?;
    let chars = b.get(STRING_LEN..).unwrap_or_default();
    let n = usize::try_from(len)
        .ok()
        .filter(|&n| n <= chars.len())
        .ok_or_else(|| {
            ConvError::Other(format!(
                "LEN {len} is beyond the {} characters of DATA: not a STRING",
                chars.len()
            ))
        })?;
    Ok(chars
        .get(..n)
        .unwrap_or_default()
        .iter()
        .copied()
        .map(char::from)
        .collect())
}

/// What a point reads: its type, count and bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    pub dtype: DType,
    pub count: u16,
    /// A bit of an integer (or of a BOOL array's DWORD).
    pub bit: Option<u8>,
    /// An element of an array was read (a DWORD answer then means a BOOL
    /// array).
    pub element: bool,
}

/// The value of a tag's reply.
pub fn decode(ty: TagType, b: &[u8], s: &Shape, c: &Conv) -> Result<Value, ConvError> {
    if let Some(bit) = s.bit {
        let TagType::Atomic(t) = ty else {
            return Err(ConvError::Expected("an integer for a bit"));
        };
        check_bit(t, bit, s.element)?;
        let raw = as_bits(t, b).ok_or(ConvError::Mismatch {
            got: t.name().to_uppercase(),
            want: "an integer (for a bit)",
        })?;
        return Ok(Value::Bool(raw >> bit & 1 == 1));
    }
    match ty {
        TagType::Struct(h) => {
            if s.dtype == DType::String || (s.dtype == DType::Auto && h == STRING_HANDLE) {
                if s.count != 1 {
                    return Err(ConvError::Other("a STRING point reads one string".into()));
                }
                return string_of(b).map(Value::Str);
            }
            Err(ConvError::Other(format!(
                "the tag is a structure (handle 0x{h:04X}): set the data type to struct for the \
                 whole structure, string for a STRING-like one, or read its members (Tag.Member)"
            )))
        }
        TagType::Atomic(t) => {
            if t == CipType::Dword && s.element && s.dtype == DType::Auto {
                return Err(ConvError::Other(
                    "the tag is a BOOL array: set the data type to bool to read one element".into(),
                ));
            }
            if let Some(want) = s.dtype.cip() {
                if DType::of(t) != s.dtype {
                    return Err(ConvError::Mismatch {
                        got: t.name().to_uppercase(),
                        want: want.name(),
                    });
                }
            } else if matches!(s.dtype, DType::String | DType::Struct) {
                return Err(ConvError::Mismatch {
                    got: t.name().to_uppercase(),
                    want: s.dtype.name(),
                });
            }
            values(t, b, s.count, c)
        }
    }
}

/// `count` values of `t` (an array value when more than one).
pub fn values(t: CipType, b: &[u8], count: u16, c: &Conv) -> Result<Value, ConvError> {
    let short = || ConvError::Short {
        got: b.len(),
        count: usize::from(count),
        ty: t.name(),
    };
    let Some(size) = t.size() else {
        return atomic(t, b).ok_or_else(short);
    };
    let mut out = Vec::with_capacity(usize::from(count));
    for i in 0..usize::from(count) {
        let at = b.get(i * size..).ok_or_else(short)?;
        out.push(scaled(atomic(t, at).ok_or_else(short)?, c));
    }
    Ok(match out.len() {
        1 => out.swap_remove(0),
        _ => Value::Array(out),
    })
}

/// The value of an attribute's reply, read as `dtype`.
pub fn decode_attr(dtype: DType, b: &[u8], count: u16, c: &Conv) -> Result<Value, ConvError> {
    match dtype.cip() {
        Some(t) => values(t, b, count, c),
        None if dtype == DType::String => string_of(b).map(Value::Str),
        None => Err(ConvError::Other("an attribute needs a data type".into())),
    }
}

fn number(v: &Value) -> Result<f64, ConvError> {
    match v {
        Value::Bool(_) => Err(ConvError::Expected("a number")),
        v => v.as_f64().ok_or(ConvError::Expected("a number")),
    }
}

/// The nearest `f32` to `x` (its shortest text read as `f32`), refused
/// out of range.
fn single(x: f64) -> Result<f32, ConvError> {
    let f: f32 = x
        .to_string()
        .parse()
        .map_err(|e| ConvError::Other(format!("{x} as REAL: {e}")))?;
    if f.is_finite() == x.is_finite() {
        Ok(f)
    } else {
        Err(ConvError::Range(x.to_string(), "real"))
    }
}

/// A whole number for `t` from `v` (scaled back first).
fn int_of(v: &Value, c: &Conv, t: CipType) -> Result<i128, ConvError> {
    if c.is_raw() {
        // a whole number as it is; a fraction is refused, not rounded
        number(v)?;
        return v
            .to_int::<i128>()
            .map_err(|e| ConvError::Range(format!("{v:?} ({e})"), t.name()));
    }
    let raw = ((number(v)? - c.offset) / c.scale).round();
    wyrm_core::value::whole(raw)
        .map(i128::from)
        .map_err(|e| ConvError::Range(format!("{raw} ({e})"), t.name()))
}

fn fit<T: TryFrom<i128>>(i: i128, t: CipType) -> Result<T, ConvError> {
    T::try_from(i).map_err(|_overflow| ConvError::Range(i.to_string(), t.name()))
}

/// The bytes of one elementary value.
pub fn encode_atomic(t: CipType, v: &Value, c: &Conv) -> Result<Vec<u8>, ConvError> {
    Ok(match t {
        CipType::Bool => match v {
            Value::Bool(on) => vec![if *on { 0xFF } else { 0 }],
            _ => return Err(ConvError::Expected("true or false")),
        },
        CipType::Sint => fit::<i8>(int_of(v, c, t)?, t)?.to_le_bytes().to_vec(),
        CipType::Int => fit::<i16>(int_of(v, c, t)?, t)?.to_le_bytes().to_vec(),
        CipType::Dint => fit::<i32>(int_of(v, c, t)?, t)?.to_le_bytes().to_vec(),
        CipType::Lint => fit::<i64>(int_of(v, c, t)?, t)?.to_le_bytes().to_vec(),
        CipType::Usint | CipType::Byte => vec![fit::<u8>(int_of(v, c, t)?, t)?],
        CipType::Uint | CipType::Word => fit::<u16>(int_of(v, c, t)?, t)?.to_le_bytes().to_vec(),
        CipType::Udint | CipType::Dword => fit::<u32>(int_of(v, c, t)?, t)?.to_le_bytes().to_vec(),
        CipType::Ulint | CipType::Lword => fit::<u64>(int_of(v, c, t)?, t)?.to_le_bytes().to_vec(),
        CipType::Real => single((number(v)? - c.offset) / c.scale)?
            .to_le_bytes()
            .to_vec(),
        CipType::Lreal => ((number(v)? - c.offset) / c.scale).to_le_bytes().to_vec(),
        CipType::ShortString => {
            let s = match v {
                Value::Str(s) => s,
                _ => return Err(ConvError::Expected("a text")),
            };
            let n = u8::try_from(s.len()).map_err(|e| {
                ConvError::Range(format!("{} characters ({e})", s.len()), "short_string")
            })?;
            let mut out = vec![n];
            out.extend(text_bytes(s)?);
            out
        }
    })
}

/// The bytes of `count` values (an array value when more than one).
pub fn encode_values(t: CipType, v: &Value, count: u16, c: &Conv) -> Result<Vec<u8>, ConvError> {
    match (count, v) {
        (1, _) => encode_atomic(t, v, c),
        (n, Value::Array(items)) if items.len() == usize::from(n) => {
            let mut out = Vec::new();
            for it in items {
                out.extend(encode_atomic(t, it, c)?);
            }
            Ok(out)
        }
        (n, _) => Err(ConvError::Other(format!("expected an array of {n} values"))),
    }
}

/// One byte per character: Logix strings are ASCII (Latin-1 at most).
fn text_bytes(s: &str) -> Result<Vec<u8>, ConvError> {
    s.chars()
        .map(|ch| {
            u8::try_from(u32::from(ch)).map_err(|_wide| {
                ConvError::Other(format!(
                    "{ch:?}: a Logix string holds one byte per character"
                ))
            })
        })
        .collect()
}

/// The characters of the Logix STRING.
pub const STRING_CAPACITY: usize = 82;

/// The bytes of a STRING structure of `size` bytes holding `v` in a
/// `DATA` of `room` characters.
pub fn encode_string(v: &Value, size: usize, room: usize) -> Result<Vec<u8>, ConvError> {
    let s = match v {
        Value::Str(s) => s,
        _ => return Err(ConvError::Expected("a text")),
    };
    let chars = text_bytes(s)?;
    let room = room.min(size.saturating_sub(STRING_LEN));
    if chars.len() > room {
        return Err(ConvError::Other(format!(
            "a text of {} characters does not fit the STRING's {room}",
            chars.len()
        )));
    }
    let len = i32::try_from(chars.len()).map_err(|e| ConvError::Other(e.to_string()))?;
    let mut out = len.to_le_bytes().to_vec();
    out.extend(chars);
    out.resize(size, 0);
    Ok(out)
}

/// The type code of a point's value in `~meta`.
pub fn type_code(dtype: DType, count: u16) -> TypeCode {
    if count > 1 {
        return TypeCode::Array;
    }
    match dtype {
        DType::Auto => TypeCode::Dynamic,
        DType::Bool => TypeCode::Bool,
        DType::String | DType::ShortString => TypeCode::String,
        DType::Struct => TypeCode::Map,
        _ => TypeCode::Number,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: Shape = Shape {
        dtype: DType::Auto,
        count: 1,
        bit: None,
        element: false,
    };

    #[test]
    fn atomic_values_round_trip() {
        let c = Conv::RAW;
        for (t, v) in [
            (CipType::Bool, Value::Bool(true)),
            (CipType::Sint, Value::Int(-5)),
            (CipType::Int, Value::Int(-300)),
            (CipType::Dint, Value::Int(-70_000)),
            (CipType::Lint, Value::Int(-(1 << 40))),
            (CipType::Usint, Value::UInt(200)),
            (CipType::Uint, Value::UInt(60_000)),
            (CipType::Udint, Value::UInt(4_000_000_000)),
            (CipType::Ulint, Value::UInt(u64::MAX)),
            (CipType::Real, Value::Float(21.5)),
            (CipType::Lreal, Value::Float(-1.25e10)),
            (CipType::ShortString, Value::from("abc")),
        ] {
            let b = encode_atomic(t, &v, &c).unwrap();
            assert_eq!(
                decode(TagType::Atomic(t), &b, &ONE, &c).unwrap(),
                v,
                "{t:?}"
            );
        }
        assert!(encode_atomic(CipType::Sint, &Value::Int(200), &c).is_err());
        assert!(encode_atomic(CipType::Usint, &Value::Int(-1), &c).is_err());
        assert!(encode_atomic(CipType::Dint, &Value::Float(1.5), &c).is_err());
        assert!(encode_atomic(CipType::Real, &Value::Float(1e300), &c).is_err());
        assert!(encode_atomic(CipType::Bool, &Value::Int(1), &c).is_err());
    }

    #[test]
    fn bits_arrays_strings_and_scaling() {
        let c = Conv {
            scale: 0.1,
            offset: -10.0,
        };
        let b = 315i16.to_le_bytes();
        assert_eq!(
            decode(TagType::Atomic(CipType::Int), &b, &ONE, &c).unwrap(),
            Value::Float(21.5)
        );
        assert_eq!(
            encode_atomic(CipType::Int, &Value::Float(21.5), &c).unwrap(),
            b
        );

        let bit = Shape {
            bit: Some(3),
            ..ONE
        };
        assert_eq!(
            decode(
                TagType::Atomic(CipType::Dint),
                &8i32.to_le_bytes(),
                &bit,
                &c
            )
            .unwrap(),
            Value::Bool(true)
        );
        assert!(decode(TagType::Atomic(CipType::Real), &[0; 4], &bit, &c).is_err());

        let arr = Shape { count: 3, ..ONE };
        let b: Vec<u8> = [1i32, -2, 3].iter().flat_map(|i| i.to_le_bytes()).collect();
        let v = decode(TagType::Atomic(CipType::Dint), &b, &arr, &Conv::RAW).unwrap();
        assert_eq!(
            v,
            Value::Array(vec![Value::Int(1), Value::Int(-2), Value::Int(3)])
        );
        assert_eq!(encode_values(CipType::Dint, &v, 3, &Conv::RAW).unwrap(), b);
        assert!(decode(TagType::Atomic(CipType::Dint), &b[..8], &arr, &Conv::RAW).is_err());

        let s = encode_string(&Value::from("WYRM"), 88, 82).unwrap();
        assert_eq!(s.len(), 88);
        assert_eq!(&s[..8], &[4, 0, 0, 0, b'W', b'Y', b'R', b'M']);
        assert_eq!(
            decode(TagType::Struct(STRING_HANDLE), &s, &ONE, &Conv::RAW).unwrap(),
            Value::from("WYRM")
        );
        assert!(decode(TagType::Struct(0x1234), &s, &ONE, &Conv::RAW).is_err());
        let st = Shape {
            dtype: DType::String,
            ..ONE
        };
        assert_eq!(
            decode(TagType::Struct(0x1234), &s, &st, &Conv::RAW).unwrap(),
            Value::from("WYRM")
        );
        assert!(encode_string(&Value::from("x".repeat(83)), 88, 82).is_err());
        assert!(encode_string(&Value::from("x".repeat(82)), 88, 82).is_ok());

        // a DWORD answer to an element read is a BOOL array
        let el = Shape {
            element: true,
            ..ONE
        };
        assert!(decode(TagType::Atomic(CipType::Dword), &[0; 4], &el, &Conv::RAW).is_err());
        // a type the point did not ask for
        let real = Shape {
            dtype: DType::Real,
            ..ONE
        };
        assert!(decode(TagType::Atomic(CipType::Dint), &[0; 4], &real, &Conv::RAW).is_err());
    }
}
