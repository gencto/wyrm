//! What a point reads of a device's messages ([`Source`]), and numbers
//! laid out in a frame's bytes ([`Dtype`]).

use wyrm_core::Value;
use wyrm_link_sdk::ParamEnum;

wyrm_core::name_enum! {
    /// A point's `field`, apart from `decoded.<path>`.
    pub enum Meta as "point field" {
        /// The frame's payload as bytes.
        Payload => "payload",
        /// A number laid out in the payload (`byte`, `dtype`).
        Bytes => "bytes",
        /// The best gateway's RSSI.
        Rssi => "rssi",
        /// The best gateway's SNR.
        Snr => "snr",
        /// How many gateways heard the last uplink.
        Gateways => "gateways",
        FCnt => "f_cnt",
        FPort => "f_port",
        Dr => "dr",
        SpreadingFactor => "spreading_factor",
        Frequency => "frequency",
        /// When the link received the last uplink, in µs since the epoch.
        Received => "received",
        /// Uplinks received since the connection opened.
        Uplinks => "uplinks",
        /// Battery in % (ChirpStack device status, or with the uplink).
        Battery => "battery",
        /// The demodulation margin of the last device status (dB).
        Margin => "margin",
        /// Where the last downlink is.
        DownlinkState => "downlink_state",
        /// The server's last warning or error about the device.
        LastError => "last_error",
        /// A writable point: a value written is a downlink.
        Downlink => "downlink",
    }
}

/// Deepest path of a decoded field.
pub const MAX_DEPTH: usize = 16;

/// What a point reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A field of the decoded payload (empty path: all of it).
    Decoded(Vec<String>),
    Meta(Meta),
}

/// A `field` that is not one.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum FieldError {
    #[error("decoded.<path>: an empty part in {0:?}")]
    EmptyPart(String),
    #[error("decoded.<path>: deeper than {MAX_DEPTH}")]
    TooDeep,
    #[error("{0:?} is not a field: decoded.<path> or one of {names}", names = Meta::NAMES.join(", "))]
    Unknown(String),
}

impl Source {
    pub fn parse(text: &str) -> Result<Source, FieldError> {
        let text = text.trim();
        if text == "decoded" {
            return Ok(Source::Decoded(Vec::new()));
        }
        if let Some(path) = text.strip_prefix("decoded.") {
            let parts: Vec<String> = path.split('.').map(str::to_owned).collect();
            if parts.iter().any(String::is_empty) {
                return Err(FieldError::EmptyPart(path.to_owned()));
            }
            if parts.len() > MAX_DEPTH {
                return Err(FieldError::TooDeep);
            }
            return Ok(Source::Decoded(parts));
        }
        Meta::from_name(text)
            .map(Source::Meta)
            .ok_or_else(|| FieldError::Unknown(text.to_owned()))
    }

    /// The text that parses to this.
    pub fn text(&self) -> String {
        match self {
            Source::Decoded(p) if p.is_empty() => "decoded".to_owned(),
            Source::Decoded(p) => format!("decoded.{}", p.join(".")),
            Source::Meta(m) => m.name().to_owned(),
        }
    }
}

/// A number in a frame's bytes: big-endian unless it ends in `le`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ParamEnum)]
pub enum Dtype {
    U8,
    I8,
    U16,
    I16,
    U24,
    I24,
    U32,
    I32,
    F32,
    U16le,
    I16le,
    U24le,
    I24le,
    U32le,
    I32le,
    F32le,
}

impl Dtype {
    /// Its size in bytes.
    pub fn size(self) -> usize {
        match self {
            Dtype::U8 | Dtype::I8 => 1,
            Dtype::U16 | Dtype::I16 | Dtype::U16le | Dtype::I16le => 2,
            Dtype::U24 | Dtype::I24 | Dtype::U24le | Dtype::I24le => 3,
            Dtype::U32 | Dtype::I32 | Dtype::F32 | Dtype::U32le | Dtype::I32le | Dtype::F32le => 4,
        }
    }

    fn little(self) -> bool {
        matches!(
            self,
            Dtype::U16le
                | Dtype::I16le
                | Dtype::U24le
                | Dtype::I24le
                | Dtype::U32le
                | Dtype::I32le
                | Dtype::F32le
        )
    }

    fn signed(self) -> bool {
        matches!(
            self,
            Dtype::I8
                | Dtype::I16
                | Dtype::I24
                | Dtype::I32
                | Dtype::I16le
                | Dtype::I24le
                | Dtype::I32le
        )
    }

    fn float(self) -> bool {
        matches!(self, Dtype::F32 | Dtype::F32le)
    }

