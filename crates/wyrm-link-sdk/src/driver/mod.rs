//! Driver framework (ADR 0004): `Connection → Device → Point` drivers on top
//! of the raw layer. A driver declares three typed parameter kinds and the
//! protocol I/O; [`Framework`] provides the tree, generated actions,
//! validate-then-diff edits, typed states with parent→child cascade, the
//! per-connection owner task, batched polling, read-back writes, the
//! quality ladder, and (opt-in) driver actions (on connections, devices and
//! points), diagnostics counters, folders between a device and its points,
//! imports of another system's export (connections at the root, a folder of
//! points into a device), and server kinds (connections that serve the tree
//! to remote clients, ADR 0024).

mod diag;
pub mod framework;
pub mod persist;

pub use framework::{erased, DynFramework, Framework, Tree};
// From `params`, where only the traits are: the derives of a crate that names the SDK are the SDK's.
pub use wyrm_driver_api::params::{ParamEnum, ParamSpec, Params};
pub use wyrm_driver_api::{branch, params};
pub use wyrm_driver_api::{
    Arrival, Changed, Converted, Counter, Counters, Driver, DriverError, FolderImport, Later,
    Level, Outcome, Outcomes, PointId, Reading, Remote, ReportKey, Served, Target,
};

use std::time::Duration;

wyrm_core::name_enum! {
    /// Typed node state (ADR 0004), published in the branch's `status` leaf:
    /// `~val.v` is the state's index in [`NodeState::ALL`].
    pub enum NodeState as "node state" without codec {
        New => "new",
        Connecting => "connecting",
        Connected => "connected",
        Failed => "failed",
        Stopped => "stopped",
        StoppedByParent => "stopped_by_parent",
    }
}

impl NodeState {
    /// The values of the `status` enum leaf, by state ([`Self::label`] of
    /// [`Self::ALL`]); `~val.v` is the index.
    pub fn labels() -> impl Iterator<Item = &'static str> {
        Self::ALL.iter().map(|s| s.label())
    }

    /// The state as the `status` leaf shows it (the DSA labels, plus
    /// `Connecting`).
    pub fn label(self) -> &'static str {
        match self {
            Self::New => "Unknown",
            Self::Connecting => "Connecting",
            Self::Connected => "Connected",
            Self::Failed => "Failed",
            Self::Stopped => "Stopped",
            Self::StoppedByParent => "Stopped by Parent",
        }
    }
}

/// Reconnect delay: `1 s · 2^attempt`, capped at 60 s, scaled by
/// `1 + 0.2 · jitter` with `jitter ∈ [-1, 1]`.
pub fn backoff(attempt: u32, jitter: f64) -> Duration {
    let base = f64::from(1u32 << attempt.min(16)).min(60.0);
    Duration::from_secs_f64(base * (1.0 + 0.2 * jitter.clamp(-1.0, 1.0)))
}

/// Cheap jitter in `[-1, 1]` (not for cryptography).
pub(crate) fn jitter() -> f64 {
    let nanos = wyrm_core::clock::since_epoch().subsec_nanos();
    let mut x = u64::from(nanos) ^ 0x9E37_79B9_7F4A_7C15;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    (x % 2001) as f64 / 1000.0 - 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_grows_caps_and_jitters() {
        assert_eq!(backoff(0, 0.0), Duration::from_secs(1));
        assert_eq!(backoff(3, 0.0), Duration::from_secs(8));
        assert_eq!(backoff(10, 0.0), Duration::from_secs(60));
        assert_eq!(backoff(100, 0.0), Duration::from_secs(60));
        assert_eq!(backoff(10, 1.0), Duration::from_secs(72));
        assert_eq!(backoff(10, -1.0), Duration::from_secs(48));
        for _ in 0..100 {
            let j = jitter();
            assert!((-1.0..=1.0).contains(&j));
        }
    }

    #[test]
    fn state_names() {
        assert_eq!(NodeState::StoppedByParent.name(), "stopped_by_parent");
        assert_eq!(NodeState::Connected.name(), "connected");
    }
}
