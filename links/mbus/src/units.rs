//! The value information tables of EN 13757-3 (§6.3, annex): what a VIF
//! measures, its unit, and the power of ten it scales the raw value by.
//! [`primary`] is the main table, [`fd`] and [`fb`] the extension tables
//! a VIF of `FD` or `FB` points to (their VIFE is looked up there).
//!
//! Values are scaled to the table's base unit: an energy of VIF `06`
//! (kWh) is given in Wh times 1000, a volume of VIF `13` (litres) in m³
//! times 10⁻³.

/// What a value is, beyond a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A number in `unit` (scaled by `exp`).
    Number,
    /// A date (type G, two bytes).
    Date,
    /// A date and time (type F, four bytes; type I, six bytes).
    DateTime,
    /// A number that is an identity, not a quantity (fabrication number,
    /// bus address): not scaled.
    Ident,
}

/// One entry of a VIF table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vif {
    /// What is measured, for people (`Energy`).
    pub desc: &'static str,
    /// The unit after scaling (`Wh`), empty when there is none.
    pub unit: &'static str,
    /// The raw value times 10^exp is the value in `unit`.
    pub exp: i32,
    pub kind: Kind,
}

const fn vif(desc: &'static str, unit: &'static str, exp: i32) -> Vif {
    Vif {
        desc,
        unit,
        exp,
        kind: Kind::Number,
    }
}

const fn other(desc: &'static str, kind: Kind) -> Vif {
    Vif {
        desc,
        unit: "",
        exp: 0,
        kind,
    }
}

/// The unit of a duration code `nn` (seconds, minutes, hours, days).
fn time_unit(nn: u8) -> &'static str {
    match nn & 0x03 {
        0 => "s",
        1 => "min",
        2 => "h",
        _ => "d",
    }
}

/// The low `bits` bits of `v` minus `bias`.
fn low(v: u8, bits: u32, bias: i32) -> i32 {
    i32::from(v & ((1u8 << bits) - 1)) - bias
}

/// The primary VIF table (the VIF without its extension bit).
pub fn primary(v: u8) -> Vif {
    let v = v & 0x7F;
    match v {
        0x00..=0x07 => vif("Energy", "Wh", low(v, 3, 3)),
        0x08..=0x0F => vif("Energy", "J", low(v, 3, 0)),
        0x10..=0x17 => vif("Volume", "m³", low(v, 3, 6)),
        0x18..=0x1F => vif("Mass", "kg", low(v, 3, 3)),
        0x20..=0x23 => vif("On time", time_unit(v), 0),
        0x24..=0x27 => vif("Operating time", time_unit(v), 0),
        0x28..=0x2F => vif("Power", "W", low(v, 3, 3)),
        0x30..=0x37 => vif("Power", "J/h", low(v, 3, 0)),
        0x38..=0x3F => vif("Volume flow", "m³/h", low(v, 3, 6)),
        0x40..=0x47 => vif("Volume flow", "m³/min", low(v, 3, 7)),
        0x48..=0x4F => vif("Volume flow", "m³/s", low(v, 3, 9)),
        0x50..=0x57 => vif("Mass flow", "kg/h", low(v, 3, 3)),
        0x58..=0x5B => vif("Flow temperature", "°C", low(v, 2, 3)),
        0x5C..=0x5F => vif("Return temperature", "°C", low(v, 2, 3)),
        0x60..=0x63 => vif("Temperature difference", "K", low(v, 2, 3)),
        0x64..=0x67 => vif("External temperature", "°C", low(v, 2, 3)),
        0x68..=0x6B => vif("Pressure", "bar", low(v, 2, 3)),
        0x6C => other("Date", Kind::Date),
        0x6D => other("Date and time", Kind::DateTime),
        0x6E => vif("Units for HCA", "HCA", 0),
        0x70..=0x73 => vif("Averaging duration", time_unit(v), 0),
        0x74..=0x77 => vif("Actuality duration", time_unit(v), 0),
        0x78 => other("Fabrication number", Kind::Ident),
        0x79 => other("Enhanced identification", Kind::Ident),
        0x7A => other("Bus address", Kind::Ident),
        0x7C => other("Plain text unit", Kind::Number),
        0x7E => other("Any VIF", Kind::Number),
        0x7F => other("Manufacturer specific", Kind::Number),
        _ => other("Reserved", Kind::Number),
    }
}

