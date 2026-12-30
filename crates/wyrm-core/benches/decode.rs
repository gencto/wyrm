//! What one decode costs: the trusted path of every `~val` and `~meta`
//! ([`wyrm_core::codec::from_slice`]), which a change of the decoders must not make slower.
//! `cargo bench -p wyrm-core --bench decode`. One `PERF` line per case.

#![allow(
    clippy::unwrap_used,
    clippy::print_stdout,
    reason = "a benchmark run by hand: a failed step ends it, figures go to stdout"
)]

use std::collections::BTreeMap;
use std::hint::black_box;
use std::time::Instant;
use wyrm_bench::{Allocs, Lat, Perf};
use wyrm_core::codec::{from_slice, to_vec};
use wyrm_core::meta::{ActionMeta, ParamMeta};
use wyrm_core::{DecodeBudget, NodeMeta, Quality, Sample, TypeCode, Value};

#[global_allocator]
static A: wyrm_bench::Counting = wyrm_bench::Counting;

const BATCHES: usize = 400;

/// `f` in batches of `per`: the time of one call is that of its batch over `per`.
fn case(name: &str, per: usize, mut f: impl FnMut()) {
    for _ in 0..per * 20 {
        f();
    }
    let mut lat = Lat::with_capacity(BATCHES);
    let before = Allocs::read();
    for _ in 0..BATCHES {
        let t = Instant::now();
        for _ in 0..per {
            f();
        }
        lat.push_us(t.elapsed().as_secs_f64() * 1e6 / per as f64);
    }
    let allocs = Allocs::read().since(before);
    println!(
        "{}",
        Perf::new(name)
            .lat(&mut lat)
            .allocs(allocs, (BATCHES * per) as u64)
    );
}

fn sample(v: Value) -> Vec<u8> {
    to_vec(&Sample {
        v,
        q: Quality::Good,
        t: 1_700_000_000_000_000,
    })
    .unwrap()
}

fn main() {
    let row = |i: u64| {
        Value::Map(BTreeMap::from([
            ("name".to_owned(), Value::Str(format!("point {i}"))),
            ("t".to_owned(), Value::UInt(i)),
            ("v".to_owned(), Value::Float(i as f64 / 3.0)),
        ]))
    };
    let float = sample(Value::Float(21.37));
    let text = sample(Value::Str("running since the morning".into()));
    let list = sample(Value::Array((0..1000).map(Value::UInt).collect()));
    let rows = sample(Value::Array((0..1000).map(row).collect()));
    let meta = {
        let action = ActionMeta::new()
            .param("value", ParamMeta::of(TypeCode::Number))
            .param("unit", ParamMeta::of(TypeCode::String));
        let mut m = NodeMeta::number()
            .unit("°C")
            .display("Boiler")
            .cfg("k", 1.5);
        m.actions = Some(BTreeMap::from([("set".to_owned(), action)]));
        to_vec(&m).unwrap()
    };
    for (name, per, bytes) in [
        ("decode/val_float", 10_000, &float),
        ("decode/val_text", 10_000, &text),
        ("decode/val_list_1000", 50, &list),
        ("decode/val_rows_1000", 5, &rows),
    ] {
        case(name, per, || {
            black_box(from_slice::<Sample>(black_box(bytes)).unwrap());
        });
    }
    case("decode/meta", 2_000, || {
        black_box(from_slice::<NodeMeta>(black_box(&meta)).unwrap());
    });
    // the same, charged against a budget
    for (name, per, bytes) in [
        ("budget/val_float", 10_000, &float),
        ("budget/val_list_1000", 50, &list),
        ("budget/val_rows_1000", 5, &rows),
    ] {
        case(name, per, || {
            let mut budget = DecodeBudget::answer();
            black_box(budget.decode::<Sample>(black_box(bytes)).unwrap());
        });
    }
}
