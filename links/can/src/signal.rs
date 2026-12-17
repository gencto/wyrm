//! Signals in a CAN payload, as a DBC describes them: a run of bits at a
//! start bit, little endian ("Intel", `@1`) or big endian ("Motorola",
//! `@0`), unsigned, signed or an IEEE float, scaled by `factor` and
//! `offset`. Pure: no I/O, no clock.
//!
//! Bit numbering is the DBC's. Bit `b` of the payload is bit `b % 8` of
//! byte `b / 8`, where bit 0 is the least significant bit of a byte.
//!
//! * Little endian: the start bit is the signal's least significant bit,
//!   and the signal goes up from there (into the next byte after bit 7).
//! * Big endian: the start bit is the signal's most significant bit, and
//!   the signal goes down within a byte and on to bit 7 of the next byte
//!   (the "sawtooth" of the DBC editor).

use std::fmt;
use wyrm_core::value::whole;
use wyrm_core::Value;
use wyrm_link_sdk::ParamEnum;

/// Most bits of one signal.
pub const MAX_BITS: u16 = 64;

/// The bit order of a signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum ByteOrder {
    /// Intel, DBC `@1`.
    Little,
    /// Motorola, DBC `@0`.
    Big,
}

/// How a signal's raw bits are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum ValueType {
    Unsigned,
    /// Two's complement over the signal's length.
    Signed,
    /// IEEE 754 single (32 bits; DBC `SIG_VALTYPE_ … 1`).
    Float32,
    /// IEEE 754 double (64 bits; DBC `SIG_VALTYPE_ … 2`).
    Float64,
    /// Not zero is true (no factor or offset).
    Bool,
}

/// Where a signal is in the payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    pub start: u16,
    /// 1 to [`MAX_BITS`].
    pub len: u16,
    pub order: ByteOrder,
}

/// A signal that does not fit or does not take a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignalError {
    /// The layout is not a signal (length 0 or over 64, a float of the
    /// wrong length).
    Layout(String),
    /// The payload is shorter than the signal.
    Short { need: usize, have: usize },
    /// A value the signal cannot hold.
    Value(String),
}

impl fmt::Display for SignalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SignalError::Layout(why) => write!(f, "signal layout: {why}"),
            SignalError::Short { need, have } => {
                write!(f, "frame of {have} bytes, the signal needs {need}")
            }
            SignalError::Value(why) => write!(f, "value: {why}"),
        }
    }
}

impl std::error::Error for SignalError {}

impl Layout {
    /// Check the layout against a value type.
    pub fn check(&self, ty: ValueType) -> Result<(), SignalError> {
        if self.len == 0 || self.len > MAX_BITS {
            return Err(SignalError::Layout(format!(
                "length {} bits: 1 to {MAX_BITS}",
                self.len
            )));
        }
        match ty {
            ValueType::Float32 if self.len != 32 => Err(SignalError::Layout(
                "a float32 signal is 32 bits long".into(),
            )),
            ValueType::Float64 if self.len != 64 => Err(SignalError::Layout(
                "a float64 signal is 64 bits long".into(),
            )),
            _ => Ok(()),
        }
    }

    /// The payload bits of the signal, from its most significant bit to
    /// its least.
    fn bits(&self) -> impl Iterator<Item = u32> + '_ {
        let start = u32::from(self.start);
        let len = u32::from(self.len);
        let order = self.order;
        let mut pos = start;
        let mut taken = 0u32;
        // Little endian: the most significant bit is at start + len - 1,
        // and each next bit is one lower.
        let mut le = start + len;
        std::iter::from_fn(move || {
            if taken == len {
                return None;
            }
            taken += 1;
            match order {
                ByteOrder::Little => {
                    le -= 1;
                    Some(le)
                }
                ByteOrder::Big => {
                    let here = pos;
                    pos = if here % 8 == 0 { here + 15 } else { here - 1 };
                    Some(here)
                }
            }
        })
    }

    /// Bytes of payload the signal needs.
    pub fn bytes_needed(&self) -> usize {
        let top = self.bits().max().unwrap_or(0);
        usize::try_from(top / 8 + 1).unwrap_or(usize::MAX)
    }

    /// The raw bits of the signal in `data`, right-aligned.
    pub fn extract(&self, data: &[u8]) -> Result<u64, SignalError> {
        let need = self.bytes_needed();
        if data.len() < need {
            return Err(SignalError::Short {
                need,
                have: data.len(),
            });
        }
        let mut raw = 0u64;
        for b in self.bits() {
            let byte = data
                .get(usize::try_from(b / 8).unwrap_or(usize::MAX))
                .copied()
                .unwrap_or(0);
            raw = (raw << 1) | u64::from((byte >> (b % 8)) & 1);
        }
        Ok(raw)
    }

    /// Write the low [`Layout::len`] bits of `raw` into `data`.
    pub fn insert(&self, data: &mut [u8], raw: u64) -> Result<(), SignalError> {
        let need = self.bytes_needed();
        if data.len() < need {
            return Err(SignalError::Short {
                need,
                have: data.len(),
            });
        }
        let len = u32::from(self.len);
        for (i, b) in self.bits().enumerate() {
            let i = u32::try_from(i).unwrap_or(u32::MAX);
            let bit = (raw >> (len - 1 - i)) & 1;
            let Some(byte) = data.get_mut(usize::try_from(b / 8).unwrap_or(usize::MAX)) else {
                continue;
            };
            let mask = 1u8 << (b % 8);
            if bit == 1 {
                *byte |= mask;
            } else {
                *byte &= !mask;
            }
        }
        Ok(())
    }
}

