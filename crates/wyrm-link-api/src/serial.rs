//! Serial ports of a link (ADR 0086): which device paths are serial ports at all, and the ports a
//! person granted by name (the link param `serial`). `core` only, so it builds for wasm32.

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// Serial ports one link may be granted and may have open.
pub const MAX_SERIAL: usize = 2;
/// Longest name of a granted port.
pub const MAX_NAME: usize = 32;

wyrm_core::name_enum! {
    /// The names of serial ports on Linux, before their number. Not here: `/dev/tty` (the
    /// controlling terminal), `/dev/ttyN` (consoles) and `/dev/ttyprintk` (the kernel's log).
    enum LinuxPort as "serial port name" {
        TtyS => "ttyS",
        TtyUSB => "ttyUSB",
        TtyACM => "ttyACM",
        TtyAMA => "ttyAMA",
        TtyTHS => "ttyTHS",
        TtyXRUSB => "ttyXRUSB",
        Ttymxc => "ttymxc",
        TtyO => "ttyO",
        TtySAC => "ttySAC",
        TtyLP => "ttyLP",
        TtyGS => "ttyGS",
        Rfcomm => "rfcomm",
        TtySC => "ttySC",
        TtyM => "ttyM",
        TtyMXUSB => "ttyMXUSB",
        TtyMI => "ttyMI",
        TtyRP => "ttyRP",
        TtyXR => "ttyXR",
        TtyCH343USB => "ttyCH343USB",
        TtyHS => "ttyHS",
        TtyMSM => "ttyMSM",
    }
}

/// Only serial device paths may be opened: a `config` user must not make a link open another
/// device file (some have side effects on open). Whoever opens the path checks it again after
/// symbolic links are followed (`/dev/serial/by-id/*` are links).
pub fn serial_path_ok(p: &str) -> bool {
    if p.contains("..") || p.contains('\0') {
        return false;
    }
    let com = |s: &str| {
        s.strip_prefix("COM")
            .is_some_and(|n| !n.is_empty() && n.len() <= 3 && n.bytes().all(|b| b.is_ascii_digit()))
    };
    if cfg!(windows) {
        return com(p) || p.strip_prefix(r"\\.\").is_some_and(com);
    }
    let Some(rest) = p.strip_prefix("/dev/") else {
        return false;
    };
    let name_ok = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b':'))
    };
    // udev writes `_` for whatever is not one of these (its own whitelist): no comma, no space
    let udev_ok = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"#+-.:=@_".contains(&b))
    };
    let numbered = |s: &str| {
        let name = s.trim_end_matches(|c: char| c.is_ascii_digit());
        (1..=3).contains(&(s.len() - name.len())) && LinuxPort::from_name(name).is_some()
    };
    match rest.split_once('/') {
        None => {
            // macOS
            let named = rest
                .strip_prefix("tty.")
                .or_else(|| rest.strip_prefix("cu."));
            // the links of Raspberry Pi OS to the UART of the pin header and the other one
            let alias = rest
                .strip_prefix("serial")
                .is_some_and(|n| matches!(n.as_bytes(), [b'0' | b'1']));
            alias || numbered(rest) || named.is_some_and(name_ok)
        }
        Some(("serial", sub)) => match sub.split_once('/') {
            Some(("by-id" | "by-path", name)) => udev_ok(name),
            _ => false,
        },
        Some(_) => false,
    }
}

/// Why a list of granted ports does not parse ([`SerialPorts::parse`]).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SerialError {
    #[error("{0:?}: <name>=<device path>")]
    Form(String),
    #[error("{0:?}: a name is 1 to {MAX_NAME} of a-z, 0-9, - and _")]
    Name(String),
    #[error(
        "{0:?}: not a serial device path (/dev/ttyUSB*, /dev/ttyS*, /dev/cu.*, \
         /dev/serial/by-id/*, /dev/serial/by-path/*, COMn, …)"
    )]
    Path(String),
    #[error("{0:?} is there twice")]
    Twice(String),
    #[error("at most {MAX_SERIAL} serial ports per link")]
    TooMany,
}