/// The first extension table (VIF `FD`, the VIFE without its extension
/// bit).
pub fn fd(v: u8) -> Vif {
    let v = v & 0x7F;
    match v {
        0x00..=0x03 => vif("Credit", "", low(v, 2, 3)),
        0x04..=0x07 => vif("Debit", "", low(v, 2, 3)),
        0x08 => other("Access number", Kind::Ident),
        0x09 => other("Medium", Kind::Ident),
        0x0A => other("Manufacturer", Kind::Ident),
        0x0B => other("Parameter set identification", Kind::Ident),
        0x0C => other("Model version", Kind::Ident),
        0x0D => other("Hardware version", Kind::Ident),
        0x0E => other("Firmware version", Kind::Ident),
        0x0F => other("Software version", Kind::Ident),
        0x10 => other("Customer location", Kind::Ident),
        0x11 => other("Customer", Kind::Ident),
        0x12 => other("Access code user", Kind::Ident),
        0x13 => other("Access code operator", Kind::Ident),
        0x14 => other("Access code system operator", Kind::Ident),
        0x15 => other("Access code developer", Kind::Ident),
        0x16 => other("Password", Kind::Ident),
        0x17 => other("Error flags", Kind::Ident),
        0x18 => other("Error mask", Kind::Ident),
        0x1A => other("Digital output", Kind::Ident),
        0x1B => other("Digital input", Kind::Ident),
        0x1C => vif("Baud rate", "Bd", 0),
        0x1D => vif("Response delay time", "bit times", 0),
        0x1E => other("Retry", Kind::Number),
        0x20 => other("First storage number for cyclic storage", Kind::Number),
        0x21 => other("Last storage number for cyclic storage", Kind::Number),
        0x22 => other("Size of storage block", Kind::Number),
        0x24..=0x27 => vif("Storage interval", time_unit(v), 0),
        0x28 => vif("Storage interval", "month", 0),
        0x29 => vif("Storage interval", "year", 0),
        0x2C..=0x2F => vif("Duration since last readout", time_unit(v), 0),
        0x30..=0x33 => vif("Duration of tariff", time_unit(v), 0),
        0x34..=0x37 => vif("Period of tariff", time_unit(v), 0),
        0x3A => other("Dimensionless", Kind::Number),
        0x40..=0x4F => vif("Voltage", "V", low(v, 4, 9)),
        0x50..=0x5F => vif("Current", "A", low(v, 4, 12)),
        0x60 => other("Reset counter", Kind::Number),
        0x61 => other("Cumulation counter", Kind::Number),
        0x62 => other("Control signal", Kind::Number),
        0x63 => other("Day of week", Kind::Number),
        0x64 => other("Week number", Kind::Number),
        0x65 => other("Time point of day change", Kind::Number),
        0x66 => other("State of parameter activation", Kind::Number),
        0x67 => other("Special supplier information", Kind::Number),
        0x68..=0x6B => vif("Duration since last cumulation", time_unit(v), 0),
        0x6C..=0x6F => vif("Operating time battery", time_unit(v), 0),
        0x70 => other("Date and time of battery change", Kind::DateTime),
        _ => other("Reserved", Kind::Number),
    }
}

/// The second extension table (VIF `FB`).
pub fn fb(v: u8) -> Vif {
    let v = v & 0x7F;
    match v {
        0x00 | 0x01 => vif("Energy", "Wh", low(v, 1, 0) + 5),
        0x08 | 0x09 => vif("Energy", "J", low(v, 1, 0) + 8),
        0x10 | 0x11 => vif("Volume", "m³", low(v, 1, 0) + 2),
        0x18 | 0x19 => vif("Mass", "kg", low(v, 1, 0) + 5),
        0x21 => vif("Volume", "ft³", -1),
        0x22 => vif("Volume", "american gallon", -1),
        0x23 => vif("Volume", "american gallon", 0),
        0x24 => vif("Volume flow", "american gallon/min", -3),
        0x25 => vif("Volume flow", "american gallon/min", 0),
        0x26 => vif("Volume flow", "american gallon/h", 0),
        0x28 | 0x29 => vif("Power", "W", low(v, 1, 0) + 5),
        0x30 | 0x31 => vif("Power", "J/h", low(v, 1, 0) + 8),
        0x58..=0x5B => vif("Flow temperature", "°F", low(v, 2, 3)),
        0x5C..=0x5F => vif("Return temperature", "°F", low(v, 2, 3)),
        0x60..=0x63 => vif("Temperature difference", "°F", low(v, 2, 3)),
        0x64..=0x67 => vif("External temperature", "°F", low(v, 2, 3)),
        0x70..=0x73 => vif("Temperature limit", "°F", low(v, 2, 3)),
        0x74..=0x77 => vif("Temperature limit", "°C", low(v, 2, 3)),
        0x78..=0x7F => vif("Cumulative count max power", "W", low(v, 3, 3)),
        _ => other("Reserved", Kind::Number),
    }
}

/// The medium of a fixed data header (EN 13757-3 table 3), as the meter
/// sends it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Medium(pub u8);