    /// The number at `at` of `frame`; `None` when the frame is shorter.
    pub fn read(self, frame: &[u8], at: usize) -> Option<f64> {
        let raw = frame.get(at..at.checked_add(self.size())?)?;
        let mut be = [0u8; 4];
        let size = raw.len();
        let start = be.len() - size;
        for (i, b) in raw.iter().enumerate() {
            let k = if self.little() { size - 1 - i } else { i };
            *be.get_mut(start + k)? = *b;
        }
        let word = u32::from_be_bytes(be);
        if self.float() {
            return Some(f64::from(f32::from_bits(word)));
        }
        if self.signed() {
            let shift = 32 - 8 * u32::try_from(size).ok()?;
            let v = i32::from_be_bytes(be)
                .wrapping_shl(shift)
                .wrapping_shr(shift);
            return Some(f64::from(v));
        }
        Some(f64::from(word))
    }

    /// `v` as this type's bytes; `None` when it does not fit (a fraction
    /// is rounded to the nearest whole number first).
    pub fn write(self, v: f64) -> Option<Vec<u8>> {
        if !v.is_finite() {
            return None;
        }
        let size = self.size();
        let be: [u8; 4] = if self.float() {
            // the nearest f32, without a cast
            let f: f32 = v.to_string().parse().ok()?;
            if !f.is_finite() {
                return None;
            }
            f.to_bits().to_be_bytes()
        } else {
            let bits = 8 * u32::try_from(size).ok()?;
            let r = v.round();
            let (lo, hi) = if self.signed() {
                let half = 2f64.powi(i32::try_from(bits).ok()? - 1);
                (-half, half - 1.0)
            } else {
                (0.0, 2f64.powi(i32::try_from(bits).ok()?) - 1.0)
            };
            if r < lo || r > hi {
                return None;
            }
            // in range: the conversion is exact
            let i = format!("{r:.0}").parse::<i64>().ok()?;
            let word = u32::try_from(i & 0xFFFF_FFFF).ok()?;
            word.to_be_bytes()
        };
        let mut out = be.get(4 - size..)?.to_vec();
        if self.little() {
            out.reverse();
        }
        Some(out)
    }
}

/// A number from a value written to a point.
pub fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Int(i) => i.to_string().parse().ok(),
        Value::UInt(u) => u.to_string().parse().ok(),
        Value::Float(f) if f.is_finite() => Some(*f),
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        Value::Str(s) => s.trim().parse().ok().filter(|f: &f64| f.is_finite()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code")]
    use super::*;
    use wyrm_link_sdk::driver::ParamEnum;

    #[test]
    fn fields_parse_and_print() {
        let d = Source::parse("decoded.a.0.b").unwrap();
        assert_eq!(d, Source::Decoded(vec!["a".into(), "0".into(), "b".into()]));
        assert_eq!(d.text(), "decoded.a.0.b");
        assert_eq!(Source::parse("rssi"), Ok(Source::Meta(Meta::Rssi)));
        assert_eq!(Source::parse("decoded"), Ok(Source::Decoded(vec![])));
        assert!(Source::parse("decoded.a..b").is_err());
        assert!(Source::parse("rssi2").is_err());
    }

    #[test]
    fn numbers_in_bytes() {
        let f = [0xff, 0x38, 0x01, 0x02, 0x03, 0x41, 0xac, 0x00, 0x00];
        assert_eq!(Dtype::I16.read(&f, 0), Some(-200.0));
        assert_eq!(Dtype::U16.read(&f, 0), Some(65336.0));
        assert_eq!(Dtype::U16le.read(&f, 2), Some(513.0));
        assert_eq!(Dtype::U24.read(&f, 2), Some(66051.0));
        assert_eq!(Dtype::I24.read(&[0xff, 0xff, 0xfe], 0), Some(-2.0));
        assert_eq!(Dtype::I8.read(&f, 0), Some(-1.0));
        assert_eq!(Dtype::F32.read(&f, 5), Some(21.5));
        assert_eq!(Dtype::U32.read(&f, 7), None, "past the end");
        assert_eq!(Dtype::I16.write(-200.0), Some(vec![0xff, 0x38]));
        assert_eq!(Dtype::U16le.write(513.0), Some(vec![0x01, 0x02]));
        assert_eq!(Dtype::F32le.write(21.5), Some(vec![0, 0, 0xac, 0x41]));
        assert_eq!(Dtype::U8.write(256.0), None);
        assert_eq!(Dtype::I8.write(-128.4), Some(vec![0x80]));
        assert_eq!(Dtype::U24.write(66051.0), Some(vec![1, 2, 3]));
        assert_eq!(Dtype::NAMES.get(9), Some(&"u16le"));
    }
}