/// The `<name>=<path>` pairs of a list, as [`SerialPorts::parse`] takes them apart.
pub fn pairs(text: &str) -> impl Iterator<Item = &str> {
    text.split([',', '\n', '\r'])
        .map(str::trim)
        .filter(|e| !e.is_empty())
}

/// The device to open for `path`: [`serial_path_ok`] holds before and after symbolic links are
/// followed, and the path that was checked last is the one to open. Each opener of a port asks it.
pub fn device_of(path: &str) -> io::Result<String> {
    // a COM port of Windows is no file, so there is no link to follow
    device_behind(path, |p| match cfg!(windows) {
        true => Ok(p.to_owned()),
        false => p.canonicalize(),
    })
}

fn device_behind(path: &str, follow: impl Fn(&Path) -> io::Result<PathBuf>) -> io::Result<String> {
    let denied = |p: &str| {
        io::Error::new(
            ErrorKind::PermissionDenied,
            format!("{p:?} is not a serial device path"),
        )
    };
    if !serial_path_ok(path) {
        return Err(denied(path));
    }
    let real = follow(Path::new(path))?;
    match real.to_str() {
        Some(p) if serial_path_ok(p) => Ok(p.to_owned()),
        _ => Err(denied(&format!("{path} -> {}", real.display()))),
    }
}

/// The serial ports a person granted to a link: `<name>=<path>` pairs, for example
/// `meter=/dev/serial/by-id/usb-FTDI_FT232R-if00-port0`. The app opens a port by its name and is
/// never told the path. Empty: no serial port.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SerialPorts(Vec<(String, String)>);

impl SerialPorts {
    /// Pairs separated by commas or new lines. Every path passes [`serial_path_ok`].
    pub fn parse(text: &str) -> Result<Self, SerialError> {
        let mut out: Vec<(String, String)> = Vec::new();
        for e in pairs(text) {
            let (name, path) = e
                .split_once('=')
                .map(|(n, p)| (n.trim(), p.trim()))
                .ok_or_else(|| SerialError::Form(e.to_owned()))?;
            let name_ok = !name.is_empty()
                && name.len() <= MAX_NAME
                && name
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-_".contains(&b));
            if !name_ok {
                return Err(SerialError::Name(name.to_owned()));
            }
            if !serial_path_ok(path) {
                return Err(SerialError::Path(path.to_owned()));
            }
            if out.iter().any(|(n, _)| n == name) {
                return Err(SerialError::Twice(name.to_owned()));
            }
            if out.iter().any(|(_, p)| p == path) {
                return Err(SerialError::Twice(path.to_owned()));
            }
            if out.len() == MAX_SERIAL {
                return Err(SerialError::TooMany);
            }
            out.push((name.to_owned(), path.to_owned()));
        }
        Ok(Self(out))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// The names, in the order they were granted.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|(n, _)| n.as_str())
    }