impl Medium {
    /// Its name for people (`Water`); `Reserved` for a code the table has
    /// not.
    pub fn name(self) -> &'static str {
        match self.0 {
            0x00 => "Other",
            0x01 => "Oil",
            0x02 => "Electricity",
            0x03 => "Gas",
            0x04 => "Heat (outlet)",
            0x05 => "Steam",
            0x06 => "Warm water",
            0x07 => "Water",
            0x08 => "Heat cost allocator",
            0x09 => "Compressed air",
            0x0A => "Cooling load (outlet)",
            0x0B => "Cooling load (inlet)",
            0x0C => "Heat (inlet)",
            0x0D => "Heat / cooling load",
            0x0E => "Bus / system component",
            0x0F => "Unknown",
            0x15 => "Hot water",
            0x16 => "Cold water",
            0x17 => "Dual register water",
            0x18 => "Pressure",
            0x19 => "A/D converter",
            0x1A => "Smoke detector",
            0x1B => "Room sensor",
            0x1C => "Gas detector",
            0x20 => "Breaker",
            0x21 => "Valve",
            0x25 => "Customer unit",
            0x28 => "Waste water",
            0x29 => "Garbage",
            0x2A => "Carbon dioxide",
            0x31 => "Communication controller",
            0x32 => "Unidirectional repeater",
            0x33 => "Bidirectional repeater",
            0x36 => "Radio converter (system side)",
            0x37 => "Radio converter (meter side)",
            _ => "Reserved",
        }
    }
}

/// The manufacturer code of a fixed data header (EN 13757-3 §5.6: five
/// bits per letter, `A` = 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Manufacturer(pub u16);

impl Manufacturer {
    /// Letter `shift` (10, 5, 0) of the code, when it is one.
    fn letter(self, shift: u16) -> Option<char> {
        let n = (self.0 >> shift) & 0x1F;
        u8::try_from(n)
            .ok()
            .filter(|n| (1..=26).contains(n))
            .map(|n| char::from(b'@' + n))
    }
}

impl std::fmt::Display for Manufacturer {
    /// The three letters (`PAD`), or the code in hex when it is no letters.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use std::fmt::Write as _;
        match (self.letter(10), self.letter(5), self.letter(0)) {
            (Some(a), Some(b), Some(c)) if self.0 & 0x8000 == 0 => {
                f.write_char(a)?;
                f.write_char(b)?;
                f.write_char(c)
            }
            _ => f.write_str(&wyrm_core::hex::encode_upper(self.0.to_be_bytes())),
        }
    }
}

/// `text` as a key segment: lower case, letters and digits, `_` between
/// words (`Flow temperature` → `flow_temperature`, `m³/h` → `m3_h`,
/// `°C` → `c`).
pub fn slug(text: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for ch in text.chars() {
        let ch = match ch {
            '³' => '3',
            '²' => '2',
            '°' => continue,
            c => c,
        };
        if ch.is_ascii_alphanumeric() {
            if gap && !out.is_empty() {
                out.push('_');
            }
            gap = false;
            out.push(ch.to_ascii_lowercase());
        } else {
            gap = true;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primary_table() {
        assert_eq!(primary(0x06), vif("Energy", "Wh", 3));
        assert_eq!(primary(0x13), vif("Volume", "m³", -3));
        assert_eq!(primary(0x3B), vif("Volume flow", "m³/h", -3));
        assert_eq!(primary(0x5A), vif("Flow temperature", "°C", -1));
        assert_eq!(primary(0x5E), vif("Return temperature", "°C", -1));
        assert_eq!(primary(0x61), vif("Temperature difference", "K", -2));
        assert_eq!(primary(0x22), vif("On time", "h", 0));
        assert_eq!(primary(0xAB), vif("Power", "W", 0));
        assert_eq!(primary(0x6D).kind, Kind::DateTime);
        assert_eq!(primary(0x6C).kind, Kind::Date);
        assert_eq!(fd(0x48), vif("Voltage", "V", -1));
        assert_eq!(fd(0x59), vif("Current", "A", -3));
        assert_eq!(fb(0x01), vif("Energy", "Wh", 6));
    }

    #[test]
    fn names_and_slugs() {
        // the manufacturer of the documentation's example telegram
        assert_eq!(Manufacturer(0x4024).to_string(), "PAD");
        assert_eq!(Manufacturer(0x2C2D).to_string(), "KAM");
        assert_eq!(Manufacturer(0x0000).to_string(), "0000");
        assert_eq!(Manufacturer(0xC024).to_string(), "C024");
        assert_eq!(Medium(0x07).name(), "Water");
        assert_eq!(Medium(0x99).name(), "Reserved");
        assert_eq!(slug("Flow temperature"), "flow_temperature");
        assert_eq!(slug("m³/h"), "m3_h");
        assert_eq!(slug("°C"), "c");
        assert_eq!(slug("  Units for HCA "), "units_for_hca");
    }
}
