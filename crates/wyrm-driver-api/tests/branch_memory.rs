//! What reading branch text takes from the heap: little more than its budget, whatever the text
//! holds. One test, in a binary of its own: the allocator counts for the whole process.

#![allow(
    clippy::unwrap_used,
    reason = "test code: a failed step fails the test"
)]

use wyrm_bench::Allocs;
use wyrm_core::budget::MAX_DECODED_BYTES;
use wyrm_core::DecodeBudget;
use wyrm_driver_api::branch::{parse, parse_within, Level, MAX_BYTES, MAX_DECODED, MAX_NODES};

#[global_allocator]
static A: wyrm_bench::Counting = wyrm_bench::Counting;

/// A folder with one more field.
fn folder(field: &str) -> String {
    format!(
        r#"{{"format":"wyrm-driver-branch/1","driver":"x","kind":"folder","name":"f",{field}}}"#
    )
}

fn list(field: &str, item: &str, n: usize) -> String {
    folder(&format!("{field:?}:[{}]", vec![item; n].join(",")))
}

/// All blocks together that `f` takes, and what is left of them.
fn took<T>(f: impl FnOnce() -> T) -> (T, usize, i64) {
    let before = Allocs::read();
    let r = f();
    let a = Allocs::read().since(before);
    (r, usize::try_from(a.bytes).unwrap(), a.live())
}

#[test]
fn a_branch_text_is_read_within_a_budget() {
    let top = &[Level::Folder];
    // under a field that no node has, in the params of a point, and lists
    let maps = vec![r#"{"":0}"#; 590_000].join(",");
    let params = folder(&format!(
        r#""children":[{{"kind":"point","name":"p","params":{{"a":[{maps}]}}}}]"#
    ));
    for text in [
        list("x", r#"{"":0}"#, 590_000),
        params,
        list("x", "[0]", 900_000),
    ] {
        assert!(text.len() > 3 << 20 && text.len() <= MAX_BYTES);
        let mut budget = DecodeBudget::answer();
        let (r, bytes, live) = took(|| parse_within(&text, "x", true, top, &mut budget));
        let e = r.unwrap_err().message;
        assert!(e.contains("more than") && !e.contains("nodes"), "{e}");
        assert!(bytes <= 2 * MAX_DECODED_BYTES, "{bytes}");
        assert!(live < 4096, "{live}");
        assert_eq!(budget, DecodeBudget::answer());

        let (r, bytes, _) = took(|| parse(&text, "x", true, top));
        assert!(r.is_err());
        assert!(bytes <= 2 * MAX_DECODED, "{bytes}");
    }

    // the nodes are counted while they are read
    let nodes = list("children", "{}", 1_000_000);
    let (r, bytes, _) = took(|| parse(&nodes, "x", true, top));
    let e = r.unwrap_err().message;
    assert!(e.contains(&format!("more than {MAX_NODES} nodes")), "{e}");
    assert!(bytes < 4 << 20, "{bytes}");

    // a text is charged before it is copied
    let long = folder(&format!(r#""x":"{}""#, "a".repeat(1 << 20)));
    let mut budget = DecodeBudget::new(1 << 20, 100, 9);
    let (r, bytes, _) = took(|| parse_within(&long, "x", true, top, &mut budget));
    assert!(r.is_err());
    assert!(bytes < 64 << 10, "{bytes}");

    // the largest branch that people have: every node there may be, with 40 params each
    let params: Vec<String> = (0..40).map(|i| format!(r#""param{i:02}":{i}"#)).collect();
    let point = format!(
        r#"{{"kind":"point","name":"p","params":{{{}}}}}"#,
        params.join(",")
    );
    let full = list("children", &point, MAX_NODES - 1);
    assert!(full.len() <= MAX_BYTES, "{}", full.len());
    let (r, bytes, _) = took(|| parse(&full, "x", true, top));
    assert_eq!(r.unwrap().count(), MAX_NODES);
    // the nodes take the values, they do not copy them
    assert!(bytes <= 2 * MAX_DECODED, "{bytes}");
}
