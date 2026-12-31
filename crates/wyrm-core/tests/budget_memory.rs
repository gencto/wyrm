//! What a budgeted decode takes from the heap: never more than it charged, and little when it
//! refuses. The counts are those of the test's own thread (`Allocs::thread`). A count of the
//! whole process also has what the test harness takes on its main thread just after it starts
//! the test (72 bytes on a 32-bit board, 208 on a 64-bit one), in whichever measure it falls.

#![allow(
    clippy::unwrap_used,
    reason = "test code: a failed step fails the test"
)]

use minicbor::Decode;
use wyrm_bench::Allocs;
use wyrm_core::budget::{Spent, MAX_DECODED_BYTES, MAX_DECODED_ITEMS};
use wyrm_core::codec::{from_slice, CodecError};
use wyrm_core::meta::MetaPatch;
use wyrm_core::{DecodeBudget, NodeMeta, Value};

#[global_allocator]
static A: wyrm_bench::Counting = wyrm_bench::Counting;

fn list(n: u32, item: impl Fn(u32) -> Vec<u8>) -> Vec<u8> {
    let mut b = vec![0x9a];
    b.extend(n.to_be_bytes());
    (0..n).for_each(|i| b.extend(item(i)));
    b
}

/// A map of `n` entries: the keys are numbers of five digits, `step` apart.
fn map(n: u32, step: u32, value: &[u8]) -> Vec<u8> {
    let mut b = vec![0xb9];
    b.extend(u16::try_from(n).unwrap().to_be_bytes());
    for i in 0..n {
        b.push(0x65);
        b.extend(format!("{:05}", i * step % 100_000).bytes());
        b.extend(value);
    }
    b
}

fn live(before: Allocs) -> usize {
    usize::try_from(Allocs::thread().since(before).live()).unwrap()
}

/// The heap that `T` holds is within what was charged for it.
fn charged<T: for<'b> Decode<'b, DecodeBudget>>(what: &str, input: &[u8]) {
    let mut budget = DecodeBudget::answer();
    let before = Allocs::thread();
    let v: T = budget.decode(input).unwrap();
    let held = live(before);
    drop(v);
    let charged = MAX_DECODED_BYTES - budget.bytes_left();
    assert!(held > 0 && held <= charged, "{what}: {held} of {charged}");
}

/// `input` holds more than the budget when it is read without one, and is refused with it. The
/// counts are for 32-bit boards too, where a value takes half as much.
fn refused<T>(what: &str, input: &[u8])
where
    T: for<'b> Decode<'b, ()> + for<'b> Decode<'b, DecodeBudget>,
{
    assert!(input.len() < 2 << 20, "{what}: {} bytes", input.len());
    let before = Allocs::thread();
    let v: T = from_slice(input).unwrap();
    let held = live(before);
    drop(v);
    assert!(held > MAX_DECODED_BYTES, "{what}: {held}");

    let before = Allocs::thread();
    let r = DecodeBudget::answer().decode::<T>(input);
    let took = Allocs::thread().since(before);
    let spent = [
        Spent::Bytes(MAX_DECODED_BYTES),
        Spent::Items(MAX_DECODED_ITEMS),
    ];
    assert!(
        matches!(r, Err(CodecError::Budget(s)) if spent.contains(&s)),
        "{what}"
    );
    assert!(took.live() < 4096, "{what}: {took:?}");
    // all blocks together, those of a list that grew too
    let most = 2 * u64::try_from(MAX_DECODED_BYTES).unwrap();
    assert!(took.bytes <= most, "{what}: {took:?}");
}

#[test]
fn a_budget_bounds_the_heap() {
    // {"a": {"params": {"p": {}}}}, or without the param
    let action = |param: bool| {
        let mut b = vec![0xa1, 0x66];
        b.extend(b"params");
        b.extend(if param {
            &[0xa1, 0x61, b'p', 0xa0][..]
        } else {
            &[0xa0]
        });
        b
    };
    let meta = |key: u8, inner: Vec<u8>| [vec![0xa1, key], inner].concat();

    for n in [1, 3, 4, 5, 6, 11, 12, 13, 60, 1000, 5000] {
        charged::<Value>("list", &list(n, |_| vec![0xf6]));
        charged::<Value>("texts", &list(n, |_| vec![0x61, b'a']));
        // in order, against it, and mixed: the tree splits its nodes in other places
        for step in [1, 99_999, 3079] {
            charged::<Value>("map", &map(n, step, &[0xf6]));
            charged::<NodeMeta>("attr", &meta(7, map(n, step, &[0x80])));
            charged::<NodeMeta>("actions", &meta(8, map(n, step, &action(true))));
        }
        // {10: 1, "patch": {0: null, …}}
        let mut patch = vec![0xa2, 10, 1, 0x65];
        patch.extend(b"patch");
        patch.push(0xb9);
        patch.extend(u16::try_from(n).unwrap().to_be_bytes());
        (0..n).for_each(|i| {
            patch.push(0x1a);
            patch.extend(i.to_be_bytes());
            patch.push(0xf6);
        });
        charged::<MetaPatch>("patch", &patch);
        charged::<NodeMeta>("choices", &meta(3, list(n, |_| vec![0x61, b'a'])));
    }

    refused::<Value>("maps of one", &list(115_000, |_| vec![0xa1, 0x60, 0xf6]));
    refused::<Value>("lists of one", &list(450_000, |_| vec![0x81, 0xf6]));
    refused::<NodeMeta>("params of one", &meta(8, map(40_000, 1, &action(true))));

    // the nesting of what is skipped takes nothing at all
    let mut deep = vec![0xa1, 0x18, 99];
    deep.extend([0x82, 0x9f].repeat(500_000));
    let before = Allocs::thread();
    let r = DecodeBudget::answer().decode::<NodeMeta>(&deep);
    assert!(matches!(r, Err(CodecError::Budget(Spent::Depth(_)))));
    let took = Allocs::thread().since(before).bytes;
    assert!(took < 4096, "{took}");
}
