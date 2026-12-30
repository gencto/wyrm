//! A host that keeps compiled code on disk (ADR 0086). How many components a host compiled
//! says whether the code came from there; each host here is a new one, as after a restart.

#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code: a failed step fails the test"
)]

mod guests;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Barrier};
use wyrm_wasm_cache::{Limits, DIR};
use wyrm_wasm_host::{
    CacheSlot, CodeCache, DriverWorld, Error, FlowNode, Host, Limits as Call, NodeWorld, Slot,
};

struct Data(PathBuf);

impl Data {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("wyrm-host-code-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn cache(&self) -> Arc<CodeCache> {
        let limits = Limits {
            keep_free: 0,
            ..Limits::default()
        };
        Arc::new(CodeCache::open(&self.0, limits, &[7; 32]).unwrap())
    }

    /// How many files there are.
    fn kept(&self) -> usize {
        std::fs::read_dir(self.0.join(DIR)).unwrap().count()
    }
}

impl Drop for Data {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn host(cache: &Arc<CodeCache>) -> Host {
    let slot = CacheSlot::default();
    let host = Host::with_cache(slot.clone()).unwrap();
    // it may come after the host
    slot.set(Some(cache.clone()));
    host
}

/// The answer of the node `add(n)` to 1.
fn added(host: &Host, bytes: &[u8]) -> Vec<u8> {
    let art = host.load::<NodeWorld>(bytes).unwrap();
    let mut node = FlowNode::new(Slot::new(art), vec![0xf6], Call::default());
    let sample = [0xa3, 0x00, 1, 0x01, 0x00, 0x02, 0x01];
    node.process("in", &sample, &[]).unwrap().0
}

#[test]
fn the_second_start_does_not_compile() {
    let data = Data::new();
    let bytes = guests::add(3);
    let plain = added(&Host::new().unwrap(), &bytes);
    let cache = data.cache();
    let first = host(&cache);
    assert_eq!(added(&first, &bytes), plain);
    assert_eq!(first.compiles(), 1);
    cache.settle();
    let second = host(&data.cache());
    assert_eq!(added(&second, &bytes), plain, "the same answer");
    assert_eq!(second.compiles(), 0);
    // another component beside it is compiled
    assert_ne!(added(&second, &guests::add(4)), plain);
    assert_eq!(second.compiles(), 1);
}

#[test]
fn a_refused_component_is_not_kept() {
    let data = Data::new();
    let cache = data.cache();
    // it imports what the world of a flow node has not
    let r = host(&cache).load::<NodeWorld>(&guests::tcp_ping());
    assert!(matches!(r, Err(Error::Denied(_))));
    cache.settle();
    assert_eq!(data.kept(), 0);
    // kept for a world that has it, the code is refused for this one as before
    host(&cache)
        .load::<DriverWorld>(&guests::tcp_ping())
        .unwrap();
    cache.settle();
    assert_eq!(data.kept(), 1);
    let second = host(&cache);
    let r = second.load::<NodeWorld>(&guests::tcp_ping());
    assert!(matches!(r, Err(Error::Denied(_))));
    assert_eq!(second.compiles(), 0);
}

#[test]
fn starts_at_the_same_time_compile_once() {
    let data = Data::new();
    let cache = data.cache();
    let (one, bytes) = (host(&cache), guests::add(5));
    let gate = Barrier::new(6);
    std::thread::scope(|s| {
        for _ in 0..6 {
            s.spawn(|| {
                gate.wait();
                one.load::<NodeWorld>(&bytes).unwrap();
            });
        }
    });
    assert_eq!(one.compiles(), 1);
    // and two hosts that do not know of each other end with one good file
    let bytes = guests::add(6);
    let hosts = [host(&cache), host(&cache)];
    let gate = Barrier::new(2);
    std::thread::scope(|s| {
        for h in &hosts {
            s.spawn(|| {
                gate.wait();
                h.load::<NodeWorld>(&bytes).unwrap();
            });
        }
    });
    cache.settle();
    assert_eq!(data.kept(), 2);
    let after = host(&data.cache());
    added(&after, &bytes);
    assert_eq!(after.compiles(), 0);
}
