//! What a driver uses in place of tokio (ADR 0086): the clock, timers, tasks,
//! datagrams, a serial port (feature `serial`) and random bytes. Natively each name is tokio's own (random bytes: the OS source). In a WebAssembly component they stand on a small executor over the waits
//! of the host (`wyrm:io/poll`), so one source of a driver builds in both forms.
//!
//! `tokio::sync`, `tokio::select!` and `tokio::join!` need no reactor and work in both forms as
//! they are. There is no TCP here yet: the host gives a driver component none, so a driver that
//! names a `TcpStream` does not compile for it.

#![forbid(unsafe_code)]

#[cfg(not(target_family = "wasm"))]
mod native {
    pub use tokio::net::{lookup_host, UdpSocket};
    pub use tokio::task::{JoinError, JoinHandle};
    pub use tokio::time::error::Elapsed;
    pub use tokio::time::{sleep, sleep_until, timeout, timeout_at, Instant, Sleep, Timeout};
    /// Fill the buffer with random bytes, or fail.
    pub use wyrm_core::rand::fill as random;
    /// A UDP socket at `at` that may send broadcasts.
    pub async fn bind_broadcast(at: std::net::SocketAddr) -> std::io::Result<UdpSocket> {
        let s = UdpSocket::bind(at).await?;
        s.set_broadcast(true)?;
        Ok(s)
    }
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

#[cfg(all(feature = "serial", not(target_family = "wasm")))]
mod native_serial;
#[cfg(all(feature = "stand-in", not(target_family = "wasm")))]
pub use native_serial::stand_in;
#[cfg(all(feature = "serial", not(target_family = "wasm")))]
pub use native_serial::SerialPort;
/// The settings of a [`SerialPort`].
#[cfg(feature = "serial")]
pub use wyrm_link_api::io::{Flow, Parity, Rs485, SerialSettings};

/// Microseconds since the Unix epoch (the unit of a sample's `t`).
pub use wyrm_core::clock::now_us;

// Its tests run natively, over a clock they move themselves.
#[cfg(any(target_family = "wasm", test))]
pub mod guest;
#[cfg(any(target_family = "wasm", test))]
pub mod guest_net;
#[cfg(all(feature = "serial", any(target_family = "wasm", test)))]
pub mod guest_serial;
#[cfg(target_family = "wasm")]
pub use guest::*;
#[cfg(target_family = "wasm")]
pub use guest_net::*;
#[cfg(all(feature = "serial", target_family = "wasm"))]
pub use guest_serial::*;