    /// The device path granted under `name`.
    pub fn path(&self, name: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, p)| p.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(not(windows))]
    fn only_serial_device_paths() {
        for ok in [
            "/dev/ttyUSB0",
            "/dev/ttyS1",
            "/dev/ttyAMA0",
            "/dev/cu.usbserial-1410",
            "/dev/tty.usbmodem14101",
            "/dev/rfcomm0",
            // industrial gateways and SoC UARTs (Linux)
            "/dev/ttySC0",
            "/dev/ttyM0",
            "/dev/ttyMXUSB3",
            "/dev/ttyMI1",
            "/dev/ttyRP12",
            "/dev/ttyXR0",
            "/dev/ttyCH343USB0",
            "/dev/ttyHS1",
            "/dev/ttyMSM0",
            "/dev/serial/by-id/usb-FTDI_FT232R-if00-port0",
            "/dev/serial/by-path/pci-0000:00:14.0-usb-0:2:1.0-port0",
            "/dev/serial/by-id/usb-Maker_USB+RS485_#2_A=1@x-if00",
            "/dev/serial0",
            "/dev/serial1",
        ] {
            assert!(serial_path_ok(ok), "{ok}");
        }
        for bad in [
            "/dev/watchdog",
            "/dev/tty",
            "/dev/tty0",
            "/dev/tty63",
            "/dev/ttyprintk",
            "/dev/ttyp0",
            "/dev/ttyUSB",
            "/dev/ttySC",
            "/dev/ttyM",
            "/dev/ttyMXUSB",
            "/dev/ttyMSM1000",
            "/dev/ttyHSx",
            "/dev/cu.",
            "/dev/sda",
            "/dev/mem",
            "/dev/pts/3",
            "/etc/passwd",
            "/dev/tty/../sda",
            "/dev/serial/by-id/../../sda",
            "/dev/serial/other/x",
            "/dev/serial/by-id/a,b",
            "/dev/serial/by-id/a b",
            "/dev/serial/by-id/a/b",
            "/dev/cu.a=b",
            "/dev/serial",
            "/dev/serial2",
            "/dev/serial00",
            "/dev/serial0/x",
            "ttyUSB0",
            "",
        ] {
            assert!(!serial_path_ok(bad), "{bad}");
        }
    }

    #[test]
    #[cfg(not(windows))]
    fn a_link_that_leaves_the_rule_is_not_followed() {
        let to = |p: &'static str| move |_: &Path| Ok(PathBuf::from(p));
        let by_id = "/dev/serial/by-id/usb-x";
        let refused = |r: io::Result<String>| r.unwrap_err().kind() == ErrorKind::PermissionDenied;
        assert_eq!(
            device_behind(by_id, to("/dev/ttyUSB0")).unwrap(),
            "/dev/ttyUSB0"
        );
        assert_eq!(
            device_behind("/dev/serial0", to("/dev/ttyAMA0")).unwrap(),
            "/dev/ttyAMA0"
        );
        for out in ["/dev/sda", "/etc/shadow", "/dev/tty1", "/dev/pts/1"] {
            assert!(refused(device_behind(by_id, to(out))), "{out}");
            assert!(refused(device_behind("/dev/serial0", to(out))), "{out}");
        }
        assert!(refused(device_behind("/etc/shadow", to("/dev/ttyUSB0"))));
        assert!(refused(device_of("/dev/null")));
    }

    #[test]
    #[cfg(not(windows))]
    fn granted_ports_are_name_and_path() {
        let p =
            SerialPorts::parse("meter=/dev/ttyUSB0, bus-2 = /dev/serial/by-id/usb-x\n").unwrap();
        assert_eq!(p.names().collect::<Vec<_>>(), ["meter", "bus-2"]);
        assert_eq!(p.path("meter"), Some("/dev/ttyUSB0"));
        assert_eq!(p.path("bus-2"), Some("/dev/serial/by-id/usb-x"));
        let equals = SerialPorts::parse("m=/dev/serial/by-id/usb-a=1").unwrap();
        assert_eq!(equals.path("m"), Some("/dev/serial/by-id/usb-a=1"));
        // a path is no name
        assert_eq!(p.path("/dev/ttyUSB0"), None);
        assert!(SerialPorts::parse(" \n,").unwrap().is_empty());
        for (bad, why) in [
            ("/dev/ttyUSB0", SerialError::Form("/dev/ttyUSB0".into())),
            ("=/dev/ttyUSB0", SerialError::Name(String::new())),
            ("A b=/dev/ttyUSB0", SerialError::Name("A b".into())),
            ("m=/dev/sda", SerialError::Path("/dev/sda".into())),
            ("m=", SerialError::Path(String::new())),
            ("m=/dev/ttyS0,m=/dev/ttyS1", SerialError::Twice("m".into())),
            (
                "a=/dev/ttyS0,b=/dev/ttyS0",
                SerialError::Twice("/dev/ttyS0".into()),
            ),
            (
                "a=/dev/ttyS0,b=/dev/ttyS1,c=/dev/ttyS2",
                SerialError::TooMany,
            ),
        ] {
            assert_eq!(SerialPorts::parse(bad), Err(why), "{bad}");
        }
    }
}
