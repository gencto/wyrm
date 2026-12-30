//! No cache: this platform has no owner and mode of a file to check.

use crate::Limits;
use std::path::Path;
use wasmtime::component::Component;
use wasmtime::Engine;

/// Nothing is kept here.
pub struct CodeCache(());

impl CodeCache {
    pub const MIN_SECRET: usize = 32;

    pub fn open(_data_dir: &Path, _limits: Limits, _secret: &[u8]) -> std::io::Result<Self> {
        Err(std::io::ErrorKind::Unsupported.into())
    }

    pub fn load(&self, _engine: &Engine, _sha: &str) -> Option<Component> {
        None
    }

    pub fn store(&self, _engine: &Engine, _sha: &str, _component: &Component) {}

    pub fn forget(&self, _sha: &str) {}

    pub fn close(&self) -> std::io::Result<()> {
        Ok(())
    }

    pub fn settle(&self) {}
}
