//! What a file of the cache was compiled from and for.

use hmac::Mac;
use std::hash::{Hash, Hasher};
use wasmtime::Engine;
use wyrm_core::hex::Sha256Stream;
use wyrm_core::mac::{hmac_sha256, HmacSha256};

/// The format of a file and of its tag. Another number is another tag and another name.
const FORMAT: &str = "wyrm-wasm-cache/1";

/// The exact version of `wasmtime` in this build. A load of `wasmtime` compares the major
/// version only, and a patch release may change the code that the compiler makes. The test
/// `the_version_is_the_one_of_the_lock_file` holds it to `Cargo.lock`.
pub(crate) const WASMTIME: &str = "51.0.2";

/// Everything that decides what the compiler makes of a component. A file is used only when
/// each part is the one of this process.
#[derive(Debug, Clone)]
pub(crate) struct Target<'a> {
    /// The version of WYRM: a new broker compiles again.
    pub wyrm: &'a str,
    pub wasmtime: &'a str,
    pub arch: &'a str,
    pub os: &'a str,
    /// The bits of a pointer of this process.
    pub pointer: u32,
    /// What `wasmtime` itself says of the engine: the triple, the flags of the compiler, the
    /// features of this CPU, the settings that change code, the WebAssembly features and its
    /// own full version.
    pub engine: Vec<u8>,
}

impl Target<'_> {
    pub(crate) fn of(engine: &Engine) -> Self {
        let mut said = Said(Vec::with_capacity(4096));
        engine.precompile_compatibility_hash().hash(&mut said);
        Self {
            wyrm: env!("CARGO_PKG_VERSION"),
            wasmtime: WASMTIME,
            arch: std::env::consts::ARCH,
            os: std::env::consts::OS,
            pointer: usize::BITS,
            engine: said.0,
        }
    }

    /// One text for all parts, 64 hex characters.
    pub(crate) fn id(&self) -> String {
        let mut h = Sha256Stream::new();
        let pointer = self.pointer.to_le_bytes();
        for part in [
            FORMAT.as_bytes(),
            self.wyrm.as_bytes(),
            self.wasmtime.as_bytes(),
            self.arch.as_bytes(),
            self.os.as_bytes(),
            &pointer,
            &self.engine,
        ] {
            // with its length: no part runs into the next
            h.update((part.len() as u64).to_le_bytes());
            h.update(part);
        }
        h.finish_hex()
    }
}

/// Takes down what a [`Hash`] says, instead of 64 bits of it.
struct Said(Vec<u8>);

impl Hasher for Said {
    fn write(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }

    /// Not asked for: the bytes themselves are used.
    fn finish(&self) -> u64 {
        0
    }
}

/// The name of one file of the cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EntryName {
    /// SHA-256 of the component, 64 hex characters.
    pub component: String,
    /// [`Target::id`].
    pub target: String,
}

impl EntryName {
    /// `<component>.<the first half of the target>`. The tag has the whole of both.
    pub(crate) fn file(&self) -> String {
        format!("{}.{}", self.component, self.target_part())
    }

    /// The part of the target that is in the name of the file.
    pub(crate) fn target_part(&self) -> &str {
        self.target.get(..32).unwrap_or(&self.target)
    }

    /// The component and the part of the target that the file name `file` says; `None`: it is
    /// no name of an entry.
    pub(crate) fn parse(file: &str) -> Option<(&str, &str)> {
        let (component, target) = file.split_once('.')?;
        let hex = wyrm_core::hex::is_lower_hex;
        (hex(component, 32) && hex(target, 16)).then_some((component, target))
    }

    /// The tag of this entry over `code`, not finished.
    pub(crate) fn tag(&self, key: &[u8], code: &[u8]) -> HmacSha256 {
        let (component, target) = (self.component.as_bytes(), self.target.as_bytes());
        hmac_of(key, &[FORMAT.as_bytes(), component, target, code])
    }
}

