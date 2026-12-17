#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failed step fails the test"
)]

use super::def::{Kind, Sf};
use super::*;
use std::collections::HashSet;

fn zeros(id: u16, len: u16) -> Vec<u16> {
    let mut w = vec![0; usize::from(len) + 2];
    w[0] = id;
    w[1] = len;
    w
}

/// Every model's longest layout: ids are tree segments, once per model;
/// every scale factor named is a `sunssf` of the model.
#[test]
fn every_model_lays_out_with_unique_ids_and_its_scale_factors() {
    for m in models::MODELS {
        // the top and three repeats of every group
        let top = Pt::total(m.points);
        let groups: u32 = m.groups.iter().map(|g| Pt::total(g.points) * 3).sum();
        let len = u16::try_from(top + groups - 2).unwrap();
        let mut w = zeros(m.id, len);
        // counts by point: three
        for g in m.groups {
            if let Count::Point(name) = g.count {
                let mut off = 0usize;
                for p in m.points {
                    if p.name == name {
                        w[off] = 3;
                    }
                    off += usize::from(p.size);
                }
            }
        }
        let laid = layout(m, m.prefix, 1000, &w);
        let mut seen = HashSet::new();
        for l in &laid.points {
            wyrm_core::keyspace::validate_segment(&l.id)
                .unwrap_or_else(|e| panic!("model {}: {}: {e}", m.id, l.id));
            assert!(seen.insert(l.id.clone()), "model {}: {} twice", m.id, l.id);
            if let Sf::Point(name) = l.pt.sf {
                let a = l
                    .sf_reg
                    .unwrap_or_else(|| panic!("model {}: {}: no {name}", m.id, l.id));
                let sf = laid.points.iter().find(|x| x.addr == a).unwrap();
                assert_eq!(sf.pt.kind, Kind::Sunssf, "model {}: {}", m.id, l.id);
            }
        }
        assert_eq!(laid.points[0].id, format!("{}_id", m.prefix));
        assert!(laid.points[0].header && laid.points[1].header);
        assert!(!laid.points[2].header);
    }
}

#[test]
fn a_repeating_group_fills_the_model() {
    let m = model(160).unwrap();
    // top 10 registers (8 after ID and L), modules of 20
    let w = zeros(160, 8 + 2 * 20);
    let laid = layout(m, "mppt", 40_100, &w);
    let ids: Vec<&str> = laid.points.iter().map(|l| l.id.as_str()).collect();
    assert!(ids.contains(&"mppt_module_1_dca"));
    assert!(ids.contains(&"mppt_module_2_dcwh"));
    assert!(!ids.contains(&"mppt_module_3_dca"));
    let dca = laid
        .points
        .iter()
        .find(|l| l.id == "mppt_module_2_dca")
        .unwrap();
    // ID, L, 4 SF, Evt (2), N, TmsPer = 10; module 2 starts at 30; DCA
    // after ID (1) and IDStr (8)
    assert_eq!(dca.addr, 40_100 + 30 + 9);
    // its scale factor is the model's DCA_SF (third register)
    assert_eq!(dca.sf_reg, Some(40_102));
    assert!(laid.left_out.is_empty(), "{:?}", laid.left_out);
}

#[test]
fn a_group_counted_by_a_point_takes_that_many() {
    let m = model(714).unwrap();
    let top = Pt::total(m.points);
    let size = Pt::total(m.groups[0].points);
    let len = u16::try_from(top + 3 * size - 2).unwrap();
    let mut w = zeros(714, len);
    // NPrt says 2 of the 3 there is room for
    let at = m
        .points
        .iter()
        .take_while(|p| p.name != "NPrt")
        .map(|p| usize::from(p.size))
        .sum::<usize>();
    w[at] = 2;
    let laid = layout(m, "der_dc", 0, &w);
    assert!(laid.points.iter().any(|l| l.id == "der_dc_prt_2_dca"));
    assert!(!laid.points.iter().any(|l| l.id == "der_dc_prt_3_dca"));
}

#[test]
fn a_nested_group_is_left_out_with_what_follows() {
    let m = model(705).unwrap();
    let laid = layout(m, "der_volt_var", 0, &zeros(705, 400));
    assert_eq!(laid.left_out, vec!["Crv".to_owned()]);
    assert!(laid.points.iter().any(|l| l.id == "der_volt_var_ena"));
}

