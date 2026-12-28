//! What portable links (`wyrm-link-api`) share below their own protocol: HTTP/1.1, SCRAM and
//! SigV4 over the connections of the host ([`wyrm_link_api::Host`]), the same code as a WASM
//! component or in a process. A native link has sockets of its own and uses `wyrm-net`.

pub mod http;
pub mod scram;
pub mod sigv4;
#[cfg(any(test, feature = "testkit"))]
pub mod testkit;

/// How a target failed; the app acts on the class.
#[derive(Debug, Clone, PartialEq)]
pub enum TargetError {
    /// Network, throttling, a busy server: wait, send the same batch again.
    Retry(String),
    /// The connection is lost: connect again, then the same batch.
    Reconnect(String),
    /// Credentials, schema, permissions: stop with the error until the
    /// params, the password or Resume change something.
    Fatal(String),
    /// The target refused the data itself (a value too long, a type it
    /// cannot take): the app writes the batch again one row at a time and
    /// skips the rows refused alone (counted in `rows_refused`), so one bad
    /// row cannot stop the export (security review HS-1).
    Refused(String),
}

impl TargetError {
    pub fn message(&self) -> &str {
        match self {
            Self::Retry(m) | Self::Reconnect(m) | Self::Fatal(m) | Self::Refused(m) => m,
        }
    }
}

impl std::fmt::Display for TargetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}

#[cfg(test)]
mod tests;
