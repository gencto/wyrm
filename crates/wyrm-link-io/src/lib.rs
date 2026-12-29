//! What a driver uses in place of tokio (ADR 0086): the clock, timers and tasks. Natively each
//! name is tokio's own. In a WebAssembly component they stand on a small executor over the waits
//! of the host (`wyrm:io/poll`), so one source of a driver builds in both forms.
//!
//! `tokio::sync`, `tokio::select!` and `tokio::join!` need no reactor and work in both forms as
//! they are. There are no sockets and no serial ports here yet: the host gives a driver component
//! none (ADR 0086, "Step 2 as built"), so a driver that needs one does not compile for it.

#![forbid(unsafe_code)]

#[cfg(not(target_family = "wasm"))]
mod native {
    pub use tokio::task::{JoinError, JoinHandle};
    pub use tokio::time::error::Elapsed;
    pub use tokio::time::{sleep, sleep_until, timeout, Instant, Sleep, Timeout};
    /// Microseconds since the Unix epoch (the unit of a sample's `t`).
    pub use wyrm_core::clock::now_us;

    /// Run `f` beside the caller: `tokio::spawn`.
    pub fn spawn<F>(f: F) -> JoinHandle<F::Output>
    where
        F: std::future::Future + Send + 'static,
        F::Output: Send + 'static,
    {
        tokio::spawn(f)
    }
}
#[cfg(not(target_family = "wasm"))]
pub use native::*;

// Its tests run natively, over a clock they move themselves.
#[cfg(any(target_family = "wasm", test))]
mod guest;
#[cfg(target_family = "wasm")]
pub use guest::*;
