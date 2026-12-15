//! The signal codec and the DBC reader against `cantools` (46.0): every
//! signal of `vectors/layouts.dbc` (little and big endian, signed, odd
//! lengths across bytes, a 37-bit value, IEEE floats) decoded from 40
//! random payloads per message by cantools once and checked in as
//! `vectors/layouts.cantools.txt` (`<id hex> <payload hex> <signal>
//! <value>`), and each value encoded back to the same raw bits.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failed step fails the test"
)]

use wyrm_core::Value;
use wyrm_link_can::dbc;
use wyrm_link_can::signal::{Layout, Scale};

#[test]
fn decodes_as_cantools_does() {
    let db = dbc::parse(include_str!("vectors/layouts.dbc")).unwrap();
    let mut checked = 0;
    for line in include_str!("vectors/layouts.cantools.txt").lines() {
        let [id, data, name, want] = line.split(' ').collect::<Vec<_>>()[..] else {
            panic!("line {line}")
        };
        let id = u32::from_str_radix(id, 16).unwrap();
        let data = wyrm_core::hex::decode(data).unwrap();
        let want: f64 = want.parse().unwrap();
        let m = db.messages.iter().find(|m| m.id == id).unwrap();
        let s = m.signals.iter().find(|s| s.name == name).unwrap();
        let layout = Layout {
            start: s.start,
            len: s.len,
            order: s.order,
        };
        let scale = Scale {
            ty: s.ty,
            factor: s.factor,
            offset: s.offset,
        };
        let raw = layout.extract(&data).unwrap();
        let got = match scale.decode(raw, s.len) {
            Value::Float(f) => f,
            Value::UInt(u) => u as f64,
            Value::Int(i) => i as f64,
            Value::Bool(b) => f64::from(u8::from(b)),
            other => panic!("{other:?}"),
        };
        let tol = want.abs().max(1.0) * 1e-9;
        assert!((got - want).abs() <= tol, "{line}: got {got}");
        // and back: the same raw bits in a payload of zeros
        let mut out = vec![0u8; data.len()];
        let back = scale.encode(&Value::Float(want), s.len).unwrap();
        layout.insert(&mut out, back).unwrap();
        assert_eq!(layout.extract(&out).unwrap(), raw, "{line}: encoded");
        checked += 1;
    }
    assert!(checked > 400, "{checked}");
}
