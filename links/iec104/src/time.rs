//! The time tags of IEC 60870-5-101 §7.2.6.18–.19: CP56Time2a (seven
//! octets) and CP24Time2a (its first three). The link reads and writes
//! them as UTC.
//!
//! ```text
//! ms (0..59999, LE) | IV . min(6) | SU . . hour(5) | dow(3) day(5) | month(4) | year(7)
//! ```

/// A CP56Time2a time tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cp56 {
    /// Milliseconds of the minute, 0–59 999.
    pub ms: u16,
    pub minute: u8,
    pub hour: u8,
    /// Day of the month, 1–31 (0 in a CP24 tag).
    pub day: u8,
    /// Day of the week, 1 (Monday) – 7; 0 = not used.
    pub weekday: u8,
    pub month: u8,
    /// Years after 2000, 0–99.
    pub year: u8,
    /// IV: the time is not valid.
    pub invalid: bool,
    /// SU: summer time.
    pub summer: bool,
}

/// Why a time tag is not a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TimeError {
    #[error("time tag field out of range")]
    Range,
    #[error("time outside 2000-2099")]
    Year,
}

/// Days from 1970-01-01 to `y-m-d` (proleptic Gregorian; H. Hinnant's
/// `days_from_civil`).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `(year, month, day)` of a day count from 1970-01-01.
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

fn small(x: i64) -> Result<u8, TimeError> {
    u8::try_from(x).map_err(|_e| TimeError::Range)
}

impl Cp56 {
    /// The tag of a UTC time in milliseconds since 1970.
    pub fn from_unix_ms(ms: u64) -> Result<Cp56, TimeError> {
        let ms = i64::try_from(ms).map_err(|_e| TimeError::Year)?;
        let days = ms.div_euclid(86_400_000);
        let of_day = ms.rem_euclid(86_400_000);
        let (y, m, d) = civil_from_days(days);
        if !(2000..=2099).contains(&y) {
            return Err(TimeError::Year);
        }
        // 1970-01-01 was a Thursday (4)
        let weekday = (days + 3).rem_euclid(7) + 1;
        Ok(Cp56 {
            ms: u16::try_from(of_day % 60_000).map_err(|_e| TimeError::Range)?,
            minute: small(of_day / 60_000 % 60)?,
            hour: small(of_day / 3_600_000)?,
            day: small(d)?,
            weekday: small(weekday)?,
            month: small(m)?,
            year: small(y - 2000)?,
            invalid: false,
            summer: false,
        })
    }

    /// The UTC time in milliseconds since 1970 (`summer` is not applied).
    pub fn to_unix_ms(&self) -> Result<u64, TimeError> {
        if self.ms > 59_999
            || self.minute > 59
            || self.hour > 23
            || !(1..=31).contains(&self.day)
            || !(1..=12).contains(&self.month)
            || self.year > 99
        {
            return Err(TimeError::Range);
        }
        let days = days_from_civil(
            2000 + i64::from(self.year),
            i64::from(self.month),
            i64::from(self.day),
        );
        let ms = days * 86_400_000
            + i64::from(self.hour) * 3_600_000
            + i64::from(self.minute) * 60_000
            + i64::from(self.ms);
        u64::try_from(ms).map_err(|_e| TimeError::Year)
    }

    pub fn encode(&self) -> [u8; 7] {
        let [ms_lo, ms_hi] = self.ms.to_le_bytes();
        [
            ms_lo,
            ms_hi,
            (self.minute & 0x3F) | if self.invalid { 0x80 } else { 0 },
            (self.hour & 0x1F) | if self.summer { 0x80 } else { 0 },
            (self.day & 0x1F) | ((self.weekday & 0x07) << 5),
            self.month & 0x0F,
            self.year & 0x7F,
        ]
    }

    /// The first three octets (CP24Time2a).
    pub fn cp24(&self) -> [u8; 3] {
        let [a, b, c, ..] = self.encode();
        [a, b, c]
    }

    /// A tag read off the wire: the fields as they are; one out of range
    /// is refused.
    pub fn decode(o: [u8; 7]) -> Result<Cp56, TimeError> {
        let [ms_lo, ms_hi, min, hour, day, month, year] = o;
        let t = Cp56 {
            ms: u16::from_le_bytes([ms_lo, ms_hi]),
            minute: min & 0x3F,
            hour: hour & 0x1F,
            day: day & 0x1F,
            weekday: day >> 5,
            month: month & 0x0F,
            year: year & 0x7F,
            invalid: min & 0x80 != 0,
            summer: hour & 0x80 != 0,
        };
        if t.ms > 59_999 || t.minute > 59 || t.hour > 23 || t.month > 12 || t.year > 99 {
            return Err(TimeError::Range);
        }
        Ok(t)
    }

    /// The minutes and milliseconds of a CP24Time2a tag.
    pub fn from_cp24(o: [u8; 3]) -> Cp56 {
        let [ms_lo, ms_hi, min] = o;
        Cp56 {
            ms: u16::from_le_bytes([ms_lo, ms_hi]),
            minute: min & 0x3F,
            invalid: min & 0x80 != 0,
            ..Cp56::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unix_time_round_trip() {
        // 2025-12-06 05:46:40.123 UTC, a Saturday
        let t = Cp56::from_unix_ms(1_764_999_999_000 + 1_123).unwrap();
        assert_eq!(
            (t.year, t.month, t.day, t.hour, t.minute, t.ms, t.weekday),
            (25, 12, 6, 5, 46, 40_123, 6)
        );
        assert_eq!(t.to_unix_ms().unwrap(), 1_765_000_000_123);
        let back = Cp56::decode(t.encode()).unwrap();
        assert_eq!(back, t);
        // 2000-02-29 and 2099-12-31 23:59:59.999
        for ms in [951_782_400_000_u64, 4_102_444_799_999] {
            assert_eq!(Cp56::from_unix_ms(ms).unwrap().to_unix_ms().unwrap(), ms);
        }
        assert_eq!(Cp56::from_unix_ms(0), Err(TimeError::Year));
    }

    #[test]
    fn wire_octets() {
        let t = Cp56 {
            ms: 1234,
            minute: 5,
            hour: 23,
            day: 31,
            weekday: 2,
            month: 12,
            year: 24,
            invalid: true,
            summer: true,
        };
        assert_eq!(t.encode(), [0xD2, 0x04, 0x85, 0x97, 0x5F, 0x0C, 0x18]);
        assert_eq!(t.cp24(), [0xD2, 0x04, 0x85]);
        assert_eq!(
            Cp56::decode([0x60, 0xEA, 0, 0, 1, 1, 0]),
            Err(TimeError::Range)
        );
    }
}
