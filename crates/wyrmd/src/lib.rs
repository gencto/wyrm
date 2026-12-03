//! `wyrmd`: Zenoh router runtime + static plugins + `wyrm-admin` + links.
//!
//! [`Daemon`] owns what survives a reload (the admin [`Control`]: registry,
//! CA, supervisor, audit; the flow store and signing key). A [`Broker`] is
//! one router runtime with its plugins and in-process sessions; it is rebuilt
//! when the ACL changes, because Zenoh 1.10 cannot reload `access_control`
//! live (ADR 0006).

#![forbid(unsafe_code)]

pub mod announce;
pub mod arbiter;
pub mod cli;
pub mod gateway_tls;
pub mod standby;
pub mod update;

use serde::Deserialize;
use std::collections::BTreeMap;
use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::oneshot;
use wyrm_admin::audit::AuditOp;
use wyrm_admin::control::{ALARM_LINK, DQL_LINK, SCHEDULER_LINK, STORAGE_LINK, UPLINK_LINK};
use wyrm_admin::{
    Attached, ConfigLink, Control, ControlConfig, EmbeddedHost, Mode, PeerConfig, RunningLink,
    UpstreamConf,
};
use wyrm_core::Value;
use wyrm_example_portable::Echo;
use wyrm_flow::{Engine, EngineStart, FlowHost};
use wyrm_gateway::{AuditEvent, Gateway, GatewayConfig};
use wyrm_link_agent::{Agent, AgentConfig};
use wyrm_link_alarm::Alarm;
use wyrm_link_dql::Dql;
use wyrm_link_gdrive::GDrive;
use wyrm_link_http::Http;
use wyrm_link_localfs::LocalFs;
use wyrm_link_mikrotik::Mikrotik;
use wyrm_link_mock::df::MockDev;
use wyrm_link_mock::{Mock, MockConfig};
use wyrm_link_modbus::Modbus;
use wyrm_link_mqtt::Mqtt;
use wyrm_link_portable::{Portable, PortableConfig};
use wyrm_link_prometheus::Prometheus;
use wyrm_link_s3::S3;
use wyrm_link_s7::S7;
use wyrm_link_scheduler::Scheduler;
use wyrm_link_sdk::driver::{Framework, Tree};
use wyrm_link_sdk::{FromParams, Link, LinkConfig, LinkError, LinkHandle, VerifyingKey};
use wyrm_link_snmp::Snmp;
use wyrm_link_uplink::Uplink;
use wyrm_link_wasm::ComponentWorld;
use wyrm_link_wasm::Wasm;
use wyrm_link_webdav::WebDav;
use wyrm_storage::{Storage, StorageStart};
use zenoh::internal::plugins::PluginsManager;
use zenoh::internal::runtime::{Runtime, RuntimeBuilder};
use zenoh::Session;
use zenoh_plugin_rest::RestPlugin;
use zenoh_plugin_storage_manager::StoragesPlugin;

pub type Error = zenoh::Error;

/// `Debug` of an error that `main` may return: its text in quotes, as the
/// `String` it replaces printed (`Error: "updates.trial_s 5: 10 to 3600"`),
/// not the name of its variant. See [`OpenError`].
macro_rules! debug_as_text {
    ($($t:ty),+ $(,)?) => {$(
        impl std::fmt::Debug for $t {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                std::fmt::Debug::fmt(&self.to_string(), f)
            }
        }
    )+};
}
pub(crate) use debug_as_text;

mod broker;
mod config;
mod daemon;
mod embedded;
mod errors;
mod gateway_host;
mod sections;
mod state_check;
pub use broker::*;
pub use config::*;
pub use daemon::*;
pub use embedded::*;
pub use errors::*;
pub use gateway_host::*;
pub use sections::*;
pub use state_check::*;

pub use wyrm_client::endpoint::plaintext_off_loopback;

// ---------- drivers compiled into wyrmd ----------

// ---------- broker and daemon ----------

#[cfg(test)]
mod tests;
