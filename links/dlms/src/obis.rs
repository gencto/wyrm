//! OBIS codes (IEC 62056-6-1), names people read for the common ones, the
//! COSEM unit table (Blue Book, class 3 `scaler_unit`) and COSEM class
//! names.

use std::fmt;
use std::str::FromStr;
use thiserror::Error;

/// A logical name `A.B.C.D.E.F`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Obis(pub [u8; 6]);

/// A COSEM interface class (Blue Book), by its `class_id`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ClassId(pub u16);

impl ClassId {
    pub const DATA: ClassId = ClassId(1);
    pub const REGISTER: ClassId = ClassId(3);
    pub const EXTENDED_REGISTER: ClassId = ClassId(4);
    pub const DEMAND_REGISTER: ClassId = ClassId(5);
    pub const PROFILE_GENERIC: ClassId = ClassId(7);
    pub const CLOCK: ClassId = ClassId(8);
    pub const ASSOCIATION_LN: ClassId = ClassId(15);
    pub const PUSH_SETUP: ClassId = ClassId(40);
    pub const DISCONNECT_CONTROL: ClassId = ClassId(70);

    /// A register of any kind (with a `scaler_unit`): register, extended
    /// register, demand register.
    pub fn is_register(self) -> bool {
        matches!(
            self,
            ClassId::REGISTER | ClassId::EXTENDED_REGISTER | ClassId::DEMAND_REGISTER
        )
    }
}

impl fmt::Display for ClassId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Error)]
#[error("{0:?} is no OBIS code: six numbers 0-255 as 1.0.1.8.0.255 or 1-0:1.8.0*255")]
pub struct ObisError(pub String);

impl Obis {
    /// The association LN object, whose attribute 2 is the object list.
    pub const ASSOCIATION: Obis = Obis([0, 0, 40, 0, 0, 255]);
    /// The clock.
    pub const CLOCK: Obis = Obis([0, 0, 1, 0, 0, 255]);
    /// COSEM logical device name.
    pub const LDN: Obis = Obis([0, 0, 42, 0, 0, 255]);
    /// Device ID 1 (manufacturing / serial number).
    pub const SERIAL: Obis = Obis([0, 0, 96, 1, 0, 255]);

    /// `1.0.1.8.0.255`, `1-0:1.8.0*255`, `1-0:1.8.0` (F = 255) or
    /// `1.0.1.8.0`.
    pub fn parse(text: &str) -> Result<Obis, ObisError> {
        let bad = || ObisError(text.to_owned());
        let parts: Vec<&str> = text.trim().split(['.', '-', ':', '*']).collect();
        if parts.len() != 5 && parts.len() != 6 {
            return Err(bad());
        }
        let mut out = [255u8; 6];
        for (slot, p) in out.iter_mut().zip(&parts) {
            if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
                return Err(bad());
            }
            *slot = p.parse().map_err(|_e| bad())?;
        }
        Ok(Obis(out))
    }

    /// From the 6 octets of a logical name.
    pub fn from_slice(b: &[u8]) -> Option<Obis> {
        <[u8; 6]>::try_from(b).ok().map(Obis)
    }

    /// A name for people of the common codes.
    pub fn name(self) -> Option<&'static str> {
        common_name(self.0)
    }
}

impl fmt::Display for Obis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c, d, e, g] = self.0;
        write!(f, "{a}.{b}.{c}.{d}.{e}.{g}")
    }
}

impl FromStr for Obis {
    type Err = ObisError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Obis::parse(s)
    }
}