/// All ones of `len` bits.
pub fn ones(len: u16) -> u64 {
    if len >= 64 {
        u64::MAX
    } else {
        (1u64 << len) - 1
    }
}

/// `raw` of `len` bits as two's complement.
pub fn sign_extend(raw: u64, len: u16) -> i64 {
    let shift = 64u32.saturating_sub(u32::from(len));
    i64::from_ne_bytes((raw << shift).to_ne_bytes()) >> shift
}

/// A signal's type and scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scale {
    pub ty: ValueType,
    pub factor: f64,
    pub offset: f64,
}

impl Scale {
    /// Whether the physical value is the raw integer (no scale).
    fn plain(&self) -> bool {
        self.factor == 1.0 && self.offset == 0.0
    }

    /// The raw bits of `len` as the physical value.
    pub fn decode(&self, raw: u64, len: u16) -> Value {
        match self.ty {
            ValueType::Bool => Value::Bool(raw != 0),
            ValueType::Unsigned if self.plain() => Value::UInt(raw),
            ValueType::Signed if self.plain() => Value::from(sign_extend(raw, len)),
            ValueType::Unsigned => Value::Float(u64_f64(raw) * self.factor + self.offset),
            ValueType::Signed => {
                Value::Float(i64_f64(sign_extend(raw, len)) * self.factor + self.offset)
            }
            ValueType::Float32 => {
                let bits = u32::try_from(raw & 0xFFFF_FFFF).unwrap_or(0);
                let v = f64::from(f32::from_bits(bits));
                Value::Float(v * self.factor + self.offset)
            }
            ValueType::Float64 => Value::Float(f64::from_bits(raw) * self.factor + self.offset),
        }
    }

    /// The raw bits of `len` for the physical value `v`: refused when it
    /// does not fit (no clamp).
    pub fn encode(&self, v: &Value, len: u16) -> Result<u64, SignalError> {
        let bad = |why: String| Err(SignalError::Value(why));
        let x = match (self.ty, v) {
            (ValueType::Bool, Value::Bool(b)) => return Ok(u64::from(*b)),
            (ValueType::Bool, other) => match number(other) {
                Some(0.0) => return Ok(0),
                Some(1.0) => return Ok(1),
                _ => return bad("a bool signal takes true or false".into()),
            },
            (_, other) => match number(other) {
                Some(n) => n,
                None => return bad("expected a number".into()),
            },
        };
        if self.plain() {
            if let Some(n) = integer(v) {
                return self.fit(n, len, x);
            }
        }
        if !x.is_finite() {
            return bad(format!("{x} is not a finite number"));
        }
        if self.factor == 0.0 {
            return bad("the signal's factor is 0".into());
        }
        let scaled = (x - self.offset) / self.factor;
        match self.ty {
            ValueType::Float32 => match single(scaled) {
                Some(f) => Ok(u64::from(f.to_bits())),
                None => bad(format!("{x} is out of the float32 range")),
            },
            ValueType::Float64 => Ok(scaled.to_bits()),
            ValueType::Unsigned | ValueType::Bool | ValueType::Signed => {
                let n =
                    whole(scaled.round()).map_err(|e| SignalError::Value(format!("{x}: {e}")))?;
                self.fit(i128::from(n), len, x)
            }
        }
    }
}

impl Scale {
    /// The raw bits of the whole raw value `n`, refused out of range.
    fn fit(&self, n: i128, len: u16, x: f64) -> Result<u64, SignalError> {
        let max = i128::from(ones(len));
        let (lo, hi) = match self.ty {
            ValueType::Signed => (-(max >> 1) - 1, max >> 1),
            _ => (0, max),
        };
        if n < lo || n > hi {
            let kind = if self.ty == ValueType::Signed {
                "signed"
            } else {
                "unsigned"
            };
            return Err(SignalError::Value(format!(
                "{x} does not fit {len} {kind} bits"
            )));
        }
        let bits = u128::from_ne_bytes(n.to_ne_bytes()) & u128::from(ones(len));
        u64::try_from(bits).map_err(|e| SignalError::Value(e.to_string()))
    }
}

/// An integer value as it is.
fn integer(v: &Value) -> Option<i128> {
    match v {
        Value::Int(n) => Some(i128::from(*n)),
        Value::UInt(n) => Some(i128::from(*n)),
        _ => None,
    }
}

fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        other => other.as_f64(),
    }
}

/// `n` as the nearest f64 (exact up to 2^53).
pub fn u64_f64(n: u64) -> f64 {
    n as f64
}

fn i64_f64(n: i64) -> f64 {
    n as f64
}

/// `x` as the nearest float32, or `None` out of its range.
#[allow(
    clippy::cast_possible_truncation,
    reason = "rounding to the nearest f32 is the conversion; out of range is refused"
)]
fn single(x: f64) -> Option<f32> {
    let f = x as f32;
    f.is_finite().then_some(f)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn le(start: u16, len: u16) -> Layout {
        Layout {
            start,
            len,
            order: ByteOrder::Little,
        }
    }

    fn be(start: u16, len: u16) -> Layout {
        Layout {
            start,
            len,
            order: ByteOrder::Big,
        }
    }

    #[test]
    fn little_endian_crosses_bytes() {
        // 12 bits from bit 4: byte 0 bits 4..7, then byte 1
        let data = [0xA0, 0xBC, 0, 0, 0, 0, 0, 0];
        assert_eq!(le(4, 12).extract(&data).unwrap(), 0xBCA);
        let mut out = [0u8; 8];
        le(4, 12).insert(&mut out, 0xBCA).unwrap();
        assert_eq!(out, data);
    }

    #[test]
    fn big_endian_sawtooth() {
        // Motorola 16 bits with MSB at bit 7: bytes 0 and 1 as a big endian word
        let data = [0x12, 0x34, 0, 0, 0, 0, 0, 0];
        assert_eq!(be(7, 16).extract(&data).unwrap(), 0x1234);
        // 12 bits with MSB at bit 3 of byte 0: low nibble of byte 0, then byte 1
        let data = [0x0A, 0xBC, 0, 0, 0, 0, 0, 0];
        assert_eq!(be(3, 12).extract(&data).unwrap(), 0xABC);
        let mut out = [0u8; 8];
        be(3, 12).insert(&mut out, 0xABC).unwrap();
        assert_eq!(out, data);
        assert_eq!(be(3, 12).bytes_needed(), 2);
    }

    #[test]
    fn a_full_64_bit_signal() {
        let data = 0x0123_4567_89AB_CDEFu64.to_le_bytes();
        assert_eq!(le(0, 64).extract(&data).unwrap(), 0x0123_4567_89AB_CDEF);
        let data = 0x0123_4567_89AB_CDEFu64.to_be_bytes();
        assert_eq!(be(7, 64).extract(&data).unwrap(), 0x0123_4567_89AB_CDEF);
    }

    #[test]
    fn insert_leaves_other_bits() {
        let mut d = [0xFFu8; 2];
        le(4, 4).insert(&mut d, 0).unwrap();
        assert_eq!(d, [0x0F, 0xFF]);
    }

    #[test]
    fn short_frames_are_told() {
        assert_eq!(
            le(8, 16).extract(&[0, 0]),
            Err(SignalError::Short { need: 3, have: 2 })
        );
    }

    #[test]
    fn signed_and_scaled() {
        let s = Scale {
            ty: ValueType::Signed,
            factor: 0.5,
            offset: -10.0,
        };
        // raw 0xFFE = -2 in 12 bits → -2 * 0.5 - 10
        assert_eq!(s.decode(0xFFE, 12), Value::Float(-11.0));
        assert_eq!(s.encode(&Value::Float(-11.0), 12).unwrap(), 0xFFE);
        assert!(s.encode(&Value::Float(10_000.0), 12).is_err());
        let plain = Scale {
            ty: ValueType::Signed,
            factor: 1.0,
            offset: 0.0,
        };
        assert_eq!(plain.decode(0x80, 8), Value::Int(-128));
        assert_eq!(plain.decode(0x7F, 8), Value::UInt(127));
    }

    #[test]
    fn unsigned_range_is_checked() {
        let s = Scale {
            ty: ValueType::Unsigned,
            factor: 0.1,
            offset: 0.0,
        };
        assert_eq!(s.encode(&Value::Float(25.5), 8).unwrap(), 255);
        assert!(s.encode(&Value::Float(25.6), 8).is_err());
        assert!(s.encode(&Value::Float(-0.1), 8).is_err());
        assert!(s.encode(&Value::Str("x".into()), 8).is_err());
    }

    #[test]
    fn floats() {
        let s = Scale {
            ty: ValueType::Float32,
            factor: 1.0,
            offset: 0.0,
        };
        let raw = s.encode(&Value::Float(1.5), 32).unwrap();
        assert_eq!(raw, u64::from(1.5f32.to_bits()));
        assert_eq!(s.decode(raw, 32), Value::Float(1.5));
        assert!(le(0, 16).check(ValueType::Float32).is_err());
        assert!(le(0, 0).check(ValueType::Unsigned).is_err());
    }
}