#[test]
fn a_short_model_lays_out_what_it_has() {
    let m = model(103).unwrap();
    // an old device with a model 103 of 10 registers
    let laid = layout(m, "inverter", 0, &zeros(103, 10));
    assert!(laid.points.iter().any(|l| l.id == "inverter_a_sf"));
    assert!(!laid.points.iter().any(|l| l.id == "inverter_w"));
    // its currents keep their scale factor; the voltages' one is past its end
    let voltages = |n: &&String| n.contains("(no scale factor V_SF)");
    assert!(laid.left_out.iter().filter(voltages).count() > 0);
    assert!(laid
        .points
        .iter()
        .all(|l| !matches!(l.pt.sf, Sf::Point(_)) || l.sf_reg.is_some()));
    let count = |n: &&String| n.ends_with("past the model's length");
    assert_eq!(
        laid.left_out.iter().filter(count).count(),
        1,
        "{:?}",
        laid.left_out
    );
}

#[test]
fn a_point_without_its_scale_factor_is_left_out() {
    let m = model(123).unwrap();
    let sf = m.points.iter().filter(|p| p.kind == Kind::Sunssf).count();
    assert_eq!(sf, 3);
    let len = u16::try_from(Pt::total(m.points) - 2).unwrap();
    // the model ends after its first scale factor, WMaxLimPct_SF
    let laid = layout(m, "controls", 0, &zeros(123, len - 2));
    let find = |id: &str| laid.points.iter().find(|l| l.id == id);
    assert!(find("controls_w_max_lim_pct").unwrap().sf_reg.is_some());
    // points that take no scale factor stay
    assert!(find("controls_conn").is_some());
    for id in ["controls_out_pf_set", "controls_v_ar_max_pct"] {
        assert!(find(id).is_none(), "{id}");
        let named = |n: &&String| n.starts_with(&format!("{id} "));
        assert_eq!(laid.left_out.iter().filter(named).count(), 1, "{id}");
    }
}

#[test]
fn not_implemented_values_by_type() {
    use crate::codec::DType::*;
    let s = NotImpl::Sunspec;
    assert!(not_implemented(s, U16, &[0xFFFF]));
    assert!(!not_implemented(s, U16, &[0xFFFE]));
    assert!(not_implemented(s, I16, &[0x8000]));
    assert!(!not_implemented(s, I16, &[0xFFFF]));
    assert!(not_implemented(s, U32, &[0xFFFF, 0xFFFF]));
    assert!(not_implemented(s, I32, &[0x8000, 0]));
    assert!(!not_implemented(s, I32, &[0x8000, 1]));
    assert!(not_implemented(s, U64, &[0xFFFF; 4]));
    assert!(not_implemented(s, I64, &[0x8000, 0, 0, 0]));
    assert!(not_implemented(s, F32, &[0x7FC0, 0]));
    assert!(!not_implemented(s, F32, &[0x41AC, 0]));
    assert!(not_implemented(s, F64, &[0x7FF8, 0, 0, 0]));
    assert!(not_implemented(s, VarChar, &[0, 0, 0]));
    assert!(!not_implemented(s, VarChar, &[0x4100, 0, 0]));
    assert!(not_implemented(NotImpl::Zero, U32, &[0, 0]));
    assert!(!not_implemented(NotImpl::Zero, U32, &[0, 1]));
    assert!(!not_implemented(NotImpl::None, U16, &[0xFFFF]));
    assert_eq!(not_impl_of(Kind::Acc32), NotImpl::Zero);
    assert_eq!(not_impl_of(Kind::Uint32), NotImpl::Sunspec);
}

#[test]
fn scale_factors_are_int16_within_ten() {
    assert_eq!(scale_factor(0).ok(), Some(0));
    assert_eq!(scale_factor(2).ok(), Some(2));
    assert_eq!(scale_factor(0xFFFE).ok(), Some(-2));
    assert!(scale_factor(0x8000).is_err());
    assert!(scale_factor(11).is_err());
    assert!(scale_factor(0xFFF5).is_err());
}

#[test]
fn a_second_model_of_a_prefix_is_numbered() {
    let b = |id| Block {
        id,
        addr: 0,
        len: 0,
    };
    let p = prefixes(&[b(1), b(103), b(201), b(203), b(9999), b(111)]);
    let p: Vec<Option<&str>> = p.iter().map(Option::as_deref).collect();
    assert_eq!(
        p,
        [
            Some("common"),
            Some("inverter"),
            Some("meter"),
            Some("meter_2"),
            None,
            Some("inverter_2")
        ]
    );
}

#[test]
fn point_types_map_to_register_types() {
    use crate::codec::DType;
    assert_eq!(dtype(Kind::Acc32), Some(DType::U32));
    assert_eq!(dtype(Kind::Sunssf), Some(DType::I16));
    assert_eq!(dtype(Kind::String), Some(DType::VarChar));
    assert_eq!(dtype(Kind::Pad), None);
}