/// Names of common OBIS codes (IEC 62056-6-1, DLMS UA Blue Book "OBIS
/// codes for electricity"). Totals (E = 0) and the tariffs 1–4 of energy
/// registers, instantaneous phase values, and the abstract objects a meter
/// always has.
fn common_name(code: [u8; 6]) -> Option<&'static str> {
    Some(match code {
        [0, 0, 1, 0, 0, 255] => "Clock",
        [0, 0, 40, 0, 0, 255] => "Current association",
        [0, 0, 42, 0, 0, 255] => "COSEM logical device name",
        [0, 0, 96, 1, 0, 255] => "Device ID 1 (serial number)",
        [0, 0, 96, 1, 1, 255] => "Device ID 2",
        [0, 0, 96, 1, 2, 255] => "Device ID 3",
        [1, 0, 0, 2, 0, 255] => "Active firmware identifier",
        [0, 0, 96, 3, 10, 255] => "Disconnect control",
        [0, 0, 96, 7, 21, 255] => "Number of power failures",
        [0, 0, 96, 14, 0, 255] => "Current tariff",
        [0, 0, 99, 98, 0, 255] => "Standard event log",
        [1, 0, 99, 1, 0, 255] => "Load profile 1",
        [1, 0, 99, 2, 0, 255] => "Load profile 2",
        [0, 0, 15, 0, 0, 255] => "End of billing period",
        [1, 0, 1, 8, 0, 255] => "Active energy import (+A), total",
        [1, 0, 1, 8, 1, 255] => "Active energy import (+A), tariff 1",
        [1, 0, 1, 8, 2, 255] => "Active energy import (+A), tariff 2",
        [1, 0, 1, 8, 3, 255] => "Active energy import (+A), tariff 3",
        [1, 0, 1, 8, 4, 255] => "Active energy import (+A), tariff 4",
        [1, 0, 2, 8, 0, 255] => "Active energy export (-A), total",
        [1, 0, 2, 8, 1, 255] => "Active energy export (-A), tariff 1",
        [1, 0, 2, 8, 2, 255] => "Active energy export (-A), tariff 2",
        [1, 0, 3, 8, 0, 255] => "Reactive energy import (+R), total",
        [1, 0, 4, 8, 0, 255] => "Reactive energy export (-R), total",
        [1, 0, 5, 8, 0, 255] => "Reactive energy QI, total",
        [1, 0, 6, 8, 0, 255] => "Reactive energy QII, total",
        [1, 0, 7, 8, 0, 255] => "Reactive energy QIII, total",
        [1, 0, 8, 8, 0, 255] => "Reactive energy QIV, total",
        [1, 0, 9, 8, 0, 255] => "Apparent energy import (+VA), total",
        [1, 0, 10, 8, 0, 255] => "Apparent energy export (-VA), total",
        [1, 0, 1, 7, 0, 255] => "Active power import (+P)",
        [1, 0, 2, 7, 0, 255] => "Active power export (-P)",
        [1, 0, 3, 7, 0, 255] => "Reactive power import (+Q)",
        [1, 0, 4, 7, 0, 255] => "Reactive power export (-Q)",
        [1, 0, 9, 7, 0, 255] => "Apparent power import (+S)",
        [1, 0, 1, 6, 0, 255] => "Maximum demand active import (+A)",
        [1, 0, 1, 4, 0, 255] => "Demand active import (+A), current period",
        [1, 0, 13, 7, 0, 255] => "Power factor",
        [1, 0, 14, 7, 0, 255] => "Supply frequency",
        [1, 0, 21, 7, 0, 255] => "Active power import L1",
        [1, 0, 41, 7, 0, 255] => "Active power import L2",
        [1, 0, 61, 7, 0, 255] => "Active power import L3",
        [1, 0, 31, 7, 0, 255] => "Current L1",
        [1, 0, 51, 7, 0, 255] => "Current L2",
        [1, 0, 71, 7, 0, 255] => "Current L3",
        [1, 0, 91, 7, 0, 255] => "Current neutral",
        [1, 0, 32, 7, 0, 255] => "Voltage L1",
        [1, 0, 52, 7, 0, 255] => "Voltage L2",
        [1, 0, 72, 7, 0, 255] => "Voltage L3",
        [1, 0, 33, 7, 0, 255] => "Power factor L1",
        [1, 0, 53, 7, 0, 255] => "Power factor L2",
        [1, 0, 73, 7, 0, 255] => "Power factor L3",
        [1, 0, 32, 32, 0, 255] => "Number of voltage sags L1",
        [1, 0, 32, 36, 0, 255] => "Number of voltage swells L1",
        [1, 0, 0, 9, 1, 255] => "Local time",
        [1, 0, 0, 9, 2, 255] => "Local date",
        [7, 0, 3, 0, 0, 255] => "Gas volume",
        [8, 0, 1, 0, 0, 255] => "Water volume",
        [6, 0, 1, 0, 0, 255] => "Heat energy",
        _ => return None,
    })
}