/// The key of the tags, made from the `secret` that the broker was given.
pub(crate) fn key_of(secret: &[u8]) -> HmacSha256 {
    hmac_of(secret, &[b"wyrm-wasm-cache-key/1"])
}

/// An HMAC over `parts`, each with its length; not finished.
fn hmac_of(key: &[u8], parts: &[&[u8]]) -> HmacSha256 {
    let mut m = hmac_sha256(key);
    for part in parts {
        m.update(&(part.len() as u64).to_le_bytes());
        m.update(part);
    }
    m
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code")]
    use super::*;

    fn target() -> Target<'static> {
        Target {
            wyrm: "1.0.0",
            wasmtime: "51.0.2",
            arch: "aarch64",
            os: "linux",
            pointer: 64,
            engine: b"flags".to_vec(),
        }
    }

    #[test]
    fn each_part_of_the_target_gives_another_id() {
        let is = target();
        let others = [
            Target {
                wyrm: "1.0.1",
                ..is.clone()
            },
            Target {
                wasmtime: "51.0.3",
                ..is.clone()
            },
            Target {
                arch: "x86_64",
                ..is.clone()
            },
            Target {
                os: "macos",
                ..is.clone()
            },
            Target {
                pointer: 32,
                ..is.clone()
            },
            Target {
                engine: b"flag".to_vec(),
                ..is.clone()
            },
            // the same letters, cut in another place
            Target {
                arch: "aarch64l",
                os: "inux",
                ..is.clone()
            },
        ];
        assert_eq!(is.id(), target().id());
        for o in others {
            assert_ne!(is.id(), o.id(), "{o:?}");
        }
    }

    fn has(said: &[u8], what: &str) -> bool {
        said.windows(what.len()).any(|w| w == what.as_bytes())
    }

    #[test]
    fn the_engine_says_its_version_and_the_features_of_the_cpu() {
        let said = Target::of(&Engine::default()).engine;
        assert!(has(&said, WASMTIME), "the full version");
        assert!(has(&said, "opt_level"), "the flags of the compiler");
        let cpu = match std::env::consts::ARCH {
            "aarch64" => "has_lse",
            "x86_64" => "has_avx",
            _ => return,
        };
        assert!(has(&said, cpu), "{cpu}");
    }

    #[test]
    fn a_setting_that_changes_code_gives_another_target() {
        let id = |c: &wasmtime::Config| Target::of(&Engine::new(c).unwrap()).id();
        let mut fuel = wasmtime::Config::new();
        fuel.consume_fuel(true);
        let mut opt = wasmtime::Config::new();
        opt.cranelift_opt_level(wasmtime::OptLevel::None);
        let mut features = wasmtime::Config::new();
        features.wasm_multi_memory(false);
        let plain = id(&wasmtime::Config::new());
        assert_eq!(
            plain,
            id(&wasmtime::Config::new()),
            "the same in each engine"
        );
        for (what, c) in [("fuel", fuel), ("opt", opt), ("features", features)] {
            assert_ne!(plain, id(&c), "{what}");
        }
    }

    #[test]
    fn the_version_is_the_one_of_the_lock_file() {
        let lock = include_str!("../../../Cargo.lock");
        let of = |l: &str| l.contains("name = \"wasmtime\"\n");
        let package = lock.split("[[package]]").find(|p| of(p)).unwrap();
        assert!(
            package.contains(&format!("version = \"{WASMTIME}\"")),
            "set WASMTIME in key.rs to the version of Cargo.lock: {package}"
        );
    }

    #[test]
    fn only_a_name_that_this_crate_makes_is_an_entry() {
        let name = EntryName {
            component: "ab".repeat(32),
            target: "cd".repeat(32),
        };
        let (c, t) = (name.component.as_str(), "cd".repeat(16));
        assert_eq!(EntryName::parse(&name.file()), Some((c, t.as_str())));
        for no in ["key", "", ".", "a.b", &name.component, ".tmp-00"] {
            assert_eq!(EntryName::parse(no), None, "{no:?}");
        }
    }
}