/// The symbol of a COSEM unit (`enum` of `scaler_unit`, Blue Book table
/// "Enumerated values for physical units"). 255 ("count") and 254
/// ("other") have none.
pub fn unit_symbol(code: u8) -> Option<&'static str> {
    Some(match code {
        1 => "a",
        2 => "mo",
        3 => "wk",
        4 => "d",
        5 => "h",
        6 => "min",
        7 => "s",
        8 => "°",
        9 => "°C",
        10 => "currency",
        11 => "m",
        12 => "m/s",
        13 | 14 => "m³",
        15 | 16 => "m³/h",
        17 | 18 => "m³/d",
        19 => "l",
        20 => "kg",
        21 => "N",
        22 => "Nm",
        23 => "Pa",
        24 => "bar",
        25 => "J",
        26 => "J/h",
        27 => "W",
        28 => "VA",
        29 => "var",
        30 => "Wh",
        31 => "VAh",
        32 => "varh",
        33 => "A",
        34 => "C",
        35 => "V",
        36 => "V/m",
        37 => "F",
        38 => "Ω",
        39 => "Ωm²/m",
        40 => "Wb",
        41 => "T",
        42 => "A/m",
        43 => "H",
        44 => "Hz",
        45 => "1/(Wh)",
        46 => "1/(varh)",
        47 => "1/(VAh)",
        48 => "V²h",
        49 => "A²h",
        50 => "kg/s",
        51 => "S",
        52 => "K",
        53 => "1/(V²h)",
        54 => "1/(A²h)",
        55 => "1/m³",
        56 => "%",
        57 => "Ah",
        60 => "Wh/m³",
        61 => "J/m³",
        62 => "Mol %",
        63 => "g/m³",
        64 => "Pa s",
        65 => "J/kg",
        66 => "g/cm²",
        67 => "atm",
        70 => "dBm",
        71 => "dBµV",
        72 => "dB",
        _ => return None,
    })
}

/// The name of a COSEM interface class (Blue Book).
pub fn class_name(class_id: ClassId) -> &'static str {
    match class_id.0 {
        1 => "Data",
        3 => "Register",
        4 => "Extended register",
        5 => "Demand register",
        6 => "Register activation",
        7 => "Profile generic",
        8 => "Clock",
        9 => "Script table",
        10 => "Schedule",
        11 => "Special days table",
        12 => "Association SN",
        15 => "Association LN",
        17 => "SAP assignment",
        18 => "Image transfer",
        19 => "IEC local port setup",
        20 => "Activity calendar",
        21 => "Register monitor",
        22 => "Single action schedule",
        23 => "IEC HDLC setup",
        26 => "Utility tables",
        27 => "Modem configuration",
        28 => "Auto answer",
        29 => "Auto connect",
        40 => "Push setup",
        41 => "TCP-UDP setup",
        42 => "IPv4 setup",
        43 => "MAC address setup",
        44 => "PPP setup",
        45 => "GPRS modem setup",
        61 => "Register table",
        63 => "Status mapping",
        64 => "Security setup",
        70 => "Disconnect control",
        71 => "Limiter",
        _ => "Object",
    }
}

/// The attribute that holds the value of an object of `class_id`, for the
/// classes a point is made of (Data, Register, Extended and Demand
/// register, Clock, Disconnect control).
pub fn value_attribute(class_id: ClassId) -> Option<i8> {
    matches!(
        class_id,
        ClassId::DATA
            | ClassId::REGISTER
            | ClassId::EXTENDED_REGISTER
            | ClassId::DEMAND_REGISTER
            | ClassId::CLOCK
            | ClassId::DISCONNECT_CONTROL
    )
    .then_some(2)
}

/// The attribute that holds the `scaler_unit` that applies to attribute
/// `attr` of `class_id`: 3 for the value of a register or an extended
/// register, 4 for the current and last average of a demand register.
pub fn scaler_attribute(class_id: ClassId, attr: i8) -> Option<i8> {
    match (class_id, attr) {
        (ClassId::REGISTER | ClassId::EXTENDED_REGISTER, 2) => Some(3),
        (ClassId::DEMAND_REGISTER, 2 | 3) => Some(4),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_forms() {
        let want = Obis([1, 0, 1, 8, 0, 255]);
        for text in ["1.0.1.8.0.255", "1-0:1.8.0*255", "1-0:1.8.0", " 1.0.1.8.0 "] {
            assert_eq!(Obis::parse(text).unwrap(), want, "{text}");
        }
        assert_eq!(want.to_string(), "1.0.1.8.0.255");
        for bad in [
            "",
            "1.0.1.8",
            "1.0.1.8.0.256",
            "1.0.1.8.0.255.1",
            "a.b.c.d.e.f",
            "1..1.8.0.255",
        ] {
            assert!(Obis::parse(bad).is_err(), "{bad}");
        }
        assert_eq!(want.name(), Some("Active energy import (+A), total"));
        assert_eq!(unit_symbol(30), Some("Wh"));
        assert_eq!(unit_symbol(255), None);
        assert_eq!(scaler_attribute(ClassId::DEMAND_REGISTER, 3), Some(4));
        assert_eq!(class_name(ClassId::CLOCK), "Clock");
        assert_eq!(ClassId::REGISTER.to_string(), "3");
    }
}
